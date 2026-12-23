//! One pending AI decision per solo game on the player's connection.
//! A timer owns only identifiers, never a position or database transaction.
//! Multiple sockets and replicas may race; the match lock and revision let
//! exactly one of them apply the decision.
use super::registry;
use serde_json::Value;
use std::{collections::HashMap, env, sync::LazyLock, time::Duration};
use tokio::time::Instant;

#[derive(Clone, Copy, Default)]
pub(super) enum Speed {
    Relaxed,
    #[default]
    Steady,
    Quick,
}

impl Speed {
    pub fn read(frame: &Value) -> Self {
        match frame["playSpeed"].as_str() {
            Some("relaxed") => Self::Relaxed,
            Some("quick") => Self::Quick,
            _ => Self::Steady,
        }
    }

    /// As in server/opponentDelay.ts, the human's last visible board alone
    /// determines the delay. The AI's pending choice may still be private.
    fn milliseconds(self, revision: i32, view: &Value) -> u64 {
        let [action, encounter, step] = match self {
            Self::Relaxed => [3000, 2000, 1100],
            Self::Steady => [1900, 1300, 700],
            Self::Quick => [590, 425, 230],
        };
        match view["phase"].as_str() {
            Some("mulligan") if revision == 0 => 590,
            Some("mulligan" | "action") => action,
            Some("approach-ice" | "encounter-ice" | "access") => encounter,
            _ if !matches!(self, Self::Quick)
                && view["resources"].as_array().is_some_and(|r| !r.is_empty()) =>
            {
                encounter
            }
            _ => step,
        }
    }
}

static DELAY: LazyLock<Option<u32>> = LazyLock::new(|| env::var("AI_DELAY").ok()?.parse().ok());

struct Timer {
    revision: i32,
    at: Instant,
}

#[derive(Default)]
pub(super) struct Timers(HashMap<String, Timer>);

impl Timers {
    pub(super) fn schedule(&mut self, owner: &str, snapshot: &Value) {
        let brief = &snapshot["brief"];
        let Some(id) = brief["id"].as_str() else {
            return;
        };
        let Some(revision) = brief["revision"]
            .as_i64()
            .and_then(|r| i32::try_from(r).ok())
        else {
            return;
        };
        let prior = self.0.get(id);
        if prior.is_some_and(|t| t.revision > revision) {
            return;
        }
        let view = &snapshot["view"];
        if !matches!(snapshot["opponentSteps"].as_str(), Some("auto" | "step"))
            || !brief["winner"].is_null()
            || !snapshot["botError"].is_null()
            || view["decision"] == brief["side"]
        {
            self.0.remove(id);
            return;
        }
        // A watch retry or another same-revision push must not restart
        // the delay, or polling the match could stall the opponent forever.
        if prior.is_some_and(|t| t.revision == revision) {
            return;
        }
        let millis = DELAY.map_or_else(
            || registry::speed(owner).milliseconds(revision, view),
            u64::from,
        );
        self.0.insert(
            id.to_owned(),
            Timer {
                revision,
                at: Instant::now() + Duration::from_millis(millis),
            },
        );
    }

    pub(super) async fn next(&mut self) -> (String, i32) {
        let Some((id, timer)) = self.0.iter().min_by_key(|(_, t)| t.at) else {
            return std::future::pending().await;
        };
        tokio::time::sleep_until(timer.at).await;
        let id = id.clone();
        let timer = self.0.remove(&id).unwrap();
        (id, timer.revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn pace_is_visible_phase_sensitive_except_for_the_initial_redraw() {
        let hand = json!({"phase":"mulligan"});
        let resolving = json!({"phase":"choice","resources":[{"spent":1}]});
        assert_eq!(Speed::Relaxed.milliseconds(0, &hand), 590);
        assert_eq!(Speed::Relaxed.milliseconds(1, &hand), 3000);
        assert_eq!(Speed::Quick.milliseconds(9, &resolving), 230);
        assert_eq!(Speed::Steady.milliseconds(9, &resolving), 1300);
        assert_eq!(
            Speed::Steady.milliseconds(9, &json!({"phase":"choice"})),
            700
        );
    }
}
