//! Seat projection. Build a public document from the authorized point of
//! view. The private position and executable choices are never serialized.
mod abilities;
mod actions;
mod behavior;
pub(crate) mod cards;
mod cascades;
mod choices;
pub use cascades::fired_message;
pub use choices::score_lock_key;
mod corp;
mod encounter;
mod funding;
mod message;
mod order;
mod outcome;
pub use order::{OrderedInstruction, ordered_instruction};
mod price;
mod reply;
pub use price::{approach_hint, hq_explanation, price_explanation, rez_shortfall};
pub use reply::reply_instruction;
mod pending;
pub use pending::{expose_order, ice_location_message, psi_result, trace_result};
mod prevention;
mod run_fee;
mod seat;
mod selection;
use seat::{DecisionView, RunView};
use selection::SelectionView;

use crate::priority::{self, Mode, Opening, Pause};
pub use crate::terms::PickPurpose;
use crate::visibility::Zone;
pub use crate::visibility::visit_slots;
use crate::{Action, Game, Kind, Phase, Piece, PrintId, Side, Uid, card, definition, run, runner};
pub use abilities::{ability_mode, ability_terms};
pub use actions::{action, action_offers, archive_terms};
pub use behavior::click_loss_message;
use cards::Board;
pub use cards::stats;
use encounter::BreakQuote;
pub use encounter::{
    boost_detail, combined_pump_offer, cost_message, counter_message, interface_detail,
    interface_quote, steal_card_message, steal_declined, strength_requirement, trash_shortfall,
};
use message::{Message, credit_count, msg, nested, number, printed, server};
pub use message::{
    identity_title, kind_label, printed_instruction, printed_title, server_label, server_message,
};
use serde_json::{Value, json};
use trace7_cards::{Effect, Modifier};

fn rd_position(position: usize) -> Message {
    if position == 1 {
        msg("Which card goes on top of R&D?")
    } else {
        number("Which card goes in position {0}?", position as i64)
    }
}

fn placement_prompt(source: Option<PrintId>, count: u8) -> Message {
    let offer = trace7_cards::orders::PlacementOffer::for_source(source);
    Message::from_text((offer.prompt)(count), source)
}

fn advance_local_prompt(rule: Option<&trace7_cards::orders::Rule>) -> Message {
    match rule {
        Some(trace7_cards::orders::Rule::AdvanceLocal { prompt, .. }) => msg(prompt),
        _ => msg("Choose a card"),
    }
}

fn run_boost_prompt(boost: trace7_cards::selection::RunBoost) -> Message {
    if matches!(boost, trace7_cards::selection::RunBoost::TurnStrength(_)) {
        msg("Choose a breaker")
    } else {
        msg("Choose an icebreaker")
    }
}

fn swap_scored(selected: Option<PrintId>) -> Message {
    match selected {
        None => msg("Choose an agenda"),
        Some(id) => nested("Swap with {0}", printed(id)),
    }
}

fn recycle_aside(count: u8) -> Message {
    number("Shuffle {0} back into your stack", count)
}

