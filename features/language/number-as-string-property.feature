# Sources:
#   https://doc.qt.io/qt-6/qml-string.html
#   https://doc.qt.io/qt-6/qml-double.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-valuetypes.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1705

Feature: A number given to a string property
  A string property given a number holds its text. A whole number a script holds as an
  integer is written in its digits. A number of a `real` or `double` property is written
  the short way, with an exponent where that takes fewer characters: 1000000 is "1e+06".
  It is the same text however the number gets there.

  @qt-parity
  Rule: A real is written the short way, an integer in its digits

    Scenario Outline: A <type> of <number> reads "<text>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property <type> n: <number>
          property string bound: n
          property string written
          Component.onCompleted: written = n
        }
        """
      Then the property "bound" of "root" is "<text>"
      And the property "written" of "root" is "<text>"

      Examples:
        | type   | number         | text          |
        | real   | 1000000        | 1e+06         |
        | double | 1000000        | 1e+06         |
        | int    | 1000000        | 1000000       |
        | var    | 1000000        | 1000000       |
        | real   | -1000000       | -1e+06        |
        | real   | 100000         | 1e+05         |
        | real   | 30000000       | 3e+07         |
        | real   | 1500000        | 1500000       |
        | real   | 10000          | 10000         |
        | real   | 0              | 0             |
        | real   | 5              | 5             |
        | real   | 1.5            | 1.5           |
        | real   | 0.00001234     | 1.234e-05     |
        | real   | 0.0001         | 1e-04         |
        | real   | 123456789012   | 123456789012  |
        | real   | 4000000000     | 4e+09         |
        | real   | 1e21           | 1e+21         |

    Scenario Outline: `<expression>` reads "<text>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real d: 1000000
          property int i: 1000000
          property int one: 1
          property string bound: <expression>
          property string written
          Component.onCompleted: written = <expression>
        }
        """
      Then the property "bound" of "root" is "<text>"
      And the property "written" of "root" is "<text>"

      Examples: Computed from a real
        | expression       | text    |
        | d + 0            | 1e+06   |
        | d * 2            | 2e+06   |
        | -d               | -1e+06  |
        | +d               | 1e+06   |
        | (d, d)           | 1e+06   |
        | i > 0 ? d : i    | 1e+06   |
        | [d][0]           | 1e+06   |
        | ({ b: d }).b     | 1e+06   |

      Examples: Computed from integers
        | expression       | text    |
        | i + i            | 2000000 |
        | i * 1            | 1000000 |
        | one * 1000000    | 1000000 |
        | i + 0            | 1000000 |
        | -i               | -1000000 |
        | d \| 0           | 1000000 |
        | [i][0]           | 1000000 |
        | ({ b: i }).b     | 1000000 |
        | (1e6)            | 1000000 |

      Examples: Text a script makes of it is JavaScript's
        | expression       | text    |
        | "" + d           | 1000000 |
        | String(d)        | 1000000 |
        | `${d}`           | 1000000 |
        | d.toString()     | 1000000 |
        | [d].join()       | 1000000 |

  @qt-parity
  Rule: Every way a number gets into a string property

    Scenario Outline: <way>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real d: 1000000
          property int i: 1000000
          property string s
          property string t
          property alias other: root.s
          property alias another: root.t
          signal told(string text)
          function typed(text: string): string { return text }
          function given(n): string { return n }
          <members>
          Component.onCompleted: { <script> }
        }
        """
      Then the property "s" of "root" is "1e+06"
      And the property "t" of "root" is "1000000"

      Examples:
        | way                            | members                                                  | script                                                        |
        | A write of the property        |                                                          | s = d; t = i                                                  |
        | A write by a computed name     |                                                          | root["s"] = d; root["t"] = i                                  |
        | A write through an alias       |                                                          | other = d; another = i                                        |
        | A binding a script makes       |                                                          | s = Qt.binding(() => d); t = Qt.binding(() => i)              |
        | A Binding                      | Binding { root.s: root.d; root.t: root.i }               |                                                               |
        | A typed return                 |                                                          | s = given(d); t = given(i)                                    |
        | A var that holds it            | property var a: d; property var b: i                     | s = a; t = b                                                  |
        | A list of numbers              | property list<real> a: [i]; property list<int> b: [d]    | s = a[0]; t = b[0]                                            |

    # A script's function, a signal and an array make the text themselves, as String(number) does.
    Scenario Outline: <way> is given JavaScript's text of <number>
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real d: <number>
          property var got: []
          signal told(string text)
          onTold: text => got.push(text)
          function typed(text: string): string { return typeof text + " " + text }
          property string s
          Component.onCompleted: { <script> }
        }
        """
      Then the property "s" of "root" is "string <text>"

      Examples:
        | way                | number  | script                                 | text    |
        | A typed parameter  | 1000000 | s = typed(d)                           | 1000000 |
        | A typed parameter  | 0 / 0   | s = typed(d)                           | NaN     |
        | A signal's string  | 1000000 | told(d); s = typeof got[0] + " " + got[0] | 1000000 |
        | A signal's string  | 0 / 0   | told(d); s = typeof got[0] + " " + got[0] | NaN     |

    Scenario: A type's own method is given JavaScript's text too
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real d: 1000000
          property var held: d
          property string s
          TextEdit { id: edit }
          Component.onCompleted: {
            edit.insert(0, d)
            edit.append(d / 1e13)
            edit.append(0 / 0)
            edit.append(held)
            s = edit.text.replace(/\n/g, " ")
          }
        }
        """
      Then the property "s" of "root" is "1000000 1e-7 NaN 1000000"

    Scenario: A list of strings has JavaScript's texts of an array, and a property's of an entry
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property real d: 1000000
          property list<string> bound: [d, d / 1e13, 0 / 0]
          property list<string> written
          Component.onCompleted: { written = [d]; written.push(d); written[2] = d }
        }
        """
      Then the property "bound" of "root" is ["1000000", "1e-7", "NaN"]
      And the property "written" of "root" is ["1000000", "1e+06", "1e+06"]

    Scenario: A state's changes
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real d: 1000000
          property int i: 1000000
          property string s
          property string t
          states: State {
            name: "on"
            PropertyChanges { root.s: root.d; root.t: root.i }
          }
          state: "on"
        }
        """
      Then the property "s" of "root" is "1e+06"
      And the property "t" of "root" is "1000000"

    Scenario: The properties a new object is given
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real d: 1000000
          property int i: 1000000
          Component { id: kid; Item { property string s; property string t } }
          Component.onCompleted: kid.createObject(root, { objectName: "kid", s: d, t: i })
        }
        """
      Then the property "s" of "root/kid" is "1e+06"
      And the property "t" of "root/kid" is "1000000"

    Scenario: A type's own string property
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          property real d: 1000000
          Text { objectName: "short"; text: root.d; font.family: root.d }
          Text { objectName: "plain"; text: 1000000 * one; property int one: 1 }
        }
        """
      Then the property "text" of "root/short" is "1e+06"
      And the property "font.family" of "root/short" is "1e+06"
      And the property "text" of "root/plain" is "1000000"

    Scenario: A model's role, which a ListModel keeps as a real
      Given the QML:
        """qml
        import QtQuick
        Item {
          id: root; objectName: "root"
          ListModel { id: rows; ListElement { n: 1000000 } }
          Repeater {
            model: rows
            Item { required property var model; objectName: "a"; property string s: model.n }
          }
          Repeater {
            model: [{ n: 1000000 }]
            Item { required property var modelData; objectName: "b"; property string s: modelData.n }
          }
        }
        """
      Then the property "s" of "root/a" is "1e+06"
      And the property "s" of "root/b" is "1000000"

  @ljos-only
  Rule: Every way Ljós runs a binding gives the same text

    # Tier 1 keeps every number as a real, so it leaves to the script a number that could be
    # written two ways.
    Scenario: The two dynamic tiers agree
      Given the tier 1 cross-check is on
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int one: 1
          property real half: 0.5
          property string whole: one * 1000000
          property string real: half * 2000000
          property string small: one + 41
          property var held: one * 3000000
          property string kept: held
        }
        """
      Then the property "whole" of "root" is "1000000"
      And the property "real" of "root" is "1e+06"
      And the property "small" of "root" is "42"
      And the property "kept" of "root" is "3000000"
      And the log has no warning matching "tier 1 and tier 2 differ"

    # With no script to ask, a computed whole number is written in its digits.
    Scenario: A program without the JavaScript engine
      Given the program is built without the JavaScript engine
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int one: 1
          property real d: 1000000
          property string whole: one * 1000000
          property string real: d
        }
        """
      Then the property "whole" of "root" is "1000000"
      And the property "real" of "root" is "1e+06"
