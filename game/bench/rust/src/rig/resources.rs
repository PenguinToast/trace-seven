//! Runner reactions that interrupt another side's turn or a basic action.
use super::{Action, Game, Phase, RUNNER, Rig, Side, card};

const SHELTER: &str = "lago_paranoa_shelter";

/// Count the first root placement even without an active copy. Called only
/// after all replacement choices have resolved, before any Corp listeners.
pub(crate) fn root_install(rig: &mut Rig, serial: u32) {
    if rig.first_root.replace(serial) != Some(serial) {
        rig.shelter_pending = rig.pieces.iter().any(|p| card(p.id).id == SHELTER);
    }
}

pub(crate) fn waits(g: &Game) -> bool {
    g.rig.shelter_pending && !g.deal.runner.deck.is_empty()
}

/// The active Corp resolves its install reactions before the Runner.
pub(crate) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    if !g.rig.shelter_pending {
        return Ok(());
    }
    if g.active != Side::Corp || g.run.is_some() {
        return Err("Unsupported Shelter install during a run or Runner action");
    }
    if matches!(g.phase, Phase::Teia | Phase::RootChoice | Phase::Identity) {
        return Ok(());
    }
    g.rig.shelter_pending = false;
    if g.winner.is_some() || g.deal.runner.deck.is_empty() {
        return Ok(());
    }
    if g.side != Side::Corp
        || !matches!(
            (g.phase, g.resolving),
            (Phase::Response, None) | (Phase::Effect, Some(_))
        )
    {
        return Err("Unsupported nested Shelter install");
    }
    let Some(slot) = g.rig.pieces.iter().position(|p| card(p.id).id == SHELTER) else {
        return Ok(());
    };
    g.rig.resource_choice = Some(slot);
    g.side = Side::Runner;
    g.phase = Phase::RigChoice;
    Ok(())
}

/// A basic action returns to Runner priority once the optional draw resolves.
/// Other tag-removing abilities have their own continuations.
pub(crate) fn after_remove_tag(g: &mut Game) -> Result<(), &'static str> {
    let mut sources = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| card(p.id).id == "amanuensis" && p.power.unwrap_or(0) > 0);
    if let Some((slot, _)) = sources.next() {
        if sources.next().is_some()
            || g.rig
                .pieces
                .iter()
                .any(|p| card(p.id).id == "valentina_ferreira_carvalho")
        {
            return Err("Unsupported simultaneous remove-tag triggers");
        }
        g.rig.resource_choice = Some(slot);
        g.phase = Phase::RigChoice;
    }
    Ok(())
}

pub(super) fn choices(g: &Game, slot: usize, out: &mut Vec<Action>) {
    let shelter = card(g.rig.pieces[slot].id).id == SHELTER;
    for answer in [true, false] {
        out.push(Action {
            kind: "choice",
            purpose: shelter.then_some("optional"),
            answer: Some(answer),
            ..Action::default()
        });
    }
}

pub(super) fn resolve(g: &mut Game, slot: usize, a: Action) -> Result<(), &'static str> {
    let mut options = Vec::new();
    choices(g, slot, &mut options);
    if g.side != Side::Runner || !options.contains(&a) {
        return Err("Invalid resource reaction");
    }
    g.rig.resource_choice = None;
    let accepted = a.answer == Some(true);
    match card(g.rig.pieces[slot].id).id.as_str() {
        SHELTER => {
            if accepted {
                let id = g.deal.runner.deck.remove(0);
                let heap = g.discard[RUNNER].len();
                g.discard[RUNNER].push(id);
                if matches!(card(id).id.as_str(), "steelskin_scarring" | "strike_fund") {
                    crate::encounter::reactions::grip_trash(
                        g,
                        heap,
                        crate::encounter::Resume::Shelter,
                    );
                    return Ok(());
                }
                return after_mill(g);
            }
            resume_install(g)
        }
        "amanuensis" => {
            if accepted {
                *g.rig.pieces[slot].power.as_mut().unwrap() -= 1;
                g.deal.draw(false, 2)?;
            }
            g.phase = Phase::Response;
            Ok(())
        }
        "amelia_earhart" => {
            if accepted {
                super::trash_source(g, slot);
                g.credits[0] = (g.credits[0] - 10).max(0);
            }
            g.phase = Phase::Trigger;
            super::resume_triggers(g)
        }
        _ => Err("Unknown resource reaction"),
    }
}

pub(crate) fn after_mill(g: &mut Game) -> Result<(), &'static str> {
    g.deal.draw(false, 1)?;
    resume_install(g)
}

fn resume_install(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Corp;
    g.phase = Phase::Response;
    if g.resolving.is_some() {
        crate::effects::after_corp_install(g)
    } else {
        Ok(())
    }
}
