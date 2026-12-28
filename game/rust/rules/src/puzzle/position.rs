//! Puzzles describe an existing board. Issue each physical card exactly
//! once in deterministic print order, then move it to its authored zone.
use super::{GrantPlayback, Objective, Target, one};
use crate::{Deck, Game, Kind, Phase, Piece, Player, PrintId, Result, Side};
use serde::Deserialize;
use std::collections::BTreeMap;

pub mod analysis;
mod attachments;
mod simulation;

const FIRST_TURN: u32 = 5;
pub(super) const UNSUPPORTED: &str = "This puzzle needs rules unavailable in this version.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Position {
    id: String,
    title: Option<String>,
    side: Side,
    active: Option<Side>,
    clicks: u8,
    solution_pool: Option<u8>,
    solution_version: Option<u8>,
    target: Target,
    #[serde(default = "one")]
    turns: u16,
    corp: Seat,
    runner: Seat,
    #[serde(default)]
    rig: Vec<Slot>,
    #[serde(default)]
    servers: Vec<Site>,
    #[serde(default)]
    flags: BTreeMap<String, u16>,
    #[serde(default)]
    abilities_used: Vec<super::history::AbilityUse>,
}

#[derive(Deserialize)]
struct Seat {
    identity: Slot,
    credits: i16,
    #[serde(default)]
    tags: u16,
    #[serde(default)]
    hand: Vec<Slot>,
    #[serde(default)]
    deck: Vec<Slot>,
    #[serde(default)]
    discard: Vec<Slot>,
    #[serde(default)]
    scored: Vec<Slot>,
    #[serde(default)]
    other: Vec<Slot>,
}

