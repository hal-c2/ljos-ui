// Ljos.Controls.iOS (docs/research/native-styles.md; CLEAN_ROOM.md): the
// typed settings and roles of the iOS look of Ljós's controls, where Qt's
// iOS style has none (https://doc.qt.io/qt-6/qtquickcontrols-ios.html).
// Written from Apple's public Human Interface Guidelines ("Color",
// "Typography", "Layout", "Buttons", "Lists and tables", "Motion").
//
// DECISION: the name is `IOSTheme`, a valid QML type name (a capital
// first letter) that reads as `MaterialTheme` and `FluentTheme` do.
//
// The colours are UIKit's system colours from QtQuick.Controls.iOS.impl's
// IOSStyle table, light or dark as Ljos.Design's `Colors.dark` says (the
// platform's scheme until an app sets it), with their high-contrast
// variants when `Colors.highContrast`. `tint` is the app's accent colour:
// systemBlue until an app sets it. Every other role is a plain property
// too, so an app may set any one.
pragma Singleton
import QtQuick
import QtQuick.Controls.iOS.impl
import Ljos.Design

QtObject {
    id: theme

    readonly property bool dark: Colors.dark
    readonly property bool highContrast: Colors.highContrast
    readonly property bool reducedMotion: Motion.reduced
    // Liquid Glass (iOS 26; docs/research/liquid-glass.md): on while the
    // system has it and the user has not asked for less transparency; an
    // app may set either. `glassLook` is the user's Clear or Tinted
    // (Materials.Clear, Materials.Tinted).
    property bool glass: IOSStyle.glass
    property int glassLook: IOSStyle.glassLook

    function role(name: string): color {
        return IOSStyle.role(name, dark, highContrast)
    }

    // HIG "Color", "App accent colors": what is tappable and what is on.
    // DECISION: systemBlue, not Ljos.Design's accent, so the import alone
    // gives the iOS look; an app sets it as it would an AccentColor.
    property color tint: role("systemBlue")
    // What a filled button's label is: white on the tint.
    property color onTint: "#ffffff"
    // HIG "Toggles": green unless the app tints its switches.
    property color switchOn: role("systemGreen")
    // HIG "Buttons": a destructive action is red.
    property color destructive: role("systemRed")
    property color systemRed: role("systemRed")
    property color systemGreen: role("systemGreen")
    property color systemOrange: role("systemOrange")
    property color systemYellow: role("systemYellow")
    property color systemBlue: role("systemBlue")

    property color label: role("label")
    property color secondaryLabel: role("secondaryLabel")
    property color tertiaryLabel: role("tertiaryLabel")
    property color quaternaryLabel: role("quaternaryLabel")
    property color placeholderText: role("placeholderText")
    property color link: role("link")
    property color separator: role("separator")
    property color opaqueSeparator: role("opaqueSeparator")
    property color systemFill: role("systemFill")
    property color secondarySystemFill: role("secondarySystemFill")
    property color tertiarySystemFill: role("tertiarySystemFill")
    property color quaternarySystemFill: role("quaternarySystemFill")
    property color systemGray: role("systemGray")
    property color systemGray2: role("systemGray2")
    property color systemGray3: role("systemGray3")
    property color systemGray4: role("systemGray4")
    property color systemGray5: role("systemGray5")
    property color systemGray6: role("systemGray6")
    property color systemBackground: role("systemBackground")
    property color secondarySystemBackground: role("secondarySystemBackground")
    property color tertiarySystemBackground: role("tertiarySystemBackground")
    property color systemGroupedBackground: role("systemGroupedBackground")
    property color secondarySystemGroupedBackground: role("secondarySystemGroupedBackground")
    property color tertiarySystemGroupedBackground: role("tertiarySystemGroupedBackground")
    property color elevatedBackground: role("elevatedBackground")
    property color secondaryElevatedBackground: role("secondaryElevatedBackground")
    property color thumb: role("thumb")
    property color selectedSegment: role("selectedSegment")
    property color dimming: role("dimming")
    property color shadow: role("shadow")

    // A button's fills (HIG "Buttons"): filled is the tint; tinted, the
    // default here, is the tint's faint wash with the tint's label; gray
    // is a fill with the tint's label; plain has no plate.
    readonly property color tintedFill: IOSStyle.alpha(tint, dark ? 0.24 : 0.15)
    readonly property color destructiveTintedFill: IOSStyle.alpha(destructive, dark ? 0.24 : 0.15)

    // HIG "Typography", the default (Large) Dynamic Type sizes in points.
    property int fontSize: 17          // Body
    property int fontSizeSmall: 15     // Subheadline
    readonly property int footnoteSize: 13
    readonly property int caption1Size: 12
    readonly property int caption2Size: 11
    readonly property int calloutSize: 16
    readonly property int headlineSize: 17   // semibold
    readonly property int title3Size: 20
    readonly property int title2Size: 22
    readonly property int title1Size: 28
    readonly property int largeTitleSize: 34

    // HIG "Accessibility": 44 points each way where a thing is touched.
    readonly property int minimumTarget: 44
    property int rowHeight: 44
    property int rowInset: 16
    property int groupRadius: 10
    property int groupMargin: 16
    property int controlHeight: 34     // a medium button's plate
    property int largeControlHeight: 50
    property real radius: 8            // a medium button's corners
    readonly property real radiusLarge: 12
    readonly property real radiusSheet: 10
    readonly property real radiusMenu: 13
    readonly property int spacingSmall: 4
    readonly property int spacing: 8
    readonly property int spacingLarge: 16
    // SF Symbols at body size are about 17 to 22 points; Ljós draws its
    // own icon set (Ljos.Controls' Icon) at this size.
    property int iconSize: 20
    readonly property int iconSizeSmall: 13

    readonly property int switchWidth: IOSStyle.switchWidth
    readonly property int switchHeight: IOSStyle.switchHeight
    readonly property int switchThumb: IOSStyle.switchThumb
    readonly property int sliderTrack: IOSStyle.sliderTrack
    readonly property int sliderThumb: IOSStyle.sliderThumb
    readonly property int segmentHeight: IOSStyle.segmentHeight
    readonly property int segmentRadius: IOSStyle.segmentRadius
    readonly property int stepperWidth: IOSStyle.stepperWidth
    readonly property int stepperHeight: IOSStyle.stepperHeight
    readonly property int fieldHeight: IOSStyle.fieldHeight
    readonly property int fieldRadius: IOSStyle.fieldRadius
    readonly property int indicatorSize: IOSStyle.indicatorSize
    readonly property int alertWidth: IOSStyle.alertWidth
    readonly property int alertRadius: IOSStyle.alertRadius
    readonly property int menuWidth: IOSStyle.menuWidth

    // HIG "Motion": springy where a thing settles, faded with Reduce
    // Motion. Durations are Ljos.Design's, so a theme that slows them
    // slows these.
    readonly property int quick: Motion.moveSmall
    readonly property int settle: Motion.movePanel
    readonly property int sheetIn: Motion.sheetInPanel
    readonly property int sheetOut: Motion.sheetOutPanel
    readonly property real spring: IOSStyle.spring
    readonly property real damping: IOSStyle.damping
    readonly property real disabledOpacity: IOSStyle.disabledOpacity

    function alpha(c: color, a: real): color {
        return IOSStyle.alpha(c, a)
    }
    function pressed(c: color): color {
        return IOSStyle.mix(c, dark ? "#ffffff" : "#000000", 0.15)
    }
}
