//! The `--tier` of a command. The tier an application's manifest sets is
//! read by `ljos::build::tier`, as its build reads it.

use clap::builder::{PossibleValuesParser, TypedValueParser};
use ljos::build::tier::Tier;

/// Reads a `--tier`: a name that is none of the tiers' is refused with
/// those that are.
pub fn parser() -> impl TypedValueParser<Value = Tier> {
    PossibleValuesParser::new(Tier::ALL.map(Tier::name))
        .map(|name| name.parse().expect("only a tier's name is let through"))
}
