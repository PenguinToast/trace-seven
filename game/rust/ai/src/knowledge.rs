//! Opponent knowledge is a checkpoint of one seat's observations. A published
//! list supplies initial counts only; it never supplies a location or order.
use super::{
    ARCHITECT, Kind, List, Observation, Offer, Player, PrintId, Seen, Server, Visible, definition,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use trace7_rules::observation::{AccessKind, AccessOrigin, PickPurpose};
use trace7_rules::{
    Side,
    cards::{Access, Effect, Target},
    id,
    observation::HqChange,
};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Knowledge {
    side: Option<Side>,
    identity: Option<PrintId>,
    // Max simultaneous count, never a sum over repeated observations.
    shown: List,
    outside: List,
    // Handles track continuity of an installed slot, never a model input.
    first_seen: BTreeMap<String, u32>,
    // The age of an install says nothing about when it was advanced.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    advanced: BTreeMap<String, AdvancedRoot>,
    root_turn: Option<u32>,
    roots: BTreeMap<String, PrintId>,
    // Public evidence about the *kind* of an unrevealed root. It
    // says nothing about its title, rez price or access ability.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    upgrades: BTreeSet<String>,
    // A fresh handle is still unknown. Keep placement evidence apart
    // from the exact public titles and observed copy counts.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    misses: BTreeMap<String, Misses>,
    flood: Option<Flood>,
    // A successful run alone does not say whether the Corp saved an agenda.
    #[serde(skip_serializing_if = "Option::is_none")]
    withdrawal: Option<Withdrawal>,
    shown_cards: ShownCards,
    /// Public facedown slots. True means observed arriving from unseen R&D.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    archive_slots: BTreeMap<String, bool>,
    archive_size: usize,
    /// Public evidence of a return during this run, never its title.
    #[serde(skip_serializing_if = "Option::is_none")]
    archive_cover: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    archive_install: Option<Box<ArchiveInstall>>,
    // Final public balance observed on the Runner's turn, and the best
    // such opportunity the Corp has already had for each surviving root.
    #[serde(skip_serializing_if = "Option::is_none")]
    corp_balance: Option<i64>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    past_balance: BTreeMap<String, i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct AdvancedRoot {
    since: u32,
    advancement: i64,
    points_needed: i64,
}

impl AdvancedRoot {
    fn matches(&self, v: &Observation, p: &Seen) -> bool {
        !p.cannot_score
            && self.advancement == p.counters.advancement
            && self.points_needed == v.corp.goal - v.corp.points
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Misses {
    uid: String,
    turn: u32,
    count: u8,
    returns: bool,
}

impl Misses {
    fn recent(&self, turn: u32) -> u8 {
        let age = turn.saturating_sub(self.turn);
        self.count >> age.saturating_sub(1).min(3)
    }

    /// Shrink the model estimate toward the recent local frequency.
    /// One ordinary miss says little. A left asset that can return to
    /// HQ next turn is extra evidence, never proof of a reinstall.
    fn weight(&self, turn: u32) -> f64 {
        let repeats = self.recent(turn).saturating_sub(1);
        let returns = self.returns && turn.saturating_sub(self.turn) == 1;
        4. / (4. + f64::from(repeats) + if returns { 3. } else { 0. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Flood {
    turn: u32,
    points: i64,
    count: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Withdrawal {
    server: String,
    turn: u32,
    points: i64,
    deck: i64,
    cash: i64,
    repeated: bool,
}

impl Withdrawal {
    // The returned prize replaces a mandatory draw. A lower Runner balance
    // means the repeated threat is still draining the attacker.
    fn renewed(&self, v: &Observation, server: &str) -> bool {
        self.server == server
            && self.turn.checked_add(1) == Some(v.turn)
            && self.points == v.corp.points
            && self.deck == v.corp.deck
            && self.cash <= v.runner.credits
    }
}

fn rival(v: &Observation) -> &Player {
    if v.side.is_corp() { &v.runner } else { &v.corp }
}

fn remote(s: &Server) -> bool {
    !matches!(s.id.as_str(), "hq" | "rd" | "archives")
}

mod archives;
mod hq;
use archives::ArchiveInstall;
pub(crate) use hq::{DISCARD_ODDS, likelihood};
use trace7_rules::cards::deck_print;

#[derive(Default)]
struct Count<'a> {
    handles: BTreeSet<&'a str>,
    visible: List,
    outside: List,
}

impl<'a> Count<'a> {
    fn add(&mut self, card: &'a Seen, print: Option<PrintId>, side: Side, in_hand: bool) {
        if let Some(print) = print
            && print.card().side == side
            && self.handles.insert(&card.uid)
            && let Some(print) = deck_print(print)
        {
            *self.visible.entry(print).or_default() += 1;
            if !in_hand {
                *self.outside.entry(print).or_default() += 1;
            }
        }
    }
}

impl Knowledge {
    pub(super) fn observe(&mut self, v: &Observation, level: u8, listed: bool) {
        if self.side != Some(v.side) {
            *self = Self {
                side: Some(v.side),
                ..Self::default()
            };
        }
        let scouting = level == ARCHITECT && v.mission.is_none() && v.heist.is_none();
        self.identity = scouting.then_some(rival(v).identity).flatten();
        let prior = self.archive_install.take();
        if scouting && !v.side.is_corp() {
            if let Some((uid, id)) = prior.and_then(|e| e.after(v)) {
                self.roots.insert(uid, id);
            }
            self.archive_install = ArchiveInstall::before(v).map(Box::new);
        }
        if self.identity.is_some() {
            self.scout(v, listed);
        }
        if !v.side.is_corp() {
            self.observe_roots(v);
            if scouting {
                self.observe_slots(v, listed);
                if v.active == Side::Runner && v.phase == "action" {
                    self.observe_pressure(v);
                }
            } else {
                self.upgrades.clear();
            }
            if scouting && listed && v.active == Side::Runner {
                self.corp_balance = Some(v.corp.credits);
            }
        }
        if scouting && listed && !v.side.is_corp() {
            self.observe_archives(v);
        } else {
            self.archive_slots.clear();
            self.archive_size = 0;
            self.archive_cover = None;
        }
        if scouting && listed {
            if v.side.is_corp() {
                self.observe_flood(v);
            }
            self.shown_cards.observe(v);
        } else if scouting && v.side.is_corp() {
            // Ordering our own R&D is useful even when no opposing list
            // is supplied. Do not retain opponent hand evidence here.
            self.flood = None;
            self.shown_cards.observe(v);
            self.shown_cards.hand.clear();
        } else {
            self.flood = None;
            self.shown_cards = ShownCards::default();
        }
    }

    pub(super) fn remember(&mut self, v: &Observation, level: u8, selected: &Offer) {
        if level == ARCHITECT
            && v.side.is_corp()
            && selected.kind == trace7_rules::observation::OfferKind::Select
            && super::agenda(selected)
            && let Some(run) = &v.run
            && v.focus
                .as_ref()
                .and_then(crate::runner::access_trace::escape)
                .is_some()
        {
            self.withdrawal = Some(Withdrawal {
                server: run.server.clone(),
                turn: v.turn,
                points: v.corp.points,
                deck: v.corp.deck,
                cash: v.runner.credits,
                repeated: self
                    .withdrawal
                    .as_ref()
                    .is_some_and(|w| w.renewed(v, &run.server)),
            });
        }
        if level == ARCHITECT
            && !v.side.is_corp()
            && v.phase == "access"
            && let Some(p) = &v.focus
            && let Some(id) = p.id
            && let Some(s) = v
                .servers
                .iter()
                .find(|s| remote(s) && s.root_slots().len() == 1 && s.root_slots()[0].uid == p.uid)
        {
            if s.root_slots()[0].counters.advancement > 0 || id.card().kind == Kind::Agenda {
                self.misses.remove(&s.id);
            } else if self.misses.get(&s.id).is_none_or(|old| old.uid != p.uid) {
                let prior = self.misses.get(&s.id).map_or(0, |old| old.recent(v.turn));
                let returns = selected.access == Some(AccessKind::Leave)
                    && definition(id)
                        .and_then(crate::income::start_bonus)
                        .is_some_and(|b| b.returns);
                self.misses.insert(
                    s.id.clone(),
                    Misses {
                        uid: p.uid.clone(),
                        turn: v.turn,
                        count: (prior + 1).min(4),
                        returns,
                    },
                );
            }
        }
        if level == ARCHITECT && self.shown_cards.turn.is_some() {
            self.shown_cards.remember(v, selected);
        }
    }

    fn scout(&mut self, v: &Observation, listed: bool) {
        let mut counts = Count::default();
        let side = v.side.other();
        for p in &v.rig {
            counts.add(p, p.id, side, false);
        }
        for server in &v.servers {
            for p in &server.ice {
                counts.add(p, p.id, side, false);
            }
            for p in server.root_slots() {
                counts.add(p, self.root_print(p, listed), side, false);
            }
        }
        for slot in v.attachments() {
            let print = if slot.installed && slot.card.hosted_side == Some(Side::Corp) {
                self.root_print(slot.card, listed)
            } else {
                slot.card.id
            };
            counts.add(slot.card, print, side, false);
        }
        for player in [&v.corp, &v.runner] {
            for p in player
                .discard
                .iter()
                .chain(&player.scored)
                .chain(&player.other)
            {
                counts.add(p, p.id, side, false);
            }
        }
        for p in &rival(v).visible_hand {
            counts.add(p, p.id, side, true);
        }
        if v.phase == "access"
            && let Some(p) = &v.focus
        {
            let pile = matches!(
                v.access_origin,
                Some(AccessOrigin::Hand | AccessOrigin::Deck)
            );
            counts.add(p, p.id, side, pile);
        }
        if let Some(source) = v.run.as_ref().and_then(|r| r.source)
            && source.card().side == side
            && source.card().kind == Kind::Event
        {
            counts.visible.entry(source).or_insert(1);
        }
        self.outside = counts.outside;
        for (print, n) in counts.visible {
            let shown = self.shown.entry(print).or_default();
            *shown = n.max(*shown);
        }
    }

    /// The observation has no private discard sources. Infer only an
    /// uninterrupted transfer of unseen cards on the Runner's turn.
    /// HQ's public cursor also changes on hidden discards and swaps.
    fn observe_archives(&mut self, v: &Observation) {
        let pile = &v.corp.discard;
        let prior = &self.shown_cards;
        let lost = prior.deck_size - v.corp.deck;
        // Spending a click can give the Corp an optional return. A lost
        // click alone says nothing about whether the Corp accepted it.
        if v.run.is_none()
            || prior.turn != Some(v.turn)
            || prior.shuffles != v.corp_shuffles
            || prior.draws != v.corp_draws
        {
            self.archive_cover = None;
        } else if lost != 0 {
            self.archive_cover = (lost == -1
                && self.archive_size == pile.len() + 1
                && prior.hq_cursor == Some(v.hq_changes.count)
                && v.runner.passage.lost_click_in_run
                && v.corp
                    .active_identity
                    .is_some_and(crate::runs::returns_on_click_loss))
            .then_some(v.turn);
        }
        let old = self.archive_slots.len();
        self.archive_slots
            .retain(|uid, _| pile.iter().any(|p| &p.uid == uid && p.id.is_none()));
        let hidden = pile.iter().filter(|p| p.id.is_none()).count();
        let milled = lost > 0
            && old == self.archive_slots.len()
            && hidden.checked_sub(old) == Some(lost as usize)
            && pile.len().checked_sub(self.archive_size) == Some(lost as usize)
            && v.active == Side::Runner
            && prior.turn == Some(v.turn)
            && prior.hq_cursor == Some(v.hq_changes.count)
            && prior.draws == v.corp_draws
            && prior.shuffles == v.corp_shuffles
            && prior.top.iter().take(lost as usize).all(Option::is_none);
        for p in pile.iter().filter(|p| p.id.is_none()) {
            if !self.archive_slots.contains_key(&p.uid) {
                self.archive_slots.insert(p.uid.clone(), milled);
            }
        }
        self.archive_size = pile.len();
    }

    pub(super) fn unseen_mills(&self) -> usize {
        self.archive_slots.values().filter(|m| **m).count()
    }

    pub(super) fn covered_top(&self, turn: u32) -> bool {
        self.archive_cover == Some(turn)
    }

    fn observe_roots(&mut self, v: &Observation) {
        let roots = || v.servers.iter().flat_map(Server::root_contents);
        // An accessed copy stays in this turn's memory even if it leaves
        // play. Only the same public handle can use its remembered title.
        if self.root_turn.replace(v.turn) != Some(v.turn) {
            self.misses.retain(|_, old| old.recent(v.turn) > 0);
            self.roots.retain(|uid, _| roots().any(|p| p.uid == *uid));
            if let Some(bank) = self.corp_balance.take() {
                self.past_balance
                    .retain(|uid, _| roots().any(|p| p.uid == *uid));
                for p in roots() {
                    if self.first_seen(&p.uid).is_some_and(|turn| turn < v.turn) {
                        let past = self.past_balance.entry(p.uid.clone()).or_default();
                        *past = (*past).max(bank);
                    }
                }
            }
        }
        if v.phase == "action" {
            self.first_seen
                .retain(|uid, _| roots().any(|p| p.uid == *uid));
            for p in roots() {
                if !self.first_seen.contains_key(&p.uid) {
                    self.first_seen.insert(p.uid.clone(), v.turn);
                }
            }
        }
        if v.phase == "access"
            && v.access_origin == Some(AccessOrigin::Installed)
            && let Some(p) = &v.focus
            && let Some(print) = p.id
            && roots().any(|f| f.uid == p.uid)
        {
            self.roots.insert(p.uid.clone(), print);
        }
    }

    // Only a Runner turn followed by a later Runner turn can bracket a
    // Corp scoring opportunity. Multiple prompts in one turn count once.
    fn observe_pressure(&mut self, v: &Observation) {
        let roots = || {
            v.servers
                .iter()
                .filter(|s| remote(s))
                .flat_map(Server::root_contents)
        };
        self.advanced
            .retain(|uid, prior| roots().any(|p| p.uid == *uid && prior.matches(v, p)));
        for p in roots() {
            if !p.cannot_score && p.counters.advancement > 0 && !self.advanced.contains_key(&p.uid)
            {
                self.advanced.insert(
                    p.uid.clone(),
                    AdvancedRoot {
                        since: v.turn,
                        advancement: p.counters.advancement,
                        points_needed: v.corp.goal - v.corp.points,
                    },
                );
            }
        }
    }

    pub(super) fn unchanged_threat(&self, v: &Observation, p: &Seen) -> bool {
        self.advanced
            .get(&p.uid)
            .is_some_and(|prior| prior.since < v.turn && prior.matches(v, p))
    }

    /// Replacement::required admits just one independent asset or
    /// agenda per remote. Hosted cards are not members of this row.
    /// When its occupant leaves, an unchanged neighbor is still an
    /// upgrade. Another installation has a new public handle.
    fn observe_slots(&mut self, v: &Observation, listed: bool) {
        self.upgrades.retain(|uid| {
            v.servers
                .iter()
                .flat_map(|s| s.root_slots())
                .any(|p| &p.uid == uid && p.print().is_none())
        });
        for s in &v.servers {
            if remote(s) && (s.root_slots().len() < 2 || !self.occupied_slot(s, listed)) {
                continue;
            }
            for p in s.root_slots() {
                if self.root_print(p, listed).is_none() && !self.upgrades.contains(&p.uid) {
                    self.upgrades.insert(p.uid.clone());
                }
            }
        }
    }

    fn occupied_slot(&self, site: &Server, listed: bool) -> bool {
        site.root_slots()
            .iter()
            .filter_map(|p| self.root_print(p, listed))
            .any(|id| matches!(id.card().kind, Kind::Asset | Kind::Agenda))
    }

    fn unknown_prize(&self, p: &Seen, listed: bool) -> bool {
        self.root_print(p, listed).is_none() && !self.upgrades.contains(&p.uid)
    }

    fn observe_flood(&mut self, v: &Observation) {
        if self
            .flood
            .as_ref()
            .is_some_and(|f| f.points != v.corp.points || v.turn.saturating_sub(f.turn) > 1)
        {
            self.flood = None;
        }
        if v.active == Side::Corp
            && v.phase == "action"
            && !self.flood.as_ref().is_some_and(|f| f.turn == v.turn)
            && v.hand.iter().filter(|p| super::agenda(*p)).nth(1).is_some()
        {
            self.flood = Some(Flood {
                turn: v.turn,
                points: v.corp.points,
                count: self.flood_turns() + 1,
            });
        }
    }

    pub(super) fn repeated_withdrawal(&self, v: &Observation, server: &str) -> bool {
        self.withdrawal
            .as_ref()
            .is_some_and(|w| w.repeated && w.renewed(v, server))
    }

    pub(super) fn flood_turns(&self) -> u32 {
        self.flood.as_ref().map_or(0, |f| f.count)
    }

    #[cfg(test)]
    pub(super) fn observed_roots(&mut self) -> &mut BTreeMap<String, PrintId> {
        &mut self.roots
    }

    pub(super) fn known_root(&self, uid: &str) -> Option<PrintId> {
        self.roots.get(uid).copied()
    }

    fn root_print(&self, p: &Seen, listed: bool) -> Option<PrintId> {
        p.id.or(if listed { p.seen_id } else { None })
            .or_else(|| self.known_root(&p.uid))
    }

    pub(super) fn known_hq(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.shown_cards
            .hand
            .iter()
            .copied()
            .filter(|p| p.card().side == Side::Corp)
    }

    /// For a forecast only. The Corp chooses the returns. A title is
    /// still certain in HQ only to the extent that extra copies remain.
    pub(super) fn project_hq_returns(&mut self, count: usize) {
        self.shown_cards.top.clear();
        let mut seen = BTreeMap::new();
        self.shown_cards.hand.retain(|id| {
            let copies = seen.entry(*id).or_insert(0);
            *copies += 1;
            *copies > count
        });
    }

    /// Known copies available through the next mandatory draw if
    /// nothing changes the deck order or removes them first.
    pub(super) fn known_after_draw(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.known_hq().chain(self.top())
    }

    pub(super) fn depths(&self) -> &[Option<PrintId>] {
        &self.shown_cards.top
    }

    /// Known cards *within* the offered number of top positions.
    /// A gap consumes an access without erasing deeper information.
    pub(super) fn rd_sample(&self, width: usize) -> impl Iterator<Item = PrintId> + '_ {
        self.depths().iter().take(width).flatten().copied()
    }

    /// Copies that could still be in a hidden slot. Located cards
    /// cannot also explain a blind draw, installation or access.
    /// Reject a contradictory list when computing probabilities.
    pub(super) fn unlocated(&self, list: &List, id: PrintId) -> Option<usize> {
        let known = self
            .known_hq()
            .chain(self.rd_sample(usize::MAX))
            .filter(|&p| p == id)
            .count();
        usize::from(self.copies(Some(list), id)).checked_sub(known)
    }

    pub(super) fn upcoming_rd(&self, count: usize) -> &[Option<PrintId>] {
        let Some(access) = &self.shown_cards.access else {
            return &[];
        };
        let tail = self.depths().get(access.retained..).unwrap_or_default();
        &tail[..count.min(tail.len())]
    }

    pub(super) fn ordering_prefix(&self) -> &[PrintId] {
        &self.shown_cards.ordered
    }

    pub(super) fn prefix(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.shown_cards.top.iter().map_while(|p| *p)
    }

    pub(crate) fn declined_install(&self, turn: u32) -> bool {
        self.shown_cards.declined == Some(turn) && self.top().is_some()
    }
    pub(super) fn top(&self) -> Option<PrintId> {
        self.shown_cards.top.first().copied().flatten()
    }

    pub(super) fn held(&self, name: &str) -> bool {
        self.shown_cards.hand.iter().any(|p| p.name() == name)
    }

    fn influence(&self, print: PrintId) -> u32 {
        let card = print.card();
        if self
            .identity
            .is_some_and(|id| id.card().faction == card.faction)
        {
            0
        } else {
            u32::from(card.influence.unwrap_or(0))
        }
    }

    /// Distinct copies seen at once. This is a lower bound on exposure,
    /// never an assertion that any of them is still in a particular zone.
    pub(crate) fn seen_copies(&self, print: PrintId) -> u16 {
        self.shown.get(&print).copied().unwrap_or_default()
    }

    fn spent_influence(&self) -> u32 {
        self.shown
            .iter()
            .map(|(&print, &copies)| self.influence(print) * u32::from(copies))
            .sum()
    }

    // An over-budget observation can reflect discounts or an exception.
    // It cannot prove that no influence remains.
    fn remaining_influence(&self) -> Option<u32> {
        u32::from(self.identity?.card().limit?).checked_sub(self.spent_influence())
    }

    pub(super) fn copies(&self, list: Option<&List>, print: PrintId) -> u16 {
        let unavailable = self.outside.get(&print).copied().unwrap_or(0);
        if let Some(list) = list {
            return list
                .get(&print)
                .copied()
                .unwrap_or(0)
                .saturating_sub(unavailable);
        }
        let Some(identity) = self.identity.map(PrintId::card) else {
            return 0;
        };
        let card = print.card();
        if card.side != identity.side || deck_print(print) != Some(print) {
            return 0;
        }
        let base = identity.id.strip_prefix("reboot_").unwrap_or(&identity.id);
        let ampere = base == "ampere_cybernetics_for_anyone";
        let in_faction = |name: &str| {
            card.collaboration.as_ref().map_or_else(
                || !card.faction.starts_with("neutral_") && card.faction == name,
                |factions| factions.iter().any(|f| f == name),
            )
        };
        if (base == "custom_biotics_engineered_for_success" && in_faction("jinteki"))
            || (card.influence.is_none()
                && !in_faction(&identity.faction)
                && !(ampere && card.kind == Kind::Agenda))
        {
            return 0;
        }
        let mut cap = u16::from(card.copies);
        if ampere || base == "nova_initiumia_catalyst_impetus" {
            cap = cap.min(1);
        }
        if identity.id == "reboot_gandiva_therapeutics_tailored_security"
            && card.kind == Kind::Agenda
            && card.points == Some(2)
        {
            cap = cap.min(2);
        }
        let cost = self.influence(print);
        if cost > 0
            && let Some(left) = self.remaining_influence()
        {
            let seen = self.shown.get(&print).copied().unwrap_or(0);
            cap = cap.min(seen.saturating_add((left / cost) as u16));
        }
        cap.saturating_sub(unavailable)
    }

    pub(super) fn possible(&self, list: Option<&List>, name: &str) -> u16 {
        id(name).map_or(0, |print| self.copies(list, print))
    }

    pub(super) fn threat(&self, list: Option<&List>, name: &str, evidence: bool) -> bool {
        let Ok(print) = id(name) else {
            return false;
        };
        (list.is_some()
            || evidence
            || self.shown.contains_key(&print)
            || self
                .identity
                .is_some_and(|p| p.card().faction == print.card().faction))
            && self.copies(list, print) > 0
    }

    /// Keep a possible off-faction punishment separate from a known
    /// damage operation. It can motivate one precaution without adding
    /// four damage to every turn and breach forecast.
    pub(super) fn tag_finishers<'a>(
        &'a self,
        list: Option<&'a List>,
    ) -> impl Iterator<Item = PrintId> + 'a {
        self.tag_candidates(list, false)
    }

    pub(super) fn tag_candidates<'a>(
        &'a self,
        list: Option<&'a List>,
        precaution: bool,
    ) -> impl Iterator<Item = PrintId> + 'a {
        let likely = (list.is_none() && self.threat(None, "end_of_the_line", precaution))
            .then(|| id("end_of_the_line").ok())
            .flatten();
        list.unwrap_or(&self.shown)
            .keys()
            .copied()
            .chain(likely.filter(|id| !self.shown.contains_key(id)))
            .filter(move |&p| self.copies(list, p) > 0)
    }

    pub(super) fn tag_plan(&self, list: Option<&List>) -> bool {
        if !self.identity.is_some_and(|p| p.card().side == Side::Corp) {
            return false;
        }
        // Generic income with a conditional tag bonus is weak evidence.
        list.unwrap_or(&self.shown).keys().any(|p| {
            definition(*p).is_some_and(|d| {
                // Scored swaps depend on both current score areas.
                d.requires_tags() && !crate::corp::swaps_scores(d)
                    || d.tag_scaled_damage()
                    || d.tag_placement().is_some()
                    || d.agenda_recovery().is_some()
                    || d.play.iter().any(|e| matches!(e, Effect::Tag(2..)))
            }) && (list.is_none() || self.copies(list, *p) > 0)
        })
    }

    pub(super) fn grip_chance(&self, v: &Observation, list: Option<&List>, name: &str) -> f64 {
        let hand = v.runner.hand_size;
        let pile = hand + v.runner.deck as usize;
        let mut miss = 1.;
        let copies = usize::from(self.possible(list, name)).min(pile);
        for i in 0..copies {
            miss *= (1. - hand as f64 / (pile - i) as f64).max(0.);
        }
        1. - miss
    }

    pub(super) fn expected_extra_accesses(
        &self,
        v: &Observation,
        list: Option<&List>,
        server: &str,
    ) -> f64 {
        if v.side != Side::Corp || v.runner.hand_size == 0 {
            return 0.;
        }
        let mut extra: f64 = 0.;
        for &print in list.unwrap_or(&self.shown).keys() {
            if print.card().kind != Kind::Event {
                continue;
            }
            let Some(d) = definition(print) else {
                continue;
            };
            let Some(n) = d.play_runs().next().and_then(|step| {
                let run = step.run;
                if let Access::Extra(n) = run.extra_access
                    && match run.target {
                        Target::Hq => server == "hq",
                        Target::Rd => server == "rd",
                        Target::HqOrRd => list.is_some() && matches!(server, "hq" | "rd"),
                        _ => false,
                    }
                {
                    Some(n)
                } else {
                    None
                }
            }) else {
                continue;
            };
            let Some(event) = v.opening_event(print, None) else {
                continue;
            };
            if event.debit.pool > v.runner.credits {
                continue;
            }
            let chance = if self.held(print.name()) {
                1.
            } else {
                self.grip_chance(v, list, print.name())
            };
            extra = extra.max(f64::from(n) * chance);
        }
        extra
    }
}

#[derive(Default, Debug, PartialEq)]
pub(super) struct Remote {
    #[cfg(test)]
    pub features: [f64; 24],
    pub modeled: f64,
    pub estimate: f64,
    pub agendas: usize,
    pub assets: usize,
    pub upgrades: usize,
    pub traps: usize,
    pub advanceable_alternatives: usize,
    pub winning_flood: usize,
}

// The bias is the final element of each row. Keep the feature order and
// floating-point accumulation order identical to the reference policy.
pub struct Model<const N: usize, const H: usize = 16> {
    pub bias: f64,
    pub hidden: [[f64; N]; H],
    pub out: [f64; H],
}
include!(concat!(env!("OUT_DIR"), "/belief.rs"));

impl<const N: usize, const H: usize> Model<N, H> {
    pub fn probability(&self, x: &[f64]) -> f64 {
        assert_eq!(x.len() + 1, N);
        let mut logit = self.bias;
        for (w, weight) in self.hidden.iter().zip(self.out) {
            let z = w.iter().zip(x).fold(w[N - 1], |z, (a, b)| z + a * b);
            logit += weight * z.max(0.);
        }
        1. / (1. + (-logit).exp())
    }
}

fn scale(x: f64, d: f64) -> f64 {
    (x / d).min(1.)
}

/// Inputs shared by the live belief model and the offline expert. Each
/// model supplies the observations available at its own decision boundary.
fn remote_inputs(
    v: &Observation,
    s: &Server,
    root: impl Fn(&Seen) -> Option<PrintId>,
    age: impl Fn(&Seen) -> u32,
    eligible: impl Fn(&Seen) -> bool,
) -> Option<([f64; 18], usize, i64)> {
    let mut unknown = 0usize;
    let mut recent = u32::MAX;
    let mut advancement = 0;
    for p in s.root_slots() {
        if eligible(p) {
            unknown += 1;
            recent = recent.min(age(p));
            advancement = advancement.max(p.counters.advancement);
        }
    }
    if unknown == 0 {
        return None;
    }
    let mut new = 0;
    let mut open = 0;
    let mut total = 0;
    let mut most = 0;
    let mut assets = 0;
    let mut traps = 0;
    let mut observe = |print: PrintId| {
        assets += usize::from(print.card().kind == Kind::Asset);
        traps += usize::from(print.card().has_subtype("ambush"));
    };
    for p in &v.corp.discard {
        if let Some(print) = p.id {
            observe(print);
        }
    }
    for t in v.servers.iter().filter(|t| remote(t)) {
        most = most.max(t.ice.len());
        total += t.root_slots().len();
        let mut hidden = false;
        for p in t.root_slots() {
            if let Some(print) = root(p) {
                observe(print);
            } else {
                hidden = true;
                new += usize::from(age(p) == 0);
            }
        }
        open += usize::from(t.ice.is_empty() && hidden);
    }
    let features = [
        scale(s.ice.len() as f64, 3.),
        scale(s.ice.iter().filter(|p| p.rezzed).count() as f64, 2.),
        scale((unknown - 1) as f64, 2.),
        scale((s.root_slots().len() - unknown) as f64, 2.),
        scale(advancement as f64, 3.),
        scale(f64::from(recent), 4.),
        f64::from(recent == 0),
        scale(new as f64, 3.),
        scale(open as f64, 5.),
        scale(total as f64, 8.),
        scale(assets as f64, 5.),
        scale(traps as f64, 2.),
        scale(v.corp.credits as f64, 12.),
        scale(v.corp.hand_size as f64, 6.),
        scale(v.corp.points as f64, v.corp.goal.max(1) as f64),
        scale(v.runner.points as f64, v.runner.goal.max(1) as f64),
        scale(f64::from(v.turn), 12.),
        scale(most.saturating_sub(s.ice.len()) as f64, 3.),
    ];
    Some((features, unknown, advancement))
}

pub fn remote_features(
    v: &Observation,
    s: &Server,
    since: impl Fn(&str) -> Option<u32>,
) -> Option<[f64; 18]> {
    if v.side != Side::Runner || !remote(s) {
        return None;
    }
    remote_inputs(
        v,
        s,
        |p| p.id,
        |p| v.turn.saturating_sub(since(&p.uid).unwrap_or(v.turn)),
        |p| p.id.is_none(),
    )
    .map(|r| r.0)
}

impl Knowledge {
    fn flood_advancement(&self, v: &Observation, s: &Server, list: &List) -> usize {
        let possible = |name| self.possible(Some(list), name) > 0;
        if s.ice.is_empty() || !possible("flood_the_market") {
            return 0;
        }
        let defended = v
            .servers
            .iter()
            .filter(|t| remote(t) && !t.root_slots().is_empty() && !t.ice.is_empty())
            .count();
        if defended < 2 {
            return 0;
        }
        let boost = possible("nanomanagement")
            || possible("seamless_launch")
            || v.servers.iter().any(|t| {
                t.id != s.id
                    && remote(t)
                    && t.root_contents().any(|p| {
                        if let Some(print) = self.root_print(p, true) {
                            print.name() == "synchrocyclotron" && !p.suppressed
                        } else {
                            possible("synchrocyclotron")
                        }
                    })
            });
        defended + 1 + usize::from(boost)
    }

    pub(super) fn first_seen(&self, uid: &str) -> Option<u32> {
        self.first_seen.get(uid).copied()
    }

    pub(super) fn past_balance(&self, uid: &str) -> Option<i64> {
        self.past_balance.get(uid).copied()
    }

    pub(super) fn remote(&self, v: &Observation, s: &Server, list: Option<&List>) -> Remote {
        self.remote_estimate(v, s, list, None, v.runner.credits)
    }

    /// Reassess just the copies whose earlier scoring opportunity was
    /// underfunded. Their public handles still refer to the same installs.
    pub(super) fn remote_estimate(
        &self,
        v: &Observation,
        s: &Server,
        list: Option<&List>,
        refresh: Option<i64>,
        runner_credits: i64,
    ) -> Remote {
        let mut result = Remote::default();
        let root = |p: &Seen| self.root_print(p, list.is_some());
        let age = |p: &Seen| {
            if refresh.is_some()
                && self.past_balance(&p.uid) == refresh
                && s.root_contents().any(|f| f.uid == p.uid)
            {
                return 0;
            }
            v.turn
                .saturating_sub(*self.first_seen.get(&p.uid).unwrap_or(&v.turn))
        };
        let Some((features, unknown, advancement)) =
            remote_inputs(v, s, root, age, |p| self.unknown_prize(p, list.is_some()))
        else {
            if s.root_contents()
                .filter_map(root)
                .any(|p| p.card().kind == Kind::Agenda)
            {
                result.estimate = 1.;
                result.modeled = 1.;
            }
            return result;
        };
        let recent = if s.root_slots().len() == 1 && unknown == 1 && advancement == 0 {
            self.misses
                .get(&s.id)
                .filter(|m| m.uid != s.root_slots()[0].uid)
                .map_or(1., |m| m.weight(v.turn))
        } else {
            1.
        };
        let mut x = [0.; 24];
        x[..18].copy_from_slice(&features);
        let Some(list) = list else {
            #[cfg(test)]
            {
                result.features = x;
            }
            result.modeled = CLOSED.probability(&x[..18]);
            result.estimate = result.modeled * recent;
            return result;
        };

        let lone = remote(s) && s.root_slots().len() == 1;
        let advances = if lone && advancement == 0 {
            self.flood_advancement(v, s, list)
        } else {
            0
        };
        for &print in list.keys() {
            let n = usize::from(self.copies(Some(list), print));
            if n == 0 {
                continue;
            }
            let card = print.card();
            match card.kind {
                Kind::Agenda => {
                    result.agendas += n;
                    if advances > 0
                        && card
                            .advancement
                            .is_some_and(|need| need as usize <= advances)
                        && i64::from(card.points.unwrap_or(0)) >= v.corp.goal - v.corp.points
                    {
                        result.winning_flood += n;
                    }
                }
                Kind::Asset | Kind::Upgrade => {
                    if card.kind == Kind::Asset {
                        result.assets += n;
                    } else {
                        result.upgrades += n;
                    }
                    if definition(print).is_some_and(|d| d.advanceable) {
                        result.advanceable_alternatives += n;
                    }
                }
                _ => {}
            }
            if card.has_subtype("ambush") {
                result.traps += n;
            }
        }
        let roots = (result.agendas + result.assets + result.upgrades).max(1) as f64;
        x[18..].copy_from_slice(&[
            result.agendas as f64 / roots,
            result.assets as f64 / roots,
            result.upgrades as f64 / roots,
            result.traps as f64 / roots,
            scale(result.agendas as f64, 12.),
            scale(runner_credits as f64, 12.),
        ]);
        #[cfg(test)]
        {
            result.features = x;
        }
        result.modeled = LISTED.probability(&x);
        result.estimate = if remote(s)
            && result.agendas > 0
            && result.assets == 0
            && result.upgrades == 0
            && unknown == 1
            && s.root_slots()
                .iter()
                .filter_map(root)
                .all(|p| p.card().kind == Kind::Upgrade)
        {
            1.
        } else if lone && advancement > 0 && result.advanceable_alternatives > 0 {
            result.modeled.min(
                result.agendas as f64 / (result.agendas + result.advanceable_alternatives) as f64,
            )
        } else {
            (result.modeled * recent).max(result.winning_flood as f64 / roots)
        };
        result
    }
}

// Retain only a short ordered prefix. A gap means unknown, not a card looked
// up through a hidden handle. R&D access indices include installed upgrades,
// and a stolen or trashed card does not consume a retained position.
const LIMIT: usize = 8;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct ShownCards {
    turn: Option<u32>,
    #[serde(default)]
    shuffles: u64,
    #[serde(default)]
    draws: u64,
    #[serde(default)]
    hq_cursor: Option<u64>,
    #[serde(default)]
    leaving_hq: Option<PrintId>,
    hand: Vec<PrintId>,
    hand_size: usize,
    top: Vec<Option<PrintId>>,
    deck_size: i64,
    access: Option<AccessCursor>,
    pick: Option<usize>,
    ordered: Vec<PrintId>,
    #[serde(default)]
    declined: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct AccessCursor {
    index: usize,
    retained: usize,
}

/// A separate reader of the Runner's public observations for offline audits.
/// Never shares the acting policy's memory or accepts an authoritative deck.
#[derive(Default)]
pub struct RunnerKnowledge(ShownCards);

impl RunnerKnowledge {
    pub fn observe(&mut self, view: &Observation) {
        assert_eq!(view.side, Side::Runner);
        self.0.observe(view);
    }

    pub fn remember(&mut self, view: &Observation, selected: &Offer) {
        assert_eq!(view.side, Side::Runner);
        self.0.remember(view, selected);
    }

    pub fn top(&self) -> Option<PrintId> {
        self.0.top.first().copied().flatten()
    }

    pub fn known_top(&self) -> &[Option<PrintId>] {
        &self.0.top
    }

    pub fn access_retained(&self) -> usize {
        self.0.access.as_ref().map_or(0, |a| a.retained)
    }
}

impl ShownCards {
    fn hold(&mut self, print: PrintId, side: Side) {
        if print.card().side != side || self.hand.contains(&print) {
            return;
        }
        if self.hand.len() == LIMIT {
            self.hand.remove(0);
        }
        self.hand.push(print);
    }

    /// Transfer only an uninterrupted prefix of cards already seen in R&D.
    fn known_draws(&mut self, mut from: usize, through: u64) -> usize {
        let limit = through.saturating_sub(self.draws) as usize;
        while from < limit.min(self.top.len()) {
            if let Some(id) = self.top[from] {
                self.hold(id, Side::Corp);
            }
            from += 1;
        }
        from
    }

    /// There may be no Runner decisions during an entire Corp turn. A
    /// draw followed by an install can leave the same hand size while
    /// changing which titles the Runner can still account for.
    fn observe_hq(&mut self, v: &Observation, drew: bool) -> [Option<PrintId>; LIMIT] {
        let mut looked = [None; LIMIT];
        let changes = &v.hq_changes;
        let pending = changes
            .count
            .checked_sub(self.hq_cursor.unwrap_or_default())
            .and_then(|n| changes.recent.len().checked_sub(n as usize));
        self.hq_cursor = Some(changes.count);
        let Some(start) = pending else {
            self.hand.clear();
            self.leaving_hq = None;
            return looked;
        };
        let draws = v.corp_draws.saturating_sub(self.draws) as usize;
        let mut size = self.turn.map(|_| self.hand_size.saturating_add(draws));
        let mut known = 0;
        for &(at, change) in &changes.recent[start..] {
            if drew {
                known = self.known_draws(known, at);
            }
            match change {
                HqChange::RdLook {
                    id,
                    index,
                    size,
                    shuffles,
                } => {
                    let since = v.corp_draws.saturating_sub(at) as usize;
                    let index = usize::from(index);
                    if index >= LIMIT
                        || shuffles != v.corp_shuffles
                        || size.checked_sub(since) != Some(v.corp.deck as usize)
                    {
                        continue;
                    }
                    if let Some(offset) = index.checked_sub(since) {
                        looked[offset] = Some(id);
                    } else if self.turn.is_none() && v.side == Side::Runner {
                        // First decision after a public reveal, potentially
                        // after the Corp's whole turn. Apply later departures
                        // below in their actual order.
                        self.hold(id, Side::Corp);
                    } else if drew {
                        // This draw is still ahead of the observed event.
                        // Feed the print to the ordinary ordered HQ transfer.
                        let from = draws.saturating_sub(since) + index;
                        if from < LIMIT {
                            self.top.resize(self.top.len().max(from + 1), None);
                            self.top[from] = Some(id);
                        }
                    }
                }
                HqChange::Seen(id) => self.hold(id, Side::Corp),
                HqChange::Arrived(id) => {
                    size = size.map(|n| n + 1);
                    if let Some(id) = id {
                        self.hold(id, Side::Corp);
                    }
                }
                HqChange::Left(id) => {
                    size = size.map(|n| n.saturating_sub(1));
                    self.hand.retain(|&p| p != id);
                    self.leaving_hq = None;
                }
                HqChange::HiddenIce => {
                    size = size.map(|n| n.saturating_sub(1));
                    self.hand.retain(|p| p.card().kind != Kind::Ice);
                }
                HqChange::Unknown => {
                    self.hand.clear();
                    self.leaving_hq = None;
                    size = None;
                }
            }
        }
        if drew {
            self.known_draws(known, v.corp_draws);
        }
        if size == Some(v.corp.hand_size + 1)
            && let Some(print) = self.leaving_hq.take()
        {
            self.hand.retain(|&p| p != print);
        } else if size.is_some_and(|n| n != v.corp.hand_size) {
            self.hand.clear();
        }
        looked
    }

    fn indexed(&mut self, v: &Observation, print: PrintId) {
        if v.run_bottom_access {
            return;
        }
        if !v.access_total.is_some_and(|total| total > 0) {
            // Single accesses have no ordinary breach index. Only our own
            // pending choice of a position supplies a trustworthy offset.
            if v.access_origin != Some(AccessOrigin::Deck)
                || v.access_index != 1
                || !matches!(self.access, Some(AccessCursor { index: 0, .. }))
            {
                return;
            }
        } else if v.access_index == 1 {
            self.access = Some(AccessCursor::default());
        }
        let Some(access) = &mut self.access else {
            return;
        };
        if access.index + 1 != v.access_index || access.retained >= LIMIT {
            return;
        }
        access.index = v.access_index;
        if v.access_origin != Some(AccessOrigin::Deck) {
            return;
        }
        let pos = access.retained;
        if self
            .top
            .get(pos)
            .copied()
            .flatten()
            .is_some_and(|prior| prior != print)
        {
            self.top.truncate(pos);
        }
        if pos >= self.top.len() {
            self.top.resize(pos + 1, None);
        }
        self.top[pos] = Some(print);
        access.retained += 1;
    }

    fn observe(&mut self, v: &Observation) {
        // Old memory may know a print without a position in the ordered
        // disclosure stream. Only trust evidence from the current observation
        // until a cursor has been established. A recorded zero is valid.
        if self.hq_cursor.is_none() && self.turn.is_some() {
            *self = Self::default();
        }
        let other = rival(v);
        let side = v.side.other();
        let new_turn = self.turn != Some(v.turn);
        let adjacent = self.turn.and_then(|turn| turn.checked_add(1)) == Some(v.turn);
        // A Runner may be asked to pass before the Corp's mandatory draw.
        // That window alone does not change the R&D order. Retain only
        // the already observed prefix, never an in-progress access.
        let before_draw = adjacent
            && v.side == Side::Runner
            && v.active == Side::Corp
            && v.window == Some("start-window")
            && self.draws == v.corp_draws
            && self.deck_size == v.corp.deck
            && self.shuffles == v.corp_shuffles
            && self.hq_cursor == Some(v.hq_changes.count);
        let draws = v.corp_draws.saturating_sub(self.draws);
        let drew = (!new_turn || adjacent)
            && draws > 0
            && self.shuffles == v.corp_shuffles
            && u64::try_from(self.deck_size - v.corp.deck) == Ok(draws);
        let looked = self.observe_hq(v, drew);
        if side == Side::Runner {
            // The Corp's private looks supply the ordered prefix only.
            // Public grip evidence below replaces any previous sightings.
            self.hand.clear();
        }
        if self.deck_size != v.corp.deck || self.shuffles != v.corp_shuffles || new_turn {
            self.declined = None;
        }
        self.turn = Some(v.turn);
        self.draws = v.corp_draws;
        self.hand_size = other.hand_size;
        if v.phase != "choice" {
            self.leaving_hq = None;
        }
        // A revealed hand slot is already location evidence, including
        // upgrades. A root access cannot create a hand slot.
        for print in other
            .visible_hand
            .iter()
            .filter_map(|p| p.id)
            .chain(v.reveals.iter().filter_map(|p| p.id))
        {
            self.hold(print, side);
        }
        // A shuffle can invalidate the entire known prefix without changing
        // either pile's size. An interrupted access cannot restore that order.
        if drew || before_draw {
            self.top.drain(..self.top.len().min(draws as usize));
            self.access = None;
            self.pick = None;
            self.ordered.clear();
        } else if new_turn || self.shuffles != v.corp_shuffles {
            self.shuffles = v.corp_shuffles;
            self.top.clear();
            self.ordered.clear();
            self.pick = None;
            self.access = None;
        } else if self.deck_size != v.corp.deck {
            if self.deck_size == v.corp.deck + 1
                && let Some(pos) = self.pick
                && pos < self.top.len()
            {
                self.top.remove(pos);
                if let Some(access) = &mut self.access
                    && pos < access.retained
                {
                    access.retained -= 1;
                }
            } else {
                self.top.clear();
                self.access = None;
            }
            self.pick = None;
        }
        self.deck_size = v.corp.deck;
        for (index, id) in looked.into_iter().enumerate() {
            if id.is_some() {
                self.top.resize(self.top.len().max(index + 1), None);
                self.top[index] = id;
            }
        }

        if v.side == Side::Runner
            && v.phase == "access"
            && let Some(p) = &v.focus
            && let Some(print) = p.id
        {
            match v.access_origin {
                Some(AccessOrigin::Hand) => self.hold(print, side),
                Some(AccessOrigin::Deck) => self.indexed(v, print),
                // A root slot advances the breach cursor without consuming
                // a deck position. It can itself hold an installation.
                Some(AccessOrigin::Installed) if v.access_server.as_deref() == Some("rd") => {
                    self.indexed(v, print)
                }
                _ => {}
            }
        }
        if self.hand.len() > self.hand_size {
            self.hand.clear();
        }
        // The run is suspended during a positional access. Keep its
        // offset until the Runner has chosen whether to remove the card.
        if v.run.is_none() && !(v.phase == "access" && v.access_server.as_deref() == Some("rd")) {
            self.access = None;
        }
        if v.phase != "choice" {
            self.ordered.clear();
            self.pick = None;
        } else {
            for offer in &v.offers {
                if let Some(pos @ 1..=LIMIT) = offer.deck_position
                    && let Some(print) = offer.id
                    && print.card().side == Side::Corp
                {
                    if self.top.len() < pos {
                        self.top.resize(pos, None);
                    }
                    self.top[pos - 1] = Some(print);
                }
            }
        }
        self.top.truncate(v.corp.deck.max(0) as usize);
    }

    fn remember(&mut self, v: &Observation, selected: &Offer) {
        if v.side == Side::Runner
            && v.phase == "choice"
            && v.run.is_some()
            && let Some(position @ 1..=LIMIT) = selected.amount.and_then(|n| n.try_into().ok())
            && let Some(trace7_rules::cards::AlternativeBreach::Position(limit)) = v
                .focus
                .as_ref()
                .and_then(super::rules)
                .and_then(|d| d.alternative_breach)
            && position <= usize::from(limit)
        {
            // Leave intervening cards unknown. The normal access tracker
            // records the revealed print and confirms removal on movement.
            self.access = Some(AccessCursor {
                index: 0,
                retained: position - 1,
            });
        }
        if matches!(selected.access, Some(AccessKind::Steal | AccessKind::Trash))
            && let Some(print) = v.focus.as_ref().and_then(|p| p.id)
        {
            match v.access_origin {
                Some(AccessOrigin::Hand) => {
                    self.leaving_hq = Some(print);
                }
                Some(AccessOrigin::Deck) => {
                    if !v.run_bottom_access
                        && let Some(access) = &self.access
                        && access.index == v.access_index
                        && let Some(pos) = access.retained.checked_sub(1)
                        && self.top.get(pos) == Some(&Some(print))
                    {
                        // Choosing to steal or trash can open another prompt.
                        // Do not advance the prefix until a movement is observed.
                        self.pick = Some(pos);
                    }
                }
                _ => {}
            }
        }
        if v.side == Side::Corp
            && (selected.mode.as_deref() == Some("decline") || selected.answer == Some(false))
            && v.offers
                .iter()
                .any(|a| a.deck_position.is_some() && a.pick_purpose == Some(PickPurpose::Install))
        {
            self.declined = Some(v.turn);
        }
        let (Some(pos), Some(print)) = (selected.deck_position, selected.id) else {
            return;
        };
        if print.card().side != Side::Corp || pos == 0 {
            return;
        }
        if selected.pick_purpose != Some(PickPurpose::Order) {
            self.pick = Some(pos - 1);
            return;
        }
        if self.ordered.len() < LIMIT {
            self.ordered.push(print);
        }
        let mut rest = v
            .offers
            .iter()
            .filter(|a| a.deck_position.is_some_and(|n| n != pos));
        let last = rest.next().and_then(|a| a.id);
        if rest.next().is_none() {
            self.top = self
                .ordered
                .drain(..)
                .chain(last)
                .take(LIMIT)
                .map(Some)
                .collect();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;

    fn seen(uid: &str, name: &str) -> Seen {
        Seen {
            uid: uid.into(),
            id: if name.is_empty() {
                None
            } else {
                Some(id(name).unwrap())
            },
            ..Default::default()
        }
    }

    fn runner() -> Observation {
        let mut v = position(Side::Runner, "action");
        v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
        v
    }

    #[test]
    fn a_fired_archives_install_requires_a_unique_public_root_and_continuous_hq_history() {
        use trace7_rules::observation::{Row, Run};
        let mut v = runner();
        let mut ice = seen("guard", "drafter");
        ice.subs = vec![Row::default(); 2];
        v.run = Some(Run {
            ice: Some(ice),
            phase: "encounter-ice",
            ..Default::default()
        });
        v.corp.discard = vec![
            seen("a", "fully_operational"),
            seen("b", "the_powers_that_be"),
        ];
        let mut next = v.clone();
        let run = next.run.as_mut().unwrap();
        run.phase = "movement";
        run.ice.as_mut().unwrap().subs[1].fired = true;
        next.corp.discard.clear();
        next.corp.hand_size += 1;
        next.hq_changes.count += 1;
        next.hq_changes.recent.push((0, HqChange::Arrived(None)));
        next.servers.push(Server {
            id: "remote1".into(),
            root: vec![seen("new", "")],
            ..Default::default()
        });
        let read = |before: &Observation, after: &Observation| {
            let mut k = Knowledge::default();
            k.observe(before, ARCHITECT, true);
            k.observe(after, ARCHITECT, true);
            k.known_root("new")
        };
        assert_eq!(read(&v, &next), id("the_powers_that_be").ok());
        let mut other = v.clone();
        other.corp.discard[0].id = id("project_atlas").ok();
        assert_eq!(read(&other, &next), None);
        other.corp.discard[0].id = None;
        assert_eq!(read(&other, &next), None);
        next.hq_changes.count += 1;
        assert_eq!(read(&v, &next), None);
        next.hq_changes.recent.push((0, HqChange::Unknown));
        assert_eq!(read(&v, &next), None);
    }

    #[test]
    fn returning_assets_lower_fresh_remote_odds_without_identifying_the_replacement() {
        let mut v = runner();
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![seen("a", "")],
            ..Default::default()
        });
        let mut memory = Knowledge::default();
        v.phase = "access";
        v.access_origin = Some(AccessOrigin::Installed);
        v.focus = Some(seen("a", "reboot_kaede_ueno"));
        memory.observe(&v, ARCHITECT, false);
        memory.remember(
            &v,
            ARCHITECT,
            &Offer {
                access: Some(AccessKind::Leave),
                ..Default::default()
            },
        );
        v.turn += 1;
        v.phase = "action";
        v.access_origin = None;
        v.focus = None;
        v.servers.last_mut().unwrap().root[0] = seen("b", "");
        memory.observe(&v, ARCHITECT, false);
        assert!(memory.known_root("b").is_none());
        let estimate = |v: &Observation| memory.remote(v, v.servers.last().unwrap(), None);
        let read = estimate(&v);
        assert!(read.estimate > 0. && read.estimate < read.modeled);
        v.servers.last_mut().unwrap().root[0].counters.advancement = 1;
        assert_eq!(estimate(&v).estimate, estimate(&v).modeled);
        v.servers.last_mut().unwrap().root[0].counters.advancement = 0;
        v.turn += 3;
        assert_eq!(estimate(&v).estimate, estimate(&v).modeled);
    }

    #[test]
    fn remote_estimates_match_the_reference_models_and_advanceable_cap() {
        let mut v = runner();
        v.corp.credits = 4;
        v.corp.hand_size = 3;
        v.corp.points = 3;
        v.corp.discard.push(seen("old", "pad_campaign"));
        v.runner.points = 2;
        v.runner.credits = 7;
        let mut root = seen("f1", "");
        root.counters.advancement = 1;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![root],
            ice: vec![Seen {
                rezzed: true,
                ..seen("i", "")
            }],
            ..Default::default()
        });
        let mut memory = Knowledge::default();
        memory.observe(&v, ARCHITECT, true);
        v.turn = 3;
        v.servers.push(Server {
            id: "remote2".into(),
            root: vec![seen("f2", "")],
            ..Default::default()
        });
        memory.observe(&v, ARCHITECT, true);
        let list = List::from([
            (id("offworld_office").unwrap(), 2),
            (id("project_junebug").unwrap(), 2),
            (id("pad_campaign").unwrap(), 1),
        ]);
        // Reference values from remoteBelief.ts: probability(features)
        // and assessRemote with this same registered, unordered quantity map.
        let closed = memory.remote(&v, &v.servers[0], None);
        assert!((closed.modeled - 0.30858616128371).abs() < 1e-12);
        let listed = memory.remote(&v, &v.servers[0], Some(&list));
        assert!((listed.modeled - 0.5108237127450687).abs() < 1e-12);
        assert_eq!(
            (
                listed.agendas,
                listed.assets,
                listed.traps,
                listed.advanceable_alternatives
            ),
            (2, 2, 2, 2)
        );
        assert_eq!(listed.estimate, 0.5);
    }

    #[test]
    fn sightings_count_distinct_copies_once_and_prune_departed_roots_next_turn() {
        let mut v = runner();
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![seen("a", "")],
            ..Default::default()
        });
        let print = id("offworld_office").unwrap();
        let list = List::from([(print, 2)]);
        let mut memory = Knowledge::default();
        v.phase = "access";
        v.access_origin = Some(AccessOrigin::Installed);
        v.focus = Some(seen("a", print.name()));
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.known_root("a"), Some(print));
        v.focus = None;
        v.phase = "action";
        v.access_origin = None;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.shown[&print], 1);
        assert_eq!(memory.possible(Some(&list), print.name()), 1);
        v.servers[0].root[0].uid = "replacement".into();
        v.corp.visible_hand = vec![seen("new-handle", print.name())];
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.shown[&print], 1);
        assert_eq!(memory.known_root("a"), Some(print));
        assert_eq!(memory.known_root("replacement"), None);
        assert_eq!(memory.possible(Some(&list), print.name()), 2);
        v.turn += 1;
        v.corp.discard.push(seen("discard", print.name()));
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.known_root("a"), None);
        assert_eq!(memory.shown[&print], 2);
        assert_eq!(memory.possible(Some(&list), print.name()), 1);
    }

    #[test]
    fn a_covered_installation_is_constrained_by_its_public_host() {
        for (name, ice, asset, agenda) in [
            ("awakening_center", true, false, false),
            ("worlds_plaza", false, true, false),
            ("full_immersion_recstudio", false, true, true),
        ] {
            let mut v = runner();
            let mut host = seen("host", name);
            host.rezzed = true;
            let mut child = seen("child", "");
            child.hosted_side = Some(Side::Corp);
            host.hosted.push(child);
            v.servers.push(Server {
                id: "remote1".into(),
                root: vec![host],
                ..Default::default()
            });
            let site = &v.servers[0];
            let slot = v.attachments().next().unwrap();
            assert_eq!(slot.card.id, None);
            assert_eq!(slot.permits_corp_kind(Kind::Ice), ice);
            assert_eq!(slot.permits_corp_kind(Kind::Asset), asset);
            assert_eq!(slot.permits_corp_kind(Kind::Agenda), agenda);
            assert_eq!(v.other_unrezzed_ice("host"), usize::from(ice));
            assert_eq!(site.root_contents().count(), 2);
            let mut forecast = site.clone();
            forecast
                .root_installation_mut("child")
                .unwrap()
                .counters
                .credit = 2;
            assert_eq!(forecast.root_slots()[0].counters.credit, 0);
            assert!(forecast.remove_root_installation("child"));
            assert_eq!(forecast.root_contents().count(), 1);
            assert_eq!(forecast.root_slots()[0].uid, "host");
        }
    }

    #[test]
    fn accessing_hosted_ice_never_puts_it_in_a_central_pile() {
        use crate::tests::pilot::Pilot;
        use serde_json::json;
        use trace7_rules::{Action, run::Choice};

        for name in ["rd", "hq"] {
            let mut p = Pilot::open(json!({
                "side":"runner","clicks":4,
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "deck":["hedge_fund","hedge_fund"],"hand":["manegarm_skunkworks"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"deck":["sure_gamble"]},
                "servers":[{"id":name, "root":[{"id":"awakening_center","rezzed":true,
                    "hosted":[{"id":"eli_1_0","rezzed":true}]}]}]
            }));
            let child = p
                .game
                .installed()
                .find(|p| p.id.name() == "eli_1_0")
                .unwrap()
                .uid;
            p.until_action();
            p.apply(Action::Run(name.into()));
            let root = Action::Encounter(Choice::Root(child));
            for _ in 0..20 {
                if p.game.actions().contains(&root) {
                    break;
                }
                p.pass();
            }
            p.apply(root);
            assert_eq!(p.observe().access_origin, Some(AccessOrigin::Installed));
            let formats = p.game.formats.clone();
            let menu = p.game.actions();
            p.game = serde_json::from_slice(&serde_json::to_vec(&p.game).unwrap()).unwrap();
            p.game
                .bind("puzzle/pilot", formats.each_ref().map(String::as_str))
                .unwrap();
            assert_eq!(p.game.actions(), menu);
            let mut memory = Knowledge::default();
            let v = p.observe();
            assert_eq!(v.focus.as_ref().unwrap().id, id("eli_1_0").ok());
            assert_eq!(v.access_origin, Some(AccessOrigin::Installed));
            assert!(!v.indexed_rd());
            assert!(v.hq_changes.recent.is_empty());
            memory.observe(&v, ARCHITECT, true);
            assert_eq!(memory.top(), None);
            assert!(!memory.held("eli_1_0"));
            assert_eq!(memory.shown.get(&id("eli_1_0").unwrap()), Some(&1));
            assert_eq!(
                memory.known_root(&v.focus.as_ref().unwrap().uid),
                id("eli_1_0").ok()
            );
            let mut silent = p.game.clone();
            for choice in [Choice::Leave, Choice::Central] {
                silent.apply(Action::Encounter(choice)).unwrap();
                p.apply(Action::Encounter(choice));
            }
            let v = p.observe();
            assert!(silent.activity().events.is_empty());
            assert_eq!(
                silent
                    .observe(silent.side, &silent.actions())
                    .unwrap()
                    .hq_changes,
                v.hq_changes
            );
            memory.observe(&v, ARCHITECT, true);
            if name == "rd" {
                assert_eq!(v.access_origin, Some(AccessOrigin::Deck));
                assert!(v.indexed_rd());
                assert_eq!(memory.top(), id("hedge_fund").ok());
            } else {
                assert_eq!(v.access_origin, Some(AccessOrigin::Hand));
                assert_eq!(
                    v.hq_changes.recent,
                    [(0, HqChange::Seen(id("manegarm_skunkworks").unwrap()))]
                );
                assert!(memory.held("manegarm_skunkworks"));
            }
        }
    }

    #[test]
    fn rd_top_skips_upgrades_and_removed_cards_and_requires_an_indexed_access() {
        let mut v = runner();
        let mut memory = Knowledge::default();
        v.phase = "access";
        v.run = Some(Default::default());
        v.corp.deck = 10;
        v.access_server = Some("rd".into());
        v.servers.push(Server {
            id: "rd".into(),
            root: vec![seen("root", "")],
            ..Default::default()
        });
        v.focus = Some(seen("set-aside", "hedge_fund"));
        v.access_origin = Some(AccessOrigin::SetAside);
        v.access_index = 1;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), None);
        v.access_origin = Some(AccessOrigin::Deck);
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(
            memory.top(),
            None,
            "no positional choice for a direct access"
        );
        v.run_bottom_access = true;
        v.access_total = Some(1);
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), None, "bottom access does not reveal the top");
        v.run_bottom_access = false;
        v.focus = Some(seen("root", "manegarm_skunkworks"));
        v.access_origin = Some(AccessOrigin::Installed);
        v.access_total = Some(3);
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), None);
        v.focus = Some(seen("agenda", "offworld_office"));
        v.access_origin = Some(AccessOrigin::Deck);
        v.access_index = 2;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), Some(id("offworld_office").unwrap()));
        memory.remember(
            &v,
            ARCHITECT,
            &Offer {
                access: Some(AccessKind::Steal),
                ..Default::default()
            },
        );
        assert_eq!(memory.top(), Some(id("offworld_office").unwrap()));
        v.phase = "choice";
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), Some(id("offworld_office").unwrap()));
        v.phase = "access";
        v.corp.deck -= 1;
        v.focus = Some(seen("operation", "hedge_fund"));
        v.access_index = 3;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), Some(id("hedge_fund").unwrap()));
        v.phase = "action";
        v.run = None;
        v.corp_shuffles += 1;
        let mut fresh = memory.clone();
        fresh.observe(&v, ARCHITECT, true);
        assert_eq!(fresh.top(), None);
        v.corp_shuffles -= 1;
        v.corp.deck -= 1;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), None);
    }

    #[test]
    fn absent_knowledge_cursor_discards_unverified_cards_and_accepts_new_evidence() {
        let mut v = runner();
        v.corp.deck = 3;
        let mut saved = ShownCards::default();
        saved.observe(&v);
        let prize = id("offworld_office").unwrap();
        saved.top.push(Some(prize));
        let mut payload = serde_json::to_value(&saved).unwrap();
        assert_eq!(payload["hq_cursor"], 0);
        saved.observe(&v);
        assert_eq!(saved.top, [Some(prize)]);
        payload.as_object_mut().unwrap().remove("hq_cursor");
        let mut prior: ShownCards = serde_json::from_value(payload).unwrap();
        prior.observe(&v);
        assert!(prior.top.is_empty());
        let seen = id("hedge_fund").unwrap();
        v.hq_changes.count = 1;
        v.hq_changes.recent.push((
            v.corp_draws,
            HqChange::RdLook {
                id: seen,
                index: 0,
                size: 3,
                shuffles: v.corp_shuffles,
            },
        ));
        prior.observe(&v);
        assert_eq!(prior.top, [Some(seen)]);
    }

    #[test]
    fn private_stack_and_rd_looks_keep_separate_order_and_shuffle_boundaries() {
        let mut view = runner();
        view.corp.deck = 3;
        view.runner.deck = 3;
        let grip = id("cleaver").unwrap();
        let corp = id("hedge_fund").unwrap();
        view.stack.top = vec![grip; 2];
        let mut memory = RunnerKnowledge::default();
        memory.observe(&view);
        assert!(memory.known_top().is_empty());
        for index in 0..2 {
            view.hq_changes.count += 1;
            view.hq_changes.recent.push((
                view.corp_draws,
                HqChange::RdLook {
                    id: corp,
                    index,
                    size: 3,
                    shuffles: view.corp_shuffles,
                },
            ));
        }
        memory.observe(&view);
        assert_eq!(memory.known_top(), &[Some(corp); 2]);
        assert_eq!(view.stack.top, [grip; 2]);
        view.stack.top.clear();
        for _ in 0..24 {
            view.stack.cursor += 1;
            memory.observe(&view);
        }
        assert_eq!(memory.known_top(), &[Some(corp); 2]);
        view.corp_shuffles += 1;
        view.hq_changes.recent.clear();
        memory.observe(&view);
        assert!(memory.known_top().is_empty());
    }

    #[test]
    fn a_private_look_crosses_a_draw_once_and_expires_on_shuffle() {
        let mut v = runner();
        v.corp.hand_size = 0;
        v.corp.deck = 3;
        let mut memory = Knowledge::default();
        memory.observe(&v, ARCHITECT, true);
        let first = id("hedge_fund").unwrap();
        let second = id("project_atlas").unwrap();
        v.hq_changes.count = 2;
        for (index, id) in [(0, first), (1, second)] {
            v.hq_changes.recent.push((
                v.corp_draws,
                HqChange::RdLook {
                    id,
                    index,
                    size: 3,
                    shuffles: v.corp_shuffles,
                },
            ));
        }
        let mut stale = memory.clone();
        v.corp_draws += 1;
        v.corp.hand_size += 1;
        v.corp.deck -= 1;
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.known_hq().collect::<Vec<_>>(), [first]);
        assert_eq!(memory.top(), Some(second));
        memory.observe(&v, ARCHITECT, true);
        assert_eq!(memory.top(), Some(second));
        v.corp_shuffles += 1;
        for m in [&mut stale, &mut memory] {
            m.observe(&v, ARCHITECT, true);
            assert_eq!(m.top(), None);
        }
        assert!(stale.known_hq().next().is_none());
        assert_eq!(memory.known_hq().collect::<Vec<_>>(), [first]);
    }

    #[test]
    fn intervening_corp_turn_removes_possible_ice_and_plays_in_draw_order() {
        let mut v = runner();
        let mut memory = Knowledge::default();
        v.corp.hand_size = 4;
        v.corp.deck = 14;
        let operation = id("government_subsidy").unwrap();
        let upgrade = id("manegarm_skunkworks").unwrap();
        v.hq_changes.recent = vec![
            (0, HqChange::Seen(id("bran_1_0").unwrap())),
            (0, HqChange::Seen(id("public_trail").unwrap())),
        ];
        v.hq_changes.count = 2;
        memory.observe(&v, ARCHITECT, true);
        memory.shown_cards.top = vec![Some(operation), Some(upgrade)];
        let mut before = memory.clone();

        // No Runner offer between two draws, a public play and a hidden
        // ice install. Both HQ and the original deck can have duplicates.
        v.turn += 1;
        v.corp.deck -= 2;
        v.corp_draws = 2;
        v.hq_changes
            .recent
            .extend([(2, HqChange::Left(operation)), (2, HqChange::HiddenIce)]);
        v.hq_changes.count += 2;
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.held("public_trail"));
        assert!(memory.held("manegarm_skunkworks"));
        assert!(!memory.held("bran_1_0"));
        assert!(!memory.held("government_subsidy"));

        // Playing a different copy before drawing the known card leaves
        // that newly drawn copy in HQ. A hidden non-ice departure or a
        // clipped history invalidates every remaining candidate.
        v.hq_changes.recent[2].0 = 0;
        before.observe(&v, ARCHITECT, true);
        assert!(before.held("government_subsidy"));
        v.hq_changes.recent.push((2, HqChange::Unknown));
        v.hq_changes.count += 1;
        before.observe(&v, ARCHITECT, true);
        assert!(before.known_hq().next().is_none());
        v.hq_changes.count += 32;
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.known_hq().next().is_none());
    }

    #[test]
    fn public_draws_move_a_known_top_to_hq_and_removal_waits_for_a_changed_hand() {
        let mut v = runner();
        let mut memory = Knowledge::default();
        v.phase = "access";
        v.run = Some(Default::default());
        v.corp.deck = 28;
        v.corp.hand_size = 3;
        v.access_server = Some("rd".into());
        v.access_origin = Some(AccessOrigin::Deck);
        v.access_index = 1;
        v.access_total = Some(1);
        v.focus = Some(seen("access", "hedge_fund"));
        memory.observe(&v, ARCHITECT, true);
        let mut shuffled = memory.clone();

        v.turn += 1;
        v.phase = "action";
        v.focus = None;
        v.corp_draws += 3;
        v.corp.deck -= 3;
        v.corp.hand_size += 3;
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.held("hedge_fund"));
        assert_eq!(memory.top(), None);
        v.corp_shuffles += 1;
        shuffled.observe(&v, ARCHITECT, true);
        assert!(!shuffled.held("hedge_fund"));
        v.corp_shuffles -= 1;

        v.phase = "access";
        v.access_server = Some("hq".into());
        v.access_origin = Some(AccessOrigin::Hand);
        v.focus = Some(seen("hq-1", "urtica_cipher"));
        v.corp.visible_hand.push(seen("hq-1", "urtica_cipher"));
        memory.observe(&v, ARCHITECT, true);
        memory.remember(
            &v,
            ARCHITECT,
            &Offer {
                access: Some(AccessKind::Trash),
                ..Default::default()
            },
        );
        assert!(memory.held("urtica_cipher"));
        assert_eq!(memory.shown[&id("urtica_cipher").unwrap()], 1);
        v.corp.hand_size -= 1;
        v.corp.visible_hand.clear();
        v.phase = "action";
        v.focus = None;
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.held("hedge_fund"));
        assert!(!memory.held("urtica_cipher"));
    }

    #[test]
    fn account_for_known_grip_events_only_in_open_practice() {
        let mut v = position(Side::Corp, "action");
        v.runner.identity = Some(id("the_catalyst_convention_breaker").unwrap());
        v.runner.deck = 4;
        v.runner.hand_size = 1;
        v.runner.credits = 5;
        let list = List::from([(id("jailbreak").unwrap(), 2)]);
        v.reveals.push(seen("a", "jailbreak"));
        let mut memory = Knowledge::default();
        memory.observe(&v, ARCHITECT, true);
        assert!((memory.grip_chance(&v, Some(&list), "jailbreak") - 0.4).abs() < 1e-12);
        assert!(memory.held("jailbreak"));
        assert_eq!(memory.expected_extra_accesses(&v, Some(&list), "rd"), 1.);
        memory.observe(&v, ARCHITECT, false);
        assert!(!memory.held("jailbreak"));
        assert_eq!(memory.expected_extra_accesses(&v, None, "hq"), 0.);
    }

    #[test]
    fn a_hidden_exchange_expires_a_public_grip_title_even_at_the_same_size() {
        let mut v = position(Side::Corp, "action");
        v.runner.hand_size = 3;
        v.reveals.push(seen("", "mayfly"));
        let mut memory = Knowledge::default();
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.held("mayfly"));
        v.turn += 1;
        memory.observe(&v, ARCHITECT, true);
        assert!(memory.held("mayfly"));
        v.reveals.clear();
        memory.observe(&v, ARCHITECT, true);
        assert!(!memory.held("mayfly"));
    }
}

