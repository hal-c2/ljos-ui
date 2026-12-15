# Controls

Milestone M6 in [DIALECT.md §13](../../DIALECT.md#13-milestones). Written only by the lane building this area.

Built:

- `Ljos.Controls.Basic`, with Basic's `Label`, `AbstractButton`, `Button`, `ToolTip`, `ScrollBar`, `ScrollView`, `Popup` (K1), `TextField`, `TextArea` (K2), `Menu`, `MenuItem`, `MenuSeparator`, `Dialog`, `ItemDelegate` (K3), `CheckBox`, `Switch`, `ComboBox`, `SpinBox`, `Slider` (K4), `QtQuick.Dialogs`' `FileDialog`, `FolderDialog` (K5), and `ApplicationWindow`, `Control`, `Pane`, `Frame`, `GroupBox`, `Page`, `ToolBar`, `ToolButton`, `RoundButton`, `DelayButton`, `ProgressBar`, `BusyIndicator`, `TabBar`, `TabButton`, `SwipeView`, `RadioButton`, `ButtonGroup` (K6), `Dial` (#1090), and every other control the Basic style draws: `StackView`, `Drawer`, `Tumbler`, `PageIndicator`, `ScrollIndicator`, `ToolSeparator`, `DialogButtonBox`, `DoubleSpinBox`, `SelectionRectangle`, the delegates (`CheckDelegate`, `RadioDelegate`, `SwitchDelegate`, `SwipeDelegate`, `TableViewDelegate`, `TreeViewDelegate`), the header views and their delegates, and the look-less `Action`, `ActionGroup`, `Container`, `SplitHandle`, `Calendar`, `CalendarModel` and `ContextMenu` (#1380)
- `QtQuick.Controls.Basic` lowered to it, and `QtQuick.Controls` where the program starts with Basic (§4.16)
- `Ljos.Controls` in Ljós's own style (#204): `Button`, `Switch`, `CheckBox`, `ComboBox`, `TextField`, `SpinBox`, `Slider`, `Menu`, `MenuItem`, `MenuSeparator`, `Label`, `ToolTip`, `Icon`, `Popup`, `TabBar`, `TabButton`, and the scroll bars and containers `ScrollBar`, `ScrollView`, `ApplicationWindow`, `Control`, `Pane`, `Frame`, `GroupBox`, `Page`, `SwipeView`, the dialog, field and row `Dialog`, `DialogButtonBox`, `TextArea`, `ItemDelegate`, and the choices and buttons `RadioButton`, `ToolBar`, `ToolButton`, `RoundButton`, `DelayButton`, and the indicators `ProgressBar`, `BusyIndicator`, on a `Theme` whose roles derive from three colours (`ljos_design::roles`); Basic's look moved to `Ljos.Controls.Basic`

Remaining:

- `SearchField` (Qt 6.10), the one control of Qt's Basic style that `Ljos.Controls.Basic` has not yet (#1383); migrate keeps a file that makes one where it is built with Qt's type table, which describes `SearchField` (built with `LJOS_QT_TYPES=none`, it lowers such a file unchecked)
- the other styles
