//! What a Runner can infer from its own choices and the public run history.
//! A stop is evidence about one complete approach. A cheaper but later run
//! must never inherit the cash and spare clicks of two different attempts.
use super::{
    APPRENTICE, ARCHITECT, Effect, Kind, Observation, Offer, PrintId, Seen, Server, rules,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::{Hash, Hasher};
use trace7_rules::cards::{Central, Run, Target};
use trace7_rules::observation::RunEvent;
use trace7_rules::observation::{AccessKind, OfferKind, PickPurpose};
mod central;
pub(crate) use central::Alternate;

pub(super) fn returns_on_click_loss(id: PrintId) -> bool {
    use trace7_rules::cards::{CorpEffect, Event, effects};
    effects(id, Event::FirstRunClickLost)
        .any(|effect| matches!(effect, Effect::Corp(CorpEffect::TopFromArchives)))
}

/// The same printed refund matters both when investing in a tool and
/// when forecasting an event after installation. Callers check usage.
pub(super) fn run_event_refund(id: PrintId) -> i64 {
    trace7_rules::cards::effects(id, trace7_rules::Event::FirstRunEventPlayed)
        .filter_map(|e| match e {
            Effect::GainClicks(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Runs {
    turn: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) bankhar: Option<String>,
    visits: BTreeMap<String, u8>,
    reached: BTreeSet<String>,
    fresh_rd: Option<bool>,
    retained_rd: Option<(u64, i64)>,
    played_run_event: bool,
    source: Option<PrintId>,
    replacement_server: Option<String>,
    marks: BTreeMap<String, String>,
    attempt: Option<Attempt>,
    stopped: Vec<Budget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) goal: Option<VisitGoal>,
    /// One spare-click draw deferred this physical purchase. A new
    /// action can replace it and a new turn always clears it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) deferred: Option<String>,
}

/// A private aim for this turn, never a binding future action or index.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) enum VisitGoal {
    Central {
        server: Central,
        by_visit: u32,
    },
    /// Confirm that the announced score actually rose before treating a
    /// contested remote access as the opening of a winning sequence.
    AfterSteal {
        points_before: i64,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Attempt {
    budget: Budget,
    cursor: u64,
    started: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Budget {
    server: String,
    via: Option<PrintId>,
    setup: u64,
    credits: i64,
    clicks: Option<i64>,
    grip: usize,
    tags: i64,
    corp_credits: i64,
    hq: usize,
}

impl Budget {
    fn covers(&self, next: &Self) -> bool {
        self.server == next.server
            && self.via == next.via
            && self.setup == next.setup
            && self.credits >= next.credits
            && self
                .clicks
                .is_none_or(|n| next.clicks.is_some_and(|m| m <= n))
            && self.grip >= next.grip
            && self.tags <= next.tags
            && self.corp_credits <= next.corp_credits
            && self.hq <= next.hq
    }
}

// A small deterministic fingerprint of visible setup facts only. No labels,
// logs, deck contents or unrelated cards drawn by the Runner.
struct Setup(u64);
impl Hasher for Setup {
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x100000001b3);
        }
    }
    fn finish(&self) -> u64 {
        self.0
    }
}

impl Setup {
    fn tool(&mut self, p: &Seen) {
        // Two hidden defenses are distinct. Equivalent Runner copies can
        // be reinstalled without improving the available route.
        if p.id.is_none_or(|id| id.card().side.is_corp()) {
            p.uid.hash(self);
        }
        let c = &p.counters;
        (
            p.id.map(PrintId::name),
            p.seen_id.map(PrintId::name),
            p.rezzed,
            p.suppressed,
            p.strength,
            &p.ice_types,
            c,
            &p.used,
        )
            .hash(self);
        if let Some(text) = p.borrowed_print {
            text.name().hash(self);
        }
        if let Some(types) = &p.modified_ice_types {
            types.hash(self);
        }
        self.cards(&p.hosted);
    }
    fn cards(&mut self, cards: &[Seen]) {
        cards.len().hash(self);
        for p in cards {
            self.tool(p);
        }
    }
}

pub(super) fn run_plan(offer: &Offer) -> Option<&'static Run> {
    Some(offer.run_start()?.run)
}

/// Repeated runs pay the destination charge each time. The current charges
/// the first run and first basic action independently. No part of either
/// payment can use the run's credit pool.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Entry {
    credits: i64,
    clicks: i64,
    first_run: i64,
    first_basic: i64,
    pub(crate) identity: i64,
}

