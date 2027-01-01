//! Compare a paid install, a search, a speculative draw and saving for a
//! held tool on the same clock. Only the first click is committed. An
//! unknown guard is a distribution over remaining prints, never a slot.
use super::*;
pub(super) mod layers;
#[cfg(test)]
mod tests;
use trace7_rules::cards::{ai::Setup, selection::ToGrip};
use trace7_rules::observation::row::printed_rows;

#[derive(Clone, Copy)]
enum Preparation {
    Search,
    Draw(i64),
    Install(usize),
    Fund,
}

#[derive(Clone, Copy)]
struct Step {
    choice: Preparation,
    income: i64,
    clicks: i64,
    forced_discard: bool,
}

impl Step {
    /// The selected install spends this turn's credits even if the
    /// attack is later. Other plans can wait for the next refresh.
    fn install_window(&self, later: bool) -> InstallWindow {
        if later && !matches!(self.choice, Preparation::Install(_)) {
            InstallWindow::NextTurn
        } else {
            InstallWindow::Current
        }
    }

    fn useful(&self, t: &Tool, credits: i64) -> bool {
        match self.choice {
            Preparation::Search | Preparation::Draw(_) => t.held.is_none(),
            Preparation::Install(i) => t.held == Some(i),
            Preparation::Fund => t.held.is_some() && t.price + 4 > credits,
        }
    }

    fn ceiling(&self) -> f64 {
        match self.choice {
            Preparation::Draw(_) => 7.5,
            Preparation::Search => 8.8,
            Preparation::Install(_) => 6.,
            Preparation::Fund => 6.2,
        }
    }

    /// If the last click forces an immediate discard, pay only for the
    /// chance of finding the answer and the actual basic-draw reward.
    fn draw_floor(&self, floor: f64) -> f64 {
        if self.forced_discard { 0. } else { floor }
    }

    fn score(&self, base: f64, gain: f64, credits: i64) -> f64 {
        self.ceiling().min(match self.choice {
            Preparation::Draw(_) => {
                base.max(if credits >= 3 {
                    self.draw_floor(3.5)
                } else {
                    0.
                }) + 6. * gain
            }
            Preparation::Search => base + 6. * gain,
            Preparation::Install(_) => base + 2.8 * gain,
            Preparation::Fund => base + 1.5 * gain * self.income.min(2) as f64,
        })
    }
}

struct Gap {
    site: usize,
    weight: f64,
    expiry: f64,
    now: Option<i64>,
    opening: Option<i64>,
    turn: i64,
}

pub(super) struct Tool {
    pub(super) id: PrintId,
    pub(super) held: Option<usize>,
    pub(super) price: i64,
    pub(super) committed: crate::accounts::InstallSpend,
    opening: (i64, crate::accounts::InstallSpend),
    count: u16,
    gaps: Vec<Gap>,
}

