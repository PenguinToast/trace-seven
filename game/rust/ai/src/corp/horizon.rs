//! Compare protected scoring lanes only in practice games where deck
//! composition is public. Card order is never a policy input.
mod answers;
mod central;
mod finish;
mod joint;
mod lane;
mod next;
mod reply;
mod reuse;
use super::*;
use defense::{Guard, Layer, Tools};
pub(super) use reuse::{RoomPrices, reusable};
use schedule::{Bank, regular};

#[derive(Default, Clone, Copy)]
struct Risk {
    hit: f64,
    win: f64,
}

#[derive(Clone, Copy)]
struct Start<'a> {
    index: usize,
    room: &'a Server,
    first: Option<&'a Seen>,
    layer: Option<&'a Seen>,
    bank: Bank,
}

/// Cash available after reserving the run. A bioroid can consume
/// clicks that would otherwise pay an approach toll or fund an install.
struct Attack {
    grip: i64,
    reserve: prizes::ContestGrip,
    draws: usize,
    install_during_run: bool,
    installs: i64,
    bank: [i64; 4],
    spare: i64,
    funding: i64,
    first_run: bool,
    first_basic: bool,
    event: Option<PrintId>,
    steal_credits: i64,
}

impl Attack {
    fn affordable(&self, mut wall: Guard, setup: i64, price: i64, grip: i64) -> bool {
        // Give the Runner free choices of filler, and let any planned
        // setup click double as an installation. Even then, clicks
        // needed to furnish the payment cannot also earn cash.
        let entry = self
            .event
            .map_or(wall.entry, |id| wall.entry.via(id))
            .visits(1, self.first_run, self.first_basic && self.event.is_none());
        let setup = setup.max(self.installs - i64::from(self.install_during_run));
        let available = grip - self.reserve.required(wall.shield_used) - wall.grip;
        if wall.stop
            || (wall.no_spend && self.steal_credits > 0)
            || available < wall.mandatory_damage()
        {
            return false;
        }
        if available >= wall.damage {
            wall.tax = (wall.tax - wall.damage_tax).max(wall.toll as f64);
        }
        let (gate, clicks) = wall.gate.unwrap_or_default();
        for (spent, charge) in wall.passages() {
            let pays = |n: i64, credits: i64| {
                let spare = self.spare - setup - spent - n - entry.clicks;
                self.bank.get(spare as usize).is_some_and(|&bank| {
                    let cash = bank - price - entry.credits;
                    cash >= 0 && (cash + self.funding - credits) as f64 >= charge
                })
            };
            if pays(0, gate) || (clicks > 0 && pays(clicks, 0)) {
                return true;
            }
        }
        false
    }
}

/// Sampling without replacement. A fractional last access is a mixture
/// of two adjacent sample sizes, as an extra-access event may be unknown.
pub(super) fn sample(size: usize, good: usize, draws: f64) -> f64 {
    if size == 0 || good == 0 {
        return 0.;
    }
    let mut miss = 1.;
    for i in 0..size.min(draws.ceil() as usize) {
        let chance = (good as f64 / (size - i) as f64).min(1.);
        miss *= 1. - chance * (draws - i as f64).clamp(0., 1.);
    }
    1. - miss
}

/// A prior attack and the minimum income actions funding it. Wages
/// resume after this prefix, while a run-only grant expires at exit.
#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Commitment {
    cards: i64,
    clicks: i64,
    delta: i64,
    earned: i64,
    hosted: i64,
    /// Remaining grant for this probe's theft only, never the next room.
    temporary: i64,
    event: Option<trace7_rules::runner::ProjectedEvent>,
}

impl Commitment {
    fn passage(toll: i64, grant: i64, accounts: i64) -> Self {
        let charge = crate::accounts::run_charge(toll, grant);
        let hosted = accounts.min(charge.pool);
        Self {
            delta: hosted - charge.pool,
            hosted,
            temporary: charge.left,
            ..Default::default()
        }
    }

    fn clicks(clicks: i64) -> Self {
        Self {
            clicks,
            ..Default::default()
        }
    }
}

