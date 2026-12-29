//! A power payment can be saved for an inner layer. Quote the cheapest
//! complete route at each remaining number of activations. One offer can
//! cover multiple rows of one ice, never rows on two different ice.
use super::*;

#[derive(Default, Clone, Copy)]
struct Route {
    guard: Guard,
    unbroken: usize,
    credits: i64,
}

impl Route {
    fn better(self, other: Self) -> bool {
        // Allocate breaks against their real price first. An unbreakable
        // subroutine can have a low deterrence score but still needs a
        // limited break for a route that fires no subroutines.
        (self.unbroken, self.credits, self.guard.stop, self.guard.tax)
            < (
                other.unbroken,
                other.credits,
                other.guard.stop,
                other.guard.tax,
            )
    }
}

pub(super) struct Pool {
    width: usize,
    routes: Vec<Route>,
}

impl Pool {
    pub(super) fn charge(
        &mut self,
        rows: usize,
        price: Option<i64>,
        mut pay: impl FnMut(&mut Guard),
    ) {
        let need = rows.max(1).div_ceil(self.width);
        for n in (0..self.routes.len()).rev() {
            let mut route = self.routes[n];
            pay(&mut route.guard);
            route.unbroken += usize::from(price.is_none());
            route.credits += price.unwrap_or(0);
            if n >= need {
                let free = self.routes[n - need];
                if free.better(route) {
                    route = free;
                }
            }
            self.routes[n] = route;
        }
    }
    pub(super) fn finish(self, paid: i64) -> Guard {
        Guard {
            paid,
            ..self.routes.last().unwrap().guard
        }
    }
}

fn power(tool: &Seen) -> Option<(usize, usize)> {
    if tool.suppressed || tool.counters.power == 0 {
        return None;
    }
    rules(tool)?.abilities.iter().find_map(|a| {
        let (
            Cost::Power(cost),
            Some(Encounter::Break {
                count,
                host_only: false,
                repeatable,
            }),
        ) = (a.cost, a.encounter())
        else {
            return None;
        };
        if a.requirement.is_some() || count == 0 {
            return None;
        }
        let activations = tool.counters.power.checked_div(i64::from(cost))?;
        (activations > 0).then_some((
            usize::from(count),
            if repeatable { activations as usize } else { 1 },
        ))
    })
}
impl Seat<'_> {
    fn power_tools(&self) -> impl Iterator<Item = (usize, usize)> {
        self.rig()
            .filter(|p| !self.break_locked(&p.uid))
            .filter_map(power)
    }
    pub(super) fn shared_breaks(&self, site: &Server, change: Layer<'_>) -> Option<Pool> {
        if self.level != ARCHITECT {
            return None;
        }
        let mut tools = self.power_tools();
        let (width, activations) = tools.next()?;
        let available = activations
            + tools
                .filter(|(rows, _)| *rows == width)
                .map(|(_, n)| n)
                .sum::<usize>();
        // Cap allocations by the rows in this quote even if the physical
        // card has accumulated far more counters than necessary.
        let relevant = change
            .layers(site)
            .map(|p| {
                rules(p)
                    .and_then(|d| d.ice)
                    .map_or(p.subs.len(), |text| text.subs.len().max(p.subs.len()))
                    .max(1)
                    .div_ceil(width)
            })
            .sum::<usize>();
        (relevant > 0).then(|| Pool {
            width,
            routes: vec![Route::default(); 1 + available.min(relevant)],
        })
    }

    pub(in crate::corp) fn added_defense(&self, ice: &Seen, site: &Server, budget: i64) -> f64 {
        let alone = self.install_threat(ice, site);
        if self.level != ARCHITECT || self.power_tools().next().is_none() {
            return alone;
        }
        let rows = rules(ice)
            .and_then(|d| d.ice)
            .map_or(0, |text| text.subs.len());
        if !self.power_tools().any(|(width, n)| width * n >= rows) {
            return alone;
        }
        let budget_after = budget - site.ice.len() as i64;
        if site.ice.is_empty() || budget_after < fee(ice) || self.guard(site, budget).tax > 0. {
            return 0.;
        }
        self.price_defense(site, budget_after, Layer::Outside(ice), None)
            .tax
    }

    pub(super) fn heap_breaker(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        guard: &mut Guard,
    ) {
        if self.level != ARCHITECT || self.view.runner.discard.is_empty() {
            return;
        }
        let Some(chip) = self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .find_map(|d| {
                d.heap_install.filter(|_| {
                    d.abilities
                        .iter()
                        .any(|a| matches!(a.requirement, Some(Requirement::ProgramTrade)))
                })
            })
        else {
            return;
        };
        let Some(spare) = self.rig().find(|p| {
            printed(*p).is_some_and(|c| c.kind == Kind::Program)
                && rules(*p).is_none_or(|d| d.breaker.is_none())
                && p.hosted.is_empty()
        }) else {
            return;
        };
        let runner = &self.view.runner;
        let free = runner.max_memory - runner.memory
            + i64::from(printed(spare).and_then(|c| c.memory).unwrap_or_default());
        for p in &runner.discard {
            let Some(id) = p.id else {
                continue;
            };
            let c = id.card();
            if !(chip.accepts)(id)
                || (rules(p)
                    .is_none_or(|d| d.breaker.is_none() && !crate::runner::manual_answer(d))
                    && self.host_break_capacity(id).is_none())
                || i64::from(c.memory.unwrap_or_default()) > free
            {
                continue;
            }
            let Some((due, _)) = self.install_price(
                id,
                InstallFrom::Heap(chip.discount.into()),
                Some(spare),
                None,
            ) else {
                continue;
            };
            let tool = self.search_install(id, site, spare);
            let mut next =
                self.prepared_defense(site, budget, change, Tools::Swap { spare, tool: &tool }, 0);
            next.tax += due as f64;
            if !next.stop {
                guard.no_spend &= next.no_spend;
            }
            if !next.stop && (guard.stop || next.tax < guard.tax) {
                *guard = next;
            }
        }
    }
}