impl Tool {
    fn coverage(&self, turn: i64, window: InstallWindow, bank: i64, funded: Option<i64>) -> f64 {
        self.gaps
            .iter()
            .filter_map(|g| {
                Some((
                    g,
                    if window.next_turn() {
                        g.opening?
                    } else {
                        g.now?
                    },
                ))
            })
            .filter(|(g, cost)| {
                g.turn <= turn && *cost <= bank && funded.is_none_or(|cash| *cost > cash)
            })
            .map(|(g, cost)| {
                let urgency = if turn == 0 {
                    1. + g.expiry
                } else {
                    1. - 0.5 * g.expiry
                };
                urgency * g.weight / (1. + 0.08 * cost as f64)
            })
            .sum::<f64>()
            .min(1.)
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    pub action: usize,
    pub score: i64,
    tools: [Option<PrintId>; 2],
    #[cfg(test)]
    turn: i64,
    #[cfg(test)]
    bank: i64,
    #[cfg(test)]
    reach: Option<f64>,
}

pub(super) fn tutor(a: &Offer) -> bool {
    a.kind == OfferKind::Play
        && rules(a).is_some_and(|d| {
            d.ai.iter()
                .any(|h| matches!(h, Hint::Setup(Setup::BreakerSearch)))
                || matches!(d.play, [Effect::ToGrip(ToGrip::Breaker)])
        })
}

// With one copy sufficient, each extra title contributes only the drop
// in the probability of missing every more valuable title. A second hit
// in the same sample does not buy another installation or another run.
fn best_draw(deck: i64, drawn: i64, hits: &[(f64, &Tool)]) -> f64 {
    let mut outs = 0;
    let mut miss = 1.;
    let mut value = 0.;
    for &(weight, tool) in hits {
        outs += i64::from(tool.count);
        let mut next = 1.;
        for k in 0..drawn.min(deck) {
            next *= (deck - outs - k).max(0) as f64 / (deck - k) as f64;
        }
        value += (miss - next) * weight;
        if next == 0. {
            break;
        }
        miss = next;
    }
    value
}

pub(super) fn impact(p: &Seen) -> f64 {
    let mut risk: f64 = 0.;
    let Some(ice) = rules(p).and_then(|d| d.ice) else {
        return 0.;
    };
    for row in &p.subs {
        let fx = &row.effect;
        if fx.safe_to_fire {
            continue;
        }
        if fx.end.is_some() || fx.no_steal || fx.core || fx.trash {
            return if ice.break_clicks > 0 { 0.45 } else { 1. };
        }
        if fx.return_to_grip || fx.no_spend || fx.damage.is_some() || fx.damage_per_tag || fx.tag {
            risk = 0.45;
        }
    }
    risk
}

pub(crate) fn possible_layer(layer: &Seen, id: PrintId, server: &str) -> Seen {
    let mut p = Seen {
        strength: projected_strength(id, server, layer),
        uid: layer.uid.clone(),
        id: Some(id),
        suppressed: layer.suppressed,
        rez_cost: layer.rez_cost,
        virtual_advancement: layer.virtual_advancement,
        ..Default::default()
    };
    if !p
        .live_text()
        .is_some_and(|d| d.modifiers.contains(&Modifier::SuppressHosted))
    {
        p.hosted.clone_from(&layer.hosted);
    }
    p.held.clone_from(&layer.held);
    p.counters = layer.counters.clone();
    p.subs = printed_rows(id, None);
    p
}

impl Seat<'_> {
    /// The caller chooses a remembered face or a hypothesis from the
    /// visible pool. Price that face at this server before treating it as
    /// active. Funding and the decision to rez belong to the original slot.
    pub(super) fn rez_layer(&self, slot: &Seen, id: PrintId, site: &Server) -> Seen {
        let fee = layers::defense::fee_for(slot, Some(id));
        self.paid_layer(slot, id, site, self.view.corp.credits - fee)
    }

    /// A simulated payment already includes earlier purchases, taxes and
    /// discounts. Use that balance directly, without charging a second time.
    pub(crate) fn paid_layer(
        &self,
        slot: &Seen,
        id: PrintId,
        site: &Server,
        remaining: i64,
    ) -> Seen {
        let mut layer = possible_layer(slot, id, &site.id);
        let quote = self.guard_strength_at(&layer, site, remaining);
        layer.strength = quote.map(|q| q.current);
        layer.encounter_delta = quote.map_or(0, |q| q.encounter_delta);
        layer.rezzed = true;
        layer
    }

