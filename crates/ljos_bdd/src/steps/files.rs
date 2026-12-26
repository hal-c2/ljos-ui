//! Files a scenario gives the application: its QML, pictures, fonts, media,
//! translations and text files, beside it, served or in the user's home.

use cucumber::{given, then};
use gherkin::Step;

use crate::backend::BackendError;
use crate::fixture;
use crate::world::{LjosWorld, MAIN_FILE};

use super::{StepResult, docstring, is_ljos};

/// A doc string labelled `"""ljos` is the scenario's file in Ljós's API,
/// `Scenario.ljos` (docs/DIALECT.md §4.23); any other is `Scenario.qml`.
#[given("the QML:")]
fn the_qml(w: &mut LjosWorld, step: &Step) -> StepResult {
    let main = if is_ljos(step) {
        crate::world::MAIN_LJOS_FILE
    } else {
        MAIN_FILE
    };
    w.stage(main, &docstring(step)?);
    w.load(main)
}

#[given(regex = r#"^the file "([^"]+)":$"#)]
fn the_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    w.stage(&name, &docstring(step)?);
    Ok(())
}

// As many files as work takes that a scenario catches half way.
#[given(regex = r#"^the files "([^"]*[^"\d])(\d+)(\.[^"]+)" to "([^"]+)", each:$"#)]
fn the_files(
    w: &mut LjosWorld,
    before: String,
    first: String,
    after: String,
    last: String,
    step: &Step,
) -> StepResult {
    let digits = first.len();
    let number = |text: &str| text.parse::<usize>().ok();
    let upto = (last.strip_prefix(&before))
        .and_then(|last| last.strip_suffix(&after))
        .and_then(number);
    let (Some(first), Some(upto)) = (number(&first), upto) else {
        return Err(format!("{last:?} is not a later file of the same name"));
    };
    let source = docstring(step)?;
    for n in first..=upto {
        w.stage(&format!("{before}{n:0digits$}{after}"), &source);
    }
    Ok(())
}

// A file as it is written outside a scenario, from its first column: a doc
// string keeps the spaces it is indented by, so a file given the plain way
// never starts with its first word (`import`), as nearly every file does.
#[given(regex = r#"^the file "([^"]+)" without its indentation:$"#)]
fn the_file_flush(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    w.stage(&name, &crate::author::text_of(&docstring(step)?));
    Ok(())
}

/// Bytes that are not text, so that a component file of them is there and
/// cannot be read.
pub(super) const NOT_TEXT: &[u8] = b"Item { \xff\xfe }";

#[given(regex = r#"^the file "([^"]+)" with bytes that are not text$"#)]
fn the_file_not_text(w: &mut LjosWorld, name: String) -> StepResult {
    w.stage_bytes(&name, NOT_TEXT)
}

// What `ljos design export` writes: the module Ljos.Design as a directory
// of plain QML, which Qt imports as well.
#[given("the files of the module Ljos.Design")]
fn the_design_module(w: &mut LjosWorld) -> StepResult {
    use ljos_design::module::{DIRECTORY, Seeds, files};
    for f in files(Seeds::Hues) {
        w.stage(&format!("{DIRECTORY}/{}", f.name), &f.text);
    }
    Ok(())
}

// The exported module with its one knob turned by hand, as an application
// that owns the files may do. It goes in `edited/`: at `Ljos/Design` the
// built-in module's own files, which have those names, would be loaded.
#[given(regex = r"^the files of the module Ljos.Design with Spacing.unit edited to (-?\d+)$")]
fn the_design_module_edited(w: &mut LjosWorld, unit: i32) -> StepResult {
    use ljos_design::module::{DIRECTORY, Seeds, files};
    let written = "readonly property int unit: 4\n";
    let edited = format!("readonly property int unit: {unit}\n");
    for f in files(Seeds::Hues) {
        let mut text = f.text;
        if f.name == "Spacing.qml" {
            if !text.contains(written) {
                return Err(format!("Spacing.qml has no line {written:?} to edit"));
            }
            text = text.replace(written, &edited);
        }
        w.stage(&format!("edited/{DIRECTORY}/{}", f.name), &text);
    }
    Ok(())
}

