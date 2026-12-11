//! Rules of the non-visual core: `QtObject`, `Timer`, `Connections`, `Binding`,
//! `Synchronizer`.

pub(crate) mod connections;
pub(crate) mod synchronizer;

use super::Area;

pub(super) const AREA: Area = Area {
    types: &[("QtObject", "Object")],
    members: &[],
};
