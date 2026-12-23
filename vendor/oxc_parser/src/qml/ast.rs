//! QML document tree.
//!
//! Only the QML structure gets its own nodes. Every binding value, handler and
//! function is an ordinary Oxc JavaScript node allocated in the same arena, with
//! spans that are offsets into the QML file.

use oxc_allocator::{ArenaBox, ArenaVec};
use oxc_ast::ast::{Expression, Function, IdentifierName, Statement};
use oxc_span::Span;

/// A `.qml` or `.ljos` file: pragmas, imports and one root object, or a
/// file of components with no root (`rootless`).
#[derive(Debug)]
pub struct LjosDocument<'a> {
    pub span: Span,
    pub pragmas: ArenaVec<'a, LjosPragma<'a>>,
    /// QML's imports, then one for each TC39 import that brings a script or
    /// a directory under a name (see `ljos_syntax`'s lowering), each
    /// [`LjosImport::lowered`].
    pub imports: ArenaVec<'a, LjosImport<'a>>,
    /// TC39's import declarations (`import { a } from "./m.lts"`), as
    /// written. Only a `.ljos` file may have them; the parser reads them in
    /// any file so the checker can say so.
    pub module_imports: ArenaVec<'a, LjosModuleImport<'a>>,
    pub root: LjosObject<'a>,
    /// The file holds components and no root object. `root` is then an
    /// object typed `""` whose members are those components, each a
    /// [`LjosMember::InlineComponent`].
    pub rootless: bool,
}

/// `pragma Singleton` or `pragma ComponentBehavior: Bound`.
#[derive(Debug)]
pub struct LjosPragma<'a> {
    pub span: Span,
    pub name: &'a str,
    /// The text of `values`, a comma and a space apart however they were
    /// written: `Addressable, Assertable`.
    pub value: Option<&'a str>,
    /// Each value of its own: one for most pragmas, none for one that takes
    /// nothing (`Singleton`).
    pub values: ArenaVec<'a, LjosPragmaValue<'a>>,
}

/// One value of a pragma: a name (`Bound`) or a string (`"My Context"`).
#[derive(Debug)]
pub struct LjosPragmaValue<'a> {
    /// As written, a string's quotes included.
    pub span: Span,
    /// The name, or what the string says: no quotes, its escapes read.
    pub text: &'a str,
}

/// `import QtQuick.Controls 2.15 as C` or `import "lib.js" as Lib`.
#[derive(Debug)]
pub struct LjosImport<'a> {
    pub span: Span,
    pub source: LjosImportSource<'a>,
    /// `2` or `2.15`, without what may be written around its dot.
    pub version: Option<&'a str>,
    pub alias: Option<IdentifierName<'a>>,
    /// Not written: the QML form of one of [`LjosDocument::module_imports`],
    /// at its span, so that what reads QML's imports reads its script too.
    /// A printer leaves it out.
    pub lowered: bool,
}

/// TC39's import declaration: `import { a, type T, b as c } from "./m.lts"`,
/// `import type { T } from "./m.lts"` or `import * as M from "./parts/"`.
#[derive(Debug)]
pub struct LjosModuleImport<'a> {
    pub span: Span,
    /// `import type { … }`: no name it gives is a value.
    pub type_only: bool,
    /// `* as M`.
    pub namespace: Option<IdentifierName<'a>>,
    /// `{ a, type T, b as c }`, in order; empty for `* as M`.
    pub names: ArenaVec<'a, LjosImportName<'a>>,
    /// What follows `from`, without its quotes: `./m.lts`, `./parts/`.
    pub specifier: &'a str,
    /// The string literal, quotes and all.
    pub specifier_span: Span,
}

/// One name of `import { … }`: `a`, `type T` or `b as c`.
#[derive(Debug)]
pub struct LjosImportName<'a> {
    pub span: Span,
    /// Written `type T`.
    pub type_only: bool,
    /// The name the module exports.
    pub imported: IdentifierName<'a>,
    /// `as c`.
    pub local: Option<IdentifierName<'a>>,
}

