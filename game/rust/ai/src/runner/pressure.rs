//! A probe is only attractive when an affordable stop consumes credits
//! needed for a different guard. Condition on the revealed card, then
//! average the other hidden assignments before choosing the follow-up.
use super::*;
use trace7_rules::cards::Event;

#[derive(Clone, Copy)]
struct Stop {
    id: PrintId,
    copies: u16,
    fee: i64,
    later: i64,
    plain: bool,
}

struct Destination<'a> {
    site: &'a Server,
    hidden: bool,
    stops: Vec<Stop>,
    basic: Option<usize>,
    routes: Vec<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Attack {
    action: usize,
    setup: Option<usize>,
    value: i64,
}

#[derive(Debug, PartialEq)]
pub(super) struct Probe {
    pub action: usize,
    pub value: f64,
    #[cfg(test)]
    probability: f64,
    #[cfg(test)]
    replies: Vec<(PrintId, Attack)>,
}

impl Destination<'_> {
    fn openings(&self, first: Stop, hidden: bool, pool: u32, left: i64) -> f64 {
        let shared = self.hidden && hidden;
        let denominator = if self.hidden {
            pool.saturating_sub(u32::from(shared))
        } else {
            1
        };
        if denominator == 0 {
            return 0.;
        }
        let opens = self
            .stops
            .iter()
            .filter(|s| s.later > left)
            .map(|s| u32::from(s.copies) - u32::from(shared && s.id == first.id))
            .sum::<u32>();
        f64::from(opens) / f64::from(denominator)
    }
}

