use super::*;
use crate::native::matches::plan::Request;
use trace7_rules::{Deck, Game};

const FORMAT: &str = "history:reboot-new_normal:";

fn opening(game: &ManualMatch) -> Binding<'static> {
    Binding {
        seed: "mako-group",
        formats: [FORMAT; 2],
        ..binding(game)
    }
}

// RebootEvents:86
#[test]
fn a_reopened_private_supply_accepts_only_the_remaining_distinct_signed_names() {
    let deck = |identity: &str, print: &str| Deck {
        identity: identity.parse().unwrap(),
        copies: vec![print.parse().unwrap(); 12],
        format: FORMAT.into(),
    };
    let game = Game::new(
        "mako-group",
        [
            deck(SYNDICATE, "hedge_fund"),
            deck("reboot_mako_shuusei_black_sheep", "sure_gamble"),
        ],
    )
    .unwrap();
    let mut t = Table::new(ManualMatch::opened(game));
    let first = menu(&t)[0]["id"].clone();
    let action = t.game.menu(Runner)[0].clone();
    t.apply_in(action, opening(&t.game));
    let v = board::view(&t.game, Runner);
    let hosted = &v["runner"]["identity"]["hosted"][0];
    assert_eq!(hosted["id"], first);
    assert_eq!(v["pickProgress"]["picked"], json!([hosted["uid"]]));
    let offered = menu(&t);
    assert!(offered.iter().all(|o| o["id"] != first));
    let selected = &offered[..4];
    let keys: Vec<_> = selected
        .iter()
        .map(|r| r["key"].as_str().unwrap())
        .collect();
    let request = |keys: &[&str]| json!({"key":format!("pick/{}",keys[0]),"pickKeys":keys});
    let m = signed(&t);
    for invalid in [&[keys[0], keys[0], keys[1], keys[2]][..], &keys[..3]] {
        let body = request(invalid);
        let result = Request::parse(Runner, &body)
            .and_then(|r| r.resolve(&m, &t.game, Runner))
            .and_then(|p| p.apply(&mut t.game, Runner));
        assert!(result.is_err());
        assert_eq!(t.game.trusted_game().hosted.len(), 1);
        assert!(t.game.trusted_game().runner.hand.is_empty());
    }
    let body = request(&keys);
    let plan = Request::parse(Runner, &body)
        .unwrap()
        .resolve(&m, &t.game, Runner)
        .unwrap();
    let action = t.game.menu(Runner)[0].clone();
    t.commit(action, opening(&t.game), |game, side, _| {
        plan.apply(game, side).unwrap()
    });
    let frame = t.frames.last().unwrap();
    let v = frame.view("runner");
    let actual = cards(&v["runner"]["identity"]["hosted"])
        .iter()
        .map(|c| c["id"].clone())
        .collect::<Vec<_>>();
    let expected = std::iter::once(first)
        .chain(selected.iter().map(|a| a["id"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
    assert_eq!(t.game.trusted_game().runner.hand.len(), 5);
    for viewer in ["corp", "public"] {
        let v = frame.view(viewer);
        let hidden = cards(&v["runner"]["identity"]["hosted"]);
        assert_eq!(hidden.len(), 5);
        assert!(hidden.iter().all(|row| row.get("id").is_none()));
    }
}

// RebootEvents:119
#[test]
fn a_current_pays_from_the_front_then_records_the_reverse_as_its_own_source() {
    let front = "reboot_on_the_trail";
    let back = "reboot_moment_of_truth";
    let mut p = setup(Runner);
    p["runner"]["hand"] = json!([front]);
    let mut g = Table::position(p).game.trusted_game().clone();
    g.objective = None;
    let mut t = Table::new(ManualMatch::opened(g));
    t.smart();
    t.choose(|a| matches!(a, Action::Play { .. }));
    let uid = t.game.trusted_game().current(Runner).unwrap().uid;
    for turn in 1..=3 {
        if turn > 1 {
            for side in [Runner, Corp] {
                for _ in 0..t.game.trusted_game().player(side).clicks {
                    t.step(Action::Credit);
                }
                t.step(Action::EndTurn);
            }
        }
        let start = t.game.trusted_game().runner.credits;
        t.step(Action::Run("archives".into()));
        until(&mut t, |t| t.game.trusted_game().run.is_none());
        assert_eq!(
            t.game.trusted_game().runner.credits,
            start + if turn == 3 { 3 } else { 0 }
        );
    }
    let handle = t.game.trusted_game().uid(uid);
    for viewer in ["corp", "runner", "omni"] {
        let views = t
            .frames
            .iter()
            .map(|frame| frame.view(viewer))
            .collect::<Vec<_>>();
        let line = views
            .iter()
            .flat_map(|v| cards(&v["logMessages"]))
            .find(|row| row["cause"]["id"] == back)
            .unwrap_or_else(|| panic!("No reverse for {viewer}"));
        assert_eq!(line["cause"]["kind"], "card");
        assert_eq!(line["action"]["id"], front);
        assert!(line["cause"].get("playAt").is_none());
        assert!(line["cause"].get("playEvent").is_none());
        if viewer == "runner" {
            let payout = views
                .iter()
                .flat_map(|v| cards(&v["resources"]))
                .find(|r| r["kind"] == "credits" && r["amount"] == 3)
                .unwrap();
            assert_eq!(payout["sourceId"], front);
            assert_eq!(payout["sourceUid"], handle);
        }
    }
}
