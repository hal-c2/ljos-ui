//! What a style's manifest says, read off the pages' blocks (doc.rs).
//!
//! Each rule names the words or structure it relies on, so when the docs
//! are rewritten the rule that stopped matching is plain. Rules that find
//! nothing leave the field empty instead of failing: `--check` then shows
//! the loss as a difference, which is what someone has to look at anyway.

use std::collections::BTreeMap;

use ljos_style_manifest::{
    Attached, Behaviour, ConfKey, Control, Enum, EnvVar, Manifest, Method, Property,
};

use crate::{
    doc::{Block, Page, Table, Text},
    styles::{self, Style},
};

/// The pages one manifest is read from.
#[derive(Clone, Copy, Debug)]
pub struct Pages<'a> {
    pub style: &'a Page,
    pub styles: &'a Page,
    pub conf: &'a Page,
    pub env: &'a Page,
}

/// Platforms as the docs write them, with the manifest's names, in the
/// order a manifest lists them.
const PLATFORMS: &[(&str, &str)] = &[
    ("Android", "android"),
    ("iOS", "ios"),
    ("Linux", "linux"),
    ("macOS", "macos"),
    ("Windows", "windows"),
];

/// The types whose properties are a stored value when the docs state a
/// default: what `build.rs` can put in a table with no code written.
const DATA_TYPES: &[&str] = &[
    "bool",
    "color",
    "double",
    "enumeration",
    "int",
    "real",
    "string",
    "url",
];

/// The manifest the docs describe, with the hand fields as a first sync
/// would set them (merge.rs keeps an existing manifest's).
pub fn manifest(
    style: &Style,
    pages: Pages,
    basic: &[String],
    base: &str,
    version: Option<&str>,
) -> Manifest {
    let blocks = &pages.style.blocks;
    let summary = summary(blocks);
    let fallback_style = state_fallback(blocks).unwrap_or_else(|| default_fallback(pages.conf));
    let unsupported = unsupported(blocks);
    let notes = control_notes(blocks);

    let mut controls: Vec<Control> = Vec::new();
    let mut add = |name: &str| {
        if !name.is_empty() && !controls.iter().any(|c| c.name == name) {
            let supported = !unsupported.iter().any(|u| u == name);
            controls.push(Control {
                name: name.to_owned(),
                supported,
                fallback: if supported {
                    String::new()
                } else {
                    fallback_style.clone()
                },
                notes: notes.get(name).cloned().unwrap_or_default(),
            });
        }
    };
    for name in basic {
        add(name);
    }
    // A control the docs name that Basic's set lacks is new in Qt: listing
    // it is how a re-sync shows it.
    let mut extra: Vec<&String> = unsupported.iter().chain(notes.keys()).collect();
    extra.sort();
    for name in extra {
        add(name);
    }

    let (attached, enums) = attached_and_enums(style, blocks);
    let environment = environment(style, &pages, &enums);
    let conf = conf(style, &pages, &enums);

    Manifest {
        style: style.name.to_owned(),
        module: summary
            .get("Import Statement")
            .map(|s| s.trim_start_matches("import ").trim().to_owned())
            .unwrap_or_else(|| format!("QtQuick.Controls.{}", style.name)),
        dialect_module: style.dialect_module.to_owned(),
        qt_version: version
            .map(str::to_owned)
            .or_else(|| pages.style.version.clone())
            .unwrap_or_default(),
        sources: [
            style.page,
            styles::STYLES_PAGE,
            styles::CONF_PAGE,
            styles::ENV_PAGE,
        ]
        .iter()
        .map(|p| format!("{base}{p}"))
        .collect(),
        platforms: platforms(blocks),
        default_on: default_on(style, pages.styles),
        fallback_style,
        since: summary
            .get("Since")
            .map(|s| s.trim_start_matches("Qt ").trim().to_owned())
            .unwrap_or_default(),
        controls,
        attached,
        enums,
        environment,
        conf,
    }
}

