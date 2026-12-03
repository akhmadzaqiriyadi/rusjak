use strum::{Display, EnumString};

/// Example type-safe enum with automatic string conversion via `strum`.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Display, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum PocketCategory {
    Main,
    Daily,
    Shopping,
    Savings,
}
