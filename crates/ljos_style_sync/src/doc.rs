//! A doc.qt.io page as a flat list of blocks in reading order: headings,
//! paragraphs, list items, tables and QML signatures.
//!
//! Everything the manifest needs is read off this list, not off the HTML,
//! so a change to the site's markup is fixed here once, and the extraction
//! (extract.rs) stays a set of rules over plain text. Only the page's main
//! column is read; the site's menus and footer are not.

use scraper::{ElementRef, Html, Selector, node::Node};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    /// The Qt version the page says it documents, `major.minor`.
    pub version: Option<String>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    Heading {
        level: u8,
        id: String,
        text: String,
    },
    /// A paragraph or a list item.
    Text(Text),
    Table(Table),
    /// A QML signature in a property or method's documentation.
    Proto {
        text: String,
        method: bool,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Text {
    pub text: String,
    /// What is set as code (`Material.Pink`).
    pub codes: Vec<String>,
    pub links: Vec<Link>,
    pub item: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Link {
    pub href: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    /// The table's class (`valuelist`, `generic`).
    pub class: String,
    /// The header cells, empty when the table has none.
    pub header: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cell {
    pub text: String,
    pub codes: Vec<String>,
}

impl Block {
    pub fn heading(&self) -> Option<(u8, &str, &str)> {
        match self {
            Block::Heading { level, id, text } => Some((*level, id, text)),
            _ => None,
        }
    }
}

fn selector(s: &str) -> Selector {
    Selector::parse(s).expect("a selector written in this file")
}

pub fn parse(html: &str) -> Page {
    let doc = Html::parse_document(html);
    let version = doc
        .select(&selector("title"))
        .next()
        .and_then(|t| version_in(&t.text().collect::<String>()));

    // doc.qt.io puts the page in `div.mainContent`; a page without one (an
    // older layout, a snippet in a test) is read whole.
    let main = doc.select(&selector("div.mainContent")).next();
    let blocks_of = selector("h1, h2, h3, h4, p, li, table, div.qmlproto");
    let elements: Vec<ElementRef> = match main {
        Some(main) => main.select(&blocks_of).collect(),
        None => doc.select(&blocks_of).collect(),
    };

    let mut blocks = Vec::new();
    for el in elements {
        if inside_block(el) || has_class(el, "naviNextPrevious") || has_class(el, "figCaption") {
            continue;
        }
        let name = el.value().name();
        match name {
            "h1" | "h2" | "h3" | "h4" => blocks.push(Block::Heading {
                level: name.as_bytes()[1] - b'0',
                id: el.value().attr("id").unwrap_or_default().to_owned(),
                text: text_of(el),
            }),
            "p" | "li" => {
                let t = Text {
                    text: text_of(el),
                    codes: codes_of(el),
                    links: links_of(el),
                    item: name == "li",
                };
                if !t.text.is_empty() {
                    blocks.push(Block::Text(t));
                }
            }
            "table" => blocks.push(Block::Table(table_of(el))),
            "div" => {
                let func = el.select(&selector("td.tblQmlFuncNode")).next();
                let node = func.or_else(|| el.select(&selector("td")).next());
                if let Some(node) = node {
                    blocks.push(Block::Proto {
                        text: text_of(node),
                        method: func.is_some(),
                    });
                }
            }
            _ => {}
        }
    }
    Page { version, blocks }
}

/// `major.minor` of the first `Qt x.y[.z]` in a page's title.
pub fn version_in(title: &str) -> Option<String> {
    let at = title.rfind("Qt ")?;
    let rest = &title[at + 3..];
    let digits: String = rest
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    let mut parts = digits.split('.').filter(|p| !p.is_empty());
    let (major, minor) = (parts.next()?, parts.next()?);
    Some(format!("{major}.{minor}"))
}

/// Whether the element sits in a block already read whole: a table's cells,
/// a list item's paragraphs, a signature's own table.
fn inside_block(el: ElementRef) -> bool {
    el.ancestors().any(|n| match n.value() {
        Node::Element(e) => {
            e.name() == "table"
                || e.name() == "li"
                || (e.name() == "div" && e.classes().any(|c| c == "qmlproto"))
        }
        _ => false,
    })
}

fn has_class(el: ElementRef, class: &str) -> bool {
    el.value().classes().any(|c| c == class)
}

/// The element's text with its whitespace runs made single spaces.
pub fn text_of(el: ElementRef) -> String {
    normalise(&el.text().collect::<String>())
}

pub fn normalise(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '\u{a0}')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn codes_of(el: ElementRef) -> Vec<String> {
    el.select(&selector("code"))
        .map(text_of)
        .filter(|c| !c.is_empty())
        .collect()
}

fn links_of(el: ElementRef) -> Vec<Link> {
    el.select(&selector("a[href]"))
        .map(|a| Link {
            href: a.value().attr("href").unwrap_or_default().to_owned(),
            text: text_of(a),
        })
        .collect()
}

fn table_of(el: ElementRef) -> Table {
    let mut table = Table {
        class: el.value().attr("class").unwrap_or_default().to_owned(),
        ..Table::default()
    };
    for tr in el.select(&selector("tr")) {
        // A nested table's rows belong to it, not to this one.
        let own = tr
            .ancestors()
            .filter_map(ElementRef::wrap)
            .find(|a| a.value().name() == "table")
            .is_some_and(|t| t.id() == el.id());
        if !own {
            continue;
        }
        let th: Vec<String> = tr.select(&selector("th")).map(text_of).collect();
        if !th.is_empty() && table.header.is_empty() && table.rows.is_empty() {
            table.header = th;
            continue;
        }
        let cells: Vec<Cell> = tr
            .select(&selector("td"))
            .map(|td| Cell {
                text: text_of(td),
                codes: codes_of(td),
            })
            .collect();
        if !cells.is_empty() {
            table.rows.push(cells);
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_version_from_the_title() {
        assert_eq!(
            version_in("iOS Style | Qt Quick Controls | Qt 6.12.1").as_deref(),
            Some("6.12")
        );
        assert_eq!(
            version_in("Material Style | Qt 6.11").as_deref(),
            Some("6.11")
        );
        assert_eq!(version_in("Styles"), None);
    }

    #[test]
    fn reads_blocks_in_order_and_cells_once() {
        let page = parse(
            r#"<html><head><title>X | Qt 6.12.1</title></head><body>
            <nav><h2>Menu</h2></nav>
            <div class="mainContent">
              <h2 id="current-state">Current state</h2>
              <p>Those are: <a href="qml-qtquick-controls-dial.html">Dial</a>.</p>
              <table class="valuelist"><tr><th>Constant</th><th>Description</th></tr>
                <tr><td><p><code>Material.Light</code></p></td><td>Light theme (default)</td></tr>
              </table>
              <ul><li><p>Android: <a href="qtquickcontrols-material.html">Material Style</a></p></li></ul>
              <div class="qmlproto"><table class="qmlname"><tr><td class="tblQmlPropNode">
                <p><span class="name">Material.accent</span> : <span class="type">color</span></p>
              </td></tr></table></div>
            </div></body></html>"#,
        );
        assert_eq!(page.version.as_deref(), Some("6.12"));
        let kinds: Vec<&str> = page
            .blocks
            .iter()
            .map(|b| match b {
                Block::Heading { .. } => "h",
                Block::Text(t) if t.item => "li",
                Block::Text(_) => "p",
                Block::Table(_) => "table",
                Block::Proto { .. } => "proto",
            })
            .collect();
        assert_eq!(kinds, ["h", "p", "table", "li", "proto"]);
        let Block::Table(t) = &page.blocks[2] else {
            panic!()
        };
        assert_eq!(t.header, ["Constant", "Description"]);
        assert_eq!(t.rows[0][0].codes, ["Material.Light"]);
        let Block::Proto { text, method } = &page.blocks[4] else {
            panic!()
        };
        assert_eq!(text, "Material.accent : color");
        assert!(!method);
    }
}
