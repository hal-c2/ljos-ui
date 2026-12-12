# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/1259 (Design: ShaderEffect in Ljós's API, alternative C)
#   docs/DIALECT.md §4.14
#   https://doc.qt.io/qt-6/qml-qtquick-shadereffect.html
#   https://doc.qt.io/qt-6/qml-qtquick-shadereffectsource.html
# `Ljos.Ui` is Ljós's own module, so nothing here runs on Qt. Qt Quick's ShaderEffect,
# ShaderEffectSource and GridMesh stay QtQuick's as they are (features/items/shader-effect.feature).
# A `.ljsh` file (FORMAT 2) carries each stage as WGSL as well as GLSL, so the GL painter draws a
# WGSL file through the GLSL naga makes of it and the wgpu painter draws the WGSL itself.

@ljos-only
Feature: A shader file is a type of Ljós's API
  A file imports a shader as it imports a directory of types, and names
  it (`import "ripple.wgsl" as Ripple`): `Ripple { }` is then an item
  drawn with that shader. Its uniforms are its properties, typed as the
  shader declares them, so the check knows a misspelt one and a value of
  the wrong type; a texture the shader samples is a property any item is
  given to. Its `state` says whether the shader compiled, and why it did
  not, so a page can show something else in its place. A `Capture` is
  the picture of an item a shader reads, and `grid` cuts the item's
  rectangle for a vertex shader that bends it. WGSL is the shader
  language; Qt's GLSL 440 is taken as it is.

  Background:
    Given the file "tint.frag":
      """
      #version 440
      layout(location = 0) in vec2 qt_TexCoord0;
      layout(location = 0) out vec4 fragColor;
      layout(std140, binding = 0) uniform buf {
          mat4 qt_Matrix;
          float qt_Opacity;
          vec4 tintColor;
          float amount;
      };
      void main() { fragColor = tintColor * amount * qt_Opacity; }
      """
    And the file "broken.frag":
      """
      #version 440
      layout(location = 0) out vec4 fragColor;
      void main() { fragColor = nothing; }
      """
    And the file "ripple.wgsl":
      """
      struct Params {
          time: f32,
          tintColor: vec4f,
          count: i32,
      }
      @group(1) @binding(0) var<uniform> params: Params;
      @group(1) @binding(1) var source: texture_2d<f32>;
      @group(1) @binding(2) var source_sampler: sampler;

      @fragment fn fragment(@location(0) uv: vec2f) -> @location(0) vec4f {
          let c = textureSample(source, source_sampler, uv);
          return c * params.tintColor * params.time * f32(params.count) * ljos.opacity;
      }
      """

  Rule: A shader file is an item whose properties are its uniforms

    Scenario: A shader takes its uniforms from its properties and says it is ready
      Given the QML:
        """ljos
        import Ljos.Ui
        import "tint.frag" as Tint
        Tint {
          objectName: "fx"
          width: 40; height: 40
          tintColor: "red"
          amount: 0.5
          readonly property bool ready: state.status === "ready"
        }
        """
      When 50 milliseconds pass
      Then the property "ready" of "fx" is true
      And the property "amount" of "fx" is 0.5
      And the log has no warnings

    # The type is a component a folder below the shader, which says `../` from there:
    # read from the file using it, the shader would be looked for a folder too high.
    Scenario: A program run from its files finds the shader its type names
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "tint.frag" as Tint
        Rectangle {
          width: 60; height: 60
          Tint { width: 40; height: 40; tintColor: "red"; amount: 1 }
        }
        """
      When the author runs "ljos render . --entry Main.ljos --out shot.png --settle 300"
      Then the command exits with status 0
      And the command's output does not mention "Failed to find shader"

    Scenario: A shader that does not compile says why, and the page shows another item
      Given the QML:
        """ljos
        import Ljos.Ui
        import "broken.frag" as Broken
        Item {
          width: 40; height: 40
          Broken {
            id: fx
            objectName: "fx"
            anchors.fill: parent
            readonly property bool told: state.status === "failed" && state.log !== ""
          }
          Rectangle {
            objectName: "fallback"
            anchors.fill: parent
            fill: "gray"
            visible: fx.state.status === "failed"
          }
        }
        """
      When 50 milliseconds pass
      Then the property "visible" of "fallback" is true
      And the property "told" of "fx" is true

    Scenario: A WGSL shader compiles and says it is ready
      Given the QML:
        """ljos
        import Ljos.Ui
        import "ripple.wgsl" as Ripple
        Ripple {
          objectName: "fx"
          width: 40; height: 40
          time: 1
          readonly property bool ready: state.status === "ready"
        }
        """
      When 50 milliseconds pass
      Then the property "ready" of "fx" is true

    Scenario: A WGSL shader that does not compile says why
      Given the file "wrong.wgsl":
        """
        @fragment fn fragment() -> @location(0) vec4f { return nothing; }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        ShaderItem {
          objectName: "fx"
          width: 40; height: 40
          shader: "wrong.wgsl"
          readonly property bool told: state.status === "failed" && state.log.includes("nothing")
        }
        """
      When 50 milliseconds pass
      Then the property "told" of "fx" is true

    Scenario: A capture and a grid are made
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import "tint.frag" as Tint
        Item {
          width: 100; height: 100
          Rectangle { id: card; width: 40; height: 40; fill: "red" }
          Capture { objectName: "picture"; item: card; hideItem: true; wrap: "repeat" }
          Tint {
            objectName: "fx"
            width: 40; height: 40
            grid: size(4, 2)
            readonly property real columns: grid.width
          }
        }
        """
      Then the property "hideItem" of "picture" is true
      And the property "wrap" of "picture" is "repeat"
      And the property "columns" of "fx" is 4

  @headless
  Rule: The check knows a shader file's uniforms

    Scenario: A file of shader items has nothing for the check to report
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "ripple.wgsl" as Ripple
        import "tint.frag" as Tint
        Item {
          width: 100; height: 100
          Rectangle { id: card; width: 40; height: 40 }
          Capture { id: picture; item: card; hideItem: true; live: false }
          Ripple {
            id: fx
            width: 40; height: 40
            time: 0.5
            count: 3
            tintColor: "red"
            source: picture
          }
          Tint { width: 40; height: 40; tintColor: "blue"; amount: 1 }
          readonly property bool failed: fx.state.status === "failed"
          Rectangle { anchors.fill: fx; visible: failed }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A misspelt uniform is reported with the one it may be
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import "ripple.wgsl" as Ripple
        Ripple {
          tme: 0.5
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:11: warning: `tme` is not a property of `Ripple`; did you mean `time`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

  @headless
  Rule: `ljos shaders` compiles a WGSL file for a build without naga

    Scenario: A WGSL file's stages are written beside it, once
      When the author runs "ljos shaders ripple.wgsl"
      And the author runs "ljos shaders ripple.wgsl"
      Then the command prints:
        """
        1 shaders, 0 compiled
        """
      And the JSON file "ripple.wgsl.ljsh" has "/format" equal to 2
      And the JSON file "ripple.wgsl.ljsh" has "/stages/0/stage" equal to "Fragment"

  @headless
  Rule: Qt's ShaderEffect is migrated to a ShaderItem of its shader's source

    Scenario: A ShaderEffect lowered draws what Qt's draws
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 60; height: 60
          ShaderEffect {
            width: 40; height: 40
            property color tintColor: "#336699"
            property real amount: 1
            fragmentShader: "tint.frag.qsb"
          }
        }
        """
      When the author runs "ljos render . --out kept.png --settle 0 --compat keep"
      And the author runs "ljos render . --out lowered.png --settle 0 --compat lower"
      Then the pictures "kept.png" and "lowered.png" have the same pixels

    Scenario: What a ShaderItem says otherwise keeps the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          ShaderEffect {
            fragmentShader: "tint.frag.qsb"
            mesh: GridMesh { resolution: Qt.size(4, 2) }
          }
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:5: a `ShaderEffect`'s `mesh` is not lowered to Ljos.Ui's `ShaderItem` yet
        1 files, 0 lowered, 1 kept
        """

  @desktop
  Rule: The wgpu painter draws a WGSL file itself, and Qt's GLSL through naga's WGSL

    Scenario: A WGSL file and a Qt GLSL file are drawn in a window drawn with wgpu
      Given the window is drawn with wgpu
      And the file "blue.wgsl":
        """
        @fragment fn fragment() -> @location(0) vec4f {
            return vec4f(0.0, 0.0, 1.0, 1.0) * ljos.opacity;
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import "blue.wgsl" as Blue
        import "tint.frag" as Tint
        Rectangle {
          width: 120; height: 60; fill: "#000080"
          Blue { x: 0; width: 40; height: 40 }
          Tint { x: 60; width: 40; height: 40; tintColor: "#00ff00"; amount: 1 }
        }
        """
      When 300 milliseconds pass
      Then the pixel at 20, 20 of the window is "#0000ff"
      And the pixel at 80, 20 of the window is "#00ff00"
      And the pixel at 110, 55 of the window is "#000080"
      And the log has no warning matching "a ShaderEffect's program is left out"

  @headless
  Rule: A test reads the shaders its files import, beside them or above the tests

    Scenario Outline: A test's shader item has the uniforms of the shader at "<path>"
      Given the file "tests/here.frag":
        """
        #version 440
        layout(location = 0) out vec4 fragColor;
        layout(std140, binding = 0) uniform buf {
            mat4 qt_Matrix;
            float qt_Opacity;
            float amount;
        };
        void main() { fragColor = vec4(amount) * qt_Opacity; }
        """
      And the file "tests/tst_tint.ljos":
        """ljos
        import Ljos.Ui
        import QtTest
        import "<path>" as Tint
        Item {
          width: 40; height: 40
          Tint { id: fx; width: 40; height: 40; amount: 0.5 }
          TestCase {
            name: "Tint"
            function test_amount() { compare(fx.amount, 0.5) }
          }
        }
        """
      When the tests in "tests" are run
      Then the test report has the lines:
        """
        PASS   : Tint::test_amount()
        """
      And the test run exits with status 0

      Examples:
        | path         |
        | here.frag    |
        | ../tint.frag |
