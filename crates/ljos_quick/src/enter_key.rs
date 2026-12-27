//! `EnterKey` (QtQuick): what the key that ends a line says on an
//! on-screen keyboard.

use ljos_engine::{LjosObject, QtObject};

/// `EnterKey`: only what it attaches to a text input.
#[derive(Debug, Default, LjosObject)]
#[ljos(
    module = "QtQuick",
    name = "EnterKey",
    attached = EnterKeyAttached,
    uncreatable
)]
pub struct EnterKey {}

/// What `EnterKey.` attaches to a text input.
#[derive(Debug, Default, LjosObject)]
#[ljos(name = "EnterKeyAttached")]
pub struct EnterKeyAttached {
    #[ljos(base)]
    pub object: QtObject,
    /// Kept and read back, with no effect: no host tells its keyboard yet.
    #[ljos(notify, rename = "type", enumeration = "Qt.EnterKeyType")]
    pub kind: i32,
}
