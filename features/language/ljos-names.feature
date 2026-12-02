# Sources:
#   docs/DIALECT.md (§4.1: modules; §4.3.1: no `Qt`; §4.27: names a `.ljos` file still has from Qt)
#   https://doc.qt.io/qt-6/qml-qtqml-qtobject.html
#   https://doc.qt.io/qt-6/qt.html (the `Qt` namespace's enums)
#   https://tc39.es/ecma262/#sec-object-constructor
# The names are Ljós's own and Qt's file is the lowering's input: there is nothing to compare with.

@ljos-only @headless @backlog
Feature: A `.ljos` file names nothing for Qt
  `QtObject` is `Object` where a type goes, and a script's `Object` is
  ECMAScript's. The enums Ljós took whole from Qt's namespace are renamed
  where Ljós has a home for them, and those of desktop toolbars are gone from a
  `.ljos` file. A `.qml` file keeps every name.

  Rule: Object is Ljós's type, and a script's Object is ECMAScript's

    Scenario: An Object declaration and Object.keys in one file
      Given the file "Main.ljos":
        """ljos
        Item {
          objectName: "root"
          property Object state: holder
          property int fields: Object.keys({ a: 1, b: 2 }).length
          Object { id: holder; objectName: "holder" }
        }
        """
      When "Main.ljos" is loaded
      Then the property "fields" of "root" is 2
      And the property "state.objectName" of "root" is "holder"

    Scenario: The generated declarations call Ljós's Object LjosObject
      Given the file "Holder.ljos":
        """ljos
        Item { property Object held }
        """
      When the author runs "ljos types --dts Holder.ljos"
      Then the command prints:
        """
        export interface Holder extends Ljos_Ui_Item {
          held: LjosObject | undefined;
        }
        """

  Rule: Qt's enums take Ljós's names

    Scenario: Migrate renames the enums Ljós has a home for
      Given the file "Keys.qml":
        """qml
        import Ljos.Ui
        Item {
          property bool shift: false
          property bool active: Application.state === ApplicationState.Active
          property int first: Locale.Monday
          Keys.onPressed: (e) => shift = (e.modifiers & KeyModifier.Shift) !== 0
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Keys.ljos" is:
        """ljos
        Item {
          property bool shift: false
          property bool active: App.state === App.State.Active
          property int first: Locale.Day.Monday
          Keys.onPressed: (e) => shift = (e.modifiers & Modifier.Shift) !== 0
        }
        """

    Scenario: A desktop toolbar's enum keeps its file `.qml`
      Given the file "Dock.qml":
        """qml
        import Ljos.Ui
        Item {
          property int area: ToolBarArea.LeftToolBarArea
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        kept ./Dock.qml:3:22: `ToolBarArea` belongs to desktop toolbars, which no type of Ljós's API has
        1 files, 0 lowered, 1 kept
        """

    Scenario: A desktop toolbar's enum is not in a `.ljos` file's sight
      Given the file "Dock.ljos":
        """ljos
        Item {
          property int area: ToolBarArea.LeftToolBarArea
        }
        """
      When the files are checked
      Then the check reports:
        """
        Dock.ljos:2:22: error: `ToolBarArea` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
