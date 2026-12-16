//! What an engine of a shaken build knows of what the build left out
//! (docs/research/14-tree-shaking.md §6.3): a value computed while the
//! program runs that names a file or a type nothing reached is told so in
//! words that say how to keep it, not as a file that is not there.

use core::cell::Cell;

use crate::engine::Engine;

/// What follows the name of a file or type a shaken build left out, in
/// the error that reaches it: `Page.qml was left out of this build: …`.
pub const LEFT_OUT: &str = "was left out of this build: nothing reached it. Keep it with --keep";

/// The table of the types the build left out, as the build writes it.
#[derive(Default)]
struct Shaken(Cell<Option<&'static str>>);

impl Engine {
    /// Makes this the engine of a shaken build, which left out the types
    /// `left_out` names: a line for each module, its name, a tab, and the
    /// names of its types left out with commas between them
    /// (`QtQuick\tCanvas,ShaderEffect`). The table is the build's, written
    /// into the program, so it is read where it is and never copied.
    ///
    /// Such an engine reads no file from the disk that the program does
    /// not carry: the build left out what nothing reached, and a file of
    /// the same name on the disk is not the one the build saw.
    pub fn set_shaken(&self, left_out: &'static str) {
        self.extension::<Shaken>().0.set(Some(left_out));
    }

    /// Whether this is the engine of a shaken build ([`Engine::set_shaken`]).
    pub fn is_shaken(&self) -> bool {
        self.extension::<Shaken>().0.get().is_some()
    }

    /// Whether the build left out the type `name` of the module `uri`.
    /// Asked only where a lookup failed, so the table is read as text.
    pub fn left_out(&self, uri: &str, name: &str) -> bool {
        let Some(table) = self.extension::<Shaken>().0.get() else {
            return false;
        };
        table.lines().any(|line| {
            line.split_once('\t')
                .is_some_and(|(module, names)| module == uri && names.split(',').any(|n| n == name))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shaken_engine_knows_the_types_left_out() {
        let engine = Engine::new();
        assert!(!engine.is_shaken());
        assert!(!engine.left_out("QtQuick", "Canvas"));
        engine.set_shaken("QtQuick\tCanvas,ShaderEffect\nQtQuick.Shapes\tShape\n");
        assert!(engine.is_shaken());
        assert!(engine.left_out("QtQuick", "Canvas"));
        assert!(engine.left_out("QtQuick", "ShaderEffect"));
        assert!(engine.left_out("QtQuick.Shapes", "Shape"));
        assert!(!engine.left_out("QtQuick", "Item"));
        assert!(!engine.left_out("QtQuick.Shapes", "Canvas"));
        // Nothing left out, but shaken all the same: no disk.
        engine.set_shaken("");
        assert!(engine.is_shaken());
        assert!(!engine.left_out("QtQuick", "Canvas"));
    }
}
