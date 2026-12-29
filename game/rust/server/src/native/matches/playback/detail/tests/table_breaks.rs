//! The command quote and restored row selection consumed by replayBreak.
use super::*;
use trace7_live::manual::view;

fn play(game: &ManualMatch, c: Choice, card: &str) -> Value {
    let quoted = record(game, &c).movement("runner");
    assert_eq!(quoted["kind"], "break", "{card}: {quoted}");
    assert_eq!(quoted["breaker"]["id"], card);
    let mut live = restore(game);
    assert_eq!(quoted, record(&live, &c).movement("runner"));
    c.apply(&mut live, Runner).unwrap();
    restore(&live);
    wire::capture("break", "runner", &quoted);
    quoted
}

#[test]
fn an_earlier_archives_run_changes_the_quoted_marjanah_price_even_after_seek() {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":15},
        "servers":[{"id":"hq","ice":["palisade"]}],"rig":["marjanah"]
    }))
    .unwrap();
    for server in ["archives", "hq"] {
        let idx = proceed_to(&mut game, &Action::Run(server.into()));
        game.apply(Runner, game.revision(), idx).unwrap();
    }
    for _ in 0..32 {
        let g = game.trusted_game();
        let offers = game.menu(g.side);
        if offers.iter().any(full) {
            break;
        }
        let idx = offers
            .iter()
            .position(|a| *a == Action::Continue)
            .expect("continue to HQ ice");
        game.apply(g.side, game.revision(), idx).unwrap();
    }
    let c = choice(&game, None, full);
    let quote = play(&game, c, "marjanah");
    assert_eq!(quote["credits"], 2);
    assert_eq!(quote["subroutines"], json!([0]));
}

#[test]
fn every_selected_row_and_secondary_fee_survives_resumption() {
    for (card, ice, tool, rows, pumps) in [
        (
            "matryoshka",
            "whitespace",
            json!({"id":"matryoshka","hosted":["matryoshka"]}),
            vec![0, 1],
            0,
        ),
        (
            "hantu",
            "karuna",
            json!({"id":"hantu","counters":{"virus":3}}),
            vec![1],
            0,
        ),
        (
            "revolver",
            "karuna",
            json!({"id":"revolver","counters":{"power":3}}),
            vec![0, 1],
            0,
        ),
        (
            "lobisomem",
            "pharos",
            json!({"id":"lobisomem","counters":{"power":3}}),
            vec![1, 2],
            2,
        ),
        ("boomerang", "pharos", json!("boomerang"), vec![1, 2], 0),
    ] {
        let mut game = encounter(ice, json!([tool]), 20);
        for _ in 0..pumps {
            let p = choice(&game, None, pump);
            p.apply(&mut game, Runner).unwrap();
        }
        let g = game.trusted_game();
        let c = choice(&game, Some(&rows), |a| {
            let offer = view::action(g, a);
            let q = &offer["breakQuote"];
            q.is_object() && q.get("exact").is_none_or(|n| *n == rows.len())
        });
        let quote = play(&game, c, card);
        assert_eq!(quote["subroutines"], json!(rows), "{card}");
        match card {
            "hantu" => {
                assert_eq!(quote["counterBoost"], json!({"type":"virus","count":1}));
                assert_eq!(quote["credits"], 1);
            }
            "revolver" => {
                assert_eq!(quote["breakCounter"], json!({"type":"power","count":2}));
                assert_eq!(quote["credits"], 2);
            }
            "lobisomem" => {
                assert_eq!(quote["credits"], 2);
                assert_eq!(quote["breakCounter"], json!({"type":"power","count":1}));
            }
            "matryoshka" => {
                assert_eq!(quote["credits"], 2);
                assert_eq!(quote["cardPayment"], json!({"kind":"flipHostedCopy"}));
            }
            "boomerang" => {
                assert_eq!(quote["credits"], 0);
                assert_eq!(quote["cardPayment"], json!({"kind":"trashSelf"}));
                let message = record(
                    &game,
                    &choice(&game, Some(&rows), |a| g.action_terms(a).breaks.is_some()),
                )
                .message();
                let caption = super::super::super::messages::english(&message).unwrap();
                assert!(caption.ends_with(" · Trash"), "{caption}");
                assert!(!caption.contains("0₡"));
            }
            _ => unreachable!(),
        }
    }
}
