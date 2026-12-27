//! `#[derive(LjosObject)]`: a Rust struct as a QML type.

use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::spanned::Spanned;
use syn::{Attribute, Data, DeriveInput, Error, Fields, Ident, LitStr, Result, Type};

use crate::{camel, engine_path, is_ljos_attr};

#[derive(Default)]
pub(crate) struct ContainerAttrs {
    pub(crate) name: Option<String>,
    pub(crate) module: Option<String>,
    pub(crate) extends: Option<Type>,
    pub(crate) default: Option<String>,
    pub(crate) attached: Option<Type>,
    pub(crate) uncreatable: bool,
    pub(crate) plain_object: bool,
    /// `block`: a functional block; `category` and `summary` are what a
    /// palette shows of it.
    pub(crate) block: bool,
    pub(crate) category: Option<String>,
    pub(crate) summary: Option<String>,
    pub(crate) enums: Option<syn::Path>,
    /// (camelCase name, the `Reset`) for properties of the base.
    pub(crate) reset_inherited: Vec<(String, syn::Expr)>,
    /// (camelCase name, the class) for object properties of the base that
    /// hold a narrower class here.
    pub(crate) object_inherited: Vec<(String, String)>,
    /// `unseal_base`: the base's `final` members are not final here.
    pub(crate) unseal_base: bool,
    /// (camelCase name, read-only) for properties of the base that are
    /// read-only here (`readonly_inherited`) or writable again
    /// (`writable_inherited`).
    pub(crate) readonly_inherited: Vec<(String, bool)>,
}

#[derive(Default)]
pub(crate) struct FieldAttrs {
    pub(crate) base: bool,
    pub(crate) notify: bool,
    /// The change signal's name, where it is not the property's.
    pub(crate) signal: Option<String>,
    pub(crate) readonly: bool,
    pub(crate) required: bool,
    pub(crate) constant: bool,
    /// No subtype may declare a member of the field's name (QML's
    /// `final`).
    pub(crate) sealed: bool,
    /// With `list`: only objects whose visual parent the owner is.
    pub(crate) placed: bool,
    /// With `append`: a script may replace an entry.
    pub(crate) replaces: bool,
    /// With `list`: it holds a `null` it is given.
    pub(crate) nulls: bool,
    /// With `append`: the hook is given objects the list does not hold too.
    pub(crate) takes_any: bool,
    pub(crate) group: bool,
    /// With `group`: an `Option<Box<T>>` made on the first write.
    pub(crate) lazy: bool,
    /// `lazy = path`: what an unset lazy group is.
    pub(crate) lazy_default: Option<syn::Path>,
    /// `unset = path`: what an unset lazy group of this object reads, when
    /// that depends on the object.
    pub(crate) unset: Option<syn::Path>,
    pub(crate) list: bool,
    /// With `list`: only the type itself says what is in it.
    pub(crate) fixed: bool,
    pub(crate) append: Option<syn::Path>,
    pub(crate) insert: Option<syn::Path>,
    pub(crate) remove: Option<syn::Path>,
    pub(crate) skip: bool,
    pub(crate) rename: Option<String>,
    pub(crate) enumeration: Option<String>,
    /// With `enumeration`: it was written `flags = "Name"`.
    pub(crate) flags: bool,
    /// `reset` or `reset = expr`: what `undefined` does to the property.
    pub(crate) reset: Option<Option<syn::Expr>>,
    /// `object = "Name"`: the QML type of the object the field refers to.
    pub(crate) object: Option<String>,
    /// `holds = "Name"`: the QML type a description says the field holds,
    /// `Module.Name` when it is another module's.
    pub(crate) holds: Option<String>,
    /// `write = path`: what every write goes through before it is stored.
    pub(crate) write: Option<syn::Path>,
    /// `not_nan`: a NaN written is ignored, and every other value goes
    /// through as it would with no filter.
    pub(crate) not_nan: bool,
    /// `given = path`: told when the property is given a value, a binding
    /// or an override.
    pub(crate) given: Option<syn::Path>,
    /// `change = path`: told when the property changes, however it does.
    pub(crate) change: Option<syn::Path>,
}

