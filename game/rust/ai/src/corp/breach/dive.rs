//! Forecast a three-central attack followed by a selection from the
//! top of R&D. The successful R&D breach and the event overlap, so the
//! eight-card sample is valued only once.
use super::*;
use trace7_rules::cards::{Cost, selection::Aside};

const CENTRALS: [&str; 3] = ["hq", "rd", "archives"];

#[derive(Default)]
pub(in crate::corp) struct Dive {
    chance: f64,
    pub(in crate::corp) hit: f64,
    win: f64,
    split: f64,
}

fn top_two<const N: usize>(mut faces: [usize; N], picks: usize) -> usize {
    faces.sort_unstable_by(|x, y| y.cmp(x));
    faces.iter().take(picks).sum()
}

/// Tail probabilities for the best one or two eligible agendas. Partition
/// outcomes by the highest-valued winning copies in the unknown sample.
fn prizes(
    size: usize,
    draws: usize,
    mut points: Vec<usize>,
    fixed: [usize; 2],
    picks: usize,
    need: usize,
) -> Vec<f64> {
    points.sort_unstable_by(|x, y| y.cmp(x));
    let total = combinations(size, draws);
    let blanks = size - points.len();
    let mut tail = vec![0.; need + 1];
    let mut add = |ways: f64, a: usize, b: usize| {
        let n = top_two([fixed[0], fixed[1], a, b], picks).min(need);
        for x in &mut tail[1..=n] {
            *x += ways;
        }
    };
    add(combinations(blanks, draws), 0, 0);
    if draws > 0 {
        for (i, &point) in points.iter().enumerate() {
            let rest = size - 1 - i;
            add(
                combinations(if picks == 1 { rest } else { blanks }, draws - 1),
                point,
                0,
            );
            if picks == 2 && draws > 1 {
                let ways = combinations(rest, draws - 2);
                for &higher in &points[..i] {
                    add(ways, higher, point);
                }
            }
        }
    }
    for x in &mut tail {
        *x /= total;
    }
    tail[0] = 1.;
    tail
}

