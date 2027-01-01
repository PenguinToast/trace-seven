//! Resolve one simultaneous Runner trigger at a time. An installation or
//! counter prompt can suspend an opponent's action or an access. Both the
//! interrupted window and any unchosen sources must survive a checkpoint.
use super::{Choice, INVALID, Observer, Pending, active, ask, finish, install};
use crate::{
    Action, Effect, Event, EventRef, Game, Piece, Result, Side::Runner, Uid, effects::Task,
    resolution::Boundary,
};
use serde::{Deserialize, Serialize};
use trace7_cards::behavior::Damage;

mod swaps;
pub(crate) use swaps::{exchange, swap_ice};

/// Delayed text belongs to one invocation even when a copy leaves
/// play or is played again. The current zone cannot supply its old handle.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct Delayed {
    source: crate::Source,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) program: Option<Uid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<crate::Origin>,
    /// The program's own installation is the lifetime of this instruction.
    /// The granting identity or resource can be blanked or leave play.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) removal: Option<crate::InstallationId>,
}

impl Delayed {
    fn trigger(self, g: &Game, event: Event, subject: Option<Uid>) -> Option<Trigger> {
        let mut trigger = if let Some(target) = self.removal {
            // A single owner offers a choice of its expiring programs.
            // Keep separate owners in the normal simultaneous order.
            if event != Event::DelayedTurnEnd
                || target.in_rig(g).is_none()
                || g.runner_state
                    .delayed
                    .iter()
                    .filter(|d| d.source.uid == self.source.uid)
                    .find_map(|d| d.removal)
                    != Some(target)
            {
                return None;
            }
            Trigger::bound(g, self.source.uid, event, None)
        } else {
            let piece = g.piece(self.source.uid)?;
            Trigger::new(g, piece, event, self.program.or(subject))?
        };
        trigger.delayed = Some(self);
        Some(trigger)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Trigger {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    delayed: Option<Delayed>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    granted: Option<(crate::Source, crate::run::AccessGrant)>,
    pub(crate) binding: crate::triggers::Binding,
    pub source: Uid,
    pub event: Event,
    /// A card can use the same instruction for two different timing
    /// windows, such as the first steal or trash. Bind the actual window
    /// when the instruction is earned, before the subject can move.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    window: Option<Event>,
    /// A checkpoint may combine reactions with different lifetimes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encounter: Option<crate::run::EncounterOwner>,
    pub(crate) target: Option<Uid>,
    /// Simultaneous triggers can have distinct causes. Retain the event
    /// for this reaction while the player resolves its siblings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<EventRef>,
    /// A subset frozen by an older checkpoint. Newly created orders
    /// contain every matched source until the player resolves one.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub deferred: bool,
}

impl Trigger {
    pub fn window(&self) -> Event {
        self.window.unwrap_or(self.event)
    }

    pub fn order_window(&self) -> Option<crate::OrderWindow> {
        crate::OrderWindow::runner(self.event, self.window())
    }

    fn expired(&self, g: &Game) -> bool {
        if let Some((_, crate::run::AccessGrant::Breach(owner, _))) = self.granted {
            return !owner.is_live(g);
        }
        g.access_trigger_expired(self.event, self.target)
            || g.encounter_trigger_expired(self.window(), self.target, self.encounter)
    }

    pub(crate) fn ready(&self, g: &Game) -> bool {
        !self.deferred && !self.expired(g)
    }

    /// The guard controls whether this instruction can be offered. It is
    /// private save data, outside the original signed order contract.
    pub(crate) fn signed(&self) -> Self {
        Self {
            encounter: None,
            ..*self
        }
    }

    pub(crate) fn in_window(mut self, event: Event) -> Self {
        self.window = Some(event);
        self
    }

    pub fn original_source(&self) -> Option<crate::Source> {
        self.granted
            .map(|(s, _)| s)
            .or_else(|| self.delayed.map(|d| d.source))
    }

    pub(crate) fn receipts(&self) -> impl Iterator<Item = crate::Receipt> {
        self.parent.into_iter().flat_map(EventRef::receipts).chain(
            self.delayed
                .and_then(|d| d.play)
                .map(|o| crate::Receipt::Invocation(o.invocation)),
        )
    }

    /// Distinguish repeated instructions without disclosing the identity
    /// of a concealed target through an order caption or queued preview.
    pub fn public_subject<'g>(&self, g: &'g Game) -> Option<&'g Piece> {
        self.binding.part()?;
        g.public_piece(self.target?)
    }

    pub(crate) fn order(&self) -> Choice {
        match self.binding.part() {
            Some(id) => Choice::OrderPart(self.source, id),
            None => Choice::Order(self.source),
        }
    }

    pub(crate) fn new(g: &Game, p: &Piece, event: Event, target: Option<Uid>) -> Option<Self> {
        if !g.matches_subject(p, event, target) {
            return None;
        }
        // A printed subject can make a reaction ineligible. Do not offer
        // a slot in the simultaneous order when it binds no instructions.
        if let Some(uid) = target
            && let Some(subject) = g.piece(uid)
            && trace7_cards::effects_on(g.ability_print(p), event, target, Some(subject.id))
                .next()
                .is_none()
        {
            return None;
        }
        Some(Self::bound(g, p.uid, event, target))
    }

    fn bound(g: &Game, source: Uid, event: Event, target: Option<Uid>) -> Self {
        Self {
            binding: Default::default(),
            delayed: None,
            granted: None,
            source,
            event,
            window: None,
            encounter: crate::run::EncounterOwner::reaction(g, event, target),
            target,
            parent: None,
            deferred: false,
        }
    }

    pub(crate) fn breach(
        g: &Game,
        source: crate::Source,
        owner: crate::run::RunOwner,
        request: crate::run::BreachRequest,
    ) -> Self {
        Self {
            granted: Some((source, crate::run::AccessGrant::Breach(owner, request))),
            ..Self::bound(g, source.uid, Event::DelayedBreach, None)
        }
    }

    pub(crate) fn access(
        g: &Game,
        source: crate::Source,
        target: Uid,
        grant: crate::run::AccessGrant,
    ) -> Self {
        Self {
            granted: Some((source, grant)),
            ..Self::bound(g, source.uid, Event::DelayedCardAccess, Some(target))
        }
    }

    fn resolve(self, g: &mut Game) -> Result<()> {
        if self.expired(g) {
            return Ok(());
        }
        if self.event == Event::FirstFullBreak {
            g.piece_mut(self.source).ok_or(INVALID)?.used = Some(g.serial);
        }
        g.during_event(self.parent, |g| {
            if let Some((source, grant)) = self.granted {
                if source.uid != self.source {
                    return Err(INVALID);
                }
                return g.with_source(crate::Cause::CardOnly(source), |g| {
                    grant.resolve(g, source, self.target)
                });
            }
            if let Some(Delayed {
                source,
                removal: Some(_),
                ..
            }) = self.delayed
            {
                return g.with_source(crate::Cause::CardOnly(source), |g| {
                    g.effects(
                        Runner,
                        source.uid,
                        &[Effect::RunnerPile(
                            trace7_cards::selection::RunnerPile::ExpiringInstall,
                        )],
                    )
                });
            }
            g.schedule_trigger(
                self.source,
                self.event,
                self.target,
                None,
                self.delayed.and_then(|d| d.play).map_or(
                    crate::triggers::TriggerOrigin::Current,
                    crate::triggers::TriggerOrigin::Play,
                ),
            )
        })
    }
}

impl Game {
    pub(crate) fn delay_effect(&mut self, source: Uid, program: Option<Uid>) -> Result<()> {
        let card = crate::Source::from(self.piece(source).ok_or(INVALID)?);
        let play = self
            .queue
            .origin()
            .filter(|o| matches!(o.cause, crate::Cause::Play(p) if p.uid == source));
        self.runner_state.delayed.push(Delayed {
            source: card,
            program,
            play,
            removal: None,
        });
        Ok(())
    }

    pub(super) fn delay_removal(
        &mut self,
        source: Uid,
        target: crate::InstallationId,
    ) -> Result<()> {
        let source = self.piece(source).ok_or(INVALID)?.into();
        self.runner_state.delayed.push(Delayed {
            source,
            program: None,
            play: None,
            removal: Some(target),
        });
        Ok(())
    }

    /// Legacy leases only recorded the program. Those still resolve
    /// through the old discard-end trigger on the active card.
    pub(crate) fn removal_owner(&self, uid: Uid) -> Option<Uid> {
        self.runner_state
            .delayed
            .iter()
            .find_map(|d| d.removal.filter(|t| t.uid == uid).map(|_| d.source.uid))
    }

    /// The installed program keeps its obligation even if the identity
    /// that granted the install is no longer in the game.
    pub(crate) fn removal_source(&self, owner: Uid) -> Option<crate::Source> {
        self.runner_state.delayed.iter().find_map(|d| {
            (d.source.uid == owner && d.removal?.in_rig(self).is_some()).then_some(d.source)
        })
    }

    /// Includes siblings waiting below a decision made by another card.
    pub fn has_access_grant(&self) -> bool {
        self.runner_observers().any(|t| t.granted.is_some())
    }

