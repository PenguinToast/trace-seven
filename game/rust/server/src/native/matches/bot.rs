//! Only the acting seat may supply an observation. The server additionally
//! authorizes registered list knowledge and a private sample for Skirmish.
use super::{ManualMatch, Match, Point, Result, Side, plan::Choice, puzzles::Reply};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use trace7_ai::{Context, List, Memory};
use trace7_live::manual::{id, observation::Observation};

#[cfg(test)]
pub(super) use trace7_ai::choose;

/// Scripted replies advance the same seat-limited memory as free choices.
/// Only its first offer affects policy memory. Keep the full selection for play.
fn decide(
    game: &ManualMatch,
    view: &Observation,
    saved: &Memory,
    ctx: Context<'_>,
    scripted: Option<Choice>,
) -> Result<(Choice, Memory)> {
    if let Some(choice) = scripted {
        let memory = trace7_ai::memory_after(view, saved, ctx, choice.index(game)?)?;
        Ok((choice, memory))
    } else {
        let next = trace7_ai::decide(view, saved, ctx)?;
        Ok((Choice::single(game, view.side, next.index)?, next.memory))
    }
}

/// Each verification, demonstration or editor replay owns its opponent's
/// memory and reconstructs it by following the line from the beginning.
pub(super) fn puzzle_decision(
    game: &ManualMatch,
    memory: &mut Memory,
    scripted: Option<Choice>,
) -> Result<Choice> {
    let visible = game.observation(game.trusted_game().side)?;
    let ctx = Context {
        level: 2,
        ..Default::default()
    };
    let (choice, next) = decide(game, &visible, memory, ctx, scripted)?;
    *memory = next;
    Ok(choice)
}

pub(super) struct Plan {
    pub choice: Reply,
    pub memory: Option<Box<Memory>>,
}

fn sample(seed: &str, v: &Observation, ordinal: u32) -> Option<f64> {
    sample_for(seed, v, ordinal, "")
}

fn sample_for(seed: &str, v: &Observation, ordinal: u32, policy: &str) -> Option<f64> {
    if v.psi.is_none() && (v.phase != "action" || v.run.is_some() || v.active != v.side) {
        return None;
    }
    // Preserve the exact policyRoll.ts byte sequence, independent of game RNG.
    let bytes = serde_json::to_vec(&(
        "policy",
        policy,
        v.turn,
        v.active.name(),
        v.side.name(),
        v.psi.as_ref().map_or("action", |p| p.id.name()),
        ordinal,
    ))
    .expect("policy key");
    let mut mac = Hmac::<Sha256>::new_from_slice(seed.as_bytes()).expect("HMAC seed");
    mac.update(&bytes);
    let digest = mac.finalize().into_bytes();
    Some(f64::from(u32::from_le_bytes(digest[..4].try_into().unwrap())) / 4_294_967_296.0)
}

impl Match {
    /// Adaptive retired at Medium visibility. A completed result keeps its
    /// original name until the owner accepts a rewind into live play.
    pub(super) fn resume_solo_level(&mut self, at: u64) {
        if self.option("level") != 3
            || self.winner.is_some()
            || self.open_expired(at)
            || !self.option("room").is_null()
        {
            return;
        }
        let Some(side) = super::SIDES.into_iter().find(|&s| self.owner(s) == "AI") else {
            return;
        };
        let Ok((level, name)) = crate::native::rooms::solo_difficulty(self.option("level"), false)
        else {
            return;
        };
        self.settings.insert("level".into(), level.into());
        self.seats[side].name = name.into();
        if self.practice(side) {
            self.title = format!("Skirmish · {name}");
        }
        for k in ["adaptive", "initialSkill", "adaptiveFinished"] {
            self.settings.remove(k);
        }
    }

    fn bot_list(&self, side: Side) -> Option<List> {
        self.seats[side]
            .deck
            .cards
            .as_ref()?
            .iter()
            .map(|(name, n)| Some((id(name).ok()?, u16::try_from(*n).ok()?)))
            .collect()
    }
    pub(super) fn practice(&self, side: Side) -> bool {
        self.owner(side) == "AI"
            && !self.is_heist()
            && ["room", "chapter", "lesson", "puzzle"]
                .iter()
                .all(|k| self.option(k).is_null())
    }
    fn practice_list(&self, side: Side) -> Option<List> {
        if (self.option("level") == 2 || self.neural()) && self.practice(side) {
            self.bot_list(side.other())
        } else {
            None
        }
    }
    pub(super) fn plan_opponent(&mut self, game: &ManualMatch, point: &Point) -> Result<Plan> {
        let side = game.trusted_game().side;
        let visible = game.observation(side)?;
        if let Some(index) = self.guided_bot(&visible)? {
            return Ok(Plan {
                choice: Reply::Move(Choice::single(game, side, index)?),
                memory: point.memory.clone(),
            });
        }
        let scripted = match self.puzzle_reply(game)? {
            Some(Reply::Control(control)) => {
                control.validate(&point.timing, side)?;
                return Ok(Plan {
                    choice: Reply::Control(control),
                    memory: point.memory.clone(),
                });
            }
            Some(Reply::Move(choice)) => Some(choice),
            None => None,
        };
        let tier = self.option("level").as_f64().unwrap_or(1.);
        let level = trace7_ai::planning_depth(tier, &visible);
        let practice = self.practice(side);
        let own = self.bot_list(side);
        let opponent = self.practice_list(side);
        let roll = if practice {
            sample(&self.seed, &visible, game.trusted_game().decision_number())
        } else {
            None
        };
        let ctx = Context {
            level,
            practice,
            own: own.as_ref(),
            opponent: opponent.as_ref(),
            roll,
        };
        let initial = Memory::default();
        let saved = point.memory.as_deref().unwrap_or(&initial);
        let choose = || {
            if !self.neural() || scripted.is_some() {
                return decide(game, &visible, saved, ctx, scripted);
            }
            let weights = crate::native::neural::weights()?;
            let identities = super::SIDES.map(|side| self.seats[side].deck.identity.as_deref());
            let (index, memory) = weights.decide(&visible, saved, ctx, identities)?;
            Ok((Choice::single(game, side, index)?, memory))
        };
        #[cfg(feature = "native-metrics")]
        let choose = || crate::native::metrics::game::thought(self, side, choose);
        let (choice, memory) = choose()?;
        Ok(Plan {
            choice: Reply::Move(choice),
            memory: Some(Box::new(memory)),
        })
    }
}

#[cfg(test)]
mod tests;