pub(crate) fn container_attrs(attrs: &[Attribute]) -> Result<ContainerAttrs> {
    let mut c = ContainerAttrs::default();
    for a in attrs.iter().filter(|a| is_ljos_attr(a)) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("name") {
                c.name = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("module") {
                c.module = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("extends") {
                c.extends = Some(m.value()?.parse::<Type>()?);
            } else if m.path.is_ident("default") {
                c.default = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("attached") {
                c.attached = Some(m.value()?.parse::<Type>()?);
            } else if m.path.is_ident("uncreatable") {
                c.uncreatable = true;
            } else if m.path.is_ident("unseal_base") {
                c.unseal_base = true;
            } else if m.path.is_ident("plain_object") {
                c.plain_object = true;
            } else if m.path.is_ident("block") {
                c.block = true;
            } else if m.path.is_ident("category") {
                c.category = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("summary") {
                c.summary = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("enums") {
                c.enums = Some(m.value()?.parse::<syn::Path>()?);
            } else if m.path.is_ident("reset_inherited") {
                m.parse_nested_meta(|n| {
                    let field = n.path.require_ident()?.to_string();
                    let reset = n.value()?.parse::<syn::Expr>()?;
                    c.reset_inherited.push((camel(&field), reset));
                    Ok(())
                })?;
            } else if m.path.is_ident("readonly_inherited")
                || m.path.is_ident("writable_inherited")
            {
                let readonly = m.path.is_ident("readonly_inherited");
                m.parse_nested_meta(|n| {
                    let field = n.path.require_ident()?.to_string();
                    c.readonly_inherited.push((camel(&field), readonly));
                    Ok(())
                })?;
            } else if m.path.is_ident("object_inherited") {
                m.parse_nested_meta(|n| {
                    let field = n.path.require_ident()?.to_string();
                    let class = n.value()?.parse::<LitStr>()?.value();
                    c.object_inherited.push((camel(&field), class));
                    Ok(())
                })?;
            } else {
                return Err(m.error(
                    "expected one of: name, module, extends, default, attached, uncreatable, plain_object, block, category, summary, enums, reset_inherited, object_inherited, readonly_inherited, writable_inherited, unseal_base",
                ));
            }
            Ok(())
        })?;
        if !c.block && (c.category.is_some() || c.summary.is_some()) {
            return Err(Error::new(
                a.span(),
                "`category` and `summary` describe a block: add `block`",
            ));
        }
    }
    Ok(c)
}

/// `path` with a leading `Self` spelled as `ty`: the accessors are items
/// nested in a function, where `Self` does not reach.
pub(crate) fn self_to(path: &syn::Path, ty: &Ident) -> TokenStream2 {
    let mut segments = path.segments.iter();
    match segments.next() {
        Some(first) if first.ident == "Self" && path.leading_colon.is_none() => {
            let rest = segments.collect::<Vec<_>>();
            quote!(<#ty> #(:: #rest)*)
        }
        _ => quote!(#path),
    }
}

pub(crate) fn field_attrs(attrs: &[Attribute]) -> Result<FieldAttrs> {
    let mut f = FieldAttrs::default();
    for a in attrs.iter().filter(|a| is_ljos_attr(a)) {
        a.parse_nested_meta(|m| {
            let p = &m.path;
            if p.is_ident("base") {
                f.base = true;
            } else if p.is_ident("notify") {
                f.notify = true;
                if m.input.peek(syn::Token![=]) {
                    f.signal = Some(m.value()?.parse::<LitStr>()?.value());
                }
            } else if p.is_ident("readonly") {
                f.readonly = true;
            } else if p.is_ident("required") {
                f.required = true;
            } else if p.is_ident("constant") {
                f.constant = true;
            } else if p.is_ident("sealed") {
                f.sealed = true;
            } else if p.is_ident("placed") {
                f.placed = true;
            } else if p.is_ident("replaces") {
                f.replaces = true;
            } else if p.is_ident("nulls") {
                f.nulls = true;
            } else if p.is_ident("takes_any") {
                f.takes_any = true;
            } else if p.is_ident("group") {
                f.group = true;
            } else if p.is_ident("lazy") {
                f.lazy = true;
                if m.input.peek(syn::Token![=]) {
                    f.lazy_default = Some(m.value()?.parse::<syn::Path>()?);
                }
            } else if p.is_ident("unset") {
                f.unset = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("list") {
                f.list = true;
            } else if p.is_ident("fixed") {
                f.fixed = true;
            } else if p.is_ident("append") {
                f.append = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("insert") {
                f.insert = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("remove") {
                f.remove = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("skip") {
                f.skip = true;
            } else if p.is_ident("rename") {
                f.rename = Some(m.value()?.parse::<LitStr>()?.value());
            } else if p.is_ident("enumeration") || p.is_ident("flags") {
                if f.enumeration.is_some() {
                    return Err(m.error("a property holds one enum: `enumeration` or `flags`"));
                }
                f.flags = p.is_ident("flags");
                f.enumeration = Some(m.value()?.parse::<LitStr>()?.value());
            } else if p.is_ident("object") {
                f.object = Some(m.value()?.parse::<LitStr>()?.value());
            } else if p.is_ident("holds") {
                f.holds = Some(m.value()?.parse::<LitStr>()?.value());
            } else if p.is_ident("write") {
                f.write = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("not_nan") {
                f.not_nan = true;
            } else if p.is_ident("given") {
                f.given = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("change") {
                f.change = Some(m.value()?.parse::<syn::Path>()?);
            } else if p.is_ident("reset") {
                f.reset = Some(if m.input.peek(syn::Token![=]) {
                    Some(m.value()?.parse::<syn::Expr>()?)
                } else {
                    None
                });
            } else {
                return Err(m.error(
                    "expected one of: base, notify, readonly, required, constant, sealed, group, lazy, unset, list, fixed, placed, append, insert, remove, replaces, nulls, takes_any, skip, rename, enumeration, flags, reset, object, holds, write, not_nan, given, change",
                ));
            }
            Ok(())
        })?;
    }
    Ok(f)
}

/// `T` of `Option<Box<T>>`.
pub(crate) fn boxed_inner(t: &Type) -> Option<Type> {
    fn only_arg(t: &Type, outer: &str) -> Option<Type> {
        let Type::Path(tp) = t else { return None };
        let seg = tp.path.segments.last()?;
        if seg.ident != outer {
            return None;
        }
        let syn::PathArguments::AngleBracketed(args) = &seg.arguments else {
            return None;
        };
        match args.args.first()? {
            syn::GenericArgument::Type(inner) if args.args.len() == 1 => Some(inner.clone()),
            _ => None,
        }
    }
    only_arg(&only_arg(t, "Option")?, "Box")
}

fn type_key(t: &Type) -> String {
    quote!(#t).to_string()
}

pub(crate) fn derive(input: &DeriveInput) -> Result<TokenStream2> {
    if !input.generics.params.is_empty() || input.generics.where_clause.is_some() {
        return Err(Error::new(
            input.generics.span(),
            "#[derive(LjosObject)] does not support generic types",
        ));
    }
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(
            input.ident.span(),
            "#[derive(LjosObject)] needs a struct with named fields",
        ));
    };
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new(
            input.ident.span(),
            "#[derive(LjosObject)] needs a struct with named fields",
        ));
    };
    let c = container_attrs(&input.attrs)?;
    let ty = &input.ident;
    let e = engine_path();
    let p = quote!(#e::__private);
    let qml_name = c.name.clone().unwrap_or_else(|| ty.to_string());

    // The base comes first in every table, so find it before numbering.
    let mut base: Option<(Ident, Type)> = None;
    for field in &fields.named {
        let a = field_attrs(&field.attrs)?;
        if !a.base || a.skip {
            continue;
        }
        let ident = field.ident.clone().expect("named field");
        if base.is_some() {
            return Err(Error::new(ident.span(), "only one #[ljos(base)] field"));
        }
        if a.group || a.notify || a.readonly || a.rename.is_some() {
            return Err(Error::new(
                ident.span(),
                "#[ljos(base)] takes no other attributes",
            ));
        }
        base = Some((ident, field.ty.clone()));
    }
    // A group's struct is not an object the engine stores, and nothing here
    // tells it from an attached type's, so only a type QML makes by name has
    // the implied base; an attached type names its own.
    let implied_base = base.is_none()
        && c.extends.is_none()
        && c.module.is_some()
        && !c.uncreatable
        && qml_name != "QtObject";
    let base_count = match &base {
        Some((_, b)) => quote!(<#b as #e::LjosType>::PROPERTY_COUNT),
        None if implied_base => quote!(<#e::QtObject as #e::LjosType>::PROPERTY_COUNT),
        None => quote!(0u32),
    };

    let mut builder = Vec::new();
    let mut accessors = Vec::new();
    let mut consts = Vec::new();
    // Property count of everything declared so far, as a const expression.
    let mut count: Vec<TokenStream2> = Vec::new();

    for field in &fields.named {
        let a = field_attrs(&field.attrs)?;
        let ident = field.ident.clone().expect("named field");
        let fty = &field.ty;
        if a.skip || a.base {
            continue;
        }
        let name = a
            .rename
            .clone()
            .unwrap_or_else(|| camel(&ident.to_string()));
        let mut flags = Vec::new();
        if a.readonly {
            flags.push(quote!(#e::PropertyFlags::READONLY));
        }
        if a.required {
            flags.push(quote!(#e::PropertyFlags::REQUIRED));
        }
        if a.constant {
            flags.push(quote!(#e::PropertyFlags::CONSTANT));
        }
        if a.sealed {
            flags.push(quote!(#e::PropertyFlags::SEALED));
        }
        if a.list {
            flags.push(quote!(#e::PropertyFlags::LIST));
        }
        if a.fixed {
            if !a.list || a.append.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "`fixed` is for a `list` nobody appends to",
                ));
            }
            flags.push(quote!(#e::PropertyFlags::READONLY.union(#e::PropertyFlags::FIXED)));
        }
        if a.placed {
            if !a.list {
                return Err(Error::new(
                    ident.span(),
                    "`placed` needs `list`: it says what the list holds",
                ));
            }
            flags.push(quote!(#e::PropertyFlags::PLACED));
        }
        if a.replaces {
            if a.append.is_none() {
                return Err(Error::new(
                    ident.span(),
                    "`replaces` needs `append`: a list without an append hook has its entries replaced as it is",
                ));
            }
            flags.push(quote!(#e::PropertyFlags::REPLACES));
        }
        if a.nulls {
            if !a.list || a.append.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "`nulls` is for a `list` without an append hook, which would be given an object that is none",
                ));
            }
            flags.push(quote!(#e::PropertyFlags::NULLS));
        }
        if a.takes_any {
            if a.append.is_none() {
                return Err(Error::new(
                    ident.span(),
                    "`takes_any` needs `append`: it puts what the list does not hold elsewhere",
                ));
            }
            flags.push(quote!(#e::PropertyFlags::TAKES_ANY));
        }
        if a.list && a.holds.is_none() {
            return Err(Error::new(
                ident.span(),
                "`list` needs `holds = \"Type\"`: the QML type of its entries, `QtObject` for any object",
            ));
        }
        if a.append.is_some() && !a.list {
            return Err(Error::new(
                ident.span(),
                "`append` needs `list`: only a list property has appends",
            ));
        }
        if a.insert.is_some() && a.append.is_none() {
            return Err(Error::new(
                ident.span(),
                "`insert` needs `append`: a list without an append hook is inserted into as it is",
            ));
        }
        if a.remove.is_some() && a.append.is_none() {
            return Err(Error::new(
                ident.span(),
                "`remove` needs `append`: a list without an append hook is taken from as it is",
            ));
        }
        let flags = quote!(#e::PropertyFlags::empty() #(.union(#flags))*);
        let index = quote!(#base_count #(+ #count)*);

        if a.lazy && !a.group {
            return Err(Error::new(ident.span(), "`lazy` is for a `group`"));
        }
        if a.unset.is_some() && !a.lazy {
            return Err(Error::new(ident.span(), "`unset` is for a `lazy` group"));
        }
        if a.unset.is_some() && a.lazy_default.is_some() {
            return Err(Error::new(
                ident.span(),
                "`unset` says what an unset group is; drop `lazy = path`",
            ));
        }
        if a.group {
            if a.enumeration.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "a group holds no enum; put `enumeration` on the group type's field",
                ));
            }
            if a.notify {
                return Err(Error::new(
                    ident.span(),
                    "a group has no change signal; put `notify` on the group type's fields",
                ));
            }
            if matches!(a.reset, Some(Some(_))) {
                return Err(Error::new(
                    ident.span(),
                    "a group is taken back whole by a plain `reset`; put `reset = expr` on the group type's fields",
                ));
            }
            if a.write.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "a group is not written whole; put `write` on the group type's fields",
                ));
            }
            if a.given.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "a group is not given whole; put `given` on the group type's fields",
                ));
            }
            if a.change.is_some() {
                return Err(Error::new(
                    ident.span(),
                    "a group does not change whole; put `change` on the group type's fields",
                ));
            }
            let get = format_ident!("__qml_group_{}", ident);
            let get_mut = format_ident!("__qml_group_mut_{}", ident);
            let fty = if a.lazy {
                let inner = boxed_inner(fty).ok_or_else(|| {
                    Error::new(fty.span(), "a `lazy` group is an `Option<Box<T>>` field")
                })?;
                let unset = match &a.lazy_default {
                    Some(path) => self_to(path, ty),
                    None => quote!(<#inner as ::core::default::Default>::default),
                };
                if let Some(path) = &a.unset {
                    let by = self_to(path, ty);
                    // A first write starts from what the group read.
                    accessors.push(quote! {
                        fn #get(o: &dyn #e::LjosObject) -> &dyn #e::LjosObject {
                            let this = #p::downcast::<#ty>(o);
                            match &this.#ident {
                                ::core::option::Option::Some(g) => &**g,
                                ::core::option::Option::None => #by(this),
                            }
                        }
                        fn #get_mut(o: &mut dyn #e::LjosObject) -> &mut dyn #e::LjosObject {
                            let this = #p::downcast_mut::<#ty>(o);
                            if this.#ident.is_none() {
                                let first = ::core::clone::Clone::clone(#by(&*this));
                                this.#ident = ::core::option::Option::Some(#p::Box::new(first));
                            }
                            match &mut this.#ident {
                                ::core::option::Option::Some(g) => &mut **g,
                                ::core::option::Option::None => ::core::unreachable!(),
                            }
                        }
                    });
                } else {
                    accessors.push(quote! {
                        fn #get(o: &dyn #e::LjosObject) -> &dyn #e::LjosObject {
                            static UNSET: #p::OnceLock<#inner> = #p::OnceLock::new();
                            match &#p::downcast::<#ty>(o).#ident {
                                ::core::option::Option::Some(g) => &**g,
                                ::core::option::Option::None => UNSET.get_or_init(#unset),
                            }
                        }
                        fn #get_mut(o: &mut dyn #e::LjosObject) -> &mut dyn #e::LjosObject {
                            &mut **#p::downcast_mut::<#ty>(o).#ident.get_or_insert_with(
                                || #p::Box::new(#unset()),
                            )
                        }
                    });
                }
                inner
            } else {
                accessors.push(quote! {
                    fn #get(o: &dyn #e::LjosObject) -> &dyn #e::LjosObject {
                        &#p::downcast::<#ty>(o).#ident
                    }
                    fn #get_mut(o: &mut dyn #e::LjosObject) -> &mut dyn #e::LjosObject {
                        &mut #p::downcast_mut::<#ty>(o).#ident
                    }
                });
                fty.clone()
            };
            let fty = &fty;
            builder.push(quote! {
                .group(#name, <#fty as #e::LjosType>::static_meta(), #flags, #get, #get_mut)
            });
            if a.reset.is_some() {
                builder.push(quote!(.whole_group(#name)));
            }
            let cname = format_ident!(
                "{}",
                ident.to_string().trim_start_matches('_').to_uppercase()
            );
            let doc = format!(
                "The `{name}` group; each member follows it, at its index in the group plus one."
            );
            consts.push(quote! {
                #[doc = #doc]
                pub const #cname: #e::Prop<#fty> =
                    #e::Prop::new(#index, <#ty as #e::LjosType>::static_meta);
            });
            count.push(quote!((1 + <#fty as #e::LjosType>::PROPERTY_COUNT)));
            continue;
        }

        let get = format_ident!("__qml_get_{}", ident);
        let set = format_ident!("__qml_set_{}", ident);
        let notify = a.notify;
        // An enum's number reads as Qt's does: unsigned unless a key is
        // negative. Reads are many, so the enum is asked once, and only
        // when the number is negative.
        let read = if let Some(enumeration) = a.enumeration.as_ref().filter(|_| !a.flags) {
            quote! {{
                static SIGNED: #p::OnceLock<bool> = #p::OnceLock::new();
                let n: i32 = #p::downcast::<#ty>(o).#ident;
                #e::Value::of_enum_field(
                    n,
                    n >= 0
                        || *SIGNED.get_or_init(|| {
                            <#ty as #e::LjosType>::static_meta().enum_signed(#enumeration)
                        }),
                )
            }}
        } else {
            quote!(#e::LjosValue::to_value(&#p::downcast::<#ty>(o).#ident))
        };
        accessors.push(quote! {
            fn #get(o: &dyn #e::LjosObject) -> #e::Value {
                #read
            }
            fn #set(
                o: &mut dyn #e::LjosObject,
                v: &#e::Value,
            ) -> #p::Result<(), #e::ConvertError> {
                #p::downcast_mut::<#ty>(o).#ident = <#fty as #e::LjosValue>::from_value(v)?;
                #p::Result::Ok(())
            }
        });
        let tag = match &a.enumeration {
            Some(enumeration) => {
                if a.list {
                    return Err(Error::new(
                        ident.span(),
                        "`enumeration` is for a field that holds one number, not a list",
                    ));
                }
                // The field keeps the number: the engine has turned a key's
                // name into it before the setter runs.
                if a.flags {
                    quote!(#e::TypeTag::Flags(#e::Atom::intern(#enumeration)))
                } else {
                    quote!(#e::TypeTag::Enum(#e::Atom::intern(#enumeration)))
                }
            }
            // A field that refers to an object has no Rust type for what
            // the object is, so the attribute says it: the engine then takes
            // no other object there, and a table of types knows what is
            // under the property (and that a `Component` is a template).
            None => match &a.object {
                Some(_) if a.list => {
                    return Err(Error::new(
                        ident.span(),
                        "`object` is for a field that refers to one object, not a list",
                    ));
                }
                Some(object) => {
                    quote!(#e::TypeTag::Object(#p::Option::Some(#e::Atom::intern(#object))))
                }
                None => quote!(<#fty as #e::LjosValue>::type_tag()),
            },
        };
        builder.push(quote! {
            .field(#name, #tag, #flags, #notify, #get, #set)
        });
        if let Some(signal) = &a.signal {
            builder.push(quote!(.change_signal(#signal)));
        }
        if let Some(append) = &a.append {
            builder.push(quote!(.list_append(#append)));
        }
        if let Some(insert) = &a.insert {
            builder.push(quote!(.list_insert(#insert)));
        }
        if let Some(remove) = &a.remove {
            builder.push(quote!(.list_remove(#remove)));
        }
        if let Some(holds) = &a.holds {
            builder.push(quote!(.holds(#holds)));
        }
        if a.not_nan {
            builder.push(quote!(.write(#e::WriteFilter::NotNaN)));
        }
        if let Some(path) = &a.write {
            if a.list {
                return Err(Error::new(
                    ident.span(),
                    "`write` is for a field that holds a value; a list's appends go through `append`",
                ));
            }
            let write = format_ident!("__qml_write_{}", ident);
            let write_cx = format_ident!("__qml_write_cx_{}", ident);
            let path = self_to(path, ty);
            // Both forms are generated; the method's signature picks one.
            accessors.push(quote! {
                fn #write(
                    o: &dyn #e::LjosObject,
                    v: &#e::Value,
                ) -> #p::Result<#p::Option<#e::Value>, #e::ConvertError> {
                    let wanted = <#fty as #e::LjosValue>::from_value(v)?;
                    let kept: #p::Option<#fty> = #p::WriteFn::<#ty, #fty, _>::on_native(
                        &#path,
                        #p::downcast::<#ty>(o),
                        wanted,
                    );
                    #p::Result::Ok(kept.map(|k| #e::LjosValue::to_value(&k)))
                }
                fn #write_cx(
                    cx: &#e::Cx<'_>,
                    v: &#e::Value,
                ) -> #p::Result<#p::Option<#e::Value>, #e::ConvertError> {
                    let wanted = <#fty as #e::LjosValue>::from_value(v)?;
                    let kept: #p::Option<#fty> =
                        #p::WriteFn::<#ty, #fty, _>::on_cx(&#path, cx, wanted);
                    #p::Result::Ok(kept.map(|k| #e::LjosValue::to_value(&k)))
                }
            });
            builder.push(
                quote!(.write(#p::WriteFn::<#ty, #fty, _>::filter(&#path, #write, #write_cx))),
            );
        }
        if let Some(path) = &a.given {
            let path = self_to(path, ty);
            builder.push(quote!(.given(#path)));
        }
        if let Some(path) = &a.change {
            let path = self_to(path, ty);
            builder.push(quote!(.change(#path)));
        }
        match &a.reset {
            Some(Some(reset)) => builder.push(quote!(.reset(#reset))),
            Some(None) => builder.push(quote!(.reset(#e::Reset::Default))),
            None => {}
        }
        if a.list {
            // The engine appends to the field where it is, so that adding
            // a child does not cost more the more children there are.
            let list = format_ident!("__qml_list_{}", ident);
            accessors.push(quote! {
                fn #list(o: &mut dyn #e::LjosObject) -> &mut #e::LjosList {
                    &mut #p::downcast_mut::<#ty>(o).#ident
                }
            });
            builder.push(quote!(.list_field(#list)));
        }
        let cname = format_ident!(
            "{}",
            ident.to_string().trim_start_matches('_').to_uppercase()
        );
        let doc = format!("The `{name}` property.");
        consts.push(quote! {
            #[doc = #doc]
            pub const #cname: #e::Prop<#fty> =
                #e::Prop::new(#index, <#ty as #e::LjosType>::static_meta);
        });
        count.push(quote!(1));
    }

    // `extends` is checked against the base field so the declared base and
    // the stored one cannot drift apart.
    let base_ty = match (&c.extends, &base) {
        (Some(ext), Some((_, fty))) => {
            if type_key(ext) != type_key(fty) {
                return Err(Error::new(
                    ext.span(),
                    format!(
                        "`extends = {}` but the #[ljos(base)] field is a `{}`",
                        type_key(ext),
                        type_key(fty)
                    ),
                ));
            }
            Some(fty.clone())
        }
        (Some(ext), None) => {
            return Err(Error::new(
                ext.span(),
                "`extends` needs a #[ljos(base)] field holding the base type",
            ));
        }
        (None, Some((_, fty))) => Some(fty.clone()),
        (None, None) if implied_base => Some(syn::parse_quote!(#e::QtObject)),
        (None, None) => None,
    };

    let base_methods = match &base {
        Some((f, _)) => quote! {
            fn base(&self) -> #p::Option<&dyn #e::LjosObject> {
                #p::Option::Some(&self.#f)
            }
            fn base_mut(&mut self) -> #p::Option<&mut dyn #e::LjosObject> {
                #p::Option::Some(&mut self.#f)
            }
            fn part(
                &self,
                ty: ::core::any::TypeId,
            ) -> #p::Option<#p::Option<&dyn #e::LjosObject>> {
                if ty == ::core::any::TypeId::of::<Self>() {
                    return #p::Option::Some(#p::Option::Some(self));
                }
                // The base's own, called as its type's: no call through
                // the vtable for each part.
                #p::Option::Some(
                    #e::LjosObject::part(&self.#f, ty)
                        .unwrap_or_else(|| #e::find_native(&self.#f, ty)),
                )
            }
            fn answers_parts(&self) -> bool {
                true
            }
            fn part_mut(
                &mut self,
                ty: ::core::any::TypeId,
            ) -> #p::Option<&mut dyn #e::LjosObject> {
                if ty == ::core::any::TypeId::of::<Self>() {
                    return #p::Option::Some(self);
                }
                if #e::LjosObject::answers_parts(&self.#f) {
                    #e::LjosObject::part_mut(&mut self.#f, ty)
                } else {
                    #e::find_native_mut(&mut self.#f, ty)
                }
            }
        },
        None => quote! {
            fn part(
                &self,
                ty: ::core::any::TypeId,
            ) -> #p::Option<#p::Option<&dyn #e::LjosObject>> {
                #p::Option::Some(
                    (ty == ::core::any::TypeId::of::<Self>()).then_some(self as &dyn #e::LjosObject),
                )
            }
            fn answers_parts(&self) -> bool {
                true
            }
            fn part_mut(
                &mut self,
                ty: ::core::any::TypeId,
            ) -> #p::Option<&mut dyn #e::LjosObject> {
                (ty == ::core::any::TypeId::of::<Self>()).then_some(self as &mut dyn #e::LjosObject)
            }
        },
    };
    let base_call = base_ty
        .as_ref()
        .map(|b| quote!(.base(<#b as #e::LjosType>::static_meta())));
    let module_call = c.module.as_ref().map(|m| quote!(.module(#m)));
    let default_call = c.default.as_ref().map(|d| quote!(.default_property(#d)));
    let enums_call = c.enums.as_ref().map(|f| {
        quote! {
            .enumerations(#f())
        }
    });
    let inherited_resets = c
        .reset_inherited
        .iter()
        .map(|(name, reset)| quote!(.reset_inherited(#name, #reset)));
    let inherited_objects = c
        .object_inherited
        .iter()
        .map(|(name, class)| quote!(.object_inherited(#name, #class)));
    let inherited_readonly = c
        .readonly_inherited
        .iter()
        .map(|(name, readonly)| quote!(.readonly_inherited(#name, #readonly)));
    let attached_call = c
        .attached
        .as_ref()
        .map(|a| quote!(.attached(|| #e::MetaRef::Static(<#a as #e::LjosType>::static_meta()))));
    let plain_call = c.plain_object.then(|| quote!(.plain_object()));
    let unseal_call = c.unseal_base.then(|| quote!(.unseal_base()));
    let block_call = c.block.then(|| {
        let some = |v: &Option<String>| match v {
            Some(v) => quote!(#p::Option::Some(#v)),
            None => quote!(#p::Option::None),
        };
        let (category, summary) = (some(&c.category), some(&c.summary));
        quote!(.block(#category, #summary))
    });
    let create_call = if c.uncreatable {
        quote!(.uncreatable())
    } else {
        quote!(.creatable(|| #p::Box::new(<#ty as ::core::default::Default>::default())))
    };

    Ok(quote! {
        impl #e::LjosObject for #ty {
            fn meta(&self) -> &'static #e::MetaObject {
                <#ty as #e::LjosType>::static_meta()
            }
            fn as_any(&self) -> &dyn #p::Any {
                self
            }
            fn as_any_mut(&mut self) -> &mut dyn #p::Any {
                self
            }
            #base_methods
        }

        impl #e::LjosType for #ty {
            const PROPERTY_COUNT: u32 = #base_count #(+ #count)*;
            const TYPE_NAME: &'static str = #qml_name;

            fn static_meta() -> &'static #e::MetaObject {
                #(#accessors)*
                static META: #p::LazyLock<#e::MetaObject> = #p::LazyLock::new(|| #p::describe(|| {
                    #[allow(unused_imports)]
                    use #p::{ImplFallback as _, ImplViaTrait as _};
                    let meta = #e::MetaBuilder::new(#qml_name)
                        .native::<#ty>()
                        #module_call
                        #base_call
                        #unseal_call
                        #(#builder)*
                        #(#inherited_resets)*
                        #(#inherited_objects)*
                        #(#inherited_readonly)*
                        #default_call
                        #enums_call
                        #attached_call
                        #create_call
                        #plain_call
                        #block_call
                        .impl_info((&#p::Probe::<#ty>::new()).ljos_impl_info())
                        .build();
                    debug_assert_eq!(
                        meta.properties.len() as u32,
                        <#ty as #e::LjosType>::PROPERTY_COUNT,
                        "ljos_engine: property count of {} disagrees with its table",
                        #qml_name,
                    );
                    meta
                }));
                &META
            }
        }

        #[allow(dead_code)]
        impl #ty {
            #(#consts)*
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn refused(input: &DeriveInput) -> String {
        derive(input).expect_err("refused").to_string()
    }

    /// Every list of objects says what it holds, so none can be given an
    /// object of another type.
    #[test]
    fn a_list_says_what_it_holds() {
        let mut input: DeriveInput = syn::parse_quote! {
            #[ljos(extends = QtObject)]
            struct L {
                #[ljos(base)] object: QtObject,
                #[ljos(notify, list)] marks: LjosList,
            }
        };
        let said = refused(&input);
        assert!(said.contains("needs `holds = \"Type\"`"), "{said}");
        let Data::Struct(data) = &mut input.data else {
            unreachable!("a struct");
        };
        let marks = data.fields.iter_mut().next_back().expect("marks");
        marks.attrs = vec![syn::parse_quote!(#[ljos(notify, list, holds = "Mark")])];
        assert!(derive(&input).is_ok());
    }

    #[test]
    fn nulls_is_for_a_list() {
        let single: DeriveInput = syn::parse_quote! {
            #[ljos(extends = QtObject)]
            struct L {
                #[ljos(base)] object: QtObject,
                #[ljos(notify, nulls)] mark: i32,
            }
        };
        let said = refused(&single);
        assert!(said.contains("`nulls` is for a `list`"), "{said}");
    }

    #[test]
    fn a_hook_and_what_only_goes_with_one() {
        let hooked: DeriveInput = syn::parse_quote! {
            #[ljos(extends = QtObject)]
            struct L {
                #[ljos(base)] object: QtObject,
                #[ljos(list, nulls, append = Self::added, holds = "Mark")] marks: LjosList,
            }
        };
        let said = refused(&hooked);
        assert!(said.contains("without an append hook"), "{said}");
        for (attr, want) in [
            (quote!(takes_any), "`takes_any` needs `append`"),
            (quote!(replaces), "`replaces` needs `append`"),
        ] {
            let kept: DeriveInput = syn::parse_quote! {
                #[ljos(extends = QtObject)]
                struct L {
                    #[ljos(base)] object: QtObject,
                    #[ljos(list, #attr, holds = "Mark")] marks: LjosList,
                }
            };
            let said = refused(&kept);
            assert!(said.contains(want), "{said}");
        }
    }
}
