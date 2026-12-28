//! The Ljós a program is built with. No crate of it is published, so it
//! is a tree of sources: the one `ljos` was built from where that is
//! still there, and otherwise the revision it was built from, which cargo
//! fetches and keeps as it does any git dependency.
//!
//! The program is built inside that tree, by the lock file and the
//! profiles it has, and not by a crate that names it as a dependency: a
//! dependency's profiles and patches are not read, and the program would
//! be another one than the toolkit's own checks measure.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use super::cargo;

/// What a tree of sources is told by: the crate every program is built
/// from.
const PROGRAM: &str = "examples/packed-app/Cargo.toml";

/// A crate of the workspace with no dependencies: naming it has cargo
/// fetch the whole tree and nothing else.
const LEAF: &str = "ljos_child";

#[derive(Debug, PartialEq, Eq)]
pub enum Toolkit {
    /// A tree of sources on this machine.
    Tree(PathBuf),
    /// A revision of the repository, for cargo to fetch.
    Revision { url: String, revision: String },
}

impl Toolkit {
    /// The one `--toolkit` names, or the one this `ljos` was built from.
    pub fn find(asked: Option<&str>) -> anyhow::Result<Self> {
        let url = std::env::var("LJOS_TOOLKIT_GIT")
            .ok()
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| env!("CARGO_PKG_REPOSITORY").to_owned());
        let built_in = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."));
        Self::choose(asked, built_in, option_env!("LJOS_BUILT_FROM"), url)
    }

    fn choose(
        asked: Option<&str>,
        built_in: &Path,
        built_from: Option<&str>,
        url: String,
    ) -> anyhow::Result<Self> {
        if let Some(asked) = asked {
            let dir = Path::new(asked);
            if dir.is_dir() {
                return Self::tree(dir)?.with_context(|| {
                    format!("{asked} is no checkout of Ljós: it has no {PROGRAM}")
                });
            }
            if !is_revision(asked) {
                bail!(
                    "--toolkit takes a checkout of Ljós or a revision of its repository, and {asked} is neither (a revision is 40 hex digits)"
                );
            }
            return Ok(Self::Revision {
                url,
                revision: asked.to_ascii_lowercase(),
            });
        }
        if let Some(tree) = Self::tree(built_in)? {
            return Ok(tree);
        }
        match built_from {
            Some(revision) => Ok(Self::Revision {
                url,
                revision: revision.to_owned(),
            }),
            None => bail!(
                "this ljos was built in {}, which is gone, and does not know its revision: name a checkout of Ljós or a revision of {url} with --toolkit",
                built_in.display()
            ),
        }
    }

    fn tree(dir: &Path) -> anyhow::Result<Option<Self>> {
        if !dir.join(PROGRAM).is_file() {
            return Ok(None);
        }
        let dir = super::whole(dir)?;
        Ok(Some(Self::Tree(dir)))
    }

    /// Which Ljós this is, in a line for the author.
    pub fn line(&self) -> String {
        match self {
            Self::Tree(dir) => format!("builds with the Ljós in {}", dir.display()),
            Self::Revision { url, revision } => format!(
                "builds with revision {revision} of {url}, as no crate of Ljós is published yet"
            ),
        }
    }

    /// Where cargo is run to build an application in `app` with it, whose
    /// settings are then the ones that count: a tree cargo keeps is built
    /// from beside the application, a developer's checkout in it.
    pub fn built_in<'a>(&'a self, app: &'a Path) -> &'a Path {
        match self {
            Self::Tree(root) if !kept_by_cargo(root) => root,
            _ => app,
        }
    }

    /// The tree of sources, fetched if it has to be. `work` keeps the
    /// package that names it, whose lock file lets a later build do
    /// without the network.
    pub fn fetch(self, work: &Path, app: &Path) -> anyhow::Result<Tree> {
        let (url, revision) = match self {
            Self::Tree(root) => return Ok(Tree::at(root)),
            Self::Revision { url, revision } => (url, revision),
        };
        let package = work.join(".toolkit").join(&revision);
        std::fs::create_dir_all(&package)
            .with_context(|| format!("cannot make {}", package.display()))?;
        let manifest = package.join("Cargo.toml");
        for (file, text) in [
            (&manifest, fetching_manifest(&url, &revision)),
            (&package.join("lib.rs"), String::new()),
        ] {
            if std::fs::read_to_string(file).ok().as_ref() != Some(&text) {
                std::fs::write(file, text)
                    .with_context(|| format!("cannot write {}", file.display()))?;
            }
        }
        let mut command = cargo::program();
        command
            .current_dir(app)
            .args(["metadata", "--format-version", "1", "--manifest-path"])
            .arg(&manifest);
        let metadata = cargo::read(&mut command)
            .with_context(|| format!("cannot fetch revision {revision} of {url}"))?;
        let metadata: serde_json::Value =
            serde_json::from_str(&metadata).context("cargo metadata printed no JSON")?;
        let leaf = metadata["packages"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|package| package["name"] == LEAF)
            .and_then(|package| package["manifest_path"].as_str())
            .with_context(|| format!("cargo metadata names no {LEAF}"))?;
        // crates/ljos_child/Cargo.toml
        let root = Path::new(leaf)
            .ancestors()
            .nth(3)
            .filter(|root| root.join(PROGRAM).is_file())
            .with_context(|| format!("revision {revision} of {url} has no {PROGRAM}"))?;
        Ok(Tree {
            root: root.to_owned(),
            cached: true,
        })
    }
}

