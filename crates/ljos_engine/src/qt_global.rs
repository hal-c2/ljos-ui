//! The object the `Qt` global is.
//!
//! `Qt` has a name, signals and an address of its own, as any object has.
//! Its functions and enums are a plain script object, which reading them
//! needs no more than; the object behind it is made the first time a script
//! asks for what only an object has, which most applications never do.

use core::cell::Cell;

use alloc::rc::Rc;
use alloc::string::ToString;

use ljos_js::{HostError, HostFn, JsHost, JsValue};

use crate::builtins::QtObject;
use crate::engine::Engine;
use crate::error::EngineError;
use crate::ids::ObjectId;
use crate::js::obj_to_u64;
use crate::{LjosObject, ljos_impl};

#[derive(Debug, Default, LjosObject)]
#[ljos(name = "Qt", extends = QtObject, uncreatable)]
pub(crate) struct QtGlobal {
    #[ljos(base)]
    pub base: QtObject,
}

#[ljos_impl]
impl QtGlobal {
    /// The text a script reads is translated anew.
    #[ljos(signal, name = "uiLanguageChanged")]
    fn ui_language_changed();
}

/// The object, once a script has asked for it.
#[derive(Default)]
struct Made(Cell<Option<ObjectId>>);

impl Engine {
    fn qt_object(&self) -> Result<ObjectId, EngineError> {
        let made = self.extension::<Made>();
        if let Some(object) = made.0.get() {
            return Ok(object);
        }
        let object = self.create_native(QtGlobal::default(), None)?;
        made.0.set(Some(object));
        Ok(object)
    }

    /// Tells the scripts that listen that `Qt.uiLanguage` is another one.
    /// Nobody listens to an object nobody has asked for.
    pub(crate) fn tell_ui_language_changed(&self) {
        if let Some(object) = self.extension::<Made>().0.get() {
            let _ = self.emit_by_name(object, "uiLanguageChanged", &[]);
        }
    }

    pub(crate) fn install_qt_object(&self, host: &JsHost) -> Result<(), EngineError> {
        let weak = Rc::downgrade(&self.inner);
        let object: HostFn = Rc::new(move |_scope, _args| {
            let Some(inner) = weak.upgrade() else {
                return Ok(JsValue::Undefined);
            };
            Engine::from_inner(inner)
                .qt_object()
                .map(|o| JsValue::Object(obj_to_u64(o)))
                .map_err(|e| HostError::msg(e.to_string()))
        });
        host.set_global_function("__ljos_qtObject", object)
            .map_err(EngineError::js)?;
        host.eval_script("qt-object", PRELUDE)
            .map_err(EngineError::js)
            .map(drop)
    }
}

/// What a script reads through the object. Assigning goes through it too,
/// so that a signal refuses it as every object's signal does.
pub(crate) const PRELUDE: &str = r##"
(function () {
  "use strict";
  const g = globalThis, Qt = g.Qt;
  const object = g.__ljos_qtObject;
  for (const name of ["objectName", "objectNameChanged", "uiLanguageChanged"]) {
    Object.defineProperty(Qt, name, {
      get() { return object()[name]; },
      set(v) { object()[name] = v; },
      enumerable: true, configurable: true,
    });
  }
  // What takes an object is given the one `Qt` is (js.rs, js_to_value).
  Object.defineProperty(Qt, "__ljosSelf", { get() { return object(); } });
  Object.defineProperty(Qt, "toString", {
    value: function toString() { return object().toString(); },
  });
  Object.defineProperty(Qt, "destroy", {
    value: function destroy() {
      throw new Error("Invalid attempt to destroy() an indestructible object");
    },
  });
  // Qt's list of `Qt`'s names has none of the three.
  g.__ljos_unlisted("__ljosSelf", "toString", "destroy");
})();
"##;
