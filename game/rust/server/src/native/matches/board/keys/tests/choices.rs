//! tests/engine/choices.test.ts. Sign typed offers, then exercise the wire
//! keys after copy edits, menu reordering and authenticated position recovery.
use super::*;
use crate::native::matches::board;
use trace7_live::manual::{Binding, RunChoice};
use trace7_rules::run::Window;

fn step(game: &mut ManualMatch, action: &Action) {
    let seat = game.trusted_game().side;
    let menu = game.menu(seat);
    let i = menu
        .iter()
        .position(|a| a == action)
        .unwrap_or_else(|| panic!("{action:?} missing in {menu:?}"));
    game.apply(seat, game.revision(), i).unwrap();
}

fn restore(game: &ManualMatch) -> ManualMatch {
    let at = Binding {
        seed: "puzzle/scope",
        key: &[42; 32],
        id: "scope",
        formats: ["puzzle"; 2],
        step: game.revision() as u32,
    };
    let (_, frame) = at.save_step(game, &(), None).unwrap();
    let (resumed, ()) = at.resume_step(&frame).unwrap();
    resumed
}

#[test]
fn a_copied_ability_key_survives_reopen_but_never_switches_to_the_other_printing() {
    let m = fixture();
    let mut g = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,
                "hand":["media_blitz"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                  "scored":["government_contracts","reboot_government_contracts"]}
    }))
    .unwrap();
    let uid = g.trusted_game().corp.hand[0].uid;
    let play = Action::Play { uid, cost: 2 };
    for _ in 0..8 {
        if g.menu(Corp).contains(&play) {
            break;
        }
        step(&mut g, &Action::Continue);
    }
    step(&mut g, &play);
    let select = |print: &str| {
        let mut branch = restore(&g);
        let target = branch
            .trusted_game()
            .runner
            .scored
            .iter()
            .find(|p| p.id.name() == print)
            .unwrap()
            .uid;
        step(&mut branch, &Action::Select(target));
        for _ in 0..8 {
            if let Some(i) = branch
                .menu(Corp)
                .iter()
                .position(|a| matches!(a, Action::Ability { uid: u, .. } if *u == uid))
            {
                let key = SignedMenu::new(&m, &branch, Corp).key(i);
                return (restore(&branch), key);
            }
            step(&mut branch, &Action::Continue);
        }
        panic!("missing copied ability");
    };
    let (mut original, key) = select("government_contracts");
    let (reboot, _) = select("reboot_government_contracts");
    assert!(SignedMenu::new(&m, &reboot, Corp).authorize(&key).is_err());
    let index = SignedMenu::new(&m, &original, Corp)
        .authorize(&key)
        .unwrap();
    original.apply(Corp, original.revision(), index).unwrap();
    let paid = restore(&original);
    let corp = &paid.trusted_game().corp;
    assert_eq!((corp.clicks, corp.credits), (0, 10));
    assert!(SignedMenu::new(&m, &paid, Corp).authorize(&key).is_err());
}

// historicalAgendas: a refreshed offer must not reinterpret the previous
// storage action. Hold the signed match, head, seat and ability constant.
#[test]
fn storage_mode_binds_the_signed_choice_after_restore() {
    let m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":["mca_informant","hedge_fund"],"scored":["glenn_station"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    let station = game.trusted_game().corp.scored[0].uid;
    let card = game.trusted_game().corp.hand[0].uid;
    let ability = |a: &Action| matches!(a, Action::Ability { uid, .. } if *uid == station);
    let next_activation = |game: &mut ManualMatch| {
        for _ in 0..8 {
            if let Some(i) = game.menu(Corp).iter().position(ability) {
                return i;
            }
            step(game, &Action::Continue);
        }
        panic!("expected a storage action after the paid window");
    };
    let i = next_activation(&mut game);
    let action = game.menu(Corp)[i].clone();
    let store = SignedMenu::new(&m, &game, Corp).key(i);
    let mut before = Vec::new();
    game.write_offer(&action, &mut before);
    let mut game = restore(&game);
    let empty = SignedMenu::new(&m, &game, Corp);
    let index = empty.authorize(&store).unwrap();
    game.apply(Corp, game.revision(), index).unwrap();
    let mut game = restore(&game);
    step(&mut game, &Action::Select(card));
    let mut game = restore(&game);
    let j = next_activation(&mut game);
    let mut after = Vec::new();
    game.write_offer(&game.menu(Corp)[j], &mut after);
    assert_ne!(
        before, after,
        "the offer itself must bind store vs retrieve"
    );
    let signed = SignedMenu::new(&m, &game, Corp);
    assert!(signed.authorize(&store).is_err());
    let retrieve = signed.key(j);
    assert!(empty.authorize(&retrieve).is_err());
    let mut game = restore(&game);
    let index = SignedMenu::new(&m, &game, Corp)
        .authorize(&retrieve)
        .unwrap();
    game.apply(Corp, game.revision(), index).unwrap();
    assert!(game.trusted_game().corp.hand.iter().any(|p| p.uid == card));
}

