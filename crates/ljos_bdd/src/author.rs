//! The authoring tools as an agent and an author meet them
//! (`features/tooling`): a project in a directory of its own, `ljos mcp`
//! started on it and spoken to over its pipes, and `ljos` run in it.
//!
//! The program is a child and not a library. The tools run this crate's own
//! scenarios (`features_run`), so the crate that has them depends on this
//! one and cannot be linked here; and a scenario should meet what an
//! author's agent meets, which is the program.

use std::{
    collections::BTreeMap,
    fs,
    io::{BufRead, BufReader, Write},
    path::{Component, Path, PathBuf},
    process::{ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        mpsc::{Receiver, RecvTimeoutError, channel},
    },
    time::{Duration, Instant},
};

use ljos::build::tier::Tier;
use ljos_child::Reaped;
use serde_json::{Value, json};

mod bundled;
mod desktop;
mod midway;
mod packed;
pub(crate) mod rate;
mod set;
mod suite_task;
pub use desktop::Setting;
pub use midway::End;
pub use packed::{Errors, Given, Log, Packing, Signing};
pub use set::{Dynamic, Mapped, Program, Set, static_program_stands_alone};

use crate::backend::{
    inspector::{self, Answer, Ask, Refusal, Seen},
    testrun,
};
use crate::wake_cause;

/// How long the server may take over one request. A scenario that waits for
/// a run asks for 20 seconds of it.
const ANSWER: Duration = Duration::from_secs(60);
/// How long the server may take to leave once nobody talks to it.
const LEAVE: Duration = Duration::from_secs(5);

const NOT_COUNTED: &str =
    "the wakes were not counted; use `When the wakes of the application's threads are counted`";

/// The first line of a doc string, when it only says what the text is.
const LABELS: [&str; 11] = [
    "qml", "ljos", "xml", "json", "text", "markdown", "toml", "gherkin", "sh", "ts", "js",
];

/// A doc string as the file or the text it stands for: without its label
/// and without the spaces it is indented by.
#[must_use]
pub fn text_of(doc: &str) -> String {
    let body = match doc.split_once('\n') {
        Some((first, rest)) if LABELS.contains(&first.trim()) => rest,
        _ => doc,
    };
    inspector::dedent(body)
}

/// What `ljos` said when the author ran it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    pub status: i32,
    /// Its output and its errors, in the order they were written; a
    /// repository task's errors come first, then its output.
    pub output: String,
    /// Its output alone, kept for a repository task, whose output a
    /// program reads.
    pub stdout: Option<String>,
}

impl Ran {
    /// # Errors
    /// The command printed something else.
    pub fn printed(&self, want: &str) -> Result<(), String> {
        if same_text(&self.output, want) {
            Ok(())
        } else {
            Err(format!("the command printed:\n{}", self.output))
        }
    }

    /// # Errors
    /// The command wrote something else to its output, or its output was
    /// not kept apart from its errors.
    pub fn printed_alone(&self, want: &str) -> Result<(), String> {
        let stdout = self.stdout.as_deref().ok_or_else(|| {
            "only a repository task's output is kept apart from its errors".to_owned()
        })?;
        if same_text(stdout, want) {
            Ok(())
        } else {
            Err(format!(
                "the command wrote to its output:\n{stdout}\nand in all:\n{}",
                self.output
            ))
        }
    }

    /// # Errors
    /// The command ended with another status.
    pub fn exited(&self, status: i32) -> Result<(), String> {
        if self.status == status {
            Ok(())
        } else {
            Err(format!(
                "the command exited with status {}, not {status}:\n{}",
                self.status, self.output
            ))
        }
    }

    /// # Errors
    /// `text` is in the output though `present` is false, or the reverse.
    pub fn mentions(&self, text: &str, present: bool) -> Result<(), String> {
        match (self.output.contains(text), present) {
            (true, true) | (false, false) => Ok(()),
            (false, true) => Err(format!(
                "{text:?} is not in what the command printed:\n{}",
                self.output
            )),
            (true, false) => Err(format!(
                "{text:?} is in what the command printed:\n{}",
                self.output
            )),
        }
    }

    /// # Errors
    /// `text` is not in the output exactly once.
    pub fn mentions_once(&self, text: &str) -> Result<(), String> {
        match self.output.matches(text).count() {
            1 => Ok(()),
            n => Err(format!(
                "{text:?} is in what the command printed {n} times, not once:\n{}",
                self.output
            )),
        }
    }
}

/// Whether a file a step read is the file a doc string gives, the doc
/// string as the scenario has it: the doc string loses its label and its
/// indent, and the file keeps every line and every space it has. Only its
/// last line end is let go, which a doc string cannot carry; a space at the
/// end of a line counts, as in a template literal it is part of a value.
pub(crate) fn same_file(file: &str, doc: &str) -> bool {
    file.strip_suffix('\n').unwrap_or(file) == text_of(doc)
}

/// Whether two texts are the same but for the line ends a doc string
/// cannot carry: the last one, and spaces before one.
pub(crate) fn same_text(actual: &str, want: &str) -> bool {
    let lines = |text: &str| -> Vec<String> {
        text.trim_end_matches('\n')
            .lines()
            .map(|l| l.trim_end().to_owned())
            .collect()
    };
    lines(actual) == lines(want)
}

/// The tools a prompt names, in the order it first names them: the words in
/// backticks that have an underscore and nothing but small letters.
#[must_use]
pub fn tools_named(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (index, word) in text.split('`').enumerate() {
        let tool = index % 2 == 1
            && word.contains('_')
            && word.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        if tool && !out.iter().any(|known| known == word) {
            out.push(word.to_owned());
        }
    }
    out
}

/// `ljos mcp` or `ljos attach`, running, and the pipe it answers on.
struct Server {
    /// The command, as errors name it.
    name: &'static str,
    child: Reaped,
    /// `None` once the pipe is closed, which is how the server is told to
    /// leave.
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    next: u64,
}

impl Server {
    /// `ljos mcp` on the project.
    fn start(dir: &Path, caps: &str, runner: Option<&Path>) -> Result<(Self, Value), String> {
        let bin = testrun::ljos_bin().map_err(|e| e.to_string())?;
        let mut command = Command::new(bin);
        command.arg("mcp").arg("--project").arg(dir);
        if !caps.is_empty() {
            command.arg("--caps").arg(caps);
        }
        if let Some(runner) = runner {
            command.arg("--features-runner").arg(runner);
        }
        Self::speak(command.current_dir(dir), "`ljos mcp`")
    }

    /// `ljos attach` on the inspector whose token is in `token_file`, as
    /// an agent that starts its servers as programs reaches a running
    /// application.
    fn attach(dir: &Path, token_file: &Path) -> Result<(Self, Value), String> {
        let bin = testrun::ljos_bin().map_err(|e| e.to_string())?;
        let mut command = Command::new(bin);
        command.arg("attach").arg(token_file);
        Self::speak(command.current_dir(dir), "`ljos attach`")
    }

    /// Starts `command` and greets it as an MCP client does.
    fn speak(command: &mut Command, name: &'static str) -> Result<(Self, Value), String> {
        let mut child = Reaped::spawn(
            command
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                // The log is the server's own; what an agent sees is the answers.
                .stderr(Stdio::null()),
        )
        .map_err(|e| format!("cannot start {name}: {e}"))?;
        let stdin = child.stdin.take();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("{name} has no output"))?;
        let (send, lines) = channel();
        // A read cannot be given up, so a thread reads and the requests
        // wait on the channel, where they can. It ends with the pipe.
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut server = Server {
            name,
            child,
            stdin,
            lines,
            next: 0,
        };
        let hello = server
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-11-25",
                    "capabilities": {},
                    "clientInfo": { "name": "ljos_bdd", "version": "0" },
                }),
            )?
            .map_err(|e| format!("{name} refused the client: {e}"))?;
        server.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
        Ok((server, hello))
    }

    fn send(&mut self, message: &Value) -> Result<(), String> {
        let name = self.name;
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| format!("{name} was told to leave"))?;
        writeln!(stdin, "{message}")
            .and_then(|()| stdin.flush())
            .map_err(|e| format!("{name} does not listen: {e}"))
    }

    /// One request and its answer: the result, or the protocol's error.
    fn request(&mut self, method: &str, params: Value) -> Result<Result<Value, Value>, String> {
        let name = self.name;
        let id = self.next;
        self.next += 1;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))?;
        loop {
            let line = self.lines.recv_timeout(ANSWER).map_err(|e| match e {
                RecvTimeoutError::Timeout => {
                    format!("{name} did not answer `{method}` in {} s", ANSWER.as_secs())
                }
                RecvTimeoutError::Disconnected => {
                    format!("{name} ended before it answered `{method}`")
                }
            })?;
            let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
                return Err(format!("{name} wrote what is not JSON: {line}"));
            };
            // Anything else on the pipe is a notification, which no step
            // asks about.
            if message["id"] != json!(id) || message.get("method").is_some() {
                continue;
            }
            return Ok(match message.get_mut("error") {
                Some(error) => Err(error.take()),
                None => Ok(message["result"].take()),
            });
        }
    }

    /// Every page of a list.
    fn list(&mut self, method: &str, key: &str) -> Result<Vec<Value>, String> {
        let mut all = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let params = cursor.map_or_else(|| json!({}), |c| json!({ "cursor": c }));
            let mut page = self
                .request(method, params)?
                .map_err(|e| format!("`{method}` failed: {e}"))?;
            if let Value::Array(items) = page[key].take() {
                all.extend(items);
            }
            match page["nextCursor"].as_str() {
                Some(next) => cursor = Some(next.to_owned()),
                None => return Ok(all),
            }
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Closing the pipe lets the server end as it does for an agent that
        // goes away, which is when it stops a run it started. Killing it
        // would leave that run behind.
        self.stdin = None;
        loop {
            match self.lines.recv_timeout(LEAVE) {
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let _ = self.child.kill();
                    break;
                }
            }
        }
        let _ = self.child.wait();
    }
}

/// A refusal as the protocol carries one outside a tool's answer.
fn protocol_refusal(error: &Value) -> Refusal {
    let data = &error["data"];
    // The number is all there is when the protocol itself refused.
    let by_number = match error["code"].as_i64() {
        Some(-32002) => "not_found",
        Some(-32602) => "invalid_argument",
        _ => "internal",
    };
    Refusal {
        code: data["code"].as_str().unwrap_or(by_number).to_owned(),
        message: data["message"]
            .as_str()
            .or_else(|| error["message"].as_str())
            .unwrap_or_default()
            .to_owned(),
        details: data["details"].clone(),
    }
}

fn refused(refusal: Refusal) -> Answer {
    Answer {
        refusal: Some(refusal),
        ..Answer::default()
    }
}

