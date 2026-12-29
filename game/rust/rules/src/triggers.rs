//! Resolve all instructions from one source before the next simultaneous
//! ability. The remaining sources stay below any nested payments or prompts.
mod decline;
mod instruction;
pub use instruction::InstructionId;
pub(crate) use instruction::{Binding, OrderKey};
mod ordering;
mod schedule;
mod window;
pub use schedule::{Schedule, TriggerPlan};
pub use window::OrderWindow;

use crate::{Action, Effect, Event, Game, Piece, Result, Side, Side::Corp, Uid, effects::Task};

use serde::{Deserialize, Serialize};

mod trash;
pub(crate) use trash::BatchObserver;

/// A previous suggestion is only a display preference. It never authorizes
/// a response. Capture each physical copy and its card-defined terms
/// before resolution, so next turn can flag any change for review.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct History {
    serial: u32,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    occurrences: bool,
    resolved: Vec<Source>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Source {
    pub uid: Uid,
    id: crate::PrintId,
    installed: u32,
    handle: u64,
    server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<Uid>,
    advancement: i16,
    #[serde(default)]
    review: Option<i16>,
}

impl Source {
    fn capture(g: &Game, p: &Piece) -> Self {
        let server = g
            .servers
            .iter()
            .find(|s| s.root.iter().chain(&s.ice).any(|q| q.uid == p.uid))
            .map(|s| s.id.clone());
        Self {
            uid: p.uid,
            id: p.id,
            installed: p.installed,
            handle: p.handle,
            server,
            host: p.host,
            advancement: p.advancement,
            review: g.order_quote(p, Event::TurnStarted).and_then(|q| q.review),
        }
    }
    pub fn changed(&self, g: &Game) -> bool {
        g.piece(self.uid)
            .is_none_or(|p| Self::capture(g, p) != *self)
    }
}

impl Game {
    fn history(&self, side: Side) -> Option<&History> {
        match side {
            Corp => self.turn_order.as_deref(),
            Side::Runner => self.runner_turn_order.as_deref(),
        }
    }

    /// Reuse normal choice validation, but learn an order only after the
    /// player actually chooses a first source. A confirmed prefix still
    /// records any automatic tail so it can be reviewed next turn.
    pub(crate) fn advance_reaction(&mut self, action: crate::Action) -> Result<()> {
        fn history(g: &mut Game, side: Side) -> &mut Option<Box<History>> {
            match side {
                Corp => &mut g.turn_order,
                Side::Runner => &mut g.runner_turn_order,
            }
        }
        let side = self.side;
        if self.history(side).is_some_and(|h| h.serial == self.serial) {
            return self.advance(action);
        }
        let previous = history(self, side).take();
        let result = self.advance(action);
        *history(self, side) = previous;
        result
    }

    pub fn previous_order(&self, side: Side) -> &[Source] {
        self.history(side)
            .filter(|h| h.serial != self.serial)
            .map_or(&[], |h| &h.resolved)
    }

    /// Orders remembered across turns are keyed by physical copy. When a
    /// copy repeats in the matched list, suspend learning for the whole
    /// window, including its automatic tail. Preserve the last usable order.
    pub(crate) fn separate_turn_triggers(&mut self, side: Side) {
        let history = match side {
            Corp => &mut self.turn_order,
            Side::Runner => &mut self.runner_turn_order,
        };
        let history = history.get_or_insert_with(|| {
            Box::new(History {
                serial: 0,
                occurrences: false,
                resolved: Vec::new(),
            })
        });
        history.serial = self.serial;
        history.occurrences = true;
    }

    /// Learn from the first explicit choice through the automatic tail.
    /// A wholly automatic window leaves the prior preference intact.
    pub(super) fn note_turn_trigger(&mut self, side: Side, uid: Uid, selected: bool) -> Result<()> {
        let fresh = self.history(side).is_none_or(|h| h.serial != self.serial);
        if (fresh && !selected) || self.history(side).is_some_and(|h| !fresh && h.occurrences) {
            return Ok(());
        }
        let p = match side {
            Corp => self.active_source(uid, Event::TurnStarted),
            Side::Runner => self.piece(uid),
        }
        .ok_or("Missing trigger source")?;
        let offer = Source::capture(self, p);
        let history = match side {
            Corp => &mut self.turn_order,
            Side::Runner => &mut self.runner_turn_order,
        };
        if fresh {
            *history = Some(Box::new(History {
                serial: self.serial,
                occurrences: false,
                resolved: vec![offer],
            }));
        } else if let Some(h) = history {
            h.resolved.push(offer);
        }
        Ok(())
    }

