# Sources:
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html
#   https://doc.qt.io/qt-6/qobject.html#objectName-prop
#   https://doc.qt.io/qt-6/qtqml-javascript-imports.html
# https://github.com/hal-c2/ljos-ui/issues/1704
# Verified on Qt 6.12.1 (qml6, offscreen).

@headless @api-QtQml.Qt
Feature: The Qt object is an object
  `Qt` has a name, says when the name or the application's language changes,
  prints its class, and can be listened to, as any other object.

  Rule: It has a name

    @qt-parity
    Scenario: The name is empty until a script gives one
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string before
          property string after
          property string type: typeof Qt.objectName
          Component.onCompleted: {
            before = "<" + Qt.objectName + ">"
            Qt.objectName = "mine"
            after = Qt.objectName
            Qt.objectName = ""
          }
        }
        """
      Then the property "before" of "root" is "<>"
      And the property "after" of "root" is "mine"
      And the property "type" of "root" is "string"

    @qt-parity
    Scenario: A binding follows the name
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string shown: "it is " + Qt.objectName
          property string seen
          Component.onCompleted: {
            Qt.objectName = "one"
            seen = shown
            Qt.objectName = 5
            seen += ", " + shown
            Qt.objectName = ""
          }
        }
        """
      Then the property "seen" of "root" is "it is one, it is 5"

    @qt-parity
    Scenario: The change of the name is told with the name, and only when it changes
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          function note(name) { got += "[" + name + "]" }
          Component.onCompleted: {
            Qt.objectNameChanged.connect(note)
            Qt.objectName = "a"
            Qt.objectName = "a"
            Qt.objectName = "b"
            Qt.objectNameChanged.disconnect(note)
            Qt.objectName = ""
          }
        }
        """
      Then the property "got" of "root" is "[a][b]"

    @qt-parity
    Scenario Outline: It prints its class, and its name when it has one: <name>
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property bool same
          Component.onCompleted: {
            Qt.objectName = "<name>"
            const text = String(Qt)
            same = text.startsWith("Qt(0x") && text.endsWith('<end>')
              && text.split(",").length === <parts> && text === Qt.toString()
            Qt.objectName = ""
          }
        }
        """
      Then the property "same" of "root" is true

      Examples:
        | name | parts | end       |
        |      | 1     | )         |
        | mine | 2     | , "mine") |

  Rule: It tells of the application's language

    @qt-parity
    Scenario: A change of the language is told once, without a value
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          function note() { got += "[" + Qt.uiLanguage + " " + arguments.length + "]" }
          Component.onCompleted: {
            const was = Qt.uiLanguage
            Qt.uiLanguageChanged.connect(note)
            Qt.uiLanguage = "is"
            Qt.uiLanguage = "is"
            Qt.uiLanguage = "fr"
            Qt.uiLanguageChanged.disconnect(note)
            Qt.uiLanguage = was
          }
        }
        """
      Then the property "got" of "root" is "[is 0][fr 0]"

    @qt-parity
    Scenario: Connections listens to it
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Connections {
            target: Qt
            function onUiLanguageChanged() { got += "[" + Qt.uiLanguage + "]" }
            function onObjectNameChanged(name) { got += "(" + name + ")" }
          }
          function run() {
            const was = Qt.uiLanguage
            Qt.uiLanguage = "is"
            Qt.objectName = "x"
            const now = got
            Qt.objectName = ""
            Qt.uiLanguage = was
            got = now
          }
        }
        """
      When the method "run" of "root" is called
      Then the property "got" of "root" is "[is](x)"
      And the log has no warnings

  Rule: It is nobody's to destroy or to change

    @qt-parity
    Scenario Outline: <what> throws
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got: "nothing"
          Component.onCompleted: {
            try { <script> } catch (e) { got = String(e).replace(/"/g, "'") }
          }
        }
        """
      Then the property "got" of "root" is "<error>"

      Examples:
        | what                | script                        | error                                                              |
        | destroying it       | Qt.destroy()                  | Error: Invalid attempt to destroy() an indestructible object       |
        | assigning a signal  | Qt.uiLanguageChanged = 1      | TypeError: Cannot assign to read-only property 'uiLanguageChanged' |

  # Qt runs the named file in the scope of the script that asks. A script's
  # names are settled before it runs in Ljós, by a compiler an application
  # need not carry, so a file is imported and never included.
  Rule: No file is included

    @qt-parity
    Scenario: A QML file cannot include a script
      Given the QML:
        """qml
        import QtQuick
        Item {
          objectName: "root"
          property string got
          Component.onCompleted: {
            try { Qt.include("more.js") } catch (e) { got = String(e) }
          }
        }
        """
      Then the property "got" of "root" is "Error: Qt.include(): Can only be called from JavaScript files"

    # Qt.include() has long been deprecated in favour of importing.
    @qt-diverges
    Scenario: A script that includes another is told to import it
      Given the file "more.js":
        """
        function twice(n) { return n * 2 }
        """
      And the file "lib.js":
        """
        function load() { return Qt.include("more.js") }
        """
      And the QML:
        """qml
        import QtQuick
        import "lib.js" as Lib
        Item {
          objectName: "root"
          property string got
          Component.onCompleted: {
            try { Lib.load() } catch (e) { got = String(e).split(" (")[0] }
          }
        }
        """
      Then the property "got" of "root" is "Error: Qt.include(): not supported: import the file instead"
