//! Interrupts from installed Runner cards. Each source keeps its physical
//! slot until paid. A removed source can still identify its pending prompt.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) enum Choice {
    Challenge(CardId),
    Sacrifice(CardId, &'static str),
    Detente(usize),
    Return(usize, Option<usize>),
    Access(usize),
    Maglectric(usize),
    Derez(CardId),
    Baklan(usize),
    Lucky(usize, Stop),
    Sabotage(Sabotage),
    Nga(usize),
    Sipa(usize),
    Cookbook(usize),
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
        if matches!(self, Self::Fire)
            && g.run
                .as_ref()
                .and_then(|r| r.encounter.as_ref())
                .is_some_and(|e| e.no_end && e.fired != 0)
        {
            return self.prevent(g);
        }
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

#[derive(Clone, Copy, Debug)]
pub(super) enum Sabotage {
    Nga,
    Marrow,
    TimeBomb(usize),
    Cacophony,
    Avgustina,
}
impl Sabotage {
    fn amount(self) -> usize {
        match self {
            Self::TimeBomb(_) | Self::Cacophony => 3,
            Self::Nga | Self::Avgustina | Self::Marrow => 1,
        }
    }

    /// The Corp sees HQ and the number of remaining cards, never R&D order.
    pub(super) fn begin(self, g: &mut Game) {
        if g.deal.corp.hand.is_empty() {
            self.finish(g);
        } else {
            prompt(g, Choice::Sabotage(self));
        }
    }

    fn finish(self, g: &mut Game) {
        if let Self::TimeBomb(i) = self {
            trash_source(g, i);
        }
        let picks = std::mem::take(&mut g.rig.sabotage_picks);
        crate::effects::sabotage_trash(g, picks, self.amount());
    }
}

pub(super) fn cookbook(g: &mut Game, i: usize) {
    prompt(g, Choice::Cookbook(i));
}

pub(super) fn nga(g: &mut Game, i: usize) {
    prompt(g, Choice::Nga(i));
}

/// Only the first fully broken outermost ice counts, even if the
/// Runner installs Sipa later in the turn.
pub(crate) fn outer_pass(g: &mut Game, simultaneous: bool) -> Result<(), &'static str> {
    let r = g.run.as_ref().unwrap();
    let e = r.encounter.as_ref().unwrap();
    if e.broken.count_ones() != u32::from(e.count)
        || !g
            .servers
            .iter()
            .any(|s| s.id == e.site.0 && e.site.2 + 1 == s.ice.len())
        || g.rig.outer_broken.replace(g.serial) == Some(g.serial)
        || g.servers.ice_count() < 2
    {
        return Ok(());
    }
    let mut cards = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter(|(_, p)| card(p.id).id == "sipa");
    if let Some((i, _)) = cards.next() {
        if cards.next().is_some()
            || simultaneous
            || r.pass_click.is_some()
            || card(e.ice).id == "tatu_bola"
        {
            return Err("Unsupported simultaneous Sipa pass triggers");
        }
        prompt(g, Choice::Sipa(i));
    }
    Ok(())
}

