//! A run forecast follows public ice and the acting player's known
//! resources. A branch spends a private copy of the balances. No
//! hypothetical choice changes the underlying observation or memory.
use super::*;
use crate::encounter::hq_rez;
use trace7_rules::cards::{CorpEffect, Event, effects};

pub(super) fn click_refund(d: &Definition) -> Option<(i64, u8)> {
    d.ai.iter().find_map(|h| match *h {
        Hint::PassClicks { gain, keep_through } => Some((i64::from(gain), keep_through)),
        _ => None,
    })
}

mod arrival;
mod costs;
pub(super) mod encounters;
mod quote;
mod responses;
mod restoration;

pub(super) fn installs_during_passage(site: &Server) -> bool {
    site.ice.iter().any(|ice| {
        ice.rezzed
            && ice
                .subs
                .iter()
                .any(|row| row.effect.install_from.is_some() && row.effect.ice_only.is_none())
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Resources {
    cash: i64,
    temporary: i64,
    clicks: i64,
    hand: i64,
    corp: i64,
    hq: usize,
}

impl Resources {
    fn at_access(self) -> access::Funding {
        access::Funding {
            cash: self.cash,
            temporary: self.temporary,
            cards: self.hand,
            ..Default::default()
        }
    }
}

#[derive(Clone)]
struct Account<'a> {
    face: &'a Seen,
    power: i64,
    virus: i64,
    prior: Option<usize>,
    changed: bool,
}

#[derive(Clone)]
pub(super) struct Route<'a> {
    moved: Vec<restoration::Shift<'a>>,
    actor: &'a Seat<'a>,
    carry: arrival::Carry<'a>,
    site: &'a Server,
    via: Option<PrintId>,
    source: Option<&'a str>,
    left: Resources,
    ahead: usize,
    encounters: u16,
    encounter_tags: routes::EncounterTags,
    unbroken: bool,
    gains: u8,
    used_basic: bool,
    tools: Vec<Account<'a>>,
    increases: Increases,
    disappeared: Vec<&'a str>,
    exposed: Vec<(usize, PrintId)>,
    lock: Option<&'static str>,
    stopped: bool,
    hq_unknown: bool,
    hq_returns: usize,
    transient: bool,
    first_leg: bool,
    pass_hit: bool,
}

impl<'a> Route<'a> {
    pub(super) fn launch(
        actor: &'a Seat<'a>,
        site: &'a Server,
        via: Option<PrintId>,
    ) -> Option<Self> {
        Self::open(actor, site, via, planning::Spend::default())
    }

    fn open(
        actor: &'a Seat<'a>,
        site: &'a Server,
        via: Option<PrintId>,
        setup: planning::Spend,
    ) -> Option<Self> {
        let view = actor.view;
        let live = view.run.as_ref();
        let notes = &view.runner.passage;
        if live.is_some_and(|r| r.server != site.id) {
            return None;
        }
        let accounts = actor.runner_accounts(site);
        let held = accounts.program;
        let mut route = Self {
            moved: vec![],
            carry: arrival::Carry::funded(
                held,
                crate::accounts::Visits::new(
                    actor.run_funds(),
                    live.filter(|r| !r.no_spend).map(|_| site.id.as_str()),
                ),
            ),
            actor,
            site,
            via: live.and_then(|r| r.source).or(via),
            source: live.and_then(|r| r.source_handle.as_deref()),
            left: Resources {
                cash: actor.credits - setup.credits,
                // A live run may also have money issued by its source.
                temporary: live.map_or(0, |r| r.credits + accounts.ordinary),
                clicks: actor.clicks - setup.clicks,
                hand: actor.hand.len() as i64 - setup.cards,
                corp: actor.opening_bank(),
                hq: view.corp.hand_size,
            },
            ahead: live.map_or(site.ice.len(), |r| r.ice_ahead),
            encounters: notes.encounters,
            encounter_tags: routes::EncounterTags::default(),
            unbroken: true,
            gains: notes.click_gains,
            used_basic: false,
            disappeared: Vec::new(),
            exposed: Vec::new(),
            lock: None,
            stopped: false,
            hq_unknown: false,
            hq_returns: 0,
            transient: live.is_some(),
            increases: Increases::default(),
            first_leg: true,
            pass_hit: false,
            tools: actor
                .rig()
                .filter(|p| !p.suppressed)
                .map(|face| Account {
                    face,
                    power: face.counters.power,
                    virus: face.counters.virus,
                    prior: None,
                    changed: false,
                })
                .collect(),
        };
        if live.is_none() {
            route.start(true)?;
        }
        Some(route)
    }

    fn start(&mut self, first: bool) -> Option<()> {
        let view = self.actor.view;
        let mut clicks = 1;
        let mut cash = 0;
        if let Some(source) = self.via
            && source.card().kind != Kind::Event
            && let Some(alt) = self.actor.alternate(source)
            && alt.entry.id() == self.site.id
        {
            let tool = self
                .actor
                .rig()
                .find(|p| p.id == Some(source) && !p.suppressed)?;
            self.source = Some(&tool.uid);
            clicks = alt.clicks;
        } else if let Some(source) = self.via {
            let paid = view
                .focus
                .as_ref()
                .filter(|p| p.id == Some(source) && view.phase == "choice");
            let piece = paid.or_else(|| self.actor.hand.iter().find(|p| p.id == Some(source)))?;
            self.source = Some(&piece.uid);
            if paid.is_some() {
                clicks = 0;
            } else {
                let offered = view
                    .offers
                    .iter()
                    .find(|a| a.kind == OfferKind::Play && a.card.as_ref() == Some(&piece.uid));
                let price =
                    offered.map_or_else(|| i64::from(source.card().cost.unwrap_or_default()), cost);
                let payment = self.actor.event_payment(source, price);
                cash = payment.pool;
                // The event precedes the run. Only a flexible sponsor can
                // have paid here, even if a narrower holder funds the ice.
                if payment.shared > 0 {
                    let spent = self.actor.event_sponsors(payment.shared);
                    cash += self.carry.funds.accounts.purchase(&spent);
                }
                clicks = offered.map_or_else(
                    || {
                        crate::play_clicks(source)
                            - definition(source)
                                .and_then(|d| d.play_runs().next())
                                .map_or(0, |step| i64::from(step.click_refund()))
                    },
                    runs::entry_clicks,
                );
                self.left.hand -= 1 + definition(source)?.additional_grip_cost() as i64;
                clicks -= self.actor.memory.runs.event_refund(view, self.via);
            }
            if let Some(run) = self.instruction() {
                self.left.temporary += i64::from(run.credits);
            }
        }
        let (entry, extra) = match self.via {
            Some(id) => runs::card_fees(view, self.site, id, first),
            None => runs::entry_fees(view, self.site, first, !self.used_basic),
        };
        cash += entry;
        clicks += extra;
        if self.via.is_none() {
            if first
                && let Some(offered) = view.offers.iter().find(|a| {
                    a.kind == OfferKind::Run && a.server.as_deref() == Some(self.site.id.as_str())
                })
            {
                cash = cash.max(cost(offered));
                clicks = clicks.max(offered.click_cost);
            }
            self.used_basic = true;
        }
        self.left.temporary += view.corp.bad_pub;
        self.left.temporary += self
            .carry
            .funds
            .enter(&self.site.id, &mut self.carry.breaker_bank);
        self.left.cash -= cash;
        self.left.clicks -= clicks;
        (self.left.cash >= 0 && self.left.clicks >= 0 && self.left.hand >= 0).then_some(())
    }

    fn leave(&mut self) {
        self.carry
            .funds
            .leave(&mut self.left.temporary, &mut self.carry.breaker_bank);
    }

    fn retry(&self) -> Option<Self> {
        self.follow_up(self.site)
    }

    pub(super) fn at_access(&self) -> (access::Funding, i64) {
        (self.left.at_access(), self.left.clicks)
    }

    /// Only the remaining resources after the actual sample may pay
    /// for a return. Settle any spent holders before opening that run.
    pub(super) fn after_sample(&self, funds: access::Funding, clicks: i64) -> Option<Self> {
        let mut paid = self.clone();
        paid.left.cash = funds.cash;
        paid.left.temporary = funds.temporary;
        paid.left.clicks = clicks;
        paid.left.hand = funds.cards;
        paid.repeat_route(2)
    }

    /// The first approach may already be at access. A later stop
    /// invalidates the sequence even if a scalar estimate would fit.
    pub(super) fn repeat_route(mut self, visits: usize) -> Option<Self> {
        for i in 0..visits {
            if i > 0 {
                self = self.retry()?;
            }
            while self.ahead > 0 {
                self = self.step(None).into_iter().next().filter(|p| !p.stopped)?;
            }
        }
        Some(self)
    }

    fn follow_up(&self, site: &'a Server) -> Option<Self> {
        let mut route = self.clone();
        route.site = site;
        route.via = None;
        route.source = None;
        route.transient = false;
        route.increases.next_run();
        route.first_leg = false;
        route.leave();
        route.stopped = false;
        route.ahead = site.ice.len();
        route.encounters = 0;
        route.encounter_tags.next_run();
        for account in &mut route.tools {
            account.prior = None;
        }
        route.start(false)?;
        Some(route)
    }

    fn bypass(&mut self) -> bool {
        let Some(rule) = self.via.and_then(definition) else {
            return false;
        };
        let threat = self
            .actor
            .view
            .corp
            .points
            .max(self.actor.view.runner.points);
        let encounter = usize::from(self.encounters);
        if rule
            .run_notes
            .automatic_bypass(encounter, self.ahead == 1, threat)
        {
            return true;
        }
        let Some(limit) = rule.run_notes.bypass_limit(encounter, threat) else {
            return false;
        };
        let cost = limit.click_prompt.map_or(0, |(n, _)| i64::from(n));
        if cost > self.left.clicks {
            return false;
        }
        self.left.clicks -= cost;
        true
    }

    fn pay_layer(&mut self, cost: LayerCost) -> bool {
        cost.pay_from(
            &mut self.left.cash,
            &mut self.left.temporary,
            &mut self.carry.breaker_bank,
        )
        .is_some()
    }

    fn pay(&mut self, price: i64) -> bool {
        self.pay_layer(LayerCost::paid().with_pool(price))
    }

    fn pass(&mut self, ice: &'a Seen) {
        if !self.pay(tolls::passing(self.site)) {
            self.stopped = true;
            return;
        }
        let hit = if ice.rezzed {
            tolls::layer_damage(ice)
        } else {
            self.exposed
                .iter()
                .find(|(i, _)| *i + 1 == self.ahead)
                .map_or(0, |(_, id)| tolls::pass_hit(*id))
        };
        self.left.hand -= self.actor.pass_loss(hit, &mut self.pass_hit);
        if self.left.hand < 0 {
            self.stopped = true;
            return;
        }
        self.ahead -= 1;
        for p in &ice.hosted {
            if p.suppressed || self.disappeared.contains(&p.uid.as_str()) {
                continue;
            }
            self.left.cash += routes::gain_on(p.id, Event::HostPassed);
            if let Some((gain, keep_through)) = rules(p).and_then(click_refund) {
                self.left.clicks += gain;
                self.gains = self.gains.saturating_add(1);
                if self.gains > keep_through {
                    self.disappeared.push(&p.uid);
                    self.left.hand += 1;
                }
            }
        }
    }
}

impl Seat<'_> {
    /// A per-run quote cannot multiply a one-shot counter supply by
    /// the number of runs. Carry the actual remaining balances forward.
    pub(super) fn can_repeat_layers(&self, site: &Server, visits: usize) -> bool {
        if visits < 2
            || site.ice.is_empty()
            || !self.rig().any(|p| {
                rules(p).is_some_and(|d| d.breaker.is_some())
                    && (p.counters.power > 0
                        || p.counters.virus > 0
                        || retention::Ending::of(p) != retention::Ending::Keep)
            })
        {
            return true;
        }
        let Some(route) = Route::launch(self, site, None) else {
            return true;
        };
        route.repeat_route(visits).is_some()
    }

    /// Fund each launch separately and carry consumable breakers across
    /// the runs. For a pre-run purchase, do not assume unrezzed ice or
    /// an active access restriction will allow passage.
    pub(super) fn access_bank_after_install(
        &self,
        site: &Server,
        cost: i64,
        setup: i64,
        visits: usize,
    ) -> Option<(access::Funding, i64)> {
        let spend = planning::Spend {
            credits: cost,
            cards: setup,
            clicks: setup,
        };
        Some(self.access_route(site, spend, visits)?.at_access())
    }

    pub(super) fn access_route<'a>(
        &'a self,
        site: &'a Server,
        setup: planning::Spend,
        visits: usize,
    ) -> Option<Route<'a>> {
        if !self.arrival_succeeds(&site.id)
            || self.view.run.is_some()
            || site.ice.iter().any(|p| !p.rezzed)
            || site.root.iter().any(|p| !p.suppressed)
        {
            return None;
        }
        Route::open(self, site, None, setup)?.repeat_route(visits)
    }

    /// Some run events spend an additional click only when a second
    /// encounter actually begins. An unrezzed layer can never consume
    /// that bypass if the Corp cannot pay for it.
    pub(crate) fn bypass_remaining(&self, site: &Server) -> bool {
        self.view
            .run
            .as_ref()
            .and_then(|r| r.source)
            .and_then(|id| self.bypass_passage(site, id))
            .is_some()
    }
    pub(super) fn automatic_bypass(&self, via: Option<PrintId>) -> Option<PrintId> {
        self.opponent?;
        // After payment the destination picker has already moved the
        // event out of the grip. Its bypass still applies to the run.
        let source = via.or_else(|| {
            self.view.pending_run.as_ref()?;
            self.memory.runs.pending_source(self.view)
        })?;
        definition(source)?.run_notes.automatic.map(|_| source)
    }

    pub(super) fn bypass_passage(&self, site: &Server, via: PrintId) -> Option<Approach> {
        self.bypass_arrival(site, via).map(|(after, _)| after)
    }

    pub(super) fn bypass_arrival(&self, site: &Server, via: PrintId) -> Option<(Approach, usize)> {
        let notes = &definition(via)?.run_notes;
        if notes.bypasses.is_empty() && notes.automatic.is_none()
            || self.view.run.is_none() && site_tolls(site).next().is_some()
            || site
                .ice
                .iter()
                .take(
                    self.view
                        .run
                        .as_ref()
                        .map_or(site.ice.len(), |r| r.ice_ahead),
                )
                .any(|ice| !ice.rezzed && self.view.corp.credits > 0)
        {
            return None;
        }
        let mut route = Route::launch(self, site, Some(via))?;
        while route.ahead > 0 {
            route = route.step(None).into_iter().next()?;
            if route.stopped {
                return None;
            }
        }
        let after = Approach {
            unbroken: route.unbroken,
            risk: 0,
            anonymous: 0,
            discard_stop: 0.,
            clicks: route.left.clicks,
            credits: route.left.cash + route.left.temporary,
            corp_credits: route.left.corp,
            drained: 0,
            run_stealth: route.carry.breaker_bank.ordinary_stealth(),
            program_spent: (self.runner_accounts(site).program.total()
                - route.carry.breaker_bank.total())
            .max(0),
            grip: route.left.hand,
            pending_install: false,
        };
        Some((after, route.hq_returns))
    }

    fn visible_rezzed_subtype(&self, subtype: &str) -> usize {
        self.view
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .filter(|p| p.rezzed && p.ice_has_type(subtype))
            .count()
    }

    /// The Corp chooses which HQ cards to hide before access. A forced
    /// diversion leaves one return. Each live dynamic shuffle can move
    /// one card per rezzed NEXT, including those on other servers.
    pub(super) fn hq_return_capacity(&self, ice: &Seen) -> usize {
        if self.level != ARCHITECT || self.corp() || !ice.rezzed || ice.suppressed {
            return 0;
        }
        if self.break_would_divert(ice) {
            return 1;
        }
        let rows = ice
            .subs
            .iter()
            .filter(|row| row.unresolved() && row.effect.return_hq_to_rd)
            .count();
        if rows == 0 {
            return 0;
        }
        rows * self.visible_rezzed_subtype("next")
    }

    /// Quoting a complete break does not mean we will spend our reserve
    /// on it. Use the encounter decision with the funds reaching this layer.
    pub(super) fn exposed_hq_returns(
        &self,
        site: &Server,
        ice: &Seen,
        bill: Option<LayerCost>,
        wallet: impl FnOnce() -> BreakWallet,
    ) -> usize {
        let capacity = self.hq_return_capacity(ice);
        if capacity > 0
            && bill.is_some_and(|price| {
                self.covers_shuffle(
                    site,
                    ice,
                    wallet(),
                    price.breaker_print(),
                    price,
                    self.break_risk(ice) as f64 / 5.,
                )
            })
        {
            return 0;
        }
        capacity
    }

    /// A speculative steal requires the card to survive every encounter.
    /// A bypass may skip only one of several copies on the way in.
    pub(super) fn hq_returns_on_path(&self, site: &Server, via: Option<PrintId>) -> usize {
        let count = site
            .ice
            .iter()
            .map(|ice| self.hq_return_capacity(ice))
            .sum();
        if count == 0 {
            return 0;
        }
        via.and_then(|id| self.bypass_arrival(site, id))
            .map_or(count, |(_, returns)| returns)
    }
}

