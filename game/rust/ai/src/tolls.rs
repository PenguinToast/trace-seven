//! Weigh the legal alternatives at an ice, toll or steal prompt. In
//! particular a payment by the Corp can *allow* the run to continue.
use super::*;
use trace7_rules::observation::Toll;

fn retaliation(id: Option<PrintId>, copies: usize) -> usize {
    id.and_then(definition)
        .into_iter()
        .flat_map(|d| d.ai)
        .filter_map(|hint| match *hint {
            Hint::OnStealDamage {
                base,
                per_corp_copy,
            } => Some(usize::from(base) + if per_corp_copy { copies } else { 0 }),
            _ => None,
        })
        .sum()
}

impl Seat<'_> {
    pub(super) fn lethal_steal(&self, a: &Offer) -> bool {
        let Some(quote) = a.steal else { return false };
        let runner = &self.view.runner;
        // Paying precedes the award. Victory on points precedes all
        // post-steal reactions, even those on the stolen card itself.
        if runner.points + i64::from(quote.points) >= runner.goal {
            return false;
        }
        let identity = retaliation(self.view.corp.active_identity, 0);
        let printed = if quote.suppressed {
            0
        } else {
            retaliation(a.id, quote.corp_copies)
        };
        identity + printed + quote.cards > self.hand.len()
            && self.view.offers.iter().any(|o| o.access == Some("leave"))
    }

    fn incoming_damage(&self, amount: u8, core: bool) -> i64 {
        let hand = if self.corp() {
            self.view.runner.hand_size
        } else {
            self.hand.len()
        };
        if usize::from(amount) > hand {
            return if self.corp() { 300 } else { -200 };
        }
        if self.corp() {
            return if core { 123 } else { 85 + i64::from(amount) };
        }
        let grip = hand - usize::from(amount);
        let more_ice = self.view.run.as_ref().is_some_and(|r| r.ice_ahead > 1);
        if self.level == ARCHITECT && grip == 0 && more_ice {
            return -20;
        }
        if core { 40 } else { 88 - i64::from(amount) * 5 }
    }

    pub(super) fn toll(&self, a: &Offer, toll: Toll) -> i64 {
        if self.corp() {
            return match toll {
                Toll::Damage(n) => self.incoming_damage(n, false),
                Toll::CoreDamage => self.incoming_damage(1, true),
                Toll::EndRun => 150,
                Toll::Pay => 30 - cost(a),
                _ => 60,
            };
        }
        if self.level != ARCHITECT
            && matches!(toll, Toll::Tags(_) | Toll::Pay | Toll::Spend)
            && self
                .view
                .offers
                .iter()
                .any(|o| matches!(o.toll, Some(Toll::Tags(_))))
            && self
                .view
                .offers
                .iter()
                .any(|o| matches!(o.toll, Some(Toll::Pay | Toll::Spend)))
        {
            // A click still available can remove the tag more cheaply.
            // With no clicks, protect a live source of click income.
            let accept = self.clicks > 0
                || self.credits < 10
                    && !self.rig().filter_map(rules).any(|d| {
                        d.ai.iter().any(|h| {
                            matches!(
                                h,
                                Hint::EconomyAction {
                                    payout: Payout::FromCounters(_),
                                    ..
                                }
                            )
                        })
                    });
            return if matches!(toll, Toll::Tags(_)) == accept {
                80
            } else {
                40
            };
        }
        let run_credits = self.view.run.as_ref().map_or(0, |r| r.credits);
        match toll {
            Toll::EndRun => 50,
            Toll::Pay => {
                // Preserve permanent credits for the breach if clicks can
                // cover this demand. Prefer to spend expiring money first.
                if let Some(clicks) = self
                    .view
                    .offers
                    .iter()
                    .find(|o| o.toll == Some(Toll::Spend))
                    .map(|o| o.click_cost)
                {
                    return if run_credits >= cost(a)
                        || self.credits > 8
                        || self.clicks <= clicks && run_credits >= 3
                    {
                        121
                    } else {
                        105
                    };
                }
                120 - (cost(a) - run_credits).clamp(0, 9) * 4
            }
            Toll::Spend => 115 - a.click_cost.min(4),
            Toll::LoseCredits(n) => 111 - self.credits.min(i64::from(n)) * 4,
            Toll::Tags(n) => {
                let total = self.view.runner.tags + i64::from(n);
                let clear = total + (2 * total - self.credits).max(0);
                if self.clicks >= clear { 101 } else { 73 }
            }
            Toll::Damage(n) => self.incoming_damage(n, false),
            Toll::CoreDamage => self.incoming_damage(1, true),
            Toll::Mill(n) => {
                if self.view.runner.deck >= i64::from(n) {
                    96
                } else {
                    70
                }
            }
            Toll::TrashCard | Toll::TrashProgram => {
                let eligible = self.rig().any(|p| {
                    toll == Toll::TrashCard || printed(p).is_some_and(|c| c.kind == Kind::Program)
                });
                if eligible { 46 } else { 125 }
            }
        }
    }
}
