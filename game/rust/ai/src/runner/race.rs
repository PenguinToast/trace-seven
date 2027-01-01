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
        let starts = turns + usize::from(self.view.active.is_corp());
        self.runner_window_at(initial, spare, starts).bank(spare)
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
            .root_contents()
            .filter(|p| p.rezzed && !p.suppressed)
            .map(crate::corp::local_discount)
            .sum();
        let need = (target
            .advancement
            .unwrap_or_else(|| self.estimated_requirement(id, discount))
            - target.counters.advancement)
            .max(0);
        if !self.corp()
            && self.opponent.is_some()
            && site.root_contents().any(|p| p.print() == Some(id))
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
            let window = self.corp_reply_at(w.corp, turn as i64 * 3, turn);
            if site
                .root_contents()
                .filter_map(crate::corp::LocalPlacement::next_turn)
                .any(|q| q.finishes(need, turn as i64 * 3, window.bank(0)))
            {
                return true;
            }
            if spare < 0 {
                return false;
            }
            let from = target.counters.advancement;
            let cash = window.bank(spare);
            crate::corp::advances_fit(id, self.first_advance_income(), cash, from, need)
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
            prize::Agenda::installed(id, target),
            prizes::SiteTax::forecast(site, w.corp),
        )?;
        // The same deadline applies from both seats. The Corp may
        // only rely on still-located public reveals. A projected
        // random loss invalidates certainty about a particular copy.
        let public;
        let held: &[Seen] = if self.corp() && w.grip >= r.hand_size as i64 {
            public = self
                .memory
                .known_hand()
                .iter()
                .map(|&id| Seen {
                    id: Some(id),
                    ..Default::default()
                })
                .collect::<Vec<_>>();
            &public
        } else if !self.corp() && w.grip >= self.hand.len() as i64 {
            self.hand
        } else {
            &[]
        };
        let mut lines = Vec::new();
        if let Some(pass) = self.return_crossing(site) {
            lines.push((pass, None));
        }
        if !held.is_empty() && !site.ice.is_empty() {
            for tool in held.iter().filter(|p| {
                BreakGoal::Access.allows(p) && rules(*p).is_some_and(|d| d.breaker.is_some())
            }) {
                let Some(id) = tool.id else {
                    continue;
                };
                if self.grip_install(id).space() < 0 {
                    continue;
                }
                lines.push((planning::Spend::default(), Some(id)));
            }
        }
        let untag = if !self.corp()
            && w.tags > 0
            && !self.minor_tag(w.tags)
            && (self.fatal_tag_swap(w.tags) || self.tag_damage_at(w.tags, true) > w.grip)
        {
            self.tags_at_corp_action(w.tags)
        } else {
            0
        };
        let events: Vec<_> = held
            .iter()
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
            lines.iter().any(|&(pass, tool)| {
                let (setup, install, pass, grants) = match tool {
                    Some(id) => {
                        let quote = if turn == 0 {
                            self.install_price(id, InstallFrom::Standard(0), None, None)
                        } else {
                            self.opening_install_price(id, None, None)
                        };
                        let Some((price, paid)) = quote else {
                            return false;
                        };
                        let tool = self.grip_install(id).program(site);
                        let mut funds = self
                            .with_payment(&paid, |s| s.after_purchase(site, Some(&tool), turn > 0));
                        let grants = funds.available();
                        let mut crossing = planning::Spend {
                            clicks: 1,
                            ..Default::default()
                        };
                        if self
                            .settle_layers(site, Some(&tool), true, &mut crossing, Some(&mut funds))
                            .is_none()
                        {
                            return false;
                        }
                        (1, price, crossing, grants)
                    }
                    None => (0, 0, pass, self.view.corp.bad_pub),
                };
                let run = pass.clicks + due.clicks + tax;
                if run > available {
                    return false;
                }
                let passage = crate::accounts::run_charge(pass.credits, grants);
                let steal = crate::accounts::run_charge(due.credits, passage.left);
                let price = install + entry + passage.pool + (steal.pool - success).max(0);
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
        self.price_projection(after, except, consumed, installed, None, |_, race| race)
    }

    /// The deadline and reply estimates see the same surviving hand
    /// and rig. Discarded and installed physical copies leave the hand.
    pub(super) fn price_projection<T>(
        &self,
        after: Wallet,
        except: Option<&str>,
        consumed: &[&str],
        installed: Option<&Seen>,
        paid: Option<&crate::accounts::InstallSpend>,
        evaluate: impl FnOnce(&Seat<'_>, f64) -> T,
    ) -> T {
        self.with_rig(after, consumed, installed, |next| {
            let quote = |seat: &Seat<'_>| evaluate(seat, self.contest_delta(seat, after, except));
            if let Some(paid) = paid {
                next.with_payment(paid, quote)
            } else {
                quote(next)
            }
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

    pub(crate) fn with_rig<T>(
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
        next.with_stock_from(self, &Default::default(), "rd", evaluate)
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
            for p in site.root_contents() {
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
                    && site.root_contents().count() == 1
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
        && !site.root_slots().is_empty()
        // A static crossing price cannot settle defender installs.
        && !passage::installs_during_passage(site)
        && site.ice.iter().all(|p| p.rezzed)
        && site_tolls(site).next().is_none()
}
