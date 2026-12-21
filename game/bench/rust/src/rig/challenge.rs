//! Interrupts from installed Runner cards. Each source keeps its physical
//! slot until paid. A removed source can still identify its pending prompt.
use super::*;
use crate::game::WindowTiming;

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
    Groove(CardId),
    Shred(CardId, usize, Stop),
}

/// Resume the instruction immediately after the prevented end-run effect.
/// A second end-run row on the same ice is a distinct attempt.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Stop {
    Fire,
    // A different ice supplied the instruction. The current encounter
    // owns the continuation but cannot suppress this stop with no_end.
    Borrowed,
    // A detached row may stop the run after the ice has left play.
    // If prevented, its parent may be a suspended access.
    Displaced,
    Window(WindowTiming),
    Toll,
    // An ability in the success window can stop the breach. Other matched
    // listeners still resolve, whether the attempt is prevented or paid.
    Success,
}
impl Stop {
    /// Run resolution starts on the Runner side. A prevention instead
    /// resumes the paid ability's original priority window.
    pub(crate) fn paid(g: &mut Game, timing: WindowTiming) -> Result<(), &'static str> {
        g.side = Side::Runner;
        g.passed = false;
        Self::Window(timing).attempt(g)
    }

    pub(crate) fn pending_window(g: &Game) -> Option<WindowTiming> {
        match g.rig.pending_stop? {
            Self::Window(timing) => Some(timing),
            _ => None,
        }
    }

    pub(super) fn phase(self) -> &'static str {
        match self {
            Self::Fire | Self::Borrowed | Self::Displaced => "encounter-ice",
            Self::Toll => "approach-server",
            Self::Success => "success",
            Self::Window(timing) => timing.run_phase(),
        }
    }

    fn prevent(self, g: &mut Game) -> Result<(), &'static str> {
        g.side = Side::Runner;
        match self {
            Self::Fire | Self::Borrowed => crate::encounter::prevented(g),
            Self::Displaced => crate::encounter::after_removal(g),
            Self::Success => crate::reactions::resume(g),
            Self::Window(timing) => {
                timing.restore_priority(g);
                Ok(())
            }
            Self::Toll => {
                // Nanisivik can fire an Archives arrow at approach-server.
                crate::encounter::complete_fire(g)?;
                crate::reactions::resume(g)
            }
        }
    }

    fn commit(self, g: &mut Game) -> Result<(), &'static str> {
        if matches!(self, Self::Success) {
            g.run
                .as_mut()
                .ok_or("Missing successful run")?
                .stop_requested = true;
            return crate::reactions::resume(g);
        }
        crate::run::finish(g);
        Ok(())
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
        use crate::reactions::{Source, Window};
        let mut window = Window::new("wouldEndRun", Phase::RigChoice, finish_stop);
        if g.rig.hq_success() {
            for (i, p) in g.rig.active(g.serial) {
                if card(p.id).id == "lucky_charm" {
                    window.push(Source::rig(g, i)?, "wouldEndRun", lucky);
                }
            }
        }
        let r = g.run.as_mut().ok_or("Missing run on Corp stop")?;
        if !r.shred_used && g.resolving.is_some_and(|id| card(id).id == "shred") {
            // Count the attempt even if an earlier interrupt cancels Shred.
            r.shred_used = true;
            window.push(Source::event(g)?, "wouldEndRun", shred);
        }
        if window.is_empty() {
            return self.commit(g);
        }
        if g.rig.pending_stop.is_some() {
            return Err("Unsupported nested run interruption");
        }
        g.rig.pending_stop = Some(self);
        window.start(g)
    }
}

fn lucky(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let stop = g.rig.pending_stop.ok_or("Missing Corp stop")?;
    prompt(g, Choice::Lucky(a.rig.ok_or("Missing Lucky Charm")?, stop));
    Ok(())
}

fn shred(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let stop = g.rig.pending_stop.ok_or("Missing Corp stop")?;
    let server = g.run.as_ref().ok_or("Missing Shred run")?.server;
    let count = g
        .servers
        .iter()
        .find(|s| s.id == server)
        // Trashing the last ice can close the remote during payment.
        .map_or(0, |s| s.root.len());
    if count > g.deal.corp.hand.len() {
        return prevent_stop(g);
    }
    prompt(g, Choice::Shred(a.id.ok_or("Missing Shred")?, count, stop));
    Ok(())
}

fn prevent_stop(g: &mut Game) -> Result<(), &'static str> {
    crate::reactions::replace(g, "wouldEndRun")?;
    g.rig
        .pending_stop
        .take()
        .ok_or("Missing Corp stop")?
        .prevent(g)
}

fn finish_stop(g: &mut Game) -> Result<(), &'static str> {
    let stop = g.rig.pending_stop.take().ok_or("Missing Corp stop")?;
    g.side = Side::Runner;
    stop.commit(g)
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
    pub(super) fn begin(self, g: &mut Game) -> Result<(), &'static str> {
        if g.deal.corp.hand.is_empty() {
            return self.finish(g);
        }
        prompt(g, Choice::Sabotage(self));
        Ok(())
    }

    fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        if let Self::TimeBomb(i) = self {
            trash_source(g, i);
        }
        let picks = std::mem::take(&mut g.rig.sabotage_picks);
        // Keep the source window for projection during any Corp order, even
        // if HQ was empty and the whole batch came from R&D.
        prompt(g, Choice::Sabotage(self));
        crate::effects::sabotage_trash(g, &picks, self.amount(), |g| {
            g.rig.challenge = None;
            g.phase = Phase::Trigger;
            g.side = Side::Runner;
            resume_triggers(g)
        })
    }
}

