//! Zato selects a live row before trashing the source. Keep the selected
//! instruction across the trash window, not a site that might be reused.
use super::*;

// Operations, Ganked and the after-trash continuation also use this API.
pub(crate) use super::row::Arrow;

#[derive(Clone, Copy, Debug)]
enum Step {
    Select,
    Confirm(u8),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    grid: Site,
    step: Step,
}

pub(super) fn begin(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if current(g).count == 0 {
        return priority(g);
    }
    current_mut(g).pending = Pending::Zato(Offer {
        grid: a.site.ok_or("Missing Zato source")?,
        step: Step::Select,
    });
    g.side = Side::Corp;
    g.phase = Phase::EncounterChoice;
    Ok(())
}

impl Offer {
    pub(super) fn focus(self, g: &Game) -> Value {
        g.servers.get(self.grid).unwrap().projection(true, None)
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self.step {
            Step::Select => out.extend((0..current(g).count).map(|n| Action {
                contribution: Some(i16::from(n)),
                purpose: Some("fireSub"),
                ..choice
            })),
            Step::Confirm(_) => out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            })),
        }
    }

    pub(super) fn confirm(self, g: &mut Game) -> Result<(), &'static str> {
        ask(g, Pending::Zato(self))
    }

    pub(super) fn choose(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut options = Vec::new();
        self.options(g, &mut options);
        if !options.contains(&a) {
            return Err("Invalid Zato choice");
        }
        let site = current(g).site;
        let name = card(current(g).ice).id.as_str();
        match self.step {
            Step::Select => {
                self.step = Step::Confirm(a.contribution.unwrap() as u8);
                current_mut(g).pending = Pending::None;
                entry::interrupt(g, entry::Instruction::Grid(self))
            }
            Step::Confirm(n) => {
                current_mut(g).pending = Pending::None;
                g.side = Side::Runner;
                g.phase = Phase::EncounterIce;
                if a.answer == Some(false) {
                    return priority(g);
                }
                if name == "kessleroid" && !crate::rig::hosts::attached(g, site, "hush") {
                    return Err("Unsupported protected Zato ice");
                }
                if g.resolving
                    .is_some_and(|id| card(id).id == "raindrops_cut_stone")
                {
                    return Err("Unsupported Raindrops with Zato");
                }
                use crate::approach::AfterTrash;
                let e = current(g);
                if n < e.before || n >= e.count - e.after {
                    return Err("Unsupported Zato gained subroutine");
                }
                let n = n - e.before;
                let after = if name == "envelopment" && n + 1 < e.count - e.before - e.after {
                    // Only rows preceding its printed self-trash end the run.
                    // The live power count disappears as soon as we pay Zato.
                    AfterTrash::Zato(Arrow::End)
                } else if row::Prompt::printed(name, n).is_some() {
                    AfterTrash::Detached(e.ice, n)
                } else {
                    AfterTrash::Zato(Arrow::printed(name, n).ok_or("Unsupported Zato subroutine")?)
                };
                g.reactions.close_encounter(current(g).instance)?;
                crate::approach::sacrifice::trash(g, site, after)
            }
        }
    }
}
