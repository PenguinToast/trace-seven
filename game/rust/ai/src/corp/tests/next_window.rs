//! After a score, compare the cost of defending R&D immediately with
//! the expected exposure until the next scoring window.
use super::{
    office::*,
    secure::{corp_turn, run},
};
use trace7_rules::{Side::Corp, Uid, id};

struct After {
    t: Office,
    room: String,
    second: Uid,
    ice: Uid,
}

fn after_offworld(conduit: bool, match_point: bool, seamless: bool, extra: &[&str]) -> After {
    let mut t = Office::listed(&[("sure_gamble", 8), ("conduit", u16::from(conduit))]);
    t.game.turn = 4;
    t.game.runner.credits = 4;
    let first_wall = t.live("palisade", "new");
    let room = t.site(first_wall);
    t.live("palisade", "hq");
    if conduit {
        let c = t.rig("conduit");
        t.game.piece_mut(c).unwrap().virus = 2;
    }
    let first = t.put("offworld_office", &room);
    t.game.piece_mut(first).unwrap().advancement = 4;
    t.game.corp.credits = 0;
    if match_point {
        t.game.corp.points = t.game.goal - 4;
    }
    let second = t.add("project_ingatan");
    let ice = t.add("palisade");
    t.top("offworld_office");
    t.game.corp.deck.reverse();
    t.own = pool(&[
        ("hedge_fund", 8),
        ("offworld_office", 2),
        ("palisade", 3),
        ("project_ingatan", 1),
        ("seamless_launch", u16::from(seamless)),
    ]);
    if seamless {
        t.add("seamless_launch");
    }
    for &print in extra {
        t.top(print);
        *t.own.entry(id(print).unwrap()).or_default() += 1;
    }
    t.turn(1);
    assert!(t.scored(first));
    After {
        t,
        room,
        second,
        ice,
    }
}

#[test]
fn stop_repeated_conduit_accesses_and_still_pay_for_the_follow_up() {
    let After {
        mut t,
        room,
        second,
        ice,
    } = after_offworld(true, false, false, &[]);
    assert_eq!(t.site(ice), "rd");
    assert!(t.in_hq(second));
    run(&mut t, "rd");
    assert!(t.piece(ice).rezzed);
    corp_turn(&mut t, true);
    assert_eq!(t.site(second), room);
    corp_turn(&mut t, true);
    assert!(t.scored(second));
}

#[test]
fn keep_the_faster_score_against_single_accesses_or_when_it_wins_despite_conduit() {
    for closing in [false, true] {
        let After {
            mut t,
            room,
            second,
            ..
        } = after_offworld(closing, closing, false, &[]);
        assert_eq!(t.site(second), room);
        corp_turn(&mut t, true);
        if closing {
            assert_eq!(t.game.winner, Some(Corp));
        } else {
            assert!(t.scored(second));
        }
    }
}

#[test]
fn delay_defending_rd_only_if_a_click_remains_on_the_scoring_turn() {
    let extra = ["offworld_office", "send_a_message", "end_of_the_line"];
    let basic = after_offworld(false, false, false, &extra);
    assert_eq!(basic.t.site(basic.ice), "rd");
    assert!(basic.t.in_hq(basic.second));

    let After {
        mut t,
        room,
        second,
        ice,
    } = after_offworld(false, false, true, &extra);
    assert_eq!(t.site(second), room);
    assert!(t.in_hq(ice));
    corp_turn(&mut t, true);
    assert!(t.scored(second));
    assert_eq!(t.site(ice), "rd");
    run(&mut t, "rd");
    assert!(t.piece(ice).rezzed);
}

#[test]
fn bank_before_giving_a_runner_two_chances_to_fetch_a_decoder() {
    let mut t = Office::listed(&[
        ("sure_gamble", 20),
        ("self_modifying_code", 1),
        ("euler", 1),
    ]);
    t.identity("haas_bioroid_precision_design");
    t.game.runner.identity.id = id("magdalene_keino_chemutai_cryptarchitect").unwrap();
    t.game.turn = 3;
    t.game.corp.clicks = 1;
    t.game.runner.credits = 18;
    let wall = t.live("sleipnir", "new");
    let room = t.site(wall);
    t.put("drafter", "hq");
    t.put("drafter", "rd");
    let prize = t.copy("melies_city_luxury_line");
    t.game.corp.points = prize.id.card().points.unwrap();
    t.game.corp.scored.push(prize);
    for name in [
        "let_them_dream",
        "let_them_dream",
        "seamless_launch",
        "manegarm_skunkworks",
    ] {
        t.add(name);
    }
    for _ in 0..2 {
        t.top("midnight_3_arcology");
    }
    for _ in 0..8 {
        t.top("sure_gamble");
    }
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    t.top("self_modifying_code");
    t.top("euler");
    t.own = pool(&[
        ("hedge_fund", 8),
        ("sleipnir", 1),
        ("drafter", 2),
        ("melies_city_luxury_line", 1),
        ("let_them_dream", 2),
        ("seamless_launch", 1),
        ("manegarm_skunkworks", 1),
        ("midnight_3_arcology", 2),
    ]);
    t.game.corp.credits = 0;
    assert_eq!(t.pick().kind, "credit");
    t.game.corp.credits = 3;
    let choice = t.pick();
    assert_eq!(choice.id, Some(id("let_them_dream").unwrap()));
    assert_eq!(choice.server, Some(room));
}
