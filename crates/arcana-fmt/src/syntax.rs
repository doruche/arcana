//! Syntax selects break points. Every token comes from the lexical stream.
//! A gap consumes just the trivia between two consecutive tokens, so a
//! comment can live inside an empty container or between an operator and
//! its operand without attaching it to an expression.

use arcana_syntax::ast::{Expr, ExprKind};
use arcana_syntax::{Lexeme, TokenKind, UnaryOp};

use crate::layout::{Document, Item};

#[derive(Clone, Copy)]
enum Gap {
    Start,
    Finish,
    Tight,
    Space,
    Soft,
    Line,
    Member,
    Hard,
}

enum Step<'a> {
    Expression(Expr<'a>),
    Token,
    Between(Gap),
    Value(Expr<'a>),
    Begin,
    Then,
    End,
    Indent,
    Dedent,
    Separator(Gap),
}

pub(super) fn document<'src>(
    root: Expr<'_>,
    lexemes: &[Lexeme<'src>],
) -> (Document<'src>, &'static str) {
    let mut input = Input {
        rest: lexemes,
        newline: None,
    };
    let mut doc = Document::default();
    let mut stack = vec![Step::Expression(root)];
    input.gap(Gap::Start, &mut doc);
    while let Some(step) = stack.pop() {
        match step {
            Step::Expression(expr) => {
                // Describe each form in source order, then run those steps
                // before resuming the parent, without recursive calls.
                let start = stack.len();
                expression(&mut stack, expr);
                stack[start..].reverse();
            },
            Step::Token => input.token(&mut doc),
            Step::Value(value) => {
                // Comments between a label and its value introduce a
                // continuation. Keep the entire value at that indentation.
                if input.comment_before_token() {
                    doc.push(Item::Indent);
                    stack.push(Step::Dedent);
                    input.gap(Gap::Space, &mut doc);
                } else if matches!(value.kind(), ExprKind::Lambda { .. } | ExprKind::Group(_)) {
                    input.gap(Gap::Space, &mut doc);
                } else {
                    doc.push(Item::Continue { indent: true });
                    stack.push(Step::End);
                    input.gap(Gap::Line, &mut doc);
                }
                stack.push(Step::Expression(value));
            },
            Step::Between(gap) => input.gap(gap, &mut doc),
            Step::Begin => doc.push(Item::Begin),
            Step::Then => doc.push(Item::Continue { indent: false }),
            Step::End => doc.push(Item::End),
            Step::Indent => doc.push(Item::Indent),
            Step::Dedent => doc.push(Item::Dedent),
            Step::Separator(gap) => input.separator(gap, &mut doc),
        }
    }
    input.gap(Gap::Finish, &mut doc);
    debug_assert!(input.rest.is_empty());
    (doc, input.newline.unwrap_or("\n"))
}

fn expression<'a>(steps: &mut Vec<Step<'a>>, expr: Expr<'a>) {
    use Gap::*;
    use Step::{Begin, Between, Dedent, End, Expression as Child, Indent, Token, Value};

    match expr.kind() {
        ExprKind::Identifier(_)
        | ExprKind::Number
        | ExprKind::String(_)
        | ExprKind::Boolean(_)
        | ExprKind::Null
        | ExprKind::SourceRef(_) => steps.push(Token),
        ExprKind::Group(inner) => enclosed(steps, inner),
        ExprKind::List(items) => members(steps, items, Soft, |s, item| s.push(Child(item))),
        ExprKind::Record(fields) => members(steps, fields, Line, |s, field| {
            s.extend([Token, Between(Tight), Token, Value(field.value())]);
        }),
        ExprKind::Prefix { op, operand } => {
            let gap = if op == UnaryOp::Negate { Tight } else { Space };
            steps.extend([Token, Between(gap), Child(operand)]);
        },
        ExprKind::Binary { left, right, .. } => {
            steps.extend([
                Begin,
                Child(left),
                Indent,
                Between(Line),
                Token,
                Between(Space),
                Child(right),
                Dedent,
                End,
            ]);
        },
        ExprKind::Call { callee, arguments } => {
            steps.extend([Child(callee), Between(Tight)]);
            // A single delimited argument can supply its own break points.
            // Respect a comma or comment on either side of the argument.
            if arguments.len() == 1
                && let Some(arg) = arguments.clone().next()
                && delimited(arg)
                && plain_call(expr, callee, arg)
            {
                steps.extend([Token, Between(Tight), Child(arg), Between(Tight), Token]);
            } else {
                members(steps, arguments, Soft, |s, arg| s.push(Child(arg)));
            }
        },
        ExprKind::FieldAccess { record, .. } => {
            steps.extend([
                Begin,
                Child(record),
                Indent,
                Between(Soft),
                Token,
                Between(Tight),
                Token,
                Dedent,
                End,
            ]);
        },
        ExprKind::Index { collection, index } => {
            steps.extend([Child(collection), Between(Tight)]);
            enclosed(steps, index);
        },
        ExprKind::Lambda { parameters, body } => {
            steps.push(Begin);
            members(steps, parameters, Soft, |s, _| s.push(Token));
            if delimited(body) {
                steps.push(Value(body));
            } else {
                steps.extend([Indent, Between(Line), Child(body), Dedent]);
            }
            steps.push(End);
        },
        ExprKind::If { .. } => {
            // An else-if chain shares one indentation level. Each test
            // and its consequent can still fit together independently.
            steps.push(Begin);
            let mut tail = expr;
            while let ExprKind::If {
                condition,
                consequent,
                alternative,
            } = tail.kind()
            {
                steps.extend([
                    Token,
                    Value(condition),
                    Step::Then,
                    Between(Line),
                    Token,
                    Value(consequent),
                    End,
                    Between(Line),
                    Token,
                    Between(Space),
                ]);
                tail = alternative;
            }
            steps.extend([Child(tail), End]);
        },
        ExprKind::Where { body, definitions } => {
            let gap = match body.kind() {
                // These scopes enclose the whole if or lambda, even when
                // the last branch or body could take a where of its own.
                ExprKind::If { .. } | ExprKind::Lambda { .. } => Hard,
                ExprKind::Binary { .. } | ExprKind::Call { .. } | ExprKind::Where { .. } => Line,
                _ => Space,
            };
            steps.extend([Begin, Child(body), Between(gap), Token, Between(Space)]);
            members(steps, definitions, Line, |s, def| {
                s.extend([Token, Between(Space), Token, Value(def.value())]);
            });
            steps.push(End);
        },
    }
}

