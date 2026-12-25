//! `TextField` (QtQuick.Templates): a `TextInput` with a background and a
//! placeholder, which takes its font and its colours from the controls
//! it is inside.
//!
//! Documentation: doc.qt.io/qt-6/qml-qtquick-controls-textfield.html;
//! pinned by `features/controls/text-field.feature`. What it shares with
//! `TextArea` is in [`crate::text_control`].

use std::rc::Rc;
use std::sync::OnceLock;

use ljos_engine::{Atom, Color, Cx, EngineError, LjosObject, ObjectId, ljos_impl};
use ljos_quick::TextInput;
use ljos_quick::focus::FocusReason;

use crate::inherit::{InheritState, Kind};
use crate::text_control::{self, FieldState, Props};

/// `TextField`.
#[derive(Debug, LjosObject)]
// A control's implicit size takes in its padding and background, and a
// program may set it, as a text input's own may not be.
#[ljos(
    module = "QtQuick.Templates",
    name = "TextField",
    extends = TextInput,
    writable_inherited(implicit_width, implicit_height)
)]
pub struct TextField {
    #[ljos(base)]
    pub input: TextInput,
    #[ljos(notify, holds = "Item")]
    pub background: Option<ObjectId>,
    #[ljos(notify, reset)]
    pub top_inset: f64,
    #[ljos(notify, reset)]
    pub left_inset: f64,
    #[ljos(notify, reset)]
    pub right_inset: f64,
    #[ljos(notify, reset)]
    pub bottom_inset: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_width: f64,
    #[ljos(notify, readonly)]
    pub implicit_background_height: f64,
    /// Shown by the style while the field is empty.
    #[ljos(notify)]
    pub placeholder_text: Atom,
    #[ljos(notify)]
    pub placeholder_text_color: Color,
    #[ljos(notify, readonly)]
    pub hovered: bool,
    #[ljos(notify, reset)]
    pub hover_enabled: bool,
    /// Why the field last got or lost the keyboard (`Qt.FocusReason`).
    #[ljos(notify, readonly, enumeration = "Qt.FocusReason")]
    pub focus_reason: i32,
    /// How the field takes the keyboard (`Qt.FocusPolicy`). Nothing is
    /// written here to begin with: Tab stops at the field because
    /// `activeFocusOnTab` is true, which reads back as `Qt.TabFocus`.
    #[ljos(notify, enumeration = "Qt.FocusPolicy")]
    pub focus_policy: i32,
    #[ljos(skip)]
    pub(crate) inherit: Rc<InheritState>,
    #[ljos(skip)]
    pub(crate) state: Rc<FieldState>,
}

impl Default for TextField {
    fn default() -> Self {
        let mut input = TextInput::default();
        // A field is a stop of the Tab key; a bare `TextInput` is not.
        input.editor.item.active_focus_on_tab = true;
        Self {
            input,
            background: None,
            top_inset: 0.0,
            left_inset: 0.0,
            right_inset: 0.0,
            bottom_inset: 0.0,
            implicit_background_width: 0.0,
            implicit_background_height: 0.0,
            placeholder_text: Atom::EMPTY,
            placeholder_text_color: Color::TRANSPARENT,
            hovered: false,
            hover_enabled: true,
            focus_reason: FocusReason::Other as i32,
            focus_policy: crate::control::focus_policy::NONE,
            inherit: Rc::default(),
            state: Rc::default(),
        }
    }
}

impl TextField {
    pub(crate) fn props() -> &'static Props {
        static PROPS: OnceLock<Props> = OnceLock::new();
        PROPS.get_or_init(|| Props {
            kind: Kind::TextField,
            background: Self::BACKGROUND.index,
            insets: [
                Self::LEFT_INSET.index,
                Self::TOP_INSET.index,
                Self::RIGHT_INSET.index,
                Self::BOTTOM_INSET.index,
            ],
            implicit_background: [
                Self::IMPLICIT_BACKGROUND_WIDTH.index,
                Self::IMPLICIT_BACKGROUND_HEIGHT.index,
            ],
            placeholder_text: Self::PLACEHOLDER_TEXT.index,
            hovered: Self::HOVERED.index,
            hover_enabled: Self::HOVER_ENABLED.index,
            focus_reason: Self::FOCUS_REASON.index,
            focus_policy: Self::FOCUS_POLICY.index,
        })
    }
}

#[ljos_impl]
impl TextField {
    /// A press landed on the field; `event` is a `MouseEvent`.
    #[ljos(signal, name = "pressed", object = "MouseEvent")]
    fn press_signal(event: Option<ObjectId>);

    #[ljos(signal, object = "MouseEvent")]
    fn released(event: Option<ObjectId>);

    /// The press stayed where it was for the platform's hold time.
    #[ljos(signal, name = "pressAndHold", object = "MouseEvent")]
    fn press_and_hold(event: Option<ObjectId>);

    #[ljos(on_complete)]
    fn completed(cx: &Cx) -> Result<(), EngineError> {
        text_control::completed(cx.engine, cx.this, Self::props())
    }
}
