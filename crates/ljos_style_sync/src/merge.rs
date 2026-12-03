//! A fresh read of the docs over the committed manifest: the docs' fields
//! are the fresh ones, the hand fields (`fallback`, `notes`, `behaviour`)
//! are the committed ones, so a re-sync only adds what Qt added.

use ljos_style_manifest::Manifest;

pub fn keep_hand_fields(fresh: Manifest, old: &Manifest) -> Manifest {
    let mut merged = fresh;
    for c in &mut merged.controls {
        if let Some(o) = old.control(&c.name) {
            if !o.fallback.is_empty() {
                c.fallback.clone_from(&o.fallback);
            }
            if !o.notes.is_empty() {
                c.notes.clone_from(&o.notes);
            }
        }
    }
    for a in &mut merged.attached {
        let Some(old_a) = old.attached(&a.name) else {
            continue;
        };
        for p in &mut a.properties {
            if let Some(o) = old_a.properties.iter().find(|o| o.name == p.name) {
                p.behaviour = o.behaviour;
            }
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;
    use ljos_style_manifest::{Attached, Behaviour, Control, Property};

    fn control(name: &str, supported: bool, fallback: &str, notes: &str) -> Control {
        Control {
            name: name.into(),
            supported,
            fallback: fallback.into(),
            notes: notes.into(),
        }
    }

    #[test]
    fn hand_fields_survive_and_new_entries_come_in() {
        let old = Manifest {
            controls: vec![control(
                "Tumbler",
                false,
                "Basic",
                "drawn by Basic until the iOS wheel exists",
            )],
            attached: vec![Attached {
                name: "Material".into(),
                properties: vec![Property {
                    name: "theme".into(),
                    behaviour: Behaviour::Hand,
                    ..Property::default()
                }],
                methods: vec![],
            }],
            ..Manifest::default()
        };
        let fresh = Manifest {
            controls: vec![
                control("Tumbler", false, "Fusion", ""),
                control("Calendar", true, "", ""),
            ],
            attached: vec![Attached {
                name: "Material".into(),
                properties: vec![
                    Property {
                        name: "theme".into(),
                        behaviour: Behaviour::Data,
                        ..Property::default()
                    },
                    Property {
                        name: "variant".into(),
                        behaviour: Behaviour::Data,
                        ..Property::default()
                    },
                ],
                methods: vec![],
            }],
            ..Manifest::default()
        };
        let m = keep_hand_fields(fresh, &old);
        assert_eq!(
            m.controls[0],
            control(
                "Tumbler",
                false,
                "Basic",
                "drawn by Basic until the iOS wheel exists"
            )
        );
        assert_eq!(m.controls[1].name, "Calendar");
        let props = &m.attached[0].properties;
        assert_eq!(props[0].behaviour, Behaviour::Hand);
        assert_eq!(props[1].behaviour, Behaviour::Data);
    }
}
