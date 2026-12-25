//! Decisions that turn an upcoming central access into a different one.
//! Each picker is priced against the specific seat's current menu.
use super::*;
use trace7_rules::cards::{
    AlternativeBreach, Event, RunnerEffect, effects,
    selection::{RunnerPile, ToGrip},
};

pub(crate) fn pays_designated(id: PrintId) -> bool {
    effects(id, Event::Installed)
        .any(|e| matches!(e, Effect::Runner(RunnerEffect::DesignateServer(_))))
        && effects(id, Event::SuccessfulRun).any(|e| matches!(e, Effect::Take(1..)))
}

/// A success pays from a finite balance. Some installations choose a
/// server before the load trigger puts that balance on the card.
pub(super) fn designated_balance(id: PrintId) -> Option<(i64, i64)> {
    if !pays_designated(id) {
        return None;
    }
    let load = effects(id, Event::Installed).find_map(|e| match e {
        Effect::Load(n) => Some(i64::from(n)),
        _ => None,
    })?;
    let take = effects(id, Event::SuccessfulRun).find_map(|e| match e {
        Effect::Take(n) if n > 0 => Some(i64::from(n)),
        _ => None,
    })?;
    Some((load, take))
}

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

/// The second successful visit can widen the ordinary breach or
/// a run launched from the tool itself.
pub(super) fn grows_on_return(id: PrintId, name: &str) -> bool {
    grows_access(
        id,
        if name == "rd" {
            Event::RdAccessCount
        } else {
            Event::HqAccessCount
        },
    ) || definition(id).is_some_and(|d| {
        d.run_abilities().any(|(_, step)| {
            step.run.extra_access == Access::Virus && runs::attacks(step.run.target, name)
        })
    })
}

pub(crate) fn access_limit(id: PrintId, rd: bool) -> i64 {
    effects(id, if rd { Event::RdBreach } else { Event::HqBreach })
        .find_map(|e| match e {
            Effect::Runner(RunnerEffect::ExtraAccessForPower(n)) => Some(i64::from(n)),
            _ => None,
        })
        .unwrap_or_default()
}

/// Additional R&D accesses from a successful HQ run, capped per
/// installed copy. Stored power is already part of the base quota.
pub(crate) fn rd_charge(id: PrintId, stored: i64) -> i64 {
    let space = access_limit(id, true) - stored;
    if space <= 0 {
        return 0;
    }
    effects(id, Event::SuccessfulHq)
        .filter_map(|e| match e {
            Effect::Runner(RunnerEffect::Power(n)) => Some(i64::from(n)),
            _ => None,
        })
        .sum::<i64>()
        .clamp(0, space)
}

pub(crate) fn charges_rd_on_hq(id: PrintId) -> bool {
    rd_charge(id, 0) > 0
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

/// Reusable width on a return visit and counters earned by the
/// current one. Stored power can fund only one attack.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct ReturnAccess {
    pub once: usize,
    pub virus: usize,
    pub next_hq: usize,
    pub next_rd: usize,
}

impl ReturnAccess {
    pub(super) fn grows(self) -> bool {
        self.next_hq > 0 || self.next_rd > 0
    }
}

