//! A run, a success, an access, a steal, and a trash each establish different
//! facts for the next Corp turn.
use super::super::{
    identity::exact,
    operation_modes::play_copy,
    roots::{finish, runner},
};
use super::*;
use crate::test_support::rig::starter_decks;

// NRDB 1268. A neutral breach neither consumes first failure nor gives
// a policy observing a completed run evidence of a stopped attempt.
#[test]
fn first_failure_is_still_during_the_run_after_a_neutral_breach() {
    ruling!(
        [1268],
        "John Masanori’s first failure occurs before the run ends. Crisium is not a failure"
    );
    use super::super::identity::{identity, opening};
    use crate::observation::RunEvent;
    for protect in [true, false] {
        let mut b = opening();
        if protect {
            identity(&mut b, "jesminder_sareen_girl_behind_the_curtain");
        }
        install(&mut b, "john_masanori", "");
        live(&mut b, "crisium_grid", "hq");
        runner(&mut b);
        b.run("hq");
        finish(&mut b);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.failed_run, None);
        let seen = b.game.observe(Runner, &b.game.actions()).unwrap();
        assert!(
            matches!(seen.run_events.as_slice(), [RunEvent::Start {server, ..}] if server == "hq")
        );

        live(&mut b, "ice_wall", "rd");
        finish(&mut b);
        b.run("rd");
        finish(&mut b);
        assert_eq!(b.game.runner.tags, u16::from(!protect));
        assert_eq!(b.game.failed_run, Some(b.game.serial));
        let seen = b.game.observe(Runner, &b.game.actions()).unwrap();
        assert!(matches!(seen.run_events.as_slice(), [
            RunEvent::Start {..}, RunEvent::Start {server, ..},
            RunEvent::Outcome {server: stopped, success: false, stopped_by_ice: true}
        ] if server == "rd" && stopped == server));
    }
}

#[test]
fn neutral_runs_allow_emp_but_only_a_failure_allows_demonstration() {
    for failure in [false, true] {
        let mut decks = starter_decks();
        decks[0].copies = vec![id("hedge_fund").unwrap(); 30];
        decks[0]
            .copies
            .push(id("successful_demonstration").unwrap());
        let mut b = Board::start(
            crate::Game::new("neutral", decks).unwrap(),
            "neutral".into(),
        );
        live(&mut b, "crisium_grid", "archives");
        runner(&mut b);
        b.run("archives");
        finish(&mut b);
        if failure {
            live(&mut b, "ice_wall", "hq");
            finish(&mut b);
            b.run("hq");
            finish(&mut b);
        }
        b.game.begin_turn(Corp).unwrap();
        b.game.settle().unwrap();
        b.present();
        finish(&mut b);
        let demo = hand(&mut b, "successful_demonstration");
        let bank = b.game.corp.credits;
        if failure {
            play_copy(&mut b, demo);
        } else {
            denied(&mut b, demo);
        }
        assert_eq!(
            b.game.corp.credits,
            bank + if failure {
                7 - cost("successful_demonstration")
            } else {
                0
            }
        );
        assert_eq!(has(&b.game.corp.discard, demo), failure);
        let grip = b.game.runner.hand.len();
        play(&mut b, "neural_emp");
        assert_eq!(b.game.runner.hand.len(), grip - 1);
    }
}

#[test]
fn tying_each_trace_gives_bad_publicity_and_spares_the_resource_and_event() {
    for print in [
        "hellion_alpha_test",
        "hellion_beta_test",
        "invasion_of_privacy",
    ] {
        let mut b = fixture();
        let res = install(&mut b, "kati_jones", "");
        let event = hand(&mut b, "sure_gamble");
        b.game.runner_state.installed_resource = Some(b.game.serial - 1);
        b.game.runner_state.access_trash = Some(b.game.serial - 1);
        play(&mut b, print);
        assert_eq!(b.game.side, Corp);
        exact(&mut b, Action::Bid(0));
        assert_eq!(b.game.side, Runner);
        exact(&mut b, Action::Bid(2));
        assert!(installed(&b, res), "{print}");
        assert!(has(&b.game.runner.hand, event), "{print}");
        assert_eq!(b.game.bad_pub, 1, "{print}");
        assert_eq!(b.game.runner.credits, 3, "{print}");
    }
}

