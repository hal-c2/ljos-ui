//! What a path a file writes comes to: `area.x`, `label.font.pixelSize`,
//! `Positioner.index`.
//!
//! `area.x: 3` writes `area`, whose value has the `x`: a value is a copy,
//! so its member is given by giving the property a new one. Whether that is
//! allowed is up to the first property on the way that holds a value, and to
//! the last one. An object on the way is reached and not written, whoever
//! may write the property that holds it.
//!
//! What a path goes through may be an alias of a longer one, in this file or
//! in the file of a component, so [`Walk`] goes along both.

use crate::{
    oracle::{Property, TypeOracle},
    project::{Declaration, Held, Key},
    scope::{Declared, Tree, handled},
    types::{ALIASES, DEPTH, Kind, Lookup, Member, Origin, Types, component_name},
};

/// The step of a path that no file may write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadOnly {
    pub name: String,
    /// The component that declares it, by the name it is used by; None for
    /// one of the object itself or of a type of the runtime.
    pub declarer: Option<String>,
}

/// A name in a path which what is before it does not have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing<T> {
    /// Its place in the path.
    pub at: usize,
    pub lack: Lack<T>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lack<T> {
    /// The type before it has other members, but not this one, nor the
    /// `signal` a handler of the name would handle.
    Member { of: T, signal: Option<String> },
    /// What is before it is a number, a string, a list or a `var`: no file
    /// gives a member to any of them. `of` is the type of the runtime whose
    /// property holds it; None where a file declares that.
    Any { of: Option<T>, type_name: String },
    /// What is before it is a type that attaches nothing to another object
    /// (`RowLayout.fillWidth`), nor the `signal` a handler of the name would
    /// handle. `instead` is the path of the same name that a type it is
    /// built on attaches (`Layout.fillWidth`), where the file may write it.
    Attached {
        of: T,
        signal: Option<String>,
        instead: Option<String>,
    },
}

/// The property at the end of a path, past any alias of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct End<T> {
    /// The type of the runtime that has it; None for one a file declares.
    pub of: Option<T>,
    pub name: String,
    /// `alias` for one that leads to a whole object, or to nothing known.
    pub type_name: String,
    /// The last name of the path is an alias, not the property itself.
    pub is_aliased: bool,
}

/// Where a walk has come to.
enum At<'p, T> {
    /// An object of the file, by its place in the tree.
    Object(usize),
    /// An object with an id in the component of the key.
    Held(Key, &'p Held),
    /// A value, or an object of which only the type is known.
    Typed(Kind<T>),
}

struct Step<'p, T> {
    /// What the next name is a member of, where that is known.
    to: Option<At<'p, T>>,
    /// It holds a value and no object: giving it a member writes it.
    is_value: bool,
    is_list: bool,
    /// No file may give it a value.
    is_shut: bool,
    declarer: Option<String>,
    /// None for an object, and where the table does not say.
    end: Option<End<T>>,
}

pub(crate) struct Walk<'w, 'a, 'p, O: TypeOracle> {
    /// None for a walk from a component's declaration, which has no use for
    /// the objects of the file that asks.
    tree: Option<&'w Tree<'a, O::Type>>,
    types: Types<'p, O>,
}

impl<'p, O: TypeOracle> Walk<'_, '_, 'p, O> {
    pub(crate) fn of(types: Types<'p, O>) -> Self {
        Self { tree: None, types }
    }

    /// Whether the property `declaration`, of the component of the key, may
    /// be written by no file that uses the component.
    pub(crate) fn is_shut(&self, key: &Key, declaration: &Declaration, aliases: usize) -> bool {
        self.declared_by(key, "", declaration, aliases)
            .is_some_and(|step| step.is_shut)
    }
}

impl<'w, 'a, 'p, O: TypeOracle> Walk<'w, 'a, 'p, O> {
    pub(crate) fn in_tree(types: Types<'p, O>, tree: &'w Tree<'a, O::Type>) -> Self {
        Self {
            tree: Some(tree),
            types,
        }
    }

    /// The first step of `path`, written on the object at `index`, that no
    /// file may write.
    pub(crate) fn read_only(&self, index: usize, path: &[&str]) -> Option<ReadOnly> {
        let (mut at, first) = self.start(index, path)?;
        for (i, name) in path.iter().enumerate().skip(first) {
            let step = self.step(&at, name, 0)?;
            if step.is_shut && (step.is_value || i + 1 == path.len()) {
                return Some(ReadOnly {
                    name: (*name).to_owned(),
                    declarer: step.declarer,
                });
            }
            at = step.to?;
        }
        None
    }

