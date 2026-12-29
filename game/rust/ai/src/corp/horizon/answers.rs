//! A breaker and a run event can be good together even when neither
//! is an answer alone. Both are sampled from one hidden hand.
use super::*;
use trace7_rules::cards::Target;
use trace7_rules::{pay::EventDebit, runner::ProjectedEvent};

/// A preparatory run can open a later run. Its event competes for
/// the same credits as a second event, unlike a breaker installation.
#[derive(Clone, Copy)]
pub(super) enum Setup {
    Ready,
    Install { copies: usize, program: bool },
    Removal { copies: usize, play: ProjectedEvent },
}

struct Funding {
    quote: ProjectedEvent,
    /// A bypass changes encounters and a draw changes what the runner
    /// can survive. Quote each reachable grip after playing the event.
    route: Option<Vec<Guard>>,
    before_install: bool,
    setup: i64,
    gain: i64,
    held: bool,
    copies: usize,
}

#[derive(Default)]
struct Group {
    singles: usize,
    paired: Vec<usize>,
    solo_events: Vec<bool>,
}

impl Group {
    fn chance(&self, events: &[Funding], pool: usize, seen: usize) -> f64 {
        let miss = |copies| 1. - sample(pool, copies, seen as f64);
        let singles = self.singles
            + events
                .iter()
                .zip(&self.solo_events)
                .filter(|(_, solo)| **solo)
                .map(|(e, _)| e.copies)
                .sum::<usize>();
        let mut best = 1. - miss(singles);
        for (i, &tools) in self.paired.iter().enumerate() {
            if self.solo_events[i] || tools == 0 {
                continue;
            }
            let both = singles + tools + events[i].copies;
            // Inclusion-exclusion within a group. Different run events
            // can use the same breaker, so take the best lower bound.
            let success =
                1. - miss(singles + tools) - miss(singles + events[i].copies) + miss(both);
            best = best.max(success);
        }
        best.clamp(0., 1.)
    }
}

pub(super) struct Answers {
    events: Vec<Funding>,
    groups: [Group; 4],
    last: [usize; 4],
}

impl Answers {
    pub(super) fn new(
        seat: &Seat<'_>,
        list: &List,
        room: &Server,
        change: Layer<'_>,
        rez: i64,
        window: trace7_rules::play::EventWindow<'_>,
        grips: std::ops::RangeInclusive<i64>,
    ) -> Self {
        let mut events = Vec::new();
        for &id in list.keys().filter(|id| id.card().kind == Kind::Event) {
            let Some(d) = definition(id) else {
                continue;
            };
            let bypass = d.run_notes.automatic.is_some() || !d.run_notes.bypasses.is_empty();
            let (gain, before_install) = if let Some(step) = d.play_runs().next()
                && (step.run.credits > 0 || bypass)
                && match step.run.target {
                    Target::Any => true,
                    Target::Remote => remote(room),
                    Target::Protected => change.layers(room).next().is_some(),
                    Target::WithUnrezzedIce => change.layers(room).any(|p| !p.rezzed),
                    target => crate::runs::attacks(target, &room.id),
                } {
                (i64::from(step.run.credits), false)
            } else if let [Effect::Gain(n)] = d.play
                && d.pay_extra.is_empty()
                && !d.has_play_restrictions()
            {
                (i64::from(*n), true)
            } else {
                continue;
            };
            let used = usize::from(window.used(id));
            let held = seat
                .memory
                .known_hand()
                .iter()
                .filter(|&&p| p == id)
                .take(used + 1)
                .count()
                > used;
            let copies = usize::from(seat.memory.knowledge.possible(seat.opponent, id.name()))
                .saturating_sub(used);
            if copies > 0 || held {
                // A route event changes which encounters spend resources.
                // Use the same purchase and bypass ordering as a central run.
                let proposed = matches!(change, Layer::Outside(_)).then_some(room.id.as_str());
                let Some(event) = seat.view.event_quote(id, proposed, window) else {
                    continue;
                };
                if *grips.end() < event.cards as i64 {
                    continue;
                }
                let route = if bypass {
                    let outer = match change {
                        Layer::Current => None,
                        Layer::Outside(ice) => Some(ice),
                        _ => continue,
                    };
                    Some(
                        grips
                            .clone()
                            .map(|n| {
                                let grip = n - event.cards as i64;
                                if grip < 0 {
                                    Guard {
                                        stop: true,
                                        ..Guard::default()
                                    }
                                } else {
                                    seat.guard_for_run_after(room, rez, id, outer, grip)
                                }
                            })
                            .collect(),
                    )
                } else {
                    None
                };
                events.push(Funding {
                    quote: event,
                    before_install,
                    setup: i64::from(event.clicks) - i64::from(!before_install),
                    route,
                    gain,
                    held,
                    copies,
                });
            }
        }
        // A held event makes a compatible breaker a single-card answer.
        // Process it before counting pairs for that same breaker.
        events.sort_by_key(|e| !e.held);
        let groups = std::array::from_fn(|_| Group {
            singles: 0,
            paired: vec![0; events.len()],
            solo_events: vec![false; events.len()],
        });
        Self {
            events,
            groups,
            last: [0; 4],
        }
    }

