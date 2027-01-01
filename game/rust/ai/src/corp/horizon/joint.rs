//! Two first layers share a budget. Installation is committed, but the
//! central rez can wait for the probe. Compare declining and paying
//! against the scoring window left by each choice.
use super::*;
use crate::plans::budget::Budget;
use std::cmp::Reverse;

#[derive(Clone, Copy)]
struct Wall<'a> {
    buy: Option<usize>,
    rez: i64,
    ice: &'a Seen,
}

impl<'a> Wall<'a> {
    fn layer(self) -> Option<&'a Seen> {
        self.buy.map(|_| self.ice)
    }
}

#[derive(Clone, Copy)]
struct Pair<'a> {
    central: &'a Server,
    room: &'a Server,
    target: &'a Seen,
    next: Option<&'a Seen>,
    draw: bool,
    chance: f64,
    gain: f64,
    stolen: f64,
}

#[derive(Clone, Copy)]
struct Line<'a> {
    central: Option<Wall<'a>>,
    wall: Wall<'a>,
    stage: bool,
    funds: Budget,
    funding: lane::Funding,
    removed: usize,
}

#[derive(Clone, Copy, Default)]
struct DeferredInstall {
    fee: i64,
    receipts: [i64; 4],
    withdrawal: Option<(i64, i64)>,
}

#[derive(Clone, Copy)]
struct Probe {
    price: i64,
    through: f64,
    crossing: Option<Commitment>,
    repeated: (usize, Commitment),
}

#[derive(Clone, Copy, Default)]
struct Progress {
    first: f64,
    second: f64,
}
impl Progress {
    fn kept(self, first_lost: f64, second_lost: f64, ends: f64) -> f64 {
        // No next score after a winning breach. The winning card
        // may itself be one of these two opportunities.
        self.first * (1. - first_lost.max(ends))
            + self.second * (1. - (first_lost + second_lost).max(ends)).max(0.)
    }
    fn value(self) -> f64 {
        self.first + self.second
    }
}

struct Choice {
    pass: f64,
    pay: Option<f64>,
    quiet: f64,
}

impl Choice {
    /// Choose a continuation after observing which payment was due.
    fn or(self, other: Self) -> Self {
        Self {
            quiet: self.quiet.max(other.quiet),
            pass: self.pass.max(other.pass),
            pay: self.pay.into_iter().chain(other.pay).max_by(f64::total_cmp),
        }
    }

    fn value(&self) -> f64 {
        self.quiet.min(self.pass.max(self.pay.unwrap_or(self.pass)))
    }
}

#[derive(PartialEq, Eq)]
struct Reply {
    target: PrintId,
    wall: Option<PrintId>,
    rez: i64,
    turn: i64,
    prior: Commitment,
    exposed: i64,
}

type Route = (bool, Option<PrintId>, i64, PrintId);

// One table per pair of sites and target. Different use of spare
// clicks often yields the same approach and deadline.
#[derive(Default)]
struct Prices {
    draws: std::cell::OnceCell<Vec<(Seen, f64)>>,
    risks: Vec<(Reply, f64)>,
    cheaper: Option<Option<i64>>,
    probes: Vec<(Route, Probe)>,
    stakes: Vec<((bool, usize, Option<PrintId>), central::Prizes)>,
    visits: Vec<((usize, usize), f64)>,
}

fn priority(ranks: &[f64], first: usize, i: usize, j: usize) -> std::cmp::Ordering {
    (i == first)
        .cmp(&(j == first))
        .then(ranks[i].total_cmp(&ranks[j]))
        .then(j.cmp(&i))
}

mod funding;
mod price;
mod probe;
mod steps;

