//! Repeated optional choices are safe to decline only when the acting seat
//! has a specific legal exit. Track visible progress across nested prompts;
//! signed keys, log offsets and the positions of actions are irrelevant.
use crate::{Observation, Offer, Player, Seen};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::hash::{DefaultHasher, Hash, Hasher};
use trace7_rules::cards::{Effect, Event, Subroutine, definition, effects, ice::Outside};
use trace7_rules::observation::{OfferKind, PickPurpose};

mod copies;
mod replacement;

const WINDOW: usize = 16;

/// Serializable, seat-local policy history. Use one instance per player and
/// branch. No rule or legal offer is changed by the recommendations here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LoopGuard {
    turn: u32,
    recent: VecDeque<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    copies: Option<copies::Chain>,
    #[serde(skip_serializing_if = "Option::is_none")]
    long_cycle: Option<Anchor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    reset: Option<Encounter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    access: Option<Encounter>,
    /// A swap rotates the opaque handle and can restart the access,
    /// so an accepted replacement is scoped to the breached server.
    #[serde(skip_serializing_if = "Option::is_none")]
    replacement: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Encounter {
    fingerprint: u64,
    amounts: Vec<i64>,
    repeats: u8,
}

impl Encounter {
    // The streak allows renewable income. For longer cycles require an
    // exact return to the same resources, even across other ice targets.
    fn access_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        ("renewed-access", self.fingerprint, &self.amounts).hash(&mut h);
        h.finish()
    }
}

/// A small rolling history catches most cycles. Keep one older sample
/// over successively doubled intervals as well, so a periodic sequence
/// longer than the rolling history cannot evict all its own evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Anchor {
    key: u64,
    interval: u32,
    age: u32,
    revisited: bool,
}

impl Anchor {
    fn observe(&mut self, key: u64) {
        self.age = self.age.saturating_add(1);
        if self.key == key {
            self.revisited = true;
        } else if self.age >= self.interval {
            *self = Self {
                key,
                interval: self.interval.saturating_mul(2),
                age: 0,
                revisited: false,
            };
        }
    }
}

fn exit(v: &Observation, a: &Offer) -> Option<usize> {
    // Ending a sabotage selection commits the remaining losses to R&D.
    // A mandatory batch with a finite set of picks has no optional exit.
    if a.early_answer
        || v.ordering
        || matches!(
            a.interaction,
            Some(trace7_rules::observation::Interaction::Sabotage(_))
        )
    {
        return None;
    }
    let find = |kind: OfferKind| {
        v.offers
            .iter()
            .position(|o| !o.early_answer && o.kind == kind)
    };
    if matches!(
        a.kind,
        OfferKind::Ability | OfferKind::RunnerAbility | OfferKind::DynamicAbility
    ) {
        if v.window.is_some()
            && let Some(pass) = pass(v)
        {
            return Some(pass);
        }
        if v.phase == "action" && v.active == v.side && v.run.is_none() {
            let player = if v.side.is_corp() { &v.corp } else { &v.runner };
            return find(if player.clicks > 0 {
                OfferKind::Credit
            } else {
                OfferKind::EndTurn
            });
        }
    }
    if v.phase != "choice" {
        return None;
    }
    if a.kind == OfferKind::Choice
        && a.answer == Some(true)
        && (a.pick_purpose == Some(PickPurpose::Optional) || inclusion(v, a).is_some())
    {
        return v.offers.iter().position(|o| {
            !o.early_answer
                && o.kind == OfferKind::Choice
                && o.answer == Some(false)
                && o.decline_scope().is_none()
                && o.pick_purpose == a.pick_purpose
        });
    }
    if a.kind == OfferKind::Select || (a.kind == OfferKind::Choice && a.card_pick) {
        return v.offers.iter().position(|o| {
            o.kind == OfferKind::Choice
                && !o.early_answer
                && !o.card_pick
                // A local repetition cannot authorize skipping other
                // cards, copies, or opportunities later in this window.
                && o.decline_scope().is_none()
                // A batch finishes by applying every staged pick. Its
                // historical "decline" mode is not a cancellation.
                && !matches!(
                    o.interaction,
                    Some(trace7_rules::observation::Interaction::CommitSelection { .. })
                )
                && (matches!(o.mode.as_deref(), Some("decline" | "done"))
                    // An unqualified No can mean paying another cost. Only
                    // use it for the recognized optional local encounter.
                    || (o.answer == Some(false) && access_ice(v, a)))
        });
    }
    None
}

fn pass(v: &Observation) -> Option<usize> {
    v.offers
        .iter()
        .position(|o| !o.early_answer && matches!(o.kind, OfferKind::Continue))
}

