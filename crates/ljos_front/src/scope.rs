//! The objects of a file: what each is, what it declares, and which
//! component (context) it belongs to.
//!
//! QML resolves a name at run time by walking contexts: the object the
//! expression belongs to, the root of its component, then the components
//! around it. Everything that walk needs is in the file and in the types it
//! names, so it is read off here once; [`crate::names`] walks it.

use std::collections::{HashMap, HashSet};

use ljos_syntax::{
    Span,
    ast::*,
    js::{
        AssignmentExpression, AssignmentTarget, Expression, SimpleAssignmentTarget,
        StaticMemberExpression, UpdateExpression,
    },
    pragma_says,
};
use oxc_ast_visit::{Visit, walk};
use oxc_syntax::scope::ScopeFlags;

use crate::{
    Code, Error,
    oracle::{Property, Special, TypeOracle},
    paths::{End, Missing, ReadOnly, Walk},
    types::{ALIASES, Kind, Lookup, Member as TypeMember, Origin, Types},
};

/// `path`, a member written on an object, cut where the type that attaches
/// it ends: `Layout` and `fillWidth`, `C.ScrollBar` and `vertical.policy`.
/// The type is qualified where its second name is written as a type is and
/// `is_qualified` says that the first holds it; `Drag.hotSpot.x` is of
/// `Drag`, however much follows.
pub(crate) fn split_attached<'p, 'n>(
    path: &'p [&'n str],
    is_qualified: impl FnOnce(&str, &str) -> bool,
) -> (&'p [&'n str], &'p [&'n str]) {
    let qualified = path.len() >= 3 && names_type(path[1]) && is_qualified(path[0], path[1]);
    path.split_at(if qualified { 2 } else { 1.min(path.len()) })
}

/// Whether `name` is written as a type or a module is, with a capital.
pub(crate) fn names_type(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

/// `path` as a file that imports the type under no name writes it
/// (`Q.Accessible.name` is `Accessible.name`), for what looks for a member
/// by its name and has no types at hand. [`Types::attached_path`] is for
/// what has them.
pub fn unqualified<'p, 'n>(path: &'p [&'n str]) -> &'p [&'n str] {
    let (of, _) = split_attached(path, |holder, _| names_type(holder));
    &path[of.len().saturating_sub(1)..]
}

/// The objects and contexts of one file.
#[derive(Debug)]
pub struct Tree<'a, T> {
    /// In source order: an object comes before the objects inside it.
    pub objects: Vec<Object<'a, T>>,
    pub contexts: Vec<Context>,
    /// `pragma ComponentBehavior: Bound`.
    pub is_bound: bool,
    by_start: HashMap<u32, usize>,
    /// What a PropertyChanges or an AnchorChanges changes, and the object it
    /// is written in: it is evaluated as a binding of the target's.
    changes: Vec<(Span, usize)>,
    /// What each of them, or a Connections, names as its `target`: an id, or
    /// the names of a property's path (`root.dial`).
    targets: HashMap<usize, Vec<&'a str>>,
    /// The PropertyChanges among them: what one changes is given its target.
    given: HashSet<usize>,
    /// Where a template goes, a binding or property whose value names a
    /// type (`component: Page`), by the binding's span. Ljós's API takes it
    /// for an object of the type, written with nothing in it (DIALECT §4.11).
    pub named_templates: Vec<Span>,
    /// What each alias an object declares leads to, by the object and the
    /// alias's name: the object its id names, and the path of the property
    /// there (empty for the object).
    aliases: HashMap<usize, HashMap<&'a str, (usize, String)>>,
}

#[derive(Debug)]
pub struct Object<'a, T> {
    pub span: Span,
    /// The type as it is written: `Item`, `C.Button`.
    pub name: String,
    /// None when the type is not one the file knows, which was reported.
    pub kind: Option<Kind<T>>,
    pub origin: Option<Origin>,
    pub id: Option<&'a str>,
    /// What the object declares, by name.
    pub declared: HashMap<&'a str, Declared<T>>,
    pub context: usize,
    /// A `Component { }`: what is in it is a template.
    pub is_template: bool,
}

/// A member an object declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Declared<T> {
    Property {
        property: Property<T>,
        /// The type it is declared with, as written.
        type_name: String,
        member: Member,
    },
    Signal(Vec<String>),
    Function,
}

impl<T> Declared<T> {
    pub fn member(&self) -> &Member {
        match self {
            Declared::Property { member, .. } => member,
            Declared::Signal(_) | Declared::Function => &Member::Function,
        }
    }
}

/// How a declared member holds its value, read off the file: what a back end
/// needs to choose a representation. It says nothing of how a binding is
/// evaluated; that is the runtime's to decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    /// Never changes once the object is made: a literal, or nothing, on a
    /// property nothing outside the object can set and no script assigns.
    Const,
    /// Its value is an expression, or may be set by whoever makes the object
    /// (a property of a component's root, a `required` one).
    Binding,
    /// A script assigns to it: it is state, not only a derivation.
    Signal,
    /// A function, or a signal: what calls it, or emits it.
    Function,
    /// Something the front end cannot say how to hold, and why.
    Unsupported(&'static str),
}

