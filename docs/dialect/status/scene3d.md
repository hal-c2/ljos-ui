# Scene3D

What a file draws in three dimensions: Qt's 3D scenes, `QtQuick3D` and its
`Helpers`, `Particles3D` and `Physics`, whose types the `Ljos.Scene3D`
family has under their own names
([DIALECT.md §4.1](../../DIALECT.md#41-modules)). Written only by the lane
building this area.

Built:

- Every type of `QtQuick3D` in `Ljos.Scene3D`: the view, cameras, lights,
  models, materials, textures, instancing, skinning and the `Quaternion`
  singleton.
- Every type of `QtQuick3D.Helpers` in `Ljos.Scene3D.Helpers` but the
  three that work on render passes' textures (Remaining), the four written
  in QML (`AxisHelper`, `DebugView`, `OrbitCameraController`,
  `WasdController`) among them.
- Every type of `QtQuick3D.Particles3D` in `Ljos.Scene3D.Particles`, and of
  `QtQuick3D.Physics` in `Ljos.Scene3D.Physics`.
- `QtQuick3D.AssetUtils`' `RuntimeLoader` in `Ljos.Scene3D`, its import
  lowered to `Ljos.Scene3D` (#1379).
- The four imports lowered to their `Ljos.Scene3D` modules (§6.1). The
  family shares `Camera` with `Ljos.Media` and `Material` with
  `Ljos.Controls.Material`: as in Qt, a file names the type of the module it
  imports last.

Remaining:

- `QtQuick3D.Effects`, which has no Ljós name yet.
- `QuadTextureProvider`, `RenderOutputProvider` and `SimpleQuadRenderer`
  of `QtQuick3D.Helpers`, which are not registered: Ljós has no
  `RenderPass` API for them to read or draw into
  ([quick3d.md's non-goals](../../quick3d.md#non-goals-for-now)).
- Members Ljós's API would name otherwise than Qt's, if any.
