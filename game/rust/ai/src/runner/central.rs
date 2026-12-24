//! Decisions that turn an upcoming central access into a different one.
//! Each picker is priced against the specific seat's current menu.
use super::*;
use trace7_rules::cards::{
    AlternativeBreach, Event, RunnerEffect, effects,
    selection::{RunnerPile, ToGrip},
};

pub(crate) fn bypass_blocked(ice: &Seen, site: &Server) -> bool {
    !ice.suppressed && rules(ice).is_some_and(|d| d.modifiers.contains(&Modifier::NoBypass))
        || site.root.iter().any(|p| {
            p.rezzed
                && !p.suppressed
                && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::NoBypassHere))
        })
}

pub(crate) fn grows_access(id: PrintId, when: Event) -> bool {
    effects(id, when).any(|e| matches!(e, Effect::Runner(RunnerEffect::ExtraAccessPerVirus)))
}

pub(crate) fn access_limit(id: PrintId, rd: bool) -> i64 {
    effects(id, if rd { Event::RdBreach } else { Event::HqBreach })
        .find_map(|e| match e {
            Effect::Runner(RunnerEffect::ExtraAccessForPower(n)) => Some(i64::from(n)),
            _ => None,
        })
        .unwrap_or_default()
}

pub(crate) fn charges_rd_on_hq(id: PrintId) -> bool {
    access_limit(id, true) > 0
        && effects(id, Event::SuccessfulHq)
            .any(|e| matches!(e, Effect::Runner(RunnerEffect::Power(n)) if n > 0))
}

fn denies_ice(id: PrintId) -> bool {
    definition(id).is_some_and(|d| {
        d.requires_bad_publicity() && d.play_runs().any(|step| step.run.ice_rez_limit == Some(0))
    })
}
fn returns_event(d: &Definition) -> bool {
    matches!(d.play, [Effect::ToGrip(ToGrip::Heap { .. })])
        || d.abilities.iter().any(|a| {
            matches!(
                a.effects(),
                [Effect::RunnerPile(RunnerPile::ReplayEvent { free: false })]
            )
        })
}

