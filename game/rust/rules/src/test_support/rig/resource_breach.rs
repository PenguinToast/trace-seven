//! tests/matches/resourcesBreach.test.ts. A paid replacement for a breach
//! is distinct from selecting zero cards, and from declining the replacement.
use super::{resource_table::*, *};
use crate::{
    Action::{Answer, Name, Runner as Pick},
    Phase,
    Side::Runner,
    runner::Choice::{Amount, Assign, Run},
};

fn remote(root: &str) -> Value {
    json!({"servers":[{"id":"remote1","root":[root]}]})
}
fn with_rd(rig: &[&str], hand: &[&str], config: Value, print: &str) -> Board {
    from_piles(rig, hand, config, "sure_gamble", print)
}
fn assigned(b: &mut Board, server: &str) {
    pick(b, Pick(Assign((server != "skip").then(|| server.into()))));
}
fn activate(b: &mut Board, print: &str) {
    ready(b, Runner);
    ability(b, print);
}
fn reached(b: &Board, site: &str) -> bool {
    b.game
        .this_turn
        .successful
        .servers()
        .iter()
        .any(|s| s == site)
}
fn access(b: &mut Board) {
    until(b, |b| b.offers().iter().any(|a| a["access"].is_string()));
}

// resourcesBreach:24
#[test]
fn the_chosen_server_alone_receives_the_payout_or_extra_cards() {
    for print in ["security_testing", "patron", "temujin_contract"] {
        let contract = print == "temujin_contract";
        for site in [
            "archives",
            "hq",
            "rd",
            if contract { "remote1" } else { "skip" },
        ] {
            let mut b = if contract {
                deal(&[], &[print], remote("pad_campaign"))
            } else {
                deal(&[print], &[], json!({}))
            };
            if contract {
                play(&mut b, print);
            }
            assigned(&mut b, site);
            run_at(&mut b, if site == "skip" { "archives" } else { site });
            ready(&mut b, Runner);
            if contract {
                assert_eq!(installed(&b, print).unwrap().credits, 16);
            }
            assert_eq!(
                b.game.runner.credits,
                if print == "security_testing" && site != "skip" {
                    22
                } else {
                    20
                }
            );
            assert_eq!(
                b.game.runner.hand.len(),
                if contract {
                    4
                } else if print == "patron" && site != "skip" {
                    7
                } else {
                    5
                }
            );
        }
    }
}

// resourcesBreach:58
#[test]
fn each_shard_can_replace_its_own_central_breach_without_paying() {
    for (print, server) in [
        ("eden_shard", "rd"),
        ("utopia_shard", "hq"),
        ("hades_shard", "archives"),
    ] {
        for yes in [true, false] {
            let mut b = deal(&[], &[print], json!({}));
            run_at(&mut b, server);
            pick(&mut b, Answer(yes));
            ready(&mut b, Runner);
            assert_eq!(installed(&b, print).is_some(), yes);
            assert_eq!(b.game.runner.credits, 20);
        }
    }
}

// resourcesBreach:74
#[test]
fn one_optional_run_reward_can_also_cross_the_scoring_threshold() {
    for print in ["aeneas_informant", "psych_mike", "kasi_string"] {
        for yes in [true, false] {
            let mut config = remote("pad_campaign");
            config["rigPower"] = json!({"kasi_string":3});
            let mut b = deal(&[print], &[], config);
            run_at(
                &mut b,
                if print == "psych_mike" {
                    "rd"
                } else {
                    "remote1"
                },
            );
            pick(&mut b, Answer(yes));
            ready(&mut b, Runner);
            if print == "kasi_string" {
                assert_eq!(b.game.runner.points, i16::from(yes));
            } else {
                assert_eq!(b.game.runner.credits, 20 + i16::from(yes));
            }
        }
    }
}

// resourcesBreach:85
#[test]
fn a_zero_bank_payout_still_replaces_the_breach() {
    for payout in [Some(1), Some(0), None] {
        let mut b = deal(&[], &["bank_job"], remote("offworld_office"));
        play(&mut b, "bank_job");
        run_at(&mut b, "remote1");
        pick(&mut b, payout.map_or(Answer(false), |n| Pick(Amount(n))));
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits > 19, payout == Some(1));
        assert_eq!(b.game.runner.points, if payout.is_none() { 2 } else { 0 });
    }
}