    /// A rezzed root card observes the server its ice physically protects.
    /// Redirects and forced encounters may be on a different server.
    pub(crate) fn trigger_ice_roots(&mut self, ice: Uid, event: Event) -> Result<()> {
        let Some(site) = self
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == ice))
        else {
            return Ok(());
        };
        let observers = site
            .root
            .iter()
            .filter(|p| p.rezzed && self.matches_subject(p, event, Some(ice)))
            .map(|p| p.uid)
            .collect();
        self.order_triggers(event, Some(ice), observers)
    }

    pub(crate) fn attacked_root_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.active_run()
            .and_then(|r| self.server(&r.server))
            .into_iter()
            .flat_map(|s| &s.root)
            .filter(move |p| p.rezzed && self.matches_trigger(p, event))
    }

    pub(crate) fn trigger_attacked_roots(&mut self, event: Event) -> Result<()> {
        let sources = self.attacked_root_observers(event).map(|p| p.uid).collect();
        self.order_triggers(event, None, sources)
    }

    pub(crate) fn rezzed_root_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.public_root_observers(event).chain(
            self.hand_observers(event)
                .filter(move |p| self.matches_trigger(p, event)),
        )
    }

    pub(crate) fn public_root_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(move |p| {
                p.rezzed
                    || (event == Event::TurnEnded
                        && p.faceup
                        && p.id.card().kind == crate::Kind::Agenda)
            })
            .filter(move |p| self.matches_trigger(p, event))
    }

    pub(crate) fn trigger_rezzed_roots(&mut self, event: Event) -> Result<()> {
        self.trigger_rezzed_roots_on(event, None)
    }

    pub(crate) fn trigger_rezzed_roots_on(
        &mut self,
        event: Event,
        subject: Option<Uid>,
    ) -> Result<()> {
        // Each eligible copy contributes an instruction. Timing policy can
        // settle an interchangeable group only after the order is offered.
        let sources = self.rezzed_root_observers(event).map(|p| p.uid).collect();
        self.order_triggers(event, subject, sources)
    }

    fn hand_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.corp.hand.iter().filter(move |p| {
            crate::definition(p.id).is_some_and(|d| d.hand_events.contains(&event))
        })
    }

    pub(super) fn corp_start_sources(&self) -> impl Iterator<Item = &Piece> {
        std::iter::once(&self.corp.identity)
            .chain(
                self.corp_targets()
                    .filter(|p| p.rezzed || installed_start(p)),
            )
            .chain(self.corp_scored_observers())
            .chain(self.copied_agenda())
            .chain(self.archive_observers(Event::TurnStarted))
            .chain(self.hand_observers(Event::TurnStarted))
            .filter(|p| self.matches_trigger(p, Event::TurnStarted))
    }

    /// The printed trigger name controls eligibility, not priority. A
    /// dividend, a scored effect, a root and an identity all share the same
    /// end-of-turn window. Collect them before resolving any of them, both
    /// for early answers and when the window actually closes.
    pub(super) fn corp_end_sources(&self) -> impl Iterator<Item = (&Piece, Event)> {
        let identity = &self.corp.identity;
        std::iter::once(identity)
            .filter(|p| self.matches_trigger(p, Event::TurnEnded))
            .chain(self.rezzed_root_observers(Event::TurnEnded))
            .map(|p| (p, Event::TurnEnded))
            .chain(
                self.scored_observers(Event::ScoredTurnEnded, false)
                    .map(|p| (p, Event::ScoredTurnEnded)),
            )
            .chain(
                std::iter::once(identity)
                    .filter(|p| self.matches_trigger(p, Event::DiscardEnded))
                    .chain(
                        self.corp.scored.iter().filter(|p| {
                            p.agenda > 0 && self.matches_trigger(p, Event::DiscardEnded)
                        }),
                    )
                    .map(|p| (p, Event::DiscardEnded)),
            )
            .filter(|_| self.active == Corp)
            .chain(
                std::iter::once(identity)
                    .filter(|p| {
                        self.active == Side::Runner
                            && self.matches_trigger(p, Event::RunnerTurnEnded)
                    })
                    .map(|p| (p, Event::RunnerTurnEnded)),
            )
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| &s.ice)
                    .filter(|p| p.rezzed && self.matches_trigger(p, Event::TurnEnded))
                    .map(|p| (p, Event::TurnEnded)),
            )
    }

    pub(super) fn queue_corp_end(&mut self) {
        let mut instructions: Vec<_> = self
            .corp_end_sources()
            .map(|(p, event)| CorpInstruction::new(p.uid, event))
            .collect();
        instructions.extend(
            self.deferred_derezzes
                .drain(..)
                .map(CorpInstruction::delayed_derez),
        );
        self.queue_instructions(Event::TurnEnded, None, instructions);
    }

    pub(super) fn corp_start_triggers(&mut self) -> Result<()> {
        let mut pending = Vec::new();
        let mut split = false;
        for p in self.corp_start_sources() {
            let parts = self.split_start(p);
            if parts.is_empty() {
                pending.push(CorpInstruction::new(p.uid, Event::TurnStarted));
            } else {
                split = true;
                pending.extend(
                    parts
                        .iter()
                        .map(|part| CorpInstruction::new(p.uid, part.event)),
                );
            }
        }
        if split {
            self.separate_turn_triggers(Corp);
        }
        self.order_instructions_for(Event::TurnStarted, None, pending)
    }

    fn corp_scored_observers(&self) -> impl Iterator<Item = &Piece> {
        self.scored_agendas(Corp).chain(
            self.scored_agendas(Side::Runner)
                .filter(|p| p.score_active(Side::Runner)),
        )
    }

    // Capture installed and scored Corp abilities together. They are
    // ordered only after the active Runner has resolved.
    pub(super) fn queue_corp_observers(&mut self) {
        let event = Event::OpponentTurnStarted;
        let pending = self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed)
            .chain(self.corp_scored_observers())
            .chain(self.current(Corp))
            .filter(|p| self.matches_trigger(p, event))
            .map(|p| CorpInstruction::new(p.uid, event))
            .collect();
        self.queue_instructions(event, None, pending);
    }

    pub(crate) fn archive_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.corp.discard.iter().filter(move |p| {
            crate::definition(p.id).is_some_and(|d| d.archives_event == Some(event))
        })
    }

    fn persistent_sources(&self, event: Event) -> impl Iterator<Item = (&str, Uid)> {
        self.run
            .iter()
            .flat_map(|r| &r.lingering)
            .filter_map(move |(id, source)| {
                crate::definition(source.print)?
                    .persistent_events
                    .contains(&event)
                    .then_some((id.as_str(), source.uid))
            })
    }

    pub(crate) fn persistent_observers<'a>(
        &'a self,
        site: &'a str,
        event: Event,
    ) -> impl Iterator<Item = &'a Piece> {
        self.persistent_sources(event)
            .filter(move |&(id, _)| id == site)
            .filter_map(|(_, uid)| self.piece(uid))
    }

    fn active_source(&self, uid: Uid, event: Event) -> Option<&Piece> {
        self.piece(uid).filter(|p| {
            p.uid == self.corp.identity.uid
                || p.rezzed
                || (installed_start(p) && self.installed().any(|q| q.uid == p.uid))
                || (p.faceup
                    && p.id.card().kind == crate::Kind::Agenda
                    && self.installed().any(|q| q.uid == p.uid))
                || self.current(Corp).is_some_and(|c| c.uid == uid)
                || self.lockdown().is_some_and(|c| c.uid == uid)
                || (p.host.is_some() && p.faceup && p.id.card().kind == crate::Kind::Operation)
                || self.hand_observers(event).any(|q| q.uid == uid)
                || self
                    .persistent_sources(event)
                    .any(|(_, source)| source == uid)
                || (crate::definition(p.id).is_some_and(|d| d.archives_event == Some(event))
                    && self.corp.discard.iter().any(|q| q.uid == uid))
                || self.corp_scored_observers().any(|a| a.uid == uid)
        })
    }

    /// Bind an instruction to the affected copy at the time of the event.
    /// A printed-subject filter can decline even after eligibility passed.
    pub(crate) fn instruction_on(
        &self,
        source: &Piece,
        event: Event,
        subject: &Piece,
    ) -> Option<CorpInstruction> {
        if !self.matches_subject(source, event, Some(subject.uid)) {
            return None;
        }
        crate::cards::effects_on(
            self.ability_print(source),
            event,
            Some(subject.uid),
            Some(subject.id),
        )
        .next()
        .map(|_| CorpInstruction::new(source.uid, event))
    }

    /// A uniform window has one instruction per eligible source. Mixed
    /// windows collect the actual instructions directly, including repeats.
    pub(super) fn order_triggers(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        sources: Vec<Uid>,
    ) -> Result<()> {
        let pending = sources
            .into_iter()
            .map(|source| CorpInstruction::new(source, event))
            .collect();
        self.order_instructions_for(event, subject, pending)
    }

    pub(super) fn order_instructions_for(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        remaining: Vec<CorpInstruction>,
    ) -> Result<()> {
        // An order prompt owns the instructions at the top of the stack.
        // Other reactions may still be collected for this timing window.
        // Only offer the choice when its frame reaches the resolver.
        if remaining.len() > 1 {
            self.queue_instructions(event, subject, remaining);
            return Ok(());
        }
        self.resume_triggers(event, subject, remaining, None)
    }

    /// Delay the order decision until the active player's reactions above
    /// this window have settled. One suspended instruction per occurrence.
    pub(crate) fn queue_instructions(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        remaining: Vec<CorpInstruction>,
    ) {
        if !remaining.is_empty() {
            self.queue.push_reaction(
                Task::Triggers {
                    event,
                    subject,
                    remaining,
                },
                crate::run::EncounterOwner::reaction(self, event, subject),
            );
        }
    }

    pub(super) fn resume_triggers(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        mut remaining: Vec<CorpInstruction>,
        encounter: Option<crate::run::EncounterOwner>,
    ) -> Result<()> {
        if self.encounter_trigger_expired(event, subject, encounter) {
            return Ok(());
        }
        // All trash instructions were earned together, before any of the
        // targeted copies left play. Subsequent batches collect fresh sources.
        if event == Event::CorpCardTrashedByRunner {
            // A once-per-turn reaction can still be declined for one copy
            // and used on another. Recheck it after each resolved offer.
            remaining.retain(|t| {
                t.event != Event::TrashedOwnRezzed
                    || self.matches_trigger(&self.corp.identity, t.event)
            });
        } else {
            remaining.retain(|t| {
                // Several distinct spends can earn separate opportunities
                // from the same once-per-turn observer in this window.
                if t.event == Event::OutsideSpent {
                    return self
                        .active_source(t.source, t.event)
                        .is_some_and(|p| self.matches_trigger(p, t.event));
                }
                // Access text works from inactive zones. A replacement that
                // ended this access cannot transfer its text to another card.
                if event == Event::Accessed && subject == Some(t.source) {
                    return self.accessed_card() == subject;
                }
                // The agenda's own steal text remains pending in the Runner's
                // score area, even though it is no longer an active Corp card.
                (t.event == Event::Stolen && subject == Some(t.source))
                    || t.intrinsic()
                    || matches!(
                        t.event,
                        Event::DelayedSuccess | Event::NextEncounterUnbroken | Event::Forfeited
                    )
                    || self.active_source(t.source, t.event).is_some()
            });
        }
        let Some(first) = remaining.first().map(|t| t.source) else {
            return Ok(());
        };
        self.bind_instructions(&mut remaining, |t| t.source, |t| &mut t.binding)?;
        let selected = self.scheduled(
            Corp,
            remaining.iter().map(|t| (t.binding.id, t.source, t.event)),
        );
        let index = selected
            .and_then(|id| remaining.iter().position(|t| t.binding.id == id))
            .or_else(|| (remaining.len() == 1).then_some(0));
        if let Some(i) = index {
            let t = remaining.remove(i);
            let sibling = remaining.first().map(|t| t.binding.id);
            self.queue_instructions(event, subject, remaining);
            if event == Event::TurnStarted {
                self.note_turn_trigger(Corp, t.source, false)?;
            }
            return t.resolve(self, subject, sibling);
        }
        self.queue_instructions(event, subject, remaining);
        self.ask(Corp, Corp, first, Effect::Order(event))
    }

    /// A manual order, a grouped decline and the selected instruction
    /// must all address the same live group at the top of the stack.
    fn pending_corp_group(&self) -> Option<(Event, &[CorpInstruction])> {
        let Task::Triggers {
            event,
            subject,
            remaining,
        } = self.queue.last()?
        else {
            return None;
        };
        (!self.encounter_trigger_expired(*event, *subject, self.queue.last_encounter()))
            .then_some((*event, remaining))
    }

    pub(crate) fn corp_instructions(&self) -> &[CorpInstruction] {
        if let Some(prompt) = self.prompt
            && self.side == Corp
            && prompt.owner == Corp
            && let Some((event, remaining)) = self.pending_corp_group()
            && prompt.effect == Effect::Order(event)
            && remaining.iter().any(|t| t.source == prompt.source)
        {
            remaining
        } else {
            &[]
        }
    }

    pub fn trigger_order(&self) -> Vec<Uid> {
        self.corp_instructions().iter().map(|t| t.source).collect()
    }

    /// The active simultaneous instructions before Smart filtering. Both
    /// seats may arrange just the ready instructions. A suspended parent,
    /// a previously deferred slot or a separate run list cannot join them.
    pub fn order_occurrences(&self) -> impl Iterator<Item = (Uid, Event)> + '_ {
        self.order_instructions()
            .map(|(_, uid, event)| (uid, event))
    }

    /// Smart may hide individual instructions, including one of several
    /// from the same card. Preserve the pending order of those still shown.
    pub fn offered_order<'a>(&self, actions: impl Iterator<Item = &'a Action>) -> Vec<Uid> {
        let offered = actions
            .filter_map(|a| self.order_binding(a).map(|(key, _, _)| key))
            .collect::<std::collections::HashSet<_>>();
        self.order_instructions()
            .filter(|&(id, _, _)| offered.contains(&OrderKey::Occurrence(id)))
            .map(|(_, uid, _)| uid)
            .collect()
    }

    fn order_instructions(&self) -> impl Iterator<Item = (InstructionId, Uid, Event)> + '_ {
        let runner = match (self.phase, &self.runner_pending) {
            (crate::Phase::Runner, Some(crate::runner::Pending::Order { remaining })) => {
                remaining.as_slice()
            }
            _ => &[],
        };
        self.corp_instructions()
            .iter()
            .map(|t| (t.binding.id, t.source, t.event))
            .chain(
                runner
                    .iter()
                    .filter(|t| t.ready(self))
                    .map(|t| (t.binding.id, t.source, t.event)),
            )
    }

    pub(super) fn order_options(&self, out: &mut Vec<Action>) {
        out.extend(self.corp_instructions().iter().map(CorpInstruction::action));
    }

    pub(crate) fn ordered_instruction(&self, action: &Action) -> Option<&CorpInstruction> {
        self.corp_instructions()
            .iter()
            .find(|t| t.action() == *action)
    }

    pub fn ordered_event(&self, action: &Action) -> Option<Event> {
        self.ordered_instruction(action).map(|t| t.event)
    }

    pub fn ordered_source(&self, action: &Action) -> Option<Uid> {
        self.order_binding(action).map(|(_, source, _)| source)
    }

    /// Physical subject of an order choice, independent of whether the
    /// caption must disambiguate repeated instructions. Concealed targets
    /// have no public identity even when their observer is visible.
    pub fn order_subject(&self, action: &Action) -> Option<Uid> {
        let uid = if let Action::Runner(choice) = action {
            self.ordered_runner_trigger(choice)?.target?
        } else {
            let t = self.ordered_instruction(action)?;
            let Task::Triggers { event, subject, .. } = self.queue.last()? else {
                return None;
            };
            let uid = t.target.map(|target| target.uid).or(*subject)?;
            // A Corp installation is addressed by its public board slot
            // even while unrezzed. This grants neither the printed face nor
            // a handle once the subject returns to a concealed pile.
            if *event == Event::CorpInstalled
                && self.side == Corp
                && self
                    .servers
                    .iter()
                    .any(|site| site.root.iter().chain(&site.ice).any(|p| p.uid == uid))
            {
                return Some(uid);
            }
            uid
        };
        self.public_piece(uid).map(|p| p.uid)
    }

    /// Disambiguate repeated instructions only by a copy that is public.
    pub fn ordered_trigger_subject(&self, action: &Action) -> Option<&Piece> {
        if let Action::Runner(choice) = action {
            return self.ordered_runner_trigger(choice)?.public_subject(self);
        }
        let t = self.ordered_instruction(action)?;
        t.binding.part()?;
        self.public_piece(t.target?.uid)
    }

    /// Only the choosing player can address their own draw. Bind to the
    /// copy captured by the trigger, and only while it remains in hand.
    pub fn ordered_draw_card(&self, seat: Side, action: &Action) -> Option<&Piece> {
        if seat != self.side {
            return None;
        }
        let uid = match action {
            Action::CorpChoice(_) if self.side == Corp => {
                let t = self.ordered_instruction(action)?;
                t.binding.part()?;
                (t.event == Event::CorpCardDrawn).then_some(t.target?.uid)?
            }
            Action::Runner(choice) if self.side == Side::Runner => {
                let t = self.ordered_runner_trigger(choice)?;
                t.binding.part()?;
                (t.event == Event::RunnerCardDrawn).then_some(t.target?)?
            }
            _ => return None,
        };
        self.player(seat).hand.iter().find(|p| p.uid == uid)
    }

    /// Order captions can name the print without identifying a hand slot.
    pub fn ordered_draw_subject(&self, action: &Action) -> Option<crate::PrintId> {
        self.ordered_draw_card(self.side, action).map(|p| p.id)
    }

    pub(super) fn select_trigger(&mut self, event: Event, action: Action) -> Result<()> {
        let (pending, group) = self.pending_corp_group().ok_or("No pending abilities")?;
        if pending != event {
            return Err("Unexpected trigger event");
        }
        let i = group
            .iter()
            .position(|t| t.action() == action)
            .ok_or("Unknown trigger instruction")?;
        let Some(Task::Triggers {
            subject, remaining, ..
        }) = self.queue.last_mut()
        else {
            return Err("No pending abilities");
        };
        let t = remaining.remove(i);
        let sibling = remaining.first().map(|t| t.binding.id);
        let subject = *subject;
        self.queue.resume_pending();
        if event == Event::TurnStarted {
            self.note_turn_trigger(Corp, t.source, true)?;
        }
        t.resolve(self, subject, sibling)
    }
}

