//! What a free name in a script is: QML's context chain, walked before the
//! program runs.
//!
//! A name JavaScript scoping leaves free (no local, parameter or function of
//! the script declares it) is looked up the way QML does at run time:
//!
//! 1. the ids of the component the expression is in, which "always take
//!    precedence over other property names",
//! 2. the object the expression belongs to (its scope object),
//! 3. the root of its component,
//! 4. what a delegate is given (`index`, `modelData`, the model's roles),
//! 5. the components around it, each by its ids, its root and what it is
//!    given, the nearest first,
//! 6. what a `.ljos` file imports by name (`import { count } from
//!    "./logic.lts"`), then, of a capitalised name, what the file imports
//!    `as` it, a script a `qmldir` lists, or a type,
//! 7. what QML and JavaScript put in every scope: before 6 where the type is
//!    not the project's own, or the file is a `.ljos`
//!    ([`Types::shadows_global`](crate::types::Types::shadows_global)),
//! 8. what `Ljos.Core` gives a file that imports it, or a `.ljos` file's
//!    prelude: [`CORE_GLOBALS`].
//!
//! `pragma ComponentBehavior: Bound` changes the order: the ids of every
//! component around come before any property, and a delegate is given
//! nothing in its context (what the model has comes through `required`
//! properties). An inline component of such a file is made only in that
//! file, and the ids where it is made come before its own properties too.
//!
//! Finding which names are free is the caller's: it needs JavaScript scope
//! analysis of the script, which the back end does anyway.

use crate::{
    oracle::TypeOracle,
    project::Source,
    scope::Tree,
    types::{Found, Types},
};

/// What a name is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target<T> {
    /// The object with that id, by its index in the [`Tree`].
    Id(usize),
    /// A member of an object: one it declares or one of its type.
    Property {
        object: usize,
        name: String,
    },
    /// What the context of a delegate is given: `index`, `model`,
    /// `modelData`, or a role of the model.
    Context {
        context: usize,
        name: String,
    },
    /// A type, or what a singleton is.
    Type(Found<T>),
    /// What the file imports `as` the name.
    Namespace(Source),
    /// What a script exports under `name`, which a `.ljos` file imports by
    /// name: `count` of `import { count } from "./logic.lts"`, or `n` of
    /// `import { count as n }`.
    Imported {
        /// The script, as the import writes it.
        specifier: String,
        /// The name the script exports it under.
        name: String,
    },
    Global(Global),
}

/// What every delegate's context is given, whatever its model.
pub const GIVEN: &[&str] = &["index", "model", "modelData"];

/// What every object has though no type lists it. The list is beside the table
/// of types, whose reader leaves the names out.
pub use qt_types::{DESTROY, OBJECT_METHODS};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Global {
    /// `Qt`, `qsTr`, `print`: what QML puts in every script's scope.
    Qml,
    /// `Math`, `JSON`, `undefined`: JavaScript's own.
    Js,
    /// `later`, `point`, `App`: what `Ljos.Core` gives a file that imports
    /// it, after everything else in sight.
    Core,
}

/// Where a name is found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution<T> {
    /// A PropertyChanges whose target is not named by its id: the name is
    /// the target's if the target has it, which only the running program
    /// knows, and [`target`](Self::target) otherwise.
    pub aimed: Option<usize>,
    /// The contexts of the delegates whose model may have a role of the name,
    /// the innermost first: what the model has, only the running model knows.
    /// A role found there comes before [`target`](Self::target).
    pub roles: Vec<usize>,
    /// What the name is when no role and no aimed target has it. None when
    /// only those might.
    pub target: Option<Target<T>>,
    /// An inline component of a file under `pragma ComponentBehavior: Bound`
    /// whose name is an id elsewhere in the file: the id where the component
    /// is made comes before [`target`](Self::target), and which object that
    /// is, only the running program knows.
    pub made_in: bool,
}

impl<T> Resolution<T> {
    fn found(target: Target<T>) -> Self {
        Self {
            aimed: None,
            roles: Vec::new(),
            target: Some(target),
            made_in: false,
        }
    }
}

/// Looks names up in one file.
#[derive(Debug)]
pub struct Names<'t, 'a, 'p, O: TypeOracle> {
    pub tree: &'t Tree<'a, O::Type>,
    pub types: Types<'p, O>,
}

