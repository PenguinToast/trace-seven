//! Paid actions retain priority. A break paid for once may prompt for
//! several rows, whereas a full break buys exactly the necessary batches.
use super::encounter::ice;
use super::*;
use trace7_cards::ice::BreakPayment;
use trace7_cards::{Breaker, Class, Cost, Modifier, Pump, ability::Encounter as Interaction};

/// Only printed effects requesting a fact populate it. A target lock
/// follows both physical copies, even when the ice changes position.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History {
    pub(super) bonuses: Vec<(Uid, i16)>,
    /// A bonus granted by another card does not inherit the duration of
    /// the receiving breaker's printed pump.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) encounter_bonus: Vec<(Uid, i16)>,
    targets: Vec<(Uid, Uid)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    used: Vec<Uid>,
    pub(crate) no_access: bool,
    pub(crate) skip_next: u8,
    pub(super) skip: u8,
    pub(super) block_next: bool,
    pub(super) blocked: bool,
    #[serde(default)]
    activated: bool,
}

impl History {
    pub(crate) fn strengthen(&mut self, uid: Uid, amount: i16) -> Result<()> {
        Self::grant(&mut self.bonuses, uid, amount)
    }

    pub(crate) fn encounter_bonus(&mut self, uid: Uid, amount: i16) -> Result<()> {
        Self::grant(&mut self.encounter_bonus, uid, amount)
    }

    fn grant(bonuses: &mut Vec<(Uid, i16)>, uid: Uid, amount: i16) -> Result<()> {
        if let Some((_, n)) = bonuses.iter_mut().find(|(source, _)| *source == uid) {
            *n = n.checked_add(amount).ok_or("Strength limit")?;
        } else {
            bonuses.push((uid, amount));
        }
        Ok(())
    }

    pub(crate) fn remember(&mut self, uid: Uid, ice: Uid) {
        if !self.targets.contains(&(uid, ice)) {
            self.targets.push((uid, ice));
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Selection {
    source: Uid,
    left: u8,
    broken: u8,
    #[serde(default)]
    exact: bool,
    printed: u8,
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

fn pump_limit(p: &Piece, pump: Pump) -> i16 {
    match pump {
        Pump::Power(_) => p.power,
        Pump::Virus(_) => p.virus,
        Pump::Fixed(_) | Pump::Icebreakers => i16::MAX,
    }
}

fn installed(g: &Game) -> impl Iterator<Item = (&Piece, Breaker)> {
    g.rig
        .iter()
        .filter(|p| p.faceup)
        .filter_map(|p| Some((p, breaker(g, p.id)?)))
}

pub fn breaker(g: &Game, print: crate::PrintId) -> Option<Breaker> {
    let rule = definition(print)?;
    let mut b = rule.breaker?;
    b.fixed_batch &= g.pool_version >= 6;
    for modifier in rule.modifiers {
        match modifier {
            Modifier::SuccessfulBreakDiscount(n) if !g.successful.is_empty() => {
                b.break_cost = (b.break_cost - n).max(0)
            }
            Modifier::OwnTrashDiscount { activation, pump }
                if g.runner_state.trashed_own == Some(g.serial) =>
            {
                b.break_cost = (b.break_cost - activation).max(0);
                b.pump_cost = (b.pump_cost - pump).max(0);
            }
            Modifier::BreakDiscountPerHardware(subtype, n) => {
                let count = g
                    .rig
                    .iter()
                    .filter(|p| {
                        p.faceup
                            && p.id.card().kind == Kind::Hardware
                            && p.id.card().has_subtype(subtype)
                    })
                    .count() as i16;
                b.break_cost = (b.break_cost - n * count).max(0);
            }
            Modifier::RunEventPumpDiscount(n)
                if g.run
                    .as_ref()
                    .and_then(|r| r.source)
                    .and_then(|uid| g.piece(uid))
                    .is_some_and(|p| {
                        p.id.card().kind == Kind::Event && p.id.card().has_subtype("run")
                    }) =>
            {
                b.pump_cost = (b.pump_cost - n).max(0)
            }
            _ => {}
        }
    }
    Some(b)
}

fn stealth_pump(g: &Game, p: &Piece, out: &mut Vec<Action>) {
    let Some(d) = definition(p.id) else {
        return;
    };
    for m in d.modifiers {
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
        stealth_pump(g, p, out);
        let money = crate::pay::ability(g, p.uid);
        let gain = amount(g, b.pump);
        if gain > 0 && b.pump_cost <= money && pump_limit(p, b.pump) > 0 {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: b.pump_cost,
                amount: gain,
            }));
        }
    }
}

struct Position<'a> {
    game: &'a Game,
    site: &'a crate::Server,
    program: &'a Piece,
    ice: Uid,
}

