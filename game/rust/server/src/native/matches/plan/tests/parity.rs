//! Compare the signed shortcut with the ordinary rules decision at the
//! same revision, including a cold reader and the seat without priority.
use super::*;
use crate::native::matches::{Timing, selective::binding};
use Side::{Corp, Runner};
use trace7_live::manual::{CorpChoice, RunChoice};

fn room() -> Match {
    crate::native::KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(json!({
        "id":"quoted","title":"Order","seed":"puzzle/quoted","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":crate::native::matches::test_seats()
    }))
    .unwrap()
}

fn reopen(m: &Match, game: &ManualMatch) -> ManualMatch {
    let at = binding(game);
    let (bytes, _) = at.save_step(game, &(), None).unwrap();
    let frame = at.open_step(&bytes, None).unwrap();
    let (cold, ()) = at.resume_step(&frame).unwrap();
    let g = game.trusted_game();
    assert_eq!(game.revision(), cold.revision());
    assert_eq!(game.menu(g.side), g.actions());
    assert!(game.menu(g.side.other()).is_empty());
    for side in [Corp, Runner] {
        assert_eq!(game.menu(side), cold.menu(side));
        assert_eq!(board::view(game, side), board::view(&cold, side));
        assert_eq!(board::menu(m, game, side), board::menu(m, &cold, side));
    }
    cold
}

#[test]
fn a_host_choice_cannot_lose_the_review_between_install_and_debit() {
    use trace7_live::manual::RunnerChoice;
    let m = room();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["botulus"]},
        "rig":["cleaver"],
        "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["palisade"]}]
    }))
    .unwrap();
    let mut review = Timing::smart();
    review
        .update(Runner, "stop/program-install/always")
        .unwrap();
    review.configure(&mut game);
    let incoming = game.trusted_game().runner.hand[0].uid;
    let hq = game.trusted_game().server("hq").unwrap().ice[0].uid;
    let install = Action::Install {
        uid: incoming,
        cost: 2,
        server: None,
    };
    for _ in 0..3 {
        let seat = game.trusted_game().side;
        let menu = game.menu(seat);
        let selected = menu.iter().position(|a| *a == install);
        let i = selected
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap();
        game.apply(seat, game.revision(), i).unwrap();
        if selected.is_some() {
            break;
        }
    }
    let host = Action::Runner(RunnerChoice::Host(hq));
    let i = game.menu(Runner).iter().position(|a| *a == host).unwrap();
    let input = json!({"key":board::menu(&m, &game, Runner)[i]["key"]});
    let choice = Request::parse(Runner, &input)
        .unwrap()
        .resolve(&m, &game, Runner)
        .unwrap();
    let mut stale = reopen(&m, &game);
    assert!(
        choice
            .clone()
            .play_step(&mut stale, Runner, &mut Timing::smart())
            .is_err()
    );
    assert_eq!(stale.revision(), game.revision());
    assert!(stale.menu(Runner).contains(&host));
    assert_eq!(stale.trusted_game().runner.credits, 5);
    let mut cold = reopen(&m, &game);
    choice.play_step(&mut cold, Runner, &mut review).unwrap();
    assert_eq!(cold.trusted_game().runner.credits, 5);
    let keep = cold
        .menu(Runner)
        .iter()
        .position(|a| *a == Action::Runner(RunnerChoice::Keep))
        .unwrap();
    cold.apply(Runner, cold.revision(), keep).unwrap();
    assert_eq!(cold.trusted_game().runner.credits, 3);
    assert_eq!(cold.trusted_game().piece(incoming).unwrap().host, Some(hq));
    assert_eq!(cold.trusted_game().rig.len(), 2);
}

