//! Match the encounter before either owner acts. Each printed or selected
//! instruction opens its own prevention window.
use super::*;
use crate::reactions::{
    self as windows, BeforeEncounter, EncounterListener::*, Source, Window, triggers,
};
use crate::rig::{self, credits};

#[derive(Clone, Copy, Debug)]
pub(super) enum Prompt {
    Rig(usize),
    Event,
}

fn threat(g: &Game) -> bool {
    g.points.iter().any(|&n| n >= 4)
}

pub(super) fn spend_airblade(g: &mut Game, i: usize, n: u16) -> Result<(), &'static str> {
    if n == 0 {
        return Ok(());
    }
    crate::rig::credits::hardware_used(g)?;
    let power = g.rig.pieces[i].power.as_mut().unwrap();
    *power -= n;
    if *power == 0 {
        rig::trash_source(g, i);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Instruction {
    Printed,
    Grid(zato::Offer),
}

pub(super) fn begin(g: &mut Game) -> Result<(), &'static str> {
    let e = current(g);
    let (site, id, instance) = (e.site, e.ice, e.instance);
    // The parent regains priority only when this same encounter is live.
    g.phase = Phase::EncounterIce;
    let mut w = Window::interrupt(g, "encounter", Phase::EncounterChoice, priority);
    if triggers(id).encounter
        && !rig::hosts::attached(g, site, "hush")
        && (!matches!(card(id).id.as_str(), "jaguarundi" | "starlit_knight") || threat(g))
    {
        w.push(Source::installed(g, site)?, "encounter", before_instruction);
    }
    for (grid, p) in crate::servers::roots::sources(g) {
        if grid.0 == site.0 && triggers(p.id).on_encounter == Some(Zato) {
            w.push(Source::installed(g, grid)?, "encounter", zato::begin);
        }
    }
    // Match in physical rig order. Check optional costs in select, after
    // earlier effects have had a chance to change strength or counters.
    let run = g.run.as_ref().unwrap();
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let Some(rule) = triggers(p.id).on_encounter else {
            continue;
        };
        if rig::muted(g, i) {
            continue;
        }
        let matches = match rule {
            Alarm => g.rig.run_source == Some(i) && run.encounters == 1,
            DevilCharm | Malandragem => true,
            StickAndPoke => g.rig.first_encounter != Some(g.serial),
            Baklan => run.encounters == 1,
            Chisel | Physarum => p.host == Some(site),
            Fransofia => g.credits[0] >= 15,
            Curupira => rig::programs::ice_type(g, id, "barrier"),
            Afterimage => p.used != Some(g.serial) && rig::programs::ice_type(g, id, "sentry"),
            LaserPointer => card(id)
                .subtypes
                .iter()
                .any(|s| matches!(s.as_str(), "ap" | "destroyer" | "observer")),
            Backstitching => Some(run.server) == g.identity.mark,
            Backup | Dobrado | Zato => return Err("Invalid rig encounter source"),
        };
        if matches {
            w.push(Source::rig(g, i)?, "encounter", selected);
        }
    }
    g.rig.first_encounter = Some(g.serial);
    if let Some(rule) = g.resolving.and_then(|id| triggers(id).on_encounter) {
        let matches = match rule {
            Backup => run.retry_ice == Some(instance),
            Dobrado => run.encounters == 1 || run.encounters == 2 && threat(g),
            _ => return Err("Invalid encounter event source"),
        };
        if matches {
            w.push(Source::event(g)?, "encounter", selected);
        }
    }
    w.start(g)
}

fn before_instruction(g: &mut Game, _: Action) -> Result<(), &'static str> {
    interrupt(g, Instruction::Printed)
}

/// An instruction can be prevented independently of the other matches
/// on this ice. Preserve the chosen row until its own interrupt settles.
pub(super) fn interrupt(g: &mut Game, instruction: Instruction) -> Result<(), &'static str> {
    current_mut(g).instruction = Some(instruction);
    let mut w = Window::new("beforeEncounter", Phase::EncounterChoice, |g| {
        g.side = Side::Runner;
        g.phase = Phase::EncounterIce;
        match current_mut(g).instruction.take() {
            Some(Instruction::Printed) => intrinsic(g),
            Some(Instruction::Grid(offer)) => offer.confirm(g),
            None => Ok(()),
        }
    });
    for (i, p) in g.rig.active(g.serial) {
        if triggers(p.id).on_before_encounter == Some(BeforeEncounter::Airblade)
            && p.power.unwrap_or(0) > 0
        {
            w.push(Source::rig(g, i)?, "beforeEncounter", selected);
        }
    }
    w.start(g)
}

