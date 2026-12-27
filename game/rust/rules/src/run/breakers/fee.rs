//! Copied printed breaks pay their ordinary ability charge before the
//! surcharge. Only the surcharge is included in the break receipt.
use super::*;
use crate::Source;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BreakFee {
    pub(crate) source: Source,
    grantor: Source,
    pub(crate) cost: i16,
    total: i16,
    after: PaidInteraction,
}

impl BreakFee {
    pub(crate) fn bind_run_owner(&mut self, id: RunOwner) {
        self.after.bind_run_owner(id);
    }

    fn base(total: i16, fee: i16) -> Option<i16> {
        (fee > 0 && fee < total).then(|| total - fee)
    }

    pub(crate) fn upfront(g: &Game, action: &Action) -> Option<i16> {
        let Action::Encounter(Choice::Granted {
            from,
            grant: Grant::Break { cost, .. },
            ..
        }) = *action
        else {
            return None;
        };
        let base = Self::base(cost, g.run_breaker_tax())?;
        (breaker(g, g.piece(from)?.id)?.payment == BreakPayment::Credits).then_some(base)
    }

    pub(crate) fn activate(
        g: &mut Game,
        uid: Uid,
        from: Uid,
        total: i16,
        count: BreakLimit,
        exact: bool,
    ) -> Result<()> {
        let after = PaidInteraction::selection(g, count, exact)?;
        let cost = g.run_breaker_tax();
        let checkpoint = g.before_cost();
        if cost == total {
            pay_break(g, uid, total)?;
        } else if cost == 0 || g.funding.as_ref().is_some_and(|p| p.cost == total) {
            // Older allocations committed the entire price in one bill.
            crate::pay::ability_pay(g, uid, total)?;
        } else {
            let fee = Self {
                source: g.piece(uid).ok_or("Missing breaker")?.into(),
                grantor: g.piece(from).ok_or("Missing grantor")?.into(),
                cost,
                total,
                after,
            };
            let base = Self::base(total, cost).ok_or("Invalid break price")?;
            crate::pay::ability_pay(g, uid, base)?;
            checkpoint.defer(
                g,
                crate::effects::Task::PaidActivation(Box::new(PaidActivation {
                    source: uid,
                    effect: PaidEffect::BreakFee(Box::new(fee)),
                    boost: None,
                    plan: None,
                })),
            );
            return Ok(());
        }
        after.finish(g, checkpoint, uid)
    }

    pub(crate) fn valid(&self, g: &Game, batch: Option<&crate::run::Batch>) -> bool {
        let Instruction::BoundSelection { count, .. } = self.after.instruction else {
            return false;
        };
        let uid = self.source.uid;
        let from = self.grantor.uid;
        self.cost > 0
            && self.total > self.cost
            && self.after.is_current(g)
            && g.piece(uid)
                .is_some_and(|p| p.faceup && Source::from(p) == self.source)
            && g.piece(from)
                .is_some_and(|p| p.faceup && p.host == Some(uid) && Source::from(p) == self.grantor)
            && batch.is_none_or(|batch| {
                batch.accepts_balance(
                    g,
                    &Action::Encounter(Choice::Granted {
                        uid,
                        from,
                        grant: Grant::Break {
                            cost: self.total,
                            count,
                        },
                    }),
                    count,
                )
            })
    }

    pub(crate) fn pay(&self, g: &mut Game) -> Result<()> {
        let checkpoint = g.before_cost();
        pay_break(g, self.source.uid, self.cost)?;
        self.after.finish(g, checkpoint, self.source.uid)
    }
}
