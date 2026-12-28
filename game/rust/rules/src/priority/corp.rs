//! Advice for a newly opened choice. An explicit answer, including one
//! restored from a save, is always validated against the actual branches.
use crate::{Event, Game, Piece, Uid, definition};
use trace7_cards::{ability::Requirement, eligibility::AccessBenefit, orders::Placement};

/// Independent counters can flatline the Runner before a jack out.
/// Count each physical agenda once, using only its currently payable
/// offers. Prevention can still intervene between the damage events.
pub(super) fn lethal_counters(
    g: &Game,
    actions: &[crate::Action],
    prior: Option<&super::IcePass>,
) -> Option<usize> {
    use trace7_cards::{Cost, Effect};
    let run = g.run.as_ref()?;
    if actions.len() < 2
        || (run.phase != crate::run::Window::EncounterIce && g.corp_agenda_text().nth(1).is_none())
    {
        return None;
    }
    let mut grip = g.runner.hand.len();
    let mut last = None;
    for source in g.corp_agenda_text().filter(|p| p.agenda > 0) {
        let hit = actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| {
                let crate::Action::Ability { uid, index } = a else {
                    return None;
                };
                if *uid != source.uid || prior.is_some_and(|p| p.matches(a)) {
                    return None;
                }
                let ability = g.printed_ability(source, *index)?.ability;
                match (ability.requirement, ability.cost, ability.effects()) {
                    (Some(Requirement::OncePerRun), Cost::Agenda(_), [Effect::Damage(_, n)]) => {
                        Some((i, usize::from(*n)))
                    }
                    _ => None,
                }
            })
            .max_by_key(|&(_, n)| n);
        if let Some((i, damage)) = hit {
            if damage > grip {
                return Some(i);
            }
            grip -= damage;
            last = Some(i);
        }
    }
    // Only inspect the ice if a counter is payable and could make
    // otherwise survivable subroutines lethal.
    let i = last?;
    let damage = run.damage_before_end_run(g)?;
    (damage > grip && damage <= g.runner.hand.len()).then_some(i)
}

/// Keep the window if a private card could make the ability useful. Skipping
/// must not reveal whether a facedown card has an eligible printed subtype.
pub(super) fn useful_target(g: &Game, source: &Piece, target: Requirement) -> bool {
    let concealed = match target {
        Requirement::Archives => g.corp.discard.iter().any(|p| !p.faceup),
        Requirement::TemporaryRezTarget => g.corp_targets().any(|p| !p.faceup && !p.rezzed),
        Requirement::InstallableIce => {
            !g.corp.hand.is_empty() || g.corp.discard.iter().any(|p| !p.faceup)
        }
        Requirement::AdvancementTarget(placement) => g.corp_targets().any(|p| {
            !p.rezzed
                && !p.faceup
                && (placement != Placement::PreviouslyInstalled || p.installed != g.serial)
        }),
        _ => false,
    };
    concealed || g.requirement_met(source, target)
}

/// Declining still resolves the printed no branch. In particular, the
/// mandatory part of an access can deal damage even if a purge does nothing.
pub(crate) fn decline_trigger(g: &Game, uid: Uid, event: Event) -> bool {
    let Some(card) = g.piece(uid) else {
        return false;
    };
    let benefit = definition(g.ability_print(card)).and_then(|d| d.timing.access_benefit);
    match (event, benefit) {
        (Event::AccessedInstalled, Some(AccessBenefit::PerAdvancement)) => card.advancement == 0,
        (Event::Accessed, Some(AccessBenefit::Purge)) => !g.has_purge_effect(),
        _ => false,
    }
}
