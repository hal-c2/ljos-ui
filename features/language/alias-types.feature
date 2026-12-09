# Sources:
#   docs/DIALECT.md §4.4 (the checker reads the types of the table, and what a file declares)
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#property-aliases
#   https://github.com/hal-c2/ljos-ui/issues/1181
# The checker is Ljós's own: Qt has nothing to compare it with. Qt's documentation says an alias
# property "has the same type as the property it refers to", and an alias of an id refers to the
# object, so what a script reads through the alias is what it reads through the id.
# A column the checker reports counts the characters of the line as it is in the file, and a file
# given here is written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: A property alias has the type of what it refers to
  A component gives the item inside it to the outside with
  `property alias thing: inner`. What a script reads through the alias is
  what it reads through the id: a member the item has is read as its type,
  and one it does not have is the same error, so a binding built on a name
  the item lacks is found before the program runs.

  Background:
    Given the file "Thing.ljos":
      """ljos
      import Ljos.Ui
      Item {
        readonly property int parts: 2
      }
      """

  Rule: A member read through an alias of an object is checked as one read through its id

    Scenario: A member the item lacks, read through an alias in its own file, is reported
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias thing: inner
          readonly property bool viaAlias: root.thing.partCount > 1
          readonly property bool direct: inner.partCount > 1
          Thing { id: inner }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:5:55: error: `partCount` has no type: a Thing has no member of that name [ts-no-any]
        Main.ljos:6:48: error: `partCount` has no type: a Thing has no member of that name [ts-no-any]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

    Scenario: A member the item lacks, read through another component's alias, is reported
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property alias thing: inner
          Thing { id: inner }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          readonly property bool many: holder.thing.partCount > 1
          Holder { id: holder }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:53: error: `partCount` has no type: a Thing has no member of that name [ts-no-any]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A member the item lacks, read through an alias in a function, is reported
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias thing: inner
          function many(): boolean { return root.thing.partCount > 1 }
          Thing { id: inner }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:5:56: error: `partCount` has no type: a Thing has no member of that name [ts-no-any]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A member the item has, read through an alias, is read as its type
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias thing: inner
          readonly property bool many: root.thing.parts > 1
          Thing { id: inner }
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    Scenario: A member the item lacks, read through an alias of an alias, is reported
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias first: root.second
          property alias second: inner
          readonly property bool many: root.first.partCount > 1
          Thing { id: inner }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:6:51: error: `partCount` has no type: a Thing has no member of that name [ts-no-any]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: Aliases that name each other are let by
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias first: root.second
          property alias second: root.first
          readonly property bool many: root.first.partCount > 1
          Thing {}
        }
        """
      When the files are checked
      Then the check reports:
        """
        2 files, 0 errors, 0 warnings
        """

    Scenario: An alias of a name nothing has is let by
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias thing: missing
          readonly property bool many: root.thing.partCount > 1
          Thing {}
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:4:11: error: `missing` is not an id in this component [unknown-alias-target]
        Main.ljos:4:33: error: `missing` has no type: it is not in scope [ts-no-any]
        2 files, 2 errors, 0 warnings
        ljos: 2 errors
        """

  Rule: An alias of a property has that property's type

    Scenario: A member a number lacks, read through an alias of a number, is reported
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          property alias count: inner.parts
          readonly property bool long: root.count.length > 1
          Thing { id: inner }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:5:51: error: `length` has no type: a number has no member of that name [ts-no-any]
        2 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: A member a number lacks, read through another component's alias of a property its item declares, is reported
      Given the file "Holder.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property alias count: inner.size
          Item {
            id: inner
            property int size: 2
          }
        }
        """
      And the file "Main.ljos":
        """ljos
        import Ljos.Ui
        Item {
          readonly property bool long: holder.count.length > 1
          Holder { id: holder }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.ljos:3:53: error: `length` has no type: a number has no member of that name [ts-no-any]
        3 files, 1 errors, 0 warnings
        ljos: 1 errors
        """