impl trace7_cards::BreakTarget for Position<'_> {
    fn central(&self) -> bool {
        central(&self.site.id)
    }
    fn outermost(&self) -> bool {
        self.site.ice.last().is_some_and(|p| p.uid == self.ice)
    }
    fn innermost(&self) -> bool {
        self.site.ice.first().is_some_and(|p| p.uid == self.ice)
    }
    fn on_host(&self) -> bool {
        self.program.host == Some(self.ice)
    }
    fn protects_host_server(&self) -> bool {
        self.site
            .ice
            .iter()
            .any(|p| self.program.host == Some(p.uid))
    }
    fn broke_other_ice(&self) -> bool {
        self.game.run.as_ref().is_some_and(|r| {
            r.breaks
                .targets
                .iter()
                .any(|&(uid, ice)| uid == self.program.uid && ice != self.ice)
        })
    }
    fn marked(&self) -> bool {
        self.game.runner_state.mark.as_ref() == Some(&self.site.id)
    }
}

impl Game {
    pub fn boost_targets(&self, allow_ai: bool) -> impl Iterator<Item = &Piece> {
        self.rig.iter().filter(move |p| {
            let print = p.id.card();
            p.faceup && print.has_subtype("icebreaker") && (allow_ai || !print.has_subtype("ai"))
        })
    }

    pub fn all_subroutines_broken(&self) -> bool {
        self.run.as_ref().is_some_and(|run| {
            run.ice
                .and_then(|uid| self.piece(uid))
                .is_some_and(|p| p.rezzed)
                && !run.subs.is_empty()
                && run.subs.iter().all(|s| s.broken)
        })
    }

    pub fn fully_broken_by(&self, source: Uid, class: Class) -> bool {
        self.run.as_ref().is_some_and(|run| {
            run.ice
                .and_then(|id| self.piece(id))
                .is_some_and(|ice| matches(self, ice, class))
                && !run.subs.is_empty()
                && run.subs.iter().all(|s| s.broken && s.by == Some(source))
        })
    }

    pub(crate) fn trash_encountered_ice(&mut self) -> Result<()> {
        let target = active(self)?.ice.ok_or("Missing encountered ice")?;
        let p = self.piece(target).ok_or("Missing encountered ice")?;
        if !definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::CannotRunnerTrash)) {
            self.trash_by(Side::Runner, target)?;
            self.trashed_corp_this_turn = true;
            // Finish the paid window before advancing the Runner.
            current(self)?.open(Window::Displaced);
        }
        Ok(())
    }

    /// Keep the optional manual interface and its price visible even when it
    /// is disabled. Only an enabled, matching interface drives a quick plan.
    pub fn alternate_break(&self, p: &Piece) -> Option<(Breaker, Option<&'static str>)> {
        let definition = definition(p.id)?;
        let alt = definition.alternate_break?;
        let reason = (alt.requires)(&IceContext {
            game: self,
            card: p,
        });
        Some((
            Breaker {
                class: alt.class,
                break_cost: alt.credits,
                break_count: 1,
                fixed_batch: false,
                ..definition.breaker?
            },
            reason,
        ))
    }

    pub(crate) fn preferred_break(&self, p: &Piece) -> Option<Breaker> {
        let (b, reason) = self.alternate_break(p)?;
        let ice = self.piece(self.run.as_ref()?.ice?)?;
        // On dual-subtype ice a fixed pair takes priority over the
        // alternative activation that breaks one row for the same price.
        let primary = breaker(self, p.id)?;
        if primary.fixed_batch && matches(self, ice, primary.class) {
            return None;
        }
        (reason.is_none() && matches(self, ice, b.class)).then_some(b)
    }

    /// Restriction for this printed interface in the current encounter.
    /// A manual boost remains legal even if a planned break is forbidden.
    pub fn breaker_restriction(&self, program: &Piece) -> Option<&'static str> {
        if self.run.as_ref()?.breaks.used.contains(&program.uid) {
            return Some("Already used this encounter.");
        }
        let reason = definition(program.id)?.breaker_target?;
        let ice = self.run.as_ref()?.ice?;
        let site = self
            .servers
            .iter()
            .find(|s| s.ice.iter().any(|p| p.uid == ice))?;
        reason(&Position {
            game: self,
            program,
            site,
            ice,
        })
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
pub(crate) struct BreakPlan {
    pub times: i16,
    pub boost: i16,
    pub price: i16,
    pub per: u8,
    pub max: usize,
    pub payment: BreakPayment,
    full: Option<i16>,
}