/// Most windows have one shared subject. A batch that moves several cards
/// earns a separate instruction from each movement, even for equal prints.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct TriggerTarget {
    pub(crate) uid: Uid,
    pub(crate) movement: Option<crate::EventRef>,
}

/// A bid can bind the value of a reaction or a copied trace instruction.
/// Keep it with that occurrence across other reactions and their choices.
#[derive(Clone, Debug, Serialize, Deserialize)]
enum Consequence {
    Bound(Effect),
    Trace(crate::trace::Success),
    Derez(crate::corp::temporary::DelayedDerez),
    /// The instruction was earned, but a condition on that occurrence
    /// is already known to fail. Never re-evaluate it from a later zone.
    Inactive,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CorpInstruction {
    pub(crate) source: Uid,
    pub(crate) event: Event,
    pub(crate) binding: Binding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) target: Option<TriggerTarget>,
    /// A reaction to one component of a simultaneous cost keeps the
    /// receipt for that component, independent of the chosen order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) payment: Option<crate::EventRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    consequence: Option<Box<Consequence>>,
}

impl CorpInstruction {
    pub(crate) fn new(source: Uid, event: Event) -> Self {
        Self {
            source,
            event,
            binding: Binding::default(),
            target: None,
            payment: None,
            consequence: None,
        }
    }

