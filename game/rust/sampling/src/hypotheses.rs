//! Joint belief features. Labels and sampled assignments use the same slot
//! addresses. Only the label collector ever sees a completed real deal.
use crate::{
    features::{self, BoardRow, Context, Encoded},
    worlds::{Evidence, World, rival},
};
use std::collections::{BTreeMap, VecDeque};
use trace7_ai::List;
use trace7_rules::{
    Activity, Game, Occurrence, PrintId, Side,
    observation::{Observation, simulation::Deal},
};

mod journal;
#[cfg(test)]
mod tests;
pub use journal::Recent;

pub type Slot = [i32; 16];
const ICE: i32 = 1;
const ROOT: i32 = 2;
const HAND: i32 = 3;
const RD: i32 = 4;
const STACK: i32 = 5;

#[derive(Default)]
pub struct Ages {
    // The opaque handle stays here. Only elapsed turns enter a tensor.
    first: BTreeMap<(String, i32, String), u32>,
}
impl Ages {
    pub fn update(&mut self, v: &Observation) {
        let mut live = BTreeMap::new();
        for s in &v.servers {
            for (kind, pieces) in [(ICE, s.ice.as_slice()), (ROOT, s.root_slots())] {
                for f in pieces {
                    let key = (s.id.clone(), kind, f.uid.clone());
                    let turn = self.first.get(&key).copied().unwrap_or(v.turn);
                    live.insert(key, turn.min(v.turn));
                }
            }
        }
        self.first = live;
    }
}

#[derive(PartialEq, Debug)]
pub struct Description {
    pub state: [i32; 48],
    pub board: Vec<BoardRow>,
    pub slots: Vec<Slot>,
    seat: Side,
    servers: Vec<String>,
    hand_size: usize,
}

fn number(id: PrintId) -> i32 {
    id.index() as i32 + 1
}
fn index(i: i32) -> Option<usize> {
    usize::try_from(i.checked_sub(1)?).ok()
}

pub fn context(v: &Observation, lists: [&List; 2], e: &Evidence) -> Context {
    Context {
        lists: lists.map(|list| list.iter().map(|(&p, &n)| (p, n.into())).collect()),
        top: e.rd.clone(),
        hand: e.remembered_hand(v),
        roots: e.roots.clone(),
        ..Default::default()
    }
}

/// Encode and reserve remembered hand titles just once. An already visible
/// copy of a remembered title satisfies that guarantee on its own.
pub fn describe(
    v: &Observation,
    lists: [&List; 2],
    e: &Evidence,
    ages: &mut Ages,
    recent: &Recent,
) -> Result<Description, &'static str> {
    let encoded = features::encode(v, &context(v, lists, e))?;
    from_encoded(v, &encoded, e, ages, recent)
}
pub fn from_encoded(
    v: &Observation,
    encoded: &Encoded,
    e: &Evidence,
    ages: &mut Ages,
    recent: &Recent,
) -> Result<Description, &'static str> {
    if !e.valid(v) || recent.side() != v.side {
        return Err("Stale observations");
    }
    ages.update(v);
    let mut board = encoded.board.clone();
    let mut slots = Vec::new();
    for (i, row) in board.iter_mut().enumerate() {
        let kind = match row[1] {
            15 => ICE,
            16 => ROOT,
            _ => continue,
        };
        let site = index(row[2])
            .and_then(|i| v.servers.get(i))
            .ok_or("Unknown server")?;
        let cards = if kind == ICE {
            site.ice.as_slice()
        } else {
            site.root_slots()
        };
        let f = index(row[3])
            .and_then(|i| cards.get(i))
            .ok_or("Unknown installation")?;
        let key = (site.id.clone(), kind, f.uid.clone());
        row[17] = v
            .turn
            .saturating_sub(*ages.first.get(&key).ok_or("Unknown age")?) as i32;
        if row[0] != 0 {
            continue;
        }
        let server = index(row[21])
            .and_then(|i| encoded.board.get(i))
            .filter(|s| s[1] == 14 && s[2] == row[2])
            .ok_or("Unlinked server")?;
        slots.push([
            kind,
            i as i32 + 1,
            row[21],
            row[2],
            row[3],
            row[17],
            row[7],
            row[31],
            server[13],
            server[5],
            server[8],
            server[4],
            server[17],
            server[16],
            0,
            0,
        ]);
    }
    let other = rival(v);
    let size = other.hand_size;
    let known = other.visible_hand.len() + e.remembered_hand(v).len();
    if known > size {
        return Err("Too many known cards");
    }
    let mut pile = |kind, known, size| {
        let mut row = [0; 16];
        row[0] = kind;
        row[14] = known;
        row[15] = size;
        slots.push(row);
    };
    for _ in known..size {
        pile(HAND, known as i32, size as i32);
    }
    if v.corp.deck > 0 && e.rd.first().is_none_or(Option::is_none) {
        pile(RD, 0, v.corp.deck as i32);
    }
    if v.runner.deck > 0 && e.stack.is_empty() {
        pile(STACK, 0, v.runner.deck as i32);
    }
    for (i, &id) in e.stack.iter().enumerate() {
        let mut row = [0; 32];
        row[..5].copy_from_slice(&[number(id), 28, 0, i as i32 + 1, 1]);
        board.push(row);
    }
    recent.append(v, &mut board);
    Ok(Description {
        state: encoded.state,
        board,
        slots,
        seat: v.side,
        servers: v.servers.iter().map(|s| s.id.clone()).collect(),
        hand_size: size,
    })
}