impl Entry {
    pub(crate) fn quote(v: &Observation, site: &Server) -> Self {
        let mut q = Self::default();
        if let Some(toll) = v
            .runner
            .passage
            .charges
            .iter()
            .find(|c| c.server == site.id)
        {
            q.credits = toll.credits;
            q.clicks = toll.clicks;
            q.first_run = toll.first_run;
            q.first_basic = toll.first_basic;
            q.identity = v.corp.active_identity.map_or(0, |id| {
                i64::from(trace7_rules::run::fees::identity_toll(
                    id,
                    v.corp.face,
                    &site.id,
                ))
            });
        }
        if v.side.is_corp()
            && v.active.is_corp()
            && let Some(id) = v.corp.active_current
        {
            // Forecast the next Runner turn, before either action was taken.
            let renewed = trace7_rules::run::fees::current_toll(id);
            q.first_run = renewed.credits.into();
            q.first_basic = renewed.clicks.into();
        }
        q
    }

    pub(crate) fn visits(
        self,
        count: i64,
        first: bool,
        basic: bool,
    ) -> crate::plans::budget::Spend {
        crate::plans::budget::Spend {
            credits: count * self.credits + if first { self.first_run } else { 0 },
            clicks: count * self.clicks + if basic { self.first_basic } else { 0 },
            cards: 0,
        }
    }

    pub(crate) fn without_identity(mut self) -> Self {
        self.credits = (self.credits - self.identity).max(0);
        self.identity = 0;
        self
    }

    pub(crate) fn via(self, source: PrintId) -> Self {
        if super::definition(source).is_some_and(|d| {
            d.modifiers
                .contains(&super::Modifier::BlankIdentitiesWhileResolving)
        }) {
            self.without_identity()
        } else {
            self
        }
    }
}

pub(super) fn entry_fees(v: &Observation, site: &Server, first: bool, basic: bool) -> (i64, i64) {
    let q = Entry::quote(v, site).visits(1, first, basic);
    (q.credits, q.clicks)
}

pub(super) fn card_fees(
    v: &Observation,
    site: &Server,
    source: PrintId,
    first: bool,
) -> (i64, i64) {
    let q = Entry::quote(v, site).via(source).visits(1, first, false);
    (q.credits, q.clicks)
}

/// Only the opening step can refund a click before the server toll.
/// The first-event trigger is tracked separately by turn memory.
pub(super) fn entry_clicks(offer: &Offer) -> i64 {
    offer.click_cost
        - offer
            .run_start()
            .map_or(0, |step| i64::from(step.click_refund()))
}

pub(super) fn fixed(target: Target) -> Option<&'static str> {
    match target {
        Target::Hq => Some("hq"),
        Target::Rd => Some("rd"),
        Target::Archives => Some("archives"),
        _ => None,
    }
}

/// Follow the engine's legal destinations, including a printed fixed
/// target that needs no destination prompt.
pub(super) fn destinations(offer: &Offer, target: Target) -> impl Iterator<Item = &str> {
    offer
        .run_targets
        .iter()
        .map(String::as_str)
        .chain(fixed(target).filter(|_| offer.run_targets.is_empty()))
}

pub(crate) fn breach_width(d: &super::Definition, site: &str, first_hq: bool) -> i64 {
    d.modifiers
        .iter()
        .map(|m| i64::from(m.breach_bonus(site, first_hq, |t| attacks(t, site))))
        .sum()
}

/// Central attacks that need no additional fact about the ice or run history.
pub(crate) fn attacks(target: Target, name: &str) -> bool {
    matches!(
        (target, name),
        (Target::Hq, "hq")
            | (Target::Rd, "rd")
            | (Target::Any | Target::Central | Target::HqOrRd, "hq" | "rd")
    )
}

/// Apply threshold bonuses after selecting exactly one run initiator
/// and adding any purchased accesses.
#[derive(Default)]
pub(crate) struct CentralQuota {
    pub cards: i64,
    pub multi: i64,
    pub once: i64,
}

impl CentralQuota {
    pub(crate) fn width(&self, source: i64) -> i64 {
        let n = self.cards + source;
        n + if n > 1 { self.multi } else { 0 }
    }
}