/// The texts of a list of content blocks, one after the other.
fn texts<'a>(blocks: impl Iterator<Item = &'a Value>) -> String {
    blocks
        .filter_map(|block| block["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn tool_answer(mut result: Value) -> Answer {
    let text = texts(result["content"].as_array().into_iter().flatten());
    let structured = result["structuredContent"].take();
    if result["isError"] != json!(true) {
        let picture = result["content"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|block| block["type"] == "image")
            .and_then(|block| ljos_mcp_core::base64_decode(block["data"].as_str()?));
        return Answer {
            structured,
            text,
            picture,
            ..Answer::default()
        };
    }
    let error = &structured["error"];
    Answer {
        refusal: Some(Refusal {
            code: error["code"].as_str().unwrap_or_default().to_owned(),
            message: error["message"].as_str().unwrap_or(&text).to_owned(),
            details: error["details"].clone(),
        }),
        text,
        ..Answer::default()
    }
}

/// `name` under `dir`, if it names something below it.
pub(crate) fn below(dir: &Path, name: &str) -> Option<PathBuf> {
    let inside = Path::new(name)
        .components()
        .all(|part| matches!(part, Component::Normal(_)));
    (inside && !name.is_empty()).then(|| dir.join(name))
}

/// The project of one scenario and what was done in it.
struct Rig {
    dir: tempfile::TempDir,
    /// Beside the project, for a link of the project to lead out to.
    outside: tempfile::TempDir,
    /// The staged text each file was last written from. A file is written
    /// again only when the scenario gives it anew, so that what a tool
    /// wrote stays.
    written: BTreeMap<String, String>,
    server: Option<Server>,
    seen: Seen,
    ran: Option<Ran>,
    /// What the author's desktop says to the commands they run.
    settings: desktop::Settings,
    /// Variables set (or, with `None`, taken away) for the commands the
    /// author runs, as the scenario gave them.
    env: BTreeMap<String, Option<String>>,
    /// What the scenario says the suite's environment has besides this
    /// process's own: the variables of the mise task it says runs the
    /// suite, which the author's commands are not given.
    runner: BTreeMap<String, String>,
    /// The application the author started and left running.
    app: Option<App>,
    /// A program of the scenario's and the application it started.
    family: Option<Family>,
    /// The packed application that ran last.
    packed: Option<packed::Packed>,
    /// The file that is saved while the next program reads it.
    saved_once_read: Option<midway::SavedOnceRead>,
    /// The bytes each file of [`Slot::give`] was last written with.
    written_bytes: BTreeMap<String, Vec<u8>>,
    /// The pack the project was last packed into, as a program reads it.
    pack: Option<ljos_engine::MapSource>,
    /// What the files of that pack reach from `Main`, as the reach
    /// beside it says (`ljos::build::reach_path`).
    reach: Option<ljos::build::Reach>,
    /// How the project was last packed: a packed application that runs
    /// after `When the project is packed shaken` runs that pack.
    packing: Option<packed::Packing>,
    /// The tier of the last build for a device or a panel, and what it
    /// made, or why it made nothing.
    device: Option<(Tier, Result<ljos::build::DeviceProgram, String>)>,
    /// What a shaken program built for a style logged of the style it was
    /// started with, a line each.
    shaken_errors: Option<String>,
    /// How a shaken program takes its updates (§7 S9).
    updates: packed::Updates,
}

/// A real parent, a shell, with `ljos` as its child: killing the shell
/// leaves the child to find out by itself.
struct Family {
    program: Reaped,
    child: String,
    /// The child's errors. The pipe closes when the last holder is gone, and
    /// the shell's copy goes with the shell, so its end is the child's end.
    errors: Receiver<String>,
}

impl Drop for Family {
    // It is not this process's child, so nothing else would end it.
    fn drop(&mut self) {
        let _ = Command::new("sh")
            .args(["-c", r#"kill -9 "$0""#])
            .arg(&self.child)
            .stderr(Stdio::null())
            .status();
    }
}

/// An application started in the background (`When the author starts`),
/// which the scenario's agent reaches through its inspector.
struct App {
    /// Killed with the scenario.
    child: Reaped,
    /// What it wrote to its errors so far, line by line.
    errors: Arc<Mutex<Vec<String>>>,
    /// The scenario's desktop, which lives as long as the application.
    desktop: Option<desktop::Desktop>,
    /// Each thread's wakes when they began to be counted, and when: the
    /// threads are read one by one, so the counting is the time between
    /// the first read and the last, not an instant.
    wakes_from: Option<BTreeMap<u32, (String, u64)>>,
    wakes_counted_at: Option<Counting>,
    /// Where the desktop's bus watch was when the wakes were counted.
    bus_from: Option<wake_cause::Mark>,
    /// How many lines of its errors had been received when the wakes were
    /// counted: one it wrote just before may come only after.
    errors_from: usize,
    /// The token file its inspector wrote.
    token_file: PathBuf,
    /// What the last burst of calls to its inspector came to.
    burst: Option<rate::Burst>,
    /// The client that keeps its connection to its inspector.
    kept: Option<rate::Kept>,
}

impl App {
    fn errors(&self) -> String {
        lock(&self.errors).join("\n")
    }

    /// [`wake_cause::thread_wakes`] of the application.
    fn wakes(&self) -> Result<BTreeMap<u32, (String, u64)>, String> {
        wake_cause::thread_wakes(self.child.id())
            .map_err(|e| format!("cannot count the wakes of the application's threads: {e}"))
    }
}

impl Rig {
    fn new() -> Result<Self, String> {
        let dir = tempfile::Builder::new()
            .prefix("ljos-bdd-author-")
            .tempdir()
            .map_err(|e| format!("cannot make a directory for the project: {e}"))?;
        let outside = tempfile::Builder::new()
            .prefix("ljos-bdd-outside-")
            .tempdir()
            .map_err(|e| format!("cannot make a directory outside the project: {e}"))?;
        Ok(Rig {
            dir,
            outside,
            written: BTreeMap::new(),
            server: None,
            seen: Seen::default(),
            ran: None,
            settings: desktop::Settings::new(),
            env: BTreeMap::new(),
            runner: BTreeMap::new(),
            app: None,
            family: None,
            packed: None,
            saved_once_read: None,
            written_bytes: BTreeMap::new(),
            pack: None,
            reach: None,
            packing: None,
            device: None,
            shaken_errors: None,
            updates: packed::Updates::default(),
        })
    }

    /// The place of a file of the project, which must be inside it.
    fn path(&self, name: &str) -> Result<PathBuf, String> {
        below(self.dir.path(), name)
            .ok_or_else(|| format!("{name:?} is not a file of the scenario's project"))
    }

    /// The place of a file beside the project, which must be inside that.
    fn outside_path(&self, name: &str) -> Result<PathBuf, String> {
        below(self.outside.path(), name)
            .ok_or_else(|| format!("{name:?} is not a file beside the scenario's project"))
    }

    /// Writes the files the scenario gave since the last time.
    fn sync(&mut self, files: &BTreeMap<String, String>) -> Result<(), String> {
        for (name, source) in files {
            if self.written.get(name) == Some(source) {
                continue;
            }
            let path = self.path(name)?;
            let failed = |e: std::io::Error| format!("cannot write {name:?}: {e}");
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(failed)?;
            }
            let mut text = text_of(source);
            text.push('\n');
            if cfg!(unix) && (name.ends_with(".sh") || text.starts_with("#!")) {
                // A program the scenario runs is not written in place:
                // see `copy_runnable`.
                let written = tempfile::NamedTempFile::new().map_err(failed)?;
                fs::write(written.path(), &text).map_err(failed)?;
                set::copy_runnable(written.path(), &path)?;
            } else {
                fs::write(&path, &text).map_err(failed)?;
            }
            self.written.insert(name.clone(), source.clone());
        }
        Ok(())
    }

    /// Writes the files of bytes the scenario gave since the last time.
    fn sync_bytes(&mut self, given: &BTreeMap<String, Vec<u8>>) -> Result<(), String> {
        for (name, bytes) in given {
            if self.written_bytes.get(name) == Some(bytes) {
                continue;
            }
            let path = self.path(name)?;
            let failed = |e: std::io::Error| format!("cannot write {name:?}: {e}");
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(failed)?;
            }
            fs::write(&path, bytes).map_err(failed)?;
            self.written_bytes.insert(name.clone(), bytes.clone());
        }
        Ok(())
    }

    fn connect(&mut self, caps: &str, runner: Option<&str>) -> Result<(), String> {
        let runner = runner.map(|name| self.path(name)).transpose()?;
        // One agent at a time: the one before goes first.
        self.server = None;
        let (server, hello) = Server::start(self.dir.path(), caps, runner.as_deref())?;
        self.greeted(server, &hello)
    }

    /// `server` answered the greeting with `hello`: what it offers is what
    /// the agent has seen.
    fn greeted(&mut self, mut server: Server, hello: &Value) -> Result<(), String> {
        let tools = server.list("tools/list", "tools")?;
        self.seen = Seen {
            tools: tools
                .iter()
                .map(|tool| {
                    (
                        tool["name"].as_str().unwrap_or_default().to_owned(),
                        tool["annotations"]["readOnlyHint"].as_bool(),
                    )
                })
                .collect(),
            instructions: hello["instructions"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            ..Seen::default()
        };
        self.server = Some(server);
        Ok(())
    }

    fn server(&mut self) -> Result<&mut Server, String> {
        self.server.as_mut().ok_or_else(|| {
            "the authoring tools are not connected; use `Given the authoring tools are connected`"
                .to_owned()
        })
    }

    /// Whether the program that is over now read the file that was to be
    /// saved as it did, where there was one.
    fn saved_once_read(&mut self) -> Result<(), String> {
        self.saved_once_read
            .take()
            .map_or(Ok(()), midway::SavedOnceRead::finish)
    }

    fn ask(&mut self, ask: &Ask) -> Result<(), String> {
        let answered = self.answered(ask);
        // Asked for first, or the thread that saves would be left waiting.
        let saved = self.saved_once_read();
        self.seen.answer = Some(answered?);
        saved
    }

    fn answered(&mut self, ask: &Ask) -> Result<Answer, String> {
        Ok(match ask {
            Ask::Call { tool, args } => {
                let params = json!({ "name": tool, "arguments": args });
                match self.server()?.request("tools/call", params)? {
                    Ok(result) => tool_answer(result),
                    Err(error) => refused(protocol_refusal(&error)),
                }
            }
            Ask::Resource(uri) => {
                match self
                    .server()?
                    .request("resources/read", json!({ "uri": uri }))?
                {
                    Ok(result) => Answer {
                        text: texts(result["contents"].as_array().into_iter().flatten()),
                        ..Answer::default()
                    },
                    Err(error) => refused(protocol_refusal(&error)),
                }
            }
            other => {
                return Err(format!(
                    "the authoring tools have no application to ask: {other:?}"
                ));
            }
        })
    }

    fn prompt(&mut self, name: &str, args: &Value) -> Result<(), String> {
        let params = json!({ "name": name, "arguments": args });
        let answer = match self.server()?.request("prompts/get", params)? {
            Ok(result) => Answer {
                text: texts(
                    result["messages"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|message| &message["content"]),
                ),
                ..Answer::default()
            },
            Err(error) => refused(protocol_refusal(&error)),
        };
        self.seen.answer = Some(answer);
        Ok(())
    }

    fn resources(&mut self) -> Result<(), String> {
        let listed = self.server()?.list("resources/list", "resources")?;
        let uris: Vec<&str> = listed.iter().filter_map(|r| r["uri"].as_str()).collect();
        self.seen.answer = Some(Answer {
            text: uris.join("\n"),
            ..Answer::default()
        });
        Ok(())
    }

    fn prompts(&mut self) -> Result<Vec<String>, String> {
        let prompts = self.server()?.list("prompts/list", "prompts")?;
        Ok(prompts
            .iter()
            .filter_map(|prompt| prompt["name"].as_str().map(str::to_owned))
            .collect())
    }

    /// `line` as a command run in the project, with the scenario's
    /// desktop when it set something, which the command must keep.
    fn command(
        &self,
        line: &str,
        within: Option<&str>,
    ) -> Result<(Command, Option<desktop::Desktop>), String> {
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default();
        let task = first.starts_with("mise-tasks/");
        let bin = match first {
            "ljos" => testrun::ljos_bin(),
            "ljos-fuzz" => testrun::fuzz_bin(),
            _ if task => Ok(repository_task(first)?),
            _ => {
                return Err(format!(
                    "the author runs `ljos`, `ljos-fuzz` or a task of mise-tasks/ and nothing else, not {line:?}"
                ));
            }
        }
        .map_err(|e| e.to_string())?;
        let cwd = match within {
            Some(dir) => self.path(dir)?,
            None => self.dir.path().to_path_buf(),
        };
        // The command meets the scenario's desktop and not the developer's:
        // a bus with a portal when the scenario set something, else a bus
        // that is not there, as on a machine without a desktop. Nor is
        // there a display, so that nothing a scenario runs can open a
        // window on the developer's screen.
        let desktop = if self.settings.is_empty() {
            None
        } else {
            Some(desktop::Desktop::start(
                self.outside.path(),
                &self.settings,
            )?)
        };
        let bus = desktop.as_ref().map_or_else(
            || {
                format!(
                    "unix:path={}",
                    self.outside.path().join("no-session-bus").display()
                )
            },
            |d| d.address.clone(),
        );
        let mut command = Command::new(bin);
        command
            .args(words)
            .current_dir(cwd)
            .env("DBUS_SESSION_BUS_ADDRESS", bus)
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .stdin(Stdio::null());
        if task {
            // A task asks git about the checkout it runs in.
            self.git_alone(&mut command)?;
            // A task that runs `ljos` (the bundle asks it what the files
            // reach) runs the one under test, and does not build its own.
            command.env("LJOS_BIN", testrun::ljos_bin().map_err(|e| e.to_string())?);
        }
        // The author runs it, not the suite's task (`mise run features:…`).
        suite_task::as_the_author(&mut command, &self.runner);
        let project = self.physical_dir()?;
        for (key, value) in &self.env {
            match value {
                Some(value) => {
                    let value = value
                        .replace("{project}", &project)
                        .replace("{PATH}", &std::env::var("PATH").unwrap_or_default());
                    command.env(key, value)
                }
                None => command.env_remove(key),
            };
        }
        Ok((command, desktop))
    }

    /// git, run by `command`, finds no repository but the project's: none
    /// above it, which the temporary directory may be in, and not the one
    /// the runner was started from, whose object store too may be named in
    /// the environment.
    fn git_alone(&self, command: &mut Command) -> Result<(), String> {
        let dir = fs::canonicalize(self.dir.path())
            .map_err(|e| format!("cannot find the project's directory: {e}"))?;
        command
            .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap_or(&dir))
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES");
        Ok(())
    }

    /// The project's directory with no link in it, as `pwd -P` says it.
    fn physical_dir(&self) -> Result<String, String> {
        let dir = fs::canonicalize(self.dir.path())
            .map_err(|e| format!("cannot find the project's directory: {e}"))?;
        dir.into_os_string()
            .into_string()
            .map_err(|dir| format!("the project's directory {dir:?} is not UTF-8"))
    }

    fn run_in(&mut self, line: &str, within: Option<&str>) -> Result<(), String> {
        if !line.starts_with("mise-tasks/") {
            if within.is_some() {
                return Err("only a task of mise-tasks/ runs in a directory of the project".into());
            }
            return self.run(line);
        }
        // A program the bundle builds from the scenario's files is what a
        // runner with no Rust cannot make: copied from a run that built it,
        // and kept by one that does.
        let build = if bundled::builds_a_program(line) {
            let name = bundled::name(line, within, &self.env, self.dir.path())?;
            if let Some(programs) = bundled::programs() {
                let said = bundled::copied(&programs, line, &name, self.dir.path())?;
                self.ran = Some(Ran {
                    status: said.status,
                    output: said.output,
                    stdout: Some(said.stdout),
                });
                return Ok(());
            }
            testrun::may_build(
                &format!(
                    "the program `{line}` makes would be built here (which LJOS_DYLIB_PROGRAMS_OUT keeps)"
                ),
                "LJOS_DYLIB_PROGRAMS",
            )?;
            Some((name, bundled::files(self.dir.path())?))
        } else {
            None
        };
        let (mut command, _desktop) = self.command(line, within)?;
        let out = {
            // The bundle's link (fat LTO) takes minutes, which is not a
            // run that hangs: its time does not count against the deadline.
            let _building = build.as_ref().map(|_| {
                crate::watchdog::building(&format!("building a program (`{line}`)"), None)
            });
            command
                .output()
                .map_err(|e| format!("cannot start `{line}`: {e}"))?
        };
        let status = out
            .status
            .code()
            .ok_or_else(|| format!("`{line}` was killed"))?;
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let said = bundled::Said {
            status,
            output: format!("{}{stdout}", String::from_utf8_lossy(&out.stderr)),
            stdout,
        };
        // One that failed too, for a scenario that says it does. Where it
        // should have worked, the scenario fails in this run already.
        if let (Some((name, before)), Some(out)) = (&build, bundled::programs_out()) {
            bundled::keep(&out, name, self.dir.path(), before, &said)?;
        }
        self.ran = Some(Ran {
            status,
            output: said.output,
            stdout: Some(said.stdout),
        });
        Ok(())
    }

    /// Makes the project a git repository with everything in it committed,
    /// and `worktree` a worktree of it linked to it, on a branch of its own.
    fn git_checkout(&mut self, worktree: &str) -> Result<(), String> {
        let path = self.path(worktree)?;
        let git = |args: &[&str]| -> Result<(), String> {
            let mut git = Command::new("git");
            self.git_alone(&mut git)?;
            let out = git
                .args([
                    "-c",
                    "user.name=Ljos",
                    "-c",
                    "user.email=ljos@localhost",
                    "-c",
                    "init.defaultBranch=main",
                    "-c",
                    "commit.gpgsign=false",
                    // The developer's own hooks are not the scenario's.
                    "-c",
                    "core.hooksPath=/dev/null",
                ])
                .args(args)
                .current_dir(self.dir.path())
                .stdin(Stdio::null())
                .output()
                .map_err(|e| format!("cannot run git: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(format!(
                    "git {} failed: {}",
                    args.join(" "),
                    String::from_utf8_lossy(&out.stderr)
                ))
            }
        };
        git(&["init", "-q"])?;
        // The worktree is inside the project, and is not a file of it.
        fs::write(
            self.dir.path().join(".git/info/exclude"),
            format!("/{worktree}/\n"),
        )
        .map_err(|e| format!("cannot exclude the worktree: {e}"))?;
        git(&["add", "-A"])?;
        git(&["commit", "-q", "-m", "The scenario's project"])?;
        let path = path.to_string_lossy().into_owned();
        git(&["worktree", "add", "-q", "-b", worktree, &path])
    }

    fn run(&mut self, line: &str) -> Result<(), String> {
        // The Lottie conformance gate runs in this process: the ledger's
        // shards get prebuilt programs and no compiler, so a separate binary
        // would have to be built and shipped to them for this one file.
        if line.split_whitespace().next() == Some("ljos-lottie-conformance") {
            let (status, output) =
                ljos_lottie_conformance::cli::run(line.split_whitespace(), self.dir.path());
            self.ran = Some(Ran {
                status,
                output,
                stdout: None,
            });
            return Ok(());
        }
        let (command, _desktop) = self.command(line, None)?;
        let out = self.in_a_shell(&command).output();
        self.saved_once_read()?;
        let out = out.map_err(|e| format!("cannot start `{line}`: {e}"))?;
        let status = out
            .status
            .code()
            .ok_or_else(|| format!("`{line}` was killed"))?;
        self.ran = Some(Ran {
            status,
            output: String::from_utf8_lossy(&out.stdout).into_owned(),
            stdout: None,
        });
        Ok(())
    }

    /// `command`, run in the project with its errors on its output: one pipe
    /// for both keeps them in the order they were written, which is what a
    /// terminal shows.
    fn in_a_shell(&self, command: &Command) -> Command {
        let mut sh = Command::new("sh");
        sh.args(["-c", r#"exec "$0" "$@" 2>&1"#])
            .arg(command.get_program())
            .args(command.get_args())
            .current_dir(self.dir.path())
            .stdin(Stdio::null());
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => sh.env(key, value),
                None => sh.env_remove(key),
            };
        }
        sh
    }

    /// Starts `line` and leaves it running, and connects the agent to the
    /// inspector it names on its errors, as a parent process finds it.
    fn start(&mut self, line: &str) -> Result<(), String> {
        // One application at a time, and one agent: those before go first.
        self.server = None;
        self.app = None;
        let (mut command, desktop) = self.command(line, None)?;
        let mut child = Reaped::spawn(command.stdout(Stdio::null()).stderr(Stdio::piped()))
            .map_err(|e| format!("cannot start `{line}`: {e}"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| format!("`{line}` has no errors to read"))?;
        let errors = Arc::new(Mutex::new(Vec::new()));
        let (send, lines) = channel();
        {
            let errors = Arc::clone(&errors);
            // The pipe is read to its end, so that the application never
            // waits on a full one; the lines it wrote are kept for the steps.
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines() {
                    let Ok(line) = line else { break };
                    lock(&errors).push(line.clone());
                    // Nobody listens once the inspector was found.
                    let _ = send.send(line);
                }
            });
        }
        let mut app = App {
            child,
            errors,
            desktop,
            wakes_from: None,
            wakes_counted_at: None,
            bus_from: None,
            errors_from: 0,
            token_file: PathBuf::new(),
            burst: None,
            kept: None,
        };
        let token_file = loop {
            match lines.recv_timeout(ANSWER) {
                Ok(said) => {
                    if let Some(file) = inspector_token_file(&said) {
                        break file;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "`{line}` named no inspector in {} s; it wrote:\n{}",
                        ANSWER.as_secs(),
                        app.errors()
                    ));
                }
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!(
                        "`{line}` ended before it named its inspector; it wrote:\n{}",
                        app.errors()
                    ));
                }
            }
        };
        app.token_file = self.dir.path().join(token_file);
        let (server, hello) = Server::attach(self.dir.path(), &app.token_file)?;
        self.app = Some(app);
        self.greeted(server, &hello)
    }

    fn start_under_program(&mut self, line: &str) -> Result<(), String> {
        let (command, _desktop) = self.command(line, None)?;
        // In the background a shell gives its child `/dev/null` for input,
        // so there is no pipe here to close when the shell dies.
        let mut sh = Command::new("sh");
        sh.args(["-c", r#""$0" "$@" >/dev/null & echo "child $!" >&2; wait"#])
            .arg(command.get_program())
            .args(command.get_args())
            .current_dir(self.dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        for (key, value) in command.get_envs() {
            match value {
                Some(value) => sh.env(key, value),
                None => sh.env_remove(key),
            };
        }
        let mut program =
            Reaped::spawn(&mut sh).map_err(|e| format!("cannot start `{line}`: {e}"))?;
        let stderr = program
            .stderr
            .take()
            .ok_or_else(|| format!("`{line}` has no errors to read"))?;
        let (send, errors) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        let mut child = None;
        // The inspector's line comes after the run has started to follow
        // its parent, so that the kill cannot come before that.
        loop {
            let said = errors
                .recv_timeout(ANSWER)
                .map_err(|e| format!("`{line}` named no inspector under its program: {e}"))?;
            if let Some(pid) = said.strip_prefix("child ") {
                child = Some(pid.to_owned());
            } else if inspector_token_file(&said).is_some() {
                break;
            }
        }
        let child = child.ok_or_else(|| format!("the program of `{line}` named no child"))?;
        self.family = Some(Family {
            program,
            child,
            errors,
        });
        Ok(())
    }

    fn family(&mut self) -> Result<&mut Family, String> {
        self.family
            .as_mut()
            .ok_or_else(|| "no program has started a child".to_owned())
    }

    fn app(&mut self) -> Result<&mut App, String> {
        self.app.as_mut().ok_or_else(|| {
            "the author has started no application; use `When the author starts`".to_owned()
        })
    }
}

/// A task of this repository's `mise-tasks/`, run as the checkout has it.
fn repository_task(word: &str) -> Result<PathBuf, String> {
    let path = crate::checkout::root().join(word);
    if word.contains("..") || !path.is_file() {
        return Err(format!("the repository has no task {word:?}"));
    }
    Ok(path)
}

#[cfg(unix)]
fn link_dir(to: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, link)
}

#[cfg(not(unix))]
fn link_dir(_to: &Path, _link: &Path) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

// Each file takes a line of its own. The lines are tried in order, so a
// line that could take either of two files (`run-*/a`) may take the one a
// later line needed only when that later line is as wide; lines a feature
// writes are either the same or name different files, where in-order is
// enough.
fn files_match(held: &[String], listed: &[&str]) -> bool {
    if held.len() != listed.len() {
        return false;
    }
    let mut taken = vec![false; listed.len()];
    held.iter().all(|file| {
        let line = (0..listed.len()).find(|&i| !taken[i] && path_matches(listed[i], file));
        line.inspect(|&i| taken[i] = true).is_some()
    })
}

// `*` matches any part of a single name, never a `/`.
fn path_matches(pattern: &str, path: &str) -> bool {
    let (pattern, path): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), path.split('/').collect());
    pattern.len() == path.len()
        && pattern
            .iter()
            .zip(&path)
            .all(|(p, n)| name_matches(p.as_bytes(), n.as_bytes()))
}

