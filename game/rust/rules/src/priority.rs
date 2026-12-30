//! Decisions for paid windows. This module
//! never builds or removes legal moves. It only determines which offered
//! menus need an explicit choice before the window can close.
mod automation;
mod corp;
mod reaction;
pub use automation::{Automation, WindowPolicy};
pub(crate) use corp::decline_trigger;
pub(crate) use reaction::take_reaction;

use crate::{
    Action, Event, Game, Piece, Side, Uid,
    cards::eligibility::{Pass, RunnerTiming, Window},
    definition,
    run::{Choice, Grant, Window as RunWindow},
};
use serde::{Deserialize, Serialize};

pub use trace7_cards::eligibility::{PaidWindow, WINDOWS};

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
pub enum Decision<P = usize> {
    Stop,
    /// The sole consent being exercised. A policy returns a position scoped
    /// to the inspected menu. The driver may bind it to an owned action.
    Pass(P),
    /// Carry the authorization that permits folding the response window.
    Combine(Mode),
}

impl<P> Decision<P> {
    pub fn map_pass<T>(self, bind: impl FnOnce(P) -> T) -> Decision<T> {
        match self {
            Self::Pass(p) => Decision::Pass(bind(p)),
            Self::Stop => Decision::Stop,
            Self::Combine(mode) => Decision::Combine(mode),
        }
    }
}

/// Settle one priority cascade. Only automatic moves consume budget.
/// Both a stop and a combined offer return control to the player, even
/// immediately after the final permitted pass. Never execute a pass beyond
/// the limit. No pending pass or authorization survives a menu change.
pub fn settle<S, P, E: From<&'static str>>(
    state: &mut S,
    mut remaining: usize,
    mut decide: impl FnMut(&mut S) -> Decision<P>,
    mut pass: impl FnMut(&mut S, P) -> Result<(), E>,
    combine: impl FnOnce(&mut S, Mode) -> Result<(), E>,
) -> Result<(), E> {
    loop {
        match decide(state) {
            Decision::Stop => return Ok(()),
            Decision::Combine(responder) => return combine(state, responder),
            Decision::Pass(answer) => {
                remaining = remaining.checked_sub(1).ok_or("Priority did not settle")?;
                pass(state, answer)?;
            }
        }
    }
}

/// The instruction that opened this window. A consumed hold is distinct
/// from a standing "always" stop, including after a reconnect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opening {
    Held,
    Policy(Mode),
}

/// Ability points into the freshly authorized seat menu. Never persist
/// the index (or the corresponding signed action key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pause {
    Held,
    Always,
    Able,
    Board,
    Ability(usize),
}

/// Only a real paid window carries an explanation. A preview question can
/// make priority visible without itself constituting a reason to pause.
pub fn pause(g: &Game, menu: &[Action], opening: Opening) -> Option<Pause> {
    let window = g.paid_window()?;
    if g.is_finished()
        || menu.is_empty()
        || g.prevention.is_some()
        || crate::run::combined_movement(g)
        || (g.run.is_none() && g.start_question().is_none())
    {
        return None;
    }
    match opening {
        Opening::Held => Some(Pause::Held),
        Opening::Policy(Mode::Always) => Some(Pause::Always),
        Opening::Policy(Mode::Able) => menu
            .iter()
            .any(|action| *action != Action::Continue && !g.early_answer(action))
            .then_some(Pause::Able),
        Opening::Policy(Mode::Pass) => None,
        Opening::Policy(Mode::Smart) => smart_reason(g, g.side, window, menu),
    }
}

fn hidden_root(cards: &[Piece]) -> bool {
    cards.iter().any(|p| !p.rezzed && !p.faceup)
}

// A possible transfer only needs public counters and two distinct slots.
// Pool membership, rather than deck legality or the contents of either
// hidden slot, is what the after-discard timing rule tests.
fn after_discard_bluff(g: &Game) -> bool {
    let possible = |minimum: i16| {
        g.servers.iter().any(|s| {
            s.root.len() >= 2
                && !s
                    .root
                    .iter()
                    .any(|p| p.rezzed && p.id.card().has_subtype("region"))
                && s.root.iter().any(|p| {
                    !p.faceup
                        && !p.rezzed
                        && p.advancement >= minimum
                        && s.root.iter().any(|q| {
                            p.uid != q.uid
                                && ((!q.rezzed && !q.faceup)
                                    || q.id.card().kind == crate::Kind::Agenda
                                    || definition(q.id).is_some_and(|d| d.advanceable))
                        })
                })
        })
    };
    trace7_cards::after_discard_defenses()
        .iter()
        .any(|&(print, minimum)| {
            possible(minimum) && g.pool_scope().is_ok_and(|pool| pool.has(print))
        })
}

fn could_fund_rez(g: &Game, id: trace7_catalog::PrintId) -> bool {
    g.corp.credits >= id.card().cost.unwrap_or(0)
        || g.corp_sources().any(|p| {
            definition(p.id).is_some_and(|d| {
                (p.credits > 0 && (d.hosted_credits.is_some() || d.recurring_credits().is_some()))
                    || d.modifiers.iter().any(|m| {
                        matches!(
                            m,
                            trace7_cards::Modifier::IceRezDiscountHere(_)
                                | trace7_cards::Modifier::RezDiscountAfterAgenda(_)
                                | trace7_cards::Modifier::IceRezDiscountPerAgendaCounter(_)
                        )
                    })
            })
        })
}

