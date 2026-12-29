mod selections;
mod table_breaks;
use super::*;
use crate::native::matches::selective::{encounter, restore};
use crate::native::{
    KEY,
    matches::{
        Match,
        board::SignedMenu,
        plan::{Choice, Plan},
        test_seats, wire,
    },
};
use trace7_live::manual::Side::Runner;

fn choice(game: &ManualMatch, rows: Option<&[usize]>, accept: impl Fn(&Action) -> bool) -> Choice {
    let index = game
        .menu(Runner)
        .iter()
        .position(accept)
        .unwrap_or_else(|| panic!("unavailable action among {:?}", game.menu(Runner)));
    let g = game.trusted_game();
    let plan = if let Some(rows) = rows {
        let r = g.run.as_ref().unwrap();
        Plan::Break {
            ice: g.uid(r.ice.unwrap()),
            subs: rows
                .iter()
                .map(|&i| g.row_handle(r.row_id(i).unwrap()))
                .collect(),
        }
    } else {
        Plan::Single
    };
    Choice::planned(game, Runner, index, plan).unwrap()
}

fn record(game: &ManualMatch, c: &Choice) -> Detail {
    let selected = c.selected(&game.menu(Runner)[c.index]).unwrap();
    Detail::capture(game, &selected, || unreachable!()).unwrap()
}

fn pump(action: &Action) -> bool {
    matches!(action, Action::Encounter(RunChoice::Pump { .. }))
}
fn full(action: &Action) -> bool {
    matches!(action, Action::Encounter(RunChoice::FullBreak { .. }))
}

#[test]
fn selected_rows_preserve_one_boost_quote_and_counter_batches() {
    let game = encounter(
        "pharos",
        json!([{"id":"propeller","counters":{"power":4}}]),
        2,
    );
    let boost = record(&game, &choice(&game, None, pump)).movement("runner");
    assert_eq!(boost["kind"], "counter-pump");
    assert_eq!(boost["counter"], "power");
    assert_eq!(boost["strengthGain"], 2);
    wire::capture("boost", "runner", &boost);
    let c = choice(&game, Some(&[1, 2]), pump);
    let play = record(&game, &c);
    let movement = play.movement("runner");
    assert_eq!(movement["kind"], "break");
    assert_eq!(movement["actor"], "runner");
    assert_eq!(movement["breaker"]["id"], "propeller");
    assert_eq!(movement["ice"]["id"], "pharos");
    assert_eq!(movement["subroutines"], json!([1, 2]));
    assert_eq!(movement["counterBoost"], json!({"type":"power","count":3}));
    assert_eq!(movement["credits"], 2);
    assert_eq!(
        super::super::messages::english(&play.message()).unwrap(),
        "Propeller · Pharos · Break #2, #3 · 2₡ · 3 power counters"
    );
    let mut game = restore(&game);
    assert_eq!(record(&game, &c).movement("runner"), movement);
    c.apply(&mut game, Runner).unwrap();
    for (subs, amount, caption) in [
        (
            vec![0, 2],
            2,
            "Endurance · Pharos · Break #1, #3 · 2 power counters",
        ),
        (
            vec![0, 1, 2],
            4,
            "Endurance · Pharos · Break #1, #2, #3 · 4 power counters",
        ),
    ] {
        let game = encounter(
            "pharos",
            json!([{"id":"endurance","counters":{"power":4}}]),
            0,
        );
        let c = choice(&game, Some(&subs), |a| matches!(a, Action::Ability { .. }));
        let play = record(&game, &c);
        assert_eq!(play.movement("runner")["breakCounter"]["count"], amount);
        assert_eq!(
            super::super::messages::english(&play.message()).unwrap(),
            caption
        );
    }
}

#[test]
fn counter_boost_before_a_full_break_changes_only_the_remaining_quote() {
    for manual in [false, true] {
        let mut game = encounter("karuna", json!([{"id":"hantu","counters":{"virus":2}}]), 10);
        if manual {
            let activate = choice(&game, None, pump);
            activate.apply(&mut game, Runner).unwrap();
        }
        let selected = choice(&game, Some(&[0, 1]), |a| {
            if manual {
                matches!(a, Action::Encounter(RunChoice::Break { .. }))
            } else {
                pump(a)
            }
        });
        let paid = record(&game, &selected).movement("runner");
        assert_eq!(
            paid,
            record(&game, &choice(&game, None, full)).movement("runner")
        );
        assert_eq!(paid["credits"], 2);
        assert_eq!(paid.get("counterBoost").is_none(), manual);
    }
}