    /// While the Runner orders a group the decision owns its occurrences.
    /// Choosing one returns the rest to their stack frame before it resolves.
    fn runner_observers(&self) -> impl Iterator<Item = &Trigger> {
        self.offered_runner_group()
            .iter()
            .chain(self.queue.iter().flat_map(Task::runner_observers))
    }

    pub(crate) fn offered_runner_group(&self) -> &[Trigger] {
        match self.runner_pending.as_ref() {
            Some(Pending::Order { remaining } | Pending::CounterRewards { remaining, .. }) => {
                remaining.as_slice()
            }
            _ => &[],
        }
    }

    /// A sibling can interrupt the order question. Its remaining instructions
    /// move back to the resolution stack until that sibling has finished.
    pub(crate) fn runner_modifier_active(
        &self,
        source: &Piece,
        modifier: trace7_cards::Modifier,
    ) -> bool {
        let Some(card) = self.ability_text(source) else {
            return false;
        };
        card.modifiers.contains(&modifier)
            && !card.triggers.iter().any(|activation| {
                if !activation.activates_modifiers() {
                    return false;
                }
                self.runner_observers()
                    .any(|t| t.source == source.uid && t.event == activation.on)
            })
    }

    pub(crate) fn pending_trigger_receipts(&self) -> impl Iterator<Item = crate::Receipt> + '_ {
        let reveal = match self.runner_pending.as_ref() {
            Some(Pending::Searched { reveal, .. }) => *reveal,
            _ => None,
        };
        reveal
            .into_iter()
            .flat_map(EventRef::receipts)
            .chain(
                self.offered_runner_group()
                    .iter()
                    .flat_map(Trigger::receipts),
            )
            .chain(
                self.runner_state
                    .delayed
                    .iter()
                    .filter_map(|d| Some(crate::Receipt::Invocation(d.play?.invocation))),
            )
    }
}

pub(super) fn run_start(g: &mut Game) -> Result<()> {
    let first_rd = g.run.as_ref().is_some_and(|r| r.server == "rd")
        && g.this_turn
            .ran
            .servers()
            .iter()
            .filter(|s| s.as_str() == "rd")
            .count()
            == 1;
    let mut pending: Vec<_> = active(g)
        .filter_map(|p| {
            let triggered = |event| Trigger::new(g, p, event, None);
            triggered(Event::RunStarted)
                .or_else(|| {
                    if g.this_turn.ran.len() == 1 {
                        triggered(Event::FirstRunStarted)
                    } else {
                        None
                    }
                })
                .or_else(|| {
                    if first_rd {
                        triggered(Event::FirstRdRun)
                    } else {
                        None
                    }
                })
        })
        .collect();
    if let Some(p) = g
        .run
        .as_ref()
        .and_then(|r| r.source)
        .and_then(|uid| g.piece(uid))
    {
        pending.extend(Trigger::new(g, p, Event::OwnRunStarted, None));
    }
    queue(g, pending)
}

impl Delayed {
    fn observes(self, event: Event) -> bool {
        self.removal.is_none()
            && crate::definition(self.source.print)
                .is_some_and(|d| d.triggers.iter().any(|t| t.on == event))
    }
}

impl super::State {
    pub(crate) fn has_agenda_grant(&self) -> bool {
        self.delayed
            .iter()
            .any(|d| d.observes(Event::DelayedAgendaAccess))
    }

    pub(crate) fn access_removal(&self, print: crate::PrintId) -> Option<crate::Source> {
        self.access_removals
            .iter()
            .find_map(|&(id, source)| (id == print).then_some(source))
    }

    pub(crate) fn repeated_access_sources(&self) -> impl Iterator<Item = Uid> + '_ {
        self.delayed
            .iter()
            .filter(|d| d.observes(Event::DelayedCardAccess))
            .map(|d| d.source.uid)
    }
}

impl Game {
    /// Earlier checkpoints saved only the physical event, without its
    /// invocation. Never infer a play from the current recording scope.
    pub(crate) fn import_delayed_access(&mut self) -> Result<()> {
        let old = std::mem::take(&mut self.runner_state.legacy_access);
        if old.is_empty()
            || self
                .runner_state
                .repeated_access_sources()
                .eq(old.iter().copied())
        {
            return Ok(());
        }
        if self.runner_state.repeated_access_sources().next().is_some() {
            return Err("Inconsistent access effects");
        }
        for uid in old {
            let grant = Delayed {
                source: self.piece(uid).ok_or(INVALID)?.into(),
                program: None,
                removal: None,
                play: None,
            };
            if !grant.observes(Event::DelayedCardAccess) {
                return Err(INVALID);
            }
            self.runner_state.delayed.push(grant);
        }
        Ok(())
    }
}

/// All Runner reactions to beginning this access share one order. A first
/// agenda consumes its one-shot grant at matching. A turn-long grant can
/// trigger again even after the event leaves the heap (CR 9.6.13b).
pub(crate) fn access_reactions(g: &mut Game, uid: Uid, agenda: bool) -> Vec<Trigger> {
    let mut pending = Vec::new();
    if agenda {
        pending.extend(g.agenda_hosts(uid).filter_map(|source| {
            Trigger::new(g, g.piece(source)?, Event::AgendaAccessed, Some(uid))
        }));
    }
    if !g.runner_state.delayed.is_empty() {
        let in_archives = g.corp.discard.iter().any(|p| p.uid == uid);
        for grant in std::mem::take(&mut g.runner_state.delayed) {
            if agenda && let Some(t) = grant.trigger(g, Event::DelayedAgendaAccess, Some(uid)) {
                pending.push(t);
                continue;
            }
            if !in_archives {
                pending.extend(grant.trigger(g, Event::DelayedCardAccess, Some(uid)));
            }
            g.runner_state.delayed.push(grant);
        }
    }
    pending
}

impl Game {
    /// A paid-window preview must see every occurrence in the eventual
    /// order, even when only one of them would ask a question.
    pub(crate) fn runner_end_triggers(&self) -> impl Iterator<Item = Trigger> {
        let runner_turn = self.active == Runner;
        let delayed = self
            .runner_state
            .delayed
            .iter()
            .filter_map(|d| d.trigger(self, Event::DelayedTurnEnd, None));
        let heap = (runner_turn && self.this_turn.successful.len() >= 3 && !self.heap_locked())
            .then_some(&self.runner.discard)
            .into_iter()
            .flatten()
            .filter_map(|p| Trigger::new(self, p, Event::ThreeSuccessesFromHeap, None));
        let rig = active(self).flat_map(move |p| {
            [
                runner_turn.then_some(Event::DiscardEnded),
                (runner_turn && self.this_turn.trashed_corp).then_some(Event::TurnEndedAfterTrash),
                (p.used == Some(self.serial)).then_some(Event::CreditSpentTurnEnded),
                (p.installed == self.serial).then_some(Event::InstallationTurnEnded),
            ]
            .into_iter()
            .flatten()
            .filter_map(move |event| Trigger::new(self, p, event, None))
        });
        delayed.chain(heap).chain(rig)
    }

    /// A delayed choice of ice can react even after its event has left
    /// play. Both the paid-window preview and the live rez see it.
    pub(crate) fn runner_ice_rez_triggers(
        &self,
        ice: Uid,
        first: bool,
    ) -> impl Iterator<Item = Trigger> {
        let installed = active(self).filter_map(move |p| {
            let matching = |event| Trigger::new(self, p, event, Some(ice));
            matching(Event::IceRezzed)
                .or_else(|| first.then(|| matching(Event::FirstIceRezzed)).flatten())
                .or_else(|| {
                    (p.host == Some(ice))
                        .then(|| matching(Event::HostRezzed))
                        .flatten()
                })
        });
        let chosen = self
            .runner_state
            .turn_effects
            .rez_observers
            .iter()
            .filter(move |&&(_, target)| target == ice)
            .filter_map(move |&(source, _)| {
                Trigger::new(self, self.piece(source)?, Event::ChosenIceRezzed, Some(ice))
            });
        installed.chain(chosen)
    }
}

pub(super) fn end_triggers(g: &mut Game) -> Result<()> {
    let pending = g.runner_end_triggers().collect();
    // The program picker still needs each original owner after a save.
    // Leaving play retires a program's binding, including on removal.
    g.runner_state.delayed.retain(|d| d.removal.is_some());
    queue(g, pending)
}

/// One physical rez is one simultaneous window, including first-rez cards.
pub(crate) fn ice_rezzed(g: &mut Game, ice: Uid, first: bool) -> Result<()> {
    let pending = g.runner_ice_rez_triggers(ice, first).collect();
    queue(g, pending)
}

// A payment is atomic. Capture the active sources now, resolve them once the
// entire cost has been paid, and skip any source that has since left play.
pub(super) fn on_payment(g: &mut Game, event: Event) {
    let pending: Vec<_> = active(g)
        .filter_map(|p| Trigger::new(g, p, event, None))
        .collect();
    if let Some(batch) = g.top_cost_mut() {
        batch.collect(pending);
    } else if !pending.is_empty() {
        g.queue.push(Task::RunnerTriggers(pending));
    }
}

