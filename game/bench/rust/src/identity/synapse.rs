//! Reveal and install from HQ on the first tag removal by either player.
//! Keep the exact copy in HQ through server and replacement choices.
use super::*;
use crate::{rig::untag, servers};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Resume {
    Payout,
    Oracle(usize),
    Runner(untag::Resume),
    EndLine,
    Nihilo,
    Operation(crate::effects::operations::TagEffect),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Offer {
    resume: Resume,
    pub(crate) slot: Option<usize>,
}

pub(crate) fn first(g: &mut Game) -> bool {
    corp(g) == SYNAPSE && g.identity.corp_used.replace(g.serial) != Some(g.serial)
}

fn candidates(g: &Game) -> impl Iterator<Item = Action> + '_ {
    g.deal
        .corp
        .hand
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(i, id)| {
            servers::can_install(g, id).then_some(Action {
                kind: "select",
                id: Some(id),
                hand: Some(i),
                credit_cost: Some(0),
                purpose: Some("install"),
                ..Action::default()
            })
        })
}

pub(crate) fn removed(g: &mut Game, resume: Resume) -> Result<bool, &'static str> {
    if !first(g) || candidates(g).next().is_none() {
        return Ok(false);
    }
    if g.run.is_some() || g.identity.synapse.is_some() {
        return Err("Unsupported Synapse nested or mid-run install");
    }
    g.phase = Phase::Identity;
    g.side = Side::Corp;
    g.identity.synapse = Some(Offer { resume, slot: None });
    Ok(true)
}

impl Offer {
    pub(super) fn choices(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            purpose: Some("install"),
            ..Default::default()
        };
        if let Some(i) = self.slot {
            let start = out.len();
            servers::quotes(
                g,
                Action {
                    id: Some(g.deal.corp.hand[i]),
                    ..choice
                },
                out,
            );
            for a in &mut out[start..] {
                a.id = None;
                a.credit_cost = Some(0);
            }
        } else {
            out.extend(candidates(g));
            out.push(Action {
                mode: Some("decline"),
                ..choice
            });
        }
    }
    pub(super) fn resolve(self, g: &mut Game, a: Action) -> Result<(), &'static str> {
        if let Some(i) = self.slot {
            let id = g.deal.corp.hand[i];
            servers::install(
                g,
                Action {
                    hand: Some(i),
                    id: Some(id),
                    ..a
                },
            )?;
            return self.after_install(g);
        }
        if a.mode == Some("decline") {
            return self.finish(g);
        }
        if !candidates(g).any(|x| x == a) {
            return Err("Missing Synapse HQ card");
        }
        g.identity.synapse = Some(Self {
            slot: a.hand,
            ..self
        });
        Ok(())
    }
    pub(crate) fn after_install(self, g: &mut Game) -> Result<(), &'static str> {
        if g.phase == Phase::Replace {
            return Ok(());
        }
        if g.phase == Phase::RootChoice {
            return Err("Unsupported nested Synapse installation trigger");
        }
        self.finish(g)
    }
    fn finish(self, g: &mut Game) -> Result<(), &'static str> {
        g.identity.synapse = None;
        match self.resume {
            Resume::Oracle(slot) => crate::corp::recover_oracle(g, slot),
            Resume::Payout => {
                g.credits[0] += 2;
                g.phase = Phase::Response;
                Ok(())
            }
            Resume::Runner(next) => {
                g.side = Side::Runner;
                next.finish(g)
            }
            Resume::Operation(effect) => effect.resume(g),
            Resume::Nihilo => {
                g.bad_pub = g.bad_pub.saturating_sub(1);
                g.phase = Phase::Start;
                servers::roots::turn::resume(g)
            }
            Resume::EndLine => {
                g.phase = Phase::Effect;
                crate::effects::operations::damage(g, 4, false)
            }
        }
    }
}