// An application of `examples/`, every file of it at its own path: its
// QML and scripts as files to load, anything else (models, pictures) as
// files beside them. A scenario then loads its `Main.qml`, so what it
// says holds for the example as it ships.
#[given(regex = r#"^the files of the example "([^"/.]+)"$"#)]
fn the_example(w: &mut LjosWorld, id: String) -> StepResult {
    application_files(w, "examples", &id, &[])
}

// One file of an application of `examples/`, at its own name, as it
// ships: a scenario about one part of the example gives what uses it.
#[given(regex = r#"^the file "([^"/]+)" of the example "([^"/.]+)"$"#)]
fn a_file_of_the_example(w: &mut LjosWorld, name: String, id: String) -> StepResult {
    if name.starts_with('.') {
        return Err(format!("{name:?} is no file of an example"));
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(&id)
        .join(&name);
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    w.stage(&name, &text);
    Ok(())
}

// An application of `bench/`, the same way, without the data its
// generator writes into `data/`: that is the developer's own run's (and
// ignored by git), so a scenario gives the small data it is about itself.
#[given(regex = r#"^the files of the bench application "([^"/.]+)"$"#)]
fn the_bench_application(w: &mut LjosWorld, id: String) -> StepResult {
    application_files(w, "bench", &id, &["data"])
}

// A directory beside the feature file, under its own name, every file of
// it at its own path below that: `"../components"` gives
// `components/Button.qml`, so a scenario imports it as an application
// does (`import "components"`). A suite kept outside this repository (a
// component library, an application) runs its scenarios on the files it
// ships next to them, with no copy in a doc string.
#[given(regex = r#"^the files of the directory "([^"]+)"$"#)]
fn the_directory(w: &mut LjosWorld, dir: String) -> StepResult {
    let beside = w
        .feature_dir()
        .ok_or("the scenario's feature file has no directory")?
        .join(&dir);
    if !beside.is_dir() {
        return Err(format!("{} is no directory", beside.display()));
    }
    let name =
        directory_name(&beside).ok_or_else(|| format!("{} has no name", beside.display()))?;
    stage_tree(w, &beside, &name, &[])
}

/// The name a scenario gave the directory, its `..` and `.` taken away by
/// the path alone: a link keeps the name written, as `import "components"`
/// looks for it, though the files are those of the directory it leads to.
fn directory_name(path: &std::path::Path) -> Option<String> {
    use std::path::Component;
    let mut names: Vec<&std::ffi::OsStr> = Vec::new();
    for part in path.components() {
        match part {
            Component::Normal(name) => names.push(name),
            Component::ParentDir => {
                names.pop()?;
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
        }
    }
    names.last().map(|n| n.to_string_lossy().into_owned())
}

fn application_files(w: &mut LjosWorld, tree: &str, id: &str, skip: &[&str]) -> StepResult {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(tree)
        .join(id);
    stage_tree(w, &root, "", skip)
}

/// Every file under `root` but those under `skip`, each named from `root`
/// and below `under` when that is not empty.
fn stage_tree(w: &mut LjosWorld, root: &std::path::Path, under: &str, skip: &[&str]) -> StepResult {
    let mut found = Vec::new();
    example_files(root, root, skip, &mut Vec::new(), &mut found)?;
    if found.is_empty() {
        return Err(format!("{} has no files", root.display()));
    }
    for (name, bytes) in found {
        let name = if under.is_empty() {
            name
        } else {
            format!("{under}/{name}")
        };
        // `ljos run` installs the catalogues of `i18n/` beside the main
        // file, so the application speaks its languages here as well.
        if name.starts_with("i18n/") && name.ends_with(".po") {
            let po = String::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))?;
            w.each(|b| b.environment()?.translation(&name, &po))?;
            continue;
        }
        let is_source = name.ends_with(".qml")
            || name.ends_with(".ljos")
            || name.ends_with(".ts")
            || name.ends_with("qmldir");
        if is_source {
            let text = String::from_utf8(bytes).map_err(|e| format!("{name}: {e}"))?;
            w.stage(&name, &text);
        } else {
            w.resource(&name, &bytes)?;
        }
    }
    Ok(())
}