fn restarts(v: &Observation, a: &Offer) -> bool {
    let ice = if a.pick_purpose == Some(PickPurpose::JackOut) {
        v.focus.as_ref()
    } else if a.kind == OfferKind::Rez {
        v.servers
            .iter()
            .flat_map(|s| &s.ice)
            .find(|p| Some(&p.uid) == a.card.as_ref())
    } else {
        None
    };
    ice.is_some_and(resets_run)
}

pub(super) fn resets_run(ice: &Seen) -> bool {
    ice.id.and_then(definition)
        .and_then(|d| d.ice)
        .is_some_and(|i| i.subs.iter().any(|s| {
            matches!(s, Subroutine::Resolve(effects) if effects.iter().any(|effect|matches!(effect,Effect::RedirectOutside(Outside::Same))))
        }))
}

// An optional encounter can reinstall its source under another opaque handle.
// Identify its server and the copies the acting seat can distinguish.
struct Reinstall<'a> {
    root: &'a str,
    ice: &'a str,
    remaining: Option<usize>,
}

// A Runner may be the only bot. During a fired install the public server
// appends the new root before asking whether to include it in the breach.
// Never infer its title from the Corp's recovery or private install offers.
fn inclusion<'a>(v: &'a Observation, a: &Offer) -> Option<Reinstall<'a>> {
    if v.side.is_corp()
        || a.pick_purpose != Some(PickPurpose::IncludeInBreach)
        || a.answer != Some(true)
    {
        return None;
    }
    let run = v.run.as_ref()?;
    let ice = run.ice.as_ref()?;
    if !ice.rezzed
        || !ice.subs.iter().any(|s| {
            s.fired && !s.broken && s.effect.install_from.is_some() && s.effect.ice_only.is_none()
        })
    {
        return None;
    }
    let site = v.servers.iter().find(|s| s.id == run.server)?;
    let root = site.root_slots().last()?;
    if crate::agenda(root) || !site.ice.iter().any(|p| p.uid == ice.uid) {
        return None;
    }
    Some(Reinstall {
        root: &root.uid,
        ice: &ice.uid,
        remaining: v.access_total.map(|n| n.saturating_sub(v.access_index)),
    })
}

fn reinstall<'a>(v: &'a Observation, a: &'a Offer) -> Option<Reinstall<'a>> {
    if !v.side.is_corp() {
        return inclusion(v, a);
    }
    if a.kind != OfferKind::Select
        || v.access_origin != Some(trace7_rules::observation::AccessOrigin::Installed)
    {
        return None;
    }
    let focus = v.focus.as_ref()?;
    let access = v.accessing.as_ref()?;
    let server = v.access_server.as_deref()?;
    let ice = a.card.as_deref()?;
    let site = v.servers.iter().find(|s| s.id == server)?;
    (focus.id.is_some()
        && focus.id == access.id
        && site.root_contents().any(|p| p.uid == focus.uid)
        && site.ice.iter().any(|p| p.uid == ice))
    .then_some(Reinstall {
        root: &focus.uid,
        ice,
        remaining: v.access_total.map(|n| n.saturating_sub(v.access_index)),
    })
}

pub(crate) fn access_ice(v: &Observation, a: &Offer) -> bool {
    v.side.is_corp() && reinstall(v, a).is_some()
}

// Keep each renewable balance separate. Income on one card cannot
// compensate for draining another, even when both have the same title.
fn piece(p: &Seen, renewed: bool, amounts: &mut Vec<i64>, h: &mut DefaultHasher) {
    if amounts.is_empty() {
        p.hash(h);
        return;
    }
    (&p.used, p.rez_cost, p.cannot_score).hash(h);
    (
        p.id,
        p.seen_id,
        (!renewed).then_some(&p.uid),
        p.rezzed,
        p.installed_this_turn,
        p.suppressed,
        p.strength,
        p.advancement,
        &p.ice_types,
        &p.subs,
    )
        .hash(h);
    if let Some(text) = p.borrowed_print {
        text.hash(h);
    }
    if let Some(types) = &p.modified_ice_types {
        types.hash(h);
    }
    amounts.extend([p.counters.credit, p.counters.power]);
    // Reinstalling a trashed upgrade can pay the same virus reward on
    // every lap. Other virus counters can change ice strength or trigger
    // a purge at a threshold, so keep those in the exact comparison.
    if !p.suppressed
        && p.faceup_runner_install()
        && p.ability_print().is_some_and(|id| {
            effects(id, Event::InstalledCorpTrashed).any(|e| matches!(e, Effect::AddVirus(1..)))
        })
    {
        // Distinguish this slot layout from older saved two-balance cards.
        (p.counters.advancement, "trash-virus", p.counters.agenda).hash(h);
        amounts.push(p.counters.virus);
    } else {
        (p.counters.advancement, p.counters.virus, p.counters.agenda).hash(h);
    }
    let children = p.active_children();
    children.clone().count().hash(h);
    for child in children {
        piece(child, false, amounts, h);
    }
}

