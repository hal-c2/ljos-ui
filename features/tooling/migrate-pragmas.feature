# Sources:
#   docs/DIALECT.md (§8, the compat pass and `ljos migrate`)
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html#pragmas
#   https://doc.qt.io/qt-6/qtqml-documents-structure.html#value-type-behavior
# `ljos migrate` is Ljós's own: Qt has nothing to compare it with. Each file
# migrated here is one Qt 6.11.2 loads (qml, offscreen).

@ljos-only @headless
Feature: A file keeps its behavior pragmas through `ljos migrate`
  Whatever a file's pragmas say of a behavior, the migrated file says the same,
  and `ljos fmt` and `ljos check` take it. Under `ValueTypeBehavior:
  Addressable` a script may name a value type (`v as rect`), which Ljós's API
  has no name for: a file that does is kept, and one that does not is migrated
  as any other.

  Scenario Outline: `pragma <pragma>` is migrated as it is
    Given the file "Main.qml":
      """qml
      pragma <pragma>
      import QtQuick

      Item {}
      """
    And the author has run "ljos migrate --write ."
    And the author has run "ljos fmt ."
    When the author runs "ljos check ."
    Then the command exits with status 0
    And the command's output mentions "1 files, 0 errors, 0 warnings"
    And the file "Main.ljos" is:
      """ljos
      pragma <pragma>
      import Ljos.Ui

      Item {}
      """

    Examples:
      | pragma                                                                     |
      | ComponentBehavior: Bound                                                   |
      | ComponentBehavior: Unbound                                                 |
      | ComponentBehavior: "Bound"                                                 |
      | ComponentBehavior: Unbound, Bound                                          |
      | FunctionSignatureBehavior: Ignored                                         |
      | FunctionSignatureBehavior: Enforced                                        |
      | FunctionSignatureBehavior: Ignored, Enforced                               |
      | ListPropertyAssignBehavior: Append                                         |
      | ListPropertyAssignBehavior: Replace                                        |
      | ListPropertyAssignBehavior: ReplaceIfNotDefault                            |
      | ListPropertyAssignBehavior: Append, Replace, ReplaceIfNotDefault           |
      | NativeMethodBehavior: AcceptThisObject                                     |
      | NativeMethodBehavior: RejectThisObject                                     |
      | NativeMethodBehavior: AcceptThisObject, RejectThisObject                   |
      | ValueTypeBehavior: Copy                                                    |
      | ValueTypeBehavior: Reference                                               |
      | ValueTypeBehavior: Addressable                                             |
      | ValueTypeBehavior: Inaddressable                                           |
      | ValueTypeBehavior: Assertable                                              |
      | ValueTypeBehavior: "Addressable"                                           |
      | ValueTypeBehavior: Copy, Reference, Inaddressable, Addressable, Assertable |

  Scenario Outline: <behavior> with its list over two lines goes on one
    Given the file "Main.qml":
      """qml
      pragma <behavior>: <first>,
        <second>
      import QtQuick

      Item {}
      """
    And the author has run "ljos migrate --write ."
    And the author has run "ljos fmt ."
    When the author runs "ljos check ."
    Then the command exits with status 0
    And the command's output mentions "1 files, 0 errors, 0 warnings"
    And the file "Main.ljos" is:
      """ljos
      pragma <behavior>: <first>, <second>
      import Ljos.Ui

      Item {}
      """

    Examples:
      | behavior                   | first            | second           |
      | ComponentBehavior          | Unbound          | Bound            |
      | FunctionSignatureBehavior  | Ignored          | Enforced         |
      | ListPropertyAssignBehavior | Append           | Replace          |
      | NativeMethodBehavior       | AcceptThisObject | RejectThisObject |
      | ValueTypeBehavior          | Addressable      | Assertable       |
      | ValueTypeBehavior          | Inaddressable    | Addressable      |

  Scenario Outline: <behavior> with a comment in its list keeps its lines
    Given the file "Main.qml":
      """qml
      pragma <behavior>: <first>, // why
        <second>
      import QtQuick

      Item {}
      """
    And the author has run "ljos migrate --write ."
    When the author runs "ljos check ."
    Then the command exits with status 0
    And the command's output mentions "1 files, 0 errors, 0 warnings"
    And the file "Main.ljos" is:
      """ljos
      pragma <behavior>: <first>, // why
        <second>
      import Ljos.Ui

      Item {}
      """

    Examples:
      | behavior                   | first            | second           |
      | ComponentBehavior          | Unbound          | Bound            |
      | FunctionSignatureBehavior  | Ignored          | Enforced         |
      | ListPropertyAssignBehavior | Append           | Replace          |
      | NativeMethodBehavior       | AcceptThisObject | RejectThisObject |
      | ValueTypeBehavior          | Addressable      | Assertable       |
      | ValueTypeBehavior          | Inaddressable    | Addressable      |

  Scenario: A name of a value type's that a script writes, declares or is given is no type
    Given the file "Main.qml":
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick

      Item {
          property string shown
          property real point
          signal picked(string color)
          function put(size: real) { point = size }
          onPicked: shown = color
      }
      """
    When the author runs "ljos migrate ."
    Then the command's output mentions "1 files, 1 lowered, 0 kept"

  # As the compiler has it: a handler's script has the parameters of the signal it handles, and
  # `point` is the type to any other.
  Scenario Outline: A handler of <a signal> with a parameter named as a value type is <outcome>
    Given the file "Main.qml":
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick

      Item {
          property string shown
          component Picker: Item { signal picked(string point) }
          <objects>
      }
      """
    When the author runs "ljos migrate ."
    Then the command's output mentions "1 files, <counts>"

    Examples:
      | a signal                 | outcome | counts            | objects                                                                                              |
      | its object's own         | lowered | 1 lowered, 0 kept | Item { signal picked(string point); onPicked: shown = point }                                        |
      | an inline component's    | lowered | 1 lowered, 0 kept | Picker { onPicked: shown = point }                                                                   |
      | its target's             | lowered | 1 lowered, 0 kept | Picker { id: other } Connections { target: other; onPicked: shown = point }                          |
      | another object's         | kept    | 0 lowered, 1 kept | Item { signal picked(string hue); onPicked: shown = point }                                          |
      | an object not its target | kept    | 0 lowered, 1 kept | Item { id: other; signal picked(string hue) } Connections { target: other; onPicked: shown = point } |

  Scenario Outline: A file whose script reads a value type, `<script>`, is kept and says which
    Given the file "Main.qml":
      """qml
      pragma ValueTypeBehavior: Addressable
      import QtQuick

      Item {
          property var held: 1
          property var made: <script>
      }
      """
    When the author runs "ljos migrate ."
    Then the command prints:
      """
      kept ./Main.qml:6:<column>: `<type>` is a value type here, as the file's `pragma ValueTypeBehavior: Addressable` says, and Ljós's API has no names for the value types
      1 files, 0 lowered, 1 kept
      """

    Examples:
      | script                | type   | column |
      | held as rect          | rect   | 32     |
      | held as string        | string | 32     |
      | held instanceof color | color  | 40     |
      | typeof size           | size   | 31     |
