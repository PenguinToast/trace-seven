//! First-draw interruption and discard-phase-end draws. Only the Runner
//! receives these choices. The remaining stack order stays in the deal.
use super::{Action, Game, Phase, Side, card};
use crate::reactions::{Finish, Handler};

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) enum Resume {
    Window(Phase),
    Then { phase: Phase, finish: Finish },
    Untag,
    Gourmand(crate::deal::CardId),
    Raindrops,
    Event,
    Jailbreak,
    Hoshiko,
    Success { credits: i16 },
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(crate) struct Selection {
    pub(crate) slot: usize,
    count: usize,
    resume: Resume,
}

impl Selection {
    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        for (i, &id) in g.deal.runner.deck.iter().take(self.count + 1).enumerate() {
            out.push(Action {
                kind: "select",
                purpose: Some("discard"),
                id: Some(id),
                deck_position: Some(i + 1),
                ..Action::default()
            });
        }
        out.sort_by_key(|a| a.id);
    }

    pub(crate) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let pos = a
            .deck_position
            .and_then(|n| n.checked_sub(1))
            .ok_or("Missing Class Act selection")?;
        if pos > self.count
            || g.side != Side::Runner
            || a.kind != "select"
            || a.purpose != Some("discard")
            || g.deal.runner.deck.get(pos).copied() != a.id
            || a.id.is_none()
        {
            return Err("Invalid Class Act selection");
        }
        let id = g.deal.runner.deck.remove(pos);
        g.deal.runner.deck.push(id);
        g.rig.drawing = None;
        g.deal.runner_drawn = true;
        g.deal.draw(false, self.count)?;
        match self.resume {
            Resume::Window(window) => g.phase = window,
            Resume::Then { phase, finish } => {
                g.phase = phase;
                return finish.call(g);
            }
            Resume::Gourmand(id) => return crate::run::after_trash(g, id),
            Resume::Raindrops => {
                g.credits[1] += 3;
                crate::run::finish(g);
            }
            Resume::Untag => {
                return g
                    .rig
                    .untag
                    .take()
                    .ok_or("Missing tag removal draw")?
                    .after_draw(g);
            }
            Resume::Event => crate::effects::finish(g),
            Resume::Hoshiko => {
                g.credits[1] = (g.credits[1] - 1).max(0);
                return super::resume_triggers(g);
            }
            Resume::Jailbreak => {
                g.run.as_mut().ok_or("Missing Jailbreak run")?.central += 1;
                return super::resume_triggers(g);
            }
            Resume::Success { credits } => {
                g.credits[1] += credits;
                g.phase = Phase::Trigger;
                return super::resume_triggers(g);
            }
        }
        Ok(())
    }
}

pub(crate) fn damage_draw(g: &Game, count: usize) -> Result<Option<Selection>, &'static str> {
    plan(g, count, Resume::Window(Phase::Damage))
}

/// Klevetnik can disable a copy through the next Corp turn. Recompute
/// before turn-start draws, using the current rig slots after any removals.
pub(crate) fn refresh(g: &mut Game) {
    g.deal.class_act = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .any(|(i, p)| card(p.id).id == "the_class_act" && !super::muted(g, i));
}

fn plan(g: &Game, count: usize, resume: Resume) -> Result<Option<Selection>, &'static str> {
    if count > 0 && g.deal.class_act && !g.deal.runner_drawn && !g.deal.runner.deck.is_empty() {
        let slot = g
            .rig
            .pieces
            .iter()
            .position(|p| card(p.id).id == "the_class_act")
            .ok_or("Missing Class Act source")?;
        return Ok(Some(Selection {
            slot,
            count,
            resume,
        }));
    }
    Ok(None)
}

pub(super) fn interrupt(g: &mut Game, count: usize, resume: Resume) -> Result<bool, &'static str> {
    if let Some(selection) = plan(g, count, resume)? {
        g.rig.drawing = Some(selection);
        g.side = Side::Runner;
        g.phase = Phase::RigChoice;
        return Ok(true);
    }
    Ok(false)
}

/// Resolve the same continuation on the immediate and interrupted paths.
/// A selection owns the return until the Runner puts one card back.
pub(crate) fn then(
    g: &mut Game,
    count: usize,
    phase: Phase,
    finish: Finish,
) -> Result<(), &'static str> {
    if interrupt(g, count, Resume::Then { phase, finish })? {
        return Ok(());
    }
    g.deal.draw(false, count)?;
    g.side = Side::Runner;
    g.phase = phase;
    finish.call(g)
}

pub(crate) fn gourmand(g: &mut Game, id: crate::deal::CardId) -> Result<bool, &'static str> {
    interrupt(g, 1, Resume::Gourmand(id))
}

