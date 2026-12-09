//! The pages of docs/site that repeat what the program says of itself:
//! install.md's `ljos --help` transcript, and mcp.md's tables of the tools
//! the two MCP servers offer. Each is held to the program, so a page cannot
//! name a command or a tool that is not there, or miss one that is.

use std::{collections::BTreeSet, fs, path::Path, process::Command, sync::Arc};

use ljos_mcp_author::{AuthorServer, Project, StubFrontEnd};
use ljos_mcp_core::McpSurface;

fn page(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/site")
        .join(name);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The body of the first fence tagged `tag` after the line `after`.
fn fence_after(text: &str, after: &str, tag: &str) -> String {
    let mut lines = text.lines().skip_while(|l| l.trim() != after);
    assert!(lines.next().is_some(), "no line `{after}`");
    let open = format!("```{tag}");
    let mut lines = lines.skip_while(|l| l.trim() != open);
    assert!(lines.next().is_some(), "no `{open}` fence after `{after}`");
    let body: Vec<&str> = lines.take_while(|l| l.trim() != "```").collect();
    body.join("\n")
}

// `bench` is a Linux command, so the transcript is the one Linux prints.
#[cfg(target_os = "linux")]
#[test]
fn install_shows_ljos_help_as_ljos_prints_it() {
    let out = Command::new(env!("CARGO_BIN_EXE_ljos"))
        .arg("--help")
        // clap wraps at 100 columns unless told otherwise.
        .env_remove("COLUMNS")
        .output()
        .expect("ljos runs");
    assert!(out.status.success());
    let printed = String::from_utf8(out.stdout).unwrap();
    let shown = fence_after(&page("start/install.md"), "ljos --help", "text");
    assert_eq!(
        shown.trim_end(),
        printed.trim_end(),
        "docs/site/start/install.md's `ljos --help` transcript is not what `ljos --help` prints: \
         paste the output of `ljos --help` there"
    );
}

/// The tool names in the first column of the table under `heading`.
fn tools_listed(text: &str, heading: &str) -> BTreeSet<String> {
    let mut lines = text.lines().skip_while(|l| l.trim() != heading);
    assert!(lines.next().is_some(), "no heading `{heading}`");
    let mut names = BTreeSet::new();
    for line in lines.take_while(|l| !l.starts_with('#')) {
        let Some(row) = line.trim().strip_prefix('|') else {
            continue;
        };
        let first = row.split('|').next().unwrap_or_default();
        // A cell names one tool or several, each in backticks.
        names.extend(first.split('`').skip(1).step_by(2).map(str::to_owned));
    }
    // The header and its rule name none.
    names
}

fn compare(heading: &str, listed: &BTreeSet<String>, defined: &BTreeSet<String>) -> Vec<String> {
    let mut wrong = Vec::new();
    for name in listed.difference(defined) {
        wrong.push(format!(
            "{heading}: `{name}` is listed, but no server defines it"
        ));
    }
    for name in defined.difference(listed) {
        wrong.push(format!("{heading}: `{name}` is defined, but not listed"));
    }
    wrong
}

#[test]
fn mcp_lists_exactly_the_tools_each_server_defines() {
    let text = page("start/mcp.md");
    let dir = tempfile::tempdir().unwrap();
    let author = AuthorServer::new(Project::open(dir.path()).unwrap(), Arc::new(StubFrontEnd));
    let authoring: BTreeSet<String> = author
        .tools()
        .all()
        .map(|def| def.name.to_string())
        .collect();
    let inspector: BTreeSet<String> = ljos_dev::mcp::TOOLS.iter().map(|t| t.to_string()).collect();

    let mut wrong = compare(
        "### Authoring tools",
        &tools_listed(&text, "### Authoring tools"),
        &authoring,
    );
    wrong.extend(compare(
        "### Live inspector tools",
        &tools_listed(&text, "### Live inspector tools"),
        &inspector,
    ));
    // The prose names inspector tools too (`app_reload` under `mutate`).
    let named: BTreeSet<&str> = text
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|word| {
            word.starts_with("app_") && word.bytes().all(|b| b == b'_' || b.is_ascii_lowercase())
        })
        .collect();
    for name in named {
        if !inspector.contains(name) {
            wrong.push(format!(
                "`{name}` is named, but the inspector does not define it"
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "docs/site/start/mcp.md does not list the tools the servers define:\n{}",
        wrong.join("\n")
    );
}
