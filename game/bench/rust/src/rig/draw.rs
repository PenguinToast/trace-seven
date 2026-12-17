//! First-draw interruption and discard-phase-end draws. Only the Runner
//! receives these choices. The remaining stack order stays in the deal.
use super::{Action, Game, Phase, Side, card};

#[derive(Clone, Copy, Debug)]
pub(super) enum Resume {
    Window(Phase),
    EndTurn,
    Vic,
    Event,
    Bahia,
    Success { credits: i16 },
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Selection {
    pub(super) slot: usize,
    count: usize,
    resume: Resume,
}

impl Selection {
    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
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

    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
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
            Resume::EndTurn => g.finish_turn(),
            Resume::Vic => finish_vic(g),
            Resume::Event => crate::effects::finish(g),
            Resume::Bahia => return crate::effects::after_run_mode(g),
            Resume::Success { credits } => {
                g.credits[1] += credits;
                g.phase = Phase::Trigger;
                return super::resume_triggers(g);
            }
        }
        Ok(())
    }
}

pub(super) fn interrupt(g: &mut Game, count: usize, resume: Resume) -> Result<bool, &'static str> {
    if count > 0 && g.deal.class_act && !g.deal.runner_drawn && !g.deal.runner.deck.is_empty() {
        let slot = g
            .rig
            .pieces
            .iter()
            .position(|p| card(p.id).id == "the_class_act")
            .ok_or("Missing Class Act source")?;
        g.rig.drawing = Some(Selection {
            slot,
            count,
            resume,
        });
        g.side = Side::Runner;
        g.phase = Phase::RigChoice;
        return Ok(true);
    }
    Ok(false)
}

pub(super) fn window(g: &Game) -> Option<Phase> {
    match g.rig.drawing?.resume {
        Resume::Window(phase) => Some(phase),
        _ => None,
    }
}

fn finish_vic(g: &mut Game) {
    if g.tags > 0 {
        super::tags::removed(g);
        g.tags -= 1;
    }
    g.phase = Phase::Response;
}

pub(crate) fn vic(g: &mut Game) -> Result<(), &'static str> {
    if !interrupt(g, 1, Resume::Vic)? {
        g.deal.draw(false, 1)?;
        finish_vic(g);
    }
    Ok(())
}

pub(crate) fn bahia_draw(g: &mut Game) -> Result<(), &'static str> {
    if interrupt(g, 2, Resume::Bahia)? {
        return Ok(());
    }
    g.deal.draw(false, 2)?;
    crate::effects::after_run_mode(g)
}

pub(super) fn success(g: &mut Game, count: usize, credits: i16) -> Result<(), &'static str> {
    if !interrupt(g, count, Resume::Success { credits })? {
        g.deal.draw(false, count)?;
        g.credits[1] += credits;
    }
    Ok(())
}

pub(crate) fn draw(g: &mut Game, count: usize, end: bool) -> Result<(), &'static str> {
    let next = if end {
        Resume::EndTurn
    } else {
        Resume::Window(Phase::Response)
    };
    if interrupt(g, count, next)? {
        return Ok(());
    }
    g.deal.draw(false, count)?;
    if end {
        g.finish_turn();
    } else {
        g.phase = Phase::Response;
    }
    Ok(())
}

pub(crate) fn turn_end(g: &mut Game) -> Result<(), &'static str> {
    let lat = crate::identity::lat_draw(g);
    let class_act = g.deal.class_act
        && g.rig
            .pieces
            .iter()
            .any(|p| p.installed == g.serial && card(p.id).id == "the_class_act");
    if g.active == Side::Runner {
        if card(g.identities[1]).id == "hoshiko_shiro_untold_protagonist" {
            g.rig.triggers.push(super::Trigger::Identity);
        }
        for (i, p) in g.rig.pieces.iter().enumerate() {
            match card(p.id).id.as_str() {
                "bling" => {}
                "amanuensis" if g.tags > 0 => {}
                _ if p.credit >= 3 && super::companions::loads(p.id) => {}
                _ => continue,
            }
            g.rig.triggers.push(super::Trigger::Installed(i));
        }
        if !g.rig.triggers.is_empty() {
            if lat || class_act {
                return Err("Unsupported simultaneous end-of-turn draw");
            }
            g.rig.ending_turn = true;
            g.side = Side::Runner;
            return super::resume_triggers(g);
        }
    }
    if g.deal.class_act
        && g.rig
            .pieces
            .iter()
            .any(|p| p.installed == g.serial && card(p.id).id == "the_class_act")
    {
        if lat || g.tags > 0 && g.rig.pieces.iter().any(|p| card(p.id).id == "amanuensis") {
            return Err("Unsupported simultaneous Class Act turn-end triggers");
        }
        return draw(g, 4, true);
    }
    if lat {
        if g.active == Side::Runner
            && g.tags > 0
            && g.rig.pieces.iter().any(|p| card(p.id).id == "amanuensis")
        {
            return Err("Unsupported simultaneous Lat turn-end triggers");
        }
        g.side = Side::Runner;
        g.phase = Phase::Identity;
    } else {
        g.finish_turn();
    }
    Ok(())
}
