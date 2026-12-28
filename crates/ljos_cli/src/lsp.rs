//! `ljos lsp`: the language server protocol over standard input and
//! output, for an editor. An opened QML file, `.ts` module or `.lts`
//! module is checked as `ljos check` checks it, as the editor has it, and
//! what is found is published at its place in the text as written: the
//! check reads Ljós's syntax desugared and maps each finding back
//! (docs/DIALECT.md §4.21). A `.ts` module that uses Ljós's syntax is
//! offered the rename to `.lts`, with the files that import it, and a
//! `.qml` file in Ljós's API the rename to `.ljos`, with what names it by
//! its file name (docs/DIALECT.md §4.23). Saving an
//! `.lts` module writes the project's `.ljos/` again. What a file uses that
//! its application's size tier lacks is published too: the tier is that of
//! the manifest nearest the file (`crate::tier`), read when the project is,
//! so each application of a workspace has its own.
//!
//! Between messages the server waits on its input and looks at nothing
//! (CLAUDE.md rule 6). It handles together the messages that have come
//! while it worked, and checks an opened or changed document once, before
//! it answers the next request or waits again: a burst of keystrokes is
//! one check, of the last text. The project is read from disk once and
//! kept, with each open document's text put over its file's, so a
//! keystroke checks one file and reads none. It is read again after a
//! save, a close or a change the editor reports of a file it watches, the
//! events that can make disk differ from it; after a save or a watched
//! change every open document is checked again, as one may import what
//! changed.
//!
//! DECISION: checks run on the thread that reads the messages, not on a
//! thread of their own. A check is of one file against a project already
//! read, the changes that came while one ran are checked once, and a
//! request is answered after what was published before it, as the
//! protocol's order asks.
//!
//! DECISION: the protocol's few messages are written with `serde_json`, not
//! a crate of the protocol's types: the server speaks a handful of them.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
};

use ljos_compiler::{
    Project, Severity, check_modules, compile_file, reach,
    rename::{Importer, LjosPlan, LtsPlan, Unreadable, ljos_syntax, plan_ljos_with, plan_lts_with},
    tier::{Checker, Tier},
};
use ljos_front::QtTypeOracle;
use ljos_ir::CompiledFile;
use serde_json::{Value, json};

/// The protocol's error for a request the server has no answer to.
const METHOD_NOT_FOUND: i64 = -32601;

/// Serves on standard input and output, from the current directory until
/// the editor names its root. Exits 0 after `shutdown` then `exit`, else 1,
/// as the protocol asks.
pub fn run() -> anyhow::Result<i32> {
    let root = std::env::current_dir()?;
    let stdin = io::BufReader::new(io::stdin());
    let stdout = io::stdout().lock();
    Ok(serve(stdin, stdout, root)?)
}

/// Serves the messages of `input` until `exit` or its end, answering on
/// `output`; what the exit status is. The messages are read on a thread of
/// their own, so that those that came while the server worked are handled
/// together.
pub fn serve(
    mut input: impl BufRead + Send + 'static,
    output: impl Write,
    root: PathBuf,
) -> io::Result<i32> {
    let (came, heard) = mpsc::channel();
    thread::spawn(move || {
        loop {
            let message = read(&mut input).transpose();
            let end = !matches!(message, Some(Ok(_)));
            if let Some(message) = message
                && came.send(message).is_err()
            {
                break;
            }
            if end {
                break;
            }
        }
    });
    let mut server = Server::new(root, output);
    while let Ok(first) = heard.recv() {
        let mut batch = Vec::new();
        let mut broken = None;
        for message in std::iter::once(first).chain(heard.try_iter()) {
            match message {
                Ok(message) => batch.push(message),
                Err(e) => {
                    broken = Some(e);
                    break;
                }
            }
        }
        if !server.handle_all(&batch)? {
            break;
        }
        if let Some(e) = broken {
            return Err(e);
        }
    }
    Ok(if server.shut { 0 } else { 1 })
}

struct Server<W> {
    root: PathBuf,
    /// The open documents, as the editor has them, by URI.
    open: HashMap<String, Document>,
    /// The open documents to check before the next request, in the order
    /// they were opened or changed.
    stale: Vec<String>,
    /// That the project cannot be read was said, and not since it was read.
    told: bool,
    /// The files whose being unreadable kept the rename to `.lts` from
    /// being offered, and was said: each is said once, not on every request
    /// for actions, until a rename is offered again.
    unread: HashSet<PathBuf>,
    /// The project as last read from disk, with the open documents' texts
    /// put over their files'; read when first needed.
    project: Option<Project<QtTypeOracle>>,
    /// Every file of the project, compiled, with the read of the project it
    /// was done from: done once a read, not on every change.
    whole: Option<(usize, Whole)>,
    /// The application the files of a directory are of, by the directory,
    /// as the project last read has it.
    apps: HashMap<PathBuf, App>,
    /// By application, the last reason said why its tier cannot be told: it
    /// is not said again on every read of the project.
    told_tier: BTreeMap<String, String>,
    out: W,
    /// `shutdown` was asked.
    shut: bool,
    /// How many times the project was read from disk.
    loads: usize,
    /// How many times a file was checked.
    checks: usize,
}

/// An application of the project: what has a manifest of its own, or else
/// the whole of it.
#[derive(Clone)]
struct App {
    /// The directory of its manifest, as a key below the root; empty for
    /// the root's own, whose manifest may also be above it.
    dir: String,
    /// The key of the `Main` it starts with, for the files of the directory
    /// it was asked for: see [`main_of`]. There may be no such file.
    main: String,
    /// The size tier the manifest sets, or why it cannot be told: the files
    /// are then checked as an `app`'s.
    tier: Result<Tier, String>,
}

impl App {
    fn has(&self, key: &str) -> bool {
        self.dir.is_empty()
            || key
                .strip_prefix(&self.dir)
                .is_some_and(|rest| rest.starts_with('/'))
    }
}

/// The key of the `Main` that the application in `app` starts with, for a
/// file of the directory `dir`, both keys below the root: the first there is
/// on the way from the one to the other, as an application often has its
/// files in a directory beside its manifest (`qml/Main.ljos`), where
/// `ljos check qml` finds it. The one in `app` where there is none.
///
/// DECISION: the first from the manifest and not from the file: a part of
/// the application may be a program of its own to try it with, whose `Main`
/// does not reach what only the application uses.
fn main_of(app: &str, dir: &str, is_there: impl Fn(&str) -> bool) -> String {
    let main_in = |dir: &str| {
        if dir.is_empty() {
            "Main".to_owned()
        } else {
            format!("{dir}/Main")
        }
    };
    Path::new(dir)
        .ancestors()
        .take_while(|at| at.starts_with(app))
        .filter_map(Path::to_str)
        .map(main_in)
        .filter(|main| is_there(main))
        .last()
        .unwrap_or_else(|| main_in(app))
}

