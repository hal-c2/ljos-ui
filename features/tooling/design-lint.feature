# Sources:
#   docs/design/README.md (severity, `ljos-allow`), docs/design/motion.md,
#   docs/design/accessibility.md
#   crates/ljos_design (the rules, their severities and limits)
# The design lints are Ljós's own: Qt has nothing to compare them with.
# A file given here is written without the spaces its doc string is indented by, so the
# first column of a line is 1.

@ljos-only @headless
Feature: The design rules a file's source can show
  `ljos check` and the authoring tool `qml_lint` report each design rule
  the source alone can tell, under the rule's code, with what to write
  instead and a link to its guideline. An error is certain and fails the
  check; a warning is kept with a reason in an `ljos-allow` comment; a
  hint is advice for the author and the agent alone.

  Background:
    Given the authoring tools are connected
    And the file "Main.qml":
      """qml
      import QtQuick
      import QtQuick.Controls

      Item {
          Image {
              source: "logo.png"
          }
          Popup {
              enter: Transition {
                  NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150; easing.type: Easing.OutBounce }
              }
          }
      }
      """

  Rule: A finding names its rule, what to write and where it is explained

    Scenario: The agent is told the code, the severity, the fix and the guideline
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/1/code" is "motion-bounce"
      And the answer's "/diagnostics/1/line" is 10
      And the answer's "/diagnostics/1/severity" is "warning"
      And the answer's "/diagnostics/1/fix" matches "critically damped spring"
      And the answer's "/diagnostics/1/guide" is "docs/design/motion.md#motion-bounce"

    Scenario: The command line gives the guideline with each finding
      When the author runs "ljos check ."
      Then the command's output mentions "(docs/design/motion.md#motion-bounce) [motion-bounce]"
      And the command's output mentions "(docs/design/accessibility.md#a11y-unnamed-image) [a11y-unnamed-image]"

    Scenario: Each rule's guideline can be read from its code
      When the agent reads the resource "ljos://lints"
      Then the resource contains "docs/design/motion.md#motion-ease-in-enter"
      And the resource contains "docs/design/color.md#color-text-contrast"
      And the resource contains "docs/design/README.md#lint-allow-without-reason"

  Rule: The severity decides whether the check fails

    Scenario: Warnings alone do not fail the check
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 2 warnings"

    Scenario: An error fails the check
      Given the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            MouseArea {
                anchors.fill: parent
                Keys.onReturnPressed: console.log("pressed")
                onClicked: console.log("pressed")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.qml:4:5: error:"
      And the command's output mentions "[a11y-unnamed-interactive]"

    Scenario: Code that is not one's own is reported with nothing failing
      Given the file "Main.qml":
        """qml
        import QtQuick

        Rectangle {
            MouseArea {
                anchors.fill: parent
                Keys.onReturnPressed: console.log("pressed")
                onClicked: console.log("pressed")
            }
        }
        """
      When the author runs "ljos check --lint=warn ."
      Then the command exits with status 0
      And the command's output mentions "Main.qml:4:5: warning:"

  Rule: A warning is kept with its reason written beside it

    Scenario: An allow with a reason keeps the warning of the object it opens
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            Image {
                source: "logo.png"
                Accessible.ignored: true
            }
            // ljos-allow(motion-bounce): the popup lands once, on the first run only
            Popup {
                enter: Transition {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150; easing.type: Easing.OutBounce }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output mentions "1 files, 0 errors, 0 warnings"

    Scenario: An allow without a reason is an error
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls

        Item {
            // ljos-allow(motion-bounce)
            Popup {
                enter: Transition {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: 150; easing.type: Easing.OutBounce }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.qml:5:5: error:"
      And the command's output mentions "[lint-allow-without-reason]"

    Scenario: An allow that keeps nothing is a hint
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            // ljos-allow(motion-stagger): the list no longer staggers
            Rectangle {
                width: 10
                height: 10
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.qml"]}
        """
      Then the answer's "/diagnostics/0/code" is "lint-allow-unused"
      And the answer's "/diagnostics/0/severity" is "hint"
      And the answer's "/diagnostics/0/line" is 4

  Rule: An object has what its component's own definition sets

    Scenario: A text component that wraps in its definition is not told to wrap where it is used
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 200
            property string name: "x"

            component Wrapped: Text {
                wrapMode: Text.Wrap
            }

            Wrapped {
                width: root.width
                text: root.name
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "text-unbounded-dynamic"

    Scenario: A text component of its own file that elides is not told to where it is used
      Given the file "Elided.qml":
        """qml
        import QtQuick

        Text {
            elide: Text.ElideRight
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 200
            property string name: "x"

            Elided {
                width: root.width
                text: root.name
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "text-unbounded-dynamic"

    Scenario: A text component that neither wraps nor elides is told to where it is used
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 200
            property string name: "x"

            component Plain: Text {
                color: "black"
            }

            Plain {
                width: root.width
                text: root.name
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Main.qml:14:9: warning:"
      And the command's output mentions "[text-unbounded-dynamic]"

  Rule: A text is named by what it shows

    Scenario: A tap that follows a link in a text needs no name besides the text
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 300
            height: 200
            property string page: "<p>See <a href=\"https://example.com\">the docs</a>.</p>"

            Text {
                id: body
                width: root.width
                text: root.page
                textFormat: Text.RichText
                wrapMode: Text.Wrap

                TapHandler {
                    acceptedDevices: PointerDevice.TouchScreen
                    onTapped: eventPoint => {
                        const link = body.linkAt(eventPoint.position.x, eventPoint.position.y);
                        if (link.length > 0)
                            Qt.openUrlExternally(link);
                    }
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "a11y-unnamed-interactive"

    Scenario: A tap in a text component whose users set its text needs no name besides the text
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            id: root
            width: 300
            height: 200

            component Page: Text {
                id: page
                width: root.width
                textFormat: Text.RichText
                wrapMode: Text.Wrap

                TapHandler {
                    onTapped: eventPoint => {
                        const link = page.linkAt(eventPoint.position.x, eventPoint.position.y);
                        if (link.length > 0)
                            Qt.openUrlExternally(link);
                    }
                }
            }
            Page {
                text: "<p>See <a href=\"https://example.com\">the docs</a>.</p>"
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "a11y-unnamed-interactive"

    Scenario: A tap in a text that is a file's root needs no name besides the text
      Given the file "Page.qml":
        """qml
        import QtQuick

        Text {
            id: page
            textFormat: Text.RichText

            TapHandler {
                onTapped: eventPoint => Qt.openUrlExternally(page.linkAt(eventPoint.position.x, eventPoint.position.y))
            }
        }
        """
      And the file "Main.qml":
        """qml
        import QtQuick

        Item {
            width: 300
            height: 200
            Page { text: "<a href=\"https://example.com\">the docs</a>" }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0
      And the command's output does not mention "a11y-unnamed-interactive"

    Scenario: A tap in a text that shows nothing still needs a name
      Given the file "Main.qml":
        """qml
        import QtQuick

        Item {
            Text {
                width: 100
                height: 20
                TapHandler {
                    onTapped: console.log("tapped")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.qml:7:9: error:"
      And the command's output mentions "[a11y-unnamed-interactive]"

  Rule: Ljós's own API is held to the rules Qt's spelling is

    Scenario: A surface whose fill is written out ignores the colour scheme
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 200
            height: 80
            fill: "#ffffff"
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "Main.ljos:6:5: warning:"
      And the command's output mentions "[color-scheme-ignored]"

    Scenario: A surface whose fill follows the palette is not told it ignores the scheme
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 200
            height: 80
            fill: palette.base
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "color-scheme-ignored"

    Scenario: A fill written out is a colour literal like Qt's color, a hint for the author
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            width: 200
            height: 80
            Rectangle {
                width: 20
                height: 20
                fill: "#3366cc"
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.ljos"]}
        """
      Then the answer's text contains "color-literal"
      And the answer's text contains "#3366cc"

    Scenario: Ljós's own text on Ljós's own rectangle is held to the contrast rule
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 200
            height: 80
            // ljos-allow(color-scheme-ignored): the scenario is about contrast
            fill: "#ffffff"
            Text {
                text: "Faint"
                color: "#eeeeee"
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[color-text-contrast]"

    Scenario: Large Ljós text, sized by font.size, needs only the contrast large text does
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 200
            height: 80
            // ljos-allow(color-scheme-ignored): the scenario is about contrast
            fill: "#ffffff"
            Text {
                text: "Large"
                font.size: 24
                color: "#949494"
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "color-text-contrast"

    Scenario: A Ljós pointer area that reacts to clicks needs a name
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            PointerArea {
                anchors.fill: parent
                onClicked: console.log("pressed")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:4:5: error:"
      And the command's output mentions "`PointerArea` reacts to clicks"

    Scenario: A Ljós tap in an item with no name needs one
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            Item {
                width: 100
                height: 20
                Tap {
                    onTapped: console.log("tapped")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:7:9: error:"
      And the command's output mentions "`Tap` reacts to taps"

    Scenario: A Ljós tap for the secondary button is a second way and needs no name
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            Item {
                width: 100
                height: 20
                Tap {
                    buttons: MouseButton.Right
                    onTapped: console.log("menu")
                }
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "a11y-unnamed-interactive"

    Scenario: A Ljós pointer area for the left button in the dialect's spelling still needs a name
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            PointerArea {
                anchors.fill: parent
                acceptedButtons: MouseButton.Left
                onClicked: console.log("pressed")
            }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 1
      And the command's output mentions "`PointerArea` reacts to clicks"

    Scenario: A Ljós rectangle rounder than the Ljós rectangle it sits in
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Rectangle {
            width: 200
            height: 100
            radius: 6
            fill: palette.window
            Rectangle {
                anchors.fill: parent
                radius: 12
                fill: palette.base
            }
        }
        """
      When the agent calls the tool "qml_lint" with:
        """json
        {"paths": ["Main.ljos"]}
        """
      Then the answer's "/diagnostics/0/code" is "layout-nested-radius"
      And the answer's "/diagnostics/0/line" is 10

    Scenario: Ljós's own text that shows a binding in a bounded box and neither wraps nor elides
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            id: root
            width: 200
            property string name: "x"
            Text {
                width: root.width
                text: root.name
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output mentions "[text-unbounded-dynamic]"

    Scenario: Ljós's own text that wraps is not told it runs out of its box
      Given the file "Main.ljos":
        """ljos
        import Ljos.Ui

        Item {
            id: root
            width: 200
            property string name: "x"
            Text {
                width: root.width
                text: root.name
                wrap: Text.WordWrap
            }
        }
        """
      When the author runs "ljos check ."
      Then the command's output does not mention "text-unbounded-dynamic"