fn delimited(expr: Expr<'_>) -> bool {
    match expr.kind() {
        ExprKind::Group(_) | ExprKind::Record(_) | ExprKind::List(_) => true,
        ExprKind::Call { mut arguments, .. } => {
            // Avoid an unbounded line of nested call openers.
            arguments.len() != 1
                || !matches!(arguments.next().unwrap().kind(), ExprKind::Call { .. })
        },
        ExprKind::Prefix { operand, .. } => {
            matches!(operand.kind(), ExprKind::Record(_) | ExprKind::List(_))
        },
        _ => false,
    }
}

fn plain_call(call: Expr<'_>, callee: Expr<'_>, arg: Expr<'_>) -> bool {
    let start = call.range().start;
    let before = &call.text()[callee.range().end - start..arg.range().start - start];
    let after = &call.text()[arg.range().end - start..];
    before.trim() == "(" && after.trim() == ")"
}

fn enclosed<'a>(steps: &mut Vec<Step<'a>>, inner: Expr<'a>) {
    use Step::*;
    steps.extend([
        Begin,
        Token,
        Indent,
        Between(Gap::Soft),
        Expression(inner),
        Between(Gap::Soft),
        Dedent,
        Token,
        End,
    ]);
}

fn members<'a, T>(
    steps: &mut Vec<Step<'a>>,
    items: impl ExactSizeIterator<Item = T>,
    edge: Gap,
    mut member: impl FnMut(&mut Vec<Step<'a>>, T),
) {
    use Step::*;
    steps.extend([Begin, Token, Indent]);
    if items.len() == 0 {
        steps.push(Between(Gap::Tight));
    } else {
        steps.push(Between(edge));
        for (i, item) in items.enumerate() {
            if i > 0 {
                steps.push(Separator(Gap::Member));
            }
            member(steps, item);
        }
        steps.push(Separator(edge));
    }
    steps.extend([Dedent, Token, End]);
}

