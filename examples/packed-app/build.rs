//! Compiles the application's QML ahead of time into the pack the
//! program embeds: the directory `LJOS_APP_DIR` names, or `qml/` beside
//! this file when it names none (so that the workspace builds and checks
//! this crate like any other). The pack carries no sources, unless the
//! program's users may change it (`user-qml-module`): their files are
//! compiled with the application's. `reach.json` beside it says what
//! the program reaches from its root, and `modules.rs` registers what the
//! program keeps of the toolkit (docs/research/14-tree-shaking.md §6.2).
//!
//! `LJOS_APP_SHAKE` says how much it keeps: `types` (what `ljos
//! bundle` asks for), `modules`, or `none`, every module, which a build
//! that sets nothing gets. `LJOS_APP_KEEP` names, one a line, the files
//! and types a shaken build keeps whatever reaches them, and
//! `LJOS_APP_KEEP_STYLE` the styles whose files it carries besides the one
//! the QML is compiled for (`QT_QUICK_CONTROLS_STYLE`): a shaken build
//! writes those it carries beside the pack, which `modules.rs` embeds.
//! A shaken build also leaves out of the files it carries the components
//! and exports nothing uses, and their `///` descriptions:
//! `LJOS_APP_DOCS=keep` carries those, `strip` drops them from a build
//! that does not shake too. The inspector always carries them.
//!
//! The pack carries the catalogues in the directory's `i18n` as `.ljl`
//! files, which the program installs; a shaken build only the messages
//! its QML reaches, and, when `LJOS_APP_LOCALES` names locales (one a
//! line, `de`, `pt_BR`), only theirs. `LJOS_APP_SUBSET_FONTS` names, one
//! a line, the fonts a shaken build cuts to the characters its QML and
//! catalogues write out (§7 S8).
//!
//! `LJOS_APP_UPDATE_KEY` names, as 64 hex digits, the public key the
//! updates of a shaken build must be signed with: the program then runs
//! only those `ljos update --sign` signed with the key's seed (§7 S9).
//!
//! `LJOS_APP_FILES` stands for the content of the directory's files, as
//! `ljos bundle` reads them: the build then runs again when it changes, and
//! not when anything below the directory does, which for an application
//! with a `target/` of its own is every time.
//!
//! The package's features `network`, `regex` and `markdown` say which of
//! the runtime's optional dependencies the program links; a shaken build
//! whose QML needs another fails here, naming it (§7 S5). Its features
//! `gl`, `wgpu` and `quick3d` say what draws beside the processor: built
//! with none of them for a platform that would draw with GL, it fails here
//! when its QML needs the GPU, naming the line.

use std::path::PathBuf;

use ljos::build::{Crate, Options, Shake};

/// The modules of their own crates the program was built with, registered
/// whole: the QML is compiled against their types and the program runs it
/// with them.
const CRATES: &[Crate] = &[
    #[cfg(all(feature = "quick3d-module", not(feature = "dylib")))]
    QUICK3D,
    #[cfg(all(feature = "physics-module", not(feature = "dylib")))]
    PHYSICS,
    #[cfg(all(feature = "folderlistmodel", not(feature = "dylib")))]
    FOLDER_LIST_MODEL,
    #[cfg(all(feature = "localstorage", not(feature = "dylib")))]
    LOCAL_STORAGE,
    #[cfg(all(feature = "xml", not(feature = "dylib")))]
    XML,
    #[cfg(all(feature = "jsonmodel", not(feature = "dylib")))]
    JSON_MODEL,
    #[cfg(all(feature = "lottie", not(feature = "dylib")))]
    LOTTIE,
    #[cfg(all(feature = "media", not(feature = "dylib")))]
    MEDIA,
    #[cfg(all(feature = "pdf", not(feature = "dylib")))]
    PDF,
    #[cfg(all(feature = "timeline", not(feature = "dylib")))]
    TIMELINE,
    #[cfg(all(feature = "positioning", not(feature = "dylib")))]
    POSITIONING,
    #[cfg(all(feature = "webrtc", not(feature = "dylib")))]
    WEBRTC,
    #[cfg(all(feature = "webengine", not(feature = "dylib")))]
    WEB_ENGINE,
];