pub(crate) fn adds_to_multiaccess(id: PrintId) -> bool {
    use trace7_rules::cards::{Event, RunnerEffect, effects};
    effects(id, Event::RdMultiAccess)
        .any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraMultiAccess)))
}

impl super::Seat<'_> {
    /// The extra cards belong to the breach, but eligibility belongs to
    /// the approach. An explicit path can cross ice without breaking it.
    pub(crate) fn unbroken_bonus(&self, rd: bool, pass: Option<bool>) -> i64 {
        use trace7_rules::cards::Event;
        let (site, event) = if rd {
            ("rd", Event::RdBreach)
        } else {
            ("hq", Event::HqBreach)
        };
        let live = self.view.run.as_ref();
        if live.is_some_and(|run| run.broke_subroutine) {
            return 0;
        }
        // Defend against a possible bypass. An attacking seat without
        // a specific crossing should only rely on an open lane.
        if pass.unwrap_or_else(|| {
            self.corp()
                || live.map_or_else(
                    || self.server(site).ice.is_empty(),
                    |run| run.ice_ahead == 0,
                )
        }) {
            self.identities()
                .filter(|owner| {
                    owner.used.first() != Some(&true)
                        || self.view.active.is_corp() && live.is_none()
                })
                .filter_map(|owner| {
                    super::definition(owner.print)?
                        .reaction(event)?
                        .unbroken_access_count()
                })
                .map(i64::from)
                .sum()
        } else {
            0
        }
    }

    pub(crate) fn tagged_access_bonus(&self) -> u8 {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| rules(p)?.tagged_central_access())
            .fold(0u8, u8::saturating_add)
    }

    pub(crate) fn central_quota(&self, rd: bool, purged: bool) -> CentralQuota {
        let site = if rd { "rd" } else { "hq" };
        let r = &self.view.runner;
        let live = self.view.run.as_ref();
        let mut q = CentralQuota {
            once: self.unbroken_bonus(rd, None),
            ..Default::default()
        };
        q.once += r.passage.next_pile_access as i64
            + self.discretionary_access()
            + live.map_or(0, |run| i64::from(run.central_access[usize::from(rd)]));
        q.cards = 1
            + self.breach_bonus(site, true)
            + self.stored_access(rd)
            + q.once
            + i64::from(r.passage.turn_pile_access);
        q.cards += self.virus_width(rd, purged);
        if r.tagged() {
            q.cards += i64::from(self.tagged_access_bonus());
        }
        for p in self.rig().filter(|p| !p.suppressed) {
            if rd && p.id.is_some_and(adds_to_multiaccess) {
                q.multi += 1;
            }
        }
        q
    }
}

/// Count both the active identity and each visible installed source.
/// A forecast of a later breach may explicitly exclude the one-time bonus.
impl super::Seat<'_> {
    pub(crate) fn breach_bonus(&self, site: &str, first_hq: bool) -> i64 {
        self.breach_bonus_on(site, first_hq, false)
    }

    pub(crate) fn breach_bonus_on(&self, site: &str, first_hq: bool, refreshed: bool) -> i64 {
        let runner = &self.view.runner;
        let first = first_hq && (refreshed || !runner.passage.breached_hq);
        let contribution = |d: &super::Definition, unused| breach_width(d, site, first && unused);
        let identity = runner
            .active_identity
            .and_then(super::definition)
            .map_or(0, |d| contribution(d, true));
        identity
            + self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(|p| {
                    // Corp projections of the next Runner turn have refreshed
                    // limits. During a run use the published usage on the copy.
                    let unused = refreshed
                        || !self.corp()
                        || self.view.run.is_none()
                        || p.used.first() != Some(&true);
                    Some(contribution(rules(p)?, unused))
                })
                .sum::<i64>()
    }
}

impl Runs {
    #[cfg(test)]
    pub(super) fn stopped_count(&self) -> usize {
        self.stopped.len()
    }

    pub(super) fn fresh_rd(&self) -> Option<bool> {
        self.fresh_rd
    }

    #[cfg(test)]
    pub(super) fn prior_success(&mut self, turn: u32) {
        self.prior_success_at(turn, "archives");
    }

    #[cfg(test)]
    pub(super) fn prior_success_at(&mut self, turn: u32, server: &str) {
        self.turn = turn;
        self.reached(server);
    }

