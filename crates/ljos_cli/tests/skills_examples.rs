//! The examples the skills in `skills/` teach from: an agent copies them,
//! so each must pass `ljos check`, and `ljos check --tsc` where there is a
//! TypeScript to ask (the `tsc` `LJOS_TSC` names, or `deno`), with nothing
//! said by TypeScript either.
//!
//! An example is the fenced blocks of one `SKILL.md` that share a `group=`,
//! each written to the file its `file=` names; a block without both is
//! prose, not an example.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

/// A check past this is ended and reported rather than waited for.
const DEADLINE: Duration = Duration::from_secs(60);

fn skills() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills")
}

/// Each example of `text`, by its group: the files it is made of.
fn examples(text: &str) -> BTreeMap<String, Vec<(String, String)>> {
    let mut out: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut lines = text.lines();
    while let Some(line) = lines.next() {
        let rest = line.trim_start();
        if !rest.starts_with("```") {
            continue;
        }
        let indent = line.len() - rest.len();
        let mut attrs = BTreeMap::new();
        for word in rest.trim_start_matches('`').split_whitespace().skip(1) {
            if let Some((key, value)) = word.split_once('=') {
                attrs.insert(key, value);
            }
        }
        let mut body = String::new();
        for line in lines.by_ref() {
            if line.trim_start().starts_with("```") {
                break;
            }
            let cut = line.len() - line.trim_start().len();
            body.push_str(&line[cut.min(indent)..]);
            body.push('\n');
        }
        if let (Some(file), Some(group)) = (attrs.get("file"), attrs.get("group")) {
            out.entry((*group).to_owned())
                .or_default()
                .push(((*file).to_owned(), body));
        }
    }
    out
}

/// `ljos` in `dir`, ended at the deadline: `None` when it was.
fn ljos(dir: &Path, args: &[&str]) -> Option<(bool, String)> {
    let log = dir.with_extension("log");
    // One handle for both streams, so they do not write over each other.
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

fn has_typescript() -> bool {
    std::env::var_os("LJOS_TSC").is_some_and(|v| !v.is_empty())
        || std::env::var_os("PATH").is_some_and(|path| {
            // As the checker finds it: `deno.exe` on Windows.
            let deno = format!("deno{}", std::env::consts::EXE_SUFFIX);
            std::env::split_paths(&path).any(|dir| dir.join(&deno).is_file())
        })
}

#[test]
fn every_example_in_a_skill_passes_ljos_check() {
    let root = tempfile::tempdir().unwrap();
    let args: &[&str] = if has_typescript() {
        &["check", "--tsc", "."]
    } else {
        &["check", "."]
    };
    let mut checked = 0;
    let mut problems = Vec::new();
    for entry in fs::read_dir(skills()).unwrap() {
        let skill = entry.unwrap().path();
        let Ok(text) = fs::read_to_string(skill.join("SKILL.md")) else {
            continue;
        };
        let name = skill.file_name().unwrap().to_string_lossy().into_owned();
        for (group, files) in examples(&text) {
            let dir = root.path().join(format!("{name}-{group}"));
            for (file, body) in &files {
                let path = dir.join(file);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, body).unwrap();
            }
            checked += 1;
            match ljos(&dir, args) {
                Some((true, out)) if !out.contains(": error: ") && !out.contains("[TS") => {}
                Some((_, out)) => problems.push(format!(
                    "skills/{name}/SKILL.md, group `{group}`: `ljos {}` fails:\n{out}",
                    args.join(" ")
                )),
                None => problems.push(format!(
                    "skills/{name}/SKILL.md, group `{group}`: `ljos {}` ran past {}s",
                    args.join(" "),
                    DEADLINE.as_secs()
                )),
            }
        }
    }
    assert!(checked > 0, "no skill has an example to check");
    assert!(problems.is_empty(), "{}", problems.join("\n\n"));
}

#[test]
fn an_example_is_the_blocks_of_one_group() {
    let text = "Prose.\n\n   ```qml file=Main.qml group=a\n   Item {}\n   ```\n\n\
        ```sh\nljos check .\n```\n\n```json file=x.json group=a\n{}\n```\n";
    let found = examples(text);
    assert_eq!(found.len(), 1);
    assert_eq!(
        found["a"],
        [
            ("Main.qml".to_owned(), "Item {}\n".to_owned()),
            ("x.json".to_owned(), "{}\n".to_owned())
        ]
    );
}
