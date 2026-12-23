//! Decisions for paid windows, following engine/priority.ts. This module
//! never builds or removes legal moves. It only determines which offered
//! menus need an explicit choice before the window can close.
use crate::{
    Action, Effect, Event, Game, Phase, Piece, Side, Uid,
    cards::{
        effects,
        eligibility::{Pass, RunnerTiming, Window},
    },
    definition,
    run::{Choice, Window as RunWindow},
};
use serde::{Deserialize, Serialize};

pub const WINDOWS: &[&str] = &[
    "start-window",
    "response",
    "end-window",
    "initiation",
    "approach-ice",
    "encounter-ice",
    "movement",
    "inward",
    "approach-server",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Smart,
    Always,
    Able,
    Pass,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Stop,
    /// The index of the sole consent being exercised, never a menu default.
    Pass(usize),
    Combine,
}

fn hidden_root(cards: &[Piece]) -> bool {
    cards.iter().any(|p| !p.rezzed && !p.faceup)
}

// Only inspect public facts. A pause for a potential rez must look the same
// for a concealed agenda and an asset, even if the Corp has no credits.
fn possible_strength_rez(g: &Game, ice: &Piece) -> bool {
    if !g
        .servers
        .iter()
        .any(|s| s.ice.iter().any(|p| p.uid == ice.uid) && hidden_root(&s.ice))
    {
        return false;
    }
    let Ok(pool) = trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1]) else {
        return false;
    };
    trace7_cards::strength_bluffs().iter().any(|&id| {
        pool.defense(id, g.corp.identity.id)
            && (g.corp.credits >= id.card().cost.unwrap_or(0)
                || g.corp_sources().any(|p| {
                    definition(p.id).is_some_and(|d| {
                        (p.credits > 0
                            && (d.hosted_credits.is_some() || d.recurring_credits().is_some()))
                            || d.modifiers.iter().any(|m| {
                                matches!(
                                    m,
                                    trace7_cards::Modifier::IceRezDiscountHere(_)
                                        | trace7_cards::Modifier::RezDiscountAfterAgenda(_)
                                        | trace7_cards::Modifier::IceRezDiscountPerAgendaCounter(_)
                                )
                            })
                    })
                }))
    }) && g.strength_matters(ice)
}

fn board_stop(g: &Game, side: Side, window: &str) -> bool {
    let id = &g.runner.identity;
    if side == Side::Runner
        && !g.suppressed(id.uid)
        && id.used != Some(g.serial)
        && definition(id.id)
            .and_then(|d| d.timing.smart_bluff)
            .is_some_and(|bluff| bluff(&window_facts(g, id, window)))
    {
        return true;
    }
    if side == Side::Corp
        && g.servers.iter().any(|s| hidden_root(&s.root))
        && g.purge_before(window)
        && trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1]).is_ok_and(
            |pool| {
                trace7_cards::purge_defenses()
                    .iter()
                    .any(|&print| pool.defense(print, g.corp.identity.id))
            },
        )
    {
        return true;
    }
    // A swap may be impossible given the actual types in HQ. Offer the
    // same timing stop regardless, so the opponent cannot infer them.
    if side == Side::Corp
        && g.corp.scored.iter().any(|p| {
            definition(p.id)
                .and_then(|d| d.timing.smart_bluff)
                .is_some_and(|bluff| bluff(&window_facts(g, p, window)))
        })
    {
        return true;
    }
    match (side, window) {
        (Side::Corp, "start-window") => {
            g.active == Side::Corp && g.servers.iter().any(|site| hidden_root(&site.root))
        }
        (Side::Corp, "initiation" | "inward") => g.run.as_ref().is_some_and(|r| {
            !crate::run::central(&r.server)
                && g.server(&r.server).is_some_and(|site| {
                    hidden_root(&site.root)
                        && r.position
                            .checked_sub(1)
                            .and_then(|i| site.ice.get(i))
                            .is_some_and(|ice| ice.rezzed)
                })
                && trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1])
                    .is_ok_and(|pool| {
                        trace7_cards::before_approach_defenses()
                            .iter()
                            .any(|&print| pool.defense(print, g.corp.identity.id))
                    })
        }),
        (Side::Corp, "approach-ice") => g
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| g.piece(uid))
            .is_some_and(|p| !p.rezzed || possible_strength_rez(g, p)),
        (Side::Corp, "approach-server") => g.run.as_ref().is_some_and(|r| {
            g.servers
                .iter()
                .any(|site| hidden_root(&site.root) && crate::run::root_at_risk(g, r, &site.id))
                || (g.servers.iter().any(|s| hidden_root(&s.root))
                    && crate::run::may_steal(g, r, true)
                    && trace7_catalog::Scope::solo(g.pool_version, &g.formats[0], &g.formats[1])
                        .is_ok_and(|pool| {
                            trace7_cards::before_steal_defenses()
                                .iter()
                                .any(|&print| pool.defense(print, g.corp.identity.id))
                        }))
        }),
        (Side::Runner, "encounter-ice") => g.run.as_ref().is_some_and(|r| {
            r.phase == RunWindow::EncounterIce && r.subs.iter().any(|s| !s.broken && !s.fired)
        }),
        _ => false,
    }
}

