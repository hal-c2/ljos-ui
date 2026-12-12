//! The examples of docs/site, as ljos.dev shows each one running beside its
//! code (docs/site/README.md): every fence says what it is, every example
//! passes `ljos check`, and every `ljos` one is written in Ljós's own API,
//! which `ljos migrate` has nothing left to lower in. A `qml` block is Qt's
//! QML: a "before" half on the porting page, or an example
//! `tests/docs_site.txt` keeps in Qt's QML for a migrate gap.
//!
//! An example with Ljós's syntax in it (`match`, `is`, `|>`, or an `.lts`
//! module) that the checker accepts passes `ljos check --tsc` too, with
//! nothing said by TypeScript (docs/DIALECT.md §4.21), where there is a
//! TypeScript to ask: the `tsc` `LJOS_TSC` names, or `deno`.
//!
//! What is not there yet is listed in `tests/docs_site.txt`, with
//! why; an entry that no longer applies fails too, so the list only shrinks.

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

/// The tags of blocks that never run. A `javascript` block is host-side
/// script unless it names a `group`, where it is a file of that example.
const EXEMPT: &[&str] = &[
    "sh",
    "rust",
    "toml",
    "json",
    "text",
    "xml",
    "gherkin",
    "javascript",
    "diff",
];

/// The tags of blocks that are a data file of an example when they name a
/// `group` and a `file`: what the example reads, shown on the page. A
/// `wgsl` block is a shader file the example imports, and is one only so.
const DATA: &[&str] = &["json", "xml", "text", "wgsl"];

/// Where the files of examples that are not shown on a page live (a
/// picture, a sound), each named by the root block's `files=`.
const FILES: &str = "files";

/// The page whose `qml before` blocks show Qt's QML next to what
/// `ljos migrate` makes of it.
const PORTING: &str = "language/porting-from-qt.md";

/// The tag of an example in Ljós's dialect, saved as `Main.ljos`.
const LJOS: &str = "ljos";

/// The tag of Qt's QML, saved as `Main.qml`: a `qml before` on the porting
/// page, or an example kept in Qt's QML for a migrate gap.
const QML: &str = "qml";

/// Whether a block of this tag is an example's source in QML's syntax,
/// Ljós's dialect or Qt's. Both are numbered together, so relabelling one
/// leaves the `<n>` of `tests/docs_site.txt` as it was.
fn markup(tag: &str) -> bool {
    tag == LJOS || tag == QML
}

/// What the harness a `harness=` snippet goes into has in place of it.
const SNIPPET: &str = "//! snippet";

/// A `ljos check` past this is ended and reported rather than waited for:
/// it once hung on a TypeScript `Tap` handler (#394).
const DEADLINE: Duration = Duration::from_secs(60);

fn site() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/site")
}

struct Block {
    page: String,
    line: usize,
    tag: String,
    attrs: BTreeMap<String, String>,
    flags: BTreeSet<String>,
    body: String,
    /// Which `ljos` or `qml` block of its page this is, from 1.
    nth: usize,
}

impl Block {
    fn at(&self) -> String {
        format!("docs/site/{}:{}", self.page, self.line)
    }

    fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(String::as_str)
    }
}

fn pages(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            pages(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

fn fence(line: &str) -> Option<(usize, usize, &str)> {
    let rest = line.trim_start();
    let indent = line.len() - rest.len();
    let ticks = rest.bytes().take_while(|&b| b == b'`').count();
    (ticks >= 3).then(|| (indent, ticks, rest[ticks..].trim()))
}

fn blocks(page: &str, text: &str) -> Vec<Block> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut nth = 0;
    let mut i = 0;
    while i < lines.len() {
        let Some((indent, ticks, info)) = fence(lines[i]) else {
            i += 1;
            continue;
        };
        let end = (i + 1..lines.len())
            .find(|&j| fence(lines[j]).is_some_and(|(_, t, rest)| t >= ticks && rest.is_empty()))
            .unwrap_or_else(|| panic!("docs/site/{page}:{}: a fence that is never closed", i + 1));
        let mut words = info.split_whitespace();
        let tag = words.next().unwrap_or_default().to_owned();
        let (mut attrs, mut flags) = (BTreeMap::new(), BTreeSet::new());
        for word in words {
            match word.split_once('=') {
                Some((key, value)) => {
                    attrs.insert(key.to_owned(), value.to_owned());
                }
                None => {
                    flags.insert(word.to_owned());
                }
            }
        }
        let mut body = String::new();
        for line in &lines[i + 1..end] {
            let cut = line.len() - line.trim_start().len();
            body.push_str(&line[cut.min(indent)..]);
            body.push('\n');
        }
        if markup(&tag) {
            nth += 1;
        }
        out.push(Block {
            page: page.to_owned(),
            line: i + 1,
            tag,
            attrs,
            flags,
            body,
            nth,
        });
        i = end + 1;
    }
    out
}

/// The name an example's root block is saved under: Qt's QML for a `qml`
/// block, Ljós's dialect for an `ljos` one. The extension alone says which
/// (docs/DIALECT.md §4.23).
fn main(qt: bool) -> &'static str {
    if qt { "Main.qml" } else { "Main.ljos" }
}

