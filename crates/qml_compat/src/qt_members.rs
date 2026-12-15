//! The members of Qt's `Qt` global, each where Ljós's API has it
//! (docs/DIALECT.md §4.3.1): `Qt.point(…)` is `point(…)`, `Qt.callLater(…)`
//! `later(…)`, `Qt.darker(c, 2)` `Color.of(c).darker(2)`, `Qt.platform`
//! `App.platform`, `Qt.AlignLeft` `Align.Left`, and `Qt.red` where it goes to
//! a `color` is `"red"`.
//!
//! A file of Ljós's API has no `Qt`, so a file is lowered only when every
//! member of `Qt` it uses is lowered; one that keeps a member stays Qt's
//! whole and says which ([`Members::settle`]). A member is lowered only where
//! the name it becomes can be nothing else: the new name is a free name of
//! the lowered file, found after everything the file has in sight, so
//! anything in sight of that name would take it.
//! DECISION: the pass cannot see every name in sight, so a name is free
//! only when it is no other word of the file (outside a property's type), no
//! member of a type the file's objects are, no name a file beside it
//! declares on the root it is built on, and, for a name in lower case, the
//! file has no object whose type the pass does not know and no delegate,
//! whose model's roles would come first. A capitalised name (`App`) is never
//! a member or a role, but may be a type of a directory the file imports by
//! path or of a module of the project it imports: it is free only where the
//! project knows every type of each and none is called so
//! ([`Locals::imports_type`](crate::Locals::imports_type)).
//! A project lowers a file again when a file of a name the pass gives comes
//! beside it, or into a directory it imports, or goes ([`introduced`]).

use std::ops::Range;

use qt_types::{Type, ljos_enums};

use crate::bindings::Bindings;
use crate::rules::font::SCREEN;
use crate::{Cause, Font, Hider, Kept, Native, Natives};

const APP: &str = "App";
const COLOR: &str = "Color";
const FONT: &str = "Font";
const LOCALE: &str = "Locale";
const COMPONENT: &str = "Component";

/// The makers `Ljos.Core` calls as `Qt` does.
const SAME: &[&str] = &[
    "point",
    "size",
    "rect",
    "vector2d",
    "vector3d",
    "vector4d",
    "quaternion",
    "matrix4x4",
    "rgba",
    "hsla",
    "hsva",
];

/// The members `App` has under Qt's name.
const ON_APP: &[&str] = &["platform", "openUrlExternally", "quit", "inputMethod"];

/// A colour's own methods `Qt` takes the colour of first:
/// `Qt.darker(c, 2)` is `Color.of(c).darker(2)`.
const OF_COLOUR: &[(&str, &str)] = &[
    ("darker", "darker"),
    ("lighter", "lighter"),
    ("tint", "tint"),
    ("alpha", "alpha"),
    ("colorEqual", "equals"),
];

/// Qt's colours by name, as a `color` is written in Ljós's API: the name
/// where the SVG colour of it is Qt's, and the number otherwise
/// (`Qt.green` is `#00ff00`, the SVG `green` `#008000`).
const COLOURS: &[(&str, &str)] = &[
    ("black", "\"black\""),
    ("white", "\"white\""),
    ("red", "\"red\""),
    ("blue", "\"blue\""),
    ("cyan", "\"cyan\""),
    ("magenta", "\"magenta\""),
    ("yellow", "\"yellow\""),
    ("transparent", "\"transparent\""),
    ("green", "\"#00ff00\""),
    ("darkGray", "\"#808080\""),
    ("gray", "\"#a0a0a4\""),
    ("lightGray", "\"#c0c0c0\""),
    ("darkRed", "\"#800000\""),
    ("darkGreen", "\"#008000\""),
    ("darkBlue", "\"#000080\""),
    ("darkCyan", "\"#008080\""),
    ("darkMagenta", "\"#800080\""),
    ("darkYellow", "\"#808000\""),
];