/// One component's worth of objects: what QML makes a context for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub root: usize,
    /// The context the component is written in. A file and an inline
    /// `component` have none: they see nothing around them.
    pub outer: Option<usize>,
    /// The component is a template, made later. Made by a view or a
    /// Repeater, its context is given what the model has (`index`,
    /// `modelData`, roles), which only the running program knows.
    pub is_delegate: bool,
}

/// The properties of `PropertyChanges` itself; any other name is a property
/// of its target.
pub const CHANGES: &[&str] = &["target", "explicit", "restoreEntryValues"];

impl<'a, T: Copy + Eq> Tree<'a, T> {
    pub fn analyze<O: TypeOracle<Type = T>>(
        document: &LjosDocument<'a>,
        types: Types<'_, O>,
        errors: &mut Vec<Error>,
    ) -> Self {
        let mut assigned = Assigned::default();
        walk_leaves(&document.root, &mut assigned);
        let is_bound = pragma_says(document, "ComponentBehavior", "Bound");
        let mut analysis = Analysis {
            tree: Tree {
                objects: Vec::new(),
                contexts: Vec::new(),
                is_bound,
                by_start: HashMap::new(),
                changes: Vec::new(),
                targets: HashMap::new(),
                given: HashSet::new(),
                named_templates: Vec::new(),
                aliases: HashMap::new(),
            },
            types,
            assigned,
            aliases: Vec::new(),
            circular: HashSet::new(),
            errors,
        };
        analysis.component(&document.root, None, false);
        analysis.aliases();
        analysis.errors.extend(crate::imports::findings(&types));
        analysis.tree
    }

    pub fn index_of(&self, object: &LjosObject<'a>) -> Option<usize> {
        self.by_start.get(&object.span.start).copied()
    }

    /// The innermost object `offset` is written in.
    pub fn object_at(&self, offset: u32) -> usize {
        // Objects are in source order, so the last one that starts before the
        // offset and has not ended is the innermost.
        self.objects
            .iter()
            .rposition(|object| object.span.start <= offset && offset < object.span.end)
            .unwrap_or(0)
    }

    /// The object whose names an expression at `offset` may use as its own:
    /// the one it is written in, or for what a state changes, the target
    /// (`anchors.bottom: parent.bottom` is the bottom of the target's parent).
    /// A target that is not named by its id is known only to the running
    /// program: see [`Tree::aimed`].
    pub fn scope_at(&self, offset: u32) -> usize {
        let written = self.object_at(offset);
        if !self.changed(written, offset) {
            return written;
        }
        self.target(written).unwrap_or(written)
    }

    fn changed(&self, written: usize, offset: u32) -> bool {
        self.changes
            .iter()
            .any(|(span, owner)| *owner == written && span.start <= offset && offset < span.end)
    }

    /// The PropertyChanges `offset` is in what it changes of, when it does
    /// not name its target by its id (`target: view.currentItem`). The
    /// change is a binding of the target's all the same, so a name is the
    /// target's if the target has it, which only the running program can
    /// tell.
    pub fn aimed(&self, offset: u32) -> Option<usize> {
        let written = self.object_at(offset);
        (self.given.contains(&written)
            && self.changed(written, offset)
            && self.target(written).is_none())
        .then_some(written)
    }

    /// The object a PropertyChanges or a Connections names as its `target`,
    /// when it names it by its id.
    pub fn target(&self, owner: usize) -> Option<usize> {
        let [id] = self.target_path(owner)? else {
            return None;
        };
        let mut context = Some(self.objects[owner].context);
        while let Some(at) = context {
            if let Some(target) = self.id_in(at, id) {
                return Some(target);
            }
            context = self.contexts[at].outer;
        }
        None
    }

    /// What a PropertyChanges or a Connections names as its `target`, name by
    /// name: `root` and `dial` of `target: root.dial`.
    pub fn target_path(&self, owner: usize) -> Option<&[&'a str]> {
        self.targets.get(&owner).map(Vec::as_slice)
    }

    /// The object `id` names in the context `context` itself.
    pub fn id_in(&self, context: usize, id: &str) -> Option<usize> {
        self.objects
            .iter()
            .position(|object| object.context == context && object.id == Some(id))
    }

    /// The ids of the context, in source order.
    pub fn ids_of(&self, context: usize) -> impl Iterator<Item = (usize, &'a str)> + '_ {
        self.objects
            .iter()
            .enumerate()
            .filter(move |(_, object)| object.context == context)
            .filter_map(|(index, object)| Some((index, object.id?)))
    }

    /// Whether the object is the root of a component written in the file.
    pub fn is_root(&self, index: usize) -> bool {
        self.contexts[self.objects[index].context].root == index
    }

    /// What `name` is on the object: something it declares, or a member of
    /// its type.
    pub fn member<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        name: &str,
    ) -> Option<TypeMember<T>> {
        self.lookup(types, index, name).found()
    }

