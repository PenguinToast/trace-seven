//! Adapt an already seat-filtered projection to the browser. Slot names are
//! public locations, never copy identifiers from a private pile. Only an
//! authenticated offer, scoped to this exact branch, can mutate the game.
mod keys;
pub(super) use super::timeline::Projected;
use super::{ManualMatch, Match, Side};
pub(super) use keys::SignedMenu;
use serde_json::Value;
use trace7_live::manual;

pub(super) fn omit_nulls(value: &mut Value) {
    if let Some(fields) = value.as_object_mut() {
        fields.retain(|_, v| !v.is_null());
    }
}

/// No unresolved central references cross the renderer boundary.
pub(super) fn view(game: &ManualMatch, side: Side) -> Value {
    manual::view::recorded(game.trusted_game(), side)
}

/// Resolve the displayed encounter in this seat's projection. Traversal
/// position can still point at the parent run during a forced encounter.
pub(super) fn encountered_ice(view: &Value) -> Option<&Value> {
    fn find<'a>(card: &'a Value, uid: &str) -> Option<&'a Value> {
        if card["uid"] == uid {
            return Some(card);
        }
        card["hosted"].as_array()?.iter().find_map(|p| find(p, uid))
    }

    let run = &view["run"];
    let uid = run["ice"].as_str()?;
    let ice = find(&run["temporaryIce"], uid).or_else(|| {
        view["servers"].as_array()?.iter().find_map(|server| {
            ["ice", "root"].into_iter().find_map(|zone| {
                server[zone]
                    .as_array()?
                    .iter()
                    .find_map(|card| find(card, uid))
            })
        })
    })?;
    let print = manual::id(ice["id"].as_str()?).ok()?;
    (print.card().kind == manual::Kind::Ice).then_some(ice)
}

pub(super) fn caption(a: &Value) -> String {
    default_caption(a["kind"].as_str().unwrap_or_default())
}

pub(super) fn default_caption(kind: &str) -> String {
    match kind {
        "keep" => "Keep hand",
        "mulligan" => "Take a mulligan",
        "credit" => "Gain 1 credit",
        "draw" => "Draw 1 card",
        "end-turn" => "End turn",
        "continue" => "Continue",
        "discard" => "Discard",
        "concede" => "Concede",
        _ => "Choose",
    }
    .to_owned()
}
pub(super) fn menu(m: &Match, game: &ManualMatch, side: Side) -> Vec<Value> {
    let actions = game.menu(side);
    if actions.is_empty() {
        return Vec::new();
    }
    let signed = SignedMenu::new(m, game, side);
    let mut offers = manual::view::action_offers(game.trusted_game(), actions);
    let mut scratch = Vec::new();
    for (i, offer) in offers.iter_mut().enumerate() {
        if offer["keepTurnPass"] == true
            && !m.allow_turn_pass()
            && let Some(fields) = offer.as_object_mut()
        {
            fields.remove("keepTurnPass");
        }
        offer["key"] = signed.key(i).into();
        if let Some(identity) = keys::repeat_key(m, game, &actions[i], &mut scratch) {
            offer["repeatKey"] = identity.into();
        }
    }
    offers
}

/// An unaffordable steal leaves a pending access to a private pile.
/// Use identical HQ prints so disclosing a position is the only signal.
#[cfg(test)]
pub(super) fn central_access(server: &str) -> ManualMatch {
    use serde_json::json;
    use trace7_live::manual::Action;
    let from = if server == "hq" { "hand" } else { "deck" };
    let mut definition = json!({
        "id":"blocked","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":4},
        "servers":[]
    });
    definition["corp"][from] = if server == "hq" {
        json!(["bellona", "bellona", "bellona"])
    } else {
        json!(["bellona"])
    };
    let mut game = ManualMatch::from_puzzle(&definition).unwrap();
    let mut running = false;
    for _ in 0..32 {
        let state = game.trusted_game();
        if state.phase_name() == "access" {
            break;
        }
        let seat = state.side;
        let action = Action::Run(server.into());
        let menu = game.menu(seat);
        let start = menu.iter().position(|a| a == &action);
        if start.is_some() {
            assert!(!running);
            running = true;
        }
        let n = start
            .or_else(|| menu.iter().position(|a| a == &Action::Continue))
            .unwrap_or_else(|| panic!("missing {server} run or pass at {menu:?}"));
        game.apply(seat, game.revision(), n).unwrap();
    }

    assert_eq!(game.trusted_game().phase_name(), "access");
    game
}