/// Only the acting player sees legal targets. Timing gets public counts
/// and the threatened server, including when the legal menu is empty.
fn window_facts<'a>(g: &'a Game, p: &Piece, name: &'a str) -> Window<'a> {
    let site = g.run.as_ref().and_then(|r| g.server(&r.server));
    let approach_cards = site
        .into_iter()
        .flat_map(|s| crate::run::approach_offers(g, s))
        .map(|(_, offer)| offer.hq_cost())
        .max()
        .unwrap_or(0);
    let rez_draw = effects(p.id, Event::Rezzed)
        .filter_map(|effect| match effect {
            Effect::Draw(n) => Some(usize::from(n)),
            _ => None,
        })
        .sum();
    Window {
        source: p.id,
        name,
        active: g.active,
        face: p.face,
        power: p.power,
        mode: None,
        runner: g,
        stack: g.runner.deck.len(),
        grip: g.runner.hand.len(),
        held: g.hosted.iter().filter(|q| q.host == Some(p.uid)).count(),
        uid: p.uid,
        first_success: g.successful.is_empty(),
        first_central: g
            .run
            .as_ref()
            .is_some_and(|r| crate::run::central(&r.server))
            && !g
                .successful
                .servers()
                .iter()
                .any(|s| crate::run::central(s)),
        may_steal: name == "approach-server"
            && g.run
                .as_ref()
                .is_some_and(|r| crate::run::may_steal(g, r, false)),
        first_agenda: !g.stolen_this_turn && !g.scored_this_turn,
        forced_encounter: g.run.as_ref().is_some_and(|r| r.forced_encounter()),
        advancement: p.advancement,
        corp_credits: g.corp.credits,
        runner_clicks: g.runner.clicks,
        unprotected_root: name == "start-window"
            && p.rezzed
            && g.servers
                .iter()
                .any(|s| s.ice.is_empty() && s.root.iter().any(|q| q.uid == p.uid)),
        server: site.map(|s| s.id.as_str()),
        success_blocked: name == "approach-server"
            && g.run.as_ref().is_some_and(|r| r.success_blocked(g)),
        at_server: site.is_some_and(|s| s.root.iter().chain(&s.ice).any(|q| p.uid == q.uid)),
        early_advance: name == "start-window"
            && g.active == Side::Corp
            && g.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed && definition(p.id).is_some_and(|d| d.timing.uses_advancement_at_start)
            }),
        root_occupied: site.is_some_and(|s| !s.root.is_empty()),
        used: p.used == Some(g.serial),
        other_hidden_root: name == "end-window"
            && crate::corp_extra::orders::local_roots(g, p.uid, false)
                .any(|other| !other.rezzed && !other.faceup),
        other_advanceable_root: name == "end-window"
            && crate::corp_extra::orders::local_roots(g, p.uid, true)
                .next()
                .is_some(),
        approached: crate::corp_extra::selection::approached(g)
            .and_then(|uid| g.piece(uid))
            .filter(|p| p.rezzed)
            .map(|p| p.id),
        can_advance_ice: name == "approach-ice"
            && g.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| g.piece(uid))
                .is_some_and(|p| p.rezzed && g.advanceable(p)),
        occupied: site.is_some_and(|s| !s.root.is_empty() || !s.ice.is_empty()),
        has_ice_ahead: g.run.as_ref().is_some_and(|r| r.position > 0),
        innermost_ice: g.run.as_ref().is_some_and(|r| r.position == 1),
        hq: g.corp.hand.len(),
        rd: g.corp.deck.len(),
        archives: g.corp.discard.len(),
        agenda: p.agenda,
        tags: g.runner.tags,
        passed_tag: g.run.as_ref().is_some_and(|r| r.passed_tag),
        passed_removal: g.run.as_ref().is_some_and(|r| r.passed_removal),
        advanced_ice_ahead: name == "approach-ice"
            && g.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| g.piece(uid))
                .is_some_and(|p| p.advancement > 0),
        live_subroutine: name == "encounter-ice"
            && g.run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| !s.broken && !s.fired)),
        broken_subroutine: name == "encounter-ice"
            && g.run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| s.broken)),
        approach_cards,
        rez_draw,
    }
}

