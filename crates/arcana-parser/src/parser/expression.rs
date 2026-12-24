mod members;

use arcana_diagnostics::Diagnostic;
use arcana_source::TextRange;
use arcana_syntax::ast::storage::{Definition, Expr, ExprKind, Field, Id};
use arcana_syntax::ast::{BinaryOp, UnaryOp};
use arcana_syntax::{Token, TokenKind};

use super::{ParseResult, Parser, operator};
use crate::lexer::Scan;

/// A suspended expression waiting for exactly one child.
enum Frame {
    Group {
        start: usize,
    },
    Prefix {
        start: usize,
        op: UnaryOp,
    },
    Binary {
        left: Id,
        op: BinaryOp,
        power: u8,
    },
    Index {
        collection: Id,
    },
    Lambda {
        start: usize,
        parameters: Vec<TextRange>,
    },
    Condition {
        start: usize,
    },
    Consequent {
        start: usize,
        condition: Id,
    },
    Alternative {
        start: usize,
        condition: Id,
        consequent: Id,
    },
    Element {
        start: usize,
        elements: Vec<Id>,
    },
    Argument {
        callee: Id,
        arguments: Vec<Id>,
    },
    Field {
        start: usize,
        fields: Vec<Field>,
        name: TextRange,
    },
    Definition {
        body: Id,
        definitions: Vec<Definition>,
        name: TextRange,
    },
}

impl Frame {
    /// The binding power required to extend the child being parsed.
    fn minimum(&self) -> u8 {
        match self {
            Self::Binary { power, .. } => power + 1,
            Self::Prefix {
                op: UnaryOp::Not, ..
            } => operator::NOT,
            Self::Prefix { .. } => operator::PREFIX,
            Self::Lambda { .. } | Self::Alternative { .. } => operator::BODY,
            _ => 0,
        }
    }
}

enum Step {
    NeedChild(Frame),
    HaveLeft { id: Id, last_binary: Option<u8> },
}

