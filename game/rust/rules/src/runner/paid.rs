//! Paid Runner abilities resolve without spending a click or advancing
//! the open window. Encounter-only costs are handled by the run rules.
use super::{Ability, Action, Cost, Game, INVALID, Result, Runner, Uid, active};
use crate::{eligibility, pay};

fn ability(g: &Game, uid: Uid, index: usize) -> Option<&'static Ability> {
    let p = paid_sources(g).find(|p| p.uid == uid)?;
    eligibility::paid(g, p, index)
}

fn price(a: &Ability) -> Option<i16> {
    match a.cost {
        Cost::Pay(cost) | Cost::TrashAndPay(cost) if cost > 0 => Some(cost),
        _ => None,
    }
}

pub fn ability_price(g: &Game, action: &Action) -> Option<(Uid, i16)> {
    if let (
        Some(super::Pending::BuyPower { source, .. }),
        Action::Runner(super::Choice::Amount(n)),
    ) = (&g.runner_pending, action)
    {
        return (*n > 0).then_some((*source, *n));
    }
    let Action::Ability { uid, index } = *action else {
        return None;
    };
    Some((uid, price(ability(g, uid, index)?)?))
}

pub fn is_paid(g: &Game, uid: Uid, index: usize) -> bool {
    ability(g, uid, index).is_some()
}

fn paid_sources(g: &Game) -> impl Iterator<Item = &crate::Piece> {
    active(g).chain(
        g.runner
            .resolving
            .iter()
            .filter(move |p| g.run.as_ref().is_some_and(|r| r.source == Some(p.uid))),
    )
}

pub fn paid_abilities(g: &Game, out: &mut Vec<Action>) {
    for p in paid_sources(g) {
        eligibility::offer(g, p, out);
    }
}

pub fn resolve_paid(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let a = ability(g, uid, index).ok_or(INVALID)?;
    if a.requirement == Some(trace7_cards::ability::Requirement::ProgramTrade)
        && !g.trashed_program()
    {
        return super::interrupt(g, super::Pending::TradeProgram { source: uid, index });
    }
    if let Some(cost) = price(a) {
        pay::ability_pay(g, uid, cost)?;
    }
    if a.once {
        let serial = g.serial;
        g.piece_mut(uid).ok_or(INVALID)?.used = Some(serial);
    }
    if matches!(
        a.requirement,
        Some(
            trace7_cards::ability::Requirement::OncePerRunAtThreat { .. }
                | trace7_cards::ability::Requirement::OncePerRun
        )
    ) {
        g.run.as_mut().ok_or(INVALID)?.activated.push(uid);
    }
    match a.cost {
        Cost::AnyInstalledVirus => {
            g.effects(Runner, uid, a.effects())?;
            return super::virus::spend_any(g, uid, super::virus::Then::Done);
        }
        Cost::TrashGrip => {
            return super::interrupt(g, super::Pending::TrashGrip { source: uid, index });
        }
        Cost::RemoveSelf => {
            let p = g.detach(uid)?;
            g.runner.removed.push(p);
        }
        Cost::TrashAndPay(_) => {
            // Capture hosted amounts before the cost clears the source.
            // The effect still resolves after any cost reactions.
            let p = g.piece(uid).ok_or(INVALID)?;
            if let Some(effect) = a.cash_out_effect(g.ability_counters(p)) {
                g.effects(Runner, uid, &[effect])?;
            } else {
                g.effects(Runner, uid, a.effects())?;
            }
            return g.trash_as_cost(uid);
        }
        Cost::Virus(n) => {
            g.effects(Runner, uid, a.effects())?;
            return super::virus::spend(g, uid, n, super::virus::Then::Done);
        }
        // The transfer is committed when the Runner has picked a trojan.
        Cost::Power(_)
            if a.requirement == Some(trace7_cards::ability::Requirement::RehostTrojan) => {}
        Cost::Power(n) => g.piece_mut(uid).ok_or(INVALID)?.spend_power(n)?,
        Cost::Pay(_) => {}
        _ => return Err(INVALID),
    }
    g.effects(Runner, uid, a.effects())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};

    #[test]
    fn paid_targets_are_checked_again_before_consuming_the_source() {
        let mut g = table();
        let search = install(&mut g, "self_modifying_code");
        let recover = install(&mut g, "buffer_drive");
        let crew = install(&mut g, "arruaceiras_crew");
        assert!(is_paid(&g, search, 0));
        assert!(!is_paid(&g, recover, 0));
        // Identical trash and credit cost, but usable only in an encounter.
        assert!(!is_paid(&g, crew, 1));
        g.runner.discard.append(&mut g.runner.deck);
        assert!(is_paid(&g, recover, 0));
        let credits = g.runner.credits;
        assert!(resolve_paid(&mut g, search, 0).is_err());
        assert_eq!(g.runner.credits, credits);
        assert!(g.rig.iter().any(|p| p.uid == search));
    }

    #[test]
    fn tag_removal_is_not_interchangeable_with_a_credit_payout() {
        let mut g = table();
        g.phase = crate::Phase::Response;
        let uid = install(&mut g, "no_free_lunch");
        let remove = Action::Ability { uid, index: 1 };
        assert!(!g.actions().contains(&remove));
        g.tag(1).unwrap();
        let mut gain = restore(&g);
        let pool = g.runner.credits;
        g.apply(remove).unwrap();
        gain.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!((g.runner.tags, g.runner.credits), (0, pool));
        assert_eq!((gain.runner.tags, gain.runner.credits), (1, pool + 3));
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    }
}