// Apply one card-owned timing condition to both a known rez and a
// possible hidden defense. Only the known rez may inspect its real slot.
fn useful_at_ice(
    g: &Game,
    ice: &Piece,
    useful: fn(&trace7_cards::eligibility::Approach<'_>) -> bool,
) -> bool {
    useful(&trace7_cards::eligibility::Approach {
        rezzed: ice.rezzed,
        innermost: g.run.as_ref().is_some_and(|run| run.position == 1),
        advanced: ice.advancement > 0,
        has_subtype: &|kind| g.ice_has_type(ice, kind),
        strength_matters: &|| g.strength_matters(ice),
        runner: g,
    })
}

/// Check public slots, never the hidden print or the actual deck. A legal
/// defense and a bluff must result in the same opportunity to respond.
fn possible_encounter_rez(g: &Game, ice: &Piece) -> bool {
    use trace7_cards::eligibility::EncounterRez;
    let Some(run) = &g.run else { return false };
    let root = g.server(&run.server).is_some_and(|s| hidden_root(&s.root));
    let remote = g
        .servers
        .iter()
        .any(|s| !crate::run::central(&s.id) && hidden_root(&s.root));
    let protecting = g
        .servers
        .iter()
        .any(|s| s.ice.iter().any(|p| p.uid == ice.uid) && hidden_root(&s.ice));
    if !root && !remote && !protecting {
        return false;
    }
    let Ok(pool) = g.pool_scope() else {
        return false;
    };
    trace7_cards::encounter_defenses()
        .iter()
        .any(|&(id, defense)| {
            let (slot, useful) = match defense {
                EncounterRez::Root(check) => (root, check),
                EncounterRez::Remote(check) => (remote, check),
                EncounterRez::Ice(check) => (protecting, check),
            };
            slot && pool.defense(id, g.corp.identity.id)
                && could_fund_rez(g, id)
                && useful_at_ice(g, ice, useful)
        })
}

pub(crate) fn purge_bluff(g: &Game, window: PaidWindow) -> bool {
    if !matches!(window, PaidWindow::Response | PaidWindow::Start) || !g.purge_before(window) {
        return false;
    }
    let slots = g
        .servers
        .iter()
        .flat_map(|s| &s.root)
        .filter(|p| !p.faceup && !p.rezzed)
        .take(2)
        .count();
    slots != 0
        && g.pool_scope().is_ok_and(|pool| {
            trace7_cards::purge_defenses().iter().any(|&print| {
                pool.defense(print, g.corp.identity.id)
                    && (slots == 2
                        || could_fund_rez(g, print)
                        || g.corp_sources()
                            .any(|p| definition(p.id).is_some_and(|d| d.timing.funds_rez)))
            })
        })
}

fn board_stop(g: &Game, side: Side, window: PaidWindow) -> bool {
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
    // Once the responder has an actual paid window, the active Corp
    // keeps first priority for an unrezzed installation. Whether that
    // slot can be rezzed must not give away a facedown agenda.
    if side == Side::Corp
        && g.active == side
        && g.side == side
        && window == PaidWindow::Response
        && !g.passed
        && g.servers
            .iter()
            .flat_map(|s| &s.root)
            .any(|p| !p.faceup && !p.rezzed)
    {
        return true;
    }
    // A hidden off-server purge warrants a bluff only before a visible
    // cash-out or start trigger. A live purge may still be useful on a run.
    if side == Side::Corp && purge_bluff(g, window) {
        return true;
    }
    // A swap may be impossible given the actual types in HQ. Offer the
    // same timing stop regardless, so the opponent cannot infer them.
    if side == Side::Corp
        && g.corp_agenda_text().any(|p| {
            definition(g.ability_print(p))
                .and_then(|d| d.timing.smart_bluff)
                .is_some_and(|bluff| bluff(&window_facts(g, p, window)))
        })
    {
        return true;
    }
    match (side, window) {
        (Side::Corp, PaidWindow::End) if g.active == Side::Runner => {
            after_discard_bluff(g)
                || g.servers.iter().flat_map(|s| &s.root).any(|p| {
                    p.rezzed
                        && definition(p.id)
                            .and_then(|d| d.timing.smart_bluff)
                            .is_some_and(|bluff| {
                                !g.suppressed(p.uid) && bluff(&window_facts(g, p, window))
                            })
                })
        }
        (Side::Corp, PaidWindow::Start) => {
            g.active == Side::Corp && g.servers.iter().any(|site| hidden_root(&site.root))
        }
        (Side::Corp, PaidWindow::Initiation | PaidWindow::Inward) => {
            g.run.as_ref().is_some_and(|r| {
                !crate::run::central(&r.server)
                    && g.server(&r.server).is_some_and(|site| {
                        hidden_root(&site.root)
                            && r.position
                                .checked_sub(1)
                                .and_then(|i| site.ice.get(i))
                                .is_some_and(|ice| ice.rezzed)
                    })
                    && g.pool_scope().is_ok_and(|pool| {
                        trace7_cards::before_approach_defenses()
                            .iter()
                            .any(|&print| pool.defense(print, g.corp.identity.id))
                    })
            })
        }
        (Side::Corp, PaidWindow::ApproachIce) => g
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| g.piece(uid))
            .is_some_and(|p| !p.rezzed || possible_encounter_rez(g, p)),
        (Side::Corp, PaidWindow::ApproachServer) => g.run.as_ref().is_some_and(|r| {
            g.servers
                .iter()
                .any(|site| hidden_root(&site.root) && crate::run::root_at_risk(g, r, &site.id))
                || (g.servers.iter().any(|s| hidden_root(&s.root))
                    && crate::run::may_steal(g, r, true)
                    && g.pool_scope().is_ok_and(|pool| {
                        trace7_cards::before_steal_defenses()
                            .iter()
                            .any(|&print| pool.defense(print, g.corp.identity.id))
                    }))
        }),
        (Side::Runner, PaidWindow::EncounterIce) => g.run.as_ref().is_some_and(|r| {
            r.phase == RunWindow::EncounterIce && r.subs.iter().any(|s| !s.broken && !s.fired)
        }),
        _ => false,
    }
}

/// Only the acting player sees legal targets. Timing gets public counts
/// and the threatened server, including when the legal menu is empty.
fn window_facts<'a>(g: &'a Game, p: &Piece, paid: PaidWindow) -> Window<'a> {
    let site = g.run.as_ref().and_then(|r| g.server(&r.server));
    let approach_cards = site
        .into_iter()
        .flat_map(|s| crate::run::approach_offers(g, s))
        .map(|(_, offer)| offer.hq_cost())
        .max()
        .unwrap_or(0);
    let rez_draw = trace7_cards::economy::rez_draws(p.id);
    Window {
        source: p.id,
        paid,
        active: g.active,
        installed_this_turn: p.installed == g.serial,
        face: p.face,
        power: p.power,
        mode: None,
        runner: g,
        stack: g.runner.deck.len(),
        grip: g.runner.hand.len(),
        held: g.stored_cards(p.uid).count(),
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
        may_steal: paid == PaidWindow::ApproachServer
            && g.run
                .as_ref()
                .is_some_and(|r| crate::run::may_steal(g, r, false)),
        first_agenda: !g.stolen_this_turn && !g.scored_this_turn,
        forced_encounter: g.run.as_ref().is_some_and(|r| r.forced_encounter()),
        advancement: p.advancement,
        corp_credits: g.corp.credits,
        runner_clicks: g.runner.clicks,
        unprotected_root: paid == PaidWindow::Start
            && p.rezzed
            && g.servers
                .iter()
                .any(|s| s.ice.is_empty() && s.root.iter().any(|q| q.uid == p.uid)),
        server: site.map(|s| s.id.as_str()),
        success_blocked: paid == PaidWindow::ApproachServer
            && g.run.as_ref().is_some_and(|r| r.success_blocked(g)),
        at_server: site.is_some_and(|s| s.root.iter().chain(&s.ice).any(|q| p.uid == q.uid)),
        early_advance: paid == PaidWindow::Start
            && g.active == Side::Corp
            && g.servers.iter().flat_map(|s| &s.root).any(|p| {
                p.rezzed && definition(p.id).is_some_and(|d| d.timing.uses_advancement_at_start)
            }),
        root_occupied: site.is_some_and(|s| !s.root.is_empty()),
        used: p.used == Some(g.serial),
        other_hidden_root: paid == PaidWindow::End
            && crate::corp_extra::orders::local_roots(g, p.uid, false)
                .any(|other| !other.rezzed && !other.faceup),
        other_advanceable_root: paid == PaidWindow::End
            && crate::corp_extra::orders::local_roots(g, p.uid, true)
                .next()
                .is_some(),
        approached: crate::corp_extra::selection::approached(g)
            .and_then(|uid| g.piece(uid))
            .filter(|p| p.rezzed)
            .map(|p| p.id),
        can_advance_ice: paid == PaidWindow::ApproachIce
            && g.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| g.piece(uid))
                .is_some_and(|p| {
                    p.rezzed && (g.advanceable(p) || p.advancement == 0 && site.is_some_and(|s| {
                        s.root.iter().chain(&s.ice).any(|source| {
                            source.rezzed && !g.suppressed(source.uid)
                                && definition(source.id).is_some_and(|d| d.modifiers.iter()
                                    .any(|m| matches!(m, trace7_cards::Modifier::AdvancedIceStrengthHere(n) if *n != 0)))
                        })
                    }))
                }),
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
        passed_setup: g.run.as_ref().is_some_and(|r| r.passed_setup),
        advanced_ice_ahead: paid == PaidWindow::ApproachIce
            && g.run
                .as_ref()
                .and_then(|r| r.ice)
                .and_then(|uid| g.piece(uid))
                .is_some_and(|p| p.advancement > 0),
        live_subroutine: paid == PaidWindow::EncounterIce
            && g.run
                .as_ref()
                .is_some_and(|r| r.subs.iter().any(|s| !s.broken && !s.fired)),
        broken_subroutine: paid == PaidWindow::EncounterIce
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
            .is_some_and(|check| check(&window_facts(g, p, PaidWindow::Start)))
}