/// The modules a set carries as libraries of their own (`bundle --dylib`
/// lays each out in `lib/ljos/`). A program on the shared runtime leaves
/// them out of its registration, and the runtime loads one the first time
/// a file uses it; a static program registers them with the rest.
const LOADED: &[Crate] = &[
    #[cfg(all(feature = "quick3d-module", feature = "dylib"))]
    QUICK3D,
    #[cfg(all(feature = "physics-module", feature = "dylib"))]
    PHYSICS,
    #[cfg(all(feature = "folderlistmodel", feature = "dylib"))]
    FOLDER_LIST_MODEL,
    #[cfg(all(feature = "localstorage", feature = "dylib"))]
    LOCAL_STORAGE,
    #[cfg(all(feature = "xml", feature = "dylib"))]
    XML,
    #[cfg(all(feature = "jsonmodel", feature = "dylib"))]
    JSON_MODEL,
    #[cfg(all(feature = "lottie", feature = "dylib"))]
    LOTTIE,
    #[cfg(all(feature = "media", feature = "dylib"))]
    MEDIA,
    #[cfg(all(feature = "pdf", feature = "dylib"))]
    PDF,
    #[cfg(all(feature = "timeline", feature = "dylib"))]
    TIMELINE,
    #[cfg(all(feature = "positioning", feature = "dylib"))]
    POSITIONING,
    #[cfg(all(feature = "webrtc", feature = "dylib"))]
    WEBRTC,
    #[cfg(all(feature = "webengine", feature = "dylib"))]
    WEB_ENGINE,
];

#[cfg(feature = "quick3d-module")]
const QUICK3D: Crate = Crate {
    path: "ljos_quick3d::register",
    register: ljos_quick3d::register,
};

#[cfg(feature = "physics-module")]
const PHYSICS: Crate = Crate {
    path: "ljos_quick3d_physics::register",
    register: ljos_quick3d_physics::register,
};

#[cfg(feature = "folderlistmodel")]
const FOLDER_LIST_MODEL: Crate = Crate {
    path: "ljos_folderlistmodel::register",
    register: ljos_folderlistmodel::register,
};

#[cfg(feature = "localstorage")]
const LOCAL_STORAGE: Crate = Crate {
    path: "ljos_localstorage::register",
    register: ljos_localstorage::register,
};

#[cfg(feature = "xml")]
const XML: Crate = Crate {
    path: "ljos_xml::register",
    register: ljos_xml::register,
};

#[cfg(feature = "jsonmodel")]
const JSON_MODEL: Crate = Crate {
    path: "ljos_jsonmodel::register",
    register: ljos_jsonmodel::register,
};

#[cfg(feature = "lottie")]
const LOTTIE: Crate = Crate {
    path: "ljos_lottie::register",
    register: ljos_lottie::register,
};

#[cfg(feature = "media")]
const MEDIA: Crate = Crate {
    path: "ljos_media::register",
    register: ljos_media::register,
};

#[cfg(feature = "pdf")]
const PDF: Crate = Crate {
    path: "ljos_pdf::register",
    register: ljos_pdf::register,
};

#[cfg(feature = "timeline")]
const TIMELINE: Crate = Crate {
    path: "ljos_timeline::register",
    register: ljos_timeline::register,
};

#[cfg(feature = "positioning")]
const POSITIONING: Crate = Crate {
    path: "ljos_positioning::register",
    register: ljos_positioning::register,
};

#[cfg(feature = "webrtc")]
const WEBRTC: Crate = Crate {
    path: "ljos_webrtc::register",
    register: ljos_webrtc::register,
};

#[cfg(feature = "webengine")]
const WEB_ENGINE: Crate = Crate {
    path: "ljos_webengine::register",
    register: ljos_webengine::register,
};

