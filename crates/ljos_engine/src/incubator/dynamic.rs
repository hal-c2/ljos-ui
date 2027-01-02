//! What a script makes while the program runs: `Qt.createComponent`,
//! `Qt.createQmlObject`, `Qt.resolvedUrl`, and the initial properties of
//! `createObject`.
//!
//! A relative address is read from the file whose script asks, which a
//! global function cannot know. A module that names one of these functions
//! is therefore given a `Qt` of its own by the compiler, made here over the
//! global one once the module is loaded ([`AT_EXPORT`]).
//!
//! `Qt.createQmlObject` takes QML as text. A shipped program has no
//! compiler (it runs compiled files only), so the text goes to whoever the
//! host installed with [`Engine::set_component_text_compiler`]: a development
//! host. Without one the call is an error the script can catch.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::rc::Rc;
#[cfg(feature = "js")]
use alloc::rc::Weak;
use alloc::string::String;
use alloc::string::ToString;
use alloc::sync::Arc;
#[cfg(feature = "js")]
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use ljos_ir::CompiledFile;
#[cfg(feature = "js")]
use ljos_js::{HostError, HostFn, JsValue};

#[cfg(feature = "js")]
use super::Instance;
use super::Template;
use crate::WriteKind;
use crate::atom::Atom;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::{ContextId, ObjectId};
#[cfg(feature = "js")]
use crate::js::{JsState, obj_to_u64, u64_to_obj};
use crate::loader::LoadedFile;
#[cfg(feature = "js")]
use crate::loader::join_url;
use crate::meta::MetaRef;
use crate::object::LjosType;
use crate::qtqml::Component;
use crate::types::{TypeTag, Url};
use crate::value::Value;

#[cfg(feature = "js")]
/// The function of a compiled module the runtime calls with the module's
/// address, once, before any other. The compiler writes it.
pub(crate) const AT_EXPORT: &str = "__ljos_at";

/// The name Qt gives text that was handed over without one.
const UNNAMED: &str = "inline";

/// QML a script holds as text, for [`ComponentTextCompiler`].
#[derive(Debug, Clone, Copy)]
pub struct ComponentText<'a> {
    /// The key the text is compiled under: the types it names are looked
    /// for as a file of this key would find them. It is named with the
    /// extension its address has (`ui/Header.ljos`), which says the dialect
    /// it is written in; the engine's own keys have none, as `Page.qml` and
    /// `Page.ljos` are one type.
    pub key: &'a str,
    /// The place the text was given, resolved against the calling file:
    /// a compiler that reads files finds those beside it there, also
    /// where no file it compiled is.
    pub url: &'a str,
    pub text: &'a str,
}

/// `key` named with the extension of the file at `url`, if it is a
/// component file's: the compiler reads the dialect from the key, and
/// without it a `.ljos` file reached by its address (a `Loader`'s source,
/// `Qt.createComponent`) is read as Qt's QML and its `import Ljos.Ui`
/// refused (#1357).
fn named<'a>(key: &'a str, url: &str) -> alloc::borrow::Cow<'a, str> {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    match ljos_ir::files::split(path) {
        Some((_, dialect)) if ljos_ir::files::split(key).is_none() => {
            alloc::borrow::Cow::Owned(dialect.file_name(key))
        }
        _ => alloc::borrow::Cow::Borrowed(key),
    }
}

/// What was wrong with a text, and where in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComponentTextError {
    pub line: u32,
    pub column: u32,
    pub message: String,
}

