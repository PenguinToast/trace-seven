//! Weigh the legal alternatives at an ice, toll or steal prompt. In
//! particular a payment by the Corp can *allow* the run to continue.
use super::*;
use trace7_rules::cards::{Event, behavior::Damage, effects};
use trace7_rules::observation::Toll;

/// Sum an optional payment route only if it covers every live row.
/// Run credits pay these tolls. Breaker-only credits and pool-loss
/// reserves have different rules and cannot replace this cost.
pub(crate) fn row_tolls(rows: &[trace7_rules::observation::Row]) -> Option<i64> {
    use trace7_rules::{cards::ice::Penalty, observation::row::Passage};
    let mut total = None;
    for row in rows.iter().filter(|r| r.unresolved()) {
        match row.passage {
            Passage::PayOr {
                credits,
                penalty: Penalty::EndRun | Penalty::NetDamage(_),
            } => {
                *total.get_or_insert(0) += i64::from(credits);
            }
            Passage::Dormant => (),
            _ => return None,
        }
    }
    total
}

pub(super) fn suppresses_success(card: &impl Visible) -> bool {
    rules(card).is_some_and(|d| d.modifiers.contains(&Modifier::SuppressSuccess))
}

/// The same two installations together let the Corp protect a remote
/// and require the Runner to dismantle that protection in order.
pub(super) fn locks_until_hq(card: &impl Visible) -> bool {
    rules(card).is_some_and(|d| d.modifiers.contains(&Modifier::NoRunHere))
        && card.print().is_some_and(|id| {
            effects(id, Event::SuccessfulHq).any(|e| matches!(e, Effect::TrashSelf))
        })
}

/// PassedIceHere fires even when the Corp declined to rez the ice
/// or the Runner bypassed it. Count approaches, not encounters.
pub(crate) fn passing(site: &Server) -> i64 {
    site.root_contents()
        .filter(|p| p.rezzed && !p.suppressed)
        .filter_map(Visible::print)
        .flat_map(|id| effects(id, Event::PassedIceHere))
        .filter_map(|e| match e {
            Effect::PayOr {
                credits,
                penalty: trace7_rules::cards::ice::Penalty::EndRun,
            } => Some(i64::from(credits)),
            _ => None,
        })
        .sum()
}

