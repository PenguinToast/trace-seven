//! A support rez depends on the funded action that would actually win
//! the menu. Reconsider the position after each intermediate rez.
use super::*;
use trace7_rules::cards::{CorpEffect, Cost, Event, behavior::Damage, effects};

fn collect_loss(id: PrintId) -> bool {
    effects(id, Event::AgendaScored)
        .any(|e| matches!(e, Effect::Corp(CorpEffect::LoseRunnerCredits(_))))
}

pub(crate) fn end_with_tag(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        matches!(a.cost, Cost::RemoveTag) && a.effects().contains(&Effect::Corp(CorpEffect::EndRun))
    })
}

impl Seat<'_> {
    pub(super) fn magistrate_before_score(&self, score: &Offer) -> Option<usize> {
        let n = i64::from(printed(score)?.points?);
        if self.view.runner.credits <= 0 || near_win(&self.view.corp, n) {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == "rez" && a.id.is_some_and(collect_loss))
    }

    pub(crate) fn asset_setup(&self, choice: usize) -> Option<usize> {
        let v = self.view;
        let pick = &v.offers[choice];
        if let Some(rez) = self.upgrade_before(pick) {
            return Some(rez);
        }
        let ice = pick.kind == "rez" && printed(pick).is_some_and(|p| p.kind == Kind::Ice);
        let double = pick.kind == "play"
            && pick.server.is_none()
            && pick.click_cost > 1
            && printed(pick).is_some_and(|p| p.has_subtype("double"));
        let times = pick.prior_actions + 1;
        if !ice && !double && times == 1 && pick.click_cost <= 1 {
            return None;
        }
        v.offers.iter().position(|a| {
            if a.kind != "rez" || !legal(a) || self.credits < cost(a) + cost(pick) {
                return false;
            }
            let Some(id) = a.id else {
                return false;
            };
            if id.card().kind != Kind::Asset {
                return false;
            }
            if ice && effects(id, Event::IceRezzed).any(|e| matches!(e, Effect::Load(_))) {
                return true;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            if double && d.modifiers.contains(&Modifier::FirstDoubleDiscount) {
                return !v
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .any(|p| p.id == Some(id) && p.rezzed && !p.suppressed);
            }
            d.repeat_refund().is_some_and(|refund| {
                use trace7_rules::cards::economy::RepeatBasis::*;
                match refund.basis {
                    ActionsThisTurn => times == usize::from(refund.threshold),
                    ClicksWhileActive => pick.click_cost >= i64::from(refund.threshold),
                }
            })
        })
    }

    pub(super) fn window_asset(&self, a: &Offer) -> Option<i64> {
        if let Some(rank) = self.advancement_bank(a) {
            return Some(rank);
        }
        if !matches!(a.kind, "rez" | "ability") || printed(a)?.kind != Kind::Asset {
            return None;
        }
        let id = a.id?;
        let d = definition(id)?;
        let v = self.view;
        let run = v.run.as_ref();
        let ice = run
            .filter(|r| r.phase == "approach-ice")
            .and_then(|r| r.ice.as_ref())
            .filter(|p| p.rezzed && !p.suppressed);
        let breach = run
            .filter(|r| r.phase == "approach-server")
            .map(|r| self.server(&r.server));
        let steal = || breach.is_some_and(|s| self.theft_risk(s));
        if self.level == ARCHITECT && a.kind == "rez" && Self::observer_trash_hit(id) > 0 {
            let imminent = breach.is_some_and(|s| !s.root.is_empty() || !remote(s));
            let last = v.active.is_corp() && self.clicks == 0 && v.window == Some("response");
            return Some(
                if (imminent || last && self.credits >= 9)
                    && !self.breaks_reserve(self.credits - a.rez_pool_cost(), None)
                {
                    80
                } else {
                    0
                },
            );
        }
        if end_with_tag(d) {
            return Some(
                if v.runner.tags > 0
                    && steal()
                    && breach
                        .is_some_and(|s| !s.root.iter().any(|p| a.card.as_ref() == Some(&p.uid)))
                {
                    125
                } else {
                    0
                },
            );
        }
        if d.ai.iter().any(|h| matches!(h, Hint::RemoteDevelopment)) {
            return Some(
                if v.active.is_corp()
                    && (v.phase == "action" || v.window == Some("response"))
                    && self.clicks >= 3
                    && v.corp.deck > 3
                {
                    88
                } else {
                    0
                },
            );
        }
        if a.kind != "rez" {
            return None;
        }
        if d.modifiers.contains(&Modifier::PreventBreakMarked) {
            return Some(
                if ice.is_some_and(|p| printed(p).is_some_and(|f| f.has_subtype("bioroid"))) {
                    98
                } else {
                    0
                },
            );
        }
        if collect_loss(id) {
            return Some(if steal() { 77 } else { 0 });
        }
        if d.triggers.iter().any(|t| t.on == Event::BeforeNetDamage) {
            let imminent = ice.is_some_and(|p| {
                p.subs.iter().any(|r| {
                    r.effect.net_damage || r.effect.damage_per_tag && v.runner.effective_tags() > 0
                })
            }) || breach.is_some_and(|s| {
                s.root.iter().any(|p| {
                    !p.suppressed
                        && p.id.is_some_and(|id| {
                            [
                                Event::Accessed,
                                Event::AccessedOutsideArchives,
                                Event::AccessedInstalled,
                                Event::Stolen,
                            ]
                            .into_iter()
                            .any(|event| {
                                effects(id, event)
                                    .any(|e| matches!(e, Effect::Damage(Damage::Net, _)))
                            })
                        })
                })
            });
            return Some(if imminent { 74 } else { 0 });
        }
        if d.modifiers.contains(&Modifier::FirstDoubleDiscount)
            || effects(id, Event::IceRezzed).any(|e| matches!(e, Effect::Load(_)))
            || d.repeat_refund().is_some()
        {
            return Some(0);
        }
        None
    }
}
