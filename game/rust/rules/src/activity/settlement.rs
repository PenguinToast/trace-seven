//! A debit, the result it buys and its causal parent are independent facts.
//! Bind the debit to the instruction while charging the account. The instruction
//! explicitly acknowledges the result only after it commits. A cancelled cost
//! or a lethal additional cost can therefore never borrow another announcement.
use super::{EventId, EventRef, Game, ModifierChange, PaymentReason, Receipt};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct OpenDebit {
    invocation: u64,
    debit: EventId,
    purpose: PaymentReason,
}

impl PaymentReason {
    fn deferred(self) -> bool {
        use PaymentReason::*;
        matches!(
            self,
            Trace
                | Psi
                | Break
                | Play(_)
                | Install(_)
                | Rez(_)
                | Advance(_)
                | PowerAndStealth(_)
                | RemoveTag
        )
    }

    fn same_purchase(self, other: Self) -> bool {
        match (self, other) {
            // The public announcement receives a fresh handle when the
            // played card leaves the player's hand.
            (Self::Play(a), Self::Play(b)) => a.uid == b.uid && a.print == b.print,
            _ => self == other,
        }
    }
}

impl Game {
    pub(super) fn open_debit(&mut self, purpose: PaymentReason, event: EventRef) {
        if purpose.deferred() {
            self.queue.debits.push(OpenDebit {
                invocation: event.origin.invocation,
                debit: event.id,
                purpose,
            });
        }
    }

    /// An instruction can pay from several accounts, or both seats can pay
    /// a bid. Each debit belongs to precisely one committed result. Keep
    /// unfinished purchases across a prompt, save and restore.
    pub(crate) fn settle_payment(&mut self, purchase: PaymentReason, result: Option<EventRef>) {
        let (Some(result), Some(log)) = (result, self.activity.as_mut()) else {
            return;
        };
        self.queue.debits.retain(|open| {
            if open.invocation != result.origin.invocation || !open.purpose.same_purchase(purchase)
            {
                return true;
            }
            log.modifiers.push(ModifierChange::Settlement {
                debit: open.debit,
                result: result.id,
            });
            false
        });
    }

    pub(super) fn retire_cancelled_debits(&mut self) {
        if self.queue.debits.is_empty() {
            return;
        }
        let mut outstanding = std::mem::take(&mut self.queue.debits);
        outstanding.retain(|open| {
            self.pending_receipts()
                .any(|key| key == Receipt::Invocation(open.invocation))
        });
        self.queue.debits = outstanding;
    }
}
