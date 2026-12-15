# QtQuick3D on Ljós

QtQuick3D QML runs on Ljós natively and on the web, with `qml6` as the oracle. One wgpu renderer, `ljos_3d`, draws the scene everywhere. ARCHITECTURE.md §7.8 is the short form of this document and wins where the two differ.

Sources: [Qt Quick 3D](https://doc.qt.io/qt-6/qtquick3d-index.html), [View3D](https://doc.qt.io/qt-6/qml-qtquick3d-view3d.html), [Node](https://doc.qt.io/qt-6/qml-qtquick3d-node.html), [Model](https://doc.qt.io/qt-6/qml-qtquick3d-model.html), [PerspectiveCamera](https://doc.qt.io/qt-6/qml-qtquick3d-perspectivecamera.html), [DirectionalLight](https://doc.qt.io/qt-6/qml-qtquick3d-directionallight.html), [DefaultMaterial](https://doc.qt.io/qt-6/qml-qtquick3d-defaultmaterial.html), [SceneEnvironment](https://doc.qt.io/qt-6/qml-qtquick3d-sceneenvironment.html), [Qt Quick 3D coordinate system](https://doc.qt.io/qt-6/qtquick3d-coordinate-system.html). The Qt documentation only; no Qt source (CLEAN_ROOM.md).

## Goals

1. **Real QtQuick3D QML.** The types, properties, defaults and pictures of the Qt 6 module that applications use:
   - `View3D`, including as an item in a 2D scene;
   - the `Node` hierarchy;
   - `Model` with `#Cube`, `#Sphere`, `#Cylinder`, `#Cone`, `#Rectangle`, custom geometry and `.mesh` files;
   - perspective, orthographic, frustum (`FrustumCamera`) and custom (`CustomCamera`) cameras;
   - directional, point and spot lights;
   - `DefaultMaterial` and `PrincipledMaterial`;
   - `Texture`;
   - `SceneEnvironment` (clear colour, skybox and image-based light, antialiasing) and its `DebugSettings` (wireframe, material overrides);
   - shadows;
   - glTF through `RuntimeLoader`;
   - picking;
   - QML animations on 3D properties.
2. **One renderer, every target.** The same crate draws natively through egui's wgpu device and on the web into a `<canvas>` (WebGPU, WebGL2 where WebGPU is missing).
3. **Beat qml6** on startup, frame time and memory for the same QML (§ Performance).
4. **A still scene costs nothing.** Nothing polls: a view draws when its scene changed or an animation runs, and is a single blit otherwise (ARCHITECTURE.md goal 8).

## Non-goals (for now)

- **2D items in 3D beyond clicks.** Items in 3D take presses and what follows them, not hover or the wheel; their pictures are CPU pixels, not a texture shared on the GPU.
- **What custom shaders cannot have yet.** `AO_TEXTURE` and `NORMAL_ROUGHNESS_TEXTURE` in a material: those are drawn after the scene pass, for the post passes, and a material would need them before. `DEPTH_TEXTURE` is there: a scene with a material that names it draws the depth of what writes depth first, not moved by a custom vertex shader, as the post passes' depth is not. `MORPH_*` built-ins, as morph targets are applied when a file is built. A snippet on the network is not read.
- **XR.**
- **Qt's render-pass API.** Ljós has no `RenderPass` API, so none of what makes a pass or works on its textures is registered: `RenderPass`, `SubRenderPass`, `ColorAttachment`, `DepthStencilAttachment`, `DepthTextureAttachment`, `RenderPassTexture`, `RenderTargetBlend`, `PipelineStateOverride`, `RenderablesFilter` and the `ContentLayer` flags it filters by, a pass's `AddDefine` command, `RenderExtension` and `TextureProviderExtension` from `QtQuick3D`, and `QuadTextureProvider`, `RenderOutputProvider` and `SimpleQuadRenderer` from `QtQuick3D.Helpers`. The rest of the Helpers module is built (M10, M11, M12). `crates/qml_compat/src/tests/scene3d.rs` holds the list (`RENDER_PASSES`).
- **Types not built yet**, each with the issue that builds it, the list `NOT_YET` beside `RENDER_PASSES`:
  - `CubeMapTexture`: #1387.
  - `SpecularGlossyMaterial`: #1391.
  - Baked lightmaps, `BakedLightmap`, `Lightmapper` and `LightmapperOutputWindow`: #1392.
- **`TextureData` with depth or a block-compressed format.** Both are reported in the log and not drawn.
- **Animations in a glTF file**, so a skin's joints and a mesh's morph weights stay as the file leaves them. Joints move when QML moves them.
- **`FileInstancing`'s binary tables** (`.bin`, written by Qt's `instancer` tool): only the XML form is read. A `.bin` source warns and draws nothing.
- **`RandomInstancing.gridSpacing`.**
- **Matching Qt's pictures bit for bit.** Pixel features compare within a stated tolerance, as the 2D pictures do.
- **Opening the GL painter's 3D device on a context of its own before the first frame.** The build ends before EGL's display is up, so there is nothing to overlap it with yet (§ The painter).

## Modules and interfaces

Small interfaces, deep implementations. Each seam has one adapter on each side.

```
QML (IR) ──▶ ljos_quick3d types ──writes──▶ ljos_3d::Scene ──Arc──▶ DrawOp (View3D)
                                                                     │
               ┌─────────────────────────────────────────────────────┼──────────────────┐
               ▼                                                     ▼                  ▼
  ljos_egui::scene3d (egui-wgpu callback)      ljos_3d::Offscreen + readback   ljos_3d::SurfaceView
  shell's wgpu painter; the GL painter with    R, CPU painter, snapshots,       web <canvas>, own windows
  wgpu on its own context (gl_scene3d)         tests
               └──────────────── all draw with ljos_3d::Renderer ───────────────────────┘
```

| Crate | Owns | Interface | Depends on |
|---|---|---|---|
| `ljos_3d` | the scene (nodes, transforms, meshes, materials, cameras, lights, environment, revision), the QML-to-scene mapping both hosts share, the renderer, its shaders and GPU caches | `Scene` (`add`, `remove`, `node_mut`, `set_camera`, `set_environment`, `revision`, `same_as`, `walk`); `qml::{SceneSource, build, Type3d, Prop3d, enums, defaults}`; `SceneSlot`; `fetch::{Fetch, join, fetch_all}`; with `gpu`: `Renderer::{new, render, prepare_blit, blit}`, `Target`, `Offscreen`, `Gpu`, `SurfaceView::{new, with_gpu}` | slotmap, thiserror; wgpu with `gpu` |
| `ljos_quick3d` (M2) | the QML types of `QtQuick3D`, the item that is `View3D`, the engine's adapters to the mapping (`EngineSource`) and to files (`EngineFetch`) | `register(&mut Registry)`, like `ljos_lottie` | `ljos` facade, `ljos_3d` without `gpu` |
| `ljos_egui`, feature `quick3d` | the egui-wgpu adapter | `Scene3dResources::{install, retain}`, `Scene3dPaint::shape(rect)` | egui-wgpu, `ljos_3d` |
| `ljos_shell` | turning `quick3d` on; the GL painter's 3D views (wgpu on its context) | none of its own | `ljos_egui[quick3d]`, `ljos_3d`, wgpu (`gles`) |
| ljos-web | the wasm-bindgen wrapper, the canvas, its object graph's `SceneSource` and `Fetch` | its own, over `SurfaceView`, `SceneSlot` and `qml::build` | `ljos_3d` |

**Which crates may touch wgpu:** `ljos_3d` (feature `gpu`), `ljos_egui` (feature `quick3d`) and `ljos_shell` (ARCHITECTURE.md §4, crate rules). `ljos_render`'s B1 backend joins them when it is built. The QML types never see a device: they write the scene, so they run and test with no GPU.

**The IR/runtime seam.** QtQuick3D is a module of native types like any other (ARCHITECTURE.md §5.5): the compiler sees them through `ljos.txt`, and the engine runs them from IR. The scene is the 3D side's retained tree. Each 3D object owns a `NodeId` in the `Scene` of its `View3D` (or of the `View3D` whose `importScene` names it), and a property write is a write to that node, which bumps the revision. `View3D` holds the scene in an `Arc` and paints a `DrawOp` with it. On a change it makes a new `Arc` (copy on write, `Arc::make_mut`), so a frame in flight keeps the scene it was given.

**The paint seam.** `ljos_egui::scene3d` uses egui-wgpu's paint callback:
- `prepare` renders the scene into the view's `Target`, on egui's device and egui's encoder, before egui's pass begins;
- `paint` blits the target into egui's pass, where egui has set the viewport and scissor to the item.

So the 3D picture lands in paint order: items declared after the `View3D` are drawn over it and items before it under it, with no extra pass and no copy back to the CPU. A target is kept per view key and dropped by `retain` when the view goes.

