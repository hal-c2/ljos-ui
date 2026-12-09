//! Packages a scenario gives the author (features/packages/): a zip of a
//! directory of the project, as `ljos package pack` would make it, or
//! with one entry more that no packer would write, for the installer to
//! refuse.

use std::io::{Cursor, Write};
use std::path::Path;

use cucumber::given;

use crate::world::LjosWorld;

use super::StepResult;

#[given(regex = r#"^the package "([^"]+)" made of the directory "([^"]+)"$"#)]
fn package_of(w: &mut LjosWorld, name: String, dir: String) -> StepResult {
    give_package(w, &name, &dir, Extra::None)
}

// An entry beside the directory's files, its name written as the scenario
// gives it, `../outside.txt` too.
#[given(
    regex = r#"^the package "([^"]+)" made of the directory "([^"]+)" and the entry "([^"]+)"$"#
)]
fn package_with_entry(w: &mut LjosWorld, name: String, dir: String, entry: String) -> StepResult {
    give_package(w, &name, &dir, Extra::Entry(&entry))
}

#[given(
    regex = r#"^the package "([^"]+)" made of the directory "([^"]+)" and the link "([^"]+)" to "([^"]+)"$"#
)]
fn package_with_link(
    w: &mut LjosWorld,
    name: String,
    dir: String,
    link: String,
    target: String,
) -> StepResult {
    give_package(w, &name, &dir, Extra::Link(&link, &target))
}

enum Extra<'a> {
    None,
    Entry(&'a str),
    Link(&'a str, &'a str),
}

fn give_package(w: &mut LjosWorld, name: &str, dir: &str, extra: Extra<'_>) -> StepResult {
    let (author, files) = w.author();
    // The directory as it is now: a later step that gives one of its files
    // again changes the next package, not this one.
    let root = author.project_path(files, dir)?;
    let mut found = Vec::new();
    walk(&root, "", &mut found)?;
    found.sort();
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o644);
    let failed = |e: zip::result::ZipError| format!("cannot zip {dir:?}: {e}");
    for rel in found {
        let bytes = std::fs::read(root.join(&rel)).map_err(|e| format!("{rel}: {e}"))?;
        zip.start_file(rel.as_str(), options).map_err(failed)?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    match extra {
        Extra::None => {}
        Extra::Entry(entry) => {
            zip.start_file(entry, options).map_err(failed)?;
            zip.write_all(b"x\n").map_err(|e| e.to_string())?;
        }
        Extra::Link(link, target) => {
            zip.add_symlink(link, target, options).map_err(failed)?;
        }
    }
    let bytes = zip.finish().map_err(failed)?.into_inner();
    author.give(name, &bytes);
    Ok(())
}

fn walk(dir: &Path, prefix: &str, found: &mut Vec<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}{name}");
        if entry.file_type().map_err(|e| e.to_string())?.is_dir() {
            walk(&entry.path(), &format!("{rel}/"), found)?;
        } else {
            found.push(rel);
        }
    }
    Ok(())
}
