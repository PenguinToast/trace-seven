//! No operation may spend the mandatory draws reserved for future
//! scoring turns. Winning an agenda ends the game before its draw text.
use super::office::*;
use trace7_rules::{Action, Phase, Side::Corp};

fn late(draws: usize) -> Office {
    let mut t = Office::standard();
    t.game.corp.deck.truncate(draws);
    t
}

#[test]
fn a_free_operation_is_still_unsafe_if_its_draws_exhaust_rd() {
    let mut t = late(3);
    let install = t.add("top_down_solutions");
    assert_eq!(t.pick().card, t.handle(install));
    t.add("sudden_commandment");
    t.choose(|a| a.id.is_some_and(|id| id.name() == "sudden_commandment"));
    t.settle();
    assert!(t.in_hq(install));
    assert_eq!(t.game.corp.deck.len(), 1);
    assert_ne!(t.pick().card, t.handle(install));
}

#[test]
fn winning_midnight_scores_before_the_compulsory_draw() {
    let mut t = late(2);
    let arc = t.put("midnight_3_arcology", "new");
    t.game.piece_mut(arc).unwrap().advancement = 4;
    assert_ne!(t.pick().kind, "score");
    for _ in 0..2 {
        let mut p = t.copy("offworld_office");
        p.faceup = true;
        t.game.corp.points += p.id.card().points.unwrap();
        t.game.corp.scored.push(p);
    }
    assert_eq!(t.pick().kind, "score");
    t.apply(Action::Score(arc));
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn score_the_small_agenda_first_to_make_midnight_safe() {
    for pair in [false, true] {
        let mut t = late(2);
        t.identity("haas_bioroid_precision_design");
        let mid = t.put("midnight_3_arcology", "new");
        if pair {
            t.game.piece_mut(mid).unwrap().advancement = 4;
        }
        t.put("bran_1_0", "remote1");
        let small = t.add("elivagar_bifurcation");
        t.game.corp.credits = 2;
        t.game.corp.points = t.game.goal - if pair { 3 } else { 1 };
        t.game.phase = Phase::Start;
        t.settle();
        for _ in 0..10 {
            if t.game.winner.is_some() {
                break;
            }
            assert_eq!(t.game.side, Corp);
            t.step();
            if t.game.phase == Phase::Response && t.game.can_combine() {
                t.game.combine().unwrap();
            }
        }
        assert_eq!(t.game.winner, Some(Corp));
        assert!(t.scored(small));
        assert_eq!(t.scored(mid), pair);
    }
}

#[test]
fn humanoid_resources_reserves_enough_draws_for_the_points_in_hq() {
    let mut t = late(4);
    let asset = t.live("humanoid_resources", "new");
    t.add("send_a_message");
    t.add("send_a_message");
    assert_ne!(t.pick().card, t.handle(asset));
    for _ in 0..4 {
        t.top("hedge_fund");
    }
    assert_eq!(t.pick().card, t.handle(asset));
}

#[test]
fn mindscaping_keeps_the_damage_mode_when_the_draw_would_lose() {
    let mut t = late(1);
    let card = t.add("mindscaping");
    assert_ne!(t.pick().card, t.handle(card));
    t.game.runner.tags = 1;
    t.add("sure_gamble");
    t.add("sure_gamble");
    assert_eq!(t.pick().card, t.handle(card));
    t.act();
    assert_eq!(t.game.runner.hand.len(), 1);
    assert_eq!(t.game.corp.deck.len(), 1);
}

#[test]
fn start_two_three_point_scores_only_when_time_and_funding_require_it() {
    let mut t = Office::listed(&[("marjanah", 1), ("sure_gamble", 8)]);
    t.game.turn = 17;
    t.game.corp.points = t.game.goal - 6;
    t.game.runner.points = t.game.goal - 1;
    let wall = t.live("palisade", "new");
    t.rig("marjanah");
    t.add("superconducting_hub");
    t.add("melies_city_luxury_line");
    t.add("melies_city_luxury_line");
    let choose = |t: &Office, draws: i64, credits: i64| {
        let mut view = t.observe();
        view.corp.deck = draws;
        view.corp.credits = credits;
        let next = crate::decide(&view, &Default::default(), t.context()).unwrap();
        view.offers.swap_remove(next.index)
    };
    let site = Some(t.site(wall));
    assert_ne!(choose(&t, 5, 15).server, site);
    assert_ne!(choose(&t, 4, 4).server, site);
    let imminent = choose(&t, 4, 15);
    assert_eq!(imminent.id.unwrap().name(), "melies_city_luxury_line");
    assert_eq!(imminent.server, site);
    t.game.corp.points = t.game.goal - 3;
    assert_ne!(choose(&t, 4, 15).server, site);
}
