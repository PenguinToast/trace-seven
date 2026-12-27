//! A copied break has two allocations but only one cost checkpoint.
//! Only the surcharge is included in the break receipt.
use super::*;
use crate::{InstallationId, Source};

/// Both installations authorize the remaining charge. Once paid,
/// the encounter instruction alone owns the break.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct GrantOwners {
    recipient: InstallationId,
    grantor: InstallationId,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct BreakFee {
    pub(crate) source: Source,
    grantor: Source,
    pub(crate) cost: i16,
    total: i16,
    after: PaidInteraction,
    // An older signed allocation names only the two physical copies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    installations: Option<GrantOwners>,
    // Existing splits already resolved the first debit's reactions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    group: Option<crate::pay::Checkpoint>,
}

impl BreakFee {
    /// The checkpoint authenticates stack position and run ownership.
    /// Neither changes the player's allocation commitment.
    pub(crate) fn signed(&self) -> Self {
        let mut fee = self.clone();
        fee.bind_run_owner(Default::default());
        fee.group = None;
        fee
    }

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
            g.runner_state.paid_moves = true;
            let recipient = g.piece(uid).ok_or("Missing breaker")?;
            let grantor = g.piece(from).ok_or("Missing grantor")?;
            let mut fee = Self {
                source: recipient.into(),
                grantor: grantor.into(),
                cost,
                total,
                after,
                installations: Some(GrantOwners {
                    recipient: recipient.installation_id(),
                    grantor: grantor.installation_id(),
                }),
                group: None,
            };
            let base = Self::base(total, cost).ok_or("Invalid break price")?;
            if crate::run::interface::WRITE_INTERFACE_PAYMENTS {
                g.runner_state.interface_payments = true;
                fee.group = Some(g.begin_cost_group());
                crate::pay::ability_pay(g, uid, base)?;
                return crate::pay::break_fee(g, Box::new(fee));
            }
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
        let (Some(recipient), Some(grantor)) = (g.piece(uid), g.piece(from)) else {
            return false;
        };
        self.cost > 0
            && self.total > self.cost
            && self.group.as_ref().is_none_or(|mark| mark.owns_group(g))
            && self.after.is_current(g)
            && recipient.faceup
            && grantor.faceup
            && grantor.host == Some(uid)
            && Source::from(recipient) == self.source
            && Source::from(grantor) == self.grantor
            && self.installations.is_none_or(|owners| {
                owners.recipient == recipient.installation_id()
                    && owners.grantor == grantor.installation_id()
            })
            && batch.is_none_or(|batch| {
                batch.accepts_balance(
                    g,
                    self.group
                        .as_ref()
                        .map_or(g.queue.len(), |mark| mark.depth()),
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
        let checkpoint = self.group.clone().unwrap_or_else(|| g.before_cost());
        pay_break(g, self.source.uid, self.cost)?;
        self.after.finish(g, checkpoint, self.source.uid)
    }
}
