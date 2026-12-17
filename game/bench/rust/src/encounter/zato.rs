//! Standalone subroutines shared with Mycoweb and Unleash. For Zato the
//! chosen row resolves after the ice has left play, so preserve just its effect.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Arrow {
    End,
    EndAtMost(i16),
    Transfer(i16, i16),
}

impl Arrow {
    pub(crate) fn printed(name: &str, row: u8) -> Option<Self> {
        Some(match (name, row) {
            (
                "palisade" | "ping" | "reverb" | "kessleroid" | "flyswatter" | "tatu_bola"
                | "hafrun" | "descent",
                _,
            )
            | ("mestnichestvo" | "capacitor" | "hagen" | "ivik" | "akhet", 1)
            | ("sandstone", 0)
            | ("bran_1_0" | "pharos" | "tocsin", 1 | 2)
            | ("maskirovka" | "afshar" | "hakarl_1_0" | "scatter_field", 1)
            | ("sleipnir" | "m_i_c", 2)
            | ("starlit_knight", 2..) => Self::End,
            ("anvil", 0) => Self::Transfer(1, 1),
            ("rime" | "virtual_service_agent", 0) => Self::Transfer(0, 1),
            ("maskirovka", 0) => Self::Transfer(2, 0),
            ("afshar" | "tocsin", 0) | ("syailendra", 1) => Self::Transfer(0, 2),
            ("mestnichestvo" | "whitespace", 0) => Self::Transfer(0, 3),
            ("whitespace", 1) => Self::EndAtMost(6),
            ("tithe", 1) => Self::Transfer(1, 0),
            _ => return None,
        })
    }

    pub(crate) fn fire(self, g: &mut Game) -> bool {
        if let Some(run) = &mut g.run {
            run.fired_subroutine = true;
        }
        match self {
            Self::End => true,
            Self::EndAtMost(limit) => g.credits[1] <= limit,
            Self::Transfer(income, loss) => {
                g.credits[0] += income;
                crate::rig::credits::corp_loss(g, loss);
                false
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Order,
    Select,
    Confirm(u8),
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Offer {
    grid: Site,
    intrinsic: bool,
    step: Step,
}

pub(super) fn begin(g: &mut Game, grid: Site, intrinsic: bool) -> Result<(), &'static str> {
    if entry::airblades(g).next().is_some() {
        return Err("Unsupported Airblade interrupt during Zato");
    }
    let step = if intrinsic { Step::Order } else { Step::Select };
    current_mut(g).pending = Pending::Zato(Offer {
        grid,
        intrinsic,
        step,
    });
    g.side = Side::Corp;
    g.phase = Phase::EncounterChoice;
    Ok(())
}

impl Offer {
    pub(super) fn focus(self, g: &Game) -> Value {
        if matches!(self.step, Step::Order) {
            Value::Null
        } else {
            g.servers.get(self.grid).unwrap().projection(true, None)
        }
    }

    pub(super) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            ..Default::default()
        };
        match self.step {
            Step::Order => out.extend([current(g).site, self.grid].map(|site| Action {
                site: Some(site),
                id: Some(g.servers.get(site).unwrap().id),
                purpose: Some("order"),
                trigger: Some("encounter"),
                ..choice
            })),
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

    pub(super) fn choose(mut self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        let mut options = Vec::new();
        self.options(g, &mut options);
        if !options.contains(&a) {
            return Err("Invalid Zato choice");
        }
        let site = current(g).site;
        let name = card(current(g).ice).id.as_str();
        match self.step {
            Step::Order if a.site == Some(site) => {
                if !matches!(name, "anvil" | "sandstone" | "mestnichestvo" | "syailendra") {
                    return Err("Unsupported pending Zato after ice trigger");
                }
                g.run.as_mut().unwrap().pending_grid =
                    Some(g.servers.get(self.grid).unwrap().instance);
                current_mut(g).pending = Pending::None;
                return entry::intrinsic(g);
            }
            Step::Order => self.step = Step::Select,
            Step::Select => self.step = Step::Confirm(a.contribution.unwrap() as u8),
            Step::Confirm(n) => {
                current_mut(g).pending = Pending::None;
                g.side = Side::Runner;
                g.phase = Phase::EncounterIce;
                if a.answer == Some(false) {
                    return if self.intrinsic {
                        entry::intrinsic(g)
                    } else {
                        priority(g)
                    };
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
                let after = if name == "envelopment" && n + 1 < current(g).count {
                    // Only rows preceding its printed self-trash end the run.
                    // The live power count disappears as soon as we pay Zato.
                    AfterTrash::Zato(Arrow::End)
                } else if crate::servers::roots::detached::supports(name, n) {
                    AfterTrash::Detached(current(g).ice, n)
                } else {
                    AfterTrash::Zato(Arrow::printed(name, n).ok_or("Unsupported Zato subroutine")?)
                };
                return crate::approach::sacrifice::trash(g, site, after);
            }
        }
        current_mut(g).pending = Pending::Zato(self);
        Ok(())
    }
}
