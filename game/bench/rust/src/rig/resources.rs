//! Runner reactions that interrupt another side's turn or a basic action.
use super::{Action, Game, Phase, RUNNER, Rig, Side, card};

const SHELTER: &str = "lago_paranoa_shelter";
pub(crate) const BANKHAR: &str = "tsakhia_bankhar_gantulga";

/// Count the first root placement even without an active copy. Called only
/// after all replacement choices have resolved, before any Corp listeners.
pub(crate) fn root_install(rig: &mut Rig, serial: u32) {
    if rig.first_root.replace(serial) != Some(serial) {
        rig.shelter_pending = rig.pieces.iter().enumerate().any(|(i, p)| {
            card(p.id).id == SHELTER
                && !rig
                    .muted
                    .iter()
                    .any(|&(slot, end)| slot == i && end >= serial)
        });
    }
}

pub(crate) fn waits(g: &Game) -> bool {
    g.rig.shelter_pending && !g.deal.runner.deck.is_empty()
}

/// Move this occurrence to the shared install window before a nested
/// installation can begin. A later card cannot inherit the original offer.
pub(crate) fn match_shelter(
    g: &mut Game,
    window: &mut crate::reactions::Window,
) -> Result<(), &'static str> {
    if std::mem::take(&mut g.rig.shelter_pending) {
        let slot = g
            .rig
            .pieces
            .iter()
            .position(|p| card(p.id).id == SHELTER)
            .ok_or("Missing Shelter listener")?;
        window.push(crate::reactions::Source::rig(g, slot)?, "install", shelter);
    }
    Ok(())
}

fn shelter(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.deal.runner.deck.is_empty() {
        return crate::reactions::resume(g);
    }
    g.rig.resource_choice = Some(a.rig.ok_or("Missing Shelter slot")?);
    g.phase = Phase::RigChoice;
    Ok(())
}

/// An install subroutine is not finished until the Runner's first-root
/// reaction resolves. In particular, don't pass the ice or count the
/// subroutine towards Raindrops before the mill and draw have completed.
pub(crate) fn during_encounter(g: &mut Game) -> Result<bool, &'static str> {
    if !g.rig.shelter_pending || !crate::encounter::placing(g) {
        return Ok(false);
    }
    if !matches!(g.phase, Phase::Response | Phase::EncounterChoice) {
        return Err("Unsupported simultaneous install during encounter");
    }
    during_run(g, Phase::EncounterIce)
}

pub(crate) fn during_run(g: &mut Game, resume: Phase) -> Result<bool, &'static str> {
    if !g.rig.shelter_pending {
        return Ok(false);
    }
    g.rig.shelter_pending = false;
    offer(g)?;
    if g.phase != Phase::RigChoice {
        return Ok(false);
    }
    g.rig.shelter_run = Some(resume);
    Ok(true)
}

/// The card moved out of Ob's search and is installed but not rezzed yet.
/// Resolve the installation listeners before returning to the free rez.
pub(crate) fn during_ob(
    g: &mut Game,
    ob: crate::identity::ob::Offer,
) -> Result<bool, &'static str> {
    if !g.rig.shelter_pending {
        return Ok(false);
    }
    if g.run.is_some() || g.rig.shelter_ob.is_some() {
        return Err("Unsupported Ob Shelter install during a run");
    }
    g.rig.shelter_pending = false;
    offer(g)?;
    if g.phase != Phase::RigChoice {
        return Ok(false);
    }
    g.identity.ob = None;
    g.rig.shelter_ob = Some(ob);
    Ok(true)
}

/// The active Corp resolves its install reactions before the Runner.
pub(crate) fn after_install(g: &mut Game) -> Result<(), &'static str> {
    if !g.rig.shelter_pending {
        return Ok(());
    }
    if g.active != Side::Corp || g.run.is_some() {
        // Runner priority comes first here. With no card to mill, the
        // install still counts, but never interrupts a pending Corp choice.
        if g.deal.runner.deck.is_empty() {
            g.rig.shelter_pending = false;
            return Ok(());
        }
        return Err("Unsupported Shelter install during a run or Runner action");
    }
    if crate::servers::roots::humanoid::between_installs(g) {
        g.rig.shelter_pending = false;
        return offer(g);
    }
    // A Teia's bonus installation may itself ask what to replace. The
    // original root reaction still waits for that Corp choice to finish.
    if matches!(g.phase, Phase::Teia | Phase::RootChoice | Phase::Identity)
        || (g.phase == Phase::Replace && g.servers.teia_replacing())
    {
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
    offer(g)
}

