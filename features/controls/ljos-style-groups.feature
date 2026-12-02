# Sources:
#   docs/DIALECT.md (§4.16 the controls)
#   docs/site/controls/overview.md (Ljos.Controls.Basic has the same controls)
#   https://www.w3.org/WAI/ARIA/apg/patterns/tabs/
#   https://www.w3.org/WAI/WCAG22/Understanding/focus-appearance.html
#   https://doc.qt.io/qt-6.11/qml-qtquick-scaleanimator.html (the scale reads its old value until the animator ends)
# Ljós's own style is Ljós's: Qt has no Ljos.Controls to compare it with, so
# every scenario is `@ljos-only`. The colours expected are those
# crates/ljos_design/src/roles.rs derives from white, black and #0066cc.

@ljos-only
Feature: Ljós's own style: tabs, cards, popovers, split buttons and empty states
  Beside the single controls, Ljos.Controls has the parts an app is laid
  out with: a strip of tabs, a card that groups things on the surface, a
  popover that opens beside what it belongs to, a split button that pairs
  an action with a menu of its other options, and an empty state for a
  view with nothing to show yet. They are drawn with the same Theme as the
  other controls, and Ljos.Controls.Basic has each of them under the same
  name, drawn as the Basic style would, so a file moves between the two by
  its import alone.

  Rule: A tab is as wide as what it says, and the current one is raised and heavier

    Scenario: A strip of two tabs
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 400; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          TabBar {
            objectName: "bar"; width: 400
            TabButton { objectName: "threads"; text: "Threads" }
            TabButton { objectName: "files"; text: "Files" }
          }
        }
        """
      Then the property "height" of "bar" is 36
      And the property "height" of "threads" is 28
      And the property "x" of "threads" is 0
      And the property "width" of "threads" is at most 80
      And the property "width" of "files" is at most 60
      And the property "background.radius" of "threads" is 6
      When 200 milliseconds pass
      Then the property "background.color" of "threads" is "#ededed"
      And the property "background.color" of "files" is "#00000000"
      And the property "font.pixelSize" of "files" is 12
      When the user clicks the "tab" "Files"
      And 200 milliseconds pass
      Then the property "currentIndex" of "bar" is 1
      And the property "background.color" of "files" is "#ededed"

    Scenario: A key that brings the focus to a tab shows its ring
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 400; height: 120
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          TabBar {
            TabButton { objectName: "threads"; text: "Threads"; focusPolicy: FocusPolicy.Strong }
          }
        }
        """
      Then the property "visible" of "focusRing" is false
      When the user presses "Tab"
      Then the property "visualFocus" of "threads" is true
      And the property "visible" of "focusRing" is true
      And the property "border.color" of "focusRing" is "#0066cc"

    Scenario: Tabs that do not fit end at the strip's edge
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 120
          TabBar {
            objectName: "bar"; width: 120
            TabButton { text: "Threads" }
            TabButton { text: "Files" }
            TabButton { text: "Settings" }
          }
        }
        """
      Then the property "clip" of "bar" is true
      And the property "width" of "bar" is 120

  Rule: A card groups things on the surface

    Scenario: What is put in a card is inside its padding
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 320; height: 200
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Card {
            objectName: "card"
            Label { objectName: "body"; text: "Two files changed" }
          }
        }
        """
      Then the property "padding" of "card" is 12
      And the property "background.radius" of "card" is 12
      And the property "background.color" of "card" is "#f5f5f5"
      And the property "background.border.width" of "card" is 1
      And the property "x" of "body" is 0
      And the property "contentItem.x" of "card" is 12

  Rule: A popover opens beside what it belongs to

    Scenario Outline: A popover on the <edge> edge of its button opens <where>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          Button {
            id: anchor; x: <x>; y: <y>; width: 80; text: "Filter"
            onClicked: pop.open()
            Popover {
              id: pop; objectName: "pop"; edge: <edge>
              width: 120; height: 60
            }
          }
          property real popX: pop.x
          property real popY: pop.y
        }
        """
      When the user clicks the "button" "Filter"
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "popX" of "root" is <px>
      And the property "popY" of "root" is <py>

      # The window is 400 by 400, as the root is.
      Examples:
        | edge        | x  | y   | where                                      | px | py  |
        | Edge.Bottom | 20 | 20  | below it                                   | 0  | 32  |
        | Edge.Top    | 20 | 200 | above it                                   | 0  | -64 |
        | Edge.Right  | 20 | 20  | after it                                   | 84 | 0   |
        | Edge.Bottom | 20 | 360 | above it, as the window has no room below  | 0  | -64 |

    # The room on each side, and the gap, are the window's, wherever the
    # button is drawn and whatever its ancestors' scale; the margins the
    # popover keeps from the window's edges are not room.
    @api-QtQuick.Controls.Popup.margins
    Scenario Outline: A popover <how> opens <where>
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          Item {
            width: 200; height: 200; scale: <scale>; transformOrigin: Item.TopLeft
            Button {
              x: <x>; y: <y>; width: 60; height: 20; text: "Filter"
              Popover { id: pop; objectName: "pop"; width: 100; height: <height>; margins: <margins> }
            }
          }
          property real popX: pop.x
          property real popY: pop.y
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "popX" of "root" is <px>
      And the property "popY" of "root" is <py>

      # The window is 400 by 400, as the root is. Scaled, the button is at
      # 300 to 340 in the window, and the popover 4 above it is at -52 in
      # the button's terms.
      Examples:
        | how                     | scale | x   | y   | height | margins | where                                       | px | py   |
        | under a scaled ancestor | 2     | 10  | 150 | 100    | 8       | above it, as the window has 56 below        | 0  | -52  |
        | with margins            | 1     | 200 | 250 | 120    | 12      | above it, as 114 is left below its margins  | 0  | -124 |
        | with room below         | 1     | 200 | 20  | 100    | 0       | below it                                    | 0  | 24   |

    # The room is the window's and the popover is drawn in the window: its
    # place is measured in the top of its parent chain, past the root, the
    # window's own content, which no scale of the root's scales. So a root
    # scaled up is measured as it is drawn: scaled by 2, the button
    # is at 300 to 340 in a window 400 high, the popover has 48 below it
    # and goes above, 4 over the button, at 196, which is -52 in the
    # button's terms. The answers are where the popover is drawn, where
    # the button is, and the gap left between them.
    @api-QtQuick.Controls.Popup.margins
    Scenario: A popover under a root scaled up opens on the side the window has room on
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400; scale: 2; transformOrigin: Item.TopLeft
          Button {
            id: filter; x: 10; y: 150; width: 60; height: 20; text: "Filter"
            Popover { id: pop; objectName: "pop"; width: 100; height: 100; margins: 8 }
          }
          property real popY: pop.y
          property var got: []
          function measure() {
            const shown = pop.background.mapToItem(null, -pop.background.x, -pop.background.y)
            const box = filter.mapToItem(null, 0, 0, filter.width, filter.height)
            got = [Math.round(shown.y), Math.round(box.y), Math.round(box.y - shown.y - pop.height)]
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "popY" of "root" is -52
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [196, 300, 4]

    # Its place is found again when a transform of an ancestor changes, as
    # when the ancestor's position or scale does, and it is drawn there:
    # the last answers are where it is drawn against where the button is,
    # in the window.
    @api-QtQuick.Item.transform
    Scenario: A popover follows its button when a transform of an ancestor moves it
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          property real shift: 0
          Item {
            width: 400; height: 400
            transform: Translate { y: root.shift }
            Button {
              id: filter; x: 10; y: 300; width: 60; height: 20; text: "Filter"
              Popover { id: pop; objectName: "pop"; width: 100; height: 100 }
            }
          }
          property real popY: pop.y
          property var got: []
          function measure() {
            const shown = pop.background.mapToItem(root, -pop.background.x, -pop.background.y)
            const box = filter.mapToItem(root, 0, 0, filter.width, filter.height)
            got = [pop.visible, Math.round(shown.x - box.x), Math.round(shown.y - box.y)]
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "popY" of "root" is -104
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [true, 0, -104]
      When the property "shift" of "root" is set to -200
      And 200 milliseconds pass
      Then the property "popY" of "root" is 24
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [true, 0, 24]

    # An animator moves what is drawn alone: the scale reads 1 until it
    # ends, as in Qt, and the room is measured where `mapToItem` says the
    # button is. Told its end, the popover is placed again. The animator is
    # running before the popover opens. The last answers are where it is
    # drawn against where the button is, in the window: 4 below the button
    # as the scale reads 1, 4 above it (100 high) once it reads 2.
    @api-QtQuick.ScaleAnimator
    Scenario: A popover opened while an ancestor's ScaleAnimator runs is placed by the scale it reads, and again when the animator ends
      Given the QML:
        """qml
        import QtQuick
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          Item {
            id: grows
            width: 200; height: 200; transformOrigin: Item.TopLeft
            ScaleAnimator { objectName: "grower"; target: grows; from: 1; to: 2; duration: 1000 }
            Button {
              id: filter; x: 10; y: 150; width: 60; height: 20; text: "Filter"
              Popover { id: pop; objectName: "pop"; width: 100; height: 100; margins: 8 }
            }
          }
          property real grown: grows.scale
          property real popY: pop.y
          property var got: []
          function measure() {
            const shown = pop.background.mapToItem(root, -pop.background.x, -pop.background.y)
            const box = filter.mapToItem(root, 0, 0, filter.width, filter.height)
            got = [pop.visible, Math.round(shown.x - box.x), Math.round(shown.y - box.y)]
          }
        }
        """
      When the method "start" of "grower" is called
      And 100 milliseconds pass
      Then the property "running" of "grower" is true
      And the property "grown" of "root" is 1
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "grown" of "root" is 1
      And the property "popY" of "root" is 24
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [true, 0, 24]
      When 1000 milliseconds pass
      Then the property "grown" of "root" is 2
      And the property "popY" of "root" is -52
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [true, 0, -104]

    # The room is measured where `mapToItem` says the button is, and the
    # popover is put where its place maps to, perspective and all, as Qt
    # puts a popup: at the start of the box the turned button fills, 4
    # below it. The first two answers hold the place against `x` and `y`,
    # the last two against the button.
    @api-QtQuick.Rotation.axis
    Scenario: A popover under an ancestor turned in perspective is where its place maps to
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          Item {
            x: 100; y: 100; width: 200; height: 200
            transform: Rotation { angle: 50; axis { x: 0; y: 1; z: 0 } origin.x: 100; origin.y: 100 }
            Button {
              id: filter; x: 20; y: 20; width: 60; height: 20; text: "Filter"
              Popover { id: pop; objectName: "pop"; width: 100; height: 60 }
            }
          }
          property var got: []
          function measure() {
            const shown = pop.background.mapToItem(root, -pop.background.x, -pop.background.y)
            const meant = filter.mapToItem(root, pop.x, pop.y)
            const box = filter.mapToItem(root, 0, 0, filter.width, filter.height)
            got = [Math.round(shown.x - meant.x), Math.round(shown.y - meant.y),
                   Math.round(shown.x - box.x), Math.round(shown.y - (box.y + box.height + 4))]
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [0, 0, 0, 0]

    # A perspective that sends the button's line x = -1 to infinity draws
    # the 19-wide button 95 wide, so the popover goes 4 beyond, at the
    # button's 99, and both are 20 in from the window's corner, inside the
    # popover's margins. The window's point a pixel further on is on that
    # horizon and maps back to no point of the button's, but the popover is
    # not put there: its place is kept.
    Scenario: A popover beside a parent in perspective is put at its place though a pixel on is past the horizon
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          width: 400; height: 400
          Item {
            x: 20; y: 20
            transform: Matrix4x4 { matrix: Qt.matrix4x4(100, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 1, 0, 0, 1) }
            Button {
              width: 19; height: 20; text: "F"
              Popover { objectName: "pop"; edge: Qt.RightEdge; width: 100; height: 60 }
            }
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "x" of "pop" is 99
      And the property "y" of "pop" is 0

    # Scaled to nothing, the parent has no point of its own where the
    # popover is: each of them is drawn at the one point it is shrunk to.
    # The popover keeps its parent's corner rather than take the window's
    # point it is placed at for one of the parent's, even with no gap, where
    # that point is the one the parent is shrunk to.
    @api-QtQuick.Item.scale
    Scenario Outline: A popover <with> under an ancestor scaled to nothing keeps its parent's corner
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 400
          Item {
            x: 100; y: 100; width: 200; height: 200; scale: 0
            Button {
              width: 60; height: 20; text: "Filter"
              Popover { objectName: "pop"; width: 100; height: 100; gap: <gap> }
            }
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "x" of "pop" is 0
      And the property "y" of "pop" is 0

      Examples:
        | with           | gap |
        | with its gap   | 4   |
        | with no gap    | 0   |

    # Scaled close to nothing, the parent still has a point of its own where
    # the popover goes, far out in its own terms, as its pixels are so
    # small: the popover is drawn its gap below the speck the button is
    # drawn as, inside the window. Scaled so far that its transforms have no
    # inverse, it is as if scaled to nothing: the popover keeps its parent's
    # corner, which is drawn at that speck. The answers are where it is
    # drawn against the button, and whether it is drawn inside the window.
    @api-QtQuick.Item.scale
    Scenario Outline: A popover with gap <gap> under an ancestor scaled to <scale> is drawn by the speck it is shrunk to
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 400
          Item {
            x: 100; y: 100; width: 200; height: 200; scale: <scale>
            Button {
              id: filter; width: 60; height: 20; text: "Filter"
              Popover { id: pop; objectName: "pop"; width: 100; height: 100; gap: <gap> }
            }
          }
          property var got: []
          function measure() {
            const shown = pop.background.mapToItem(root, -pop.background.x, -pop.background.y)
            const box = filter.mapToItem(root, 0, 0, filter.width, filter.height)
            got = [Math.round(shown.x - box.x), Math.round(shown.y - box.y - box.height),
                   shown.x >= 0 && shown.y >= 0 && shown.x + pop.width <= root.width
                   && shown.y + pop.height <= root.height]
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      When the method "measure" of "root" is called
      Then the property "got" of "root" is <got>

      Examples:
        | scale | gap | got            |
        | 0.001 | 4   | [0, 4, true]   |
        | 0.001 | 0   | [0, 0, true]   |
        | 1e-7  | 4   | [0, 4, true]   |
        | 1e-7  | 0   | [0, 0, true]   |
        | 1e-9  | 4   | [0, 0, true]   |
        | 1e-9  | 0   | [0, 0, true]   |

    # A popup placed by its `x` and `y` keeps them there, as no point of the
    # parent's is where it is drawn.
    @api-QtQuick.Controls.Popup.x
    Scenario: A popup under an ancestor scaled to nothing keeps the place it is given
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 400
          Item {
            x: 100; y: 100; width: 200; height: 200; scale: 0
            Popup { objectName: "pop"; x: 10; y: 10; width: 50; height: 50 }
          }
        }
        """
      When the method "open" of "pop" is called
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      And the property "x" of "pop" is 10
      And the property "y" of "pop" is 10

    Scenario: A popover fades in on the overlay surface and closes at once
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 300
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          Button {
            x: 20; y: 20; text: "Filter"
            onClicked: pop.visible ? pop.close() : pop.open()
            Popover { id: pop; objectName: "pop"; Label { text: "Only open" } }
          }
          property real fade: pop.opacity
          function hide() { pop.close() }
        }
        """
      When the user clicks the "button" "Filter"
      Then the property "fade" of "root" is within 0.15 of 0
      When 200 milliseconds pass
      Then the property "fade" of "root" is 1
      And the property "dim" of "pop" is false
      When the method "hide" of "root" is called
      Then the property "visible" of "pop" is false

    Scenario: Escape closes a popover that holds only text
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 300
          Button {
            x: 20; y: 20; text: "Filter"
            onClicked: pop.open()
            Popover { id: pop; objectName: "pop"; Label { text: "Only open" } }
          }
        }
        """
      When the user clicks the "button" "Filter"
      And 200 milliseconds pass
      Then the property "visible" of "pop" is true
      When the user presses "Escape"
      Then the property "visible" of "pop" is false

  Rule: A split button pairs an action with a menu of its other options

    Scenario: The action's half runs it and the chevron's opens the menu below
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 300
          property string said: ""
          SplitButton {
            id: split; objectName: "split"; x: 20; y: 20
            text: "Run"
            onClicked: root.said += "run "
            onMenuRequested: root.said += "menu "
            menu: Menu {
              objectName: "options"
              MenuItem { text: "Run all" }
            }
          }
        }
        """
      Then the property "height" of "split" is 28
      And the accessibility tree has a "button" named "More Run options"
      When the user clicks the "button" "Run"
      Then the property "said" of "root" is "run "
      When the user clicks the "button" "More Run options"
      And 200 milliseconds pass
      Then the property "said" of "root" is "run menu "
      And the property "visible" of "options" is true
      And the property "y" of "options" is 32

    Scenario: A split button made wider keeps its menu under the chevron and is all action up to the seam
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 300
          property real menuEnd: options.x + options.width
          SplitButton {
            objectName: "split"; x: 20; y: 20
            text: "Run"
            menu: Menu {
              id: options; objectName: "options"
              MenuItem { text: "Run all" }
            }
          }
        }
        """
      When the user clicks the "button" "More Run options"
      And 200 milliseconds pass
      And the property "width" of "split" is set to 240
      Then the property "menuEnd" of "root" is 240
      And the property "width" of "action" is at least 200

    Scenario: A menu taken away while open stays under the chevron
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 400; height: 300
          property real menuEnd: options.x + options.width
          SplitButton {
            objectName: "split"; x: 20; y: 20
            text: "Run"
            menu: Menu {
              id: options; objectName: "options"
              MenuItem { text: "Run all" }
            }
          }
        }
        """
      When the user clicks the "button" "More Run options"
      And 200 milliseconds pass
      And the property "menu" of "split" is set to null
      And the property "width" of "split" is set to 240
      Then the property "menuEnd" of "root" is 240

    Scenario: A compact split button shows its icon alone and is still named
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 400; height: 300
          SplitButton { objectName: "split"; x: 20; y: 20; text: "Add"; iconName: "plus"; compact: true }
        }
        """
      Then the accessibility tree has a "button" named "Add"
      And the property "width" of "split" is at most 64

  Rule: An empty state says why a view is empty and what to do

    Scenario: The main action is filled and each says it was chosen
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          id: root; objectName: "root"
          width: 480; height: 320
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          property string said: ""
          EmptyState {
            objectName: "empty"
            title: "No threads yet"
            description: "Start one to talk to an agent."
            actionText: "New thread"
            secondaryActionText: "Import"
            onActionTriggered: root.said += "new "
            onSecondaryActionTriggered: root.said += "import "
          }
        }
        """
      Then the property "background.color" of "action" is "#0066cc"
      And the property "color" of "tile" is "#ffffff"
      When the user clicks the "button" "New thread"
      And the user clicks the "button" "Import"
      Then the property "said" of "root" is "new import "

    @api-QtQuick.Controls.Control.availableWidth @api-QtQuick.Item.implicitWidth
    Scenario Outline: The text of an empty state <how> <fits>
      Given the QML:
        """qml
        import QtQuick
        import <module>
        Item {
          id: root; objectName: "root"
          width: 480; height: 320
          EmptyState {
            id: empty; objectName: "empty"; <width>
            title: "A title that is a good deal wider than two hundred pixels"
            description: "A description that is a good deal wider than two hundred pixels, and wraps"
          }
          function part(item, name) {
            for (const child of item.children) {
              if (child.objectName === name) return child
              const found = part(child, name)
              if (found) return found
            }
            return null
          }
          property var got: []
          function measure() {
            got = [part(empty.contentItem, "title").width - empty.availableWidth,
                   part(empty.contentItem, "description").width - empty.availableWidth,
                   empty.availableWidth, empty.implicitWidth]
          }
        }
        """
      When the method "measure" of "root" is called
      Then the property "got" of "root" is <got>

      # 360 is the width an empty state's text is kept to; Basic pads it by 12.
      Examples:
        | module               | how                             | width      | fits                                                | got                |
        | Ljos.Controls        | narrower than its text          | width: 200 | is as wide as it, and it asks for its text's width  | [0, 0, 200, 360]   |
        | Ljos.Controls        | as wide as it asks              |            | is as wide as it asks                               | [0, 0, 360, 360]   |
        | Ljos.Controls.Basic  | of Basic narrower than its text | width: 200 | is as wide as it, and it asks for its text's width  | [0, 0, 176, 384]   |
        | Ljos.Controls.Basic  | of Basic as wide as it asks     |            | is as wide as it asks                               | [0, 0, 360, 384]   |

    Scenario: An error shows a warning, in the warning colour
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls
        Item {
          width: 480; height: 320
          Component.onCompleted: {
            Theme.canvas = "#ffffff"
            Theme.text = "#000000"
            Theme.accent = "#0066cc"
          }
          EmptyState { objectName: "empty"; status: "error"; title: "Could not load" }
        }
        """
      Then the property "name" of "glyph" is "circle-alert"
      And the property "color" of "glyph" is not "#000000"

    Scenario: While loading the icon turns
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 480; height: 320
          EmptyState { objectName: "empty"; status: "loading"; title: "Loading threads" }
        }
        """
      When 400 milliseconds pass
      Then the property "name" of "glyph" is "circle-dashed"
      And the property "rotation" of "glyph" is at least 30

    Scenario: With reduced motion the icon pulses instead of turning
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 480; height: 320
          EmptyState { objectName: "empty"; status: "loading"; title: "Loading threads" }
        }
        """
      When 400 milliseconds pass
      Then the property "rotation" of "glyph" is 0
      And the property "opacity" of "glyph" is at most 0.9

    Scenario: When loading ends the icon stands upright again
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 480; height: 320
          EmptyState { objectName: "empty"; status: "loading"; title: "Loading threads" }
        }
        """
      When 400 milliseconds pass
      And the property "status" of "empty" is set to "error"
      Then the property "name" of "glyph" is "circle-alert"
      And the property "rotation" of "glyph" is 0
      And the property "opacity" of "glyph" is 1

    Scenario: With reduced motion, when loading ends the icon is whole again
      Given the system setting "reduced motion" is true
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls
        Item {
          width: 480; height: 320
          EmptyState { objectName: "empty"; status: "loading"; title: "Loading threads" }
        }
        """
      When 400 milliseconds pass
      And the property "status" of "empty" is set to "error"
      Then the property "rotation" of "glyph" is 0
      And the property "opacity" of "glyph" is 1

  Rule: Every one of them passes the design audit

    Scenario Outline: Tabs, a card, a split button and an empty state in <scheme> have nothing to report
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 560; height: 420; color: Theme.canvas
          Column {
            x: 16; y: 16; spacing: 12
            TabBar {
              TabButton { text: "Threads" }
              TabButton { text: "Files" }
            }
            Card {
              Label { text: "Two files changed" }
            }
            SplitButton { text: "Run"; iconName: "chevron-right" }
            EmptyState {
              title: "No threads yet"
              description: "Start one to talk to an agent."
              actionText: "New thread"
              secondaryActionText: "Import"
            }
          }
        }
        """
      Then the design audit finds nothing

      Examples:
        | scheme |
        | light  |
        | dark   |

    Scenario Outline: A popover that has faded in, in <scheme>, has nothing to report
      Given the system setting "color scheme" is "<scheme>"
      And the QML:
        """qml
        import QtQuick
        import Ljos.Controls
        Rectangle {
          width: 480; height: 400; color: Theme.canvas
          Button {
            x: 16; y: 16; text: "Filter"
            Popover {
              // A popover is a dialog to a reader, so it is named.
              Accessible.name: "Filters"
              Component.onCompleted: open()
              Column {
                spacing: 8
                CheckBox { text: "Only open" }
                CheckBox { text: "Mine"; checked: true }
              }
            }
          }
        }
        """
      When 200 milliseconds pass
      Then the design audit finds nothing

      Examples:
        | scheme |
        | light  |
        | dark   |

  Rule: Ljos.Controls.Basic has each of them, drawn as the Basic style would

    Scenario: A file moves to Basic's look by its import alone
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 480; height: 400
          property string said: ""
          Column {
            TabBar { objectName: "bar"; TabButton { objectName: "threads"; text: "Threads"; iconName: "folder" } TabButton { text: "Files" } }
            Card { objectName: "card"; Label { text: "Two files changed" } }
            SplitButton {
              objectName: "split"; text: "Run"; iconName: "chevron-right"
              onClicked: root.said += "run "; onMenuRequested: root.said += "menu "
            }
            EmptyState {
              objectName: "empty"; status: "loading"; title: "No threads yet"
              actionText: "New thread"; onActionTriggered: root.said += "new "
            }
            Button { text: "Filter"; Popover { objectName: "pop"; edge: Edge.Right } }
          }
        }
        """
      Then the property "background.radius" of "card" is 0
      And the property "padding" of "card" is 12
      And the property "background.radius" of "pop" is 0
      And the property "edge" of "pop" is 4
      And the property "iconName" of "threads" is "folder"
      When the user clicks the "button" "Run"
      And the user clicks the "button" "More Run options"
      And the user clicks the "button" "New thread"
      Then the property "said" of "root" is "run menu new "

    # Wider than it asks for, its two buttons are set against its start,
    # and its menu opens against the chevron's far edge from there: the
    # chevron's right edge, or its left one when mirrored.
    # Both menus fit the 400-wide window, so neither is moved back inside it.
    @api-QtQuick.LayoutMirroring.enabled
    Scenario Outline: A Basic split button made wider, <how>, opens its menu against its chevron
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic as QB
        import Ljos.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 400; height: 300
          LayoutMirroring.enabled: <mirrored>
          LayoutMirroring.childrenInherit: true
          SplitButton {
            id: split; width: 400; text: "Run"
            menu: QB.Menu { id: options; objectName: "options"; width: 120; QB.MenuItem { text: "Run all" } }
          }
          function part(i, name) { for (const k of i.children) { if (k.objectName === name) return k; const f = part(k, name); if (f) return f } return null }
          property var got: []
          function measure() {
            const more = part(split.contentItem, "more"), at = more.mapToItem(split, 0, 0).x
            got = [split.mirrored, Math.round(split.mirrored ? options.x - at : options.x + options.width - at - more.width)]
          }
        }
        """
      When the user clicks the "button" "More Run options"
      And 200 milliseconds pass
      Then the property "visible" of "options" is true
      When the method "measure" of "root" is called
      Then the property "got" of "root" is [<mirrored>, 0]

      Examples:
        | how           | mirrored |
        | left to right | false    |
        | mirrored      | true     |

    Scenario: An error with no title says so in words, as Basic has no icons
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Item {
          width: 480; height: 320
          EmptyState { objectName: "empty"; status: "error" }
        }
        """
      Then the property "text" of "title" is "Something went wrong"