#[cfg(test)]
mod conditions;

#[cfg(test)]
impl Knowledge {
    /// Inject already learned prints into a seat's test memory without
    /// exposing the referee's live deck, shuffle order or opponent hand.
    pub(crate) fn remember_public(&mut self, top: &[&str], grip: &[&str]) {
        self.shown_cards.top = top
            .iter()
            .map(|s| (!s.is_empty()).then(|| trace7_rules::id(s).unwrap()))
            .collect();
        self.shown_cards.hand = grip.iter().map(|s| trace7_rules::id(s).unwrap()).collect();
    }
}

impl super::Memory {
    /// Refresh only information available at this decision in an open-list
    /// evaluation, without committing an action to the live policy history.
    pub fn observed(&self, v: &Observation) -> Self {
        let mut next = if self.knowledge.side.is_some_and(|s| s != v.side) {
            Self::default()
        } else {
            self.clone()
        };
        next.knowledge.observe(v, ARCHITECT, true);
        next
    }

    pub fn known_roots(&self) -> &BTreeMap<String, PrintId> {
        &self.knowledge.roots
    }

    pub fn known_rd(&self) -> &[Option<PrintId>] {
        self.knowledge.depths()
    }

    pub fn known_hand(&self) -> &[PrintId] {
        &self.knowledge.shown_cards.hand
    }

