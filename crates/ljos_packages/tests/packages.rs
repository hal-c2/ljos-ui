//! Packages read, installed, switched, rolled back and removed, as an
//! application does it.

use std::io::{Cursor, Write};
use std::path::Path;

use ljos_packages::{Error, Install, Package, Policy, SourceCompiler, Store, pack};

fn manifest(version: &str, extra: &str) -> String {
    format!(
        r#"{{"kind":"plugin","id":"org.example.hello","version":"{version}","ljos":">=0.0.0","entry":"main.js"{extra}}}"#
    )
}

fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn package(version: &str, extra: &str) -> Package {
    let m = manifest(version, extra);
    let bytes = zip_of(&[("manifest.json", m.as_bytes()), ("main.js", b"1")]);
    Package::from_bytes(bytes, Some("ljplug"), &Policy::new()).unwrap()
}

fn refused(entries: &[(&str, &[u8])]) -> Error {
    Package::from_bytes(zip_of(entries), None, &Policy::new()).unwrap_err()
}

#[test]
fn installs_switch_and_keep_one_step_back() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::new(root.path());
    let how = Install::default();
    store.install(&package("1.0.0", ""), how).unwrap();
    store.install(&package("1.1.0", ""), how).unwrap();
    let third = store.install(&package("1.2.0", ""), how).unwrap();
    assert_eq!(third.previous, Some(semver::Version::new(1, 1, 0)));
    let id = root.path().join("plugin/org.example.hello");
    assert!(!id.join("1.0.0").exists());
    assert!(id.join("1.1.0/main.js").is_file());
    assert_eq!(third.entry(), id.join("1.2.0/main.js"));

    let back = store.rollback("plugin", "org.example.hello").unwrap();
    assert_eq!(back.manifest.version, semver::Version::new(1, 1, 0));
    assert!(!id.join("1.2.0").exists());
    assert!(matches!(
        store.rollback("plugin", "org.example.hello"),
        Err(Error::NoPrevious { .. })
    ));

    let listed = store.list().unwrap();
    assert_eq!(listed.len(), 1);
    let removed = store.remove("plugin", "org.example.hello").unwrap();
    assert!(removed.leftover.is_none(), "{removed:?}");
    assert!(!id.exists());
    assert!(store.list().unwrap().is_empty());
    // Nothing of the scratch names stays behind.
    let left: Vec<_> = std::fs::read_dir(root.path().join("plugin"))
        .unwrap()
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn the_same_or_an_older_version_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::new(root.path());
    store
        .install(&package("1.1.0", ""), Install::default())
        .unwrap();
    assert!(matches!(
        store.install(&package("1.1.0", ""), Install::default()),
        Err(Error::AlreadyInstalled { .. })
    ));
    assert!(matches!(
        store.install(&package("1.0.0", ""), Install::default()),
        Err(Error::Older { .. })
    ));
    let down = Install {
        allow_downgrade: true,
        ..Install::default()
    };
    let installed = store.install(&package("1.0.0", ""), down).unwrap();
    assert_eq!(installed.previous, Some(semver::Version::new(1, 1, 0)));
}

