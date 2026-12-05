//! `ljos check --reaches`: the modules a build of a directory reaches from
//! its root, as `reaches QtQuick, QtQuick.Controls`
//! (docs/research/14-tree-shaking.md §4). `mise run bundle` builds in the
//! opt-in crates these name and no others: a module only a file nothing
//! reaches imports is not built in.

use std::collections::BTreeSet;

use anyhow::{Context as _, bail};
use ljos::build::Options;
use ljos_engine::ComponentSource as _;
use ljos_ir::ImportSource;

use super::Check;
use crate::stdout::outln;

pub fn run(check: &Check) -> anyhow::Result<()> {
    let [dir] = check.dirs.as_slice() else {
        bail!("--reaches takes one directory, the program's");
    };
    if !dir.is_dir() {
        bail!("{} is not a directory", dir.display());
    }
    let source = ljos::dev::compile(dir, None, ljos::dev::OnError::Fail)
        .with_context(|| format!("{} does not compile", dir.display()))?;
    let mut options = Options::new()
        .without_sources()
        .with_root(check.root.as_str());
    for pattern in &check.keep {
        options = options.keeping(pattern.as_str());
    }
    let reach = options.reach(&source, &[dir.as_path()], &ljos_front::QtTypeOracle);
    // The modules whose types are reached, and those the files reached
    // import: an import whose types the pass does not see named (a
    // module read only from a script) is still the program's to build in.
    let mut modules: BTreeSet<String> = reach.modules.keys().cloned().collect();
    for key in source.keys() {
        let Some(file) = source.load(key) else {
            continue;
        };
        if !reach.files.contains(&file.dialect.file_name(key)) {
            continue;
        }
        for import in &file.imports {
            if let ImportSource::Module(uri) = &import.source
                && !import.in_project
            {
                modules.insert(uri.clone());
            }
        }
    }
    let modules: Vec<String> = modules.into_iter().collect();
    outln!("reaches {}", modules.join(", "));
    Ok(())
}