/// The project's files, compiled: what a check of one of them is told of
/// the program it is part of.
///
/// DECISION: they are kept as long as the project is, as the check for a
/// tier asks about the program's other files on every change. What an open
/// document adds or drops since is seen at the next save, which reads the
/// project again.
struct Whole {
    /// By key.
    files: BTreeMap<String, CompiledFile>,
    /// The keys of those with an error, of their own or of a module they
    /// import.
    broken: Vec<String>,
    /// By the key of an application's `Main`, what it reaches.
    reached: HashMap<String, reach::Reach>,
}

/// An open document: its text as the editor has it, and the version the
/// editor gave that text.
struct Document {
    text: String,
    version: Option<i64>,
}

impl<W: Write> Server<W> {
    fn new(root: PathBuf, out: W) -> Self {
        Self {
            root,
            open: HashMap::new(),
            stale: Vec::new(),
            told: false,
            unread: HashSet::new(),
            project: None,
            whole: None,
            apps: HashMap::new(),
            told_tier: BTreeMap::new(),
            out,
            shut: false,
            loads: 0,
            checks: 0,
        }
    }

    /// Handles the messages that have come, in order, and checks what they
    /// opened or changed: before the first message that is not one of the
    /// editor's notes about its documents, and at the end. False at `exit`.
    fn handle_all(&mut self, messages: &[Value]) -> io::Result<bool> {
        for message in messages {
            let noted = message.get("id").is_none()
                && matches!(
                    message["method"].as_str(),
                    Some(
                        "textDocument/didOpen"
                            | "textDocument/didChange"
                            | "textDocument/didClose"
                            | "textDocument/didSave"
                            | "workspace/didChangeWatchedFiles"
                    )
                );
            if !noted {
                self.check_stale()?;
            }
            if !self.handle_one(message)? {
                return Ok(false);
            }
        }
        self.check_stale()?;
        Ok(true)
    }

    /// Handles one message, as one that came alone; false at `exit`.
    #[cfg(test)]
    fn handle(&mut self, message: &Value) -> io::Result<bool> {
        self.handle_all(std::slice::from_ref(message))
    }