// resourcesBreach:97
#[test]
fn a_declined_jackpot_stays_installed_while_a_zero_claim_trashes_it() {
    for amount in [Some(0), Some(1), None] {
        let mut b = deal(&["jackpot"], &[], remote("offworld_office"));
        pick(&mut b, Answer(true));
        run_at(&mut b, "remote1");
        pick(&mut b, amount.map_or(Answer(false), |n| Pick(Amount(n))));
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, 20 + amount.unwrap_or(0));
        assert_eq!(b.game.rig.len(), usize::from(amount.is_none()));
    }
}

// resourcesBreach:109
#[test]
fn three_archives_counters_allow_an_optional_virus_install_from_the_stack() {
    for answer in ["no", "install", "decline"] {
        let mut b = from_piles(&["crypt"], &[], json!({}), "leech", "hedge_fund");
        for attempt in 1..=if answer == "no" { 1 } else { 3 } {
            run_at(&mut b, "archives");
            pick(&mut b, Answer(answer != "no"));
            assert_eq!(
                installed(&b, "crypt").unwrap().virus,
                if answer == "no" { 0 } else { attempt }
            );
        }
        ready(&mut b, Runner);
        if answer != "no" {
            ability(&mut b, "crypt");
            until(&mut b, |b| b.offers().iter().any(|a| a["id"] == "leech"));
            if answer == "install" {
                b.card("leech")
            } else {
                b.decline();
            }
            assert_eq!(installed(&b, "leech").is_some(), answer == "install");
            assert!(installed(&b, "crypt").is_none());
        }
    }
}

// resourcesBreach:127
#[test]
fn three_successful_runs_allow_the_discarded_income_source_to_return() {
    for yes in [true, false] {
        let mut b = deal(&[], &[], json!({"runner":{"discard":["crowdfunding"]}}));
        for _ in 0..3 {
            run_at(&mut b, "archives");
        }
        end_runner(&mut b);
        pick(&mut b, Answer(yes));
        assert_eq!(
            installed(&b, "crowdfunding").map_or(0, |p| p.credits),
            if yes { 3 } else { 0 }
        );
    }
}

// resourcesBreach:137
#[test]
fn selling_the_breaker_before_approach_opens_the_optional_district_reward() {
    for option in ["yes", "no", "decline"] {
        let mut b = deal(
            &["knickknack_obrian", "cleaver", "district_99"],
            &[],
            json!({}),
        );
        run_at(&mut b, "archives");
        let sell = option != "decline";
        until(&mut b, |b| b.offers().iter().any(|a| a["id"] == "cleaver"));
        if sell {
            b.card("cleaver");
        } else {
            b.decline();
        }
        assert_eq!(b.game.rig.len(), if sell { 2 } else { 3 });
        if sell {
            pick(&mut b, Answer(option == "yes"));
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, if sell { 23 } else { 20 });
        assert_eq!(b.game.runner.hand.len(), if sell { 6 } else { 5 });
        assert_eq!(
            installed(&b, "district_99").unwrap().power,
            i16::from(option == "yes")
        );
    }
}

// resourcesBreach:155
#[test]
fn the_second_access_bonus_can_extend_a_breach_already_enlarged_by_power() {
    for answer in ["none", "yes", "no"] {
        let mut b = with_rd(
            &["the_twinning", "pretty_mary_da_silva"],
            &[],
            json!({"rigPower":{"the_twinning":1}}),
            "project_vitruvius",
        );
        run_at(&mut b, "rd");
        let spend = answer != "none";
        pick(&mut b, Pick(Amount(i16::from(spend))));
        assert_eq!(
            installed(&b, "the_twinning").unwrap().power,
            i16::from(!spend)
        );
        if spend {
            pick(
                &mut b,
                Pick(crate::runner::Choice::Confirm(answer == "yes")),
            );
        }
        until(&mut b, |b| {
            b.game.winner.is_some() || b.game.phase == Phase::Action
        });
        assert_eq!(
            b.game.runner.points,
            match answer {
                "yes" => 6,
                "no" => 4,
                _ => 2,
            }
        );
    }
}

