//! Allocate restricted memory before ordinary MU. A program's visible MU
//! charge is the difference between successive totals in rig order.
//! Replacements recalculate the allocation on the retained rig.
use super::{
    bonuses,
    install::{max_memory, removable},
    link, modifiers,
};
use crate::{Game, Piece, Uid};
use std::collections::BTreeMap;
use trace7_cards::Modifier;

fn size(g: &Game, p: &Piece) -> i16 {
    if super::program_hosts::rules(g, p).is_some_and(|host| host.waive_memory) {
        return 0;
    }
    if modifiers(p)
        .iter()
        .any(|m| matches!(m, Modifier::MemoryWaivedAtLink(min) if link(g) >= *min))
    {
        return 0;
    }
    requirement(p)
}

/// A program's own requirement also determines whether a host can hold it,
/// even if the host waives its contribution to the Runner's memory.
pub(super) fn requirement(p: &Piece) -> i16 {
    let mut memory = p.id.card().memory.unwrap_or_default();
    for modifier in modifiers(p) {
        if let Modifier::MemoryPerPower(n) = modifier {
            memory = memory.saturating_add(p.power.saturating_mul(*n));
        }
    }
    memory
}

#[derive(Clone, Copy, Default)]
pub(super) struct Ledger {
    virus: i16,
    chess: i16,
    utility: i16,
    flexible: i16,
}

#[derive(Clone, Copy)]
enum Pool {
    Ordinary,
    Virus,
    Chess,
    Utility,
}

fn category(p: &Piece) -> Pool {
    let print = p.id.card();
    if print.has_subtype("caissa") {
        Pool::Chess
    } else if print.has_subtype("virus") {
        Pool::Virus
    } else if print.has_subtype("icebreaker") {
        Pool::Ordinary
    } else {
        Pool::Utility
    }
}

impl Ledger {
    pub(super) fn new(g: &Game) -> Self {
        let mut capacity = Self::provided(g);
        if let Some(loss) = g.runner_state.memory_loss {
            capacity.virus = (capacity.virus - loss.virus).max(0);
            capacity.chess = (capacity.chess - loss.chess).max(0);
            capacity.utility = (capacity.utility - loss.utility).max(0);
        }
        capacity
    }

    fn provided(g: &Game) -> Self {
        let mut result = Self::default();
        for bonus in bonuses(g) {
            match bonus {
                Modifier::VirusMemory(n) => result.virus += n,
                Modifier::CaissaMemory(n) => result.chess += n,
                Modifier::UtilityMemory(n) => result.utility += n,
                _ => (),
            }
        }
        result
    }

    fn capacity(self) -> i16 {
        self.virus + self.chess + self.utility
    }

    // Reserve dedicated MU for icebreakers first. Non-breaker chess
    // programs can occupy either a chess or a utility slot.
    fn overflow(self) -> i16 {
        (-self.virus).max(0)
            + (-self.chess).max(0)
            + (-self.utility).max(0)
            + (self.flexible - self.chess.max(0) - self.utility.max(0)).max(0)
    }

    pub(super) fn allocate(&mut self, g: &Game, p: &Piece) -> i16 {
        let n = size(g, p);
        if n == 0 {
            return 0;
        }
        let before = self.overflow();
        match category(p) {
            Pool::Ordinary => return n,
            Pool::Virus => self.virus -= n,
            Pool::Utility => self.utility -= n,
            Pool::Chess
                if p.id.card().has_subtype("icebreaker") || p.id.card().has_subtype("virus") =>
            {
                self.chess -= n
            }
            Pool::Chess => self.flexible += n,
        }
        self.overflow() - before
    }

    pub(super) fn cost(mut self, g: &Game, p: &Piece) -> i16 {
        if self.capacity() == 0 {
            return size(g, p);
        }
        for installed in g
            .rig
            .iter()
            .take_while(|q| q.uid != p.uid)
            .filter(|q| q.faceup)
        {
            self.allocate(g, installed);
        }
        self.allocate(g, p)
    }

    pub(super) fn total(&mut self, g: &Game, removed: &[Uid]) -> i16 {
        let kept = g
            .rig
            .iter()
            .filter(|p| p.faceup && !super::program_hosts::leaving(g, p, removed, None));
        if self.capacity() == 0 {
            return kept.map(|p| size(g, p)).sum();
        }
        kept.map(|p| self.allocate(g, p)).sum()
    }
}

/// Text referring to *all* unused MU counts empty restricted slots.
pub fn unused_memory(g: &Game) -> i16 {
    let capacity = Ledger::new(g).capacity();
    max_memory(g) + capacity
        - g.rig
            .iter()
            .filter(|p| p.faceup)
            .map(|p| size(g, p))
            .sum::<i16>()
}

