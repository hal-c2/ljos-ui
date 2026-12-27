# Sources:
#   https://doc.qt.io/qt-6/qtqml-typesystem-objecttypes.html
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#rebound-prop
#   https://doc.qt.io/qt-6/qml-qtquick-shapes-shapepath.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A property that holds one type of object refuses another
  A property that holds an Item, a Transition, an Animation or a gradient says so. Another
  object is refused with an error that names both, and the property keeps what it had.

  Scenario Outline: A plain object is refused by <property>
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Effects
      import QtQuick.Shapes
      Item {
        id: root; objectName: "root"; width: 200; height: 200
        property string seen: ""
        QtObject { id: plain }
        Item { id: nav; Item { id: child } }
        Column { id: col } ListView { id: list } Flickable { id: flick } Flipable { id: flip }
        TapHandler { id: tap } DragHandler { id: drag } WheelHandler { id: wheel }
        MouseArea { id: area } PinchArea { id: pinch }
        MultiEffect { id: effect } RectangularShadow { id: shadow } ShaderEffectSource { id: source }
        AnimationController { id: control } OpacityAnimator { id: fade } ParentAnimation { id: move }
        Shape { ShapePath { id: path } }
        function put(at, name) {
          const object = ({ child, tap, drag, wheel, flip, effect, shadow, source, fade, move, path, col, list, flick, control,
            dragged: area.drag, pinched: pinch.pinch, keys: nav.KeyNavigation, spoken: nav.Accessible })[at], had = object[name]
          try { object[name] = plain; seen = "taken" }
          catch (e) { seen = /^Cannot assign \S+ to \S+$/.test(e.message) + " " + (object[name] === had) }
        }
      }
      """
    When the method "put" of "root" is called with "<object>", "<name>"
    Then the property "seen" of "root" is "true true"

    Examples: It holds an Item
      | property                      | object  | name       |
      | Item.parent                   | child   | parent     |
      | TapHandler.target             | tap     | target     |
      | DragHandler.target            | drag    | target     |
      | WheelHandler.target           | wheel   | target     |
      | MouseArea.drag.target         | dragged | target     |
      | PinchArea.pinch.target        | pinched | target     |
      | Flipable.front                | flip    | front      |
      | MultiEffect.source            | effect  | source     |
      | MultiEffect.maskSource        | effect  | maskSource |
      | RectangularShadow.material    | shadow  | material   |
      | ShaderEffectSource.sourceItem | source  | sourceItem |
      | KeyNavigation.tab             | keys    | tab        |
      | Accessible.labelledBy         | spoken  | labelledBy |
      | Animator.target               | fade    | target     |
      | ParentAnimation.newParent     | move    | newParent  |
      | ShapePath.fillItem            | path    | fillItem   |

    Examples: It holds a Transition, an Animation or a gradient
      | property                      | object  | name         |
      | Column.add                    | col     | add          |
      | ListView.displaced            | list    | displaced    |
      | Flickable.rebound             | flick   | rebound      |
      | AnimationController.animation | control | animation    |
      | ShapePath.fillGradient        | path    | fillGradient |
