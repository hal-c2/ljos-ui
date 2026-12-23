//! `Ljos.Controls.Universal` and `Ljos.Controls.Fusion`: Qt's Universal
//! and Fusion looks in Ljós's API (docs/DIALECT.md §4.16, #1260).
//!
//! Each module has every name `Ljos.Controls` has, so a file changes look
//! by its import alone. A name is the look's own file where Ljós gives the
//! look one (a twin that adds a member of Ljos.Controls'), else Qt's style
//! file, else Basic's, as Qt's style is Basic where it draws nothing of its
//! own, else Ljos.Controls' own (its `Icon` and `Theme`).
//!
//! What an app asks of a subtree is `Appearance`, as in every look. The
//! Universal style draws it ([`crate::style`]'s Universal walk takes an
//! item's Appearance as its Universal members); Fusion draws from the
//! palette, which Appearance reaches with the other palette looks.

use std::collections::{BTreeSet, HashMap};

use ljos_engine::{Engine, LjosType, MetaRef, Version};
use ljos_platform::{FileDialog, FolderDialog};

use crate::ljos::{DRAWN, OWN_BASIC};
use crate::style::{BASIC, FUSION, Fusion, UNIVERSAL};
use crate::{ljos_style, util};

/// A look of Ljós's API over one of Qt's styles.
struct Look {
    module: &'static str,
    /// Ljós's own files for the look: twins of Qt's that add what
    /// Ljos.Controls has.
    own: &'static str,
    /// Qt's style files.
    style: &'static str,
}

const LOOKS: [Look; 2] = [
    Look {
        module: "Ljos.Controls.Universal",
        own: "Ljos/Controls/Universal",
        style: UNIVERSAL,
    },
    Look {
        module: "Ljos.Controls.Fusion",
        own: "Ljos/Controls/Fusion",
        style: FUSION,
    },
];

/// `styles` are the style files by directory. `built` says they are a
/// shaken build's, which carries only the files its QML reaches: a name
/// none has is then what the build left out, and is not warned of.
pub(crate) fn register(engine: &Engine, styles: &HashMap<String, Vec<String>>, built: bool) {
    let version = Version::new(1, 0);
    let files = |dir: &str| styles.get(dir).map_or(&[][..], Vec::as_slice);
    // The names Ljos.Controls has: Basic's drawn ones, its own and the
    // controls Basic has none of.
    let names: BTreeSet<&str> = DRAWN
        .iter()
        .copied()
        .chain(files(ljos_style::DIRECTORY).iter().map(String::as_str))
        .chain(files(OWN_BASIC).iter().map(String::as_str))
        .collect();
    for look in &LOOKS {
        crate::ljos::register_templates(engine, look.module, version);
        // The system draws them, as in every Ljos.Controls module.
        for meta in [FileDialog::static_meta(), FolderDialog::static_meta()] {
            engine.register_type(look.module, version, MetaRef::Static(meta));
        }
        if look.style == UNIVERSAL {
            // Universal's colours of its theme (`Universal.altHighColor`
            // and the rest), which Appearance has no member for.
            engine.register_type(look.module, version, crate::style::universal_attacher());
        }
        if look.style == FUSION {
            // The colours Fusion makes of a palette (`Fusion.outline(…)`),
            // which a control drawn to sit beside its own takes.
            engine.register_singleton::<Fusion>(look.module, version);
        }
        let dirs = [
            look.own,
            look.style,
            OWN_BASIC,
            BASIC,
            ljos_style::DIRECTORY,
        ];
        for name in &names {
            let Some(dir) = dirs.iter().find(|d| files(d).iter().any(|n| n == name)) else {
                if !built {
                    util::warn(
                        engine,
                        format!(
                            "{}.{name}: no style has it: the styles were not compiled when \
                             ljos_controls was built (its build script says why)",
                            look.module
                        ),
                    );
                }
                continue;
            };
            let key = format!("{dir}/{name}");
            match engine.register_file_type(look.module, version, &key) {
                // The style's font is the style's, under what an author sets.
                Ok(()) => crate::style_font::remember(engine, &key, dir),
                Err(err) => util::warn(engine, format!("{}: {err}", look.module)),
            }
        }
    }
}
