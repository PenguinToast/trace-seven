//! Work backwards from points the Runner has actually seen. Reserve the
//! steal costs and the approach costs in the same budget. Only the first
//! legal click is committed. Reassess the position at every new menu.
use super::*;
use economy::Income;
mod bypass;
pub(super) mod dig;
mod earn;
#[cfg(test)]
mod grinder;
pub(super) mod heap;
mod install;
pub(crate) use install::InstallMove;
mod pair;
mod parameters;
pub(super) mod recycle;
mod replies;
mod reserves;
mod sequence;

pub(super) use crate::plans::budget::Spend;

#[derive(Clone, Copy, Default)]
struct Prize {
    // A steal can have a price even if it awards no immediate points.
    available: bool,
    points: i64,
    contested: i64,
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
    pub(super) fn fund_attack(&self) -> i64 {
        use trace7_rules::cards::Target;
        if self.level == APPRENTICE
            || self.clicks < 2
            || self.view.phase != "action"
            || self.view.run.is_some()
        {
            return 0;
        }
        let mut best = 0;
        // Treat a blind HQ attack as a preparation target only when one
        // access is likely to end the game. Otherwise banking a credit
        // before paying a one-credit break creates a spurious advantage
        // over making the same, already funded breach immediately.
        if self.level == ARCHITECT
            && self.opponent.is_some()
            && near_win(&self.view.runner, 3)
            && let Some(run) =
                self.view.offers.iter().find(|a| {
                    a.kind == "run" && a.server.as_deref() == Some("hq") && !a.early_answer
                })
            && self.hq_win_density(self.server("hq")) >= 1. / 3.
        {
            let now = self.offered_route(run, "hq");
            for n in 1..=2.min(self.clicks - run.click_cost) {
                let line = self.route(
                    "hq",
                    None,
                    cost(run),
                    run.click_cost,
                    None,
                    Launch::AfterCredits(n),
                ) - 10 * n;
                if line > now {
                    best = best.max(line);
                }
            }
        }
        for piece in self.hand {
            let Some(id) = piece.id else { continue };
            let card = id.card();
            if card.kind != Kind::Event || card.has_subtype("priority") {
                continue;
            }
            let fee = i64::from(card.cost.unwrap_or_default());
            let setup = self.event_payment(id, fee).pool - self.credits;
            let clicks = play_clicks(id);
            if !(1..=1 + i64::from(self.level == ARCHITECT)).contains(&setup)
                || self.clicks < setup + clicks
            {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            let Some(run) = d.play_runs().standalone() else {
                continue;
            };
            if d.has_play_restrictions()
                || !d.pay_extra.is_empty()
                || (run.gain_after == 0 && run.credits == 0 && run.rez_tax == 0)
            {
                continue;
            }
            for site in &self.view.servers {
                let central = matches!(site.id.as_str(), "hq" | "rd" | "archives");
                if central && (self.level != ARCHITECT || run.gain_after == 0)
                    || !central && !site.root.iter().any(|p| self.may_hold_agenda(p))
                    || !self.view.offers.iter().any(|o| {
                        o.kind == "run"
                            && o.server.as_deref() == Some(site.id.as_str())
                            && !o.early_answer
                    })
                {
                    continue;
                }
                match run.target {
                    Target::Any => (),
                    Target::Remote if !central => (),
                    t if runs::attacks(t, &site.id) => (),
                    Target::Protected if !site.ice.is_empty() => (),
                    Target::WithUnrezzedIce if site.ice.iter().any(|p| !p.rezzed) => (),
                    _ => continue,
                }
                let mut arrival = None;
                let line = route_rank(self.quote_route(
                    &site.id,
                    Some(id),
                    fee,
                    clicks + setup,
                    Some(run),
                    Launch::AfterCredits(setup),
                    central.then_some(&mut arrival),
                ));
                if central {
                    // Funding a central must earn more than banking.
                    // Playing the event spends a grip card. Only the
                    // clicks left after setup and passage can replace it.
                    let Some(visit) = arrival else { continue };
                    if site.ice.iter().any(|p| !p.rezzed)
                        || site.root.iter().any(|p| p.print().is_none())
                        || visit.wallet.cash + visit.income <= self.credits + setup + clicks
                    {
                        continue;
                    }
                    let event = Offer {
                        kind: "play",
                        id: Some(id),
                        card: Some(piece.uid.clone()),
                        ..Default::default()
                    };
                    let even = crate::plans::Value::new(0.);
                    if self.arrival_value(&event, &visit, even, false, 0) < even {
                        continue;
                    }
                }
                // The TS planner charges 0.95 for setup and 1 for an extra
                // basic click. Route priorities are in tenths of a point.
                best = best.max(line - 10 * setup);
            }
        }
        best
    }

    pub(crate) fn future_steal(&self, site: &Server, id: PrintId) -> Option<(i64, i64, i64)> {
        let (spend, _) = self.steal_terms(site, id)?;
        Some((spend.credits, spend.clicks, spend.cards))
    }

    pub(super) fn steal_terms(&self, site: &Server, id: PrintId) -> Option<(Spend, i64)> {
        let p = self.steal_cost(site, Some(id));
        p.available.then_some((p.spend, p.points))
    }

    pub(super) fn known_steal_cost(&self, site: &Server) -> Option<Spend> {
        let prize = self.prize(site);
        prize.available.then_some(prize.spend)
    }

    pub(super) fn visible_win(&self, site: &Server) -> bool {
        let points = self.prize(site).points;
        points > 0 && near_win(&self.view.runner, points)
    }

    fn prize(&self, site: &Server) -> Prize {
        if self.view.run.is_none() && self.after_withdrawal(site).is_some() {
            return Prize::default();
        }
        let mut prize = self.steal_cost(site, None);
        // A specific steal quote includes the full possible payout. Plans
        // that join several known prizes can rely only on settled points.
        prize.points -= prize.contested;
        prize
    }

    pub(super) fn pile_steal_bid(&self, id: PrintId) -> i64 {
        use trace7_rules::cards::psi::Stakes;
        if definition(id)
            .and_then(|d| d.psi)
            .is_some_and(|p| p.stakes == Stakes::StealUninstalled)
        {
            self.corp_bid_ceiling(self.view.corp.credits)
        } else {
            0
        }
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
        let local = if self.view.run.is_some() {
            prizes::SiteTax::active(site)
        } else {
            prizes::SiteTax::forecast(site, self.view.corp.credits)
        };
        // A prospective card in a pile has no advancement. A
        // singleton remote carries its visible counters even when
        // its print is still only a hypothesis.
        let advancement = match site.root.as_slice() {
            [p] if site.id.starts_with("remote") => p.counters.advancement,
            _ => 0,
        };
        self.priced_steal(site, candidate.map(|id| (id, advancement)), local)
    }

    pub(super) fn return_steal(
        &self,
        site: &Server,
        agenda: (PrintId, i64),
        local: prizes::SiteTax,
    ) -> Option<Spend> {
        let p = self.priced_steal(site, Some(agenda), local);
        p.available.then_some(p.spend)
    }

    fn priced_steal(
        &self,
        site: &Server,
        candidate: Option<(PrintId, i64)>,
        local: prizes::SiteTax,
    ) -> Prize {
        self.price_with_rig(site, candidate, local, false)
    }

    pub(crate) fn prevents_net_costs(&self) -> bool {
        self.rig()
            .filter(|p| !p.suppressed)
            .filter_map(rules)
            .any(|d| d.modifiers.contains(&Modifier::PreventNetDamageCosts))
    }

    fn price_with_rig(
        &self,
        site: &Server,
        candidate: Option<(PrintId, i64)>,
        local: prizes::SiteTax,
        additional_program: bool,
    ) -> Prize {
        let mut prize = Prize::default();
        let taxes = self.taxes_with_local(local);
        let mut add = |id: PrintId, advancement: i64, active: bool, place: AccessSite| {
            let card = id.card();
            if card.kind != Kind::Agenda
                || !local.permits(&self.view.runner, id, site.id == "archives")
            {
                return;
            }
            let Some(d) = definition(id) else {
                return;
            };
            if active && d.steal_net > 0 && self.prevents_net_costs() {
                return;
            }
            let points = taxes.steal_points(id, place, !active);
            // Keep the hypothetical rig intact for follow-up contests.
            // A winning steal can spend every eligible installed card.
            if active && (d.steal_shuffle.is_some() || prizes::steal_target(d).is_some()) {
                let wins = near_win(&self.view.runner, points);
                if !wins || self.steal_rig_shortfall(d) > i64::from(additional_program) {
                    return;
                }
            }
            prize.available = true;
            prize.points += points;
            prize.spend.credits += taxes.pool + advancement * taxes.advancement;
            prize.spend.clicks += taxes.clicks;
            prize.spend.cards += taxes.grip;
            if place == AccessSite::Installed {
                prize.spend.credits += self.root_entry_fee(site);
                prize.spend.cards += self.faceup_damage(site);
            }
            if active {
                // Before access, reserve the largest bid the Corp could
                // use to deny this steal. Funding a contest makes the
                // prize possible, not certain. During access the actual
                // bid and remaining fee have separate menus.
                if place != AccessSite::Installed
                    && self.view.access_server.is_none()
                    && d.psi.is_some()
                {
                    let bid = self.pile_steal_bid(id);
                    if bid > 0 {
                        prize.contested += points;
                        prize.spend.credits += bid;
                    }
                }
                prize.spend.credits += i64::from(d.steal_fee);
                prize.spend.clicks += i64::from(d.steal_clicks);
                prize.spend.cards +=
                    prizes::entry_cards(d, place, self.view.corp.credits, advancement);
            }
        };
        if let Some((print, advances)) = candidate {
            let origin = match site.id.as_str() {
                "hq" | "rd" | "archives" => AccessSite::pile(&site.id),
                _ => AccessSite::Installed,
            };
            add(print, advances, true, origin);
            prize.spend.credits = prize.spend.credits.max(0);
            return prize;
        }
        let k = &self.memory.knowledge;
        for p in &site.root {
            if let Some(id) = p.print().or_else(|| k.known_root(&p.uid)) {
                add(
                    id,
                    p.counters.advancement,
                    !p.suppressed,
                    AccessSite::Installed,
                );
            }
        }
        match site.id.as_str() {
            "archives" => {
                for p in &self.view.corp.discard {
                    if let Some(id) = p.id {
                        add(id, 0, true, AccessSite::pile(&site.id));
                    }
                }
            }
            "rd" if self.view.corp.deck > 0 => {
                if let Some(id) = k.top() {
                    add(id, 0, true, AccessSite::pile(&site.id));
                }
            }
            "hq" if self.view.corp.hand_size == 1 => {
                if let Some(id) = k.known_hq().next() {
                    add(id, 0, true, AccessSite::pile(&site.id));
                }
            }
            _ => (),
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
        access: ProjectedAccess,
        after: &Approach,
        via: Option<PrintId>,
        investment: i64,
        timely: bool,
        sample: Option<super::closing::Sample>,
    ) -> i64 {
        let Some(list) = self.opponent else { return 0 };
        let server = site.id.as_str();
        let knowledge = &self.memory.knowledge;
        if !matches!(server, "rd" | "hq")
            || access.source == Access::Bottom
            || (server != "hq" || sample.is_none())
                && self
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
            prizes::all_miss(size, misses, width as usize)
        };
        let discount = if sample.is_some() {
            0
        } else {
            -(220. * all_miss + 145. * cards.min(4) as f64 * stale).round() as i64
        };
        // A fresh R&D card expires at the next mandatory draw. A blind
        // root competes for that click only if it can score or fuel a
        // protected-remote payoff. An HQ card may still be there later.
        if self
            .view
            .servers
            .iter()
            .filter(|s| !matches!(s.id.as_str(), "rd" | "hq" | "archives"))
            .any(|s| {
                s.root.iter().any(|p| {
                    self.unknown_prize(p)
                        && (!rd
                            || self.remote_denial(s, p) > 0.
                            || p.counters.advancement > 0
                            || self.score_window(s).ready >= 0.35)
                })
            })
        {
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
        let urgency = if rd && timely {
            0.5 + 1.5 / self.clicks.max(1) as f64
        } else if rd {
            0.5
        } else {
            0.45
        };
        let invest = self.cash_price(self.credits, investment.max(0))
            + self.break_click_price(
                self.credits - investment,
                (self.clicks - after.clicks - 1).max(0),
            );
        let bonus = urgency - invest / width as f64;
        if bonus <= 0.0 {
            return discount;
        }
        // This premium never promotes a hypothetical agenda to a known
        // prize. Require at least one affordable steal in the public list.
        if !sample.map_or_else(
            || {
                list.keys().any(|&id| {
                    if id.card().kind != Kind::Agenda || knowledge.copies(self.opponent, id) == 0 {
                        return false;
                    }
                    let prize = self.steal_cost(site, Some(id));
                    prize.points > 0
                        && prize.spend.credits <= after.credits
                        && prize.spend.cards <= after.grip
                        && prize.spend.clicks <= after.clicks.max(0)
                })
            },
            |s| s.possible,
        ) {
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
            let cash = self.cross_layer(ice, None, true)?.credits - LayerCost::enter(ice).total();
            let damage = self.unbroken_damage(ice);
            (cash > 0 && damage > 0).then_some((cash, damage))
        })
    }

    fn route_cost(&self, run: &Run<'_>, breaker: Option<&Seen>, combined: bool) -> Option<Spend> {
        let spend = self.price_route(run, breaker, combined)?;
        let fixed = self.view.offers[run.action].click_cost.max(1) + run.prize.spend.clicks;
        if self.can_cover_rd(run.server, spend.clicks > fixed) {
            // Repeated visits cannot assume an unchanged pile. A single
            // known top prize still works if the run reaches the second card.
            if run.prize.points + run.prize.contested == 0
                || self.below_cover(Access::None.into(), None).limit == 0
            {
                return None;
            }
        }
        Some(spend)
    }

    fn price_route(&self, run: &Run<'_>, breaker: Option<&Seen>, combined: bool) -> Option<Spend> {
        if !combined
            && run.prize.points > 0
            && let Some(mut spend) = self.defended_steal(run.server, breaker)
        {
            let offer = &self.view.offers[run.action];
            spend.clicks += offer.click_cost.max(1);
            spend.credits += cost(offer);
            return Some(spend);
        }
        if self.level == ARCHITECT
            && !combined
            && breaker.is_none()
            && let Some(trace) = self.trace_crossing(run.server)
            && run
                .server
                .ice
                .iter()
                .all(|layer| self.row_price(layer).is_none())
        {
            let offer = &self.view.offers[run.action];
            let mut spend = run.prize.spend;
            spend.clicks += offer.click_cost.max(1);
            spend.credits = cost(offer) + (trace + spend.credits - self.view.corp.bad_pub).max(0);
            return Some(spend);
        }
        // Unpriced defenses are left to ordinary risk scoring or to the
        // sequence planner, which must cover both Corp replies.
        if self.view.corp.credits > 0
            && run.server.ice.iter().any(|p| !p.rezzed)
            && !self.open_after_bid(run.server, self.view.corp.credits, &self.available_guards())
        {
            return None;
        }
        let offer = &self.view.offers[run.action];
        let mut spend = run.prize.spend;
        spend.clicks += offer.click_cost.max(1);
        let mut funds = (!combined && breaker.is_some() && self.restricted_spend.is_some())
            .then(|| self.after_purchase(run.server, breaker, false));
        let grants = funds
            .as_ref()
            .map_or(self.view.corp.bad_pub, RouteFunds::available);
        self.settle_layers(run.server, breaker, combined, &mut spend, funds.as_mut())?;
        if run.prize.points > 0
            && let Some((_, base)) = access_trace::guard(run.server)
        {
            spend.credits += (base + self.view.corp.credits + self.corp_trace_accounts()
                - self.view.runner.link
                - self.trace_accounts())
            .max(0);
        }
        for (price, clicks) in site_tolls(run.server) {
            let paid = spend.credits - run.prize.spend.credits;
            let charge = crate::accounts::run_charge(paid, grants);
            let cash = self.credits - cost(offer) - charge.pool;
            if self.pay_approach_toll(
                run.server,
                price,
                clicks,
                self.clicks - spend.clicks + run.prize.spend.clicks,
                cash,
                charge.left,
            ) {
                spend.credits += price;
            } else {
                spend.clicks += clicks;
            }
        }
        spend.credits = cost(offer) + (spend.credits - grants).max(0);
        // A complete break can fit now and still strand a known steal.
        // Reuse the launch quote with a shared grip and credit ledger.
        if spend.credits > self.credits
            && !combined
            && breaker.is_none()
            && self.level == ARCHITECT
            && access_trace::guard(run.server).is_none()
            && run.server.ice.iter().all(|p| p.rezzed)
            && run
                .server
                .ice
                .iter()
                .any(|p| !self.float_candidates(p).is_empty())
        {
            let cash = self.credits - cost(offer);
            let budget = cash + self.view.corp.bad_pub + self.runner_accounts(run.server).ordinary;
            let grip = self.hand.len() as i64;
            let due = run.prize.spend;
            let entry = routes::Entry {
                cash,
                clicks: self.clicks - offer.click_cost.max(1),
                event: None,
                setup: Default::default(),
                pending_install: false,
            };
            if let Some(path) = self.approach_cost(
                &run.server.id,
                run.server.ice.iter(),
                budget,
                grip,
                0,
                Some(entry),
            ) && !path.pending_install
                && path.credits >= due.credits
                && path.grip >= due.cards
                && path.clicks >= due.clicks
            {
                spend.credits = cost(offer)
                    + path
                        .pool_spent(cash)
                        .max(cash + due.credits - path.credits)
                        .max(0);
                spend.clicks = self.clicks - path.clicks + due.clicks;
                spend.cards = grip - path.grip + due.cards;
            }
        }
        Some(spend)
    }

    pub(super) fn return_crossing(&self, site: &Server) -> Option<Spend> {
        if site_tolls(site).next().is_some() || site.ice.iter().any(|p| !p.rezzed) {
            return None;
        }
        let mut cost = Spend {
            clicks: 1,
            ..Spend::default()
        };
        self.price_layers(site, None, true, &mut cost)?;
        Some(cost)
    }

    pub(super) fn price_layers(
        &self,
        site: &Server,
        breaker: Option<&Seen>,
        combined: bool,
        spend: &mut Spend,
    ) -> Option<()> {
        self.settle_layers(site, breaker, combined, spend, None)
    }

    /// Project the minimum cash still needed after a purchase. Preserve
    /// each physical account across layers, including temporary credits.
    pub(super) fn after_purchase(
        &self,
        site: &Server,
        added: Option<&Seen>,
        opening: bool,
    ) -> RouteFunds<'static> {
        let balances = self.accounts_after(site, added, None, opening);
        RouteFunds::new(
            0,
            self.view.corp.bad_pub + balances.ordinary,
            balances.program,
        )
    }

