//! The part the styles are registered in (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3).

use ljos_engine::Part;

/// Every enabled style's modules, registered over the controls'. A
/// program that has the controls has their styles too (the facade's
/// `registration::FOLLOWS`): which style draws them is chosen when the
/// program starts, not when it is built.
pub static STYLES: Part =
    Part::new("styles::STYLES", super::register_styles).needs(&["controls::CONTROLS"]);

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
        assert_eq!(parts, ["controls::CONTROLS", STYLES.name]);
    }
}
