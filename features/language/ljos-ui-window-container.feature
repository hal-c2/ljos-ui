# Sources:
#   docs/DIALECT.md §4.14 (the items whose lowering is "none")
#   https://doc.qt.io/qt-6/qml-qtquick-windowcontainer.html
#   https://doc.qt.io/qt-6/qml-qtquick-window.html
# `Ljos.Ui` is Ljós's own module, so nothing here runs on Qt. WindowContainer is Qt Quick's as it
# is, under the same name: each Ljós file below is a Qt file with its imports changed, and holds
# what features/window/window-container.feature pins for it there (verified on Qt 6.11.2).

@ljos-only
Feature: The window container Ljós's API has as Qt Quick has it
  A WindowContainer is an item that shows another window in its place:
  the window becomes part of the window the container is in, and is as
  large as the container, which is placed and sized as any other item.
  It says the one thing it is in Qt Quick, so Ljós's API has it under the
  same name, and a file written for Qt Quick that uses it is lowered with
  nothing changed for it.

  Rule: A file in Ljós's API has it

    Scenario: A window in a container of Ljós's API is shown, as large as the layout makes the container
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        Window {
          width: 200; height: 100; visible: true
          Window { id: stage; objectName: "stage"; width: 30; height: 25 }
          Row {
            width: 200; height: 100
            Rectangle { implicitWidth: 50; implicitHeight: 100; fill: "gray" }
            WindowContainer {
              objectName: "box"
              window: stage
              Layout.fillWidth: true; Layout.fillHeight: true
            }
          }
        }
        """
      When 100 milliseconds pass
      Then the property "visible" of "stage" is true
      And the property "x" of "box" is 50
      And the property "width" of "stage" is 150
      And the property "height" of "stage" is 100

    Scenario: A container of Ljós's API given no size is as large as its window
      Given the QML:
        """ljos
        import Ljos.Ui
        Window {
          width: 200; height: 100; visible: true
          Window { id: stage; width: 30; height: 25 }
          WindowContainer { objectName: "box"; window: stage }
        }
        """
      When 50 milliseconds pass
      Then the property "width" of "box" is 30
      And the property "height" of "box" is 25

  @headless
  Rule: The check and the migration know it

    Scenario: A file of it has nothing for the check to report
      Given the file "Stage.ljos":
        """ljos
        import Ljos.Ui
        Item {
          property Window shown
          readonly property bool empty: box.window === null
          WindowContainer {
            id: box
            anchors.fill: parent
            window: shown
            onContainedWindowChanged: (w) => console.log(w)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Migrating lowers a file that shows a window in a container
      Given the file "Stage.qml" without its indentation:
        """qml
        import Ljos.Ui
        import QtQuick as Q

        Item {
            Q.WindowContainer { anchors.fill: parent }
        }
        """
      When the files are migrated and checked
      Then the check reports:
        """
        lowered Stage.qml (2 edits)
        renamed Stage.qml to Stage.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        1 files, 0 errors, 0 warnings
        """
      And the migrated file "Stage.ljos" is:
        """ljos
        import Ljos.Ui

        Item {
            WindowContainer { anchors.fill: parent }
        }
        """