// resourcesBreach:173
#[test]
fn naming_the_agenda_before_access_waives_the_additional_steal_cost() {
    for yes in [true, false] {
        let mut b = deal(&["whistleblower"], &[], remote("bellona"));
        run_at(&mut b, "remote1");
        pick(&mut b, Answer(yes));
        let agenda = Name(id("bellona").unwrap());
        assert_eq!(b.game.actions().contains(&agenda), yes);
        if yes {
            pick(&mut b, agenda);
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.points, if yes { 3 } else { 0 });
        assert_eq!(b.game.runner.credits, 20);
    }
}

// resourcesBreach:186
#[test]
fn accepting_a_start_window_run_spends_no_clicks() {
    for yes in [true, false] {
        let mut b = deal(&["jak_sinclair"], &[], remote("offworld_office"));
        pick(&mut b, Answer(yes));
        let target = Pick(Run("remote1".into()));
        if yes {
            assert!(b.game.actions().contains(&target));
            pick(&mut b, target);
        } else {
            assert_eq!(b.game.phase, Phase::Action);
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.points, if yes { 2 } else { 0 });
        assert_eq!(b.game.runner.clicks, 4);
    }
}

// resourcesBreach:199
#[test]
fn choosing_the_agenda_remote_preserves_each_resource_run_cost() {
    for print in [
        "light_the_fire",
        "hannah_wheels_pilintra",
        "debbie_downtown_moreira",
    ] {
        let mut b = deal(
            &[print],
            &[],
            json!({"servers":[{"id":"remote1","root":["offworld_office"]},{"id":"remote2","root":["pad_campaign"]}]}),
        );
        activate(&mut b, print);
        pick(&mut b, Pick(Run("remote1".into())));
        ready(&mut b, Runner);
        assert_eq!(
            b.game.runner.points,
            if print == "light_the_fire" { 0 } else { 2 }
        );
        if print == "light_the_fire" {
            assert_eq!(b.game.runner.core, 1);
        }
        assert_eq!(
            b.game.runner.clicks,
            if print == "hannah_wheels_pilintra" {
                4
            } else {
                3
            }
        );
    }
}

// resourcesBreach:228
#[test]
fn a_delayed_run_returns_to_the_selected_server_on_the_third_turn() {
    for site in ["rd", "hq", "archives"] {
        let print = "reboot_calling_card";
        let mut b = deal(&[], &[print], json!({}));
        play(&mut b, print);
        assigned(&mut b, site);
        for _ in 0..3 {
            end_runner(&mut b);
        }
        ready(&mut b, Runner);
        assert!(reached(&b, site));
        assert_eq!(b.game.runner.credits, 36);
        assert!(b.game.rig.is_empty());
    }
}

// resourcesBreach:254
#[test]
fn a_spent_wheel_only_changes_the_selected_breach() {
    let wheel = "the_turning_wheel";
    for site in ["hq", "rd"] {
        let mut b = with_rd(
            &[wheel],
            &[],
            json!({"rigPower":{wheel:2},"servers":[{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]},{"id":"archives","ice":["ice_wall"]}]}),
            "offworld_office",
        );
        run_at(&mut b, "rd");
        ability(&mut b, wheel);
        assigned(&mut b, site);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.points, if site == "rd" { 4 } else { 2 });
        assert_eq!(installed(&b, wheel).unwrap().power, 0);
    }
}

// resourcesBreach:291
#[test]
fn the_second_red_team_offer_excludes_the_already_run_central() {
    let mut b = deal(&[], &["red_team"], json!({}));
    play(&mut b, "red_team");
    activate(&mut b, "red_team");
    let rd = Pick(Run("rd".into()));
    pick(&mut b, rd.clone());
    activate(&mut b, "red_team");
    assert!(!b.game.actions().contains(&rd));
    pick(&mut b, Pick(Run("hq".into())));
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 21);
    assert_eq!(installed(&b, "red_team").unwrap().credits, 6);
}

// resourcesBreach:304
#[test]
fn breaching_the_mark_pays_separately_from_the_successful_turn_end_bonus() {
    let mut b = deal(&["info_bounty", "grifter"], &[], json!({}));
    ready(&mut b, Runner);
    let mark = b.game.runner_state.this_turn.mark.clone().unwrap();
    b.run(&mark);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 22);
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 26);
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert!(installed(&b, "grifter").is_none());
}

