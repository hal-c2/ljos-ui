//! What a project's `qmldir` and `CMakeLists.txt` files say its modules are.

use std::collections::BTreeSet;

use ljos_front::discover::{
    Module, Resource, Type, cmake, kept, qmldir, qmldir_scripts, qmldir_types,
};
use ljos_front::listed::{Script, Version};

/// The scripts, each as the line of a `qmldir` that lists it.
fn lines(scripts: &[Script]) -> Vec<String> {
    let version = |version: Version| match version.minor {
        Some(minor) => format!(" {}.{minor}", version.major),
        None => format!(" {}", version.major),
    };
    let line = |script: &Script| {
        let version = script.version.map(version).unwrap_or_default();
        format!("{}{version} {}", script.name, script.path)
    };
    scripts.iter().map(line).collect()
}

fn module(uri: &str, types: &[(&str, &str)]) -> Module {
    Module {
        uri: uri.to_string(),
        types: types
            .iter()
            .map(|(name, path)| Type {
                name: (*name).to_string(),
                path: (*path).to_string(),
            })
            .collect(),
        internal: BTreeSet::new(),
        scripts: Vec::new(),
        resources: Vec::new(),
        prefix: "/qt/qml".to_string(),
        native: Vec::new(),
        open: false,
    }
}

#[test]
fn a_qmldir_names_the_module_and_its_types() {
    let text = "module Thermostat\n\
        # what the designer sees\n\
        designersupported\n\
        plugin thermostatplugin\n\
        typeinfo plugins.qmltypes\n\
        depends QtQuick 2.0\n\
        singleton Constants 1.0 Constants.qml\n\
        internal Gauge Gauge.ui.qml\n\
        RoomView 1.0 views/RoomView.qml\n\
        Helpers 1.0 helpers.js\n";
    assert_eq!(
        qmldir(text),
        Some(Module {
            // Its plugin may register more.
            open: true,
            internal: BTreeSet::from(["Gauge".to_string()]),
            scripts: vec![Script {
                name: "Helpers".to_string(),
                version: Version::parse("1.0"),
                path: "helpers.js".to_string(),
            }],
            ..module(
                "Thermostat",
                &[
                    ("Constants", "Constants.qml"),
                    ("Gauge", "Gauge.ui.qml"),
                    ("RoomView", "views/RoomView.qml")
                ],
            )
        })
    );
    // A directory that is no module is only ever imported by its path.
    assert_eq!(qmldir("Clock 1.0 Clock.qml\n"), None);
}

#[test]
fn a_qmldir_lists_its_types_with_or_without_a_module() {
    let text = "# Dial 1.0 Old.qml\n\
        singleton Theme 1.0 Theme.qml\n\
        internal Needle Needle.qml\n\
        Dial Dial.qml\n\
        Dial 2.0 ../far/Dial.ljos\n\
        # block Clock 1.0 Clock.qml\n\
        # block Look 1.0 Look.qml\n\
        singleton Look 1.0 Look.qml\n\
        Prices 1.0 prices.js\n\
        depends QtQuick 2.0\n";
    let listed: Vec<(String, String, bool, bool)> = qmldir_types(text)
        .into_iter()
        .map(|line| (line.ty.name, line.ty.path, line.internal, line.singleton))
        .collect();
    let expected = [
        ("Theme", "Theme.qml", false, true),
        ("Needle", "Needle.qml", true, false),
        ("Dial", "Dial.qml", false, false),
        ("Dial", "../far/Dial.ljos", false, false),
        ("Clock", "Clock.qml", false, false),
        // The plain line says what the block does not.
        ("Look", "Look.qml", false, true),
    ]
    .map(|(name, path, internal, singleton)| {
        (name.to_string(), path.to_string(), internal, singleton)
    });
    assert_eq!(listed, expected);
}

#[test]
fn a_type_a_plain_line_lists_too_is_not_internal() {
    let text = "module Gauges\ninternal Dial Dial.qml\nDial 1.0 Dial.qml\ninternal Rim Rim.qml\n";
    let gauges = qmldir(text).expect("it names a module");
    assert_eq!(gauges.internal, BTreeSet::from(["Rim".to_string()]));

    // Its file is the plain line's, whichever comes first.
    for text in [
        "module Parts\nBadge 1.0 Public.qml\ninternal Badge Hidden.qml\n",
        "module Parts\ninternal Badge Hidden.qml\nBadge 1.0 Public.qml\n",
    ] {
        let found = qmldir(text).expect("it names a module");
        assert_eq!(
            found,
            Module {
                open: found.open,
                ..module("Parts", &[("Badge", "Public.qml")])
            }
        );
    }
}

