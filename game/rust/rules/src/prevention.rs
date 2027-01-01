//! A suspended damage batch contains physical IDs and the continuation.
//! Neither card callbacks nor an earlier menu survive a priority change.
use crate::{
    Action, Effect, Event, Game, Phase, Piece, PrintId, Result, Side, Uid, definition,
    effects::Task, pay, run,
};
use serde::{Deserialize, Serialize};
pub mod interrupt;
use trace7_cards::{
    behavior::{Damage, DamageFormula},
    prevention::{Choice, Cost, Facts, Offer, Plan, TrashPart},
};

/// Only mandatory prevention can forbid a damage cost. A continuing effect
/// survives another run this turn, while the current event expires on return.
/// The rig is supplied at quote time so a projected install or removal counts.
#[derive(Clone, Copy, Default, Debug, Hash, PartialEq, Eq)]
pub(crate) struct DamageCosts {
    until_runner_turn: bool,
    during_run: bool,
}

impl DamageCosts {
    pub(crate) fn current(g: &Game) -> Self {
        Self {
            until_runner_turn: g.runner_state.prevent_damage,
            during_run: Self::from_event(g.damage_run_source().map(|p| p.id)),
        }
    }

    fn from_event(source: Option<PrintId>) -> bool {
        source
            .filter(|id| id.card().kind == crate::Kind::Event)
            .and_then(definition)
            .is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::PreventDamageCosts)
            })
    }

    pub(crate) fn next_run(self, source: Option<PrintId>) -> Self {
        Self {
            during_run: Self::from_event(source),
            ..self
        }
    }

    fn blocked(self) -> bool {
        self.until_runner_turn || self.during_run
    }

    pub(crate) fn net_blocked(self, mut active: impl Iterator<Item = PrintId>) -> bool {
        self.blocked()
            || active.any(|id| {
                definition(id).is_some_and(|d| {
                    d.modifiers
                        .contains(&trace7_cards::Modifier::PreventNetDamageCosts)
                })
            })
    }
}

pub(crate) fn attempt_bit(kind: Damage) -> u8 {
    match kind {
        Damage::Net => 1,
        Damage::Meat => 2,
        Damage::Core => 4,
    }
}

/// A prevention effect completes after its costs and their reactions.
/// Preserve the activated copy even if it has left the rig by then.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Receipt {
    pub card: crate::Source,
    pub kind: Damage,
    pub prevented: usize,
    pub remaining: usize,
    /// A pre-hit payment can be made by the opponent of the source's
    /// controller. During a damage window the preventer owns its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buyout: Option<Side>,
}

/// An interrupt's price has been paid, but its effect waits for all
/// payment observers. The parent hit (or encounter) remains unchanged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Paid {
    card: crate::Source,
    effect: Prevention,
    after: Vec<Effect>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
enum Prevention {
    Damage(usize),
    Encounter {
        owner: run::EncounterOwner,
        ice: crate::Source,
    },
}

