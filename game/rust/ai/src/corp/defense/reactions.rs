//! Evaluate severable defenses and the consequences of resolving a root's
//! ability. The same trace calculation prices both passing and firing it.
use super::*;
use trace7_rules::cards::{
    CompanionSpend, CorpEffect, Selection, orders::Rule, selection::Destination,
};
use trace7_rules::observation::Run;

fn destroys_server(d: &Definition) -> bool {
    d.abilities.iter().any(|a| {
        matches!(
            a.effects(),
            [Effect::Corp(CorpEffect::SelectCards(
                Selection::DestroyServer
            ))]
        )
    })
}

impl Seat<'_> {
    pub(crate) fn lethal_defense_trace(&self, d: &Definition, cash: i64, grip: i64) -> bool {
        let Some(t) = d.trace.filter(|_| destroys_server(d)) else {
            return false;
        };
        let strength = self.view.corp.credits + i64::from(t.base);
        let damage = t
            .success
            .iter()
            .filter_map(|e| match e {
                Effect::Damage(_, n) => Some(i64::from(*n)),
                _ => None,
            })
            .sum::<i64>();
        damage > grip && strength > cash + self.view.runner.link && !self.flatline_blocked()
    }

    pub(crate) fn local_defense(&self, a: &Offer, d: &Definition, site: &Server) -> Option<i64> {
        if let Some(kind) = d.modifiers.iter().find_map(|m| match *m {
            Modifier::ProtectBreakHere(kind) => Some(kind),
            _ => None,
        }) {
            let protects = site
                .ice
                .iter()
                .any(|ice| printed(ice).is_some_and(|card| card.has_subtype(kind)));
            return Some(if !protects {
                -10
            } else if a.kind == OfferKind::Play {
                89
            } else if self
                .next_encounter(site)
                .is_some_and(|ice| printed(ice).is_some_and(|card| card.has_subtype(kind)))
            {
                99
            } else {
                0
            });
        }
        if a.kind == OfferKind::Ability && destroys_server(d) {
            let r = &self.view.runner;
            return Some(
                if self.lethal_defense_trace(d, r.credits, r.hand_size as i64) {
                    184
                } else {
                    0
                },
            );
        }
        None
    }

    fn expendable_ice(&self, uid: Option<&str>) -> bool {
        self.view.servers.iter().any(|s| {
            remote(s)
                && !s.root_contents().any(agenda)
                && s.ice
                    .iter()
                    .any(|ice| ice.rezzed && uid.is_none_or(|uid| ice.uid == uid))
        })
    }

    pub(crate) fn salvage(&self, a: &Offer) -> Option<i64> {
        if a.kind != OfferKind::Ability {
            return None;
        }
        let Destination::TrashFor(cash) = rules(a)?.target()?.destination else {
            return None;
        };
        Some(if self.credits < 5 && self.expendable_ice(None) {
            100 + i64::from(cash)
        } else {
            0
        })
    }

    /// Withdrawing costs all advancement and the next draw. Count only
    /// the agenda's own costs, since another access can remove a tax.
    fn keep_installed(&self, a: &Offer, guard: &Seen, run: &Run) -> bool {
        if !self.shared_hard_policy() || self.view.corp.deck == 0 || !Self::direct_theft(run) {
            return false;
        }
        let site = self.server(&run.server);
        let Some(target) = site
            .root_contents()
            .find(|p| Some(&p.uid) == a.card.as_ref())
        else {
            return false;
        };
        let due = crate::prizes::Taxes::default().steal_cost(
            target.counters.advancement,
            rules(target).filter(|_| !target.suppressed),
        );
        let cash = if run.no_spend {
            0
        } else {
            self.runner_funds(site).ordinary + self.companion_bank(CompanionSpend::AfterSuccess)
        };
        let clicks = self.view.runner.clicks;
        if due.clicks <= clicks
            && due.credits <= cash
            && target.id.is_none_or(|id| {
                crate::prizes::SiteTax::default().permits(
                    self,
                    id,
                    false,
                    definition(id).filter(|_| !target.suppressed),
                )
            })
        {
            return false;
        }
        // A second run gets its own decision if the defense survives.
        // Otherwise the Runner can strip the upgrade and come back.
        if clicks > 0 && self.removal_cash(guard).is_none_or(|price| cash >= price) {
            return false;
        }
        !self.can_remove_without_stealing(run)
    }

    fn can_remove_without_stealing(&self, run: &Run) -> bool {
        let trash_tool = |d: &Definition| {
            d.modifiers.iter().any(|m| {
                matches!(
                    m,
                    Modifier::TrashNamedOnAccess(_) | Modifier::StealthTrashForPower
                )
            })
        };
        self.empty_agenda_host()
            || self.rig().any(|p| {
                !p.suppressed && (p.access_tool_grip.is_some() || rules(p).is_some_and(trash_tool))
            })
            || run.source.and_then(definition).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::AccessTrashWithGrip(_)))
            })
    }

    pub(crate) fn root_answer(&self, a: &Offer) -> Option<i64> {
        let f = self.view.focus.as_ref()?;
        let d = rules(f)?;
        if let Some(yes) = a.answer {
            if d.ai.iter().any(|h| matches!(h, Hint::DenyStealForTurn)) {
                return Some(if yes { 150 } else { 0 });
            }
            if f.id.is_some_and(|id| {
                effects(id, Event::FirstNetDamageHere).any(|e| {
                    matches!(
                        e,
                        Effect::Corp(CorpEffect::SelectCards(Selection::ReplaceNetWithCore(_)))
                    )
                })
            }) {
                let runner = &self.view.runner;
                return Some(
                    if yes == (runner.pending_net == 1 && runner.hand_size >= 1) {
                        170
                    } else {
                        0
                    },
                );
            }
        }
        if a.kind != OfferKind::Select {
            return None;
        }
        match d.order_rule? {
            Rule::Target(t) => match t.destination {
                Destination::ReturnToRd => {
                    let run = self.view.run.as_ref()?;
                    Some(if !agenda(a) {
                        0
                    } else if t.optional && self.keep_installed(a, f, run) {
                        -1
                    } else {
                        172
                    })
                }
                Destination::TrashFor(_) => Some(if self.expendable_ice(a.card.as_deref()) {
                    142
                } else {
                    0
                }),
                _ => None,
            },
            Rule::TrashFromHq { effects: cost, .. }
                if cost.contains(&Effect::Draw(1)) && cost.contains(&Effect::Gain(1)) =>
            {
                Some(if !agenda(a) && self.view.corp.deck > 1 {
                    111
                } else {
                    -2
                })
            }
            _ => None,
        }
    }
}