    /// Handles one message, leaving what it opened or changed to be
    /// checked; false at `exit`.
    fn handle_one(&mut self, message: &Value) -> io::Result<bool> {
        let id = message.get("id").cloned();
        let params = &message["params"];
        let Some(method) = message["method"].as_str() else {
            // An answer to a request of the server's: it makes none.
            return Ok(true);
        };
        match method {
            "initialize" => {
                if let Some(root) = params["rootUri"].as_str().and_then(path_of) {
                    self.root = root;
                } else if let Some(root) = params["rootPath"].as_str() {
                    self.root = PathBuf::from(root);
                }
                self.project = None;
                self.answer(
                    id,
                    json!({
                        "capabilities": {
                            "textDocumentSync": {
                                "openClose": true,
                                "change": 1,
                                "save": {"includeText": false}
                            },
                            "codeActionProvider": {"codeActionKinds": ["quickfix"]}
                        },
                        "serverInfo": {"name": "ljos", "version": env!("CARGO_PKG_VERSION")}
                    }),
                )?;
            }
            "textDocument/didOpen" => {
                let document = &params["textDocument"];
                if let (Some(uri), Some(text)) =
                    (document["uri"].as_str(), document["text"].as_str())
                {
                    self.edited(uri, text, document["version"].as_i64());
                    self.stale(uri);
                }
            }
            "textDocument/didChange" => {
                let uri = params["textDocument"]["uri"].as_str();
                // The whole text: the server asked for full changes.
                let text = params["contentChanges"]
                    .as_array()
                    .and_then(|changes| changes.last())
                    .and_then(|change| change["text"].as_str());
                if let (Some(uri), Some(text)) = (uri, text) {
                    let version = params["textDocument"]["version"].as_i64();
                    self.edited(uri, text, version);
                    self.stale(uri);
                }
            }
            "textDocument/didSave" => {
                // What is on disk may now differ from what was read.
                self.project = None;
                if let Some(uri) = params["textDocument"]["uri"].as_str() {
                    self.saved(uri)?;
                }
                self.all_stale();
            }
            "workspace/didChangeWatchedFiles" => {
                self.project = None;
                self.all_stale();
            }
            "textDocument/didClose" => {
                if let Some(uri) = params["textDocument"]["uri"].as_str() {
                    self.open.remove(uri);
                    self.stale.retain(|stale| stale != uri);
                    // Its file is read as it is on disk again, so an open
                    // file that imports it is checked against that.
                    self.project = None;
                    self.notify(
                        "textDocument/publishDiagnostics",
                        json!({"uri": uri, "diagnostics": []}),
                    )?;
                    self.all_stale();
                }
            }
            "textDocument/codeAction" => {
                let actions = match params["textDocument"]["uri"].as_str() {
                    Some(uri) => self.actions(uri),
                    None => Ok(Vec::new()),
                };
                let actions = match actions {
                    Ok(actions) => {
                        if !actions.is_empty() {
                            // Every file below the root was read.
                            self.unread.clear();
                        }
                        actions
                    }
                    Err((module, e)) => {
                        self.unreadable(&module, e)?;
                        Vec::new()
                    }
                };
                self.answer(id, Value::Array(actions))?;
            }
            "shutdown" => {
                self.shut = true;
                self.answer(id, Value::Null)?;
            }
            "exit" => return Ok(false),
            _ => {
                // A notification the server does not need is ignored; a
                // request is told it has no answer.
                if let Some(id) = id {
                    self.send(&json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {"code": METHOD_NOT_FOUND, "message": format!("`ljos lsp` does not answer `{method}`")}
                    }))?;
                }
            }
        }
        Ok(true)
    }

    /// The editor has `text` for the document at `uri`: it is kept, and put
    /// over its file in the project when the project has been read.
    fn edited(&mut self, uri: &str, text: &str, version: Option<i64>) {
        if let (Some(project), Some(key)) = (
            self.project.as_mut(),
            path_of(uri).and_then(|path| key_below(&self.root, &path)),
        ) {
            overlay(project, &key, text);
        }
        self.open.insert(
            uri.to_owned(),
            Document {
                text: text.to_owned(),
                version,
            },
        );
    }

    /// The document at `uri` is to be checked before the next request.
    fn stale(&mut self, uri: &str) {
        if !self.stale.iter().any(|stale| stale == uri) {
            self.stale.push(uri.to_owned());
        }
    }

    /// Every open document is to be checked again: one may import a file
    /// that changed on disk.
    fn all_stale(&mut self) {
        let mut open: Vec<String> = self.open.keys().cloned().collect();
        open.sort();
        for uri in open {
            self.stale(&uri);
        }
    }

    /// Checks and publishes each document left to check.
    fn check_stale(&mut self) -> io::Result<()> {
        for uri in std::mem::take(&mut self.stale) {
            self.publish(&uri)?;
        }
        Ok(())
    }

    /// The project, read from disk with the open documents put over it
    /// when it has not been read since it was last let go.
    fn project(&mut self) -> io::Result<&Project<QtTypeOracle>> {
        if self.project.is_none() {
            let mut project = Project::load(&self.root, QtTypeOracle)
                .map_err(|e| io::Error::other(format!("{e:#}")))?;
            project.set_only_checked(true);
            self.loads += 1;
            self.apps.clear();
            for (uri, document) in &self.open {
                if let Some(key) = path_of(uri).and_then(|path| key_below(&self.root, &path)) {
                    overlay(&mut project, &key, &document.text);
                }
            }
            self.project = Some(project);
        }
        Ok(self.project.as_ref().expect("the project was just read"))
    }

    /// Publishes what the check finds in the open document at `uri`. A
    /// project that cannot be read is said once, until it is read again,
    /// and nothing is published: no finding is not the same as no check.
    fn publish(&mut self, uri: &str) -> io::Result<()> {
        let path = path_of(uri);
        let key = path.as_deref().and_then(|path| key_below(&self.root, path));
        let diagnostics = match (path.zip(key), self.open.contains_key(uri)) {
            (Some((path, key)), true) => {
                let text = self.open[uri].text.clone();
                self.checks += 1;
                match self.project().map(|_| ()) {
                    Ok(()) => {
                        self.told = false;
                        let app = self.app(&path);
                        let tier = self.tier(&app)?;
                        match ljos_ir::files::split(&key) {
                            Some((file, _)) => {
                                let (project, whole) = self.whole(&app);
                                if whole.is_left_out(&app, file) {
                                    // No part of the program: `ljos check`
                                    // does not look at what its tier lacks
                                    // either.
                                    let mut found =
                                        check(project, &key, &text, Tier::default(), &[]);
                                    // An edge from a file with errors may be
                                    // missing.
                                    if whole.is_unused(&app, file)
                                        && !whole.broken.iter().any(|key| app.has(key))
                                    {
                                        found.push(unreached_hint());
                                    }
                                    found
                                } else {
                                    check(project, &key, &text, tier, &whole.program(&app))
                                }
                            }
                            None => {
                                let project =
                                    self.project.as_ref().expect("the project was just read");
                                check(project, &key, &text, tier, &[])
                            }
                        }
                    }
                    Err(e) => {
                        if !self.told {
                            self.told = true;
                            let message = format!(
                                "ljos: cannot read the project at {}: {e}",
                                self.root.display()
                            );
                            self.notify(
                                "window/showMessage",
                                json!({"type": 1, "message": message}),
                            )?;
                        }
                        return Ok(());
                    }
                }
            }
            _ => Vec::new(),
        };
        self.notify(
            "textDocument/publishDiagnostics",
            json!({"uri": uri, "diagnostics": diagnostics}),
        )
    }

    /// The application the file at `path` is of, as `ljos check` of its
    /// directory finds the manifest.
    fn app(&mut self, path: &Path) -> App {
        let dir = path.parent().unwrap_or(&self.root);
        if let Some(app) = self.apps.get(dir) {
            return app.clone();
        }
        let manifest = crate::tier::manifest_of(dir);
        let of = manifest
            .as_deref()
            .and_then(Path::parent)
            .and_then(|of| key_below(&self.root, of))
            .unwrap_or_default();
        let below = key_below(&self.root, dir).unwrap_or_default();
        let app = App {
            main: main_of(&of, &below, |main| {
                self.project
                    .as_ref()
                    .is_some_and(|project| project.source(main).is_some())
            }),
            dir: of,
            tier: crate::tier::set_by(manifest.as_deref()).map_err(|e| format!("{e:#}")),
        };
        self.apps.insert(dir.to_owned(), app.clone());
        app
    }

    /// The size tier to check the files of `app` for. That its manifest
    /// cannot be understood is said once.
    fn tier(&mut self, app: &App) -> io::Result<Tier> {
        let why = match &app.tier {
            Ok(tier) => {
                self.told_tier.remove(&app.dir);
                return Ok(*tier);
            }
            Err(why) => why,
        };
        if self.told_tier.get(&app.dir) != Some(why) {
            let message = format!("ljos: checked for the \"{}\" tier: {why}", Tier::default());
            self.told_tier.insert(app.dir.clone(), why.clone());
            self.notify("window/showMessage", json!({"type": 1, "message": message}))?;
        }
        Ok(Tier::default())
    }

    /// The project, which was read, and every file of it compiled, with what
    /// the `Main` of `app` reaches of them.
    fn whole(&mut self, app: &App) -> (&Project<QtTypeOracle>, &Whole) {
        let project = self.project.as_ref().expect("the project was read");
        if self.whole.as_ref().is_none_or(|(at, _)| *at != self.loads) {
            self.whole = Some((self.loads, Whole::of(project)));
        }
        let (_, whole) = self.whole.as_mut().expect("the files were compiled");
        whole.reach(project, app);
        (project, whole)
    }

    /// An `.lts` module that is saved has its declaration written again,
    /// with the rest of the project's `.ljos/`, as `ljos check` writes it.
    fn saved(&mut self, uri: &str) -> io::Result<()> {
        let Some(path) = path_of(uri) else {
            return Ok(());
        };
        if path.extension().is_none_or(|e| e != "lts") {
            return Ok(());
        }
        let written = crate::generated::find(None, std::slice::from_ref(&self.root))
            .and_then(|lts| lts.map(|lts| lts.write()).transpose());
        if let Err(e) = written {
            self.notify(
                "window/showMessage",
                json!({"type": 1, "message": format!("ljos: cannot write the declarations: {e:#}")}),
            )?;
        }
        Ok(())
    }

    /// The editor is told, once for the file, that the rename of `module`
    /// to `.lts` is not offered as a file that may import it cannot be read.
    ///
    /// DECISION: `window/showMessage`, as a warning, not `logMessage`: the
    /// author who asked for the fix sees why it is not there, not a log
    /// they would have to open; once for each file keeps it from coming
    /// back on every request for actions, which editors make as the caret
    /// moves.
    fn unreadable(&mut self, module: &Path, e: Unreadable) -> io::Result<()> {
        if !self.unread.insert(e.path.clone()) {
            return Ok(());
        }
        let is_component = module.extension().is_some_and(|e| e == "qml");
        let shown = |path: &Path| {
            path.strip_prefix(&self.root)
                .unwrap_or(path)
                .display()
                .to_string()
        };
        let message = format!(
            "ljos: `{}` cannot be read, so whether it {} `{}` is not known, and the rename to `{}` is not offered: {}",
            shown(&e.path),
            if is_component { "names" } else { "imports" },
            shown(module),
            if is_component { ".ljos" } else { ".lts" },
            e.error
        );
        self.notify("window/showMessage", json!({"type": 2, "message": message}))
    }

    /// The rename to `.lts` of the `.ts` module at `uri`, when it uses
    /// Ljós's syntax, as a workspace edit: the file renamed, and each file
    /// that imports it given the new name.
    ///
    /// # Errors
    /// A file that may import the module cannot be read, with the module.
    fn actions(&self, uri: &str) -> Result<Vec<Value>, (PathBuf, Unreadable)> {
        let Some(path) = path_of(uri) else {
            return Ok(Vec::new());
        };
        let name = path.to_string_lossy();
        let component = name.ends_with(".qml");
        if !component && (!name.ends_with(".ts") || name.ends_with(".d.ts")) {
            return Ok(Vec::new());
        }
        let text = match self.open.get(uri) {
            Some(document) => document.text.clone(),
            None => match std::fs::read_to_string(&path) {
                Ok(text) => text,
                // The module itself is gone or unreadable: its own check
                // says so, and there is nothing to rename.
                Err(_) => return Ok(Vec::new()),
            },
        };
        // An importer the editor has open is edited as the editor has it,
        // saved or not, and for the version it has: an editor whose text
        // has moved on since refuses the edit rather than lose its own.
        let absolute = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
        let open: HashMap<PathBuf, (&str, &Document)> = self
            .open
            .iter()
            .filter_map(|(uri, document)| {
                Some((absolute(&path_of(uri)?), (uri.as_str(), document)))
            })
            .collect();
        let read = |path: &Path| match open.get(&absolute(path)) {
            Some((_, document)) => Ok(document.text.clone()),
            None => std::fs::read_to_string(path),
        };
        // A `.qml` file in Ljós's API is renamed to `.ljos` with what names
        // it by its file name (docs/DIALECT.md §4.23), a `.ts` module that
        // uses Ljós's syntax to `.lts` with what imports it.
        let planned = if component {
            if !ljos_syntax(&text) {
                return Ok(Vec::new());
            }
            plan_ljos_with(&self.root, &path, read).map(|plan| match plan {
                LjosPlan::Rename(rename) => Some(rename),
                _ => None,
            })
        } else {
            plan_lts_with(&self.root, &path, &text, read).map(|plan| match plan {
                LtsPlan::Rename(rename) => Some(rename),
                _ => None,
            })
        };
        let rename = match planned {
            Ok(Some(rename)) => rename,
            Ok(None) => return Ok(Vec::new()),
            Err(e) => return Err((path, e)),
        };
        // A module that imports itself is edited before it is renamed, under
        // the name the editor has it by: an edit of the old name after the
        // rename would make that file again.
        let (own, others): (Vec<_>, Vec<_>) = rename
            .importers
            .iter()
            .partition(|importer| importer.path == rename.target);
        let edit = |importer: &Importer| {
            // The module's own edit is of the name it has before the rename.
            let at = if importer.path == rename.target {
                &rename.module
            } else {
                &importer.path
            };
            let document = match open.get(&absolute(at)) {
                Some((uri, document)) => json!({"uri": uri, "version": document.version}),
                None => json!({"uri": url(at), "version": null}),
            };
            json!({
                "textDocument": document,
                "edits": [{"range": whole(&importer.text), "newText": importer.renamed}],
            })
        };
        let mut changes: Vec<Value> = own.into_iter().map(edit).collect();
        changes.push(json!({
            "kind": "rename",
            "oldUri": url(&rename.module),
            "newUri": url(&rename.target),
        }));
        changes.extend(others.into_iter().map(edit));
        let file = |key: &str| key.rsplit('/').next().unwrap_or(key).to_owned();
        Ok(vec![json!({
            "title": format!("Rename {} to {}", file(&rename.from), file(&rename.to)),
            "kind": "quickfix",
            "edit": {"documentChanges": changes},
        })])
    }

    fn answer(&mut self, id: Option<Value>, result: Value) -> io::Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "id": id.unwrap_or(Value::Null), "result": result}))
    }

    fn notify(&mut self, method: &str, params: Value) -> io::Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    fn send(&mut self, message: &Value) -> io::Result<()> {
        let body = message.to_string();
        write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.out.flush()
    }
}