#[test]
fn permissions_are_granted_once_and_asked_again_for_more() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::new(root.path());
    let asks = r#","permissions":{"files":{"documents":"read"},"network":["api.example.org"]}"#;
    let first = package("1.0.0", asks);
    assert!(matches!(
        store.install(&first, Install::default()),
        Err(Error::NeedsConsent { .. })
    ));
    assert!(!root.path().join("plugin").exists());
    let yes = Install {
        consent: true,
        ..Install::default()
    };
    store.install(&first, yes).unwrap();

    let same = package("1.1.0", r#","permissions":{"network":["api.example.org"]}"#);
    assert!(store.to_grant(&same).unwrap().is_empty());
    store.install(&same, Install::default()).unwrap();
    // What it runs with is what it asks for now, not all it was granted.
    let allowed = store.allowed("plugin", "org.example.hello").unwrap();
    assert!(allowed.files.is_empty());
    assert_eq!(allowed.network, ["api.example.org"]);

    let more = package("1.2.0", r#","permissions":{"files":{"documents":"write"}}"#);
    let Err(Error::NeedsConsent { missing, .. }) = store.install(&more, Install::default()) else {
        panic!("an update that asks for more is asked again");
    };
    assert_eq!(missing.describe(), ["writes the files in documents"]);
}

#[test]
fn entries_that_could_harm_are_refused() {
    let m = manifest("1.0.0", "");
    let m = m.as_bytes();
    let with =
        |name: &'static str| refused(&[("manifest.json", m), ("main.js", b"1"), (name, b"x")]);
    assert!(matches!(with("../x"), Error::BadName { .. }));
    assert!(matches!(with("/x"), Error::BadName { .. }));
    assert!(matches!(with("C:/x"), Error::BadName { .. }));
    assert!(matches!(with("a\\x"), Error::BadName { .. }));
    assert!(matches!(with("MAIN.JS"), Error::CaseClash { .. }));
    assert!(matches!(with("main.js/inner"), Error::FileFolder { .. }));
    assert!(matches!(with("libx.so"), Error::Native { .. }));
    assert!(matches!(
        refused(&[("manifest.json", m), ("main.js", b"\x7fELF\x02")]),
        Error::Native { .. }
    ));
    assert!(matches!(refused(&[("main.js", b"1")]), Error::NoManifest));

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("manifest.json", options).unwrap();
    zip.write_all(m).unwrap();
    zip.add_symlink("main.js", "/etc/hostname", options)
        .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(matches!(
        Package::from_bytes(bytes, None, &Policy::new()),
        Err(Error::Link { .. })
    ));
}

#[test]
fn caps_count_what_entries_inflate_to() {
    let m = manifest("1.0.0", "");
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("manifest.json", deflated).unwrap();
    zip.write_all(m.as_bytes()).unwrap();
    zip.start_file("main.js", deflated).unwrap();
    zip.write_all(&vec![b'a'; 1 << 20]).unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(bytes.len() < 1 << 16);
    let mut policy = Policy::new();
    policy.max_unpacked_bytes = 1 << 19;
    assert!(matches!(
        Package::from_bytes(bytes.clone(), None, &policy),
        Err(Error::TooBig { .. })
    ));
    assert!(matches!(
        Package::from_bytes(bytes, None, &Policy::new().max_entries(1)),
        Err(Error::TooMany { limit: 1 })
    ));
}

#[test]
fn extensions_map_to_kinds() {
    let m = manifest("1.0.0", "");
    let bytes = zip_of(&[("manifest.json", m.as_bytes()), ("main.js", b"1")]);
    let policy = Policy::new()
        .kind("shell", ".ljshell")
        .kind("plugin", "ljplug");
    assert!(Package::from_bytes(bytes.clone(), Some("ljplug"), &policy).is_ok());
    assert!(matches!(
        Package::from_bytes(bytes.clone(), Some("ljshell"), &policy),
        Err(Error::KindMismatch { .. })
    ));
    assert!(matches!(
        Package::from_bytes(bytes, Some("zip"), &policy),
        Err(Error::Extension { .. })
    ));
}

struct Fails;
impl SourceCompiler for Fails {
    fn compile(&self, _: &Path, _: &ljos_packages::Manifest) -> Result<String, String> {
        Err("expected }".into())
    }
}

#[test]
fn source_needs_a_compiler_that_takes_it() {
    let root = tempfile::tempdir().unwrap();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("manifest.json"),
        r#"{"kind":"shell","id":"s","version":"1.0.0","ljos":">=0.0.0","entry":"Main.ljos"}"#,
    )
    .unwrap();
    std::fs::write(dir.path().join("Main.ljos"), "Item {").unwrap();
    let package = Package::from_bytes(pack(dir.path()).unwrap(), None, &Policy::new()).unwrap();
    let store = Store::new(root.path().join("store"));
    assert!(matches!(
        store.install(&package, Install::default()),
        Err(Error::Source { .. })
    ));
    let how = Install {
        compiler: Some(&Fails),
        ..Install::default()
    };
    assert!(matches!(
        store.install(&package, how),
        Err(Error::Compile(_))
    ));
    assert!(!root.path().join("store").exists());
}

#[test]
fn a_name_given_twice_is_refused() {
    let m = manifest("1.0.0", "");
    let mut bytes = zip_of(&[
        ("manifest.json", m.as_bytes()),
        ("main.js", b"1"),
        ("main.jt", b"2"),
    ]);
    // The second name made the first, in its local header and in the
    // central directory both: a reader keeps one, so it was never checked.
    let (from, to) = (b"main.jt", b"main.js");
    let mut at = 0;
    while let Some(i) = bytes[at..].windows(from.len()).position(|w| w == from) {
        bytes[at + i..at + i + to.len()].copy_from_slice(to);
        at += i + to.len();
    }
    assert!(matches!(
        Package::from_bytes(bytes, None, &Policy::new()),
        Err(Error::Zip(_))
    ));
}

