# Sources:
#   https://doc.qt.io/qt-6/qabstractitemmodel.html#public-functions
#   https://doc.qt.io/qt-6/qabstractproxymodel.html#public-functions
#   https://doc.qt.io/qt-6/qt.html#MatchFlag-enum
#   https://doc.qt.io/qt-6/qml-qtqml-models-listmodel.html
#   https://doc.qt.io/qt-6.11/qml-qtqml-models-sortfilterproxymodel.html
# Verified on Qt 6.11.2 (qml6, offscreen).

Feature: The functions of an item model on a ListModel and a SortFilterProxyModel
  A ListModel and a SortFilterProxyModel are item models: a script reads
  and writes their rows by model index and role, asks what an index
  names, and looks a value up. A role is given by its number. The roles
  of a declared ListElement are numbered from its last property to its
  first, so here "u" is 0, "t" is 1 and "n" is 2.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import QtQml.Models
      Item {
        id: root; objectName: "root"
        property string got: ""; property string told: ""
        property alias list: lm; property alias proxy: pm; property alias over: po; property alias empty: em
        function rows(found) { return "[" + Array.from(found, i => i.row).join(",") + "]" }
        function thrown(f) { try { f() } catch (e) { return e.name + ": " + String(e.message).split("\n").length + " " + String(e.message).split(".")[0] } return "nothing" }
        function write(row, value, role) { got = lm.setData(lm.index(row, 0), value, role) + " " + typed(lm.data(lm.index(row, 0), role)) }
        function writeProxy(row, value, role) { got = pm.setData(pm.index(row, 0), value, role) + " " + typed(pm.data(pm.index(row, 0), role)) }
        function typed(v) { return typeof v + " " + v }
        function stale() { var i = lm.index(5, 0); lm.remove(5); got = [i.valid, i.row, lm.data(i, 1) === undefined, lm.flags(i), lm.setData(i, 1, 2)].join(" ") }
        ListModel {
          id: lm
          onDataChanged: (first, last, roles) => root.told += first.row + "-" + last.row + JSON.stringify(roles)
          ListElement { n: 3; t: "c"; u: true }
          ListElement { n: 4; t: "3"; u: false }
          ListElement { n: 1; t: "Abc"; u: true }
          ListElement { n: 13.5; t: "a/b"; u: false }
          ListElement { n: 0; t: ""; u: false }
          ListElement { n: 0; t: "true"; u: false }
        }
        ListModel { id: em }  SortFilterProxyModel { id: po; model: pm }
        SortFilterProxyModel { id: pm; model: lm; filters: [ValueFilter { roleName: "n"; value: 3; inverted: true }] }
      }
      """

  @qt-parity
  Rule: A list has rows in one column and nothing under them

    Scenario Outline: <call> is <is>
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"
      And the log has no warnings

      Examples:
        | call                               | is    |
        | list.rowCount()                    | 6     |
        | list.rowCount(list.index(9, 0))    | 6     |
        | list.rowCount(list.index(0, 0))    | 0     |
        | list.columnCount()                 | 1     |
        | list.columnCount(list.index(0, 0)) | 0     |
        | list.hasChildren()                 | true  |
        | list.hasChildren(list.index(0, 0)) | false |
        | proxy.rowCount()                   | 5     |
        | proxy.rowCount(proxy.index(0, 0))  | 0     |
        | proxy.columnCount()                | 1     |
        | proxy.hasChildren()                | true  |
        | empty.rowCount()                   | 0     |
        | empty.columnCount()                | 1     |
        | empty.hasChildren()                | false |
        | list.flags(list.index(0, 0))       | 161   |
        | list.flags(list.index(9, 0))       | 0     |
        | proxy.flags(proxy.index(0, 0))     | 161   |

    Scenario Outline: The index <call> has row <row>
      When the property "got" of "root" is bound to "<call>.valid + ' ' + <call>.row"
      Then the property "got" of "root" is "<row>"

      Examples:
        | call                                   | row      |
        | list.index(2, 0)                       | true 2   |
        | list.index(6, 0)                       | false -1 |
        | list.index(-1, 0)                      | false -1 |
        | list.index(0, 1)                       | false -1 |
        | list.index(0, 0, list.index(1, 0))     | false -1 |
        | list.index('1', 0)                     | true 1   |
        | list.index(1.6, 0)                     | true 1   |
        | list.parent(list.index(1, 0))          | false -1 |
        | list.sibling(3, 0, list.index(1, 0))   | true 3   |
        | list.sibling(3, 0, list.index(9, 0))   | true 3   |
        | list.sibling(9, 0, list.index(1, 0))   | false -1 |
        | list.sibling(0, 1, list.index(1, 0))   | false -1 |
        | proxy.index(4, 0)                      | true 4   |
        | proxy.index(5, 0)                      | false -1 |
        | proxy.sibling(1, 0, proxy.index(0, 0)) | true 1   |
        | empty.index(0, 0)                      | false -1 |

    Scenario Outline: <call> is <is>, as an index there is
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"

      Examples:
        | call                                  | is    |
        | list.hasIndex(5, 0)                   | true  |
        | list.hasIndex(6, 0)                   | false |
        | list.hasIndex(0, 1)                   | false |
        | list.hasIndex(0, 0, list.index(0, 0)) | false |
        | proxy.hasIndex(4, 0)                  | true  |
        | proxy.hasIndex(5, 0)                  | false |
        | empty.hasIndex(0, 0)                  | false |

  @qt-parity
  Rule: data reads a role of a row

    Scenario Outline: <call> is <is>
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"
      And the log has no warnings

      Examples:
        | call                             | is        |
        | list.data(list.index(0, 0), 1)   | c         |
        | list.data(list.index(3, 0), 2)   | 13.5      |
        | list.data(list.index(0, 0))      | true      |
        | list.data(list.index(0, 0), '1') | c         |
        | list.data(list.index(0, 0), 7)   | undefined |
        | list.data(list.index(9, 0), 1)   | undefined |
        | proxy.data(proxy.index(0, 0), 1) | 3         |
        | over.data(over.index(1, 0), 1)   | Abc       |
        | empty.data(empty.index(0, 0), 0) | undefined |

    Scenario: An index outlives its row and then names nothing
      When the method "stale" of "root" is called
      Then the property "got" of "root" is "true 5 true 161 false"

  @qt-parity
  Rule: setData writes a role of a row and says whether it did

    Scenario Outline: <value> written to role <role> of a list
      When the method "write" of "root" is called with 0, <value>, <role>
      Then the property "got" of "root" is <got>
      And the property "told" of "root" is "<told>"
      And the log has <n> warnings matching "[Tt]ype"

      Examples: a value of the role's type
        | value | role | got                  | told   | n |
        | "x"   | 1    | "true string x"      | 0-0[1] | 0 |
        | "c"   | 1    | "true string c"      | 0-0[1] | 0 |
        | 7     | 2    | "true number 7"      | 0-0[2] | 0 |
        | 3     | 2    | "false number 3"     |        | 0 |
        | false | 0    | "true boolean false" | 0-0[0] | 0 |
        | true  | 0    | "false boolean true" |        | 0 |

      Examples: another value becomes one, and that is said
        | value | role | got                  | told   | n |
        | 5     | 1    | "true string 5"      | 0-0[1] | 1 |
        | "7"   | 2    | "true number 7"      | 0-0[2] | 1 |
        | 0     | 0    | "true boolean false" | 0-0[0] | 1 |
        | 1     | 0    | "false boolean true" |        | 1 |
        | null  | 1    | "false string c"     |        | 1 |

    Scenario: A proxy writes to the row of its source
      When the method "writeProxy" of "root" is called with 0, "x", 1
      Then the property "got" of "root" is "true string x"
      And the property "told" of "root" is "1-1[1]"

    Scenario: A row that is not there takes nothing
      When the method "write" of "root" is called with 9, "x", 1
      Then the property "got" of "root" is "false undefined undefined"
      And the property "told" of "root" is ""

  @qt-parity
  Rule: match finds the rows whose role has a value

    Scenario Outline: Role <role> with <value>, compared the way <flags> says, is in rows <rows>
      When the property "got" of "root" is bound to "rows(list.match(list.index(0, 0), <role>, <value>, -1, <flags>))"
      Then the property "got" of "root" is "<rows>"
      And the log has no warnings

      Examples: exactly
        | role | value  | flags | rows      |
        | 2    | 3      | 0     | [0]       |
        | 2    | '3'    | 0     | [0]       |
        | 2    | ' 3'   | 0     | [0]       |
        | 2    | 'x'    | 0     | []        |
        | 2    | true   | 0     | [2]       |
        | 2    | 'true' | 0     | []        |
        | 2    | null   | 0     | []        |
        | 1    | 3      | 0     | [1]       |
        | 1    | true   | 0     | [5]       |
        | 1    | 'abc'  | 0     | []        |
        | 1    | ''     | 0     | [4]       |
        | 0    | 1      | 0     | [0,2]     |
        | 0    | 'true' | 0     | [0,2]     |
        | 0    | '0'    | 0     | [1,3,4,5] |
        | 0    | 'x'    | 0     | []        |
        | 0    | 5      | 0     | []        |
        | 7    | 5      | 0     | []        |

      Examples: by the text of the value
        | role | value | flags | rows          |
        | 1    | 'B'   | 1     | [2,3]         |
        | 1    | 'B'   | 17    | []            |
        | 1    | 'a'   | 2     | [2,3]         |
        | 1    | 'a'   | 18    | [3]           |
        | 1    | 'C'   | 3     | [0,2]         |
        | 1    | 'ABC' | 8     | [2]           |
        | 1    | 'ABC' | 24    | []            |
        | 1    | 'abc' | 16    | []            |
        | 2    | 3     | 1     | [0,3]         |
        | 2    | 13.5  | 8     | [3]           |
        | 0    | 'tr'  | 2     | [0,2]         |
        | 1    | ''    | 1     | [0,1,2,3,4,5] |

      Examples: by a pattern
        | role | value   | flags | rows    |
        | 1    | 'a*'    | 5     | [2,3]   |
        | 1    | 'a*'    | 21    | [3]     |
        | 1    | 'a?b'   | 5     | [3]     |
        | 1    | '[!a]*' | 5     | [0,1,5] |
        | 1    | 'a.c'   | 5     | []      |
        | 1    | 'a.c'   | 4     | [2]     |
        | 1    | 'B'     | 4     | [2,3]   |
        | 1    | 'B'     | 20    | []      |
        | 1    | /b/     | 20    | [2,3]   |
        | 1    | /B/     | 4     | []      |

    Scenario Outline: <call> finds rows <rows>
      When the property "got" of "root" is bound to "rows(<call>)"
      Then the property "got" of "root" is "<rows>"

      Examples: one row is looked for, at the start of its text, from the first index to it again
        | call                                          | rows  |
        | list.match(list.index(0, 0), 1, 'a')          | [2]   |
        | list.match(list.index(3, 0), 1, 'a')          | [3]   |
        | list.match(list.index(3, 0), 1, 'A', 5)       | [3,2] |
        | list.match(list.index(3, 0), 1, 'A', 5, 2)    | [3]   |
        | list.match(list.index(3, 0), 0, true, -1, 32) | [0,2] |
        | list.match(list.index(0, 0), 0, true, 1, 0)   | [0]   |
        | list.match(list.index(0, 0), 0, true, 0, 0)   | []    |
        | list.match(list.index(9, 0), 0, true, -1, 0)  | []    |
        | proxy.match(proxy.index(0, 0), 1, 'a', -1)    | [1,2] |
        | over.match(over.index(0, 0), 2, 0, -1, 0)     | [3,4] |
        | empty.match(empty.index(0, 0), 0, 1)          | []    |

  @qt-parity
  Rule: A proxy maps indexes to its source and back

    Scenario Outline: <call> is row <row> of <of>
      When the property "got" of "root" is bound to "<call>.row + ' ' + (<call>.model === <of>)"
      Then the property "got" of "root" is "<row>"
      And the log has no warnings

      Examples:
        | call                                  | of    | row     |
        | proxy.mapToSource(proxy.index(0, 0))  | list  | 1 true  |
        | proxy.mapToSource(proxy.index(9, 0))  | null  | -1 true |
        | proxy.mapFromSource(list.index(2, 0)) | proxy | 1 true  |
        | proxy.mapFromSource(list.index(0, 0)) | null  | -1 true |
        | proxy.mapFromSource(list.index(9, 0)) | null  | -1 true |
        | over.mapToSource(over.index(1, 0))    | proxy | 1 true  |
        | over.mapFromSource(proxy.index(1, 0)) | over  | 1 true  |

    Scenario Outline: <call> has an index of another model and is <is>
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"
      And the log has 1 warnings matching "QSortFilterProxyModel: index from wrong model passed to <function>"

      Examples:
        | call                                         | is        | function      |
        | proxy.data(list.index(1, 0), 1)              | undefined | mapToSource   |
        | proxy.setData(list.index(1, 0), 'q', 1)      | false     | mapToSource   |
        | proxy.flags(list.index(1, 0))                | 0         | mapToSource   |
        | proxy.rowCount(list.index(1, 0))             | 0         | mapToSource   |
        | proxy.columnCount(list.index(1, 0))          | 0         | mapToSource   |
        | proxy.hasChildren(list.index(1, 0))          | false     | mapToSource   |
        | proxy.hasIndex(0, 0, list.index(1, 0))       | false     | mapToSource   |
        | proxy.index(0, 0, list.index(1, 0)).valid    | true      | mapToSource   |
        | proxy.mapToSource(list.index(1, 0)).valid    | false     | mapToSource   |
        | proxy.mapFromSource(proxy.index(1, 0)).valid | false     | mapFromSource |

    Scenario Outline: A list takes the index of another model for its row
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"
      And the log has no warnings

      Examples:
        | call                            | is  |
        | list.data(proxy.index(0, 0), 1) | c   |
        | list.flags(proxy.index(0, 0))   | 128 |

  @qt-parity
  Rule: A call with arguments of no use throws

    # The lines of the message and the start of it.
    Scenario Outline: <call> throws a <error>
      When the property "got" of "root" is bound to "thrown(() => <call>)"
      Then the property "got" of "root" is "<error>"

      Examples: an argument that is no index
        | call                      | error                                                                                       |
        | list.data(null)           | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | list.data({})             | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | list.flags(5)             | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | list.rowCount(null)       | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | list.index(0, 0, null)    | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | proxy.mapToSource(1)      | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |
        | proxy.mapFromSource(null) | TypeError: 1 Passing incompatible arguments to C++ functions from JavaScript is not allowed |

      Examples: too few arguments
        | call                            | error                                          |
        | list.flags()                    | Error: 1 Insufficient arguments                |
        | list.parent()                   | Error: 1 Insufficient arguments                |
        | list.sibling(1, 0)              | Error: 1 Insufficient arguments                |
        | proxy.mapToSource()             | Error: 1 Insufficient arguments                |
        | proxy.mapFromSource()           | Error: 1 Insufficient arguments                |
        | list.index(0)                   | Error: 3 Unable to determine callable overload |
        | list.hasIndex(0)                | Error: 3 Unable to determine callable overload |
        | list.data()                     | Error: 3 Unable to determine callable overload |
        | list.setData()                  | Error: 3 Unable to determine callable overload |
        | list.match(list.index(0, 0), 0) | Error: 4 Unable to determine callable overload |

  # Qt takes a text for role 0 without a word. No QML can learn a role's
  # number (roleNames is not callable), so here a role has its name too, and
  # a name that is no role's names none.
  @qt-diverges
  Rule: A role may be given by its name

    Scenario Outline: <call> is <is>
      When the property "got" of "root" is bound to "'' + <call>"
      Then the property "got" of "root" is "<is>"

      Examples:
        | call                                                    | is        |
        | list.data(list.index(0, 0), 't')                        | c         |
        | proxy.data(proxy.index(0, 0), 't')                      | 3         |
        | over.data(over.index(1, 0), 'n')                        | 1         |
        | list.data(list.index(0, 0), 'none')                     | undefined |
        | rows(list.match(list.index(0, 0), 't', 'a', -1))        | [2,3]     |
        | rows(list.match(list.index(0, 0), 'none', true, -1, 0)) | []        |

    Scenario: A row is written by the name of its role
      When the method "write" of "root" is called with 0, "x", "t"
      Then the property "got" of "root" is "true string x"
      And the property "told" of "root" is "0-0[1]"
      When the method "write" of "root" is called with 0, "x", "none"
      Then the property "got" of "root" is "false undefined undefined"

  # Qt warns once for each row about a pattern that is none, in terms of
  # the regular expression it made of it.
  @qt-diverges
  Rule: A pattern that is none is said once and finds nothing

    Scenario Outline: <pattern> is no pattern
      When the property "got" of "root" is bound to "rows(list.match(list.index(0, 0), 1, <pattern>, -1, <flags>))"
      Then the property "got" of "root" is "[]"
      And the log has 1 warnings matching "."
      And the log has a warning matching "QML ListModel: match: .* is no pattern"

      Examples:
        | pattern | flags |
        | '[a'    | 5     |
        | '('     | 4     |