/// One example as `ljos check` reads it: a directory of files.
struct Project {
    /// `<page>#<n>`: the page and which of its `ljos` and `qml` blocks is
    /// the root.
    key: String,
    at: String,
    files: Vec<(String, String)>,
    /// What the root block's `files=` names, from docs/site/files.
    assets: Vec<String>,
    before: bool,
    /// Its root is a `qml` block: Qt's QML, not Ljós's dialect.
    qt: bool,
    /// For a `before`, the key of the block after it, which is what
    /// `ljos migrate` makes of it.
    after: Option<String>,
}

fn harnessed(block: &Block, problems: &mut Vec<String>) -> String {
    let Some(name) = block.attr("harness") else {
        return block.body.clone();
    };
    let path = site().join("harness").join(format!("{name}.ljos"));
    let Ok(harness) = fs::read_to_string(&path) else {
        problems.push(format!(
            "{}: no harness docs/site/harness/{name}.ljos",
            block.at()
        ));
        return block.body.clone();
    };
    let mut out = String::new();
    for line in harness.lines() {
        if line.trim() == SNIPPET {
            let indent = &line[..line.len() - line.trim_start().len()];
            for snippet in block.body.lines() {
                if !snippet.is_empty() {
                    out.push_str(indent);
                    out.push_str(snippet);
                }
                out.push('\n');
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn projects(all: &[Block], problems: &mut Vec<String>) -> Vec<Project> {
    let mut out = Vec::new();
    let mut groups: BTreeMap<(String, String), Vec<&Block>> = BTreeMap::new();
    for (i, block) in all.iter().enumerate() {
        let tag = block.tag.as_str();
        if tag.is_empty() {
            problems.push(format!(
                "{}: a bare fence; say what the block is (docs/site/README.md)",
                block.at()
            ));
            continue;
        }
        let grouped = block.attr("group").map(str::to_owned);
        if block.attr("files").is_some() && (!markup(tag) || block.attr("file").is_some()) {
            problems.push(format!(
                "{}: `files=` goes on the root block of an example, an `ljos` block without `file=`",
                block.at()
            ));
        }
        match tag {
            LJOS | QML => {}
            "ts" | "typescript" => {
                if grouped.is_none() || block.attr("file").is_none() {
                    problems.push(format!(
                        "{}: a `{tag}` block is a file of an example: give it `file=` and `group=`",
                        block.at()
                    ));
                    continue;
                }
            }
            _ if grouped.is_some() && DATA.contains(&tag) => {
                if block.attr("file").is_none() {
                    problems.push(format!(
                        "{}: a grouped `{tag}` block is a data file of an example: give it `file=`",
                        block.at()
                    ));
                    continue;
                }
            }
            "javascript" if grouped.is_some() => {
                if block.attr("file").is_none() {
                    problems.push(format!(
                        "{}: a grouped `javascript` block needs `file=`",
                        block.at()
                    ));
                    continue;
                }
            }
            _ if EXEMPT.contains(&tag) => continue,
            _ => {
                problems.push(format!(
                    "{}: `{tag}` is not a tag the docs know (docs/site/README.md)",
                    block.at()
                ));
                continue;
            }
        }
        let before = block.flags.contains("before");
        if before && tag != QML {
            problems.push(format!(
                "{}: a `before` is Qt's QML, which `ljos migrate` is given: label it `qml before`",
                block.at()
            ));
        }
        if before && block.page != PORTING {
            problems.push(format!(
                "{}: `qml before` belongs on {PORTING} only",
                block.at()
            ));
        }
        if let Some(unknown) = block.flags.iter().find(|flag| *flag != "before") {
            problems.push(format!(
                "{}: `{unknown}` is not a flag the docs know",
                block.at()
            ));
        }
        if let Some(group) = grouped {
            groups
                .entry((block.page.clone(), group))
                .or_default()
                .push(block);
            continue;
        }
        if !markup(tag) {
            continue;
        }
        let after = before.then(|| {
            all[i + 1..]
                .iter()
                .take_while(|next| next.page == block.page)
                .find(|next| markup(&next.tag))
                .map(|next| format!("{}#{}", next.page, next.nth))
        });
        if after == Some(None) {
            problems.push(format!(
                "{}: a `qml before` with no `ljos` block after it",
                block.at()
            ));
        }
        let qt = tag == QML;
        let files = vec![(main(qt).to_owned(), harnessed(block, problems))];
        let assets = assets(block, &files, problems);
        out.push(Project {
            key: format!("{}#{}", block.page, block.nth),
            at: block.at(),
            files,
            assets,
            before,
            qt,
            after: after.flatten(),
        });
    }
    for ((page, group), members) in groups {
        let roots: Vec<_> = members
            .iter()
            .filter(|block| markup(&block.tag) && block.attr("file").is_none())
            .collect();
        let [root] = roots[..] else {
            problems.push(format!(
                "docs/site/{page}: group `{group}` has {} root blocks (an `ljos` block without `file=`); it needs one",
                roots.len()
            ));
            continue;
        };
        let qt = root.tag == QML;
        let mut files: Vec<(String, String)> = Vec::new();
        for block in &members {
            // An example is in one of the two: Qt's QML beside Ljós's
            // dialect in one program is what neither checker reads.
            if markup(&block.tag) && block.tag != root.tag {
                problems.push(format!(
                    "{}: group `{group}` is `{}` at its root but this block is `{}`; an example's files are in one of Ljós's dialect and Qt's QML",
                    block.at(),
                    root.tag,
                    block.tag
                ));
            }
            if block.flags.contains("before") {
                problems.push(format!(
                    "{}: a `qml before` in group `{group}`: only an ungrouped one is compared with the block after it",
                    block.at()
                ));
            }
            let name = block.attr("file").unwrap_or(main(qt)).to_owned();
            if files.iter().any(|(seen, _)| *seen == name) {
                problems.push(format!(
                    "{}: group `{group}` has two files named {name}",
                    block.at()
                ));
            }
            files.push((name, harnessed(block, problems)));
        }
        let assets = assets(root, &files, problems);
        out.push(Project {
            key: format!("{page}#{}", root.nth),
            at: root.at(),
            files,
            assets,
            before: members.iter().any(|block| block.flags.contains("before")),
            qt,
            after: None,
        });
    }
    out
}

/// The files a root block's `files=a,b` names, each one in docs/site/files
/// and none named like a file the example shows, which it would replace.
fn assets(block: &Block, files: &[(String, String)], problems: &mut Vec<String>) -> Vec<String> {
    let Some(names) = block.attr("files") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for name in names.split(',') {
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
            problems.push(format!(
                "{}: `files={names}`: `{name}` is not a file name of docs/site/{FILES}",
                block.at()
            ));
        } else if files.iter().any(|(shown, _)| shown == name) {
            problems.push(format!(
                "{}: `files=` names {name}, which a block of the example already is",
                block.at()
            ));
        } else if !site().join(FILES).join(name).is_file() {
            problems.push(format!(
                "{}: `files=` names {name}, which docs/site/{FILES} does not have",
                block.at()
            ));
        } else {
            out.push(name.to_owned());
        }
    }
    out
}

/// What each `qml before` should migrate to: the files of the example
/// after it, by the before's key. One whose after is no example's root, or
/// is another `before`, is a problem rather than a comparison skipped.
fn afters(
    projects: &[Project],
    problems: &mut Vec<String>,
) -> BTreeMap<String, Vec<(String, String)>> {
    let by_key: BTreeMap<_, _> = projects.iter().map(|p| (p.key.as_str(), p)).collect();
    let mut out = BTreeMap::new();
    for project in projects {
        let Some(key) = &project.after else {
            continue;
        };
        match by_key.get(key.as_str()) {
            None => problems.push(format!(
                "{} ({}): the block after it ({key}) is a file of a group, not an example's root, so nothing compares them; put the after half right after it, ungrouped or as its group's root",
                project.at, project.key
            )),
            Some(after) if after.before => problems.push(format!(
                "{} ({}): the block after it ({key}) is another `qml before`",
                project.at, project.key
            )),
            Some(after) if after.qt => problems.push(format!(
                "{} ({}): the block after it ({key}) is `qml`; what `ljos migrate` makes of Qt's QML is Ljós's dialect, labelled `ljos`",
                project.at, project.key
            )),
            Some(after) => {
                out.insert(project.key.clone(), after.files.clone());
            }
        }
    }
    out
}

/// Why an example is not yet what the docs promise, from `docs_site.txt`.
#[derive(Default)]
struct Pending {
    /// Not in Ljós's API yet: the migrate gap that keeps it in Qt's.
    gap: Option<String>,
    /// It uses a type a Rust program registers, which `ljos check` has no
    /// description of.
    host_types: bool,
    /// It shows what the checks find, so `ljos check` must fail on it.
    shows_findings: bool,
    /// It translates with Qt's `qsTr`, which the docs/site i18n work
    /// writes as `t`: `ljos check` must fail on it, and only with `qt-tr`.
    qt_tr: bool,
}

fn pending() -> BTreeMap<String, Pending> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/docs_site.txt");
    let mut out = BTreeMap::new();
    for (n, line) in fs::read_to_string(path).unwrap().lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // The page and block are written `<page> <n>`: `#` starts a comment.
        let mut words = line.split_whitespace();
        let (Some(page), Some(nth)) = (words.next(), words.next()) else {
            panic!("tests/docs_site.txt:{}: `<page> <n> <reason>…`", n + 1);
        };
        let mut entry = Pending::default();
        for reason in words {
            match reason {
                "host-types" => entry.host_types = true,
                "shows-findings" => entry.shows_findings = true,
                "qt-tr" => entry.qt_tr = true,
                gap if gap.starts_with("gap:") => entry.gap = Some(gap[4..].to_owned()),
                other => panic!("tests/docs_site.txt:{}: no reason `{other}`", n + 1),
            }
        }
        out.insert(format!("{page}#{nth}"), entry);
    }
    out
}

/// Why a `host-types` entry no longer applies, from how `ljos check` ended:
/// it should fail, and only because it cannot find the program's types.
fn stale_host_types(passed: bool, out: &str) -> Option<String> {
    fails_only_with(passed, out, &["unknown-type"], "the program's types")
}

/// The pending reasons that expect `ljos check` to fail, each with the
/// code of the errors it expects and what those are.
const FAILING_REASONS: [(&str, &str, &str); 2] = [
    ("host-types", "unknown-type", "the program's types"),
    ("qt-tr", "qt-tr", "Qt's `qsTr`"),
];

/// Why the reasons an example is listed with, of `FAILING_REASONS`, no
/// longer apply: `ljos check` fails on something none of them expects,
/// or one of them finds nothing. An example may be listed with several,
/// so the errors they expect are allowed together.
fn stale_failing_reasons(reasons: &[&str], passed: bool, out: &str) -> Vec<String> {
    let listed: Vec<_> = FAILING_REASONS
        .iter()
        .filter(|(name, ..)| reasons.contains(name))
        .collect();
    let codes: Vec<&str> = listed.iter().map(|(_, code, _)| *code).collect();
    let what: Vec<&str> = listed.iter().map(|(.., what)| *what).collect();
    if let Some(why) = fails_only_with(passed, out, &codes, &what.join(" and ")) {
        return vec![why];
    }
    let found: Vec<_> = diagnostics(out)
        .into_iter()
        .filter(|d| d.severity == "error")
        .filter_map(|d| d.code)
        .collect();
    listed
        .iter()
        .filter(|(_, code, _)| !found.contains(code))
        .map(|(name, code, _)| {
            format!("`ljos check` finds no `[{code}]` error, which `{name}` says it fails with")
        })
        .collect()
}

/// Why an entry no longer applies, when `ljos check` should fail only with
/// errors whose code is one of `codes`, which are `what`.
fn fails_only_with(passed: bool, out: &str, codes: &[&str], what: &str) -> Option<String> {
    if passed {
        return Some("`ljos check` passes it".to_owned());
    }
    let errors: Vec<_> = diagnostics(out)
        .into_iter()
        .filter(|d| d.severity == "error")
        .collect();
    if errors.is_empty() {
        return Some(format!("`ljos check` fails with no error found:\n{out}"));
    }
    let other: Vec<_> = errors
        .into_iter()
        .filter(|d| !d.code.is_some_and(|code| codes.contains(&code)))
        .map(|d| d.text)
        .collect();
    (!other.is_empty()).then(|| {
        format!(
            "`ljos check` fails on more than {what}:\n{}",
            other.join("\n")
        )
    })
}

/// One diagnostic `ljos check` printed: its header line and the lines
/// after it up to the next header, since a message may run over lines.
struct Diagnostic<'a> {
    severity: &'a str,
    /// The last `[code]` of its lines, where `ljos check` puts it.
    code: Option<&'a str>,
    text: String,
}

