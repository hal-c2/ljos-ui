//! The Material style's native types of Ljós's API: `Material` of
//! `Ljos.Controls.Material`, the theme an item sets for itself and what is
//! in it (`ljos_controls::material_scope`). Qt's attached `Material` is
//! `ljos_controls`', which its partial styles use too.

use ljos_engine::Engine;

/// Registers `Ljos.Controls.Material`'s native types.
pub(crate) fn register(engine: &Engine) {
    ljos_controls::material_scope::register(engine);
}
