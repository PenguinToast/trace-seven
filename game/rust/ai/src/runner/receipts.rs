//! Optional breach replacements compete with accessing the same cards.
//! Use the same price at launch and after any new information arrives.
use super::*;
use trace7_rules::cards::{AlternativeBreach, selection::Instead};

enum Payoff<'a> {
    Empty(&'a Seen),
    Install(&'a Seen, PrintId),
}

/// Only one copy can replace this breach.
pub(super) struct Receipt<'a> {
    payoff: Payoff<'a>,
    pub value: i64,
}
/// Only apply this rig change on the successful branch of a visit.
pub(super) enum Change {
    Spent(String),
    Installed(Box<Seen>),
}

impl Receipt<'_> {
    pub(super) fn cash(&self) -> i64 {
        match &self.payoff {
            Payoff::Empty(p) => p.counters.credit,
            Payoff::Install(..) => 0,
        }
    }
    pub(super) fn change(self, s: &Seat<'_>, site: &Server) -> Change {
        match self.payoff {
            Payoff::Empty(p) => Change::Spent(p.uid.clone()),
            Payoff::Install(p, id) => {
                let change = s.visible_install(id, Some(&p.uid));
                Change::Installed(Box::new(change.program(site)))
            }
        }
    }
}

fn from_heap(d: &Definition) -> bool {
    matches!(d.run_notes.instead, Some(Instead::HeapProgram))
}

