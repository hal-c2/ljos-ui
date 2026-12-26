//! One script of a QML file, read as JavaScript: which names it leaves free,
//! what is TypeScript in it, and the edits that make it a plain function body.
//!
//! The script is parsed again on its own, wrapped so that it is a program
//! (an expression in `return (...)`, a statement in a function body), and
//! oxc's scope analysis says which identifiers nothing in it declares. The
//! signal's parameters are the wrapper's, so they are bound like any local.
//! Offsets are kept relative to the script's text, which is where the edits
//! apply.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap, HashSet};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentTarget, AssignmentTargetPropertyIdentifier,
    AssignmentTargetPropertyProperty, BinaryExpression, BindingPattern, BindingProperty,
    CallExpression, ChainElement, ChainExpression, ComputedMemberExpression, DoWhileStatement,
    Expression, ForInStatement, ForOfStatement, ForStatement, IdentifierReference, NewExpression,
    ObjectProperty, Program, PropertyKey, SimpleAssignmentTarget, Statement,
    StaticMemberExpression, StringLiteral, TSAsExpression, TSNonNullExpression,
    TSSatisfiesExpression, TSType, TSTypeAnnotation, TSTypeAssertion, TSTypeName,
    TSTypeParameterDeclaration, TSTypeParameterInstantiation, TaggedTemplateExpression,
    TemplateElement, UnaryExpression, UpdateExpression, VariableDeclaration,
    VariableDeclarationKind, WhileStatement,
};
use oxc_ast_visit::{Visit, walk};

use crate::compile::{CAST, HELD, PLACE, PLACE_NOW, PLACE_OF, VALUE_AT};
use crate::i18n::message::{self, MessageCall, MessageError};
use oxc_parser::Parser;
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::operator::{BinaryOperator, UnaryOperator};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use oxc_syntax::symbol::SymbolId;

/// What ends a line of JavaScript.
pub(crate) const LINE_ENDS: [char; 4] = ['\n', '\r', '\u{2028}', '\u{2029}'];

/// How many lines end in `text`, where CR LF ends one.
fn line_ends(text: &str) -> usize {
    text.matches(LINE_ENDS).count() - text.matches("\r\n").count()
}

/// Whether JavaScript would read the line after `at` as more of what ends
/// there. A type ends its statement before a `[`, a `(` or a template on
/// the next line, as none of them goes on with a type; with the type
/// erased, they go on with the value.
pub(crate) fn runs_on(source: &str, at: u32) -> bool {
    let mut rest = &source[at as usize..];
    let mut ended = false;
    loop {
        let text = rest.trim_start();
        ended |= rest[..rest.len() - text.len()].contains(LINE_ENDS);
        rest = if let Some(line) = text.strip_prefix("//") {
            line.find(LINE_ENDS).map_or("", |end| &line[end..])
        } else if let Some(block) = text.strip_prefix("/*") {
            let (inside, after) = block.split_once("*/").unwrap_or((block, ""));
            ended |= inside.contains(LINE_ENDS);
            after
        } else {
            return ended && text.starts_with(['[', '(', '`']);
        };
    }
}

/// How a script is written in QML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Form {
    /// `width: parent.width / 2`.
    Expression,
    /// `onClicked: { ... }`, `width: { if (a) return 1; return 2 }`.
    Statement,
    /// `function name(a, b) { ... }`.
    Function,
}

/// What `value as Type` is in a script.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum As {
    /// TypeScript's: it says what the value is and changes nothing, so it
    /// goes with the types.
    Assertion,
    /// Qt's QML: the value where it is of the type, else null, so the
    /// running program asks ([`Analysis::casts`]).
    Cast,
}

/// A free name, as written.
#[derive(Debug, Clone)]
pub(crate) struct Free {
    pub name: String,
    /// Offsets into the script's text.
    pub span: Span,
    /// The members read off the name: `["AlignLeft"]` of `Text.AlignLeft`
    /// and of `Text["AlignLeft"]`, up to two.
    pub chain: Vec<String>,
    /// Where each member of `chain` ends in the script's text.
    pub chain_ends: Vec<u32>,
    /// The first member of `chain` is written as a key (`Size["Breakpoint"]`).
    pub first_is_key: bool,
    /// The script assigns to the name (`n = 1`, `n++`).
    pub written: bool,
    /// The script reads the name to assign to it (`n += 1`, `n++`).
    pub changed: bool,
    /// `{ name }` in an object literal or a destructuring: a rewrite has to
    /// spell the key out.
    pub shorthand: bool,
    /// `typeof name`: asking what a name is does not throw where nothing
    /// has the name.
    pub asked: bool,
    /// The name starts what `new` makes one of (`new Name()`,
    /// `new Name.Kind()`): a call written in its place has to be put in
    /// parentheses, or `new` would take the call for the constructor.
    pub constructed: bool,
    /// The name alone is what `instanceof` or a cast asks of (`x instanceof
    /// Name`, `x as Name`): a type that attaches is the type there, not what
    /// it attached.
    pub instance_type: bool,
}

/// `object.Name`, or `object["Name"]`: a member that is named as a type is,
/// read off a value.
/// When the name is a type that attaches, this is what the type attached
/// to the value (`other.Layout` of `other.Layout.row`).
#[derive(Debug, Clone)]
pub(crate) struct TypeMember {
    pub name: String,
    /// What the member is read off, whole.
    pub object: Span,
    /// Where the member ends: with its name, or with the bracket after it.
    pub end: u32,
    /// Where `object` starts when it is nothing but a name.
    pub base: Option<u32>,
    /// `object` as `value.Name`, where `Name` may be a namespace the type
    /// is named through (`item.L.Layout`): the name and `value`, whole.
    pub through: Option<(String, Span)>,
    /// The `a?.b` chain the member is on the spine of, in
    /// [`Analysis::optional_chains`].
    pub chain: Option<usize>,
}

/// An `a?.b` chain, outermost: where a `?.` meets nothing, the whole of it
/// is `undefined`, and where it meets something the rest is read as
/// written, so a member after it that is nothing throws.
#[derive(Debug, Clone)]
pub(crate) struct OptionalChain {
    pub span: Span,
    /// Its `?.`s, first to last.
    pub links: Vec<Link>,
    /// The parentheses that can go when the chain is written out:
    /// `(a?.b)?.c` is `a?.b?.c`, the `?.` after them stopping the same
    /// chain, and `(a.f)?.()` calls `f` with `this` as `a.f?.()` does.
    pub parens: Vec<Span>,
}

/// A `?.` of an [`OptionalChain`].
#[derive(Debug, Clone)]
pub(crate) struct Link {
    /// The `?.` itself.
    pub token: Span,
    pub kind: LinkKind,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum LinkKind {
    /// `?.name`, `?.#name`.
    Member,
    /// `?.[key]`.
    Element,
    /// `?.(args)`.
    Call(Option<This>),
}

/// What an optional call is made on, where its callee is a member: the
/// function is called with that as `this`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum This {
    /// `a` of `a.f?.()`, whole, and where the callee ends when it is a
    /// member with a name (`f`, `["f"]`).
    Value { object: Span, name_end: Option<u32> },
    /// `super.f?.()`: `super` cannot be read alone.
    Super,
}

/// An `await` or a `yield` of the script's, and where the function it
/// waits in starts (None: the wrapper the script is put in).
#[derive(Debug, Clone)]
pub(crate) struct Suspend {
    pub at: u32,
    pub function: Option<u32>,
    pub yields: bool,
}

/// What a member is written on: `a.b` of `a.b.x = 1`. Where that is a value
/// type (a `rect`, a `color`), the write has to go back to where the value
/// was read from, so the compiler needs to know where that is.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ValueSource {
    /// `object.name`.
    Member {
        object: Span,
        name: String,
        /// Where `name` ends.
        end: u32,
    },
    /// `object[key]`.
    Element {
        object: Span,
        key: Span,
        /// Where the `]` ends.
        end: u32,
    },
    /// A name nothing in the script declares, by where it starts.
    Free(u32),
    /// A variable or a parameter of the script's. A `const` whose members
    /// are written is declared `let`, so that it can be given the changed
    /// value.
    Local {
        span: Span,
        name: String,
        /// Which variable, for [`Place::symbol`].
        symbol: u32,
    },
}

impl ValueSource {
    /// The edits that make `object.name` and `object[key]` the call that has
    /// a change of the value written back there. A name's need to know what
    /// the name is, so the caller makes those.
    pub fn edits(&self, text: &str) -> Vec<Edit> {
        let (object, key, end) = match self {
            Self::Member { object, name, end } => (object, Err(name), *end),
            Self::Element { object, key, end } => (object, Ok(key), *end),
            Self::Free(_) | Self::Local { .. } => return Vec::new(),
        };
        let mut edits = vec![Edit {
            span: Span::new(object.start, object.start),
            text: format!("{VALUE_AT}("),
        }];
        match key {
            Ok(key) => edits.extend([
                Edit {
                    span: Span::new(object.end, key.start),
                    text: format!(", {}", breaks(text, object.end, key.start)),
                },
                Edit {
                    span: Span::new(key.end, end),
                    text: format!("{})", breaks(text, key.end, end)),
                },
            ]),
            Err(name) => edits.push(Edit {
                span: Span::new(object.end, end),
                text: format!(", {name:?}{})", breaks(text, object.end, end)),
            }),
        }
        edits
    }
}

/// `p = spot` of `const p = spot`: a variable given a value read from
/// somewhere, whose members the script writes or which it reads where that
/// place may have been written since. In Qt the variable names the place: a
/// write to one of its members goes back there, and a read shows what is
/// there now. So the compiler keeps the place beside the variable. Only a
/// variable declared once and never assigned again has one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    pub symbol: u32,
    pub name: String,
    /// From the variable's name to where the place is written (`p = `, and
    /// `p = (` of `p = (o.font as font)`).
    pub binding: Span,
    /// Where the value is read from. A [`ValueSource::Local`] is a variable
    /// that has a place, which comes before this one in
    /// [`Analysis::places`].
    pub source: ValueSource,
    /// What opens around the value and is closed after it: the parentheses
    /// it is in and the casts it is given to, outermost first.
    pub opens: String,
    /// The script writes a member of the variable, or of one given it.
    pub written: bool,
    /// The script reads a member off the variable, or off one given it,
    /// that a value type has ([`VALUE_MEMBERS`]).
    pub seems_value: bool,
}

/// A read of a variable that has a place, where the place may have been
/// written since the variable was given its value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LaterRead {
    /// Which variable, for [`Place::symbol`].
    pub symbol: u32,
    pub name: String,
    pub span: Span,
    /// `{ p }`, which is `{ p: p }`.
    pub shorthand: bool,
    /// `new p.T()`: the call that reads it is not what `new` makes one of.
    pub constructed: bool,
}

impl LaterRead {
    /// The edit that reads what the place has now.
    pub fn edit(&self) -> Edit {
        let name = &self.name;
        let read = format!("{PLACE_NOW}({name}, {name}{HELD})");
        let text = match (self.shorthand, self.constructed) {
            (true, _) => format!("{name}: {read}"),
            (false, true) => format!("({read})"),
            (false, false) => read,
        };
        Edit {
            span: self.span,
            text,
        }
    }
}

/// The members of the value types. A variable of a type the compiler does
/// not know keeps its place for a later read only where the script reads one
/// of these off it: most variables hold something else.
const VALUE_MEMBERS: &[&str] = &[
    // point, size, rect, the vectors and the quaternion
    "x",
    "y",
    "z",
    "w",
    "width",
    "height",
    "left",
    "right",
    "top",
    "bottom",
    "scalar",
    // color
    "r",
    "g",
    "b",
    "a",
    "hsvHue",
    "hsvSaturation",
    "hsvValue",
    "hslHue",
    "hslSaturation",
    "hslLightness",
    "valid",
    // font
    "family",
    "styleName",
    "bold",
    "weight",
    "italic",
    "underline",
    "overline",
    "strikeout",
    "pointSize",
    "pixelSize",
    "capitalization",
    "letterSpacing",
    "wordSpacing",
    "hintingPreference",
    "kerning",
    "preferShaping",
    "features",
    "variableAxes",
    "contextFontMerging",
    "preferTypoLineMetrics",
    // matrix4x4
    "m11",
    "m12",
    "m13",
    "m14",
    "m21",
    "m22",
    "m23",
    "m24",
    "m31",
    "m32",
    "m33",
    "m34",
    "m41",
    "m42",
    "m43",
    "m44",
];

impl Place {
    /// Whether the place is kept, where the compiler knows of what the
    /// variable is given that it is one of a value type or that it is not.
    pub fn is_wanted(&self, known: Option<bool>) -> bool {
        self.written || known.unwrap_or(self.seems_value)
    }

    /// Adds to `edits` those that declare the place before the variable,
    /// which is given what the place has, in the parentheses and the casts
    /// its value is written in. A name nothing in the script declares is
    /// where `through` says, from where it starts: its span, what it is a
    /// member of and what it is called there. `false` where the variable
    /// can have no place: a name with nothing to go back through, or a place
    /// an edit already made runs across.
    pub fn keep(
        &self,
        text: &str,
        edits: &mut Vec<Edit>,
        placed: &HashSet<u32>,
        through: impl FnOnce(u32) -> Option<(Span, String, String)>,
    ) -> bool {
        let crosses = |at: u32| {
            edits
                .iter()
                .any(|edit| edit.span.start < at && edit.span.end > at)
        };
        let from = self.binding.start;
        let held = format!("{}{HELD}", self.name);
        let given = format!(", {} = {}{held}.v", self.name, self.opens);
        let edit = |start: u32, end: u32, before: &str, after: &str| Edit {
            span: Span::new(start, end),
            text: format!("{before}{}{after}", breaks(text, start, end)),
        };
        let place = format!("{held} = {PLACE}(");
        let made = match &self.source {
            ValueSource::Member { object, name, end } if !crosses(object.end) => vec![
                edit(from, object.start, &place, ""),
                edit(object.end, *end, &format!(", {name:?})"), &given),
            ],
            ValueSource::Element { object, key, end }
                if !crosses(object.end) && !crosses(key.start) && !crosses(key.end) =>
            {
                vec![
                    edit(from, object.start, &place, ""),
                    edit(object.end, key.start, ", ", ""),
                    edit(key.end, *end, ")", &given),
                ]
            }
            // It covers the edit made for the name itself.
            ValueSource::Free(start) => match through(*start) {
                Some((span, object, name)) => vec![edit(
                    from,
                    span.end,
                    &place,
                    &format!("{object}, {name:?}){given}"),
                )],
                None => return false,
            },
            ValueSource::Local { span, name, symbol } if placed.contains(symbol) => vec![edit(
                from,
                span.end,
                &format!("{held} = {PLACE_OF}("),
                &format!("{name}, {name}{HELD}){given}"),
            )],
            _ => return false,
        };
        // A cast that starts where the place does is in `opens`, and the
        // edits made for those before it are covered.
        let cast = format!("{CAST}(");
        let at = Span::new(self.binding.end, self.binding.end);
        edits.retain(|edit| edit.span != at || edit.text != cast);
        edits.extend(made);
        true
    }
}

