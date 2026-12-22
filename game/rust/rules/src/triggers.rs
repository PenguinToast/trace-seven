//! Resolve all instructions from one source before the next simultaneous
//! ability. The remaining sources stay below any nested payments or prompts.
use crate::{
    Effect, Event, Game, Piece, Result, Side::Corp, Uid, cards, definition, effects::Task,
};

use serde::{Deserialize, Serialize};

/// A previous suggestion is only a display preference. It never authorizes
/// a response. Capture which physical copy paid out and the terms shown
/// before payment, so a final payout is marked for review next turn.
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
    advancement: i16,
    final_payout: Option<i16>,
}

impl Source {
    fn capture(g: &Game, p: &Piece) -> Self {
        let server = g
            .servers
            .iter()
            .find(|s| s.root.iter().chain(&s.ice).any(|q| q.uid == p.uid))
            .map(|s| s.id.clone());
        let final_payout = definition(p.id)
            .and_then(|d| d.turn_income)
            .and_then(|income| (p.credits <= income.amount).then_some(p.credits));
        Self {
            uid: p.uid,
            id: p.id,
            installed: p.installed,
            handle: p.handle,
            server,
            advancement: p.advancement,
            final_payout,
        }
    }
    pub(super) fn changed(&self, g: &Game) -> bool {
        g.active_source(self.uid)
            .is_none_or(|p| Self::capture(g, p) != *self)
    }
}

impl Game {
    pub(super) fn previous_order(&self) -> &[Source] {
        self.turn_order
            .as_deref()
            .filter(|h| h.serial != self.serial)
            .map_or(&[], |h| &h.resolved)
    }

    fn resolve_source(&mut self, event: Event, uid: Uid) -> Result<()> {
        if let Some(history) = self.turn_order.as_deref()
            && history.serial == self.serial
            && event == Event::TurnStarted
        {
            let p = self.active_source(uid).ok_or("Missing trigger source")?;
            let offer = Source::capture(self, p);
            if let Some(history) = self.turn_order.as_deref_mut() {
                history.resolved.push(offer);
            }
        }
        self.trigger(uid, event)
    }

    pub(super) fn corp_start_triggers(&mut self) -> Result<()> {
        let sources = std::iter::once(&self.corp.identity)
            .chain(
                self.servers
                    .iter()
                    .flat_map(|s| s.root.iter().chain(&s.ice))
                    .filter(|p| p.rezzed),
            )
            .filter(|p| cards::effects(p.id, Event::TurnStarted).next().is_some())
            .map(|p| p.uid)
            .collect();
        self.order_triggers(Event::TurnStarted, sources)
    }

    fn active_source(&self, uid: Uid) -> Option<&Piece> {
        self.piece(uid)
            .filter(|p| p.uid == self.corp.identity.uid || p.rezzed)
    }

    /// Ordinary installments commute. A final draw must be safe for every
    /// copy, without inspecting the hidden deck or ignoring hosted cards.
    fn automatic_income(&self, sources: &[Uid]) -> bool {
        let mut draws = 0;
        for &uid in sources {
            let Some(p) = self.active_source(uid) else {
                return false;
            };
            let Some(income) = definition(p.id).and_then(|d| d.turn_income) else {
                return false;
            };
            if p.credits <= income.amount {
                if self.rig.iter().any(|p| p.host == Some(uid)) {
                    return false;
                }
                draws += usize::from(income.draw_on_empty);
            }
        }
        self.corp.deck.len() >= draws
    }

    pub(super) fn order_triggers(&mut self, event: Event, mut sources: Vec<Uid>) -> Result<()> {
        sources.retain(|uid| self.active_source(*uid).is_some());
        let Some(&first) = sources.first() else {
            return Ok(());
        };
        if sources.len() == 1
            || (!self.manual_windows[Corp as usize]
                && event == Event::TurnStarted
                && self.automatic_income(&sources))
        {
            if sources.len() > 1 {
                sources.remove(0);
                self.queue.push(Task::Triggers { event, sources });
            }
            return self.resolve_source(event, first);
        }
        self.queue.push(Task::Triggers { event, sources });
        self.ask(Corp, Corp, first, Effect::Order(event))
    }

    pub(crate) fn trigger_order(&self) -> &[Uid] {
        match (self.prompt, self.queue.last()) {
            (Some(prompt), Some(Task::Triggers { event, sources }))
                if self.side == Corp
                    && prompt.owner == Corp
                    && prompt.effect == Effect::Order(*event)
                    && sources.first() == Some(&prompt.source) =>
            {
                sources
            }
            _ => &[],
        }
    }

    pub(super) fn select_trigger(&mut self, event: Event, uid: Uid) -> Result<()> {
        let Some(Task::Triggers {
            event: pending,
            sources,
        }) = self.queue.last_mut()
        else {
            return Err("No pending abilities");
        };
        if *pending != event {
            return Err("Unexpected trigger event");
        }
        let index = sources
            .iter()
            .position(|id| *id == uid)
            .ok_or("Unknown ability source")?;
        sources.remove(index);
        if event == Event::TurnStarted
            && self
                .turn_order
                .as_ref()
                .is_none_or(|h| h.serial != self.serial)
        {
            self.turn_order = Some(Box::new(History {
                serial: self.serial,
                resolved: Vec::with_capacity(sources.len() + 1),
            }));
        }
        self.resolve_source(event, uid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Action,
        Side::Runner,
        test_support::{install, restore, table},
    };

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
        let history: Vec<_> = resumed.previous_order().iter().map(|s| s.uid).collect();
        assert_eq!(history, [trap, income]);
    }
}