pub fn forced_choice(prompt: crate::ForcedPrompt, id: PrintId) -> Value {
    use crate::ForcedPrompt;
    let message = match prompt {
        ForcedPrompt::Install { source, expended } => msg(definition(source)
            .and_then(|d| d.install_order(expended))
            .map_or("Install a card", |spec| spec.prompt)),
        ForcedPrompt::Target {
            source,
            advancement,
        } => definition(source).and_then(|d| d.target()).map_or_else(
            || msg("Choose a card"),
            |spec| corp::target_prompt(spec, advancement),
        ),
        ForcedPrompt::ExchangeHand => msg("HQ"),
        ForcedPrompt::DisableProgram => msg("Cannot use this program during this run."),
        ForcedPrompt::ChooseUpgrade => msg("Choose an upgrade to move"),
        ForcedPrompt::Advance(count) => number("Place {0} advancement counters", count),
        ForcedPrompt::PlaceAnywhere { source, count } => placement_prompt(Some(source), count),
        ForcedPrompt::RecoverToHq => msg("Add a card to HQ"),
        ForcedPrompt::ReturnToHq => msg("Return a card to HQ"),
        ForcedPrompt::ReturnToGrip => msg("Return an installed card to the grip"),
        ForcedPrompt::ReturnCardToGrip => msg("Return a card to the grip"),
        ForcedPrompt::Trade(source) => msg(definition(source)
            .and_then(|d| d.trade)
            .map_or("Choose a card", |trade| trade.prompt)),
        ForcedPrompt::TrashIce => msg("Trash ice"),
        ForcedPrompt::RunnerInstall => msg("Choose a card to install"),
        ForcedPrompt::RunBoost(boost) => run_boost_prompt(boost),
        ForcedPrompt::ProgramSearch(source) => definition(source)
            .and_then(|d| d.program_host?.search)
            .map_or_else(|| msg("Choose a card"), |terms| msg(terms.prompt)),
        ForcedPrompt::BoardTarget(source) => definition(source)
            .and_then(|d| d.board_target)
            .map_or_else(|| msg("Choose a card"), |spec| msg(spec.prompt)),
        ForcedPrompt::OrderHand => msg("Apply order"),
        ForcedPrompt::ShuffleIntoStack => msg("Shuffle into stack"),
        ForcedPrompt::RecycleAside(n) => recycle_aside(n),
        ForcedPrompt::RecycleArchives(n) => number("Shuffle {0} from Archives into R&D", n),
        ForcedPrompt::TrashInstalled(n) => number("Trash {0} installed cards", n),
        ForcedPrompt::OrderRd(position) => rd_position(usize::from(position)),
        ForcedPrompt::ReturnToStack => msg("Return a card to the top of your stack"),
        ForcedPrompt::ChooseIce => msg("Choose ice"),
        ForcedPrompt::Swap { source, incoming } => {
            definition(source).and_then(|d| d.swap()).map_or_else(
                || msg("Choose a card"),
                |rule| {
                    msg(if incoming {
                        rule.incoming
                    } else {
                        rule.outgoing
                    })
                },
            )
        }
        ForcedPrompt::SwapScored(selected) => swap_scored(selected),
        ForcedPrompt::Storage(source, step) => definition(source)
            .and_then(|d| d.storage.as_ref())
            .and_then(|s| s.choice(step))
            .map_or_else(
                || msg("Choose a card"),
                |choice| Message::from_text(choice.prompt, Some(source)),
            ),
        ForcedPrompt::OtherRoot => msg("Access a card in the root of another server"),
        ForcedPrompt::IcePick(pick) => msg(pick.prompt()),
        ForcedPrompt::Attach(host) => msg(host.prompt()),
        ForcedPrompt::HostOnResource => msg("Choose a resource"),
        ForcedPrompt::HostOnCorpScore => msg("Choose an agenda"),
        ForcedPrompt::StoreFromHq => msg("Host a card from HQ"),
        ForcedPrompt::AdvanceLocal(source) => {
            advance_local_prompt(definition(source).and_then(|d| d.order_rule))
        }
        ForcedPrompt::Batch { source, batch } => batch.terms(Some(source)).prompt.map_or_else(
            || msg("Choose a card"),
            |t| Message::from_text(t, Some(source)),
        ),
    };
    message.join(" · ", printed(id)).fields
}

/// The compact playback format omits standard captions and keeps custom
/// wording. Keep in sync with the public outcome names in outcomes.ts.
pub fn win_label(condition: &str) -> Option<&'static str> {
    Some(match condition {
        "points" => "Agenda points",
        "simultaneousPoints" => "Both players reached the agenda point goal",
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

/// An engine position is never a transport document. Project the authorized
/// faces and hide central copy references here, before *any* consumer gets a
/// board. Retain only a one-way remapper for later live controls.
///
/// The remapper and its role binding must never be part of a socket message.
/// Consumers must finish the board before serializing it.
///
/// ```compile_fail,E0277
/// fn send_raw(board: trace7_view::view::SeatBoard) {
///     let _ = serde_json::to_vec(&board);
/// }
/// ```
pub struct SeatBoard {
    seat: Side,
    value: Value,
    aliases: trace7_visibility::CentralAliases,
}

impl SeatBoard {
    pub fn seat(&self) -> Side {
        self.seat
    }

    /// Newly signed options can refer to the same private copies as the
    /// prompt. Use the map from this exact projection after adding them.
    pub fn finish(mut self, attach: impl FnOnce(&mut Value)) -> Value {
        attach(&mut self.value);
        self.aliases.mask_controls(&mut self.value);
        self.value
    }

    pub fn into_parts(self) -> (Value, trace7_visibility::CentralAliases) {
        (self.value, self.aliases)
    }
}

pub fn seat_board(g: &Game, seat: Side, menu: Option<&[Action]>) -> SeatBoard {
    let mut value = Board { g, seat }.project(menu);
    let aliases = if seat == Side::Runner {
        trace7_visibility::mask_live_access(
            &mut value,
            g.runner_pile_access().as_deref(),
            |_, name| trace7_catalog::id(name).is_ok_and(|id| id.card().side == Side::Runner),
        )
    } else {
        Default::default()
    };
    SeatBoard {
        seat,
        value,
        aliases,
    }
}

/// Materialize an independent seat view with a local, unsigned menu.
pub fn view(g: &Game, seat: Side, menu: &[Action]) -> Value {
    seat_board(g, seat, Some(menu)).value
}

/// Current decision without action controls.
pub fn recorded(g: &Game, seat: Side) -> Value {
    seat_board(g, seat, None).value
}

fn limit(g: &Game, owner: Side) -> usize {
    g.hand_limit(owner)
}