#[test]
fn an_extra_break_has_its_own_price_and_rejects_a_preceding_offer_after_restore() {
    KEY.get_or_init(|| [42; 32]);
    let m: Match = serde_json::from_value(json!({
        "id":"quoted","title":"Test","seed":"puzzle/quoted","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap();
    let mut game = encounter(
        "endless_eula",
        json!(["corroder", "e3_feedback_implants"]),
        20,
    );
    let first = choice(&game, Some(&[0, 1]), |a| {
        matches!(a, Action::Encounter(RunChoice::Break { .. }))
    });
    first.apply(&mut game, Runner).unwrap();
    let yes = |a: &Action| *a == Action::Answer(true);
    let offer = choice(&game, Some(&[4]), yes);
    let key = SignedMenu::new(&m, &game, Runner).key(offer.index);
    let detail = record(&game, &offer);
    let caption = super::super::messages::english(&detail.message()).unwrap();
    assert!(
        caption.to_lowercase().contains("e3 feedback implants")
            && caption.contains("#5")
            && caption.ends_with("1₡"),
        "{caption}"
    );
    for bundled in [true, false] {
        let mut g = restore(&game);
        assert_eq!(
            SignedMenu::new(&m, &g, Runner).authorize(&key).unwrap(),
            offer.index
        );
        let take = choice(&g, bundled.then_some(&[4][..]), yes);
        take.apply(&mut g, Runner).unwrap();
        if !bundled {
            let row = choice(&g, None, |a| *a == Action::Encounter(RunChoice::Sub(4)));
            row.apply(&mut g, Runner).unwrap();
        }
        let g = restore(&g);
        assert!(g.menu(Runner).iter().any(yes));
        assert!(SignedMenu::new(&m, &g, Runner).authorize(&key).is_err());
    }
}

#[test]
fn a_credit_boost_and_power_counters_have_the_same_quote_on_both_paths() {
    let game = encounter(
        "karuna",
        json!([{"id":"revolver","counters":{"power":2}}]),
        2,
    );
    let chosen = choice(&game, Some(&[0, 1]), pump);
    let quoted = record(&game, &chosen).movement("runner");
    assert_eq!(quoted["credits"], 2);
    assert_eq!(quoted["breakCounter"], json!({"type":"power","count":2}));
    assert_eq!(
        quoted,
        record(&game, &choice(&game, None, full)).movement("runner")
    );
}

#[test]
fn only_the_acting_seat_can_export_queued_rows_from_this_decision() {
    let game = encounter(
        "pharos",
        json!([{"id":"propeller","counters":{"power":4}}]),
        2,
    );
    let c = choice(&game, Some(&[0, 2]), pump);
    for side in ["corp", "runner"] {
        let (brief, mut steps) = super::super::tests::recording(side);
        steps[1].kind = "ability".into();
        steps[1].detail = Some(Box::new(record(&game, &c)));
        let tape = super::super::reply(
            "replay",
            &json!({"formatVersion":3,"perspective":side}),
            &brief,
            steps,
        )
        .unwrap();
        let movement = &tape["steps"][1]["move"];
        if side == "runner" {
            assert_eq!(movement["subroutines"], json!([0, 2]));
            assert_eq!(movement["kind"], "break");
        } else {
            assert_eq!(movement, &json!({"actor":"runner","kind":"private"}));
            assert!(!tape.to_string().contains("propeller"));
        }
    }
}

#[test]
fn replacing_identical_ice_records_only_the_selected_copy_for_the_actor() {
    use crate::native::matches::board;
    use trace7_live::manual::Side::Corp;
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":3,
            "hand":["archer"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":false},{"id":"ice_wall","rezzed":false}],"root":[]}]
    }))
    .unwrap();
    let install = |a: &Action| matches!(a, Action::Install { server: Some(s), .. } if s == "hq");
    for _ in 0..4 {
        let seat = game.trusted_game().side;
        let menu = game.menu(seat);
        if menu.iter().any(install) {
            break;
        }
        let pass = menu.iter().position(|a| *a == Action::Continue).unwrap();
        game.apply(seat, game.revision(), pass).unwrap();
    }
    let g = game.trusted_game();
    for (index, ice) in g.server("hq").unwrap().ice.iter().enumerate() {
        let number = index + 1;
        let handle = g.handle(ice);
        let quote = |game: &ManualMatch| {
            let menu = game.menu(Corp);
            let index = menu.iter().position(install).unwrap();
            let choice =
                Choice::planned(game, Corp, index, Plan::Install(vec![handle.clone()])).unwrap();
            let selected = choice.selected(&menu[index]).unwrap();
            let detail = Detail::capture(game, &selected, || unreachable!()).unwrap();
            (choice, detail)
        };
        let (_, expected) = quote(&game);
        let mut resumed = restore(&game);
        assert_eq!(resumed.trusted_game().handle(ice), handle);
        let (choice, detail) = quote(&resumed);
        assert_eq!(detail.movement("corp"), expected.movement("corp"));
        let caption = super::super::messages::english(&detail.message()).unwrap();
        assert_eq!(
            caption,
            format!("Install Archer · HQ · Trash #{number} Ice Wall · 1₡")
        );
        choice.apply(&mut resumed, Corp).unwrap();
        let after = resumed.trusted_game();
        assert_eq!(after.corp.credits, 2);
        assert_eq!(after.corp.discard[0].uid, ice.uid);
        for seat in [Corp, Runner] {
            let side = seat.name();
            let (brief, mut steps) = super::super::tests::recording(side);
            steps[1].by = Some(Corp);
            steps[1].kind = "install".into();
            steps[1].detail = Some(Box::new(detail.clone()));
            let tape = super::super::reply(
                "replay",
                &json!({"formatVersion":3,"perspective":side}),
                &brief,
                steps,
            )
            .unwrap();
            let movement = &tape["steps"][1]["move"];
            if seat == Corp {
                assert_eq!(
                    movement["removed"],
                    json!([{"uid":handle, "id":"ice_wall"}])
                );
                assert_eq!(movement["credits"], 1);
            } else {
                assert_eq!(movement, &json!({"kind":"private","actor":"corp"}));
            }
            let board = |state| {
                let mut view = board::view(state, seat);
                view["actions"] = json!([]);
                wire::live(&mut view).unwrap();
                view
            };
            wire::capture(
                "replacement",
                side,
                &json!({
                    "before":board(&game),"after":board(&resumed),"move":movement,"number":number
                }),
            );
        }
    }
}

#[test]
fn clearing_the_outer_tax_keeps_review_replay_and_both_payments_in_agreement() {
    use trace7_live::manual::{Side::Corp, view};
    for all in [false, true] {
        let credits = if all { 0 } else { 2 };
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"quoted", "side":"corp", "clicks":3, "target":{"kind":"points"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":credits,
                "hand":["archer"],"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "rig":["network_exchange"],
            "servers":[{"id":"rd","ice":["ice_wall","palisade"],"root":[]}]
        }))
        .unwrap();
        let installs =
            |a: &Action| matches!(a,Action::Install { server: Some(dest),.. } if dest == "rd");
        for _ in 0..4 {
            let side = game.trusted_game().side;
            if game.menu(side).iter().any(installs) {
                break;
            }
            let pass = game
                .menu(side)
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap();
            game.apply(side, game.revision(), pass).unwrap();
        }
        let g = game.trusted_game();
        let a = game.menu(Corp).iter().find(|a| installs(a)).unwrap();
        let review = &view::action(g, a)["serverInstall"];
        assert_eq!(review["cost"], 3);
        assert_eq!(review["emptyCost"], 0);
        assert_eq!(review["minimum"], if all { 2 } else { 1 });
        let site = g.server("rd").unwrap();
        let inside = site.ice[0].uid;
        let outside = site.ice[1].uid;
        let mut ids = vec![g.uid(outside)];
        if all {
            ids.push(g.uid(inside))
        }
        let quote = |m: &ManualMatch| {
            let index = m.menu(Corp).iter().position(installs).unwrap();
            let choice = Choice::planned(m, Corp, index, Plan::Install(ids.clone())).unwrap();
            let selected = choice.selected(&m.menu(Corp)[index]).unwrap();
            let detail = Detail::capture(m, &selected, || unreachable!()).unwrap();
            let message = super::super::messages::english(&detail.message()).unwrap();
            assert!(message.contains("R&D") && message.contains("Palisade"));
            (choice, detail.movement("corp"))
        };
        let (live, play) = quote(&game);
        assert_eq!(play["kind"], "install");
        assert_eq!(play["credits"], credits);
        assert_eq!(play["server"], "rd");
        assert_eq!(play["card"]["id"], "archer");
        assert_eq!(play["removed"][0]["id"], "palisade");
        let mut resumed = restore(&game);
        let (restored, replay) = quote(&resumed);
        assert_eq!(play, replay);
        live.apply(&mut game, Corp).unwrap();
        restored.apply(&mut resumed, Corp).unwrap();
        for m in [&game, &resumed] {
            let g = m.trusted_game();
            assert_eq!(g.corp.credits, 0);
            assert_eq!(g.corp.discard.iter().any(|p| p.uid == inside), all);
            assert!(g.corp.discard.iter().any(|p| p.uid == outside));
            let ice = g
                .server("rd")
                .unwrap()
                .ice
                .iter()
                .map(|p| p.id.name())
                .collect::<Vec<_>>();
            assert_eq!(
                ice,
                if all {
                    vec!["archer"]
                } else {
                    vec!["ice_wall", "archer"]
                }
            );
        }
    }
}

