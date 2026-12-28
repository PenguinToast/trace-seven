//! Stat samples can outlive the journal's slot index. Derive handles only
//! from an authenticated target pair, contribution or announced invocation.
use super::*;
use trace7_live::manual::ModifierChange;

pub(in super::super) enum StatField {
    Suppression,
    Advancement,
    Strength,
    IceTypes,
    Subroutines(Vec<Option<usize>>),
}

impl Writer<'_> {
    pub(in super::super) fn stat_row(
        &self,
        target: Source,
        stat: StatField,
        from: Value,
        to: Value,
    ) -> Option<Value> {
        let before = self.events.prior.as_ref()?.card(target)?;
        let after = self.events.after.card(target)?;
        let side = target.print.card().side;
        if matches!(stat, StatField::Suppression) {
            if before.suppressed_by.is_some() == after.suppressed_by.is_some() {
                return None;
            }
        } else if !(self.has_view(side) || (before.public && after.public)) {
            return None;
        }
        let name = match stat {
            StatField::Suppression => "suppression",
            StatField::Advancement => "advancement",
            StatField::Strength => "strength",
            StatField::IceTypes => "iceTypes",
            StatField::Subroutines(_) => "subroutines",
        };
        let mut row = json!({"stat":name, "side":side, "uid":self.g.journal_handle(target), "from":from,"to":to});
        if let StatField::Subroutines(previous) = stat {
            row["previousRows"] = json!(previous);
        }
        Some(row)
    }

    /// Stat snapshots live across decisions. A public play in this move
    /// or an explicitly retained play origin may identify the activation.
    /// A card's print alone never names an invocation.
    pub(in super::super) fn stat_source(&self, row: &mut Value, source: Source) -> Value {
        let plays = self
            .events
            .journal
            .iter()
            .filter_map(|e| {
                matches!(e.fact, Occurrence::Played { card, .. } if card == source)
                    .then_some(e.origin)
            })
            .chain(self.events.after.plays().iter().copied())
            .chain(
                self.events
                    .prior
                    .iter()
                    .flat_map(|sample| sample.plays().iter().copied()),
            )
            .filter(|o| o.cause == Cause::Play(source));
        // A public modifier can identify a copy without identifying which
        // of several plays of that copy caused it. Never pick the first.
        let announced = |origin: Origin| {
            self.report
                .links
                .active
                .contains_key(&Receipt::Invocation(origin.invocation))
        };
        let mut play: Option<Origin> = None;
        let mut public = false;
        let mut repeated = false;
        for origin in plays {
            public |= announced(origin);
            if let Some(previous) = play {
                repeated |= previous.invocation != origin.invocation;
            }
            play = Some(origin);
        }
        if !repeated
            && public
            && let Some(origin) = play
        {
            return self.stat_activation(origin, row);
        }
        // A visible modifier may outlive its place on the board. Require
        // evidence of that exact contribution or a public declaration.
        if public
            || self.events.prior.iter().chain([&self.events.after]).any(|sample| {
                sample.public_contributor(source) || sample.card(source).is_some_and(|card| {
                    card.public || self.has_view(source.print.card().side)
                })
            })
            || self.events.modifiers.iter().any(|change| {
                matches!(*change, ModifierChange::AddType {source: card, ..} if card == source)
            })
        {
            return Disclosure::known(source, &self.g.journal_handle(source)).cause();
        }
        Disclosure::hidden().cause()
    }

    /// A modifier can expire long after its source has left the board.
    /// Use the original public slot or that audience's announcement, never
    /// the current location of a card with the same name.
    pub(in super::super) fn stat_activation(&self, origin: Origin, row: &mut Value) -> Value {
        let Some(card) = origin.cause.source() else {
            return Disclosure::hidden().cause();
        };
        // A caller's Origin alone cannot manufacture a public slot.
        let recorded = self.events.journal.iter().any(|event| {
            event.origin == origin && matches!(event.fact, Occurrence::Boost { .. } | Occurrence::Played { .. })
        }) || self.events.modifiers.iter().any(|change| {
            matches!(*change, ModifierChange::Weaken {origin: cause, ..} if cause == origin)
        }) || self.events.prior.iter().chain([&self.events.after]).any(|sample| sample.retains(origin));
        if !recorded {
            return Disclosure::hidden().cause();
        }
        let link = self
            .report
            .links
            .active
            .get(&Receipt::Invocation(origin.invocation))
            .copied();
        if !origin.public_slot && link.is_none() {
            return Disclosure::hidden().cause();
        }
        // Modifier snapshots can survive the event index, so generate the
        // handle from the authorized origin itself. A stat target must
        // never supply the physical handle of its activating card.
        let uid = self.g.journal_handle(card);
        let disclosed = Disclosure::authorized(card, &uid, origin, link, None);
        if row.get("action").is_none()
            && let Some(action) = disclosed.action(self.g)
        {
            row["action"] = action;
        }
        disclosed.linked_cause(self.g)
    }
}
