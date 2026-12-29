//! A Runner pass carries only the public opportunities actually declined.
//! Activation IDs are physical, target order does not matter, and the
//! mandatory draw changes the expected hand size without exposing a card.
use super::{
    Action, Corp, Game, Modifier, PaidWindow, PassCoverage, Phase, Runner, counters, definition,
    priority,
};
use serde::{Deserialize, Serialize};

/// Track an explicit Runner decline through discard, the mandatory draw,
/// and the Corp's next clicks. Compare the actual opportunities and public
/// threats, never the contents of HQ or R&D.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct ResponsePass {
    abilities: Vec<(u64, usize)>,
    targets: Vec<(u64, [i16; 5])>,
    active_corp: Vec<u64>,
    hq_after_draw: usize,
    grip: usize,
    stack: usize,
    #[serde(default)]
    top: Option<u32>,
    credits: [i16; 2],
    core: u8,
    tags: u16,
    waived: bool,
    #[serde(default)]
    held: Vec<(u64, u64, i16)>,
    #[serde(default)]
    draw: bool,
    #[serde(default)]
    remove_tag: bool,
    #[serde(default)]
    credit_gap: Option<u16>,
    #[serde(default)]
    first_draw_used: bool,
    #[serde(default)]
    tag_removal_used: bool,
    #[serde(default)]
    after_action: bool,
    #[serde(default)]
    scored: bool,
    #[serde(default)]
    revealed: bool,
}

impl ResponsePass {
    pub(super) fn quote(g: &Game, actions: &[Action], before_draw: bool) -> Option<Self> {
        let mut abilities = Vec::new();
        let mut draw = false;
        let mut remove_tag = false;
        let mut credit_gap = None;
        let mut held = Vec::new();
        let mut top = None;
        for action in actions {
            match *action {
                Action::Ability { uid, index } => {
                    let card = g.piece(uid)?;
                    let ability = g.printed_ability(card, index)?.ability;
                    // Discard covers opted-in end-of-turn responses and
                    // installers which also merit the next start window.
                    // The active player's paid menu is deliberately broader.
                    let window = if g.active == Runner {
                        match ability.pass_coverage {
                            Some(PassCoverage::BeforeDraw | PassCoverage::TagRemoval) => {
                                PaidWindow::End
                            }
                            Some(PassCoverage::Counters | PassCoverage::EmergencyCredits)
                            | None => continue,
                            Some(_) => PaidWindow::Start,
                        }
                    } else {
                        PaidWindow::Response
                    };
                    if !priority::smart_ability(g, uid, index, window) {
                        continue;
                    }
                    match ability.pass_coverage? {
                        PassCoverage::StackInstall | PassCoverage::ProgramTrade => (),
                        PassCoverage::TopInstall => top = Some(g.runner_state.stack.changes),
                        PassCoverage::Counters => return None,
                        PassCoverage::HostedInstall => {
                            let cost = match ability.cost {
                                trace7_cards::Cost::Pay(n) => n,
                                _ => return None,
                            };
                            held.extend(
                                crate::runner::holding::install_offers(g, card, cost)
                                    .map(|(p, fee)| (card.handle, p.handle, fee)),
                            );
                        }
                        PassCoverage::BeforeDraw => draw = true,
                        PassCoverage::TagRemoval => remove_tag = true,
                        PassCoverage::EmergencyCredits => {
                            credit_gap = Some(g.emergency_credit_shortfall()?)
                        }
                    }
                    abilities.push((card.handle, index));
                }
                Action::Continue => (),
                Action::Encounter(c)
                    if !priority::smart_interaction(g, c, PaidWindow::Response) =>
                {
                    ()
                }
                _ => return None,
            }
        }
        if abilities.is_empty() {
            return None;
        }
        abilities.sort_unstable();
        held.sort_unstable();
        let mut targets = crate::runner::active(g)
            .chain(
                g.runner
                    .discard
                    .iter()
                    .filter(|p| p.id.card().kind == crate::Kind::Program),
            )
            .map(|p| (p.handle, counters(p)))
            .collect::<Vec<_>>();
        targets.sort_unstable();
        let mut active_corp = g.corp_sources().map(|p| p.handle).collect::<Vec<_>>();
        active_corp.sort_unstable();
        Some(Self {
            abilities,
            targets,
            active_corp,
            hq_after_draw: g.corp.hand.len() + usize::from(before_draw),
            grip: g.runner.hand.len(),
            stack: g.runner.deck.len(),
            top,
            credits: [g.corp.credits, g.runner.credits],
            core: g.runner.core,
            tags: g.runner.tags,
            waived: g.trashed_program(),
            held,
            draw,
            remove_tag,
            credit_gap,
            first_draw_used: g.runner_state.drew == Some(g.serial)
                && g.first_draw_filter().is_some(),
            tag_removal_used: g.removed_tag
                && !g.suppressed(g.corp.identity.uid)
                && definition(g.corp.identity.id).is_some_and(|d| {
                    d.triggers
                        .iter()
                        .any(|t| t.on == trace7_cards::Event::FirstTagRemoved)
                }),
            after_action: false,
            scored: g.active == Corp && g.scored_this_turn,
            revealed: !g.revealed.is_empty(),
        })
    }
}