impl Seat<'_> {
    fn best_draws(
        &self,
        window: usize,
        picks: usize,
        accepts: impl Fn(PrintId) -> bool,
    ) -> Option<Vec<f64>> {
        let mut pool = self.remaining_corp_deck()?;
        let size = self.view.corp.deck.max(0) as usize;
        let mut seen = 0;
        let mut fixed = [0; 2];
        for id in self.memory.knowledge.prefix() {
            let n = pool.get_mut(&id)?;
            *n = n.checked_sub(1)?;
            if seen < window
                && accepts(id)
                && let Some(value) = prize(id, false)
            {
                fixed[1] = fixed[1].max(value);
                fixed.sort_unstable_by(|x, y| y.cmp(x));
            }
            seen += 1;
        }
        let mut points = Vec::new();
        for (id, n) in pool {
            if accepts(id)
                && let Some(value) = prize(id, false)
            {
                points.extend(std::iter::repeat_n(value, n as usize));
            }
        }
        let unseen = size.checked_sub(seen)?;
        let draws = window.min(size).saturating_sub(seen);
        (points.len() <= unseen).then(|| prizes(unseen, draws, points, fixed, picks, self.needed()))
    }

    fn combine_dive(&self, rd: &[f64], removed: Option<&Seen>) -> f64 {
        let free = |id| {
            definition(id).is_none_or(|d| {
                d.steal_clicks == 0 && d.steal_fee == 0 && !d.steal_requirement.trashes()
            })
        };
        let archives: usize = self
            .view
            .corp
            .discard
            .iter()
            .filter_map(|p| prize(p.id.filter(|id| free(*id))?, true))
            .sum();
        let needed = self.needed().saturating_sub(archives);
        let width = self.installed_accesses("hq") as usize;
        let size = self.reply_hq_size(self.hand.len() - usize::from(removed.is_some()));
        let points = self
            .hand
            .iter()
            .filter_map(|p| prize(p.id.filter(|id| free(*id))?, false))
            .collect::<Vec<_>>();
        let mut total = 0.;
        let mut tail = 1.;
        for n in 0..needed {
            let next = sample(size, width, &points, n + 1).1;
            total += (tail - next) * rd[needed - n];
            tail = next;
        }
        total + tail
    }

    /// Keep the cheapest route at each click expenditure, reserving at
    /// least a click for the event. A hosted account can fund the breach,
    /// never the event afterwards.
    fn dive_routes(&self, placed: Option<Placement<'_>>, clicks: usize) -> Option<Vec<f64>> {
        let bank = self.credits - placed.map_or(0, Placement::price);
        let mut left = bank;
        let bad = self.view.corp.bad_pub as f64;
        let mut routes = vec![f64::INFINITY; clicks];
        routes[0] = 0.;
        for name in CENTRALS {
            let site = self.view.servers.iter().find(|s| s.id == name)?;
            let outer = placed.filter(|p| p.site.id == name).map(|p| p.ice);
            let quote = |budget| {
                self.price_defense(
                    site,
                    budget,
                    outer.map_or(defense::Layer::Current, defense::Layer::Outside),
                    None,
                )
            };
            if left < bank && quote(bank).stop {
                return None;
            }
            let wall = quote(left);
            if wall.stop {
                return None;
            }
            left -= wall.paid;
            routes = split::cross(&routes, wall, bad);
        }
        Some(routes)
    }

    pub(in crate::corp) fn deep_dive(&self) -> Option<Dive> {
        self.dive_after(None)
    }
    fn dive_after(&self, placed: Option<Placement<'_>>) -> Option<Dive> {
        if !self.view.active.is_corp() || self.view.corp.deck == 0 {
            return None;
        }
        let (id, _) = self
            .opponent?
            .iter()
            .find(|(id, _)| id.name() == "deep_dive")?;
        let [Effect::Aside(Aside::FromTop(limit))] = definition(*id)?.play else {
            return None;
        };
        let book = &self.memory.knowledge;
        let chance = if book.held(id.name()) {
            1.
        } else {
            book.grip_chance(self.view, self.opponent, id.name())
        };
        if chance == 0. {
            return None;
        }
        let extra = self.rig().filter_map(|p| p.live_text()).any(|d| {
            d.abilities.iter().any(|a| {
                matches!(
                    (a.cost, a.effects()),
                    (Cost::ClickAndTrash(1), [Effect::GainClicks(2), ..])
                )
            })
        });
        let clicks = 4 + usize::from(extra);
        let mut initiation = 0;
        let mut clicks = clicks;
        for (i, name) in CENTRALS.into_iter().enumerate() {
            let fee = self
                .projected_entry(self.server(name))
                .visits(1, i == 0, i == 0);
            initiation += fee.credits;
            clicks = clicks.checked_sub(fee.clicks as usize)?;
        }
        if clicks == 0 {
            return None;
        }
        let routes = self.dive_routes(placed, clicks)?;
        // The three routes establish the event's printed prerequisite.
        // Reserve shared credits for the play before pricing those routes.
        let successful = trace7_rules::run::Visits::from(CENTRALS.map(str::to_owned));
        let event = self.view.projected_event(
            *id,
            placed.map(|p| p.site.id.as_str()),
            trace7_rules::play::EventWindow::AfterRuns(&successful),
        )?;
        let funds = (self.runner_accounts(self.server("hq")).ordinary - event.debit.shared) as f64;
        let mut out = Dive {
            chance,
            ..Dive::default()
        };
        for (n, spent) in routes
            .into_iter()
            .enumerate()
            .filter(|(_, v)| v.is_finite())
        {
            let total = initiation + event.debit.pool + (spent - funds).max(0.).ceil() as i64;
            for picks in 1..=2 {
                let Some(spare) = clicks.checked_sub(n + usize::from(event.clicks) + picks - 1)
                else {
                    continue;
                };
                if self.contest_bank(spare as i64) < total {
                    continue;
                }
                let eligible = |id| {
                    let Some(d) = definition(id) else { return true };
                    let bill = i64::from(d.steal_clicks);
                    if bill > spare as i64
                        || crate::prizes::steal_cards(d) as usize + event.cards
                            > self.view.runner.hand_size
                    {
                        return false;
                    }
                    if picks == 2 && (d.steal_fee > 0 || bill > 0 || d.steal_requirement.trashes())
                    {
                        return false;
                    }
                    self.steal_rig_shortfall(d) == 0
                        && self.contest_bank(spare as i64 - bill) >= total + i64::from(d.steal_fee)
                };
                let rd = self.best_draws(usize::from(*limit), picks, eligible)?;
                out.hit = out.hit.max(rd[1]);
                out.win = out.win.max(rd[self.needed()]);
                out.split = out.split.max(self.combine_dive(&rd, placed.map(|p| p.ice)));
            }
        }
        (out.hit > 0.).then_some(out)
    }

    pub(in crate::corp) fn central_exposure(&self, name: &str) -> (f64, f64) {
        let site = self.server(name);
        let (mut hit, mut win) = self
            .central_odds(site, self.guard(site, self.credits), None)
            .unwrap_or_default();
        let (other_hit, other_win) = self.redirected_exposure(site);
        hit = hit.max(other_hit);
        win = win.max(other_win);
        if name == "rd"
            && let Some(d) = self.deep_dive()
        {
            hit += (d.hit - hit).max(0.) * d.chance;
            win += (d.win - win).max(0.) * d.chance;
        }
        (hit, win)
    }
    pub(in crate::corp) fn split_danger(&self) -> f64 {
        self.split_after(None, self.deep_dive().as_ref())
    }

    fn split_after(&self, placed: Option<Placement<'_>>, dive: Option<&Dive>) -> f64 {
        let paired = self.paired_risk(placed);
        paired + dive.map_or(0., |d| d.chance * (d.split - paired).max(0.))
    }

    pub(in crate::corp) fn central_exposure_risk(&self) -> f64 {
        // Every candidate is compared to the same unmodified position.
        *self.estimates.central_risk.get_or_init(|| {
            self.central_exposure("rd")
                .1
                .max(self.central_exposure("hq").1)
                .max(self.split_danger())
        })
    }

    /// Compare best winning turns. A layer on HQ can still leave a
    /// split steal via R&D affordable, with one fewer blank in HQ.
    fn risk_after_placement(&self, placed: Placement<'_>, dive: Option<&Dive>) -> f64 {
        let mut risk = self.split_after(Some(placed), dive);
        for name in ["hq", "rd"] {
            let site = self.server(name);
            let Some(line) = self.exposure_after_placement(site, placed) else {
                continue;
            };
            let mut win = line.win;
            if name == "rd"
                && let Some(d) = dive
            {
                win += (d.win - win).max(0.) * d.chance;
            }
            risk = risk.max(win);
        }
        risk
    }

    pub(in crate::corp) fn closing_relief(&self, site: &Server, ice: &Seen) -> Option<f64> {
        let before = self.central_exposure_risk();
        if before < 0.25 {
            return None;
        }
        let placed = Placement { site, ice };
        let after = self.risk_after_placement(placed, self.dive_after(Some(placed)).as_ref());
        let relief = before - after;
        (relief >= 0.15).then_some(if self.clicks == 1 {
            12. + 4. * relief
        } else {
            9. + relief
        })
    }

    pub(in crate::corp) fn stop_dive(&self, site: &Server, ice: &Seen) -> Option<f64> {
        let dive = self.deep_dive()?;
        let next = self.dive_after(Some(Placement { site, ice }));
        let denied =
            dive.chance * (dive.hit + dive.split - next.as_ref().map_or(0., |d| d.hit + d.split));
        if denied < 0.25 {
            return None;
        }
        let price = defense::fee(ice) + site.ice.len() as i64;
        let relief = self.central_exposure_risk()
            - self.risk_after_placement(Placement { site, ice }, next.as_ref());
        let urgent = if self.clicks == 1 && relief >= 0.15 {
            12. + 4. * relief
        } else {
            0.
        };
        Some(urgent.max(9.5 + 2. * denied) - 0.05 * price as f64)
    }
}