/// Where a member of `Qt` is in Ljós's API, as `ljos check` names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Where {
    /// `text` (`Align.Left`, `later`, `App.platform`) of `module`
    /// (`Ljos.Ui`, `Ljos.Core`).
    Home { text: String, module: &'static str },
    /// A colour of Qt's, which is its name where it goes to a `color`.
    Colour { text: &'static str },
    /// Ljós's API has none yet.
    Nowhere,
}

/// Where `Qt.<member>` is in Ljós's API.
pub fn where_is(member: &str) -> Where {
    let core = |text: String| Where::Home {
        text,
        module: "Ljos.Core",
    };
    if let Some(home) = ljos_enums::home(member) {
        return Where::Home {
            text: home.to_string(),
            module: "Ljos.Ui",
        };
    }
    if let Some((_, text)) = COLOURS.iter().find(|(name, _)| *name == member) {
        return Where::Colour { text };
    }
    if SAME.contains(&member) {
        return core(member.to_owned());
    }
    if ON_APP.contains(&member) {
        return core(format!("{APP}.{member}"));
    }
    if let Some((_, method)) = OF_COLOUR.iter().find(|(name, _)| *name == member) {
        return core(format!("{COLOR}.of(…).{method}"));
    }
    core(
        match member {
            "callLater" => "later",
            "resolvedUrl" => "url",
            "createComponent" => "Component.load",
            "createQmlObject" => "Component.createFromText",
            "binding" => "bind",
            "color" => "Color.of",
            "font" => "Font.of",
            "fontFamilies" => "Font.families",
            "locale" => "Locale.current",
            "formatDate" => "Locale.current.formatDate",
            "formatTime" => "Locale.current.formatTime",
            "formatDateTime" => "Locale.current.formatDateTime",
            "application" => "App",
            "uiLanguage" => "App.language",
            "styleHints" => "App.hints",
            _ => return Where::Nowhere,
        }
        .to_owned(),
    )
}

/// The name lowering `Qt.member` brings into the file that a file beside it
/// could have: a file of that name beside it would take it, so the project
/// lowers the file again when one comes or goes.
pub(crate) fn introduced(member: &str) -> Option<&'static str> {
    if let Some(home) = ljos_enums::home(member) {
        return Some(home.ty.split_once('.').map_or(home.ty, |(ty, _)| ty));
    }
    if ON_APP.contains(&member) || matches!(member, "application" | "uiLanguage" | "styleHints") {
        return Some(APP);
    }
    if member == "color" || OF_COLOUR.iter().any(|(name, _)| *name == member) {
        return Some(COLOR);
    }
    match member {
        "font" | "fontFamilies" => Some(FONT),
        "locale" | "formatDate" | "formatTime" | "formatDateTime" => Some(LOCALE),
        "createComponent" | "createQmlObject" => Some(COMPONENT),
        _ => None,
    }
}

/// A call of a member of `Qt`, as [`Members::qt`] is told of it.
#[derive(Clone, Debug)]
pub(crate) struct Call {
    /// The span of each argument; `None` for a spread.
    pub(crate) arguments: Vec<Option<Range<usize>>>,
    /// Whether each argument is written as a string.
    pub(crate) texts: Vec<bool>,
    /// Whether each argument is written as the number 0.
    pub(crate) zeros: Vec<bool>,
    /// Which of `Locale.LongFormat`, `ShortFormat` and `NarrowFormat` each
    /// argument is written as, if one.
    pub(crate) locale_formats: Vec<Option<LocaleFormat>>,
    /// The whole call, `Qt.darker(c, 2)`.
    pub(crate) span: Range<usize>,
}

/// A key of Qt's `Locale.FormatType`, handed to `Qt.formatDate` and the
/// rest as a format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LocaleFormat {
    Long,
    Short,
    Narrow,
}

/// The key `name` of Qt's `Locale.FormatType`, if it is one.
pub(crate) fn locale_format(name: &str) -> Option<LocaleFormat> {
    match name {
        "LongFormat" => Some(LocaleFormat::Long),
        "ShortFormat" => Some(LocaleFormat::Short),
        "NarrowFormat" => Some(LocaleFormat::Narrow),
        _ => None,
    }
}

/// The pattern that writes what `Qt.{member}(d, Locale.{format})` does,
/// in the C locale whose names Qt's text dates use.
// Qt 6.11: `Qt.formatDate` and the rest read a `Locale.FormatType` as the
// `Qt.DateFormat` of the same number, so `LongFormat` (0) is
// `Qt.TextDate`, `ShortFormat` (1) `Qt.ISODate`, and `NarrowFormat` (2),
// a format Qt 6 no longer has, writes nothing. Measured with qml6.
fn locale_format_pattern(member: &str, format: LocaleFormat) -> Option<&'static str> {
    Some(match (member, format) {
        ("formatTime", LocaleFormat::Long | LocaleFormat::Short) => "HH:mm:ss",
        ("formatDate", LocaleFormat::Short) => "yyyy-MM-dd",
        ("formatDate", LocaleFormat::Long) => "ddd MMM d yyyy",
        ("formatDateTime", LocaleFormat::Short) => "yyyy-MM-dd'T'HH:mm:ss",
        ("formatDateTime", LocaleFormat::Long) => "ddd MMM d HH:mm:ss yyyy",
        _ => return None,
    })
}