// The browser can relabel every option alike and change its order. The
// server must still find the exact copy, mode or row under each original key.
fn assert_reorder(m: &Match, game: &ManualMatch) {
    let side = game.trusted_game().side;
    let mut wire = board::menu(m, game, side);
    let mut legal = game.menu(side).to_vec();
    assert_eq!(wire.len(), legal.len());
    assert!(wire.len() >= 2);
    for row in &mut wire {
        row["labelMessage"] = json!({"key":"New wording"});
    }
    wire.reverse();
    legal.reverse();
    let cold = restore(game);
    let signed = SignedMenu::sign(m, &cold, side, &legal);
    for (i, row) in wire.iter().enumerate() {
        let key = row["key"].as_str().unwrap();
        assert_eq!(signed.authorize(key), Ok(i));
        assert_eq!(signed.key(i), key);
    }
}

#[test]
fn repeated_bandwidth_firings_keep_two_distinct_signed_instructions_on_reopen() {
    let m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"runner","target":{"kind":"steal","card":"offworld_office","server":"remote1"},"clicks":4,
        "corp":{"identity":"haas_bioroid_precision_design","credits":20,"hand":["hedge_fund"],"deck":["palisade"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":8,"tags":4,"hand":["sure_gamble"]},
        "servers":[{"id":"remote1","root":["offworld_office",{"id":"marcus_batty","rezzed":true}],
            "ice":[{"id":"bandwidth","rezzed":true}]}]
    })).unwrap();
    let g = game.trusted_game();
    let server = g.server("remote1").unwrap();
    let ice = server.ice[0].uid;
    let batty = server
        .root
        .iter()
        .find(|p| p.id.name() == "marcus_batty")
        .unwrap()
        .uid;
    for _ in 0..32 {
        let g = game.trusted_game();
        if !g.trigger_order().is_empty() {
            break;
        }
        let side = g.side;
        let menu = game.menu(side);
        let i = menu
            .iter()
            .position(|a| match a {
                Action::Run(server) => server == "remote1",
                Action::Ability { uid, .. } => *uid == batty,
                Action::Bid(n) => *n == if side == Corp { 1 } else { 0 },
                Action::Select(uid) => *uid == ice,
                _ => false,
            })
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .or_else(|| (menu.len() == 1).then_some(0))
            .unwrap_or_else(|| panic!("Unexpected menu {menu:?}"));
        let key = SignedMenu::new(&m, &game, side).key(i);
        game = restore(&game);
        let authorized = SignedMenu::new(&m, &game, side).authorize(&key).unwrap();
        game.apply(side, game.revision(), authorized).unwrap();
    }
    assert_eq!(game.trusted_game().runner.tags, 6);
    assert_eq!(game.trusted_game().trigger_order(), [ice, ice]);
    assert!(game.menu(Runner).is_empty());
    assert_reorder(&m, &game);
    let signed = SignedMenu::new(&m, &game, Corp);
    assert_ne!(signed.key(0), signed.key(1));
    for key in [signed.key(0), signed.key(1)] {
        let mut resumed = restore(&game);
        let i = SignedMenu::new(&m, &resumed, Corp).authorize(&key).unwrap();
        resumed.apply(Corp, resumed.revision(), i).unwrap();
        assert_eq!(resumed.trusted_game().runner.tags, 4);
        assert!(resumed.trusted_game().trigger_order().is_empty());
        assert!(SignedMenu::new(&m, &resumed, Corp).authorize(&key).is_err());
    }
}

