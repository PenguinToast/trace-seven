//! Defensive setups are offers in the turn comparison. Evaluate every
//! destination of a defensive card before reducing to one family leader.
//! Only the first action is committed; rebuild after each real choice.
use super::*;
use crate::plans::budget::Budget;

#[derive(Clone, Copy, PartialEq)]
enum Step {
    Ice(usize),
    Upgrade(usize),
    Current,
    Raise,
    Withdraw(usize, i64),
    Draw,
    Advance(usize),
    Stage(usize, i64),
}

#[derive(Clone, Copy)]
struct Purchase {
    offer: usize,
    step: Step,
    slot: Option<usize>,
    payout: i64,
}

#[derive(Clone, Copy)]
struct Outlook {
    stake: f64,
    kept: f64,
    cash: i64,
}

impl Outlook {
    fn value(self) -> f64 {
        self.kept * (1. - self.stake).max(0.) - self.stake
    }
    // A reduced attack cannot also collect a second reward for the
    // same protected scoring window. Only charge for a window lost.
    fn gain(self, other: Self) -> f64 {
        let opportunity = (other.kept - self.kept).max(0.) * (1. - other.stake).max(0.);
        other.stake - self.stake - opportunity
    }
}

impl Purchase {
    fn defense(self) -> bool {
        matches!(self.step, Step::Ice(_) | Step::Upgrade(_) | Step::Current)
    }

    /// A new scoring room is also a future use of this card. Its
    /// construction value cannot be transferred to a different purchase.
    fn protects_existing_target(self, x: &Seat<'_>) -> bool {
        match self.step {
            Step::Ice(site) | Step::Upgrade(site) => x
                .view
                .servers
                .get(site)
                .is_some_and(|s| !remote(s) || s.root_contents().any(agenda)),
            Step::Current => true,
            _ => false,
        }
    }

    // Scoring, advancement and drawing are offered by their own planners.
    fn can_propose(self) -> bool {
        self.defense() || matches!(self.step, Step::Raise | Step::Withdraw(..))
    }

    fn buy(self, x: &Seat<'_>, bank: Budget) -> Option<Budget> {
        let a = &x.view.offers[self.offer];
        let b = if let Some(i) = self.slot {
            bank.once(i)?
        } else {
            bank
        };
        let mut b = b.pay(action_clicks(a), cost(a))?.gain(self.payout);
        if let Step::Stage(_, early) = self.step {
            // Counters needed before the reply cannot also pay wages.
            let income = rules(a).and_then(Definition::advancement_income);
            b = b.pay(early, 0)?;
            b.cash = schedule::paid_advances(income, x.bank().refund, b.cash, 0, early)?;
        }
        Some(b)
    }

    fn then(self, x: &Seat<'_>, bank: Budget, next: Purchase) -> Option<Budget> {
        let funds = self.buy(x, bank)?;
        if let Step::Stage(room, _) = next.step {
            // Do not count moving an agenda out of HQ
            // unless the staging planner would actually
            // permit that installation behind this ice.
            let layer = match self.step {
                Step::Ice(s) if s == room => defense::Layer::Outside(&x.hand[self.slot?]),
                _ => return None,
            };
            let action = &x.view.offers[next.offer];
            let seat = Seat {
                credits: funds.cash,
                clicks: funds.clicks,
                estimates: Default::default(),
                new_server: Server::default(),
                ..*x
            };
            let rank = seat.stage_behind(action.id, printed(action)?, &x.view.servers[room], layer);
            if rank <= 0 {
                return None;
            }
        } else if !next.can_propose() {
            return None;
        }
        next.buy(x, funds)
    }

    fn compatible(self, other: Self) -> bool {
        // Two layers on the same approach need a new surcharge. Two
        // roots can compete for a region slot. Wait for the new offer.
        if self.step == other.step || !self.defense() && !other.defense() {
            return false;
        }
        self.slot.is_none() || self.slot != other.slot
    }
}

