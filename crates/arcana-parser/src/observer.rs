use arcana_syntax::Lexeme;

// Dispatch once at the start of parsing. When no observer is requested,
// skip even the construction of token views and trivia slices.
pub(crate) trait Observer<'src> {
    fn report(&mut self, event: impl FnOnce() -> Lexeme<'src>);
}

pub(crate) struct Ignore;

impl<'src> Observer<'src> for Ignore {
    fn report(&mut self, _: impl FnOnce() -> Lexeme<'src>) {}
}

impl<'src, F: FnMut(Lexeme<'src>)> Observer<'src> for F {
    fn report(&mut self, event: impl FnOnce() -> Lexeme<'src>) {
        self(event());
    }
}