#[test]
fn losing_the_distinct_no_free_lunch_mode_is_ambiguous_even_with_two_labels() {
    let m = fixture();
    let game=ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"tags":1,"deck":["sure_gamble"]},
        "rig":["no_free_lunch"]
    })).unwrap();
    let uid = game.trusted_game().rig[0].uid;
    let mut legal = game.menu(Runner).to_vec();
    let rows = board::menu(&m, &game, Runner);
    let index = |mode| {
        rows.iter()
            .position(|r| r["abilityMode"] == mode)
            .unwrap_or_else(|| panic!("{rows:?}"))
    };
    let gain = index("gain");
    let remove = index("remove-tag");
    assert!(matches!(legal[gain],Action::Ability{uid:card,..} if card==uid));
    assert!(matches!(legal[remove],Action::Ability{uid:card,..} if card==uid));
    assert_ne!(rows[gain]["labelMessage"], rows[remove]["labelMessage"]);
    assert_reorder(&m, &game);
    // Erase the only distinction the two actions have in the rules. The
    // duplicate gain and the vanished tag-removal quote are both invalid.
    legal[remove] = legal[gain].clone();
    let ambiguous = SignedMenu::sign(&m, &game, Runner, &legal);
    for i in [gain, remove] {
        assert!(
            ambiguous
                .authorize(rows[i]["key"].as_str().unwrap())
                .is_err()
        );
    }
    assert!(game.trusted_game().runner.discard.is_empty());
    assert_eq!(game.trusted_game().runner.tags, 1);
}

#[test]
fn pressure_spike_keeps_its_normal_pump_through_both_windows_and_the_threat_use() {
    let m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"runner","clicks":4,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"],
            "scored":["offworld_office","offworld_office"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "rig":["pressure_spike"], "servers":[{"id":"rd","ice":["palisade"]}]
    }))
    .unwrap();
    let uid = game.trusted_game().rig[0].uid;
    let normal = Action::Encounter(RunChoice::Pump {
        uid,
        cost: 2,
        amount: 3,
    });
    let boost = Action::Ability { uid, index: 0 };
    let attack = Action::Run("rd".into());
    let mut approach = false;
    let mut pumped = false;
    let mut checked = false;
    for _ in 0..100 {
        let g = game.trusted_game();
        if checked && g.run.is_none() {
            break;
        }
        let window = g.run.as_ref().map(|r| r.phase);
        let actions = game.menu(Runner);
        let mut selected = Action::Continue;
        if actions.contains(&attack) {
            selected = attack.clone();
        } else if g.side == Runner
            && matches!(window, Some(Window::ApproachIce | Window::EncounterIce))
        {
            assert!(actions.contains(&normal), "{actions:?}");
            assert_eq!(actions.contains(&boost), !pumped);
            assert_reorder(&m, &game);
            if window == Some(Window::ApproachIce) {
                approach = true;
            } else if !pumped {
                selected = boost.clone();
                pumped = true;
            } else {
                assert_eq!(g.runner.credits, 3);
                checked = true;
            }
        }
        step(&mut game, &selected);
    }
    assert!(approach && pumped && checked);
    assert!(game.trusted_game().run.is_none());
}

#[test]
fn vera_signs_the_selected_copy_without_identifying_grip_slots_to_the_corp() {
    let m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["sure_gamble","sure_gamble"],"deck":["diesel"]},
        "servers":[{"id":"remote1","root":[{"id":"offworld_office","counters":{"advancement":4}}]},
            {"id":"remote2","root":[{"id":"vera_ivanovna_shuyskaya","rezzed":true}]}]
    }))
    .unwrap();
    let g = game.trusted_game();
    let score = g.server("remote1").unwrap().root[0].uid;
    let vera = g.server("remote2").unwrap().root[0].uid;
    let first = g.runner.hand[0].uid;
    let second = g.runner.hand[1].uid;
    for _ in 0..16 {
        let legal = game.menu(Corp);
        if legal.contains(&Action::Select(second)) {
            break;
        }
        let action = [
            Action::Score(score),
            Action::Select(vera),
            Action::Answer(true),
        ]
        .into_iter()
        .find(|a| legal.contains(a))
        .unwrap_or(Action::Continue);
        step(&mut game, &action);
    }
    let legal = game.menu(Corp);
    assert!(legal.contains(&Action::Select(first)));
    let i = legal
        .iter()
        .position(|a| *a == Action::Select(second))
        .unwrap();
    let rows = board::menu(&m, &game, Corp);
    assert_eq!(rows.len(), 2);
    assert!(board::menu(&m, &game, Runner).is_empty());
    for p in [first, second] {
        let handle = game.trusted_game().uid(p);
        assert!(
            rows.iter()
                .all(|r| r.get("card").is_none() && !r.to_string().contains(&handle))
        );
    }
    assert_reorder(&m, &game);
    let mut game = restore(&game);
    let authorized = SignedMenu::new(&m, &game, Corp)
        .authorize(rows[i]["key"].as_str().unwrap())
        .unwrap();
    game.apply(Corp, game.revision(), authorized).unwrap();
    let runner = &game.trusted_game().runner;
    assert!(runner.hand.iter().any(|p| p.uid == first));
    assert!(runner.discard.iter().any(|p| p.uid == second));
}
