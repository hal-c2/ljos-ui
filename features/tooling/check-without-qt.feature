# Sources:
#   https://doc.qt.io/qt-6/qtqml-syntax-imports.html
#   https://doc.qt.io/qt-6/qmlvaluetypes.html
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-layout.html
#   docs/ARCHITECTURE.md sections 5.5 (the type description feeds the compiler) and 19.3, and decision D1
# `ljos check` is Ljós's own program: Qt has nothing to compare it with.
# A build reads QML against a table of types. Where a table of Qt's types was generated from a
# local Qt it is that one; a build without Qt reads against what Ljós's own types declare. What is
# not tagged here holds of both builds. `@no-qt-table` is what only the second says, and a build
# with Qt's table does not run it; `@qt-table` is what only the first says. A member Qt's table does
# not list is an error, as Qt fails to load the file; one Ljós's own table does not list is a
# warning, as that table may lack what Qt has. A run has only what Ljós has, so in either build it
# refuses a file that gives a value a member it does not have
# (features/language/value-members-in-files.feature). A name an object's type does not have stops
# the run only with Qt's table (features/language/unknown-members.feature).
# A reported column counts the characters of the line as it is in the file, and a file given here is
# written with the eight spaces it is indented by: the first visible column is 9.

@ljos-only @headless
Feature: Checking files on a machine that has no Qt
  Ljós reads QML by what its own types declare, so `ljos check` knows
  the types Ljós implements, their properties, signals and enums on a
  machine where Qt was never installed. What it cannot know there is
  whether a name it has never heard of is a type of Qt's, and it says so.

  Rule: The types Ljós implements are known with their members

    Scenario: A rectangle with a text in it has nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          width: 200; height: 100
          border.width: 2
          Text {
            anchors.centerIn: parent
            text: "Halló"
            font.bold: true
            horizontalAlignment: Text.AlignHCenter
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Controls in a layout have nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts
        ColumnLayout {
          spacing: 4
          Label { text: "Name" }
          TextField { id: name; Layout.fillWidth: true; placeholderText: "Jón" }
          Button {
            text: "Greet"
            Layout.alignment: Qt.AlignRight
            onClicked: console.log(name.text)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # Qt has `Easing` in QtQml, which QtQuick brings.
    Scenario: An easing curve in a file that imports QtQml alone has nothing to report
      Given the file "Main.qml":
        """qml
        import QtQml
        import QtQml as M
        QtObject {
          property int dotted: Easing.OutCubic
          property int named: M.Easing.OutCubic
          property int read: M["Easing"]["OutCubic"]
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: What is given through the content item of a view or a window is looked up on an item
      Given the file "Main.qml":
        """qml
        import QtQuick
        Window {
          contentItem.z: 2
          ListView {
            anchors.fill: parent
            contentItem.z: 1
            contentItem.opacity: 0.5
            contentItem.onZChanged: console.log(contentItem.z)
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A model with its rows and a handler of another object's signal have nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Timer { id: tick; interval: 1000; running: true }
          Connections { target: tick; function onTriggered() { console.log(rows.count) } }
          ListModel {
            id: rows
            ListElement { name: "Anna"; age: 31 }
          }
          Repeater { model: rows; Text { text: name } }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: What a state changes is looked up on the object it changes
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          id: root
          property real sliderWidth: 1
          Rectangle { id: box }
          states: State {
            name: "wide"
            PropertyChanges { target: root; sliderWidth: 5; z: 3 }
            PropertyChanges { target: box; color: "red"; restoreEntryValues: false }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    @no-qt-table
    Scenario: What a state changes that its object does not have is a warning of that object's
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Rectangle { id: box }
          states: State {
            name: "wide"
            PropertyChanges { target: box; colr: "red" }
          }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:6:44: warning: `colr` is not a property of `Rectangle`; did you mean `color`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    @qt-table
    Scenario: A misspelt property of a button is an error where Qt's table lists its members
      Given the file "Main.qml":
        """qml
        import QtQuick.Controls
        Button {
          txt: "Greet"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `txt` is not a property of `Button`; did you mean `text`? [unknown-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @no-qt-table
    Scenario: A misspelt property of a button is a warning where Ljós's own table describes it
      Given the file "Main.qml":
        """qml
        import QtQuick.Controls
        Button {
          txt: "Greet"
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: warning: `txt` is not a property of `Button`; did you mean `text`? [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    @qt-table
    Scenario: A part a font does not have is an error where Qt's table lists its members
      Given the file "Main.qml":
        """qml
        import QtQuick
        Text {
          font.sparkle: true
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `sparkle` is not a property of `font` [unknown-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @no-qt-table
    Scenario: A part a font does not have is a warning where Ljós's own table describes it
      Given the file "Main.qml":
        """qml
        import QtQuick
        Text {
          font.sparkle: true
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: warning: `sparkle` is not a property of `font` [unknown-property]
        1 files, 0 errors, 1 warnings
        """

    @qt-table
    Scenario Outline: <what> that is not there is an error where Qt's table lists the members
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property rect area
          property font label
          Text { id: title }
          <given>
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:6:<column>: error: <said> [unknown-property]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

      Examples:
        | what                      | given                                                       | column | said                                                                                                                     |
        | A part of a rect          | area.sparkle: 1                                             | 11     | `sparkle` is not a property of `area`                                                                                    |
        | A part in a group         | label { sparkle: 1 }                                        | 19     | `sparkle` is not a property of `label`                                                                                   |
        | A Behavior on such a part | Behavior on label.sparkle { NumberAnimation { } }           | 11     | Cannot assign to non-existent property "sparkle" of `label`                                                              |
        | A part a state changes    | states: State { PropertyChanges { title.font.sparkle: 1 } } | 45     | Cannot assign to non-existent property "sparkle" of `title.font`                                                         |
        | A part of a font's number | label.pixelSize.sparkle: 1                                  | 11     | Invalid grouped property access: `label.pixelSize` of `label.pixelSize.sparkle` is a `int`, which has no members to give |
        | A member of a list        | data.sparkle: 1                                             | 11     | Invalid grouped property access: `data` of `data.sparkle` is a `list`, which has no members to give                      |
        | A name on the way         | current.text: 1                                             | 11     | `current` is not a property of `Item`                                                                                    |

    @no-qt-table
    Scenario Outline: <what> that is not there is a warning where only Ljós's own table says so
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          property rect area
          property font label
          Text { id: title }
          <given>
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:6:<column>: warning: <said> [unknown-property]
        1 files, 0 errors, 1 warnings
        """

      Examples:
        | what                      | given                                                       | column | said                                                                                                                                              |
        | A part of a rect          | area.sparkle: 1                                             | 11     | `sparkle` is not a property of `area`                                                                                                             |
        | A part in a group         | label { sparkle: 1 }                                        | 19     | `sparkle` is not a property of `label`                                                                                                            |
        | A Behavior on such a part | Behavior on label.sparkle { NumberAnimation { } }           | 11     | Cannot assign to non-existent property "sparkle" of `label` in Ljós's table of types                                                              |
        | A part a state changes    | states: State { PropertyChanges { title.font.sparkle: 1 } } | 45     | Cannot assign to non-existent property "sparkle" of `title.font` in Ljós's table of types                                                         |
        | A part of a font's number | label.pixelSize.sparkle: 1                                  | 11     | Invalid grouped property access: `label.pixelSize` of `label.pixelSize.sparkle` is a `int`, which has no members to give in Ljós's table of types |
        | A member of a list        | data.sparkle: 1                                             | 11     | Invalid grouped property access: `data` of `data.sparkle` is a `list`, which has no members to give in Ljós's table of types                      |
        | A name on the way         | current.text: 1                                             | 11     | `current` is not a property of `Item`                                                                                                             |

    # Qt: Non-existent attached object.
    @qt-table
    Scenario Outline: <what> given by the name of a type that attaches nothing is an error with Qt's table
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Layouts as L
        Item {
          <given>
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:11: error: <said> [<kind>]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

      Examples:
        | what                                  | given                             | said                                                                                                                     | kind             |
        | What a layout has                     | RowLayout.fillWidth: true         | `RowLayout.fillWidth` is not a property; did you mean `Layout.fillWidth`? `RowLayout` attaches nothing                   | unknown-property |
        | What a layout has, through its module | L.RowLayout.fillWidth: true       | `L.RowLayout.fillWidth` is not a property; did you mean `L.Layout.fillWidth`? `L.RowLayout` attaches nothing             | unknown-property |
        | A handler of such a name              | RowLayout.onFillWidthChanged: { } | `RowLayout.onFillWidthChanged` handles no signal; did you mean `Layout.onFillWidthChanged`? `RowLayout` attaches nothing | unknown-signal   |
        | What a positioner's items have        | Row.isFirstItem: true             | `Row.isFirstItem` is not a property; did you mean `Positioner.isFirstItem`? `Row` attaches nothing                       | unknown-property |
        | What a view's delegates have          | TreeView.view: null               | `TreeView.view` is not a property; did you mean `TableView.view`? `TreeView` attaches nothing                            | unknown-property |
        | What nothing attaches                 | Item.x: 1                         | `Item.x` is not a property: `Item` attaches nothing                                                                      | unknown-property |
        | A handler below such a name           | RowLayout.deep.onSparkle: { }     | `RowLayout.deep.onSparkle` is not a property: `RowLayout` attaches nothing                                               | unknown-property |
        | A name below a handler                | RowLayout.onSparkle.deep: 1       | `RowLayout.onSparkle.deep` is not a property: `RowLayout` attaches nothing                                               | unknown-property |

    # Ljós builds none of it, so it has nothing to say of a name there, not even that Qt lets no file write the property.
    @qt-table
    Scenario Outline: <what> that Qt's `StackLayout` attaches is no error with Qt's table
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        Item {
          <given>
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

      Examples:
        | what       | given                                   |
        | A handler  | StackLayout.onIsCurrentItemChanged: { } |
        | A property | StackLayout.isCurrentItem: true         |

    @no-qt-table
    Scenario Outline: <what> given by the name of a type that attaches nothing is a warning without Qt's table
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Layouts
        import QtQuick.Layouts as L
        Item {
          <given>
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:11: warning: <said> [<kind>]
        1 files, 0 errors, 1 warnings
        """

      Examples:
        | what                                  | given                             | said                                                                                                                                              | kind             |
        | What a layout has                     | RowLayout.fillWidth: true         | `RowLayout.fillWidth` is not a property; did you mean `Layout.fillWidth`? `RowLayout` attaches nothing in Ljós's table of types                   | unknown-property |
        | What a layout has, through its module | L.RowLayout.fillWidth: true       | `L.RowLayout.fillWidth` is not a property; did you mean `L.Layout.fillWidth`? `L.RowLayout` attaches nothing in Ljós's table of types             | unknown-property |
        | A handler of such a name              | RowLayout.onFillWidthChanged: { } | `RowLayout.onFillWidthChanged` handles no signal; did you mean `Layout.onFillWidthChanged`? `RowLayout` attaches nothing in Ljós's table of types | unknown-signal   |
        | What a positioner's items have        | Row.isFirstItem: true             | `Row.isFirstItem` is not a property: `Row` attaches nothing in Ljós's table of types                                                              | unknown-property |
        | What a view's delegates have          | TreeView.view: null               | `TreeView.view` is not a property; did you mean `TableView.view`? `TreeView` attaches nothing in Ljós's table of types                            | unknown-property |
        | What nothing attaches                 | Item.x: 1                         | `Item.x` is not a property: `Item` attaches nothing in Ljós's table of types                                                                      | unknown-property |
        | A handler below such a name           | RowLayout.deep.onSparkle: { }     | `RowLayout.deep.onSparkle` is not a property: `RowLayout` attaches nothing in Ljós's table of types                                               | unknown-property |
        | A name below a handler                | RowLayout.onSparkle.deep: 1       | `RowLayout.onSparkle.deep` is not a property: `RowLayout` attaches nothing in Ljós's table of types                                               | unknown-property |
        | What Qt's stack attaches              | StackLayout.isCurrentItem: true   | `StackLayout.isCurrentItem` is not a property: `StackLayout` attaches nothing in Ljós's table of types                                            | unknown-property |

    Scenario: A mouse area nobody named is reported as it is with Qt's types
      Given the file "Main.qml":
        """qml
        import QtQuick
        Rectangle {
          MouseArea { anchors.fill: parent; onClicked: parent.color = "tomato" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `MouseArea` reacts to clicks but neither it nor its parent has `Accessible.name`, so assistive technology cannot tell what it does; set `Accessible.role` and `Accessible.name`, or `Accessible.ignored: true` if it is only decoration (docs/design/accessibility.md#a11y-unnamed-interactive) [a11y-unnamed-interactive]
        Main.qml:3:45: warning: `onClicked` on a `MouseArea` in a plain `Rectangle` is the only way to do this, and a keyboard cannot reach it; use a control (`Button`, `ItemDelegate`), or give the item `activeFocusOnTab`, a `Keys` handler and `Accessible.onPressAction` (docs/design/interaction.md#focus-pointer-only) [focus-pointer-only]
        1 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    Scenario: A type of a module the file does not import is no type of the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Button { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `Button` is not a type of anything the file imports [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    Scenario: The models the runner has besides Qt Quick are known with their members
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQml.XmlListModel
        import Qt.labs.folderlistmodel
        Item {
          XmlListModel {
            query: "/rss/channel/item"
            XmlListModelRole { name: "title"; elementName: "title" }
          }
          FolderListModel { nameFilters: ["*.ttf"]; showDirs: false }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  Rule: A name no type has may be a type of Qt's that this build has not heard of

    @no-qt-table
    Scenario: A type no module has is reported with what the build cannot know
      Given the file "Main.qml":
        """qml
        import QtQuick
        Item {
          Sparkle { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:11: error: `Sparkle` is not a type of anything the file imports (this build knows Ljós's own types only: with a table of Qt's types it could tell whether Qt has it) [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

    @no-qt-table
    Scenario: A type of a module of Qt's that Ljós does not implement is reported the same way
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtCharts
        Item {
          ChartView { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:4:11: error: `ChartView` is not a type of anything the file imports (this build knows Ljós's own types only: with a table of Qt's types it could tell whether Qt has it) [unknown-type]
        1 files, 1 errors, 0 warnings
        ljos: 1 errors
        """

  Rule: A type of a module Ljós does not build stands in, and the check says so

    Scenario: The import of a module whose types stand in is a warning
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtLocation
        Item {
          Map { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:2:9: warning: module "QtLocation" is not part of Ljós: its types stand in as empty Items, and what only they have is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    @no-qt-table
    Scenario: A stand-in in one file leaves a name another file lacks told once
      Given the file "Card.qml":
        """qml
        import QtQuick
        Item {
          widht: 10
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick
        import QtLocation
        Item {
          Card { }
          Map { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.qml:3:11: warning: `widht` is not a property of `Item`; did you mean `width`? [unknown-property]
        Main.qml:2:9: warning: module "QtLocation" is not part of Ljós: its types stand in as empty Items, and what only they have is left out [stand-in]
        2 files, 0 errors, 2 warnings
        """

  Rule: Of a module Ljós builds part of, only a type that stands in is a warning, where it is written

    Scenario: A file that uses only the types Ljós builds of such a module has nothing to report
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        import QtQuick3D.AssetUtils
        View3D {
          environment: ExtendedSceneEnvironment { }
          RuntimeLoader { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: Such a type is not one of the module above, and the error names the import that has it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        View3D {
          RuntimeLoader { }
          Node { }
        }
        """
      And the file "Behind.qml":
        """qml
        import QtQuick
        import QtQuick3D as Q
        Q.View3D {
          Q.RuntimeLoader { }
          RuntimeLoader { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Behind.qml:4:11: error: `Q.RuntimeLoader` is not a type of anything the file imports; `import QtQuick3D.AssetUtils` has it [unknown-type]
        Behind.qml:5:11: error: `RuntimeLoader` is not a type of anything the file imports [unknown-type]
        Main.qml:4:11: error: `RuntimeLoader` is not a type of anything the file imports; `import QtQuick3D.AssetUtils` has it [unknown-type]
        2 files, 3 errors, 0 warnings
        ljos: 3 errors
        """

    Scenario: A type of such a module that stands in is told once, where it is first written
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        View3D {
          environment: ExtendedSceneEnvironment { }
          SceneGizmo { }
          SceneGizmo { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:6:11: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A property of such a type is told where its type is written
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          property list<SceneGizmo> gizmos
          property SceneGizmo gizmo
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:25: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A type of such a module reached through its qualifier is told of that module
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers as H
        View3D {
          H.ExtendedSceneEnvironment { }
          H.SceneGizmo { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:6:11: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: What such a type attaches is told where it is written
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          SceneGizmo.enabled: true
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:11: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A script that reads such a type is told where it reads it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          property var mode: SceneGizmo.Mode
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:30: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A script that reads such a type through its qualifier is told where it reads it
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers as H
        Item {
          property var mode: H.SceneGizmo.Mode
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:30: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A signal's parameter of such a type is told where its type is written
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          signal picked(SceneGizmo gizmo)
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:25: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A key of such a type that an Item has too is told where it is read
      # The stand-in is an Item, so `Center` is a key it has and the value
      # is written as a number, not read by a script; the type is still lost.
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          property int origin: SceneGizmo.Center
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:32: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A key of such a type read through its qualifier is told where it is read
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers as H
        Item {
          property int origin: H.SceneGizmo.Center
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:32: warning: `SceneGizmo` of module "QtQuick3D.Helpers" is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A key of an Item read by its own name is no stand-in
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D
        import QtQuick3D.Helpers
        Item {
          property int origin: Item.Center
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    Scenario: A type that may be of a module Ljós has nothing of is told by that module's import
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D.Helpers
        import QtGraphs
        Item {
          SceneGizmo { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:3:9: warning: module "QtGraphs" is not part of Ljós: its types stand in as empty Items, and what only they have is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """

    Scenario: Of two such modules neither known to have the type, the warning names neither
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick3D.Helpers
        import QtQuick3D.AssetUtils
        Item {
          SceneGizmo { }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Main.qml:5:11: warning: `SceneGizmo` is not part of Ljós: it stands in as an empty Item, and what only it has is left out [stand-in]
        1 files, 0 errors, 1 warnings
        """
