# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-item.html (layer.* properties)
#   https://doc.qt.io/qt-6/qtquick-visualcanvas-scenegraph-renderer.html
# Verified on Qt 6.11.2 (qml6, offscreen) for the properties. Qt's
# software scene graph draws no ShaderEffect, so what one samples of an
# item with a layer is pinned on Ljós only, as qml6 on GL (xcb in the
# off-screen desktop) drew it: the item's picture, and nothing for an
# item without a layer.
#
# Ljós takes the picture of a layer an effect samples. Qt also draws the
# item through that picture, so a layer that is not live or is taken at
# a smaller textureSize shows on the item itself; Ljós does not yet, and
# `layer.effect` is kept and not drawn: the item draws itself.

Feature: Item layer
  An item's layer turns it into a texture: a ShaderEffect that names the
  item samples the picture of it and its children, as it samples a
  ShaderEffectSource's.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Rectangle {
        id: root; objectName: "root"
        width: 200; height: 100; color: "#000000"
        Item {
          id: src; objectName: "src"; width: 30; height: 30
          Rectangle { objectName: "a"; width: 10; height: 30; color: "#ff0000" }
          Rectangle { x: 10; width: 10; height: 30; color: "#00ff00" }
          Rectangle { x: 20; width: 10; height: 30; color: "#0000ff" }
        }
        ShaderEffect { x: 100; width: 60; height: 30; property var source: src }
        QtObject {
          id: probe; objectName: "probe"
          property bool enabled: src.layer.enabled; property bool smooth: src.layer.smooth
          property bool mipmap: src.layer.mipmap; property int wrapMode: src.layer.wrapMode
          property int textureMirroring: src.layer.textureMirroring
          property string samplerName: src.layer.samplerName
          property int format: src.layer.format; property int samples: src.layer.samples
          property bool live: src.layer.live
          property bool noEffect: src.layer.effect === null
          property real textureWidth: src.layer.textureSize.width
          property real rectWidth: src.layer.sourceRect.width
        }
      }
      """

  @qt-parity
  Rule: Properties

    Scenario Outline: Defaults
      Then the property "<property>" of "probe" is <value>

      Examples:
        | property         | value    |
        | enabled          | false    |
        | smooth           | false    |
        | mipmap           | false    |
        | wrapMode         | 0        |
        | textureMirroring | 2        |
        | samplerName      | "source" |
        | format           | 1        |
        | samples          | 0        |
        | live             | true     |
        | noEffect         | true     |
        | textureWidth     | -1       |
        | rectWidth        | 0        |

    Scenario: A layer is set in the item's own declaration
      Given the QML:
        """qml
        import QtQuick
        Item {
          Rectangle {
            id: r; width: 10; height: 10
            layer.enabled: true; layer.smooth: true; layer.samplerName: "tex"
          }
          QtObject {
            objectName: "q"
            property bool enabled: r.layer.enabled
            property bool smooth: r.layer.smooth
            property string samplerName: r.layer.samplerName
          }
        }
        """
      Then the property "enabled" of "q" is true
      And the property "smooth" of "q" is true
      And the property "samplerName" of "q" is "tex"

  @ljos-only
  Rule: What a ShaderEffect samples, as on GL

    Scenario: An item without a layer gives nothing to sample
      Then the pixel at 105, 15 of the window is "#000000"
      And the pixel at 5, 15 of the window is "#ff0000"

    Scenario: An item with a layer is sampled as its picture
      When the property "layer.enabled" of "src" is set to true
      Then the pixel at 105, 15 of the window is "#ff0000"
      And the pixel at 130, 15 of the window is "#00ff00"
      And the pixel at 155, 15 of the window is "#0000ff"
      And the pixel at 5, 15 of the window is "#ff0000"

    Scenario: The picture follows the item
      When the property "layer.enabled" of "src" is set to true
      And the property "color" of "a" is set to "#ffffff"
      Then the pixel at 105, 15 of the window is "#ffffff"

    Scenario: The layer's sourceRect is the part that is sampled
      When the property "layer.enabled" of "src" is set to true
      And the property "layer.sourceRect" of "src" is bound to "Qt.rect(10, 0, 20, 30)"
      Then the pixel at 105, 15 of the window is "#00ff00"
      And the pixel at 155, 15 of the window is "#0000ff"

    Scenario: A layer that is not live keeps the first picture it took
      When the property "layer.enabled" of "src" is set to true
      And the property "layer.live" of "src" is set to false
      And 50 milliseconds pass
      And the property "color" of "a" is set to "#ffffff"
      Then the pixel at 105, 15 of the window is "#ff0000"

    # Its first picture is the one its first frame shows, though nothing
    # draws the item until something samples it.
    Scenario: A layer that is not live keeps the first picture of an item that is not shown
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Item {
            id: src; width: 30; height: 30; visible: false
            layer.enabled: true; layer.live: false
            Rectangle { objectName: "a"; width: 10; height: 30; color: "#ff0000" }
            Rectangle { x: 10; width: 20; height: 30; color: "#00ff00" }
          }
          ShaderEffect { x: 100; width: 60; height: 30; property var source: src }
        }
        """
      When 50 milliseconds pass
      And the property "color" of "a" is set to "#ffffff"
      Then the pixel at 105, 15 of the window is "#ff0000"
      And the pixel at 150, 15 of the window is "#00ff00"

    # Measured against qml6 6.11: the first time a layer is shown it has
    # every picture in it, however they are declared and nested, and nothing
    # that comes later gets into one that is not live.
    Scenario Outline: A layer that is not live has the pictures in it from the start, <what>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Effects
        import QtQuick.Shapes
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle {
            id: outer; width: 40; height: 30; color: "#205030"; visible: false
            layer.enabled: true; layer.live: false
            <in it>
          }
          Item { id: lit; width: 30; height: 20; visible: false; Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { width: 30; height: 20 } } } }
          Item { id: twice; width: 30; height: 20; visible: false; MultiEffect { width: 30; height: 20; source: lit } }
          Rectangle { id: middle; width: 30; height: 20; color: "#805030"; visible: false; layer.enabled: true; layer.live: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { width: 30; height: 20 } } } }
          Rectangle { id: inner; objectName: "inner"; width: 20; height: 20; color: "#3060e0"; visible: false; layer.enabled: true; Rectangle { objectName: "spot"; width: 10; height: 20; color: "#f0c020" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 2, 2 of the window is "#205030"
      And the pixel at 8, 15 of the window is "#f0c020"
      And the pixel at 18, 15 of the window is "#3060e0"
      When the property "color" of "spot" is set to "#ffffff"
      And 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"

      Examples:
        | what                            | in it                                                                                                                            |
        | another layer's                 | Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }  |
        | a layer's in a layer's          | Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: middle; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } } |
        | an effect's of another layer's  | MultiEffect { x: 5; y: 5; width: 30; height: 20; source: lit }                                                                   |
        | an effect's of another effect's | MultiEffect { x: 5; y: 5; width: 30; height: 20; source: twice }                                                                 |

    Scenario: A layer that is live has a change of the picture two layers down at once
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle {
            id: outer; width: 40; height: 30; color: "#205030"; visible: false; layer.enabled: true
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: middle; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }
          }
          Rectangle { id: middle; width: 30; height: 20; color: "#805030"; visible: false; layer.enabled: true
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { width: 30; height: 20 } } } }
          Rectangle { id: inner; objectName: "inner"; width: 20; height: 20; color: "#3060e0"; visible: false; layer.enabled: true; Rectangle { objectName: "spot"; width: 10; height: 20; color: "#f0c020" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"
      When the property "color" of "spot" is set to "#ffffff"
      Then the pixel at 8, 15 of the window is "#ffffff"

    # Each effect is of the one before it, and only the layer shows the
    # last of them.
    Scenario Outline: A layer that is not live has an effect <n> effects deep in it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Effects
        import QtQuick.Shapes
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle { id: e0; objectName: "first"; width: 30; height: 30; color: "#f0c020"; visible: false; Item {} }
          MultiEffect { id: e1; width: 30; height: 30; visible: false; source: e0 }
          MultiEffect { id: e2; width: 30; height: 30; visible: false; source: e1 }
          MultiEffect { id: e3; width: 30; height: 30; visible: false; source: e2 }
          MultiEffect { id: e4; width: 30; height: 30; visible: false; source: e3 }
          MultiEffect { id: e5; width: 30; height: 30; visible: false; source: e4 }
          MultiEffect { id: e6; width: 30; height: 30; visible: false; source: e5 }
          Rectangle {
            id: outer; width: 40; height: 30; color: "#205030"; visible: false
            layer.enabled: true; layer.live: false
            MultiEffect { width: 30; height: 30; source: e<n> }
          }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 40; height: 30 } } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 38, 15 of the window is "#205030"
      And the pixel at 8, 15 of the window is "#f0c020"
      When the property "color" of "first" is set to "#ffffff"
      And 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"

      Examples:
        | n |
        | 1 |
        | 2 |
        | 4 |
        | 6 |

    # Without the other layer's picture the mask would cover all of the
    # effect, not its left half.
    Scenario: A layer that is not live has an effect in it masked by another layer's picture
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Effects
        import QtQuick.Shapes
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle {
            id: outer; width: 40; height: 30; color: "#205030"; visible: false
            layer.enabled: true; layer.live: false
            MultiEffect { x: 5; y: 5; width: 30; height: 20; source: pic; maskEnabled: true; maskSource: hole }
          }
          Rectangle { id: pic; width: 30; height: 20; color: "white"; visible: false; layer.enabled: true }
          Item {
            id: hole; width: 30; height: 20; visible: false; layer.enabled: true
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: half; PathRectangle { width: 30; height: 20 } } }
          }
          Item { id: half; width: 30; height: 20; visible: false; layer.enabled: true; Rectangle { width: 15; height: 20; color: "white" } }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#ffffff"
      And the pixel at 28, 15 of the window is "#205030"

    Scenario: A ShaderEffectSource that is not live has the layer's picture in its source
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle {
            id: held; width: 40; height: 30; color: "#205030"; visible: false
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }
          }
          ShaderEffectSource { width: 40; height: 30; sourceItem: held; live: false }
          Rectangle { id: inner; objectName: "inner"; width: 20; height: 20; color: "#3060e0"; visible: false; layer.enabled: true; Rectangle { objectName: "spot"; width: 10; height: 20; color: "#f0c020" } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 2, 2 of the window is "#205030"
      And the pixel at 8, 15 of the window is "#f0c020"
      And the pixel at 18, 15 of the window is "#3060e0"
      When the property "color" of "spot" is set to "#ffffff"
      And 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"

    Scenario: A ShaderEffectSource that is not live shows an item that is hidden
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100; color: "#000000"
          Rectangle {
            id: held; width: 40; height: 30; color: "#205030"; visible: false
            Rectangle { objectName: "spot"; x: 5; y: 5; width: 10; height: 20; color: "#f0c020" }
          }
          ShaderEffectSource { width: 40; height: 30; sourceItem: held; live: false }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 2, 2 of the window is "#205030"
      And the pixel at 8, 15 of the window is "#f0c020"
      When the property "color" of "spot" is set to "#ffffff"
      And 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#f0c020"

    Scenario Outline: A layer that is <how> has the layers in it six deep
      Given the QML:
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100; color: "#000000"
          component Around: Rectangle {
            id: around
            required property Item inner
            width: 40; height: 30; color: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            ShaderEffect { x: 10; width: 30; height: 30; property var source: around.inner }
          }
          Rectangle {
            id: l0; width: 40; height: 30; color: "#3060e0"; visible: false
            layer.enabled: true; layer.live: <live>
          }
          Around { id: l1; inner: l0 }
          Around { id: l2; inner: l1 }
          Around { id: l3; inner: l2 }
          Around { id: l4; inner: l3 }
          Around { id: l5; inner: l4 }
          ShaderEffect { width: 40; height: 30; property var source: l5 }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 5, 15 of the window is "#205030"
      And the pixel at 38, 15 of the window is "#3060e0"

      Examples:
        | how      | live  |
        | live     | true  |
        | not live | false |

    Scenario Outline: A layer that is not live stays without the picture of a layer enabled <when>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Shapes
        Rectangle {
          objectName: "page"
          id: root; width: 200; height: 100; color: "#000000"
          property bool on: false
          Rectangle {
            id: outer; width: 40; height: 30; color: "#205030"; visible: false
            layer.enabled: true; layer.live: <live>
            Shape { ShapePath { strokeWidth: -1; fillColor: "red"; fillItem: inner; PathRectangle { x: 5; y: 5; width: 30; height: 20 } } }
          }
          Rectangle { id: inner; width: 20; height: 20; color: "#3060e0"; visible: false; layer.enabled: root.on }
          Shape { ShapePath { strokeWidth: -1; fillColor: "magenta"; fillItem: outer; PathRectangle { width: 80; height: 60 } } }
        }
        """
      When 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#ff0000"
      When the property "on" of "page" is set to true
      And 50 milliseconds pass
      Then the pixel at 8, 15 of the window is "#ff0000"
      And the pixel at 2, 2 of the window is "#205030"

      Examples:
        | when                   | live     |
        | later                  | false    |
        | as it stops being live | !root.on |