#[test]
fn a_signed_swap_waits_for_damage_on_the_original_grip_across_reopen() {
    let m = room();
    let deal = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":0,
            "deck":["creative_commission"],"hand":["sadyojata","sure_gamble","sure_gamble","sure_gamble"]},
        "rig":["vamadeva"],
        "servers":[{"id":"hq","root":[{"id":"shackleton_grid","rezzed":true}],
            "ice":[{"id":"enigma","rezzed":true}]}]
    })).unwrap();
    let mut g = deal.trusted_game().clone();
    g.bad_pub = 2;
    let source = g.rig[0].uid;
    let activate = Action::Ability {
        uid: source,
        index: 0,
    };
    for mut timing in [Timing::manual(), Timing::smart()] {
        let mut game = ManualMatch::opened(g.clone());
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        for _ in 0..16 {
            if game.menu(Runner).contains(&activate) && game.trusted_game().run.is_some() {
                break;
            }
            let seat = game.trusted_game().side;
            let actions = game.menu(seat);
            let i = actions
                .iter()
                .position(|a| *a == Action::Run("hq".into()))
                .or_else(|| actions.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(seat, game.revision(), i).unwrap();
            timing.settle(&mut game).unwrap();
        }
        let mut choose = |game: &mut ManualMatch, action: &Action| {
            let seat = game.trusted_game().side;
            let index = game.menu(seat).iter().position(|a| a == action).unwrap();
            let key = board::menu(&m, game, seat)[index]["key"].clone();
            let input = json!({"key":key});
            let choice = Request::parse(seat, &input)
                .unwrap()
                .resolve(&m, game, seat)
                .unwrap();
            choice.apply_scripted(game, seat, &mut timing).unwrap();
        };
        choose(&mut game, &activate);
        if game.trusted_game().side == Runner {
            let [pick] = game.menu(Runner) else {
                panic!("expected a single Deva")
            };
            let pick = pick.clone();
            choose(&mut game, &pick);
        }
        let cold = reopen(&m, &game);
        assert!(cold.trusted_game().runner_state.paid_moves);
        assert!(game.menu(Corp).contains(&Action::Answer(true)));
        assert_eq!(game.trusted_game().rig[0].uid, source);
        assert_eq!(game.trusted_game().run.as_ref().unwrap().credits, 0);
        assert!(!board::view(&game, Corp).to_string().contains("sadyojata"));
        for damage in [false, true] {
            for mut branch in [game.clone(), cold.clone()] {
                choose(&mut branch, &Action::Answer(damage));
                let after = branch.trusted_game();
                assert_eq!(after.rig[0].uid == source, damage);
                assert_eq!(after.runner.hand.len(), if damage { 0 } else { 4 });
                assert_eq!(after.runner.credits, 0);
                assert_eq!(after.run.as_ref().unwrap().credits, 0);
                reopen(&m, &branch);
            }
        }
    }
}

