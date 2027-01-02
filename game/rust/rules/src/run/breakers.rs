//! Paid actions retain priority. A break paid for once may prompt for
//! several rows, whereas a full break buys exactly the necessary batches.
mod amounts;
mod fee;
mod pumps;
pub(crate) use fee::BreakFee;
pub use pumps::{BoostDuration, BoostOwner, PumpProfile};
pub(super) use pumps::{PaidWindow, Retention};
pub(crate) use pumps::{StrengthGrant, TurnPump};

use super::encounter::ice;
use super::*;
use crate::resolution::cost;
use std::num::NonZeroUsize;
use trace7_cards::ice::{AlternateQuote, BreakLimit, BreakPayment};
use trace7_cards::{Breaker, Class, Cost, Modifier, Pump, ability::Encounter as Interaction};

type AfterBreak = trace7_cards::ice::AfterBreak<crate::InstallationId>;

/// Only printed effects requesting a fact populate it. A target lock
/// follows both physical copies, even when the ice changes position.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History {
    // Keep the original scalar on the wire. All recipients of a
    // simultaneous first increase have the same extension.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    first_boost: Option<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    simultaneous_boosts: Vec<Uid>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub(crate) matched_break: bool,
    pub(super) bonuses: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) event_bonuses: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) grip_boosts: Vec<(Uid, i16)>,
    targets: Vec<(Uid, InstallationRef)>,
    pub(crate) no_access: bool,
    pub(crate) skip_next: u8,
    pub(super) block_next: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Allowances {
    /// A bonus granted by another card does not inherit the duration of
    /// the receiving breaker's printed pump.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) encounter_bonus: Vec<(Uid, i16)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) used: Vec<Uid>,
    pub(super) skip: u8,
    pub(super) blocked: bool,
    #[serde(default)]
    pub(super) activated: bool,
}

impl Run {
    pub(super) fn begin_encounter(&mut self) {
        let history = self.break_history_mut();
        let skip = std::mem::take(&mut history.skip_next);
        let blocked = std::mem::take(&mut history.block_next);
        let local = &mut self.allowances;
        local.used.clear();
        local.activated = false;
        local.skip = skip;
        local.blocked = blocked;
    }
}

impl Allowances {
    fn grant(&mut self, uid: Uid, amount: i16) -> Result<()> {
        History::grant(&mut self.encounter_bonus, uid, amount)
    }
}

impl Run {
    pub(super) fn has_break_state(&self, uid: Uid) -> bool {
        let history = self.break_history();
        let effects = self.run_effects();
        effects.used_breakers.contains(&uid)
            || self.break_lock(uid).is_some()
            || history.remembered(uid)
            || history.retains_increases(uid)
            || self.encounter_frames().any(|(_, e)| {
                e.allowances.used.contains(&uid)
                    || e.assigned.contains(&uid)
                    || e.subs.iter().any(|s| s.broken_by(uid))
            })
            || history
                .bonuses
                .iter()
                .chain(&history.event_bonuses)
                .chain(&history.grip_boosts)
                .chain(&effects.retained_boosts)
                .chain(
                    self.encounter_frames()
                        .flat_map(|(_, e)| e.boosts.iter().chain(&e.allowances.encounter_bonus)),
                )
                .any(|&(source, n)| source == uid && n != 0)
    }
}

impl History {
    /// Before run effects had one owner, a nested breach could save
    /// purchases in a private history. Reunite only committed facts.
    pub(super) fn absorb(&mut self, mut child: Self) -> Result<()> {
        for (prior, added) in [
            (&mut self.bonuses, child.bonuses),
            (&mut self.grip_boosts, child.grip_boosts),
            (&mut self.event_bonuses, child.event_bonuses),
        ] {
            for (uid, n) in added {
                Self::grant(prior, uid, n)?;
            }
        }
        self.targets.append(&mut child.targets);
        self.no_access |= child.no_access;
        self.matched_break |= child.matched_break;
        self.block_next |= child.block_next;
        self.skip_next = self.skip_next.max(child.skip_next);
        if self.first_boost.is_none() {
            self.first_boost = child.first_boost;
            self.simultaneous_boosts = child.simultaneous_boosts;
        }
        Ok(())
    }

    fn retains_increases(&self, uid: Uid) -> bool {
        self.first_boost == Some(uid) || self.simultaneous_boosts.contains(&uid)
    }

    fn strengthen_by_grip(&mut self, uid: Uid) -> Result<()> {
        Self::grant(&mut self.grip_boosts, uid, 1)
    }

    fn strengthen_event(&mut self, uid: Uid, amount: i16) -> Result<()> {
        Self::grant(&mut self.event_bonuses, uid, amount)
    }

    #[cfg(test)]
    pub(crate) fn strengthen(&mut self, uid: Uid, amount: i16) -> Result<()> {
        Self::grant(&mut self.bonuses, uid, amount)
    }

    fn grant(bonuses: &mut Vec<(Uid, i16)>, uid: Uid, amount: i16) -> Result<()> {
        if let Some((_, n)) = bonuses.iter_mut().find(|(source, _)| *source == uid) {
            *n = n.checked_add(amount).ok_or("Strength limit")?;
        } else {
            bonuses.push((uid, amount));
        }
        Ok(())
    }

    /// Retain the fact that a break occurred, even if its ice left play.
    /// Mongoose cannot treat a new installation as the same target. A
    /// reinstalled Mongoose itself starts without that restriction.
    pub(super) fn forget_installation(&mut self, uid: Uid) {
        if self.first_boost == Some(uid) {
            self.first_boost = self.simultaneous_boosts.pop();
        } else {
            self.simultaneous_boosts.retain(|&other| other != uid);
        }
        self.bonuses.retain(|&(p, _)| p != uid);
        self.event_bonuses.retain(|&(p, _)| p != uid);
        self.grip_boosts.retain(|&(p, _)| p != uid);
        self.targets.retain_mut(|(source, target)| {
            target.retire(uid);
            *source != uid
        });
    }

    pub(super) fn remembered(&self, uid: Uid) -> bool {
        self.targets.iter().any(|&(source, _)| source == uid)
    }

    pub(crate) fn remember(&mut self, uid: Uid, ice: Uid) {
        let ice = InstallationRef::bind(ice);
        if !self.targets.contains(&(uid, ice)) {
            self.targets.push((uid, ice));
        }
    }
}

/// Both decisions suspend a paid instruction. A retained row is never
/// one of the rows being broken, and cannot be answered with Done.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum Selection {
    Rows(BreakRows),
    Keep {
        keep: Uid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payment: Option<crate::activity::Scope>,
    },
}

// Preserve the original wire shape of an in-progress ordinary break.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct BreakRows {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payment: Option<crate::activity::Scope>,
    source: Uid,
    #[serde(default)]
    after: Option<AfterBreak>,
    left: usize,
    rows: Vec<RowId>,
    #[serde(default)]
    exact: bool,
    #[serde(default)]
    optional: bool,
    #[serde(default)]
    end_only: bool,
}

impl Selection {
    pub(super) fn requires_more(&self, g: &Game, offered: usize) -> bool {
        let Self::Rows(rows) = self else {
            return false;
        };
        rows.exact
            && offered < rows.left
            && g.interface_rows(rows.source, rows.end_only)
                .nth(offered)
                .is_some()
    }

    pub(super) fn receipts(&self) -> impl Iterator<Item = crate::Receipt> + '_ {
        let payment = match self {
            Self::Rows(rows) => &rows.payment,
            Self::Keep { payment, .. } => payment,
        };
        payment.iter().flat_map(crate::activity::Scope::receipts)
    }
}

impl Run {
    pub fn paid_exception(&self) -> Option<Uid> {
        match self.breaking {
            Some(Selection::Keep { keep, .. }) => Some(keep),
            _ => None,
        }
    }
}

pub(super) fn amount(g: &Game, pump: Pump) -> i16 {
    match pump {
        Pump::Fixed(n) | Pump::Virus(n) | Pump::Power(n) => n,
        Pump::Icebreakers => g
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
            .count() as i16,
    }
}

pub(super) fn pump_limit(g: &Game, p: &Piece, pump: Pump) -> i16 {
    match pump {
        Pump::Power(_) => p.power,
        Pump::Virus(_) => g.viruses(p),
        Pump::Fixed(_) | Pump::Icebreakers => i16::MAX,
    }
}

fn installed(g: &Game) -> impl Iterator<Item = (&Piece, Breaker)> {
    g.rig
        .iter()
        .filter(|p| p.faceup)
        .filter(|p| g.program_restriction(p).is_none())
        .filter_map(|p| Some((p, breaker(g, p.id)?)))
}

impl Game {
    pub fn break_ability_cost(&self, a: &trace7_cards::Ability) -> Cost {
        match a.cost {
            Cost::Stealth(n) if a.stealth_break().is_some() => {
                Cost::Stealth(n.saturating_add(self.run_breaker_tax()))
            }
            Cost::TrashAndPay(n) if matches!(a.encounter(), Some(Interaction::Interface(_))) => {
                Cost::TrashAndPay(n.saturating_add(self.run_breaker_tax()))
            }
            _ => a.cost,
        }
    }
}

/// Price the selected interface from public turn and run facts. A blanked
/// faceup installation still has its printed hardware subtypes. Discounts
/// cannot pay any part of the separate surcharge on each activation.
#[derive(Clone, Copy, Default)]
pub struct BreakConditions {
    pub successful: bool,
    pub trashed_own: bool,
    pub run_event: bool,
}

impl BreakConditions {
    pub fn quote(
        self,
        rule: &trace7_cards::Definition,
        mut b: Breaker,
        rig: impl Iterator<Item = crate::PrintId> + Clone,
        surcharge: i16,
    ) -> Breaker {
        for modifier in rule.modifiers {
            match modifier {
                Modifier::SuccessfulBreakDiscount(n) if self.successful => {
                    b.break_cost = (b.break_cost - n).max(0)
                }
                Modifier::OwnTrashDiscount { activation, pump } if self.trashed_own => {
                    b.break_cost = (b.break_cost - activation).max(0);
                    b.pump_cost = (b.pump_cost - pump).max(0);
                }
                Modifier::BreakDiscountPerHardware(subtype, n) => {
                    let count = rig
                        .clone()
                        .filter(|id| {
                            id.card().kind == Kind::Hardware && id.card().has_subtype(subtype)
                        })
                        .count() as i16;
                    b.break_cost = (b.break_cost - n * count).max(0);
                }
                Modifier::RunEventPumpDiscount(n) if self.run_event => {
                    b.pump_cost = (b.pump_cost - n).max(0)
                }
                _ => {}
            }
        }
        b.break_cost = b.break_cost.saturating_add(surcharge);
        b
    }
}

pub fn breaker(g: &Game, print: crate::PrintId) -> Option<Breaker> {
    let rule = definition(print)?;
    let b = rule.breaker?;
    let conditions = BreakConditions {
        successful: !g.this_turn.successful.is_empty(),
        trashed_own: g.runner_state.this_turn.trashed_own == Some(g.serial),
        run_event: g
            .attack_source()
            .and_then(|uid| g.piece(uid))
            .is_some_and(|p| p.id.card().is_run_event()),
    };
    Some(conditions.quote(
        rule,
        b,
        g.rig.iter().filter(|p| p.faceup).map(|p| p.id),
        g.run_breaker_tax(),
    ))
}

fn special_pumps(g: &Game, p: &Piece, out: &mut Vec<Action>) {
    bound_pumps(g, p, p, out)
}

pub(super) fn bound_pumps(g: &Game, p: &Piece, from: &Piece, out: &mut Vec<Action>) {
    let Some(d) = definition(from.id) else {
        return;
    };
    for m in d.modifiers {
        if let Modifier::ManualPump(terms) = *m
            && g.can_pay_interface(p, terms, true)
        {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: g.interface_fee(terms, true),
                amount: terms.amount.into(),
            }));
        }
        if let Modifier::BoostAndBreak { fixed } = *m
            && g.payable_combined_boost(from)
        {
            let minimum = g.combined_boost_minimum(fixed);
            if crate::pay::ability(g, p.uid) >= minimum {
                // Variable activations retain their amount prompt. The
                // minimum only decides if the player may open it.
                let (cost, amount) = fixed.map_or((0, 0), |(_, n)| (minimum, n));
                out.push(Action::Encounter(Choice::Pump {
                    uid: p.uid,
                    cost,
                    amount,
                }));
            }
        }
        if let Modifier::MixedStealthPump { fixed } = *m {
            let (cost, amount) = fixed.unwrap_or_default();
            if crate::pay::stealth(g, p.uid) >= 1 && crate::pay::ability(g, p.uid) >= cost.max(1) {
                out.push(Action::Encounter(Choice::Pump {
                    uid: p.uid,
                    cost,
                    amount,
                }));
            }
        }
        if let Modifier::StealthPump(amount) = *m
            && (amount > 0
                || g.run.as_ref().is_some_and(|r| {
                    r.phase == Window::EncounterIce
                        && r.ice
                            .and_then(|id| g.piece(id))
                            .is_some_and(|ice| d.breaker.is_some_and(|b| matches(g, ice, b.class)))
                }))
            && crate::pay::stealth(g, p.uid) > 0
        {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: 1,
                amount,
            }));
        }
    }
}