pub fn notify(g: &mut Game, event: Event) -> Result<()> {
    notify_on(g, event, None)
}

pub(crate) fn bypassed(g: &mut Game) -> Result<()> {
    if let Some(uid) = g.run.as_ref().and_then(|r| r.ice) {
        g.trigger(uid, Event::IceBypassed)?;
    }
    let pending = g
        .runner
        .discard
        .iter()
        .filter_map(|p| Trigger::new(g, p, Event::BypassFromHeap, None))
        .collect::<Vec<_>>();
    let mut pending = pending;
    if let Some(uid) = g
        .run
        .as_ref()
        .and_then(|r| r.ice)
        .filter(|&id| g.can_derez(id))
    {
        pending.extend(
            active(g).filter_map(|p| Trigger::new(g, p, Event::BypassedRezzedIce, Some(uid))),
        );
    }
    queue(g, pending)
}

/// An access without a steal or trash still holds the original inspection
/// while the Runner resolves any simultaneous access-end abilities.
pub(crate) fn access_left(g: &mut Game, uid: Uid) -> Result<bool> {
    if g.corp.discard.iter().any(|p| p.uid == uid) {
        return Ok(false);
    }
    let priced = g.piece(uid).is_some_and(|p| p.id.card().trash.is_some());
    let rd = g.corp.deck.iter().any(|p| p.uid == uid);
    let mut pending = Vec::new();
    for p in active(g) {
        pending.extend(Trigger::new(g, p, Event::LeftOutsideArchives, Some(uid)));
        if priced {
            pending.extend(Trigger::new(g, p, Event::LeftTrashableCard, Some(uid)));
        }
        if rd {
            pending.extend(Trigger::new(g, p, Event::LeftRdCard, Some(uid)));
        }
    }
    if pending.is_empty() {
        return Ok(false);
    }
    g.defer_access_end(uid);
    queue(g, pending)?;
    Ok(true)
}

pub(crate) fn access_trash(g: &mut Game, uid: Uid, priced: bool) -> Vec<Trigger> {
    let first = g.runner_state.access_trash.replace(g.serial) != Some(g.serial);
    let mut pending = Vec::new();
    for p in active(g) {
        pending.extend(Trigger::new(g, p, Event::AccessTrash, Some(uid)));
        if first && priced {
            pending.extend(Trigger::new(g, p, Event::FirstPricedAccessTrash, Some(uid)));
        }
        if first && p.used != Some(g.serial) {
            pending.extend(Trigger::new(g, p, Event::FirstAccessTrash, Some(uid)));
        }
    }
    let serial = g.serial;
    for t in pending
        .iter()
        .filter(|t| t.event == Event::FirstAccessTrash)
    {
        if let Some(p) = g.piece_mut(t.source) {
            p.used = Some(serial);
        }
    }
    pending
}

pub(crate) fn derezzed(g: &mut Game, uid: Uid, by_runner: bool) -> Result<()> {
    let first = by_runner
        && g.piece(uid)
            .is_some_and(|p| p.id.card().kind == crate::Kind::Ice)
        && g.runner_state.this_turn.derezzed_ice.replace(g.serial) != Some(g.serial);
    let mut pending = Vec::new();
    for p in active(g) {
        if first {
            pending.extend(Trigger::new(g, p, Event::FirstRunnerDerezIce, Some(uid)));
        }
        if p.host == Some(uid) {
            pending.extend(Trigger::new(g, p, Event::HostDerezzed, Some(uid)));
        }
    }
    queue(g, pending)
}

/// A single pass can simultaneously satisfy a host and a run condition.
/// Offer the Runner one timing window, preserving installed source order.
pub(crate) fn notify_host(g: &mut Game, event: Event, host: Uid) -> Result<()> {
    let pending = active(g)
        .filter(|p| p.host == Some(host))
        .filter_map(|p| Trigger::new(g, p, event, Some(host)))
        .collect();
    queue(g, pending)
}

/// Gather pass reactions from the same physical pass into one window.
pub(crate) fn passed_ice(
    g: &mut Game,
    pass: crate::run::at_pass::Passage,
    special: Option<Event>,
    first_broken_outer: bool,
) -> Result<()> {
    let ice = pass.ice();
    // A single pass opens a single ordering window, including the hosted
    // programs on this particular piece and all qualifying global reactions.
    let mut pending = Vec::new();
    if g.claim_identity_occurrence(Runner, Event::FirstIcePassed, Some(ice))
        .is_some()
    {
        pending.extend(Trigger::new(
            g,
            &g.runner.identity,
            Event::FirstIcePassed,
            Some(ice),
        ));
    }
    for p in active(g) {
        let bind = |event| Trigger::new(g, p, event, Some(ice));
        if p.host == Some(ice) {
            pending.extend(bind(Event::HostPassed));
        }
        if first_broken_outer {
            pending.extend(bind(Event::FirstBrokenOuterPassed));
        }
        pending.extend(special.and_then(bind));
        if crate::run::at_pass::central_at_depth(g, ice) {
            pending.extend(bind(Event::PassedRezzedAtCentralDepth));
        }
        if pass.encountered() {
            pending.extend(bind(Event::PassedIce));
        }
    }
    if let Some(source) = g
        .run
        .as_ref()
        .and_then(|r| r.source)
        .and_then(|uid| g.piece(uid))
        && let Some(t) = Trigger::new(g, source, Event::OwnPassInReach, Some(ice))
        && crate::run::instructions::in_reach(g, ice).is_some()
    {
        pending.push(t);
    }
    for trigger in &mut pending {
        *trigger = trigger.in_window(Event::PassedIce);
    }
    queue(g, pending)
}

pub(crate) fn notify_on(g: &mut Game, event: Event, subject: Option<Uid>) -> Result<()> {
    if event == Event::EncounteredIce {
        return queue(g, encounter_triggers(g, subject));
    }
    let mut pending = Vec::new();
    let mut split = false;
    for p in active(g) {
        let Some(trigger) = Trigger::new(g, p, event, subject) else {
            continue;
        };
        if event == Event::TurnStarted {
            let parts = g.split_start(p);
            if !parts.is_empty() {
                split |= parts.len() > 1;
                pending.extend(parts.iter().map(|part| Trigger {
                    event: part.event,
                    ..trigger
                }));
                continue;
            }
        }
        pending.push(trigger);
    }
    if split {
        g.separate_turn_triggers(Runner);
    }
    if event == Event::Purged {
        pending.extend(
            g.hosted
                .iter()
                .filter(|p| p.is_condition() && p.id.card().side == Runner)
                .filter_map(|p| Trigger::new(g, p, event, subject)),
        );
    }
    if event == Event::HqAccessCount
        && !g.runner.discard.is_empty()
        && let Some(source) = g
            .run
            .as_ref()
            .filter(|r| crate::run::remaining(g) > 0 && r.server == "hq")
            .and_then(|r| r.source)
            .and_then(|uid| g.piece(uid))
        && let Some(consumer) = Trigger::new(g, source, Event::OwnHqAccessCount, None)
    {
        // The run source uses the final quota. Queue it below all adjustments
        // so even an explicit order cannot spend the initial quota early.
        if pending.is_empty() {
            pending.push(consumer);
        } else {
            g.queue.push(Task::RunnerTriggers(vec![consumer]));
        }
    }
    if event == Event::TurnStarted && !g.heap_locked() {
        pending.extend(
            g.runner
                .discard
                .iter()
                .filter_map(|p| Trigger::new(g, p, Event::StartFromHeap, None))
                .map(|trigger| trigger.in_window(event)),
        );
    }
    if event == Event::TurnStarted && g.runner.credits == 0 && !g.heap_locked() {
        pending.extend(
            g.runner
                .discard
                .iter()
                .filter_map(|p| Trigger::new(g, p, Event::BrokeAtStartFromHeap, None))
                .map(|trigger| trigger.in_window(event)),
        );
    }
    if event == Event::Scored && !g.heap_locked() {
        pending.extend(
            g.runner
                .discard
                .iter()
                .filter_map(|p| Trigger::new(g, p, Event::ScoreFromHeap, subject)),
        );
    }
    queue(g, pending)
}

/// Conditions on one encounter select instructions within the same timing
/// window. Keep the individual event for card callbacks and saved choices.
pub(crate) fn encounter_triggers(g: &Game, ice: Option<Uid>) -> Vec<Trigger> {
    let mut pending = Vec::new();
    let run = g.run.as_ref();
    let first = g
        .active_run()
        .is_some_and(|r| r.run_effects().encounters == 1);
    let after_rez = run.is_some_and(|r| ice.is_some_and(|id| r.rezzed_on_approach.contains(&id)));
    for p in active(g) {
        if ice.is_some() && p.host == ice {
            pending.extend(Trigger::new(g, p, Event::HostEncountered, ice));
        }
        pending.extend(Trigger::new(g, p, Event::EncounteredIce, ice));
        if first {
            pending.extend(Trigger::new(g, p, Event::FirstEncounterThisRun, ice));
        }
        if after_rez {
            pending.extend(Trigger::new(g, p, Event::EncounterAfterRez, ice));
        }
    }
    if let Some(source) = g.attack_source().and_then(|uid| g.piece(uid)) {
        pending.extend(Trigger::new(g, source, Event::OwnEncounter, ice));
        if first {
            pending.extend(Trigger::new(g, source, Event::OwnFirstEncounter, ice));
        }
    }
    if !g.heap_locked() {
        pending.extend(
            g.runner
                .discard
                .iter()
                .filter_map(|p| Trigger::new(g, p, Event::EncounterFromHeap, ice)),
        );
    }
    pending
}

