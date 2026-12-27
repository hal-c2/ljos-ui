# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-fontloader.html
#   https://doc.qt.io/qt-6/qml-qtquick-textmetrics.html
#   https://doc.qt.io/qt-6/qml-qtquick-fontmetrics.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# U+F8F0 is 600 units of 1000 wide in Ljos Letter Test (features/text/fonts),
# and no installed font has it, so its width says whether that font is there.

@api-QtQuick.FontLoader.source
Feature: A font that arrives after the text that names it
  A text may name a family before a FontLoader has brought it. It is set in another font
  until then, and in its own as soon as that is there, whatever else happens in the window.

  Background:
    Given the font file "LjosLetterTest-Regular.ttf"
    And the QML:
      """qml
      import QtQuick
      import QtQuick.Controls.Basic
      Item {
        id: r; objectName: "r"; width: 400; height: 300
        readonly property string g: "\uf8f0\uf8f0\uf8f0"
        property font f: Qt.font({ family: "Ljos Letter Test", pixelSize: 40 })
        function load() { loader.source = "LjosLetterTest-Regular.ttf" }
        function loadByTimer() { timer.start() }
        Timer { id: timer; interval: 20; onTriggered: r.load() }
        FontLoader { id: loader; objectName: "loader" }
        Text { objectName: "plain"; text: r.g; font: r.f }
        Text { objectName: "hidden"; visible: false; text: r.g; font: r.f }
        Text { objectName: "styled"; textFormat: Text.StyledText; text: r.g; font: r.f }
        Text { objectName: "rich"; textFormat: Text.RichText; text: r.g; font: r.f }
        TextInput { objectName: "input"; text: r.g; font: r.f }
        TextEdit { objectName: "edit"; text: r.g; font: r.f }
        Button { objectName: "button"; padding: 0; text: r.g; font: r.f }
        Row { Text { text: r.g; font: r.f } Item { objectName: "after"; width: 5; height: 5 } }
        TextMetrics { id: tm; objectName: "metrics"; text: r.g; font: r.f; elideWidth: 80 }
        FontMetrics { id: fm; objectName: "numbers"; font: r.f }
        Item { objectName: "bound"; width: tm.advanceWidth; height: fm.height }
      }
      """
    When 100 milliseconds pass

  @qt-parity @api-QtQuick.TextMetrics.advanceWidth @api-QtQuick.FontMetrics.height
  Scenario Outline: The metrics' <property> once <by> has loaded the font
    Then the property "<property>" of "<object>" is not <value>
    When the method "<by>" of "r" is called
    And 200 milliseconds pass
    Then the property "status" of "loader" is 1
    And the property "<property>" of "<object>" is <value>

    Examples:
      | object  | property              | value     | by          |
      | metrics | advanceWidth          | 71.953125 | load        |
      | metrics | advanceWidth          | 71.953125 | loadByTimer |
      | metrics | width                 | 68        | loadByTimer |
      | numbers | height                | 40        | load        |
      | numbers | averageCharacterWidth | 24        | loadByTimer |

  @qt-parity
  Scenario Outline: What the metrics measured last is not kept for the font that arrived
    Then the property "<property>" of "metrics" is not <value>
    When the property "text" of "metrics" is set to "\uf8f0"
    And the method "load" of "r" is called
    Then the property "<property>" of "metrics" is <value>

    Examples:
      | property     | value     |
      | advanceWidth | 23.984375 |

  @qt-parity
  Scenario: A text is set in the font that was loaded before the frame
    Then the property "implicitWidth" of "plain" is not 71.953125
    When the method "load" of "r" is called
    And 200 milliseconds pass
    Then the property "implicitWidth" of "plain" is 71.953125

  Rule: What shows the text follows by itself
    # Qt lays a text out in the font that arrived only once something else
    # has it laid out again: one in a window at rest stays in the font it
    # was in, for good if nothing else changes, and a TextEdit even then.
    # A text shown in a font that is not the one it names is what
    # FontLoader is there to end, so Ljós lays them all out.
    @qt-diverges
    Scenario Outline: The <property> of "<object>" once <by> has loaded the font
      Then the property "<property>" of "<object>" is not <value>
      When the method "<by>" of "r" is called
      And 200 milliseconds pass
      Then the property "<property>" of "<object>" is <value>

      Examples:
        | object | property             | value     | by          |
        | plain  | implicitWidth        | 71.953125 | loadByTimer |
        | hidden | implicitWidth        | 71.953125 | loadByTimer |
        | styled | implicitWidth        | 71.953125 | loadByTimer |
        | rich   | implicitWidth        | 71.953125 | loadByTimer |
        | input  | implicitWidth        | 72        | loadByTimer |
        | edit   | implicitWidth        | 71.953125 | load        |
        | edit   | implicitWidth        | 71.953125 | loadByTimer |
        | button | implicitContentWidth | 71.953125 | loadByTimer |
        | after  | x                    | 71.953125 | loadByTimer |

  Rule: What is bound to the metrics follows them
    # In Qt the metrics answer with the new numbers and tell nobody, so a
    # size bound to them keeps the old ones.
    @qt-diverges
    Scenario Outline: The <property> bound to the metrics once <by> has loaded the font
      Then the property "<property>" of "bound" is not <value>
      When the method "<by>" of "r" is called
      And 200 milliseconds pass
      Then the property "<property>" of "bound" is <value>

      Examples:
        | property | value     | by          |
        | width    | 71.953125 | load        |
        | width    | 71.953125 | loadByTimer |
        | height   | 40        | loadByTimer |