    pub(crate) fn for_target(mut self, uid: Uid, movement: Option<crate::EventRef>) -> Self {
        self.target = Some(TriggerTarget { uid, movement });
        self
    }

    pub(crate) fn bound(source: Uid, event: Event, effect: Effect) -> Self {
        Self {
            consequence: Some(Box::new(Consequence::Bound(effect))),
            ..Self::new(source, event)
        }
    }

    pub(crate) fn inactive(&self) -> bool {
        matches!(self.consequence.as_deref(), Some(Consequence::Inactive))
    }

    pub(crate) fn trace(source: Uid, success: crate::trace::Success) -> Self {
        Self {
            consequence: Some(Box::new(Consequence::Trace(success))),
            ..Self::new(source, Event::SuccessfulTrace)
        }
    }

    pub(crate) fn delayed_derez(delay: crate::corp::temporary::DelayedDerez) -> Self {
        let source = delay.source.uid;
        Self {
            consequence: Some(Box::new(Consequence::Derez(delay))),
            ..Self::new(source, Event::TurnEnded)
        }
    }

    pub(crate) fn derez(&self) -> Option<&crate::corp::temporary::DelayedDerez> {
        match self.consequence.as_deref()? {
            Consequence::Derez(d) => Some(d),
            _ => None,
        }
    }