/// What `ljos check` finds in the file `key` of `project`, whose text the
/// editor has as `text`, as the protocol's diagnostics: the compiler's
/// findings for a QML file, the module's for a `.ts` or `.lts` module.
///
/// DECISION: the server publishes the compiler's findings, which are what
/// `ljos check` reports of one file without `--lint`, and what the file
/// uses that the size tier `tier` lacks, as a file of the program
/// `program`; the project-wide passes (members, lints, `--tsc`) stay with
/// `ljos check`.
fn check(
    project: &Project<QtTypeOracle>,
    key: &str,
    text: &str,
    tier: Tier,
    program: &[(&str, &CompiledFile)],
) -> Vec<Value> {
    let key = key.to_owned();
    let mut cut = false;
    let mut note = None;
    let (failed, found) = if let Some((file, _)) = ljos_ir::files::split(&key) {
        match compile_file(project, file) {
            Ok(compiled) => {
                // What a shaken build could not see in this file: with the
                // component files it is built from, which say whether what
                // it sets holds a url (`AsyncLoader { source }` of a
                // Loader). Every file is a root, so nothing is said to be
                // unreached, and only this file's findings are its own.
                let (used, left_out) = used_components(project, file, &compiled.file);
                cut = left_out;
                let mut files = vec![reach::ReachFile {
                    key: file,
                    compiled: &compiled.file,
                    source: Some(text),
                }];
                files.extend(used.iter().map(|(key, used)| reach::ReachFile {
                    key,
                    compiled: &used.file,
                    source: project.written(key),
                }));
                let name = files[0].name();
                let unseen = reach::analyse(&files, None, project.oracle()).findings;
                let mut found = compiled.diagnostics;
                found.extend(
                    unseen
                        .into_iter()
                        .filter(|finding| finding.file == name)
                        .map(|finding| finding.diagnostic),
                );
                let scripts = if tier.has_scripts() {
                    Vec::new()
                } else {
                    let generated = crate::tier::generate(&compiled.file);
                    crate::tier::needs_engine(&compiled.file, &generated)
                };
                // The file as it is now, and what it is built on, stand for
                // what the program had of them.
                let fresh: HashSet<&str> = files.iter().map(|file| file.key).collect();
                files.extend(program.iter().filter(|(key, _)| !fresh.contains(key)).map(
                    |&(key, compiled)| reach::ReachFile {
                        key,
                        compiled,
                        source: None,
                    },
                ));
                found.extend(Checker::new(tier, &files).file(file, &compiled.reads, &scripts));
                note = tier.note();
                (false, found)
            }
            Err(diagnostics) => (true, diagnostics),
        }
    } else if is_module(&key) {
        let found = check_modules(project, std::slice::from_ref(&key))
            .into_iter()
            .find(|module| module.key == key)
            .map(|module| module.diagnostics)
            .unwrap_or_default();
        (false, found)
    } else {
        return Vec::new();
    };
    let lines: Vec<&str> = text.split('\n').collect();
    found
        .into_iter()
        .map(|d| {
            let line = d.span.line.saturating_sub(1);
            let start = json!({
                "line": line,
                "character": utf16(lines.get(line as usize).copied().unwrap_or(""), d.span.column.saturating_sub(1)),
            });
            json!({
                "range": {"start": start, "end": start},
                "severity": match d.severity {
                    _ if failed => 1,
                    Severity::Error => 1,
                    Severity::Warning => 2,
                    // The protocol's Hint.
                    Severity::Hint => 4,
                },
                "code": d.code.as_str(),
                "source": "ljos",
                "message": d.message,
            })
        })
        .chain(cut.then(components_cut_note))
        .chain(note.map(|note| information("outside-tier", &note)))
        .collect()
}