pub(crate) fn threatens_damage(g: &Game, p: &Piece) -> bool {
    p.rezzed
        && !g.suppressed(p.uid)
        && definition(p.id)
            .and_then(|d| d.timing.threatens_start)
            .is_some_and(|check| check(&window_facts(g, p, "start-window")))
}

pub(crate) fn charge_before(g: &Game, p: &Piece) -> bool {
    p.faceup
        && !g.suppressed(p.uid)
        && definition(p.id).and_then(|d| d.timing.charge_at_start) == Some(p.power)
}

impl RunnerTiming for Game {
    fn trojan_before_encounter(&self) -> bool {
        self.run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
            .is_some_and(|ice| {
                self.trojans().any(|p| {
                    p.host != Some(ice.uid)
                        && (ice.rezzed || definition(p.id).is_some_and(|d| d.timing.before_rez))
                })
            })
    }
    fn purge_before(&self, window: &str) -> bool {
        match window {
            "initiation" if self.run.as_ref().is_some_and(|r| r.position > 0) => {
                self.has_purge_effect()
            }
            "approach-server" => self.has_purge_effect(),
            "response" if self.active == Side::Runner && self.runner.clicks > 0 => {
                self.rig.iter().any(|p| {
                    p.faceup
                        && definition(p.id)
                            .and_then(|d| d.timing.purge_at_response)
                            .is_some_and(|n| self.viruses(p) >= n)
                })
            }
            "start-window" if self.active == Side::Runner => self.rig.iter().any(|p| {
                p.faceup
                    && definition(p.id)
                        .and_then(|d| d.timing.purge_at_start)
                        .is_some_and(|check| {
                            check(
                                self.viruses(p),
                                p.host
                                    .and_then(|uid| self.piece(uid))
                                    .is_some_and(|t| t.rezzed),
                            )
                        })
            }),
            _ => false,
        }
    }