fn prompt(g: &mut Game, choice: Choice) {
    g.rig.challenge = Some(choice);
    g.phase = Phase::RigChoice;
    g.side = if matches!(
        choice,
        Choice::Sacrifice(..) | Choice::Shred(..) | Choice::Sabotage(_)
    ) {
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

pub(super) fn detente(g: &mut Game, i: usize) {
    if !g.deal.corp.hand.is_empty() {
        prompt(g, Choice::Detente(i));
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
        return untag::resolve(g, untag::Resume::Window(g.phase));
    } else {
        g.run.as_mut().unwrap().withdrawal = true;
        crate::run::finish(g);
    }
    Ok(())
}

impl Choice {
    pub(super) fn phase(self) -> &'static str {
        match self {
            Self::Nga(_)
            | Self::Sabotage(Sabotage::Nga)
            | Self::Detente(_)
            | Self::Maglectric(_)
            | Self::Derez(_) => "success",
            Self::Return(..) | Self::Access(_) | Self::Sabotage(Sabotage::Cacophony) => "action",
            Self::Sabotage(Sabotage::TimeBomb(_)) => "start-window",
            Self::Sabotage(Sabotage::Avgustina | Sabotage::Marrow) | Self::Cookbook(_) => {
                "response"
            }
            Self::Sipa(_) => "movement",
            Self::Baklan(_) => "encounter-ice",
            Self::Lucky(_, stop) | Self::Shred(_, _, stop) => stop.phase(),
            Self::Challenge(_) | Self::Sacrifice(..) => "start-window",
        }
    }

    pub(super) fn id(self, g: &Game) -> Option<CardId> {
        match self {
            Self::Maglectric(i)
            | Self::Detente(i)
            | Self::Return(i, _)
            | Self::Access(i)
            | Self::Baklan(i)
            | Self::Lucky(i, _)
            | Self::Nga(i)
            | Self::Sipa(i)
            | Self::Cookbook(i) => Some(g.rig.pieces[i].id),
            Self::Derez(id) | Self::Sacrifice(id, _) | Self::Shred(id, ..) => Some(id),
            Self::Challenge(_) | Self::Sabotage(_) => None,
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        match self {
            Self::Maglectric(i)
            | Self::Detente(i)
            | Self::Return(i, _)
            | Self::Access(i)
            | Self::Baklan(i)
            | Self::Lucky(i, _)
            | Self::Nga(i)
            | Self::Sipa(i)
            | Self::Cookbook(i) => credits::installed_focus(g, i),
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
            Self::Sipa(_) => {
                let current = g.run.as_ref().unwrap().encounter.as_ref().unwrap().site;
                for s in g.servers.iter() {
                    for (i, p) in s.ice.iter().enumerate() {
                        let site = (s.id, true, i);
                        if site != current {
                            out.push(Action {
                                kind: "select",
                                site: Some(site),
                                id: p.rezzed.then_some(p.id),
                                ..Default::default()
                            });
                        }
                    }
                }
                out.push(Action {
                    mode: Some("decline"),
                    ..choice
                });
            }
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
            Self::Sabotage(src) => {
                crate::effects::sabotage_options(g, &g.rig.sabotage_picks, src.amount(), out)
            }
            Self::Return(i, first) => {
                for (j, &id) in g.rig.pieces[i].extra_hosts.iter().enumerate() {
                    if Some(j) != first {
                        out.push(Action {
                            kind: "select",
                            rig: Some(i),
                            rig_hosted: Some(j),
                            id: Some(id),
                            ..Default::default()
                        });
                    }
                }
            }
            Self::Access(_)
            | Self::Nga(_)
            | Self::Cookbook(_)
            | Self::Maglectric(_)
            | Self::Detente(_)
            | Self::Lucky(..)
            | Self::Shred(..) => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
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
            Self::Sipa(_) => {
                if let Some(site) = a.site {
                    let current = g.run.as_ref().unwrap().encounter.as_ref().unwrap().site;
                    crate::approach::swap_ice(g, current, site);
                    g.run.as_mut().unwrap().encounter.as_mut().unwrap().site = site;
                }
                g.phase = Phase::Movement;
                return Ok(());
            }
            Self::Cookbook(_) => {
                if a.answer == Some(true) {
                    let target = g.rig.pieces.last_mut().ok_or("Missing Cookbook target")?;
                    *target.virus.get_or_insert(0) += 1;
                }
            }
            Self::Nga(i) => {
                if a.answer == Some(true) {
                    let power = g.rig.pieces[i].power.as_mut().unwrap();
                    *power -= 1;
                    if *power == 0 {
                        trash_source(g, i);
                    }
                    Sabotage::Nga.begin(g);
                    if g.rig.challenge.is_some() {
                        return Ok(());
                    }
                }
            }
            Self::Sabotage(src) => {
                if let Some(i) = a.hand {
                    g.rig.sabotage_picks.push(i);
                    if g.rig.sabotage_picks.len() < src.amount().min(g.deal.corp.hand.len()) {
                        prompt(g, self);
                        return Ok(());
                    }
                }
                src.finish(g);
            }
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
                if count > 0 && crate::identity::corp(g) == "au_co_the_gold_standard_in_clones" {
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
                    if !p.rezzed
                        || card(p.id).id != "kessleroid"
                        || hosts::attached(g, site, "hush")
                    {
                        crate::servers::roots::trash_installed(g, site);
                        g.rig.trashed = true;
                        crate::identity::runner_trash(g)?;
                    }
                } else {
                    g.rig.next_main += 2;
                }
            }
            Self::Return(i, first) => {
                let j = a.rig_hosted.unwrap();
                if let Some(k) = first {
                    let cards = &mut g.rig.pieces[i].extra_hosts;
                    g.deal.corp.hand.extend([cards[k], cards[j]]);
                    cards.remove(k.max(j));
                    cards.remove(k.min(j));
                    prompt(g, Self::Access(i));
                } else {
                    g.rig.challenge = Some(Self::Return(i, Some(j)));
                }
                return Ok(());
            }
            Self::Access(_) => {
                if a.answer == Some(true) {
                    return crate::run::direct_hq(g);
                }
                g.side = g.active;
                g.phase = Phase::Response;
                return Ok(());
            }
            Self::Detente(i) => {
                if a.answer == Some(true) {
                    let n = g.deal.corp.hand.len();
                    if let Some(samples) = &mut g.samples {
                        samples.push(n);
                    }
                    let index = g.deal.chance.random(n);
                    g.rig.pieces[i]
                        .extra_hosts
                        .push(g.deal.corp.hand.remove(index));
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
                if site.1 {
                    super::hosts::saci(g, site);
                }
            }
            Self::Baklan(i) => {
                let e = g.run.as_ref().unwrap().encounter.as_ref().unwrap();
                let site = e.site;
                let derez = crate::encounter::strength(e) <= a.contribution.unwrap();
                trash_source(g, i);
                if derez {
                    g.servers.get_mut(site).unwrap().rezzed = false;
                    super::hosts::saci(g, site);
                }
                g.phase = Phase::EncounterIce;
                if crate::identity::take_tag(g)? {
                    if derez {
                        return Err("Unsupported tag reaction during Baklan derez");
                    }
                    // The tag reaction returns via encounter::after_tag.
                    return Ok(());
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
