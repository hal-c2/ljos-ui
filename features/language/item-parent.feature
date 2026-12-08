# Sources:
#   docs/DIALECT.md §4.4 (the checker reads the types of the table, and what a file declares)
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#parent-prop
#   https://doc.qt.io/qt-6/qml-qtquick-item.html#data-prop
#   https://doc.qt.io/qt-6/qml-qtquick-flickable.html#flickableData-prop
#   https://github.com/hal-c2/ljos-ui/issues/1071
# `Ljos.Ui` is Ljós's own module and so is its checker: Qt has nothing to compare them with.
# An Item's `parent` is an Item. An item written straight inside one whose children are its own
# (the type's objects go to Item's `data`) has that one as its parent when it is made, so what that
# one declares is read through `parent`. A Flickable's children go to its content item, so a
# child of one has an Item for its parent, whatever the Flickable declares.
# A column the checker reports counts the characters of the line as it is in the file, and a file
# given here is written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only
Feature: An item reads through `parent` what the item it is written in declares
  A child reads the size of its parent, and what its parent declares
  as well: a column that holds a reason gives it to the text inside
  it. The checker knows the parent is the item the child is written
  in, so the file compiles and the child reads the value.

  Rule: A child written in an item reads that item's own members through `parent`

    Scenario: A text reads the reason its column declares
      Given the QML:
        """ljos
        import Ljos.Ui
        Column {
          objectName: "notes"
          width: 200
          readonly property string why: "not measured"
          Text { objectName: "reason"; width: parent.width; text: parent.why }
        }
        """
      Then the property "text" of "reason" is "not measured"
      And the property "width" of "reason" is 200

    Scenario: A page a Loader shows reads its column's own property and is ready
      Given the file "Notes.ljos":
        """ljos
        import Ljos.Ui
        Column {
          readonly property string why: "not measured"
          Text { objectName: "reason"; text: parent.why }
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        Item {
          objectName: "root"; width: 200; height: 100
          Loader { objectName: "loader"; component: Notes }
        }
        """
      Then the property "status" of "loader" is 1
      And the property "text" of "reason" is "not measured"

    @headless
    Scenario: A script that sets an item's parent gives it any item
      Given the file "Moves.ljos":
        """ljos
        import Ljos.Ui
        Item {
          id: root
          Column {
            readonly property string why: "here"
            Text { id: note; text: parent.why }
          }
          function move(): void { note.parent = root }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: A child whose parent is not the item it is written in reads an Item

    @headless
    Scenario: A child of a flickable has the flickable's content item for its parent
      Given the file "Scroller.ljos":
        """ljos
        import Ljos.Ui
        Flickable {
          readonly property string why: "scrolled"
          Text { text: parent.why }
        }
        """
      When the files are checked
      Then the check reports the lines:
        """
        Scroller.ljos:4:31: error: `why` has no type: an Item has no member of that name [ts-no-any]
        """