pub fn pump_options(g: &Game, out: &mut Vec<Action>) {
    for (p, b) in installed(g) {
        special_pumps(g, p, out);
        let money = crate::pay::ability(g, p.uid);
        let gain = amount(g, b.pump);
        if gain > 0 && b.pump_cost <= money && pump_limit(g, p, b.pump) > 0 {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: b.pump_cost,
                amount: gain,
            }));
            // Outside an encounter a breaker offers its regular pump first,
            // then any alternative boosts on that same copy. Keep the exact
            // paid actions already validated by the ability menu.
            if let Some(def) = definition(p.id) {
                for ability in def.abilities {
                    let choice = Action::Ability {
                        uid: p.uid,
                        index: ability.id,
                    };
                    if let Some(i) = out.iter().position(|a| *a == choice)
                        && matches!(ability.pump, Some(trace7_cards::ability::PumpOffer::Boost))
                    {
                        out[i..].rotate_left(1);
                    }
                }
            }
        }
    }
}

struct Position<'a> {
    game: &'a Game,
    // An accessed card can be encountered without protecting a server.
    site: Option<&'a crate::Server>,
    program: &'a Piece,
    ice: Uid,
}

impl trace7_cards::BreakTarget for Position<'_> {
    fn central(&self) -> bool {
        self.site.is_some_and(|s| central(&s.id))
    }
    fn outermost(&self) -> bool {
        self.site
            .and_then(|s| s.ice.last())
            .is_some_and(|p| p.uid == self.ice)
    }
    fn innermost(&self) -> bool {
        self.site
            .and_then(|s| s.ice.first())
            .is_some_and(|p| p.uid == self.ice)
    }
    fn virus_counters(&self) -> i16 {
        self.game.piece(self.ice).map_or(0, |p| p.virus)
    }
    fn printed_cost(&self) -> i16 {
        self.game
            .piece(self.ice)
            .and_then(|p| p.id.card().cost)
            .unwrap_or_default()
    }
    fn subroutine_count(&self) -> usize {
        self.game
            .piece(self.ice)
            .map_or(0, |p| super::live_subroutines(self.game, p).count())
    }
    fn subtype_count(&self) -> usize {
        self.game
            .piece(self.ice)
            .map_or(0, |p| self.game.live_ice_types(p).count())
    }
    fn hosts(&self, subtype: &str) -> bool {
        self.game
            .rig
            .iter()
            .any(|p| p.host == Some(self.ice) && p.id.card().has_subtype(subtype))
    }
    fn on_host(&self) -> bool {
        self.program.host == Some(self.ice)
    }
    fn protects_host_server(&self) -> bool {
        self.site
            .zip(self.game.installed_site(self.program.uid))
            .is_some_and(|(protector, host)| protector.id == host.id)
    }
    fn broke_other_ice(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| {
            r.break_history()
                .targets
                .iter()
                .any(|&(uid, ice)| uid == self.program.uid && ice.uid() != Some(self.ice))
        })
    }
    fn marked(&self) -> bool {
        self.site
            .is_some_and(|s| self.game.runner_state.this_turn.mark.as_ref() == Some(&s.id))
    }
}

impl Game {
    /// Only restrictions established on installation follow the program.
    /// Revealing a facedown copy does not choose a server for it.
    pub fn program_restriction(&self, program: &Piece) -> Option<&'static str> {
        if one_run_per_server(program)
            && self.run.as_ref().is_none_or(|r| {
                self.blocked_servers(program.uid)
                    .any(|s| s == server_group(&r.server))
            })
        {
            return Some("Cannot use this program during this run.");
        }
        if self.paid_source_disabled(program) {
            return Some("Cannot use this program during this run.");
        }
        let (site, reason) = self.locked_server(program)?;
        (self.run.as_ref().is_none_or(|r| r.server != site)).then_some(reason)
    }

    pub fn blocked_servers(&self, source: Uid) -> impl Iterator<Item = &'static str> + '_ {
        ["hq", "rd", "archives", "remote"]
            .into_iter()
            .filter(move |&key| {
                self.runner_state
                    .server_uses
                    .iter()
                    .any(|(uid, site, turn, n)| {
                        *uid == source
                            && site == key
                            && self
                                .run
                                .as_ref()
                                .is_none_or(|r| !r.owner.same_attack(*turn, *n))
                    })
            })
    }

    pub fn declared_class(&self, program: &Piece) -> Option<trace7_cards::Class> {
        self.runner_state
            .declarations
            .iter()
            .find_map(|(uid, class)| (*uid == program.uid).then_some(*class))
            .or_else(|| {
                // An installed copy without a recorded choice uses its first
                // printed class, including setup installs that skip triggers.
                trace7_cards::effects(program.id, trace7_cards::Event::Installed).find_map(
                    |effect| match effect {
                        trace7_cards::Effect::Runner(trace7_cards::RunnerEffect::DeclareClass(
                            classes,
                        )) if self.rig.iter().any(|p| p.uid == program.uid && p.faceup) => {
                            Some(classes[0])
                        }
                        _ => None,
                    },
                )
            })
    }

    pub fn locked_server(&self, program: &Piece) -> Option<(&str, &'static str)> {
        let (_, site) = self
            .runner_state
            .designated
            .iter()
            .find(|(uid, _)| *uid == program.uid)?;
        definition(program.id)?
            .modifiers
            .iter()
            .find_map(|m| match *m {
                Modifier::BreakAtDesignation(reason) => Some((site.as_str(), reason)),
                _ => None,
            })
    }

    pub(crate) fn paid_source_disabled(&self, p: &Piece) -> bool {
        self.source_disabled(p)
            || self.run.as_ref().is_some_and(|r| {
                !p.id.card().has_subtype("icebreaker")
                    && self.rig.iter().any(|source| source.uid == p.uid)
                    && self.server(&r.effect_owner().server).is_some_and(|s| {
                        s.non_ice().any(|q| {
                            q.rezzed
                                && !self.suppressed(q.uid)
                                && definition(q.id).is_some_and(|d| {
                                    d.modifiers.contains(&Modifier::LockNonBreakerAbilities)
                                })
                        })
                    })
            })
    }

    // Printed access abilities aren't paid abilities. Only effects which
    // disable the card itself (or all programs) apply to those choices.
    pub(super) fn source_disabled(&self, p: &Piece) -> bool {
        self.suppressed(p.uid)
            || self.run.as_ref().is_some_and(|r| {
                r.run_effects().disabled.contains(&p.uid)
                    || (r.run_effects().disabled_programs && p.id.card().kind == Kind::Program)
            })
    }

    pub fn boost_targets(&self, allow_ai: bool) -> impl Iterator<Item = &Piece> {
        self.rig.iter().filter(move |p| {
            let print = p.id.card();
            p.faceup && print.has_subtype("icebreaker") && (allow_ai || !self.is_ai(p))
        })
    }

    pub fn fully_broken_this_encounter(&self) -> bool {
        self.run.as_ref().is_some_and(|run| run.fully_broken())
    }

    pub fn fully_broken_by(&self, source: Uid, class: Class) -> bool {
        self.run.as_ref().is_some_and(|run| {
            run.ice
                .and_then(|id| self.piece(id))
                .is_some_and(|ice| matches(self, ice, class))
                && self
                    .piece(source)
                    .is_some_and(|p| run.fully_broken_by_piece(p))
        })
    }

    pub(crate) fn trash_encountered_ice(&mut self) -> Result<()> {
        let run = active(self)?;
        let Some(target) = run.physical_ice(self) else {
            return Ok(());
        };
        // A temporary face has active text while its physical card is hidden.
        // The normal trash path checks restrictions on the physical card too.
        if run
            .temporary_ice()
            .is_some_and(|ice| self.runner_trash_blocked(ice))
        {
            return Ok(());
        }
        self.trash_by(Side::Runner, target.uid)?;
        // A prohibition, replacement, or interrupt can leave the ice in place.
        if self
            .run
            .as_ref()
            .is_none_or(|r| r.physical_ice(self).is_some())
        {
            return Ok(());
        }
        let r = current(self)?;
        // A paid ability can still be resolving trash reactions. Resume
        // will displace the window after they settle, if the ice left.
        if r.in_priority && r.phase == Window::EncounterIce {
            return Ok(());
        }
        // Removal before priority must not open a new paid window.
        r.open(if r.in_priority || r.phase == Window::Bypass {
            Window::Displaced
        } else {
            Window::Fire
        });
        Ok(())
    }

    fn alternate_quote(&self, p: &Piece) -> Option<AlternateQuote> {
        let definition = definition(p.id)?;
        let alt = definition.alternate_break?;
        let mut quote = alt.quote(
            definition.breaker?,
            p.installed == self.serial,
            self.rig.iter().filter(|p| p.faceup).map(|p| p.id),
        );
        quote.breaker.break_cost = quote
            .breaker
            .break_cost
            .saturating_add(self.run_breaker_tax());
        Some(quote)
    }

    /// Keep the optional manual interface and its price visible even when it
    /// is disabled. Only an enabled, matching interface drives a quick plan.
    pub fn alternate_break(&self, p: &Piece) -> Option<(Breaker, Option<&'static str>)> {
        self.alternate_quote(p).map(|q| (q.breaker, q.reason))
    }

    /// Can a single point raise the public price of the next break?
    /// A breaker's pump must reach the exact boundary with its current budget.
    pub(crate) fn strength_matters(&self, ice: &Piece) -> bool {
        let Some(base) = strength(self, ice.uid) else {
            return false;
        };
        if super::live_subroutines(self, ice).next().is_none() {
            return false;
        }
        installed(self).any(|(p, b)| {
            if b.break_count == BreakLimit::Fixed(0)
                || !matches(self, ice, b.class)
                || self.breaker_restriction(p).is_some()
                || self.break_limits(p.uid).total == 0
            {
                return false;
            }
            let Some(value) = strength(self, p.uid) else {
                return false;
            };
            let gap = base - value;
            let pump = amount(self, b.pump);
            if gap < 0 || (gap > 0 && (pump <= 0 || gap % pump != 0)) {
                return false;
            }
            let boosts = if gap == 0 { 0 } else { gap / pump };
            let price = boosts
                .saturating_mul(b.pump_cost.max(0))
                .saturating_add(b.break_cost.max(0));
            crate::pay::ability(self, p.uid) >= price
        })
    }

    pub fn preferred_break(&self, p: &Piece) -> Option<Breaker> {
        let quote = self.alternate_quote(p)?;
        let ice = self.piece(self.run.as_ref()?.ice?)?;
        quote.preferred(|class| matches(self, ice, class))
    }

    /// Restriction for this printed interface in the current encounter.
    /// A manual boost remains legal even if a planned break is forbidden.
    pub fn breaker_restriction(&self, program: &Piece) -> Option<&'static str> {
        if let Some(reason) = self.program_restriction(program) {
            return Some(reason);
        }
        if self.run.as_ref()?.allowances.used.contains(&program.uid) {
            return Some("Already used this encounter.");
        }
        let reason = definition(program.id)?.breaker_target?;
        let ice = self.run.as_ref()?.ice?;
        let site = self
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == ice));
        reason(&Position {
            game: self,
            program,
            site,
            ice,
        })
    }
}

fn server_group(site: &str) -> &str {
    if central(site) { site } else { "remote" }
}

fn one_run_per_server(p: &Piece) -> bool {
    definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::OneRunPerServer))
}

fn record_program_use(g: &mut Game, uid: Uid) {
    if let Some(r) = &g.run
        && g.rig
            .iter()
            .find(|p| p.uid == uid)
            .is_some_and(one_run_per_server)
    {
        let site = server_group(&r.server);
        if !g
            .runner_state
            .server_uses
            .iter()
            .any(|(id, key, ..)| *id == uid && key == site)
        {
            g.runner_state
                .server_uses
                .push((uid, site.into(), r.owner.turn, r.owner.visit));
        }
    }
}

fn matches(g: &Game, p: &Piece, class: Class) -> bool {
    class
        .subtype()
        .is_none_or(|target| g.ice_has_type(p, target))
}

pub(super) fn live(s: &Sub) -> bool {
    !s.broken && !s.fired
}

/// The same quote drives the full shortcut, the selectable rows and a
/// plan resumed after funding. Non-credit payments cap the batch count.
pub struct BreakPlan {
    pub times: i16,
    pub boost: i16,
    pub price: i16,
    pub per: BreakLimit,
    pub max: usize,
    pub payment: BreakPayment,
    pub full: Option<i16>,
}

pub(super) struct Target<'a> {
    ice: &'a Piece,
    strength: i16,
    left: usize,
}

impl<'a> Target<'a> {
    pub(super) fn new(g: &'a Game, r: &Run) -> Option<Self> {
        let ice = g.piece(r.ice?)?;
        if r.phase != Window::EncounterIce || !ice.rezzed {
            return None;
        }
        Some(Self {
            ice,
            strength: strength(g, ice.uid)?,
            left: r.subs.iter().filter(|s| live(s)).count(),
        })
    }

