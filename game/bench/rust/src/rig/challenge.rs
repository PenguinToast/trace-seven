//! Interrupts from installed Runner cards. Each source keeps its physical
//! slot until paid. A removed source can still identify its pending prompt.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Challenge(CardId),
    Sacrifice(CardId, &'static str),
    Maglectric(usize),
    Derez(CardId),
    Baklan(usize),
    Lucky(usize, Stop),
    Shred(CardId, usize, Stop),
}

/// Resume the instruction immediately after the prevented end-run effect.
/// A second end-run row on the same ice is a distinct attempt.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Stop {
    Fire,
    Window(Phase, Side),
    Toll,
    Nested,
}
impl Stop {
    fn phase(self) -> &'static str {
        match self {
            Self::Fire => "encounter-ice",
            Self::Toll => "approach-server",
            Self::Window(p, _) => p.name(),
            Self::Nested => unreachable!(),
        }
    }

    fn prevent(self, g: &mut Game) -> Result<(), &'static str> {
        g.side = Side::Runner;
        match self {
            Self::Fire => crate::encounter::prevented(g),
            Self::Window(phase, side) => {
                g.phase = phase;
                g.side = side;
                Ok(())
            }
            Self::Toll => crate::run::breach(g),
            Self::Nested => Err("Unsupported nested run resumption"),
        }
    }

    pub(crate) fn attempt(self, g: &mut Game) -> Result<(), &'static str> {
        let mut charms = g
            .rig
            .pieces
            .iter()
            .enumerate()
            .filter(|(_, p)| card(p.id).id == "lucky_charm");
        let charm = if g.rig.hq_success() {
            charms.next().map(|(i, _)| i)
        } else {
            None
        };
        let r = g.run.as_mut().ok_or("Missing run on Corp stop")?;
        let shred = g
            .resolving
            .filter(|&id| card(id).id == "shred" && !r.shred_used);
        if charm.is_none() && shred.is_none() {
            crate::run::finish(g);
            return Ok(());
        }
        if matches!(self, Self::Nested) {
            return Err("Unsupported nested run interruption");
        }
        if let Some(i) = charm {
            if shred.is_some() || charms.next().is_some() {
                return Err("Unsupported ordering of end-run interrupts");
            }
            prompt(g, Choice::Lucky(i, self));
        } else if let Some(id) = shred {
            r.shred_used = true;
            let count = g
                .servers
                .iter()
                .find(|s| s.id == r.server)
                .ok_or("Missing Shred target")?
                .root
                .len();
            if count > g.deal.corp.hand.len() {
                return self.prevent(g);
            }
            prompt(g, Choice::Shred(id, count, self));
        }
        Ok(())
    }
}

fn prompt(g: &mut Game, choice: Choice) {
    g.rig.challenge = Some(choice);
    g.phase = Phase::RigChoice;
    g.side = if matches!(choice, Choice::Sacrifice(..) | Choice::Shred(..)) {
        Side::Corp
    } else {
        Side::Runner
    };
}

pub(super) fn showdown(g: &mut Game, i: usize) {
    let id = remove_source(g, i);
    g.servers.removed.push(id);
    if g.servers.ice_count() > 0 {
        prompt(g, Choice::Challenge(id));
    }
}

pub(super) fn maglectric(g: &mut Game, i: usize) {
    prompt(g, Choice::Maglectric(i));
}

pub(super) fn pay(g: &mut Game, slot: usize, a: Action) -> Result<(), &'static str> {
    if card(g.rig.pieces[slot].id).id == "baklan_bochkin" {
        prompt(g, Choice::Baklan(slot));
        return Ok(());
    }
    heap::use_hardware(g)?;
    trash_source(g, slot);
    if a.ability_mode == Some("remove-tag") {
        g.tags -= 1;
        tags::removed(g);
    } else {
        g.run.as_mut().unwrap().withdrawal = true;
        crate::run::finish(g);
    }
    Ok(())
}