impl<O: TypeOracle> Names<'_, '_, '_, O> {
    /// What the free name `name` written at byte `offset` of the file is.
    /// None when it is nothing: an error, unless the program makes the name
    /// at run time (see [`crate::project::Project::dynamic_names`]).
    pub fn lookup(&self, name: &str, offset: u32) -> Option<Resolution<O::Type>> {
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return self.capitalised(name).map(Resolution::found);
        }
        let tree = self.tree;
        let aimed = tree.aimed(offset);
        let mut resolution = if tree.is_bound {
            self.bound(name, offset)
        } else {
            self.unbound(name, offset)
        };
        if resolution.target.is_none() && resolution.roles.is_empty() {
            // What the file says it imports, it means: `logic` of `import *
            // as logic` too.
            resolution.target = self
                .imported(name)
                .or_else(|| self.types.namespace(name).cloned().map(Target::Namespace))
                .or_else(|| global(name).or_else(|| self.core(name)).map(Target::Global));
        }
        resolution.aimed = aimed;
        if resolution.target.is_none()
            && resolution.roles.is_empty()
            && aimed.is_none()
            && !resolution.made_in
        {
            return None;
        }
        // A name only the model may have: the outermost model is the last
        // place it is looked for.
        if resolution.target.is_none()
            && let Some(context) = resolution.roles.pop()
        {
            resolution.target = Some(Target::Context {
                context,
                name: name.to_string(),
            });
        }
        Some(resolution)
    }

    /// What a Connections names as its `target`: an object of the file, and
    /// the path of the property of it that holds the target, empty for the
    /// object itself (`target: dial`).
    pub fn connected(&self, connections: usize) -> Option<(usize, Vec<&str>)> {
        let path = self.tree.target_path(connections)?;
        if let Some(object) = self.tree.target(connections) {
            return Some((object, Vec::new()));
        }
        let (first, rest) = path.split_first()?;
        let start = self.tree.objects[connections].span.start;
        match self.lookup(first, start)?.target? {
            Target::Id(object) => Some((object, rest.to_vec())),
            Target::Property { object, .. } => Some((object, path.to_vec())),
            _ => None,
        }
    }

    /// Whether the object has the member `name`: one its type or the file
    /// says it has, one Ljós adds to a type of Qt's table, which that
    /// table does not list, [`DESTROY`], or one of [`OBJECT_METHODS`].
    fn has(&self, object: usize, name: &str) -> bool {
        let tree = self.tree;
        qt_types::on_every_object(name)
            || tree.member(self.types, object, name).is_some()
            || tree.objects[object]
                .kind
                .as_ref()
                .and_then(|kind| self.types.base(kind))
                .is_some_and(|ty| self.types.oracle.adds_member(ty, name))
    }

    /// The default order: each context in turn, by its ids, its scope object
    /// (only the innermost has one), its root and what it is given.
    fn unbound(&self, name: &str, offset: u32) -> Resolution<O::Type> {
        let tree = self.tree;
        let inside = tree.object_at(offset);
        let scope = tree.scope_at(offset);
        // The target's names come first, and nothing of the PropertyChanges
        // the change is written in is in sight.
        let aimed = tree.aimed(offset).is_some();
        let mut context = tree.objects[inside].context;
        let mut roles = Vec::new();
        let mut first = true;
        loop {
            if let Some(object) = tree.id_in(context, name) {
                return Resolution {
                    aimed: None,
                    roles,
                    target: Some(Target::Id(object)),
                    made_in: false,
                };
            }
            let root = tree.contexts[context].root;
            let candidates = if first && scope != root && !aimed {
                [Some(scope), Some(root)]
            } else {
                [Some(root), None]
            };
            first = false;
            if let Some(object) = candidates
                .into_iter()
                .flatten()
                .find(|object| self.has(*object, name))
            {
                let target = Target::Property {
                    object,
                    name: name.to_string(),
                };
                return Resolution {
                    aimed: None,
                    roles,
                    target: Some(target),
                    made_in: false,
                };
            }
            if tree.contexts[context].is_delegate {
                // What every delegate is given, whatever the model.
                if GIVEN.contains(&name) {
                    let target = Target::Context {
                        context,
                        name: name.to_string(),
                    };
                    return Resolution {
                        aimed: None,
                        roles,
                        target: Some(target),
                        made_in: false,
                    };
                }
                roles.push(context);
            }
            match tree.contexts[context].outer {
                Some(outer) => context = outer,
                None => {
                    return Resolution {
                        aimed: None,
                        roles,
                        target: None,
                        made_in: false,
                    };
                }
            }
        }
    }

    /// `pragma ComponentBehavior: Bound`: every id in sight, then the scope
    /// object and the roots, the nearest first. A delegate is given nothing.
    /// In an inline component the ids in sight go on where it is made.
    fn bound(&self, name: &str, offset: u32) -> Resolution<O::Type> {
        let tree = self.tree;
        let inside = tree.object_at(offset);
        let scope = tree.scope_at(offset);
        let aimed = tree.aimed(offset).is_some();
        let chain: Vec<usize> =
            std::iter::successors(Some(tree.objects[inside].context), |context| {
                tree.contexts[*context].outer
            })
            .collect();
        if let Some(object) = chain.iter().find_map(|context| tree.id_in(*context, name)) {
            return Resolution::found(Target::Id(object));
        }
        let outermost = *chain.last().expect("a context");
        let made_in = outermost != 0
            && tree.contexts[outermost].outer.is_none()
            && tree
                .objects
                .iter()
                .any(|object| object.id == Some(name) && !chain.contains(&object.context));
        let scope = (scope != tree.contexts[chain[0]].root && !aimed).then_some(scope);
        let objects = scope
            .into_iter()
            .chain(chain.iter().map(|context| tree.contexts[*context].root));
        let target = objects
            .into_iter()
            .find(|object| self.has(*object, name))
            .map(|object| Target::Property {
                object,
                name: name.to_string(),
            });
        Resolution {
            aimed: None,
            roles: Vec::new(),
            target,
            made_in,
        }
    }

    /// A capitalised name: a global, a namespace, a script or a type.
    fn capitalised(&self, name: &str) -> Option<Target<O::Type>> {
        // What the file says it imports, it means.
        if let Some(target) = self.imported(name) {
            return Some(target);
        }
        // A class of fetch's is the page's, and names as common as
        // `Request` or `Headers` are a project's own types first: those
        // were there before fetch was.
        let fetch = FETCH_GLOBALS.contains(&name);
        if let Some(global) = global(name)
            && !fetch
            && !self.types.shadows_global(name)
        {
            return Some(Target::Global(global));
        }
        if let Some(source) = self.types.source_named(name) {
            return Some(Target::Namespace(source));
        }
        self.types
            .find(&[name])
            .map(Target::Type)
            .or_else(|| self.core(name).map(Target::Global))
            .or_else(|| fetch.then_some(Target::Global(Global::Js)))
    }

    /// `name`, as the file imports it by name: a script the `qmldir` of a
    /// directory lists, a type (a file's component, a Controller a script
    /// exports), else a value a script exports.
    fn imported(&self, name: &str) -> Option<Target<O::Type>> {
        let summary = self.types.project.summary(self.types.file)?;
        let (import, imported) = summary.named(name)?;
        // As by the bare name: an expression reads the script of a name
        // that is a type's too.
        if self.types.listed_script(None, name).is_some() {
            return self.types.source_named(name).map(Target::Namespace);
        }
        if let Some(found) = self.types.named(summary, name) {
            return Some(Target::Type(found));
        }
        let script = matches!(
            crate::imports::resolve(self.types.project, self.types.file, &import.specifier),
            crate::imports::Resolved::Script(_)
        );
        (script && !imported.type_only).then(|| Target::Imported {
            specifier: import.specifier.clone(),
            name: imported.imported.clone(),
        })
    }

    /// `name` as what `Ljos.Core` gives, when the file imports it itself.
    fn core(&self, name: &str) -> Option<Global> {
        (CORE_GLOBALS.contains(&name) && self.types.imports(CORE)).then_some(Global::Core)
    }
}

