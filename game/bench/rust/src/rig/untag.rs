//! One matched packet irrespective of the number of tags removed. Preserve
//! the caller through both players' options and any interrupted draw.
use super::*;
use crate::reactions::{self, RemoveTag, Source, Window, triggers};

#[derive(Debug, Clone, Copy)]
pub(crate) enum Resume {
    Window(Phase),
    Hardware(Phase),
    Trigger,
    Event,
    Bahia,
    Valentina(&'static str),
}

impl Resume {
    pub(crate) fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        match self {
            Self::Window(window) => g.phase = window,
            Self::Hardware(window) => {
                g.phase = window;
                return credits::hardware_used(g);
            }
            Self::Trigger => {
                g.phase = Phase::Trigger;
                return resume_triggers(g);
            }
            Self::Event => crate::effects::finish(g),
            Self::Bahia => return crate::effects::after_run_mode(g),
            Self::Valentina(_) => return tags::after_valentina(g),
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub(super) struct Removal {
    resume: Resume,
    asking: Option<usize>,
}

/// A Corp listener can fire after the Runner has answered an intervening
/// question. The removal frame owns run timing until both sides finish,
/// including any nested replacement, installation and draw decisions.
pub(crate) fn run_phase(g: &Game) -> Option<&'static str> {
    let removal = g.rig.untag.as_ref()?;
    match removal.resume {
        Resume::Window(_) | Resume::Hardware(_) | Resume::Bahia => Some(removal.phase()),
        // Valentina removes a tag inside her own install. A nested Corp
        // install must retain that Runner frame until both sides finish.
        Resume::Valentina(phase) => super::install_phase(g).filter(|&p| p == phase),
        _ => None,
    }
}

// A suspended removal remains on the stack during draws and Corp installs.
// It owns the Runner prompt only while its listener is asking a question.
pub(super) fn prompt(g: &Game) -> Option<usize> {
    g.rig.untag.as_ref()?.asking
}

pub(super) fn choices(out: &mut Vec<Action>) {
    out.extend([true, false].map(|yes| Action {
        kind: "choice",
        answer: Some(yes),
        ..Default::default()
    }));
}

pub(crate) fn resolve(g: &mut Game, resume: Resume) -> Result<(), &'static str> {
    if g.rig.untag.is_some() {
        return Err("Nested tag removal");
    }
    tags::refresh_capacitor(g, true);
    let mut window = Window::new("removeTag", Phase::RigChoice, finish);
    crate::identity::synapse::collect(g, &mut window);
    for (i, p) in g.rig.pieces.iter().enumerate() {
        let Some(rule) = triggers(p.id).on_remove_tag else {
            continue;
        };
        if muted(g, i) {
            continue;
        }
        let active = match rule {
            RemoveTag::Amanuensis => p.power.unwrap_or_default() > 0,
            RemoveTag::Valentina => true,
            RemoveTag::Synapse => return Err("Unexpected tag removal source"),
        };
        if active {
            window.push(Source::rig(g, i)?, "removeTag", fire);
        }
    }
    if window.is_empty() {
        return resume.finish(g);
    }
    g.rig.untag = Some(Removal {
        resume,
        asking: None,
    });
    window.start(g)
}

fn finish(g: &mut Game) -> Result<(), &'static str> {
    let pending = g.rig.untag.take().ok_or("Missing tag removal caller")?;
    g.side = Side::Runner;
    pending.resume.finish(g)
}

fn fire(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.rig.ok_or("Missing tag removal listener")?;
    match triggers(g.rig.pieces[slot].id).on_remove_tag {
        Some(RemoveTag::Valentina) => {
            g.credits[RUNNER] += 1;
            reactions::resume(g)
        }
        Some(RemoveTag::Amanuensis) => {
            g.rig
                .untag
                .as_mut()
                .ok_or("Missing tag removal caller")?
                .asking = Some(slot);
            Ok(())
        }
        _ => Err("Unexpected rig tag removal listener"),
    }
}

impl Removal {
    pub(super) fn phase(&self) -> &'static str {
        match self.resume {
            Resume::Window(window) | Resume::Hardware(window) => window.name(),
            Resume::Valentina(phase) => phase,
            Resume::Bahia => "success",
            _ => "response",
        }
    }

    pub(super) fn apply(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let slot = self.asking.take().ok_or("Missing tag removal offer")?;
        let yes = a.answer.ok_or("Missing tag removal answer")?;
        if a != (Action {
            kind: "choice",
            answer: Some(yes),
            ..Default::default()
        }) || reactions::running_rig(g) != Some(slot)
        {
            return Err("Invalid tag removal choice");
        }
        if yes {
            let power = g.rig.pieces[slot]
                .power
                .as_mut()
                .ok_or("Missing Amanuensis counters")?;
            *power = power.checked_sub(1).ok_or("Empty Amanuensis")?;
            // Accepting an optional hardware ability is itself a use. Settle
            // before the draw can pause or another removal listener can act.
            credits::hardware_used(g)?;
            if draw::interrupt(g, 2, draw::Resume::Untag)? {
                g.rig.untag = Some(self);
                return Ok(());
            }
            g.deal.draw(false, 2)?;
        }
        self.after_draw(g)
    }

    pub(super) fn after_draw(self, g: &mut Game) -> Result<(), &'static str> {
        g.rig.untag = Some(self);
        reactions::resume(g)
    }
}