/// A literal argument of a call, as far as a translation needs one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ArgValue {
    Str(String),
    Num(f64),
    Other,
}

/// A call of a translation function the script makes.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    pub callee: String,
    pub args: Vec<ArgValue>,
}

/// A call of a message macro (`` t`…` ``, `plural(…)`), its spans the
/// script's.
#[derive(Debug, Clone)]
pub(crate) struct MessageSite {
    pub span: Span,
    pub callee: String,
    pub message: Result<MessageCall, MessageError>,
}

/// Replace `span` of the script's text with `text`.
#[derive(Debug, Clone)]
pub(crate) struct Edit {
    pub span: Span,
    pub text: String,
}

/// `value as Type`, `value as Alias.Type`: a cast the running program makes.
#[derive(Debug, Clone)]
pub(crate) struct Cast {
    pub value: Span,
    /// The type as named, without parentheses around it.
    pub name: Span,
    /// Where the cast ends, parentheses around the type and all.
    pub end: u32,
}

impl Cast {
    /// The edits that make it `__ljos_as(value, Type)`. They go before the
    /// edits of what is inside it, and after those of what it is inside of:
    /// both may start or end where the cast does.
    pub fn edits(&self, text: &str) -> [Edit; 3] {
        [
            Edit {
                span: Span::new(self.value.start, self.value.start),
                text: format!("{CAST}("),
            },
            Edit {
                span: Span::new(self.value.end, self.name.start),
                text: format!(", {}", breaks(text, self.value.end, self.name.start)),
            },
            Edit {
                span: Span::new(self.name.end, self.end),
                text: format!("{})", breaks(text, self.name.end, self.end)),
            },
        ]
    }
}

/// The ends of lines in a part of the script an edit writes over, so that
/// what comes after it keeps its line.
fn breaks(text: &str, start: u32, end: u32) -> String {
    "\n".repeat(line_ends(&text[start as usize..end as usize]))
}

/// The type of a cast, as [`Reader::cast_to`] reads it: a name, and the
/// member of it where it is one through a namespace.
struct CastTo {
    /// As it reads, and not as it is written: `\u0054` is `T`.
    name: (String, Span),
    member: Option<(String, Span)>,
}

/// The names that start with a capital a script writes where it may come to
/// read one off an object: on Qt that gives the type of the name
/// ([`CompiledFile::named`](ljos_ir::CompiledFile)).
#[derive(Debug, Default)]
pub(crate) struct Spelled {
    /// Read off a value: `item.Panel`, `item["Panel"]`, `{ Panel } = item`.
    /// Not those of a type, which are its keys (`Qt.Window`).
    pub read: BTreeSet<String>,
    /// Written as a text, or as a key of an object the script makes.
    pub text: BTreeSet<String>,
    /// The script reads members by keys it works out (`item[key]`).
    pub by_key: bool,
}

impl Spelled {
    pub fn extend(&mut self, other: Spelled) {
        self.read.extend(other.read);
        self.text.extend(other.text);
        self.by_key |= other.by_key;
    }

    pub fn has(&self, name: &str) -> bool {
        self.read.contains(name) || self.by_key && self.text.contains(name)
    }

    fn reads(&mut self, name: &str) {
        if is_type_name(name) {
            self.read.insert(name.to_owned());
        }
    }

    pub fn writes(&mut self, text: &str) {
        if is_type_name(text) {
            self.text.insert(text.to_owned());
        }
    }
}

/// Whether `text` can be the name of a type.
fn is_type_name(text: &str) -> bool {
    text.starts_with(|c: char| c.is_uppercase())
        && text.chars().all(|c| c.is_alphanumeric() || c == '_')
}

#[derive(Debug, Default)]
pub(crate) struct Analysis {
    /// In order of appearance, every occurrence.
    pub free: Vec<Free>,
    /// The parameters the script uses, in the order it first uses them.
    pub locals: Vec<String>,
    /// What is TypeScript and has to go.
    pub edits: Vec<Edit>,
    /// With [`As::Cast`], the casts the running program makes, outermost
    /// first. The names of their types are in `free` like any other.
    pub casts: Vec<Cast>,
    /// The script reads `arguments` of the function it is.
    pub uses_arguments: bool,
    /// The script is an expression that is a function: a handler written
    /// `onClicked: function (mouse) { }` or `(mouse) => ...`.
    pub is_function_value: bool,
    pub calls: Vec<Call>,
    /// The macros of `Ljos.Core`'s messages the script calls by a name
    /// nothing in it declares, outermost first; one written inside another,
    /// other than in a value it shows, is part of that one's message.
    pub messages: Vec<MessageSite>,
    /// In order of appearance.
    pub type_members: Vec<TypeMember>,
    /// The chains a [`TypeMember`] can be on, outermost first.
    pub optional_chains: Vec<OptionalChain>,
    /// In order of appearance.
    pub suspends: Vec<Suspend>,
    /// The function a `Form::Function` script declares, and its parameters
    /// where they are plain names.
    pub function_params: Vec<String>,
    /// A `Form::Function` script that can be the function it is exported
    /// as, its parameters after the ones given for its names: one with
    /// plain parameters that reads neither `arguments` nor its own name.
    /// What is left of the declaration is dropped by
    /// [`Flat::head`]; [`Flat::names`] are what its body declares, which
    /// must not be the names given before.
    pub flat: Option<Flat>,
    /// What the script writes members of, in order of appearance.
    pub member_writes: Vec<ValueSource>,
    /// The variables in `member_writes` and `later_reads` whose value was
    /// read from a place.
    pub places: Vec<Place>,
    /// With [`As::Cast`], the reads of the variables in `places` that may
    /// come after a write to the place.
    pub later_reads: Vec<LaterRead>,
    pub spelled: Spelled,
}

/// See [`Analysis::flat`].
#[derive(Debug)]
pub(crate) struct Flat {
    /// The script's text up to and with the `(` of its parameters.
    pub head: Span,
    /// The parameters and what the function's own scope declares.
    pub names: Vec<String>,
}

/// `p = <init>` of a declaration, for [`Place`].
struct Declarator {
    symbol: SymbolId,
    /// The `const` the declaration starts with.
    constant: Option<Span>,
    binding_start: u32,
    init: Option<Init>,
    /// Where the value ends, in the wrapped program.
    end: u32,
    /// The function it is in, by where that starts.
    function: Option<u32>,
}

/// The value of a [`Declarator`].
struct Init {
    /// Where it is read from, and where that starts.
    source: ValueSource,
    start: u32,
    /// [`Place::opens`].
    opens: String,
}

/// A variable read for its value, in the wrapped program.
struct LocalRead {
    symbol: SymbolId,
    name: String,
    span: Span,
    /// The function it is in, by where that starts.
    function: Option<u32>,
    shorthand: bool,
}

/// The names of the functions a translatable string is marked with.
pub(crate) const TRANSLATIONS: &[&str] = &[
    "qsTr",
    "qsTranslate",
    "qsTrId",
    "qsTrNoOp",
    "qsTranslateNoOp",
    "qsTrIdNoOp",
    "QT_TR_NOOP",
    "QT_TRANSLATE_NOOP",
    "QT_TRID_NOOP",
];

/// Reads one script. `args` are the parameters its function will have (a
/// signal's), which it may use as locals. Errors are the parser's.
pub(crate) fn analyze(text: &str, form: Form, args: &[String]) -> Result<Analysis, String> {
    analyze_with(text, form, args, &[], As::Assertion)
}

/// [`analyze`], where `shadowed` are the names of `Ljos.Core`'s macros the
/// document binds itself where the script is: a call of one is the
/// document's, and a message holding it shows its value. `casts` is what the
/// script's `as` is.
pub(crate) fn analyze_with(
    text: &str,
    form: Form,
    args: &[String],
    shadowed: &[&str],
    casts: As,
) -> Result<Analysis, String> {
    let (prefix, suffix) = match form {
        Form::Expression => (
            format!("function $h({}) {{ return (", args.join(", ")),
            "\n); }",
        ),
        Form::Statement => (format!("function $h({}) {{\n", args.join(", ")), "\n}"),
        Form::Function => (String::new(), ""),
    };
    let wrapped = format!("{prefix}{text}{suffix}");
    let allocator = Allocator::default();
    // The script is a piece of a QML document, where a string literal may
    // go on over the end of a line.
    let parsed = Parser::new(&allocator, &wrapped, SourceType::ts()).parse_qml_script();
    if let Some(error) = parsed.diagnostics.first() {
        return Err(error.message.to_string());
    }
    let program = &parsed.program;
    let semantic = SemanticBuilder::new().build(program).semantic;
    let scoping = semantic.scoping();
    let wrapper = wrapper_scope(program, form);
    let mut reader = Reader {
        scoping,
        source: &wrapped,
        offset: prefix.len() as u32,
        wrapper,
        args,
        shadowed,
        casts,
        scopes: Vec::new(),
        chains: HashMap::new(),
        not_values: Vec::new(),
        chain_of: HashMap::new(),
        absorbed: Vec::new(),
        functions: Vec::new(),
        asked: Vec::new(),
        constructed: Vec::new(),
        instance_types: Vec::new(),
        declarators: Vec::new(),
        local_reads: Vec::new(),
        value_reads: HashSet::new(),
        effects: Vec::new(),
        loops: Vec::new(),
        analysis: Analysis::default(),
    };
    reader.visit_program(program);
    reader.hold_written_locals();
    let mut analysis = reader.analysis;
    analysis.is_function_value = form == Form::Expression && is_function_value(program);
    if form == Form::Function
        && let Some(Statement::FunctionDeclaration(function)) = program.body.first()
    {
        analysis.function_params = function
            .params
            .items
            .iter()
            .filter_map(|param| param.pattern.get_identifier_name().map(|n| n.to_string()))
            .collect();
        // qml6 makes them so only of a function all of whose parameters are
        // typed: one left bare leaves every argument as it was given.
        let typed = function
            .params
            .items
            .iter()
            .all(|param| param.type_annotation.is_some());
        if let Some(body) = function.body.as_ref().filter(|_| typed) {
            let coerced: String = function
                .params
                .items
                .iter()
                .filter_map(|param| {
                    let name = param.pattern.get_identifier_name()?;
                    let ty = param.type_annotation.as_ref()?.type_annotation.span();
                    coercion(&wrapped[ty.start as usize..ty.end as usize], &name)
                })
                .collect();
            if !coerced.is_empty() {
                let at = body.span.start + 1;
                analysis.edits.push(Edit {
                    span: Span::new(at, at),
                    text: coerced,
                });
            }
        }
        let plain = !function.r#async
            && !function.generator
            && function.type_parameters.is_none()
            && function.this_param.is_none()
            && function.params.rest.is_none()
            && function.params.items.iter().all(|param| {
                param.initializer.is_none() && param.pattern.get_identifier_name().is_some()
            });
        let named = function
            .id
            .as_ref()
            .and_then(|id| id.symbol_id.get())
            .is_some_and(|symbol| !scoping.get_resolved_reference_ids(symbol).is_empty());
        if plain
            && !named
            && !analysis.uses_arguments
            && let Some(scope) = function.scope_id.get()
        {
            analysis.flat = Some(Flat {
                head: Span::new(0, function.params.span.start + 1),
                names: scoping
                    .get_bindings(scope)
                    .keys()
                    .map(|name| name.to_string())
                    .collect(),
            });
        }
    }
    analysis.edits.sort_by_key(|edit| edit.span.start);
    Ok(analysis)
}

/// What a method makes of what it is given for a parameter of a type a
/// script's value is one of: as qml6 does, a number as `Number()` does, an
/// int that cut to 32 bits, a string as `String()` does, and a bool as
/// `Boolean()` does. Each is made so before the body runs, a missing
/// argument being made of `undefined`.
fn coercion(ty: &str, name: &str) -> Option<String> {
    let made = match ty.trim() {
        "real" | "double" => format!("Number({name})"),
        "int" => format!("Number({name}) | 0"),
        "string" => format!("String({name})"),
        "bool" => format!("!!{name}"),
        _ => return None,
    };
    Some(format!(" {name} = {made};"))
}

/// The scope of the function the wrapper is, whose parameters are the
/// signal's.
fn wrapper_scope(program: &Program<'_>, form: Form) -> Option<ScopeId> {
    if form == Form::Function {
        return None;
    }
    match program.body.first()? {
        Statement::FunctionDeclaration(function) => function.scope_id.get(),
        _ => None,
    }
}

/// Whether the wrapped expression is a function itself.
fn is_function_value(program: &Program<'_>) -> bool {
    let Some(Statement::FunctionDeclaration(function)) = program.body.first() else {
        return false;
    };
    let Some(body) = &function.body else {
        return false;
    };
    let Some(Statement::ReturnStatement(ret)) = body.statements.first() else {
        return false;
    };
    let mut expression = ret.argument.as_ref();
    while let Some(Expression::ParenthesizedExpression(inner)) = expression {
        expression = Some(&inner.expression);
    }
    matches!(
        expression,
        Some(Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_))
    )
}

/// The literal values of a call's arguments.
pub(crate) fn call_args(call: &CallExpression<'_>) -> Option<(String, Vec<ArgValue>)> {
    let Expression::Identifier(callee) = &call.callee else {
        return None;
    };
    if !TRANSLATIONS.contains(&callee.name.as_str()) {
        return None;
    }
    let args = call
        .arguments
        .iter()
        .map(|argument| match argument {
            Argument::SpreadElement(_) => ArgValue::Other,
            argument => arg_value(argument.to_expression()),
        })
        .collect();
    Some((callee.name.to_string(), args))
}

fn arg_value(expression: &Expression<'_>) -> ArgValue {
    match expression {
        Expression::StringLiteral(string) => ArgValue::Str(string.value.to_string()),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => template
            .quasis
            .first()
            .and_then(|quasi| quasi.value.cooked.as_ref())
            .map_or(ArgValue::Other, |cooked| ArgValue::Str(cooked.to_string())),
        Expression::NumericLiteral(number) => ArgValue::Num(number.value),
        Expression::ParenthesizedExpression(inner) => arg_value(&inner.expression),
        _ => ArgValue::Other,
    }
}

