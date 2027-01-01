//! Plan from an uninterrupted prefix of R&D already inspected by the Runner.
//! The breach and turn forecasts use the same steal, retaliation and trash fees.
use super::access::{Breach, Funding, Outcome};
use super::*;
use trace7_rules::cards::{AlternativeBreach, Central};

impl Seat<'_> {
    /// The first click spent during a run can return a card to R&D
    /// regardless of the attacked server. Only count public Archives cards.
    fn can_return_non_agenda(&self) -> bool {
        self.level == ARCHITECT
            && !self.view.runner.passage.lost_click_in_run
            && self
                .view
                .corp
                .active_identity
                .is_some_and(crate::runs::returns_on_click_loss)
            && self
                .view
                .corp
                .discard
                .iter()
                .any(|card| card.id.is_some_and(|id| id.card().kind != Kind::Agenda))
    }

    fn can_reach_below_top(&self) -> bool {
        self.opponent.is_some()
            && self.view.corp.deck > 0
            && self.server("rd").root_slots().is_empty()
            && self.rig().any(|p| {
                !p.suppressed
                    && matches!(
                        rules(p).and_then(|d| d.alternative_breach),
                        Some(AlternativeBreach::Position(2..))
                    )
            })
    }

    pub(super) fn can_cover_rd(&self, site: &Server, lost_click: bool) -> bool {
        lost_click && site.id == "rd" && self.can_return_non_agenda()
    }

    /// A compulsory run doesn't oblige the Runner to pay for passage.
    /// If the whole breach is empty or covered, spending clicks can
    /// replace the Corp's next draw with the same card every turn.
    pub(crate) fn feeds_empty_breach(&self, site: &Server, clicks: i64) -> bool {
        clicks > 0
            && self.view.mission.is_none()
            && self.view.heist.is_none()
            && site.root_slots().is_empty()
            && self.can_return_non_agenda()
            && match site.id.as_str() {
                // Only remembered, untrashable misses substitute for empty
                // slots. One unknown card is still worth reaching.
                "hq" => {
                    self.memory
                        .knowledge
                        .known_hq()
                        .filter(|id| id.card().kind != Kind::Agenda && id.card().trash.is_none())
                        .count()
                        == self.view.corp.hand_size
                }
                "rd" => self.below_cover(Access::None.into(), None).limit == 0,
                _ => false,
            }
            && self.click_repayment(clicks) == 0
            && !self.independent_run_reward(&site.id, None, None)
            && self.run_objective(site, None, 0, 0, 0) == 0
            && !self
                .rig()
                .any(|p| !p.suppressed && boundary::virus_on_central(p) > 0)
    }

    /// A return takes the first top access, even if a root could be
    /// skipped. Only the remaining width reaches the original pile.
    pub(super) fn below_cover(
        &self,
        quota: ProjectedAccess,
        via: Option<PrintId>,
    ) -> ProjectedAccess {
        let ordinary = self.access_width(true, quota, via);
        // A positional replacement can still access the original top
        // instead of the returned card. It never adds a second access.
        let positional = ordinary == 1 && self.can_reach_below_top();
        ProjectedAccess {
            limit: (ordinary - 1).max(i64::from(positional)),
            ..quota
        }
    }

    /// Only the contiguous prefix observed by this seat is reliable. The
    /// bottom of R&D is a different access even on a fully known deck.
    pub(super) fn known_rd_width(
        &self,
        access: impl Into<ProjectedAccess>,
        via: Option<PrintId>,
    ) -> Option<usize> {
        let access = access.into();
        if access.source == Access::Bottom {
            return None;
        }
        self.memory.knowledge.top()?;
        let width = self
            .access_width(true, access, via)
            .min(self.view.corp.deck)
            .max(0) as usize;
        self.memory
            .knowledge
            .prefix()
            .take(width)
            .any(|id| id.card().kind == Kind::Agenda)
            .then_some(width)
    }

    pub(super) fn rd_line(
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
                    || !rd.root_slots().is_empty()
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
            let bid = if id.card().kind == Kind::Agenda {
                self.pile_steal_bid(id)
            } else {
                0
            };
            if bid > 0 {
                // The Corp can deny removal. Do not promise a win or
                // clear a path for another run through this card.
                clear = false;
                let temporary = plan.funds.temporary.min(bid);
                plan.funds.temporary -= temporary;
                plan.funds.cash = (plan.funds.cash - bid + temporary).max(0);
                continue;
            }
            let card = Seen {
                id: Some(id),
                ..Default::default()
            };
            match plan.inspect_rd(self, &card) {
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

    fn positional_breach(&self, rd: &Server) -> Option<usize> {
        let v = self.view;
        let run = v.run.as_ref()?;
        if !rd.root_slots().is_empty()
            || v.run_bottom_access
            || self.access_width(true, Access::None, run.source) != 1
        {
            return None;
        }
        let known = &self.memory.knowledge;
        let amounts = || {
            v.offers.iter().enumerate().filter_map(|(i, a)| {
                let position = usize::try_from(a.amount?).ok()?.checked_sub(1)?;
                Some((i, position, known.depths().get(position).copied().flatten()))
            })
        };
        // Ordinary access keeps the top. Spend the replacement only if
        // another position can improve on that outcome.
        let points = |id| self.rd_line([id], self.for_rd(run.credits), self.clicks, 1);
        if let Some((_, _, i)) = amounts()
            .filter_map(|(i, pos, id)| {
                let gain = points(id?);
                (gain > 0).then_some((gain, std::cmp::Reverse(pos), i))
            })
            .max()
        {
            return (v.offers[i].amount != Some(1)).then_some(i);
        }
        if !known.covered_top(v.turn) && known.top().is_none_or(|id| id.card().trash.is_some()) {
            return None;
        }
        // Unknown positions are equal. Vary the probe across turns so a
        // recurring return cannot make us inspect the same miss forever.
        let mut unseen = amounts().filter(|(_, pos, id)| *pos > 0 && id.is_none());
        let count = unseen.clone().count();
        unseen
            .nth((v.turn.saturating_sub(1) as usize).checked_rem(count)?)
            .map(|(i, _, _)| i)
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
                    let recover =
                        (archive.ice.is_empty() && archive.root_slots().is_empty() && agenda(a))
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
        if matches!(d.alternative_breach, Some(AlternativeBreach::Position(_))) {
            return self.positional_breach(rd);
        }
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
        let width = self.known_rd_width(Access::None, None)?;
        if self.clicks == 0 {
            return None;
        }
        let rd = self.server("rd");
        let direct = self.view.offers.iter().position(|a| {
            if a.kind != OfferKind::Ability || a.early_answer {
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
                !a.early_answer && a.kind == OfferKind::Run && a.server.as_deref() == Some("rd")
            })
        };
        let action = direct.or_else(run)?;
        let crossing = if direct.is_none() {
            if self.changes_known_pile(rd, None) {
                return None;
            }
            // repeat_cost includes the basic run click.
            self.repeat_cost(rd, action)?
        } else {
            let offer = &self.view.offers[action];
            planning::Spend {
                credits: cost(offer),
                clicks: offer.click_cost.max(1),
                cards: 0,
            }
        };
        self.prepare_access(action, crossing, width >= 2, |funds, clicks| {
            near_win(
                &self.view.runner,
                self.rd_line(known(), funds, clicks, width),
            )
        })
    }

    /// Account for the entry first. A winning later access may require
    /// paying for one real economy or draw offer before launching.
    pub(super) fn prepare_access(
        &self,
        action: usize,
        crossing: planning::Spend,
        prepare: bool,
        wins: impl Fn(Funding, i64) -> bool,
    ) -> Option<usize> {
        let payable = |cash: i64, grip: i64, clicks: i64| {
            let funds = Funding {
                cash: cash - crossing.credits,
                cards: grip - crossing.cards,
                ..Default::default()
            };
            let left = clicks - crossing.clicks;
            funds.cash >= 0 && funds.cards >= 0 && left >= 0 && wins(funds, left)
        };
        if payable(self.credits, self.hand.len() as i64, self.clicks) {
            return Some(action);
        }
        // Even if we know the top card, the rebate may make a winning
        // steal affordable without spending the last run click.
        if let Some((i, cash, draw)) = self.inspection_payment()
            && payable(
                self.credits + cash,
                self.hand.len() as i64 + i64::from(draw),
                self.clicks,
            )
        {
            return Some(i);
        }
        if !prepare || self.clicks <= crossing.clicks {
            return None;
        }
        let (sources, bank) = self.setup_actions();
        sources.iter().enumerate().find_map(|(slot, source)| {
            if source.action == action {
                return None;
            }
            let mut next = bank.clone();
            next.pay(self, source, slot)?;
            payable(next.credits, next.grip, next.clicks).then_some(source.action)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::pilot::Pilot;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn access_damage_is_paid_once_even_when_the_steal_is_unaffordable() {
        let pilot = Pilot::rig(Runner);
        let v = pilot.observe();
        let seat = Seat::new(&v, &pilot.memory, pilot.context());
        let points = |first, cash, cards| {
            let known = [first, "project_atlas"].map(|name| id(name).unwrap());
            seat.rd_line(
                known,
                Funding {
                    cash,
                    cards,
                    ..Default::default()
                },
                0,
                2,
            )
        };
        assert_eq!(
            points("fetal_ai", 0, 1),
            0,
            "flatline before the next access"
        );
        assert_eq!(
            points("fetal_ai", 0, 2),
            2,
            "survive and leave the first agenda"
        );
        assert_eq!(points("fetal_ai", 2, 2), 4, "pay the fee and take both");
        assert_eq!(
            points("city_works_project", 0, 0),
            5,
            "installation-only damage"
        );
    }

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