// An interchangeable copy can rotate through Archives, HQ and the root.
// Compare the contents of each observed zone separately, including counts
// and visibility, without following physical copies through hidden zones.
fn recycled_zone(cards: &[Seen], h: &mut DefaultHasher) {
    let mut keys = Vec::with_capacity(cards.len());
    for card in cards {
        let mut visible = card.clone();
        visible.uid.clear();
        let mut key = DefaultHasher::new();
        visible.hash(&mut key);
        keys.push(key.finish());
    }
    keys.sort_unstable();
    keys.hash(h);
}

#[derive(Clone, Copy)]
enum Renewal<'a> {
    Breach(&'a str),
    FromArchives,
}

// An installation during a lap can replace a card on a different server.
// Only compare copies the acting player sees as interchangeable. In
// particular a facedown Archives card gives the Runner no private title.
fn recycles_from_archives(v: &Observation) -> bool {
    let Some(run) = &v.run else { return false };
    v.servers
        .iter()
        .filter(|s| s.id == run.server)
        .flat_map(|s| &s.ice)
        .filter(|ice| ice.rezzed)
        .flat_map(|ice| &ice.subs)
        .any(|row| {
            row.effect.ice_only.is_none()
                && matches!(
                    row.effect.install_from.as_deref(),
                    Some("archives" | "hqArchives")
                )
        })
}

fn board(
    v: &Observation,
    renewal: Option<Renewal<'_>>,
    amounts: &mut Vec<i64>,
    h: &mut DefaultHasher,
) {
    if matches!(renewal, Some(Renewal::Breach(_))) && v.side.is_corp() {
        recycled_zone(&v.hand, h);
    } else {
        v.hand.hash(h);
    }
    v.rig.len().hash(h);
    for p in &v.rig {
        piece(p, false, amounts, h);
    }
    for site in &v.servers {
        (
            &site.id,
            site.marked,
            site.ice.len(),
            site.root_slots().len(),
        )
            .hash(h);
        for p in &site.ice {
            piece(p, false, amounts, h);
        }
        // Two copies can take turns being accessed and reinstalled. On
        // the next visit even the *other* copy has a new handle. Keep all
        // observed state, including counters, and every unrelated handle.
        let source = match renewal {
            Some(Renewal::Breach(uid)) => site.root_contents().find(|p| p.uid == uid),
            _ => None,
        };
        for p in site.root_slots() {
            let same = |r: &Seen| r.id == p.id && r.seen_id == p.seen_id;
            let renewed = source.is_some_and(|r| same(r) && r.rezzed == p.rezzed)
                || (matches!(renewal, Some(Renewal::FromArchives))
                    && !p.rezzed
                    && v.corp.discard.iter().any(same));
            piece(p, renewed, amounts, h);
        }
    }
}

fn balance(
    p: &Player,
    renewal: Option<Renewal<'_>>,
    amounts: &mut Vec<i64>,
    h: &mut DefaultHasher,
) {
    (p.identity, &p.scored, p.other.len()).hash(h);
    // A resolving event can gain power on every encounter. Track each
    // copy's balance just like installed cards so spending still counts
    // as progress but accumulating the same reward cannot hide a loop.
    for card in &p.other {
        piece(card, false, amounts, h);
    }
    if matches!(renewal, Some(Renewal::Breach(_))) {
        recycled_zone(&p.visible_hand, h);
    } else {
        p.visible_hand.hash(h);
    }
    (
        p.active_identity,
        p.clicks,
        p.bad_pub,
        p.deck,
        p.points,
        p.memory,
        p.max_memory,
        p.hand_size,
    )
        .hash(h);
    if renewal.is_some() {
        recycled_zone(&p.discard, h);
    } else {
        p.discard.hash(h);
    }
}

