//! Price a possible scoring remote from the registered list and public
//! observations. All candidates share the same approach and steal budget.
use super::*;
mod paths;
mod window;
use window::Budget;

#[derive(Clone, Copy)]
pub(super) struct Attack<'a> {
    pub value: i64,
    pub budget: i64,
    pub grip: i64,
    pub tax: i64,
    pub entry: routes::Entry<'a>,
}

pub(super) struct Forecast {
    pub agenda: f64,
    pub(super) window: ScoreWindow,
    pub urgent: bool,
    prices: Vec<Candidate>,
    tolls: Vec<HiddenToll>,
}

#[derive(Default, Clone, Copy)]
pub(super) struct ScoreWindow {
    pub ready: f64,
    pub points: f64,
    pub wins: f64,
}

fn urgency(points: f64, wins: f64) -> f64 {
    2.5 * points + 20. * wins
}

/// Conditional on the remote containing an agenda, one other
/// unidentified root must be an upgrade. Reserve its approach payment
/// *before* the steal. Treat different possible upgrades as alternatives.
struct HiddenToll {
    share: f64,
    rez: i64,
    credits: i64,
    clicks: i64,
}

impl HiddenToll {
    fn stops(&self, path: &Approach, reserve: (i64, i64)) -> bool {
        path.corp_credits >= self.rez
            && path.credits - reserve.0 < self.credits
            && (self.clicks == 0 || path.clicks - reserve.1 < self.clicks)
    }
}

struct Candidate {
    id: PrintId,
    chance: f64,
    points: i64,
    steal_points: i64,
    credits: i64,
    clicks: i64,
    damage: i64,
}

impl Candidate {
    fn payable(&self, path: &Approach) -> bool {
        self.credits <= path.credits && self.clicks <= path.clicks && self.damage <= path.grip
    }
}

impl Forecast {
    pub(super) fn candidates(&self) -> impl Iterator<Item = (PrintId, f64)> + '_ {
        self.prices.iter().map(|price| (price.id, price.chance))
    }

    fn stopped(&self, path: &Approach, reserve: (i64, i64)) -> f64 {
        self.tolls
            .iter()
            .filter(|t| t.stops(path, reserve))
            .map(|t| t.share)
            .sum::<f64>()
            .min(1.)
    }

    /// Each candidate only contributes on paths which leave enough of
    /// every required resource. A possible steal is never a known prize.
    fn prevented(&self, v: &Observation, path: &Approach) -> (f64, f64) {
        let mut points = 0.;
        let mut wins = 0.;
        for p in self.prices.iter().filter(|p| p.payable(path)) {
            let reach = p.chance * (1. - self.stopped(path, (p.credits, p.clicks)));
            points += reach * p.points as f64;
            if near_win(&v.corp, p.points) {
                wins += reach;
            }
        }
        (points, wins)
    }

    /// Risk a possible lethal ambush only when this very card could
    /// decide the game for either side and the Runner can take it.
    pub(super) fn decisive_contest(&self, v: &Observation, site: &Server, after: &Approach) -> f64 {
        if site.root_slots().len() != 1 || site.root_slots()[0].print().is_some() {
            return 0.;
        }
        self.prices
            .iter()
            .filter(|p| {
                p.payable(after)
                    && near_win(&v.corp, p.points)
                    && near_win(&v.runner, p.steal_points)
            })
            .map(|p| p.chance)
            .sum()
    }
}

