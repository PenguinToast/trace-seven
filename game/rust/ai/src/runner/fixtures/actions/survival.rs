//! Decisions at surviving a hit, a lethal continuation, and a scoring race.
//! A list bounds possibilities. Only a public reveal can supply a location.
use super::{
    historical_damage::{attack, listed_position},
    *,
};
use trace7_rules::Side::Corp;

fn finish(p: &mut Pilot) {
    for _ in 0..24 {
        if p.game.winner.is_some() || p.game.runner.clicks == 0 {
            return;
        }
        p.step();
        settle(p);
    }
    panic!("unfinished Runner turn: {:?}", p.game.actions())
}

#[test]
fn the_outer_hit_trashes_the_only_breaker_so_the_next_lethal_ice_forces_an_exit() {
    let mut p = listed_position(
        json!({"runner":{"credits":3,"hand":vec!["sure_gamble";5]},"rig":["sang_kancil"],"servers":[{"id":"archives","ice":[{"id":"empiricist","rezzed":true},{"id":"cloud_eater","rezzed":true}]}]}),
        &[("cloud_eater", 1), ("empiricist", 1)],
    );
    let breaker = p.game.rig[0].uid;
    attack(&mut p, "archives");
    assert!(p.game.runner.discard.iter().any(|c| c.uid == breaker));
    assert_eq!(p.game.runner.hand.len(), 2);
    assert!(p.game.winner.is_none() && p.game.successful.is_empty());
}

#[test]
fn the_same_ice_can_hit_twice_if_the_runner_breaches_a_visible_forced_encounter() {
    let mut p = listed_position(
        json!({"runner":{"hand":vec!["sure_gamble";5]},"servers":[{"id":"remote1","root":[{"id":"ganked","rezzed":true}],"ice":[{"id":"empiricist","rezzed":true}]}]}),
        &[("empiricist", 1), ("ganked", 1)],
    );
    attack(&mut p, "remote1");
    assert_eq!(p.game.runner.hand.len(), 2);
    assert!(p.game.winner.is_none() && p.game.successful.is_empty());
}

fn empty_grip(hq: &str, top: &[&str], list: &[(&str, u16)]) -> Pilot {
    let mut p = listed_position(
        json!({"runner":{"hand":vec!["sure_gamble";3]},"corp":{"hand":[hq],"deck":top},"servers":[{"id":"hq","ice":[{"id":"empiricist","rezzed":true}]}]}),
        list,
    );
    if !top.is_empty() {
        p.game.corp.deck.truncate(top.len());
    }
    p
}

const RACE: &[(&str, u16)] = &[("byte", 1), ("empiricist", 1), ("send_a_message", 2)];

#[test]
fn byte_after_the_last_ice_requires_a_winning_steal_or_no_remaining_copies() {
    for copies in [0, 1] {
        let mut p = empty_grip(
            "hedge_fund",
            &[],
            &[("byte", copies), ("empiricist", 1), ("hedge_fund", 3)],
        );
        attack(&mut p, "hq");
        assert!(p.game.runner.hand.is_empty());
        assert_eq!(p.game.successful.is_empty(), copies > 0);
    }
    let mut p = empty_grip("send_a_message", &["send_a_message", "byte"], RACE);
    p.game.runner.points = p.game.goal - 3;
    p.game.runner.clicks = 0;
    attack(&mut p, "hq");
    assert_eq!(p.game.winner, Some(Runner));
    assert!(p.game.runner.hand.is_empty());
}

#[test]
fn the_runner_refills_before_an_unknown_return_to_rd_can_end_the_game() {
    for top in ["byte", "send_a_message"] {
        let mut p = empty_grip("byte", &["send_a_message", "send_a_message"], RACE);
        p.game.runner.points = p.game.goal - 3;
        p.game.runner.clicks += 1;
        p.apply(Action::Run("hq".into()));
        for _ in 0..32 {
            if p.game.side == Corp
                && p.observe()
                    .offers
                    .iter()
                    .any(|a| a.id == id(top).ok() && a.kind == "select")
            {
                break;
            }
            if p.game.side == Runner {
                p.step();
            } else {
                p.pass();
            }
        }
        assert_eq!(p.game.side, Corp);
        p.choose(|a| a.id == id(top).ok());
        settle(&mut p);
        assert!(p.game.runner.scored.is_empty());
        finish(&mut p);
        if top == "send_a_message" {
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            assert!(p.game.winner.is_none());
            assert!(p.game.ran.servers().iter().any(|s| s == "rd"));
            assert!(p.game.runner.hand.is_empty());
        }
    }
}

