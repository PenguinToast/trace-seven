//! On a completed prep, TS matchStore.add merged the debrief into the
//! campaign header. Only the original Runner report belongs at the deal.
//! This adapter is exclusive to offline replay audits. Never change a
//! retained setup or the checks against the private package in raid::open.
use super::{Check, MatchHistory, Value, Viewer};
use serde::Deserialize;
use std::collections::BTreeMap;
use trace7_heist::{Dossier, Ice, Payload, opponent::Plan, setup::Central};
use trace7_rules::PrintId;

#[derive(Deserialize)]
struct Report {
    #[serde(default)]
    scouts: BTreeMap<Central, Option<PrintId>>,
    scouted: Vec<Central>,
    plan: Option<Plan>,
    ice: Option<Ice>,
    payload: Option<Payload>,
}

impl Report {
    fn knows(&self, lane: Central) -> bool {
        match lane {
            Central::Hq => self.plan.is_some(),
            Central::Rd => self.ice.is_some(),
        }
    }
}

pub(super) fn opening(header: &mut Value, history: &MatchHistory) -> Check<()> {
    let read = |rev| {
        let view = history
            .position(rev)
            .and_then(|p| p.project(Viewer::Runner))
            .map_err(|_| "raid position")?;
        Report::deserialize(&view["heist"]).map_err(|_| "raid report")
    };
    restore(
        header,
        read(0)?,
        read(history.head().map_err(|_| "raid head")?.revision())?,
    )
}

fn restore(header: &mut Value, mut first: Report, last: Report) -> Check<()> {
    if !first.scouted.is_empty()
        || first.plan.is_some() && first.plan != last.plan
        || first.ice.is_some() && first.ice != last.ice
    {
        return Err("raid opening");
    }
    if header["dossier"]["plan"] != serde_json::json!(last.plan)
        || header["dossier"]["ice"] != serde_json::json!(last.ice)
    {
        return Err("raid dossier");
    }
    for lane in [Central::Hq, Central::Rd] {
        // A known empty central has a plan/class even if a null guard
        // was stripped. Repeated scouting must preserve earlier knowledge.
        let guard = last.scouts.get(&lane).copied().flatten();
        if (first.knows(lane) || last.scouted.contains(&lane)) != last.knows(lane)
            || !last.knows(lane) && last.scouts.contains_key(&lane)
            || !first.knows(lane) && first.scouts.contains_key(&lane)
            || header["scouts"][lane.name()] != serde_json::json!(guard)
        {
            return Err("raid scouting");
        }
        if first.knows(lane) && *first.scouts.entry(lane).or_insert(None) != guard {
            return Err("raid guard");
        }
    }
    header["scouts"] = serde_json::json!(first.scouts);
    header["dossier"] = serde_json::json!(Dossier {
        plan: first.plan,
        ice: first.ice
    });
    // Per-job bonuses and the list of seen ice start empty in HeistRules.
    // The campaign's cumulative list is never an input to a prep.
    if last.payload.is_some() {
        header["payload"] = Value::Null;
    }
    header["bonus"] = false.into();
    header["systemScored"] = false.into();
    header["intel"] = serde_json::json!([]);
    Ok(())
}

#[test]
fn repeated_scouting_keeps_known_empty_guards_but_drops_new_intel() {
    use serde_json::json;
    let mut header = json!({
        "dossier":{"plan":"rush","ice":"sentry"},
        "scouts":{"hq":null,"rd":"palisade"},
        "bonus":true, "intel":["palisade"]
    });
    let first = json!({"plan":"rush","scouted":[]});
    let mut last = json!({
        "scouts":{"hq":null,"rd":"palisade"},
        "plan":"rush", "ice":"sentry", "scouted":["hq"]
    });
    let replay = |header: &mut Value, last: &Value| {
        restore(
            header,
            Report::deserialize(&first).unwrap(),
            Report::deserialize(last).unwrap(),
        )
    };
    assert!(replay(&mut header, &last).is_err());
    last["scouted"] = json!(["rd", "hq"]);
    replay(&mut header, &last).unwrap();
    assert_eq!(header["scouts"], json!({"hq":null}));
    assert_eq!(header["dossier"], json!({"plan":"rush"}));
    assert_eq!(header["intel"], json!([]));
    assert_eq!(header["bonus"], false);
}
