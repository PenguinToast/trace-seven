//! A breaker and a run event can be good together even when neither
//! is an answer alone. Both are sampled from one hidden hand.
use super::*;
use trace7_rules::cards::Target;

struct Funding {
    run_event: bool,
    before_install: bool,
    setup: i64,
    price: i64,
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
    pub(super) fn new(seat: &Seat<'_>, list: &List, room: &Server, change: Layer<'_>) -> Self {
        let mut events = Vec::new();
        for &id in list.keys().filter(|id| id.card().kind == Kind::Event) {
            let Some(d) = definition(id) else {
                continue;
            };
            let (gain, before_install) = if let Some(step) = d.play_runs().next()
                && step.run.credits > 0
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
            let held = seat.memory.knowledge.held(id.name());
            let copies = seat.memory.knowledge.possible(seat.opponent, id.name()) as usize;
            if copies > 0 || held {
                events.push(Funding {
                    run_event: id.card().has_subtype("run"),
                    before_install,
                    setup: i64::from(trace7_rules::printed_play_clicks(id))
                        - i64::from(!before_install),
                    price: i64::from(id.card().cost.unwrap_or_default()),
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

    // Return true if all the required cards are known to be held.
    pub(super) fn consider(
        &mut self,
        attack: &Attack,
        guard: Guard,
        price: i64,
        tool: Option<usize>,
    ) -> bool {
        self.consider_any(attack, &[(guard, price)], tool)
    }

    /// A search card is a single potential draw even if several different
    /// breakers would work. It uses the install discount and frees its
    /// memory before paying the printed price of the selected program.
    pub(super) fn program_search(
        &mut self,
        seat: &Seat<'_>,
        attack: &Attack,
        targets: &[(Guard, i64)],
        discount: i64,
    ) -> bool {
        let runner = &seat.view.runner;
        if targets.is_empty() || runner.deck <= 0 {
            return false;
        }
        let Some(pool) = seat.opponent else {
            return false;
        };
        for &id in pool.keys().filter(|id| id.card().kind == Kind::Program) {
            let price = i64::from(id.card().cost.unwrap_or_default());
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
            let cost = i64::from(fee) + (price - discount).max(0);
            let choices: Vec<_> = targets.iter().map(|&(wall, n)| (wall, n + cost)).collect();
            if self.choices(
                attack,
                &choices,
                Some(if held { 0 } else { copies }),
                None,
                true,
            ) {
                return true;
            }
        }
        false
    }

    pub(super) fn consider_any(
        &mut self,
        attack: &Attack,
        alternatives: &[(Guard, i64)],
        tool: Option<usize>,
    ) -> bool {
        self.choices(attack, alternatives, tool, None, true)
    }

    pub(super) fn consider_install(
        &mut self,
        attack: &Attack,
        guard: Guard,
        via: Option<Guard>,
        price: i64,
        copies: usize,
        program: bool,
    ) -> bool {
        self.choices(attack, &[(guard, price)], Some(copies), via, program)
    }

    fn choices(
        &mut self,
        attack: &Attack,
        alternatives: &[(Guard, i64)],
        tool: Option<usize>,
        via: Option<Guard>,
        program: bool,
    ) -> bool {
        let install = i64::from(tool.is_some() && (!program || !attack.install_during_run));
        let copies = tool.unwrap_or(0);
        let mut last = None;
        for (draws, group) in self.groups.iter_mut().enumerate().take(1 + attack.draws) {
            let setup = draws as i64 + install;
            let grip = attack.grip + draws as i64 - i64::from(tool.is_some());
            if alternatives
                .iter()
                .any(|&(guard, price)| attack.affordable(guard, setup, price, grip))
            {
                if copies == 0 {
                    return true;
                }
                group.singles += copies;
                last = Some(draws);
                continue;
            }
            for (i, event) in self.events.iter().enumerate() {
                if !alternatives.iter().any(|&(guard, price)| {
                    // The event's fee must come from the bank. An
                    // unrestricted payout can then pay setup. Only
                    // its unspent part is left to cross and steal.
                    let early = if event.before_install {
                        price.min(event.gain)
                    } else {
                        0
                    };
                    let funded = Attack {
                        funding: attack.funding + event.gain - early,
                        ..*attack
                    };
                    funded.affordable(
                        if event.run_event {
                            via.unwrap_or(guard)
                        } else {
                            guard
                        },
                        setup + event.setup,
                        price - early + event.price,
                        grip - 1,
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