/// That the check stopped at [`USED_COMPONENTS`] component files, said
/// at the file's start as information: a url set in one of the files
/// past them is not known to be one, so its `dynamic-reach` warning may
/// be missing. Nothing is said to be unused for it.
///
/// DECISION: a note in the file's diagnostics, not a log line: the server
/// has no log channel, and the note is where the missing warning would
/// have been looked for.
fn components_cut_note() -> Value {
    information(
        "dynamic-reach",
        &format!(
            "only the first {USED_COMPONENTS} component files this file is built on were read; \
             a computed url set in one of the rest is not warned of"
        ),
    )
}

/// What the check says about itself, at the file's start: the protocol has
/// no finding without a place.
fn information(code: &str, message: &str) -> Value {
    let start = json!({"line": 0, "character": 0});
    json!({
        "range": {"start": start, "end": start},
        // The protocol's Information.
        "severity": 3,
        "code": code,
        "source": "ljos",
        "message": message,
    })
}

/// How many component files a check of one file compiles for what its
/// objects are built on: a project deeper than this is one an edit is not
/// to wait on, and what is past it is only not known to hold a url.
const USED_COMPONENTS: usize = 64;

/// The component files of `project` the objects of `file` (key `key`) are
/// built on, and theirs, compiled; and whether there were more than
/// [`USED_COMPONENTS`] of them, so some were left out.
fn used_components(
    project: &Project<QtTypeOracle>,
    key: &str,
    file: &ljos_ir::CompiledFile,
) -> (Vec<(String, ljos_compiler::Compiled)>, bool) {
    fn built_on(file: &ljos_ir::CompiledFile, queue: &mut std::collections::VecDeque<String>) {
        for component in &file.components {
            for object in &component.objects {
                if let ljos_ir::TypeRef::Component { file, .. } = &object.ty {
                    queue.push_back(file.clone());
                }
            }
        }
    }
    let mut seen = HashSet::from([key.to_owned()]);
    let mut queue = std::collections::VecDeque::new();
    built_on(file, &mut queue);
    let mut out = Vec::new();
    while let Some(key) = queue.pop_front() {
        if !seen.insert(key.clone()) {
            continue;
        }
        // Past the cap only on a file not yet read: one met again is no
        // more left out than it was.
        if out.len() >= USED_COMPONENTS {
            return (out, true);
        }
        if let Ok(compiled) = compile_file(project, &key) {
            built_on(&compiled.file, &mut queue);
            out.push((key, compiled));
        }
    }
    (out, false)
}

impl Whole {
    fn of(project: &Project<QtTypeOracle>) -> Self {
        let mut whole = Self {
            files: BTreeMap::new(),
            broken: Vec::new(),
            reached: HashMap::new(),
        };
        for key in project.files() {
            let compiled = compile_file(project, key);
            if compiled.as_ref().ok().is_none_or(|file| file.has_errors()) {
                whole.broken.push(key.to_owned());
            }
            if let Ok(compiled) = compiled {
                whole.files.insert(key.to_owned(), compiled.file);
            }
        }
        whole
    }

    /// Works out what the `Main` of `app` reaches, once.
    fn reach(&mut self, project: &Project<QtTypeOracle>, app: &App) {
        let main = &app.main;
        if !self.files.contains_key(main) || self.reached.contains_key(main) {
            return;
        }
        let files: Vec<reach::ReachFile<'_>> = self
            .files
            .iter()
            .map(|(key, compiled)| reach::ReachFile {
                key,
                compiled,
                source: project.written(key),
            })
            .collect();
        let reached = reach::analyse(&files, Some(main), project.oracle()).reach;
        self.reached.insert(main.clone(), reached);
    }

    /// The files of the program `app` is, by key: what its `Main` reaches,
    /// or where it has none all that are below it.
    fn program(&self, app: &App) -> Vec<(&str, &CompiledFile)> {
        let reached = self.reached.get(&app.main);
        self.files
            .iter()
            .filter(|(key, file)| match reached {
                Some(reached) => reached.files.contains(&file.dialect.file_name(key)),
                None => app.has(key),
            })
            .map(|(key, file)| (key.as_str(), file))
            .collect()
    }

    /// Whether the `Main` of `app` does not reach the file `key`. One that
    /// is not among the files, as it was not when they were read, is not
    /// said to be left out.
    fn is_left_out(&self, app: &App, key: &str) -> bool {
        let (Some(reached), Some(file)) = (self.reached.get(&app.main), self.files.get(key)) else {
            return false;
        };
        !reached.files.contains(&file.dialect.file_name(key))
    }

    /// Whether nothing at all is known to use the file `key`, as
    /// `ljos check` says it. One that is left out may still be a test's, or
    /// one an address worked out while the program runs may name.
    fn is_unused(&self, app: &App, key: &str) -> bool {
        self.reached
            .get(&app.main)
            .zip(self.files.get(key))
            .is_some_and(|(reached, file)| reached.unreached.contains(&file.dialect.file_name(key)))
    }
}

/// That nothing reaches the file, said at its start: the protocol has no
/// finding without a place.
fn unreached_hint() -> Value {
    let start = json!({"line": 0, "character": 0});
    json!({
        "range": {"start": start, "end": start},
        "severity": 4,
        "code": "unreached-file",
        "source": "ljos",
        "message": "nothing reaches this file from Main",
    })
}

/// Puts `text` over the file `key` of `project`, as the editor has it.
fn overlay(project: &mut Project<QtTypeOracle>, key: &str, text: &str) {
    if let Some((file, dialect)) = ljos_ir::files::split(key) {
        if project.source(file) != Some(text) {
            project.add_as(file, dialect, text);
        }
    } else if is_module(key) && project.script(key) != Some(text) {
        project.add_script(key, text);
    } else if ljos_front::project::is_shader(key) && project.shader(key) != Some(text) {
        project.add_shader(key, text);
    }
}

fn is_module(key: &str) -> bool {
    key.ends_with(".lts") || (key.ends_with(".ts") && !key.ends_with(".d.ts"))
}

/// `path`'s key below `root`, with `/` between its parts.
fn key_below(root: &Path, path: &Path) -> Option<String> {
    let absolute = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
    let (root, path) = (absolute(root), absolute(path));
    let below = path.strip_prefix(&root).ok()?;
    let parts: Vec<&str> = below
        .components()
        .map(|c| c.as_os_str().to_str())
        .collect::<Option<_>>()?;
    Some(parts.join("/"))
}

/// The protocol counts a line's characters in UTF-16 units; the checker
/// counts them as characters.
fn utf16(line: &str, characters: u32) -> u32 {
    line.chars()
        .take(characters as usize)
        .map(|c| c.len_utf16() as u32)
        .sum()
}

/// The range of all of `text`.
fn whole(text: &str) -> Value {
    let lines: Vec<&str> = text.split('\n').collect();
    let last = lines.last().copied().unwrap_or("");
    json!({
        "start": {"line": 0, "character": 0},
        "end": {"line": lines.len() - 1, "character": utf16(last, u32::MAX)},
    })
}