#[test]
fn a_qmldir_names_its_scripts_with_or_without_a_module() {
    let text = "# Prices 1.0 old.js\n\
        singleton Theme 1.0 Theme.qml\n\
        Prices 1.0 prices.js\n\
        Prices 2.0 newer.js\n\
        Rates sub/rates.mjs\n\
        Badge 1.0 Badge.qml\n";
    // Each line of a name: which is read is the import's to ask.
    assert_eq!(
        lines(&qmldir_scripts(text)),
        [
            "Prices 1.0 prices.js",
            "Prices 2.0 newer.js",
            "Rates sub/rates.mjs"
        ]
    );
}

#[test]
fn a_qmldir_says_whether_its_files_are_all_there_is() {
    let open = |line: &str| {
        let text = format!("module Gauges\n{line}\nDial 1.0 Dial.qml\n");
        let module = qmldir(&text).expect("it names a module");
        assert_eq!(module.types.len(), 1, "{line}: {:?}", module.types);
        module.open
    };
    for line in [
        "plugin gauges",
        "optional plugin gauges",
        "typeinfo gauges.qmltypes",
        "import Gauges.Basic auto",
        "optional import Gauges.Basic",
        "default import Gauges.Basic auto",
    ] {
        assert!(open(line), "{line}");
    }
    for line in ["", "# plugin gauges", "depends QtQuick 2.0", "prefer :/qml"] {
        assert!(!open(line), "{line}");
    }
}

#[test]
fn a_block_comment_declares_its_type_once() {
    // Qt reads the plain line; Ljós reads the block too, and either alone
    // declares the type.
    let text = "module App.Media\n\
        Player 1.0 Player.qml\n\
        # block Player 1.0 Player.qml Media \"Plays one source\"\n\
        #block Clock 1.0 Clock.qml\n\
        Clock 1.0 Clock.qml\n\
        # blocks Other 1.0 Other.qml\n\
        # block the layout below\n";
    assert_eq!(
        qmldir(text),
        Some(module(
            "App.Media",
            &[("Player", "Player.qml"), ("Clock", "Clock.qml")],
        ))
    );
}

