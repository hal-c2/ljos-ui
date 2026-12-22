# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html
# Verified on Qt 6.12.1 (qml6, offscreen).
# https://github.com/hal-c2/ljos-ui/issues/1655

Feature: Methods of the Qt object
  Qt.url() makes a url of a text, Qt.md5() a hash, the enum helpers go between
  a value and its key, and each refuses a wrong count of arguments.

  @qt-parity
  Rule: Arguments

    Scenario Outline: Qt.<call> throws "<error>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string error: "none"
          Component.onCompleted: { try { Qt.<call> } catch (e) { error = "" + e } }
        }
        """
      Then the property "error" of "root" is "<error>"

      Examples:
        | call                                   | error                         |
        | url()                                  | Error: Insufficient arguments |
        | url("a", "b")                          | Error: Too many arguments     |
        | md5()                                  | Error: Insufficient arguments |
        | md5("a", "b")                          | Error: Too many arguments     |
        | exit()                                 | Error: Insufficient arguments |
        | exit(1, 2)                             | Error: Too many arguments     |
        | enumStringToValue(Text.HAlignment)     | Error: Insufficient arguments |
        | enumValueToString(Text.HAlignment)     | Error: Insufficient arguments |
        | enumValueToStrings(Text.HAlignment, 1, 2) | Error: Too many arguments  |

  @qt-parity @api-QtQml.Qt.url
  Rule: Qt.url

    Scenario Outline: Qt.url("<text>") is the url <url>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property url made: Qt.url("<text>")
          property string got: "[" + Qt.url("<text>") + "]"
          property bool same: String(made) === String(Qt.url("<text>"))
        }
        """
      Then the property "got" of "root" is "[<url>]"
      And the property "same" of "root" is true

      Examples:
        | text              | url            |
        | http://x.com/a    | http://x.com/a |
        | HTTP://X.Com/A    | http://x.com/A |
        | http://x.com/a%20b | http://x.com/a b |
        | http://[bad       |                |

    Scenario Outline: A relative url is not resolved: "<text>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: "[" + Qt.url("<text>") + "]"
          property bool same: Qt.url("<text>") == "<text>"
          property string json: JSON.stringify({ u: Qt.url("<text>") })
        }
        """
      Then the property "got" of "root" is "[<text>]"
      And the property "same" of "root" is true
      And the property "json" of "root" is "{\"u\":\"<text>\"}"

      Examples:
        | text     |
        | a.png    |
        | ../a.png |
        |          |

    Scenario Outline: Qt.url(<value>) is refused
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string error: "none"
          Component.onCompleted: { try { Qt.url(<value>) } catch (e) { error = e.name } }
        }
        """
      Then the property "error" of "root" is "TypeError"

      Examples:
        | value      |
        | 5          |
        | true       |
        | null       |
        | undefined  |
        | ({ a: 1 }) |
        | ["a"]      |
        | new Date() |

  @qt-parity @api-QtQml.Qt.md5
  Rule: Qt.md5

    Scenario Outline: Qt.md5(<value>)
      Given the QML:
        """qml
        import QtQuick
        Item { objectName: "root"; property string got: Qt.md5(<value>) }
        """
      Then the property "got" of "root" is "<hash>"

      Examples:
        | value  | hash                             |
        | "abc"  | 900150983cd24fb0d6963f7d28e17f72 |
        | ""     | d41d8cd98f00b204e9800998ecf8427e |
        | "æ€😀" | 86f47c50ab1ef6627e19734c2646e07a |
        | 5      | e4da3b7fbbce2345d7772b0674a318d5 |
        | null   | 37a6259cc0c1dae299a7866489dff0bd |
        | ["a"]  | 0cc175b9c0f1b6a831c399e269772661 |
        | "12345678901234567890123456789012345678901234567890123456789012345678901234567890" | 57edf4a22be3c955ac49da2e2107b67a |

  @qt-parity
  Rule: Between an enum's values and its keys

    @api-QtQml.Qt.enumStringToValue @api-QtQml.Qt.enumValueToString
    Scenario Outline: <enum> has <key> at <value>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property int value: Qt.enumStringToValue(<enum>, "<key>")
          property string key: Qt.enumValueToString(<enum>, <value>)
        }
        """
      Then the property "value" of "root" is <value>
      And the property "key" of "root" is "<key>"

      Examples:
        | enum            | key        | value |
        | Text.HAlignment | AlignRight | 2     |
        | Image.FillMode  | Stretch    | 0     |

    @api-QtQml.Qt.enumValueToStrings
    Scenario: Every key of a value
      Given the file "Kind.qml":
        """qml
        import QtQuick
        QtObject { enum Mood { Calm, Loud = 7, Noisy = 7, Low = -3 } }
        """
      And the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string keys: Qt.enumValueToStrings(Kind.Mood, 7).join(" ")
          property int low: Qt.enumStringToValue(Kind.Mood, "Low")
        }
        """
      Then the property "keys" of "root" is "Loud Noisy"
      And the property "low" of "root" is -3

    Scenario Outline: <call> throws a <name>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string error: "none"
          Component.onCompleted: { try { Qt.<call> } catch (e) { error = e.name + ": " + e.message } }
        }
        """
      Then the property "error" of "root" is "<name>: <message>"

      Examples:
        | call                                      | name           | message                                       |
        | enumStringToValue(Text.HAlignment, "No")  | ReferenceError | Invalid second argument, entry is not defined |
        | enumValueToString(Text.HAlignment, 99)    | ReferenceError | Invalid second argument, entry is not defined |
        | enumStringToValue(1, "AlignRight")        | TypeError      | Invalid first argument, expected enum         |
        | enumValueToStrings(null, 1)               | TypeError      | Invalid first argument, expected enum         |

  # Qt has it since 6.12, so a Qt 6.11 cannot run these. Measured on 6.12.1.
  @api-QtQml.Qt.escapeHtml
  Rule: Qt.escapeHtml

    Scenario Outline: Qt.escapeHtml(<value>)
      Given the QML:
        """qml
        import QtQuick
        Item { objectName: "root"; property string got: Qt.escapeHtml(<value>) }
        """
      Then the property "got" of "root" is "<text>"

      Examples:
        | value       | text                      |
        | "a'b<i>&"   | a'b&lt;i&gt;&amp;         |
        | '"q"'       | &quot;q&quot;             |
        | null        | null                      |
        | 1.5         | 1.5                       |

  @api-QtQml.Qt.exit @ljos-only
  Rule: Qt.exit

    # Qt's own runner would end here with the code.
    Scenario: The script goes on after Qt.exit()
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Component.onCompleted: { got = "" + Qt.exit(0); got += " after" }
        }
        """
      Then the property "got" of "root" is "undefined after"
