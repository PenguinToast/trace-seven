//! A possible game-ending steal and a block can be the same physical
//! card. Score the better prospect, without counting that card twice.
use super::*;
use crate::prizes::{combinations, prize};
use trace7_rules::cards::Target;

#[derive(Clone, Copy)]
enum Pile {
    Rd { seen: usize },
    Hq { size: usize, held: usize },
}

impl Pile {
    fn hit(self, slots: usize, prizes: usize, width: usize) -> f64 {
        if slots == 0 || prizes == 0 || prizes > slots {
            return 0.;
        }
        let chance = |n: usize| {
            let n = n.min(slots);
            1. - combinations(slots - prizes, n) / combinations(slots, n)
        };
        match self {
            Self::Rd { seen } => chance(width.saturating_sub(seen)),
            Self::Hq { held: 0, .. } => chance(width),
            // A random HQ access can draw a known miss. Marginalize over
            // the number of accesses that actually sample the unseen pool.
            Self::Hq { size, held } => {
                let unknown = size.saturating_sub(held);
                (width.saturating_sub(held)..=width.min(unknown))
                    .map(|n| combinations(unknown, n) * combinations(held, width - n) * chance(n))
                    .sum::<f64>()
                    / combinations(size, width)
            }
        }
    }
}

impl Seat<'_> {
    pub(super) fn closing_pressure(
        &self,
        site: &Server,
        access: Access,
        via: Option<PrintId>,
        after: &Approach,
        clicks: i64,
    ) -> f64 {
        let Some(list) = self.opponent else {
            return 0.;
        };
        let v = self.view;
        let name = site.id.as_str();
        if (!near_win(&v.runner, 3) && !near_win(&v.corp, 3))
            || access == Access::Bottom
            || self.memory.runs.repeated(v, name, self.level, true, false)
        {
            return 0.;
        }
        let memory = &self.memory.knowledge;
        let held = memory.known_hq().count();
        let rd = name == "rd";
        let size = if rd {
            v.corp.deck.max(0) as usize
        } else {
            v.corp.hand_size
        };
        let pile = if rd {
            Pile::Rd {
                seen: memory.prefix().count(),
            }
        } else {
            Pile::Hq { size, held }
        };
        let mut width = 1 + match access {
            Access::Virus => self
                .rig()
                .find(|p| p.id == via)
                .map_or(0, |p| p.counters.virus),
            Access::Extra(n) => i64::from(n),
            Access::UnusedMemory(n) => {
                (v.runner.max_memory - v.runner.memory).clamp(0, i64::from(n))
            }
            _ => 0,
        };
        for m in self.rig().filter_map(rules).flat_map(|d| d.modifiers) {
            match *m {
                Modifier::FirstBreachHq(n) if !rd && self.memory.runs.visits("hq") == 0 => {
                    width += i64::from(n)
                }
                Modifier::ExtraBreach(Target::Rd, n) if rd => width += i64::from(n),
                Modifier::ExtraBreach(Target::Hq, n) if !rd => width += i64::from(n),
                _ => (),
            }
        }
        let width = size.min(width.max(0) as usize);
        if width == 0 {
            return 0.;
        }
        let mut slots = 0;
        let mut wins = 0;
        let mut blocks = 0;
        for &id in list.keys() {
            let copies = usize::from(memory.possible(Some(list), id.name()));
            let known = memory
                .known_hq()
                .chain(memory.prefix())
                .filter(|&p| p == id)
                .count();
            let Some(count) = copies.checked_sub(known) else {
                return 0.;
            };
            slots += count;
            if count == 0 || id.card().kind != Kind::Agenda {
                continue;
            }
            let Some((price, action, cards)) = self.future_steal(site, id) else {
                continue;
            };
            if price > after.credits || action > clicks || cards > after.grip {
                continue;
            }
            if prize(id, false).is_some_and(|n| near_win(&v.runner, n as i64)) {
                wins += count;
            }
            if near_win(&v.corp, i64::from(id.card().points.unwrap_or_default())) {
                blocks += count;
            }
        }
        // Face-down ice and additional root slots cannot contain agendas.
        for server in &v.servers {
            slots = slots.saturating_sub(server.ice.iter().filter(|p| p.id.is_none()).count());
            let remote = !matches!(server.id.as_str(), "rd" | "hq" | "archives");
            let hidden = server.root.iter().filter(|p| p.id.is_none()).count();
            slots = slots.saturating_sub(hidden.saturating_sub(usize::from(remote)));
        }
        if slots + held + memory.prefix().count() < v.corp.deck.max(0) as usize + v.corp.hand_size {
            return 0.;
        }
        let win = pile.hit(slots, wins, width);
        let block = pile.hit(slots, blocks, width);
        if win == 0.
            && v.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.id.is_none() && p.counters.advancement > 0 && memory.known_root(&p.uid).is_none()
            })
        {
            return 0.;
        }
        if block == 0.
            && width == 1
            && (after.credits < self.credits || after.grip < 3)
            && self
                .hand
                .iter()
                .chain(self.rig())
                .filter_map(rules)
                .any(|d| {
                    d.play
                        .iter()
                        .any(|e| matches!(e,Effect::StartRun(p) if p.extra_access!=Access::None))
                        || d.modifiers.iter().any(|m| {
                            matches!(m, Modifier::FirstBreachHq(_) | Modifier::ExtraBreach(..))
                        })
                })
        {
            return 0.;
        }
        12.5 * win.max(0.6 * block) + win * (0.6 * after.drained.clamp(0, 5) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    fn card(name: &str) -> Seen {
        Seen {
            uid: name.into(),
            id: Some(id(name).unwrap()),
            ..Default::default()
        }
    }

    #[test]
    fn one_payable_prize_can_both_win_and_block_without_being_counted_twice() {
        let mut v = position(Runner, "action");
        v.runner.points = 6;
        v.corp.points = 6;
        v.corp.deck = 40;
        v.corp.identity = Some(id("the_syndicate_profit_over_principle").unwrap());
        let mut tool = card("conduit");
        tool.counters.virus = 2;
        let via = tool.id;
        v.rig.push(tool);
        let rd = Server {
            id: "rd".into(),
            ..Default::default()
        };
        let list = List::from([(id("hedge_fund").unwrap(), 39), (id("bellona").unwrap(), 1)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&list),
            ..Default::default()
        };
        let quote = |v: &Observation, credits, access| {
            let mut memory = Memory::default();
            memory.knowledge.observe(v, ARCHITECT, true);
            let after = Approach {
                credits,
                drained: 5,
                grip: 3,
                risk: 0,
                anonymous: 0,
                clicks: 1,
            };
            Seat::new(v, &memory, ctx).closing_pressure(&rd, access, via, &after, 1)
        };
        assert_eq!(quote(&v, 4, Access::None), 0.);
        let single = quote(&v, 5, Access::None);
        let triple = quote(&v, 5, Access::Virus);
        v.phase = "access";
        v.run = Some(Default::default());
        v.focus = Some(card("hedge_fund"));
        v.access_server = Some("rd".into());
        v.access_index = 1;
        v.access_total = Some(1);
        assert_eq!(quote(&v, 5, Access::None), 0.);
        v.run = None;
        v.focus = None;
        v.phase = "action";
        v.corp.deck = 1;
        v.corp.discard = (0..39)
            .map(|i| Seen {
                uid: i.to_string(),
                ..card("hedge_fund")
            })
            .collect();
        let certain = quote(&v, 5, Access::None);
        assert_eq!(certain, 15.5);
        assert!((single / certain - 1. / 40.).abs() < 1e-9);
        assert!((triple / certain - 3. / 40.).abs() < 1e-9);
    }

    #[test]
    fn two_random_hq_accesses_can_land_on_known_misses() {
        // The only unknown card is selected with probability 2/3.
        // It is one of four unknown positions that could hold the prize.
        let blind = Pile::Hq { size: 3, held: 2 }.hit(4, 1, 2);
        let certain = Pile::Hq { size: 1, held: 0 }.hit(1, 1, 1);
        assert!((blind / certain - 1. / 6.).abs() < 1e-9);
    }
}