/// Every file under `dir`, named from `root`, except under the
/// directories of `root` that `skip` names, which are not read at all.
/// `within` holds the directories this one is inside, as they resolve: a
/// link back to one of them is a loop and is not followed, while a link to
/// a directory elsewhere is read as that directory.
fn example_files(
    root: &std::path::Path,
    dir: &std::path::Path,
    skip: &[&str],
    within: &mut Vec<std::path::PathBuf>,
    found: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), String> {
    let resolved = dir
        .canonicalize()
        .map_err(|e| format!("{}: {e}", dir.display()))?;
    if within.contains(&resolved) {
        return Ok(());
    }
    within.push(resolved);
    let read = example_entries(root, dir, skip, within, found);
    within.pop();
    read
}

fn example_entries(
    root: &std::path::Path,
    dir: &std::path::Path,
    skip: &[&str],
    within: &mut Vec<std::path::PathBuf>,
    found: &mut Vec<(String, Vec<u8>)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut paths: Vec<_> = entries
        .map(|e| {
            e.map(|e| e.path())
                .map_err(|e| format!("{}: {e}", dir.display()))
        })
        .collect::<Result<_, _>>()?;
    paths.sort();
    for path in paths {
        if path.is_dir() {
            let skipped = path
                .strip_prefix(root)
                .is_ok_and(|rel| skip.iter().any(|dir| rel == std::path::Path::new(dir)));
            if !skipped {
                example_files(root, &path, skip, within, found)?;
            }
        } else {
            let name = path
                .strip_prefix(root)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            found.push((name, bytes));
        }
    }
    Ok(())
}

// A Qt Linguist file, as a translator hands it over. Its `language`
// attribute says which language it is for.
#[given(regex = r#"^the translation file "([^"]+\.ts)":$"#)]
fn the_translation_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let ts = docstring(step)?;
    // An XML declaration must be the first thing in the file, and the doc
    // string keeps the indentation it has in the scenario.
    let ts = ts.trim_start();
    w.each(|b| b.environment()?.translation(&name, ts))
}

// A PO catalogue of `t` messages, as a translator hands it over. Its
// `Language:` header says which language it is for, or else its name.
#[given(regex = r#"^the translation file "([^"]+\.po)":$"#)]
fn the_po_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let po = docstring(step)?;
    w.each(|b| b.environment()?.translation(&name, &po))
}

// An image the QML can name by a relative URL. It is made here, in one
// colour, so that no binary file has to live beside the scenarios.
#[given(regex = r#"^an? (\d+) by (\d+) image file "([^"]+)" filled with "(#[0-9a-fA-F]+)"$"#)]
fn an_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colour: String,
) -> StepResult {
    let bytes = fixture::image_file(&name, width, height, &colour)?;
    w.resource(&name, &bytes)
}

// An image of four quadrants, each of one colour, so that where each part
// of it is drawn can be told from the picture ("#ff0000, #00ff00, …" top
// left, top right, bottom left, bottom right).
#[given(regex = r#"^an? (\d+) by (\d+) image file "([^"]+\.png)" of quadrants "([^"]+)"$"#)]
fn a_quadrants_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colours: String,
) -> StepResult {
    let colours: Vec<String> = colours.split(',').map(|c| c.trim().to_owned()).collect();
    let bytes = fixture::quadrants_png(width, height, &colours)?;
    w.resource(&name, &bytes)
}

// An image of rows of tiles, each of one colour ("#ff0000, #00ff00 /
// #0000ff, #ffffff": rows parted by `/`, the top one first, each left to
// right), so that which way a light probe was read can be told by colour.
#[given(regex = r#"^an? (\d+) by (\d+) image file "([^"]+\.png)" of tiles "([^"]+)"$"#)]
fn a_tiles_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    rows: String,
) -> StepResult {
    let rows: Vec<Vec<String>> = rows
        .split('/')
        .map(|row| row.split(',').map(|c| c.trim().to_owned()).collect())
        .collect();
    let bytes = fixture::tiles_png(width, height, &rows)?;
    w.resource(&name, &bytes)
}

