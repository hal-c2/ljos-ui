# Sources:
#   docs/DIALECT.md §4.14 (every Qt construct, and where it goes)
#   https://doc.qt.io/qt-6/qml-qtquick-safearea.html
#   https://doc.qt.io/qt-6/qml-qtquick-controls-treeviewdelegate.html
#   https://doc.qt.io/qt-6/qml-qtquick3d-assetutils-runtimeloader.html
#   https://github.com/hal-c2/ljos-ui/issues/1377
#   https://github.com/hal-c2/ljos-ui/issues/1378
#   https://github.com/hal-c2/ljos-ui/issues/1379
#   https://github.com/hal-c2/ljos-ui/issues/1380
#   https://github.com/hal-c2/ljos-ui/issues/1640
#   https://github.com/hal-c2/ljos-ui/issues/1688
#   https://doc.qt.io/qt-6/qml-qtquick-animationcontroller.html
#   https://doc.qt.io/qt-6/qml-qtqml-workerscript-workerscript.html
#   https://doc.qt.io/qt-6/qml-qtquick-animator.html
#   https://doc.qt.io/qt-6/qml-qtquick-uniformanimator.html
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with.

@ljos-only @headless
Feature: `ljos migrate` lowers what Ljós's modules have, around the files it keeps
  A file that uses a type Ljós's modules have under Qt's name is lowered,
  and a file kept for a reason of its own keeps only the files it binds
  Qt's names on, so one root that is ported by hand does not hold the
  whole project back.

  Rule: A kept file keeps only the files it binds a renamed name on

    Scenario: A kept root lowers the files it only places, and keeps the one it colours
      Given the file "Badge.qml":
        """qml
        import QtQuick
        Rectangle { width: 40; height: 20; radius: 4 }
        """
      And the file "Swatch.qml":
        """qml
        import QtQuick
        Rectangle { width: 20; height: 20 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          width: 200; height: 100
          Badge { id: badge; x: 10; y: 10 }
          Swatch { x: 60; color: "red" }
          WorkerScript { source: "sum.mjs"; onMessage: (m) => badge.x = m.x }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Badge.qml"
      And the command's output mentions "kept ./Main.qml:6:3: `WorkerScript` has no name in Ljós's API: a `Worker` takes its place, whose module answers with what its `onMessage` returns, so the script is ported by hand"
      And the command's output mentions "kept ./Swatch.qml:1:1: `Main.qml` is left as it is and binds `color` on it, which Ljós's `Rectangle` calls `fill`"
      And the file "Badge.ljos" mentions "import Ljos.Ui"

    Scenario: The files a kept file makes from QML text are all kept with it
      Given the file "Badge.qml":
        """qml
        import QtQuick
        Rectangle { width: 40; height: 20 }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        Item {
          function copy(q) { return q.createQmlObject("import QtQuick; Item {}", this) }
          Badge { x: 10 }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./Badge.qml:1:1: it is used by `Main.qml`, which is kept"

  Rule: Ljos.Ui has what Qt Quick says the same

    Scenario: A file that reads the safe area's margins is lowered
      Given the file "Bar.qml":
        """qml
        import QtQuick
        Rectangle {
          height: 40 + SafeArea.margins.bottom
          anchors.leftMargin: SafeArea.margins.left
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Bar.qml"
      And the file "Bar.ljos" mentions "height: 40 + SafeArea.margins.bottom"

    Scenario: A `Flipable` and a `BorderImage` are lowered as they are
      Given the file "Card.qml":
        """qml
        import QtQuick
        Flipable {
          width: 100; height: 60
          front: BorderImage { source: "front.png"; border.left: 4 }
          back: AnimatedImage { source: "back.gif" }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Card.qml"
      And the file "Card.ljos" mentions "front: BorderImage { source: \"front.png\"; border.left: 4 }"

    Scenario Outline: A file that moves an item with an animator is lowered with it as it is
      Given the file "Fade.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 100; height: 100
          <animator> { from: 0; to: 1; duration: 200 }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Fade.qml"
      And the file "Fade.ljos" mentions "import Ljos.Ui"
      And the file "Fade.ljos" mentions "<animator> { from: 0; to: 1; duration: 200 }"

      Examples:
        | animator                     |
        | OpacityAnimator on opacity   |
        | XAnimator on x               |
        | YAnimator on y               |
        | ScaleAnimator on scale       |
        | RotationAnimator on rotation |

    Scenario: A file that moves a shader's uniform with an animator is lowered with it as it is
      Given the file "Wave.qml":
        """qml
        import QtQuick
        ShaderEffect {
          width: 100; height: 100
          property real amount: 0
          fragmentShader: "wave.frag.qsb"
          UniformAnimator on amount { uniform: "amount"; from: 0; to: 1; duration: 200 }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Wave.qml"
      And the file "Wave.ljos" mentions "UniformAnimator on amount { uniform: \"amount\"; from: 0; to: 1; duration: 200 }"

    Scenario: A file that moves an animation by hand is lowered with its controller as it is
      Given the file "Pull.qml":
        """qml
        import QtQuick
        Rectangle {
          id: pull; width: 100; height: 40
          property real pulled: 0
          AnimationController {
            progress: pull.pulled
            animation: NumberAnimation { target: pull; property: "x"; from: 0; to: 80 }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Pull.qml"
      And the file "Pull.ljos" mentions "import Ljos.Ui"
      And the file "Pull.ljos" mentions "AnimationController {"
      And the file "Pull.ljos" mentions "progress: pull.pulled"

  Rule: A type with no name in Ljós's API says what to write instead

    Scenario Outline: A file that imports <module> is kept with the reason
      Given the file "Main.qml":
        """qml
        import QtQuick
        import <module>
        Item { }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./Main.qml:2:1: it imports `<module>`, which has no name in Ljós's API: <why>"

      Examples:
        | module                    | why                                              |
        | QtQml.WorkerScript        | a `Worker` takes its place                       |
        | QtQuick.Studio.Components | Qt Design Studio writes the files that import it |

    Scenario: A file that shows an item in two layouts is kept with the reason
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          LayoutItemProxy { }
        }
        """
      When the author runs "ljos migrate ."
      Then the command's output mentions "kept ./Main.qml:4:3: `LayoutItemProxy` has no name in Ljós's API: a `Box` whose `direction` is bound takes the place of the layouts it shows an item in"

  Rule: Ljos.Controls.Basic has every control the Basic style draws

    Scenario: A tree view's delegate is lowered
      Given the file "Tree.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        TreeView {
          delegate: TreeViewDelegate { }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Tree.qml"
      And the file "Tree.ljos" mentions "import Ljos.Controls.Basic"
      And the file "Tree.ljos" mentions "delegate: TreeViewDelegate { }"

    Scenario: A stack of pages, a drawer and a menu of actions are lowered
      Given the file "Shell.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          StackView { id: stack; initialItem: Item { } }
          Drawer { width: 200; height: 400 }
          Menu { Action { text: "Back"; onTriggered: stack.pop() } }
          Tumbler { model: 10 }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Shell.qml"
      And the file "Shell.ljos" mentions "import Ljos.Controls.Basic"

  Rule: Ljos.Scene3D has QtQuick3D.AssetUtils' loader

    Scenario: A runtime loader and its status are lowered to Ljos.Scene3D
      Given the file "Viewer.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.AssetUtils
        View3D {
          RuntimeLoader {
            id: loader
            source: "model.gltf"
          }
          property bool ready: loader.status === RuntimeLoader.Success
          property string why: loader.errorString
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output mentions "lowered ./Viewer.qml"
      And the file "Viewer.ljos" mentions "import Ljos.Scene3D"
      And the file "Viewer.ljos" mentions "loader.status === RuntimeLoader.Success"