fn encounter(
    v: &Observation,
    prior: Option<&Encounter>,
    access: Option<&Reinstall<'_>>,
) -> (Encounter, bool) {
    let mut h = DefaultHasher::new();
    (v.turn, v.run.as_ref().map(|r| &r.server)).hash(&mut h);
    let mut amounts = vec![
        v.runner.credits,
        v.corp.credits,
        v.runner.tags,
        v.runner.limit,
        v.corp.limit,
    ];
    let renewal = match access {
        Some(x) => Some(Renewal::Breach(x.root)),
        None if recycles_from_archives(v) => Some(Renewal::FromArchives),
        None => None,
    };
    balance(&v.runner, None, &mut amounts, &mut h);
    balance(&v.corp, renewal, &mut amounts, &mut h);
    if let Some(x) = access {
        (
            v.side.is_corp(),
            v.run_event_count,
            &v.run,
            &v.access_server,
            x.ice,
            x.remaining,
            v.accessing.as_ref().and_then(|p| p.id),
        )
            .hash(&mut h);
    }
    board(v, renewal, &mut amounts, &mut h);
    while amounts.len() > 2 && amounts.last() == Some(&0) {
        amounts.pop();
    }
    let fingerprint = h.finish();
    let repeats = prior
        .filter(|last| {
            last.fingerprint == fingerprint
                && last
                    .amounts
                    .iter()
                    .enumerate()
                    .all(|(i, n)| amounts.get(i).copied().unwrap_or_default() >= *n)
        })
        .map_or(0, |last| last.repeats.saturating_add(1));
    let earned = prior
        .and_then(|p| p.amounts.first())
        .is_some_and(|&n| amounts[0] > n);
    (
        Encounter {
            fingerprint,
            amounts,
            repeats,
        },
        earned,
    )
}

fn position_hash(v: &Observation) -> DefaultHasher {
    let mut h = DefaultHasher::new();
    (
        v.side.is_corp(),
        v.active.is_corp(),
        v.phase,
        v.window,
        &v.run,
        &v.central_runs,
        &v.corp,
        &v.runner,
        &v.access_server,
        v.run_bottom_access,
    )
        .hash(&mut h);
    let mut amounts = Vec::new();
    if let Some(focus) = &v.focus {
        focus.hash(&mut h);
    }
    if let Some(card) = &v.accessing {
        card.hash(&mut h);
    }
    (v.access_index, v.access_total).hash(&mut h);
    if let Some(origin) = v.access_origin {
        origin.hash(&mut h);
    }
    board(v, None, &mut amounts, &mut h);
    h
}

fn offer_hash(v: &Observation, a: &Offer, mut h: DefaultHasher) -> u64 {
    (
        &v.stack.top,
        a.answer,
        a.card_pick,
        a.unselect,
        a.deck_position,
        a.counters_spent,
        a.pump_strength,
        &a.row,
    )
        .hash(&mut h);
    // The display order can change independently of the printed ability.
    a.ability_id.hash(&mut h);
    if let Some(operation) = a.sub_operation {
        operation.hash(&mut h);
    }
    (
        a.kind,
        &a.card,
        a.id,
        &a.server,
        a.pick_purpose,
        &a.mode,
        a.ability_mode,
        &a.granted_by,
        a.amount,
        a.sub_index,
        a.credit_cost,
        a.click_cost,
    )
        .hash(&mut h);
    h.finish()
}

fn fingerprint(v: &Observation, a: &Offer) -> u64 {
    offer_hash(v, a, position_hash(v))
}

/// When the Runner's only legal bid is zero, every positive Corp bid
/// redirects. A tie advances past this subroutine without another trip.
/// Never predict a hidden opposing bid from the Runner's credit pool.
fn redirect_bid(v: &Observation, a: &Offer) -> Option<(u64, usize)> {
    let psi = v.psi.as_ref()?;
    if !v.side.is_corp()
        || v.run.is_none()
        || v.ordering
        || a.kind != OfferKind::Choice
        || a.amount? <= 0
        || psi.available[1].min(psi.limit) != 0
        || definition(psi.copied_from.unwrap_or(psi.id))?.psi?.stakes
            != trace7_rules::cards::psi::Stakes::Redirect
    {
        return None;
    }
    let tie = v
        .offers
        .iter()
        .position(|o| !o.early_answer && o.kind == OfferKind::Choice && o.amount == Some(0))?;
    // Another card still matters until the Runner can no longer pay.
    // The encounter count keeps growing even on an unchanged round trip.
    let returns = psi.exit_returns.min(v.rig.len() + 1);
    let mut runner = v.runner.clone();
    runner.passage.encounters = 0;
    let mut h = DefaultHasher::new();
    (&v.run, &v.corp, &runner, &v.hand, &v.rig, &v.servers).hash(&mut h);
    (
        "redirect-bid",
        &psi.uid,
        psi.id,
        psi.copied_from,
        psi.available,
        psi.limit,
        psi.pool_locked,
        returns,
    )
        .hash(&mut h);
    Some((h.finish(), tie))
}