    pub(super) fn can_activate(
        &self,
        g: &Game,
        p: &Piece,
        b: Option<Breaker>,
        terms: trace7_cards::ice::Interface,
    ) -> bool {
        g.can_pay_interface(p, terms, false)
            && b.is_none_or(|b| matches(g, self.ice, b.class))
            && strength(g, p.uid).is_some_and(|n| n >= self.strength)
            && g.breaker_restriction(p).is_none()
            && g.interface_rows(p.uid, terms.end_run_only).next().is_some()
    }

    pub(super) fn plan(
        &self,
        g: &Game,
        p: &Piece,
        b: Breaker,
        gain: i16,
        money: i16,
    ) -> Option<BreakPlan> {
        let limit = g.break_limits(p.uid).total;
        if self.left == 0
            || limit == 0
            || !matches(g, self.ice, b.class)
            || b.break_count == BreakLimit::Fixed(0)
            || g.breaker_restriction(p).is_some()
        {
            return None;
        }
        let base = strength(g, p.uid)?;
        if b.target_strength.restriction(self.strength, base).is_some() {
            return None;
        }
        let diff = self.strength.saturating_sub(base);
        let times = if diff > 0 {
            (diff - 1).checked_div(gain)? + 1
        } else {
            0
        };
        if times > pump_limit(g, p, b.pump) {
            return None;
        }
        let boost = times.checked_mul(b.pump_cost)?;
        let price = b.break_cost;
        let budget = money - boost;
        if budget < price {
            return None;
        }
        let per = b.break_count;
        let rows = per.capacity(self.left);
        let affordable = budget
            .checked_div(price)
            .map_or(self.left, |n| rows.saturating_mul(n as usize));
        let capacity = match b.payment {
            BreakPayment::Credits => self.left,
            BreakPayment::Power(n) | BreakPayment::Virus(n) => {
                let balance = if matches!(b.payment, BreakPayment::Power(_)) {
                    p.power
                } else {
                    g.viruses(p)
                };
                // Reserve pumps first if the two printed costs draw on the
                // same counters. The shortcut cannot sell a counter twice.
                let reserved = if matches!(
                    (b.pump, b.payment),
                    (Pump::Power(_), BreakPayment::Power(_))
                        | (Pump::Virus(_), BreakPayment::Virus(_))
                ) {
                    times
                } else {
                    0
                };
                rows.saturating_mul(
                    usize::try_from((balance - reserved).checked_div(n.into())?).ok()?,
                )
            }
            BreakPayment::TrashSelf | BreakPayment::OncePerEncounter => {
                if times > 0 {
                    return None;
                }
                rows
            }
        };
        let max = self.left.min(limit).min(affordable).min(capacity);
        if max == 0 {
            return None;
        }
        // The strength purchase and each subsequent activation are
        // independent. The latter can cost both credits and counters.
        let full = (max == self.left
            && (b.payment == BreakPayment::Credits || b.payment.counter().is_some()))
        .then(|| boost + price * self.left.div_ceil(rows) as i16);
        Some(BreakPlan {
            times,
            boost,
            price,
            per,
            max,
            payment: b.payment,
            full,
        })
    }
}

/// Counter tools use their printed ability and bypass strength matching.
/// The same limits and batch payment apply to both manual and full breaks.
pub fn tool_plan(g: &Game, p: &Piece, a: &trace7_cards::Ability) -> Option<BreakPlan> {
    let Interaction::Break {
        count: per,
        host_only,
        repeatable: true,
    } = a.encounter()?
    else {
        return None;
    };
    let r = g.run.as_ref()?;
    let ice = r.ice?;
    if (host_only && p.host != Some(ice)) || !g.meets_requirements(p, a) {
        return None;
    }
    let (payment, balance, price) = match a.cost {
        Cost::Power(n) => (BreakPayment::Power(n), p.power, n),
        Cost::Virus(n) => (BreakPayment::Virus(n), g.viruses(p), n),
        _ => return None,
    };
    let limit = g.break_limits(p.uid);
    let left = r.subs.iter().filter(|row| live(row)).count();
    let uses = usize::try_from(balance.checked_div(price.into())?).ok()?;
    let per = BreakLimit::Fixed(usize::from(per));
    let capacity = per.capacity(left).saturating_mul(uses);
    let max = left.min(limit.total).min(capacity);
    if max == 0 {
        return None;
    }
    let all = max == left
        && r.subs.iter().filter(|s| live(s)).all(|s| limit.eligible(s))
        && r.subs.iter().filter(|s| live(s) && !s.granted).count() <= limit.printed;
    Some(BreakPlan {
        times: 0,
        boost: 0,
        price: 0,
        per,
        max,
        payment,
        full: all.then_some(0),
    })
}

pub(super) fn tool_activation(g: &Game, p: &Piece) -> Option<(usize, BreakPlan)> {
    definition(p.id)?
        .abilities
        .iter()
        .find_map(|a| Some((a.id, tool_plan(g, p, a)?)))
}

pub fn break_plan(g: &Game, uid: Uid) -> Option<BreakPlan> {
    let p = g.rig.iter().find(|p| p.uid == uid && p.faceup)?;
    if let Some((_, plan)) = tool_activation(g, p) {
        return Some(plan);
    }
    let b = g.preferred_break(p).or_else(|| breaker(g, p.id))?;
    plan_with_pump(g, p, b, amount(g, b.pump))
}

/// A separate grip ability supplies its own gain. The breaker still
/// determines eligible rows, surcharges and available counter payments.
pub(crate) fn plan_with_pump(g: &Game, p: &Piece, b: Breaker, gain: i16) -> Option<BreakPlan> {
    Target::new(g, g.run.as_ref()?)?.plan(g, p, b, gain, crate::pay::ability(g, p.uid))
}

fn payable_interaction(g: &Game, p: &Piece, a: &trace7_cards::Ability) -> bool {
    match g.break_ability_cost(a) {
        Cost::AnyInstalledVirus => crate::runner::virus::rig_holders(g).next().is_some(),
        Cost::Click(n) => g.runner.clicks >= n,
        Cost::Virus(n) => g.viruses(p) >= i16::from(n),
        Cost::Power(n) => p.power >= i16::from(n),
        Cost::TakeTags(n) => g.runner.tags.checked_add(n.into()).is_some(),
        Cost::Pay(n) | Cost::TrashAndPay(n) => n <= crate::pay::ability(g, p.uid),
        Cost::Stealth(n) => n <= crate::pay::stealth(g, p.uid),
        _ => false,
    }
}

impl Game {
    /// Strength can unlock a second printed interface even if the
    /// program's ordinary break ability cannot target this subtype.
    pub(crate) fn has_per_row_interface(&self, p: &Piece, from: &Piece, ice: &Piece) -> bool {
        let Some(card) = definition(from.id) else {
            return false;
        };
        let Some(b) = card.breaker else {
            return false;
        };
        card.abilities.iter().any(|a| {
            matches!(a.encounter(), Some(Interaction::PerRow(cost)) if matches(self, ice, cost.class(b.class)))
                && self.meets_requirements(p, a)
                && payable_interaction(self, p, a)
        })
    }
}

pub(super) fn interactions(
    g: &Game,
    p: &Piece,
    card: &trace7_cards::Definition,
    abilities: &[trace7_cards::Ability],
    target: &Target<'_>,
    out: &mut Vec<Action>,
) {
    let Some(r) = &g.run else { return };
    let ice = target.ice;
    let ice_uid = ice.uid;
    for a in abilities {
        let index = a.id;
        let Some(interaction) = a.encounter() else {
            continue;
        };
        if interaction.requires_derez() && !g.can_derez(ice_uid) {
            continue;
        }
        if !g.meets_requirements(p, a) {
            continue;
        }
        if !payable_interaction(g, p, a) {
            continue;
        }
        let can_break = target.left > 0 && g.break_limits(p.uid).total > 0;
        let legal = match interaction {
            Interaction::BreakType { class, .. } => {
                can_break
                    && class.accepts(g.declared_class(p), |t| matches(g, ice, t))
                    && strength(g, p.uid).is_some_and(|s| s >= target.strength)
            }
            Interaction::BoostSelf(_) => true,
            Interaction::PreventEnd(class) => {
                !r.subroutine_end_prevented()
                    && matches(g, ice, class)
                    && strength(g, p.uid).is_some_and(|n| n >= target.strength)
            }
            Interaction::Infect(class) => matches(g, ice, class),
            Interaction::SwapAdjacent(class) => {
                matches(g, ice, class) && g.encounter_neighbors().next().is_some()
            }
            Interaction::GrantSubtype => true,
            Interaction::BoostBreaker { allow_ai, .. } => {
                g.boost_targets(allow_ai).next().is_some()
            }
            Interaction::Bypass { class, .. } => matches(g, ice, class) && can_bypass(g, ice_uid),
            Interaction::Derez(class) => {
                matches(g, ice, class) && strength(g, p.uid).is_some_and(|s| s >= target.strength)
            }
            Interaction::Interface(_) | Interaction::Sweep => {
                can_break
                    && card.breaker.is_some_and(|b| matches(g, ice, b.class))
                    && strength(g, p.uid).is_some_and(|s| s >= target.strength)
                    && g.breaker_restriction(p).is_none()
            }
            Interaction::ManualBreak(accepts) => {
                can_break && accepts(ice.id.card(), target.strength)
            }
            Interaction::ReturnAfterFullBreak(class) => g.fully_broken_by(p.uid, class),
            Interaction::DerezForPower { .. } => true,
            Interaction::DerezAfterFullBreak => g.fully_broken_this_encounter(),
            Interaction::WeakenIfStrong(_) => {
                strength(g, p.uid).is_some_and(|s| s >= target.strength)
            }
            Interaction::Weaken(_) => true,
            Interaction::PerRow(additional) => {
                if can_break
                    && card
                        .breaker
                        .is_some_and(|b| matches(g, ice, additional.class(b.class)))
                    && strength(g, p.uid).is_some_and(|s| s >= target.strength)
                    && g.breaker_restriction(p).is_none()
                {
                    let limits = g.break_limits(p.uid);
                    let extra = g.run_breaker_tax();
                    let budget = crate::pay::ability(g, p.uid).saturating_sub(extra);
                    let count = target.left.min(limits.total);
                    out.extend((1..=budget).take(count).map(|price| {
                        Action::Encounter(Choice::PerRow {
                            uid: p.uid,
                            index,
                            count: price as usize,
                            cost: price + extra,
                        })
                    }));
                }
                continue;
            }
            Interaction::BreakExcept => {
                out.extend(
                    g.break_exceptions(p.uid)
                        .map(|except| Action::Encounter(Choice::KeepSub { uid: p.uid, except })),
                );
                continue;
            }
            Interaction::BreakEdge(edge) => {
                can_break
                    && edge
                        .index(r.subs.len())
                        .is_some_and(|i| g.break_limits(p.uid).eligible(&r.subs[i]))
            }
            Interaction::Break { host_only, .. } => {
                can_break && (!host_only || p.host == Some(ice_uid))
            }
            Interaction::TrashIce { maximum } => target.strength <= maximum,
        };
        if legal {
            out.push(Action::Ability { uid: p.uid, index });
        }
    }
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let Some(target) = Target::new(g, r) else {
        return crate::runner::paid_abilities(g, out);
    };
    let ice = target.ice;
    let ice_uid = ice.uid;
    let Some(text) = definition(ice.id).filter(|d| d.ice.is_some()) else {
        return crate::runner::paid_abilities(g, out);
    };
    let left = target.left;
    let money = available(g);
    // Keep each card’s printed abilities together in active source order,
    // before the ice's own breaks and the rig's dynamic breaker actions.
    crate::runner::paid::paid_abilities_with(g, out, |p, out| {
        let Some(card) = g.ability_text(p) else {
            return;
        };
        if let Some(terms) = card.modifiers.iter().find_map(|&m| match m {
            Modifier::ManualBreak(terms) => Some(terms),
            _ => None,
        }) && target.can_activate(g, p, card.breaker, terms)
        {
            out.push(Action::Encounter(Choice::Interface(p.uid)));
        }
        if let Some((b, None)) = g.alternate_break(p)
            && target
                .plan(g, p, b, 0, crate::pay::ability(g, p.uid))
                .is_some()
        {
            out.push(Action::Encounter(Choice::Alternate {
                uid: p.uid,
                cost: b.break_cost,
            }));
        }
        // Printed counter and trash interfaces appear with card abilities.
        if let Some(b) = card.breaker
            && b.pump.counter().is_some()
            && pump_limit(g, p, b.pump) > 0
        {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: 0,
                amount: amount(g, b.pump),
            }));
        }
        if let Some(b) = breaker(g, p.id)
            && b.payment != BreakPayment::Credits
            && let Some(plan) = target.plan(g, p, b, 0, crate::pay::ability(g, p.uid))
        {
            out.push(Action::Encounter(Choice::Break {
                uid: p.uid,
                cost: plan.price,
                count: plan.per,
            }));
        }
        if card.breaker.is_some() && g.program_restriction(p).is_none() {
            special_pumps(g, p, out);
        }
        interactions(g, p, card, card.abilities, &target, out);
    });
    let ice_break = left > 0 && g.break_limits(ice_uid).total > 0;
    let unlocked = g.printed_ability_lock(ice).is_none();
    if unlocked && ice_break && !g.silenced_by_host(ice_uid) {
        use trace7_cards::ice::PrintedBreak;
        match text.printed_break() {
            Some(PrintedBreak::Clicks { cost, .. }) if g.runner.clicks >= cost => {
                out.push(Action::Encounter(Choice::ClickBreak(cost)))
            }
            Some(PrintedBreak::Credits { cost, .. }) if cost <= money => {
                out.push(Action::Encounter(Choice::CreditBreak(cost)))
            }
            _ => (),
        }
    }
    if text.modifiers.contains(&Modifier::BreakWithGrip)
        && !g.runner.hand.is_empty()
        && g.grip_break_available(ice_uid)
    {
        out.push(Action::Encounter(Choice::GripBreak));
    }
    // A counter-funded shortcut belongs to the same rig-order pass as a
    // credit-funded shortcut. Keep it beside this copy's dynamic options.
    for p in g.rig.iter().filter(|p| p.faceup) {
        if !g.paid_source_disabled(p)
            && let Some((_, plan)) = tool_activation(g, p)
            && let Some(cost) = plan.full
        {
            out.push(Action::Encounter(Choice::FullBreak {
                uid: p.uid,
                cost,
                boost: 0,
            }));
        }
        let Some(b) = breaker(g, p.id) else { continue };
        if g.program_restriction(p).is_some() {
            continue;
        }
        let uid = p.uid;
        let money = crate::pay::ability(g, uid);
        let pump = amount(g, b.pump);
        let preferred = g.preferred_break(p);
        if let Some(plan) = target.plan(g, p, preferred.unwrap_or(b), pump, money)
            && let Some(cost) = plan.full
        {
            out.push(Action::Encounter(Choice::FullBreak {
                uid,
                cost,
                boost: plan.boost,
            }));
        }
        if b.payment == BreakPayment::Credits && target.plan(g, p, b, 0, money).is_some() {
            out.push(Action::Encounter(Choice::Break {
                uid,
                cost: b.break_cost,
                count: b.break_count,
            }));
        }
        if pump > 0 && b.pump_cost <= money && b.pump.counter().is_none() {
            out.push(Action::Encounter(Choice::Pump {
                uid,
                cost: b.pump_cost,
                amount: pump,
            }));
        }
    }
}