impl<'a> LjosImportName<'a> {
    /// The name the importing file reads it by.
    pub fn local_name(&self) -> &'a str {
        self.local.as_ref().unwrap_or(&self.imported).name.as_str()
    }
}

#[derive(Debug)]
pub enum LjosImportSource<'a> {
    /// A module URI such as `QtQuick.Controls`.
    Module(LjosQualifiedName<'a>),
    /// A directory or JavaScript file, given as a string.
    Path(&'a str),
}

/// A dotted name: a type (`T.Button`), a property path (`font.bold`) or an
/// attached property (`Layout.fillWidth`).
#[derive(Debug)]
pub struct LjosQualifiedName<'a> {
    pub span: Span,
    pub parts: ArenaVec<'a, &'a str>,
}

impl<'a> LjosQualifiedName<'a> {
    /// The single segment of an undotted name.
    pub fn as_simple(&self) -> Option<&'a str> {
        if self.parts.len() == 1 { Some(self.parts[0]) } else { None }
    }

    pub fn last(&self) -> &'a str {
        self.parts[self.parts.len() - 1]
    }
}

impl std::fmt::Display for LjosQualifiedName<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (index, part) in self.parts.iter().enumerate() {
            if index > 0 {
                f.write_str(".")?;
            }
            f.write_str(part)?;
        }
        Ok(())
    }
}

/// `Type { members }`, a grouped property (`font { bold: true }`) or a
/// property value source (`NumberAnimation on x { }`).
#[derive(Debug)]
pub struct LjosObject<'a> {
    pub span: Span,
    pub type_name: LjosQualifiedName<'a>,
    /// The target of `Type on target { }`.
    pub on: Option<LjosQualifiedName<'a>>,
    pub members: ArenaVec<'a, LjosMember<'a>>,
}

#[derive(Debug)]
pub enum LjosMember<'a> {
    Object(LjosObject<'a>),
    Binding(LjosBinding<'a>),
    Property(LjosPropertyDeclaration<'a>),
    Signal(LjosSignalDeclaration<'a>),
    Function(ArenaBox<'a, Function<'a>>),
    InlineComponent(LjosInlineComponent<'a>),
    Enum(LjosEnumDeclaration<'a>),
}

/// `name: value`, including `id: name` and `onSignal: handler`.
#[derive(Debug)]
pub struct LjosBinding<'a> {
    pub span: Span,
    pub name: LjosQualifiedName<'a>,
    pub value: LjosBindingValue<'a>,
}

#[derive(Debug)]
pub enum LjosBindingValue<'a> {
    Expression(Expression<'a>),
    /// A block, `if`, `switch`, `try` or `with` statement. `return` is allowed.
    Statement(Statement<'a>),
    Object(LjosObject<'a>),
    Objects(ArenaVec<'a, LjosObject<'a>>),
}

/// `[default] [required] [readonly] [final] property Type name[: value]`, or the
/// `required name` form that marks an inherited property.
#[derive(Debug)]
pub struct LjosPropertyDeclaration<'a> {
    pub span: Span,
    pub is_default: bool,
    pub is_required: bool,
    pub is_readonly: bool,
    /// No type deriving from the declaring one may declare a member of its
    /// name.
    pub is_final: bool,
    /// `None` for `required name`.
    pub type_name: Option<LjosTypeName<'a>>,
    pub name: IdentifierName<'a>,
    pub value: Option<LjosBindingValue<'a>>,
}

/// `int`, `var`, `alias`, `T.Button` or `list<Item>`.
#[derive(Debug)]
pub struct LjosTypeName<'a> {
    pub span: Span,
    pub name: LjosQualifiedName<'a>,
    pub is_list: bool,
}

/// `signal picked(int index, name: string)`.
#[derive(Debug)]
pub struct LjosSignalDeclaration<'a> {
    pub span: Span,
    pub name: IdentifierName<'a>,
    pub params: ArenaVec<'a, LjosSignalParameter<'a>>,
}

#[derive(Debug)]
pub struct LjosSignalParameter<'a> {
    pub name: IdentifierName<'a>,
    pub type_name: Option<LjosTypeName<'a>>,
}

/// `component Name: Type { }`, or `export component Name: Type { }`.
#[derive(Debug)]
pub struct LjosInlineComponent<'a> {
    pub span: Span,
    /// The `export` keyword, when written: other files may name it.
    pub export: Option<Span>,
    pub name: IdentifierName<'a>,
    pub object: LjosObject<'a>,
}

/// `enum Name { First, Second = 4 }`.
#[derive(Debug)]
pub struct LjosEnumDeclaration<'a> {
    pub span: Span,
    pub name: IdentifierName<'a>,
    pub members: ArenaVec<'a, LjosEnumMember<'a>>,
}

