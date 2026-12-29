use arcana_source::TextRange;
use arcana_syntax::ast::storage::{Definition, ExprKind, Field, Id};
use arcana_syntax::{Lexeme, TokenKind};

use super::{Frame, ParseResult, Parser, Step};

impl<'src, F: FnMut(Lexeme<'src>)> Parser<'src, F> {
    /// Consume a closing delimiter (possibly after a trailing comma), or
    /// position the parser at the start of the next member.
    fn end_of_members(
        &mut self,
        first: bool,
        close: TokenKind,
        spelling: &str,
    ) -> ParseResult<Option<usize>> {
        if !first && !self.at(close)? {
            if !self.at(TokenKind::Comma)? {
                return Err(self.error(format!("expected ',' or {spelling}")));
            }
            self.bump();
        }
        if self.at(close)? {
            Ok(Some(self.bump().range.end))
        } else {
            Ok(None)
        }
    }

    pub(super) fn parameters(&mut self) -> ParseResult<Vec<TextRange>> {
        let mut names = Vec::new();
        while self
            .end_of_members(names.is_empty(), TokenKind::Pipe, "'|'")?
            .is_none()
        {
            names.push(self.name()?);
        }
        Ok(names)
    }

    pub(super) fn list(&mut self, start: usize, elements: Vec<Id>) -> ParseResult<Step> {
        if let Some(end) = self.end_of_members(elements.is_empty(), TokenKind::RBracket, "']'")? {
            return Ok(self.complete(start..end, ExprKind::List(elements)));
        }
        Ok(Step::NeedChild(Frame::Element { start, elements }))
    }

    pub(super) fn call(&mut self, callee: Id, arguments: Vec<Id>) -> ParseResult<Step> {
        if let Some(end) = self.end_of_members(arguments.is_empty(), TokenKind::RParen, "')'")? {
            let range = self.tree[callee].range.start..end;
            return Ok(self.complete(range, ExprKind::Call { callee, arguments }));
        }
        Ok(Step::NeedChild(Frame::Argument { callee, arguments }))
    }

    pub(super) fn record(&mut self, start: usize, fields: Vec<Field>) -> ParseResult<Step> {
        if let Some(end) = self.end_of_members(fields.is_empty(), TokenKind::RBrace, "'}'")? {
            return Ok(self.complete(start..end, ExprKind::Record(fields)));
        }
        let name = self.name()?;
        self.expect(TokenKind::Colon, "':'")?;
        Ok(Step::NeedChild(Frame::Field {
            start,
            fields,
            name,
        }))
    }

    pub(super) fn scope(&mut self, body: Id, definitions: Vec<Definition>) -> ParseResult<Step> {
        if let Some(end) = self.end_of_members(definitions.is_empty(), TokenKind::RBrace, "'}'")? {
            let range = self.tree[body].range.start..end;
            return Ok(self.complete(range, ExprKind::Where { body, definitions }));
        }
        let name = self.name()?;
        self.expect(TokenKind::Eq, "'='")?;
        Ok(Step::NeedChild(Frame::Definition {
            body,
            definitions,
            name,
        }))
    }
}
