# Sources:
#   docs/ARCHITECTURE.md (the web facade: one Rust source for the desktop and wasm32)
#   docs/MIGRATION.md (native types: #[ljos(list)], default properties, models from Rust)
#   https://doc.qt.io/qt-6/qtqml-syntax-objectattributes.html#default-properties

# The runner has no web surface yet: these scenarios run on wasm32 in ljos-web's
# examples/wasm-gauge (tests/plots.spec.js), whose types Example.Plots are the native
# ones below, built from the same Rust source for both. `measure` is a method
# of Plot and Chart that reads what the scenario asks about from Rust into the
# read-only properties it names.
@ljos-only @blocked
Feature: Native types with object lists, models and structured values on the web
  A native type written in Rust keeps what it means when the same source
  is built for the browser. The objects declared inside it are appended to
  its default list property, through the list's append hook, and its Rust
  reads that list as it does on the desktop. A paint that reads the list is
  painted again when an object is added or removed, and when a property of
  an object that it read changes. A model it is given reads through the
  same Rust model API, and hears rows that are appended. A structured value
  comes to Rust as data. An item that keeps Item's default property finds
  its plain objects in its resources, and all it holds in its children. A
  change hook hears a property's first value as it hears later ones.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Example.Plots
      Item {
        Plot {
          id: plot; objectName: "plot"
          width: 100; height: 40
          model: ListModel { id: days; ListElement { day: 1 } ListElement { day: 4 } }
          info: ({ title: "week", points: [1, 2.5, null], wide: true })
          Mark { objectName: "a"; value: 2 }
          Mark { objectName: "b"; value: 3 }
          function addDay() { days.append({ day: 9 }) }
          function keepFirst() { marks = [marks[0]] }
        }
        Chart {
          objectName: "chart"; y: 50; width: 100; height: 40
          Series {
            id: first; objectName: "first"
            label: "a"; top: 4; shown: true
            values: [1, 2]; names: ["x", "y"]; axis: first
          }
          Series { label: "b"; function twice(v) { return v * 2 } function refuse() { throw new Error("refused") } }
          Rectangle { width: 4; height: 4 }
        }
      }
      """

  Scenario: The objects declared inside are appended to the default list
    When the method "measure" of "plot" is called
    Then the property "appended" of "plot" is 2
    And the property "markCount" of "plot" is 2
    And the property "markTotal" of "plot" is 5

  Scenario: A paint that read a mark is painted again when the mark changes
    When the property "value" of "a" is set to 7
    And the method "measure" of "plot" is called
    Then the property "paintedTotal" of "plot" is 10

  Scenario: A paint that read the list is painted again when a mark is taken out
    When the method "keepFirst" of "plot" is called
    And the method "measure" of "plot" is called
    Then the property "paintedTotal" of "plot" is 2

  Scenario: A model is read through the Rust model API
    When the method "measure" of "plot" is called
    Then the property "rows" of "plot" is 2
    And the property "dayTotal" of "plot" is 5

  Scenario: Rows appended to a ListModel reach a Rust listener as rows inserted
    When the method "addDay" of "plot" is called
    And the method "measure" of "plot" is called
    Then the property "inserted" of "plot" is 1
    And the property "rows" of "plot" is 3
    And the property "dayTotal" of "plot" is 14

  Scenario: A structured value comes to Rust as data
    When the method "measure" of "plot" is called
    Then the property "infoSummary" of "plot" is "week:3:true"

  Scenario: An item's plain objects are its resources, and its children all it holds
    When the method "measure" of "chart" is called
    Then the property "seriesCount" of "chart" is 2
    And the property "labels" of "chart" is "a,b"
    And the property "childCount" of "chart" is 3

  Scenario: Rust calls a method of an object declared inside, and hears what it returns
    # Through Engine::invoke_by_name, as natively: an Instantiator's
    # objectAt is how a chart finds the series it made.
    When the method "measure" of "chart" is called
    Then the property "twice" of "chart" is 8

  Scenario: Rust calling a method an object does not have hears an error
    # measure asks "b" for a method it lacks and keeps whether that erred.
    When the method "measure" of "chart" is called
    Then the property "missingErred" of "chart" is true

  Scenario: What a method throws comes to Rust as an error, with its message
    When the method "measure" of "chart" is called
    Then the property "thrown" of "chart" is "refused"

  Scenario: A change hook hears each property's first value, and later ones
    # label, top, shown, values, names and axis: each given a value that is
    # not its Default.
    Then the property "changes" of "first" is 6
    When the property "label" of "first" is set to null
    Then the property "changes" of "first" is 7