/// `ljos check`'s output read diagnostic by diagnostic: one starts at a
/// `<path>:<line>:<column>: <severity>: ` header, and any other line
/// belongs to the one above it. `ljos check` has no machine-readable
/// form of its diagnostics (its `--json` is `--port`'s).
fn diagnostics(out: &str) -> Vec<Diagnostic<'_>> {
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in out.lines() {
        match header(line) {
            Some(severity) => found.push((severity, vec![line])),
            None => {
                if let Some((_, lines)) = found.last_mut() {
                    lines.push(line);
                }
            }
        }
    }
    found
        .into_iter()
        .map(|(severity, lines)| Diagnostic {
            severity,
            code: lines.iter().rev().find_map(|line| code(line)),
            text: lines.join("\n"),
        })
        .collect()
}

/// The severity of a diagnostic's header line: `<path>:<line>:<column>:
/// <severity>: `, `None` for any other line.
fn header(line: &str) -> Option<&str> {
    let (place, severity) = ["error", "warning"].iter().find_map(|severity| {
        let at = line.find(&format!(": {severity}: "))?;
        Some((&line[..at], *severity))
    })?;
    let mut parts = place.rsplitn(3, ':');
    let column = parts.next()?;
    let row = parts.next()?;
    let path = parts.next()?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(column) && digits(row) && !path.is_empty()).then_some(severity)
}