    pub(super) fn successful(&self) -> bool {
        !self.reached.is_empty()
    }

    pub(super) fn marked(&self, source: &str) -> Option<&str> {
        self.marks.get(source).map(String::as_str)
    }

    pub(super) fn reached_server(&self, site: &str) -> bool {
        self.reached.contains(site)
    }

    #[cfg(test)]
    pub(super) fn recalled_visits(&mut self) -> &mut BTreeMap<String, u8> {
        &mut self.visits
    }

    pub(super) fn visits(&self, site: &str) -> u8 {
        self.visits.get(site).copied().unwrap_or_default()
    }

    pub(super) fn following(&self, server: Central) -> bool {
        matches!(self.goal,Some(VisitGoal::Central{server:s,by_visit}) if server==s && self.attempts()<by_visit)
    }

    pub(super) fn follow_steal(&self, v: &Observation) -> bool {
        matches!(self.goal,Some(VisitGoal::AfterSteal{points_before}) if v.runner.points>points_before)
    }

    pub(super) fn after_steal(&mut self, v: &Observation, selected: &Offer) {
        if selected.access == Some(AccessKind::Steal)
            && v.runner.clicks > 0
            && v.access_server
                .as_deref()
                .is_some_and(|s| s.starts_with("remote"))
        {
            self.goal = Some(VisitGoal::AfterSteal {
                points_before: v.runner.points,
            });
        }
    }

    pub(super) fn plan(&self, server: Central, visits: u8) -> VisitGoal {
        VisitGoal::Central {
            server,
            by_visit: self.attempts() + u32::from(visits),
        }
    }

    pub(super) fn attempts(&self) -> u32 {
        self.visits.values().map(|&n| u32::from(n)).sum()
    }

    pub(super) fn repeated(
        &self,
        v: &Observation,
        name: &str,
        level: u8,
        listed: bool,
        bottom: bool,
    ) -> bool {
        if name == "rd" {
            if bottom || (level == ARCHITECT && self.fresh_rd == Some(true)) {
                return false;
            }
            if listed && self.fresh_rd == Some(false) {
                return true;
            }
        }
        let reached = self.reached.contains(name) || v.central_runs.iter().any(|s| s == name);
        reached || level == APPRENTICE && self.visits(name) > 0
    }

    fn reached(&mut self, server: &str) {
        if !self.reached.contains(server) {
            self.reached.insert(server.to_owned());
            self.visits.entry(server.to_owned()).or_insert(1);
        }
    }

