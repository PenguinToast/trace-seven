//! Prices and consequences for optional prompts. A decline ranks above an
//! unknown answer. Only weigh benefits that are public on this decision.
use super::*;
use trace7_rules::{cards::ai::Optional, observation::Interaction};

impl Seat<'_> {
    fn bypass(&self, a: &Offer) -> bool {
        let Some(run) = &self.view.run else {
            return false;
        };
        let Some(ice) = &run.ice else { return false };
        if self.ice_threat(ice) == 0 {
            return false;
        }
        // Credits on this run can fund a conventional break. Losing a card
        // or a power counter has an opportunity cost even at zero credits.
        let spend = (a.credit_cost + a.click_cost).max(1);
        self.route_price(ice)
            .is_none_or(|normal| normal > spend || normal > self.credits + run.credits)
    }

    fn extra_break(&self, a: &Offer, eligible: &[usize]) -> bool {
        let Some(ice) = self.view.run.as_ref().and_then(|r| r.ice.as_ref()) else {
            return false;
        };
        eligible.iter().filter_map(|&i| ice.subs.get(i)).any(|row| {
            let risk = self.threat(row);
            risk > 0 && (risk >= 60 || risk >= a.credit_cost * 12)
        })
    }

    fn can_clear_extra_tag(&self) -> bool {
        let total = self.view.runner.tags + 1;
        // Run credits expire before the Runner can click to clear a tag.
        // One extra click covers each missing credit.
        self.clicks >= total + (2 * total - self.credits).max(0)
    }

    pub(super) fn runner_prompt(&self, a: &Offer) -> Option<i64> {
        let take = |accept| if accept { 121 } else { 0 };
        if let Some(interaction) = &a.interaction {
            return Some(match interaction {
                Interaction::CombinedPump { fee } => {
                    let tool = self.view.focus.as_ref()?;
                    let ice = self.view.run.as_ref()?.ice.as_ref()?;
                    let total = self.breaker_price(tool, ice)?;
                    -(total - a.amount? - i64::from(*fee)).abs()
                }
                Interaction::ExtraBreak { eligible } => take(self.extra_break(a, eligible)),
                Interaction::Bypass => take(self.bypass(a)),
                Interaction::Derez { effective } => {
                    // Spend the minimum amount that succeeds, otherwise zero.
                    i64::from(*effective) * 100_000 - a.amount?
                }
                // The tag-based fee is already paid. Choosing fewer accesses
                // cannot get it back, and the game caps the eligible cards.
                Interaction::AccessCount => a.amount?,
                Interaction::GainCredits(n) => take(*n > 0),
                Interaction::AddCounters(n) => take(*n > 0),
                Interaction::Draw(n) => take(*n > 0 && self.view.runner.deck > 0),
                Interaction::TrashForAccess { extra } => {
                    let n = a.amount?;
                    let grip = self.hand.len() as i64;
                    // Extra accesses accrue in whole batches. Do not throw
                    // away the last cards shielding the Runner from damage.
                    extra * 4 - n - (2 + n - grip).max(0) * 8
                }
            });
        }
        if a.answer != Some(true) {
            return None;
        }
        if a.pick_purpose == Some("run") {
            // The earlier effect has resolved. Compare the remaining legal
            // routes against stopping, without charging the play cost twice.
            return Some(take(a.run_targets.iter().any(|site| self.run(site, 0) > 0)));
        }
        if a.pick_purpose == Some("accessLimit") {
            return Some(0);
        }
        let source = self.view.focus.as_ref().or(self.view.accessing.as_ref())?;
        rules(source)?.ai.iter().find_map(|h| {
            // Accept an offered installation immediately after the search,
            // or take the free counter increasing the next breach.
            if matches!(
                h,
                Hint::Setup(
                    trace7_rules::cards::ai::Setup::BreakerSearch
                        | trace7_rules::cards::ai::Setup::GrowingAccess
                )
            ) {
                return Some(take(true));
            }
            let Hint::Optional(choice) = h else {
                return None;
            };
            Some(take(match choice {
                Optional::PayToBypass => self.bypass(a),
                Optional::MillToDraw(n) => self.view.runner.deck > i64::from(*n),
                Optional::TagToKeepBadPublicity => {
                    self.view.corp.bad_pub > 0 && self.can_clear_extra_tag()
                }
                Optional::TagForAccess => {
                    a.pick_purpose == Some("optional")
                        && self.view.run.as_ref().is_some_and(|r| !r.no_access)
                        && self.can_clear_extra_tag()
                }
            }))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Action, Side, puzzle::Position, run::Choice};

    #[test]
    fn an_offered_counter_is_valuable_only_on_the_accepting_branch() {
        for card in ["upya", "consume"] {
            let position: Position = serde_json::from_value(serde_json::json!({
                "id":"optional-counter", "side":"runner", "clicks":4,
                "target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle", "credits":5,
                    "hand":["offworld_office"],"deck":["pad_campaign","hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker", "credits":10,
                    "hand":["sure_gamble"],"deck":["creative_commission"]},
                "rig":[card]
            }))
            .unwrap();
            let mut g = position.open().unwrap();
            let mut ran = false;
            for _ in 0..32 {
                let menu = g.actions();
                if menu.contains(&Action::Answer(true)) {
                    break;
                }
                let action = if let Some(trash) = menu
                    .iter()
                    .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
                {
                    trash.clone()
                } else if !ran && menu.contains(&Action::Run("rd".into())) {
                    ran = true;
                    Action::Run("rd".into())
                } else {
                    Action::Continue
                };
                g.apply(action).unwrap();
            }
            let menu = g.actions();
            assert!(ran);
            assert!(g.observe(Side::Corp, &menu).is_err());
            let mut view = g.observe(Side::Runner, &menu).unwrap();
            assert_eq!(view.offers.len(), 2);
            for (action, offer) in menu.iter().zip(&view.offers) {
                let Action::Answer(yes) = action else {
                    panic!("missing counter choice: {action:?}")
                };
                assert_eq!(offer.answer, Some(*yes));
                assert_eq!(
                    offer.interaction,
                    yes.then_some(Interaction::AddCounters(1))
                );
            }
            // The preference belongs to the answer, independently of menu order.
            for _ in 0..2 {
                let i = choose(&view, ARCHITECT).unwrap();
                assert_eq!(view.offers[i].answer, Some(true), "{card}");
                view.offers.reverse();
            }
            let yes = view
                .offers
                .iter_mut()
                .find(|o| o.answer == Some(true))
                .unwrap();
            yes.interaction = None;
            let i = choose(&view, ARCHITECT).unwrap();
            assert_eq!(
                view.offers[i].answer,
                Some(false),
                "an unknown prompt still needs consent"
            );
        }
    }
}
