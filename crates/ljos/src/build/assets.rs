//! Which of the files a pack may carry a shaken build leaves out
//! (docs/research/14-tree-shaking.md §7, step S6): those nothing it
//! reaches names.
//!
//! A file is kept when the QML and scripts reached name it: by a url
//! written out (`source: "img/sun.png"`, `Qt.resolvedUrl`, a url made
//! from `import.meta.url`), which names the file beside the one that
//! wrote it, or by any string written in them that looks like a file's
//! name (`icons/sun.png` in a list, a script's variable), which is not
//! known to be read from any one directory and so keeps each file whose
//! path ends with it. A picture is named with its suffix or without it,
//! and at a scale (`sun@2x.png`); a shader by its compiled name
//! (`wave.frag.qsb`): a name keeps each file of its directory whose name
//! starts with the name's stem and a dot or an `@`. A file kept that
//! names others (a model's buffers and textures, the pictures of a
//! Lottie animation or of a `BorderImage`'s `.sci`) keeps them too.
//! A path computed while the program runs keeps what the parts of it
//! written out bound (`"img/" + name + ".png"` keeps `img/*.png`, the
//! pattern the reach records for it); one with nothing written out
//! (`modelData.icon`) names nothing, and what it names is kept only by a
//! keep pattern.

use std::collections::{BTreeMap, BTreeSet};

use ljos_compiler::reach::{self, Reach};

/// The kinds of file read for the names of others: a model and the
/// buffers and textures it names, the pictures a Lottie animation's JSON
/// or a picture's own SVG names, the data and the files a model's XML or
/// JSON names, the material library an OBJ model names and the textures
/// that names, a `BorderImage`'s `.sci` and its picture.
const NAMING_KINDS: &[&str] = &["gltf", "glb", "json", "xml", "svg", "obj", "mtl", "sci"];

/// A name a file may be kept by.
struct Name {
    /// Its directory, without the slash after it: empty for none.
    dir: String,
    /// Whether the file is in that directory and no other: a url
    /// resolved from the file that wrote it. Otherwise it is in any
    /// directory whose path ends with it.
    exact: bool,
}

/// The names reached, by the stem of the file each names (`sun` of
/// `icons/sun.png`), so that each file looks up only its own.
#[derive(Default)]
struct Names {
    by_stem: BTreeMap<String, Vec<(Name, String)>>,
}

impl Names {
    /// `path`, a file's path from the project's root or a `qrc:` address.
    fn add(&mut self, path: &str, exact: bool) {
        let (dir, file) = split(path);
        let name = Name {
            dir: dir.to_owned(),
            exact,
        };
        self.by_stem
            .entry(stem(file).to_owned())
            .or_default()
            .push((name, file.to_owned()));
    }

    /// Whether a name reached names the file at `path`.
    fn name(&self, path: &str) -> bool {
        let (dir, file) = split(path);
        // The stems a name of this file may have: up to its first dot
        // (`sun` of `sun.png`, `wave` of `wave.frag`), and up to its first
        // `@` (`sun` of `sun@2x.png`).
        let at = file.split('@').next().unwrap_or_default();
        let stems = [stem(file), at];
        stems.iter().enumerate().any(|(i, stem)| {
            // The second is the first when the file has no `@`.
            (i == 0 || stem.len() < stems[0].len())
                && self.by_stem.get(*stem).is_some_and(|names| {
                    names.iter().any(|(name, named)| {
                        let same_dir = if name.exact {
                            dir == name.dir
                        } else {
                            name.dir.is_empty()
                                || dir == name.dir
                                || dir
                                    .strip_suffix(name.dir.as_str())
                                    .is_some_and(|above| above.ends_with('/'))
                        };
                        same_dir && is_variant(file, named, stem)
                    })
                })
        })
    }
}