    fn setup(&self, v: &Observation, s: &Server) -> u64 {
        let mut key = Setup(0xcbf29ce484222325);
        s.marked.hash(&mut key);
        if !v.runner.passage.printed_ice_locks.is_empty() {
            v.runner.passage.printed_ice_locks.hash(&mut key);
        }
        key.cards(&s.ice);
        key.cards(&s.root);
        key.cards(&v.rig);
        for site in v.servers.iter().filter(|other| other.id != s.id) {
            for p in site.root.iter().filter(|p| p.rezzed) {
                key.tool(p);
            }
        }
        key.cards(&v.corp.scored);
        (
            v.runner.active_identity.map(PrintId::name),
            v.corp.active_identity.map(PrintId::name),
            v.corp.bad_pub,
            v.runner.points,
            v.corp.points,
            self.replacement_server.as_ref() == Some(&s.id),
            &self.marks,
        )
            .hash(&mut key);
        for id in v
            .hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().kind == Kind::Program)
        {
            id.name().hash(&mut key);
        }
        key.finish()
    }

    /// At the follow-up destination prompt, the refund is already in
    /// the observed balance. Only price it when the event is still in grip.
    pub(super) fn event_refund(&self, v: &Observation, via: Option<PrintId>) -> i64 {
        if self.played_run_event
            || v.phase != "action"
            || !via.is_some_and(|id| {
                let card = id.card();
                card.is_run_event() && !card.has_subtype("terminal")
            })
        {
            return 0;
        }
        v.rig
            .iter()
            .filter(|p| {
                !p.suppressed
                    && p.orientation != Some(trace7_rules::observation::Orientation::Facedown)
                    && !p.used.first().copied().unwrap_or(false)
            })
            .filter_map(|p| p.id)
            .map(run_event_refund)
            .sum()
    }

    fn budget(&self, v: &Observation, s: &Server, via: Option<PrintId>, click_cost: i64) -> Budget {
        let print = via.map(PrintId::card);
        let playing = v.phase == "action" && print.is_some_and(|p| p.kind == Kind::Event);
        let mut clicks = v.runner.clicks;
        if print.is_some_and(|p| p.has_subtype("terminal")) {
            clicks = 0;
        } else if v.phase == "action" {
            clicks += self.event_refund(v, via) - click_cost;
        }
        let fee = if playing {
            print.and_then(|p| p.cost).unwrap_or_default()
        } else {
            0
        };
        Budget {
            server: s.id.clone(),
            via,
            setup: self.setup(v, s),
            credits: v.runner.credits - i64::from(fee),
            clicks: Some(clicks),
            grip: v.hand.len().saturating_sub(usize::from(playing)),
            tags: v.runner.tags,
            corp_credits: v.corp.credits,
            hq: v.corp.hand_size,
        }
    }

    pub(super) fn repeats_stop(
        &self,
        v: &Observation,
        s: &Server,
        via: Option<PrintId>,
        click_cost: i64,
    ) -> bool {
        if v.run.is_some()
            || !self
                .stopped
                .iter()
                .any(|t| t.server == s.id && t.via == via)
        {
            return false;
        }
        let budget = self.budget(v, s, via, click_cost);
        self.stopped.iter().any(|t| t.covers(&budget))
    }

    fn observe_attempt(&mut self, v: &Observation, mut a: Attempt) {
        let Some(delta) = v.run_event_count.checked_sub(a.cursor) else {
            return;
        };
        let Some(first) = v.run_events.len().checked_sub(delta as usize) else {
            return;
        };
        for e in &v.run_events[first..] {
            match e {
                RunEvent::Redirect | RunEvent::Bid => return,
                RunEvent::Start { server, via } => {
                    if a.started || *server != a.budget.server || *via != a.budget.via {
                        return;
                    }
                    a.started = true;
                }
                RunEvent::Outcome {
                    server,
                    success,
                    stopped_by_ice,
                } => {
                    if !a.started || *server != a.budget.server {
                        return;
                    }
                    let mut start = a.budget;
                    if *success {
                        self.stopped.retain(|old| !old.covers(&start));
                    } else {
                        // More clicks cannot pay for missing credits if no
                        // defender accepts clicks or offers an alternative.
                        if *stopped_by_ice
                            && v.runner.credits == 0
                            && start.clicks == Some(v.runner.clicks)
                            && v.servers
                                .iter()
                                .find(|s| s.id == start.server)
                                .is_some_and(|s| {
                                    s.ice.iter().all(|p| {
                                        p.rezzed
                                            && (p.suppressed
                                                || rules(p)
                                                    .and_then(|d| d.ice)
                                                    .is_none_or(|i| i.break_clicks == 0))
                                            && !p
                                                .subs
                                                .iter()
                                                .any(|row| row.effect.end == Some("unless"))
                                    })
                                })
                        {
                            start.clicks = None;
                        }
                        self.stopped.retain(|old| !start.covers(old));
                        if self.stopped.len() >= 8 {
                            self.stopped.remove(0);
                        }
                        self.stopped.push(start);
                    }
                    return;
                }
            }
        }
        if v.run.is_some() || (!a.started && v.phase != "action" && !v.active.is_corp()) {
            a.cursor = v.run_event_count;
            self.attempt = Some(a);
        }
    }

    /// Consume only public evidence, including runs which completed before
    /// the Runner received another menu. Success on a different server does
    /// not settle the fate of an outstanding attempt.
    pub(super) fn observe(&mut self, v: &Observation, _level: u8) {
        if v.side.is_corp() {
            return;
        }
        if v.run
            .as_ref()
            .is_some_and(|r| r.phase == "encounter-ice" && self.bankhar.as_ref() == Some(&r.server))
        {
            self.bankhar = None;
        }
        if self.turn != v.turn {
            self.turn = v.turn;
            self.visits.clear();
            self.bankhar = None;
            self.goal = None;
            self.deferred = None;
            self.reached.clear();
            self.source = None;
            self.fresh_rd = None;
            self.retained_rd = None;
            self.played_run_event = false;
            self.replacement_server = None;
            self.marks
                .retain(|uid, _| v.rig.iter().any(|p| p.uid == *uid));
        }
        for tool in &v.rig {
            if let Some(ice) = &tool.marked_ice
                && self.marked(&tool.uid) != Some(ice.as_str())
            {
                self.marks.insert(tool.uid.clone(), ice.clone());
            }
        }
        // A public shuffle, or a deck change beyond our own accesses,
        // can move a retained card off the top even during this turn.
        if let Some((shuffles, size)) = self.retained_rd
            && (v.corp_shuffles != shuffles || v.run.is_none() && v.corp.deck != size)
        {
            self.fresh_rd = Some(true);
            self.retained_rd = None;
        }
        if let Some(attempt) = self.attempt.take() {
            self.observe_attempt(v, attempt);
        }
        for site in &v.central_runs {
            self.reached(site);
        }
        if let Some(r) = &v.run {
            if r.phase == "encounter-ice" && self.replacement_server.as_ref() == Some(&r.server) {
                self.replacement_server = None;
            }
            if !r.prevent_success && matches!(r.phase, "success" | "breach" | "access") {
                self.reached(&r.server);
            }
        }
    }

    pub(super) fn pending_source(&self, v: &Observation) -> Option<PrintId> {
        if v.phase == "action" || (v.run.is_some() && v.pending_run.is_none()) {
            return None;
        }
        v.focus.as_ref().and_then(|p| p.id).or(self.source)
    }

    pub(super) fn remember(&mut self, v: &Observation, _level: u8, selected: &Offer) {
        if v.side.is_corp() {
            return;
        }
        if selected.pick_purpose == Some(PickPurpose::TargetServer)
            && v.focus
                .as_ref()
                .and_then(|p| p.id)
                .is_some_and(|p| p.name() == "tsakhia_bankhar_gantulga")
        {
            self.bankhar = selected
                .mode
                .as_ref()
                .filter(|s| s.as_str() != "decline")
                .cloned();
        }
        let server = v
            .access_server
            .as_deref()
            .or_else(|| v.run.as_ref().map(|r| r.server.as_str()));
        if v.phase == "access"
            && server == Some("rd")
            && !v.run_bottom_access
            // An isolated access (e.g. a chosen R&D position) does not
            // establish that the Runner saw or removed the top card.
            && v.access_total.is_some_and(|total| total > 0)
            && let Some(action) = selected.access
            && let Some(focus) = &v.focus
            && !v
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.uid == focus.uid)
        {
            // Once a retained card stays on top, stealing a deeper card in
            // the same multiaccess breach cannot expose a fresh top card.
            let removed = matches!(action, AccessKind::Steal | AccessKind::Trash);
            self.fresh_rd = Some(self.fresh_rd != Some(false) && removed);
            self.retained_rd = (self.fresh_rd == Some(false))
                .then_some((v.corp_shuffles, v.corp.deck - i64::from(removed)));
        }
        if let Some(focus) = &v.focus {
            if selected.pick_purpose == Some(PickPurpose::TargetServer)
                && rules(focus).is_some_and(|d| d.assignment.is_some())
            {
                self.replacement_server = selected.mode.clone().filter(|name| name != "decline");
            }
            if selected.pick_purpose == Some(PickPurpose::MarkIce)
                && let Some(target) = &selected.card
            {
                self.marks.insert(focus.uid.clone(), target.clone());
            }
            if let Some(name) = &selected.mode
                && v.servers.iter().any(|s| s.id == *name)
                && focus.id.is_some_and(|id| {
                    trace7_rules::cards::effects(id, trace7_rules::Event::Installed).any(|e| {
                        matches!(
                            e,
                            Effect::Runner(trace7_rules::cards::RunnerEffect::DesignateServer(_))
                        )
                    })
                })
            {
                self.marks.insert(focus.uid.clone(), name.clone());
            }
        }
        if v.run.is_some()
            || !matches!(
                selected.kind,
                OfferKind::Run | OfferKind::Choice | OfferKind::Play | OfferKind::Ability
            )
        {
            return;
        }
        let via = if selected.kind == OfferKind::Choice {
            self.pending_source(v)
        } else {
            self.source = selected.id;
            selected.id
        };
        let target = selected.server.as_deref().or_else(|| {
            if selected.pick_purpose == Some(PickPurpose::Run) {
                selected.mode.as_deref().or_else(|| {
                    let [server] = selected.run_targets.as_slice() else {
                        return None;
                    };
                    Some(server.as_str())
                })
            } else {
                fixed(run_plan(selected)?.target)
            }
        });
        if let Some(s) = target.and_then(|server| v.servers.iter().find(|s| s.id == server)) {
            let visits = self.visits.entry(s.id.clone()).or_default();
            *visits = visits.saturating_add(1);
            self.attempt = Some(Attempt {
                budget: self.budget(v, s, via, entry_clicks(selected)),
                cursor: v.run_event_count,
                started: false,
            });
        }
        if selected.kind == OfferKind::Play
            && selected.id.is_some_and(|id| id.card().has_subtype("run"))
        {
            self.played_run_event = true;
        }
    }
}