/// Encounter-end abilities match once per installed source, even on a
/// partial break or a subroutine that ends the run.
pub(crate) fn after_break(g: &mut Game) -> Result<()> {
    let run = g.run.as_ref().ok_or(INVALID)?;
    let pending = active(g)
        .filter(|p| run.subs.iter().any(|row| row.broken_by(p.uid)))
        .filter_map(|p| Trigger::new(g, p, Event::EncounterEndedAfterBreak, run.ice))
        .collect();
    let advanced = run.advanced_before_removal.or_else(|| {
        run.ice
            .filter(|&id| g.piece(id).is_some_and(|p| g.advancement(p) > 0))
    });
    if let Some(ice) = run.ice
        && run.subs.iter().any(|row| row.broken)
    {
        g.trigger_ice_roots(ice, Event::BrokenIceEncounterEndedHere)?;
    }
    g.trigger_rezzed_roots(Event::EncounterFinished)?;
    if let Some(uid) = advanced {
        g.first_identity_trigger(Event::FirstAdvancedEncounterEnded, Some(uid))?;
    }
    queue(g, pending)
}

pub(super) fn full_break(g: &mut Game, source: Option<Uid>, first_host: Option<Uid>) -> Result<()> {
    let first = super::first_full_break(g);
    let outer = g
        .run
        .as_ref()
        .filter(|r| !r.is_interruption())
        .and_then(|r| {
            g.server(&r.server)?
                .ice
                .last()
                .filter(|p| Some(p.uid) == r.ice)
        })
        .map(|p| p.uid)
        .filter(|_| g.runner_state.this_turn.outer_broken.replace(g.serial) != Some(g.serial));
    let mut pending = Vec::new();
    if let Some(r) = &g.run
        && !r.break_history().matched_break
        && let Some(event) = r.effect_owner().source.and_then(|id| g.piece(id))
        && let Some(class) =
            crate::definition(event.id).and_then(|d| d.run_notes.first_matching_break)
        && let Some(ice) = r.ice.and_then(|id| g.piece(id))
        && class.subtype().is_none_or(|kind| g.ice_has_type(ice, kind))
        && let Some(t) = Trigger::new(g, event, Event::OwnFirstMatchingBreak, Some(ice.uid))
    {
        pending.push(t);
        g.run
            .as_mut()
            .ok_or(INVALID)?
            .break_history_mut()
            .matched_break = true;
    }
    // When one activation breaks every row, both events open a single
    // reaction window. A paid choice from either group may change the other.
    if let Some(ice) = first_host {
        pending.extend(
            active(g)
                .filter(|p| p.host == Some(ice))
                .filter_map(|p| Trigger::new(g, p, Event::FirstHostBreak, Some(ice))),
        );
    }
    for p in active(g) {
        if source == Some(p.uid) {
            if p.used != Some(g.serial) {
                pending.extend(Trigger::new(g, p, Event::FirstFullBreak, source));
            }
            pending.extend(Trigger::new(g, p, Event::FullBreak, source));
        }
        pending.extend(Trigger::new(g, p, Event::FullBreakObserved, source));
        if let Some(ice) = outer {
            pending.extend(Trigger::new(g, p, Event::FirstFullOuterBreak, Some(ice)));
        }
        if first {
            pending.extend(Trigger::new(g, p, Event::FirstFullBreakObserved, source));
        }
    }
    queue(g, pending)
}

/// Facts fixed when a new installation enters play. The receipt is
/// optional even when every rule consequence still applies.
pub(super) struct Installation {
    pub uid: Uid,
    pub from: crate::Location,
    pub sponsor: Option<Uid>,
    pub first_of_kind: bool,
    pub first_install: bool,
    pub fee: i16,
    pub receipt: Option<EventRef>,
}

pub(super) fn installed(g: &mut Game, facts: Installation) -> Result<()> {
    let Installation {
        uid,
        from,
        sponsor,
        first_of_kind,
        first_install,
        fee,
        receipt,
    } = facts;
    let p = g.rig.last().filter(|p| p.uid == uid).ok_or(INVALID)?;
    let virus = p.id.card().kind == crate::Kind::Program && p.id.card().has_subtype("virus");
    let first_virus =
        virus && !std::mem::replace(&mut g.runner_state.this_turn.installed_virus, true);
    let equipment = matches!(
        p.id.card().kind,
        crate::Kind::Program | crate::Kind::Hardware
    );
    let from_heap = from == crate::Location::Discard;
    let companion = p.id.card().has_subtype("companion")
        && g.runner_state.this_turn.companion.replace(g.serial) != Some(g.serial);
    let from_grip = from == crate::Location::Hand;
    let first_grip_program = p.id.card().kind == crate::Kind::Program
        && from_grip
        && g.active == Runner
        && g.runner_state.this_turn.grip_program.replace(g.serial) != Some(g.serial);
    let technology = super::install::technology(p.id);
    let free = fee == 0 && !g.runner.deck.is_empty();
    let paid_print = p.id.card().cost.unwrap_or_default() > 0 && !g.runner_state.delayed.is_empty();
    let identity = Trigger::new(g, &g.runner.identity, Event::RunnerCardInstalled, Some(uid));
    // A lone install has the same card-defined eligibility as a simultaneous
    // install. Only the ordering menu can be skipped.
    let own = |event| {
        Trigger::new(g, p, event, Some(uid)).map(|t| Trigger {
            parent: receipt,
            ..t
        })
    };
    let installed = own(Event::Installed);
    // Only the installed copy's own opening balance belongs to its install.
    // Keep the link on that trigger across simultaneous choices and saves.
    let mut pending = Vec::new();
    pending.extend(installed);
    pending.extend(identity);
    if paid_print {
        for &delayed in &g.runner_state.delayed {
            pending.extend(delayed.trigger(g, Event::NonzeroCostInstall, Some(uid)));
        }
    }
    if from_heap {
        pending.extend(own(Event::InstalledSelfFromHeap));
    }
    if let Some(sponsor) = sponsor.and_then(|source| g.piece(source)) {
        pending.extend(Trigger::new(g, sponsor, Event::SponsoredInstall, Some(uid)));
    }
    let mobile =
        p.id.card().has_subtype("caissa") && super::hosting::targets(g, uid).next().is_some();
    for q in active(g) {
        if free {
            pending.extend(Trigger::new(g, q, Event::ZeroCreditInstall, Some(uid)));
        }
        if p.host == Some(q.uid) {
            pending.extend(Trigger::new(g, q, Event::HostedCardInstalled, Some(uid)));
            if p.id.card().kind == crate::Kind::Program {
                pending.extend(Trigger::new(g, q, Event::HostedProgramInstalled, Some(uid)));
            }
        }
        if g.matches_trigger(q, Event::HostedAiAfterInstall)
            && g.rig
                .iter()
                .any(|child| child.host == Some(q.uid) && g.is_ai(child))
        {
            pending.extend(Trigger::new(g, q, Event::HostedAiAfterInstall, Some(uid)));
        }
        if first_install {
            pending.extend(Trigger::new(g, q, Event::FirstRunnerInstall, Some(uid)));
        }
        if mobile {
            pending.extend(Trigger::new(g, q, Event::MobileProgramInstalled, Some(uid)));
        }
        if companion {
            // The same first-companion ability can instead be earned in
            // the spend window. Here it shares the install timing point.
            pending.extend(
                Trigger::new(g, q, Event::FirstCompanion, Some(uid))
                    .map(|t| t.in_window(Event::RunnerCardInstalled)),
            );
        }
        if from_heap {
            pending.extend(Trigger::new(g, q, Event::HeapInstalled, Some(uid)));
        }
        if first_grip_program {
            pending.extend(Trigger::new(
                g,
                q,
                Event::FirstGripProgramInstalled,
                Some(uid),
            ));
        }
        if first_of_kind {
            let event = if p.id.card().kind == crate::Kind::Program {
                Event::FirstProgramInstalled
            } else {
                Event::FirstHardwareInstalled
            };
            pending.extend(Trigger::new(g, q, event, Some(uid)));
        }
        if virus {
            pending.extend(Trigger::new(g, q, Event::VirusInstalled, Some(uid)));
        }
        if first_virus {
            pending.extend(Trigger::new(g, q, Event::FirstVirusInstalled, Some(uid)));
        }
        if equipment {
            pending.extend(Trigger::new(g, q, Event::EquipmentInstalled, Some(uid)));
            if p.id.card().has_subtype("icebreaker") {
                pending.extend(Trigger::new(g, q, Event::BreakerInstalled, Some(uid)));
                if !g.is_ai(p) {
                    pending.extend(Trigger::new(g, q, Event::NonAiBreakerInstalled, Some(uid)));
                }
            }
        }
        if p.id.card().kind == crate::Kind::Hardware {
            pending.extend(Trigger::new(g, q, Event::HardwareInstalled, Some(uid)));
            if from_grip {
                pending.extend(Trigger::new(g, q, Event::GripHardwareInstalled, Some(uid)));
            }
        }
    }
    let matched = g.chosen_type == Some(p.id.card().kind) && p.faceup;
    if p.id.card().kind == crate::Kind::Program
        && p.id.card().has_subtype("icebreaker")
        && g.runner_state.this_turn.played_run != Some(g.serial)
    {
        g.scored_reactions(Event::FirstRunOrBreaker, false)?;
    }
    if matched {
        g.first_identity_trigger(Event::MatchingRunnerCard, Some(uid))?;
    }
    if from_heap {
        g.scored_reactions(Event::HeapInstalled, false)?;
    }
    if technology {
        g.trigger_rezzed_roots(Event::TechnologyInstalled)?;
    }
    queue(g, pending)
}