/// A grant from the Corp can fund setup. Money earned by reaching the
/// server can cover only the remaining access and steal payment.
#[derive(Clone, Copy)]
pub(super) enum Grant {
    BeforeRun(i64),
    OnSuccess(i64),
}

/// A contest can use a card already held. Longer forecasts also
/// budget draws before and during the prospective attack turn.
enum Search {
    Grip,
    Draw {
        turns: i64,
        extra: Grant,
    },
    /// Allocate earlier actions between drawing and income.
    Prepared {
        turns: i64,
        drawn: usize,
        prior: Commitment,
        exposed: i64,
    },
}

impl Seat<'_> {
    /// Installing a defender removes one non-agenda from HQ.
    pub(super) fn hq_after_install(&self) -> (f64, f64) {
        self.hq_risk(
            self.hand.iter().find(|p| !agenda(*p)),
            self.installed_accesses("hq") as usize,
        )
    }

    fn central_risk(&self, bank: i64, removed: Option<&Seen>, drawn: bool) -> Risk {
        let visible = self
            .hand
            .iter()
            .filter(|p| !removed.is_some_and(|r| r.uid == p.uid));
        let top = self.memory.knowledge.top();
        let draws = self.view.runner.credits + 3 + self.view.corp.bad_pub;
        let mut exposure = Risk::default();
        for name in ["hq", "rd"] {
            let wall = self.guard(self.server(name), bank);
            if wall.stop || wall.tax > draws as f64 {
                continue;
            }
            let accesses = self.installed_accesses(name)
                + self
                    .memory
                    .knowledge
                    .expected_extra_accesses(self.view, self.opponent, name);
            let win = |id: PrintId| {
                id.card().kind == Kind::Agenda
                    && near_win(
                        &self.view.runner,
                        i64::from(id.card().points.unwrap_or_default()),
                    )
            };
            if name == "hq" {
                let hq = visible
                    .clone()
                    .filter_map(|p| p.id)
                    .chain(top.filter(|_| drawn));
                let total = hq.clone().count();
                exposure.hit = sample(
                    total,
                    hq.clone()
                        .filter(|id| id.card().kind == Kind::Agenda)
                        .count(),
                    accesses,
                );
                exposure.win = sample(total, hq.filter(|id| win(*id)).count(), accesses);
            } else if let Some(id) = top.filter(|_| !drawn) {
                if id.card().kind == Kind::Agenda {
                    exposure.hit = 1.
                }
                if win(id) {
                    exposure.win = 1.
                }
            }
        }
        exposure
    }

    /// A hard stop can still be answered by a single affordable install.
    /// Sample eligible copies from the *same* unknown grip and stack.
    pub(super) fn reveal_risk(
        &self,
        room: &Server,
        change: Layer<'_>,
        rez: i64,
        turns: i64,
        agenda: &Seen,
    ) -> f64 {
        self.funded_reveal_risk(room, change, rez, turns, agenda, Grant::BeforeRun(0))
    }

    pub(super) fn funded_reveal_risk(
        &self,
        room: &Server,
        change: Layer<'_>,
        rez: i64,
        turns: i64,
        agenda: &Seen,
        extra: Grant,
    ) -> f64 {
        self.reply_risk(room, change, rez, agenda, Search::Draw { turns, extra })
    }

    pub(super) fn contest_risk(
        &self,
        room: &Server,
        change: Layer<'_>,
        rez: i64,
        agenda: &Seen,
    ) -> f64 {
        self.reply_risk(room, change, rez, agenda, Search::Grip)
    }

    fn reply_risk(
        &self,
        room: &Server,
        change: Layer<'_>,
        rez: i64,
        agenda: &Seen,
        search: Search,
    ) -> f64 {
        let Some(list) = self.opponent else { return 0. };
        let runner = &self.view.runner;
        let stack = runner.deck.max(0) as usize;
        let clicks = self.runner_turn_clicks();
        let existing = agenda.counters.advancement;
        let (turns, drawn, prior, exposed) = match search {
            Search::Grip => (0, 0, Commitment::default(), existing),
            Search::Draw { turns, extra } => (
                turns,
                (clicks * turns / 2) as usize,
                Commitment {
                    delta: match extra {
                        Grant::BeforeRun(n) => n,
                        Grant::OnSuccess(_) => 0,
                    },
                    ..Default::default()
                },
                existing,
            ),
            Search::Prepared {
                turns,
                drawn,
                prior,
                exposed,
            } => (turns, drawn, prior, exposed),
        };
        let spent = prior.cards as usize + prior.event.map_or(0, |e| e.cards);
        let hand = runner.hand_size.saturating_sub(spent);
        let space = (runner.limit.max(0) as usize).saturating_sub(hand);
        let committed = prior.clicks;
        let preparation = (clicks * turns - committed).max(0);
        let clicks = clicks - (committed - clicks * turns).max(0);
        if clicks < 1 {
            return 0.;
        }
        let drawn = drawn.min(stack).min(preparation as usize);
        let receipts = self.runner_window_at(
            runner.credits + prior.delta,
            prior.earned + preparation + clicks,
            turns as usize + usize::from(self.view.active.is_corp()),
        );
        let bank =
            [0, 1, 2, 3].map(|n| receipts.bank(prior.earned + preparation - drawn as i64 + n));
        let saved = bank[0] - self.contest_bank(0);
        let unknown = runner.hand_size.saturating_sub(runner.visible_hand.len());
        let pool = unknown + stack;
        let text = rules(agenda);
        let reserve = text
            .filter(|_| !agenda.id.is_some_and(|id| id.card().kind == Kind::Agenda))
            .map(|d| self.contest_grip(room, agenda.id, d, rez, exposed))
            .unwrap_or_default();
        let draws = if matches!(search, Search::Grip) {
            0
        } else {
            (stack - drawn).min(3)
        };
        let attack = Attack {
            installs: if turns == 0 {
                text.map_or(0, |d| self.steal_rig_shortfall(d))
            } else {
                0
            },
            grip: (hand + drawn.min(space)) as i64,
            reserve,
            draws,
            install_during_run: self.can_install_program_during_run(InstallWindow::NextTurn),
            bank,
            spare: clicks - 1,
            funding: self.run_funding(room),
            first_run: turns > 0 || prior.clicks == 0,
            first_basic: turns > 0 || prior.clicks == 0 || prior.event.is_some(),
            event: None,
            steal_credits: 0,
        };
        let launch = defense::Launch {
            prior_rez: 0,
            grip: attack.grip + draws as i64,
            event: false,
        };
        let mut public = self.defense_for_attack(room, rez, change, Tools::Current, saved, launch);
        // An already installed search can find an answer during the
        // run. Do not charge the probability or click of drawing it too.
        if public.stop || public.tax > 0. {
            self.stack_breaker(room, rez, change, &mut public);
        }
        let mut attack = attack;
        if let Some(id) = agenda.id.filter(|id| id.card().kind == Kind::Agenda) {
            // The route varies by candidate breaker. Reserve purchases from
            // the same rez bank, without charging a second ice crossing.
            let guard = self.scoring_guard(
                room,
                Guard {
                    paid: public.paid,
                    ..Default::default()
                },
                rez,
            );
            let Some(due) = self.contest_quote(room, guard, id, (rez - guard.paid).max(0), exposed)
            else {
                return 0.;
            };
            attack.steal_credits = guard.toll + due.credits;
            attack.funding -= attack.steal_credits;
            if let Search::Draw {
                extra: Grant::OnSuccess(n),
                ..
            } = search
            {
                attack.funding += n.min(due.credits);
            }
            attack.spare -= due.clicks;
            attack.reserve = due.grip;
        } else {
            attack.funding -= self.root_entry_fee(room);
        }
        if prior.hosted > 0 {
            attack.funding -= prior.hosted.min(self.runner_accounts(room).ordinary);
        }
        // No hidden card can increase the risk of an affordable public
        // route. Skip pricing the individual event answers in that case.
        if attack.affordable(public, 0, 0, attack.grip) {
            return 1.;
        }
        if self.charged_reply(
            change.layers(room).count(),
            attack.spare,
            |ready, clicks| {
                let wall =
                    ready.defense_for_attack(room, rez, change, Tools::Current, saved, launch);
                let installs = (attack.installs - i64::from(attack.install_during_run)).max(0);
                attack.affordable(wall, clicks + installs, 0, attack.grip)
            },
        ) {
            return 1.;
        }
        let window = prior.event.map_or_else(Default::default, |paid| {
            trace7_rules::play::EventWindow::AfterPlay {
                paid,
                refreshed: turns > 0,
            }
        });
        let mut answers = answers::Answers::new(
            self,
            list,
            room,
            change,
            rez,
            window,
            attack.grip..=launch.grip,
        );
        use answers::Setup;
        if answers.choices(&attack, &[(public, 0)], Setup::Ready, None) {
            return 1.;
        }

        // An access lock expires when the run ends. Breaking and trashing
        // the outside ice on a first run can open an ordinary second run.
        // Pay the event and break before checking the remaining layers.
        if let Some(outer) = change.layers(room).next()
            && let Some((fee, 0)) = self
                .rig()
                .filter(|p| !crate::encounter::BreakGoal::Access.allows(*p))
                .filter_map(|p| {
                    self.attack_break(p, outer, launch.grip, true)
                        .map(|q| (q.credits, q.grip))
                })
                .min()
        {
            for &id in list.keys() {
                if !definition(id)
                    .and_then(|d| d.run_notes.first_matching_break)
                    .is_some_and(|class| crate::runner::removable_match(outer, class))
                {
                    continue;
                }
                let held = self.memory.knowledge.held(id.name());
                let copies = self.memory.knowledge.possible(self.opponent, id.name()) as usize;
                if !held && copies == 0 {
                    continue;
                }
                let remaining: Vec<_> = change.layers(room).skip(1).collect();
                let follow_up = self.defense_for_attack(
                    room,
                    rez,
                    Layer::DuringRun {
                        approaches: &remaining,
                        skipped: &[],
                    },
                    Tools::Current,
                    saved,
                    launch,
                );
                let proposed = matches!(change, Layer::Outside(_)).then_some(room.id.as_str());
                let Some(event) = self.view.event_quote(id, proposed, window) else {
                    continue;
                };
                let price = (crate::encounter::LayerCost::enter(outer)
                    .with_pool(fee)
                    .total()
                    - self.view.corp.bad_pub)
                    .max(0);
                let entry = follow_up.entry.via(id).visits(1, attack.first_run, false);
                let after = Attack {
                    first_run: false,
                    spare: attack.spare - entry.clicks,
                    ..attack
                };
                if answers.choices(
                    &after,
                    &[(follow_up, price + entry.credits)],
                    Setup::Removal {
                        copies: if held { 0 } else { copies },
                        play: event,
                    },
                    None,
                ) {
                    return 1.;
                }
            }
        }

        // Reserve a click for the run and a click for the install. Each
        // additional draw on the attack turn competes with a credit action.
        let mut targets = Vec::new();
        for &id in list.keys() {
            let hosted = matches!(change, Layer::Current)
                && definition(id).is_some_and(crate::runner::alters_host);
            if !definition(id)
                .is_some_and(|d| d.breaker.is_some() || crate::runner::manual_answer(d))
                && defense::marked_break(id).is_none()
                && self.host_break_capacity(id).is_none()
                && !hosted
            {
                continue;
            };
            let card = id.card();
            if (card.unique && self.installed(id.name())) || self.grip_install(id).space() < 0 {
                continue;
            }
            let copies = self.memory.knowledge.possible(self.opponent, id.name()) as usize;
            let held = self.memory.knowledge.held(id.name());
            if copies == 0 && !held {
                continue;
            }
            let Some((price, paid)) = self.opening_install_price(id, None, None) else {
                continue;
            };
            let setup = Setup::Install {
                copies: if held { 0 } else { copies },
                program: card.kind == Kind::Program,
            };
            if hosted {
                // One prospective card can be attached to only one layer.
                // Its host and subtype changes must enable the *same* route.
                let mut routes = Vec::new();
                for slot in room
                    .ice
                    .iter()
                    .filter(|p| p.rezzed && !p.has_active_children())
                {
                    let Some(mut alternative) = crate::runner::altered_host(slot, id, &room.id)
                    else {
                        continue;
                    };
                    alternative.hosted.push(Seen {
                        id: Some(id),
                        ..Default::default()
                    });
                    let layer = Layer::Substitute {
                        slot,
                        alternative: &alternative,
                    };
                    routes.push((
                        self.with_payment(&paid, |s| {
                            s.prepared_defense(room, rez, layer, Tools::Current, saved)
                        }),
                        price,
                    ));
                }
                if answers.choices(&attack, &routes, setup, None) {
                    return 1.;
                }
                continue;
            }
            // Include one-time installation bonuses when this answer has
            // to be installed on the same turn as the attack.
            let tool = self.grip_install(id).program(room);
            // Include the proposed layer, even if its stop depends on the
            // Runner's credits. A tool for a different class cannot answer
            // it simply because it has no unconditional end-run row.
            let guard = self.with_payment(&paid, |s| {
                s.defense_for_attack(room, rez, change, Tools::Install(&tool), saved, launch)
            });
            let event_guard = definition(id)
                .filter(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::RunEventPumpDiscount(_)))
                })
                .map(|_| {
                    self.with_payment(&paid, |s| {
                        s.defense_for_attack(
                            room,
                            rez,
                            change,
                            Tools::Install(&tool),
                            saved,
                            defense::Launch {
                                event: true,
                                ..launch
                            },
                        )
                    })
                });
            if !guard.stop && card.kind == Kind::Program && copies > usize::from(held) {
                targets.push(id);
            }
            if answers.choices(&attack, &[(guard, price)], setup, event_guard) {
                return 1.;
            }
        }
        if answers.program_search(self, &attack, &targets, |id, paid| {
            let tool = self.grip_install(id).program(room);
            self.with_payment(paid, |s| {
                s.defense_for_attack(room, rez, change, Tools::Install(&tool), saved, launch)
            })
        }) {
            return 1.;
        }
        match search {
            Search::Grip => answers.grip_risk(pool, unknown),
            Search::Draw { .. } | Search::Prepared { .. } => answers.risk(pool, unknown + drawn),
        }
    }

    fn forecast(&self, start: Start<'_>, agendas: &[&Seen], current: bool) -> Option<(f64, f64)> {
        let change = start.layer.map_or(Layer::Current, Layer::Outside);
        let guard = self.coverage_with(start.room, i64::MAX / 2, change);
        if !guard.stop && guard.tax < 1.3 {
            return None;
        }
        // A Runner holding the answer can spend every preparation
        // click earning money. Use the same replies as other stages,
        // including draws for missing tools and exposed counter fees.
        let reply_risk = |target: &Seen, w: schedule::Window| {
            self.lane_reply(
                start,
                guard.paid,
                w.install,
                target,
                w.exposed,
                Commitment::default(),
            )
        };
        let mut best = None;
        for &first in agendas {
            if start.first.is_some_and(|f| f.uid != first.uid) {
                continue;
            }
            let [Some(w)] = start.bank.schedule([first], guard.paid) else {
                continue;
            };
            if w.install > if start.first.is_some() { 0 } else { 2 } {
                continue;
            }
            let risk = reply_risk(first, w);
            if risk >= 0.99 {
                continue;
            }
            let cash = if w.install > 0 {
                start.bank.credits + start.bank.clicks
            } else {
                w.at_install - guard.paid
            };
            let central = self.central_risk(cash, (w.install == 0).then_some(first), false);
            let reply = if start.bank.goal.wins(w.points) {
                0.
            } else {
                self.central_risk(w.after_score, Some(first), true).win
            };
            for &second in agendas {
                if first.uid == second.uid {
                    continue;
                }
                let windows = start.bank.schedule([first, second], guard.paid);
                let needed =
                    guard.paid + windows.iter().flatten().map(|w| 3 + w.exposed).sum::<i64>();
                if !current
                    && self.view.offers[start.index].kind == OfferKind::Credit
                    && self.credits >= needed
                {
                    continue;
                }
                let later = windows[1].map_or(0., |w| reply_risk(second, w));
                let reward = schedule::reward(
                    start.bank,
                    windows,
                    [risk, later],
                    central.win,
                    central.hit,
                    reply,
                );
                if best.is_none_or(|(r, _)| reward > r) {
                    best = Some((reward, central.win))
                }
            }
        }
        best
    }

    pub(super) fn scoring_schedule(&self) -> Option<(usize, usize, f64)> {
        if self.opponent.is_none()
            || self.memory.knowledge.flood_turns() < 2
            || self.clicks <= 0
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return None;
        }
        let agendas: Vec<_> = self.hand.iter().filter(|p| regular(p)).collect();
        if agendas.len() < 2 {
            return None;
        }
        let acts = &self.view.offers;
        let mut order: Vec<_> = acts
            .iter()
            .enumerate()
            .filter(|(_, a)| legal(a))
            .map(|(i, a)| (i, self.rank(a)))
            .collect();
        order.sort_by_key(|&(_, rank)| std::cmp::Reverse(rank));
        let (current, rank) = *order.first()?;
        let a = &acts[current];
        let routine = match a.kind {
            OfferKind::Credit => true,
            OfferKind::Draw => rank < 60,
            OfferKind::Play => match printed(a)?.kind {
                // A variable requirement has no comparable two-score
                // schedule. Keep its evaluated priority instead of ranking
                // ordinary challengers against an empty incumbent.
                Kind::Agenda => agendas.iter().any(|p| Some(&p.uid) == a.card.as_ref()),
                Kind::Ice => a
                    .server
                    .as_deref()
                    .is_some_and(|name| name == "new" || name.starts_with("remote")),
                _ => false,
            },
            _ => false,
        };
        if rank >= 150 || !routine {
            return None;
        }
        let mut best = None;
        let mut incumbent = None;
        let mut seen = Vec::new();
        for (i, rank) in order {
            if rank <= 0 || seen.len() >= 8 {
                break;
            }
            let a = &acts[i];
            for start in self.starts(i) {
                let s = start.room;
                let key = (a.kind, a.id, &s.id);
                if seen.contains(&key) || seen.len() >= 8 {
                    continue;
                }
                seen.push(key);
                let Some((value, loss)) = self.forecast(start, &agendas, i == current) else {
                    continue;
                };
                if i == current && incumbent.is_none_or(|(v, _)| value > v) {
                    incumbent = Some((value, loss))
                }
                if best.is_none_or(|(v, _, _)| value > v) {
                    best = Some((value, loss, i))
                }
            }
        }
        let (value, loss, i) = best?;
        let (prior, base) =
            incumbent.unwrap_or_else(|| (0., self.central_risk(self.credits, None, false).win));
        (i != current && value > prior + 0.15 && loss <= base + 0.05).then_some((
            i,
            current,
            value - prior,
        ))
    }
}

