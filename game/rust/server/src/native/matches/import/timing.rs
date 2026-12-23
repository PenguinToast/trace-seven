//! Private controls in a TypeScript save. The engine image owns a recorded
//! stop. An off-turn change on the match applies only at the live head.
//! Neither one is permission to re-execute a previously signed response.
use super::super::{ARCHIVE, Match, Result, SIDES, Side, Timing, timing::RestoredSeat};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use trace7_archive::{Node, Position, resolution::Resolution};
use trace7_live::manual::priority::{Mode, Opening};

fn seat(value: Option<&Node>) -> Result<Side> {
    let name = value.and_then(Node::as_str).ok_or(ARCHIVE)?;
    SIDES
        .into_iter()
        .find(|side| side.name() == name)
        .ok_or_else(|| ARCHIVE.into())
}

// Only shared progress has to walk the saved instruction graph. Ordinary
// menus store their timing decision directly on the leaf.
fn progress<'a>(image: &'a Node, node: &'a Node) -> Result<&'a Node> {
    if node.get("$ref").is_none() {
        return Ok(node);
    }
    Resolution::load(image)
        .and_then(|resolution| resolution.resolve(node))
        .map_err(|_| ARCHIVE.into())
}

fn opening(selection: &Node, state: &Node, current: &RestoredSeat) -> Result<Option<Opening>> {
    let Some(pause) = selection.get("pause") else {
        // TS omits a pause reason outside a run. Preserve the menu that
        // was actually offered even if a hold has already been consumed.
        if selection.get("allPumps").and_then(Node::as_bool) != Some(true) {
            return Ok(None);
        }
        let mode = state
            .get("window")
            .and_then(Node::as_str)
            .and_then(|name| current.stops.get(name))
            .copied()
            .unwrap_or_default();
        return Ok(Some(match (current.manual, mode) {
            (true, _) | (_, Mode::Always) => Opening::Policy(Mode::Always),
            (_, Mode::Able) => Opening::Policy(Mode::Able),
            _ => Opening::Held,
        }));
    };
    Ok(match pause.get("reason").and_then(Node::as_str) {
        Some("held") => Some(Opening::Held),
        Some("always") => Some(Opening::Policy(Mode::Always)),
        Some("able") => Some(Opening::Policy(Mode::Able)),
        Some("ability" | "board") => None,
        _ => return Err(ARCHIVE.into()),
    })
}

fn controls(image: &Node) -> Result<[RestoredSeat; 2]> {
    let root = image.get("root").ok_or(ARCHIVE)?;
    let mut seats = SIDES.map(|_| RestoredSeat::default());
    for side in SIDES {
        let get = |key| {
            root.get(key)
                .and_then(|values| values.get(side.name()))
                .ok_or(ARCHIVE)
        };
        let flag = |key| get(key)?.as_bool().ok_or(ARCHIVE);
        let settings = &mut seats[side as usize];
        settings.manual = flag("manualWindows")?;
        settings.manual_funding = flag("manualFunding")?;
        settings.hold = flag("holds")?;
        settings.stops = serde_json::from_value(get("policies")?.to_json()).map_err(|_| ARCHIVE)?;
    }
    if let Some(review) = root.get("installs").ok_or(ARCHIVE)?.get("reviewPrograms") {
        seats[Side::Runner as usize].review_programs = review.as_bool().ok_or(ARCHIVE)?;
    }
    let resolution = image.get("resolution").ok_or(ARCHIVE)?;
    let question = resolution
        .get("choice")
        .and_then(|c| c.get("choose"))
        .and_then(Node::as_str)
        .ok_or(ARCHIVE)?;
    if matches!(question, "action" | "paid-ability") {
        let selection = resolution
            .get("selection")
            .map(|node| progress(image, node))
            .transpose()?;
        if question == "action" {
            // The responder has explicitly passed back. A preference change
            // on reconnect cannot reopen this opportunity.
            if selection
                .and_then(|node| node.get("priority"))
                .and_then(Node::as_str)
                == Some("last")
            {
                seats[seat(root.get("active"))?.other() as usize].closed = true;
            }
        } else {
            let selection = selection.ok_or(ARCHIVE)?;
            let state = progress(image, selection.get("state").ok_or(ARCHIVE)?)?;
            let owner = seat(state.get("side"))?;
            let current = &mut seats[owner as usize];
            current.opening = opening(selection, state, current)?;
        }
    }
    Ok(seats)
}