#[test]
fn a_run_by_itself_does_not_satisfy_other_history_requirements() {
    enum History {
        Success,
        Steal,
        Access,
        Trash,
        AccessTrash,
        Resource,
    }
    use History::*;
    let cases: &[(History, &[&str])] = &[
        (
            Success,
            &[
                "sea_source",
                "power_grid_overload",
                "cerebral_cast",
                "economic_warfare",
                "standard_procedure",
                "public_trail",
                "scapenet",
                "focus_group",
                "complete_image",
                "measured_response",
            ],
        ),
        (
            Steal,
            &[
                "midseason_replacements",
                "hunter_seeker",
                "game_over",
                "distributed_tracing",
            ],
        ),
        (Access, &["trojan_horse", "under_the_bus"]),
        (
            Trash,
            &[
                "riot_suppression",
                "hangeki",
                "threat_assessment",
                "wake_up_call",
            ],
        ),
        (AccessTrash, &["hellion_beta_test"]),
        (Resource, &["hellion_alpha_test"]),
    ];
    for (event, names) in cases {
        for &print in *names {
            let mut b = fixture();
            b.game.corp.credits = 20;
            let resource = install(&mut b, "kati_jones", "");
            install(&mut b, "akamatsu_mem_chip", "");
            install(&mut b, "cleaver", "");
            install(&mut b, "ice_wall", "rd");
            b.game.runner.points = 4;
            b.game.ran_last_turn = true;
            let op = hand(&mut b, print);
            denied(&mut b, op);
            let previous = Some(b.game.serial - 1);
            match event {
                Success => b.game.successful_last_turn = true,
                Steal => b.game.stolen_last_turn = true,
                Access => b.game.accessed_turn = previous,
                Trash => b.game.trashed_corp_last_turn = true,
                AccessTrash => b.game.runner_state.access_trash = previous,
                Resource => b.game.runner_state.installed_resource = previous,
            }
            granted(&mut b, op, &[resource]);
            assert!(!has(&b.game.corp.hand, op), "{print}");
        }
    }
}

#[test]
fn a_successful_run_only_enables_terminal_reprisals_with_a_steal_or_trash() {
    for print in ["oppo_research", "active_policing", "bring_them_home"] {
        for theft in [true, false] {
            let mut b = fixture();
            b.game.corp.credits = 20;
            b.game.successful_last_turn = true;
            let op = hand(&mut b, print);
            denied(&mut b, op);
            // Roll over the two distinct causes through normal turn history.
            b.game.stolen_this_turn = theft;
            b.game.trashed_corp_this_turn = !theft;
            b.game.begin_turn(Corp).unwrap();
            b.game.settle().unwrap();
            b.present();
            finish(&mut b);
            granted(&mut b, op, &[]);
            assert_eq!(b.game.corp.clicks, 0, "{print}");
            assert!(has(&b.game.corp.discard, op), "{print}");
        }
    }
}

#[test]
fn granted_plays_require_real_forfeits_and_use_the_agenda_value() {
    for print in ["24_7_news_cycle", "success", "sacrifice"] {
        let mut b = fixture();
        b.game.bad_pub = 1;
        let target = install(&mut b, "ice_wall", "rd");
        let op = hand(&mut b, print);
        denied(&mut b, op);
        let agenda = scored(&mut b, Corp, "hostile_takeover");
        granted(&mut b, op, &[agenda, target]);
        assert!(has(&b.game.corp.discard, op), "{print}");
        assert!(!has(&b.game.corp.scored, agenda), "{print}");
        if print == "sacrifice" {
            assert_eq!(b.game.bad_pub, 0);
        }
        if print == "success" {
            assert_eq!(piece(&b, target).advancement, 2);
        }
    }
}

#[test]
fn zone_and_host_requirements_are_checked_before_payment() {
    for print in [
        "mutate",
        "transparency_initiative",
        "hasty_relocation",
        "voter_intimidation",
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        let wall = install(&mut b, "ice_wall", "rd");
        if print == "hasty_relocation" {
            b.game.corp.discard.append(&mut b.game.corp.deck);
        }
        let op = hand(&mut b, print);
        denied(&mut b, op);
        match print {
            "mutate" => {
                b.game.rez(wall, 0).unwrap();
                b.game.settle().unwrap();
            }
            "transparency_initiative" => {
                install(&mut b, "hostile_takeover", "new");
            }
            "hasty_relocation" => {
                for _ in 0..4 {
                    top(&mut b, "ice_wall");
                }
            }
            _ => {
                scored(&mut b, Runner, "hostile_takeover");
            }
        }
        granted(&mut b, op, &[]);
        assert!(!has(&b.game.corp.hand, op), "{print}");
    }
}

#[test]
fn news_requires_a_run_while_tennin_requires_a_previous_turn_without_success() {
    let mut b = fixture();
    b.game.corp.credits = 20;
    let wall = install(&mut b, "ice_wall", "rd");
    let news = hand(&mut b, "hard_hitting_news");
    let shipment = hand(&mut b, "shipment_from_tennin");
    denied(&mut b, news);
    denied(&mut b, shipment);
    b.game.turn = 2;
    b.game.ran_last_turn = true;
    b.game.successful_last_turn = true;
    denied(&mut b, shipment);
    b.game.successful_last_turn = false;
    granted(&mut b, shipment, &[wall]);
    granted(&mut b, news, &[]);
    assert_eq!(piece(&b, wall).advancement, 2);
    assert_eq!(b.game.runner.tags, 4);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn collapse_crosses_the_six_credit_threshold_then_destroy_spends_a_tag() {
    let mut b = fixture();
    let target = install(&mut b, "kati_jones", "");
    let collapse = hand(&mut b, "financial_collapse");
    let destroy = hand(&mut b, "observe_and_destroy");
    b.game.corp.credits = 20;
    denied(&mut b, destroy);
    denied(&mut b, collapse);
    b.game.runner.credits = 6;
    b.game.runner.tags = 1;
    denied(&mut b, destroy);
    granted(&mut b, collapse, &[]);
    assert_eq!(b.game.runner.credits, 4);
    granted(&mut b, destroy, &[target]);
    assert!(has(&b.game.runner.discard, target));
    assert_eq!(b.game.runner.tags, 0);
}
