//! A demonstration starts from the authored position with its own bot and
//! priority state. It cannot see live player choices, deck order or progress.
use super::super::portable::AccessCost;
use super::super::{Timing, board, bot, playback, timeline::PendingLog};
mod author;
#[cfg(test)]
pub(super) use author::encode::diagnostic as record_action;
mod bundle;
#[cfg(test)]
pub(super) use bundle::record as record_bundle;
#[cfg(test)]
mod books;
mod legacy;
#[cfg(test)]
mod wire_tests;
pub(in crate::native) use legacy::catalog;
pub(super) use legacy::legacy_question;
#[cfg(test)]
mod locations;
pub(super) mod menu;
mod payment;
use super::super::plan::{self, Choice as BoardChoice};
#[cfg(test)]
pub(super) use locations::{location, slot_of};
mod controls;
use super::{ManualMatch, Plan, PrintId, Result, Side};
use crate::native::matches::timing::{Pause, Stop};
#[cfg(test)]
pub(in crate::native) use author::diagnostic_line;
pub(in crate::native) use author::{author_play, diagnostic_options};
use serde::Deserialize;
use serde_json::{Value, json};

const UNAVAILABLE: &str = "This puzzle has no demonstration.";

/// Populate portable recording fields in editor output. Use the normal
/// projection for every frame sent to a seat or to a replay viewer.
#[cfg(test)]
pub(super) fn with_modes(game: &ManualMatch, side: Side, mut view: Value) -> Value {
    if let Some(rows) = view["actions"].as_array_mut() {
        for (row, action) in rows.iter_mut().zip(game.menu(side)) {
            if let Some(pick) = game.trusted_game().row_choice(action) {
                row["rowOperation"] = pick.operation.key().into();
                if matches!(
                    pick.operation,
                    trace7_live::manual::RowOperation::KeepPaid(_)
                ) {
                    row["exceptSub"] = pick.index.into();
                }
            }
            if row["kind"] == "choice"
                && row["mode"].is_null()
                && let Some(mode) = game.trusted_game().playback_mode(action)
            {
                row["mode"] = mode.into();
            }
        }
    }
    author::encode::distinguish(game, side, &mut view);
    view
}

/// Puzzle references name a print and optionally a one-based location on
/// the actor's board. Never look up a supplied live handle.
#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Print {
    id: PrintId,
    #[serde(skip_serializing_if = "Option::is_none")]
    uid: Option<String>,
}

/// A granted fire can address another piece of ice, even outside a run.
/// Both the author and the reader resolve the same visible subject.
#[cfg(test)]
fn focused_ice(view: &Value) -> Option<&Value> {
    let focus = &view["focus"];
    let id = trace7_live::manual::id(focus["id"].as_str()?).ok()?;
    (id.card().kind == trace7_live::manual::Kind::Ice).then_some(focus)
}

#[cfg(test)]
pub(super) fn current_ice(view: &Value) -> Option<&Value> {
    board::encountered_ice(view)
}

/// Historical puzzle authors could update timing while extending an older line.
/// Retain the marker on round-trip. Every move resolves under current rules.
fn resume_timing<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<u8>, D::Error> {
    match u8::deserialize(d)? {
        version @ 2..=trace7_live::manual::CURRENT_TIMING => Ok(Some(version)),
        _ => Err(serde::de::Error::custom("Invalid puzzle timing version")),
    }
}

#[derive(serde::Serialize, Deserialize)]
pub(super) struct Step {
    pub(super) actor: Side,
    #[serde(
        default,
        deserialize_with = "variant",
        skip_serializing_if = "Option::is_none"
    )]
    variant: Option<String>,
    #[serde(
        rename = "resumeTiming",
        default,
        deserialize_with = "resume_timing",
        skip_serializing_if = "Option::is_none"
    )]
    resume_timing: Option<u8>,
    #[serde(
        default,
        deserialize_with = "bundle::decode",
        skip_serializing_if = "Option::is_none"
    )]
    bundle: Option<bundle::Bundle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credits: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clicks: Option<u8>,
    #[serde(flatten)]
    command: Command,
}

