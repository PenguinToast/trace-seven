//! tests/ai/economySearch.test.ts
use super::*;

const BLANKS: [&str; 8] = [
    "mimic",
    "mimic",
    "mimic",
    "diesel",
    "diesel",
    "diesel",
    "clone_chip",
    "clone_chip",
];

fn bank(stack: &[&str], credits: i16) -> Pilot {
    let held = ["sure_gamble", "femme_fatale", "inti"];
    let mut p = access_position(json!({
        "clicks":3,
        "runner":{"hand":held,"credits":credits,"deck":stack}
    }));
    p.game.runner.deck.truncate(stack.len());
    for &name in held.iter().chain(stack.iter()) {
        *p.own.entry(id(name).unwrap()).or_default() += 1;
    }
    p.opponent = List::from([(id("ice_wall").unwrap(), 3)]);
    p
}

#[test]
fn withdraw_before_banking_when_each_cashout_also_pays_the_wage() {
    for (account, stock, opus, better) in [
        ("pennyshaver", 1, false, true),
        ("pennyshaver", 0, false, false),
        ("pennyshaver", 1, true, false),
        ("zona_sul_shipping", 2, false, false),
    ] {
        let mut rig = vec![json!({"id":account,"counters":{"credit":stock}})];
        if opus {
            rig.push(json!("magnum_opus"));
        }
        let mut p = access_position(json!({
            "clicks":2, "runner":{"credits":3,"hand":["sure_gamble","inti","inti","inti"]},
            "rig": rig
        }));
        p.opponent.insert(id("hedge_fund").unwrap(), 3);
        let v = p.observe();
        let s = Seat::new(&v, &p.memory, p.context());
        let bank = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        assert_eq!(s.withdraw_instead(bank).is_some(), better);
        if better {
            assert_eq!(p.step().id, id(account).ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 5);
            assert_eq!(p.step().id, id("sure_gamble").ok());
            settle(&mut p);
            assert_eq!(p.game.runner.credits, 9);
        }
    }
}

#[test]
fn either_shortcut_funds_the_held_payout_regardless_of_the_unseen_order() {
    let mut stack = vec!["easy_mark", "strike_fund"];
    stack.extend(BLANKS);
    for _ in 0..2 {
        let p = bank(&stack, 2);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let ranked = p.pick();
        let search = seat
            .economy_search()
            .expect("opportunity to draw for income");
        assert_eq!(ranked.kind, v.offers[search].kind);
        assert_eq!(ranked.kind, "draw");
        let candidates = seat.remaining_stack().unwrap();
        // Resolve both actual observations with both starting orders.
        // Only a drawn card enters the bot's hand and changes its plan.
        for name in ["easy_mark", "strike_fund"] {
            let candidate = id(name).unwrap();
            assert_eq!(
                f64::from(candidates[&candidate]) / v.runner.deck as f64,
                0.1
            );
            let mut p = bank(&stack, 2);
            let slot = p
                .game
                .runner
                .deck
                .iter()
                .position(|p| p.id == candidate)
                .unwrap();
            p.game.runner.deck.swap(slot, 0);
            assert_eq!(p.step().kind, "draw");
            settle(&mut p);
            assert_eq!(p.step().id, Some(candidate), "{name}");
            settle(&mut p);
            assert_eq!(p.pick().id, id("sure_gamble").ok());
        }
        stack.reverse();
    }
}

#[test]
fn known_credit_clicks_beat_an_unlikely_or_unnecessary_shortcut() {
    for (cash, events) in [
        (2, vec!["easy_mark"]),
        (3, vec!["easy_mark", "strike_fund"]),
    ] {
        let mut stack = events;
        stack.extend(BLANKS);
        let p = bank(&stack, cash);
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let fallback = v.offers.iter().position(|a| a.kind == "credit").unwrap();
        assert_eq!(seat.economy_search().unwrap_or(fallback), fallback);
    }
}
