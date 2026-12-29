//! The same public observation supports every hypothetical branch. Its
//! hidden order and physical handles never enter the decision.
use super::*;
use crate::runner::fixtures::{actions::access_position, listed};
use serde_json::{Value, json};

struct Table {
    v: Observation,
    m: Memory,
    list: List,
}
const A: &str = "remote1";
const B: &str = "remote2";
const ARCH: &str = "archives";
const RD: &str = "rd";
const HQ: &str = "hq";
const PE: &str = "jinteki_personal_evolution";

fn setup(board: Value, pool: Value, need: i64) -> Table {
    let p = access_position(board);
    let mut v = p.observe();
    v.runner.points = v.runner.goal - need;
    let m = p.memory.observed(&v);
    Table {
        v,
        m,
        list: serde_json::from_value(pool).unwrap(),
    }
}
impl Table {
    fn face(&mut self, site: &str, card: &str) {
        self.v
            .servers
            .iter_mut()
            .find(|s| s.id == site)
            .unwrap()
            .root[0]
            .id = Some(print(card));
        self.m = self.m.observed(&self.v);
    }
    fn seat(&self) -> Seat<'_> {
        Seat::new(&self.v, &self.m, listed(&self.list))
    }
    fn goal(&self, site: &str) -> Goal<'_> {
        let s = self.seat();
        let target = self.v.servers.iter().find(|r| r.id == site).unwrap();
        s.breach_goal(target, 1).unwrap()
    }
    fn assess(&self, site: &str, cash: i64) -> Evaluation {
        self.goal(site)
            .evaluate(&self.seat(), budget(cash, 2), 0, 4)
    }
}
fn print(id: &str) -> PrintId {
    trace7_rules::id(id).unwrap()
}
fn budget(cash: i64, cards: i64) -> Funding {
    Funding {
        cash,
        cards,
        ..Default::default()
    }
}
fn agenda_probability(g: &Goal<'_>) -> f64 {
    g.samples
        .iter()
        .filter(|r| r.cards.iter().any(|f| f.print.card().kind == Kind::Agenda))
        .map(|r| r.probability)
        .sum()
}

#[test]
fn a_sampled_access_pays_entry_even_if_it_cannot_afford_to_steal() {
    let mut t = setup(
        json!({"corp":{"identity":"gagarin_deep_space_expanding_the_horizon","scored":["utopia_fragment"]},
            "servers":[{"id":A,"root":[{"id":"project_atlas","counters":{"advancement":1}}]}]}),
        json!({"project_atlas":1,"utopia_fragment":1}),
        2,
    );
    for known in [false, true] {
        if known {
            t.face(A, "project_atlas");
        }
        let s = t.seat();
        let goal = t.goal(A);
        assert_eq!(agenda_probability(&goal), 1.);
        for (cash, paid, won) in [
            (0, 0, false),
            (1, 1, false),
            (2, 1, false),
            (3, 3, true),
            (4, 3, true),
        ] {
            let result = settle(&s, goal.site, &goal.samples[0], budget(cash, 2), 1, 0).unwrap();
            assert_eq!((result.breach.funds.cash, result.won), (cash - paid, won));
        }
    }
}

#[test]
fn a_withdrawn_agenda_is_not_a_winning_access_behind_the_remaining_upgrades() {
    let mut t = setup(
        json!({"servers":[{"id":A,"root":["project_atlas",
            {"id":"sansan_city_grid","rezzed":true},
            {"id":"reboot_the_sisters","rezzed":true}]}]}),
        json!({"project_atlas":1,"sansan_city_grid":1,"reboot_the_sisters":1}),
        2,
    );
    t.face(A, "project_atlas");
    let s = t.seat();
    let original = s.server(A);
    assert_eq!(agenda_probability(&t.goal(A)), 1.);
    let mut room = original.clone();
    let remaining = s.after_withdrawal(&room).unwrap();
    let goal = s.breach_goal(&remaining, 1).unwrap();
    assert_eq!(agenda_probability(&goal), 0.);
    assert_eq!(goal.evaluate(&s, budget(20, 5), 3, 0).win, 0.);
    assert_eq!(
        remaining.root.iter().map(|p| p.print()).collect::<Vec<_>>(),
        [
            Some(print("sansan_city_grid")),
            Some(print("reboot_the_sisters"))
        ]
    );
    room.root[2].suppressed = true;
    assert!(s.after_withdrawal(&room).is_none());
    room.root[2].suppressed = false;
    room.root[1].rezzed = false;
    room.root[1].id = None;
    assert!(s.after_withdrawal(&room).is_none());
}

