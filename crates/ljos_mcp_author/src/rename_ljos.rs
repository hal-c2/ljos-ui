//! `file_rename_ljos`: the fix of `qml-ljos-syntax`, an error. A `.qml`
//! file written for Ljós (it imports `Ljos.Ui`, or uses `match`, `is` or
//! `|>`) does not run, since only a `.ljos` file is read in Ljós's API; it
//! becomes a `.ljos` file, and every place of the project that names it by
//! its file name (a `qmldir` entry, a `QML_FILES` entry, a whole-string
//! path such as a `Loader`'s `source`) names the new file, as `ljos
//! migrate` renames it (docs/DIALECT.md §4.23).
//!
//! Without `write` the answer is the rename; with it the files are
//! changed, which needs the `fs` capability as `qml_edit_apply` does.

use std::sync::Arc;

use ljos_compiler::rename::{LjosPlan, ljos_syntax, plan_ljos};
use ljos_mcp_core::{CallCtx, Cap, ErrorCode, SurfaceError, ToolHandler, typed};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Project, rename_lts::not_written};

pub(crate) const DESCRIPTION: &str = "Rename a `.qml` file in Ljós's API to `.ljos`, with what names it by file name: `qmldir`, `QML_FILES` and whole-string paths such as a `Loader`'s `source`. The fix of the error `qml-ljos-syntax`. Answers the rename; `write: true` makes it and needs `fs`.";

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenameArgs {
    /// The `.qml` file, relative to the project root.
    path: String,
    /// Rename the files instead of only answering the rename. Needs the
    /// `fs` capability.
    #[serde(default)]
    write: bool,
}

#[derive(Serialize, JsonSchema)]
pub(crate) struct RenameOut {
    /// The file's path from the project root.
    from: String,
    /// Its path once renamed, from the project root.
    to: String,
    /// The files that name it by its file name, from the project root.
    importers: Vec<String>,
    /// Whether the files were renamed and rewritten, or the rename only
    /// answered.
    written: bool,
}

pub(crate) fn handler(project: &Arc<Project>) -> ToolHandler {
    let project = project.clone();
    typed(move |ctx: &CallCtx, args: RenameArgs| {
        if args.write && !ctx.caps.contains(Cap::Fs) {
            return Err(SurfaceError::new(
                ErrorCode::CapabilityDenied,
                "`write: true` needs the `fs` capability, which this session was not started with \
                 (`ljos mcp --caps fs`); without `write` the answer is the rename",
            )
            .with_details(json!({ "required": Cap::Fs, "granted": ctx.caps })));
        }
        let path = project.confine(&args.path)?;
        if path.extension().is_none_or(|e| e != "qml") {
            return Err(SurfaceError::invalid_argument(format!(
                "`{}` is not a `.qml` file",
                args.path
            )));
        }
        let text = std::fs::read_to_string(&path)
            .map_err(|e| SurfaceError::not_found(format!("`{}` cannot be read: {e}", args.path)))?;
        if !ljos_syntax(&text) {
            // Renamed, Qt's QML would be read as Ljós's API.
            return Err(SurfaceError::invalid_argument(format!(
                "`{}` is Qt's QML (it imports neither `Ljos.Ui` nor only modules of Ljós's API, and uses no `match`, `is` or `|>`), which \
                 runs in compat mode as it is; it stays `.qml`",
                args.path
            )));
        }
        let plan = plan_ljos(project.root(), &path).map_err(|e| {
            let at = e.path.strip_prefix(project.root()).unwrap_or(&e.path);
            SurfaceError::new(
                ErrorCode::Internal,
                format!(
                    "`{}` cannot be read, so whether it names `{}` is not known, and nothing \
                     is renamed: {}",
                    at.display(),
                    args.path,
                    e.error
                ),
            )
            .with_details(json!({ "unreadable": at.display().to_string() }))
        })?;
        let rename = match plan {
            LjosPlan::Rename(rename) => rename,
            LjosPlan::NotQml => {
                return Err(SurfaceError::invalid_argument(format!(
                    "`{}` is not a `.qml` file",
                    args.path
                )));
            }
            LjosPlan::Outside => {
                return Err(SurfaceError::invalid_argument(format!(
                    "`{}` is not in the project",
                    args.path
                )));
            }
            LjosPlan::InTheWay { to } => {
                return Err(SurfaceError::new(
                    ErrorCode::WouldBreak,
                    format!("`{to}` is already there; keep one of the two files"),
                ));
            }
        };
        if args.write {
            rename
                .apply()
                .map_err(|failed| not_written(&failed, |path| project.display(path)))?;
        }
        Ok(RenameOut {
            from: rename.from.clone(),
            to: rename.to.clone(),
            importers: rename.importers.iter().map(|i| i.key.clone()).collect(),
            written: args.write,
        })
    })
}