fn run_until(game: &mut ManualMatch, site: &str, stop: impl Fn(&Action) -> bool) {
    let run = Action::Run(site.into());
    for _ in 0..24 {
        let side = game.trusted_game().side;
        let actions = game.menu(side);
        if side == Corp && actions.iter().any(&stop) {
            return;
        }
        let i = actions
            .iter()
            .position(|a| *a == run)
            .or_else(|| actions.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected decision {actions:?}"));
        game.begin_recording();
        game.apply(side, game.revision(), i).unwrap();
    }
    panic!("missing decision on {site}");
}

#[test]
fn cancelling_an_order_restores_the_signed_group_decline_immediately() {
    let m = room();
    let lab = json!({"id":"lightning_laboratory","counters":{"agenda":1}});
    let deal = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
            "scored":["stegodon_mk_iv",lab,lab]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":true}]},{"id":"archives","ice":[{"id":"ice_wall","rezzed":false}]}]
    })).unwrap();
    // Ordinary games group equivalent copies. Puzzle scripts distinguish them.
    let mut g = deal.trusted_game().clone();
    g.objective = None;
    assert!(!g.server("archives").unwrap().ice[0].rezzed);
    for timing in [Timing::manual(), Timing::smart()] {
        let mut game = ManualMatch::opened(g.clone());
        timing.configure(&mut game);
        run_until(&mut game, "archives", |a| matches!(a, Action::Select(_)));
        let signed = board::menu(&m, &game, Corp);
        let keys = g
            .corp
            .scored
            .iter()
            .map(|p| {
                let i = game
                    .menu(Corp)
                    .iter()
                    .position(|a| game.trusted_game().ordered_source(a) == Some(p.uid))
                    .unwrap();
                signed[i]["key"].as_str().unwrap()
            })
            .collect::<Vec<_>>();
        let order = json!({"key":format!("order/{}",keys[0]),"orderKeys":keys});
        let mut ordinary = game.clone();
        let first = ordinary
            .menu(Corp)
            .iter()
            .position(|a| ordinary.trusted_game().ordered_source(a) == Some(g.corp.scored[0].uid))
            .unwrap();
        ordinary.apply(Corp, ordinary.revision(), first).unwrap();
        let choice = Request::parse(Corp, &order)
            .unwrap()
            .resolve(&m, &game, Corp)
            .unwrap();
        choice.check_scripted(&game, Corp).unwrap();
        choice.apply(&mut game, Corp).unwrap();
        for branch in [&mut ordinary, &mut game] {
            let no = branch
                .menu(Corp)
                .iter()
                .position(|a| *a == Action::Answer(false))
                .unwrap();
            branch.apply(Corp, branch.revision(), no).unwrap();
        }
        let mut game = reopen(&m, &game);
        let revision = game.revision();
        assert!(game.cancel_order(Runner).is_err());
        assert_eq!(game.revision(), revision);
        game.cancel_order(Corp).unwrap();
        assert_eq!(game.revision(), revision + 1);
        assert!(game.apply(Corp, revision, 0).is_err());
        let cold = reopen(&m, &game);
        let skip = |a: &Action| matches!(a, Action::CorpChoice(CorpChoice::SkipWindow { .. }));
        // The ordinary path may first ask for the order of the two copies.
        if !ordinary.menu(Corp).contains(&Action::Answer(false)) {
            let lab = ordinary
                .menu(Corp)
                .iter()
                .position(|a| {
                    ordinary.trusted_game().ordered_source(a) == Some(g.corp.scored[1].uid)
                })
                .unwrap();
            ordinary.apply(Corp, ordinary.revision(), lab).unwrap();
        }
        assert_eq!(ordinary.menu(Corp), game.menu(Corp));
        assert!(game.menu(Corp).contains(&Action::Answer(false)));
        assert!(game.menu(Corp).contains(&Action::Answer(true)));
        let i = game.menu(Corp).iter().position(skip).unwrap();
        let key = &board::menu(&m, &game, Corp)[i]["key"];
        let frame = json!({"key":key});
        for mut branch in [game, cold] {
            Request::parse(Corp, &frame)
                .unwrap()
                .resolve(&m, &branch, Corp)
                .unwrap()
                .apply(&mut branch, Corp)
                .unwrap();
            let state = branch.trusted_game();
            assert!(!state.requires_schedule_reader());
            assert!(state.corp.scored[1..].iter().all(|p| p.agenda == 1));
            assert!(!state.server("archives").unwrap().ice[0].rezzed);
            assert!(!branch.menu(Corp).contains(&Action::Answer(true)));
        }
    }
}

#[test]
fn scripted_and_signed_install_agree_on_protected_layers() {
    let m = room();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],"discard":["diviner"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"rd","ice":[{"id":"architect","rezzed":true},{"id":"bran_1_0","rezzed":true}]}]
    })).unwrap();
    let installs = |a: &Action| matches!(a, Action::Encounter(RunChoice::InstallIce(_)));
    run_until(&mut game, "rd", installs);
    let i = game.menu(Corp).iter().position(installs).unwrap();
    let g = game.trusted_game();
    let row = &g.server("rd").unwrap().ice;
    let [first, second] = [1, 0].map(|i| g.uid(row[i].uid));
    let signed = board::menu(&m, &game, Corp);
    let cold = reopen(&m, &game);
    for copies in [vec![first.clone(), second], vec![first]] {
        let valid = copies.len() == 1;
        let frame = json!({"key":signed[i]["key"],"trashInstalled":copies});
        for mut branch in [game.clone(), cold.clone()] {
            let choice = Request::parse(Corp, &frame)
                .unwrap()
                .resolve(&m, &branch, Corp)
                .unwrap();
            assert_eq!(choice.check_scripted(&branch, Corp).is_ok(), valid);
            assert_eq!(choice.apply(&mut branch, Corp).is_ok(), valid);
            if valid {
                let ice = &branch.trusted_game().server("rd").unwrap().ice;
                assert_eq!(ice.len(), 2);
                assert_eq!(ice[0].uid, row[0].uid);
                assert_eq!(ice[1].uid, g.corp.discard[0].uid);
            } else {
                assert_eq!(branch.revision(), game.revision());
                assert_eq!(board::menu(&m, &branch, Corp), signed);
                for side in [Corp, Runner] {
                    assert_eq!(board::view(&branch, side), board::view(&game, side));
                }
            }
        }
    }
}

