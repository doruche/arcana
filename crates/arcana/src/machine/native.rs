//! Native units supply functions. Each demand they make resumes on the
//! interpreter stack, so it participates in sharing, cancellation and errors.

use std::collections::HashSet;
use std::sync::Arc;

use arcana_resolver::Native;
use arcana_syntax::identifier;

use super::{
    Control, Data, Error, ErrorKind, Frame, List, Machine, Number, Record, Return, Site, Value,
};
use crate::heap::{Generator, Marker, Trace};
use crate::list::Parts;

pub(super) fn arity(id: Native) -> usize {
    use Native::*;
    match id {
        ListGenerate | RecordHas | RecordGet => 2,
        Type | Error | ListLength | ListConcat | RecordEntries | RecordFromEntries
        | StringConcat | StringToCodePoints | StringFromCodePoints => 1,
    }
}

pub(super) enum Step {
    First(Native, Option<Value>),
    Lookup { record: Record, has: bool },
    Member(Box<Scan>),
    Name(Box<Scan>, Value),
}

// A scan only demands the next input once the current one is valid.
// A list length can be much larger than its physical representation.
pub(super) struct Scan {
    input: List,
    index: usize,
    output: Output,
}

enum Output {
    Lists(Parts),
    Fields {
        fields: Vec<(Arc<str>, Value)>,
        names: HashSet<Arc<str>>,
    },
    Strings(String),
    Points(String),
}

