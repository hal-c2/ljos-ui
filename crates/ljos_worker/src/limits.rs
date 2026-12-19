//! What a worker is started with.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// A worker's limits. Mirrors [`ljos_js::JsConfig`]: a worker gets the same
/// script heap limit the application's own scripts have, but the whole of
/// it to itself, so one worker that fills its heap leaves the others theirs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerLimits {
    /// The most the worker's heap may hold, in bytes. `None`: no limit.
    pub memory_limit: Option<usize>,
    /// The most stack QuickJS may use. `None`: all the thread has, less a
    /// reserve for the native code scripts call
    /// ([`ljos_js::stack_for_this_thread`]).
    pub max_stack: Option<usize>,
    /// The size of the worker's thread's stack.
    pub thread_stack: usize,
    /// How long one message, with the promise jobs it made, may run before
    /// it is interrupted as a fault ([`crate::WorkerFault::Interrupted`]).
    /// `None` (the default): a worker is where long work goes, so it may
    /// take as long as it needs, and it is still stopped when its owner
    /// goes.
    pub deadline: Option<Duration>,
}

impl Default for WorkerLimits {
    fn default() -> Self {
        Self {
            memory_limit: Some(ljos_js::default_memory_limit()),
            max_stack: None,
            // As much as a main thread commonly has: QuickJS's recursion
            // limit is measured against it, and a worker's scripts are
            // the application's heaviest.
            thread_stack: 8 * 1024 * 1024,
            deadline: None,
        }
    }
}

/// The scripting interface a worker's script sees.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Api {
    /// Qt's WorkerScript: a global `WorkerScript` whose `onMessage` the
    /// script sets and whose `sendMessage` answers. What `onMessage` returns
    /// is ignored. A `.mjs` file runs as a module, and so does a `.js` file
    /// written with a module's syntax (#1472): an `import` or `export` at
    /// its top level, `import.meta`, or an `await` at its top level. Any
    /// other `.js` file runs as a script.
    #[default]
    WorkerScript,
    /// Ljós's typed Worker: the file is a module that exports
    /// `onMessage(message)`. What it returns is posted back, a Promise
    /// settled first; `undefined` posts nothing. The global `postMessage`
    /// posts more.
    Module,
}

/// Turns a file's text into the JavaScript a worker runs: what a
/// TypeScript module is compiled by, for the main file and every file it
/// imports. An `Err` is reported as a warning naming the file.
pub type Transform = Arc<dyn Fn(&Path, &str) -> Result<String, String> + Send + Sync>;

/// The script a worker runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A file, read on the worker's thread, so that a large one does not
    /// hold up the UI. Its relative imports are read beside it.
    File(PathBuf),
    /// Text given in place, named `name` in what it reports. Relative
    /// imports are read beside `name`.
    Text { name: String, text: String },
    /// A module the compiler shipped, and the modules it imports: each
    /// already JavaScript, so the worker parses no TypeScript (rule 5).
    /// `entry` is the key of the module whose `onMessage` is called.
    Lowered {
        entry: String,
        scripts: Vec<LoweredScript>,
    },
}

/// One module the compiler erased: `(function (__ljos_url, __ljos_imports)
/// { … })`, which gives back what the module exports when it is called with
/// its URL and what it imports, in the order of `imports`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoweredScript {
    /// The key it is found by, which another module's `imports` names.
    pub key: String,
    /// What it is called in what the worker reports: its URL, so an
    /// exception names the file and line the author wrote.
    pub name: String,
    pub source: String,
    /// The keys of what it imports.
    pub imports: Vec<String>,
}

impl Source {
    /// The name the worker reports its script by.
    pub fn name(&self) -> String {
        match self {
            Self::File(path) => path.display().to_string(),
            Self::Text { name, .. } => name.clone(),
            Self::Lowered { entry, scripts } => scripts
                .iter()
                .find(|s| s.key == *entry)
                .map_or_else(|| entry.clone(), |s| s.name.clone()),
        }
    }

    /// Whether it is an ES module, whose text is `text`: by its API, by its
    /// name (a `.mjs` file), or, for a `.js` file, by whether it is written
    /// with a module's syntax. That is the rule the compiler reads a `.js`
    /// file by (#1472), `ljos_ir`'s, so the two never disagree.
    pub(crate) fn is_module(&self, api: Api, text: &str) -> bool {
        if api == Api::Module {
            return true;
        }
        let name = match self {
            Self::File(path) => path.to_string_lossy().into_owned(),
            Self::Text { name, .. } => name.clone(),
            // Made by the compiler's own wrapper, not declared as a module.
            Self::Lowered { .. } => return false,
        };
        ljos_ir::script::is_javascript_module(&name, text)
    }
}

/// Called on a worker's thread each time it has handled everything it was
/// sent, and when it ends.
pub type OnRest = Arc<dyn Fn() + Send + Sync>;

/// What a worker is started with, beside its script.
#[derive(Clone, Default)]
pub struct WorkerConfig {
    pub limits: WorkerLimits,
    pub api: Api,
    pub transform: Option<Transform>,
    /// Told when the worker comes to rest ([`crate::WorkerProbe::at_rest`]):
    /// a harness that lets real time pass for a worker stops waiting there,
    /// rather than sleep out time the worker does not need. It runs on the
    /// worker's thread and must not wait.
    pub on_rest: Option<OnRest>,
    /// What an observer lists the worker's inbox by, among the process's
    /// mailboxes: something a person tells it apart by, such as the object
    /// that owns it and its file. `None`: the script's name.
    pub name: Option<String>,
}

impl std::fmt::Debug for WorkerConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WorkerConfig")
            .field("limits", &self.limits)
            .field("api", &self.api)
            .field("transform", &self.transform.is_some())
            .field("on_rest", &self.on_rest.is_some())
            .field("name", &self.name)
            .finish()
    }
}