    /// As [`member`](Self::member), but says whether a name that is not found
    /// is not on the object ([`Lookup::Missing`]) or may be ([`Lookup::Undecided`]):
    /// the type is not known, is a component whose file did not parse whole, or
    /// is not listed in full.
    pub fn lookup<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        name: &str,
    ) -> Lookup<TypeMember<T>> {
        let object = &self.objects[index];
        match object.declared.get(name) {
            Some(Declared::Property { property, .. }) => {
                return Lookup::Found(TypeMember::Property(*property));
            }
            Some(Declared::Signal(_)) => return Lookup::Found(TypeMember::Signal),
            Some(Declared::Function) => return Lookup::Found(TypeMember::Method),
            None => {}
        }
        if let Some(property) = name.strip_suffix("Changed")
            && matches!(
                object.declared.get(property),
                Some(Declared::Property { .. })
            )
        {
            return Lookup::Found(TypeMember::Signal);
        }
        match &object.kind {
            Some(kind) => types.lookup(kind, name),
            None => Lookup::Undecided,
        }
    }

    /// As [`signal`](Self::signal), with what [`lookup`](Self::lookup) says of
    /// a signal that is not found.
    pub fn lookup_signal<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        name: &str,
    ) -> Lookup<Vec<String>> {
        let object = &self.objects[index];
        match object.declared.get(name) {
            Some(Declared::Signal(parameters)) => return Lookup::Found(parameters.clone()),
            Some(_) => return Lookup::Missing,
            None => {}
        }
        if let Some(property) = name.strip_suffix("Changed")
            && matches!(
                object.declared.get(property),
                Some(Declared::Property { .. })
            )
        {
            return Lookup::Found(Vec::new());
        }
        match &object.kind {
            Some(kind) => types.lookup_signal(kind, name),
            None => Lookup::Undecided,
        }
    }

    /// The names a handler of the object's signal `name` may call its
    /// arguments; None if it has no such signal.
    pub fn signal<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        name: &str,
    ) -> Option<Vec<String>> {
        self.lookup_signal(types, index, name).found()
    }

    /// [`signal`](Self::signal) for a handler written as `path` on the
    /// object: `Keys.onPressed` handles a signal of what `Keys` attaches.
    pub fn signal_along<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
        name: &str,
    ) -> Option<Vec<String>> {
        Walk::in_tree(types, self).signal(index, path, name)
    }

    /// What the property a binding names is, through the groups on the way:
    /// `border.width` is the `width` of what `border` is.
    pub fn property<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
    ) -> Option<Property<T>> {
        let (first, rest) = path.split_first()?;
        let TypeMember::Property(mut property) = self.member(types, index, first)? else {
            return None;
        };
        for name in rest {
            property = types.oracle.property(property.value?, name)?;
        }
        Some(property)
    }

    /// What the alias `name` the object declares leads to: an object, and
    /// the path of the property there, empty where it is the object itself.
    pub fn alias(&self, index: usize, name: &str) -> Option<(usize, Vec<&str>)> {
        let (target, path) = self.aliases.get(&index)?.get(name)?;
        let path = path.split('.').filter(|part| !part.is_empty()).collect();
        Some((*target, path))
    }

    /// The first step of `path`, written on the object at `index`, that no
    /// file may write, if one of them is: `Behavior on area.x` writes
    /// `area`, whose value has the `x`. An object on the way is no part of
    /// what is written, whoever may write the property that holds it.
    /// `own`: a property the object itself declares `readonly` counts too,
    /// as it does for what is given it from elsewhere; its declaration
    /// gives it its value.
    pub fn read_only<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
        own: bool,
    ) -> Option<ReadOnly> {
        if let ([name], false) = (path, own)
            && let Some(Declared::Property {
                property,
                type_name,
                ..
            }) = self.objects[index].declared.get(*name)
            && property.is_readonly
            && type_name != "alias"
        {
            return None;
        }
        Walk::in_tree(types, self).read_only(index, path)
    }

    /// The first name of `path`, written on the object at `index`, that what
    /// is before it is known not to have.
    pub fn missing<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
    ) -> Option<Missing<T>> {
        Walk::in_tree(types, self).missing(index, path)
    }

    /// The property `path`, written on the object at `index`, gives a value
    /// to: past any alias on the way, where that is known.
    pub fn end<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
    ) -> Option<End<T>> {
        Walk::in_tree(types, self).end(index, path)
    }

    /// Whether the property `path`, written on the object at `index`, may
    /// hold no object while the object is made: false for a value, and for
    /// an object the runtime makes with the one it is of.
    pub fn may_hold_none<O: TypeOracle<Type = T>>(
        &self,
        types: Types<'_, O>,
        index: usize,
        path: &[&str],
    ) -> bool {
        Walk::in_tree(types, self).may_hold_none(index, path)
    }

    /// What a handler written on the object handles, if it is one of its own
    /// declarations.
    pub fn own(&self, index: usize, name: &str) -> Option<Own> {
        let declared = &self.objects[index].declared;
        classify(
            name,
            |signal| matches!(declared.get(signal), Some(Declared::Signal(_))),
            |property| matches!(declared.get(property), Some(Declared::Property { .. })),
        )
    }
}

/// An alias whose target is known once the ids of its component are.
struct Pending<'a> {
    owner: usize,
    name: &'a str,
    span: Span,
    id: &'a str,
    property: String,
    writable: bool,
}