    /// The first name of `path`, written on the object at `index`, that is
    /// known not to be there.
    pub(crate) fn missing(&self, index: usize, path: &[&str]) -> Option<Missing<O::Type>> {
        if let Some(missing) = self.unattached(path) {
            return Some(missing);
        }
        let (mut at, first) = self.start(index, path)?;
        for (i, name) in path.iter().enumerate().skip(first) {
            // What a type the build does not have holds is not known.
            if self.stands_in(&at) {
                return None;
            }
            let is_last = i + 1 == path.len();
            match self.lookup(&at, name) {
                Lookup::Missing => {
                    let lack = self.lack(&at, name, is_last)?;
                    return Some(Missing { at: i, lack });
                }
                Lookup::Found(_) if !is_last => {}
                Lookup::Found(_) | Lookup::Undecided => return None,
            }
            let step = self.step(&at, name, 0)?;
            let Some(to) = step.to else {
                let end = step.end?;
                return (step.is_list || has_no_members(&end)).then(|| Missing {
                    at: i + 1,
                    lack: Lack::Any {
                        of: end.of,
                        // What is in a list is not what the path is given to.
                        type_name: if step.is_list {
                            "list".to_owned()
                        } else {
                            last(&end.type_name).to_owned()
                        },
                    },
                });
            };
            at = to;
        }
        None
    }

    /// The property at the end of `path`, written on the object at `index`.
    pub(crate) fn end(&self, index: usize, path: &[&str]) -> Option<End<O::Type>> {
        let (at, first) = self.start(index, path)?;
        self.along(at, &path[first..], 0)?.end
    }

    /// Whether the property at the end of `path`, written on the object at
    /// `index`, may hold no object as far as is known: anything but what
    /// [`TypeOracle::always_holds`] is said of, or a value a file declares.
    pub(crate) fn may_hold_none(&self, index: usize, path: &[&str]) -> bool {
        let always_holds = || {
            let (at, first) = self.start(index, path)?;
            let (name, group) = path.get(first..)?.split_last()?;
            let of = self.along(at, group, 0)?.to?;
            let (ty, name) = match self.step(&of, name, 0) {
                Some(step) => match step.end {
                    Some(End {
                        of: Some(ty), name, ..
                    }) => (ty, name),
                    _ => return Some(step.is_value),
                },
                // A member the runtime adds to a type of Qt's, which Qt's
                // table does not have.
                None => (self.base(&of)?, (*name).to_owned()),
            };
            Some(self.types.oracle.always_holds(ty, &name))
        };
        !always_holds().unwrap_or(false)
    }

    /// The names a handler written as `path` on the object at `index` may
    /// call the arguments of `signal`, which it handles; None if what is
    /// before its last name has no such signal, or is not known.
    pub(crate) fn signal(&self, index: usize, path: &[&str], signal: &str) -> Option<Vec<String>> {
        let (at, first) = self.start(index, path)?;
        let group = path.get(first..path.len() - 1)?;
        let of = self.along(at, group, 0)?.to?;
        self.lookup_signal(&of, signal).found()
    }

    /// Where `path`, written on the object at `index`, starts, and how much
    /// of it names that: what a type attaches does (`Positioner.index`,
    /// `Q.Positioner.index`).
    fn start(&self, index: usize, path: &[&str]) -> Option<(At<'p, O::Type>, usize)> {
        let Some((of, _)) = self.types.attached_path(path) else {
            return (!path.is_empty()).then_some((At::Object(index), 0));
        };
        let found = self.types.find(of)?;
        let attached = self.types.oracle.attached(self.types.base(&found.kind)?)?;
        Some((At::Typed(Kind::Builtin(attached)), of.len()))
    }

