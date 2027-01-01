//! Price public changes that resolve before the Runner encounters a layer.
use super::*;

/// A bypassed ice stays in the purchase order but consumes no break tools.
#[derive(Default)]
pub(super) struct Route<'a> {
    approaches: Vec<&'a Seen>,
    skipped: Vec<&'a Seen>,
    stop: Option<i64>,
    pub(super) bypass: bool,
}

impl Route<'_> {
    pub(super) fn evaluate(
        &self,
        budget: i64,
        price: impl FnOnce(i64, Layer<'_>) -> Guard,
    ) -> Guard {
        if let Some(paid) = self.stop {
            Guard {
                stop: true,
                paid,
                ..Guard::default()
            }
        } else {
            price(
                budget,
                Layer::DuringRun {
                    approaches: &self.approaches,
                    skipped: &self.skipped,
                },
            )
        }
    }
}

impl Seat<'_> {
    pub(crate) fn skips_encounter(
        &self,
        site: &Server,
        ice: &Seen,
        via: PrintId,
        encounter: usize,
    ) -> bool {
        let innermost = site.ice.first().is_none_or(|p| p.uid == ice.uid);
        definition(via).is_some_and(|d| {
            d.run_notes.automatic_bypass(
                encounter,
                innermost,
                self.view.corp.points.max(self.view.runner.points),
            )
        }) && !crate::runner::bypass_blocked(ice, site)
    }

    pub(in crate::corp) fn guard_for_run(&self, site: &Server, budget: i64, via: PrintId) -> Guard {
        let spent = if via.card().is_run_event() && self.view.run.is_none() {
            1 + definition(via).map_or(0, |d| d.additional_grip_cost())
        } else {
            0
        };
        let grip = self.view.runner.hand_size.saturating_sub(spent) as i64;
        self.guard_for_run_after(site, budget, via, None, grip)
    }

    pub(in crate::corp) fn guard_for_run_after(
        &self,
        site: &Server,
        budget: i64,
        via: PrintId,
        outer: Option<&Seen>,
        grip: i64,
    ) -> Guard {
        let approaching = outer.into_iter().chain(site.ice.iter().rev());
        let changes = approaching
            .clone()
            .map(|ice| {
                crate::runner::event_face(ice, Some(via))
                    .map(|id| self.paid_layer(ice, id, site, self.view.corp.credits))
            })
            .collect::<Vec<_>>();
        let layers = approaching
            .zip(&changes)
            .map(|(ice, face)| face.as_ref().unwrap_or(ice));
        let route = self.event_route(site, layers, budget, via, 0);
        let event = via.card().is_run_event();
        route.evaluate(budget, |bank, layers| {
            self.defense_for_attack(
                site,
                bank,
                layers,
                Tools::Current,
                0,
                Launch {
                    grip,
                    event,
                    prior_rez: 0,
                },
            )
        })
    }

    pub(super) fn event_route<'a>(
        &self,
        site: &Server,
        approaching: impl Iterator<Item = &'a Seen>,
        budget: i64,
        via: PrintId,
        mut encounter: usize,
    ) -> Route<'a> {
        let mut route = Route::default();
        let mut recurring = RezFunds::default();
        let mut paid = 0;
        let mut forfeits = 0;
        for (index, ice) in approaching.enumerate() {
            if !self.payable_layer(ice, forfeits) {
                continue;
            }
            let quote = self
                .offer(OfferKind::Rez, ice)
                .map(|i| &self.view.offers[i]);
            let Some(price) = recurring.spend(self, site, ice, quote, budget - paid, |_| false)
            else {
                continue;
            };
            paid += price;
            if !ice.rezzed
                && rules(ice)
                    .and_then(|d| d.rez_cost)
                    .is_some_and(RezCost::requires_forfeit)
            {
                forfeits += 1;
            }
            if !ice.rezzed
                && ice.live_text().is_some_and(|d| {
                    d.stops_on_rez(|subtype| {
                        self.rig()
                            .any(|p| printed(p).is_some_and(|c| c.has_subtype(subtype)))
                    })
                })
            {
                route.stop = Some(paid);
                break;
            }
            encounter += 1;
            route.approaches.push(ice);
            if self.skips_encounter(site, ice, via, encounter) {
                route.skipped.push(ice);
                route.bypass |= index == 0;
            }
        }
        route
    }
}
