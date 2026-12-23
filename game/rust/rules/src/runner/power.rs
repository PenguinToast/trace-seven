//! Buy a quantity of counters as one payment. The amount hint reads
//! rezzed defenses only and is captured before any funding interruption.
use super::{Choice, INVALID, Pending, finish, interrupt};
use crate::{Action, Game, Result, Uid, definition, pay, run};
use trace7_cards::{
    Modifier,
    ice::{Budget, Defense},
};

pub(super) fn purchase(g: &mut Game, source: Uid) -> Result<()> {
    let p = g.piece(source).ok_or(INVALID)?;
    let terms = definition(p.id)
        .and_then(|d| d.power_purchase)
        .ok_or(INVALID)?;
    let budget = Budget {
        credits: pay::ability(g, source),
        strength: run::strength(g, source).unwrap_or_default(),
        power: p.power,
    };
    let current = g
        .run
        .as_ref()
        .filter(|r| {
            r.phase == run::Window::ApproachIce
                || (r.phase == run::Window::EncounterIce && g.break_limits(source).total > 0)
        })
        .and_then(|r| r.ice);
    let mut defense = g
        .servers
        .iter()
        .flat_map(|s| &s.ice)
        .filter(|ice| {
            ice.rezzed
                && !definition(ice.id).is_some_and(|d| {
                    d.modifiers.iter().any(
                        |m| matches!(m, Modifier::NoAiBreak(n) if ice.advancement >= i16::from(*n)),
                    )
                })
        })
        .filter_map(|ice| {
            Some(Defense {
                current: current == Some(ice.uid),
                strength: run::strength(g, ice.uid)?,
                rows: run::live_subroutines(g, ice).count(),
            })
        });
    let preferred = (terms.suggest)(&budget, &mut defense);
    interrupt(g, Pending::BuyPower { source, preferred })
}

pub(super) fn options(g: &Game, source: Uid, out: &mut Vec<Action>) {
    out.extend((0..=pay::ability(g, source)).map(|n| Action::Runner(Choice::Amount(n))));
}

pub(super) fn resume(g: &mut Game, source: Uid, choice: &Choice) -> Result<()> {
    let Choice::Amount(n) = *choice else {
        return Err(INVALID);
    };
    if n > 0 {
        pay::ability_pay(g, source, n)?;
        let p = g.piece_mut(source).ok_or(INVALID)?;
        p.power = p.power.checked_add(n).ok_or(INVALID)?;
    }
    finish(g)
}
