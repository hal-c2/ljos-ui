//! What a bundle builds: the features of `examples/packed-app` an
//! application asks for and reaches, the words cargo is given, and the
//! variables that crate's build script reads. Nothing here runs anything.

use std::fmt::Write as _;

use super::reach::Report;

/// The crate every program is built from.
const PROGRAM: &str = "ljos_example_packed_app";
/// The program that crate builds.
const BINARY: &str = "packed-app";
/// The crate every program for a panel is built from, and its program.
const PANEL_PROGRAM: &str = "ljos_example_packed_panel";
const PANEL_BINARY: &str = "packed-panel";

/// Whether cargo's target `name` is a program built here.
pub fn is_program(name: &str) -> bool {
    [BINARY, PANEL_BINARY].contains(&name)
}

/// A part a set carries as a library of its own, by its `--with` name
/// (docs/research/15-runtime-modules.md §4.1): the program leaves it out
/// (packed-app's build.rs, `LOADED`) and the runtime loads it the first
/// time a file imports one of its URIs or makes one of its types, or, for
/// the compiler, which registers none, when the user's first file comes.
#[derive(Debug, PartialEq, Eq)]
pub struct Module {
    pub part: &'static str,
    pub krate: &'static str,
    /// Its file in the set's `lib/ljos/`.
    pub file: &'static str,
    /// Every name a file may import it by.
    pub uris: &'static [&'static str],
    /// What it adds to a module of the runtime's, `Ljos.Models`: an import
    /// of that does not say which of its types a file uses, so the first
    /// object of one of these loads the library.
    pub types: &'static [&'static str],
    pub provides: &'static [&'static str],
    /// The parts whose libraries it links: the runtime loads them first.
    pub needs: &'static [&'static str],
}

