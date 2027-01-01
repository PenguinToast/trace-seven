//! Compile the editor's print filter from complete-position rules. An
//! affirmative answer here is a candidate, never placement authority.
use super::*;
use crate::puzzle::HostPile;
use serde_json::{Value, json};

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/puzzleHosting.json");

fn capabilities() -> Value {
    let mut g = crate::test_support::table();
    let mut host = g.runner.deck.pop().unwrap();
    let mut child = g.runner.deck.pop().unwrap();
    host.faceup = true;
    child.faceup = true;
    child.host = Some(host.uid);
    let prints = trace7_catalog::prints()
        .filter(|&id| definition(id).is_some())
        .collect::<Vec<_>>();
    let mut groups: Vec<(Vec<&str>, Value)> = Vec::new();
    let mut ice = None;
    let mut no_host = Vec::new();
    for &id in &prints {
        let d = definition(id).unwrap();
        host.id = id;
        let on_ice = id.card().kind == Kind::Ice;
        if on_ice && HostPile::setup(id, Some(true)).is_none() {
            no_host.push(id.name());
        }
        let Some(pile) = HostPile::setup(id, Some(host.rezzed)) else {
            continue;
        };
        let side = d.storage.map_or_else(
            || if on_ice { Side::Runner } else { id.card().side },
            |s| s.side,
        );
        let mut rule = json!({"side":side,"installed":pile == HostPile::Installed});
        let (limit, distinct) = if let Some(s) = d.storage {
            match s.faceup {
                Some(true) => (),
                Some(false) => rule["face"] = json!("down"),
                None => rule["face"] = json!("either"),
            }
            (s.limit, s.distinct)
        } else if let Some(r) = d.program_host {
            // A sibling may be placed later. Use the most generous
            // context available, then check the real rig at submission.
            if r.capacity_per_copy {
                g.rig.push(host.clone());
                for n in 1..limits::INSTALLED - 1 {
                    let mut sibling = Piece::issued(100 + Uid::try_from(n).unwrap(), id);
                    sibling.faceup = true;
                    g.rig.push(sibling);
                }
            }
            (r.slots, r.distinct)
        } else {
            let limit = d.modifiers.iter().find_map(|m| match m {
                Modifier::HostAssets { limit, .. } => Some(usize::from(*limit)),
                _ => None,
            });
            (limit.unwrap_or(usize::MAX), false)
        };
        if limit < limits::CHILDREN {
            rule["limit"] = json!(limit);
        }
        if distinct {
            rule["distinct"] = json!(true);
        }
        let candidates: Vec<_> = prints
            .iter()
            .copied()
            .filter(|p| p.card().side == side && p.card().kind != Kind::Identity)
            .collect();
        let mut cards = Vec::new();
        for &p in &candidates {
            child.id = p;
            let allowed = match d.storage {
                Some(s) => s.permits_print(id, p),
                None => g.attached_child(&host, &child),
            };
            if allowed {
                cards.push(p.name());
            }
        }
        g.rig.clear();
        assert!(!cards.is_empty(), "No possible children for {id}");
        if cards.len() != candidates.len() {
            rule["cards"] = json!(cards);
        }
        if on_ice {
            assert!(
                ice.as_ref().is_none_or(|previous| *previous == rule),
                "Ice {id} needs a distinct program filter"
            );
            ice = Some(rule);
        } else if let Some((ids, _)) = groups.iter_mut().find(|(_, other)| *other == rule) {
            ids.push(id.name());
        } else {
            groups.push((vec![id.name()], rule));
        }
    }
    json!({"ice":ice,"noHost":no_host,"groups":groups,
        "limits":{"installed":limits::INSTALLED, "total":limits::TOTAL,
            "tablePile":limits::TABLE_PILE, "children":limits::CHILDREN,
            "hostDepth":limits::HOST_DEPTH}})
}

#[test]
fn editor_covers_all_supported_hosts() {
    let data: Value = serde_json::from_slice(&std::fs::read(FILE).unwrap()).unwrap();
    assert!(
        capabilities() == data,
        "Regenerate with cargo test -p trace7-rules export_editor_hosting -- --ignored"
    );
}

// The projection above starts with declared host families. Check the
// inverse independently, starting from ordinary installable cards. A new
// attachment path must not create an invisible pile on a different host.
#[test]
fn attachments_cannot_bypass_the_declared_host_families() {
    let mut g = crate::test_support::table();
    let mut host = g.runner.deck.pop().unwrap();
    let mut child = g.runner.deck.pop().unwrap();
    host.faceup = true;
    child.faceup = true;
    child.host = Some(host.uid);
    let installs: Vec<_> = trace7_catalog::prints()
        .filter(|id| {
            !matches!(
                id.card().kind,
                Kind::Identity | Kind::Event | Kind::Operation
            )
        })
        .filter(|&id| definition(id).is_some())
        .collect();
    for &id in &installs {
        if HostPile::setup(id, Some(false)).is_some() {
            continue;
        }
        host.id = id;
        for &p in &installs {
            child.id = p;
            assert!(
                !g.attached_child(&host, &child),
                "{id} accepts {p} but has no host pile"
            );
        }
    }
}

#[test]
#[ignore = "Regenerate editor print candidates after changing attachment rules"]
fn export_editor_hosting() {
    std::fs::write(FILE, format!("{}\n", capabilities())).unwrap();
}
