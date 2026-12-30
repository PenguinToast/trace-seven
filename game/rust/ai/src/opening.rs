//! Compare opening resources with the first turn's threats. Deck
//! registrations describe possible replies, never the hand actually dealt.
use super::*;
use trace7_rules::cards::{Event, effects};

impl Seat<'_> {
    /// Count exposure *after* an available first-turn score. When a
    /// score restores the opening bank, the Corp can use it to defend
    /// the remaining agenda, even if that agenda needs a longer setup.
    fn funded_first_score(&self) -> bool {
        self.hand.iter().filter(agenda).any(|p| {
            let Some(id) = p.print() else { return false };
            let Some(bank) = self.opening_score_bank(p) else {
                return false;
            };
            let gain: i64 = effects(id, Event::Scored)
                .filter_map(|e| e.credit_gain().map(i64::from))
                .sum();
            let after = bank + gain;
            after >= self.credits
                && self.hand.iter().any(|other| {
                    printed(other).is_some_and(|c| {
                        c.kind == Kind::Ice && c.cost.is_some_and(|n| i64::from(n) <= after)
                    })
                })
        })
    }

    /// Installing a draw engine can also make end-of-turn discards
    /// safe. Require the *same copy* to buy a refill and a clickless
    /// recovery, and keep enough to rez an actual central stop.
    fn can_shelter_two_agendas(&self) -> bool {
        self.hand.iter().any(|tool| {
            let Some(id) = tool.print() else { return false };
            let Some(d) = definition(id) else {
                return false;
            };
            if d.archive_recovery().is_none_or(|(_, slots)| slots < 2) {
                return false;
            }
            let draw = d.abilities.iter().any(|a| {
                matches!(a.cost, trace7_rules::cards::Cost::Click(1))
                    && matches!(a.effects(), [Effect::Draw(2..)])
            }) || effects(id, Event::Rezzed).any(|e| matches!(e, Effect::Draw(2..)));
            let cash = self.credits - i64::from(id.card().cost.unwrap_or_default());
            draw && self.hand.iter().filter_map(Seen::print).any(|ice| {
                ice.card().kind == Kind::Ice
                    && ice.card().cost.is_some_and(|fee| i64::from(fee) <= cash)
                    && !definition(ice)
                        .is_some_and(|d| d.rez_cost.is_some_and(|r| r.requires_forfeit()))
                    && trace7_rules::observation::row::printed_rows(ice, None)
                        .iter()
                        .any(|row| row.effect.end == Some("run") || row.effect.no_steal)
            })
        })
    }

    pub(crate) fn opening_price(&self, id: PrintId) -> Option<i64> {
        if id.card().kind == Kind::Event {
            return id.card().cost.map(i64::from);
        }
        self.uncommitted_install(id, InstallWindow::Current, None)
    }

    /// Draw and conditional income can support an early specialist.
    /// Check whether the public registration contains a relevant guard
    /// and whether returning this hand leaves any chance of upgrading.
    fn lacks_opening_plan(&self) -> bool {
        let (Some(own), Some(corp)) = (self.own, self.opponent) else {
            return false;
        };
        let funds = |id: PrintId| {
            let Some(d) = definition(id) else {
                return false;
            };
            let Some(fee) = self.opening_price(id) else {
                return false;
            };
            fee <= self.credits
                && (d
                    .ai
                    .iter()
                    .any(|h| matches!(h, Hint::IndependentIncome | Hint::DeferredIncome))
                    || id.card().kind == Kind::Event
                        && !d.has_play_restrictions()
                        && d.refill()
                            .is_some_and(|p| p.variable.is_none() && p.credits - fee >= 3))
        };
        let hand = || self.hand.iter().filter_map(Seen::print);
        if hand().any(funds) {
            return false;
        }
        let guards: Vec<_> = corp
            .iter()
            .filter_map(|(&id, &n)| {
                let print = id.card();
                let d = definition(id)?;
                if n == 0
                    || print.kind != Kind::Ice
                    || i64::from(print.cost?) > self.view.corp.credits
                    || d.rez_cost.is_some_and(|rule| rule.requires_forfeit())
                    || d.ice.is_some_and(|ice| ice.break_clicks > 0)
                    || d.modifiers.contains(&Modifier::BreakWithGrip)
                {
                    return None;
                }
                trace7_rules::observation::row::printed_rows(id, None)
                    .iter()
                    .any(|r| r.effect.end == Some("run") || r.effect.no_steal)
                    .then_some(print)
            })
            .collect();
        if guards.is_empty() {
            return false;
        }
        // Leave at least one credit to operate the breaker. Class
        // coverage is evidence of a useful install, not a free passage.
        let specialist = |id: PrintId| {
            let Some(b) = definition(id).and_then(|d| d.breaker) else {
                return false;
            };
            self.opening_price(id).is_some_and(|fee| fee < self.credits)
                && b.class
                    .subtype()
                    .is_some_and(|kind| guards.iter().any(|ice| ice.has_subtype(kind)))
        };
        !hand().any(specialist)
            && own
                .iter()
                .any(|(&id, &n)| n > 0 && (funds(id) || specialist(id)))
    }

    pub(super) fn redraw(&self) -> bool {
        if self.level == APPRENTICE || self.hand.is_empty() {
            return false;
        }
        if self.corp() {
            let count = self.hand.iter().filter(agenda).count();
            if count >= 3 {
                return true;
            }
            if self.view.servers.iter().any(|s| !s.ice.is_empty()) {
                return false;
            }
            return !self
                .hand
                .iter()
                .any(|p| printed(p).is_some_and(|c| c.kind == Kind::Ice))
                || count == 2
                    && self.level == ARCHITECT
                    && !self.funded_first_score()
                    && !self.can_shelter_two_agendas();
        }
        if self
            .income_purchase()
            .is_some_and(|(_, fee)| fee <= self.credits + 2)
        {
            return false;
        }
        if let Some(seek) = self.redraw_for_income() {
            return seek;
        }
        if self.view.mission.is_none()
            && self.view.heist.is_none()
            && self
                .hand
                .iter()
                .filter_map(Seen::print)
                .any(|id| self.opening_run_funding(id))
        {
            return false;
        }
        !self.hand.iter().filter_map(rules).any(|d| {
            income(d)
                || matches!(d.play, [Effect::Draw(3..)])
                || d.refill().is_some_and(|terms| terms.draw >= 3)
                || d.pays_after_run()
                || d.ai.iter().any(|h| matches!(h, Hint::ExtraDraw))
        }) || self.lacks_opening_plan()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{position, rezzed_ice};
    use trace7_rules::{Side, id};

    fn opening(side: Side, hand: [&str; 5]) -> Observation {
        let mut v = position(side, "mulligan");
        v.offers = ["keep", "mulligan"]
            .into_iter()
            .map(|kind| Offer {
                kind: trace7_rules::observation::OfferKind::from_key(kind).unwrap(),
                ..Default::default()
            })
            .collect();
        v.corp.credits = 5;
        v.runner.credits = 5;
        v.hand = hand
            .into_iter()
            .map(|name| Seen {
                id: Some(id(name).unwrap()),
                ..Default::default()
            })
            .collect();
        v
    }

    #[test]
    fn keep_early_run_income_only_when_its_payout_can_fund_setup() {
        let mut v = opening(Side::Runner, ["pinhole_threading"; 5]);
        let own = List::from([(id("sure_gamble").unwrap(), 3)]);
        let corp = List::from([(id("ice_wall").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            own: Some(&own),
            opponent: Some(&corp),
            ..Default::default()
        };
        for card in [
            "penumbral_toolkit",
            "red_team",
            "clean_getaway",
            "bravado",
            "transfer_of_wealth",
        ] {
            v.hand[0].id = id(card).ok();
            assert_eq!(
                decide(&v, &Memory::default(), ctx).unwrap().index,
                0,
                "{card}"
            );
        }
        v.corp.credits = 1;
        assert_eq!(decide(&v, &Memory::default(), ctx).unwrap().index, 1);
        v.hand[0].id = id("overclock").ok();
        assert_eq!(decide(&v, &Memory::default(), ctx).unwrap().index, 1);
    }

    #[test]
    fn keep_a_funded_contract_if_success_can_repay_it_early() {
        let mut v = opening(Side::Runner, ["pinhole_threading"; 5]);
        v.hand[0].id = Some(id("temujin_contract").unwrap());
        let own = List::from([(id("sure_gamble").unwrap(), 3)]);
        let corp = List::from([(id("ice_wall").unwrap(), 3)]);
        let ctx = Context {
            level: ARCHITECT,
            practice: true,
            own: Some(&own),
            opponent: Some(&corp),
            ..Default::default()
        };
        v.servers.push(Server {
            id: "archives".into(),
            ..Default::default()
        });
        assert_eq!(decide(&v, &Memory::default(), ctx).unwrap().index, 0);
        v.servers[0].ice.push(rezzed_ice("ice_wall", "wall"));
        assert_eq!(decide(&v, &Memory::default(), ctx).unwrap().index, 1);
    }

    #[test]
    fn distinguish_two_funded_scores_from_two_exposed_prizes() {
        let mut v = opening(
            Side::Corp,
            [
                "project_atlas",
                "project_atlas",
                "ice_wall",
                "hedge_fund",
                "enigma",
            ],
        );
        let pick = |v: &Observation, level| {
            decide(
                v,
                &Memory::default(),
                Context {
                    level,
                    practice: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .index
        };
        assert_eq!(pick(&v, ARCHITECT), 1);
        v.hand[3].id = id("jackson_howard").ok();
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.hand[3].id = id("hedge_fund").ok();
        assert_eq!(pick(&v, 1), 0);
        v.servers.push(Server {
            ice: vec![rezzed_ice("enigma", "gate")],
            ..Default::default()
        });
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.servers.clear();
        for i in 0..2 {
            v.hand[i].id = Some(id("hostile_takeover").unwrap());
        }
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.hand[0].id = id("greenmail").ok();
        v.hand[1].id = id("off_the_books").ok();
        assert_eq!(pick(&v, ARCHITECT), 0);
        v.corp.credits = 1;
        assert_eq!(pick(&v, ARCHITECT), 1);
    }

    #[test]
    fn draw_alone_needs_coverage_but_an_unconditional_run_payout_does_not() {
        let mut v = opening(
            Side::Runner,
            ["diesel", "corroder", "jailbreak", "surfer", "surfer"],
        );
        let own = List::from([(id("sure_gamble").unwrap(), 3)]);
        let pick = |v: &Observation, guard, own: &List| {
            let corp = List::from([(id(guard).unwrap(), 3)]);
            decide(
                v,
                &Memory::default(),
                Context {
                    level: ARCHITECT,
                    practice: true,
                    own: Some(own),
                    opponent: Some(&corp),
                    roll: None,
                },
            )
            .unwrap()
            .index
        };
        assert_eq!(pick(&v, "ice_wall", &own), 0);
        assert_eq!(pick(&v, "enigma", &own), 1);
        assert_eq!(pick(&v, "tollbooth", &own), 0);
        // Without an upgrade in the deck, keep the current hand.
        assert_eq!(
            pick(&v, "enigma", &List::from([(id("corroder").unwrap(), 3)])),
            0
        );
        // Even when Enigma ends this run, six credits are paid.
        v.hand[0].id = id("bravado").ok();
        assert_eq!(pick(&v, "enigma", &own), 0);
        v.hand[0].id = Some(id("sure_gamble").unwrap());
        assert_eq!(pick(&v, "enigma", &own), 0);
    }
}
