//! Puzzles describe an existing board. Issue each physical card exactly
//! once in deterministic print order, then move it to its authored zone.
use super::{Objective, Target, one};
use crate::{Deck, Game, Kind, Phase, Piece, Player, PrintId, Result, Side};
use serde::Deserialize;
use std::collections::BTreeMap;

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
    abilities_used: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Seat {
    identity: Slot,
    credits: i16,
    #[serde(default)]
    tags: u8,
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
    counters: Counters,
    #[serde(default)]
    marks: BTreeMap<String, u32>,
    #[serde(default)]
    hosted: Vec<Slot>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct Counters {
    advancement: i16,
    credit: i16,
    power: i16,
    virus: i16,
    agenda: i16,
    #[serde(rename = "badPub")]
    bad_pub: i16,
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

    fn supported(&self, rig: bool) -> Result<()> {
        let Self::Copy(p) = self else {
            return Ok(());
        };
        if p.marks.iter().any(|(k, n)| k != "removed" || *n != 1)
            || (!p.hosted.is_empty() && (!rig || p.faceup == Some(false) || !p.marks.is_empty()))
        {
            return Err(UNSUPPORTED);
        }
        for child in &p.hosted {
            child.supported(false)?;
            if matches!(child, Self::Copy(c) if c.faceup==Some(false) || c.rezzed==Some(true) || !c.marks.is_empty())
            {
                return Err(UNSUPPORTED);
            }
        }
        Ok(())
    }

    /// Rig attachments are installed copies, distinct from cards a host
    /// privately stores. Only the former can enter the rig this way.
    fn place_rig(mut self, g: &mut Game, pool: &mut Vec<Piece>, serial: u32) -> Result<()> {
        let children = match &mut self {
            Self::Print(_) => Vec::new(),
            Self::Copy(p) => std::mem::take(&mut p.hosted),
        };
        let host = self.install(pool, serial)?;
        let parent = host.uid;
        let index = g.rig.len();
        g.rig.push(host);
        for child in children {
            let mut card = child.install(pool, serial)?;
            if !crate::runner::targets::can_attach(g, &card, &g.rig[index])
                || crate::runner::conflicts(g, &card).next().is_some()
            {
                return Err(UNSUPPORTED);
            }
            card.host = Some(parent);
            g.rig.push(card);
        }
        Ok(())
    }
    fn take(&self, pile: &mut Vec<Piece>, faceup: bool) -> Result<Piece> {
        self.supported(false)?;
        let index = pile
            .iter()
            .position(|p| p.id == self.id())
            .ok_or("Missing puzzle piece")?;
        let mut p = pile.remove(index);
        p.faceup = faceup;
        if let Self::Copy(details) = self {
            p.faceup = details.faceup.unwrap_or(faceup);
            let c = &details.counters;
            p.advancement = c.advancement;
            p.credits = c.credit;
            p.power = c.power;
            p.virus = c.virus;
            p.agenda = c.agenda;
            p.publicity = c.bad_pub;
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
        self.identity.supported(false)?;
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
        if !self.abilities_used.is_empty() || self.turns == 0 || self.target.count == 0 {
            return Err(UNSUPPORTED);
        }
        let table = self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice));
        for slot in table.clone() {
            slot.supported(false)?;
        }
        for slot in &self.rig {
            slot.supported(true)?;
        }
        let rig = self
            .rig
            .iter()
            .flat_map(|s| std::iter::once(s).chain(s.children()));
        let corp = self
            .corp
            .scored
            .iter()
            .chain(&self.runner.scored)
            .chain(table)
            .map(Slot::id);
        Ok([
            self.corp.inventory(corp),
            self.runner.inventory(rig.map(Slot::id)),
        ])
    }

    /// A player's new attempt uses today's menus even for an old solution.
    pub fn open(self) -> Result<Game> {
        self.place(crate::CURRENT_CARD_POOL)
    }

    /// Preserve the names available to the author. The recorded timing
    /// version is metadata only and cannot change current game rules.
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
        self.place(pool)
    }

    fn place(self, pool: u8) -> Result<Game> {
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
            approach: 0,
            target: self.target,
            progress: 0,
            last_turn: FIRST_TURN + u32::from(self.turns) - 1,
        });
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
        g.player_mut(g.active).clicks = self.clicks;
        for slot in self.rig {
            slot.place_rig(&mut g, &mut runner, solver_serial - 2)?;
        }
        for site in self.servers {
            g.ensure_server(&site.id)?;
            let server = g.server_mut(&site.id).ok_or("Unknown server")?;
            for slot in site.ice {
                server.ice.push(slot.install(&mut corp, solver_serial - 2)?);
            }
            for slot in site.root {
                server
                    .root
                    .push(slot.install(&mut corp, solver_serial - 2)?);
            }
        }
        g.refresh_runner_points()?;
        super::history::restore(&mut g, &self.flags)?;
        if !corp.is_empty() || !runner.is_empty() {
            return Err("Incomplete puzzle placement");
        }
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
