use arcana_diagnostics::Diagnostic;
use arcana_source::TextRange;
use arcana_syntax::ast::UnaryOp;
use arcana_syntax::ast::storage::{Expr, ExprKind};
use arcana_syntax::{Token, TokenKind};

use super::{ParseResult, Parser, operator};
use crate::lexer::Scan;

impl<'src, F: FnMut(Token<'src>)> Parser<'src, F> {
    fn peek_operator(&mut self) -> ParseResult<Option<TokenKind>> {
        match *self.peek()? {
            Scan::Token(ref token, _) => Ok(Some(token.kind)),
            Scan::LessThan { start } => {
                let token = self.lexer.finish_comparison(start);
                let kind = token.kind;
                self.cache(Scan::Token(token, None));
                Ok(Some(kind))
            },
            Scan::Eof(_) => Ok(None),
        }
    }

    pub(super) fn expression(&mut self, minimum: u8) -> ParseResult<Expr> {
        let mut left = self.primary()?;
        let mut last_binary = None;
        while let Some(kind) = self.peek_operator()? {
            let start = left.range.start;
            match kind {
                TokenKind::LParen | TokenKind::Dot | TokenKind::LBracket
                    if operator::POSTFIX >= minimum =>
                {
                    self.bump();
                    left = self.postfix(left, kind)?;
                },
                TokenKind::Where if operator::WHERE >= minimum => {
                    self.bump();
                    self.expect(TokenKind::LBrace, "'{' after 'where'")?;
                    last_binary = None;
                    let (definitions, end) =
                        self.members(TokenKind::RBrace, "'}'", Self::definition)?;
                    left = Expr {
                        kind: ExprKind::Where {
                            body: Box::new(left),
                            definitions,
                        },
                        range: start..end,
                    };
                },
                _ => {
                    let Some((op, power)) = operator::binary(kind) else {
                        break;
                    };
                    if power < minimum {
                        break;
                    }
                    if matches!(power, operator::EQUALITY | operator::COMPARISON)
                        && last_binary == Some(power)
                    {
                        return Err(self.error(
                            "parentheses required around chained comparisons or equality tests",
                        ));
                    }
                    self.bump();
                    let right = self.expression(power + 1)?;
                    left = Expr {
                        range: start..right.range.end,
                        kind: ExprKind::Binary {
                            op,
                            left: Box::new(left),
                            right: Box::new(right),
                        },
                    };
                    last_binary = Some(power);
                },
            }
        }
        Ok(left)
    }

    fn primary(&mut self) -> ParseResult<Expr> {
        match *self.peek()? {
            Scan::LessThan { start } => {
                let token = self.lexer.finish_source_ref(start)?;
                self.cache(Scan::Token(token, None));
            },
            Scan::Eof(_) => return Err(self.error("expected an expression")),
            Scan::Token(..) => {},
        }
        let (token, string) = self.take_token();
        let kind = token.kind;
        let mut range = token.range;
        let kind = match kind {
            TokenKind::Identifier => ExprKind::Identifier,
            TokenKind::NumberLiteral => ExprKind::Number,
            TokenKind::StringLiteral => ExprKind::String(string.expect("decoded string literal")),
            TokenKind::True | TokenKind::False => ExprKind::Boolean(kind == TokenKind::True),
            TokenKind::Null => ExprKind::Null,
            TokenKind::SourceRef => ExprKind::SourceRef {
                content: range.start + 1..range.end - 1,
            },
            TokenKind::LParen => {
                let inner = self.expression(0)?;
                range.end = self.expect(TokenKind::RParen, "')'")?.end;
                ExprKind::Group(Box::new(inner))
            },
            TokenKind::LBrace => {
                let (fields, end) = self.members(TokenKind::RBrace, "'}'", Self::field)?;
                range.end = end;
                ExprKind::Record(fields)
            },
            TokenKind::LBracket => {
                let (elements, end) =
                    self.members(TokenKind::RBracket, "']'", |parser| parser.expression(0))?;
                range.end = end;
                ExprKind::List(elements)
            },
            TokenKind::Minus => self.prefix(UnaryOp::Negate, operator::PREFIX, &mut range)?,
            TokenKind::Not => self.prefix(UnaryOp::Not, operator::NOT, &mut range)?,
            TokenKind::Arcanum => self.prefix(UnaryOp::Arcanum, operator::PREFIX, &mut range)?,
            TokenKind::Decipher => self.prefix(UnaryOp::Decipher, operator::PREFIX, &mut range)?,
            TokenKind::Pipe => {
                let (parameters, _) = self.members(TokenKind::Pipe, "'|'", Self::name)?;
                let body = self.expression(operator::BODY)?;
                range.end = body.range.end;
                ExprKind::Lambda {
                    parameters,
                    body: Box::new(body),
                }
            },
            TokenKind::If => {
                let condition = self.expression(0)?;
                self.expect(TokenKind::Then, "'then'")?;
                let consequent = self.expression(0)?;
                self.expect(TokenKind::Else, "'else'")?;
                let alternative = self.expression(operator::BODY)?;
                range.end = alternative.range.end;
                ExprKind::If {
                    condition: Box::new(condition),
                    consequent: Box::new(consequent),
                    alternative: Box::new(alternative),
                }
            },
            _ => return Err(Diagnostic::error("expected an expression", range)),
        };
        Ok(Expr { kind, range })
    }

    fn prefix(&mut self, op: UnaryOp, power: u8, range: &mut TextRange) -> ParseResult<ExprKind> {
        let operand = self.expression(power)?;
        range.end = operand.range.end;
        Ok(ExprKind::Prefix {
            op,
            operand: Box::new(operand),
        })
    }

    fn postfix(&mut self, base: Expr, operator: TokenKind) -> ParseResult<Expr> {
        let start = base.range.start;
        let (kind, end) = match operator {
            TokenKind::LParen => {
                let (arguments, end) =
                    self.members(TokenKind::RParen, "')'", |parser| parser.expression(0))?;
                (
                    ExprKind::Call {
                        callee: Box::new(base),
                        arguments,
                    },
                    end,
                )
            },
            TokenKind::Dot => {
                let name = self.name()?;
                let end = name.end;
                (
                    ExprKind::FieldAccess {
                        record: Box::new(base),
                        name,
                    },
                    end,
                )
            },
            TokenKind::LBracket => {
                let index = self.expression(0)?;
                let end = self.expect(TokenKind::RBracket, "']'")?.end;
                (
                    ExprKind::Index {
                        collection: Box::new(base),
                        index: Box::new(index),
                    },
                    end,
                )
            },
            _ => unreachable!(),
        };
        Ok(Expr {
            kind,
            range: start..end,
        })
    }
}