#[test]
fn measured_response_changes_the_last_ice_decision_unless_the_steal_ends_the_game() {
    for ice in ["empiricist", "semak_samun"] {
        for wins in [false, true] {
            let mut p = listed_position(
                json!({"runner":{"credits":0,"hand":vec!["sure_gamble";5]},"servers":[{"id":"remote1","ice":[{"id":ice,"rezzed":true}],"root":["sericulture_expansion"]}]}),
                &[("sericulture_expansion", 2), ("measured_response", 1)],
            );
            p.game.runner.points = if wins { p.game.goal - 2 } else { 2 };
            p.game.runner.clicks = 0;
            attack(&mut p, "remote1");
            if wins {
                assert_eq!(p.game.winner, Some(Runner), "{ice}");
            } else {
                assert_eq!(
                    p.game.runner.hand.len(),
                    if ice == "semak_samun" { 5 } else { 2 },
                    "{ice}"
                );
            }
            assert_eq!(p.game.runner.scored.len(), usize::from(wins));
        }
    }
}

#[test]
fn a_wide_breach_can_reach_past_a_known_miss_for_the_win() {
    for wide in [false, true] {
        let server = if wide { "archives" } else { "rd" };
        let mut p = listed_position(
            json!({"corp":{"deck":["hedge_fund","sericulture_expansion"],"hand":["measured_response"]},"runner":{"credits":0,"hand":vec!["sure_gamble";5]},"rig":["eru_ayase_pessoa"],"servers":[{"id":server,"ice":[{"id":"semak_samun","rezzed":true}]}]}),
            &[("sericulture_expansion", 1), ("measured_response", 1)],
        );
        p.game.runner.points = p.game.goal - 2;
        p.game.runner.clicks = 1;
        p.game.corp.deck.truncate(9);
        p.memory.knowledge.observe(&p.observe(), ARCHITECT, true);
        p.memory.knowledge.remember_public(&["hedge_fund"], &[]);
        if wide {
            let uid = p.game.rig[0].uid;
            p.apply(Action::Ability { uid, index: 0 });
            settle(&mut p);
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            p.apply(Action::Run("rd".into()));
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn pay_the_last_ice_toll_only_if_the_blind_winning_steal_fee_is_payable() {
    for credits in [4, 5] {
        let mut p = listed_position(
            json!({"corp":{"hand":["bellona"]},"runner":{"credits":credits,"hand":vec!["sure_gamble";5]},"servers":[{"id":"hq","ice":[{"id":"semak_samun","rezzed":true}]}]}),
            &[("bellona", 1), ("measured_response", 1)],
        );
        p.game.runner.points = p.game.goal - 2;
        p.game.runner.clicks = 0;
        attack(&mut p, "hq");
        if credits == 5 {
            assert_eq!(p.game.winner, Some(Runner));
        } else {
            assert_eq!(p.game.runner.hand.len(), 5);
        }
    }
}

#[test]
fn rebuild_before_paying_a_steal_cost_when_a_damage_upgrade_will_follow() {
    for clicks in [0, 4] {
        let mut p = listed_position(
            json!({"runner":{"hand":["sure_gamble","sure_gamble"]},"servers":[{"id":"remote1","root":["send_a_message",{"id":"angelique_garza_correa","rezzed":true},{"id":"daniela_jorge_inacio","rezzed":true}]}]}),
            &[
                ("send_a_message", 1),
                ("angelique_garza_correa", 1),
                ("daniela_jorge_inacio", 1),
            ],
        );
        p.game.runner.clicks = clicks;
        attack(&mut p, "remote1");
        assert!(p.game.runner.scored.is_empty());
        if clicks > 0 {
            assert_eq!(p.game.runner.hand.len(), 2);
            finish(&mut p);
            assert_eq!(p.game.runner.scored.len(), 1);
        } else {
            assert!(p.game.runner.hand.is_empty());
        }
        assert!(p.game.winner.is_none());
    }
}

#[test]
fn tutor_only_installs_the_breaker_when_the_runner_keeps_response_money() {
    for credits in [10, 11] {
        let mut p = listed_position(
            json!({"runner":{"deck":["sang_kancil"],"hand":["mutual_favor","sure_gamble","sure_gamble","sure_gamble"]}}),
            &[("measured_response", 1)],
        );
        p.game.runner.points = 4;
        let uid = p.game.runner.deck[0].uid;
        attack(&mut p, "archives");
        p.game.runner.clicks = 1;
        p.game.runner.credits = credits;
        p.choose(|a| a.kind == "play" && a.id == id("mutual_favor").ok());
        settle(&mut p);
        assert_eq!(
            p.game.runner.hand.iter().any(|c| c.uid == uid),
            credits == 10
        );
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), credits == 11);
    }
}

#[test]
fn scored_recovery_and_visible_income_can_fund_the_second_response() {
    let mut p = listed_position(
        json!({"corp":{"credits":5,"scored":[{"id":"the_basalt_spire","counters":{"agenda":1}}]},"runner":{"hand":["sure_gamble","sure_gamble"]},"servers":[{"id":"remote1","root":[{"id":"anthill_excavation_contract","rezzed":true,"counters":{"credit":8}}]}]}),
        &[("measured_response", 1)],
    );
    p.game.runner.points = 4;
    attack(&mut p, "archives");
    p.game.runner.credits = 12;
    p.game.runner.tags = 1;
    p.game.runner.clicks = 2;
    let v = p.observe();
    p.memory.knowledge.observe(&v, ARCHITECT, true);
    let x = Seat::new(&v, &p.memory, p.context());
    assert!(x.response_risk(2, 12, x.steal_threat()));
    assert_eq!(p.pick().kind, "draw");
}

#[test]
fn tag_damage_orders_the_per_tag_hit_before_the_spend_on_a_last_chance() {
    let mut p = listed_position(
        json!({"corp":{"credits":3,"hand":["hedge_fund"]}}),
        &[("mindscaping", 1), ("end_of_the_line", 1)],
    );
    let risk = |p: &mut Pilot, last| {
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        Seat::new(&v, &p.memory, p.context()).tag_damage_at(1, last)
    };
    assert_eq!(risk(&mut p, true), 4);
    p.game.corp.credits = 4;
    assert_eq!(risk(&mut p, false), 4);
    assert_eq!(risk(&mut p, true), 5);
    let mut card = p.game.corp.deck.pop().unwrap();
    card.id = id("mindscaping").unwrap();
    card.faceup = true;
    p.game.corp.discard.push(card);
    assert_eq!(risk(&mut p, true), 4);
}

#[test]
fn declining_prevention_on_the_final_click_preserves_a_payable_archives_win() {
    for (cash, n, pay) in [(8, 4, false), (10, 4, true), (8, 3, true)] {
        let mut p = listed_position(
            json!({"corp":{"hand":["measured_response"]},"runner":{"credits":cash,"hand":vec!["sure_gamble";n]}}),
            &[("bellona", 1), ("measured_response", 1)],
        );
        p.game.runner.points = p.game.goal - 2;
        let mut card = p.game.corp.deck.pop().unwrap();
        card.id = id("bellona").unwrap();
        card.faceup = true;
        p.game.corp.discard.push(card);
        p.game.active = Corp;
        p.game.side = Corp;
        p.game.successful_last_turn = true;
        p.game.corp.clicks = 1;
        p.choose(|a| a.kind == "play" && a.id == id("measured_response").ok());
        settle(&mut p);
        assert_eq!(p.game.runner.credits, if pay { cash - 8 } else { cash });
        if !pay {
            p.game.active = Runner;
            p.game.side = Runner;
            p.game.runner.clicks = 4;
            attack(&mut p, "archives");
            assert_eq!(p.game.winner, Some(Runner));
        }
    }
}