/// Damage on passing is independent of how the Runner got past
/// the subroutines. The caller knows whether the layer is active.
pub(crate) fn pass_hit(id: PrintId) -> i64 {
    effects(id, Event::PassedIce)
        .filter_map(|e| match e {
            Effect::Damage(_, n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

pub(crate) fn layer_damage(ice: &Seen) -> i64 {
    let Some(id) = ice.print().filter(|_| !ice.suppressed) else {
        return 0;
    };
    pass_hit(id)
}

pub(super) fn approach_toll(id: PrintId) -> Option<(i64, i64)> {
    effects(id, Event::ApproachServer).find_map(|effect| match effect {
        Effect::EndUnlessPay { credits, clicks } => Some((i64::from(credits), i64::from(clicks))),
        _ => None,
    })
}

pub(super) fn retaliation(id: Option<PrintId>, copies: usize) -> usize {
    id.and_then(definition)
        .map_or(0, |rule| rule.stolen_damage(copies))
}

impl Seat<'_> {
    pub(crate) fn steal_avoidance(
        &self,
    ) -> Option<(trace7_rules::cards::behavior::Price, Damage, i64)> {
        let choice = definition(self.view.corp.active_identity?)?
            .optional_choice(Event::Stolen, Default::default())?;
        let trace7_rules::cards::behavior::Payment::AvoidDamage { kind, amount } =
            choice.yes.payment
        else {
            return None;
        };
        (choice.side == trace7_rules::Side::Runner).then_some((
            choice.yes.price,
            kind,
            i64::from(amount),
        ))
    }

    /// Evaluate after the steal itself, before later run payouts. Drawing
    /// can cover the immediate hit, never a negative maximum hand size.
    pub(crate) fn fatal_unpaid_hit(&self, cards: i64, clicks: i64, cash: i64) -> bool {
        self.steal_avoidance().is_some_and(|(price, kind, amount)| {
            let capacity = if kind == Damage::Core {
                cards.min(self.view.runner.limit)
            } else {
                cards
            };
            amount > capacity
                && !price.affordable(clicks, cash, 0)
                && amount - self.access_shield(kind, amount) > capacity
                && !self.flatline_blocked()
        })
    }

    /// Price the identity's retaliation after paying the theft costs. When
    /// planning a reserve in advance no payment resources are guaranteed.
    pub(crate) fn after_steal(&self, clicks: &mut i64, cash: &mut i64) -> i64 {
        let id = self.view.corp.active_identity;
        let mut hit = retaliation(id, 0) as i64;
        if let Some((price, _, amount)) = self.steal_avoidance() {
            if price.affordable(*clicks, *cash, 0) {
                *clicks -= i64::from(price.clicks);
                *cash -= i64::from(price.credits);
            } else {
                hit += amount;
            }
        }
        hit
    }

    pub(super) fn first_agenda_hit(p: &Seen) -> Option<(Damage, u16)> {
        if p.suppressed || p.used.first() == Some(&true) {
            return None;
        }
        let power = i16::try_from(p.counters.power).unwrap_or(i16::MAX);
        rules(p)?.first_agenda_hit(power)
    }

    pub(super) fn first_agenda_damage(&self) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(Server::root_contents)
            .filter(|p| p.rezzed)
            .filter_map(Self::first_agenda_hit)
            .map(|(_, n)| i64::from(n))
            .sum()
    }

    /// Call only after a nonwinning steal. Reserve any optional payment
    /// from the remaining budget and charge first-steal effects once.
    pub(crate) fn theft_hit(
        &self,
        id: PrintId,
        first: bool,
        clicks: &mut i64,
        cash: &mut i64,
    ) -> i64 {
        let copies = self
            .view
            .corp
            .scored
            .iter()
            .filter(|p| p.id == Some(id))
            .count();
        self.after_steal(clicks, cash)
            + retaliation(Some(id), copies) as i64
            + if first { self.first_agenda_damage() } else { 0 }
    }

    pub(super) fn lethal_steal(&self, a: &Offer) -> bool {
        let Some(quote) = a.steal else { return false };
        let runner = &self.view.runner;
        // Paying precedes the award. Victory on points precedes all
        // post-steal reactions, even those on the stolen card itself.
        if runner.points + i64::from(quote.points) >= runner.goal {
            return false;
        }
        // Run credits can cover both the steal and the immediate response.
        // Only the surviving pool will be there on the Corp's next turn.
        let mut cash = self.credits + self.view.run.as_ref().map_or(0, |r| r.credits) - cost(a);
        let mut clicks = self.clicks - a.click_cost;
        let unpaid =
            self.fatal_unpaid_hit(self.hand.len() as i64 - quote.cards as i64, clicks, cash);
        let identity = self.after_steal(&mut clicks, &mut cash) as usize;
        let printed = if quote.suppressed {
            0
        } else {
            retaliation(a.id, quote.corp_copies)
        };
        let later = self
            .view
            .access_total
            .filter(|&n| n > self.view.access_index)
            .and(self.view.access_server.as_deref())
            .map_or(0, |server| {
                let mut bank = self.view.corp.credits;
                self.root_hits(self.server(server), &mut bank, false).later as usize
            });
        let total = identity + printed + quote.cards + self.first_agenda_damage() as usize + later;
        let total =
            total + self.pending_exit_damage(self.hand.len().saturating_sub(total) as i64) as usize;
        self.view
            .offers
            .iter()
            .any(|o| o.access == Some(AccessKind::Leave))
            && (unpaid
                || total > self.hand.len()
                || self.exposed_after_steal(
                    self.hand.len() - total,
                    clicks,
                    cash.min(self.credits),
                ))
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
        if self.level == ARCHITECT
            && let Some(run) = self.view.run.as_ref()
        {
            let site = self.server(&run.server);
            let at_access = grip as i64 + self.access_cover(&site.id, 0);
            if (!more_ice && self.exit_before_success(site, grip as i64))
                || self.dangerous_steal(site, at_access)
                || self.ambush_shortfall(site, at_access)
            {
                return -20;
            }
        }
        if self.level == ARCHITECT && grip == 0 && more_ice {
            return -20;
        }
        if core { 40 } else { 88 - i64::from(amount) * 5 }
    }

    /// A lone public toll upgrade offers no agenda. Check the balance
    /// after paying, both when planning the approach and at the prompt.
    pub(super) fn unproductive_toll(&self, site: &Server, balance: i64) -> bool {
        let [root] = site.root_slots() else {
            return false;
        };
        let Some(price) = root.print().and_then(|id| self.trash_price(root, id, true)) else {
            return false;
        };
        // The caller already included the run's general-purpose event credits.
        // Only a separate, trash-only balance on this run's source is extra.
        let trash_budget = self
            .view
            .run
            .as_ref()
            .and_then(|r| r.source_handle.as_ref())
            .and_then(|uid| self.view.runner.other.iter().find(|p| p.uid == *uid))
            .filter(|p| rules(*p).is_some_and(|d| d.modifiers.contains(&Modifier::TrashBudget)))
            .map_or(0, |p| p.counters.credit);
        self.practice
            && !matches!(site.id.as_str(), "hq" | "rd" | "archives")
            && root.id.and_then(approach_toll).is_some()
            && balance + trash_budget < price
            && !self
                .rig()
                .filter_map(|p| p.live_text())
                .flat_map(|d| d.modifiers)
                .any(|m| match *m {
                    Modifier::AccessTrashWithGrip(n) => self.hand.len() >= usize::from(n),
                    Modifier::TrashToAccessTrashDraw(_) => true,
                    _ => false,
                })
    }

    pub(super) fn toll(&self, a: &Offer, toll: Toll) -> i64 {
        if self.corp() {
            return match toll {
                Toll::Damage(n) => self.incoming_damage(n, false),
                Toll::CoreDamage(n) => self.incoming_damage(n, true),
                Toll::EndRun => 150,
                Toll::Pay => 30 - cost(a),
                _ => 60,
            };
        }
        if matches!(toll, Toll::Tags(_) | Toll::MeatDamage(_))
            && let Some(hit) = self.view.offers.iter().find_map(|o| {
                if let Some(Toll::MeatDamage(n)) = o.toll {
                    Some(i64::from(n))
                } else {
                    None
                }
            })
            && let Some(tags) = self.view.offers.iter().find_map(|o| {
                if let Some(Toll::Tags(n)) = o.toll {
                    Some(i64::from(n))
                } else {
                    None
                }
            })
        {
            let damage = (hit - self.meat_shield()).max(0);
            let lethal = damage > self.hand.len() as i64 && !self.flatline_blocked();
            let accept =
                lethal || damage > tags && self.tag_damage(self.view.runner.tags + tags) == 0;
            return if matches!(toll, Toll::Tags(_)) == accept {
                120
            } else {
                0
            };
        }
        if (self.level != ARCHITECT || self.view.active == trace7_rules::Side::Runner)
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
                    && !self
                        .rig()
                        .filter_map(rules)
                        .any(Definition::collects_counters);
            return if matches!(toll, Toll::Tags(_)) == accept {
                80
            } else {
                40
            };
        }
        let run_credits = self.view.run.as_ref().map_or(0, |r| r.credits);
        if matches!(toll, Toll::Pay | Toll::Spend)
            && let Some(run) = self.view.run.as_ref()
            && let Some(focus) = &self.view.focus
            && self
                .server(&run.server)
                .root_slots()
                .first()
                .is_some_and(|p| p.uid == focus.uid)
            && self.unproductive_toll(
                self.server(&run.server),
                self.credits + run_credits - cost(a),
            )
            && self
                .view
                .offers
                .iter()
                .any(|o| o.toll == Some(Toll::EndRun))
        {
            return -10;
        }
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
            Toll::Spend | Toll::LoseClicks(_) => 115 - a.click_impact().min(4),
            Toll::LoseCredits(n) => {
                let loss = self.credits.min(i64::from(n));
                if let Some(ice) = self.ice()
                    && let Some(run) = self.view.run.as_ref()
                    && let funds = self.runner_funds(self.server(&run.server))
                    && let Some(price) =
                        self.survival_price(ice, self.hand.len() as i64, &funds.program)
                    && price <= funds.ordinary
                    && price > funds.ordinary - loss
                {
                    return 0;
                }
                111 - loss * 4
            }
            Toll::Tags(n) => {
                let total = self.view.runner.tags + i64::from(n);
                let clear = self.clicks_to_clear_tags(total, self.credits);
                let pending_loss =
                    self.view
                        .run
                        .as_ref()
                        .and_then(|r| r.ice.as_ref())
                        .map_or(0, |p| {
                            p.subs
                                .iter()
                                .filter(|r| r.loses_clicks && !r.broken && !r.fired)
                                .count() as i64
                        });
                if self.clicks - pending_loss >= clear {
                    101
                } else if self.level == ARCHITECT
                    && self
                        .view
                        .offers
                        .iter()
                        .any(|o| o.toll == Some(Toll::EndRun))
                    && !self.finale()
                    && (self.opponent.is_none()
                        || self.tag_damage_at(total, true) > self.hand.len() as i64)
                {
                    // With a registered list an uncleared tag need not
                    // forfeit the run. Check the same final-window damage
                    // combinations used when deciding to clear tags.
                    0
                } else {
                    73
                }
            }
            Toll::Damage(n) => self.incoming_damage(n, false),
            Toll::CoreDamage(n) => self.incoming_damage(n, true),
            Toll::MeatDamage(n) => self.incoming_damage(
                (i64::from(n) - self.meat_shield()).clamp(0, 255) as u8,
                false,
            ),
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

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_rules::{Side::Runner, id, observation::Run};

    #[test]
    fn ordinary_pilots_continue_through_a_tag_when_the_only_alternative_is_ending_the_run() {
        let mut v = crate::tests::position(Runner, "choice");
        v.servers.push(Server {
            id: "hq".into(),
            ..Default::default()
        });
        v.run = Some(Run {
            server: "hq".into(),
            ..Default::default()
        });
        v.runner.credits = 1;
        v.runner.clicks = 0;
        v.offers = [Toll::EndRun, Toll::Tags(1)]
            .map(|toll| Offer {
                kind: OfferKind::Choice,
                pick_purpose: Some(PickPurpose::Mode),
                toll: Some(toll),
                ..Default::default()
            })
            .into();
        for level in [0, 1] {
            for _ in 0..2 {
                let answer = decide(
                    &v,
                    &Memory::default(),
                    Context {
                        level,
                        ..Default::default()
                    },
                )
                .unwrap();
                assert_eq!(v.offers[answer.index].toll, Some(Toll::Tags(1)));
                v.offers.reverse();
            }
        }
    }

    #[test]
    fn overclock_cannot_pay_both_the_toll_and_the_trash_cost() {
        use trace7_rules::{Action, puzzle::Position, run, runner::Choice};

        let position: Position = serde_json::from_value(serde_json::json!({
            "id":"overclock-toll", "side":"runner", "clicks":2,
            "solutionPool":8, "solutionVersion":10,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":6,
                    "hand":["offworld_office"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":1,
                      "hand":["overclock"],"deck":["creative_commission"]},
            "rig":[],
            "servers":[{"id":"remote1","ice":[],
                        "root":[{"id":"manegarm_skunkworks","rezzed":true}]}]
        }))
        .unwrap();
        let mut g = position.open().unwrap();
        run::configure(&mut g, [true; 2]);
        for _ in 0..40 {
            let menu = g.actions();
            let view = g.observe(g.side, &menu).unwrap();
            if view.offers.iter().any(|o| o.toll == Some(Toll::Pay)) {
                assert_eq!(view.runner.credits, 0);
                assert_eq!(view.run.as_ref().unwrap().credits, 5);
                for level in [1, ARCHITECT] {
                    let choice = decide(
                        &view,
                        &Memory::default(),
                        Context {
                            level,
                            practice: true,
                            ..Default::default()
                        },
                    )
                    .unwrap();
                    assert_eq!(view.offers[choice.index].toll, Some(Toll::EndRun));
                }
                return;
            }
            let action = menu.iter().find(|a| {
                matches!(a, Action::Play { .. })
                    || matches!(a, Action::Runner(Choice::Run(server)) if server == "remote1")
            });
            g.apply(action.cloned().unwrap_or(Action::Continue))
                .unwrap();
        }
        panic!("did not reach the approach toll");
    }

    #[test]
    fn avoid_spending_the_last_clicks_on_an_upgrade_that_would_survive() {
        let mut v = crate::tests::position(Runner, "choice");
        let toll = || Seen {
            id: Some(id("manegarm_skunkworks").unwrap()),
            uid: "toll".into(),
            rezzed: true,
            ..Default::default()
        };
        v.servers.push(Server {
            id: "remote1".into(),
            root: vec![toll()],
            ..Default::default()
        });
        v.focus = Some(toll());
        v.run = Some(Run {
            server: "remote1".into(),
            ..Default::default()
        });
        v.runner.clicks = 2;
        v.offers = vec![
            Offer {
                kind: OfferKind::Choice,
                toll: Some(Toll::Spend),
                click_cost: 2,
                ..Default::default()
            },
            Offer {
                kind: OfferKind::Choice,
                toll: Some(Toll::EndRun),
                ..Default::default()
            },
        ];
        let pick = |v: &Observation| {
            decide(
                v,
                &Memory::default(),
                Context {
                    level: ARCHITECT,
                    practice: true,
                    ..Default::default()
                },
            )
            .unwrap()
            .index
        };
        assert_eq!(pick(&v), 1);
        v.run.as_mut().unwrap().credits = i64::from(printed(&toll()).unwrap().trash.unwrap());
        assert_eq!(pick(&v), 0);
        v.run.as_mut().unwrap().credits = 0;
        v.servers[0].root.push(Seen::default());
        assert_eq!(pick(&v), 0);
    }
}