// A fired install can put another copy of the encountered ice directly
// ahead, returning the original to Archives. Both handles change on each
// trip. Only compare this optional pick, before any replacement is chosen.
fn renewed_ice(v: &Observation, a: &Offer) -> Option<(u64, usize)> {
    if !v.side.is_corp()
        || a.kind != OfferKind::Select
        || a.pick_purpose != Some(PickPurpose::Install)
    {
        return None;
    }
    let run = v.run.as_ref()?;
    let source = run.ice.as_ref()?;
    let print = a.id?;
    if source.id != Some(print)
        || !source.subs.iter().any(|row| {
            row.fired
                && !row.broken
                && row.effect.install_from.is_some()
                && row.effect.ice_only.is_some()
        })
    {
        return None;
    }
    let target = a.card.as_ref()?;
    let mut corp = v.corp.clone();
    let archived = corp
        .discard
        .iter_mut()
        .find(|p| &p.uid == target && p.id == Some(print))?;
    let decline = exit(v, a)?;
    // Keep the placement, the other installations and all balances. An
    // extra encounter by itself is not progress through the server.
    archived.uid.clear();
    let mut runner = v.runner.clone();
    runner.passage.encounters = 0;
    let mut site = v.servers.clone();
    site.iter_mut()
        .find(|s| s.id == run.server)?
        .ice
        .iter_mut()
        .find(|p| p.uid == source.uid)?
        .uid
        .clear();
    let mut current = run.clone();
    current.ice.as_mut()?.uid.clear();
    let mut h = DefaultHasher::new();
    (
        "renewed-ice",
        current,
        corp,
        runner,
        &v.hand,
        &v.rig,
        site,
        a.credit_cost,
    )
        .hash(&mut h);
    Some((h.finish(), decline))
}

fn repeated_choice(v: &Observation, a: &Offer) -> Option<(u64, usize)> {
    replacement::cycle(v, a)
        .or_else(|| redirect_bid(v, a))
        .or_else(|| renewed_ice(v, a))
}

impl LoopGuard {
    pub(crate) fn accepted_replacement(&self, site: &str) -> bool {
        self.replacement.as_deref() == Some(site)
    }
    fn record_replacement(&mut self, v: &Observation, choice: &Offer) {
        if v.run.is_none() && v.accessing.is_none() {
            self.replacement = None;
        } else if choice.pick_purpose == Some(PickPurpose::AccessReplacement)
            && choice.answer == Some(true)
        {
            self.replacement = v
                .access_server
                .clone()
                .or_else(|| v.run.as_ref().map(|r| r.server.clone()));
        }
    }

    fn repeated(&self, key: u64) -> bool {
        self.recent
            .iter()
            .filter(|&&other| other == key)
            .nth(1)
            .is_some()
            || self
                .long_cycle
                .as_ref()
                .is_some_and(|a| a.key == key && a.revisited)
    }

    /// No ordinary fingerprint can redirect until some key has been
    /// recorded twice. Check the small history before hashing a full board.
    fn can_repeat(&self) -> bool {
        self.long_cycle.as_ref().is_some_and(|a| a.revisited)
            || self.recent.len() > WINDOW // Bound the scan even with imported memory.
            || self.recent.iter().enumerate().any(|(i, key)| {
                self.recent.iter().take(i).any(|other| other == key)
            })
    }

    fn remember(&mut self, key: u64) {
        if self.recent.len() >= WINDOW {
            self.recent.drain(..=self.recent.len() - WINDOW);
            match &mut self.long_cycle {
                Some(anchor) => anchor.observe(key),
                None => {
                    self.long_cycle = Some(Anchor {
                        key,
                        interval: 2 * WINDOW as u32,
                        age: 0,
                        revisited: false,
                    })
                }
            }
        }
        self.recent.push_back(key);
    }

    fn optional_exit(
        &self,
        v: &Observation,
        a: &Offer,
        ordinary_repeat: impl FnOnce() -> bool,
    ) -> Option<usize> {
        if self.turn != v.turn || a.early_answer {
            return None;
        }
        if let Some((key, decline)) = repeated_choice(v, a) {
            return self.repeated(key).then_some(decline);
        }
        if v.ordering {
            return None;
        }
        if self.reset.is_some() && v.run.is_some() && restarts(v, a) {
            let (next, earned) = encounter(v, self.reset.as_ref(), None);
            let limit = if earned { 2 } else { 1 };
            if v.side.is_corp() && next.repeats > limit {
                return pass(v);
            }
            if !v.side.is_corp() && next.repeats >= limit && a.answer != Some(true) {
                return v.offers.iter().position(|o| {
                    !o.early_answer
                        && o.pick_purpose == Some(PickPurpose::JackOut)
                        && o.answer == Some(true)
                });
            }
        }
        if self.recent.len() < 2 || v.offers.len() < 2 {
            return None;
        }
        let leave = exit(v, a)?;
        let repeated = if let Some(x) = reinstall(v, a) {
            // This root's handle and access count have special semantics.
            let next = encounter(v, self.access.as_ref(), Some(&x)).0;
            next.repeats >= 2 || self.repeated(next.access_key())
        } else {
            ordinary_repeat()
        };
        repeated.then_some(leave)
    }