/// Capture copies now. Installing a new observer during this event
/// cannot make it eligible when the event leaves play.
pub(crate) fn after_first_event(g: &mut Game, source: Uid) {
    if !g.runner_state.this_turn.event_played {
        let triggers: Vec<_> = active(g)
            .filter_map(|p| Trigger::new(g, p, Event::AfterFirstEvent, Some(source)))
            .collect();
        if !triggers.is_empty() {
            g.queue.push(Task::RunnerTriggers(triggers));
        }
    }
}

pub(crate) fn played(g: &mut Game, source: Uid) -> Result<()> {
    g.named_runner_card(source)?;
    if g.chosen_type == Some(crate::Kind::Event) {
        g.first_identity_trigger(Event::MatchingRunnerCard, Some(source))?;
    }
    let run_event = g
        .piece(source)
        .is_some_and(|p| p.id.card().has_subtype("run"));
    let first_run =
        run_event && g.runner_state.this_turn.played_run.replace(g.serial) != Some(g.serial);
    if first_run {
        g.scored_reactions(Event::FirstRunOrBreaker, false)?;
    }
    let first = !std::mem::replace(&mut g.runner_state.this_turn.event_played, true);
    if first {
        g.trigger_current(crate::Side::Corp, Event::FirstEventPlayed)?;
    }
    observe(
        g,
        &[
            first.then_some(Event::FirstEventPlayed),
            first_run.then_some(Event::FirstRunEventPlayed),
            run_event.then_some(Event::RunEventPlayed),
        ],
    )
}

/// A single trash may qualify as a cost and as the first qualifying
/// occurrence for several observers. Give them one ordering decision.
pub(crate) fn observe(g: &mut Game, events: &[Option<Event>]) -> Result<()> {
    if events.iter().all(Option::is_none) {
        return Ok(());
    }
    let mut pending = Vec::new();
    collect_observers(g, events, None, &mut pending);
    queue(g, pending)
}

// A simultaneous trash collects one trigger per affected card, retaining
// each physical movement as its cause across optional prompts and restores.
pub(crate) fn collect_observers(
    g: &Game,
    events: &[Option<Event>],
    parent: Option<EventRef>,
    pending: &mut Vec<Trigger>,
) {
    collect_observers_with(g, events, parent, |_| None, pending);
}

pub(crate) fn collect_observers_with(
    g: &Game,
    events: &[Option<Event>],
    parent: Option<EventRef>,
    subject: impl Fn(Event) -> Option<Uid>,
    pending: &mut Vec<Trigger>,
) {
    for p in active(g) {
        for &event in events.iter().flatten() {
            if let Some(mut trigger) = Trigger::new(g, p, event, subject(event)) {
                if event == Event::FirstInterference {
                    trigger = trigger.in_window(Event::RunnerTrashedCorp);
                }
                trigger.parent = parent;
                pending.push(trigger);
            }
        }
    }
}

pub(crate) enum TrashBatch<'a> {
    Cards(Option<crate::Side>, &'a [(Uid, Option<EventRef>)]),
    Damage {
        kind: Damage,
        actor: crate::Side,
        hit: Option<EventRef>,
        losses: &'a [Uid],
    },
}

impl TrashBatch<'_> {
    /// The physical order is independent of the final destination and
    /// remains identical when the journal is disabled.
    fn movements(&self) -> impl ExactSizeIterator<Item = (Uid, Option<EventRef>)> + '_ {
        let count = match self {
            Self::Cards(_, cards) => cards.len(),
            Self::Damage { losses, .. } => losses.len(),
        };
        (0..count).map(|i| match self {
            Self::Cards(_, cards) => cards[i],
            Self::Damage { hit, losses, .. } => (losses[i], *hit),
        })
    }
}

pub(crate) fn trash_reactions(g: &mut Game, start: usize, batch: TrashBatch<'_>) -> Result<()> {
    let (damage, actor, hit) = match batch {
        TrashBatch::Damage {
            kind, actor, hit, ..
        } => (Some(kind), Some(actor), hit),
        TrashBatch::Cards(actor, _) => (None, actor, None),
    };
    // Match the damage and every card it trashed in one timing window.
    // Record occurrences before matching so all observers see the same facts.
    if damage == Some(Damage::Meat) {
        g.runner_state.this_turn.suffered_meat = Some(g.serial);
    }
    let first_core = damage == Some(Damage::Core)
        && g.runner_state.this_turn.first_core.replace(g.serial) != Some(g.serial);
    let genetics = if damage.is_some() {
        g.runner_state.this_turn.damage_hits =
            g.runner_state.this_turn.damage_hits.saturating_add(1);
        super::genetics(g, g.runner_state.this_turn.damage_hits)
    } else {
        false
    };
    let mut heap = g.runner.discard[start..].iter().peekable();
    let first = batch.movements().len() > 0
        && g.runner_state
            .this_turn
            .first_trash
            .as_ref()
            .is_none_or(|(turn, _)| *turn != g.serial);
    if first {
        let cards = batch.movements().map(|(id, _)| id).collect();
        g.runner_state.this_turn.first_trash = Some((g.serial, cards));
    }
    // Each occurrence matches the trashed card first, then its observers.
    // A once-per-batch observer follows the first card, not the entire batch.
    let mut pending = Vec::new();
    for (index, (uid, movement)) in batch.movements().enumerate() {
        // A replacement changes the destination, not the fact that a
        // particular card was trashed from the grip or stack.
        let entered_heap = heap.next_if(|p| p.uid == uid);
        let p = entered_heap
            .or_else(|| g.runner.removed.iter().find(|p| p.uid == uid))
            .ok_or("Missing trashed card")?;
        let before = pending.len();
        pending.extend(Trigger::new(g, p, Event::GripOrDeckTrash, None));
        if actor == Some(Runner) && p.id.card().kind == crate::Kind::Hardware {
            pending.extend(active(g).filter_map(|observer| {
                Trigger::new(g, observer, Event::RunnerTrashedHardware, Some(p.uid))
            }));
        }
        if matches!(
            p.id.card().kind,
            crate::Kind::Hardware | crate::Kind::Program
        ) && g.runner_state.this_turn.equipment_trashed.replace(g.serial) != Some(g.serial)
        {
            pending.extend(
                active(g)
                    .filter_map(|q| Trigger::new(g, q, Event::FirstEquipmentTrashed, Some(p.uid))),
            );
        }
        if entered_heap.is_some() && matches!(damage, Some(Damage::Net | Damage::Meat)) {
            pending.extend(Trigger::new(g, p, Event::NetOrMeatDamageTrash, None));
        }
        if !g.runner_state.this_turn.event_trashed && p.id.card().kind == crate::Kind::Event {
            g.runner_state.this_turn.event_trashed = true;
            pending.extend(
                active(g).filter_map(|p| Trigger::new(g, p, Event::FirstEventTrashed, None)),
            );
        }
        if first && index == 0 {
            pending.extend(
                active(g).filter_map(|p| Trigger::new(g, p, Event::FirstGripOrStackTrash, None)),
            );
        }
        for trigger in &mut pending[before..] {
            trigger.parent = movement;
        }
    }
    // The damage occurrence follows the trash occurrences, in active-card
    // order. Previously resolving a trash response could skip this choice.
    if damage.is_some() {
        let before = pending.len();
        for source in active(g) {
            pending.extend(Trigger::new(g, source, Event::DamageSuffered, None));
            if first_core {
                pending.extend(Trigger::new(g, source, Event::FirstCore, None));
            }
            if genetics {
                pending.extend(Trigger::new(g, source, Event::GeneticsDamage, None));
            }
        }
        for trigger in &mut pending[before..] {
            trigger.parent = hit;
        }
    }
    queue(g, pending)
}

fn host_conditions(g: &Game) -> impl Iterator<Item = Trigger> + '_ {
    g.rig.iter().filter_map(|p| {
        let host = super::virus::vulnerable_host(g, p)?;
        Trigger::new(g, p, Event::HostThreshold, Some(host))
    })
}