/// A member whose name is written out, however it is written.
#[derive(Clone, Copy)]
struct Named<'b, 'a> {
    object: &'b Expression<'a>,
    name: &'b str,
    /// Where what names the member starts.
    starts: u32,
    /// Where the member ends: with its name, or with the bracket after it.
    end: u32,
    span: Span,
    optional: bool,
    /// The name is written as a key: `a["b"]`.
    is_key: bool,
}

impl<'b, 'a> Named<'b, 'a> {
    fn of_static(it: &'b StaticMemberExpression<'a>) -> Self {
        Self {
            object: &it.object,
            name: it.property.name.as_str(),
            starts: it.property.span.start,
            end: it.property.span.end,
            span: it.span,
            optional: it.optional,
            is_key: false,
        }
    }
}

/// The members read off a free name: see [`Free::chain`].
#[derive(Default)]
struct Chain {
    names: Vec<String>,
    ends: Vec<u32>,
    first_is_key: bool,
}

/// The text of a key that is a string and nothing else: `"view"`, or a
/// template with nothing to work out.
pub(crate) fn constant_key<'b>(key: &'b Expression<'_>) -> Option<&'b str> {
    match key {
        Expression::StringLiteral(text) => Some(text.value.as_str()),
        Expression::TemplateLiteral(text) if text.expressions.is_empty() => {
            let [only] = text.quasis.as_slice() else {
                return None;
            };
            only.value.cooked.as_ref().map(|text| text.as_str())
        }
        _ => None,
    }
}

/// `other["Layout"]`: a key written out that may name a type, as
/// `other.Layout` does.
fn names_a_type(key: &Expression<'_>) -> bool {
    constant_key(key).is_some_and(|key| key.starts_with(|c: char| c.is_ascii_uppercase()))
}

/// One step of an `a?.b` chain's spine, outermost first.
enum Step<'b, 'a> {
    Member {
        object: &'b Expression<'a>,
        optional: bool,
        /// Where what names the member starts, when that is no `#name`.
        name: Option<u32>,
        /// `a[key]`.
        element: bool,
    },
    Call {
        callee: &'b Expression<'a>,
        optional: bool,
    },
    /// `a!`: the same value.
    Through(&'b Expression<'a>),
}

impl<'b, 'a> Step<'b, 'a> {
    fn of_chain(element: &'b ChainElement<'a>) -> Self {
        match element {
            ChainElement::StaticMemberExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: Some(m.property.span.start),
                element: false,
            },
            ChainElement::ComputedMemberExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: Some(m.expression.span().start),
                element: true,
            },
            ChainElement::PrivateFieldExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: None,
                element: false,
            },
            ChainElement::CallExpression(c) => Step::Call {
                callee: &c.callee,
                optional: c.optional,
            },
            ChainElement::TSNonNullExpression(n) => Step::Through(&n.expression),
        }
    }

    fn of(expression: &'b Expression<'a>) -> Option<Self> {
        Some(match expression {
            Expression::StaticMemberExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: Some(m.property.span.start),
                element: false,
            },
            Expression::ComputedMemberExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: Some(m.expression.span().start),
                element: true,
            },
            Expression::PrivateFieldExpression(m) => Step::Member {
                object: &m.object,
                optional: m.optional,
                name: None,
                element: false,
            },
            Expression::CallExpression(c) => Step::Call {
                callee: &c.callee,
                optional: c.optional,
            },
            Expression::TSNonNullExpression(n) => Step::Through(&n.expression),
            _ => return None,
        })
    }
}

struct Reader<'s, 'r> {
    scoping: &'s Scoping,
    /// The wrapped program's text.
    source: &'s str,
    /// Where the script's text starts in the wrapped program.
    offset: u32,
    wrapper: Option<ScopeId>,
    args: &'r [String],
    /// Macro names the document binds itself here.
    shadowed: &'r [&'r str],
    casts: As,
    /// The scopes the visit is in, innermost last.
    scopes: Vec<ScopeId>,
    /// The members read off a free name and where each ends, by where the
    /// name starts.
    chains: HashMap<u32, Chain>,
    /// Member expressions that are not read for their value: one that is
    /// assigned to, or called (the call needs its `this`).
    not_values: Vec<Span>,
    /// The named members on the spine of an `a?.b` chain, by where their
    /// names start: the chain, in [`Analysis::optional_chains`].
    chain_of: HashMap<u32, usize>,
    /// The `a?.b` chains in parentheses that a chain around them took in.
    absorbed: Vec<Span>,
    /// Where the functions start that the visit is in, innermost last.
    functions: Vec<u32>,
    /// Where the names start that a `typeof` is asked of.
    asked: Vec<u32>,
    /// Where the names start that a `new` makes one of.
    constructed: Vec<u32>,
    /// Where the names start that stand alone right of an `instanceof`.
    instance_types: Vec<u32>,
    /// Every declaration of a single name, in order of appearance.
    declarators: Vec<Declarator>,
    /// With [`As::Cast`], every read of a variable, in order of appearance.
    local_reads: Vec<LocalRead>,
    /// Where the names start that a member of [`VALUE_MEMBERS`] is read off.
    value_reads: HashSet<u32>,
    /// Where what may write a property ends (a call, an assignment, a wait),
    /// in order.
    effects: Vec<u32>,
    /// What runs again and again, from where it does.
    loops: Vec<Span>,
    analysis: Analysis,
}

/// Whether a call or a `new` of `callee` leaves every property as it is, as
/// far as its name tells.
fn changes_nothing(scoping: &Scoping, callee: &Expression<'_>) -> bool {
    let global = |on: &Expression<'_>, names: &[&str]| {
        matches!(on, Expression::Identifier(id)
            if names.contains(&id.name.as_str()) && free_in(scoping, id))
    };
    match callee {
        Expression::Identifier(id) => {
            TRANSLATIONS.contains(&id.name.as_str()) && free_in(scoping, id)
                || global(
                    callee,
                    &[
                        "Array",
                        "BigInt",
                        "Boolean",
                        "Date",
                        "Error",
                        "Map",
                        "Number",
                        "RegExp",
                        "Set",
                        "String",
                        "isFinite",
                        "isNaN",
                        "parseFloat",
                        "parseInt",
                        "print",
                    ],
                )
        }
        Expression::StaticMemberExpression(member) => {
            global(
                &member.object,
                &["Date", "JSON", "Math", "Number", "String", "console"],
            ) || global(&member.object, &["Qt"])
                && matches!(
                    member.property.name.as_str(),
                    "alpha"
                        | "color"
                        | "colorEqual"
                        | "darker"
                        | "font"
                        | "formatDate"
                        | "formatDateTime"
                        | "formatTime"
                        | "hsla"
                        | "hsva"
                        | "lighter"
                        | "matrix4x4"
                        | "md5"
                        | "point"
                        | "quaternion"
                        | "rect"
                        | "resolvedUrl"
                        | "rgba"
                        | "size"
                        | "tint"
                        | "vector2d"
                        | "vector3d"
                        | "vector4d"
                )
        }
        _ => false,
    }
}

/// Whether `id` names nothing the script declares: a macro of
/// `Ljos.Core`'s, where it is one's name.
fn free_in(scoping: &Scoping, id: &IdentifierReference<'_>) -> bool {
    id.reference_id
        .get()
        .is_some_and(|id| scoping.get_reference(id).symbol_id().is_none())
}

impl Reader<'_, '_> {
    /// Keeps a macro's message, unless the name it is called by is
    /// declared in the script, or the call is part of a message already
    /// kept.
    fn message_site(
        &mut self,
        callee: &Expression<'_>,
        span: Span,
        message: Result<MessageCall, MessageError>,
    ) {
        let Expression::Identifier(id) = callee else {
            return;
        };
        // A choice the document binds is the document's call, outer or
        // nested.
        if !free_in(self.scoping, id)
            || self.shadowed.contains(&id.name.as_str())
            || span.start < self.offset
        {
            return;
        }
        let local = self.local(span);
        // A broken outer call already says what is wrong with it.
        let within = self.analysis.messages.iter().any(|site| {
            site.span.start <= local.start
                && local.end <= site.span.end
                && site
                    .message
                    .as_ref()
                    .ok()
                    .is_none_or(|call| call.covers(local))
        });
        if within {
            return;
        }
        let offset = self.offset;
        let shift = |span: Span| {
            Span::new(
                span.start.saturating_sub(offset),
                span.end.saturating_sub(offset),
            )
        };
        let site = MessageSite {
            span: local,
            callee: id.name.to_string(),
            message: message
                .map(|call| call.map_spans(shift))
                .map_err(|error| error.map_spans(shift)),
        };
        self.analysis.messages.push(site);
    }

    /// `expression` without the parentheses around it, which are noted, and
    /// TypeScript's assertions, which go anyway. A cast stays: what it gives
    /// may be another value.
    fn unwrap<'b, 'a>(
        &self,
        mut expression: &'b Expression<'a>,
        parens: &mut Vec<Span>,
    ) -> &'b Expression<'a> {
        loop {
            expression = match expression {
                Expression::ParenthesizedExpression(p) => {
                    parens.push(p.span);
                    &p.expression
                }
                Expression::TSNonNullExpression(n) => &n.expression,
                Expression::TSAsExpression(n) if self.cast_to(n).is_none() => &n.expression,
                Expression::TSSatisfiesExpression(n) => &n.expression,
                _ => return expression,
            };
        }
    }

    /// What `it` casts to, where the running program makes the cast: a name,
    /// or a member of one. Any other type (`T[]`, `A | B`, `const`) is
    /// TypeScript's alone, which Qt does not read.
    fn cast_to(&self, it: &TSAsExpression<'_>) -> Option<CastTo> {
        if self.casts == As::Assertion
            || it.span.start < self.offset
            // `(a as T) = 1` assigns to `a`.
            || self.not_values.contains(&it.span)
        {
            return None;
        }
        let mut ty = &it.type_annotation;
        while let TSType::TSParenthesizedType(inner) = ty {
            ty = &inner.type_annotation;
        }
        match ty {
            // `const` is no name, though it is parsed as one.
            TSType::TSTypeReference(named)
                if named.type_arguments.is_none() && !named.type_name.is_const() =>
            {
                match &named.type_name {
                    TSTypeName::IdentifierReference(id) => Some(CastTo {
                        name: (id.name.to_string(), id.span),
                        member: None,
                    }),
                    TSTypeName::QualifiedName(through) => {
                        let TSTypeName::IdentifierReference(id) = &through.left else {
                            return None;
                        };
                        let right = &through.right;
                        Some(CastTo {
                            name: (id.name.to_string(), id.span),
                            member: Some((right.name.to_string(), right.span)),
                        })
                    }
                    TSTypeName::ThisExpression(_) => None,
                }
            }
            // The names of TypeScript's own types are names like any other
            // to QML. `never` is what the compiler writes itself, for a
            // `match` nothing is left of.
            TSType::TSAnyKeyword(_)
            | TSType::TSBigIntKeyword(_)
            | TSType::TSBooleanKeyword(_)
            | TSType::TSNumberKeyword(_)
            | TSType::TSObjectKeyword(_)
            | TSType::TSStringKeyword(_)
            | TSType::TSSymbolKeyword(_)
            | TSType::TSUndefinedKeyword(_)
            | TSType::TSUnknownKeyword(_) => {
                let at = ty.span();
                let name = self.source[at.start as usize..at.end as usize].to_string();
                Some(CastTo {
                    name: (name, at),
                    member: None,
                })
            }
            _ => None,
        }
    }

    /// The value of a cast that may be to a value type, whose names start
    /// with a small letter: `o.font` of `o.font as font`. In Qt the cast
    /// gives the value it was given, still of the place it was read from.
    fn cast_value<'b, 'a>(&self, on: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
        let Expression::TSAsExpression(cast) = on else {
            return None;
        };
        let to = self.cast_to(cast)?;
        // Small and large letters are the name's, not its escapes'.
        let (named, _) = to.member.as_ref().unwrap_or(&to.name);
        named
            .starts_with(char::is_lowercase)
            .then_some(&cast.expression)
    }

    /// The value of what only TypeScript reads (`o.font as Font`, `o.font!`,
    /// `<Font>o.font`), which is gone when the script runs.
    fn asserted<'b, 'a>(&self, on: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
        match on {
            Expression::TSAsExpression(it) if self.cast_to(it).is_none() => Some(&it.expression),
            Expression::TSSatisfiesExpression(it) => Some(&it.expression),
            Expression::TSNonNullExpression(it) => Some(&it.expression),
            Expression::TSTypeAssertion(it) => Some(&it.expression),
            _ => None,
        }
    }

    /// `on` as it is read, without what leaves a value the one of its place:
    /// the parentheses around it, what only TypeScript reads and a cast to a
    /// value type, however they are nested. Beside it is what opens around
    /// it when the script runs, outermost first.
    fn read_as<'b, 'a>(&self, mut on: &'b Expression<'a>) -> (&'b Expression<'a>, String) {
        let mut opens = String::new();
        loop {
            on = if let Expression::ParenthesizedExpression(inner) = on {
                opens.push('(');
                &inner.expression
            } else if let Some(value) = self.cast_value(on) {
                opens.push_str(CAST);
                opens.push('(');
                value
            } else if let Some(value) = self.asserted(on) {
                value
            } else {
                return (on, opens);
            };
        }
    }

    /// The name of a cast's type, which the running program reads as a
    /// value: a name of the script's own, or a free one.
    fn cast_name(&mut self, to: CastTo) {
        let (name, at) = to.name;
        let declared = self
            .scopes
            .last()
            .and_then(|scope| self.scoping.find_binding(*scope, name.as_str().into()));
        if let Some(symbol) = declared {
            self.uses(symbol, &name);
            return;
        }
        let (chain, chain_ends): (Vec<String>, Vec<u32>) = to
            .member
            .map(|(member, at)| (member, at.end - self.offset))
            .into_iter()
            .unzip();
        self.analysis.free.push(Free {
            name,
            span: self.local(at),
            chain,
            chain_ends,
            first_is_key: false,
            written: false,
            changed: false,
            shorthand: false,
            asked: false,
            constructed: false,
            instance_type: true,
        });
    }

    /// The script reads `name`, which is `symbol`: noted where it is a
    /// parameter of the script's function.
    fn uses(&mut self, symbol: SymbolId, name: &str) {
        if self.wrapper == Some(self.scoping.symbol_scope_id(symbol))
            && self.args.iter().any(|arg| arg == name)
            && !self.analysis.locals.iter().any(|local| local == name)
        {
            self.analysis.locals.push(name.to_string());
        }
    }