    fn intrinsic(&self) -> bool {
        matches!(
            self.consequence.as_deref(),
            Some(Consequence::Trace(_) | Consequence::Derez(_))
        )
    }

    fn resolve(
        self,
        g: &mut Game,
        subject: Option<Uid>,
        sibling: Option<InstructionId>,
    ) -> Result<()> {
        if let Some(consequence) = self.consequence {
            return match *consequence {
                Consequence::Inactive => Ok(()),
                Consequence::Trace(success) => success.resolve(g, self.source),
                Consequence::Derez(delay) => {
                    g.deferred_derezzes.push(delay);
                    g.finish_delayed_derez()
                }
                Consequence::Bound(effect) => {
                    g.during_event(self.target.and_then(|t| t.movement), |g| {
                        g.enqueue(Corp, self.source, Some(self.event), &[effect]);
                    });
                    Ok(())
                }
            };
        }
        match self.target {
            Some(t) => g.during_event(t.movement, |g| {
                g.trigger_instruction(self.source, self.event, Some(t.uid), sibling)
            }),
            None => g.during_event(self.payment, |g| {
                g.trigger_instruction(self.source, self.event, subject, sibling)
            }),
        }
    }

    pub(crate) fn action(&self) -> Action {
        match self.binding.part() {
            Some(id) => Action::CorpChoice(crate::corp_extra::orders::Choice::OrderPart(
                self.source,
                id,
            )),
            None => Action::Select(self.source),
        }
    }
}