    fn emergency_credits(
        &self,
        window: &str,
        source: trace7_catalog::PrintId,
        amount: i16,
    ) -> bool {
        match window {
            "approach-server" => crate::run::needs_access_credits(self),
            "approach-ice" => self.encounter_effect() && crate::pay::ordinary(self) < 3,
            "response"
                if self.active == Side::Corp
                    && self.corp.clicks > 0
                    && !self.corp.hand.is_empty() =>
            {
                let Ok(scope) = trace7_catalog::Scope::solo(
                    self.pool_version,
                    &self.formats[0],
                    &self.formats[1],
                ) else {
                    return false;
                };
                let money = crate::pay::ordinary(self);
                let possible = self
                    .rig
                    .iter()
                    .filter(|p| p.id == source && p.faceup && !self.suppressed(p.uid))
                    .count() as i16
                    * amount;
                let cost = trace7_cards::preventable_damage()
                    .iter()
                    .filter_map(|&id| {
                        let d = definition(id)?;
                        let (n, fee) = d.timing.preventable_damage?;
                        (self.runner.hand.len() < n
                            && self.corp.credits >= id.card().cost.unwrap_or_default()
                            && scope.has(id)
                            && self.unmet_requirement(d).is_none())
                        .then_some(fee)
                    })
                    .max()
                    .unwrap_or_default();
                cost > money && cost <= money + possible
            }
            _ => false,
        }
    }
    fn demands_clicks(&self, window: &str) -> bool {
        let Some(run) = &self.run else { return false };
        let demands = |p: &Piece| {
            if !p.rezzed || self.suppressed(p.uid) {
                return false;
            }
            let Some(card) = definition(p.id) else {
                return false;
            };
            card.timing
                .click_threat
                .is_some_and(|n| self.corp.points.max(self.runner.points) >= n)
                || (card.ice.as_ref().is_some_and(|ice| ice.break_clicks > 0)
                    && !(self.bioroid_lock == Some(self.serial)
                        && p.id.card().has_subtype("bioroid")))
        };
        match window {
            "approach-ice" => run.ice.and_then(|uid| self.piece(uid)).is_some_and(demands),
            "approach-server" => self
                .server(&run.server)
                .is_some_and(|s| s.root.iter().any(demands)),
            _ => false,
        }
    }