    /// A span of the wrapped program as one of the script's text.
    fn local(&self, span: Span) -> Span {
        Span::new(
            span.start.saturating_sub(self.offset),
            span.end.saturating_sub(self.offset),
        )
    }

    fn suspend(&mut self, at: u32, yields: bool) {
        if at < self.offset {
            return;
        }
        let function = self
            .functions
            .last()
            .filter(|start| **start >= self.offset)
            .map(|start| start - self.offset);
        self.analysis.suspends.push(Suspend {
            at: at - self.offset,
            function,
            yields,
        });
    }

    /// Leaves out what is written from `start` to `end`, but for its line
    /// breaks.
    fn delete(&mut self, start: u32, end: u32) {
        if start < end {
            self.replace(start, end, breaks(self.source, start, end));
        }
    }

    fn replace(&mut self, start: u32, end: u32, text: String) {
        if start >= self.offset {
            let span = self.local(Span::new(start, end));
            self.analysis.edits.push(Edit { span, text });
        }
    }

    /// Leaves out a type that ends an expression, from `start` to `end`.
    /// Where a statement ends with it and the next line would go on with
    /// the statement, a `;` ends it.
    fn delete_last(&mut self, start: u32, end: u32) {
        let mut text = breaks(self.source, start, end);
        if runs_on(self.source, end) {
            text.push(';');
        }
        self.replace(start, end, text);
    }

    /// Whether the identifier is one nothing in the script declares, and
    /// then whether the script assigns to it there, and whether it reads it
    /// for that.
    fn free(&mut self, it: &IdentifierReference<'_>) -> Option<(bool, bool)> {
        let id = it.reference_id.get()?;
        let reference = self.scoping.get_reference(id);
        if !reference.is_value() {
            return None;
        }
        match reference.symbol_id() {
            None => Some((
                reference.is_write(),
                reference.is_write() && reference.is_read(),
            )),
            Some(symbol) => {
                self.uses(symbol, &it.name);
                None
            }
        }
    }

    fn record(&mut self, it: &IdentifierReference<'_>, shorthand: bool) {
        // The wrapper's own text has no names in it.
        if it.span.start < self.offset {
            return;
        }
        let Some((written, changed)) = self.free(it) else {
            return;
        };
        if it.name == "arguments" {
            self.analysis.uses_arguments = true;
            return;
        }
        let Chain {
            names: chain,
            ends,
            first_is_key,
        } = self.chains.remove(&it.span.start).unwrap_or_default();
        let span = self.local(it.span);
        self.analysis.free.push(Free {
            name: it.name.to_string(),
            span,
            chain,
            chain_ends: ends.iter().map(|e| e - self.offset).collect(),
            first_is_key,
            written,
            changed,
            shorthand,
            asked: self.asked.contains(&it.span.start),
            constructed: self.constructed.contains(&it.span.start),
            instance_type: self.instance_types.contains(&it.span.start),
        });
    }

    /// Notes a variable of the script's read for its value.
    fn read_local(&mut self, it: &IdentifierReference<'_>, shorthand: bool) {
        if self.casts == As::Assertion || it.span.start < self.offset {
            return;
        }
        let Some(id) = it.reference_id.get() else {
            return;
        };
        let reference = self.scoping.get_reference(id);
        if let Some(symbol) = reference.symbol_id()
            && reference.is_value()
            && !reference.is_write()
        {
            self.local_reads.push(LocalRead {
                symbol,
                name: it.name.to_string(),
                span: it.span,
                function: self.functions.last().copied(),
                shorthand,
            });
        }
    }

    /// `on.member = v`: notes what `on` is, where a write to a value it
    /// holds could be taken back to.
    fn written_on(&mut self, on: &Expression<'_>) {
        let (on, _) = self.read_as(on);
        if on.span().start < self.offset {
            return;
        }
        let source = match on {
            Expression::StaticMemberExpression(member)
                if !member.optional
                    && !matches!(member.object, Expression::Super(_))
                    // `other.Layout.row = 1`: what a type attached is an
                    // object, and is found another way.
                    && !member
                        .property
                        .name
                        .starts_with(|c: char| c.is_ascii_uppercase()) =>
            {
                ValueSource::Member {
                    object: self.local(member.object.span()),
                    name: member.property.name.to_string(),
                    end: member.property.span.end - self.offset,
                }
            }
            Expression::ComputedMemberExpression(member)
                if !member.optional
                    && !matches!(member.object, Expression::Super(_))
                    && !names_a_type(&member.expression) =>
            {
                ValueSource::Element {
                    object: self.local(member.object.span()),
                    key: self.local(member.expression.span()),
                    end: member.span.end - self.offset,
                }
            }
            Expression::Identifier(id) => {
                let Some(reference) = id.reference_id.get() else {
                    return;
                };
                match self.scoping.get_reference(reference).symbol_id() {
                    None => ValueSource::Free(id.span.start - self.offset),
                    Some(symbol) => {
                        let flags = self.scoping.symbol_flags(symbol);
                        // A function or a class cannot be given the changed
                        // value. A `const` can once it is declared `let`.
                        if !(flags.is_variable() || flags.is_catch_variable()) {
                            return;
                        }
                        ValueSource::Local {
                            span: self.local(id.span),
                            name: id.name.to_string(),
                            symbol: symbol.index() as u32,
                        }
                    }
                }
            }
            _ => return,
        };
        self.analysis.member_writes.push(source);
    }

    /// Where a variable's first value is read from, when that is somewhere a
    /// changed value can be written back to: `object.name`, `object[key]`,
    /// a name nothing in the script declares, or another variable, which
    /// may have a place of its own.
    fn place_of(&self, init: &Expression<'_>) -> Option<ValueSource> {
        if init.span().start < self.offset {
            return None;
        }
        let end = init.span().end - self.offset;
        let source = match init {
            Expression::StaticMemberExpression(member)
                if !member.optional
                    && !matches!(member.object, Expression::Super(_))
                    && !member
                        .property
                        .name
                        .starts_with(|c: char| c.is_ascii_uppercase()) =>
            {
                ValueSource::Member {
                    object: self.local(member.object.span()),
                    name: member.property.name.to_string(),
                    end,
                }
            }
            Expression::ComputedMemberExpression(member)
                if !member.optional
                    && !matches!(member.object, Expression::Super(_))
                    && !names_a_type(&member.expression) =>
            {
                ValueSource::Element {
                    object: self.local(member.object.span()),
                    key: self.local(member.expression.span()),
                    end,
                }
            }
            Expression::Identifier(id) => {
                let reference = id.reference_id.get()?;
                match self.scoping.get_reference(reference).symbol_id() {
                    Some(symbol) => ValueSource::Local {
                        span: self.local(id.span),
                        name: id.name.to_string(),
                        symbol: symbol.index() as u32,
                    },
                    None => ValueSource::Free(id.span.start - self.offset),
                }
            }
            _ => return None,
        };
        Some(source)
    }

    /// Adds the place of the variable `symbol` to `places`, after that of
    /// the variable it was given (`const q = p`), if it has one.
    fn keep_place(&self, symbol: u32, name: &str, places: &mut Vec<Place>) -> bool {
        if places.iter().any(|place| place.symbol == symbol) {
            return true;
        }
        let of = |symbol: u32| {
            let mut declared = self
                .declarators
                .iter()
                .filter(move |d| d.symbol.index() as u32 == symbol);
            declared.next().filter(|_| declared.next().is_none())
        };
        let Some(only) = of(symbol) else {
            return false;
        };
        let assigned = self
            .scoping
            .get_resolved_references(only.symbol)
            .any(|r| r.is_write());
        let (false, Some(init)) = (assigned, &only.init) else {
            return false;
        };
        if let ValueSource::Local {
            name: from, symbol, ..
        } = &init.source
        {
            // One declared further down has nothing yet where this one is
            // given it, and two could be given each other.
            let before = of(*symbol).is_some_and(|d| d.binding_start < only.binding_start);
            if !before || !self.keep_place(*symbol, from, places) {
                return false;
            }
        }
        places.push(Place {
            symbol,
            name: name.to_owned(),
            binding: Span::new(only.binding_start, init.start),
            source: init.source.clone(),
            opens: init.opens.clone(),
            written: false,
            seems_value: false,
        });
        true
    }

    /// Whether something may have been written between the variable's
    /// declaration and `read`: by what runs in between, by what runs before
    /// a loop comes to the read again, or before the function with the read
    /// is called. `effects` is sorted.
    fn is_later(&self, declared: &Declarator, read: &LocalRead) -> bool {
        // Whether one of the effects ends after `from` and by `to`.
        let effect_in = |from: u32, to: u32| {
            let next = self.effects.partition_point(|end| *end <= from);
            self.effects.get(next).is_some_and(|end| *end <= to)
        };
        read.function != declared.function
            || effect_in(declared.end, read.span.start)
            || self.loops.iter().any(|around| {
                around.start >= declared.end
                    && around.start <= read.span.start
                    && read.span.end <= around.end
                    && effect_in(around.start, around.end)
            })
    }

    /// After the visit, the reads that may come after a write to where their
    /// variable's value was read from, whose place is then added to
    /// `places`.
    //
    // Qt 6.11: a variable given the value of a value-type property shows what
    // the property has now, not what it had when the variable was given it.
    // In Ljós's own dialect a constant keeps its value.
    fn read_later(&mut self, places: &mut Vec<Place>) {
        self.effects.sort_unstable();
        let mut declared: HashMap<SymbolId, &Declarator> = HashMap::new();
        for d in &self.declarators {
            declared.insert(d.symbol, d);
        }
        let mut keeps: HashMap<SymbolId, bool> = HashMap::new();
        let mut later = Vec::new();
        for read in &self.local_reads {
            let span = self.local(read.span);
            let symbol = read.symbol.index() as u32;
            // One whose member is written there has an edit of its own.
            let is_written = || {
                self.analysis.member_writes.iter().any(
                    |write| matches!(write, ValueSource::Local { span: at, .. } if *at == span),
                )
            };
            let Some(from) = declared.get(&read.symbol) else {
                continue;
            };
            if from.init.is_none() || !self.is_later(from, read) || is_written() {
                continue;
            }
            let kept = *keeps
                .entry(read.symbol)
                .or_insert_with(|| self.keep_place(symbol, &read.name, places));
            if kept {
                later.push(LaterRead {
                    symbol,
                    name: read.name.clone(),
                    span,
                    shorthand: read.shorthand,
                    constructed: self.constructed.contains(&read.span.start),
                });
            }
        }
        self.analysis.later_reads = later;
    }

    /// Settles which of `places` are written through and which seem to hold
    /// a value type's value, by the variables themselves and those given
    /// them.
    fn settle_places(&self, places: &mut [Place]) {
        for place in &mut *places {
            place.written = self.analysis.member_writes.iter().any(
                |write| matches!(write, ValueSource::Local { symbol, .. } if *symbol == place.symbol),
            );
            place.seems_value = self.local_reads.iter().any(|read| {
                read.symbol.index() as u32 == place.symbol
                    && self.value_reads.contains(&read.span.start)
            });
        }
        // A place comes after that of the variable it was given.
        for at in (0..places.len()).rev() {
            let (before, rest) = places.split_at_mut(at);
            let ValueSource::Local { symbol, .. } = &rest[0].source else {
                continue;
            };
            if let Some(from) = before.iter_mut().find(|place| place.symbol == *symbol) {
                from.written |= rest[0].written;
                from.seems_value |= rest[0].seems_value;
            }
        }
    }

    /// After the visit: a `const` whose members are written becomes `let`,
    /// and a variable declared once with a value read from a place, and
    /// never assigned again, keeps that place.
    fn hold_written_locals(&mut self) {
        let mut seen: Vec<u32> = Vec::new();
        let mut constants: Vec<Span> = Vec::new();
        let mut places: Vec<Place> = Vec::new();
        for write in &self.analysis.member_writes {
            let ValueSource::Local { symbol, name, .. } = write else {
                continue;
            };
            if seen.contains(symbol) {
                continue;
            }
            seen.push(*symbol);
            for d in &self.declarators {
                if d.symbol.index() as u32 == *symbol
                    && let Some(span) = d.constant
                    && !constants.contains(&span)
                {
                    constants.push(span);
                }
            }
            self.keep_place(*symbol, name, &mut places);
        }
        self.read_later(&mut places);
        self.settle_places(&mut places);
        self.analysis.places = places;
        for span in constants {
            self.analysis.edits.push(Edit {
                span,
                text: "let".to_owned(),
            });
        }
    }

    /// Notes `it` as an [`OptionalChain`] and the named members on its
    /// spine as on it: `Window` of `parent?.Window.window` is read off
    /// `parent` only when `parent` is something, and when it is not, the
    /// whole chain is `undefined`. An argument of a call in the chain is
    /// not on the spine.
    fn chain_spine(&mut self, it: &ChainExpression<'_>) {
        let index = self.analysis.optional_chains.len();
        let mut links: Vec<Link> = Vec::new();
        let mut parens: Vec<Span> = Vec::new();
        let mut step = Some(Step::of_chain(&it.expression));
        while let Some(at) = step {
            let (next, optional) = match at {
                Step::Member {
                    object,
                    optional,
                    name,
                    element,
                } => {
                    if let Some(start) = name {
                        self.chain_of.insert(start, index);
                    }
                    if optional {
                        let kind = if element {
                            LinkKind::Element
                        } else {
                            LinkKind::Member
                        };
                        links.push(self.link(object.span(), kind));
                    }
                    (object, optional)
                }
                Step::Call { callee, optional } => {
                    if optional {
                        let this = self.this_of(callee, &mut parens);
                        links.push(self.link(callee.span(), LinkKind::Call(this)));
                    }
                    (callee, optional)
                }
                Step::Through(inner) => (inner, false),
            };
            step = Step::of(next).or_else(|| {
                // `(a?.b)?.c`: where the inner chain stops, so does this
                // one, so the two are one chain.
                let mut around = Vec::new();
                let Expression::ChainExpression(inner) = self.unwrap(next, &mut around) else {
                    return None;
                };
                if !optional || around.is_empty() {
                    return None;
                }
                parens.extend(around.iter().map(|p| self.local(*p)));
                self.absorbed.push(inner.span);
                Some(Step::of_chain(&inner.expression))
            });
        }
        links.reverse();
        self.analysis.optional_chains.push(OptionalChain {
            span: self.local(it.span),
            links,
            parens,
        });
    }