/// The page's summary table (`Import Statement:`, `Since:`), by row title.
fn summary(blocks: &[Block]) -> BTreeMap<String, String> {
    let mut rows = BTreeMap::new();
    for b in blocks {
        if let Block::Table(t) = b
            && t.class.contains("alignedsummary")
        {
            for row in &t.rows {
                if let [key, value, ..] = row.as_slice() {
                    rows.insert(
                        key.text.trim_end_matches(':').trim().to_owned(),
                        value.text.clone(),
                    );
                }
            }
        }
    }
    rows
}

/// The blocks under the first heading `matches` accepts, up to the next
/// heading at its level or above.
fn section<'a>(blocks: &'a [Block], matches: impl Fn(&str) -> bool) -> &'a [Block] {
    let Some(start) = blocks
        .iter()
        .position(|b| b.heading().is_some_and(|(_, _, text)| matches(text)))
    else {
        return &[];
    };
    let level = blocks[start].heading().map_or(1, |(l, _, _)| l);
    let rest = &blocks[start + 1..];
    let end = rest
        .iter()
        .position(|b| b.heading().is_some_and(|(l, _, _)| l <= level))
        .unwrap_or(rest.len());
    &rest[..end]
}

fn texts(blocks: &[Block]) -> impl Iterator<Item = &Text> {
    blocks.iter().filter_map(|b| match b {
        Block::Text(t) => Some(t),
        _ => None,
    })
}

fn tables(blocks: &[Block]) -> impl Iterator<Item = &Table> {
    blocks.iter().filter_map(|b| match b {
        Block::Table(t) => Some(t),
        _ => None,
    })
}

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.split(". ").map(str::trim)
}

/// Whether `word` occurs in `text` on its own, not inside a longer word
/// (`iOS` is not in `macOS`).
fn has_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(char::is_alphanumeric) && !after.is_some_and(char::is_alphanumeric)
    })
}

/// "only available for applications running on macOS": the platforms that
/// sentence names, else `all`.
fn platforms(blocks: &[Block]) -> Vec<String> {
    for t in texts(blocks) {
        for s in sentences(&t.text) {
            if s.contains("only") && s.contains("applications running on") {
                let named: Vec<String> = PLATFORMS
                    .iter()
                    .filter(|(word, _)| has_word(s, word))
                    .map(|(_, id)| (*id).to_owned())
                    .collect();
                if !named.is_empty() {
                    return named;
                }
            }
        }
    }
    vec!["all".to_owned()]
}

/// The styles page's "Default Styles" list: `Android: Material Style`.
fn default_on(style: &Style, styles_page: &Page) -> Vec<String> {
    let list = section(&styles_page.blocks, |h| h == "Default Styles");
    let mut on = Vec::new();
    for t in texts(list).filter(|t| t.item) {
        let Some((platform, named)) = t.text.split_once(':') else {
            continue;
        };
        let named = named.trim().trim_end_matches(" Style").trim();
        if named == style.name
            && let Some((_, id)) = PLATFORMS.iter().find(|(word, _)| *word == platform.trim())
        {
            on.push((*id).to_owned());
        }
    }
    on
}

/// The controls the "Current state" section says the style lacks: the ones
/// it links to a control's page.
fn unsupported(blocks: &[Block]) -> Vec<String> {
    let mut names = Vec::new();
    for t in texts(section(blocks, |h| h.eq_ignore_ascii_case("Current state"))) {
        for link in &t.links {
            if link.href.starts_with("qml-qtquick-controls-") && !names.contains(&link.text) {
                names.push(link.text.clone());
            }
        }
    }
    names
}

/// "Those will fall back to use the Fusion Style": the style it links.
fn state_fallback(blocks: &[Block]) -> Option<String> {
    texts(section(blocks, |h| h.eq_ignore_ascii_case("Current state")))
        .filter(|t| t.text.contains("fall back"))
        .flat_map(|t| &t.links)
        .find(|l| l.href.starts_with("qtquickcontrols-") && l.text.ends_with(" Style"))
        .map(|l| l.text.trim_end_matches(" Style").to_owned())
}