    pub(super) fn settle_layers(
        &self,
        site: &Server,
        breaker: Option<&Seen>,
        combined: bool,
        spend: &mut Spend,
        mut funds: Option<&mut RouteFunds<'static>>,
    ) -> Option<()> {
        let passing = tolls::passing(site) * site.ice.len() as i64;
        spend.credits += passing;
        if let Some(funds) = funds.as_deref_mut() {
            funds.project(LayerCost::bypass(passing))?;
        }
        let mut uncovered = vec![];
        // Multi-visit quotes cannot reuse one-shot prevention on each leg.
        let mut pass_hit = combined || spend.cards > 0;
        for ice in site.ice.iter().rev().filter(|p| p.rezzed) {
            spend.cards += self.pass_loss(tolls::layer_damage(ice), &mut pass_hit);
            let mut paid = funds.as_deref().cloned();
            let mut pass = self.settle_encounter(
                ice,
                breaker,
                combined || site.ice.len() > 1,
                None,
                paid.as_mut(),
            );
            // A per-row mark is repeatable, unlike a charge. Use it
            // when the ordinary crossing is impossible or dominated.
            if let Some(price) = paid_bypass(ice, site, ice.subs.len(), self.rig(), true)
                && !self.needs_decoder(&site.id, ice)
                && pass.is_none_or(|q| price <= q.credits)
            {
                paid = funds.as_deref().cloned();
                if let Some(balance) = paid.as_mut() {
                    balance.project(LayerCost::bypass(price))?;
                }
                pass = Some(Spend {
                    credits: price,
                    ..Default::default()
                });
            }

            if !combined
                && pass.is_some_and(|fee| fee.clicks > 0 && spend.clicks + fee.clicks > self.clicks)
                && self.power_bypass(site, &[ice])
            {
                pass = None;
            }
            let Some(pass) = pass else {
                if combined {
                    return None;
                }
                uncovered.push(ice);
                continue;
            };
            if let Some((balance, after)) = funds.as_deref_mut().zip(paid) {
                *balance = after;
            }
            spend.credits += pass.credits;
            spend.clicks += pass.clicks;
            spend.cards += pass.cards;
        }
        self.power_bypass(site, &uncovered).then_some(())
    }