impl Seat<'_> {
    pub(crate) fn stored_access(&self, rd: bool) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && p.counters.power > 0)
            .filter_map(|p| Some(access_limit(p.id?, rd).min(p.counters.power)))
            .sum()
    }

    // Taking HQ first can load the next R&D breach. Avoid valuing the
    // charge when a rezzed layer prevents spending it or storage is full.
    pub(super) fn loads_rd(&self) -> bool {
        self.view.corp.deck > 1
            && self.rig().filter(|p| !p.suppressed).any(|p| {
                p.id.is_some_and(|id| {
                    charges_rd_on_hq(id) && p.counters.power < access_limit(id, true)
                })
            })
            && self
                .server("rd")
                .ice
                .iter()
                .all(|p| !p.rezzed || self.row_price(p).is_some())
    }

    pub(crate) fn width_from_viruses(&self, rd: bool) -> i64 {
        let when = if rd {
            Event::RdAccessCount
        } else {
            Event::HqAccessCount
        };
        // Count all but the first counter. A successful approach earns
        // one before the count, a neutral arrival earns none.
        let neutral = i64::from(!self.arrival_succeeds(if rd { "rd" } else { "hq" }));
        self.rig()
            .filter(|p| !p.suppressed && p.counters.virus > 0)
            .filter_map(|p| grows_access(p.id?, when).then_some(p.counters.virus - neutral))
            .sum()
    }

    // Also used when the event has already left grip and the destination
    // is being chosen. Do not suppress costs for already rezzed ice.
    pub(super) fn denial_target(&self) -> Option<usize> {
        let v = self.view;
        if v.run.is_some() || v.corp.bad_pub == 0 || v.active.is_corp() {
            return None;
        }
        let site = v.servers.iter().find(|s| {
            !matches!(s.id.as_str(), "hq" | "rd" | "archives")
                && !s.ice.is_empty()
                && s.ice.iter().all(|p| !p.rezzed)
                && s.root.iter().any(|p| {
                    p.counters.advancement > 0
                        && p.print().is_none_or(|id| id.card().kind == Kind::Agenda)
                })
        })?;
        let at = v
            .offers
            .iter()
            .enumerate()
            .filter(|(_, a)| !a.early_answer && !a.secondary && !a.play_warning);
        if v.phase == "choice" {
            let p = v.focus.as_ref()?;
            if p.id.is_some_and(denies_ice) {
                return at.into_iter().find_map(|(i, a)| {
                    (a.mode.as_deref().or(a.server.as_deref()) == Some(site.id.as_str()))
                        .then_some(i)
                });
            }
            if rules(p).is_some_and(returns_event) {
                return at
                    .into_iter()
                    .find_map(|(i, a)| a.id.is_some_and(denies_ice).then_some(i));
            }
            return None;
        }
        if v.phase != "action" {
            return None;
        }
        if let Some(i) = at
            .clone()
            .find_map(|(i, a)| (a.kind == "play" && a.id.is_some_and(denies_ice)).then_some(i))
        {
            return Some(i);
        }
        let event = v
            .runner
            .discard
            .iter()
            .filter_map(|p| p.id)
            .find(|&id| denies_ice(id))?;
        let price = i64::from(event.card().cost?);
        at.into_iter().find_map(|(i, a)| {
            let d = rules(a)?;
            let replay = a.kind == "ability"
                && d.abilities.iter().any(|x| {
                    matches!(
                        x.effects(),
                        [Effect::RunnerPile(RunnerPile::ReplayEvent { free: false })]
                    )
                });
            let from_heap =
                a.kind == "play" && matches!(d.play, [Effect::ToGrip(ToGrip::Heap { .. })]);
            ((replay || from_heap)
                && self.credits >= cost(a) + price
                && self.clicks >= a.click_cost.max(1) + i64::from(from_heap))
            .then_some(i)
        })
    }
    pub(super) fn central_pick(&self) -> Option<usize> {
        let v = self.view;
        if self.level != ARCHITECT {
            return None;
        }
        if let Some(run) = &v.run
            && matches!(run.server.as_str(), "hq" | "rd")
        {
            let size = if run.server == "rd" {
                v.corp.deck
            } else {
                v.corp.hand_size as i64
            };
            if size > 1
                && let Some(i) = v.offers.iter().position(|a| {
                    a.kind == "ability"
                        && !a.secondary
                        && rules(a).is_some_and(|d| {
                            d.abilities
                                .iter()
                                .any(|x| x.central_access_target().is_some())
                        })
                })
            {
                return Some(i);
            }
            if let Some(d) = v.focus.as_ref().and_then(rules)
                && d.abilities
                    .iter()
                    .any(|x| x.central_access_target().is_some())
            {
                return v.offers.iter().position(|a| {
                    a.mode.as_deref().or(a.server.as_deref()) == Some(run.server.as_str())
                });
            }
        }
        if v.phase == "action"
            && v.active == trace7_rules::Side::Runner
            && v.run.is_none()
            && self.rig().any(|p| {
                !p.suppressed
                    && rules(p).is_some_and(|d| d.modifiers.contains(&Modifier::ProtectCybernetics))
            })
        {
            return v.offers.iter().position(|a| {
                a.kind == "play"
                    && !a.early_answer
                    && !a.secondary
                    && !a.play_warning
                    && a.id.is_some_and(|id| {
                        effects(id, Event::Installed)
                            .any(|e| matches!(e, Effect::CyberneticDamage(..)))
                            && effects(id, Event::RunStarted)
                                .any(|e| matches!(e, Effect::Runner(RunnerEffect::RunBoost(_))))
                    })
            });
        }
        if v.phase != "choice" {
            return None;
        }
        let focus = v.focus.as_ref()?;
        let d = rules(focus)?;
        if matches!(d.alternative_breach, Some(AlternativeBreach::ReturnArchive)) {
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let hit = self.single_access_damage(a.id?, AccessSite::Archives, 0);
                    (hit > self.hand.len() as i64).then_some((hit, i))
                })
                .max()
                .map(|(_, i)| i);
        }
        if matches!(d.play, [Effect::ToGrip(ToGrip::Breaker)]) {
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let id = a.id?;
                    let answer = self
                        .layers()
                        .filter(|ice| ice.rezzed && self.row_price(ice).is_none())
                        .filter(|ice| {
                            self.breaker_price(
                                &Seen {
                                    id: Some(id),
                                    ..Default::default()
                                },
                                ice,
                            )
                            .is_some()
                        })
                        .count();
                    let duplicate = self.hand.iter().any(|p| p.id == Some(id));
                    Some(((answer, !duplicate), i))
                })
                .max_by_key(|(value, _)| *value)
                .map(|(_, i)| i);
        }
        if effects(focus.id?, Event::Installed)
            .any(|e| matches!(e, Effect::Runner(RunnerEffect::DesignateServer(_))))
            && effects(focus.id?, Event::SuccessfulRun).any(|e| matches!(e, Effect::Take(_)))
        {
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let lane = a.mode.as_deref()?;
                    if !v.servers.iter().any(|s| s.id == lane) {
                        return None;
                    }
                    Some((self.run(lane, 0), i))
                })
                .max()
                .map(|(_, i)| i);
        }
        None
    }
}
