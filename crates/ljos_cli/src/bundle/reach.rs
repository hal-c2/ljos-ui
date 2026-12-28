//! What `ljos check --reaches` said of an application, line by line, and
//! the summary of it a bundle prints: what is long is counted, and listed
//! when asked.

use super::Lists;

/// The parts of the report a bundle reads, each as the line it came in.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The modules reached: `QtQuick`, `Ljos.Ui`.
    pub modules: Vec<String>,
    /// The dependencies of the runtime the QML needs (`network`), or
    /// nothing when the report did not say.
    pub needs: Option<Vec<String>>,
    style: Option<String>,
    style_files: Option<String>,
    links: Vec<String>,
    files: Option<String>,
    /// Where an address is computed, which names nothing a build can see.
    computed: Vec<String>,
    code: Option<String>,
    catalogues: Option<String>,
    fonts: Option<String>,
    /// The first place only a GPU draws: `needs the GPU: Main.qml:4:5:
    /// ShaderEffect`.
    pub gpu: Option<String>,
    /// The first window written to be seen through.
    pub see_through: Option<String>,
    /// `runs without the JS engine`, or the places that need it.
    pub js: Option<String>,
}

const WITHOUT_JS: &str = "runs without the JS engine";

impl Report {
    pub fn read(text: &str) -> Self {
        let mut report = Self::default();
        for line in text.lines() {
            report.take(line);
        }
        report
    }

    fn take(&mut self, line: &str) {
        let owned = || Some(line.to_owned());
        // A root that reaches nothing prints a bare `reaches`.
        if let Some(modules) = line.strip_prefix("reaches") {
            self.modules = names(modules);
        } else if line == WITHOUT_JS || line.starts_with("needs the JS engine") {
            // Before `needs `, which this and the next begin with too.
            self.js = owned();
        } else if line.starts_with("needs the GPU: ") {
            self.gpu = owned();
        } else if line.starts_with("can be seen through: ") {
            self.see_through = owned();
        } else if let Some(needs) = line.strip_prefix("needs ") {
            self.needs = Some(if needs == "nothing" {
                Vec::new()
            } else {
                names(needs)
            });
        } else if line.starts_with("style: ") || line == "carries every style" {
            self.style = self.style.take().or_else(owned);
        } else if line == "carries every file" || line.starts_with("leaves out ") {
            self.files = owned();
        } else if ["computed: ", "decodes its own: ", "from the network: "]
            .iter()
            .any(|kind| line.starts_with(kind))
        {
            self.computed.push(line.to_owned());
        } else if line == "keeps every component and export" || line.starts_with("drops ") {
            self.code = owned();
        } else if line.starts_with("carries catalogues ")
            || line.starts_with("carries no catalogues")
        {
            self.catalogues = owned();
        } else if line.starts_with("subsets ")
            || line.starts_with("keeps ") && line.contains(" whole")
        {
            self.fonts = owned();
        } else if line.starts_with("links ") {
            self.links.push(line.to_owned());
        } else if line.starts_with("carries ") {
            self.style_files = owned();
        }
    }

    pub fn runs_without_js(&self) -> bool {
        self.js.as_deref() == Some(WITHOUT_JS)
    }

    /// The summary, a line at a time, up to what the program does with
    /// its descriptions and the JS engine and what draws it, which are the
    /// bundle's to say.
    pub fn summary(&self, lists: Lists) -> Vec<String> {
        let mut said = vec![format!("reaches {}", self.modules.join(", "))];
        if let Some(needs) = &self.needs {
            said.push(if needs.is_empty() {
                "needs nothing".to_owned()
            } else {
                format!("needs {}", needs.join(", "))
            });
        }
        said.extend(self.gpu.clone());
        said.extend(self.style.clone());
        if lists.styles {
            said.extend(self.style_files.clone());
        }
        self.say_links(lists.parts, &mut said);
        if let Some(files) = &self.files {
            said.push(
                if lists.files || files == "carries every file" || files == "leaves out no files" {
                    files.clone()
                } else {
                    // A comma ends each path but the last.
                    let count = files.matches(',').count() + 1;
                    let noun = if count == 1 { "file" } else { "files" };
                    format!("leaves out {count} {noun} beside the QML (--list-files lists them)")
                },
            );
        }
        // Always, as the files such an address names are the ones a
        // program misses.
        said.extend(self.computed.iter().cloned());
        if let Some(code) = &self.code {
            said.push(
                if lists.code
                    || code == "keeps every component and export"
                    || code == "drops no components or exports"
                {
                    code.clone()
                } else {
                    count_code(code)
                },
            );
        }
        said.extend(self.catalogues.clone());
        said.extend(self.fonts.clone());
        said
    }

