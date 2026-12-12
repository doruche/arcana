use arcana_syntax::TokenKind;
use arcana_syntax::ast::BinaryOp;

// From loosest to tightest. A left-associative operator parses its RHS
// starting at the next level. Lambda and else bodies include everything
// above WHERE.
pub(super) const WHERE: u8 = 1;
pub(super) const BODY: u8 = WHERE + 1;
const OR: u8 = 3;
const AND: u8 = 4;
pub(super) const NOT: u8 = 5;
pub(super) const EQUALITY: u8 = 6;
pub(super) const COMPARISON: u8 = 7;
const SUM: u8 = 8;
const PRODUCT: u8 = 9;
pub(super) const PREFIX: u8 = 10;
pub(super) const POSTFIX: u8 = 11;

pub(super) fn binary(kind: TokenKind) -> Option<(BinaryOp, u8)> {
    use BinaryOp::*;
    Some(match kind {
        TokenKind::Or => (Or, OR),
        TokenKind::And => (And, AND),
        TokenKind::EqEq => (Equal, EQUALITY),
        TokenKind::BangEq => (NotEqual, EQUALITY),
        TokenKind::Lt => (Less, COMPARISON),
        TokenKind::LtEq => (LessEqual, COMPARISON),
        TokenKind::Gt => (Greater, COMPARISON),
        TokenKind::GtEq => (GreaterEqual, COMPARISON),
        TokenKind::Plus => (Add, SUM),
        TokenKind::Minus => (Subtract, SUM),
        TokenKind::Star => (Multiply, PRODUCT),
        TokenKind::Slash => (Divide, PRODUCT),
        TokenKind::Percent => (Remainder, PRODUCT),
        _ => return None,
    })
}
