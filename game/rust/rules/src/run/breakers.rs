//! Paid actions retain priority. A break paid for once may prompt for
//! several rows, whereas a full break buys exactly the necessary batches.
use super::encounter::ice;
use super::*;
use trace7_cards::{Breaker, Class, Cost, Modifier, Pump, RunnerEffect};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Selection {
    source: Uid,
    left: u8,
    optional: bool,
}

fn boosted(r: &Run, uid: Uid) -> i16 {
    r.boosts
        .iter()
        .find(|(source, _)| *source == uid)
        .map_or(0, |(_, amount)| *amount)
}

pub fn strength(g: &Game, uid: Uid) -> Option<i16> {
    let p = g.piece(uid)?;
    let c = p.id.card();
    let mut value = c.strength?;
    let rule = definition(p.id)?;
    if let Some(ice) = rule.ice {
        for modifier in rule.modifiers {
            match modifier {
                Modifier::LoseStrengthPerVirus => value -= p.virus,
                Modifier::StrengthPerAdvancement => value += p.advancement,
                Modifier::StrengthWhenAlone(n)
                    if g.servers
                        .iter()
                        .any(|s| matches!(s.ice.as_slice(),[only] if only.uid==uid)) =>
                {
                    value += n
                }
                Modifier::StrengthWhenAdvanced { minimum, bonus } if p.advancement >= *minimum => {
                    value += bonus
                }
                _ => {}
            }
        }
        if ice.remote_strength != 0
            && g.servers
                .iter()
                .any(|s| !central(&s.id) && s.ice.iter().any(|q| q.uid == uid))
        {
            value += ice.remote_strength;
        }
        if let Some(r) = &g.run
            && r.ice == Some(uid)
        {
            value -= r.weakened;
        }
    } else {
        for &m in rule.modifiers {
            match m {
                Modifier::StrengthOnInstall(n) if p.installed == g.serial => value += n,
                Modifier::StrengthPerPower => value += p.power,
                _ => {}
            }
        }
        if rule.modifiers.contains(&Modifier::CoreStrength) {
            value += i16::from(g.runner.core)
        }
        if rule.modifiers.contains(&Modifier::IcebreakerStrength) {
            value += amount(g, Pump::Icebreakers);
        }
        if rule.modifiers.contains(&Modifier::HeapFracterStrength) {
            value += g
                .runner
                .discard
                .iter()
                .filter(|p| p.id.card().has_subtype("fracter"))
                .count() as i16;
        }
        if let Some(r) = &g.run {
            value += boosted(r, uid);
        }
    }
    Some(value)
}

