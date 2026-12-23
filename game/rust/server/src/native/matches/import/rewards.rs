//! Only the TypeScript store's branch-local evidence crosses the boundary.
//! Applying or previewing a conversion never grants a reward. The first
//! subsequent qualifying win uses the usual transactional grant path.
use super::super::rewards::Progress;
use super::{ManualMatch, Match, Result, Side, UNSUPPORTED};
use Side::{Corp, Runner};
use serde::Deserialize;
use serde_json::Value;

#[derive(Deserialize)]
struct Candidate {
    side: Side,
    id: String,
    rev: i32,
}

impl Candidate {
    // A finish-only goal cannot be pending on an unfinished TS branch.
    // Reject an unknown award instead of making it eligible on the next win.
    fn valid(&self) -> bool {
        match self.side {
            Corp => matches!(self.id.as_str(), "bull_run" | "junk_bonds" | "triple_lock"),
            Runner => matches!(
                self.id.as_str(),
                "full_house" | "all_in" | "full_palette" | "nothing_to_lose" | "burn_after_reading"
            ),
        }
    }
}

#[derive(Deserialize)]
struct First {
    turn: u32,
    rev: i32,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Notices {
    corp: Vec<String>,
    runner: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Evidence {
    reward_candidates: Vec<Candidate>,
    hedge_turns: Vec<First>,
    response_turns: Vec<First>,
    rewards: Notices,
}

pub(super) fn import(m: &mut Match, saved: &Value, revisions: &[i32]) -> Result<()> {
    let evidence = Evidence::deserialize(saved).map_err(|_| UNSUPPORTED)?;
    let eligible = m.tracks_rewards() && !m.is_heist();
    let valid = |side, rev| {
        eligible && m.owner(side) != "AI" && rev > 0 && revisions.binary_search(&rev).is_ok()
    };
    let turns = |markers: Vec<First>| -> Result<Vec<(u32, i32)>> {
        // Only the first marker of a turn survives. Rewind can therefore
        // distinguish a second play from the first play on another branch.
        if markers.iter().any(|p| !valid(Corp, p.rev))
            || markers
                .windows(2)
                .any(|p| p[0].turn >= p[1].turn || p[0].rev >= p[1].rev)
        {
            return Err(UNSUPPORTED.into());
        }
        Ok(markers.into_iter().map(|p| (p.turn, p.rev)).collect())
    };
    if evidence
        .reward_candidates
        .iter()
        .any(|p| !p.valid() || !valid(p.side, p.rev))
    {
        return Err(UNSUPPORTED.into());
    }
    let prior = [evidence.rewards.corp, evidence.rewards.runner];
    for side in [Corp, Runner] {
        let notices = &prior[side as usize];
        if !notices.is_empty() && m.owner(side) == "AI"
            || notices.iter().any(|id| {
                id.is_empty()
                    || id.len() > 64
                    || !id
                        .bytes()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            })
        {
            return Err(UNSUPPORTED.into());
        }
    }
    m.reward_progress = Progress::restored(
        evidence
            .reward_candidates
            .into_iter()
            .map(|p| (p.side, p.id, p.rev)),
        turns(evidence.hedge_turns)?,
        turns(evidence.response_turns)?,
        prior,
    );
    Ok(())
}

/// A TS play key or caption offset cannot identify a native play. Use the
/// actual first steal on this verified branch to bind the invocation.
pub(super) fn observe(m: &mut Match, game: &ManualMatch, revision: i32) {
    let state = game.trusted_game();
    if revision > 0
        && m.tracks_rewards()
        && !m.is_heist()
        && m.owner(Runner) != "AI"
        && !state.is_finished()
    {
        for entry in &state.activity().events {
            m.reward_progress.record_dive(entry, revision);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::matches::test_seats;
    use serde_json::json;

    fn table() -> Match {
        serde_json::from_value(json!({
            "id":"transfer","title":"Test","seed":"seed","at":10,
            "revision":10,"branch":1,"head":10,"score":{},"seats":test_seats()
        }))
        .unwrap()
    }

    #[test]
    fn a_reopened_game_keeps_private_notices_but_loses_rewound_evidence() {
        let mut m = table();
        let saved = json!({
            "rewards":{"runner":["all_in"]},
            "rewardCandidates":[
                {"side":"corp","id":"bull_run","rev":9},
                {"side":"runner","id":"burn_after_reading","rev":10}
            ],
            "hedgeTurns":[{"turn":2,"rev":5}],
            "responseTurns":[{"turn":2,"rev":9}],
            "diveSteals":[{"rev":10,"playAt":3}]
        });
        import(&mut m, &saved, &[0, 5, 9, 10]).unwrap();
        let mut restored: Match = serde_json::from_value(serde_json::to_value(m).unwrap()).unwrap();
        let progress = &mut restored.reward_progress;
        let mut corp = json!({});
        progress.project(&mut corp, Corp, false);
        assert_eq!(corp, json!({"pendingAchievements":["bull_run"]}));
        let mut runner = json!({});
        progress.project(&mut runner, Runner, false);
        assert_eq!(
            runner,
            json!({"rewards":["all_in"],"pendingAchievements":["burn_after_reading"]})
        );
        // A legacy log ordinal is not evidence of any native invocation.
        assert_eq!(
            serde_json::to_value(&*progress).unwrap()["dives"],
            json!([])
        );
        progress.rewind(5);
        let retained = serde_json::to_value(&*progress).unwrap();
        assert_eq!(retained["hedge"], json!([[2, 5]]));
        assert_eq!(retained["prevention"], json!([]));
        let mut after = json!({});
        progress.project(&mut after, Runner, false);
        progress.project(&mut after, Corp, false);
        assert_eq!(after, json!({"rewards":["all_in"]}));
    }

    #[test]
    fn an_abandoned_move_or_win_only_goal_cannot_earn_credit_on_a_later_win() {
        let mut m = table();
        for saved in [
            json!({"hedgeTurns":[{"turn":2,"rev":4}]}),
            json!({"responseTurns":[{"turn":2,"rev":4}]}),
            json!({"rewardCandidates":[{"side":"corp","id":"bull_run","rev":4}]}),
            json!({"rewardCandidates":[{"side":"runner","id":"bull_run","rev":10}]}),
            json!({"rewardCandidates":[{"side":"runner","id":"double_dip","rev":10}]}),
        ] {
            assert!(import(&mut m, &saved, &[0, 1, 5, 10]).is_err());
            assert!(m.reward_progress.empty());
        }
    }
}