impl Choice {
    pub(super) fn phase(self) -> &'static str {
        match self {
            Self::Maglectric(_) | Self::Derez(_) => "success",
            Self::Baklan(_) => "encounter-ice",
            Self::Lucky(_, stop) | Self::Shred(_, _, stop) => stop.phase(),
            Self::Challenge(_) | Self::Sacrifice(..) => "start-window",
        }
    }

    pub(super) fn id(self, g: &Game) -> Option<CardId> {
        match self {
            Self::Maglectric(i) | Self::Baklan(i) | Self::Lucky(i, _) => Some(g.rig.pieces[i].id),
            Self::Derez(id) | Self::Sacrifice(id, _) | Self::Shred(id, ..) => Some(id),
            Self::Challenge(_) => None,
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Maglectric(i) | Self::Baklan(i) | Self::Lucky(i, _) => {
                credits::installed_focus(g, i)
            }
            _ => self
                .id(g)
                .map_or(Value::Null, |id| json!({"id":card(id).id})),
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self {
            Self::Challenge(_) => {
                for s in g.servers.iter().filter(|s| !s.ice.is_empty()) {
                    out.push(Action {
                        mode: Some(s.id),
                        purpose: Some("targetServer"),
                        ..choice
                    });
                }
            }
            Self::Sacrifice(_, server) => {
                let s = g.servers.iter().find(|s| s.id == server).unwrap();
                for (i, p) in s.ice.iter().enumerate() {
                    out.push(Action {
                        kind: "select",
                        id: Some(p.id),
                        site: Some((server, true, i)),
                        purpose: Some("trash"),
                        ..Default::default()
                    });
                }
                out.push(Action {
                    mode: Some("decline"),
                    purpose: Some("trash"),
                    ..choice
                });
            }
            Self::Maglectric(_) | Self::Lucky(..) | Self::Shred(..) => {
                out.extend([true, false].map(|answer| Action {
                    answer: Some(answer),
                    ..choice
                }))
            }
            Self::Derez(_) => {
                for s in g.servers.iter() {
                    for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                        for (i, p) in row.iter().enumerate().filter(|(_, p)| p.rezzed) {
                            out.push(Action {
                                kind: "select",
                                site: Some((s.id, ice, i)),
                                id: Some(p.id),
                                ..Default::default()
                            });
                        }
                    }
                }
            }
            Self::Baklan(i) => {
                out.extend(
                    (0..=g.rig.pieces[i].power.unwrap_or(0) as i16)
                        .rev()
                        .map(|n| Action {
                            contribution: Some(n),
                            ..choice
                        }),
                );
            }
        }
    }

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut options = Vec::new();
        self.options(g, &mut options);
        if !options.contains(&a) {
            return Err("Invalid installed Runner reaction");
        }
        g.rig.challenge = None;
        match self {
            Self::Lucky(i, stop) => {
                if a.answer == Some(true) {
                    let id = remove_source(g, i);
                    g.servers.removed.push(id);
                    return stop.prevent(g);
                }
                crate::run::finish(g);
                return Ok(());
            }
            Self::Shred(_, count, stop) => {
                if a.answer == Some(false) {
                    return stop.prevent(g);
                }
                if count > 0 && card(g.identities[0]).id == "au_co_the_gold_standard_in_clones" {
                    return Err("Unsupported Au Co during Shred payment");
                }
                for _ in 0..count {
                    let n = g.deal.corp.hand.len();
                    if let Some(tape) = &mut g.samples {
                        tape.push(n);
                    }
                    let hand = g.deal.chance.random(n);
                    let id = g.deal.corp.hand.remove(hand);
                    g.archive(id, true);
                }
                g.side = Side::Runner;
                crate::run::finish(g);
                return Ok(());
            }
            Self::Challenge(id) => {
                prompt(g, Self::Sacrifice(id, a.mode.unwrap()));
                return Ok(());
            }
            Self::Sacrifice(..) => {
                if let Some(site) = a.site {
                    let p = g.servers.get(site).unwrap();
                    if p.rezzed
                        && card(g.identities[0]).id
                            == "ob_superheavy_logistics_extract_export_excel"
                    {
                        return Err("Unsupported Ob after Climactic Showdown");
                    }
                    if !p.rezzed || card(p.id).id != "kessleroid" {
                        crate::servers::roots::trash_installed(g, site);
                    }
                } else {
                    g.rig.next_main += 2;
                }
            }
            Self::Maglectric(i) => {
                if a.answer == Some(true) {
                    let id = g.rig.pieces[i].id;
                    trash_source(g, i);
                    if g.servers
                        .iter()
                        .any(|s| s.ice.iter().chain(&s.root).any(|p| p.rezzed))
                    {
                        prompt(g, Self::Derez(id));
                        return Ok(());
                    }
                }
            }
            Self::Derez(_) => {
                let site = a.site.unwrap();
                let target = g.servers.get_mut(site).unwrap();
                target.rezzed = false;
                target.seen = true;
            }
            Self::Baklan(i) => {
                let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
                let site = e.site;
                let derez = crate::encounter::strength(e) <= a.contribution.unwrap();
                trash_source(g, i);
                if derez {
                    g.servers.get_mut(site).unwrap().rezzed = false;
                }
                g.phase = Phase::EncounterIce;
                if crate::identity::take_tag(g)? {
                    return Err("Unsupported tag reaction after Baklan");
                }
                if derez {
                    return crate::encounter::after_derez(g);
                }
                return Ok(());
            }
        }
        g.phase = Phase::Trigger;
        g.side = Side::Runner;
        resume_triggers(g)
    }
}
