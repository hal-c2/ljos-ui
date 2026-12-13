// Ljos.Controls.LiquidGlass: a BackdropGroup with the styles' spacing, so
// the glass of the controls inside it flows together where they come
// close and shares one light or dark. CLEAN_ROOM.md: written from
// docs/research/liquid-glass.md (§3 "Containers, merging, morphing", §6
// how UIKit groups toolbar items), which cites only Apple's public
// material (the GlassEffectContainer and NSGlassEffectContainerView
// documentation; WWDC25 sessions 284, 310 and 323). No other
// implementation of Liquid Glass was read.
//
// A toolbar's content sits in one: its icon buttons join into one glass,
// a fixed space wider than the spacing parts them, and a text or
// prominent button keeps its own (Glass.own, or a material of its own).
//
// DECISION: the buttons of a run are one shape around them (`union`), not
// shapes flowed together: macOS 26 draws a toolbar group as one capsule,
// and flowing capsules a few points apart pinches between each pair. The
// runs a fixed space parts still lean together as the container's do.
import QtQuick
import QtQuick.Effects
import Ljos.Controls.LiquidGlass

BackdropGroup {
    spacing: LiquidGlass.groupSpacing
    union: true
}
