//! What an exposed method may return, built for the web by
//! `mise run check:wasm`: the web side generates a wrapper and a metadata
//! line outside the type's impl, where neither an alias of `Result` nor
//! `Self` reads as it does in the source.
use ljos::prelude::*;

/// An alias the macro cannot see through by its tokens.
pub type Answer = Result<i32, EngineError>;

/// A trait the type's own error comes from, named through `Self`.
pub trait Backend {
    type Error: Into<EngineError>;
}

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Store")]
pub struct Store {
    #[ljos(notify)]
    pub count: i32,
}

impl Backend for Store {
    type Error = EngineError;
}

#[ljos_impl]
impl Store {
    #[ljos(invokable)]
    fn total(cx: &Cx) -> Answer {
        cx.get(Store::COUNT)
    }

    #[ljos(invokable)]
    fn load(cx: &Cx) -> Result<i32, <Self as Backend>::Error> {
        cx.get(Store::COUNT)
    }

    #[ljos(invokable)]
    fn ratio(_cx: &Cx) -> Result<f64, EngineError> {
        Ok(0.5)
    }

    #[ljos(invokable)]
    fn reset(_cx: &Cx) {}
}