impl Game {
    pub(crate) fn pay_mixed_boost(
        &mut self,
        source: Uid,
        from: Uid,
        cost: i16,
        amount: i16,
    ) -> Result<()> {
        use crate::effects::Task;
        self.passed = false;
        record_program_use(self, source);
        // The stealth requirement restricts one credit of the same cost.
        // Collect the remainder before either side reacts to the payment.
        let owner = Some(BoostOwner::for_pump(self, source, from)?);
        cost::restricted(self, source, cost, |g, checkpoint, debit| {
            checkpoint.defer(
                g,
                Task::PaidActivation(Box::new(PaidActivation {
                    source,
                    effect: PaidEffect::pump(g, source, from, amount, debit),
                    boost: owner,
                    plan: None,
                })),
            );
            Ok(())
        })
    }
}

impl Game {
    /// A combined activation pays the break surcharge once. For a
    /// variable activation the smallest allowed declaration is X = 1.
    pub fn combined_boost_minimum(&self, fixed: Option<(i16, i16)>) -> i16 {
        fixed
            .map_or(1, |(price, _)| price)
            .saturating_add(self.run_breaker_tax())
    }

    pub(crate) fn payable_combined_boost(&self, program: &Piece) -> bool {
        let Some(r) = self
            .run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterIce)
        else {
            return false;
        };
        r.ice.and_then(|id| self.piece(id)).is_some_and(|ice| {
            definition(program.id)
                .and_then(|d| d.breaker)
                .is_some_and(|b| matches(self, ice, b.class))
        })
    }

    /// The activation can be paid while short on strength. Its optional
    /// break only checks the current target once the boost has resolved.
    pub fn combined_break_target(&self, source: Uid) -> Option<(Uid, usize, i16)> {
        self.bound_break_target(source, source)
    }

    pub(crate) fn bound_break_target(&self, source: Uid, from: Uid) -> Option<(Uid, usize, i16)> {
        let p = self.piece(source)?;
        let r = self.run.as_ref()?;
        let target = Target::new(self, r)?;
        let b = definition(self.piece(from)?.id)?.breaker?;
        let limit = self.break_limits(source).total.min(target.left);
        if limit == 0
            || !matches(self, target.ice, b.class)
            || self.breaker_restriction(p).is_some()
        {
            return None;
        }
        Some((
            target.ice.uid,
            limit,
            target.strength.saturating_sub(strength(self, source)?),
        ))
    }

    pub(crate) fn pay_combined_boost(
        &mut self,
        source: Uid,
        from: Uid,
        cost: i16,
        amount: i16,
    ) -> Result<()> {
        self.passed = false;
        record_program_use(self, source);
        let ice = self.run.as_ref().and_then(|r| r.ice);
        let owner = Some(BoostOwner::capture(self, source)?);
        let checkpoint = self.before_cost();
        let debit = crate::pay::ability_payment(self, source, cost, false)?;
        self.during_event(debit, |g| {
            checkpoint.defer(
                g,
                crate::effects::Task::BoostAndBreak {
                    owner,
                    source,
                    from,
                    ice,
                    amount,
                },
            );
        });
        Ok(())
    }

    pub(crate) fn combined_boost(
        &mut self,
        source: Uid,
        from: Uid,
        ice: Option<Uid>,
        amount: i16,
        owner: Option<BoostOwner>,
    ) -> Result<()> {
        if !self.paid_boost(source, amount, None, owner, false)? {
            return Ok(());
        }
        let Some((target, limit, gap)) = self.bound_break_target(source, from) else {
            return Ok(());
        };
        if Some(target) != ice || gap > 0 {
            return Ok(());
        }
        let n = limit.min(amount as usize);
        let payment = self.queue.suspend();
        let r = current(self)?;
        r.open(Window::Break);
        r.focus = Some(source);
        r.breaking = Some(Selection::Rows(BreakRows {
            payment,
            source,
            after: Some(AfterBreak::Done),
            left: n,
            rows: Vec::new(),
            exact: false,
            optional: true,
            end_only: false,
        }));
        Ok(())
    }
}

pub(super) fn pump(g: &mut Game, uid: Uid, cost: i16, n: i16) -> Result<()> {
    bound_pump(g, uid, uid, cost, n)
}

/// A payment may itself trigger a response. A suspended activation owns
/// its receipt and, if selected together, only the originally signed rows.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PaidActivation {
    pub(super) source: Uid,
    effect: PaidEffect,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    boost: Option<BoostOwner>,
    pub(super) plan: Option<super::Batch>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
enum PaidEffect {
    Pump(i16, Option<crate::EventRef>),
    // Already charged by saves predating bound printed selections.
    Break { count: BreakLimit, alternate: bool },
    GripBreak,
    Encounter(PaidInteraction),
    RunPump(i16, Option<crate::EventRef>),
    BreakFee(Box<BreakFee>),
}

impl PaidEffect {
    fn pump(g: &Game, uid: Uid, from: Uid, amount: i16, payment: Option<crate::EventRef>) -> Self {
        if uid != from && pumps::printed_run_pump(g, from) {
            Self::RunPump(amount, payment)
        } else {
            Self::Pump(amount, payment)
        }
    }
}

impl Game {
    /// A cost reaction can offer the Runner another purchase before a
    /// paid ability lowers the current ice's strength. Only count the
    /// instruction that would still apply on resumption.
    pub(crate) fn pending_weakening(&self) -> i64 {
        self.current_instructions()
            .filter_map(|(_, task)| {
                let crate::effects::Task::PaidActivation(paid) = task else {
                    return None;
                };
                let PaidEffect::Encounter(effect) = &paid.effect else {
                    return None;
                };
                let Instruction::Weaken(n) = effect.instruction else {
                    return None;
                };
                let ice = self.piece(effect.ice)?;
                (effect.is_current(self) && !self.cannot_lower(ice)).then_some(i64::from(n))
            })
            .sum()
    }

    /// The rows outlive a displaced encounter until its window closes.
    /// A deferred payment must still address a live face, including when a
    /// card accessed from a hidden zone moved during a cost reaction.
    pub(super) fn interaction_target(&self, ice: Uid) -> Option<&Piece> {
        let run = self.run.as_ref()?;
        if run.phase != Window::EncounterIce
            || run.ice != Some(ice)
            || run.traversal_redirect().is_some()
        {
            return None;
        }
        if run.temporary_ice().is_some() {
            run.physical_ice(self)?;
        }
        self.piece(ice).filter(|p| p.rezzed)
    }

    pub(crate) fn printed_ability_locks(
        &self,
    ) -> impl Iterator<Item = (crate::Source, trace7_cards::ice::PrintedAbilityLock)> + '_ {
        self.turn_effects
            .printed_ice_locks
            .iter()
            .filter_map(|&source| Some((source, definition(source.print)?.ice?.paid_lock?)))
    }

    pub fn printed_ability_lock(
        &self,
        ice: &Piece,
    ) -> Option<(crate::Source, trace7_cards::ice::PrintedAbilityLock)> {
        self.printed_ability_locks()
            .find(|(_, rule)| self.ice_has_type(ice, rule.subtype))
    }

    fn grip_break_available(&self, source: Uid) -> bool {
        self.interaction_target(source).is_some_and(|p| {
            self.printed_ability_lock(p).is_none()
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::BreakWithGrip))
        }) && !self.silenced_by_host(source)
            && self.interface_rows(source, false).next().is_some()
    }

    /// The grip prompt suspends an activation on the current ice. Reject
    /// a stale selection before committing a private card to the heap.
    pub(crate) fn validate_grip_break(&self, source: Uid) -> Result<()> {
        if let Some((_, crate::effects::Task::PaidActivation(paid))) =
            self.current_instructions().next()
            && paid.source == source
            && matches!(paid.effect, PaidEffect::GripBreak)
            && paid
                .plan
                .as_ref()
                .is_none_or(|plan| plan.pending_grip_break(self, source))
            && self.side == Side::Runner
            && !self.runner.hand.is_empty()
            && self.grip_break_available(source)
        {
            return Ok(());
        }
        Err("Invalid grip break payment")
    }

    /// The pending payment is still identifiable to older readers until
    /// the private choice is committed. Bind the effect to this encounter
    /// before the selected card's trash reactions can displace it.
    pub(crate) fn commit_grip_break(&mut self, source: Uid) -> Result<()> {
        self.validate_grip_break(source)?;
        let selection = PaidInteraction::selection(self, BreakLimit::Fixed(1), false)?;
        let Some(paid) = self.paid_activation_mut(self.before_top()) else {
            return Err("Missing grip break payment");
        };
        paid.effect = PaidEffect::Encounter(selection);
        Ok(())
    }
}

impl PaidActivation {
    pub(super) fn bind_run_owner(&mut self, id: RunOwner) {
        match &mut self.effect {
            PaidEffect::Encounter(paid) => paid.bind_run_owner(id),
            PaidEffect::BreakFee(fee) => fee.bind_run_owner(id),
            _ => {}
        }
    }

    pub(crate) fn payment_receipt(&self) -> Option<crate::EventRef> {
        match &self.effect {
            PaidEffect::Pump(_, receipt) | PaidEffect::RunPump(_, receipt) => *receipt,
            _ => None,
        }
    }

    fn finish(
        g: &mut Game,
        checkpoint: Boundary,
        source: Uid,
        effect: PaidEffect,
        boost: Option<BoostOwner>,
    ) -> Result<()> {
        let paid = Self {
            source,
            effect,
            boost,
            plan: None,
        };
        checkpoint.finish(g, paid, Self::resume, |paid| {
            crate::effects::Task::PaidActivation(Box::new(paid))
        })
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        let uid = self.source;
        let mut plan = self.plan;
        match self.effect {
            PaidEffect::Pump(amount, receipt) | PaidEffect::RunPump(amount, receipt) => {
                let run_long = matches!(self.effect, PaidEffect::RunPump(..));
                if !g.paid_boost(uid, amount, receipt, self.boost, run_long)? {
                    return Ok(());
                }
            }
            PaidEffect::BreakFee(fee) => {
                // A payment reaction can move the ice or end the run. The
                // base cost stands even if the fee can no longer be paid.
                if !fee.valid(g, plan.as_ref()) || crate::pay::ability(g, uid) < fee.cost {
                    return Ok(());
                }
                crate::pay::break_fee(g, fee)?;
            }
            PaidEffect::Encounter(paid) => {
                if !paid.is_current(g) {
                    if paid.owner.is_live(g)
                        && let Instruction::BoundSelection { after, .. } = paid.instruction
                    {
                        return finish_ability(g, uid, bound_follow_up(g, uid, after), false);
                    }
                    return Ok(());
                }
                if let Instruction::Select(count) | Instruction::BoundSelection { count, .. } =
                    paid.instruction
                {
                    plan = plan.and_then(|p| p.paid_rows(g, count));
                }
                paid.resolve(g, uid)?;
            }
            PaidEffect::GripBreak => {
                // Saves made during a trash reaction before the paid
                // instruction was bound separately from the grip prompt.
                if !g.grip_break_available(uid) {
                    return Ok(());
                }
                let count = BreakLimit::Fixed(1);
                plan = plan.and_then(|p| p.paid_rows(g, count));
                select(g, uid, count)?;
            }
            PaidEffect::Break { count, alternate } => {
                if g.run
                    .as_ref()
                    .and_then(|r| r.ice)
                    .filter(|&ice| plan.as_ref().is_none_or(|p| p.targets(ice)))
                    .and_then(|ice| g.interaction_target(ice))
                    .is_none()
                {
                    return Ok(());
                }
                plan = plan.and_then(|p| p.paid_rows(g, count));
                printed_break(g, uid, count, alternate, None)?;
            }
        }
        if let Some(plan) = plan {
            plan.resume_paid(g)?;
        }
        Ok(())
    }
}