#[cfg(test)]
mod tests {
    mod retries;
    use super::*;
    use crate::{Context, Memory, Seat, tests::position};
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn run_pricing_uses_the_selected_ability_and_refunds_only_its_opening_click() {
        let mut offer = Offer {
            kind: OfferKind::Ability,
            id: Some(id("hannah_wheels_pilintra").unwrap()),
            ability_id: Some(0),
            click_cost: 1,
            ..Default::default()
        };
        assert_eq!(run_plan(&offer).unwrap().target, Target::Remote);
        assert_eq!(entry_clicks(&offer), 0);
        // The other ability on this copy trades it for clicks. Presentation
        // metadata cannot turn that action into a run or a run refund.
        offer.ability_mode = Some("run");
        offer.ability_order = Some(0);
        for ability_id in [Some(1), Some(999), None] {
            offer.ability_id = ability_id;
            assert!(run_plan(&offer).is_none());
            assert_eq!(entry_clicks(&offer), 1);
        }
    }

    fn turn() -> Observation {
        let mut v = position(Runner, "action");
        v.runner.credits = 8;
        v.runner.clicks = 3;
        v.corp.hand_size = 4;
        v.corp.deck = 10;
        for name in ["hq", "rd"] {
            v.servers.push(Server {
                id: name.into(),
                ..Default::default()
            });
        }
        v.offers.push(Offer {
            kind: OfferKind::Run,
            server: Some("hq".into()),
            click_cost: 1,
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: OfferKind::Credit,
            ..Default::default()
        });
        v
    }

