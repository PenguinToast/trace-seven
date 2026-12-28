//! Allocate restricted memory before ordinary MU. A program's visible MU
//! charge is the difference between successive totals in rig order.
//! Replacements recalculate the allocation on the retained rig.
use super::{
    install::{max_memory, removable},
    modifiers,
};
use crate::{Game, Piece, Uid};
use std::collections::BTreeMap;
use trace7_cards::Modifier;

fn size(g: &Game, p: &Piece) -> i16 {
    size_in(g, p, g.rig.iter())
}

fn size_in<'a>(g: &'a Game, p: &Piece, rig: impl Iterator<Item = &'a Piece> + Clone) -> i16 {
    if super::program_hosts::host_rule_in(g, p, rig.clone())
        .is_some_and(|(_, host)| host.waive_memory)
    {
        return 0;
    }
    if modifiers(p)
        .iter()
        .any(|m| matches!(m, Modifier::MemoryWaivedAtLink(min) if super::link_in(g, rig.clone()) >= *min))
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

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Ledger {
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
    fn new(g: &Game) -> Self {
        Self::new_in(g, g.rig.iter())
    }

    fn new_in<'a>(g: &'a Game, rig: impl Iterator<Item = &'a Piece>) -> Self {
        let mut capacity = Self::provided(g, rig);
        if let Some(loss) = g.runner_state.memory_loss {
            capacity.virus = (capacity.virus - loss.virus).max(0);
            capacity.chess = (capacity.chess - loss.chess).max(0);
            capacity.utility = (capacity.utility - loss.utility).max(0);
        }
        capacity
    }

    fn provided<'a>(g: &'a Game, rig: impl Iterator<Item = &'a Piece>) -> Self {
        let mut result = Self::default();
        for bonus in super::active_in(g, rig).flat_map(modifiers).copied() {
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

    fn reserve(&mut self, p: &Piece, n: i16) -> i16 {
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
}

fn providers(g: &Game) -> impl Iterator<Item = &Piece> {
    g.runner_sources(g.runner.hand.len())
        .filter(|(p, changes)| {
            removable(p, &[])
                && (changes.memory != 0
                    || changes.link != 0
                    || modifiers(p).iter().any(|m| {
                        matches!(
                            m,
                            Modifier::VirusMemory(_)
                                | Modifier::CaissaMemory(_)
                                | Modifier::UtilityMemory(_)
                        )
                    }))
        })
        .map(|(p, _)| p)
}

/// The browser can subtract independent charges in any order. A removable
/// provider or a shared pool can change what *other* programs cost. In that
/// case use the ordinary replacement decisions, repricing after each pick.
pub(super) fn additive(g: &Game, incoming: &Piece) -> bool {
    if providers(g).next().is_some() {
        return false;
    }
    let initial = Ledger::new(g);
    if initial.capacity() == 0 {
        return true;
    }
    // With fixed capacity the cost of each program is bounded by its
    // charge alone and its charge after all preceding programs.
    let mut used = initial;
    g.rig
        .iter()
        .filter(|p| p.faceup)
        .chain(std::iter::once(incoming))
        .all(|p| {
            let n = size(g, p);
            let mut alone = initial;
            used.reserve(p, n) == alone.reserve(p, n)
        })
}

/// A program that grants slots can itself require an installed host.
/// Branch only on those providers, never on all removable programs.
/// A retained grant locks its entire host chain. Omitting the grant also
/// lets the Runner release its host, which can free more useful memory.
pub(super) fn with_providers(
    g: &Game,
    removed: &[Uid],
    candidate: Option<Uid>,
    fits: impl Fn(&[Uid], &[&Piece]) -> Option<Budget>,
) -> Option<Budget> {
    fn explore<'a>(
        g: &Game,
        remaining: &[&'a Piece],
        removed: &mut Vec<Uid>,
        locked: &mut Vec<&'a Piece>,
        fits: &impl Fn(&[Uid], &[&Piece]) -> Option<Budget>,
    ) -> Option<Budget> {
        // With every undecided provider available at no occupancy, this
        // is an upper bound on all remaining choices. Prune dead branches.
        let estimate = fits(removed, locked)?;
        let Some((&p, rest)) = remaining.split_first() else {
            return Some(estimate);
        };
        if super::program_hosts::leaving(g, p, removed, None) {
            return explore(g, rest, removed, locked, fits);
        }
        locked.push(p);
        let kept = explore(g, rest, removed, locked, fits);
        locked.pop();
        if kept.is_some_and(Budget::covered)
            || locked
                .iter()
                .any(|q| super::program_hosts::leaving(g, q, &[], Some(p.uid)))
        {
            return kept;
        }
        removed.push(p.uid);
        let dropped = explore(g, rest, removed, locked, fits);
        removed.pop();
        kept.into_iter()
            .chain(dropped)
            .min_by_key(Budget::shortfall)
    }
    if !g.rig.iter().any(|p| p.host.is_some()) {
        return fits(removed, &[]);
    }
    let conditional: Vec<_> = providers(g)
        .filter(|p| {
            p.host
                .is_some_and(|host| g.rig.iter().any(|q| q.uid == host && removable(q, &[])))
        })
        .filter(|p| !super::program_hosts::leaving(g, p, removed, candidate))
        .collect();
    if conditional.is_empty() {
        return fits(removed, &[]);
    }
    explore(
        g,
        &conditional,
        &mut removed.to_vec(),
        &mut Vec::new(),
        &fits,
    )
}

fn required(g: &Game, incoming: &Piece, providers: &[&Piece], id: Uid) -> bool {
    std::iter::once(incoming)
        .chain(providers.iter().copied())
        .any(|p| super::program_hosts::leaving(g, p, &[], Some(id)))
}

/// A departing program can supply memory as well as use it. Price both
/// against the same surviving rig, including programs lost with a host.
pub(super) fn retained<'a>(
    g: &'a Game,
    removed: &'a [Uid],
    candidate: Option<Uid>,
) -> impl Iterator<Item = &'a Piece> + Clone {
    g.rig
        .iter()
        .filter(move |p| !super::program_hosts::leaving(g, p, removed, candidate))
}