fn selected(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if windows::current(g, "beforeEncounter") {
        if current(g).instruction.is_none() {
            return windows::resume(g);
        }
        Prompt::Rig(a.rig.ok_or("Missing encounter prevention source")?)
            .open(g, Phase::EncounterChoice);
        return Ok(());
    }
    a.rig.map_or(Prompt::Event, Prompt::Rig).select(g)
}

pub(super) fn take_prompt(g: &mut Game) -> Result<Prompt, &'static str> {
    let Pending::Entry(p) = std::mem::replace(&mut current_mut(g).pending, Pending::None) else {
        return Err("Missing encounter prompt");
    };
    Ok(p)
}

fn can_spend(g: &Game, i: usize) -> bool {
    let p = &g.rig.pieces[i];
    p.used != Some(g.serial) && p.power.unwrap_or(0) > 0 && strength(current(g)) <= 3
}

impl Prompt {
    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Rig(i) => credits::installed_focus(g, i),
            Self::Event => json!({"id":card(g.resolving.unwrap()).id}),
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        let purpose = match self {
            Self::Rig(_) if windows::current(g, "beforeEncounter") => None,
            Self::Rig(i) => match triggers(g.rig.pieces[i].id).on_encounter {
                Some(DevilCharm) => None,
                Some(Malandragem) => {
                    let mut offer = |mode| {
                        out.push(Action {
                            mode: Some(mode),
                            purpose: Some("mode"),
                            ..choice
                        })
                    };
                    offer("decline");
                    if can_spend(g, i) {
                        offer("spend");
                    }
                    if threat(g) {
                        offer("remove");
                    }
                    return;
                }
                _ => Some("optional"),
            },
            Self::Event => Some("optional"),
        };
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            purpose,
            ..choice
        }));
    }

    fn open(self, g: &mut Game, phase: Phase) {
        current_mut(g).pending = Pending::Entry(self);
        g.phase = phase;
    }

    fn select(self, g: &mut Game) -> Result<(), &'static str> {
        match self {
            Self::Event => match g.resolving.and_then(|id| triggers(id).on_encounter) {
                Some(Backup) => return after_bypass(g),
                Some(Dobrado) if g.run.as_ref().unwrap().encounters == 1 => return after_bypass(g),
                Some(Dobrado) if g.clicks[1] == 0 => return priority(g),
                Some(Dobrado) => {}
                _ => return Err("Missing encounter event"),
            },
            Self::Rig(i) => {
                let p = &g.rig.pieces[i];
                let rule = triggers(p.id)
                    .on_encounter
                    .ok_or("Missing encounter listener")?;
                match rule {
                    StickAndPoke => {
                        if !rig::hosts::attached(g, current(g).site, "hush") {
                            let e = current_mut(g);
                            if e.count >= MAX_ROWS {
                                return Err("Unsupported number of ice subroutines");
                            }
                            e.count += 1;
                            e.before += 1;
                        }
                        return priority(g);
                    }
                    Baklan => {
                        *g.rig.pieces[i].power.get_or_insert(0) += 1;
                        return priority(g);
                    }
                    Chisel => {
                        if strength(current(g)) > 0 {
                            *g.rig.pieces[i].virus.get_or_insert(0) += 1;
                            current_mut(g).bonus -= 1;
                        } else if !protected_ice(g) {
                            // The removed host closes this encounter's remaining matches.
                            g.reactions.close_encounter(current(g).instance)?;
                            trash_encountered(g, Resume::Chisel)?;
                            if g.phase == Phase::Damage
                                || g.run.as_ref().is_some_and(|r| r.trend.is_some())
                            {
                                return Ok(());
                            }
                            return after_chisel(g);
                        }
                        return priority(g);
                    }
                    Afterimage | Physarum => {
                        let (purpose, cost) = if rule == Afterimage {
                            (credits::Purpose::StealthProgram, 2)
                        } else {
                            if rig::programs::ice_type(g, current(g).ice, "barrier") {
                                return priority(g);
                            }
                            (credits::Purpose::Ability, i16::from(current(g).count))
                        };
                        if credits::money(g, purpose) < cost {
                            return priority(g);
                        }
                        g.rig.pending_break = Some(crate::breakers::PendingBreak::Bypass(i));
                        self.open(g, Phase::Break);
                        return Ok(());
                    }
                    Malandragem if !can_spend(g, i) && !threat(g) => return priority(g),
                    Alarm if g.clicks[1] < 2 => return priority(g),
                    Curupira if p.power.unwrap_or(0) < 3 => return priority(g),
                    Alarm | Curupira | Malandragem | DevilCharm | Backstitching | Fransofia
                    | LaserPointer => {}
                    Backup | Dobrado | Zato => return Err("Invalid encounter prompt"),
                }
            }
        }
        self.open(g, Phase::EncounterChoice);
        Ok(())
    }

    pub(super) fn choose(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut menu = Vec::new();
        self.options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid encounter reaction");
        }
        if windows::current(g, "beforeEncounter") {
            let Self::Rig(slot) = self else {
                return Err("Invalid encounter prevention");
            };
            if a.answer == Some(true) {
                spend_airblade(g, slot, 1)?;
                current_mut(g).instruction = None;
            }
            return windows::resume(g);
        }
        if a.answer == Some(false) || a.mode == Some("decline") {
            return priority(g);
        }
        match self {
            Self::Event => g.clicks[1] -= 1,
            Self::Rig(i) => match triggers(g.rig.pieces[i].id)
                .on_encounter
                .ok_or("Missing encounter listener")?
            {
                DevilCharm => {
                    let instance = g.servers.get(current(g).site).unwrap().instance;
                    let id = rig::remove_source(g, i);
                    g.servers.removed.push(id);
                    g.run.as_mut().unwrap().weakened_ice.push(instance);
                    current_mut(g).bonus -= 6;
                    return priority(g);
                }
                Backstitching | Fransofia | LaserPointer => rig::trash_source(g, i),
                Alarm => g.clicks[1] -= 2,
                Curupira => *g.rig.pieces[i].power.as_mut().unwrap() -= 3,
                Malandragem => {
                    let p = &mut g.rig.pieces[i];
                    if a.mode == Some("spend") {
                        p.used = Some(g.serial);
                        *p.power.as_mut().unwrap() -= 1;
                    }
                    if a.mode == Some("remove") || p.power == Some(0) {
                        let id = rig::remove_source(g, i);
                        g.servers.removed.push(id);
                    }
                }
                _ => return Err("Unsupported encounter reaction"),
            },
        }
        after_bypass(g)
    }
}

