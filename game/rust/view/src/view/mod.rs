//! Seat projection. Build a public document from the authorized point of
//! view. The private position and executable choices are never serialized.
mod abilities;
mod actions;
mod behavior;
pub(crate) mod cards;
mod cascades;
mod choices;
pub use cascades::fired_message;
mod corp;
mod encounter;
mod funding;
mod message;
mod outcome;
mod pending;
pub use pending::{psi_result, trace_result};
mod prevention;
mod run_fee;
mod seat;
use seat::{DecisionView, RunView};

use crate::priority::{self, Mode, Opening, Pause};
use crate::visibility::Zone;
pub use crate::visibility::visit_slots;
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Side, Uid, card, definition, run, runner};
pub use abilities::{ability_mode, ability_terms};
pub use actions::{action, archive_terms};
use cards::Board;
pub use cards::stats;
use encounter::BreakQuote;
pub use encounter::{
    combined_pump_offer, cost_message, counter_message, interface_quote, steal_declined,
    trash_shortfall,
};
use message::{Message, msg, nested, number, printed, server};
pub use message::{printed_title, server_label, server_message};
use serde_json::{Value, json};
use trace7_cards::{Effect, Modifier};

fn rd_position(position: usize) -> Message {
    if position == 1 {
        msg("Which card goes on top of R&D?")
    } else {
        number("Which card goes in position {0}?", position as i64)
    }
}

pub fn forced_choice(prompt: crate::ForcedPrompt, id: PrintId) -> Value {
    use crate::ForcedPrompt;
    let message = match prompt {
        ForcedPrompt::Install { source, expended } => msg(definition(source)
            .and_then(|d| d.install_order(expended))
            .map_or("Install a card", |spec| spec.prompt)),
        ForcedPrompt::Target(source) => msg(definition(source)
            .and_then(|d| d.target())
            .map_or("Select", |spec| spec.prompt)),
        ForcedPrompt::Advance(count) => number("Place {0} advancement counters", count),
        ForcedPrompt::RecoverToHq => msg("Add a card to HQ"),
        ForcedPrompt::OrderRd(position) => rd_position(usize::from(position)),
        ForcedPrompt::ReturnToStack => msg("Return a card to the top of your stack"),
        ForcedPrompt::ChooseIce => msg("Choose ice"),
        ForcedPrompt::IcePick(pick) => msg(pick.prompt()),
    };
    message.join(" · ", printed(id)).fields
}

/// The compact playback format omits standard captions and keeps custom
/// wording. Keep in sync with the public outcome names in outcomes.ts.
pub fn win_label(condition: &str) -> Option<&'static str> {
    Some(match condition {
        "points" => "Agenda points",
        "jobComplete" => "Job complete",
        "bonusSecured" => "Bonus secured",
        "lockdown" => "Lockdown",
        "flatline" => "Flatline",
        "exhaustion" => "R&D exhausted",
        "concession" => "Concession",
        "puzzleSolved" => "Puzzle solved",
        "turnEnded" => "Turn ended",
        "wrongGoal" => "Different win condition",
        "missionComplete" => "Mission complete",
        "missionBreach" => "Mission failed",
        "missionDeadline" => "Mission failed · Six o’clock",
        _ => return None,
    })
}

/// Bind the explanation only after decorating the current seat's legal
/// menu. Server callers supply signed keys. Standalone views use a local
/// reference that is never accepted as a live capability.
pub fn pause(pause: Pause, offers: &mut [Value]) -> Value {
    match pause {
        Pause::Held => json!({"reason":"held"}),
        Pause::Always => json!({"reason":"always"}),
        Pause::Able => json!({"reason":"able"}),
        Pause::Board => json!({"reason":"board"}),
        Pause::Ability(i) => {
            let mut reason = json!({"reason":"ability"});
            if let Some(row) = offers.get_mut(i) {
                if row.get("key").is_none() {
                    row["key"] = format!("local.{i}").into();
                }
                reason["key"] = row["key"].clone();
            }
            reason
        }
    }
}

/// Groups belong only to the live menu. Recorded views deliberately supply
/// an empty menu, and the server adds these alongside the signed actions.
pub fn expose_groups(v: &mut Value, g: &Game, seat: Side, menu: &[Action]) {
    let groups = g.interchangeable(seat, menu);
    if !groups.is_empty() {
        v["interchangeable"] = Value::Array(
            groups
                .into_iter()
                .map(|ids| Value::Array(ids.into_iter().map(|id| g.uid(id).into()).collect()))
                .collect(),
        );
    }
}

/// Materialize an independent seat view with a local, unsigned menu.
pub fn view(g: &Game, seat: Side, menu: &[Action]) -> Value {
    Board { g, seat }.project(Some(menu))
}

/// Current decision without unsigned action controls. The live server
/// supplies signed controls separately after projecting this position.
pub fn recorded(g: &Game, seat: Side) -> Value {
    Board { g, seat }.project(None)
}

fn limit(g: &Game, owner: Side) -> usize {
    g.hand_limit(owner)
}