/// One `Qt.member` of the file.
#[derive(Debug)]
struct Use {
    /// Where `Qt` is, which a kept file points at.
    at: usize,
    member: String,
    lowered: Result<Lowered, Cause>,
    /// A font's `pointSize`, lowered to `Screen.points(…)`, not a member of
    /// `Qt`: what hides `Screen` says so.
    points: bool,
}

/// What lowering one member changes, and the name it brings in.
#[derive(Debug)]
struct Lowered {
    changes: Vec<(Range<usize>, String)>,
    /// The name it becomes, which must be free; none for a colour's name.
    name: Option<&'static str>,
}

/// What the pass gathers, over the file, to lower its members of `Qt`.
#[derive(Debug, Default)]
pub(crate) struct Members {
    uses: Vec<Use>,
    /// The types of the file's objects, whose members are in sight.
    types: Vec<&'static Type>,
    /// Where the types of the properties the file declares are written:
    /// `point` of `property point at` is no name in sight.
    typed: Vec<Range<usize>>,
    /// The names of the properties and functions the file declares.
    declared: Vec<String>,
    /// A script of the file binds `Component` itself, so no word of that
    /// name is surely the component type.
    component_bound: bool,
    /// A script of the file binds `Font` itself, so `Font.Bold` may not be
    /// the font type's.
    font_bound: bool,
    /// The values that go to a `color`.
    colours: Vec<Range<usize>>,
    /// The file has a delegate, whose model's roles are in sight.
    delegate: bool,
    /// The first of the file's objects whose type the pass does not know,
    /// by the name it is written as.
    unknown: Option<String>,
    /// The program's own types of the file's objects, whose members are in
    /// sight as their description has them.
    natives: Vec<Native>,
    /// Where `Qt` is in `Qt.application.member`: the application read
    /// off, where `App` is it.
    read_off: Vec<usize>,
}

impl Members {
    /// Whether `Qt` at `at` is a use already told of: `Qt.application` of
    /// `Qt.application.name`, or the callee of a call told of.
    pub(crate) fn has(&self, at: usize) -> bool {
        self.uses.iter().any(|u| u.at == at)
    }

    /// `Qt.application.member` with `Qt` at `qt`: a member read off the
    /// application, told of before `Qt.application` is.
    pub(crate) fn read_off(&mut self, qt: usize) {
        self.read_off.push(qt);
    }

    /// `Qt.member`, read as `whole`, at `qt` (the span of `Qt`) and `at`
    /// (that of the member's name), and the call it is the callee of.
    pub(crate) fn qt(
        &mut self,
        whole: Range<usize>,
        qt: Range<usize>,
        member: &str,
        at: Range<usize>,
        call: Option<Call>,
    ) {
        if self.has(qt.start) {
            return;
        }
        let lowered = self.lowered(&whole, &qt, member, &at, call.as_ref());
        self.uses.push(Use {
            at: qt.start,
            member: member.to_owned(),
            lowered,
            points: false,
        });
    }

