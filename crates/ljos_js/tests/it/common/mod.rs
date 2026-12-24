//! A tiny object store standing in for the Engine.
#![allow(dead_code)]

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use ljos_js::{FnId, HostError, HostObjects, HostTypeId, JsHost, JsRef, JsValue, Scope, Seen};

#[derive(Default)]
pub struct Obj {
    pub ty: u32,
    pub props: HashMap<u32, JsValue>,
}

/// Property ids used by the tests.
pub const WIDTH: u32 = 0;
pub const HEIGHT: u32 = 1;
/// A property whose getter calls back into JS through `reenter`.
pub const DERIVED: u32 = 2;
pub const RO: u32 = 3;
pub const FAIL: u32 = 4;
pub const CHILD: u32 = 5;
pub const M_ADD: u32 = 0;
pub const M_ECHO: u32 = 1;

#[derive(Default)]
pub struct Store {
    pub objects: RefCell<HashMap<u64, Obj>>,
    pub ty: RefCell<Option<HostTypeId>>,
    pub log: RefCell<Vec<String>>,
    pub reenter: RefCell<Option<FnId>>,
    pub released: RefCell<Vec<u64>>,
    pub gets: std::cell::Cell<u64>,
    /// The types objects are named by, and what stands for each.
    pub named: RefCell<HashMap<u64, u32>>,
    pub statics: RefCell<Vec<JsRef>>,
    pub asked: std::cell::Cell<u64>,
    /// What `attached_named` answers with, by object and name, and what it
    /// was asked: the name and the file that read it.
    pub attached: RefCell<HashMap<(u64, String), u64>>,
    pub attached_asked: RefCell<Vec<(String, String)>>,
    /// What a shadowed name is to a module, by the two; nothing is asked
    /// of another module than those named here.
    pub seen: RefCell<HashMap<(&'static str, &'static str), Seen>>,
}

impl Store {
    pub fn insert(&self, id: u64, width: f64, height: f64) {
        let mut o = Obj::default();
        o.props.insert(WIDTH, JsValue::Number(width));
        o.props.insert(HEIGHT, JsValue::Number(height));
        self.objects.borrow_mut().insert(id, o);
    }
}

impl HostObjects for Store {
    fn type_of(&self, obj: u64) -> Result<Option<HostTypeId>, HostError> {
        if self.objects.borrow().get(&obj).is_none() {
            return Ok(None);
        }
        Ok(*self.ty.borrow())
    }

    fn get<'js>(&self, scope: &Scope<'js>, obj: u64, prop: u32) -> Result<JsValue, HostError> {
        self.gets.set(self.gets.get() + 1);
        match prop {
            DERIVED => {
                // Calls back into JS from inside a getter (re-entrancy).
                let f = self.reenter.borrow().expect("reenter fn");
                Ok(scope.call(f, &[JsValue::Object(obj)])?)
            }
            FAIL => Err(HostError::msg("boom from getter")),
            CHILD => Ok(JsValue::Object(obj + 1)),
            _ => Ok(self
                .objects
                .borrow()
                .get(&obj)
                .and_then(|o| o.props.get(&prop).cloned())
                .unwrap_or(JsValue::Undefined)),
        }
    }

    fn set<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        prop: u32,
        value: JsValue,
    ) -> Result<(), HostError> {
        self.log
            .borrow_mut()
            .push(format!("set {obj}.{prop} = {value:?}"));
        if let Some(o) = self.objects.borrow_mut().get_mut(&obj) {
            o.props.insert(prop, value);
        }
        Ok(())
    }

    fn call<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        method: u32,
        args: Vec<JsValue>,
    ) -> Result<JsValue, HostError> {
        self.log
            .borrow_mut()
            .push(format!("call {obj}.{method}({args:?})"));
        if args.first() == Some(&JsValue::String("panic".into())) {
            panic!("host callback panicked");
        }
        match method {
            M_ADD => {
                let sum: f64 = args
                    .iter()
                    .filter_map(|a| {
                        if let JsValue::Number(n) = a {
                            Some(*n)
                        } else {
                            None
                        }
                    })
                    .sum();
                Ok(JsValue::Number(sum))
            }
            _ => Ok(JsValue::Array(args.to_vec())),
        }
    }

    fn attached_named<'js>(
        &self,
        _scope: &Scope<'js>,
        obj: u64,
        name: &str,
        script: &str,
    ) -> Option<JsValue> {
        self.attached_asked
            .borrow_mut()
            .push((name.to_owned(), script.to_owned()));
        let attached = self.attached.borrow();
        attached
            .get(&(obj, name.to_owned()))
            .map(|made| JsValue::Object(*made))
    }

    fn named_type(&self, obj: u64) -> Option<u32> {
        self.asked.set(self.asked.get() + 1);
        self.named.borrow().get(&obj).copied()
    }

    fn type_statics<'js>(&self, _scope: &Scope<'js>, ty: u32) -> Option<JsRef> {
        self.statics.borrow().get(ty as usize).cloned()
    }

    fn seen(&self, _obj: u64, name: &str, module: &str) -> Seen {
        self.seen
            .borrow()
            .get(&(name, module))
            .copied()
            .unwrap_or(Seen::Elsewhere)
    }

    fn released(&self, obj: u64) {
        self.released.borrow_mut().push(obj);
    }
}

pub fn type_def() -> ljos_js::TypeDef {
    use ljos_js::{MethodDef, PropDef, TypeDef};
    let p = |name: &str, id, writable| PropDef {
        name: name.into(),
        id,
        writable,
        part: false,
    };
    TypeDef {
        name: "Item".into(),
        props: vec![
            p("width", WIDTH, true),
            p("height", HEIGHT, true),
            p("derived", DERIVED, false),
            p("ro", RO, false),
            p("fail", FAIL, false),
            p("child", CHILD, false),
        ],
        methods: vec![
            MethodDef {
                name: "add".into(),
                id: M_ADD,
                copied: 0,
                hidden: false,
            },
            MethodDef {
                name: "echo".into(),
                id: M_ECHO,
                copied: 0,
                hidden: false,
            },
        ],
        ..Default::default()
    }
}

pub fn host_with_store() -> (JsHost, Rc<Store>) {
    let host = JsHost::new(ljos_js::JsConfig::default()).unwrap();
    let store = Rc::new(Store::default());
    host.set_host_objects(store.clone());
    let ty = host.register_type(&type_def()).unwrap();
    *store.ty.borrow_mut() = Some(ty);
    (host, store)
}
