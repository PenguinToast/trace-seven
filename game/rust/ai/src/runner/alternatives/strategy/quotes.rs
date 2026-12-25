//! Compile board prices once. A repeatable crossing can be quoted
//! against different central prizes without re-running the live route.
use super::*;

pub(super) struct Stock {
    slots: usize,
    unknown: usize,
    staged: f64,
    hq: f64,
    rd: f64,
}

impl Stock {
    pub(super) fn remainder(
        s: &Seat<'_>,
        hidden: &[(PrintId, usize)],
        mut slots: usize,
        held: usize,
    ) -> Option<Self> {
        let k = &s.memory.knowledge;
        let unknown = hidden
            .iter()
            .filter(|(id, _)| id.card().kind == Kind::Agenda && !id.card().has_subtype("public"))
            .map(|(_, n)| *n)
            .sum::<usize>();
        let mut staged = 0.;
        for site in &s.view.servers {
            slots = slots.checked_sub(closing::reserved_slots(site))?;
            if let [p] = site.root.as_slice()
                && site.id.starts_with("remote")
                && p.print().is_none()
                && k.known_root(&p.uid).is_none()
                && p.counters.advancement > 0
            {
                slots = slots.checked_sub(1)?;
                staged += k.remote(s.view, site, s.opponent).estimate;
            }
        }
        if slots + k.rd_sample(usize::MAX).count() < held + s.view.corp.deck as usize {
            return None;
        }
        let staged = staged.min(unknown as f64);
        let total = hidden
            .iter()
            .filter(|(id, _)| id.card().kind == Kind::Agenda)
            .map(|(_, n)| *n)
            .sum::<usize>();
        let free = total as f64 - staged;
        let (odds, other) = k.central_odds(s.view, s.opponent?, slots, free);
        Some(Self {
            slots,
            unknown,
            staged,
            rd: crate::knowledge::likelihood((free / slots.max(1) as f64).min(1.), other),
            hq: crate::knowledge::likelihood((free / slots.max(1) as f64).min(1.), odds),
        })
    }
}

impl Contest {
    pub(super) fn quote(
        s: &Seat<'_>,
        site: &Server,
        hidden: &[(PrintId, usize)],
        stock: &Stock,
        held: usize,
    ) -> Option<Self> {
        let k = &s.memory.knowledge;
        let hand = s.view.corp.hand_size;
        let mut contest = Self {
            name: site.id.clone(),
            width: 6,
            until: (s.view.corp.deck as usize).min(3),
            concealed: site.ice.iter().any(|p| p.print().is_none()),
            known_prize: false,
            wins_score: false,
            bands: Vec::new(),
        };
        let mut prizes = Vec::new();
        let stake = |id: PrintId| {
            (id.card().kind == Kind::Agenda).then_some(())?;
            s.continued_stake(site, id)
        };
        let weight = if matches!(site.id.as_str(), "rd" | "hq") && site.root.is_empty() {
            // A later HQ sample contains only the original hidden
            // slots. Do not count R&D draws again in the new hand.
            let share = if site.id == "hq" {
                if hand == 0 {
                    return None;
                }
                contest.width = hand;
                for id in k.known_hq() {
                    if let Some((spend, points)) = stake(id) {
                        prizes.push((spend, points / hand as f64, 0., 1. / hand as f64));
                    }
                }
                stock.hq * held as f64 / hand as f64
            } else {
                stock.rd
            };
            share / stock.slots.max(1) as f64
        } else if site.id.starts_with("remote") {
            let [root] = site.root.as_slice() else {
                return None;
            };
            if s.faceup_tags(site) > 0 || passage::installs_during_passage(site) {
                return None;
            }
            contest.width = 1;
            if let Some(id) = root.print().or_else(|| k.known_root(&root.uid)) {
                let (spend, points) = stake(id)?;
                contest.until = contest
                    .until
                    .min(s.score_time(site, root, id, s.balances()).unwrap_or(3));
                contest.known_prize = true;
                contest.wins_score = near_win(
                    &s.view.corp,
                    i64::from(id.card().points.unwrap_or_default()),
                );
                contest.bands.push(Band {
                    spend,
                    // The tactic already settled this exposed prize.
                    rate: 0.,
                    exact: 0.,
                    now: points,
                    later: points,
                });
                return Some(contest);
            }
            if root.counters.advancement == 0 {
                return None;
            }
            // An advancing unknown may be a trap. Only value the
            // immediate contest: the read can expire on the next turn.
            contest.until = 1;
            k.remote(s.view, site, s.opponent).estimate / stock.unknown.max(1) as f64
        } else {
            return None;
        };
        for &(id, n) in hidden {
            if n > 0
                && let Some((spend, stake)) = stake(id)
            {
                let is_room = site.id.starts_with("remote");
                let remaining = if id.card().has_subtype("public") {
                    if is_room {
                        continue;
                    }
                    1.
                } else if is_room {
                    1.
                } else {
                    1. - stock.staged / stock.unknown.max(1) as f64
                };
                let mass = n as f64 * remaining * weight;
                let award = mass * stake;
                prizes.push((spend, award, award, mass));
            }
        }
        // A credit payment and a discard are incomparable. Keep each
        // distinct invoice and one budget which funds either outcome.
        let free = planning::Spend::default();
        let max = prizes.iter().fold(free, |cost, p| cost.either(p.0));
        let mut bands = vec![free];
        for p in &prizes {
            if !bands.contains(&p.0) {
                bands.push(p.0);
            }
        }
        if !bands.contains(&max) {
            bands.push(max);
        }
        for spend in bands {
            let mut band = Band {
                spend,
                rate: 0.,
                exact: 0.,
                now: 0.,
                later: 0.,
            };
            for &(price, now, later, mass) in &prizes {
                if spend.covers(price) {
                    band.now += now;
                    band.later += later;
                    if price != free {
                        band.rate += mass;
                        if price == spend {
                            band.exact += mass;
                        }
                    }
                }
            }
            if band.now > 0. {
                contest.bands.push(band);
            }
        }
        (!contest.bands.is_empty()).then_some(contest)
    }
}