/// Operation costs can change the strength of a host, and the operation
/// itself may immediately change it again. Schedule that threshold now,
/// before resolving the text, without checking end-of-batch conditions.
pub(crate) fn check_host_costs(g: &mut Game) -> Result<()> {
    if g.rig.iter().any(|p| p.host.is_some()) {
        queue(g, Vec::new())?;
    }
    Ok(())
}

/// Strength can fall in a paid window without an event being emitted.
pub(crate) fn enforce_hosts(g: &mut Game) -> Result<bool> {
    let mut pending: Vec<_> = host_conditions(g).collect();
    // One checkpoint for the whole batch, after the last card leaves
    // the grip and any immediate replenishment has resolved.
    if std::mem::take(&mut g.runner_state.check_grip) && g.runner.hand.is_empty() {
        pending.extend(active(g).filter_map(|p| Trigger::new(g, p, Event::GripEmptied, None)));
    }
    // Becoming tagged need not involve taking a tag. Recheck at the
    // checkpoint, after any pending install or protection has finished.
    if g.is_tagged() {
        pending.extend(active(g).filter_map(|p| Trigger::new(g, p, Event::WhileTagged, None)));
    }
    // Pool accounting is only needed for boards with an active observer.
    let mut full = None;
    for p in active(g) {
        if let Some(t) = Trigger::new(g, p, Event::MemoryFull, Some(p.uid))
            && *full.get_or_insert_with(|| super::unused_memory(g) <= 0)
        {
            pending.push(t);
        }
    }
    if pending.is_empty() {
        return Ok(false);
    }
    queue(g, pending)?;
    Ok(true)
}

impl Game {
    pub fn ordered_runner_trigger(&self, choice: &Choice) -> Option<&Trigger> {
        let Pending::Order { remaining } = self.runner_pending.as_ref()? else {
            return None;
        };
        remaining
            .iter()
            .find(|t| t.ready(self) && t.order() == *choice)
    }

    /// A Quick Archives selection may only order the trigger that will
    /// actually replace this target, never a pending unrelated reaction.
    pub fn archives_replacement_source(&self, action: &Action, target: Uid) -> Option<Uid> {
        let Action::Runner(choice) = action else {
            return None;
        };
        let t = self.ordered_runner_trigger(choice)?;
        (t.target == Some(target)
            && matches!(t.event, Event::BeforeArchivesAccess | Event::AgendaAccessed))
        .then_some(t.source)
    }
}

pub(crate) fn archive_replacements(g: &mut Game, target: Uid) -> Result<bool> {
    let pending: Vec<_> = g
        .before_archives_access(target)
        .filter_map(|source| {
            Trigger::new(
                g,
                g.piece(source)?,
                Event::BeforeArchivesAccess,
                Some(target),
            )
        })
        .collect();
    if pending.is_empty() {
        return Ok(false);
    }
    g.queue.push(Task::ResumeArchive(target));
    queue(g, pending)?;
    Ok(true)
}

#[test]
fn a_saved_access_grant_waits_below_a_host_decision_and_expires_only_on_acceptance() {
    use crate::test_support::{install, restore, table};
    let mut g = table();
    let agenda = g.corp.deck[0].uid;
    g.corp.deck[0].id = crate::id("bellona").unwrap();
    g.runner.credits = 0;
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..20 {
        if g.accessed_card() == Some(agenda) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.accessed_card(), Some(agenda));
    let critic = install(&mut g, "film_critic");
    let host = Trigger::new(
        &g,
        g.piece(critic).unwrap(),
        Event::AgendaAccessed,
        Some(agenda),
    )
    .unwrap();
    let mut card = g.runner.hand.pop().unwrap();
    card.id = crate::id("whistleblower").unwrap();
    let source = crate::Source::from(&card);
    g.runner.discard.push(card);
    let waiver = Trigger::access(&g, source, agenda, crate::run::AccessGrant::Steal);
    triggers(&mut g, vec![host, waiver]).unwrap();
    assert!(g.has_access_grant());
    let mut g = restore(&g);
    g.apply(Action::Runner(Choice::Order(critic))).unwrap();
    assert!(g.has_access_grant());
    for accept in [true, false] {
        let mut fork = restore(&g);
        fork.apply(Action::Answer(accept)).unwrap();
        assert!(!fork.has_access_grant());
        assert!(fork.accessed_card().is_none());
        assert_eq!(fork.piece(agenda).unwrap().host, accept.then_some(critic));
        assert_eq!(fork.runner.scored.iter().any(|p| p.uid == agenda), !accept);
        assert_eq!(fork.runner.credits, 0);
    }
}

pub(crate) fn queue(g: &mut Game, pending: Vec<Trigger>) -> Result<()> {
    queue_window(g, pending, Checkpoint::Ready)
}

pub(crate) fn queue_after_trash(g: &mut Game, pending: Vec<Trigger>) -> Result<()> {
    queue_window(g, pending, Checkpoint::Memory)
}

pub(crate) fn finish_cost_group(
    g: &mut Game,
    pending: Vec<Trigger>,
    corp: Option<Boundary>,
) -> Result<()> {
    queue_window(g, pending, Checkpoint::Payment(corp))
}

enum Checkpoint {
    Ready,
    Memory,
    Payment(Option<Boundary>),
}

fn queue_window(g: &mut Game, mut pending: Vec<Trigger>, checkpoint: Checkpoint) -> Result<()> {
    if !matches!(checkpoint, Checkpoint::Payment(_))
        && let Some(batch) = g.top_cost_mut()
    {
        batch.collect(pending);
        return Ok(());
    }
    if !pending.iter().any(|e| e.event == Event::HostThreshold) {
        pending.extend(host_conditions(g));
    }
    // CR 10.3.1a / 9.2.4e. Match the entire batch before freeing MU.
    // This can trash a matched observer, so even a single instruction
    // must go through triggers() to revalidate its source on return.
    // The checkpoint also precedes any Corp instructions on the stack.
    if let Checkpoint::Payment(Some(corp)) = checkpoint
        && g.active != Runner
        && !pending.is_empty()
    {
        // The active Corp resolves this payment's whole group first.
        // A waiting reaction below this cost belongs to its caller.
        corp.defer(g, Task::RunnerTriggers(std::mem::take(&mut pending)));
    }
    // The opponent, a replacement or an interrupt can still act before
    // a lone observer. Only the resolver can turn it into instructions.
    if !pending.is_empty() {
        g.queue.push(Task::RunnerTriggers(pending));
    }
    if matches!(checkpoint, Checkpoint::Memory | Checkpoint::Payment(_)) && install::over_memory(g)
    {
        g.queue.push(Task::RunnerAfter(super::After::CheckMemory));
    }
    Ok(())
}

pub(crate) fn interrupt(g: &mut Game, pending: Pending) -> Result<()> {
    set_return(g, (g.phase, g.side))?;
    ask(g, pending)
}

pub(super) fn set_return(g: &mut Game, resume: (crate::Phase, crate::Side)) -> Result<()> {
    if g.runner_state.return_to.is_some() {
        return Err("Runner reaction already in progress");
    }
    g.runner_state.return_to = Some(resume);
    Ok(())
}

pub fn triggers(g: &mut Game, mut pending: Vec<Trigger>) -> Result<()> {
    let run_source = g.attack_source();
    pending.retain_mut(|e| {
        if e.event == Event::BeforeTrace && g.piece(e.source).is_some_and(crate::trace::reducer) {
            let Some(source) = crate::trace::reduction_copies(g, e.source).next() else {
                return false;
            };
            e.source = source.uid;
        }
        if e.expired(g) {
            return false;
        }
        if e.event == Event::WouldEndRun && !crate::prevention::interrupt::pending_stop(g) {
            return false;
        }
        if e.event == Event::AgendaAccessed {
            return e
                .target
                .is_some_and(|target| g.can_host_accessed_agenda(e.source, target));
        }
        if e.event == Event::BeforeArchivesAccess {
            return e
                .target
                .is_some_and(|target| g.before_archives_access(target).any(|uid| uid == e.source));
        }
        if e.event == Event::Purged
            && g.hosted
                .iter()
                .any(|p| p.is_condition() && p.uid == e.source)
        {
            return true;
        }
        if e.event == Event::HostThreshold {
            return g
                .rig
                .iter()
                .find(|p| p.uid == e.source)
                .and_then(|p| super::virus::vulnerable_host(g, p))
                .is_some();
        }
        Observer::for_event(e.event, e.source, run_source).available(g, e.source)
    });
    if pending.is_empty() {
        return Ok(());
    }
    // Legacy suspended prompts may carry a frozen subset. On a new
    // boundary start again with the complete matched group.
    for trigger in &mut pending {
        trigger.deferred = false;
    }
    g.bind_instructions(&mut pending, |t| t.source, |t| &mut t.binding)?;
    if let Some(id) = g.scheduled(
        Runner,
        pending.iter().map(|t| (t.binding.id, t.source, t.event)),
    ) {
        let index = pending
            .iter()
            .position(|t| t.binding.id == id)
            .ok_or(INVALID)?;
        return take(g, pending, index, false);
    }
    if pending.len() == 1 {
        return take(g, pending, 0, false);
    }
    if let Some((source, each)) = counter_rewards(g, &pending) {
        return interrupt(
            g,
            Pending::CounterRewards {
                source,
                each,
                remaining: pending,
            },
        );
    }
    interrupt(g, Pending::Order { remaining: pending })
}

