//! Emergency installs use a visible terminating layer and only the Runner's
//! own remaining registration. Pay the ability, install and break once each.
mod reactive;
use super::*;
use trace7_rules::cards::selection::GripInstall;

/// The bonus belongs to this new copy, not a shared bank of counters.
pub(super) fn virus_bonus(source: PrintId, target: PrintId) -> i64 {
    use trace7_rules::cards::{Event, effects_on};
    effects_on(source, Event::VirusInstalled, Some(0), Some(target))
        .map(|effect| match effect {
            Effect::AddVirusToTarget { target: 0, count } => i64::from(count),
            _ => 0,
        })
        .sum()
}

impl Seat<'_> {
    pub(super) fn fresh_virus_bonus(&self, id: PrintId) -> i64 {
        Self::virus_bonus_in(id, self.rig())
    }

    pub(super) fn virus_bonus_in<'a>(id: PrintId, rig: impl Iterator<Item = &'a Seen>) -> i64 {
        if !id.card().has_subtype("virus") {
            return 0;
        }
        rig.filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .map(|source| virus_bonus(source, id))
            .sum()
    }

    /// Buy the source before a funded install. Counters matter only
    /// on later copies with a way to spend them, remove ice or widen
    /// access. Count the registered stack, never its order.
    pub(super) fn virus_support(&self, source: PrintId, d: &Definition, price: i64) -> Option<i64> {
        use trace7_rules::cards::Event;
        if self.level != ARCHITECT
            || !d.triggers.iter().any(|t| t.on == Event::VirusInstalled)
            || self.installed(&source.card().id)
        {
            return None;
        }
        let useful = |id: PrintId| {
            id.card().has_subtype("virus")
                && virus_bonus(source, id) > 0
                && definition(id).is_some_and(|t| {
                    t.abilities
                        .iter()
                        .any(|a| matches!(a.cost, Cost::Virus(_) | Cost::ClickVirus(_)))
                        || t.modifiers.contains(&Modifier::AccessTrashWithVirus)
                        || allocation::host_threshold(t).is_some()
                        || t.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::TrashHostAtViruses(_)))
                        || central::grows_on_return(id, "rd")
                        || central::grows_on_return(id, "hq")
                })
        };
        let provider = Seen {
            id: Some(source),
            ..Default::default()
        };
        let after = self
            .view
            .allocate_memory(self.hand.len() as i16 - 2, self.rig().chain([&provider]));
        let mut count = 0;
        let mut next = false;
        let mut unlocks = false;
        let mut refund = 0;
        for id in self
            .hand
            .iter()
            .filter_map(|p| p.id)
            .filter(|&id| useful(id))
        {
            count += 1;
            if after.accepting(id).free() >= 0
                && self.clicks >= 2
                && let Some(a) = self.view.offers.iter().find(|a| {
                    a.id == Some(id)
                        && a.kind == OfferKind::Play
                        && !a.play_warning
                        && !a.secondary
                        && cost(a) + price <= self.credits
                })
            {
                if let Some(payout) = economy::loaded_payout(id, || {
                    self.fresh_virus_bonus(id) + virus_bonus(source, id)
                }) {
                    refund = refund.max(payout - cost(a));
                }
                next = true;
                unlocks |= self.grip_install(id).space() < 0;
            }
        }
        if let Some(stack) = self.remaining_stack() {
            count += stack
                .iter()
                .filter(|&(&id, &n)| n > 0 && useful(id))
                .map(|(_, &n)| i64::from(n))
                .sum::<i64>();
        }
        if count < 2 && !unlocks {
            return None;
        }
        // Charge the full cost. A funded, immediate cash-out can
        // restore the reserve before the next Corp turn.
        let restored = refund.min(price);
        Some(self.priced(if next { 110 } else { 76 }, price - restored) - 2 * restored)
    }

    fn deployed_price<'a>(
        &self,
        ice: &'a Seen,
        change: InstallMove<'_>,
        discount: i64,
        after_program: bool,
    ) -> Option<LayerCost<'a>> {
        Some(
            self.deployed_bill(ice, change)?
                .with_install(change.charge(discount, after_program)?),
        )
    }

    fn deployed_bill<'a>(&self, ice: &'a Seen, change: InstallMove<'_>) -> Option<LayerCost<'a>> {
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
        let tool = change.program(site);
        let quote = self.breaker_quote_at(
            &tool,
            ice,
            self.encounter_strength(ice),
            self.breaks_needed(ice),
        )?;
        Some(LayerCost::activations(ice, Some(change.id), None, quote))
    }

    pub(super) fn stored_break<'a>(
        &self,
        ice: &'a Seen,
        held: &AbilityFunds,
    ) -> Option<(PrintId, LayerCost<'a>)> {
        self.stored_breaks(ice)
            .map(|(_, id, price)| (id, price))
            .min_by_key(|(_, price)| (price.ordinary(held), price.total()))
    }

    // A discount belongs to this host's stored copies alone. Another
    // host or an install from the grip can offer the very same print.
    fn stored_breaks<'a>(
        &self,
        ice: &'a Seen,
    ) -> impl Iterator<Item = (&Seen, PrintId, LayerCost<'a>)> {
        self.rig()
            .filter(|p| !p.suppressed && !p.used.first().copied().unwrap_or(false))
            .flat_map(|host| host.stored.iter().map(move |&quote| (host, quote)))
            .filter_map(move |(host, (id, cost))| {
                Some((
                    host,
                    id,
                    self.deployed_bill(ice, self.new_install(id))?.with_install(
                        crate::accounts::InstallCharge {
                            print: id,
                            due: i64::from(cost),
                        },
                    ),
                ))
            })
    }

    fn deployment_price(
        &self,
        ice: &Seen,
        change: InstallMove<'_>,
        discount: i64,
        held: &AbilityFunds,
    ) -> Option<i64> {
        if change.id.card().kind != Kind::Program {
            return None;
        }
        if let Some(breaker) = self.deployed_price(ice, change, discount, false) {
            return Some(breaker.ordinary(held));
        }
        let activation = definition(change.id)?.program_search_fee()?;
        let mut after = held.clone();
        let cash = after.install(change.charge(discount, false)?);
        let answer = self
            .remaining_stack()?
            .keys()
            .filter_map(|&title| {
                self.deployed_price(ice, self.new_install(title), 0, true)
                    .map(|q| q.ordinary(&after))
            })
            .min()?;
        Some(cash + i64::from(activation) + answer)
    }

    /// An install from grip commits this turn's activation before either
    /// pick. Price a particular program and host together, leaving the
    /// regular emergency installer available if no lasting tool helps.
    pub(crate) fn run_trojan(&self, offer: &Offer) -> Option<(&Seen, &Seen)> {
        let v = self.view;
        if self.level != ARCHITECT
            || self.corp()
            || offer.kind != OfferKind::Ability
            || offer.play_warning
        {
            return None;
        }
        let [
            Effect::Runner(RunnerEffect::DiscountInstall {
                cards: GripInstall::ProgramsDuringRun,
                amount,
                ..
            }),
        ] = offer.direct_ability()?.effects()
        else {
            return None;
        };
        let run = v.run.as_ref()?;
        let site = self.server(&run.server);
        let funds = self.credits + run.credits - cost(offer);
        self.grip_install_candidates()
            .filter_map(|(program, change)| {
                let id = change.id;
                let card = id.card();
                if card.kind != Kind::Program
                    || !card.has_subtype("trojan")
                    || change.space() < 0
                    || card.unique && self.installed(id.name())
                {
                    return None;
                }
                let d = definition(id)?;
                if d.has_play_restrictions() || !d.pay_extra.is_empty() {
                    return None;
                }
                let (price, used) = change.price((*amount).into(), None)?;
                if price > funds || run.no_spend && price + used.total() > 0 {
                    return None;
                }
                let (score, host) = site
                    .ice
                    .iter()
                    .filter_map(|ice| {
                        let score = self.trojan_host(change, site, ice, funds - price, &used)?;
                        (score > 0).then_some((score, ice))
                    })
                    .max_by_key(|(score, _)| *score)?;
                Some(((score, -price), program, host))
            })
            .min_by_key(|(rank, _, _)| std::cmp::Reverse(*rank))
            .map(|(_, program, host)| (program, host))
    }

    pub(super) fn installs_at_the_ice(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT {
            return None;
        }
        let run = v.run.as_ref()?;
        // Check before requiring current ice. A successful-run payout
        // can still be installed on approach to the server.
        if let Some(i) = v.offers.iter().position(|a| self.run_trojan(a).is_some()) {
            return Some(i);
        }
        if !matches!(v.phase, "encounter-ice" | "choice") {
            return None;
        }
        let ice = run.ice.as_ref()?;
        let accounts = self.runner_accounts(self.server(&run.server));
        let available = self.credits + run.credits + accounts.ordinary;
        // A tool that gives up access cannot replace the funded install
        // that made this breach reachable in the launch forecast.
        let risk = self.break_risk(ice);
        let goal = if risk >= 30 && self.needs_access(run) {
            BreakGoal::Access
        } else {
            BreakGoal::Pass
        };
        if risk == 0
            || self
                .row_bill(ice, v.runner.hand_size as i64, goal, &accounts.program)
                .is_some_and(|p| p.ordinary(&accounts.program) <= available)
        {
            return None;
        }
        if v.phase == "choice" {
            if let Some((id, price)) = self.encounter_install(ice, &accounts.program) {
                let funded = price.ordinary(&accounts.program) <= available;
                // Several copies can offer an order menu with a shortcut to
                // skip all of them. Select a physical heap trigger using
                // the same quote as the following installation question.
                if funded
                    && let Some(index) = v.offers.iter().position(|a| {
                        a.trigger
                            && a.id == Some(id)
                            && v.runner
                                .discard
                                .iter()
                                .any(|p| a.card.as_ref() == Some(&p.uid))
                    })
                {
                    return Some(index);
                }
                if v.focus.as_ref().and_then(|p| p.id) == Some(id)
                    && let Some(index) = v.offers.iter().position(|a| a.answer == Some(funded))
                {
                    return Some(index);
                }
            }
            // The release trashes the host before this menu. Reprice
            // the actual detached tools at the same discount and budget.
            if let Some(discount) = v
                .focus
                .as_ref()
                .and_then(rules)
                .and_then(|d| d.abilities.iter().find_map(|a| a.release_discount()))
            {
                return v
                    .offers
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| {
                        a.pick_purpose == Some(PickPurpose::Install) && !a.play_warning
                    })
                    .filter_map(|(i, a)| {
                        let price = self
                            .deployed_price(ice, self.new_install(a.id?), discount.into(), false)?
                            .ordinary(&accounts.program);
                        (price <= available).then_some((i, price))
                    })
                    .min_by_key(|(_, price)| *price)
                    .map(|(i, _)| i);
            }
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let change = self.offered_install(a)?;
                    let price = self
                        .stored_breaks(ice)
                        .find(|(host, id, _)| {
                            *id == change.id
                                && host.stored_cards().any(|p| a.card.as_ref() == Some(&p.uid))
                        })
                        .map(|(_, _, bill)| bill.ordinary(&accounts.program))
                        .or_else(|| self.deployment_price(ice, change, 0, &accounts.program))?;
                    (price <= available).then_some((i, price))
                })
                .min_by_key(|(_, price)| *price)
                .map(|(i, _)| i);
        }
        v.offers.iter().position(|a| {
            if a.kind != OfferKind::Ability {
                return false;
            }
            let Some(d) = rules(a) else {
                return false;
            };
            let bank = available - cost(a);
            if d.heap_install.is_some() {
                return self.search_during_encounter(a);
            }
            let stored = || {
                self.stored_breaks(ice).any(|(host, _, bill)| {
                    a.card.as_ref() == Some(&host.uid) && bill.ordinary(&accounts.program) <= bank
                })
            };
            if d.abilities
                .iter()
                .any(|entry| entry.release_discount().is_some())
            {
                return stored();
            }
            d.abilities.iter().any(|entry| match entry.effects() {
                [Effect::Runner(RunnerEffect::InstallHeld)] => stored(),
                [
                    Effect::Runner(RunnerEffect::DiscountInstall {
                        cards: GripInstall::ProgramsDuringRun | GripInstall::Programs,
                        amount,
                        ..
                    }),
                ] => self.grip_install_candidates().any(|(_, change)| {
                    self.deployment_price(ice, change, i64::from(*amount), &accounts.program)
                        .is_some_and(|price| price <= bank)
                }),
                _ => false,
            })
        })
    }
}

/// A breaker that installs itself at encounter time needs both the program
/// price and a complete break. Only public face-up copies count for the
/// Corp, and a locked heap cannot supply a fallback to either player.
impl Seat<'_> {
    pub(crate) fn encounter_install<'a>(
        &self,
        ice: &'a Seen,
        held: &AbilityFunds,
    ) -> Option<(PrintId, LayerCost<'a>)> {
        self.encounter_heap_breakers()
            .filter_map(|p| {
                let change = self.heap_install(p)?;
                Some((change.id, self.deployed_price(ice, change, 0, false)?))
            })
            .min_by_key(|(_, cost)| (cost.ordinary(held), cost.total()))
    }
}
