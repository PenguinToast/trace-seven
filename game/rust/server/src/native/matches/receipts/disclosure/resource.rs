//! The instruction, the purchase and every contributing account have
//! independent audiences. A public bank does not announce what it paid for.
use super::super::*;
use trace7_live::manual::{Pool, PrintId};

impl<'a> Writer<'a> {
    fn private_print(&self, card: Source, owner: Side) -> Disclosure<'a> {
        if self.has_view(owner) {
            Disclosure::printed(card.print)
        } else {
            Disclosure::hidden()
        }
    }

    /// The bank can leave play before the next snapshot. An explicit
    /// retirement records visibility before handle rotation. An account on
    /// the invoking copy is limited to that invocation's own disclosure.
    pub(in crate::native::matches::receipts) fn bank_disclosure(
        &self,
        entry: &JournalEntry,
        card: Source,
    ) -> Disclosure<'a> {
        match entry.fact {
            Occurrence::Counter {
                card: bank,
                purpose,
                ..
            } if bank == card => match purpose {
                Some(CounterPurpose::PrivateBalance) => {
                    return self.private_print(card, card.print.card().side);
                }
                Some(CounterPurpose::RetiredBalance) => {
                    return Disclosure::known(card, self.uid(card));
                }
                _ => {}
            },
            Occurrence::Credits(trace7_live::manual::Transaction {
                pool: Pool::Hosted { card: bank, .. } | Pool::Payout { card: bank, .. },
                ..
            }) if bank == card => {}
            _ => return Disclosure::hidden(),
        }
        if entry.origin.cause.source() == Some(card) {
            return self.disclosure(entry);
        }
        self.known_to_viewer(card)
    }

    /// Captions can name only a publicly identifiable paying account.
    /// Derive both fields from the debit itself.
    pub(in crate::native::matches) fn paying_bank(
        &self,
        entry: &JournalEntry,
    ) -> Option<(PrintId, &'a str)> {
        let Occurrence::Credits(trace7_live::manual::Transaction {
            pool: Pool::Hosted { card, .. },
            ..
        }) = entry.fact
        else {
            return None;
        };
        let bank = self.bank_disclosure(entry, card);
        Some((bank.print()?, bank.uid()?))
    }

    /// Only announced surcharge providers are public. The agenda itself is
    /// disclosed separately at most as a print, never as a trackable copy.
    pub(in crate::native::matches::receipts) fn steal_fees(
        &self,
        entry: &JournalEntry,
    ) -> Option<impl Iterator<Item = (Disclosure<'a>, u8)> + '_> {
        let (printed, sources) = self
            .events
            .journal
            .iter()
            .find_map(|fact| match &fact.fact {
                Occurrence::StealFees { printed, sources } if fact.parent == Some(entry.id) => {
                    Some((*printed, sources))
                }
                _ => None,
            })?;
        let agenda = printed.then(|| (self.access_disclosure(entry), 0));
        Some(
            agenda.into_iter().chain(
                sources
                    .iter()
                    .map(|&card| (Disclosure::known(card, self.uid(card)), 0)),
            ),
        )
    }

    pub(in crate::native::matches::receipts) fn charging_card(
        &self,
        card: Source,
        face: u8,
    ) -> Disclosure<'a> {
        self.known_to_viewer(card).with_face(face)
    }

    fn access_disclosure(&self, entry: &JournalEntry) -> Disclosure<'a> {
        match entry.fact {
            Occurrence::Credits(trace7_live::manual::Transaction {
                purpose:
                    Some(
                        PaymentReason::Steal { card, public }
                        | PaymentReason::Trash { card, public },
                    ),
                ..
            }) if public || self.has_view(Side::Runner) => Disclosure::printed(card.print),
            _ => Disclosure::hidden(),
        }
    }

    pub(in crate::native::matches) fn access_cost(
        &mut self,
        entry: &JournalEntry,
    ) -> Option<PrintId> {
        if matches!(entry.fact, Occurrence::Credits(t) if matches!(
            t.purpose, Some(PaymentReason::Steal { public:false, .. } | PaymentReason::Trash { public:false, .. })
        )) {
            // A public surcharge on a private access has a different
            // explanation for an observer, independent of either player.
            self.report.sparse = true;
        }
        self.access_disclosure(entry).print()
    }

    /// A receipt can name the target of an install or a rez while the
    /// causal action remains the ability authorizing that purchase.
    pub(in crate::native::matches::receipts) fn resource_disclosure(
        &mut self,
        entry: &JournalEntry,
        payment: bool,
    ) -> Disclosure<'a> {
        if let Some(card) = unannounced_rez(entry).or_else(|| self.pending_play_source(entry)) {
            self.report.sparse = true;
            return self.private_print(card, card.print.card().side);
        }
        match entry.fact {
            Occurrence::RunStarted { .. } | Occurrence::RunCreditsExpired(_) => {
                Disclosure::hidden()
            }
            Occurrence::Rezzed { card, .. } if payment => Disclosure::printed(card.print),
            Occurrence::Installed { card, public, .. } if payment => {
                if public {
                    Disclosure::printed(card.print)
                } else {
                    self.report.sparse = true;
                    self.private_print(card, card.print.card().side)
                }
            }
            Occurrence::Credits(t)
                if matches!(
                    t.purpose,
                    Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })
                ) =>
            {
                self.access_disclosure(entry)
            }
            _ => self.disclosure(entry),
        }
    }

    pub(in crate::native::matches::receipts) fn resource_activation(
        &self,
        entry: &JournalEntry,
        owner: Link,
    ) -> Option<super::Activation<'a>> {
        if let Some(current) = self.current
            && current.entry == entry.id
            && current.link == owner
        {
            return current.activation;
        }
        self.disclosure(entry).activation()
    }

    pub(in crate::native::matches) fn system_reward(
        &self,
        entry: &JournalEntry,
    ) -> Option<PrintId> {
        if !matches!(entry.fact, Occurrence::Credits(t) if t.delta > 0)
            || !matches!(entry.origin.cause, Cause::CardOnly(_))
        {
            return None;
        }
        let print = self.disclosure(entry).print()?;
        trace7_live::manual::cards::definition(print)?.system?;
        Some(print)
    }
    /// This is a display convention for an already authorized handle. An
    /// account can be public in the score area as well as while installed.
    pub(in crate::native::matches::receipts) fn resource_slot(
        &self,
        entry: &JournalEntry,
        disclosed: Disclosure<'a>,
        gain: bool,
    ) -> Option<&'a str> {
        let source = disclosed.copy()?;
        let visible = match entry.fact {
            Occurrence::Tags { .. } | Occurrence::BadPublicity(_) => entry.origin.public_slot,
            Occurrence::Credits(trace7_live::manual::Transaction {
                pool: Pool::Payout { card, .. },
                ..
            }) if card == source => gain,
            _ => {
                gain && !matches!(entry.origin.cause, Cause::Play(_))
                    && (entry.origin.public_slot
                        || self.visible_slot(source)
                        || (matches!(entry.origin.cause, Cause::Card(_))
                            && self
                                .report
                                .links
                                .active
                                .contains_key(&Receipt::Invocation(entry.origin.invocation))))
            }
        };
        visible.then(|| disclosed.uid()).flatten()
    }
}
