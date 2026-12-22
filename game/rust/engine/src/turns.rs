//! Turn boundaries operate on the public and hidden history counters together.
//! Preserve insertion order, including dynamic server and subtype keys, since
//! recovery and replay compare the resulting game image.
use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

type Counters = IndexMap<String, Value>;

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "lowercase")]
enum Side {
    Corp,
    Runner,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Memory {
    score: bool,
    runner_turn: bool,
    click_loss: bool,
    runs: bool,
}

#[derive(Deserialize)]
struct Start {
    side: Side,
    prev: Counters,
    servers: Vec<String>,
    memory: Memory,
}

impl Start {
    fn next(self) -> Counters {
        let Self {
            side,
            prev,
            servers,
            memory,
        } = self;
        let value = |key: &str| prev.get(key).and_then(Value::as_i64).unwrap_or_default();
        let has = |key: &str| value(key) != 0;
        let mut flags = Counters::with_capacity(8 + servers.len());
        let mut set = |key: &str, n: i64| {
            flags.insert(key.to_owned(), n.into());
        };
        set("lastSuccess", value("success"));
        if has("accessed") {
            set("lastAccess", 1)
        }
        set("lastHQ", value("success:hq"));
        set("lastSteal", value("steal"));
        set("lastTrash", value("runnerTrash"));
        if has("trashedDuringAccess") {
            set("lastAccessTrash", 1)
        }
        match side {
            Side::Runner => {
                let extra = value("additionalRunnerTurns");
                if extra > 1 {
                    set("additionalRunnerTurns", extra - 1)
                }
                let remember_score = if extra != 0 {
                    has("corpLastScore")
                } else {
                    has("score") && memory.score
                };
                if remember_score {
                    set("corpLastScore", 1);
                }
                // Through the next discard, independently of the current identity.
                if has("handSizePenalty") {
                    set("handSizePenalty", value("handSizePenalty"))
                }
                for key in prev.keys().filter(|key| key.starts_with("blockSubtype:")) {
                    set(key, value(key));
                }
            }
            Side::Corp => {
                if has("handSizePenaltyUntilRunnerTurn") {
                    set(
                        "handSizePenaltyUntilRunnerTurn",
                        value("handSizePenaltyUntilRunnerTurn"),
                    )
                }
                if memory.runner_turn && (has("install:resource") || has("stolenPoints")) {
                    set("lastResources", value("install:resource"));
                    set("lastStolenPoints", value("stolenPoints"));
                }
                if memory.click_loss && has("firstRunClickLost") {
                    set("lastRunClickLost", 1)
                }
                if memory.runs && has("runs") {
                    set("lastRuns", value("runs"));
                    if has("neutralRuns") {
                        set("lastNeutralRuns", value("neutralRuns"))
                    }
                }
            }
        }
        for site in servers {
            set(
                &format!("lastSuccess:{site}"),
                value(&format!("success:{site}")),
            );
        }
        if side == Side::Corp && has("cannotAdvanceNext") {
            set("cannotAdvance", 1)
        }
        flags
    }
}

pub(super) fn run(data: &[u8]) -> serde_json::Result<Vec<u8>> {
    let start: Start = serde_json::from_slice(data)?;
    serde_json::to_vec(&start.next())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Discard<'a> {
    required: Option<usize>,
    first: Option<&'a str>,
    end: bool,
    #[serde(borrow)]
    eligible: Vec<Option<&'a str>>,
    #[serde(borrow)]
    ids: Vec<&'a str>,
}

impl Discard<'_> {
    fn validate(&self) -> &'static str {
        if self.ids.is_empty()
            || self.required != Some(self.ids.len())
            || (!self.end && self.ids.first().copied() != self.first)
        {
            return "count";
        }
        let mut selected = std::collections::HashSet::with_capacity(self.ids.len());
        if !self.ids.iter().all(|&uid| selected.insert(uid)) {
            return "count";
        }
        for uid in self.eligible.iter().flatten() {
            selected.remove(uid);
        }
        if selected.is_empty() {
            "ok"
        } else {
            "selection"
        }
    }
}

pub(super) fn discard(input: &[u8]) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(serde_json::from_slice::<Discard>(input)?.validate())
}

// Shared draw and ordinary draw must agree on when exhaustion interrupts.
// A failed Corp draw ends the game before moving even one card. The Runner
// instead draws as much as possible, subject to this turn's draw ceiling.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_draw(corp: u32, count: f64, extra: f64, deck: f64, limit: f64) -> f64 {
    let n = count + extra;
    if corp != 0 && n > deck {
        -n
    } else {
        n.min(deck).min(limit).max(0.)
    }
}

/// Evaluate both thresholds at once. The two set bits denote a draw.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_points(
    corp: f64,
    goal: f64,
    blocked: u32,
    runner: f64,
    target: f64,
) -> u32 {
    u32::from(corp >= goal && blocked == 0) | u32::from(runner >= target) << 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn extra_runner_turn_preserves_score_history_and_retires_penalties_separately() {
        let mut start: Start = serde_json::from_value(json!({
            "side":"runner", "memory":{}, "servers":["hq","rd"], "prev":{
                "handSizePenalty":2, "handSizePenaltyUntilRunnerTurn":1, "additionalRunnerTurns":2,
                "corpLastScore":1, "blockSubtype:code gate":1, "success:rd":2, "firstRunClickLost":1
            }
        }))
        .unwrap();
        let flags = start.next();
        assert_eq!(flags["additionalRunnerTurns"], 1);
        assert_eq!(flags["corpLastScore"], 1);
        assert_eq!(flags["lastSuccess:rd"], 2);
        assert_eq!(flags["lastSuccess:hq"], 0);
        assert_eq!(flags["blockSubtype:code gate"], 1);
        assert_eq!(flags["handSizePenalty"], 2);
        assert!(!flags.contains_key("handSizePenaltyUntilRunnerTurn"));
        assert!(!flags.contains_key("lastRunClickLost"));
        start = Start {
            side: Side::Corp,
            memory: Memory::default(),
            servers: vec![],
            prev: flags,
        };
        let next = start.next();
        assert!(!next.contains_key("blockSubtype:code gate"));
        assert!(!next.contains_key("handSizePenalty"));
        assert!(!next.contains_key("corpLastScore"));
    }

    #[test]
    fn asymmetric_draw_and_simultaneous_victory() {
        assert_eq!(trace7_draw(1, 2., 1., 2., f64::INFINITY), -3.);
        assert_eq!(trace7_draw(0, 4., 0., 2., 1.), 1.);
        assert_eq!(trace7_draw(0, 2., 0., 0., f64::INFINITY), 0.);
        assert_eq!(trace7_points(7., 7., 0, 8., 8.), 3);
        assert_eq!(trace7_points(7., 7., 1, 8., 8.), 2);
    }
}
