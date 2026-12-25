# Sources:
#   docs/DIALECT.md (§4.3.1 No Qt in a file of Ljós's API, §4.13 Text, §5.1 Rules)
#   docs/ARCHITECTURE.md (§15 Localisation)
#   https://lingui.dev/ref/macro
# `ljos check` is Ljós's own: there is nothing of Qt's to compare with.

@ljos-only @headless
Feature: Checking translated text
  `ljos check` holds a file of Ljós's API to its own way of translating:
  a message is written out where it is, so a translator gets all of it,
  and `qsTr` is Qt's, for Qt's QML only. A `.po` catalogue in the
  project's `i18n` that lacks a message of the sources is said too: the id
  of a message is its text, so one changed since the last extract shows as
  written, in every language.

  Scenario: qsTr in a file of Ljós's API names the tagged template
    Given the file "Title.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string title: qsTr("Open")
      }
      """
    When the files are checked
    Then the check reports:
      """
      Title.ljos:4:26: error: `qsTr` is Qt's: use t`…` (Ljos.Core) [qt-tr]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A text marked for later is written with msg by hand
    Given the file "Later.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string later: QT_TR_NOOP("Later")
      }
      """
    When the files are checked
    Then the check reports:
      """
      Later.ljos:4:26: error: `QT_TR_NOOP` is Qt's: write msg`…` (Ljos.Core) and translate it with t(…) where it is shown [qt-tr]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A form that is not written out cannot be translated
    Given the file "Files.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property int count: 2
        property string many: "# files"
        property string files: plural(count, { one: "# file", other: many })
      }
      """
    When the files are checked
    Then the check reports:
      """
      Files.ljos:6:64: error: a form of `plural` is translated as written, so it is a string or a template, not `many` [i18n-literal]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

  Scenario: A count and the words around it are one message
    Given the file "Ago.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property int minutes: 5
        property string ago: minutes + " " + t`minutes ago`
      }
      """
    When the files are checked
    Then the check reports:
      """
      Ago.ljos:5:24: warning: a translated text joined to another value is two messages: write one, t`${minutes} minutes ago` [i18n-concat]
      1 files, 0 errors, 1 warnings
      """

  Scenario: A module's own t joined to another value is two messages too
    Given the file "Main.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import "greet.ts" as Greet
      Item {
        property string hello: Greet.greet("Ada")
      }
      """
    And the file "greet.ts" without its indentation:
      """ts
      import { t } from "@ljos/core"
      export function greet(name: string): string { return t`Hello ` + name }
      """
    When the files are checked
    Then the check reports:
      """
      greet.ts:2:54: warning: a translated text joined to another value is two messages: write one, t`Hello ${name}` [i18n-concat]
      2 files, 0 errors, 1 warnings
      """

  Scenario: Forms without other are an error
    Given the file "Role.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string role: "admin"
        property string label: select(role, { admin: "Administrator" })
      }
      """
    When the files are checked
    Then the check reports the lines:
      """
      Role.ljos:5:39: error: the forms of `select` need `other`, the form shown when none matches [i18n-other]
      """

  Scenario: A catalogue that lacks a message of the sources is a warning that names it
    Given the file "Main.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string who: "Ada"
        property string greeting: t`Hello ${who}`
      }
      """
    And the file "i18n/is.po" without its indentation:
      """po
      msgid "Hello {name}"
      msgstr "Halló {name}"
      """
    When the files are checked
    Then the check reports:
      """
      i18n/is.po:1:1: warning: lacks 1 of the application's messages ("Hello {who}"); `ljos i18n extract` adds them [catalogue-lacks]
      1 files, 0 errors, 1 warnings
      """

  Scenario: A catalogue that lacks a message of a file that takes t from the prelude is a warning too
    Given the file "Main.ljos" without its indentation:
      """ljos
      Item {
        property string who: "Ada"
        property string greeting: t`Hello ${who}`
      }
      """
    And the file "i18n/is.po" without its indentation:
      """po
      msgid "Hello {name}"
      msgstr "Halló {name}"
      """
    When the files are checked
    Then the check reports:
      """
      i18n/is.po:1:1: warning: lacks 1 of the application's messages ("Hello {who}"); `ljos i18n extract` adds them [catalogue-lacks]
      1 files, 0 errors, 1 warnings
      """

  Scenario: A catalogue that does not read is a warning at its line, and the others are still checked
    Given the file "Main.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string who: "Ada"
        property string greeting: t`Hello ${who}`
      }
      """
    And the file "i18n/de.po" without its indentation:
      """po
      msgid "Hello {who}"
      msgstr "Hallo {who}
      """
    And the file "i18n/is.po" without its indentation:
      """po
      msgid "Hello {name}"
      msgstr "Halló {name}"
      """
    When the files are checked
    Then the check reports:
      """
      i18n/de.po:2:1: warning: the catalogue does not read (expected a string in double quotes), so what it lacks is not known [catalogue-lacks]
      i18n/is.po:1:1: warning: lacks 1 of the application's messages ("Hello {who}"); `ljos i18n extract` adds them [catalogue-lacks]
      1 files, 0 errors, 2 warnings
      """

  Scenario: A message a catalogue has without a translation is not lacking
    Given the file "Main.ljos" without its indentation:
      """ljos
      import Ljos.Ui
      import Ljos.Core
      Item {
        property string greeting: t`Open`
      }
      """
    And the file "i18n/is.po" without its indentation:
      """po
      msgid "Open"
      msgstr ""
      """
    When the files are checked
    Then the check reports:
      """
      1 files, 0 errors, 0 warnings
      """
