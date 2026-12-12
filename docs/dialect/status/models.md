# Models

Part of `Ljos.Models`, milestone M1 in [DIALECT.md §13](../../DIALECT.md#13-milestones). Written only by the lane building this area.

Built:

- `ListModel`, `ListElement` and `Instantiator` in `Ljos.Models`; `model.<role>` and `QtQml.Models` lowered (§4.8)
- a constant `ListModel` lowered to a typed list, its row type in `<File>.rows.ts` beside the file (§4.8)
- `DelegateChooser`, `DelegateChoice`, `TableModel`, `TableModelColumn`, `TreeModel`, `XmlListModel`, `XmlListModelRole` and `FolderListModel` in `Ljos.Models` as they are; `Qt.labs.qmlmodels`, `QtQml.XmlListModel` and `Qt.labs.folderlistmodel` lowered (§4.8, #1090)

Remaining:

- `XmlModel` with a decoder and `FolderModel`, in place of Qt's two (§4.8)
- All that §13 lists for this area.