    /// What is missing of a `path` that starts with a type which attaches
    /// nothing.
    fn unattached(&self, path: &[&str]) -> Option<Missing<O::Type>> {
        let (written, member) = self.types.attached_path(path)?;
        let first = member.first()?;
        let found = self.types.find(written)?;
        if matches!(found.origin, Origin::StandIn(_)) || self.types.stands_in(&found.kind).is_some()
        {
            return None;
        }
        let of = self.types.base(&found.kind)?;
        let oracle = self.types.oracle;
        // One described in part may attach what is not described.
        if !oracle.attaches_nothing(of) || !oracle.members_known(of) {
            return None;
        }
        let bases = std::iter::successors(oracle.prototype(of), |ty| oracle.prototype(*ty));
        let instead = bases.take(DEPTH).find_map(|base| {
            let attached = At::Typed(Kind::Builtin(oracle.attached(base)?));
            let has = match self.lookup(&attached, first) {
                Lookup::Found(_) => true,
                // A handler, or what the runtime adds, is there all the same.
                Lookup::Missing => self.lack(&attached, first, member.len() == 1).is_none(),
                Lookup::Undecided => false,
            };
            // Named as the file names the type it wrote.
            let (_, qualifier) = written.split_last()?;
            let named = [qualifier, &[oracle.name(base)]].concat();
            let is_there = self.types.find(&named)?.kind == Kind::Builtin(base);
            (has && is_there).then(|| [&named, member].concat().join("."))
        });
        Some(Missing {
            at: written.len(),
            lack: Lack::Attached {
                of,
                // The name that is not there is the first: `foo`, of
                // `TreeView.foo.onClicked`, is no handler.
                signal: handled(first).filter(|_| member.len() == 1),
                instead,
            },
        })
    }

    fn lookup(&self, at: &At<'p, O::Type>, name: &str) -> Lookup<Member<O::Type>> {
        match at {
            At::Object(index) => match self.tree {
                Some(tree) => tree.lookup(self.types, *index, name),
                None => Lookup::Undecided,
            },
            At::Held(key, held) => {
                let property = name.strip_suffix("Changed").unwrap_or(name);
                if held.properties.contains_key(property) || held.others.contains(name) {
                    return Lookup::Undecided;
                }
                let types = self.types.of(&key.file);
                match types.written(&held.typed) {
                    Some(kind) => types.lookup(&kind, name),
                    None => Lookup::Undecided,
                }
            }
            At::Typed(kind) => self.types.lookup(kind, name),
        }
    }

    fn lookup_signal(&self, at: &At<'p, O::Type>, name: &str) -> Lookup<Vec<String>> {
        match at {
            At::Object(index) => match self.tree {
                Some(tree) => tree.lookup_signal(self.types, *index, name),
                None => Lookup::Undecided,
            },
            At::Held(key, held) if !held.others.contains(name) => {
                let types = self.types.of(&key.file);
                match types.written(&held.typed) {
                    Some(kind) => types.lookup_signal(&kind, name),
                    None => Lookup::Undecided,
                }
            }
            At::Held(..) => Lookup::Undecided,
            At::Typed(kind) => self.types.lookup_signal(kind, name),
        }
    }

    /// The type of the runtime behind what a walk has come to.
    fn base(&self, at: &At<'p, O::Type>) -> Option<O::Type> {
        match at {
            At::Object(index) => {
                let kind = self.tree?.objects[*index].kind.as_ref()?;
                self.types.base(kind)
            }
            At::Held(key, held) => {
                let types = self.types.of(&key.file);
                types.base(&types.written(&held.typed)?)
            }
            At::Typed(kind) => self.types.base(kind),
        }
    }

    fn stands_in(&self, at: &At<'p, O::Type>) -> bool {
        let kind = match at {
            At::Object(index) => {
                let Some(object) = self.tree.map(|tree| &tree.objects[*index]) else {
                    return false;
                };
                if matches!(object.origin, Some(Origin::StandIn(_))) {
                    return true;
                }
                object.kind.clone()
            }
            At::Held(key, held) => {
                let parts: Vec<&str> = held.typed.iter().map(String::as_str).collect();
                match self.types.of(&key.file).find(&parts) {
                    Some(found) if matches!(found.origin, Origin::StandIn(_)) => return true,
                    found => found.map(|found| found.kind),
                }
            }
            At::Typed(kind) => Some(kind.clone()),
        };
        kind.is_some_and(|kind| self.types.stands_in(&kind).is_some())
    }

