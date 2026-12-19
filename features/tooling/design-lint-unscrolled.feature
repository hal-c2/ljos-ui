# Sources:
#   docs/design/layout.md#layout-unscrolled
#   crates/ljos_design (the rule, its severity and its wording)
#   https://doc.qt.io/qt-6/qml-qtquick-controls-textarea.html (a TextArea does not scroll on its
#     own; it scrolls as the only child of a ScrollView, or as a Flickable's `TextArea.flickable`)
#   https://doc.qt.io/qt-6/qml-qtquick-text.html#elide-prop (wrapped text elides only once its
#     height or maximumLineCount is set)
#   https://doc.qt.io/qt-6/qtquicklayouts-overview.html (a layout sets its children's height
#     itself, from their implicit and Layout.* sizes)
# The design lints are Ljós's own: Qt has nothing to compare them with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1.

@ljos-only @headless
Feature: Content that grows in a fixed height scrolls
  A text area, wrapping text from a binding and a column of repeated rows
  grow with what they hold. Given a fixed height and nothing that scrolls
  them, what does not fit is cut off or drawn over what lies below, and
  `ljos check` and `qml_lint` warn under `layout-unscrolled`. A height
  counts as fixed only when it is written out: a number, a share of the
  parent's height, a property given one, or arithmetic of these. Any
  other height may follow the content and is left to the runtime audit.
  A `ScrollView` or `Flickable` around it, and text that caps or elides
  its lines, answer the rule.

  Background:
    Given the authoring tools are connected

  Rule: A text area of a fixed height that nothing scrolls is a warning

    Scenario Outline: A text area in <parent> given its height by <height>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        <parent> {
            width: 320; height: 200
            TextArea {
                width: 320
                <height>: 120
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9
      And the answer's "/diagnostics/0/severity" is "warning"
      And the answer's "/diagnostics/0/fix" matches "ScrollView"
      And the answer's "/diagnostics/0/guide" is "docs/design/layout.md#layout-unscrolled"

      Examples:
        | parent       | height                 |
        | Item         | height                 |
        | Item         | implicitHeight         |
        | ColumnLayout | implicitHeight         |
        | ColumnLayout | Layout.preferredHeight |
        | ColumnLayout | Layout.maximumHeight   |

    Scenario Outline: A height written out as <how> is as fixed
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            readonly property int implicitHeightCap: 120
            TextArea {
                width: 320
                height: <height>
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9

      Examples:
        | how                                | height                                 |
        | a share of its parent's height     | parent.height / 2                      |
        | a property that is given a number  | implicitHeightCap                      |
        | arithmetic of those                | implicitHeightCap - parent.height / 10 |

    Scenario: The command line warns, links the guideline and does not fail
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            TextArea {
                width: 320; height: 120
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "Main.qml:7:21: warning:"
      And the command's output mentions "(docs/design/layout.md#layout-unscrolled) [layout-unscrolled]"
      And the command's output mentions "1 files, 0 errors, 1 warnings"

    Scenario: A read-only text area that shows a binding still grows
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property string log: ""
            TextArea {
                width: 320; height: 120
                readOnly: true
                text: root.log
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9

    Scenario: Ljós's own text area of a fixed height
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls

        Item {
            width: 320; height: 200
            TextArea {
                width: 320; height: 120
                Accessible.name: t`Notes`
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.ljos"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 7

  Rule: A text area that scrolls, or whose height follows its text, is left alone

    Scenario: A text area in a ScrollView
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        ScrollView {
            width: 320; height: 120
            TextArea {
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario: A text area that is its Flickable's
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Flickable {
            width: 320; height: 120
            TextArea.flickable: TextArea {
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario Outline: A text area whose height follows <what>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            TextArea {
                width: 320
                height: <height>
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

      Examples:
        | what                | height                                     |
        | its content         | contentHeight + topPadding + bottomPadding |
        | its implicit height | Math.max(implicitHeight, 80)               |

    Scenario Outline: A height read from <what> may follow the content
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property var names: []
            property real cap: frame.height
            ListModel { id: people }
            Item { id: frame; height: 160 }
            Column {
                width: 320
                height: <height>
                Repeater {
                    model: root.names
                    delegate: Label { required property string modelData; text: modelData }
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

      Examples:
        | what                                   | height            |
        | another item's height                  | frame.height      |
        | a model's count                        | people.count * 40 |
        | a property that is not given a number  | cap               |

    Scenario: A height a layout overrides is no fixed height
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            width: 320
            TextArea {
                Layout.fillWidth: true
                height: 120
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario Outline: A text area whose height <how> is no fixed height
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            TextArea {
                width: 320; height: 120
                <anchors>
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

      Examples:
        | how                             | anchors                                                 |
        | its anchors fill in             | anchors.fill: parent                                    |
        | its top and bottom anchors give | anchors.top: parent.top; anchors.bottom: parent.bottom |

    Scenario: A text area that fills a layout's free height
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            width: 320; height: 200
            TextArea {
                Layout.fillWidth: true
                Layout.fillHeight: true
                implicitHeight: 120
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario: A text area that fills a layout's height up to a maximum
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Layouts

        ColumnLayout {
            width: 320; height: 200
            TextArea {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.maximumHeight: 120
                Accessible.name: qsTr("Notes")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 10

    Scenario: A text area in a Component is placed where it is made
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            Component {
                id: editor
                TextArea {
                    width: 320; height: 120
                    Accessible.name: qsTr("Notes")
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario: A read-only text area of text written out does not grow
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            width: 320; height: 200
            TextArea {
                width: 320; height: 120
                readOnly: true
                text: qsTr("Terms of use")
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

  Rule: Wrapping text from a binding in a fixed height caps or elides its lines

    Scenario: A wrapping label of a fixed height that shows a binding
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Label {
                width: 320; height: 48
                wrapMode: Text.Wrap
                text: root.message
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9
      And the answer's "/diagnostics/0/message" matches "maximumLineCount"

    Scenario: A wrapping label that shrinks its text to its width alone
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Label {
                width: 320; height: 48
                wrapMode: Text.Wrap
                fontSizeMode: Text.HorizontalFit
                text: root.message
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9

    Scenario Outline: A wrapping label of a fixed height that <how>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Label {
                width: 320; height: 48
                wrapMode: Text.Wrap
                <answer>
                text: root.message
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

      Examples:
        | how                     | answer                         |
        | elides its last line    | elide: Text.ElideRight         |
        | caps its lines          | maximumLineCount: 2            |
        | shrinks its text to fit | fontSizeMode: Text.VerticalFit |
        | shrinks its text to fit | fontSizeMode: Text.Fit         |

    Scenario: Ljós's own text that wraps a binding in a fixed height
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Text {
                width: 320; height: 48
                wrap: Text.Wrap
                text: root.message
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.ljos"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 8

    Scenario Outline: A wrapping text whose component <how>
      Given the file "Caption.qml":
        """qml
        import QtQuick

        Text {
            <answer>
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Caption {
                width: 320; height: 48
                wrapMode: Text.Wrap
                text: root.message
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "layout-unscrolled"

      Examples:
        | how                     | answer                         |
        | elides its last line    | elide: Text.ElideRight         |
        | caps its lines          | maximumLineCount: 2            |
        | shrinks its text to fit | fontSizeMode: Text.VerticalFit |

    Scenario: A wrapping text whose component leaves its lines alone
      Given the file "Caption.qml":
        """qml
        import QtQuick

        Text {
            color: "black"
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Caption {
                width: 320; height: 48
                wrapMode: Text.Wrap
                text: root.message
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "Main.qml:8:21: warning:"
      And the command's output mentions "[layout-unscrolled]"

    Scenario: A label that does not wrap keeps to its one line
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property string message: ""
            Label {
                width: 320; height: 48
                elide: Text.ElideRight
                text: root.message
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

  Rule: A column of repeated rows in a fixed height scrolls

    Scenario: A column of a fixed height that repeats a model's rows
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property var names: []
            Column {
                width: 320; height: 160
                Repeater {
                    model: root.names
                    delegate: Label { required property string modelData; text: modelData }
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-unscrolled"
      And the answer's "/diagnostics/0/line" is 9
      And the answer's "/diagnostics/0/message" matches "Flickable"

    Scenario: A column of repeated rows in a Flickable
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Flickable {
            id: root
            width: 320; height: 200
            contentHeight: rows.height
            property var names: []
            Column {
                id: rows
                width: 320; height: 160
                Repeater {
                    model: root.names
                    delegate: Label { required property string modelData; text: modelData }
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

    Scenario Outline: A column of <rows>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            id: root
            width: 320; height: 200
            property var names: []
            Column {
                <size>
                Repeater {
                    model: <model>
                    delegate: Label { required property string modelData; text: modelData }
                }
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer does not contain "layout-unscrolled"

      Examples:
        | rows                                  | size                    | model             |
        | repeated rows whose height follows    | width: 320              | root.names        |
        | a count written out in a fixed height | width: 320; height: 160 | 3                 |
        | rows written out in a fixed height    | width: 320; height: 160 | ["Name", "Email"] |
