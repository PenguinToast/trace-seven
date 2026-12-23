//! Emergency installs use a visible terminating layer and only the Runner's
//! own remaining registration. Pay the ability, install and break once each.
pub(crate) mod reactive;
use super::*;
use trace7_rules::cards::selection::GripInstall;

impl Seat<'_> {
    fn deployed_price(&self, ice: &Seen, id: PrintId, discount: i64) -> Option<i64> {
        let site = self
            .view
            .run
            .as_ref()
            .map(|r| self.server(&r.server))
            .or_else(|| {
                self.view
                    .servers
                    .iter()
                    .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
            })?;
        let tool = self.project_install(id, site, None);
        Some((i64::from(id.card().cost?) - discount).max(0) + self.breaker_price(&tool, ice)?)
    }

    pub(super) fn stored_break(&self, ice: &Seen) -> Option<(PrintId, i64)> {
        self.rig()
            .filter(|p| !p.suppressed && !p.used.first().copied().unwrap_or(false))
            .flat_map(|p| &p.stored)
            .filter_map(|&(id, cost)| {
                let site = self
                    .view
                    .run
                    .as_ref()
                    .map(|r| self.server(&r.server))
                    .or_else(|| {
                        self.view
                            .servers
                            .iter()
                            .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
                    })?;
                let tool = self.project_install(id, site, None);
                Some((id, i64::from(cost) + self.breaker_price(&tool, ice)?))
            })
            .min_by_key(|(_, price)| *price)
    }

    fn deploy_from_grip(&self, ice: &Seen, discount: i64, budget: i64) -> Option<PrintId> {
        self.hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().kind == Kind::Program)
            .filter_map(|id| {
                let cash = (i64::from(id.card().cost?) - discount).max(0);
                let price = if let Some(breaker) = self.deployed_price(ice, id, discount) {
                    breaker
                } else {
                    let activation = definition(id)?.abilities.iter().find_map(|a| {
                        match (a.cost, a.effects()) {
                            (
                                Cost::TrashAndPay(n),
                                [Effect::Runner(RunnerEffect::SearchProgram)],
                            ) => Some(i64::from(n)),
                            _ => None,
                        }
                    })?;
                    let answer = self
                        .remaining_stack()?
                        .keys()
                        .filter_map(|&title| self.deployed_price(ice, title, 0))
                        .min()?;
                    cash + activation + answer
                };
                (price <= budget).then_some((id, price))
            })
            .min_by_key(|(_, price)| *price)
            .map(|(id, _)| id)
    }

    pub(super) fn installs_at_the_ice(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT || !matches!(v.phase, "encounter-ice" | "choice") {
            return None;
        }
        let run = v.run.as_ref()?;
        let ice = run.ice.as_ref()?;
        let available = self.credits + run.credits;
        if self.ice_threat(ice) == 0 || self.route_price(ice).is_some_and(|p| p <= available) {
            return None;
        }
        let pick = |id| {
            v.offers
                .iter()
                .position(|a| a.pick_purpose == Some("install") && a.id == Some(id))
        };
        if v.phase == "choice" {
            if let Some((id, price)) = self.encounter_install(ice)
                && v.focus.as_ref().and_then(|p| p.id) == Some(id)
                && let Some(index) = v
                    .offers
                    .iter()
                    .position(|a| a.answer == Some(price <= available))
            {
                return Some(index);
            }
            if let Some((id, price)) = self.stored_break(ice)
                && price <= available
                && let Some(index) = pick(id)
            {
                return Some(index);
            }
            if v.offers.iter().any(|a| {
                a.pick_purpose == Some("install")
                    && a.card
                        .as_ref()
                        .is_some_and(|uid| self.hand.iter().any(|p| p.uid == *uid))
            }) {
                return pick(self.deploy_from_grip(ice, self.program_discount(true), available)?);
            }
            return None;
        }
        v.offers.iter().position(|a| {
            if a.kind != "ability" {
                return false;
            }
            let Some(d) = rules(a) else {
                return false;
            };
            let bank = available - cost(a);
            if d.heap_install.is_some() {
                return self.search_during_encounter(a);
            }
            if d.abilities
                .iter()
                .any(|entry| entry.release_discount().is_some())
            {
                return self
                    .stored_break(ice)
                    .is_some_and(|(_, price)| price <= bank);
            }
            d.abilities.iter().any(|entry| match entry.effects() {
                [Effect::Runner(RunnerEffect::InstallHeld)] => {
                    self.stored_break(ice).is_some_and(|(_, p)| p <= bank)
                }
                [
                    Effect::Runner(RunnerEffect::DiscountInstall {
                        cards: GripInstall::ProgramsDuringRun | GripInstall::Programs,
                        amount,
                        ..
                    }),
                ] => self
                    .deploy_from_grip(ice, self.program_discount(true) + i64::from(*amount), bank)
                    .is_some(),
                _ => false,
            })
        })
    }
}

/// A breaker that installs itself at encounter time needs both the program
/// price and a complete break. Only public face-up copies count for the
/// Corp, and a locked heap cannot supply a fallback to either player.
impl Seat<'_> {
    pub(crate) fn encounter_install(&self, ice: &Seen) -> Option<(PrintId, i64)> {
        use trace7_rules::cards::{Event, effects};
        let runner = &self.view.runner;
        if self.level != ARCHITECT
            || runner.discard.is_empty()
            || self.view.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed
                    && !p.suppressed
                    && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::LockHeap))
            })
        {
            return None;
        }
        runner
            .discard
            .iter()
            .filter_map(|p| {
                let id = p.id?;
                if !effects(id, Event::EncounterFromHeap)
                    .any(|e| matches!(e, Effect::Runner(RunnerEffect::OfferHeapProgram)))
                    || i64::from(id.card().memory.unwrap_or_default())
                        > runner.max_memory - runner.memory
                {
                    return None;
                }
                Some((
                    id,
                    self.deployed_price(ice, id, self.program_discount(true))?,
                ))
            })
            .min_by_key(|(_, cost)| *cost)
    }
}