/// An accessed title is disclosed to the Runner, never the private copy's
/// stable HQ slot. A contribution from the Runner's own rig is linkable.
fn runner_with_private_hq() -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"audience","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["offworld_office"],"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","hand":["sure_gamble"],
                  "credits":7,"deck":["creative_commission"]},
        "rig":[{"id":"mystic_maemi","counters":{"credit":2}}]
    }))
    .unwrap();
    game.set_manual_funding([true; 2]);
    game
}

fn proceed_to(game: &mut ManualMatch, action: &Action) -> usize {
    for _ in 0..32 {
        let side = game.trusted_game().side;
        let menu = game.menu(side);
        if side == Runner
            && let Some(index) = menu.iter().position(|a| a == action)
        {
            return index;
        }
        let pass = menu
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap_or_else(|| panic!("{action:?} absent from {menu:?}"));
        game.apply(side, game.revision(), pass).unwrap();
    }
    panic!("failed to reach {action:?}");
}

#[test]
fn replayed_hq_steal_discloses_the_print_but_no_trackable_copy() {
    let mut game = runner_with_private_hq();
    let i = proceed_to(&mut game, &Action::Run("hq".into()));
    game.apply(Runner, game.revision(), i).unwrap();
    let action = Action::Encounter(RunChoice::Steal);
    let i = proceed_to(&mut game, &action);
    let g = game.trusted_game();
    assert_eq!(g.accessed_card(), Some(g.corp.hand[0].uid));
    let selected = Choice::planned(&game, Runner, i, Plan::Single)
        .unwrap()
        .selected(&action)
        .unwrap();
    let detail = Detail::ordinary(g, Runner, &selected, "steal", &Value::Null).unwrap();
    let movement = detail.movement("runner");
    assert_eq!(movement["kind"], "steal");
    assert_eq!(movement["card"], json!({"id":"offworld_office"}));
}

