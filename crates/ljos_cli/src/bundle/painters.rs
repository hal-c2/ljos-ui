//! What draws the program. On Linux GL does, and the processor where GL
//! cannot be had: wgpu is about 2 MB of the program for a machine without
//! a working GL alone. It is built in where 3D views need it anyway, and
//! where QML the build has not seen may (a program its users change, or
//! one the inspector looks at).
//!
//! And what its windows open with there: X11 beside Wayland, and a title
//! bar of the program's own, unless the author leaves them out.

use anyhow::bail;

use super::reach::Report;

/// A part of a Linux program's windows the author can leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowPart {
    X11,
    TitleBar,
}

impl WindowPart {
    const ALL: [Self; 2] = [Self::X11, Self::TitleBar];

    /// packed-app's feature, which `--no-` leaves out.
    fn feature(self) -> &'static str {
        match self {
            Self::X11 => "x11",
            Self::TitleBar => "title-bar",
        }
    }

    /// What a program without it does.
    fn left_out(self) -> &'static str {
        match self {
            Self::X11 => {
                "opens its windows on Wayland alone (--no-x11): on a desktop with X11 alone it does not start, and says why"
            }
            Self::TitleBar => {
                "leaves title bars to the compositor (--no-title-bar): where it draws none, a window has a plain frame without its title, which still moves, resizes and closes it"
            }
        }
    }
}

/// What the author asked of the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Asked<'a> {
    pub no_gpu: bool,
    pub without: &'a [WindowPart],
    /// QML the build has not seen may be given to the program.
    pub malleable: bool,
    /// The program is a set's, whose 3D library draws with a wgpu of its
    /// own on the runtime's GL.
    pub set: bool,
    /// The program's: a triple, or this machine's system.
    pub machine: &'a str,
}

impl Asked<'_> {
    /// Whether the shell has a painter on EGL there (`ljos_shell`'s
    /// build.rs), and X11 and a title bar of its own. Elsewhere it draws
    /// with wgpu, whatever the program's features say.
    fn linux(self) -> bool {
        !["-android", "-apple-", "-windows"]
            .iter()
            .any(|system| self.machine.contains(system))
            && !["android", "ios", "macos", "windows"].contains(&self.machine)
    }

    /// What cannot be asked for at once, said before the QML is read.
    /// `three_d` is whether `--3d` was given, `parts` those of `--with`.
    pub fn check(self, three_d: bool, parts: &[String]) -> anyhow::Result<()> {
        for part in self.without.iter().map(|part| part.feature()) {
            if parts.iter().any(|asked| asked == part) {
                bail!("--no-{part} leaves out what --with {part} asks for: one or the other");
            }
            if !self.linux() {
                bail!(
                    "--no-{part} is for Linux: a program for {} has neither X11 nor a title bar of its own",
                    self.machine
                );
            }
        }
        if !self.no_gpu {
            return Ok(());
        }
        let part = parts
            .iter()
            .find(|part| ["gl", "wgpu", "quick3d", "physics"].contains(&part.as_str()));
        let asked = if three_d {
            Some("--3d".to_owned())
        } else {
            part.map(|part| format!("--with {part}"))
        };
        if let Some(asked) = asked {
            bail!(
                "--no-gpu draws on the processor alone, and {asked} needs the GPU: one or the other"
            );
        }
        if !self.linux() {
            bail!(
                "--no-gpu is for Linux: a program for {} is always drawn with wgpu",
                self.machine
            );
        }
        Ok(())
    }

    /// Settles what draws the program, adding what that needs to its
    /// `features`, and says it.
    pub fn settle(self, report: &Report, features: &mut Vec<String>) -> anyhow::Result<Painters> {
        let has = |name: &str| features.iter().any(|feature| feature == name);
        // Physics moves the nodes of a scene, which comes with it.
        let scenes = has("quick3d") || has("physics");
        let gl = !self.no_gpu && self.linux();
        let mut said = Vec::new();
        if self.no_gpu {
            if let Some(needs) = &report.gpu {
                bail!(
                    "{needs}\n--no-gpu draws on the processor alone, which cannot draw it: build without --no-gpu, or leave it out of the QML"
                );
            }
            if scenes {
                // Reached without a View3D: the module's crate still
                // draws with wgpu.
                bail!(
                    "the QML reaches QtQuick3D, which wgpu draws, and --no-gpu draws on the processor alone: one or the other"
                );
            }
            // The processor draws such a window all the same, so the
            // program is built. GL draws it as it is written.
            if let Some(windows) = &report.see_through {
                said.push(format!(
                    "WARNING: {windows}: --no-gpu draws on the processor alone, which draws the window over black"
                ));
            }
            said.push("draws on the processor alone (--no-gpu)".to_owned());
        } else if !gl {
            said.push(format!(
                "draws with wgpu, as every program for {} does",
                self.machine
            ));
        } else if self.set && scenes && !has("wgpu") && !self.malleable {
            said.push(
                "draws with GL, and 3D views with wgpu on it, which their library brings; on the processor where GL cannot be had (--with wgpu draws with wgpu there)".to_owned(),
            );
        } else if !self.set && scenes {
            said.push("draws with GL, and with wgpu, which 3D views need".to_owned());
        } else if has("wgpu") {
            said.push(
                "draws with GL, and with wgpu where GL cannot be had (--with wgpu)".to_owned(),
            );
        } else if self.malleable {
            features.push("wgpu".to_owned());
            said.push("draws with GL, and with wgpu where GL cannot be had: a program its users change, or one the inspector looks at, may be given QML that needs the GPU".to_owned());
        } else {
            said.push("draws with GL, and on the processor where GL cannot be had (--with wgpu draws with wgpu there)".to_owned());
        }
        said.extend(self.without.iter().map(|part| part.left_out().to_owned()));
        let mut kept = Vec::new();
        if gl {
            kept.push("gl");
        }
        if self.linux() {
            let window = WindowPart::ALL.iter();
            kept.extend(
                window
                    .filter(|part| !self.without.contains(part))
                    .map(|part| part.feature()),
            );
        }
        Ok(Painters {
            kept,
            whole: !self.no_gpu && self.without.is_empty(),
            processor_alone: self.no_gpu,
            said,
        })
    }
}