#[cfg(test)]
mod tests;

impl Route<'_> {
    /// A Corp payment from HQ is a hidden transfer. A remembered card
    /// may still be in hand or in Archives. Its identity cannot justify
    /// a guaranteed single access in either zone. Cycling HQ through
    /// R&D can also change the known top.
    fn single_access(&self, name: &str) -> Option<PrintId> {
        let memory = &self.actor.memory.knowledge;
        match name {
            "rd" if self.hq_returns == 0 => memory.top(),
            "hq" if !self.hq_unknown && self.left.hq == 1 => memory.known_hq().next(),
            "archives" if self.archive_size() == 1 => self.actor.view.corp.discard.first()?.id,
            _ => None,
        }
    }

    fn archive_size(&self) -> usize {
        let corp = &self.actor.view.corp;
        corp.discard.len() + corp.hand_size.saturating_sub(self.left.hq)
    }

    fn certain_finish(&self, name: &str) -> bool {
        let Some(id) = self.single_access(name) else {
            return false;
        };
        let site = self.actor.server(name);
        !self.stopped
            && crate::prizes::prize(id, name == "archives")
                .is_some_and(|n| near_win(&self.actor.view.runner, n as i64))
            && self
                .actor
                .future_steal(site, id)
                .is_some_and(|(price, clicks, damage)| {
                    price <= self.left.cash + self.left.temporary
                        && clicks <= self.left.clicks
                        && damage <= self.left.hand
                })
    }
}