fn variant<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<String>, D::Error> {
    let id = String::deserialize(d)?;
    if id.len() != 32
        || !id
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
    {
        return Err(serde::de::Error::custom("Invalid puzzle variant"));
    }
    Ok(Some(id))
}

// Only interpret fields belonging to the recorded command. In particular,
// an amount, mode or subroutine index cannot silently turn into a pass.
#[derive(serde::Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
enum Command {
    Advance {
        card: Print,
    },
    Score {
        card: Print,
    },
    Rez {
        card: Print,
    },
    Play {
        card: Print,
    },
    Install {
        card: Print,
        #[serde(skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        host: Option<Print>,
    },
    EndTurn {},
    Pause {
        when: Pause,
        enabled: bool,
    },
    Timing {
        window: Stop,
        policy: trace7_live::manual::priority::Mode,
    },
    CancelOrder {},
    Purge {},
    RemoveTag {},
    JackOut {},
    Expend {
        card: Print,
    },
    Bid {
        contest: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
    },
    Pay {
        account: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
        #[serde(skip_serializing_if = "Option::is_none")]
        remaining: Option<Vec<payment::Share>>,
    },
    Credit {},
    Draw {},
    Run {
        server: String,
    },
    Pass {},
    Approach {
        server: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ice: Option<Target>,
    },
    Steal {
        card: Print,
        #[serde(rename = "accessCost", skip_serializing_if = "Option::is_none")]
        access_cost: Option<AccessCost>,
    },
    Trash {
        card: Print,
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
        #[serde(rename = "accessCost", skip_serializing_if = "Option::is_none")]
        access_cost: Option<AccessCost>,
    },
    Leave {
        card: Print,
    },
    Choice {
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
        #[serde(skip_serializing_if = "Option::is_none")]
        purpose: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        amount: Option<u16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        server: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        answer: Option<bool>,
    },
    Ability {
        source: Print,
        #[serde(rename = "accessCost", skip_serializing_if = "Option::is_none")]
        access_cost: Option<AccessCost>,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<Print>,
        #[serde(skip_serializing_if = "Option::is_none")]
        mode: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        index: Option<usize>,
    },
    Select {
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
        #[serde(skip_serializing_if = "Option::is_none")]
        purpose: Option<String>,
        #[serde(deserialize_with = "selection_targets")]
        targets: Vec<Target>,
    },
    Subtypes {
        #[serde(skip_serializing_if = "Option::is_none")]
        source: Option<Print>,
        types: Vec<String>,
    },
    Subroutine {
        ice: Print,
        index: usize,
        effect: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        breaker: Option<Print>,
    },
    Break {
        ice: Print,
        breaker: Print,
        subroutines: Vec<usize>,
        #[serde(rename = "breakCounter", skip_serializing_if = "Option::is_none")]
        break_counter: Option<CounterCost>,
        #[serde(rename = "counterBoost", skip_serializing_if = "Option::is_none")]
        counter_boost: Option<CounterCost>,
    },
}

#[derive(serde::Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CounterCost {
    #[serde(rename = "type")]
    kind: PumpCounter,
    count: std::num::NonZeroU16,
}

#[derive(serde::Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PumpCounter {
    Power,
    Virus,
}

#[derive(serde::Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Target {
    Card(Print),
    Slot {
        server: String,
        zone: String,
        position: usize,
    },
}

fn selection_targets<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Vec<Target>, D::Error> {
    let cards = Vec::<Target>::deserialize(d)?;
    if !(1..=512).contains(&cards.len()) {
        return Err(serde::de::Error::custom("Invalid puzzle target count"));
    }
    Ok(cards)
}

#[cfg(test)]
fn approaching(v: &Value) -> Option<(usize, &Value)> {
    let position = usize::try_from(v["run"]["position"].as_u64()?)
        .ok()?
        .checked_sub(2)?;
    let ice = v["servers"]
        .as_array()?
        .iter()
        .find(|s| s["id"] == v["run"]["server"])?["ice"]
        .get(position)?;
    Some((position + 1, ice))
}

