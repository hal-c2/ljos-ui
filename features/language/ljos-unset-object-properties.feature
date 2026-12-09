# Sources:
#   docs/DIALECT.md (§4.23: `.ljos` and `.qml` files; ts-no-null; ts-assign-type)
#   https://www.typescriptlang.org/docs/handbook/2/narrowing.html
# `.ljos` files are Ljós's own: Qt reads none, so there is nothing to compare with. A `.qml` file's unset
# object property stays null, as Qt has it (qualified-property-types.feature).
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: An object property a `.ljos` file declares with no value is undefined
  Ljós's API has one absence, `undefined`, and no `null`. A property of
  an object type that a `.ljos` file declares without a value holds no
  object, so it reads `undefined`, and the checker types it as the type
  or `undefined`: a script compares it with `undefined` before it reads
  a member of it, and may give it `undefined` back. One declared with a
  value, or `required`, always holds an object, and is the type alone.
  An object property of a type takes `undefined` too, which empties it,
  so an unset one can be handed on.

  Rule: An unset object property reads `undefined`

    Scenario: An object property declared with no value is undefined
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property Item target
          property bool empty: target === undefined
        }
        """
      Then the property "empty" of "root" is true
      And the log has no warnings

    Scenario: Giving it `undefined` back empties it again
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property Item target
          property bool empty: target === undefined
          Item { id: other }
          function pick() { target = other }
          function clear() { target = undefined }
        }
        """
      When the method "pick" of "root" is called
      Then the property "empty" of "root" is false
      When the method "clear" of "root" is called
      Then the property "empty" of "root" is true
      And the log has no warnings

    Scenario: Another file's unset object property is undefined where it is used
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item { property Item target }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          Holder { id: holder }
          property bool empty: holder.target === undefined
        }
        """
      Then the property "empty" of "root" is true
      And the log has no warnings

    Scenario: An unset object property given to an object property of a type leaves it empty
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          property Item target
          Item { objectName: "pick"; parent: target }
        }
        """
      Then the property "parent" of "pick" is null
      And the log has no warnings

    Scenario: Giving an object property of a type `undefined` empties it
      Given the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"
          Item { id: pick; objectName: "pick" }
          function drop() { pick.parent = undefined }
        }
        """
      When the method "drop" of "root" is called
      Then the property "parent" of "pick" is null
      And the log has no warnings

  Rule: The checker types an unset object property as the type or `undefined`

    Scenario: A member of an unset object property is read only after a comparison
      Given the file "Picker.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item target
          property string name: target.objectName
        }
        """
      When the files are checked
      Then the check reports:
        """
        Picker.ljos:4:33: error: `target` may be undefined: compare it with `undefined` first [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A compared unset object property is read, and given `undefined` back
      Given the file "Picker.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Item target
          property string name: target === undefined ? "" : target.objectName
          function clear() { target = undefined }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Another file's unset object property is the type or `undefined` too
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item { property Item target }
        """
      And the file "Picker.ljos":
        """ljos
        import Ljos.Ui
        Item {
          Holder { id: holder }
          property string name: holder.target.objectName
        }
        """
      When the files are checked
      Then the check reports:
        """
        Picker.ljos:4:33: error: `holder.target` may be undefined: compare it with `undefined` first [ts-assign-type]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: An object property declared with a value is never undefined
      Given the file "Picker.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: picker
          property Item target: picker
          property string name: target.objectName
          function clear() { target = undefined }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Picker.ljos:6:39: error: `target` is an Item; this gives it undefined [ts-assign-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
