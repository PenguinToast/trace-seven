//! Payments.spend recorded one entry per nonzero debit in account order.
//! Keep the payer, amount and then-current account handle. Labels, log
//! ordinals, action captions and later card locations have no role here.
use serde_json::Value;
use trace7_archive::{Error, Position, Viewer};
use trace7_rules::{Game, Pool, Side, Transaction, pay::Source};

#[derive(PartialEq, Eq)]
enum Account {
    Pool,
    Run,
    Stored(Option<String>),
}

pub(super) struct Debit {
    side: Side,
    account: Account,
    delta: i16,
}

pub(super) fn payments(g: &Game) -> impl Iterator<Item = &Transaction> {
    g.activity().transactions().filter(|t| t.is_payment())
}

impl Debit {
    pub(super) fn read(resources: Option<&Value>) -> Result<Vec<Self>, Error> {
        let Some(rows) = resources else {
            return Ok(Vec::new());
        };
        rows.as_array()
            .ok_or(Error::Invalid)?
            .iter()
            .filter(|r| r["reason"] == "paid")
            .map(|r| {
                let side = match r["side"].as_str() {
                    Some("corp") => Side::Corp,
                    Some("runner") => Side::Runner,
                    _ => return Err(Error::Invalid),
                };
                let delta = r["amount"]
                    .as_i64()
                    .and_then(|n| i16::try_from(n).ok())
                    .filter(|&n| n < 0 && n != i16::MIN)
                    .ok_or(Error::Invalid)?;
                let bank = r
                    .get("bankUid")
                    .map(|v| {
                        v.as_str()
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                            .ok_or(Error::Invalid)
                    })
                    .transpose()?;
                let account = match r["kind"].as_str() {
                    Some("credits") if bank.is_none() => Account::Pool,
                    Some("runCredits") if bank.is_none() && side == Side::Runner => Account::Run,
                    Some("storedCredits") => Account::Stored(bank),
                    _ => return Err(Error::Invalid),
                };
                Ok(Self {
                    side,
                    account,
                    delta,
                })
            })
            .collect()
    }

    pub(super) fn load(position: &Position) -> Result<Vec<Self>, Error> {
        Self::reconcile(
            position.recorded_resources(Viewer::Runner)?.as_ref(),
            position.recorded_resources(Viewer::Corp)?.as_ref(),
        )
    }

    fn reconcile(runner: Option<&Value>, corp: Option<&Value>) -> Result<Vec<Self>, Error> {
        // Every TS audience received the same ordered charges, even for
        // private accesses. Use the paying seat's copy handle, never a
        // disclosure belonging to the other player.
        if runner.is_none() || corp.is_none() {
            let present = if runner.is_some() {
                Side::Runner
            } else {
                Side::Corp
            };
            let mut rows = Self::read(runner.or(corp))?;
            for row in &mut rows {
                if row.side != present
                    && let Account::Stored(uid) = &mut row.account
                {
                    *uid = None;
                }
            }
            return Ok(rows);
        }
        let mut runner = Self::read(runner)?;
        let corp = Self::read(corp)?;
        if runner.len() != corp.len() {
            return Err(Error::Invalid);
        }
        for (r, c) in runner.iter_mut().zip(corp) {
            let same_account = match (&r.account, &c.account) {
                (Account::Stored(a), Account::Stored(b)) => a.is_none() || b.is_none() || a == b,
                (a, b) => a == b,
            };
            if r.side != c.side || r.delta != c.delta || !same_account {
                return Err(Error::Invalid);
            }
            if r.side == Side::Corp {
                *r = c;
            }
        }
        Ok(runner)
    }

    pub(super) fn identified(&self) -> bool {
        !matches!(self.account, Account::Stored(None))
    }

    #[cfg(any(test, feature = "replay-audit"))]
    pub(super) fn bind(&mut self, account: &impl Fn(&str) -> Option<String>) -> Result<(), Error> {
        if let Account::Stored(bank) = &mut self.account {
            let key = bank.as_deref().and_then(account).ok_or(Error::Invalid)?;
            *bank = Some(key);
        }
        Ok(())
    }

    fn matches(&self, g: &Game, t: &Transaction) -> bool {
        self.side == t.side
            && self.delta == t.delta
            && match (&self.account, t.pool) {
                (Account::Pool, Pool::Credits) | (Account::Run, Pool::Run) => true,
                (Account::Stored(bank), Pool::Hosted { card, .. }) => {
                    // Missing identity cannot distinguish accounts. Keep all
                    // compatible paths for the caller's uniqueness check.
                    bank.as_ref()
                        .is_none_or(|uid| g.public_handle(card.handle) == *uid)
                }
                _ => false,
            }
    }

