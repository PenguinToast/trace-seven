//! Manual timing. The Runner resolves their matched encounter abilities
//! before the ice's own instruction. A bypass closes both queues. Airblade
//! interrupts just that instruction, before the paid window or subroutines.
use super::*;
use crate::rig::{self, credits};

const AIRBLADE: &str = "airbladex_jsrf_ed";

#[derive(Clone, Copy, Debug)]
enum Source {
    Rig(usize),
    Event,
}

#[derive(Clone, Debug, Default)]
pub(super) struct Queue {
    waiting: Vec<Source>,
    prompt: Option<Source>,
    interrupt: bool,
}

fn threat(g: &Game) -> bool {
    g.points.iter().any(|&n| n >= 4)
}

pub(super) fn airblades(g: &Game) -> impl Iterator<Item = usize> + '_ {
    g.rig
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| (card(p.id).id == AIRBLADE && p.power.unwrap_or(0) > 0).then_some(i))
}

pub(super) fn spend_airblade(g: &mut Game, i: usize, n: u16) -> Result<(), &'static str> {
    if n == 0 {
        return Ok(());
    }
    if g.rig.hardware_in_run.replace(g.serial) != Some(g.serial) {
        let mut backs = g
            .rig
            .pieces
            .iter_mut()
            .filter(|p| card(p.id).id == "the_back");
        if let Some(p) = backs.next() {
            if backs.next().is_some() {
                return Err("Unsupported multiple The Back triggers");
            }
            p.used = Some(g.serial);
            *p.power.get_or_insert(0) += 1;
        }
    }
    let power = g.rig.pieces[i].power.as_mut().unwrap();
    *power -= n;
    if *power == 0 {
        rig::trash_source(g, i);
    }
    Ok(())
}

pub(super) fn begin(g: &mut Game) -> Result<(), &'static str> {
    let e = current(g);
    let mut q = Queue::default();
    q.waiting
        .extend(rig::encounter_start(g, e.ice).into_iter().map(Source::Rig));
    let instance = g.servers.get(e.site).unwrap().instance;
    g.rig.first_encounter = Some(g.serial);
    let run = g.run.as_ref().unwrap();
    let n = run.encounters;
    if run.retry_ice == Some(instance)
        || g.resolving.is_some_and(|id| card(id).id == "s_dobrado")
            && (n == 1 || n == 2 && threat(g))
    {
        q.waiting.push(Source::Event);
    }
    q.advance(g)
}

pub(super) fn take_queue(g: &mut Game) -> Result<Queue, &'static str> {
    let Pending::Entry(q) = std::mem::replace(&mut current_mut(g).pending, Pending::None) else {
        return Err("Missing encounter reactions");
    };
    Ok(*q)
}

fn can_spend(g: &Game, i: usize) -> bool {
    let p = &g.rig.pieces[i];
    p.used != Some(g.serial) && p.power.unwrap_or(0) > 0 && strength(current(g)) <= 3
}

impl Queue {
    pub(super) fn focus(&self, g: &Game) -> Value {
        match self.prompt {
            Some(Source::Rig(i)) => credits::installed_focus(g, i),
            Some(Source::Event) => json!({"id":card(g.resolving.unwrap()).id}),
            None => Value::Null,
        }
    }

