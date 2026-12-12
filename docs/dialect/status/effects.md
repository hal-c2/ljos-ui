# Effects

Part of `Ljos.Ui`, milestone M1 in [DIALECT.md §13](../../DIALECT.md#13-milestones). Written only by the lane building this area.

Built:

- Qt's effects as they are in `Ljos.Ui`: `MultiEffect` and
  `RectangularShadow` (DIALECT.md §4.14).
- The `QtQuick.Effects` import lowered (§6.1).
- Qt's `ShaderEffect` lowered to a `ShaderItem` of its shader's source,
  and `ShaderEffectSource` to `Capture` (#1259).

Remaining:

- A `ShaderEffect`'s `cullMode` and `mesh`, and a `ShaderEffectSource`'s
  `wrapMode`, written as Ljós's strings and `grid`; `status` and `log` read
  through `state`; `scheduleUpdate()` as `capture()`.
- All else that §13 lists for this area.
