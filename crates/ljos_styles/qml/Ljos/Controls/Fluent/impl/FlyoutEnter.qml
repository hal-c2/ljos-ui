// Ljós's dialect in the Fluent look (docs/research/native-styles.md): how
// a flyout, a menu, a popover or a combo box's list comes in. Sources:
// Fluent 2's motion guidance (fluent2.design/motion) and WinUI 3's motion
// pages (learn.microsoft.com/windows/apps/design/motion): an overlay fades
// in over the fast duration on the decelerate curve, growing from a little
// smaller. With reduced motion it only fades. It goes at once, as
// Ljos.Controls' popups do: a fade out could swallow the next open.
//
// DECISION: Fluent slides a flyout in from the edge it opens on; a popup
// placed by its own x and y cannot slide without fighting its placement,
// so the grow stands in for the slide.
import QtQuick
import Ljos.Controls.Fluent

Transition {
    NumberAnimation {
        property: "opacity"
        from: 0
        to: 1
        duration: FluentTheme.fastDuration
        easing.type: Easing.Linear
    }
    NumberAnimation {
        property: "scale"
        from: FluentTheme.reducedMotion ? 1 : 0.96
        to: 1
        duration: FluentTheme.moveDuration(FluentTheme.normalDuration)
        easing.type: Easing.BezierSpline
        easing.bezierCurve: FluentTheme.decelerate
    }
}
