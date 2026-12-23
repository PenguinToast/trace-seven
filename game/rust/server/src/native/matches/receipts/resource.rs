//! One transaction per ledger movement. The initiating receipt can be
//! shared by several debits. Only the debit and its account identify a
//! change, independently of the order or wording of the captions.
use super::*;
use crate::native::matches::{playback, transcript};
use trace7_live::manual::Pool as CreditPool;

/// Receipts may be announced after the charge, without changing where
/// that debit belongs among the viewer's other resource movements.
#[derive(Clone, Copy, Default)]
struct Posting {
    funding: Option<Link>,
    position: Option<usize>,
    expired: bool,
}

#[derive(Clone, Copy)]
enum Account {
    Pool,
    Run,
    Stored(Source),
    Tags,
    BadPublicity,
}

impl Account {
    /// Stable domain keys for transaction IDs and the wire protocol.
    fn key(self) -> &'static str {
        match self {
            Self::Pool => "credits",
            Self::Run => "runCredits",
            Self::Stored(_) => "storedCredits",
            Self::Tags => "tags",
            Self::BadPublicity => "badPub",
        }
    }
}

impl Writer<'_> {
    /// The debit determines account, amount and transaction identity.
    /// A purchase or first funding share can provide a different owner.
    pub(in crate::native::matches) fn resource(
        &mut self,
        owner: &JournalEntry,
        debit: &JournalEntry,
    ) {
        self.post(owner, debit, Posting::default());
    }

    pub(in crate::native::matches) fn funding_receipt(&self, id: EventId) -> Option<Link> {
        self.resource_owner(id)
    }

    pub(super) fn balance(&mut self, entry: &JournalEntry, expired: bool) {
        self.post(
            entry,
            entry,
            Posting {
                expired,
                ..Posting::default()
            },
        );
    }

    pub(in crate::native::matches) fn payment(
        &mut self,
        owner: &JournalEntry,
        debit: &JournalEntry,
        position: Option<usize>,
        funding: Option<Link>,
    ) {
        self.post(
            owner,
            debit,
            Posting {
                position,
                funding,
                expired: false,
            },
        );
    }

    fn post(&mut self, owner: &JournalEntry, debit: &JournalEntry, posting: Posting) {
        use Account::*;
        let emit = |w: &mut Self, side, account, amount| {
            let row = w.resource_row(owner, debit, side, account, amount, posting);
            if let Some(index) = posting.position {
                w.report.resources.insert(index, row);
            } else {
                w.report.resources.push(row);
            }
        };
        match debit.fact {
            Occurrence::Credits(t) => {
                let amount = i32::from(t.delta);
                match t.pool {
                    CreditPool::Credits => emit(self, t.side, Pool, amount),
                    CreditPool::Run => emit(self, t.side, Run, amount),
                    CreditPool::Hosted { card, .. } => emit(self, t.side, Stored(card), amount),
                    CreditPool::Payout { card, .. } => {
                        let pool_first =
                            transcript::style(self.bank_disclosure(debit, card).print()).pool_first;
                        if pool_first {
                            emit(self, t.side, Pool, amount);
                        }
                        emit(self, card.print.card().side, Stored(card), -amount);
                        if !pool_first {
                            emit(self, t.side, Pool, amount);
                        }
                    }
                }
            }
            Occurrence::Counter {
                card,
                kind: CounterKind::Credits,
                delta,
                ..
            } => emit(self, card.print.card().side, Stored(card), delta.into()),
            Occurrence::Tags { delta, .. } => emit(self, Side::Runner, Tags, delta),
            Occurrence::BadPublicity(n) => emit(self, Side::Corp, BadPublicity, n.into()),
            Occurrence::RunStarted { bad_publicity, .. } => {
                emit(self, Side::Runner, Run, bad_publicity.into())
            }
            Occurrence::RunCreditsExpired(n) => emit(self, Side::Runner, Run, -i32::from(n)),
            _ => unreachable!("only resource journal entries have accounts"),
        }
    }

    fn pending_payment(&self, row: &mut Value, entry: &JournalEntry, source: Disclosure<'_>) {
        row["cause"] = match entry.origin.cause {
            Cause::Rule(r) if source.print().is_none() => self.rule_cause(entry, r),
            _ => source.linked_cause(self.g),
        };
        if let Some(action) = source.action(self.g) {
            row["action"] = action;
        }
    }

    fn resource_row(
        &mut self,
        entry: &JournalEntry,
        debit: &JournalEntry,
        side: Side,
        account: Account,
        amount: i32,
        posting: Posting,
    ) -> Value {
        let kind = account.key();
        let bank = match account {
            Account::Stored(card) => Some(card),
            _ => None,
        };
        let pool = matches!(account, Account::Pool);
        let payment = matches!(debit.fact, Occurrence::Credits(t) if t.is_payment());
        let owner = self.resource_owner(entry.id);
        let mut row = json!({"side":side,"kind":kind,"amount":amount,
            "transactionId":self.g.journal_transaction(debit.id,kind)});
        let toll = self.run_toll(entry);
        let rez = unannounced_rez(entry);
        let pending_play = self.pending_play_source(entry);
        let source = self.resource_disclosure(entry, payment);
        if payment {
            row["reason"] = "paid".into();
        }
        if (payment && rez.is_some()) || pending_play.is_some() {
            // A further cost can interrupt the announcement. Only the
            // payer knows the print, without a public slot or action.
            row["owner"] = "payment".into();
            row["cause"] = source.cause();
        } else if matches!(
            entry.fact,
            Occurrence::Counter {
                kind: CounterKind::Credits,
                ..
            }
        ) && owner.is_none()
        {
            // A deposit needs no new log entry. A bank which leaves the
            // board can also lose its balance without a trash receipt.
            row["owner"] = if amount < 0 && !posting.expired {
                "movement"
            } else {
                "bank"
            }
            .into();
            self.pending_payment(&mut row, entry, source);
        } else if matches!(entry.fact, Occurrence::RunCreditsExpired(_)) && owner.is_none() {
            row["owner"] = "unannounced".into();
            row["cause"] = rule("run");
        } else if Self::unnamed_gain(entry) {
            row["owner"] = "unannounced".into();
            row["cause"] = source.cause();
        } else if matches!(entry.fact, Occurrence::Credits(t) if t.purpose.is_some_and(PaymentReason::included))
        {
            // A bid or break can pause before its result. No log slot
            // or event has been consumed for this payment yet.
            row["owner"] = "payment".into();
            self.pending_payment(&mut row, entry, source);
        } else {
            let link = owner.expect("resource movement has an event");
            row["cause"] = link.cause(self.g);
            row["owner"] = link.at.into();
            if let Some(action) = self.resource_action(entry, link) {
                row["action"] = action;
            }
        }
        if let Some(toll) = toll {
            toll.label(&mut row);
        } else if let Some(card) = self.system_reward(entry) {
            let name = card.card().title.as_str();
            row["activation"] = "system".into();
            row["sourceMessage"] = json!({"key":name});
            row["source"] = name.into();
        } else if let Some(print) = source.print() {
            if matches!(entry.fact, Occurrence::Credits(t) if t.purpose == Some(PaymentReason::Refund))
            {
                row["activation"] = "refund".into();
            }
            let message = source.title().expect("disclosed print has title");
            row["source"] = if entry.origin.face != 0 {
                playback::messages::english(&message)
                    .expect("valid source title")
                    .into()
            } else {
                print.card().title.as_str().into()
            };
            row["sourceMessage"] = message;
            row["sourceId"] = print.name().into();
            if let Some(card) = source.copy() {
                if self.g.player(print.card().side).identity.uid == card.uid {
                    row["identity"] = print.name().into();
                }
                if self.shows_source_slot(entry, card, pool && amount > 0)
                    && let Some(uid) = source.uid()
                {
                    row["sourceUid"] = uid.into();
                }
            }
        } else {
            let label = if matches!(entry.fact, Occurrence::RunStarted { .. }) {
                "Bad publicity"
            } else if matches!(entry.fact, Occurrence::RunCreditsExpired(_)) {
                row["reason"] = "expired".into();
                "Run ends"
            } else if rez.is_some() {
                "Rez"
            } else if matches!(entry.origin.cause, Cause::Rule(Rule::RemoveTag { .. })) {
                "Remove tag"
            } else if payment
                && matches!(entry.fact, Occurrence::Credits(t)
                if matches!(t.purpose, Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })))
            {
                "Access"
            } else if payment && matches!(entry.fact, Occurrence::Installed { .. }) {
                "Install"
            } else if payment
                && matches!(
                    entry.fact,
                    Occurrence::Counter {
                        kind: CounterKind::Advancement,
                        ..
                    }
                )
            {
                "Advance"
            } else if pending_play.is_some() {
                "Play"
            } else if payment {
                "Payment"
            } else if self.command == "credit"
                && matches!(entry.origin.cause, Cause::Rule(Rule::Action))
            {
                row["activation"] = "credit".into();
                "Gain credit"
            } else {
                "Card ability"
            };
            row["sourceMessage"] = json!({"key":label});
            row["source"] = label.into();
        }
        if let Some(bank) = bank {
            let bank = self.bank_disclosure(debit, bank);
            if let Some(print) = bank.print() {
                row["bankMessage"] = trace7_live::manual::view::printed_title(print);
                row["bank"] = print.card().title.as_str().into();
            }
            if let Some(uid) = bank.uid() {
                row["bankUid"] = uid.into();
            }
        }
        if posting.expired {
            row["reason"] = "expired".into();
        }
        if let Some(link) = posting.funding {
            row["fundingAt"] = link.at.into();
            row["fundingEvent"] = link.reference(self.g);
            // When a break pauses for targets, its public bank spend
            // already has a receipt but the purchase does not.
            if debit.id == entry.id {
                row["owner"] = link.at.into();
                row["cause"] = link.cause(self.g);
            }
        }
        row
    }

    /// This is a display convention for an already authorized handle. An
    /// account can be public in the score area as well as while installed.
    fn shows_source_slot(&self, entry: &JournalEntry, source: Source, gain: bool) -> bool {
        match entry.fact {
            Occurrence::Tags { .. } | Occurrence::BadPublicity(_) => entry.origin.public_slot,
            Occurrence::Credits(trace7_live::manual::Transaction {
                pool: CreditPool::Payout { card, .. },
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
        }
    }
}
