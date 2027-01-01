//! Price completion of the approach separately from getting through ice.
//! Only settled outcomes can fund a later run. Suspended choices carry the
//! observed copy handle, never the position of an answer in a menu.
use super::*;
mod charging;
use crate::intent::Payment;
use trace7_rules::cards::{ApproachOffer, reactions::RunFacts};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Stop,
    Jack,
    Access,
    Reward,
}

#[derive(Clone)]
struct Arrival<'a> {
    route: Route<'a>,
    kind: End,
    success: Option<&'a str>,
    at_end: i64,
    tags: i64,
    choices: Vec<(String, Payment)>,
}

impl<'a> Arrival<'a> {
    fn new(route: &Route<'a>, kind: End) -> Self {
        Self {
            route: route.clone(),
            kind,
            success: None,
            at_end: route.instruction().map_or(0, |p| i64::from(p.gain_after)),
            tags: 0,
            choices: Vec::new(),
        }
    }

    fn close(mut self) -> Option<Route<'a>> {
        let r = &mut self.route;
        let s = r.actor;
        if self.kind == End::Jack {
            let (gain, damage) = s.jack_effects();
            r.left.hand -= damage;
            r.left.cash += gain;
        }
        r.left.hand -= routes::exit_damage(r.via).against(s, r.left.hand).cards;
        if r.left.hand < 0 {
            return None;
        }
        if let Some(server) = self.success {
            r.carry.visits.push((server, self.kind));
            let central = matches!(server, "hq" | "rd" | "archives");
            for tool in &mut r.tools {
                tool.virus += boundary::virus_on_success(tool.face, central);
            }
            if server == "hq" {
                for p in s
                    .view
                    .servers
                    .iter()
                    .flat_map(|site| site.root_contents())
                    .filter(|p| p.rezzed && !p.suppressed)
                {
                    if p.id.is_some_and(|id| {
                        effects(id, Event::SuccessfulHq).any(|e| matches!(e, Effect::TrashSelf))
                    }) {
                        r.disappeared.push(&p.uid);
                    }
                }
            }
        } else if matches!(self.kind, End::Jack | End::Stop) {
            r.carry.visits.push((&r.site.id, self.kind));
        }
        if matches!(self.kind, End::Reward | End::Access) {
            if let Some(rule) = r.via.and_then(definition) {
                let run = RunFacts {
                    via: r.via,
                    successful: self.success.is_some(),
                };
                for step in rule.run_effects(Event::OwnRunEnded, run, 0) {
                    if let Effect::InstallReverse(reverse) = step {
                        let endowment = effects(reverse, Event::Installed)
                            .filter_map(|e| match e {
                                Effect::Load(n) => Some(i64::from(n)),
                                _ => None,
                            })
                            .sum::<i64>();
                        r.carry.breaker_bank.load(reverse, endowment);
                    }
                }
            }
        }
        r.leave();
        r.left.cash += self.at_end;
        Some(self.route)
    }

    /// Even after paying for the access, finishing must strictly beat
    /// jacking out, with no additional exposure in the other balances.
    fn beats_jack(&self, jack: &Self, through: Resources) -> bool {
        let (gain, _) = self.route.actor.jack_effects();
        matches!(self.kind, End::Access | End::Reward)
            && jack.kind == End::Jack
            && self.tags == 0
            && through.cash + self.at_end > jack.route.left.cash + gain + jack.at_end
            && through.hand >= jack.route.left.hand
            && through.clicks >= jack.route.left.clicks
            && jack.route.left.temporary - through.temporary
                <= self
                    .route
                    .actor
                    .view
                    .run
                    .as_ref()
                    .map_or(self.route.actor.view.corp.bad_pub, |r| r.credits)
    }

    fn arrive(mut self, out: &mut Vec<Self>) {
        self.kind = End::Access;
        let r = &mut self.route;
        let s = r.actor;
        let alternate = r
            .via
            .and_then(|id| s.alternate(id))
            .filter(|path| path.entry.id() == r.site.id);
        let server = alternate.map_or(r.site.id.as_str(), |path| path.success.id());
        if s.success_blocked(server) || (r.transient && s.projected_success().is_none()) {
            // The approach was paid. Access survives, but neither side
            // fires success effects and first-success rewards remain live.
            out.push(self);
            return;
        }
        let hit = s.success_hit(s.server(server));
        if hit > r.left.hand && !s.flatline_blocked() {
            return;
        }
        r.left.hand = (r.left.hand - hit).max(0);
        self.success = Some(server);
        let first = !r.carry.successes().any(|name| name == server)
            && !s.memory.runs.reached_server(server)
            && !s.view.central_runs.iter().any(|n| n == server);
        let central = |n: &str| matches!(n, "hq" | "rd" | "archives");
        let swing = s.success_swing(server, r.via, r.left.corp);
        self.tags += swing.tags;
        r.left.corp -= swing.lost;
        r.left.cash += swing.gained
            + s.successful_run_income(server)
            + routes::success_income_at(r.via, s.server(server).ice.len());
        if r.carry.successes().next().is_none() {
            let (draw, gain) = s.first_success_bonus();
            r.left.cash += gain;
            r.left.hand += draw.min(s.view.runner.deck);
        }
        if first && server == "hq" {
            r.left.cash += s.first_hq_income();
        }
        if central(server) && !r.carry.successes().any(central) && s.view.central_runs.is_empty() {
            let run = RunFacts {
                via: r.via,
                successful: true,
            };
            for p in s.view.runner.other.iter().filter(|p| !p.suppressed) {
                let (Some(rule), Ok(balance)) = (rules(p), p.counters.credit.try_into()) else {
                    continue;
                };
                for step in rule.run_effects(Event::FirstCentralSuccess, run, balance) {
                    match step {
                        Effect::Take(amount) => r.left.cash += i64::from(amount),
                        Effect::FlipTo(id) => r.carry.flipped = Some((p.uid.as_str(), id)),
                        _ => {}
                    }
                }
            }
        }
        if let Some(run) = r.instruction() {
            self.at_end += i64::from(run.gain_after_success);
        }
        if let Some(path) = alternate
            && !r.pay(s.alternate_trace(path, r.left.corp))
        {
            return;
        }
        if first && let Some(n) = s.breach_reward(server) {
            self.at_end += n;
            self.kind = End::Reward;
        } else if let Some(offer @ drain::Drain::Take { .. }) = drain::Drain::from_source(r.via)
            && let Some(source) = r.source
        {
            let take = offer.outcome(r.left.corp, 0);
            let mut reward = self.clone();
            reward.kind = End::Reward;
            reward.route.left.corp -= take.lost;
            reward.at_end += take.gained;
            reward.tags += take.tags;
            out.push(reward);
            self.choices.push((source.to_owned(), Payment::Breach));
        }
        out.push(self);
    }
}

