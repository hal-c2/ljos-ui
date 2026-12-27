//! Proc-macros for `ljos_engine`: `#[derive(LjosObject)]` and `#[ljos_impl]`.
//!
//! Generated code names everything through the engine crate: as
//! `::ljos_engine` in a crate that depends on it, and through the `ljos`
//! facade in one that depends on the facade alone, so an application
//! needs only `use ljos::prelude::*;` (see `engine_path`).
//!
//! # `#[derive(LjosObject)]`
//!
//! Container attributes, `#[ljos(...)]`:
//!
//! - `name = "Rectangle"`: the QML type name (default: the struct name);
//! - `module = "QtQuick"`: the exporting module, for the type dump;
//! - `extends = Item`: the base type. It must match the `#[ljos(base)]`
//!   field, which is how the base's part of the object is stored. A type
//!   QML can write by name (a `module` and not `uncreatable`) without a
//!   base field builds on `QtObject`, as every QML object does: the engine
//!   stores that part beside the struct (`object::with_implied_base`), so
//!   the type has `objectName` without a field for it;
//! - `default = "data"`: the default property;
//! - `attached = KeysAttached`: the type `Name.` attaches. Each it
//!   makes is an object of its own, so its struct says
//!   `#[ljos(base)] object: QtObject`, or another base;
//! - `uncreatable`: not creatable from QML. Otherwise the type must
//!   implement `Default`, which is how the engine creates it.
//! - `plain_object`: scripts see a plain object, not a QObject: it prints
//!   as `[object Object]`, as what Qt makes in script (an incubator) does.
//!   A group marked so is one Qt has a value for (`button.icon`): it is no
//!   `QtObject`, and has no `destroy()`.
//! - `block`: a functional block (ADR 0003): its own members are its
//!   contract, and the type dump marks it so that a block registry lists it.
//!   `category = "Media"` and `summary = "Plays one source"` (only with
//!   `block`) are what a palette shows of it.
//!
//! - `enums = path`: a `fn() -> Vec<(&'static str, Vec<(&'static str, i64)>)>`
//!   listing the type's enums (`Component.Ready`).
//! - `reset_inherited(baseline_offset = expr)`: how assigning `undefined`
//!   takes back a property the base declares and cannot take back itself
//!   (`expr` is a `ljos_engine::Reset`, as for a field's `reset = expr`).
//! - `object_inherited(reading = "AccelerometerReading")`: an object
//!   property the base declares holds that narrower class in this type and
//!   its subtypes (as a field's `object = "Name"` says of its own).
//! - `readonly_inherited(implicit_width, implicit_height)`: properties the
//!   base declares writable are read-only in this type and its subtypes
//!   (an item that works out its implicit size keeps it to itself);
//!   `writable_inherited(…)` makes them writable again further down.
//! - `unseal_base`: the base's `final` properties are not final in this
//!   type or its subtypes (a `Window` is a `Rectangle` only underneath).
//!
//! Field attributes: `base`, `notify` (adds `nameChanged`; `notify = "signal"`
//! where the change is reported by another name), `readonly`,
//! `required`, `constant`, `sealed` (no subtype may declare a member of
//! its name, QML's `final`), `group` (a grouped property; the field's type
//! derives `LjosObject` too; with a plain `reset` it is assigned and taken
//! back whole, `MetaBuilder::whole_group`), `lazy` (with `group`, on an `Option<Box<T>>`
//! field: the group is made on its first write, and until then reads give
//! `T::default()`, so an object that never sets the group pays for a
//! pointer and not for the group; `lazy = path` names a `fn() -> T` to
//! give instead, when two groups of a type start out differently; `unset = path`
//! names a `fn(&Self) -> &'static T` to read instead, when what an unset
//! group reads depends on the object, and a first write starts from a clone
//! of it), `list` (a QML `list<T>` property, on a
//! `LjosList` field), `fixed` (with `list`: a read-only list whose type
//! works out what is in it, which nothing is put in or taken out of,
//! `PropertyFlags::FIXED`), `append = path` (with `list`: a
//! `fn(&Cx, ObjectId) -> Result<(), EngineError>` every append goes
//! through), `insert = path` (with `append`: a
//! `fn(&Cx, ObjectId, ObjectId) -> Result<(), EngineError>` that puts an
//! item before another), `remove = path` (with `append`: a
//! `fn(&Cx, ObjectId) -> Result<(), EngineError>` that takes an item out
//! when a script shortens the list), `replaces` (with `append`: a script may
//! put an item in the place of another, which `insert` and `remove` do, or,
//! without an `insert`, appending it, taking the old one out and putting the
//! list in order again, `PropertyFlags::REPLACES`; a list with no `append`
//! always lets it), `nulls` (with `list` and no `append`: it keeps a `null` it is given,
//! where other lists leave it out, `PropertyFlags::NULLS`), `takes_any`
//! (with `append`: the hook is given objects of any type and puts those the
//! list does not hold elsewhere, `PropertyFlags::TAKES_ANY`), `placed` (with `list`: it lists the
//! objects whose visual parent the owner is, and a raw write of it takes no
//! other), `skip`, `rename = "name"`, `enumeration = "Name"` (on an `i32`
//! field: the property holds a key of that enum of the type, one of those
//! `enums` lists or an inherited one; QML may then give the key by name, and
//! what is neither a key's name nor a number is refused; `"Qt.Name"` is an
//! enum of the `Qt` namespace, which no type lists), `flags = "Name"` (as
//! `enumeration`, for a property that holds several keys at once: QML may
//! give them in one string, `"A|B"`), `reset` (assigning `undefined` takes
//! the property back to the value a new object has, and it counts as never
//! set) and `reset = expr` (it takes the property back as that
//! `ljos_engine::Reset` says: `reset = Reset::Follow(margins)`) and
//! `object = "Name"` (on a field that refers to one object: the QML type of
//! that object, which the Rust type of the field cannot say; no other object
//! is taken there, and whoever reads QML before the engine does knows from
//! it what may be written in the property, so that what is written in one of
//! `object = "Component"` is a template made later) and `holds = "Name"` (on
//! a field that takes any object: the QML type a description of the type
//! says it holds, where the engine takes other objects too, as a control's
//! part that a style gives as a `Component` and the control makes; on a
//! `list`, which every one says it on, the type of its entries, as
//! `"Module.Name"` when it is not of the module of the type that has the
//! list: the engine lets no object of another type in, one called the same
//! in another module included, `holds = "QtObject"` being any. A build for
//! the web does not look, and takes what it is given) and
//! `write = path` (the field's setter, as in Qt: every write goes through
//! it before it is stored. It is a `fn(&self, T) -> Option<T>`, `T` the
//! field's type, or `fn(cx: &Cx, T) -> Option<T>` when it has more to do
//! than look at the struct; the signature picks the form. It gets the
//! value already converted, and returns `Some` with the value to store,
//! the one given or a corrected one, or `None` to refuse the write. It runs
//! for every write, one of the value already held included; nothing hears
//! of a write that leaves the value as it was, nor of one it refuses. The
//! `Cx` form runs with nothing borrowed: it reads the object through `cx`
//! and may write its other properties, which go through their own setters
//! and are heard before the write that ran it returns. A write of its own
//! property from inside it is refused with
//! `EngineError::WriteInOwnSetter`; the value it returns is what is stored.
//! What it reads is not tracked, so a binding of the property does not come
//! to depend on it, and a binding of the property runs as it is put on
//! and on every change though nothing reads the property, so the setter
//! sees each value. QML assignments, bindings, animation steps and
//! `Engine::write_by_name`/`Engine::set` all go through it; `undefined`
//! taking the property back does not. `Self::name` names a method of the
//! struct) and `given = path` (a `fn(cx: &Cx, PropIndex)` told each time
//! an author gives the property a value, a binding or an override, once it
//! is in place; what bindings, animations and layouts write as they run is
//! not told. A type that follows what few of its objects set follows just
//! those) and `change = path` (the same kind of `fn`, told each time the
//! property changes however it does, a binding's change before the binding
//! has run again: what follows the property on many objects keeps a mark
//! for each instead of an effect). Field names are exposed in camelCase unless renamed.
//!
//! For each property field the derive adds a typed handle,
//! `pub const FIELD_NAME: Prop<FieldType>`, to the struct's inherent impl.
//!
//! # `#[ljos_impl]`
//!
//! On an inherent impl block:
//!
//! - `#[ljos(signal)] fn pressed(x: f64, y: f64);` declares a signal (the
//!   declaration has no body and is removed) and generates
//!   `emit_pressed(cx, x, y)`. A parameter written `_` has no name: a
//!   handler that does not declare its parameters is given the named ones
//!   only, as Qt gives a handler only those its signal names;
//! - `#[ljos(invokable)]` exposes a method to QML and JS.
//!   `#[ljos(invokable, reads_only)]` says it only looks something up:
//!   calling it once more changes nothing a program can tell. So it writes
//!   no property, emits no signal, warns of nothing and calls no script.
//!   Code compiled ahead of time then goes on with what the call gives,
//!   where after any other native call it cannot know what was done. Such a
//!   method takes `&self`, a `&Cx` or neither, never `&mut self`;
//! - `#[ljos(on_complete)]` marks the completion hook;
//! - `#[ljos(on_create)]` marks the creation hook: it runs as the object is
//!   made, before anything is written in it, and is for what bindings find
//!   there from the start (an object the type owns). A type built on
//!   another with such a hook runs its own instead, if it has one.
//!
//! Exposed methods take `&self`, `&mut self`, a `cx: &Cx` first parameter
//! or none of these, never both a receiver and a `Cx` (see
//! `ljos_engine::Cx`).
//! All take `name = "..."` to override the camelCase name.
//!
//! # `#[ljos_singleton]`
//!
//! On a struct that derives `LjosObject`: the type is a singleton, one
//! object per engine, made when a script first reads its name. It is
//! registered with `Engine::register_singleton` (made with `Default`)
//! or `Engine::register_singleton_with` (made by a closure, for one that
//! is handed what it depends on). `scope = "engine"` says the same;
//! `scope = "window"` makes it one object for each root the host makes,
//! read by everything under that root and destroyed with it
//! (`Engine::singleton_in`, ARCHITECTURE.md §6.4).

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{
    Attribute, Data, DeriveInput, Error, Ident, ItemImpl, LitStr, Result, parse_macro_input,
};

