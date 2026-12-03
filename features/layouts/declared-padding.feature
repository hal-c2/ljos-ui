# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html (property attributes)
#   https://doc.qt.io/qt-6/qml-qtquick-column.html
# Verified on Qt 6.11.2 (qml6, offscreen).
# A file that declares a property its type already has keeps the name for itself: the
# declaration hides the type's member from the file and from what uses it, and the type goes on
# reading its own. ljos-components' Input, Textarea and Select are Columns that declare
# `property real padding` for their field's text inset; the Column must not pad by it.

Feature: A declared padding is the file's, not the Column's
  A Column whose file declares `padding` of its own holds that number
  under the name, for the file and for a file that uses it, while the
  Column lays its children out by its own padding, which nothing gave a
  value.

  Rule: A positioner's padding stays its own under a declared name

    Background:
      Given the file "Field.qml":
        """qml
        import QtQuick
        Column {
          id: input
          property real padding: 10
          width: 280
          Rectangle { objectName: "field"; width: input.width; height: 20 }
        }
        """

    @qt-parity
    Scenario Outline: A Column component that declares padding
      Given the QML:
        """qml
        import QtQuick
        Item {
          width: 400; height: 300
          Field { objectName: "input"; padding: <given> }
        }
        """
      When 100 milliseconds pass
      Then the property "padding" of "input" is <given>
      And the property "leftPadding" of "input" is 0
      And the property "topPadding" of "input" is 0
      And the property "width" of "input" is 280
      And the property "height" of "input" is 20
      And the property "width" of "field" is 280
      And the property "x" of "field" is 0
      And the property "y" of "field" is 0

      Examples:
        | given |
        | 10    |
        | 16    |

    # A side's padding that is taken back follows the type's `padding`, which here nothing
    # gave a value, not the one the file declares.
    @qt-parity
    Scenario: A side padding taken back follows the Column's own padding
      Given the file "Sided.qml":
        """qml
        import QtQuick
        Column {
          id: input
          property real padding: 10
          property bool own: true
          leftPadding: own ? 4 : undefined
          width: 280
          Rectangle { objectName: "field"; width: 20; height: 20 }
        }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          width: 400; height: 300
          Sided { objectName: "input" }
        }
        """
      When 100 milliseconds pass
      And the property "own" of "input" is set to false
      And 100 milliseconds pass
      Then the property "leftPadding" of "input" is 0
      And the property "x" of "field" is 0
      And the property "padding" of "input" is 10

  Rule: A Ljós Column's padding stays its own under a declared name

    Background:
      Given the file "Field.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Column {
          id: input
          property real padding: 10
          implicitWidth: 280
          Rectangle { objectName: "field"; width: input.width; height: 20 }
        }
        """

    @ljos-only
    Scenario Outline: A Ljós Column component that declares padding
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          width: 400; height: 300
          Field { objectName: "input"; padding: <given> }
        }
        """
      When 100 milliseconds pass
      Then the property "padding" of "input" is <given>
      And the property "leftPadding" of "input" is 0
      And the property "topPadding" of "input" is 0
      And the property "width" of "input" is 280
      And the property "height" of "input" is 20
      And the property "width" of "field" is 280
      And the property "x" of "field" is 0
      And the property "y" of "field" is 0

      Examples:
        | given |
        | 10    |
        | 16    |
