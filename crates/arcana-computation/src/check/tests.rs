//! Edit a valid tree, then use the same finalization path as a producer
//! rewriting code before publication.

use std::sync::Arc;

use super::*;
use crate::{SiteId, Unit, lower};
use arcana_parser::Parser;
use arcana_semantics::analyze;

fn rewrite(input: &str, edit: impl FnOnce(&mut Unit)) -> Unit {
    let ast = Parser::new(&SourceText::new(input)).parse().unwrap();
    let mut unit = lower(&analyze(&ast).unwrap());
    edit(&mut unit);
    Unit::from_code(unit.source, unit.root, unit.code, unit.sites)
}

fn action<'a>(unit: &'a mut Unit, text: &str) -> &'a mut Action {
    let id = unit
        .entries()
        .find(|(_, entry)| unit.text(&unit[entry.site].range) == text)
        .unwrap()
        .0;
    &mut unit.code[id.0].action
}

fn parameters<'a>(unit: &'a mut Unit, text: &str) -> &'a mut [Local] {
    let Action::Return(Form::Function(lambda)) = action(unit, text) else {
        panic!()
    };
    &mut Arc::make_mut(lambda).parameters
}

#[test]
fn the_body_can_precede_its_declarations_in_storage() {
    let unit = rewrite("|x| || x", |unit| {
        let root = unit.root.code;
        let Action::Return(Form::Function(outer)) = &mut unit.code[root.0].action else {
            panic!()
        };
        let body = std::mem::replace(&mut Arc::make_mut(outer).body, root);
        unit.code.swap(root.0, body.0);
        unit.root.code = body;
    });
    let Action::Return(Form::Function(outer)) = &unit[unit.root.code].action else {
        panic!()
    };
    let Action::Return(Form::Function(inner)) = &unit[outer.body].action else {
        panic!()
    };
    assert!(
        unit.captures(inner.captures)
            .eq(outer.parameters.iter().copied())
    );
}

#[test]
#[should_panic(expected = "read outside lexical scope")]
fn force_cannot_read_a_sibling_parameter() {
    rewrite("[|x| x, || null]", |unit| {
        let x = parameters(unit, "|x| x")[0];
        *action(unit, "null") = Action::Force(x);
    });
}

#[test]
#[should_panic(expected = "read outside lexical scope")]
fn reuse_cannot_read_a_sibling_parameter_at_the_same_depth() {
    rewrite("[|x| x, |y| [y]]", |unit| {
        let x = parameters(unit, "|x| x")[0];
        *action(unit, "[y]") = Action::Return(Form::List(vec![Operand::Reuse(x)]));
    });
}

#[test]
#[should_panic(expected = "duplicate local")]
fn disjoint_groups_still_need_fresh_locals() {
    rewrite("[|x| null, |y| null]", |unit| {
        let x = parameters(unit, "|x| null")[0];
        parameters(unit, "|y| null")[0] = x;
    });
}

#[test]
#[should_panic(expected = "out of declaration order")]
fn locals_follow_group_order() {
    let input = "|x, y| null";
    rewrite(input, |unit| parameters(unit, input).swap(0, 1));
}

#[test]
#[should_panic(expected = "out of declaration order")]
fn locals_follow_enclosing_groups_even_when_unused() {
    let input = "|x| |y| null";
    rewrite(input, |unit| {
        let x = parameters(unit, input)[0];
        let y = parameters(unit, "|y| null")[0];
        parameters(unit, input)[0] = y;
        parameters(unit, "|y| null")[0] = x;
    });
}

#[test]
#[should_panic(expected = "repeated code entry")]
fn siblings_cannot_share_code() {
    let input = "[0, 1]";
    rewrite(input, |unit| {
        let Action::Return(Form::List(items)) = action(unit, input) else {
            panic!()
        };
        items[1] = items[0];
    });
}

#[test]
#[should_panic(expected = "repeated code entry")]
fn structural_cycles_are_invalid() {
    rewrite("|| null", |unit| {
        let root = unit.root();
        *action(unit, "null") = Action::Return(Form::Arcanum(Operand::Delay(root)));
    });
}

#[test]
#[should_panic(expected = "detached code entry")]
fn every_entry_must_be_reachable() {
    rewrite("|| null", |unit| {
        *action(unit, "|| null") = Action::Return(Form::Null);
    });
}

#[test]
#[should_panic(expected = "invalid code ID")]
fn missing_entry() {
    rewrite("null", |unit| unit.root.code = CodeId(unit.code.len()));
}

#[test]
#[should_panic(expected = "invalid operation site")]
fn missing_operation_site() {
    rewrite("null", |unit| {
        unit.code[unit.root.code.0].site = SiteId(unit.sites.len())
    });
}

#[test]
#[should_panic(expected = "invalid template origin")]
fn missing_origin_on_a_delayed_definition() {
    let input = "x where { x = null }";
    rewrite(input, |unit| {
        let missing = SiteId(unit.sites.len());
        let Action::LetRec { definitions, .. } = action(unit, input) else {
            panic!()
        };
        definitions[0].1.origin = missing;
    });
}

#[test]
#[should_panic(expected = "invalid source site range")]
fn sites_cannot_split_a_scalar() {
    rewrite(r#""猫""#, |unit| {
        unit.sites[unit.root.origin.0].range = 0..2
    });
}

#[test]
#[should_panic(expected = "invalid integer range")]
fn an_integer_range_must_select_digits() {
    rewrite(" 007", |unit| {
        *action(unit, "007") = Action::Return(Form::Integer(0..4));
    });
}

#[test]
#[should_panic(expected = "invalid source reference range")]
fn load_uses_the_contents_between_delimiters() {
    rewrite("<abc>", |unit| {
        *action(unit, "<abc>") = Action::Load { content: 0..5 };
    });
}

#[test]
#[should_panic(expected = "invalid source reference range")]
fn load_cannot_span_two_references() {
    rewrite("[<a>, <b>]", |unit| {
        *action(unit, "<a>") = Action::Load { content: 2..8 };
    });
}