fn installed_start(p: &Piece) -> bool {
    crate::definition(p.id).is_some_and(|d| {
        d.modifiers
            .contains(&trace7_cards::Modifier::InstalledTurnStart)
    })
}

#[cfg(test)]
mod tests {
    mod eligibility;
    mod smart_orders;
    use super::*;
    use crate::{
        Action,
        Side::Runner,
        test_support::{install, restore, table},
    };

    fn start(g: &mut Game, side: crate::Side) {
        g.begin_turn(side).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
    }

    fn campaigns(g: &mut Game, id: &str, payouts: [i16; 2]) -> [Uid; 2] {
        payouts.map(|credits| {
            let uid = install(g, id);
            g.piece_mut(uid).unwrap().credits = credits;
            uid
        })
    }

    #[test]
    fn a_local_observer_sees_the_simultaneous_batch_but_not_unique_or_later_trashes() {
        ruling!(yakov_erikovich_avdakov);
        for actor in [Runner, Corp] {
            for reversed in [false, true] {
                let mut g = table();
                let first = install(&mut g, "yakov_erikovich_avdakov");
                let source = install(&mut g, "yakov_erikovich_avdakov");
                let ice = install(&mut g, "palisade");
                let later = install(&mut g, "tithe");
                g.piece_mut(source).unwrap().rezzed = false;
                let pool = g.corp.credits;
                g.activate(source, 0).unwrap();
                g.settle().unwrap();
                assert_eq!(g.corp.credits, pool);
                assert!(g.corp.discard.iter().any(|p| p.uid == first));
                let mut batch = vec![source, ice];
                if reversed {
                    batch.reverse();
                }
                g.trash_corp_group(actor, batch, false).unwrap();
                g.settle().unwrap();
                assert_eq!(g.trigger_order(), [source, source]);
                let mut resumed = restore(&g);
                resumed.apply(resumed.actions()[1].clone()).unwrap();
                assert_eq!(resumed.corp.credits, pool + 4);
                assert_eq!(resumed.phase, crate::Phase::Action);
                resumed.trash_by(actor, later).unwrap();
                resumed.settle().unwrap();
                assert_eq!(resumed.phase, crate::Phase::Action);
                assert_eq!(resumed.corp.credits, pool + 4);
            }
        }
    }