impl Game {
    pub(crate) fn remember_response(&mut self) {
        let discard = self.active == Runner && self.phase == Phase::End;
        if self.side != Runner
            || !(discard
                || self.active == Corp && matches!(self.phase, Phase::Start | Phase::Response))
        {
            return;
        }
        let mut offers = Vec::new();
        self.paid(Runner, &mut offers);
        let Some(mut quote) = ResponsePass::quote(self, &offers, self.phase != Phase::Response)
        else {
            self.response_pass = None;
            return;
        };
        if discard && self.install_discount_resets() {
            self.response_pass = None;
            return;
        }
        quote.after_action = self.phase == Phase::Response;
        self.response_pass = Some(Box::new(quote));
    }

    pub(crate) fn before_corp_play(&mut self) {
        if let Some(pass) = &mut self.response_pass
            && matches!(self.phase, Phase::Action | Phase::Response)
        {
            pass.after_action = true;
            pass.credits[0] = self.corp.credits;
            pass.scored = self.scored_this_turn;
        }
    }

    fn install_discount_resets(&self) -> bool {
        let id = &self.runner.identity;
        (id.used == Some(self.serial) && crate::bonus::printed(id).first_install_discount.is_some())
            || (self.runner_state.installed_program == Some(self.serial)
                && crate::runner::active(self).any(|p| {
                    definition(p.id).is_some_and(|d| {
                        d.modifiers
                            .iter()
                            .any(|m| matches!(m, Modifier::FirstProgramDiscount(_)))
                    })
                }))
    }

    /// The same two abilities can require different commitments after a
    /// credit loss. Compare the publicly payable shortfall on each pass.
    pub(crate) fn emergency_credit_shortfall(&self) -> Option<u16> {
        if self.active != Corp || self.corp.clicks == 0 || self.corp.hand.is_empty() {
            return None;
        }
        let scope = self.pool_scope().ok()?;
        let money = crate::pay::ordinary(self);
        trace7_cards::preventable_damage()
            .iter()
            .filter_map(|&id| {
                let d = definition(id)?;
                let terms = d.timing.preventable_damage?;
                (self.runner.hand.len() < usize::from(terms.amount) + self.extra_damage(terms.kind)
                    && self.corp.credits >= id.card().cost.unwrap_or_default()
                    && scope.has(id)
                    && self.unmet_requirement(d).is_none()
                    && terms.credits > money)
                    .then(|| terms.credits.abs_diff(money))
            })
            .max()
    }

    /// Use only the announced format, public play restrictions and pool.
    /// Identical boards with different hidden hands must offer the same pause.
    fn newly_funded_damage(&self, before: i16, can_draw: bool) -> bool {
        if self.corp.clicks == 0 || self.corp.hand.is_empty() || self.corp.credits <= before {
            return false;
        }
        let Ok(scope) = self.pool_scope() else {
            return true;
        };
        let risk = trace7_cards::eligibility::DamageThreat {
            grip: self.runner.hand.len(),
            effective_tags: self.effective_tags(),
            removable_tags: self.runner.tags,
            scored: self.scored_points,
            can_draw,
        };
        trace7_cards::damage_operations().iter().any(|&id| {
            let cost = id.card().cost.unwrap_or_default();
            if before >= cost || self.corp.credits < cost || !scope.has(id) {
                return false;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            self.unmet_requirement(d).is_none()
                && (d.timing.damage_threat.is_some_and(|check| check(risk))
                    || d.timing.preventable_damage.is_some_and(|terms| {
                        can_draw
                            && risk.grip < usize::from(terms.amount) + self.extra_damage(terms.kind)
                            && crate::pay::ordinary(self) < terms.credits
                    }))
        })
    }

    pub(crate) fn covered_start(&self, offers: &[Action]) -> bool {
        self.active == Corp
            && self.response_pass.is_some()
            && offers.iter().all(|a| match *a {
                Action::Ability { uid, index }
                    if priority::smart_ability(self, uid, index, PaidWindow::Start) =>
                {
                    self.piece(uid)
                        .and_then(|p| self.printed_ability(p, index))
                        .and_then(|text| text.ability.pass_coverage)
                        .is_some_and(|p| {
                            matches!(
                                p,
                                PassCoverage::HostedInstall
                                    | PassCoverage::StackInstall
                                    | PassCoverage::ProgramTrade
                                    | PassCoverage::TopInstall
                            )
                        })
                }
                Action::Ability { .. } | Action::Continue => true,
                Action::Encounter(c) => !priority::smart_interaction(self, c, PaidWindow::Start),
                _ => false,
            })
            && ResponsePass::quote(self, offers, true).as_ref() == self.response_pass.as_deref()
    }

    pub(crate) fn covered_response(&self, offers: &[Action]) -> bool {
        let Some(prior) = self.response_pass.as_deref() else {
            return false;
        };
        let Some(mut now) = ResponsePass::quote(self, offers, false) else {
            return false;
        };
        if prior.after_action {
            if prior.abilities != now.abilities
                || prior.held != now.held
                || prior.credit_gap != now.credit_gap
                || prior.top != now.top
                || prior.waived != now.waived
                || prior.stack != now.stack
            {
                return false;
            }
            return !prior.draw && !prior.remove_tag
                || (now.grip >= prior.grip
                    && now.tags <= prior.tags
                    && (!prior.draw
                        || self.corp.clicks == 0
                        || now.scored == prior.scored && !now.revealed)
                    && !self.newly_funded_damage(prior.credits[0], prior.draw));
        }
        if now.scored || now.revealed {
            return false;
        }
        if !now.draw
            && !now.remove_tag
            && now.credits[0] > prior.credits[0]
            && !self.newly_funded_damage(prior.credits[0], true)
        {
            now.credits[0] = prior.credits[0];
        }
        &now == prior
    }
}
