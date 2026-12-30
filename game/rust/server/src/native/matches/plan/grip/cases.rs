//! The server must stop its shortcut at the very first decision that does
//! not match the named card, source, encounter and remaining instructions.
use super::*;
use serde_json::{Value, json};
use trace7_live::manual::view;

fn attack(ice: &str, viruses: i16, access: bool) -> ManualMatch {
    let mut game=ManualMatch::from_puzzle(&json!({
        "id":"grip","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":[if access {ice}else{"hedge_fund"}]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["sure_gamble","sure_gamble"]},
        "rig":[{"id":"audrey_v2","counters":{"virus":viruses}}],
        "servers":if access {json!([])} else {json!([{"id":"hq","ice":[{"id":ice,"rezzed":true}]}])}
    })).unwrap();
    for _ in 0..24 {
        let g = game.trusted_game();
        if g.window() == Some("encounter-ice") && g.side == Runner {
            return game;
        }
        let side = g.side;
        let menu = game.menu(side);
        let index = menu
            .iter()
            .position(|a| *a == Action::Run(if access { "rd" } else { "hq" }.into()))
            .or_else(|| menu.iter().position(|a| *a == Action::Continue))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        game.apply(side, game.revision(), index).unwrap();
    }
    panic!("missed encounter")
}

fn pump(game: &ManualMatch) -> (usize, Value) {
    let g = game.trusted_game();
    let (i, a) = game
        .menu(Runner)
        .iter()
        .enumerate()
        .find(|(_, a)| g.action_terms(a).grip_pump.is_some())
        .unwrap();
    (i, view::action(g, a))
}

fn select(game: &ManualMatch, indices: &[usize]) -> Selection {
    let (_, action) = pump(game);
    let g = game.trusted_game();
    let rows = g.run.as_ref().unwrap();
    let quote = &action["gripBreak"];
    Selection {
        ice: quote["ice"].as_str().map(str::to_owned),
        cards: g
            .runner
            .hand
            .iter()
            .take(quote["cards"].as_u64().unwrap() as usize)
            .map(|p| g.handle(p))
            .collect(),
        subs: indices
            .iter()
            .map(|&idx| g.row_handle(rows.row_id(idx).unwrap()))
            .collect(),
    }
}

fn pay(game: &mut ManualMatch, index: usize, selection: Selection) -> Vec<Value> {
    let mut sequence = Sequence::new(game, selection, index).unwrap();
    let mut step = Some(Choice::single(game, Runner, index).unwrap());
    let mut facts = vec![];
    while let Some(choice) = step {
        let g = game.trusted_game();
        let action = choice.action();
        facts.push(view::action(g, action));
        choice.apply(game, Runner).unwrap();
        step = sequence.next(game);
    }
    facts
}

fn broken(game: &ManualMatch) -> Vec<bool> {
    let g = game.trusted_game();
    assert_eq!(g.rig[0].virus, 0);
    g.run
        .as_ref()
        .unwrap()
        .subs
        .iter()
        .map(|s| s.broken)
        .collect()
}

// gripBreak:24
#[test]
fn every_card_and_row_is_checked_before_either_payment_and_the_order_is_preserved() {
    let mut game = attack("pharos", 1, false);
    let (index, a) = pump(&game);
    assert_eq!(a["gripBreak"]["cards"], 2);
    assert_eq!(a["gripBreak"]["max"], 2);
    assert!(a.get("breakQuote").is_none());
    let pick = select(&game, &[0, 2]);
    let mut bad = pick.clone();
    let breaker = game.trusted_game().handle(&game.trusted_game().rig[0]);
    bad.ice = Some(breaker.clone());
    let reject = |s| assert!(Sequence::new(&game, s, index).is_err());
    reject(bad);
    reject(select(&game, &[0, 1, 2]));
    reject(select(&game, &[2, 0]));
    let first = &pick.cards[0];
    for cards in [
        vec![first.clone()],
        vec![first.clone(); 2],
        vec![first.clone(), breaker],
    ] {
        reject(Selection {
            cards,
            ..pick.clone()
        });
    }
    let recorded = pay(&mut game, index, pick.clone());
    assert_eq!(
        recorded
            .iter()
            .map(|a| a["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["ability", "select", "ability", "select", "ability"]
    );
    assert_eq!(recorded[1]["card"], pick.cards[0]);
    assert_eq!(recorded[3]["card"], pick.cards[1]);
    assert_eq!(
        recorded[4]["breakQuote"]["breakCounter"],
        json!({"type":"virus","count":1})
    );
    assert_eq!(broken(&game), [true, false, true]);
}

// gripBreak:48
#[test]
fn access_encounters_use_the_public_ice_handle_and_keep_the_unselected_row_alive() {
    let mut game = attack("herald", 1, true);
    let (index, _) = pump(&game);
    let pick = select(&game, &[1]);
    let target = game.trusted_game().runner.hand[0].uid;
    let g = game.trusted_game();
    let ice = g.run.as_ref().unwrap().ice.unwrap();
    assert_eq!(pick.ice, Some(g.uid(ice)));
    assert_ne!(pick.ice, Some(ice.to_string()));
    pay(&mut game, index, pick);
    assert!(
        game.trusted_game()
            .runner
            .discard
            .iter()
            .any(|p| p.uid == target)
    );
    assert_eq!(broken(&game), [false, true]);
}

// gripBreak:69
#[test]
fn restrictions_or_missing_counters_only_remove_the_break_shortcut() {
    for (print, n) in [("pharos", 0), ("semak_samun", 1)] {
        let game = attack(print, n, false);
        let (_, row) = pump(&game);
        assert!(row.get("gripBreak").is_none());
        assert!(row["gripPump"].as_i64().unwrap() > 0);
    }
}

#[test]
fn grip_and_virus_payments_reserve_the_fee_for_each_pair() {
    use crate::native::matches::selective::midway;
    for credits in [0, 1, 2] {
        let mut game = midway(
            "spiderweb",
            json!([{"id":"audrey_v2","counters":{"virus":2}}]),
            credits,
            false,
        );
        let (index, row) = pump(&game);
        assert_eq!(row["gripPump"], 3);
        if credits == 0 {
            assert!(row.get("gripBreak").is_none());
            continue;
        }
        assert_eq!(row["gripBreak"]["price"], 1);
        assert_eq!(row["gripBreak"]["breakCounter"]["count"], 1);
        let all = select(&game, &[0, 1, 2]);
        if credits == 1 {
            assert!(Sequence::new(&game, all, index).is_err());
            assert_eq!(game.trusted_game().runner.hand.len(), 1);
            assert_eq!(game.trusted_game().rig[0].virus, 2);
            let pair = select(&game, &[0, 2]);
            pay(&mut game, index, pair);
        } else {
            pay(&mut game, index, all);
        }
        let g = game.trusted_game();
        assert_eq!(g.runner.credits, 0);
        assert_eq!(g.rig[0].virus, 2 - credits);
        assert!(g.runner.hand.is_empty());
        assert_eq!(
            g.run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .collect::<Vec<_>>(),
            [true, credits == 2, true]
        );
    }
}

// gripBreak:91
#[test]
fn each_pair_and_the_last_unpaired_row_spend_virus_without_using_credits() {
    let mut game = attack("pharos", 2, false);
    let (index, _) = pump(&game);
    let pick = select(&game, &[0, 1, 2]);
    let credits = game.trusted_game().runner.credits;
    pay(&mut game, index, pick);
    assert_eq!(broken(&game), [true, true, true]);
    assert_eq!(game.trusted_game().runner.credits, credits);
}