    #[test]
    fn two_trashed_copies_offer_two_distinct_payments_from_the_same_observer() {
        use crate::{Occurrence, Receipt};
        for manual in [false, true] {
            let mut g = table();
            let watcher = install(&mut g, "yakov_erikovich_avdakov");
            let a = install(&mut g, "palisade");
            let b = install(&mut g, "palisade");
            let balance = g.corp.credits;
            g.manual_windows[Corp as usize] = manual;
            g.begin_recording();
            g.trash_corp_group(Corp, vec![a, b], false).unwrap();
            let mut causes = g
                .activity()
                .events
                .iter()
                .filter_map(|e| matches!(e.fact, Occurrence::Trash { .. }).then_some(e.id))
                .collect::<Vec<_>>();
            assert_eq!(causes.len(), 2);
            // Finish the enclosing instruction through the same policy used by
            // a live move. This basic Runner action has no Corp income of its own.
            g.apply(Action::Credit).unwrap();
            if manual {
                assert_eq!(g.corp.credits, balance);
                assert_eq!(g.trigger_order(), [watcher, watcher]);
                let offers = g.actions();
                assert_eq!(offers.len(), 2);
                assert_ne!(offers[0], offers[1]);
                let shown = crate::view::view(&g, Corp, &offers);
                assert_eq!(
                    shown["actions"][0]["labelMessage"],
                    shown["actions"][1]["labelMessage"]
                );
                g = restore(&g);
                assert!(
                    causes
                        .iter()
                        .all(|id| g.pending_receipts().any(|r| r == Receipt::Event(*id)))
                );
                g.begin_recording();
                g.apply(offers[1].clone()).unwrap();
                causes.reverse();
            }
            assert_eq!(g.corp.credits, balance + 4);
            assert_eq!(
                g.activity()
                    .events
                    .iter()
                    .filter(|e| matches!(e.fact, Occurrence::Credits(_)))
                    .filter_map(|e| e.parent)
                    .collect::<Vec<_>>(),
                causes
            );
        }
    }

    #[test]
    fn a_saved_campaign_order_remains_a_choice_even_when_smart_would_accept_it() {
        for (seat, print, amount) in [(Corp, "nico_campaign", 3), (Runner, "daily_casts", 2)] {
            let mut manual = table();
            let copies = campaigns(&mut manual, print, [amount * 2; 2]);
            let before = manual.player(seat).credits;
            let mut smart = manual.clone();
            smart.manual_windows = [false; 2];
            start(&mut smart, seat);
            assert_eq!(smart.player(seat).credits, before + 2 * amount);
            assert!(smart.history(seat).is_none());

            start(&mut manual, seat);
            let options = manual.legal_actions();
            assert_eq!(options.len(), 2);
            let mut reopened = restore(&manual);
            reopened.manual_windows = [false; 2];
            assert_eq!(reopened.legal_actions(), options);
            assert_eq!(reopened.actions(), options);
            reopened.apply(options[1].clone()).unwrap();
            assert_eq!(reopened.player(seat).credits, smart.player(seat).credits);
            let order = &reopened.history(seat).unwrap().resolved;
            assert_eq!(
                order.iter().map(|s| s.uid).collect::<Vec<_>>(),
                [copies[1], copies[0]]
            );
        }
    }

    #[test]
    fn smart_final_campaign_draws_share_the_same_rd_budget() {
        for left in 1..=3 {
            let mut g = table();
            g.manual_windows = [false; 2];
            let copies = campaigns(&mut g, "nico_campaign", [3, 3]);
            let before = g.corp.credits;
            g.corp.deck.truncate(left);
            start(&mut g, Corp);
            if left == 1 {
                assert_eq!(g.trigger_order(), &copies);
                assert_eq!(g.corp.credits, before);
                g = restore(&g);
                g.apply(Action::Select(copies[1])).unwrap();
                assert_eq!(g.corp.discard[0].uid, copies[1]);
            }
            assert!(g.trigger_order().is_empty());
            assert_eq!(g.corp.credits, before + 6);
            assert_eq!(g.corp.discard.len(), 2);
            // Only the two final installments count against Smart ordering.
            // The mandatory turn draw can still lose the game afterward.
            assert_eq!(g.winner, (left < 3).then_some(Runner));
        }
    }

