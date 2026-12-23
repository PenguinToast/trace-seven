//! Work backwards from points the Runner has actually seen. Reserve the
//! steal costs and the approach costs in the same budget. Only the first
//! legal click is committed. Reassess the position at every new menu.
use super::*;
use economy::Income;
mod sequence;

#[derive(Clone, Copy, Default)]
pub(super) struct Spend {
    pub credits: i64,
    pub clicks: i64,
    pub cards: i64,
}

#[derive(Clone, Copy, Default)]
struct Prize {
    points: i64,
    spend: Spend,
}

struct Run<'a> {
    action: usize,
    server: &'a Server,
    prize: Prize,
}

impl Seat<'_> {
    /// Compare the offered credit click with other immediate moves. Project
    /// at most two basic credits and a plain run event already in the grip.
    /// Re-evaluate the actual offer and board on every following click.
    pub(super) fn fund_remote(&self) -> i64 {
        use trace7_rules::cards::Target;
        if self.level == APPRENTICE
            || self.clicks < 2
            || self.view.phase != "action"
            || self.view.run.is_some()
        {
            return 0;
        }
        let mut best = 0;
        for id in self.hand.iter().filter_map(|p| p.id) {
            let card = id.card();
            if card.kind != Kind::Event || card.has_subtype("priority") {
                continue;
            }
            let fee = i64::from(card.cost.unwrap_or_default());
            let setup = fee - self.credits;
            let clicks = 1 + i64::from(card.has_subtype("double"));
            if !(1..=1 + i64::from(self.level == ARCHITECT)).contains(&setup)
                || self.clicks < setup + clicks
            {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            let [Effect::StartRun(run)] = d.play else {
                continue;
            };
            if !d.requires.is_empty()
                || (run.gain_after == 0 && run.credits == 0 && run.rez_tax == 0)
            {
                continue;
            }
            for site in &self.view.servers {
                if matches!(site.id.as_str(), "hq" | "rd" | "archives")
                    || !site.root.iter().any(|p| {
                        agenda(p)
                            || p.print().is_none()
                                && self.memory.knowledge.known_root(&p.uid).is_none()
                    })
                    || !self.view.offers.iter().any(|o| {
                        o.kind == "run"
                            && o.server.as_deref() == Some(site.id.as_str())
                            && !o.early_answer
                    })
                {
                    continue;
                }
                match run.target {
                    Target::Any | Target::Remote => (),
                    Target::Protected if !site.ice.is_empty() => (),
                    Target::WithUnrezzedIce if site.ice.iter().any(|p| !p.rezzed) => (),
                    _ => continue,
                }
                let line = self.route(
                    &site.id,
                    Some(id),
                    fee,
                    clicks,
                    Some(run),
                    Launch::AfterCredits(setup),
                );
                // The TS planner charges 0.95 for setup and 1 for an extra
                // basic click. Route priorities are in tenths of a point.
                best = best.max(line - 10 * setup);
            }
        }
        best
    }

    pub(super) fn future_steal(&self, site: &Server, id: PrintId) -> Option<(i64, i64, i64)> {
        let p = self.steal_cost(site, Some(id));
        (p.points > 0).then_some((p.spend.credits, p.spend.clicks, p.spend.cards))
    }

    fn prize(&self, site: &Server) -> Prize {
        self.steal_cost(site, None)
    }

    /// The approach quote and the eventual payment share the same bank.
    /// Reserve a known steal before preferring expiring run credits.
    pub(crate) fn pay_approach_toll(
        &self,
        site: &Server,
        price: i64,
        spend: i64,
        clicks: i64,
        cash: i64,
        hosted: i64,
    ) -> bool {
        if spend == 0 || clicks < spend {
            return true;
        }
        let available = cash + hosted;
        if available < price {
            return false;
        }
        if self.opponent.is_none() {
            return hosted >= price || cash > 8;
        }
        let steal = self.prize(site).spend;
        if available >= steal.credits && available - price < steal.credits {
            return false;
        }
        (0..spend).contains(&(clicks - steal.clicks)) || hosted >= 3 || cash > 8
    }

    /// The same visible taxes apply to a real steal and to the question
    /// "could this breach score any of the remaining agendas?".
    fn steal_cost(&self, site: &Server, candidate: Option<PrintId>) -> Prize {
        let mut prize = Prize::default();
        let mut count = 0;
        let mut tax = Spend::default();
        let mut per_advancement = 0;
        let mut copy = false;
        for m in site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            match *m {
                Modifier::StealCreditsHere(n) => tax.credits += i64::from(n),
                Modifier::StealClicksHere(n) => tax.clicks += i64::from(n),
                Modifier::StealNetHere(n) | Modifier::StealGripHere(n) => tax.cards += i64::from(n),
                Modifier::StealRequiresCopy => copy = true,
                _ => (),
            }
        }
        for m in self
            .view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed)
            .chain(&self.view.corp.scored)
            .chain(self.rig())
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .flat_map(|d| d.modifiers)
        {
            match *m {
                Modifier::StealTax(n) => tax.credits += i64::from(n),
                Modifier::StealTaxPerAdvancement(n) => per_advancement += i64::from(n),
                _ => (),
            }
        }
        let mut add = |id: PrintId, advancement: i64, active: bool| {
            let card = id.card();
            if card.kind != Kind::Agenda
                || (copy && !self.view.runner.scored.iter().any(|p| p.id == Some(id)))
            {
                return;
            }
            let Some(d) = definition(id) else {
                return;
            };
            // The hypothetical rig must stay intact through the second
            // run. A sacrifice or shuffle needs an explicit choice first.
            if active && (d.steal_trash.is_some() || d.steal_shuffle.is_some()) {
                return;
            }
            count += 1;
            prize.points += i64::from(card.points.unwrap_or(0));
            prize.spend.credits += tax.credits + advancement * per_advancement;
            prize.spend.clicks += tax.clicks;
            prize.spend.cards += tax.cards;
            if active {
                prize.spend.credits += i64::from(d.steal_fee);
                prize.spend.clicks += i64::from(d.steal_clicks);
                prize.spend.cards += i64::from(d.steal_net);
                // Access damage precedes paying the steal costs. It still
                // consumes grip when the Runner pays the fee in credits.
                for hint in d.ai {
                    if let Hint::AccessDamage {
                        base,
                        per_advance,
                        cost,
                        ..
                    } = *hint
                        && i64::from(cost) <= self.view.corp.credits
                        && site.id != "archives"
                    {
                        prize.spend.cards += i64::from(base) + i64::from(per_advance) * advancement;
                    }
                }
            }
        };
        if let Some(print) = candidate {
            add(print, 0, true);
            prize.spend.credits = prize.spend.credits.max(0);
            return prize;
        }
        let k = &self.memory.knowledge;
        for p in &site.root {
            if let Some(id) = p.print().or_else(|| k.known_root(&p.uid)) {
                add(id, p.counters.advancement, !p.suppressed);
            }
        }
        match site.id.as_str() {
            "archives" => {
                for p in &self.view.corp.discard {
                    if let Some(id) = p.id {
                        add(id, 0, true);
                    }
                }
            }
            "rd" if self.view.corp.deck > 0 => {
                if let Some(id) = k.top() {
                    add(id, 0, true);
                }
            }
            "hq" if self.view.corp.hand_size == 1 => {
                if let Some(id) = k.known_hq().next() {
                    add(id, 0, true);
                }
            }
            _ => (),
        }
        if count == 0 {
            return prize;
        }
        // The remaining costs are per agenda. Never budget the same
        // credit for two steals when an Archives breach has several.
        prize.spend.credits = prize.spend.credits.max(0);
        prize
    }

    /// Once setup is out of the way, a fresh top card is more urgent
    /// than a random HQ access: the Corp draws it on the next turn.
    pub(super) fn fresh_central(
        &self,
        site: &Server,
        access: Access,
        after: &Approach,
        via: Option<PrintId>,
        investment: i64,
    ) -> i64 {
        let Some(list) = self.opponent else { return 0 };
        let server = site.id.as_str();
        let knowledge = &self.memory.knowledge;
        if !matches!(server, "rd" | "hq")
            || access == Access::Bottom
            || self
                .memory
                .runs
                .repeated(self.view, server, self.level, true, false)
        {
            return 0;
        }
        let rd = server == "rd";
        let cards = self.access_width(rd, access, via);
        let width = cards.min(if rd {
            self.view.corp.deck
        } else {
            self.view.corp.hand_size as i64
        });
        if width <= 0 {
            return 0;
        }
        // HQ samples without replacement. R&D goes through a known
        // prefix in order. Only the fresh share buys urgency.
        let size = if rd {
            width as usize
        } else {
            self.view.corp.hand_size
        };
        let mut misses = 0;
        for id in knowledge
            .known_hq()
            .filter(|_| !rd)
            .chain(knowledge.prefix().filter(|_| rd))
            .take(size)
        {
            if id.card().kind == Kind::Agenda {
                return 0;
            }
            misses += 1;
        }
        let stale = misses as f64 / size as f64;
        let all_miss = if rd {
            f64::from(misses == size)
        } else {
            (0..width as usize)
                .map(|i| misses.saturating_sub(i) as f64 / (size - i) as f64)
                .product::<f64>()
        };
        let discount = -(220. * all_miss + 145. * cards.min(4) as f64 * stale).round() as i64;
        if self.view.servers.iter().any(|other| {
            !matches!(other.id.as_str(), "rd" | "hq" | "archives")
                && other
                    .root
                    .iter()
                    .any(|p| p.print().is_none() && knowledge.known_root(&p.uid).is_none())
        }) {
            return discount;
        }
        if width == 1
            && self.view.offers.iter().any(|a| {
                a.kind == "play"
                    && self.credits - cost(a) >= 3
                    && !a.play_warning
                    && rules(a).is_some_and(|d| {
                        if rd {
                            d.ai.iter().any(|h| {
                                matches!(
                                    h,
                                    Hint::Setup(trace7_rules::cards::ai::Setup::GrowingAccess)
                                )
                            })
                        } else {
                            d.modifiers
                                .iter()
                                .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
                        }
                    })
            })
        {
            return discount;
        }
        let urgency = if rd {
            0.5 + 1.5 / self.clicks.max(1) as f64
        } else {
            0.45
        };
        let invest = investment + (self.clicks - after.clicks - 1).max(0);
        let bonus = urgency - invest as f64 / width as f64;
        if bonus <= 0.0 {
            return discount;
        }
        // This premium never promotes a hypothetical agenda to a known
        // prize. Require at least one affordable steal in the public list.
        if !list.keys().any(|&id| {
            if id.card().kind != Kind::Agenda || knowledge.possible(self.opponent, id.name()) == 0 {
                return false;
            }
            let prize = self.steal_cost(site, Some(id));
            prize.points > 0
                && prize.spend.credits <= after.credits
                && prize.spend.cards <= after.grip
                && prize.spend.clicks <= after.clicks.max(0)
        }) {
            return discount;
        }
        let blocked = if via.is_none()
            && site
                .ice
                .iter()
                .any(|ice| !ice.rezzed && ice.print().is_none())
        {
            self.uncovered_share(self.view.corp.credits, None, None)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        discount + (bonus * (1. - all_miss) * (1.0 - blocked * blocked) * 100.).round() as i64
    }

    /// Use the same public fees and permanent rig as a known winning
    /// route, reserving any steal cost later for each possible prize.
    pub(super) fn repeat_cost(&self, server: &Server, action: usize) -> Option<Spend> {
        self.route_cost(
            &Run {
                server,
                action,
                prize: Prize::default(),
            },
            None,
            true,
        )
    }

    /// If the credit line fails, price allowing an entire pure-damage
    /// layer to fire on the last visit. Earlier plans must keep enough
    /// cards to do so. A layer with a stop or trash effect isn't optional.
    pub(super) fn absorbable<'a>(
        &'a self,
        server: &'a Server,
    ) -> impl Iterator<Item = (i64, i64)> + 'a {
        server.ice.iter().filter_map(|ice| {
            if !ice.subs.iter().all(|row| {
                row.effect.damage.is_some()
                    && row.effect.end.is_none()
                    && !row.effect.no_steal
                    && !row.effect.core
                    && !row.effect.credit
                    && !row.effect.trash
                    && !row.effect.tag
            }) {
                return None;
            }
            let cash = self.cross_layer(ice, None, true)?.credits;
            let damage = self.unbroken_damage(ice);
            (cash > 0 && damage > 0).then_some((cash, damage))
        })
    }

    fn route_cost(&self, run: &Run<'_>, breaker: Option<&Seen>, combined: bool) -> Option<Spend> {
        // Unpriced defenses are left to ordinary risk scoring or to the
        // sequence planner, which must cover both Corp replies.
        if self.view.corp.credits > 0 && run.server.ice.iter().any(|p| !p.rezzed) {
            return None;
        }
        let offer = &self.view.offers[run.action];
        let mut spend = run.prize.spend;
        spend.clicks += offer.click_cost.max(1);
        for ice in run.server.ice.iter().filter(|p| p.rezzed) {
            let pass = self.cross_layer(ice, breaker, combined || run.server.ice.len() > 1)?;
            spend.credits += pass.credits;
            spend.clicks += pass.clicks;
            spend.cards += pass.cards;
        }
        for (price, clicks) in site_tolls(run.server) {
            let paid = spend.credits - run.prize.spend.credits;
            let hosted = (self.view.corp.bad_pub - paid).max(0);
            let cash = self.credits - cost(offer) - (paid - self.view.corp.bad_pub).max(0);
            if self.pay_approach_toll(
                run.server,
                price,
                clicks,
                self.clicks - spend.clicks + run.prize.spend.clicks,
                cash,
                hosted,
            ) {
                spend.credits += price;
            } else {
                spend.clicks += clicks;
            }
        }
        spend.credits = cost(offer) + (spend.credits - self.view.corp.bad_pub).max(0);
        Some(spend)
    }

    fn cross_layer(&self, ice: &Seen, breaker: Option<&Seen>, repeatable: bool) -> Option<Spend> {
        let mut spend = Spend::default();
        if ice.subs.iter().all(|row| self.threat(row) == 0) {
            return Some(Spend::default());
        }
        let price = self
            .rig()
            .chain(breaker)
            .filter(|p| {
                if !repeatable {
                    return true;
                }
                // Do not spend a single-use program or the same finite
                // supply of counters on both halves of the line.
                rules(*p).and_then(|d| d.breaker).is_some_and(|b| {
                    !b.trash_after_run
                        && b.pump.counter().is_none()
                        && matches!(
                            b.payment,
                            BreakPayment::Credits | BreakPayment::OncePerEncounter
                        )
                })
            })
            .filter_map(|tool| self.breaker_price(tool, ice))
            .min();
        if let Some(n) = price {
            spend.credits += n;
        } else if let Some(bioroid) = rules(ice)
            .and_then(|d| d.ice)
            .filter(|i| i.break_clicks > 0)
        {
            let n = ice
                .subs
                .len()
                .div_ceil(usize::from(bioroid.break_count.max(1)));
            spend.clicks += n as i64 * i64::from(bioroid.break_clicks);
        } else if ice.subs.iter().all(|row| {
            self.threat(row) == 0
                || row.effect.damage.is_some() && row.effect.end.is_none() && !row.effect.no_steal
        }) {
            spend.cards += self.unbroken_damage(ice);
        } else {
            return None;
        }
        Some(spend)
    }

    fn setup(
        &self,
        first: usize,
        spend: Spend,
        breaker: Option<(usize, &Offer)>,
    ) -> Option<(i64, usize)> {
        let v = self.view;
        let mut cash = self.credits;
        let mut grip = self.hand.len() as i64;
        let mut spare = self.clicks - spend.clicks;
        let mut initial = first;
        if let Some((index, a)) = breaker {
            cash -= cost(a);
            grip -= 1;
            spare -= a.click_cost.max(1);
            initial = index;
        }
        if spare < 0 {
            return None;
        }
        let credit = v
            .offers
            .iter()
            .position(|a| a.kind == "credit" && !a.early_answer);
        let draw = v
            .offers
            .iter()
            .position(|a| a.kind == "draw" && !a.early_answer);
        let mut best = None;
        let mut consider = |payment: Option<(usize, Income)>| {
            let (mut money, mut hand, mut left) = (cash, grip, spare);
            if let Some((_, e)) = payment {
                money += e.credits - e.cost;
                hand += e.draw.min(v.runner.deck) - 1;
                left -= e.clicks;
            }
            if left < 0 || hand < spend.cards && draw.is_none() {
                return;
            }
            let bank = (spend.credits - money).max(0);
            if bank > left || bank > 0 && credit.is_none() {
                return;
            }
            let draws = (0..=left - bank).find(|&n| hand + self.basic_cards(n) >= spend.cards);
            let Some(draws) = draws else {
                return;
            };
            let step = if let Some((index, _)) = payment {
                index
            } else if bank > 0 {
                credit.unwrap()
            } else if draws > 0 {
                draw.unwrap()
            } else {
                initial
            };
            let clicks = self.clicks - left + bank + draws;
            if best.is_none_or(|(old, _)| clicks < old) {
                best = Some((clicks, step));
            }
        };
        consider(None);
        for (index, a) in v.offers.iter().enumerate() {
            if let Some(e) = Income::from_offer(a) {
                consider(Some((index, e)));
            }
        }
        best
    }

    fn prize_runs(&self) -> Vec<Run<'_>> {
        self.view
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == "run" && !a.early_answer)
            .filter_map(|(action, a)| {
                let server = self.server(a.server.as_deref()?);
                let prize = self.prize(server);
                (prize.points > 0).then_some(Run {
                    action,
                    server,
                    prize,
                })
            })
            .collect()
    }

    pub(super) fn winning_run(&self) -> Option<usize> {
        let v = self.view;
        let need = v.runner.goal - v.runner.points;
        if need <= 0 || self.clicks == 0 {
            return None;
        }
        let runs = self.prize_runs();
        if runs.iter().map(|r| r.prize.points).sum::<i64>() < need {
            return None;
        }
        let mut best = None;
        let mut plan = |install: Option<(usize, &Offer, &Seen)>| {
            let breaker = install.map(|(_, _, p)| p);
            for (index, a) in runs.iter().enumerate() {
                let combined = a.prize.points < need;
                let Some(spend) = self.route_cost(a, breaker, combined) else {
                    continue;
                };
                let mut attempt = |cost| {
                    if let Some((clicks, first)) =
                        self.setup(a.action, cost, install.map(|(i, a, _)| (i, a)))
                        && best.is_none_or(|(old, _)| clicks < old)
                    {
                        best = Some((clicks, first));
                    }
                };
                if !combined {
                    attempt(spend);
                    continue;
                }
                for b in &runs[index + 1..] {
                    if b.prize.points >= need
                        || a.prize.points + b.prize.points < need
                        || a.server.id == b.server.id
                    {
                        continue;
                    }
                    let Some(second) = self.route_cost(b, breaker, true) else {
                        continue;
                    };
                    attempt(Spend {
                        credits: spend.credits + second.credits,
                        clicks: spend.clicks + second.clicks,
                        cards: spend.cards + second.cards,
                    });
                }
            }
        };
        plan(None);
        for (index, a) in v.offers.iter().enumerate() {
            if a.kind != "play" || a.secondary || a.play_warning || a.early_answer {
                continue;
            }
            let Some(d) = rules(a) else {
                continue;
            };
            if d.breaker.is_none() || !d.pay_extra.is_empty() {
                continue;
            }
            let Some(p) = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref()) else {
                continue;
            };
            if printed(p).is_none_or(|card| {
                self.installed(&card.id)
                    || v.runner.memory + i64::from(card.memory.unwrap_or(0)) > v.runner.max_memory
            }) {
                continue;
            }
            plan(Some((index, a, p)));
        }
        best.map(|(_, first)| first)
            .or_else(|| self.sequence(&runs, need).map(|line| line.first))
    }
}