impl<'src, F: FnMut(Token<'src>)> Parser<'src, F> {
    /// Pratt parsing with an explicit stack. A delimiter or a weaker operator
    /// finishes the current child and returns it to its enclosing frame.
    pub(super) fn expression(&mut self) -> ParseResult<Id> {
        let mut stack = Vec::new();
        let mut step = self.primary()?;
        loop {
            step = match step {
                Step::NeedChild(frame) => {
                    stack.push(frame);
                    self.primary()?
                },
                Step::HaveLeft { id, last_binary } => {
                    let minimum = stack.last().map_or(0, Frame::minimum);
                    if let Some(next) = self.extend(id, last_binary, minimum)? {
                        next
                    } else if let Some(frame) = stack.pop() {
                        self.resume(frame, id)?
                    } else {
                        return Ok(id);
                    }
                },
            };
        }
    }

    fn complete(&mut self, range: TextRange, kind: ExprKind) -> Step {
        Step::HaveLeft {
            id: self.tree.push(Expr { range, kind }),
            last_binary: None,
        }
    }

    fn primary(&mut self) -> ParseResult<Step> {
        match *self.peek()? {
            Scan::LessThan { start } => {
                let token = self.lexer.finish_source_ref(start)?;
                self.cache(Scan::Token(token, None));
            },
            Scan::Eof(_) => return Err(self.error("expected an expression")),
            Scan::Token(..) => {},
        }
        let (token, string) = self.take_token();
        let range = token.range;
        let start = range.start;
        let prefix = |op| Step::NeedChild(Frame::Prefix { start, op });
        let step = match token.kind {
            TokenKind::Identifier => self.complete(range, ExprKind::Identifier),
            TokenKind::NumberLiteral => self.complete(range, ExprKind::Number),
            TokenKind::StringLiteral => self.complete(
                range,
                ExprKind::String(string.expect("decoded string literal")),
            ),
            TokenKind::True | TokenKind::False => {
                self.complete(range, ExprKind::Boolean(token.kind == TokenKind::True))
            },
            TokenKind::Null => self.complete(range, ExprKind::Null),
            TokenKind::SourceRef => {
                let content = start + 1..range.end - 1;
                self.complete(range, ExprKind::SourceRef { content })
            },
            TokenKind::LParen => Step::NeedChild(Frame::Group { start }),
            TokenKind::LBrace => self.record(start, Vec::new())?,
            TokenKind::LBracket => self.list(start, Vec::new())?,
            TokenKind::Minus => prefix(UnaryOp::Negate),
            TokenKind::Not => prefix(UnaryOp::Not),
            TokenKind::Arcanum => prefix(UnaryOp::Arcanum),
            TokenKind::Decipher => prefix(UnaryOp::Decipher),
            TokenKind::Pipe => Step::NeedChild(Frame::Lambda {
                start,
                parameters: self.parameters()?,
            }),
            TokenKind::If => Step::NeedChild(Frame::Condition { start }),
            _ => return Err(Diagnostic::error("expected an expression", range)),
        };
        Ok(step)
    }

    fn extend(
        &mut self,
        left: Id,
        last_binary: Option<u8>,
        minimum: u8,
    ) -> ParseResult<Option<Step>> {
        let kind = match *self.peek()? {
            Scan::Token(ref token, _) => token.kind,
            Scan::LessThan { start } => {
                let token = self.lexer.finish_comparison(start);
                let kind = token.kind;
                self.cache(Scan::Token(token, None));
                kind
            },
            Scan::Eof(_) => return Ok(None),
        };
        // Postfix operators bind more tightly than any pending frame.
        let step = match kind {
            TokenKind::LParen => {
                self.bump();
                self.call(left, Vec::new())?
            },
            TokenKind::LBracket => {
                self.bump();
                Step::NeedChild(Frame::Index { collection: left })
            },
            TokenKind::Dot => {
                self.bump();
                let name = self.name()?;
                let range = self.tree[left].range.start..name.end;
                self.complete(range, ExprKind::FieldAccess { record: left, name })
            },
            TokenKind::Where if operator::WHERE >= minimum => {
                self.bump();
                self.expect(TokenKind::LBrace, "'{' after 'where'")?;
                self.scope(left, Vec::new())?
            },
            _ => {
                let Some((op, power)) = operator::binary(kind) else {
                    return Ok(None);
                };
                if power < minimum {
                    return Ok(None);
                }
                if matches!(power, operator::EQUALITY | operator::COMPARISON)
                    && last_binary == Some(power)
                {
                    return Err(self.error(
                        "parentheses required around chained comparisons or equality tests",
                    ));
                }
                self.bump();
                Step::NeedChild(Frame::Binary { left, op, power })
            },
        };
        Ok(Some(step))
    }

    fn resume(&mut self, frame: Frame, child: Id) -> ParseResult<Step> {
        let end = self.tree[child].range.end;
        let step = match frame {
            Frame::Group { start } => {
                let end = self.expect(TokenKind::RParen, "')'")?.end;
                self.complete(start..end, ExprKind::Group(child))
            },
            Frame::Prefix { start, op } => {
                self.complete(start..end, ExprKind::Prefix { op, operand: child })
            },
            Frame::Binary { left, op, power } => {
                let range = self.tree[left].range.start..end;
                let kind = ExprKind::Binary {
                    op,
                    left,
                    right: child,
                };
                Step::HaveLeft {
                    id: self.tree.push(Expr { range, kind }),
                    last_binary: Some(power),
                }
            },
            Frame::Index { collection } => {
                let end = self.expect(TokenKind::RBracket, "']'")?.end;
                let range = self.tree[collection].range.start..end;
                self.complete(
                    range,
                    ExprKind::Index {
                        collection,
                        index: child,
                    },
                )
            },
            Frame::Lambda { start, parameters } => self.complete(
                start..end,
                ExprKind::Lambda {
                    parameters,
                    body: child,
                },
            ),
            Frame::Condition { start } => {
                self.expect(TokenKind::Then, "'then'")?;
                Step::NeedChild(Frame::Consequent {
                    start,
                    condition: child,
                })
            },
            Frame::Consequent { start, condition } => {
                self.expect(TokenKind::Else, "'else'")?;
                Step::NeedChild(Frame::Alternative {
                    start,
                    condition,
                    consequent: child,
                })
            },
            Frame::Alternative {
                start,
                condition,
                consequent,
            } => self.complete(
                start..end,
                ExprKind::If {
                    condition,
                    consequent,
                    alternative: child,
                },
            ),
            Frame::Element {
                start,
                mut elements,
            } => {
                elements.push(child);
                self.list(start, elements)?
            },
            Frame::Argument {
                callee,
                mut arguments,
            } => {
                arguments.push(child);
                self.call(callee, arguments)?
            },
            Frame::Field {
                start,
                mut fields,
                name,
            } => {
                fields.push(Field { name, value: child });
                self.record(start, fields)?
            },
            Frame::Definition {
                body,
                mut definitions,
                name,
            } => {
                definitions.push(Definition { name, value: child });
                self.scope(body, definitions)?
            },
        };
        Ok(step)
    }
}