// A picture of single-pixel squares of two colours ("#000000, #ffffff",
// the first at the top left), so that a pixel of it drawn smaller tells
// whether the squares beneath it were averaged.
#[given(regex = r#"^an? (\d+) by (\d+) image file "([^"]+\.png)" of checkers "([^"]+)"$"#)]
fn a_checkers_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colours: String,
) -> StepResult {
    let colours: Vec<String> = colours.split(',').map(|c| c.trim().to_owned()).collect();
    let bytes = fixture::checkers_png(width, height, &colours)?;
    w.resource(&name, &bytes)
}

// A Radiance HDR picture of linear radiance ("0.5, 0.5, 0.5"), which goes
// beyond 1 where an ordinary picture cannot: what a light probe is made of.
#[given(regex = r#"^an? (\d+) by (\d+) Radiance image file "([^"]+)" filled with ([^"]+)$"#)]
fn a_radiance_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    radiance: String,
) -> StepResult {
    let c = parse_radiance(&radiance)?;
    let bytes = fixture::radiance(width, height, c, c)?;
    w.resource(&name, &bytes)
}

#[given(
    regex = r#"^an? (\d+) by (\d+) Radiance image file "([^"]+)" with an upper half of ([^"]+) and a lower half of ([^"]+)$"#
)]
fn a_radiance_file_of_halves(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    upper: String,
    lower: String,
) -> StepResult {
    let (upper, lower) = (parse_radiance(&upper)?, parse_radiance(&lower)?);
    let bytes = fixture::radiance(width, height, upper, lower)?;
    w.resource(&name, &bytes)
}

// What light probes are baked into; see `fixture::ktx_cube`.
#[given(
    regex = r#"^an? (\d+) KTX cube file "([^"]+)" with an upper half of ([\d.]+) and a lower half of ([\d.]+)$"#
)]
fn a_ktx_cube_file(
    w: &mut LjosWorld,
    side: u32,
    name: String,
    upper: f32,
    lower: f32,
) -> StepResult {
    let bytes = fixture::ktx_cube(side, upper, lower)?;
    w.resource(&name, &bytes)
}

// A cube whose last bytes are gone, as a download that stopped would leave.
#[given(regex = r#"^an? (\d+) KTX cube file "([^"]+)" cut short$"#)]
fn a_ktx_cube_file_cut_short(w: &mut LjosWorld, side: u32, name: String) -> StepResult {
    let mut bytes = fixture::ktx_cube(side, 0.5, 0.5)?;
    bytes.truncate(bytes.len() - 8);
    w.resource(&name, &bytes)
}

/// "R, G, B" as three numbers of linear radiance.
fn parse_radiance(text: &str) -> Result<[f32; 3], String> {
    let parts = text
        .split(',')
        .map(|n| n.trim().parse::<f32>().map_err(|e| format!("{n:?}: {e}")))
        .collect::<Result<Vec<_>, _>>()?;
    <[f32; 3]>::try_from(parts).map_err(|_| format!("{text:?} is not \"R, G, B\""))
}

// A file beside the QML whose bytes no text can hold, in hexadecimal digits
// over as many lines as they take.
#[given(regex = r#"^the file "([^"]+)" of hexadecimal bytes:$"#)]
fn the_file_of_hex(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let digits: Vec<u8> = step
        .docstring
        .as_deref()
        .ok_or("the digits go in a doc string")?
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    let bytes = digits
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .filter(|_| pair.len() == 2)
                .ok_or_else(|| format!("{:?} is not a byte", String::from_utf8_lossy(pair)))
        })
        .collect::<Result<Vec<u8>, String>>()?;
    w.resource(&name, &bytes)
}