    #[test]
    fn smart_preserves_order_for_hosted_cards_and_active_observers_only() {
        let mut g = table();
        g.manual_windows = [false; 2];
        let copies = campaigns(&mut g, "nico_campaign", [3, 6]);
        let observer = install(&mut g, "buffer_drive");
        g.piece_mut(observer).unwrap().faceup = false;
        let mut hidden = g.clone();
        start(&mut hidden, Corp);
        assert!(hidden.trigger_order().is_empty());
        assert_eq!(hidden.corp.discard[0].uid, copies[0]);
        assert_eq!(hidden.piece(copies[1]).unwrap().credits, 3);

        let mut observed = g.clone();
        observed.piece_mut(observer).unwrap().faceup = true;
        start(&mut observed, Corp);
        assert_eq!(observed.trigger_order(), &copies);

        g.piece_mut(observer).unwrap().host = Some(copies[0]);
        start(&mut g, Corp);
        assert_eq!(g.trigger_order(), &copies);
    }

    #[test]
    fn expiring_runner_income_respects_manual_and_trash_observers() {
        for (manual, observer) in [(false, false), (true, false), (false, true)] {
            let mut g = table();
            g.manual_windows[Runner as usize] = manual;
            let [last, other] = campaigns(&mut g, "daily_casts", [2, 4]);
            let before = g.runner.credits;
            if observer {
                g.corp.identity.id = crate::id("epiphany_analytica_nations_undivided").unwrap();
            }
            start(&mut g, Runner);
            if manual || observer {
                assert_eq!(g.runner.credits, before);
                g = restore(&g);
                g.apply(Action::Runner(crate::runner::Choice::Order(other)))
                    .unwrap();
            }
            assert_eq!(g.runner.credits, before + 4);
            assert_eq!(g.runner.discard[0].uid, last);
            assert_eq!(g.piece(other).unwrap().credits, 2);
        }
    }

    #[test]
    fn smart_success_draws_wait_only_while_the_first_draw_can_be_filtered() {
        use crate::run::{Choice::Order, Window};

        for spent in [false, true] {
            let mut g = table();
            g.manual_windows = [false; 2];
            let resource = install(&mut g, "dreamnet");
            install(&mut g, "the_class_act");
            if spent {
                g.draw(Runner, 1).unwrap();
                g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
            }
            let before = g.runner.hand.len();
            let uid = g.runner.hand[0].uid;
            g.runner.hand[0].id = crate::id("jailbreak").unwrap();
            g.apply(Action::Play { uid, cost: 0 }).unwrap();
            g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
                .unwrap();
            for _ in 0..8 {
                if g.run.as_ref().is_some_and(|r| r.successful) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            if !spent {
                assert_eq!(g.run.as_ref().unwrap().phase, Window::Success);
                let pick = Action::Encounter(Order(resource));
                assert!(g.actions().contains(&pick));
                g.apply(pick).unwrap();
                assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
                g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
            }
            assert_eq!(g.run.as_ref().unwrap().phase, Window::Access);
            assert_eq!(g.runner.hand.len(), before + 1);
        }
    }

    #[test]
    fn restoring_a_nested_turn_start_choice_preserves_the_unresolved_payout_and_draw() {
        let mut g = table();
        let income = install(&mut g, "nico_campaign");
        g.piece_mut(income).unwrap().credits = 9;
        let trap = install(&mut g, "clearinghouse");
        g.piece_mut(trap).unwrap().advancement = 1;
        g.begin_turn(Corp).unwrap();
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.trigger_order(), &[income, trap]);
        let before = (g.corp.credits, g.corp.hand.len());
        let mut pending = restore(&g);
        pending.apply(Action::Select(trap)).unwrap();
        assert_eq!(pending.prompt.unwrap().source, trap);
        assert_eq!((pending.corp.credits, pending.corp.hand.len()), before);
        let mut resumed = restore(&pending);
        resumed.apply(Action::Answer(false)).unwrap();
        assert_eq!(
            (resumed.corp.credits, resumed.corp.hand.len()),
            (before.0 + 3, before.1 + 1)
        );
        assert_eq!(resumed.piece(income).unwrap().credits, 6);
        assert!(resumed.trigger_order().is_empty());
        assert_eq!(resumed.active, Corp);
        resumed.begin_turn(Runner).unwrap();
        let history: Vec<_> = resumed.previous_order(Corp).iter().map(|s| s.uid).collect();
        assert_eq!(history, [trap, income]);
    }
}
