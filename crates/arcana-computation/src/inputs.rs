//! Derive every environment projection from the code the machine will run.
//! Lexical links are reads, never structural children.

use std::sync::Arc;

use super::{
    Action, CapturePlan, CodeEntry, CodeId, Continuation, Form, Operand, Template, captures,
};

enum Visit<'a> {
    Enter(CodeId),
    Member(&'a mut Operand),
    Delay(&'a mut Template),
    Resume(&'a mut CapturePlan, &'a mut Continuation),
    Finish(&'a mut CapturePlan, usize),
}

pub(super) fn analyze(root: &mut Template, code: &mut [CodeEntry]) -> captures::Uses {
    use Visit::*;
    let mut uses = captures::Builder::default();
    // A child has one structural parent. Take its action on first visit
    // so pending work can borrow plan slots in the enclosing actions.
    let mut actions: Vec<_> = code.iter_mut().map(|c| Some(&mut c.action)).collect();
    let mut stack = vec![Delay(root)];
    while let Some(visit) = stack.pop() {
        match visit {
            Finish(plan, start) => *plan = uses.plan(start),
            Member(Operand::Reuse(local)) => uses.read(*local),
            Member(Operand::Delay(t)) => stack.push(Delay(t)),
            Delay(t) => {
                stack.push(Finish(&mut t.captures, uses.position()));
                stack.push(Enter(t.code));
            },
            Enter(id) => match actions[id.0].take().expect("one parent per code entry") {
                Action::Force(local) => uses.read(*local),
                Action::Return(Form::List(items)) => {
                    stack.extend(items.iter_mut().rev().map(Member))
                },
                Action::Return(Form::Record(fields)) => {
                    stack.extend(fields.iter_mut().rev().map(|(_, v)| Member(v)))
                },
                Action::Return(Form::Arcanum(value)) => stack.push(Member(value)),
                Action::Return(Form::Function(f)) => {
                    // Include declarations in this interval to exclude
                    // parameters from the closure's outer inputs.
                    let f = Arc::make_mut(f);
                    stack.push(Finish(&mut f.captures, uses.position()));
                    for &name in &f.parameters {
                        uses.declare(name);
                    }
                    stack.push(Enter(f.body));
                },
                Action::LetRec {
                    definitions,
                    body,
                    save,
                } => {
                    for (name, _) in &*definitions {
                        uses.declare(*name);
                    }
                    // The body gets a separate projection. Every definition
                    // can capture any of the names in the group.
                    stack.extend(definitions.iter_mut().rev().map(|(_, rhs)| Delay(rhs)));
                    stack.push(Finish(save, uses.position()));
                    stack.push(Enter(*body));
                },
                Action::Eval { first, save, then } => {
                    stack.push(Resume(save, then));
                    stack.push(Enter(*first));
                },
                Action::Load { .. }
                | Action::Return(
                    Form::Boolean(_) | Form::Null | Form::Integer(_) | Form::String(_),
                ) => {},
            },
            Resume(save, then) => {
                // The first input has finished. Save only the remaining reads.
                stack.push(Finish(save, uses.position()));
                match then {
                    Continuation::Apply(args) => {
                        let args = Arc::make_mut(args);
                        stack.extend(args.operands.iter_mut().rev().map(Member));
                    },
                    Continuation::Branch { yes, no } => {
                        stack.push(Enter(*no));
                        stack.push(Enter(*yes));
                    },
                    Continuation::Index(right)
                    | Continuation::ShortCircuit { right, .. }
                    | Continuation::Equal { right, .. }
                    | Continuation::Arithmetic { right, .. }
                    | Continuation::Order { right, .. } => stack.push(Enter(*right)),
                    Continuation::Select(_)
                    | Continuation::Negate
                    | Continuation::Not
                    | Continuation::Decipher => {},
                }
            },
        }
    }
    debug_assert!(actions.iter().all(Option::is_none));
    for entry in code {
        entry.capture_count = capture_count(&entry.action);
        if let Action::Eval {
            then: Continuation::Apply(args),
            ..
        } = &mut entry.action
        {
            let args = Arc::make_mut(args);
            args.capture_count = args.operands.iter().map(operand_count).sum();
        }
    }
    uses.finish()
}

fn operand_count(op: &Operand) -> usize {
    match op {
        Operand::Reuse(_) => 0,
        Operand::Delay(template) => template.captures.len(),
    }
}

// Each total combines plans for disjoint intervals. Even repeated locals
// use distinct read events, so no total can exceed the event table length.
fn capture_count(action: &Action) -> usize {
    match action {
        Action::Return(form) => match form {
            Form::List(items) => items.iter().map(operand_count).sum(),
            Form::Record(fields) => fields.iter().map(|(_, op)| operand_count(op)).sum(),
            Form::Function(lambda) => lambda.captures.len(),
            Form::Arcanum(value) => operand_count(value),
            Form::Null | Form::Boolean(_) | Form::String(_) | Form::Integer(_) => 0,
        },
        Action::LetRec {
            definitions, save, ..
        } => {
            definitions
                .iter()
                .map(|(_, rhs)| rhs.captures.len())
                .sum::<usize>()
                + save.len()
        },
        Action::Eval { save, .. } => save.len(),
        Action::Load { .. } | Action::Force(_) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Unit, lower};
    use arcana_parser::Parser;
    use arcana_semantics::analyze;
    use arcana_source::SourceText;

    #[test]
    fn rebuilding_after_an_operand_edit_updates_every_enclosing_plan_and_count() {
        let source = SourceText::new("|f, x, y| || f([x, x])");
        let ast = Parser::new(&source).parse().unwrap();
        let mut unit = lower(&analyze(&ast).unwrap());
        let Action::Return(Form::Function(outer)) = &unit[unit.root.code].action else {
            panic!()
        };
        let &[f, x, y] = outer.parameters.as_ref() else {
            panic!()
        };
        let closure = outer.body;
        let check = |unit: &Unit, expected: &[crate::Local]| {
            let Action::Return(Form::Function(inner)) = &unit[closure].action else {
                panic!()
            };
            let names = || expected.iter().copied();
            assert!(
                unit.captures(inner.captures)
                    .eq([f].into_iter().chain(names()))
            );
            assert_eq!(unit[closure].capture_count(), 1 + expected.len());
            let Action::Eval {
                save,
                then: Continuation::Apply(args),
                ..
            } = &unit[inner.body].action
            else {
                panic!()
            };
            assert!(unit.captures(*save).eq(names()));
            assert_eq!(unit[inner.body].capture_count(), expected.len());
            assert_eq!(args.capture_count(), expected.len());
            let [Operand::Delay(list)] = args.operands() else {
                panic!()
            };
            assert!(unit.captures(list.captures).eq(names()));
            (list.code, inner.clone(), args.clone())
        };

        // Keep the shared descriptors alive while rebuilding the unit.
        let (list, old_closure, old_args) = check(&unit, &[x]);
        // Change one use without changing any source ranges or plans.
        let Action::Return(Form::List(items)) = &mut unit.code[list.0].action else {
            panic!()
        };
        items[1] = Operand::Reuse(y);
        let edited = Unit::from_code(unit.source, unit.root, unit.code, unit.sites);
        check(&edited, &[x, y]);
        assert_eq!(old_closure.captures.len(), 2);
        assert_eq!(old_args.capture_count(), 1);
    }
}