/// The `[code]` a line ends with: a lint or diagnostic code is lower case
/// words joined by `-`.
fn code(line: &str) -> Option<&str> {
    let code = line.trim_end().strip_suffix(']')?;
    let code = &code[code.rfind('[')? + 1..];
    (!code.is_empty()
        && code
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
    .then_some(code)
}

/// `ljos` in `dir`, ended at the deadline: `None` when it was.
fn ljos(dir: &Path, args: &[&str]) -> Option<(bool, String)> {
    let log = dir.with_extension("log");
    // One handle for both streams: two would each keep their own offset
    // and write over each other.
    let out = fs::File::create(&log).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::null())
        .stderr(out.try_clone().unwrap())
        .stdout(out)
        .spawn()
        .expect("ljos runs");
    let start = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > DEADLINE {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(Duration::from_millis(10));
    };
    Some((
        status.success(),
        fs::read_to_string(&log).unwrap_or_default(),
    ))
}

fn write(dir: &Path, files: &[(String, String)]) {
    for (name, text) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

/// Qt's modules, which a file in Ljós's API does not import.
fn imports_qt(files: &[(String, String)]) -> Option<String> {
    files
        .iter()
        .filter(|(name, _)| name.ends_with(".qml") || name.ends_with(".ljos"))
        .flat_map(|(_, text)| text.lines())
        .flat_map(|line| line.split(';'))
        .map(str::trim)
        .find(|line| {
            line.strip_prefix("import ")
                .is_some_and(|module| module.trim_start().starts_with("Qt"))
        })
        .map(str::to_owned)
}

/// Whether `ljos check` says a file names a member its type lacks.
fn unknown_member(out: &str) -> bool {
    out.contains("[unknown-property]") || out.contains("[unknown-signal]")
}

/// Whether any of `files` has Ljós's syntax in it, which `--tsc` gives
/// TypeScript compiled away.
fn desugared(files: &[(String, String)]) -> bool {
    files.iter().any(|(name, text)| {
        name.ends_with(".lts")
            || ((name.ends_with(".qml")
                || name.ends_with(".ljos")
                || name.ends_with(".ts")
                || name.ends_with(".js"))
                && ljos_syntax::desugar(text).text != *text)
    })
}

/// Whether `ljos check --tsc` has a TypeScript to ask.
fn has_typescript() -> bool {
    std::env::var_os("LJOS_TSC").is_some_and(|v| !v.is_empty())
        || std::env::var_os("PATH").is_some_and(|path| {
            // As the checker finds it: `deno.exe` on Windows.
            let deno = format!("deno{}", std::env::consts::EXE_SUFFIX);
            std::env::split_paths(&path).any(|dir| dir.join(&deno).is_file())
        })
}

/// Why an example's label is not what it is: a `qml` block is Qt's QML,
/// shown only as a `qml before` on the porting page or for the migrate gap
/// `tests/docs_site.txt` names; a gap keeps a `qml` block, never an `ljos`
/// one.
fn mislabelled(project: &Project, pending: Option<&Pending>) -> Option<String> {
    let gap = pending.and_then(|p| p.gap.as_deref());
    match (project.qt, gap) {
        (true, None) if !project.before => Some(format!(
            "{} ({}): `qml` is Qt's QML, which a page shows only as a `qml before` on {PORTING} or for a migrate gap tests/docs_site.txt names; label an example in Ljós's dialect `ljos`",
            project.at, project.key
        )),
        (false, Some(gap)) => Some(format!(
            "{} ({}): tests/docs_site.txt keeps it in Qt's QML for gap {gap}, but it is labelled `ljos`; label it `qml`, or take it off the list once it is Ljós's dialect",
            project.at, project.key
        )),
        _ => None,
    }
}

/// What is wrong with one example, if anything.
fn verify(
    root: &Path,
    project: &Project,
    pending: Option<&Pending>,
    after: Option<&Vec<(String, String)>>,
) -> Vec<String> {
    let mut problems: Vec<String> = mislabelled(project, pending).into_iter().collect();
    let id = project.key.replace(['/', '#', '.'], "_");
    let dir = root.join(&id);
    // Qt's QML is a `.qml` file, its components too.
    let kept;
    let project = if project.qt {
        kept = Project {
            files: project
                .files
                .iter()
                .map(|(name, text)| {
                    let name = name
                        .strip_suffix(".ljos")
                        .map_or_else(|| name.clone(), |stem| format!("{stem}.qml"));
                    (name, text.clone())
                })
                .collect(),
            key: project.key.clone(),
            at: project.at.clone(),
            assets: project.assets.clone(),
            before: project.before,
            qt: project.qt,
            after: project.after.clone(),
        };
        &kept
    } else {
        project
    };
    write(&dir, &project.files);
    for name in &project.assets {
        fs::copy(site().join(FILES).join(name), dir.join(name)).unwrap();
    }
    let host_types = pending.is_some_and(|p| p.host_types);
    let shows_findings = pending.is_some_and(|p| p.shows_findings);
    let qt_tr = pending.is_some_and(|p| p.qt_tr);
    let checked = ljos(&dir, &["check", "."]);
    let accepted = matches!(&checked, Some((true, out)) if !out.contains(": error: "));
    // ljos.dev runs each example in the reader's colour scheme: a surface
    // filled the same in both leaves the text the scheme colours unreadable
    // in one. An example whose colour is its lesson says so with an
    // `ljos-allow`, which the reader sees beside it.
    if let Some((_, out)) = &checked
        && !project.before
        && !shows_findings
        && out.contains("[color-scheme-ignored]")
    {
        problems.push(format!(
            "{} ({}): a surface ignores the colour scheme; fill it from `palette` or branch on `Application.styleHints.colorScheme`:\n{out}",
            project.at, project.key
        ));
    }
    if accepted
        && !host_types
        && !shows_findings
        && !qt_tr
        && desugared(&project.files)
        && has_typescript()
    {
        match ljos(&dir, &["check", "--tsc", "."]) {
            Some((true, out)) if !out.contains("[TS") => {}
            Some((_, out)) => problems.push(format!(
                "{} ({}): TypeScript refuses what `ljos check` accepts:\n{out}",
                project.at, project.key
            )),
            None => problems.push(format!(
                "{} ({}): `ljos check --tsc` ran past {}s",
                project.at,
                project.key,
                DEADLINE.as_secs()
            )),
        }
    }
    match checked {
        None => problems.push(format!(
            "{} ({}): `ljos check` ran past {}s (see #394)",
            project.at,
            project.key,
            DEADLINE.as_secs()
        )),
        Some((passed, out)) if host_types || qt_tr => {
            let reasons: Vec<&str> = [(host_types, "host-types"), (qt_tr, "qt-tr")]
                .into_iter()
                .filter_map(|(on, name)| on.then_some(name))
                .collect();
            for why in stale_failing_reasons(&reasons, passed, &out) {
                problems.push(format!(
                    "{} ({}): listed as `{}`, but {why}; take it off tests/docs_site.txt or fix the block",
                    project.at,
                    project.key,
                    reasons.join(" "),
                ));
            }
            // A warning only, so the reasons let it through; the runtime
            // refuses the member all the same (see below). A program's
            // types are unknown to the checker, so their members are not
            // checked.
            if !host_types && unknown_member(&out) {
                problems.push(format!(
                    "{} ({}): `ljos check` finds a member the type does not have:\n{out}",
                    project.at, project.key
                ));
            }
        }
        Some((true, _)) if shows_findings => problems.push(format!(
            "{} ({}): listed as showing findings, but `ljos check` passes it",
            project.at, project.key
        )),
        Some((false, out)) if !shows_findings => problems.push(format!(
            "{} ({}): `ljos check` fails:\n{out}",
            project.at, project.key
        )),
        // Without Qt's table the checker only warns of a member a type of
        // Ljós's own lacks; with it, the same member is an error, and the
        // runtime refuses it under both. A warning here is that error seen
        // early, by the CI that builds without Qt's table.
        Some((true, out)) if !shows_findings && unknown_member(&out) => problems.push(format!(
            "{} ({}): `ljos check` finds a member the type does not have:\n{out}",
            project.at, project.key
        )),
        Some(_) => {}
    }
    if !project.before {
        let qt = imports_qt(&project.files);
        let lowers = match ljos(&dir, &["migrate", "."]) {
            Some((_, out)) => (!out.contains(" 0 lowered,")).then_some(out),
            None => Some("`ljos migrate` ran past the deadline".to_owned()),
        };
        let dialect = qt.is_none() && lowers.is_none();
        // A label that is wrong is said once, by `mislabelled`.
        match (project.qt, pending.and_then(|p| p.gap.as_deref()), dialect) {
            (true, Some(gap), true) => problems.push(format!(
                "{} ({}): now in Ljós's API; label it `ljos` and take it off tests/docs_site.txt (gap {gap})",
                project.at, project.key
            )),
            (false, None, false) => problems.push(format!(
                "{} ({}): not in Ljós's API: {}; write it as `ljos migrate --write` does, or label it `qml` and list the migrate gap in tests/docs_site.txt",
                project.at,
                project.key,
                qt.map(|line| format!("`{line}`"))
                    .or(lowers)
                    .unwrap_or_default()
            )),
            _ => {}
        }
    }
    if let Some(after) = after {
        let moved = root.join(format!("{id}_migrated"));
        write(&moved, &project.files);
        for name in &project.assets {
            fs::copy(site().join(FILES).join(name), moved.join(name)).unwrap();
        }
        let Some((true, out)) = ljos(&moved, &["migrate", "--write", "."]) else {
            problems.push(format!(
                "{} ({}): `ljos migrate --write` fails",
                project.at, project.key
            ));
            return problems;
        };
        // A lowered `.qml` file is renamed to `.ljos` (docs/DIALECT.md §4.23).
        let read = |name: &str| {
            fs::read_to_string(moved.join(name))
                .or_else(|_| {
                    let stem = name.strip_suffix(".qml").unwrap_or(name);
                    fs::read_to_string(moved.join(format!("{stem}.ljos")))
                })
                .unwrap_or_default()
        };
        let lowered: Vec<_> = after.iter().map(|(name, _)| read(name)).collect();
        let _ = ljos(&moved, &["fmt", "."]);
        let formatted: Vec<_> = after.iter().map(|(name, _)| read(name)).collect();
        let shown: Vec<_> = after.iter().map(|(_, text)| text.clone()).collect();
        if shown != lowered && shown != formatted {
            problems.push(format!(
                "{} ({}): the block after it is not what `ljos migrate --write` makes of it ({out}):\n{}",
                project.at,
                project.key,
                lowered.join("\n")
            ));
        }
    }
    problems
}

#[test]
fn every_example_says_what_it_is_and_passes_ljos_check_in_ljos_api() {
    let mut paths = Vec::new();
    pages(&site(), &mut paths);
    let mut all = Vec::new();
    for path in &paths {
        let page = path
            .strip_prefix(site())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if page.starts_with("harness/") {
            continue;
        }
        all.extend(blocks(&page, &fs::read_to_string(path).unwrap()));
    }
    let mut problems = Vec::new();
    let mut projects = projects(&all, &mut problems);

    // The harnesses are examples of their own: one snippet line, Ljós's API.
    let harnesses = site().join("harness");
    if harnesses.is_dir() {
        for entry in fs::read_dir(&harnesses).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = fs::read_to_string(&path).unwrap();
            let marks = text.lines().filter(|line| line.trim() == SNIPPET).count();
            if marks != 1 {
                problems.push(format!(
                    "docs/site/harness/{name}: {marks} `{SNIPPET}` lines; a harness has one"
                ));
            }
            projects.push(Project {
                key: format!("harness/{name}#0"),
                at: format!("docs/site/harness/{name}"),
                files: vec![(main(false).to_owned(), text)],
                assets: Vec::new(),
                before: false,
                qt: false,
                after: None,
            });
        }
    }

    let mut pending = pending();
    let known: BTreeSet<_> = projects.iter().map(|p| p.key.clone()).collect();
    for key in pending.keys() {
        if !known.contains(key) {
            problems.push(format!(
                "tests/docs_site.txt: `{}` is no example's root block",
                key.replace('#', " ")
            ));
        }
    }
    let afters = afters(&projects, &mut problems);

    let root = tempfile::tempdir().unwrap();
    let queue = Mutex::new(projects.iter());
    let found = Mutex::new(problems);
    let workers = thread::available_parallelism().map_or(4, |n| n.get().min(8));
    thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let Some(project) = queue.lock().unwrap().next() else {
                        break;
                    };
                    let mine = verify(
                        root.path(),
                        project,
                        pending.get(&project.key),
                        afters.get(&project.key),
                    );
                    found.lock().unwrap().extend(mine);
                }
            });
        }
    });
    pending.clear();
    let problems = found.into_inner().unwrap();
    assert!(
        problems.is_empty(),
        "{} problems with the docs/site examples:\n\n{}",
        problems.len(),
        problems.join("\n\n")
    );
}