pub(super) fn guards(
    s: &Seat<'_>,
    site: &Server,
    hidden: &[(PrintId, usize)],
    held: usize,
) -> Option<Vec<Guard>> {
    let v = s.view;
    let k = &s.memory.knowledge;
    let mut guards = Vec::new();
    let covered = site.ice.iter().find(|ice| !ice.rezzed);
    if let Some(layer) = covered {
        // An installed guard was selected by the opponent, not
        // drawn at random from all remaining ice. Let the live risk
        // model handle ambiguous layouts until the guard is known.
        let id = if let Some(id) = layer.print() {
            id
        } else {
            let mut only = None;
            for &(id, count) in hidden.iter().filter(|(id, _)| id.card().kind == Kind::Ice) {
                if count > 0 && only.replace(id).is_some() {
                    return None;
                }
            }
            only?
        };
        let ice = horizon::possible_layer(layer, id, &site.id);
        let cost = passage::Route::launch(s, site, None)?.estimate(layer, id)?;
        let by = std::array::from_fn(|t| {
            let time = 3 * t as i64;
            (s.corp_reply_at(v.corp.credits, time, t).bank(time) >= cost).then_some((true, 0))
        });
        guards.push(Guard { ice, copies: 0, by });
    }
    for &(id, count) in hidden {
        if covered.is_some() || id.card().kind != Kind::Ice {
            continue;
        }
        let known = k.known_hq().any(|p| p == id);
        if !known && count == 0 && !k.rd_sample(3).any(|p| p == id) {
            continue;
        }
        let ice = horizon::possible_layer(&Seen::default(), id, &site.id);
        if !ice.subs.iter().any(|s| s.effect.end.is_some()) {
            continue;
        }
        let cost = site.ice.len() as i64 + i64::from(id.card().cost.unwrap_or_default());
        let by = std::array::from_fn(|t| {
            if t == 0 {
                return None;
            }
            let w = s.corp_reply_at(v.corp.credits, 3 * t as i64, t);
            // One installation, any needed income, at most one
            // speculative draw. Known top cards are not blind draws.
            let digs = w.draw_limit(cost, 1)?.min(1);
            let draws = (t + digs).min(v.corp.deck as usize);
            Some((
                known || k.rd_sample(draws).any(|p| p == id),
                held + draws - k.rd_sample(draws).count(),
            ))
        });
        guards.push(Guard {
            ice,
            copies: count,
            by,
        });
    }
    Some(guards)
}