#[derive(Clone, Default)]
pub(super) struct Carry<'a> {
    visits: Vec<(&'a str, End)>,
    flipped: Option<(&'a str, PrintId)>,
    pub(super) breaker_bank: AbilityFunds,
    pub(super) funds: crate::accounts::Visits<'a>,
}

impl<'a> Carry<'a> {
    pub(super) fn successes(&self) -> impl Iterator<Item = &str> {
        self.visits
            .iter()
            .filter_map(|&(name, end)| matches!(end, End::Reward | End::Access).then_some(name))
    }

    pub(super) fn funded(breaker_bank: AbilityFunds, funds: crate::accounts::Visits<'a>) -> Self {
        Self {
            breaker_bank,
            funds,
            ..Self::default()
        }
    }
}

impl<'a> Route<'a> {
    fn arrivals(&self) -> Vec<Arrival<'a>> {
        if self.stopped {
            return vec![Arrival::new(self, End::Stop)];
        }
        let mut out = vec![Arrival::new(self, End::Jack)];
        if self.ahead > 0 {
            return out;
        }
        let mut branches = vec![Arrival::new(self, End::Access)];
        let reached = self
            .actor
            .redirected(&self.site.id, self.via)
            .map_or(self.site, |server| self.actor.server(server.id()));
        for root in reached
            .root_contents()
            .filter(|p| p.rezzed && !p.suppressed)
        {
            let Some(offer) = rules(root).and_then(|d| d.approach_offer()) else {
                continue;
            };
            let (fee, clicks) = match offer {
                ApproachOffer::Corp { credits, cards } => {
                    if self.left.corp >= i64::from(credits) && self.left.hq >= usize::from(cards) {
                        return out;
                    }
                    continue;
                }
                ApproachOffer::Runner { credits, clicks } => {
                    (i64::from(credits), i64::from(clicks))
                }
                ApproachOffer::AdvancedIce(n) => (
                    i64::from(n)
                        * reached
                            .ice
                            .iter()
                            .filter(|p| p.counters.advancement > 0)
                            .count() as i64,
                    0,
                ),
            };
            if fee == 0 {
                continue;
            }
            // An order involving multiple distinct tolls is itself a
            // decision. Reprice at the prompt instead of assuming its order.
            if branches.iter().any(|leg| !leg.choices.is_empty()) {
                return out;
            }
            let mut next = Vec::new();
            for mut leg in branches {
                let left = leg.route.left;
                let prefer_cash = self.actor.pay_approach_toll(
                    reached,
                    fee,
                    clicks,
                    left.clicks,
                    left.cash,
                    left.temporary,
                );
                let spend = if clicks > 0 && left.clicks >= clicks {
                    let mut t = leg.clone();
                    t.route.left.clicks -= clicks;
                    t.choices.push((root.uid.clone(), Payment::Clicks(clicks)));
                    Some(t)
                } else {
                    None
                };
                let pay = leg.route.pay(fee).then(|| {
                    leg.choices.push((root.uid.clone(), Payment::Credits(fee)));
                    leg
                });
                next.extend(
                    if prefer_cash {
                        [pay, spend]
                    } else {
                        [spend, pay]
                    }
                    .into_iter()
                    .flatten(),
                );
            }
            branches = next;
        }
        for leg in branches {
            leg.arrive(&mut out);
        }
        out
    }
}

