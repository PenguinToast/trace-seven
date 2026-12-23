//! Plan from an uninterrupted prefix of R&D already inspected by the Runner.
//! The breach and turn forecasts use the same steal, retaliation and trash fees.
use super::access::{Breach, Funding, Outcome};
use super::*;
use trace7_rules::cards::{AlternativeBreach, Central};

impl Seat<'_> {
    fn rd_line(
        &self,
        known: impl IntoIterator<Item = PrintId>,
        funds: Funding,
        clicks: i64,
        width: usize,
    ) -> i64 {
        let rd = self.server("rd");
        let mut plan = Breach::start(self, funds, clicks);
        let mut remaining = width;
        let mut trips = 0;
        let mut clear = true;
        for id in known {
            if remaining == 0 {
                if !clear
                    || !rd.ice.is_empty()
                    || !rd.root.is_empty()
                    || trips >= 3
                    || plan.clicks == 0
                {
                    break;
                }
                trips += 1;
                plan.clicks -= 1;
                plan.funds.temporary = 0;
                remaining = 1;
            }
            remaining -= 1;
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            match plan.visit(self, rd, &card, false) {
                None => break,
                Some(Outcome::Leave) => {
                    // Optional purchases are worthwhile only to uncover the next
                    // known card. A single multi-access skips blockers for free.
                    if remaining == 0
                        && let Some(funds) = self.purchase(&card, false, true, plan.funds)
                    {
                        plan.funds = funds;
                    } else {
                        clear = false;
                    }
                }
                Some(_) => {}
            }
            if plan.points >= self.view.runner.goal {
                break;
            }
        }
        plan.points - self.view.runner.points
    }

    fn for_rd(&self, temporary: i64) -> Funding {
        Funding {
            cash: self.credits,
            cards: self.hand.len() as i64,
            temporary,
            ..Default::default()
        }
    }

    pub(super) fn ordered_choice(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT || v.phase != "choice" {
            return None;
        }
        let source = v.focus.as_ref()?;
        let d = rules(source)?;
        let rd = self.server("rd");
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ReplaceRevealTrash(_)))
            && self.clicks > 0
        {
            let known = || self.memory.knowledge.prefix();
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let at = a.deck_position?.checked_sub(1)?;
                    let points = self.rd_line(
                        known()
                            .enumerate()
                            .filter_map(|(j, p)| (j != at).then_some(p)),
                        self.for_rd(0),
                        self.clicks - 1,
                        1,
                    );
                    let archive = self.server("archives");
                    let recover = (archive.ice.is_empty() && archive.root.is_empty() && agenda(a))
                        .then(|| self.future_steal(archive, a.id?))
                        .flatten()
                        .filter(|&(cash, clicks, cards)| {
                            cash <= self.credits
                                && clicks < self.clicks
                                && cards <= self.hand.len() as i64
                        })
                        .and_then(|_| prizes::prize(a.id?, true))
                        .unwrap_or_default() as i64;
                    let value = points.max(recover);
                    (value > 0).then_some((value, std::cmp::Reverse(i)))
                })
                .max()
                .map(|(_, i)| i.0);
        }
        self.opponent?;
        let Some(AlternativeBreach::OrderTop { power, .. }) = d.alternative_breach else {
            return None;
        };
        if v.offers.iter().any(|a| a.answer.is_some()) {
            let follow =
                self.clicks > 0 && (source.counters.power > i64::from(power) || rd.ice.is_empty());
            let temporary = v.run.as_ref().map_or(0, |r| r.credits);
            let now = self.rd_line(
                self.memory.knowledge.prefix(),
                self.for_rd(temporary),
                self.clicks,
                1,
            );
            let replace = follow && now == 0;
            return v.offers.iter().position(|a| a.answer == Some(replace));
        }
        v.offers
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                if a.unselect || a.deck_position.is_none() || !agenda(a) {
                    return None;
                }
                let points = self.rd_line([a.id?], self.for_rd(0), (self.clicks - 1).max(0), 1);
                (points > 0).then_some((points, std::cmp::Reverse(i)))
            })
            .max()
            .map(|(_, i)| i.0)
    }

    pub(super) fn known_rd_finish(&self) -> Option<usize> {
        self.opponent?;
        let known = || self.memory.knowledge.prefix();
        if known().next()?.card().kind != Kind::Agenda || self.clicks == 0 {
            return None;
        }
        let rd = self.server("rd");
        let direct = self.view.offers.iter().position(|a| {
            if a.kind != "ability" || a.early_answer {
                return false;
            }
            rules(a).is_some_and(|d| {
                d.abilities.iter().any(|ability| {
                    ability.mode.and_then(|m| m.id) == a.ability_mode
                        && matches!(
                            ability.effects(),
                            [Effect::Breach {
                                server: Central::Rd,
                                ..
                            }]
                        )
                })
            })
        });
        let run = || {
            self.view.offers.iter().position(|a| {
                !a.early_answer && a.kind == "run" && a.server.as_deref() == Some("rd")
            })
        };
        let action = direct.or_else(run)?;
        let mut funds = self.for_rd(0);
        let mut clicks = self.clicks - 1;
        if direct.is_none() {
            let crossing = self.repeat_cost(rd, action)?;
            clicks -= crossing.clicks;
            funds.cash -= crossing.credits;
            funds.cards -= crossing.cards;
        } else {
            funds.cash -= cost(&self.view.offers[action]);
        }
        if funds.cash < 0 || funds.cards < 0 || clicks < 0 {
            return None;
        }
        near_win(&self.view.runner, self.rd_line(known(), funds, clicks, 1)).then_some(action)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::pilot::Pilot;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn known_blockers_and_each_steal_consume_a_separate_payment() {
        let mut pilot = Pilot::rig(Runner);
        pilot.game.runner.points = 1;
        pilot.opponent = List::from([(id("bellona").unwrap(), 2), (id("spin_doctor").unwrap(), 1)]);
        let v = pilot.observe();
        let seat = Seat::new(&v, &pilot.memory, pilot.context());
        let rd = ["bellona", "spin_doctor", "bellona"].map(|card| id(card).unwrap());
        let price = |cash, clicks, temporary| {
            seat.rd_line(
                rd,
                Funding {
                    cash,
                    temporary,
                    cards: 3,
                    ..Default::default()
                },
                clicks,
                1,
            )
        };
        assert_eq!(price(12, 2, 0), 6);
        assert_eq!(price(11, 2, 0), 3);
        assert_eq!(price(12, 1, 0), 3);
        assert_eq!(price(0, 2, 12), 3);
    }
}