    /// What is lacking of `name`, which is no member there. None where the
    /// runtime has one the table does not list.
    fn lack(&self, at: &At<'p, O::Type>, name: &str, is_last: bool) -> Option<Lack<O::Type>> {
        let of = self.base(at)?;
        let oracle = self.types.oracle;
        if oracle.adds_member(of, name) {
            return None;
        }
        // A value tells no one of its changes: `font.onBoldChanged` is a
        // member it does not have.
        let signal = handled(name).filter(|_| is_last && !oracle.is_value(of));
        if let Some(signal) = &signal {
            let is_change = signal.strip_suffix("Changed").is_some_and(|property| {
                !matches!(
                    self.lookup(at, property),
                    Lookup::Missing | Lookup::Found(Member::Signal | Member::Method)
                )
            });
            if is_change
                || oracle.adds_member(of, signal)
                || !self.lookup_signal(at, signal).is_missing()
            {
                return None;
            }
        }
        Some(Lack::Member { of, signal })
    }

    /// What is at the end of `path` from an object, which is itself no
    /// property a file may write. None where that is not known.
    fn along(
        &self,
        from: At<'p, O::Type>,
        path: &[&str],
        aliases: usize,
    ) -> Option<Step<'p, O::Type>> {
        let mut step = Step {
            to: Some(from),
            is_value: false,
            is_list: false,
            is_shut: true,
            declarer: None,
            end: None,
        };
        for name in path {
            let of_a_shut_value = step.is_value && step.is_shut;
            let mut next = self.step(step.to.as_ref()?, name, aliases)?;
            next.is_shut |= of_a_shut_value;
            step = next;
        }
        Some(step)
    }

    fn step(&self, at: &At<'p, O::Type>, name: &str, aliases: usize) -> Option<Step<'p, O::Type>> {
        match at {
            At::Object(index) => {
                let tree = self.tree?;
                let object = &tree.objects[*index];
                match object.declared.get(name) {
                    Some(Declared::Property {
                        property,
                        type_name,
                        ..
                    }) if type_name == "alias" => {
                        let end = tree
                            .alias(*index, name)
                            .filter(|_| aliases < ALIASES)
                            .and_then(|(target, path)| {
                                self.along(At::Object(target), &path, aliases + 1)
                            });
                        Some(alias(end, name, property.is_readonly))
                    }
                    Some(Declared::Property {
                        property,
                        type_name,
                        ..
                    }) => Some(self.holding(&self.types, name, type_name, property)),
                    Some(_) => None,
                    None => self.member(object.kind.as_ref()?, name, aliases),
                }
            }
            At::Held(key, held) => match held.properties.get(name) {
                Some(declaration) => self.declared_by(key, name, declaration, aliases),
                None => self.member(
                    &self.types.of(&key.file).written(&held.typed)?,
                    name,
                    aliases,
                ),
            },
            At::Typed(kind) => self.member(kind, name, aliases),
        }
    }

    /// A member of an object of the type, or of a value of it.
    fn member(
        &self,
        kind: &Kind<O::Type>,
        name: &str,
        aliases: usize,
    ) -> Option<Step<'p, O::Type>> {
        let mut kind = kind.clone();
        for _ in 0..DEPTH {
            let key = match kind {
                Kind::Builtin(ty) => return self.builtin(ty, name),
                Kind::Component(key) => key,
            };
            let shape = self.types.project.shape(&key)?;
            if let Some(declaration) = shape.properties.get(name) {
                let mut step = self.declared_by(&key, name, declaration, aliases)?;
                step.declarer = Some(match &key.inline {
                    Some(inline) => inline.clone(),
                    None => component_name(&key.file).to_owned(),
                });
                return Some(step);
            }
            if shape.signals.contains_key(name)
                || shape.functions.contains_key(name)
                // What a declaration the parser dropped would have said is
                // not known.
                || self.types.project.is_partial(&key.file)
            {
                return None;
            }
            kind = self.types.root(&key, shape)?;
        }
        None
    }

    fn builtin(&self, ty: O::Type, name: &str) -> Option<Step<'p, O::Type>> {
        let property = self.types.oracle.property(ty, name)?;
        let is_value = property
            .value
            .is_some_and(|value| self.types.oracle.is_value(value));
        // An object the runtime makes for its own type (`anchors`, `layer`)
        // is described as read-only, and one written there whole is refused
        // or taken by the type that has it, not here.
        let is_whole = property.value.is_some() && !is_value;
        // Ljós's table describes a number as a value too, which is written
        // whole or not at all: `implicitWidth.x` writes no `implicitWidth`.
        let members = property.value.filter(|&value| {
            !(property.is_list || is_value && is_plain(self.types.oracle.name(value)))
        });
        Some(Step {
            to: members.map(|value| At::Typed(Kind::Builtin(value))),
            is_value: is_value && members.is_some(),
            is_list: property.is_list,
            is_shut: property.is_readonly && !property.is_list && !is_whole,
            declarer: None,
            end: self
                .types
                .oracle
                .property_type(ty, name)
                .map(|type_name| End {
                    of: Some(ty),
                    name: name.to_owned(),
                    type_name,
                    is_aliased: false,
                }),
        })
    }

    /// A property declared in the component of the key, on its root or on an
    /// object in it.
    fn declared_by(
        &self,
        key: &Key,
        name: &str,
        declaration: &Declaration,
        aliases: usize,
    ) -> Option<Step<'p, O::Type>> {
        if !declaration.is_alias() {
            let property = Property::declared(
                &declaration.type_name,
                declaration.is_list,
                declaration.is_readonly,
            );
            return Some(self.holding(
                &self.types.of(&key.file),
                name,
                &declaration.type_name,
                &property,
            ));
        }
        let end = || {
            let shape = self.types.project.shape(key)?;
            let (held, path) = self.types.of(&key.file).alias(shape, declaration)?;
            let path: Vec<&str> = path.iter().map(String::as_str).collect();
            self.along(At::Held(key.clone(), held), &path, aliases + 1)
        };
        let end = if aliases < ALIASES { end() } else { None };
        Some(alias(end, name, declaration.is_readonly))
    }

    /// A property declared with a type and no alias, in the file of `types`.
    /// What a `var` holds is not known.
    fn holding(
        &self,
        types: &Types<'_, O>,
        name: &str,
        type_name: &str,
        property: &Property<O::Type>,
    ) -> Step<'p, O::Type> {
        let value = types.value_type(type_name);
        let to = value.map(Kind::Builtin).or_else(|| {
            let parts: Vec<&str> = type_name.split('.').collect();
            type_name
                .contains(char::is_uppercase)
                .then(|| types.find(&parts))
                .flatten()
                .filter(|found| !matches!(found.origin, Origin::StandIn(_)))
                .map(|found| found.kind)
        });
        Step {
            to: to.filter(|_| !property.is_list).map(At::Typed),
            is_value: value.is_some() && !property.is_list,
            is_list: property.is_list,
            is_shut: property.is_readonly && !property.is_list,
            declarer: None,
            end: Some(End {
                of: None,
                name: name.to_owned(),
                type_name: if property.is_list {
                    format!("list<{type_name}>")
                } else {
                    type_name.to_owned()
                },
                is_aliased: false,
            }),
        }
    }
}

