# Local storage

The SQL database a file opens on the device: Qt's `LocalStorage`
singleton, which `Ljos.LocalStorage` has under its own name
([DIALECT.md §4.1](../../DIALECT.md#41-modules)). Written only by the lane
building this area.

Built:

- The `LocalStorage` singleton, `openDatabaseSync` and its transactions,
  in `Ljos.LocalStorage`.
- The `QtQuick.LocalStorage` import lowered to `Ljos.LocalStorage` (§6.1).

Remaining:

- Typed results for a transaction's rows; a script reading them is
  JavaScript until then.
