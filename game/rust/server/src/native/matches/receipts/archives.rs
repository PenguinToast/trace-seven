//! Only the frozen, publicly disclosed group can supply titles or handles.
//! It can outlive both the run and a card's presence in Archives.
use super::{Value, json, pile};
use trace7_live::manual::PrintId;
use trace7_live::manual::view::printed_title;

fn cause() -> Value {
    json!({"kind":"rule","rule":"breach-archives"})
}

fn flips(view: &Value) -> impl Iterator<Item = &str> {
    pile(&view["statChanges"])
        .iter()
        .filter(|c| {
            c["stat"] == "faceup" && c["side"] == "corp" && c["cause"]["rule"] == "breach-archives"
        })
        .filter_map(|c| c["uid"].as_str())
}

/// The last visible batch need not be the complete history of this
/// decision. Only copy the ordered transitions both seats received.
pub(in crate::native::matches) fn append_shared(view: &mut Value, corp: &Value, runner: &Value) {
    if flips(corp).eq(flips(runner)) {
        append_flips(view, flips(corp).map(str::to_owned).collect());
    }
}

pub(super) fn append_flips(view: &mut Value, uids: Vec<String>) {
    let changes = uids
        .into_iter()
        .map(|uid| {
            json!({"stat":"faceup","side":"corp","uid":uid,
               "from":0,"to":1,"cause":cause()})
        })
        .collect::<Vec<_>>();
    if !changes.is_empty() {
        let mut changes = changes;
        if let Some(other) = view.get_mut("statChanges").and_then(Value::as_array_mut) {
            changes.append(other);
        }
        view["statChanges"] = Value::Array(changes);
    }
}

/// Compact localized log entry shared with live and recorded boards.
pub(in crate::native::matches) fn entry(cards: &[(PrintId, u64)]) -> Option<Value> {
    let names = match cards {
        [] => return None,
        [(print, _)] => printed_title(*print),
        many => {
            let mut list = json!({"key":"@join","args":{"separator":", "}});
            for (i, (print, _)) in many.iter().enumerate() {
                list["args"][i.to_string()] = printed_title(*print);
            }
            list
        }
    };
    Some(json!({"kind":"run","side":"runner","cause":cause(),
        "message":{"key":"@join","args":{"separator":" · ",
                   "0":{"key":"Archives"},"1":{"key":"Faceup"},"2":names}}}))
}

#[cfg(test)]
mod tests {
    use crate::native::matches::{
        ManualMatch, SIDES, Side, board,
        events::{Events, Slots},
        perspective, playback,
    };
    use serde_json::json;
    use trace7_live::manual::{Action, Binding, Phase};

    #[test]
    fn archives_reveal_after_smart_run_is_public_once_and_replayable() {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"flips", "target":{"kind":"points"}, "side":"runner", "clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                    "discard":[{"id":"hedge_fund","faceup":false}, "hedge_fund",
                               {"id":"hedge_fund","faceup":false},
                               {"id":"salvage","faceup":false}]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":2}
        }))
        .unwrap();
        game.set_priority([false; 2], false, false);
        let mut prior = SIDES.map(|s| board::view(&game, s));
        let pile = &prior[Side::Runner as usize]["corp"]["discard"];
        let expected = [(0, "hedge_fund"), (2, "hedge_fund"), (3, "salvage")].map(|(i, id)| {
            assert!(pile[i]["id"].is_null());
            json!({"id":id,"uid":pile[i]["uid"]})
        });
        let mut revealed = false;
        for _ in 0..32 {
            let state = game.trusted_game();
            let actor = state.side;
            let (action, kind) = match state.phase {
                Phase::Action if revealed => (Action::Credit, "credit"),
                Phase::Action => (Action::Run("archives".into()), "run"),
                _ => (Action::Continue, "continue"),
            };
            let i = game.menu(actor).iter().position(|a| *a == action).unwrap();
            let slots = Slots::capture(&game);
            game.begin_recording();
            game.apply(actor, game.revision(), i).unwrap();
            // Recreate visibility from the authenticated game, with only
            // the unobservable activity of this resolution recorded alongside it.
            let binding = Binding {
                key: &[1; 32],
                id: "archive-reveal",
                seed: "puzzle/flips",
                formats: ["puzzle"; 2],
                step: game.revision() as u32,
            };
            let (_, frame) = binding
                .save_step(&game, game.trusted_game().activity(), None)
                .unwrap();
            let (restored, activity) = binding
                .read_step::<trace7_live::manual::Activity>(&frame)
                .unwrap();
            let mut events = Events::derive(&restored, &activity);
            events.bind_slots(&slots);
            events.offsets(&prior);
            prior = SIDES.map(|s| {
                let mut view = board::view(&restored, s);
                events.project(&restored, s, actor, kind, &mut view);
                view
            });
            if events.journal.iter().any(|row| {
                matches!(
                    row.fact,
                    trace7_live::manual::Occurrence::ArchivesFlipped(_)
                )
            }) {
                assert!(!revealed);
                assert!(restored.trusted_game().run.is_none());
                revealed = true;
                for name in ["runner", "corp", "public", "omni"] {
                    let mut view = perspective::project(&prior, name).unwrap();
                    assert_eq!(view["archivesRevealed"], json!(expected));
                    assert_eq!(
                        view["statChanges"],
                        json!(expected.each_ref().map(
                            |card| json!({"stat":"faceup","side":"corp","uid":card["uid"],
                               "from":0,"to":1,"cause":{"kind":"rule","rule":"breach-archives"}})
                        ))
                    );
                    playback::populate_log(&mut view).unwrap();
                    let lines = view["logMessages"].as_array().unwrap();
                    let line = lines
                        .iter()
                        .find(|l| l["cause"]["rule"] == "breach-archives")
                        .unwrap();
                    assert_eq!(
                        line["raw"],
                        "Archives · Faceup · Hedge Fund, Hedge Fund, Salvage"
                    );
                    let cards = &line["message"]["args"]["2"]["args"];
                    assert_eq!(cards["0"], json!({"key":"@card","args":{"0":"Hedge Fund"}}));
                    assert_eq!(cards["1"], cards["0"]);
                    assert_eq!(
                        cards["2"],
                        json!({"key":"@card","args":{"0":"Salvage","id":"salvage"}})
                    );
                    let mut compact = playback::compact(view.clone()).unwrap();
                    playback::messages::expand(&mut compact).unwrap();
                    for key in ["archivesRevealed", "statChanges", "logMessages"] {
                        assert_eq!(compact[key], view[key]);
                    }
                }
            } else if revealed {
                assert_eq!(prior[0]["archivesRevealed"], json!(expected));
                assert_eq!(prior[0]["statChanges"], json!([]));
                if kind == "credit" {
                    return;
                }
            }
        }
        panic!("did not reach the next action after the breach");
    }
}
