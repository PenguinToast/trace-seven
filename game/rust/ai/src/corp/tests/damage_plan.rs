//! Drive actual Corp decisions through the end of the window, checking
//! order and funding as well as the final outcome.
use super::office::{Office, pool};
use crate::{ARCHITECT, Seat};
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
    id,
    observation::Offer,
};

fn setup(bank: i16, tags: u16, grip: usize, hand: &[&str], clicks: u8) -> Office {
    let mut t = Office::standard();
    t.game.corp.clicks = clicks;
    t.game.corp.credits = bank;
    t.game.runner.tags = tags;
    t.own = pool(&[("hedge_fund", 8)]);
    for _ in 0..grip {
        t.add("sure_gamble");
    }
    for p in hand {
        t.add(p);
        *t.own.entry(id(p).unwrap()).or_default() += 1;
    }
    t
}

fn drive(t: &mut Office) -> Vec<Offer> {
    let mut actions = Vec::new();
    for _ in 0..65 {
        if t.game.winner.is_some() || t.game.active != Corp || t.game.phase == Phase::End {
            return actions;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap();
            continue;
        }
        if t.game.side == Runner {
            let menu = t.game.actions();
            let pick = menu
                .iter()
                .position(|a| *a == Action::Continue)
                .unwrap_or(0);
            t.apply(menu[pick].clone());
        } else {
            let act = t.game.phase == Phase::Action;
            let chosen = t.step();

            if act && chosen.kind != "end-turn" {
                actions.push(chosen);
            }
        }
    }
    panic!("no end to turn: {:?}", names(&actions));
}
fn names(actions: &[Offer]) -> Vec<&str> {
    actions
        .iter()
        .map(|a| a.id.map_or(a.kind, |id| id.name()))
        .collect()
}
fn turn(t: &mut Office) -> Vec<String> {
    names(&drive(t)).into_iter().map(str::to_owned).collect()
}

// damagePlan:75
#[test]
fn take_two_credits_before_playing_the_lethal_operation() {
    let mut t = setup(
        1,
        2,
        3,
        &["hedge_fund", "fujii_asset_retrieval", "end_of_the_line"],
        3,
    );
    assert_eq!(turn(&mut t), ["credit", "credit", "end_of_the_line"]);
    assert_eq!(t.game.winner, Some(Corp));
}

// damagePlan:105
#[test]
fn a_tag_can_power_the_first_hit_but_cannot_be_spent_twice() {
    let mut t = setup(4, 1, 4, &["mindscaping", "end_of_the_line"], 3);
    assert_eq!(turn(&mut t), ["credit", "mindscaping", "end_of_the_line"]);
    assert_eq!(t.game.winner, Some(Corp));
    let mut other = setup(5, 1, 4, &["end_of_the_line", "end_of_the_line"], 3);
    assert_ne!(turn(&mut other)[0], "credit");
}

// damagePlan:113
#[test]
fn draw_for_an_available_and_affordable_finish_only() {
    for (bank, grip, draw, win) in [
        (3, 3, "end_of_the_line", true),
        (3, 4, "end_of_the_line", false),
        (2, 3, "end_of_the_line", false),
        (3, 3, "hedge_fund", false),
    ] {
        let mut t = setup(bank, 1, grip, &["petty_cash"], 2);
        t.top(draw);
        *t.own.entry(id(draw).unwrap()).or_default() += 1;
        let line = turn(&mut t);
        if win {
            assert_eq!(line, ["draw", "end_of_the_line"]);
            assert_eq!(t.game.winner, Some(Corp));
        } else {
            assert_ne!(line[0], "draw", "{bank} {grip} {draw}");
        }
    }
}