// A PDF document beside the QML, with a page of each size in points
// ("300 by 200, 150 by 400"), each painted in its middle half.
#[given(regex = r#"^a PDF file "([^"]+)" of pages "([^"]+)" painted "(#[0-9a-fA-F]+)"$"#)]
fn a_pdf_file(w: &mut LjosWorld, name: String, pages: String, colour: String) -> StepResult {
    let pages = pages
        .split(',')
        .map(|page| {
            let (w, h) = page
                .split_once(" by ")
                .ok_or_else(|| format!("a page is \"W by H\", not {page:?}"))?;
            let side = |n: &str| n.trim().parse::<f64>().map_err(|e| format!("{n:?}: {e}"));
            Ok((side(w)?, side(h)?))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let bytes = fixture::pdf(&pages, &colour)?;
    w.resource(&name, &bytes)
}

// A PDF of the objects in the doc string, from the catalogue on: what a
// document has to say beyond pages (text, links, an outline, page labels)
// is written as PDF, and the fixture works out the lengths and offsets.
#[given(regex = r#"^a PDF file "([^"]+)" of objects:$"#)]
fn a_pdf_file_of_objects(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let bytes = fixture::pdf_of_objects(&docstring(step)?)?;
    w.resource(&name, &bytes)
}

// An animated GIF beside the QML, one colour a frame, each frame shown
// for the same time; the colours are a list ("#ff0000, #00ff00").
#[given(
    regex = r#"^an? (\d+) by (\d+) animated image file "([^"]+)" of frames "([^"]+)" each shown for (\d+) milliseconds$"#
)]
fn an_animated_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colours: String,
    delay: u32,
) -> StepResult {
    let colours: Vec<String> = colours.split(',').map(|c| c.trim().to_owned()).collect();
    let bytes = fixture::animated_gif(width, height, &colours, delay)?;
    w.resource(&name, &bytes)
}

// The same, at `$SERVER/X.gif` on the scenario's web server.
#[given(
    regex = r#"^the web server serves an? (\d+) by (\d+) animated image file "([^"]+)" of frames "([^"]+)" each shown for (\d+) milliseconds$"#
)]
fn a_served_animated_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colours: String,
    delay: u32,
) -> StepResult {
    let colours: Vec<String> = colours.split(',').map(|c| c.trim().to_owned()).collect();
    let bytes = fixture::animated_gif(width, height, &colours, delay)?;
    w.web()?.serve(&name, bytes);
    Ok(())
}

// A file with an image's name and something else inside.
#[given(regex = r#"^the data file "([^"]+)" holds "([^"]*)"$"#)]
fn data_file(w: &mut LjosWorld, name: String, text: String) -> StepResult {
    w.resource(&name, text.as_bytes())
}

#[given(regex = r#"^a file "([^"]+)" that is not an image$"#)]
fn not_an_image(w: &mut LjosWorld, name: String) -> StepResult {
    w.resource(&name, &fixture::not_an_image())
}

// The same, at `$SERVER/X.png` on the scenario's web server.
#[given(
    regex = r#"^the web server serves an? (\d+) by (\d+) image file "([^"]+)" filled with "(#[0-9a-fA-F]+)"$"#
)]
fn a_served_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
    colour: String,
) -> StepResult {
    let bytes = fixture::image_file(&name, width, height, &colour)?;
    w.web()?.serve(&name, bytes);
    Ok(())
}

// A picture whose bytes are about as many as its pixels, as a
// photograph's are, at `$SERVER/X.png`.
#[given(regex = r#"^the web server serves an? (\d+) by (\d+) noisy image file "([^"]+)"$"#)]
fn a_served_noisy_image_file(
    w: &mut LjosWorld,
    width: u32,
    height: u32,
    name: String,
) -> StepResult {
    let bytes = fixture::noisy_png(width, height)?;
    w.web()?.serve(&name, bytes);
    Ok(())
}

#[given(regex = r#"^the web server serves a file "([^"]+)" that is not an image$"#)]
fn served_not_an_image(w: &mut LjosWorld, name: String) -> StepResult {
    w.web()?.serve(&name, fixture::not_an_image());
    Ok(())
}

