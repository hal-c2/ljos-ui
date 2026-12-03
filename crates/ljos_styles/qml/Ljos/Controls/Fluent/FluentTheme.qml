// Ljós's dialect in the Fluent look (docs/research/native-styles.md):
// the roles and sizes every control of Ljos.Controls.Fluent draws with, as
// Ljos.Controls' Theme is for Ljós's own look. Sources: Microsoft's public
// Fluent 2 and WinUI 3 design documentation (fluent2.design: color,
// elevation, typography, motion, shapes; learn.microsoft.com/windows/apps/
// design: color, typography, geometry, motion) and this repository's
// QtQuick.Controls.FluentWinUI3.impl.Tokens, whose theme objects these are.
//
// Light or dark, high contrast and the accent follow Ljos.Design's Colors
// until an app sets them, so a theme.json or the platform restyles the
// Fluent look as it does Ljós's own. The neutrals are Fluent's own
// (DECISION: a Fluent app's greys are Fluent's, whatever Ljós's seed hue);
// `danger` is Fluent's critical colour unless an app sets it.
pragma Singleton
import QtQuick
import QtQuick.Controls.FluentWinUI3.impl
import Ljos.Design

QtObject {
    id: theme

    property bool dark: Colors.dark
    property bool highContrast: Colors.highContrast
    property color accent: Colors.accent
    // The primary text, in high contrast the system's ink.
    property color text: highContrast ? Colors.text : tokens.textPrimary

    // Every token at once, in the form the parts in
    // QtQuick.Controls.FluentWinUI3.impl take as their `theme`: a control
    // of this module passes `theme: FluentTheme.tokens` to them.
    readonly property var tokens: Tokens.make(dark, accent, highContrast ? Colors.text : null, highContrast)

    property color danger: tokens.critical
    readonly property color dangerForeground: Tokens.contrast("#ffffff", danger) >= Tokens.contrast("#000000", danger)
                                              ? "#ffffff" : "#000000"
    readonly property color critical: danger

    // Colours (Fluent 2's colour tokens, named as WinUI names its brushes
    // without "Color" and "Brush": ControlFillColorDefault is controlFill).
    readonly property color accentDefault: tokens.accentDefault
    readonly property color accentDisabled: tokens.accentDisabled
    readonly property color accentSecondary: tokens.accentSecondary
    readonly property color accentTertiary: tokens.accentTertiary
    readonly property color accentTextPrimary: tokens.accentTextPrimary
    readonly property color cardBackground: tokens.cardBackground
    readonly property color cardBackgroundSecondary: tokens.cardBackgroundSecondary
    readonly property color cardStroke: tokens.cardStroke
    readonly property color caution: tokens.caution
    readonly property color controlAltFillDisabled: tokens.controlAltFillDisabled
    readonly property color controlAltFillQuarternary: tokens.controlAltFillQuarternary
    readonly property color controlAltFillSecondary: tokens.controlAltFillSecondary
    readonly property color controlAltFillTertiary: tokens.controlAltFillTertiary
    readonly property color controlFill: tokens.controlFill
    readonly property color controlFillDisabled: tokens.controlFillDisabled
    readonly property color controlFillInputActive: tokens.controlFillInputActive
    readonly property color controlFillSecondary: tokens.controlFillSecondary
    readonly property color controlFillTertiary: tokens.controlFillTertiary
    readonly property color controlFillTransparent: tokens.controlFillTransparent
    readonly property color controlSolidFill: tokens.controlSolidFill
    readonly property color controlStroke: tokens.controlStroke
    readonly property color controlStrokeOnAccentDefault: tokens.controlStrokeOnAccentDefault
    readonly property color controlStrokeOnAccentSecondary: tokens.controlStrokeOnAccentSecondary
    readonly property color controlStrokeSecondary: tokens.controlStrokeSecondary
    readonly property color controlStrongFill: tokens.controlStrongFill
    readonly property color controlStrongFillDisabled: tokens.controlStrongFillDisabled
    readonly property color controlStrongStroke: tokens.controlStrongStroke
    readonly property color controlStrongStrokeDisabled: tokens.controlStrongStrokeDisabled
    readonly property color criticalBackground: tokens.criticalBackground
    readonly property color dividerStroke: tokens.dividerStroke
    readonly property color flyoutFill: tokens.flyoutFill
    readonly property color focusInner: tokens.focusInner
    readonly property color focusOuter: tokens.focusOuter
    readonly property color layerFill: tokens.layerFill
    readonly property color shadow: tokens.shadow
    readonly property color smokeFill: tokens.smokeFill
    readonly property color solidBase: tokens.solidBase
    readonly property color solidQuarternary: tokens.solidQuarternary
    readonly property color solidSecondary: tokens.solidSecondary
    readonly property color solidTertiary: tokens.solidTertiary
    readonly property color subtleFillDisabled: tokens.subtleFillDisabled
    readonly property color subtleFillSecondary: tokens.subtleFillSecondary
    readonly property color subtleFillTertiary: tokens.subtleFillTertiary
    readonly property color success: tokens.success
    readonly property color surfaceStrokeFlyout: tokens.surfaceStrokeFlyout
    readonly property color textDisabled: tokens.textDisabled
    readonly property color textOnAccentDisabled: tokens.textOnAccentDisabled
    readonly property color textOnAccentPrimary: tokens.textOnAccentPrimary
    readonly property color textOnAccentSecondary: tokens.textOnAccentSecondary
    readonly property color textPrimary: tokens.textPrimary
    readonly property color textSecondary: tokens.textSecondary
    readonly property color textTertiary: tokens.textTertiary

    // Shapes and sizes (WinUI's geometry: 4 px controls, 8 px overlays;
    // 32 px standard control height).
    readonly property real controlCornerRadius: Tokens.controlCornerRadius
    readonly property real overlayCornerRadius: Tokens.overlayCornerRadius
    readonly property int controlHeight: Tokens.controlHeight
    readonly property int iconSize: Tokens.iconSize
    readonly property int checkSize: Tokens.checkSize
    readonly property int switchWidth: Tokens.switchWidth
    readonly property int switchHeight: Tokens.switchHeight
    readonly property int sliderTrack: Tokens.sliderTrack
    readonly property int sliderThumb: Tokens.sliderThumb
    readonly property int progressTrack: Tokens.progressTrack
    readonly property int progressIndicator: Tokens.progressIndicator
    readonly property int focusMargin: Tokens.focusMargin
    // Fluent's spacing ramp, in 4 px steps.
    readonly property int spacingSmall: 4
    readonly property int spacing: 8
    readonly property int spacingLarge: 12
    readonly property int spacingXLarge: 16
    readonly property int spacingXXLarge: 24

    // Fluent's Windows type ramp: caption 12, body 14, body large 18,
    // subtitle 20, title 28, title large 40, display 68; the subtitle and
    // the titles are semibold.
    readonly property string fontFamily: Tokens.fontFamily
    readonly property int captionSize: Tokens.captionSize
    readonly property int bodySize: Tokens.bodySize
    readonly property int bodyLargeSize: Tokens.bodyLargeSize
    readonly property int subtitleSize: Tokens.subtitleSize
    readonly property int titleSize: Tokens.titleSize
    readonly property int titleLargeSize: Tokens.titleLargeSize
    readonly property int displaySize: Tokens.displaySize
    // The names every `<Name>Theme` and `Ljos.Controls`' Theme share, so
    // a file that reads `fontSize` reads the same role in each look:
    // Fluent's body and caption.
    readonly property int fontSize: bodySize
    readonly property int fontSizeSmall: captionSize
    readonly property font captionFont: Qt.font({ family: fontFamily, pixelSize: captionSize })
    readonly property font bodyFont: Qt.font({ family: fontFamily, pixelSize: bodySize })
    readonly property font bodyStrongFont: Qt.font({ family: fontFamily, pixelSize: bodySize, weight: Font.DemiBold })
    readonly property font subtitleFont: Qt.font({ family: fontFamily, pixelSize: subtitleSize, weight: Font.DemiBold })
    readonly property font titleFont: Qt.font({ family: fontFamily, pixelSize: titleSize, weight: Font.DemiBold })

    // Motion (Fluent 2, motion: faster 83 ms, fast 167, normal 250, slow
    // 333; the decelerate curve for what comes in, point to point for what
    // moves). With reduced motion nothing moves: `moveDuration` is 0, and
    // a fade keeps its time.
    readonly property int fasterDuration: Tokens.fasterDuration
    readonly property int fastDuration: Tokens.fastDuration
    readonly property int normalDuration: Tokens.normalDuration
    readonly property int slowDuration: Tokens.slowDuration
    readonly property list<real> decelerate: Tokens.decelerate
    readonly property list<real> pointToPoint: Tokens.pointToPoint
    readonly property list<real> accelerate: Tokens.accelerate
    readonly property bool reducedMotion: Motion.reduced

    function moveDuration(ms: int): int {
        return reducedMotion ? 0 : ms
    }
}
