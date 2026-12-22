//! Zato selects a live row before trashing the source. Keep the selected
//! instruction across the trash window, not a site that might be reused.
use super::*;

// Operations and the after-trash continuation also use this API.
pub(crate) use super::row::Arrow;

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
enum Step {
    Select,
    Confirm(u8),
}

#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    #[cfg_attr(
        feature = "checkpoint",
        serde(deserialize_with = "crate::checkpoint::site")
    )]
    grid: Site,
    step: Step,
}

pub(crate) fn begin(g: &mut Game, a: Action) -> Result<(), &'static str> {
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
                // The Corp pays this cost. Kessleroid's trash prohibition
                // applies only when the Runner would trash the Corp's ice.
                if g.resolving
                    .is_some_and(|id| card(id).id == "raindrops_cut_stone")
                {
                    return Err("Unsupported Raindrops with Zato");
                }
                use crate::approach::AfterTrash;
                let e = current(g);
                let after = match row::position(e, n)? {
                    row::Position::StickAndPoke => {
                        if e.outer.is_some() {
                            return Err("Unsupported nested Zato gained subroutine");
                        }
                        AfterTrash::ZatoStickAndPoke
                    }
                    row::Position::Thunderbolt => {
                        return Err("Unsupported Zato Thunderbolt subroutine");
                    }
                    row::Position::Base(n) if name == "envelopment" => {
                        // Capture the selected live row before paying. The final
                        // row trashes its source, which is already gone after
                        // payment. A replacement must never inherit that cost.
                        if n + 1 < e.count - e.before - e.after {
                            AfterTrash::Zato(Arrow::End)
                        } else {
                            AfterTrash::Fired
                        }
                    }
                    row::Position::Base(n) if row::Prompt::printed(name, n).is_some() => {
                        AfterTrash::Detached(e.ice, n)
                    }
                    row::Position::Base(n) => AfterTrash::Zato(
                        Arrow::printed(name, n).ok_or("Unsupported Zato subroutine")?,
                    ),
                };
                g.reactions.close_encounter(current(g).instance)?;
                crate::approach::sacrifice::trash(g, site, after)
            }
        }
    }
}