impl Machine<'_> {
    pub(super) fn native_demand(&mut self, site: Site, step: Step, value: Value) -> Control {
        self.stack.push(Frame::Native(site, step));
        self.demand_from(site, value, "native argument demanded here")
    }

    pub(super) fn native(&mut self, site: Site, step: Step, data: Data) -> Result<Control, Error> {
        match step {
            Step::First(id, other) => self.first(site, id, other, data),
            Step::Lookup { record, has } => {
                let Data::String(name) = data else {
                    return Err(self.mismatch(site, "field name string", &data));
                };
                if has {
                    return Ok(Return(Data::Boolean(record.get(&name).is_some())));
                }
                self.select(site, record, &name)
            },
            Step::Member(scan) => self.member(site, scan, data),
            Step::Name(mut scan, value) => {
                let Data::String(name) = data else {
                    return Err(self.member_mismatch(site, scan.index, "field name string", &data));
                };
                let Output::Fields { fields, names } = &mut scan.output else {
                    unreachable!("only record entries demand names")
                };
                if !identifier::is_identifier(&name) {
                    return Err(self.units.error(
                        site,
                        ErrorKind::InvalidArgument,
                        format!("invalid field name {name:?} at entry {}", scan.index),
                    ));
                }
                let name: Arc<str> = identifier::normalize(&name).into();
                if !names.insert(name.clone()) {
                    return Err(self.units.error(
                        site,
                        ErrorKind::InvalidArgument,
                        format!("duplicate field '{name}' at entry {}", scan.index),
                    ));
                }
                fields.push((name, value));
                scan.index += 1;
                Ok(self.advance(site, scan))
            },
        }
    }

    fn first(
        &mut self,
        site: Site,
        id: Native,
        other: Option<Value>,
        data: Data,
    ) -> Result<Control, Error> {
        let result = match id {
            Native::Type => Data::String(data.view().type_name().into()),
            Native::Error => {
                let Data::String(message) = data else {
                    return Err(self.mismatch(site, "error message string", &data));
                };
                return Err(self
                    .units
                    .error(site, ErrorKind::ExplicitError, message.as_ref()));
            },
            Native::ListLength => {
                let Data::List(list) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                Data::Number(Number::natural(list.len()))
            },
            Native::ListGenerate => {
                let length = self.number(site, data)?;
                let n = length.as_usize().ok_or_else(|| {
                    self.units.error(
                        site,
                        ErrorKind::InvalidArgument,
                        "list length must be a nonnegative integer that fits the platform",
                    )
                })?;
                let calls = Generator::Calls {
                    len: n,
                    function: other.expect("binary native call"),
                };
                Data::List(self.heap.generate(site, calls))
            },
            Native::RecordGet | Native::RecordHas => {
                let Data::Record(record) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                let step = Step::Lookup {
                    record,
                    has: id == Native::RecordHas,
                };
                return Ok(self.native_demand(site, step, other.expect("binary native call")));
            },
            Native::RecordEntries => {
                let Data::Record(record) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                Data::List(self.heap.generate(site, Generator::Entries(record)))
            },
            Native::StringToCodePoints => {
                let Data::String(s) = data else {
                    return Err(self.mismatch(site, "string", &data));
                };
                let points = Generator::CodePoints(s.chars().collect());
                Data::List(self.heap.generate(site, points))
            },
            Native::ListConcat
            | Native::RecordFromEntries
            | Native::StringConcat
            | Native::StringFromCodePoints => {
                let Data::List(input) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                let output = match id {
                    Native::ListConcat => Output::Lists(Parts::default()),
                    Native::RecordFromEntries => Output::Fields {
                        fields: Vec::new(),
                        names: HashSet::new(),
                    },
                    Native::StringConcat => Output::Strings(String::new()),
                    Native::StringFromCodePoints => Output::Points(String::new()),
                    _ => unreachable!(),
                };
                return Ok(self.advance(
                    site,
                    Box::new(Scan {
                        input,
                        index: 0,
                        output,
                    }),
                ));
            },
        };
        Ok(Return(result))
    }

    fn advance(&mut self, site: Site, scan: Box<Scan>) -> Control {
        if let Some(value) = scan.input.get(scan.index) {
            return self.native_demand(site, Step::Member(scan), value);
        }
        Return(match scan.output {
            Output::Lists(parts) => Data::List(parts.finish(self.heap.collection_id())),
            Output::Fields { fields, .. } => {
                self.heap.allocated_buffer(size_of_val(fields.as_slice()));
                Data::Record(Record::new(self.heap.collection_id(), fields.into()))
            },
            Output::Strings(text) | Output::Points(text) => {
                self.heap.allocated_buffer(text.len());
                Data::String(text.into())
            },
        })
    }

    fn member_mismatch(&self, site: Site, index: usize, expected: &str, actual: &Data) -> Error {
        self.units.error(
            site,
            ErrorKind::TypeMismatch,
            format!(
                "expected {expected} at index {index}, found {}",
                actual.kind()
            ),
        )
    }

    fn member(&mut self, site: Site, mut scan: Box<Scan>, data: Data) -> Result<Control, Error> {
        match &mut scan.output {
            Output::Lists(parts) => {
                let Data::List(part) = data else {
                    return Err(self.member_mismatch(site, scan.index, "list", &data));
                };
                parts.push(part).ok_or_else(|| {
                    self.units.error(
                        site,
                        ErrorKind::InvalidArgument,
                        "concatenated list length exceeds the platform limit",
                    )
                })?;
            },
            Output::Fields { .. } => {
                let Data::Record(entry) = data else {
                    return Err(self.member_mismatch(site, scan.index, "record entry", &data));
                };
                let field = |name| {
                    entry.get(name).ok_or_else(|| {
                        self.units.error(
                            site,
                            ErrorKind::MissingField,
                            format!("entry {} has no field '{name}'", scan.index),
                        )
                    })
                };
                let name = field("name")?;
                let value = field("value")?;
                return Ok(self.native_demand(site, Step::Name(scan, value), name));
            },
            Output::Strings(text) => {
                let Data::String(s) = data else {
                    return Err(self.member_mismatch(site, scan.index, "string", &data));
                };
                text.push_str(&s);
            },
            Output::Points(text) => {
                let Data::Number(point) = data else {
                    return Err(self.member_mismatch(site, scan.index, "number", &data));
                };
                let ch = point
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .and_then(char::from_u32)
                    .ok_or_else(|| {
                        self.units.error(
                            site,
                            ErrorKind::InvalidArgument,
                            format!("expected a Unicode scalar value at index {}", scan.index),
                        )
                    })?;
                text.push(ch);
            },
        }
        scan.index += 1;
        Ok(self.advance(site, scan))
    }
}

impl Trace for Step {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Self::First(_, Some(other)) => other.trace(marker),
            Self::First(_, None) => {},
            Self::Lookup { record, has: _ } => record.trace(marker),
            Self::Member(scan) => scan.trace(marker),
            Self::Name(scan, value) => {
                scan.trace(marker);
                value.trace(marker);
            },
        }
    }
}

impl Trace for Scan {
    fn trace(&self, marker: &mut Marker) {
        let Self {
            input,
            index: _,
            output,
        } = self;
        input.trace(marker);
        match output {
            Output::Lists(parts) => parts.trace(marker),
            Output::Fields { fields, names: _ } => {
                for (_, value) in fields {
                    value.trace(marker);
                }
            },
            Output::Strings(_) | Output::Points(_) => {},
        }
    }
}
