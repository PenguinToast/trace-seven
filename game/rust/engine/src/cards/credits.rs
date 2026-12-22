//! Hosted credit effects. Each transition runs until a rule can suspend.
//! A transfer and its ledger order are one command. Interest is a separate
//! placement even if an older game resolves it together with the deposit.
use super::amount;

#[derive(Clone, Copy)]
enum Rule {
    Reserve(u32),
    CashOut,
    Installment(u32),
    DailyCasts(u32),
    Nico,
    Otto,
    Anthill,
    Crowdfunding,
    SideHustle,
    Portfolio,
    Engagement,
    Trail,
    Jackpot(u32),
    Trading,
    Dumont,
    Deposit {
        amount: u32,
        separate_interest: bool,
    },
    Interest,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
enum Continuation {
    #[default]
    Done,
    Trash,
    TrashForBenefit,
    RememberAndTrash,
    TagBeforeTrash,
    CorpDraw,
    RunnerDraw,
    ExtraClicks,
    FollowUp,
    ReturnAndInstall,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Order {
    #[default]
    CardFirst,
    PoolFirst,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Payment {
    debit: u32,
    placed: u32,
    interest: u32,
    taken: u32,
    order: Order,
    next: Continuation,
}

#[derive(Clone, Copy)]
struct Account {
    held: u32,
    discarded: bool,
}

impl Account {
    fn take(&self, amount: u32, order: Order, when_empty: Continuation) -> Payment {
        Payment {
            taken: self.held.min(amount),
            order,
            next: if amount >= self.held {
                when_empty
            } else {
                Continuation::Done
            },
            ..Payment::default()
        }
    }

    fn start(self, rule: Rule) -> Option<Payment> {
        use Continuation::*;
        use Order::*;
        use Rule::*;
        let mut payment = Payment::default();
        match rule {
            Reserve(n) => payment = self.take(n, CardFirst, Done),
            CashOut => payment = self.take(self.held, CardFirst, Done),
            Installment(n) => payment = self.take(n, CardFirst, Trash),
            DailyCasts(n) => payment = self.take(n, PoolFirst, Trash),
            Nico => {
                payment = self.take(3, CardFirst, TrashForBenefit);
                // A pending turn-start effect can outlive its source.
                if payment.next == Done && self.discarded {
                    payment.next = CorpDraw;
                }
            }
            Otto => payment = self.take(2, PoolFirst, TrashForBenefit),
            Anthill => {
                payment = self.take(4, PoolFirst, TrashForBenefit);
                if payment.next == Done {
                    payment.next = CorpDraw;
                }
            }
            Crowdfunding => payment = self.take(1, CardFirst, TrashForBenefit),
            Engagement => payment = self.take(2, PoolFirst, RememberAndTrash),
            SideHustle | Trail => {
                payment.placed = 1;
                let held = self.held.checked_add(1)?;
                match rule {
                    SideHustle if held >= 6 => {
                        payment.taken = held;
                        payment.order = PoolFirst;
                        payment.next = TrashForBenefit;
                    }
                    Trail if held == 3 => {
                        payment.taken = held;
                        payment.next = FollowUp;
                    }
                    _ => {}
                }
            }
            Portfolio if self.held == 0 => {
                payment.placed = 1;
                payment.next = FollowUp;
            }
            Portfolio => payment = self.take(1, PoolFirst, Done),
            Jackpot(n) if n <= self.held => {
                payment = self.take(n, CardFirst, Done);
                payment.next = Trash;
            }
            Jackpot(_) => {}
            Trading => {
                payment = self.take(6, CardFirst, Done);
                payment.next = TagBeforeTrash;
            }
            Dumont => payment = self.take(self.held, PoolFirst, ReturnAndInstall),
            Deposit {
                amount,
                separate_interest,
            } => {
                payment.debit = amount;
                payment.placed = amount;
                if !separate_interest && self.held.checked_add(amount)? >= 6 {
                    payment.interest = 2;
                }
            }
            Interest if self.held >= 6 => payment.interest = 2,
            Interest => {}
        }
        Some(payment)
    }

    // Re-enter using the live source after any trash replacements or tag
    // reactions. No payment can be repeated in this phase.
    fn resume(self, rule: Rule) -> Option<Continuation> {
        use Continuation::*;
        use Rule::*;
        Some(match rule {
            Nico if !self.discarded => Done,
            Nico | Anthill => CorpDraw,
            Otto => ExtraClicks,
            Crowdfunding | SideHustle => RunnerDraw,
            Trading if self.held == 0 => Trash,
            Trading => Done,
            _ => return None,
        })
    }
}

pub(super) fn resolve(words: &mut [f64]) -> Option<()> {
    let &[kind, held, value, resume, discarded, split] = &*words else {
        return None;
    };
    let account = Account {
        held: amount(held)?,
        discarded: discarded != 0.,
    };
    let rule = match amount(kind)? {
        0 => Rule::Reserve(amount(value)?),
        1 => Rule::CashOut,
        2 => Rule::Installment(amount(value)?),
        3 => Rule::DailyCasts(amount(value)?),
        4 => Rule::Nico,
        5 => Rule::Otto,
        6 => Rule::Anthill,
        7 => Rule::Crowdfunding,
        8 => Rule::SideHustle,
        9 => Rule::Portfolio,
        10 => Rule::Engagement,
        11 => Rule::Trail,
        12 => Rule::Jackpot(amount(value)?),
        13 => Rule::Trading,
        14 => Rule::Dumont,
        15 => Rule::Deposit {
            amount: amount(value)?,
            separate_interest: split != 0.,
        },
        16 => Rule::Interest,
        _ => return None,
    };
    let payment = if resume == 0. {
        account.start(rule)?
    } else {
        Payment {
            next: account.resume(rule)?,
            ..Payment::default()
        }
    };
    words.copy_from_slice(&[
        payment.debit as f64,
        payment.placed as f64,
        payment.interest as f64,
        payment.taken as f64,
        u8::from(payment.order == Order::PoolFirst) as f64,
        payment.next as u8 as f64,
    ]);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::{Account, Continuation::*, Order::*, Payment, Rule::*};

    fn held(credits: u32) -> Account {
        Account {
            held: credits,
            discarded: false,
        }
    }

    #[test]
    fn final_installments_keep_the_actual_payout_and_the_ledger_order() {
        let reserve = held(1).start(Reserve(2)).unwrap();
        let income = held(1).start(Installment(2)).unwrap();
        let casts = held(1).start(DailyCasts(2)).unwrap();
        assert_eq!((reserve.taken, reserve.next), (1, Done));
        assert_eq!(
            (income.taken, income.order, income.next),
            (1, CardFirst, Trash)
        );
        assert_eq!(
            (casts.taken, casts.order, casts.next),
            (1, PoolFirst, Trash)
        );
        assert_eq!(held(0).start(Installment(2)).unwrap().next, Trash);
        assert_eq!(held(3).start(Installment(2)).unwrap().next, Done);
    }

    #[test]
    fn discarded_nico_draws_but_a_replacement_prevents_its_draw() {
        let final_payout = held(2).start(Nico).unwrap();
        assert_eq!(
            (final_payout.taken, final_payout.next),
            (2, TrashForBenefit)
        );
        let mut account = held(0);
        assert_eq!(account.resume(Nico), Some(Done));
        account.discarded = true;
        assert_eq!(account.resume(Nico), Some(CorpDraw));
        assert_eq!(account.resume(Otto), Some(ExtraClicks));
        assert_eq!(account.resume(Crowdfunding), Some(RunnerDraw));
    }

    #[test]
    fn anthill_draws_after_each_payout_and_waits_for_the_last_trash() {
        assert_eq!(held(8).start(Anthill).unwrap().next, CorpDraw);
        assert_eq!(held(4).start(Anthill).unwrap().next, TrashForBenefit);
        assert_eq!(held(0).resume(Anthill), Some(CorpDraw));
        assert_eq!(held(2).start(Engagement).unwrap().next, RememberAndTrash);
    }

    #[test]
    fn trading_rechecks_the_live_balance_after_tag_reactions() {
        let payout = held(6).start(Trading).unwrap();
        assert_eq!((payout.taken, payout.next), (6, TagBeforeTrash));
        assert_eq!(held(0).resume(Trading), Some(Trash));
        assert_eq!(held(1).resume(Trading), Some(Done));
        // A resumed ability can never debit the bank a second time.
        let mut saved = [13., 12., 0., 1., 0., 0.];
        super::resolve(&mut saved).unwrap();
        assert_eq!(saved, [0.; 6]);
    }

    #[test]
    fn interest_tracks_the_resolving_balance_and_historical_combined_deposit() {
        let independent = Deposit {
            amount: 2,
            separate_interest: true,
        };
        let legacy = Deposit {
            amount: 2,
            separate_interest: false,
        };
        let deposit = Payment {
            debit: 2,
            placed: 2,
            ..Payment::default()
        };
        assert_eq!(held(4).start(independent).unwrap(), deposit);
        assert_eq!(held(4).start(Interest).unwrap().interest, 0);
        assert_eq!(held(6).start(Interest).unwrap().interest, 2);
        assert_eq!(
            held(4).start(legacy).unwrap(),
            Payment {
                interest: 2,
                ..deposit
            }
        );
        assert_eq!(
            held(6)
                .start(Deposit {
                    amount: 0,
                    separate_interest: false
                })
                .unwrap()
                .interest,
            2
        );
    }

    #[test]
    fn accumulating_cards_only_pay_when_the_printed_threshold_is_reached() {
        let side = held(5).start(SideHustle).unwrap();
        assert_eq!(
            (side.placed, side.taken, side.order, side.next),
            (1, 6, PoolFirst, TrashForBenefit)
        );
        assert_eq!(held(0).resume(SideHustle), Some(RunnerDraw));
        assert_eq!(held(4).start(SideHustle).unwrap().taken, 0);
        assert_eq!(held(2).start(Trail).unwrap().next, FollowUp);
        assert_eq!(held(3).start(Trail).unwrap().taken, 0);
        assert_eq!(held(0).start(Portfolio).unwrap().next, FollowUp);
        assert_eq!(held(1).start(Portfolio).unwrap().next, Done);
    }

    #[test]
    fn claiming_no_credits_still_trashes_jackpot_but_declining_does_not() {
        assert_eq!(held(3).start(Jackpot(0)).unwrap().next, Trash);
        assert_eq!(held(3).start(Jackpot(4)).unwrap(), Payment::default());
        let sale = held(5).start(Dumont).unwrap();
        assert_eq!((sale.taken, sale.next), (5, ReturnAndInstall));
    }
}