impl Seat<'_> {
    /// One live search releases its own memory and installs at most one
    /// breaker. Reprice the *whole* route with that same tool before
    /// comparing another possible print from the authorized list.
    pub(in crate::corp) fn stack_breaker(
        &self,
        site: &Server,
        budget: i64,
        change: Layer<'_>,
        guard: &mut Guard,
    ) {
        let Some(list) = self.opponent else {
            return;
        };
        let runner = &self.view.runner;
        if self.level != ARCHITECT || runner.deck <= 0 {
            return;
        }
        let Some((search, fee)) = self
            .rig()
            .filter(|p| !p.suppressed)
            .find_map(|p| Some((p, rules(p)?.program_search_fee()?)))
        else {
            return;
        };
        let free = runner.max_memory - runner.memory
            + i64::from(printed(search).and_then(|c| c.memory).unwrap_or(0));
        for &id in list.keys() {
            let card = id.card();
            if card.kind != Kind::Program
                || (definition(id)
                    .is_none_or(|d| d.breaker.is_none() && !crate::runner::manual_answer(d))
                    && self.host_break_capacity(id).is_none())
                || i64::from(card.memory.unwrap_or(0)) > free
                || self.memory.knowledge.possible(self.opponent, id.name()) == 0
            {
                continue;
            }
            let Some((due, _)) =
                self.install_price(id, InstallFrom::Standard(0), Some(search), None)
            else {
                continue;
            };
            let setup = i64::from(fee) + due;
            if setup > runner.credits + 3 {
                continue;
            }
            let tool = self.search_install(id, site, search);
            let mut alt = self.prepared_defense(
                site,
                budget,
                change,
                Tools::Swap {
                    spare: search,
                    tool: &tool,
                },
                0,
            );
            alt.tax += setup as f64;
            if !alt.stop {
                guard.no_spend &= alt.no_spend;
            }
            if !alt.stop && (guard.stop || alt.tax < guard.tax) {
                *guard = alt;
            }
        }
    }
}
