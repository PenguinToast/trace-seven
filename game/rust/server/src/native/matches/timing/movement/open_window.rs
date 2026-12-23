//! A legal paid ability can be requested without forcing Smart to stop.
//! Exercise the signed response, manual payment and a resumed funding plan.
use super::*;
use crate::native::matches::Input;
use trace7_rules::run::strength;

fn open(active: Side, clicks: i16, hosted: bool, funding: bool) -> Movement {
    let mut rig = vec![json!("rising_tide")];
    if hosted {
        rig.extend([
            json!("the_twinning"),
            json!({"id":"mantle","counters":{"credit":1}}),
        ]);
    }
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"quoted","side":active.name(),"target":{"kind":"points"},"clicks":clicks,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund","offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":10,"deck":["unity"]},
        "rig":rig
    })).unwrap();
    let mut timing = Timing::smart();
    if funding {
        timing.update(Runner, "funding").unwrap();
    }
    timing.configure(&mut game);
    timing.settle(&mut game).unwrap();
    let mut t = Movement { game, timing };
    while !t.game.menu(active).contains(&Action::Credit) {
        t.step(Continue);
    }
    t.step(Action::Credit);
    t
}

fn rig<'a>(m: &'a Movement, name: &str) -> &'a trace7_rules::Piece {
    m.game
        .trusted_game()
        .rig
        .iter()
        .find(|p| p.id.name() == name)
        .unwrap()
}

// openWindowOptions:7
#[test]
fn a_last_click_boost_can_fund_a_counter_and_restore_its_payment() {
    let mut t = open(Runner, 1, true, true);
    let v = t.view(Runner);
    let g = t.game.trusted_game();
    assert_eq!(g.runner.clicks, 0);
    let tide = rig(&t, "rising_tide").uid;
    let price = g.runner.credits;
    let before = strength(g, tide).unwrap();
    let menu = t.game.menu(Runner);
    let i = menu
        .iter()
        .position(|a| matches!(a, Action::Encounter(RunChoice::Pump{uid,..}) if *uid==tide))
        .unwrap();
    assert_eq!(v["actions"][i]["secondary"], true);
    let choice = trace7_ai::choose(&t.game.observation(Runner).unwrap(), 2).unwrap();
    assert_eq!(menu[choice], Action::EndTurn);
    t.ability("rising_tide");
    assert!(t.view(Runner)["funding"].is_object());
    let mut restored = t.resume();
    for m in [&mut t, &mut restored] {
        m.step(Action::Funding(1));
        let g = m.game.trusted_game();
        assert_eq!(rig(m, "the_twinning").power, 1);
        assert_eq!(rig(m, "mantle").credits, 0);
        assert_eq!(strength(g, tide), Some(before));
        assert_eq!(g.runner.credits, price);
        assert!(m.game.menu(Runner).contains(&Action::EndTurn));
    }
    let state = |m: &Movement| {
        selective::binding(&m.game)
            .save_step(&m.game, &m.timing, None)
            .unwrap()
            .0
    };
    assert_eq!(state(&t), state(&restored));
}

// openWindowOptions:36
#[test]
fn the_runner_can_request_a_secondary_boost_without_stopping_the_corp() {
    let mut t = open(Corp, 3, true, false);
    assert_eq!(t.game.trusted_game().side, Corp);
    let v = t.view(Runner);
    let a = v["responses"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["secondary"] == true)
        .unwrap();
    let request = json!({"key":a["key"]});
    let Input::Respond(Some((action, offer)), None) = plan::Request::parse(Runner, &request)
        .unwrap()
        .response(&room(), &t.game, &t.timing, Runner)
        .unwrap()
    else {
        panic!()
    };
    assert!(
        matches!(action,Action::Encounter(RunChoice::Pump{uid,..}) if uid==rig(&t,"rising_tide").uid)
    );
    t.timing.respond(&mut t.game, Runner, Some(offer)).unwrap();
    assert_eq!(rig(&t, "the_twinning").power, 1);
    assert_eq!(t.game.trusted_game().side, Corp);
}

// openWindowOptions:51
#[test]
fn an_expiring_boost_alone_adds_no_paid_stops_before_access() {
    let mut t = open(Runner, 4, false, false);
    t.step(Action::Run("rd".into()));
    assert_eq!(t.view(Runner)["movementChoice"]["state"], "open");
    t.step(Continue);
    assert_eq!(t.view(Runner)["phase"], "access");
}

// paymentPriority:164
#[test]
fn a_private_funding_stop_reviews_flexible_splits_but_not_forced_spending() {
    for setting in ["stop/payment/always", "windows", "funding"] {
        let mut game=ManualMatch::from_puzzle(&json!({
            "id":"quoted","side":"runner","target":{"kind":"points"},"clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":6,"hand":["buzzsaw","buzzsaw"],"deck":["unity"]},
            "rig":[{"id":"paladin_poemu","counters":{"credit":2}}]
        })).unwrap();
        let mut timing = Timing::smart();
        timing.update(Runner, setting).unwrap();
        assert!(timing.update(Runner, "stop/payment/pass").is_err());
        timing.configure(&mut game);
        timing.settle(&mut game).unwrap();
        let mut t = Movement { game, timing };
        assert!(!t.game.trusted_game().manual_funding[Corp as usize]);
        assert!(t.view(Corp)["stops"].get("payment").is_none());
        let mut reviews = 0;
        for i in 0..2 {
            let uid = t.game.trusted_game().runner.hand[0].uid;
            let action = Action::Install {
                uid,
                cost: 4,
                server: None,
            };
            for _ in 0..4 {
                if t.game.menu(Runner).contains(&action) {
                    break;
                }
                t.step(Continue);
            }
            t.step(action);
            let keep = Action::Runner(trace7_rules::runner::Choice::Keep);
            if t.game.menu(Runner).contains(&keep) {
                t.step(keep);
            }
            while t.game.trusted_game().funding.is_some() {
                reviews += 1;
                assert_eq!(i, 0);
                t.step(Action::Funding(1));
            }
            assert_eq!(reviews, 1);
        }
        assert_eq!(t.game.trusted_game().runner.credits, 0);
        if setting == "windows" {
            t.timing.update(Runner, setting).unwrap();
        }
        t.timing.update(Runner, "stop/payment/smart").unwrap();
        t.timing.configure(&mut t.game);
        assert!(!t.game.trusted_game().manual_funding[Runner as usize]);
    }
}