/// A printed BoostSelf has its own standalone payment even when the host
/// also has a counter- or stealth-funded pump.
fn granted_pump(g: &mut Game, uid: Uid, from: Uid, cost: i16, amount: i16) -> Result<()> {
    let owner = BoostOwner::for_pump(g, uid, from)?;
    let checkpoint = g.before_cost();
    let debit = crate::pay::ability_payment(g, uid, cost, false)?;
    let effect = PaidEffect::pump(g, uid, from, amount, debit);
    PaidActivation::finish(g, checkpoint, uid, effect, Some(owner))
}

pub(super) fn bound_pump(g: &mut Game, uid: Uid, from: Uid, cost: i16, n: i16) -> Result<()> {
    if let Some(terms) = g.manual_interface(from, true) {
        return super::interface::activate_with(g, uid, true, terms);
    }
    if g.piece(from)
        .and_then(|p| definition(p.id))
        .is_some_and(|text| {
            text.modifiers
                .iter()
                .any(|m| matches!(m, Modifier::BoostAndBreak { .. }))
        })
    {
        if cost > 0 {
            return g.pay_combined_boost(uid, from, cost, n);
        }
        let fee = g.run_breaker_tax();
        return crate::runner::interrupt(
            g,
            crate::runner::Pending::CombinedPump {
                source: uid,
                from,
                fee,
            },
        );
    }
    if let Some(p) = g.piece(from)
        && let Some(text) = definition(p.id)
        && text
            .modifiers
            .iter()
            .any(|m| matches!(m, Modifier::MixedStealthPump { .. }))
    {
        if cost > 0 {
            return g.pay_mixed_boost(uid, from, cost, n);
        }
        return crate::runner::interrupt(
            g,
            crate::runner::Pending::VariablePump { source: uid, from },
        );
    }
    let owner = BoostOwner::for_pump(g, uid, from)?;
    let checkpoint = g.before_cost();
    let payment = if let Some(text) = g.piece(from).and_then(|p| definition(p.id)?.breaker)
        && text.pump.counter().is_some()
    {
        match text.pump {
            Pump::Power(_) => g.spend_power_for(uid, 1, None)?,
            Pump::Virus(_) => {
                use crate::runner::virus::{Debit, Then, debit};
                match debit(g, uid, 1, Then::Done)? {
                    Debit::Paid(receipt) => receipt,
                    Debit::Choose(payment) => {
                        // Park the ordinary paid instruction below the prompt,
                        // just as for a break waiting on its last counter.
                        let paid = PaidActivation {
                            source: uid,
                            effect: PaidEffect::pump(g, uid, from, n, None),
                            boost: Some(owner),
                            plan: None,
                        };
                        checkpoint.defer(g, crate::effects::Task::PaidActivation(Box::new(paid)));
                        g.passed = false;
                        record_program_use(g, uid);
                        return payment.choose_for_pump(g, checkpoint);
                    }
                }
            }
            _ => return Err("Invalid counter source"),
        }
    } else if super::stealth_cost(
        g,
        &Action::Encounter(Choice::Pump {
            uid: from,
            cost,
            amount: n,
        }),
    )
    .is_some()
    {
        let debit = crate::pay::ability_payment(g, uid, cost, true)?;
        if n < 0 {
            current(g)?.weakened -= n;
            g.passed = false;
            return Ok(());
        }
        debit
    } else if uid != from {
        // Copies have always recorded an ability debit. Keep the same
        // receipt as a paid BoostSelf while using the recipient's accounts.
        crate::pay::ability_payment(g, uid, cost, false)?
    } else {
        crate::pay::pump(g, uid, cost, n)?
    };
    g.passed = false;
    record_program_use(g, uid);
    PaidActivation::finish(
        g,
        checkpoint,
        uid,
        PaidEffect::pump(g, uid, from, n, payment),
        Some(owner),
    )
}

impl Game {
    /// Bind the physical debit to the pump waiting at this cost checkpoint.
    /// Its source and timing must still be valid before spending a counter.
    pub(crate) fn pay_virus_pump(
        &mut self,
        source: Uid,
        holder: Uid,
        checkpoint: &Boundary,
    ) -> Result<()> {
        use crate::effects::Task;
        let Some((_, Task::PaidActivation(paid))) = self
            .current_instructions()
            .find(|(i, _)| *i == checkpoint.depth())
        else {
            return Err("Missing pending pump");
        };
        if paid.source != source
            || !paid.boost.is_some_and(|owner| owner.current(self, source))
            || !matches!(
                paid.effect,
                PaidEffect::Pump(_, None) | PaidEffect::RunPump(_, None)
            )
        {
            return Err("Invalid pending pump");
        }
        let receipt = self.change_virus_for(holder, -1, None)?;
        let Some(paid) = self.paid_activation_mut(*checkpoint) else {
            return Err("Missing pending pump");
        };
        match &mut paid.effect {
            PaidEffect::Pump(_, parent) | PaidEffect::RunPump(_, parent) => *parent = receipt,
            _ => return Err("Invalid pending pump"),
        }
        Ok(())
    }

    pub(crate) fn attached_modifier(&self, uid: Uid, rule: Modifier) -> bool {
        self.rig.iter().any(|p| {
            p.faceup
                && p.host == Some(uid)
                && !self.suppressed(p.uid)
                && definition(p.id).is_some_and(|d| d.modifiers.contains(&rule))
        })
    }

    pub(crate) fn expire_pump(&mut self, uid: Uid) {
        let retains_run = self.attached_modifier(uid, Modifier::HostRetainsBoost);
        self.detach_pump(uid, retains_run);
        if !retains_run && let Some(run) = self.run.as_mut() {
            run.including_suspended(|r| {
                if let Some(owner) = r.active.owned_mut() {
                    owner.retained_boosts.retain(|&(p, _)| p != uid);
                }
            });
        }
    }
}

#[cfg(test)]
pub(crate) fn apply_boost(g: &mut Game, uid: Uid, n: i16) {
    g.paid_boost(uid, n, None, None, false).unwrap();
}

fn measure_boost<T>(
    g: &mut Game,
    uid: Uid,
    n: i16,
    payment: Option<crate::EventRef>,
    change: impl FnOnce(&mut Game) -> T,
) -> T {
    // Compute strength while both copies are public, before the encounter
    // expires. Background evaluations have no journal and need no snapshots.
    let before = if n > 0
        && g.activity.is_some()
        && let Some(ice) = g
            .run
            .as_ref()
            .filter(|r| r.phase == Window::EncounterIce)
            .and_then(|r| r.ice)
            .and_then(|id| g.public_piece(id))
            .filter(|p| p.rezzed)
        && let Some(p) = g.rig.iter().find(|p| p.uid == uid && p.faceup)
        && let Some(from) = strength(g, uid)
    {
        Some((
            crate::Source::from(p),
            crate::Source::from(ice),
            from,
            g.pump_can_help(p),
        ))
    } else {
        None
    };
    let result = change(g);
    if let Some((source, ice, from, can_break)) = before
        && let Some(to) = strength(g, uid).filter(|to| *to > from)
    {
        let matched =
            strength(g, ice.uid).filter(|&target| can_break && from < target && to >= target);
        g.during_event(payment, |g| {
            g.record_occurrence(crate::Occurrence::Boost {
                source,
                ice,
                from,
                to,
                matched,
            });
        });
    }
    result
}

/// A pass, redirect and run end all retire the same encounter layer.
/// Long boosts still belong to this run until its reactions close.
pub(super) fn retain_run_boosts(g: &mut Game) -> Result<()> {
    g.end_pump_encounter(active(g)?.encounter_owner());
    let bonuses = std::mem::take(&mut current(g)?.allowances.encounter_bonus);
    for (uid, n) in bonuses {
        if g.attached_modifier(uid, Modifier::HostRetainsBoost) {
            current(g)?.run_effects_mut().retained_boosts.push((uid, n));
        }
    }
    let mut boosts = std::mem::take(&mut current(g)?.boosts);
    boosts.retain(|&(uid, n)| match g.pump_retention(uid) {
        Some(Retention::Independent) => true,
        Some(Retention::Attachment) => {
            if let Some(run) = g.run.as_mut() {
                run.run_effects_mut().retained_boosts.push((uid, n));
            }
            false
        }
        None => false,
    });
    current(g)?.boosts = boosts;
    Ok(())
}

impl Game {
    /// The one retained row can already be broken. Compute the remaining
    /// printed and total costs once for the entire menu.
    pub fn break_exceptions(&self, uid: Uid) -> impl Iterator<Item = usize> + '_ {
        let limits = self.break_limits(uid);
        let rows = self.run.as_ref().map_or(&[][..], |r| &r.subs[..]);
        let total = rows.iter().filter(|s| live(s)).count();
        let printed = rows.iter().filter(|s| !s.granted && live(s)).count();
        rows.iter().enumerate().filter_map(move |(i, row)| {
            let count = total - usize::from(live(row));
            let printed = printed - usize::from(!row.granted && live(row));
            (count > 0 && count <= limits.total && printed <= limits.printed).then_some(i)
        })
    }

    /// A shortcut can name an exception before paying, but the instruction
    /// only announces rows once the trash and its reactions have settled.
    fn paid_break_except(&mut self, source: Uid, intent: RowId) -> Result<()> {
        let run = active(self)?;
        if let Some(i) = run.row_index(intent)
            && self.break_exceptions(source).any(|except| except == i)
        {
            return self.announce_except(source, i);
        }
        let (first, ambiguous) = {
            let mut choices = self.break_exceptions(source);
            let Some(first) = choices.next() else {
                return Ok(());
            };
            // Two spent rows both mean "break all remaining rows".
            let ambiguous = choices.any(|i| live(&run.subs[first]) || live(&run.subs[i]));
            (first, ambiguous)
        };
        if !ambiguous {
            return self.announce_except(source, first);
        }
        let payment = self.queue.suspend();
        let run = current(self)?;
        run.open(Window::Break);
        // The choice concerns the public ice. The trashed source may
        // already have moved to a private zone during its cost reactions.
        run.focus = run.ice;
        run.breaking = Some(Selection::Keep {
            keep: source,
            payment,
        });
        Ok(())
    }

    fn announce_except(&mut self, source: Uid, except: usize) -> Result<()> {
        let mut indices = Vec::new();
        let mut printed = 0;
        let run = current(self)?;
        let no_end = run.subroutine_end_prevented();
        for (i, row) in run.subs.iter_mut().enumerate() {
            if i != except && live(row) {
                break_row(row, source, no_end);
                indices.push(i);
                printed += usize::from(!row.granted);
            }
        }
        after_activation(self, source, AfterBreak::Done, indices, printed)
    }
}

fn break_row(row: &mut Sub, uid: Uid, no_end: bool) {
    row.retired_breaker = false;
    row.broken = true;
    row.no_end = no_end;
    row.by = Some(uid);
}

pub(super) fn select_ending(g: &mut Game, source: Uid) -> Result<()> {
    let (first, only) = {
        let mut eligible = g.interface_rows(source, true);
        let Some(first) = eligible.next() else {
            return Ok(());
        };
        (first, eligible.next().is_none())
    };
    let payment = g.queue.suspend();
    let r = current(g)?;
    r.open(Window::Break);
    r.focus = Some(source);
    r.breaking = Some(Selection::Rows(BreakRows {
        payment,
        source,
        after: Some(AfterBreak::Done),
        left: 1,
        rows: Vec::new(),
        exact: false,
        optional: false,
        end_only: true,
    }));
    if only {
        select_row(g, Some(first))
    } else {
        Ok(())
    }
}

pub(crate) fn select(g: &mut Game, source: Uid, limit: BreakLimit) -> Result<()> {
    let count = limit.capacity(active(g)?.subs.len());
    let exact = matches!(limit, BreakLimit::Fixed(2..))
        && g.piece(source)
            .and_then(|p| breaker(g, p.id))
            .is_some_and(|b| b.fixed_batch);
    select_rows(g, source, count, exact, AfterBreak::Done)
}

