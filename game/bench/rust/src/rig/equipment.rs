//! Timing checks for installed Runner cards. A decision whose actual
//! continuation is not implemented must stop before we issue another menu.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card, programs};

pub(super) fn memory(id: CardId) -> u8 {
    match card(id).id.as_str() {
        "pennyshaver"
        | "aniccam"
        | "rotary"
        | "dzmz_optimizer"
        | "t400_memory_diamond"
        | "hermes"
        | "amanuensis"
        | "carnivore"
        | "masterwork_v37"
        | "pantograph"
        | "swift"
        | "detente"
        | "virtuoso"
        | "methuselah"
        | "bling"
        | "borrowed_goods"
        | "demolisher"
        | "marrow" => 1,
        "keiko" | "supercorridor" | "lilypad" | "endurance" => 2,
        _ => 0,
    }
}

/// The same damage is applied directly or as one ordered install trigger.
pub(super) fn install_damage(id: CardId) -> Option<(usize, bool)> {
    match card(id).id.as_str() {
        "pan_weave" | "wake_implant_v2a_jrj" | "hippocampic_mechanocytes" => Some((1, false)),
        "begemot" | "marrow" | "zenit_chip_jz_2mj" | "ghosttongue" => Some((1, true)),
        "basilar_synthgland_2kvj" => Some((2, true)),
        _ => None,
    }
}

pub(super) fn check_install(g: &Game, id: CardId) -> Result<(), &'static str> {
    let console = programs::matches(id, "console");
    for p in &g.rig.pieces {
        if console
            && programs::matches(p.id, "console")
            && g.rig.memory() + memory(p.id) > g.rig.max_memory() + memory(id)
        {
            return Err("Unsupported memory overflow after console replacement");
        }
    }
    Ok(())
}

pub(super) fn program_in_grip(g: &Game) -> bool {
    g.hand(Side::Runner)
        .iter()
        .any(|&id| card(id).kind == Kind::Program)
}

pub(super) fn host_options(g: &Game, out: &mut Vec<Action>) {
    for (i, &id) in g.hand(Side::Runner).iter().enumerate() {
        if card(id).kind == Kind::Program {
            out.push(Action {
                kind: "select",
                purpose: Some("host"),
                hand: Some(i),
                id: Some(id),
                ..Action::default()
            });
        }
    }
    out.push(Action {
        kind: "choice",
        purpose: Some("host"),
        mode: Some("decline"),
        ..Action::default()
    });
}

pub(super) fn host(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut options = Vec::new();
    host_options(g, &mut options);
    if g.side != Side::Runner || !options.contains(&a) {
        return Err("Invalid program to host on Madani");
    }
    if let Some(i) = a.hand {
        g.rig.madani.push(g.deal.runner.hand.remove(i));
        if program_in_grip(g) {
            return Ok(());
        }
    }
    g.rig.hosting = None;
    g.phase = Phase::Response;
    Ok(())
}

/// Match on-encounter triggers in rig order. Optional costs are checked
/// only when the Runner resolves each trigger, after any strength changes.
pub fn encounter_start(g: &Game, ice: CardId) -> Vec<usize> {
    let site = g
        .run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .map(|e| e.site);
    let tags = &card(ice).subtypes;
    let mut matches = Vec::new();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        if !crate::reactions::triggers(p.id).on_encounter || super::muted(g, i) {
            continue;
        }
        match card(p.id).id.as_str() {
            "alarm_clock"
                if g.rig.run_source == Some(i)
                    && g.run.as_ref().is_some_and(|r| r.encounters == 1) => {}
            "devil_charm" | "malandragem" => {}
            "stick_and_poke" if g.rig.first_encounter != Some(g.serial) => {}
            "baklan_bochkin" if g.run.as_ref().is_some_and(|r| r.encounters == 1) => {}
            "chisel" | "physarum_entangler" if site.is_some() && p.host == site => {}
            "fransofia_ward" if g.credits[0] >= 15 => {}
            "curupira" if programs::ice_type(g, ice, "barrier") => {}
            "afterimage" if p.used != Some(g.serial) && programs::ice_type(g, ice, "sentry") => {}
            "laser_pointer"
                if tags
                    .iter()
                    .any(|s| matches!(s.as_str(), "ap" | "destroyer" | "observer")) => {}
            "backstitching"
                if g.run
                    .as_ref()
                    .is_some_and(|r| Some(r.server) == g.identity.mark) => {}
            _ => continue,
        }
        matches.push(i);
    }
    matches
}

/// A card in the play area is still being paid for until payment completes.
pub fn played(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let first = g.rig.first_event.replace(g.serial) != Some(g.serial);
    let run = programs::matches(id, "run");
    let first_run = run && g.rig.first_run_event.replace(g.serial) != Some(g.serial);
    let mut triggers = 0;
    for i in 0..g.rig.pieces.len() {
        if super::muted(g, i) {
            continue;
        }
        let p = &mut g.rig.pieces[i];
        match card(p.id).id.as_str() {
            "touchstone" if first => {
                p.credit += 1;
                p.used = Some(g.serial);
            }
            "debbie_downtown_moreira" if run => p.credit += 1,
            "swift" if first_run => g.clicks[RUNNER] += 1,
            _ => continue,
        }
        triggers += 1;
    }
    if triggers > 1 {
        return Err("Unsupported simultaneous played-event triggers");
    }
    Ok(())
}

pub fn before_action(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.phase == Phase::Access
        && a.access == Some("ability")
        && a.access_rig.is_some()
        && !(a.purpose == Some("host")
            && a.access_rig
                .and_then(|i| g.rig.pieces.get(i))
                .is_some_and(|p| card(p.id).id == "cupellation"))
    {
        return Err("Unsupported Runner hosting during access");
    }
    Ok(())
}
