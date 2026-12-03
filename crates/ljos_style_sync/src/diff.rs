//! What changed between the committed manifest and the docs, one line per
//! entry, as `--check` prints it and the drift issue quotes it.
//!
//! Compared as data, not as text, so a manifest reformatted by hand is not
//! drift.

use ljos_style_manifest::{Attached, ConfKey, Control, Enum, EnvVar, Manifest, Method, Property};

pub fn diff(old: &Manifest, new: &Manifest) -> Vec<String> {
    let mut out = Vec::new();
    let mut field = |name: &str, a: String, b: String| {
        if a != b {
            out.push(format!("~ {name}: {a} -> {b}"));
        }
    };
    field("style", old.style.clone(), new.style.clone());
    field("module", old.module.clone(), new.module.clone());
    field(
        "dialect_module",
        old.dialect_module.clone(),
        new.dialect_module.clone(),
    );
    field("qt_version", old.qt_version.clone(), new.qt_version.clone());
    field("since", old.since.clone(), new.since.clone());
    field("sources", old.sources.join(", "), new.sources.join(", "));
    field(
        "platforms",
        old.platforms.join(", "),
        new.platforms.join(", "),
    );
    field(
        "default_on",
        old.default_on.join(", "),
        new.default_on.join(", "),
    );
    field(
        "fallback_style",
        old.fallback_style.clone(),
        new.fallback_style.clone(),
    );

    keyed(
        &mut out,
        "control",
        &old.controls,
        &new.controls,
        |c| c.name.clone(),
        show_control,
    );
    for a in &new.attached {
        match old.attached(&a.name) {
            None => out.push(format!("+ attached {}", a.name)),
            Some(o) => attached(&mut out, o, a),
        }
    }
    for a in &old.attached {
        if new.attached(&a.name).is_none() {
            out.push(format!("- attached {}", a.name));
        }
    }
    keyed(
        &mut out,
        "enum",
        &old.enums,
        &new.enums,
        |e| format!("{}.{}", e.owner, e.name),
        show_enum,
    );
    keyed(
        &mut out,
        "environment",
        &old.environment,
        &new.environment,
        |e| e.name.clone(),
        show_env,
    );
    keyed(
        &mut out,
        "conf",
        &old.conf,
        &new.conf,
        |c| format!("[{}] {}", c.group, c.key),
        show_conf,
    );
    out
}

fn attached(out: &mut Vec<String>, old: &Attached, new: &Attached) {
    let prop_key = |p: &Property| format!("{}.{}", new.name, p.name);
    keyed(
        out,
        "property",
        &old.properties,
        &new.properties,
        prop_key,
        show_property,
    );
    let method_key = |m: &Method| format!("{}.{}", new.name, m.signature);
    keyed(
        out,
        "method",
        &old.methods,
        &new.methods,
        method_key,
        |_| String::new(),
    );
}

/// Lists compared by a key: `+` for a new entry, `-` for a gone one, `~`
/// with both renderings for one that changed.
fn keyed<T>(
    out: &mut Vec<String>,
    what: &str,
    old: &[T],
    new: &[T],
    key: impl Fn(&T) -> String,
    show: impl Fn(&T) -> String,
) {
    let line = |sign: char, k: &str, shown: &str| {
        if shown.is_empty() {
            format!("{sign} {what} {k}")
        } else {
            format!("{sign} {what} {k}: {shown}")
        }
    };
    for n in new {
        let k = key(n);
        match old.iter().find(|o| key(o) == k) {
            None => out.push(line('+', &k, &show(n))),
            Some(o) => {
                let (a, b) = (show(o), show(n));
                if a != b {
                    out.push(format!("~ {what} {k}: {a} -> {b}"));
                }
            }
        }
    }
    for o in old {
        let k = key(o);
        if !new.iter().any(|n| key(n) == k) {
            out.push(line('-', &k, &show(o)));
        }
    }
}

fn show_control(c: &Control) -> String {
    if c.supported {
        "supported".to_owned()
    } else {
        format!("unsupported, falls back to {}", c.fallback)
    }
}

fn show_property(p: &Property) -> String {
    let mut s = format!("{} = {:?}", p.r#type, p.default);
    if p.inherits {
        s.push_str(", inherits");
    }
    if p.readonly {
        s.push_str(", read-only");
    }
    if !p.since.is_empty() {
        s.push_str(&format!(", since {}", p.since));
    }
    s
}

fn show_enum(e: &Enum) -> String {
    e.values.join(", ")
}

fn show_env(e: &EnvVar) -> String {
    e.values.clone()
}

fn show_conf(c: &ConfKey) -> String {
    c.values.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_qt_added_changed_and_dropped() {
        let old = Manifest {
            qt_version: "6.11".into(),
            enums: vec![Enum {
                owner: "Material".into(),
                name: "Theme".into(),
                values: vec!["Light".into(), "Dark".into()],
            }],
            environment: vec![EnvVar {
                name: "QT_QUICK_CONTROLS_MATERIAL_OLD".into(),
                ..EnvVar::default()
            }],
            ..Manifest::default()
        };
        let mut new = old.clone();
        new.qt_version = "6.12".into();
        new.enums[0].values.push("System".into());
        new.environment.clear();
        new.controls.push(Control {
            name: "Calendar".into(),
            supported: true,
            ..Control::default()
        });
        assert_eq!(
            diff(&old, &new),
            [
                "~ qt_version: 6.11 -> 6.12",
                "+ control Calendar: supported",
                "~ enum Material.Theme: Light, Dark -> Light, Dark, System",
                "- environment QT_QUICK_CONTROLS_MATERIAL_OLD",
            ]
        );
        assert!(diff(&new, &new).is_empty());
    }
}