// A font file of features/text/fonts, beside the QML under its own name.
#[given(regex = r#"^the font file "([^"]+)"$"#)]
fn the_font_file(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("text/fonts", &name)?;
    w.resource(&name, &bytes)
}

// A sound or a film of features/multimedia/media, beside the QML under its
// own name.
#[given(regex = r#"^the media file "([^"]+)"$"#)]
fn the_media_file(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("multimedia/media", &name)?;
    w.resource(&name, &bytes)
}

// The same, at `$SERVER/X` on the scenario's web server.
#[given(regex = r#"^the web server serves the media file "([^"]+)"$"#)]
fn a_served_media_file(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("multimedia/media", &name)?;
    w.web()?.serve(&name, bytes);
    Ok(())
}

// A sprite sheet of features/animation/sprites, beside the QML under its
// own name.
#[given(regex = r#"^the sprite sheet "([^"]+)"$"#)]
fn the_sprite_sheet(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("animation/sprites", &name)?;
    w.resource(&name, &bytes)
}

// A Lottie file of features/lottie/avatars, beside the QML under its own
// name.
#[given(regex = r#"^the Lottie file "([^"]+\.json)"$"#)]
fn the_lottie_file(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("lottie/avatars", &name)?;
    w.resource(&name, &bytes)
}

// A glTF model of features/quick3d/models, beside the QML under its own
// name.
#[given(regex = r#"^the model file "([^"]+)"$"#)]
fn the_model_file(w: &mut LjosWorld, name: String) -> StepResult {
    let bytes = feature_file("quick3d/models", &name)?;
    w.resource(&name, &bytes)
}

// A glTF file of a node chain that long; see `fixture::gltf_chain`.
#[given(regex = r#"^a glTF file "([^"]+)" of a chain of (\d+) nodes( that loops)?$"#)]
fn a_gltf_chain(w: &mut LjosWorld, name: String, nodes: usize, looped: String) -> StepResult {
    w.resource(&name, &fixture::gltf_chain(nodes, !looped.is_empty()))
}

// A file with a font's name and something else inside.
#[given(regex = r#"^a file "([^"]+)" that is not a font$"#)]
fn not_a_font(w: &mut LjosWorld, name: String) -> StepResult {
    w.resource(&name, &fixture::not_an_image())
}

// A text file beside the QML (a settings file, say).
#[given(regex = r#"^the text file "([^"]+)":$"#)]
fn the_text_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let text = docstring(step)?;
    w.text_file(&name, &text)
}

// The same, at `$SERVER/X` on the scenario's web server.
#[given(regex = r#"^the web server serves the text file "([^"]+)":$"#)]
fn a_served_text_file(w: &mut LjosWorld, name: String, step: &Step) -> StepResult {
    let text = docstring(step)?;
    w.web()?.serve(&name, text.trim().as_bytes().to_vec());
    Ok(())
}

// A folder of the system's, outside the user's home, with a copy of a
// fixture's files.
#[given(regex = r#"^the system has the folder "([^"]+)" with the files of "([^"]+)"$"#)]
fn the_system_folder(w: &mut LjosWorld, at: String, from: String) -> StepResult {
    let from = crate::runner::workspace_root().join("features").join(&from);
    w.each(|b| b.files()?.system_folder(&at, &from))
}

// A text file under the user's home directory.
#[given(regex = r#"^the user has the text file "([^"]+)":$"#)]
fn the_user_file(w: &mut LjosWorld, path: String, step: &Step) -> StepResult {
    let text = docstring(step)?;
    w.each(|b| b.files()?.user_file(&path, &text))
}

#[then(regex = r#"^the text file "([^"]+)" has the line "([^"]*)"$"#)]
fn text_file_has_line(w: &mut LjosWorld, name: String, line: String) -> StepResult {
    w.each(|b| match b.files()?.read_text_file(&name)? {
        Some(text) if text.lines().any(|l| l == line) => Ok(()),
        Some(text) => Err(BackendError::Failed(format!(
            "{name} has no line {line:?}; it holds:\n{text}"
        ))),
        None => Err(BackendError::Failed(format!("there is no file {name}"))),
    })
}

