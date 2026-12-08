# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textarea.html#scrollable-textarea
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textarea.html#flickable-attached-prop
#   https://doc.qt.io/qt-6/qml-qtquick-controls-scrollview.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: A TextArea attached to a Flickable keeps its background in place
  A TextArea that is the one item of a ScrollView, or that a Flickable
  holds in `TextArea.flickable`, is attached to that Flickable. Its
  background moves out of the area into the Flickable and fills it,
  inside the area's insets, behind what scrolls. So a capped box keeps
  its border all the way round while the text scrolls inside it. The
  area itself fills the Flickable, as wide as it and no lower, and the
  Flickable scrolls what the area asks for.

  Rule: The one TextArea of a ScrollView

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          id: root
          objectName: "root"
          width: 300; height: 300
          color: "#ffffff"
          property bool inView: false
          function look() { root.inView = area.background.parent === view.contentItem }
          function scrollDown() { view.contentItem.contentY = 50 }
          ScrollView {
            id: view
            objectName: "view"
            width: 200; height: 100
            contentWidth: availableWidth
            TextArea {
              id: area
              objectName: "area"
              wrapMode: TextEdit.Wrap
              font.family: "Liberation Sans"; font.pixelSize: 14
              text: "line\n".repeat(20)
              background: Rectangle { color: "#ffffff"; border.color: "#ff0000" }
            }
          }
        }
        """

    Scenario: The background is in the view's Flickable, as big as the view
      When the method "look" of "root" is called
      Then the property "inView" of "root" is true
      And the property "background.x" of "area" is 0
      And the property "background.y" of "area" is 0
      And the property "background.width" of "area" is 200
      And the property "background.height" of "area" is 100
      And the property "background.z" of "area" is -1

    Scenario: The area is taller than the view and scrolls
      Then the property "width" of "area" is 200
      And the property "height" of "area" is at least 300
      And the property "contentHeight" of "view" is at least 300

    Scenario: The box keeps its bottom border
      Then the pixel at 150, 99 of the window is within 2 of "#ff0000"
      And the pixel at 150, 0 of the window is within 2 of "#ff0000"
      And the pixel at 150, 101 of the window is "#ffffff"

    Scenario: The border stays put while the text scrolls
      When the method "scrollDown" of "root" is called
      Then the property "contentItem.contentY" of "view" is 50
      And the property "background.y" of "area" is 0
      And the pixel at 150, 0 of the window is within 2 of "#ff0000"
      And the pixel at 150, 99 of the window is within 2 of "#ff0000"

  Rule: The insets of the area are kept inside the view

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          width: 300; height: 300
          ScrollView {
            width: 200; height: 100
            TextArea {
              objectName: "area"
              text: "one"
              leftInset: 2; rightInset: 4; bottomInset: 7
            }
          }
        }
        """

    Scenario: The background fills the view inside the insets
      Then the property "background.x" of "area" is 2
      And the property "background.y" of "area" is 0
      And the property "background.width" of "area" is 194
      And the property "background.height" of "area" is 93
      And the property "width" of "area" is 200
      And the property "height" of "area" is 100

  Rule: TextArea.flickable

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          property bool oldGone: false
          function longer() { area.text = "line\n".repeat(20) }
          function swap() {
            var old = area.background
            area.background = other
            root.oldGone = old.parent === null && !old.visible
          }
          Rectangle { id: other; objectName: "other"; color: "#00ff00" }
          Flickable {
            id: flick; objectName: "flick"
            width: 200; height: 100
            TextArea.flickable: TextArea {
              id: area; objectName: "area"
              font.family: "Liberation Sans"; font.pixelSize: 14
              text: "one"
              leftInset: 3; topInset: 5
            }
          }
        }
        """

    Scenario: The area is in the Flickable's content and fills the Flickable
      Then the property "parent.parent.objectName" of "area" is "flick"
      And the property "x" of "area" is 0
      And the property "y" of "area" is 0
      And the property "width" of "area" is 200
      And the property "height" of "area" is 100

    Scenario: The background is in the Flickable, inside the insets
      Then the property "background.parent.objectName" of "area" is "flick"
      And the property "background.x" of "area" is 3
      And the property "background.y" of "area" is 5
      And the property "background.width" of "area" is 197
      And the property "background.height" of "area" is 95
      And the property "background.z" of "area" is -1

    Scenario: The Flickable scrolls what the area asks for
      Then the property "contentHeight" of "flick" is 28
      When the method "longer" of "root" is called
      Then the property "contentHeight" of "flick" is 348
      And the property "height" of "area" is 348
      And the property "background.height" of "area" is 95

    Scenario: A resized Flickable takes the area and the background with it
      When the property "width" of "flick" is set to 250
      And the property "height" of "flick" is set to 120
      Then the property "width" of "area" is 250
      And the property "height" of "area" is 120
      And the property "background.width" of "area" is 247
      And the property "background.height" of "area" is 115

    Scenario: A background given later goes into the Flickable too
      When the method "swap" of "root" is called
      Then the property "oldGone" of "root" is true
      And the property "background.objectName" of "area" is "other"
      And the property "background.parent.objectName" of "area" is "flick"
      And the property "background.x" of "area" is 3
      And the property "background.y" of "area" is 5
      And the property "background.width" of "area" is 197
      And the property "background.height" of "area" is 95
      And the property "background.z" of "area" is -1

  Rule: TextArea.flickable given another area

    Background:
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          property bool oneOut: false
          property bool follows: false
          property bool kept: false
          function swap() { flick.TextArea.flickable = two }
          function move() { other.TextArea.flickable = one; flick.width = 150 }
          function grow() { two.text = "a\nb\nc"; one.text = "line\n".repeat(9) }
          function look() {
            root.oneOut = one.parent === null && one.background.parent === one
            root.follows = flick.contentHeight === two.implicitHeight
          }
          function leaveAndGrow() {
            move()
            var height = flick.contentHeight
            one.text = "line\n".repeat(9)
            root.kept = flick.contentHeight === height && height !== one.implicitHeight
          }
          TextArea { id: two; objectName: "two"; text: "x" }
          Flickable {
            id: flick; objectName: "flick"
            width: 200; height: 100
            TextArea.flickable: TextArea { id: one; objectName: "one"; text: "one" }
          }
          Flickable { id: other; objectName: "other"; y: 150; width: 250; height: 120 }
        }
        """

    Scenario: The new area takes the old one's place
      When the method "swap" of "root" is called
      And the method "grow" of "root" is called
      And the method "look" of "root" is called
      Then the property "parent.parent.objectName" of "two" is "flick"
      And the property "background.parent.objectName" of "two" is "flick"
      And the property "width" of "two" is 200
      And the property "oneOut" of "root" is true
      And the property "follows" of "root" is true

    Scenario: An area given to another Flickable leaves the first one
      When the method "move" of "root" is called
      Then the property "parent.parent.objectName" of "one" is "other"
      And the property "background.parent.objectName" of "one" is "other"
      And the property "width" of "one" is 250
      And the property "height" of "one" is 120

    Scenario: The Flickable an area left keeps the content size it had
      When the method "leaveAndGrow" of "root" is called
      Then the property "kept" of "root" is true

  # qml6 (6.12.1) writes the first area's height over the contentHeight
  # the author gave, as the area is attached, and keeps that height when
  # the area is replaced. Ljós sizes the content only when the author gave
  # it no size, so the author's value stays.
  @qt-diverges
  Rule: An author's content size outlives a replaced area

    Scenario: The content keeps the height the author gave it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Item {
          id: root; objectName: "root"
          width: 300; height: 300
          function swap() { flick.TextArea.flickable = two }
          TextArea { id: two; text: "a\nb\nc" }
          Flickable {
            id: flick; objectName: "flick"
            width: 200; height: 100
            contentHeight: 500
            TextArea.flickable: TextArea { text: "one" }
          }
        }
        """
      When the method "swap" of "root" is called
      Then the property "contentHeight" of "flick" is 500
