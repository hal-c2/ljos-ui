---
title: Shapes, gradients, canvas and effects
description: Draw vector paths with Shape and VectorImage, paint script graphics with Canvas, and apply gradients, shadows, blurs, shaders and particles.
section: ui
order: 6
---
# Shapes, gradients, canvas and effects

Use `Shape` for vector paths, `Canvas` for 2D scripted drawing, `Gradient` and `ShapeGradient` for colour transitions, and `RectangularShadow` and `MultiEffect` for shadows, blurs and masks, all from `Ljos.Ui`. For your own shaders, import the shader file as a type (`import "ripple.wgsl" as Ripple`) and use `Capture` for the picture of an item a shader reads, from `Ljos.Ui`. For SVG drawings use `VectorImage` from `QtQuick.VectorImage`, and for particle emitters use `ParticleSystem` from `QtQuick.Particles` (Qt's QML; neither has a `Ljos.Ui` home yet). Qt's `ShaderEffect` still runs as it is.

## Shape, ShapePath and path elements

Import `Ljos.Ui` (`QtQuick.Shapes` in Qt's QML) to draw vector paths inside a `Shape`. A `Shape` paints its `ShapePath` children in declaration order (later paths paint over earlier ones) along with any regular item children. A `Shape` with no paths has zero size and an empty `boundingRect`; when given paths and no explicit size of its own, it sizes itself to the far corner of `boundingRect` (which is the path's bounds grown by half its `strokeWidth` on each side, with `ShapePath.SquareCap` reaching further than `FlatCap` or `RoundCap`). Paths are still painted even when they extend beyond the `Shape`'s own size.

Use `containsMode` to control hit testing with `contains()`: `Shape.BoundingRectContains` (0, the default) matches any point inside the bounding rectangle, while `Shape.FillContains` (1) matches only points inside the filled paths.

Each `ShapePath` has defaults `fillColor: "#ffffff"`, `strokeColor: "#ffffff"` with `strokeWidth: 1`, `joinStyle: ShapePath.BevelJoin` (or `MiterJoin`, `RoundJoin`), `capStyle: ShapePath.SquareCap` (or `FlatCap`, `RoundCap`), `miterLimit: 2` (a `miterLimit` of `0` bevels every corner) and `strokeStyle: ShapePath.SolidLine`.
- Setting `strokeWidth` to `0` or a negative number suppresses the outline, leaving only the fill.
- An open path is filled as if a straight line closed it back to `startX`, `startY`, without stroking that closing edge.
- `fillRule` (`ShapePath.OddEvenFill` or `ShapePath.WindingFill`) decides whether regions wrapped twice by the path are left empty or filled.
- Setting `strokeStyle: ShapePath.DashLine` uses `dashPattern` (measured in stroke widths, defaulting to `[4, 2]`) and `dashOffset`.

Inside a `ShapePath` (or standalone `Path`), build geometry from `PathMove`, `PathLine`, `PathQuad`, `PathCubic`, `PathArc`, `PathAngleArc`, `PathCurve`, `PathPolyline`, `PathMultiline`, `PathRectangle` (with a corner radius clamped to half the shorter side, optionally bevelled) and `PathSvg` (which parses SVG `path` data up to the first syntax error and logs the position of any mistake).

```ljos
import Ljos.Ui

Item {
    width: 200; height: 120

    Shape {
        width: 200; height: 120
        ShapePath {
            strokeWidth: 4
            strokeColor: palette.windowText
            fillColor: palette.highlight
            joinStyle: ShapePath.RoundJoin
            startX: 20; startY: 100
            PathLine { x: 100; y: 20 }
            PathLine { x: 180; y: 100 }
            PathLine { x: 20; y: 100 }
        }
    }
}
```

This draws a triangle filled with the palette's `highlight` colour, with a 4-unit outline in its `windowText` colour and rounded corners, both from the reader's colour scheme.

## Gradients, RectangularShadow and MultiEffect

You can fill a `Rectangle` using its `gradient` property with a `Gradient` containing `GradientStop` children (`position` and `color`). A gradient with no stops leaves the rectangle's `color` intact, a gradient with one stop paints that single colour across the whole box, and when two stops share the same position the one declared first wins. For a `ShapePath`, assign a `LinearGradient`, `RadialGradient` or `ConicalGradient` to `fillGradient` and set `spread` (`ShapeGradient.PadSpread` by default, `ReflectSpread` or `RepeatSpread`).

Import `Ljos.Ui` (`QtQuick.Effects` in Qt's QML) to add shadows, blurs and colour adjustments:
- **`RectangularShadow`**: draws a soft-edged rectangle behind sibling items placed after it. It takes its own bounds, shifts them by `offset`, grows them by `spread`, rounds them by `radius`, and blurs the edge over `blur` pixels in `color` (defaults: `blur: 10`, `spread: 0`, `radius: 0`, `color: "#000000"`, `offset: 0, 0`). <!-- check: the RectangularShadow painting rule is marked @ljos-only -->
- **`MultiEffect`**: draws its `source` item with `brightness`, `contrast`, `saturation`, `colorization` / `colorizationColor`, `blurEnabled` / `blur` / `blurMax` / `blurMultiplier`, `shadowEnabled` (and `shadowOpacity`, `shadowBlur`, `shadowHorizontalOffset`, `shadowVerticalOffset`, `shadowColor`) and alpha masking (`maskEnabled`, `maskSource`, `maskThresholdMin`, `maskThresholdMax`, `maskInverted`). Note that `MultiEffect` does not hide its `source` item—the source is still drawn in its own place unless you hide it or use `ShaderEffectSource`. <!-- check: the MultiEffect painting rule is marked @ljos-only -->

```ljos
import Ljos.Ui

Item {
    width: 200
    height: 120

    RectangularShadow {
        x: 50
        y: 30
        width: 100
        height: 60
        blur: 12
        spread: 2
        radius: 8
        offset.y: 4
        color: "#60000000"
    }

    Rectangle {
        x: 50
        y: 30
        width: 100
        height: 60
        radius: 8
        gradient: Gradient {
            GradientStop {
                position: 0
                color: "#ffffff"
            }
            GradientStop {
                position: 1
                color: "#c0d8f0"
            }
        }
    }
}
```

Here the `RectangularShadow` sits behind the gradient-filled `Rectangle`, shifted 4 pixels down, grown by 2 pixels and blurred over 12 pixels.

## Canvas and VectorImage

`Canvas` provides a 2D drawing surface driven from script. It paints once automatically when first shown, passing the dirty rectangle (the whole canvas on first paint) to `onPaint`, where you call `getContext("2d")`. After the initial paint, an idle `Canvas` does no work until you call `requestPaint()` (or `markDirty`), and whatever was drawn stays on the canvas—including when the canvas grows—until you draw over it or clear it. What `getContext` gives has no type yet, so a file that paints on a `Canvas` keeps its scripts JavaScript with `pragma Scripts: JavaScript`.

```ljos
pragma Scripts: JavaScript
import Ljos.Ui

Canvas {
    width: 120
    height: 80

    onPaint: {
        const ctx = getContext("2d")
        ctx.fillStyle = "#2060a0"
        ctx.fillRect(10, 10, 60, 40)
    }
}
```

In a 2D canvas context, shadows default to opaque black (a blur of `0` or less is ignored), hatching patterns repeat an 8 by 8 pixel cell from the canvas origin, and `putImageData` replaces the destination pixels rather than compositing over them.

To display an SVG file as scalable vector paths rather than a rasterised bitmap, use `VectorImage`, which `Ljos.Ui` has under Qt's name (Qt's `import QtQuick.VectorImage` lowers to it). Its `implicitWidth` and `implicitHeight` come from the SVG file, `fillMode` defaults to `VectorImage.Stretch` (alongside `NoResize`, `PreserveAspectFit` and `PreserveAspectCrop`), and enlarging the item keeps its edges sharp. A missing SVG file leaves the item empty and logs a warning.

```ljos files=logo.svg
import Ljos.Ui

Item {
    width: 200; height: 120

    VectorImage {
        width: 120; height: 120
        source: "logo.svg"
        fillMode: VectorImage.PreserveAspectFit
        Accessible.name: "Logo"
    }
}
```

## Shader files, ShaderItem and Capture

A shader file is a type. Import it under a name and use that name as an item: `Ripple { }` is a `ShaderItem` drawn with `ripple.wgsl`. Its uniforms are its properties, typed as the shader declares them (`f32` is a `real`, `i32` an `int`, a `vec4f` whose name ends in `Color` a `color`), so `ljos check` reports a misspelt uniform or a value of the wrong type. A texture the shader samples is a property you give any item to: an `Image`, or a `Capture` of another item. <!-- check: the shader file scenarios are marked @ljos-only -->

Write the shader in WGSL. Its own uniform struct, textures and samplers are in `@group(1)`. Every shader is also given `ljos.matrix`, `ljos.opacity` and `ljos.size` in `@group(0)`, which you use without declaring them. `@fragment fn fragment` draws each pixel. An optional `@vertex fn vertex` bends the item's grid. A GLSL 440 file written as Qt writes it (`X.frag`, with `qt_Matrix` and `qt_Opacity`) is taken as it is.

```wgsl file=ripple.wgsl group=ripple
struct Params {
    time: f32,
    tintColor: vec4f,
}
@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var source_sampler: sampler;

@fragment fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
    let wave = vec2f(sin(uv.y * 20.0 + params.time) * 0.01, 0.0);
    return textureSample(source, source_sampler, uv + wave) * params.tintColor * ljos.opacity;
}
```

```ljos group=ripple
import Ljos.Ui
import "ripple.wgsl" as Ripple

Item {
    width: 200; height: 120
    Rectangle { id: card; width: 200; height: 120; fill: palette.highlight }
    Capture { id: picture; item: card; hideItem: true }
    Ripple {
        id: fx
        anchors.fill: card
        source: picture
        tintColor: "white"
        time: 1.5
    }
    // The page shows the card itself where the shader did not compile.
    Rectangle { anchors.fill: card; fill: palette.highlight; visible: fx.state.status === "failed" }
}
```

- **`state`** says whether the shader compiled: `{status: "compiling"}`, `{status: "ready"}` or `{status: "failed", log}`, where `log` says why. A shader that does not compile draws nothing, so read `state` to show something else in its place. <!-- check: a shader that does not compile says why, marked @ljos-only -->
- **`grid`** cuts the item's rectangle into cells for a vertex stage that bends it: `grid: size(4, 2)` (`size` from `Ljos.Core`).
- **`blending`** (on by default) draws the shader's premultiplied output over what is below. **`cullMode`** (`"back"` or `"front"`) hides the faces of a grid the vertex stage turns that way.
- **`Capture`** is the picture of `item`, cropped by `area` and sized by `size`. `hideItem: true` hides the item itself. `live: false` keeps the first picture until you call `capture()`. `wrap: "repeat"` repeats it past its edges, and `mipmap: true` gives it mipmaps.

Both the GL and the wgpu painters draw shader items. `ljos shaders <dir>` writes `ripple.wgsl.ljsh` beside each shader with its stages compiled, and a pack built with `ljos::build` carries the compiled form of each shader it carries. A program built without the `shader-compile` feature (a shaken build leaves it off) reads only these `.ljsh` files and links no shader compiler. <!-- check: the wgpu painter scenario is marked @desktop -->

`ljos migrate` lowers Qt's `ShaderEffect` to a `ShaderItem` of the source its `.qsb` was made of, and `ShaderEffectSource` to `Capture`.

## ShaderEffect, ShaderEffectSource and particles

`ShaderEffect` runs custom vertex and fragment shaders named by URL (`vertexShader`, `fragmentShader`). Any property you declare on the `ShaderEffect` becomes a uniform of the same name, and sampler properties accept an `Image`, a `Canvas`, a `ShaderEffectSource` or an `Item` with `layer.enabled: true`.

Watch how shader files are loaded in Ljós:
- Ljós does not read compiled `.qsb` shader containers. When you set a shader URL ending in `X.frag.qsb`, Ljós looks for `X.frag.ljsh` or compiles the GLSL 440 source file `X.frag` beside it. If neither exists, or if the shader fails to compile, `status` reports an error and `log` explains why. <!-- check: shader compilation and ShaderEffect pixel output are marked @ljos-only -->

`ShaderEffectSource` captures `sourceItem` into a texture ( optionally cropped by `sourceRect` and sized by `textureSize`) and draws it stretched across itself. Even an invisible `sourceItem` appears in the captured texture; set `hideSource: true` when you want to hide the original item while showing the capture. By default `live: true` updates the capture whenever `sourceItem` changes; with `live: false`, the first capture is kept until you call `scheduleUpdate()`. <!-- check: GL-style sampling orientation, mirroring and mipmaps on ShaderEffectSource are marked @ljos-only -->

Import `Ljos.Particles` (Qt's `QtQuick.Particles`, under the same names) to use `ParticleSystem` (`running`, `paused`, `empty`, `start()`, `stop()`), `Emitter` and `ImageParticle` (plus directions and affectors `AngleDirection`, `PointDirection`, `TargetDirection`, `Wander`, `Age`, `EllipseShape`, `MaskShape`). A paused system or disabled `Emitter` emits no continuous particles, though calling burst on a disabled emitter still emits particles that age and die. `ImageParticle` draws particles directly without creating per-particle items, and Ljós seeds its particle random number generator deterministically so runs are repeatable. <!-- check: particle draw order over the emitter and painter colour multiplication are marked @ljos-only -->

## Limits and edge cases

- `ShaderEffect` does not read the compiled `.qsb` container; for `X.frag.qsb`, provide `X.frag.ljsh` or a GLSL 440 `X.frag` file beside it.
- A shader item on the wgpu painter keeps no picture of a `Capture` between frames and makes no mipmaps; the GL painter does both.
- A shader item embedded in another egui program, and the reference renderer that `ljos render` and snapshots use, draw shader items as nothing.
- There is no attached `GraphicsInfo`: a shader is translated for the painter that draws it, so a file has no graphics API or shader type to ask for.
- Calling `putImageData` on a `Canvas` 2D context replaces existing pixels instead of compositing with them.
- `ParticleSystem` uses a fixed random seed so particle runs repeat deterministically.

## See also

- [Visual items, rectangles and images](./items.md)
- [Animations, transitions and reduced motion](./animation.md)
- [Offscreen items, virtualisation and cost](./offscreen-and-cost.md)