impl Seat<'_> {
    /// If this is the last safe opportunity to clear the tags, do not
    /// spend it on a non-winning run. Price only public threats that can
    /// still be present and include the Corp's ability to bank before them.
    pub(super) fn clear_tags(&self) -> Option<usize> {
        use trace7_rules::cards::Condition;
        let tags = self.view.runner.tags;
        let know = &self.memory.knowledge;
        if tags <= 0 || !know.tag_plan(self.opponent) {
            return None;
        }
        let choices = &self.view.offers;
        let remove = choices
            .iter()
            .position(|a| a.kind == "remove-tag" && !a.early_answer);
        let alt = choices.iter().position(|a| {
            a.kind == "ability" && !a.early_answer && a.ability_mode == Some("remove-tag")
        });
        if self.clicks == 1 && tags == 1 && (alt.is_some() || remove.is_some()) {
            return alt.or(remove);
        }
        let price = remove.map_or(2, |i| cost(&choices[i]));
        let clears = tags + (tags * price - self.credits).max(0);
        if clears < self.clicks {
            return None;
        }
        let cash = self.view.corp.credits;
        let mut danger = 0;
        for &id in self.opponent?.keys() {
            let Some(d) = definition(id) else {
                continue;
            };
            if id.card().kind != Kind::Operation {
                continue;
            }
            let needs_tags = d
                .requires
                .iter()
                .any(|r| matches!(r, Condition::RunnerTagged | Condition::MinimumTags(..)))
                || d.ai
                    .iter()
                    .any(|h| matches!(h, Hint::TaggedDamage { .. } | Hint::DamagePerTag { .. }));
            if !needs_tags
                || d.requires
                    .iter()
                    .any(|r| matches!(r,Condition::MinimumTags(n,_) if tags<i64::from(*n)))
                || !know.threat(self.opponent, id.name(), false)
            {
                continue;
            }
            let fee = i64::from(id.card().cost.unwrap_or(0));
            let clicks = 1 + i64::from(d.extra_play_clicks);
            if fee + clicks > cash + 3 {
                continue;
            }
            let visible = Seen {
                id: Some(id),
                ..Default::default()
            };
            danger = danger.max(self.strike(&visible, d, tags).damage);
        }
        if danger <= self.hand.len() as i64 {
            return None;
        }
        if clears > self.clicks && self.basic_cards(self.clicks) + self.hand.len() as i64 >= danger
        {
            return choices
                .iter()
                .position(|a| a.kind == "draw" && !a.early_answer);
        }
        alt.or(remove)
            .or_else(|| choices.iter().position(|a| self.profitable_ability(a)))
            .or_else(|| {
                choices
                    .iter()
                    .position(|a| a.kind == "credit" && !a.early_answer)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn fund_a_protected_run_before_the_last_click_but_check_fresh_rd_first() {
        let mut v = position(Runner, "action");
        v.corp.deck = 6;
        v.corp.hand_size = 1;
        v.corp.credits = 5;
        v.corp.points = 2;
        v.runner.clicks = 3;
        v.runner.credits = 2;
        v.runner.limit = 5;
        let event = id("bravado").unwrap();
        v.hand.push(Seen {
            id: Some(event),
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: "credit",
            ..Default::default()
        });
        for server in ["hq", "rd", "remote1"] {
            v.servers.push(Server {
                id: server.into(),
                ..Default::default()
            });
            v.offers.push(Offer {
                kind: "run",
                server: Some(server.into()),
                click_cost: 1,
                ..Default::default()
            });
        }
        v.servers[2].root.push(Seen {
            uid: "root".into(),
            ..Default::default()
        });
        v.servers[2].ice.push(Seen {
            uid: "ice".into(),
            ..Default::default()
        });
        let pick = |v: &Observation| crate::choose(v, ARCHITECT).unwrap();
        assert_eq!(pick(&v), 2);
        v.central_runs.push("rd".into());
        v.runner.clicks = 2;
        assert_eq!(pick(&v), 0);
        v.runner.clicks = 1;
        assert_eq!(pick(&v), 1, "do not save for a run we cannot start");
        v.runner.credits += 1;
        v.offers.push(Offer {
            kind: "play",
            id: Some(event),
            run_targets: vec!["remote1".into()],
            credit_cost: 3,
            click_cost: 1,
            ..Default::default()
        });
        assert_eq!(pick(&v), 4);
    }

    #[test]
    fn contest_the_mandatory_draw_only_when_a_remaining_steal_is_payable() {
        let mut v = position(Runner, "action");
        v.runner.clicks = 1;
        v.runner.credits = 4;
        v.runner.limit = 5;
        v.runner.deck = 16;
        v.hand.resize_with(4, Seen::default);
        v.corp.deck = 22;
        v.central_runs.push("hq".into());
        v.servers.push(Server {
            id: "rd".into(),
            ..Default::default()
        });
        v.offers = vec![
            Offer {
                kind: "draw",
                ..Default::default()
            },
            Offer {
                kind: "run",
                server: Some("rd".into()),
                click_cost: 1,
                ..Default::default()
            },
        ];
        let list = List::from([(id("bellona").unwrap(), 2)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let decide = |v: &Observation| crate::decide(v, &Memory::default(), ctx).unwrap().index;
        assert_eq!(decide(&v), 0);
        v.runner.credits = 5;
        assert_eq!(decide(&v), 1);
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![Seen::default()],
            ..Default::default()
        });
        assert_eq!(decide(&v), 0);
    }

    #[test]
    fn winning_steals_spend_the_same_bank_but_regain_bad_publicity_each_run() {
        let mut v = position(Runner, "action");
        v.runner.points = 1;
        v.runner.credits = 9;
        v.runner.clicks = 3;
        v.offers.push(Offer {
            kind: "credit",
            ..Default::default()
        });
        for name in ["remote1", "remote2"] {
            v.servers.push(Server {
                id: name.into(),
                root: vec![Seen {
                    id: Some(id("bellona").unwrap()),
                    uid: name.into(),
                    ..Default::default()
                }],
                ..Default::default()
            });
            v.offers.push(Offer {
                kind: "run",
                server: Some(name.into()),
                click_cost: 1,
                ..Default::default()
            });
        }
        let memory = Memory::default();
        let plan = |v: &Observation| {
            Seat::new(
                v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .winning_run()
        };
        assert_eq!(plan(&v), Some(0));
        v.runner.clicks = 2;
        assert_eq!(plan(&v), None);
        v.runner.credits = 8;
        v.corp.bad_pub = 1;
        assert_eq!(plan(&v), Some(1));
        v.servers[1].root[0].id = None;
        assert_eq!(plan(&v), None);
    }

    #[test]
    fn drawing_before_a_winning_steal_reserves_the_entire_damage_cost() {
        let mut v = position(Runner, "action");
        v.runner.points = 4;
        v.runner.clicks = 2;
        v.runner.deck = 5;
        v.hand = (0..3).map(|_| Seen::default()).collect();
        v.servers.push(Server {
            id: "archives".into(),
            ..Default::default()
        });
        v.corp.discard.push(Seen {
            id: Some(id("obokata_protocol").unwrap()),
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: "run",
            server: Some("archives".into()),
            click_cost: 1,
            ..Default::default()
        });
        v.offers.push(Offer {
            kind: "draw",
            ..Default::default()
        });
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            ..Default::default()
        };
        assert_eq!(crate::decide(&v, &Memory::default(), ctx).unwrap().index, 1);
        v.hand.push(Seen::default());
        assert_eq!(crate::decide(&v, &Memory::default(), ctx).unwrap().index, 0);
    }
}