struct Target<'a> {
    ice: &'a Piece,
    strength: i16,
    left: usize,
}

impl<'a> Target<'a> {
    fn new(g: &'a Game, r: &Run) -> Option<Self> {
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

    fn plan(&self, g: &Game, p: &Piece, b: Breaker, gain: i16, money: i16) -> Option<BreakPlan> {
        let limit = g.break_limits(p.uid).total;
        if self.left == 0
            || limit == 0
            || !matches(g, self.ice, b.class)
            || b.break_count == 0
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
        if times > pump_limit(p, b.pump) {
            return None;
        }
        let boost = times.checked_mul(b.pump_cost)?;
        let price = b.break_cost;
        let budget = money - boost;
        if budget < price {
            return None;
        }
        let per = b.break_count;
        let affordable = budget
            .checked_div(price)
            .map_or(self.left, |n| n as usize * usize::from(per));
        let capacity = match b.payment {
            BreakPayment::Credits => self.left,
            BreakPayment::Power(n) | BreakPayment::Virus(n) => {
                let balance = if matches!(b.payment, BreakPayment::Power(_)) {
                    p.power
                } else {
                    g.viruses(p)
                };
                usize::try_from(balance.checked_div(n.into())?).ok()? * usize::from(per)
            }
            BreakPayment::TrashSelf | BreakPayment::OncePerEncounter => {
                if times > 0 {
                    return None;
                }
                usize::from(per)
            }
        };
        let max = self.left.min(limit).min(affordable).min(capacity);
        if max == 0 {
            return None;
        }
        let full = (max == self.left
            && (b.payment == BreakPayment::Credits || b.payment.counter().is_some()))
        .then(|| boost + price * self.left.div_ceil(usize::from(per)) as i16);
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

pub(crate) fn break_plan(g: &Game, uid: Uid) -> Option<BreakPlan> {
    let p = g.rig.iter().find(|p| p.uid == uid && p.faceup)?;
    let b = g.preferred_break(p).or_else(|| breaker(g, p.id))?;
    Target::new(g, g.run.as_ref()?)?.plan(g, p, b, amount(g, b.pump), crate::pay::ability(g, uid))
}

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let Ok((ice_uid, d)) = ice(g) else { return };
    let Some(target) = Target::new(g, r) else {
        return;
    };
    let ice = target.ice;
    let Some(text) = definition(ice.id) else {
        return;
    };
    let left = target.left;
    let money = available(g);
    for p in std::iter::once(&g.runner.identity).chain(g.rig.iter().filter(|p| p.faceup)) {
        let Some(card) = definition(p.id) else {
            continue;
        };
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
            && pump_limit(p, b.pump) > 0
        {
            out.push(Action::Encounter(Choice::Pump {
                uid: p.uid,
                cost: 0,
                amount: amount(g, b.pump),
            }));
        }
        if let Some(b) = card.breaker
            && b.payment != BreakPayment::Credits
            && let Some(plan) = target.plan(g, p, b, 0, crate::pay::ability(g, p.uid))
        {
            out.push(Action::Encounter(Choice::Break {
                uid: p.uid,
                cost: plan.price,
                count: plan.per,
            }));
        }
        for (index, a) in card.abilities.iter().enumerate() {
            let Some(interaction) = a.encounter() else {
                continue;
            };
            if !g.meets_requirements(p, a) {
                continue;
            }
            let affordable = match a.cost {
                Cost::AnyInstalledVirus => g.rig.iter().any(|q| q.faceup && q.virus > 0),
                Cost::Virus(n) => g.viruses(p) >= i16::from(n),
                Cost::Power(n) => p.power >= i16::from(n),
                Cost::TakeTags(n) => g.runner.tags.checked_add(n).is_some(),
                Cost::Pay(n) | Cost::TrashAndPay(n) => n <= crate::pay::ability(g, p.uid),
                Cost::Stealth(n) => n <= crate::pay::stealth(g, p.uid),
                _ => false,
            };
            if !affordable {
                continue;
            }
            let can_break = target.left > 0 && g.break_limits(p.uid).total > 0;
            let legal = match interaction {
                Interaction::BreakType { class, .. } => {
                    can_break
                        && matches(g, ice, class)
                        && strength(g, p.uid).is_some_and(|s| s >= target.strength)
                }
                Interaction::GrantSubtype => true,
                Interaction::BoostBreaker { allow_ai, .. } => {
                    g.boost_targets(allow_ai).next().is_some()
                }
                Interaction::Bypass(class) => matches(g, ice, class) && can_bypass(g, ice_uid),
                Interaction::Derez(class) => {
                    matches(g, ice, class)
                        && strength(g, p.uid).is_some_and(|s| s >= target.strength)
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
                Interaction::DerezAfterFullBreak => g.all_subroutines_broken(),
                Interaction::WeakenIfStrong(_) => {
                    strength(g, p.uid).is_some_and(|s| s >= target.strength)
                }
                Interaction::Weaken(_) => true,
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
    let ice_break = left > 0 && g.break_limits(ice_uid).total > 0;
    let blocked = g.bioroid_lock == Some(g.serial) && g.ice_has_type(ice, "bioroid");
    if !blocked && d.break_clicks > 0 && ice_break && g.runner.clicks >= d.break_clicks {
        out.push(Action::Encounter(Choice::ClickBreak(d.break_clicks)));
    }
    for modifier in text.modifiers {
        if let Modifier::BreakWithCredits(price) = *modifier
            && ice_break
            && price <= money
        {
            out.push(Action::Encounter(Choice::CreditBreak(price)));
        }
    }
    for (p, b) in installed(g) {
        stealth_pump(g, p, out);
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

/// Snapshot on entry. A program installed later in the same encounter
/// cannot retroactively receive an encounter bonus.
pub(super) fn on_encounter(g: &mut Game, ice: Uid) -> Result<()> {
    current(g)?.breaks.used.clear();
    current(g)?.breaks.activated = false;
    let ice = g.piece(ice).ok_or("Missing ice")?;
    let count = active(g)?.subs.len() as i16;
    if count == 0 {
        return Ok(());
    }
    let mut boosts = Vec::new();
    for p in g.rig.iter().filter(|p| p.faceup) {
        let Some(d) = definition(p.id) else { continue };
        for modifier in d.modifiers {
            if let Modifier::EncounterBoostPerSubroutine(class) = *modifier
                && matches(g, ice, class)
            {
                boosts.push(p.uid);
            }
        }
    }
    let r = current(g)?;
    for uid in boosts {
        boost(r, uid, count);
    }
    Ok(())
}

fn boost(r: &mut Run, uid: Uid, n: i16) {
    if let Some((_, value)) = r.boosts.iter_mut().find(|(source, _)| *source == uid) {
        *value += n;
    } else {
        r.boosts.push((uid, n));
    }
}

pub(super) fn pump(g: &mut Game, uid: Uid, cost: i16, n: i16) -> Result<()> {
    if let Some(text) = g.piece(uid).and_then(|p| definition(p.id)?.breaker)
        && text.pump.counter().is_some()
    {
        let p = g.piece_mut(uid).ok_or("Missing counter source")?;
        let balance = match text.pump {
            Pump::Power(_) => &mut p.power,
            Pump::Virus(_) => &mut p.virus,
            _ => return Err("Invalid counter source"),
        };
        if *balance <= 0 {
            return Err("Missing strength counter");
        }
        *balance -= 1;
    } else if super::stealth_cost(
        g,
        &Action::Encounter(Choice::Pump {
            uid,
            cost,
            amount: n,
        }),
    )
    .is_some()
    {
        crate::pay::stealth_pay(g, uid, cost)?;
        if n < 0 {
            current(g)?.weakened -= n;
            g.passed = false;
            return Ok(());
        }
    } else {
        crate::pay::ability_pay(g, uid, cost)?;
    }
    g.passed = false;
    apply_boost(g, uid, n);
    Ok(())
}

pub(crate) fn apply_boost(g: &mut Game, uid: Uid, n: i16) {
    let retained = long_pump(g, uid);
    if let Some(r) = &mut g.run
        && (r.phase == Window::EncounterIce || retained)
    {
        boost(r, uid, n);
    }
}

pub(super) fn long_pump(g: &Game, uid: Uid) -> bool {
    g.piece(uid)
        .and_then(|p| definition(p.id))
        .is_some_and(|d| d.modifiers.contains(&Modifier::RunLongStrength))
}

fn used(r: &mut Run, uid: Uid, b: Breaker) {
    if b.trash_after_run && !r.trash_on_end.contains(&uid) {
        r.trash_on_end.push(uid);
    }
}

fn break_row(row: &mut Sub, uid: Uid) {
    row.broken = true;
    row.by = Some(uid);
}

pub(crate) fn select(g: &mut Game, source: Uid, n: u8) -> Result<()> {
    let limits = g.break_limits(source);
    let exact = n > 1
        && g.piece(source)
            .and_then(|p| breaker(g, p.id))
            .is_some_and(|b| b.fixed_batch);
    let r = current(g)?;
    let mut choices = r.subs.iter_mut().filter(|s| limits.eligible(s));
    let first = choices.next().ok_or("No live subroutine")?;
    if choices.next().is_none() {
        break_row(first, source);
        let printed = u8::from(!first.granted);
        return after_activation(g, source, 1, 1, printed);
    }
    r.open(Window::Break);
    r.focus = Some(source);
    r.breaking = Some(Selection {
        source,
        left: usize::from(n).min(limits.total) as u8,
        broken: 0,
        exact,
        printed: 0,
    });
    Ok(())
}

pub(super) fn rows(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let Some(selection) = r.breaking else { return };
    let limits = g.break_limits(selection.source);
    for (i, s) in r.subs.iter().enumerate() {
        if limits.eligible(s) {
            out.push(Action::Encounter(Choice::Sub(i)));
        }
    }
    if selection.broken > 0 && !selection.exact {
        out.push(Action::Encounter(Choice::Done));
    }
}

fn select_row(g: &mut Game, index: Option<usize>) -> Result<()> {
    let r = current(g)?;
    let mut selection = r.breaking.take().ok_or("No paid selection")?;
    if let Some(i) = index {
        let row = r
            .subs
            .get_mut(i)
            .filter(|s| live(s))
            .ok_or("Invalid subroutine")?;
        break_row(row, selection.source);
        selection.left -= 1;
        selection.broken += 1;
        selection.printed += u8::from(!row.granted);
        if selection.left > 0 {
            let limits = g.break_limits(selection.source);
            let r = current(g)?;
            let mut remaining = r.subs.iter_mut().filter(|s| limits.eligible(s));
            if let Some(next) = remaining.next() {
                if selection.exact && remaining.next().is_none() {
                    break_row(next, selection.source);
                    selection.broken += 1;
                    selection.printed += u8::from(!next.granted);
                } else {
                    r.breaking = Some(selection);
                    return Ok(());
                }
            }
        }
    } else if selection.broken == 0 || selection.exact {
        return Err("Choose a subroutine first");
    }
    current(g)?.open(Window::EncounterIce);
    after_activation(g, selection.source, 1, selection.broken, selection.printed)
}

fn pay_interface(g: &mut Game, uid: Uid, payment: BreakPayment, repeat: usize) -> Result<()> {
    match payment {
        BreakPayment::Credits => Ok(()),
        BreakPayment::Power(n) | BreakPayment::Virus(n) => {
            let amount =
                i16::try_from(usize::from(n) * repeat).map_err(|_| "Counter cost overflow")?;
            let p = g.piece_mut(uid).ok_or("Missing breaker")?;
            let balance = if matches!(payment, BreakPayment::Power(_)) {
                &mut p.power
            } else {
                &mut p.virus
            };
            if *balance < amount {
                return Err("Missing counters");
            }
            *balance -= amount;
            Ok(())
        }
        BreakPayment::OncePerEncounter => {
            let r = current(g)?;
            if repeat != 1 || r.breaks.used.contains(&uid) {
                return Err("Already used this encounter.");
            }
            r.breaks.used.push(uid);
            Ok(())
        }
        BreakPayment::TrashSelf if repeat == 1 => g.trash_as_cost(uid),
        BreakPayment::TrashSelf => Err("Cannot trash a program twice"),
    }
}

pub(super) fn apply(g: &mut Game, a: Action) -> Result<()> {
    use Action::Encounter;
    use Window::*;
    match (active(g)?.phase, a) {
        (
            EncounterIce,
            Encounter(Choice::FullBreak {
                uid,
                cost,
                boost: spend,
            }),
        ) => {
            let p = g.piece(uid).ok_or("Missing breaker")?;
            let b = g
                .preferred_break(p)
                .or_else(|| breaker(g, p.id))
                .ok_or("Missing breaker")?;
            let n = spend.checked_div(b.pump_cost).unwrap_or_default() * amount(g, b.pump);
            crate::pay::ability_pay(g, uid, cost)?;
            let broken = active(g)?.subs.iter().filter(|s| live(s)).count();
            let batches = broken.div_ceil(usize::from(b.break_count));
            pay_interface(g, uid, b.payment, batches)?;
            let r = current(g)?;
            if n > 0 {
                boost(r, uid, n);
            }
            for row in r.subs.iter_mut().filter(|s| live(s)) {
                break_row(row, uid);
            }
            used(r, uid, b);
            g.record_occurrence(crate::Occurrence::Broken(broken));
            after_activation(g, uid, batches, 0, 0)?;
        }
        (EncounterIce, Encounter(Choice::Alternate { uid, cost })) => {
            crate::pay::ability_pay(g, uid, cost)?;
            select(g, uid, 1)?;
        }
        (EncounterIce, Encounter(Choice::Break { uid, cost, count })) => {
            let b = g
                .piece(uid)
                .and_then(|p| breaker(g, p.id))
                .ok_or("Missing breaker")?;
            crate::pay::ability_pay(g, uid, cost)?;
            if let BreakPayment::Virus(n) = b.payment {
                used(current(g)?, uid, b);
                return crate::runner::virus::spend(
                    g,
                    uid,
                    n,
                    crate::runner::virus::Then::Break(count),
                );
            }
            pay_interface(g, uid, b.payment, 1)?;
            let r = current(g)?;
            used(r, uid, b);
            select(g, uid, count)?;
        }
        (EncounterIce, Encounter(Choice::ClickBreak(cost))) => {
            let (uid, d) = ice(g)?;
            g.spend(Side::Runner, cost)?;
            current(g)?.clicks_to_break = true;
            let text = g
                .piece(uid)
                .and_then(|p| definition(p.id))
                .ok_or("Missing ice")?;
            for modifier in text.modifiers {
                if let Modifier::NextClickOnClickBreak(n) = modifier {
                    g.next_clicks += i16::from(*n);
                }
            }
            select(g, uid, d.break_count)?;
        }
        (EncounterIce, Encounter(Choice::CreditBreak(cost))) => {
            let (uid, _) = ice(g)?;
            payment(g, cost)?;
            select(g, uid, 1)?;
        }
        (EncounterIce, Action::Ability { uid, index }) => ability(g, uid, index)?,
        (Break, Encounter(Choice::Sub(index))) => select_row(g, Some(index))?,
        (Break, Encounter(Choice::Done)) => select_row(g, None)?,
        _ => return Err("Invalid break action"),
    }
    Ok(())
}

/// A single paid activation may break multiple rows, including a batch
/// with an early Done. A full break buys one activation per printed batch.
fn after_activation(
    g: &mut Game,
    source: Uid,
    activations: usize,
    broken: u8,
    printed: u8,
) -> Result<()> {
    if broken > 0 {
        g.record_occurrence(crate::Occurrence::Broken(usize::from(broken)));
    }
    if let Some(ice) = active(g)?.ice {
        if !std::mem::replace(&mut current(g)?.breaks.activated, true) {
            crate::runner::notify_host(g, Event::FirstHostBreak, ice)?;
        }
        for (event, count) in [
            (Event::EachBreak, broken),
            (Event::EachPrintedBreak, printed),
        ] {
            if count > 0 && g.piece(ice).is_some_and(|p| g.matches_trigger(p, event)) {
                for _ in 0..count {
                    g.trigger_on(ice, event, Some(source))?;
                }
            }
        }
    }
    if g.piece(source)
        .is_some_and(|p| g.matches_trigger(p, Event::Break))
    {
        let ice = active(g)?.ice;
        for _ in 0..activations {
            g.trigger_on(source, Event::Break, ice)?;
        }
    }
    Ok(())
}

fn ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let (target, _) = ice(g)?;
    let serial = g.serial;
    let p = g.piece_mut(uid).ok_or("Missing tool")?;
    let ability = definition(p.id)
        .and_then(|d| d.abilities.get(index))
        .ok_or("Missing paid ability")?;
    let interaction = ability.encounter().ok_or("Expected an encounter ability")?;
    if ability.once {
        p.used = Some(serial);
    }
    // A target choice must not spend a power counter until a legal target is confirmed.
    if let (Cost::Power(cost), Interaction::BoostBreaker { amount, allow_ai }) =
        (ability.cost, interaction)
    {
        return crate::runner::interrupt(
            g,
            crate::runner::Pending::BoostBreaker {
                source: uid,
                cost,
                amount,
                allow_ai,
            },
        );
    }
    match ability.cost {
        Cost::AnyInstalledVirus => {
            return crate::runner::virus::spend_any(
                g,
                uid,
                crate::runner::virus::Then::Ability(index),
            );
        }
        Cost::Virus(n) => {
            return crate::runner::virus::spend(
                g,
                uid,
                n,
                crate::runner::virus::Then::Ability(index),
            );
        }
        Cost::Power(n) => {
            p.spend_power(n)?;
            if p.power == 0 {
                g.trigger(uid, Event::Emptied)?;
            }
        }
        Cost::TakeTags(n) => g.unpreventable_tag(n)?,
        Cost::Pay(n) => crate::pay::ability_pay(g, uid, n)?,
        Cost::Stealth(n) => crate::pay::stealth_pay(g, uid, n)?,
        Cost::TrashAndPay(n) => {
            let defer = g
                .piece(uid)
                .is_some_and(|p| g.matches_trigger(p, Event::SuccessfulRunAfterActivation));
            crate::pay::ability_pay(g, uid, n)?;
            g.trash_as_cost(uid)?;
            if defer {
                current(g)?.deferred.push(uid);
            }
        }
        _ => return Err("Unexpected encounter cost"),
    }
    interact(g, uid, target, interaction)
}

pub(crate) fn resume_virus_ability(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let (target, _) = ice(g)?;
    let interaction = g
        .piece(uid)
        .and_then(|p| definition(p.id)?.abilities.get(index)?.encounter())
        .ok_or("Missing encounter ability")?;
    interact(g, uid, target, interaction)
}

fn interact(g: &mut Game, uid: Uid, target: Uid, interaction: Interaction) -> Result<()> {
    match interaction {
        Interaction::BoostBreaker { .. } => return Err("Expected a paid strength target"),
        Interaction::GrantSubtype => {
            return crate::runner::interrupt(
                g,
                crate::runner::Pending::ChooseSubtype {
                    source: uid,
                    ice: target,
                },
            );
        }
        Interaction::Sweep => {
            let mut limits = g.break_limits(uid);
            let mut count = 0;
            let mut printed = 0;
            for row in &mut current(g)?.subs {
                if limits.eligible(row) {
                    break_row(row, uid);
                    limits.total -= 1;
                    count += 1;
                    if !row.granted {
                        limits.printed -= 1;
                        printed += 1;
                    }
                }
            }
            after_activation(g, uid, 1, count, printed)?;
        }
        Interaction::ManualBreak(_) => select(g, uid, 1)?,
        Interaction::BreakType { count: n, .. }
        | Interaction::Break { count: n, .. }
        | Interaction::Interface(n) => {
            select(g, uid, n)?;
        }
        Interaction::TrashIce { .. } => g.trash_encountered_ice()?,
        Interaction::Derez(_)
        | Interaction::ReturnAfterFullBreak(_)
        | Interaction::DerezAfterFullBreak => {
            if matches!(interaction, Interaction::ReturnAfterFullBreak(_)) {
                g.return_to_hand(uid)?;
            }
            g.derez(target)?;
            current(g)?.open(Window::Displaced);
        }
        Interaction::Bypass(_) => {
            let r = current(g)?;
            r.bypassed = Some(target);
            r.open(Window::Displaced);
            crate::runner::bypassed(g)?;
        }
        Interaction::Weaken(n) | Interaction::WeakenIfStrong(n) => current(g)?.weakened += n,
    }
    Ok(())
}