const MODULES: &[Module] = &[
    Module {
        part: "folderlistmodel",
        krate: "ljos_folderlistmodel_module",
        file: "libljos_folderlistmodel.so",
        uris: &["Qt.labs.folderlistmodel"],
        types: &["Ljos.Models.FolderListModel"],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "jsonmodel",
        krate: "ljos_jsonmodel_module",
        file: "libljos_jsonmodel.so",
        uris: &[],
        types: &["Ljos.Models.JsonListModel"],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "localstorage",
        krate: "ljos_localstorage_module",
        file: "libljos_localstorage.so",
        uris: &["QtQuick.LocalStorage", "Ljos.LocalStorage"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "lottie",
        krate: "ljos_lottie_module",
        file: "libljos_lottie.so",
        uris: &["Qt.labs.lottieqt", "Ljos.Lottie"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "media",
        krate: "ljos_media_module",
        file: "libljos_media.so",
        uris: &["QtMultimedia", "Ljos.Media"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "pdf",
        krate: "ljos_pdf_module",
        file: "libljos_pdf.so",
        uris: &["QtQuick.Pdf", "Ljos.Pdf"],
        types: &[],
        // What a picture that is a document asks for, which no import says.
        provides: &["pdf"],
        needs: &[],
    },
    Module {
        part: "physics",
        krate: "ljos_quick3d_physics_module",
        file: "libljos_physics.so",
        uris: &["QtQuick3D.Physics", "Ljos.Scene3D.Physics"],
        types: &[],
        provides: &[],
        // A body is a node of the scene.
        needs: &["quick3d"],
    },
    Module {
        part: "positioning",
        krate: "ljos_positioning_module",
        file: "libljos_positioning.so",
        uris: &["QtPositioning", "Ljos.Positioning"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "quick3d",
        krate: "ljos_quick3d_module",
        file: "libljos_quick3d.so",
        uris: &[
            "QtQuick3D",
            "QtQuick3D.AssetUtils",
            "QtQuick3D.Effects",
            "QtQuick3D.Helpers",
            "QtQuick3D.Particles3D",
            "Ljos.Scene3D",
            "Ljos.Scene3D.Effects",
            "Ljos.Scene3D.Helpers",
            "Ljos.Scene3D.Particles",
        ],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "timeline",
        krate: "ljos_timeline_module",
        file: "libljos_timeline.so",
        uris: &["QtQuick.Timeline", "Ljos.Timeline"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "webengine",
        krate: "ljos_webengine_module",
        file: "libljos_webengine.so",
        uris: &["QtWebEngine"],
        types: &[],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "webrtc",
        krate: "ljos_webrtc_module",
        file: "libljos_webrtc.so",
        uris: &["Ljos.WebRtc"],
        types: &[],
        provides: &[],
        // A track's camera and output are the media library's objects.
        needs: &["media"],
    },
    Module {
        part: "xml",
        krate: "ljos_xml_module",
        file: "libljos_xml.so",
        uris: &["QtQml.XmlListModel"],
        types: &["Ljos.Models.XmlListModel", "Ljos.Models.XmlListModelRole"],
        provides: &[],
        needs: &[],
    },
    Module {
        part: "user-qml",
        krate: "ljos_compiler_module",
        file: "libljos_compiler.so",
        uris: &[],
        types: &[],
        provides: &["compiler"],
        needs: &[],
    },
];

/// The opt-in crate that registers a module, by its feature of
/// packed-app. `Ljos.Models` is the JSON model's and some of QtQuick's
/// too: a program that reaches it builds the crate in.
fn feature_of(module: &str) -> Option<&'static str> {
    Some(match module {
        "QtQuick3D" | "Ljos.Scene3D" => "quick3d",
        "QtQuick3D.Physics" | "Ljos.Scene3D.Physics" => "physics",
        _ if module.starts_with("QtQuick3D.") || module.starts_with("Ljos.Scene3D.") => "quick3d",
        "Qt.labs.folderlistmodel" => "folderlistmodel",
        "QtQuick.LocalStorage" | "Ljos.LocalStorage" => "localstorage",
        "QtQml.XmlListModel" => "xml",
        "Ljos.Models" => "jsonmodel",
        "Qt.labs.lottieqt" | "Ljos.Lottie" => "lottie",
        "QtMultimedia" | "Ljos.Media" => "media",
        "QtQuick.Pdf" | "Ljos.Pdf" => "pdf",
        "QtQuick.Timeline" | "Ljos.Timeline" => "timeline",
        "QtPositioning" | "Ljos.Positioning" => "positioning",
        "QtWebEngine" => "webengine",
        "Ljos.WebRtc" => "webrtc",
        _ => return None,
    })
}

/// The parts that add types to `module`, one of the runtime's own.
fn parts_adding_to(module: &str) -> impl Iterator<Item = &'static str> {
    MODULES
        .iter()
        .filter(move |part| {
            let mut homes = part.types.iter().filter_map(|t| t.rsplit_once('.'));
            homes.any(|(home, _)| home == module)
        })
        .map(|part| part.part)
}

/// The features the program is built with: those asked for, then those of
/// the modules reached, then the dependencies its QML needs, each once,
/// in the order first named.
///
/// A `malleable` program is given QML while it runs, which may make any
/// type of a module it imports: it has every part that adds one, where
/// another program has those whose types its files make.
pub fn features(asked: &[String], report: &Report, malleable: bool) -> Vec<String> {
    let mut features: Vec<String> = Vec::new();
    let mut add = |feature: &str| {
        if !features.iter().any(|named| named == feature) {
            features.push(feature.to_owned());
        }
    };
    for part in asked {
        add(part);
    }
    for module in &report.modules {
        if let Some(part) = feature_of(module) {
            add(part);
        }
    }
    if malleable {
        for module in &report.modules {
            parts_adding_to(module).for_each(&mut add);
        }
    }
    for part in report.needs.iter().flatten() {
        add(part);
    }
    features
}

/// Adds to a set's `features` the parts that its parts need.
pub fn add_needed(features: &mut Vec<String>) {
    let mut at = 0;
    while let Some(feature) = features.get(at) {
        let part = MODULES.iter().find(|module| module.part == feature);
        for need in part.map_or(&[][..], |module| module.needs) {
            if !features.iter().any(|named| named == need) {
                features.push((*need).to_owned());
            }
        }
        at += 1;
    }
}

/// The modules a set with `features` carries.
pub fn modules(features: &[String]) -> Vec<&'static Module> {
    features
        .iter()
        .filter_map(|feature| MODULES.iter().find(|module| module.part == feature))
        .collect()
}

/// The words cargo builds the program with, `build` first. A set's
/// modules are built in the same run as the program, so that cargo unifies
/// the runtime's features and they link the one runtime it builds: a
/// module built alone would link another, and the loader would refuse it.
pub fn cargo_words(
    profile: &str,
    features: &[String],
    defaults: bool,
    modules: &[&Module],
    target: Option<&str>,
) -> Vec<String> {
    let mut words: Vec<String> = vec!["build".into(), "-p".into(), PROGRAM.into()];
    if modules.is_empty() {
        words.extend(["--bin".into(), BINARY.into()]);
    }
    for module in modules {
        words.extend(["-p".into(), module.krate.into()]);
    }
    words.extend(["--profile".into(), profile.into()]);
    if !features.is_empty() {
        // With more than one package, cargo takes a feature only by its
        // package's name.
        let named: Vec<String> = features
            .iter()
            .map(|feature| match feature.as_str() {
                feature if modules.is_empty() => feature.to_owned(),
                // The program and the runtime read a user's directory
                // with no compiler of their own: the module brings it.
                "user-qml" => format!("{PROGRAM}/user-qml-module"),
                // The libraries draw 3D: the program has the types, and
                // the runtime no wgpu for them.
                "quick3d" | "physics" => format!("{PROGRAM}/{feature}-module"),
                // Chromium is the library's; the program has the types.
                "webengine" => format!("{PROGRAM}/webengine,ljos_webengine_module/cef"),
                feature => format!("{PROGRAM}/{feature}"),
            })
            .collect();
        words.extend(["--features".into(), named.join(",")]);
    }
    if let Some(target) = target {
        words.extend(["--target".into(), target.into()]);
    }
    if !defaults {
        words.push("--no-default-features".into());
    }
    words
}

/// The words cargo builds a panel's program with, `build` first. Its files
/// are read where they lie in the program (`in-place`), which no other
/// program of a workspace asks of the engine they share.
pub fn panel_words(profile: &str, target: Option<&str>) -> Vec<String> {
    let mut words = vec!["build", "-p", PANEL_PROGRAM, "--bin", PANEL_BINARY];
    words.extend(["--profile", profile, "--features", "in-place"]);
    if let Some(target) = target {
        words.extend(["--target", target]);
    }
    words.into_iter().map(str::to_owned).collect()
}

/// The variable of a profile's `setting` (`STRIP`, `PANIC`). Cargo names a
/// profile's variables in capitals, with `_` for `-`.
pub fn profile_variable(profile: &str, setting: &str) -> String {
    format!(
        "CARGO_PROFILE_{}_{setting}",
        profile.replace('-', "_").to_uppercase()
    )
}

/// `words` as a shell reads them back.
pub fn line(words: &[String]) -> String {
    let words: Vec<String> = words.iter().map(|word| quote(word)).collect();
    words.join(" ")
}

/// `text` as bash reads it back, for a line that is to be read and
/// copied: a plain `sh` may not read the `$'…'` of a control character. A
/// comma is only the shell's between braces, which are quoted.
pub fn quote(text: &str) -> String {
    if text.is_empty() {
        return "''".to_owned();
    }
    if text.chars().any(char::is_control) {
        let mut quoted = String::from("$'");
        for c in text.chars() {
            match c {
                '\n' => quoted.push_str("\\n"),
                '\t' => quoted.push_str("\\t"),
                '\\' | '\'' => quoted.extend(['\\', c]),
                c if c.is_control() => {
                    let _ = write!(quoted, "\\u{:04x}", u32::from(c));
                }
                c => quoted.push(c),
            }
        }
        quoted.push('\'');
        return quoted;
    }
    let mut quoted = String::new();
    for (at, c) in text.char_indices() {
        if " !\"$&'()*;<>?[\\]^`{|}".contains(c) || at == 0 && "#~".contains(c) {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned(words: &[&str]) -> Vec<String> {
        words.iter().map(|&word| word.to_owned()).collect()
    }

    #[test]
    fn a_feature_is_named_once_in_the_order_first_asked() {
        let report = Report::read(
            "reaches QtQuick, QtQuick3D.Helpers, Qt.labs.folderlistmodel\nneeds network, regex\n",
        );
        assert_eq!(
            features(&owned(&["regex", "quick3d"]), &report, false),
            ["regex", "quick3d", "folderlistmodel", "network"]
        );
        assert_eq!(
            features(&[], &Report::read("reaches\nneeds nothing\n"), false),
            [""; 0]
        );
    }

    /// A module only a script uses is reached by its import alone, under
    /// the name the file gives it.
    #[test]
    fn a_module_is_built_in_by_either_of_its_names() {
        for (module, feature) in [
            ("Ljos.Scene3D", "quick3d"),
            ("Ljos.Scene3D.Helpers", "quick3d"),
            ("Ljos.Scene3D.Physics", "physics"),
            ("Ljos.LocalStorage", "localstorage"),
            ("Ljos.Models", "jsonmodel"),
            ("Ljos.Lottie", "lottie"),
            ("Ljos.Media", "media"),
            ("Ljos.Pdf", "pdf"),
            ("Ljos.Timeline", "timeline"),
            ("Ljos.Positioning", "positioning"),
            ("Ljos.WebRtc", "webrtc"),
            ("QtWebEngine", "webengine"),
        ] {
            let report = Report::read(&format!("reaches {module}\nneeds nothing\n"));
            assert_eq!(features(&[], &report, false), [feature], "{module}");
        }
    }

    /// Every module several parts add to, whichever they are.
    #[test]
    fn a_program_given_qml_has_every_part_of_a_module_it_imports() {
        for part in MODULES {
            for (module, _) in part.types.iter().filter_map(|t| t.rsplit_once('.')) {
                let report = Report::read(&format!("reaches {module}\nneeds nothing\n"));
                let named = features(&[], &report, true);
                assert!(named.iter().any(|f| f == part.part), "{module}: {named:?}");
            }
        }
        let report = Report::read("reaches QtQuick, Ljos.LocalStorage\nneeds nothing\n");
        assert_eq!(features(&[], &report, true), ["localstorage"]);
    }

    /// A set that is built with a part because a file imports it says to
    /// load the library by that import.
    #[test]
    fn a_set_loads_a_part_by_the_names_it_is_built_in_by() {
        for module in MODULES {
            for uri in module.uris {
                assert_eq!(feature_of(uri), Some(module.part), "{uri}");
            }
        }
    }

    #[test]
    fn a_set_has_what_its_parts_need_once() {
        let cases: [(&[&str], &[&str]); 3] = [
            (&["webrtc", "xml"], &["webrtc", "xml", "media"]),
            (&["media", "webrtc"], &["media", "webrtc"]),
            (&["dylib", "lottie"], &["dylib", "lottie"]),
        ];
        for (asked, all) in cases {
            let mut features = owned(asked);
            add_needed(&mut features);
            assert_eq!(features, all);
        }
        for need in MODULES.iter().flat_map(|module| module.needs) {
            assert!(MODULES.iter().any(|module| module.part == *need), "{need}");
        }
    }

    #[test]
    fn a_set_draws_3d_in_its_library_and_not_in_its_runtime() {
        let mut features = owned(&["dylib", "physics"]);
        add_needed(&mut features);
        let words = cargo_words("dylib", &features, true, &modules(&features), None).join(" ");
        assert_eq!(
            words,
            "build -p ljos_example_packed_app -p ljos_quick3d_physics_module -p ljos_quick3d_module --profile dylib --features ljos_example_packed_app/dylib,ljos_example_packed_app/physics-module,ljos_example_packed_app/quick3d-module"
        );
    }

    #[test]
    fn only_the_library_of_a_set_brings_chromium() {
        let features = owned(&["dylib", "webengine"]);
        let words = cargo_words("dylib", &features, true, &modules(&features), None).join(" ");
        assert_eq!(
            words,
            "build -p ljos_example_packed_app -p ljos_webengine_module --profile dylib --features ljos_example_packed_app/dylib,ljos_example_packed_app/webengine,ljos_webengine_module/cef"
        );
    }

    #[test]
    fn a_program_of_its_own_is_one_binary() {
        assert_eq!(
            cargo_words("small", &[], true, &[], None).join(" "),
            "build -p ljos_example_packed_app --bin packed-app --profile small"
        );
        assert_eq!(
            cargo_words("small", &owned(&["xml", "woff"]), false, &[], Some("t")).join(" "),
            "build -p ljos_example_packed_app --bin packed-app --profile small --features xml,woff --target t --no-default-features"
        );
    }

    #[test]
    fn a_panels_program_reads_its_files_in_place() {
        assert_eq!(
            panel_words("small", Some("t")).join(" "),
            "build -p ljos_example_packed_panel --bin packed-panel --profile small --features in-place --target t"
        );
    }

    #[test]
    fn a_set_builds_its_modules_with_the_program() {
        let features = owned(&["user-qml", "dylib", "lottie"]);
        let modules = modules(&features);
        assert_eq!(
            cargo_words("dylib", &features, true, &modules, Some("t")).join(" "),
            "build -p ljos_example_packed_app -p ljos_compiler_module -p ljos_lottie_module --profile dylib \
             --features ljos_example_packed_app/user-qml-module,ljos_example_packed_app/dylib,ljos_example_packed_app/lottie \
             --target t"
        );
    }

    #[test]
    fn a_profiles_variable_is_in_capitals() {
        assert_eq!(
            profile_variable("my-small", "STRIP"),
            "CARGO_PROFILE_MY_SMALL_STRIP"
        );
    }

    #[test]
    fn a_shell_reads_back_what_is_quoted() {
        for (text, quoted) in [
            ("", "''"),
            ("Main", "Main"),
            ("My app", "My\\ app"),
            ("pages/*.qml\nimg/~a", "$'pages/*.qml\\nimg/~a'"),
            ("it's", "it\\'s"),
            ("~a#b", "\\~a#b"),
            ("Ljós", "Ljós"),
            ("xml,woff", "xml,woff"),
        ] {
            assert_eq!(quote(text), quoted);
        }
        assert_eq!(
            line(&owned(&["build", "--manifest-path", "/my home/Cargo.toml"])),
            "build --manifest-path /my\\ home/Cargo.toml"
        );
    }
}