// Only a target-free, single-instruction award can be combined. Distinct
// copies, a scripted order or another printed effect each need their turn.
fn counter_rewards(g: &Game, group: &[Trigger]) -> Option<(Uid, u8)> {
    let first = group.first()?;
    if group.len() < 2
        || group.len() > i16::MAX as usize
        || g.group_has_order(group.iter().map(|t| t.binding.id))
        || first.event != Event::RunnerTrashedCorp
        || group.iter().any(|t| {
            t.deferred || t.source != first.source || t.target.is_some() || t.event != first.event
        })
    {
        return None;
    }
    let p = g.piece(first.source)?;
    let mut effects = trace7_cards::effects_on(g.ability_print(p), first.event, None, None);
    let Effect::OptionalVirus(each) = effects.next()? else {
        return None;
    };
    (each > 0 && effects.next().is_none()).then_some((p.uid, each))
}

fn take(g: &mut Game, mut pending: Vec<Trigger>, index: usize, selected: bool) -> Result<()> {
    // A joint decline is explicit in the following Archives prompt. It
    // applies only to genuinely identical offers on the same visible card.
    let joint_decline = archive_skip_target(g, &pending).is_some_and(|target| {
        pending.iter().all(|t| t.ready(g))
            && !g.group_has_order(pending.iter().map(|t| t.binding.id))
            && g.identical_sources(
                Runner,
                Some(target),
                &pending.iter().map(|t| t.source).collect::<Vec<_>>(),
            )
    });
    let chosen = pending.remove(index);
    if joint_decline {
        g.queue.push(Task::ArchiveAlternates(
            pending.iter().map(|t| t.source).collect(),
        ));
        return chosen.resolve(g);
    }
    if chosen.event == Event::TurnStarted {
        g.note_turn_trigger(Runner, chosen.source, selected)?;
    }
    if !pending.is_empty() {
        g.queue.push(Task::RunnerTriggers(pending));
    }
    chosen.resolve(g)
}

fn installable(g: &Game, hardware_or_resource: bool) -> impl Iterator<Item = &Piece> {
    install::from_grip(g).filter(move |p| {
        !hardware_or_resource
            || matches!(
                p.id.card().kind,
                crate::Kind::Hardware | crate::Kind::Resource
            )
    })
}

pub(super) fn access_credits(g: &mut Game, source: Uid) -> Result<()> {
    let Some(run) = &g.run else { return Ok(()) };
    if run.run_effects().actual_accesses == 0
        || !matches!(run.server.as_str(), "hq" | "rd")
        || g.piece(source).is_none_or(|p| p.used == Some(g.serial))
    {
        return Ok(());
    }
    let amount = i16::try_from(run.run_effects().actual_accesses).map_err(|_| INVALID)?;
    interrupt(g, Pending::AccessCredits { source, amount })
}

pub(super) fn grip(g: &mut Game, source: Uid, hardware_or_resource: bool) -> Result<()> {
    if installable(g, hardware_or_resource).next().is_some() {
        interrupt(
            g,
            Pending::Grip {
                source,
                hardware_or_resource,
            },
        )
    } else {
        Ok(())
    }
}

fn ice(g: &Game) -> impl Iterator<Item = &Piece> {
    g.servers.iter().flat_map(|s| &s.ice)
}

impl Game {
    pub fn no_ice_to_mark(&self, card: &Piece) -> bool {
        crate::definition(card.id).and_then(|d| d.warning)
            == Some(trace7_cards::Warning::NoIceToMark)
            && self.installed_ice_cards().next().is_none()
    }

    pub fn marked_ice(&self, source: Uid) -> Option<&Piece> {
        let (_, target) = self
            .runner_state
            .marked_ice
            .iter()
            .find(|(owner, _)| *owner == source)?;
        let uid = (*target)?;
        self.installed_ice_cards().find(|ice| ice.uid == uid)
    }
}

pub(super) fn mark_ice(g: &mut Game, source: Uid) -> Result<()> {
    if g.installed_ice_cards().next().is_some() {
        interrupt(g, Pending::MarkIce { source })
    } else {
        g.runner_state.marked_ice.push((source, None));
        Ok(())
    }
}

pub(super) fn swap_passed(g: &mut Game, source: Uid) -> Result<()> {
    if let Some(first) = g.run.as_ref().and_then(|r| r.ice)
        && slot(g, first).is_ok()
        && ice(g).nth(1).is_some()
    {
        return interrupt(g, Pending::SwapPassed { source, first });
    }
    Ok(())
}

pub(super) fn swap(g: &mut Game, source: Uid) -> Result<()> {
    if let Some(terms) = g.available_exchange(source) {
        interrupt(
            g,
            Pending::Swap {
                source,
                terms,
                first: None,
            },
        )
    } else {
        Ok(())
    }
}

impl Game {
    /// Use the physical ice. Earlier swaps can already have changed its
    /// index without changing the target of the encounter.
    pub fn encounter_neighbors(&self) -> impl Iterator<Item = Uid> + '_ {
        let location = self.run.as_ref().and_then(|r| slot(self, r.ice?).ok());
        location.into_iter().flat_map(|(server, index)| {
            self.servers[server]
                .ice
                .iter()
                .enumerate()
                .filter_map(move |(i, p)| (i.abs_diff(index) == 1).then_some(p.uid))
        })
    }
}

fn slot(g: &Game, uid: Uid) -> Result<(usize, usize)> {
    g.servers
        .iter()
        .enumerate()
        .find_map(|(i, s)| s.ice.iter().position(|p| p.uid == uid).map(|j| (i, j)))
        .ok_or(INVALID)
}

fn same_heap_print(g: &Game, next: &Trigger, id: crate::PrintId) -> bool {
    next.event == Event::EncounterFromHeap
        && next.ready(g)
        && next.target == g.run.as_ref().and_then(|r| r.ice)
        && g.runner
            .discard
            .iter()
            .any(|p| p.uid == next.source && p.id == id)
}

/// Limit a joint answer to the repeated title in this exact occurrence.
/// A deferred or unrelated trigger cannot be bundled into the decline.
fn encounter_copies(
    g: &Game,
    offered: &[Trigger],
    first: Uid,
    direct: bool,
) -> Option<crate::PrintId> {
    let ice = g.run.as_ref()?.ice?;
    let id = g.piece(first)?.id;
    if !trace7_cards::definition(id)?.decline_encounter
        || g.group_has_order(offered.iter().map(|t| t.binding.id))
    {
        return None;
    }
    let mut sources = Vec::new();
    if direct {
        sources.push(first);
    }
    for trigger in offered {
        if trigger.event != Event::EncounteredIce
            || trigger.target != Some(ice)
            || !trigger.ready(g)
        {
            return None;
        }
        if g.piece(trigger.source)?.id == id {
            sources.push(trigger.source);
        } else if direct {
            return None;
        }
    }
    (sources.contains(&first) && g.identical_sources(Runner, Some(ice), &sources)).then_some(id)
}

fn archive_skip_target(g: &Game, remaining: &[Trigger]) -> Option<Uid> {
    let target = remaining.first()?.target?;
    (remaining
        .iter()
        .all(|t| t.event == Event::BeforeArchivesAccess && t.target == Some(target))
        && g.corp.discard.iter().any(|p| p.uid == target && p.faceup))
    .then_some(target)
}

impl Game {
    /// A repeated decline is a shortcut over separate legal replies.
    /// Manual timing must still let each physical copy answer separately.
    pub(crate) fn runner_declines(&self, out: &mut Vec<Action>) {
        if let Some(Pending::Protection(offer)) = &self.runner_pending
            && self.phase == crate::Phase::Runner
        {
            if let Some(skip) = offer.joint_decline(self) {
                out.push(Action::Runner(skip));
            }
            return;
        }
        if self.phase == crate::Phase::Choice {
            if let Some(source) = self.joint_encounter_decline()
                && out.contains(&Action::Answer(false))
            {
                out.push(Action::Runner(Choice::SkipEncounterCopies(source)));
            }
            return;
        }
        let Some(Pending::Order { remaining }) = &self.runner_pending else {
            return;
        };
        let archives = archive_skip_target(self, remaining).is_some();
        let mut seen = Vec::new();
        let mut offered = Vec::new();
        for t in remaining.iter().filter(|t| {
            (archives || matches!(t.event, Event::EncounterFromHeap | Event::EncounteredIce))
                && t.ready(self)
        }) {
            let Some(p) = self.piece(t.source) else {
                continue;
            };
            if archives && !self.may_decline_archives(p.id) {
                continue;
            }
            if seen.contains(&p.id) && !offered.contains(&p.id) {
                if t.event == Event::EncounteredIce
                    && encounter_copies(self, remaining, t.source, false).is_none()
                {
                    continue;
                }
                offered.push(p.id);
                out.push(Action::Runner(if archives {
                    Choice::SkipArchiveCopies(t.source)
                } else {
                    Choice::SkipEncounterCopies(t.source)
                }));
            }
            seen.push(p.id);
        }
    }

