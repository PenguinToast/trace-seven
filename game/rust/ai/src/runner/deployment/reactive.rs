//! Account for programs installed in the middle of a run. Across layers,
//! spend each launcher, physical heap copy, stack title and counter once.
//! A live decision always recomputes against its own authorized menu.
use super::*;
use trace7_rules::cards::{Event, ability::Encounter, ice::StrengthTarget};

#[derive(Clone, Default)]
pub(in crate::runner) struct Route<'a> {
    install: Option<&'a Seen>,
    spent: Vec<&'a str>,
    tools: Vec<Seen>,
    stack: Option<List>,
    weaken: i64,
    after_program: bool,
}

#[derive(Clone, Copy)]
struct Passage {
    price: BreakCost,
    weaken: i64,
    keep: bool,
}

impl Seat<'_> {
    pub(crate) fn host_break_capacity(&self, id: PrintId) -> Option<usize> {
        let mut tool = Seen::default();
        self.install_counters(&mut tool, id, self.rig());
        definition(id)?
            .abilities
            .iter()
            .find_map(|a| {
                let Encounter::Break {
                    count,
                    host_only: true,
                    repeatable,
                } = a.encounter()?
                else {
                    return None;
                };
                let uses = match a.cost {
                    Cost::Virus(n) => tool.counters.virus.checked_div(i64::from(n))?,
                    Cost::Power(n) => tool.counters.power.checked_div(i64::from(n))?,
                    _ => return None,
                };
                Some((if repeatable { uses } else { uses.min(1) }) as usize * usize::from(count))
            })
            .filter(|n| *n > 0)
    }

    pub(in crate::runner) fn weaken_pool(&self) -> i64 {
        self.rig()
            .filter(|p| p.live_text().is_some_and(allocation::weakener))
            .map(|p| p.counters.virus)
            .sum()
    }

    fn host_kill(&self, tool: &Seen, ice: &Seen) -> Option<i64> {
        let d = tool.live_text()?;
        let change = d.modify_strength?(StrengthTarget {
            encountered: true,
            card: printed(ice)?,
            host: true,
            hosted: false,
            protects_host_server: false,
            viruses: tool.counters.virus.try_into().ok()?,
        });
        allocation::weaken_to_remove(ice, self.encounter_strength(ice) + i64::from(change), tool)
    }

    /// Any hosted modifier is already reflected in the visible strength.
    pub(in crate::runner) fn kill_host(&self) -> Option<usize> {
        let v = self.view;
        if v.phase != "encounter-ice" || self.level != ARCHITECT {
            return None;
        }
        let ice = v.run.as_ref()?.ice.as_ref()?;
        let needed = ice
            .hosted
            .iter()
            .filter_map(|p| allocation::weaken_to_remove(ice, self.encounter_strength(ice), p))
            .min()?;
        // When the allocation priced several stops, keep any counters
        // it reserved for the inside layers.
        if needed <= 0
            || needed > self.weaken_pool()
            || self
                .encounter_payment(ice, crate::encounter::BreakGoal::Pass)
                .is_some_and(|plan| plan.weaken < needed)
        {
            return None;
        }
        v.offers.iter().position(|a| {
            a.kind == OfferKind::Ability && rules(a).is_some_and(allocation::weakener)
        })
    }

    fn reactive_passage(
        &self,
        tool: &Seen,
        ice: &Seen,
        weaken: i64,
        increase: i64,
    ) -> Option<Passage> {
        let d = tool.live_text()?;
        let rows = self.breaks_needed(ice);
        let locks = ice.live_text().map_or(&[][..], |d| d.modifiers);
        if d.modifiers.contains(&Modifier::HostIce) {
            if !crate::runner::accepts_program(ice) {
                return None;
            }
            let spent = if !locks.contains(&Modifier::OnlyFracter)
                && self
                    .host_break_capacity(tool.id?)
                    .is_some_and(|n| n >= rows)
            {
                0
            } else if ice.can_lower_in_encounter() {
                self.host_kill(tool, ice)?
            } else {
                return None;
            };
            return (spent <= weaken).then_some(Passage {
                price: BreakCost::default(),
                weaken: spent,
                keep: false,
            });
        }
        for a in d.abilities {
            if let Some(Encounter::ManualBreak(check)) = a.encounter()
                && let Cost::Power(count) = a.cost
                && !locks.contains(&Modifier::OnlyFracter)
                && check(printed(ice)?, self.encounter_strength(ice).try_into().ok()?)
            {
                let power = rows as i64 * i64::from(count);
                return (power <= tool.counters.power).then_some(Passage {
                    price: BreakCost {
                        power,
                        ..Default::default()
                    },
                    weaken: 0,
                    keep: true,
                });
            }
        }
        let price = self.break_cost(
            tool,
            ice,
            self.encounter_strength(ice),
            rows,
            EarlierBreaks {
                increase,
                ..Default::default()
            },
        )?;
        let price = price.settled(tool, tool.counters.virus);
        let keep = !price.retire
            && (retention::Ending::of(tool) != retention::Ending::Keep
                || !d
                    .triggers
                    .iter()
                    .any(|t| t.on == Event::EncounterEndedAfterBreak));
        (price.power <= tool.counters.power
            && price.virus <= tool.counters.virus
            && price.grip == 0)
            .then_some(Passage {
                price,
                weaken: 0,
                keep,
            })
    }

    /// Price the same counter purchase as the install prompt, with
    /// this physical layer current. The caller funds it once and
    /// carries the powered tool to the next layer.
    fn buy_for_layer(&self, change: InstallMove<'_>, site: &Server, ice: &Seen) -> (Seen, i64) {
        let bank = self.credits
            + self
                .view
                .run
                .as_ref()
                .map_or(self.view.corp.bad_pub, |r| r.credits);
        let power = crate::intent::power_for(self.view, change.id, bank, Some(ice));
        (
            change.program_with_power(site, power),
            power.unwrap_or_default(),
        )
    }

    pub(crate) fn installed_passage(
        &self,
        change: InstallMove<'_>,
        ice: &Seen,
        site: &Server,
        paid: &crate::accounts::InstallSpend,
    ) -> Option<i64> {
        let tool = change.program(site);
        let held = self
            .funded_accounts(site, Some(&tool), change.retired, paid)
            .program;
        let bill = self.installed_bill(change, ice, site, &Increases::default())?;
        bill.eligible(&held).then(|| bill.ordinary(&held))
    }

    pub(in crate::runner) fn installed_bill<'a>(
        &self,
        change: InstallMove<'_>,
        ice: &'a Seen,
        site: &Server,
        increases: &Increases,
    ) -> Option<LayerCost<'a>> {
        // A paid window can remain open after the encountered copy has
        // already left. A new install must not retarget the next ice.
        if !site.ice.iter().any(|target| target.uid == ice.uid) {
            return None;
        }
        let (tool, purchase) = self.buy_for_layer(change, site, ice);
        let pass = self.reactive_passage(
            &tool,
            ice,
            self.weaken_pool(),
            increases.bonus(None, Some(change.id)),
        )?;
        Some(LayerCost::activations(ice, Some(change.id), None, pass.price).with_pool(purchase))
    }

    pub(in crate::runner) fn reactive_route<'a>(
        &'a self,
        install: Option<&'a Seen>,
        allocation: Option<&allocation::Plan<'_>>,
    ) -> Option<Route<'a>> {
        if self.level != ARCHITECT
            || self.corp()
            || !self.rig().chain(install).any(|p| {
                p.live_text()
                    .is_some_and(|d| d.heap_install.is_some() || d.program_search_fee().is_some())
            })
        {
            return None;
        }
        Some(Route {
            // A late install shares the virus counters with every
            // breaker in the preselected allocation.
            weaken: allocation.map_or_else(|| self.weaken_pool(), |plan| plan.spare_weaken),
            after_program: install
                .is_some_and(|p| printed(p).is_some_and(|c| c.kind == Kind::Program)),
            install,
            ..Default::default()
        })
    }
}

