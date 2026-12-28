# Sources:
#   https://doc.qt.io/qt-6/qml-list.html
#   https://doc.qt.io/qt-6/qml-var.html
#   https://doc.qt.io/qt-6/qtqml-typesystem-sequencetypes.html
#   docs/ARCHITECTURE.md section 5.4 (code compiled ahead of time)
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: A list's copy in a var has entries of its own, however it came there
  A var property given a list property takes a copy, with the arrays and objects
  in it (list-entries-copied.feature). So it does when the list went through a
  function, an argument, a signal or another var first, and whatever runs the
  code that gives it.

  Background:
    Given the file "Bound.qml":
      """qml
      import QtQuick

      Item {
        id: root
        objectName: "root"
        property list<var> rows: [{ n: 1 }, [1, 2]]
        property var bound: rows
        property var chosen: rows.length > 0 ? rows : null
        property var chained: bound
        property string seen
        property string boundSeen
        function text(x) { return JSON.stringify(x).replace(/"/g, "") }
        function edit(name) {
          const v = root[name]
          v[0].n = 3
          v[1].push(4)
          seen = text(v) + " " + text(rows)
          boundSeen = text(bound)
        }
      }
      """
    And the file "Assigned.qml":
      """qml
      import QtQuick

      Copies {
        id: root
        objectName: "root"
        signal ping(string what); signal sent(var l)
        function go(what) { ping(what) }
        function give() { return root.rows }
        function keep(l) { root.assigned = l }
        function same(l) { return l }
        onSent: (l) => { root.assigned = l }
        onPing: (what) => {
          if (what === "list") root.assigned = root.rows
          else if (what === "returned") root.assigned = root.give()
          else if (what === "argument") root.keep(root.rows)
          else if (what === "argument returned") root.assigned = root.same(root.rows)
          else if (what === "signal") root.sent(root.rows)
          else if (what === "var") root.assigned = root.bound
          else if (what === "fill") root.rows = [{ n: 1 }, [1, 2]]
        }
      }
      """
    And the file "Given.qml":
      """qml
      import QtQuick

      Copies {
        id: root
        objectName: "root"
        property var given: give()
        function give() { return root.rows }
      }
      """
    And the file "Copies.qml":
      """qml
      import QtQuick

      Item {
        id: root
        property list<var> rows: [{ n: 1 }, [1, 2]]
        property var bound: rows
        property var assigned
        property string seen
        property string boundSeen
        function take() { seen = text(rows[0]); assigned = rows }
        function text(x) { return JSON.stringify(x).replace(/"/g, "") }
        function edit(name) {
          const v = root[name]
          v[0].n = 3
          v[1].push(4)
          seen = text(v) + " " + text(rows)
          boundSeen = text(bound)
        }
      }
      """

  @qt-parity
  Rule: A script gives it

    Scenario Outline: The var bound to it, <property>, is changed alone
      When "<file>" is loaded
      And the method "edit" of "root" is called with "<property>"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

      Examples:
        | file      | property |
        | Bound.qml | bound    |
        | Bound.qml | chosen   |
        | Bound.qml | chained  |
        | Given.qml | given    |

    Scenario Outline: The var assigned it, by way of "<way>", is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "<way>"
      And the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"
      And the property "boundSeen" of "root" is "[{n:1},[1,2]]"

      Examples:
        | way               |
        | list              |
        | returned          |
        | argument          |
        | argument returned |
        | signal            |
        | var               |

    Scenario: A var bound to another var's copy leaves that copy alone
      When "Bound.qml" is loaded
      And the method "edit" of "root" is called with "chained"
      Then the property "boundSeen" of "root" is "[{n:1},[1,2]]"

    Scenario: The var assigned what a handler filled the list with is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "fill"
      And the method "go" of "root" is called with "list"
      And the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

    Scenario: The var assigned it after one of its records was read is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "fill"
      And the method "take" of "root" is called
      And the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

  @ljos-only
  Rule: Code compiled ahead of time gives it

    Background:
      Given the files are compiled ahead of time
      And the compiled code cross-check is off

    Scenario Outline: The var bound to it, <property>, is changed alone
      When "Bound.qml" is loaded
      Then no compiled code has fallen back to a script
      And the file "Bound.qml" ran compiled code
      When the method "edit" of "root" is called with "<property>"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

      Examples:
        | property |
        | bound    |
        | chosen   |
        | chained  |

    Scenario Outline: The var assigned it, by way of "<way>", is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "<way>"
      Then no compiled code has fallen back to a script
      And the file "Assigned.qml" ran compiled code
      When the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"
      And the property "boundSeen" of "root" is "[{n:1},[1,2]]"

      Examples:
        | way               |
        | list              |
        | argument          |
        | argument returned |
        | signal            |
        | var               |

    # A function that returns the list itself leaves that to its script.
    Scenario: The var bound to what a function returned is changed alone
      When "Given.qml" is loaded
      And the method "edit" of "root" is called with "given"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

    Scenario: The var assigned what a function returned is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "returned"
      Then the file "Assigned.qml" ran compiled code
      When the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"
      And the property "boundSeen" of "root" is "[{n:1},[1,2]]"

    Scenario: The var assigned what a handler filled the list with is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "fill"
      And the method "go" of "root" is called with "list"
      Then no compiled code has fallen back to a script
      When the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"

    Scenario: The var a script assigns it after reading a record compiled code made is changed alone
      When "Assigned.qml" is loaded
      And the method "go" of "root" is called with "fill"
      Then no compiled code has fallen back to a script
      When the method "take" of "root" is called
      And the method "edit" of "root" is called with "assigned"
      Then the property "seen" of "root" is "[{n:3},[1,2,4]] [{n:1},[1,2]]"