/// A tree of Ljós's sources on this machine.
#[derive(Debug)]
pub struct Tree {
    pub root: PathBuf,
    /// Whether it is one cargo keeps, which is not the author's to build
    /// in: the build then goes beside their application, under their own
    /// cargo settings. A checkout is built as its developer builds it.
    pub cached: bool,
}

impl Tree {
    fn at(root: PathBuf) -> Self {
        let cached = kept_by_cargo(&root);
        Self { root, cached }
    }
}

/// Cargo marks each tree it has checked out whole.
fn kept_by_cargo(root: &Path) -> bool {
    root.join(".cargo-ok").is_file()
}

fn is_revision(text: &str) -> bool {
    text.len() == 40 && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn fetching_manifest(url: &str, revision: &str) -> String {
    let quoted = |text: &str| toml::Value::from(text).to_string();
    format!(
        "# Written by `ljos bundle`: it has cargo fetch Ljós.\n\
         [package]\n\
         name = \"ljos_toolkit\"\n\
         version = \"0.0.0\"\n\
         edition = \"2024\"\n\
         publish = false\n\
         \n\
         [lib]\n\
         path = \"lib.rs\"\n\
         \n\
         [dependencies]\n\
         {LEAF} = {{ git = {}, rev = {} }}\n\
         \n\
         [workspace]\n",
        quoted(url),
        quoted(revision)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const REVISION: &str = "0123456789abcdef0123456789abcdef01234567";

    fn choose(
        asked: Option<&str>,
        built_in: &Path,
        built_from: Option<&str>,
    ) -> anyhow::Result<Toolkit> {
        Toolkit::choose(asked, built_in, built_from, "https://example.org/l".into())
    }

    fn revision() -> Toolkit {
        Toolkit::Revision {
            url: "https://example.org/l".into(),
            revision: REVISION.into(),
        }
    }

    #[test]
    fn the_tree_ljos_was_built_from_comes_before_its_revision() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            choose(None, dir.path(), Some(REVISION)).unwrap(),
            revision()
        );
        let refused = choose(None, dir.path(), None).unwrap_err().to_string();
        assert!(refused.contains("--toolkit"), "{refused}");

        let program = dir.path().join(PROGRAM);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(program, "").unwrap();
        let tree = Toolkit::Tree(crate::bundle::whole(dir.path()).unwrap());
        assert_eq!(choose(None, dir.path(), Some(REVISION)).unwrap(), tree);
        assert_eq!(
            choose(Some(REVISION), dir.path(), None).unwrap(),
            revision()
        );
        assert_eq!(
            choose(dir.path().to_str(), Path::new("gone"), None).unwrap(),
            tree
        );
    }

    #[test]
    fn a_directory_that_is_no_checkout_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let refused = choose(dir.path().to_str(), Path::new("gone"), None)
            .unwrap_err()
            .to_string();
        assert!(refused.contains("is no checkout of Ljós"), "{refused}");
    }

    /// A dependency of it would be resolved and downloaded each time a
    /// toolkit is fetched, and built into nothing.
    #[test]
    fn the_crate_named_to_fetch_the_tree_depends_on_nothing() {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(LEAF)
            .join("Cargo.toml");
        let table: toml::Table =
            toml::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
        for kind in ["dependencies", "build-dependencies", "target"] {
            assert!(
                table
                    .get(kind)
                    .and_then(toml::Value::as_table)
                    .is_none_or(toml::Table::is_empty),
                "{LEAF} has {kind}"
            );
        }
    }

    #[test]
    fn the_fetching_manifest_is_toml_whatever_the_address() {
        let text = fetching_manifest("file:///a \"b\"/c", REVISION);
        let table: toml::Table = toml::from_str(&text).unwrap();
        assert_eq!(
            table["dependencies"][LEAF]["git"].as_str(),
            Some("file:///a \"b\"/c")
        );
    }
}
