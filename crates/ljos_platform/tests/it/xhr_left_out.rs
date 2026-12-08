//! An XMLHttpRequest a build without the network client cannot send says
//! why in the program's log: its `onerror` gets no text, and the fix is
//! the developer's (`--with network`, docs/research/14-tree-shaking.md
//! S5). A program offline by design fails as quietly as Qt's does.

use std::sync::Arc;

use ljos_engine::{Engine, LogLevel, ObjectId};
use ljos_platform::{Fetcher, NetworkLeftOut, NoNetwork, Platform};

fn load(e: &Engine, source: &str) -> ObjectId {
    use ljos_compiler::{Project, compile_file};
    let mut project = Project::new(ljos_front::QtTypeOracle);
    project.add("Main", source);
    let c = compile_file(&project, "Main").unwrap_or_else(|d| panic!("{d:?}"));
    assert!(!c.has_errors(), "{:?}", c.diagnostics);
    let mut files = ljos_engine::MapSource::new();
    files.insert("Main", c.file);
    e.set_component_source(files);
    e.create_from_url("Main", None, Vec::new())
        .unwrap_or_else(|err| panic!("Main.qml: {err}"))
}

/// What a program that sends one request, waiting for it or not, logs
/// from the platform, and how many of its requests failed.
fn sent(fetcher: impl Fetcher + 'static, wait: bool) -> (Vec<String>, i32) {
    let e = Engine::new();
    ljos_quick::register(&e);
    let platform = Platform::of(&e);
    platform.set_fetcher(Arc::new(fetcher));
    let root = load(
        &e,
        &format!(
            "import QtQuick\n\
             Item {{\n\
             \x20   property int failed\n\
             \x20   Component.onCompleted: {{\n\
             \x20       const request = new XMLHttpRequest()\n\
             \x20       request.onerror = () => failed += 1\n\
             \x20       request.open(\"GET\", \"https\" + \"://x.test/a\", {})\n\
             \x20       try {{ request.send() }} catch (error) {{ failed += 1 }}\n\
             \x20   }}\n\
             }}\n",
            !wait
        ),
    );
    platform.finish(&e);
    let logged = e
        .take_log()
        .into_iter()
        .filter(|entry| entry.category == "ljos.platform" && entry.level == LogLevel::Warning)
        .map(|entry| entry.message)
        .collect();
    let failed = e.read_by_name(root, "failed").to_number() as i32;
    (logged, failed)
}

#[test]
fn a_request_a_build_left_the_client_out_of_says_how_to_build_it_in() {
    for wait in [false, true] {
        let (logged, failed) = sent(NetworkLeftOut, wait);
        assert!(failed >= 1, "wait {wait}: the request failed");
        assert_eq!(logged.len(), 1, "wait {wait}: {logged:?}");
        for part in ["XMLHttpRequest", "https://x.test/", "--with network"] {
            assert!(
                logged[0].contains(part),
                "wait {wait}: {part:?} in {logged:?}"
            );
        }
    }
}

#[test]
fn a_request_a_program_offline_by_design_sends_fails_quietly() {
    for wait in [false, true] {
        let (logged, failed) = sent(NoNetwork, wait);
        assert!(failed >= 1, "wait {wait}: the request failed");
        assert!(logged.is_empty(), "wait {wait}: {logged:?}");
    }
}