fn main() {
    for var in [
        "LJOS_APP_DIR",
        "LJOS_APP_ROOT",
        "LJOS_APP_TITLE",
        "LJOS_APP_SHAKE",
        "LJOS_APP_KEEP",
        "LJOS_APP_KEEP_STYLE",
        "LJOS_APP_DOCS",
        "LJOS_APP_LOCALES",
        "LJOS_APP_SUBSET_FONTS",
        "LJOS_APP_UPDATE_KEY",
        "LJOS_APP_FILES",
    ] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets it"));
    let dir = std::env::var_os("LJOS_APP_DIR").map_or_else(|| here.join("qml"), PathBuf::from);
    let root = std::env::var("LJOS_APP_ROOT").unwrap_or_else(|_| "Main".to_owned());
    let title = std::env::var("LJOS_APP_TITLE").unwrap_or_else(|_| root.clone());
    println!("cargo:rustc-env=LJOS_APP_ROOT={root}");
    println!("cargo:rustc-env=LJOS_APP_TITLE={title}");
    let asked = std::env::var("LJOS_APP_SHAKE").unwrap_or_default();
    let mut shake = match asked.as_str() {
        "" => Shake::None,
        text => Shake::parse(text)
            .unwrap_or_else(|| panic!("LJOS_APP_SHAKE={text}: it is none, modules or types")),
    };
    // The inspector links the compiler, and what it is asked to make may
    // name anything (ARCHITECTURE.md goal 1).
    // So may a user's file. Read from the environment, not `cfg!`: the
    // build script's own `ljos` is a build-dependency, whose features the
    // program's do not turn on.
    let inspector = std::env::var_os("CARGO_FEATURE_INSPECTOR").is_some();
    let users_change_it = std::env::var_os("CARGO_FEATURE_USER_QML_MODULE").is_some();
    if (inspector || users_change_it) && shake != Shake::None {
        println!("cargo:warning=malleable: keeps every standard module");
        shake = Shake::None;
    }
    // A program on the shared runtime finds it in `lib/` beside its own
    // `bin/` (mise run bundle --dylib), wherever the set is unpacked, and
    // never in the system's directories. DT_RPATH rather than the newer
    // DT_RUNPATH, which only the program's own NEEDED entries are looked up
    // by: an RPATH also serves what those libraries load in turn, so the
    // standard library that libljos_dylib needs is found in the same
    // `lib/`. The linker may default to RUNPATH, hence --disable-new-dtags.
    // `$ORIGIN` reaches the linker as written: no shell is between.
    if std::env::var_os("CARGO_FEATURE_DYLIB").is_some()
        && std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux")
    {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN/../lib");
        println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags");
    }
    let options = if users_change_it {
        Options::new().with_sources()
    } else {
        Options::new().without_sources()
    };
    let mut options = options
        .with_root(root.as_str())
        .with_shake(shake)
        .registering(CRATES)
        .loading(LOADED)
        .linking_cargo_features();
    if std::env::var_os("LJOS_APP_FILES").is_some_and(|files| !files.is_empty()) {
        options = options.without_watching();
    }
    // `js`, one of its two default features, links the JS engine: its kept set
    // says whether it does, and a program built without it refuses an
    // update that needs it (features/tooling/no-js-engine.feature).
    if std::env::var_os("CARGO_FEATURE_JS").is_none() {
        options = options.without_js();
    }
    // `gl`, the other one, and `wgpu` draw it on the GPU. Where there is no
    // EGL the shell draws with wgpu whatever the features say.
    let set = |var: &str| std::env::var_os(var).is_some();
    let egl = set("CARGO_CFG_UNIX")
        && !std::env::var("CARGO_CFG_TARGET_VENDOR").is_ok_and(|v| v == "apple")
        && !std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "android");
    let gpu = ["GL", "WGPU", "QUICK3D"]
        .iter()
        .any(|feature| set(&format!("CARGO_FEATURE_{feature}")));
    if egl && !gpu {
        options = options.without_gpu();
    }
    // The inspector is an author's tool, and an author's tools read them.
    let docs = std::env::var("LJOS_APP_DOCS").unwrap_or_default();
    options = match docs.as_str() {
        _ if inspector => options.keeping_docs(),
        "" => options,
        "strip" => options.stripping_docs(),
        "keep" => options.keeping_docs(),
        text => panic!("LJOS_APP_DOCS={text}: it is strip or keep"),
    };
    for pattern in std::env::var("LJOS_APP_KEEP").unwrap_or_default().lines() {
        let pattern = pattern.trim();
        if !pattern.is_empty() {
            options = options.keeping(pattern);
        }
    }
    for style in std::env::var("LJOS_APP_KEEP_STYLE")
        .unwrap_or_default()
        .lines()
    {
        let style = style.trim();
        if !style.is_empty() {
            options = options.keeping_style(style);
        }
    }
    let lines = |var: &str| -> Vec<String> {
        std::env::var(var)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let locales = lines("LJOS_APP_LOCALES");
    if !locales.is_empty() {
        options = options.with_locales(locales);
    }
    for pattern in lines("LJOS_APP_SUBSET_FONTS") {
        options = options.subsetting_font(pattern);
    }
    let key = std::env::var("LJOS_APP_UPDATE_KEY").unwrap_or_default();
    if !key.trim().is_empty() {
        options = options
            .with_update_key(key.trim())
            .unwrap_or_else(|e| panic!("LJOS_APP_UPDATE_KEY: {e}"));
    }
    if let Err(e) = options.compile_dirs(&[&dir], |_| {}, &out.join("qml.pack")) {
        panic!("{}: {e}", dir.display());
    }
}
