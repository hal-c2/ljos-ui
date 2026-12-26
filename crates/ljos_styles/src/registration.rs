//! The part the styles are registered in (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3).

use ljos_engine::Part;

/// Every enabled style's modules, registered over the controls'. A
/// program that has the controls has their styles too (the facade's
/// `registration::FOLLOWS`): a program that is not shaken has every style
/// a file it loads may name.
pub static STYLES: Part =
    Part::new("styles::STYLES", super::register_styles).needs(&["controls::CONTROLS"]);

/// What a shaken build registers in place of [`STYLES`]: of the enabled
/// styles only the files its QML reaches, from the pack
/// `ljos_controls::registration::register_built` was given, which
/// registers the controls' part before this one.
pub static BUILT: Part =
    Part::new("styles::BUILT", super::register_built).needs(&["controls::BUILT"]);

#[cfg(test)]
mod tests {
    use ljos_engine::Engine;

    use super::*;

    #[test]
    fn register_has_the_controls_registered_first_and_runs_once() {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        crate::register(&engine);
        crate::register(&engine);
        let parts: Vec<&str> = engine
            .registered_parts()
            .iter()
            .map(|p| p.name)
            .filter(|n| n.starts_with("controls::") || n.starts_with("styles::"))
            .collect();
        // The window's types, Ljós's design module, Design Studio's and the
        // system's menus are the controls' own parts, registered by theirs.
        assert_eq!(
            parts,
            [
                "controls::CONTROLS",
                "controls::WINDOW",
                "controls::DESIGN",
                "controls::STUDIO",
                "controls::PLATFORM_MENUS",
                STYLES.name
            ]
        );
    }
}