impl Seat<'_> {
    /// Share the paid-event stop test with the probe. Do not treat a
    /// click-through bioroid as an impenetrable guard.
    pub(super) fn closed_guard(
        &self,
        site: &Server,
        ice: &Seen,
        bank: i64,
        install: Option<&Seen>,
    ) -> bool {
        let entry = crate::encounter::LayerCost::enter(ice);
        if entry.ordinary(0) > bank {
            return true;
        }
        rules(ice)
            .and_then(|d| d.ice)
            .is_some_and(|i| i.break_clicks == 0)
            && ice.subs.iter().any(|row| row.effect.end == Some("run"))
            && self
                .row_price(ice)
                .into_iter()
                .chain(install.and_then(|p| self.breaker_price(p, ice)))
                .all(|price| {
                    entry
                        .with_break(price)
                        .ordinary(self.accounts_after(site, install, None, false).program)
                        > bank
                })
    }
    /// Force a decision away from an encounter. Trashing a lone guard
    /// opens a repeatable attack. Rezzing it only reveals the guard and
    /// spends Corp money. When both replies are affordable take the
    /// smaller payoff, then average over the still-hidden prints.
    pub(super) fn force_guard(&self, play: Option<&Offer>) -> Option<(&str, i64)> {
        let spent = play.map_or(0, |a| a.click_cost.max(1));
        let fee = play.map_or(0, cost);
        if self.clicks <= spent || self.credits < fee {
            return None;
        }
        let step = preparation::Step {
            income: -fee,
            used: play.and_then(|a| self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())),
            ..Default::default()
        };
        let bank = self.view.corp.credits;
        let pool = self.available_guards();
        self.view
            .servers
            .iter()
            .filter_map(|site| {
                // The clear-route quote removes all ice. Use it only when
                // this exact target is the whole remaining defense.
                let [p] = site.ice.as_slice() else {
                    return None;
                };
                if p.rezzed
                    || play.is_none()
                        && !self
                            .view
                            .offers
                            .iter()
                            .any(|a| a.card.as_ref() == Some(&p.uid))
                {
                    return None;
                }
                let open = self.route(
                    &site.id,
                    None,
                    0,
                    spent + 1,
                    None,
                    Launch::Clear { bank, step },
                );
                if open <= 0 {
                    return None;
                }
                let route = passage::Route::launch(self, site, None)?;
                let known = p.print();
                let mut weight = 0;
                let mut total = 0;
                for (id, n) in known.into_iter().map(|id| (id, 1)).chain(
                    pool.iter()
                        .filter(|_| known.is_none())
                        .map(|(&id, &n)| (id, n)),
                ) {
                    let n = i64::from(n);
                    weight += n;
                    let guard = horizon::possible_layer(p, id, &site.id);
                    if horizon::impact(&guard) == 0.
                        || rules(&guard)
                            .is_some_and(|d| d.modifiers.contains(&Modifier::ImmuneToTrash))
                    {
                        continue;
                    }
                    let Some(price) = route.estimate(p, id) else {
                        continue;
                    };
                    let defense = self.row_price(&guard).map_or(30, |bill| (6 * bill).min(30));
                    // An unaffordable guard could be passed for free today.
                    // Prefer a decisive run to spending its click on removal.
                    let removal = open.min(85) + defense;
                    let reply = if price > bank {
                        removal
                    } else {
                        let reveal = if known.is_none() { defense / 2 } else { 0 };
                        removal.min(8 * price + reveal)
                    };
                    total += n * reply;
                }
                (weight > 0).then(|| (p.uid.as_str(), self.priced(total / weight, fee)))
            })
            .max_by_key(|(_, bid)| *bid)
    }

    fn vulnerable<'a>(&'a self, site: &'a Server, pool: &List) -> Option<Destination<'a>> {
        let [layer] = site.ice.as_slice() else {
            return None;
        };
        if layer.rezzed {
            return None;
        }
        let mut basic = None;
        let mut routes = Vec::new();
        for (index, a) in self.view.offers.iter().enumerate() {
            if a.secondary || a.play_warning || a.early_answer {
                continue;
            }
            if a.kind == "run" && a.server.as_deref() == Some(site.id.as_str()) {
                basic = Some(index);
                routes.push(index);
            }
            if a.kind == "play"
                && let Some(p) = runs::run_plan(a)
                && runs::destinations(a, p.target).any(|s| s == site.id)
                && p.ice_rez_limit != Some(0)
                && p.rez_tax == 0
                && !p.add_printed_rez
                && rules(a).is_some_and(|d| {
                    d.run_notes.automatic.is_none() && d.run_notes.bypasses.is_empty()
                })
                && !printed(a)?.has_subtype("priority")
            {
                routes.push(index);
            }
        }
        if routes.is_empty() {
            return None;
        }
        let launch = passage::Route::launch(self, site, None)?;
        let known = layer.print();
        let mut stops = Vec::new();
        for (id, copies) in known.into_iter().map(|p| (p, 1)).chain(
            pool.iter()
                .filter(|_| known.is_none())
                .map(|(&p, &n)| (p, n)),
        ) {
            let Some(d) = definition(id) else { continue };
            if d.rez_cost.is_some() {
                continue;
            }
            let Some(fee) = launch
                .estimate(layer, id)
                .filter(|&n| n > 0 && n <= self.view.corp.credits)
            else {
                continue;
            };
            let ice = horizon::possible_layer(layer, id, &site.id);
            if !self.closed_guard(
                site,
                &ice,
                self.credits + self.view.corp.bad_pub + self.runner_accounts(site).ordinary,
                None,
            ) {
                continue;
            }
            let plain = crate::encounter::LayerCost::enter(&ice).ordinary(0) == 0
                && ice.subs.iter().all(|r| {
                    let e = &r.effect;
                    e.end == Some("run")
                        && e.damage.is_none()
                        && !e.tag
                        && !e.trash
                        && !e.credit
                        && r.credit_loss().is_none()
                })
                && !d.triggers.iter().any(|t| {
                    matches!(
                        t.on,
                        Event::Rezzed | Event::OwnEncounter | Event::Encountered
                    )
                });
            stops.push(Stop {
                id,
                copies,
                fee,
                later: launch.later_price(layer, id).unwrap_or(fee),
                plain,
            });
        }
        (!stops.is_empty()).then_some(Destination {
            site,
            hidden: known.is_none(),
            stops,
            basic,
            routes,
        })
    }
    fn pressure_attack(
        &self,
        site: &Server,
        action: usize,
        setup: Option<usize>,
        bank: i64,
        spent: i64,
    ) -> Option<Attack> {
        let a = &self.view.offers[action];
        let mut clicks = action_clicks(a);
        let step = if let Some(index) = setup {
            let prepare = &self.view.offers[index];
            if prepare.card.is_some() && prepare.card == a.card
                || spent > 0 && printed(prepare).is_some_and(|p| p.has_subtype("priority"))
            {
                return None;
            }
            clicks += action_clicks(prepare);
            self.step(prepare)?
        } else {
            Default::default()
        };
        if clicks + spent > self.clicks || cost(a) > self.credits + step.income {
            return None;
        }
        // A paid probe has already consumed its click. Reprice every
        // follow-up against the shorter clock, including urgency and
        // action costs. Keep the same observation and decision memory.
        let next = Seat {
            clicks: self.clicks - spent,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let score = next.route_cents(
            &site.id,
            a.id,
            cost(a),
            clicks,
            runs::run_plan(a),
            Launch::Clear { bank, step },
        );
        let value = score
            - 100 * (clicks - action_clicks(a))
            - 50 * i64::from(step.used.is_some() || step.install.is_some());
        (value > 0).then_some(Attack {
            action,
            setup,
            value,
        })
    }
    fn after_rez(&self, to: &Destination<'_>, bank: i64, deeper: bool) -> Option<Attack> {
        let choices = std::iter::once(None).chain(
            self.view
                .offers
                .iter()
                .enumerate()
                .filter(|(_, a)| deeper && self.step(a).is_some())
                .map(|(i, _)| Some(i)),
        );
        choices
            .flat_map(|setup| {
                to.routes
                    .iter()
                    .filter_map(move |&i| self.pressure_attack(to.site, i, setup, bank, 1))
            })
            .max_by_key(|x| {
                (
                    x.value,
                    x.setup.is_none(),
                    self.view.offers[x.action].kind == "run",
                )
            })
    }

    /// Keep one complete bid per productive first run. The follow-up
    /// is a response to a particular rez, not an independent reward.
    /// Another source may leave a safer or better-funded continuation.
    pub(super) fn rez_probes(&self, menu: &crate::Menu) -> Vec<Probe> {
        let cash = self.view.corp.credits;
        if self.view.runner.passage.outer_ice_block
            || self.opponent.is_none()
            || self.clicks < 2
            || cash == 0
            || self.view.runner.tags > 0
            || self.scored_run_hit() > 0
            || self
                .view
                .servers
                .iter()
                .filter(|s| matches!(s.ice.as_slice(),[p] if !p.rezzed))
                .take(2)
                .count()
                < 2
        {
            return Vec::new();
        }
        let pool = self.available_guards();
        let total = pool.values().map(|&n| u32::from(n)).sum();
        let destinations = self
            .view
            .servers
            .iter()
            .filter_map(|s| self.vulnerable(s, &pool))
            .collect::<Vec<_>>();
        if destinations.len() < 2 {
            return Vec::new();
        }
        let scores = self.menu_scores(menu);
        let mut probes = Vec::new();
        let mut quoted = BTreeMap::new();
        for from in &destinations {
            let Some(action) = from.basic else { continue };
            let a = &self.view.offers[action];
            // The stopped branch spends one click and no other
            // resources before the follow-up. Don't promise it where
            // the first launch has a toll or a different click cost.
            if self.memory.runs.visits(&from.site.id) > 0
                || cost(a) > 0
                || action_clicks(a) != 1
                || runs::entry_fees(self.view, from.site, true, true) != (0, 0)
            {
                continue;
            }
            let direct = scores[action];
            // A plain wall can make the isolated attack worth less
            // than zero by denying every access. If every possible
            // guard is just such a stop, its paid reply is exactly
            // what the second attack exploits. Keep the veto for
            // negative approaches with any unpriced encounter risk.
            let plain = from
                .stops
                .iter()
                .filter(|s| s.plain)
                .map(|s| u32::from(s.copies))
                .sum::<u32>();
            if from.hidden && direct < 0 && plain != total {
                continue;
            }
            let fallback = direct.max(0) as f64;
            let Some(decline) = self.pressure_attack(from.site, action, None, cash, 0) else {
                continue;
            };
            let mut value = fallback;
            let mut probability = 0.;
            #[cfg(test)]
            let mut replies = vec![];
            for &guard in from.stops.iter().filter(|s| s.plain) {
                let left = cash - guard.fee;
                let chance = if from.hidden {
                    f64::from(guard.copies) / f64::from(total)
                } else {
                    1.
                };
                let mut response = None;
                let mut high = fallback;
                for to in &destinations {
                    if to.site.id == from.site.id {
                        continue;
                    }
                    let opens = to.openings(guard, from.hidden, total, left);
                    if opens == 0. {
                        continue;
                    }
                    let deeper = opens >= 0.25 && self.clicks >= 3;
                    let Some(attack) = *quoted
                        .entry((&to.site.id, left, deeper))
                        .or_insert_with(|| self.after_rez(to, left, deeper))
                    else {
                        continue;
                    };
                    let paid = (attack.value - 100 + 25 * guard.fee) as f64;
                    let pressure = 0.6 * (decline.value as f64).min(paid) + 0.4 * paid;
                    let estimate = fallback + opens * (pressure - fallback);
                    if estimate > high {
                        high = estimate;
                        response = Some((opens, attack));
                    }
                }
                if let Some((opens, _attack)) = response {
                    #[cfg(test)]
                    replies.push((guard.id, _attack));
                    probability += chance * opens;
                    value += chance * (high - fallback);
                }
            }
            if probability > 0. && value > fallback {
                probes.push(Probe {
                    action,
                    value,
                    #[cfg(test)]
                    probability,
                    #[cfg(test)]
                    replies,
                });
            }
        }
        probes
    }

    #[cfg(test)]
    fn rez_pressure(&self, menu: &crate::Menu) -> Option<Probe> {
        let direct = *self.menu_scores(menu).iter().max()? as f64;
        self.rez_probes(menu)
            .into_iter()
            .filter(|p| p.value > direct)
            .max_by(|a, b| a.value.total_cmp(&b.value))
    }
}
#[cfg(test)]
mod tests;