    /// A revealed entry can carry its real fee and consumed copy
    /// into the next attack.
    pub(super) fn known_entries(
        &self,
    ) -> impl Iterator<Item = (ProjectedEvent, Guard, i64, i64)> + '_ {
        self.events
            .iter()
            .filter(|e| e.held)
            .filter_map(|e| Some((e.quote, *e.route.as_ref()?.first()?, e.setup, e.gain)))
    }

    /// A search card is a single potential draw even if several different
    /// breakers would work. It uses the install discount and frees its
    /// memory before paying the printed price of the selected program.
    pub(super) fn program_search(
        &mut self,
        seat: &Seat<'_>,
        attack: &Attack,
        targets: &[(Guard, PrintId)],
    ) -> bool {
        let runner = &seat.view.runner;
        if targets.is_empty() || runner.deck <= 0 {
            return false;
        }
        let Some(pool) = seat.opponent else {
            return false;
        };
        for &id in pool.keys().filter(|id| id.card().kind == Kind::Program) {
            let Some(fee) = definition(id).and_then(Definition::program_search_fee) else {
                continue;
            };
            if i64::from(id.card().memory.unwrap_or_default()) > runner.max_memory - runner.memory {
                continue;
            }
            let held = seat.memory.knowledge.held(id.name());
            let copies = seat.memory.knowledge.possible(seat.opponent, id.name()) as usize;
            if !held && copies == 0 {
                continue;
            }
            let Some(price) =
                seat.install_cost(id, InstallFrom::Standard(0), None, InstallWindow::NextTurn)
            else {
                continue;
            };
            let (cash, used) = seat.install_payment(id, price, None, 0);
            let choices: Vec<_> = targets
                .iter()
                .filter_map(|&(wall, target)| {
                    let price = seat.install_cost(
                        target,
                        InstallFrom::Standard(0),
                        None,
                        InstallWindow::NextTurnAfterProgram,
                    )?;
                    let (due, _) = seat.install_payment(target, price, None, used);
                    Some((wall, due + cash + i64::from(fee)))
                })
                .collect();
            if self.choices(
                attack,
                &choices,
                Setup::Install {
                    copies: if held { 0 } else { copies },
                    program: true,
                },
                None,
            ) {
                return true;
            }
        }
        false
    }

    /// Return true if all the required cards are known to be held.
    pub(super) fn choices(
        &mut self,
        attack: &Attack,
        alternatives: &[(Guard, i64)],
        preparation: Setup,
        via: Option<Guard>,
    ) -> bool {
        let (copies, clicks, cards, debit) = match preparation {
            Setup::Ready => (0, 0, 0, EventDebit::default()),
            Setup::Install { copies, program } => (
                copies,
                i64::from(!program || !attack.install_during_run),
                1,
                EventDebit::default(),
            ),
            Setup::Removal { copies, play } => (
                copies,
                i64::from(play.clicks),
                play.cards as i64,
                play.debit,
            ),
        };
        let direct = Attack {
            funding: attack.funding - debit.shared,
            ..*attack
        };
        let mut last = None;
        for (draws, group) in self.groups.iter_mut().enumerate().take(1 + attack.draws) {
            let setup = draws as i64 + clicks;
            let grip = attack.grip + draws as i64 - cards;
            if grip < 0 {
                continue;
            }
            if alternatives
                .iter()
                .any(|&(guard, price)| direct.affordable(guard, setup, price + debit.pool, grip))
            {
                if copies == 0 {
                    return true;
                }
                group.singles += copies;
                last = Some(draws);
                continue;
            }
            for (i, event) in self.events.iter().enumerate() {
                // This quote includes the installed rig only. Do not reuse
                // its bypass after adding a hypothetical breaker or host.
                if event.route.is_some() && cards != 0 || grip < event.quote.cards as i64 {
                    continue;
                }
                // The two prints have different titles and their repeat
                // taxes are fixed. Spend from the earlier play's remainder.
                let (prep, play) = match preparation {
                    Setup::Removal { mut play, .. } if !event.before_install => (
                        debit,
                        play.remaining.pay(event.quote.print, event.quote.price),
                    ),
                    Setup::Removal { play, .. } => {
                        let mut funds = event.quote.remaining;
                        (funds.pay(play.print, play.price), event.quote.debit)
                    }
                    _ => (debit, event.quote.debit),
                };
                if !alternatives.iter().any(|&(guard, price)| {
                    // Pay from the pre-run accounts first. Only an
                    // unrestricted payout can then pay for setup.
                    let price = price + prep.pool;
                    let early = if event.before_install {
                        price.min(event.gain)
                    } else {
                        0
                    };
                    let funded = Attack {
                        funding: attack.funding - prep.shared - play.shared + event.gain - early,
                        ..*attack
                    };
                    funded.affordable(
                        if let Some(route) = &event.route {
                            route[draws]
                        } else if event.quote.print.card().has_subtype("run") {
                            via.unwrap_or(guard)
                        } else {
                            guard
                        },
                        setup + event.setup,
                        price - early + play.pool,
                        grip - event.quote.cards as i64,
                    )
                }) {
                    continue;
                }
                if event.held {
                    if copies == 0 {
                        return true;
                    }
                    group.singles += copies;
                    last = Some(draws);
                    break;
                } else if copies == 0 {
                    group.solo_events[i] = true;
                } else {
                    group.paired[i] += copies;
                }
            }
        }
        if let Some(at) = last {
            self.last[at] += copies;
        }
        false
    }

    pub(super) fn grip_risk(&self, pool: usize, seen: usize) -> f64 {
        self.groups[0].chance(&self.events, pool, seen)
    }

    pub(super) fn risk(&self, pool: usize, seen: usize) -> f64 {
        // A Runner can stop drawing early if an expensive breaker
        // arrives. If it doesn't, they can keep looking for a cheaper
        // answer. Count each copy once, at its latest payable draw.
        let mut deadlines = self.last;
        for (i, event) in self.events.iter().enumerate() {
            if let Some(last) = self.groups.iter().rposition(|g| g.solo_events[i]) {
                deadlines[last] += event.copies;
            }
        }
        let mut singles = crate::plans::window::Chances::new(pool);
        for (draws, copies) in deadlines.into_iter().enumerate() {
            singles.add(copies, seen + draws);
        }
        // Pairs and singles can use the same physical cards. Take the
        // strongest lower bound without assuming independent samples.
        self.groups
            .iter()
            .enumerate()
            .take(1 + pool.saturating_sub(seen))
            .map(|(draws, group)| group.chance(&self.events, pool, seen + draws))
            .fold(singles.hit(), f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Corp, id};

    #[test]
    fn one_bypass_opens_a_single_funded_guard_but_not_two() {
        let mut v = position(Corp, "action");
        v.corp.credits = 10;
        v.runner.hand_size = 3;
        v.runner.deck = 7;
        v.runner.credits = 4;
        let pool = List::from([(id("inside_job").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&pool),
                ..Default::default()
            },
        );
        let mut wall = Seen {
            id: Some(id("palisade").unwrap()),
            uid: "inner".into(),
            ..Default::default()
        };
        let room = Server {
            id: "remote1".into(),
            ice: vec![wall.clone()],
            ..Default::default()
        };
        let prize = Seen {
            id: Some(id("offworld_office").unwrap()),
            ..Default::default()
        };
        wall.uid = "outer".into();
        assert!(seat.contest_risk(&room, Layer::Current, 10, &prize) > 0.);
        assert_eq!(
            seat.reveal_risk(&room, Layer::Outside(&wall), 10, 0, &prize),
            0.
        );
    }

    #[test]
    fn a_single_hosted_charge_can_ignore_the_corps_optional_draw_and_shuffle() {
        let mut v = position(Corp, "action");
        v.runner.hand_size = 4;
        v.runner.deck = 6;
        v.runner.credits = 4;
        v.corp.credits = 24;
        let pool = List::from([(id("botulus").unwrap(), 1)]);
        let memory = Memory::default();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&pool),
                ..Default::default()
            },
        );
        let prize = Seen {
            id: Some(id("offworld_office").unwrap()),
            ..Default::default()
        };
        let mut room = Server {
            id: "remote1".into(),
            ..Default::default()
        };
        for uid in ["inner", "outer"] {
            room.ice.push(Seen {
                id: Some(id("sleipnir").unwrap()),
                uid: uid.into(),
                ..Default::default()
            });
            let risk = seat.reveal_risk(&room, Layer::Current, 24, 0, &prize);
            assert_eq!(risk > 0., room.ice.len() == 1);
        }
    }

    #[test]
    fn a_host_lost_before_the_first_runner_click_cannot_cover_a_score() {
        let mut v = position(Corp, "action");
        v.active = Corp;
        let mut virus = Seen {
            id: Some(id("parasite").unwrap()),
            ..Default::default()
        };
        virus.counters.virus = 1;
        let mut room = Server {
            id: "remote1".into(),
            ice: vec![Seen {
                id: Some(id("enigma").unwrap()),
                uid: "wall".into(),
                rezzed: true,
                subs: trace7_rules::observation::row::printed_rows(id("enigma").unwrap(), None),
                strength: Some(1),
                hosted: vec![virus],
                ..Default::default()
            }],
            ..Default::default()
        };
        let memory = Memory::default();
        let s = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                ..Default::default()
            },
        );
        let prize = id("offworld_office").unwrap();
        let reaches =
            |room: &Server| s.can_contest(room, prize, s.coverage_with(room, 8, Layer::Current));
        assert!(reaches(&room));
        assert!(!s.host_expires(&room.ice[0], true));
        room.ice[0].strength = Some(2);
        assert!(!reaches(&room));
    }

    #[test]
    fn pay_one_bioroid_to_save_clicks_for_a_later_row() {
        let mut v = position(Corp, "action");
        v.corp.credits = 12;
        v.runner.credits = 7;
        let face = |print: &str| Seen {
            id: Some(id(print).unwrap()),
            subs: trace7_rules::observation::row::printed_rows(id(print).unwrap(), None),
            uid: print.into(),
            ..Default::default()
        };
        let room = Server {
            id: "remote1".into(),
            ice: vec![face("tollbooth"), face("eli_1_0")],
            ..Default::default()
        };
        let memory = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        let prize = id("offworld_office").unwrap();
        for (print, crosses) in [("always_be_running", false), ("corroder", true)] {
            v.rig.push(face(print));
            let seat = Seat::new(&v, &memory, ctx);
            let guard = seat.coverage_with(&room, 12, Layer::Current);
            assert_eq!(seat.can_contest(&room, prize, guard), crosses, "{guard:?}");
            if crosses {
                assert!(
                    guard
                        .passages()
                        .any(|(clicks, cash)| clicks == 2 && (cash - 7.).abs() < 1e-9),
                    "{guard:?}"
                );
            }
        }
    }

    #[test]
    fn removal_answers_a_credit_threshold_but_not_two_separate_guards() {
        let mut v = position(Corp, "action");
        v.corp.credits = 8;
        v.runner.credits = 4;
        v.runner.hand_size = 3;
        v.runner.deck = 7;
        let card = id("arruaceiras_crew").unwrap();
        let memory = Memory::default();
        let pool = List::from([(card, 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&pool),
            ..Default::default()
        };
        let mut wall = Seen {
            id: Some(id("whitespace").unwrap()),
            uid: "first".into(),
            ..Default::default()
        };
        let room = Server {
            id: "remote1".into(),
            ice: vec![wall.clone()],
            ..Default::default()
        };
        let prize = Seen {
            id: Some(id("offworld_office").unwrap()),
            ..Default::default()
        };
        let seat = Seat::new(&v, &memory, ctx);
        assert!(seat.coverage_with(&room, 8, Layer::Current).stop);
        assert!(seat.contest_risk(&room, Layer::Current, 8, &prize) > 0.);
        v.rig.push(Seen {
            id: Some(card),
            uid: "crew".into(),
            ..Default::default()
        });
        wall.uid = "second".into();
        let seat = Seat::new(&v, &memory, ctx);
        let answer = seat.coverage_with(&room, 8, Layer::Current);
        assert!(!answer.stop);
        assert_eq!(answer.toll, 2);
        assert!(seat.coverage_with(&room, 8, Layer::Outside(&wall)).stop);
    }

    #[test]
    fn a_public_run_strength_bonus_opens_a_fixed_strength_lock() {
        let mut v = position(Corp, "action");
        v.corp.credits = 8;
        let mut room = Server {
            id: "remote1".into(),
            ice: vec![Seen {
                id: Some(id("lotus_field").unwrap()),
                uid: "wall".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let memory = Memory::default();
        let ctx = Context {
            level: ARCHITECT,
            ..Default::default()
        };
        for (print, stop) in [("yog_0", true), ("net_ready_eyes", false)] {
            v.rig.push(Seen {
                id: Some(id(print).unwrap()),
                uid: print.into(),
                ..Default::default()
            });
            let seat = Seat::new(&v, &memory, ctx);
            for lane in ["remote1", "hq"] {
                room.id = lane.into();
                assert_eq!(seat.coverage_with(&room, 8, Layer::Current).stop, stop);
            }
        }
    }

    #[test]
    fn power_answers_a_planned_rez_on_either_lane_only_while_it_lasts() {
        let mut v = position(Corp, "action");
        v.corp.credits = 16;
        v.runner.hand_size = 3;
        v.runner.deck = 7;
        v.runner.credits = 10;
        let card = id("d4v1d").unwrap();
        let memory = Memory::default();
        let pool = List::from([(card, 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&pool),
            ..Default::default()
        };
        let mut outer = Seen {
            id: Some(id("tollbooth").unwrap()),
            uid: "inner".into(),
            ..Default::default()
        };
        let mut room = Server {
            id: "remote1".into(),
            ice: vec![outer.clone()],
            ..Default::default()
        };
        let prize = Seen {
            id: Some(id("offworld_office").unwrap()),
            ..Default::default()
        };
        let seat = Seat::new(&v, &memory, ctx);
        assert!(seat.contest_risk(&room, Layer::Current, 16, &prize) > 0.);
        let mut breaker = Seen {
            id: Some(card),
            uid: "tool".into(),
            ..Default::default()
        };
        breaker.counters.power = 1;
        v.rig.push(breaker);
        outer.uid = "outer".into();
        let seat = Seat::new(&v, &memory, ctx);
        for lane in ["remote1", "hq"] {
            room.id = lane.into();
            let single = seat.coverage_with(&room, 16, Layer::Current);
            assert!(!single.stop);
            assert_eq!(single.toll, 3);
            assert!(seat.coverage_with(&room, 16, Layer::Outside(&outer)).stop);
        }
    }

    #[test]
    fn economy_can_pay_a_later_install_but_needs_its_own_buy_in_first() {
        let mut v = position(Corp, "action");
        v.corp.credits = 6;
        v.runner.hand_size = 4;
        v.runner.deck = 6;
        let room = Server {
            id: "remote1".into(),
            ice: vec![Seen {
                id: Some(id("palisade").unwrap()),
                uid: "wall".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let prize = Seen {
            id: Some(id("napd_contract").unwrap()),
            ..Default::default()
        };
        for (bank, expected) in [(3, 0.), (4, 4. * 3. / (10. * 9.))] {
            v.runner.credits = bank;
            let memory = Memory::default();
            let pool = List::from([
                (id("corroder").unwrap(), 1),
                (id("sure_gamble").unwrap(), 1),
            ]);
            let s = Seat::new(
                &v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&pool),
                    ..Default::default()
                },
            );
            // One credit, transaction, install, run. The extra credit
            // unlocks the transaction. Both cards must already be held.
            let got = s.reveal_risk(&room, Layer::Current, 6, 0, &prize);
            assert!((got - expected).abs() < 1e-9, "{bank}: {got}");
        }
    }

    #[test]
    fn an_unfunded_breaker_needs_a_run_event_in_the_same_hidden_hand() {
        let mut v = position(Corp, "action");
        v.corp.credits = 6;
        v.runner.credits = 0;
        v.runner.hand_size = 5;
        v.runner.limit = 5;
        v.runner.deck = 22;
        let room = Server {
            id: "remote1".into(),
            ice: vec![Seen {
                id: Some(id("palisade").unwrap()),
                uid: "wall".into(),
                ..Default::default()
            }],
            root: vec![Seen {
                id: Some(id("offworld_office").unwrap()),
                uid: "agenda".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let odds = |breaker, events| {
            let pool = List::from([
                (id("mayfly").unwrap(), breaker),
                (id("overclock").unwrap(), events),
                (id("sure_gamble").unwrap(), 27 - breaker - events),
            ]);
            let memory = Memory::default();
            let seat = Seat::new(
                &v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&pool),
                    ..Default::default()
                },
            );
            seat.reveal_risk(&room, Layer::Current, 6, 0, &room.root[0])
        };
        // One of the five is the remaining Mayfly and at least one of
        // the four others must be one of the two Overclocks.
        let exact = (5. / 27.) * (1. - (24. * 23. * 22. * 21.) / (26. * 25. * 24. * 23.));
        assert!((odds(1, 2) - exact).abs() < 1e-9);
        assert_eq!(odds(1, 0), 0.);
        assert_eq!(odds(0, 2), 0.);
    }
}