#[test]
fn folders_a_path_implies_clash_like_the_names_given() {
    let m = manifest("1.0.0", "");
    let m = m.as_bytes();
    let with = |a: &'static str, b: &'static str| {
        Package::from_bytes(
            zip_of(&[
                ("manifest.json", m),
                ("main.js", b"1"),
                (a, b"x"),
                (b, b"y"),
            ]),
            None,
            &Policy::new(),
        )
    };
    assert!(matches!(with("A", "a/b.txt"), Err(Error::CaseClash { .. })));
    assert!(matches!(with("a/x", "A/y"), Err(Error::CaseClash { .. })));
    assert!(with("a/x", "a/y").is_ok());
}

#[test]
fn a_manifest_is_capped_by_what_it_inflates_to() {
    let padded = format!("{}{}", manifest("1.0.0", ""), " ".repeat(70_000));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let deflated = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("manifest.json", deflated).unwrap();
    zip.write_all(padded.as_bytes()).unwrap();
    zip.start_file("main.js", deflated).unwrap();
    zip.write_all(b"1").unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    assert!(matches!(
        Package::from_bytes(bytes, None, &Policy::new()),
        Err(Error::ManifestTooBig { .. })
    ));
}

#[test]
fn a_file_opens_with_no_cap_on_its_size() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("hello.ljplug");
    let m = manifest("1.0.0", "");
    std::fs::write(
        &file,
        zip_of(&[("manifest.json", m.as_bytes()), ("main.js", b"1")]),
    )
    .unwrap();
    let opened = Package::open(&file, &Policy::new().max_bytes(u64::MAX)).unwrap();
    assert_eq!(opened.manifest().version, semver::Version::new(1, 0, 0));
}

#[test]
fn a_rollback_to_a_damaged_version_keeps_the_current_one() {
    let root = tempfile::tempdir().unwrap();
    let store = Store::new(root.path());
    store
        .install(&package("1.0.0", ""), Install::default())
        .unwrap();
    store
        .install(&package("1.1.0", ""), Install::default())
        .unwrap();
    let id = root.path().join("plugin/org.example.hello");
    std::fs::write(id.join("1.0.0/manifest.json"), "{").unwrap();
    assert!(matches!(
        store.rollback("plugin", "org.example.hello"),
        Err(Error::Damaged { .. })
    ));
    let current = store.get("plugin", "org.example.hello").unwrap().unwrap();
    assert_eq!(current.manifest.version, semver::Version::new(1, 1, 0));
    assert!(id.join("1.1.0/main.js").is_file());
}

#[cfg(unix)]
#[test]
fn a_removal_that_leaves_files_behind_says_so() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let store = Store::new(root.path());
    let m = manifest("1.0.0", "");
    let bytes = zip_of(&[
        ("manifest.json", m.as_bytes()),
        ("main.js", b"1"),
        ("sub/x.js", b"2"),
    ]);
    let package = Package::from_bytes(bytes, None, &Policy::new()).unwrap();
    store.install(&package, Install::default()).unwrap();
    let plugins = root.path().join("plugin");
    let sub = plugins.join("org.example.hello/1.0.0/sub");
    let lock = |dir: &Path, mode| {
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    lock(&sub, 0o555);
    // One who may write anywhere is not stopped by a folder's mode.
    if std::fs::write(sub.join("probe"), b"").is_ok() {
        lock(&sub, 0o755);
        return;
    }
    let removed = store.remove("plugin", "org.example.hello").unwrap();
    assert!(removed.leftover.is_some());
    // The package is gone as the store sees it; what is left is aside.
    assert!(store.get("plugin", "org.example.hello").unwrap().is_none());
    assert!(store.list().unwrap().is_empty());
    for left in std::fs::read_dir(&plugins).unwrap() {
        let sub = left.unwrap().path().join("1.0.0/sub");
        let _ = std::fs::set_permissions(sub, std::fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn a_refused_folder_is_quoted_with_its_escapes() {
    let asks = r#","permissions":{"files":{"a\u001b[2Jb\nc":"read"}}"#;
    let m = manifest("1.0.0", asks);
    let said = refused(&[("manifest.json", m.as_bytes()), ("main.js", b"1")]).to_string();
    assert!(!said.contains('\u{1b}') && !said.contains('\n'), "{said}");
    assert!(said.contains(r"\u{1b}[2Jb\nc"), "{said}");
}