struct Analysis<'a, 'p, 'e, O: TypeOracle> {
    tree: Tree<'a, O::Type>,
    types: Types<'p, O>,
    assigned: Assigned<'a>,
    aliases: Vec<Pending<'a>>,
    /// Where the roots of the inline components based on themselves start.
    circular: HashSet<u32>,
    errors: &'e mut Vec<Error>,
}

impl<'a, O: TypeOracle> Analysis<'a, '_, '_, O> {
    /// The root of a component, in a context of its own.
    fn component(
        &mut self,
        root: &LjosObject<'a>,
        outer: Option<usize>,
        is_delegate: bool,
    ) -> usize {
        let context = self.tree.contexts.len();
        self.tree.contexts.push(Context {
            root: self.tree.objects.len(),
            outer,
            is_delegate,
        });
        self.object(root, context)
    }

    fn object(&mut self, object: &LjosObject<'a>, context: usize) -> usize {
        let parts: Vec<&str> = object.type_name.parts.iter().copied().collect();
        // Its base would be made of it, and that again, with no end: it is
        // of no type, and said where the component is declared.
        let circular = self.circular.contains(&object.span.start);
        let found = (!circular).then(|| self.types.find(&parts)).flatten();
        match &found {
            None if circular => {}
            None => self.errors.push(Error::with_code(
                Code::UnknownType,
                self.types.unknown_type(&parts),
                object.type_name.span,
            )),
            Some(found) => {
                if let Some(message) = self.types.prelude_shadow(&parts, found) {
                    self.errors.push(Error::with_code(
                        Code::PreludeShadow,
                        message,
                        object.type_name.span,
                    ));
                }
            }
        }
        let (kind, origin) =
            found.map_or((None, None), |found| (Some(found.kind), Some(found.origin)));
        let is_template = kind
            .as_ref()
            .is_some_and(|kind| self.types.is_template(kind));
        let id = object_id(object);
        if let Some(id) = id
            && self.tree.id_in(context, id).is_some()
        {
            self.errors.push(Error::with_code(
                Code::DuplicateId,
                format!("id `{id}` is not unique"),
                object.span,
            ));
        }
        let index = self.tree.objects.len();
        self.tree.by_start.insert(object.span.start, index);
        self.tree.objects.push(Object {
            span: object.span,
            name: object.type_name.to_string(),
            kind,
            origin,
            id,
            declared: HashMap::new(),
            context,
            is_template,
        });
        self.declarations(object, index);
        self.members(object, index, context, &[]);
        index
    }

    fn special(&self, kind: &Kind<O::Type>) -> Option<Special> {
        self.types.oracle.special(self.types.base(kind)?)
    }

    fn declarations(&mut self, object: &LjosObject<'a>, index: usize) {
        let id = self.tree.objects[index].id;
        let context = self.tree.objects[index].context;
        // What whoever makes the component may set.
        let is_interface = self.tree.contexts[context].root == index;
        self.errors.extend(duplicate_members(object));
        self.final_overrides(object, index);
        let mut declared = HashMap::new();
        for member in &object.members {
            match member {
                LjosMember::Property(declaration) => {
                    let Some(type_name) = &declaration.type_name else {
                        continue;
                    };
                    let name = declaration.name.name.as_str();
                    let is_alias = type_name.name.as_simple() == Some("alias");
                    let type_name_written = type_name.name.to_string();
                    let property = Property {
                        // Qt 6.11: `final property alias` is not final.
                        is_final: declaration.is_final && !is_alias,
                        value: (!type_name.is_list)
                            .then(|| self.types.value_type(&type_name_written))
                            .flatten(),
                        ..Property::declared(
                            &type_name_written,
                            type_name.is_list,
                            declaration.is_readonly,
                        )
                    };
                    let writable = self.assigned.has(name, id) && !declaration.is_readonly;
                    let member = if is_alias {
                        self.alias(declaration, index, writable)
                    } else {
                        storage(declaration, is_interface, writable)
                    };
                    declared.insert(
                        name,
                        Declared::Property {
                            property,
                            type_name: type_name_written,
                            member,
                        },
                    );
                }
                LjosMember::Signal(signal) => {
                    declared.insert(
                        signal.name.name.as_str(),
                        Declared::Signal(
                            signal
                                .params
                                .iter()
                                .map(|param| param.name.name.to_string())
                                .collect(),
                        ),
                    );
                }
                LjosMember::Function(function) => {
                    // A property of the name is what a script finds by it.
                    if let Some(id) = &function.id {
                        declared
                            .entry(id.name.as_str())
                            .or_insert(Declared::Function);
                    }
                }
                _ => {}
            }
        }
        self.tree.objects[index].declared = declared;
    }