    // A blind proposal must obey the same exit strategy as a policy
    // inspecting the whole menu before selecting any action.
    fn constrained_menu(&self, v: &Observation) -> Option<Vec<bool>> {
        if self.turn != v.turn || v.offers.len() < 2 {
            return None;
        }
        if let Some(picks) = copies::Menu::new(v) {
            return picks.allowed(self.copies.as_ref());
        }
        let (done, first) = crate::runner::repeatable_swap(v)?;
        // The second pick completes a swap or cancels one. Neither repeats
        // a layout decision. Never redirect it to cancellation.
        let finish = first && self.repeated(fingerprint(v, &v.offers[done]));
        Some((0..v.offers.len()).map(|i| !finish || i == done).collect())
    }

    /// For a pre-selection policy, return one flag per current offer.
    /// A false flag is a recommendation only. A nonempty menu always
    /// retains at least one legal choice. This never advances memory.
    pub fn allowed(&self, v: &Observation) -> Vec<bool> {
        if let Some(mask) = self.constrained_menu(v) {
            return mask;
        }
        // Cache only within this immutable menu. Clone the unfinished
        // hasher to keep every key compatible with recorded policy memory.
        let mut position = None;
        let mut possible = None;
        v.offers
            .iter()
            .map(|a| {
                self.optional_exit(v, a, || {
                    if !*possible.get_or_insert_with(|| self.can_repeat()) {
                        return false;
                    }
                    let prefix = position.get_or_insert_with(|| position_hash(v));
                    self.repeated(offer_hash(v, a, prefix.clone()))
                })
                .is_none()
            })
            .collect()
    }

    /// If this proposal repeats a cycle, suggest another current offer
    /// without advancing the history. Never manufacture a pass or decline.
    pub fn redirect(&self, v: &Observation, preferred: usize) -> Option<usize> {
        let a = v.offers.get(preferred)?;
        if let Some(allowed) = self.constrained_menu(v) {
            return if allowed[preferred] {
                None
            } else {
                allowed.iter().position(|&ok| ok)
            };
        }
        self.optional_exit(v, a, || {
            self.can_repeat() && self.repeated(fingerprint(v, a))
        })
    }

    /// Record exactly the observed decision, including scripted choices.
    /// Call after selecting from a mask or restoring a recorded line.
    pub fn record(&mut self, v: &Observation, selected: usize) {
        let Some(a) = v.offers.get(selected) else {
            return;
        };
        if self.turn != v.turn {
            *self = Self {
                turn: v.turn,
                ..Self::default()
            };
        }
        if v.run.is_none() && v.accessing.is_none() {
            self.access = None;
            self.reset = None;
        }
        if !v.side.is_corp() {
            self.record_replacement(v, a);
        }
        if let Some(picks) = copies::Menu::new(v) {
            picks.record(&mut self.copies, a);
            return;
        }
        self.copies = None;
        if !a.early_answer
            && let Some((key, _)) = repeated_choice(v, a)
        {
            self.remember(key);
            return;
        }
        if a.early_answer || v.ordering {
            return;
        }
        if let Some((done, first)) = crate::runner::repeatable_swap(v) {
            // The progress is the layout, independent of which ice a
            // policy tries next. Cancelling a second pick is not a finish.
            if first && selected != done {
                self.remember(fingerprint(v, &v.offers[done]));
            }
            return;
        }
        if v.run.is_some() && restarts(v, a) {
            self.reset = Some(encounter(v, self.reset.as_ref(), None).0);
        }
        if exit(v, a).is_none() {
            return;
        }
        if let Some(x) = reinstall(v, a) {
            let next = encounter(v, self.access.as_ref(), Some(&x)).0;
            self.remember(next.access_key());
            self.access = Some(next);
        } else {
            self.remember(fingerprint(v, a));
        }
    }

    /// Recommend and commit in one step for a policy-owned decision.
    pub fn choose(&mut self, v: &Observation, preferred: usize) -> usize {
        let selected = self.redirect(v, preferred).unwrap_or(preferred);
        self.record(v, selected);
        selected
    }
}