/// The problems with one page of fences, as the docs test reads them.
fn page_problems(page: &str, text: &str) -> Vec<String> {
    let mut problems = Vec::new();
    let projects = projects(&blocks(page, text), &mut problems);
    afters(&projects, &mut problems);
    problems
}

#[test]
fn a_data_block_of_a_group_is_a_file_of_its_example() {
    let page = "```json file=rows.json group=g\n[]\n```\n\n\
        ```ljos group=g files=photo.jpg\nItem {}\n```\n";
    let mut problems = Vec::new();
    let projects = projects(&blocks("p.md", page), &mut problems);
    assert_eq!(problems, Vec::<String>::new());
    let [project] = &projects[..] else {
        panic!("one example, not {}", projects.len());
    };
    let names: Vec<_> = project
        .files
        .iter()
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["rows.json", "Main.ljos"]);
    assert_eq!(project.assets, ["photo.jpg"]);

    // A data block with no `file=` is not quietly shown as plain text.
    let unnamed = "```json group=g\n[]\n```\n\n```ljos group=g\nItem {}\n```\n";
    let problems = page_problems("p.md", unnamed);
    assert!(
        problems.iter().any(|p| p.contains("give it `file=`")),
        "{problems:#?}"
    );

    // `files=` anywhere but an example's root block is refused, not ignored.
    for misplaced in [
        "```json file=a.json group=g files=photo.jpg\n[]\n```\n\n```ljos group=g\nItem {}\n```\n",
        "```ljos file=Card.ljos group=g files=photo.jpg\nItem {}\n```\n\n```ljos group=g\nCard {}\n```\n",
        "```json files=photo.jpg\n[]\n```\n",
    ] {
        let problems = page_problems("p.md", misplaced);
        assert!(
            problems
                .iter()
                .any(|p| p.contains("`files=` goes on the root block")),
            "{misplaced}: {problems:#?}"
        );
    }

    // An asset named like a file the example shows would replace it.
    let shadowed = "```text file=photo.jpg group=g\nnot a picture\n```\n\n\
        ```ljos group=g files=photo.jpg\nItem {}\n```\n";
    let problems = page_problems("p.md", shadowed);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("a block of the example already is")),
        "{problems:#?}"
    );

    // A file named that docs/site/files does not have, or outside it.
    let missing = "```ljos files=nowhere.wav,../start/index.md\nItem {}\n```\n";
    let problems = page_problems("p.md", missing);
    assert!(
        problems.iter().any(|p| p.contains("does not have"))
            && problems.iter().any(|p| p.contains("is not a file name")),
        "{problems:#?}"
    );
}

