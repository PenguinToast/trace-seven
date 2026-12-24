//! Failure-only client diagnostics. Never pass arbitrary client strings,
//! stack text, URLs or client-provided trace identifiers to the exporter.
use super::metrics::{BrowserError, BrowserFrame, BrowserParent, Command, Metrics};
use serde::Deserialize;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use trace7_network::Budget;

pub(crate) const MAX_BYTES: usize = 1024;

// Both transports share these limits. Leave the normal game and account
// budgets alone, even if a broken build fails in every open tab.
pub(crate) struct Limits {
    address: Budget,
    total: Budget,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            address: Budget::new(4 * 30, 1),
            total: Budget::new(8 * 15, 1),
        }
    }
}

impl Limits {
    pub fn admit(&mut self, address: &str) -> bool {
        self.address.take(address, 30) && self.total.take("", 15)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    #[serde(borrow, rename = "browserError")]
    report: Fault<'a>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fault<'a> {
    request: Option<&'a str>,
    route: &'a str,
    #[serde(rename = "match")]
    game: Option<&'a str>,
    step: Option<u32>,
    kind: &'a str,
    source: &'a str,
    #[serde(borrow)]
    frames: Vec<Frame<'a>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frame<'a> {
    module: &'a str,
    line: u32,
    column: u32,
}

fn hex(value: &str, len: usize) -> bool {
    value.len() == len
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl Fault<'_> {
    fn validate(
        self,
        owner: Option<&str>,
        verified: impl FnOnce(&str) -> bool,
    ) -> Option<BrowserError> {
        let kind = [
            "Error",
            "EvalError",
            "RangeError",
            "ReferenceError",
            "SyntaxError",
            "TypeError",
            "URIError",
            "AggregateError",
        ]
        .into_iter()
        .find(|&k| k == self.kind)?;
        let source = ["error", "rejection", "react", "decode", "reply"]
            .into_iter()
            .find(|&s| s == self.source)?;
        let route = [
            "home",
            "camp",
            "practice",
            "safehouse",
            "heist",
            "puzzles",
            "puzzle_community",
            "puzzle_mine",
            "puzzle_play",
            "puzzle_edit",
            "lobby",
            "deck",
            "archive",
            "profile",
            "admin",
            "match",
            "replay",
            "shared",
            "spectate",
            "admin_live",
            "admin_replay",
            "unknown",
        ]
        .into_iter()
        .find(|&r| r == self.route)?;
        if self.request.is_some_and(|id| {
            owner.is_none() || !hex(id, 64) || !matches!(source, "decode" | "reply")
        }) {
            return None;
        }
        if self.step.is_some_and(|n| {
            self.game.is_none()
                || !matches!(route, "replay" | "shared" | "admin_replay")
                || n > 999_999_999
        }) {
            return None;
        }
        let mut match_id = None;
        let mut match_lookup = None;
        if let Some(id) = self.game {
            if !matches!(
                route,
                "match" | "replay" | "shared" | "spectate" | "admin_live" | "admin_replay"
            ) || id.len() != 24
                || !super::commands::valid_id(id)
            {
                return None;
            }
            if verified(id) {
                match_id = Some(id.to_owned());
            } else {
                match_lookup = Some(super::metrics::match_lookup(id));
            }
        }
        if !(1..=5).contains(&self.frames.len()) {
            return None;
        }
        let mut frames = Vec::with_capacity(self.frames.len());
        for Frame {
            module,
            line,
            column,
        } in self.frames
        {
            if !hex(module, 12)
                || !(1..=10_000_000).contains(&line)
                || !(1..=10_000_000).contains(&column)
            {
                return None;
            }
            frames.push(BrowserFrame {
                module: u64::from_str_radix(module, 16).ok()?,
                line,
                column,
            });
        }
        Some(BrowserError {
            kind,
            source,
            route,
            frames,
            step: self.step,
            user_id: owner.map(super::reports::reporter),
            match_id,
            match_lookup,
        })
    }
}

pub(crate) fn standalone(bytes: &[u8]) -> Option<BrowserError> {
    serde_json::from_slice::<Fault>(bytes)
        .ok()?
        .validate(None, |_| false)
}

// Owned by one live socket. A command finishes before the next frame runs.
// Consume a match once, and never accept a trace or span ID from the wire.
#[derive(Default)]
pub(super) struct Replies {
    recent: VecDeque<(String, Instant, BrowserParent)>,
    games: [Option<[u8; 24]>; 4],
}

impl Replies {
    // An authorized replay read can succeed without a live subscription.
    pub fn served(&mut self, id: &str) {
        if let Ok(game) = id.as_bytes().try_into()
            && self.games[0] != Some(game)
        {
            self.games.rotate_right(1);
            self.games[0] = Some(game);
        }
    }

    pub fn remember(&mut self, id: &str, command: &mut Command) {
        if hex(id, 64)
            && let Some(parent) = command.browser_parent()
        {
            if self.recent.len() == 8 {
                self.recent.pop_front();
            }
            self.recent
                .push_back((id.to_owned(), Instant::now(), parent));
        }
    }

    fn take(&mut self, request: &str) -> Option<BrowserParent> {
        let index = self.recent.iter().rposition(|(key, _, _)| key == request)?;
        let (_, at, parent) = self.recent.remove(index)?;
        self.recent.retain(|(key, _, _)| key != request);
        (at.elapsed() <= Duration::from_secs(30)).then_some(parent)
    }

    pub fn report(&mut self, metrics: &Metrics, bytes: &[u8], owner: &str) {
        let Ok(Envelope { report }) = serde_json::from_slice(bytes) else {
            return;
        };
        let request = report.request;
        if let Some(error) = report.validate(Some(owner), |id| {
            self.games.iter().flatten().any(|g| g == id.as_bytes())
        }) {
            let parent = request.and_then(|id| self.take(id));
            metrics.browser_error(error, parent.as_ref());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn transport_inputs_never_authorize_identifiers_or_free_text() {
        let game = "abcdeABCDE12345abcdeABCD";
        let report = json!({
            "source":"decode","kind":"TypeError","route":"shared","match":game,"step":0,
            "frames":[{"module":"0123456789ab","line":1,"column":7}]
        });
        let fault = standalone(report.to_string().as_bytes()).unwrap();
        assert_eq!(
            fault.match_lookup,
            Some(super::super::metrics::match_lookup(game))
        );
        assert_eq!(fault.step, Some(0));
        assert!(fault.user_id.is_none() && fault.match_id.is_none());
        for (key, value) in [
            ("request", json!("a".repeat(64))),
            ("user_id", json!("b".repeat(64))),
            ("stack", json!("private")),
            ("kind", json!("private")),
            ("route", json!("admin")),
            ("source", json!("private")),
            ("step", json!(1_000_000_000)),
            ("frames", json!([])),
            ("frames", json!(vec![&report["frames"][0]; 6])),
        ] {
            let mut bad = report.clone();
            bad[key] = value;
            assert!(standalone(bad.to_string().as_bytes()).is_none(), "{key}");
        }
        for (key, value) in [
            ("module", json!("0123456789AZ")),
            ("url", json!("private")),
            ("line", json!(0)),
            ("column", json!(10_000_001)),
        ] {
            let mut bad = report.clone();
            bad["frames"][0][key] = value;
            assert!(standalone(bad.to_string().as_bytes()).is_none(), "{key}");
        }
    }

    #[test]
    fn a_request_can_only_claim_its_own_recent_reply_once() {
        let mut replies = Replies::default();
        let now = Instant::now();
        for age in [0, 0, 31] {
            let key = if age == 0 { "live" } else { "old" };
            replies.recent.push_back((
                key.into(),
                now - Duration::from_secs(age),
                BrowserParent::default(),
            ));
        }
        assert!(Replies::default().take("live").is_none());
        assert!(replies.take("unknown").is_none());
        assert!(replies.take("old").is_none());
        assert!(replies.take("live").is_some());
        assert!(replies.take("live").is_none());
    }

    #[test]
    fn report_limits_apply_per_address_and_per_process() {
        let mut limits = Limits::default();
        for client in ["one", "two"] {
            for _ in 0..4 {
                assert!(limits.admit(client));
            }
            assert!(!limits.admit(client));
        }
        assert!(!limits.admit("three"));
    }
}
