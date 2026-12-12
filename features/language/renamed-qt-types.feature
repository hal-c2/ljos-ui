# Sources:
#   docs/DIALECT.md (§4.23: `.ljos` and `.qml` files; §6: the compat pass and the names it writes)
#   https://doc.qt.io/qt-6/qml-qtquick-hoverhandler.html
#   https://doc.qt.io/qt-6/qml-qtquick-taphandler.html
#   https://doc.qt.io/qt-6/qml-qtquick-mousearea.html
#   https://doc.qt.io/qt-6/qml-qtqml-qtobject.html
#   https://github.com/hal-c2/ljos-ui/issues/1179
# The names are Ljós's own and the checker is Ljós's: Qt has nothing to compare them with.
# The renames are the ones `ljos migrate` writes (crates/qml_compat).
# A column the checker reports counts the characters of the line as it is in the file, and a file
# given here is written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: A `.ljos` file that names a Qt type Ljós renamed is told Ljós's name
  Someone who writes Qt Quick by habit writes `HoverHandler` in a `.ljos`
  file, where Ljós's API calls the handler `Hover`. The file does not have
  the Qt name, and the check says so as for any other unknown type, and
  names what Ljós calls it: the same name `ljos migrate` writes in its
  place.

  Scenario Outline: A `.ljos` file that writes <qt> is told Ljós calls it <ljos>
    Given the file "Main.ljos":
      """ljos
      import Ljos.Ui
      Item {
        <qt> {}
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.ljos:3:9: error: `<qt>` is not a type of anything the file imports; Ljós calls this `<ljos>` [unknown-type]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """

    Examples:
      | qt           | ljos        |
      | HoverHandler | Hover       |
      | TapHandler   | Tap         |
      | MouseArea    | PointerArea |
      | QtObject     | Object      |

  Scenario: A name that is Ljós's own is not told a Qt rename of it
    `Drag` is Qt's name of what Ljós calls `DragSource`, and Ljós's own name
    of the handler Qt calls `DragHandler`. A file that writes it where it is
    not a type is not told to write `DragSource`.
    Given the file "Main.ljos":
      """ljos
      import Ljos.Core as Core
      Core.Object {
        Core.Drag {}
      }
      """
    When the files are checked
    Then the check reports:
      """
      Main.ljos:3:9: error: `Core.Drag` is not a type of anything the file imports [unknown-type]
      1 files, 1 errors, 0 warnings
      ljos: 1 errors
      """
