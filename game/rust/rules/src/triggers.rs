//! Resolve all instructions from one source before the next simultaneous
//! ability. The remaining sources stay below any nested payments or prompts.
mod ordering;
mod schedule;
pub use schedule::{Schedule, TriggerPlan};

use crate::{Effect, Event, Game, Piece, Result, Side, Side::Corp, Uid, effects::Task};

use serde::{Deserialize, Serialize};

/// A previous suggestion is only a display preference. It never authorizes
/// a response. Capture each physical copy and its card-defined terms
/// before resolution, so next turn can flag any change for review.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct History {
    serial: u32,
    resolved: Vec<Source>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(super) struct Source {
    pub(super) uid: Uid,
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
    pub(super) fn changed(&self, g: &Game) -> bool {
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

    pub(super) fn previous_order(&self, side: Side) -> &[Source] {
        self.history(side)
            .filter(|h| h.serial != self.serial)
            .map_or(&[], |h| &h.resolved)
    }

    /// Learn from the first explicit choice through the automatic tail.
    /// A wholly automatic window leaves the prior preference intact.
    pub(super) fn note_turn_trigger(&mut self, side: Side, uid: Uid, selected: bool) -> Result<()> {
        let fresh = self.history(side).is_none_or(|h| h.serial != self.serial);
        if fresh && !selected {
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
            .filter(|p| p.rezzed && self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        for source in observers.into_iter().rev() {
            self.trigger_on(source, event, Some(ice))?;
        }
        Ok(())
    }

    pub(crate) fn trigger_attacked_roots(&mut self, event: Event) -> Result<()> {
        let sources = self
            .run
            .as_ref()
            .and_then(|r| self.server(&r.server))
            .into_iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect();
        self.order_triggers(event, sources, Vec::new())
    }

    pub(crate) fn trigger_rezzed_roots(&mut self, event: Event) -> Result<()> {
        let sources: Vec<_> = self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| {
                p.rezzed
                    || (event == Event::TurnEnded
                        && p.faceup
                        && p.id.card().kind == crate::Kind::Agenda)
            })
            .chain(self.hand_observers(event))
            .filter(|p| self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect();
        if sources.len() > 1
            && matches!(
                event,
                Event::RunnerRemovedTag | Event::TagAvoided | Event::FirstAgenda | Event::TurnEnded
            )
        {
            self.queue.push(Task::Triggers {
                event,
                subject: None,
                sources,
                offered: None,
                observers: Vec::new(),
            });
            return Ok(());
        }
        for source in sources.into_iter().rev() {
            self.trigger(source, event)?;
        }
        Ok(())
    }

    /// Capture the simultaneous observers before moving the target. Its
    /// own active text can react to leaving play, even when the Runner
    /// has another reaction to finish before the Corp orders these.
    pub(crate) fn corp_trash_observers(&mut self, uid: Uid) -> Result<()> {
        use Event::*;
        let first_installed = self.runner_state.trashed_installed_corp != Some(self.serial)
            && self.installed().any(|p| p.uid == uid);
        if first_installed {
            self.runner_state.trashed_installed_corp = Some(self.serial);
        }
        let first_interference = !self.stolen_this_turn && !self.trashed_corp_this_turn;
        let mut sources = Vec::new();
        let mut observers = Vec::new();
        // Intrinsic trash abilities precede the active sources. A card
        // retaining an ordinary observer on itself follows those sources.
        let installed = self
            .servers
            .iter()
            .find(|s| s.root.iter().chain(&s.ice).any(|p| p.uid == uid));
        let (origin, content) = if let Some(site) = installed {
            (
                Some(site.id.as_str()),
                site.root.iter().any(|p| p.uid == uid && p.host.is_none()),
            )
        } else if self.corp.hand.iter().any(|p| p.uid == uid) {
            (Some("hq"), true)
        } else if self.corp.deck.iter().any(|p| p.uid == uid) {
            (Some("rd"), true)
        } else if self.corp.discard.iter().any(|p| p.uid == uid) {
            (Some("archives"), false)
        } else {
            (None, false)
        };
        let local = origin.and_then(|id| self.server(id));
        let departing = self.piece(uid).filter(|p| p.rezzed);
        if departing.is_some_and(|p| self.matches_trigger(p, TrashedRezzedByRunner)) {
            sources.push(uid);
            observers.push((uid, TrashedRezzedByRunner));
        }
        let roots = self
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && p.uid != uid);
        let agendas = self.corp.scored.iter().filter(|p| {
            self.active == Side::Runner || self.matches_trigger(p, FirstCorpCardTrashedByRunner)
        });
        for card in std::iter::once(&self.corp.identity)
            .chain(roots)
            .chain(agendas)
            .chain(departing)
        {
            let event = if !self.trashed_corp_this_turn
                && self.matches_trigger(card, FirstCorpCardTrashedByRunner)
            {
                FirstCorpCardTrashedByRunner
            } else if first_installed && self.matches_trigger(card, FirstInstalledCorpTrash) {
                FirstInstalledCorpTrash
            } else if first_interference && self.matches_trigger(card, FirstInterference) {
                FirstInterference
            } else if local.is_some_and(|s| s.root.iter().any(|p| p.uid == card.uid))
                && self.matches_trigger(card, RunnerTrashedHere)
            {
                RunnerTrashedHere
            } else if content
                && local.is_some_and(|s| s.root.iter().any(|p| p.uid == card.uid))
                && self.matches_trigger(card, RunnerTrashedContentHere)
            {
                RunnerTrashedContentHere
            } else if self.matches_trigger(card, CorpCardTrashedByRunner) {
                CorpCardTrashedByRunner
            } else {
                continue;
            };
            if event != CorpCardTrashedByRunner {
                observers.push((card.uid, event));
            }
            sources.push(card.uid);
        }
        if content && let (Some(site), Some(run)) = (origin, self.run.as_ref()) {
            for (_, source) in run.persistent_trash.iter().filter(|(id, _)| id == site) {
                if self
                    .piece(*source)
                    .is_some_and(|p| self.matches_trigger(p, RunnerTrashedContentHere))
                {
                    sources.push(*source);
                    observers.push((*source, RunnerTrashedContentHere));
                }
            }
        }
        if let Some(site) = installed
            && departing.is_some_and(|p| self.matches_trigger(p, RunnerTrashedContentHere))
            && let Some(run) = self.run.as_mut()
        {
            run.persistent_trash.push((site.id.clone(), uid));
        }
        match &sources[..] {
            [] => (),
            [source] => self.trigger(
                *source,
                matched(CorpCardTrashedByRunner, *source, &observers),
            )?,
            _ => self.queue.push(Task::Triggers {
                event: CorpCardTrashedByRunner,
                subject: None,
                sources,
                offered: None,
                observers,
            }),
        }
        Ok(())
    }

    fn hand_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.corp.hand.iter().filter(move |p| {
            crate::definition(p.id).is_some_and(|d| d.hand_events.contains(&event))
        })
    }

    pub(super) fn corp_start_sources(&self) -> impl Iterator<Item = &Piece> {
        std::iter::once(&self.corp.identity)
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| s.root.iter().chain(&s.ice))
                    .filter(|p| p.rezzed || installed_start(p)),
            )
            .chain(self.corp_scored_observers())
            .chain(self.archive_observers(Event::TurnStarted))
            .chain(self.hand_observers(Event::TurnStarted))
            .filter(|p| self.matches_trigger(p, Event::TurnStarted))
    }

    pub(super) fn corp_start_triggers(&mut self) -> Result<()> {
        let sources = self.corp_start_sources().map(|p| p.uid).collect();
        self.order_triggers(Event::TurnStarted, sources, Vec::new())
    }

    fn corp_scored_observers(&self) -> impl Iterator<Item = &Piece> {
        self.corp.scored.iter().chain(
            self.runner
                .scored
                .iter()
                .filter(|p| p.score_active(Side::Runner, self.pool_version)),
        )
    }

    // Capture installed and scored Corp abilities together. They are
    // ordered only after the active Runner has resolved.
    pub(super) fn queue_corp_observers(&mut self) {
        let event = Event::OpponentTurnStarted;
        let sources: Vec<_> = self
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed)
            .chain(self.corp_scored_observers())
            .chain(self.current(Corp))
            .filter(|p| self.matches_trigger(p, event))
            .map(|p| p.uid)
            .collect();
        if !sources.is_empty() {
            self.queue.push(Task::Triggers {
                event,
                subject: None,
                sources,
                offered: None,
                observers: Vec::new(),
            });
        }
    }

    pub(crate) fn archive_observers(&self, event: Event) -> impl Iterator<Item = &Piece> {
        self.corp.discard.iter().filter(move |p| {
            crate::definition(p.id).is_some_and(|d| d.archives_event == Some(event))
        })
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
                || (crate::definition(p.id).is_some_and(|d| d.archives_event == Some(event))
                    && self.corp.discard.iter().any(|q| q.uid == uid))
                || self.corp.scored.iter().any(|agenda| agenda.uid == uid)
                || (p.score_active(Side::Runner, self.pool_version)
                    && self.runner.scored.iter().any(|a| a.uid == uid))
        })
    }

    pub(super) fn order_triggers(
        &mut self,
        event: Event,
        sources: Vec<Uid>,
        observers: Vec<(Uid, Event)>,
    ) -> Result<()> {
        self.order_triggers_on(event, None, sources, observers)
    }

    /// Keep the triggering copy bound across manual ordering and save/restore.
    pub(super) fn order_triggers_on(
        &mut self,
        event: Event,
        subject: Option<Uid>,
        mut sources: Vec<Uid>,
        observers: Vec<(Uid, Event)>,
    ) -> Result<()> {
        if event != Event::CorpCardTrashedByRunner {
            // A delayed subroutine is independent of whether its ice is
            // still rezzed. Other sources must remain active to take part.
            sources.retain(|uid| {
                matches!(
                    matched(event, *uid, &observers),
                    Event::DelayedSuccess | Event::NextEncounterUnbroken
                ) || self
                    .active_source(*uid, matched(event, *uid, &observers))
                    .is_some()
            });
        }
        if sources.is_empty() {
            return Ok(());
        }
        // Preserve the original matched order. A sibling can add a target
        // (e.g. Longevity Serum trashes a card for Precision Design).
        let manual = self.manual_windows[Corp as usize];
        let available = |&uid: &Uid| self.trigger_available(uid, matched(event, uid, &observers));
        let offered = if manual || sources.len() == 1 || sources.iter().all(available) {
            None
        } else {
            Some(
                sources
                    .iter()
                    .copied()
                    .filter(available)
                    .collect::<Box<[_]>>(),
            )
        };
        let ready = offered.as_deref().unwrap_or(&sources);
        let selected = self
            .scheduled(Corp, ready.iter().copied())
            .or_else(|| match ready {
                [] => Some(sources[0]),
                [uid] => Some(*uid),
                _ if manual => None,
                _ => self
                    .automatic_first(
                        ready
                            .iter()
                            .map(|&uid| self.order_hint(uid, matched(event, uid, &observers))),
                    )
                    .map(|index| ready[index]),
            });
        if let Some(first) = selected {
            let effect = matched(event, first, &observers);
            if sources.len() > 1 {
                sources.remove(
                    sources
                        .iter()
                        .position(|&uid| uid == first)
                        .ok_or("Unknown ability source")?,
                );
                self.queue.push(Task::Triggers {
                    event,
                    subject,
                    sources,
                    offered: None,
                    observers,
                });
            }
            if event == Event::TurnStarted {
                self.note_turn_trigger(Corp, first, false)?;
            }
            return self.trigger_on(first, effect, subject);
        }
        let first = ready[0];
        self.queue.push(Task::Triggers {
            event,
            subject,
            offered,
            sources,
            observers,
        });
        self.ask(Corp, Corp, first, Effect::Order(event))
    }

    pub(crate) fn trigger_order(&self) -> &[Uid] {
        match (self.prompt, self.queue.last()) {
            (
                Some(prompt),
                Some(Task::Triggers {
                    event,
                    sources,
                    offered,
                    ..
                }),
            ) if self.side == Corp
                && prompt.owner == Corp
                && prompt.effect == Effect::Order(*event)
                && offered.as_deref().unwrap_or(sources).first() == Some(&prompt.source) =>
            {
                offered.as_deref().unwrap_or(sources)
            }
            _ => &[],
        }
    }

    pub(crate) fn ordered_event(&self, event: Event, uid: Uid) -> Event {
        match self.queue.last() {
            Some(Task::Triggers { observers, .. }) => matched(event, uid, observers),
            _ => event,
        }
    }

    pub(super) fn select_trigger(&mut self, event: Event, uid: Uid) -> Result<()> {
        let Some(Task::Triggers {
            event: pending,
            subject,
            sources,
            observers,
            offered,
        }) = self.queue.last_mut()
        else {
            return Err("No pending abilities");
        };
        if *pending != event {
            return Err("Unexpected trigger event");
        }
        if offered.as_deref().is_some_and(|ids| !ids.contains(&uid)) {
            return Err("Unavailable ability source");
        }
        *offered = None;
        let index = sources
            .iter()
            .position(|id| *id == uid)
            .ok_or("Unknown ability source")?;
        sources.remove(index);
        let effect = matched(event, uid, observers);
        let subject = *subject;
        if event == Event::TurnStarted {
            self.note_turn_trigger(Corp, uid, true)?;
        }
        self.trigger_on(uid, effect, subject)
    }
}

fn matched(event: Event, uid: Uid, observers: &[(Uid, Event)]) -> Event {
    observers
        .iter()
        .find(|(source, _)| *source == uid)
        .map_or(event, |(_, matched)| *matched)
}

fn installed_start(p: &Piece) -> bool {
    crate::definition(p.id).is_some_and(|d| {
        d.modifiers
            .contains(&trace7_cards::Modifier::InstalledTurnStart)
    })
}

#[cfg(test)]
mod tests {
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
