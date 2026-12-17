//! Timing checks for installed Runner cards. A decision whose actual
//! continuation is not implemented must stop before we issue another menu.
use super::{Action, CardId, Game, Kind, Phase, RUNNER, Side, card, programs};

pub(super) fn memory(id: CardId) -> u8 {
    match card(id).id.as_str() {
        "pennyshaver"
        | "dzmz_optimizer"
        | "t400_memory_diamond"
        | "hermes"
        | "amanuensis"
        | "pantograph"
        | "swift"
        | "detente"
        | "virtuoso"
        | "methuselah"
        | "bling"
        | "marrow" => 1,
        "keiko" | "supercorridor" | "lilypad" | "endurance" => 2,
        _ => 0,
    }
}

pub(super) fn check_install(g: &Game, id: CardId, cost: i16) -> Result<(), &'static str> {
    let c = card(id);
    let console = programs::matches(id, "console");
    if c.id == "bling" && cost == 0 && !g.deal.runner.deck.is_empty() {
        return Err("Unsupported Bling free install");
    }
    for p in &g.rig.pieces {
        if console && programs::matches(p.id, "console") {
            if g.rig.memory() + memory(p.id) > g.rig.max_memory() + memory(id) {
                return Err("Unsupported memory overflow after console replacement");
            }
            if card(p.id).id == "madani" && !g.rig.madani.is_empty() {
                return Err("Unsupported replacement of Madani with hosted programs");
            }
            continue;
        }
        match card(p.id).id.as_str() {
            "bling" if cost == 0 && !g.deal.runner.deck.is_empty() => {
                return Err("Unsupported Bling free install");
            }
            "lilypad" if c.kind == Kind::Program && g.rig.first_program != Some(g.serial) => {
                return Err("Unsupported Lilypad draw prompt");
            }
            "avgustina_ivanovskaya" | "cookbook"
                if c.kind == Kind::Program && programs::matches(id, "virus") =>
            {
                return Err("Unsupported virus installation trigger");
            }
            _ => {}
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct InstallCounters {
    virus: Option<u16>,
    power: Option<u16>,
    credit: i16,
}

pub(super) fn installed(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    if programs::matches(id, "companion")
        && g.rig.companion.replace(g.serial) != Some(g.serial)
        && g.rig.pieces.iter().any(|p| card(p.id).id == "keiko")
    {
        g.credits[RUNNER] += 1;
    }
    let az = super::az_applies(g, id) && g.rig.az_discount != Some(g.serial);
    let environment = matches!(card(id).kind, Kind::Program | Kind::Hardware)
        && g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "environmental_testing");
    if !environment && !az {
        return Ok(());
    }
    if g.resolving.is_some()
        || g.run.is_some()
        || !g.rig.triggers.is_empty()
        || matches!(
            card(id).id.as_str(),
            "pan_weave"
                | "wake_implant_v2a_jrj"
                | "hippocampic_mechanocytes"
                | "begemot"
                | "marrow"
                | "zenit_chip_jz_2mj"
                | "basilar_synthgland_2kvj"
                | "keiko"
        )
    {
        return Err("Unsupported simultaneous Runner install effects");
    }
    // Manual timing offers the entering card first, followed by listeners
    // in rig order. No counters have appeared before that decision.
    let i = g.rig.pieces.len() - 1;
    let incoming = &mut g.rig.pieces[i];
    let counters = InstallCounters {
        virus: incoming.virus.take(),
        power: incoming.power.take(),
        credit: std::mem::take(&mut incoming.credit),
    };
    if counters.virus.is_some()
        || counters.power.is_some()
        || counters.credit > 0
        // These install triggers enter the queue even without a live target.
        || matches!(card(id).id.as_str(),"hush"|"debbie_downtown_moreira"|"valentina_ferreira_carvalho")
    {
        g.rig.triggers.push(super::Trigger::Installed(i));
    }
    if az {
        g.rig.triggers.push(super::Trigger::Identity);
    }
    for (n, p) in g.rig.pieces.iter().enumerate() {
        if environment && card(p.id).id == "environmental_testing" {
            g.rig.triggers.push(super::Trigger::Installed(n));
        }
    }
    g.rig.install_triggers = Some(counters);
    super::advance_triggers(g)?;
    if g.rig.triggers.is_empty() {
        g.rig.install_triggers = None;
    }
    Ok(())
}

pub(super) fn resolve_install(
    g: &mut Game,
    i: usize,
    counters: InstallCounters,
) -> Result<(), &'static str> {
    let p = &mut g.rig.pieces[i];
    if card(p.id).id == "environmental_testing" {
        let counter = p.power.get_or_insert(0);
        *counter += 1;
        if *counter >= 4 {
            super::trash_source(g, i);
            g.credits[RUNNER] += 9;
        }
    } else {
        p.virus = counters.virus;
        p.power = counters.power;
        p.credit = counters.credit;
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

pub fn encounter_start(g: &Game, ice: CardId) -> Result<(), &'static str> {
    let tags = &card(ice).subtypes;
    for p in &g.rig.pieces {
        match card(p.id).id.as_str() {
            "airbladex_jsrf_ed" => return Err("Unsupported Airblade encounter prevention"),
            "fransofia_ward" if g.credits[0] >= 15 => {
                return Err("Unsupported Fransofia Ward encounter bypass");
            }
            "curupira" if p.power.unwrap_or(0) >= 3 && programs::ice_type(g, ice, "barrier") => {
                return Err("Unsupported Curupira bypass choice");
            }
            "malandragem"
                if g.points.iter().any(|&n| n >= 4)
                    || g.run
                        .as_ref()
                        .and_then(|r| r.encounter.as_ref())
                        .filter(|e| e.ice == ice)
                        .is_none_or(|e| crate::encounter::strength(e) <= 3) =>
            {
                return Err("Unsupported Malandragem bypass choice");
            }
            "laser_pointer"
                if tags
                    .iter()
                    .any(|s| matches!(s.as_str(), "ap" | "destroyer" | "observer")) =>
            {
                return Err("Unsupported Laser Pointer bypass choice");
            }
            "devil_charm" => return Err("Unsupported Devil Charm encounter choice"),
            "arruaceiras_crew" => {
                return Err("Unsupported paid encounter effect");
            }
            _ => {}
        }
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
    if a.kind == "play"
        && g.side == Side::Runner
        && a.id
            .is_some_and(|id| card(id).kind == Kind::Event && programs::matches(id, "run"))
    {
        let swift = g.rig.first_run_event.replace(g.serial) != Some(g.serial)
            && g.rig.pieces.iter().any(|p| card(p.id).id == "swift");
        for p in &mut g.rig.pieces {
            if card(p.id).id == "debbie_downtown_moreira" {
                if swift {
                    return Err("Unsupported simultaneous Debbie and Swift run-event triggers");
                }
                p.credit += 1;
            }
        }
        if swift {
            g.clicks[RUNNER] += 1;
        }
    }
    if a.kind == "score" || a.access == Some("steal") {
        for p in &g.rig.pieces {
            match card(p.id).id.as_str() {
                "hermes"
                    if g.servers
                        .iter()
                        .any(|s| s.ice.iter().chain(&s.root).any(|q| !q.rezzed)) =>
                {
                    return Err("Unsupported Hermes return to HQ");
                }
                "pantograph" => return Err("Unsupported Pantograph install on score or steal"),
                "marrow" if a.kind == "score" => {
                    return Err("Unsupported Marrow sabotage on score");
                }
                "daeg_first_net_cat" if g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) => {
                    return Err("Unsupported Daeg charge on score or steal");
                }
                "mystic_maemi" | "paladin_poemu" | "trickster_taka"
                    if a.access == Some("steal") =>
                {
                    return Err("Unsupported companion credits from agenda theft");
                }
                _ => {}
            }
        }
    }
    if g.phase == Phase::End && g.passed && a.kind == "continue" && g.active == Side::Runner {
        for p in &mut g.rig.pieces {
            match card(p.id).id.as_str() {
                "supercorridor" if g.credits[0] == g.credits[1] => {
                    return Err("Unsupported Supercorridor payout");
                }
                _ => {}
            }
        }
    }
    if g.tags > 0
        && (a.kind == "remove-tag"
            || matches!(a.ability_mode, Some("remove-tag" | "extra-clicks"))
            || (a.kind == "ability"
                && a.id == Some(g.identities[1])
                && card(g.identities[1]).id == "virtual_intelligence_p_i_you_can_call_me_vic"))
        && g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "amanuensis" && p.power.unwrap_or(0) > 0)
    {
        return Err("Unsupported Amanuensis draw choice");
    }
    Ok(())
}
