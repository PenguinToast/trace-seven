//! Resolve a stable printed choice against the acting player's pre-move
//! board. The projected button text and signed key are deliberately absent.
use super::{Faces, Reference};
use serde::Serialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use trace7_live::manual::{Action, Game, view};
#[derive(Clone, Serialize)]
pub(in super::super) struct Choice {
    source: Reference,
    mode: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    instruction: Option<Value>,
}

impl Choice {
    pub(super) fn capture<'a>(
        g: &Game,
        action: &Action,
        board: impl FnOnce() -> Cow<'a, Value>,
    ) -> Option<Self> {
        let (mode, label) = g.printed_choice(action)?;
        let board = board();
        let focus = board.get("focus")?;
        let source = Reference::at(&Faces::new(&board), &board, &focus["uid"], &focus["id"])?;
        let instruction = match &source {
            Reference::Card(card) => Some(view::printed_instruction(label, card.id)),
            Reference::Position { .. } | Reference::Hidden { .. } => None,
        };
        Some(Self {
            source,
            mode,
            instruction,
        })
    }

    pub(super) fn message(&self) -> Value {
        match (&self.source, &self.instruction) {
            (Reference::Card(card), Some(instruction)) => {
                json!({"key":"@join","args":{"0":view::printed_title(card.id),"1":instruction,"separator":" · "}})
            }
            _ => json!({"key":"Decision"}),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Detail, messages::english, reply, tests::recording};
    use super::*;
    use trace7_live::manual::{
        ManualMatch,
        Side::{self, Corp, Runner},
    };
    use trace7_rules::{cards::orders::modes::ModeId, corp_extra::orders::Choice as Order};

    fn prompt(side: Side, operation: &str, tags: u16) -> ManualMatch {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"choice", "side":side, "clicks":3,
            "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle", "credits":9,
                    "hand":[operation],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":tags,
                      "hand":["sure_gamble"],"deck":["creative_commission"]},
            "rig":["fermenter","progenitor"],
            "servers":[{"id":"remote2","root":["nightmare_archive"]}]
        }))
        .unwrap();
        for _ in 0..25 {
            let g = game.trusted_game();
            let actor = g.side;
            let menu = game.menu(actor);
            if actor == side
                && menu.iter().any(|a| {
                    Choice::capture(g, a, || Cow::Owned(view::recorded(g, g.side))).is_some()
                })
            {
                return game;
            }
            let index = menu
                .iter()
                .position(|a| {
                    matches!(a,Action::Run(server) if server=="remote2")
                        || side == Corp && matches!(a, Action::Play { .. })
                })
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("missing choice after {menu:?}, {:?}", g.prompt));
            game.apply(actor, game.revision(), index).unwrap();
        }
        panic!("missing choice")
    }

    fn replay(actor: Side, detail: &Detail, expected: &str) -> Value {
        let movement = detail.movement(actor.name());
        assert_eq!(movement["kind"], "choice");
        assert_eq!(english(&detail.message()).unwrap(), expected);
        for viewer in [Runner, Corp] {
            let (brief, mut steps) = recording(viewer.name());
            steps[1].kind = detail.kind().into();
            steps[1].by = Some(actor);
            steps[1].detail = Some(Box::new(detail.clone()));
            steps[1].view.test_mut()["decision"] = actor.name().into();
            let tape = reply(
                "replay",
                &json!({"formatVersion":3,"perspective":viewer.name()}),
                &brief,
                steps,
            )
            .unwrap();
            let row = &tape["steps"][1]["move"];
            if actor == viewer {
                assert_eq!(*row, movement)
            } else {
                assert_eq!(*row, json!({"kind":"private","actor":actor.name()}))
            }
        }
        movement
    }

    /// tests/server/frozenPositions.test.ts:109. A privately accessed print
    /// must not make the original facedown copy trackable in the replay.
    #[test]
    fn private_access_tracks_neither_the_root_nor_its_concealed_handle() {
        let game = prompt(Runner, "business_as_usual", 0);
        let g = game.trusted_game();
        for (answer, mode, title) in [
            (
                true,
                "score",
                "Nightmare Archive · Add to score area · −1 point",
            ),
            (false, "damage", "Nightmare Archive · Suffer 1 core damage"),
        ] {
            let action = Action::Answer(answer);
            assert!(game.menu(Runner).contains(&action));
            let mut board = view::view(g, Runner, game.menu(Runner));
            let choice = board["actions"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|a| a["mode"] == mode)
                .unwrap();
            choice["label"] = "An obsolete translation".into();
            choice.as_object_mut().unwrap().remove("labelMessage");
            let detail =
                Detail::Choice(Choice::capture(g, &action, || Cow::Borrowed(&board)).unwrap());
            let movement = replay(Runner, &detail, title);
            assert_eq!(movement["mode"], mode);
            assert_eq!(movement["source"], json!({"id":"nightmare_archive"}));
            assert_eq!(board["focus"]["facedown"], true);
            board["focus"].as_object_mut().unwrap().remove("id");
            let hidden =
                Detail::Choice(Choice::capture(g, &action, || Cow::Borrowed(&board)).unwrap())
                    .movement("runner");
            assert_eq!(hidden["kind"], "choice");
            assert!(hidden.get("instruction").is_none());
            assert_eq!(
                hidden["source"],
                json!({"server":"remote2","zone":"root","position":1})
            );
        }
    }

    /// tests/server/frozenPositions.test.ts:109. Check actual target
    /// availability before effects run, including installed hosted cards.
    #[test]
    fn choices_use_installed_virus_counters_even_if_the_projection_changes() {
        let game = prompt(Corp, "business_as_usual", 0);
        let g = game.trusted_game();
        let action = Action::CorpChoice(Order::Mode(ModeId::RemoveVirus));
        assert!(game.menu(Corp).contains(&action));
        let detail = Detail::Choice(
            Choice::capture(g, &action, || Cow::Owned(view::recorded(g, g.side))).unwrap(),
        );
        let movement = replay(
            Corp,
            &detail,
            "Business As Usual · Remove virus counters (none on the board)",
        );
        assert_eq!(movement["mode"], "remove-virus-none");
        // A change to an unrelated rendering must never change the mode.
        let mut board = view::recorded(g, Corp);
        board["rig"][0]["counters"]["virus"] = 1.into();
        let unchanged = Choice::capture(g, &action, || Cow::Borrowed(&board)).unwrap();
        assert_eq!(unchanged.mode, "remove-virus-none");
        let mut installed_game = g.clone();
        installed_game.rig[0].virus = 1;
        installed_game.rig[0].host = Some(installed_game.rig[1].uid);
        let mut held = installed_game.clone();
        held.hosted.push(held.rig.remove(0));
        let p =
            Choice::capture(&held, &action, || Cow::Owned(view::recorded(&held, Corp))).unwrap();
        assert_eq!(p.mode, "remove-virus-none");
        let installed = Detail::Choice(
            Choice::capture(&installed_game, &action, || {
                Cow::Owned(view::recorded(&installed_game, Corp))
            })
            .unwrap(),
        );
        assert_eq!(
            replay(
                Corp,
                &installed,
                "Business As Usual · Remove all virus counters from 1 card"
            )["mode"],
            "remove-virus"
        );
    }

    #[test]
    fn a_capped_damage_mode_keeps_its_identity_and_the_original_damage() {
        for (tags, damage) in [(0, 0), (2, 2), (5, 3)] {
            let game = prompt(Corp, "mindscaping", tags);
            let g = game.trusted_game();
            let action = Action::Answer(false);
            assert!(game.menu(Corp).contains(&action));
            let mut board = view::view(g, Corp, game.menu(Corp));
            let mode = "deal-net-damage-per-tag-up-to-3";
            let rows = board["actions"].as_array_mut().unwrap();
            rows.reverse();
            let row = rows.iter_mut().find(|a| a["mode"] == mode).unwrap();
            let expected = json!({"key":"Deal {0} net damage","args":{"0":damage}});
            assert_eq!(row["labelMessage"], expected);
            row["labelMessage"] = json!({"key":"Decline"});
            let detail =
                Detail::Choice(Choice::capture(g, &action, || Cow::Borrowed(&board)).unwrap());
            let movement = replay(
                Corp,
                &detail,
                &format!("Mindscaping · Deal {damage} net damage"),
            );
            assert_eq!(movement["mode"], mode);
            assert_eq!(movement["instruction"], expected);
            assert!(movement.get("answer").is_none());
        }
    }

    #[test]
    fn a_tag_mode_uses_the_printed_verb_and_hides_the_opposing_decision() {
        for (card, label) in [
            ("bigger_picture", "Give 1 tag"),
            ("seraph", "Take 1 tag"),
            ("piranhas", "Remove 1 tag"),
            ("valentao", "Remove 1 tag"),
        ] {
            let operation = card == "bigger_picture";
            let side = if operation { Corp } else { Runner };
            let mut game = ManualMatch::from_puzzle(&json!({
                "id":"tagMode", "side":side, "clicks":3, "target":{"kind":"points"},
                "corp":{"identity":"the_syndicate_profit_over_principle", "credits":20,
                    "hand":["bigger_picture"],"deck":["hedge_fund"]},
                "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,
                    "hand":["sure_gamble","dirty_laundry"],"deck":["creative_commission"]},
                "servers":[{"id":"rd","ice":[{"id":if operation{"ice_wall"}else{card},"rezzed":card=="seraph"}]}]
            }))
            .unwrap();
            let choice = (0..25).find_map(|_| {
                let g = game.trusted_game();
                let actor = g.side;
                let menu = game.menu(actor);
                if let Some(a) = menu
                    .iter()
                    .find(|a| g.printed_choice(a).is_some_and(|(id, _)| id == "tag"))
                {
                    let shown = view::action(g, a);
                    assert_eq!(shown["labelMessage"]["key"], label, "{card}: {shown}");
                    let choice = Choice::capture(g, a, || Cow::Owned(view::recorded(g, actor)))
                        .unwrap_or_else(|| panic!("{card} missing replay source"));
                    return Some((actor, choice));
                }
                let index = menu
                    .iter()
                    .position(|a| {
                        matches!(a,Action::Run(s) if s=="rd")
                            || operation && matches!(a, Action::Play { .. })
                            || matches!(a, Action::Rez { .. })
                    })
                    .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                    .unwrap_or_else(|| {
                        panic!("{card}: missing tag choice after {menu:?} / {:?}", g.prompt)
                    });
                game.apply(actor, game.revision(), index).unwrap();
                None
            });
            let (actor, choice) = choice.expect("missing tag prompt");
            assert_eq!(actor, if card == "seraph" { Runner } else { Corp });
            let title = &trace7_live::manual::id(card).unwrap().card().title;
            let movement = replay(
                actor,
                &Detail::Choice(choice),
                &format!("{title} · {label}"),
            );
            assert_eq!(movement["mode"], "tag");
        }
    }
}
