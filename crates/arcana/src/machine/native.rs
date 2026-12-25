//! Native units supply functions. Each demand they make resumes on the
//! interpreter stack, so it participates in sharing, cancellation and errors.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::Arc;

use arcana_resolver::Native;
use arcana_syntax::identifier;

use super::{
    Call, Control, Data, Error, ErrorKind, Frame, List, Machine, Number, Record, Return, Site,
    Value,
};
use crate::heap::{Generator, Marker, Trace};
use crate::list::Parts;

pub(super) enum Step {
    Type,
    Error,
    ListLength,
    Generate { function: Value },
    Record { name: Value, has: bool },
    Entries,
    CodePoints,
    ConcatLists,
    FromEntries,
    ConcatStrings,
    FromCodePoints,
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
    // Destructuring a fixed-size array specifies the arity. Each operation
    // chooses its first demand and keeps only the handles needed afterwards.
    pub(super) fn start_native(&mut self, call: Call, id: Native) -> Result<Control, Error> {
        let site = call.site();
        let step = match id {
            Native::ListGenerate => {
                let [length, function] = self.native_arguments(call)?;
                return Ok(self.native_demand(site, Step::Generate { function }, length));
            },
            Native::RecordHas | Native::RecordGet => {
                let [record, name] = self.native_arguments(call)?;
                let step = Step::Record {
                    name,
                    has: id == Native::RecordHas,
                };
                return Ok(self.native_demand(site, step, record));
            },
            Native::Type => Step::Type,
            Native::Error => Step::Error,
            Native::ListLength => Step::ListLength,
            Native::ListConcat => Step::ConcatLists,
            Native::RecordEntries => Step::Entries,
            Native::RecordFromEntries => Step::FromEntries,
            Native::StringConcat => Step::ConcatStrings,
            Native::StringToCodePoints => Step::CodePoints,
            Native::StringFromCodePoints => Step::FromCodePoints,
        };
        let [value] = self.native_arguments(call)?;
        Ok(self.native_demand(site, step, value))
    }

    fn native_demand(&mut self, site: Site, step: Step, value: Value) -> Control {
        self.stack.push(Frame::Native(site, step));
        self.demand_from(site, value, "native argument demanded here")
    }

    pub(super) fn native(&mut self, site: Site, step: Step, data: Data) -> Result<Control, Error> {
        let result = match step {
            Step::Type => Data::String(data.view().type_name().into()),
            Step::Error => {
                let Data::String(message) = data else {
                    return Err(self.mismatch(site, "error message string", &data));
                };
                return Err(self
                    .units
                    .error(site, ErrorKind::ExplicitError, message.as_ref()));
            },
            Step::ListLength => {
                let Data::List(list) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                Data::Number(Number::natural(list.len()))
            },
            Step::Generate { function } => {
                let length = self.number(site, data)?;
                let n = length.as_usize().ok_or_else(|| {
                    self.units.error(
                        site,
                        ErrorKind::InvalidArgument,
                        "list length must be a nonnegative integer that fits the platform",
                    )
                })?;
                let calls = Generator::Calls { len: n, function };
                Data::List(self.heap.generate(site, calls))
            },
            Step::Record { name, has } => {
                let Data::Record(record) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                return Ok(self.native_demand(site, Step::Lookup { record, has }, name));
            },
            Step::Entries => {
                let Data::Record(record) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                Data::List(self.heap.generate(site, Generator::Entries(record)))
            },
            Step::CodePoints => {
                let Data::String(s) = data else {
                    return Err(self.mismatch(site, "string", &data));
                };
                let points = Generator::CodePoints(s.chars().collect());
                Data::List(self.heap.generate(site, points))
            },
            Step::ConcatLists => return self.scan(site, data, Output::Lists(Parts::default())),
            Step::FromEntries => {
                return self.scan(
                    site,
                    data,
                    Output::Fields {
                        fields: Vec::new(),
                        names: HashSet::new(),
                    },
                );
            },
            Step::ConcatStrings => return self.scan(site, data, Output::Strings(String::new())),
            Step::FromCodePoints => return self.scan(site, data, Output::Points(String::new())),
            Step::Lookup { record, has } => {
                let Data::String(name) = data else {
                    return Err(self.mismatch(site, "field name string", &data));
                };
                if has {
                    return Ok(Return(Data::Boolean(record.get(&name).is_some())));
                }
                return self.select(site, record, &name);
            },
            Step::Member(scan) => return self.member(site, scan, data),
            Step::Name(scan, value) => return self.name(site, scan, value, data),
        };
        Ok(Return(result))
    }

    fn name(
        &mut self,
        site: Site,
        mut scan: Box<Scan>,
        value: Value,
        data: Data,
    ) -> Result<Control, Error> {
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
        // A field can reuse an existing, arbitrarily long string. Only
        // a changed spelling needs a new retained allocation.
        let name = match identifier::normalize(&name) {
            Cow::Owned(normalized) if normalized != name.as_ref() => {
                self.heap.allocated_buffer(normalized.len());
                Arc::from(normalized)
            },
            _ => name,
        };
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
    }

    fn scan(&mut self, site: Site, data: Data, output: Output) -> Result<Control, Error> {
        let Data::List(input) = data else {
            return Err(self.mismatch(site, "list", &data));
        };
        Ok(self.advance(
            site,
            Box::new(Scan {
                input,
                index: 0,
                output,
            }),
        ))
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

impl Step {
    // Estimate work before accepting a string. Converting UTF-8 to a
    // random-access scalar buffer may require a char per input byte.
    pub(super) fn string_work(&self, bytes: usize) -> usize {
        match self {
            Self::CodePoints => bytes.saturating_mul(size_of::<char>()),
            Self::Member(scan) if matches!(scan.output, Output::Strings(_)) => bytes,
            Self::Error | Self::Name(..) | Self::Lookup { .. } => bytes,
            _ => 0,
        }
    }
}

impl Trace for Step {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Generate { function } => function.trace(marker),
            Self::Record { name, has: _ } => name.trace(marker),
            Self::Type
            | Self::Error
            | Self::ListLength
            | Self::Entries
            | Self::CodePoints
            | Self::ConcatLists
            | Self::FromEntries
            | Self::ConcatStrings
            | Self::FromCodePoints => {},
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
            Output::Fields { fields, names: _ } => fields.trace(marker),
            Output::Strings(text) | Output::Points(text) => marker.buffer(text.len()),
        }
    }
}