    /// Qt refuses to make a type that declares a property of the name of a
    /// final one of its base, whether the base is native (`Item`'s `left`)
    /// or a QML file that writes `final property`.
    fn final_overrides(&mut self, object: &LjosObject<'a>, index: usize) {
        let Some(kind) = self.tree.objects[index].kind.clone() else {
            return;
        };
        for member in &object.members {
            // `required name` marks an inherited property; it declares nothing.
            if let LjosMember::Property(declaration) = member
                && declaration.type_name.is_some()
                && self
                    .types
                    .final_property(&kind, declaration.name.name.as_str())
            {
                self.errors.push(Error::with_code(
                    Code::FinalOverride,
                    format!(
                        "Cannot override FINAL property: `{}` of `{}` is final; use a different name",
                        declaration.name.name,
                        self.tree.objects[index].name,
                    ),
                    declaration.span,
                ));
            }
        }
    }

    /// `property alias name: id.path`: settled once every id is known.
    fn alias(
        &mut self,
        declaration: &LjosPropertyDeclaration<'a>,
        owner: usize,
        writable: bool,
    ) -> Member {
        let Some((id, property)) = alias_target(declaration) else {
            return Member::Unsupported("aliases of anything but `id` or `id.property`");
        };
        self.aliases.push(Pending {
            owner,
            name: declaration.name.name.as_str(),
            span: declaration.span,
            id,
            property,
            writable,
        });
        if writable {
            Member::Signal
        } else {
            Member::Binding
        }
    }

    /// Settles what each alias is, now that every id is known.
    fn aliases(&mut self) {
        for alias in std::mem::take(&mut self.aliases) {
            let mut context = Some(self.tree.objects[alias.owner].context);
            let mut target = None;
            while let Some(at) = context {
                target = self.tree.id_in(at, alias.id);
                if target.is_some() {
                    break;
                }
                context = self.tree.contexts[at].outer;
            }
            let Some(target) = target else {
                self.errors.push(Error::with_code(
                    Code::UnknownAliasTarget,
                    format!("`{}` is not an id in this component", alias.id),
                    alias.span,
                ));
                continue;
            };
            self.tree
                .aliases
                .entry(alias.owner)
                .or_default()
                .insert(alias.name, (target, alias.property.clone()));
            if alias.property.is_empty() {
                continue;
            }
            // An alias of a declared property is another name for it, which
            // whoever sets the alias now sets too.
            let first = alias.property.split('.').next().unwrap_or_default();
            let target_member = match self.tree.objects[target].declared.get_mut(first) {
                Some(Declared::Property { member, .. }) => {
                    if alias.writable || *member == Member::Const {
                        *member = if alias.writable {
                            Member::Signal
                        } else {
                            Member::Binding
                        };
                    }
                    Some(member.clone())
                }
                Some(_) => Some(Member::Unsupported("aliases of functions and signals")),
                None => None,
            };
            if let Some(member) = target_member
                && let Some(Declared::Property { member: own, .. }) =
                    self.tree.objects[alias.owner].declared.get_mut(alias.name)
            {
                *own = member;
            }
        }
        self.alias_values();
    }

    /// The value type each alias holds, where what it leads to holds one:
    /// `zz.pixelSize` of an alias of a font is a member of the font. One
    /// alias may lead to another, in any order.
    fn alias_values(&mut self) {
        for _ in 0..ALIASES {
            let mut found = Vec::new();
            for (owner, aliases) in &self.tree.aliases {
                for (name, (target, path)) in aliases {
                    let path: Vec<&str> = path.split('.').collect();
                    let known = matches!(
                        self.tree.objects[*owner].declared.get(name),
                        Some(Declared::Property { property, .. }) if property.value.is_some()
                    );
                    if !known
                        && let Some(property) = self.tree.property(self.types, *target, &path)
                        && let Some(value) = property.value.filter(|_| !property.is_list)
                        && self.types.oracle.is_value(value)
                    {
                        found.push((*owner, *name, value));
                    }
                }
            }
            if found.is_empty() {
                return;
            }
            for (owner, name, value) in found {
                if let Some(Declared::Property { property, .. }) =
                    self.tree.objects[owner].declared.get_mut(name)
                {
                    property.value = Some(value);
                }
            }
        }
    }

