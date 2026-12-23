//! Price a possible scoring remote from the registered list and public
//! observations. All candidates share the same approach and steal budget.
use super::*;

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
    prices: Vec<Candidate>,
}

struct Candidate {
    chance: f64,
    points: i64,
    credits: i64,
    clicks: i64,
    damage: i64,
}

impl Seat<'_> {
    /// A paid event has a one-shot payoff. Estimate how often the
    /// outer guard alone could deny it from the public list, before
    /// discounting the payoff. Unaffordable ice still counts in the pool.
    pub(super) fn event_stop_risk(
        &self,
        site: &Server,
        entry: routes::Entry<'_>,
        bank: i64,
    ) -> f64 {
        let Some(layer) = site.ice.last().filter(|f| !f.rezzed && f.print().is_none()) else {
            return 0.;
        };
        let mut total = 0u32;
        let mut closed = 0u32;
        for (id, copies) in self.available_guards() {
            total += u32::from(copies);
            if i64::from(id.card().cost.unwrap_or(0)) > self.view.corp.credits {
                continue;
            }
            let ice = horizon::possible_layer(layer, id, &site.id);
            if rules(&ice)
                .and_then(|d| d.ice)
                .is_none_or(|o| o.break_clicks > 0)
                || !ice.subs.iter().any(|row| row.effect.end == Some("run"))
            {
                continue;
            }
            if self
                .route_price(&ice)
                .into_iter()
                .chain(
                    entry
                        .setup
                        .install
                        .and_then(|p| self.breaker_price(p, &ice)),
                )
                .all(|price| price > bank)
            {
                closed += u32::from(copies);
            }
        }
        f64::from(closed) / f64::from(total.max(1))
    }

    /// Price one-card acceleration from unseen HQ and the mandatory draw.
    /// A known card in HQ or at the top of R&D does not consume a random draw.
    fn ready_chance(&self, list: &List, need: i64) -> f64 {
        let corp = &self.view.corp;
        if need <= 3 && corp.credits + 3 - need >= need {
            return 1.;
        }
        let memory = &self.memory.knowledge;
        let mut hits = 0i64;
        for &id in list.keys().filter(|p| p.card().kind == Kind::Operation) {
            let Some(d) = definition(id) else { continue };
            let [Effect::AdvancePrevious(amount)] = d.play else {
                continue;
            };
            let rest = (need - i64::from(*amount)).max(0);
            if rest > 2 || corp.credits + 2 - rest < rest + i64::from(id.card().cost.unwrap_or(0)) {
                continue;
            }
            if memory.held(id.name()) || memory.prefix().next() == Some(id) {
                return 1.;
            }
            hits += (i64::from(memory.possible(self.opponent, id.name()))
                - memory.prefix().filter(|&p| p == id).count() as i64)
                .max(0);
        }
        if hits == 0 {
            return 0.;
        }
        let random = (corp.hand_size as i64 - memory.known_hq().count() as i64).max(0);
        let top = memory.prefix().count() as i64;
        let draws = random + i64::from(corp.deck > 0 && top == 0);
        let unseen = corp.deck + random - top
            + corp.discard.iter().filter(|p| p.print().is_none()).count() as i64;
        1. - (0..draws.min(unseen))
            .map(|i| (1. - hits as f64 / (unseen - i) as f64).max(0.))
            .product::<f64>()
    }

    /// Only a hidden root with enough time and money for an ordinary
    /// score is a forecast here. Known prizes have their own planner.
    pub(super) fn remote_forecast(&self, site: &Server) -> Option<Forecast> {
        let memory = &self.memory.knowledge;
        let mut placed = None;
        for p in &site.root {
            match p.print().or_else(|| memory.known_root(&p.uid)) {
                Some(id) if id.card().kind != Kind::Upgrade => return None,
                Some(_) => (),
                None => placed = Some(placed.unwrap_or(0i64).max(p.counters.advancement)),
            }
        }
        let placed = placed?;
        let list = self.opponent?;
        let mut total = 0;
        let mut possible = Vec::new();
        for &id in list.keys() {
            let card = id.card();
            if card.kind != Kind::Agenda || card.has_subtype("public") {
                continue;
            }
            let known = memory
                .prefix()
                .chain(memory.known_hq())
                .filter(|&i| i == id)
                .count();
            let n = usize::from(memory.possible(self.opponent, id.name())).saturating_sub(known);
            if n == 0 {
                continue;
            }
            total += n;
            let Some(requirement) = card.advancement else {
                continue;
            };
            let need = (i64::from(requirement) - placed).max(0);
            let ready = self.ready_chance(list, need);
            if ready == 0. {
                continue;
            }
            if let Some((credits, clicks, damage)) = self.future_steal(site, id) {
                possible.push(Candidate {
                    chance: n as f64 * ready,
                    points: i64::from(card.points.unwrap_or(0)),
                    credits,
                    clicks,
                    damage,
                });
            }
        }
        if total == 0 {
            return None;
        }
        let prior = memory.remote(self.view, site, self.opponent).estimate;
        let mut agenda = prior;
        let mut weight = prior;
        if !site.ice.is_empty()
            && prior > 0.
            && site.root.iter().any(|p| {
                p.print().is_none()
                    && memory
                        .first_seen(&p.uid)
                        .is_none_or(|t| t == self.view.turn)
            })
        {
            // A new protected install is more likely to be ready to
            // score. Leave room for another root or a slower agenda.
            let timely = possible.iter().map(|t| t.chance).sum::<f64>() / total as f64;
            let mass = 0.25 + 1.5 * timely;
            let updated = prior * mass / (1. - prior + prior * mass);
            agenda = if placed > 0 {
                updated.min(prior)
            } else {
                updated
            };
            weight = 1.75 * agenda / mass;
        }
        for p in &mut possible {
            p.chance *= weight / total as f64;
        }
        Some(Forecast {
            agenda,
            prices: possible,
        })
    }

    pub(super) fn contest_bid(
        &self,
        site: &Server,
        attack: Attack<'_>,
        after: &Approach,
        forecast: &Forecast,
    ) -> i64 {
        let prices = &forecast.prices;
        if prices.is_empty() {
            return 0;
        }
        let offer = |path: &Approach| {
            prices
                .iter()
                .filter(|p| {
                    p.credits <= path.credits && p.clicks <= path.clicks && p.damage <= path.grip
                })
                .map(|p| {
                    p.chance
                        * (2.5 * p.points as f64
                            + if near_win(&self.view.corp, p.points) {
                                20.
                            } else {
                                0.
                            })
                })
                .sum::<f64>()
        };
        let points = prices
            .iter()
            .map(|p| p.chance * p.points as f64)
            .sum::<f64>();
        if points < 0.35 || site.ice.iter().all(|p| p.rezzed) {
            return (100. * offer(after)).round() as i64;
        }
        let worlds = horizon::layers::assignments(site, &self.available_guards(), 8);
        if worlds.is_empty() {
            return (100. * offer(after)).round() as i64;
        }
        let mut breach = 0.;
        let mut bid = 0.;
        for (mut hidden, chance) in worlds {
            let mut bank = self.view.corp.credits;
            let mut picks = hidden.iter_mut();
            let mut live = Vec::with_capacity(site.ice.len());
            for layer in site.ice.iter().rev() {
                if layer.rezzed {
                    live.push(layer);
                } else {
                    let candidate = if layer.print().is_none() {
                        let face = picks.next().expect("one assignment per hidden layer");
                        face.rezzed = true;
                        &*face
                    } else {
                        layer
                    };
                    let fee = candidate.rez_cost.unwrap_or_else(|| {
                        printed(candidate).and_then(|p| p.cost).map_or(0, i64::from)
                    }) + attack.tax;
                    if fee <= bank {
                        bank -= fee;
                        live.push(candidate);
                    }
                }
            }
            if let Some(path) = self.approach_cost(
                &site.id,
                live.into_iter().rev(),
                attack.budget,
                attack.grip,
                attack.tax,
                Some(attack.entry),
            ) {
                breach += chance;
                bid += chance * offer(&path);
            }
        }
        // Replace only the anonymous part of risk. The cost of a known
        // layer and the cost of probing each unknown guard remain.
        10 * after.anonymous
            + (100. * bid - 0.66 * (1. - breach) * attack.value.max(700) as f64).round() as i64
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
    fn a_hidden_barrier_blocks_the_scoring_window_until_the_runner_can_pay_for_the_break() {
        let mut v = position(Runner, "action");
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
