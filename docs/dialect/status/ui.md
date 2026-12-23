# Ui

Milestone M1 (Ui and Layout) in [DIALECT.md §13](../../DIALECT.md#13-milestones). Written only by the lane building this area.

Built:

- `ljos run --compat keep|lower`; with `--watch` a file saved is lowered as the first load was (#1728)
- `Repeater`, `ListView` and `ListView.*` in `Ljos.Ui` (§4.8)
- a `Repeater`'s and a `ListView`'s `key`, a `Repeater`'s `enter` and `exit`, and `ListView`'s `add` and `remove` called `enter` and `exit` (§4.15)
- `Image`, `Flickable`, `TextInput` and its validators, `TextEdit`, `TextMetrics`, `FontMetrics`, `Shortcut`, `DropArea`, `Keys` and `Accessible` in `Ljos.Ui`, as they are (§4.14)
- `GridView` in `Ljos.Ui`, with `add` and `remove` called `enter` and `exit` (§4.15); `PathView`, `TableView`, `TreeView`, `Canvas`, `KeyNavigation`, and the transforms `Rotation`, `Scale` and `Translate`, as they are (§4.14)
- `SafeArea`, `Flipable`, `BorderImage`, `AnimatedImage`, `Sprite`, `SpriteSequence`, `FontInfo`, `SystemPalette`, `Shear`, `PlanarTransform`, `Vector3dAnimation`, `ItemGrabResult`, `TextDocument`, `TextSelection` and `ViewSection` in `Ljos.Ui`, as they are (§4.14, #1378)
- `PinchArea`, and `MultiPointTouchArea` with `TouchPoint`, in `Ljos.Ui` as they are until the gestures replace them (§4.14, #1090)
- a child of a `Row` or `Column` anchored across it keeps the file, where Ljós's places it across by `Layout.alignment`

Remaining:

- a gate on what `--compat lower` adds to the time a program takes to load (§11)
- `Image`'s `fillMode` as `fit`, and `TextInput`'s and `TextEdit`'s text members under `Text`'s names (§4.14)