    pub(super) fn repeatable_layer(&self, ice: &Seen) -> Option<Spend> {
        self.cross_layer(ice, None, true)
    }

    fn cross_layer(&self, ice: &Seen, breaker: Option<&Seen>, repeatable: bool) -> Option<Spend> {
        self.cross_layer_at(ice, breaker, repeatable, None)
    }

    fn cross_layer_at(
        &self,
        ice: &Seen,
        breaker: Option<&Seen>,
        repeatable: bool,
        strength: Option<i64>,
    ) -> Option<Spend> {
        let mut spend = self.encounter_cost(ice, breaker, repeatable, strength)?;
        // Isolated quotes may be combined across several visits. A
        // one-use defense cannot be spent independently by every quote.
        spend.cards += tolls::layer_damage(ice);
        Some(spend)
    }

    fn encounter_cost(
        &self,
        ice: &Seen,
        breaker: Option<&Seen>,
        repeatable: bool,
        strength: Option<i64>,
    ) -> Option<Spend> {
        self.settle_encounter(ice, breaker, repeatable, strength, None)
    }

    fn funded_layer(
        &self,
        ice: &Seen,
        breaker: Option<&Seen>,
        funds: &RouteFunds<'static>,
    ) -> Option<(Spend, RouteFunds<'static>)> {
        let mut after = funds.clone();
        let mut spend = self.settle_encounter(ice, breaker, true, None, Some(&mut after))?;
        spend.cards += tolls::layer_damage(ice);
        Some((spend, after))
    }

