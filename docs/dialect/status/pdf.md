# PDF documents

What a file shows of a PDF document: Qt's PDF types, which `Ljos.Pdf` has
under their own names ([DIALECT.md §4.1](../../DIALECT.md#41-modules)).
Written only by the lane building this area.

Built:

- `PdfDocument`, `PdfPageImage`, `PdfPageNavigator`, `PdfSelection`,
  `PdfSearchModel`, `PdfLinkModel` and `PdfBookmarkModel`, and the viewers
  `PdfMultiPageView`, `PdfPageView`, `PdfScrollablePageView`,
  `PdfLinkDelegate` and `PdfStyle`, in `Ljos.Pdf`.
- The `QtQuick.Pdf` import lowered to `Ljos.Pdf` (§6.1).

Remaining:

- Nothing of the API; the viewers are Qt's QML, and keep its names.