fn select_rows(
    g: &mut Game,
    source: Uid,
    count: usize,
    exact: bool,
    after: AfterBreak,
) -> Result<()> {
    let limits = g.break_limits(source);
    let left = count.min(limits.total);
    let payment = g.queue.suspend();
    let r = current(g)?;
    let no_end = r.subroutine_end_prevented();
    let mut choices = r
        .subs
        .iter_mut()
        .enumerate()
        .filter(|(_, s)| limits.eligible(s));
    // A payment reaction can remove the final eligible row before the
    // Runner gets a choice. Keep the debit and finish the paid ability.
    let Some((i, first)) = choices.next() else {
        return finish_ability(g, source, after, false);
    };
    // Exact purchases must use all paid rows if possible. A signed plan
    // has already checked each target, but an open choice can have fewer.
    if choices.next().is_none() {
        break_row(first, source, no_end);
        let printed = usize::from(!first.granted);
        return after_activation(g, source, after, vec![i], printed);
    }
    r.open(Window::Break);
    r.focus = Some(source);
    r.breaking = Some(Selection::Rows(BreakRows {
        payment,
        source,
        after: Some(after),
        left,
        rows: Vec::with_capacity(left),
        exact,
        optional: false,
        end_only: false,
    }));
    Ok(())
}

pub(super) fn rows(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let Some(Selection::Rows(selection)) = &r.breaking else {
        if let Some(uid) = r.paid_exception() {
            out.extend(
                g.break_exceptions(uid)
                    .map(|i| Action::Encounter(Choice::KeepPaid(i))),
            );
        }
        return;
    };
    let limits = g.break_limits(selection.source);
    for (i, s) in r.subs.iter().enumerate() {
        if limits.eligible(s) && (!selection.end_only || g.end_run_subroutine(i)) {
            out.push(Action::Encounter(Choice::Sub(i)));
        }
    }
    if (selection.optional || !selection.rows.is_empty()) && !selection.exact {
        out.push(Action::Encounter(Choice::Done));
    }
}

fn select_row(g: &mut Game, index: Option<usize>) -> Result<()> {
    let r = current(g)?;
    let Some(Selection::Rows(mut selection)) = r.breaking.take() else {
        return Err("No paid selection");
    };
    if let Some(i) = index {
        let no_end = r.subroutine_end_prevented();
        let row = r
            .subs
            .get_mut(i)
            .filter(|s| live(s))
            .ok_or("Invalid subroutine")?;
        break_row(row, selection.source, no_end);
        selection.left -= 1;
        selection.rows.push(row.id);
        if selection.left > 0 {
            let limits = g.break_limits(selection.source);
            let r = current(g)?;
            let mut remaining = r.subs.iter_mut().filter(|s| limits.eligible(s));
            if let Some(next) = remaining.next() {
                if selection.exact && remaining.next().is_none() {
                    break_row(next, selection.source, no_end);
                    selection.rows.push(next.id);
                } else {
                    r.breaking = Some(Selection::Rows(selection));
                    return Ok(());
                }
            }
        }
    } else if selection.optional && selection.rows.is_empty() {
        current(g)?.open(Window::EncounterIce);
        return Ok(());
    } else if selection.rows.is_empty() || selection.exact {
        return Err("Choose a subroutine first");
    }
    let r = current(g)?;
    r.open(Window::EncounterIce);
    let mut indices = Vec::with_capacity(selection.rows.len());
    let mut printed = 0;
    for row in selection.rows {
        if let Some(i) = r.row_index(row)
            && r.subs[i].broken
            && r.subs[i].by == Some(selection.source)
        {
            indices.push(i);
            printed += usize::from(!r.subs[i].granted);
        }
    }
    g.queue.resume(selection.payment);
    let after = bound_follow_up(g, selection.source, selection.after);
    after_activation(g, selection.source, after, indices, printed)
}

fn pay_break(g: &mut Game, source: Uid, cost: i16) -> Result<()> {
    crate::pay::ability_pay_for(g, source, cost, crate::PaymentReason::Break)?;
    if cost > 0 && g.activity.is_some() {
        g.queue.paid_break(source, cost.unsigned_abs());
    }
    Ok(())
}

/// Bind the target and selection before a credit, counter or trash payment
/// can interrupt the activation. Only legacy paid saves omit the charge.
fn printed_break(
    g: &mut Game,
    uid: Uid,
    count: BreakLimit,
    alternate: bool,
    charge: Option<i16>,
) -> Result<()> {
    let printed = if alternate {
        None
    } else {
        Some(
            g.piece(uid)
                .and_then(|p| breaker(g, p.id))
                .ok_or("Missing breaker")?,
        )
    };
    let selection = if let Some(b) = printed {
        PaidInteraction::printed(g, uid, count, b)?
    } else {
        PaidInteraction::selection(g, count, false)?
    };
    let payment = printed.map_or(BreakPayment::Credits, |b| b.payment);
    let fee = cost::credits(charge.unwrap_or(0), |g, amount| {
        if charge.is_some() {
            pay_break(g, uid, amount)?;
        }
        if printed.is_some() {
            record_program_use(g, uid);
        }
        Ok(())
    });
    selection.pay_interface(g, uid, payment, fee)
}

pub(super) fn per_row(
    g: &mut Game,
    uid: Uid,
    from: Uid,
    index: usize,
    cost: i16,
    count: usize,
) -> Result<()> {
    use trace7_cards::ability::AdditionalCost;
    let id = g.piece(from).ok_or("Missing interface")?.id;
    let Some(extra) = g.per_row_cost(uid, from, index) else {
        return Err("Missing variable break");
    };
    let selection = PaidInteraction::selection(g, BreakLimit::Fixed(count), true)?;
    let fee = cost::credits(cost, |g, n| pay_break(g, uid, n));
    let checkpoint = match extra {
        AdditionalCost::Power { count, .. } => {
            fee.and(cost::debit(|g| g.spend_power(uid, count))).pay(g)?
        }
        AdditionalCost::OncePerRun => {
            let caller = fee.pay(g)?;
            current(g)?.mark_used(uid);
            caller
        }
        AdditionalCost::FlipHostedCopy => fee
            .and(cost::debit(|g| {
                let copy = g
                    .hosted
                    .iter_mut()
                    .find(|p| p.host == Some(uid) && p.faceup && p.id == id)
                    .ok_or("No faceup hosted copy")?;
                copy.faceup = false;
                g.record_occurrence(crate::Occurrence::HostedCopyPaid);
                Ok(())
            }))
            .pay(g)?,
    };
    selection.finish(g, checkpoint, uid)
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (EncounterIce, Encounter(Choice::Interface(uid))) => {
            super::interface::activate(g, uid, false)?
        }
        (EncounterIce, Encounter(Choice::KeepSub { uid, except })) => {
            let run = active(g)?;
            let ice = run.ice.ok_or("Missing ice")?;
            let except = run.row_id(except).ok_or("Missing subroutine")?;
            PaidInteraction::new(run, ice, Instruction::BreakExcept(except)).enqueue(g, uid, None);
            g.trash_for_ability(uid)?;
        }
        (
            EncounterIce,
            Encounter(Choice::PerRow {
                uid,
                index,
                cost,
                count,
            }),
        ) => {
            per_row(g, uid, uid, index, cost, count)?;
        }
        (EncounterIce, Encounter(Choice::Alternate { uid, cost })) => {
            printed_break(g, uid, BreakLimit::Fixed(1), true, Some(cost))?;
        }
        (EncounterIce, Encounter(Choice::Break { uid, cost, count })) => {
            printed_break(g, uid, count, false, Some(cost))?;
        }
        (EncounterIce, Encounter(Choice::ClickBreak(cost))) => {
            let (uid, d) = ice(g)?;
            let paid = PaidInteraction::new(
                active(g)?,
                uid,
                Instruction::Select(BreakLimit::Fixed(usize::from(d.break_count))),
            );
            let checkpoint = g.before_cost();
            g.pay_break_clicks(uid, cost)?;
            let text = g
                .piece(uid)
                .and_then(|p| definition(p.id))
                .ok_or("Missing ice")?;
            for modifier in text.modifiers {
                if let Modifier::NextClickOnClickBreak(n) = modifier {
                    g.change_next_clicks(i16::from(*n))?;
                }
            }
            // A reaction to losing the click sees the unbroken rows.
            // Carry this activation and any selected batch through it.
            paid.finish(g, checkpoint, uid)?;
        }
        (EncounterIce, Encounter(Choice::GripBreak)) => {
            let (uid, _) = ice(g)?;
            g.queue.push(crate::effects::Task::PaidActivation(Box::new(
                PaidActivation {
                    source: uid,
                    effect: PaidEffect::GripBreak,
                    boost: None,
                    plan: None,
                },
            )));
            g.ask(
                crate::Side::Runner,
                crate::Side::Corp,
                uid,
                crate::Effect::Corp(trace7_cards::CorpEffect::Orders(
                    trace7_cards::Orders::TrashGripToBreak,
                )),
            )?;
        }
        (EncounterIce, Encounter(Choice::CreditBreak(cost))) => {
            let (uid, _) = ice(g)?;
            let selection = PaidInteraction::selection(g, BreakLimit::Fixed(1), false)?;
            let checkpoint = g.before_cost();
            crate::pay::demand_for(g, cost, crate::PaymentReason::Break)?;
            g.queue.paid_break(uid, cost.unsigned_abs());
            selection.finish(g, checkpoint, uid)?;
        }
        (EncounterIce, Action::Ability { uid, index }) => ability(g, uid, index)?,
        (Break, Encounter(Choice::KeepPaid(index))) => {
            let run = current(g)?;
            let Some(Selection::Keep { keep, payment }) = run.breaking.take() else {
                return Err("No paid exception");
            };
            run.open(Window::EncounterIce);
            g.queue.resume(payment);
            g.announce_except(keep, index)?;
        }
        (Break, Encounter(Choice::Sub(index))) => select_row(g, Some(index))?,
        (Break, Encounter(Choice::Done)) => select_row(g, None)?,
        _ => return Err("Invalid break action"),
    }
    Ok(())
}

/// A guard or per-row toll can suspend the break. The rows belong to one
/// encounter, whereas the rest of the ability can still affect its run.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BreakResolution {
    encounter: EncounterOwner,
    after: AfterBreak,
}

impl Game {
    /// Old checkpoints parked just an ice and a row below the trash
    /// reactions. Bind the owning frame on import, before play can move on.
    pub(super) fn bind_paid_exceptions(&mut self, binding: crate::state::Binding) {
        use crate::effects::Task;
        for (index, task) in binding.tasks(&mut self.queue).enumerate() {
            let Task::BreakExcept {
                source,
                ice,
                except,
            } = *task
            else {
                continue;
            };
            let Some(run) = owner::queued_run(self.run.as_ref(), index) else {
                continue;
            };
            let mut paid = PaidInteraction::new(run, ice, Instruction::BreakExcept(except));
            paid.encounter = run.queued_encounter(index);
            *task = paid.task(source, None);
        }
    }

    pub fn has_paid_exception(&self) -> bool {
        std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref())
            .flat_map(Run::break_selections)
            .any(|selection| matches!(selection, Selection::Keep { .. }))
            || self.queue.iter().any(|task| {
                matches!(task,
                    crate::effects::Task::PaidActivation(paid)
                        if matches!(paid.effect, PaidEffect::Encounter(PaidInteraction {
                            instruction: Instruction::BreakExcept(_), ..
                        }))
                )
            })
    }

    /// An older checkpoint reader assumes that any delayed trash has
    /// already been registered and cannot recover a copied instruction.
    /// Require the new reader only while this state is actually pending.
    pub fn has_bound_break(&self) -> bool {
        use crate::effects::Task;
        std::iter::successors(self.run.as_ref(), |r| r.suspended.as_deref())
            .flat_map(Run::break_selections)
            .any(|selection| matches!(selection, Selection::Rows(s) if s.after.is_some()))
            || self.queue.iter().any(|task| match task {
                Task::ConfirmBreak { resolution, .. } | Task::ReportBreak { resolution, .. } => {
                    resolution.is_some()
                }
                Task::PaidActivation(paid) => {
                    matches!(&paid.effect, PaidEffect::Encounter(p) if p.has_follow_up())
                }
                _ => false,
            })
            || matches!(&self.runner_pending, Some(crate::runner::Pending::SpendVirus(p)) if p.has_bound_break())
    }
}

impl BreakResolution {
    /// Older guards identify only the physical ice. New guards also own
    /// the encounter that announced these exact rows.
    pub(crate) fn can_confirm(g: &Game, ice: Uid, resolution: Option<Self>) -> bool {
        g.interaction_target(ice).is_some() && resolution.is_none_or(|r| r.encounter.is_current(g))
    }

    fn finish(self, g: &mut Game, source: Uid, broke_any: bool) -> Result<()> {
        if self.encounter.owner.is_live(g) {
            finish_ability(g, source, self.after, broke_any)?;
        }
        Ok(())
    }
}

