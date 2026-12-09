// The iOS style of Ljós (CLEAN_ROOM.md): the colours, sizes, type and
// motion every control of QtQuick.Controls.iOS and of Ljos.Controls.iOS
// draws with. Written from Apple's public Human Interface Guidelines
// (developer.apple.com/design/human-interface-guidelines: "Color",
// "Typography", "Layout", "Accessibility", "Motion") and from
// https://doc.qt.io/qt-6/qtquickcontrols-ios.html and its two pictures.
//
// The docs say the style has a light and a dark look and that only the
// palette's text roles change it; everything else is the system's own
// colours below, light or dark as the platform's scheme is, and their
// high-contrast variants when the user asks for more contrast.
pragma Singleton
import QtQuick
import Ljos.Design

QtObject {
    id: style

    // DECISION: light or dark, more contrast and less motion are
    // Ljos.Design's: they follow the platform until an app sets
    // `Colors.dark`, and Ljós's palette reads the same `Colors.dark`, so
    // the palette's text roles, these colours and Ljos.Controls.iOS
    // always agree.
    readonly property bool dark: Colors.dark
    readonly property bool highContrast: Colors.highContrast
    // Reduce Motion (HIG, "Motion"): nothing slides or springs, it fades.
    readonly property bool reducedMotion: Motion.reduced
    // Liquid Glass (iOS 26; docs/research/liquid-glass.md), Ljos.Design's
    // as the rest: drawn while the system has it and the user has not
    // asked for less transparency, which brings back the flat look. The
    // parts take it as a property, so Ljos.Controls.iOS passes IOSTheme's,
    // which an app may set.
    readonly property bool glass: Materials.liquidGlass && !Materials.reducedTransparency
    readonly property int glassLook: Materials.glassLook
    // Show Borders and Differentiate Without Color: the glass's border.
    readonly property bool glassBorders: Materials.borders

    // HIG "Color": each system colour as [light, dark, light with more
    // contrast, dark with more contrast]. Translucent ones are rgba.
    readonly property var table: ({
        "systemBlue": ["#007aff", "#0a84ff", "#0040dd", "#409cff"],
        "systemGreen": ["#34c759", "#30d158", "#248a3d", "#30db5b"],
        "systemRed": ["#ff3b30", "#ff453a", "#d70015", "#ff6961"],
        "systemOrange": ["#ff9500", "#ff9f0a", "#c93400", "#ffb340"],
        "systemYellow": ["#ffcc00", "#ffd60a", "#b25000", "#ffd426"],
        "systemGray": ["#8e8e93", "#8e8e93", "#6c6c70", "#aeaeb2"],
        "systemGray2": ["#aeaeb2", "#636366", "#8e8e93", "#7c7c80"],
        "systemGray3": ["#c7c7cc", "#48484a", "#aeaeb2", "#545456"],
        "systemGray4": ["#d1d1d6", "#3a3a3c", "#bcbcc0", "#444446"],
        "systemGray5": ["#e5e5ea", "#2c2c2e", "#d8d8dc", "#363638"],
        "systemGray6": ["#f2f2f7", "#1c1c1e", "#ebebf0", "#242426"],
        "label": ["#000000", "#ffffff", "#000000", "#ffffff"],
        "secondaryLabel": ["#993c3c43", "#99ebebf5", "#cc3c3c43", "#ccebebf5"],
        "tertiaryLabel": ["#4d3c3c43", "#4debebf5", "#7f3c3c43", "#7febebf5"],
        "quaternaryLabel": ["#2e3c3c43", "#29ebebf5", "#4d3c3c43", "#4debebf5"],
        "placeholderText": ["#4d3c3c43", "#4debebf5", "#7f3c3c43", "#7febebf5"],
        "link": ["#007aff", "#0984ff", "#0040dd", "#409cff"],
        "separator": ["#4a3c3c43", "#99545458", "#7f3c3c43", "#cc545458"],
        "opaqueSeparator": ["#c6c6c8", "#38383a", "#a5a5aa", "#545458"],
        "systemFill": ["#33787880", "#5c787880", "#47787880", "#70787880"],
        "secondarySystemFill": ["#29787880", "#52787880", "#3d787880", "#66787880"],
        "tertiarySystemFill": ["#1f767680", "#3d767680", "#33767680", "#52767680"],
        "quaternarySystemFill": ["#14747480", "#2e767680", "#29747480", "#42767680"],
        "systemBackground": ["#ffffff", "#000000", "#ffffff", "#000000"],
        "secondarySystemBackground": ["#f2f2f7", "#1c1c1e", "#ebebf0", "#242426"],
        "tertiarySystemBackground": ["#ffffff", "#2c2c2e", "#ffffff", "#363638"],
        "systemGroupedBackground": ["#f2f2f7", "#000000", "#ebebf0", "#000000"],
        "secondarySystemGroupedBackground": ["#ffffff", "#1c1c1e", "#ffffff", "#242426"],
        "tertiarySystemGroupedBackground": ["#f2f2f7", "#2c2c2e", "#ebebf0", "#363638"],
        // What a sheet, a menu or a popover is drawn on: dark mode lifts
        // what is above the window (HIG "Dark Mode", elevated colours).
        "elevatedBackground": ["#ffffff", "#1c1c1e", "#ffffff", "#242426"],
        "secondaryElevatedBackground": ["#f2f2f7", "#2c2c2e", "#ebebf0", "#363638"],
        // A switch's and a thumb's white, and the selected segment of a
        // segmented control, which is grey in dark mode.
        "thumb": ["#ffffff", "#ffffff", "#ffffff", "#ffffff"],
        "selectedSegment": ["#ffffff", "#636366", "#ffffff", "#7c7c80"],
        // What dims the window under a sheet or an alert.
        "dimming": ["#33000000", "#7a000000", "#4d000000", "#99000000"],
        "shadow": ["#26000000", "#66000000", "#33000000", "#80000000"]
    })

    // A role of `table` as the scheme and contrast given say.
    function role(name: string, isDark: bool, isHigh: bool): color {
        const row = table[name]
        return row[(isDark ? 1 : 0) + (isHigh ? 2 : 0)]
    }

    // The roles as the platform has them now.
    readonly property color systemBlue: role("systemBlue", dark, highContrast)
    readonly property color systemGreen: role("systemGreen", dark, highContrast)
    readonly property color systemRed: role("systemRed", dark, highContrast)
    readonly property color systemOrange: role("systemOrange", dark, highContrast)
    readonly property color systemYellow: role("systemYellow", dark, highContrast)
    readonly property color systemGray: role("systemGray", dark, highContrast)
    readonly property color systemGray2: role("systemGray2", dark, highContrast)
    readonly property color systemGray3: role("systemGray3", dark, highContrast)
    readonly property color systemGray4: role("systemGray4", dark, highContrast)
    readonly property color systemGray5: role("systemGray5", dark, highContrast)
    readonly property color systemGray6: role("systemGray6", dark, highContrast)
    readonly property color label: role("label", dark, highContrast)
    readonly property color secondaryLabel: role("secondaryLabel", dark, highContrast)
    readonly property color tertiaryLabel: role("tertiaryLabel", dark, highContrast)
    readonly property color quaternaryLabel: role("quaternaryLabel", dark, highContrast)
    readonly property color placeholderText: role("placeholderText", dark, highContrast)
    readonly property color link: role("link", dark, highContrast)
    readonly property color separator: role("separator", dark, highContrast)
    readonly property color opaqueSeparator: role("opaqueSeparator", dark, highContrast)
    readonly property color systemFill: role("systemFill", dark, highContrast)
    readonly property color secondarySystemFill: role("secondarySystemFill", dark, highContrast)
    readonly property color tertiarySystemFill: role("tertiarySystemFill", dark, highContrast)
    readonly property color quaternarySystemFill: role("quaternarySystemFill", dark, highContrast)
    readonly property color systemBackground: role("systemBackground", dark, highContrast)
    readonly property color secondarySystemBackground: role("secondarySystemBackground", dark, highContrast)
    readonly property color tertiarySystemBackground: role("tertiarySystemBackground", dark, highContrast)
    readonly property color systemGroupedBackground: role("systemGroupedBackground", dark, highContrast)
    readonly property color secondarySystemGroupedBackground: role("secondarySystemGroupedBackground", dark, highContrast)
    readonly property color tertiarySystemGroupedBackground: role("tertiarySystemGroupedBackground", dark, highContrast)
    readonly property color elevatedBackground: role("elevatedBackground", dark, highContrast)
    readonly property color secondaryElevatedBackground: role("secondaryElevatedBackground", dark, highContrast)
    readonly property color thumb: role("thumb", dark, highContrast)
    readonly property color selectedSegment: role("selectedSegment", dark, highContrast)
    readonly property color dimming: role("dimming", dark, highContrast)
    readonly property color shadow: role("shadow", dark, highContrast)

    // The tint (HIG "Color", "App accent colors"): systemBlue unless the
    // app's palette gives another highlight. A Qt program sets it as its
    // palette's `highlight` or `accent`.
    readonly property color tint: systemBlue
    // HIG: a switch is green when on unless the app tints it.
    readonly property color switchOn: systemGreen

    // HIG "Typography", the default (Large) Dynamic Type sizes in points.
    readonly property int largeTitleSize: 34
    readonly property int title1Size: 28
    readonly property int title2Size: 22
    readonly property int title3Size: 20
    readonly property int headlineSize: 17   // semibold
    readonly property int bodySize: 17
    readonly property int calloutSize: 16
    readonly property int subheadlineSize: 15
    readonly property int footnoteSize: 13
    readonly property int caption1Size: 12
    readonly property int caption2Size: 11

    // HIG "Accessibility", "Buttons": every control is at least 44 points
    // each way where it is touched.
    readonly property int minimumTarget: 44
    // HIG "Lists and tables": a row of one line is 44 points high, and
    // its text starts 16 points in (20 on a wide screen; 16 here).
    readonly property int rowHeight: 44
    readonly property int rowInset: 16
    // An inset grouped list's sections are rounded and stand 16 points in
    // from the window's edges.
    readonly property int groupRadius: 10
    readonly property int groupMargin: 16
    // A button's plate (HIG "Buttons": the medium size is about 34
    // points, inside its 44-point target), rounded.
    readonly property int buttonHeight: 34
    readonly property int buttonRadius: 8
    readonly property int largeButtonHeight: 50
    readonly property int largeButtonRadius: 12
    // UISwitch, as HIG "Toggles" pictures it: 51 by 31, a 27-point thumb
    // 2 points inside the track.
    readonly property int switchWidth: 51
    readonly property int switchHeight: 31
    readonly property int switchThumb: 27
    // HIG "Sliders": a 4-point track and a round white thumb.
    readonly property int sliderTrack: 4
    readonly property int sliderThumb: 28
    // HIG "Segmented controls": 32 points high, a 2-point inset for the
    // selected segment.
    readonly property int segmentHeight: 32
    readonly property int segmentRadius: 9
    readonly property int segmentInset: 2
    // HIG "Steppers": two halves, 94 by 32.
    readonly property int stepperWidth: 94
    readonly property int stepperHeight: 32
    // HIG "Text fields": a rounded field as tall as a row's content.
    readonly property int fieldHeight: 36
    readonly property int fieldRadius: 10
    // A radio button's and a check's circle.
    readonly property int indicatorSize: 22
    // HIG "Sheets", "Alerts", "Menus", "Popovers".
    readonly property int sheetRadius: 10
    readonly property int alertWidth: 270
    readonly property int alertRadius: 14
    readonly property int menuRadius: 13
    readonly property int menuWidth: 250
    readonly property int popoverRadius: 13
    // HIG "Page controls": 7-point dots 9 points apart.
    readonly property int pageDot: 7
    readonly property int pageDotSpacing: 9
    // HIG "Progress indicators": a 4-point bar, a spinner of 8 spokes.
    readonly property int progressTrack: 4
    readonly property int activitySize: 20
    readonly property int activitySizeLarge: 37
    readonly property int spacing: 8
    readonly property int separatorWidth: 1

    // HIG "Motion": quick and springy where a thing follows a finger or
    // settles into place; a short fade with Reduce Motion.
    readonly property int quick: 150
    readonly property int settle: 250
    readonly property int sheet: 350
    // SpringAnimation numbers for a thumb or a sheet settling.
    readonly property real spring: 3.5
    readonly property real damping: 0.32
    readonly property real mass: 1
    readonly property real epsilon: 0.25
    // Fills that a press darkens or lightens (HIG "Buttons": a pressed
    // button dims its content).
    readonly property real pressedOpacity: 0.3
    readonly property real disabledOpacity: 0.35

    // `c` with its alpha multiplied by `a`.
    function alpha(c: color, a: real): color {
        return Qt.rgba(c.r, c.g, c.b, c.a * a)
    }
    // `c` moved `t` of the way toward `toward`, the way a pressed fill
    // darkens (or lightens in dark mode).
    function mix(c: color, toward: color, t: real): color {
        return Qt.rgba(c.r + (toward.r - c.r) * t, c.g + (toward.g - c.g) * t,
                       c.b + (toward.b - c.b) * t, c.a + (toward.a - c.a) * t)
    }
    function pressed(c: color): color {
        return mix(c, dark ? "#ffffff" : "#000000", 0.15)
    }
}