fn name_matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some((b'*', rest)) => (0..=name.len()).any(|at| name_matches(rest, &name[at..])),
        Some((c, rest)) => name.first() == Some(c) && name_matches(rest, &name[1..]),
    }
}

fn octal(mode: &str) -> Result<u32, String> {
    u32::from_str_radix(mode, 8).map_err(|e| format!("the mode {mode} is not octal: {e}"))
}

#[cfg(unix)]
fn set_mode(path: &Path, bits: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits))
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _bits: u32) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(not(unix))]
fn has_mode(_: &Path, _: &str) -> Result<(), String> {
    Err("files have no mode here".to_owned())
}

#[cfg(unix)]
fn has_mode(path: &Path, mode: &str) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt as _;
    let want = octal(mode)?;
    let got = std::fs::metadata(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .permissions()
        .mode()
        & 0o777;
    if got == want {
        Ok(())
    } else {
        Err(format!(
            "{} has the mode {got:o}, not {mode}",
            path.display()
        ))
    }
}

/// Locks `m` whether or not the thread that reads into it went down.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The token file the line `ljos run` writes to its errors when it serves
/// its inspector names: `ljos: inspector (--mcp=…) at URL, token in FILE`.
fn inspector_token_file(line: &str) -> Option<PathBuf> {
    let rest = line.strip_prefix("ljos: inspector (")?;
    let (_, file) = rest.split_once(", token in ")?;
    Some(PathBuf::from(file.trim()))
}