pub(super) fn cookbook(g: &mut Game, i: usize) {
    prompt(g, Choice::Cookbook(i));
}

// The delayed listener owns this prompt. The event or paid ability that
// installed the card stays suspended until the whole window is resolved.
pub(super) fn groove(g: &mut Game, a: Action) -> Result<(), &'static str> {
    prompt(
        g,
        Choice::Groove(a.id.ok_or("Missing delayed install source")?),
    );
    Ok(())
}

pub(super) fn nga(g: &mut Game, i: usize) {
    prompt(g, Choice::Nga(i));
}

pub(crate) fn outer_pass(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.servers.ice_count() < 2 {
        return crate::reactions::resume(g);
    }
    prompt(g, Choice::Sipa(a.rig.ok_or("Missing Sipa")?));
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
    trash_source(g, slot);
    if a.ability_mode == Some("remove-tag") {
        g.tags -= 1;
        return untag::resolve(g, untag::Resume::Hardware(g.phase));
    } else {
        // The paid ability completes before the run-end window opens.
        credits::hardware_used(g)?;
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
            Self::Sabotage(Sabotage::Avgustina | Sabotage::Marrow)
            | Self::Cookbook(_)
            | Self::Groove(_) => "response",
            Self::Sipa(_) => "movement",
            Self::Baklan(_) => "encounter-ice",
            Self::Lucky(_, stop) | Self::Shred(_, _, stop) => stop.phase(),
            Self::Challenge(_) | Self::Sacrifice(..) => "start-window",
        }
    }

    pub(super) fn slot(self) -> Option<usize> {
        match self {
            Self::Maglectric(i)
            | Self::Detente(i)
            | Self::Return(i, _)
            | Self::Access(i)
            | Self::Baklan(i)
            | Self::Lucky(i, _)
            | Self::Nga(i)
            | Self::Sipa(i)
            | Self::Cookbook(i) => Some(i),
            _ => None,
        }
    }

    pub(super) fn id(self, g: &Game) -> Option<CardId> {
        match self {
            Self::Derez(id) | Self::Sacrifice(id, _) | Self::Shred(id, ..) | Self::Groove(id) => {
                Some(id)
            }
            _ => self.slot().map(|i| g.rig.pieces[i].id),
        }
    }

    pub(super) fn focus(self, g: &Game) -> Value {
        match self.slot() {
            Some(i) => credits::installed_focus(g, i),
            None => self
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
            Self::Groove(_) => out.extend(["gain-1-credit", "draw-1-card"].map(|mode| Action {
                kind: "choice",
                mode: Some(mode),
                purpose: Some("mode"),
                ..Default::default()
            })),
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
                }
                return crate::reactions::resume(g);
            }
            Self::Groove(_) => {
                if a.mode == Some("draw-1-card") {
                    if super::install::draw(g)? {
                        return Ok(());
                    }
                } else {
                    g.credits[RUNNER] += 1;
                }
            }
            Self::Cookbook(_) => {
                if a.answer == Some(true)
                    && let Some(i) = super::install::target(g)?
                {
                    hosts::add_virus(g, i, 1);
                }
            }
            Self::Nga(i) => {
                if a.answer == Some(true) {
                    let power = g.rig.pieces[i].power.as_mut().unwrap();
                    *power -= 1;
                    if *power == 0 {
                        trash_source(g, i);
                    }
                    return Sabotage::Nga.begin(g);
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
                return src.finish(g);
            }
            Self::Lucky(i, _) => {
                if a.answer == Some(true) {
                    let id = remove_source(g, i);
                    g.servers.removed.push(id);
                    return prevent_stop(g);
                }
                return crate::reactions::resume(g);
            }
            Self::Shred(_, count, _) => {
                if a.answer == Some(false) {
                    return prevent_stop(g);
                }
                if count == 0 {
                    return crate::reactions::resume(g);
                }
                // Reveal the whole sample before resolving any HQ trash.
                let mut pool: Vec<_> = (0..g.deal.corp.hand.len()).collect();
                let mut slots = Vec::with_capacity(count);
                for _ in 0..count {
                    let n = pool.len();
                    if let Some(tape) = &mut g.samples {
                        tape.push(n);
                    }
                    slots.push(pool.remove(g.deal.chance.random(n)));
                }
                crate::identity::reveal(g);
                return crate::reactions::hq::trash(g, &slots, true, crate::reactions::resume);
            }
            Self::Challenge(id) => {
                prompt(g, Self::Sacrifice(id, a.mode.unwrap()));
                return Ok(());
            }
            Self::Sacrifice(..) => {
                if let Some(site) = a.site {
                    // The Corp picks the ice, but the Runner's instruction
                    // trashes it. This cannot start a Corp trash cost (Ob).
                    return crate::run::trash::ice(g, site, resume_triggers);
                }
                g.rig.next_main += 2;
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
                target.derez();
                target.seen = true;
                if site.1 {
                    g.phase = Phase::Trigger;
                    g.side = Side::Runner;
                    return super::hosts::after_derez(g, site, resume_triggers);
                }
            }
            Self::Baklan(i) => return crate::encounter::baklan(g, i, a.contribution.unwrap()),
        }
        g.phase = Phase::Trigger;
        g.side = Side::Runner;
        resume_triggers(g)
    }
}