    /// A `?.` written after `before`.
    fn link(&self, before: Span, kind: LinkKind) -> Link {
        // Spaces and comments may stand between the two.
        let rest = &self.source[before.end as usize..];
        let mut at = 0;
        loop {
            let skipped = rest[at..].len() - rest[at..].trim_start().len();
            at += skipped;
            if rest[at..].starts_with("//") {
                at += rest[at..].find('\n').unwrap_or(rest.len() - at);
            } else if rest[at..].starts_with("/*") {
                at += rest[at..].find("*/").map_or(rest.len() - at, |end| end + 2);
            } else if skipped == 0 {
                break;
            }
        }
        let start = before.end + at as u32;
        Link {
            token: self.local(Span::new(start, start + 2)),
            kind,
        }
    }

    /// What `callee?.()` calls its function on, when that is kept: the
    /// object of a callee that is a member, through parentheses (which are
    /// noted, to go) and TypeScript's assertions.
    fn this_of(&self, callee: &Expression<'_>, parens: &mut Vec<Span>) -> Option<This> {
        let mut around = Vec::new();
        let (object, name_end) = match self.unwrap(callee, &mut around) {
            Expression::StaticMemberExpression(m) => {
                parens.extend(around.iter().map(|p| self.local(*p)));
                (&m.object, Some(m.property.span.end))
            }
            Expression::ComputedMemberExpression(m) => {
                parens.extend(around.iter().map(|p| self.local(*p)));
                (&m.object, Some(m.span.end))
            }
            Expression::PrivateFieldExpression(m) => {
                parens.extend(around.iter().map(|p| self.local(*p)));
                (&m.object, None)
            }
            // `(a?.f)?.()`: the chain in parentheses is taken into this
            // one, parentheses and all (see `chain_spine`).
            Expression::ChainExpression(inner) => match &inner.expression {
                ChainElement::StaticMemberExpression(m) => (&m.object, Some(m.property.span.end)),
                ChainElement::ComputedMemberExpression(m) => (&m.object, Some(m.span.end)),
                ChainElement::PrivateFieldExpression(m) => (&m.object, None),
                _ => return None,
            },
            _ => return None,
        };
        if let Expression::Super(_) = object {
            return Some(This::Super);
        }
        Some(This::Value {
            object: self.local(object.span()),
            name_end: name_end.map(|end| end - self.offset),
        })
    }

    /// `expression` as a member whose name is written out: `a.b`, and
    /// `a["b"]`, which is the same read.
    fn named_member<'b, 'a>(&self, expression: &'b Expression<'a>) -> Option<Named<'b, 'a>> {
        match expression {
            Expression::StaticMemberExpression(it) => Some(Named::of_static(it)),
            Expression::ComputedMemberExpression(it) => self.named_element(it),
            _ => None,
        }
    }

    /// A script reads `name` of `object`.
    fn spells(&mut self, object: &Expression<'_>, name: &str) {
        let is_type = matches!(object, Expression::Identifier(id)
            if is_type_name(&id.name) && free_in(self.scoping, id));
        if !is_type {
            self.analysis.spelled.reads(name);
        }
    }

    /// A pattern takes the member `key` names.
    fn takes(&mut self, key: &PropertyKey<'_>, is_computed: bool) {
        if let PropertyKey::StaticIdentifier(name) = key {
            self.analysis.spelled.reads(&name.name);
        } else if let Some(name) = key.as_expression().and_then(constant_key) {
            self.analysis.spelled.reads(name);
        } else {
            self.analysis.spelled.by_key |= is_computed;
        }
    }

    fn named_element<'b, 'a>(&self, it: &'b ComputedMemberExpression<'a>) -> Option<Named<'b, 'a>> {
        let key = it.expression.span();
        let name = constant_key(&it.expression)?;
        // A break in the string is rewritten (`visit_string_literal`), and
        // no edit runs across another: such a key is read as it runs.
        if self.source[key.start as usize..key.end as usize].contains(['\n', '\r']) {
            return None;
        }
        Some(Named {
            object: &it.object,
            name,
            starts: key.start,
            end: it.span.end,
            span: it.span,
            optional: it.optional,
            is_key: true,
        })
    }

    /// A member with a name, read: what it is of the free name it starts at,
    /// and whether it may be an attached object.
    fn member(&mut self, it: Named<'_, '_>) {
        // `A.b.c` is visited from the outside in: the outermost sees the
        // longest chain, and the first to record it wins.
        let mut chain = vec![it.name.to_string()];
        let mut ends = vec![it.end];
        let mut first_is_key = it.is_key;
        let mut object = it.object;
        while let Some(inner) = self.named_member(object) {
            chain.push(inner.name.to_string());
            ends.push(inner.end);
            first_is_key = inner.is_key;
            object = inner.object;
        }
        if let Expression::Identifier(base) = object {
            chain.reverse();
            chain.truncate(2);
            ends.reverse();
            ends.truncate(2);
            self.chains.entry(base.span.start).or_insert(Chain {
                names: chain,
                ends,
                first_is_key,
            });
        }
        self.type_member(it);
    }

    /// `object.Name`, where it is a value the script reads.
    fn type_member(&mut self, it: Named<'_, '_>) {
        if !it.name.starts_with(|c: char| c.is_ascii_uppercase())
            || it.span.start < self.offset
            || self.not_values.contains(&it.span)
        {
            return;
        }
        let base = match it.object {
            Expression::Identifier(id) => Some(id.span.start - self.offset),
            _ => None,
        };
        let through = self
            .named_member(it.object)
            .filter(|inner| !inner.optional)
            .map(|inner| (inner.name.to_string(), self.local(inner.object.span())));
        self.analysis.type_members.push(TypeMember {
            name: it.name.to_string(),
            object: self.local(it.object.span()),
            end: it.end - self.offset,
            base,
            through,
            chain: self.chain_of.get(&it.starts).copied(),
        });
    }
}

impl<'a> Visit<'a> for Reader<'_, '_> {
    fn enter_scope(&mut self, _flags: ScopeFlags, scope_id: &Cell<Option<ScopeId>>) {
        // A scope with no id would leave the stack uneven: the one it is in
        // stands for it.
        if let Some(scope) = scope_id.get().or_else(|| self.scopes.last().copied()) {
            self.scopes.push(scope);
        }
    }

    fn leave_scope(&mut self) {
        self.scopes.pop();
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        // `Reflect.get(item, key)`.
        self.analysis.spelled.by_key |= it.name == "Reflect";
        self.record(it, false);
        self.read_local(it, false);
    }

    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        walk::walk_assignment_expression(self, it);
        let to_local = matches!(&it.left, AssignmentTarget::AssignmentTargetIdentifier(id)
            if !free_in(self.scoping, id));
        if !to_local {
            self.effects.push(it.span.end);
        }
    }

    fn visit_update_expression(&mut self, it: &UpdateExpression<'a>) {
        walk::walk_update_expression(self, it);
        let to_local = matches!(&it.argument, SimpleAssignmentTarget::AssignmentTargetIdentifier(id)
            if !free_in(self.scoping, id));
        if !to_local {
            self.effects.push(it.span.end);
        }
    }

    fn visit_for_statement(&mut self, it: &ForStatement<'a>) {
        // What it starts with runs once.
        let start = it
            .init
            .as_ref()
            .map_or(it.span.start, |init| init.span().end);
        self.loops.push(Span::new(start, it.span.end));
        walk::walk_for_statement(self, it);
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.loops.push(it.body.span());
        walk::walk_for_in_statement(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.loops.push(it.body.span());
        walk::walk_for_of_statement(self, it);
    }

    fn visit_while_statement(&mut self, it: &WhileStatement<'a>) {
        self.loops.push(it.span);
        walk::walk_while_statement(self, it);
    }

    fn visit_do_while_statement(&mut self, it: &DoWhileStatement<'a>) {
        self.loops.push(it.span);
        walk::walk_do_while_statement(self, it);
    }

    // A string that goes on over the end of a line is QML's, not
    // JavaScript's: the module the engine runs needs the break written as an
    // escape. It is one line feed whatever the file ends its lines with. The
    // escape is followed by a line continuation, so that what comes after
    // the string stays on the line it has in the document.
    fn visit_string_literal(&mut self, it: &StringLiteral<'a>) {
        if it.span.start < self.offset {
            return;
        }
        self.analysis.spelled.writes(&it.value);
        let raw = &self.source[it.span.start as usize..it.span.end as usize];
        if !raw.contains(['\n', '\r']) {
            return;
        }
        let bytes = raw.as_bytes();
        let mut at = 0;
        while at < bytes.len() {
            let len = match bytes[at] {
                // An escape keeps what follows it: `\` and a break join
                // the two lines.
                b'\\' => {
                    at += 2;
                    if bytes.get(at - 1) == Some(&b'\r') && bytes.get(at) == Some(&b'\n') {
                        at += 1;
                    }
                    continue;
                }
                b'\r' if bytes.get(at + 1) == Some(&b'\n') => 2,
                b'\r' | b'\n' => 1,
                _ => {
                    at += 1;
                    continue;
                }
            };
            let start = it.span.start + at as u32;
            let span = self.local(Span::new(start, start + len));
            self.analysis.edits.push(Edit {
                span,
                text: "\\n\\\n".to_owned(),
            });
            at += len as usize;
        }
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        if it.span.start >= self.offset {
            let constant = (it.kind == VariableDeclarationKind::Const)
                .then(|| self.local(Span::new(it.span.start, it.span.start + 5)));
            for d in &it.declarations {
                let BindingPattern::BindingIdentifier(id) = &d.id else {
                    continue;
                };
                let Some(symbol) = id.symbol_id.get() else {
                    continue;
                };
                let init = d.init.as_ref().and_then(|init| {
                    let (value, opens) = self.read_as(init);
                    Some(Init {
                        source: self.place_of(value)?,
                        start: value.span().start - self.offset,
                        opens,
                    })
                });
                self.declarators.push(Declarator {
                    symbol,
                    constant,
                    binding_start: id.span.start - self.offset,
                    init,
                    end: d.span.end,
                    function: self.functions.last().copied(),
                });
            }
        }
        walk::walk_variable_declaration(self, it);
    }

    fn visit_template_element(&mut self, it: &TemplateElement<'a>) {
        if let Some(text) = &it.value.cooked {
            self.analysis.spelled.writes(text);
        }
    }

    fn visit_binding_property(&mut self, it: &BindingProperty<'a>) {
        self.takes(&it.key, it.computed);
        walk::walk_binding_property(self, it);
    }

    fn visit_assignment_target_property_property(
        &mut self,
        it: &AssignmentTargetPropertyProperty<'a>,
    ) {
        self.takes(&it.name, it.computed);
        walk::walk_assignment_target_property_property(self, it);
    }

    fn visit_object_property(&mut self, it: &ObjectProperty<'a>) {
        if let PropertyKey::StaticIdentifier(name) = &it.key {
            self.analysis.spelled.writes(&name.name);
        }
        if it.shorthand
            && let Expression::Identifier(id) = &it.value
        {
            self.record(id, true);
            self.read_local(id, true);
            return;
        }
        walk::walk_object_property(self, it);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.analysis.spelled.reads(&it.binding.name);
        self.record(&it.binding, true);
        if let Some(init) = &it.init {
            self.visit_expression(init);
        }
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        self.spells(&it.object, &it.property.name);
        self.member(Named::of_static(it));
        if let Expression::Identifier(id) = &it.object
            && VALUE_MEMBERS.contains(&it.property.name.as_str())
        {
            self.value_reads.insert(id.span.start);
        }
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        match constant_key(&it.expression) {
            Some(name) => self.spells(&it.object, name),
            None if matches!(it.expression, Expression::NumericLiteral(_)) => {}
            None => self.analysis.spelled.by_key = true,
        }
        if let Some(named) = self.named_element(it) {
            self.member(named);
        }
        walk::walk_computed_member_expression(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &SimpleAssignmentTarget<'a>) {
        self.not_values.push(it.span());
        match it {
            SimpleAssignmentTarget::StaticMemberExpression(member) if !member.optional => {
                self.written_on(&member.object);
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) if !member.optional => {
                self.written_on(&member.object);
            }
            _ => {}
        }
        // `((a as T)! as U) = 1` assigns to `a` too: none of what is around
        // it is read for its value.
        let mut inner = it.get_expression();
        while let Some(on) = inner {
            self.not_values.push(on.span());
            inner = match on {
                Expression::ParenthesizedExpression(n) => Some(&n.expression),
                Expression::TSAsExpression(n) => Some(&n.expression),
                Expression::TSSatisfiesExpression(n) => Some(&n.expression),
                Expression::TSNonNullExpression(n) => Some(&n.expression),
                Expression::TSTypeAssertion(n) => Some(&n.expression),
                Expression::TSInstantiationExpression(n) => Some(&n.expression),
                Expression::StaticMemberExpression(member) if !member.optional => {
                    self.written_on(&member.object);
                    None
                }
                Expression::ComputedMemberExpression(member) if !member.optional => {
                    self.written_on(&member.object);
                    None
                }
                _ => None,
            };
        }
        walk::walk_simple_assignment_target(self, it);
    }

    fn visit_unary_expression(&mut self, it: &UnaryExpression<'a>) {
        if it.operator == UnaryOperator::Typeof {
            let mut of = &it.argument;
            while let Expression::ParenthesizedExpression(inner) = of {
                of = &inner.expression;
            }
            if let Expression::Identifier(id) = of {
                self.asked.push(id.span.start);
            }
        }
        walk::walk_unary_expression(self, it);
    }

    fn visit_binary_expression(&mut self, it: &BinaryExpression<'a>) {
        if it.operator == BinaryOperator::Instanceof {
            let mut of = &it.right;
            while let Expression::ParenthesizedExpression(inner) = of {
                of = &inner.expression;
            }
            // `C.ToolTip`: the type through a namespace the file imports.
            if let Some(member) = self.named_member(of)
                && !member.optional
            {
                of = member.object;
            }
            if let Expression::Identifier(id) = of {
                self.instance_types.push(id.span.start);
            }
        }
        walk::walk_binary_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        self.not_values.push(it.callee.span());
        let mut base = &it.callee;
        loop {
            base = match base {
                Expression::StaticMemberExpression(member) => &member.object,
                Expression::ComputedMemberExpression(member) => &member.object,
                _ => break,
            };
        }
        if let Expression::Identifier(id) = base {
            self.constructed.push(id.span.start);
        }
        walk::walk_new_expression(self, it);
        if !changes_nothing(self.scoping, &it.callee) {
            self.effects.push(it.span.end);
        }
    }

    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        let (scoping, shadowed) = (self.scoping, self.shadowed);
        let is_macro = |id: &IdentifierReference<'_>| {
            free_in(scoping, id) && !shadowed.contains(&id.name.as_str())
        };
        if let Some(message) = message::tagged_message_in(it, &is_macro) {
            self.message_site(&it.tag, it.span, message);
        }
        self.not_values.push(it.tag.span());
        walk::walk_tagged_template_expression(self, it);
        self.effects.push(it.span.end);
    }

    fn visit_chain_expression(&mut self, it: &ChainExpression<'a>) {
        if it.span.start >= self.offset && !self.absorbed.contains(&it.span) {
            self.chain_spine(it);
        }
        walk::walk_chain_expression(self, it);
    }

    fn visit_function(&mut self, it: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        self.functions.push(it.span.start);
        walk::walk_function(self, it, flags);
        self.functions.pop();
    }

    fn visit_arrow_function_expression(&mut self, it: &oxc_ast::ast::ArrowFunctionExpression<'a>) {
        self.functions.push(it.span.start);
        self.enter_scope(ScopeFlags::Function | ScopeFlags::Arrow, &it.scope_id);
        // JavaScript lets no line end between `async` and the parentheses,
        // nor between them and `=>`. So they take the places of the first
        // and the last type, and the types' line breaks are inside them.
        let (open, close) = (it.params.span.start, it.params.span.end - 1);
        if let Some(types) = &it.type_parameters {
            let lines = breaks(self.source, types.span.start, open);
            self.replace(types.span.start, open + 1, format!("({lines}"));
        }
        self.visit_formal_parameters(&it.params);
        if let Some(returns) = &it.return_type {
            let lines = breaks(self.source, close, returns.span.end);
            self.replace(close, returns.span.end, format!("{lines})"));
        }
        self.visit_arrow_function_body(&it.body);
        self.leave_scope();
        self.functions.pop();
    }

    fn visit_await_expression(&mut self, it: &oxc_ast::ast::AwaitExpression<'a>) {
        self.suspend(it.span.start, false);
        walk::walk_await_expression(self, it);
        self.effects.push(it.span.end);
    }

    fn visit_yield_expression(&mut self, it: &oxc_ast::ast::YieldExpression<'a>) {
        self.suspend(it.span.start, true);
        walk::walk_yield_expression(self, it);
        self.effects.push(it.span.end);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        let (scoping, shadowed) = (self.scoping, self.shadowed);
        let is_macro = |id: &IdentifierReference<'_>| {
            free_in(scoping, id) && !shadowed.contains(&id.name.as_str())
        };
        if let Some(message) = message::call_message_in(it, &is_macro) {
            self.message_site(&it.callee, it.span, message);
        }
        self.not_values.push(it.callee.span());
        if let Some((callee, args)) = call_args(it)
            && let Expression::Identifier(id) = &it.callee
            && it.span.start >= self.offset
            && id
                .reference_id
                .get()
                .is_some_and(|id| self.scoping.get_reference(id).symbol_id().is_none())
        {
            self.analysis.calls.push(Call { callee, args });
        }
        walk::walk_call_expression(self, it);
        if !changes_nothing(self.scoping, &it.callee) {
            self.effects.push(it.span.end);
        }
    }

    fn visit_ts_type_annotation(&mut self, it: &TSTypeAnnotation<'a>) {
        self.delete(it.span.start, it.span.end);
    }

    fn visit_ts_type_parameter_declaration(&mut self, it: &TSTypeParameterDeclaration<'a>) {
        self.delete(it.span.start, it.span.end);
    }

    fn visit_ts_type_parameter_instantiation(&mut self, it: &TSTypeParameterInstantiation<'a>) {
        self.delete(it.span.start, it.span.end);
    }

    fn visit_ts_as_expression(&mut self, it: &TSAsExpression<'a>) {
        let Some(to) = self.cast_to(it) else {
            let (start, end) = (it.expression.span().end, it.span.end);
            // Qt reads a line after a cast that starts with `[` or `(` as
            // more of it (Qt 6.11.2, by running qml6).
            if self.casts == As::Assertion {
                self.delete_last(start, end);
            } else {
                self.delete(start, end);
            }
            self.visit_expression(&it.expression);
            return;
        };
        let at = to.name.1;
        let end = to.member.as_ref().map_or(at.end, |(_, at)| at.end);
        self.analysis.casts.push(Cast {
            value: self.local(it.expression.span()),
            name: self.local(Span::new(at.start, end)),
            end: it.span.end - self.offset,
        });
        self.visit_expression(&it.expression);
        self.cast_name(to);
    }

    fn visit_ts_satisfies_expression(&mut self, it: &TSSatisfiesExpression<'a>) {
        self.delete_last(it.expression.span().end, it.span.end);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_non_null_expression(&mut self, it: &TSNonNullExpression<'a>) {
        self.delete(it.expression.span().end, it.span.end);
        self.visit_expression(&it.expression);
    }

    fn visit_ts_type_assertion(&mut self, it: &TSTypeAssertion<'a>) {
        let (start, value) = (it.span.start, it.expression.span());
        let lines = breaks(self.source, start, value.start);
        if lines.is_empty() {
            self.delete(start, value.start);
        } else {
            // A `return`, a `throw` or a `yield` ends where its line does.
            self.replace(start, value.start, format!("({lines}"));
            self.replace(value.end, value.end, ")".into());
        }
        self.visit_expression(&it.expression);
    }
}