fn amount(g: &Game, pump: Pump) -> i16 {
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

pub(super) fn options(g: &Game, r: &Run, out: &mut Vec<Action>) {
    let Ok((ice_uid, d)) = ice(g) else { return };
    let Some(ice) = g.piece(ice_uid) else { return };
    let Some(text) = definition(ice.id) else {
        return;
    };
    let fracter = text.modifiers.contains(&Modifier::OnlyFracter);
    let left = r.subs.iter().filter(|s| live(s)).count();
    let limit = printed_limit(r, text.modifiers);
    let money = available(g);
    let ice_strength = strength(g, ice_uid).unwrap_or_default();
    for p in g.rig.iter().filter(|p| p.faceup) {
        let Some(card) = definition(p.id) else {
            continue;
        };
        for (index, a) in card.abilities.iter().enumerate() {
            if a.once && p.used == Some(g.serial) {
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
            let can_break =
                left > 0 && limit > 0 && (!fracter || p.id.card().has_subtype("fracter"));
            let legal = match a.effects {
                [Effect::WeakenIce(_)] => true,
                [Effect::Runner(RunnerEffect::BreakHost(_))] => {
                    p.host == Some(ice_uid) && can_break
                }
                [Effect::Runner(RunnerEffect::BreakAny(_))] => can_break,
                [Effect::Runner(RunnerEffect::TrashEncounteredIce { maximum })] => {
                    ice_strength <= *maximum
                }
                _ => false,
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
        if left > 0
            && limit > 0
            && matches(ice, b.class)
            && b.break_count > 0
            && (!fracter || p.id.card().has_subtype("fracter"))
        {
            let diff = ice_strength - strength(g, uid).unwrap_or_default();
            if diff <= 0 || pump > 0 {
                let times = if diff > 0 { (diff - 1) / pump + 1 } else { 0 };
                let boost = times * b.pump_cost;
                let cost = boost + b.break_cost * left.div_ceil(usize::from(b.break_count)) as i16;
                if cost <= money && left <= limit {
                    out.push(Action::Encounter(Choice::FullBreak { uid, cost, boost }));
                }
                if diff <= 0 && b.break_cost <= money {
                    out.push(Action::Encounter(Choice::Break {
                        uid,
                        cost: b.break_cost,
                        count: b.break_count.min(limit as u8),
                    }));
                }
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
            let r = current(g)?;
            if n > 0 {
                boost(r, uid, n);
            }
            for row in r.subs.iter_mut().filter(|s| live(s)) {
                break_row(row, uid);
            }
            used(r, uid, b);
        }
        (EncounterIce, Encounter(Choice::Break { uid, cost, count })) => {
            let b = g
                .piece(uid)
                .and_then(|p| breaker(g, p.id))
                .ok_or("Missing breaker")?;
            crate::pay::ability_pay(g, uid, cost)?;
            let r = current(g)?;
            used(r, uid, b);
            select(r, uid, count)?;
        }
        (EncounterIce, Encounter(Choice::ClickBreak(cost))) => {
            let (uid, _) = ice(g)?;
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
            select(current(g)?, uid, 1)?;
        }
        (EncounterIce, Encounter(Choice::CreditBreak(cost))) => {
            let (uid, _) = ice(g)?;
            payment(g, cost)?;
            select(current(g)?, uid, 1)?;
        }
        (EncounterIce, Action::Ability { uid, index }) => ability(g, uid, index)?,
        (Break, Encounter(Choice::Sub(i))) => select_row(current(g)?, Some(i))?,
        (Break, Encounter(Choice::Done)) => select_row(current(g)?, None)?,
        _ => return Err("Invalid break action"),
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
    if ability.once {
        p.used = Some(serial);
    }
    match ability.cost {
        Cost::Virus(n) => p.virus -= i16::from(n),
        Cost::Power(n) => p.power -= i16::from(n),
        Cost::TakeTags(n) => g.tag(n)?,
        Cost::TrashAndPay(n) => {
            crate::pay::ability_pay(g, uid, n)?;
            g.trash(uid)?;
        }
        _ => return Err("Unexpected encounter cost"),
    }
    for &instruction in ability.effects {
        match instruction {
            Effect::Runner(RunnerEffect::BreakAny(n) | RunnerEffect::BreakHost(n)) => {
                let modifiers = definition(g.piece(target).ok_or("Missing encountered ice")?.id)
                    .ok_or("Missing ice text")?
                    .modifiers;
                let r = current(g)?;
                select(r, uid, n.min(printed_limit(r, modifiers) as u8))?;
            }
            Effect::Runner(RunnerEffect::TrashEncounteredIce { .. }) => {
                let p = g.piece(target).ok_or("Missing encountered ice")?;
                if !definition(p.id)
                    .is_some_and(|d| d.modifiers.contains(&Modifier::CannotRunnerTrash))
                {
                    g.trash_by(Side::Runner, target)?;
                    g.trashed_corp_this_turn = true;
                    // Removing the encountered ice ends the encounter, but
                    // both players must finish the current paid window.
                    current(g)?.open(Window::Displaced);
                }
            }
            _ => effect(g, uid, instruction)?,
        }
    }
    Ok(())
}