#[test]
fn a_parked_turn_order_keeps_the_signed_single_bypass_decline_after_reopen() {
    use trace7_live::manual::RunnerChoice;
    let m = room();
    let bypass = json!({"id":"malandragem","counters":{"power":2}});
    let casts = json!({"id":"daily_casts","counters":{"credit":6}});
    let opening = ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":"corp","target":{"kind":"points"},"clicks":1,"turns":2,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["diesel"]},
        "rig":[bypass,bypass,"alarm_clock",casts,casts],
        "servers":[{"id":"hq","ice":[{"id":"palisade","rezzed":true}]}]
    }))
    .unwrap();
    let mut g = opening.trusted_game().clone();
    g.objective = None;
    let [first, second, alarm, a, b] = std::array::from_fn(|i| g.rig[i].uid);
    let mut game = ManualMatch::opened(g);
    Timing::smart().configure(&mut game);
    let take = |game: &mut ManualMatch, action: Action| {
        let side = game.trusted_game().side;
        for _ in 0..24 {
            let by = game.trusted_game().side;
            let menu = game.menu(by);
            if let Some(i) = menu.iter().position(|a| *a == action) {
                game.apply(by, game.revision(), i).unwrap();
                return;
            }
            let i = menu
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap_or_else(|| panic!("wanted {action:?} from {side:?}, got {menu:?}"));
            game.apply(by, game.revision(), i).unwrap();
        }
        panic!("missing {action:?}");
    };
    take(&mut game, Action::Credit);
    take(&mut game, Action::EndTurn);
    let order = [alarm, b, a].map(|uid| Action::Runner(RunnerChoice::Order(uid)));
    for _ in 0..8 {
        if game.menu(Runner).contains(&order[0]) {
            break;
        }
        take(&mut game, Action::Continue);
    }
    game.apply_order(Runner, game.revision(), &order, TriggerPlan::Order)
        .unwrap();
    take(&mut game, Action::Runner(RunnerChoice::Confirm(true)));
    take(&mut game, Action::Encounter(RunChoice::Order(alarm)));
    take(&mut game, Action::Answer(false));
    if game.trusted_game().run.as_ref().unwrap().focus.is_none() {
        take(&mut game, Action::Encounter(RunChoice::Order(second)));
    }
    let focused = game.trusted_game().run.as_ref().unwrap().focus.unwrap();
    let other = if focused == first { second } else { first };
    let single = Action::Encounter(RunChoice::BypassDecline);
    let key = board::SignedMenu::earlier_offer(&m, &game, Runner, single.clone());
    let request = json!({"key":key});
    let mut cold = reopen(&m, &game);
    assert!(cold.trusted_game().requires_schedule_reader());
    assert!(cold.trusted_game().queued_order(Runner).is_none());
    assert!(
        cold.menu(Runner)
            .contains(&Action::Encounter(RunChoice::SkipBypasses(focused)))
    );
    let answer = Request::parse(Runner, &request)
        .unwrap()
        .resolve(&m, &cold, Runner)
        .unwrap();
    assert_eq!(answer.action(), &single);
    answer
        .play_step(&mut cold, Runner, &mut Timing::smart())
        .unwrap();
    assert_eq!(cold.trusted_game().run.as_ref().unwrap().focus, Some(other));
    assert!(
        cold.menu(Runner)
            .contains(&Action::Encounter(RunChoice::BypassPower))
    );
}
