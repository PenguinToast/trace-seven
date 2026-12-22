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
    targets: Vec<(Uid, Uid)>,
    pub(crate) no_access: bool,
    pub(crate) skip_next: u8,
    pub(super) skip: u8,
}

impl History {
    pub(crate) fn strengthen(&mut self, uid: Uid, amount: i16) -> Result<()> {
        if let Some((_, n)) = self.bonuses.iter_mut().find(|(source, _)| *source == uid) {
            *n = n.checked_add(amount).ok_or("Strength limit")?;
        } else {
            self.bonuses.push((uid, amount));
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
    optional: bool,
}

pub(super) fn amount(g: &Game, pump: Pump) -> i16 {
    match pump {
        Pump::Fixed(n) => n,
        Pump::Icebreakers => g
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().has_subtype("icebreaker"))
            .count() as i16,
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
        if gain > 0 && b.pump_cost <= money {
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
    /// Restriction for this printed interface in the current encounter.
    /// A manual boost remains legal even if a planned break is forbidden.
    pub fn breaker_restriction(&self, program: &Piece) -> Option<&'static str> {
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

fn matches(p: &Piece, class: Class) -> bool {
    class
        .subtype()
        .is_none_or(|target| p.id.card().subtypes.iter().any(|s| s == target))
}

pub(super) fn live(s: &Sub) -> bool {
    !s.broken && !s.fired
}

pub(super) fn printed_limit(r: &Run, modifiers: &[Modifier]) -> usize {
    modifiers
        .iter()
        .find_map(|m| match m {
            Modifier::LimitHqBreaks(n) if r.server == "hq" => {
                Some(usize::from(*n).saturating_sub(r.subs.iter().filter(|row| row.broken).count()))
            }
            _ => None,
        })
        .unwrap_or(usize::from(u8::MAX))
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
    limit: usize,
    fracter: bool,
}

impl<'a> Target<'a> {
    fn new(g: &'a Game, r: &Run) -> Option<Self> {
        let ice = g.piece(r.ice?)?;
        if r.phase != Window::EncounterIce || !ice.rezzed {
            return None;
        }
        let modifiers = definition(ice.id)?.modifiers;
        Some(Self {
            ice,
            strength: strength(g, ice.uid)?,
            left: r.subs.iter().filter(|s| live(s)).count(),
            limit: printed_limit(r, modifiers),
            fracter: modifiers.contains(&Modifier::OnlyFracter),
        })
    }

    fn accepts(&self, p: &Piece) -> bool {
        self.left > 0 && self.limit > 0 && (!self.fracter || p.id.card().has_subtype("fracter"))
    }

    fn plan(&self, g: &Game, p: &Piece, b: Breaker, gain: i16, money: i16) -> Option<BreakPlan> {
        if !self.accepts(p)
            || !matches(self.ice, b.class)
            || b.break_count == 0
            || g.breaker_restriction(p).is_some()
        {
            return None;
        }
        let diff = self.strength.saturating_sub(strength(g, p.uid)?);
        let times = if diff > 0 {
            (diff - 1).checked_div(gain)? + 1
        } else {
            0
        };
        let boost = times.checked_mul(b.pump_cost)?;
        let price = b.break_cost;
        let budget = money - boost;
        if budget < price {
            return None;
        }
        let per = b.break_count.min(self.limit as u8);
        let affordable = budget
            .checked_div(price)
            .map_or(self.left, |n| n as usize * usize::from(per));
        let capacity = match b.payment {
            BreakPayment::Credits => self.left,
            BreakPayment::Power(n) => {
                usize::try_from(p.power.checked_div(n.into())?).ok()? * usize::from(per)
            }
            BreakPayment::TrashSelf => usize::from(per),
        };
        let max = self.left.min(self.limit).min(affordable).min(capacity);
        if max == 0 {
            return None;
        }
        let full = (max == self.left && b.payment != BreakPayment::TrashSelf)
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
    let b = breaker(g, p.id)?;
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
    for p in g.rig.iter().filter(|p| p.faceup) {
        let Some(card) = definition(p.id) else {
            continue;
        };
        // Printed counter and trash interfaces appear with card abilities.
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
                Cost::Virus(n) => p.virus >= i16::from(n),
                Cost::Power(n) => p.power >= i16::from(n),
                Cost::TakeTags(n) => g.runner.tags.checked_add(n).is_some(),
                Cost::TrashAndPay(n) => n <= crate::pay::ability(g, p.uid),
                _ => false,
            };
            if !affordable {
                continue;
            }
            let can_break = target.accepts(p);
            let legal = match interaction {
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
    let blocked = g.bioroid_lock == Some(g.serial) && ice.id.card().has_subtype("bioroid");
    if !blocked && d.break_clicks > 0 && left > 0 && g.runner.clicks >= d.break_clicks {
        out.push(Action::Encounter(Choice::ClickBreak(d.break_clicks)));
    }
    for modifier in text.modifiers {
        if let Modifier::BreakWithCredits(price) = *modifier
            && left > 0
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
        if let Some(plan) = target.plan(g, p, b, pump, money) {
            if let Some(cost) = plan.full {
                out.push(Action::Encounter(Choice::FullBreak {
                    uid,
                    cost,
                    boost: plan.boost,
                }));
            }
            if plan.times == 0 && plan.payment == BreakPayment::Credits {
                out.push(Action::Encounter(Choice::Break {
                    uid,
                    cost: plan.price,
                    count: plan.per,
                }));
            }
        }
        if pump > 0 && b.pump_cost <= money {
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
                && matches(ice, class)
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
    if super::stealth_cost(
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
    } else {
        crate::pay::ability_pay(g, uid, cost)?;
    }
    g.passed = false;
    let retained = long_pump(g, uid);
    if let Some(r) = &mut g.run
        && (r.phase == Window::EncounterIce || retained)
    {
        boost(r, uid, n);
    }
    Ok(())
}

pub(super) fn long_pump(g: &Game, uid: Uid) -> bool {
    g.piece(uid)
        .and_then(|p| definition(p.id))
        .is_some_and(|d| d.modifiers.contains(&Modifier::RunLongStrength))
}

fn used(r: &mut Run, uid: Uid, b: Breaker) {
    if b.trash_after_run && !r.used_breakers.contains(&uid) {
        r.used_breakers.push(uid);
    }
}

fn break_row(row: &mut Sub, uid: Uid) {
    row.broken = true;
    row.by = Some(uid);
}

fn select(r: &mut Run, source: Uid, n: u8) -> Result<()> {
    let mut left = r.subs.iter_mut().filter(|s| live(s));
    let first = left.next().ok_or("No live subroutine")?;
    if left.next().is_none() {
        break_row(first, source);
    } else {
        r.open(Window::Break);
        r.focus = Some(source);
        r.breaking = Some(Selection {
            source,
            left: n,
            optional: false,
        });
    }
    Ok(())
}

pub(super) fn rows(r: &Run, out: &mut Vec<Action>) {
    for (i, s) in r.subs.iter().enumerate() {
        if live(s) {
            out.push(Action::Encounter(Choice::Sub(i)));
        }
    }
    if r.breaking.is_some_and(|selection| selection.optional) {
        out.push(Action::Encounter(Choice::Done));
    }
}

fn select_row(r: &mut Run, index: Option<usize>) -> Result<()> {
    let selection = r.breaking.as_mut().ok_or("No paid selection")?;
    if let Some(i) = index {
        let row = r
            .subs
            .get_mut(i)
            .filter(|s| live(s))
            .ok_or("Invalid subroutine")?;
        break_row(row, selection.source);
        selection.left -= 1;
        if selection.left > 0 && r.subs.iter().any(live) {
            selection.optional = true;
            return Ok(());
        }
    } else if !selection.optional {
        return Err("Choose a subroutine first");
    }
    r.breaking = None;
    r.open(Window::EncounterIce);
    Ok(())
}

fn pay_interface(g: &mut Game, uid: Uid, payment: BreakPayment, repeat: usize) -> Result<()> {
    match payment {
        BreakPayment::Credits => Ok(()),
        BreakPayment::Power(n) => {
            let amount =
                i16::try_from(usize::from(n) * repeat).map_err(|_| "Counter cost overflow")?;
            let p = g
                .piece_mut(uid)
                .filter(|p| p.power >= amount)
                .ok_or("Missing power counters")?;
            p.power -= amount;
            Ok(())
        }
        BreakPayment::TrashSelf if repeat == 1 => g.trash_by(Side::Runner, uid),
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
            let b = g
                .piece(uid)
                .and_then(|p| breaker(g, p.id))
                .ok_or("Missing breaker")?;
            let n = spend.checked_div(b.pump_cost).unwrap_or_default() * amount(g, b.pump);
            crate::pay::ability_pay(g, uid, cost)?;
            let batches = active(g)?
                .subs
                .iter()
                .filter(|s| live(s))
                .count()
                .div_ceil(usize::from(b.break_count));
            pay_interface(g, uid, b.payment, batches)?;
            let r = current(g)?;
            if n > 0 {
                boost(r, uid, n);
            }
            for row in r.subs.iter_mut().filter(|s| live(s)) {
                break_row(row, uid);
            }
            used(r, uid, b);
            after_activation(g, uid, batches)?;
        }
        (EncounterIce, Encounter(Choice::Break { uid, cost, count })) => {
            let b = g
                .piece(uid)
                .and_then(|p| breaker(g, p.id))
                .ok_or("Missing breaker")?;
            crate::pay::ability_pay(g, uid, cost)?;
            pay_interface(g, uid, b.payment, 1)?;
            let r = current(g)?;
            used(r, uid, b);
            select(r, uid, count)?;
            if r.breaking.is_none() {
                after_activation(g, uid, 1)?;
            }
        }
        (EncounterIce, Encounter(Choice::ClickBreak(cost))) => {
            let (uid, d) = ice(g)?;
            g.spend(Side::Runner, cost)?;
            let text = g
                .piece(uid)
                .and_then(|p| definition(p.id))
                .ok_or("Missing ice")?;
            for modifier in text.modifiers {
                if let Modifier::NextClickOnClickBreak(n) = modifier {
                    g.next_clicks += i16::from(*n);
                }
            }
            select(current(g)?, uid, d.break_count)?;
        }
        (EncounterIce, Encounter(Choice::CreditBreak(cost))) => {
            let (uid, _) = ice(g)?;
            payment(g, cost)?;
            select(current(g)?, uid, 1)?;
        }
        (EncounterIce, Action::Ability { uid, index }) => ability(g, uid, index)?,
        (Break, Encounter(choice @ (Choice::Sub(_) | Choice::Done))) => {
            let r = current(g)?;
            let source = r.breaking.ok_or("Missing selection")?.source;
            select_row(
                r,
                if let Choice::Sub(i) = choice {
                    Some(i)
                } else {
                    None
                },
            )?;
            if r.breaking.is_none() && Some(source) != r.ice {
                after_activation(g, source, 1)?;
            }
        }
        _ => return Err("Invalid break action"),
    }
    Ok(())
}

/// A single paid activation may break multiple rows, including a batch
/// with an early Done. A full break buys one activation per printed batch.
fn after_activation(g: &mut Game, source: Uid, activations: usize) -> Result<()> {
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
    match ability.cost {
        Cost::Virus(n) => p.virus -= i16::from(n),
        Cost::Power(n) => p.power -= i16::from(n),
        Cost::TakeTags(n) => g.tag(n)?,
        Cost::TrashAndPay(n) => {
            crate::pay::ability_pay(g, uid, n)?;
            g.trash_by(Side::Runner, uid)?;
        }
        _ => return Err("Unexpected encounter cost"),
    }
    match interaction {
        Interaction::Break { count: n, .. } => {
            let modifiers = definition(g.piece(target).ok_or("Missing encountered ice")?.id)
                .ok_or("Missing ice text")?
                .modifiers;
            let r = current(g)?;
            select(r, uid, n.min(printed_limit(r, modifiers) as u8))?;
        }
        Interaction::TrashIce { .. } => {
            let p = g.piece(target).ok_or("Missing encountered ice")?;
            if !definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::CannotRunnerTrash))
            {
                g.trash_by(Side::Runner, target)?;
                g.trashed_corp_this_turn = true;
                // Removing the encountered ice ends the encounter, but
                // both players must finish the current paid window.
                current(g)?.open(Window::Displaced);
            }
        }
        Interaction::Weaken(n) => current(g)?.weakened += n,
    }
    Ok(())
}