// breachGoals:12
#[test]
fn paying_to_remove_a_score_penalty_wins_while_stealing_under_it_does_not() {
    for board in ["the_board", "reboot_the_board"] {
        let mut t = setup(
            json!({"runner":{"scored":["project_atlas"]},
            "servers":[{"id":A,"root":[{"id":board,"rezzed":true}]},{"id":B,"root":["project_atlas"]}]}),
            json!({"project_atlas":2,(board):1,"hedge_fund":8}),
            2,
        );
        t.face(B, "project_atlas");
        assert_eq!(t.v.runner.goal - t.v.runner.points, 2);
        assert_eq!(t.assess(B, 10).win, 0.);
        assert_eq!(t.assess(A, 10).win, 1.);
        assert_eq!(t.assess(A, 0).win, 0.);
    }
}

// breachGoals:30
#[test]
fn paying_for_the_revealed_trash_prize_still_depends_on_drawing_the_right_copy() {
    for pile in [RD, HQ] {
        let mut t = setup(
            json!({ "corp":{ (if pile==RD{"deck"}else{"hand"}):["chairman_hiro"] }}),
            json!({"chairman_hiro":1,"hedge_fund":8}),
            2,
        );
        let card = &["chairman_hiro"][..];
        let (top, held) = if pile == RD {
            (card, &[][..])
        } else {
            (&[][..], card)
        };
        t.m.knowledge.remember_public(top, held);
        assert_eq!(t.assess(pile, 0).win, 0.);
        assert_eq!(t.assess(pile, 10).win, 1.);
        if pile == HQ {
            t.v.corp.hand_size += 1;
            t.v.corp.deck -= 1;
            assert!(t.assess(pile, 10).win < 1.);
        }
    }
}

// breachGoals:52
#[test]
fn pay_both_the_hand_and_steal_costs_before_a_win_but_skip_retaliation() {
    let mut t = setup(
        json!({"corp":{"identity":PE},
        "servers":[{"id":A,"root":["fetal_ai",{"id":"strongbox","rezzed":true}]}]}),
        json!({"fetal_ai":1,"strongbox":1,"hedge_fund":8}),
        1,
    );
    t.face(A, "fetal_ai");
    let goal = t.goal(A);
    let run = |cards, clicks, temporary| {
        goal.evaluate(
            &t.seat(),
            Funding {
                temporary,
                ..budget(0, cards)
            },
            clicks,
            4,
        )
    };
    assert_eq!(run(2, 1, 2).win, 1.);
    assert_eq!(run(2, 0, 2).win, 0.);
    assert_eq!(run(2, 1, 1).win, 0.);
    assert_eq!(run(1, 1, 2).fatal, 1.);
}

// breachGoals:68
#[test]
fn the_opening_read_retains_ambush_risk_after_a_hypothetical_reveal() {
    let scenario = || {
        setup(
            json!({"corp":{"deck":["project_junebug"]},
        "servers":[{"id":A,"ice":[{"id":"ice_wall","rezzed":false}],
            "root":[{"id":"bellona","counters":{"advancement":2}}]}]}),
            json!({"bellona":1,"project_junebug":1,"ice_wall":1,"hedge_fund":8}),
            1,
        )
    };
    let original = scenario();
    let goal = original.goal(A);
    let test = |t: &Table, cash, hand| goal.evaluate(&t.seat(), budget(cash, hand), 0, 4);
    let first = test(&original, 5, 2);
    assert_eq!(goal.buffer, 4);
    assert!(first.win > 0. && first.win < 1.);
    assert!(!first.safe);
    assert!(test(&original, 5, 4).safe);
    assert_eq!(test(&original, 4, 2).win, 0.);
    let mut revealed = scenario();
    revealed.face(A, "bellona");
    assert_eq!(test(&revealed, 5, 2), first);
}

// breachGoals:91
#[test]
fn only_a_settled_psi_can_certify_the_archives_win() {
    let mut t = setup(json!({}), json!({"the_future_perfect":1,"hedge_fund":8}), 1);
    assert!(t.assess(ARCH, 0).follow_up);
    t.v.corp.discard.push(Seen {
        id: Some(print("the_future_perfect")),
        ..Default::default()
    });
    let disputed = t.assess(ARCH, 0);
    assert_eq!(disputed.win, 0.);
    assert!(!disputed.follow_up);
    t.v.corp.credits = 0;
    assert_eq!(t.assess(ARCH, 0).win, 1.);
}