#[test]
fn a_before_whose_after_is_no_examples_root_is_a_problem() {
    let file_of_a_group = "```qml before\nItem {}\n```\n\n\
        ```ljos group=g file=Card.ljos\nItem {}\n```\n\n\
        ```ljos group=g\nCard {}\n```\n";
    let problems = page_problems(PORTING, file_of_a_group);
    assert!(
        problems.iter().any(
            |p| p.starts_with(&format!("docs/site/{PORTING}:1 ({PORTING}#1)"))
                && p.contains(&format!("({PORTING}#2) is a file of a group"))
        ),
        "{problems:#?}"
    );

    let another_before =
        "```qml before\nItem {}\n```\n\n```qml before\nItem {}\n```\n\n```ljos\nItem {}\n```\n";
    let problems = page_problems(PORTING, another_before);
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with(&format!("docs/site/{PORTING}:1 "))
                && p.contains("is another `qml before`")),
        "{problems:#?}"
    );

    let grouped_before = "```qml before group=g\nItem {}\n```\n\n```ljos\nItem {}\n```\n";
    let problems = page_problems(PORTING, grouped_before);
    assert!(
        problems.iter().any(|p| p.starts_with(&format!(
            "docs/site/{PORTING}:1: a `qml before` in group `g`"
        ))),
        "{problems:#?}"
    );

    let compared = "```qml before\nItem {}\n```\n\n```ljos\nItem {}\n```\n";
    assert_eq!(page_problems(PORTING, compared), Vec::<String>::new());
}

