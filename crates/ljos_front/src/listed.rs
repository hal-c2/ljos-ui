//! Which script a `qmldir` gives a name.
//!
//! A `qmldir` may list one name several times, a line for each version of
//! the module (`Prices 1.0 prices.js`, `Prices 2.0 newer.js`), and which
//! line an import reads depends on the version it asks for. The rules are
//! what Qt 6.11 and 6.12 were seen to do
//! (`features/language/qmldir-script-versions.feature`); a type's differ.

use crate::project::join;

/// `1.4`, or `1` with no minor number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u16,
    pub minor: Option<u16>,
}

impl Version {
    /// The version `text` writes, if it is one.
    pub fn parse(text: &str) -> Option<Self> {
        let (major, minor) = match text.split_once('.') {
            Some((major, minor)) => (major, Some(minor)),
            None => (text, None),
        };
        Some(Self {
            major: major.parse().ok()?,
            minor: minor.map(str::parse).transpose().ok()?,
        })
    }

    fn minor(self) -> u16 {
        self.minor.unwrap_or(0)
    }

    /// Whether an import that asks for `self` may be given a line of the
    /// version `line`: one of its major number that is not newer.
    fn takes(self, line: Self) -> bool {
        line.major == self.major && self.minor.is_none_or(|minor| line.minor() <= minor)
    }
}

/// A line of a `qmldir` that lists a script, or what stands for one in the
/// build that writes the `qmldir`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    /// None where the line has none.
    pub version: Option<Version>,
    /// The file: from the directory of what lists it, or in a
    /// [`Project`](crate::project::Project) its key.
    pub path: String,
}

/// The `scripts` a `qmldir` in `dir` lists, each with the key of its file.
pub fn keyed(dir: &str, scripts: Vec<Script>) -> Vec<Script> {
    let keyed = |script: Script| Script {
        path: join(dir, &script.path),
        ..script
    };
    scripts.into_iter().map(keyed).collect()
}

/// What reads a listed script, which says what line of several it gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The bare name, through an import of this version, or none: also a
    /// file beside the `qmldir`, which imports nothing.
    Bare(Option<Version>),
    /// `S.Prices` of `import Shop 1.4 as S`.
    Qualified(Option<Version>),
    /// `S.Prices` of a script's own `.import Shop 1.4 as S`.
    Directive,
}

/// The file of the line `asked` is given of those `lines` that list `name`,
/// which are in the order they are written.
pub(crate) fn choose<'l>(lines: &'l [Script], name: &str, asked: Asked) -> Option<&'l str> {
    let named = || lines.iter().filter(|line| line.name == name);
    let last = || named().next_back();
    let chosen = match asked {
        // Qt 6.11: a script's own import takes the last line written,
        // whatever version it asks for.
        Asked::Directive => last(),
        // Qt 6.11: with no version asked for, the line with the highest
        // minor number, whatever its major number is, and the first of two
        // alike. (`Badge 2.0` would come before `Badge 1.5`: a type's is
        // the highest version.)
        Asked::Bare(None) | Asked::Qualified(None) => named()
            .find(|line| line.version.is_none())
            .or_else(|| newest(named())),
        Asked::Bare(Some(version)) => fitting(named(), version),
        // Qt 6.11: through an import's name, one that asks for a version
        // nothing is listed for gets the last line written.
        Asked::Qualified(Some(version)) => fitting(named(), version).or_else(last),
    };
    chosen.map(|line| line.path.as_str())
}

/// The newest line an import of `version` may be given. One with no version
/// of its own is none of them.
fn fitting<'l>(lines: impl Iterator<Item = &'l Script>, version: Version) -> Option<&'l Script> {
    let fit = lines.filter(|line| line.version.is_some_and(|line| version.takes(line)));
    newest(fit)
}

/// The first of the `lines` whose version has the highest minor number.
fn newest<'l>(lines: impl Iterator<Item = &'l Script>) -> Option<&'l Script> {
    let of = |line: &Script| line.version.map(Version::minor);
    lines.fold(None, |best: Option<&'l Script>, line| match best {
        Some(best) if of(best) >= of(line) => Some(best),
        _ => Some(line),
    })
}

#[cfg(test)]
mod tests {
    use super::{Asked, Script, Version, choose};

    /// `1.0 2.0 -`: a line of `Prices` for each, `-` one with no version,
    /// whose file is what is written.
    fn lines(written: &str) -> Vec<Script> {
        let line = |version: &str| Script {
            name: "Prices".to_string(),
            version: Version::parse(version),
            path: version.to_string(),
        };
        written.split_whitespace().map(line).collect()
    }

    fn given(written: &str, asked: Asked) -> Option<String> {
        choose(&lines(written), "Prices", asked).map(str::to_string)
    }

    fn version(text: &str) -> Option<Version> {
        Some(Version::parse(text).expect("a version"))
    }

    #[test]
    fn a_version_is_one_or_two_numbers() {
        let read = |text| Version::parse(text).map(|v| (v.major, v.minor));
        assert_eq!(read("1.4"), Some((1, Some(4))));
        assert_eq!(read("2"), Some((2, None)));
        for text in ["", "a", "1.", ".1", "1.0.3", "-", "1.x"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn with_no_version_asked_for_the_highest_minor_number_is_read() {
        for (written, file) in [
            ("1.0", "1.0"),
            ("1.0 2.0", "1.0"),
            ("2.0 1.0", "2.0"),
            ("1.5 2.0", "1.5"),
            ("2.0 1.5", "1.5"),
            ("1.0 1.5 2.0 2.3", "1.5"),
            ("2.3 1.5 2.0 1.0", "1.5"),
            ("1.3 2.3", "1.3"),
            ("2.3 1.3", "2.3"),
            ("1.0 - 2.5", "-"),
        ] {
            for asked in [Asked::Bare(None), Asked::Qualified(None)] {
                assert_eq!(given(written, asked).as_deref(), Some(file), "{written}");
            }
        }
    }

    #[test]
    fn a_version_asked_for_reads_nothing_newer() {
        for (written, asked, bare, qualified) in [
            ("1.0 1.5 2.0", "1.4", Some("1.0"), "1.0"),
            ("1.0 1.5 2.0", "1.5", Some("1.5"), "1.5"),
            ("1.0 1.5 2.0", "1", Some("1.5"), "1.5"),
            ("1.0 1.5 2.0", "2.0", Some("2.0"), "2.0"),
            // Nothing fits: the last, and only through an import's name.
            ("1.5 1.3", "1.0", None, "1.3"),
            ("2.0", "1.0", None, "2.0"),
            ("-", "1.0", None, "-"),
        ] {
            let read = |asked| given(written, asked);
            let told = format!("{asked} of {written}");
            assert_eq!(read(Asked::Bare(version(asked))).as_deref(), bare, "{told}");
            assert_eq!(
                read(Asked::Qualified(version(asked))).as_deref(),
                Some(qualified),
                "{told}"
            );
        }
    }

    #[test]
    fn a_scripts_own_import_reads_the_last_line() {
        assert_eq!(given("1.0 1.5 -", Asked::Directive).as_deref(), Some("-"));
        assert_eq!(given("2.0 1.0", Asked::Directive).as_deref(), Some("1.0"));
        assert_eq!(choose(&lines("1.0"), "Rates", Asked::Directive), None);
    }
}
