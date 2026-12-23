//! Resolve a stable printed choice against the acting player's pre-move
//! board. The projected button text and signed key are deliberately absent.
use super::{CardRef, Faces};
use serde::Serialize;
use serde_json::{Value, json};
use std::borrow::Cow;
use trace7_live::manual::{Action, Game, view};
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Source {
    Card(CardRef),
    Position {
        server: String,
        zone: &'static str,
        position: usize,
    },
}

impl Source {
    fn focus(board: &Value) -> Option<Self> {
        let focus = board.get("focus")?;
        if let Some(card) = Faces::new(board).reference(&focus["uid"], &focus["id"]) {
            return Some(Self::Card(card));
        }
        let uid = focus["uid"].as_str()?;
        for site in board["servers"].as_array()? {
            for zone in ["root", "ice"] {
                if let Some(i) = site[zone]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .position(|p| p["uid"] == uid)
                {
                    return Some(Self::Position {
                        server: site["id"].as_str()?.to_owned(),
                        zone,
                        position: i + 1,
                    });
                }
            }
        }
        None
    }
}

#[derive(Clone, Serialize)]
pub(in super::super) struct Choice {
    source: Source,
    mode: &'static str,
    #[serde(skip)]
    label: &'static str,
}

impl Choice {
    pub(super) fn capture<'a>(
        g: &Game,
        action: &Action,
        board: impl FnOnce() -> Cow<'a, Value>,
    ) -> Option<Self> {
        let (mode, label) = g.printed_choice(action)?;
        Some(Self {
            source: Source::focus(&board())?,
            mode,
            label,
        })
    }

    pub(super) fn message(&self) -> Value {
        match &self.source {
            Source::Card(card) => {
                json!({"key":"@join","args":{"0":view::printed_title(card.id),"1":{"key":self.label},"separator":" · "}})
            }
            Source::Position { .. } => json!({"key":"Decision"}),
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

    fn prompt(side: Side) -> ManualMatch {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"choice", "side":side, "clicks":3,
            "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle", "credits":9,
                    "hand":["business_as_usual"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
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
            steps[1].view["decision"] = actor.name().into();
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
        let game = prompt(Runner);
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
        let game = prompt(Corp);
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
}