// resourcesBreach:338
#[test]
fn at_threat_three_switching_the_archives_breach_to_rd_accesses_three_agendas() {
    let mut b = with_rd(
        &["eru_ayase_pessoa", "manuel_lattes_de_moura"],
        &[],
        json!({"corp":{"scoredAgenda":"bellona"}}),
        "hostile_takeover",
    );
    activate(&mut b, "eru_ayase_pessoa");
    ready(&mut b, Runner);
    assert!(reached(&b, "archives"));
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.points, 3);
}

// resourcesBreach:353
#[test]
fn a_new_stealth_counter_can_extend_the_current_switched_breach() {
    let print = "beatriz_friere_gonzalez";
    let mut b = with_rd(
        &[print, "wake_implant_v2a_jrj", "the_back", "amelia_earhart"],
        &[],
        json!({}),
        "hostile_takeover",
    );
    activate(&mut b, print);
    until(&mut b, |b| b.offers().iter().any(|a| a["mode"] == 1));
    b.mode(1);
    ready(&mut b, Runner);
    assert!(reached(&b, "hq"));
    assert_eq!(b.game.runner.points, 3);
    for name in ["the_back", "amelia_earhart"] {
        assert_eq!(installed(&b, name).unwrap().power, 1);
    }
}

// resourcesBreach:366
#[test]
fn the_threat_and_run_event_each_load_the_same_resource() {
    let name = "debbie_downtown_moreira";
    let mut quiet = deal(
        &[],
        &["daily_casts", name],
        json!({"corp":{"scoredAgenda":"bellona"}}),
    );
    // No first-install reactions compete on the second install, so
    // this exercises the single-trigger shortcut at threat three.
    play(&mut quiet, "daily_casts");
    let alone = play(&mut quiet, name);
    assert_eq!(quiet.game.piece(alone).unwrap().credits, 0);
    let mut b = deal(
        &[],
        &[name, "dirty_laundry"],
        json!({"corp":{"scoredAgenda":"vanity_project"}}),
    );
    let debbie = play(&mut b, name);
    assert_eq!(b.game.piece(debbie).unwrap().credits, 2);
    play(&mut b, "dirty_laundry");
    pick(&mut b, Pick(Run("archives".into())));
    ready(&mut b, Runner);
    assert_eq!(b.game.piece(debbie).unwrap().credits, 3);
}

// resourcesBreach:376
#[test]
fn a_forced_trash_can_empty_the_toolkit_at_zero_liquid_credits() {
    let mut config = remote("pad_campaign");
    config["runner"] = json!({"credits":2});
    let mut b = deal(
        &["neutralize_all_threats", "cacophony", "the_twinning"],
        &["penumbral_toolkit"],
        config,
    );
    let kit = play(&mut b, "penumbral_toolkit");
    let pad = b.game.server("remote1").unwrap().root[0].uid;
    run_at(&mut b, "remote1");
    ready(&mut b, Runner);
    assert!(b.game.corp.discard.iter().any(|p| p.uid == pad));
    assert!(b.game.runner.discard.iter().any(|p| p.uid == kit));
    assert_eq!(b.game.runner.credits, 0);
    for print in ["the_twinning", "cacophony"] {
        assert_eq!(installed(&b, print).unwrap().power, 1);
    }
}

// resourcesBreach:392
#[test]
fn salsette_pays_the_trash_price_and_removes_the_actual_accessed_copy() {
    let mut b = deal(&["salsette_slums"], &[], remote("pad_campaign"));
    let pad = b.game.server("remote1").unwrap().root[0].uid;
    run_at(&mut b, "remote1");
    access(&mut b);
    b.choose(|a| a["accessSource"] == "salsette_slums");
    assert!(b.game.corp.removed.iter().any(|p| p.uid == pad));
    assert!(!b.game.corp.discard.iter().any(|p| p.uid == pad));
    assert_eq!(b.game.runner.credits, 16);
}