// A file the application wrote that is not text: that it is there, and
// not empty.
#[then(regex = r#"^the file "([^"]+)" (has been written|does not exist)$"#)]
fn file_written(w: &mut LjosWorld, name: String, said: String) -> StepResult {
    let want = said == "has been written";
    w.each(|b| match b.files()?.file_size(&name)? {
        Some(0) if want => Err(BackendError::Failed(format!("{name} is empty"))),
        Some(_) if want => Ok(()),
        None if !want => Ok(()),
        Some(size) => Err(BackendError::Failed(format!("{name} holds {size} bytes"))),
        None => Err(BackendError::Failed(format!("there is no file {name}"))),
    })
}

#[then(regex = r#"^the text file "([^"]+)" does not exist$"#)]
fn text_file_absent(w: &mut LjosWorld, name: String) -> StepResult {
    w.each(|b| match b.files()?.read_text_file(&name)? {
        None => Ok(()),
        Some(text) => Err(BackendError::Failed(format!("{name} exists:\n{text}"))),
    })
}

#[given(regex = r#"^the web server streams (\d+) bytes at "([^"]+)"$"#)]
fn streamed_bytes(w: &mut LjosWorld, count: usize, name: String) -> StepResult {
    w.web()?.stream_bytes(&name, count);
    Ok(())
}

#[given(
    regex = r#"^the web server streams (\d+) zero bytes after hex "([0-9a-f]+)" at "([^"]+)"$"#
)]
fn prefixed_streamed_bytes(
    w: &mut LjosWorld,
    count: usize,
    hex: String,
    name: String,
) -> StepResult {
    if !hex.len().is_multiple_of(2) {
        return Err("hex requires pairs of digits".into());
    }
    let prefix = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    w.web()?.stream_prefixed_bytes(&name, count, prefix);
    Ok(())
}

/// A file of `features/<dir>`, which the scenarios keep beside themselves.
pub(super) fn feature_file(dir: &str, name: &str) -> Result<Vec<u8>, String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../features")
        .join(dir)
        .join(name);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{directory_name, example_files};
    use std::path::Path;

    #[test]
    fn a_directory_is_named_as_written() {
        let name = |p: &str| directory_name(Path::new(p));
        assert_eq!(
            name("/repo/features/../components").as_deref(),
            Some("components")
        );
        assert_eq!(name("/repo/features/./parts/").as_deref(), Some("parts"));
        assert_eq!(name("/repo/kit/.."), Some("repo".into()));
        assert_eq!(name("/.."), None);
    }

    fn names(root: &Path) -> Vec<String> {
        let mut found = Vec::new();
        example_files(root, root, &[], &mut Vec::new(), &mut found).unwrap();
        found.into_iter().map(|(name, _)| name).collect()
    }

    #[cfg(unix)]
    #[test]
    fn a_link_back_to_an_enclosing_directory_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("app");
        std::fs::create_dir(&app).unwrap();
        std::fs::write(app.join("Main.qml"), "Item {}").unwrap();
        std::os::unix::fs::symlink(&app, app.join("loop")).unwrap();
        assert_eq!(names(&app), ["Main.qml"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_directory_elsewhere_is_read_under_its_own_name() {
        let dir = tempfile::tempdir().unwrap();
        let kit = dir.path().join("shared-kit");
        let app = dir.path().join("app");
        std::fs::create_dir(&kit).unwrap();
        std::fs::create_dir(&app).unwrap();
        std::fs::write(kit.join("Button.qml"), "Item {}").unwrap();
        std::os::unix::fs::symlink(&kit, app.join("components")).unwrap();
        std::os::unix::fs::symlink(&kit, app.join("again")).unwrap();
        assert_eq!(names(&app), ["again/Button.qml", "components/Button.qml"]);
        assert_eq!(
            directory_name(&app.join("components")).as_deref(),
            Some("components")
        );
    }
}