/// The conf page's FallbackStyle row: "By default, the Basic style is used."
fn default_fallback(conf: &Page) -> String {
    for t in tables(&conf.blocks) {
        for row in &t.rows {
            if let [key, desc, ..] = row.as_slice()
                && key.text == "FallbackStyle"
                && let Some(at) = desc.text.find("By default, the ")
            {
                let rest = &desc.text[at + "By default, the ".len()..];
                if let Some(name) = rest.split_whitespace().next() {
                    return name.to_owned();
                }
            }
        }
    }
    "Basic".to_owned()
}

/// "Control-Specific Notes": a heading per control, its paragraphs.
fn control_notes(blocks: &[Block]) -> BTreeMap<String, String> {
    let mut notes: BTreeMap<String, String> = BTreeMap::new();
    let mut current: Option<String> = None;
    for b in section(blocks, |h| h == "Control-Specific Notes") {
        match b {
            Block::Heading { text, .. } => current = Some(text.clone()),
            Block::Text(t) => {
                if let Some(name) = &current {
                    let note = notes.entry(name.clone()).or_default();
                    if !note.is_empty() {
                        note.push(' ');
                    }
                    note.push_str(&t.text);
                }
            }
            _ => {}
        }
    }
    notes
}

/// "Owner.name : type", with the docs' `[read-only]` and `[since x.y]`
/// markers taken off.
fn property_proto(text: &str) -> Option<(String, String, String, bool, String)> {
    let mut since = String::new();
    let mut readonly = false;
    let mut plain = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        plain.push_str(&rest[..open]);
        let Some(close) = rest[open..].find(']') else {
            break;
        };
        let marker = rest[open + 1..open + close].trim();
        if marker == "read-only" {
            readonly = true;
        } else if let Some(v) = marker.strip_prefix("since ") {
            since = v.trim_start_matches("Qt ").trim().to_owned();
        }
        rest = &rest[open + close + 1..];
    }
    plain.push_str(rest);
    let (target, ty) = plain.split_once(" : ")?;
    let target = target.split_whitespace().last()?;
    let (owner, name) = target.rsplit_once('.')?;
    Some((
        owner.to_owned(),
        name.to_owned(),
        ty.trim().to_owned(),
        readonly,
        since,
    ))
}

/// "color color(enumeration predefined, enumeration shade)": the name, and
/// the signature with any markers taken off.
fn method_proto(text: &str) -> Option<(String, String)> {
    let signature = match text.find(" [") {
        Some(at) if !text[..at].contains('(') || text[..at].contains(')') => text[..at].trim(),
        _ => text.trim(),
    };
    let head = &signature[..signature.find('(')?];
    let name = head.split_whitespace().last()?;
    let name = name.rsplit('.').next()?;
    Some((name.to_owned(), signature.to_owned()))
}