/// The module whose globals are [`CORE_GLOBALS`].
pub const CORE: &str = "Ljos.Core";

/// What `Ljos.Core` gives a file that imports it in place of the members of
/// Qt's `Qt` (docs/DIALECT.md §4.3). A file that does not import it has
/// none of them, and a name in sight of the same name is that name.
pub const CORE_GLOBALS: &[&str] = &[
    "later",
    "point",
    "size",
    "rect",
    "vector2d",
    "vector3d",
    "vector4d",
    "quaternion",
    "rgba",
    "hsla",
    "hsva",
    "url",
    "App",
    // docs/DIALECT.md §4.3.1: what was `Qt`'s.
    "bind",
    "matrix4x4",
    "Color",
    "t",
    "msg",
    "plural",
    "select",
    "selectOrdinal",
];

/// Which global `name` is, if it is one.
pub fn global(name: &str) -> Option<Global> {
    if QML_GLOBALS.contains(&name) {
        Some(Global::Qml)
    } else if JS_GLOBALS.contains(&name)
        || FETCH_GLOBALS.contains(&name)
        || SUGAR_GLOBALS.contains(&name)
    {
        Some(Global::Js)
    } else {
        None
    }
}

/// What the text `match` and `is` are lowered to calls (docs/DIALECT.md
/// §4.21): the runtime defines them, and nothing a person writes names
/// them.
pub const SUGAR_GLOBALS: &[&str] = &["$is", "$extract", "$nomatch"];

/// What QML puts in every script's scope, whatever is imported.
pub const QML_GLOBALS: &[&str] = &[
    "Qt",
    "qsTr",
    "qsTrId",
    "qsTranslate",
    "qsTrNoOp",
    "qsTrIdNoOp",
    "qsTranslateNoOp",
    "QT_TR_NOOP",
    "QT_TRID_NOOP",
    "QT_TRANSLATE_NOOP",
    "print",
    "gc",
    "XMLHttpRequest",
];

/// JavaScript's own globals, kept beside the parser so that the compat
/// pass reads a script's names as the compiler does.
pub use ljos_syntax::JS_GLOBALS;

/// What Ljós gives every script beside JavaScript's own, as a web page has
/// them: `fetch` and the classes around it (docs/DIALECT.md §4.19).
pub const FETCH_GLOBALS: &[&str] = &[
    "fetch",
    "Headers",
    "Request",
    "Response",
    "AbortController",
    "AbortSignal",
    "DOMException",
];
