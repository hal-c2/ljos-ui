# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-textedit.html#textDocument-prop
#   https://doc.qt.io/qt-6/qml-qtquick-textedit.html#cursorSelection-prop
#   https://doc.qt.io/qt-6/qml-qtquick-textdocument.html
# Verified on Qt 6.11.2 and Qt 6.12.1 (qml6, offscreen).

@qt-parity
Feature: What a file gives a TextEdit's document and its selection
  A TextEdit has its textDocument and its cursorSelection from the start,
  so its file can give them members as it gives the TextEdit its own. They
  hold once the TextEdit completes, in whatever order the file has them,
  and a text the file gives replaces what they wrote.

  Background:
    Given the text file "note.txt":
      """
      from a file
      """
    And the file "Read.qml":
      """qml
      import QtQuick
      Item {
        id: root
        width: 300; height: 100
        required property TextEdit edit
        property string out
        property bool on
        function text() { out = edit.getText(0, edit.length).trim() }
        function document() {
          const d = edit.textDocument
          out = [d.objectName || "-", d.modified, d.status, edit.canUndo].join(" ")
        }
        function selection() {
          const at = edit.cursorPosition
          edit.select(0, 1)
          const s = edit.cursorSelection
          out = [s.text, s.font.bold, s.alignment === Qt.AlignRight, at].join(" ")
        }
        function turnOn() { on = true }
        function openThenWrite() { edit.textDocument.source = Qt.resolvedUrl("note.txt"); edit.text = "abc" }
        function writeThenOpen() { edit.text = "abc"; edit.textDocument.source = Qt.resolvedUrl("note.txt") }
      }
      """

  Rule: The document

    @api-QtQuick.TextDocument.modified
    Scenario Outline: With <members> the document reads "<document>"
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          TextEdit { id: edit; <members> }
        }
        """
      When 100 milliseconds pass
      And the method "document" of "root" is called
      Then the property "out" of "root" is "<document>"
      And the log has no warnings

      Examples:
        | members                                                          | document         |
        | textDocument.objectName: "notes"                                 | notes false 0 false |
        | textDocument { objectName: "notes"; modified: true }             | notes true 0 false |
        | textDocument.modified: true                                      | - true 0 false     |
        | textDocument.modified: true; text: "abc"                         | - false 0 false    |
        | text: "abc"; textDocument.modified: true                         | - false 0 false    |

    @api-QtQuick.TextDocument.source
    Scenario Outline: With <members> the text is "<text>"
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          TextEdit { id: edit; property string named: "bound"; <members> }
        }
        """
      When 200 milliseconds pass
      And the method "text" of "root" is called
      Then the property "out" of "root" is "<text>"
      And the log has no warnings

      Examples:
        | members                                               | text        |
        | textDocument.source: "note.txt"                       | from a file |
        | textDocument.source: "note.txt"; text: ""             | from a file |
        | textDocument.source: "note.txt"; text: "abc"          | abc         |
        | text: "abc"; textDocument.source: "note.txt"          | abc         |
        | textDocument.source: "note.txt"; text: named          | bound       |

    Scenario: A file read under a text it was given is loaded all the same
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          TextEdit { id: edit; textDocument.source: "note.txt"; text: "abc" }
        }
        """
      When 200 milliseconds pass
      And the method "document" of "root" is called
      Then the property "out" of "root" is "- false 2 false"

    Scenario Outline: Once it is made, what a script writes last stays: <method>
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          TextEdit { id: edit }
        }
        """
      When the method "<method>" of "root" is called
      And 200 milliseconds pass
      And the method "text" of "root" is called
      Then the property "out" of "root" is "<text>"

      Examples:
        | method        | text        |
        | openThenWrite | abc         |
        | writeThenOpen | from a file |

    Scenario: A binding of the document's follows what it reads
      Given the QML:
        """qml
        import QtQuick
        Read {
          id: root; objectName: "root"; edit: edit
          TextEdit { id: edit; text: "abc"; textDocument.modified: root.on }
        }
        """
      When the method "turnOn" of "root" is called
      And the method "document" of "root" is called
      Then the property "out" of "root" is "- true 0 false"

    Scenario: A handler of the document's is called
      Given the QML:
        """qml
        import QtQuick
        Read {
          id: root; objectName: "root"; edit: edit
          property int calls
          TextEdit { id: edit; focus: true; textDocument.onModifiedChanged: root.calls++ }
        }
        """
      When the user types "x"
      Then the property "calls" of "root" is 1

  Rule: The selection

    @api-QtQuick.TextEdit.cursorSelection
    Scenario Outline: With <members> the selection reads "<selection>"
      Given the QML:
        """qml
        import QtQuick
        Read {
          id: root; objectName: "root"; edit: edit
          TextEdit {
            id: edit; width: 200; textFormat: TextEdit.RichText
            <members>
          }
        }
        """
      When 100 milliseconds pass
      And the method "selection" of "root" is called
      Then the property "out" of "root" is "<selection>"
      And the log has no warnings

      Examples:
        | members                                                                                | selection        |
        | cursorSelection.text: "zz"                                                             | z false false 2  |
        | cursorSelection.text: "zz"; cursorSelection.font.bold: true                            | z true false 2   |
        | cursorSelection.font.bold: true; cursorSelection.text: "zz"                            | z true false 2   |
        | cursorSelection { text: "zz"; font.bold: true }                                        | z true false 2   |
        | cursorSelection.text: "zz"; text: "abc"                                                | a false false 0  |
        | text: "abc"; cursorSelection.font.bold: true; cursorSelection.alignment: Qt.AlignRight | a false false 0  |

    Scenario: A text the selection is given is a change to the document
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          TextEdit { id: edit; cursorSelection.text: "zz" }
        }
        """
      When the method "document" of "root" is called
      Then the property "out" of "root" is "- true 0 true"

    Scenario: A paragraph is aligned as the file says
      Given the QML:
        """qml
        import QtQuick
        Read {
          objectName: "root"; edit: edit
          property bool toRight: edit.cursorSelection.alignment === Qt.AlignRight
          TextEdit { id: edit; width: 200; textFormat: TextEdit.RichText; cursorSelection.alignment: Qt.AlignRight }
        }
        """
      Then the property "toRight" of "root" is true

    Scenario: A control reaches both what it has of its own and what it has as a TextEdit
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          objectName: "root"
          property string names: area.cursorSelection.objectName + " " + area.background.objectName
          TextArea { id: area; cursorSelection.objectName: "picked"; background.objectName: "back" }
        }
        """
      Then the property "names" of "root" is "picked back"