/// What draws the program, settled.
#[derive(Debug, PartialEq, Eq)]
pub struct Painters {
    /// Those of packed-app's default features the program keeps, besides
    /// `js`.
    kept: Vec<&'static str>,
    /// Whether that is all the machine has.
    whole: bool,
    pub processor_alone: bool,
    /// What the bundle says of it, a line at a time.
    pub said: Vec<String>,
}

impl Painters {
    /// `features` as cargo is told them, for a program with or without the
    /// JS engine, and whether packed-app's default ones are kept. Those
    /// are `js`, `gl`, `x11` and `title-bar`: a program without one of them
    /// leaves the defaults out, and names those it keeps.
    pub fn with_defaults(&self, features: &[String], js: bool) -> (Vec<String>, bool) {
        let mut features = features.to_vec();
        let defaults = js && self.whole;
        if !defaults {
            for name in js
                .then_some("js")
                .into_iter()
                .chain(self.kept.iter().copied())
            {
                if !features.iter().any(|feature| feature == name) {
                    features.push(name.to_owned());
                }
            }
        }
        (features, defaults)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: &str = "x86_64-unknown-linux-gnu";

    fn asked(no_gpu: bool, malleable: bool, machine: &str) -> Asked<'_> {
        Asked {
            no_gpu,
            without: &[],
            malleable,
            set: false,
            machine,
        }
    }

    fn owned(words: &[&str]) -> Vec<String> {
        words.iter().map(|&word| word.to_owned()).collect()
    }

    #[test]
    fn wgpu_comes_only_where_something_needs_it() {
        for (features, malleable, machine, has, says) in [
            (&[][..], false, LINUX, &[][..], "on the processor where GL"),
            (&["wgpu"], false, LINUX, &["wgpu"], "(--with wgpu)"),
            (&["quick3d"], true, LINUX, &["quick3d"], "3D views need"),
            (&["physics"], false, LINUX, &["physics"], "3D views need"),
            (&["user-qml"], true, "linux", &["user-qml", "wgpu"], "users"),
            (&[], true, "macos", &[], "every program for macos"),
        ] {
            let mut features = owned(features);
            let painters = asked(false, malleable, machine)
                .settle(&Report::default(), &mut features)
                .unwrap();
            assert_eq!(features, owned(has));
            assert!(painters.said.concat().contains(says), "{painters:?}");
        }
    }

