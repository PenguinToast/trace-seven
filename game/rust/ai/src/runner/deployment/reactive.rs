//! Account for programs installed in the middle of a run. Across layers,
//! spend each launcher, physical heap copy, stack title and counter once.
//! A live decision always recomputes against its own authorized menu.
use super::*;
use trace7_rules::cards::{Event, ability::Encounter, effects, effects_on, ice::StrengthTarget};

#[derive(Clone, Default)]
pub(in crate::runner) struct Route<'a> {
    install: Option<&'a Seen>,
    spent: Vec<&'a str>,
    tools: Vec<Seen>,
    stack: Option<List>,
    weaken: i64,
    memory: i64,
    install_spend: Option<i64>,
}

#[derive(Clone, Copy)]
struct Passage {
    price: BreakCost,
    weaken: i64,
    keep: bool,
}

fn install_counters(seat: &Seat<'_>, tool: &mut Seen, id: PrintId) {
    for effect in effects(id, Event::Installed) {
        match effect {
            Effect::Runner(RunnerEffect::Power(n)) => tool.counters.power += i64::from(n),
            Effect::AddVirus(n) => tool.counters.virus += i64::from(n),
            _ => {}
        }
    }
    if id.card().has_subtype("virus") {
        for source in seat.rig().filter(|p| !p.suppressed).filter_map(|p| p.id) {
            for effect in effects_on(source, Event::VirusInstalled, Some(0), Some(id)) {
                if let Effect::AddVirusToTarget { count, .. } = effect {
                    tool.counters.virus += i64::from(count);
                }
            }
        }
    }
}

impl Seat<'_> {
    /// Include the same starting counters in pre-run and mid-run installs.
    pub(in crate::runner) fn charged_tool(
        &self,
        id: PrintId,
        site: &Server,
        retired: Option<&Seen>,
    ) -> Seen {
        let mut tool = self.project_install(id, site, retired);
        install_counters(self, &mut tool, id);
        tool
    }

    pub(crate) fn host_break_capacity(&self, id: PrintId) -> Option<usize> {
        let mut tool = Seen::default();
        install_counters(self, &mut tool, id);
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
            .filter(|p| !p.suppressed && rules(*p).is_some_and(allocation::weakener))
            .map(|p| p.counters.virus)
            .sum()
    }

    fn host_kill(&self, tool: &Seen, ice: &Seen) -> Option<i64> {
        let d = rules(tool)?;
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
        v.offers
            .iter()
            .position(|a| a.kind == "ability" && rules(a).is_some_and(allocation::weakener))
    }

    fn reactive_passage(&self, tool: &Seen, ice: &Seen, weaken: i64) -> Option<Passage> {
        let d = rules(tool)?;
        let rows = self.breaks_needed(ice);
        let locks = rules(ice).map_or(&[][..], |d| d.modifiers);
        if d.modifiers.contains(&Modifier::HostIce) {
            if locks.contains(&Modifier::CannotHost) {
                return None;
            }
            let spent = if !locks.contains(&Modifier::OnlyFracter)
                && self
                    .host_break_capacity(tool.id?)
                    .is_some_and(|n| n >= rows)
            {
                0
            } else if !locks.contains(&Modifier::CannotLower) {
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
            EarlierBreaks::default(),
        )?;
        let keep = !d
            .triggers
            .iter()
            .any(|t| t.on == Event::EncounterEndedAfterBreak);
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
    fn buy_for_layer(&self, tool: &mut Seen, ice: &Seen) -> i64 {
        let Some(id) = tool.id else {
            return 0;
        };
        let bank = self.credits
            + self
                .view
                .run
                .as_ref()
                .map_or(self.view.corp.bad_pub, |r| r.credits);
        let Some(power) = crate::intent::power_for(self.view, id, bank, Some(ice)) else {
            return 0;
        };
        tool.counters.power = power;
        tool.strength = Some(i64::from(id.card().strength.unwrap_or_default()) + power);
        power
    }

    pub(crate) fn installed_passage(
        &self,
        id: PrintId,
        ice: &Seen,
        site: &Server,
        retired: Option<&Seen>,
    ) -> Option<i64> {
        // A paid window can remain open after the encountered copy has
        // already left. A new install must not retarget the next ice.
        if !site.ice.iter().any(|target| target.uid == ice.uid) {
            return None;
        }
        let mut tool = self.charged_tool(id, site, retired);
        let purchase = self.buy_for_layer(&mut tool, ice);
        let pass = self.reactive_passage(&tool, ice, self.weaken_pool())?;
        Some(purchase + pass.price.credits)
    }

    pub(in crate::runner) fn reactive_route<'a>(
        &'a self,
        install: Option<&'a Seen>,
        allocation: Option<&allocation::Plan<'_>>,
    ) -> Option<Route<'a>> {
        if self.level != ARCHITECT
            || self.corp()
            || !self.rig().chain(install).any(|p| {
                !p.suppressed
                    && rules(p).is_some_and(|d| {
                        d.heap_install.is_some() || d.program_search_fee().is_some()
                    })
            })
        {
            return None;
        }
        Some(Route {
            // A late install shares the virus counters with every
            // breaker in the preselected allocation.
            weaken: allocation.map_or_else(|| self.weaken_pool(), |plan| plan.spare_weaken),
            memory: self.view.runner.max_memory
                - self.view.runner.memory
                - install
                    .and_then(printed)
                    .and_then(|p| p.memory)
                    .map_or(0, i64::from),
            // Reserve the printed price of any earlier projected purchase.
            install_spend: install.map(|p| printed(p).and_then(|c| c.cost).map_or(0, i64::from)),
            install,
            ..Default::default()
        })
    }
}