**The GL seam.** The GL painter stays the default where EGL is (§ The painter), and draws 3D on its own context: `ljos_shell::gl_scene3d` hands wgpu's GL backend the painter's EGL context (`wgpu::hal::gles::Adapter::new_external`, then `Instance::create_adapter_from_hal`) the first time a view is drawn. A second wgpu instance on GL (`Offscreen`, when a picture is taken of a view) releases what is current on the shared EGL display, so the painter asks EGL rather than trusting what it last made current. Each frame, before egui's meshes:
- every view whose revision or size changed is drawn into its own `Target`, all in one submission;
- the view's callback becomes a mesh over its rect that samples the target's GL texture (`Texture::as_hal`), so it is clipped, blended and drawn in part like any other mesh;
- wgpu gets back the state it set when its device was opened (its vertex array, pack and unpack alignment of 1) before it works, and the painter gets its own back after (the window's framebuffer, no vertex array, no sampler objects, no pixel-unpack buffer, the default pixel store, the capabilities wgpu turns on off);
- a target whose view the whole frame no longer shows is dropped, while the context is current.

The present comparison takes a view whose scene is the same `Arc` at the same size and rect as unchanged, so a still view in a window where something else moves is not drawn again. A context wgpu cannot use (older than GL 3.3 or GLES 3) draws no 3D and says so once; it does not fall back to the read-back path, because wgpu's own EGL context would take the painter's off the thread.

**The off-screen seam.** R (vello_cpu), the processor's painter, the MCP snapshot and the BDD pictures have no wgpu pass. For them `ljos_3d::Offscreen` renders on a device of its own and reads the picture back, and the view paints it as an image. The readback happens only when the revision or size changed, so idle stays free; a view not drawn in a frame lets go of its picture at the end of it.

**The web seam.** `ljos_3d::SurfaceView` draws a scene into a surface of its own, a `<canvas>` on the web (§ The web seam (SurfaceView), below), and the scene comes from the same mapping the native types use (§ The web embedding contract).

### The web seam (SurfaceView)

For a host with no egui and so no device to share: a web page, or a native window of an application's own. The whole interface is five calls.

| Call | Why it is there |
|---|---|
| `async SurfaceView::new(target, width, height) -> Result<_, SurfaceViewError>` | The host gives a `wgpu::SurfaceTarget` (`Canvas(HtmlCanvasElement)` or `OffscreenCanvas` on the web, a window natively) and its size in device pixels (CSS size times `devicePixelRatio`). The view makes its instance, adapter, device and surface, and sets the canvas's `width` and `height`. Asynchronous because a browser answers only through promises. |
| `SurfaceView::with_gpu(&gpu, target, width, height)` | A further view on the device and renderer of `gpu` (`SurfaceView::gpu` of the first view, or `Gpu::new()`), so the views on a page share what they draw. Makes only the surface and the view's target. |
| `backend() -> wgpu::Backend` | `BrowserWebGpu` or `Gl` (WebGL2). The choice is made inside `new`, and a host has no other way to know which it got: for its diagnostics, and to warn where WebGL2's limits matter. |
| `resize(width, height)` | Device pixels again. The host owns layout and knows when the canvas changed size; the view does not observe it. The next `draw` draws whatever the revision. |
| `draw(&Scene) -> bool` | Draws and presents if the scene's revision or the size changed since the last present; returns whether it did. |

- **Who chooses the backend.** `new` takes WebGPU when the browser has `navigator.gpu` and an adapter answers, else WebGL2 (`wgpu::util::new_instance_with_webgpu_detection`). A host that wants WebGL2 regardless hides WebGPU from the page; the interface takes no backend option until a host needs one.
- **When it draws.** Only when the host calls `draw`. The view has no frame loop, no `requestAnimationFrame` and no timer. An unchanged scene costs a comparison and no GPU call, so a host may call `draw` from every frame callback it already has, or only when its scene changed. Revisions are unique across scenes (`Scene::revision`), so handing it another scene draws.
- **What the canvas keeps.** The last presented picture, until the next `draw`. A still scene costs nothing.
- **Lost surfaces.** A surface that is lost or out of date is configured again and drawn in the same call, because a host that draws on change would not call again. A timed-out or hidden one is not drawn, and `draw` returns `false`; the next call draws it.
- **Errors** (`SurfaceViewError`, thiserror): the surface could not be made, no adapter, no device, or no format the renderer can draw into. `draw` and `resize` do not fail.
- **Colour.** The surface takes a format without the sRGB suffix (`Bgra8Unorm` or `Rgba8Unorm` on WebGPU, `Rgba8Unorm` on WebGL2) and the renderer's picture, already sRGB, is copied, not encoded again. The alpha is premultiplied where the surface offers it (WebGPU); WebGL2's canvas is premultiplied by default, so a transparent background shows the page on both.
- **No wasm-bindgen in `ljos_3d`.** The JavaScript-facing wrapper belongs to the host (ljos-web), which knows its own embedding; `ljos_3d` stays a plain Rust interface that builds for `wasm32-unknown-unknown`.

**Proven in a browser.** A harness outside the repository wraps `SurfaceView` with wasm-bindgen, draws the lit cube of `tests/it/spike_scene.rs` into a 400×300 canvas and checks it in headless Chromium, once on WebGPU and once with WebGPU hidden so it falls back to WebGL2. On both, on RADV (WebGL2 through ANGLE on Vulkan):
- the canvas equals the native off-screen picture (`cargo run -p ljos_3d --example lit_cube -- native.png 400 300`) exactly, at 400×300 and after a resize to 200×150; the check allows 3 per channel on all but 0.5 % of the pixels;
- an unchanged scene returns `false` and makes no WebGPU or WebGL call, counted by wrapping `GPUQueue`, `GPUCanvasContext` and `WebGL2RenderingContext`;
- a new revision of the same scene draws again.

### The web embedding contract

A web host (ljos-web) holds the same QtQuick3D objects the native engine does, in an object graph of its own, and draws them into a `<canvas>`. Everything that decides what the picture is lives in `ljos_3d`, which builds for `wasm32-unknown-unknown`, so the two hosts share it rather than agree on it. The host writes the adapters; `ljos_3d` writes the rules.

| Piece | In `ljos_3d` | The web host implements |
|---|---|---|
| **The mapping** | `qml::SceneSource`, `qml::build(&src, view) -> Built { scene, ids, loaded }`: every member's meaning, how a node's `x` and `position` combine, how `eulerRotation` and `rotation` combine, the cameras, lights, materials, textures and environments, the shadows and post-processing | `SceneSource` over its graph. `type Object` is its handle (`Copy + Eq + Hash`). The plain reads are `is`, `number`, `int`, `boolean`, `color` (sRGB `[r, g, b, a]`, 0 to 1), `vector3d`, `quaternion`, `url`, `object`, `objects` and `authored`, each `None` (or empty) for a member the graph does not hold |
| **Names** | `qml::Type3d` (with `is_a`, `base`: a `PerspectiveCamera` is a `Camera`, a `Node`, an `Object3D`) and `qml::Prop3d`, each with `qml_name()` and `from_qml_name()` | turning its own type and member names into these, once per object |
| **Enumerations** | `qml::enums::*`: each enumeration's numbers as QML gives them (`DefaultMaterial.NoLighting` is `lighting::NO_LIGHTING`) | `int` answers with the number; a graph that holds `"NoLighting"` looks it up here |
| **Defaults** | `qml::defaults::*`: the value Qt documents for every member, read only by the mapping; the native types' `Default` impls are written from the same constants | nothing: **a member the graph leaves out answers `None`**, and the mapping takes Qt's default. A host never writes a default of its own, so the two cannot drift |
| **The hooks** | `texture_image`, `geometry`, `custom_material`, `effect`, `instancing`, `loaded` (with `gltf`), `items_quad`, `infinite_grid`, `object_slots`, `matrices`, each defaulting to `None` or empty, which leaves that part out as the native host does while it is not ready | the parts that are not plain members: decoded pixels (`TextureImage`), committed `Geometry` vertices, translated shader programs (`ljos_3d::snippet` with `snippets`), instance tables, loaded glTF assets (`gltf::load`, below), a node's 2D items drawn to pixels. A host that has not built one yet returns `None`, and the scene draws without it |
| **Change** | `SceneSlot`: `offer(scene)` keeps the scene it holds when the new one draws the same (`Scene::same_as`), so its revision, and every draw keyed by it, stays; otherwise it holds the new one and calls the listener set with `on_change`, once until the host `take`s the change | the listener: ask the browser for a frame (`requestAnimationFrame`), and in the frame `take()` the scene and draw it |
| **The device** | `Gpu`: one adapter, device, queue and `Renderer` for a page. `SurfaceView::new(canvas, w, h)` makes one that can draw into its canvas; `SurfaceView::with_gpu(view.gpu(), canvas, w, h)` makes the page's further views on it, sharing meshes, textures, programs and pipelines. `Gpu::new()` asks for one with no surface | the canvases and their device-pixel sizes; `resize` when the layout changes; the wasm-bindgen wrapper |
| **Files** | `fetch::Fetch` (`fn fetch(&self, cx, url, reply)`, the reply called once, now or later), `fetch::join` (a file's relative URIs against its own URL), `fetch::fetch_all`, `gltf::load(&fetch, cx, url, done)`, `obj::load` and `obj::load_any` (by the extension); `fetch::InMemory` is the test double | `Fetch` over the browser's `fetch()`, `type Cx = ()` (or the host's state), the reply called from the promise's continuation |

**The wiring.** No timer and no frame loop: work follows a change.

```rust
// When the graph changes (a binding, an animation, a property set from JS):
let built = ljos_3d::qml::build(&graph, view);   // graph: impl SceneSource
slot.offer(built.scene);                         // same picture: nothing more happens
// slot.on_change(|| request_animation_frame(draw)) was set once, at start.

// In the frame callback:
if let Some(scene) = slot.take() {
    surface_view.draw(&scene);                   // draws only a new revision
}
```

The graph's own change tracking decides when to build; `SceneSlot` turns a rebuild that came out the same (an object moved and moved back) into no frame at all; `SurfaceView::draw` draws only a revision it has not presented. A still scene costs nothing after its last change.

**The native host is the other adapter.** `ljos_quick3d`'s `EngineSource` (`src/source.rs`) implements `SceneSource` over the engine: each read is the engine's tracked `get`, so the `View3D` is painted again when anything the mapping read changes, and `View3D` keeps its last scene in a `SceneSlot` with no listener. Its `EngineFetch` (`src/fetch.rs`) implements `Fetch` with the application's resources, then the network, then the disk inside the sandbox (on the compute pool for glTF files; at once for an instance table, whose count is there as soon as `source` is set). The tests that keep the two in step are `same_mapping` in `ljos_quick3d` (a `MapGraph`, the name-keyed graph a web host has, builds the scene the engine builds: the lit cube, every member left out, enumerations given by name) and `qml::map_graph`'s in `ljos_3d`.

## General purpose versus app-specific

Everything here is QtQuick3D as Qt documents it, for any application. Nothing names an application. App-specific 3D (an app's own `Geometry` subclass, its own materials) comes in through the same doors Qt has: custom geometry through a native type, written in the app's repository.

**Custom geometry (built).** `Geometry` (QtQuick3D) is the base an app's own type extends, as an app subclasses `QQuick3DGeometry` in Qt. From Rust the app calls `set_vertex_data`, `set_index_data`, `set_stride`, `add_attribute(semantic, offset, component)`, `set_primitive_type`, `set_bounds` and `clear` on the base (`Semantic` has `Index`, `Position`, `Normal`, `TexCoord0` and the rest Qt lists; `ComponentType` is `U16`, `U32` or `F32`; data is little endian), then `Geometry::update(engine, object)`, which bumps a tracked `revision` and so dirties the views that draw it (no polling). Assigning the object to `Model.geometry` draws it, instead of `source`. `ljos_3d` carries it as `MeshSource::Custom(Arc<CustomGeometry>)`: the renderer decodes and uploads each revision once, culls by the bounds (the positions are searched when none are set), and drops the buffers when no scene holds the geometry. Triangles, triangle strips and fans are drawn; a geometry with no normal attribute is lit flat. Its `TexCoord0` maps textures as a built-in mesh's UVs do, and tangents for normal maps are derived from it. Lines, line strips and points are drawn (one pixel wide, unlit colour, no thickness; `Lines` and `Points` need a line or point pipeline topology that the same shader serves). `Color` reaches a CustomMaterial's `COLOR`, and `TexCoord1` its `UV1`. Not built yet: other attributes for the built-in materials, and component types other than the three above.

**Geometry and texture data from QML (Ljós additions).** Qt's QML cannot create a `Geometry` or a `TextureData`, or call their functions: an application subclasses them in C++. Here a QML type can stand in for that subclass, so both are creatable and have the functions of the C++ API, under its names: `Geometry` has `clear`, `setVertexData`, `setIndexData`, `setStride`, `setBounds`, `setPrimitiveType`, `addAttribute` and `update`; `TextureData` has `setSize`, `setDepth`, `setFormat`, `setHasTransparency`, `setTextureData` and `update`. `TextureData.setImageFileData(bytes)` has no C++ namesake: it takes the bytes of an image file, reads them off the UI thread with the decoder `Image` uses, and commits the picture when read, where a C++ subclass would use QImage. A `TextureData`'s first row is the bottom of the picture, a file's first row counting as the first; this is what a Qt shader reading at `1 - UV0.y` to have it on top expects. The numeric `UV0.y` of a built-in mesh is still 1 at the bottom here and 0 in Qt, the two conventions meeting only where a shader does its own arithmetic on it.

## Data flow

1. **Load.** The IR creates the 3D objects. `View3D` makes a `Scene`, and each `Node`, `Model`, camera and light adds its node under its QML parent.
2. **Change.** A binding, handler or animation writes a property. The engine's tracking marks the `View3D`'s render node `CONTENT`-dirty, because its last paint read that property through `EngineSource`. That schedules a repaint (ARCHITECTURE.md §7.2) and nothing else.
3. **Paint (step 8 of the frame pipeline).** `View3D` builds its scene with `qml::build` and offers it to its `SceneSlot`, which keeps the scene it holds, revision and all, when the new one draws the same. It paints its `DrawOp` with the slot's `Arc` and its view key.
4. **Encode (step 11).** B0 turns the op into a paint callback.
5. **Present (step 12).** In `prepare`, a target that shows an older revision, or has the wrong size, is drawn: uniforms are written, then a depth-tested pass runs over `Scene::walk`'s visible models. `paint` blits. When nothing changed, `prepare` does nothing and `paint` is the blit.
6. **Idle.** No dirty state, no animation: no frame, no work, no wakeup.

## Testing

- **Features first** (`features/quick3d/`, ARCHITECTURE.md §18): the types' defaults, pixels at known points (clear colour, a model where the camera sees it, hidden and moved models, a transparent background), a `View3D` among 2D items, and that a still scene schedules nothing (`@ljos-only`).
  - The pixel steps read the window's picture, which for a 3D view is the off-screen readback, so they run headless.
  - The scenarios are `@backlog` until M2 and become `@qt-parity` once `qml6` has checked them.
  - Each milestone adds its files: `cameras`, `lights`, `materials`, `textures`, `environment`, `shadows`, `runtime-loader`, `picking`, `animation`.
- **The oracle.** `qml6` with QtQuick3D, offscreen, through `ljos_bdd --backend qt`. Larger pictures come from `@qt-pixels` references captured locally (git-ignored, decision D1).
  - **Missing on the reference machine:** `/usr/lib/qt6/qml/QtQuick3D` holds only `SpatialAudio`. The package `qt6-quick3d` (6.11.2) has to be installed before any scenario can become `@qt-parity`.
- **Rust tests.** `ljos_3d` unit tests cover the maths, the meshes and the scene's revisions. `ljos_3d/tests/it/offscreen.rs` reads back a lit cube on whatever adapter is there, and `ljos_egui/tests/it/scene3d.rs` composites views in an egui frame; with no adapter they print `SKIPPED`.
- **Native-type gates** for every new or changed type (`ljos_quick3d`): regenerate `ljos.txt` (`LJOS_OWN_TYPES=write cargo test -p ljos_cli --test it -- own_types::`), run the whole `own_types` test with `NOT_YET` for what is not built, commit `ljos.txt`, and run the features with `LJOS_QT_TYPES=none`.
- **Gallery.** The qtdoc QtQuick3D examples join `mise run gallery` as their milestones land (most need `QtQuick3D.Helpers`, which comes after M7).

## Performance

The bar is beating `qml6` running the same QML, on `mise run bench` (docs/BENCHMARKS.md: cgroup memory and CPU, time to the compositor mapping the window, screencopy frames).

**Measurement plan.** Synthetic apps in `bench/`, each run on both runtimes with the bench's defaults:

| App | What it stresses |
|---|---|
| `quick3d-cube.qml` | a lit `#Cube` under a camera, still: startup, settled memory, idle CPU, idle frames |
| `quick3d-spin.qml` | the same cube turned by a `NumberAnimation`: frame interval, CPU per frame |
| `quick3d-shadows.qml` | a cube turning over a floor under a shadowed sun, spot and point light: every map drawn again each frame |
| `quick3d-grid.qml` | a `Repeater3D` of 1 000 models, 4 lights, one moving: per-model cost, uniform upload |
| `quick3d-repeater.qml` | a `Repeater3D` over a `ListModel` that gains a delegate every 16 ms, 500 to 1 000 and back: what a change of what the scene is made of costs |
| `quick3d-gltf.qml` (M6) | a glTF model through `RuntimeLoader`: load time, memory |
| `quick3d-instances.qml` (M10) | 10 000 `#Cube` copies from a `RandomInstancing`, their parent turning: one instanced draw, the table written once |
| `quick3d-post.qml` | a turning cube in an `ExtendedSceneEnvironment` with glow, depth of field, ambient occlusion and FXAA: post-processing on the GPU |
| `quick3d-stress.qml` | 480 models, twelve lights (four casting shadows), large textures and blended materials under an orbiting camera |

`mise run bench:3d` runs these and the corpus's 3D demos and adds what each of Ljós's 3D frames cost: draw calls, pipeline switches, uploads, the CPU parts and the GPU time. qml6 runs the same scenes, except the demos it cannot run here, which are measured on Ljós alone. Qt's own counts cannot be read per frame from outside: a probe samples its `renderStats` once a second, which has no uploads or pipeline switches. docs/quick3d-perf.md describes the counters and the measurements.

**Budget.** Each row must be at or below `qml6`:
- time and CPU to the first frame;
- peak and settled memory (PSS);
- p95 frame interval while animating, and CPU while animating;
- idle: 0 % CPU and 0 frames, no exceptions.

Inside Ljós the structure keeps it there:
- An unchanged view does no scene work: a revision check and one textured triangle.
- Meshes are uploaded once per primitive or geometry, and a draw uploads only uniforms. From M3, per-node uniforms stay in a retained buffer and only dirty nodes are written. Each model keeps its place in that buffer whatever order it is drawn in, so a camera that moves round still models writes only the frame's uniforms.
- Pipelines are built once per material kind and target format, never per draw.
- A view's target is its own size in device pixels. Nothing bigger is kept, and the target is released when the view goes.

**The painter.** The shell paints with GL by default. Drawing a `View3D` with a second (Vulkan) device next to GL's, or switching the window to egui-wgpu, was weighed by measuring the two painters on the 2D benches (§ The painter, below). egui-wgpu lost, so the GL painter draws 3D itself with wgpu on its own context: one driver, no second device, no Vulkan loader, and the NVIDIA ICD stays left out.

## The painter

Measured with `mise run bench <apps> --runtime ljos --profile desktop --warm-up --repeat 3`, `LJOS_PAINTER=gl` against `LJOS_PAINTER=wgpu`, in the headless sway sandbox. "GPU" is RADV/radeonsi on `renderD128`; "llvmpipe" is no GPU. Each figure is the median of three runs of the release build.

**2D, the benches every window runs.** Processor time while animating, and settled PSS:

| App | GPU, GL | GPU, wgpu | llvmpipe, GL | llvmpipe, wgpu |
|---|---|---|---|---|
| `animations` CPU | 2.0 % | 5.5 % | 8.4 % | 22.9 % |
| `listview` CPU | 10.4 % | 13.5 % | 9.6 % | 27.4 % |
| PSS, the seven apps | 91–117 MiB | 101–115 MiB | 114–143 MiB | 155–181 MiB |

egui-wgpu costs an animating window up to 2.75 times the processor time on a GPU and 2.9 times on llvmpipe, and 3 to 12 MiB of PSS on a GPU, 33 to 43 MiB on llvmpipe (Vulkan's loader and lavapipe or the driver's Vulkan side, mapped next to GL's). Idle is 0 % and 0 frames on both. That decided the default: GL stays.

**3D, the GL painter drawing with wgpu on its context** against egui-wgpu drawing 3D in its own pass (`bench/quick3d-cube.qml`, `bench/quick3d-spin.qml`):

| App | Measure | GPU, GL | GPU, wgpu | llvmpipe, GL | llvmpipe, wgpu |
|---|---|---|---|---|---|
| `quick3d-cube` | first frame | 60 ms | 48 ms | 67 ms | 74 ms |
| | settled PSS | 104 MiB | 115 MiB | 146 MiB | 161 MiB |
| | idle | 0 %, 0 frames | 0 %, 0 frames | 0 %, 0 frames | 0 %, 0 frames |
| `quick3d-spin` | CPU animating | 6.4 % (4.8–6.8) | 4.2 % (3.5–5.7) | 11.3 % (11.3–12.1) | 13.3 % (11.2–14.3) |
| | frames, p50 | 57 fps, 16.2 ms | 58 fps, 16.2 ms | 57 fps, 16.1 ms | 57 fps, 16.1 ms |
| | settled PSS | 102 MiB | 115 MiB | 145 MiB | 162 MiB |

- **Memory:** GL is 11 to 16 MiB lower in PSS on both. Its anonymous PSS is about 9 MiB higher on a GPU (wgpu's GL backend and the GL driver's own heap); the shared mappings it saves are larger.
- **CPU while turning:** within the spread of the runs on a GPU (the ranges overlap), and lower on llvmpipe. The 2D cost of egui-wgpu that every frame of every window pays is far larger than this.
- **First frame:** GL is 12 to 27 ms slower on a GPU, because wgpu's device on the context is opened when the first view is drawn, not at startup. On llvmpipe it is faster. Since then the device's instance has no backend of its own: the adapter is the context's, and wgpu's GL backend started an EGL display of its own for nothing, 4.7 ms of the first frame on radeonsi. A window that never shows a view no longer opens the device at all, which took about 9 ms of a 2D window's first frame and the device's memory (`Views::needs_device`).
- **Idle** is 0 % CPU and 0 frames for a still view on both painters, so the "an unchanged view is not drawn again" rule holds on GL too.

Measured on the commit that added the GL seam (`ljos_shell::gl_scene3d`); reproduce with the command above.

**Opening the device before the first frame** was measured and not done. Timed from the start of `quick3d-cube` on radeonsi:

| Step | ms |
|---|---|
| QML built | 26–40 |
| EGL display started | 41–55 |
| context current on the window | +3 to +10 |
| wgpu device on it (before: 9; now about 4.5) | +5 |
| views drawn, submitted | +6 to +12 |

The build ends before EGL's display is up, and every later step needs the one context, so there is no wait to overlap the device with. A second context opened on a thread while the QML builds could only pay off where the build outlasts EGL's start, and its configuration would have to match the window's (on X11 too). The startup bench (`mise run bench quick3d-cube rectangles --runtime ljos --profile desktop --warm-up --repeat 3`) ran at a load of 60 to 85, too busy to show a change of 5 ms: the fastest first frames were 52 → 53 ms for `quick3d-cube` and 53 → 53 ms for `rectangles`, before → after.

**GPU time.** Where the device can read timestamp queries back without waiting, each target times its shadow passes and its scene pass (which shades, resolves the samples and tonemaps), and `app_metrics` reports it as `paint.gpu_3d_us` and the line "drawing 3D on the GPU". Release build, sandbox on radeonsi and RADV, 10 s of each app turning, last and longest of the readings, and the mean over the frames:

| App | GL painter (GL) | wgpu painter (Vulkan) |
|---|---|---|
| `quick3d-spin` | 20 µs, longest 22, mean 21 | 28 µs, longest 31, mean 28 |
| `quick3d-shadows` | 526 µs, longest 537, mean 515 | 245 µs, longest 259, mean 239 |
| `quick3d-grid` | 135 µs, longest 1632, mean 247 | 413 µs, longest 435, mean 403 |

The three shadowed lights cost 0.2 to 0.5 ms of GPU a frame, and the 1000 cubes 0.1 to 0.4 ms; both are far inside a 16.7 ms frame, so these benches are bound by the processor, not the GPU. Reproduce with `ljos run --mcp bench/<app>.qml` and `app_metrics`.

**Post-processing GPU time.** A post-processed view times the passes after its scene pass as a span of their own: from the camera's depth pass (or the first pass of the chain, where nothing reads depth) through ambient occlusion, effects, depth of field and the glow levels to the final tonemap and FXAA. One more pair of timestamps on the first and the last pass, resolved only when they were written and read back as the others are, so nothing waits. `app_metrics` reports it as `paint.gpu_post_us` and the line "post-processing 3D on the GPU". `gpu_3d_us` keeps its meaning (shadows and the scene pass), so the table above still compares. `DebugView`'s `gpuTime` is the whole of both, and `gpuPostTime` the span alone. `bench/quick3d-post.qml` is a turning cube on a floor, 400 × 300, in an `ExtendedSceneEnvironment` with filmic tonemapping, glow (levels 1, 3 and 5, bloom), depth of field, SSAO (strength 100) and FXAA. Release build, the same sandbox and drivers, 10 s, last and longest of the readings, and the mean over the frames:

| | GL painter (GL) | wgpu painter (Vulkan) |
|---|---|---|
| post passes (`gpu_post_us`) | 323 µs, longest 377, mean 324 | 569 µs, longest 653, mean 555 |
| shadows and scene (`gpu_3d_us`) | 29 µs, longest 43, mean 29 | 36 µs, longest 43, mean 36 |
| `quick3d-spin` for scale (`gpu_3d_us`; no post) | 21 µs, longest 34, mean 21 | 29 µs, longest 31, mean 29 |

On a scene this light, post-processing takes 11 to 15 times the scene's own time, and it is still 0.3 to 0.6 ms of a 16.7 ms frame. The passes are not timed one by one. The full-size passes over the picture (SSAO and its blur, depth of field, the final pass and FXAA) are the likely bulk, as the glow levels are a quarter of the size and smaller.

**Lens flare, reflections and global illumination.** The same turning cube on a shiny floor (`PrincipledMaterial`, metalness 0.9, roughness 0.1), 400 × 300, filmic tonemapping, one effect on at its documented defaults; release build, `gpu_post_us` over about 6 s, in µs, mean and (longest). `gpu_3d_us` stays at 29 (GL) and 35 (Vulkan) throughout: the surfaces' pass is in the post span.

| | GL painter (radeonsi) | wgpu painter (Vulkan, RADV) | llvmpipe, GL painter, mean |
|---|---|---|---|
| tonemap only | 21 (31) | 15 (20) | 817 |
| `lensFlareEnabled` | 93 (115) | 135 (143) | 2 509 |
| `ssgiEnabled` | 295 (356) | 324 (350) | 7 459 |
| and `ssgiSimulatedBounceEnabled` | 524 (558) | 549 (581) | 10 341 |
| `ssrEnabled` | 467 (555) | 494 (567) | 18 218 |
| all but the bounce | 777 (896) | 804 (961) | 22 749 |

Under a millisecond each on this GPU. A pixel that reflects nothing starts no ray, so a scene with less that is shiny costs reflections less; this table does not measure that. Without either effect the surfaces pass is not drawn at all, and a still scene draws none of it again.

**The first frame that answers input** (phase 4). `mise run bench` showed `quick3d-cube` and `quick3d-gltf` answering their first input, a resize sent as the first frame shows, at 307 and 313 ms, against 87 to 112 ms for the other benches. The sandbox's sway has no GPU, so the shell draws these windows on the processor, and a `View3D` is drawn off-screen and read back (`ljos_render::scene3d`). The time was not Ljós's own. Traced with the resize sent at the first frame, as the bench does: the window drew its first frame at 64 ms, then had the configure that maps it at 65 ms, found nothing changed and committed nothing. The bench's resize reached it only at 265 ms, and it answered in 4 ms. A Wayland configure is applied by the next commit. sway holds every later change of the window (the bench's resize) until that commit comes, or for 200 ms, its transaction timeout. The GL and wgpu painters draw a whole frame after a configure. The processor's painter now owes one too, drawing only what the buffer it lands in lacks (`CpuPainter::owe_frame`). The animated benches committed a frame within 16 ms anyway. A 2D window traced the same way (`bench/rectangles.qml`) happened to draw again right after its configure. The cause was not followed, and the fix covers it either way.

Before → after, the phase-3 build (`599eb264`) against this one, taking turns in each of 3 rounds so both saw the same load (one-minute load average 8 to 18), median of 3:

| App | answers input | first frame | CPU animating |
|---|---|---|---|
| `quick3d-cube` | 320 → 125 ms | 103 → 93 ms | idle 0 % on both |
| `quick3d-gltf` | 322 → 111 ms | 106 → 78 ms | idle 0 % on both |
| `quick3d-spin` | 173 → 95 ms | 156 → 79 ms | 9.4 → 7.8 % (8.5–9.4 → 6.6–9.2) |
| `quick3d-instances` | 101 → 90 ms | 84 → 73 ms | 16.5 → 15.1 % (15.4–16.9 → 15.0–15.2) |

Answers input now comes one to two frames after the first frame, as for the other benches. The first frames vary with the load in both builds; this change does not touch them.

**Animating CPU, rechecked** (phase 4). The table above shows no regression since phase 3. Phase 3's quiet run (load 3 to 5) had `quick3d-spin` at 8.6 % (5.8–9.2) and `quick3d-instances` at 15.0 % (14.0–15.1). The sandbox draws on the processor there, which is why these are higher than the GPU numbers above (6.4 %) and the M10 row's (10.8 %, 6.7 %). A run of this build alone at a load of 16 to 34 read 8.4 % and 17.7 %. The difference was the load: the interleaved run puts this build lower. Reproduce: `mise run bench quick3d-cube quick3d-gltf quick3d-spin quick3d-instances --runtime ljos --profile desktop` with `BENCH_DEFAULTS="--warm-up --repeat 3"`.

## Milestones

| # | Builds | Exit criteria |
|---|---|---|
| **M1 Spike** (done) | `ljos_3d` scene and renderer (one directional light, `#Cube`, `#Rectangle`, DefaultMaterial diffuse, perspective and orthographic projection); `Offscreen`; `SurfaceView`; the egui-wgpu adapter | a lit cube renders off-screen and identically on Vulkan, GL and llvmpipe; it composites in an egui frame between 2D shapes, two views in one frame; `cargo check --target wasm32-unknown-unknown -p ljos_3d` passes |
| **M2 View3D on screen** | `ljos_quick3d` with `View3D`, `Node`, `Model` (`#Cube`, `#Rectangle`), `PerspectiveCamera`, `DirectionalLight`, `DefaultMaterial` (diffuse, `lighting`), `SceneEnvironment` (`clearColor`, `backgroundMode`); the `View3D` draw op in `ljos_render`; B0 callback; the shell's painter choice; the readback path for R and tests | `features/quick3d/view3d*.feature` off the backlog and `@qt-parity` on qml6; native-type gates green; `quick3d-cube` idle at 0 % and 0 frames; `ljos run` shows the cube in the desktop sandbox |
| **M3 Shapes, cameras, lights, PBR** | `#Sphere`, `#Cylinder`, `#Cone`; `OrthographicCamera`, `frustumCulling`; point and spot lights with Qt's attenuation, many lights; `PrincipledMaterial` (metal-roughness, emissive, opacity, alpha modes); MSAA (`antialiasingMode`); custom geometry (done); retained per-node uniforms | `cameras`, `lights` and `materials` features `@qt-parity` within tolerance; `quick3d-grid` frame interval ≤ qml6 |
| **M4 Textures and environment** (built; parity waits for qml6 with QtQuick3D) | `Texture` (every property; `sourceItem` later), DefaultMaterial `diffuseMap`, PrincipledMaterial maps with channels, tangents; skybox, `lightProbe` IBL prefiltered on the GPU, `.hdr` images, tonemapping modes | `textures`, `texture-maps` and `environment` features `@qt-parity`; memory ≤ qml6 with a 2k HDR probe |
| **M5 Shadows** (built; Qt check pending) | directional, point and spot shadow maps; `castsShadow`, `shadowFactor`, `shadowBias`, `shadowMapQuality`, `shadowMapFar`, `softShadowQuality`, `pcfFactor`, the cascades (`csmNumSplits`, `csmSplit1`–`3`, `csmBlendRatio`, `lockShadowmapTexels`); a model's `castsShadows` and `receivesShadows`; 16 lights, 4 of them shadowed | `shadows` features within tolerance of qml6 pictures. Built: the `shadows` feature passes on Ljós, not yet checked on qml6 (no `qt6-quick3d`); `quick3d-shadows` (three shadowed lights, the caster turning) shows 57 frames/s at 7.3 % of a core, against 4.4 % for `quick3d-spin`; the shadow passes add 0.15–0.3 ms a frame, and the GPU takes 0.25 ms (Vulkan) to 0.53 ms (GL) for the frame's 3D (§ The painter) |
| **M6 glTF** (built; Qt check pending) | `RuntimeLoader` (`source`, `status`, `errorString`, `bounds`), parsed on the compute pool, meshes, PBR materials and textures | `runtime-loader` and `runtime-loader-obj` features; `quick3d-gltf` load time and memory ≤ qml6. Built: `.obj` with its `.mtl` files and their pictures; `.gltf` with its files and `.glb`, the node tree (TRS and matrices), meshes (positions, normals, two UV sets, tangents, indices; triangles, strips, fans), metal-roughness materials (base colour, metalness, roughness, emissive, alpha mode and cutoff, double-sided, unlit) with their base colour, metal-roughness, normal, occlusion and emissive textures as M4's maps. The `runtime-loader` features pass on Ljós, not yet checked on qml6. `quick3d-gltf` (nine spheres, 5184 triangles): first frame 47.5 ms, settled PSS 106 MiB (33.3 MiB private), idle 0.00 % and 0 wakeups; the pool's parse and build take 16 µs for it and 3.9 ms for a 262 144-triangle, 6.3 MB GLB (`cargo run --release -p ljos_3d --features gltf --example gltf_load -- FILE`) |
| **M7 Picking and animation** (built; Qt check pending) | `View3D.pick`, `pickAll`, `rayPick`, `mapFrom3DScene` and `mapTo3DScene`; animations on `vector3d`/`quaternion` properties; `Repeater3D` | `picking` and `animation` features `@qt-parity`; `quick3d-spin` frame interval and CPU ≤ qml6. Built: `picking`, `picking-rays`, `picking-cameras`, `mapping`, `animation` and `repeater3d` features pass on Ljós, not yet checked on qml6 (no `qt6-quick3d`); `quick3d-grid` (1000 cubes, 4 lights, one moving) shows 50 frames/s at 17 % of a core, 0.1–0.4 ms of it on the GPU |
| **M8 Web** | `SurfaceView` as the web seam (done, § The web seam (SurfaceView)); the embedding contract (done, § The web embedding contract): the mapping in `ljos_3d::qml` read through `SceneSource`, `SceneSlot`, a shared `Gpu` with `SurfaceView::with_gpu`, `Fetch` and `gltf::load`; ljos-web draws through them into a `<canvas>`; the WebGL2 fallback checked | the same scenes render in a browser with WebGPU and with WebGL2: done for the lit cube in a harness, equal to the native picture on both; a name-keyed graph builds the engine's scene (`same_mapping`); ljos-web's `SceneSource` and `Fetch` remain |
| **M9 2D items in 3D** (built; Qt check pending) | `Texture.sourceItem` drawn live; an `Item` declared in a `Node` drawn in its plane; presses to both through the pick | `source-item` and `items-in-3d` features. Built: both pass on Ljós (18 scenarios), not yet checked on qml6 (no `qt6-quick3d`); an item that does not change is not drawn again and leaves no frame scheduled |
| **M10 Instancing, skins, morphs** (built; Qt check pending) | `Instancing` on `Model` and `RuntimeLoader` (`InstanceList` and `InstanceListEntry`, `FileInstancing` from XML, `instanceRoot`, `depthSortingEnabled`, `hasTransparency`, `instanceCountOverride`); `InstanceRange` and `RandomInstancing` from `QtQuick3D.Helpers`; `PickResult.instanceIndex`; `Skin`, `Skeleton` and `Joint`, and a glTF file's skins, drawn on the GPU; a glTF file's morph targets by the node's or mesh's weights; the second UV set (`Texture.indexUV`, glTF `texCoord` 1); the children of a loaded file pickable | `instancing`, `instance-tables`, `skinning`, `morph-targets`, `uv-sets` and `runtime-loader-picking` features pass on Ljós, not yet checked on qml6; `quick3d-instances` (10 000 copies) shows its first frame in 115 ms and 53.7 frames/s at 10.8 % of a core, p95 32.4 ms, 38.5 MiB settled private memory, against 126 ms, 56.4 frames/s, 6.7 %, 32.4 ms and 34.7 MiB for `quick3d-spin` on the same run (median of 3, release, load average 19–33); the Khronos samples `SimpleSkin`, `RiggedSimple`, `SimpleMorph` and `AnimatedMorphCube` load and draw (`crates/ljos_3d/tests/it/exported_assets.rs`) |
| **M11 Custom shaders and post-processing** (built; Qt check pending) | `CustomMaterial` (unshaded and shaded, light-processor functions, `TextureInput`, blending, `depthDrawMode`), `Effect` (`Pass`, `Shader`, `Buffer`, `BufferInput`, `SetUniformValue`, `INPUT`/`OUTPUT`/`DEPTH_TEXTURE`), `ExtendedSceneEnvironment` (exposure, white point, glow and bloom, depth of field, colour adjustments, vignette, LUT, sharpening, FXAA, dithering, lens flare, screen-space reflections and global illumination), SSAO from `SceneEnvironment.ao*`; in materials the `INSTANCE_*` and skin built-ins (`BONE_TRANSFORMS`, `BONE_NORMAL_TRANSFORMS`, `JOINTS`, `WEIGHTS`), `SCREEN_TEXTURE` and `SCREEN_MIP_TEXTURE`; the post passes' GPU time (`paint.gpu_post_us`, `gpuPostTime`) | `custom-material`, `custom-material-instancing`, `custom-material-skinning`, `screen-texture`, `effects`, `extended-environment`, `lens-flare`, `screen-space-reflections`, `screen-space-gi` and `ambient-occlusion` features pass on Ljós, not yet checked on qml6 (no `qt6-quick3d`); a still scene runs no pass |
| **M12 Helpers** (built, except what Non-goals lists; Qt check pending) | `QtQuick3D.Helpers` inside `ljos_quick3d` (`src/helpers/`, one file per type, `register` lists them): the shape geometries, `GridGeometry`, `HeightFieldGeometry`, `ProceduralMesh`, `InfiniteGrid`, `LookAtNode`, `LodManager`, `RenderStatistics`, `InstanceModel`, `InstanceRepeater`, `ExtrudedTextGeometry`, `ProceduralTextureData`, `ProceduralSkyTextureData` (with QtQuick3D's `TextureData` and `Texture.textureData`), and `AxisHelper`, `DebugView`, `OrbitCameraController` and `WasdController` written in QML and compiled into a pack at build time | `features/quick3d/helpers-*.feature` |
| **Later** | the Helpers types Non-goals lists | gallery's QtQuick3D examples render |

## Spike (M1): the shared device and wasm

The riskiest seam was rendering 3D with egui's own wgpu device and queue and compositing it into the 2D scene in paint order, from a crate that also builds for wasm.

- `ljos_3d` renders a `View3D` of a lit `#Cube` under a `PerspectiveCamera` (the QML is in `crates/ljos_3d/tests/it/spike_scene.rs`) off-screen and reads it back.
  - It runs on Vulkan (RADV), GL (radeonsi) and llvmpipe; the three pictures are identical.
  - `tests/it/offscreen.rs` checks the clear colour at the corners, three distinctly lit faces, a transparent background, and that an unchanged revision is not drawn again.
- `ljos_egui/tests/it/scene3d.rs` paints red under a view in a real egui-wgpu frame. Red shows where the cube is not, and every opaque pixel of the cube equals the off-screen reference exactly. Two views in one frame keep their own scenes, which is why uniforms are per target and not shared.
- `cargo check --target wasm32-unknown-unknown -p ljos_3d` passes with and without `gpu`, `SurfaceView` included.

## Physics

`QtQuick3D.Physics` is built natively: `PhysicsWorld`, `PhysicsMaterial`, `StaticRigidBody`, `DynamicRigidBody`, `TriggerBody`, `CharacterController` and the shapes `BoxShape`, `SphereShape`, `CapsuleShape`, `PlaneShape`, `ConvexMeshShape`, `TriangleMeshShape`, `HeightFieldShape`, and Qt 6.12's joints `FixedJoint`, `RevoluteJoint`, `PrismaticJoint`, `SphericalJoint` and `DistanceJoint` over `PhysicsJoint`.

**Joints.** A joint is no node: it belongs to the world that holds its bodies, and is made in that world once both are in it (an unset `bodyA` or `bodyB` is the world itself, held by a fixed body with no shapes). It is made again when a property of it changes, or a body of it is taken out of the world and put back, and taken away when it is destroyed or a body leaves (`features/quick3d/physics-joints.feature`).

**Engine (decision).** [rapier3d](https://rapier.rs) 0.36.1, Apache-2.0, with `f32`, pinned in `[workspace.dependencies]`. It is pure Rust, so it builds for every target without a C++ toolchain, wasm included.

**Two crates.** `ljos_physics` holds the simulation and knows nothing of QML or the engine. `ljos_quick3d_physics` holds the QML types over it; an app registers them by calling `ljos_quick3d_physics::register`, and `ljos`, `ljos_quick3d` and `ljos_shell` do not depend on it, so an app without physics links no rapier.

**Web embedding contract.** `ljos_physics` builds for `wasm32-unknown-unknown` (`cargo check --target wasm32-unknown-unknown -p ljos_physics`). It takes plain numbers and returns plain numbers: bodies and shapes are described and commanded through its API, `step` is called with a time, and what moved and what touched is read back afterwards. It owns no clock, thread, file or GPU handle. A web embedding therefore drives it from its own frame callback, writes the poses into its own scene, and loads mesh bytes itself.

**Which bodies a world has.** A world has the bodies in its `scene`, and only while they are there. A body that leaves it, moved itself or with a node it is in, is let go at the world's next frame (a paused world, which has none, lets go of it when it moves), and the world whose scene it is in now takes it as new, at the place it has then; one that comes back is taken again the same way. A world whose `scene` changes lets go of everything and takes the new scene from scratch, paused or not, and one whose `scene` is cleared, or that is destroyed, lets go of all it had. A body watches the nodes it is in and wakes the worlds when they change, so a resting world sees the move (`features/quick3d/physics-world.feature`).

**Writing back.** A world steps on a hidden `FrameAnimation`, and each body that moved has `position` and `rotation` written as ordinary properties, so bindings on them and the scene's tracking work as for any other write. The clock stops when every body is asleep and nothing was asked of the world, and an application's write or command wakes it, so a resting world costs no processor time (`features/quick3d/physics-idle.feature`).

**Where it differs from PhysX, which Qt uses.**

- One friction coefficient: rapier has no separate static and dynamic friction. `staticFriction` is kept and not used.
- Sleeping follows the PhysX rule of 1 % of `typicalSpeed`, but bodies do not fall asleep on the same step as under PhysX, so a simulation is not the same step for step.
- A `CharacterController` does not push what it walks into, and `shapeHit`'s impulse is zero.
- A contact's start may be reported slightly before the shapes touch, as rapier predicts contacts.
- `forceDebugDraw`, `numThreads` and `viewport` are kept without effect. The tuning values are read when the world is made.
- `frameDone` is signalled only while steps run.
- A `SphericalJoint`'s cone limits each axis on its own, `coneLimitY` about y and `coneLimitZ` about z, where PhysX bounds the two together by an elliptical cone, so the corners between the axes reach further.
- Two jointed bodies pass through each other, as under PhysX by default; Qt has no property that turns their contacts on.
- A body's mass is worked out before the commands of a step are applied. `MassAndInertiaMatrix` takes `inertiaMatrix` as a list of nine numbers; anything else counts as identity.

**Cost.** 100 box dice with continuous collision detection on a plane, stepping 1/60 s, in release, rapier's step only: dropped from a spaced grid, 0.114 ms a step on average and 0.213 ms at most, all asleep at step 143; a pile of 5×5×4, 0.116 ms over the first 20 steps and 0.085 ms over the next 20, asleep at step 48. Writing the poses back to properties is not in those numbers.

**`.mesh` files.** `Model.source` reads the binary `.mesh` format (`ljos_3d::mesh_file`), each subset becoming a part with its own material, and a physics mesh shape reads the triangles from the same file. Positions, normals, both texture coordinates and indices are read; joints, tangents, colours and morph targets are not.

## Particles

`QtQuick3D.Particles3D` is built natively: `ParticleSystem3D`, `SpriteParticle3D`, `ModelParticle3D`, `LineParticle3D`, `ParticleEmitter3D`, `TrailEmitter3D`, `EmitBurst3D`, `DynamicBurst3D`, `VectorDirection3D`, `TargetDirection3D`, `ParticleShape3D`, `Gravity3D`, `Wander3D`, `Attractor3D`, `Repeller3D`, `PointRotator3D`, `ScaleAffector3D`, `SpriteSequence3D`.

**Simulation (decision).** `ljos_3d::particles` holds it and knows nothing of QML or the engine, and has no dependency a web embedding could not build. Given a time, a particle's place is worked out from when and where it was emitted, not stepped, so a time set by hand or read twice gives one answer, as `ParticleSystem3D.time` promises. The types are in `ljos_quick3d`, which registers the module: nothing heavy comes with it, so it needs no crate of its own as `QtQuick3D.Physics` does.

**Drawing.** All particles of one kind are one model with instancing, one rectangle for sprites, one rectangle per piece of a line, or the delegate for models. Their rows are in an `Instancing` the system fills, `ParticleTable`, which an application does not make; `ModelParticle3D.instanceTable` reads it.

**Time.** A system runs on a hidden `FrameAnimation`, which stops when the system is not running or is paused: a system not running costs no processor time (`features/quick3d/particles.feature`). A running system with nothing left alive still has its clock, as it may emit again.

**An application's affector.** `Affector3D::set_custom` takes a function that changes a particle's current look, which is what an application's own affector type registers with instead of Qt's C++ `affectParticle`. The car configurator's `ShapeAffector3D` is such a type, and it comes from that application.

**Where it differs from Qt.**

- `ModelBlendParticle3D` is registered and draws nothing. `ParticleCustomShape3D` and `ParticleSceneShape3D` are registered and emit from the emitter's place.
- `emitMode`, `depthBias`, `lights`, `castsReflections` and `useCachedPositions` are kept without effect, and `ScaleAffector3D.easingCurve` as well.
- `loggingData` is minimal.
- A `LineParticle3D` has neither sprite sequences nor colour tables, and takes its picture as square when stretching it along the line.
- An `EmitBurst3D` is emitted once: restarting a system does not bring it again.

## Effects and Timeline

`QtQuick3D.Effects` has what the corpus uses, `HDRBloomTonemap` and `ColorMaster`, each QML over `Effect` with Ljós's own shaders; Qt deprecated the module in 6.5. `QtQuick.Timeline` is native and reads `.qad` files, locally at once and from the network when fetched; a keyframe's value overrides the property and is restored when a timeline is switched off.

## Decisions

- **Name and split.** `ljos_3d` holds the scene and renderer, with a `gpu` feature. `ljos_quick3d` holds the QML types, without `gpu`.
- **Render to a texture in `prepare`, blit in `paint`.** The scene gets its own depth buffer and clear, independent of egui's pass. The cost is one target per view.
- **Per-target uniforms.** `queue.write_buffer` lands before the submission, so views that shared one buffer would all see the last view's values.
- **The egui adapter lives in `ljos_egui`, behind `quick3d`.** It names egui types, so it stays inside the three egui crates.
- **Colour.** An `Rgba8Unorm` target, encoded to sRGB in the shader, premultiplied, so the blit matches egui's gamma-space pass with no conversion.
- **Painter choice.** GL stays the default and draws 3D with wgpu on its own EGL context; egui-wgpu draws 3D in its own pass where it is the painter (`LJOS_PAINTER=wgpu`, or no EGL). Readback for R, the processor's painter, snapshots and tests. The numbers are in § The painter.
- **Own small maths** instead of glam: a few dozen lines, no dependency, column-major and matching WGSL.
- **wgpu 30.0.1,** the version egui-wgpu 0.37 is built on, with backends chosen per target.
- **The GL painter opens wgpu with the first frame that shows a view,** on its own context, through an instance without backends (`create_adapter_from_hal` only wraps the adapter). A program without a `View3D` never opens it. Opening it earlier is not done: § The painter has the timeline.
- **GPU timing only where it cannot stall.** `ljos_3d::timing_features` asks for `TIMESTAMP_QUERY` only where the adapter has it and resolves queries without the processor (`DownlevelFlags::NONBLOCKING_QUERY_RESOLVE`), and never on WebGL2. Both painters ask for it. Each target has four queries: the first shadow pass's start and the last one's end, then the scene pass's. A frame resolves only what it wrote into one of three buffers, which is mapped when the target is next drawn and read at the drawing after that. wgpu completes the mapping at a later submit, so nothing waits or polls, and a reading is one or two drawings late; a frame that finds all three buffers busy is drawn untimed. The IBL prefilter is not timed, because it runs once per probe. `Target::last_gpu_time` keeps the last reading, and `take_gpu_time` hands each reading over once, which is what the paint report counts.

- **Picking is on the CPU** (`ljos_3d::pick`, no `gpu` needed, so it builds for wasm). It reads the scene the view draws, untracked, and goes through the camera's own projection, so a model is picked where it is drawn. A world bounding sphere rejects most models before the triangles are tested. Hits are on the mesh's triangles, with interpolated normals and UVs, where Qt's documentation speaks of bounding volumes. `pickable` stays a QML property, given to the pick as a filter.
- **A node's parent is `Object3D.parent`:** the object it is declared in until `parent` is set, declared or later, which moves it into the new parent's `data` (where the scene is walked) and out of the old one's. A node set inside itself is refused with a warning. A node declared in a `View3D` itself has an empty `parent`, where Qt's names the scene's root node, which no QML declares; setting `parent` to null takes a node out of the scene (`features/quick3d/node-parent.feature`). Its own methods are called by name inside the view, `pick(x, y)` as Qt's scope allows (`picking-unqualified.feature`). Scene properties (`scenePosition`, `forward`, …) are bound when first read, so nodes nobody asks pay nothing. A camera outside any `View3D` maps through a viewport one unit square. `lookAt` writes `eulerRotation`, keeping +Y up.
- **`Repeater3D` puts its nodes in its own `data`,** not its parent's as `Repeater` does: it is a node, and its nodes move with it.
- **`Loader3D` is `Loader`'s machinery** (`ljos::loader`, the `Loads` trait): the same `Status`, `setSource` with properties, asynchronous loads and boundary. What it made is in its own `data`, so it moves with it, and the scene leaves a node out while it is still being made in the background (`features/quick3d/loader3d.feature`).
- **`ResourceLoader` is a node that draws nothing** and holds a `ljos_3d::Resident`: the textures, geometries and mesh files it lists. The renderer uploads them after it lets go of what no scene holds, so they are on the device before a model draws them and stay while they are listed. A texture is uploaded as a colour map with its own sampling, the key a material's colour map draws with; a map read as numbers (metalness, normals) is a second upload when it is drawn. `meshSources` is a `var` holding URLs, resolved against the file that wrote them (`features/quick3d/resource-loader.feature`).
- **`QuaternionAnimation` lives in `ljos_quick`** beside the animations it runs with; `ljos_quick3d` registers it through the facade. Its Euler ends compose as `eulerRotation` does (Z, then X, then Y). An animation declared `on` a member of a value (`eulerRotation.y`, `font.pixelSize`) moves the member, for any module.
- **Textures load when first drawn.** A small local picture (≤ 512² by its header) is decoded on the spot, as an `Image`'s is, so the first frame has it. Others are read in the background and the frame waits for them, as Qt reads a texture before it draws. A view that drew without the picture is painted again when it arrives, so nothing polls. A picture that cannot be read is left out until the source changes.
- **One upload a picture.** The renderer keys uploads by the picture's id and lets them go when no scene holds the picture, so one picture on many materials and views is uploaded once. The decoded pixels are let go after the upload; mipmaps are made on the CPU.
- **Probes.** A light probe (Radiance or an ordinary picture) becomes a cube of up to 512 a side, prefiltered once on the GPU into six specular levels and a 32² irradiance cube. The specular response uses Karis's analytic environment BRDF, not a lookup table. `probeHorizon` darkens the lower half in world space. The pixels are let go once uploaded.
- **Half-float scenes, tonemapped at the end.** Lit scenes are drawn in `Rgba16Float` and tonemapped (none, linear, ACES, Hejl-Dawson, filmic) as they are resolved. A scene with effects, ambient occlusion or an `ExtendedSceneEnvironment` stays in half floats untonemapped through its passes, and the last pass tonemaps, grades and dithers it, with FXAA after. A target that cannot render half floats (WebGL2 without `EXT_color_buffer_float`) draws without a probe; hosts pass the adapter so the renderer knows.
- **Tonemap defaults.** The default is Linear, as the documentation says. `TonemapModeNone` writes light as it is, ignoring exposure and `probeExposure`. `TonemapModeCustom` draws as Linear. Exposure and white point come from `ExtendedSceneEnvironment`; a plain `SceneEnvironment` draws with both at 1.
- **Sky box fallbacks.** `SkyBox` without a probe, and `SkyBoxCubeMap`, draw the clear colour (opaque black by default). `SkyMaterial` with no `skyMaterial`, or one whose shader makes no program (warned of once), draws as Transparent. `backgroundMode` has Qt's numbers: Transparent 0, Color 2, SkyBox 3, SkyBoxCubeMap 4, SkyMaterial 5.
- **`SkyMaterial` is a probe drawn by a shader** (`features/quick3d/sky-material.feature`). Its snippet runs as a full-screen effect pass once for each face of a cube of `radianceMapSize` a side, `qt_eyeDir` being the way each texel looks along. The cube is then filtered as a light probe's is, and remade only when a uniform's value, a texture or the size changes. It lights the scene whatever the background, unless `enableIBL` is off, and with the SkyMaterial background it is the sky box, blurred by `skyboxBlurAmount`; `probeExposure`, `probeHorizon` and `probeOrientation` are a light probe's alone. A `lightProbe` takes its place in both and hides it, as in Qt. With no shader it draws its own picture of the cube's faces, written from what Qt shows, not Qt's shader.
  - The light is filtered with as many samples as a probe's whatever `iblSampleCount` says: Qt's picture barely changes with the count (6 levels in 255 from 32 to 1024), and this filter needs the full count to make it.
  - `iblRenderFrames` is kept: the cube is filtered whole in the frame it changes. Every `skyboxMode` draws the background from the cube, which is the picture Qt's screen-space modes draw for a sky of the way looked along.
- **Shadow maps.** Shadow settings live on the light's `Node` (`Node::shadow`), next to `casts_shadows` and `receives_shadows`, so the scene stays one tree of plain data.
  - One `Depth32Float` 2D array per target holds every layer: one for a spot light, six for a point light (a cube's faces, drawn as six 90° perspectives), one per cascade for a directional light. The array and its comparison sampler go in the frame's bind group, because WebGL2 allows four groups.
  - At most 16 lights, and the first 4 that cast shadows get maps (24 layers). The maps share one side, the largest asked for, halved until the array fits in 64 MiB, never below 256.
  - An array of a multiple of six square layers is taken for cube maps by wgpu (and by GL), and its layers then read back as nothing; the array gets one layer more. GL also takes an array of one layer for a plain texture, so there are at least two.
  - Without cascades a directional light's map covers every model that casts or receives shadows, wherever the camera is; with them, each cascade covers its slice of the camera's view out to `shadowMapFar`, blended into the next over `csmBlendRatio`.
  - `shadowBias` moves the surface towards the light, in scene units, before it is compared. `softShadowQuality` takes 1 to 16 samples on a disk `pcfFactor` across; PCF32 and PCF64 take 16. `shadowFilter` and `use32BitShadowmap` are kept without effect.
  - Casters are drawn with their material's cull mode. Blended and masked materials cast solid shadows.
  - The maps are drawn again only when a shadowed light or a caster changes: a camera that moves (without cascades) reuses them.
- **2D items are pictures drawn by the 2D painter.** `ljos_quick::item_picture` lets a reader (the view) ask for a picture of an item. The scene that shows the reader adopts the item's tree, under a hidden node when it is not in the window, so it is laid out and painted as any item, and draws it off the screen on the CPU at the scene's scale (`compose_subtree_in`, the CPU reference painter). It draws it again only when the frame's fingerprint changes, then repaints whoever read it. The first frame lacks the picture; the next has it. The pixels go to `ljos_3d` as an ordinary `TexturePixels`, so every painter and the web draw it with no new renderer code.
  - `sourceItem` shows the item's own bounds; `source` is then ignored, as documented.
  - An `Item` declared in a `Node` is moved under an item of no size that the node holds, so `anchors.centerIn: parent` centres it on the origin. The holder's children are one picture of the rectangle they cover, shown on an unlit, two-sided rectangle one scene unit a pixel, whose top-left corner is where the items' is, with y turned up. These rectangles cast and receive no shadows.
  - **Presses through the pick.** `View3D` is a pointer portal (`ljos_quick::register_pointer_portal`). A press nothing above the view takes goes to the item the nearest hit shows: a node's items where their rectangle is hit, or the `sourceItem` of a pickable model's first material's colour map (`diffuseMap`, `baseColorMap`) at the texture's own UV transform and tiling. The item's tree is hit-tested from the items themselves, topmost first, and the moves and the release follow through the same mapping while the press is held; off the model they land off every item, so a release there is no click. `pick` still reports models only (`hitType` stays Model).
- **Custom shaders are GLSL snippets translated to WGSL by naga** (`ljos_3d::snippet`), wrapped with the documented keywords, when a view first draws them. No new crate: naga is wgpu's.
  - A snippet file is read synchronously when it is a resource or a local file; one on the network is refused with a warning. A program is cached on its object by the URLs, shading mode and uniform layout; a failure (unreadable, not compiling, unsupported) is warned once, naming the file, and the model or effect draws nothing.
  - A material's or effect's properties past the native ones are its uniforms: a colour made linear, a `quaternion` as (x, y, z, scalar); `var` and `string` are skipped. A `TextureInput` property is a sampler; a disabled one samples opaque black. At most 8 textures and 8 `VARYING`s.
  - A pass without a fragment shader copies its input. A `BufferInput` with no sampler is the pass's `INPUT`; one naming a sampler that a `TextureInput` property also names replaces it. `SetUniformValue` changes a uniform for its own pass.
  - `aoEnabled` (6.5) decides once it is authored; otherwise `aoStrength` alone does, as before 6.5. Turning it on gives a zero strength 100 and a zero distance 5.
  - `Material.depthDrawMode` is on every material; the built-in materials ignore it.
  - Kept without effect: `glowUseBicubicUpscale` (levels are scaled up linearly), `sourceAlphaBlend`, `destinationAlphaBlend`, `alwaysDirty`, `lineWidth` and `Buffer.bufferFlags`.
  - **The lens flare** is built as passes over the picture, after glow. Light past `lensFlareBloomBias`, times `lensFlareBloomScale`, goes into a half-size picture. From it, mirrored through the middle, come `lensFlareGhostCount` ghosts spaced by `lensFlareGhostDispersal`, weighted down by `pow(1 - distance / 0.7071, 10)`, and a halo `lensFlareHaloWidth` out, stretched by `lensFlareStretchToAspect`, weighted by the same with power 5. Each is read three times `lensFlareDistortion` texels apart for its colours, and coloured by `lensFlareLensColorTexture` or a built-in rainbow. A separable blur `lensFlareBlurAmount / 2` wide softens them. Over the picture they are multiplied by the dirt and added with the starburst, each a texture or a built-in noise and rays; only a starburst leaves the flare itself to the starburst's shape. The starburst turns by `atan2(d.x, -d.z) + asin(d.y)` of `lensFlareCameraDirection`, a member of its own, not read from the camera. Constants other than the members' come from no Qt source and are unchecked.
  - **Surfaces for reflections and global illumination.** Only a view with either on draws them (`ljos_3d::gbuffer`), in place of the depth-only pass and with the lit shader's vertices and maps: normal and roughness in one half-float picture, base colour and metalness in another. Past 1 the roughness marks what a built-in `DefaultMaterial` (2, not reflective) or an unlit or custom material (3, neither effect touches it) is. WebGL2's float targets hold, and two targets are its minimum; a device that had fewer leaves the two effects out with one warning.
  - **`ssrEnabled`** marches each surface's reflected ray across the screen in steps of a pixel, capped by `ssrMaxSteps`, depth interpolated as the projection has it; a hit is less than `ssrThickness` behind the depth, refined by five halvings. It fades at the picture's edges, at the ray's far end, and by `(1 - roughness)²`, so that rough surfaces leave reflection to the probe, and is blurred by roughness with 12 taps up to 12 pixels. Fresnel (Schlick, `f0` from base and metalness) scales it, and it adds over the picture. `DefaultMaterial` does not reflect: it has no roughness of this kind.
  - **`ssgiEnabled`** is horizon-based: `ssgiSliceCount` directions, both ways, `ssgiSampleCount` samples up to `ssgiSampleRadius` × the view's height, at `ssgiBufferSizeFactor` of the size, faded past the reach by `ssgiHitThickness` of it. What rises above the horizon so far hides the sky by its rise and gives its light without a term for the sender's facing. `ssgiIndirectLightEnabled` off leaves only the hiding. A 5 × 5 blur and the scale-up respect normals as well as depth, as depth alone does not part two surfaces at a crease. `ssgiSimulatedBounceEnabled` gathers a second time in the same frame from what the first lit, times `ssgiSimulatedBounceFactor`, rather than from the frame before: a still scene draws one frame and would otherwise show no bounce.
  - A `CustomMaterial` on an instanced model is drawn once per copy, and its vertex stage reads the copy as `INSTANCE_MODEL_MATRIX`, `INSTANCE_MODELVIEWPROJECTION_MATRIX`, `INSTANCE_COLOR`, `INSTANCE_DATA` and `INSTANCE_INDEX`; one on a skinned model reads `BONE_TRANSFORMS`, `BONE_NORMAL_TRANSFORMS`, `JOINTS` and `WEIGHTS`. The default `POSITION` is bent by both, so a snippet that never names them draws like a built-in material. `BONE_NORMAL_TRANSFORMS[i]` is worked out from the joint's matrix where it is read rather than kept beside it: half the palette, for an inverse a snippet reads at most four times a vertex. A model drawn once reads row 0, the identity, with data 0.
  - **`SCREEN_TEXTURE` and `SCREEN_MIP_TEXTURE`** are one texture, with mip levels when a material of the view names the second. Only a view with a material that reads it pays: its scene pass is cut in two, the opaque models that do not read the screen first, then the picture (resolved, where it is multisampled) is copied and its levels made, then the rest is drawn over it, so neither those materials nor transparent models are in it, as the documentation's order says. It holds what an unprocessed view's picture holds, sRGB with light above 1 clipped (8 bits a channel, as `ljos_3d::gpu::COLOR_FORMAT`): in a post-processed view the copy encodes the linear light, so a material reads the same in both. The texture is freed once no material of the view reads it.
- **Kept without effect:** `mappingMode`, `tilingModeDepth` and `autoOrientation`.

- **glTF through the `gltf` crate** (1.4.1, default features off but `names` and `KHR_materials_unlit`; no networking, no image crate, its own base64 for `data:` URIs). PNG and JPEG are decoded with `png` and `zune-jpeg`, already in the workspace. All of it is behind `ljos_3d`'s `gltf` feature, which `ljos_quick3d` turns on by default; without it every `source` is an error that says so.
- **A loaded model goes through `MeshSource::Custom`,** one `CustomGeometry` per primitive, interleaved F32 (position, normal, UV0, UV1, tangent) with u32 indices: no second upload path. Its nodes are added under the loader's scene node at each walk, so they cannot be bound to; each mesh primitive is a pickable model, and a pick's `objectHit` is a `Model` the loader owns, named after the file's node, its transform the identity (where it is placed is the file's business, not the object's).
- **A `.mesh` file goes through `MeshSource::Custom` too.** `ljos_3d::mesh_file` reads versions 3 to 7 with no new dependency: corners, indices of any width, sub-meshes, joints and weights, and a version 7 file's morph targets; a bad file is an error with a message. Each sub-mesh is a scene node under the `Model`'s, with `materials[i]` or the last material, or the default where the list is empty (as a built-in mesh draws, though Qt's documentation says such a model draws nothing). A pick names the QML `Model`. `Model.source` reads the file through the same fetch path as a texture, relative to the QML file, and parses on the pool; a frame draws without it until it arrives, and arriving repaints the view. The first `Model` to ask starts one read that no one `Model` owns, and all of them hold the one result, so one file is uploaded once however many draw it. An unreadable file warns once, `Model: <url>: <why>`, and draws nothing. A `Model`'s `Skin` moves a file's joints as a loaded mesh's. Morph targets are drawn by the `Model`'s `morphTargets` weights, baked in when the file is built; custom-geometry targets are accepted only, and a target's tangent and binormal deltas do not move. Vertex colours are kept and drawn under `vertexColorsEnabled`. Only a file's first mesh is drawn; tangents and binormals are not kept, as tangents are derived from the UVs and the renderer does not draw the other two.
- **`Node.pivot` is the point `position` places:** the node's origin is `position` minus the scaled, turned pivot (`Transform::about_pivot`), for drawing and for `scenePosition`, `mapPositionToScene` and the rest of scene space alike.
- **Textures are decoded on the pool into plain RGBA8** (`ljos_3d::gltf::MaterialTextures` beside each material, with UV set and sampler). `ljos_3d::gltf::scene_material` makes them the material's maps: each factor times its texture, roughness from green and metalness from blue (the maps' default channels), `normalTexture.scale` as the normal strength and `occlusionTexture.strength` as the occlusion amount. glTF lays UVs out with the image's top at v = 0, as the built-in meshes do, so nothing is flipped. A picture is one `TexturePixels` shared by every material using it, so it is uploaded once; its id comes from `fresh_pixels_id`, the top half of the id space, which an image cache's ids never reach. The pixels stay after the upload, because the model is re-added at every walk and another view or renderer may draw it later. A texture names its UV set, and the renderer reads the first two; past the second, the second. Images are at most 8192 a side.
- **What is refused.** Points and lines are skipped with a warning, as are sparse accessors. A buffer that cannot be had is an error; an image that cannot be had or decoded is a warning and its material keeps its factors. A node with two parents or in a cycle is an error. The roots are the default scene's, else the first scene's, else the nodes no node holds. A matrix is taken apart into translation, rotation and scale, so shear is lost. One glTF unit is one scene unit.
- **OBJ is read by hand in `ljos_3d::obj`, behind the `gltf` feature:** no new dependency, no threads, the same `Asset` and `Fetch` as glTF, so a web host takes it too. `RuntimeLoader` chooses the reader by the extension in any case; another extension is an error in `errorString`.
- **How OBJ meets the scene.** `o` and `g` each start a model, a repeated name joining the same one; `usemtl` makes one primitive for each material in a model. Polygons are fanned from their first corner; negative indices count back from the line they are on. A face without normals takes its own, or the area-weighted mean within its `s` group. `v` is turned over to run down the image. Tangents come from the UVs at upload, as a glTF mesh's do. Lines, points, curves and surfaces are not drawn. A vertex that cannot be read, a file with no faces and a file with a NUL byte are errors; a bad face, a missing `.mtl`, a missing or undecodable picture are warnings and the defaults stay.
- **How MTL meets the material.** `Kd` and `Ke` are linear light (as glTF's factors and what scene exporters write); `map_Kd` multiplies `Kd`; `map_Ke` with no `Ke` shows whole. `d` or `1 - Tr` is opacity; `map_d` reads the picture's alpha if it has any, else its red. `Ns` becomes roughness `(2 / (Ns + 2))^(1/4)`, an approximation (Walter et al.'s Blinn-Phong match): another model of light, and only the highlight's width carries over. No `Ns` is roughness 1. Metalness is 0. `illum 0` is unlit; other `illum`s are ignored. `map_Bump`, `bump` and `norm` are read as a normal map, not a height map. `-clamp on` and `-bm` are read; `-o`, `-s`, `-t` warn and are not applied. A map is relative to its `.mtl`.
- **`Node.opacity` multiplies down the tree** (the documentation says only "inherited"; an Item's multiplies). A model below 1 goes through the transparent pass whatever its alpha mode: a mask's cutoff tests the material's alpha alone, and `Opaque` ignores the material's alpha, not the node's. At 0 a model is not drawn and casts no shadow, though it can still be picked. Below 1 it casts its whole shadow, as a blending material does. A `CustomMaterial` is hidden at 0 and otherwise drawn whole: its shader writes its own alpha, and there is no built-in for it to read the node's.
- **`status` stays Empty while a file loads:** Qt names no Loading value. A source's files are found as any source is (resource, local path, fetch), relative URIs against the glTF's own URL; the files it names are fetched together, through `EngineFetch` (§ The web embedding contract). `bounds` is a map of `minimum` and `maximum` (`vector3d`), zero when nothing is loaded. `instancing` draws every loaded model by the table.
- **Instance rows.** A copy is 80 bytes: the top three rows of its matrix and its linear colour at locations 4–7, and its custom data at location 11 (`InstanceListEntry.customData`, `RandomInstancing.customData`, `FileInstancing`'s `custom`), one per-instance vertex buffer. The data costs every copy 16 bytes rather than a second buffer and a second set of pipelines for the materials that read it, as every pipeline reads the same buffer. Every model is drawn from such a range; one drawn once reads row 0, the identity, so one pipeline draws both. The rows are written only from the first that changed, so a still table costs no upload. `depthSortingEnabled` sorts a model's copies far to near among themselves; `hasTransparency` blends them by their colour's alpha. Picking tests each copy and gives its row as `instanceIndex`, −1 for a model that is not instanced.
- **The second vertex buffer.** A mesh with a second UV set or joints gets a second buffer (UV1, joints as `Uint16x4`, weights) at locations 8–10, drawn by `vs_extra`; other meshes pay nothing.
- **Skins on the GPU.** A skin's palette (joint world matrix times inverse bind) is at most 256 joints (`MAX_JOINTS`), a slot of a per-target uniform buffer bound at a dynamic offset beside the model's uniforms (WebGL2 has no storage buffers). Picking reads the same bent pose, so a skinned model is picked where it is drawn. In QML, a skin naming a joint that is not in the scene is drawn unskinned rather than torn; in a loaded file, such a joint stays where the loader is.
- **Materials: what is drawn and what is only accepted.** Principled and Default materials have specular amount, tint, Fresnel power and scale, `specularMap`, clearcoat (on the geometric normal), a `blendMode`, height mapping, their own `lightProbe` (not turned, with no horizon) and transmission, which shows what is behind without refracting or tinting it. Fog falls on lit surfaces only and transmits only with depth on; height fog uses its curve and density. A model's light scope is a mask per model: shadows do not change, and a custom material is not in it. `depthBias` orders models, and `depthTestEnabled` off does not cover a custom material. A material of opacity 0 draws nothing whatever its `alphaMode` (not checked against Qt: there is no QtQuick3D beside `qml6` here; car-configurator's invisible positioners ask for it); between 0 and 1 `Opaque` stays opaque. Accepted and stored, drawing nothing: `levelOfDetailBias`, `receivesReflections`, `castsReflections`, `ReflectionProbe`, `temporalAA*`, `depthPrePassEnabled`, `clearcoatMap`, `clearcoatRoughnessMap`, `clearcoatNormalMap`, Principled's `specularMap` and `specularReflectionMap`, `thickness*`, `attenuation*`, `pointSize`, `lineWidth`, and Default's `specularModel`, `indexOfRefraction`, `specularReflectionMap`, `bump*`, `translucency*`, `lightWrap`, `pointSize`, `lineWidth`.
- **A custom material's shader may be text in QML.** `__vertexShaderCode` and `__fragmentShaderCode` win over `vertexShader` and `fragmentShader`. A `matrix4x4` property is a uniform, and a `var` holding a `TextureInput` when the program is made is a texture. Only the textures a shader names take a place, so a material may declare more than `MAX_TEXTURES`. `texture()` in a vertex shader reads level 0. A shaded one honours `FRESNEL_*` and `CLEARCOAT_*`; `IOR` does not set its reflectance. `MORPH_POSITION(i)` and the others read the vertex itself, as morphs are already in the mesh. `#include` of Qt's `.glsllib` files is not provided (`parallaxMapping`, `principledMaterialFresnel`).
- **Morph targets are applied when the file is built,** by the node's weights, else the mesh's. A glTF's targets are changes, added with their normals and tangents and the normals made unit length again; a `.mesh` file's are values, gone towards from the shape's own, whatever a `MorphTarget` says it is of. A `CustomMaterial` is handed the shape already weighed, so `MORPH_POSITION(i)` and its like give the corner itself, `QT_MORPH_MAX_COUNT` is 0. They do not change after, as nothing in QML or the file (animations being left out) changes them.
- **`InstanceRange.proportional` defaults to false.** The documentation's text says true, but its examples (a position range from one corner to another filling a box) only work with each component picked on its own; following the text puts every copy on one line. `randomSeed` −1 is random, picked once per change of the inputs, so the table does not churn while nothing changes. Quaternion ranges are x, y, z, w; colour ranges are picked in the colour model.
- **`QtQuick3D.Helpers` built in part.** The module is registered with the types Ljós builds (M10, M11, M12) and still stands in for the rest (Non-goals), so an application that uses one of those loads around an empty `Item`; the compiler marks the Qt types the own table exports as built (`Type::is_built`, `TypeOracle::is_built`), and in a module that stands in, a built type resolves as itself while the rest still stand in as `Item`. A partly built module raises no stand-in warning for its built types.

- **Helpers lives in `ljos_quick3d`, no new crate.** QML-written types (controllers, `AxisHelper`, `DebugView`) are compiled by `build.rs` into a pack the crate loads, so the runtime never links the parser. `QtQuick3D.Helpers` is no longer in `STANDING_IN`.
- **Generated geometries are synchronous.** `asynchronous` is accepted and `status` is Ready at once. Cone and cylinder defaults (the documentation gives none): top 0 or 100, bottom 100, length 200, 32 segments.
- **Controllers.** `OrbitCameraController`: `xInvert` false makes yaw fall with a drag right, `yInvert` true makes pitch rise with a drag down. `WasdController` speeds are per frame at 60 Hz times 60 per second, driven by an animation that runs only while a key is held.
- **`HeightFieldGeometry`:** Y runs 0 to `extents.y`, X and Z are centred, height is the mean of red, green and blue. `ProceduralMesh` draws each of its `subsets` with the material of its place; `colors`, tangents and `uv1s` are kept, not drawn.
- **`DebugView` statistics** come from `ljos_3d::stats`, a process-wide record the renderer writes once per frame (renders, draw calls, shadow passes, frame time). The shell gives it the GPU time as readings come back (`set_gpu_seconds`): `gpuTime` is the views' whole time, post-processing included, and `gpuPostTime` the post-processing passes alone, −1 where nothing post-processes or the device cannot time. The panel refreshes on a 500 ms `Timer` only while it is visible: the one timer that is not driven by input or animation, and it stops with the panel.
- **`InstanceModel` reads what QML wrote into the table,** not what the GPU was given, so its rows are there on a host without a GPU. A Rust model's role named `modelData` is the delegates' `modelData`, as `InstanceModel`'s documented role asks.
- **`TextureData` is read once a commit into what the renderer uploads:** floating point light becomes a shared exponent (RGBE), so light beyond 1 survives, and one channel becomes red.
- **`ProceduralSkyTextureData` is painted on the CPU,** once per change, as an equirectangular RGBE image laid out as a light probe reads one, so a host without a GPU paints the same sky.
- **`ExtrudedTextGeometry` uses the text stack `Text` uses:** `skrifa`'s outlines of the laid-out glyphs, flattened at the font's pixel size (a larger font is smoother text, not larger) and filled with `lyon_tessellation`, already linked through `ljos_render`'s B0 backend and now a workspace pin, so no new crate is built. An em is `scale` units; `depth` is not scaled. The mesh's origin is the rear left end of the first baseline. No text is an empty mesh and `Ready`. A run made bold synthetically keeps its regular outline.
- **`LodManager` measures from the camera to the manager's own place** (the documentation says "the child nodes", without saying where). The fade is `fadeDistance` wide, centred on the distance. Levels past the last child show the last child; children past the last distance's level stay hidden. It writes the children's `visible` and `opacity` from an effect woken by the camera or manager moving, so a still scene runs nothing. In the fade the levels are drawn laid over each other in declared order, each blended, so a little of the background shows through (about a fifth at 0.25 and 0.75).
- **A node's changed part writes `position` from all three parts.** Taking the other two from `position` lost a part whose binding changed in the same update, such as a camera moved by `x` and `z` together. While `position` is being split into its parts, the parts do not write back.
- **`InfiniteGrid` is finite:** 100 intervals each way, drawn from the `SceneEnvironment`'s children at the scene root.

- **One mapping, two readers.** What a QtQuick3D member means, its default and its enumeration's numbers are written once, in `ljos_3d::qml`, read through `SceneSource`. The engine's `EngineSource` and a web graph are its two readers. The defaults live in `qml::defaults` and the native types' `Default` impls are written from them, so a member left out of a web graph and one left at its default in QML draw alike. A colour default is given as bytes and divided in `f64` (`qml::srgb8`), as the engine's colour is, so both readers give bit-identical scenes; an euler rotation is made a unit quaternion as an authored one is.
- **`SceneSlot` has no Gherkin.** It changes nothing QML can see: the still-scene scenarios and the idle checks already say a scene that draws the same is not drawn again. Its unit tests say it tells its listener once per change taken. The `View3D`'s slot has no listener, because the engine's tracking paints it.
- **The renderer is shared with the device** (`Gpu`), not made per view. What it keeps is let go when no scene holds it any more (the textures, probes, programs and custom meshes are held by weak references), not per view, so sharing it is correct as well as cheaper. It is behind a `Mutex` so a `SurfaceView` stays `Send` where wgpu's types are. `Gpu::new` takes no surface target: making an adapter that can present to a surface needs the surface, made from the instance `Gpu` makes, so the first view makes its `Gpu` (`SurfaceView::new`) and hands it on (`SurfaceView::gpu`).
- **`Fetch` replies by callback with a context** (`type Cx`): the native reply needs the engine, which a callback cannot keep, and a browser's needs nothing. No futures, so no executor and no thread on either side. Files a glTF names are fetched together, where the loader used to fetch remote ones one at a time.
- **A configure is answered with a frame on every painter.** The processor's painter draws what its buffer lacks and commits, even if nothing changed. Committing nothing left sway's transaction to time out after 200 ms and held the window's next resize that long (§ Performance, first frame that answers input).

- **`CustomCamera.projection` is an OpenGL matrix,** as the documentation writes one (depth -1 at the near plane to 1 at the far). The renderer moves its depth into wgpu's 0..1 (`z' = (z + w) / 2`), so x, y and w, and the picture, are as given. Its clip planes, for shadows, fog and picking, are read back from where the depth's ends lie down the middle of the view; an identity projection shows only what lies from -1 to 1 in x, y and z about the camera, so a scene of the usual size draws nothing, and picks as an orthographic one. The default `projection` is the identity, as qml6 6.12 has it.
- **`FrustumCamera` with no width or height draws nothing,** as qml6 6.12 does with its zero `top`, `bottom`, `left` and `right`, instead of a projection of infinities.
- **Picking goes through the camera that draws.** qml6 6.12's `View3D.pick` with a `FrustumCamera` or `CustomCamera` misses a model where it is drawn (it seems to pick through a centred view); `mapToViewport` and `mapFromViewport` agree with the picture there, and so does Ljós's pick (`@ljos-only` in features/quick3d/cameras-custom-frustum.feature).
- **`DebugSettings.wireframeEnabled` draws each triangle's edges** in the colour the surface would have, over what is behind; shadow maps and the depth pass stay filled. Where the adapter has `POLYGON_MODE_LINE` (`ljos_3d::wireframe_features`, asked for by every device Ljós opens) the rasterizer draws the lines; where it lacks it (WebGPU, WebGL2, some mobile GPUs) each mesh gets a line list of its edges, made once when first drawn so, every edge once (`ljos_3d::wire`). That fallback is not culled, so the edges at the back of a closed mesh show too. Both paths shade an edge as the side its triangle shows: each vertex carries its triangle's other two corners and the vertex stage works out which way the triangle turns, because a line's fragments always say they are front-facing, and RADV says the same of a triangle drawn as lines. The fallback draws an edge two triangles share once, as the first of them shows it.
- **`DebugSettings.materialOverride` draws one term of the built-in materials' shading:** colours (base colour, diffuse, specular, emission) through the environment's tone mapping, amounts (roughness, metalness, shadow occlusion, ambient occlusion, F0) and directions (normal, tangent, binormal as `d × 0.5 + 0.5`) as they are, as qml6 6.12 draws them. With effects or an `ExtendedSceneEnvironment` the tone mapping is the last pass's, and it maps every term, amounts and directions too, as Qt's does. Shadow occlusion is the product of what each light's shadow leaves. An unlit material shows its colour for base colour, 1 for the occlusions, the mesh's frame for the directions (as above), and 0 for the other terms, which only light makes, diffuse too. A colour past 1, as an emission of 4, is clamped only where the scene is the picture; drawn for effects it is kept for the last pass to tone map, as Qt keeps it. A `CustomMaterial` is drawn as its shader says, not overridden (DECISION: Ljós cannot know which of its values is which term).
- **The shadow-map debug switches** (`drawDirectionalLightShadowBoxes`, `drawPointLightShadowBoxes`, `drawShadowCastingBounds`, `drawShadowReceivingBounds`, `drawCascades`, `drawSceneCascadeIntersection`, `disableShadowCameraUpdate`) are real properties, read and written, and not drawn yet: they need line overlays the renderer does not have.

## Open risks

- **Unchecked M9 conventions:** the snippet keywords' exact meaning (`BASE_COLOR` against the light functions, `EMISSIVE_COLOR`'s tonemapping), the glow levels' weights and blend modes, the vignette, depth-of-field and SSAO kernels, and the enum numbers come from the documentation, not qml6. The features' pixels wait for QtQuick3D on the reference machine.
- **GLSL beyond the features' snippets.** The translator is checked on the features' snippets and the unit tests, not on the qtdoc examples' shaders; an unsupported construct is a warning naming the file, and the model draws nothing.
- **Post-processing cost on slow GPUs.** Each effect pass, the depth pass, SSAO, glow's levels and DoF are full-screen draws on every frame the scene changes; unmeasured on the Pi Zero profile and WebGL2. Reflections and global illumination are the dearest of them: on llvmpipe, at 400 × 300, reflections take 18 ms and all three new effects 23 ms of a frame (§ Performance), and the march grows with the picture and `ssrMaxSteps`.
- **Screen-space effects know only what the view shows.** A reflection of something off screen or behind another surface is missing, and where reflections are on over a light probe they add to the probe's reflection rather than replace it, so a mirror showing both is too bright there. A pale fringe one pixel tall can remain where a surface meets another at a crease, in the gathered light scaled up from half size.

- **GL state shared with wgpu.** The GL painter and wgpu take turns on one context. What each sets for the other is listed in § The GL seam; a later wgpu that keeps more state from device creation, or a painter change that leaves more bound, shows as a broken frame, not an error. The desktop sandbox pictures (`cua-gl.png` on RADV and llvmpipe) are the check.
- **No oracle yet:** `qt6-quick3d` is not installed. Conventions taken from the documentation are not checked against qml6:
  - which way lights point;
  - the order euler rotations apply in (the spike applies z, then x, then y);
  - the default tonemapping;
  - the strength of ambient light.
- **Target lifetime** is handled on every path: egui-wgpu's `retain` and the GL painter keep the targets of the views the frame shows, and the read-back pictures keep those drawn in the frame. Each path has an automated test:
  - `ljos_quick3d`'s `a_destroyed_view_lets_go_of_its_picture` checks the read-back path through twenty Loader rounds.
  - `ljos_egui`'s `views_that_come_and_go_leave_no_pictures_behind` checks egui-wgpu's: views come and go for fifty rounds, and wgpu's count of live textures comes back to where it was.
  - `ljos_shell`'s `views_that_come_and_go_leave_no_gl_textures_behind` checks the GL painter's, on every EGL device without a window (radeonsi and llvmpipe here), and prints SKIPPED where EGL has none. It found that wgpu frees textures only at a submit or poll, so the GL textures of the last views gone outlived them: the painter now polls once, without waiting, when it lets pictures go, and when it is dropped.
- **MSAA and the blit:** resolving before the blit keeps composition unchanged. The cost is to be measured at M3.
- **Unchecked M7 conventions:** whether Qt's `pick` hits triangles or bounding boxes, `PickResult.uvPosition` for primitives, and `mapFrom3DScene`'s z (taken as the distance past the near plane) wait for qml6 with QtQuick3D.
- **The web wrapper's owner** is ljos-web. Its embedding API has to agree with `SurfaceView`.
- **The web after M3.** The harness now also draws a scene with MSAA 4×, PBR spheres under a directional and a point light, a textured cube and a blended sphere, one lit by a Radiance light probe shown as its sky box, one shadowed by a directional light with two cascades, a hard spot light and a soft point light, and two glTF files read by the loader, one with an unlit four-colour texture and one lit with a checker texture. All four match the native picture exactly on WebGPU and on WebGL2 (ANGLE on Vulkan), as the lit cube does, and an unchanged scene makes no GPU calls. What stays unchecked: a WebGL2 without `EXT_color_buffer_float` (the renderer then draws without the probe) and other browsers and GPUs.
- **M4 numbers** (RADV, 2048×1024 probe): its maps hold 16,822,272 bytes on the GPU. The prefilter frame takes about 48 ms the first time and 4 ms after (22 and 2 ms on GL); the transient peak is about 17 MB for the environment cube plus 8 MB for the source. `mise run bench` on a probe scene settles at 30.3 MiB private PSS, against 24.7 for `quick3d-cube`, with 0 % idle CPU. The bench is not in `bench/` because it needs an 8 MB `.hdr` beside it. Whether this is at most what qml6 uses waits for QtQuick3D on the reference machine.
- **Unchecked M5 conventions:** how dark `shadowFactor` makes a shadow (taken as the share of the light's direct radiance it removes), the bias in scene units, the PCF disk, and how far cascades reach all come from the documentation, not qml6. The `shadows` feature's pixels wait for QtQuick3D on the reference machine.
- **Shadow cost on slow GPUs.** Every shadowed point light is six extra passes over its casters, and a moving caster redraws every map. On the desktop this is 0.15–0.3 ms a frame for three lights; on the Pi Zero profile and WebGL2 it is unmeasured (WebGL2 draws the same shadows, in 59 calls for three shadowed lights).
- **Probe orientation and the env BRDF** follow the documentation and common practice, not qml6; the exact blur of `skyboxBlurAmount` and the Hejl-Dawson and filmic constants are the published ones, which Qt may tune differently.
- **2D items in 3D:**
  - The picture is cut to the item's bounds (`sourceItem`) or to its children's rectangle (a node's items), so a child drawn outside is clipped. Every change redraws the whole picture on the CPU, which costs a large or busy item more than a GPU-shared texture would.
  - One area per item: a node's holder and a `sourceItem` are separate items, but the same item used as two textures with different areas takes the last.
  - Whether Qt flips a `sourceItem` texture, what a node's items are lit by and how a press is mapped all come from the documentation, not qml6.
  - The desktop sandbox lost the first click after launch on both painters; later clicks all landed. Not seen in the features.
- **glTF beyond the test files.** The loader is checked on its own small files and fuzzed (prefixes, digit and byte mutations, 4000 rounds a run, 300 000 once), not on exporters' output. Skins and morph targets are also checked on four Khronos sample files (CC0, fetched to a scratch directory and named by `LJOS_3D_ASSETS`; the test says SKIPPED without them, so CI does not run it). Until a KTX2/Draco/meshopt extension is wanted, files that need one fail to parse with the extension named. Animations and cameras in the file are ignored.
- **Unchecked M10 conventions:** whether Qt's `instanceRoot` keeps the space between root and model beside each copy, how `depthSortingEnabled` orders copies against other models, the `proportional` default and `randomSeed` −1, and the bent pose a skinned pick hits all come from the documentation, not qml6.
- **The compiler's partly built modules.** `is_built` changes how `ljos_front` resolves every stand-in module, not only Helpers; a Qt type wrongly listed as exported by the own table would resolve as itself and lose its stand-in. The `module-stand-in` and `check-without-qt` features guard the rule.
- **Instanced cost.** 10 000 copies take 4 points of a core more than one spinning cube (10.8 % against 6.7 %), the depth sort, where asked for, being on the CPU. A table that changes every frame is rewritten from its first changed row; tables much larger than the bench's are unmeasured, as are WebGL2 and the Pi Zero profile.
- **Helpers conventions are unchecked on Qt** (drag directions, speeds, cone defaults, height-field mapping). A `LodManager` fade lets a little of the background through, and the blended levels write no depth. `Node.opacity` does not reach a `CustomMaterial` below 1. `LodManager`'s place of measure and fade band, and `ExtrudedTextGeometry`'s origin, are unchecked on Qt. `InfiniteGrid` shows its edge to a camera that flies past 100 intervals. The qtdoc gallery examples that use Helpers (`fx-material-showroom`, `osmbuildings`, `toycustomizer`) were not run: the corpus checkout was absent in the clone.
- **The embedding contract is proven natively only.** `same_mapping` checks a name-keyed graph against the engine, and `ljos_3d` builds for wasm with and without `gpu` and with `gltf`; no browser has run `qml::build`, `SceneSlot`, `with_gpu` or `gltf::load` yet. Under WebGL2 a device draws into the canvas it was made for, so `with_gpu` on a second canvas fails as `Unsupported` there and a page needs a `SurfaceView::new` per canvas; only WebGPU shares. Two views on one `Gpu` are tested off-screen (`tests/it/shared_gpu.rs`), not on two surfaces, as a test run has no window.
- **Hooks a web host has not built** draw without their part (no texture pixels, no custom geometry, no shader programs, no loaded files, no 2D items) and say nothing; a host has to say which it builds.
