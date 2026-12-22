//! Log the public consequences of a decision, including automatic priority
//! passes. Only seat-projected cards and explicit public reveal events can
//! supply names. A private search offer never identifies the selected copy.
use super::{ManualMatch, Side, language};
use serde_json::Value;
use trace7_live::manual::{Phase, card, id};

fn draw(side: &str, n: u64) -> String {
    let noun = if n == 1 { "card" } else { "cards" };
    format!("{side} draws {n} {noun}")
}

fn hand(view: &Value, player: &str) -> usize {
    view[player]["hand"].as_array().map_or(0, Vec::len)
}

fn drawn(before: &Value, after: &Value, player: &str) -> u64 {
    let deck = |v: &Value| v[player]["deck"].as_u64().unwrap_or_default();
    deck(before).saturating_sub(deck(after))
}

pub(super) fn lines(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    caption: String,
    view: &Value,
    previous: &Value,
) -> Vec<String> {
    if kind == "opening" {
        return ["corp", "runner"]
            .map(|side| draw(side, hand(view, side) as u64))
            .into();
    }
    if kind == "preference" {
        return Vec::new();
    }
    let state = game.trusted_game();
    let player = actor.name();
    let mut log = Vec::new();
    let run = &view["run"];
    let prior = &previous["run"];
    let site = || run["server"].as_str().map(language::server_label);
    let new_turn = state.turn > 0
        && (view["turn"] != previous["turn"] || view["active"] != previous["active"]);
    let discarded = hand(previous, player).saturating_sub(hand(view, player));
    match kind {
        "credit" => log.push(format!("{player} gains 1 credit")),
        "draw" => log.push(draw(player, drawn(previous, view, player).max(1))),
        "keep" => log.push(format!("{player} keeps their hand")),
        "mulligan" => {
            log.push(format!("{player} takes a mulligan"));
            log.push(draw(player, hand(previous, player) as u64));
        }
        "run" if let Some(s) = site() => log.push(format!("Runner runs {s}")),
        // A multi-card discard happens atomically. Never use the actor's
        // choice caption for a facedown card, even on the last selection.
        "select" | "end-turn" if discarded > 0 && (new_turn || view["phase"] == "end-window") => {
            log.push(format!("{player} discards {discarded}"))
        }
        "select" if state.phase == Phase::Discard => (),
        "select" if !state.revealed.is_empty() => (),
        "continue" | "end-turn" => (),
        "choice" if previous["phase"] == "access" && run.is_null() => (),
        _ => log.push(caption),
    }
    if kind != "concede" {
        if !state.corp_look.is_empty() {
            log.push(if viewer == Side::Corp {
                let titles = state
                    .corp_look
                    .iter()
                    .map(|id| id.card().title.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("Top of R&D · {titles}")
            } else {
                "Opponent decision".into()
            });
        }
        for print in &state.revealed {
            let c = print.card();
            log.push(format!("{} reveals {}", c.side.name(), c.title));
        }
    }
    if new_turn {
        log.push(format!("Turn {} · {}", state.turn, state.active.name()));
    }
    if state.active.is_corp()
        && (new_turn || previous["phase"] == "start-window")
        && drawn(previous, view, "corp") > 0
    {
        log.push(draw("corp", 1));
    }
    let successful = |r: &Value| matches!(r["phase"].as_str(), Some("success" | "breach"));
    if successful(run)
        && !successful(prior)
        && let Some(s) = site()
    {
        log.push(format!("Successful run on {s}"));
    }
    if view["phase"] == "access" && view["decision"] == "runner" {
        // The two recordings stay aligned, so public/omni merging never
        // pairs a private access with an unrelated line in the other view.
        log.push(
            if viewer == Side::Runner
                && let Some(s) = view["accessing"]["id"].as_str()
                && let Ok(n) = id(s)
            {
                format!("Access {}", card(n).title)
            } else {
                "Opponent decision".into()
            },
        );
    }
    if prior.is_object() && run.is_null() {
        log.push(
            if successful(prior) {
                "Run ends · successful"
            } else {
                "Run ends"
            }
            .into(),
        );
    }
    log
}

#[cfg(test)]
mod tests {
    use super::super::{SIDES, board, fixed_game};
    use super::*;

    #[test]
    fn opening_to_rd_access_masks_discard_and_card_across_priority_passes() {
        let mut game = fixed_game("private-archives", "starter");
        let mut previous = SIDES.map(|viewer| board::view(&game, viewer));
        let mut logs = SIDES.map(|viewer| {
            lines(
                &game,
                viewer,
                Side::Corp,
                "opening",
                String::new(),
                &previous[viewer as usize],
                &Value::Null,
            )
        });
        for _ in 0..50 {
            let actor = game.trusted_game().side;
            let acting = game.acting_view(actor).unwrap();
            let menu = acting["actions"].as_array().unwrap();
            let pick = menu
                .iter()
                .position(|a| {
                    matches!(a["kind"].as_str(), Some("keep" | "continue"))
                        || (actor == Side::Corp && a["kind"] == "credit")
                        || (a["kind"] == "run" && a["server"] == "rd")
                })
                .unwrap_or(0);
            let kind = menu[pick]["kind"].as_str().unwrap();
            game.apply(actor, game.revision(), pick).unwrap();
            for viewer in SIDES {
                let v = board::view(&game, viewer);
                let i = viewer as usize;
                logs[i].extend(lines(
                    &game,
                    viewer,
                    actor,
                    kind,
                    "private choice".into(),
                    &v,
                    &previous[i],
                ));
                previous[i] = v;
            }
            if previous[1]["phase"] == "access" {
                break;
            }
        }
        let common = [
            "corp draws 5 cards",
            "runner draws 5 cards",
            "corp keeps their hand",
            "runner keeps their hand",
            "Turn 1 · corp",
            "corp draws 1 card",
            "corp gains 1 credit",
            "corp gains 1 credit",
            "corp gains 1 credit",
            "corp discards 1",
            "Turn 1 · runner",
            "Runner runs R&D",
            "Successful run on R&D",
        ];
        assert_eq!(logs[0].pop().unwrap(), "Opponent decision");
        assert_eq!(logs[1].pop().unwrap(), "Access Urtica Cipher");
        for log in logs {
            assert_eq!(log, common);
        }
    }
}
