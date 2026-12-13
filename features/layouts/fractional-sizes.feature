# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-columnlayout.html
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-rowlayout.html
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-gridlayout.html
#   https://doc.qt.io/qt-6/qml-qtquick-column.html
#   https://doc.qt.io/qt-6/qml-qtquick-row.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Sizes with a fraction of a pixel
  A layout gives a child a fraction of a pixel and keeps the child's size,
  but its cell is a whole number of pixels: what comes after starts on a
  whole pixel, and the layout's own implicit size is whole. A positioner
  places children at the fractions they have.

  Rule: A layout's cells are whole pixels

    Scenario Outline: A ColumnLayout keeps each child's fraction and starts the next on a whole pixel
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          objectName: "col"
          spacing: 0
          Item { objectName: "a"; width: 10; height: 20.4 }
          Item { objectName: "b"; width: 10; height: 10 }
          Item { objectName: "c"; width: 10; height: 10.3 }
          Item { objectName: "d"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "col" is 52
      And the property "y" of "<item>" is <y>
      And the property "height" of "<item>" is <height>

      Examples:
        | item | y  | height |
        | a    | 0  | 20.4   |
        | b    | 21 | 10     |
        | c    | 31 | 10.3   |
        | d    | 42 | 10     |

    Scenario Outline: A RowLayout keeps each child's fraction and starts the next on a whole pixel
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          objectName: "row"
          spacing: 0
          Item { objectName: "a"; width: 20.4; height: 10 }
          Item { objectName: "b"; width: 10; height: 10 }
          Item { objectName: "c"; width: 10.3; height: 10 }
          Item { objectName: "d"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitWidth" of "row" is 52
      And the property "x" of "<item>" is <x>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | width |
        | a    | 0  | 20.4  |
        | b    | 21 | 10    |
        | c    | 31 | 10.3  |
        | d    | 42 | 10    |

    Scenario Outline: The cell is the child, its margins and nothing else, rounded up
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          objectName: "col"
          spacing: <spacing>
          Item { objectName: "a"; width: 10; height: 20.4; Layout.topMargin: <margin> }
          Item { objectName: "b"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "y" of "a" is <a>
      And the property "height" of "a" is 20.4
      And the property "y" of "b" is <b>
      And the property "implicitHeight" of "col" is <implicit>

      Examples:
        | spacing | margin | a   | b  | implicit |
        | 5       | 0      | 0   | 26 | 36       |
        | 0       | 0.3    | 0.3 | 21 | 31       |
        | 0       | 0.7    | 0.7 | 22 | 32       |

    Scenario Outline: A preferred size keeps its fraction and an implicit one is rounded up
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          objectName: "col"
          spacing: 0
          Item { objectName: "told"; width: 10; implicitHeight: 5; Layout.preferredHeight: 20.4 }
          Item { objectName: "implicit"; implicitWidth: 10; implicitHeight: 20.4 }
          Item { objectName: "last"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "col" is 52
      And the property "y" of "<item>" is <y>
      And the property "height" of "<item>" is <height>

      Examples:
        | item     | y  | height |
        | told     | 0  | 20.4   |
        | implicit | 21 | 21     |
        | last     | 42 | 10     |

    Scenario: A filling child after a fraction takes what is left from the whole pixel
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          objectName: "col"
          height: 100; spacing: 0
          Item { objectName: "a"; width: 10; height: 20.4 }
          Item { objectName: "b"; width: 10; height: 10; Layout.fillHeight: true }
        }
        """
      When 100 milliseconds pass
      Then the property "height" of "a" is 20.4
      And the property "y" of "b" is 21
      And the property "height" of "b" is 79

    Scenario: A filling child's preferred fraction is kept in the implicit size, and its edges fall on whole pixels
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          objectName: "col"
          spacing: 0
          Item { objectName: "a"; width: 10; height: 20.4; Layout.fillHeight: true }
          Item { objectName: "b"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitHeight" of "col" is 30.4
      And the property "height" of "a" is 20
      And the property "y" of "b" is 20
      And the property "height" of "b" is 10

    Scenario Outline: A GridLayout's rows and columns are whole pixels
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        GridLayout {
          objectName: "grid"
          columns: 2; rowSpacing: 0; columnSpacing: 0
          Item { objectName: "a"; width: 20.4; height: 20.4 }
          Item { objectName: "b"; width: 10; height: 10; Layout.alignment: Qt.AlignTop }
          Item { objectName: "c"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "implicitWidth" of "grid" is 31
      And the property "implicitHeight" of "grid" is 31
      And the property "x" of "<item>" is <x>
      And the property "y" of "<item>" is <y>
      And the property "width" of "<item>" is <width>

      Examples:
        | item | x  | y  | width |
        | a    | 0  | 0  | 20.4  |
        | b    | 21 | 0  | 10    |
        | c    | 0  | 21 | 10    |

  Rule: A child is moved by whole pixels from where its margin ends

    Scenario Outline: A child aligned in a taller cell keeps its margin's fraction
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        RowLayout {
          width: 200
          height: 50
          spacing: 0
          Item { objectName: "a"; width: 10; height: <height>; Layout.topMargin: <top>; Layout.bottomMargin: <bottom>; Layout.alignment: <align> }
        }
        """
      When 100 milliseconds pass
      Then the property "y" of "a" is <y>

      Examples:
        | height | top | bottom | align           | y    |
        | 10     | 0.3 | 0      | Qt.AlignVCenter | 20.3 |
        | 10     | 0.7 | 0      | Qt.AlignVCenter | 20.7 |
        | 10.4   | 0.3 | 0      | Qt.AlignVCenter | 20.3 |
        | 10.4   | 0   | 0      | Qt.AlignVCenter | 20   |
        | 10     | 0.3 | 0      | Qt.AlignBottom  | 40.3 |
        | 10     | 0.3 | 0.4    | Qt.AlignBottom  | 39.3 |
        | 10.4   | 0   | 0      | Qt.AlignBottom  | 40   |
        | 10     | 0.3 | 0      | Qt.AlignTop     | 0.3  |

    Scenario: A child at the near edge, or filling, starts where its margin ends
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Layouts
        ColumnLayout {
          width: 50
          height: 100
          spacing: 0
          Item { objectName: "fill"; width: 10; implicitHeight: 10; Layout.fillHeight: true; Layout.topMargin: 0.3 }
          Item { objectName: "near"; width: 10; height: 10; Layout.leftMargin: 0.3 }
          Item { objectName: "far"; width: 10; height: 10; Layout.rightMargin: 0.3; Layout.alignment: Qt.AlignRight }
          Item { objectName: "wide"; height: 10; Layout.fillWidth: true; Layout.leftMargin: 0.3 }
        }
        """
      When 100 milliseconds pass
      Then the property "y" of "fill" is 0.3
      And the property "height" of "fill" is 69.7
      And the property "x" of "near" is 0.3
      And the property "x" of "far" is 40
      And the property "x" of "wide" is 0.3
      And the property "width" of "wide" is 49.7

  Rule: A positioner keeps the fraction

    Scenario: A Column places the next child at the fraction
      Given the QML:
        """qml
        import QtQuick
        Column {
          objectName: "col"
          Item { objectName: "a"; width: 10; height: 20.4 }
          Item { objectName: "b"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "y" of "b" is 20.4
      And the property "implicitHeight" of "col" is 30.4

    Scenario: A Row places the next child at the fraction
      Given the QML:
        """qml
        import QtQuick
        Row {
          objectName: "row"
          Item { objectName: "a"; width: 20.4; height: 10 }
          Item { objectName: "b"; width: 10; height: 10 }
        }
        """
      When 100 milliseconds pass
      Then the property "x" of "b" is 20.4
      And the property "implicitWidth" of "row" is 30.4
