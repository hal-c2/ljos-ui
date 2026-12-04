# Sources:
#   https://developer.apple.com/design/human-interface-guidelines/materials
#   https://developer.apple.com/design/human-interface-guidelines/accessibility
#   https://developer.apple.com/documentation/appkit/nsworkspace
#   https://developer.apple.com/documentation/uikit/uiaccessibility
#   https://developer.apple.com/documentation/foundation/nsuserdefaults
#   docs/research/liquid-glass.md (section 7, the settings)
#   docs/ARCHITECTURE.md (section 14, SystemPrefs)
# Qt has none of these settings: reducedTransparency,
# differentiateWithoutColor, showBorders, liquidGlass, glassTint and
# glassLook are ours,
# and the oracle cannot change what its platform prefers, so these scenarios
# run on Ljós only.

@ljos-only @a11y
Feature: The settings Liquid Glass follows reach the application
  Reduced transparency, differentiate without colour and button shapes are
  accessibility settings of the system; whether it draws Liquid Glass, and
  how far that glass goes from Clear to Tinted, are its look. The Liquid
  Glass setting is a slider: glassTint is where it stands, from 0 (Clear)
  to 1 (Tinted), and glassLook is the nearer end. An application reads
  them from Qt.styleHints, or from the Materials singleton of Ljos.Design,
  and its bindings follow when one changes.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos.Design
      Item {
        objectName: "root"
        property var transparency: Qt.styleHints.accessibility.reducedTransparency
        property var shapes: Qt.styleHints.accessibility.differentiateWithoutColor
        property var outlines: Qt.styleHints.accessibility.showBorders
        property var glass: Qt.styleHints.liquidGlass
        property var look: Qt.styleHints.glassLook
        property var tint: Qt.styleHints.glassTint
        property real amount: Materials.glassTint
        property bool solid: Materials.reducedTransparency
        property bool borders: Materials.borders
        property bool liquid: Materials.liquidGlass
        property int material: Materials.glassLook
        property bool tinted: Materials.glassLook === Materials.Tinted
        property var looks: [Materials.Clear, Materials.Tinted]
      }
      """

  Rule: A system that says nothing asks for nothing

    Scenario Outline: Each setting starts as no
      Then the property "<property>" of "root" is <read>

      Examples:
        | property     | read  |
        | transparency | false |
        | shapes       | false |
        | outlines     | false |
        | glass        | false |
        | look         | 0     |
        | tint         | 0     |
        | amount       | 0     |
        | solid        | false |
        | borders      | false |
        | liquid       | false |
        | material     | 0     |
        | tinted       | false |

    Scenario: The looks have the numbers of Qt.styleHints.glassLook
      Then the property "looks" of "root" is [0, 1]

  Rule: A binding follows a setting that changes

    Scenario Outline: A changed setting is read at once
      When the system setting "<setting>" changes to <given>
      Then the property "<property>" of "root" is <read>

      Examples:
        | setting                     | given    | property     | read |
        | reduced transparency        | true     | transparency | true |
        | reduced transparency        | true     | solid        | true |
        | differentiate without color | true     | shapes       | true |
        | differentiate without color | true     | borders      | true |
        | show borders                | true     | outlines     | true |
        | show borders                | true     | borders      | true |
        | liquid glass                | true     | glass        | true |
        | liquid glass                | true     | liquid       | true |
        | glass look                  | "tinted" | look         | 1    |
        | glass look                  | "tinted" | material     | 1    |
        | glass look                  | "tinted" | tinted       | true |

    Scenario Outline: A setting that changes back is read again
      When the system setting "<setting>" changes to <given>
      And the system setting "<setting>" changes to <back>
      Then the property "<property>" of "root" is <read>

      Examples:
        | setting                     | given    | back    | property | read  |
        | reduced transparency        | true     | false   | solid    | false |
        | differentiate without color | true     | false   | borders  | false |
        | show borders                | true     | false   | borders  | false |
        | liquid glass                | true     | false   | liquid   | false |
        | glass look                  | "tinted" | "clear" | material | 0     |

    Scenario: Borders stay while either setting asks for them
      When the system setting "show borders" changes to true
      And the system setting "differentiate without color" changes to true
      And the system setting "show borders" changes to false
      Then the property "borders" of "root" is true

  Rule: The tint is where the slider stands, and the look is its nearer end

    Scenario Outline: A tint is read, and the look follows it
      When the system setting "glass tint" changes to <tint>
      Then the property "tint" of "root" is <tint>
      And the property "amount" of "root" is <tint>
      And the property "look" of "root" is <look>
      And the property "material" of "root" is <look>

      Examples:
        | tint  | look |
        | 0     | 0    |
        | 0.387 | 0    |
        | 0.5   | 1    |
        | 1     | 1    |

    Scenario Outline: A look is the end of the slider it names
      When the system setting "glass tint" changes to 0.387
      And the system setting "glass look" changes to <look>
      Then the property "tint" of "root" is <tint>

      Examples:
        | look     | tint |
        | "tinted" | 1    |
        | "clear"  | 0    |

    Scenario Outline: A tint outside the slider is held to it
      When the system setting "glass tint" changes to <given>
      Then the property "tint" of "root" is <read>

      Examples:
        | given | read |
        | 1.5   | 1    |
        | -0.2  | 0    |

  Rule: What the application sets stays over what the system says

    Scenario: Reduced transparency the application set stays when the system's changes
      When the application sets the system setting "reduced transparency" to true
      And the system setting "reduced transparency" changes to true
      And the system setting "reduced transparency" changes to false
      Then the property "solid" of "root" is true

    Scenario: Liquid Glass the application turned off stays off on a system that has it
      When the system setting "liquid glass" changes to true
      And the application sets the system setting "liquid glass" to false
      And the system setting "liquid glass" changes to false
      And the system setting "liquid glass" changes to true
      Then the property "liquid" of "root" is false

    Scenario: A look the application chose stays when the system's changes
      When the application sets the system setting "glass look" to "tinted"
      And the system setting "glass look" changes to "tinted"
      And the system setting "glass look" changes to "clear"
      Then the property "material" of "root" is 1

    Scenario: A tint the application chose stays when the system's changes
      When the application sets the system setting "glass tint" to 0.8
      And the system setting "glass tint" changes to 0.387
      Then the property "tint" of "root" is 0.8
      And the property "look" of "root" is 1