#[derive(Default)]
struct Group {
    cap: i16,
    required: i16,
    smallest: Option<i16>,
    available: Vec<i16>,
}

/// CR 10.3.1e. Keep the largest minimum contribution for each attainable
/// sum. Removing a card in a restricted pool can release at most the
/// ordinary MU occupied by that whole pool.
pub(super) fn valid_trash(g: &Game, selected: &[Uid], candidate: &Piece) -> bool {
    if !removable(candidate, selected) || size(g, candidate) == 0 {
        return false;
    }
    let mut groups: [Group; 4] = Default::default();
    let mut ledger = Ledger::new(g);
    for p in g.rig.iter().filter(|p| p.faceup) {
        let n = size(g, p);
        if n == 0 {
            continue;
        }
        let group = &mut groups[category(p) as usize];
        group.cap += ledger.allocate(g, p);
        if p.uid == candidate.uid || selected.contains(&p.uid) {
            group.required += n;
            group.smallest = Some(group.smallest.map_or(n, |prior| prior.min(n)));
        } else {
            group.available.push(n);
        }
    }
    let need = groups.iter().map(|g| g.cap).sum::<i16>() - max_memory(g);
    let mut totals = BTreeMap::from([(0, i16::MAX)]);
    for group in groups {
        if group.cap == 0 {
            if group.required > 0 {
                return false;
            }
            continue;
        }
        let mut subsets = BTreeMap::from([(group.required, group.smallest.unwrap_or(i16::MAX))]);
        for amount in group.available {
            for (n, least) in subsets.clone() {
                if n < group.cap && n < need {
                    let value = subsets.entry(n + amount).or_default();
                    *value = (*value).max(least.min(amount));
                }
            }
        }
        let mut next = BTreeMap::new();
        for (sum, least) in totals {
            for (&n, &min) in &subsets {
                let available = sum + n.min(group.cap);
                let contribution = least.min(min - (n - group.cap).max(0));
                if contribution > 0 && available - contribution < need {
                    let value = next.entry(available).or_insert(0i16);
                    *value = (*value).max(contribution);
                }
            }
        }
        totals = next;
    }
    totals.keys().any(|&n| n >= need)
}

/// Penalties are assigned to categories, never to the physical provider.
/// Losing a provider moves its share back to general MU immediately.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Penalty {
    total: i16,
    virus: i16,
    chess: i16,
    utility: i16,
}

pub(super) fn ordinary_penalty(g: &Game) -> i16 {
    let Some(loss) = g.runner_state.memory_loss else {
        return 0;
    };
    let provided = Ledger::provided(g);
    loss.total
        - loss.virus.min(provided.virus)
        - loss.chess.min(provided.chess)
        - loss.utility.min(provided.utility)
}

pub fn available_loss(g: &Game, n: u8) -> i16 {
    i16::from(n).min(max_memory(g) + Ledger::new(g).capacity())
}

pub fn utility_source(g: &Game) -> Option<crate::PrintId> {
    super::active(g)
        .find(|p| {
            modifiers(p)
                .iter()
                .any(|m| matches!(m, Modifier::UtilityMemory(_)))
        })
        .map(|p| p.id)
}

pub(crate) fn loss_options(g: &Game, n: u8, out: &mut Vec<crate::Action>) {
    use crate::corp_extra::orders::Choice;
    let pool = Ledger::new(g);
    let general = max_memory(g);
    let lost = i16::from(n).min(general + pool.capacity());
    for virus in 0..=pool.virus.min(lost) {
        for chess in 0..=pool.chess.min(lost - virus) {
            let remaining = lost - virus - chess;
            for utility in (remaining - general).max(0)..=pool.utility.min(remaining) {
                out.push(crate::Action::CorpChoice(Choice::Memory {
                    virus,
                    chess,
                    utility,
                }));
            }
        }
    }
}

pub(crate) fn reduce(g: &mut Game, n: u8, virus: i16, chess: i16, utility: i16) {
    let penalty = g
        .runner_state
        .memory_loss
        .get_or_insert_with(Penalty::default);
    penalty.total = penalty.total.saturating_add(i16::from(n));
    penalty.virus += virus;
    penalty.chess += chess;
    penalty.utility += utility;

    // The loss and any resulting program selections resolve together.
    // Waiting for the queue to drain would discard the operation and
    // run its completion triggers before the Runner has freed the MU.
    super::enforce_memory(g);
}
