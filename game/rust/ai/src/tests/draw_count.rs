//! Draw limits depend on the public game point and the registered deck,
//! even when a full HQ would normally discourage drawing.
use super::{pilot::Pilot, *};
use serde_json::json;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    id,
};

fn answer(p: &mut Pilot) -> Offer {
    let mut v = p.observe();
    assert_eq!(v.side, Corp);
    let choice = decide(&v, &Memory::default(), p.context()).unwrap();
    p.apply(p.game.actions()[choice.index].clone());
    v.offers.swap_remove(choice.index)
}

#[test]
fn score_a_winning_bonus_from_hand_or_draw_past_a_full_hq_only_if_still_available() {
    for zone in ["deck", "hand", "discard"] {
        let mut deck = vec!["hedge_fund"; 8];
        let mut hand = vec![];
        let mut discard = vec![];
        match zone {
            "deck" => deck.insert(0, "greenmail"),
            "hand" => hand.push("greenmail"),
            _ => discard.push("greenmail"),
        }
        hand.resize(5, "hedge_fund");
        let hedge = if zone == "hand" { 12 } else { 13 };
        let mut p = Pilot::open(json!({"side":"corp","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":deck,"hand":hand,"discard":discard,"scored":["send_a_message"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
            "servers":[{"id":"remote1","root":[{"id":"kingmaking","counters":{"advancement":5}}]}]}));
        p.game.goal = 6;
        p.own = List::from([
            (id("kingmaking").unwrap(), 1),
            (id("send_a_message").unwrap(), 1),
            (id("greenmail").unwrap(), 1),
            (id("hedge_fund").unwrap(), hedge),
        ]);
        p.practice = true;
        p.opponent = List::from([(id("sure_gamble").unwrap(), 8)]);
        if p.game.can_combine() {
            p.game.combine().unwrap();
        }
        let before = p.game.corp.deck.len();
        let source = p
            .game
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .next()
            .unwrap()
            .uid;
        assert!(
            p.game.actions().contains(&Action::Score(source)),
            "opening {:?}",
            p.game.actions()
        );
        p.apply(Action::Score(source));
        let mut decisions = Vec::new();
        for _ in 0..8 {
            if p.game.winner.is_some() || p.game.phase == Phase::Action {
                break;
            }
            if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else {
                decisions.push(answer(&mut p));
            }
        }
        assert_eq!(
            before - p.game.corp.deck.len(),
            if zone == "deck" { 3 } else { 0 },
            "{zone} {decisions:?}"
        );
        let win = zone != "discard";
        assert_eq!(p.game.winner, win.then_some(Corp), "{zone} {decisions:?}");
        assert_eq!(
            p.game
                .corp
                .scored
                .iter()
                .any(|c| c.id.name() == "greenmail"),
            win
        );
    }
}

#[test]
fn dilute_an_agenda_before_an_hq_breach_without_risking_the_mandatory_draw() {
    for (hand, deck, size, want) in [
        ("hedge_fund", "greenmail", 3, 0),
        ("greenmail", "hedge_fund", 3, 2),
        ("greenmail", "hedge_fund", 2, 1),
        ("greenmail", "hedge_fund", 1, 0),
    ] {
        let mut p = Pilot::open(json!({"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":30,"deck":vec![deck;size],"hand":[hand]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8],"hand":["diesel","diesel"]},
            "servers":[{"id":"hq","ice":["vampyronassa"]}]}));
        p.own = List::from([
            (id("vampyronassa").unwrap(), 1),
            (id(hand).unwrap(), 1),
            (id(deck).unwrap(), size as u16),
        ]);
        p.practice = true;
        p.opponent = List::from([(id("sure_gamble").unwrap(), 8)]);
        p.until_action();
        p.apply(Action::Run("hq".into()));
        for _ in 0..25 {
            if p.game.side == Corp && p.game.phase == Phase::Choice {
                break;
            }
            assert!(p.game.side == Runner || p.game.actions().contains(&Action::Continue));
            p.pass();
        }
        let decision = answer(&mut p);
        assert_eq!(
            size - p.game.corp.deck.len(),
            want,
            "{deck} {size} {decision:?}"
        );
    }
}