impl Lane {
    pub(super) fn quote(
        s: &Seat<'_>,
        site: &Server,
        guards: &[Guard],
        pool: usize,
    ) -> Option<Self> {
        if (!site.ice.is_empty() && s.variable_crossing()) || s.success_hit(site) > 0 {
            return None;
        }
        let pass = if site.ice.iter().any(|p| !p.rezzed) {
            // Single identified guard, priced on its rez deadline.
            planning::Spend {
                clicks: 1,
                ..Default::default()
            }
        } else {
            s.return_crossing(site)?
        };
        if pass.cards != 0 {
            return None;
        }
        let (entry, extra) = runs::entry_fees(s.view, site, false, false);
        let prices: Vec<_> = guards
            .iter()
            .map(|g| {
                s.repeatable_layer(&g.ice)
                    .filter(|p| p.cards == 0 && p.clicks == 0)
                    .map(|p| p.credits)
            })
            .collect();
        let max = prices.iter().flatten().max().copied().unwrap_or(0);
        let mut tolls = Vec::new();
        for cap in [0, max] {
            let mut clear = [1.; 3];
            let mut costs = [0; 3];
            for (i, prob) in clear.iter_mut().enumerate() {
                let mut chance = Chances::new(pool);
                for (g, price) in guards.iter().zip(&prices) {
                    if let Some((held, limit)) = g.by[i] {
                        if let Some(fee) = price.filter(|&fee| fee <= cap) {
                            costs[i] = costs[i].max(fee);
                            continue;
                        }
                        if held {
                            *prob = 0.;
                            break;
                        }
                        chance.add(g.copies, limit);
                    }
                }
                *prob *= 1. - chance.hit();
            }
            tolls.push((costs, clear));
            if max == 0 {
                break;
            }
        }
        // Only permanent width is reusable. Stored counters and a
        // disposable extra-access event cannot fund three breaches.
        let permanent = s.breach_bonus(&site.id, false);
        let width = (1 + permanent).clamp(1, 4) as usize;
        let rd = site.id == "rd";
        let mut virus = 0;
        let mut next_hq = 0;
        let mut once = if site.id == "hq" {
            (s.breach_bonus("hq", true) - permanent).max(0) as usize
        } else {
            0
        };
        let mut next_rd = 0;
        if rd || site.id == "hq" {
            for p in s.rig().filter(|p| !p.suppressed) {
                let Some(id) = p.print() else {
                    continue;
                };
                let limit = central::access_limit(id, true);
                if rd && limit > 0 && central::access_limit(id, false) == 0 {
                    once += limit.min(p.counters.power) as usize;
                }
                if !rd && central::charges_rd_on_hq(id) && p.counters.power < limit {
                    next_rd += 1;
                }
                // A passive count or an unconditional one-click run.
                // Use just one source: an activation cannot borrow the
                // virus balances of other programs in the rig.
                let when = if rd {
                    Event::RdAccessCount
                } else {
                    Event::HqAccessCount
                };
                if central::grows_on_return(id, &site.id)
                    && (central::grows_access(id, when)
                        || rules(p).is_some_and(|d| {
                            d.run_abilities().any(|(a, step)| {
                                step.run.extra_access == Access::Virus
                                    && matches!(a.cost, Cost::Click(1))
                                    && a.extra.is_none()
                                    && a.requirement.is_none()
                                    && !a.once
                            })
                        }))
                {
                    virus = virus.max(p.counters.virus as usize);
                    if rd {
                        next_rd = 1;
                    } else {
                        next_hq = 1;
                    }
                }
            }
        }
        let passage = crate::accounts::run_charge(pass.credits, s.view.corp.bad_pub);
        Some(Self {
            once,
            tagged: if rd || site.id == "hq" {
                usize::from(s.tagged_access_bonus())
            } else {
                0
            },
            refresh: if site.id == "hq" {
                (s.breach_bonus_on("hq", true, true) - permanent).max(0) as usize
            } else {
                0
            },
            virus,
            next_hq,
            next_rd,
            income: s.successful_run_income(&site.id),
            width,
            cost: entry + passage.pool,
            grant: passage.left,
            actions: pass.clicks + extra,
            tolls,
        })
    }
}