// resourcesBreach:403
#[test]
fn the_installed_trash_budget_disappears_after_paying_for_three_remotes() {
    let sites = ["remote1", "remote2", "remote3"];
    let servers = sites.map(|site| json!({"id":site,"root":["pad_campaign"]}));
    let mut b = deal(
        &[],
        &["miss_bones"],
        json!({"servers":servers,"runner":{"credits":2}}),
    );
    let source = play(&mut b, "miss_bones");
    for site in sites {
        run_at(&mut b, site);
        access(&mut b);
        b.choose(|a| a["access"] == "trash");
    }
    assert!(b.game.runner.discard.iter().any(|p| p.uid == source));
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(
        b.game
            .corp
            .discard
            .iter()
            .filter(|p| p.id.name() == "pad_campaign")
            .count(),
        3
    );
}

// resourcesBreach:417
#[test]
fn three_shard_abilities_allow_the_archives_reveal_to_draw_two() {
    let mut b = deal(
        &["hades_shard", "utopia_shard", "eden_shard", "nurse_hanh"],
        &[],
        json!({}),
    );
    activate(&mut b, "eden_shard");
    assert_eq!(b.game.corp.hand.len(), 7);
    activate(&mut b, "utopia_shard");
    assert_eq!(b.game.corp.hand.len(), 5);
    activate(&mut b, "hades_shard");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 7);
    assert_eq!(b.game.rig.len(), 1);
}

// resourcesBreach:209
#[test]
fn the_corp_can_surrender_a_wall_or_grant_two_more_hq_accesses() {
    for site in ["rd", "archives"] {
        for decline in [false, true] {
            let mut b = with_rd(
                &["climactic_showdown"],
                &[],
                json!({"servers":[{"id":"rd","ice":["ice_wall"]},{"id":"archives","ice":["ice_wall"]}]}),
                "offworld_office",
            );
            let wall = b.game.server(site).unwrap().ice[0].uid;
            assigned(&mut b, site);
            assert_eq!(b.game.side, crate::Side::Corp);
            pick(
                &mut b,
                if decline {
                    Answer(false)
                } else {
                    crate::Action::Select(wall)
                },
            );
            run_at(&mut b, "hq");
            until(&mut b, |b| {
                b.game.winner.is_some() || b.game.phase == Phase::Action
            });
            assert_eq!(b.game.server(site).unwrap().ice.len(), usize::from(decline));
            assert_eq!(b.game.runner.points, if decline { 6 } else { 2 });
        }
    }
}

// resourcesBreach:241
#[test]
fn the_declared_trash_triggers_a_separate_loss_from_hq() {
    let mut b = deal(
        &["reboot_human_rights_riot"],
        &["reboot_neutralizing_agent"],
        json!({}),
    );
    let agent = play(&mut b, "reboot_neutralizing_agent");
    pick(&mut b, Name(id("hedge_fund").unwrap()));
    run_at(&mut b, "rd");
    pick(
        &mut b,
        crate::Action::Encounter(run::Choice::FreeTrash(agent)),
    );
    let hq = b.game.corp.hand[0].uid;
    pick(&mut b, crate::Action::Select(hq));
    assert_eq!(b.game.piece(agent).unwrap().power, 1);
    assert_eq!(b.game.corp.hand.len(), 4);
    assert_eq!(b.game.runner.credits, 20);
}

// resourcesBreach:267
#[test]
fn paying_for_the_tags_is_required_even_with_zero_accesses() {
    for site in ["archives", "hq", "rd"] {
        let print = "counter_surveillance";
        let mut b = with_rd(
            &[print],
            &["jarogniew_mercs"],
            json!({"corp":{"discard":["offworld_office","ice_wall"]}}),
            "project_atlas",
        );
        play(&mut b, "jarogniew_mercs");
        activate(&mut b, print);
        pick(&mut b, Pick(Run(site.into())));
        pick(&mut b, Pick(Amount(i16::from(site != "hq"))));
        assert!(reached(&b, site));
        if site == "hq" {
            assert_eq!(b.game.phase, Phase::Action);
        } else {
            let target = if site == "rd" {
                run::Choice::Central
            } else {
                let uid = b
                    .game
                    .corp
                    .discard
                    .iter()
                    .find(|p| p.id.name() == "offworld_office")
                    .unwrap()
                    .uid;
                run::Choice::Archives(uid)
            };
            let action = crate::Action::Encounter(target);
            assert!(b.game.actions().contains(&action));
            pick(&mut b, action);
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, 19);
        assert_eq!(b.game.runner.points, if site == "hq" { 0 } else { 2 });
    }
}