/// The authoring side of a scenario: nothing until a step asks for it.
#[derive(Default)]
pub struct Slot {
    rig: Option<Rig>,
    /// The files of bytes the scenario gave (fonts, pictures), written
    /// into the project once there is one.
    given: BTreeMap<String, Vec<u8>>,
    /// The set laid out by `mise run bundle --dylib` that the scenario's
    /// programs come from.
    set: Option<Set>,
    /// How much of the set's runtime each copy of its program mapped and
    /// was counted, once two of them ran.
    mapped: Vec<Mapped>,
    /// A program of a set laid out from the scenario's own files, and the
    /// modules it loads.
    program: Option<Program>,
}

impl std::fmt::Debug for Slot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Slot")
            .field("project", &self.rig.as_ref().map(|rig| rig.dir.path()))
            .finish_non_exhaustive()
    }
}

/// The files a scenario has given, by name, as the world keeps them.
pub type Files = BTreeMap<String, String>;

impl Slot {
    /// The project, with every file the scenario has given so far.
    fn rig(&mut self, files: &Files) -> Result<&mut Rig, String> {
        let rig = match &mut self.rig {
            Some(rig) => rig,
            empty => empty.insert(Rig::new()?),
        };
        rig.sync(files)?;
        rig.sync_bytes(&self.given)?;
        Ok(rig)
    }

    /// The files of [`Self::give`], for a run on a project of its own.
    pub fn given(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.given
    }

    /// A file of bytes beside the QML, for the project the author's steps
    /// act on. Nothing is made until a step of theirs asks for it.
    pub fn give(&mut self, name: &str, bytes: &[u8]) {
        self.given.insert(name.to_owned(), bytes.to_vec());
    }

    /// Whether an agent of the authoring tools is the one the scenario's
    /// agent steps speak for.
    #[must_use]
    pub fn connected(&self) -> bool {
        self.rig.as_ref().is_some_and(|rig| rig.server.is_some())
    }

    /// Starts `ljos mcp` on the project with `caps` (comma separated) and,
    /// when given, the file of the project that runs features.
    ///
    /// # Errors
    /// The program cannot be built or started, or does not speak MCP.
    pub fn connect(
        &mut self,
        files: &Files,
        caps: &str,
        runner: Option<&str>,
    ) -> Result<(), String> {
        self.rig(files)?.connect(caps, runner)
    }

    /// Calls a tool or reads a resource. A refusal is an answer.
    ///
    /// # Errors
    /// No agent is connected, the server does not answer, or `ask` is a
    /// question for a running application.
    pub fn ask(&mut self, files: &Files, ask: &Ask) -> Result<(), String> {
        self.rig(files)?.ask(ask)
    }

    /// Asks for a prompt. Its text, or its refusal, is the answer.
    ///
    /// # Errors
    /// No agent is connected or the server does not answer.
    pub fn prompt(&mut self, files: &Files, name: &str, args: &Value) -> Result<(), String> {
        self.rig(files)?.prompt(name, args)
    }

    /// Lists the resources. Their URIs, one a line, are the answer.
    ///
    /// # Errors
    /// No agent is connected or the server does not answer.
    pub fn resources(&mut self, files: &Files) -> Result<(), String> {
        self.rig(files)?.resources()
    }

    /// The names of the prompts the agent is offered, in order.
    ///
    /// # Errors
    /// No agent is connected or the server does not answer.
    pub fn prompts(&mut self, files: &Files) -> Result<Vec<String>, String> {
        self.rig(files)?.prompts()
    }

    /// What the agent has seen.
    ///
    /// # Errors
    /// No agent is connected.
    pub fn seen(&self) -> Result<&Seen, String> {
        self.rig
            .as_ref()
            .filter(|rig| rig.server.is_some())
            .map(|rig| &rig.seen)
            .ok_or_else(|| "the authoring tools are not connected".to_owned())
    }

    /// Runs `ljos …` in the project, as the author would in a terminal.
    ///
    /// # Errors
    /// The line is not an `ljos` command, or the program cannot be run.
    pub fn run(&mut self, files: &Files, line: &str) -> Result<(), String> {
        self.rig(files)?.run_in(line, None)
    }

    /// Runs a task of the repository's `mise-tasks/` in a directory of the
    /// project, with its output kept apart from its errors.
    ///
    /// # Errors
    /// The line is not such a task, the directory is not the project's, or
    /// the task cannot be run.
    pub fn run_within(&mut self, files: &Files, line: &str, dir: &str) -> Result<(), String> {
        self.rig(files)?.run_in(line, Some(dir))
    }

    /// Makes the project a git checkout with a worktree linked to it.
    ///
    /// # Errors
    /// git cannot be run, or fails.
    pub fn git_checkout(&mut self, files: &Files, worktree: &str) -> Result<(), String> {
        self.rig(files)?.git_checkout(worktree)
    }

    /// Sets a variable for the commands the author runs from now on, or
    /// with `None` takes it away. `{project}` in a value is the project's
    /// directory and `{PATH}` the runner's own `PATH`.
    ///
    /// # Errors
    /// The project cannot be made.
    pub fn set_env(
        &mut self,
        files: &Files,
        name: &str,
        value: Option<&str>,
    ) -> Result<(), String> {
        self.rig(files)?
            .env
            .insert(name.to_owned(), value.map(str::to_owned));
        Ok(())
    }

    /// Says the suite is run by the mise task `task` of this repository
    /// (`features:changed`), started in the project's directory `dir`: the
    /// suite's environment has what mise sets for it.
    ///
    /// # Errors
    /// The repository has no such task, or the project cannot be made.
    pub fn run_by_mise_task(&mut self, files: &Files, task: &str, dir: &str) -> Result<(), String> {
        let rig = self.rig(files)?;
        let started_in = rig.path(dir)?;
        let root = crate::checkout::root();
        rig.runner
            .extend(suite_task::variables(&root, task, &started_in)?);
        Ok(())
    }

    /// Says the suite's mise task was given `value` for its argument or
    /// flag `name`.
    ///
    /// # Errors
    /// The project cannot be made.
    pub fn suite_task_given(
        &mut self,
        files: &Files,
        name: &str,
        value: &str,
    ) -> Result<(), String> {
        self.rig(files)?
            .runner
            .insert(suite_task::argument(name), value.to_owned());
        Ok(())
    }