/// The step an alias is: what it leads to, which a `readonly` one keeps from
/// being written whatever it is. Nothing is said against one that leads to
/// something not known.
fn alias<'p, T>(end: Option<Step<'p, T>>, name: &str, is_readonly: bool) -> Step<'p, T> {
    let mut step = end.unwrap_or(Step {
        to: None,
        is_value: false,
        is_list: false,
        is_shut: false,
        declarer: None,
        end: None,
    });
    step.is_shut |= is_readonly && !step.is_list;
    step.declarer = None;
    let end = step.end.get_or_insert_with(|| End {
        of: None,
        name: name.to_owned(),
        type_name: "alias".to_owned(),
        is_aliased: true,
    });
    end.is_aliased = true;
    step
}

/// Whether what a property holds is known to have no members a file may
/// give. Ljós's table has a `var` where it does not say what a property
/// holds, so only a file's own is one, and Qt's `QVariant`.
fn has_no_members<T>(end: &End<T>) -> bool {
    match last(&end.type_name) {
        "var" | "variant" => end.of.is_none(),
        name => is_plain(name),
    }
}

fn last(type_name: &str) -> &str {
    type_name.rsplit('.').next().unwrap_or(type_name)
}

/// Whether `name` names a type of values without members a file may give one
/// by one, as a file, Ljós's table (`real`) or Qt's (`double`) writes it.
pub(crate) fn is_plain(name: &str) -> bool {
    matches!(
        name,
        "var"
            | "variant"
            | "QVariant"
            | "bool"
            | "int"
            | "real"
            | "double"
            | "float"
            | "qreal"
            | "string"
            | "QString"
            | "url"
            | "QUrl"
            | "date"
            | "QDateTime"
    )
}
