//! Compare two uses of the same resources against a scoring deadline.
//! Turn zero is the rest of this Runner turn. Corp turn n precedes Runner
//! turn n. Unknown cards are never drawn from the underlying game state.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wallet {
    pub corp: i64,
    pub cash: i64,
    pub clicks: i64,
    pub grip: i64,
    pub tags: i64,
}

#[derive(Debug)]
pub(crate) struct Timing {
    pub score: Option<usize>,
    pub contest: Option<usize>,
}
impl Timing {
    pub fn ahead(&self) -> bool {
        self.score
            .is_some_and(|s| self.contest.is_none_or(|r| s <= r))
    }
}

impl Seat<'_> {
    pub(crate) fn balances(&self) -> Wallet {
        let r = &self.view.runner;
        Wallet {
            corp: self.view.corp.credits,
            cash: r.credits,
            clicks: r.clicks,
            grip: r.hand_size as i64,
            tags: r.tags,
        }
    }

    /// Include a public payout only once. The best split can collect a
    /// finite payout first and use the repeatable ability on spare clicks.
    pub(crate) fn rebuild_cash(&self, initial: i64, clicks: i64, turns: usize) -> i64 {
        let spare = clicks.clamp(0, 16);
        let mut gain = self.contest_bank(spare) - self.view.runner.credits;
        if turns > 0 && !self.view.active.is_corp() {
            for p in self.rig().filter(|p| !p.suppressed) {
                if let Some(id) = p.id {
                    gain += turns as i64
                        * crate::income::rig_income(
                            id,
                            self.view.runner.link,
                            self.view.runner.max_memory - self.view.runner.memory,
                        );
                    for effect in trace7_rules::cards::effects(id, trace7_rules::Event::TurnStarted)
                    {
                        if let Effect::Take(n) = effect {
                            gain += (turns as i64 * i64::from(n)).min(p.counters.credit);
                        }
                    }
                }
            }
        }
        initial + gain
    }

    /// Accumulate advances or income across at most three Corp turns.
    /// Operations can use spare actions before committing the advances.
    /// A private operation is available only to its owner or after a
    /// remembered HQ sighting.
    pub(super) fn score_time(
        &self,
        site: &Server,
        target: &Seen,
        id: PrintId,
        w: Wallet,
    ) -> Option<usize> {
        let c = &self.view.corp;
        let discount = site
            .root
            .iter()
            .filter(|p| p.rezzed && !p.suppressed)
            .map(crate::corp::local_discount)
            .sum();
        let need = (target
            .advancement
            .unwrap_or_else(|| self.estimated_requirement(id, discount))
            - target.counters.advancement)
            .max(0);
        let early = self.start_income();
        let mut operations = Vec::new();
        for card in self
            .hand
            .iter()
            .filter(|_| self.corp())
            .filter_map(Visible::print)
            .chain(self.memory.knowledge.known_hq().filter(|_| !self.corp()))
        {
            let Some(d) = definition(card) else { continue };
            if card.card().kind != Kind::Operation
                || d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || card.card().has_subtype("terminal")
            {
                continue;
            }
            let t = d.play_economy();
            let fee = i64::from(card.card().cost.unwrap_or(0));
            let time = i64::from(trace7_rules::printed_play_clicks(card));
            if t.direct() && t.credits - fee > time && time <= 3 {
                operations.push((time, fee, t.credits));
            }
        }
        if !self.corp()
            && self.opponent.is_some()
            && site.root.iter().any(|p| p.print() == Some(id))
            && self.score_window_at(site, w.corp).ready >= 1.
            && c.deck > 0
        {
            return Some(1);
        }
        (1..=3).find(|&turn| {
            let spare = 3 * turn as i64 - need;
            if c.deck < turn as i64 {
                return false;
            }
            if site
                .root
                .iter()
                .filter_map(crate::corp::LocalPlacement::next_turn)
                .any(|q| q.finishes(need, turn as i64 * 3, w.corp + early))
            {
                return true;
            }
            if spare < 0 {
                return false;
            }
            let cash = w.corp + early + spare;
            cash >= need
                || operations.iter().any(|&(clicks, fee, gain)| {
                    spare >= clicks && cash - clicks >= fee && cash - clicks - fee + gain >= need
                })
        })
    }

    /// Consider earning, drawing, a held transaction, and an ordinary
    /// install before the attack. Previously spent cash and grip cannot
    /// reappear in the second room. Never assume the opponent has a
    /// specific breaker or event in an unseen hand.
    fn contest_time(&self, site: &Server, target: &Seen, id: PrintId, w: Wallet) -> Option<usize> {
        let r = &self.view.runner;
        let due = self.return_steal(
            site,
            (id, target.counters.advancement),
            prizes::SiteTax::forecast(site, w.corp),
        )?;
        let use_hand = !self.corp() && w.grip >= self.hand.len() as i64;
        let mut lines = Vec::new();
        if let Some(pass) = self.return_crossing(site) {
            lines.push((pass, 0, 0));
        }
        if use_hand && !site.ice.is_empty() {
            let freed: i64 = self
                .view
                .rig
                .iter()
                .filter(|p| !self.retains(p))
                .filter_map(|p| p.id)
                .map(|id| self.install_memory(id))
                .sum();
            let occupied = (r.memory - freed).max(0)
                + self
                    .projected_install
                    .and_then(|p| p.id)
                    .map_or(0, |id| self.install_memory(id));
            for tool in self.hand.iter().filter(|p| {
                BreakGoal::Access.allows(p) && rules(*p).is_some_and(|d| d.breaker.is_some())
            }) {
                let Some(id) = tool.id else {
                    continue;
                };
                if self.install_memory(id) + occupied > r.max_memory {
                    continue;
                }
                let mut pass = planning::Spend {
                    clicks: 1,
                    ..Default::default()
                };
                if self
                    .price_layers(site, Some(tool), true, &mut pass)
                    .is_some()
                {
                    lines.push((pass, 1, i64::from(id.card().cost.unwrap_or_default())));
                }
            }
        }
        let untag = if !self.corp()
            && w.tags > 0
            && !self.minor_tag(w.tags)
            && (self.fatal_tag_swap(w.tags) || self.tag_damage_at(w.tags, true) > w.grip)
        {
            w.tags
        } else {
            0
        };
        let events: Vec<_> = self
            .hand
            .iter()
            .filter(|_| use_hand)
            .filter_map(|p| economy::Income::from_print(p.id?, None))
            .filter(|e| e.credits - e.cost > e.clicks && e.draw == 0)
            .collect();
        let hits = self.success_hit(site) + due.cards;
        let success = self.successful_run_income(&site.id);
        (0..3).find(|&turn| {
            let available = if turn == 0 { w.clicks } else { 4 };
            let total = w.clicks + 4 * turn as i64;
            let (entry, tax) = runs::entry_fees(self.view, site, turn > 0, turn > 0);
            let clear = if turn > 0 { untag } else { 0 };
            if clear > w.clicks
                || clear > 0
                    && self.rebuild_cash(w.cash, w.clicks - clear, 0)
                        < clear * r.basic_remove_tag_cost()
            {
                return false;
            }
            lines.iter().any(|&(pass, setup, install)| {
                let run = pass.clicks + due.clicks + tax;
                if run > available {
                    return false;
                }
                let price = install
                    + entry
                    + (pass.credits + (due.credits - success).max(0) - self.view.corp.bad_pub)
                        .max(0);
                let grip = if turn == 0 {
                    w.grip
                } else {
                    w.grip.min(r.limit)
                };
                let fits = |event: Option<&economy::Income>| {
                    let draws =
                        (pass.cards + hits + setup + i64::from(event.is_some()) - grip).max(0);
                    if draws > r.deck
                        || turn == 0 && r.draw_limit.is_some_and(|limit| draws > limit as i64)
                        || pass.cards + hits > r.limit + (available - run) && turn > 0
                    {
                        return false;
                    }
                    let free = total - run - setup - clear - draws - event.map_or(0, |e| e.clicks);
                    if free < 0 {
                        return false;
                    }
                    let bank =
                        self.rebuild_cash(w.cash, free, turn) - clear * r.basic_remove_tag_cost();
                    match event {
                        None => bank >= price,
                        Some(e) => e.cost <= bank && bank - e.cost + e.credits >= price,
                    }
                };
                fits(None) || events.iter().any(|e| fits(Some(e)))
            })
        })
    }

    #[cfg(test)]
    pub(crate) fn contest_timing(&self, site: &Server, target: &Seen, w: Wallet) -> Option<Timing> {
        let id = target
            .print()
            .or_else(|| self.memory.knowledge.known_root(&target.uid))?;
        if id.card().kind != Kind::Agenda
            || site.ice.iter().any(|p| !p.rezzed)
            || site_tolls(site).next().is_some()
        {
            return None;
        }
        Some(self.agenda_timing(site, target, id, w))
    }

    fn agenda_timing(&self, site: &Server, target: &Seen, id: PrintId, w: Wallet) -> Timing {
        Timing {
            score: self.score_time(site, target, id, w),
            contest: self.contest_time(site, target, id, w),
        }
    }

    /// Compare an optional pool payment with declining it. A trace
    /// can leave a tag on the declining branch.
    pub(crate) fn spending_race(&self, cash: i64, fee: i64, tags: i64) -> f64 {
        if fee <= 0 || self.view.active.is_corp() {
            return 0.;
        }
        let w = Wallet {
            cash,
            ..self.balances()
        };
        let except = self.view.run.as_ref().map(|r| r.server.as_str());
        self.lost_contest(
            except,
            Wallet {
                tags: w.tags + tags,
                ..w
            },
            Wallet {
                cash: cash - fee,
                ..w
            },
        )
    }

    /// Positive when the Runner sacrifices a contest by choosing after.
    pub(crate) fn lost_contest(&self, except: Option<&str>, before: Wallet, after: Wallet) -> f64 {
        if self.level != ARCHITECT || self.corp() || before == after {
            return 0.;
        }
        self.corp_race_gain(except, before, self, after)
    }

    /// Change in agenda stakes in favor of the acting seat during a Runner
    /// turn. The wallet already pays all clicks, cash and grip. Removing
    /// physical copies here prevents spending them again during recovery.
    pub(crate) fn projected_race(
        &self,
        after: Wallet,
        except: Option<&str>,
        consumed: &[&str],
        installed: Option<&Seen>,
    ) -> f64 {
        if self.level != ARCHITECT || self.view.active.is_corp() {
            return 0.;
        }
        if !self.view.servers.iter().any(|s| possible(s, except)) {
            return 0.;
        }
        self.price_projection(after, except, consumed, installed, |_, race| race)
    }

    /// The deadline and reply estimates see the same surviving hand
    /// and rig. Discarded and installed physical copies leave the hand.
    pub(super) fn price_projection<T>(
        &self,
        after: Wallet,
        except: Option<&str>,
        consumed: &[&str],
        installed: Option<&Seen>,
        evaluate: impl FnOnce(&Seat<'_>, f64) -> T,
    ) -> T {
        self.with_rig(after, consumed, installed, |next| {
            evaluate(next, self.contest_delta(next, after, except))
        })
    }

    pub(super) fn contest_delta(
        &self,
        next: &Seat<'_>,
        after: Wallet,
        except: Option<&str>,
    ) -> f64 {
        let before = self.balances();
        if before == after && std::ptr::eq(self, next) {
            return 0.;
        }
        let sign = if self.corp() { 1. } else { -1. };
        sign * self.corp_race_gain(except, before, next, after)
    }

    pub(super) fn with_rig<T>(
        &self,
        after: Wallet,
        consumed: &[&str],
        installed: Option<&Seen>,
        evaluate: impl FnOnce(&Seat<'_>) -> T,
    ) -> T {
        if consumed.is_empty() && installed.is_none() {
            return evaluate(self);
        }
        let spent = |p: &Seen| {
            consumed.contains(&p.uid.as_str()) || installed.is_some_and(|q| q.uid == p.uid)
        };
        let hand: Option<Vec<_>> = self
            .hand
            .iter()
            .any(spent)
            .then(|| self.hand.iter().filter(|p| !spent(p)).cloned().collect());
        // A newly installed copy may keep its old grip handle. Exclude
        // that handle from the hand only, so it remains usable in the rig.
        let removed: Vec<_> = self
            .spent_rig
            .iter()
            .chain(consumed)
            .copied()
            .filter(|uid| installed.is_none_or(|p| p.uid != *uid))
            .collect();
        let next = Seat {
            hand: hand.as_deref().unwrap_or(self.hand),
            spent_rig: &removed,
            projected_install: installed.or(self.projected_install),
            credits: if self.corp() { after.corp } else { after.cash },
            clicks: if self.corp() {
                self.clicks
            } else {
                after.clicks
            },
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        evaluate(&next)
    }

    /// Only the strongest conflicting contest counts. An advanced unknown
    /// root enters through the Runner's deck-conditional read, weighted
    /// over possible agenda copies. Never identify it from private state.
    fn corp_race_gain(
        &self,
        except: Option<&str>,
        before: Wallet,
        next: &Seat<'_>,
        after: Wallet,
    ) -> f64 {
        let mut worst = 0_f64;
        for site in self.view.servers.iter().filter(|s| possible(s, except)) {
            for p in &site.root {
                let price = |id: PrintId| {
                    let saved = self.agenda_timing(site, p, id, before);
                    let paid = next.agenda_timing(site, p, id, after);
                    let points = i64::from(id.card().points.unwrap_or_default());
                    let wins = near_win(&self.view.corp, points);
                    let stakes = points + 6 * i64::from(wins);
                    // If both steals are impossible, crossing the edge of
                    // the forecast alone is not a lost contest. A winning
                    // score on the very next turn is still urgent.
                    let ahead = |t: &Timing| {
                        if saved.contest.is_none() && paid.contest.is_none() {
                            wins && t.score == Some(1)
                        } else {
                            t.ahead()
                        }
                    };
                    (i64::from(ahead(&paid)) - i64::from(ahead(&saved))) as f64 * stakes as f64
                };
                let value = if let Some(id) = p
                    .print()
                    .or_else(|| self.memory.knowledge.known_root(&p.uid))
                {
                    if id.card().kind != Kind::Agenda {
                        continue;
                    }
                    price(id)
                } else if let Some(list) = self.opponent
                    && !self.corp()
                    && p.counters.advancement > 0
                    && site.root.len() == 1
                {
                    let odds = self
                        .memory
                        .knowledge
                        .remote(self.view, site, Some(list))
                        .estimate;
                    let (mut total, mut sum) = (0., 0.);
                    for &id in list.keys().filter(|id| {
                        id.card().kind == Kind::Agenda && !id.card().has_subtype("public")
                    }) {
                        let count = f64::from(self.memory.knowledge.copies(Some(list), id));
                        if count == 0. {
                            continue;
                        }
                        total += count;
                        sum += count * price(id);
                    }
                    odds * sum / total.max(1.)
                } else {
                    continue;
                };
                if value.abs() > worst.abs() {
                    worst = value
                }
            }
        }
        worst
    }
}

fn possible(site: &Server, except: Option<&str>) -> bool {
    site.id.starts_with("remote")
        && Some(site.id.as_str()) != except
        && !site.root.is_empty()
        // A static crossing price cannot settle defender installs.
        && !passage::installs_during_passage(site)
        && site.ice.iter().all(|p| p.rezzed)
        && site_tolls(site).next().is_none()
}