    fn start() -> RunEvent {
        RunEvent::Start {
            server: "hq".into(),
            via: None,
        }
    }

    fn end(success: bool) -> RunEvent {
        RunEvent::Outcome {
            server: "hq".into(),
            success,
            stopped_by_ice: !success,
        }
    }

    fn append(v: &mut Observation, events: impl IntoIterator<Item = RunEvent>) {
        v.run_events.extend(events);
        v.run_event_count = v.run_events.len() as u64;
    }

    fn score(v: &Observation, m: &Memory, site: &str) -> i64 {
        Seat::new(
            v,
            m,
            Context {
                level: ARCHITECT,
                practice: true,
                ..Default::default()
            },
        )
        .run(site, 0)
    }

    #[test]
    fn a_complete_failed_attempt_changes_the_next_decision_but_a_richer_success_does_not_erase_it()
    {
        let mut v = turn();
        let context = Context {
            level: ARCHITECT,
            practice: true,
            ..Default::default()
        };
        let decision = crate::decide(&v, &Memory::default(), context).unwrap();
        assert_eq!(decision.index, 0);
        append(&mut v, [start(), end(false)]);
        v.turn += 1;
        let wait = crate::decide(&v, &decision.memory, context).unwrap();
        assert_eq!(wait.index, 1);
        assert!(score(&v, &wait.memory, "rd") > 0);
        assert!(!wait.memory.runs.repeats_stop(
            &v,
            &v.servers[0],
            Some(id("overclock").unwrap()),
            1
        ));
        v.runner.credits += 1;
        let better = crate::decide(&v, &wait.memory, context).unwrap();
        assert_eq!(better.index, 0);
        append(&mut v, [start(), end(true)]);
        v.runner.credits -= 1;
        let mut m = better.memory;
        m.runs.observe(&v, ARCHITECT);
        assert_eq!(score(&v, &m, "hq"), 0);
        v.rig.push(Seen {
            id: Some(id("buzzsaw").unwrap()),
            ..Default::default()
        });
        assert!(score(&v, &m, "hq") > 0);
    }