    fn can_trash_first_corp_card(&self) -> bool {
        self.runner_state.trashed_installed_corp != Some(self.serial)
            && self
                .run
                .as_ref()
                .and_then(|r| self.server(&r.server))
                .is_some_and(|s| s.root.iter().any(|p| p.id.card().trash.is_some()))
    }
    fn turn_start_threat(&self) -> bool {
        self.servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| threatens_damage(self, p))
    }

    fn charge_at_start(&self) -> bool {
        self.rig.iter().any(|p| charge_before(self, p))
    }

    fn other_stack_read(&self, window: &str, except: Option<u32>) -> bool {
        let source = self.run.as_ref().and_then(|r| r.source).and_then(|uid| {
            self.runner
                .resolving
                .iter()
                .find(|p| p.uid == uid && p.faceup)
        });
        std::iter::once(&self.runner.identity)
            .chain(self.rig.iter().filter(|p| p.faceup))
            .chain(source)
            .filter(|p| Some(p.uid) != except)
            .any(|p| {
                definition(p.id)
                    .and_then(|d| d.timing.reads_stack)
                    .is_some_and(|check| check(&window_facts(self, p, window)))
            })
    }

    fn grip_at_limit(&self) -> bool {
        self.runner.hand.len() >= crate::runner::hand_size(self)
    }

    fn grip_install_window(&self, window: &str) -> bool {
        !self.runner.hand.is_empty()
            && self.run.as_ref().is_some_and(|r| {
                matches!(window, "approach-ice" | "approach-server")
                    || (!r.successful && self.server(&r.server).is_none())
            })
    }

    fn hidden_install_window(&self, window: &str) -> bool {
        match self.run.as_ref() {
            None => matches!(window, "start-window" | "response"),
            Some(r) => {
                (!r.successful && self.server(&r.server).is_none())
                    || window == "approach-server"
                    || (window == "approach-ice"
                        && r.ice.and_then(|u| self.piece(u)).is_some_and(|p| p.rezzed))
            }
        }
    }

    fn heap_install_window(&self, window: &str) -> bool {
        // Only inspect public targets. The trade itself can put a program
        // into the heap, so it belongs in the pool while the cost applies.
        let vanished = self
            .run
            .as_ref()
            .is_some_and(|r| !r.successful && self.server(&r.server).is_none());
        match self.run.as_ref() {
            None if !matches!(window, "start-window" | "response") => return false,
            Some(_) if !vanished && !matches!(window, "approach-ice" | "approach-server") => {
                return false;
            }
            _ => {}
        }
        let mut candidates = self
            .runner
            .discard
            .iter()
            .chain(
                self.rig
                    .iter()
                    .filter(|p| p.faceup && !self.trashed_program()),
            )
            .filter(|p| p.id.card().kind == crate::Kind::Program);
        if vanished {
            return candidates.next().is_some();
        }
        let setup = candidates
            .clone()
            .any(|p| !p.id.card().has_subtype("icebreaker"));
        if self.run.is_none() || window == "approach-server" {
            return setup;
        }
        let Some(ice) = self
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
        else {
            return false;
        };
        if !ice.rezzed {
            use trace7_cards::Modifier;
            return !(self.active == Side::Runner && self.passed)
                && candidates.any(|p| {
                    definition(p.id).is_some_and(|d| {
                        d.triggers.iter().any(|t| t.on == Event::HostRezzed)
                            || d.modifiers.iter().any(|m| {
                                matches!(
                                    m,
                                    Modifier::IceRezTax(_)
                                        | Modifier::IceSubtypeRezTax(_, _)
                                        | Modifier::FirstIceRezTax(_)
                                )
                            })
                    })
                });
        }
        (setup && self.encounter_effect())
            || candidates.any(|p| {
                definition(p.id).is_some_and(|d| {
                    d.timing.before_encounter
                        || d.bypass.is_some()
                        || d.triggers.iter().any(|t| t.on == Event::Encountered)
                })
            })
    }

    fn encounter_effect(&self) -> bool {
        let Some(r) = &self.run else { return false };
        let Some(ice) = r.ice.and_then(|uid| self.piece(uid)).filter(|p| p.rezzed) else {
            return false;
        };
        let reacts =
            |p: &Piece| !self.suppressed(p.uid) && self.matches_trigger(p, Event::Encountered);
        reacts(ice)
            || self
                .server(&r.server)
                .is_some_and(|s| s.root.iter().any(|p| p.rezzed && reacts(p)))
    }
}

fn smart_rez(g: &Game, uid: Uid, window: &str) -> bool {
    !g.suppressed(uid)
        && g.piece(uid).is_some_and(|p| {
            definition(p.id)
                .and_then(|d| d.timing.smart_rez)
                .is_some_and(|check| check(&window_facts(g, p, window)))
        })
}

pub(crate) fn smart_ability(g: &Game, uid: Uid, index: usize, window: &str) -> bool {
    let Some(p) = g.piece(uid) else { return false };
    let Some(def) = definition(p.id).filter(|_| !g.suppressed(uid)) else {
        return false;
    };
    let ability = def.abilities.get(index);
    if let Some(discount) = ability.and_then(|a| a.release_discount()) {
        return crate::runner::holding::can_release(g, uid, discount);
    }
    // A pump is available whenever another reason opens the window.
    // Deciding whether to pause must never inspect private grip identities.
    let pump = ability.is_some_and(|a| (a.quote)(g.ability_counters(p)).pump.is_some());
    if !pump && window == "response" && p.id.card().side == g.active {
        return true;
    }
    let Some(check) = def.timing.smart_stop else {
        return !pump;
    };
    let mut facts = window_facts(g, p, window);
    facts.mode = ability.and_then(|a| a.mode?.id);
    check(&facts)
}

