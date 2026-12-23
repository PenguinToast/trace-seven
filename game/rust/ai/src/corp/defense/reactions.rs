//! Evaluate severable defenses and the consequences of resolving a root's
//! ability. The same trace calculation prices both passing and firing it.
use super::*;
use trace7_rules::cards::{CorpEffect, Selection, orders::Rule, selection::Destination};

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
            } else if a.kind == "play" {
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
        if a.kind == "ability" && destroys_server(d) {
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
                && !s.root.iter().any(agenda)
                && s.ice
                    .iter()
                    .any(|ice| ice.rezzed && uid.is_none_or(|uid| ice.uid == uid))
        })
    }

    pub(crate) fn salvage(&self, a: &Offer) -> Option<i64> {
        if a.kind != "ability" {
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
        if a.kind != "select" {
            return None;
        }
        match d.order_rule? {
            Rule::Target(t) => match t.destination {
                Destination::ReturnToRd if self.view.run.is_some() => {
                    Some(if agenda(a) { 172 } else { 0 })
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

impl Seat<'_> {
    pub(crate) fn pass_ice_toll(&self, site: &Server) -> i64 {
        site.root
            .iter()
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
}