    #[test]
    fn retries_do_not_combine_unrelated_budgets_or_uncertain_results() {
        let mut m = Memory::default();
        let mut v = turn();
        m.runs.observe(&v, ARCHITECT);
        for (credits, clicks) in [(8, 1), (4, 3)] {
            v.runner.credits = credits;
            v.runner.clicks = clicks;
            m.runs.remember(&v, ARCHITECT, &v.offers[0]);
            append(&mut v, [start(), end(false)]);
            m.runs.observe(&v, ARCHITECT);
        }
        v.runner.credits = 8;
        assert!(score(&v, &m, "hq") > 0);
        for event in [RunEvent::Bid, RunEvent::Redirect] {
            m.runs.remember(&v, ARCHITECT, &v.offers[0]);
            append(&mut v, [start(), event, end(false)]);
            m.runs.observe(&v, ARCHITECT);
            assert!(score(&v, &m, "hq") > 0);
        }
        m.runs.remember(&v, ARCHITECT, &v.offers[0]);
        append(&mut v, [start(), end(false)]);
        v.run_event_count += v.run_events.len() as u64;
        m.runs.observe(&v, ARCHITECT);
        assert!(score(&v, &m, "hq") > 0);
    }

    #[test]
    fn starting_earlier_after_running_out_of_cash_only_helps_against_clickable_ice() {
        for (ice, can_retry) in [("palisade", false), ("eli_1_0", true)] {
            let mut v = turn();
            let mut m = Runs::default();
            v.servers[0].ice.push(Seen {
                id: Some(id(ice).unwrap()),
                rezzed: true,
                ..Default::default()
            });
            v.runner.clicks = 1;
            m.observe(&v, ARCHITECT);
            m.remember(&v, ARCHITECT, &v.offers[0]);
            v.runner.clicks = 0;
            v.runner.credits = 0;
            append(&mut v, [start(), end(false)]);
            m.observe(&v, ARCHITECT);
            v.runner.clicks = 4;
            v.runner.credits = 8;
            assert_eq!(
                !m.repeats_stop(&v, &v.servers[0], None, 1),
                can_retry,
                "{ice}"
            );
        }
    }

    #[test]
    fn a_public_shuffle_or_draw_reopens_a_retained_rd_card() {
        for shuffle in [true, false] {
            let mut v = turn();
            let mut m = Memory::default();
            v.central_runs.push("rd".into());
            m.runs.observe(&v, ARCHITECT);
            v.phase = "access";
            v.access_server = Some("rd".into());
            v.access_total = Some(1);
            v.focus = Some(Seen::default());
            m.runs.remember(
                &v,
                ARCHITECT,
                &Offer {
                    access: Some(AccessKind::Leave),
                    ..Default::default()
                },
            );
            v.phase = "action";
            m.runs.observe(&v, ARCHITECT);
            assert_eq!(score(&v, &m, "rd"), 0);
            if shuffle {
                v.corp_shuffles += 1;
            } else {
                v.corp.deck -= 1;
            }
            m.runs.observe(&v, ARCHITECT);
            assert!(score(&v, &m, "rd") > 0);
        }
    }

    #[test]
    fn only_removing_the_first_card_refreshes_plain_rd() {
        for (first, fresh) in [("leave", false), ("trash", true), ("steal", true)] {
            let mut v = turn();
            v.central_runs.push("rd".into());
            let mut m = Memory::default();
            m.runs.observe(&v, ARCHITECT);
            v.phase = "access";
            v.access_server = Some("rd".into());
            v.access_total = Some(2);
            for access in [first, "steal"] {
                v.focus = Some(Seen {
                    uid: access.into(),
                    ..Default::default()
                });
                m.runs.remember(
                    &v,
                    ARCHITECT,
                    &Offer {
                        access: Some(AccessKind::from_key(access).unwrap()),
                        ..Default::default()
                    },
                );
            }
            v.phase = "action";
            assert_eq!(score(&v, &m, "rd") > 0, fresh);
            assert!(m.runs.repeated(&v, "rd", 1, false, false));
            assert!(!m.runs.repeated(&v, "rd", ARCHITECT, false, true));
        }
    }
}
