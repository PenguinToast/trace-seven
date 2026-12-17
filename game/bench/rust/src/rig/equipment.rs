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

#[derive(Clone, Copy, Debug)]
pub(super) struct InstallCounters {
    talut_target: Option<CardId>,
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
    super::offers::placed(g, id);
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
                || (first_virus
                    && matches!(
                        card(p.id).id.as_str(),
                        "avgustina_ivanovskaya" | "the_nihilist"
                    ))
        });
    let az = super::az_applies(g, id) && g.rig.az_discount != Some(g.serial);
    let talut = if programs::matches(id, "icebreaker") && !programs::matches(id, "ai") {
        g.rig.pieces.iter().enumerate().find_map(|(i, p)| {
            (card(p.id).id == "cybertrooper_talut" && !super::muted(g, i)).then_some(i)
        })
    } else {
        None
    };
    let order_strength = talut.is_some()
        && g.rig
            .pieces
            .last()
            .is_some_and(|p| p.power.is_some() || p.virus.is_some() || card(id).id == "begemot");
    let hiram = card(id).kind == Kind::Hardware
        && card(g.identities[RUNNER]).id == "hiram_0mission_svensson_shadow_of_the_past";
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
    let topan = super::offers::via_topan(g);
    if topan
        && matches!(
            card(id).id.as_str(),
            "borrowed_goods" | "the_class_act" | "muse"
        )
    {
        return Err("Unsupported additional Topan install reaction");
    }
    if !topan
        && !hiram
        && !order_strength
        && !virus_trigger
        && !environment
        && !az
        && !lily
        && !masterwork
        && !bling
        && groove.is_none()
    {
        if talut.is_some() {
            g.rig.pieces.last_mut().unwrap().install_strength += 2;
        }
        if card(id).id == "asmund_pudlat" {
            super::upkeep::search(g, g.rig.pieces.len() - 1, None);
        } else if card(id).id == "read_write_share" {
            super::nested::share(g, g.rig.pieces.len() - 1, false);
        } else if card(id).id == "gamedragon_pro" {
            super::nested::dragon(g, g.rig.pieces.len() - 1, false);
        } else if card(id).id == "boomerang" {
            super::nested::mark_ice(g, g.rig.pieces.len() - 1);
        } else if card(id).id == "muse" {
            super::nested::muse(g, g.rig.pieces.len() - 1);
        }
        return Ok(());
    }
    // A paid install keeps the interrupted window in its offer. A separate
    // event, access reaction, or pending trigger queue needs its own resume.
    let paid_lily = lily
        && !environment
        && !az
        && (g
            .rig
            .offer
            .is_some_and(|offer| offer.resume.window().is_some())
            || (g.rig.tree_install && !virus_trigger && !bling && groove.is_none()));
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
        && (g.rig.offer.is_some()
            || g.rig.nested.resume().is_some()
            // Success-event installs already return through after_run_mode.
            || g.run.is_some() && super::event_install(g) && !virus_trigger && groove.is_none());
    let in_muse = g.rig.muse_pending.is_some() || card(id).id == "muse";
    // A paid install or successful run may pause at Cookbook. Both
    // retain the outer continuation until the Runner answers. An event
    // returns to its remaining installs, Gachapon to its keep selection.
    let success_install = super::event_install(g) && g.run.is_some() && g.rig.offer.is_none();
    let nested_cookbook = (g.rig.nested.resume().is_some() || success_install)
        && g.rig.pieces.last().is_some_and(|p| {
            // Success events resume their remaining install modes after
            // either order of printed starting counters and Cookbook.
            (p.virus.is_none() || success_install) && p.power.is_none() && p.credit == 0
        })
        && talut.is_none()
        && groove.is_none()
        && install_damage(id).is_none();
    let paid_cookbook = virus_trigger
        && !environment
        && !az
        && !lily
        && !masterwork
        && !bling
        && (nested_cookbook
            || g.rig
                .offer
                .is_some_and(|o| card(o.source).id == "simulchip"))
        && !g.rig.pieces.iter().any(|p| {
            matches!(
                card(p.id).id.as_str(),
                "avgustina_ivanovskaya" | "the_nihilist"
            )
        });
    let passive_environment = environment
        && (card(id).id == "madani"
            // A paid program with only virus placement and Environmental
            // Testing can resume the interrupted window after either order.
            || (g.rig.nested.resume().is_some()
                && g.rig.pieces.last().is_some_and(|p| p.virus.is_some())
                && !virus_trigger
                && !lily)
            || g.rig.offer.is_some_and(|offer| {
                let source = card(offer.source).id.as_str();
                // These paid abilities both retain their exact window in
                // the offer. With no install effect on the entering program,
                // only Testing and the optional first-program draw can
                // interrupt it. The ordinary install queue owns their order.
                if matches!(source, "self_modifying_code" | "simulchip")
                    && offer.resume.window().is_some()
                    && card(id).kind == Kind::Program
                    && !virus_trigger
                    && talut.is_none()
                    && !matches!(card(id).id.as_str(), "muse" | "hush" | "read_write_share")
                    && g.rig.pieces.last().is_some_and(|p| {
                        p.host.is_none() && p.power.is_none() && p.virus.is_none() && p.credit == 0
                    })
                {
                    return true;
                }
                match card(id).id.as_str() {
                    "azimat" => source.starts_with("arissana_") || source == "simulchip",
                    "cupellation" => source.starts_with("arissana_") || source == "simulchip",
                    "coalescence" | "revolver" => source == "simulchip",
                    "rising_tide" => source == "self_modifying_code",
                    "simulchip" => source == "pantograph",
                    _ => false,
                }
            }))
        && !az
        && !bling
        && !masterwork
        && groove.is_none()
        && g.rig
            .pieces
            .iter()
            .filter(|p| card(p.id).id == "environmental_testing")
            .count()
            == 1;
    // Hermes has no install effect of its own. Stamp Az's discount in
    // the ordinary queue, then resume the interrupted success event.
    let event_hermes = az
        && card(id).id == "hermes"
        && super::event_install(g)
        && !environment
        && !bling
        && !masterwork
        && groove.is_none();
    if (g
        .resolving
        .is_some_and(|id| !matches!(card(id).id.as_str(), "the_price" | "rigging_up"))
        && !run_hardware
        && !(nested_cookbook && paid_cookbook)
        && !paid_bling
        && !in_muse
        && !event_hermes
        && !passive_environment)
        || (g.run.is_some()
            && !paid_lily
            && !paid_cookbook
            && !run_hardware
            && !paid_bling
            && !in_muse
            && !event_hermes
            && !passive_environment)
        || !g.rig.triggers.is_empty()
        || matches!(card(id).id.as_str(), "hippocampic_mechanocytes" | "keiko")
    {
        return Err("Unsupported simultaneous Runner install effects");
    }
    // Recurring credits arrive at placement, before the install window.
    // Counters granted by the entering card's install ability are delayed
    // until that ability resolves in the chosen order with other listeners.
    let i = g.rig.pieces.len() - 1;
    let incoming = &mut g.rig.pieces[i];
    let counters = InstallCounters {
        talut_target: talut.map(|_| id),
        virus: incoming.virus.take(),
        power: incoming.power.take(),
        credit: if super::credits::recurring(&card(id).id).is_some() {
            0
        } else {
            std::mem::take(&mut incoming.credit)
        },
    };
    if counters.virus.is_some()
        || install_damage(id).is_some()
        || matches!(card(id).id.as_str(),"gamedragon_pro"|"read_write_share")
        || counters.power.is_some()
        || counters.credit > 0
        // These install triggers enter the queue even without a live target.
        || matches!(card(id).id.as_str(),"muse"|"asmund_pudlat"|"boomerang"|"hush"|"debbie_downtown_moreira"|"valentina_ferreira_carvalho"|"borrowed_goods")
    {
        g.rig.triggers.push(super::Trigger::Installed(i));
    }
    if az || topan || hiram {
        g.rig.triggers.push(super::Trigger::Identity);
    }
    for (n, p) in g.rig.pieces.iter().enumerate() {
        if environment && card(p.id).id == "environmental_testing"
            || talut == Some(n)
            || lily && card(p.id).id == "lilypad"
            || masterwork && card(p.id).id == "masterwork_v37"
            || bling && card(p.id).id == "bling"
            || virus && card(p.id).id == "cookbook" && !super::muted(g, n)
            || first_virus
                && matches!(
                    card(p.id).id.as_str(),
                    "avgustina_ivanovskaya" | "the_nihilist"
                )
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
    let installing_event = g.phase == Phase::Effect && g.resolving.is_some();
    g.rig.install_triggers = Some(counters);
    super::advance_triggers(g)?;
    if g.rig.triggers.is_empty()
        && (g.phase != Phase::Effect || installing_event)
        && g.phase != Phase::Damage
        && g.rig.drawing.is_none()
        && g.rig.challenge.is_none()
        && g.rig.upkeep_choice.is_none()
    {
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
    if card(p.id).id == "cybertrooper_talut" {
        // Environmental Testing can leave play before this trigger, so
        // the entering breaker need not be at its original rig index.
        let target = g
            .rig
            .pieces
            .last_mut()
            .filter(|p| Some(p.id) == counters.talut_target && p.installed == g.serial)
            .ok_or("Unsupported changed Talut install target")?;
        target.install_strength += 2;
    } else if card(p.id).id == "bling" {
        if !g.deal.runner.deck.is_empty() {
            super::nested::bling(g, i);
        }
    } else if card(p.id).id == "muse" {
        super::nested::muse(g, i);
    } else if card(p.id).id == "borrowed_goods" {
        if g.tags == 0 {
            crate::identity::check_tag_install(g)?;
            if crate::identity::take_tag(g)? {
                g.rig.borrowed_tag = true;
            }
        }
    } else if card(p.id).id == "valentina_ferreira_carvalho" {
        if super::valentina_live(g)
            && (super::offers::via_topan(g)
                || g.resolving.is_some_and(|id| card(id).id == "the_price"))
        {
            g.rig.valentina_offer = g.rig.offer.take().map(|offer| (offer, None));
            g.rig.tag = Some(super::tags::Pending::Valentina(i));
            g.phase = Phase::RigChoice;
        }
    } else if card(p.id).id == "read_write_share" {
        super::nested::share(g, i, false);
    } else if let Some((amount, core)) = install_damage(p.id) {
        crate::encounter::take(
            g,
            amount,
            core,
            Side::Runner,
            crate::encounter::Resume::InstallQueue(super::choice_phase(g)),
        )?;
    } else if card(p.id).id == "masterwork_v37" {
        if super::draw::interrupt(g, 1, super::draw::Resume::Success { credits: 0 })? {
            return Ok(());
        }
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
    } else if card(p.id).id == "the_nihilist" {
        *p.virus.get_or_insert(0) += 2;
    } else if card(p.id).id == "asmund_pudlat" {
        super::upkeep::search(g, i, None);
    } else if card(p.id).id == "avgustina_ivanovskaya" {
        super::challenge::Sabotage::Avgustina.begin(g);
    } else if card(p.id).id == "cookbook" {
        super::challenge::cookbook(g, i);
    } else if card(p.id).id == "lilypad" {
        super::nested::lilypad(g, i);
    } else if card(p.id).id == "boomerang" {
        super::nested::mark_ice(g, i);
    } else if card(p.id).id == "gamedragon_pro" {
        super::nested::dragon(g, i, false);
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
    Ok(())
}
