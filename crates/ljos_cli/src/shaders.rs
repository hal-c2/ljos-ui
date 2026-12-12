//! `ljos shaders`: compile a project's `ShaderEffect` shaders at build
//! time (ARCHITECTURE.md section 7.1, "As built: shader effects").
//!
//! Each GLSL 440 `X.vert` or `X.frag` gets `X.vert.ljsh` or `X.frag.ljsh`
//! beside it, and each WGSL `X.wgsl` an `X.wgsl.ljsh` holding both its
//! stages, which an application built without `ljos_quick`'s
//! `shader-compile` feature loads where QML names `X.frag.qsb` or
//! imports `X.wgsl`.
//!
//! | To | What |
//! |---|---|
//! | stdout | `compiled <file>` (or `would compile <file>`) for each artifact missing or out of date, then `N shaders, M compiled` |
//! | stderr | `<file>: error: <message>` for a shader that does not compile; its artifact is left as it was |
//!
//! | Status | Means |
//! |---|---|
//! | 0 | Every artifact is up to date (or now is). |
//! | 1 | `--check` found an artifact missing or out of date. |
//! | 2 | A shader does not compile or a file could not be read or written; the others were still handled. |

use std::path::{Path, PathBuf};

use clap::Args;
use ljos_shader::{Stage, artifact_path, read_artifact, write_artifact};

use crate::fmt::shown;
use crate::stdout::outln;
use crate::walk::files_below;

#[derive(Args)]
pub struct Shaders {
    /// The shaders to compile, or directories for every `.vert`, `.frag`
    /// and `.wgsl` file below them.
    #[arg(required = true)]
    paths: Vec<PathBuf>,
    /// Write nothing; name the artifacts that are missing or out of date
    /// and exit with status 1 if there is one.
    #[arg(long)]
    check: bool,
}

/// What a file's suffix says it is.
#[derive(Clone, Copy)]
enum Kind {
    /// GLSL 440: one stage.
    Glsl(Stage),
    /// WGSL: a fragment stage, and a vertex stage if it has one.
    Wgsl,
}

fn kind(path: &Path) -> Option<Kind> {
    match path.extension()?.to_str()? {
        "vert" => Some(Kind::Glsl(Stage::Vertex)),
        "frag" => Some(Kind::Glsl(Stage::Fragment)),
        "wgsl" => Some(Kind::Wgsl),
        _ => None,
    }
}

fn is_shader(path: &Path) -> bool {
    kind(path).is_some()
}

/// What the artifact of a file of `kind` holds.
fn compile(source: &str, kind: Kind) -> Result<Vec<ljos_shader::Compiled>, ljos_shader::Error> {
    match kind {
        Kind::Glsl(stage) => Ok(vec![ljos_shader::compile(source, stage)?]),
        Kind::Wgsl => {
            let mut stages = Vec::with_capacity(2);
            match ljos_shader::compile_wgsl(source, Stage::Vertex) {
                Ok(vertex) => stages.push(vertex),
                // The item's default vertex stage draws it.
                Err(ljos_shader::Error::NoVertex) => {}
                Err(e) => return Err(e),
            }
            stages.push(ljos_shader::compile_wgsl(source, Stage::Fragment)?);
            Ok(stages)
        }
    }
}

#[derive(Default)]
struct Tally {
    files: usize,
    /// Artifacts missing or out of date (and written, unless checking).
    changed: usize,
    failed: usize,
}

impl Shaders {
    /// Does the work and gives the exit status.
    pub fn run(&self) -> i32 {
        let mut tally = Tally::default();
        for path in &self.paths {
            if path.is_dir() {
                let mut files = Vec::new();
                if let Err(e) = files_below(path, is_shader, &mut files) {
                    eprintln!("{}: error: {e}", shown(path));
                    tally.failed += 1;
                }
                for file in files {
                    self.file(&file, &mut tally);
                }
            } else {
                self.file(path, &mut tally);
            }
        }
        let verb = if self.check {
            "would be compiled"
        } else {
            "compiled"
        };
        outln!("{} shaders, {} {verb}", tally.files, tally.changed);
        if tally.failed > 0 {
            2
        } else if self.check && tally.changed > 0 {
            1
        } else {
            0
        }
    }

    fn file(&self, path: &Path, tally: &mut Tally) {
        let name = shown(path);
        let Some(kind) = kind(path) else {
            eprintln!("{name}: error: not a .vert, .frag or .wgsl file");
            tally.failed += 1;
            return;
        };
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(e) => {
                eprintln!("{name}: error: {e}");
                tally.failed += 1;
                return;
            }
        };
        tally.files += 1;
        let stages = match compile(&source, kind) {
            Ok(stages) => stages,
            Err(e) => {
                eprintln!("{name}: error: {e}");
                tally.failed += 1;
                return;
            }
        };
        let artifact = artifact_path(path);
        let up_to_date = std::fs::read_to_string(&artifact)
            .ok()
            .and_then(|text| read_artifact(&text).ok())
            .is_some_and(|old| old == stages);
        if up_to_date {
            return;
        }
        if self.check {
            outln!("would compile {name}");
        } else if let Err(e) = std::fs::write(&artifact, write_artifact(&stages)) {
            eprintln!("{}: error: {e}", shown(&artifact));
            tally.failed += 1;
            return;
        } else {
            outln!("compiled {name}");
        }
        tally.changed += 1;
    }
}