/// A path as a `file:` URL: each byte outside the unreserved set and `/`
/// is written as `%XX`.
fn url(path: &Path) -> String {
    let mut out = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The path of a `file:` URL; None for any other.
fn path_of(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(byte) = rest
                .get(i + 1..i + 3)
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok().map(PathBuf::from)
}

/// One message of the base protocol: its headers, then as many bytes of
/// JSON as `Content-Length` says. None at the end of the input.
fn read(input: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length: Option<usize> = None;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header)? == 0 {
            return Ok(None);
        }
        let header = header.trim_end();
        if header.is_empty() {
            if length.is_some() {
                break;
            }
            continue;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok();
        }
    }
    let mut body = vec![0; length.unwrap_or(0)];
    input.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Write};

    use serde_json::{Value, json};

    use super::{path_of, read, serve, url};

    fn send(to: &mut impl Write, message: Value) {
        let body = message.to_string();
        write!(to, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        to.flush().unwrap();
    }

    /// An editor's session over pipes, in this process: what is published
    /// for an opened file comes before the answer to `shutdown`, and
    /// `exit` after it ends the server with 0.
    #[test]
    fn a_session_over_pipes_publishes_the_check_before_shutdown_is_answered() {
        let dir = tempfile::tempdir().unwrap();
        let pad = dir.path().join("Pad.ljos");
        let text = "import Ljos.Ui\nItem {\n    property real gap: 4\n    function grow() { gap = \"8\" }\n}\n";
        std::fs::write(&pad, text).unwrap();
        let (to_server, mut from_editor) = std::io::pipe().unwrap();
        let (from_server, to_editor) = std::io::pipe().unwrap();
        let root = dir.path().to_owned();
        let server = std::thread::spawn(move || serve(BufReader::new(to_server), to_editor, root));
        let uri = url(&pad);
        send(
            &mut from_editor,
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"rootUri": url(dir.path()), "capabilities": {}}}),
        );
        send(
            &mut from_editor,
            json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}),
        );
        send(
            &mut from_editor,
            json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "qml", "version": 1, "text": text}}}),
        );
        send(
            &mut from_editor,
            json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
        );
        let mut heard = BufReader::new(from_server);
        let mut published = None;
        loop {
            let message = read(&mut heard)
                .unwrap()
                .expect("the server answers shutdown");
            if message["method"] == "textDocument/publishDiagnostics" {
                published = Some(message["params"]["diagnostics"].clone());
            }
            if message["id"] == 2 {
                break;
            }
        }
        send(
            &mut from_editor,
            json!({"jsonrpc": "2.0", "method": "exit"}),
        );
        assert_eq!(server.join().unwrap().unwrap(), 0);
        let published =
            published.expect("the opened file is published before shutdown is answered");
        assert_eq!(published.as_array().map(Vec::len), Some(1), "{published}");
        assert_eq!(published[0]["code"], "ts-assign-type");
        assert_eq!(
            published[0]["range"]["start"],
            json!({"line": 3, "character": 22})
        );
    }

    /// A keystroke is checked against the project as it was read, with the
    /// changed text put in it: the project is read from disk again only
    /// when a file is saved.
    #[test]
    fn the_project_is_read_once_and_again_only_on_a_save() {
        let dir = tempfile::tempdir().unwrap();
        let pad = dir.path().join("Pad.qml");
        std::fs::write(&pad, "import Ljos.Ui\nItem {}\n").unwrap();
        std::fs::write(dir.path().join("Other.qml"), "import Ljos.Ui\nItem {}\n").unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        let uri = url(&pad);
        let change = |n: i64, text: &str| json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {"textDocument": {"uri": uri, "version": n}, "contentChanges": [{"text": text}]}});
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "qml", "version": 1, "text": "import Ljos.Ui\nItem {}\n"}}}))
            .unwrap();
        for (n, text) in [
            (2, "import Ljos.Ui\nItem { }\n"),
            (3, "import Ljos.Ui\nItem {  }\n"),
        ] {
            server.handle(&change(n, text)).unwrap();
        }
        assert_eq!(server.loads, 1, "one read for an open and two changes");
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didSave", "params": {"textDocument": {"uri": uri}}}))
            .unwrap();
        server
            .handle(&change(4, "import Ljos.Ui\nItem {}\n"))
            .unwrap();
        assert_eq!(server.loads, 2, "read again after the save");
    }

    /// Changes that came one after another before the server got to them
    /// are checked once, as the last has the text: a burst of keystrokes
    /// does not queue a check for each, and what is published is the last.
    #[test]
    fn changes_that_came_together_are_checked_once() {
        let dir = tempfile::tempdir().unwrap();
        let pad = dir.path().join("Pad.ljos");
        std::fs::write(&pad, "import Ljos.Ui\nItem {}\n").unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        let uri = url(&pad);
        let change = |n: i64, text: &str| json!({"jsonrpc": "2.0", "method": "textDocument/didChange", "params": {"textDocument": {"uri": uri, "version": n}, "contentChanges": [{"text": text}]}});
        server
            .handle_all(&[
                json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "qml", "version": 1, "text": "import Ljos.Ui\nItem {}\n"}}}),
                change(2, "import Ljos.Ui\nItem { property real gap: \"8\" }\n"),
                change(3, "import Ljos.Ui\nItem { property real gap: 8 }\n"),
                json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown"}),
            ])
            .unwrap();
        assert_eq!(
            server.checks, 1,
            "one check for an open and two changes that came with it"
        );
        let said = String::from_utf8(server.out).unwrap();
        let published = said.matches("textDocument/publishDiagnostics").count();
        assert_eq!(published, 1, "{said}");
        assert!(said.contains("\"diagnostics\":[]"), "{said}");
        assert!(
            said.find("publishDiagnostics") < said.find("\"id\":2"),
            "published before shutdown is answered: {said}"
        );
    }

    /// A project that cannot be read is said, not published as a file with
    /// nothing wrong in it.
    #[test]
    fn a_project_that_cannot_be_read_is_said_and_nothing_is_published() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("gone");
        let mut server = super::Server::new(root.clone(), Vec::new());
        let uri = url(&root.join("Pad.qml"));
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "qml", "version": 1, "text": "import Ljos.Ui\nItem {}\n"}}}))
            .unwrap();
        let said = String::from_utf8(server.out).unwrap();
        assert!(said.contains("window/showMessage"), "{said}");
        assert!(said.contains("cannot read the project"), "{said}");
        assert!(!said.contains("publishDiagnostics"), "{said}");
    }

    /// A module that imports itself is edited before it is renamed, at the
    /// name the editor has it open under, so the edit does not make a file
    /// of the old name again.
    #[test]
    fn a_module_that_imports_itself_is_edited_before_it_is_renamed() {
        let dir = tempfile::tempdir().unwrap();
        let size = dir.path().join("size.ts");
        let text = "import * as Me from \"./size.ts\"\nexport const k: number = match (1) { default: 2 }\n";
        std::fs::write(&size, text).unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        let uri = url(&size);
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "typescript", "version": 3, "text": text}}}))
            .unwrap();
        let actions = server.actions(&uri).unwrap();
        let changes = actions[0]["edit"]["documentChanges"].as_array().unwrap();
        assert_eq!(changes.len(), 2, "{changes:?}");
        assert_eq!(
            changes[0]["textDocument"],
            json!({"uri": uri, "version": 3}),
            "{changes:?}"
        );
        assert_eq!(changes[1]["kind"], "rename", "{changes:?}");
    }

    /// A file that cannot be read may import the module, so the rename is
    /// not offered; the editor is told why, naming the file, once for the
    /// file and not on every request for actions.
    #[test]
    fn a_file_that_cannot_be_read_is_said_once_and_no_rename_is_offered() {
        let dir = tempfile::tempdir().unwrap();
        let mut pad = b"import \"size.ts\" as Size\nItem { property string s: \"".to_vec();
        pad.extend([0xff, 0xfe]);
        pad.extend(b"\" }\n");
        std::fs::write(dir.path().join("Pad.qml"), pad).unwrap();
        let size = dir.path().join("size.ts");
        let text = "export const k: number = match (1) { default: 2 }\n";
        std::fs::write(&size, text).unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        let uri = url(&size);
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "typescript", "version": 1, "text": text}}}))
            .unwrap();
        let ask = |id: i64| json!({"jsonrpc": "2.0", "id": id, "method": "textDocument/codeAction", "params": {"textDocument": {"uri": uri}, "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}}, "context": {"diagnostics": []}}});
        server.handle(&ask(2)).unwrap();
        server.handle(&ask(3)).unwrap();
        let mut heard = &server.out[..];
        let mut messages = Vec::new();
        while let Some(message) = read(&mut heard).unwrap() {
            messages.push(message);
        }
        let told: Vec<&Value> = messages
            .iter()
            .filter(|m| m["method"] == "window/showMessage")
            .collect();
        assert_eq!(told.len(), 1, "said once: {messages:?}");
        let message = told[0]["params"]["message"].as_str().unwrap();
        assert!(message.contains("Pad.qml"), "{message}");
        assert!(message.contains("size.ts"), "{message}");
        for id in [2, 3] {
            let answer = messages.iter().find(|m| m["id"] == id).unwrap();
            assert_eq!(answer["result"], json!([]), "{answer}");
        }
    }

    /// The last diagnostics published for `Main.ljos`, whose text is
    /// `main`, in a project of the size tier `tier`; and what the editor
    /// was told in a message.
    fn published_for(tier: &str, main: &str) -> (Vec<Value>, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("Cargo.toml"),
            format!("[package.metadata.ljos]\ntier = \"{tier}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.path().join("Main.ljos"), main).unwrap();
        let spare = "import Ljos.Ui\nListView {}\n";
        std::fs::write(dir.path().join("Spare.ljos"), spare).unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        // The file nothing reaches first: `Main.ljos` is the last published.
        for (name, text) in [("Spare.ljos", spare), ("Main.ljos", main)] {
            let uri = url(&dir.path().join(name));
            server
                .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": uri, "languageId": "qml", "version": 1, "text": text}}}))
                .unwrap();
        }
        let mut heard = &server.out[..];
        let (mut published, mut told) = (Vec::new(), Vec::new());
        while let Some(message) = read(&mut heard).unwrap() {
            let params = &message["params"];
            match message["method"].as_str() {
                Some("textDocument/publishDiagnostics") => {
                    published.push(params["diagnostics"].as_array().unwrap().clone());
                }
                Some("window/showMessage") => {
                    told.push(params["message"].as_str().unwrap().to_owned());
                }
                _ => {}
            }
        }
        assert_eq!(published.len(), 2, "{published:?}");
        assert!(
            published[0].iter().all(|d| d["code"] == "unreached-file"),
            "a file nothing reaches is no part of the program: {published:?}"
        );
        (published.pop().unwrap(), told)
    }

    /// The editor is told what `ljos check` says of the size tier the
    /// project's manifest sets, at the same place.
    #[test]
    fn what_the_projects_size_tier_lacks_is_published() {
        let main = "import Ljos.Ui\nItem {\n    ListView {}\n}\n";
        let (found, told) = published_for("device", main);
        assert_eq!(told, Vec::<String>::new());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["code"], "outside-tier");
        assert_eq!(found[0]["severity"], 1);
        assert_eq!(
            found[0]["range"]["start"],
            json!({"line": 2, "character": 4})
        );
        let message = found[0]["message"].as_str().unwrap();
        assert!(
            message.contains("ListView is not in the \"device\" tier"),
            "{message}"
        );
        assert_eq!(published_for("app", main).0, Vec::<Value>::new());
        // The tier is not built yet, and the editor says so.
        let (found, _) = published_for("panel", "import Ljos.Ui\nItem {}\n");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0]["severity"], 3, "{found:?}");
    }

    /// A tier there is none of is said once, not for every file, and the
    /// files are checked as an application's.
    #[test]
    fn a_tier_there_is_none_of_is_said_once() {
        let (found, told) = published_for("tiny", "import Ljos.Ui\nItem {\n    ListView {}\n}\n");
        assert_eq!(found, Vec::<Value>::new());
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(
            told[0].contains("Cargo.toml") && told[0].contains("\"tiny\" is no size tier"),
            "{told:?}"
        );
    }

    fn opened(path: &std::path::Path) -> Value {
        let text = std::fs::read_to_string(path).unwrap();
        json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": url(path), "languageId": "qml", "version": 1, "text": text}}})
    }

    /// The findings that a file is outside its tier among the last
    /// published for each document, as `ljos check` prints them.
    fn outside_tier(
        server: &super::Server<Vec<u8>>,
        root: &std::path::Path,
    ) -> std::collections::BTreeSet<String> {
        let mut heard = &server.out[..];
        let mut last = std::collections::HashMap::new();
        while let Some(message) = read(&mut heard).unwrap() {
            if message["method"] == "textDocument/publishDiagnostics" {
                let uri = message["params"]["uri"].as_str().unwrap().to_owned();
                last.insert(uri, message["params"]["diagnostics"].clone());
            }
        }
        last.iter()
            .flat_map(|(uri, found)| {
                let name = super::key_below(root, &super::path_of(uri).unwrap()).unwrap();
                found
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|d| d["code"] == "outside-tier")
                    .map(move |d| {
                        let start = &d["range"]["start"];
                        format!(
                            "{name}:{}:{}: error: {} [outside-tier]",
                            start["line"].as_u64().unwrap() + 1,
                            start["character"].as_u64().unwrap() + 1,
                            d["message"].as_str().unwrap()
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The editor and `ljos check` have one list of findings, for each
    /// application of a workspace: its own manifest's tier, and the files
    /// its own `Main` reaches and no other.
    #[test]
    fn a_workspace_is_told_what_ljos_check_says_of_each_application() {
        let dir = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        };
        let device = "[package.metadata.ljos]\ntier = \"device\"\n";
        write("Cargo.toml", "[workspace]\n");
        write("apps/clock/Cargo.toml", device);
        write("apps/lamp/Cargo.toml", device);
        write("apps/desk/Cargo.toml", "[package]\nname = \"desk\"\n");
        // Its `Main` is in a directory beside its manifest.
        write("apps/radio/Cargo.toml", device);
        // What the root's parent has is not told: the page is not built on
        // by `Glow`, and is of the program all the same.
        let glow = "import Ljos.Ui\nItem { visible: parent.state === \"on\" }\n";
        let declares = "import Ljos.Ui\nItem { property string state: \"\" }\n";
        let documents = [
            write(
                "apps/clock/Main.ljos",
                "import Ljos.Ui\nItem {\n    Glow {}\n    Loader { source: \"Page.ljos\" }\n}\n",
            ),
            write("apps/clock/Glow.ljos", glow),
            write("apps/clock/Page.ljos", declares),
            write(
                "apps/lamp/Main.ljos",
                "import Ljos.Ui\nItem {\n    Glow {}\n    ListView {}\n}\n",
            ),
            write("apps/lamp/Glow.ljos", glow),
            write("apps/lamp/Spare.ljos", declares),
            write(
                "apps/desk/Main.ljos",
                "import Ljos.Ui\nItem {\n    ListView {}\n}\n",
            ),
            write(
                "apps/radio/qml/Main.ljos",
                "import Ljos.Ui\nItem {\n    Glow {}\n}\n",
            ),
            write("apps/radio/qml/Glow.ljos", glow),
            write("apps/radio/qml/Spare.ljos", declares),
        ];
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        for path in &documents {
            server.handle(&opened(path)).unwrap();
        }
        let mut checked = crate::check::Checked::default();
        for app in ["apps/clock", "apps/lamp", "apps/desk", "apps/radio/qml"] {
            let path = dir.path().join(app);
            checked.set_tier(None, &path);
            checked.project(&path, app, None, &[]).unwrap();
        }
        let said: std::collections::BTreeSet<String> = checked
            .diagnostics
            .into_iter()
            .filter(|line| line.ends_with("[outside-tier]"))
            .collect();
        assert_eq!(outside_tier(&server, dir.path()), said);
        let places: Vec<&str> = said
            .iter()
            .map(|line| line.split(": ").next().unwrap())
            .collect();
        assert_eq!(
            places,
            [
                "apps/clock/Main.ljos:4:5",
                "apps/lamp/Glow.ljos:2:17",
                "apps/lamp/Main.ljos:4:5",
                "apps/radio/qml/Glow.ljos:2:17",
            ]
        );
    }

    #[test]
    fn an_applications_main_is_the_first_there_is_from_its_manifest_to_the_file() {
        for (there, app, dir, main) in [
            ("Main", "", "", "Main"),
            ("Main parts/Main", "", "parts/dials", "Main"),
            ("a/qml/Main", "a", "a/qml/parts", "a/qml/Main"),
            (
                "a/qml/Main a/qml/parts/Main",
                "a",
                "a/qml/parts",
                "a/qml/Main",
            ),
            // Neither what is above the manifest nor what is beside the way.
            ("Main ab/Main a/qml/Main", "a", "a/src", "a/Main"),
            ("", "", "parts", "Main"),
        ] {
            let is_there = |main: &str| there.split(' ').any(|key| key == main);
            let found = super::main_of(app, dir, is_there);
            assert_eq!(found, main, "{there:?}, {app:?}, {dir:?}");
        }
    }

    /// A manifest that changed while no document did has every open one
    /// checked for the tier it now sets.
    #[test]
    fn a_changed_manifest_has_the_open_documents_checked_again() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("Main.ljos");
        let manifest = dir.path().join("Cargo.toml");
        std::fs::write(&main, "import Ljos.Ui\nItem {\n    ListView {}\n}\n").unwrap();
        std::fs::write(&manifest, "[package]\nname = \"clock\"\n").unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        server.handle(&opened(&main)).unwrap();
        assert!(outside_tier(&server, dir.path()).is_empty());
        std::fs::write(&manifest, "[package.metadata.ljos]\ntier = \"device\"\n").unwrap();
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "workspace/didChangeWatchedFiles", "params": {"changes": [{"uri": url(&manifest), "type": 2}]}}))
            .unwrap();
        assert_eq!(outside_tier(&server, dir.path()).len(), 1);
    }

    /// What is published for `Main.qml`, which places `before` components
    /// of the project and then a Loader of the project with a computed
    /// source.
    fn published_past(before: usize) -> Vec<Value> {
        let dir = tempfile::tempdir().unwrap();
        let mut main = String::from("import QtQuick\nItem {\n    property string page: \"Page\"\n");
        for n in 0..before {
            std::fs::write(
                dir.path().join(format!("Part{n}.qml")),
                "import QtQuick\nItem {}\n",
            )
            .unwrap();
            main.push_str(&format!("    Part{n} {{}}\n"));
        }
        std::fs::write(
            dir.path().join("AsyncLoader.qml"),
            "import QtQuick\nLoader { asynchronous: true }\n",
        )
        .unwrap();
        main.push_str("    AsyncLoader { source: page + \".qml\" }\n}\n");
        let path = dir.path().join("Main.qml");
        std::fs::write(&path, &main).unwrap();
        let mut server = super::Server::new(dir.path().to_owned(), Vec::new());
        server
            .handle(&json!({"jsonrpc": "2.0", "method": "textDocument/didOpen", "params": {"textDocument": {"uri": url(&path), "languageId": "qml", "version": 1, "text": main}}}))
            .unwrap();
        let mut heard = &server.out[..];
        let mut published = None;
        while let Some(message) = read(&mut heard).unwrap() {
            if message["method"] == "textDocument/publishDiagnostics" {
                published = message["params"]["diagnostics"].as_array().cloned();
            }
        }
        published.expect("Main.qml is published")
    }

    /// The component walk stops at its cap, and says so: the Loader that
    /// is the 65th component file is not read, so its computed source is
    /// not warned of, and the file is told the walk was cut.
    #[test]
    fn a_composition_past_the_component_cap_is_told_it_was_cut() {
        let at = |found: &[Value], severity: i64| {
            found
                .iter()
                .filter(|d| d["code"] == "dynamic-reach" && d["severity"] == severity)
                .count()
        };
        let within = published_past(super::USED_COMPONENTS - 1);
        assert_eq!(at(&within, 2), 1, "the 64th is read: {within:?}");
        assert_eq!(at(&within, 3), 0, "nothing was cut: {within:?}");
        let past = published_past(super::USED_COMPONENTS);
        assert_eq!(at(&past, 2), 0, "the 65th is not read: {past:?}");
        assert_eq!(at(&past, 3), 1, "the cut is said: {past:?}");
        let note = past.iter().find(|d| d["severity"] == 3).unwrap();
        assert_eq!(note["range"]["start"], json!({"line": 0, "character": 0}));
        assert!(
            note["message"]
                .as_str()
                .unwrap()
                .contains("first 64 component files"),
            "{note}"
        );
    }

    #[test]
    fn a_url_is_read_back_as_its_path() {
        let path = std::path::Path::new("/a b/ljós/width.lts");
        assert_eq!(url(path), "file:///a%20b/lj%C3%B3s/width.lts");
        assert_eq!(path_of(&url(path)).as_deref(), Some(path));
    }

    #[test]
    fn a_server_whose_input_ends_without_shutdown_exits_with_1() {
        assert_eq!(
            serve(&b""[..], Vec::new(), std::env::temp_dir()).unwrap(),
            1
        );
    }
}
