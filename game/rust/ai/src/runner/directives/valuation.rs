use super::*;
use trace7_rules::cards::{TurnQuestion, selection::RunnerPile};

/// Use the same condition as the actual end-of-turn trigger. A grip
/// already at the reduced limit gets no replacement card.
pub(super) fn discard_draw(id: PrintId, grip: i64, limit: i64) -> i64 {
    let when = Event::DiscardEnded;
    if !definition(id)
        .and_then(|d| d.reaction(when))
        .is_some_and(|r| r.enabled_by_grip(grip, limit))
    {
        return 0;
    }
    effects(id, when)
        .filter_map(|e| match e {
            Effect::Draw(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

impl Seat<'_> {
    /// A click break is particularly useful before buying coverage.
    /// Count unknown guards from authorized registrations only. A
    /// fully developed rig has less to gain from a compulsory attack.
    fn click_coverage(&self, width: usize, clicks: i64) -> i64 {
        let pressure = |ice: &Seen| {
            let rows = self.breaks_needed(ice);
            if rows == 0 || ice.suppressed {
                return 0;
            }
            let Some(extra) = self
                .extend_break(rows, width)
                .filter(|&n| n <= self.credits)
            else {
                // Mitigates a dangerous row but cannot clear this ice alone.
                return 26;
            };
            match self.row_price(ice) {
                Some(n) if n <= self.credits && n <= clicks + extra => 12,
                Some(n) if n <= self.credits => 50,
                _ => 96,
            }
        };
        let mut best = self
            .layers()
            .filter(|p| p.print().is_some())
            .map(pressure)
            .max()
            .unwrap_or(12);
        let Some(list) = self.opponent else {
            return best.max(72);
        };
        for &id in list.keys() {
            if best == 96 {
                break;
            }
            if id.card().kind == Kind::Ice
                && self.memory.knowledge.copies(Some(list), id) > 0
                && definition(id).is_some_and(|d| d.ice.is_some())
            {
                best = best.max(pressure(&self.rez_layer(
                    &Seen::default(),
                    id,
                    self.server("hq"),
                )));
            }
        }
        best
    }

    /// Marginal value of keeping one directive. The live limit already
    /// contains an installed copy's modifier. Use the same comparison
    /// for omission, installation, retention and a required sacrifice.
    pub(crate) fn directive_value(&self, id: PrintId, installed: bool) -> Option<i64> {
        if !id.card().has_subtype("directive") {
            return None;
        }
        let d = definition(id)?;
        let v = self.view;
        let mut value = 0;
        if let Some((width, clicks)) = d.abilities.iter().find_map(click_interface) {
            value += self.click_coverage(width, clicks);
        }
        if d.modifiers.contains(&Modifier::FirstActionRun) {
            value -= 16;
        }
        if d.first_success_look() && v.corp.deck > 0 {
            value += 67;
        }
        if trace7_rules::cards::effects_on(id, Event::RunnerCardDrawn, Some(0), None)
            .any(|fx| matches!(fx, Effect::RevealInGrip(_)))
        {
            value -= 8;
        }
        if d.modifiers
            .iter()
            .any(|m| matches!(m, Modifier::ExtraBreach(_, 1..)))
        {
            value += 85;
        }
        if effects(id, Event::FirstTrashableAccess)
            .any(|fx| matches!(fx, Effect::Runner(RunnerEffect::RequireTrash)))
        {
            value -= 12;
        }
        let hand: i64 = d
            .modifiers
            .iter()
            .filter_map(|m| match m {
                Modifier::MaxHand(n) => Some(i64::from(*n)),
                _ => None,
            })
            .sum();
        let limit = v.runner.limit + if installed { 0 } else { hand };
        // The recurring draw only repays a click on turns that end
        // below the new limit. Extra capacity reduces the downside.
        if v.runner.deck > 0 && discard_draw(id, 0, limit) > 0 {
            value += if discard_draw(id, self.hand.len() as i64, limit) > 0 {
                68
            } else {
                52
            };
        }
        value += hand * if limit >= 5 { 3 } else { 16 };
        if hand < 0
            && ["hq", "rd"].iter().any(|s| {
                self.central_danger(s, limit).is_some()
                    && self.central_danger(s, limit - hand).is_none()
            })
        {
            value -= 24;
        }
        Some(value.clamp(0, 100))
    }

    /// Recover one chosen card. A duplicate on the host is still
    /// useful, whereas a duplicate already in grip needs a second use.
    fn held_value(&self, id: PrintId) -> i64 {
        let Some(d) = definition(id) else { return 0 };
        if id.card().kind != Kind::Event
            && !self.stacks_engine(id, d)
            && self.hand.iter().any(|p| p.id == Some(id))
        {
            return 0;
        }
        let target = Offer {
            id: Some(id),
            pick_purpose: Some(PickPurpose::Recover),
            ..Default::default()
        };
        200 - self.discard_from_grip(&target)
    }

    /// Omission and returning hosted opening cards have the opposite
    /// direction to recovery. The engine identifies the instruction,
    /// so an unrelated menu naming the same print keeps its own policy.
    pub(crate) fn starting_card_choice(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        if a.kind == OfferKind::Ability
            && a.direct_ability().is_some_and(|b| {
                matches!(b.cost, Cost::Click(1))
                    && matches!(b.effects(), [Effect::RunnerPile(RunnerPile::TakeHeld)])
            })
        {
            let r = &self.view.runner;
            let value = r
                .identity_held
                .iter()
                .filter_map(|p| p.id)
                .map(|id| self.held_value(id))
                .max()?;
            // A chosen draw competes with the same click and grip
            // space as a blind draw, but does not trigger draw rewards.
            if self.hand.len() as i64 >= r.limit {
                return Some(0);
            }
            let base = self.basic_priority(true);
            return Some(if value >= 60 {
                (base + 1).max(65)
            } else if r.deck == 0 {
                53
            } else {
                base - 1
            });
        }
        if let Some(TurnQuestion::Instruction(Effect::RunnerPile(rule))) = a.question {
            let retain = || 200 - self.discard_from_grip(a);
            match rule {
                RunnerPile::OmitStartingCard => {
                    return Some(200 - self.directive_value(id, false).unwrap_or_else(retain));
                }
                RunnerPile::ShuffleHeld(_) => {
                    return Some(if a.unselect { -1 } else { 200 - retain() });
                }
                RunnerPile::TakeHeld => return Some(100 + self.held_value(id)),
                RunnerPile::PlayHeld => {
                    return Some(
                        self.event_priority(definition(id)?)
                            .unwrap_or_else(|| self.hosted_event_value(id)),
                    );
                }
                _ => (),
            }
        }
        None
    }

    /// Fallback only after more specific goals (e.g. the last safe
    /// end-of-turn install) have had a chance to quote this card.
    pub(crate) fn directive_pick(&self, a: &Offer) -> Option<i64> {
        let id = a.id?;
        match a.pick_purpose {
            Some(PickPurpose::Install | PickPurpose::Recover | PickPurpose::Search)
                if !a.unselect =>
            {
                self.directive_value(id, false).map(|value| {
                    if self.installed(id.name()) || value == 0 {
                        0
                    } else {
                        75 + value / 2
                    }
                })
            }
            Some(PickPurpose::Trash)
                if !a.unselect && self.rig().any(|p| Some(&p.uid) == a.card.as_ref()) =>
            {
                self.directive_value(id, true).map(|value| 90 - value)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::pilot::Pilot;
    use trace7_rules::{Action, Deck, Game, id};

    #[test]
    fn hosted_opening_returns_a_spare_and_recovers_useful_coverage() {
        let print = |name| id(name).unwrap();
        let mut p = Pilot::new(
            Game::new(
                "held-opening",
                [
                    Deck {
                        identity: print("the_syndicate_profit_over_principle"),
                        format: "unlimited".into(),
                        copies: vec![print("ice_wall"); 8],
                    },
                    Deck {
                        identity: print("ayla_bios_rahim_simulant_specialist"),
                        format: "unlimited".into(),
                        copies: [vec![print("corroder"); 7], vec![print("sure_gamble"); 4]]
                            .concat(),
                    },
                ],
            )
            .unwrap(),
        );
        p.opponent.insert(print("ice_wall"), 8);
        assert_eq!(p.step().id, Some(print("corroder")));
        let mut v = p.observe();
        let breaker = print("corroder");
        v.hand.clear();
        let score = |v: &Observation| Seat::new(v, &p.memory, p.context()).held_value(breaker);
        assert!(score(&v) > 0);
        v.hand.push(Seen {
            id: Some(breaker),
            ..Default::default()
        });
        assert_eq!(score(&v), 0);
    }

    #[test]
    fn starting_omission_depends_on_coverage_and_the_cost_of_a_smaller_grip() {
        let print = |name| id(name).unwrap();
        let deck = |identity, card| Deck {
            identity: print(identity),
            format: "unlimited".into(),
            copies: vec![print(card); 8],
        };
        for (guard, omitted) in [
            ("ice_wall", "safety_first"),
            ("eli_1_0", "always_be_running"),
            ("hedge_fund", "always_be_running"),
        ] {
            let mut game = Game::new(
                "directive",
                [
                    deck("the_syndicate_profit_over_principle", guard),
                    deck("adam_compulsive_hacker", "sure_gamble"),
                ],
            )
            .unwrap();
            while game.actions().contains(&Action::Keep) {
                game.apply(Action::Keep).unwrap();
            }
            let mut pilot = Pilot::new(game);
            pilot.opponent.insert(print(guard), 8);
            assert_eq!(pilot.pick().id, Some(print(omitted)));
            let draw = print("safety_first");
            let mut v = pilot.observe();
            v.runner.limit = 5;
            let score = |v: &Observation, installed| {
                Seat::new(v, &pilot.memory, pilot.context())
                    .directive_value(draw, installed)
                    .unwrap()
            };
            let base = score(&v, false);
            v.runner.limit = 3;
            assert_eq!(base, score(&v, true));
            v.runner.limit = 7;
            assert!(base < score(&v, false));
            assert_eq!(discard_draw(draw, 3, 3), 0);
            assert_eq!(discard_draw(draw, 2, 3), 1);
        }
    }
}