/// Compiles the text of `Qt.createQmlObject`. A development host installs
/// one ([`Engine::set_component_text_compiler`]); a shipped program has none.
pub type ComponentTextCompiler =
    Rc<dyn Fn(ComponentText<'_>) -> Result<CompiledFile, Vec<ComponentTextError>>>;

#[derive(Default)]
pub(super) struct Dynamic {
    compiler: RefCell<Option<ComponentTextCompiler>>,
    /// Texts made so far: each is a module of its own.
    texts: Cell<u64>,
    /// Those of them that import a script, which may ask what they import
    /// after the call that ran it is over. Held by what was made of them.
    #[cfg(feature = "js")]
    with_scripts: RefCell<Vec<Weak<LoadedFile>>>,
    /// While a text is made: the properties it names that no type has.
    refused: RefCell<Option<Vec<String>>>,
    /// The objects being made that are given a member through a property
    /// which holds none, and Qt's words for it
    /// ([`Engine::check_reached`]).
    pub(super) nulls: RefCell<Vec<(ObjectId, String)>>,
}

#[cfg(feature = "js")]
impl Dynamic {
    fn keep_with_scripts(&self, file: &Rc<LoadedFile>) {
        let mut texts = self.with_scripts.borrow_mut();
        // Those that are gone make room before the list grows, so a program
        // that makes texts for as long as it runs keeps a short one.
        if texts.len() == texts.capacity() {
            texts.retain(|text| text.strong_count() > 0);
            let alive = texts.len();
            texts.reserve(alive.max(4));
        }
        texts.push(Rc::downgrade(file));
    }
}

/// The component instance whose script is running: its context, and the
/// object the bare names of its file are properties of.
#[derive(Clone)]
pub(crate) struct Calling {
    context: ContextId,
    root: ObjectId,
    /// What the script is code of: the component of the file, and the root
    /// of its instance. None where only the place was found.
    #[cfg(feature = "js")]
    code: Option<(Rc<LoadedFile>, ljos_ir::CompIdx, ObjectId)>,
}

#[cfg(feature = "js")]
impl Calling {
    /// Where the script is code of the file `url`: whether `obj` is its own
    /// root, and then the inline component it is one of, or `None` for the
    /// file.
    pub(crate) fn is_of(&self, url: &str, obj: ObjectId) -> Option<Option<Option<&str>>> {
        let (file, comp, own) = self.code.as_ref().filter(|(f, ..)| *f.url == *url)?;
        Some(
            (*own == obj)
                .then(|| super::own_names::inline(file.ir.component(*comp)))
                .flatten(),
        )
    }
}

#[cfg(feature = "js")]
/// The live object a script handed over, if it is one.
fn object(e: &Engine, a: Option<&JsValue>) -> Option<ObjectId> {
    match a {
        Some(JsValue::Object(o)) => Some(u64_to_obj(*o)).filter(|o| e.is_alive(*o)),
        _ => None,
    }
}

#[cfg(feature = "js")]
/// Puts back who was calling before.
pub(crate) struct CallingGuard {
    js: Option<Rc<JsState>>,
    prev: Option<Calling>,
}

#[cfg(feature = "js")]
impl Drop for CallingGuard {
    fn drop(&mut self) {
        if let Some(js) = &self.js {
            // Let go once the cell is free again: it may be the last to
            // hold the file.
            drop(js.calling.replace(self.prev.take()));
        }
    }
}

#[cfg(feature = "js")]
/// Why a text did not become an object.
enum TextFault {
    /// The call itself was wrong.
    Call(String),
    /// The text was: (address, error).
    Text(Vec<(String, ComponentTextError)>),
}

impl Engine {
    /// Gives `Qt.createQmlObject` its compiler, or takes it away. The
    /// compiler is given the text and the key to compile it under, and is
    /// to compile it against the files the program was compiled from.
    pub fn set_component_text_compiler(&self, compiler: Option<ComponentTextCompiler>) {
        *self.extension::<Dynamic>().compiler.borrow_mut() = compiler;
    }

    /// The compiler [`Engine::set_component_text_compiler`] gave, if any:
    /// for a hook that installs another and hands the text on to it.
    pub fn component_text_compiler(&self) -> Option<ComponentTextCompiler> {
        self.extension::<Dynamic>().compiler.borrow().clone()
    }

    /// The context of the script that is running, if one is.
    #[cfg(feature = "js")]
    pub(crate) fn calling_context(&self) -> Option<ContextId> {
        let js = self.inner.js.borrow().clone()?;
        let calling = js.calling.borrow();
        calling.as_ref().map(|c| c.context)
    }

    /// No script runs without a JS engine.
    #[cfg(not(feature = "js"))]
    pub(crate) fn calling_context(&self) -> Option<ContextId> {
        None
    }

    #[cfg(feature = "js")]
    /// A script of `inst` runs until the guard is dropped.
    pub(crate) fn calling(&self, inst: &Instance) -> CallingGuard {
        let Ok(js) = self.js() else {
            return CallingGuard {
                js: None,
                prev: None,
            };
        };
        // A delegate or a `Component { }` is written in a file: the names
        // of the file are those of the instance it was made inside.
        let mut file = inst;
        while let Some(outer) = file.outer.as_deref() {
            file = outer;
        }
        let prev = js
            .calling
            .replace(file.objects.first().map(|&root| Calling {
                context: inst.context,
                root,
                code: (inst.objects.first()).map(|&own| (inst.file.clone(), inst.comp, own)),
            }));
        CallingGuard { js: Some(js), prev }
    }

    /// The C++ type Qt's engine names a property's type by: an object
    /// type is a pointer to its class, a list of values a sequence.
    pub(crate) fn qt_type(&self, ty: &TypeTag) -> String {
        let name = match ty {
            TypeTag::Var | TypeTag::Data | TypeTag::Copied | TypeTag::AsPassed => "QVariant",
            // What Qt's own promise-giving methods return.
            TypeTag::Promise => "QJSValue",
            TypeTag::Bool => "bool",
            TypeTag::Int | TypeTag::Enum(_) | TypeTag::Flags(_) => "int",
            TypeTag::Real
            | TypeTag::String
            | TypeTag::Color
            | TypeTag::Point
            | TypeTag::Size
            | TypeTag::Rect
            | TypeTag::Font
            | TypeTag::Vector2d
            | TypeTag::Vector3d
            | TypeTag::Vector4d
            | TypeTag::Quaternion
            | TypeTag::Url => return ty.qt_name(),
            TypeTag::Custom(n) => return n.to_string(),
            TypeTag::Void => "void",
            TypeTag::Object(None) => "QObject*",
            TypeTag::Object(Some(n)) => return format!("{}*", self.class_named(n)),
            TypeTag::List(None) => "QQmlListProperty<QObject>",
            TypeTag::List(Some(n)) => {
                return match TypeTag::parse(n) {
                    TypeTag::Object(None) => "QQmlListProperty<QObject>".to_owned(),
                    TypeTag::Object(Some(n)) => {
                        format!("QQmlListProperty<{}>", self.class_named(&n))
                    }
                    TypeTag::Var => "QVariantList".to_owned(),
                    TypeTag::String => "QStringList".to_owned(),
                    item => format!("QList<{}>", self.qt_type(&item)),
                };
            }
            TypeTag::Group(n) => return n.to_string(),
        };
        name.to_owned()
    }

    /// The class of the type named `name`, as a script sees it printed.
    pub(crate) fn class_named(&self, name: &Atom) -> String {
        self.lookup_type_any(name)
            .or_else(|| self.file_type_named(name))
            .map_or_else(|| name.to_string(), |meta| self.printed_class(&meta))
    }

    /// The type of the loaded file whose type is named `name`: of the
    /// program's own files no module registers one. `None` too while no
    /// object of it has been made. Of two such files, the first by key.
    fn file_type_named(&self, name: &Atom) -> Option<MetaRef> {
        let loader = self.inner.loader.borrow();
        loader
            .files
            .values()
            .chain(loader.qml_types.loaded())
            .filter_map(|file| {
                let root = file.find_component(None)?;
                let metas = file.metas.borrow();
                let meta = metas.get(&(root.0, 0)).filter(|m| m.name == *name)?;
                Some((&file.key, meta.clone()))
            })
            .min_by(|a, b| a.0.cmp(b.0))
            .map(|(_, meta)| meta)
    }

    /// An object declaration names a property its type does not have.
    ///
    /// Qt refuses the whole document. A compiled file is made without the
    /// property and says so; a text is refused as Qt refuses it, since the
    /// script that made it is there to be told. A property that is there and
    /// null is another matter ([`Engine::lost_member`]).
    pub(crate) fn not_assignable(&self, message: String) {
        let state = self.extension::<Dynamic>();
        let kept = match &mut *state.refused.borrow_mut() {
            Some(list) => {
                list.push(message);
                return;
            }
            None => message,
        };
        self.warn(kept);
    }

    /// Whether what is being made may be finished ([`Self::not_assignable`]).
    pub(crate) fn check_assignable(&self) -> Result<(), EngineError> {
        let state = self.extension::<Dynamic>();
        match state.refused.borrow().as_ref().and_then(|l| l.first()) {
            Some(first) => Err(EngineError::Load(first.clone())),
            None => Ok(()),
        }
    }

    /// A component a script asked for belongs to the tree of that script,
    /// whoever owns it: as one declared there it makes nothing once the
    /// tree goes ([`Engine::component_let_go`]).
    fn written_where_asked(&self, component: ObjectId) -> Result<ObjectId, EngineError> {
        if let Some(ctx) = self.calling_context() {
            self.set_context(component, ctx)?;
        }
        Ok(component)
    }

    /// `Qt.createComponent(url)` from a script of the file at `base`: the
    /// component of the file, or one that says why there is none.
    fn script_component(
        &self,
        base: &str,
        url: &str,
        owner: Option<ObjectId>,
    ) -> Result<ObjectId, EngineError> {
        let full = self.join_from(base, url);
        let error = match self.file_template(&full) {
            Ok(template) => return self.make_component_object(owner, template),
            // A file a shaken build left out: Qt has no such case, and a
            // component's error is read only by a script that asks, so the
            // log says it too, with how to keep the file.
            Err(EngineError::Load(m)) if m.ends_with(crate::shaken::LEFT_OUT) => {
                self.warn(m.clone());
                format!("{m}\n")
            }
            // The loader's words for a file that is not there.
            Err(EngineError::Load(m))
                if m.ends_with(": No such file") || m.ends_with(": No such file or directory") =>
            {
                format!("{full}: No such file or directory\n")
            }
            Err(e) => format!("{e}\n"),
        };
        self.failed_component(&full, &error, owner)
    }

    /// `Qt.createComponent(module, type)`: the component of a type by its
    /// name. It is a file of one object with nothing set, which nothing has
    /// to compile, so a program with no parser has it too. Its `url` is
    /// empty and the errors are Qt 6.11.2's, by running qml6.
    fn module_component(
        &self,
        uri: &str,
        name: &str,
        owner: Option<ObjectId>,
    ) -> Result<ObjectId, EngineError> {
        // Only when it is not there: a build may have left out every type
        // of the module, and a type the program has after all (another
        // crate's registration put it in) is made as any other.
        if self.lookup_type(uri, name).is_none() && self.left_out(uri, name) {
            let error = format!("{uri}.{name} {}", crate::shaken::LEFT_OUT);
            self.warn(error.clone());
            return self.failed_component("", &format!("{error}\n"), owner);
        }
        // Nothing imports the module here, so a library of the program's
        // set that has the type is loaded now.
        let library = match self.lookup_type(uri, name) {
            Some(_) => Ok(false),
            None => self.load_type(uri, name),
        };
        if library.is_ok() && !self.has_module(uri) {
            let error = format!("<Unknown File>: No module named \"{uri}\" found\n");
            return self.failed_component("", &error, owner);
        }
        if self.lookup_type(uri, name).is_none() {
            // Qt's words, and then why when the type's file, or the
            // library it is in, did not load.
            let why = match (library, self.type_not_loaded(uri, name)) {
                (Err(why), _) => format!(": {why}"),
                (_, Some(EngineError::TypeNotLoaded { file, cause, .. })) => {
                    format!(": {}", crate::error::not_loaded(&file, &cause))
                }
                _ => String::new(),
            };
            let error = format!(
                "<Unknown File>: Module \"{uri}\" contains no type named \"{name}\"{why}\n"
            );
            return self.failed_component("", &error, owner);
        }
        let key = format!("{uri}/{name}");
        let ir = ljos_ir::CompiledFile {
            version: ljos_ir::IR_VERSION,
            file: key.as_str().into(),
            dialect: ljos_ir::Dialect::Qml,
            source_hash: [0; 32],
            imports: [ljos_ir::Import {
                source: ljos_ir::ImportSource::Module(uri.into()),
                version: None,
                alias: None,
                in_project: false,
                stands_in: false,
                stood_in: None,
                implicit: false,
            }]
            .into_iter()
            .collect(),
            pragmas: ljos_ir::List::new(),
            components: [ljos_ir::ComponentDef {
                name: name.into(),
                id: key.as_str().into(),
                kind: ljos_ir::ComponentKind::File,
                objects: [ljos_ir::ObjectDef {
                    ty: ljos_ir::TypeRef::Native {
                        module: uri.into(),
                        name: name.into(),
                    },
                    ..Default::default()
                }]
                .into_iter()
                .collect(),
                signature: ljos_ir::ComponentSignature([0; 32]),
                ids: ljos_ir::List::new(),
            }]
            .into_iter()
            .collect(),
            exprs: ljos_ir::List::new(),
            translations: ljos_ir::List::new(),
            js: ljos_ir::JsModule::default(),
            invocable: ljos_ir::List::new(),
            scripts: ljos_ir::List::new(),
            through: ljos_ir::List::new(),
            stripped: None,
            named: ljos_ir::List::new(),
            docs: ljos_ir::Docs::default(),
        };
        let file = Rc::new(LoadedFile::new(&key, String::new(), Arc::new(ir), None));
        let comp = file
            .find_component(None)
            .ok_or_else(|| EngineError::Load(format!("{key}: no component")))?;
        self.make_component_object(
            owner,
            Template {
                file,
                comp,
                outer: None,
                context: None,
            },
        )
    }

    /// A `Component` in the error state, whose `errorString()` is `error`.
    fn failed_component(
        &self,
        url: &str,
        error: &str,
        owner: Option<ObjectId>,
    ) -> Result<ObjectId, EngineError> {
        let c = self.create(
            MetaRef::Static(<Component as LjosType>::static_meta()),
            owner,
        )?;
        self.let_scripts_destroy(c);
        self.with_mut::<Component, _>(c, |comp| {
            comp.url = Url(Atom::new(url));
            comp.error = Atom::new(error);
        })?;
        self.write_internal(
            c,
            Component::STATUS.index,
            Value::Int(3),
            WriteKind::Initial,
        )?;
        Ok(c)
    }

    /// The file at `path`, which no compiled source has, compiled under
    /// `key` with the text compiler; `None` when the program has none. A
    /// mistake in it is told as Qt tells one: `url:line:column: message`.
    #[cfg(feature = "std")]
    pub(crate) fn compile_from_disk(
        &self,
        key: &str,
        url: &str,
        path: &std::path::Path,
    ) -> Option<Result<CompiledFile, String>> {
        let compiler = self.extension::<Dynamic>().compiler.borrow().clone()?;
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) => return Some(Err(format!("{url}: {e}"))),
        };
        let key = named(key, url);
        Some(
            compiler(ComponentText {
                key: &key,
                url,
                text: &text,
            })
            .map_err(|errors| {
                errors
                    .iter()
                    .map(|e| match e.line {
                        0 => format!("{url}: {}", e.message),
                        line => format!("{url}:{line}:{}: {}", e.column, e.message),
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }),
        )
    }

    /// The texts made into objects that import a script and are still in
    /// use, in the order they were made.
    #[cfg(feature = "js")]
    pub(super) fn texts_with_scripts(&self) -> Vec<Rc<LoadedFile>> {
        let state = self.extension::<Dynamic>();
        let texts = state.with_scripts.borrow();
        texts.iter().filter_map(Weak::upgrade).collect()
    }

    #[cfg(feature = "js")]
    /// `Qt.createQmlObject(text, parent, place)` from a script of the file
    /// at `base`.
    fn text_object(
        &self,
        base: &str,
        text: &str,
        parent: ObjectId,
        place: Option<&str>,
    ) -> Result<ObjectId, TextFault> {
        let state = self.extension::<Dynamic>();
        let Some(compiler) = state.compiler.borrow().clone() else {
            return Err(TextFault::Call(
                "this program runs compiled QML and has no compiler to make an object from text"
                    .into(),
            ));
        };
        let url = join_url(base, place.filter(|p| !p.is_empty()).unwrap_or(UNNAMED));
        let key = self.url_key(&url);
        let at = |errors: Vec<ComponentTextError>| {
            TextFault::Text(errors.into_iter().map(|e| (url.clone(), e)).collect())
        };
        let plain = |message: String| {
            at(vec![ComponentTextError {
                line: 0,
                column: 0,
                message,
            }])
        };
        let ir = compiler(ComponentText {
            key: &named(&key, &url),
            url: &url,
            text,
        })
        .map_err(at)?;
        if ir.version != ljos_ir::IR_VERSION {
            return Err(plain(format!(
                "compiled for IR version {}, this engine reads {}",
                ir.version,
                ljos_ir::IR_VERSION
            )));
        }
        let file = Rc::new(LoadedFile::new(&key, url.clone(), Arc::new(ir), None));
        state.texts.set(state.texts.get() + 1);
        file.text.set(state.texts.get());
        if !file.ir.scripts.is_empty() {
            state.keep_with_scripts(&file);
        }
        let Some(comp) = file.find_component(None) else {
            return Err(plain("the text has no object".into()));
        };
        // The text reads the names the calling script reads: the ids of
        // its file through the context, the properties of its file's root
        // through a context of their own in between.
        let calling = self
            .inner
            .js
            .borrow()
            .as_ref()
            .and_then(|js| js.calling.borrow().clone())
            .filter(|c| self.is_alive(c.root))
            .or_else(|| self.written_in(parent));
        let context = self.create_context(calling.as_ref().map(|c| c.context));
        self.set_context_object(context, calling.map(|c| c.root));
        let template = Template {
            file,
            comp,
            outer: None,
            context: Some(context),
        };
        let before = state.refused.replace(Some(Vec::new()));
        let made = self
            .make(super::request::Request::template(Rc::new(template)).parent(Some(parent)))
            .map(|(root, _)| root);
        let refused = state.refused.replace(before).unwrap_or_default();
        match made {
            Ok(root) => {
                // The context goes when the object does.
                self.add_context(root, context);
                self.let_scripts_destroy(root);
                Ok(root)
            }
            Err(e) => {
                self.destroy_context(context);
                if !refused.is_empty() {
                    return Err(at(refused.into_iter().map(|m| located(&url, m)).collect()));
                }
                Err(at(e.said().into_iter().map(|l| located(&url, l)).collect()))
            }
        }
    }

    /// Where `obj` was written, for a call that comes from no script of a
    /// file (a function kept and called later): the context it was made in
    /// and the root of that component instance.
    fn written_in(&self, obj: ObjectId) -> Option<Calling> {
        let context = self.context_of(obj)?;
        let store = self.inner.store.borrow();
        let mut cur = obj;
        // Bounded: ownership has no cycles, but a walk must not hang.
        for _ in 0..4096 {
            let h = store.objects.get(cur)?;
            if h.ext
                .as_ref()
                .is_some_and(|e| e.contexts.contains(&context))
            {
                break;
            }
            match h.owner {
                Some(owner) => cur = owner,
                None => break,
            }
        }
        Some(Calling {
            context,
            root: cur,
            #[cfg(feature = "js")]
            code: None,
        })
    }

    #[cfg(feature = "js")]
    /// Puts the makers on `Qt` in a new JS host.
    pub(crate) fn install_dynamic_globals(&self, js: &JsState) -> Result<(), EngineError> {
        let weak = Rc::downgrade(&self.inner);
        let host = |f: fn(&Engine, &[JsValue]) -> Result<JsValue, HostError>| -> HostFn {
            let weak = weak.clone();
            Rc::new(move |scope, args| match weak.upgrade() {
                Some(inner) => {
                    // An object by the name of a type (named.rs) is that
                    // object.
                    let args = args.iter().map(|a| match scope.object_of(a) {
                        Some(o) => JsValue::Object(o),
                        None => a.clone(),
                    });
                    f(&Engine::from_inner(inner), &args.collect::<Vec<_>>())
                }
                None => Ok(JsValue::Undefined),
            })
        };
        // The prelude below has checked how many arguments there are.
        let functions: [(&str, HostFn); 4] = [
            (
                "__ljos_createModuleComponent",
                host(|e, a| {
                    let (Some(JsValue::String(uri)), Some(JsValue::String(name))) =
                        (a.first(), a.get(1))
                    else {
                        return Ok(JsValue::Null);
                    };
                    // (module, type, parent) and (module, type, mode, parent).
                    let owner = object(e, a.get(2)).or_else(|| object(e, a.get(3)));
                    e.native_for_script(|| e.module_component(uri, name, owner))
                        .and_then(|c| e.written_where_asked(c))
                        .map(|c| JsValue::Object(obj_to_u64(c)))
                        .map_err(|e| HostError::msg(e.to_string()))
                }),
            ),
            (
                "__ljos_createComponent",
                host(|e, a| {
                    let (Some(JsValue::String(base)), Some(JsValue::String(url))) =
                        (a.first(), a.get(1))
                    else {
                        return Ok(JsValue::Null);
                    };
                    if url.is_empty() {
                        return Ok(JsValue::Null);
                    }
                    // (url, parent) and (url, mode, parent) are both asked.
                    let owner = object(e, a.get(2)).or_else(|| object(e, a.get(3)));
                    e.native_for_script(|| e.script_component(base, url, owner))
                        .and_then(|c| e.written_where_asked(c))
                        .map(|c| JsValue::Object(obj_to_u64(c)))
                        .map_err(|e| HostError::msg(e.to_string()))
                }),
            ),
            (
                "__ljos_resolvedUrl",
                host(|e, a| {
                    Ok(match (a.first(), a.get(1)) {
                        // Qt 6.11: an empty address stays empty, though
                        // RFC 3986 would make it the document's own (qml6).
                        (_, Some(JsValue::String(url))) if url.is_empty() => {
                            JsValue::String(String::new())
                        }
                        (Some(JsValue::String(base)), Some(JsValue::String(url))) => {
                            JsValue::String(e.join_from(base, url))
                        }
                        (_, Some(other)) => other.clone(),
                        _ => JsValue::Undefined,
                    })
                }),
            ),
            (
                // The object; a string for a call that was wrong; a list
                // of what was wrong with the text.
                "__ljos_createQmlObject",
                host(|e, a| {
                    let (Some(JsValue::String(base)), Some(JsValue::String(text))) =
                        (a.first(), a.get(1))
                    else {
                        return Ok(JsValue::String("Invalid arguments".into()));
                    };
                    let Some(parent) = object(e, a.get(2)) else {
                        return Ok(JsValue::String("Missing parent object".into()));
                    };
                    let place = match a.get(3) {
                        Some(JsValue::String(p)) => Some(p.as_str()),
                        _ => None,
                    };
                    Ok(
                        match e.native_for_script(|| e.text_object(base, text, parent, place)) {
                            Ok(o) => JsValue::Object(obj_to_u64(o)),
                            Err(TextFault::Call(m)) => JsValue::String(m),
                            Err(TextFault::Text(errors)) => JsValue::Array(
                                errors
                                    .into_iter()
                                    .map(|(url, e)| {
                                        JsValue::Map(vec![
                                            ("lineNumber".into(), JsValue::Number(e.line.into())),
                                            (
                                                "columnNumber".into(),
                                                JsValue::Number(e.column.into()),
                                            ),
                                            ("fileName".into(), JsValue::String(url)),
                                            ("message".into(), JsValue::String(e.message)),
                                        ])
                                    })
                                    .collect(),
                            ),
                        },
                    )
                }),
            ),
        ];
        for (name, f) in functions {
            js.host
                .set_global_function(name, f)
                .map_err(EngineError::js)?;
        }
        js.host
            .eval_script("dynamic", PRELUDE)
            .map_err(EngineError::js)?;
        Ok(())
    }
}

/// An error of the engine's as one of a text: `url:line:col: message` is
/// taken apart again, so that a script reads the place as numbers.
fn located(url: &str, message: String) -> ComponentTextError {
    let parsed = message
        .strip_prefix(url)
        .and_then(|rest| rest.strip_prefix(':'))
        .and_then(|rest| {
            let mut parts = rest.splitn(3, ':');
            let line = parts.next()?.parse().ok()?;
            let column = parts.next()?.parse().ok()?;
            Some((line, column, parts.next()?.trim_start().to_owned()))
        });
    match parsed {
        Some((line, column, message)) => ComponentTextError {
            line,
            column,
            message,
        },
        None => ComponentTextError {
            line: 0,
            column: 0,
            message,
        },
    }
}

#[cfg(feature = "js")]
/// The JS face of the makers. The argument checks are here because their
/// messages are what a QML author sees (Qt 6.11.2, by running qml6).
pub(crate) const PRELUDE: &str = r##"
(function () {
  "use strict";
  const g = globalThis;
  const Qt = g.Qt, objects = g.__ljos_objects;
  const component = g.__ljos_createComponent, resolved = g.__ljos_resolvedUrl;
  const fromText = g.__ljos_createQmlObject;
  const ofModule = g.__ljos_createModuleComponent;
  // What a text makes, or the error Qt's QML throws for it, which
  // `label` names.
  const made = (label, base, text, parent, place) => {
    text = String(text);
    if (text === "") return null;
    const made = fromText(base, text, parent, place === undefined ? undefined : String(place));
    if (typeof made === "string") throw new Error(label + "(): " + made);
    if (Array.isArray(made)) {
      const lines = made.map((e) =>
        "\n    " + e.fileName + ":" + e.lineNumber + ":" + e.columnNumber + ": " + e.message);
      const error = new Error(label + "(): failed to create object: " + lines.join(""));
      error.qmlErrors = made;
      throw error;
    }
    return made;
  };
  // `base` is the address of the file whose script asks; none for a script
  // that belongs to no file.
  const makers = (base) => ({
    createComponent(url, mode, parent, moduleParent) {
      if (typeof mode === "string") {
        if (arguments.length > 4) throw new Error("Qt.createComponent(): Invalid arguments");
        return ofModule(String(url), mode, parent, moduleParent);
      }
      if (arguments.length < 1 || arguments.length > 3) {
        throw new Error("Qt.createComponent(): Invalid arguments");
      }
      return component(base, typeof url === "string" ? url : String(url), mode, parent);
    },
    createQmlObject(text, parent, place) {
      if (arguments.length < 2 || arguments.length > 3) {
        throw new Error("Qt.createQmlObject(): Invalid arguments");
      }
      return made("Qt.createQmlObject", base, text, parent, place);
    },
    resolvedUrl(url) { return resolved(base, url); },
    // Qt runs the named file in the scope of the script that calls it. Here
    // a script's names are settled before it runs, by a compiler an
    // application need not carry, so what it would add is imported instead.
    include() {
      throw new Error("Qt.include(): " + (/\.js$/.test(base)
        ? "not supported: import the file instead (`.import \"file.js\" as Name`)"
        : "Can only be called from JavaScript files"));
    },
  });
  // The component type's makers in a file of Ljós's API, made with the
  // file's address (incubator/types.rs): `Qt.createComponent(address)` and
  // `Qt.createQmlObject(text, parent, place)` under the type's name.
  Object.defineProperty(g, "__ljos_typeStaticsAt", {
    value: Object.freeze({
      "QtQml.Component": (base) => ({
        load(address) {
          if (arguments.length !== 1) throw new Error("Component.load(): Invalid arguments");
          return component(base, String(address));
        },
        createFromText(text, parent, place) {
          if (arguments.length < 2 || arguments.length > 3) {
            throw new Error("Component.createFromText(): Invalid arguments");
          }
          return made("Component.createFromText", base, text, parent, place);
        },
      }),
    }),
  });
  const over = g.__ljos_overQt;
  Object.assign(Qt, makers(""));
  // The `Qt` of one module: everything the global one has, as its own,
  // and makers that know where the module's file is. One for each file
  // while a script has it, so that `Q[key]` for a `key` that says `Qt` is
  // the file's `Qt`.
  const made_at = new Map();
  Object.defineProperty(g, "__ljos_qt", {
    value: (url) => {
      const at = String(url);
      let qt = made_at.get(at)?.deref();
      if (qt === undefined) {
        qt = Object.assign(over(), makers(at));
        objects.add(qt);
        made_at.set(at, new WeakRef(qt));
      }
      return qt;
    },
  });
})();
"##;