#[derive(Deserialize)]
struct Site {
    id: String,
    #[serde(default)]
    ice: Vec<Slot>,
    #[serde(default)]
    root: Vec<Slot>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Slot {
    Print(PrintId),
    Copy(Placement),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Placement {
    id: PrintId,
    rezzed: Option<bool>,
    faceup: Option<bool>,
    installed: Option<u32>,
    #[serde(default)]
    counters: Option<Counters>,
    #[serde(default)]
    marks: BTreeMap<String, u32>,
    #[serde(default)]
    hosted: Vec<Slot>,
}

/// Authored positions can specify a depleted counter explicitly. Numeric
/// estimates used in analysis have no evidence that a zero bank ever existed.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(from = "i16")]
struct Balance(Option<i16>);

impl From<i16> for Balance {
    fn from(value: i16) -> Self {
        Self(Some(value))
    }
}

impl Balance {
    fn estimate(value: i16) -> Self {
        Self((value != 0).then_some(value))
    }

    fn apply(self, amount: &mut i16, depleted: &mut bool) {
        *amount = self.0.unwrap_or_default();
        *depleted = self.0 == Some(0);
    }
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Counters {
    advancement: Balance,
    credit: Balance,
    power: Balance,
    virus: Balance,
    agenda: Balance,
    #[serde(rename = "badPub")]
    bad_pub: Balance,
}

impl Counters {
    fn apply(&self, p: &mut Piece) {
        self.advancement
            .apply(&mut p.advancement, &mut p.empty.advancement);
        self.credit.apply(&mut p.credits, &mut p.empty.credits);
        self.power.apply(&mut p.power, &mut p.empty.power);
        self.virus.apply(&mut p.virus, &mut p.empty.virus);
        self.agenda.apply(&mut p.agenda, &mut p.empty.agenda);
        self.bad_pub.apply(&mut p.publicity, &mut p.empty.publicity);
    }
}

impl Slot {
    fn children(&self) -> &[Slot] {
        match self {
            Self::Print(_) => &[],
            Self::Copy(p) => &p.hosted,
        }
    }

    fn id(&self) -> PrintId {
        match self {
            Self::Print(id) => *id,
            Self::Copy(p) => p.id,
        }
    }

    fn take(&self, pile: &mut Vec<Piece>, faceup: bool) -> Result<Piece> {
        if !self.children().is_empty() {
            return Err(UNSUPPORTED);
        }
        let index = pile
            .iter()
            .position(|p| p.id == self.id())
            .ok_or("Missing puzzle piece")?;
        let mut p = pile.remove(index);
        p.faceup = faceup;
        if let Self::Copy(details) = self {
            for (key, &stamp) in &details.marks {
                match key.as_str() {
                    "removed" if stamp == 1 => (),
                    "used" => p.used = Some(stamp),
                    _ => return Err(UNSUPPORTED),
                }
            }
            p.faceup = details.faceup.unwrap_or(faceup);
            if let Some(c) = &details.counters {
                c.apply(&mut p);
            }
        }
        Ok(p)
    }

    fn install(&self, pile: &mut Vec<Piece>, serial: u32) -> Result<Piece> {
        let mut p = self.take(pile, self.id().card().side == Side::Runner)?;
        p.installed = serial;
        p.rezzed = p.id.card().kind == Kind::Ice;
        if let Self::Copy(details) = self {
            p.installed = details.installed.unwrap_or(serial);
            p.rezzed = details.rezzed.unwrap_or(p.rezzed);
        }
        // A Runner card may have been installed facedown. Respect the
        // authored placement instead of applying a fresh install default.
        if p.id.card().side == Side::Corp {
            p.faceup = !p.rezzed && p.installs_faceup();
        }
        Ok(p)
    }
}

impl Seat {
    fn inventory(&self, extra: impl Iterator<Item = PrintId>) -> Deck {
        let copies = self
            .hand
            .iter()
            .chain(&self.deck)
            .chain(&self.discard)
            .chain(&self.other)
            .map(Slot::id)
            .chain(extra)
            .collect();
        Deck {
            identity: self.identity.id(),
            format: "puzzle".into(),
            copies,
        }
    }

    fn place(&self, player: &mut Player, pool: &mut Vec<Piece>) -> Result<()> {
        if !self.identity.children().is_empty() {
            return Err(UNSUPPORTED);
        }
        player.credits = self.credits;
        player.tags = self.tags;
        let mut pile = |cards: &[Slot], up| {
            cards
                .iter()
                .map(|slot| slot.take(pool, up))
                .collect::<Result<_>>()
        };
        player.hand = pile(&self.hand, false)?;
        player.deck = pile(&self.deck, false)?;
        player.discard = pile(&self.discard, true)?;
        Ok(())
    }
    fn score(&self, player: &mut Player, agendas: &mut Vec<Piece>) -> Result<()> {
        for slot in &self.scored {
            let p = slot.take(agendas, true)?;
            player.points += p
                .score_points(player.identity.id.card().side)
                .ok_or(UNSUPPORTED)?;
            player.scored.push(p);
        }
        Ok(())
    }
    fn removed(&self, player: &mut Player, pile: &mut Vec<Piece>) -> Result<()> {
        for slot in &self.other {
            player.removed.push(slot.take(pile, true)?);
        }
        Ok(())
    }
}

impl Position {
    pub fn decks(&self) -> Result<[Deck; 2]> {
        if self.turns == 0 || self.target.count == 0 {
            return Err(UNSUPPORTED);
        }
        let table = self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice));
        let mut decks = [
            self.corp.inventory(
                self.corp
                    .scored
                    .iter()
                    .chain(&self.runner.scored)
                    .map(Slot::id),
            ),
            self.runner.inventory(std::iter::empty()),
        ];
        for slot in table.chain(&self.rig) {
            slot.count(&mut decks, 0)?;
        }
        if decks.iter().map(|d| d.copies.len() + 1).sum::<usize>() > 200 {
            return Err(UNSUPPORTED);
        }
        Ok(decks)
    }

    /// A player's new attempt uses today's menus even for an old solution.
    pub fn open(self) -> Result<Game> {
        self.place(crate::CURRENT_CARD_POOL, GrantPlayback::LegacyAttempt)
    }

    /// Preserve the names and explicit priority passes available to the
    /// author. Eligibility and resolution always use today's rules.
    pub fn open_recording(self) -> Result<Game> {
        let pool = self
            .solution_pool
            .unwrap_or(trace7_catalog::LAST_UNVERSIONED_POOL);
        let timing = self.solution_version.unwrap_or(1);
        if !(1..=crate::CURRENT_CARD_POOL).contains(&pool)
            || !(1..=crate::CURRENT_TIMING).contains(&timing)
        {
            return Err(UNSUPPORTED);
        }
        self.place(pool, GrantPlayback::LegacyRecording)
    }

    fn place(self, pool: u8, legacy: GrantPlayback) -> Result<Game> {
        let mut g = Game::inventory(&format!("puzzle/{}", self.id), self.decks()?, 0)?;
        g.pool_version = pool;
        let solver_serial = 2 * FIRST_TURN - u32::from(self.side == Side::Corp);
        g.active = self.active.unwrap_or(self.side);
        g.side = g.active;
        g.serial = solver_serial - u32::from(g.active != self.side);
        g.turn = g.serial.div_ceil(2);
        g.phase = Phase::Response;
        g.objective = Some(Objective {
            solver: self.side,
            grant_playback: if self.solution_version.is_some_and(|version| version >= 13) {
                GrantPlayback::Current
            } else {
                legacy
            },
            approach: 0,
            target: self.target,
            progress: 0,
            last_turn: FIRST_TURN + u32::from(self.turns) - 1,
        });
        Board {
            corp: self.corp,
            runner: self.runner,
            rig: self.rig,
            servers: self.servers,
        }
        .place(&mut g, self.clicks, solver_serial - 2)?;
        super::history::restore(&mut g, &self.flags, &self.abilities_used)?;
        for side in [Side::Corp, Side::Runner] {
            if g.has_winning_score(side) {
                g.win(side, "points");
            }
        }
        if g.active != self.side || self.title.is_some() {
            g.begin_recording();
            g.start_rule(crate::Rule::Setup);
            if g.active != self.side {
                g.record_occurrence(crate::Occurrence::Turn {
                    side: g.active,
                    turn: g.turn,
                });
            }
            if let Some(title) = self.title {
                g.record_occurrence(crate::Occurrence::PuzzleTitle {
                    title,
                    community: self.id.starts_with("user-"),
                });
            }
        }
        Ok(g)
    }
}

/// Shared by authored puzzles and independent analysis positions. No card
/// can move to a second zone, and no registered copy can go missing.
struct Board {
    corp: Seat,
    runner: Seat,
    rig: Vec<Slot>,
    servers: Vec<Site>,
}

impl Board {
    fn place(self, g: &mut Game, clicks: u8, installed: u32) -> Result<()> {
        let mut corp = std::mem::take(&mut g.corp.deck);
        let mut runner = std::mem::take(&mut g.runner.deck);
        // The score piles on both sides come from the Corp. Follow the
        // original seat and zone order even for copies of the same print.
        self.corp.place(&mut g.corp, &mut corp)?;
        self.corp.score(&mut g.corp, &mut corp)?;
        self.corp.removed(&mut g.corp, &mut corp)?;
        self.runner.place(&mut g.runner, &mut runner)?;
        self.runner.score(&mut g.runner, &mut corp)?;
        self.runner.removed(&mut g.runner, &mut runner)?;
        g.player_mut(g.active).clicks = clicks;
        let mut layout = attachments::Layout::new(g, &mut corp, &mut runner, installed);
        layout.install(self.rig, self.servers)?;
        g.refresh_runner_points()?;
        if !corp.is_empty() || !runner.is_empty() {
            return Err("Incomplete board placement");
        }
        Ok(())
    }
}