    pub(super) fn options(&self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        let Some(prompt) = self.prompt else {
            for &s in &self.waiting {
                let (id, rig, other) = match s {
                    Source::Rig(i) => (g.rig.pieces[i].id, Some(i), None),
                    Source::Event => (g.resolving.unwrap(), None, Some(crate::run::event_slot(g))),
                };
                out.push(Action {
                    id: Some(id),
                    rig,
                    other,
                    purpose: Some("order"),
                    trigger: Some(if self.interrupt {
                        "beforeEncounter"
                    } else {
                        "encounter"
                    }),
                    ..choice
                });
            }
            return;
        };
        let purpose = match prompt {
            Source::Rig(i) => match card(g.rig.pieces[i].id).id.as_str() {
                AIRBLADE | "devil_charm" => None,
                "malandragem" => {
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
            Source::Event => Some("optional"),
        };
        out.extend([true, false].map(|answer| Action {
            answer: Some(answer),
            purpose,
            ..choice
        }));
    }

    fn open(self, g: &mut Game, phase: Phase) {
        current_mut(g).pending = Pending::Entry(Box::new(self));
        g.phase = phase;
    }

    pub(super) fn advance(mut self, g: &mut Game) -> Result<(), &'static str> {
        self.prompt = None;
        match self.waiting.len() {
            0 if self.interrupt => intrinsic(g),
            0 => {
                let site = current(g).site;
                let name = card(current(g).ice).id.as_str();
                let ability = match name {
                    "jaguarundi" | "starlit_knight" => threat(g),
                    "anvil" | "funhouse" | "sandstone" | "mestnichestvo" | "syailendra"
                    | "paywall" | "vasilisa" | "seraph" | "konjin" | "engram_flush"
                    | "saisentan" => true,
                    _ => false,
                };
                let ability = ability && !crate::rig::hosts::attached(g, site, "hush");
                let grid = crate::servers::roots::sources(g)
                    .find(|(target, p)| target.0 == site.0 && card(p.id).id == "zato_city_grid")
                    .map(|(site, _)| site);
                if let Some(grid) = grid {
                    if current(g).before != 0 || current(g).after != 0 {
                        return Err("Unsupported Zato with granted subroutines");
                    }
                    return zato::begin(g, grid, ability);
                }
                if ability {
                    self.interrupt = true;
                    self.waiting.extend(airblades(g).map(Source::Rig));
                    self.advance(g)
                } else {
                    priority(g)
                }
            }
            1 => self.select(g, 0),
            _ => {
                self.open(g, Phase::EncounterChoice);
                Ok(())
            }
        }
    }

    fn select(mut self, g: &mut Game, index: usize) -> Result<(), &'static str> {
        let src = self.waiting.remove(index);
        self.prompt = Some(src);
        match src {
            Source::Event
                if g.run.as_ref().unwrap().encounters == 1
                    || g.run.as_ref().unwrap().retry_ice.is_some() =>
            {
                return after_bypass(g);
            }
            Source::Event if g.clicks[1] == 0 => return self.advance(g),
            Source::Rig(i) => {
                let p = &g.rig.pieces[i];
                match card(p.id).id.as_str() {
                    "stick_and_poke" => {
                        if !rig::hosts::attached(g, current(g).site, "hush") {
                            let e = current_mut(g);
                            if e.count >= MAX_ROWS {
                                return Err("Unsupported number of ice subroutines");
                            }
                            e.count += 1;
                            e.before += 1;
                        }
                        return self.advance(g);
                    }
                    "baklan_bochkin" => {
                        *g.rig.pieces[i].power.get_or_insert(0) += 1;
                        return self.advance(g);
                    }
                    "chisel" => {
                        if strength(current(g)) > 0 {
                            *g.rig.pieces[i].virus.get_or_insert(0) += 1;
                            current_mut(g).bonus -= 1;
                        } else if card(current(g).ice).id != "kessleroid"
                            || crate::rig::hosts::attached(g, current(g).site, "hush")
                        {
                            // Later copies lose their shared host before they
                            // can resolve. Other simultaneous effects still
                            // require their own continuation.
                            if self.waiting.iter().any(|source| {
                                !matches!(*source, Source::Rig(j)
                                    if g.rig.pieces[j].host == Some(current(g).site)
                                        && card(g.rig.pieces[j].id).id == "chisel")
                            }) || crate::servers::roots::active(
                                g,
                                Some(current(g).site.0),
                                "zato_city_grid",
                            ) {
                                return Err("Unsupported simultaneous Chisel host trash reactions");
                            }
                            trash_encountered(g, Resume::Chisel)?;
                            if g.phase == Phase::Damage {
                                return Ok(());
                            }
                            return after_chisel(g);
                        }
                        return self.advance(g);
                    }
                    "afterimage" | "physarum_entangler" => {
                        let (purpose, cost) = if card(p.id).id == "afterimage" {
                            (credits::Purpose::StealthProgram, 2)
                        } else {
                            if rig::programs::ice_type(g, current(g).ice, "barrier") {
                                return self.advance(g);
                            }
                            (credits::Purpose::Ability, i16::from(current(g).count))
                        };
                        if credits::money(g, purpose) < cost {
                            return self.advance(g);
                        }
                        g.rig.pending_break = Some(crate::breakers::PendingBreak::Bypass(i));
                        self.open(g, Phase::Break);
                        return Ok(());
                    }
                    "malandragem" if !can_spend(g, i) && !threat(g) => return self.advance(g),
                    "alarm_clock" if g.clicks[1] < 2 => return self.advance(g),
                    "curupira" if p.power.unwrap_or(0) < 3 => return self.advance(g),
                    _ => {}
                }
            }
            _ => {}
        }
        self.open(g, Phase::EncounterChoice);
        Ok(())
    }

    pub(super) fn choose(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut menu = Vec::new();
        self.options(g, &mut menu);
        let k = menu
            .iter()
            .position(|x| x == &a)
            .ok_or("Invalid encounter reaction")?;
        let Some(prompt) = self.prompt else {
            return self.select(g, k);
        };
        if a.answer == Some(false) || a.mode == Some("decline") {
            return self.advance(g);
        }
        match prompt {
            Source::Event => g.clicks[1] -= 1,
            Source::Rig(i) => match card(g.rig.pieces[i].id).id.as_str() {
                AIRBLADE => {
                    spend_airblade(g, i, 1)?;
                    return priority(g);
                }
                "devil_charm" => {
                    let instance = g.servers.get(current(g).site).unwrap().instance;
                    let id = rig::remove_source(g, i);
                    g.servers.removed.push(id);
                    g.run.as_mut().unwrap().weakened_ice.push(instance);
                    current_mut(g).bonus -= 6;
                    for waiting in &mut self.waiting {
                        if let Source::Rig(j) = waiting
                            && *j > i
                        {
                            *j -= 1;
                        }
                    }
                    return self.advance(g);
                }
                "backstitching" | "fransofia_ward" | "laser_pointer" => rig::trash_source(g, i),
                "alarm_clock" => g.clicks[1] -= 2,
                "curupira" => *g.rig.pieces[i].power.as_mut().unwrap() -= 3,
                "malandragem" => {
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
    if let Some(grid) = g.run.as_mut().unwrap().pending_grid.take() {
        let source = crate::servers::roots::sources(g)
            .find(|(_, p)| p.instance == grid)
            .map(|(site, _)| site);
        if let Some(site) = source {
            return zato::begin(g, site, false);
        }
    }
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    Ok(())
}

pub(super) fn intrinsic(g: &mut Game) -> Result<(), &'static str> {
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
