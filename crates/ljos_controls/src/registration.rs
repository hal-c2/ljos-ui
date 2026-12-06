//! The part the controls are registered in (docs/ARCHITECTURE.md §5.5,
//! docs/research/14-tree-shaking.md §3).

use ljos_engine::Part;

/// `QtQuick.Templates`, `QtQuick.Controls`, its styles' files, Ljós's
/// controls and the modules built on them.
pub static CONTROLS: Part = Part::new("controls::CONTROLS", super::register_controls);

#[cfg(test)]
mod tests {
    use ljos_engine::Engine;

    use super::*;

    #[test]
    fn register_is_the_part_and_runs_once() {
        let engine = Engine::new();
        ljos_quick::register(&engine);
        crate::register(&engine);
        crate::register(&engine);
        let controls: Vec<&str> = engine
            .registered_parts()
            .iter()
            .map(|p| p.name)
            .filter(|n| n.starts_with("controls::"))
            .collect();
        assert_eq!(controls, [CONTROLS.name]);
        let button = engine
            .registered_types()
            .into_iter()
            .find(|t| t.module == "QtQuick.Controls" && t.name == "Button")
            .expect("QtQuick.Controls.Button is registered");
        assert_eq!(button.owners, [CONTROLS.name]);
    }
}
