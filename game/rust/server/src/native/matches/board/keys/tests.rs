use super::*;
use crate::native::{KEY, matches::test_seats};
use Side::{Corp, Runner};
use serde_json::json;

mod breaker_amounts;
mod choices;
mod counter_break_fees;
mod funding;
mod group_pick;
mod order;

fn fixture() -> Match {
    KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(json!({
        "id":"scope","title":"Test","seed":"seed","at":10,
        "revision":5,"branch":0,"head":5,"score":{},"seats":test_seats()
    }))
    .unwrap()
}

fn menu(identity: &str) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"scope","side":"runner","target":{"kind":"points"},"clicks":4,
        "corp":{"identity":identity,"credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5}
    }))
    .unwrap();
    for _ in 0..8 {
        let seat = game.trusted_game().side;
        let legal = game.menu(seat);
        if legal.contains(&Action::Run("hq".into())) {
            return game;
        }
        let pass = legal.iter().position(|a| *a == Action::Continue).unwrap();
        game.apply(seat, game.revision(), pass).unwrap();
    }
    panic!("No HQ run offered");
}

#[test]
fn repeat_comparison_survives_a_payout_but_never_authorizes_a_move() {
    let mut m = fixture();
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"repeat","side":"corp","clicks":3,"target":{"kind":"points"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"regolith_mining_license","rezzed":true,"counters":{"credit":6}}]}]
    })).unwrap();
    let payout = |m: &Match, game: &ManualMatch| {
        super::super::menu(m, game, Corp)
            .into_iter()
            .find(|v| v["id"] == "regolith_mining_license" && v["kind"] == "ability")
            .unwrap()
    };
    let pass = |game: &mut ManualMatch| {
        for _ in 0..8 {
            let seat = game.trusted_game().side;
            let legal = game.menu(seat);
            if legal.contains(&Action::Credit) {
                return;
            }
            let i = legal.iter().position(|a| *a == Action::Continue).unwrap();
            game.apply(seat, game.revision(), i).unwrap();
        }
        panic!("no action window")
    };
    pass(&mut game);
    let before = payout(&m, &game);
    let signed = SignedMenu::new(&m, &game, Corp);
    let repeat = before["repeatKey"].as_str().unwrap();
    assert!(signed.authorize(repeat).is_err());
    let i = signed.authorize(before["key"].as_str().unwrap()).unwrap();
    game.apply(Corp, game.revision(), i).unwrap();
    assert_eq!(game.trusted_game().corp.credits, 8);
    pass(&mut game);
    m.head += 1;
    let next = payout(&m, &game);
    assert_eq!(next["repeatKey"], repeat);
    assert_ne!(next["key"], before["key"]);
    assert!(super::super::menu(&m, &game, Runner).is_empty());
    m.branch += 1;
    assert_ne!(payout(&m, &game)["repeatKey"], repeat);
}

#[test]
fn one_signed_run_survives_reordering_but_fails_on_a_new_toll_or_duplicate() {
    let m = fixture();
    let game = menu("the_syndicate_profit_over_principle");
    let action = Action::Run("hq".into());
    let legal = game.menu(Runner);
    let i = legal.iter().position(|a| *a == action).unwrap();
    let key = SignedMenu::new(&m, &game, Runner).key(i);

    let mut reordered = legal.to_vec();
    reordered.rotate_right(1);
    let moved = SignedMenu::sign(&m, &game, Runner, &reordered);
    let found = moved.authorize(&key).unwrap();
    assert_ne!(found, i);
    assert_eq!(reordered[found], action);
    assert_eq!(moved.key(found), key);

    reordered.push(action.clone());
    assert!(
        SignedMenu::sign(&m, &game, Runner, &reordered)
            .authorize(&key)
            .is_err()
    );

    // Both legal actions are literally Run("hq"). The rule price increased.
    let taxed = menu("earth_station_sea_headquarters");
    assert_eq!(game.trusted_game().action_terms(&action).credits, Some(0));
    assert_eq!(taxed.trusted_game().action_terms(&action).credits, Some(1));
    assert!(SignedMenu::new(&m, &taxed, Runner).authorize(&key).is_err());
    // Recheck even after signature validation. Same generation, seat
    // and action do not suffice when the cost has changed.
    assert_eq!(taxed.revision(), game.revision());
    let input = json!({"key":key});
    let chosen = crate::native::matches::plan::Request::parse(Runner, &input)
        .unwrap()
        .resolve(&m, &game, Runner)
        .unwrap();
    let mut changed = taxed.clone();
    assert!(chosen.apply(&mut changed, Runner).is_err());
    assert_eq!(changed.revision(), taxed.revision());
    assert_eq!(changed.trusted_game().runner.credits, 5);
    assert_eq!(changed.trusted_game().runner.clicks, 4);
    assert!(changed.trusted_game().run.is_none());
}

