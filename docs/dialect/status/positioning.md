# Positioning

Where the device is: Qt's position source and its values, which
`Ljos.Positioning` has under their own names
([DIALECT.md §4.1](../../DIALECT.md#41-modules)). Written only by the lane
building this area.

Built:

- `PositionSource`, `Position`, `PluginParameter` and the `QtPositioning`
  singleton (it keeps Qt's name), in `Ljos.Positioning`.
- The `QtPositioning` import lowered to `Ljos.Positioning` (§6.1).

Remaining:

- Qt's other types of the module (areas, geocoding), which Ljós's runtime
  has none of yet: a file using one is kept.