    /// Infer only from a Runner's public board. The Corp sees the installed
    /// cards and must never supply features for this estimate.
    pub fn agenda_probability(&self, v: &Observation, s: &Server, list: &List) -> Option<f64> {
        (v.side == Side::Runner).then(|| self.knowledge.remote(v, s, Some(list)).estimate)
    }
}

impl super::Memory {
    /// Bind retained observations to a hypothetical position's fresh
    /// addresses. The new journal starts at its own draw and shuffle clocks.
    pub fn in_branch(
        &self,
        source: &Observation,
        target: &Observation,
        addresses: &BTreeMap<String, String>,
    ) -> Option<Self> {
        if source.side != target.side
            || source.turn != target.turn
            || source.corp.deck != target.corp.deck
            || rival(source).hand_size != rival(target).hand_size
        {
            return None;
        }
        fn bind<T>(m: &mut BTreeMap<String, T>, addresses: &BTreeMap<String, String>) {
            *m = std::mem::take(m)
                .into_iter()
                .filter_map(|(key, value)| Some((addresses.get(&key)?.clone(), value)))
                .collect();
        }
        let mut next = self.observed(source);
        let k = &mut next.knowledge;
        bind(&mut k.roots, addresses);
        k.upgrades = k
            .upgrades
            .iter()
            .filter_map(|uid| addresses.get(uid).cloned())
            .collect();
        bind(&mut k.first_seen, addresses);
        bind(&mut k.advanced, addresses);
        bind(&mut k.past_balance, addresses);
        k.shown_cards.shuffles = target.corp_shuffles;
        k.shown_cards.draws = target.corp_draws;
        k.shown_cards.hq_cursor = Some(target.hq_changes.count);
        k.shown_cards.access = None;
        next.visits = Default::default();
        next.intent = Default::default();
        Some(next)
    }

