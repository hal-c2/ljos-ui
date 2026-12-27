# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/2078
#   docs/DIALECT.md §8 (`ljos migrate`, which writes its files the same way)
# Ljós's own tools: Qt has nothing to compare them with.

@ljos-only @headless
Feature: A file is written back only over the text that was read
  A command that lays a file out, updates a catalogue or makes one edit
  reads the file, works, and writes it back. Its author may save the file
  in between, from an editor or as another agent. What they saved is
  theirs: the command leaves it, names the file, and fails, so that a
  script or an agent knows to ask again.

  Rule: `ljos fmt`

    Scenario: A file saved after it was read keeps the edit, and the others are laid out
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { width: 10 }
        """
      And the file "Other.qml":
        """qml
        import QtQuick
        Item { width: 30 }
        """
      And the author saves the file "Main.qml" as soon as it is read next:
        """qml
        import QtQuick
        Item { width: 20 }
        """
      When the author runs "ljos fmt Main.qml Other.qml"
      Then the command exits with status 2
      And the command prints:
        """text
        Main.qml: error: it was changed after it was read, and is left with that change; run this again
        formatted Other.qml
        2 files, 1 formatted
        """
      And the file "Main.qml" is:
        """qml
        import QtQuick
        Item { width: 20 }
        """
      And the file "Other.qml" is:
        """qml
        import QtQuick

        Item {
            width: 30
        }
        """
      # The next run reads the edit.
      When the author runs "ljos fmt Main.qml"
      Then the command exits with status 0
      And the file "Main.qml" is:
        """qml
        import QtQuick

        Item {
            width: 20
        }
        """
      And the project has no file whose name ends in ".ljos-staged"

  Rule: `ljos i18n extract`

    Scenario: A translation saved while the messages are looked for stays
      Given the file "app/Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          property string open: t`Open`
          property string close: t`Close`
        }
        """
      And the file "i18n/is.po":
        """text
        msgid "Open"
        msgstr ""
        """
      And the author saves the file "i18n/is.po" as soon as it is read next:
        """text
        msgid "Open"
        msgstr "Opna"
        """
      When the author runs "ljos i18n extract app -o i18n/is.po"
      Then the command exits with status 1
      And the command's output mentions "i18n/is.po"
      And the command's output mentions "it was changed after it was read, and is left with that change; run this again"
      And the file "i18n/is.po" is:
        """text
        msgid "Open"
        msgstr "Opna"
        """
      When the author runs "ljos i18n extract app -o i18n/is.po"
      Then the command exits with status 0
      And the command's output mentions "2 messages, 1 new, 1 translated, 0 obsolete"

    Scenario: A Qt translation saved while the texts are looked for stays
      Given the file "app/Main.qml":
        """qml
        import QtQuick
        Item {
            property string open: qsTr("Open")
            property string close: qsTr("Close")
        }
        """
      And the file "i18n/is.ts":
        """xml
        <?xml version="1.0" encoding="utf-8"?>
        <!DOCTYPE TS>
        <TS version="2.1" language="is">
        <context>
            <name>Main</name>
            <message>
                <source>Open</source>
                <translation type="unfinished"></translation>
            </message>
        </context>
        </TS>
        """
      And the author saves the file "i18n/is.ts" as soon as it is read next:
        """xml
        <?xml version="1.0" encoding="utf-8"?>
        <!DOCTYPE TS>
        <TS version="2.1" language="is">
        <context>
            <name>Main</name>
            <message>
                <source>Open</source>
                <translation>Opna</translation>
            </message>
        </context>
        </TS>
        """
      When the author runs "ljos i18n extract app -o i18n/is.ts"
      Then the command exits with status 1
      And the command's output mentions "i18n/is.ts"
      And the command's output mentions "it was changed after it was read, and is left with that change; run this again"
      And the file "i18n/is.ts" is:
        """xml
        <?xml version="1.0" encoding="utf-8"?>
        <!DOCTYPE TS>
        <TS version="2.1" language="is">
        <context>
            <name>Main</name>
            <message>
                <source>Open</source>
                <translation>Opna</translation>
            </message>
        </context>
        </TS>
        """

  Rule: The authoring tools

    Background:
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item { id: root; width: 10 }
        """
      And the authoring tools are connected with the capabilities "fs"
      And the author saves the file "Main.qml" as soon as it is read next:
        """qml
        import QtQuick
        Item { id: root; width: 10; visible: false }
        """

    Scenario: An edit is not made in a file saved after it was read
      When the agent calls the tool "qml_edit_apply" with:
        """json
        {"path": "Main.qml", "write": true, "edit": {"op": "set_binding", "object": {"id": "root"}, "name": "width", "value": "20"}}
        """
      Then the agent is refused with "internal"
      And the refusal mentions "`Main.qml` cannot be written: it was changed after it was read, and is left with that change; run this again"
      And the file "Main.qml" is:
        """qml
        import QtQuick
        Item { id: root; width: 10; visible: false }
        """

    Scenario: A file saved after it was read is not laid out
      When the agent calls the tool "qml_format" with:
        """json
        {"paths": ["Main.qml"], "write": true}
        """
      Then the answer's "/written" is 0
      And the answer's "/files/0/status" is "refused"
      And the answer's "/files/0/diagnostics/0/message" is "cannot be written: it was changed after it was read, and is left with that change; run this again"
      And the file "Main.qml" is:
        """qml
        import QtQuick
        Item { id: root; width: 10; visible: false }
        """