    /// The objects written in `object`, which is `owner` or a group of it
    /// (`font { }`), `group` being the names that lead there.
    fn members(
        &mut self,
        object: &LjosObject<'a>,
        owner: usize,
        context: usize,
        group: &[&'a str],
    ) {
        let is_template = self.tree.objects[owner].is_template;
        let default_component = self.tree.objects[owner]
            .kind
            .as_ref()
            .and_then(|kind| self.types.default_component(kind))
            .is_some();
        for member in &object.members {
            match member {
                LjosMember::Object(child) if is_group(child) => {
                    let mut path = group.to_vec();
                    path.extend(child.type_name.parts.iter().copied());
                    self.members(child, owner, context, &path);
                }
                LjosMember::Object(child) => {
                    let template = child.on.is_none() && (is_template || default_component);
                    self.value(child, context, template);
                }
                LjosMember::Binding(binding) => {
                    let mut path = group.to_vec();
                    path.extend(binding.name.parts.iter().copied());
                    self.change(binding, owner, &path);
                    let template = match self
                        .tree
                        .property(self.types, owner, &path)
                        .or_else(|| self.attached(&path))
                    {
                        Some(property) => property.is_component,
                        None => {
                            self.stands_in(owner)
                                && (leaves_required(&binding.value) || takes_component(&path))
                        }
                    };
                    if template {
                        self.named_template(binding.span, &binding.value);
                    }
                    self.values(&binding.value, context, template);
                }
                LjosMember::Property(LjosPropertyDeclaration {
                    value: Some(value),
                    type_name,
                    span,
                    ..
                }) => {
                    let template = type_name.as_ref().is_some_and(|type_name| {
                        type_name.name.as_simple() == Some("Component") && !type_name.is_list
                    });
                    if template {
                        self.named_template(*span, value);
                    }
                    self.values(value, context, template);
                }
                LjosMember::InlineComponent(inline) => {
                    self.circular(inline.name.name.as_str(), &inline.object);
                    self.component(&inline.object, None, false);
                }
                _ => {}
            }
        }
    }

    /// Refuses the inline component `name`, whose root is `root`, where it
    /// is based on itself: making one would never end.
    fn circular(&mut self, name: &str, root: &LjosObject<'a>) {
        let Some(through) = self.types.inline_cycle(name) else {
            return;
        };
        let through = match through.as_slice() {
            [] => String::new(),
            names => format!(", through `{}`", names.join("` and `")),
        };
        self.errors.push(Error::new(
            format!("the inline component `{name}` is based on itself{through}"),
            root.type_name.span,
        ));
        self.circular.insert(root.span.start);
    }

    /// A binding written in a PropertyChanges or an AnchorChanges: its
    /// target, or something of the target's to change.
    fn change(&mut self, binding: &LjosBinding<'a>, owner: usize, path: &[&'a str]) {
        let special = self.tree.objects[owner]
            .kind
            .as_ref()
            .and_then(|kind| self.special(kind));
        let context = self.tree.objects[owner].context;
        let changes = match special {
            Some(Special::PropertyChanges) => {
                // `rect.width: 10` is a binding like any other.
                !CHANGES.contains(&path[0])
                    && !(path.len() > 1 && self.tree.ids_of(context).any(|(_, id)| id == path[0]))
            }
            Some(Special::AnchorChanges) => path[0] == "anchors",
            Some(Special::Connections) => false,
            _ => return,
        };
        if changes {
            self.tree.changes.push((binding.span, owner));
            if special == Some(Special::PropertyChanges) {
                self.tree.given.insert(owner);
            }
        } else if let (["target"], LjosBindingValue::Expression(target)) = (path, &binding.value)
            && let Some((first, mut rest)) = member_path(target)
        {
            rest.insert(0, first);
            self.tree.targets.insert(owner, rest);
        }
    }

    /// Whether `owner` is, or is made of, a type of a module the runtime
    /// does not have ([`Origin::StandIn`]): what its type has is not known.
    fn stands_in(&self, owner: usize) -> bool {
        let object = &self.tree.objects[owner];
        matches!(object.origin, Some(Origin::StandIn(_)))
            || object
                .kind
                .as_ref()
                .is_some_and(|kind| self.types.stands_in(kind).is_some())
    }

    /// What `TableView.editDelegate` is: a property of what a type attaches.
    fn attached(&self, path: &[&str]) -> Option<Property<O::Type>> {
        let (of, [name]) = self.types.attached_path(path)? else {
            return None;
        };
        let attaching = self
            .types
            .oracle
            .attached(self.types.base(&self.types.find(of)?.kind)?)?;
        self.types.oracle.property(attaching, name)
    }

    fn values(&mut self, value: &LjosBindingValue<'a>, context: usize, template: bool) {
        match value {
            LjosBindingValue::Object(object) => self.value(object, context, template),
            LjosBindingValue::Objects(objects) => {
                for object in objects {
                    self.value(object, context, template);
                }
            }
            _ => {}
        }
    }

    /// Whether `value`, written where a template goes, names a type.
    fn named_template(&mut self, span: Span, value: &LjosBindingValue<'a>) {
        let LjosBindingValue::Expression(expression) = value else {
            return;
        };
        // An id begins with a small letter and a type with a capital, so
        // the value most such bindings hold, a component's id, costs no
        // more than a look at its first letter.
        let mut leftmost = expression;
        while let Expression::StaticMemberExpression(member) = leftmost {
            leftmost = &member.object;
        }
        let Expression::Identifier(first) = leftmost else {
            return;
        };
        if !first.name.starts_with(|c: char| c.is_ascii_uppercase()) {
            return;
        }
        let Some(path) = crate::project::dotted(expression) else {
            return;
        };
        let parts: Vec<&str> = path.iter().map(String::as_str).collect();
        if self.types.find(&parts).is_some() {
            self.tree.named_templates.push(span);
        }
    }

    /// An object where a value goes. Where a template goes it is the root of
    /// a component, unless it is a `Component` itself: then what is in it is.
    fn value(&mut self, object: &LjosObject<'a>, context: usize, template: bool) {
        let parts: Vec<&str> = object.type_name.parts.iter().copied().collect();
        let is_component = self
            .types
            .find(&parts)
            .is_some_and(|found| self.special(&found.kind) == Some(Special::Component));
        if template && !is_component {
            self.component(object, Some(context), true);
        } else {
            self.object(object, context);
        }
    }
}