impl Seat<'_> {
    /// Restrict optional live purchases to the same plain approach
    /// modeled at installation. Existing lethal, event, upgrade and
    /// staged-agenda decisions keep their more specific forecasts.
    pub(in crate::corp) fn protect_held(
        &self,
        site: &Server,
        price: i64,
        denial: bool,
        toll: i64,
    ) -> Option<bool> {
        let run = self.view.run.as_ref()?;
        if !self.shared_hard_policy()
            || self.steal_once(false)
            || self.opponent.is_none()
            || !matches!(site.id.as_str(), "rd" | "hq")
            || !site.root_slots().is_empty()
            || site.ice.len() != 1
            || run.source.is_some()
            || run.no_access
            || run.no_spend
            || run.no_steal
            || site.id == "hq" && self.hq_income()
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            || self.purchasable_breach(site)?.1 > 0.
        {
            return None;
        }
        let mut held = self.hand.iter().filter(agenda);
        let target = held.next()?;
        let second = held.next();
        if held.next().is_some() {
            return None;
        }
        let room = self.scoring_wall_room()?;
        let pair = self.joint_goal(site, room, target, false, 1.)?;
        let line = Line {
            central: None,
            wall: self.installed_wall(room)?,
            stage: false,
            funds: Budget::new(self.credits, 0),
            funding: lane::Funding {
                can_play: true,
                ..Default::default()
            },
            removed: 0,
        };
        let probe = Probe {
            price,
            through: if denial { 0. } else { 1. },
            crossing: Some(Commitment {
                clicks: (self.runner_turn_clicks() - self.view.runner.clicks).max(0),
                ..Commitment::passage(toll, run.credits, self.runner_accounts(site).ordinary)
            }),
            repeated: Default::default(),
        };
        let mut prices = Prices::default();
        let mut decision = self.joint_price(pair, line, Some(probe), &mut prices)?;
        // The same two opportunities considered when placing ice
        // survive until the live decision. Paying can block one score
        // without blocking a different one from the same hand.
        if let Some(p) = second.filter(|p| p.id != target.id) {
            let reverse = self.joint_goal(site, room, p, false, 1.)?;
            decision = decision.or(self.joint_price(reverse, line, Some(probe), &mut prices)?);
        }
        // Preserve ordinary rez policy unless a positive, executable
        // score can change the comparison.
        (decision.quiet > 0. && decision.pass > decision.pay?).then_some(false)
    }

    fn scoring_wall_room(&self) -> Option<&Server> {
        self.view
            .servers
            .iter()
            .filter(|s| remote(s) && install::vacant(s) && !s.ice.is_empty())
            .filter(|s| s.ice.iter().all(|p| self.simple_wall(p)))
            .max_by_key(|s| {
                (
                    self.guard(s, self.credits).stop,
                    s.ice.len(),
                    Reverse(s.ice.iter().map(defense::fee).sum::<i64>()),
                )
            })
    }
    fn simple_wall(&self, p: &Seen) -> bool {
        p.rezzed || rules(p).is_some_and(|d| d.rez_cost.is_none()) && self.payable_layer(p, 0)
    }
}

