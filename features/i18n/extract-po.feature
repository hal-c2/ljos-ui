# Sources:
#   docs/ARCHITECTURE.md (§15 Localisation: catalogues, extraction)
#   https://lingui.dev/ref/catalog-formats
#   https://www.gnu.org/software/gettext/manual/html_node/PO-Files.html
#   https://unicode-org.github.io/icu/userguide/format_parse/messages/
# `ljos i18n extract` is Ljós's own; Qt's lupdate reads qsTr, which catalogue-comments.feature covers.

@ljos-only @headless
Feature: ljos i18n extract writes the messages to a PO catalogue
  A translator gets a PO file: each message once, in ICU MessageFormat,
  with where it is used, its context and the note its author left.
  Extracting again keeps every translation, and keeps a translated message
  that left the sources as obsolete, so nothing a translator did is lost.
  The file is the translator's too: what their tools write in it that Ljós
  has no use for, the header's fields and gettext's plural forms, comes back.

  Background:
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string name: "Ada"
        property string hello: t`Hello ${name}`
        property string open: t({ message: "Open", context: "menu", comment: "The File menu" })
      }
      """

  Scenario: Every message is written once, sorted, with where it is used
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr ""

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """

  Scenario: An id and a count are written the way a translator reads them
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property int count: 2
        property string files: plural(count, { one: "# file", other: "# files" })
        property string home: t({ id: "nav.home", message: "Home" })
      }
      """
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #. js-lingui-explicit-id
      #. Default: Home
      #: Main.ljos:6
      msgid "nav.home"
      msgstr ""

      #: Main.ljos:5
      msgid "{count, plural, one {# file} other {# files}}"
      msgstr ""
      """

  Scenario: Extracting again keeps translations and keeps a gone one as obsolete
    Given the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Hello {name}"
      msgstr "Halló {name}"

      msgid "Save"
      msgstr "Vista"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command prints:
      """
      is.po: 2 messages, 1 new, 1 translated, 1 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr "Halló {name}"

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""

      #~ msgid "Save"
      #~ msgstr "Vista"
      """

  Scenario: What a translator's tools wrote in the header comes back
    Ljós sets the language and the character set, which say what it writes,
    and adds what its own header has. The rest is the translator's.
    Given the file "is.po":
      """po
      # Icelandic translation of the app.
      #
      # Copyright (C) 2026 The translators
      msgid ""
      msgstr ""
      "Project-Id-Version: app 1.2\n"
      "PO-Revision-Date: 2026-12-01 10:00+0000\n"
      "Last-Translator: A Translator\n"
      "Language-Team: Icelandic\n"
      "Language: is\n"
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Plural-Forms: nplurals=2; plural=(n%10!=1 || n%100==11);\n"

      msgid "Hello {name}"
      msgstr "Halló {name}"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the file "is.po" is:
      """po
      # Icelandic translation of the app.
      #
      # Copyright (C) 2026 The translators
      msgid ""
      msgstr ""
      "Project-Id-Version: app 1.2\n"
      "PO-Revision-Date: 2026-12-01 10:00+0000\n"
      "Last-Translator: A Translator\n"
      "Language-Team: Icelandic\n"
      "Language: is\n"
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Plural-Forms: nplurals=2; plural=(n%10!=1 || n%100==11);\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr "Halló {name}"

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 0

  Scenario: The plural forms of gettext's messages come back
    Whether the message is in the sources or left them.
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item { property string rows: t`%d row` }
      """
    And the file "is.po":
      """po
      msgid "%d file"
      msgid_plural "%d files"
      msgstr[0] "%d skrá"
      msgstr[1] "%d skrár"

      #, c-format
      msgid "%d row"
      msgid_plural "%d rows"
      msgstr[0] "%d röð"
      msgstr[1] "%d raðir"
      """
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:3
      #, c-format
      msgid "%d row"
      msgid_plural "%d rows"
      msgstr[0] "%d röð"
      msgstr[1] "%d raðir"

      #~ msgid "%d file"
      #~ msgid_plural "%d files"
      #~ msgstr[0] "%d skrá"
      #~ msgstr[1] "%d skrár"
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 0

  Scenario: The words a fuzzy translation was made for come back
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item { property string rows: t`%d row` }
      """
    And the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      #, fuzzy, c-format
      #| msgid "%d line"
      msgid "%d row"
      msgid_plural "%d rows"
      msgstr[0] "%d röð"
      msgstr[1] "%d raðir"

      #, fuzzy
      #~| msgid "%d paged"
      #~ msgid "%d page"
      #~ msgid_plural "%d pages"
      #~ msgstr[0] "%d síða"
      #~ msgstr[1] "%d síður"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:3
      #, fuzzy, c-format
      #| msgid "%d line"
      msgid "%d row"
      msgid_plural "%d rows"
      msgstr[0] "%d röð"
      msgstr[1] "%d raðir"

      #, fuzzy
      #~| msgid "%d paged"
      #~ msgid "%d page"
      #~ msgid_plural "%d pages"
      #~ msgstr[0] "%d síða"
      #~ msgstr[1] "%d síður"
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 0

  Scenario: A blank line in a catalogue ends no message, as gettext reads it
    Given the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      # Ask before changing this one

      msgid "Hello {name}"

      msgstr "Halló {name}"

      # The end of the file
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command prints:
      """
      is.po: 2 messages, 1 new, 1 translated, 0 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      # Ask before changing this one
      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr "Halló {name}"

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """

  Scenario: A catalogue that leaves out a plural form is not written over
    Given the file "is.po":
      """po
      msgid "%d file"
      msgid_plural "%d files"
      msgstr[0] "%d skrá"
      msgstr[2] "%d skrár"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command exits with status 1
    And the command's output mentions "`msgstr[2]` is not the next plural form"
    And the file "is.po" is:
      """po
      msgid "%d file"
      msgid_plural "%d files"
      msgstr[0] "%d skrá"
      msgstr[2] "%d skrár"
      """

  Scenario: A renamed placeholder keeps its translation, and extracting says so
    Given the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Hello {who}"
      msgstr "Halló {who}"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command prints:
      """
      is.po: "Hello {who}" is now "Hello {name}": its translation follows the renamed placeholder
      is.po: 2 messages, 1 new, 1 translated, 0 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr "Halló {name}"

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """

  Scenario: A message whose words changed too is not taken for a rename
    Given the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Hi {who}"
      msgstr "Hæ {who}"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command prints:
      """
      is.po: 2 messages, 2 new, 0 translated, 1 obsolete
      """

  Scenario: The check fails when the catalogue is behind the sources
    Given the author has run "ljos i18n extract . -o is.po --language is"
    And the file "Main.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string bye: t`Goodbye`
      }
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 1
    And the command's output mentions "is.po is behind the sources: 1 new, 2 gone"

  Scenario: A file that takes t from the prelude gives its messages, and its catalogue is current
    Given the file "Main.ljos":
      """ljos
      Item {
        property string name: "Ada"
        property string hello: t`Hello ${name}`
      }
      """
    And the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Hello {name}"
      msgstr "Halló {name}"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command prints:
      """
      is.po: 1 messages, 0 new, 1 translated, 0 obsolete
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 0

  Scenario: A file without the prelude has Ljós's messages only where it imports them
    Given the file "Bare.ljos":
      """ljos
      pragma Prelude: none
      import Ljos.Ui
      Item {
        property string bare: t`Bare`
      }
      """
    And the file "Asked.ljos":
      """ljos
      pragma Prelude: none
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string asked: t`Asked`
      }
      """
    And the file "Plain.qml":
      """qml
      import QtQuick
      Item {
        property string plain: t`Plain`
      }
      """
    # Two are of the Main.ljos every scenario starts with, one of Asked.ljos.
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the command prints:
      """
      is.po: 3 messages, 3 new, 0 translated, 0 obsolete
      """
    And the file "is.po" mentions "Asked"

  Scenario: A file that does not parse whole takes nothing out of the catalogue, and extracting fails
    Given the file "Main.ljos":
      """ljos
      Item {
        property string hello: t`Hello`
        property string open: t`Open`
        property string close: t`Close` +
      }
      """
    And the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Close"
      msgstr "Loka"

      msgid "Hello"
      msgstr "Halló"

      msgid "Save"
      msgstr ""
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command exits with status 1
    And the command's output mentions "Main.ljos: 1 syntax error(s); messages in the parts that did not parse are missing"
    And the command's output mentions "is.po: 2 messages, 1 new, 1 translated, 0 obsolete"
    And the command's output mentions "1 file(s) did not parse whole, so is.po may lack messages; nothing was taken out of it"
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      msgid "Close"
      msgstr "Loka"

      #: Main.ljos:2
      msgid "Hello"
      msgstr "Halló"

      #: Main.ljos:3
      msgid "Open"
      msgstr ""

      msgid "Save"
      msgstr ""
      """

  Scenario: What a translator noted and where a message was found stay while a file does not parse whole
    Given the file "Main.ljos":
      """ljos
      Item {
        property string hello: t`Hello`
        property string again: t`Hello` +
      }
      """
    # It has moved up in this file, which can be read whole.
    And the file "Card.ljos":
      """ljos
      Item {
        property string hello: t`Hello`
      }
      """
    And the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      #: Main.ljos:2 Main.ljos:3 Card.ljos:4
      msgid "Hello"
      msgstr "Halló"

      # Ask Jón first
      #~ msgid "Draft"
      #~ msgstr ""
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command exits with status 1
    And the command's output mentions "is.po: 1 messages, 0 new, 1 translated, 1 obsolete"
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Card.ljos:2 Main.ljos:2 Main.ljos:3
      msgid "Hello"
      msgstr "Halló"

      # Ask Jón first
      #~ msgid "Draft"
      #~ msgstr ""
      """

  # QML takes any name for a signal's parameter. The handler's script is a function, where `in` is no name.
  Scenario: A handler whose script does not parse keeps its translation
    Given the file "Main.ljos":
      """ljos
      Item {
        signal moved(at: int, in: string)
        onMoved: console.log(t`Moved`)
      }
      """
    And the file "is.po":
      """po
      msgid ""
      msgstr ""
      "Language: is\n"

      msgid "Moved"
      msgstr "Fært"
      """
    When the author runs "ljos i18n extract . -o is.po"
    Then the command exits with status 1
    And the command's output mentions "1 file(s) did not parse whole, so is.po may lack messages; nothing was taken out of it"
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      msgid "Moved"
      msgstr "Fært"
      """

  Scenario: The check fails where a file does not parse whole, and says which
    Given the author has run "ljos i18n extract . -o is.po --language is"
    And the file "Main.ljos":
      """ljos
      Item {
        property string name: "Ada"
        property string hello: t`Hello ${name}`
        property string open: t({ message: "Open", context: "menu", comment: "The File menu" }) +
      }
      """
    When the author runs "ljos i18n extract . -o is.po --check"
    Then the command exits with status 1
    And the command's output mentions "Main.ljos: 1 syntax error(s)"
    And the command's output mentions "is.po cannot be checked: 1 file(s) did not parse whole"
    And the command's output does not mention "gone"

  Scenario: A template has every message and no translation
    Given the file "is.po":
      """po
      msgid "Hello {name}"
      msgstr "Halló {name}"

      msgid "Save"
      msgstr "Vista"
      """
    When the author runs "ljos i18n extract . -o messages.pot"
    Then the file "messages.pot" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr ""

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """

  Scenario: A module's messages are extracted, and qsTr calls are left to their own catalogue
    Given the file "greeting.ts":
      """ts
      import { t } from "@ljos/core";

      export function greet(name: string): string {
        return t`Hi ${name}`;
      }
      """
    And the file "Old.qml":
      """qml
      import QtQuick
      Item {
        property string quit: qsTr("Quit")
      }
      """
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the command prints:
      """
      1 qsTr call(s) go to a .ts catalogue: ljos migrate rewrites them as t messages
      is.po: 3 messages, 3 new, 0 translated, 0 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr ""

      #: greeting.ts:4
      msgid "Hi {name}"
      msgstr ""

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """

  Scenario: A choice the file does not take from Ljós is a value of the message, as the program reads it
    Given the file "count.ts":
      """ts
      import { t } from "@ljos/core";

      function plural(n: number): string {
        return String(n);
      }

      export function files(n: number): string {
        return t`${plural(n)} files`;
      }
      """
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the command prints:
      """
      is.po: 3 messages, 3 new, 0 translated, 0 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr ""

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""

      #: count.ts:8
      msgid "{0} files"
      msgstr ""
      """

  Scenario: A t the script declares itself is its own, and no message is extracted from it
    Given the file "Local.ljos":
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        function shout() {
          const t = (parts) => parts.join("").toUpperCase()
          return t`Not a message`
        }
        function quiet(t) {
          return t`Nor this`
        }
        property string kept: t`Kept`
      }
      """
    When the author runs "ljos i18n extract . -o is.po --language is"
    Then the command prints:
      """
      is.po: 3 messages, 3 new, 0 translated, 0 obsolete
      """
    And the file "is.po" is:
      """po
      msgid ""
      msgstr ""
      "MIME-Version: 1.0\n"
      "Content-Type: text/plain; charset=UTF-8\n"
      "Content-Transfer-Encoding: 8bit\n"
      "Language: is\n"
      "X-Generator: ljos i18n extract\n"

      #: Main.ljos:5
      msgid "Hello {name}"
      msgstr ""

      #: Local.ljos:11
      msgid "Kept"
      msgstr ""

      #. The File menu
      #: Main.ljos:6
      msgctxt "menu"
      msgid "Open"
      msgstr ""
      """