/// A single paid activation may break multiple rows, including a batch
/// with an early Done. A full break buys one activation per printed batch.
fn after_activation(
    g: &mut Game,
    source: Uid,
    after: AfterBreak,
    indices: Vec<usize>,
    printed: usize,
) -> Result<()> {
    if !indices.is_empty() {
        let ice = active(g)?.ice;
        let guards = ice
            .and_then(|id| g.piece(id))
            .map(|ice| {
                g.servers
                    .iter()
                    .filter(|s| s.ice.iter().any(|p| p.uid == ice.uid))
                    .flat_map(crate::Server::non_ice)
                    .filter(|p| {
                        !g.suppressed(p.uid)
                            && definition(p.id).is_some_and(|d| {
                                d.modifiers.iter().any(|m|
                    matches!(m,Modifier::ProtectBreakHere(ty) if g.ice_has_type(ice,ty)))
                            })
                    })
                    .map(|p| p.uid)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        if let Some(ice) = ice
            && !guards.is_empty()
        {
            let run = current(g)?;
            let mut rows = Vec::with_capacity(indices.len());
            for index in indices {
                let row = &mut run.subs[index];
                rows.push(row.id);
                row.broken = false;
                row.no_end = false;
                row.by = None;
            }
            let encounter = run.encounter_owner();
            g.queue.push(crate::effects::Task::ConfirmBreak {
                ice,
                source,
                rows,
                resolution: Some(BreakResolution { encounter, after }),
            });
            return g.queue_guards(guards);
        }
    }
    charge_and_report(g, source, after, indices, printed)
}

pub(crate) fn confirm_break(
    g: &mut Game,
    ice: Uid,
    source: Uid,
    rows: Vec<RowId>,
    resolution: Option<BreakResolution>,
) -> Result<()> {
    if !BreakResolution::can_confirm(g, ice, resolution) {
        return resolution.map_or(Ok(()), |r| r.finish(g, source, false));
    }
    let run = current(g)?;
    let mut indices = Vec::with_capacity(rows.len());
    let mut printed = 0;
    let no_end = run.subroutine_end_prevented();
    for id in rows {
        if let Some(index) = run.row_index(id)
            && let Some(s) = run.subs.get_mut(index).filter(|s| live(s))
        {
            break_row(s, source, no_end);
            indices.push(index);
            printed += usize::from(!s.granted);
        }
    }
    let after = bound_follow_up(g, source, resolution.map(|r| r.after));
    charge_and_report(g, source, after, indices, printed)
}

// Older saves carried only the paying source. They already enrolled delayed
// self-trash. Never bind that cost to a new installation, or guess which of
// several hosted breakers supplied an old copied ability.
fn bound_follow_up(g: &Game, source: Uid, after: Option<AfterBreak>) -> AfterBreak {
    after.unwrap_or_else(|| {
        let Some(piece) = g.piece(source) else {
            return AfterBreak::Done;
        };
        definition(piece.id)
            .and_then(|d| d.breaker)
            .filter(|b| !b.trash_after_run())
            .map_or(AfterBreak::Done, |b| {
                b.after_break.bind(piece.installation_id())
            })
    })
}

/// These instructions belong to the paid activation. Only an explicit
/// condition in its text depends on the number of surviving targets.
fn finish_ability(g: &mut Game, source: Uid, after: AfterBreak, broke_any: bool) -> Result<()> {
    match after {
        AfterBreak::PreventAccess => current(g)?.break_history_mut().no_access = true,
        AfterBreak::TrashAfterRun(program) => {
            if program.in_rig(g).is_some() {
                current(g)?.defer_trash(source, program.uid, None);
            }
        }
        AfterBreak::OfferBothDrawIfBroken if broke_any => {
            g.effects(Side::Runner, source, &[crate::Effect::OfferBothDraw(None)])?
        }
        AfterBreak::OfferBothDrawIfBroken | AfterBreak::Done => {}
    }
    Ok(())
}

fn charge_and_report(
    g: &mut Game,
    source: Uid,
    after: AfterBreak,
    indices: Vec<usize>,
    printed: usize,
) -> Result<()> {
    let Some(broken) = NonZeroUsize::new(indices.len()) else {
        return finish_ability(g, source, after, false);
    };
    if let Some(ice) = active(g)?.ice
        && g.activity.is_some()
    {
        // A break may immediately move the breaker or ICE. Capture the
        // settled rows and physical copies before notifying any observers.
        let source = g
            .queue
            .source(source)
            .or_else(|| g.piece(source).map(Into::into))
            .ok_or("Missing breaker")?;
        let (paid, clicks) = g.queue.take_break_price(source);
        let r = active(g)?;
        let target = g.piece(ice).ok_or("Missing ice")?.into();
        let rows = indices.iter().map(|&i| r.subs[i].id).collect();
        let broken = g.record_occurrence(crate::Occurrence::Broken {
            source,
            ice: target,
            rows,
            indices,
            paid,
            clicks,
            live: r.subs.iter().filter(|s| live(s)).count(),
            full: r.subs.iter().all(|s| s.broken),
        });
        if paid > 0 {
            g.settle_payment(crate::PaymentReason::Break, broken);
        }
    }
    let resolution = BreakResolution {
        encounter: active(g)?.encounter_owner(),
        after,
    };
    if let Some((agenda, fee)) = active(g)?.run_effects().grip_fee {
        let n = broken
            .get()
            .checked_mul(usize::from(fee))
            .ok_or("Grip cost limit")?;
        g.queue.push(crate::effects::Task::ReportBreak {
            source,
            broken,
            printed,
            resolution: Some(resolution),
        });
        return g.effects(
            Side::Corp,
            agenda,
            &[crate::Effect::RunnerPile(
                trace7_cards::selection::RunnerPile::RunToll(n),
            )],
        );
    }
    report_break(g, source, broken, printed, Some(resolution))
}

pub(crate) fn report_break(
    g: &mut Game,
    source: Uid,
    broken: NonZeroUsize,
    printed: usize,
    resolution: Option<BreakResolution>,
) -> Result<()> {
    let resolution = match resolution {
        Some(r) => r,
        None => BreakResolution {
            encounter: active(g)?.encounter_owner(),
            after: bound_follow_up(g, source, None),
        },
    };
    if resolution.encounter.is_current(g) {
        notify_break(g, source, broken, printed)?;
    }
    resolution.finish(g, source, true)
}

fn notify_break(g: &mut Game, source: Uid, broken: NonZeroUsize, printed: usize) -> Result<()> {
    let broken = broken.get();
    if g.piece(source)
        .is_some_and(|p| p.id.card().has_subtype("icebreaker"))
    {
        let used = &mut current(g)?.run_effects_mut().used_breakers;
        if !used.contains(&source) {
            used.push(source);
        }
    }
    // Every partial break can trigger additional breaks, including one paid
    // for by hardware or the Runner identity instead of an icebreaker.
    if active(g)?.subs.iter().any(live) {
        crate::runner::notify_on(g, Event::PartialBreak, active(g)?.ice)?;
    }
    if let Some(ice) = active(g)?.ice {
        g.trigger_rezzed_roots(Event::Break)?;
        if g.is_tagged() {
            let income: Vec<_> = g
                .server(&active(g)?.server)
                .into_iter()
                .flat_map(crate::Server::non_ice)
                .filter(|p| p.rezzed && !g.suppressed(p.uid))
                .filter_map(|p| {
                    trace7_cards::definition(p.id)?
                        .modifiers
                        .iter()
                        .find_map(|m| match m {
                            trace7_cards::Modifier::TaggedBreakIncomeHere(n) => {
                                let count = i16::try_from(broken).unwrap_or(i16::MAX);
                                Some((p.uid, n.saturating_mul(count)))
                            }
                            _ => None,
                        })
                })
                .collect();
            for (source, gain) in income {
                g.income_from(source, gain)?;
            }
        }
        if g.runner_state.this_turn.weak_break != Some(g.serial)
            && strength(g, ice).is_some_and(|n| n <= 0)
        {
            g.runner_state.this_turn.weak_break = Some(g.serial);
            crate::runner::notify_on(g, Event::FirstWeakBreak, Some(ice))?;
        }
        // An ice's per-row reactions and the Runner's final-break reactions
        // are simultaneous. Stage the inactive side first on the stack. Each
        // earned reaction still needs a live source when it resolves.
        let queue_rows = |g: &mut Game| {
            for (event, count) in [
                (Event::EachBreak, broken),
                (Event::EachPrintedBreak, printed),
            ] {
                if count > 0 && g.piece(ice).is_some_and(|p| g.matches_trigger(p, event)) {
                    for _ in 0..count {
                        g.queue_instructions(
                            event,
                            Some(source),
                            vec![crate::triggers::CorpInstruction::new(ice, event)],
                        );
                    }
                }
            }
        };
        if g.active == Side::Runner {
            queue_rows(g);
        }
        let first = !std::mem::replace(&mut current(g)?.allowances.activated, true);
        if !crate::resource::full_break(g, first.then_some(ice))? && first {
            crate::runner::notify_host(g, Event::FirstHostBreak, ice)?;
        }
        if g.active == Side::Corp {
            queue_rows(g);
        }
    }
    if g.piece(source)
        .is_some_and(|p| g.matches_trigger(p, Event::Break))
    {
        let ice = active(g)?.ice;
        g.trigger_on(source, Event::Break, ice)?;
    }
    Ok(())
}

impl Game {
    /// Both the offer and a later resolution use the same live threshold.
    /// A cost can interrupt the activation and change the answer.
    pub fn power_derez_threshold(&self, target: Uid) -> Option<i16> {
        if !self.can_derez(target) {
            return None;
        }
        strength(self, target).map(|n| n.max(0))
    }

    pub(crate) fn resolve_power_derez(
        &mut self,
        source: Uid,
        grantor: Uid,
        target: Uid,
        index: usize,
        spent: i16,
    ) -> Result<()> {
        let p = self.piece(source).ok_or("Missing tool")?;
        let Some(Interaction::DerezForPower { cost, after, .. }) =
            super::granted::ability(self, source, grantor, index).and_then(|a| a.encounter())
        else {
            return Err("Missing encounter ability");
        };
        if !(0..=p.power).contains(&spent) || active(self)?.ice != Some(target) {
            return Err("Invalid power quantity");
        }
        let handle = self.piece(target).ok_or("Missing ice")?.handle;
        let paid = PaidInteraction::new(
            active(self)?,
            target,
            Instruction::CheckPower { handle, spent },
        );
        // Keep the final effects below the paid interaction. If the cost
        // ends the encounter, they still apply to the original activation.
        self.effects(Side::Runner, source, after)?;
        // X is paid while the source is still installed. Trashing it
        // clears any unspent balance and can interrupt before the check.
        cost::linked(
            self,
            |g| g.spend_power_for(source, spent, None),
            |g, checkpoint| {
                g.effects(Side::Runner, source, cost)?;
                paid.finish(g, checkpoint, source)
            },
        )
    }
}

fn ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let ability = g
        .piece(uid)
        .and_then(|p| g.printed_ability(p, index))
        .map(|text| text.ability)
        .ok_or("Missing paid ability")?;
    bound_ability(g, uid, uid, index, ability)
}

pub(super) fn bound_ability(
    g: &mut Game,
    uid: Uid,
    grantor: Uid,
    index: usize,
    ability: &'static trace7_cards::Ability,
) -> Result<()> {
    let (target, _) = ice(g)?;
    let serial = g.serial;
    let p = g.piece_mut(uid).ok_or("Missing tool")?;
    let interaction = ability.encounter().ok_or("Expected an encounter ability")?;
    if ability.once {
        p.used = Some(serial);
    }
    // The host pays for its own increase. Keep the same recipient,
    // duration and payment receipt as an ordinary granted pump.
    if let (Cost::Pay(cost), Interaction::BoostSelf(amount)) = (ability.cost, interaction) {
        return granted_pump(g, uid, grantor, cost, amount);
    }
    let source = crate::Source::from(&*p);
    let paid = PaidInteraction::bind(active(g)?, source, target, grantor, index, interaction)?;
    let cost = g.break_ability_cost(ability);
    let checkpoint = g.before_cost();
    match cost {
        Cost::AnyInstalledVirus => {
            return crate::runner::virus::spend_any(
                g,
                uid,
                crate::runner::virus::Then::Ability(paid),
            );
        }
        Cost::Virus(n) => {
            return crate::runner::virus::spend(
                g,
                uid,
                n,
                crate::runner::virus::Then::Ability(paid),
            );
        }
        Cost::Power(n) => {
            g.spend_power(uid, n)?;
            if g.piece(uid).is_some_and(|p| p.power == 0) {
                g.trigger(uid, Event::Emptied)?;
            }
        }
        Cost::Click(n) if ability.break_click_loss().is_some() => g.pay_break_clicks(uid, n)?,
        Cost::Click(n) => g.spend_instruction(Side::Runner, n)?,
        Cost::TakeTags(n) => g.unpreventable_tag(n)?,
        Cost::Pay(n) if matches!(interaction, Interaction::PreventEnd(_)) => {
            let ice = g.public_piece(target).map(Into::into);
            crate::pay::ability_pay_for(
                g,
                uid,
                n,
                crate::PaymentReason::PreventSubroutineEnd { ice },
            )?;
        }
        Cost::Pay(n) => crate::pay::ability_pay(g, uid, n)?,
        Cost::Stealth(n) => crate::pay::stealth_pay(g, uid, n)?,
        Cost::TrashAndPay(n) => {
            let defer = g
                .piece(uid)
                .is_some_and(|p| g.matches_trigger(p, Event::SuccessfulRunAfterActivation));
            cost::credits(n, |g, amount| crate::pay::ability_pay(g, uid, amount))
                .and(cost::debit(|g| g.trash_for_ability(uid)))
                .settle(g)?;
            if defer {
                current(g)?.defer_successful_end(uid);
            }
        }
        _ => return Err("Unexpected encounter cost"),
    }
    paid.finish(g, checkpoint, uid)
}

/// Payment binds the interaction and the encounter. Its instructions still
/// address the current rows when they become imminent, after cost reactions.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(crate) struct PaidInteraction {
    // Keep the four original fields in signing order. The event link is
    // only for older readers and keys. It never establishes ownership.
    #[serde(rename = "run")]
    legacy_run: Option<crate::EventRef>,
    ice: Uid,
    encounter: u16,
    instruction: Instruction,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    owner: RunOwner,
    // Old readers require BreakRow's numeric hint. Carry the actual
    // positional instruction even if the paying card leaves all zones.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    edge: Option<trace7_cards::ability::Edge>,
}