impl Seat<'_> {
    pub(super) fn optional_receipt(
        &self,
        site: &Server,
        via: Option<PrintId>,
        cash: i64,
        access: i64,
        menu: bool,
    ) -> Option<Receipt<'_>> {
        if self.level != ARCHITECT {
            return None;
        }
        if via.and_then(definition).is_some_and(from_heap) && !self.heap_locked() {
            // The heap is public. Price a *free* installation after
            // paying for the run, subject to available memory and the
            // actual eligible copies at the prompt.
            return self
                .remaining_heap()
                .filter_map(|p| {
                    let id = p.print().filter(|i| i.card().kind == Kind::Program)?;
                    if self.heap_install(p)?.space() < 0
                        || (menu
                            && !self
                                .view
                                .offers
                                .iter()
                                .any(|o| o.card.as_deref() == Some(&p.uid)))
                    {
                        return None;
                    }
                    let quote = self.discounted_quote(id, i16::MAX, 0, false)?;
                    let value = 10 * quote.value;
                    (value > access.max(0)).then_some(Receipt {
                        payoff: Payoff::Install(p, id),
                        value,
                    })
                })
                .max_by_key(|r| r.value);
        }
        if !site.id.starts_with("remote") {
            return None;
        }
        let source = self
            .rig()
            .filter(|p| {
                !p.suppressed
                    && p.counters.credit > 0
                    && rules(p).is_some_and(|d| {
                        matches!(d.alternative_breach, Some(AlternativeBreach::Payout))
                    })
            })
            .max_by_key(|p| p.counters.credit)?;
        let amount = source.counters.credit;
        let value = (100. * self.cash_price(cash + amount, amount)).round() as i64;
        (value > access).then_some(Receipt {
            payoff: Payoff::Empty(source),
            value,
        })
    }

    pub(super) fn receipt_choice(&self) -> Option<usize> {
        if self.level != ARCHITECT {
            return None;
        }
        let focus = self.view.focus.as_ref()?;
        let d = rules(focus)?;
        let heap = from_heap(d);
        if !heap && !matches!(d.alternative_breach, Some(AlternativeBreach::Payout)) {
            return None;
        }
        let offers = &self.view.offers;
        let breach = offers.iter().position(|o| {
            o.mode.as_deref() == Some("breach")
                || heap
                    && o.answer == Some(false)
                    && offers
                        .iter()
                        .any(|o| o.pick_purpose == Some(PickPurpose::Install))
        })?;
        let site = self.server(&self.view.run.as_ref()?.server);
        let access = self.reward(
            site,
            Access::None,
            None,
            BreachEstimate {
                grip: self.hand.len() as i64,
                clicks: self.clicks,
                agenda: self.remote_forecast(site).map(|f| f.agenda),
                arrival: Some(access::Funding {
                    cash: self.credits,
                    cards: self.hand.len() as i64,
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        let take = self
            .optional_receipt(site, focus.print(), self.credits, access, true)
            .and_then(|r| match r.payoff {
                Payoff::Empty(p) => offers
                    .iter()
                    .position(|a| a.amount == Some(p.counters.credit)),
                Payoff::Install(p, _) => offers
                    .iter()
                    .position(|a| a.card.as_deref() == Some(&p.uid)),
            });
        Some(take.unwrap_or(breach))
    }

    pub(super) fn payout_install(&self, id: PrintId, price: i64) -> i64 {
        if self.projected_install.is_some() || self.clicks < 2 || price > self.credits {
            return 0;
        }
        let Some(card) = self.hand.iter().find(|p| p.id == Some(id)) else {
            return 0;
        };
        let ready = self
            .visible_install(id, Some(&card.uid))
            .program(self.server("rd"));
        let mut after = self.balances();
        after.clicks -= 1;
        after.cash -= price;
        after.grip -= 1;
        self.with_rig(after, &[], Some(&ready), |next| {
            self.view
                .offers
                .iter()
                .filter_map(|a| {
                    let name = a.server.as_deref().filter(|s| s.starts_with("remote"))?;
                    if a.kind != OfferKind::Run
                        || a.early_answer
                        || next.clicks < runs::entry_clicks(a)
                    {
                        return None;
                    }
                    let mut visit = None;
                    let value = next.quote_offer(a, name, 0, Launch::Now, Some(&mut visit));
                    matches!(visit?.replacement, Some(Change::Spent(ref uid)) if *uid==card.uid)
                        .then(|| route_rank(value - 100 * (1 + price)))
                })
                .max()
                .unwrap_or(0)
        })
    }
}

/// Cards drawn after an encounter cannot prevent damage during it.
/// Count the first mandatory stop, which resolves even if it ends
/// the run. Do not assume other unbroken rows are safe to accept.
pub(super) fn draw_per_resolution(via: Option<PrintId>) -> i64 {
    use trace7_rules::cards::{Event, RunnerEffect, effects};
    let Some(id) = via else { return 0 };
    if !effects(id, Event::OwnRunEnded).any(|e| matches!(e, Effect::DrawPerPower)) {
        return 0;
    }
    effects(id, Event::OwnSubroutineResolved)
        .map(|e| match e {
            Effect::Runner(RunnerEffect::Power(n)) => i64::from(n),
            _ => 0,
        })
        .sum()
}

pub(super) fn clean_stop(layer: &Seen) -> bool {
    !layer.suppressed
        && layer.rezzed
        && layer.subs.first().is_some_and(|r| {
            r.unresolved() && matches!(r.passage, trace7_rules::observation::row::Passage::EndRun)
        })
        && rules(layer).is_some_and(|d| d.triggers.is_empty() && d.abilities.is_empty())
}

impl Seat<'_> {
    pub(super) fn stop_draw(&self, via: Option<PrintId>) -> i64 {
        let player = &self.view.runner;
        draw_per_resolution(via)
            .min(player.deck)
            .min(player.draw_limit.map_or(i64::MAX, |n| n as i64))
            .max(0)
    }

    pub(super) fn stopped_receipt(
        &self,
        site: &Server,
        entry: routes::Entry<'_>,
        budget: i64,
        grip: i64,
        fee: i64,
        result: Option<&mut Option<alternatives::Arrival>>,
    ) -> Option<i64> {
        let layer = site.ice.last()?;
        let via = entry.event?;
        let drawn = self.stop_draw(Some(via));
        if drawn == 0
            || !clean_stop(layer)
            || self.entry_damage(site) > 0
            || routes::exit_damage(Some(via)).cards > 0
            || self
                .approach_cost(
                    &site.id,
                    std::iter::once(layer),
                    budget,
                    grip,
                    0,
                    Some(entry),
                )
                .is_some()
        {
            return None;
        }
        let income = routes::gain_on(Some(via), trace7_rules::Event::OwnRunEnded);
        if let Some(v) = result {
            *v = Some(alternatives::Arrival {
                replacement: None,
                spent: vec![],
                counters: Default::default(),
                installed: None,
                wallet: race::Wallet {
                    cash: entry.cash,
                    grip: grip + drawn,
                    clicks: entry.clicks,
                    ..self.balances()
                },
                stopped: None,
                funding_site: site.id.clone(),
                site: site.id.clone(),
                source: Some(via),
                succeeds: false,
                access: None,
                displaces_score: false,
                temporary: 0,
                run_stealth: 0,
                income,
                refund: 0,
                drawn,
                certain: true,
                contest_cost: 0,
            });
        }
        let net = self.cash_price(entry.cash + income, income) - fee as f64;
        let draw = self.grip_price(grip, drawn);
        let tempo = self.funding_premium(entry.cash + income, entry.clicks);
        Some((100. * (net + draw)).round() as i64 + tempo)
    }
}
