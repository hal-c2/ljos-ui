//! The application's accessibility tree on a phone, for TalkBack and the
//! system's other accessibility services (ARCHITECTURE.md §14): AccessKit's
//! Android adapter on the activity's surface view, told what the desktop's
//! adapters are told, egui's tree with the scene's grafted in.
//!
//! The adapter answers the system on the activity's thread from the last
//! tree it was given; the application's thread gives it a tree after each
//! pass, and hears what the services asked for before the next.

use std::sync::{Arc, Mutex};

use accesskit_android::InjectingAdapter;
use accesskit_android::jni::errors::{Error, Result};
use accesskit_android::jni::objects::{JClass, JObject, JString, WeakRef};
use accesskit_android::jni::{JNIEnv, JavaVM};
use egui::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use ljos_egui::QmlView;

/// What the system's services asked for since the last pass.
#[derive(Default)]
struct Asked {
    /// A service began to read the tree, which is sent whole.
    activated: bool,
    actions: Vec<ActionRequest>,
}

type Wake = Arc<dyn Fn() + Send + Sync>;

/// The local references an attach makes: the loader, the class's name, the
/// class, the view, and what an exception's text takes.
const LOCAL_REFS: i32 = 8;

/// The adapter's side, on the activity's thread.
struct Heard {
    asked: Arc<Mutex<Asked>>,
    wake: Wake,
}

impl ActivationHandler for Heard {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        // egui makes its tree only once asked; the pass this wakes sends it.
        crate::lock(&self.asked).activated = true;
        (self.wake)();
        None
    }
}

impl ActionHandler for Heard {
    fn do_action(&mut self, request: ActionRequest) {
        crate::lock(&self.asked).actions.push(request);
        (self.wake)();
    }
}

/// The tree for the system's services, kept by the application's thread.
pub(crate) struct Accessibility {
    asked: Arc<Mutex<Asked>>,
    wake: Wake,
    /// The adapter and the view it is on, once an activity had one.
    on: Option<(WeakRef, InjectingAdapter)>,
    /// The adapter was told the scene's tree (`QmlView::graft_updates`).
    told: bool,
    /// egui's tree as last sent, which egui sends again unchanged.
    sent_root: Option<TreeUpdate>,
}

impl Accessibility {
    pub(crate) fn new(wake: Wake) -> Self {
        Self {
            asked: Arc::default(),
            wake,
            on: None,
            told: false,
            sent_root: None,
        }
    }

    /// Hangs the tree from the surface view of the activity in front. An
    /// activity made anew has a view of its own, and gets an adapter of its
    /// own; the one before is let go of.
    pub(crate) fn attach(&mut self) {
        let android = ndk_context::android_context();
        // SAFETY: the process's VM, which android-activity recorded and
        // which lives as long as the process.
        let vm = match unsafe { JavaVM::from_raw(android.vm().cast()) } {
            Ok(vm) => vm,
            Err(e) => return log::warn!("the accessibility tree is not on the screen: {e}"),
        };
        // For good: the adapter is told from this thread after every pass.
        let mut env = match vm.attach_current_thread_permanently() {
            Ok(env) => env,
            Err(e) => return log::warn!("the accessibility tree is not on the screen: {e}"),
        };
        let context = android.context();
        // In a frame of its own: this thread stays attached for good, so the
        // local references made here (the loader, the class, the view) are
        // otherwise never let go of, and an ended activity's view would be
        // kept alive by them.
        let attached = env.with_local_frame(LOCAL_REFS, |env| -> Result<()> {
            if let Err(e) = self.try_attach(env, context) {
                // What Java threw says why, and is not left pending for the
                // next call from this thread.
                let thrown = env
                    .exception_occurred()
                    .ok()
                    .filter(|t| !t.is_null())
                    .and_then(|t| {
                        env.exception_clear().ok()?;
                        let text = env
                            .call_method(&t, "toString", "()Ljava/lang/String;", &[])
                            .and_then(|v| v.l())
                            .ok()?;
                        env.get_string(&JString::from(text)).ok().map(String::from)
                    });
                let _ = env.exception_clear();
                match thrown {
                    Some(thrown) => {
                        log::warn!("the accessibility tree is not on the screen: {thrown}");
                    }
                    None => log::warn!("the accessibility tree is not on the screen: {e}"),
                }
            }
            Ok(())
        });
        if let Err(e) = attached {
            log::warn!("the accessibility tree is not on the screen: {e}");
        }
    }

    fn try_attach(&mut self, env: &mut JNIEnv<'_>, context: *mut std::ffi::c_void) -> Result<()> {
        // SAFETY: the application's Context, a global reference the
        // activity glue keeps for the process.
        let context = unsafe { JObject::from_raw(context.cast()) };
        // Through the Context's loader: this thread's own knows only the
        // framework's classes.
        let loader = env
            .call_method(&context, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        let name: JString<'_> = env.new_string("dev.ljos.LjosActivity")?;
        let class = env
            .call_method(
                &loader,
                "loadClass",
                "(Ljava/lang/String;)Ljava/lang/Class;",
                &[(&name).into()],
            )?
            .l()?;
        let host = env
            .call_static_method(
                JClass::from(class),
                "accessibilityHost",
                "()Landroid/view/View;",
                &[],
            )?
            .l()?;
        if host.is_null() {
            return Ok(());
        }
        if let Some((view, _)) = &self.on
            && view.is_same_object(&*env, &host)?
        {
            return Ok(());
        }
        // First: it takes its delegate off its view before a new one is put
        // on, both on the activity's thread in turn.
        self.on = None;
        let heard = || Heard {
            asked: Arc::clone(&self.asked),
            wake: Arc::clone(&self.wake),
        };
        let adapter = InjectingAdapter::new(env, &host, heard(), heard());
        let view = env.new_weak_ref(&host)?.ok_or(Error::NullPtr("the view"))?;
        self.on = Some((view, adapter));
        // A new adapter has been told nothing.
        self.told = false;
        self.sent_root = None;
        Ok(())
    }

    /// Before a pass: egui makes its tree once a service has asked for
    /// it, and hands each action to the widget or item it is for.
    pub(crate) fn hear(&mut self, ctx: &egui::Context, events: &mut Vec<egui::Event>) {
        let mut asked = crate::lock(&self.asked);
        if std::mem::take(&mut asked.activated) {
            ctx.enable_accesskit();
            self.told = false;
            self.sent_root = None;
        }
        events.extend(
            asked
                .actions
                .drain(..)
                .map(egui::Event::AccessKitActionRequest),
        );
    }

    /// After a pass: what egui said of its tree, `root`, and the scene's
    /// tree under it. Whether another pass is wanted to say where the
    /// focus is.
    pub(crate) fn tell(&mut self, root: Option<TreeUpdate>, view: &mut QmlView) -> bool {
        let (Some(root), Some((_, adapter))) = (root, self.on.as_mut()) else {
            return false;
        };
        let updates = view.graft_updates(root, &mut self.told);
        if updates.grafted.is_some() || self.sent_root.as_ref() != Some(&updates.root) {
            self.sent_root = Some(updates.root.clone());
            adapter.update_if_active(|| updates.root);
            if let Some(grafted) = updates.grafted {
                adapter.update_if_active(|| grafted);
            }
        }
        updates.again
    }
}