    fn settle_encounter(
        &self,
        ice: &Seen,
        breaker: Option<&Seen>,
        repeatable: bool,
        strength: Option<i64>,
        mut funds: Option<&mut RouteFunds<'static>>,
    ) -> Option<Spend> {
        let trashes = self.targetless_trashes(ice, breaker);
        let ice = trashes.as_ref().unwrap_or(ice);
        let entry = LayerCost::enter(ice);
        let mut spend = Spend {
            credits: if let Some(balance) = funds.as_deref_mut() {
                balance.project(entry)?
            } else {
                entry.total()
            },
            ..Default::default()
        };
        if self.break_would_divert(ice) || ice.subs.iter().all(|row| self.threat(row) == 0) {
            return Some(spend);
        }
        let price = self
            .rig()
            .chain(breaker)
            .filter(|p| BreakGoal::Access.allows(*p))
            .filter(|p| {
                if !repeatable {
                    return true;
                }
                // Do not spend a single-use program or the same finite
                // supply of counters on both halves of the line.
                rules(*p).and_then(|d| d.breaker).is_some_and(|b| {
                    retention::Ending::of(p) == retention::Ending::Keep
                        && !b.trash_after_run()
                        && b.pump.counter().is_none()
                        && matches!(
                            b.payment,
                            BreakPayment::Credits | BreakPayment::OncePerEncounter
                        )
                })
            })
            .filter_map(|tool| {
                let cost = self.breaker_quote_at(
                    tool,
                    ice,
                    strength.unwrap_or_else(|| self.encounter_strength(ice)),
                    self.breaks_needed(ice),
                )?;
                Some(LayerCost::ability(ice, tool, cost))
            })
            .chain(tolls::row_tolls(&ice.subs).map(LayerCost::bypass))
            .filter(|bill| {
                funds
                    .as_ref()
                    .is_none_or(|balance| bill.eligible(&balance.held))
            })
            .min_by_key(|bill| {
                (
                    funds
                        .as_ref()
                        .map_or_else(|| bill.total(), |balance| bill.ordinary(&balance.held)),
                    bill.total(),
                )
            });
        if let Some(bill) = price {
            spend.credits += if let Some(balance) = funds {
                balance.project(bill)?
            } else {
                bill.total()
            };
        } else if let Some((clicks, credits)) = printed_break(ice, &self.view.runner) {
            if let Some(balance) = funds {
                balance.project(LayerCost::bypass(credits))?;
            }
            spend.clicks += clicks;
            spend.credits += credits;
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
            cash -= self.install_debit(a, a.id?);
            grip -= 1;
            spare -= a.click_cost.max(1);
            initial = index;
        }
        if spare < 0 && !v.offers.iter().any(|a| offered_click_gain(a).is_some()) {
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
            if let Some(e) = Income::from_offer(self, a) {
                consider(Some((index, e)));
            }
        }
        best.or_else(|| {
            self.earn(Spend {
                credits: spend.credits + self.credits - cash,
                cards: spend.cards + self.hand.len() as i64 - grip,
                clicks: self.clicks - spare,
            })
        })
    }

