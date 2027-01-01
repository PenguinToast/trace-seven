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
        .map(|a| a.id.map_or(a.kind.key(), |id| id.name()))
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
        t.game.last_runner.attempted = successful;
        t.game
            .last_runner
            .successful
            .ensure_total(usize::from(successful));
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
        t.game.last_runner.trashed_corp = true;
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
        t.game.last_runner.trashed_corp = live;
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

#[test]
fn keep_both_tags_until_the_second_hit_is_ready() {
    let mut t = setup(9, 2, 4, &["end_of_the_line"], 1);
    let held = t.game.corp.hand[0].uid;
    *t.own.get_mut(&id("end_of_the_line").unwrap()).unwrap() += 1;
    let second = t.top("end_of_the_line");
    t.turn(1);
    assert!(t.in_hq(held));
    assert_eq!(t.game.runner.tags, 2);
    t.next_turn();
    if !t.in_hq(second) {
        t.apply(Action::Draw);
        t.settle();
    }
    t.turn(2);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn bank_the_one_tag_trace_for_two_qualifying_hits() {
    let mut t = setup(10, 0, 5, &["sea_source", "scorched_earth"], 2);
    t.game.last_runner.successful.ensure_total(1);
    t.game.runner.credits = 0;
    let tag = t.game.corp.hand[1].uid;
    *t.own.get_mut(&id("scorched_earth").unwrap()).unwrap() += 1;
    t.turn(2);
    assert!(t.in_hq(tag));
    t.next_turn();
    t.add("scorched_earth");
    t.turn(3);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn the_pair_must_exhaust_prevention_before_it_can_exceed_the_grip() {
    for (armor, bank, lethal) in [(4, 10, false), (3, 9, false), (3, 10, true)] {
        let mut t = setup(
            bank,
            0,
            4,
            &["measured_response", "measured_response", "hedge_fund"],
            2,
        );
        t.game.last_runner.successful.ensure_total(1);
        t.game.runner.points = 4;
        t.game.runner.credits = 0;
        let plate = t.rig("plascrete_carapace");
        t.game.piece_mut(plate).unwrap().power = armor;
        assert_eq!(
            t.pick().id == id("measured_response").ok(),
            lethal,
            "{armor}, {bank}"
        );
        if lethal {
            t.turn(2);
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn a_prevented_attempt_still_exhausts_first_hit_protection() {
    let mut t = setup(7, 0, 0, &["neural_emp", "neural_emp"], 2);
    t.rig("net_shield");
    t.game.last_runner.attempted = true;
    t.game.runner.credits = 2;
    t.choose(|a| a.kind == "play" && a.id == id("neural_emp").ok());
    t.apply(Action::Answer(true));
    t.settle();
    assert_eq!(t.game.runner.credits, 1);
    assert!(t.game.winner.is_none());
    assert!(!t.observe().corp.net_selection_used);
    assert_eq!(t.pick().id, id("neural_emp").ok());
    t.act();
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn count_the_credit_defense_once_across_repeated_net_hits() {
    for (funds, grip, win) in [(2, 1, true), (3, 1, false), (3, 0, true), (6, 0, false)] {
        let mut t = setup(7, 0, grip, &["neural_emp", "neural_emp", "hedge_fund"], 2);
        t.rig("feedback_filter");
        t.game.last_runner.attempted = true;
        t.game.runner.credits = funds;
        assert_eq!(t.pick().id == id("neural_emp").ok(), win, "{funds}, {grip}");
    }
}

#[test]
fn mix_a_post_run_hit_only_if_the_runner_cannot_buy_it_off() {
    for (success, threat, cash, armor, lethal) in [
        (true, 4, 7, 2, true),
        (false, 4, 7, 2, false),
        (true, 3, 7, 2, false),
        (true, 4, 8, 2, false),
        (true, 4, 7, 3, false),
    ] {
        let mut t = setup(
            8,
            1,
            5,
            &["end_of_the_line", "measured_response", "hedge_fund"],
            2,
        );
        t.game
            .last_runner
            .successful
            .ensure_total(usize::from(success));
        t.game.runner.points = threat;
        t.game.runner.credits = cash;
        let plate = t.rig("plascrete_carapace");
        t.game.piece_mut(plate).unwrap().power = armor;
        let choice = t.pick().id;
        let attack = [id("measured_response").ok(), id("end_of_the_line").ok()].contains(&choice);
        assert_eq!(
            attack, lethal,
            "{success} {threat} {cash} {armor} {choice:?}"
        );
        if lethal {
            t.turn(2);
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn a_differently_named_hit_can_exploit_the_second_tag() {
    for (next, spent, bank) in [
        ("high_profile_target", false, true),
        ("end_of_the_line", true, false),
        ("send_a_message", false, false),
    ] {
        let mut t = setup(10, 2, 5, &["end_of_the_line"], 1);
        if spent {
            archive(&mut t, next)
        } else {
            t.top(next);
            *t.own.entry(id(next).unwrap()).or_default() += 1;
        }
        let original = t.game.corp.hand[0].uid;
        t.turn(1);
        assert_eq!(t.in_hq(original), bank, "{next}, spent {spent}");
        if bank {
            t.next_turn();
            if !t.game.corp.hand.iter().any(|p| p.id.name() == next) {
                t.apply(Action::Draw);
                t.settle();
            }
            t.turn(2);
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn release_a_start_hit_when_the_paid_follow_up_survives_defenses() {
    for (tags, bank, runner, armor, win) in [
        (1, 7, 2, 0, true),
        (0, 7, 2, 0, false),
        (1, 7, 3, 0, false),
        (1, 7, 2, 1, false),
        (1, 0, 2, 0, false),
    ] {
        let mut t = setup(bank, tags, 5, &["end_of_the_line"], 3);
        t.rig("feedback_filter");
        if armor > 0 {
            let plate = t.rig("plascrete_carapace");
            t.game.piece_mut(plate).unwrap().power = armor;
        }
        t.game.runner.credits = runner;
        t.put("reaper_function", "new");
        super::turn_assets::start(&mut t);
        assert_eq!(
            t.game.runner.hand.len(),
            if win { 3 } else { 5 },
            "{tags}, {bank}, {runner}, {armor}"
        );
        if win {
            t.turn(3);
            assert_eq!(t.game.winner, Some(Corp));
        }
    }
}

#[test]
fn combine_distinct_upkeep_sources_after_visible_net_prevention() {
    for (assets, grip, bank, win) in [
        (1, 2, 2, false),
        (2, 3, 2, true),
        (2, 3, 3, false),
        (3, 5, 2, true),
    ] {
        let mut t = setup(15, 0, grip, &[], 3);
        t.rig("feedback_filter");
        t.game.runner.credits = bank;
        for _ in 0..assets {
            t.put("reaper_function", "new");
        }
        t.game.reopen_response(Runner).unwrap();
        t.game.phase = Phase::Start;
        t.settle();
        assert_eq!(t.game.winner == Some(Corp), win, "{assets} {grip} {bank}");
        if !win {
            assert_eq!(t.game.runner.hand.len(), grip);
        }
    }
}

#[test]
fn scored_damage_bonus_changes_the_hit_but_not_the_buyout() {
    for (cash, win) in [(7, true), (8, false)] {
        let mut t = setup(5, 0, 4, &["measured_response", "hedge_fund"], 1);
        let mut agenda = t.copy("the_cleaners");
        agenda.faceup = true;
        agenda.score_value = agenda.id.card().points;
        t.game.corp.points = agenda.score_value.unwrap();
        t.game.corp.scored.push(agenda);
        t.game.last_runner.successful.ensure_total(1);
        t.game.runner.points = 4;
        t.game.runner.credits = cash;
        assert_eq!(t.pick().id == id("measured_response").ok(), win);
        t.turn(1);
        assert_eq!(t.game.winner == Some(Corp), win);
    }
}

#[test]
fn upkeep_armor_only_stops_the_matching_kind() {
    for (power, win) in [(1, true), (2, false)] {
        let mut t = setup(15, 0, 3, &[], 3);
        let plate = t.rig("plascrete_carapace");
        t.game.piece_mut(plate).unwrap().power = power;
        let scaled = t.put("clearinghouse", "new");
        t.game.piece_mut(scaled).unwrap().advancement = 3;
        t.put("reaper_function", "new");
        t.game.reopen_response(Runner).unwrap();
        t.game.phase = Phase::Start;
        t.settle();
        assert_eq!(t.game.winner == Some(Corp), win);
        if !win {
            assert_eq!(t.game.runner.hand.len(), 3);
        }
    }
}

#[test]
fn a_known_draw_completes_the_post_run_pair_only_while_its_window_is_live() {
    let response = id("measured_response").unwrap();
    for (success, cash, grip, funded, win) in [
        (true, 7, 5, 10, true),
        (true, 8, 5, 10, false),
        (false, 7, 5, 10, false),
        (true, 7, 5, 9, false),
        (true, 8, 3, 10, true),
        (true, 16, 3, 10, false),
        (true, 8, 3, 9, false),
    ] {
        let mut t = setup(funded, 0, grip, &["measured_response"], 3);
        t.game
            .last_runner
            .successful
            .ensure_total(usize::from(success));
        t.game.runner.points = 4;
        t.game.runner.credits = cash;
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        assert_eq!(seat.winning_damage_draw(&[Some(response)], 1, 2, 0), win);
        assert!(!seat.winning_damage_draw(&[None], 1, 2, 0));
    }
}

#[test]
fn a_survivable_response_forces_a_costly_buyout_only_without_armor() {
    for protected in [false, true] {
        let mut t = setup(13, 0, 3, &["measured_response", "petty_cash"], 3);
        t.game.runner.points = 4;
        t.game.runner.credits = 13;
        t.game.last_runner.successful.ensure_total(1);
        if protected {
            t.rig("paparazzi");
        }
        assert_eq!(t.pick().id == id("measured_response").ok(), !protected);
    }
}

#[test]
fn withdraw_the_missing_cash_before_playing_and_recovering_the_same_hit() {
    let mut t = setup(7, 0, 3, &["measured_response"], 3);
    t.game.runner.points = 4;
    t.game.runner.credits = 14;
    t.game.last_runner.attempted = true;
    t.game.last_runner.successful.ensure_total(1);
    let mut score = t.copy("the_basalt_spire");
    score.agenda = 1;
    score.faceup = true;
    t.game.corp.points = score.id.card().points.unwrap();
    t.game.corp.scored.push(score);
    let mine = t.live("regolith_mining_license", "new");
    t.game.piece_mut(mine).unwrap().credits = 9;
    let line = turn(&mut t);
    assert_eq!(
        line,
        [
            "regolith_mining_license",
            "measured_response",
            "the_basalt_spire",
            "measured_response"
        ]
    );
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn a_new_score_observer_discounts_the_second_score_and_fires_twice() {
    for grip in [1, 2] {
        let mut t = setup(1, 0, grip, &[], 1);
        t.identity("haas_bioroid_precision_design");
        let plain = t.put("priority_requisition", "new");
        let discount = t.put("ontological_dependence", "new");
        let salvo = t.put("salvo_testing", "new");
        for (uid, n) in [(plain, 4), (discount, 3), (salvo, 4)] {
            t.game.piece_mut(uid).unwrap().advancement = n;
        }
        assert_eq!(t.pick().card, t.handle(salvo));
        drive(&mut t);
        assert!(t.scored(salvo) && t.scored(discount));
        assert_eq!(t.game.winner == Some(Corp), grip == 1);
    }
}

#[test]
fn score_observers_include_each_scored_copy_and_the_incoming_agenda() {
    let mut t = setup(1, 0, 1, &[], 1);
    t.identity("haas_bioroid_precision_design");
    let first = t.copy("salvo_testing");
    t.game.corp.scored.push(first);
    let next = t.put("salvo_testing", "new");
    t.game.piece_mut(next).unwrap().advancement = 4;
    let mut v = t.observe();
    let lethal = |v: &trace7_rules::observation::Observation| {
        let seat = Seat::new(v, &t.memory, t.context());
        seat.lethal_score(
            &v.servers
                .iter()
                .find(|s| s.id == t.site(next))
                .unwrap()
                .root[0],
        )
    };
    assert!(lethal(&v));
    v.corp.scored[0].suppressed = true;
    assert!(!lethal(&v));
    drive(&mut t);
    assert_eq!(t.game.winner, Some(Corp));
}

#[test]
fn a_funded_outer_stop_can_prepare_the_five_advance_damage_agenda() {
    let mut t = setup(7, 0, 3, &["afshar", "salvo_testing"], 3);
    t.identity("haas_bioroid_precision_design");
    t.rig("principia");
    t.live("enigma", "rd");
    t.live("enigma", "hq");
    t.live("palisade", "new");
    let view = t.observe();
    let pilot = Seat::new(&view, &t.memory, t.context());
    let room = pilot.server("remote1");
    let ice = pilot
        .hand
        .iter()
        .find(|p| p.id == Some(id("afshar").unwrap()))
        .unwrap();
    let reserve = pilot.secure_install(ice, room, 7, 1);
    assert!(reserve.is_some_and(|x| x > 9.), "{reserve:?}");
    let goal = t
        .game
        .corp
        .hand
        .iter()
        .find(|p| p.id == id("salvo_testing").unwrap())
        .unwrap()
        .uid;
    t.ai_both_until(110, |t| t.scored(goal));
    assert!(t.scored(goal));
}