/// A property binding written as a block has no `return`: its value is
/// that of the last expression statement it ran, as the completion value of
/// a script is (Qt 6.11.2, by running qml6). The edits that make each such
/// statement of `text` (a block) return its expression: the last statement
/// of a block, of both branches of an `if` and of a label. What opens each
/// is apart from what closes it: a cast that is all of the expression is
/// inside both.
pub(crate) fn completion_returns(text: &str) -> (Vec<Edit>, Vec<Edit>) {
    fn tails(statement: &Statement<'_>, out: &mut Vec<Span>) {
        match statement {
            Statement::ExpressionStatement(it) => out.push(it.expression.span()),
            Statement::BlockStatement(it) => {
                if let Some(last) = it.body.last() {
                    tails(last, out);
                }
            }
            Statement::IfStatement(it) => {
                tails(&it.consequent, out);
                if let Some(alternate) = &it.alternate {
                    tails(alternate, out);
                }
            }
            // `{ k: 1 }` is a block whose statement has a label.
            Statement::LabeledStatement(it) => tails(&it.body, out),
            _ => {}
        }
    }
    let prefix = "function $h() {\n";
    let wrapped = format!("{prefix}{text}\n}}");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &wrapped, SourceType::ts()).parse_qml_script();
    if !parsed.diagnostics.is_empty() {
        return Default::default();
    }
    let Some(Statement::FunctionDeclaration(function)) = parsed.program.body.first() else {
        return Default::default();
    };
    let Some(body) = &function.body else {
        return Default::default();
    };
    let mut spans = Vec::new();
    if let Some(last) = body.statements.last() {
        tails(last, &mut spans);
    }
    let shift = prefix.len() as u32;
    spans
        .into_iter()
        .map(|span| {
            let (start, end) = (span.start - shift, span.end - shift);
            (
                Edit {
                    span: Span::new(start, start),
                    text: "return (".into(),
                },
                Edit {
                    span: Span::new(end, end),
                    text: ")".into(),
                },
            )
        })
        .unzip()
}