struct Input<'a, 'src> {
    rest: &'a [Lexeme<'src>],
    newline: Option<&'static str>,
}

impl<'src> Input<'_, 'src> {
    fn token(&mut self, doc: &mut Document<'src>) {
        let Some(Lexeme::Token(token)) = self.rest.split_off_first() else {
            unreachable!("syntax and token stream must agree")
        };
        doc.push(Item::Text(token.text()));
    }

    fn comment_before_token(&self) -> bool {
        matches!(
            self.rest
                .iter()
                .find(|event| !matches!(event, Lexeme::Whitespace { .. })),
            Some(Lexeme::LineComment { .. })
        )
    }

    fn separator(&mut self, gap: Gap, doc: &mut Document<'src>) {
        let comma = self.rest.iter().find_map(|event| match event {
            Lexeme::Token(token) => Some(token.kind()),
            _ => None,
        }) == Some(TokenKind::Comma);
        if !matches!(gap, Gap::Member) {
            if comma {
                doc.push(Item::Force);
            } else {
                doc.push(Item::TrailingComma);
            }
        }
        // Keep the comma with its member, even if written on the next
        // line after a comment. Preserve comments on both sides in order.
        if comma {
            doc.push(Item::Text(","));
        }
        self.trivia(gap, doc, comma);
    }

    fn gap(&mut self, gap: Gap, doc: &mut Document<'src>) {
        self.trivia(gap, doc, false);
    }

    fn trivia(&mut self, gap: Gap, doc: &mut Document<'src>, mut comma: bool) {
        let mut lines = 0;
        let mut comment = false;
        while let Some(event) = self.rest.first() {
            match *event {
                Lexeme::Token(token) if comma => {
                    debug_assert_eq!(token.kind(), TokenKind::Comma);
                    comma = false;
                },
                Lexeme::Token(_) => break,
                Lexeme::Whitespace { text, .. } => {
                    lines = lines.max(self.line_breaks(text));
                },
                Lexeme::LineComment { text, .. } => {
                    if comment || !matches!(gap, Gap::Start) {
                        if lines == 0 {
                            doc.push(Item::Text(" "));
                        } else {
                            doc.push(Item::Hard);
                            if lines > 1 {
                                doc.push(Item::Hard);
                            }
                        }
                    }
                    doc.push(Item::Text(text));
                    comment = true;
                    lines = 0;
                },
            }
            self.rest = &self.rest[1..];
        }

        if comment || matches!(gap, Gap::Finish) {
            doc.push(Item::Hard);
            if lines > 1 && !matches!(gap, Gap::Finish) {
                doc.push(Item::Hard);
            }
            return;
        }
        match gap {
            Gap::Start | Gap::Tight => {},
            Gap::Space => doc.push(Item::Text(" ")),
            Gap::Soft => doc.push(Item::Line("")),
            Gap::Member if lines > 1 => {
                doc.push(Item::Hard);
                doc.push(Item::Hard);
            },
            Gap::Line | Gap::Member => doc.push(Item::Line(" ")),
            Gap::Hard | Gap::Finish => doc.push(Item::Hard),
        }
    }

    fn line_breaks(&mut self, text: &str) -> usize {
        let mut lines = 0;
        let mut bytes = text.bytes().peekable();
        while let Some(byte) = bytes.next() {
            let ending = match byte {
                b'\r' if bytes.next_if_eq(&b'\n').is_some() => "\r\n",
                b'\r' => "\r",
                b'\n' => "\n",
                _ => continue,
            };
            self.newline.get_or_insert(ending);
            lines += 1;
        }
        lines
    }
}