impl Seat<'_> {
    pub(super) fn return_access(&self, site: &str) -> ReturnAccess {
        let permanent = self.breach_bonus(site, false);
        let rd = site == "rd";
        let mut virus = 0;
        let mut next_hq = 0;
        let mut once = if site == "hq" {
            (self.breach_bonus("hq", true) - permanent).max(0) as usize
        } else {
            0
        };
        let mut next_rd = 0;
        if rd || site == "hq" {
            for p in self.rig().filter(|p| !p.suppressed) {
                let Some(id) = p.print() else {
                    continue;
                };
                let limit = access_limit(id, true);
                if rd && limit > 0 && access_limit(id, false) == 0 {
                    once += limit.min(p.counters.power) as usize;
                }
                if !rd {
                    next_rd += rd_charge(id, p.counters.power) as usize;
                }
                // A passive count or an unconditional one-click run.
                // Use just one source: an activation cannot borrow the
                // virus balances of other programs in the rig.
                let when = if rd {
                    Event::RdAccessCount
                } else {
                    Event::HqAccessCount
                };
                if grows_on_return(id, site)
                    && (grows_access(id, when)
                        || rules(p).is_some_and(|d| {
                            d.run_abilities().any(|(a, step)| {
                                step.run.extra_access == Access::Virus
                                    && matches!(a.cost, Cost::Click(1))
                                    && a.extra.is_none()
                                    && a.requirement.is_none()
                                    && !a.once
                            })
                        }))
                {
                    virus = virus.max(p.counters.virus as usize);
                    if rd {
                        next_rd = 1;
                    } else {
                        next_hq = 1;
                    }
                }
            }
        }
        ReturnAccess {
            once,
            virus,
            next_hq,
            next_rd,
        }
    }

    /// The same power bank can widen either central breach, once.
    pub(crate) fn discretionary_access(&self) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && p.counters.power > 0)
            .filter_map(|p| {
                rules(p)?
                    .abilities
                    .iter()
                    .filter_map(|a| {
                        let (fee, cards) = a.central_access_target()?;
                        Some(p.counters.power.checked_div(i64::from(fee))? * i64::from(cards))
                    })
                    .max()
            })
            .sum()
    }

    pub(crate) fn stored_access(&self, rd: bool) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && p.counters.power > 0)
            .filter_map(|p| Some(access_limit(p.id?, rd).min(p.counters.power)))
            .sum()
    }

    /// The normal quota already counts the power held. Apply only the
    /// unused first-payment trigger and only up to the breach's limit.
    pub(super) fn charge_on_spend(&self, rd: bool) -> i64 {
        self.rig()
            .filter(|p| !p.suppressed && p.used.first() == Some(&false))
            .filter_map(|p| {
                let id = p.id?;
                let d = definition(id)?;
                if !matches!(
                    d.turn_limits.first()?.usage,
                    trace7_rules::cards::limits::Usage::InstalledSpend
                ) {
                    return None;
                }
                let extra: i64 = effects(id, Event::FirstInstalledSpend)
                    .filter_map(|fx| match fx {
                        Effect::Runner(RunnerEffect::Power(n)) => Some(i64::from(n)),
                        _ => None,
                    })
                    .sum();
                Some(extra.min(access_limit(id, rd) - p.counters.power).max(0))
            })
            .sum()
    }

    // Taking HQ first can load the next R&D breach. Avoid valuing the
    // charge when a rezzed layer prevents spending it or storage is full.
    pub(super) fn loads_rd(&self) -> bool {
        self.view.corp.deck > 1
            && self
                .rig()
                .filter(|p| !p.suppressed)
                .any(|p| p.id.is_some_and(|id| rd_charge(id, p.counters.power) > 0))
            && self
                .server("rd")
                .ice
                .iter()
                .all(|p| !p.rezzed || self.row_price(p).is_some())
    }

    /// Another permanent interface widens every breach. An installed
    /// copy does not make the next redundant unless the pile is exhausted.
    pub(super) fn widens_access(&self, card: &Card, d: &Definition) -> bool {
        !card.unique
            && card.kind == Kind::Hardware
            && d.modifiers.iter().any(|m| match *m {
                Modifier::ExtraBreach(target, 1..) => {
                    let rd = runs::attacks(target, "rd")
                        && self.view.corp.deck > self.breach_bonus("rd", false) + 1;
                    let hq = runs::attacks(target, "hq")
                        && self.view.corp.hand_size as i64 > self.breach_bonus("hq", false) + 1;
                    rd || hq
                }
                _ => false,
            })
    }

    /// Before the Corp can purge, another successful run may reach
    /// deeper. Do not charge it when already accessing the entire pile.
    pub(crate) fn growth_value(&self, site: &str, repeated: bool) -> i64 {
        let (when, size, value) = match site {
            "rd" => (
                Event::RdAccessCount,
                self.view.corp.deck,
                if repeated { 270 } else { 200 },
            ),
            "hq" => (Event::HqAccessCount, self.view.corp.hand_size as i64, 160),
            _ => return 0,
        };
        if self
            .rig()
            .filter(|p| !p.suppressed)
            .filter_map(|p| p.id)
            .any(|id| grows_access(id, when))
            && self.arrival_succeeds(site)
            && size > 1 + self.breach_bonus(site, false) + self.width_from_viruses(site == "rd")
        {
            value
        } else {
            0
        }
    }

    pub(crate) fn width_from_viruses(&self, rd: bool) -> i64 {
        self.virus_width(rd, false)
    }

    pub(crate) fn virus_width(&self, rd: bool, purged: bool) -> i64 {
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
            .filter_map(|p| {
                grows_access(p.id?, when).then(|| (self.virus_stock(p, purged) - neutral).max(0))
            })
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
                && s.root
                    .iter()
                    .any(|p| p.counters.advancement > 0 && self.may_hold_agenda(p))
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
    /// A remote can disappear before the stored run begins. Prefer
    /// a stable central and quote its actual instruction and entry fees.
    pub(super) fn delayed_route(&self, id: PrintId, lane: &str) -> Option<i64> {
        use trace7_rules::cards::selection::Site;
        let plan = definition(id)?.designated_run(Site::from_id(lane)?)?;
        if !matches!(lane, "hq" | "rd" | "archives") || !self.arrival_succeeds(lane) {
            return Some(0);
        }
        let (fee, clicks) = if self.view.phase == "action" {
            (0, 0)
        } else {
            runs::card_fees(self.view, self.server(lane), id, true)
        };
        Some(self.route(lane, Some(id), fee, clicks, Some(&plan), Launch::Now))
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
                && run.ice_ahead == 0
                && !run.no_access
                && !run.no_steal
                && !run.temporary
                && self.breach_reward(&run.server).is_none()
                && run
                    .source
                    .and_then(definition)
                    .is_none_or(|d| d.run_notes.instead.is_none())
                && let Some(i) = v.offers.iter().position(|a| {
                    a.kind == "ability"
                        && !a.secondary
                        && a.direct_ability()
                            .is_some_and(|a| a.central_access_target().is_some())
                })
            {
                // Subtract unspent power. Pile and threshold bonuses,
                // including purchases already made, still count.
                let mut quota = self.central_quota(run.server == "rd", false);
                quota.cards -= self.discretionary_access();
                let extra = run.instruction.map_or(Access::None, |r| {
                    r.extra_access
                        .on_arrival(self.arrival_succeeds(&run.server))
                });
                if size > quota.width(self.source_access(extra, run.source)) {
                    return Some(i);
                }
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
            && self.protects_cybernetics()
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
            let damage = self.known_access_damage(self.server("archives"));
            let empty = v.corp.discard.iter().all(|p| p.id.is_some() && !agenda(p));
            let site = self.server("archives");
            if damage <= self.hand.len() as i64 && !empty
                || self.visible_win(site)
                    && self.win_on_this_breach(
                        site,
                        access::Funding {
                            cash: self.credits,
                            cards: self.hand.len() as i64,
                            ..Default::default()
                        },
                    )
            {
                return None;
            }
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let hit = self.single_access_damage(a.id?, AccessSite::Archives, 0);
                    (hit > 0).then_some((hit, i))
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
        if !pays_designated(focus.id?)
            && !d
                .modifiers
                .iter()
                .any(|m| matches!(m, Modifier::BreakAtDesignation(_)))
            && effects(focus.id?, Event::Installed)
                .any(|e| matches!(e, Effect::Runner(RunnerEffect::DesignateServer(_))))
        {
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let lane = a.mode.as_deref().or(a.server.as_deref())?;
                    v.servers.iter().find(|s| s.id == lane)?;
                    Some((
                        self.delayed_route(focus.id?, lane)
                            .unwrap_or_else(|| self.run(lane, 0)),
                        i,
                    ))
                })
                .max()
                .map(|(_, i)| i);
        }
        if pays_designated(focus.id?) {
            return v
                .offers
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    let lane = a.mode.as_deref()?;
                    if !v.servers.iter().any(|s| s.id == lane) {
                        return None;
                    }
                    let Some((load, take)) = designated_balance(focus.id?) else {
                        return Some((self.run(lane, 0), i));
                    };
                    // Quote the same funded run that will be available after
                    // the picker, including empty or already-seen breaches.
                    let mut memory = self.memory.clone();
                    memory.runs.remember(v, self.level, a);
                    let s = Seat::new(
                        v,
                        &memory,
                        Context {
                            level: self.level,
                            practice: self.practice,
                            own: self.own,
                            opponent: self.opponent,
                            roll: None,
                        },
                    );
                    let first = s.route(lane, None, 0, 1, None, Launch::Now);
                    if first <= 0 || !s.arrival_succeeds(lane) {
                        return Some((first.min(0), i));
                    }
                    // A remote can vanish. On a central, count only a
                    // few additional payouts and charge passage on each.
                    // Accessing the same card again is no extra prize.
                    let site = s.server(lane);
                    let mut extra = 0;
                    if matches!(lane, "hq" | "rd" | "archives")
                        && let Some(after) = s.approach_cost(
                            lane,
                            site.ice.iter(),
                            s.credits,
                            s.hand.len() as i64,
                            0,
                            None,
                        )
                    {
                        let toll = (s.credits - after.credits).max(0);
                        let risk = after.risk.max(after.anonymous).max(0);
                        let repeats = ((load / take) - 1).clamp(0, 3);
                        extra = repeats * (10 * (take - toll) - risk / 10).max(0);
                    }
                    Some((first + extra, i))
                })
                .max()
                .map(|(_, i)| i);
        }
        None
    }
}
