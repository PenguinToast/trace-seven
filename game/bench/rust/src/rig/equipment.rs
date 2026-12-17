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

pub(super) fn check_install(g: &Game, id: CardId) -> Result<(), &'static str> {
    let console = programs::matches(id, "console");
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
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct InstallCounters {
    virus: Option<u16>,
    power: Option<u16>,
    credit: i16,
}

pub(super) fn installed(
    g: &mut Game,
    id: CardId,
    first_program: bool,
    paid: i16,
) -> Result<(), &'static str> {
    if programs::matches(id, "companion")
        && g.rig.companion.replace(g.serial) != Some(g.serial)
        && g.rig.pieces.iter().any(|p| card(p.id).id == "keiko")
    {
        g.credits[RUNNER] += 1;
    }
    let virus = card(id).kind == Kind::Program && programs::matches(id, "virus");
    let first_virus = virus && g.rig.first_virus.replace(g.serial) != Some(g.serial);
    let virus_trigger = virus
        && g.rig.pieces.iter().enumerate().any(|(i, p)| {
            (card(p.id).id == "cookbook" && !super::muted(g, i))
                || (first_virus && card(p.id).id == "avgustina_ivanovskaya")
        });
    let az = super::az_applies(g, id) && g.rig.az_discount != Some(g.serial);
    let environment = matches!(card(id).kind, Kind::Program | Kind::Hardware)
        && g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "environmental_testing");
    let lily = first_program && g.rig.pieces.iter().any(|p| card(p.id).id == "lilypad");
    let masterwork = card(id).kind == Kind::Hardware
        && g.rig.first_hardware.replace(g.serial) != Some(g.serial)
        && g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "masterwork_v37");
    let bling = paid == 0
        && !g.deal.runner.deck.is_empty()
        && g.rig.pieces.iter().any(|p| card(p.id).id == "bling");
    let groove = g.delayed.groove.filter(|_| card(id).cost.unwrap_or(0) > 0);
    if !virus_trigger && !environment && !az && !lily && !masterwork && !bling && groove.is_none() {
        if card(id).id == "read_write_share" {
            super::nested::share(g, g.rig.pieces.len() - 1, false);
        } else if card(id).id == "boomerang" {
            super::nested::mark_ice(g, g.rig.pieces.len() - 1);
        } else if card(id).id == "muse" {
            if g.rig
                .offer
                .is_some_and(|o| card(o.source).id.starts_with("arissana_"))
            {
                return Err("Unsupported temporary Muse program and hosted install");
            }
            super::nested::muse(g, g.rig.pieces.len() - 1);
        }
        return Ok(());
    }
    // A paid install keeps the interrupted window in its offer. A separate
    // event, access reaction, or pending trigger queue needs its own resume.
    let paid_lily = lily
        && !environment
        && !az
        && g.rig
            .offer
            .is_some_and(|offer| offer.resume.window().is_some());
    let run_hardware = masterwork
        && !environment
        && !az
        && g.rig
            .offer
            .is_some_and(|o| card(o.source).id == "masterwork_v37");
    let paid_bling = bling
        && !environment
        && !az
        && !lily
        && !masterwork
        && (g.rig.offer.is_some() || g.rig.nested.resume().is_some());
    if (g.resolving.is_some_and(|id| card(id).id != "the_price") && !run_hardware && !paid_bling)
        || (g.run.is_some() && !paid_lily && !run_hardware && !paid_bling)
        || !g.rig.triggers.is_empty()
        || matches!(
            card(id).id.as_str(),
            "pan_weave"
                | "wake_implant_v2a_jrj"
                | "hippocampic_mechanocytes"
                | "begemot"
                | "marrow"
                | "ghosttongue"
                | "zenit_chip_jz_2mj"
                | "basilar_synthgland_2kvj"
                | "keiko"
                | "muse"
                | "read_write_share"
        )
    {
        return Err("Unsupported simultaneous Runner install effects");
    }
    // Recurring credits arrive at placement, before the install window.
    // Counters granted by the entering card's install ability are delayed
    // until that ability resolves in the chosen order with other listeners.
    let i = g.rig.pieces.len() - 1;
    let incoming = &mut g.rig.pieces[i];
    let counters = InstallCounters {
        virus: incoming.virus.take(),
        power: incoming.power.take(),
        credit: if super::credits::recurring(&card(id).id).is_some() {
            0
        } else {
            std::mem::take(&mut incoming.credit)
        },
    };
    if counters.virus.is_some()
        || counters.power.is_some()
        || counters.credit > 0
        // These install triggers enter the queue even without a live target.
        || matches!(card(id).id.as_str(),"boomerang"|"hush"|"debbie_downtown_moreira"|"valentina_ferreira_carvalho")
    {
        g.rig.triggers.push(super::Trigger::Installed(i));
    }
    if az {
        g.rig.triggers.push(super::Trigger::Identity);
    }
    for (n, p) in g.rig.pieces.iter().enumerate() {
        if environment && card(p.id).id == "environmental_testing"
            || lily && card(p.id).id == "lilypad"
            || masterwork && card(p.id).id == "masterwork_v37"
            || bling && card(p.id).id == "bling"
            || virus && card(p.id).id == "cookbook" && !super::muted(g, n)
            || first_virus && card(p.id).id == "avgustina_ivanovskaya"
        {
            g.rig.triggers.push(super::Trigger::Installed(n));
        }
    }
    if let Some(event) = groove {
        let slot = g.discard[RUNNER]
            .iter()
            .rposition(|&id| id == event)
            .ok_or("Unsupported In the Groove after heap removal")?;
        g.rig.triggers.push(super::Trigger::Groove(event, slot));
    }
    g.rig.install_triggers = Some(counters);
    super::advance_triggers(g)?;
    if g.rig.triggers.is_empty() && g.phase != Phase::Effect && g.rig.challenge.is_none() {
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
    if card(p.id).id == "bling" {
        if !g.deal.runner.deck.is_empty() {
            super::nested::bling(g, i);
        }
    } else if card(p.id).id == "masterwork_v37" {
        if matches!(g.phase, Phase::Action | Phase::Response)
            && g.run.is_none()
            && g.resolving.is_none()
            && g.rig.offer.is_none()
            && g.rig.nested.resume().is_none()
        {
            super::draw::draw(g, 1, false)?;
        } else {
            g.deal.draw(false, 1)?;
        }
    } else if card(p.id).id == "avgustina_ivanovskaya" {
        super::challenge::Sabotage::Avgustina.begin(g);
    } else if card(p.id).id == "cookbook" {
        super::challenge::cookbook(g, i);
    } else if card(p.id).id == "lilypad" {
        super::nested::lilypad(g, i);
    } else if card(p.id).id == "boomerang" {
        super::nested::mark_ice(g, i);
    } else if card(p.id).id == "environmental_testing" {
        let counter = p.power.get_or_insert(0);
        *counter += 1;
        if *counter >= 4 {
            super::trash_source(g, i);
            g.credits[RUNNER] += 9;
        }
    } else {
        if let Some(n) = counters.virus {
            *p.virus.get_or_insert(0) += n;
        }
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
        match card(p.id).id.as_str() {
            "devil_charm" | "malandragem" => {}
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
    for p in &mut g.rig.pieces {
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
    if a.kind == "score" || a.access == Some("steal") {
        for p in &g.rig.pieces {
            match card(p.id).id.as_str() {
                "hermes"
                    if a.kind == "score"
                        && g.servers
                            .iter()
                            .any(|s| s.ice.iter().chain(&s.root).any(|q| !q.rezzed)) =>
                {
                    return Err("Unsupported Hermes return to HQ");
                }
                "pantograph" if a.kind == "score" => {
                    return Err("Unsupported Pantograph install on score");
                }
                "marrow" if a.kind == "score" => {
                    return Err("Unsupported Marrow sabotage on score");
                }
                "daeg_first_net_cat"
                    if a.kind == "score"
                        && g.rig.pieces.iter().any(|p| p.power.unwrap_or(0) > 0) =>
                {
                    return Err("Unsupported Daeg charge on score");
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
        && (matches!(a.ability_mode, Some("remove-tag" | "extra-clicks"))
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
