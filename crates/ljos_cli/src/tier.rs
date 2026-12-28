//! The size tier of an application (docs/research/17-size-tiers.md §6): the
//! `tier` its manifest sets, and what of a file needs the JavaScript
//! engine, which some tiers do not have.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow, bail};
use clap::builder::{PossibleValuesParser, TypedValueParser};
use ljos_compiler::tier::{NeedsEngine, Tier};

/// Reads a `--tier`: a name that is none of the tiers' is refused with
/// those that are.
pub fn parser() -> impl TypedValueParser<Value = Tier> {
    PossibleValuesParser::new(Tier::ALL.map(Tier::name))
        .map(|name| name.parse().expect("only a tier's name is let through"))
}

/// The manifest of the application in `dir`: the nearest `Cargo.toml` from
/// `dir` up, as Cargo finds the package of a directory.
pub fn manifest_of(dir: &Path) -> Option<PathBuf> {
    let dir = dir.canonicalize().unwrap_or_else(|_| dir.to_owned());
    dir.ancestors()
        .map(|dir| dir.join("Cargo.toml"))
        .find(|manifest| manifest.is_file())
}

/// The tier an application's `manifest` sets: `tier` under
/// `[package.metadata.ljos]`. `app` where there is no manifest or it names
/// no tier.
pub fn set_by(manifest: Option<&Path>) -> anyhow::Result<Tier> {
    let Some(manifest) = manifest else {
        return Ok(Tier::default());
    };
    let shown = manifest.display();
    let text = std::fs::read_to_string(manifest).with_context(|| format!("cannot read {shown}"))?;
    of_manifest(&text).with_context(|| format!("{shown}"))
}

/// The tier of the application in `dir`.
pub fn of_project(dir: &Path) -> anyhow::Result<Tier> {
    set_by(manifest_of(dir).as_deref())
}

fn of_manifest(text: &str) -> anyhow::Result<Tier> {
    // The parser's own report quotes the line, which may hold what is not
    // for a log: a manifest can be a link out of the project.
    let manifest: toml::Table = text.parse().map_err(|e: toml::de::Error| {
        let start = e.span().map_or(0, |span| span.start);
        let before = &text[..text.floor_char_boundary(start)];
        let line = before.matches('\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
        anyhow!("line {line}, column {column}: {}", e.message())
    })?;
    let tier = ["package", "metadata", "ljos"]
        .into_iter()
        .try_fold(&manifest, |table, key| table.get(key)?.as_table())
        .and_then(|ljos| ljos.get("tier"));
    match tier {
        None => Ok(Tier::default()),
        Some(toml::Value::String(name)) => name.parse().context("[package.metadata.ljos] tier"),
        Some(_) => bail!("[package.metadata.ljos] tier is one of the tiers' names, a string"),
    }
}

/// What of `file` a run without the JavaScript engine refuses, by the rule
/// it refuses it by (`Engine::refuse_scripts`): neither tier 0, tier 1 nor
/// the code of `generated` runs the expression, and an imported script
/// needs the engine.
pub fn needs_engine(
    file: &ljos_ir::CompiledFile,
    generated: &ljos_aot::Generated,
) -> Vec<NeedsEngine> {
    let lowered = ljos_engine::lowered(file);
    let tiers = ljos_compiler::tier1::analyze(file);
    let mut needs = Vec::new();
    for (i, (outcome, expr)) in generated.outcomes.iter().zip(&file.exprs).enumerate() {
        let ljos_aot::Outcome::Refused(why) = outcome else {
            continue;
        };
        if lowered.get(i).copied().unwrap_or(false) {
            continue;
        }
        needs.push(NeedsEngine::Expression {
            kind: expr.kind,
            span: expr.span,
            // A program tier 1 has that a load still cannot run says so.
            tier1: match tiers.get(i) {
                Some(ljos_compiler::tier1::Outcome::Tier2(reason)) => reason.to_string(),
                _ => "its program does not run".to_owned(),
            },
            ahead: why.to_string(),
        });
    }
    // A script compiled whole runs as the file's code calls it. One
    // imported two ways is listed once a spelling, and is one script.
    let mut named_once = std::collections::HashSet::new();
    needs.extend(
        file.scripts
            .iter()
            .filter(|script| !generated.scripts.contains(&script.key))
            .filter(|script| named_once.insert(script.key.as_str()))
            .map(|script| NeedsEngine::Script {
                path: if script.path.is_empty() {
                    script.key.clone()
                } else {
                    script.path.clone()
                },
            }),
    );
    needs
}

/// What of `file` would be compiled ahead of time, as the build of an
/// application generates it.
pub fn generate(file: &ljos_ir::CompiledFile) -> ljos_aot::Generated {
    ljos_compiler::aot::generate(file, &ljos_front::QtTypeOracle, "::ljos::aot")
}

#[cfg(test)]
mod tests {
    use ljos_compiler::tier::Tier;

    use super::{of_manifest, of_project};

    #[test]
    fn a_manifest_that_names_no_tier_is_an_app() {
        for text in [
            "",
            "[package]\nname = \"counter\"\n",
            "[workspace]\nmembers = []\n",
            "[package.metadata.ljos.android]\npermissions = []\n",
        ] {
            assert_eq!(of_manifest(text).expect(text), Tier::App, "{text}");
        }
    }

    #[test]
    fn a_manifest_names_its_tier_and_a_wrong_one_is_refused_with_those_there_are() {
        for tier in Tier::ALL {
            let text = format!("[package.metadata.ljos]\ntier = \"{tier}\"\n");
            assert_eq!(of_manifest(&text).expect("a tier"), tier);
        }
        let error = of_manifest("[package.metadata.ljos]\ntier = \"tiny\"\n").unwrap_err();
        assert_eq!(
            format!("{error:#}"),
            "[package.metadata.ljos] tier: \"tiny\" is no size tier: one of device, panel, \
             compact, app, full"
        );
        assert!(of_manifest("[package.metadata.ljos]\ntier = 1\n").is_err());
        assert!(of_manifest("tier = ").is_err());
    }

    #[test]
    fn a_manifest_that_does_not_parse_is_named_by_the_place_and_not_quoted() {
        for (broken, place) in [
            ("token = hunter2\n", "line 2, column 9"),
            ("\"ljós\" = hunter2\n", "line 2, column 10"),
            ("token = \"hunter2\n", "line 2, "),
            ("token = \"hunter2\" hunter2\n", "line 2, "),
            ("a = 1\na = \"hunter2\"\n", "line 3, column 1"),
        ] {
            let error = of_manifest(&format!("[package]\n{broken}")).unwrap_err();
            let said = format!("{error:#} {error:?}");
            assert!(said.contains(place), "{broken}: {said}");
            assert!(!said.contains("hunter2"), "{broken}: {said}");
        }
    }

    /// As Cargo reads a command run below a package, and the nearest one
    /// only: a package in a package is not the other's.
    #[test]
    fn the_nearest_manifest_from_the_directory_up_is_the_applications() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let write = |name: &str, text: &str| {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().expect("a parent")).expect("its directory");
            std::fs::write(path, text).expect("written");
        };
        write("Cargo.toml", "[package.metadata.ljos]\ntier = \"device\"\n");
        write("ui/Main.ljos", "Item {}\n");
        write("tool/Cargo.toml", "[package]\nname = \"tool\"\n");
        let of = |below: &str| of_project(&dir.path().join(below)).expect("a tier");
        assert_eq!(of(""), Tier::Device);
        assert_eq!(of("ui"), Tier::Device);
        assert_eq!(of("tool"), Tier::App);
    }
}
