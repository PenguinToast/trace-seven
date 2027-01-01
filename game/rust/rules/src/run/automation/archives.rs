//! Smart chooses an order over the complete legal set. Each card still
//! resolves as its own access, with fresh costs, observers and disclosure.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AccessOrder {
    /// Can wait until after all choices. A later access may enable a tool.
    Deferred,
    /// Needs a real access for its effects, but order between these
    /// accesses alone cannot affect the result.
    Independent,
    Choose,
}

impl Game {
    fn archive_order(&self, r: &Run, p: &Piece) -> AccessOrder {
        use AccessOrder::*;
        // No eligibility or price queries against an unknown title.
        if !p.faceup
            || self.runner_state.access_removal(p.id).is_some()
            || !r.run_effects().predictions.is_empty()
            || r.run_effects().trash_next_access.is_some()
            || self.hosts_on_access(p).next().is_some()
            || self.before_archives_access(p.uid).next().is_some()
            || (p.id.card().kind == Kind::Operation
                && self.first_operation_available()
                && self.matches_trigger(&self.runner.identity, Event::FirstOperationAccess))
        {
            return Choose;
        }
        let mut observed = breach::observes_archive(self, r, p.id);
        for instruction in breach::archive_instructions(self, p) {
            // Public ordering hints are rechecked after every access.
            // The Corp's private confirmation settings do not apply.
            let source = instruction.source;
            let event = instruction.event;
            if !self
                .order_hint(source, event)
                .is_some_and(|h| h.group.is_none())
                && !crate::priority::decline_trigger(self, source, event)
            {
                return Choose;
            }
            observed = true;
        }
        if p.id.card().kind == Kind::Agenda {
            let q = self.steal_quote(p);
            if q.payable()
                || r.run_effects()
                    .free_steals
                    .iter()
                    .any(|&(id, _)| id == p.id)
                || self.agenda_hosts(p.uid).next().is_some()
                || observed
            {
                return Choose;
            }
        }
        if observed { Independent } else { Deferred }
    }

    pub(super) fn automatic_archive_selection(&self, r: &Run, menu: &[Action]) -> Option<usize> {
        // Resolve in breach order. A request can present the same legal
        // accesses in any order without changing which physical card is next.
        if r.choices.len() != menu.len() {
            return None;
        }
        let mut first = None;
        let mut blocked = None;
        let mut independent = true;
        let mut many = false;
        for &choice in &r.choices {
            let order = match choice {
                Choice::Archives(uid) => {
                    let card = self.piece(uid)?;
                    let order = self.archive_order(r, card);
                    // Keep missed agendas ahead of the ordinary public tail
                    // so each gets its own private explanation.
                    if order == AccessOrder::Deferred && card.id.card().kind == Kind::Agenda {
                        blocked.get_or_insert(choice);
                    }
                    order
                }
                Choice::Root(_) => AccessOrder::Choose,
                _ => return None,
            };
            if order == AccessOrder::Deferred {
                continue;
            }
            independent &= order == AccessOrder::Independent;
            many |= first.is_some();
            first.get_or_insert(choice);
        }
        let next = match first {
            None => blocked.or_else(|| r.choices.first().copied())?,
            Some(choice) if independent => choice,
            Some(_) if many => return None,
            // Leave the last public pick open to assign a host or replacement.
            Some(Choice::Archives(uid))
                if r.breach.continuing_picks
                    && self.corp.discard.iter().any(|p| p.uid == uid && p.faceup) =>
            {
                return None;
            }
            Some(choice) => choice,
        };
        menu.iter().position(|a| *a == Action::Encounter(next))
    }

    pub(crate) fn deferred_discard(&self, uid: Uid) -> bool {
        self.run.as_ref().is_some_and(|r| {
            r.phase == SelectAccess
                && self.archives_quick()
                && self
                    .piece(uid)
                    .is_some_and(|p| self.archive_order(r, p) == AccessOrder::Deferred)
        })
    }

    /// The player-facing count excludes the automatic tail only. The
    /// authoritative access cursor, journal and AI retain the full count.
    pub fn deferred_archives_count(&self) -> usize {
        let Some(r) = self.run.as_ref().filter(|r| {
            // The original access remains visible during a stolen agenda's
            // follow-up. Handing priority to the Corp must not expand the
            // Runner's display to include the automatic tail.
            self.archives_quick()
                && ((matches!(r.phase, SelectAccess | Access) && self.side == Side::Runner)
                    || (r.phase == Window::Breach
                        && breach::viewed_access(self, Side::Runner).is_some()))
        }) else {
            return 0;
        };
        breach::unseen_archives(self, r)
            .filter(|p| self.archive_order(r, p) == AccessOrder::Deferred)
            .count()
    }
}
