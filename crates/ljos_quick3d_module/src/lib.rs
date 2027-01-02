//! `QtQuick3D` as a module library: `ljos_quick3d`'s own `register`, behind
//! the header the runtime's loader reads before it calls it
//! (docs/research/15-runtime-modules.md §3.2). It gives the runtime what
//! draws a scene (`ljos_3d::host`) with the types. wgpu is the runtime's
//! where that draws its windows with it, and otherwise in here.

ljos_dylib::export_module!(
    [
        "QtQuick3D",
        "QtQuick3D.AssetUtils",
        "QtQuick3D.Effects",
        "QtQuick3D.Helpers",
        "QtQuick3D.Particles3D",
        "Ljos.Scene3D",
        "Ljos.Scene3D.Effects",
        "Ljos.Scene3D.Helpers",
        "Ljos.Scene3D.Particles",
    ],
    ljos_quick3d::register,
);
