//! `QtQuick3D.Physics` as a module library: `ljos_quick3d_physics`'s own
//! `register`, behind the header the runtime's loader reads before it calls
//! it (docs/research/15-runtime-modules.md §3.2). It takes the scene from
//! the QtQuick3D library, which the set's manifest has the runtime load
//! first.

use ljos_quick3d_module as _;

ljos_dylib::export_module!(
    ["QtQuick3D.Physics", "Ljos.Scene3D.Physics"],
    ljos_quick3d_physics::register,
);