impl Seat<'_> {
    /// Each lane begins with a legal, visible action. A preparation
    /// spends its cost now. Installing the target is priced by the
    /// shared schedule, which decides when it can be exposed.
    fn starts(&self, index: usize) -> impl Iterator<Item = Start<'_>> {
        let action = &self.view.offers[index];
        let gain = self.cash_gain(action);
        let card = self
            .hand
            .iter()
            .find(|p| Some(&p.uid) == action.card.as_ref());
        let rooms = {
            self.view.servers.iter().filter(|s| {
                remote(s)
                    && !s.ice.is_empty()
                    && s.root_contents()
                        .all(|p| printed(p).is_some_and(|c| c.kind == Kind::Upgrade))
            })
        };

        rooms
            .chain(std::iter::once(&self.new_server))
            .filter_map(move |room| {
                let new = std::ptr::eq(room, &self.new_server);
                let name = if new { "new" } else { room.id.as_str() };
                let mut start = Start {
                    index,
                    room,
                    first: None,
                    layer: None,
                    bank: self.bank(),
                };
                if gain > 0 && !new {
                    start.bank.credits += gain;
                    start.bank.clicks -= action.click_cost.max(1);
                } else {
                    let p = card.filter(|_| {
                        action.kind == OfferKind::Play && action.server.as_deref() == Some(name)
                    })?;
                    if regular(p) && !new {
                        start.first = Some(p);
                    } else if printed(p)?.kind == Kind::Ice && self.payable_layer(p, 0) {
                        start.bank.credits -= cost(action);
                        start.bank.clicks -= 1;
                        start.layer = Some(p);
                    } else {
                        return None;
                    }
                }
                Some(start)
            })
    }
}
