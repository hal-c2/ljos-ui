# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-menubar.html
#   https://www.w3.org/WAI/ARIA/apg/patterns/menubar/
#   docs/DIALECT.md (section 4.16)
# On Qt the keyboard reaches a menu bar only through its open menus
# (features/controls/menu-bar-item.feature), and so it does on a bar of
# Ljos.Controls.Basic. The bar of Ljós's own style is one stop of the tab
# chain with the keys of WAI-ARIA's menubar pattern, so these scenarios
# run on Ljós only.

@ljos-only
Feature: The menu bar of Ljós's own style takes the keyboard
  WAI-ARIA's menubar pattern makes a bar one stop of the tab chain. The
  bar with the keyboard highlights one of its items: Left and Right go
  from one to the next, around the ends, Home and End to the first and
  the last, and Down, Return, Enter and Space open its menu on its first
  item, Up on its last. The bar of Ljos.Controls says menubarKeys; a bar
  of an application's own may say it too.

  Rule: The bar is one stop of the tab chain, its items one after another

    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Item {
          width: 400; height: 300
          Column {
            Button { objectName: "before"; text: "Before"; focus: true }
            MenuBar {
              objectName: "bar"
              width: 400
              delegate: MenuBarItem { objectName: text.toLowerCase() }
              Menu {
                title: "File"
                MenuItem { text: "New" }
                MenuItem { text: "Open" }
                MenuItem { text: "Close" }
              }
              Menu { title: "Edit"; MenuItem { text: "Cut" } }
              Menu { title: "View"; MenuItem { text: "Zoom" } }
            }
          }
        }
        """

    Scenario: Tab goes to the bar and highlights its first item
      When the user presses "Tab"
      Then the property "activeFocus" of "bar" is true
      And the property "highlighted" of "file" is true
      And the property "highlighted" of "edit" is false
      And the property "menu.visible" of "file" is false

    Scenario Outline: <keys> highlight the <item> item
      When the user presses "Tab"
      And the user presses "<first>"
      And the user presses "<second>"
      Then the property "highlighted" of "<item>" is true
      And the property "menu.visible" of "file" is false

      Examples:
        | keys         | first | second | item |
        | Right, Right | Right | Right  | view |
        | Right, Left  | Right | Left   | file |
        | Left, Right  | Left  | Right  | file |
        | Left, Left   | Left  | Left   | edit |
        | End, Home    | End   | Home   | file |
        | Home, End    | Home  | End    | view |

    Scenario: Right goes from the last item to the first
      When the user presses "Tab"
      And the user presses "End"
      And the user presses "Right"
      Then the property "highlighted" of "file" is true
      And the property "highlighted" of "view" is false

    Scenario: Tab leaves the bar, and no item is highlighted
      When the user presses "Tab"
      And the user presses "Shift+Tab"
      Then the property "activeFocus" of "before" is true
      And the property "highlighted" of "file" is false

    Scenario: Tab comes back to the item the bar highlighted last
      When the user presses "Tab"
      And the user presses "Right"
      And the user presses "Shift+Tab"
      And the user presses "Tab"
      Then the property "activeFocus" of "bar" is true
      And the property "highlighted" of "edit" is true
      And the property "highlighted" of "file" is false

    Scenario Outline: <key> with a modifier is not the bar's, and the highlight stays
      When the user presses "Tab"
      And the user presses "<key>"
      Then the property "highlighted" of "file" is true
      And the property "highlighted" of "<other>" is false
      And the property "menu.visible" of "file" is false

      Examples:
        | key        | other |
        | Ctrl+Right | edit  |
        | Alt+Left   | view  |
        | Meta+End   | view  |
        | Alt+Down   | edit  |

  Rule: The keys open the menu of the highlighted item

    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Item {
          width: 400; height: 300
          Column {
            Button { objectName: "before"; text: "Before"; focus: true }
            MenuBar {
              objectName: "bar"
              width: 400
              delegate: MenuBarItem { objectName: text.toLowerCase() }
              Menu {
                title: "File"
                MenuItem { text: "New" }
                MenuItem { text: "Open" }
                MenuItem { text: "Close" }
              }
              Menu { title: "Edit"; MenuItem { text: "Cut" } }
              Menu { title: "View"; MenuItem { text: "Zoom" } }
            }
          }
        }
        """

    Scenario Outline: <key> opens the menu on its first item
      When the user presses "Tab"
      And the user presses "<key>"
      Then the property "menu.visible" of "file" is true
      And the property "menu.activeFocus" of "file" is true
      And the property "menu.currentIndex" of "file" is 0

      Examples:
        | key    |
        | Down   |
        | Return |
        | Enter  |
        | Space  |

    Scenario: Up opens the menu on its last item
      When the user presses "Tab"
      And the user presses "Up"
      Then the property "menu.visible" of "file" is true
      And the property "menu.currentIndex" of "file" is 2

    Scenario: Right in an open menu opens the next on its first item
      When the user presses "Tab"
      And the user presses "Down"
      And the user presses "Right"
      Then the property "menu.visible" of "file" is false
      And the property "menu.visible" of "edit" is true
      And the property "menu.currentIndex" of "edit" is 0

    Scenario: Escape closes the menu, and the bar has its item again
      When the user presses "Tab"
      And the user presses "Right"
      And the user presses "Down"
      And the user presses "Escape"
      Then the property "menu.visible" of "edit" is false
      And the property "activeFocus" of "bar" is true
      And the property "highlighted" of "edit" is true
      And the property "highlighted" of "file" is false

  Rule: The keys pass over what is not shown

    Background:
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls
        Item {
          width: 400; height: 300
          Column {
            Button { objectName: "before"; text: "Before"; focus: true }
            MenuBar {
              objectName: "bar"
              width: 400
              delegate: MenuBarItem {
                objectName: text.toLowerCase()
                visible: text !== "File"
              }
              Menu { title: "File"; MenuItem { text: "New" } }
              Menu {
                title: "Edit"
                MenuItem { text: "Cut"; visible: false }
                MenuItem { text: "Copy" }
                MenuItem { text: "Paste" }
              }
              Menu { title: "View"; MenuItem { text: "Zoom" } }
            }
          }
        }
        """

    Scenario: Tab highlights the first item that is shown
      When the user presses "Tab"
      Then the property "highlighted" of "edit" is true
      And the property "highlighted" of "file" is false

    Scenario Outline: <keys> go around the item that is not shown
      When the user presses "Tab"
      And the user presses "<first>"
      And the user presses "<second>"
      Then the property "highlighted" of "<item>" is true
      And the property "highlighted" of "file" is false

      Examples:
        | keys         | first | second | item |
        | Right, Right | Right | Right  | edit |
        | End, Home    | End   | Home   | edit |
        | Left, Left   | Left  | Left   | edit |

    Scenario: Right in the last open menu opens the first that is shown
      When the user presses "Tab"
      And the user presses "End"
      And the user presses "Down"
      And the user presses "Right"
      Then the property "menu.visible" of "view" is false
      And the property "menu.visible" of "file" is false
      And the property "menu.visible" of "edit" is true

    Scenario: Down opens a menu on its first item that is shown
      When the user presses "Tab"
      And the user presses "Down"
      Then the property "menu.visible" of "edit" is true
      And the property "menu.currentIndex" of "edit" is 1

  Rule: The pointer leaving does not take the keyboard's highlight away

    Scenario: The item the pointer left stays highlighted while the bar has the keyboard
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 300
          Button { objectName: "before"; text: "Before"; focus: true; y: 200 }
          MenuBar {
            objectName: "bar"
            width: 400
            padding: 0; leftPadding: 0; rightPadding: 0; spacing: 0
            delegate: MenuBarItem { objectName: text.toLowerCase(); width: 60 }
            Menu { title: "File"; MenuItem { text: "New" } }
            Menu { title: "Edit"; MenuItem { text: "Cut" } }
          }
        }
        """
      When the user presses "Tab"
      And the user moves the pointer to 90, 10
      And the user moves the pointer to 350, 120
      And the user presses "Down"
      Then the property "menu.visible" of "edit" is true
      And the property "menu.visible" of "file" is false

  Rule: A bar that does not say menubarKeys keeps to its open menus

    Scenario: The keys do not highlight an item of a bar of Ljos.Controls.Basic
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Item {
          width: 400; height: 300
          MenuBar {
            objectName: "bar"
            width: 400
            focus: true
            delegate: MenuBarItem { objectName: text.toLowerCase() }
            Menu { title: "File"; MenuItem { text: "New" } }
            Menu { title: "Edit"; MenuItem { text: "Cut" } }
          }
        }
        """
      When the user presses "Right"
      And the user presses "Down"
      Then the property "highlighted" of "file" is false
      And the property "menu.visible" of "file" is false