#[test]
fn replayed_split_names_the_paid_source_even_for_reordered_client_parts() {
    let mut game = runner_with_private_hq();
    let play = Action::Play {
        uid: game.trusted_game().runner.hand[0].uid,
        cost: 5,
    };
    let i = proceed_to(&mut game, &play);
    game.apply(Runner, game.revision(), i).unwrap();
    let action = Action::Funding(2);
    let i = proceed_to(&mut game, &action);
    let g = game.trusted_game();
    let active = g.handle(&g.rig[0]);
    let plan = Plan::Funding(vec![("pool".into(), 3), (active.clone(), 2)]);
    let choice = Choice::planned(&game, Runner, i, plan).unwrap();
    let selected = choice.selected(&action).unwrap();
    let detail = Detail::ordinary(g, Runner, &selected, "pay", &Value::Null).unwrap();
    assert_eq!(
        detail.movement("runner"),
        json!({
            "kind":"pay","actor":"runner","credits":2,"account":"card",
            "source":{"id":"mystic_maemi","uid":active},
            "remaining":[{"account":"pool","credits":3}]
        })
    );
    choice.apply(&mut game, Runner).unwrap();
    let g = game.trusted_game();
    assert_eq!((g.runner.credits, g.rig[0].credits), (13, 0));
}

mod moves;