// breachGoals:108
#[test]
fn a_known_facedown_remote_never_supplies_another_copy_in_rd() {
    let mut p = access_position(json!({"servers":[{"id":A,"root":["bellona"]}]}));
    p.game.server_mut(A).unwrap().root[0].runner_seen = true;
    let v = p.observe();
    let m = p.memory.observed(&v);
    let t = Table {
        v,
        m,
        list: serde_json::from_value(json!({"hedge_fund":8,"bellona":1,"project_junebug":1}))
            .unwrap(),
    };
    assert_eq!(t.m.knowledge.possible(Some(&t.list), "bellona"), 0);
    assert_eq!(agenda_probability(&t.goal(A)), 1.);
    assert_eq!(agenda_probability(&t.goal(RD)), 0.);
    assert_eq!(t.seat().server(A).root[0].id, None);
}

// breachGoals:121
#[test]
fn every_hypothetical_rd_reveal_removes_exactly_one_copy_from_possible_hq() {
    let mut t = setup(
        json!({"corp":{"deck":["offworld_office"],"hand":["project_atlas"]}}),
        json!({"hedge_fund":8,"offworld_office":1,"project_atlas":1}),
        6,
    );
    for reveal in [None, Some("offworld_office"), Some("project_atlas")] {
        let top = reveal.into_iter().collect::<Vec<_>>();
        t.m.knowledge.remember_public(&top, &[]);
        let mut seen = t
            .goal(HQ)
            .samples
            .into_iter()
            .map(|r| r.cards[0].print.name())
            .collect::<Vec<_>>();
        seen.sort();
        assert_eq!(
            seen,
            ["hedge_fund", "offworld_office", "project_atlas"]
                .into_iter()
                .filter(|s| Some(*s) != reveal)
                .collect::<Vec<_>>()
        );
    }
}

// breachGoals:134
#[test]
fn an_unidentified_archives_card_cannot_certify_a_safe_next_run() {
    let mut t = setup(
        json!({"corp":{"discard":[{"id":"hedge_fund","faceup":false}],"deck":["bellona"]}}),
        json!({"hedge_fund":9,"bellona":1}),
        6,
    );
    let hidden = t.assess(ARCH, 5);
    assert_eq!(hidden.value, 0.);
    assert!(!hidden.follow_up);
    t.v.corp.discard[0].id = Some(print("hedge_fund"));
    assert!(t.assess(ARCH, 5).follow_up);
}

// breachGoals:148
#[test]
fn independent_hits_and_misses_do_not_lend_each_other_points_or_permanent_cash() {
    let mut t = setup(
        json!({"corp":{"identity":"weyland_consortium_building_a_better_world","deck":["hedge_fund","fetal_ai"]},
        "rig":["neutralize_all_threats"],"runner":{"hand":["sure_gamble","sure_gamble"],"credits":6}}),
        json!({"hedge_fund":9,"fetal_ai":1}),
        6,
    );
    t.v.corp.bad_pub = 1;
    let goal = t.goal(RD);
    let result = goal
        .samples
        .iter()
        .map(|row| {
            let b = settle(
                &t.seat(),
                goal.site,
                row,
                Funding {
                    temporary: t.v.corp.bad_pub,
                    ..budget(t.v.runner.credits, t.v.runner.hand_size as i64)
                },
                3,
                0,
            )
            .unwrap()
            .breach;
            (
                row.cards[0].print.name(),
                (b.points, b.funds.cash, b.funds.cards),
            )
        })
        .collect::<BTreeMap<_, _>>();
    assert_eq!(
        result,
        BTreeMap::from([("fetal_ai", (2, 5, 0)), ("hedge_fund", (0, 6, 2))])
    );
}

// breachGoals:167
#[test]
fn both_archives_steals_spend_the_same_run_purse() {
    let t = setup(
        json!({"corp":{"discard":["bellona","bellona"]}}),
        json!({"hedge_fund":8,"bellona":2}),
        4,
    );
    let goal = t.goal(ARCH);
    let win = |cash| {
        goal.evaluate(
            &t.seat(),
            Funding {
                temporary: 5,
                ..budget(cash, 2)
            },
            0,
            4,
        )
        .win
    };
    assert_eq!(win(0), 0.);
    assert_eq!(win(5), 1.);
}

