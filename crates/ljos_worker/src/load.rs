//! Reading a worker's files: its script, and the modules a module imports.
//!
//! A worker's module may import only the files beside it, by a path that
//! starts with `./` or `../`. Packages and the application's own QML
//! modules are not there to import: a worker has no QML objects, and what
//! it needs it is sent.

use std::path::{Component, Path, PathBuf};

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Error, Module};

use crate::Transform;

/// Reads a file and makes it JavaScript.
#[derive(Clone, Default)]
pub(crate) struct Files {
    pub(crate) transform: Option<Transform>,
}

impl Files {
    /// The file's script, or a line that says why there is none. Only a
    /// regular file is read: a pipe or a device may never end, and a read
    /// is the one wait a stop cannot interrupt.
    pub(crate) fn read(&self, path: &Path) -> Result<String, String> {
        let meta = std::fs::metadata(path)
            .map_err(|e| format!("{}: cannot read the script: {e}", path.display()))?;
        if !meta.is_file() {
            return Err(format!(
                "{}: cannot read the script: not a file",
                path.display()
            ));
        }
        let text = std::fs::read_to_string(path)
            .map_err(|e| format!("{}: cannot read the script: {e}", path.display()))?;
        self.script(path, text)
    }

    /// `text`, of the file at `path`, as JavaScript.
    pub(crate) fn script(&self, path: &Path, text: String) -> Result<String, String> {
        match &self.transform {
            Some(transform) => {
                transform(path, &text).map_err(|e| format!("{}: {e}", path.display()))
            }
            None => Ok(text),
        }
    }
}

/// Resolves `./x.js` against the importing module's own path.
pub(crate) struct Beside;

impl Resolver for Beside {
    fn resolve<'js>(
        &mut self,
        _ctx: &Ctx<'js>,
        base: &str,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        if !(name.starts_with("./") || name.starts_with("../")) {
            return Err(Error::new_resolving_message(
                base,
                name,
                "a worker imports only the files beside it, by a path that starts with ./ or ../",
            ));
        }
        let dir = Path::new(base).parent().unwrap_or_else(|| Path::new(""));
        Ok(normalize(&dir.join(name)).to_string_lossy().into_owned())
    }
}

/// Declares the module a resolved path names.
pub(crate) struct FromDisk(pub(crate) Files);

impl Loader for FromDisk {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _attributes: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let text = self
            .0
            .read(Path::new(name))
            .map_err(|why| Error::new_loading_message(name, why))?;
        Module::declare(ctx.clone(), name, text)
    }
}

/// `a/./b/../c` as `a/c`, without asking the file system: the same module
/// imported by two spellings of its path is one module. A `..` past the
/// start of a relative path is kept; the root's parent is the root.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => match out.components().next_back() {
                Some(Component::Normal(_)) => {
                    out.pop();
                }
                Some(Component::RootDir | Component::Prefix(_)) => {}
                _ => out.push(".."),
            },
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_normalized_without_the_file_system() {
        assert_eq!(
            normalize(Path::new("a/./b/../c.js")),
            PathBuf::from("a/c.js")
        );
        assert_eq!(normalize(Path::new("../x.js")), PathBuf::from("../x.js"));
    }

    #[test]
    fn leading_parents_are_kept_and_the_root_has_none() {
        assert_eq!(
            normalize(Path::new("app/../../../dep.mjs")),
            PathBuf::from("../../dep.mjs")
        );
        assert_eq!(normalize(Path::new("/../x.js")), PathBuf::from("/x.js"));
    }
}