    /// Whether nothing, no file, directory or link, is at `name` in the
    /// project.
    ///
    /// # Errors
    /// Something is there.
    pub fn has_none(&mut self, files: &Files, name: &str) -> Result<(), String> {
        let path = self.rig(files)?.path(name)?;
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("cannot look for {name:?}: {e}")),
            Ok(_) => Err(format!("the project has {name:?}")),
        }
    }

    /// Starts `ljos …` in the project and leaves it running, and connects
    /// the scenario's agent to the inspector it serves.
    ///
    /// # Errors
    /// The line is not an `ljos` command, or the program cannot be run,
    /// names no inspector, or its inspector does not speak MCP.
    pub fn start(&mut self, files: &Files, line: &str) -> Result<(), String> {
        self.rig(files)?.start(line)
    }

    /// Starts `line` as the child of a program of the scenario's, and comes
    /// back once the child runs.
    ///
    /// # Errors
    /// The line is not an `ljos` command, or it names no inspector.
    pub fn start_under_program(&mut self, files: &Files, line: &str) -> Result<(), String> {
        self.rig(files)?.start_under_program(line)
    }

    /// Kills the program without warning, as the system does.
    ///
    /// # Errors
    /// No program runs.
    pub fn kill_program(&mut self) -> Result<(), String> {
        let family = self.rig_started()?.family()?;
        family
            .program
            .kill()
            .and_then(|()| family.program.wait().map(drop))
            .map_err(|e| format!("cannot kill the program: {e}"))
    }

    /// Waits for the program's child to end.
    ///
    /// # Errors
    /// It is still running after [`ANSWER`].
    pub fn child_ends(&mut self) -> Result<(), String> {
        let family = self.rig_started()?.family()?;
        loop {
            match family.errors.recv_timeout(ANSWER) {
                Ok(_) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => {
                    return Err(format!(
                        "process {} still runs {} s on",
                        family.child,
                        ANSWER.as_secs()
                    ));
                }
            }
        }
    }

    /// Watches the program's child for long enough to have seen it go.
    ///
    /// # Errors
    /// It ended.
    pub fn child_goes_on(&mut self) -> Result<(), String> {
        let family = self.rig_started()?.family()?;
        let until = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let left = until.saturating_duration_since(std::time::Instant::now());
            match family.errors.recv_timeout(left) {
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => return Ok(()),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("process {} ended", family.child));
                }
            }
        }
    }

    fn rig_started(&mut self) -> Result<&mut Rig, String> {
        self.rig
            .as_mut()
            .ok_or_else(|| "no program has started a child".to_owned())
    }

    /// Whether an application the author started runs, so that what the
    /// scenario changes or waits for is that application's.
    #[must_use]
    pub fn started(&self) -> bool {
        self.rig.as_ref().is_some_and(|rig| rig.app.is_some())
    }

    /// Writes the files the scenario changed into the project, as an
    /// editor saves them.
    ///
    /// # Errors
    /// A file cannot be written.
    pub fn save(&mut self, files: &Files) -> Result<(), String> {
        self.rig(files).map(drop)
    }

    /// Whether the application's errors have a line with `text` in it.
    ///
    /// # Errors
    /// No application was started, or none of its lines has the text.
    pub fn errors_mention(&mut self, text: &str) -> Result<(), String> {
        let app = self.app()?;
        let errors = app.errors();
        if errors.contains(text) {
            Ok(())
        } else {
            Err(format!(
                "the errors do not mention {text:?}; they are:\n{errors}"
            ))
        }
    }

    /// Makes `count` calls to the started application's inspector within
    /// one second, as one client makes them.
    ///
    /// # Errors
    /// No application was started, a call was not answered at all, or the
    /// calls took longer than the second.
    pub fn call_inspector(&mut self, count: usize) -> Result<(), String> {
        let app = self.app()?;
        app.burst = Some(rate::burst(&app.token_file, count)?);
        Ok(())
    }

    /// Calls the started application's inspector as a client that keeps its
    /// connection for the next call.
    ///
    /// # Errors
    /// No application was started, or the call was not answered.
    pub fn call_inspector_and_stay(&mut self) -> Result<(), String> {
        let app = self.app()?;
        let mut client = rate::Kept::connect(&app.token_file)?;
        client.ping()?;
        app.kept = Some(client);
        Ok(())
    }

    /// Whether the client that kept its connection is answered on it again.
    ///
    /// # Errors
    /// No client did, or its connection was closed or its call refused.
    pub fn answered_again(&mut self) -> Result<(), String> {
        let client = self.app()?.kept.as_mut().ok_or(
            "no client stayed connected; use `When a client calls the started application's \
             inspector on a connection it keeps open`",
        )?;
        client.ping()
    }

    /// Whether the first `first` calls of the burst were answered.
    ///
    /// # Errors
    /// No burst was made, or one of them was refused.
    pub fn calls_answered(&mut self, first: usize) -> Result<(), String> {
        self.burst()?.answered(first)
    }

    /// Whether call `nth` of the burst was refused with `status` and the
    /// header line `header`.
    ///
    /// # Errors
    /// No burst was made, or the call was answered otherwise.
    pub fn call_refused(&mut self, nth: usize, status: u16, header: &str) -> Result<(), String> {
        self.burst()?.refused(nth, status, header)
    }

    /// Whether call `nth` of the burst was refused as the listener that
    /// stands in for a full inspector refuses.
    ///
    /// # Errors
    /// No burst was made, or the two refusals differ.
    pub fn call_refused_as_by_listener(&mut self, nth: usize) -> Result<(), String> {
        self.burst()?.refused_as_by_listener(nth)
    }

    fn burst(&mut self) -> Result<&rate::Burst, String> {
        self.app()?.burst.as_ref().ok_or_else(|| {
            "no calls were made; use `When a client makes N calls to the started \
             application's inspector within one second`"
                .to_owned()
        })
    }

    /// Whether the started application's token file states `rate` calls a
    /// second.
    ///
    /// # Errors
    /// No application was started, or its file states another rate.
    pub fn token_file_rate(&mut self, rate: u64) -> Result<(), String> {
        let stated = rate::stated(&self.app()?.token_file)?;
        if stated.as_u64() == Some(rate) {
            Ok(())
        } else {
            Err(format!(
                "the token file states {stated} calls a second, not {rate}"
            ))
        }
    }

    /// Makes a directory of the project with `mode` (octal), whatever the
    /// process's umask would have made of it.
    ///
    /// # Errors
    /// The mode is not octal, or the directory cannot be made.
    pub fn make_dir(&mut self, files: &Files, dir: &str, mode: &str) -> Result<(), String> {
        let bits = octal(mode)?;
        let path = self.rig(files)?.dir.path().join(dir);
        std::fs::create_dir_all(&path)
            .and_then(|()| set_mode(&path, bits))
            .map_err(|e| format!("cannot make {}: {e}", path.display()))
    }

    /// Makes `dir` of the project a link to `to`, another of its directories.
    ///
    /// # Errors
    /// The link cannot be made, or this is not a Unix.
    pub fn make_dir_link(&mut self, files: &Files, dir: &str, to: &str) -> Result<(), String> {
        let root = self.rig(files)?.dir.path().to_path_buf();
        let path = root.join(dir);
        let made = path
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| link_dir(&root.join(to), &path));
        made.map_err(|e| format!("cannot link {}: {e}", path.display()))
    }

    /// Whether the files under a directory of the project whose names end
    /// in `ending` are those `doc` lists, one path under the directory a
    /// line, where `*` in a line stands for any part of one name: a
    /// directory a command named for itself (`run-*`) is listed without
    /// knowing its name, and two such lines take two such files.
    ///
    /// # Errors
    /// The directory cannot be read, or holds other such files than listed.
    pub fn files_under_are(
        &mut self,
        files: &Files,
        dir: &str,
        ending: &str,
        doc: &str,
    ) -> Result<(), String> {
        let path = self.rig(files)?.dir.path().join(dir);
        let mut held = Vec::new();
        let mut pending = vec![path.clone()];
        while let Some(at) = pending.pop() {
            for entry in
                std::fs::read_dir(&at).map_err(|e| format!("cannot read {}: {e}", at.display()))?
            {
                let entry = entry.map_err(|e| format!("cannot read {}: {e}", at.display()))?;
                let found = entry.path();
                if found.is_dir() {
                    pending.push(found);
                } else if let Ok(name) = found.strip_prefix(&path) {
                    let name = name.to_string_lossy().replace('\\', "/");
                    if name.ends_with(ending) {
                        held.push(name);
                    }
                }
            }
        }
        held.sort();
        let listed: Vec<&str> = doc
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect();
        if files_match(&held, &listed) {
            Ok(())
        } else {
            Err(format!("{} holds {held:?}, not {listed:?}", path.display()))
        }
    }

    /// Whether a directory of the project has nothing in it.
    ///
    /// # Errors
    /// It cannot be read, or something is in it.
    pub fn dir_holds_no_file(&mut self, files: &Files, dir: &str) -> Result<(), String> {
        let path = self.rig(files)?.dir.path().join(dir);
        let held: Vec<_> = std::fs::read_dir(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        if held.is_empty() {
            Ok(())
        } else {
            Err(format!("{} holds {held:?}", path.display()))
        }
    }

    /// Whether a directory of the project has `mode` (octal).
    ///
    /// # Errors
    /// It is not there, or has another mode.
    pub fn dir_has_mode(&mut self, files: &Files, dir: &str, mode: &str) -> Result<(), String> {
        let path = self.rig(files)?.dir.path().join(dir);
        has_mode(&path, mode)
    }

    /// Whether the started application's token file has `mode` (octal).
    ///
    /// # Errors
    /// No application was started, or the file has another mode.
    pub fn token_file_has_mode(&mut self, mode: &str) -> Result<(), String> {
        has_mode(&self.app()?.token_file, mode)
    }

    /// Runs the project as a packed application (`packed_log`), its log
    /// going where `log` says and its errors becoming what `errors` says.
    ///
    /// # Errors
    /// The project does not compile, the program cannot be built, or it
    /// fails or does not end.
    pub fn run_packed(
        &mut self,
        files: &Files,
        log: Log,
        errors: Errors,
        given: &Given,
    ) -> Result<(), String> {
        self.rig(files)?.run_packed(log, errors, given)
    }

    /// Runs the project packed shaken with an update made of the QML in
    /// its directory `update`, which the program takes or refuses (§7 S9).
    ///
    /// # Errors
    /// The project or the update does not compile, the program cannot be
    /// built, or it fails or does not end.
    pub fn run_updated(
        &mut self,
        files: &Files,
        update: &str,
        signing: Signing,
    ) -> Result<(), String> {
        self.rig(files)?.run_updated(update, signing)
    }

    /// Starts the project packed shaken with its updates in slots, as
    /// `App::update_slots` keeps them: the update in its directory
    /// `update`, signed as `signing` says, staged first when one is
    /// given, and the slots rolled back first when `roll_back` (§7 S9).
    ///
    /// # Errors
    /// The project or the update does not compile, the program cannot be
    /// built, or it fails or does not end.
    pub fn start_slotted(
        &mut self,
        files: &Files,
        update: Option<(&str, Signing)>,
        roll_back: bool,
    ) -> Result<(), String> {
        self.rig(files)?.start_slotted(update, roll_back)
    }

    /// The shaken program is built with an update key, and takes only
    /// updates signed with it.
    ///
    /// # Errors
    /// The project's files cannot be written.
    pub fn updates_signed_only(&mut self, files: &Files) -> Result<(), String> {
        self.rig(files)?.updates.signed_only = true;
        Ok(())
    }

    /// An update on trial is promoted after `ms` milliseconds of quiet
    /// (`LJOS_UPDATE_TRIAL_MS`).
    ///
    /// # Errors
    /// The project's files cannot be written.
    pub fn trial_quiet(&mut self, files: &Files, ms: u64) -> Result<(), String> {
        self.rig(files)?.updates.trial_ms = Some(ms);
        Ok(())
    }

    /// Starts the project as a packed application and leaves it running.
    ///
    /// # Errors
    /// The project does not compile, or the program cannot be built or
    /// started.
    pub fn start_packed(&mut self, files: &Files) -> Result<(), String> {
        self.rig(files)?.start_packed()
    }

    /// Packs the project as a build script would, as `packing` says.
    ///
    /// # Errors
    /// The project does not compile, or the pack cannot be written.
    pub fn pack(&mut self, files: &Files, packing: &Packing) -> Result<(), String> {
        self.rig(files)?.pack(packing).map(drop)
    }

    /// Builds the project for `tier`, `device` or `panel`, as its build
    /// script would: what it makes, or why it makes nothing, is
    /// [`device`](Self::device).
    ///
    /// # Errors
    /// The project cannot be made, or its manifest sets the other of the
    /// two tiers, which is what would be built.
    pub fn build_for_device(&mut self, files: &Files, tier: Tier) -> Result<(), String> {
        let rig = self.rig(files)?;
        let dir = rig.dir.path();
        // Any other tier is the build's own to refuse.
        if let Ok(set @ (Tier::Device | Tier::Panel)) = ljos::build::tier::of_project(dir)
            && set != tier
        {
            return Err(format!(
                "the project's Cargo.toml sets the tier {set}, so it is not built for a {tier}"
            ));
        }
        let made = ljos::build::Device::of_package(dir)
            .compile(&[dir])
            .map_err(|e| e.to_string());
        rig.device = Some((tier, made));
        Ok(())
    }

    /// What [`build_for_device`](Self::build_for_device) made for `tier`,
    /// or why it made nothing.
    ///
    /// # Errors
    /// The project was last built for another tier, or for none.
    pub fn device(
        &self,
        tier: Tier,
    ) -> Result<&Result<ljos::build::DeviceProgram, String>, String> {
        match self.rig.as_ref().and_then(|rig| rig.device.as_ref()) {
            Some((built, made)) if *built == tier => Ok(made),
            Some((built, _)) => Err(format!("the last build was for a {built}, not a {tier}")),
            None => Err(format!(
                "nothing was built for a {tier}; use `When the program is built for a {tier}`"
            )),
        }
    }

    /// The pack [`pack`](Self::pack) wrote, as a program reads it.
    ///
    /// # Errors
    /// The project has not been packed.
    pub fn packed_source(&self) -> Result<&ljos_engine::MapSource, String> {
        self.rig
            .as_ref()
            .and_then(|rig| rig.pack.as_ref())
            .ok_or_else(|| {
                "the project has not been packed; use `When the project is packed`".to_owned()
            })
    }

    /// What [`pack`](Self::pack) wrote beside the pack as its reach.
    ///
    /// # Errors
    /// The project has not been packed.
    pub fn packed_reach(&self) -> Result<&ljos::build::Reach, String> {
        self.rig
            .as_ref()
            .and_then(|rig| rig.reach.as_ref())
            .ok_or_else(|| {
                "the project has not been packed; use `When the project is packed`".to_owned()
            })
    }

    /// Starts, as far as its style goes, a shaken program built for the
    /// Controls style `style`, which carries that style alone, with the
    /// author's environment: the check the program's registration makes of
    /// the style it is started with (`ljos_controls::check_style`).
    ///
    /// # Errors
    /// The project cannot be made.
    pub fn start_built_for(&mut self, files: &Files, style: &str) -> Result<(), String> {
        // In this process: building the program is a build of its own, and
        // what is checked is its first act, read from the scenario's
        // variables and nothing of the runner's.
        let rig = self.rig(files)?;
        let project = rig.physical_dir()?;
        let env = rig.env.clone();
        let var = |name: &str| {
            env.get(name)
                .cloned()
                .flatten()
                .map(|value| value.replace("{project}", &project))
        };
        let read = |path: &str| fs::read_to_string(path).ok();
        let engine = ljos_engine::Engine::new();
        ljos_controls::check_style(&engine, style, &[style], var, read);
        let lines: Vec<String> = engine.take_log().iter().map(|e| e.line()).collect();
        rig.shaken_errors = Some(lines.join("\n"));
        Ok(())
    }

    /// Whether what [`start_built_for`](Self::start_built_for) logged
    /// mentions `text` as `mentions` says.
    ///
    /// # Errors
    /// No shaken program started, or it does not.
    pub fn shaken_says(&self, text: &str, mentions: bool) -> Result<(), String> {
        let said = self
            .rig
            .as_ref()
            .and_then(|rig| rig.shaken_errors.as_deref())
            .ok_or("no shaken program started; use `When the shaken program built for …`")?;
        if said.contains(text) == mentions {
            return Ok(());
        }
        Err(format!(
            "its errors {} {text:?}; they are:\n{said}",
            if mentions {
                "do not mention"
            } else {
                "mention"
            }
        ))
    }

    /// Whether the packed application's stderr, or its stdout, mentions
    /// `text` as `mentions` says.
    ///
    /// # Errors
    /// No packed application ran, or it does not.
    pub fn packed_says(&mut self, stdout: bool, text: &str, mentions: bool) -> Result<(), String> {
        let packed = self
            .rig
            .as_ref()
            .ok_or("the packed application has not run")?
            .packed()?;
        let (said, what) = if stdout {
            (packed.output(), "output")
        } else {
            (packed.errors(), "errors")
        };
        if said.contains(text) == mentions {
            return Ok(());
        }
        let shown: String = said.chars().take(2000).collect();
        Err(format!(
            "the {what} {} {text:?}; they are:\n{shown}",
            if mentions {
                "do not mention"
            } else {
                "mention"
            }
        ))
    }

    /// The packed application took at most `most`.
    ///
    /// # Errors
    /// No packed application ran, or it took longer.
    pub fn packed_took_at_most(&mut self, most: Duration) -> Result<(), String> {
        let took = self
            .rig
            .as_ref()
            .ok_or("the packed application has not run")?
            .packed()?
            .took();
        if took <= most {
            Ok(())
        } else {
            Err(format!(
                "the packed application took {} ms, more than {} ms",
                took.as_millis(),
                most.as_millis()
            ))
        }
    }

    /// Whether the started application has a thread that writes its
    /// errors, as `has` says.
    ///
    /// # Errors
    /// No application was started, its threads cannot be read, or it
    /// does not.
    pub fn has_error_writer(&mut self, has: bool) -> Result<(), String> {
        if packed::has_writer(self.app()?)? == has {
            Ok(())
        } else if has {
            Err("the application has no thread that writes its errors".to_owned())
        } else {
            Err("the application started a thread that writes its errors".to_owned())
        }
    }

    /// The started application has written nothing to its errors.
    ///
    /// # Errors
    /// No application was started, or it wrote something.
    pub fn errors_empty(&mut self) -> Result<(), String> {
        let errors = self.app()?.errors();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!("the application wrote to its errors:\n{errors}"))
        }
    }

    /// Notes how often each of the application's threads has woken.
    ///
    /// # Errors
    /// No application was started, or its threads cannot be read.
    pub fn count_wakes(&mut self) -> Result<(), String> {
        let app = self.app()?;
        app.bus_from = app.desktop.as_ref().map(|d| d.watch.mark());
        app.errors_from = lock(&app.errors).len();
        let began = Instant::now();
        app.wakes_from = Some(app.wakes()?);
        app.wakes_counted_at = Some(Counting {
            began,
            ended: Instant::now(),
        });
        Ok(())
    }

    /// What the scenario's session bus sent the application since the
    /// wakes were counted, read from the bus.
    ///
    /// # Errors
    /// No application was started, its wakes were not counted, it has no
    /// bus of the scenario's (the scenario set no desktop setting), or the
    /// bus's watch cannot say.
    pub fn bus_sent(&mut self) -> Result<Vec<wake_cause::Sent>, String> {
        let app = self.app()?;
        let pid = app.child.id();
        let since = app.bus_from;
        let desktop = app.desktop.as_ref().ok_or(
            "the application has no bus of the scenario's; give the author's desktop a setting",
        )?;
        desktop.watch.sent_to(pid, since.ok_or(NOT_COUNTED)?)
    }

    /// Why the threads other than the main one woke since the wakes were
    /// counted, as far as can be told from outside: each with what it
    /// sleeps in now, what the session bus sent the application, and what
    /// was received from the application's errors.
    /// Read only when a check failed, so that asking costs the scenario
    /// nothing otherwise.
    pub fn wakes_explained(&mut self, skip: impl Fn(&str) -> bool) -> String {
        let explained = (|| {
            let app = self.app()?;
            let pid = app.child.id();
            let from = app.wakes_from.as_ref().ok_or(NOT_COUNTED)?;
            let now = app.wakes()?;
            let mut said =
                wake_cause::threads_woke(pid, from, &now, |tid, name| tid == pid || skip(name));
            said.push(match (&app.desktop, app.bus_from) {
                (Some(desktop), Some(since)) => {
                    wake_cause::said_sent(&desktop.watch.sent_to(pid, since))
                }
                _ => "the application has no session bus to wake it".to_owned(),
            });
            let errors = lock(&app.errors);
            said.push(wake_cause::said_written(&errors[app.errors_from..]));
            Ok::<_, String>(said.join("; "))
        })();
        explained.unwrap_or_else(|why| format!("why is not known: {why}"))
    }

    /// What the application's inspector says woke its UI thread since the
    /// wakes were counted, the earliest first, each placed as
    /// [`place_wake`] does: `app_watch`'s `woke`, which the server's
    /// thread answers without waking the UI thread. `None` when the
    /// application has no inspector to ask.
    ///
    /// # Errors
    /// No application was started, its wakes were not counted, or its
    /// inspector does not answer.
    pub fn wakes_named(&mut self) -> Result<Option<Vec<NamedWake>>, String> {
        let rig = self
            .rig
            .as_mut()
            .ok_or_else(|| "the author has started no application".to_owned())?;
        let counted_at = rig.app()?.wakes_counted_at.ok_or(NOT_COUNTED)?;
        let Some(server) = rig.server.as_mut() else {
            return Ok(None);
        };
        let params = json!({ "name": "app_watch", "arguments": {} });
        let asked = Instant::now();
        let result = server
            .request("tools/call", params)?
            .map_err(|e| format!("the inspector refused `app_watch`: {e}"))?;
        let asking = Counting {
            began: asked,
            ended: Instant::now(),
        };
        let mut named: Vec<NamedWake> = result["structuredContent"]["woke"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| {
                let ago = Duration::from_millis(w["ago_ms"].as_u64()?);
                Some(NamedWake {
                    when: place_wake(ago, asking, counted_at)?,
                    by: w["by"].as_str()?.to_owned(),
                })
            })
            .collect();
        named.sort();
        Ok(Some(named))
    }

    /// The threads other than the main one that woke since the wakes were
    /// counted, by name, with how many times.
    ///
    /// # Errors
    /// No application was started, its wakes were not counted, or its
    /// threads cannot be read.
    pub fn wakes_counted(&mut self) -> Result<Vec<(String, u64)>, String> {
        let app = self.app()?;
        let pid = app.child.id();
        let from = app.wakes_from.as_ref().ok_or(NOT_COUNTED)?;
        Ok(app
            .wakes()?
            .into_iter()
            .filter(|(tid, _)| *tid != pid)
            .filter_map(|(tid, (name, n))| {
                let was = from.get(&tid).map_or(0, |(_, w)| *w);
                let woke = n.saturating_sub(was);
                (woke > 0).then_some((name, woke))
            })
            .collect())
    }

    /// How many times the main thread, which runs the application's
    /// loop, woke since the wakes were counted.
    ///
    /// # Errors
    /// As [`Slot::wakes_counted`].
    pub fn main_wakes_counted(&mut self) -> Result<u64, String> {
        let app = self.app()?;
        let pid = app.child.id();
        let from = app.wakes_from.as_ref().ok_or(NOT_COUNTED)?;
        let was = from.get(&pid).map_or(0, |(_, w)| *w);
        let now = app.wakes()?.get(&pid).map_or(0, |(_, w)| *w);
        Ok(now.saturating_sub(was))
    }

    fn app(&mut self) -> Result<&mut App, String> {
        self.rig
            .as_mut()
            .ok_or_else(|| "the author has started no application".to_owned())?
            .app()
    }

    /// The desktop of the application the author started says `key` of
    /// `namespace` changed to `value`.
    ///
    /// # Errors
    /// No application was started, it has no desktop of the scenario's, or
    /// its bus is gone.
    pub fn desktop_says(
        &mut self,
        namespace: &str,
        key: &str,
        value: Setting,
    ) -> Result<(), String> {
        self.desktop()?.say(namespace, key, value)
    }

    /// Another program on the bus of the application's desktop sends a
    /// signal nobody asked for.
    ///
    /// # Errors
    /// As [`Slot::desktop_says`].
    pub fn desktop_bus_signal(&mut self, interface: &str, member: &str) -> Result<(), String> {
        self.desktop()?.another_says(interface, member)
    }

    /// A name on the bus of the application's desktop changes hands.
    ///
    /// # Errors
    /// As [`Slot::desktop_says`].
    pub fn desktop_name_changes_hands(&mut self) -> Result<(), String> {
        self.desktop()?.name_changes_hands()
    }

    fn desktop(&mut self) -> Result<&desktop::Desktop, String> {
        self.app()?.desktop.as_ref().ok_or_else(|| {
            "the application has no desktop of the scenario's; give the author's desktop a setting"
                .to_owned()
        })
    }

    /// Sets what the author's desktop says for `key` of `namespace` to
    /// the commands they run from now on.
    ///
    /// # Errors
    /// The project cannot be made.
    pub fn desktop_setting(
        &mut self,
        files: &Files,
        namespace: &str,
        key: &str,
        value: Setting,
    ) -> Result<(), String> {
        self.rig(files)?
            .settings
            .insert((namespace.to_owned(), key.to_owned()), value);
        Ok(())
    }

    /// Takes the set laid out by `mise run bundle --dylib`, laying it out
    /// the first time a scenario of the run asks.
    ///
    /// # Errors
    /// The set cannot be built, or is not laid out as one.
    pub fn take_set(&mut self) -> Result<(), String> {
        self.set = Some(Set::find()?);
        Ok(())
    }

    fn set(&self) -> Result<&Set, String> {
        self.set.as_ref().ok_or_else(|| {
            "the scenario has no set; use `Given a set laid out by the bundle with \"--dylib\"`"
                .to_owned()
        })
    }

    /// Whether the set holds the files `wanted` names and nothing else.
    ///
    /// # Errors
    /// It holds others, or lacks one.
    pub fn set_holds_only(&self, wanted: &[String]) -> Result<(), String> {
        self.set()?.holds_only(wanted)
    }

    /// Whether the set's program looks for the runtime beside itself.
    ///
    /// # Errors
    /// It looks elsewhere, or first where the system says.
    pub fn set_finds_runtime(&self) -> Result<(), String> {
        self.set()?.finds_runtime_beside()
    }

    /// Runs two copies of the set's program until both are idle, and keeps
    /// how much of the runtime each mapped.
    ///
    /// # Errors
    /// A copy does not start, ends, or never goes idle.
    pub fn run_set_twice(&mut self) -> Result<(), String> {
        self.mapped = self.set()?.run_twice()?;
        Ok(())
    }

    /// Whether each copy was counted less of the runtime than it mapped:
    /// its pages were shared with the other, not read twice.
    ///
    /// # Errors
    /// No two copies ran, or one was counted every page it mapped.
    pub fn runtime_shared(&self) -> Result<(), String> {
        if self.mapped.len() != 2 {
            return Err(
                "no two copies of the set's program ran; use `When two copies of the set's program run headless until both are idle`"
                    .to_owned(),
            );
        }
        for mapped in &self.mapped {
            if mapped.pss >= mapped.rss {
                return Err(format!(
                    "the {} copy maps {} kB of the runtime and is counted {} kB, all of it: the copies share none of its pages ({:?})",
                    mapped.copy, mapped.rss, mapped.pss, self.mapped
                ));
            }
        }
        Ok(())
    }

    /// A program of a set built with `flags`, which loads the scenario's
    /// own files once it is told to.
    ///
    /// # Errors
    /// The flags are not those of a program that loads modules.
    pub fn build_program(&mut self, flags: &str) -> Result<(), String> {
        self.program = Some(Program::built_with(flags)?);
        Ok(())
    }

    /// A program of a set built with `flags` that has loaded the module
    /// `uri`, from QML of the steps' own, and is idle.
    ///
    /// # Errors
    /// The set cannot be laid out, or the program did not load the module.
    pub fn program_that_loaded(&mut self, flags: &str, uri: &str) -> Result<(), String> {
        let mut program = Program::built_with(flags)?;
        program.load_one(uri)?;
        self.program = Some(program);
        Ok(())
    }

    /// The scenario's program.
    ///
    /// # Errors
    /// The scenario has none.
    pub fn program(&mut self) -> Result<&mut Program, String> {
        self.program.as_mut().ok_or_else(|| {
            "the scenario has no program; use `Given a program built with \"--dylib\"`".to_owned()
        })
    }

    /// Lays the program's set out from the project, with `file` its root,
    /// and runs it until it is idle or has ended.
    ///
    /// # Errors
    /// `file` is not a QML file, or the set cannot be laid out, or the
    /// program cannot start.
    pub fn program_loads(&mut self, files: &Files, file: &str) -> Result<(), String> {
        let root = file
            .strip_suffix(".qml")
            .or_else(|| file.strip_suffix(".ljos"))
            .ok_or_else(|| format!("{file:?} is not a QML file a set's program starts from"))?;
        let dir = self.rig(files)?.dir.path().to_path_buf();
        self.program()?.load(&dir, root)
    }

    /// What the last command said.
    ///
    /// # Errors
    /// The author has not run anything.
    pub fn ran(&self) -> Result<&Ran, String> {
        self.rig
            .as_ref()
            .and_then(|rig| rig.ran.as_ref())
            .ok_or_else(|| "the author has not run anything; use `When the author runs`".to_owned())
    }

    /// Checks a file of the project against the text of a doc string.
    ///
    /// # Errors
    /// The file cannot be read or holds something else.
    pub fn file_is(&mut self, files: &Files, name: &str, want: &str) -> Result<(), String> {
        let rig = self.rig(files)?;
        let path = rig.path(name)?;
        let actual = fs::read_to_string(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
        if same_text(&actual, want) {
            Ok(())
        } else {
            Err(format!("the file {name:?} is:\n{actual}"))
        }
    }

    /// Where a file or directory of the project is, with every file the
    /// scenario has given so far written.
    ///
    /// # Errors
    /// The name is outside the project, or a file cannot be written.
    pub fn project_path(&mut self, files: &Files, name: &str) -> Result<PathBuf, String> {
        self.rig(files)?.path(name)
    }

    /// Writes a file outside the project, for a link of the project to
    /// lead to.
    ///
    /// # Errors
    /// The name climbs out, or the file cannot be written.
    pub fn outside_file(&mut self, files: &Files, name: &str, text: &str) -> Result<(), String> {
        let path = self.rig(files)?.outside_path(name)?;
        let failed = |e: std::io::Error| format!("cannot write {name:?}: {e}");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        fs::write(&path, format!("{}\n", text_of(text))).map_err(failed)
    }

    /// Makes `link` in the project a symbolic link to `target` outside it.
    ///
    /// # Errors
    /// A name climbs out, the link cannot be made, or the platform has no
    /// symbolic links.
    pub fn link_out(&mut self, files: &Files, link: &str, target: &str) -> Result<(), String> {
        let rig = self.rig(files)?;
        let (from, to) = (rig.outside_path(target)?, rig.path(link)?);
        let failed = |e: std::io::Error| format!("cannot link {link:?} to {target:?}: {e}");
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(failed)?;
        }
        #[cfg(unix)]
        return std::os::unix::fs::symlink(&from, &to).map_err(failed);
        #[cfg(not(unix))]
        return Err(format!("no symbolic link for {from:?} on this platform"));
    }

    /// Makes `dir` in the project a directory of links to the programs on
    /// the runner's own `PATH`, each name to the one a search of it finds
    /// first, but for those `left_out` names. A `PATH` of that directory is
    /// the runner's without them, so a scenario can run a command on a
    /// machine that lacks a program and still has everything else.
    ///
    /// # Errors
    /// A name climbs out, a link cannot be made, or the platform has no
    /// symbolic links.
    pub fn path_without(
        &mut self,
        files: &Files,
        dir: &str,
        left_out: &[&str],
    ) -> Result<(), String> {
        let to = self.rig(files)?.path(dir)?;
        let failed = |e: std::io::Error| format!("cannot make {dir:?}: {e}");
        fs::create_dir_all(&to).map_err(failed)?;
        let path = std::env::var_os("PATH").unwrap_or_default();
        for search in std::env::split_paths(&path) {
            // A directory of the PATH that is not there is skipped, as a
            // search skips it.
            let Ok(entries) = fs::read_dir(&search) else {
                continue;
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                if left_out.iter().any(|out| name == *out) {
                    continue;
                }
                let link = to.join(&name);
                // An earlier directory of the PATH has it.
                if fs::symlink_metadata(&link).is_ok() {
                    continue;
                }
                let from = entry.path();
                if !is_program(&from) {
                    continue;
                }
                #[cfg(unix)]
                std::os::unix::fs::symlink(&from, &link).map_err(failed)?;
                #[cfg(not(unix))]
                return Err(format!("no symbolic link for {from:?} on this platform"));
            }
        }
        Ok(())
    }

    /// Checks a value of a JSON file of the project.
    ///
    /// # Errors
    /// The file is not JSON, or has nothing or something else at `pointer`.
    pub fn json_file_has(
        &mut self,
        files: &Files,
        name: &str,
        pointer: &str,
        want: &Value,
    ) -> Result<(), String> {
        let rig = self.rig(files)?;
        let path = rig.path(name)?;
        let text = fs::read_to_string(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
        let json: Value =
            serde_json::from_str(&text).map_err(|e| format!("{name:?} is not JSON: {e}"))?;
        match json.pointer(pointer) {
            Some(actual) if crate::value::same(want, actual) => Ok(()),
            Some(actual) => Err(format!("{name:?} has {actual} at {pointer}, not {want}")),
            None => Err(format!("{name:?} has nothing at {pointer}:\n{text}")),
        }
    }

    /// Checks the size of a PNG of the project, as a command wrote it.
    ///
    /// # Errors
    /// The file is not a PNG, or is of another size.
    pub fn picture_is(
        &mut self,
        files: &Files,
        name: &str,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let path = self.rig(files)?.path(name)?;
        let file = fs::File::open(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
        let reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .map_err(|e| format!("{name:?} is not a PNG: {e}"))?;
        let info = reader.info();
        if (info.width, info.height) == (width, height) {
            Ok(())
        } else {
            Err(format!(
                "{name:?} is {} by {} pixels, not {width} by {height}",
                info.width, info.height
            ))
        }
    }

    /// Checks one pixel of a PNG of the project, as a command wrote it:
    /// `want` is `#rrggbb`, opaque, or `transparent`, alpha 0.
    ///
    /// # Errors
    /// The file is not an RGBA PNG, the pixel is outside it, or it is
    /// another colour; says which.
    pub fn picture_pixel_is(
        &mut self,
        files: &Files,
        name: &str,
        x: u32,
        y: u32,
        want: &str,
    ) -> Result<(), String> {
        let path = self.rig(files)?.path(name)?;
        let file = fs::File::open(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .map_err(|e| format!("{name:?} is not a PNG: {e}"))?;
        let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut buf)
            .map_err(|e| format!("{name:?} is not a PNG: {e}"))?;
        if (info.color_type, info.bit_depth) != (png::ColorType::Rgba, png::BitDepth::Eight) {
            return Err(format!(
                "{name:?} is {:?} {:?}, not 8-bit RGBA",
                info.color_type, info.bit_depth
            ));
        }
        if x >= info.width || y >= info.height {
            return Err(format!(
                "{x}, {y} is outside {name:?}, {} by {} pixels",
                info.width, info.height
            ));
        }
        let at = (y as usize * info.line_size) + x as usize * 4;
        let [r, g, b, a] = [buf[at], buf[at + 1], buf[at + 2], buf[at + 3]];
        let seen = format!("#{r:02x}{g:02x}{b:02x} at alpha {a}");
        let matches = if want == "transparent" {
            a == 0
        } else {
            a == 255 && format!("#{r:02x}{g:02x}{b:02x}").eq_ignore_ascii_case(want)
        };
        if matches {
            Ok(())
        } else {
            Err(format!(
                "the pixel at {x}, {y} of {name:?} is {seen}, not {want}"
            ))
        }
    }

    /// Checks that two PNGs of the project, as commands wrote them, are the
    /// same picture: the same size and every pixel alike.
    ///
    /// # Errors
    /// One is not a PNG, or they differ; says where first.
    pub fn pictures_alike(&mut self, files: &Files, a: &str, b: &str) -> Result<(), String> {
        let rig = self.rig(files)?;
        let decode = |name: &str| -> Result<(u32, u32, Vec<u8>), String> {
            let path = rig.path(name)?;
            let file = fs::File::open(&path).map_err(|e| format!("cannot read {name:?}: {e}"))?;
            let mut reader = png::Decoder::new(std::io::BufReader::new(file))
                .read_info()
                .map_err(|e| format!("{name:?} is not a PNG: {e}"))?;
            let mut buf = vec![0; reader.output_buffer_size().unwrap_or(0)];
            let info = reader
                .next_frame(&mut buf)
                .map_err(|e| format!("{name:?} is not a PNG: {e}"))?;
            buf.truncate(info.buffer_size());
            Ok((info.width, info.height, buf))
        };
        let (aw, ah, ap) = decode(a)?;
        let (bw, bh, bp) = decode(b)?;
        if (aw, ah) != (bw, bh) {
            return Err(format!(
                "{a:?} is {aw} by {ah} pixels and {b:?} {bw} by {bh}"
            ));
        }
        if ap.len() != bp.len() {
            return Err(format!("{a:?} and {b:?} store their pixels differently"));
        }
        let channels = ap.len() / (aw as usize * ah as usize).max(1);
        match ap.iter().zip(&bp).position(|(x, y)| x != y) {
            None => Ok(()),
            Some(i) => {
                let pixel = i / channels.max(1);
                let (x, y) = (pixel % aw as usize, pixel / aw as usize);
                Err(format!("{a:?} and {b:?} first differ at {x}, {y}"))
            }
        }
    }

    /// Checks the text at `pointer` of the last answer against a doc string.
    ///
    /// # Errors
    /// The answer has no text there, or another one.
    pub fn answer_text_is(&self, pointer: &str, want: &str) -> Result<(), String> {
        let answer = self.seen()?.answered()?;
        match answer.structured.pointer(pointer).and_then(Value::as_str) {
            Some(actual) if same_text(actual, want) => Ok(()),
            Some(actual) => Err(format!("the answer's {pointer} is:\n{actual}")),
            None => Err(format!(
                "the answer has no text at {pointer}: {}",
                answer.structured
            )),
        }
    }

    /// Checks that the prompt names these tools, in this order.
    ///
    /// # Errors
    /// The prompt was refused or names other tools.
    pub fn prompt_names(&self, names: &[&str]) -> Result<(), String> {
        let named = tools_named(&self.seen()?.answered()?.text);
        if named == names {
            Ok(())
        } else {
            Err(format!("the prompt names the tools {named:?}"))
        }
    }
}

/// A stretch of the author's clock: something that took a while, as
/// reading every thread's wakes, or asking the inspector and being
/// answered.
#[derive(Clone, Copy, Debug)]
struct Counting {
    began: Instant,
    ended: Instant,
}

/// A wake the application names, and when it was.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct NamedWake {
    /// When it was.
    pub when: WakeTime,
    /// What woke it, as `app_watch` names it.
    pub by: String,
}

