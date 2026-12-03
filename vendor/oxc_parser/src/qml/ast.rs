//! QML document tree.
//!
//! Only the QML structure gets its own nodes. Every binding value, handler and
//! function is an ordinary Oxc JavaScript node allocated in the same arena, with
//! spans that are offsets into the QML file.

use oxc_allocator::{ArenaBox, ArenaVec};
use oxc_ast::ast::{Expression, Function, IdentifierName, Statement};
use oxc_span::Span;

/// A `.qml` file: pragmas, imports and one root object.
#[derive(Debug)]
pub struct LjosDocument<'a> {
    pub span: Span,
    pub pragmas: ArenaVec<'a, LjosPragma<'a>>,
    pub imports: ArenaVec<'a, LjosImport<'a>>,
    pub root: LjosObject<'a>,
}

/// `pragma Singleton` or `pragma ComponentBehavior: Bound`.
#[derive(Debug)]
pub struct LjosPragma<'a> {
    pub span: Span,
    pub name: &'a str,
    pub value: Option<&'a str>,
}

/// `import QtQuick.Controls 2.15 as C` or `import "lib.js" as Lib`.
#[derive(Debug)]
pub struct LjosImport<'a> {
    pub span: Span,
    pub source: LjosImportSource<'a>,
    pub version: Option<&'a str>,
    pub alias: Option<IdentifierName<'a>>,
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

/// `component Name: Type { }`.
#[derive(Debug)]
pub struct LjosInlineComponent<'a> {
    pub span: Span,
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