fn offer(g: &mut Game) -> Result<(), &'static str> {
    if g.winner.is_some() || g.deal.runner.deck.is_empty() {
        return Ok(());
    }
    let Some(slot) = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .position(|(i, p)| card(p.id).id == SHELTER && !super::muted(g, i))
    else {
        return Ok(());
    };
    g.rig.resource_choice = Some(slot);
    g.side = Side::Runner;
    g.phase = Phase::RigChoice;
    Ok(())
}

pub(super) fn choices(g: &Game, slot: usize, out: &mut Vec<Action>) {
    if card(g.rig.pieces[slot].id).id == BANKHAR {
        for mode in g.servers.iter().map(|s| s.id).chain(["decline"]) {
            out.push(Action {
                kind: "choice",
                mode: Some(mode),
                purpose: Some("targetServer"),
                ..Default::default()
            });
        }
        return;
    }
    if card(g.rig.pieces[slot].id).id == "methuselah" {
        for (i, &id) in g.deal.runner.hand.iter().enumerate() {
            if card(id).kind == super::Kind::Hardware {
                out.push(Action {
                    kind: "select",
                    id: Some(id),
                    hand: Some(i),
                    purpose: Some("trash"),
                    ..Default::default()
                });
            }
        }
        out.push(Action {
            kind: "choice",
            mode: Some("decline"),
            purpose: Some("trash"),
            ..Default::default()
        });
        return;
    }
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
        BANKHAR => {
            g.rig.bankhar = a.mode.filter(|&s| s != "decline").map(|s| (g.serial, s));
            g.phase = Phase::Trigger;
            super::resume_triggers(g)
        }
        "supercorridor" => {
            if accepted {
                g.credits[RUNNER] += 2;
            }
            g.phase = Phase::Trigger;
            super::resume_triggers(g)
        }
        "methuselah" => {
            if let Some(i) = a.hand {
                let heap = g.discard[RUNNER].len();
                g.discard[RUNNER].push(g.deal.runner.hand.remove(i));
                if crate::encounter::reactions::grip_trash(
                    g,
                    heap,
                    crate::encounter::Resume::Methuselah(slot),
                )? {
                    return Ok(());
                }
                return store(g, slot);
            }
            g.phase = Phase::Initiation;
            Ok(())
        }
        SHELTER => {
            if accepted {
                let id = g.deal.runner.deck.remove(0);
                let heap = g.discard[RUNNER].len();
                g.discard[RUNNER].push(id);
                if crate::encounter::reactions::grip_trash(
                    g,
                    heap,
                    crate::encounter::Resume::Shelter(g.rig.shelter_run.unwrap_or(Phase::Response)),
                )? {
                    return Ok(());
                }
                return after_mill(g);
            }
            resume_install(g)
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

pub(crate) fn store(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    let p = g
        .rig
        .pieces
        .get_mut(slot)
        .filter(|p| card(p.id).id == "methuselah")
        .ok_or("Missing Methuselah after trash")?;
    p.credit += 2;
    p.used = Some(g.serial);
    g.phase = Phase::Initiation;
    g.side = Side::Runner;
    Ok(())
}

pub(crate) fn after_mill(g: &mut Game) -> Result<(), &'static str> {
    let phase = g.rig.shelter_run.unwrap_or(Phase::Response);
    super::draw::then(g, 1, phase, resume_install)
}

pub(super) fn resume_install(g: &mut Game) -> Result<(), &'static str> {
    if crate::reactions::current(g, "install") {
        return crate::reactions::resume(g);
    }
    if let Some(phase) = g.rig.shelter_run.take() {
        if phase == Phase::EncounterIce {
            return crate::encounter::resume_install(g);
        }
        g.side = Side::Corp;
        g.phase = phase;
        return Ok(());
    }
    g.side = Side::Corp;
    g.phase = Phase::Response;
    if let Some(ob) = g.rig.shelter_ob.take() {
        return crate::identity::ob::after_install(g, ob);
    }
    if crate::corp::agendas::powers(g) {
        return crate::corp::agendas::after_install(g);
    }
    if crate::servers::roots::humanoid::between_installs(g) {
        g.phase = Phase::RootChoice;
        return Ok(());
    }
    if g.servers.warm.is_some() {
        return crate::servers::roots::turn::warm::complete(g);
    }
    if g.resolving.is_some() {
        crate::effects::after_corp_install(g)
    } else {
        Ok(())
    }
}