fn upper_first(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// "Pre-defined Material Colors": `Color`.
fn enum_name_of_heading(heading: &str) -> String {
    let last = heading.split_whitespace().last().unwrap_or(heading);
    let one = last.strip_suffix('s').unwrap_or(last);
    upper_first(one)
}

/// A value list's constants, `Owner.Value`, and the one marked `(default)`.
fn value_list(t: &Table) -> Option<(String, Vec<String>, Option<String>)> {
    if !t.class.contains("valuelist") {
        return None;
    }
    let mut owner = String::new();
    let mut values = Vec::new();
    let mut default = None;
    for row in &t.rows {
        let Some(first) = row.first() else { continue };
        let constant = first.codes.first().unwrap_or(&first.text);
        let Some((o, v)) = constant.rsplit_once('.') else {
            continue;
        };
        if owner.is_empty() {
            owner = o.to_owned();
        }
        values.push(v.to_owned());
        if row.get(1).is_some_and(|d| d.text.contains("(default)")) {
            default = Some(constant.clone());
        }
    }
    (!values.is_empty()).then_some((owner, values, default))
}

fn add_enum(enums: &mut Vec<Enum>, owner: &str, name: &str, values: Vec<String>) {
    match enums
        .iter_mut()
        .find(|e| e.owner == owner && e.name == name)
    {
        Some(e) => {
            for v in values {
                if !e.values.contains(&v) {
                    e.values.push(v);
                }
            }
        }
        None => enums.push(Enum {
            owner: owner.to_owned(),
            name: name.to_owned(),
            values,
        }),
    }
}

/// The attached type's properties and methods, from the summary lists and
/// the detailed documentation, and every enumeration the page lists.
fn attached_and_enums(style: &Style, blocks: &[Block]) -> (Vec<Attached>, Vec<Enum>) {
    let mut attached: Vec<Attached> = Vec::new();
    let mut enums: Vec<Enum> = Vec::new();
    let mut heading = String::new();
    let mut i = 0;
    while i < blocks.len() {
        match &blocks[i] {
            Block::Heading { text, .. } => heading = text.clone(),
            Block::Proto {
                text,
                method: false,
            } => {
                if let Some((owner, name, ty, readonly, since)) = property_proto(text) {
                    let end = blocks[i + 1..]
                        .iter()
                        .position(|b| {
                            matches!(b, Block::Proto { .. } | Block::Heading { level: 1 | 2, .. })
                        })
                        .map_or(blocks.len(), |p| i + 1 + p);
                    let mut p = property(name, ty, readonly, since, &blocks[i + 1..end]);
                    if let Some((enum_owner, values, default)) =
                        tables(&blocks[i + 1..end]).find_map(value_list)
                    {
                        add_enum(&mut enums, &enum_owner, &upper_first(&p.name), values);
                        if p.default.is_empty()
                            && let Some(d) = default
                        {
                            p.default = d;
                        }
                    }
                    p.behaviour = first_behaviour(&p);
                    entry(&mut attached, &owner).properties.push(p);
                    i = end;
                    continue;
                }
            }
            Block::Proto { text, method: true } => {
                if let Some((name, signature)) = method_proto(text) {
                    let owner = attached
                        .first()
                        .map_or(style.name, |a| a.name.as_str())
                        .to_owned();
                    let methods = &mut entry(&mut attached, &owner).methods;
                    if !methods.iter().any(|m| m.signature == signature) {
                        methods.push(Method { name, signature });
                    }
                }
            }
            Block::Table(t) => {
                if let Some((owner, values, _)) = value_list(t) {
                    add_enum(&mut enums, &owner, &enum_name_of_heading(&heading), values);
                }
            }
            Block::Text(_) => {}
        }
        i += 1;
    }

    // A property the summary lists that has no documentation of its own
    // still belongs in the manifest; its type is the summary's.
    let owner = attached
        .first()
        .map_or(style.name, |a| a.name.as_str())
        .to_owned();
    for t in texts(section(blocks, |h| h == "Attached Properties")).filter(|t| t.item) {
        let Some((name, ty)) = t.text.split_once(" : ") else {
            continue;
        };
        let name = name.trim().rsplit('.').next().unwrap_or_default();
        let a = entry(&mut attached, &owner);
        if !name.is_empty() && !a.properties.iter().any(|p| p.name == name) {
            let mut p = property(
                name.to_owned(),
                ty.trim().to_owned(),
                false,
                String::new(),
                &[],
            );
            p.behaviour = first_behaviour(&p);
            a.properties.push(p);
        }
    }
    for t in texts(section(blocks, |h| h == "Attached Methods")).filter(|t| t.item) {
        if let Some((name, signature)) = method_proto(&t.text) {
            let a = entry(&mut attached, &owner);
            if !a.methods.iter().any(|m| m.name == name) {
                a.methods.push(Method { name, signature });
            }
        }
    }
    (attached, enums)
}

fn entry<'a>(attached: &'a mut Vec<Attached>, name: &str) -> &'a mut Attached {
    match attached.iter().position(|a| a.name == name) {
        Some(at) => &mut attached[at],
        None => {
            attached.push(Attached {
                name: name.to_owned(),
                ..Attached::default()
            });
            attached.last_mut().expect("just pushed")
        }
    }
}