pub(super) fn read(position: &Position) -> Result<Timing> {
    Timing::restore(controls(position.engine().ok_or(ARCHIVE)?)?)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Changes {
    holding: Option<bool>,
    manual_funding: Option<bool>,
    manual_windows: Option<bool>,
    review_programs: Option<bool>,
    stops: Option<BTreeMap<String, Mode>>,
    prepared: Option<String>,
}

#[derive(Deserialize)]
struct Pending {
    side: Side,
    settings: Changes,
    #[serde(default)]
    forget: BTreeMap<Side, Vec<Side>>,
}

fn pending(image: &Node, saved: &Value) -> Result<Option<Timing>> {
    let root = image.get("root").ok_or(ARCHIVE)?;
    let mut holds = [false; 2];
    // Approaches are one-use Runner shortcuts. A stale signature must
    // never authorize either a pass or an automatic payment after cutover.
    if root.get("pendingApproach").is_some() {
        holds[Side::Runner as usize] = true;
    }
    for intent in ["prepared", "responseRequest"] {
        if let Some(request) = root.get(intent) {
            holds[seat(request.get("side"))? as usize] = true;
        }
    }
    let patch = saved
        .get("pendingTiming")
        .map(Pending::deserialize)
        .transpose()
        .map_err(|_| ARCHIVE)?;
    if patch.is_none() && !holds.contains(&true) {
        return Ok(None);
    }
    let mut seats = controls(image)?;
    if let Some(Pending {
        side,
        settings,
        forget,
    }) = patch
    {
        let i = side as usize;
        let current = &mut seats[i];
        if settings.holding.is_some() || settings.manual_windows.is_some() {
            holds[i] = false;
        }
        if let Some(key) = settings.prepared {
            holds[i] = key != "prepare/cancel";
        }
        if let Some(stops) = settings.stops {
            current.stops = stops;
        }
        current.hold = settings.holding.unwrap_or(current.hold);
        current.manual = settings.manual_windows.unwrap_or(current.manual);
        current.manual_funding = settings.manual_funding.unwrap_or(current.manual_funding);
        current.review_programs = settings.review_programs.unwrap_or(current.review_programs);
        for (seat, owners) in forget {
            if owners.len() > SIDES.len() || owners.windows(2).any(|p| p[0] == p[1]) {
                return Err(ARCHIVE.into());
            }
            seats[seat as usize].forget = owners;
        }
    }
    for (seat, hold) in seats.iter_mut().zip(holds) {
        seat.hold |= hold;
    }
    Timing::restore(seats).map(Some)
}

pub(super) fn decode(m: &mut Match, saved: &Value, position: &Position) -> Result<()> {
    m.pending_timing = pending(position.engine().ok_or(ARCHIVE)?, saved)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn example() -> Value {
        json!({
            "schema":2,"pieces":{},
            "root":{
                "active":"runner",
                "manualFunding":{"corp":true,"runner":false},
                "manualWindows":{"corp":false,"runner":false},
                "holds":{"corp":false,"runner":true},
                "policies":{"corp":{"payment":"smart"},"runner":{"movement":"able"}},
                "installs":{"reviewPrograms":true}
            },
            "resolution":{
                "choice":{"choose":"paid-ability"},
                "selection":{"state":{"side":"corp"},"pause":{"reason":"held"}}
            }
        })
    }

    #[test]
    fn opening_and_two_private_policies_survive_a_pending_change() {
        let image = serde_json::from_value(example()).unwrap();
        let prior = Timing::restore(controls(&image).unwrap()).unwrap();
        let patch = json!({"pendingTiming":{
            "side":"runner","settings":{"holding":false,"reviewPrograms":false,
                "stops":{"program-install":"always","encounter-ice":"pass"}},
            "forget":{"runner":["corp"],"corp":["runner"]}
        }});
        let next = pending(&image, &patch).unwrap().unwrap();
        let mut corp = json!({});
        next.expose(Side::Corp, &mut corp);
        assert_eq!(corp["holding"], false);
        assert_eq!(corp["manualFunding"], true);
        assert_eq!(corp["stops"], json!({"payment":"smart"}));
        assert!(corp.get("reviewPrograms").is_none());
        let mut runner = json!({});
        prior.expose(Side::Runner, &mut runner);
        assert_eq!(runner["holding"], true);
        assert_eq!(runner["stops"], json!({"movement":"able"}));
        assert_eq!(runner["reviewPrograms"], true);
        next.expose(Side::Runner, &mut runner);
        assert_eq!(runner["holding"], false);
        assert_eq!(runner["stops"], patch["pendingTiming"]["settings"]["stops"]);
        assert!(runner.get("reviewPrograms").is_none());
        let saved = json!(next);
        assert_eq!(saved[0]["opening"], json!(Opening::Held));
        assert_eq!(saved[0]["forget"], json!(["runner"]));
        assert_eq!(saved[1]["forget"], json!(["corp"]));
    }

    #[test]
    fn migration_preserves_a_pass_back_and_never_spends_a_signed_preparation() {
        let mut image = example();
        image["resolution"] = json!({"choice":{"choose":"action"},"selection":{"priority":"last"}});
        let image = serde_json::from_value(image).unwrap();
        let saved = json!({"pendingTiming":{"side":"corp","settings":{"prepared":"prepare/1.different-issuer"}}});
        let timing = pending(&image, &saved).unwrap().unwrap();
        assert!(!timing.can_request(Side::Corp));
        assert!(!timing.requested());
        let mut view = json!({"phase":"action","window":"response"});
        timing.expose(Side::Corp, &mut view);
        assert_eq!(view["holding"], true);
        assert!(view.get("window").is_none());
        let invalid =
            json!({"pendingTiming":{"side":"corp","settings":{"stops":{"payment":"pass"}}}});
        assert!(pending(&image, &invalid).is_err());
    }
}
