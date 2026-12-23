//! Log the public consequences of a decision, including automatic priority
//! passes. Only seat-projected cards and explicit public reveal events can
//! supply names. A private search offer never identifies the selected copy.
use super::events::{Access, Events, Run};
use super::{ManualMatch, Side, language};
use serde_json::Value;
use trace7_live::manual::Phase;

fn draw(side: &str, n: u64) -> String {
    let noun = if n == 1 { "card" } else { "cards" };
    format!("{side} draws {n} {noun}")
}

fn hand(view: &Value, player: &str) -> usize {
    view[player]["hand"].as_array().map_or(0, Vec::len)
}

pub(super) fn lines(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    caption: String,
    view: &Value,
    before: &Events,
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
    let site = || run["server"].as_str().map(language::server_label);
    let new_turn = state.turn > 0 && before.turn;
    let discarded = before.discarded;
    match kind {
        "credit" => log.push(format!("{player} gains 1 credit")),
        "draw" => {
            if before.drawn[actor as usize] > 0 {
                log.push(draw(player, before.drawn[actor as usize]));
            }
        }
        "keep" => log.push(format!("{player} keeps their hand")),
        "mulligan" => {
            log.push(format!("{player} takes a mulligan"));
            log.push(draw(player, before.mulligan));
        }
        "run" if let Some(s) = site() => log.push(format!("Runner runs {s}")),
        // A multi-card discard happens atomically. Never use the actor's
        // choice caption for a facedown card, even on the last selection.
        "select" | "end-turn" if discarded > 0 && (new_turn || view["phase"] == "end-window") => {
            log.push(format!("{player} discards {discarded}"))
        }
        "select" if state.phase == Phase::Discard => (),
        "select" if !state.revealed.is_empty() => (),
        "continue" | "pass" | "end-turn" => (),
        "choice" if before.movement.is_some() => (),
        "choice" if before.finished_access => (),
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
        for (pile, print) in &state.runner_look {
            log.push(if viewer == Side::Runner {
                let zone = if *pile == Side::Corp { "R&D" } else { "stack" };
                format!("Top of {zone} · {}", print.card().title)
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
    log.extend(before.counters.iter().filter_map(|c| c.line(view)));
    if let Some(movement) = &before.movement
        && let Some(line) = movement.caption(view)
    {
        log.push(line);
    }
    if before.mandatory_draw {
        log.push(draw("corp", 1));
    }
    if before.run == Some(Run::Succeeded)
        && let Some(s) = site()
    {
        log.push(format!("Successful run on {s}"));
    }
    if before.archives_flipped
        && let Some(line) = super::receipts::archives::caption(view)
    {
        log.push(line);
    }
    if let Some(access) = &before.disclosed {
        // Keep rows aligned for spectator intersection and both-seat playback.
        log.push(match (access, viewer) {
            (Access::Runner(print), Side::Runner) => format!("Access {}", print.card().title),
            _ => "Opponent decision".into(),
        });
    }
    if let Some(Run::Ended { successful }) = before.run {
        log.push(
            if successful {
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
    use super::super::{SIDES, board, fixed_game, perspective};
    use super::*;
    use trace7_live::manual::Binding;

    #[test]
    fn opening_to_rd_access_masks_discard_and_card_across_priority_passes() {
        let mut game = fixed_game("private-archives", "starter");
        let mut previous = SIDES.map(|viewer| board::view(&game, viewer));
        let mut logs = SIDES.map(|_| Vec::new());
        let opening = Events::capture(&game, Side::Corp, "opening", None, &previous);
        for viewer in SIDES {
            let i = viewer as usize;
            opening.project(
                &game,
                viewer,
                Side::Corp,
                "opening",
                String::new(),
                &mut previous[i],
            );
            logs[i].extend_from_slice(previous[i]["log"].as_array().unwrap());
        }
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
            game.begin_recording();
            game.apply(actor, game.revision(), pick).unwrap();
            // Recreate visibility from the authenticated game, with only
            // the unobservable activity of this resolution recorded alongside it.
            let binding = Binding {
                key: &[1; 32],
                id: "rd",
                seed: "private-archives",
                formats: ["starter"; 2],
                step: game.revision() as u32,
            };
            let (_, frame) = binding
                .save_step(&game, game.trusted_game().activity(), None)
                .unwrap();
            let (restored, activity) = binding
                .read_step::<trace7_live::manual::Activity>(&frame)
                .unwrap();
            let boards = SIDES.map(|seat| board::view(&restored, seat));
            let events =
                Events::derive(&restored, actor, kind, Some(&previous), &boards, &activity);
            let mut next = SIDES.map(|viewer| board::view(&restored, viewer));
            for viewer in SIDES {
                let i = viewer as usize;
                events.project(
                    &restored,
                    viewer,
                    actor,
                    kind,
                    "private choice".into(),
                    &mut next[i],
                );
                logs[i].extend_from_slice(next[i]["log"].as_array().unwrap());
                assert_eq!(next[i]["logCount"], logs[i].len());
                let count = previous[i]["eventCount"].as_u64().unwrap()
                    + next[i]["events"].as_array().unwrap().len() as u64;
                assert_eq!(next[i]["eventCount"], count);
                if kind == "credit" {
                    assert_eq!(next[i]["resources"][0]["owner"], next[i]["logCount"]);
                    assert_eq!(next[i]["receipts"], true);
                }
            }
            previous = next;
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
        let public = perspective::project(&previous, "public").unwrap();
        let full = perspective::project(&previous, "omni").unwrap();
        assert_eq!(
            public["log"].as_array().unwrap().last().unwrap(),
            "Decision"
        );
        assert_eq!(
            full["log"].as_array().unwrap().last().unwrap(),
            "Access Urtica Cipher"
        );
        for log in logs {
            assert_eq!(log, common);
        }
    }
}