pub(super) fn cost_in<'a>(
    g: &'a Game,
    p: &Piece,
    rig: impl Iterator<Item = &'a Piece> + Clone,
) -> i16 {
    let mut ledger = Ledger::new_in(g, rig.clone());
    if ledger.capacity() == 0 {
        return size_in(g, p, rig);
    }
    for installed in rig
        .clone()
        .take_while(|q| q.uid != p.uid)
        .filter(|q| q.faceup)
    {
        ledger.reserve(installed, size_in(g, installed, rig.clone()));
    }
    ledger.reserve(p, size_in(g, p, rig))
}

/// Before a replacement selection is complete, only the incoming program
/// and the hosts it requires have a claim on memory. Other programs can
/// release their restricted slots, even when the rig is currently full.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Room {
    general: i16,
    pools: Ledger,
}

/// A discount contributes to the ordinary price, but only credits can
/// cover mandatory additional costs.
#[derive(Clone, Copy, Default)]
pub(super) struct Funding {
    pub discount: i32,
    pub credits: i32,
}

/// The lowest reachable shortfall must use credits and discounts from
/// one rig that leaves enough memory for the incoming program.
#[derive(Clone, Copy, Default)]
pub(super) struct Budget {
    pub required: i32,
    pub available: i32,
    pub minimum: i32,
}

impl Budget {
    fn after(self, payment: Funding) -> Self {
        Self {
            required: (self.required - payment.discount).max(self.minimum),
            available: self.available + payment.credits,
            ..self
        }
    }

    pub(super) fn covered(self) -> bool {
        self.required <= self.available
    }

    fn shortfall(&self) -> (i32, i32) {
        (self.required - self.available, self.required)
    }
}

impl Room {
    fn keep(mut self, p: &Piece, size: i16) -> Option<Self> {
        self.general -= self.pools.reserve(p, size);
        (self.general >= 0).then_some(self)
    }

