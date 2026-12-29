mod expression;
mod operator;

use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_source::{SourceText, TextRange};
use arcana_syntax::ast::Ast;
use arcana_syntax::ast::storage::Tree;
use arcana_syntax::token::storage;
use arcana_syntax::{Lexeme, Token, TokenKind};

use crate::lexer::{Lexer, Scan};
use crate::observer::{Ignore, Observer};

type ParseResult<T> = Result<T, Diagnostic>;

/// Parses one complete expression from a source unit.
pub struct Parser<'src, F = fn(Lexeme<'src>)> {
    source: &'src SourceText,
    observer: Option<F>,
}

impl<'src> Parser<'src> {
    pub fn new(source: &'src SourceText) -> Self {
        Self {
            source,
            observer: None,
        }
    }

    /// Observes each complete token once, including lookahead that causes an
    /// error. An unresolved '<' and EOF produce no events.
    pub fn on_token<F: FnMut(Token<'src>)>(
        self,
        mut observer: F,
    ) -> Parser<'src, impl FnMut(Lexeme<'src>)> {
        self.on_lexeme(move |event| {
            if let Lexeme::Token(token) = event {
                observer(token);
            }
        })
    }

    /// Observes complete tokens, whitespace and line comments in source order.
    /// After a successful parse, their ranges partition the input after the
    /// optional UTF-8 signature. On failure only the scanned prefix is observed.
    pub fn on_lexeme<F: FnMut(Lexeme<'src>)>(self, observer: F) -> Parser<'src, F> {
        Parser {
            source: self.source,
            observer: Some(observer),
        }
    }
}

impl<'src, F: FnMut(Lexeme<'src>)> Parser<'src, F> {
    /// Returns the syntax tree or the first lexical or syntax diagnostic.
    pub fn parse(self) -> Result<Ast, Diagnostic> {
        match self.observer {
            Some(observer) => State::new(self.source, observer).parse(),
            None => State::new(self.source, Ignore).parse(),
        }
    }
}

struct State<'src, O> {
    source: &'src SourceText,
    lexer: Lexer<'src>,
    tree: Tree,
    lookahead: Option<Scan>,
    observer: O,
}

impl<'src, O: Observer<'src>> State<'src, O> {
    fn new(source: &'src SourceText, observer: O) -> Self {
        Self {
            source,
            lexer: Lexer::new(source),
            tree: Tree::default(),
            lookahead: None,
            observer,
        }
    }

    fn parse(mut self) -> Result<Ast, Diagnostic> {
        let expr = self.expression()?;
        if !matches!(self.peek()?, Scan::Eof(_)) {
            return Err(self.error("expected end of input"));
        }
        Ok(Ast::from_storage(self.source, self.tree, expr))
    }

    fn cache(&mut self, scan: Scan) {
        if let Scan::Token(token, _) = &scan {
            self.observer
                .report(|| Lexeme::Token(token.view(self.source)));
        }
        self.lookahead = Some(scan);
    }

    fn peek(&mut self) -> ParseResult<&Scan> {
        if self.lookahead.is_none() {
            let scan = self.lexer.scan_observing(&mut self.observer)?;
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
}