impl<'a> Route<'a> {
    /// Searching cannot change the current route. Adopt the new rig
    /// and balances only if this layer is actually crossed by paying.
    pub(in crate::runner) fn quote(
        &self,
        s: &'a Seat<'_>,
        ice: &Seen,
        site: &str,
    ) -> Option<(LayerCost, Self)> {
        let mut next = self.clone();
        let cost = next.purchase(s, ice, site)?;
        Some((cost, next))
    }

    fn purchase(&mut self, s: &'a Seat<'_>, ice: &Seen, site: &str) -> Option<LayerCost> {
        let pay = |tool: &mut Seen, p: Passage| {
            tool.counters.power -= p.price.power;
            tool.counters.virus -= p.price.virus;
        };
        if let Some((ix, p)) = self
            .tools
            .iter()
            .enumerate()
            .filter_map(|(i, tool)| Some((i, s.reactive_passage(tool, ice, self.weaken)?)))
            .min_by_key(|(_, p)| p.price.credits)
        {
            self.weaken -= p.weaken;
            if p.keep {
                pay(&mut self.tools[ix], p)
            } else {
                self.tools.remove(ix);
            }
            return Some(LayerCost::paid().with_break(p.price.credits));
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
            let memory = self.memory + printed(source).and_then(|p| p.memory).map_or(0, i64::from);
            let mut choice = None;
            let mut consider = |id: PrintId, target: Option<&'a str>| -> Option<()> {
                if id.card().kind != Kind::Program {
                    return None;
                }
                let space = memory - i64::from(id.card().memory.unwrap_or(0));
                if space < 0 {
                    return None;
                }
                // Only an observed installation can release memory on
                // the observed board. A projected tutor never occupied it.
                let retired = self
                    .install
                    .is_none_or(|p| !std::ptr::eq(p, source))
                    .then_some(source);
                let mut tool = s.charged_tool(id, s.server(site), retired);
                // Earlier purchases on this route can already occupy memory.
                if let Some(power) = rig::counted_power(id, space) {
                    tool.counters.power = power;
                }
                let power = s.buy_for_layer(&mut tool, ice);
                let p = s.reactive_passage(&tool, ice, self.weaken)?;
                let (price, used) =
                    s.program_install_price(id, discount, retired, self.install_spend)?;
                let cost = fee + price + power + p.price.credits;
                let key = (cost, !p.keep, p.weaken, id);
                if choice.as_ref().is_none_or(|(k, _, _, _, _)| key < *k) {
                    choice = Some((key, tool, p, target, (space, used)));
                }
                Some(())
            };
            if let Some(heap) = heap {
                for card in &s.view.runner.discard {
                    if let Some(id) = card.id
                        && (heap.accepts)(id)
                        && !self.spent.contains(&card.uid.as_str())
                    {
                        consider(id, Some(card.uid.as_str()));
                    }
                }
            } else if let Some(stack) = &self.stack {
                for (&id, &n) in stack {
                    if n > 0 {
                        consider(id, None);
                    }
                }
            }
            if let Some(((cost, _, _, id), mut tool, p, target, (space, used))) = choice {
                self.spent.push(&source.uid);
                if let Some(target) = target {
                    self.spent.push(target);
                } else {
                    *self.stack.as_mut()?.get_mut(&id)? -= 1;
                }
                self.weaken -= p.weaken;
                self.install_spend = Some(used);
                self.memory = space;
                if p.keep {
                    pay(&mut tool, p);
                    self.tools.push(tool);
                } else {
                    self.memory += i64::from(id.card().memory.unwrap_or(0));
                }
                return Some(
                    LayerCost::paid()
                        .with_pool(cost - p.price.credits)
                        .with_break(p.price.credits),
                );
            }
        }
        None
    }
}
