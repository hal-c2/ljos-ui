# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-tableview.html#syncView-prop
# Verified on Qt 6.11.2 (qml6, offscreen).

@qt-parity
Feature: TableViews that are synced to each other are warned about
  The syncView of a TableView may lead back to it: two tables name each
  other, more of them stand in a ring, or one names itself. The table
  whose syncView closes the ring says so once, with its place. All of them
  stay synced: each has its own rows, and scrolling any one scrolls the
  others. (Issue 2045.)

  Background:
    Given the file "Tables.qml":
      """qml
      import QtQuick
      Item {
        id: root; objectName: "root"; width: 300; height: 200
        property string out: ""
        property alias a: a; property alias b: b; property alias c: c; property alias d: d
        component Table: TableView {
          width: 50; height: 40; contentWidth: 100; contentHeight: 300
          delegate: Rectangle { implicitWidth: 20; implicitHeight: 10 }
        }
        Table { id: a; model: 13 }
        Table { id: b; model: 12 }
        Table { id: c; model: 11 }
        Table { id: d; model: 10 }
        function rows() { out = [a.rows, b.rows, c.rows, d.rows].join(" ") }
        function places() { out = [a.contentY, b.contentY, c.contentY, d.contentY].join(" ") }
      }
      """

  # Which of the ring closes it while the document loads is up to the order
  # the bindings run in, which QML leaves open: Qt's is not Ljós's here.
  Scenario Outline: <what> is warned about once, by one of the ring
    Given the QML:
      """qml
      Tables { <views> }
      """
    When 50 milliseconds pass
    And the method "rows" of "root" is called
    Then the property "out" of "root" is "13 12 11 10"
    And the log has 1 warnings matching "recursive syncView connection detected"
    And the log has a warning matching "Tables.qml:<lines>:\d+: QML Table: TableView: recursive syncView connection detected!$"

    Examples:
      | what                                 | views                                                                                      | lines  |
      | A table that names itself            | a.syncView: a                                                                              | 10     |
      | A ring of two                        | a.syncView: b; b.syncView: a                                                               | 1[01]  |
      | A ring of three                      | a.syncView: b; b.syncView: c; c.syncView: a                                                | 1[0-2] |
      | A ring of two that sync one way each | a.syncView: b; a.syncDirection: Qt.Horizontal; b.syncView: a; b.syncDirection: Qt.Vertical | 1[01]  |
      | A ring with a table that follows it  | a.syncView: b; b.syncView: a; d.syncView: a                                                | 1[01]  |

  Scenario Outline: Scrolling <which> of a ring of three scrolls all of them
    Given the QML:
      """qml
      Tables { a.syncView: b; b.syncView: c; c.syncView: a; function scroll() { <which>.contentY = 30 } }
      """
    When 50 milliseconds pass
    And the method "scroll" of "root" is called
    And 50 milliseconds pass
    And the method "places" of "root" is called
    Then the property "out" of "root" is "30 30 30 0"

    Examples:
      | which |
      | a     |
      | b     |
      | c     |

  Scenario: Tables in a row, each synced to the next, are no ring
    Given the QML:
      """qml
      Tables { a.syncView: b; b.syncView: c; c.syncView: d }
      """
    When 50 milliseconds pass
    Then the log has no warnings

  Scenario: A ring closed later is told by the table that closed it, once
    Given the QML:
      """qml
      Tables {
        a.syncView: b
        function close() { b.syncView = a }
        function open() { b.syncView = null }
      }
      """
    When 50 milliseconds pass
    Then the log has no warnings
    When the method "close" of "root" is called
    And 50 milliseconds pass
    Then the log has 1 warnings matching "Tables.qml:11:\d+: QML Table: TableView: recursive syncView connection detected!$"
    When the method "open" of "root" is called
    And 50 milliseconds pass
    And the method "close" of "root" is called
    And 50 milliseconds pass
    Then the log has 1 warnings matching "recursive syncView connection detected"

  Scenario: Each table that closes a ring tells of it
    Given the QML:
      """qml
      Tables {
        a.syncView: b; b.syncView: a
        function other() { b.syncView = c; }
        function close() { c.syncView = a }
      }
      """
    When 50 milliseconds pass
    And the method "other" of "root" is called
    And 50 milliseconds pass
    And the method "close" of "root" is called
    And 50 milliseconds pass
    Then the log has 2 warnings matching "recursive syncView connection detected"
    And the log has a warning matching "Tables.qml:12:\d+: QML Table: TableView: recursive syncView connection detected!$"

  Scenario: A header that heads the table synced to it
    Given the QML:
      """qml
      import QtQuick
      import QtQuick.Controls
      Tables {
        id: tables
        a.syncView: header
        HorizontalHeaderView { id: header; y: 100; width: 50; height: 20; syncView: tables.a }
      }
      """
    When 50 milliseconds pass
    Then the log has 1 warnings matching "recursive syncView connection detected"