/// A puzzle log uses the same seat-filtered journal as a live decision.
/// Keep only the latest decision on the board. The recorder can separately
/// request all messages for the solver or the current reply author.
fn log_tail(view: &mut Value, messages: &[Value], count: usize) {
    // A blank live-board log must not mask an authored journal.
    view.as_object_mut().unwrap().remove("log");
    view["logCount"] = count.into();
    view["logMessages"] = json!(messages);
}

/// Solver-only replay facts carry neither the authorization to run a
/// shortcut nor the recorder's selectors for private and duplicate copies.
/// Preserve the selected command separately from the effective move. In
/// particular an ICE replacement can have a lower price than the offer.
fn played_move(
    game: &ManualMatch,
    view: &Value,
    movement: &Value,
    choice: &BoardChoice,
) -> Result<Value> {
    let actor = game.trusted_game().side;
    if let Some((actions, plan)) = choice.group() {
        return playback::Group::planned(game.trusted_game(), view, actions, plan)
            .1
            .map(|g| g.movement(actor.name()))
            .ok_or_else(|| UNAVAILABLE.into());
    }
    let action = choice.action();
    if game.trusted_game().ordered_source(action).is_some() {
        return playback::Group::ordered(game.trusted_game(), view, std::iter::once(action))
            .map(|g| g.movement(actor.name()))
            .ok_or_else(|| UNAVAILABLE.into());
    }
    if let Ok(selection) = choice.selected()
        && (selection.replacements().is_some() || selection.discards().is_some())
        && let Some(detail @ (playback::Detail::Install { .. } | playback::Detail::Discard { .. })) =
            playback::Detail::capture(game, &selection, || std::borrow::Cow::Borrowed(view))
    {
        let mut fact = json!(detail);
        fact["actor"] = json!(actor);
        if let Some(removed) = fact["removed"].as_array_mut() {
            for row in removed {
                if let Some(card) = row["card"].as_object_mut() {
                    card.remove("uid");
                }
            }
        }
        return Ok(fact);
    }
    let g = game.trusted_game();
    if let Some(choices) = choice.picks() {
        // The complete permutation authorizes this order. Once there is
        // only one R&D card left, it falls into place automatically.
        let automatic = matches!(
            g.prompt.map(|p| p.effect),
            Some(trace7_live::manual::cards::Effect::OrderRd { .. })
        ) && Some(choices.len()) == g.picks_remaining();
        let n = choices.len().saturating_sub(usize::from(automatic));
        let actions = choices[..n]
            .iter()
            .copied()
            .map(trace7_live::manual::Action::Select);
        return playback::Group::selected(view, g, actions)
            .map(|group| group.movement(actor.name()))
            .ok_or_else(|| UNAVAILABLE.into());
    }
    // A puzzle step selects a legal action. The matched action supplies
    // the same pre-decision facts as a live move, including printed modes.
    if (g.reply(action).is_some()
        || g.printed_choice(action).is_some()
        || g.row_choice(action).is_some()
        || super::super::portable::central(g, action).is_some()
        || matches!(
            action,
            trace7_live::manual::Action::Install {
                server: Some(_),
                ..
            }
        )
        || matches!(action, trace7_live::manual::Action::Encounter(c) if g.access_quote(*c).is_some()))
        && let Ok(selected) = choice.selected()
        && let Some(detail) =
            playback::Detail::capture(game, &selected, || std::borrow::Cow::Borrowed(view))
                .or_else(|| playback::Detail::ordinary(g, actor, &selected, "choice", &Value::Null))
    {
        return Ok(playback_move(detail.movement(actor.name())));
    }
    let mut fact = movement.clone();
    if fact["kind"] == "select" {
        if let Some(purpose) = g.recorded_selection(action) {
            fact["purpose"] = json!(purpose);
        } else if let Some(row) = fact.as_object_mut() {
            row.remove("purpose");
        }
    }
    Ok(fact)
}