impl Seat<'_> {
    fn installed_wall<'a>(&self, site: &'a Server) -> Option<Wall<'a>> {
        let ice = site.ice.first()?;
        let rez = self.protection_price(site, Layer::Current);
        Some(Wall {
            ice,
            buy: None,
            rez,
        })
    }

    pub(in crate::corp) fn compare_joint(
        &self,
        ranks: &[f64],
        first: usize,
    ) -> Option<(usize, f64)> {
        let acts = &self.view.offers;
        let a = &acts[first];
        let side = self.deferred_install(a);
        let room_name = a.server.as_deref().filter(|_| side.is_none());
        let is_center = matches!(room_name, Some("hq" | "rd"));
        if !self.shared_hard_policy()
            || self.steal_once(false)
            || self.opponent.is_none()
            || self.own.is_none()
            || self.clicks == 0
            || self.view.corp.deck < 1
            || self
                .view
                .corp
                .distinct_actions
                .is_some_and(|a| a.restricted)
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
            || !(side.is_some()
                || self.joint_income(a)
                || a.kind == OfferKind::Play
                    && printed(a).is_some_and(|f| matches!(f.kind, Kind::Ice | Kind::Agenda)))
            || room_name == Some("archives")
        {
            return None;
        }
        let room = if !is_center && let Some(name) = room_name {
            self.server(name)
        } else {
            self.scoring_wall_room().unwrap_or(&self.new_server)
        };
        if !install::vacant(room)
            || side.is_some()
                && room.ice.is_empty()
                && (self.clicks == 1
                    || self
                        .view
                        .corp
                        .active_identity
                        .and_then(definition)
                        .is_some_and(|d| {
                            d.modifiers
                                .iter()
                                .any(|m| matches!(m, Modifier::RemoteLimit(_)))
                        }))
        {
            return None;
        }
        if room.ice.is_empty()
            && !self
                .hand
                .iter()
                .any(|p| printed(p).is_some_and(|p| p.kind == Kind::Ice))
        {
            return None;
        }
        let width = |site: &Server| {
            site.root_slots().is_empty() && site.ice.iter().all(|ice| self.simple_wall(ice))
        };
        let central = if is_center {
            self.server(room_name?)
        } else {
            ["hq", "rd"]
                .into_iter()
                .map(|id| self.server(id))
                .filter(|site| width(site))
                .filter_map(|site| Some((self.central_prizes(site, 0, 0, None)?.total, site)))
                .max_by(|a, b| a.0.total_cmp(&b.0))?
                .1
        };
        if !width(central) {
            return None;
        }
        let other = self.server(if central.id == "hq" { "rd" } else { "hq" });
        let check_other = width(other);
        let remaining = self.installed_wall(other);

        let opportunity = |i: usize| {
            let offer = &acts[i];
            legal(offer)
                && offer.kind == OfferKind::Play
                && offer.click_cost <= 1
                && cost(offer) == 0
                && agenda(offer)
                && offer
                    .server
                    .as_deref()
                    .is_some_and(|s| std::ptr::eq(self.server(s), room))
        };
        let stage = (0..acts.len())
            .filter(|&i| opportunity(i))
            .max_by(|&i, &j| priority(ranks, first, i, j));
        let prospect;
        let (target, chance) = if let Some(i) = stage {
            (
                self.hand
                    .iter()
                    .find(|p| Some(&p.uid) == acts[i].card.as_ref())?,
                1.,
            )
        } else {
            if self.hand.iter().any(agenda) {
                return None;
            }
            prospect = self.lane_draws()?.into_iter().next()?;
            (&prospect.0, prospect.1)
        };
        let primary = self.joint_goal(central, room, target, stage.is_none(), chance)?;
        // Each order leaves a different prize in HQ. Compare at most
        // two distinct prints, carrying the first score's proceeds
        // into the second. Reuse quotes for the same site and target.
        let reverse = primary.next.filter(|p| p.id != target.id).and_then(|p| {
            let i = (0..acts.len())
                .find(|&i| acts[i].card.as_ref() == Some(&p.uid) && opportunity(i))?;
            let mut pair = self.joint_goal(central, room, p, false, 1.)?;
            pair.next = Some(target);
            Some((Some(i), pair))
        });
        let mut prices = Prices::default();
        let mut base = None::<f64>;
        let mut best = None::<(f64, bool, Reverse<usize>)>;
        let mut viable = false;
        let mut incumbent = None;
        let mut defended = None;
        for (stage, pair) in std::iter::once((stage, primary)).chain(reverse) {
            self.paired_steps(ranks, first, stage, pair, side, |index, line| {
                let Some(choice) = self.joint_price(pair, line, None, &mut prices) else {
                    return;
                };
                let mut value = choice.value();
                if check_other {
                    // Installing two non-agendas can concentrate
                    // the lone prize in HQ while defending R&D.
                    let attack = Pair {
                        central: other,
                        ..pair
                    };
                    let response = Line {
                        central: remaining,
                        ..line
                    };
                    if let Some(next) = self.joint_price(attack, response, None, &mut prices) {
                        value = self.paired_denial(
                            pair,
                            line,
                            other,
                            remaining,
                            [&choice, &next],
                            &mut prices,
                        );
                        // With no priced score, we cannot value what
                        // it costs to postpone staging or a new wall.
                        // Compare central plans on the same exposure
                        // and measure how much each optional rez adds.
                        if !line.stage && line.wall.buy.is_none() {
                            let size = self.reply_hq_size(self.hand.len() - line.removed);
                            let saved = (value - choice.pass.min(next.pass)).max(0.);
                            if index == first {
                                let key = (value, saved, size);
                                if incumbent.is_none_or(|k| key > k) {
                                    incumbent = Some(key);
                                }
                            } else if saved > 0. {
                                let key = (value, saved, Reverse(index), size);
                                if defended.is_none_or(|k| key > k) {
                                    defended = Some(key);
                                }
                            }
                        }
                    }
                }
                viable |= choice.quiet > 0.;
                if index == first {
                    base = Some(base.map_or(value, |v| v.max(value)));
                }
                let key = (value, index == first, Reverse(index));
                if best.is_none_or(|k| key > k) {
                    best = Some(key);
                }
            });
        }
        if !viable {
            // Credit only the *additional* denial over the best
            // incumbent defense. Earning while already able to rez
            // must not borrow the value of that same rez again.
            let (_, prior, before) = incumbent?;
            let (value, saved, Reverse(index), after) = defended?;
            let gain = (value - base?).min(saved - prior);
            return (before == after && gain > 0.).then_some((index, gain));
        }
        let (value, _, Reverse(index)) = best?;
        // After a score the rollout may already have priced the
        // next three draws, including a defense rebuilt with an
        // accelerator's spare click. One probe on the static hand
        // cannot overturn that comparison of these same actions.
        if opportunity(index) && index != first && self.next_window(index) == Some(first) {
            return Some((first, 0.));
        }
        // An explicitly priced tie must not be overturned by quoting
        // a wall again as though it had the entire bank to itself.
        Some((index, value - base?))
    }
}
