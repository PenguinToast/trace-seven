//! A Runner removing tags emits one event, irrespective of the number
//! removed. Keep this queue separate from a suspended turn-start trigger.
use super::*;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resume {
    Window(Phase),
    Trigger,
    Event,
    Bahia,
    Valentina(
        #[cfg_attr(
            feature = "checkpoint",
            serde(deserialize_with = "crate::checkpoint::name")
        )]
        crate::StaticName,
    ),
}

impl Resume {
    pub(crate) fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        use crate::identity::synapse;
        if synapse::removed(g, synapse::Resume::Runner(self))? {
            return Ok(());
        }
        match self {
            Self::Window(window) => g.phase = window,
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

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone)]
pub(super) struct Removal {
    resume: Resume,
    pending: Vec<usize>,
    asking: Option<usize>,
}

pub(crate) fn resolve(g: &mut Game, resume: Resume) -> Result<(), &'static str> {
    if g.rig.untag.is_some() {
        return Err("Nested tag removal");
    }
    tags::refresh_capacitor(g, true);
    if !g
        .rig
        .pieces
        .iter()
        .any(|p| card(p.id).id == "amanuensis" && p.power.unwrap_or_default() > 0)
    {
        tags::removed(g);
        return resume.finish(g);
    }
    let pending = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .filter_map(|(i, p)| match card(p.id).id.as_str() {
            "amanuensis" if p.power.unwrap_or_default() > 0 => Some(i),
            "valentina_ferreira_carvalho" if !muted(g, i) => Some(i),
            _ => None,
        })
        .collect();
    Removal {
        pending,
        resume,
        asking: None,
    }
    .advance(g, None)
}

impl Removal {
    pub(super) fn phase(&self) -> &'static str {
        match self.resume {
            Resume::Window(window) => window.name(),
            Resume::Valentina(phase) => phase,
            Resume::Bahia => "success",
            _ => "response",
        }
    }

    pub(super) fn slot(&self) -> Option<usize> {
        self.asking
    }

    pub(super) fn choices(&self, g: &Game, out: &mut Vec<Action>) {
        if self.asking.is_some() {
            out.extend([true, false].map(|yes| Action {
                kind: "choice",
                answer: Some(yes),
                ..Default::default()
            }));
        } else {
            out.extend(self.pending.iter().map(|&i| Action {
                kind: "choice",
                id: Some(g.rig.pieces[i].id),
                rig: Some(i),
                purpose: Some("order"),
                trigger: Some("removeTag"),
                ..Default::default()
            }));
        }
    }

    fn advance(mut self, g: &mut Game, mut picked: Option<usize>) -> Result<(), &'static str> {
        while !self.pending.is_empty() {
            if self.pending.len() > 1 && picked.is_none() {
                break;
            }
            let i = self.pending.remove(picked.take().unwrap_or(0));
            if card(g.rig.pieces[i].id).id == "amanuensis" {
                self.asking = Some(i);
                break;
            }
            g.credits[RUNNER] += 1;
        }
        if self.asking.is_none() && self.pending.is_empty() {
            return self.resume.finish(g);
        }
        g.rig.untag = Some(self);
        g.phase = Phase::RigChoice;
        g.side = Side::Runner;
        Ok(())
    }

    pub(super) fn apply(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut legal = vec![];
        self.choices(g, &mut legal);
        let picked = legal
            .iter()
            .position(|x| *x == a)
            .ok_or("Invalid tag removal choice")?;
        if let Some(i) = self.asking.take() {
            if a.answer == Some(true) {
                *g.rig.pieces[i]
                    .power
                    .as_mut()
                    .ok_or("Missing Amanuensis counters")? -= 1;
                if draw::interrupt(g, 2, draw::Resume::Untag)? {
                    g.rig.untag = Some(self);
                    return Ok(());
                }
                g.deal.draw(false, 2)?;
            }
            self.advance(g, None)
        } else {
            self.advance(g, Some(picked))
        }
    }

    pub(super) fn after_draw(self, g: &mut Game) -> Result<(), &'static str> {
        self.advance(g, None)
    }
}
