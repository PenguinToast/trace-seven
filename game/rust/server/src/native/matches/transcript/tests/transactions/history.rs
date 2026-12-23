//! End-to-end journal checks across private payment, priority and
//! interrupted effect choices. Table reopens every action before proceeding.
use super::*;
use trace7_rules::runner::Choice;

mod compact;
mod counters;
mod destinations;
mod events;
mod installations;
mod metadata;
mod moves;
mod observer;
mod phrases;
mod placements;
mod price_details;
mod recording;
mod resources;
mod steal_causes;
mod tolls;
mod turn_discard;
mod visibility;
mod windows;

const VIEWERS: [&str; 3] = ["corp", "runner", "public"];
const SYNDICATE: &str = "the_syndicate_profit_over_principle";
const CATALYST: &str = "the_catalyst_convention_breaker";

fn history(t: &Table, seat: &str, field: &str) -> Vec<Value> {
    t.frames
        .iter()
        .flat_map(|frame| {
            let mut v = frame.view(seat);
            v[field].take().as_array().cloned().unwrap_or_default()
        })
        .collect()
}

fn mentions(message: &Value, key: &str) -> bool {
    message["key"] == key
        || message["args"]
            .as_object()
            .is_some_and(|args| args.values().any(|arg| mentions(arg, key)))
}