    /// An earlier purchase can also change the strength of already
    /// active ice. Preserve all observed rows and temporary effects.
    pub(crate) fn defending_layer<'a>(
        &self,
        slot: &'a Seen,
        id: PrintId,
        site: &Server,
        remaining: i64,
    ) -> std::borrow::Cow<'a, Seen> {
        use std::borrow::Cow;
        if !slot.rezzed {
            return Cow::Owned(self.paid_layer(slot, id, site, remaining));
        }
        if remaining != self.view.corp.credits
            && let Some(quote) = self.guard_strength_at(slot, site, remaining)
            && slot.strength != Some(quote.current)
        {
            let mut changed = slot.clone();
            changed.strength = Some(quote.current);
            return Cow::Owned(changed);
        }
        Cow::Borrowed(slot)
    }

    /// Estimate the first harmful encounter separately from the chance
    /// of being stopped. Count physical copies once across all the hidden
    /// layers; unknown triggers and compound instructions stay dangerous.
    pub(super) fn hidden_grip_cost(
        &self,
        layers: usize,
        site: &Server,
        via: Option<PrintId>,
        outer_grip: Option<i64>,
    ) -> i64 {
        use trace7_rules::cards::{
            CorpEffect, Subroutine, effects,
            ice::{Row, RowLabel},
        };
        use trace7_rules::observation::row::consequence;

        let dangerous = |id| {
            let Some(d) = definition(id) else { return true };
            let Some(ice) = d.ice else { return true };
            if !d.abilities.is_empty()
                || ice.encounter_impact.is_some()
                || d.triggers.iter().any(|t| {
                    // Unknown callbacks can hurt on rez, encounter or passage.
                    let mut steps = effects(id, t.on);
                    !matches!(
                        steps.next(),
                        Some(
                            Effect::Gain(_)
                                | Effect::AddVirus(_)
                                | Effect::Corp(
                                    CorpEffect::Purge | CorpEffect::LoseRunnerCredits(_)
                                )
                        )
                    ) || steps.next().is_some()
                })
            {
                return true;
            }
            ice.subs
                .iter()
                .copied()
                .chain(ice.extra.map(|e| e.instruction))
                .enumerate()
                .any(|(i, instruction)| match instruction {
                    Subroutine::LoseClicks(_) | Subroutine::Strengthen(_) => false,
                    Subroutine::Trace(_) | Subroutine::Resolve(_) => true,
                    _ => consequence(
                        id,
                        Row {
                            label: RowLabel::Printed(i),
                            instruction,
                        },
                    )
                    .is_none_or(|fx| {
                        fx.damage.is_some()
                            || fx.damage_per_tag
                            || fx.core
                            || fx.copy_sub
                            || fx.tag
                            || fx.install_from.is_some()
                    }),
                })
        };
        let pool = self.available_guards();
        let mut total = 0;
        let mut safe = 0;
        for (&id, &copies) in &pool {
            total += usize::from(copies);
            if !dangerous(id) {
                safe += usize::from(copies);
            }
        }
        if total < layers {
            return 300;
        }
        let harm = 1. - prizes::all_miss(total, safe, layers);
        // A payable flatline before the first encounter rules out
        // even a winning access. Charge at least that lost hit on its
        // branch, replacing the ordinary exposure charge once.
        let lethal = outer_grip.map_or(0, |grip| self.lethal_rez_copies(site, via, grip, &pool));
        let fatal = lethal as f64 / total as f64;
        (300. * (harm - fatal).max(0.) + closing::PAYABLE_HIT * fatal).round() as i64
    }

    pub(super) fn available_guards(&self) -> List {
        let known = &self.memory.knowledge;
        let mut guards: List = self
            .opponent
            .into_iter()
            .flat_map(|list| list.keys())
            .filter(|i| i.card().kind == Kind::Ice)
            .map(|&id| (id, known.copies(self.opponent, id)))
            .collect();
        for id in known.known_hq().chain(known.prefix()).chain(
            self.layers()
                .filter(|p| p.id.is_none())
                .filter_map(|p| p.seen_id),
        ) {
            if let Some(n) = guards.get_mut(&id) {
                *n = n.saturating_sub(1);
            }
        }
        guards.retain(|_, n| *n > 0);
        guards
    }

    pub(super) fn tools(&self) -> Vec<Tool> {
        self.tools_with(self.remaining_stack().unwrap_or_default())
    }
    pub(super) fn tools_with(&self, stack: List) -> Vec<Tool> {
        // Price a held answer first, including tools we cannot yet afford.
        let mut tools = Vec::new();
        let held = self
            .hand
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((p.id?, Some(i), 0)));
        let drawn = stack
            .into_iter()
            .filter(|(_, n)| *n > 0)
            .map(|(id, n)| (id, None, n));
        for (id, hand, count) in held.chain(drawn) {
            let Some(d) = definition(id) else { continue };
            if d.breaker.is_none()
                || !d.pay_extra.is_empty()
                || self.installed(id.name())
                || (if hand.is_some() {
                    self.grip_install(id)
                } else {
                    self.new_install(id)
                })
                .space()
                    < 0
                || tools.iter().any(|t: &Tool| t.id == id)
            {
                continue;
            }
            let offer = hand.and_then(|i| {
                self.view.offers.iter().find(|a| {
                    a.kind == OfferKind::Play
                        && !a.secondary
                        && a.card.as_ref() == Some(&self.hand[i].uid)
                })
            });
            let Some(price) = offer.map(cost).or_else(|| {
                self.install_cost(id, InstallFrom::Standard(0), None, InstallWindow::Current)
            }) else {
                continue;
            };
            if offer.is_some_and(|a| a.play_warning)
                || (hand.is_some() && offer.is_none() && price <= self.credits)
            {
                continue;
            }
            let (price, committed) = self.install_payment(id, price, None);
            let Some(opening) = self.opening_install_price(id, None, None) else {
                continue;
            };
            tools.push(Tool {
                id,
                held: hand,
                price,
                committed,
                opening,
                count,
                gaps: vec![],
            });
        }
        tools
    }

    fn coverage(&self, tools: &mut [Tool], pool: &List) {
        let total: f64 = pool.values().map(|&n| f64::from(n)).sum();
        // Search at encounter time already covers any one of these gaps.
        // Exclude that layer from the *marginal* benefit of digging. A
        // complete route still has to pay for each install and can consume
        // each search program only once.
        let search = self.rig().find(|p| {
            p.live_text()
                .and_then(Definition::program_search_fee)
                .is_some()
        });
        let searchable = search.and_then(|source| {
            let mut stack = self.remaining_stack()?;
            stack.retain(|id, count| {
                let c = id.card();
                *count > 0
                    && c.kind == Kind::Program
                    && self.new_install(*id).retiring(Some(source)).space() >= 0
            });
            Some((source, stack))
        });
        for (index, site) in self.view.servers.iter().enumerate() {
            if site.ice.is_empty() || site.id == "archives" {
                continue;
            }
            let remote = site.id != "hq" && site.id != "rd";
            let priority = if remote { 1.2 } else { 1. } / (site.ice.len() as f64).sqrt();
            let expiry = if remote && !site.root_slots().is_empty() {
                self.score_window(site).ready
            } else {
                0.
            };
            let tax = prizes::SiteTax::active(site).credits;
            // Project initial strength, stealth and counters once per
            // destination. A bare print makes finite breakers look empty.
            let installed: Vec<_> = tools
                .iter()
                .map(|t| {
                    let face = self.grip_install(t.id).program(site);
                    let balances = |paid: &crate::accounts::InstallSpend| {
                        self.funded_accounts(site, Some(&face), None, paid)
                    };
                    let now = balances(&t.committed);
                    let opening = balances(&t.opening.1);
                    (face, now, opening)
                })
                .collect();
            let mut consider = |p: &Seen, active: bool, probability: f64| {
                if p.print().is_none() {
                    return;
                }
                let fee = if active { 0 } else { layers::defense::fee(p) };
                let turn = ((fee - self.view.corp.credits).max(0) + 2) / 3;
                let weight = probability * priority * impact(p);
                if turn > 2
                    || weight <= 0.
                    || self.row_price(p).is_some()
                    || !self.needs_decoder(&site.id, p)
                        && paid_bypass(p, site, p.subs.len(), self.rig(), true).is_some()
                    || searchable.as_ref().is_some_and(|(source, stack)| {
                        stack.keys().any(|&id| {
                            let change = self.new_install(id).retiring(Some(source));
                            change.price(0, None).is_some_and(|(_, paid)| {
                                self.installed_passage(change, p, site, &paid).is_some()
                            })
                        })
                    })
                {
                    return;
                }
                let strength = self.encounter_strength(p);
                let rows = self.breaks_needed(p);
                let mut held = i64::MAX;
                let mut held_later = i64::MAX;
                for (t, (face, current, refreshed)) in tools.iter_mut().zip(&installed) {
                    let Some(cost) = self.breaker_quote_at(face, p, strength, rows) else {
                        continue;
                    };
                    let bill = LayerCost::enter(p)
                        .plus(LayerCost::ability(p, face, cost))
                        .with_pool(tax);
                    let total = |price: i64, funds: &crate::accounts::RunnerAccounts| {
                        bill.eligible(&funds.program).then(|| {
                            price
                                + bill
                                    .estimate(
                                        0,
                                        funds.ordinary + self.view.corp.bad_pub,
                                        &funds.program,
                                    )
                                    .pool
                        })
                    };
                    let now = total(t.price, current);
                    let opening = total(t.opening.0, refreshed);
                    if now.is_none() && opening.is_none() {
                        continue;
                    }
                    if t.held.is_some() {
                        held = held.min(now.unwrap_or(i64::MAX));
                        held_later = held_later.min(opening.unwrap_or(i64::MAX));
                    } else if now.is_none_or(|price| price >= held)
                        && opening.is_none_or(|price| price >= held_later)
                    {
                        continue;
                    }
                    t.gaps.push(Gap {
                        site: index,
                        weight,
                        expiry,
                        now,
                        opening,
                        turn,
                    });
                }
            };
            for layer in &site.ice {
                if layer.rezzed || layer.id.is_some() && !layer.subs.is_empty() {
                    consider(layer, layer.rezzed, 1.);
                } else if let Some(id) = layer.print() {
                    consider(&self.rez_layer(layer, id, site), false, 1.);
                } else {
                    for (&id, &count) in pool {
                        consider(
                            &self.rez_layer(layer, id, site),
                            false,
                            f64::from(count) / total,
                        );
                    }
                }
            }
        }
    }

    fn preparation(&self, a: &Offer) -> Option<Step> {
        if a.early_answer || a.secondary || a.play_warning {
            return None;
        }
        let mut clicks = a.click_cost.max(1);
        let mut install = None;
        let (income, drawn) = if tutor(a) {
            return Some(Step {
                choice: Preparation::Search,
                income: -cost(a),
                clicks,
                forced_discard: false,
            });
        } else if a.kind == OfferKind::Play
            && let Some(terms) = rules(a)?.refill()
        {
            // A lost click on the last click of a turn costs nothing.
            clicks = (clicks + i64::from(terms.lose_click)).min(self.clicks);
            (
                terms.credits - cost(a),
                terms.draw.min(self.view.runner.deck),
            )
        } else if let Some(e) = economy::Income::from_offer(self, a) {
            clicks = e.clicks;
            (e.credits - e.cost, e.draw)
        } else {
            let step = self.step(a)?;
            install = step
                .install
                .and_then(|p| self.hand.iter().position(|f| std::ptr::eq(f, p)));
            (
                step.income,
                if a.kind == OfferKind::Draw {
                    self.basic_cards(1)
                } else {
                    0
                },
            )
        };
        let choice = if drawn > 0 {
            if drawn > self.view.runner.deck || self.hand.len() as i64 > self.view.runner.limit {
                return None;
            }
            Preparation::Draw(drawn)
        } else if let Some(i) = install {
            Preparation::Install(i)
        } else if income > 0 {
            Preparation::Fund
        } else {
            return None;
        };
        Some(Step {
            choice,
            income,
            clicks,
            forced_discard: a.kind == OfferKind::Draw
                && self.clicks == clicks
                && self.hand.len() as i64 >= self.view.runner.limit,
        })
    }

    pub(crate) fn breaker_tutor(&self, a: &Offer) -> Option<PrintId> {
        if !tutor(a) {
            return None;
        }
        if let Some(plan) = self.install_pair()
            && self.view.offers[plan.action].card == a.card
            && plan.search.is_some()
        {
            return plan.search;
        }
        if let Some((index, id)) = self.program_for_steal()
            && self.view.offers[index].card == a.card
        {
            return Some(id);
        }
        let p = self.prepare_breakers(&crate::Menu::default())?;
        if self.view.offers[p.action].card != a.card {
            return None;
        }
        p.tools
            .into_iter()
            .flatten()
            .find(|id| !self.hand.iter().any(|p| p.id == Some(*id)))
    }

    pub(super) fn prepare_breakers(&self, menu: &crate::Menu) -> Option<Plan> {
        let v = self.view;
        let r = &v.runner;
        if self.opponent.is_none()
            || self.clicks <= 0
            || r.tags > 0
            || v.phase != "action"
            || !v.servers.iter().any(|s| {
                !s.ice.is_empty()
                    && (!matches!(s.id.as_str(), "rd" | "hq" | "archives")
                        || s.ice.len() >= 2
                        // A tutor can open even a single visible stop.
                        // Without a successful run, budget both the
                        // search and the later install.
                        || s.id != "archives" && v.offers.iter().any(tutor)
                        || s.ice.iter().any(|p| !p.rezzed))
            })
        {
            return None;
        }
        let scores = self.menu_scores(menu);
        let mut best = scores.iter().copied().max()?.max(0) as f64 / 100.;
        if best >= 9. {
            return None;
        }
        let mut steps: Vec<_> = v
            .offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if scores[i] < 0 {
                    return None;
                }
                let step = self.preparation(a)?;
                (step.clicks <= self.clicks && self.credits + step.income >= 0).then_some((
                    i,
                    step,
                    scores[i] as f64 / 100.,
                ))
            })
            .collect();
        // A multi-layer plan can justify funding the existing rig even
        // when there are no new tools. Keep those steps in the search.
        let layered = best < 8.
            && v.servers
                .iter()
                .any(|s| s.id != "archives" && s.ice.len() >= 2);
        if steps.is_empty() || (!layered && steps.iter().all(|(_, s, _)| s.ceiling() <= best)) {
            return None;
        }
        let mut tools = self.tools();
        if !layered && tools.is_empty() {
            return None;
        }
        let pool = if self.layers().any(|p| p.print().is_none()) {
            self.available_guards()
        } else {
            List::default()
        };
        if !tools.is_empty() {
            self.coverage(&mut tools, &pool);
            tools.retain(|t| !t.gaps.is_empty());
        }
        if !layered && tools.is_empty() {
            return None;
        }
        // Equal scores retain the first plan. Consider the grip's
        // funding and draw events before banking or drawing manually,
        // then installs and finally tutors, as in the setup search.
        steps.sort_by_key(|&(i, step, _)| {
            let offer = &v.offers[i];
            match step.choice {
                Preparation::Search => (4, i),
                Preparation::Install(slot) => (3, slot),
                _ if offer.kind == OfferKind::Play => (
                    0,
                    self.hand
                        .iter()
                        .position(|p| offer.card.as_ref() == Some(&p.uid))
                        .unwrap_or(i),
                ),
                _ if offer.kind == OfferKind::Credit => (1, i),
                _ => (2, i),
            }
        });
        let mut plan = None;
        let mut hits = Vec::with_capacity(tools.len());
        for &(action, step, base) in &steps {
            if step.ceiling() <= best || tools.is_empty() {
                continue;
            }
            let drawn = match step.choice {
                Preparation::Draw(n) => n,
                _ => 0,
            };
            let installed = matches!(step.choice, Preparation::Install(_));
            // Taking income earns a coverage bonus only for layers that
            // still cost more than the existing bank, including install.
            let funded = matches!(step.choice, Preparation::Fund).then_some(self.credits);
            for turn in 0..=2 {
                let spare = self.clicks - step.clicks + 4 * turn - if installed { 1 } else { 2 };
                if spare < 0 {
                    continue;
                }
                let extra = if drawn > 0 {
                    4.min(r.deck - drawn).min(spare)
                } else {
                    0
                };
                for more in 0..=extra {
                    let bank =
                        self.credits + spare - more + if installed { 0 } else { step.income };
                    hits.clear();
                    for t in &tools {
                        if step.useful(t, self.credits) {
                            let value =
                                t.coverage(turn, step.install_window(turn > 0), bank, funded);
                            if value > 0. {
                                hits.push((value, t));
                            }
                        }
                    }
                    if hits.is_empty() {
                        continue;
                    }
                    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
                    let mass = if drawn > 0 {
                        best_draw(r.deck, drawn + more, &hits)
                    } else {
                        hits[0].0
                    };
                    let gain = mass / (1. + 0.18 * turn as f64 + 0.16 * more as f64);
                    let score = step.score(base, gain, self.credits);
                    if score > best {
                        best = score;
                        plan = Some(Plan {
                            action,
                            score: (score * 100.).round() as i64,
                            tools: [Some(hits[0].1.id), None],
                            #[cfg(test)]
                            turn,
                            #[cfg(test)]
                            bank,
                            #[cfg(test)]
                            reach: None,
                        });
                    }
                }
            }
        }
        if layered && best < 8. {
            self.prepare_layers(&tools, &pool, &steps, best).or(plan)
        } else {
            plan
        }
    }
}