#[test]
fn an_example_listed_with_two_reasons_may_fail_with_both() {
    let both = "Main.qml:3:5: error: `Counter` is not a type [unknown-type]\n\
        Main.qml:4:11: error: Qt's `qsTr` is written `t` [qt-tr]\n";
    assert!(stale_failing_reasons(&["host-types", "qt-tr"], false, both).is_empty());
    let one = "Main.qml:3:5: error: `Counter` is not a type [unknown-type]\n";
    let why = stale_failing_reasons(&["host-types", "qt-tr"], false, one);
    assert!(
        why.len() == 1 && why[0].contains("[qt-tr]"),
        "a reason that finds nothing is stale: {why:?}"
    );
    let stale = stale_failing_reasons(&["qt-tr"], false, both);
    assert!(stale.len() == 1 && stale[0].contains("[unknown-type]"));
}

#[test]
fn a_host_types_entry_is_stale_once_check_passes_or_fails_on_anything_else() {
    let unknown = "Main.qml:8:5: error: `Counter` is not a type of anything the file imports [unknown-type]\n\
        Main.qml:22:9: warning: `onClicked` on a `MouseArea` [focus-pointer-only]\n\
        1 files, 1 errors, 1 warnings\nljos: 1 errors\n";
    assert_eq!(stale_host_types(false, unknown), None);

    let passes = stale_host_types(true, "1 files, 0 errors, 0 warnings\n");
    assert!(passes.is_some_and(|why| why.contains("passes")));

    let other = format!(
        "{unknown}Main.qml:3:1: error: `wdth` is not a property of `Item` [unknown-property]\n"
    );
    let why = stale_host_types(false, &other).expect("another error makes it stale");
    assert!(
        why.contains("[unknown-property]") && !why.contains("[unknown-type]"),
        "{why}"
    );

    assert!(stale_host_types(false, "ljos: cannot read .\n").is_some());

    // A message that runs over lines has its code at the end of its last.
    let wrapped = "Main.qml:8:5: error: `Counter` is not a type of anything the file imports:\n\
        \x20 it imports Ljos.Ui, and the program registers its own types\n\
        \x20 in Rust [unknown-type]\n\
        1 files, 1 errors, 0 warnings\nljos: 1 errors\n";
    assert_eq!(stale_host_types(false, wrapped), None);

    // A second diagnostic of another code makes it stale, wrapped or not.
    let second = format!(
        "{wrapped}Main.qml:12:3: error: `wdth` is not a property\n\
        \x20 of `Item` [unknown-property]\n"
    );
    let why = stale_host_types(false, &second).expect("another code makes it stale");
    assert!(
        why.contains("[unknown-property]") && !why.contains("Counter"),
        "{why}"
    );

    // A warning's lines are its own, not the error's above it.
    let warned = "Main.qml:8:5: error: `Counter` is not a type [unknown-type]\n\
        Main.qml:9:5: warning: `MouseArea` is only for a pointer\n\
        \x20 [focus-pointer-only]\n";
    assert_eq!(stale_host_types(false, warned), None);

    // An error with no code at all is not the program's types either.
    assert!(stale_host_types(false, "Main.qml:1:1: error: cannot read it\n").is_some());
}