impl crate::Memory {
    /// A separately built policy can predate the current loop guard. Let
    /// it choose among the remaining offers so its opaque history records
    /// the actual choice. The game always receives the original menu index.
    pub fn external_decision(
        &self,
        view: &Observation,
        select: impl FnOnce(&Observation, &str) -> Result<(usize, String), String>,
    ) -> Result<crate::Decision, String> {
        let allowed = self.visits.allowed(view);
        let mut narrowed;
        let menu = if allowed.contains(&false) {
            narrowed = view.clone();
            let mut keep = allowed.iter().copied();
            narrowed.offers.retain(|_| keep.next() == Some(true));
            &narrowed
        } else {
            view
        };
        let (pick, external) = select(menu, &self.external)?;
        let index = allowed
            .iter()
            .enumerate()
            .filter_map(|(i, &keep)| keep.then_some(i))
            .nth(pick)
            .ok_or("Invalid selected offer")?;
        let mut visits = self.visits.clone();
        visits.record(view, index);
        Ok(crate::Decision {
            index,
            memory: Self {
                external,
                visits,
                ..Self::default()
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::observation::{Run, Server};
    use trace7_rules::{Side, id};

    fn answer(purpose: &'static str, yes: bool) -> Offer {
        Offer {
            kind: OfferKind::Choice,
            pick_purpose: PickPurpose::from_key(purpose),
            answer: Some(yes),
            ..Default::default()
        }
    }

    #[test]
    fn external_history_and_committed_index_follow_the_same_allowed_offer() {
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![answer("optional", true), answer("optional", false)];
        let mut memory = crate::Memory::default();
        for visit in 0..2 {
            let play = memory
                .external_decision(&v, |menu, _| {
                    assert_eq!(menu.offers, v.offers);
                    Ok((0, visit.to_string()))
                })
                .unwrap();
            assert_eq!(play.index, 0);
            memory = serde_json::from_slice(&serde_json::to_vec(&play.memory).unwrap()).unwrap();
        }
        assert!(
            memory
                .external_decision(&v, |_, _| Ok((1, "bad".into())))
                .is_err()
        );
        let play = memory
            .external_decision(&v, |menu, prior| {
                assert_eq!(prior, "1");
                assert_eq!(menu.offers, v.offers[1..]);
                Ok((0, "declined".into()))
            })
            .unwrap();
        assert_eq!(play.index, 1);
        assert_eq!(play.memory.external, "declined");
        assert_eq!(v.offers.len(), 2);
    }

    #[test]
    fn a_repeating_local_pick_cannot_skip_a_group_of_future_choices() {
        use trace7_rules::{observation::Alternative, terms::DeclineScope::*};
        let mut v = position(Side::Runner, "choice");
        for scope in [Card, Encounter, Faceup, Trashes, Window] {
            let skip = Offer {
                kind: OfferKind::Choice,
                answer: (scope == Card).then_some(false),
                pick_purpose: Some(PickPurpose::Optional),
                mode: Some(scope.mode().into()),
                alternative: Some(Box::new(Alternative::DeclineCopies {
                    scope,
                    source: Some("tool".into()),
                })),
                ..Default::default()
            };
            assert!(!crate::choices::closes_selection(&skip));
            v.offers = vec![answer("optional", true), skip];
            assert_eq!(exit(&v, &v.offers[0]), None);
            v.offers[0] = Offer {
                kind: OfferKind::Select,
                card: Some("target".into()),
                ..Default::default()
            };
            let mut guard = LoopGuard::default();
            for _ in 0..4 {
                assert_eq!(guard.choose(&v, 0), 0, "{scope:?}");
            }
            v.offers.push(Offer {
                kind: OfferKind::Choice,
                mode: Some("decline".into()),
                ..Default::default()
            });
            assert_eq!(exit(&v, &v.offers[0]), Some(2));
        }
    }

    #[test]
    fn only_explicit_exits_and_only_on_the_third_unchanged_visit() {
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![answer("optional", true), answer("optional", false)];
        let mut m = LoopGuard::default();
        for i in 0..4 {
            v.runner.tags = i % 2;
            assert_eq!(m.choose(&v, 0), 0);
        }
        v.ordering = true;
        assert_eq!(m.choose(&v, 0), 0);
        v.ordering = false;
        assert_eq!(m.choose(&v, 0), 1);
        v.offers[1].pick_purpose = None;
        assert_eq!(m.choose(&v, 0), 0);
        v.offers[1].pick_purpose = Some(PickPurpose::Optional);
        v.turn += 1;
        assert_eq!(m.choose(&v, 0), 0);
    }

    #[test]
    fn reset_allows_an_extra_profitable_trip_and_respects_draining_counters() {
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![answer("jackOut", false), answer("jackOut", true)];
        v.run = Some(Run {
            server: "hq".into(),
            ..Default::default()
        });
        v.focus = Some(Seen {
            id: Some(id("cell_portal").unwrap()),
            ..Default::default()
        });
        let mut gear = Seen::default();
        gear.counters.credit = 2;
        v.rig = vec![gear];
        let mut m = LoopGuard::default();
        for (credits, hosted, expected) in [(0, 2, 0), (1, 2, 0), (2, 1, 0), (3, 1, 0), (4, 1, 1)] {
            v.runner.credits = credits;
            v.rig[0].counters.credit = hosted;
            assert_eq!(m.choose(&v, 0), expected);
        }
    }

    #[test]
    fn reinstalling_a_root_with_a_fresh_handle_cannot_force_endless_accesses() {
        let mut v = position(Side::Corp, "choice");
        v.offers = vec![
            Offer {
                kind: OfferKind::Select,
                card: Some("ice".into()),
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Choice,
                mode: Some("decline".into()),
                ..Default::default()
            },
        ];
        let mut m = LoopGuard::default();
        v.servers = vec![Server {
            id: "hq".into(),
            ice: vec![Seen {
                uid: "ice".into(),
                ..Default::default()
            }],
            ..Default::default()
        }];
        v.access_server = Some("hq".into());
        v.access_origin = Some(trace7_rules::observation::AccessOrigin::Installed);
        for i in 1..=3 {
            let root = || Seen {
                id: Some(id("caprice_nisei").unwrap()),
                uid: format!("handle{i}"),
                ..Default::default()
            };
            v.accessing = Some(root());
            v.focus = Some(root());
            v.servers[0].root = vec![
                root(),
                Seen {
                    uid: format!("handle{}", i + 1),
                    ..root()
                },
                Seen {
                    uid: "other-upgrade".into(),
                    id: id("crisium_grid").ok(),
                    ..Default::default()
                },
            ];
            v.access_index = i;
            v.access_total = Some(i + 1);
            v.runner.tags += 1;
            // The Corp recovers one copy and installs another. Both the
            // root handle and the order/handles of HQ change each time.
            v.hand = vec![
                Seen {
                    uid: format!("copy{i}"),
                    ..root()
                },
                Seen {
                    id: id("hedge_fund").ok(),
                    uid: "other".into(),
                    ..Default::default()
                },
            ];
            if i % 2 == 0 {
                v.hand.reverse();
            }
            if i == 3 {
                let mut changed = v.clone();
                changed.hand[0].id = id("project_atlas").ok();
                assert_eq!(m.redirect(&changed, 0), None);
                changed = v.clone();
                changed.run_event_count += 1;
                assert_eq!(m.redirect(&changed, 0), None);
                changed = v.clone();
                changed.servers[0].root[2].uid = "replaced-upgrade".into();
                assert_eq!(m.redirect(&changed, 0), None);
            }
            assert_eq!(m.choose(&v, 0), usize::from(i == 3));
        }
    }

    #[test]
    fn runner_can_stop_renewed_access_even_if_the_corp_keeps_installing() {
        use trace7_rules::observation::Row;
        let mut v = position(Side::Runner, "choice");
        v.offers = vec![
            answer("includeInBreach", true),
            answer("includeInBreach", false),
        ];
        v.runner.hand_size = 4;
        let mut row = Row::default();
        row.fired = true;
        row.effect.install_from = Some("hqArchives".into());
        let ice = Seen {
            uid: "ice".into(),
            rezzed: true,
            subs: vec![row],
            ..Default::default()
        };
        v.run = Some(Run {
            server: "hq".into(),
            ice: Some(ice.clone()),
            ..Default::default()
        });
        v.servers = vec![Server {
            id: "hq".into(),
            ice: vec![ice],
            root: vec![Seen::default(); 2],
            ..Default::default()
        }];
        let mut m = LoopGuard::default();
        for i in 0..2 {
            v.servers[0].root[0].uid = format!("installed{i}");
            v.servers[0].root[1].uid = format!("installed{}", i + 1);
            assert_eq!(m.choose(&v, 0), 0);
        }
        let m: LoopGuard = serde_json::from_value(serde_json::to_value(m).unwrap()).unwrap();
        v.servers[0].root[0].uid = "installed2".into();
        v.servers[0].root[1].uid = "next".into();
        v.offers.reverse();
        assert_eq!(m.allowed(&v), [true, false]);
        assert_eq!(m.redirect(&v, 1), Some(0));
        let mut changed = v.clone();
        changed.runner.hand_size -= 1;
        assert_eq!(m.redirect(&changed, 1), None);
        changed = v.clone();
        changed.servers[0].root[1].seen_id = id("project_atlas").ok();
        assert_eq!(m.redirect(&changed, 1), None);
        changed = v.clone();
        changed.run.as_mut().unwrap().ice = None;
        assert_eq!(m.redirect(&changed, 1), None);
        v.offers[0].pick_purpose = Some(PickPurpose::AccessLimit);
        assert_eq!(m.redirect(&v, 1), None);
    }
}

#[cfg(test)]
mod decisions;
#[cfg(test)]
mod loops;