    fn lowered(
        &self,
        whole: &Range<usize>,
        qt: &Range<usize>,
        member: &str,
        at: &Range<usize>,
        call: Option<&Call>,
    ) -> Result<Lowered, Cause> {
        let named = |text: String, name: &'static str| Lowered {
            changes: vec![(qt.start..at.end, text)],
            name: Some(name),
        };
        if let Some(home) = ljos_enums::home(member) {
            let ty = home.ty.split_once('.').map_or(home.ty, |(ty, _)| ty);
            return Ok(named(home.to_string(), ty));
        }
        if let Some((_, text)) = COLOURS.iter().find(|(name, _)| *name == member) {
            return if self.colours.contains(whole) {
                Ok(Lowered {
                    changes: vec![(whole.clone(), (*text).to_owned())],
                    name: None,
                })
            } else {
                Err(Cause::QtColourNumber {
                    name: member.to_owned(),
                })
            };
        }
        if let Some(name) = SAME.iter().find(|name| **name == member) {
            return Ok(named((*name).to_owned(), name));
        }
        if member == "exit" {
            // The host quits as for `quit()` and does not take the code:
            // only an exit that says all went well keeps its meaning.
            return match call {
                Some(call) if call.zeros.as_slice() == [true] => Ok(Lowered {
                    changes: vec![(qt.clone(), APP.to_owned())],
                    name: Some(APP),
                }),
                _ => Err(Cause::QtExitCode),
            };
        }
        if ON_APP.contains(&member) {
            return Ok(Lowered {
                changes: vec![(qt.clone(), APP.to_owned())],
                name: Some(APP),
            });
        }
        if let Some((_, method)) = OF_COLOUR.iter().find(|(name, _)| *name == member) {
            // `Qt.darker(c, 2)` is `Color.of(c).darker(2)`: what is written
            // between the two is left, so a member of `Qt` in `c` is
            // lowered too.
            let Some(call) = call else {
                return Err(Cause::QtNoHome {
                    member: member.to_owned(),
                });
            };
            let arguments: Option<Vec<Range<usize>>> = call.arguments.iter().cloned().collect();
            let Some(arguments) = arguments.filter(|a| !a.is_empty()) else {
                return Err(Cause::QtNoHome {
                    member: member.to_owned(),
                });
            };
            let first = &arguments[0];
            let rest = arguments.get(1).map_or(call.span.end - 1, |a| a.start);
            return Ok(Lowered {
                changes: vec![
                    (qt.start..first.start, format!("{COLOR}.of(")),
                    (first.end..rest, format!(").{method}(")),
                ],
                name: Some(COLOR),
            });
        }
        Ok(match member {
            "callLater" => named("later".into(), "later"),
            "binding" => named("bind".into(), "bind"),
            "color" => named(format!("{COLOR}.of"), COLOR),
            "font" => named(format!("{FONT}.of"), FONT),
            "fontFamilies" => named(format!("{FONT}.families"), FONT),
            // A locale's `formatDate` reads a number as a Locale.FormatType,
            // where `Qt.formatDate` reads it as a Qt.DateFormat, and takes
            // no locale: only a format written as a string, or none, keeps
            // its meaning.
            "formatDate" | "formatTime" | "formatDateTime" => match call {
                Some(call)
                    if call.arguments.len() == 1 && call.arguments[0].is_some()
                        || call.arguments.len() == 2
                            && call.arguments[0].is_some()
                            && call.texts[1] =>
                {
                    named(format!("{LOCALE}.current.{member}"), LOCALE)
                }
                Some(call)
                    if call.arguments.len() == 2
                        && call.arguments[0].is_some()
                        && let Some(Some(format)) = call.locale_formats.get(1)
                        && let Some(pattern) = locale_format_pattern(member, *format)
                        && let Some(argument) = call.arguments[1].clone() =>
                {
                    let mut lowered = named(format!("{LOCALE}.named(\"C\").{member}"), LOCALE);
                    lowered.changes.push((argument, format!("\"{pattern}\"")));
                    lowered
                }
                _ => {
                    return Err(Cause::QtFormatNotText {
                        member: member.to_owned(),
                    });
                }
            },
            // `App` is the application's members, not its object: a
            // `Connections` target or a value handed on would not be it.
            "application" if self.read_off.contains(&qt.start) => named(APP.into(), APP),
            "application" => return Err(Cause::QtApplicationWhole),
            "uiLanguage" => named(format!("{APP}.language"), APP),
            "styleHints" => named(format!("{APP}.hints"), APP),
            // Qt 6 resolves `Qt.resolvedUrl(u, ctx)` against the file of
            // ctx's component, and `url` takes one argument; a spread or the
            // bare function may carry a context.
            "resolvedUrl" => match call {
                Some(call) if matches!(call.arguments.as_slice(), [Some(_)]) => {
                    named("url".into(), "url")
                }
                Some(_) => return Err(Cause::QtResolvedAgainst),
                None => {
                    return Err(Cause::QtNoHome {
                        member: member.to_owned(),
                    });
                }
            },
            // `Component.load` and `Component.createFromText` read an
            // address from the file the script is written in, as `Qt`'s
            // makers do; a mode, a parent, a module or a spread has no
            // home yet.
            "createComponent" | "createQmlObject" => {
                let Some(call) = call else {
                    return Err(Cause::QtNoHome {
                        member: member.to_owned(),
                    });
                };
                let takes = match member {
                    "createComponent" => 1..=1,
                    _ => 2..=3,
                };
                if !takes.contains(&call.arguments.len())
                    || call.arguments.iter().any(Option::is_none)
                {
                    return Err(Cause::QtMakerArguments {
                        member: member.to_owned(),
                    });
                }
                let method = match member {
                    "createComponent" => "load",
                    _ => "createFromText",
                };
                named(format!("{COMPONENT}.{method}"), COMPONENT)
            }
            "locale" => match call {
                Some(call) if call.arguments.is_empty() => Lowered {
                    changes: vec![(call.span.clone(), format!("{LOCALE}.current"))],
                    name: Some(LOCALE),
                },
                Some(call) if matches!(call.arguments.as_slice(), [Some(_)]) => {
                    named(format!("{LOCALE}.named"), LOCALE)
                }
                _ => {
                    return Err(Cause::QtNoHome {
                        member: member.to_owned(),
                    });
                }
            },
            _ => {
                return Err(Cause::QtNoHome {
                    member: member.to_owned(),
                });
            }
        })
    }

    /// `Qt` read alone, not as `Qt.member`, which has no home.
    pub(crate) fn bare(&mut self, qt: Range<usize>) {
        if self.has(qt.start) {
            return;
        }
        self.uses.push(Use {
            at: qt.start,
            member: String::new(),
            lowered: Err(Cause::QtNoHome {
                member: String::new(),
            }),
            points: false,
        });
    }

    /// A font's `pointSize` bound at `at`, which the pass writes as
    /// `size: Screen.points(…)`: `Screen` must be free as a member's home
    /// must.
    pub(crate) fn points(&mut self, at: usize) {
        self.uses.push(Use {
            at,
            member: String::new(),
            lowered: Ok(Lowered {
                changes: Vec::new(),
                name: Some(SCREEN),
            }),
            points: true,
        });
    }

    pub(crate) fn object_type(&mut self, ty: &'static Type) {
        self.types.push(ty);
    }

    /// An object of the type `name`, which the pass does not know.
    pub(crate) fn unknown_type(&mut self, name: &str) {
        self.unknown.get_or_insert_with(|| name.to_owned());
    }

    /// An object of the program's own type `ty`.
    pub(crate) fn native(&mut self, ty: Native) {
        self.natives.push(ty);
    }

    pub(crate) fn delegate(&mut self) {
        self.delegate = true;
    }

    pub(crate) fn typed(&mut self, range: Range<usize>) {
        self.typed.push(range);
    }

    pub(crate) fn declared(&mut self, name: &str) {
        self.declared.push(name.to_owned());
    }

    /// The names a script of the file binds itself.
    pub(crate) fn script(&mut self, own: &Bindings) {
        self.component_bound |= own.binds_anywhere(COMPONENT);
        self.font_bound |= own.binds_anywhere(FONT);
    }

    /// Whether the pass sees every name in sight of the file's scripts:
    /// it knows the type of every object, and the file has no delegate.
    pub(crate) fn sure(&self) -> bool {
        !self.delegate && self.unknown.is_none()
    }

    /// What takes `name` in the file, if anything does: a property or a
    /// member in sight, what `beside` says is beside the file, or a word
    /// of `source` but where `own` says it is the lowering's own (or a
    /// property's type). `natives` describes the program's own types.
    pub(crate) fn hider(
        &self,
        source: &str,
        name: &str,
        natives: Option<&dyn Natives>,
        beside: impl Fn(&str) -> Option<Hider>,
        own: impl Fn(&usize) -> bool,
    ) -> Option<Hider> {
        let capitalised = name.starts_with(|c: char| c.is_ascii_uppercase());
        if let Some(by) = beside(name) {
            return Some(by);
        }
        if !capitalised {
            if self.declared.iter().any(|d| d == name) {
                return Some(Hider::Own);
            }
            if self.types.iter().any(|ty| {
                ty.property(name).is_some() || ty.has_method(name) || ty.signal(name).is_some()
            }) || natives
                .is_some_and(|natives| self.natives.iter().any(|ty| natives.has_member(*ty, name)))
            {
                return Some(Hider::Member);
            }
            if self.delegate {
                return Some(Hider::Role);
            }
            if let Some(ty) = &self.unknown {
                return Some(Hider::UnknownType(ty.clone()));
            }
        }
        let elsewhere = words(source, name).any(|at| {
            // What a file of Qt reads off `Screen` is the attached
            // `Screen` Ljos.Ui has as it is.
            let after = &source[at + name.len()..];
            let read_off = name == SCREEN && after.starts_with('.');
            // `Component.Ready` or `Component { }` of Qt's QML is the
            // component type `Ljos.Core` has as it is, unless a script binds
            // the name: `class Component {}` is no type of Ljós's.
            let component = name == COMPONENT
                && !self.component_bound
                && (after.starts_with('.') || after.trim_start().starts_with('{'));
            // `Font.DemiBold` of Qt's QML is read off the `Font` that
            // `Font.of` is, which has Qt's font enums, unless a script
            // binds the name.
            let font = name == FONT && !self.font_bound && after.starts_with('.');
            !read_off
                && !component
                && !font
                && !own(&at)
                && !self.typed.iter().any(|t| t.contains(&at))
        });
        elsewhere.then_some(Hider::Word)
    }

    /// `value` goes to a `color`: `Qt.red` there is the colour.
    pub(crate) fn colour(&mut self, value: Range<usize>) {
        self.colours.push(value);
    }

    /// The changes that lower every member of `Qt` of the file, or why the
    /// file is kept: each member, in the file's order, that has no home or
    /// whose name is not free, the first of them first. `beside` says what beside the file
    /// may take a name ([`Scope::may_be_beside`](crate::scope::Scope::may_be_beside)).
    pub(crate) fn settle(
        mut self,
        source: &str,
        natives: Option<&dyn Natives>,
        beside: impl Fn(&str) -> Option<Hider>,
    ) -> Result<Settled, Vec<Kept>> {
        self.uses.sort_by_key(|u| u.at);
        let changed: Vec<Range<usize>> = self
            .uses
            .iter()
            .filter_map(|u| u.lowered.as_ref().ok())
            .flat_map(|l| l.changes.iter().map(|(range, _)| range.clone()))
            .collect();
        let hider = |name: &str| {
            self.hider(source, name, natives, &beside, |at| {
                changed.iter().any(|c| c.contains(at))
            })
        };
        let mut changes = Vec::new();
        let mut core = false;
        let mut qualified = false;
        let mut kept = Vec::new();
        // A name of `Ljos.Core` the file hides is the module's through the
        // name the file imports it under, where nothing takes that name.
        let qualifier_free = hider(QUALIFIER).is_none();
        for u in &self.uses {
            if let Ok(lowered) = &u.lowered
                && let Some(name) = lowered.name
                && qualifier_free
                && !u.points
                && name.starts_with(|c: char| c.is_ascii_lowercase())
                && ljos_enums::home(&u.member).is_none()
                && hider(name).is_some()
            {
                changes.extend(lowered.changes.iter().map(|(range, text)| {
                    let text = match text.starts_with(name) {
                        true => format!("{QUALIFIER}.{text}"),
                        false => text.clone(),
                    };
                    (range.clone(), text)
                }));
                qualified = true;
                continue;
            }
            let cause = match &u.lowered {
                Err(cause) => Some(cause.clone()),
                Ok(lowered) => lowered.name.and_then(|name| {
                    hider(name).map(|by| match u.points {
                        true => Cause::Font(Font::ScreenHidden { by }),
                        false => Cause::QtHomeHidden {
                            member: u.member.clone(),
                            name,
                            by,
                        },
                    })
                }),
            };
            // Every use that keeps the file is noted, so asked for every
            // reason, the pass says each one and not only the first.
            if let Some(cause) = cause {
                kept.push(Kept { cause, at: u.at });
                continue;
            }
            if let Ok(lowered) = &u.lowered {
                changes.extend(lowered.changes.iter().cloned());
                core |=
                    !u.points && lowered.name.is_some() && ljos_enums::home(&u.member).is_none();
            }
        }
        if !kept.is_empty() {
            return Err(kept);
        }
        Ok(Settled {
            changes,
            core,
            qualified,
        })
    }
}

/// The changes that lower a file's members of `Qt`.
#[derive(Debug, Default)]
pub(crate) struct Settled {
    pub(crate) changes: Vec<(Range<usize>, String)>,
    /// Some lower to a name of `Ljos.Core`, which the file then imports.
    pub(crate) core: bool,
    /// Some lower to a name of `Ljos.Core` the file hides, which it reads
    /// through [`QUALIFIER`]: the file imports the module under it too.
    pub(crate) qualified: bool,
}

/// The name a file imports `Ljos.Core` under when one of the module's names
/// is the file's own.
pub(crate) const QUALIFIER: &str = "LjosCore";

/// Where `name` is a whole word of the code of `source`, as byte offsets:
/// a word of a string or a comment names nothing (#1304).
fn words<'a>(source: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    crate::words::code_words(source, name)
}