pub(crate) fn charge_before(g: &Game, p: &Piece) -> bool {
    p.faceup
        && !g.suppressed(p.uid)
        && definition(p.id).and_then(|d| d.timing.charge_at_start) == Some(p.power)
}

impl Game {
    fn install_window<'a>(
        &self,
        window: PaidWindow,
        mut candidates: impl Iterator<Item = &'a crate::Piece> + Clone,
    ) -> bool {
        let vanished = self
            .run
            .as_ref()
            .is_some_and(|r| !r.successful && self.server(&r.server).is_none());
        match self.run.as_ref() {
            None if !matches!(window, PaidWindow::Start | PaidWindow::Response) => return false,
            Some(_)
                if !vanished
                    && !matches!(window, PaidWindow::ApproachIce | PaidWindow::ApproachServer) =>
            {
                return false;
            }
            _ => {}
        }
        if vanished {
            return candidates.next().is_some();
        }
        let setup = candidates
            .clone()
            .any(|p| !p.id.card().has_subtype("icebreaker"));
        if self.run.is_none() || window == PaidWindow::ApproachServer {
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
}

// Strength reductions from separate credits and counters are additive.
// Several copies drawing on the same stealth pool can only spend it once.
fn can_remove(g: &Game, ice: &Piece) -> bool {
    use trace7_cards::eligibility::IceRemoval::*;
    let mut threshold = None;
    let mut reduction = 0i32;
    let mut stealth = 0i32;
    for p in crate::runner::active(g) {
        let Some(d) = definition(p.id) else { continue };
        for &rule in d.timing.ice_removal {
            match rule {
                DerezPerPower => {
                    if g.can_derez(ice.uid) {
                        threshold = threshold.max(Some(p.power));
                    }
                }
                ReducePerVirus => reduction += i32::from(g.viruses(p)),
                ReducePerStealth { subtype, amount } => {
                    if g.ice_has_type(ice, subtype) {
                        stealth = stealth
                            .max(i32::from(amount) * i32::from(crate::pay::stealth(g, p.uid)));
                    }
                }
                ReduceOnce(amount) => {
                    if p.used != Some(g.serial) {
                        reduction += i32::from(amount);
                    }
                }
                Trash {
                    price,
                    threshold: limit,
                } => {
                    if crate::pay::ordinary(g) >= price && !g.runner_trash_blocked(ice) {
                        threshold = threshold.max(Some(limit));
                    }
                }
            }
        }
    }
    threshold.is_some_and(|target| {
        crate::run::strength(g, ice.uid)
            .is_some_and(|value| i32::from(value) <= i32::from(target) + reduction + stealth)
    })
}

impl RunnerTiming for Game {
    fn may_access_during_run(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| crate::run::may_access(self, r))
    }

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
    fn purge_before(&self, window: PaidWindow) -> bool {
        match window {
            PaidWindow::Initiation if self.run.as_ref().is_some_and(|r| r.position > 0) => {
                self.has_purge_effect()
            }
            PaidWindow::ApproachServer => self.has_purge_effect(),
            PaidWindow::Response if self.active == Side::Runner && self.runner.clicks > 0 => {
                self.rig.iter().any(|p| {
                    p.faceup
                        && definition(p.id)
                            .and_then(|d| d.timing.purge_at_response)
                            .is_some_and(|n| self.viruses(p) >= n)
                })
            }
            PaidWindow::Start if self.active == Side::Runner => self.rig.iter().any(|p| {
                if p.faceup
                    && definition(p.id)
                        .and_then(|d| d.timing.purge_rig_at_start)
                        .is_some_and(|min| self.installed_viruses() >= min)
                {
                    return true;
                }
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
        window: PaidWindow,
        source: trace7_catalog::PrintId,
        amount: i16,
    ) -> bool {
        match window {
            PaidWindow::ApproachServer => crate::run::needs_access_credits(self),
            PaidWindow::ApproachIce => self.encounter_effect() && crate::pay::ordinary(self) < 3,
            PaidWindow::Response => self.emergency_credit_shortfall().is_some_and(|gap| {
                let copies = self
                    .rig
                    .iter()
                    .filter(|p| p.id == source && p.faceup && !self.suppressed(p.uid))
                    .count();
                usize::try_from(amount)
                    .is_ok_and(|each| usize::from(gap) <= copies.saturating_mul(each))
            }),
            _ => false,
        }
    }
    fn demands_clicks(&self, window: PaidWindow) -> bool {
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
                    && self.printed_ability_lock(p).is_none())
        };
        match window {
            PaidWindow::ApproachIce => run.ice.and_then(|uid| self.piece(uid)).is_some_and(demands),
            PaidWindow::ApproachServer => self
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

    fn other_stack_read(&self, window: PaidWindow, except: Option<u32>) -> bool {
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

    fn installed_viruses(&self) -> i16 {
        crate::runner::virus::installed_count(self)
    }
    fn grip_at_limit(&self) -> bool {
        self.runner.hand.len() >= crate::runner::hand_size(self)
    }

    fn grip_install_window(&self, window: PaidWindow) -> bool {
        !self.runner.hand.is_empty()
            && self.run.as_ref().is_some_and(|r| {
                matches!(window, PaidWindow::ApproachIce | PaidWindow::ApproachServer)
                    || (!r.successful && self.server(&r.server).is_none())
            })
    }

    fn hidden_install_window(&self, window: PaidWindow) -> bool {
        match self.run.as_ref() {
            None => matches!(window, PaidWindow::Start | PaidWindow::Response),
            Some(r) => {
                (!r.successful && self.server(&r.server).is_none())
                    || window == PaidWindow::ApproachServer
                    || (window == PaidWindow::ApproachIce
                        && r.ice.and_then(|u| self.piece(u)).is_some_and(|p| p.rezzed))
            }
        }
    }

    fn heap_install_window(&self, window: PaidWindow, new_install_at_end: bool) -> bool {
        // Only inspect public targets. The trade itself can put a program
        // into the heap, so it belongs in the pool while the cost applies.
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
        if new_install_at_end {
            // Even a breaker can be worth recovering before the waiver
            // expires. Otherwise look for setup, just as at turn start.
            return !self.heap_locked()
                && candidates
                    .any(|p| self.trashed_program() || !p.id.card().has_subtype("icebreaker"));
        }
        self.install_window(window, candidates)
    }

    fn facedown_in_archives(&self) -> bool {
        self.corp.discard.iter().any(|p| !p.faceup)
    }
    fn faces_net_damage(&self) -> bool {
        use trace7_cards::ice::{Risk, Subroutine};
        let Some(ice) = self
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
        else {
            return false;
        };
        ice.rezzed
            && crate::run::live_subroutines(self, ice).any(|row| match row.instruction {
                Subroutine::Damage(hit) => {
                    hit.kind == trace7_cards::behavior::Damage::Net && self.ice_hit_applies(hit)
                }
                Subroutine::OnFire(Risk::DamageAndTagsPerTag) => self.effective_tags() > 0,
                _ => false,
            })
    }
    fn can_spend_outside_pool(&self) -> bool {
        crate::pay::ordinary(self) > self.runner.credits
            || self.rig.iter().any(|p| {
                p.faceup
                    && definition(p.id).is_some_and(|d| {
                        d.breaker.is_some()
                            || !d.abilities.is_empty()
                            || d.triggers.iter().any(|t| t.on == crate::Event::Encountered)
                    })
                    && crate::pay::ability(self, p.uid) > self.runner.credits
            })
    }
    fn can_affect_ice(&self) -> bool {
        let Some(r) = &self.run else { return false };
        let Some(ice) = r.ice.and_then(|u| self.piece(u)) else {
            return false;
        };
        r.subs.iter().any(|s| !s.broken && !s.fired) || can_remove(self, ice)
    }

    fn unrezzed_program_search(&self, uid: Uid, base: i16) -> bool {
        if !self
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
            .is_some_and(|ice| !ice.rezzed)
        {
            return false;
        }
        let Some(p) = self.piece(uid) else {
            return false;
        };
        let Some(activation) =
            definition(p.id).and_then(crate::cards::Definition::program_search_fee)
        else {
            return false;
        };
        // Quote a possible install, not the contents of the hidden stack.
        let install = crate::pay::install(self, p.id);
        let reserved = crate::pay::shared_install_cost(self, uid, p.id, activation);
        let adjustment = crate::runner::printed_cost(self, p.id) - p.id.card().cost.unwrap_or(0);
        install - reserved >= (base + adjustment).max(0)
    }

    fn approach_funding(&self, uid: Uid) -> bool {
        let Some(r) = self.run.as_ref() else {
            return false;
        };
        if !self
            .piece(uid)
            .is_some_and(|p| p.credits > 0 || definition(p.id).is_some_and(|d| d.timing.funds_rez))
        {
            return false;
        }
        self.servers.iter().any(|s|{
            s.root.iter().any(|p|p.uid==uid) && crate::run::root_at_risk(self,r,&s.id)
            || crate::run::approach_target(self,r,&s.id) && crate::run::approach_offers(self,s).any(|(_,offer)|
                matches!(offer,trace7_cards::ApproachOffer::Corp{credits,..} if credits>self.corp.credits))
        })
    }
    fn revealed_run_threat(&self) -> bool {
        if !self.passed || self.active != self.side {
            return false;
        }
        let Some(run) = self.run.as_ref() else {
            return false;
        };
        self.servers.iter().any(|site| {
            let approach = crate::run::approach_target(self, run, &site.id);
            let accessed = crate::run::root_at_risk(self, run, &site.id);
            site.root.iter().any(|p| {
                p.rezzed
                    && !self.suppressed(p.uid)
                    && (approach
                        && (self.matches_trigger(p, Event::ApproachServer)
                            || crate::definition(p.id)
                                .is_some_and(|d| d.approach_offer().is_some()))
                        || accessed
                            && (self.matches_trigger(p, Event::AccessedInstalled)
                                || self.matches_trigger(p, Event::Accessed)))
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

pub(crate) fn smart_rez(g: &Game, uid: Uid, window: PaidWindow) -> bool {
    use trace7_cards::eligibility::EncounterRez;
    let Some(source) = g.piece(uid).filter(|_| !g.suppressed(uid)) else {
        return false;
    };
    let Some(timing) = definition(source.id).map(|d| d.timing) else {
        return false;
    };
    if window == PaidWindow::ApproachIce
        && let Some(defense) = timing.encounter_rez
        && let Some(run) = &g.run
        && let Some(ice) = run.ice.and_then(|uid| g.piece(uid))
    {
        let useful = match defense {
            EncounterRez::Root(check)
                if g.server(&run.server)
                    .is_some_and(|s| s.root.iter().any(|p| p.uid == uid)) =>
            {
                Some(check)
            }
            EncounterRez::Remote(check) => Some(check),
            _ => None,
        };
        if useful.is_some_and(|check| useful_at_ice(g, ice, check)) {
            return true;
        }
    }
    timing
        .smart_rez
        .is_some_and(|check| check(&window_facts(g, source, window)))
}

pub(crate) fn smart_ability(g: &Game, uid: Uid, index: usize, window: PaidWindow) -> bool {
    let Some(p) = g.piece(uid) else { return false };
    let Some(def) = definition(g.ability_print(p)).filter(|_| !g.suppressed(uid)) else {
        return false;
    };
    let ability = def.ability(index);
    smart_activation(g, p, def, ability, window)
}

fn smart_activation(
    g: &Game,
    p: &Piece,
    def: &trace7_cards::Definition,
    ability: Option<&trace7_cards::Ability>,
    window: PaidWindow,
) -> bool {
    if ability
        .and_then(|a| a.useful_when)
        .is_some_and(|target| !corp::useful_target(g, p, target))
    {
        return false;
    }
    use trace7_cards::ability::Requirement;
    if let Some(a) = ability
        && matches!(a.requirement, Some(Requirement::InstallHeld { .. }))
    {
        let activation = if let trace7_cards::Cost::Pay(n) = a.cost {
            n
        } else {
            0
        };
        let choices = crate::runner::holding::install_offers(g, p, activation);
        return g.install_window(window, choices.map(|(p, _)| p));
    }
    if let Some(discount) = ability.and_then(|a| a.release_discount()) {
        return crate::runner::holding::can_release(g, p.uid, discount);
    }
    // A pump is available whenever another reason opens the window.
    // Deciding whether to pause must never inspect private grip identities.
    let pump = ability.is_some_and(|a| a.pump.is_some());
    if !pump && window == PaidWindow::Response && p.id.card().side == g.active {
        return true;
    }
    let Some(check) = def.timing.smart_stop else {
        return !pump;
    };
    let mut facts = window_facts(g, p, window);
    facts.mode = ability.and_then(|a| a.mode?.id);
    check(&facts)
}

/// The same public stop governs fresh priority and the coverage of a
/// previous pass. Use the printed timing with the activating recipient.
pub(crate) fn smart_interaction(g: &Game, choice: Choice, window: PaidWindow) -> bool {
    match choice {
        // A pass in a recorded line is an explicit command. Dropping
        // its window would consume it at the next actual decision.
        Choice::Granted { .. }
            if g.grant_playback() == crate::puzzle::GrantPlayback::LegacyRecording =>
        {
            true
        }
        Choice::Pump { uid, .. }
        | Choice::Granted {
            from: uid,
            grant: Grant::Boost { .. },
            ..
        } => {
            g.piece(uid)
                .and_then(|p| definition(p.id))
                .is_some_and(|d| !d.timing.ice_removal.is_empty())
                && g.can_affect_ice()
        }
        Choice::Granted {
            uid,
            from,
            grant: Grant::Ability(index),
        } => {
            let ability = crate::run::granted::ability(g, uid, from, index);
            let print = g.piece(from).and_then(|p| definition(p.id));
            match (g.piece(uid), print, ability) {
                (Some(p), Some(def), Some(a)) => smart_activation(g, p, def, Some(a), window),
                _ => true,
            }
        }
        _ => true,
    }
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
    let Some(window) = g.paid_window() else {
        return;
    };
    let responses = |p: &Piece| {
        let on_pass = definition(p.id)?.timing.on_pass?;
        on_pass(&window_facts(g, p, window))
    };
    // Multiple independent pass policies can be active at the same time.
    let mut tag = false;
    let mut setup = false;
    if g.side == Side::Runner {
        for response in crate::runner::active(g).filter_map(responses) {
            match response {
                Pass::UntilNextTag => tag = true,
                Pass::FirstSetup => setup = true,
            }
        }
    } else {
        tag = g
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && !g.suppressed(p.uid))
            .filter_map(responses)
            .any(|response| matches!(response, Pass::UntilNextTag));
    }
    if let Some(r) = g.run.as_mut() {
        if g.side == Side::Runner {
            r.passed_setup |= setup;
            r.passed_removal |= tag;
        } else {
            r.passed_tag |= tag;
        }
    }
}

/// Can be asked about the *opponent's* menu before combining a paid
/// window and the active player's click actions. Do not use g.side for it.
pub fn smart_stop(g: &Game, side: Side, window: PaidWindow, actions: &[Action]) -> bool {
    smart_reason(g, side, window, actions).is_some()
        // A decline alone does not create a paid stop. If another
        // public opportunity already stops priority, it stays available.
        || (side == g.side && actions.iter().any(|a| {
            !matches!(a, Action::Answer(false))
                && g.early_answer(a)
                && g.automation().useful_offer(a)
        }))
        // The active player may respond to a changed public question even
        // when no other effect would warrant a fresh paid window.
        || (side == g.side && side == g.active && window == PaidWindow::End
            && g.start_interrupted && g.start_question().is_some()
            && actions.iter().any(|a| *a != Action::Continue && !g.early_answer(a)))
}

fn smart_reason(g: &Game, side: Side, window: PaidWindow, actions: &[Action]) -> Option<Pause> {
    if side == Side::Corp
        && side != g.active
        && window == PaidWindow::Response
        && g.covered_corp_response(actions)
    {
        return None;
    }
    if side == Side::Runner
        && side != g.active
        && !board_stop(g, side, window)
        && (window == PaidWindow::Response && g.covered_response(actions)
            || window == PaidWindow::Start && g.covered_start(actions))
    {
        return None;
    }
    let prior = if side == Side::Corp && window == PaidWindow::ApproachIce {
        g.run.as_ref().and_then(|r| {
            r.approach_pass
                .as_ref()
                .filter(|p| r.ice == Some(p.ice) && g.piece(p.ice).is_some_and(|ice| ice.rezzed))
        })
    } else {
        None
    };
    let displaced = g.run.as_ref().is_some_and(|r| r.displaced());
    if !displaced && prior.is_none() && board_stop(g, side, window) {
        return Some(Pause::Board);
    }
    let window = if displaced {
        PaidWindow::Movement
    } else {
        window
    };
    actions
        .iter()
        .position(|a| match a {
            _ if prior.is_some_and(|p| p.matches(a)) => false,
            Action::Continue => false,
            _ if side == g.side && g.early_answer(a) => false,
            Action::Encounter(c) => smart_interaction(g, *c, window),
            Action::Ability { uid, index } => smart_ability(g, *uid, *index, window),
            _ if window == PaidWindow::Response && side == g.active => true,
            Action::Rez { uid, .. } => smart_rez(g, *uid, window),
            _ => true,
        })
        .or_else(|| {
            if side == Side::Corp {
                corp::lethal_counters(g, actions, prior.map(Box::as_ref))
            } else {
                None
            }
        })
        .map(Pause::Ability)
}

/// A hidden rez can change whether priority is offered. Both a stop and a
/// skip convey information. Decide from public opportunities, never by
/// checking which face-down print the opponent actually has.
fn private_timing(g: &Game, side: Side, mode: Mode, window: PaidWindow) -> bool {
    let hidden = || g.servers.iter().any(|s| hidden_root(&s.root));
    let run = g.run.as_ref();
    let ice = run.and_then(|r| r.ice).and_then(|uid| g.piece(uid));
    if mode == Mode::Able {
        let bluff = |p: &Piece| {
            definition(g.ability_print(p))
                .and_then(|d| d.timing.smart_bluff)
                .is_some_and(|test| test(&window_facts(g, p, window)))
        };
        let public_bluff = match side {
            Side::Corp => g.corp_sources().any(bluff),
            Side::Runner => crate::runner::active(g).any(bluff),
        };
        return public_bluff
            || (side == Side::Corp
                && !matches!(window, PaidWindow::Movement | PaidWindow::EncounterIce)
                && (hidden() || ice.is_some_and(|p| !p.rezzed)));
    }
    if mode == Mode::Pass || side != Side::Corp {
        return false;
    }
    let target = || {
        run.and_then(|r| g.server(&r.server))
            .is_some_and(|s| hidden_root(&s.root))
    };
    match window {
        PaidWindow::Initiation | PaidWindow::Inward => {
            run.is_some_and(|r| r.position > 0)
                && (target()
                    || (window == PaidWindow::Initiation && hidden() && g.has_purge_effect()))
        }
        PaidWindow::ApproachIce => ice.is_some_and(|p| p.rezzed) && target(),
        PaidWindow::ApproachServer => {
            hidden()
                && (g.runner.tags > 0
                    || g.has_purge_effect()
                    || run.is_some_and(|r| crate::run::may_access(g, r)))
        }
        PaidWindow::End => (g.stolen_this_turn || g.scored_this_turn) && hidden(),
        PaidWindow::Response => {
            g.active == Side::Runner
                && g.runner.clicks == 0
                && g.runner.hand.len() >= crate::runner::hand_size(g)
                && g.servers
                    .iter()
                    .any(|s| !crate::run::central(&s.id) && hidden_root(&s.root))
        }
        _ => false,
    }
}

/// A manual bluff must have the same undo policy as a natural hidden stop.
/// A stop already warranted by public information, such as approaching
/// unrezzed ice, is safe regardless of which defense is actually present.
pub fn discloses(g: &Game, actor: Side, menu: &[Action], mode: Mode, decision: Decision) -> bool {
    let Some(window) = g.paid_window() else {
        return g.hidden_selection(actor, menu);
    };
    if mode == Mode::Smart && matches!(decision, Decision::Pass(_)) && g.kept_start() {
        return true;
    }
    if matches!(decision, Decision::Combine(_)) {
        return !g.passed && actor == g.side && private_timing(g, actor.other(), mode, window);
    }
    if g.side == actor {
        return false;
    }
    let private = private_timing(g, g.side, mode, window);
    if decision != Decision::Stop || mode == Mode::Able {
        return private;
    }
    let visible = |a: &Action| match *a {
        Action::Rez { uid, .. } | Action::Ability { uid, .. } => !g
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .any(|p| p.uid == uid && !p.rezzed && !p.faceup),
        _ => true,
    };
    if !(mode == Mode::Always && private) && menu.iter().all(visible) {
        return false;
    }
    let public: Vec<_> = menu.iter().filter(|a| visible(a)).cloned().collect();
    !smart_stop(g, g.side, window, &public)
}

/// Only the revealed discard itself may be passed automatically. A root
/// card on Archives, an agenda, or any alternative action still needs input.
pub fn policy(g: &Game, menu: &[Action], mode: Mode, both_smart: bool) -> Decision {
    policy_with_responder(
        g,
        menu,
        mode,
        if both_smart {
            Mode::Smart
        } else {
            Mode::Always
        },
    )
}

/// A stop on the other seat cannot block an already returned pass. An
/// automatic pass still permits a response until the active player acts.
pub fn policy_with_responder(g: &Game, menu: &[Action], mode: Mode, responder: Mode) -> Decision {
    if g.is_finished() {
        return Decision::Stop;
    }
    let Some(window) = g.paid_window() else {
        return if mode == Mode::Smart && g.public_discard(menu) {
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
    if window == PaidWindow::Response
        && g.side == g.active
        && mode == Mode::Smart
        && g.can_combine_with(responder)
    {
        return Decision::Combine(responder);
    }
    // The combined pass also commits the Runner's movement. Losing the
    // option to jack out does not automatically commit that decision.
    if mode == Mode::Smart && crate::run::combined_movement(g) {
        return Decision::Stop;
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
    use crate::{
        Phase,
        test_support::{install, table},
    };

    #[test]
    fn smart_keeps_the_after_discard_bluff_without_identifying_the_hidden_cards() {
        let mut g = table();
        g.phase = Phase::End;
        g.side = Side::Corp;
        let source = install(&mut g, "urtica_cipher");
        let target = install(&mut g, "manegarm_skunkworks");
        let mut remote = crate::Server::new("remote1".into());
        remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
        for p in &mut remote.root {
            p.rezzed = false;
            p.faceup = false;
        }
        g.servers.push(remote);
        g.piece_mut(source).unwrap().advancement = 1;
        assert!(!board_stop(&g, Side::Corp, PaidWindow::End));
        g.piece_mut(source).unwrap().advancement = 2;
        assert_eq!(policy(&g, &g.actions(), Mode::Smart, true), Decision::Stop);
        g.piece_mut(source).unwrap().id = crate::id("vladisibirsk_city_grid").unwrap();
        assert!(board_stop(&g, Side::Corp, PaidWindow::End));
        g.piece_mut(target).unwrap().rezzed = true;
        assert!(!board_stop(&g, Side::Corp, PaidWindow::End));
    }

    #[test]
    fn paid_menu_keeps_a_score_before_the_next_servers_rez() {
        let mut g = table();
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Response;
        g.corp.credits = 8;
        let [agenda, asset] = [
            ("remote1", "superconducting_hub"),
            ("remote2", "regolith_mining_license"),
        ]
        .map(|(site, print)| {
            let uid = install(&mut g, print);
            g.piece_mut(uid).unwrap().rezzed = false;
            let mut remote = crate::Server::new(site.into());
            remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
            g.servers.push(remote);
            uid
        });
        g.piece_mut(agenda).unwrap().advancement = 3;
        assert!(matches!(g.actions().as_slice(), [
            Action::Score(scored), Action::Rez { uid, .. }, ..
        ] if *scored == agenda && *uid == asset));
    }

    #[test]
    fn approached_ice_and_root_rezzes_precede_paid_abilities() {
        let mut g = table();
        g.corp.credits = 8;
        let ice = install(&mut g, "komainu");
        let caprice = install(&mut g, "caprice_nisei");
        for p in [ice, caprice] {
            g.piece_mut(p).unwrap().rezzed = false;
        }
        let jackson = install(&mut g, "jackson_howard");
        let mut remote = crate::Server::new("remote1".into());
        remote
            .root
            .push(g.server_mut("hq").unwrap().root.pop().unwrap());
        g.servers.push(remote);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.paid_window() == Some(PaidWindow::ApproachIce) && g.side == Side::Corp {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert!(matches!(g.actions().as_slice(), [
            Action::Rez { uid: first, cost: 5 },
            Action::Rez { uid: second, cost: 2 },
            Action::Ability { uid, .. },
            Action::Continue,
        ] if *first == ice && *second == caprice && *uid == jackson));
    }

    #[test]
    fn encounter_stops_count_each_stealth_pool_only_once_and_only_for_useful_removal() {
        let mut g = table();
        let ice = install(&mut g, "hadrians_wall");
        install(&mut g, "blackguard"); // Five installed programs need additional MU.
        let weakener = install(&mut g, "leech");
        let corsair = install(&mut g, "corsair");
        install(&mut g, "corsair");
        let stealth = install(&mut g, "mantle");
        g.piece_mut(stealth).unwrap().credits = 1;
        let type_change = install(&mut g, "pelangi");
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.paid_window() == Some(PaidWindow::EncounterIce) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.paid_window(), Some(PaidWindow::EncounterIce));
        let pump = [Action::Encounter(Choice::Pump {
            uid: corsair,
            amount: -3,
            cost: 1,
        })];
        assert!(smart_stop(
            &g,
            Side::Runner,
            PaidWindow::EncounterIce,
            &pump
        ));
        assert!(smart_ability(&g, type_change, 0, PaidWindow::EncounterIce));
        for row in &mut g.run.as_mut().unwrap().subs {
            row.broken = true;
        }
        assert!(!smart_stop(
            &g,
            Side::Runner,
            PaidWindow::EncounterIce,
            &pump
        ));
        let derez = install(&mut g, "baklan_bochkin");
        let strength = crate::run::strength(&g, ice).unwrap();
        g.piece_mut(derez).unwrap().power = strength - 4;
        assert!(!smart_ability(&g, derez, 0, PaidWindow::EncounterIce));
        g.piece_mut(weakener).unwrap().virus = 1;
        assert!(smart_ability(&g, derez, 0, PaidWindow::EncounterIce));
        assert!(smart_stop(
            &g,
            Side::Runner,
            PaidWindow::EncounterIce,
            &pump
        ));
        assert!(!smart_ability(&g, type_change, 0, PaidWindow::EncounterIce));
        g.piece_mut(stealth).unwrap().credits = 0;
        assert!(!smart_ability(&g, weakener, 0, PaidWindow::EncounterIce));
    }

    #[test]
    fn exhausted_reduction_still_allows_an_affordable_trash() {
        let mut g = table();
        install(&mut g, "palisade");
        let crew = install(&mut g, "arruaceiras_crew");
        let virus = install(&mut g, "leech");
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.paid_window() == Some(PaidWindow::EncounterIce) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.paid_window(), Some(PaidWindow::EncounterIce));
        for row in &mut g.run.as_mut().unwrap().subs {
            row.broken = true;
        }
        g.runner.credits = 1;
        assert!(!g.can_affect_ice());
        g.runner.credits = 2;
        assert!(g.can_affect_ice());
        g.piece_mut(crew).unwrap().used = Some(g.serial);
        assert!(!g.can_affect_ice());
        g.piece_mut(virus).unwrap().virus = 2;
        assert!(g.can_affect_ice());
    }

    #[test]
    fn first_affordable_hidden_setup_is_remembered_separately_from_rez() {
        let mut g = table();
        let search = install(&mut g, "self_modifying_code");
        let ice = install(&mut g, "palisade");
        g.piece_mut(ice).unwrap().rezzed = false;
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.paid_window() == Some(PaidWindow::ApproachIce) && g.side == Side::Runner {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.paid_window(), Some(PaidWindow::ApproachIce));
        g.runner.credits = 2;
        assert!(!smart_ability(&g, search, 0, PaidWindow::ApproachIce));
        record_pass(&mut g);
        g.runner.credits = 3;
        assert!(smart_ability(&g, search, 0, PaidWindow::ApproachIce));
        g.runner.deck[0].id = crate::id("saci").unwrap();
        assert!(smart_ability(&g, search, 0, PaidWindow::ApproachIce));
        record_pass(&mut g);
        let mut g = crate::test_support::restore(&g);
        assert!(!smart_ability(&g, search, 0, PaidWindow::ApproachIce));
        g.piece_mut(ice).unwrap().rezzed = true;
        assert!(smart_ability(&g, search, 0, PaidWindow::ApproachIce));
    }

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
        assert!(smart_ability(&g, program, 0, PaidWindow::Response));
        g.active = Side::Corp;
        assert!(!smart_ability(&g, program, 0, PaidWindow::Response));
        assert!(!smart_stop(&g, Side::Runner, PaidWindow::Start, &actions));
        g.piece_mut(threat).unwrap().advancement = 1;
        g.piece_mut(threat).unwrap().rezzed = false;
        assert!(!smart_stop(&g, Side::Runner, PaidWindow::Start, &actions));
        g.piece_mut(threat).unwrap().rezzed = true;
        assert!(smart_ability(&g, room, 0, PaidWindow::Start));
        assert!(!smart_ability(&g, room, 1, PaidWindow::Start));
        assert_eq!(policy(&g, &actions, Mode::Smart, false), Decision::Stop);
        g.runner.deck.clear();
        assert!(!smart_stop(&g, Side::Runner, PaidWindow::Start, &actions));
        assert!(smart_ability(&g, room, 1, PaidWindow::ApproachServer));
        assert!(!smart_ability(&g, room, 0, PaidWindow::ApproachServer));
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
                if g.paid_window() == Some(PaidWindow::ApproachServer) && g.side == Side::Runner {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            assert_eq!(g.paid_window(), Some(PaidWindow::ApproachServer));
            assert!(g.actions().contains(&Action::Ability {
                uid: drive,
                index: 0
            }));
            assert_eq!(
                smart_ability(&g, drive, 0, PaidWindow::ApproachServer),
                event
            );
            if !event {
                install(&mut g, "dreamnet");
                assert!(smart_ability(&g, drive, 0, PaidWindow::ApproachServer));
                g.successful.push("archives".into());
                assert!(!smart_ability(&g, drive, 0, PaidWindow::ApproachServer));
            }
        }
    }

    #[test]
    fn smart_budget_charges_passes_but_never_the_decision_they_reach() {
        use crate::DecisionPoint;
        use Side::{Corp, Runner};

        let mut g = table();
        g.side = Corp;
        g.active = Corp;
        g.phase = Phase::Mulligan;
        let opening = g.corp.hand.len();
        for _ in 0..2 {
            g.apply(Action::Keep).unwrap();
        }

        // The second pass causes the mandatory draw. Refuse it before
        // advancing the board if the first pass spent our whole budget.
        let mut short = g.clone();
        let result = settle(
            &mut short,
            1,
            |g| {
                let mut menu = g.actions();
                policy(g, &menu, Mode::Smart, true).map_pass(|i| menu.swap_remove(i))
            },
            |g, action| g.follow_up_automatic(action).map(drop),
            Game::combine_with,
        );
        assert!(result.is_err());
        assert_eq!((short.phase, short.side), (Phase::Start, Runner));
        assert_eq!(short.corp.hand.len(), opening);

        // Two passes, only the last pass, or just the combined offer.
        // None of these paths may require another budget unit to inspect it.
        for (limit, expected) in [(2, [1, 1]), (1, [0, 1]), (0, [0, 0])] {
            let (point, passes) = DecisionPoint::new(g.clone())
                .settle_smart_with_limit(limit)
                .unwrap();
            assert_eq!(passes, expected);
            assert!(point.game().combined());
            assert_eq!(point.game().side, Corp);
            assert_eq!(point.game().corp.hand.len(), opening + 1);
            assert_eq!(point.game().corp.clicks, 3);
            assert!(point.menu().contains(&Action::Credit));
            if limit != 0 {
                g.apply(Action::Continue).unwrap();
            }
        }
    }

    #[test]
    fn smart_last_pass_reaches_an_uncombined_click_and_stays_there_at_zero() {
        let mut g = table();
        g.apply(Action::Credit).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Corp));
        let point = crate::DecisionPoint::new(g);
        assert!(point.clone().settle_smart_with_limit(0).is_err());
        let (point, passes) = point.settle_smart_with_limit(1).unwrap();
        assert_eq!(passes, [1, 0]);
        let (point, none) = point.settle_smart_with_limit(0).unwrap();
        assert_eq!(none, [0, 0]);
        assert_eq!(point.game().phase, Phase::Action);
        assert!(!point.game().combined());
        assert_eq!(point.game().side, Side::Runner);
        assert_eq!(point.game().runner.clicks, 3);
        assert_eq!(point.game().runner.credits, 13);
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
            Decision::Combine(Mode::Smart)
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
        for print in ["jackson_howard", "spin_doctor"] {
            let mut g = table();
            g.side = Side::Corp;
            g.active = Side::Corp;
            g.phase = Phase::Start;
            let uid = install(&mut g, print);
            g.corp.discard.push(g.corp.hand.pop().unwrap());
            assert!(matches!(
                policy(&g, &g.actions(), Mode::Smart, false),
                Decision::Pass(_)
            ));
            g.corp.deck.clear();
            assert_eq!(policy(&g, &g.actions(), Mode::Smart, false), Decision::Stop);
            g.piece_mut(uid).unwrap().rezzed = false;
            // A compulsory on-rez draw would lose before the rescue.
            assert_eq!(
                smart_rez(&g, uid, PaidWindow::Start),
                print == "jackson_howard"
            );
        }
    }

    #[test]
    fn a_remote_recycler_can_rez_then_protect_archives_before_access() {
        for print in ["jackson_howard", "reboot_jackson_howard", "spin_doctor"] {
            for rezzed in [false, true] {
                let mut g = table();
                let source = install(&mut g, print);
                let mut remote = crate::Server::new("remote1".into());
                remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
                remote.root[0].rezzed = rezzed;
                g.servers.push(remote);
                let mut agenda = g.corp.hand.pop().unwrap();
                agenda.id = crate::id("superconducting_hub").unwrap();
                let target = agenda.uid;
                g.corp.discard.push(agenda);
                g.apply(Action::Run("archives".into())).unwrap();
                for _ in 0..10 {
                    if g.paid_window() == Some(PaidWindow::ApproachServer) && g.side == Side::Corp {
                        break;
                    }
                    g.apply(Action::Continue).unwrap();
                }
                let paid = |g: &Game, kind: &str| {
                    assert_eq!(g.paid_window(), Some(PaidWindow::ApproachServer));
                    let menu = g.actions();
                    let observed = g.observe(Side::Corp, &menu).unwrap();
                    let i = observed
                        .offers
                        .iter()
                        .position(|o| o.kind == kind && o.id == Some(g.piece(source).unwrap().id))
                        .unwrap();
                    assert_eq!(policy(g, &menu, Mode::Smart, true), Decision::Stop);
                    menu[i].clone()
                };
                if !rezzed {
                    assert!(smart_rez(&g, source, PaidWindow::ApproachServer));
                    g.apply(paid(&g, "rez")).unwrap();
                }
                let mut g = crate::test_support::restore(&g);
                let action = paid(&g, "ability");
                let Action::Ability { uid, index } = action else {
                    unreachable!()
                };
                assert!(smart_ability(&g, uid, index, PaidWindow::ApproachServer));
                let card = g.corp.discard.pop().unwrap();
                assert!(!smart_ability(&g, uid, index, PaidWindow::ApproachServer));
                g.corp.discard.push(card);
                g.apply(action).unwrap();
                g.apply(Action::Select(target)).unwrap();
                assert!(g.corp.discard.is_empty());
                assert!(g.corp.deck.iter().any(|p| p.uid == target));
            }
        }
    }

    #[test]
    fn an_approach_bluff_depends_on_the_public_slot_and_pool_only() {
        let mut g = table();
        g.corp.credits = 12;
        g.corp.identity.id = crate::id("jinteki_restoring_humanity").unwrap();
        g.formats = ["unlimited".into(), "unlimited".into()];
        let ice = install(&mut g, "karuna");
        let hidden = install(&mut g, "experiential_data");
        g.piece_mut(hidden).unwrap().rezzed = false;
        g.piece_mut(ice).unwrap().rezzed = false;
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..8 {
            if g.paid_window() == Some(PaidWindow::ApproachIce) && g.side == Side::Corp {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let rez = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Rez {uid, ..} if *uid == ice))
            .unwrap();
        g.apply(rez).unwrap();
        assert_eq!(g.paid_window(), Some(PaidWindow::ApproachIce));
        assert_eq!(g.side, Side::Corp);
        for print in ["experiential_data", "crisium_grid"] {
            g.piece_mut(hidden).unwrap().id = crate::id(print).unwrap();
            let g = crate::test_support::restore(&g);
            let legal = g.actions();
            assert!(matches!(
                smart_reason(&g, Side::Corp, PaidWindow::ApproachIce, &legal),
                Some(Pause::Board)
            ));
            assert_eq!(g.actions(), legal);
        }
        // No hidden root or alternative source left on the board.
        g.piece_mut(hidden).unwrap().rezzed = true;
        assert!(!board_stop(&g, Side::Corp, PaidWindow::ApproachIce));
    }

    #[test]
    fn an_unrelated_hidden_root_protects_purge_privacy_without_stopping_a_run() {
        for hidden in ["offworld_office", "urtica_cipher"] {
            let mut g = table();
            install(&mut g, "pharos");
            let breaker = install(&mut g, "audrey_v2");
            g.piece_mut(breaker).unwrap().virus = 1;
            let root = install(&mut g, hidden);
            let mut remote = crate::Server::new("remote1".into());
            remote.root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
            g.servers.push(remote);
            let card = g.piece_mut(root).unwrap();
            card.rezzed = false;
            card.faceup = false;
            g.apply(Action::Run("hq".into())).unwrap();
            g.apply(Action::Continue).unwrap();
            assert_eq!(g.paid_window(), Some(PaidWindow::Initiation));
            assert_eq!(g.side, Side::Corp);
            for window in [PaidWindow::Initiation, PaidWindow::ApproachServer] {
                assert!(private_timing(&g, Side::Corp, Mode::Smart, window));
                assert!(!smart_stop(&g, Side::Corp, window, &[Action::Continue]));
            }
            let menu = g.legal_actions();
            let decision = policy(&g, &menu, Mode::Smart, false);
            assert!(matches!(decision, Decision::Pass(_)));
            assert!(discloses(&g, Side::Runner, &menu, Mode::Smart, decision));
            assert_eq!(policy(&g, &menu, Mode::Always, false), Decision::Stop);
        }
    }

    #[test]
    fn skipping_initiation_never_declines_an_unseen_approach_offer() {
        let mut g = table();
        g.corp.identity.id = crate::id("jinteki_restoring_humanity").unwrap();
        g.formats = ["unlimited".into(), "unlimited".into()];
        install(&mut g, "karuna");
        let root = install(&mut g, "experiential_data");
        g.piece_mut(root).unwrap().rezzed = false;
        g.apply(Action::Run("hq".into())).unwrap();
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.paid_window(), Some(PaidWindow::Initiation));
        assert_eq!(g.side, Side::Corp);
        let mut consent = g.clone();
        consent.apply(Action::Continue).unwrap();
        g.apply_automatic(Action::Continue).unwrap();
        for state in [&mut g, &mut consent] {
            if state.side == Side::Runner {
                state.apply(Action::Continue).unwrap();
            }
            assert_eq!(state.paid_window(), Some(PaidWindow::ApproachIce));
            assert_eq!(state.side, Side::Corp);
        }
        let auto = crate::test_support::restore(&g);
        let explicit = crate::test_support::restore(&consent);
        assert_eq!(auto.legal_actions(), explicit.legal_actions());
        assert_eq!(auto.activity(), explicit.activity());
        assert_eq!(auto.random_index, explicit.random_index);
        assert_eq!(
            policy(&auto, &auto.actions(), Mode::Smart, true),
            Decision::Stop
        );
        assert!(matches!(
            policy(&explicit, &explicit.actions(), Mode::Smart, true),
            Decision::Pass(_)
        ));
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
            if g.paid_window() == Some(PaidWindow::ApproachIce) && g.side == Side::Corp {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.paid_window(), Some(PaidWindow::ApproachIce));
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
        assert_eq!(g.paid_window(), Some(PaidWindow::ApproachIce));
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

#[cfg(test)]
mod differential;