    // A direct question can represent several interchangeable copies. Only
    // its own immediately pending siblings can be skipped, never a nested
    // encounter or a different source's compulsory trigger.
    pub(crate) fn joint_encounter_copies(&self) -> Option<(Uid, usize)> {
        let prompt = self.prompt?;
        if prompt.event != Some(Event::EncounteredIce)
            || self.side != Runner
            || prompt.owner != Runner
        {
            return None;
        }
        let Some((_, Task::RunnerTriggers(remaining))) = self.current_instructions().next() else {
            return None;
        };
        encounter_copies(self, remaining, prompt.source, true)?;
        Some((prompt.source, 1 + remaining.len()))
    }

    pub(crate) fn joint_encounter_decline(&self) -> Option<Uid> {
        self.joint_encounter_copies().map(|(source, _)| source)
    }

    pub fn archives_order_focus(&self) -> Option<Uid> {
        let Pending::Order { remaining } = self.runner_pending.as_ref()? else {
            return None;
        };
        let target = archive_skip_target(self, remaining)?;
        remaining
            .iter()
            .enumerate()
            .any(|(i, t)| {
                t.ready(self)
                    && self.piece(t.source).is_some_and(|p| {
                        remaining[..i].iter().any(|other| {
                            other.ready(self)
                                && self.piece(other.source).is_some_and(|o| o.id == p.id)
                        })
                    })
            })
            .then_some(target)
    }

    pub fn archives_alternates(&self, target: Uid) -> (bool, Vec<Uid>) {
        match self.queue.last() {
            Some(Task::ArchiveAlternates(ids)) => (true, ids.clone()),
            Some(Task::RunnerTriggers(remaining)) => (
                false,
                remaining
                    .iter()
                    .filter(|t| t.event == Event::BeforeArchivesAccess && t.target == Some(target))
                    .map(|t| t.source)
                    .collect(),
            ),
            _ => (false, vec![]),
        }
    }
}

pub(super) fn options(g: &Game, pending: &Pending, out: &mut Vec<Action>) {
    match pending {
        Pending::Order { remaining } => {
            out.extend(
                remaining
                    .iter()
                    .filter(|t| t.ready(g))
                    .map(|t| Action::Runner(t.order())),
            );
        }
        Pending::CounterRewards { remaining, .. } => {
            out.extend([true, false].map(|yes| Action::Runner(Choice::Confirm(yes))));
            out.extend((0..=remaining.len() as i16).map(|n| Action::Runner(Choice::Amount(n))));
        }
        Pending::Mark { .. }
        | Pending::TrashReward { .. }
        | Pending::AccessCredits { .. }
        | Pending::Virus { .. } => {
            out.extend([true, false].map(|v| Action::Runner(Choice::Confirm(v))))
        }
        Pending::Grip {
            hardware_or_resource,
            ..
        } => {
            out.extend(
                installable(g, *hardware_or_resource).map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::MarkIce { .. } => {
            out.extend(
                g.installed_ice_cards()
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
        }
        Pending::SwapPassed { first, .. } => {
            out.extend(
                ice(g)
                    .filter(|p| p.uid != *first)
                    .map(|p| Action::Runner(Choice::Pick(p.uid))),
            );
            out.push(Action::Runner(Choice::Pass));
        }
        Pending::SwapAdjacent { .. } => {
            out.extend(
                g.encounter_neighbors()
                    .map(|uid| Action::Runner(Choice::Pick(uid))),
            );
        }
        Pending::Swap {
            source,
            terms,
            first,
        } => {
            out.extend(
                swaps::targets(g, *source, *terms, *first)
                    .map(|uid| Action::Runner(Choice::Pick(uid))),
            );
            if first.is_none() {
                out.push(Action::Runner(Choice::Pass));
            }
        }
        _ => {}
    }
}

pub(super) fn resume(g: &mut Game, pending: Pending, choice: &Choice) -> Result<()> {
    match (pending, choice) {
        (Pending::MarkIce { source }, Choice::Pick(uid)) => {
            let target = g
                .installed_ice_cards()
                .find(|p| p.uid == *uid)
                .ok_or(INVALID)?;
            let Some(crate::InstallationAddress::Ice {
                server,
                position,
                host,
            }) = g.installation_address(*uid)
            else {
                return Err(INVALID);
            };
            g.record_reminder(crate::Occurrence::IceMarked {
                source: g.piece(source).ok_or(INVALID)?.into(),
                target: target.into(),
                server: server.to_owned(),
                position,
                host,
                public: g.public_piece(*uid).is_some(),
            });
            g.runner_state.marked_ice.push((source, Some(*uid)));
            finish(g)
        }
        (Pending::Mark { source }, Choice::Confirm(yes)) => {
            finish(g)?;
            if *yes {
                let mark = g.runner_state.this_turn.mark.clone().ok_or(INVALID)?;
                crate::run::start(g, &mark, Some(source), trace7_cards::Run::ANY)?;
            }
            Ok(())
        }
        (
            Pending::CounterRewards {
                source,
                each,
                mut remaining,
            },
            choice,
        ) => {
            if counter_rewards(g, &remaining) != Some((source, each)) {
                return Err(INVALID);
            }
            let (take, advance) = match choice {
                Choice::Confirm(yes) => (usize::from(*yes), 1),
                Choice::Amount(n) if (0..=remaining.len() as i16).contains(n) => {
                    (*n as usize, remaining.len())
                }
                _ => return Err(INVALID),
            };
            finish(g)?;
            if advance < remaining.len() {
                g.queue
                    .push(Task::RunnerTriggers(remaining.split_off(advance)));
            }
            // These are the same placements, in the same order and with
            // the same origins, as individual affirmative answers.
            for t in remaining[..take].iter().rev() {
                g.during_event(t.parent, |g| {
                    g.enqueue(Runner, source, Some(t.event), &[Effect::AddVirus(each)])
                });
            }
            Ok(())
        }
        (Pending::TrashReward { source, reward }, Choice::Confirm(yes)) => {
            if *yes {
                g.effects(Runner, source, &[reward.effect()])?;
            }
            finish(g)
        }
        (Pending::Order { mut remaining }, Choice::SkipEncounterCopies(source)) => {
            if let Some(id) = encounter_copies(g, &remaining, *source, false) {
                remaining.retain(|t| g.piece(t.source).is_none_or(|p| p.id != id));
            } else {
                let id = g.piece(*source).ok_or(INVALID)?.id;
                remaining.retain(|t| !same_heap_print(g, t, id));
            }
            finish(g)?;
            triggers(g, remaining)
        }
        (Pending::Order { mut remaining }, Choice::SkipArchiveCopies(source)) => {
            let id = g.piece(*source).ok_or(INVALID)?.id;
            remaining.retain(|t| t.deferred || g.piece(t.source).is_none_or(|p| p.id != id));
            finish(g)?;
            triggers(g, remaining)
        }
        (Pending::Order { remaining }, Choice::Order(_) | Choice::OrderPart(..)) => {
            let index = remaining
                .iter()
                .position(|t| t.ready(g) && t.order() == *choice)
                .ok_or(INVALID)?;
            finish(g)?;
            take(g, remaining, index, true)
        }
        (Pending::AccessCredits { source, amount }, Choice::Confirm(yes)) => {
            if *yes {
                let serial = g.serial;
                g.piece_mut(source).ok_or(INVALID)?.used = Some(serial);
                g.effects(Runner, source, &[Effect::Gain(amount)])?;
            }
            finish(g)
        }
        (
            Pending::Virus {
                source,
                target,
                count,
            },
            Choice::Confirm(yes),
        ) => {
            if *yes {
                g.effects(
                    Runner,
                    source,
                    &[Effect::AddVirusToTarget { target, count }],
                )?;
            }
            finish(g)
        }
        (Pending::Grip { .. } | Pending::Swap { first: None, .. }, Choice::Pass) => finish(g),
        (
            Pending::Grip {
                hardware_or_resource,
                ..
            },
            Choice::Pick(uid),
        ) => {
            if !installable(g, hardware_or_resource).any(|p| p.uid == *uid) {
                return Err(INVALID);
            }
            install::granted(g, *uid, None, None)
        }
        (
            Pending::Swap {
                source,
                terms,
                first,
            },
            Choice::Pick(uid),
        ) => swaps::choose(g, source, terms, first, *uid),
        (Pending::SwapPassed { .. }, Choice::Pass) => finish(g),
        (Pending::SwapAdjacent { ice, .. }, Choice::Pick(other))
            if g.run.as_ref().is_some_and(|r| r.ice == Some(ice))
                && g.encounter_neighbors().any(|uid| uid == *other) =>
        {
            let (_, index) = slot(g, *other)?;
            swap_ice(g, crate::Side::Runner, ice, *other)?;
            g.run.as_mut().ok_or(INVALID)?.position = index + 1;
            finish(g)
        }
        // Movement retains the numerical position when the passed ice changes.
        (Pending::SwapPassed { first: a, .. }, Choice::Pick(b)) => {
            swap_ice(g, crate::Side::Runner, a, *b)?;
            finish(g)
        }
        _ => Err(INVALID),
    }
}
