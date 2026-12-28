#[derive(Debug, PartialEq, Eq)]
pub enum DecimalConversionError {
    EmptyInput,
    InvalidFormat,
    InvalidBookStructure,
    TooManyDecimalPlaces { allowed: u32, received: usize },
    Overflow,
}

impl std::fmt::Display for DecimalConversionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "Decimal input is empty"),
            Self::InvalidFormat => write!(f, "Invalid decimal format"),
            Self::InvalidBookStructure => write!(f, "Invalid book structure, missing fields."),
            Self::TooManyDecimalPlaces { allowed, received } => {
                write!(
                    f,
                    "Expected at most {allowed} decimal places, received {received}"
                )
            }
            Self::Overflow => write!(f, "Decimal value exceeds supported range."),
        }
    }
}

impl std::error::Error for DecimalConversionError {}