/// The members `object` declares twice, as qml6 refuses to load them.
///
/// An object has two sets of names: its properties, aliases among them, and
/// its methods, which are its signals, its functions and the change signal
/// `<name>Changed` of each of its properties. A property and a method may
/// share a name; two members of one set may not. Which of two is wrong
/// follows qml6, which reads the properties, then the signals, then the
/// functions: a function clashing with a signal is the wrong one whichever
/// comes first, and so is a method clashing with a change signal.
fn duplicate_members(object: &LjosObject<'_>) -> Vec<Error> {
    let mut errors = Vec::new();
    let mut properties = HashSet::new();
    for member in &object.members {
        // `required name` marks an inherited property; it declares nothing.
        if let LjosMember::Property(declaration) = member
            && declaration.type_name.is_some()
        {
            let name = declaration.name.name.as_str();
            if !properties.insert(name) {
                errors.push(duplicate("property", name, declaration.name.span, None));
            }
        }
    }
    let changed = |name: &str| {
        name.strip_suffix("Changed")
            .filter(|property| properties.contains(property))
            .map(str::to_string)
    };
    let mut methods = HashSet::new();
    for member in &object.members {
        if let LjosMember::Signal(signal) = member {
            let name = signal.name.name.as_str();
            let of = changed(name);
            if of.is_some() || !methods.insert(name) {
                errors.push(duplicate("signal", name, signal.name.span, of));
            }
        }
    }
    for member in &object.members {
        if let LjosMember::Function(function) = member
            && let Some(id) = &function.id
        {
            let name = id.name.as_str();
            let of = changed(name);
            if of.is_some() || !methods.insert(name) {
                errors.push(duplicate("method", name, id.span, of));
            }
        }
    }
    errors
}

/// Begun in qml6's words, so that a message reads the same from either.
fn duplicate(kind: &str, name: &str, span: Span, change_of: Option<String>) -> Error {
    let message = match change_of {
        Some(property) => {
            format!("Duplicate {kind} name: `{name}` is the change signal of property `{property}`")
        }
        None => format!("Duplicate {kind} name: the object declares `{name}` twice"),
    };
    Error::with_code(Code::DuplicateName, message, span)
}

/// Whether `path` names a property that takes a Component in Qt, for a
/// type whose properties are not known: Qt names those `delegate`, or ends
/// them in `Delegate` or `Component`.
pub fn takes_component(path: &[&str]) -> bool {
    let [name] = path else { return false };
    *name == "delegate" || name.ends_with("Delegate") || name.ends_with("Component")
}

/// Whether an object of `value` declares a required property it does not
/// set itself. Qt makes no such object, so where the type of the property
/// is not known (a type that stands in) it can only be a template, which
/// whatever has the property makes and sets it on (a delegate).
fn leaves_required(value: &LjosBindingValue<'_>) -> bool {
    let objects = match value {
        LjosBindingValue::Object(object) => std::slice::from_ref(object),
        LjosBindingValue::Objects(objects) => objects.as_slice(),
        _ => return false,
    };
    objects.iter().any(|object| {
        let set: HashSet<&str> = object
            .members
            .iter()
            .filter_map(|member| match member {
                LjosMember::Binding(binding) => binding.name.as_simple(),
                _ => None,
            })
            .collect();
        object.members.iter().any(|member| {
            matches!(member, LjosMember::Property(declaration)
                if (declaration.is_required || declaration.type_name.is_none())
                    && declaration.value.is_none()
                    && !set.contains(declaration.name.name.as_ref()))
        })
    })
}

/// How a declared property that is not an alias holds its value.
fn storage(
    declaration: &LjosPropertyDeclaration<'_>,
    is_interface: bool,
    writable: bool,
) -> Member {
    if writable {
        return Member::Signal;
    }
    if declaration.is_required || (is_interface && !declaration.is_readonly) {
        return Member::Binding;
    }
    match &declaration.value {
        None => Member::Const,
        Some(LjosBindingValue::Expression(expression)) if is_literal(expression) => Member::Const,
        // An object is made once, with the object that has it.
        Some(LjosBindingValue::Object(_) | LjosBindingValue::Objects(_)) => Member::Const,
        Some(_) => Member::Binding,
    }
}

/// A handler that belongs to a declaration of the object it is written on.
#[derive(Debug, PartialEq, Eq)]
pub enum Own {
    /// `onPicked` for `signal picked`.
    Signal(String),
    /// `onTitleChanged` for `property string title`.
    Changed(String),
    /// `Component.onCompleted`.
    Completed,
    /// `Component.onDestruction`.
    Destruction,
}

/// What the handler `name` handles, given what the object declares.
pub fn classify(
    name: &str,
    is_signal: impl Fn(&str) -> bool,
    is_property: impl Fn(&str) -> bool,
) -> Option<Own> {
    match name {
        "Component.onCompleted" => return Some(Own::Completed),
        "Component.onDestruction" => return Some(Own::Destruction),
        _ => {}
    }
    let handled = handled(name)?;
    if is_signal(&handled) {
        return Some(Own::Signal(handled));
    }
    let property = handled.strip_suffix("Changed")?;
    is_property(property).then(|| Own::Changed(property.to_string()))
}