pub(super) fn run_phase(g: &Game, selection: Selection) -> &'static str {
    match selection.resume {
        Resume::Then {
            phase: Phase::Effect,
            ..
        } => crate::effects::run_phase(g),
        Resume::Window(phase) | Resume::Then { phase, .. } => phase.name(),
        Resume::Gourmand(_) => "breach",
        _ => "success",
    }
}

pub(crate) fn finish_vic(g: &mut Game) -> Result<(), &'static str> {
    if g.tags > 0 {
        g.tags -= 1;
        return super::untag::resolve(g, super::untag::Resume::Window(Phase::Response));
    }
    g.phase = Phase::Response;
    Ok(())
}

pub(crate) fn vic(g: &mut Game) -> Result<(), &'static str> {
    then(g, 1, Phase::Response, Finish::Vic)
}

pub(crate) fn bahia_draw(g: &mut Game) -> Result<(), &'static str> {
    then(g, 2, Phase::Effect, Finish::RunMode)
}

pub(super) fn success(g: &mut Game, count: usize, credits: i16) -> Result<(), &'static str> {
    if !interrupt(g, count, Resume::Success { credits })? {
        g.deal.draw(false, count)?;
        g.credits[1] += credits;
    }
    Ok(())
}

pub(crate) fn hoshiko(g: &mut Game) -> Result<(), &'static str> {
    if !interrupt(g, 1, Resume::Hoshiko)? {
        g.deal.draw(false, 1)?;
        g.credits[1] = (g.credits[1] - 1).max(0);
    }
    Ok(())
}

pub(crate) fn draw_success(g: &mut Game, count: usize) -> Result<(), &'static str> {
    success(g, count, 0)?;
    if g.rig.drawing.is_some() {
        return Ok(());
    }
    super::resume_triggers(g)
}

pub(crate) fn draw(g: &mut Game, count: usize, end: bool) -> Result<(), &'static str> {
    if end {
        return then(g, count, Phase::Trigger, Finish::Resume);
    }
    then(g, count, Phase::Response, Finish::NoOp)
}

/// Class Act also joins the opposing player's turn-end window if it was
/// installed during that turn. All other Runner listeners require our turn.
pub(crate) fn turn_end(g: &mut Game, w: &mut crate::reactions::Window) -> Result<(), &'static str> {
    use crate::reactions::{Source, triggers};
    if g.active == Side::Runner && triggers(g.identities[1]).on_turn_end {
        w.push(
            Source::identity(g, Side::Runner),
            "turnEnd",
            Handler::IdentityTurnEnd,
        );
    }
    for (i, p) in g.rig.active(g.serial) {
        if !triggers(p.id).on_turn_end {
            continue;
        }
        let name = card(p.id).id.as_str();
        let eligible = match name {
            "the_class_act" => p.installed == g.serial,
            _ if g.active != Side::Runner => false,
            "bling" | "supercorridor" => true,
            "amanuensis" => g.tags > 0,
            "jeitinho" => g.rig.all_centrals(),
            _ if super::companions::loads(p.id) => p.credit >= 3,
            _ => return Err("Unknown Runner end-of-turn condition"),
        };
        if eligible {
            w.push(Source::rig(g, i)?, "turnEnd", Handler::RigTurnEnd);
        }
    }
    Ok(())
}

pub(crate) fn identity_end(g: &mut Game, _: Action) -> Result<(), &'static str> {
    match crate::identity::text(g, Side::Runner) {
        crate::identity::LAT => {
            if g.deal.runner.hand.len() == g.deal.corp.hand.len() {
                g.phase = Phase::Identity;
                return Ok(());
            }
        }
        crate::identity::HOSHIKO => crate::identity::hoshiko(g),
        _ => return Err("Unknown Runner turn-end identity"),
    }
    crate::reactions::resume(g)
}

pub(crate) fn rig_end(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing turn-end source")?;
    let p = &mut g.rig.pieces[slot];
    match card(p.id).id.as_str() {
        "the_class_act" => return draw(g, 4, true),
        "bling" => g.discard[1].append(&mut g.rig.bling),
        "amanuensis" => *p.power.get_or_insert(0) += 1,
        "supercorridor" => {
            if g.credits[0] == g.credits[1] {
                g.rig.resource_choice = Some(slot);
                g.phase = Phase::RigChoice;
            }
        }
        "jeitinho" => super::upkeep::trigger(g, slot)?,
        _ if super::companions::loads(p.id) => super::companions::trigger(g, slot),
        _ => return Err("Unknown Runner turn-end effect"),
    }
    if g.phase == Phase::Trigger {
        crate::reactions::resume(g)?;
    }
    Ok(())
}