impl Seat<'_> {
    /// Chance of an ice stop and expected layers passed, in encounter
    /// order. The visible route already fits. Unknown slots independently
    /// sample the remaining printed pool; the Corp can save for the first
    /// unaffordable break. This does not price cumulative hidden taxes.
    pub(super) fn event_passage(
        &self,
        site: &Server,
        entry: routes::Entry<'_>,
        bank: i64,
        grip: i64,
    ) -> (f64, f64, i64) {
        let unknown = |p: &Seen| !p.rezzed && p.print().is_none();
        if !site.ice.iter().any(unknown) {
            return (0., site.ice.len() as f64, 0);
        }
        let route = super::passage::Route::launch(self, site, None);
        let pool = self.available_guards();
        let total: u32 = pool.values().copied().map(u32::from).sum();
        let bypass = self.automatic_bypass(entry.event);
        let draw = self.stop_draw(entry.event);
        let mut recovery = 0.;
        let (mut reach, mut passed) = (1., 0.);
        for (i, layer) in site.ice.iter().rev().enumerate() {
            if unknown(layer) {
                let mut closed = 0.;
                for (&id, &copies) in &pool {
                    let fee = route
                        .as_ref()
                        .map_or_else(|| id.card().cost.map(i64::from), |r| r.estimate(layer, id));
                    let Some(fee) = fee.filter(|&n| n <= self.opening_bank()) else {
                        continue;
                    };
                    if definition(id).is_some_and(|d| d.rez_cost.is_some()) {
                        continue;
                    }
                    let ice = self.paid_layer(layer, id, site, self.opening_bank() - fee);
                    if bypass.is_some_and(|id| self.skips_encounter(site, &ice, id, i + 1))
                        || paid_bypass(&ice, site, ice.subs.len(), self.rig(), true)
                            .is_some_and(|n| n <= bank)
                    {
                        continue;
                    }
                    // A printed conditional stop can still deny the event:
                    // check pool losses, click breaks and remaining grip
                    // with the same prices as a visible encounter.
                    let passage = self.approach_cost(
                        &site.id,
                        std::iter::once(&ice),
                        bank,
                        grip,
                        0,
                        Some(entry),
                    );
                    if draw > 0 && passage.is_none() && super::receipts::clean_stop(&ice) {
                        recovery += reach * f64::from(copies) / f64::from(total.max(1));
                    }
                    closed += f64::from(copies) * passage.map_or(1., |p| p.discard_stop);
                }
                reach *= 1. - closed / f64::from(total.max(1));
            }
            passed += reach;
        }
        (
            1. - reach,
            passed,
            (recovery * 100. * self.grip_price(grip, draw)).round() as i64,
        )
    }

    /// A tool can open a server but arrive too late for its current
    /// prize. Use the Corp's chances to score, even if the Runner cannot
    /// afford the steal yet.
    pub(super) fn score_window(&self, site: &Server) -> ScoreWindow {
        self.score_window_at(site, self.view.corp.credits)
    }

    pub(super) fn score_window_at(&self, site: &Server, cash: i64) -> ScoreWindow {
        let Some(list) = self.opponent else {
            return ScoreWindow::default();
        };
        for p in site.root_contents() {
            let Some(id) = p
                .print()
                .or_else(|| self.memory.knowledge.known_root(&p.uid))
            else {
                continue;
            };
            if id.card().kind != Kind::Agenda {
                continue;
            }
            let budget = Budget::new(self, site, list, false);
            let need = p
                .advancement
                .unwrap_or_else(|| self.estimated_requirement(id, budget.discount))
                - p.counters.advancement;
            let ready = budget.ready(id, need, cash);
            let win = near_win(
                &self.view.corp,
                i64::from(id.card().points.unwrap_or_default()),
            );
            return ScoreWindow {
                ready,
                points: ready * f64::from(id.card().points.unwrap_or_default()),
                wins: if win { ready } else { 0. },
            };
        }
        self.remote_budget(site, self.credits, cash)
            .map(|f| f.window)
            .unwrap_or_default()
    }

    /// The Corp has one bank for its next turn. Count only the strongest
    /// scoring line a transfer delays, at half the value of a permanent steal.
    pub(super) fn delayed_score(&self, bank: i64, after: i64) -> Option<(&str, i64)> {
        if self.level != ARCHITECT || self.opponent.is_none() || bank <= after {
            return None;
        }
        self.view
            .servers
            .iter()
            .filter(|site| site.id.starts_with("remote"))
            .filter_map(|site| {
                let before = self.score_window_at(site, bank);
                if before.ready == 0. {
                    return None;
                }
                let later = self.score_window_at(site, after);
                let value = (50. * urgency(before.points - later.points, before.wins - later.wins))
                    .round() as i64;
                (value > 0).then_some((site.id.as_str(), value))
            })
            .max_by_key(|(_, value)| *value)
    }

    /// Only a hidden root with enough time and money for an ordinary
    /// score is a forecast here. Known prizes have their own planner.
    /// At the last opportunity to contest an advanced remote, a lethal
    /// steal and conceding a winning score lose the same game. Compare
    /// payable wins denied with *additional* losses from retaliation.
    /// Keep the usual buffer if an advanced asset or upgrade is plausible.
    pub(crate) fn last_remote_chance(&self, site: &Server, grip: i64, ahead: usize) -> bool {
        let v = self.view;
        let (Some(run), Some(list)) = (&v.run, self.opponent) else {
            return false;
        };
        if self.level != ARCHITECT
            || self.clicks > 1
            || !near_win(&v.corp, 3)
            || run.no_access
            || run.no_steal
            || run.no_spend
            || run.temporary
            || matches!(site.id.as_str(), "hq" | "rd" | "archives")
            || self.known_access_damage(site) > 0
        {
            return false;
        }
        let memory = &self.memory.knowledge;
        let placed = self.hidden_prize_counters(site).unwrap_or_default();
        if placed == 0
            || memory
                .remote(v, site, self.opponent)
                .advanceable_alternatives
                > 0
            || v.corp
                .discard
                .iter()
                .any(|p| self.locked_counters(p) == Some(placed))
        {
            return false;
        }
        let Some(inner) = site.ice.get(..ahead) else {
            return false;
        };
        if inner.iter().any(|p| !p.rezzed) {
            return false;
        }
        let mut wallet = self.encounter_wallet(site);
        wallet.grip = grip;
        let Some(after) = self.finish_inner(site, inner, wallet) else {
            return false;
        };
        let budget = Budget::new(self, site, list, false);
        let mut benefit = 0.;
        for &id in list
            .keys()
            .filter(|id| id.card().kind == Kind::Agenda && !id.card().has_subtype("public"))
        {
            let n = budget.remaining(id) as f64;
            if n == 0. {
                continue;
            }
            let points = i64::from(id.card().points.unwrap_or_default());
            let score = if near_win(&v.corp, points) {
                budget.ready(
                    id,
                    self.estimated_requirement(id, budget.discount) - placed,
                    v.corp.credits,
                )
            } else {
                0.
            };
            let Some((due, steal_points)) = self.steal_terms(site, id) else {
                continue;
            };
            if due.cards + self.contest_retaliation(id, steal_points) > after.grip {
                benefit -= n * (1. - score);
            } else if due.credits <= after.credits && due.clicks <= after.clicks {
                benefit += n * score;
            }
        }
        benefit > 0.
    }

    /// Mandatory hits after a nonwinning theft, including other copies
    /// already in the Corp's score area.
    fn contest_retaliation(&self, id: PrintId, points: i64) -> i64 {
        if near_win(&self.view.runner, points) {
            return 0;
        }
        let c = &self.view.corp;
        let copies = c.scored.iter().filter(|p| p.id == Some(id)).count();
        (crate::tolls::retaliation(Some(id), copies)
            + crate::tolls::retaliation(c.active_identity, 0)) as i64
    }

    pub(super) fn remote_forecast(&self, site: &Server) -> Option<std::rc::Rc<Forecast>> {
        self.remote_forecast_at(site, self.credits)
    }

    pub(super) fn remote_forecast_at(
        &self,
        site: &Server,
        runner_credits: i64,
    ) -> Option<std::rc::Rc<Forecast>> {
        self.remote_budget(site, runner_credits, self.view.corp.credits)
    }

    fn remote_budget(
        &self,
        site: &Server,
        runner_credits: i64,
        bank: i64,
    ) -> Option<std::rc::Rc<Forecast>> {
        if site.root_slots().is_empty() || self.opponent.is_none() {
            return None;
        }
        let price = || {
            self.price_remote(site, runner_credits, bank)
                .map(std::rc::Rc::new)
        };
        let Some(slot) = self.view.servers.iter().position(|s| std::ptr::eq(s, site)) else {
            return price();
        };
        self.estimates
            .runner_prices
            .remote
            .get_or_price((slot, runner_credits, bank), price)
    }

    fn price_remote(&self, site: &Server, runner_credits: i64, bank: i64) -> Option<Forecast> {
        let memory = &self.memory.knowledge;
        let placed = self.hidden_prize_counters(site)?;
        let list = self.opponent?;
        let blind = || site.root_slots().iter().filter(|p| self.unknown_prize(p));
        let fresh = blind().any(|p| {
            memory
                .first_seen(&p.uid)
                .is_none_or(|turn| turn == self.view.turn)
        });
        let budget = Budget::new(self, site, list, false);
        // Infer what was installed from the actual bank. A hypothetical
        // rez or drain can change the deadline, never the original read.
        let balance = self.view.corp.credits;
        let past = (!fresh && placed == 0)
            .then(|| blind().filter_map(|p| memory.past_balance(&p.uid)).min())
            .flatten()
            .filter(|&old| old < balance);
        let mut total = 0;
        let mut staged = 0.;
        let mut ready_then = 0.;
        let mut candidates = Vec::new();
        for &id in list.keys() {
            let card = id.card();
            if card.kind != Kind::Agenda || card.has_subtype("public") {
                continue;
            }
            let n = budget.remaining(id);
            if n == 0 {
                continue;
            }
            total += n;
            let need = self.estimated_requirement(id, budget.discount) - placed;
            let before = n as f64 * budget.ready(id, need, balance);
            staged += before;
            if let Some(old) = past {
                ready_then += n as f64 * budget.ready(id, need, old);
            }
            let after = if balance == bank {
                before
            } else {
                n as f64 * budget.ready(id, need, bank)
            };
            if after > 0. {
                candidates.push((id, before, after));
            }
        }
        if total == 0 {
            return None;
        }
        let read = memory.remote(self.view, site, self.opponent);
        let mut prior = if budget.alternatives == 0 {
            1.
        } else {
            read.estimate
        };
        // An exposed install argues against an agenda only when the
        // Corp could have protected it. A fresh protected card keeps
        // half of the remaining pool's natural agenda probability.
        if placed == 0 && fresh {
            let protected = !site.ice.is_empty();
            let can_protect = || {
                self.view.servers.iter().any(|s| {
                    !matches!(s.id.as_str(), "hq" | "rd" | "archives") && !s.ice.is_empty()
                }) || list
                    .keys()
                    .any(|&id| id.card().kind == Kind::Ice && memory.copies(Some(list), id) > 0)
            };
            if protected || !can_protect() {
                prior = prior.max(0.5 * total as f64 / (total + budget.alternatives) as f64);
            }
        }
        // Even with an identified upgrade beside it, an advanced card
        // competes with the remaining advanceable assets and upgrades.
        if placed > 0 {
            prior = prior.min(total as f64 / (total + read.advanceable_alternatives) as f64);
        }
        let recovered = past.filter(|_| ready_then < staged);
        if !site.ice.is_empty()
            && let Some(old) = recovered
        {
            // The observation carries the original read. Only the
            // newly fundable share gets repriced after setup.
            let new = memory
                .remote_estimate(self.view, site, self.opponent, Some(old), runner_credits)
                .estimate;
            prior += (new - prior).max(0.) * (staged - ready_then) / staged;
        }
        let (agenda, mass) = if !site.ice.is_empty() && prior > 0. && (fresh || recovered.is_some())
        {
            // Favor the share that was already timely when the install
            // was observed. Leave room for a bluff or a slower agenda.
            let mass = 0.25 + 1.5 * staged / total as f64;
            let updated = prior * mass / (1. - prior + prior * mass);
            (
                if placed > 0 {
                    updated.min(prior)
                } else {
                    updated
                },
                Some(mass),
            )
        } else {
            (prior, None)
        };
        let mut window = ScoreWindow::default();
        let mut prices = Vec::new();
        for (id, before, after) in candidates {
            let weighted = mass.map_or(after, |m| (0.25 * after + 1.5 * before.min(after)) / m);
            let chance = weighted * agenda / total as f64;
            let points = i64::from(id.card().points.unwrap_or_default());
            window.ready += chance;
            window.points += chance * points as f64;
            if near_win(&self.view.corp, points) {
                window.wins += chance;
            }
            if let Some((due, steal_points)) = self.steal_terms(site, id) {
                prices.push(Candidate {
                    id,
                    chance,
                    points,
                    steal_points,
                    credits: due.credits,
                    clicks: due.clicks,
                    damage: due.cards,
                });
            }
        }
        // Search longer setup lines for a strong read or a significant
        // expected score on the Corp's next turn.
        let urgent = window.points >= 0.6 || read.estimate >= if placed > 0 { 0.75 } else { 0.9 };
        let mut tolls = Vec::new();
        if blind().count() > 1 {
            let mut upgrades = 0.;
            let cards = list.values().map(|&n| usize::from(n)).sum::<usize>();
            let away = cards.saturating_sub(self.view.corp.deck.max(0) as usize);
            let prior = (away.max(1) as f64 / cards.max(1) as f64).min(1.);
            for &id in list.keys().filter(|id| id.card().kind == Kind::Upgrade) {
                let left = budget.remaining(id);
                // An upgrade seen and subsequently lost from view is
                // more plausible here than an untouched draw. A shuffle
                // or indirect sighting could still put it back in R&D.
                // Shrink the evidence halfway toward the unseen prior.
                let located = usize::from(list[&id]).saturating_sub(left);
                let seen = usize::from(memory.seen_copies(id))
                    .saturating_sub(located)
                    .min(left);
                let n = left as f64 * prior + seen as f64 * (1. - prior) * 0.5;
                upgrades += n;
                if n > 0.
                    && let Some((credits, clicks)) = crate::tolls::approach_toll(id)
                {
                    tolls.push(HiddenToll {
                        share: n,
                        rez: i64::from(id.card().cost.unwrap_or_default()),
                        credits,
                        clicks,
                    });
                }
            }
            for toll in &mut tolls {
                toll.share /= upgrades;
            }
        }
        Some(Forecast {
            tolls,
            agenda,
            urgent,
            window,
            prices,
        })
    }

    /// A Corp that can withdraw a prize also has the option to leave
    /// it. Count only the winning reply forced out of reach on either
    /// branch. The return loses placed advances but guarantees the
    /// Corp's next draw, so allow a fresh install and fast score.
    pub(super) fn displaced_score(
        &self,
        site: &Server,
        after: &Approach,
        funds: access::Funding,
    ) -> i64 {
        let Some(face) = site.root_contents().find(|p| !p.rezzed) else {
            return 0;
        };
        let bank = after.corp_credits;
        let rebuild = self
            .opponent
            .map(|list| Budget::new(self, site, list, true));
        let denied = |id: PrintId| {
            if !near_win(
                &self.view.corp,
                i64::from(id.card().points.unwrap_or_default()),
            ) {
                return 0.;
            }
            let Some(price) = self.quote_agenda(
                site,
                prize::Agenda::installed(id, face),
                prizes::SiteTax::active(site),
                false,
            ) else {
                return 0.;
            };
            let points = price.points;
            let due = price.total();
            if due.credits > funds.cash + funds.temporary
                || due.clicks > after.clicks
                || due.cards + self.contest_retaliation(id, points) > funds.cards
            {
                return 0.;
            }
            if self.blocks_same_turn_score(&id) {
                return 1.;
            }
            let q = match &rebuild {
                Some(b) => b.ready(id, self.estimated_requirement(id, b.discount), bank),
                None => f64::from(self.estimated_requirement(id, 0) <= 2),
            };
            1. - q
        };
        let wins = if let Some(id) = face
            .print()
            .or_else(|| self.memory.knowledge.known_root(&face.uid))
        {
            let w = race::Wallet {
                corp: bank,
                ..self.balances()
            };
            if self.score_time(site, face, id, w) != Some(1) {
                return 0;
            }
            denied(id)
        } else if self.opponent.is_none() && self.unknown_prize(face) {
            // With no list, don't assume a particular agenda or its
            // cost. Contest a possible win even without removal money.
            if face.counters.advancement > 0 && self.corp_match_point() {
                self.memory.knowledge.remote(self.view, site, None).estimate
            } else {
                0.
            }
        } else if self.unknown_prize(face) {
            self.remote_budget(site, self.credits, bank)
                .map_or(0., |f| f.candidates().map(|(id, q)| q * denied(id)).sum())
        } else {
            0.
        };
        (100. * urgency(0., wins)).round() as i64
    }

    /// Inspect the winning share separately from the point-weighted bid.
    #[cfg(test)]
    pub(super) fn denied_wins(
        &self,
        site: &Server,
        attack: Attack<'_>,
        forecast: &Forecast,
    ) -> Option<f64> {
        if forecast.window.wins == 0. {
            return Some(0.);
        }
        let prevented = |path: &Approach| forecast.prevented(self.view, path).1;
        if site.ice.iter().any(|p| !p.rezzed) {
            return self
                .breach_forecast(site, attack, 8, prevented)
                .map(|(_, value)| value);
        }
        self.approach_cost(
            &site.id,
            site.ice.iter(),
            attack.budget,
            attack.grip,
            attack.tax,
            Some(attack.entry),
        )
        .map(|path| prevented(&path))
    }

    /// Return the bid and whether it includes hidden ice replies.
    pub(super) fn contest_bid(
        &self,
        site: &Server,
        attack: Attack<'_>,
        after: &Approach,
        forecast: &Forecast,
    ) -> (i64, Option<f64>) {
        let prices = &forecast.prices;
        if prices.is_empty() {
            return (0, None);
        }
        let offer = |path: &Approach| {
            let (points, wins) = forecast.prevented(self.view, path);
            // Losing the approach also loses the ordinary access reward,
            // just as when the outside ice stops the run.
            urgency(points, wins)
                - 0.01 * forecast.stopped(path, (0, 0)) * attack.value.max(700) as f64
        };
        let points = prices
            .iter()
            .map(|p| p.chance * p.points as f64)
            .sum::<f64>();
        if points < 0.35 || site.ice.iter().all(|p| p.rezzed) {
            return ((100. * offer(after)).round() as i64, None);
        }
        let Some((breach, bid)) = self.breach_forecast(site, attack, 8, offer) else {
            return ((100. * offer(after)).round() as i64, None);
        };
        // Replace only the anonymous part of risk. The cost of a known
        // layer and the cost of probing each unknown guard remain.
        let adjusted = after.anonymous
            + (100. * bid - 0.66 * (1. - breach) * attack.value.max(700) as f64).round() as i64;
        (adjusted, Some(breach))
    }

    /// The same unseen ice constrains both rushes at an installed card
    /// and decisive accesses on a central. Price each reachable path with
    /// the credits, clicks and grip left after crossing its layers.
    pub(super) fn breach_forecast(
        &self,
        site: &Server,
        attack: Attack<'_>,
        limit: usize,
        offer: impl Fn(&Approach) -> f64,
    ) -> Option<(f64, f64)> {
        self.quote_paths(site, attack, limit, None, offer)
            .map(|(chance, value, _)| (chance, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    fn face(name: &str) -> Seen {
        Seen {
            id: Some(id(name).unwrap()),
            uid: name.into(),
            ..Default::default()
        }
    }

    fn quote(v: &Observation, list: &List) -> i64 {
        let mut memory = Memory::default();
        memory.knowledge.observe(v, ARCHITECT, true);
        Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(list),
                ..Default::default()
            },
        )
        .run("remote1", 0)
    }

    // tests/ai/remoteRead.test.ts — the last balance on a Runner turn
    // matters, even after the same installation survives another turn.
    #[test]
    fn underfunded_turns_do_not_rule_out_an_agenda_when_the_corp_recovers() {
        let list = List::from([
            (id("project_vitruvius").unwrap(), 2),
            (id("priority_requisition").unwrap(), 2),
            (id("sansan_city_grid").unwrap(), 2),
            (id("ice_wall").unwrap(), 1),
        ]);
        let read = |saved, bank| {
            let mut t = crate::tests::pilot::Pilot::open(serde_json::json!({
                "side":"runner","clicks":4,
                "corp":{"identity":"haas_bioroid_engineering_the_future","credits":3,"deck":vec!["hedge_fund";8]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
                "servers":[{"id":"remote1","root":[{"id":"project_vitruvius","rezzed":false}],"ice":[{"id":"ice_wall","rezzed":false}]}]
            }));
            let site = t.game.server("remote1").unwrap();
            assert_eq!(site.root[0].id.name(), "project_vitruvius");
            assert_eq!(site.ice[0].id.name(), "ice_wall");
            t.game.phase = trace7_rules::Phase::Action;
            let mut v = t.observe();
            let mut memory = Memory::default();
            for (turn, credits) in [(1, 5), (1, saved), (2, 1), (3, bank)] {
                v.turn = turn;
                v.corp.credits = credits;
                memory.knowledge.observe(&v, ARCHITECT, true);
            }
            let seat = Seat::new(
                &v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            );
            let window = seat.remote_forecast(seat.server("remote1")).unwrap();
            assert_eq!(
                window.window.ready,
                window.prices.iter().map(|p| p.chance).sum::<f64>()
            );
            (window.agenda, window.window.ready)
        };
        let broke = read(1, 3);
        let passed = read(4, 3);
        assert!(broke.0 > passed.0);
        assert!(broke.1 > passed.1);
        assert_eq!(read(1, 2).1, 0.);
    }

    #[test]
    fn risk_the_ambush_for_a_likely_deciding_steal_only() {
        // tests/ai/routeHorizon.test.ts
        let mut v = position(Runner, "action");
        // The Corp survives the mandatory draw before advancing.
        v.corp.deck = 8;
        v.corp.points = v.corp.goal - 2;
        v.corp.credits = 5;
        v.runner.limit = 5;
        v.runner.deck = 12;
        v.runner.credits = 4;
        v.runner.clicks = 1;
        v.hand.resize_with(3, || face("surfer"));
        let mut card = Seen {
            uid: "installed".into(),
            ..Default::default()
        };
        card.counters.advancement = 2;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![card],
            ..Default::default()
        });
        let list = List::from([
            (id("project_atlas").unwrap(), 3),
            (id("project_junebug").unwrap(), 1),
        ]);
        v.offers = vec![
            Offer {
                kind: OfferKind::Credit,
                click_cost: 1,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Draw,
                click_cost: 1,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Run,
                server: Some("remote1".into()),
                click_cost: 1,
                ..Default::default()
            },
        ];
        let attacks = |v: &Observation| {
            let context = Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            };
            let choice = crate::decide(v, &Memory::default(), context).unwrap();
            v.offers[choice.index].server.as_deref() == Some("remote1")
        };
        v.runner.points = v.runner.goal - 2;
        assert!(attacks(&v));
        v.runner.points -= 1;
        assert!(!attacks(&v));
        v.hand.push(face("surfer"));
        assert!(attacks(&v));
    }

    #[test]
    fn growing_multiaccess_values_cheap_passage_until_the_deck_is_covered() {
        let mut v = position(Runner, "action");
        v.runner.clicks = 3;
        v.corp.deck = 5;
        let source = face("conduit");
        let print = source.id;
        v.rig.push(source);
        let site = Server {
            id: "rd".into(),
            ..Default::default()
        };
        let route = Offer {
            kind: OfferKind::Ability,
            id: print,
            ability_id: Some(
                definition(print.unwrap())
                    .unwrap()
                    .run_abilities()
                    .next()
                    .unwrap()
                    .0
                    .id,
            ),
            ..Default::default()
        };
        let plan = runs::run_plan(&route).unwrap();
        let quote = |v: &Observation, passage: i64| {
            let memory = Memory::default();
            Seat::new(
                v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .route_access_value(&site, Some(plan), print, passage, 390, false)
        };
        assert_eq!(quote(&v, 0), 770);
        assert_eq!(quote(&v, 3), 470);
        v.rig[0].counters.virus = 1;
        v.central_runs.push("rd".into());
        assert_eq!(quote(&v, 0), 720);
        assert_eq!(quote(&v, 5), 520);
        v.corp.deck = 1;
        assert_eq!(quote(&v, 0), 420);
    }

    #[test]
    fn a_hidden_guard_only_blocks_a_decisive_breach_when_the_corp_can_afford_it() {
        let mut v = position(Runner, "action");
        v.runner.clicks = 1;
        v.runner.points = 6;
        v.corp.deck = 1;
        v.hand.resize_with(4, Seen::default);
        v.servers.push(Server {
            id: "rd".into(),
            ice: vec![Seen {
                uid: "guard".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let list = List::from([
            (id("offworld_office").unwrap(), 1),
            (id("palisade").unwrap(), 1),
        ]);
        let quote = |v: &Observation| {
            let memory = Memory::default();
            let seat = Seat::new(
                v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            );
            let site = &v.servers[0];
            let attack = Attack {
                value: 390,
                budget: v.runner.credits,
                grip: 4,
                tax: 0,
                entry: routes::Entry {
                    event: None,
                    clicks: 0,
                    cash: v.runner.credits,
                    setup: preparation::Step::default(),
                    pending_install: false,
                },
            };
            seat.breach_forecast(site, attack, 6, |path| {
                seat.closing_pressure(
                    site,
                    Access::None,
                    None,
                    path,
                    closing::Receipts {
                        bank: v.runner.credits,
                        ..Default::default()
                    },
                )
            })
            .unwrap()
        };
        v.corp.credits = 0;
        assert!(quote(&v).1 > 0.);
        v.corp.credits = 8;
        assert_eq!(quote(&v), (0., 0.));
        v.rig.push(face("cleaver"));
        v.runner.credits = 5;
        assert!(quote(&v).1 > 0.);
    }

    #[test]
    fn a_known_asset_is_not_a_payout_when_its_trash_would_spend_the_reserve() {
        let mut v = position(Runner, "action");
        v.runner.clicks = 3;
        v.corp.credits = 12;
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![face("regolith_mining_license")],
            ..Default::default()
        });
        let list = List::from([(id("regolith_mining_license").unwrap(), 1)]);
        v.runner.credits = 4;
        assert!(quote(&v, &list) <= 0);
        v.corp.bad_pub = 3;
        assert!(quote(&v, &list) > 0);
        v.corp.bad_pub = 0;
        v.runner.credits = 9;
        assert!(quote(&v, &list) > 0);
    }

    #[test]
    fn a_possible_approach_payment_can_expire_after_one_more_draw() {
        let mut v = position(Runner, "action");
        v.corp.deck = 8;
        v.corp.credits = 9;
        v.runner.credits = 2;
        v.runner.clicks = 3;
        v.hand.resize_with(4, Seen::default);
        v.servers.push(Server {
            id: "remote1".into(),
            root: ["staged", "support"]
                .map(|uid| Seen {
                    uid: uid.into(),
                    ..Default::default()
                })
                .into(),
            ..Default::default()
        });
        v.servers[0].root[0].counters.advancement = 1;
        let list = List::from([
            (id("manegarm_skunkworks").unwrap(), 1),
            (id("offworld_office").unwrap(), 3),
        ]);
        let on_time = quote(&v, &list);
        v.runner.clicks = 2;
        let late = quote(&v, &list);
        assert!(on_time > late + 100, "{on_time} vs {late}");
        v.runner.credits = 5;
        assert!(quote(&v, &list) > late + 100);
    }

    #[test]
    fn a_hidden_barrier_blocks_the_scoring_window_until_the_runner_can_pay_for_the_break() {
        let mut v = position(Runner, "action");
        // The Corp survives the mandatory draw before advancing.
        v.corp.deck = 8;
        v.runner.clicks = 3;
        v.corp.credits = 5;
        v.corp.points = 5;
        v.hand.resize_with(4, Seen::default);
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen {
                uid: "remote card".into(),
                ..Default::default()
            }],
            ice: vec![Seen {
                uid: "unknown guard".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let list = List::from([
            (id("palisade").unwrap(), 2),
            (id("offworld_office").unwrap(), 1),
        ]);
        v.servers[0].root[0].counters.advancement = 1;
        v.rig.push(face("cleaver"));
        v.runner.credits = 0;
        let unfunded = quote(&v, &list);
        v.runner.credits = 8;
        let funded = quote(&v, &list);
        assert!(funded > unfunded + 100);
        v.rig.clear();
        assert!(quote(&v, &list) < funded - 100);
    }
}