/// The script's text with the edits made. Edits must not overlap.
pub(crate) fn apply(text: &str, edits: &[Edit]) -> String {
    let mut edits: Vec<&Edit> = edits.iter().collect();
    edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
    let mut out = String::with_capacity(text.len() + 16 * edits.len());
    let mut at = 0usize;
    for edit in edits {
        let (start, end) = (edit.span.start as usize, edit.span.end as usize);
        if start < at || end > text.len() {
            continue;
        }
        out.push_str(&text[at..start]);
        out.push_str(&edit.text);
        at = end;
    }
    out.push_str(&text[at..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn free(text: &str, form: Form, args: &[&str]) -> Vec<String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        analyze(text, form, &args)
            .unwrap()
            .free
            .into_iter()
            .map(|free| format!("{}{:?}", free.name, free.chain))
            .collect()
    }

    #[test]
    fn a_line_break_in_a_string_is_written_as_an_escape() {
        let edited = |text: &str| {
            let analysis = analyze(text, Form::Expression, &[]).unwrap();
            apply(text, &analysis.edits)
        };
        assert_eq!(edited("\"a\nb\" + 'c\r\nd'"), "\"a\\n\\\nb\" + 'c\\n\\\nd'");
        assert_eq!(edited("\"a\rb\""), "\"a\\n\\\nb\"");
        // A line continuation and a template are JavaScript already.
        assert_eq!(edited("\"a\\\nb\""), "\"a\\\nb\"");
        assert_eq!(edited("\"a\\\r\nb\""), "\"a\\\r\nb\"");
        assert_eq!(edited("`a\nb`"), "`a\nb`");
        // An escaped backslash does not escape the break after it.
        assert_eq!(edited("\"a\\\\\nb\""), "\"a\\\\\\n\\\nb\"");
        // The lines after the string keep their numbers.
        let text = "\"a\nb\" +\nwidth";
        assert_eq!(edited(text).lines().count(), text.lines().count());
    }

    #[test]
    fn locals_and_parameters_are_not_free() {
        assert_eq!(
            free(
                "{ var a = 1; mouse.x + a + width }",
                Form::Statement,
                &["mouse"]
            ),
            ["width[]"]
        );
        assert_eq!(free("(x => x + y)(1)", Form::Expression, &[]), ["y[]"]);
    }

    #[test]
    fn member_chains_are_kept_for_the_base() {
        assert_eq!(
            free(
                "Text.AlignLeft | Image.Fill.Stretch.x",
                Form::Expression,
                &[]
            ),
            ["Text[\"AlignLeft\"]", "Image[\"Fill\", \"Stretch\"]"]
        );
    }

    #[test]
    fn a_key_written_out_is_a_member_of_the_chain() {
        let text = "Text['AlignLeft'] | Q[\"Image\"].Fill[`Stretch`] | Q?.['Text']?.Wrap \
                    | A[k].b | B.c[k] | C[`${k}`] | D['a\nb']";
        assert_eq!(
            free(text, Form::Expression, &[]),
            [
                "Text[\"AlignLeft\"]",
                "Q[\"Image\", \"Fill\"]",
                "Q[\"Text\", \"Wrap\"]",
                "A[]",
                "k[]",
                "B[\"c\"]",
                "k[]",
                "C[]",
                "k[]",
                "D[]",
            ]
        );
        let analysis = analyze(text, Form::Expression, &[]).unwrap();
        let ends: Vec<Vec<&str>> = analysis.free[..3]
            .iter()
            .map(|free| {
                free.chain_ends
                    .iter()
                    .map(|end| &text[free.span.start as usize..*end as usize])
                    .collect()
            })
            .collect();
        assert_eq!(
            ends,
            [
                vec!["Text['AlignLeft']"],
                vec!["Q[\"Image\"]", "Q[\"Image\"].Fill"],
                vec!["Q?.['Text']", "Q?.['Text']?.Wrap"],
            ]
        );
        let keyed = |text| {
            let analysis = analyze(text, Form::Expression, &[]).unwrap();
            analysis.free[0].first_is_key
        };
        assert!(keyed("A['B']") && keyed("A['B'].C") && keyed("A?.['B']['C']"));
        assert!(!keyed("A.B") && !keyed("A.B['C']") && !keyed("A[k]") && !keyed("A"));
    }

    #[test]
    fn typescript_is_stripped() {
        let text = "function f(a: int, b: string, c: Item): bool { return (a as any)! + <int>b }";
        let analysis = analyze(text, Form::Function, &[]).unwrap();
        // The parameters of types a script's value is one of are made so.
        assert_eq!(
            apply(text, &analysis.edits),
            "function f(a, b, c) { a = Number(a) | 0; b = String(b); return (a) + b }"
        );
        assert_eq!(analysis.function_params, ["a", "b", "c"]);
    }

    // What an exception is told at is a line of the text as written.
    #[test]
    fn a_cast_over_lines_leaves_its_lines() {
        let edited = |text: &str| {
            let analysis = analyze(text, Form::Statement, &[]).unwrap();
            apply(text, &analysis.edits)
        };
        assert_eq!(edited("{ a\n as Text\n b }"), "{ a\n\n b }");
        assert_eq!(edited("{ a as\n Text\n b }"), "{ a\n\n b }");
        assert_eq!(
            edited("{ a // the label\n as\r\n Text; b }"),
            "{ a\n\n; b }"
        );
        // JavaScript ends a line at each of these, in a comment too.
        for end in ["\n", "\r", "\r\n", "\u{2028}", "\u{2029}"] {
            assert_eq!(
                edited(&format!("{{ a{end} as Text; b }}")),
                "{ a\n; b }",
                "{end:?}"
            );
            let text = format!("{{ a /*{end}*/ as{end} Text; b }}");
            assert_eq!(edited(&text), "{ a\n\n; b }", "{end:?}");
            // A cast the running program makes leaves them too.
            let analysis = analyze_with(&text, Form::Statement, &[], &[], As::Cast).unwrap();
            assert_eq!(
                apply(&text, &analysis.casts[0].edits(&text)),
                "{ __ljos_as(a, \n\nText); b }",
                "{end:?}"
            );
        }
    }

    #[test]
    fn a_type_over_lines_leaves_its_lines() {
        let edited = |text: &str| {
            let analysis = analyze(text, Form::Function, &[]).unwrap();
            apply(text, &analysis.edits)
        };
        for (written, runs) in [
            (
                "function f(\n a: {\n  x: number\n }\n): void { a }",
                "function f(\n a\n\n\n) { a }",
            ),
            (
                "function f<\n T\n>(a: T): {\n x: T\n} { a }",
                "function f\n\n(a)\n\n { a }",
            ),
            (
                "function f(a) { let b: {\n x: number\n} = g<\n T>(a); b }",
                "function f(a) { let b\n\n = g\n(a); b }",
            ),
            (
                "function f(a) { return a satisfies {\n x: number\n} }",
                "function f(a) { return a\n\n }",
            ),
            // No line may end between `async`, the parentheses and `=>`,
            // nor after `return`.
            (
                "function f(a) { return async <\n T\n>(b: T): Promise<\n T\n> => b }",
                "function f(a) { return async (\n\nb\n\n) => b }",
            ),
            (
                "function f(a) { return (): {\n x: number\n} => ({ x: a }) }",
                "function f(a) { return (\n\n) => ({ x: a }) }",
            ),
            (
                "function f(a) { return <{\n x: number\n}>a as T }",
                "function f(a) { return (\n\na) }",
            ),
        ] {
            let edited = edited(written);
            assert_eq!(edited, runs, "{written}");
            assert!(analyze(&edited, Form::Function, &[]).is_ok(), "{edited}");
        }
    }

    #[test]
    fn a_statement_a_type_ends_does_not_run_on_into_the_next_line() {
        let edited = |text: &str| {
            let analysis = analyze(text, Form::Statement, &[]).unwrap();
            apply(text, &analysis.edits)
        };
        for next in ["[1].length", "(g)()", "`x`.length"] {
            for kind in ["as", "satisfies"] {
                assert_eq!(
                    edited(&format!("{{ let b = a {kind} T\n{next} }}")),
                    format!("{{ let b = a;\n{next} }}")
                );
            }
            assert_eq!(
                edited(&format!(
                    "{{ b = a satisfies {{\n x: T }} // why\n\n{next} }}"
                )),
                format!("{{ b = a\n; // why\n\n{next} }}")
            );
            assert_eq!(
                edited(&format!("{{ b = a satisfies T /* [\n */ {next} }}")),
                format!("{{ b = a; /* [\n */ {next} }}")
            );
        }
        // What goes on with the statement in TypeScript too, or ends it in
        // JavaScript too.
        for rest in ["\n+ 1", "\n, c = 1", "; [1].length", "\nc = [1]"] {
            assert_eq!(
                edited(&format!("{{ b = a satisfies T{rest} }}")),
                format!("{{ b = a{rest} }}")
            );
        }
        assert_eq!(edited("{ b = (a satisfies T)\n[1] }"), "{ b = (a)\n[1] }");
    }

    #[test]
    fn shorthand_and_arguments_are_noticed() {
        let analysis = analyze("({ width }, arguments[0])", Form::Expression, &[]).unwrap();
        assert!(analysis.uses_arguments);
        assert!(analysis.free[0].shorthand);
    }

    #[test]
    fn a_name_whose_type_is_asked_is_marked() {
        let analysis = analyze(
            "typeof a + typeof (b) + c + typeof d.e",
            Form::Expression,
            &[],
        )
        .unwrap();
        let asked: Vec<bool> = analysis.free.iter().map(|free| free.asked).collect();
        assert_eq!(asked, [true, true, false, false]);
    }

    #[test]
    fn a_type_right_of_instanceof_is_marked_alone_or_through_a_namespace() {
        let analysis = analyze(
            "a instanceof B || c instanceof (D) || E instanceof F.G || h instanceof I.J.K || l instanceof m.n || o instanceof P['Q']",
            Form::Expression,
            &[],
        )
        .unwrap();
        let typed: Vec<&str> = analysis
            .free
            .iter()
            .filter(|free| free.instance_type)
            .map(|free| free.name.as_str())
            .collect();
        // `I.J.K` is a member of a type, `m.n` of a value; `m` is marked,
        // and resolving it as a type changes nothing, as for `B`.
        assert_eq!(typed, ["B", "D", "F", "m", "P"]);
    }

    #[test]
    fn a_cast_is_asked_when_the_script_runs() {
        let cast = |text: &str| {
            let args = ["m".to_owned()];
            let analysis = analyze_with(text, Form::Statement, &args, &[], As::Cast).unwrap();
            let mut edits = analysis.edits.clone();
            edits.extend(analysis.casts.iter().flat_map(|cast| cast.edits(text)));
            let types: Vec<String> = analysis
                .free
                .iter()
                .filter(|free| free.instance_type)
                .map(|free| format!("{}{:?}", free.name, free.chain))
                .collect();
            (apply(text, &edits), types.join(" "), analysis.locals)
        };
        let made = |text: &str| cast(text).0;
        assert_eq!(
            cast("{ a as Item }"),
            ("{ __ljos_as(a, Item) }".into(), "Item[]".into(), vec![])
        );
        // Through a namespace, and one cast of another.
        assert_eq!(
            cast("{ (a.b as Q.Text as (Item))?.c }"),
            (
                "{ (__ljos_as(__ljos_as(a.b, Q.Text), Item))?.c }".into(),
                "Q[\"Text\"] Item[]".into(),
                vec![]
            )
        );
        // A name written with escapes is the name it reads as.
        assert_eq!(
            cast(r"{ a as \u0049tem; b as \u0051.\u0054ext; const T = Item; c as \u0054 }"),
            (
                concat!(
                    r"{ __ljos_as(a, \u0049tem); __ljos_as(b, \u0051.\u0054ext); ",
                    r"const T = Item; __ljos_as(c, \u0054) }"
                )
                .into(),
                "Item[] Q[\"Text\"]".into(),
                vec![]
            )
        );
        // A name of the script's own, and one of its parameters.
        assert_eq!(
            cast("{ const T = Item; f(o => o as T); a as m }"),
            (
                "{ const T = Item; f(o => __ljos_as(o, T)); __ljos_as(a, m) }".into(),
                String::new(),
                vec!["m".into()]
            )
        );
        // It binds as a comparison does, and names are QML's, not
        // TypeScript's.
        assert_eq!(
            made("{ x = 1 + 2 as int === b as string }"),
            "{ x = __ljos_as(1 + 2, int) === __ljos_as(b, string) }"
        );
        // The lines after it keep their numbers.
        assert_eq!(
            made("{ a as // of\n\n Item }"),
            "{ __ljos_as(a, \n\nItem) }"
        );
        // What only TypeScript reads as a type goes, as does the type of
        // what is assigned to.
        assert_eq!(
            made("{ f(a as const, b as Item[], c as A | B, d as Foo<int>, e as never) }"),
            "{ f(a, b, c, d, e) }"
        );
        assert_eq!(
            made("{ (a as Item) = b as Item }"),
            "{ (a) = __ljos_as(b, Item) }"
        );
        // However much is around it, and wherever it is assigned to.
        for (text, js) in [
            ("{ (a as Item as Item) = b }", "{ (a) = b }"),
            ("{ ((a as Item) as Item) = b }", "{ ((a)) = b }"),
            ("{ ((a) as Item) = b }", "{ ((a)) = b }"),
            ("{ ((a as Item)!) = b }", "{ ((a)) = b }"),
            ("{ (a! as Item) = b }", "{ (a) = b }"),
            ("{ (a as Item satisfies Item) = b }", "{ (a) = b }"),
            ("{ (a satisfies Item as Item) = b }", "{ (a) = b }"),
            ("{ (<Item>(a as Item)) = b }", "{ ((a)) = b }"),
            ("{ (<Item>a as Item) = b }", "{ (a) = b }"),
            ("{ (o.p as Item as Item) = b }", "{ (o.p) = b }"),
            ("{ (o[k] as Item as Item) = b }", "{ (o[k]) = b }"),
            ("{ (a as Item as Item) += b }", "{ (a) += b }"),
            ("{ (a as Item as Item)++ }", "{ (a)++ }"),
            ("{ --(a as Item as Item) }", "{ --(a) }"),
            ("{ [(a as Item as Item)] = b }", "{ [(a)] = b }"),
            ("{ [...(a as Item as Item)] = b }", "{ [...(a)] = b }"),
            (
                "{ ({ k: (a as Item as Item) = c } = b) }",
                "{ ({ k: (a) = c } = b) }",
            ),
            (
                "{ for ((a as Item as Item) of b) {} }",
                "{ for ((a) of b) {} }",
            ),
            // What the member is on and its key are values.
            (
                "{ ((a as Item).p as Item as Item) = b }",
                "{ ((__ljos_as(a, Item)).p) = b }",
            ),
            (
                "{ (o[k as Item] as Item as Item) = b }",
                "{ (o[__ljos_as(k, Item)]) = b }",
            ),
        ] {
            assert_eq!(made(text), js, "{text}");
        }
        // The value a cast gives is not the member it was read from.
        let analysis =
            analyze_with("(o.f as T)?.()", Form::Expression, &[], &[], As::Cast).unwrap();
        assert_eq!(
            analysis.optional_chains[0].links[0].kind,
            LinkKind::Call(None)
        );
        // A type is the name it reads as, whatever escapes it has.
        let escaped = r"[5 as \u0069nt, a as \u0049tem, a as Q.\u0049tem]";
        let analysis = analyze_with(escaped, Form::Expression, &[], &[], As::Cast).unwrap();
        assert_eq!(analysis.casts.len(), 3);
        // TypeScript's own `as` asks nothing.
        let analysis = analyze("a as Item", Form::Expression, &[]).unwrap();
        assert!(analysis.casts.is_empty() && analysis.free.len() == 1);
    }

    #[test]
    fn a_member_written_through_a_cast_is_of_the_value_the_cast_was_given() {
        let written = |text: &str| {
            let analysis = analyze_with(text, Form::Statement, &[], &[], As::Cast).unwrap();
            let places = analysis.places.iter();
            let places: Vec<String> = places.map(|place| place.opens.clone()).collect();
            (analysis.member_writes, places)
        };
        let (on, _) = written("{ ((o.font) as Q.font).bold = true }");
        let [ValueSource::Member { name, end, .. }] = &on[..] else {
            panic!("{on:?}");
        };
        assert_eq!((name.as_str(), *end), ("font", 10));
        let (_, places) = written("{ const f = o.font as font; f.bold = true }");
        assert_eq!(places, ["__ljos_as("]);
        let (_, places) = written("{ const f = o.font; f.bold = true }");
        assert_eq!(places, [""]);
        // An object's cast is no place, and what it gives has its own members.
        let (on, places) =
            written("{ (o.child as Item).x = 1; const c = o.child as Item; c.y = 2 }");
        assert!(matches!(&on[..], [ValueSource::Local { .. }]), "{on:?}");
        assert!(places.is_empty());
    }

    #[test]
    fn a_name_that_new_makes_one_of_is_marked() {
        let analysis = analyze(
            "new A(b) + new C.D[e].F() + new (G)()",
            Form::Expression,
            &[],
        )
        .unwrap();
        let made: Vec<String> = analysis
            .free
            .iter()
            .filter(|free| free.constructed)
            .map(|free| free.name.clone())
            .collect();
        assert_eq!(made, ["A", "C"]);
    }

    #[test]
    fn a_name_changed_by_what_it_was_is_told_from_one_only_given_a_value() {
        let text = "{ a = a; b += 1; c++; --d; [e] = [1]; ({ f, g: g } = o); for (h of o); i ??= 1; k.l += 1 }";
        let analysis = analyze(text, Form::Statement, &[]).unwrap();
        let of = |is: fn(&Free) -> bool| {
            let mut names: Vec<&str> = analysis
                .free
                .iter()
                .filter(|free| is(free))
                .map(|free| free.name.as_str())
                .collect();
            names.sort_unstable();
            names.concat()
        };
        assert_eq!(of(|free| free.written), "abcdefghi");
        assert_eq!(of(|free| free.changed), "bcdi");
    }

    #[test]
    fn writes_and_chain_ends_are_noticed() {
        let text = "{ count++; total = count + NS.Layout.row }";
        let analysis = analyze(text, Form::Statement, &[]).unwrap();
        let written: Vec<(&str, bool)> = analysis
            .free
            .iter()
            .map(|f| (f.name.as_str(), f.written))
            .collect();
        assert_eq!(
            written,
            [
                ("count", true),
                ("total", true),
                ("count", false),
                ("NS", false)
            ]
        );
        let ns = &analysis.free[3];
        let ends: Vec<&str> = ns
            .chain_ends
            .iter()
            .map(|e| &text[ns.span.start as usize..*e as usize])
            .collect();
        assert_eq!(ends, ["NS.Layout", "NS.Layout.row"]);
    }

    #[test]
    fn members_named_as_types_are_noticed_where_they_are_read() {
        let text = "a.Layout.row + (b.c).Keys.enabled + d?.Layout.row + e.Run() + (f.Layout = 1)";
        let analysis = analyze(text, Form::Expression, &[]).unwrap();
        let found: Vec<(&str, &str, bool, Option<&str>)> = analysis
            .type_members
            .iter()
            .map(|m| {
                (
                    &text[m.object.start as usize..m.object.end as usize],
                    &text[m.object.start as usize..m.end as usize],
                    m.base.is_some(),
                    m.chain.map(|c| {
                        &text
                            [m.object.start as usize..analysis.optional_chains[c].span.end as usize]
                    }),
                )
            })
            .collect();
        // A member after `?.` is read too, and knows where its chain ends so
        // the whole rest of it can stop when the object is nothing.
        assert_eq!(
            found,
            [
                ("a", "a.Layout", true, None),
                ("(b.c)", "(b.c).Keys", false, None),
                ("d", "d?.Layout", true, Some("d?.Layout.row")),
            ]
        );
        let text =
            "a['Layout'].row + d?.['Layout'].row + e['Run']() + (f['Layout'] = 1) + g[Layout]";
        let analysis = analyze(text, Form::Expression, &[]).unwrap();
        let found: Vec<(&str, bool)> = analysis
            .type_members
            .iter()
            .map(|m| {
                (
                    &text[m.object.start as usize..m.end as usize],
                    m.chain.is_some(),
                )
            })
            .collect();
        assert_eq!(found, [("a['Layout']", false), ("d?.['Layout']", true)]);
    }

    #[test]
    fn the_links_of_optional_chains_are_noticed() {
        let text = "a?.b.c /* ?. */ ?.[k]?.(1).Keys + (x?.y)?.z + (o.f)?.()";
        let analysis = analyze(text, Form::Expression, &[]).unwrap();
        let cut = |span: Span| &text[span.start as usize..span.end as usize];
        // What the chain up to each `?.` is, the `?.`, and what follows it.
        type Links<'t> = Vec<(&'t str, &'t str, String)>;
        let chains: Vec<(&str, Links, Vec<&str>)> = analysis
            .optional_chains
            .iter()
            .map(|chain| {
                let links = chain
                    .links
                    .iter()
                    .map(|link| {
                        let kind = match &link.kind {
                            LinkKind::Call(Some(This::Value { object, .. })) => {
                                format!("call on {}", cut(*object))
                            }
                            kind => format!("{kind:?}"),
                        };
                        let before = &text[chain.span.start as usize..link.token.start as usize];
                        (before, cut(link.token), kind)
                    })
                    .collect();
                let parens = chain.parens.iter().map(|p| cut(*p)).collect();
                (cut(chain.span), links, parens)
            })
            .collect();
        let call = |on: &str| format!("call on {on}");
        assert_eq!(
            chains,
            [
                (
                    "a?.b.c /* ?. */ ?.[k]?.(1).Keys",
                    vec![
                        ("a", "?.", "Member".to_owned()),
                        ("a?.b.c /* ?. */ ", "?.", "Element".to_owned()),
                        // `[k]` is read off `a?.b.c`, which the call keeps.
                        ("a?.b.c /* ?. */ ?.[k]", "?.", call("a?.b.c")),
                    ],
                    vec![],
                ),
                // The chain in parentheses is taken into the one around it.
                (
                    "(x?.y)?.z",
                    vec![
                        ("(x", "?.", "Member".to_owned()),
                        ("(x?.y)", "?.", "Member".to_owned()),
                    ],
                    vec!["(x?.y)"],
                ),
                ("(o.f)?.()", vec![("(o.f)", "?.", call("o"))], vec!["(o.f)"]),
            ]
        );
        // Each `await` and `yield` knows the function it waits in.
        let text = "async function f() { return p?.q.Keys(await z, async () => await w) }";
        let analysis = analyze(text, Form::Function, &[]).unwrap();
        let suspends: Vec<(u32, Option<u32>, bool)> = analysis
            .suspends
            .iter()
            .map(|s| (s.at, s.function, s.yields))
            .collect();
        let arrow = text.find("async ()").unwrap() as u32;
        assert_eq!(
            suspends,
            [
                (text.find("await z").unwrap() as u32, Some(0), false),
                (text.find("await w").unwrap() as u32, Some(arrow), false),
            ]
        );
    }

    /// What `text` writes members on.
    fn written_on(text: &str, args: &[String]) -> Vec<String> {
        let analysis = analyze_with(text, Form::Statement, args, &[], As::Cast).unwrap();
        let at = |span: &Span| &text[span.start as usize..span.end as usize];
        analysis
            .member_writes
            .iter()
            .map(|source| match source {
                ValueSource::Member { object, name, end } => {
                    format!(
                        "{}|{}",
                        at(object),
                        &text[object.end as usize..*end as usize]
                    ) + &format!("|{name}")
                }
                ValueSource::Element { object, key, end } => {
                    format!("{}[{}]{}", at(object), at(key), end - key.end)
                }
                ValueSource::Free(start) => format!("free {}", &text[*start as usize..][..1]),
                ValueSource::Local { span, name, .. } => format!("local {} {name}", at(span)),
            })
            .collect()
    }

    #[test]
    fn what_a_member_is_written_on_is_noticed() {
        let text = "{ var v, k = 0; const c = 1; \
                    a.b.x = 1; (a.c).y += 2; a[k].x++; d.x = 3; v.x = 4; m.x = 5; \
                    c.x = 6; f().x = 7; this.x = 8; a.Layout.row = 9; [v.y] = [1] }";
        assert_eq!(
            written_on(text, &["m".to_string()]),
            [
                "a|.b|b",
                "a|.c|c",
                "a[k]1",
                "free d",
                "local v v",
                "local m m",
                "local c c",
                "local v v"
            ]
        );
    }

    #[test]
    fn a_member_is_written_through_what_is_typescript_alone() {
        // Around the member, and around what it is a member of.
        for (text, on) in [
            ("{ (a.b.x as real) = 1 }", "a|.b|b"),
            ("{ (a.b.x as real as real)++ }", "a|.b|b"),
            ("{ ((a.b.x)!) += 1 }", "a|.b|b"),
            ("{ (a.b.x satisfies real) = 1 }", "a|.b|b"),
            ("{ (<real>a.b.x) = 1 }", "a|.b|b"),
            ("{ [(a.b[\"x\"] as real)] = [1] }", "a|.b|b"),
            ("{ (a[k].x!) = 1 }", "a[k]1"),
            ("{ (d.x as real) = 1 }", "free d"),
            ("{ a.b!.x = 1 }", "a|.b|b"),
            ("{ a[k]!.x = 1 }", "a[k]1"),
            ("{ (a.b satisfies point).x = 1 }", "a|.b|b"),
            ("{ (<point>a.b).x = 1 }", "a|.b|b"),
            ("{ d!.x = 1 }", "free d"),
        ] {
            assert_eq!(written_on(text, &[]), [on], "{text}");
        }
        // A cast to a value type gives the value it was given, still of its
        // place; an object that a cast gives has members of its own.
        assert_eq!(written_on("{ (a.b as point).x = 1 }", &[]), ["a|.b|b"]);
        assert!(written_on("{ (a.b as Item).x = 1 }", &[]).is_empty());
    }

    #[test]
    fn a_written_constant_is_let_and_keeps_where_it_was_read() {
        let text = "{ const p = a.b, q = c[k], r = d; let s = e.f; s = 1; \
                    const t = g; const u = h.i; var w = 1; \
                    p.x = 1; q.x = 2; r.x = 3; s.x = 4; t.x = 5; w.x = 6 }";
        let analysis = analyze(text, Form::Statement, &[]).unwrap();
        let edited = apply(text, &analysis.edits);
        // `const u` has no member written and stays as it is.
        assert!(edited.starts_with("{ let p = a.b"), "{edited}");
        assert!(edited.contains("let t = g; const u"), "{edited}");
        let at = |span: Span| &text[span.start as usize..span.end as usize];
        let places: Vec<String> = analysis
            .places
            .iter()
            .map(|place| {
                let from = match &place.source {
                    ValueSource::Member { object, name, .. } => format!("{}.{name}", at(*object)),
                    ValueSource::Element { object, key, .. } => {
                        format!("{}[{}]", at(*object), at(*key))
                    }
                    ValueSource::Free(start) => format!("free {}", &text[*start as usize..][..1]),
                    ValueSource::Local { .. } => "local".to_owned(),
                };
                format!("{}|{}|{from}", place.name, at(place.binding))
            })
            .collect();
        // `s` is assigned again and `w` was given no value read from a place.
        assert_eq!(
            places,
            [
                "p|p = |a.b",
                "q|q = |c[k]",
                "r|r = |free d",
                "t|t = |free g"
            ]
        );
    }

    #[test]
    fn a_variable_given_a_placed_one_keeps_a_place_after_it() {
        let places = |text: &str| -> Vec<String> {
            let analysis = analyze(text, Form::Statement, &[]).unwrap();
            let places = analysis.places.iter();
            places
                .map(|place| match &place.source {
                    ValueSource::Local { name, .. } => format!("{} of {name}", place.name),
                    _ => place.name.clone(),
                })
                .collect()
        };
        // Only the last one's member is written: the others are kept for it.
        assert_eq!(
            places("{ const p = a.b, q = p, r = q as font; r.x = 1 }"),
            ["p", "q of p", "r of q"]
        );
        assert_eq!(places("{ const p = a.b as Font; p!.x = 1 }"), ["p"]);
        // What the first one holds is its own, was replaced, or is not
        // there yet.
        assert!(places("{ const p = f(); const q = p; q.x = 1 }").is_empty());
        assert!(places("{ const p = (f())!; p.x = 1 }").is_empty());
        assert!(places("{ let p = a.b; p = c; const q = p; q.x = 1 }").is_empty());
        assert!(places("{ var q = p; var p = q; q.x = 1; p.x = 1 }").is_empty());
    }

    #[test]
    fn a_member_write_keeps_the_lines_it_is_written_over() {
        for (write, made) in [
            ("a.b.x = 5", r#"__ljos_at(a, "b").x = 5"#),
            ("a\n.b\n.x = 5", "__ljos_at(a, \"b\"\n)\n.x = 5"),
            ("a /* 1\n2 */ . b.x = 5", "__ljos_at(a, \"b\"\n).x = 5"),
            ("a[k].x = 5", "__ljos_at(a, k).x = 5"),
            ("a[\nk\n]\n.x = 5", "__ljos_at(a, \nk\n)\n.x = 5"),
        ] {
            let analysis = analyze_with(write, Form::Statement, &[], &[], As::Cast).unwrap();
            let [source] = &analysis.member_writes[..] else {
                panic!("{write}: {:?}", analysis.member_writes);
            };
            let made = made.replace("__ljos_at", VALUE_AT);
            assert_eq!(apply(write, &source.edits(write)), made, "{write}");
        }
    }

    #[test]
    fn a_variable_keeps_the_place_its_value_is_read_from_however_it_is_written() {
        // The script's text once the place is kept, `d` being a member of `S`.
        let kept = |init: &str| {
            let text = format!("{{ let p = {init}; p.x = 5 }}");
            let analysis = analyze_with(&text, Form::Statement, &[], &[], As::Cast).unwrap();
            let [place] = &analysis.places[..] else {
                panic!("{init}: {:?}", analysis.places);
            };
            let mut edits = analysis.edits.clone();
            edits.extend(analysis.casts.iter().flat_map(|cast| cast.edits(&text)));
            assert!(place.keep(&text, &mut edits, &HashSet::new(), |start| {
                let span = Span::new(start, start + 1);
                Some((span, "S".to_owned(), "d".to_owned()))
            }));
            let made = apply(&text, &edits);
            let made = made.strip_prefix("{ let p$ljos = __ljos_place(");
            let made = made.and_then(|made| made.strip_suffix("; p.x = 5 }"));
            made.expect(init).to_owned()
        };
        for (init, made) in [
            ("a.b", r#"a, "b"), p = p$ljos.v"#),
            ("(a.b)", r#"a, "b"), p = (p$ljos.v)"#),
            ("((a.b))", r#"a, "b"), p = ((p$ljos.v))"#),
            ("(a).b", r#"(a), "b"), p = p$ljos.v"#),
            ("(a[k])", r#"a, k), p = (p$ljos.v)"#),
            ("(d)", r#"S, "d"), p = (p$ljos.v)"#),
            // What only TypeScript reads.
            ("a.b!", r#"a, "b"), p = p$ljos.v"#),
            ("a.b satisfies point", r#"a, "b"), p = p$ljos.v"#),
            ("(a.b satisfies point)", r#"a, "b"), p = (p$ljos.v)"#),
            ("(a.b)!", r#"a, "b"), p = (p$ljos.v)"#),
            ("((a.b!) satisfies point)!", r#"a, "b"), p = ((p$ljos.v))"#),
            ("<point>a.b", r#"a, "b"), p = p$ljos.v"#),
            ("<point>(a[k])", r#"a, k), p = (p$ljos.v)"#),
            ("(a.b as point[])", r#"a, "b"), p = (p$ljos.v)"#),
            // A cast the running program makes.
            ("a.b as point", r#"a, "b"), p = __ljos_as(p$ljos.v, point)"#),
            (
                "(a.b as point)",
                r#"a, "b"), p = (__ljos_as(p$ljos.v, point))"#,
            ),
            (
                "(a.b) as point",
                r#"a, "b"), p = __ljos_as((p$ljos.v), point)"#,
            ),
            (
                "(d as point)!",
                r#"S, "d"), p = (__ljos_as(p$ljos.v, point))"#,
            ),
            (
                "(a.b as point) as Q.point",
                r#"a, "b"), p = __ljos_as((__ljos_as(p$ljos.v, point)), Q.point)"#,
            ),
            // What comes after it stays on its line.
            ("(\n a.b\n)", "\na, \"b\"), p = (p$ljos.v\n)"),
            ("(a\n .b)", "a, \"b\")\n, p = (p$ljos.v)"),
            ("(a[\nk\n])", "a, \nk)\n, p = (p$ljos.v)"),
            ("( // d\n d)", "\nS, \"d\"), p = (p$ljos.v)"),
        ] {
            assert_eq!(kept(init), made, "{init}");
        }
    }

    #[test]
    fn a_read_that_may_come_after_a_write_reads_the_place_again() {
        let reads = |text: &str, casts: As| -> (Vec<String>, Vec<String>) {
            let analysis = analyze_with(text, Form::Statement, &[], &[], casts).unwrap();
            let kept = analysis.places.iter().filter(|p| p.is_wanted(None));
            let edits: Vec<Edit> = analysis.later_reads.iter().map(LaterRead::edit).collect();
            let edited = apply(text, &edits);
            let read = edited.split("__ljos_placeNow(p, p$ljos)");
            (
                kept.map(|place| place.name.clone()).collect(),
                read.map(str::to_owned).collect(),
            )
        };
        let later = |text: &str| reads(text, As::Cast).1.len() - 1;
        // A call, an assignment to what is no variable of the script's, a
        // wait, the next turn of a loop and another function.
        for (text, count) in [
            ("{ const p = a.b; f(); use(p.x, p.y) }", 2),
            ("{ const p = a.b; n = 1; use(p.x) }", 1),
            ("{ const p = a.b; c.d = 1; use(p.x) }", 1),
            ("{ const p = a.b; c.d++; use(p.x) }", 1),
            ("{ const p = a.b; new T(); use(p.x) }", 1),
            ("{ const p = a.b; while (use(p.x)) {} }", 1),
            ("{ const p = a.b; for (let i = 0; i < 3; i++) use(p.x) }", 1),
            ("{ const p = a.b; return () => p.x }", 1),
            ("{ const p = a.b; f(p); return { p } }", 1),
            // Nothing in between writes a property.
            ("{ const p = a.b; use(p.x, p.y) }", 0),
            ("{ const p = a.b; let n = 1; n = 2; use(p.x) }", 0),
            ("{ const p = a.b; const n = Math.max(1, 2); use(p.x) }", 0),
            ("{ for (const p of l) { f(); use(p.x) } }", 0),
            ("{ for (;;) { const p = a.b; use(p.x); f() } }", 0),
            // It is given another value, or none from a place.
            ("{ let p = a.b; p = c; f(); use(p.x) }", 0),
            ("{ const p = f(); f(); use(p.x) }", 0),
        ] {
            assert_eq!(later(text), count, "{text}");
        }
        // A file of Ljós's API keeps the value the constant was given.
        assert_eq!(
            reads("{ const p = a.b; f(); use(p.x) }", As::Assertion),
            (
                Vec::new(),
                vec!["{ const p = a.b; f(); use(p.x) }".to_owned()]
            )
        );
        // What is read off it is no member of a value type's: a place that
        // nothing is known of is not kept.
        let kept = |text: &str| reads(text, As::Cast).0;
        assert!(kept("{ const p = a.b; f(); p.start() }").is_empty());
        assert_eq!(kept("{ const p = a.b; f(); use(p.x) }"), ["p"]);
        // Nor does the first one need its own, but for the one given it.
        assert_eq!(kept("{ const p = a.b, q = p; f(); use(q.x) }"), ["p", "q"]);
        let shorthand = LaterRead {
            symbol: 0,
            name: "p".into(),
            span: Span::new(0, 1),
            shorthand: true,
            constructed: false,
        };
        assert_eq!(shorthand.edit().text, "p: __ljos_placeNow(p, p$ljos)");
    }

    #[test]
    fn function_values_are_noticed() {
        let analysis = analyze("function (m) { m.accepted = true }", Form::Expression, &[]);
        assert!(analysis.unwrap().is_function_value);
    }
}
