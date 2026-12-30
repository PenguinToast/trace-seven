//! The trace supplies a menu index, never an authorization token. Use this
//! table's signed offers to exercise the same checks as a live command.
use super::{ManualMatch, Match, Side, TestResult, Timing};
use crate::native::matches::plan::Request;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Control {
    Prepare { side: Side, index: usize },
    Next { side: Side, index: usize },
    Review,
    Retain,
    Respond { side: Side },
}

impl Control {
    pub(super) fn submit(
        &self,
        m: &mut Match,
        game: &ManualMatch,
        timing: &mut Timing,
        views: &mut [Value; 2],
        remaining: &[usize],
    ) -> TestResult {
        match (*self, remaining) {
            // A private preparation refreshes this seat at the same revision.
            (Self::Prepare { side, index }, []) => {
                let owner = &mut views[side as usize];
                let key = owner["prepare"]["actions"][index]["key"]
                    .as_str()
                    .ok_or("Missing preparation")?;
                timing.prepare(m, game, side, key)?;
                timing.expose_preparation(m, game, side, owner);
            }
            // Queue on the last pass. Leave the submitted menu intact and
            // compare both seats at the ensuing opponent priority window.
            (Self::Next { side, index }, [pass]) => {
                let key = views[side as usize]["nextActions"][index]["key"]
                    .as_str()
                    .ok_or("Missing next action")?;
                let frame = json!({"key":key});
                let choice = Request::parse(side, &frame)?.start(m, game, side)?;
                if choice.index(game)? != *pass || !m.queued_for(side) {
                    return Err("Expected a queued pass".into());
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub(super) fn check_menu(
    table: &Match,
    game: &ManualMatch,
    timing: &Timing,
    by: Side,
    views: &[Value; 2],
) -> TestResult {
    let actions = |side: Side| views[side as usize]["actions"].as_array().expect("actions");
    assert!(
        actions(by.other()).is_empty(),
        "Opponent received actor menu"
    );
    super::super::consistency::check(table, game, by, timing, &views[by as usize]);
    Ok(())
}
