//! Public hosted and recurring money for a run. Pool credits and
//! expiring run credits are tracked by the caller. Each physical
//! balance belongs to at most one category.
use crate::*;
use trace7_rules::cards::{
    CompanionSpend,
    bonuses::{Balance, Spend},
};

#[derive(Clone, Copy, Default)]
pub(crate) struct RunnerAccounts {
    /// May pay for entry, breaks, bids or a steal during this run.
    pub ordinary: i64,
    /// Discount only the breaker portion of a layer.
    pub program: i64,
}

impl Seat<'_> {
    /// Credits actually available on the current run. Temporary credits
    /// replace the starting bad publicity allowance, which can be spent
    /// before the next layer. A spending prohibition also blocks accounts.
    pub(crate) fn runner_funds(&self, site: &Server) -> RunnerAccounts {
        let run = self.view.run.as_ref().filter(|r| r.server == site.id);
        if run.is_some_and(|r| r.no_spend) {
            return RunnerAccounts::default();
        }
        let mut funds = self.runner_accounts(site);
        funds.ordinary +=
            self.view.runner.credits + run.map_or(self.view.corp.bad_pub, |r| r.credits);
        funds
    }

    /// The same public fallback tools can receive a program payment
    /// immediately after installation by either side's forecast.
    pub(crate) fn encounter_heap_breakers(&self) -> impl Iterator<Item = PrintId> + '_ {
        use trace7_rules::cards::{Event, RunnerEffect, effects};
        let runner = &self.view.runner;
        let enabled = self.level == ARCHITECT
            && !runner.discard.is_empty()
            && !self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed
                    && !p.suppressed
                    && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap))
            });
        enabled
            .then_some(&runner.discard)
            .into_iter()
            .flatten()
            .filter_map(|p| p.id)
            .filter(move |&id| {
                id.card().kind == Kind::Program
                    && i64::from(id.card().memory.unwrap_or_default())
                        <= runner.max_memory - runner.memory
                    && effects(id, Event::EncounterFromHeap)
                        .any(|e| matches!(e, Effect::Runner(RunnerEffect::OfferHeapProgram)))
            })
    }

    pub(crate) fn runner_accounts(&self, site: &Server) -> RunnerAccounts {
        self.accounts_after(site, None, None, false)
    }

    pub(crate) fn accounts_after(
        &self,
        site: &Server,
        installed: Option<&Seen>,
        retired: Option<&Seen>,
        next_turn: bool,
    ) -> RunnerAccounts {
        let live = self
            .view
            .run
            .as_ref()
            .filter(|r| !next_turn && r.server == site.id);
        let mut bank = RunnerAccounts::default();
        if live.is_some_and(|r| r.no_spend) {
            return bank;
        }
        let run = Spend::Run {
            central: matches!(site.id.as_str(), "hq" | "rd" | "archives"),
            hq: site.id == "hq",
        };
        let rig = || {
            self.rig()
                .filter(|p| !p.suppressed && retired.is_none_or(|old| old.uid != p.uid))
        };
        for p in rig().filter(|p| next_turn || p.counters.credit > 0) {
            let Some(d) = rules(p) else { continue };
            let recurring = d.bonuses.recurring;
            let balance = match recurring.map(|r| r.amount) {
                Some(Balance::Fixed(n)) if next_turn => i64::from(n),
                _ => p.counters.credit,
            };
            if balance <= 0 {
                continue;
            }
            if let Some(accepts) = recurring.map(|r| r.accepts).or(d.hosted_credits) {
                let issued = live.is_some_and(|r| r.source_handle.as_ref() == Some(&p.uid));
                if accepts(run) || issued && accepts(Spend::OwnRun) {
                    bank.ordinary += balance;
                    continue;
                }
                // Layer quotes retain a price, not a breaker handle. A
                // narrow account is safe to pool only if every possible
                // breaker accepts it. Mixed rigs can be underestimated.
                let mut tools = rig()
                    .chain(installed)
                    .filter_map(|tool| tool.id)
                    .chain(
                        rig()
                            .filter(|p| !p.used.first().copied().unwrap_or(false))
                            .flat_map(|p| p.stored.iter().map(|&(id, _)| id)),
                    )
                    .chain(self.encounter_heap_breakers())
                    .filter(|id| id.card().has_subtype("icebreaker"))
                    .peekable();
                if tools.peek().is_some() && tools.all(|id| accepts(Spend::Ability(id))) {
                    bank.program += balance;
                }
            } else if d.modifiers.contains(&Modifier::RunCredits) {
                bank.ordinary += balance;
            } else if d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::CompanionCredits {
                        spend: CompanionSpend::ProgramAbilityDuringRun,
                        ..
                    }
                )
            }) {
                bank.program += balance;
            }
        }
        bank
    }
}