fn playback_move(mut movement: Value) -> Value {
    let Some(fields) = movement.as_object_mut() else {
        return movement;
    };
    fields.remove("variant");
    fields.remove("resumeTiming");
    if let Some(bundle) = fields.remove("bundle") {
        if fields.get("kind").and_then(Value::as_str) == Some("break")
            && let Some(subs) = bundle["breakPlan"]["subs"].as_array()
        {
            fields.insert("subroutines".into(), json!(subs));
        }
    }
    if let Some(shares) = fields.get_mut("remaining").and_then(Value::as_array_mut) {
        for share in shares {
            if let Some(source) = share.get_mut("source").and_then(Value::as_object_mut) {
                source.remove("uid");
            }
        }
    }
    for key in ["card", "host", "target", "source", "breaker", "ice"] {
        if let Some(card) = fields.get_mut(key).and_then(Value::as_object_mut) {
            card.remove("uid");
        }
    }
    if let Some(targets) = fields.get_mut("targets").and_then(Value::as_array_mut) {
        for target in targets.iter_mut().filter_map(Value::as_object_mut) {
            target.remove("uid");
        }
    }
    movement
}

/// Authored positions can include a title, an opposing opening turn and
/// startup effects. Project them from the same journal as a live opening.
fn opening_messages(game: &ManualMatch, viewer: Side) -> Vec<Value> {
    use super::super::{events::Events, transcript};
    transcript::render(game, viewer, Side::Corp, "opening", &Events::capture(game)).into_captions()
}

fn frame(
    game: &ManualMatch,
    side: Side,
    rev: i32,
    movement: Value,
    label: String,
    messages: &[Value],
    count: usize,
) -> Result<playback::Position> {
    let seat = trace7_live::manual::view::seat_board(game.trusted_game(), side, None);
    let view = board::Projected::demonstration(seat, messages, count);
    Ok(playback::Position {
        rev,
        view: playback::recorded(view)?,
        at: None,
        movement: playback_move(movement),
        label,
    })
}

fn mask_answer(frame: &mut playback::Position, side: Side) {
    frame.movement = json!({"kind":"pass","actor":side});
    frame.label = "Pass priority".into();
}

pub(super) fn tape(def: &Value, side: Side, line: usize, request: &Value) -> Result<Value> {
    replay(def, side, line, Some(request))
}

/// Private publication and editor checks must follow the specified defense
/// to its stopping point. Public demonstrations always show a winning line.
pub(super) fn verify(def: &Value, side: Side, line: usize) -> Result<()> {
    replay(def, side, line, None).map(|_| ())
}