    pub(super) fn agrees(ledger: &[Self], g: &Game, finished: bool) -> bool {
        if ledger.is_empty() {
            // Older saves do not necessarily mark any debits as paid.
            // They still require the ordinary independent state checks.
            return true;
        }
        let mut paid = ledger.iter();
        for t in payments(g) {
            if !paid.next().is_some_and(|d| d.matches(g, t)) {
                return false;
            }
        }
        !finished || paid.next().is_none()
    }

    /// Both engines debit in source order, skipping zero contributions.
    /// Earlier assignments are committed but absent from the journal until
    /// the split is complete. Only prune a branch with an identified source.
    pub(super) fn contribution(ledger: &[Self], g: &Game) -> Option<i16> {
        let pending = g.funding.as_deref()?;
        let current = pending.sources.get(pending.assigned.len())?;
        let assigned = pending.assigned.iter().filter(|&&n| n != 0).count();
        let next = ledger.get(payments(g).count() + assigned)?;
        if next.side != g.side {
            return None;
        }
        let charged = next.charges(g, current.source)?;
        Some(if charged { -next.delta } else { 0 })
    }

    fn charges(&self, g: &Game, source: Source) -> Option<bool> {
        Some(match (&self.account, source) {
            (Account::Pool, Source::Pool) | (Account::Run, Source::Run) => true,
            (Account::Stored(uid), Source::Card(copy)) => g.uid(copy) == *uid.as_ref()?,
            _ => false,
        })
    }

    /// A fully paid automatic invoice records the positive contributors,
    /// not the order of the unused banks. Reorder only the contributing
    /// slots, and only with a unique physical account for every debit.
    pub(super) fn automatic_order(ledger: &[Self], g: &Game) -> Option<Vec<Source>> {
        let pending = g.funding.as_deref()?;
        if !pending.assigned.is_empty() {
            return None;
        }
        let paid = Self::invoice(ledger, g)?;
        if paid.len() < 2 {
            return None;
        }
        let mut slots = Vec::with_capacity(paid.len());
        for debit in paid {
            let mut matches = pending
                .sources
                .iter()
                .enumerate()
                .filter(|(_, a)| debit.charges(g, a.source) == Some(true));
            let (i, account) = matches.next()?;
            if matches.next().is_some() || slots.contains(&i) || -debit.delta > account.total {
                return None;
            }
            slots.push(i);
        }
        if slots.is_sorted() {
            return None;
        }
        let mut order = pending.sources.iter().map(|a| a.source).collect::<Vec<_>>();
        let mut positions = slots.clone();
        positions.sort_unstable();
        for (position, original) in positions.into_iter().zip(slots) {
            order[position] = pending.sources[original].source;
        }
        Some(order)
    }

    /// A later, nested instruction can have a different payer or target
    /// from the initiating move. Only continue it when the saved entries
    /// cover this exact bill. The engine still validates every debit.
    pub(super) fn covers(ledger: &[Self], g: &Game) -> bool {
        Self::invoice(ledger, g).is_some()
    }

    fn invoice<'a>(ledger: &'a [Self], g: &Game) -> Option<&'a [Self]> {
        let pending = g.funding.as_ref()?;
        let mut owed = pending.cost;
        let rows = ledger.get(payments(g).count()..)?;
        for (i, row) in rows.iter().enumerate() {
            if row.side != g.side || -row.delta > owed {
                return None;
            }
            owed += row.delta;
            if owed == 0 {
                return Some(&rows[..=i]);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn debits_agree_by_seat_and_order_without_filling_in_redacted_copy_handles() {
        let runner = json!([
            {"side":"runner","kind":"storedCredits","amount":-2,"reason":"paid","bankUid":"m"},
            {"side":"corp","kind":"storedCredits","amount":-2,"reason":"paid"},
            {"side":"runner","kind":"credits","amount":-1,"reason":"paid"},
            {"side":"runner","kind":"credits","amount":-1,"reason":"lost"}
        ]);
        let mut corp = runner.clone();
        corp[0].as_object_mut().unwrap().remove("bankUid");
        corp[1]["bankUid"] = json!("s");
        let rows = Debit::reconcile(Some(&runner), Some(&corp)).unwrap();
        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(Debit::identified));
        assert!(!Debit::reconcile(Some(&runner), None).unwrap()[1].identified());
        let masked = Debit::reconcile(Some(&corp), Some(&runner)).unwrap();
        assert!(!masked[0].identified() && !masked[1].identified());
        let mut changed = corp.clone();
        changed[0]["bankUid"] = json!("other");
        assert!(Debit::reconcile(Some(&runner), Some(&changed)).is_err());
        corp.as_array_mut().unwrap().swap(0, 1);
        assert!(Debit::reconcile(Some(&runner), Some(&corp)).is_err());
    }
}