/// A Corp pass just before approaching a rezzed ice should suppress only
/// those same options in Smart timing. Neither seat's menu is altered.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct IcePass {
    ice: Uid,
    declined: Vec<Action>,
}

impl IcePass {
    fn matches(&self, action: &Action) -> bool {
        self.declined.iter().any(|old| match (old, action) {
            (Action::Rez { uid, .. }, Action::Rez { uid: next, .. }) => uid == next,
            _ => old == action,
        })
    }
}

pub(crate) fn record_pass(g: &mut Game) {
    if g.side == Side::Corp
        && let Some(r) = g.run.as_ref()
        && matches!(r.phase, RunWindow::Initiation | RunWindow::Inward)
        && let Some(ice) = g
            .server(&r.server)
            .and_then(|s| s.ice.get(r.position.checked_sub(1)?))
            .filter(|ice| ice.rezzed)
            .map(|ice| ice.uid)
    {
        let mut declined = Vec::new();
        crate::run::actions(g, &mut declined);
        declined.retain(|a| matches!(a, Action::Ability { .. } | Action::Rez { .. }));
        if let Some(r) = &mut g.run {
            r.approach_pass = Some(Box::new(IcePass { ice, declined }));
        }
    }
    let Some(window) = g.window() else { return };
    let responses = |p: &Piece| {
        let on_pass = definition(p.id)?.timing.on_pass?;
        on_pass(&window_facts(g, p, window))
    };
    let response = if g.side == Side::Runner {
        crate::runner::active(g).find_map(responses)
    } else {
        g.servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
            .find_map(responses)
    };
    if let (Some(Pass::UntilNextTag), Some(r)) = (response, &mut g.run) {
        if g.side == Side::Runner {
            r.passed_removal = true;
        } else {
            r.passed_tag = true;
        }
    }
}

/// Can be asked about the *opponent's* menu before combining a paid
/// window and the active player's click actions. Do not use g.side for it.
pub fn smart_stop(g: &Game, side: Side, window: &str, actions: &[Action]) -> bool {
    if window == "response"
        && side != g.active
        && !board_stop(g, side, window)
        && g.covered_response(actions)
    {
        return false;
    }
    let prior = if side == Side::Corp && window == "approach-ice" {
        g.run.as_ref().and_then(|r| {
            r.approach_pass
                .as_ref()
                .filter(|p| r.ice == Some(p.ice) && g.piece(p.ice).is_some_and(|ice| ice.rezzed))
        })
    } else {
        None
    };
    (prior.is_none() && board_stop(g, side, window))
        || actions.iter().any(|a| match a {
            _ if prior.is_some_and(|p| p.matches(a)) => false,
            Action::Continue | Action::Encounter(Choice::Pump { .. }) => false,
            Action::Ability { uid, index } => smart_ability(g, *uid, *index, window),
            _ if window == "response" && side == g.active => true,
            Action::Rez { uid, .. } => smart_rez(g, *uid, window),
            _ => true,
        })
}

/// Only the revealed discard itself may be passed automatically. A root
/// card on Archives, an agenda, or any alternative action still needs input.
fn public_discard(g: &Game, menu: &[Action]) -> bool {
    if g.phase != Phase::Run
        || g.side != Side::Runner
        || !matches!(menu, [Action::Encounter(Choice::Leave)])
    {
        return false;
    }
    g.run.as_ref().is_some_and(|r| {
        r.phase == RunWindow::Access
            && r.server == "archives"
            && r.access
                .is_some_and(|uid| g.corp.discard.iter().any(|p| p.uid == uid && p.faceup))
    })
}