// Typed lookups keep offline labels separate from policy features. Both
// implementations validate the address before returning even a known card.
trait Assignment {
    fn hand(&self, side: Side) -> Vec<PrintId>;
    fn deck(&self, side: Side, at: usize) -> Option<PrintId>;
    fn installed(&self, server: usize, name: &str, kind: i32, at: usize) -> Option<PrintId>;
}
impl Assignment for Deal {
    fn hand(&self, side: Side) -> Vec<PrintId> {
        self.hands[side as usize].clone()
    }
    fn deck(&self, side: Side, at: usize) -> Option<PrintId> {
        self.decks[side as usize].get(at).copied()
    }
    fn installed(&self, server: usize, name: &str, kind: i32, at: usize) -> Option<PrintId> {
        let s = self.servers.get(server).filter(|s| s.id == name)?;
        (if kind == ICE { &s.ice } else { &s.root })
            .get(at)
            .copied()
    }
}
impl Assignment for Game {
    fn hand(&self, side: Side) -> Vec<PrintId> {
        self.player(side).hand.iter().map(|p| p.id).collect()
    }
    fn deck(&self, side: Side, at: usize) -> Option<PrintId> {
        self.player(side).deck.get(at).map(|p| p.id)
    }
    fn installed(&self, server: usize, name: &str, kind: i32, at: usize) -> Option<PrintId> {
        let s = self.servers.get(server).filter(|s| s.id == name)?;
        let piece = if kind == ICE {
            s.ice.get(at)?
        } else {
            s.root_slots().nth(at)?
        };
        Some(piece.id)
    }
}
impl Description {
    fn assignment(&self, p: &impl Assignment) -> Option<Vec<i32>> {
        let rival = self.seat.other();
        let mut unknown = p.hand(rival).into_iter().map(number).collect::<Vec<_>>();
        if unknown.len() != self.hand_size {
            return None;
        }
        let installed = |site, zone, pos| {
            let i = index(site)?;
            p.installed(i, self.servers.get(i)?, zone, index(pos)?)
                .map(number)
        };
        for b in &self.board {
            if b[0] == 0 {
                continue;
            }
            let actual = match b[1] {
                20 => unknown
                    .iter()
                    .position(|&p| p == b[0])
                    .map(|i| unknown.remove(i)),
                z if z == 5 + rival as i32 => unknown
                    .iter()
                    .position(|&p| p == b[0])
                    .map(|i| unknown.remove(i)),
                19 | 28 => p
                    .deck(
                        if b[1] == 19 { Side::Corp } else { Side::Runner },
                        index(b[3])?,
                    )
                    .map(number),
                15 | 16 => installed(b[2], b[1] - 14, b[3]),
                _ => continue,
            };
            if actual != Some(b[0]) {
                return None;
            }
        }
        unknown.sort_unstable();
        let mut rest = unknown.into_iter();
        let labels = self
            .slots
            .iter()
            .map(|s| match s[0] {
                HAND => rest.next(),
                RD => p.deck(Side::Corp, 0).map(number),
                STACK => p.deck(Side::Runner, 0).map(number),
                ICE | ROOT => installed(s[3], s[0], s[4]),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        rest.next().is_none().then_some(labels)
    }
    pub fn hypothesis(&self, world: &World) -> Result<Vec<i32>, &'static str> {
        self.assignment(&world.deal)
            .ok_or("Sample contradicts the observed position")
    }
    /// Executor-only labels. Withhold these until the real deal is over.
    pub fn truth(&self, game: &Game) -> Option<Vec<i32>> {
        self.assignment(game)
    }
}
