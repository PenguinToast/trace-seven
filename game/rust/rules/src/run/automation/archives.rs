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
            || self.runner_state.remove_on_access.contains(&p.id)
            || !r.predictions.is_empty()
            || r.trash_next_access.is_some()
            || self.hosts_on_access(p).next().is_some()
            || self.before_archives_access(p.uid).next().is_some()
            || (p.id.card().kind == Kind::Operation
                && self.runner.identity.used != Some(self.serial)
                && self.matches_trigger(&self.runner.identity, Event::FirstOperationAccess))
        {
            return Choose;
        }
        let mut observed = breach::observes_archive(self, r, p.id);
        for event in [Event::Accessed, Event::AccessedUninstalled] {
            if self.matches_trigger(p, event) {
                // Public ordering hints are rechecked after every access.
                // The Corp's private confirmation settings do not apply.
                if !self
                    .order_hint(p.uid, event)
                    .is_some_and(|h| h.group.is_none())
                    && !crate::priority::decline_trigger(self, p.uid, event)
                {
                    return Choose;
                }
                observed = true;
            }
        }
        if p.id.card().kind == Kind::Agenda {
            let q = self.steal_quote(p);
            if (!self.cannot_steal(p, &q.taxes) && q.payable(self))
                || r.free_steals.iter().any(|&(id, _)| id == p.id)
                || self.agenda_hosts(p.uid).next().is_some()
                || self.matches_trigger(&self.corp.identity, Event::FaceupAgendaAccessed)
                || observed
            {
                return Choose;
            }
        }
        if observed { Independent } else { Deferred }
    }

    pub(super) fn automatic_archive_selection(&self, r: &Run, menu: &[Action]) -> Option<usize> {
        let mut first = None;
        let mut blocked = None;
        let mut independent = true;
        let mut many = false;
        for (i, a) in menu.iter().enumerate() {
            let order = match *a {
                Action::Encounter(Choice::Archives(uid)) => self.archive_order(r, self.piece(uid)?),
                Action::Encounter(Choice::Root(_)) => AccessOrder::Choose,
                _ => return None,
            };
            if order == AccessOrder::Deferred {
                // A missed agenda gets its own private explanation. Once
                // no decisions remain, keep those checks ahead of the
                // ordinary public tail so the tail can be grouped.
                if blocked.is_none()
                    && matches!(*a,Action::Encounter(Choice::Archives(uid))
                    if self.piece(uid).is_some_and(|p|p.id.card().kind==Kind::Agenda))
                {
                    blocked = Some(i);
                }
                continue;
            }
            independent &= order == AccessOrder::Independent;
            many |= first.is_some();
            first.get_or_insert(i);
        }
        let Some(i) = first else {
            return Some(blocked.unwrap_or(0));
        };
        if independent {
            return Some(i);
        }
        if many {
            return None;
        }
        // A Quick selection deliberately keeps even the final public pick
        // open so the Runner can assign the last host or replacement.
        if r.continuing_picks
            && matches!(menu[i],Action::Encounter(Choice::Archives(uid))
            if self.corp.discard.iter().any(|p|p.uid==uid && p.faceup))
        {
            return None;
        }
        Some(i)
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
        breach::unseen(&self.corp.discard, r)
            .filter(|p| self.archive_order(r, p) == AccessOrder::Deferred)
            .count()
    }
}