/// When a named wake was, next to the counting of the threads' wakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WakeTime {
    /// While the threads were read: it may be in the count or not.
    WhileCounted,
    /// After the counting, by at least this much.
    After(Duration),
}

/// Where a wake the application says was `ago` before it answered falls
/// next to `counted`. The answer is made at some time between asking and
/// being answered, and `ago` is whole milliseconds cut down, so the wake
/// is somewhere in a stretch, not at one time. A stretch wholly before
/// the counting is no wake of the count (`None`); one that meets the
/// counting is told as such, not guessed into or out of it.
fn place_wake(ago: Duration, asking: Counting, counted: Counting) -> Option<WakeTime> {
    let latest = asking.ended.checked_sub(ago)?;
    if latest < counted.began {
        return None;
    }
    let earliest = asking
        .began
        .checked_sub(ago + Duration::from_millis(1))
        .filter(|at| *at > counted.ended);
    Some(earliest.map_or(WakeTime::WhileCounted, |at| {
        WakeTime::After(at - counted.ended)
    }))
}

/// Whether a search of the `PATH` would run `path`: a file, or a link to
/// one, that may be executed.
fn is_program(path: &Path) -> bool {
    let Ok(meta) = fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    meta.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    // A program the author builds with the bundle, in a ledger run under
    // LJOS_FEATURES_NO_BUILD=1 with no programs named, is refused before
    // the bundle runs, naming what names built ones.
    #[cfg(unix)]
    #[test]
    fn a_program_the_bundle_builds_is_not_built_when_builds_are_refused() {
        if !testrun::refusing_builds_child() {
            testrun::run_refusing_builds(
                "author::tests::a_program_the_bundle_builds_is_not_built_when_builds_are_refused",
            );
            return;
        }
        let mut rig = Rig::new().unwrap();
        let line = "mise-tasks/bundle . --out app";
        let err = rig.run_in(line, None).expect_err("the build is refused");
        assert!(
            err.starts_with(&format!(
                "LJOS_FEATURES_NO_BUILD=1, and the program `{line}` makes would be built here"
            )) && err.ends_with("name it with LJOS_DYLIB_PROGRAMS"),
            "{err}"
        );
        assert!(rig.ran.is_none(), "the bundle did not run");
    }

    #[test]
    fn a_build_for_a_tier_is_of_the_tier_its_step_names() {
        let mut files = Files::default();
        let manifest = "[package]\nname = \"lamp\"\n[package.metadata.ljos]\ntier = \"panel\"\n";
        files.insert("Cargo.toml".to_owned(), manifest.to_owned());
        files.insert(
            "Main.ljos".to_owned(),
            "import Ljos.Ui\nItem {}\n".to_owned(),
        );
        let mut author = Slot::default();
        let err = author.build_for_device(&files, Tier::Device);
        assert!(err.unwrap_err().contains("sets the tier panel"));
        author.build_for_device(&files, Tier::Panel).unwrap();
        assert!(author.device(Tier::Panel).unwrap().is_ok());
        let err = author.device(Tier::Device).unwrap_err();
        assert_eq!(err, "the last build was for a panel, not a device");
    }

    #[test]
    fn a_listed_star_stands_for_part_of_one_name_and_each_line_for_one_file() {
        let held = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let two = held(&["run-a/shown-1.ppm", "run-b/shown-1.ppm"]);
        assert!(files_match(
            &two,
            &["run-*/shown-1.ppm", "run-*/shown-1.ppm"]
        ));
        // One line does not stand for two files, nor `*` for a directory.
        assert!(!files_match(&two, &["run-*/shown-1.ppm"]));
        assert!(!files_match(
            &held(&["run-a/x/shown-1.ppm"]),
            &["run-*/shown-1.ppm"]
        ));
        assert!(!files_match(
            &held(&["shown-1.ppm"]),
            &["run-*/shown-1.ppm"]
        ));
        assert!(files_match(&held(&["shown-2.ppm"]), &["shown-2.ppm"]));
        assert!(!files_match(&held(&["shown-2.ppm"]), &["shown-1.ppm"]));
    }

    // The answer is made somewhere between asking and being answered, so
    // a wake from before the counting can read as one after it if the
    // answer's delay is taken as nothing; and one while the threads were
    // read is not known to be in the count or out of it.
    #[test]
    fn a_named_wake_is_placed_by_the_stretches_it_could_be_in() {
        let t0 = Instant::now() + Duration::from_secs(10);
        let ms = Duration::from_millis;
        let counted = Counting {
            began: t0,
            ended: t0 + ms(5),
        };
        let asking = Counting {
            began: t0 + ms(100),
            ended: t0 + ms(150),
        };
        // At most 150 - 160 = 10 ms before the counting began.
        assert_eq!(place_wake(ms(160), asking, counted), None);
        // Answered at once, it was 30 ms before the counting; answered
        // late, 20 ms after it: not known.
        assert_eq!(
            place_wake(ms(130), asking, counted),
            Some(WakeTime::WhileCounted)
        );
        // Between 100 - 3 - 1 and 150 - 3 ms after t0: well after.
        assert_eq!(
            place_wake(ms(3), asking, counted),
            Some(WakeTime::After(ms(91)))
        );
        // A wake while the threads were read is not known to be counted.
        assert_eq!(
            place_wake(ms(147), asking, counted),
            Some(WakeTime::WhileCounted)
        );
    }

    // A file whose first line is a label word keeps that line, and the
    // doc string loses its own label once: `ts`, then a real line `text`.
    #[test]
    fn a_file_is_compared_whole_and_only_the_doc_string_loses_its_label() {
        let file = "text\nshown: 1\n";
        assert!(same_file(file, "ts\n    text\n    shown: 1"));
        assert!(!same_file(file, "ts\n    shown: 1"));
        assert!(!same_file("shown: 1\n", "ts\n    text\n    shown: 1"));
    }

    // Only the doc string is read without its indent: a file that gained
    // spaces on every line is not the file the doc string gives.
    // A space at the end of a line is part of the file: in a template
    // literal it is part of a value. Only the last line end is let go.
    #[test]
    fn a_file_keeps_the_spaces_at_the_ends_of_its_lines() {
        assert!(!same_file(
            "const s = `a \nb`;\n",
            "ts\n    const s = `a\n    b`;"
        ));
        assert!(same_file(
            "const s = `a\nb`;\n",
            "ts\n    const s = `a\n    b`;"
        ));
        assert!(same_file(
            "const s = `a\nb`;",
            "ts\n    const s = `a\n    b`;"
        ));
    }

    #[test]
    fn a_file_keeps_its_indentation() {
        assert!(!same_file("    a\n    b\n", "qml\n    a\n    b"));
        assert!(same_file("a\n  b\n", "qml\n    a\n      b"));
    }

    #[test]
    fn a_doc_string_loses_its_label_and_its_indent() {
        assert_eq!(
            text_of("sh\n    #!/bin/sh\n    echo hi"),
            "#!/bin/sh\necho hi"
        );
        assert_eq!(text_of("  a\n\n    b"), "a\n\n  b");
        // A first line that is the file's own stays.
        assert_eq!(
            text_of("import QtQuick\nItem {}"),
            "import QtQuick\nItem {}"
        );
    }

    #[test]
    fn texts_are_compared_without_their_last_line_end() {
        assert!(same_text("a\nb\n", "a\nb"));
        assert!(!same_text("a\n\nb\n", "a\nb"));
    }

    #[test]
    fn a_prompt_names_a_tool_once_in_the_order_it_comes() {
        let text = "Call `qml_check`, read `ljos://docs`, then `qml_lint` and `qml_check` again; \
                    not `Accessible.name` and not `@api-Some.thing`.";
        assert_eq!(tools_named(text), ["qml_check", "qml_lint"]);
    }

    #[test]
    fn a_file_outside_the_project_is_not_the_scenarios() {
        let rig = Rig::new().unwrap();
        assert!(rig.path("docs/A.md").is_ok());
        assert!(rig.path("../A.md").is_err());
        assert!(rig.path("/etc/passwd").is_err());
    }

    #[test]
    fn a_tool_error_is_a_refusal_with_its_code() {
        let answer = tool_answer(json!({
            "content": [{ "type": "text", "text": "busy: run-1 is running" }],
            "structuredContent": { "error": { "code": "busy", "message": "run-1 is running" } },
            "isError": true,
        }));
        let refusal = answer.refusal.unwrap();
        assert_eq!(
            (refusal.code.as_str(), refusal.message.as_str()),
            ("busy", "run-1 is running")
        );
    }
}
