//! A private look may be the only event in a move. Neither a public
//! observer nor the other seat should learn about it from a gap, a
//! placeholder, or a subsequent receipt. Number each audience separately
//! starting at the first private row. Persist only the seek cursors.
use super::super::{events::Audience, receipts::Anchors};
use super::{Events, ManualMatch, SIDES, Side, Value};
use serde::{Deserialize, Serialize};

pub(super) type Cursors = [Cursor; 2];
pub(in super::super) type Tracks = [Track; 2];

#[derive(Serialize, Deserialize)]
pub(super) struct Cursor {
    log: u64,
    events: u64,
    #[serde(default, skip_serializing_if = "Anchors::empty")]
    anchors: [Anchors; 2],
}

pub(in super::super) struct Track {
    cursor: super::super::receipts::Cursor,
    pub(super) history: [Value; 2],
    pub(super) masked: [Vec<usize>; 2],
    anchors: [Anchors; 2],
}

pub(super) fn cursors(tracks: &Tracks) -> Box<Cursors> {
    Box::new(tracks.each_ref().map(|track| Cursor {
        log: track.cursor.logs,
        events: track.cursor.events,
        anchors: track.anchors.clone(),
    }))
}

fn context(seat: &Value) -> Value {
    let mut view = serde_json::json!({});
    for field in [
        "cascades",
        "winner",
        "agendaWin",
        "flatline",
        "failedDraw",
        "archivesRevealed",
    ] {
        if let Some(value) = seat.get(field) {
            view[field] = value.clone();
        }
    }
    // Rebind all references in this audience's own history. An omitted
    // event must never inherit a link from a more privileged perspective.
    if let Some(fields) = view.get_mut("agendaWin").and_then(Value::as_object_mut) {
        fields.remove("at");
        fields.remove("event");
    }
    if let Some(fields) = view.get_mut("flatline").and_then(Value::as_object_mut) {
        fields.remove("source");
    }
    if let Some(rows) = view.get_mut("cascades").and_then(Value::as_array_mut) {
        for row in rows.iter_mut().filter_map(Value::as_object_mut) {
            row.remove("owner");
            row.remove("event");
        }
    }
    view
}

pub(super) fn project(
    game: &ManualMatch,
    mut facts: Events<'_>,
    actor: Side,
    kind: &str,
    seats: &[Value; 2],
    previous: Option<Box<Cursors>>,
) -> Box<Tracks> {
    // Apply the same audience filter to both streams before joining
    // knowledge. Only a permitted full replay may see private results.
    let mut initial = std::mem::take(&mut facts.anchors);
    Box::new([false, true].map(|full| {
        if let Some(cursors) = &previous {
            let cursor = &cursors[usize::from(full)];
            facts.log = [cursor.log; 2];
            facts.counts = [cursor.events; 2];
            facts.anchors.clone_from(&cursor.anchors);
        } else if full {
            facts.anchors = std::mem::take(&mut initial);
        } else {
            let shared = initial[0].common(&initial[1]);
            facts.anchors = [shared.clone(), shared];
        }
        facts.audience = if full {
            Audience::Omniscient
        } else {
            Audience::Public
        };
        let history = seats.each_ref().map(context);
        let masked = Default::default();
        let anchors = Default::default();
        let mut track = Track {
            cursor: Default::default(),
            history,
            masked,
            anchors,
        };
        for side in SIDES {
            let i = side as usize;
            let result = facts.project(game, side, actor, kind, &mut track.history[i]);
            if i == 0 {
                track.cursor = result.cursor;
            }
            track.masked[i] = result.masked;
            track.anchors[i] = result.anchors;
        }
        track
    }))
}

#[cfg(test)]
pub(in super::super) fn test_views(
    game: &ManualMatch,
    facts: Events<'_>,
    actor: Side,
    kind: &str,
    seats: &[Value; 2],
) -> [Value; 2] {
    test_tracks(game, facts, actor, kind, seats, None).0
}

/// Replay the prior observer cursors, including all still-live event links.
/// A private access can precede a payment by several saved decisions.
#[cfg(test)]
pub(in super::super) fn test_tracks(
    game: &ManualMatch,
    facts: Events<'_>,
    actor: Side,
    kind: &str,
    seats: &[Value; 2],
    previous: Option<&Tracks>,
) -> ([Value; 2], Box<Tracks>) {
    let tracks = project(game, facts, actor, kind, seats, previous.map(cursors));
    let views = ["public", "omni"].map(|name| {
        let track = &tracks[usize::from(name == "omni")];
        super::super::perspective::with_history(seats, &track.history, &track.masked, name).unwrap()
    });
    (views, tracks)
}
