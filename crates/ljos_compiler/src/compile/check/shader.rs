//! `ShaderItem` (docs/DIALECT.md §4.14): its `state` is the union a
//! comparison of its `status` takes apart, so a file reads `log` only
//! where the shader failed.

use ljos_front::TypeOracle;

use super::ty::{Field, Kind, Ty};
use super::{Checker, Own};

/// The type's name, as `Ljos.Ui` has it.
const SHADER_ITEM: &str = "ShaderItem";
const MODULE: &str = "Ljos.Ui";

impl<O: TypeOracle> Checker<'_, '_, '_, '_, O> {
    /// Whether the object `index` of the file is a `ShaderItem`, a shader
    /// file's type among them.
    pub(super) fn is_shader_item(&self, index: usize) -> bool {
        let types = self.c.types;
        let Some(shader) = types.oracle.module_type(MODULE, SHADER_ITEM) else {
            return false;
        };
        self.c.tree.objects[index]
            .kind
            .as_ref()
            .and_then(|kind| types.base(kind))
            == Some(shader)
    }

    /// Types the ShaderItem `index`'s `state`: `{status: "compiling"}`,
    /// `{status: "ready"}` or `{status: "failed", log: string}`.
    pub(super) fn give_shader_state(&mut self, index: usize) {
        let field = |name: &str, ty: Ty| Field {
            name: name.into(),
            ty,
            optional: false,
            readonly: true,
            symbol: false,
            numeric: false,
        };
        let mut parts = Vec::new();
        for status in ["compiling", "ready", "failed"] {
            let mut fields = vec![field("status", self.arena.str(status))];
            if status == "failed" {
                fields.push(field("log", Ty::STRING));
            }
            parts.push(self.arena.intern(Kind::Record(fields.into_boxed_slice())));
        }
        let state = self.arena.union(parts);
        self.own.insert(
            (index, "state"),
            Own {
                ty: state,
                written: Some("var".to_string()),
                property: true,
                resets: false,
                readonly: true,
            },
        );
    }
}