impl<'a> Route<'a> {
    /// Only an adopted route spends its launchers and heap copies.
    /// The deadline projection supports one newly installed tool.
    pub(in crate::runner) fn commit(self, spent: &mut Vec<String>) -> Option<Box<Seen>> {
        spent.extend(self.spent.into_iter().map(str::to_owned));
        self.tools.into_iter().next().map(Box::new)
    }

    /// Searching cannot change the current route. Adopt the new rig
    /// and balances only if this layer is actually crossed by paying.
    pub(in crate::runner) fn quote<'q>(
        &self,
        s: &'a Seat<'_>,
        ice: &'q Seen,
        site: &str,
        held: &AbilityFunds,
        increases: &Increases,
    ) -> Option<(LayerCost<'q>, Self)> {
        let mut next = self.clone();
        let cost = next.purchase(s, ice, site, held, increases)?;
        Some((cost, next))
    }

    fn purchase<'q>(
        &mut self,
        s: &'a Seat<'_>,
        ice: &'q Seen,
        site: &str,
        held: &AbilityFunds,
        increases: &Increases,
    ) -> Option<LayerCost<'q>> {
        let bill = |id, p: Passage| LayerCost::activations(ice, Some(id), None, p.price);
        let pay = |tool: &mut Seen, p: Passage| {
            tool.counters.power -= p.price.power;
            tool.counters.virus -= p.price.virus;
        };
        if let Some((ix, id, p)) = self
            .tools
            .iter()
            .enumerate()
            .filter_map(|(i, tool)| {
                Some((
                    i,
                    tool.id?,
                    s.reactive_passage(tool, ice, self.weaken, increases.bonus(None, tool.id))?,
                ))
            })
            .filter(|(_, id, p)| bill(*id, *p).eligible(held))
            .min_by_key(|(_, id, p)| (bill(*id, *p).ordinary(held), p.price.credits))
        {
            self.weaken -= p.weaken;
            if p.keep {
                pay(&mut self.tools[ix], p)
            } else {
                self.tools.remove(ix);
            }
            return Some(bill(id, p));
        }
        for source in s.rig().chain(self.install).filter(|p| !p.suppressed) {
            if self.spent.contains(&source.uid.as_str()) {
                continue;
            }
            let Some(d) = rules(source) else { continue };
            let heap = d.heap_install;
            let (fee, discount) = if let Some(heap) = heap {
                if heap.trade_hint.is_some() || s.heap_locked() {
                    continue;
                }
                (0, i64::from(heap.discount))
            } else if let Some(fee) = d.program_search_fee() {
                if self.stack.is_none() {
                    self.stack = s.remaining_stack();
                }
                (i64::from(fee), 0)
            } else {
                continue;
            };
            let mut choice = None;
            let mut consider = |change: InstallMove<'a>| -> Option<()> {
                let id = change.id;
                let target = change.heap_uid();
                let change = change.retiring(Some(source)).after_layers(
                    self.install,
                    &self.tools,
                    &self.spent,
                );
                if id.card().kind != Kind::Program || change.space() < 0 {
                    return None;
                }
                let (tool, power) = s.buy_for_layer(change, s.server(site), ice);
                let p = s.reactive_passage(&tool, ice, self.weaken, 0)?;
                let charge = change.charge(discount, self.after_program)?;
                let cost = bill(id, p).with_install(charge).with_pool(fee + power);
                if !cost.eligible(held) {
                    return None;
                }
                let key = (cost.ordinary(held), cost.total(), !p.keep, p.weaken, id);
                if choice.as_ref().is_none_or(|(k, _, _, _, _)| key < *k) {
                    choice = Some((key, tool, p, target, cost));
                }
                Some(())
            };
            if let Some(heap) = heap {
                for card in s.remaining_heap() {
                    if let Some(id) = card.id
                        && (heap.accepts)(id)
                        && !self.spent.contains(&card.uid.as_str())
                        && self.install.is_none_or(|initial| initial.uid != card.uid)
                    {
                        consider(s.heap_install(card)?);
                    }
                }
            } else if let Some(stack) = &self.stack {
                for (&id, &n) in stack {
                    if n > 0 {
                        consider(s.new_install(id));
                    }
                }
            }
            if let Some(((_, _, _, _, id), mut tool, p, target, cost)) = choice {
                self.spent.push(&source.uid);
                if let Some(target) = target {
                    self.spent.push(target);
                } else {
                    *self.stack.as_mut()?.get_mut(&id)? -= 1;
                }
                self.weaken -= p.weaken;
                self.after_program = true;
                if p.keep {
                    pay(&mut tool, p);
                    self.tools.push(tool);
                }
                return Some(cost);
            }
        }
        None
    }
}
