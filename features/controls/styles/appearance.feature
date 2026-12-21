# Sources:
#   docs/DIALECT.md §4.16 (a file changes look by its import alone)
#   https://github.com/hal-c2/ljos-ui/issues/1260 (the design: one Appearance, each look an adapter)
#   m3.material.io/styles/color/roles (the tones of the seed #6750a4)

# What an app asks of a subtree is the same in every look: light or
# dark, an accent, more contrast, a ground and the colour on it. That is
# `Appearance` of `Ljos.Design`, which every `Ljos.Controls*` module has
# too, and each look draws it its own way.
@ljos-only
Feature: An item's appearance

  # The tones are MaterialTheme's for the seed #6750a4: on-surface is
  # #1c1b1f in the light theme and #e4e1e7 in the dark one.
  Rule: An appearance set on an item is the appearance of what is in it

    Scenario: A dark pane in a light window draws what is in it dark
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Label { objectName: "outside"; text: "Ag" }
          Pane {
            Appearance.dark: true
            Label { objectName: "inside"; text: "Ag" }
          }
        }
        """
      Then the property "color" of "outside" is "#1c1b1f"
      And the property "color" of "inside" is "#e4e1e7"

    Scenario: What is in an item reads the appearance it is in
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Item {
          Item { objectName: "outside"; property bool dark: Appearance.dark }
          Pane {
            Appearance.dark: true
            Item { objectName: "inside"; property bool dark: Appearance.dark }
          }
        }
        """
      Then the property "dark" of "outside" is false
      And the property "dark" of "inside" is true

    Scenario: An appearance an item changes reaches what is in it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          id: root
          objectName: "root"
          property bool night: false
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Pane {
            Appearance.dark: root.night
            Pane { Label { objectName: "inside"; text: "Ag" } }
          }
        }
        """
      Then the property "color" of "inside" is "#1c1b1f"
      When the property "night" of "root" is set to true
      Then the property "color" of "inside" is "#e4e1e7"

    # A look draws what no item sets as its window's scheme does, which
    # follows Ljos.Design's Colors unless the app sets it.
    Scenario: What no item sets is the look's window scheme's, and follows it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          id: root
          objectName: "root"
          property bool night: false
          onNightChanged: MaterialTheme.dark = night
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Label { objectName: "outside"; text: "Ag" }
          Pane {
            Appearance.accent: "#6750a4"
            Label { objectName: "inside"; text: "Ag" }
          }
        }
        """
      When the property "night" of "root" is set to true
      Then the property "color" of "outside" is "#e4e1e7"
      And the property "color" of "inside" is "#e4e1e7"

    Scenario: An accent set on an item derives its colours again from that accent
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Item { objectName: "outside"; property color primary: Material.scheme.primary }
          Pane {
            Appearance.accent: "#009688"
            Item { objectName: "inside"; property color primary: Material.scheme.primary }
          }
        }
        """
      Then the property "primary" of "outside" is "#6750a4"
      And the property "primary" of "inside" is "#006a60"

    Scenario: A dark item in a dark one may be light again
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Pane {
            Appearance.dark: true
            Pane {
              Appearance.dark: false
              Label { objectName: "inside"; text: "Ag" }
            }
          }
        }
        """
      Then the property "color" of "inside" is "#1c1b1f"

    Scenario: A colour an item sets is the colour of what is in it, however dark
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Pane {
            Appearance.onSurface: "#234567"
            Label { objectName: "light"; text: "Ag" }
            Pane {
              Appearance.dark: true
              Label { objectName: "dark"; text: "Ag" }
            }
          }
        }
        """
      Then the property "color" of "light" is "#234567"
      And the property "color" of "dark" is "#234567"

    Scenario: A colour no item above sets any longer is derived again
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          id: root
          objectName: "root"
          property bool moved: false
          onMovedChanged: inner.parent = elsewhere
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Item { id: elsewhere }
          Pane {
            Appearance.onSurface: "#234567"
            Pane {
              id: inner
              Appearance.dark: true
              Label { objectName: "dark"; text: "Ag" }
            }
          }
        }
        """
      Then the property "color" of "dark" is "#234567"
      When the property "moved" of "root" is set to true
      Then the property "color" of "dark" is "#e4e1e7"

    # An animation writes the member, but the item still gives it: what
    # is in it reads the animated value, and the item keeps it when the
    # animation ends (issue #1366).
    Scenario: An appearance an item animates is the appearance of what is in it
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Item {
          id: root
          objectName: "root"
          property bool teal: false
          Item {
            objectName: "scope"
            property color accent: Appearance.accent
            Appearance.accent: root.teal ? "#009688" : "#6750a4"
            Behavior on Appearance.accent { ColorAnimation { duration: 100 } }
            Item { objectName: "inside"; property color accent: Appearance.accent }
          }
        }
        """
      Then the property "accent" of "inside" is "#6750a4"
      When the property "teal" of "root" is set to true
      And 300 milliseconds pass
      Then the property "accent" of "scope" is "#009688"
      And the property "accent" of "inside" is "#009688"

  Rule: A component of no look reads the appearance it is in

    Scenario: A component that imports only Ljos.Design picks by the appearance around it
      Given the system setting "color scheme" is "light"
      And the file "Logo.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Item {
          property string picked: Appearance.dark ? "dark" : "light"
          property bool contrast: Appearance.highContrast
        }
        """
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Item {
          Logo { objectName: "plain" }
          Item {
            Appearance.dark: true
            Logo { objectName: "night" }
          }
          Item {
            Appearance.highContrast: true
            Logo { objectName: "contrast" }
          }
        }
        """
      Then the property "picked" of "plain" is "light"
      And the property "contrast" of "plain" is false
      And the property "picked" of "night" is "dark"
      And the property "picked" of "contrast" is "light"
      And the property "contrast" of "contrast" is true

    Scenario: What no item sets follows the platform's colour scheme
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Design
        Item {
          Item { objectName: "plain"; property bool dark: Appearance.dark }
          Item {
            Appearance.accent: "#009688"
            Item { objectName: "tinted"; property bool dark: Appearance.dark }
          }
        }
        """
      When the system setting "color scheme" changes to "dark"
      Then the property "dark" of "plain" is true
      And the property "dark" of "tinted" is true

  # `Material.dark`, `.seed`, `.surface` and `.onSurface` were Material's
  # before every look had them; they stay a release as Appearance's.
  Rule: Material's members that every look has now are Appearance's

    Scenario: Material.dark still makes what is in an item dark
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Pane {
            Material.dark: true
            Item { objectName: "inside"; property bool dark: Appearance.dark }
            Label { objectName: "label"; text: "Ag" }
          }
        }
        """
      Then the property "dark" of "inside" is true
      And the property "color" of "label" is "#e4e1e7"

    @headless
    Scenario: The check names Appearance's member for each of Material's
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          Material.dark: true
          Material.seed: "#6750a4"
          Material.surface: "#fef7ff"
          Material.onSurface: "#1d1b20"
          Material.surfaceContainer: "#f3edf7"
          Material.elevation: 2
          Label { text: "Ag" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:4:3: warning: `Material.dark` is `Appearance.dark` now, which every look of Ljos.Controls has: write that; `Material.dark` goes in a later release [renamed-member]
        Card.ljos:5:3: warning: `Material.seed` is `Appearance.accent` now, which every look of Ljos.Controls has: write that; `Material.seed` goes in a later release [renamed-member]
        Card.ljos:6:3: warning: `Material.surface` is `Appearance.surface` now, which every look of Ljos.Controls has: write that; `Material.surface` goes in a later release [renamed-member]
        Card.ljos:7:3: warning: `Material.onSurface` is `Appearance.onSurface` now, which every look of Ljos.Controls has: write that; `Material.onSurface` goes in a later release [renamed-member]
        1 files, 0 errors, 4 warnings
        """

    @headless
    Scenario: The check names Appearance under the name Material is imported as
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material as M
        M.Pane {
          M.Material.dark: true
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:4:3: warning: `M.Material.dark` is `M.Appearance.dark` now, which every look of Ljos.Controls has: write that; `M.Material.dark` goes in a later release [renamed-member]
        1 files, 0 errors, 1 warnings
        """

    @headless
    Scenario: The check names Appearance for a script's write to Material's member
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          id: p
          function night(): void { p.Material.dark = true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:5:28: warning: `p.Material.dark` is `p.Appearance.dark` now, which every look of Ljos.Controls has: write that; `p.Material.dark` goes in a later release [renamed-member]
        1 files, 0 errors, 1 warnings
        """

    # The member every look has is named on the object written, however
    # the receiver is written (issue #1366).
    @headless
    Scenario: The check names Appearance on the object a parenthesised receiver writes
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          id: p
          function night(): void { (p.Material).dark = true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:5:28: warning: `(p.Material).dark` is `p.Appearance.dark` now, which every look of Ljos.Controls has: write that; `(p.Material).dark` goes in a later release [renamed-member]
        1 files, 0 errors, 1 warnings
        """

    # Parentheses around the object Material is attached to are not part
    # of the object named either.
    @headless
    Scenario: The check names Appearance on a parenthesised object a write reaches Material through
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          id: p
          function night(): void { (p).Material.dark = true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:5:28: warning: `(p).Material.dark` is `p.Appearance.dark` now, which every look of Ljos.Controls has: write that; `(p).Material.dark` goes in a later release [renamed-member]
        1 files, 0 errors, 1 warnings
        """

    # A warning where an error starts does not stand in for the error.
    @headless
    Scenario: A write to Material's member that is also wrongly typed is told both ways
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          id: p
          function f(): number { return p.Material.dark = true }
        }
        """
      When the files are checked
      Then the check reports:
        """
        Card.ljos:5:26: error: this function returns a number; this gives it a boolean [ts-assign-type]
        Card.ljos:5:33: warning: `p.Material.dark` is `p.Appearance.dark` now, which every look of Ljos.Controls has: write that; `p.Material.dark` goes in a later release [renamed-member]
        1 files, 1 errors, 1 warnings
        ljos: 1 errors
        """

    @headless
    Scenario: A file that writes Appearance has nothing to report
      Given the file "Card.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          Appearance.dark: true
          Appearance.accent: "#6750a4"
          Appearance.highContrast: false
          Material.surfaceContainer: "#f3edf7"
          Material.elevation: 2
          Label { text: "Ag" }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

    # Only a write is renamed: a read gives the same value under either
    # name, so reading Material's member is left as it is.
    @headless
    Scenario: A read of Material's member has nothing to report
      Given the file "Card.ljos" without its indentation:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          id: p
          property bool night: p.Material.dark
          function dark(): bool { return p.Material.dark }
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """

  # Fluent, Windows, iOS and macOS draw a scheme of roles, as Material
  # does: an item that sets a member of Appearance draws what is in it
  # with a scheme of the look's own (DECISION: the accent is Fluent's and
  # macOS's `accent`, Windows' `highlight` and iOS's `tint`; the ground
  # and the colour on it are the roles a Pane and a Label draw with).
  Rule: Every look with a scheme draws an item's appearance

    Scenario Outline: A dark pane in a light window draws its label as <module> draws it in the dark
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<module>
        Item {
          id: root
          objectName: "root"
          property bool taken: false
          property color kept
          onTakenChanged: kept = inside.color
          property bool same: "" + outside.color === "" + kept
          Label { id: outside; text: "Ag" }
          Pane {
            Appearance.dark: true
            Label { id: inside; text: "Ag" }
          }
        }
        """
      When the property "taken" of "root" is set to true
      Then the property "same" of "root" is false
      When the system setting "color scheme" changes to "dark"
      Then the property "same" of "root" is true

      Examples:
        | module  |
        | Fluent  |
        | Windows |
        | iOS     |
        | macOS   |

    Scenario Outline: The colour on a ground an item sets is its <module> label's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<module>
        Item {
          Label { objectName: "outside"; text: "Ag" }
          Pane {
            Appearance.onSurface: "#234567"
            Pane {
              Appearance.dark: true
              Label { objectName: "inside"; text: "Ag" }
            }
          }
        }
        """
      Then the property "color" of "inside" is "#234567"
      And the property "color" of "outside" is not "#234567"

      Examples:
        | module  |
        | Fluent  |
        | Windows |
        | iOS     |
        | macOS   |

    # A control's first read of its scheme is made while the control is,
    # in a grouped binding such as `font.pixelSize`: the scheme is there
    # already, so nothing is read off null.
    Scenario Outline: A <module> control has its scheme from the moment it is made
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<module>
        Item {
          Switch { objectName: "outside"; text: "Ag" }
          Pane {
            Appearance.dark: true
            Switch { objectName: "inside"; text: "Ag" }
          }
        }
        """
      Then the log has no warnings

      Examples:
        | module  |
        | Fluent  |
        | Windows |
        | iOS     |
        | macOS   |

    # A part a macOS control draws with (its bezel, a toolbar item's plate)
    # reads the control's scheme too, not the app's MacOSTheme: in a dark
    # pane of a light window the bezel's glass and the plate are dark.
    Scenario: A macOS toolbar item's bezel and plate are drawn in the appearance it is in
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.macOS
        Item {
          Pane {
            Appearance.dark: true
            ToolButton { objectName: "control"; iconName: "share" }
          }
        }
        """
      Then the property "color" of "itemPlate" is "#1affffff"
      And the property "schemeDark" of "bezelGlass" is true

  # Basic and Fusion draw with `palette`: an item that sets a member of
  # Appearance gives the controls in it the look's colours for its light
  # or dark and its accent, and its ground and the colour on it are the
  # palette's window and windowText (DECISION: the palette has no colours
  # of more contrast, so `highContrast` changes nothing in these looks;
  # a palette a control or an item above it sets is still the author's,
  # and wins).
  Rule: The looks that draw with a palette draw an item's appearance

    Scenario Outline: A dark pane in a light window draws its <module> label as it is drawn in the dark
      Given the system setting "color scheme" is "light"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<module>
        Item {
          id: root
          objectName: "root"
          property bool taken: false
          property color kept
          onTakenChanged: kept = inside.color
          property bool same: "" + outside.color === "" + kept
          Label { id: outside; text: "Ag" }
          Pane {
            Appearance.dark: true
            Label { id: inside; text: "Ag" }
          }
        }
        """
      When the property "taken" of "root" is set to true
      Then the property "same" of "root" is false
      When the system setting "color scheme" changes to "dark"
      Then the property "same" of "root" is true

      Examples:
        | module |
        | Basic  |
        | Fusion |

    Scenario Outline: The colour on a ground an item sets is its <module> label's
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.<module>
        Item {
          Label { objectName: "outside"; text: "Ag" }
          Pane {
            Appearance.onSurface: "#234567"
            Pane {
              Appearance.dark: true
              Label { objectName: "inside"; text: "Ag" }
            }
          }
        }
        """
      Then the property "color" of "inside" is "#234567"
      And the property "color" of "outside" is not "#234567"

      Examples:
        | module |
        | Basic  |
        | Fusion |

    Scenario: A palette an item sets is the author's, whatever its appearance
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Basic
        Pane {
          palette.windowText: "#345678"
          Appearance.dark: true
          Label { objectName: "inside"; text: "Ag" }
        }
        """
      Then the property "color" of "inside" is "#345678"

  # `ljos migrate` takes each of Qt's styles imported by name to Ljós's
  # look of the same name (#1273). None of these has an attached theme
  # of its own, so the import alone changes: what the file then asks of
  # the look is Appearance's, as above.
  @headless
  Rule: Qt's other styles by name are migrated to Ljós's look of the same name

    Scenario Outline: A pane of <qt> is migrated to <ljos>
      Given the file "Main.qml":
        """qml
        import QtQuick
        import <qt>
        Pane {
          Column {
            Button { text: "Go" }
            Label { text: "Ag" }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output does not mention "kept ./Main.qml"
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import <ljos>
        Pane {
          Column {
            Button { text: "Go" }
            Label { text: "Ag" }
          }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

      Examples:
        | qt                            | ljos                  |
        | QtQuick.Controls.Fusion       | Ljos.Controls.Fusion  |
        | QtQuick.Controls.macOS        | Ljos.Controls.macOS   |
        | QtQuick.Controls.iOS          | Ljos.Controls.iOS     |
        | QtQuick.Controls.Windows      | Ljos.Controls.Windows |
        | QtQuick.Controls.FluentWinUI3 | Ljos.Controls.Fluent  |
