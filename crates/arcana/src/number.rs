use std::cmp::Ordering;
use std::fmt;
use std::sync::Arc;

use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{Signed, ToPrimitive, Zero};

pub(crate) enum Arithmetic {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

/// An exact rational. Display uses a decimal integer or a reduced fraction.
/// Use [`Self::numerator`] and [`Self::denominator`] for the exact components.
/// [`Self::as_i64`] and [`Self::as_u64`] return `None` for fractions and
/// out-of-range integers.
#[derive(Clone)]
pub struct Number(Arc<BigRational>);

impl Number {
    /// Whether the value is integral, regardless of its magnitude.
    pub fn is_integer(&self) -> bool {
        self.0.is_integer()
    }

    /// The signed numerator of the reduced fraction.
    pub fn numerator(&self) -> &BigInt {
        self.0.numer()
    }

    /// The positive denominator, one for integers.
    pub fn denominator(&self) -> &BigInt {
        self.0.denom()
    }

    /// Returns an integer only when the conversion is exact and in range.
    pub fn as_i64(&self) -> Option<i64> {
        self.is_integer()
            .then(|| self.numerator().to_i64())
            .flatten()
    }

    /// Returns an integer only when the conversion is exact and in range.
    pub fn as_u64(&self) -> Option<u64> {
        self.is_integer()
            .then(|| self.numerator().to_u64())
            .flatten()
    }

    pub(crate) fn is_nonnegative_integer(&self) -> bool {
        self.is_integer() && !self.numerator().is_negative()
    }

    pub(crate) fn as_usize(&self) -> Option<usize> {
        self.is_integer()
            .then(|| self.numerator().to_usize())
            .flatten()
    }

    // Estimate digit storage without inspecting the digits themselves.
    pub(crate) fn storage_bytes(&self) -> usize {
        let bytes = self.numerator().bits().div_ceil(8) + self.denominator().bits().div_ceil(8);
        usize::try_from(bytes).unwrap_or(usize::MAX)
    }

    pub(crate) fn natural(value: usize) -> Self {
        Self(Arc::new(BigRational::from_integer(value.into())))
    }

    pub(crate) fn literal(digits: &str) -> Self {
        let integer = digits
            .parse()
            .expect("integer literals contain decimal digits");
        Self(Arc::new(BigRational::from_integer(integer)))
    }

    pub(crate) fn negated(&self) -> Self {
        Self(Arc::new(-&*self.0))
    }

    /// Remainder uses the truncated quotient, including for fractions.
    pub(crate) fn arithmetic(&self, op: Arithmetic, other: &Self) -> Result<Self, &'static str> {
        let (a, b) = (&*self.0, &*other.0);
        let result = match op {
            Arithmetic::Add => a + b,
            Arithmetic::Subtract => a - b,
            Arithmetic::Multiply => a * b,
            Arithmetic::Divide if b.is_zero() => return Err("division by zero"),
            Arithmetic::Remainder if b.is_zero() => return Err("remainder by zero"),
            Arithmetic::Divide => a / b,
            Arithmetic::Remainder => a % b,
        };
        Ok(Self(Arc::new(result)))
    }
}

// All stored ratios are reduced with positive denominators. Comparing these
// directly avoids Ratio's recursive comparison of continued fractions.
impl PartialEq for Number {
    fn eq(&self, other: &Self) -> bool {
        self.numerator() == other.numerator() && self.denominator() == other.denominator()
    }
}

impl Eq for Number {}

impl Ord for Number {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.numerator() * other.denominator()).cmp(&(other.numerator() * self.denominator()))
    }
}

impl PartialOrd for Number {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl fmt::Debug for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl crate::heap::Trace for Number {
    fn trace(&self, marker: &mut crate::heap::Marker) {
        marker.scalar(&self.0, self.storage_bytes());
    }
}