mod derive;
mod ljos_impl;
mod web;

use derive::derive;
use ljos_impl::ljos_impl_parts;

#[proc_macro_derive(LjosObject, attributes(ljos, qml))]
pub fn derive_ljos_object(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    derive(&input)
        .and_then(|native| web::beside(native, |w| web::derive(&input, w)))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

#[proc_macro_attribute]
pub fn ljos_singleton(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item2: TokenStream2 = item.clone().into();
    let input = parse_macro_input!(item as DeriveInput);
    singleton(attr.into(), &input)
        .map(|imp| quote!(#item2 #imp))
        .unwrap_or_else(|e| {
            // The struct stays, so one mistake is one error.
            let e = e.into_compile_error();
            quote!(#item2 #e)
        })
        .into()
}

fn singleton(attr: TokenStream2, input: &DeriveInput) -> Result<TokenStream2> {
    struct Scope(Option<LitStr>);
    impl Parse for Scope {
        fn parse(input: ParseStream) -> Result<Self> {
            if input.is_empty() {
                return Ok(Scope(None));
            }
            let key: Ident = input.parse()?;
            if key != "scope" {
                return Err(Error::new(
                    key.span(),
                    "#[ljos_singleton] takes only `scope = \"engine\"` or `scope = \"window\"`",
                ));
            }
            input.parse::<syn::Token![=]>()?;
            let value: LitStr = input.parse()?;
            if !input.is_empty() {
                return Err(input.error("unexpected tokens after the scope"));
            }
            Ok(Scope(Some(value)))
        }
    }
    if !matches!(input.data, Data::Struct(_)) {
        return Err(Error::new(
            input.ident.span(),
            "#[ljos_singleton] goes on a struct that derives LjosObject",
        ));
    }
    let Scope(scope) = syn::parse2(attr)?;
    let which = match scope.as_ref().map(LitStr::value).as_deref() {
        None | Some("engine") => quote!(Engine),
        Some("window") => quote!(Window),
        Some(other) => {
            return Err(Error::new(
                scope.span(),
                format!("unknown singleton scope \"{other}\": expected \"engine\" or \"window\""),
            ));
        }
    };
    let name = &input.ident;
    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();
    let e = engine_path();
    let native = quote! {
        impl #impl_generics #e::LjosSingleton for #name #ty_generics #where_clause {
            const SCOPE: #e::SingletonScope = #e::SingletonScope::#which;
        }
    };
    web::beside(native, |w| Ok(web::singleton(name, &which, w)))
}

#[proc_macro_attribute]
pub fn ljos_impl(attr: TokenStream, item: TokenStream) -> TokenStream {
    if !attr.is_empty() {
        return Error::new(Span::call_site(), "#[ljos_impl] takes no arguments")
            .into_compile_error()
            .into();
    }
    let item = parse_macro_input!(item as ItemImpl);
    let original = item.clone();
    ljos_impl_parts(item)
        .and_then(|(kept, native)| {
            let generated = web::beside(native, |w| web::ljos_impl(original, w))?;
            Ok(quote!(#kept #generated))
        })
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

// rename-qml: keep-start
// The names the macros had before the rename (scripts/rename-qml.py), kept
// for one release so crates that depend on Ljós build while they move. A
// proc macro has to sit at its crate's root, so these are here, not in a
// module of old names.

/// Deprecated: renamed to `#[derive(LjosObject)]`.
#[doc(hidden)]
#[proc_macro_derive(QmlObject, attributes(ljos, qml))]
pub fn derive_qml_object(input: TokenStream) -> TokenStream {
    derive_ljos_object(input)
}

/// Deprecated: renamed to `#[ljos_singleton]`.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn qml_singleton(attr: TokenStream, item: TokenStream) -> TokenStream {
    ljos_singleton(attr, item)
}

/// Deprecated: renamed to `#[ljos_impl]`.
#[doc(hidden)]
#[proc_macro_attribute]
pub fn qml_impl(attr: TokenStream, item: TokenStream) -> TokenStream {
    ljos_impl(attr, item)
}
// rename-qml: keep-end

/// The path generated code names the engine crate by, as the crate
/// being compiled reaches it: `::ljos_engine` when it depends on the
/// engine directly (or is the engine, which names itself so), else the
/// engine through the `ljos` facade, under whatever name the crate gave
/// that dependency. An application written against the facade alone
/// needs no line of its own for the generated paths to resolve.
///
/// Dependencies and dev-dependencies are read alike, so a facade crate
/// that takes `ljos_engine` as a dev-dependency only gets the direct
/// path in its library too and must depend on the engine there as well.
fn engine_path() -> TokenStream2 {
    use proc_macro_crate::{FoundCrate, crate_name};
    match (crate_name("ljos_engine"), crate_name("ljos")) {
        (Ok(FoundCrate::Name(n)), _) => {
            let n = Ident::new(&n, Span::call_site());
            quote!(::#n)
        }
        // The facade's own library has the engine as a dependency of
        // its own; only its tests and examples see `ljos` by name.
        (Err(_), Ok(FoundCrate::Name(n))) => {
            let n = Ident::new(&n, Span::call_site());
            quote!(::#n::ljos_engine)
        }
        _ => quote!(::ljos_engine),
    }
}

/// `snake_case` to `camelCase`. Leading underscores are kept.
fn camel(s: &str) -> String {
    let lead = s.len() - s.trim_start_matches('_').len();
    let mut out = String::from(&s[..lead]);
    let mut upper = false;
    for c in s[lead..].chars() {
        if c == '_' {
            upper = true;
        } else if upper {
            out.extend(c.to_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

// rename-qml: keep-start
/// `#[ljos(...)]`, or the `#[qml(...)]` it was called until the rename
/// (scripts/rename-qml.py), which is read the same for one release.
// rename-qml: keep-end
fn is_ljos_attr(a: &Attribute) -> bool {
    a.path().is_ident("ljos") || a.path().is_ident("qml")
}

#[cfg(test)]
mod tests {
    use super::camel;
    use super::ljos_impl::ljos_impl_parts;

    #[test]
    fn camel_case() {
        assert_eq!(camel("implicit_width"), "implicitWidth");
        assert_eq!(camel("x"), "x");
        assert_eq!(camel("_private_thing"), "_privateThing");
        assert_eq!(camel("double__click"), "doubleClick");
        assert_eq!(camel("already"), "already");
    }

    #[test]
    fn reads_only_is_for_an_invokable_that_changes_nothing() {
        let refused = |item| {
            let said = ljos_impl_parts(item).map(|_| ());
            said.expect_err("refused").to_string()
        };
        let signal = refused(syn::parse_quote! {
            impl T {
                #[ljos(signal, reads_only)]
                fn moved();
            }
        });
        assert_eq!(signal, "only an invokable is `reads_only`");
        let changes = refused(syn::parse_quote! {
            impl T {
                #[ljos(invokable, reads_only)]
                fn count(&mut self) -> i32 { 1 }
            }
        });
        assert_eq!(changes, "a `reads_only` method cannot take `&mut self`");
    }
}
