//! Only the acting seat may supply an observation. The server additionally
//! authorizes registered list knowledge and a private sample for Skirmish.
use super::{ManualMatch, Match, Point, Result, Side};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use trace7_ai::{Context, List, Memory};
use trace7_live::manual::{id, observation::Observation};

#[cfg(test)]
pub(super) use trace7_ai::choose;

/// Scripted replies advance the same seat-limited memory as free choices.
/// A scripted index is authoritative even if the policy would pick differently.
fn decide(
    view: &Observation,
    saved: &Memory,
    ctx: Context<'_>,
    scripted: Option<usize>,
) -> Result<trace7_ai::Decision> {
    if let Some(index) = scripted {
        let memory = trace7_ai::memory_after(view, saved, ctx, index)?;
        Ok(trace7_ai::Decision { index, memory })
    } else {
        trace7_ai::decide(view, saved, ctx)
    }
}

/// Each verification, demonstration or editor replay owns its opponent's
/// memory and reconstructs it by following the line from the beginning.
pub(super) fn puzzle_decision(
    game: &ManualMatch,
    memory: &mut Memory,
    scripted: Option<usize>,
) -> Result<usize> {
    let visible = game.observation(game.trusted_game().side)?;
    let ctx = Context {
        level: 2,
        ..Default::default()
    };
    let next = decide(&visible, memory, ctx, scripted)?;
    *memory = next.memory;
    Ok(next.index)
}

#[derive(Debug)]
pub(super) struct Plan {
    pub index: usize,
    pub memory: Option<Box<Memory>>,
}

fn sample(seed: &str, v: &Observation, ordinal: u32) -> Option<f64> {
    if v.psi.is_none() && (v.phase != "action" || v.run.is_some() || v.active != v.side) {
        return None;
    }
    // Preserve the exact policyRoll.ts byte sequence, independent of game RNG.
    let bytes = serde_json::to_vec(&(
        "policy",
        "",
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
    fn bot_list(&self, side: Side) -> Option<List> {
        self.seats[side]
            .deck
            .cards
            .as_ref()?
            .iter()
            .map(|(name, n)| Some((id(name).ok()?, u16::try_from(*n).ok()?)))
            .collect()
    }
    fn practice(&self, side: Side) -> bool {
        self.owner(side) == "AI"
            && !self.is_heist()
            && ["room", "chapter", "lesson", "puzzle"]
                .iter()
                .all(|k| self.option(k).is_null())
    }
    pub(super) fn plan_opponent(&mut self, game: &ManualMatch, point: &Point) -> Result<Plan> {
        let side = game.trusted_game().side;
        let visible = game.observation(side)?;
        if let Some(index) = self.guided_bot(&visible)? {
            return Ok(Plan {
                index,
                memory: point.memory.clone(),
            });
        }
        let scripted = self.puzzle_reply(game)?;
        let level = self.option("level").as_u64().unwrap_or(1) as u8;
        let practice = self.practice(side);
        let own = self.bot_list(side);
        let opponent = if practice && level == 2 {
            self.bot_list(side.other())
        } else {
            None
        };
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
        let choose = || decide(&visible, saved, ctx, scripted);
        #[cfg(feature = "native-metrics")]
        let choose = || crate::native::metrics::game::thought(self, side, choose);
        let next = choose()?;
        Ok(Plan {
            index: next.index,
            memory: Some(Box::new(next.memory)),
        })
    }
}

#[cfg(test)]
mod tests;