/// `onClicked` → `clicked`: the signal a handler's name stands for.
pub fn handled(name: &str) -> Option<String> {
    let rest = name.strip_prefix("on")?;
    let first = rest.chars().next()?;
    (first.is_ascii_uppercase() || first == '_').then(|| {
        let mut signal = first.to_ascii_lowercase().to_string();
        signal.push_str(&rest[first.len_utf8()..]);
        signal
    })
}

/// The `id` and property path of `property alias name: id.path`; the path is
/// empty for `property alias name: id`.
pub fn alias_target<'a>(property: &LjosPropertyDeclaration<'a>) -> Option<(&'a str, String)> {
    let Some(LjosBindingValue::Expression(expression)) = property.value.as_ref() else {
        return None;
    };
    let (id, path) = member_path(expression)?;
    Some((id, path.join(".")))
}

/// The first name of `id.path` and those after it.
fn member_path<'a>(expression: &Expression<'a>) -> Option<(&'a str, Vec<&'a str>)> {
    let mut expression = expression;
    let mut path = Vec::new();
    while let Expression::StaticMemberExpression(member) = expression {
        path.push(member.property.name.as_str());
        expression = &member.object;
    }
    let Expression::Identifier(id) = expression else {
        return None;
    };
    path.reverse();
    Some((id.name.as_str(), path))
}

/// The `id` an object gives itself.
pub fn object_id<'a>(object: &LjosObject<'a>) -> Option<&'a str> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(LjosBinding {
            name,
            value: LjosBindingValue::Expression(Expression::Identifier(id)),
            ..
        }) if name.as_simple() == Some("id") => Some(id.name.as_str()),
        _ => None,
    })
}

/// `font { ... }`: an object whose "type" is a lowercase property name.
pub fn is_group(object: &LjosObject<'_>) -> bool {
    // The last name decides: `Drag.hotSpot { }` is a group of what is
    // attached, `Controls.Button { }` an object of a qualified type.
    object.on.is_none()
        && object
            .type_name
            .parts
            .last()
            .is_some_and(|p| p.starts_with(|c: char| c.is_ascii_lowercase()))
}

/// A value that is the same every time it is read.
pub fn is_literal(expression: &Expression<'_>) -> bool {
    match expression {
        Expression::NumericLiteral(_)
        | Expression::StringLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_) => true,
        Expression::UnaryExpression(unary) => {
            matches!(unary.argument, Expression::NumericLiteral(_))
        }
        Expression::ParenthesizedExpression(inner) => is_literal(&inner.expression),
        _ => false,
    }
}

/// Every name the file's scripts assign to. A property nothing assigns to is
/// a derivation, whatever its declaration allows.
#[derive(Default)]
struct Assigned<'a> {
    bare: HashSet<&'a str>,
    members: HashSet<(&'a str, &'a str)>,
}

impl<'a> Assigned<'a> {
    fn has(&self, name: &str, id: Option<&str>) -> bool {
        self.bare.contains(name) || id.is_some_and(|id| self.members.contains(&(id, name)))
    }

    fn member(&mut self, member: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(object) = &member.object {
            self.members
                .insert((object.name.as_str(), member.property.name.as_str()));
        }
    }
}

impl<'a> Visit<'a> for Assigned<'a> {
    fn visit_assignment_expression(&mut self, it: &AssignmentExpression<'a>) {
        match &it.left {
            AssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.bare.insert(id.name.as_str());
            }
            AssignmentTarget::StaticMemberExpression(member) => self.member(member),
            _ => {}
        }
        walk::walk_assignment_expression(self, it);
    }

    fn visit_update_expression(&mut self, it: &UpdateExpression<'a>) {
        match &it.argument {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.bare.insert(id.name.as_str());
            }
            SimpleAssignmentTarget::StaticMemberExpression(member) => self.member(member),
            _ => {}
        }
        walk::walk_update_expression(self, it);
    }
}

fn walk_value<'a>(value: &LjosBindingValue<'a>, visitor: &mut impl Visit<'a>) {
    match value {
        LjosBindingValue::Expression(expression) => visitor.visit_expression(expression),
        LjosBindingValue::Statement(statement) => visitor.visit_statement(statement),
        LjosBindingValue::Object(object) => walk_leaves(object, visitor),
        LjosBindingValue::Objects(objects) => {
            for object in objects {
                walk_leaves(object, visitor);
            }
        }
    }
}

/// Visits every script of the object and of the objects in it.
pub fn walk_leaves<'a>(object: &LjosObject<'a>, visitor: &mut impl Visit<'a>) {
    for member in &object.members {
        match member {
            LjosMember::Object(child) => walk_leaves(child, visitor),
            LjosMember::Binding(binding) => walk_value(&binding.value, visitor),
            LjosMember::Property(property) => {
                if let Some(value) = &property.value {
                    walk_value(value, visitor);
                }
            }
            LjosMember::Function(function) => {
                visitor.visit_function(function, ScopeFlags::Function)
            }
            LjosMember::InlineComponent(inline) => walk_leaves(&inline.object, visitor),
            LjosMember::Signal(_) | LjosMember::Enum(_) => {}
        }
    }
}