impl Seat<'_> {
    /// Some defenders can pay from HQ before the first encounter,
    /// including one the Runner plans to bypass. A remembered prize
    /// no longer implies a winning hit after such a payment.
    pub(super) fn can_remove_prize(&self, site: &Server, via: Option<PrintId>) -> bool {
        if site.id != "hq"
            || self.memory.knowledge.known_hq().next().is_none()
            || site.ice.last().is_none_or(|f| f.rezzed)
        {
            return false;
        }
        let Some(route) = Route::launch(self, site, via) else {
            return false;
        };
        let outer = site.ice.last().unwrap();
        let pool = outer
            .seen_id
            .map_or_else(|| self.available_guards(), |id| List::from([(id, 1)]));
        route
            .replies(&pool)
            .filter_map(responses::Reply::payment)
            .filter(|r| !r.keep && hq_rez(r.id).is_some())
            .any(|r| {
                route
                    .step(Some(r))
                    .iter()
                    .any(|p| p.hq_unknown && !p.certain_finish("hq"))
            })
    }
}

impl Seat<'_> {
    /// Can one draw save this run from an affordable outer rez?
    /// Check the hand *after* playing the event. Use the same remaining
    /// print pool and legal rez payments as the other defensive replies.
    /// This cautious preparation only applies when one draw buys survival.
    pub(crate) fn draw_against_rez(&self, index: usize) -> Option<usize> {
        let a = &self.view.offers[index];
        let event = a.kind == OfferKind::Play;
        if !matches!(
            a.kind,
            OfferKind::Play | OfferKind::Run | OfferKind::Ability
        ) || event && rules(a).is_none_or(|d| d.has_play_restrictions())
            || self.view.runner.deck == 0
            || self.flatline_blocked()
        {
            return None;
        }
        let grip = self.hand.len() as i64 - i64::from(event);
        let last = self.clicks <= a.click_cost.max(1);
        let covered = if last {
            self.grip_after_draws(self.hand.len() as i64, 1) - i64::from(event)
        } else {
            grip + self.available_draws(1)
        };
        if covered <= grip {
            return None;
        }
        let target = if a.kind == OfferKind::Run {
            a.server.as_deref()?
        } else {
            runs::destinations(a, runs::run_plan(a)?.target)
                .max_by_key(|name| self.offered_route_cents(a, name))?
        };
        let site = self.server(target);
        // Deferring to next turn costs the opportunity to contest now.
        // Reserve it for flexible central pressure and paid rez damage.
        if last
            && (!matches!(target, "hq" | "rd")
                || a.id.is_some_and(|id| self.alternate(id).is_some()))
        {
            return None;
        }
        let outer = site.ice.last()?;
        if outer.rezzed || outer.suppressed || self.view.runner.passage.outer_ice_block {
            return None;
        }
        let draw = self
            .view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Draw && !a.secondary)?;
        let pool = self.available_guards();
        let accounts = self.runner_funds(site);
        let lethal = |a: &Offer, grip: i64, cover: i64, rez_only: bool| {
            // A regular installed run ability spends no grip card. The
            // route's event constructor expects its source in hand.
            let via =
                a.id.filter(|&id| a.kind != OfferKind::Ability || self.alternate(id).is_some());
            let route = Route::launch(self, site, via)?;
            let funds = if a.kind == OfferKind::Play {
                route.left.cash + route.left.temporary
            } else {
                accounts.ordinary - cost(a) + runs::run_plan(a).map_or(0, |p| i64::from(p.credits))
            };
            let may_die = route
                .replies(&pool)
                .filter_map(responses::Reply::payment)
                .any(|rez| {
                    let paid = responses::rez_damage(rez, self.view.corp.hand_size);
                    if rez_only && paid == 0 {
                        return false;
                    }
                    let mut ice = horizon::possible_layer(outer, rez.id, &site.id);
                    ice.strength = self.guard_strength(&ice, site);
                    ice.rezzed = true;
                    let mut hit = paid + tolls::layer_damage(&ice);
                    let skip = self
                        .automatic_bypass(a.id)
                        .is_some_and(|via| self.skips_encounter(site, &ice, via, 1));
                    if !skip {
                        hit += encounters::encounter_hit(&ice);
                        if self.unbroken_damage(&ice) > 0
                            && self
                                .funded_rows(&ice, &accounts.program)
                                .is_none_or(|price| {
                                    LayerCost::enter(&ice)
                                        .plus(price)
                                        .ordinary(&accounts.program)
                                        > funds
                                })
                            && !self.power_bypass(site, &[&ice])
                        {
                            let through = self.uncovered_row_hits(site, &ice, rez.fee, funds);
                            hit += self
                                .first_exit_hit(&ice, a)
                                .map_or(through, |out| out.min(through));
                        }
                    }
                    let loss = self.pass_loss(hit, &mut false);
                    loss > grip && loss <= cover
                });
            Some(may_die)
        };
        if !lethal(a, grip, covered, last)? || last && self.urgent_rez_race(site) {
            return None;
        }
        // Playing the event spends a grip card. Saving it can supply
        // the same cover immediately and preserve a click for a root
        // or steal cost. Compare with the event *after* the draw, with
        // its actual launch price, refund and success effects.
        if event
            && let Some((i, basic)) = self.view.offers.iter().enumerate().find(|(_, o)| {
                o.kind == OfferKind::Run && o.server.as_deref() == Some(target) && !o.secondary
            })
        {
            let prepared = Launch::Prepared(preparation::Step {
                draw: covered - grip,
                ..Default::default()
            });
            let now = self.offered_route_cents(basic, target);
            if now > 0
                && now >= self.prepared_offer(a, target, 1, prepared)
                && lethal(basic, grip + 1, i64::MAX, false) == Some(false)
            {
                return Some(i);
            }
        }
        Some(draw)
    }

    /// An outer ice can itself offer an exit before the second hit.
    /// This is a survival fallback only. Passage to the prize still
    /// costs the full sequence. Decline the shortcut when a scored
    /// card could prevent the exit or add a payment from grip.
    fn first_exit_hit(&self, ice: &Seen, a: &Offer) -> Option<i64> {
        use trace7_rules::observation::row::{Passage, Sequence};
        let first = ice.subs.first()?;
        let hit = Sequence::new(&self.view.runner).fire(first);
        if !matches!(hit.passage, Passage::Damage { jack_out: true, .. })
            || a.kind != OfferKind::Run && a.run_start().is_none_or(|step| step.run.no_jack_out)
            || self
                .view
                .corp
                .scored
                .iter()
                .filter_map(|p| p.live_text())
                .any(|d| {
                    d.triggers.iter().any(|t| t.on == Event::JackOutAttempt)
                        || d.abilities.iter().any(|a| {
                            a.effects()
                                .iter()
                                .any(|e| matches!(e, Effect::GripRunCost(_)))
                        })
                })
        {
            return None;
        }
        Some(hit.damage + self.jack_effects().1 + routes::exit_damage(a.id).cards)
    }
}
