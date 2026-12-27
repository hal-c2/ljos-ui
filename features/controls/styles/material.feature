# Sources:
#   https://doc.qt.io/qt-6/qtquickcontrols-material.html
#   https://doc.qt.io/qt-6/qtquickcontrols-styles.html
#   https://doc.qt.io/qt-6/qtquickcontrols-configuration.html
#   https://doc.qt.io/qt-6/qtquickcontrols-environment.html
#   https://m3.material.io/styles/color/roles
#   https://m3.material.io/styles/shape/corner-radius-scale
#   https://m3.material.io/foundations/layout/understanding-layout/density
#   https://m3.material.io/components/buttons/specs
#   https://m3.material.io/components/text-fields/specs
#   https://m3.material.io/components/menus/specs
#   https://m3.material.io/components/switch/specs
#   docs/research/native-styles.md
#   crates/ljos_styles/qml/QtQuick/Controls/Material/impl/README.md
# Verified on Qt 6.12.1 (qml6, offscreen).
# What the Qt docs promise is written to be checked on qml6 and gains
# `@qt-parity` once it is; numbers no page states (the dense heights, a
# radius per scale) are our assumption until then and carry no oracle tag.
# Ljos.Controls.Material has no Qt counterpart: `@ljos-only`.

Feature: The Material style, in Qt's API and in Ljós's
  QtQuick.Controls.Material draws every control Qt's Basic style has in
  Material 3, with the attached Material properties Qt documents, and
  falls back to Basic for the few Qt's Material style has no look of its
  own for (Control, DayOfWeekRow, MonthGrid, WeekNumberColumn,
  TableViewDelegate). Ljos.Controls.Material is the same look in Ljós's
  own API: every name Ljos.Controls has, with the same properties, drawn
  from a MaterialTheme of M3 colour roles derived from the design's
  accent.

  Rule: An application chooses the style by import, by variable or by file

    Scenario: Importing QtQuick.Controls.Material draws a button in Material
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Button { objectName: "b"; text: "Ag" }
        """
      Then the property "background.radius" of "b" is 20
      And the property "leftPadding" of "b" is 24

    Scenario: QT_QUICK_CONTROLS_STYLE chooses Material for QtQuick.Controls
      Given the application starts with the controls style "Material"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "b"; text: "Ag" }
        """
      Then the property "background.radius" of "b" is 20

    Scenario: The configuration file chooses Material for QtQuick.Controls
      Given the application starts with the controls configuration:
        """
        [Controls]
        Style=Material
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls
        Button { objectName: "b"; text: "Ag" }
        """
      Then the property "background.radius" of "b" is 20

    Scenario Outline: The Material style has a <control>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { <control> { objectName: "c" } }
        """
      Then the property "objectName" of "c" is "c"

      Examples:
        | control                      |
        | ApplicationWindow            |
        | BusyIndicator                |
        | Button                       |
        | CheckBox                     |
        | CheckDelegate                |
        | ComboBox                     |
        | DelayButton                  |
        | Dial                         |
        | Dialog                       |
        | DialogButtonBox              |
        | DoubleSpinBox                |
        | Drawer                       |
        | Frame                        |
        | GroupBox                     |
        | HorizontalHeaderView         |
        | ItemDelegate                 |
        | Label                        |
        | Menu                         |
        | MenuBar                      |
        | MenuBarItem                  |
        | MenuItem                     |
        | MenuSeparator                |
        | Page                         |
        | PageIndicator                |
        | Pane                         |
        | Popup                        |
        | ProgressBar                  |
        | RadioButton                  |
        | RadioDelegate                |
        | RangeSlider                  |
        | RoundButton                  |
        | ScrollBar                    |
        | ScrollIndicator              |
        | ScrollView                   |
        | SearchField                  |
        | Slider                       |
        | SpinBox                      |
        | SplitView                    |
        | StackView                    |
        | SwipeDelegate                |
        | SwipeView                    |
        | Switch                       |
        | SwitchDelegate               |
        | TabBar                       |
        | TabButton                    |
        | TextArea                     |
        | TextField                    |
        | ToolBar                      |
        | ToolButton                   |
        | ToolSeparator                |
        | ToolTip                      |
        | Tumbler                      |
        | VerticalHeaderView           |

    Scenario Outline: A <control> under Material is Basic's
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { <control> { objectName: "c" } }
        """
      Then the property "objectName" of "c" is "c"

      Examples:
        | control          |
        | Control          |
        | DayOfWeekRow     |
        | MonthGrid        |
        | WeekNumberColumn |

  Rule: The attached Material properties are Qt's

    Background:
      Given the file "Probe.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item {
          property int theme: Material.theme
          property color accent: Material.accent
          property color primary: Material.primary
          property color foreground: Material.foreground
          property color background: Material.background
          property int elevation: Material.elevation
          property int roundedScale: Material.roundedScale
          property int containerStyle: Material.containerStyle
          property int variant: Material.variant
        }
        """

    @api-QtQuick.Controls.Material.theme @api-QtQuick.Controls.Material.accent
    @api-QtQuick.Controls.Material.primary
    Scenario: Unset, the theme is Light, the accent Pink and the primary Indigo
      Given the QML:
        """qml
        import QtQuick
        Probe { objectName: "p" }
        """
      Then the property "theme" of "p" is 0
      And the property "accent" of "p" is "#e91e63"
      And the property "primary" of "p" is "#3f51b5"
      And the property "elevation" of "p" is 0
      And the property "containerStyle" of "p" is 0
      And the property "variant" of "p" is 0

    @api-QtQuick.Controls.Material.theme @api-QtQuick.Controls.Material.accent
    @api-QtQuick.Controls.Material.primary @api-QtQuick.Controls.Material.foreground
    @api-QtQuick.Controls.Material.background
    Scenario Outline: The <property> set on an item reaches the items in it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item {
          Material.<property>: <set>
          Probe { objectName: "inside" }
        }
        """
      Then the property "<property>" of "inside" is <value>

      Examples:
        | property   | set             | value     |
        | theme      | Material.Dark   | 1         |
        | accent     | Material.Teal   | "#009688" |
        | primary    | Material.Green  | "#4caf50" |
        | foreground | "#123456"       | "#123456" |
        | background | "#abcdef"       | "#abcdef" |

    @api-QtQuick.Controls.Material.elevation @api-QtQuick.Controls.Material.roundedScale
    @api-QtQuick.Controls.Material.containerStyle
    Scenario Outline: The <property> set on an item stays on it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Probe {
          objectName: "outer"
          Material.<property>: <set>
          Probe { objectName: "inside" }
        }
        """
      Then the property "<property>" of "outer" is <value>
      And the property "<property>" of "inside" is 0

      Examples:
        | property       | set                      | value |
        | elevation      | 6                        | 6     |
        | roundedScale   | Material.SmallScale      | 8     |
        | containerStyle | Material.Outlined        | 1     |

    @api-QtQuick.Controls.Material.variant
    Scenario: QT_QUICK_CONTROLS_MATERIAL_VARIANT makes the controls dense
      Given the application starts with "QT_QUICK_CONTROLS_MATERIAL_VARIANT" set to "Dense"
      And the QML:
        """qml
        import QtQuick
        Probe { objectName: "p" }
        """
      Then the property "variant" of "p" is 1

    @api-QtQuick.Controls.Material.variant
    Scenario: The configuration file's Variant makes the controls dense
      Given the application starts with the controls configuration:
        """
        [Controls]
        Style=Material

        [Material]
        Variant=Dense
        """
      And the QML:
        """qml
        import QtQuick
        Probe { objectName: "p" }
        """
      Then the property "variant" of "p" is 1

    # The docs say only "smaller"; the numbers are what Qt 6.11.2 gives, and
    # every size's are in ../material-attached-values.feature. The variant
    # is the application's, set at start as Qt sets it, not an item's.
    @api-QtQuick.Controls.Material.buttonHeight @api-QtQuick.Controls.Material.delegateHeight
    @api-QtQuick.Controls.Material.textFieldHeight
    Scenario Outline: A normal <size> is <normal>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { objectName: "p"; property int size: Material.<size> }
        """
      Then the property "size" of "p" is <normal>

      Examples:
        | size            | normal |
        | buttonHeight    | 40     |
        | delegateHeight  | 48     |
        | textFieldHeight | 56     |

    @api-QtQuick.Controls.Material.buttonHeight @api-QtQuick.Controls.Material.delegateHeight
    @api-QtQuick.Controls.Material.textFieldHeight
    Scenario Outline: A dense <size> is smaller
      Given the application starts with "QT_QUICK_CONTROLS_MATERIAL_VARIANT" set to "Dense"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { objectName: "p"; property int size: Material.<size> }
        """
      Then the property "size" of "p" is <dense>

      Examples:
        | size            | dense |
        | buttonHeight    | 32    |
        | delegateHeight  | 40    |
        | textFieldHeight | 44    |

    @api-QtQuick.Controls.Material.color
    Scenario Outline: color() gives <name> in shade <shade>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { objectName: "p"; property color c: <call> }
        """
      Then the property "c" of "p" is "<value>"

      Examples:
        | name   | shade | call                                             | value   |
        | Red    | 500   | Material.color(Material.Red)                     | #f44336 |
        | Red    | 200   | Material.color(Material.Red, Material.Shade200)  | #ef9a9a |
        | Indigo | 500   | Material.color(Material.Indigo)                  | #3f51b5 |

    @api-QtQuick.Controls.Material.shade
    Scenario: shade() of a colour in shade 500 is that colour
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { objectName: "p"; property color c: Material.shade("#f44336", Material.Shade500) }
        """
      Then the property "c" of "p" is "#f44336"

    @api-QtQuick.Controls.Material.primaryTextColor @api-QtQuick.Controls.Material.secondaryTextColor
    @api-QtQuick.Controls.Material.hintTextColor @api-QtQuick.Controls.Material.dividerColor
    Scenario Outline: In the light theme the <colour> is <value>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item { objectName: "p"; property color c: Material.<colour> }
        """
      Then the property "c" of "p" is "<value>"

      Examples:
        | colour             | value     |
        | primaryTextColor   | #dd000000 |
        | secondaryTextColor | #89000000 |
        | hintTextColor      | #60000000 |
        | dividerColor       | #1e000000 |

  Rule: The controls draw Material 3's shapes and sizes

    # Our assumption: the scale's value is the radius (m3 corner-radius
    # scale), FullScale half the height of a 40 pixel button.
    @api-QtQuick.Controls.Material.roundedScale
    Scenario Outline: A button's <scale> gives its corners a radius of <radius>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Button { objectName: "b"; text: "Ag"; Material.roundedScale: Material.<scale> }
        """
      Then the property "background.radius" of "b" is <radius>

      Examples:
        | scale           | radius |
        | ExtraSmallScale | 4      |
        | SmallScale      | 8      |
        | MediumScale     | 12     |
        | FullScale       | 20     |

    @api-QtQuick.Controls.Material.containerStyle
    Scenario: An outlined text field that clips makes room for its label above
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        TextField {
          objectName: "f"; clip: true; placeholderText: "Name"
          Material.containerStyle: Material.Outlined
        }
        """
      Then the property "topInset" of "f" is at least 1

    Scenario Outline: A <control> is <height> pixels tall
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        <control> { objectName: "c"; text: "Ag" }
        """
      Then the property "<measure>" of "c" is <height>

      Examples:
        | control      | measure                 | height |
        | Button       | background.height       | 40     |
        | ItemDelegate | implicitHeight          | 48     |
        | RadioButton  | implicitHeight          | 48     |
        | MenuItem     | implicitHeight          | 48     |
        | TextField    | implicitHeight          | 56     |

    @api-QtQuick.Controls.Material.elevation
    Scenario: A pane with an elevation casts a shadow below it
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Rectangle {
          width: 200; height: 200; color: "#fffbfe"
          Pane { x: 40; y: 40; width: 120; height: 80; Material.elevation: 6 }
        }
        """
      Then the pixel at 100, 124 of the window is not "#fffbfe"

    # The oracle cannot be given a system.
    @ljos-only
    Scenario: With reduced motion a radio button's dot is whole at once
      Given the system setting "reduced motion" is true
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Item {
          objectName: "root"; width: 200; height: 60
          readonly property Item dot: r.indicator.children[0]
          RadioButton { id: r; objectName: "r"; text: "Ag" }
        }
        """
      When the user clicks the "radiobutton" "Ag"
      Then the property "dot.scale" of "root" is 1

  Rule: QtQuick.Controls.Material.impl has Qt's parts; Ljós's own are in Ljos.Controls.Material.impl
    A file written for Qt that imports Qt's module of Material's parts
    finds the names Qt's has there, and none of the parts only Ljós's
    Material is drawn with: those are in a module of Ljós's.

    @qt-parity
    Scenario: Material's busy ring takes a colour and runs
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material.impl
        Item {
          width: 100; height: 100
          BusyIndicatorImpl {
            objectName: "b"; width: 48; height: 48
            color: "#6750a4"; running: true
          }
        }
        """
      Then the property "color" of "b" is "#6750a4"
      And the property "running" of "b" is true

    @qt-parity
    Scenario: Material's busy ring is black, stopped and of no size until set
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Material.impl
        Item {
          width: 100; height: 100
          BusyIndicatorImpl { objectName: "b" }
        }
        """
      Then the property "color" of "b" is "#000000"
      And the property "running" of "b" is false
      And the property "implicitWidth" of "b" is 0
      And the property "implicitHeight" of "b" is 0

    @qt-parity
    Scenario Outline: QtQuick.Controls.Material.impl has no <name>
      Given the file "Uses.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material.impl
        Item { <name> { } }
        """
      Then loading "Uses.qml" is rejected

      Examples:
        | name                |
        | ElevationShadow     |
        | FloatingPlaceholder |
        | StateLayer          |
        | TextContainer       |

    @ljos-only
    Scenario: Ljós's Material parts are in Ljos.Controls.Material.impl
      Given the QML:
        """qml
        import QtQuick
        import Ljos.Controls.Material.impl
        Item {
          objectName: "root"; width: 100; height: 100
          readonly property int fade: M3.short1
          StateLayer { objectName: "s"; anchors.fill: parent; hovered: true }
        }
        """
      Then the property "fade" of "root" is 50
      And the property "level" of "s" is 0.08

  @ljos-only
  Rule: Ljos.Controls.Material is Ljós's API in Material 3

    Scenario Outline: Ljos.Controls.Material has a <name>, as Ljos.Controls has
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Item { <name> { objectName: "c" } }
        """
      Then the property "objectName" of "c" is "c"

      Examples:
        | name              |
        | ApplicationWindow |
        | BusyIndicator     |
        | Button            |
        | Card              |
        | CheckBox          |
        | ComboBox          |
        | Control           |
        | DayOfWeekRow      |
        | DelayButton       |
        | Dialog            |
        | DialogButtonBox   |
        | EmptyState        |
        | Frame             |
        | GroupBox          |
        | Icon              |
        | ItemDelegate      |
        | Label             |
        | Menu              |
        | MenuBar           |
        | MenuBarItem       |
        | MenuItem          |
        | MenuSeparator     |
        | MonthGrid         |
        | Page              |
        | Pane              |
        | Popover           |
        | Popup             |
        | ProgressBar       |
        | RadioButton       |
        | RangeSlider       |
        | RoundButton       |
        | ScrollBar         |
        | ScrollView        |
        | SearchField       |
        | Slider            |
        | SpinBox           |
        | SplitButton       |
        | SplitView         |
        | SwipeView         |
        | Switch            |
        | TabBar            |
        | TabButton         |
        | TextArea          |
        | TextField         |
        | ToolBar           |
        | ToolButton        |
        | ToolTip           |
        | WeekNumberColumn  |

    Scenario: A Material text area is invalid only when its app says so
      A text field has a validator to judge its text by; a text area has
      none, so it keeps no verdict of its own.
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Item {
          TextArea { objectName: "plain"; text: "any text" }
          TextArea { objectName: "flagged"; text: "any text"; invalid: true }
        }
        """
      Then the property "invalid" of "plain" is false
      And the property "invalid" of "flagged" is true

    Scenario: A file moves from Ljos.Controls to Ljos.Controls.Material by its import alone
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Item {
          Button { objectName: "b"; text: "Save"; primary: true; iconName: "check" }
          Button { objectName: "d"; text: "Delete"; destructive: true }
          Button { objectName: "s"; text: "Skip"; subtle: true }
        }
        """
      Then the property "primary" of "b" is true
      And the property "destructive" of "d" is true
      And the property "subtle" of "s" is true

    Scenario Outline: A Material <control> is <height> pixels tall, as M3's specs say
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        <control> { objectName: "c"; text: "Ag" }
        """
      Then the property "implicitHeight" of "c" is <height>

      Examples:
        | control   | height |
        | Button    | 40     |
        | TextField | 56     |
        | MenuItem  | 48     |

    Scenario: Dense takes 8 pixels off a button
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Button {
          objectName: "c"; text: "Ag"
          Component.onCompleted: MaterialTheme.dense = true
        }
        """
      Then the property "implicitHeight" of "c" is 32

    Scenario Outline: The theme's <role> is <value> in the light theme whatever the seed
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          objectName: "p"
          property color c: MaterialTheme.<role>
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
        }
        """
      Then the property "c" of "p" is "<value>"

      Examples:
        | role                   | value   |
        | onPrimary              | #ffffff |
        | surfaceContainerLowest | #ffffff |
        | scrim                  | #000000 |

    Scenario: The theme follows the system's colour scheme
      Given the system setting "color scheme" is "dark"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Item { objectName: "p"; property bool dark: MaterialTheme.dark }
        """
      Then the property "dark" of "p" is true

    Scenario: An application sets one role and keeps the rest derived
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          objectName: "p"
          property color primary: MaterialTheme.primary
          property color onPrimary: MaterialTheme.onPrimary
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.primary = "#006a6a" }
        }
        """
      Then the property "primary" of "p" is "#006a6a"
      And the property "onPrimary" of "p" is "#ffffff"

  # Light and dark, the accent and the ground an item sets are
  # `Appearance`'s, which every look has (appearance.feature). What only
  # Material has stays on `Material.`: a container's ground and the scheme.
  @ljos-only
  Rule: Material's own colours an item sets are those of what is in it

    Scenario: The surface and container roles an item sets are those of what is in it
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Pane {
            Appearance.surface: "#345678"
            Material.surfaceContainer: "#456789"
            Item {
              objectName: "light"
              property color surface: Material.scheme.surface
              property color container: Material.scheme.surfaceContainer
            }
            Pane {
              Appearance.dark: true
              Item {
                objectName: "dark"
                property color surface: Material.scheme.surface
                property color container: Material.scheme.surfaceContainer
              }
            }
          }
        }
        """
      Then the property "surface" of "light" is "#345678"
      And the property "container" of "light" is "#456789"
      And the property "surface" of "dark" is "#345678"
      And the property "container" of "dark" is "#456789"

    Scenario: An item's scheme is its own only where it sets something
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        import Ljos.Controls.Material
        Item {
          Component.onCompleted: { MaterialTheme.dark = false; MaterialTheme.seed = "#6750a4" }
          Item { objectName: "outside"; property bool window: Material.scheme === MaterialTheme }
          Pane {
            Material.surfaceContainer: "#456789"
            Item { objectName: "inside"; property bool window: Material.scheme === MaterialTheme }
          }
        }
        """
      Then the property "window" of "outside" is true
      And the property "window" of "inside" is false

  # `ljos migrate` takes Qt's attached Material theme to the appearance an
  # item sets, which every look has: light or dark, the accent, the ground
  # and the colour on it (#1260). A container's ground stays Material's.
  @ljos-only @headless
  Rule: Qt's attached Material theme is migrated to the appearance an item sets

    Scenario: A dark pane with a teal accent is migrated
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Pane {
          Material.theme: Material.Dark
          Material.accent: Material.Teal
          Column {
            spacing: 12
            Button { text: "Accent button"; highlighted: true }
            Switch { text: "Notifications" }
          }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (9 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Layout
        import Ljos.Controls.Material
        Pane {
          Appearance.dark: true
          Appearance.accent: "#009688"
          Column {
            spacing: 12
            Button { text: "Accent button"; primary: true }
            Switch { text: "Notifications" }
          }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: A light pane's colours are migrated to the roles they paint
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Pane {
          Material.theme: Material.Light
          Material.primary: "#123456"
          Material.foreground: "#234567"
          Label { text: "Takes the foreground colour" }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (8 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          Appearance.dark: false
          Material.surfaceContainer: "#123456"
          Appearance.onSurface: "#234567"
          Label { text: "Takes the foreground colour" }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: A pane's elevation is migrated as Material's own
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Pane { Material.elevation: 6 }
        """
      When the author runs "ljos migrate --write ."
      Then the command's output does not mention "kept ./Main.qml"
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane { Material.elevation: 6 }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    # A plain `import QtQuick.Controls` is Material's controls where
    # Material's import follows it, or where the program starts with
    # Material (#1292).
    Scenario: Qt's controls beside Material's import are migrated to Ljós's Material once
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls.Material
        Pane {
          Material.theme: Material.Dark
          Button { text: "Go"; highlighted: true }
        }
        """
      When the author runs "ljos migrate --write ."
      Then the command prints:
        """
        lowered ./Main.qml (7 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          Appearance.dark: true
          Button { text: "Go"; primary: true }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: Qt's controls in a program that starts with Material are migrated to Ljós's Material
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        Pane {
          Button { text: "Go"; highlighted: true }
        }
        """
      When the author runs "ljos migrate --style Material --write ."
      Then the command prints:
        """
        lowered ./Main.qml (3 edits)
        renamed ./Main.qml to Main.ljos; files outside . were not looked in
        1 files, 1 lowered, 0 kept
        """
      And the file "Main.ljos" is:
        """ljos
        import Ljos.Ui
        import Ljos.Controls.Material
        Pane {
          Button { text: "Go"; primary: true }
        }
        """
      When the author runs "ljos check ."
      Then the command exits with status 0

    Scenario: What the theme has nothing like keeps a file of Qt's controls beside Material's import
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls
        import QtQuick.Controls.Material
        Pane { Material.roundedScale: Material.NotRounded }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:4:8: it sets `Material.roundedScale`, which Ljos.Controls.Material's theme has nothing like yet
        1 files, 0 lowered, 1 kept
        """

    Scenario: What the theme has nothing like keeps the file
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Pane { Material.roundedScale: Material.NotRounded }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:3:8: it sets `Material.roundedScale`, which Ljos.Controls.Material's theme has nothing like yet
        1 files, 0 lowered, 1 kept
        """

    Scenario: A theme held elsewhere keeps the file, as it may follow the platform
      Given the file "Main.qml":
        """qml
        import QtQuick
        import QtQuick.Controls.Material
        Pane {
          property int mode
          Material.theme: mode
        }
        """
      When the author runs "ljos migrate ."
      Then the command prints:
        """
        kept ./Main.qml:5:3: it sets `Material.theme` to a value that is not `Material.Dark` or `Material.Light`: it may be `Material.System`, which Ljos.Controls.Material's theme has nothing like yet
        1 files, 0 lowered, 1 kept
        """
