# Sources:
#   docs/DIALECT.md §4.14 (the items whose lowering is "none")
#   https://doc.qt.io/qt-6/qml-qtquick-shadereffect.html
#   https://doc.qt.io/qt-6/qml-qtquick-shadereffectsource.html
#   https://doc.qt.io/qt-6/qml-qtquick-gridmesh.html
# `Ljos.Ui` is Ljós's own module, so nothing here runs on Qt. The items are Qt Quick's as they
# are, under the same names: each Ljós file below is a Qt file with its import changed, and holds
# what features/items/shader-effect.feature and shader-effect-source.feature pin for it there.
# Qt's software scene graph leaves every ShaderEffect Uncompiled, so status and log are Ljós's
# there too (see that file's header for the check against qml6 on GL).

@ljos-only
Feature: The shader items Ljós's API has as Qt Quick has them
  A ShaderEffect draws its rectangle with a fragment shader, and a
  vertex shader if it has one. Its other properties are the shaders'
  uniforms, by name; an item that gives pixels is a texture. Its `status`
  says whether the shaders compiled and its `log` why they did not, so a
  page can show something else in its place. A ShaderEffectSource is a
  picture of an item, for a shader to read, and a GridMesh cuts the
  rectangle for a vertex shader that bends it. They say the one thing
  they are in Qt Quick, so Ljós's API has them under the same names, and
  a file written for Qt Quick that uses them is lowered with nothing
  changed for them.

  Background:
    Given the text file "tint.frag":
      """
      #version 440
      layout(location = 0) in vec2 qt_TexCoord0;
      layout(location = 0) out vec4 fragColor;
      layout(std140, binding = 0) uniform buf {
          mat4 qt_Matrix;
          float qt_Opacity;
          vec4 tint;
      };
      void main() { fragColor = tint * qt_Opacity; }
      """
    And the text file "broken.frag":
      """
      #version 440
      layout(location = 0) out vec4 fragColor;
      void main() { fragColor = nothing; }
      """

  Rule: A file in Ljós's API has them

    Scenario: A shader of Ljós's API takes its uniform from a property and says it compiled
      Given the QML:
        """ljos
        import Ljos.Ui
        ShaderEffect {
          objectName: "fx"
          width: 40; height: 40
          property color tint: "red"
          fragmentShader: "tint.frag"
          readonly property bool compiled: status === ShaderEffect.Compiled
        }
        """
      When 50 milliseconds pass
      Then the property "compiled" of "fx" is true
      And the property "log" of "fx" is ""
      And the log has no warnings

    Scenario: A shader of Ljós's API that does not compile says why, and the page shows another item
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          width: 40; height: 40
          ShaderEffect {
            id: fx
            objectName: "fx"
            anchors.fill: parent
            fragmentShader: "broken.frag"
          }
          Rectangle {
            objectName: "fallback"
            anchors.fill: parent
            fill: "gray"
            visible: fx.status === ShaderEffect.Error
          }
        }
        """
      When 50 milliseconds pass
      Then the property "visible" of "fallback" is true
      And the property "log" of "fx" is not ""

    Scenario: A source and a mesh of Ljós's API are made
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          width: 100; height: 100
          Rectangle { id: card; width: 40; height: 40; fill: "red" }
          ShaderEffectSource { objectName: "picture"; sourceItem: card; hideSource: true }
          ShaderEffect {
            objectName: "fx"
            width: 40; height: 40
            mesh: GridMesh { id: grid; resolution: size(4, 2) }
            readonly property real columns: grid.resolution.width
          }
        }
        """
      Then the property "hideSource" of "picture" is true
      And the property "columns" of "fx" is 4
      And the property "status" of "fx" is 0

  @headless
  Rule: The check and the migration know them

    Scenario: A file of them has nothing for the check to report
      Given the file "Wave.ljos":
        """ljos
        import Ljos.Ui
        Item {
          width: 100; height: 100
          Rectangle { id: card; width: 40; height: 40 }
          ShaderEffectSource { id: picture; sourceItem: card; hideSource: true; live: false }
          ShaderEffect {
            id: fx
            width: 40; height: 40
            property ShaderEffectSource source: picture
            property color tint: "red"
            mesh: GridMesh { }
            fragmentShader: "tint.frag"
          }
          readonly property bool failed: fx.status === ShaderEffect.Error
          readonly property string why: fx.log
          Rectangle { anchors.fill: fx; visible: failed }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Migrating lowers a file in Ljós's API that names Qt's ShaderEffect under a name
      Given the file "Wave.qml" without its indentation:
        """qml
        import Ljos.Ui
        import QtQuick as Q

        Item {
            Rectangle { }
            Q.ShaderEffect { }
        }
        """
      When the files are migrated and checked
      Then the check reports:
        """
        lowered Wave.qml (2 edits)
        renamed Wave.qml to Wave.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        1 files, 0 errors, 0 warnings
        """
      And the migrated file "Wave.ljos" is:
        """ljos
        import Ljos.Ui

        Item {
            Rectangle { }
            ShaderEffect { }
        }
        """