impl Seat<'_> {
    pub(crate) fn jack_effects(&self) -> (i64, i64) {
        let income = self
            .rig()
            .filter(|p| !p.suppressed)
            .map(|p| routes::gain_on(p.ability_print(), Event::JackedOut))
            .sum();
        let damage = self
            .view
            .corp
            .scored
            .iter()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .flat_map(|id| effects(id, Event::JackedOut))
            .filter_map(|e| match e {
                Effect::Damage(_, n) => Some(i64::from(n)),
                _ => None,
            })
            .sum();
        (income, damage)
    }
    pub(crate) fn completion_choices(&self) -> Option<Vec<(String, Payment)>> {
        let r = self.view.run.as_ref()?;
        if self.corp() || r.no_access || r.ice_ahead > 0 {
            return None;
        }
        let site = self.server(&r.server);
        if !site
            .root_contents()
            .any(|p| p.rezzed_text().and_then(|d| d.approach_offer()).is_some())
            && drain::Drain::from_source(r.source).is_none()
        {
            return None;
        }
        let route = Route::launch(self, site, r.source)?;
        let options = route.arrivals();
        let mut access = options.iter().find(|x| x.kind == End::Access)?.clone();
        let budget = access.route.left;
        if self.unproductive_toll(site, budget.cash + budget.temporary) {
            return None;
        }
        // Paying the approach does not commit us to either result.
        // Price the actual offer and tag reply after success triggers.
        if options.iter().any(|x| x.kind == End::Reward) {
            access.choices.retain(|(_, p)| *p != Payment::Breach);
        }
        Some(access.choices)
    }
    pub(crate) fn payout_beats_jack(&self, site: &Server) -> bool {
        let Some(r) = Route::launch(self, site, None) else {
            return false;
        };
        let options = r.arrivals();
        let Some(jack) = options.iter().find(|x| x.kind == End::Jack) else {
            return false;
        };
        options.iter().any(|end| {
            end.kind == End::Reward
                && end.beats_jack(jack, end.route.left)
                && end.clone().close().is_some()
        })
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod central {
    use super::*;
    use crate::tests::pilot::Pilot;
    use serde_json::json;
    use trace7_rules::id;

    // centralRoutes:11
    #[test]
    fn alternate_success_faces_the_trace_but_a_replaced_breach_does_not() {
        for (via, entry, pile, blocked) in [
            ("sneakdoor_beta", "archives", "hq", true),
            ("beatriz_friere_gonzalez", "hq", "rd", false),
        ] {
            let mut p = Pilot::open(json!({"side":"runner","clicks":if blocked{1}else{3},
                "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,
                    "deck":vec!["hedge_fund";8]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":2,"deck":vec!["sure_gamble";8]},
                "rig":[via],
                "servers":[{"id":pile,"root":[{"id":"ash_2x3zb9cy","rezzed":true}],"ice":["ice_wall"]}]
            }));
            p.until_action();
            let mut prize = p.game.corp.deck.pop().unwrap();
            prize.id = id("project_atlas").unwrap();
            if pile == "hq" {
                p.game.corp.hand.push(prize);
            } else {
                p.game.corp.deck.insert(0, prize);
            }
            p.opponent = List::from([
                (id("project_atlas").unwrap(), 1),
                (id("ice_wall").unwrap(), 1),
                (id("ash_2x3zb9cy").unwrap(), 1),
                (id("hedge_fund").unwrap(), 7),
            ]);
            let v = p.observe();
            let actor = Seat::new(&v, &p.memory, p.context());
            let via = id(via).unwrap();
            let choice = v
                .offers
                .iter()
                .find(|a| a.id == Some(via) && a.kind == OfferKind::Ability)
                .unwrap();
            let route = Route::launch(&actor, actor.server(entry), Some(via)).unwrap();
            let attack = contest::Attack {
                value: 0,
                budget: route.left.cash,
                grip: route.left.hand,
                tax: 0,
                entry: routes::Entry {
                    event: None,
                    clicks: route.left.clicks,
                    cash: route.left.cash,
                    setup: preparation::Step::default(),
                    pending_install: false,
                },
            };
            let path = actor.alternate(via).unwrap();
            assert_eq!(path.breach.id(), pile);
            assert_eq!(
                actor.alternate_access_chance(path, attack),
                Some(if blocked { 0. } else { 1. })
            );
            assert_eq!(
                route.arrivals().iter().any(|a| a.kind == End::Access),
                !blocked
            );
            assert_eq!(actor.offered_route(choice, entry) > 0, !blocked);
            if blocked {
                assert_ne!(p.pick().id, Some(via));
            }
        }
    }
}