    pub fn run_visits(&self, server: &str) -> u8 {
        self.runs.visits(server)
    }
}

impl super::Seat<'_> {
    /// At most one covered root can hold an asset or agenda. The
    /// other covered roots still reserve upgrades from the hidden pool.
    pub(super) fn hidden_prize_slot(&self, site: &Server) -> bool {
        self.hidden_prize_counters(site).is_some()
    }

    /// Maximum visible advancement on a candidate for the one
    /// content slot. Zero is a fresh candidate, None rules it out.
    pub(super) fn hidden_prize_counters(&self, site: &Server) -> Option<i64> {
        if !remote(site) || self.memory.knowledge.occupied_slot(site, true) {
            return None;
        }
        site.root_slots()
            .iter()
            .filter(|p| self.unknown_prize(p))
            .map(|p| p.counters.advancement)
            .max()
    }

    /// Unknown title with room for an asset or agenda. Upgrade danger,
    /// denial and successful-run payouts are independent of this prize.
    pub(super) fn unknown_prize(&self, p: &Seen) -> bool {
        self.memory.knowledge.unknown_prize(p, true)
            && self.view.hosted_installation(p).is_none_or(|a| {
                a.permits_corp_kind(Kind::Asset) || a.permits_corp_kind(Kind::Agenda)
            })
    }
}