fn replay(def: &Value, side: Side, line: usize, playback: Option<&Value>) -> Result<Value> {
    let request = playback.unwrap_or(&Value::Null);
    let mut game = ManualMatch::from_recorded_puzzle(def)?;
    let mut timing = Timing::puzzle(def)?;
    timing.configure(&mut game);
    timing.settle(&mut game)?;
    let mut plan = Plan::load(def)?;
    let mut memory = trace7_ai::Memory::default();
    let mut lines = super::lines(def).enumerate();
    let selected = lines.clone().nth(line).ok_or(UNAVAILABLE)?;
    let defense = selected.1["defense"] == true && playback.is_none();
    let (line, script) = if selected.1["defense"] == true && !defense {
        lines
            .find(|(_, p)| p["defense"] != true)
            .ok_or(UNAVAILABLE)?
    } else {
        selected
    };
    if let Some(plan) = &mut plan {
        plan.tie_break = line;
    }
    let moves = legacy::moves(def, script["moves"].as_array().ok_or(UNAVAILABLE)?);
    let mut used = 0;
    let mut options = json!({"perspective":side});
    for field in ["compression", "formatVersion", "legacyMove"] {
        if let Some(v) = request.get(field) {
            options[field] = v.clone();
        }
    }
    let brief = json!({"side":side,"branch":0,"winner":side});
    let mut stream = playback::Stream::granted(
        "replay",
        &options,
        &brief,
        side,
        super::super::grants::View::Seat(side),
    )?;
    let mut rev = 0;
    let opening = opening_messages(&game, side);
    let mut count = opening.len();
    let mut latest = frame(
        &game,
        side,
        0,
        json!({"kind":"opening"}),
        "Starting position".into(),
        &opening,
        count,
    )?;
    // Puzzle demonstrations have a stricter limit than full games.
    let mut scratch = Vec::new();
    let mut remaining = 16 * 1024 * 1024usize;
    // An early answer is private until both players pass. Hold its frame
    // (and any intervening frames) until resolution can confirm it. All
    // frames still count against the same demonstration size bound.
    let mut queued = Vec::new();
    let mut defer = false;
    loop {
        scratch.clear();
        serde_json::to_writer(&mut scratch, latest.view.as_value()).map_err(|_| UNAVAILABLE)?;
        remaining = remaining
            .checked_sub(scratch.len())
            .ok_or("This puzzle is too large. Shorten the solution, notes or card lists.")?;
        if playback.is_some() {
            if defer {
                queued.push(latest);
            } else {
                stream.position(latest)?;
            }
        }
        if game.trusted_game().is_finished() {
            break;
        }
        let actor = game.trusted_game().side;
        if defense && actor == side && used == moves.len() {
            break;
        }
        rev += 1;
        if rev as usize > moves.len() + 100 {
            return Err(UNAVAILABLE.into());
        }
        let (choice, movement, label, pair) = if actor == side {
            let movement = moves.get(used).ok_or(UNAVAILABLE)?;
            let step = Step::deserialize(movement).map_err(|_| UNAVAILABLE)?;
            used += 1;
            if controls::apply(&step, &mut timing, &mut game)? {
                latest = frame(
                    &game,
                    side,
                    rev,
                    movement.clone(),
                    "Timing preference".into(),
                    &[],
                    count,
                )?;
                continue;
            }
            let choice = step.selection(&game)?;
            let view = game.view(actor).ok_or(UNAVAILABLE)?;
            let index = choice.index(&game)?;
            let label = board::caption(&view["actions"][index]);
            let pair = legacy::Pair::offered(&game, &step, index, moves.get(used));
            let fact = played_move(&game, &view, movement, &choice)?;
            (choice, fact, label, pair)
        } else {
            let selected = match plan.as_mut() {
                Some(p) => p.choose(&game, rev)?,
                None => None,
            };
            let selected = match selected {
                Some(super::Reply::Control(control)) => {
                    control.apply(&mut game, &mut timing)?;
                    latest = frame(
                        &game,
                        side,
                        rev,
                        json!({"kind":"private","actor":actor}),
                        "Opponent decision".into(),
                        &[],
                        count,
                    )?;
                    continue;
                }
                Some(super::Reply::Move(choice)) => Some(choice),
                None => None,
            };
            let choice = bot::puzzle_decision(&game, &mut memory, selected)?;
            let label = if actor.is_corp() {
                "Corp decision"
            } else {
                "Runner decision"
            };
            (
                choice,
                json!({"kind":"private","actor":actor}),
                label.into(),
                None,
            )
        };
        let early = playback.is_some()
            && actor == side
            && game.trusted_game().early_answer(choice.action());
        let log = PendingLog::begin(&mut game, actor, &choice)?;
        choice
            .apply_scripted(&mut game, actor, &mut timing)
            .map_err(|_| UNAVAILABLE)?;
        if pair.is_some_and(|p| p.completed(&game)) {
            used += 1;
        }
        let mut logs = Default::default();
        log.finish(&game, &mut logs);
        let rows = &logs[side as usize];
        count += rows.len();
        latest = frame(&game, side, rev, movement, label, rows, count)?;
        if defer || early {
            let state = game.trusted_game();
            let committed = state.answer_committed();
            let pending = !committed && !state.is_finished() && state.has_queued_answer();
            if defer && !pending {
                if !committed {
                    mask_answer(&mut queued[0], side);
                }
                for position in queued.drain(..) {
                    stream.position(position)?;
                }
            } else if early && !pending && !committed {
                mask_answer(&mut latest, side);
            }
            defer = pending;
        }
    }
    if (game.trusted_game().winner == Some(side)) == defense
        || used != moves.len()
        || plan.as_ref().is_some_and(|p| !p.reached(line))
    {
        return Err(UNAVAILABLE.into());
    }
    if playback.is_none() {
        return Ok(Value::Null);
    }
    stream.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collecting_income_in_a_demonstration_keeps_both_payments_and_their_sources() {
        use trace7_live::manual::{Action, Side::Runner, TriggerPlan};
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"income", "side":"runner","active":"corp","clicks":0,
            "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["ice_wall"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":3,"deck":["sure_gamble"]},
            "rig":[{"id":"daily_casts","counters":{"credit":6}},
                   {"id":"daily_casts","counters":{"credit":4}}]
        })).unwrap();
        game.set_priority([true; 2], false, false);
        for _ in 0..16 {
            let seat = game.trusted_game().side;
            let menu = game.menu(seat);
            if seat == Runner
                && menu.len() == 2
                && menu
                    .iter()
                    .all(|a| game.trusted_game().ordered_source(a).is_some())
            {
                let view = game.view(seat).unwrap();
                let plan =
                    plan::Plan::group(&game, seat, 1, vec![1, 0], TriggerPlan::Collect).unwrap();
                let choice = BoardChoice::planned(&game, seat, 1, plan).unwrap();
                let fact = played_move(&game, &view, &Value::Null, &choice).unwrap();
                assert_eq!(fact["kind"], "collect");
                assert_eq!(fact["credits"], 4);
                assert_eq!(fact["targets"].as_array().unwrap().len(), 2);
                assert_ne!(fact["targets"][0]["uid"], fact["targets"][1]["uid"]);
                choice.apply(&mut game, seat).unwrap();
                assert_eq!(game.trusted_game().runner.credits, 7);
                return;
            }
            let next = menu
                .iter()
                .position(|a| matches!(a, Action::Continue | Action::EndTurn))
                .unwrap();
            game.apply(seat, game.revision(), next).unwrap();
        }
        panic!("missing start-of-turn income");
    }

    #[test]
    fn identical_grip_losses_keep_distinct_signed_and_portable_choices_after_restore() {
        use crate::native::{
            KEY,
            matches::{Match, perspective, selective::restore, test_seats},
        };
        use trace7_live::manual::{
            Action,
            Side::{Corp, Runner},
        };
        KEY.get_or_init(|| [42; 32]);
        let m: Match = serde_json::from_value(json!({
            "id":"quoted","title":"Test","seed":"puzzle/quoted","at":10,
            "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
        }))
        .unwrap();
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
            "corp":{"identity":"skorpios_defense_systems_persuasive_power","credits":10,
                "deck":["hedge_fund"],"hand":["high_profile_target"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,
                "deck":["diesel"],"hand":["sure_gamble","sure_gamble"]}
        }))
        .unwrap();
        Timing::smart().settle(&mut game).unwrap();
        let play = game
            .menu(Corp)
            .iter()
            .position(|a| matches!(a, Action::Play { .. }))
            .unwrap();
        game.apply(Corp, game.revision(), play).unwrap();
        let offers = board::menu(&m, &game, Corp);
        let views = [Corp, Runner].map(|seat| trace7_live::manual::board(&game, seat));
        let public = perspective::project(&views, "public").unwrap();
        for view in [&views[1], &public] {
            assert!(view["actions"].as_array().is_none_or(Vec::is_empty));
        }
        let menu = menu::Menu::new(&game, Corp).unwrap();
        let mut picks = Vec::new();
        for (i, action) in game.menu(Corp).iter().enumerate() {
            let Action::Select(uid) = *action else {
                continue;
            };
            let row = &offers[i];
            assert_eq!(row["id"], "sure_gamble");
            assert!(row.get("card").is_none());
            let key = row["key"].as_str().unwrap();
            let script = json!(menu.record(i).unwrap());
            assert!(!script.to_string().contains(&game.trusted_game().uid(uid)));
            let mut resumed = restore(&game);
            let other = menu::Menu::new(&resumed, Corp).unwrap();
            assert_eq!(other.index(&Step::deserialize(&script).unwrap()), Some(i));
            assert_eq!(board::menu(&m, &resumed, Corp)[i], *row);
            plan::Request::parse(Corp, &json!({"key":key}))
                .unwrap()
                .resolve(&m, &resumed, Corp)
                .unwrap()
                .apply(&mut resumed, Corp)
                .unwrap();
            let state = resumed.trusted_game();
            assert_eq!(state.runner.removed.len(), 1);
            assert_eq!(state.runner.removed[0].uid, uid);
            picks.push(key);
        }
        assert_eq!(picks.len(), 2);
        assert_ne!(picks[0], picks[1]);
    }

    #[test]
    fn redirected_breach_uses_the_run_server_and_never_selects_a_root_by_accident() {
        let step = json!({"actor":"runner","kind":"choice","purpose":"access","server":"archives"});
        let mut board = json!({"side":"runner","run":{"server":"archives"},"actions":[
            {"kind":"choice","pickPurpose":"access","id":"flagship","card":"root","cardPick":true},
            {"kind":"choice","pickPurpose":"access"},
        ]});
        let step = Step::deserialize(&step).unwrap();
        assert_eq!(step.resolve(&board), Some(1));
        board["run"]["server"] = "rd".into();
        assert_eq!(step.resolve(&board), None);
        board["run"]["server"] = "archives".into();
        board["actions"].as_array_mut().unwrap().pop();
        assert_eq!(step.resolve(&board), None);
    }

    #[test]
    fn duplicate_choices_require_a_visible_position_on_the_acting_board() {
        let v = json!({
            "side":"runner",
            "runner":{"hand":[{"uid":"one","id":"botulus"},{"uid":"two","id":"botulus"}]},
            "corp":{"hand":[{"uid":"one"}]},
            "actions":[
                {"kind":"play","id":"botulus","card":"two","creditCost":1},
                {"kind":"play","id":"botulus","card":"one","creditCost":1}
            ]
        });
        let mut install =
            json!({"actor":"runner","kind":"install","card":{"id":"botulus"},"credits":1});
        let resolve = |m: &Value| Step::deserialize(m).unwrap().resolve(&v);
        assert_eq!(resolve(&install), None);
        for invalid in [
            "one",
            "grip.0",
            "grip.3",
            "hq.1",
            "stack.1",
            "grip.1.hosted.1",
        ] {
            install["card"]["uid"] = invalid.into();
            assert_eq!(resolve(&install), None);
        }
        install["card"]["uid"] = "grip.1".into();
        assert_eq!(resolve(&install), Some(1));
        install["credits"] = 0.into();
        assert_eq!(resolve(&install), None);
        install["amount"] = 1.into();
        assert!(Step::deserialize(&install).is_err());
    }

    #[test]
    fn completed_solutions_are_solver_only_and_cannot_advertise_an_invalid_line() {
        let mut invalid = Vec::new();
        for book in [
            include_str!("../../../../../../puzzles/catalog.json"),
            include_str!("../../../../../../puzzles/expansion.json"),
        ] {
            for mut p in serde_json::from_str::<Vec<Value>>(book).unwrap() {
                let key = p["id"].as_str().unwrap();
                let side = Side::deserialize(&p["side"]).unwrap();
                let options = json!({"formatVersion":3,"perspective":"omni"});
                // An alternate line can include a defense. A public tape
                // substitutes a winning line in that case, so verify each
                // script directly before testing the public demonstration.
                for (line, script) in super::super::lines(&p).enumerate() {
                    if (line > 0 || script["defense"] == true)
                        && let Err(error) = super::verify(&p, side, line)
                    {
                        invalid.push(format!("{key} line {line} {error}"));
                    }
                }
                let reply = match tape(&p, side, 0, &options) {
                    Ok(reply) => reply,
                    Err(e) => {
                        invalid.push(format!("{key} {e}"));
                        continue;
                    }
                };
                assert_eq!(reply["perspective"], p["side"]);
                let steps = reply["steps"].as_array().unwrap();
                assert!(steps.len() > p["moves"].as_array().unwrap().len());
                assert_eq!(steps[0]["move"]["kind"], "opening");
                for step in &steps[1..] {
                    let movement = &step["move"];
                    if movement["actor"] != side.name() {
                        assert_eq!(*movement, json!({"actor":side.other(),"kind":"private"}));
                    }
                }
                // An otherwise winning tape with an obsolete extra move
                // must not be presented as the current answer.
                p["moves"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"kind":"draw","actor":side}));
                assert!(tape(&p, side, 0, &options).is_err());
            }
        }
        assert!(invalid.is_empty(), "failed solutions {invalid:?}");
    }
}