    pub(super) fn for_install<'a>(
        g: &'a Game,
        rig: impl Iterator<Item = &'a Piece> + Clone,
        general: i16,
        incoming: &Piece,
        providers: &[&Piece],
    ) -> Option<Self> {
        let mut room = Self {
            general,
            pools: Ledger::new_in(g, rig.clone()),
        };
        if incoming.host.is_some() || !providers.is_empty() {
            for p in rig
                .clone()
                .filter(|p| required(g, incoming, providers, p.uid))
            {
                room = room.keep(p, size_in(g, p, rig.clone()))?;
            }
        }
        room.keep(incoming, size_in(g, incoming, rig))
    }

    /// For each achievable mix of remaining slots and installation price,
    /// keep the most credits. A hosted payer requires its host to stay.
    pub(super) fn budget<'a>(
        self,
        g: &'a Game,
        rig: impl Iterator<Item = &'a Piece> + Clone,
        incoming: &Piece,
        providers: &[&Piece],
        payers: &[(&Piece, Funding)],
        mut budget: Budget,
    ) -> Budget {
        struct Support<'a> {
            p: &'a Piece,
            size: i16,
            value: Funding,
        }
        type Balances = BTreeMap<(Room, i32), i32>;
        fn record(states: &mut Balances, room: Room, due: Budget) {
            let best = states.entry((room, due.required)).or_insert(due.available);
            *best = (*best).max(due.available);
        }
        fn include(
            node: &Support<'_>,
            tree: &[Support<'_>],
            states: &mut Balances,
            best: &mut Budget,
        ) -> bool {
            let mut kept = Balances::new();
            for (&(room, required), &available) in states.iter() {
                if let Some(after) = room.keep(node.p, node.size) {
                    let due = Budget {
                        required,
                        available,
                        ..*best
                    }
                    .after(node.value);
                    if due.shortfall() < best.shortfall() {
                        *best = due;
                        if best.covered() {
                            return true;
                        }
                    }
                    record(&mut kept, after, due);
                }
            }
            if kept.is_empty() {
                return false;
            }
            for child in tree.iter().filter(|s| s.p.host == Some(node.p.uid)) {
                if include(child, tree, &mut kept, best) {
                    return true;
                }
            }
            for ((room, required), available) in kept {
                record(
                    states,
                    room,
                    Budget {
                        required,
                        available,
                        ..*best
                    },
                );
            }
            false
        }

        if budget.covered() || payers.is_empty() {
            return budget;
        }
        let mut tree = Vec::new();
        for p in rig
            .clone()
            .filter(|p| p.faceup && p.id.card().kind == crate::Kind::Program)
        {
            let contribution = payers
                .iter()
                .find(|(q, _)| q.uid == p.uid)
                .map_or_else(Funding::default, |(_, v)| *v);
            let depends_on = |q: &Piece| super::program_hosts::leaving(g, q, &[], Some(p.uid));
            if required(g, incoming, providers, p.uid) {
                // Its memory was already reserved in for_install.
                budget = budget.after(contribution);
                if budget.covered() {
                    return budget;
                }
            } else if contribution.discount > 0
                || contribution.credits > 0
                || payers.iter().any(|(q, _)| depends_on(q))
            {
                tree.push(Support {
                    p,
                    size: size_in(g, p, rig.clone()),
                    value: contribution,
                });
            }
        }
        let mut states = Balances::new();
        record(&mut states, self, budget);
        for node in tree
            .iter()
            .filter(|s| !tree.iter().any(|t| s.p.host == Some(t.p.uid)))
        {
            if include(node, &tree, &mut states, &mut budget) {
                break;
            }
        }
        budget
    }
}

/// The incoming program consumes MU last. It cannot grant a bonus before
/// it is installed, even when that program is itself a memory provider.
pub(super) fn usage<'a>(
    g: &'a Game,
    rig: impl Iterator<Item = &'a Piece> + Clone,
    incoming: Option<&'a Piece>,
) -> i16 {
    let mut ledger = Ledger::new_in(g, rig.clone());
    let programs = rig.clone().filter(|p| p.faceup).chain(incoming);
    if ledger.capacity() == 0 {
        return programs.map(|p| size_in(g, p, rig.clone())).sum();
    }
    programs
        .map(|p| ledger.reserve(p, size_in(g, p, rig.clone())))
        .sum()
}

/// Until a replacement chooses a destination, the physical card and its
/// memory charge are both visible in the original rig.
pub fn visible(board: &crate::visibility::Board<'_>) -> (i16, i16) {
    visible_with_sources(board, |_, _| {})
}

pub fn visible_with_sources(
    board: &crate::visibility::Board<'_>,
    observe: impl FnMut(&Piece, i16),
) -> (i16, i16) {
    fn measure<'a>(
        g: &'a Game,
        rig: impl Iterator<Item = &'a Piece> + Clone,
        observe: impl FnMut(&Piece, i16),
    ) -> (i16, i16) {
        let used = usage(g, rig.clone(), None);
        (
            used,
            super::install::limit_in(g, g.runner.hand.len(), rig, observe),
        )
    }

    match board.staged_rig() {
        Some(rig) => measure(board.g, rig.iter().copied(), observe),
        None => measure(board.g, board.g.rig.iter(), observe),
    }
}

/// The surviving rig uses the same restricted-memory allocation before
/// the first debit and after every selected program has left play.
pub fn used_after_removing(g: &Game, removed: &[Uid]) -> i16 {
    usage(g, retained(g, removed, None), None)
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
        group.cap += ledger.reserve(p, n);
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

pub(super) fn ordinary_penalty<'a>(g: &'a Game, rig: impl Iterator<Item = &'a Piece>) -> i16 {
    let Some(loss) = g.runner_state.memory_loss else {
        return 0;
    };
    let provided = Ledger::provided(g, rig);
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
