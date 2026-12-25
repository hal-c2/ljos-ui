//! What an exposed method may return, built for the web by
//! `mise run check:wasm`: the web side generates a wrapper and a metadata
//! line outside the type's impl, where neither an alias of `Result` nor
//! `Self` reads as it does in the source.
//! Beside them, a visual type with what the web facade shares with the
//! native one outside a hook: measuring, effects and accessible defaults.
use ljos::accessible::{self, AccessibleDefaults, Role};
use ljos::item::{self, LayoutParams, TextStyle};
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

#[derive(Debug, Default, LjosObject)]
#[ljos(module = "Example", name = "Tag", extends = Item)]
pub struct Tag {
    #[ljos(base)]
    pub item: Item,
    #[ljos(notify)]
    pub text: String,
}

#[ljos_impl]
impl Tag {
    /// As wide as its text, from now on.
    #[ljos(invokable)]
    fn fit(cx: &Cx) -> Result<(), EngineError> {
        let tag = cx.this;
        let fits = cx.engine.effect_in(tag, move |e| {
            let text = item::prop(e, tag, Tag::TEXT);
            let style = TextStyle::default();
            let params = LayoutParams::default();
            let wide = item::with_text_engine(|engine| {
                engine.layout(&text, &style, &params).natural_width
            });
            if let Some(wide) = wide {
                let _ = e.set(tag, Item::IMPLICIT_WIDTH, wide);
            }
        })?;
        if cx.engine.untrack(|| cx.get(Tag::TEXT))?.is_empty() {
            cx.engine.stop_effect(fits);
        }
        Ok(())
    }
}

pub fn register(engine: &Engine) {
    accessible::register_accessible_defaults::<Tag>(
        engine,
        AccessibleDefaults {
            name: |e, tag| item::prop(e, tag, Tag::TEXT),
            ..AccessibleDefaults::new(Role::StaticText)
        },
    );
}
