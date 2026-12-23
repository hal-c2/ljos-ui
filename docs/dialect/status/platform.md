# Platform

What a file asks of the platform: Qt's settings, standard paths and
permissions, which `Ljos.Platform` has under their own names, beside
`NotificationPermission`, and the system's menus, `Ljos.Platform.Menus` ([DIALECT.md §4.1](../../DIALECT.md#41-modules)).
Written only by the lane building this area.

Built:

- `Settings`, the `StandardPaths` singleton, and `BluetoothPermission`,
  `CalendarPermission`, `CameraPermission`, `ContactsPermission`,
  `LocationPermission` and `MicrophonePermission`, in `Ljos.Platform`.
- The `QtCore` import lowered to `Ljos.Platform` (§6.1).
- `MenuBar`, `Menu`, `MenuItem` and `MenuSeparator` of `Qt.labs.platform`
  in `Ljos.Platform.Menus`, its import lowered (§4.1, #1688).

Remaining:

- `SystemInformation` and Qt's other types of the module, which Ljós's
  runtime has none of yet: a file using one is kept. So is one using
  `Qt.labs.platform`'s dialogs or its `SystemTrayIcon`.
