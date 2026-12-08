//! The files under test and the reference pictures beside them.
//!
//! Every `.json` under the corpus is a case. The references of `dir/name.json`
//! are `dir/name-<frame>.png` under the references directory (the corpus
//! itself unless another is given), where `<frame>` is the file's own frame
//! number. So the frames a file is checked at are the frames someone drew a
//! reference of, and adding a picture adds a check.

use std::path::{Path, PathBuf};

/// One Lottie file.
#[derive(Clone, Debug)]
pub struct Case {
    /// The path under the corpus, with `/` between parts: the name the
    /// baseline and the report use.
    pub name: String,
    pub file: PathBuf,
    /// Frame and picture, by frame.
    pub references: Vec<(u32, PathBuf)>,
}

/// The cases under `corpus`, by name.
pub fn cases(corpus: &Path, references: &Path) -> std::io::Result<Vec<Case>> {
    let mut files = Vec::new();
    walk(corpus, &mut files)?;
    let mut cases = Vec::new();
    for file in files {
        let rel = file.strip_prefix(corpus).unwrap_or(&file);
        let name = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let refs = pictures(&references.join(rel));
        cases.push(Case {
            name,
            file,
            references: refs,
        });
    }
    cases.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(cases)
}

/// The Lottie files under `dir`, skipping LottieFiles' `-meta.json`
/// descriptions, which sit beside the files they describe.
pub fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json")
            && !path
                .file_stem()
                .is_some_and(|s| s.to_string_lossy().ends_with("-meta"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// The reference pictures of `json` (a path whose extension is replaced).
fn pictures(json: &Path) -> Vec<(u32, PathBuf)> {
    let (Some(dir), Some(stem)) = (json.parent(), json.file_stem()) else {
        return Vec::new();
    };
    let prefix = format!("{}-", stem.to_string_lossy());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(u32, PathBuf)> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let frame = name.strip_prefix(&prefix)?.strip_suffix(".png")?;
            if frame.is_empty() || !frame.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            Some((frame.parse().ok()?, path))
        })
        .collect();
    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_the_numbered_pictures_beside_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let shapes = dir.path().join("shapes");
        std::fs::create_dir(&shapes).unwrap();
        for name in [
            "star.json",
            "star-meta.json",
            "star-00.png",
            "star-30.png",
            "star-big-00.png",
            "star.png",
            "star-x1.png",
        ] {
            std::fs::write(shapes.join(name), "").unwrap();
        }
        let cases = cases(dir.path(), dir.path()).unwrap();
        assert_eq!(cases.len(), 1);
        assert_eq!(cases[0].name, "shapes/star.json");
        let frames: Vec<u32> = cases[0].references.iter().map(|r| r.0).collect();
        assert_eq!(frames, [0, 30]);
    }
}