// breachGoals:179
#[test]
fn points_from_the_previous_breach_unlock_retaliation_after_this_one() {
    let mut t = setup(
        json!({"servers":[{"id":A,"root":["send_a_message"]}]}),
        json!({"send_a_message":2,"measured_response":1}),
        6,
    );
    t.face(A, "send_a_message");
    let assess = |t: &Table, clicks, after| {
        t.goal(A).evaluate(
            &t.seat(),
            Funding {
                temporary: 8,
                ..budget(0, 3)
            },
            clicks,
            after,
        )
    };
    assert!(assess(&t, 0, 0).value > 0.);
    t.v.runner.points = 2;
    assert_eq!(assess(&t, 0, 0).value, 0.);
    assert!(assess(&t, 0, 8).value > 0.);
    let recovery = assess(&t, 2, 0);
    assert!(recovery.value > 0.);
    assert_eq!(recovery.win, 0.);
}

// breachGoals:196
#[test]
fn both_compulsory_steals_charge_grip_before_the_measured_response() {
    for site in [ARCH, HQ] {
        let cards = ["project_vitruvius", "project_vitruvius"];
        let mut t = setup(
            json!({"corp":{"identity":PE,(if site==ARCH{"discard"}else{"hand"}):cards}}),
            json!({"project_vitruvius":2,"measured_response":1,"hedge_fund":8}),
            6,
        );
        if site == HQ {
            t.m.knowledge.remember_public(&[], &cards);
        }
        let x = t.seat();
        let width = if site == HQ {
            let via = print("legwork");
            let extra = definition(via)
                .unwrap()
                .play_runs()
                .next()
                .unwrap()
                .run
                .extra_access;
            x.access_width(false, extra, Some(via)) as usize
        } else {
            1
        };
        let goal = x.breach_goal(x.server(site), width).unwrap();
        for row in &goal.samples {
            let b = settle(&x, goal.site, row, budget(0, 5), 0, 0)
                .unwrap()
                .breach;
            assert_eq!((b.funds.cards, b.claims.count, b.points), (3, 2, 4));
        }
        assert_eq!(goal.evaluate(&x, budget(0, 5), 0, 0).value, 0.);
        assert!(goal.evaluate(&x, budget(0, 5), 0, 8).value > 0.);
    }
}

// breachGoals:214
#[test]
fn the_optional_grip_cost_reserves_the_remaining_rezzed_damage() {
    let mut t = setup(
        json!({"servers":[{"id":A,"root":["send_a_message",
        {"id":"angelique_garza_correa","rezzed":true},{"id":"daniela_jorge_inacio","rezzed":true}]}]}),
        json!({"send_a_message":1,"angelique_garza_correa":1,"daniela_jorge_inacio":1}),
        6,
    );
    t.face(A, "send_a_message");
    let run = |t: &Table, hand| t.goal(A).evaluate(&t.seat(), budget(0, hand), 0, 4);
    assert!(!run(&t, 1).safe);
    let decline = run(&t, 2);
    assert!(decline.safe);
    assert_eq!(decline.stolen, 0.);
    assert_eq!(run(&t, 4).stolen, 1.);
    t.v.corp.credits = 1;
    assert_eq!(run(&t, 2).stolen, 1.);
}

// breachGoals:230
#[test]
fn only_winning_samples_earn_the_winning_reward() {
    let mut t = setup(
        json!({"corp":{"deck":["offworld_office"]}}),
        json!({"hedge_fund":8,"offworld_office":1}),
        1,
    );
    let goal = t.goal(RD);
    let blind = goal.evaluate(&t.seat(), budget(0, 2), 0, 4);
    assert!(blind.win > 0. && blind.win < 1.);
    let miss = goal
        .samples
        .iter()
        .find(|r| r.cards[0].print.name() == "hedge_fund")
        .unwrap();
    assert_eq!(
        settle(&t.seat(), goal.site, miss, budget(0, 2), 0, 4)
            .unwrap()
            .value,
        0.
    );
    t.m.knowledge.remember_public(&["offworld_office"], &[]);
    let revealed = t.assess(RD, 0);
    assert_eq!(revealed.win, 1.);
    assert_eq!(blind.value, revealed.value * blind.win);
}