    /// The parts linked are counted. A large one linked for one of its
    /// types is always named: that type may belong in a part of its own,
    /// and the program pays for the rest until it is.
    fn say_links(&self, list: bool, said: &mut Vec<String>) {
        let mut counted = 0;
        for line in &self.links {
            if list || line.contains(" alone, of its ") && line.ends_with(" types") {
                said.push(line.clone());
            } else {
                counted += 1;
            }
        }
        if counted > 0 {
            let more = if counted < self.links.len() {
                "more "
            } else {
                ""
            };
            let noun = if counted == 1 { "part" } else { "parts" };
            said.push(format!(
                "links {counted} {more}{noun} of the toolkit its QML reaches (--list-parts lists them)"
            ));
        }
    }
}

fn names(list: &str) -> Vec<String> {
    list.split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// `drops Main.qml Old, logic.lts cube, unread.lts (not run)`, counted. A
/// module that is not run is no component or export, so it is counted
/// apart.
fn count_code(line: &str) -> String {
    let modules = line.matches(" (not run)").count();
    let dropped = (line.matches(',').count() + 1).saturating_sub(modules);
    let mut said = Vec::new();
    match dropped {
        0 => {}
        1 => said.push("drops 1 component or export nothing uses".to_owned()),
        n => said.push(format!("drops {n} components and exports nothing uses")),
    }
    match modules {
        0 => {}
        1 => said.push("does not run 1 module nothing reads".to_owned()),
        n => said.push(format!("does not run {n} modules nothing reads")),
    }
    format!("{} (--list-code lists them)", said.join(", and "))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAKEN: &str = "reaches Ljos.Ui, QtQuick\n\
        needs network, regex\n\
        needs the GPU: Main.qml:9:5: ShaderEffect\n\
        computed: Main.qml:4:11 may show a picture of any format\n\
        style: Basic\n\
        carries QtQuick/Controls/Basic/Button\n\
        links quick::TEXT for QtQuick.Text\n\
        links controls::CONTROLS for QtQuick.Controls.Button alone, of its 90 types\n\
        leaves out img/a.png, img/b.png\n\
        drops Main.qml Old, logic.lts cube, unread.lts (not run)\n\
        carries catalogues de (12 of 40 messages)\n\
        subsets fonts/icons.ttf (14 of 2234 glyphs)\n\
        runs without the JS engine\n";

    #[test]
    fn long_lines_are_counted() {
        let report = Report::read(SHAKEN);
        assert!(report.runs_without_js());
        assert_eq!(report.modules, ["Ljos.Ui", "QtQuick"]);
        assert_eq!(
            report.summary(Lists::default()),
            [
                "reaches Ljos.Ui, QtQuick",
                "needs network, regex",
                "needs the GPU: Main.qml:9:5: ShaderEffect",
                "style: Basic",
                "links controls::CONTROLS for QtQuick.Controls.Button alone, of its 90 types",
                "links 1 more part of the toolkit its QML reaches (--list-parts lists them)",
                "leaves out 2 files beside the QML (--list-files lists them)",
                "computed: Main.qml:4:11 may show a picture of any format",
                "drops 2 components and exports nothing uses, and does not run 1 module nothing reads (--list-code lists them)",
                "carries catalogues de (12 of 40 messages)",
                "subsets fonts/icons.ttf (14 of 2234 glyphs)",
            ]
        );
    }

    #[test]
    fn and_listed_when_asked() {
        let all = Lists {
            styles: true,
            files: true,
            code: true,
            parts: true,
        };
        let said = Report::read(SHAKEN).summary(all).join("\n");
        for line in SHAKEN.lines().filter(|line| *line != WITHOUT_JS) {
            assert!(said.contains(line), "{line} in\n{said}");
        }
    }

    #[test]
    fn a_program_that_keeps_everything_says_so() {
        let report = Report::read(
            "reaches\nneeds nothing\ncarries every style\ncarries every file\n\
             keeps every component and export\ncarries no catalogues\nkeeps every font whole\n\
             needs the JS engine: Main.qml:4:11: binding\n",
        );
        assert_eq!(report.modules, [""; 0]);
        assert_eq!(report.needs.as_deref(), Some(&[][..]));
        assert_eq!(
            report.js.as_deref(),
            Some("needs the JS engine: Main.qml:4:11: binding")
        );
        assert_eq!(
            report.summary(Lists::default()),
            [
                "reaches ",
                "needs nothing",
                "carries every style",
                "carries every file",
                "keeps every component and export",
                "carries no catalogues",
                "keeps every font whole",
            ]
        );
    }
}