impl Paid {
    pub(crate) fn resume(self, g: &mut Game) -> Result<()> {
        match self.effect {
            Prevention::Damage(amount) => {
                let receipt = g.reduce_incoming(self.card, amount)?;
                g.record_occurrence(crate::Occurrence::DamagePrevented(receipt));
            }
            Prevention::Encounter { owner, ice } => {
                if owner.is_current(g)
                    && let Some(run) = g.run.as_mut().filter(|r| r.ice == Some(ice.uid))
                {
                    run.encounter_prevented = true;
                    g.record_occurrence(crate::Occurrence::EncounterAbilityPrevented {
                        card: self.card,
                        ice,
                    });
                }
            }
        }
        g.effects(Side::Runner, self.card.uid, &self.after)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) enum After {
    Continue,
    Cost,
    Ice {
        row: trace7_cards::ice::Template,
    },
    MatchingType {
        kind: crate::Kind,
        amount: u8,
    },
    Repeat {
        owner: Side,
        event: Event,
        named: PrintId,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamageSelection {
    pub source: Uid,
    pub cards: Vec<Uid>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Inspection {
    Offer,
    Choose,
    Picked(Uid),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Pending {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inspection: Option<Inspection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<Box<DamageSelection>>,
    pub source: Option<Uid>,
    pub kind: Damage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    formula: Option<DamageFormula>,
    pub initial: usize,
    pub remaining: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    corp_net: Option<bool>,
    /// Pending mandatory increase when the Runner has first priority.
    /// Store the announced amount so a restored interrupt cannot add it twice.
    #[serde(default, skip_serializing_if = "crate::is_default")]
    corp_increase: usize,
    #[serde(default)]
    runner_net: bool,
    /// Preserve the order of a pending source choice when the active-card
    /// traversal changes. Prices and eligibility still come from current rules.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    offered: Vec<Uid>,
    pub(crate) selected: Option<Uid>,
    pub choosing_trash: bool,
    first: bool,
    // Paid interrupts can be offered again if priority returns. Automatic
    // interrupts resolve at most once for the entire incoming hit.
    asked: Vec<Uid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    resolved: Vec<Uid>,
    resume: Phase,
    side: Side,
    after: After,
}

impl Pending {
    pub(crate) fn respondent(&self) -> Side {
        if matches!(
            self.inspection,
            Some(Inspection::Offer | Inspection::Choose)
        ) {
            Side::Corp
        } else {
            Side::Runner
        }
    }

    pub(crate) fn return_to(&self) -> (Phase, Side) {
        (self.resume, self.side)
    }

    fn offer(&self, g: &Game, p: &Piece) -> Option<Offer> {
        if !p.faceup
            || g.suppressed(p.uid)
            || self.asked.contains(&p.uid)
            || self.resolved.contains(&p.uid)
        {
            return None;
        }
        let rule = definition(p.id)?.prevention?;
        let mut offer = rule(Facts {
            kind: self.kind,
            during_run: g.active_run().is_some(),
            first: self.first,
            remaining: self.remaining,
            power: p.power,
            funds: pay::ability(g, p.uid),
            copies: g.rig.iter().filter(|q| q.faceup && q.id == p.id).count(),
            access: self.source.is_some() && self.source == g.accessed_card(),
        })?;
        if !matches!(offer.cost, Cost::PayToKeep(_))
            && offer.choice != Choice::Automatic
            && g.paid_source_disabled(p)
        {
            return None;
        }
        if offer.cost == Cost::TrashProgram
            && !g
                .runner
                .hand
                .iter()
                .any(|p| p.id.card().kind == crate::Kind::Program)
        {
            return None;
        }
        offer.limit = offer.limit.min(self.remaining);
        Some(offer)
    }

    fn sources<'a>(&'a self, g: &'a Game) -> impl Iterator<Item = (Uid, Offer)> + 'a {
        g.rig
            .iter()
            .chain(g.hosted.iter().filter(|p| g.active_condition(p)))
            .chain(g.damage_run_source())
            .filter_map(|p| self.offer(g, p).map(|o| (p.uid, o)))
    }

    /// Quotes only interrupts already offered to the Runner. Selecting
    /// installs to trash as payment is a separate decision.
    pub(crate) fn selection_cost(&self, g: &Game, uid: Uid) -> Option<Cost> {
        if self.selected.is_some() || !self.offered.contains(&uid) {
            return None;
        }
        self.offer(g, g.piece(uid)?).map(|o| o.cost)
    }

    pub fn selection<'a>(&self, g: &'a Game) -> Option<(&'a Piece, Offer)> {
        let uid = self.selected?;
        let p = g
            .rig
            .iter()
            .chain(g.hosted.iter().filter(|p| g.active_condition(p)))
            .chain(g.damage_run_source())
            .find(|p| p.uid == uid)?;
        Some((p, self.offer(g, p)?))
    }

    pub(crate) fn actions(&self, g: &Game) -> Vec<Action> {
        match self.inspection {
            Some(Inspection::Offer) => return vec![Action::Answer(true), Action::Answer(false)],
            Some(Inspection::Choose) => {
                return crate::visibility::hand_choices(g.runner.hand.iter());
            }
            _ => {}
        }
        if let Some(choosing) = &self.selection {
            return g
                .runner
                .hand
                .iter()
                .filter(|p| !choosing.cards.contains(&p.uid))
                .map(|p| Action::Select(p.uid))
                .collect();
        }
        if self.choosing_trash {
            if self
                .selection(g)
                .is_some_and(|(_, o)| o.cost == Cost::TrashProgram)
            {
                return g
                    .runner
                    .hand
                    .iter()
                    .filter(|p| p.id.card().kind == crate::Kind::Program)
                    .map(|p| Action::Select(p.uid))
                    .collect();
            }
            return g.rig.iter().map(|p| Action::Select(p.uid)).collect();
        }
        if self.selected.is_none() {
            return self.offered.iter().copied().map(Action::Select).collect();
        }
        let Some((_, offer)) = self.selection(g) else {
            return vec![];
        };
        match offer.choice {
            Choice::Automatic => vec![],
            Choice::Confirm => vec![Action::Answer(true), Action::Answer(false)],
            Choice::Amount | Choice::TrashAmount => {
                (0..=offer.limit).map(Action::Prevent).collect()
            }
        }
    }

    /// All consumers use the same selected amount, actual debit and
    /// printed instructions. A decline can still prevent a mandatory hit.
    pub fn plan<'a>(&self, g: &'a Game, action: &Action) -> Result<(&'a Piece, Plan)> {
        let (source, offer) = self
            .selection(g)
            .ok_or("Damage prevention no longer available")?;
        let amount = match *action {
            Action::Select(_) if self.choosing_trash => offer.limit,
            Action::Answer(false) if matches!(offer.cost, Cost::PayToKeep(_)) => offer.limit,
            Action::Answer(true) => offer.limit,
            Action::Answer(false) => 0,
            Action::Prevent(n) => n,
            _ => return Err("Invalid damage prevention"),
        };
        Ok((
            source,
            offer.plan(amount, source.power, *action == Action::Answer(true))?,
        ))
    }

    pub(crate) fn price(&self, g: &Game, action: &Action) -> Option<(Uid, i16)> {
        let (p, plan) = self.plan(g, action).ok()?;
        Some((p.uid, plan.credits?))
    }
}

impl Game {
    fn damage_run_source(&self) -> Option<&Piece> {
        let run = self.active_run()?;
        let p = self.piece(run.source?)?;
        (p.id.card().kind == crate::Kind::Event).then_some(p)
    }

    /// Preserve an in-flight ordering without letting a saved picker
    /// invent a copy. A newly applicable source follows surviving offers.
    pub(crate) fn refresh_prevention(&mut self) -> Result<()> {
        let Some(p) = self.prevention.as_deref() else {
            return Ok(());
        };
        if p.selected.is_some() || p.inspection.is_some() || p.selection.is_some() {
            return if p.offered.is_empty() {
                Ok(())
            } else {
                Err("Unexpected prevention sources")
            };
        }
        if p.offered
            .iter()
            .enumerate()
            .any(|(i, uid)| p.offered[..i].contains(uid) || self.piece(*uid).is_none())
        {
            return Err("Invalid offered damage prevention");
        }
        let mut current = p.sources(self).map(|(id, _)| id).collect::<Vec<_>>();
        current.sort_by_key(|id| {
            p.offered
                .iter()
                .position(|old| old == id)
                .unwrap_or(usize::MAX)
        });
        if current.is_empty()
            || current
                .iter()
                .enumerate()
                .any(|(i, id)| current[..i].contains(id))
        {
            return Err("Invalid active damage prevention");
        }
        self.prevention.as_mut().unwrap().offered = current;
        Ok(())
    }

    pub(crate) fn net_damage_cost_blocked(&self) -> bool {
        DamageCosts::current(self).net_blocked(
            self.rig
                .iter()
                .filter(|p| p.faceup && !self.suppressed(p.uid))
                .map(|p| p.id),
        )
    }

    pub(crate) fn damage_cost_blocked(&self) -> bool {
        DamageCosts::current(self).blocked()
    }

    /// Check the additional payment only. An unpreventable instruction in
    /// the body of an effect is still resolved even while costs are blocked.
    pub fn extra_damage_blocked(&self, ability: &trace7_cards::Ability) -> bool {
        ability.extra.is_some_and(|cost| {
            cost.effects.iter().any(|e| match e {
                Effect::DamageCost(Damage::Net, _) => self.net_damage_cost_blocked(),
                Effect::DamageCost(..) => self.damage_cost_blocked(),
                _ => false,
            })
        })
    }

    pub(crate) fn net_after_tags(&mut self, source: Uid, remaining: u8) -> Result<()> {
        if remaining == 0 {
            self.attempted(Damage::Net);
            return Ok(());
        }
        self.damage_from(source, remaining.into(), Damage::Net)
    }
    fn attempted(&mut self, kind: Damage) -> bool {
        let bit = attempt_bit(kind);
        let first = self.runner_state.this_turn.damage_attempts & bit == 0;
        self.runner_state.this_turn.damage_attempts |= bit;
        first
    }

    /// Paying damage as a cost counts as an attempt, but has no interrupts.
    pub(crate) fn damage_cost(&mut self, n: usize, kind: Damage) -> Result<()> {
        if n == 0 {
            return Ok(());
        }
        let first = self.attempted(kind);
        self.apply_damage(Pending {
            source: None,
            kind,
            initial: n,
            formula: None,
            remaining: n,
            corp_net: None,
            corp_increase: 0,
            runner_net: false,
            first,
            asked: Vec::new(),
            offered: Vec::new(),
            resolved: Vec::new(),
            selected: None,
            choosing_trash: false,
            selection: None,
            inspection: None,
            resume: self.phase,
            side: self.side,
            after: After::Cost,
        })
    }

    pub(crate) fn damage_from(&mut self, source: Uid, n: usize, kind: Damage) -> Result<()> {
        self.offer_damage(Some(source), n, kind, After::Continue)
    }

    pub(crate) fn offer_damage(
        &mut self,
        source: Option<Uid>,
        n: usize,
        kind: Damage,
        after: After,
    ) -> Result<()> {
        self.begin_damage(source, n, kind, after, true, None)
    }

    /// Printed unpreventable damage still receives increases and fires
    /// damage reactions. It skips only the prevention window.
    pub(crate) fn unpreventable_damage(&mut self, uid: Uid, n: usize, kind: Damage) -> Result<()> {
        self.begin_damage(Some(uid), n, kind, After::Continue, false, None)
    }

    pub(crate) fn damage_with_bonus(
        &mut self,
        uid: Uid,
        formula: DamageFormula,
        kind: Damage,
    ) -> Result<()> {
        let n = formula
            .base
            .checked_add(formula.bonus)
            .ok_or("Damage overflow")?;
        self.begin_damage(Some(uid), n, kind, After::Continue, true, Some(formula))
    }

    fn begin_damage(
        &mut self,
        source: Option<Uid>,
        n: usize,
        kind: Damage,
        after: After,
        preventable: bool,
        formula: Option<DamageFormula>,
    ) -> Result<()> {
        if n == 0 || self.is_finished() {
            return Ok(());
        }
        if self.prevention.is_some() {
            return Err("Another damage batch is pending");
        }
        let corp = source
            .and_then(|id| self.piece(id))
            .is_none_or(|p| p.id.card().side == Side::Corp);
        // Unpreventable hits and Corp priority include the increase up
        // front. On the Runner's turn the pending hit must still exist
        // after the Runner's interrupts before the Corp can increase it.
        let mut corp_increase = if corp { self.extra_damage(kind) } else { 0 };
        let initial = if !preventable || self.active == Side::Corp {
            n.saturating_add(std::mem::take(&mut corp_increase))
        } else {
            n
        };
        let first = self.attempted(kind);
        let initial = if first && kind == Damage::Core {
            self.current_modifiers().fold(initial, |n, m| match m {
                trace7_cards::Modifier::FirstCoreBonus(extra) => {
                    n.saturating_add(usize::from(extra))
                }
                _ => n,
            })
        } else {
            initial
        };
        let pending = Pending {
            selection: None,
            inspection: None,
            source,
            kind,
            initial,
            formula,
            remaining: if preventable && self.runner_state.prevent_damage {
                0
            } else {
                initial
            },
            corp_increase,
            runner_net: preventable && first && kind == Damage::Net,
            corp_net: (preventable && kind == Damage::Net).then(|| {
                corp && self.active_run_mut().is_some_and(|r| {
                    !std::mem::replace(&mut r.run_effects_mut().first_corp_net, true)
                })
            }),
            first,
            asked: vec![],
            offered: Vec::new(),
            resolved: Vec::new(),
            selected: None,
            choosing_trash: false,
            resume: self.phase,
            side: self.side,
            after,
        };
        if preventable {
            self.continue_prevention(pending)
        } else {
            self.apply_damage(pending)
        }
    }

    fn stop_prevention(&mut self, pending: Pending) {
        self.side = pending.respondent();
        self.phase = Phase::Choice;
        self.prevention = Some(Box::new(pending));
    }

    /// Resume after all Corp reactions to this hit before applying the
    /// remaining damage. A replacement may itself suspend on a new batch.
    fn net_observers(&mut self, mut pending: Pending) -> Result<()> {
        use crate::Event::{BeforeNetDamage, FirstNetDamageHere};
        let first = pending.corp_net.take() == Some(true);
        use crate::triggers::CorpInstruction;
        let mut pending_triggers = Vec::new();
        for site in &self.servers {
            let here = first && self.active_run().is_some_and(|r| r.server == site.id);
            for p in site.root.iter().filter(|p| p.rezzed) {
                if here && self.matches_trigger(p, FirstNetDamageHere) {
                    pending_triggers.push(CorpInstruction::new(p.uid, FirstNetDamageHere));
                } else if !pending.resolved.contains(&p.uid)
                    && self.matches_trigger(p, BeforeNetDamage)
                {
                    pending_triggers.push(CorpInstruction::new(p.uid, BeforeNetDamage));
                }
            }
        }
        if pending_triggers.is_empty() {
            return self.continue_prevention(pending);
        }
        self.queue.push(Task::Prevent(Box::new(pending)));
        self.queue_instructions(BeforeNetDamage, None, pending_triggers);
        Ok(())
    }

    /// The innermost unresolved hit remains public while another choice,
    /// such as a Corp interrupt or payment, suspends the prevention menu.
    pub fn incoming_damage(&self) -> Option<&Pending> {
        if self.is_finished() {
            return None;
        }
        self.prevention
            .as_deref()
            .or_else(|| interrupt::suspended_hit(self))
    }

    pub fn pending_net(&self) -> usize {
        interrupt::net(self).map_or(0, |(_, hit)| hit.remaining)
    }

    pub(crate) fn prevent_net(&mut self, source: Uid, amount: usize) -> Result<()> {
        let pending = self.net_interrupt_mut().ok_or("No pending net damage")?;
        if pending.remaining == 0 {
            return Err("Damage already prevented");
        }
        let n = amount.min(pending.remaining);
        let ice = pending.source;
        pending.remaining -= n;
        if n > 0 {
            pending.resolved.push(source);
        }
        // A paid interrupt can be used again when the other seat acts.
        // A decline never enters this path. Already resolved automatic
        // interrupts remain consumed for the entire damage batch.
        if n > 0 && pending.remaining > 0 {
            pending.asked.clear();
        }
        let remaining = pending.remaining;
        self.prevent_in_cascade(source, ice, Some((Damage::Net, n)));
        if let Some(card) = self.piece(source).map(crate::Source::from) {
            self.report_prevention(card, Damage::Net, n, remaining);
        }
        Ok(())
    }

    fn report_prevention(
        &mut self,
        card: crate::Source,
        kind: Damage,
        prevented: usize,
        remaining: usize,
    ) {
        if self.activity.is_some() && prevented > 0 {
            self.queue.push(Task::ReportPrevention(Receipt {
                card,
                kind,
                prevented,
                remaining,
                buyout: None,
            }));
        }
    }

    fn suspend_hit(&mut self, mut pending: Pending, uid: Uid) {
        pending.asked.push(uid);
        pending.selected = None;
        pending.choosing_trash = false;
        // Restore this hit under its own cause before entering the interrupt.
        self.queue.push(Task::Prevent(Box::new(pending)));
    }

    fn reduce_incoming(&mut self, card: crate::Source, prevented: usize) -> Result<Receipt> {
        let pending = self.paid_damage_mut().ok_or("Missing damage window")?;
        pending.remaining = pending
            .remaining
            .checked_sub(prevented)
            .ok_or("Damage already prevented")?;
        // A partial prevention is an intervention. Reoffer the other
        // player's declined interrupts without replaying a resolved copy
        // or a first-hit replacement.
        if pending.kind == Damage::Net && pending.remaining > 0 {
            pending.corp_net.get_or_insert(false);
        }
        let (kind, remaining, source) = (pending.kind, pending.remaining, pending.source);
        self.prevent_in_cascade(card.uid, source, Some((kind, prevented)));
        Ok(Receipt {
            card,
            kind,
            prevented,
            remaining,
            buyout: None,
        })
    }

    fn prevent_before_retention(&mut self, card: crate::Source, amount: usize) -> Result<()> {
        let receipt = self.reduce_incoming(card, amount)?;
        self.report_prevention(card, receipt.kind, amount, receipt.remaining);
        Ok(())
    }

    pub(crate) fn continue_prevention(&mut self, mut pending: Pending) -> Result<()> {
        if pending.corp_net.is_some() && pending.remaining > 0 && self.active == Side::Corp {
            return self.net_observers(pending);
        }
        if std::mem::take(&mut pending.runner_net) && pending.remaining > 0 {
            let Some(hit) = self.wait_before_net(pending)? else {
                return Ok(());
            };
            pending = hit;
        }
        while pending.remaining > 0 {
            if pending.selected.is_none() {
                let mut sources = pending.sources(self).map(|(uid, _)| uid);
                let Some(first) = sources.next() else { break };
                if let Some(second) = sources.next() {
                    let offered = [first, second].into_iter().chain(sources).collect();
                    pending.offered = offered;
                    self.stop_prevention(pending);
                    return Ok(());
                }
                drop(sources);
                pending.selected = Some(first);
            }
            if let Some((p, offer)) = pending.selection(self)
                && let Cost::PayToKeep(price) = offer.cost
                && pay::ability(self, p.uid) < price
            {
                let card = crate::Source::from(p);
                self.suspend_hit(pending, card.uid);
                self.start_card(card.uid);
                self.prevent_before_retention(card, offer.limit)?;
                return self.trash_by(Side::Runner, card.uid);
            }
            if let Some((p, offer)) = pending.selection(self)
                && offer.choice == Choice::Automatic
            {
                // Automatic interrupts have no payment or nested decision.
                // Finish synchronously, retaining the incoming hit's scope.
                let card = crate::Source::from(p);
                pending.selected = None;
                pending.resolved.push(card.uid);
                pending.remaining -= offer.limit;
                self.prevent_in_cascade(
                    card.uid,
                    pending.source,
                    Some((pending.kind, offer.limit)),
                );
                self.record_interruption(
                    card.uid,
                    crate::Occurrence::DamagePrevented(Receipt {
                        card,
                        kind: pending.kind,
                        prevented: offer.limit,
                        remaining: pending.remaining,
                        buyout: None,
                    }),
                );
                continue;
            }
            self.stop_prevention(pending);
            return Ok(());
        }
        if pending.corp_net.is_some() && pending.remaining > 0 {
            return self.net_observers(pending);
        }
        if pending.remaining > 0 && pending.corp_increase > 0 {
            let increase = std::mem::take(&mut pending.corp_increase);
            pending.remaining = pending.remaining.saturating_add(increase);
            pending.initial = pending.initial.saturating_add(increase);
            pending.asked.clear();
            return self.continue_prevention(pending);
        }
        self.apply_damage(pending)
    }

    fn apply_damage(&mut self, mut pending: Pending) -> Result<()> {
        // Count damage actually suffered after prevention, separately from
        // the first *attempt*. A lethal hit must not reveal the grip.
        if pending.kind == Damage::Net
            && pending.remaining > 0
            && self.runner_state.this_turn.suffered_net != Some(self.serial)
            && definition(self.corp.identity.id).is_some_and(|d| {
                d.modifiers
                    .contains(&trace7_cards::Modifier::ChooseFirstNet)
            })
        {
            self.runner_state.this_turn.suffered_net = Some(self.serial);
            if pending.remaining <= self.runner.hand.len()
                && !self.suppressed(self.corp.identity.uid)
            {
                pending.inspection = Some(Inspection::Offer);
                self.stop_prevention(pending);
                return Ok(());
            }
        }
        let chosen = match pending.inspection {
            Some(Inspection::Picked(uid)) => Some(uid),
            _ => None,
        };
        // All choices are made against the original grip. Only the final
        // selection moves the batch and notifies damage/trash observers.
        if pending.selection.is_none()
            && pending.remaining > usize::from(chosen.is_some())
            && pending.remaining < self.runner.hand.len()
            && let Some(p) = self.rig.iter().find(|p| {
                p.faceup
                    && !self.suppressed(p.uid)
                    && definition(p.id).is_some_and(|d| {
                        d.modifiers.contains(&trace7_cards::Modifier::ChooseDamage)
                    })
            })
        {
            pending.selection = Some(Box::new(DamageSelection {
                source: p.uid,
                cards: chosen.into_iter().collect(),
            }));
            self.stop_prevention(pending);
            return Ok(());
        }
        // Repeat work is queued below damage reactions, even when a reaction
        // itself opens a new decision or causes another damage batch.
        let before = self.boundary();
        // A fully prevented hit still resolves under its original cause.
        // Only suffered damage fires listeners or moves cards out of grip.
        let selected: &[Uid] = pending
            .selection
            .as_ref()
            .map_or(chosen.as_slice(), |selection| &selection.cards);
        // Paying damage is a Runner cost even when a Corp card demands it.
        // Capture the actor before damage can move its source to the heap.
        let owner = pending
            .source
            .and_then(|uid| self.piece(uid))
            .map(|p| p.id.card().side);
        let actor = if matches!(pending.after, After::Cost) {
            Side::Runner
        } else {
            owner.unwrap_or(Side::Corp)
        };
        let (report, hit) = self.suffer_damage_with(
            pending.remaining,
            pending.kind,
            selected,
            pending.formula,
            actor,
        )?;
        if pending.remaining > 0 {
            if self.is_finished() {
                return Ok(());
            }
            if matches!(pending.after, After::Cost) {
                return Ok(());
            }
            if owner == Some(Side::Corp) {
                self.runner_state.this_turn.damaged_by_corp = Some(self.serial);
            }
            if let After::MatchingType { kind, amount } = pending.after
                && report.trashed.iter().any(|id| id.card().kind == kind)
            {
                // A fresh hit follows reactions to the original damage. The
                // queue retains that hit as parent through any interruption.
                let source = pending.source.ok_or("Missing damage source")?;
                self.during_event(hit, |g| {
                    before.defer_effects(g, |g| {
                        g.effects(
                            Side::Corp,
                            source,
                            &[Effect::Damage(pending.kind, amount.into())],
                        )
                    })
                })?;
            }
        }
        match pending.after {
            After::Ice { row } => {
                // Determine the consequence from this hit alone. Resolve
                // the damage reactions before continuing the instruction.
                if let Some(next) = run::damage_outcome(row, &report)?
                    && let Some(r) = &self.run
                {
                    let ice = pending.source.ok_or("Missing ice")?;
                    let owner = r.owner;
                    self.during_event(hit, |g| {
                        before.defer(g, Task::AfterIceDamage { owner, ice, next });
                    });
                }
            }
            After::Repeat {
                owner,
                event,
                named,
            } if report.hit(named) => before.defer(
                self,
                Task::Apply {
                    sibling: None,
                    owner,
                    source: pending.source.ok_or("Missing repeat source")?,
                    subject: None,
                    event: Some(event),
                    effect: Effect::Resolve(event),
                },
            ),
            _ => (),
        }
        Ok(())
    }

    pub(crate) fn answer_prevention(&mut self, action: Action) -> Result<()> {
        let mut pending = *self.prevention.take().ok_or("Missing damage batch")?;
        (self.phase, self.side) = pending.return_to();
        match pending.inspection {
            Some(Inspection::Offer) => {
                let Action::Answer(yes) = action else {
                    return Err("Choose whether to inspect the grip");
                };
                if !yes {
                    pending.inspection = None;
                    return self.apply_damage(pending);
                }
                pending.inspection = Some(Inspection::Choose);
                self.stop_prevention(pending);
                return Ok(());
            }
            Some(Inspection::Choose) => {
                let Action::Select(uid) = action else {
                    return Err("Select a card from the grip");
                };
                if !self.runner.hand.iter().any(|p| p.uid == uid) {
                    return Err("Invalid damage selection");
                }
                pending.inspection = Some(Inspection::Picked(uid));
                return self.apply_damage(pending);
            }
            _ => {}
        }
        if let Some(selection) = &mut pending.selection {
            let Action::Select(uid) = action else {
                return Err("Select a card from the grip");
            };
            if selection.cards.contains(&uid) || !self.runner.hand.iter().any(|p| p.uid == uid) {
                return Err("Invalid damage selection");
            }
            selection.cards.push(uid);
            if selection.cards.len() < pending.remaining {
                self.stop_prevention(pending);
                return Ok(());
            }
            return self.apply_damage(pending);
        }
        if pending.selected.is_none() {
            let Action::Select(uid) = action else {
                return Err("Choose damage prevention");
            };
            if !pending.offered.contains(&uid) {
                return Err("Unavailable damage prevention");
            }
            pending.offered.clear();
            pending.selected = Some(uid);
            return self.continue_prevention(pending);
        }
        let (source, plan) = pending.plan(self, &action)?;
        if action == Action::Answer(true)
            && matches!(plan.cost, Cost::TrashInstalled | Cost::TrashProgram)
        {
            pending.choosing_trash = true;
            self.stop_prevention(pending);
            return Ok(());
        }
        let card = crate::Source::from(source);
        self.suspend_hit(pending, card.uid);
        if plan.amount == 0 {
            return Ok(());
        }
        self.start_card(card.uid);
        // Guru Davinder prevents the damage unconditionally. The following
        // payment is to retain the card, not to prevent the damage.
        if matches!(plan.cost, Cost::PayToKeep(_)) {
            self.prevent_before_retention(card, plan.amount)?;
            return self.pay_prevention(card.uid, &plan, action);
        }
        self.commit_prevention(card, Prevention::Damage(plan.amount), plan, action)
    }

    pub(crate) fn prevent_encounter(
        &mut self,
        uid: Uid,
        power: trace7_cards::prevention::DepletePower,
    ) -> Result<()> {
        let owner = run::EncounterOwner::current(self).ok_or("Missing encounter")?;
        let ice = self
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| self.piece(uid))
            .map(crate::Source::from)
            .ok_or("Missing encounter ice")?;
        let shield = self.piece(uid).ok_or("Missing prevention source")?;
        let plan = power.plan(shield.power)?;
        let card = crate::Source::from(shield);
        self.commit_prevention(
            card,
            Prevention::Encounter { owner, ice },
            plan,
            Action::Answer(true),
        )
    }

    fn commit_prevention(
        &mut self,
        card: crate::Source,
        effect: Prevention,
        plan: Plan,
        action: Action,
    ) -> Result<()> {
        let caller = self.before_cost();
        self.pay_prevention(card.uid, &plan, action)?;
        let paid = Paid {
            card,
            effect,
            after: plan.into_follow_up(),
        };
        caller.finish(self, paid, Paid::resume, |paid| {
            Task::ResolvePrevention(Box::new(paid))
        })
    }

    fn pay_prevention(&mut self, uid: Uid, plan: &Plan, action: Action) -> Result<()> {
        // The queue is LIFO. Payment reactions go above the printed
        // effects, which in turn finish before the damage resumes.
        let on_payment = plan.payment_effects();
        if !on_payment.is_empty() {
            self.effects(Side::Runner, uid, on_payment)?;
        }
        use crate::resolution::cost::{debit, each, optional};
        let price = optional(plan.credits, |g, n| pay::ability_pay(g, uid, n));
        match plan.cost {
            Cost::PayToKeep(_) => {
                if plan.credits.is_none() {
                    self.trash_by(Side::Runner, uid)?;
                } else {
                    price.settle(self)?;
                }
            }
            Cost::Free | Cost::Credits(_) => price.settle(self)?,
            Cost::Power => {
                self.spend_power(
                    uid,
                    u8::try_from(plan.amount).map_err(|_| "Invalid power cost")?,
                )?;
                self.used_hardware(uid)?;
            }
            Cost::TrashBatch(parts) => {
                // Capture payment copies before moving anything. Trash
                // reactions wait on the queue until all costs are paid.
                let grip = self.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
                price
                    .and(each(parts, |g, part| match part {
                        TrashPart::Source => g.trash_for_ability(uid),
                        TrashPart::Grip => g.trash_grip_cost(&grip),
                    }))
                    .settle(self)?;
            }
            Cost::TrashProgram => {
                let Action::Select(target) = action else {
                    return Err("Missing program cost");
                };
                if !self
                    .runner
                    .hand
                    .iter()
                    .any(|p| p.uid == target && p.id.card().kind == crate::Kind::Program)
                {
                    return Err("Invalid program cost");
                }
                self.trash_as_cost(target)?;
            }
            Cost::TrashInstalled => {
                let Action::Select(target) = action else {
                    return Err("Missing trash cost");
                };
                // Heartbeat pays the same printed cost even if the
                // Runner picks Heartbeat itself.
                self.trash_as_cost(target)?;
            }
            Cost::Trash | Cost::TrashAndCredits(_) => {
                price
                    .and(debit(|g| g.trash_for_ability(uid)))
                    .settle(self)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        id,
        test_support::{install, restore, table},
        view::view,
    };
    use Side::{Corp, Runner};

    #[test]
    fn heartbeat_waits_for_the_paid_uninstall_reaction_before_reducing_the_hit() {
        for manual in [false, true] {
            for record in [false, true] {
                let mut g = table();
                g.manual_windows = [manual; 2];
                let guard = install(&mut g, "heartbeat");
                let payment = install(&mut g, "muertos_gang_member");
                let wall = install(&mut g, "ice_wall");
                g.piece_mut(wall).unwrap().rezzed = false;
                let hand = g.runner.hand.len();
                g.damage(2, Damage::Net).unwrap();
                if record {
                    g.begin_recording();
                }
                g.apply(Action::Answer(true)).unwrap();
                g.apply(Action::Select(payment)).unwrap();
                assert!(
                    g.actions().contains(&Action::Select(wall)),
                    "{:?}",
                    g.actions()
                );
                assert!(g.has_corp_continuation());
                assert_eq!(g.runner.discard[0].uid, payment);
                assert_eq!(g.runner.hand.len(), hand);
                assert_eq!(g.incoming_damage().unwrap().remaining, 2);
                assert_eq!(g.pending_net(), 0);
                assert!(g.prevent_net(guard, 1).is_err());
                for seat in [Corp, Runner] {
                    assert_eq!(view(&g, seat, &[])["incomingDamage"]["amount"], 2);
                }
                for mut next in [g.clone(), restore(&g)] {
                    if record {
                        next.begin_recording();
                    }
                    next.apply(Action::Select(wall)).unwrap();
                    assert!(next.piece(wall).unwrap().rezzed);
                    assert_eq!(next.runner.hand.len(), hand - 1);
                    assert_eq!(
                        next.runner
                            .discard
                            .iter()
                            .filter(|p| p.uid == payment)
                            .count(),
                        1
                    );
                    assert!(next.incoming_damage().is_none());
                    assert!(!next.has_corp_continuation());
                    if record {
                        let receipts = next
                            .activity()
                            .events
                            .iter()
                            .filter_map(|e| match &e.fact {
                                crate::Occurrence::DamagePrevented(receipt) => {
                                    Some((receipt.card.uid, receipt.prevented, receipt.remaining))
                                }
                                _ => None,
                            })
                            .collect::<Vec<_>>();
                        assert_eq!(receipts, [(guard, 1, 1)]);
                    }
                }
            }
        }
    }

    #[test]
    fn heartbeat_can_pay_with_itself_or_another_card_without_using_a_trash_ability() {
        let mut g = table();
        g.runner.identity.id = id("armand_geist_walker_tech_lord").unwrap();
        install(&mut g, "tech_trader");
        let guard = install(&mut g, "sacrificial_construct");
        let heartbeat = install(&mut g, "heartbeat");
        let program = install(&mut g, "mimic");
        let (credits, grip) = (g.runner.credits, g.runner.hand.len());
        g.damage(1, Damage::Net).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        for target in [heartbeat, program] {
            let mut branch = restore(&g);
            branch.apply(Action::Select(target)).unwrap();
            assert_eq!(
                (branch.runner.credits, branch.runner.hand.len()),
                (credits, grip)
            );
            assert!(branch.runner.discard.iter().any(|p| p.uid == target));
            assert!(branch.rig.iter().any(|p| p.uid == guard));
            assert!(branch.prevention.is_none());
        }
    }

    #[test]
    fn pending_damage_keeps_the_original_copies_when_active_sources_reorder() {
        let mut g = table();
        let shield = install(&mut g, "airbladex_jsrf_ed");
        let copy = install(&mut g, "airbladex_jsrf_ed");
        g.piece_mut(shield).unwrap().power = 3;
        g.piece_mut(copy).unwrap().power = 2;
        g.apply(Action::Run("hq".into())).unwrap();
        let hand = g.runner.hand.len();
        g.offer_damage(None, 1, Damage::Net, After::Continue)
            .unwrap();
        let choices = [Action::Select(shield), Action::Select(copy)];
        assert_eq!(g.actions(), choices);
        let mut corrupt = g.clone();
        corrupt.prevention.as_mut().unwrap().offered[1] = shield;
        assert!(corrupt.bind("production-rules", ["starter"; 2]).is_err());
        g.rig.reverse();
        let mut g = restore(&g);
        assert_eq!(g.actions(), choices);
        g.apply(Action::Select(copy)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions(), [Action::Prevent(0), Action::Prevent(1)]);
        g.apply(Action::Prevent(1)).unwrap();
        assert_eq!(g.piece(shield).unwrap().power, 3);
        assert_eq!(g.piece(copy).unwrap().power, 1);
        assert_eq!(g.runner.hand.len(), hand);
    }

    #[test]
    fn first_net_choice_survives_restore_and_precedes_the_runners_selection() {
        let mut g = table();
        g.corp.identity.id = id("chronos_protocol_selective_mind_mapping").unwrap();
        install(&mut g, "titanium_ribs");
        g.runner.hand[1].id = id("mimic").unwrap();
        let a = g.runner.hand[0].uid;
        let b = g.runner.hand[1].uid;
        g.runner_state.prevent_damage = true;
        g.damage(1, Damage::Net).unwrap();
        assert!(g.prevention.is_none());
        g.runner_state.prevent_damage = false;
        g.damage(2, Damage::Net).unwrap();
        assert_eq!(g.side, Corp);
        assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
        g.apply(Action::Answer(true)).unwrap();
        let mut g = restore(&g);
        let menu = g.actions();
        assert!(menu.contains(&Action::Select(a)));
        assert_eq!(menu[0], Action::Select(b));
        let v = crate::view::view(&g, Corp, &menu);
        assert_eq!(v["actions"][0]["id"], "mimic");
        assert!(v["actions"][0].get("card").is_none());
        let mut reordered = restore(&g);
        reordered.runner.hand.reverse();
        assert_eq!(menu, reordered.actions());
        assert_eq!(v, crate::view::view(&reordered, Corp, &reordered.actions()));
        assert!(g.observe(Corp, &menu).unwrap() == reordered.observe(Corp, &menu).unwrap());
        g.apply(Action::Select(a)).unwrap();
        assert_eq!(g.side, Runner);
        assert!(!g.actions().contains(&Action::Select(a)));
        g.apply(Action::Select(b)).unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == a));
        assert!(g.runner.discard.iter().any(|p| p.uid == b));
        g.damage(1, Damage::Net).unwrap();
        assert_eq!(g.side, Runner);
        assert!(!g.actions().contains(&Action::Answer(true)));
    }

    #[test]
    fn choosing_damage_keeps_the_grip_intact_until_the_distinct_batch_is_complete() {
        let mut g = table();
        let ribs = install(&mut g, "titanium_ribs");
        let a = g.runner.hand[2].uid;
        let b = g.runner.hand[0].uid;
        let size = g.runner.hand.len();
        g.trigger(ribs, Event::Installed).unwrap();
        g.settle().unwrap();
        g.apply(Action::Select(a)).unwrap();
        let mut g = restore(&g);
        assert!(!g.actions().contains(&Action::Select(a)));
        assert_eq!(g.runner.hand.len(), size);
        g.apply(Action::Select(b)).unwrap();
        assert_eq!(
            g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
            [a, b]
        );
        assert_eq!(g.runner.hand.len(), size - 2);
    }

    #[test]
    fn mandatory_damage_prevention_is_independent_of_the_flat_retention_payment() {
        let mut g = table();
        let source = install(&mut g, "guru_davinder");
        let size = g.runner.hand.len();
        g.runner.credits = 4;
        assert!(g.net_damage_cost_blocked());
        assert!(!g.damage_cost_blocked());
        g.damage(3, Damage::Net).unwrap();
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.credits, 0);
        assert!(g.rig.iter().any(|p| p.uid == source));
        g.damage(3, Damage::Meat).unwrap();
        g.settle().unwrap();
        assert_eq!(g.runner.hand.len(), size);
        assert!(!g.rig.iter().any(|p| p.uid == source));
        assert!(!g.net_damage_cost_blocked());
    }

    #[test]
    fn ordering_prevention_preserves_the_original_batch_and_first_attempt() {
        let mut g = table();
        let suit = install(&mut g, "muresh_bodysuit");
        let plates = install(&mut g, "plascrete_carapace");
        g.piece_mut(plates).unwrap().power = 2;
        let hand = g.runner.hand.len();
        g.damage(3, Damage::Meat).unwrap();
        assert_eq!(g.actions(), [Action::Select(suit), Action::Select(plates)]);
        let mut g = restore(&g);
        g.apply(Action::Select(suit)).unwrap();
        let v = view(&g, Runner, &g.actions());
        assert_eq!(v["incomingDamage"]["amount"], 2);
        assert_eq!(v["incomingDamage"]["prevented"], 1);
        assert_eq!(v["actions"][2]["terms"]["detail"]["key"], "Trash this card");
        assert!(v["actions"][1]["terms"].get("detail").is_none());
        let contract = |g: &Game| serde_json::to_vec(&g.offer_terms(&Action::Prevent(2))).unwrap();
        let accepted = contract(&g);
        let mut spare = restore(&g);
        spare.piece_mut(plates).unwrap().power += 1;
        assert_eq!(g.actions(), spare.actions());
        assert_ne!(
            accepted,
            contract(&spare),
            "the same price no longer trashes the source"
        );
        spare.apply(Action::Prevent(2)).unwrap();
        assert!(spare.rig.iter().any(|p| p.uid == plates && p.power == 1));
        g = restore(&g);
        assert_eq!(accepted, contract(&g));
        g.apply(Action::Prevent(2)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert!(g.runner.discard.iter().any(|p| p.uid == plates));
        g.damage(1, Damage::Meat).unwrap();
        assert_eq!(g.runner.hand.len(), hand - 1);
    }

    #[test]
    fn prevention_amount_controls_both_the_promised_and_resolved_stack_trash() {
        let mut g = table();
        let shield = install(&mut g, "ramujan_reliant_550_bmi");
        let other = install(&mut g, "ramujan_reliant_550_bmi");
        let top = g.runner.deck[..2].iter().map(|p| p.uid).collect::<Vec<_>>();
        g.damage(2, Damage::Core).unwrap();
        g.apply(Action::Select(shield)).unwrap();
        let mut g = restore(&g);
        let v = view(&g, Runner, &g.actions());
        assert!(v["actions"][0].get("terms").is_none());
        for n in [1, 2] {
            let terms = &v["actions"][n]["terms"];
            assert_eq!(terms["cost"]["key"], "Trash this card");
            assert_eq!(terms["detail"]["key"], "Trash {0} from the stack");
            assert_eq!(terms["detail"]["args"]["0"], n);
        }
        let mut declined = restore(&g);
        declined.apply(Action::Prevent(0)).unwrap();
        assert_eq!(declined.runner.deck[0].uid, top[0]);
        assert!(declined.rig.iter().any(|p| p.uid == shield));
        g.apply(Action::Prevent(2)).unwrap();
        let heap = g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>();
        assert_eq!(heap, [shield, top[0], top[1]]);
        assert!(g.rig.iter().any(|p| p.uid == other));
        assert_eq!(g.runner.core, 0);
    }

    #[test]
    fn last_power_triggers_hardware_use_before_the_printed_trash() {
        use crate::Occurrence;
        let mut g = table();
        let shield = install(&mut g, "airbladex_jsrf_ed");
        let observer = install(&mut g, "the_back");
        g.piece_mut(shield).unwrap().power = 1;
        g.apply(Action::Run("hq".into())).unwrap();
        g.damage(1, Damage::Net).unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Prevent(1)).unwrap();
        let events = &g.activity().events;
        let reward = events.iter().position(|e| matches!(e.fact, Occurrence::Counter {card, delta: 1, ..} if card.uid == observer)).unwrap();
        let trash = events
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Trash {card, ..} if card.uid == shield))
            .unwrap();
        let prevented = events
            .iter()
            .position(|e| matches!(e.fact, Occurrence::DamagePrevented(_)))
            .unwrap();
        assert!(reward < trash && trash < prevented);
    }

    #[test]
    fn a_prevention_payment_finishes_rig_protection_and_trash_reactions_before_losing_the_pool() {
        use crate::{Occurrence, runner::Choice};
        for print in ["sacrificial_clone", "reboot_sacrificial_clone"] {
            let mut g = table();
            let source = install(&mut g, print);
            let hardware = install(&mut g, "akamatsu_mem_chip");
            let resource = install(&mut g, "daily_casts");
            let program = install(&mut g, "cache");
            let virtual_card = install(&mut g, "ice_carver");
            let protector = install(&mut g, "sacrificial_construct");
            g.runner.tags = 2;
            g.runner.hand[0].id = id("strike_fund").unwrap();
            g.damage(9, Damage::Meat).unwrap();
            let mut declined = restore(&g);
            declined.apply(Action::Answer(false)).unwrap();
            assert_eq!(declined.winner, Some(Corp));
            assert!(declined.rig.iter().any(|p| p.uid == source));

            g.begin_recording();
            g.apply(Action::Answer(true)).unwrap();
            // The cost cannot be protected. All other targeted copies are
            // still in place while protection is offered.
            assert_eq!(g.runner.discard[0].uid, source);
            let payment = g
                .activity()
                .events
                .iter()
                .find(|entry| matches!(entry.fact, Occurrence::Trash {card,..} if card.uid==source))
                .unwrap()
                .origin;
            assert_eq!(payment.cause.source().unwrap().uid, source);
            let mut g = restore(&g);
            g.begin_recording();
            g.apply(Action::Runner(Choice::Pick(hardware))).unwrap();
            assert!(g.runner.hand.is_empty());
            for uid in [resource, protector] {
                assert!(g.runner.discard.iter().any(|p| p.uid == uid));
            }
            for uid in [hardware, program, virtual_card] {
                assert!(g.rig.iter().any(|p| p.uid == uid));
            }
            // Strike Fund must run while the original credits and tags are
            // still present. Its gain is part of the subsequent loss.
            assert_eq!((g.runner.credits, g.runner.tags), (12, 2));
            let mut g = restore(&g);
            g.begin_recording();
            g.apply(Action::Runner(Choice::Confirm(true))).unwrap();
            assert_eq!((g.runner.credits, g.runner.tags), (0, 0));
            assert!(g.winner.is_none());
            let entries = &g.activity().events;
            let deltas: Vec<_> = entries
                .iter()
                .filter_map(|e| match &e.fact {
                    Occurrence::Credits(t) => Some((i32::from(t.delta), e.origin == payment)),
                    Occurrence::Tags { delta, .. } => Some((*delta, e.origin == payment)),
                    _ => None,
                })
                .collect();
            assert_eq!(deltas, [(2, false), (-14, true), (-2, true)]);
        }
    }

    #[test]
    fn a_paid_interrupt_suspends_funding_before_the_first_hit() {
        let mut g = table();
        install(&mut g, "net_shield");
        let recurring = install(&mut g, "mantle");
        g.piece_mut(recurring).unwrap().credits = 1;
        g.manual_funding[Runner as usize] = true;
        let hand = g.runner.hand.len();
        g.damage(1, Damage::Net).unwrap();
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.actions(), [Action::Funding(1), Action::Funding(0)]);
        let mut g = restore(&g);
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.credits, 12);
        assert_eq!(g.piece(recurring).unwrap().credits, 0);
        g.damage(1, Damage::Net).unwrap();
        assert_eq!(g.runner.hand.len(), hand - 1);
    }

    #[test]
    fn an_access_interrupt_does_not_identify_a_hidden_rd_card_to_the_corp() {
        let mut g = table();
        install(&mut g, "recon_drone");
        g.apply(Action::Run("rd".into())).unwrap();
        let source = g.corp.deck[0].uid;
        g.run.as_mut().unwrap().breach.access = Some(source);
        g.damage_from(source, 2, Damage::Net).unwrap();
        let waiting = view(&g, Corp, &[]);
        assert!(waiting["incomingDamage"]["source"].is_null());
        assert_eq!(waiting["actions"], serde_json::json!([]));
        let acting = view(&g, Runner, &g.actions());
        assert_eq!(acting["incomingDamage"]["source"], "hedge_fund");
        assert_eq!(acting["actions"][2]["mode"], 2);
    }

    #[test]
    fn preventing_a_named_hit_ends_the_terminal_operation_without_another_guess() {
        let mut g = table();
        install(&mut g, "net_shield");
        g.active = Corp;
        g.side = Corp;
        g.corp.clicks = 3;
        g.runner.points = 3;
        g.last_runner.successful.ensure_total(1);
        g.corp.credits = 12;
        let operation = id("complete_image").unwrap();
        g.corp.hand[0].id = operation;
        let uid = g.corp.hand[0].uid;
        let hand = g.runner.hand.len();
        g.apply(Action::Play {
            uid,
            cost: operation.card().cost.unwrap(),
        })
        .unwrap();
        g.apply(Action::Name(id("sure_gamble").unwrap())).unwrap();
        assert_eq!(g.side, Runner);
        let mut g = restore(&g);
        g.apply(Action::Answer(true)).unwrap();
        assert_eq!(g.runner.hand.len(), hand);
        assert_eq!(g.runner.credits, 11);
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.corp.discard[0].uid, uid);
    }
    #[test]
    fn removing_a_tag_spends_only_the_eligible_credits_and_leaves_the_damage_ability_live() {
        let mut g = table();
        install(&mut g, "tech_trader");
        let source = install(&mut g, "crash_space");
        g.piece_mut(source).unwrap().credits = 2;
        g.runner.tags = 1;
        g.runner.credits = 0;
        assert_eq!(pay::ordinary(&g), 0);
        g.apply(Action::RemoveTag).unwrap();
        assert_eq!(g.runner.tags, 0);
        assert_eq!(g.piece(source).unwrap().credits, 0);
        let hand = g.runner.hand.len();
        let card = crate::Source::from(g.piece(source).unwrap());
        g.damage(4, Damage::Meat).unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        assert!(!g.actions().contains(&Action::Prevent(4)));
        g.apply(Action::Prevent(3)).unwrap();
        assert_eq!(g.runner.credits, 1, "only the prevention paid a trash cost");
        let events = &g.activity().events;
        let prevention = events
            .iter()
            .position(|e| matches!(e.fact, crate::Occurrence::DamagePrevented(_)))
            .unwrap();
        assert_eq!(
            events[prevention].fact,
            crate::Occurrence::DamagePrevented(Receipt {
                card,
                kind: Damage::Meat,
                prevented: 3,
                remaining: 1,
                buyout: None,
            })
        );
        assert_eq!(events[prevention].origin.cause, crate::Cause::Card(card));
        assert!(
            events[..prevention].iter().any(
                |e| matches!(e.fact, crate::Occurrence::Trash { card: old, .. } if old == card)
            )
        );
        assert!(
            events[prevention + 1..]
                .iter()
                .any(|e| matches!(e.fact, crate::Occurrence::Damage { amount: 1, .. }))
        );
        assert_eq!(g.runner.hand.len(), hand - 1);
        assert!(g.runner.discard.iter().any(|p| p.uid == source));
    }

    #[test]
    fn cybernetic_protection_does_not_waive_core_damage_costs() {
        let mut g = table();
        install(&mut g, "feedback_filter");
        install(&mut g, "chrome_parlor");
        let cage = install(&mut g, "brain_cage");
        g.trigger(cage, Event::Installed).unwrap();
        g.settle().unwrap();
        assert!(g.prevention.is_none());
        assert_eq!(g.runner.core, 0);
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("running_hot").unwrap();
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Action::Play {uid:p,..} if *p==uid))
            .unwrap();
        g.apply(play).unwrap();
        assert_eq!(g.runner.core, 1);
        assert!(g.prevention.is_none());
    }
}
