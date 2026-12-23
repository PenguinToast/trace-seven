//! Forecast a single paid window without resolving card text, spending
//! credits, making random draws or advancing either seat's real priority.
use super::{Action, Game, Phase, Side, Uid, Window, combined_movement, definition, toll};
use trace7_cards::{Event, Modifier};

impl Game {
    /// The caller compares the offered choices again after the actual play.
    /// An intervening prompt or different offer always cancels a requested pass.
    pub fn preview_approach(&self, action: &Action) -> Option<Self> {
        let run = self.run.as_ref()?;
        if self.phase != Phase::Run
            || self.winner.is_some()
            || self.funding.is_some()
            || run.suspended.is_some()
            || run.early.is_some()
        {
            return None;
        }
        match (self.side, action) {
            (Side::Runner, Action::Continue)
                if (run.phase == Window::JackOut || combined_movement(self))
                    && !run.jack_locked() =>
            {
                self.next_approach(run.position.saturating_sub(1), false)
            }
            (Side::Corp, Action::Rez { uid, cost })
                if run.phase == Window::ApproachIce && run.ice == Some(*uid) =>
            {
                self.preview_rez(*uid, *cost)
            }
            _ => None,
        }
    }

    /// Forecast the other seat's paid window after movement. With faceup
    /// ice, or an intervening trigger, the Corp acts before approach.
    pub fn prepare_approach(&self) -> Option<Self> {
        let run = self.run.as_ref()?;
        if self.phase != Phase::Run
            || self.winner.is_some()
            || self.funding.is_some()
            || run.suspended.is_some()
            || run.early.is_some()
        {
            return None;
        }
        match run.phase {
            Window::Movement | Window::JackOut
                if self.side == Side::Runner
                    && !run.jack_locked()
                    && (run.phase == Window::JackOut || combined_movement(self)) =>
            {
                self.next_approach(run.position.saturating_sub(1), true)
            }
            Window::Inward => self.next_approach(run.position, false),
            _ => None,
        }
    }

    fn next_approach(&self, position: usize, before_faceup: bool) -> Option<Self> {
        let run = self.run.as_ref()?;
        let site = self.server(&run.server)?;
        let (window, ice) = if position == 0 {
            (Window::ApproachServer, None)
        } else {
            let p = site.ice.get(position - 1)?;
            let intervenes = toll::runner_approach(self, p.uid).is_some()
                || site
                    .root
                    .iter()
                    .any(|p| p.rezzed && self.matches_trigger(p, Event::ApproachIce));
            if before_faceup && (p.rezzed || intervenes) {
                (Window::Inward, None)
            } else if intervenes {
                return None;
            } else {
                (Window::ApproachIce, Some(p.uid))
            }
        };
        let mut next = self.clone();
        let r = next.run.as_mut()?;
        r.position = position;
        r.ice = ice;
        r.moving = None;
        r.subs.clear();
        r.manual = false;
        r.open(window);
        next.passed = false;
        Some(next)
    }

    fn preview_rez(&self, uid: Uid, cost: i16) -> Option<Self> {
        let ice = self.piece(uid)?;
        let def = definition(ice.id)?;
        if ice.rezzed
            || ice.id.card().unique
            || self.heist.is_some()
            || def.rez_cost.is_some()
            || def.recurring_credits().is_some()
            || cost < 0
            || cost > self.corp.credits
            || cost > 0 && self.rez_funds(uid) != self.corp.credits
            || !self.actions().contains(&Action::Rez { uid, cost })
        {
            return None;
        }
        let mut next = self.clone();
        next.corp.credits -= cost;
        next.passed = false;
        // Uniqueness, recurring credits and additional costs were excluded.
        // Activate only the physical copy. Never execute on-rez triggers here.
        next.activate(uid, cost).ok()?;
        let observer = |p: &crate::Piece, events: &[Event]| {
            events.iter().any(|&event| next.matches_trigger(p, event))
        };
        if observer(
            next.piece(uid)?,
            &[Event::Rezzed, Event::RezzedAgainstThisServer],
        ) || next.corp_targets().filter(|p| p.rezzed).any(|p| {
            observer(
                p,
                &[
                    Event::CardRezzed,
                    Event::IceRezzed,
                    Event::IceRezzedHere,
                    Event::ForeignCorpCard,
                ],
            )
        }) || observer(&next.corp.identity, &[Event::FirstAdvertisementRez])
            || definition(next.corp.identity.id).is_some_and(|id| {
                id.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::GrantOnRez { .. }))
            })
            || crate::runner::active(&next).any(|p| {
                observer(p, &[Event::IceRezzed])
                    || !self.runner_state.ice_rezzed && observer(p, &[Event::FirstIceRezzed])
                    || p.host == Some(uid) && observer(p, &[Event::HostRezzed])
            })
        {
            return None;
        }
        Some(next)
    }
}