// damagePlan:123
#[test]
fn a_guaranteed_hit_justifies_drawing_past_a_full_hq() {
    for level in [1, ARCHITECT] {
        for doctor in [true, false] {
            let mut t = setup(
                3,
                1,
                3,
                &[
                    "send_a_message",
                    "send_a_message",
                    "send_a_message",
                    "next_big_thing",
                    "next_big_thing",
                ],
                if doctor { 1 } else { 3 },
            );
            t.level = level;
            if level != ARCHITECT {
                t.opponent.clear();
            }
            if doctor {
                t.put("spin_doctor", "new");
            }
            t.game.corp.deck.clear();
            for name in ["end_of_the_line", "end_of_the_line", "oppo_research"] {
                t.top(name);
            }
            t.own = pool(&[
                ("send_a_message", 3),
                ("next_big_thing", 2),
                ("spin_doctor", u16::from(doctor)),
                ("end_of_the_line", 2),
                ("oppo_research", 1),
            ]);
            let actions = drive(&mut t);
            let kinds: Vec<_> = actions.iter().map(|a| a.kind).collect();
            assert_eq!(
                kinds,
                if doctor {
                    vec!["rez", "play"]
                } else {
                    vec!["draw", "draw", "play"]
                },
                "level {level} doctor {doctor}"
            );
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

// damagePlan:156
#[test]
fn known_damage_operations_are_counted_once_and_only_at_their_actual_price() {
    let hit = id("end_of_the_line").unwrap();
    let other = id("oppo_research").unwrap();
    let mut t = setup(6, 2, 5, &[], 3);
    t.game.corp.deck.truncate(3);
    t.own = pool(&[("end_of_the_line", 2), ("oppo_research", 1)]);
    let draw = |t: &Office, rd: &[_], n| {
        let v = t.observe();
        Seat::new(&v, &t.memory, t.context()).winning_damage_draw(rd, n, 2, 0)
    };
    assert!(!draw(&t, &[Some(hit)], 2));
    assert!(draw(&t, &[None, None, Some(other)], 2));
    assert!(!draw(&t, &[None, None, Some(hit)], 2));
    assert!(!draw(&t, &[], 4));
    t.game.corp.credits = 5;
    assert!(!draw(&t, &[], 3));
    t.game.corp.credits = 6;
    t.own.remove(&other);
    assert!(!draw(&t, &[], 3));
    assert!(draw(&t, &[Some(hit), Some(hit)], 2));
}

// damagePlan:179
#[test]
fn hold_the_last_tag_unless_damage_goes_past_the_grip() {
    let hand = ["end_of_the_line", "mindscaping", "mindscaping"];
    let mut t = setup(7, 1, 5, &hand, 3);
    assert_eq!(
        turn(&mut t),
        ["mindscaping", "mindscaping", "end_of_the_line"]
    );
    assert_eq!(t.game.winner, Some(Corp));
    assert!(
        !turn(&mut setup(6, 1, 5, &hand, 2))
            .iter()
            .any(|x| x == "end_of_the_line")
    );
    assert!(
        !turn(&mut setup(3, 1, 4, &["end_of_the_line"], 1))
            .iter()
            .any(|x| x == "end_of_the_line")
    );
    assert_eq!(
        turn(&mut setup(3, 2, 4, &["end_of_the_line"], 1))[0],
        "end_of_the_line"
    );
}

// damagePlan:250
#[test]
fn a_charged_companion_does_not_guarantee_a_second_tag() {
    let mut t = setup(6, 1, 5, &["end_of_the_line", "end_of_the_line"], 1);
    let uid = t.rig("trickster_taka");
    t.game.piece_mut(uid).unwrap().credits = 3;
    t.opponent = pool(&[("trickster_taka", 3)]);
    assert_ne!(turn(&mut t)[0], "end_of_the_line");
}

fn discard(t: &mut Office, name: &str, visible: bool) {
    let mut p = t.copy(name);
    p.faceup = visible;
    t.game.player_mut(p.id.card().side).discard.push(p);
}
fn archive(t: &mut Office, name: &str) {
    discard(t, name, false);
    *t.own.entry(id(name).unwrap()).or_default() += 1;
}

// damagePlan:81
#[test]
fn recover_and_fund_a_measured_response_only_for_a_live_successful_run() {
    for (in_hand, successful) in [(true, true), (false, true), (false, false)] {
        let mut t = setup(9, 0, 3, &[], 3);
        t.game.runner.points = 4;
        t.game.runner.credits = if in_hand { 14 } else { 6 };
        t.game.ran_last_turn = successful;
        t.game.successful_last_turn = successful;
        let mut p = t.copy("the_basalt_spire");
        p.agenda = 1;
        p.faceup = true;
        t.game.corp.points = p.id.card().points.unwrap();
        t.game.corp.scored.push(p);
        if in_hand {
            t.add("measured_response");
        } else {
            discard(&mut t, "measured_response", true);
        }
        t.own = pool(&[
            ("hedge_fund", 8),
            ("the_basalt_spire", 1),
            ("measured_response", 1),
        ]);
        let line = turn(&mut t);
        if successful {
            let mut expected = if in_hand {
                vec!["measured_response", "credit"]
            } else {
                vec![]
            };
            expected.extend(["the_basalt_spire", "measured_response"]);
            assert_eq!(line, expected);
            assert_eq!(t.game.winner, Some(Corp));
        } else {
            assert_eq!(t.game.corp.scored[0].agenda, 1);
        }
    }
}

// damagePlan:189
#[test]
fn terminal_tags_require_a_live_offer_a_reachable_price_and_a_payoff() {
    let oppo = |bank, threat, payoff: bool| {
        let mut t = setup(bank, 0, 0, &["oppo_research", "bladderwort"], 2);
        t.game.trashed_corp_last_turn = true;
        t.game.interference_last_turn = true;
        if threat {
            let mut agenda = t.copy("send_a_message");
            agenda.faceup = true;
            t.game.runner.points = 3;
            t.game.runner.scored.push(agenda);
        }
        if payoff {
            t.add("hypoxia");
            t.own.insert(id("hypoxia").unwrap(), 1);
        }
        let line = turn(&mut t);
        (line[0].clone(), t.game.runner.tags)
    };
    assert_eq!(oppo(6, true, true), ("credit".into(), 4));
    assert_eq!(oppo(6, true, false), ("bladderwort".into(), 2));
    assert_ne!(oppo(5, true, true).0, "credit");
    assert_ne!(oppo(6, false, true).0, "credit");
}

// damagePlan:209
#[test]
fn choose_the_agenda_damage_tie_break_only_if_the_asset_is_affordable() {
    for bank in [6, 5] {
        let mut t = setup(bank, 0, 1, &["see_how_they_run", "longevity_serum"], 3);
        t.identity("au_co_the_gold_standard_in_clones");
        let target = t
            .game
            .corp
            .hand
            .iter()
            .find(|p| p.id.name() == "see_how_they_run")
            .unwrap()
            .uid;
        for name in ["moon_pool", "phat_gioan_baotixita"] {
            t.put(name, "new");
            t.own.insert(id(name).unwrap(), 1);
        }
        archive(&mut t, "fujii_asset_retrieval");
        archive(&mut t, "false_lead");
        let line = turn(&mut t);
        assert_eq!(t.scored(target), bank == 6, "bank {bank}: {line:?}");
        assert_eq!(
            t.game.winner == Some(Corp),
            bank == 6,
            "bank {bank}: {line:?}"
        );
    }
}

// damagePlan:229
#[test]
fn the_shrunken_grip_must_leave_an_affordable_score_after_the_hit() {
    let line = |bank, clicks| {
        let mut t = setup(
            bank,
            1,
            5,
            &["end_of_the_line", "blood_in_the_water"],
            clicks,
        );
        let asset = t.put("phat_gioan_baotixita", "new");
        t.own.insert(id("phat_gioan_baotixita").unwrap(), 1);
        t.game.piece_mut(asset).unwrap().power = 1;
        let view = t.observe();
        let seat = Seat::new(&view, &t.memory, t.context());
        let agenda = seat
            .hand
            .iter()
            .find(|p| p.id == id("blood_in_the_water").ok())
            .unwrap();
        assert_eq!(agenda.advancement, Some(5));
        assert_eq!(
            seat.projected_requirement(agenda, seat.agenda_stats(1)),
            Some(1)
        );
        (turn(&mut t), t.game.winner)
    };
    let (moves, winner) = line(5, 3);
    assert_eq!(&moves[..2], ["end_of_the_line", "blood_in_the_water"]);
    assert_eq!(winner, Some(Corp));
    assert_ne!(line(4, 3).0[0], "end_of_the_line");
    assert_ne!(line(5, 2).0[0], "end_of_the_line");
}

// damagePlan:263
#[test]
fn the_terminal_follow_up_must_force_more_draws_and_clears_than_available_clicks() {
    let first = |live, bank, scarring, discarded, plasticity, badge| {
        let mut t = setup(
            bank,
            1,
            5,
            &["end_of_the_line", "end_of_the_line", "oppo_research"],
            2,
        );
        t.game.trashed_corp_last_turn = live;
        t.game.interference_last_turn = live;
        if plasticity {
            t.rig("verbal_plasticity");
        }
        if badge {
            let uid = t.rig("solidarity_badge");
            t.game.piece_mut(uid).unwrap().power = 1;
        }
        for _ in 0..discarded {
            discard(&mut t, "steelskin_scarring", true);
        }
        t.opponent = pool(&[("steelskin_scarring", scarring), ("verbal_plasticity", 2)]);
        turn(&mut t)
    };
    assert_ne!(first(true, 6, 3, 0, false, false)[0], "end_of_the_line");
    assert_eq!(first(true, 6, 3, 3, false, false)[0], "end_of_the_line");
    assert_ne!(first(true, 6, 1, 0, true, false)[0], "end_of_the_line");
    assert_ne!(first(true, 6, 0, 0, false, true)[0], "end_of_the_line");
    assert_eq!(
        &first(true, 6, 0, 0, false, false)[..2],
        ["end_of_the_line", "oppo_research"]
    );
    assert_ne!(first(false, 6, 0, 0, false, false)[0], "end_of_the_line");
    assert_ne!(first(true, 5, 0, 0, false, false)[0], "end_of_the_line");
}

// damagePlan:48
#[test]
fn fetch_a_second_hit_and_keep_both_through_discard_for_the_next_tagged_turn() {
    let hand = [
        "end_of_the_line",
        "send_a_message",
        "send_a_message",
        "oppo_research",
        "bigger_picture",
    ];
    let mut t = setup(30, 0, 0, &hand, 3);
    t.live("gaslight", "new");
    t.top("public_trail");
    let second = t.top("end_of_the_line");
    t.own = pool(&[
        ("end_of_the_line", 2),
        ("oppo_research", 3),
        ("gaslight", 2),
        ("send_a_message", 3),
        ("public_trail", 1),
    ]);
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    let mut chosen = false;
    for _ in 0..80 {
        if t.game.phase == Phase::Action
            || (t.game.phase == Phase::Response && t.game.can_combine())
        {
            if t.game.can_combine() {
                t.game.combine().unwrap();
            }
            break;
        }
        if t.game.side == Corp {
            let pick = t.step();

            chosen |= pick.id == id("end_of_the_line").ok();
        } else {
            t.pass();
        }
    }
    assert!(chosen && t.game.corp.hand.iter().any(|c| c.uid == second));
    // The source test emits turn-start triggers alone, without resolving
    // the mandatory draw. Exclude precisely that extra card at discard.
    assert_eq!(t.game.corp.hand.len(), 7);
    let draw = t.game.corp.hand.pop().unwrap();
    assert_ne!(draw.uid, second);
    t.game.corp.deck.insert(0, draw);
    t.game.corp.clicks = 0;
    t.apply(Action::EndTurn);
    for _ in 0..80 {
        if t.game.active == Runner {
            break;
        }
        if t.game.side == Corp {
            t.step();
        } else {
            t.pass();
        }
    }
    assert_eq!(t.game.active, Runner);
    for name in ["end_of_the_line", "send_a_message"] {
        assert_eq!(
            t.game
                .corp
                .hand
                .iter()
                .filter(|c| c.id.name() == name)
                .count(),
            2
        );
    }
    t.game.side = Corp;
    t.game.active = Corp;
    t.game.phase = Phase::Action;
    t.game.corp.clicks = 3;
    t.game.corp.credits = 5;
    t.game.runner.tags = 2;
    for _ in 0..5 {
        t.add("sure_gamble");
    }
    t.memory = Default::default();
    t.own = pool(&[
        ("hedge_fund", 8),
        ("end_of_the_line", 2),
        ("send_a_message", 2),
        ("oppo_research", 1),
        ("bigger_picture", 1),
    ]);
    drive(&mut t);
    assert_eq!(t.game.winner, Some(Corp));
}