#[test]
fn a_build_names_the_module_and_the_files_that_are_its_types() {
    let text = r#"
cmake_minimum_required(VERSION 3.16)
project(thermostat LANGUAGES CXX)

set(target_uri "Thermostat")
set(qml_singletons
    Constants.qml  # one object
)
list(APPEND qml_singletons "theme/Colors.qml")
set_source_files_properties(${qml_singletons} PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

if (ANDROID)
    message("QML_FILES ${qml_singletons}")
endif()

qt_add_qml_module(thermostat
    URI ${target_uri}
    VERSION 1.0
    NO_PLUGIN
    QML_FILES
        Main.qml
        main.qml
        views/RoomView.ui.qml
        "${CMAKE_CURRENT_SOURCE_DIR}/views/Dial.qml"
        ${qml_singletons}
        ${generated_elsewhere}
    RESOURCES
        images/Icon.qml.png
    SOURCES backend.cpp backend.h
)

qt6_add_qml_module(controls URI Thermostat.Controls QML_FILES Knob.qml)
"#;
    assert_eq!(
        cmake(text),
        [
            Module {
                native: vec!["backend.cpp".to_string(), "backend.h".to_string()],
                resources: vec!["images/Icon.qml.png".to_string()],
                ..module(
                    "Thermostat",
                    &[
                        ("Main", "Main.qml"),
                        ("RoomView", "views/RoomView.ui.qml"),
                        ("Dial", "./views/Dial.qml"),
                        ("Constants", "Constants.qml"),
                        ("Colors", "theme/Colors.qml"),
                    ],
                )
            },
            module("Thermostat.Controls", &[("Knob", "Knob.qml")]),
        ]
    );
    // A module with no name is not one anything can import.
    assert_eq!(cmake("qt_add_qml_module(app QML_FILES Main.qml)"), []);
}

/// The lines are those Qt 6.11's build writes in the `qmldir` for the same
/// text.
#[test]
fn a_build_lists_the_scripts_among_the_files_of_its_module() {
    let files = "QML_FILES Main.qml Prices.js Rates.mjs sub/More.calc.js low.js";
    let listed = |text: &str| {
        let modules = cmake(text);
        assert_eq!(modules.len(), 1, "{text}");
        lines(&modules[0].scripts)
    };
    assert_eq!(
        listed(&format!(
            "qt_add_qml_module(app URI Shop VERSION 2.3 {files})"
        )),
        [
            "Prices 2.0 Prices.js",
            "Rates 2.0 Rates.mjs",
            "More 2.0 sub/More.calc.js"
        ]
    );
    assert_eq!(
        listed(&format!("qt_add_qml_module(app URI Shop {files})")),
        [
            "Prices 254.0 Prices.js",
            "Rates 254.0 Rates.mjs",
            "More 254.0 sub/More.calc.js"
        ]
    );
}

/// As above: what Qt 6.11's build writes.
#[test]
fn a_build_says_what_a_file_of_its_module_is_known_by() {
    let text = r#"
set(calculators prices.js "${CMAKE_CURRENT_SOURCE_DIR}/more.js")
set_source_files_properties(prices.js PROPERTIES
    QT_QML_SOURCE_TYPENAME Prices
    QT_QML_SOURCE_VERSIONS "1.1;2.0"
)
set_source_files_properties(more.js PROPERTIES QT_QML_SOURCE_TYPENAME More)
set_property(SOURCE Rates.js PROPERTY QT_QML_SOURCE_TYPENAME Sums)
set_property(SOURCE Hidden.js Gone.qml PROPERTY QT_QML_SKIP_QMLDIR_ENTRY TRUE)
set_source_files_properties(Lower.js PROPERTIES QT_QML_SOURCE_TYPENAME lower)
set_source_files_properties(plain.qml PROPERTIES QT_QML_SOURCE_TYPENAME Plain)
qt_add_qml_module(app URI Shop VERSION 2.3
    QML_FILES ${calculators} Rates.js Hidden.js Lower.js Late.js plain.qml Gone.qml Badge.qml
)
set_source_files_properties(Late.js PROPERTIES QT_QML_SOURCE_TYPENAME TooLate)
"#;
    let modules = cmake(text);
    assert_eq!(
        lines(&modules[0].scripts),
        [
            "Prices 1.1 prices.js",
            "Prices 2.0 prices.js",
            "More 2.0 more.js",
            "Sums 2.0 Rates.js",
            "Late 2.0 Late.js"
        ]
    );
    let types: Vec<(&str, &str)> = (modules[0].types.iter())
        .map(|ty| (ty.name.as_str(), ty.path.as_str()))
        .collect();
    assert_eq!(types, [("Plain", "plain.qml"), ("Badge", "Badge.qml")]);
}

#[test]
fn a_qmldir_says_what_a_name_is_before_the_build_does() {
    let described = qmldir("module Shop\nPrices 1.0 new.js\nBadge 1.0 New.qml\n");
    let files = "QML_FILES Prices.js Rates.js Badge.qml Sign.qml";
    let mut modules = cmake(&format!(
        "qt_add_qml_module(a URI Shop VERSION 1.0 {files})\n\
         qt_add_qml_module(b URI Other VERSION 1.0 {files})\n"
    ));
    for module in &mut modules {
        module.yield_to(&described);
    }
    let types = |module: &Module| -> Vec<String> {
        module.types.iter().map(|ty| ty.name.clone()).collect()
    };
    assert_eq!(lines(&modules[0].scripts), ["Rates 1.0 Rates.js"]);
    assert_eq!(types(&modules[0]), ["Sign"]);
    // Another module's names are its own.
    assert_eq!(modules[1].scripts.len(), 2);
    assert_eq!(types(&modules[1]), ["Badge", "Sign"]);
}

#[test]
fn a_build_names_the_files_the_program_keeps_with_a_module() {
    let text = r#"
qt_add_qml_module(Ast_Snow
    URI "Quick3DAssets.Snow"
    VERSION 1.0
    RESOURCE_PREFIX "/assets"
    QML_FILES Snow.qml
    RESOURCES
        snow.png
        "${CMAKE_CURRENT_SOURCE_DIR}/maps/sphere.png"
)
qt_add_qml_module(app URI Showroom RESOURCE_PREFIX / RESOURCES icons/close.svg)
"#;
    let modules = cmake(text);
    assert_eq!(modules[0].resources, ["snow.png", "./maps/sphere.png"]);
    assert_eq!(modules[0].prefix, "/assets");
    // The program names each by the module's name under where they are kept.
    assert_eq!(
        modules[0].address("snow.png"),
        "qrc:/assets/Quick3DAssets/Snow/snow.png"
    );
    assert_eq!(
        modules[0].address("./maps/sphere.png"),
        "qrc:/assets/Quick3DAssets/Snow/maps/sphere.png"
    );
    assert_eq!(
        modules[1].address("icons/close.svg"),
        "qrc:/Showroom/icons/close.svg"
    );
    // Under `qt/qml`, when the build does not say.
    let modules = cmake("qt_add_qml_module(app URI ColorPalette RESOURCES icons/qt.png)");
    assert_eq!(
        modules[0].address("icons/qt.png"),
        "qrc:/qt/qml/ColorPalette/icons/qt.png"
    );
}

#[test]
fn a_build_names_the_files_the_program_keeps_by_themselves() {
    let text = r#"
set(pictures images/one.png images/two.png)
qt_add_resources(app "data"
    PREFIX
        "/data"
    BASE
        "data"
    FILES
        "data/medals.csv"
)
qt6_add_resources(app "pictures" FILES ${pictures})
"#;
    let resource = |address: &str, path: &str| Resource {
        address: address.to_string(),
        path: path.to_string(),
    };
    assert_eq!(
        kept(text),
        [
            // By its path from `BASE`, under `PREFIX`.
            resource("qrc:/data/medals.csv", "data/medals.csv"),
            resource("qrc:/images/one.png", "images/one.png"),
            resource("qrc:/images/two.png", "images/two.png"),
        ]
    );
}