/// Of the files a pack may carry (`carried`, each by its key, with
/// whether a build that shakes may leave it out), those a build that
/// shakes leaves out for `reach`. `addresses` are the `qrc:` addresses
/// the pack has, each with the key of the file it names; `keep` the
/// build's keep patterns, which keep a file by its key or by one of its
/// addresses; `read` gives a kept file's bytes, for the names of others
/// it has.
pub(super) fn left_out(
    carried: &BTreeMap<String, bool>,
    addresses: &BTreeMap<String, String>,
    reach: &Reach,
    keep: &[String],
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> BTreeSet<String> {
    let mut addresses_of: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (address, key) in addresses {
        addresses_of
            .entry(key.as_str())
            .or_default()
            .push(address.as_str());
    }
    let mut names = Names::default();
    for asset in &reach.assets {
        names.add(asset, true);
    }
    for named in &reach.named {
        add_named(&mut names, named);
    }
    // DECISION: a computed path whose written parts say where it reads
    // keeps what they bound, as the author wrote the directory and the
    // suffix (docs/research/14-tree-shaking.md §4); one that is all
    // computed (`*`) would keep every file, and is kept only by `--keep`.
    let computed: Vec<&str> = reach
        .dynamic
        .iter()
        .filter(|dynamic| dynamic.kind == reach::DynamicKind::Asset)
        .flat_map(|dynamic| dynamic.keep.iter().map(String::as_str))
        .filter(|&pattern| pattern != "*")
        .collect();
    let mut kept: BTreeSet<&str> = carried
        .iter()
        .filter(|&(_, &may)| !may)
        .map(|(key, _)| key.as_str())
        .collect();
    let mut read_already: BTreeSet<&str> = BTreeSet::new();
    loop {
        for key in carried.keys() {
            if kept.contains(key.as_str()) {
                continue;
            }
            let mut paths = std::iter::once(key.as_str()).chain(
                addresses_of
                    .get(key.as_str())
                    .into_iter()
                    .flatten()
                    .copied(),
            );
            if paths.any(|path| {
                names.name(path)
                    || keep
                        .iter()
                        .map(String::as_str)
                        .chain(computed.iter().copied())
                        .any(|pattern| reach::matches(pattern, path))
            }) {
                kept.insert(key.as_str());
            }
        }
        let unread: Vec<&str> = kept
            .iter()
            .copied()
            .filter(|key| is_naming(key) && !read_already.contains(key))
            .collect();
        if unread.is_empty() {
            break;
        }
        for key in unread {
            read_already.insert(key);
            let Some(bytes) = read(key) else {
                continue;
            };
            // What a file names is relative to it, but a name in data is
            // as likely a path from wherever its reader is: each keeps the
            // files whose paths end with it.
            for word in words(&bytes) {
                if let Some(path) = reach::file_named(word) {
                    add_named(&mut names, &path);
                }
            }
        }
    }
    carried
        .keys()
        .filter(|key| !kept.contains(key.as_str()))
        .cloned()
        .collect()
}

/// A string reached that names a file, from no directory known.
fn add_named(names: &mut Names, path: &str) {
    if let Some(rest) = path.strip_prefix("qrc:/") {
        // The address itself, and the project's file of that path: a
        // program run from its files has no addresses but its modules',
        // and a module's address (`qrc:/qt/qml/Shapes/`) names its
        // directory (`Shapes/`).
        names.add(path, true);
        names.add(rest, false);
        if let Some(module) = rest.strip_prefix("qt/qml/") {
            names.add(module, false);
        }
    } else {
        names.add(path, false);
    }
}

/// `path`'s directory and its file's name.
fn split(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// A file's name up to its first dot: `sun` of `sun.png` and of
/// `sun.png.qsb`.
fn stem(file: &str) -> &str {
    file.split('.').next().unwrap_or_default()
}

/// Whether `file` is what a name of `named` loads: that file, or one of
/// the same stem the loader picks (`sun.png` for `sun`, `sun@2x.png` for
/// `sun.png`, `wave.frag` for `wave.frag.qsb`).
fn is_variant(file: &str, named: &str, stem: &str) -> bool {
    file == named
        || (!stem.is_empty()
            && stem == self::stem(named)
            && file
                .strip_prefix(stem)
                .is_some_and(|rest| rest.starts_with(['.', '@'])))
}

/// Whether a file is of a kind read for the names of others.
fn is_naming(key: &str) -> bool {
    key.rsplit_once('.').is_some_and(|(_, extension)| {
        NAMING_KINDS
            .iter()
            .any(|kind| extension.eq_ignore_ascii_case(kind))
    })
}

/// The words of a file's bytes that may be names: what lies between
/// spaces, quotes, the punctuation of JSON, XML and CSS, and bytes that
/// are not text. A binary model's (`glb`) JSON is read as well as a
/// text one's.
fn words(bytes: &[u8]) -> impl Iterator<Item = &str> {
    bytes
        .split(|&b| {
            b.is_ascii_whitespace() || b < 0x20 || b == 0x7f || b"\"'`=,;()<>[]{}".contains(&b)
        })
        .filter(|word| !word.is_empty())
        .filter_map(|word| std::str::from_utf8(word).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn carried(keys: &[&str]) -> BTreeMap<String, bool> {
        keys.iter().map(|&key| (key.to_owned(), true)).collect()
    }

    fn reaching(assets: &[&str], named: &[&str]) -> Reach {
        Reach {
            assets: assets.iter().map(|&a| a.to_owned()).collect(),
            named: named.iter().map(|&n| n.to_owned()).collect(),
            ..Reach::default()
        }
    }

    fn out(keys: &[&str], reach: &Reach, keep: &[&str], files: &[(&str, &str)]) -> Vec<String> {
        let keep: Vec<String> = keep.iter().map(|&k| k.to_owned()).collect();
        let read = |key: &str| {
            files
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, text)| text.as_bytes().to_vec())
        };
        left_out(&carried(keys), &BTreeMap::new(), reach, &keep, &read)
            .into_iter()
            .collect()
    }

    #[test]
    fn a_url_keeps_the_file_beside_what_wrote_it_and_no_other() {
        let reach = reaching(&["img/used.png"], &[]);
        let keys = ["img/used.png", "img/unused.png", "pages/img/used.png"];
        assert_eq!(
            out(&keys, &reach, &[], &[]),
            ["img/unused.png", "pages/img/used.png"]
        );
    }

    #[test]
    fn a_picture_named_without_its_suffix_or_at_a_scale_is_kept() {
        let reach = reaching(&["img/sun", "img/moon.png"], &[]);
        let keys = [
            "img/sun.png",
            "img/sun@2x.png",
            "img/moon.png",
            "img/moon@2x.png",
            "img/sunny.png",
        ];
        assert_eq!(out(&keys, &reach, &[], &[]), ["img/sunny.png"]);
    }

    #[test]
    fn a_compiled_shader_s_name_keeps_its_source() {
        let reach = reaching(&["shaders/wave.frag.qsb"], &[]);
        let keys = [
            "shaders/wave.frag",
            "shaders/wave.ljsh",
            "shaders/other.frag",
        ];
        assert_eq!(out(&keys, &reach, &[], &[]), ["shaders/other.frag"]);
    }

    #[test]
    fn a_string_keeps_each_file_whose_path_ends_with_it() {
        let reach = reaching(&[], &["icons/sun.png", "moon.png"]);
        let keys = [
            "icons/sun.png",
            "deep/icons/sun.png",
            "myicons/sun.png",
            "a/b/moon.png",
            "stars.png",
        ];
        assert_eq!(
            out(&keys, &reach, &[], &[]),
            ["myicons/sun.png", "stars.png"]
        );
    }

    #[test]
    fn a_keep_pattern_keeps_what_nothing_names() {
        let reach = reaching(&[], &[]);
        let keys = ["img/a.png", "img/b.jpg", "fonts/a.ttf"];
        assert_eq!(
            out(&keys, &reach, &["img/*.png"], &[]),
            ["fonts/a.ttf", "img/b.jpg"]
        );
    }

    #[test]
    fn a_computed_path_keeps_what_its_written_parts_bound() {
        let computed = |keep: &str| reach::Dynamic {
            file: "Main.qml".to_owned(),
            line: 2,
            column: 9,
            kind: reach::DynamicKind::Asset,
            keep: vec![keep.to_owned()],
        };
        let mut reach = reaching(&[], &[]);
        reach.dynamic = vec![computed("img/*.png")];
        let keys = ["img/a.png", "img/b.jpg", "fonts/a.ttf"];
        assert_eq!(out(&keys, &reach, &[], &[]), ["fonts/a.ttf", "img/b.jpg"]);
        // All computed, it names nothing the build can see.
        reach.dynamic = vec![computed("*")];
        assert_eq!(
            out(&keys, &reach, &[], &[]),
            ["fonts/a.ttf", "img/a.png", "img/b.jpg"]
        );
    }

    #[test]
    fn a_file_a_build_must_carry_is_kept_whatever_names_it() {
        let reach = reaching(&[], &[]);
        let mut carried = carried(&["img/a.png"]);
        carried.insert("qtquickcontrols2.conf".to_owned(), false);
        let read = |_: &str| -> Option<Vec<u8>> { None };
        let out = left_out(&carried, &BTreeMap::new(), &reach, &[], &read);
        assert_eq!(out.into_iter().collect::<Vec<_>>(), ["img/a.png"]);
    }

    #[test]
    fn an_address_keeps_the_file_it_names() {
        let reach = reaching(&[], &["qrc:/qt/qml/Shapes/icons/dot.png"]);
        let carried = carried(&["Shapes/icons/dot.png", "Shapes/icons/ring.png"]);
        let addresses: BTreeMap<String, String> = [
            ("qrc:/qt/qml/Shapes/icons/dot.png", "Shapes/icons/dot.png"),
            ("qrc:/qt/qml/Shapes/icons/ring.png", "Shapes/icons/ring.png"),
        ]
        .into_iter()
        .map(|(a, k)| (a.to_owned(), k.to_owned()))
        .collect();
        let read = |_: &str| -> Option<Vec<u8>> { None };
        let out = left_out(&carried, &addresses, &reach, &[], &read);
        assert_eq!(
            out.into_iter().collect::<Vec<_>>(),
            ["Shapes/icons/ring.png"]
        );
        // And a keep pattern by the address.
        let keep = ["qrc:/qt/qml/Shapes/*".to_owned()];
        let out = left_out(&carried, &addresses, &reach, &keep, &read);
        assert!(out.is_empty(), "{out:?}");
    }

    #[test]
    fn a_model_kept_keeps_the_files_it_names_and_they_theirs() {
        let reach = reaching(&["models/ship.gltf"], &[]);
        let gltf = r#"{"buffers":[{"uri":"ship.bin"}],"images":[{"uri":"textures/hull.png"}]}"#;
        let keys = [
            "models/ship.gltf",
            "models/ship.bin",
            "models/textures/hull.png",
            "models/textures/deck.png",
            "models/cube.obj",
            "models/cube.mtl",
            "models/crate.png",
        ];
        let files = [
            ("models/ship.gltf", gltf),
            ("models/cube.obj", "mtllib cube.mtl\nv 0 0 0\n"),
            ("models/cube.mtl", "newmtl a\nmap_Kd crate.png\n"),
        ];
        assert_eq!(
            out(&keys, &reach, &[], &files),
            [
                "models/crate.png",
                "models/cube.mtl",
                "models/cube.obj",
                "models/textures/deck.png"
            ]
        );
        // Once the OBJ model is reached, its material and texture are too.
        let reach = reaching(&["models/ship.gltf", "models/cube.obj"], &[]);
        assert_eq!(
            out(&keys, &reach, &[], &files),
            ["models/textures/deck.png"]
        );
    }

    #[test]
    fn a_left_out_file_s_names_keep_nothing() {
        let reach = reaching(&[], &[]);
        let keys = ["data/a.json", "img/b.png"];
        let files = [("data/a.json", r#"{"icon":"img/b.png"}"#)];
        assert_eq!(
            out(&keys, &reach, &[], &files),
            ["data/a.json", "img/b.png"]
        );
    }
}