    /// A run can rely on a known HQ singleton or the top of R&D
    /// only while the approach leaves that read intact. A direct breach
    /// or an actual steal needs no such forecast.
    pub(super) fn changes_known_pile(&self, site: &Server, via: Option<PrintId>) -> bool {
        matches!(site.id.as_str(), "hq" | "rd") && self.hq_returns_on_path(site, via) > 0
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
                if prize.points + prize.contested <= 0 || self.changes_known_pile(server, None) {
                    return None;
                }
                Some(Run {
                    action,
                    server,
                    prize,
                })
            })
            .collect()
    }

    pub(super) fn winning_run(&self) -> Option<usize> {
        self.finishing_run().map(|(i, _)| i)
    }

    /// A payable bid is a chance, even when the agenda itself is known.
    pub(super) fn finishing_run(&self) -> Option<(usize, bool)> {
        let v = self.view;
        let need = v.runner.goal - v.runner.points;
        if need <= 0 || self.clicks == 0 {
            return None;
        }
        let runs = self.prize_runs();
        if runs.len() > 1
            && let Some((action, _)) = self.trace_detour()
        {
            return Some((action, true));
        }
        if runs.iter().map(|r| r.prize.points).sum::<i64>() < need {
            return self.contested_finish(&runs, need).map(|i| (i, false));
        }
        let mut best = None;
        let mut plan = |install: Option<(usize, &Offer, &Seen)>| {
            let breaker = install.map(|(_, _, p)| p);
            for (index, a) in runs.iter().enumerate() {
                let combined = a.prize.points < need;
                let route = if let Some((_, offer, card)) = install
                    && !combined
                {
                    let Some(id) = card.id else { continue };
                    let tool = self.visible_install(id, Some(&card.uid)).program(a.server);
                    let (_, paid) = self.install_payment(id, cost(offer), None);
                    self.with_payment(&paid, |seat| seat.route_cost(a, Some(&tool), false))
                } else {
                    self.route_cost(a, breaker, combined)
                };
                let Some(spend) = route else {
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
            if p.id
                .is_none_or(|id| self.installed(id.name()) || self.grip_install(id).space() < 0)
            {
                continue;
            }
            plan(Some((index, a, p)));
        }
        best.map(|(_, first)| first)
            .or_else(|| self.sequence(&runs, need).map(|line| line.first))
            .map(|i| (i, true))
            .or_else(|| self.contested_finish(&runs, need).map(|i| (i, false)))
    }

    /// Spending the last card on a possible finish can authorize a
    /// lethal operation. Take the chance if even full recovery cannot
    /// withstand the reply without another attack.
    pub(super) fn exposed_on_miss(&self, grip: i64, clicks: i64) -> bool {
        let ran = self.memory.runs.attempts() > 0 || self.view.runner.successful_run;
        self.net_exposed(self.grip_after_draws(grip, clicks), true)
            && !self.net_exposed(
                self.grip_after_draws(self.hand.len() as i64, self.clicks),
                ran,
            )
    }

    /// A funded bid can still miss. Retry a known winning agenda only
    /// while we can cover the reply after crossing, including basic draws
    /// still available this turn. Keep the last defensive click if needed.
    fn contested_finish(&self, runs: &[Run<'_>], need: i64) -> Option<usize> {
        let mut recover = false;
        let grip = self.hand.len() as i64;
        for r in runs {
            if r.prize.contested == 0 || r.prize.points + r.prize.contested < need {
                continue;
            }
            let Some(price) = self.route_cost(r, None, true) else {
                continue;
            };
            if price.credits > self.credits || price.clicks > self.clicks {
                continue;
            }
            let left = grip - price.cards;
            if left >= 0 && !self.exposed_on_miss(left, self.clicks - price.clicks) {
                return Some(r.action);
            }
            recover |= grip < self.view.runner.limit && self.available_draws(1) > 0;
        }
        if !recover {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "draw" && !a.early_answer)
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
        assert_eq!(decide(&v), 1);
        v.servers.last_mut().unwrap().root[0].counters.advancement = 2;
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
