# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-layouts-layoutitemproxy.html
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: LayoutItemProxy
  A LayoutItemProxy stands in for a target Item inside a layout. When the
  proxy is effectively visible it reparents the target to itself, turns the
  target visible, and keeps the target at (0, 0) with the proxy's width and
  height. Implicit sizes and Layout attached properties on the target are
  forwarded to the proxy unless overridden on the proxy itself, so the same
  target can live in alternative layouts that switch by visibility.

  Scenario: An empty proxy has a null target and zero implicit size
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        width: 200; height: 100
        LayoutItemProxy { objectName: "proxy" }
      }
      """
    Then the property "target" of "proxy" is null
    And the property "implicitWidth" of "proxy" is 0
    And the property "implicitHeight" of "proxy" is 0

  Scenario: Implicit size follows the target and updates when the target changes
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"
        width: 200; height: 100
        Rectangle { id: box; objectName: "box"; implicitWidth: 45; implicitHeight: 35 }
        LayoutItemProxy { objectName: "proxy"; target: box }
        function grow() { box.implicitWidth = 80; box.implicitHeight = 60 }
      }
      """
    Then the property "implicitWidth" of "proxy" is 45
    And the property "implicitHeight" of "proxy" is 35
    When the method "grow" of "root" is called
    Then the property "implicitWidth" of "proxy" is 80
    And the property "implicitHeight" of "proxy" is 60

  Scenario: Target Layout properties are forwarded and proxy overrides win
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      ColumnLayout {
        id: root; objectName: "root"
        width: 300; height: 200; spacing: 10
        Rectangle {
          id: box; objectName: "box"; implicitWidth: 60; implicitHeight: 30
          Layout.minimumWidth: 100; Layout.minimumHeight: 40; Layout.fillWidth: true
          Layout.margins: 8; Layout.bottomMargin: 0
        }
        LayoutItemProxy {
          id: proxy; objectName: "proxy"; target: box
          Layout.minimumHeight: 70
        }
        Rectangle {
          objectName: "filler"; implicitWidth: 50; implicitHeight: 20
          Layout.fillWidth: true; Layout.fillHeight: true
        }
      }
      """
    When 100 milliseconds pass
    Then the property "x" of "proxy" is 8
    And the property "y" of "proxy" is 8
    And the property "width" of "proxy" is 284
    And the property "height" of "proxy" is 70
    And the property "x" of "box" is 0
    And the property "y" of "box" is 0
    And the property "width" of "box" is 284
    And the property "height" of "box" is 70
    And the property "visible" of "box" is true
    And the property "y" of "filler" is 88
    And the property "height" of "filler" is 112

  Scenario: Switching visibility between two layouts transfers the target between proxies
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 480
        property bool isPortrait: width < height
        Rectangle { id: display; objectName: "display"; implicitWidth: 80; implicitHeight: 60
          Layout.minimumWidth: 120; Layout.fillWidth: true; Layout.fillHeight: true; Layout.margins: 8; Layout.bottomMargin: 0 }
        Rectangle { id: pad; objectName: "pad"; implicitWidth: 180; implicitHeight: 220; Layout.margins: 8 }
        ColumnLayout {
          id: portrait; anchors.fill: parent; spacing: 0; visible: root.isPortrait
          LayoutItemProxy { id: pDisplay; objectName: "pDisplay"; target: display; Layout.minimumHeight: 110 }
          LayoutItemProxy { id: pPad; objectName: "pPad"; target: pad; Layout.alignment: Qt.AlignHCenter }
        }
        RowLayout {
          id: landscape; anchors.fill: parent; spacing: 0; visible: !root.isPortrait
          LayoutItemProxy { id: lDisplay; objectName: "lDisplay"; target: display }
          LayoutItemProxy { id: lPad; objectName: "lPad"; target: pad; Layout.alignment: Qt.AlignVCenter }
        }
        property bool displayInPortrait: display.parent === pDisplay; property bool displayInLandscape: display.parent === lDisplay
        property bool displayOrphaned: display.parent === null; property bool displayVisible: display.visible
        function toLandscape() { root.width = 600 }
        function hideBoth() { portrait.visible = false; landscape.visible = false }
        function showPortrait() { portrait.visible = true }
      }
      """
    When 100 milliseconds pass
    Then the property "displayInPortrait" of "root" is true
    And the property "displayInLandscape" of "root" is false
    And the property "visible" of "display" is true
    And the property "width" of "display" is 284
    And the property "height" of "display" is 236
    And the property "x" of "pPad" is 60
    And the property "y" of "pPad" is 252
    When the method "toLandscape" of "root" is called
    And 100 milliseconds pass
    Then the property "displayInPortrait" of "root" is false
    And the property "displayInLandscape" of "root" is true
    And the property "visible" of "display" is true
    And the property "width" of "display" is 388
    And the property "height" of "display" is 472
    And the property "x" of "lPad" is 412
    And the property "y" of "lPad" is 130
    When the method "hideBoth" of "root" is called
    And 100 milliseconds pass
    Then the property "displayVisible" of "root" is false
    And the property "displayOrphaned" of "root" is true
    When the method "showPortrait" of "root" is called
    And 100 milliseconds pass
    Then the property "displayInPortrait" of "root" is true
    And the property "displayVisible" of "root" is true

  Scenario: Retargeting a proxy sizes the new target
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 240; height: 120
        Rectangle { id: first; objectName: "first"; implicitWidth: 40; implicitHeight: 25 }
        Rectangle { id: second; objectName: "second"; implicitWidth: 90; implicitHeight: 55 }
        LayoutItemProxy { id: proxy; objectName: "proxy"; width: 140; height: 75; target: first }
        property bool firstOwned: first.parent === proxy
        property bool secondOwned: second.parent === proxy
        function switchTarget() { proxy.target = second }
      }
      """
    When 100 milliseconds pass
    Then the property "firstOwned" of "root" is true
    And the property "width" of "first" is 140
    And the property "height" of "first" is 75
    When the method "switchTarget" of "root" is called
    And 100 milliseconds pass
    Then the property "secondOwned" of "root" is true
    And the property "implicitWidth" of "proxy" is 90
    And the property "implicitHeight" of "proxy" is 55
    And the property "width" of "second" is 140
    And the property "height" of "second" is 75
    # The old target is not given back: it stays a visible child of the
    # proxy, at the size it had.
    And the property "firstOwned" of "root" is true
    And the property "visible" of "first" is true
    And the property "width" of "first" is 140

  Scenario: Clearing the target leaves the item where it is
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 240; height: 120
        Rectangle { id: box; objectName: "box"; implicitWidth: 40; implicitHeight: 25 }
        LayoutItemProxy { id: proxy; objectName: "proxy"; width: 140; height: 75; target: box }
        property bool boxOwned: box.parent === proxy
        function clear() { proxy.target = null }
      }
      """
    When 100 milliseconds pass
    Then the property "boxOwned" of "root" is true
    When the method "clear" of "root" is called
    And 100 milliseconds pass
    Then the property "boxOwned" of "root" is true
    And the property "visible" of "box" is true
    # The proxy keeps the size of the target it lost.
    And the property "implicitWidth" of "proxy" is 40

  Scenario: A proxy given a target that a visible proxy holds does not take it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: shared; objectName: "shared"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: first; objectName: "first"; width: 80; height: 60; target: shared }
        LayoutItemProxy { id: second; objectName: "second"; width: 120; height: 90 }
        property bool ownedByFirst: shared.parent === first
        property bool ownedBySecond: shared.parent === second
        function point() { second.target = shared }
        function hideFirst() { first.visible = false }
      }
      """
    When 100 milliseconds pass
    Then the property "ownedByFirst" of "root" is true
    When the method "point" of "root" is called
    And 100 milliseconds pass
    Then the property "ownedByFirst" of "root" is true
    And the property "width" of "shared" is 80
    When the method "hideFirst" of "root" is called
    And 100 milliseconds pass
    Then the property "ownedBySecond" of "root" is true
    And the property "width" of "shared" is 120

  Scenario: A target whose proxies are all hidden stays where it is, hidden, until one is shown
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: first; objectName: "first"; width: 10; height: 10; target: box; visible: false }
        Item {
          id: hidden; visible: false
          LayoutItemProxy { id: second; objectName: "second"; width: 50; height: 40; target: box }
        }
        property bool atRoot: box.parent === root
        property bool ownedBySecond: box.parent === second
        function showHidden() { hidden.visible = true }
      }
      """
    When 100 milliseconds pass
    Then the property "atRoot" of "root" is true
    And the property "visible" of "box" is false
    When the method "showHidden" of "root" is called
    And 100 milliseconds pass
    Then the property "ownedBySecond" of "root" is true
    And the property "visible" of "box" is true
    And the property "width" of "box" is 50
    And the property "height" of "box" is 40

  Scenario: A proxy does not pull back a target moved elsewhere until it is shown again
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: proxy; objectName: "proxy"; width: 80; height: 60; target: box }
        property bool atRoot: box.parent === root
        property bool owned: box.parent === proxy
        function moveAway() { box.parent = root; box.x = 7; box.width = 5 }
        function resizeProxy() { proxy.width = 100 }
        function toggle() { proxy.visible = false; proxy.visible = true }
      }
      """
    When 100 milliseconds pass
    Then the property "owned" of "root" is true
    When the method "moveAway" of "root" is called
    And 100 milliseconds pass
    Then the property "atRoot" of "root" is true
    And the property "x" of "box" is 7
    And the property "width" of "box" is 5
    When the method "toggle" of "root" is called
    And 100 milliseconds pass
    Then the property "owned" of "root" is true
    And the property "x" of "box" is 0
    And the property "width" of "box" is 80
    When the method "resizeProxy" of "root" is called
    Then the property "width" of "box" is 100

  Scenario: Attached Layout properties on the proxy reflect the target unless set on the proxy
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      RowLayout {
        id: root; objectName: "root"; width: 300; height: 100; spacing: 0
        Rectangle {
          id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20
          Layout.minimumWidth: 50; Layout.preferredWidth: 70; Layout.maximumWidth: 180
          Layout.minimumHeight: 25; Layout.margins: 6; Layout.bottomMargin: 12
        }
        LayoutItemProxy {
          id: proxy; objectName: "proxy"; target: box
          Layout.minimumHeight: 45; Layout.topMargin: 10
        }
        Rectangle { objectName: "rest"; implicitWidth: 20; implicitHeight: 20; Layout.fillWidth: true; Layout.fillHeight: true }
        property real proxyMinW: proxy.Layout.minimumWidth
        property real proxyPrefW: proxy.Layout.preferredWidth
        property real proxyMaxW: proxy.Layout.maximumWidth
        property real proxyMinH: proxy.Layout.minimumHeight
        property real proxyMargins: proxy.Layout.margins
        property real proxyTopMargin: proxy.Layout.topMargin
        property real proxyBottomMargin: proxy.Layout.bottomMargin
        function updateTarget() { box.Layout.preferredWidth = 95 }
      }
      """
    When 100 milliseconds pass
    Then the property "proxyMinW" of "root" is 50
    And the property "proxyPrefW" of "root" is 70
    And the property "proxyMaxW" of "root" is 180
    And the property "proxyMinH" of "root" is 45
    And the property "proxyMargins" of "root" is 6
    And the property "proxyTopMargin" of "root" is 10
    And the property "proxyBottomMargin" of "root" is 12
    And the property "width" of "proxy" is 70
    And the property "height" of "proxy" is 45
    When the method "updateTarget" of "root" is called
    And 100 milliseconds pass
    Then the property "proxyPrefW" of "root" is 95
    And the property "width" of "proxy" is 95
    And the property "width" of "box" is 95

  Scenario: Hiding the active proxy hands the target to another visible proxy
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: shared; objectName: "shared"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: first; objectName: "first"; width: 80; height: 60; target: shared }
        LayoutItemProxy { id: second; objectName: "second"; width: 120; height: 90; target: shared }
        property bool ownedByFirst: shared.parent === first
        property bool ownedBySecond: shared.parent === second
        function hideSecond() { second.visible = false }
      }
      """
    When 100 milliseconds pass
    Then the property "ownedBySecond" of "root" is true
    And the property "width" of "shared" is 120
    And the property "height" of "shared" is 90
    When the method "hideSecond" of "root" is called
    And 100 milliseconds pass
    Then the property "ownedByFirst" of "root" is true
    And the property "width" of "shared" is 80
    And the property "height" of "shared" is 60
    And the property "visible" of "shared" is true

  Scenario: effectiveTarget() is the target for the proxy that shows it and null for the others
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property string seen
        property bool bound: a.effectiveTarget() === box
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        Rectangle { id: other; objectName: "other"; implicitWidth: 60; implicitHeight: 50 }
        LayoutItemProxy { id: a; width: 40; height: 40; target: box }
        LayoutItemProxy { id: b; width: 40; height: 40; target: box; visible: false }
        LayoutItemProxy { id: c; width: 40; height: 40 }
        function look() { seen = [a, b, c].map(p => p.effectiveTarget()?.objectName ?? "none").join(" ") }
        function showB() { b.visible = true; look() }
        function hideA() { a.visible = false; look() }
        function hideB() { b.visible = false; look() }
        function showA() { a.visible = true; look() }
        function pointC() { c.target = other; look() }
        function hideAll() { root.visible = false; look() }
        function showAll() { root.visible = true; look() }
      }
      """
    When the method "look" of "root" is called
    Then the property "seen" of "root" is "box none none"
    And the property "bound" of "root" is true
    When the method "showB" of "root" is called
    Then the property "seen" of "root" is "box none none"
    When the method "hideA" of "root" is called
    Then the property "seen" of "root" is "none box none"
    When the method "hideB" of "root" is called
    Then the property "seen" of "root" is "none none none"
    When the method "showA" of "root" is called
    Then the property "seen" of "root" is "box none none"
    When the method "pointC" of "root" is called
    Then the property "seen" of "root" is "box none other"
    When the method "hideAll" of "root" is called
    Then the property "seen" of "root" is "none none none"
    When the method "showAll" of "root" is called
    Then the property "seen" of "root" is "box none other"

  Scenario: A proxy holds a target moved elsewhere until the proxy is hidden
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property string seen
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: first; objectName: "first"; width: 40; height: 40; target: box }
        LayoutItemProxy { id: second; objectName: "second"; width: 50; height: 40; target: box; visible: false }
        function name(item) { return item?.objectName ?? "none" }
        function look() { seen = [first.effectiveTarget(), second.effectiveTarget(), box.parent].map(name).join(" ") }
        function moveAway() { box.parent = root; look() }
        function showSecond() { second.visible = true; look() }
        function hideFirst() { first.visible = false; look() }
        function moveAndShowFirst() { box.parent = root; first.visible = true; look() }
        function hideBoth() { first.visible = false; second.visible = false; look() }
      }
      """
    When the method "moveAway" of "root" is called
    Then the property "seen" of "root" is "box none root"
    When the method "showSecond" of "root" is called
    Then the property "seen" of "root" is "box none root"
    And the property "width" of "box" is 40
    When the method "hideFirst" of "root" is called
    Then the property "seen" of "root" is "none box second"
    And the property "width" of "box" is 50
    When the method "moveAndShowFirst" of "root" is called
    Then the property "seen" of "root" is "none box root"
    # It is hidden where the program put it.
    When the method "hideBoth" of "root" is called
    Then the property "seen" of "root" is "none none root"
    And the property "visible" of "box" is false

  Scenario: A proxy that moves or gets another size puts its target back in place
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        Item {
          id: group; x: 100; y: 50
          LayoutItemProxy { id: proxy; objectName: "proxy"; width: 40; height: 40; target: box }
        }
        Item { id: scaled; objectName: "scaled"; x: 20; y: 10; scale: 2; transformOrigin: Item.TopLeft }
        function write() { box.x = 3; box.width = 5 }
        function move() { proxy.x = 10 }
        function moveTo(item) { box.parent = item; box.x = 7; box.width = 5 }
        function moveToRoot() { moveTo(root) }
        function moveToScaled() { moveTo(scaled) }
        function widen() { proxy.width += 20 }
        function moveGroup() { group.x = 200 }
      }
      """
    When the method "write" of "root" is called
    And 100 milliseconds pass
    Then the property "x" of "box" is 3
    And the property "width" of "box" is 5
    When the method "move" of "root" is called
    Then the property "x" of "box" is 0
    And the property "width" of "box" is 40
    # One that a program gave another parent stays there, over the proxy.
    When the method "moveToRoot" of "root" is called
    And 100 milliseconds pass
    Then the property "x" of "box" is 7
    When the method "widen" of "root" is called
    Then the property "x" of "box" is 110
    And the property "y" of "box" is 50
    And the property "width" of "box" is 60
    When the method "moveToScaled" of "root" is called
    And the method "widen" of "root" is called
    Then the property "x" of "box" is 45
    And the property "y" of "box" is 20
    And the property "width" of "box" is 80
    # Its own move counts, not that of an item around it.
    When the method "moveGroup" of "root" is called
    And 100 milliseconds pass
    Then the property "x" of "box" is 45

  Scenario: The target's implicit size goes over the one the proxy was given
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        property real given: 7
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { objectName: "own"; implicitWidth: 7; target: box }
        LayoutItemProxy { objectName: "bound"; implicitWidth: root.given; target: box }
        LayoutItemProxy { id: late; objectName: "late"; implicitWidth: 7 }
        function pointLate() { late.target = box }
        function giveMore() { given = 9 }
        function grow() { box.implicitWidth = 31 }
      }
      """
    Then the property "implicitWidth" of "own" is 30
    And the property "implicitHeight" of "own" is 20
    And the property "implicitWidth" of "bound" is 30
    And the property "implicitWidth" of "late" is 7
    When the method "pointLate" of "root" is called
    Then the property "implicitWidth" of "late" is 30
    And the property "implicitHeight" of "late" is 20
    # The binding is still there, and whichever changed last is the width.
    When the method "giveMore" of "root" is called
    Then the property "implicitWidth" of "bound" is 9
    And the property "implicitWidth" of "own" is 30
    When the method "grow" of "root" is called
    Then the property "implicitWidth" of "bound" is 31
    And the property "implicitWidth" of "own" is 31
    And the property "implicitWidth" of "late" is 31

  Scenario: A target gives the side that changed, and a new target both
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 200; height: 100
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        Rectangle { id: other; objectName: "other"; implicitWidth: 60; implicitHeight: 50 }
        Rectangle { id: same; objectName: "same"; implicitWidth: 60; implicitHeight: 50 }
        LayoutItemProxy { id: proxy; objectName: "proxy"; target: box }
        function write() { proxy.implicitWidth = 99; proxy.implicitHeight = 98 }
        function higher() { box.implicitHeight = 22 }
        function wider() { box.implicitWidth = 32 }
        function pointOther() { proxy.target = other }
        function pointSame() { proxy.implicitWidth = 96; proxy.target = same }
        function clear() { proxy.target = null; proxy.implicitWidth = 95 }
      }
      """
    When the method "write" of "root" is called
    Then the property "implicitWidth" of "proxy" is 99
    And the property "implicitHeight" of "proxy" is 98
    When the method "higher" of "root" is called
    Then the property "implicitWidth" of "proxy" is 99
    And the property "implicitHeight" of "proxy" is 22
    When the method "wider" of "root" is called
    Then the property "implicitWidth" of "proxy" is 32
    When the method "pointOther" of "root" is called
    Then the property "implicitWidth" of "proxy" is 60
    And the property "implicitHeight" of "proxy" is 50
    When the method "pointSame" of "root" is called
    Then the property "implicitWidth" of "proxy" is 60
    When the method "clear" of "root" is called
    And 100 milliseconds pass
    Then the property "implicitWidth" of "proxy" is 95
    And the property "implicitHeight" of "proxy" is 50

  Scenario: A target whose proxy is unloaded is hidden until another proxy is shown
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        Loader {
          id: loader
          sourceComponent: Component { LayoutItemProxy { width: 40; height: 40; target: box } }
        }
        LayoutItemProxy { id: second; objectName: "second"; width: 50; height: 40; target: box; visible: false }
        property bool shownByFirst: loader.item !== null && box.parent === loader.item
        property bool hidden: box.parent === null && !box.visible
        property bool shownBySecond: box.parent === second && box.visible
        function unload() { loader.active = false }
        function showSecond() { second.visible = true }
      }
      """
    When 100 milliseconds pass
    Then the property "shownByFirst" of "root" is true
    And the property "width" of "box" is 40
    When the method "unload" of "root" is called
    And 100 milliseconds pass
    Then the property "hidden" of "root" is true
    When the method "showSecond" of "root" is called
    And 100 milliseconds pass
    Then the property "shownBySecond" of "root" is true
    And the property "width" of "box" is 50

  Scenario: Another visible proxy takes the target of one that is unloaded
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        Loader {
          id: loader
          sourceComponent: Component { LayoutItemProxy { width: 40; height: 40; target: box } }
        }
        LayoutItemProxy { id: second; objectName: "second"; width: 50; height: 40 }
        property bool shownByFirst: loader.item !== null && box.parent === loader.item
        property bool shownBySecond: box.parent === second
        function pointSecond() { second.target = box }
        function unload() { loader.active = false }
      }
      """
    When 100 milliseconds pass
    And the method "pointSecond" of "root" is called
    Then the property "shownByFirst" of "root" is true
    When the method "unload" of "root" is called
    And 100 milliseconds pass
    Then the property "shownBySecond" of "root" is true
    And the property "visible" of "box" is true
    And the property "width" of "box" is 50

  Scenario: A proxy whose target is destroyed keeps its implicit size and takes another
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Layouts
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property string seen
        Component { id: maker; Rectangle { objectName: "made"; implicitWidth: 12; implicitHeight: 13 } }
        Rectangle { id: box; objectName: "box"; implicitWidth: 30; implicitHeight: 20 }
        LayoutItemProxy { id: proxy; objectName: "proxy"; width: 40; height: 40 }
        function look() { seen = [proxy.target, proxy.effectiveTarget()].map(item => item?.objectName ?? "none").join(" ") }
        function make() { proxy.target = maker.createObject(root); look() }
        function unmake() { proxy.target.destroy() }
        function pointBox() { proxy.target = box; look() }
      }
      """
    When the method "make" of "root" is called
    Then the property "seen" of "root" is "made made"
    When the method "unmake" of "root" is called
    And 100 milliseconds pass
    And the method "look" of "root" is called
    Then the property "seen" of "root" is "none none"
    And the property "implicitWidth" of "proxy" is 12
    And the property "implicitHeight" of "proxy" is 13
    When the method "pointBox" of "root" is called
    Then the property "seen" of "root" is "box box"
    And the property "implicitWidth" of "proxy" is 30
