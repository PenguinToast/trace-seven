//! The subject of a fact and the card causing it have independent audiences.
//! A public installation, for example, grants the new slot. It never grants
//! the previous hand handle or the physical source of the installing ability.
use super::*;
use trace7_live::manual::{CounterPurpose, Location};

impl<'a> Writer<'a> {
    /// An explicit grant for this event's board subject. The private
    /// invocation, its source and any coincidentally equal print are not
    /// evidence that a slot may be shown.
    pub(in crate::native::matches) fn subject_uid(
        &self,
        entry: &JournalEntry,
        subject: Source,
    ) -> Option<&'a str> {
        use Occurrence::*;
        let visible = match &entry.fact {
            Rezzed { card, .. }
            | Derezzed { card, .. }
            | Scored { card, .. }
            | AddedToScore { card, .. }
            | ScoreLeft { card, .. }
            | Flipped(card)
            | IdentityFace { identity: card, .. }
            | EncounterSubtype { ice: card, .. }
            | RunEnded {
                via: Some(card), ..
            }
            | Fired {
                replaced_by: Some(card),
                ..
            }
            | IceMoved {
                card, public: true, ..
            } => *card == subject,
            RootMoved { card, public, .. } => {
                *card == subject
                    && public.unwrap_or_else(|| {
                        self.known_to_viewer(*card).uid().is_some() && self.stayed_rezzed(*card)
                    })
            }
            Played { card, .. } => *card == subject && self.disclosure(entry).identifies(subject),
            Removed { card, public, .. } => {
                *card == subject && (*public || self.has_view(card.print.card().side))
            }
            Trash { card, from, .. } => {
                *card == subject
                    && (matches!(from, Location::Installed(_) | Location::Hosted)
                        || (matches!(from, Location::Hand)
                            && self.has_view(card.print.card().side)))
            }
            Installed {
                card, host, swap, ..
            } => {
                *card == subject
                    || *host == Some(subject)
                    || swap.is_some_and(|(old, public)| {
                        old == subject && (public || self.has_view(Side::Corp))
                    })
            }
            Returned {
                card,
                hand,
                reported,
                ..
            } => {
                *card == subject
                    && (*reported
                        || hand.is_none()
                        || self.has_view(card.print.card().side)
                        || self.public_swap(*card))
            }
            Rehosted { card, host, .. }
            | HostedFaceup { card, host }
            | HostedFacedown { card, host, .. } => *card == subject || *host == subject,
            Boost { source, ice, .. } => *source == subject || *ice == subject,
            IceSwap { from, .. } => from
                .iter()
                .any(|slot| slot.card == subject || slot.host == Some(subject)),
            RootSwap { from } => from.iter().any(|(card, _)| *card == subject),
            AdvancementMoved { from, to, .. } => *from == subject || *to == subject,
            Counter { card, purpose, .. } => {
                *card == subject
                    && !matches!(purpose, Some(CounterPurpose::PrivateBalance))
                    && (self.known_to_viewer(subject).uid().is_some() || self.visible_slot(subject))
            }
            _ => false,
        };
        visible.then(|| self.uid(subject))
    }

    pub(in crate::native::matches) fn hand_uid(&self, entry: &JournalEntry) -> Option<&'a str> {
        use Occurrence::*;
        let card = match entry.fact {
            HandToDeck(card)
            | DiscardedFromHand(card)
            | ToHand { card, .. }
            | Returned {
                hand: Some(card), ..
            }
            | HostedFacedown {
                hand: Some(card), ..
            }
            | Installed {
                hand: Some(card), ..
            } => card,
            _ => return None,
        };
        self.has_view(card.print.card().side)
            .then(|| self.uid(card))
    }

    pub(in crate::native::matches) fn draw_uids(&self, entry: &JournalEntry) -> Option<Value> {
        let Occurrence::Draw { side, cards } = &entry.fact else {
            return None;
        };
        self.has_view(*side).then(|| {
            cards
                .iter()
                .map(|&card| Value::from(self.uid(card)))
                .collect()
        })
    }

    pub(in crate::native::matches) fn damage_losses(&self, entry: &JournalEntry) -> Value {
        let Occurrence::Damage { lost, .. } = &entry.fact else {
            return Value::Null;
        };
        lost.iter()
            .map(|&card| {
                let mut loss = json!({"id":card.print.name()});
                if self.has_view(Side::Runner) {
                    loss["uid"] = self.uid(card).into();
                }
                loss
            })
            .collect()
    }

    pub(in crate::native::matches) fn purged(&self, entry: &JournalEntry) -> (i64, Value) {
        let Occurrence::Purged { removed, .. } = &entry.fact else {
            return (0, Value::Null);
        };
        let mut total = 0i64;
        let cards = removed
            .iter()
            .map(|&(card, amount)| {
                total += i64::from(amount);
                json!({"uid":self.uid(card),"amount":amount})
            })
            .collect();
        (total, cards)
    }
}