pub(crate) fn priority(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    Ok(())
}

fn intrinsic(g: &mut Game) -> Result<(), &'static str> {
    let site = current(g).site;
    let p = g.servers.get_mut(site).unwrap();
    match card(p.id).id.as_str() {
        "engram_flush" | "saisentan" => return ask(g, Pending::Printed(printed::Prompt::NameType)),
        "konjin" => return ask(g, Pending::Printed(printed::Prompt::Psi(psi::Bid::Corp))),
        "funhouse" | "seraph" => {
            g.phase = Phase::EncounterChoice;
            return Ok(());
        }
        "paywall" => crate::rig::credits::corp_loss(g, 1),
        "vasilisa" => {
            if g.credits[0] > 0
                && g.servers
                    .iter()
                    .any(|s| s.ice.iter().chain(&s.root).any(crate::servers::advanceable))
            {
                return ask(g, Pending::Advance);
            }
        }
        "sandstone" => {
            let n = p.extra.virus.get_or_insert(0);
            *n = n.checked_add(1).ok_or("Too many virus counters")?;
            current_mut(g).bonus -= 1;
        }
        "starlit_knight" if g.tags > 0 => {
            let instance = p.instance;
            if current(g).after != 0 {
                return Err("Unsupported Starlit Knight grants after Thunderbolt");
            }
            let n = current(g).count.saturating_add(g.tags);
            if n > MAX_ROWS {
                return Err("Unsupported number of ice subroutines");
            }
            g.run.as_mut().unwrap().starlit.push((instance, g.tags));
            current_mut(g).count = n;
        }
        "jaguarundi" => {
            if g.clicks[1] > 0 {
                g.phase = Phase::EncounterChoice;
                return Ok(());
            }
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
        }
        "anvil" => {
            if crate::approach::sacrifice::available(g, site) {
                return ask(g, Pending::Protect);
            }
        }
        "syailendra" if p.advancement >= 3 => return ask(g, Pending::Advance),
        "mestnichestvo" if p.advancement > 0 => return ask(g, Pending::Drain),
        _ => {}
    }
    priority(g)
}