    #[test]
    fn a_sets_runtime_has_wgpu_only_when_it_draws_windows_with_it() {
        for (features, malleable, has, says) in [
            (
                &["quick3d"][..],
                false,
                &["quick3d"][..],
                "their library brings",
            ),
            (
                &["quick3d", "wgpu"],
                false,
                &["quick3d", "wgpu"],
                "(--with wgpu)",
            ),
            (&["quick3d"], true, &["quick3d", "wgpu"], "users"),
        ] {
            let mut features = owned(features);
            let asked = Asked {
                set: true,
                ..asked(false, malleable, LINUX)
            };
            let painters = asked.settle(&Report::default(), &mut features).unwrap();
            assert_eq!(features, owned(has));
            assert!(painters.said.concat().contains(says), "{painters:?}");
        }
    }

    #[test]
    fn a_program_names_the_default_features_it_keeps() {
        let named = |no_gpu, machine, js| {
            let mut features = owned(&["regex"]);
            asked(no_gpu, false, machine)
                .settle(&Report::default(), &mut features)
                .unwrap()
                .with_defaults(&features, js)
        };
        for (no_gpu, machine, js, features, defaults) in [
            (false, LINUX, true, &["regex"][..], true),
            (
                false,
                LINUX,
                false,
                &["regex", "gl", "x11", "title-bar"],
                false,
            ),
            (false, "aarch64-apple-darwin", false, &["regex"], false),
            (
                true,
                LINUX,
                true,
                &["regex", "js", "x11", "title-bar"],
                false,
            ),
            (true, LINUX, false, &["regex", "x11", "title-bar"], false),
        ] {
            assert_eq!(named(no_gpu, machine, js), (owned(features), defaults));
        }
    }

    #[test]
    fn a_window_part_is_left_out_by_name() {
        use WindowPart::{TitleBar, X11};
        for (without, asked_for, named, lines) in [
            (&[X11][..], &[][..], &["js", "gl", "title-bar"][..], 2),
            (&[TitleBar], &["x11"], &["x11", "js", "gl"], 2),
            (&[X11, TitleBar], &[], &["js", "gl"], 3),
        ] {
            let mut features = owned(asked_for);
            let asked = Asked {
                without,
                ..asked(false, false, LINUX)
            };
            asked.check(false, &features).unwrap();
            let painters = asked.settle(&Report::default(), &mut features).unwrap();
            assert_eq!(painters.said.len(), lines, "{painters:?}");
            assert_eq!(
                painters.with_defaults(&features, true),
                (owned(named), false)
            );
        }
    }

    #[test]
    fn a_window_part_is_not_left_out_where_it_is_asked_for_or_there_is_none() {
        let refused = |machine, parts: &[&str]| {
            Asked {
                without: &[WindowPart::TitleBar],
                ..asked(false, false, machine)
            }
            .check(false, &owned(parts))
            .unwrap_err()
            .to_string()
        };
        assert!(refused(LINUX, &["title-bar"]).contains("--with title-bar"));
        assert!(refused("aarch64-linux-android", &[]).contains("is for Linux"));
    }

    #[test]
    fn the_processor_alone_is_refused_what_it_cannot_draw() {
        let refused = |report: &str, features: &[&str]| {
            asked(true, false, LINUX)
                .settle(&Report::read(report), &mut owned(features))
                .unwrap_err()
                .to_string()
        };
        let shader = refused("needs the GPU: Main.qml:3:3: ShaderEffect\n", &[]);
        assert!(shader.starts_with("needs the GPU: Main.qml:3:3: ShaderEffect\n--no-gpu"));
        assert!(refused("", &["quick3d"]).contains("QtQuick3D"));

        let seen = asked(true, false, LINUX)
            .settle(
                &Report::read("can be seen through: Main.qml:2:1: Window\n"),
                &mut Vec::new(),
            )
            .unwrap();
        assert!(
            seen.said[0].starts_with("WARNING: can be seen through: Main.qml:2:1: Window: "),
            "{seen:?}"
        );
    }

    #[test]
    fn only_linux_has_a_program_with_no_gpu() {
        for machine in ["aarch64-linux-android", "aarch64-apple-ios", "windows"] {
            let refused = asked(true, false, machine).check(false, &[]).unwrap_err();
            assert!(refused.to_string().contains(machine), "{refused}");
            asked(false, false, machine).check(true, &[]).unwrap();
        }
        asked(true, false, "linux").check(false, &[]).unwrap();
        asked(true, false, LINUX)
            .check(false, &owned(&["wgpu"]))
            .unwrap_err();
    }
}
