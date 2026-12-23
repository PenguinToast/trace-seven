//! Seat-local tensors. Handles are used only for joins within one observation.
//! The training vocabulary is alphabetical over the pinned catalog. There are
//! no words, signed keys, opaque card IDs or opponent deck orders in the model.
use crate::selection::selections;
use std::collections::BTreeMap;
use trace7_catalog::{PrintId, Side};
use trace7_rules::observation::{Card, Consequence, Observation, Offer};

mod board;
mod codes;
use board::Board;
use codes::{kind, phase};

pub type ActionRow = [i32; 36];
pub type BoardRow = [i32; 32];

#[derive(Debug, PartialEq)]
pub struct Encoded {
    pub state: [i32; 48],
    pub board: Vec<BoardRow>,
    pub actions: Vec<ActionRow>,
}

/// Populate only authorized registrations (own list and public opponents)
/// and observations made by this seat, on this branch, before selecting.
#[derive(Default)]
pub struct Context {
    pub lists: [BTreeMap<PrintId, usize>; 2],
    pub roots: BTreeMap<String, PrintId>,
    pub previous: Option<ActionRow>,
    pub top: Vec<Option<PrintId>>,
    pub hand: Vec<PrintId>,
}

fn print(id: Option<PrintId>) -> i32 {
    id.map_or(0, |p| p.index() as i32 + 1)
}

pub fn encode(seat: &Observation, ctx: &Context) -> Result<Encoded, &'static str> {
    seat.offers
        .first()
        .ok_or("expected an acting seat with legal moves")?;
    let board = Board::build(seat, ctx);
    let c = &seat.corp;
    let r = &seat.runner;
    let run = seat.run.as_ref();
    let trace = seat.trace.as_ref();
    let central = |name: &str| seat.central_runs.iter().any(|s| s == name) as i32;
    let state = [
        (seat.side == Side::Runner) as i32,
        (seat.active == Side::Runner) as i32,
        seat.turn as i32,
        phase(seat.phase),
        phase(seat.window.unwrap_or_default()),
        c.credits as i32,
        c.clicks as i32,
        c.points as i32,
        (c.goal - c.points) as i32,
        c.deck as i32,
        c.hand_size as i32,
        c.limit as i32,
        c.bad_pub as i32,
        r.credits as i32,
        r.clicks as i32,
        r.points as i32,
        (r.goal - r.points) as i32,
        r.deck as i32,
        r.hand_size as i32,
        r.limit as i32,
        r.tags as i32,
        r.memory as i32,
        r.max_memory as i32,
        seat.servers.len() as i32,
        run.map_or(0, |x| phase(x.phase)),
        run.map_or(0, |x| board.site(&x.server)),
        run.map_or(0, |x| x.position as i32),
        run.map_or(0, |x| x.credits as i32),
        (!seat.central_runs.is_empty()) as i32,
        central("hq"),
        central("rd"),
        central("archives"),
        0,
        trace.map_or(0, |x| x.base as i32),
        trace.and_then(|x| x.corp).unwrap_or_default() as i32,
        trace.map_or(0, |x| x.link as i32),
        0,
        seat.psi.is_some() as i32,
        seat.access_index as i32,
        seat.access_total.unwrap_or_default() as i32,
        0,
        0,
        0,
        seat.ordering as i32,
        0,
        0,
        seat.offers.iter().any(|x| x.early_answer) as i32,
        0,
    ];
    let actions = seat
        .offers
        .iter()
        .map(|action| board.action(seat, action))
        .collect();
    Ok(Encoded {
        state,
        board: board.rows,
        actions,
    })
}

fn effect(a: &mut ActionRow, e: &Consequence) {
    a[21] = e.end.is_some() as i32;
    a[26] = e.damage.unwrap_or_default() as i32;
    a[27] = e.tag as i32;
    a[28] = e.credit_loss.unwrap_or_default() as i32;
    a[29] = e.trash as i32;
    a[30] = e.no_steal as i32;
}

/// Extra actions always follow the unmodified legal menu, in the same order
/// as selection::selections so a model answer has an exact executable plan.
pub fn encode_with_selections(seat: &Observation, ctx: &Context) -> Result<Encoded, &'static str> {
    let mut encoded = encode(seat, ctx)?;
    for choice in selections(seat) {
        let mut row = encoded.actions[choice.offer];
        row[5] = choice.cost.credits.into();
        row[6] = choice.cost.clicks as i32;
        row[8] = choice.rows.len() as i32;
        row[14] = choice.mode.into();
        row[32] = choice.cost.counter_boost.map_or(0, |(_, n)| n as i32);
        row[33] = choice.cost.break_counter.map_or(0, |(_, n)| n as i32);
        effect(&mut row, &choice.prevented);
        encoded.actions.push(row);
    }
    Ok(encoded)
}

#[cfg(test)]
mod tests;