impl Seat<'_> {
    fn defensive_purchase(&self, i: usize) -> Option<Purchase> {
        let a = &self.view.offers[i];
        if !legal(a) || action_clicks(a) != 1 || a.trash_from_hq > 0 {
            return None;
        }
        let slot = if a.kind == OfferKind::Play {
            Some(
                self.hand
                    .iter()
                    .position(|p| Some(&p.uid) == a.card.as_ref())?,
            )
        } else {
            None
        };
        let destination = || {
            let name = a.server.as_deref()?;
            if name == "new" {
                Some(self.view.servers.len())
            } else {
                self.view.servers.iter().position(|s| s.id == name)
            }
        };
        let target = || {
            let uid = a.card.as_deref().filter(|uid| !uid.is_empty())?;
            self.view
                .servers
                .iter()
                .enumerate()
                .find_map(|(i, s)| s.root_contents().find(|p| p.uid == uid).map(|p| (i, p)))
        };
        let mut payout = 0;
        let step = if self.joint_income(a) {
            payout = self.cash_gain(a) + cost(a);
            match a.direct_ability().and_then(|ability| ability.payout) {
                Some(Payout::FromCounters(_) | Payout::TakeAllPlus(_))
                    if a.kind == OfferKind::Ability =>
                {
                    let (i, source) = target()?;
                    Step::Withdraw(i, payout.min(source.counters.credit))
                }
                _ => Step::Raise,
            }
        } else if a.kind == OfferKind::Draw && self.memory.knowledge.top().is_none() {
            Step::Draw
        } else if a.kind == OfferKind::Advance && agenda(a) {
            Step::Advance(target()?.0)
        } else if a.kind == OfferKind::Play {
            let d = rules(a)?;
            if d.requires_first_action() || !d.pay_extra.is_empty() {
                return None;
            }
            match printed(a)?.kind {
                Kind::Ice => Step::Ice(destination()?),
                Kind::Agenda
                    if destination()? < self.view.servers.len()
                        && !self.view.servers[destination()?]
                            .root_slots()
                            .iter()
                            .any(|p| {
                                printed(p)
                                    .is_some_and(|c| matches!(c.kind, Kind::Asset | Kind::Agenda))
                            }) =>
                {
                    let site = destination()?;
                    let need = self.staging_need(a.id, printed(a)?, &self.view.servers[site]);
                    Step::Stage(
                        site,
                        schedule::Advances::early(need, self.delayed_advances()),
                    )
                }
                Kind::Upgrade
                    if crate::prizes::SiteTax::from_print(a.id?) != Default::default()
                        || crate::runner::access_trace::restriction(self.hand.get(slot?)?)
                            .is_some()
                        || crate::tolls::approach_toll(a.id?).is_some() =>
                {
                    Step::Upgrade(destination()?)
                }
                Kind::Operation
                    if printed(a)?.has_subtype("current")
                        && self.view.corp.active_current.is_none()
                        && self.view.runner.active_current.is_none()
                        && d.modifiers.iter().any(|m| {
                            matches!(
                                m,
                                Modifier::StealTax(_)
                                    | Modifier::StealTaxPerAdvancement(_)
                                    | Modifier::RunnerPointTax(_)
                            )
                        }) =>
                {
                    Step::Current
                }
                _ => return None,
            }
        } else {
            return None;
        };
        Some(Purchase {
            offer: i,
            step,
            slot,
            payout,
        })
    }

    // Discount an attainable score by the number of opposing turns
    // it must survive. Keep only the best use of the shared bank. The
    // offense is a cost of abandoning a line, never an extra nomination.
    fn scoring_option(&self, funds: Budget) -> f64 {
        let mut best = 0_f64;
        for site in self.view.servers.iter().filter(|s| remote(s)) {
            let held = site.root_contents().find(|p| agenda(*p));
            if held.is_none()
                && (site.ice.is_empty() && site.root_slots().is_empty()
                    || !self.hand.iter().any(agenda))
            {
                continue;
            }
            let guard = self.scoring_guard(site, self.guard(site, self.credits), self.credits);
            let worth = |card: &Seen| {
                let id = card.id?;
                let points = i64::from(id.card().points?);
                if points <= 0 || card.cannot_score {
                    return None;
                }
                let turn = if held.is_some() {
                    // The agenda is in place already. Only the advances
                    // and the same defense have yet to be funded.
                    let timeline = self.corp_timeline(self.credits, 0);
                    self.bank()
                        .committed_window(
                            &timeline,
                            Budget::new(self.credits, 1),
                            card,
                            guard.paid,
                            [0; 4],
                        )?
                        .1
                        .score
                } else {
                    // An early placement spends the unused clicks
                    // instead of also taking their basic wages.
                    let bank = schedule::Bank {
                        clicks: funds.clicks,
                        credits: funds.cash,
                        ..self.bank()
                    };
                    bank.window(card, guard.paid, 0, 3)?.1.score
                };
                // A payable contest can still use up the Runner's
                // turn. A free breach creates no new scoring capacity.
                let spare = self.runner_turn_clicks() - 1;
                let protection =
                    match (0..=spare).find(|&n| self.contest_within(site, id, guard, n)) {
                        // An exposed card is already a target in the attack
                        // estimate. Do not also book its points as retained.
                        Some(_) if held.is_some() => 0.,
                        Some(used) => used as f64 / spare.max(1) as f64,
                        None => {
                            1. - self.reveal_risk(
                                site,
                                defense::Layer::Current,
                                guard.paid,
                                turn - 1,
                                card,
                            )
                        }
                    };
                let need = (self.view.corp.goal - self.view.corp.points).max(1);
                Some(protection * points.min(need) as f64 / turn.max(1) as f64)
            };
            if let Some(target) = held {
                best = best.max(worth(target).unwrap_or(0.));
            } else {
                for target in self.hand.iter().filter(agenda) {
                    best = best.max(worth(target).unwrap_or(0.));
                }
            }
        }
        best
    }

    /// Reuse one scratch observation. Move the actual copies so that
    /// HQ becomes narrower and the deck still reconciles. All failures
    /// (including a repeated physical copy) are checked before mutation.
    fn setup_reply(&self, view: &mut Observation, setup: &[Purchase], funds: Budget) -> Outlook {
        let target = |item: &Purchase| self.view.offers[item.offer].card.as_deref().unwrap();
        for item in setup {
            match item.step {
                Step::Advance(i) => {
                    view.servers[i]
                        .root_installation_mut(target(item))
                        .unwrap()
                        .counters
                        .advancement += 1
                }
                Step::Withdraw(i, n) => {
                    view.servers[i]
                        .root_installation_mut(target(item))
                        .unwrap()
                        .counters
                        .credit -= n
                }
                _ if item.slot.is_none() => {}
                _ => {
                    let slot = item.slot.unwrap();
                    // Slots refer to the original HQ. An earlier removal
                    // shifts this index only if it preceded this copy.
                    let earlier = setup[0].slot;
                    let pos = slot - usize::from(earlier.is_some_and(|n| n < slot));
                    let p = view.hand.remove(pos);
                    match item.step {
                        Step::Ice(site) => view.servers[site].ice.push(p),
                        Step::Stage(site, early) => {
                            let mut p = p;
                            p.counters.advancement += early;
                            view.servers[site].root.push(p);
                        }
                        Step::Upgrade(site) => view.servers[site].root.push(p),
                        Step::Current => {
                            view.corp.active_current = p.id;
                            view.corp.other.push(p);
                        }
                        Step::Raise => view.corp.discard.push(p),
                        _ => unreachable!(),
                    }
                }
            }
        }
        // Unused clicks can always take the basic credit. A better
        // guaranteed receipt has to be purchased explicitly.
        let cash = funds.cash + funds.clicks;
        view.corp.hand_size = view.hand.len();
        view.corp.credits = cash;
        let next = Seat {
            view,
            hand: &view.hand,
            credits: cash,
            clicks: 0,
            estimates: Default::default(),
            new_server: Server::default(),
            ..*self
        };
        let stake = next.runner_reply() / (next.needed() + 1) as f64;
        let kept = next.scoring_option(funds);
        for item in setup.iter().rev() {
            let p = match item.step {
                Step::Withdraw(i, n) => {
                    view.servers[i]
                        .root_installation_mut(target(item))
                        .unwrap()
                        .counters
                        .credit += n;
                    continue;
                }
                Step::Advance(i) => {
                    view.servers[i]
                        .root_installation_mut(target(item))
                        .unwrap()
                        .counters
                        .advancement -= 1;
                    continue;
                }
                Step::Ice(site) => view.servers[site].ice.pop(),
                Step::Stage(site, early) => {
                    let mut p = view.servers[site].root.pop().unwrap();
                    p.counters.advancement -= early;
                    Some(p)
                }
                Step::Upgrade(site) => view.servers[site].root.pop(),
                Step::Current => {
                    view.corp.active_current = self.view.corp.active_current;
                    view.corp.other.pop()
                }
                Step::Raise if item.slot.is_some() => view.corp.discard.pop(),
                _ => continue,
            };
            let slot = item.slot.unwrap();
            let pos = slot - usize::from(setup[0].slot.is_some_and(|n| n < slot));
            view.hand.insert(pos, p.unwrap());
        }
        Outlook { stake, kept, cash }
    }

    pub(super) fn price_setups(&self, ranks: &[f64], plans: &mut Plans) {
        if self.clicks <= 0 || self.view.corp.deck <= 0 || self.view.corp.distinct_actions.is_some()
        {
            return;
        }
        let Some(incumbent) = plans.best() else {
            return;
        };
        let steps: Vec<_> = (0..self.view.offers.len())
            .filter_map(|i| self.defensive_purchase(i))
            .filter(|p| {
                p.can_propose() || p.offer == incumbent || matches!(p.step, Step::Stage(..))
            })
            .collect();
        if steps.is_empty()
            || !steps.iter().any(|p| p.defense())
                && !self
                    .view
                    .servers
                    .iter()
                    .any(|s| s.ice.iter().any(|p| !p.rezzed))
        {
            return;
        }
        let Some(base) = steps.iter().position(|p| p.offer == incumbent) else {
            return;
        };
        let bank = Budget::new(self.credits, self.clicks);
        let mut view = self.view.clone();
        view.offers.clear();
        if steps
            .iter()
            .any(|p| matches!(p.step,Step::Ice(i)|Step::Upgrade(i) if i==view.servers.len()))
        {
            view.servers.push(Server {
                id: "new".into(),
                ..Default::default()
            });
        }
        view.corp.clicks = 0;
        let singles: Vec<_> = steps
            .iter()
            .map(|&p| {
                p.buy(self, bank)
                    .map(|cash| self.setup_reply(&mut view, &[p], cash))
            })
            .collect();
        let mut plans_by_action = singles.clone();
        let mut continuation = vec![None; steps.len()];
        // Quote the pair only once. Both orders may lead to it if the
        // second receipt is still affordable after the installation.
        if self.clicks >= 2 {
            for (j, &b) in steps.iter().enumerate() {
                for (i, &a) in steps[..j].iter().enumerate() {
                    if !a.compatible(b)
                        || matches!(a.step, Step::Advance(..))
                        || matches!(b.step, Step::Advance(..))
                    {
                        continue;
                    }
                    let ab = a.then(self, bank, b);
                    let ba = b.then(self, bank, a);
                    let Some(funds) = ab.or(ba) else {
                        continue;
                    };
                    let order = if ab.is_some() { [a, b] } else { [b, a] };
                    let reply = self.setup_reply(&mut view, &order, funds);
                    for (k, next, ok) in [(i, j, ab), (j, i, ba)] {
                        if ok.is_some()
                            && let Some(old) = &mut plans_by_action[k]
                            && (reply.value() > old.value()
                                || reply.value() == old.value() && reply.cash > old.cash)
                        {
                            *old = reply;
                            continuation[k] = singles[next];
                        }
                    }
                }
            }
        }
        // Compare the foregone attack to the best answer after the
        // incumbent. A draw with no known receipt leaves the present
        // board and consumes one click. Never give a scoring line the
        // credit for a competing purchase on the very same click.
        let Some(baseline) = plans_by_action[base] else {
            return;
        };
        let mut hold = None;
        let financing = steps[base].protects_existing_target(self);
        let contest = matches!(steps[base].step, Step::Stage(..))
            && self.break_stalemate(&self.view.offers[incumbent]).is_some();
        for (k, (p, risk)) in steps.iter().zip(plans_by_action).enumerate() {
            let Some(risk) = risk else {
                continue;
            };
            let i = p.offer;
            // A spare purchase cannot claim the protection of a
            // continuation we could already afford without it.
            if !p.can_propose() {
                continue;
            }
            let mut alone = singles[k].map_or(0., |s| s.gain(baseline));
            // A wage can pay for an installed defense. Compare with
            // holding the very same hand and spending the click for
            // nothing. Once a funded contest is due, merely waiting
            // cannot earn the entire value of keeping the agenda safe
            // in HQ again. A paired purchase has its own comparison.
            let mut funded = 0.;
            if (financing || contest) && !p.defense() && alone > 0. {
                let held = *hold.get_or_insert_with(|| {
                    self.setup_reply(&mut view, &[], Budget::new(self.credits, self.clicks - 1))
                });
                funded = alone.min(singles[k].unwrap().gain(held));
                if contest {
                    alone = funded;
                }
            }
            let gain = risk.gain(baseline);
            let paired = continuation[k].map_or(0., |other| gain.min(risk.gain(other)));
            let delta = paired.max(alone);
            if delta <= 0. {
                continue;
            }
            // Each investment retains its own future coverage. Even
            // keeping a card in HQ can reduce the risk of a steal.
            let raw = grade(ranks[i]);
            let mut value = raw + delta;
            if financing && funded > 0. {
                value = value.max(grade(ranks[incumbent]) + funded);
            }
            plans.add(i, Value::new(value.min(0.95)).immediate(raw));
        }
    }
}
