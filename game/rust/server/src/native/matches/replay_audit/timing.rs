//! Validate paid windows recorded by the historical checkpoint.
use super::super::{ARCHIVE, Result, SIDES, Side, Timing, timing::RestoredSeat};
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