pub fn policy(g: &Game, menu: &[Action], mode: Mode, both_smart: bool) -> Decision {
    if g.winner.is_some() {
        return Decision::Stop;
    }
    let Some(window) = g.window() else {
        return if mode == Mode::Smart && public_discard(g, menu) {
            Decision::Pass(0)
        } else {
            Decision::Stop
        };
    };
    // Unrecognized future windows and missing pass actions require input.
    if !WINDOWS.contains(&window) {
        return Decision::Stop;
    }
    let Some(pass) = menu.iter().position(|a| *a == Action::Continue) else {
        return Decision::Stop;
    };
    if window == "response"
        && g.side == g.active
        && both_smart
        && mode == Mode::Smart
        && g.can_combine()
    {
        return Decision::Combine;
    }
    let stop = match mode {
        Mode::Always => true,
        Mode::Pass => false,
        Mode::Able => menu.iter().any(|a| *a != Action::Continue),
        Mode::Smart => !g.kept_start() && smart_stop(g, g.side, window, menu),
    };
    if stop {
        Decision::Stop
    } else {
        Decision::Pass(pass)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, table};

    #[test]
    fn charge_and_draw_use_public_deadlines_without_removing_paid_actions() {
        let mut g = table();
        let room = install(&mut g, "stoneship_chart_room");
        let program = install(&mut g, "hyperbaric");
        g.piece_mut(program).unwrap().power = 2;
        let threat = install(&mut g, "clearinghouse");
        g.phase = Phase::Start;
        let actions = g.actions();
        for (uid, index) in [(room, 0), (room, 1), (program, 0)] {
            assert!(actions.contains(&Action::Ability { uid, index }));
        }
        assert!(matches!(
            policy(&g, &actions, Mode::Smart, false),
            Decision::Pass(_)
        ));
        assert_eq!(policy(&g, &actions, Mode::Able, false), Decision::Stop);
        assert!(smart_ability(&g, program, 0, "response"));
        g.active = Side::Corp;
        assert!(!smart_ability(&g, program, 0, "response"));
        assert!(!smart_stop(&g, Side::Runner, "start-window", &actions));
        g.piece_mut(threat).unwrap().advancement = 1;
        g.piece_mut(threat).unwrap().rezzed = false;
        assert!(!smart_stop(&g, Side::Runner, "start-window", &actions));
        g.piece_mut(threat).unwrap().rezzed = true;
        assert!(smart_ability(&g, room, 0, "start-window"));
        assert!(!smart_ability(&g, room, 1, "start-window"));
        assert_eq!(policy(&g, &actions, Mode::Smart, false), Decision::Stop);
        g.runner.deck.clear();
        assert!(!smart_stop(&g, Side::Runner, "start-window", &actions));
        assert!(smart_ability(&g, room, 1, "approach-server"));
        assert!(!smart_ability(&g, room, 0, "approach-server"));
    }

    #[test]
    fn buffer_drive_only_interrupts_before_an_active_success_reader() {
        for event in [false, true] {
            let mut g = table();
            let drive = install(&mut g, "buffer_drive");
            g.runner.discard.push(g.runner.hand.pop().unwrap());
            if event {
                let uid = g.runner.hand[0].uid;
                g.runner.hand[0].id = crate::id("jailbreak").unwrap();
                g.apply(Action::Play { uid, cost: 0 }).unwrap();
                g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
                    .unwrap();
            } else {
                g.apply(Action::Run("hq".into())).unwrap();
            }
            for _ in 0..12 {
                if g.window() == Some("approach-server") && g.side == Side::Runner {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            assert_eq!(g.window(), Some("approach-server"));
            assert!(g.actions().contains(&Action::Ability {
                uid: drive,
                index: 0
            }));
            assert_eq!(smart_ability(&g, drive, 0, "approach-server"), event);
            if !event {
                install(&mut g, "dreamnet");
                assert!(smart_ability(&g, drive, 0, "approach-server"));
                g.successful.push("archives".into());
                assert!(!smart_ability(&g, drive, 0, "approach-server"));
            }
        }
    }

    #[test]
    fn smart_opening_reaches_first_click_only_after_mandatory_draw() {
        let mut g = table();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Mulligan;
        let opening = g.corp.hand.len();
        for _ in 0..2 {
            assert_eq!(policy(&g, &g.actions(), Mode::Smart, true), Decision::Stop);
            g.apply(Action::Keep).unwrap();
        }
        for _ in 0..2 {
            let menu = g.actions();
            let Decision::Pass(index) = policy(&g, &menu, Mode::Smart, true) else {
                panic!("unexpected start stop")
            };
            g.apply(menu[index].clone()).unwrap();
        }
        assert_eq!(g.corp.hand.len(), opening + 1);
        assert_eq!(
            policy(&g, &g.actions(), Mode::Smart, true),
            Decision::Combine
        );
        g.combine().unwrap();
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.corp.clicks, 3);
        assert!(g.actions().contains(&Action::Credit));
        assert!(g.actions().contains(&Action::Purge));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, true), Decision::Stop);
    }

    #[test]
    fn start_stop_does_not_disclose_a_concealed_agenda() {
        for name in ["offworld_office", "nico_campaign"] {
            let mut g = table();
            g.side = Side::Corp;
            g.active = Side::Corp;
            g.phase = Phase::Start;
            let uid = install(&mut g, name);
            g.piece_mut(uid).unwrap().rezzed = false;
            g.corp.credits = 0;
            assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
            assert_eq!(
                policy(&g, &g.actions(), Mode::Pass, false),
                Decision::Pass(0)
            );
            assert_eq!(
                policy(&g, &g.actions(), Mode::Able, false),
                Decision::Pass(0)
            );
        }
    }

    #[test]
    fn archive_recovery_interrupts_only_an_endangered_draw() {
        let mut g = table();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Start;
        install(&mut g, "spin_doctor");
        g.corp.discard.push(g.corp.hand.pop().unwrap());
        assert!(matches!(
            policy(&g, &g.actions(), Mode::Smart, false),
            Decision::Pass(_)
        ));
        g.corp.deck.clear();
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }

    #[test]
    fn smart_swap_stop_is_identical_with_and_without_a_legal_hq_target() {
        let mut g = table();
        let uid = install(&mut g, "project_yagi_uda");
        let mut agenda = g.take(uid).unwrap();
        agenda.agenda = 1;
        g.corp.scored.push(agenda);
        // A face-down approach is a new opportunity. An unchanged public
        // approach to rezzed ice is already covered by the initiation pass.
        let ice = install(&mut g, "palisade");
        g.piece_mut(ice).unwrap().rezzed = false;
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.window() == Some("approach-ice") && g.side == Side::Corp {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.window(), Some("approach-ice"));
        let ability = Action::Ability { uid, index: 0 };
        assert!(!g.actions().contains(&ability));
        assert!(crate::corp_extra::paid(&mut g, uid, 0).is_err());
        assert_eq!(g.corp.scored[0].agenda, 1);
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
        g.corp.hand[0].id = crate::id("anemone").unwrap();
        assert!(g.actions().contains(&ability));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }

    #[test]
    fn passing_tag_defense_preserves_the_ability_and_a_new_tag_restores_the_stop() {
        let mut g = table();
        let uid = install(&mut g, "b_1001");
        let ice = install(&mut g, "palisade");
        let p = g.take(ice).unwrap();
        g.server_mut("rd").unwrap().ice.push(p);
        g.tag(1).unwrap();
        g.apply(Action::Run("rd".into())).unwrap();
        g.apply(Action::Continue).unwrap();
        let ability = Action::Ability { uid, index: 0 };
        assert!(g.actions().contains(&ability));
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
        g.apply(Action::Continue).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.window(), Some("approach-ice"));
        let mut g = crate::test_support::restore(&g);
        assert!(g.actions().contains(&ability));
        assert!(matches!(
            policy(&g, &g.actions(), Mode::Smart, false),
            Decision::Pass(_)
        ));
        g.tag(1).unwrap();
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
    }
}