/// Execution only. The card's price, prerequisites and menu callbacks
/// were consumed on activation, before any payment could suspend.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Instruction {
    // Pending purchases saved before granted boosts carried a BoostOwner.
    Boost(i16),
    PreventEnd(crate::Source),
    Infect,
    SwapAdjacent,
    GrantSubtype,
    Sweep,
    // Preserve the old readers' row hint. No row has been announced yet.
    BreakRow(RowId),
    Select(BreakLimit),
    TrashIce,
    DerezPower {
        grantor: Uid,
        index: usize,
    },
    Derez {
        return_source: bool,
    },
    Bypass {
        lose_clicks: bool,
    },
    Weaken(i16),
    BoundSelection {
        count: BreakLimit,
        exact: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        after: Option<AfterBreak>,
    },
    CheckPower {
        handle: u64,
        spent: i16,
    },
    BreakExcept(RowId),
    // Power alone has no observers on the current print, so this resolves
    // inline and the existing target prompt is the first save boundary.
    BoostBreaker {
        amount: i16,
        allow_ai: bool,
    },
}

/// Both edge abilities are unique to their physical resource. Its printed
/// instruction survives self-trash, even in checkpoints that stored only
/// the original row. Never guess between several abilities by menu order.
fn legacy_edge(g: &Game, source: Uid) -> Option<trace7_cards::ability::Edge> {
    let text = definition(g.piece(source)?.id)?;
    let mut edges = text.abilities.iter().filter_map(|a| match a.encounter()? {
        Interaction::BreakEdge(edge) => Some(edge),
        _ => None,
    });
    let edge = edges.next()?;
    edges.next().is_none().then_some(edge)
}

impl PaidInteraction {
    pub(crate) fn has_follow_up(&self) -> bool {
        matches!(
            self.instruction,
            Instruction::BoundSelection { after: Some(_), .. }
        )
    }

    pub(crate) fn bind_run_owner(&mut self, id: RunOwner) {
        self.owner = id;
    }

    fn new(run: &Run, ice: Uid, instruction: Instruction) -> Self {
        let EncounterOwner { owner, encounter } = run.encounter_owner();
        Self {
            legacy_run: run.started,
            ice,
            encounter,
            instruction,
            owner,
            edge: None,
        }
    }

    pub(super) fn selection(g: &Game, count: BreakLimit, exact: bool) -> Result<Self> {
        let run = active(g)?;
        Ok(Self::new(
            run,
            run.ice.ok_or("Missing ice")?,
            Instruction::BoundSelection {
                count,
                exact,
                after: None,
            },
        ))
    }

    pub(super) fn printed(g: &Game, uid: Uid, count: BreakLimit, b: Breaker) -> Result<Self> {
        let exact = b.fixed_batch && matches!(count, BreakLimit::Fixed(2..));
        Self::selection(g, count, exact)?.with_text(g, uid, b)
    }

    fn with_text(mut self, g: &Game, uid: Uid, b: Breaker) -> Result<Self> {
        let Instruction::BoundSelection { after, .. } = &mut self.instruction else {
            return Err("Missing printed break");
        };
        let source = g.piece(uid).ok_or("Missing breaker")?.installation_id();
        let instruction = b.after_break.bind(source);
        *after = (instruction != AfterBreak::Done).then_some(instruction);
        Ok(self)
    }

    fn task(self, source: Uid, plan: Option<super::Batch>) -> crate::effects::Task {
        crate::effects::Task::PaidActivation(Box::new(PaidActivation {
            source,
            effect: PaidEffect::Encounter(self),
            boost: None,
            plan,
        }))
    }

    pub(super) fn enqueue(self, g: &mut Game, source: Uid, plan: Option<super::Batch>) {
        g.queue.push(self.task(source, plan));
    }

    /// The recipient pays the interface cost even when another card grants
    /// the ability. A virus source choice can pause above a fee's reactions.
    pub(super) fn pay_interface(
        self,
        g: &mut Game,
        uid: Uid,
        payment: BreakPayment,
        fee: cost::Cost<impl FnOnce(&mut Game) -> Result<()>>,
    ) -> Result<()> {
        let checkpoint = match payment {
            BreakPayment::Credits => fee.pay(g)?,
            BreakPayment::OncePerEncounter => {
                let caller = fee.pay(g)?;
                let r = current(g)?;
                if r.allowances.used.contains(&uid) {
                    return Err("Already used this encounter.");
                }
                r.allowances.used.push(uid);
                caller
            }
            BreakPayment::Power(n) => fee.and(cost::debit(|g| g.spend_power(uid, n))).pay(g)?,
            BreakPayment::TrashSelf => fee.and(cost::debit(|g| g.trash_for_ability(uid))).pay(g)?,
            BreakPayment::Virus(n) => {
                use crate::runner::virus::{Then, spend};
                // A standalone choice carries its signed paid instruction.
                // For a compound price the collector owns that return.
                return fee.finish_with(g, |g, caller| {
                    if caller.settled(g) {
                        return spend(g, uid, n, Then::Ability(self));
                    }
                    spend(g, uid, n, Then::Done)?;
                    self.finish(g, caller, uid)
                });
            }
        };
        self.finish(g, checkpoint, uid)
    }

    fn bind(
        run: &Run,
        source: crate::Source,
        ice: Uid,
        grantor: Uid,
        index: usize,
        interaction: Interaction,
    ) -> Result<Self> {
        let instruction = match interaction {
            Interaction::BoostBreaker { amount, allow_ai } => {
                Instruction::BoostBreaker { amount, allow_ai }
            }
            Interaction::BoostSelf(_) => return Err("Expected a paid pump"),
            Interaction::PreventEnd(_) => Instruction::PreventEnd(source),
            Interaction::Infect(_) => Instruction::Infect,
            Interaction::SwapAdjacent(_) => Instruction::SwapAdjacent,
            Interaction::GrantSubtype => Instruction::GrantSubtype,
            Interaction::PerRow(_) => return Err("Missing break count"),
            Interaction::BreakExcept => return Err("Missing exception"),
            Interaction::Sweep => Instruction::Sweep,
            Interaction::BreakEdge(edge) => {
                let row = edge
                    .index(run.subs.len())
                    .and_then(|i| run.row_id(i))
                    .ok_or("No subroutines")?;
                let mut paid = Self::new(run, ice, Instruction::BreakRow(row));
                paid.edge = Some(edge);
                return Ok(paid);
            }
            Interaction::ManualBreak(_) => Instruction::Select(BreakLimit::Fixed(1)),
            Interaction::BreakType { count, .. } | Interaction::Break { count, .. } => {
                Instruction::Select(BreakLimit::Fixed(usize::from(count)))
            }
            Interaction::Interface(limit) => Instruction::Select(limit),
            Interaction::TrashIce { .. } => Instruction::TrashIce,
            Interaction::DerezForPower { .. } => Instruction::DerezPower { grantor, index },
            Interaction::Derez(_) | Interaction::DerezAfterFullBreak => Instruction::Derez {
                return_source: false,
            },
            Interaction::ReturnAfterFullBreak(_) => Instruction::Derez {
                return_source: true,
            },
            Interaction::Bypass { lose_clicks, .. } => Instruction::Bypass { lose_clicks },
            Interaction::Weaken(n) | Interaction::WeakenIfStrong(n) => Instruction::Weaken(n),
        };
        Ok(Self::new(run, ice, instruction))
    }

    fn is_current(&self, g: &Game) -> bool {
        let encounter = EncounterOwner {
            owner: self.owner,
            encounter: self.encounter,
        };
        encounter.is_current(g) && g.interaction_target(self.ice).is_some()
    }

    pub(crate) fn finish(self, g: &mut Game, checkpoint: Boundary, source: Uid) -> Result<()> {
        PaidActivation::finish(g, checkpoint, source, PaidEffect::Encounter(self), None)
    }

    fn resolve(self, g: &mut Game, uid: Uid) -> Result<()> {
        let target = self.ice;
        match self.instruction {
            Instruction::Boost(n) => {
                g.paid_boost(uid, n, None, None, false)?;
            }
            Instruction::BoostBreaker { amount, allow_ai } => {
                if g.boost_targets(allow_ai).next().is_none() {
                    return Ok(());
                }
                return crate::runner::interrupt(
                    g,
                    crate::runner::Pending::BoostBreaker {
                        source: uid,
                        unpaid_power: 0,
                        amount,
                        allow_ai,
                    },
                );
            }
            Instruction::PreventEnd(source) => current(g)?.no_end = Some(source),
            Instruction::Infect => g.change_virus(target, 1)?,
            Instruction::SwapAdjacent => {
                if g.encounter_neighbors().next().is_none() {
                    return Ok(());
                }
                return crate::runner::interrupt(
                    g,
                    crate::runner::Pending::SwapAdjacent {
                        source: uid,
                        ice: target,
                    },
                );
            }
            Instruction::GrantSubtype => {
                return crate::runner::interrupt(
                    g,
                    crate::runner::Pending::ChooseSubtype {
                        source: uid,
                        ice: target,
                    },
                );
            }
            Instruction::Sweep => {
                let mut limits = g.break_limits(uid);
                let mut indices = Vec::new();
                let mut printed = 0;
                let run = current(g)?;
                let no_end = run.subroutine_end_prevented();
                for (i, row) in run.subs.iter_mut().enumerate() {
                    if limits.eligible(row) {
                        break_row(row, uid, no_end);
                        limits.total -= 1;
                        indices.push(i);
                        if !row.granted {
                            limits.printed -= 1;
                            printed += 1;
                        }
                    }
                }
                after_activation(g, uid, AfterBreak::Done, indices, printed)?;
            }
            Instruction::BreakExcept(intent) => g.paid_break_except(uid, intent)?,
            Instruction::BreakRow(hint) => {
                // CR 9.5.7. A self-trash pays for "first" or "last". A
                // cost reaction can change which row occupies that position.
                // Only the subsequent guard window fixes the actual RowId.
                let edge = self.edge.or_else(|| legacy_edge(g, uid));
                let limits = g.break_limits(uid);
                let r = current(g)?;
                let index = match edge {
                    Some(edge) => edge.index(r.subs.len()),
                    None => r.row_index(hint),
                };
                let Some(index) = index else {
                    return Ok(());
                };
                let no_end = r.subroutine_end_prevented();
                let row = &mut r.subs[index];
                if limits.eligible(row) {
                    break_row(row, uid, no_end);
                    let printed = usize::from(!row.granted);
                    after_activation(g, uid, AfterBreak::Done, vec![index], printed)?;
                }
            }
            Instruction::Select(n) => select(g, uid, n)?,
            Instruction::BoundSelection {
                count,
                exact,
                after,
            } => {
                let allowed = count.capacity(active(g)?.subs.len());
                let after = bound_follow_up(g, uid, after);
                select_rows(g, uid, allowed, exact, after)?;
            }
            Instruction::TrashIce => g.trash_encountered_ice()?,
            Instruction::DerezPower { grantor, index } => {
                crate::runner::interrupt(
                    g,
                    crate::runner::Pending::DerezPower {
                        source: uid,
                        grantor,
                        target,
                        index,
                    },
                )?;
            }
            Instruction::CheckPower { handle, spent } => {
                let Some(ice) = g.piece(target).filter(|p| p.handle == handle) else {
                    return Ok(());
                };
                let met = g.power_derez_threshold(target).is_some_and(|n| spent >= n);
                let check = g.record_occurrence(crate::Occurrence::PowerCheck {
                    target: crate::Source::from(ice),
                    spent,
                    met,
                });
                if met {
                    g.during_event(check, |g| g.derez_by(Side::Runner, target))?;
                    current(g)?.open(Window::Displaced);
                }
            }
            Instruction::Derez { return_source } => {
                if return_source {
                    g.return_to_hand(uid)?;
                }
                if g.can_derez(target) {
                    g.derez_by(crate::Side::Runner, target)?;
                    current(g)?.open(Window::Displaced);
                }
            }
            Instruction::Bypass { lose_clicks } => {
                super::bypass_encounter(g, target, None)?;
                if lose_clicks {
                    g.lose_clicks(Side::Runner, g.runner.clicks)?;
                }
            }
            Instruction::Weaken(n) => {
                current(g)?.weakened += n;
                g.record_weakening(target, uid, n);
            }
        }
        Ok(())
    }
}