#[derive(Debug)]
pub struct LjosEnumMember<'a> {
    pub name: IdentifierName<'a>,
    /// What was written, or one more than the member before.
    pub value: i64,
}

// rename-qml: keep-start
// The names from before the rename away from "QML" (scripts/rename-qml.py),
// for one release.

/// Renamed to [`LjosDocument`].
#[deprecated(note = "renamed to LjosDocument")]
pub type QmlDocument<'a> = LjosDocument<'a>;

/// Renamed to [`LjosPragma`].
#[deprecated(note = "renamed to LjosPragma")]
pub type QmlPragma<'a> = LjosPragma<'a>;

/// Renamed to [`LjosImport`].
#[deprecated(note = "renamed to LjosImport")]
pub type QmlImport<'a> = LjosImport<'a>;

/// Renamed to [`LjosImportSource`].
#[deprecated(note = "renamed to LjosImportSource")]
pub type QmlImportSource<'a> = LjosImportSource<'a>;

/// Renamed to [`LjosQualifiedName`].
#[deprecated(note = "renamed to LjosQualifiedName")]
pub type QmlQualifiedName<'a> = LjosQualifiedName<'a>;

/// Renamed to [`LjosObject`].
#[deprecated(note = "renamed to LjosObject")]
pub type QmlObject<'a> = LjosObject<'a>;

/// Renamed to [`LjosMember`].
#[deprecated(note = "renamed to LjosMember")]
pub type QmlMember<'a> = LjosMember<'a>;

/// Renamed to [`LjosBinding`].
#[deprecated(note = "renamed to LjosBinding")]
pub type QmlBinding<'a> = LjosBinding<'a>;

/// Renamed to [`LjosBindingValue`].
#[deprecated(note = "renamed to LjosBindingValue")]
pub type QmlBindingValue<'a> = LjosBindingValue<'a>;

/// Renamed to [`LjosPropertyDeclaration`].
#[deprecated(note = "renamed to LjosPropertyDeclaration")]
pub type QmlPropertyDeclaration<'a> = LjosPropertyDeclaration<'a>;

/// Renamed to [`LjosTypeName`].
#[deprecated(note = "renamed to LjosTypeName")]
pub type QmlTypeName<'a> = LjosTypeName<'a>;

/// Renamed to [`LjosSignalDeclaration`].
#[deprecated(note = "renamed to LjosSignalDeclaration")]
pub type QmlSignalDeclaration<'a> = LjosSignalDeclaration<'a>;

/// Renamed to [`LjosSignalParameter`].
#[deprecated(note = "renamed to LjosSignalParameter")]
pub type QmlSignalParameter<'a> = LjosSignalParameter<'a>;

/// Renamed to [`LjosInlineComponent`].
#[deprecated(note = "renamed to LjosInlineComponent")]
pub type QmlInlineComponent<'a> = LjosInlineComponent<'a>;

/// Renamed to [`LjosEnumDeclaration`].
#[deprecated(note = "renamed to LjosEnumDeclaration")]
pub type QmlEnumDeclaration<'a> = LjosEnumDeclaration<'a>;

/// Renamed to [`LjosEnumMember`].
#[deprecated(note = "renamed to LjosEnumMember")]
pub type QmlEnumMember<'a> = LjosEnumMember<'a>;
// rename-qml: keep-end