/// A property from its documentation's paragraphs: "The default value is
/// …", "The value is (not) propagated to children", "This property was
/// added in Qt x.y".
fn property(name: String, ty: String, readonly: bool, since: String, docs: &[Block]) -> Property {
    let mut p = Property {
        name,
        r#type: ty,
        readonly,
        since,
        ..Property::default()
    };
    for t in texts(docs) {
        for s in sentences(&t.text) {
            if let Some(rest) = s.strip_prefix("The default value is ") {
                // The code span when there is one (`Material.Pink`), else
                // the words as written ("theme-specific (light or dark)").
                let code = t.codes.iter().find(|c| rest.contains(c.as_str()));
                p.default = code
                    .cloned()
                    .unwrap_or_else(|| rest.trim_end_matches('.').to_owned());
            } else if s.contains("propagated to children") {
                p.inherits = !s.contains("not propagated");
            } else if let Some(rest) = s.strip_prefix("This property was added in Qt ") {
                p.since = rest.trim_end_matches('.').trim().to_owned();
            }
        }
    }
    p
}

/// What a first sync guesses: a stated, plain default is data; one the
/// docs call control- or theme-specific needs code.
fn first_behaviour(p: &Property) -> Behaviour {
    let plain = DATA_TYPES.contains(&p.r#type.as_str());
    let stated = !p.default.is_empty() && !p.default.contains("specific");
    if plain && stated {
        Behaviour::Data
    } else {
        Behaviour::Hand
    }
}

/// "Variable | Description" tables, split into environment variables
/// (`QT_…`) and conf keys.
fn variable_rows(t: &Table) -> impl Iterator<Item = (&str, &str)> {
    let is_vars = t.header.first().is_some_and(|h| h == "Variable");
    t.rows
        .iter()
        .filter(move |_| is_vars)
        .filter_map(|row| match row.as_slice() {
            [name, desc, ..] => Some((name.text.as_str(), desc.text.as_str())),
            _ => None,
        })
}

/// The values a variable's description allows, as the docs state them.
fn values_of(desc: &str, owner: &str, enums: &[Enum]) -> String {
    for s in sentences(desc) {
        if s.contains("The value can be") {
            let quoted: Vec<&str> = s.split('"').skip(1).step_by(2).collect();
            if quoted.len() >= 2 {
                return quoted.join(", ");
            }
        }
    }
    if desc.contains("one of the available themes")
        && let Some(e) = enums.iter().find(|e| e.owner == owner && e.name == "Theme")
    {
        return e.values.join(", ");
    }
    if desc.contains("any color") {
        return "color".to_owned();
    }
    for marker in ["Available values:", "Available pre-defined weights:"] {
        if let Some(at) = desc.find(marker) {
            return desc[at + marker.len()..]
                .trim()
                .trim_end_matches('.')
                .to_owned();
        }
    }
    if desc.contains("0 or 1") {
        return "0, 1".to_owned();
    }
    String::new()
}

fn environment(style: &Style, pages: &Pages, enums: &[Enum]) -> Vec<EnvVar> {
    let mut vars: Vec<EnvVar> = Vec::new();
    let mut add = |name: &str, values: String, desc: &str| {
        if !vars.iter().any(|v| v.name == name) {
            vars.push(EnvVar {
                name: name.to_owned(),
                values,
                description: desc.to_owned(),
            });
        }
    };
    // How the style is chosen: QT_QUICK_CONTROLS_STYLE names it.
    for t in tables(&pages.env.blocks) {
        for (name, desc) in variable_rows(t) {
            if name == "QT_QUICK_CONTROLS_STYLE" {
                add(name, style.name.to_owned(), desc);
            }
        }
    }
    for t in tables(&pages.style.blocks) {
        for (name, desc) in variable_rows(t).filter(|(n, _)| n.starts_with("QT_")) {
            add(name, values_of(desc, style.name, enums), desc);
        }
    }
    // The environment page's own list of the style's variables, which a
    // style page may not repeat.
    let infix = format!("_{}_", style.name.to_uppercase());
    for t in tables(&pages.env.blocks) {
        for (name, desc) in variable_rows(t).filter(|(n, _)| n.contains(&infix)) {
            add(name, values_of(desc, style.name, enums), desc);
        }
    }
    vars
}

fn conf(style: &Style, pages: &Pages, enums: &[Enum]) -> Vec<ConfKey> {
    let mut keys: Vec<ConfKey> = Vec::new();
    let mut add = |group: &str, key: String, values: String, desc: &str| {
        if !keys.iter().any(|k| k.group == group && k.key == key) {
            keys.push(ConfKey {
                group: group.to_owned(),
                key,
                values,
                description: desc.to_owned(),
            });
        }
    };
    let conf = &pages.conf.blocks;
    // How the style is chosen: `[Controls] Style=<name>`.
    for t in tables(section(conf, |h| h == "Controls Section")) {
        for (key, desc) in variable_rows(t).filter(|(k, _)| *k == "Style") {
            add("Controls", key.to_owned(), style.name.to_owned(), desc);
        }
    }
    // The style page's "Configuration File" table, then the conf page's
    // section of the style, which may list more.
    for t in tables(section(&pages.style.blocks, |h| h == "Configuration File")) {
        for (key, desc) in variable_rows(t).filter(|(k, _)| !k.starts_with("QT_")) {
            add(
                style.name,
                key.to_owned(),
                values_of(desc, style.name, enums),
                desc,
            );
        }
    }
    let own = format!("{} Section", style.name);
    for t in tables(section(conf, |h| h == own)) {
        for (key, desc) in variable_rows(t) {
            add(
                style.name,
                key.to_owned(),
                values_of(desc, style.name, enums),
                desc,
            );
        }
    }
    // "The default font can be specified in a Font sub-group in each
    // style's section": every style reads these.
    for t in tables(section(conf, |h| h == "Font Configuration")) {
        for (key, desc) in variable_rows(t) {
            add(
                style.name,
                format!("Font\\{key}"),
                values_of(desc, style.name, enums),
                desc,
            );
        }
    }
    // "The default palette can be configured for each style": a colour per
    // palette role, which the page leaves to the Palette type's.
    let palette = section(conf, |h| h == "Palette Configuration");
    if let Some(t) = texts(palette).next() {
        add(
            style.name,
            "Palette\\<Role>".to_owned(),
            "color".to_owned(),
            &t.text,
        );
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc;

    fn style(id: &str) -> &'static Style {
        styles::find(id).unwrap()
    }

    const STATE: &str = r#"<div class="mainContent">
      <table class="alignedsummary"><tr><td> Import Statement:</td><td> import QtQuick.Controls.FluentWinUI3</td></tr>
      <tr><td> Since:</td><td> Qt 6.8</td></tr></table>
      <p>The FluentWinUI3 style is not a native style and can be run on all supported platforms.</p>
      <h3 id="current-state">Current state</h3>
      <p>Those controls are: <a href="qml-qtquick-controls-dial.html">Dial</a>, and
      <a href="qml-qtquick-controls-tumbler.html">Tumbler</a>. Those will fall back to use the
      <a href="qtquickcontrols-fusion.html">Fusion Style</a>.</p>
      <h3 id="customization">Customization</h3>
      </div>"#;

    const STYLES_PAGE: &str = r#"<div class="mainContent"><h3>Default Styles</h3>
      <ul><li>Android: <a href="qtquickcontrols-material.html">Material Style</a></li>
      <li>macOS: <a href="qtquickcontrols-macos.html">macOS Style</a></li></ul></div>"#;

    const CONF: &str = r#"<div class="mainContent">
      <h2>Controls Section</h2>
      <table class="generic"><tr><th>Variable</th><th>Description</th></tr>
      <tr><td>Style</td><td>Specifies the style.</td></tr>
      <tr><td>FallbackStyle</td><td>Specifies the fallback. By default, the Basic style is used.</td></tr></table>
      <h2>Font Configuration</h2>
      <table class="generic"><tr><th>Variable</th><th>Description</th></tr>
      <tr><td>Family</td><td>The font family.</td></tr>
      <tr><td>Style</td><td>The style. Available values: StyleNormal, StyleItalic.</td></tr></table>
      <h2>Palette Configuration</h2><p>The default palette can be configured for each style.</p>
      </div>"#;

    const ENV: &str = r#"<div class="mainContent">
      <table class="generic"><tr><th>Variable</th><th>Description</th></tr>
      <tr><td>QT_QUICK_CONTROLS_STYLE</td><td>Specifies the default style.</td></tr></table>
      <p>Material style specific environment variables:</p>
      <table class="generic"><tr><th>Variable</th><th>Description</th></tr>
      <tr><td>QT_QUICK_CONTROLS_MATERIAL_VARIANT</td><td>Specifies the variant. The value can be "Normal" or "Dense".</td></tr></table>
      </div>"#;

    const MATERIAL: &str = r##"<html><head><title>Material Style | Qt 6.12.1</title></head><body><div class="mainContent">
      <p>The style runs on any platform.</p>
      <h2>Attached Properties</h2>
      <ul><li><a href="#a"><b>accent</b></a> : color</li><li><a href="#d"><b>dialogColor</b></a> : color</li></ul>
      <h3>Pre-defined Material Colors</h3>
      <table class="valuelist"><tr><th>Constant</th><th>Description</th></tr>
      <tr><td><code>Material.Red</code></td><td>#F44336</td></tr>
      <tr><td><code>Material.Pink</code></td><td>#E91E63 (default accent)</td></tr></table>
      <table class="valuelist"><tr><th>Constant</th><th>Description</th></tr>
      <tr><td><code>Material.Red</code></td><td>#EF9A9A</td></tr></table>
      <h3>Control-Specific Notes</h3>
      <h4>TextArea</h4><p>TextArea supports two containerStyles.</p>
      <h2>Attached Property Documentation</h2>
      <div class="qmlproto"><table class="qmlname"><tr><td class="tblQmlPropNode"><p>Material.accent : color</p></td></tr></table></div>
      <p>The value is propagated to children.</p>
      <p>The default value is <code>Material.Pink</code>.</p>
      <div class="qmlproto"><table class="qmlname"><tr><td class="tblQmlPropNode"><p>Material.theme : enumeration</p></td></tr></table></div>
      <p>The value is propagated to children.</p>
      <table class="valuelist"><tr><th>Constant</th><th>Description</th></tr>
      <tr><td><code>Material.Light</code></td><td>Light theme (default)</td></tr>
      <tr><td><code>Material.Dark</code></td><td>Dark theme</td></tr></table>
      <div class="qmlproto"><table class="qmlname"><tr><td class="tblQmlPropNode"><p>Material.elevation : int</p></td></tr></table></div>
      <p>The value is not propagated to children.</p><p>The default value is control-specific.</p>
      <p>This property was added in Qt 6.5.</p>
      <h2>Attached Method Documentation</h2>
      <div class="qmlproto"><table class="qmlname"><tr><td class="tblQmlFuncNode"><p>color color(enumeration predefined, enumeration shade)</p></td></tr></table></div>
      <h4>Environment Variables</h4>
      <table class="generic"><tr><th>Variable</th><th>Description</th></tr>
      <tr><td>QT_QUICK_CONTROLS_MATERIAL_THEME</td><td>The value can be one of the available themes, for example "Dark".</td></tr></table>
      </div></body></html>"##;

    fn read(style_html: &str, id: &str, basic: &[&str]) -> Manifest {
        let (s, st, c, e) = (
            doc::parse(style_html),
            doc::parse(STYLES_PAGE),
            doc::parse(CONF),
            doc::parse(ENV),
        );
        let pages = Pages {
            style: &s,
            styles: &st,
            conf: &c,
            env: &e,
        };
        let basic: Vec<String> = basic.iter().map(|s| (*s).to_owned()).collect();
        manifest(style(id), pages, &basic, "https://doc.qt.io/qt-6/", None)
    }

    #[test]
    fn current_state_names_the_unsupported_controls_and_their_fallback() {
        let m = read(STATE, "fluentwinui3", &["Button", "Dial"]);
        assert_eq!(m.module, "QtQuick.Controls.FluentWinUI3");
        assert_eq!(m.since, "6.8");
        assert_eq!(m.fallback_style, "Fusion");
        assert_eq!(m.platforms, ["all"]);
        assert!(m.control("Button").unwrap().supported);
        let dial = m.control("Dial").unwrap();
        assert!(!dial.supported);
        assert_eq!(dial.fallback, "Fusion");
        // Not in Basic's set: listed, so the gap shows.
        assert!(!m.control("Tumbler").unwrap().supported);
    }

    #[test]
    fn a_page_limited_to_platforms_names_them() {
        let page = r#"<p>It is made available only for applications running on macOS and iOS and should look the same.</p>"#;
        let m = read(page, "ios", &[]);
        assert_eq!(m.platforms, ["ios", "macos"]);
        let m = read(
            r#"<p>It is only available for applications running on macOS.</p>"#,
            "macos",
            &[],
        );
        assert_eq!(m.platforms, ["macos"]);
        assert_eq!(m.default_on, ["macos"]);
        // No current state: Basic, as the conf page's FallbackStyle says.
        assert_eq!(m.fallback_style, "Basic");
    }

    #[test]
    fn reads_the_attached_type() {
        let m = read(MATERIAL, "material", &["TextArea"]);
        assert_eq!(m.qt_version, "6.12");
        assert_eq!(m.default_on, ["android"]);
        assert_eq!(
            m.control("TextArea").unwrap().notes,
            "TextArea supports two containerStyles."
        );
        let a = m.attached("Material").unwrap();
        let names: Vec<&str> = a.properties.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["accent", "theme", "elevation", "dialogColor"]);
        let accent = &a.properties[0];
        assert_eq!(
            (accent.default.as_str(), accent.inherits),
            ("Material.Pink", true)
        );
        assert_eq!(accent.behaviour, Behaviour::Data);
        let theme = &a.properties[1];
        assert_eq!(theme.default, "Material.Light");
        let elevation = &a.properties[2];
        assert_eq!(
            (elevation.inherits, elevation.since.as_str()),
            (false, "6.5")
        );
        assert_eq!(elevation.behaviour, Behaviour::Hand);
        assert_eq!(a.methods[0].name, "color");
        assert_eq!(
            a.methods[0].signature,
            "color color(enumeration predefined, enumeration shade)"
        );
        assert_eq!(
            m.enumeration("Material", "Color").unwrap().values,
            ["Red", "Pink"]
        );
        assert_eq!(
            m.enumeration("Material", "Theme").unwrap().values,
            ["Light", "Dark"]
        );
    }

    #[test]
    fn reads_environment_and_conf() {
        let m = read(MATERIAL, "material", &[]);
        let env: Vec<(&str, &str)> = m
            .environment
            .iter()
            .map(|e| (e.name.as_str(), e.values.as_str()))
            .collect();
        assert_eq!(
            env,
            [
                ("QT_QUICK_CONTROLS_STYLE", "Material"),
                ("QT_QUICK_CONTROLS_MATERIAL_THEME", "Light, Dark"),
                ("QT_QUICK_CONTROLS_MATERIAL_VARIANT", "Normal, Dense"),
            ]
        );
        let conf: Vec<(&str, &str, &str)> = m
            .conf
            .iter()
            .map(|c| (c.group.as_str(), c.key.as_str(), c.values.as_str()))
            .collect();
        assert_eq!(
            conf,
            [
                ("Controls", "Style", "Material"),
                ("Material", "Font\\Family", ""),
                ("Material", "Font\\Style", "StyleNormal, StyleItalic"),
                ("Material", "Palette\\<Role>", "color"),
            ]
        );
    }

    #[test]
    fn protos_lose_their_markers() {
        let p = property_proto("Material.shade : int [read-only] [since 6.6]").unwrap();
        let s = |s: &str| s.to_owned();
        assert_eq!(p, (s("Material"), s("shade"), s("int"), true, s("6.6")));
        let m = method_proto("color shade(color color, enumeration shade) [since 6.6]").unwrap();
        assert_eq!(
            m,
            (s("shade"), s("color shade(color color, enumeration shade)"))
        );
    }
}
