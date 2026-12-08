# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html#resolvedUrl-method
#   https://doc.qt.io/qt-6/qurl.html#resolved (RFC 3986, section 5.2)
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: Resolving an address against the document
  Qt.resolvedUrl resolves a relative address against the address of the
  file the call is written in, as RFC 3986 does: dot segments are removed
  and an address that names a directory keeps its trailing slash.

  Rule: An address naming a directory ends in a slash

    Scenario Outline: "<relative>" resolves to the directory "<expected>"
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          readonly property string here: String(Qt.resolvedUrl("x")).replace(/x$/, "")
          // A directory that lost its slash would not start with `here`.
          property string got: String(Qt.resolvedUrl("<relative>")).replace(here, "@/")
        }
        """
      Then the property "got" of "root" is "<expected>"

      Examples:
        | relative | expected |
        | sub/     | @/sub/   |
        | .        | @/       |
        | ./       | @/       |
        | sub/..   | @/       |
        | sub/../  | @/       |
        | sub/./   | @/sub/   |
        | sub/.    | @/sub/   |

  Rule: A file stays a file

    Scenario Outline: "<relative>" resolves to "<expected>" beside the document
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          readonly property string here: String(Qt.resolvedUrl("x")).replace(/x$/, "")
          property string got: String(Qt.resolvedUrl("<relative>")).replace(here, "@/")
        }
        """
      Then the property "got" of "root" is "<expected>"

      Examples:
        | relative     | expected    |
        | sub/a.qml    | @/sub/a.qml |
        | sub/../a.qml | @/a.qml     |
        | ./a.qml      | @/a.qml     |

  Rule: A query or a fragment alone stays on the document

    Scenario Outline: "<relative>" resolves to "<expected>", the document's own address
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          readonly property string here: String(Qt.resolvedUrl("x")).replace(/x$/, "")
          readonly property string doc: String(Qt.resolvedUrl("?q")).replace(/\?q$/, "")
          // The document, not its directory, gets the query.
          property bool docIsFile: doc !== here && doc.startsWith(here)
          property string got: String(Qt.resolvedUrl("<relative>")).replace(doc, "@doc")
        }
        """
      Then the property "docIsFile" of "root" is true
      And the property "got" of "root" is "<expected>"

      Examples:
        | relative | expected   |
        | ?v=1     | @doc?v=1   |
        | #top     | @doc#top   |
        | ?v=1#f   | @doc?v=1#f |

  Rule: An empty address stays empty

    # Qt 6.11: an empty address is not resolved against the document, though RFC 3986
    # would make it the document's own address (qml6).
    Scenario: Qt.resolvedUrl of an empty address is the empty url
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property url empty
          property string got: "[" + Qt.resolvedUrl("") + "]"
          property int length: String(Qt.resolvedUrl("")).length
          property string unset: "[" + Qt.resolvedUrl(empty) + "]"
          property string computed: "[" + Qt.resolvedUrl(["", ""].join("")) + "]"
        }
        """
      Then the property "got" of "root" is "[]"
      And the property "length" of "root" is 0
      And the property "unset" of "root" is "[]"
      And the property "computed" of "root" is "[]"