#[test]
fn vote_revision_does_not_reissue_a_key_but_a_fork_or_seat_change_does() {
    let mut m = fixture();
    let game = menu("the_syndicate_profit_over_principle");
    let key = SignedMenu::new(&m, &game, Runner).key(0);
    m.revision += 1;
    assert_eq!(SignedMenu::new(&m, &game, Runner).authorize(&key), Ok(0));
    let wrong_seat = SignedMenu::sign(&m, &game, Corp, game.menu(Runner));
    assert!(wrong_seat.authorize(&key).is_err());
    m.branch += 1;
    assert!(SignedMenu::new(&m, &game, Runner).authorize(&key).is_err());
    m.branch -= 1;
    m.head += 1;
    assert!(SignedMenu::new(&m, &game, Runner).authorize(&key).is_err());
}

fn operation(print: &str) -> ManualMatch {
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"operations","side":"corp","target":{"kind":"points"},"clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":8,"hand":[print]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble"]}
    }))
    .unwrap();
    for _ in 0..8 {
        let seat = game.trusted_game().side;
        let actions = game.menu(seat);
        if actions.iter().any(|a| matches!(a, Action::Play { .. })) {
            return game;
        }
        let i = actions.iter().position(|a| a == &Action::Continue).unwrap();
        game.apply(seat, game.revision(), i).unwrap();
    }
    panic!("no operation offered")
}

#[test]
fn a_signed_play_binds_its_price_and_seat_across_an_unrelated_menu_reorder() {
    let mut m = fixture();
    let mut game = operation("hedge_fund");
    let card = game.trusted_game().corp.hand[0].uid;
    let before = game.trusted_game().corp.credits;
    let mut offers = game.menu(Corp).to_vec();
    let expected = Action::Play { uid: card, cost: 5 };
    let index = offers.iter().position(|a| a == &expected).unwrap();
    let key = SignedMenu::new(&m, &game, Corp).key(index);
    assert!(!key.contains(&game.trusted_game().uid(card)));
    offers.reverse();
    let shuffled = SignedMenu::sign(&m, &game, Corp, &offers);
    let slot = shuffled.authorize(&key).unwrap();
    assert_eq!(offers[slot], expected);
    assert_eq!(shuffled.key(slot), key);
    assert!(
        SignedMenu::sign(&m, &game, Runner, &offers)
            .authorize(&key)
            .is_err()
    );
    offers[slot] = Action::Play { uid: card, cost: 3 };
    assert!(
        SignedMenu::sign(&m, &game, Corp, &offers)
            .authorize(&key)
            .is_err()
    );
    m.branch += 1;
    assert!(SignedMenu::new(&m, &game, Corp).authorize(&key).is_err());
    m.branch -= 1;
    m.id.push('b');
    assert!(SignedMenu::new(&m, &game, Corp).authorize(&key).is_err());
    m.id.pop();
    let play = SignedMenu::new(&m, &game, Corp).authorize(&key).unwrap();
    game.apply(Corp, game.revision(), play).unwrap();
    let g = game.trusted_game();
    assert_eq!(g.corp.credits, before + 4);
    assert!(g.corp.discard.iter().any(|p| p.uid == card));
    assert!(SignedMenu::new(&m, &game, Corp).authorize(&key).is_err());
}

#[test]
fn a_design_picker_signs_the_exact_eligible_name_without_a_substitutable_suffix() {
    let m = fixture();
    let mut game = operation("salems_hospitality");
    let i = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    game.apply(Corp, game.revision(), i).unwrap();
    let chosen = game.trusted_game().runner.hand[0].clone();
    let mut names = game.menu(Corp).to_vec();
    let i = names
        .iter()
        .position(|a| *a == Action::Name(chosen.id))
        .unwrap();
    let key = SignedMenu::new(&m, &game, Corp).key(i);
    assert!(!key.contains('/'));
    let other = "corroder".parse().unwrap();
    assert!(names.contains(&Action::Name(other)));
    let signed = SignedMenu::new(&m, &game, Corp);
    for invalid in ["", "/corroder", "/hedge_fund", "/not_a_card"] {
        let forged = if invalid.is_empty() {
            &key[..key.len() - 1]
        } else {
            &format!("{key}{invalid}")
        };
        assert!(signed.authorize(forged).is_err());
    }
    names[i] = Action::Name(other);
    assert!(
        SignedMenu::sign(&m, &game, Corp, &names)
            .authorize(&key)
            .is_err()
    );
    names[i] = Action::Name(chosen.id);
    names.reverse();
    assert_eq!(
        names[SignedMenu::sign(&m, &game, Corp, &names)
            .authorize(&key)
            .unwrap()],
        Action::Name(chosen.id)
    );
    game.apply(Corp, game.revision(), signed.authorize(&key).unwrap())
        .unwrap();
    assert!(
        game.trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == chosen.uid)
    );
}
