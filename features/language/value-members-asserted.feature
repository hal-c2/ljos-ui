# Sources:
#   docs/DIALECT.md
#   https://doc.qt.io/qt-6/qml-font.html

@ljos-only
Feature: Writing a member of a value through a type assertion
  What only the type checker reads (`satisfies font`, the one the dialect takes) is gone when the
  script runs: the write goes where it goes without it, and the value's other members go on
  following.

  Scenario Outline: A member written through <text> is written back
    Given the QML:
      """ljos
      import Ljos.Ui
      Item {
        id: root
        objectName: "root"
        property int size: 12
        property string out
        Text { id: label; font.pixelSize: root.size }
        function write() { <write> }
        function look() { out = [label.font.italic, label.font.pixelSize].join() }
      }
      """
    When the method "write" of "root" is called
    And the property "size" of "root" is set to 24
    And the method "look" of "root" is called
    Then the property "out" of "root" is "true,24"

    Examples:
      | text                        | write                                                                   |
      | an assertion                | (label.font satisfies font).italic = true                               |
      | a variable given one        | const f = label.font satisfies font; f.italic = true                    |
      | a second variable given one | const f = label.font; const g = f satisfies font; g.italic = true       |
      | one in parentheses          | const f = (label.font satisfies font); f.italic = true                  |
      | one of a value in some      | const f = (label.font) satisfies font; f.italic = true                  |
      | one of another              | const f = ((label.font satisfies font) satisfies font); f.italic = true |
