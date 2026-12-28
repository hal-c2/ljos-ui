//! `#[ljos_impl]`: the methods, signals and slots of a QML type from an
//! `impl` block.

use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::parse::{Parse, ParseStream};
use syn::spanned::Spanned;
use syn::{
    Attribute, Error, FnArg, Ident, ImplItem, ItemImpl, LitStr, Pat, Result, ReturnType, Signature,
    Type, Visibility,
};

use crate::{camel, engine_path, is_ljos_attr};

pub(crate) enum Kind {
    Signal,
    Invokable,
    Create,
    Complete,
}

pub(crate) struct Member {
    pub(crate) kind: Kind,
    pub(crate) name: Option<String>,
    /// `object = "T"`: the object the member takes or gives is a `T`.
    pub(crate) object: Option<String>,
    /// `reads_only`: the method writes and emits nothing.
    pub(crate) reads_only: bool,
}

/// Reads and removes the `#[ljos(...)]` attributes of an impl item.
pub(crate) fn take_member(attrs: &mut Vec<Attribute>) -> Result<Option<Member>> {
    let mut out: Option<Member> = None;
    let mut err = None;
    attrs.retain(|a| {
        if !is_ljos_attr(a) {
            return true;
        }
        let mut kind = None;
        let mut name = None;
        let mut object = None;
        let mut reads_only = None;
        let r = a.parse_nested_meta(|m| {
            if m.path.is_ident("signal") {
                kind = Some(Kind::Signal);
            } else if m.path.is_ident("invokable") {
                kind = Some(Kind::Invokable);
            } else if m.path.is_ident("on_create") {
                kind = Some(Kind::Create);
            } else if m.path.is_ident("on_complete") {
                kind = Some(Kind::Complete);
            } else if m.path.is_ident("name") {
                name = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("object") {
                object = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("reads_only") {
                reads_only = Some(m.path.span());
            } else {
                return Err(m.error(
                    "expected one of: signal, invokable, reads_only, on_create, on_complete, name, object",
                ));
            }
            Ok(())
        });
        match (r, kind) {
            (Err(e), _) => err = Some(e),
            (Ok(()), None) => {
                err = Some(Error::new(
                    a.span(),
                    "expected #[ljos(signal)], #[ljos(invokable)], #[ljos(on_create)] or #[ljos(on_complete)]",
                ))
            }
            (Ok(()), Some(kind)) => match reads_only {
                Some(at) if !matches!(kind, Kind::Invokable) => {
                    err = Some(Error::new(at, "only an invokable is `reads_only`"));
                }
                _ => {
                    out = Some(Member {
                        kind,
                        name,
                        object,
                        reads_only: reads_only.is_some(),
                    })
                }
            },
        }
        false
    });
    match err {
        Some(e) => Err(e),
        None => Ok(out),
    }
}

/// A bodyless `fn name(..);`, which syn leaves as verbatim tokens.
pub(crate) struct BodylessFn {
    pub(crate) attrs: Vec<Attribute>,
    pub(crate) sig: Signature,
}

impl Parse for BodylessFn {
    fn parse(input: ParseStream) -> Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let _vis: Visibility = input.parse()?;
        let sig: Signature = input.parse()?;
        input.parse::<syn::Token![;]>()?;
        Ok(BodylessFn { attrs, sig })
    }
}

pub(crate) enum Receiver {
    None,
    Ref,
    Mut,
}

/// What an exposed method takes, apart from its QML arguments.
pub(crate) struct Shape {
    pub(crate) receiver: Receiver,
    /// `None`, `Some(false)` for `&Cx`, `Some(true)` for `&mut Cx`.
    pub(crate) cx: Option<bool>,
    pub(crate) args: Vec<(String, Type)>,
}

/// Whether `t` is `&Cx`/`&mut Cx` (any lifetime, any path to it).
fn cx_ref(t: &Type) -> Option<bool> {
    let Type::Reference(r) = t else { return None };
    let Type::Path(p) = &*r.elem else { return None };
    (p.path.segments.last()?.ident == "Cx").then_some(r.mutability.is_some())
}

pub(crate) fn shape(sig: &Signature) -> Result<Shape> {
    if !sig.generics.params.is_empty() {
        return Err(Error::new(
            sig.generics.span(),
            "exposed methods cannot be generic",
        ));
    }
    if sig.asyncness.is_some() {
        return Err(Error::new(sig.span(), "exposed methods cannot be async"));
    }
    let mut s = Shape {
        receiver: Receiver::None,
        cx: None,
        args: Vec::new(),
    };
    for (i, arg) in sig.inputs.iter().enumerate() {
        match arg {
            FnArg::Receiver(r) => match &r.kind {
                syn::ReceiverKind::Reference(_, _, m) => {
                    s.receiver = if m.is_some() {
                        Receiver::Mut
                    } else {
                        Receiver::Ref
                    };
                }
                _ => {
                    return Err(Error::new(
                        r.span(),
                        "exposed methods take `&self` or `&mut self`",
                    ));
                }
            },
            FnArg::Typed(pt) => {
                if let Some(m) = cx_ref(&pt.ty) {
                    if !matches!(s.receiver, Receiver::None) {
                        // Holding the struct borrowed while the engine runs
                        // user code through the Cx would re-enter the store.
                        return Err(Error::new(
                            pt.span(),
                            "take `&self`/`&mut self` or a `Cx`, not both; \
                             read fields through `cx.with` instead",
                        ));
                    }
                    if i != 0 {
                        return Err(Error::new(
                            pt.span(),
                            "the `Cx` must be the first parameter",
                        ));
                    }
                    s.cx = Some(m);
                    continue;
                }
                let name = match &*pt.pat {
                    Pat::Ident(pi) => camel(&pi.ident.to_string()),
                    // No name, as a parameter of a C++ signal can be.
                    Pat::Wild(_) => String::new(),
                    _ => format!("arg{}", s.args.len()),
                };
                s.args.push((name, (*pt.ty).clone()));
            }
        }
    }
    Ok(s)
}

/// The last segment of an impl's type, as errors name it.
fn type_name(t: &Type) -> String {
    match t {
        Type::Path(p) => p
            .path
            .segments
            .last()
            .map_or_else(String::new, |s| s.ident.to_string()),
        _ => quote!(#t).to_string(),
    }
}

/// The call expression for an exposed method, given argument idents.
pub(crate) fn call(fn_ident: &Ident, s: &Shape, args: &[Ident], e: &TokenStream2) -> TokenStream2 {
    match (&s.receiver, s.cx) {
        (Receiver::Ref, _) => quote! {
            cx.with::<Self, _>(|this| this.#fn_ident(#(#args),*))?
        },
        (Receiver::Mut, _) => quote! {
            cx.with_mut::<Self, _>(|this| this.#fn_ident(#(#args),*))?
        },
        (Receiver::None, Some(false)) => quote!(Self::#fn_ident(cx #(, #args)*)),
        (Receiver::None, Some(true)) => quote! {{
            let mut cx: #e::Cx<'_> = *cx;
            Self::#fn_ident(&mut cx #(, #args)*)
        }},
        (Receiver::None, None) => quote!(Self::#fn_ident(#(#args),*)),
    }
}

/// What the macro keeps of the block, and what it generates beside it for
/// the engine.
pub(crate) fn ljos_impl_parts(mut item: ItemImpl) -> Result<(ItemImpl, TokenStream2)> {
    if item.trait_.is_some() {
        return Err(Error::new(
            item.span(),
            "#[ljos_impl] goes on an inherent impl block",
        ));
    }
    if !item.generics.params.is_empty() {
        return Err(Error::new(
            item.generics.span(),
            "#[ljos_impl] does not support generic impls",
        ));
    }
    let e = engine_path();
    let p = quote!(#e::__private);
    let self_ty = item.self_ty.clone();

    let mut signals = Vec::new();
    let mut methods = Vec::new();
    let mut generated = Vec::new();
    let mut on_create = None;
    let mut on_complete = None;
    let mut kept = Vec::new();

    for it in std::mem::take(&mut item.items) {
        // A signal has no body; syn hands it over as verbatim tokens.
        let (member, sig, body_item) = match it {
            ImplItem::Fn(mut f) => {
                let m = take_member(&mut f.attrs)?;
                let sig = f.sig.clone();
                (m, sig, Some(ImplItem::Fn(f)))
            }
            ImplItem::Verbatim(ts) => match syn::parse2::<BodylessFn>(ts.clone()) {
                Ok(mut b) => {
                    let m = take_member(&mut b.attrs)?;
                    if !matches!(
                        m,
                        Some(Member {
                            kind: Kind::Signal,
                            ..
                        })
                    ) {
                        kept.push(ImplItem::Verbatim(ts));
                        continue;
                    }
                    (m, b.sig, None)
                }
                Err(_) => {
                    kept.push(ImplItem::Verbatim(ts));
                    continue;
                }
            },
            other => {
                kept.push(other);
                continue;
            }
        };
        let Some(member) = member else {
            kept.extend(body_item);
            continue;
        };
        let fn_ident = sig.ident.clone();
        let qml_name = member
            .name
            .clone()
            .unwrap_or_else(|| camel(&fn_ident.to_string()));
        let object = match &member.object {
            Some(o) => quote!(#p::Option::Some(#o)),
            None => quote!(#p::Option::None),
        };
        match member.kind {
            Kind::Signal => {
                if body_item.is_some() {
                    return Err(Error::new(
                        fn_ident.span(),
                        "a #[ljos(signal)] is declared without a body: `fn name(args);`",
                    ));
                }
                let s = shape(&sig)?;
                if s.cx.is_some() || !matches!(s.receiver, Receiver::None) {
                    return Err(Error::new(
                        sig.inputs.span(),
                        "a signal lists only its arguments",
                    ));
                }
                let params = s.args.iter().map(
                    |(n, t)| quote!((#n, #p::narrow(<#t as #e::LjosValue>::type_tag(), #object))),
                );
                signals.push(quote! {
                    #e::SignalDecl { name: #qml_name, params: #p::Vec::from([#(#params),*]) }
                });
                let emit = format_ident!("emit_{}", fn_ident);
                let idents: Vec<Ident> =
                    (0..s.args.len()).map(|i| format_ident!("a{}", i)).collect();
                let tys = s.args.iter().map(|(_, t)| t);
                let doc = format!("Emits `{qml_name}` on `cx.this`.");
                generated.push(quote! {
                    #[doc = #doc]
                    #[allow(clippy::too_many_arguments)]
                    pub fn #emit(
                        cx: &#e::Cx<'_>,
                        #(#idents: #tys),*
                    ) -> #p::Result<(), #e::EngineError> {
                        // Stable in derived types: tables are prefix-flattened.
                        static INDEX: #p::OnceLock<#e::SignalIndex> = #p::OnceLock::new();
                        let index = *INDEX.get_or_init(|| {
                            <Self as #e::LjosType>::static_meta()
                                .signal_index(#qml_name)
                                .expect("declared by #[ljos_impl]")
                        });
                        cx.engine.emit_typed(
                            cx.this,
                            <Self as #e::LjosType>::NATIVE,
                            index,
                            &[#(#e::LjosValue::to_value(&#idents)),*],
                        )
                    }
                });
            }
            Kind::Invokable | Kind::Create | Kind::Complete => {
                let Some(body_item) = body_item else {
                    return Err(Error::new(fn_ident.span(), "this method needs a body"));
                };
                kept.push(body_item);
                let s = shape(&sig)?;
                let reads_only = member.reads_only;
                if reads_only && matches!(s.receiver, Receiver::Mut) {
                    return Err(Error::new(
                        sig.inputs.span(),
                        "a `reads_only` method cannot take `&mut self`",
                    ));
                }
                let idents: Vec<Ident> =
                    (0..s.args.len()).map(|i| format_ident!("a{}", i)).collect();
                let call = call(&fn_ident, &s, &idents, &e);
                let ret_ty: Option<&Type> = match &sig.output {
                    ReturnType::Default => None,
                    ReturnType::Type(_, t) => Some(t),
                };
                // Through a trait rather than by the tokens, so that an alias
                // of `Result` is read as one.
                let (unwrap, value_ty): (TokenStream2, TokenStream2) = match ret_ty {
                    Some(t) => (
                        quote!(let r = <#t as #p::Returns>::returned(r)?;),
                        quote!(<#t as #p::Returns>::Value),
                    ),
                    None => (quote!(), quote!(())),
                };
                let hook = match member.kind {
                    Kind::Create => Some(("on_create", &mut on_create)),
                    Kind::Complete => Some(("on_complete", &mut on_complete)),
                    _ => None,
                };
                if let Some((hook, given)) = hook {
                    if !s.args.is_empty() {
                        return Err(Error::new(
                            sig.inputs.span(),
                            format!("#[ljos({hook})] takes no arguments besides `self` or a `Cx`"),
                        ));
                    }
                    if given.is_some() {
                        return Err(Error::new(
                            fn_ident.span(),
                            format!("only one #[ljos({hook})]"),
                        ));
                    }
                    let thunk = format_ident!("__qml_{}_{}", hook, fn_ident);
                    generated.push(quote! {
                        #[doc(hidden)]
                        fn #thunk(cx: &#e::Cx<'_>) -> #p::Result<(), #e::EngineError> {
                            #[allow(clippy::let_unit_value, unused_variables)]
                            let r = #call;
                            #unwrap
                            let _ = r;
                            #p::Result::Ok(())
                        }
                    });
                    *given = Some(quote!(Self::#thunk));
                    continue;
                }
                let thunk = format_ident!("__qml_thunk_{}", fn_ident);
                let tys: Vec<&Type> = s.args.iter().map(|(_, t)| t).collect();
                let names = s.args.iter().map(|(n, _)| n);
                let method = format!("{}.{qml_name}", type_name(&self_ty));
                let conv = idents
                    .iter()
                    .zip(&s.args)
                    .enumerate()
                    .map(|(i, (id, (n, t)))| {
                        quote! {
                            let #id: #t = <#t as #e::LjosValue>::from_value(#p::arg(args, #i))
                                .map_err(|e| e.in_call(#method, #n))?;
                        }
                    });
                generated.push(quote! {
                    #[doc(hidden)]
                    fn #thunk(
                        cx: &#e::Cx<'_>,
                        args: &[#e::Value],
                    ) -> #p::Result<#e::Value, #e::EngineError> {
                        let _ = args;
                        #(#conv)*
                        #[allow(clippy::let_unit_value)]
                        let r = #call;
                        #unwrap
                        #p::Result::Ok(<#value_ty as #e::LjosValue>::to_value(&r))
                    }
                });
                methods.push(quote! {
                    #e::MethodDecl {
                        name: #qml_name,
                        params: #p::Vec::from([#((#names, #p::narrow(<#tys as #e::LjosValue>::type_tag(), #object))),*]),
                        ret: #p::gives(<#value_ty as #e::LjosValue>::type_tag(), #object),
                        thunk: Self::#thunk,
                        reads_only: #reads_only,
                    }
                });
            }
        }
    }
    item.items = kept;
    let [on_create, on_complete] = [on_create, on_complete].map(|hook| match hook {
        Some(t) => quote!(#p::Option::Some(#t)),
        None => quote!(#p::Option::None),
    });
    let generated = quote! {
        #[allow(dead_code)]
        impl #self_ty {
            #(#generated)*
        }

        impl #e::LjosImplInfo for #self_ty {
            fn impl_info() -> #e::ImplInfo {
                #e::ImplInfo {
                    signals: #p::Vec::from([#(#signals),*]),
                    methods: #p::Vec::from([#(#methods),*]),
                    on_create: #on_create,
                    on_complete: #on_complete,
                }
            }
        }
    };
    Ok((item, generated))
}
