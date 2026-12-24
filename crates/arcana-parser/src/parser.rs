mod expression;
mod operator;

use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_source::{SourceText, TextRange};
use arcana_syntax::ast::Ast;
use arcana_syntax::ast::storage::{Definition, Field, Tree};
use arcana_syntax::token::storage;
use arcana_syntax::{Token, TokenKind};

use crate::lexer::{Lexer, Scan};

type ParseResult<T> = Result<T, Diagnostic>;

/// Parses one complete expression from a source unit.
pub struct Parser<'src, F = fn(Token<'src>)> {
    source: &'src SourceText<'src>,
    lexer: Lexer<'src>,
    tree: Tree,
    lookahead: Option<Scan>,
    observer: F,
}

impl<'src> Parser<'src> {
    pub fn new(source: &'src SourceText<'src>) -> Self {
        Self {
            source,
            lexer: Lexer::new(source),
            tree: Tree::default(),
            lookahead: None,
            observer: |_| {},
        }
    }

    /// Observes each complete token once, including lookahead that causes an
    /// error. An unresolved '<' and EOF produce no events.
    pub fn on_token<F: FnMut(Token<'src>)>(self, observer: F) -> Parser<'src, F> {
        Parser {
            source: self.source,
            lexer: self.lexer,
            tree: self.tree,
            lookahead: self.lookahead,
            observer,
        }
    }
}

impl<'src, F: FnMut(Token<'src>)> Parser<'src, F> {
    /// Returns the syntax tree or the first lexical or syntax diagnostic.
    pub fn parse(mut self) -> Result<Ast<'src>, Diagnostic> {
        let expr = self.expression(0)?;
        if !matches!(self.peek()?, Scan::Eof(_)) {
            return Err(self.error("expected end of input"));
        }
        Ok(Ast::from_storage(self.source, self.tree, expr))
    }

    fn cache(&mut self, scan: Scan) {
        if let Scan::Token(token, _) = &scan {
            (self.observer)(token.view(self.source));
        }
        self.lookahead = Some(scan);
    }

    fn peek(&mut self) -> ParseResult<&Scan> {
        if self.lookahead.is_none() {
            let scan = self.lexer.scan()?;
            self.cache(scan);
        }
        Ok(self.lookahead.as_ref().unwrap())
    }

    // Delimiter and name checks can leave '<' pending for an expression.
    fn at(&mut self, kind: TokenKind) -> ParseResult<bool> {
        Ok(matches!(self.peek()?, Scan::Token(token, _) if token.kind == kind))
    }

    fn bump(&mut self) -> storage::Token {
        self.take_token().0
    }

    fn take_token(&mut self) -> (storage::Token, Option<Arc<str>>) {
        let Some(Scan::Token(token, value)) = self.lookahead.take() else {
            unreachable!("only complete tokens can be consumed")
        };
        (token, value)
    }

    fn error(&self, message: impl Into<String>) -> Diagnostic {
        let range = match self.lookahead.as_ref().expect("scanned lookahead") {
            Scan::Token(token, _) => token.range.clone(),
            Scan::LessThan { start } => *start..start + 1,
            Scan::Eof(offset) => *offset..*offset,
        };
        Diagnostic::error(message, range)
    }

    fn expect(&mut self, kind: TokenKind, expected: &str) -> ParseResult<TextRange> {
        if self.at(kind)? {
            Ok(self.bump().range)
        } else {
            Err(self.error(format!("expected {expected}")))
        }
    }

    fn name(&mut self) -> ParseResult<TextRange> {
        self.expect(TokenKind::Identifier, "an identifier")
    }

    fn field(&mut self) -> ParseResult<Field> {
        let name = self.name()?;
        self.expect(TokenKind::Colon, "':'")?;
        Ok(Field {
            name,
            value: self.expression(0)?,
        })
    }

    fn definition(&mut self) -> ParseResult<Definition> {
        let name = self.name()?;
        self.expect(TokenKind::Eq, "'='")?;
        Ok(Definition {
            name,
            value: self.expression(0)?,
        })
    }

    /// Reads comma-separated members and consumes their closing delimiter.
    fn members<M>(
        &mut self,
        close: TokenKind,
        closing_spelling: &str,
        parse_member: impl Fn(&mut Self) -> ParseResult<M>,
    ) -> ParseResult<(Vec<M>, usize)> {
        let mut members = Vec::new();
        while !self.at(close)? {
            members.push(parse_member(self)?);
            if self.at(close)? {
                break;
            }
            if !self.at(TokenKind::Comma)? {
                return Err(self.error(format!("expected ',' or {closing_spelling}")));
            }
            self.bump();
        }
        Ok((members, self.bump().range.end))
    }
}