#[test]
fn a_qml_block_is_qt_and_an_ljos_block_is_the_dialect() {
    let examples = |page: &str, text: &str| {
        let mut problems = Vec::new();
        let projects = projects(&blocks(page, text), &mut problems);
        (projects, problems)
    };

    // A `qml` block that is neither a before nor listed for a gap is told
    // to say it is the dialect.
    let (projects, problems) = examples("p.md", "```qml\nItem {}\n```\n");
    assert_eq!(problems, Vec::<String>::new());
    let [project] = &projects[..] else {
        panic!("one example, not {}", projects.len());
    };
    assert!(project.qt);
    assert_eq!(project.files[0].0, "Main.qml");
    let why = mislabelled(project, None).expect("an unlisted `qml` block is mislabelled");
    assert!(
        why.contains("label an example in Ljós's dialect `ljos`"),
        "{why}"
    );

    // Listed for a gap, it is Qt's QML on purpose.
    let gap = Pending {
        gap: Some("imports".to_owned()),
        ..Pending::default()
    };
    assert_eq!(mislabelled(project, Some(&gap)), None);
    // A reason that is not a gap does not keep it in Qt's QML.
    let findings = Pending {
        shows_findings: true,
        ..Pending::default()
    };
    assert!(mislabelled(project, Some(&findings)).is_some());

    // An `ljos` block is saved as Main.ljos, and a gap never keeps one.
    let (projects, _) = examples("p.md", "```ljos\nItem {}\n```\n");
    let [project] = &projects[..] else {
        panic!("one example, not {}", projects.len());
    };
    assert!(!project.qt);
    assert_eq!(project.files[0].0, "Main.ljos");
    assert_eq!(mislabelled(project, None), None);
    assert_eq!(mislabelled(project, Some(&findings)), None);
    let why = mislabelled(project, Some(&gap)).expect("a gap keeps a `qml` block");
    assert!(why.contains("label it `qml`"), "{why}");

    // Both tags are numbered together, so relabelling one keeps the `<n>`
    // of tests/docs_site.txt.
    let (projects, _) = examples("p.md", "```ljos\nItem {}\n```\n\n```qml\nItem {}\n```\n");
    let keys: Vec<_> = projects.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["p.md#1", "p.md#2"]);

    // A before is Qt's QML, and what migrate makes of it is the dialect.
    let problems = page_problems(
        PORTING,
        "```ljos before\nItem {}\n```\n\n```ljos\nItem {}\n```\n",
    );
    assert!(
        problems.iter().any(|p| p.contains("label it `qml before`")),
        "{problems:#?}"
    );
    let problems = page_problems(
        PORTING,
        "```qml before\nItem {}\n```\n\n```qml\nItem {}\n```\n",
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("is `qml`; what `ljos migrate` makes")),
        "{problems:#?}"
    );

    // An example's files are all in one of the two.
    let mixed = "```qml file=Card.qml group=g\nItem {}\n```\n\n```ljos group=g\nCard {}\n```\n";
    let problems = page_problems("p.md", mixed);
    assert!(
        problems
            .iter()
            .any(|p| p.contains("is `ljos` at its root but this block is `qml`")),
        "{problems:#?}"
    );
}
