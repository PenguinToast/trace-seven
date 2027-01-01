//! tests/matches/identityPassives.test.ts. Deal from the registered
//! identity so opening effects, automatic turns and recurring credits all
//! run through the same paths as the cards they modify.
use super::*;
use crate::test_support::rig::resource_table::{
    act, deal_as, end_runner, play, ready, run_at, until,
};
use crate::{corp_extra::orders::Choice, prevention::Inspection, run::Window};
use serde_json::json;
use trace7_cards::{CorpEffect, Effect};

mod demand;

fn board(print: &str, setup: Value, rig: &[&str], hand: &[&str]) -> Board {
    deal_as(rig, hand, setup, "sure_gamble", "hedge_fund", Some(print))
}

fn ice(print: &str) -> Value {
    json!({"servers":[{"id":"hq","ice":[print]}],"corp":{"readyIce":"hq"}})
}

fn remote(print: &str) -> Value {
    json!({"servers":[{"id":"remote1","root":[print]}]})
}

fn activate_identity(b: &mut Board) {
    let key = b.game.uid(b.game.corp.identity.uid);
    b.choose(|a| a["kind"] == "ability" && a["card"] == key);
}

fn trash_accessed(b: &mut Board) {
    until(b, |b| b.offers().iter().any(|a| a["access"].is_string()));
    b.choose(|a| a["access"] == "trash");
    ready(b, Runner);
}

fn encounter_hq(b: &mut Board) {
    run_at(b, "hq");
    until(b, |b| b.game.window() == Some("encounter-ice"));
}

fn bids(b: &mut Board, corp: i16, runner: i16) {
    until(b, |b| b.game.actions().contains(&Action::Bid(corp)));
    assert_eq!(b.game.side, Corp);
    exact(b, Action::Bid(corp));
    assert_eq!(b.game.side, Runner);
    exact(b, Action::Bid(runner));
    ready(b, Runner);
}

#[test]
fn andromeda_discards_four_of_nine_at_the_first_turn_end() {
    let mut b = board("andromeda_dispossessed_ristie", json!({}), &[], &[]);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 9);
    end_runner(&mut b);
    ready(&mut b, Corp);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!(b.game.runner.discard.len(), 4);
}

#[test]
fn corp_hand_limits_apply_at_discard_to_each_affected_player() {
    for (print, hq, grip) in [
        ("cerebral_imaging_infinite_frontiers", 2, 5),
        ("cybernetics_division_humanity_upgraded", 4, 4),
        ("nbn_the_world_is_yours", 6, 5),
    ] {
        let mut b = board(print, json!({"corp":{"credits":2}}), &[], &[]);
        ready(&mut b, Corp);
        for _ in 0..3 {
            b.kind("draw");
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.corp.hand.len(), hq, "{print}");
        end_runner(&mut b);
        ready(&mut b, Corp);
        assert_eq!(b.game.runner.hand.len(), grip, "{print}");
    }
}

#[test]
fn az_skips_programs_and_discounts_only_the_first_eligible_install_each_turn() {
    let mut b = board(
        "az_mccaffrey_mechanical_prodigy",
        json!({}),
        &[],
        &["leech", "film_critic", "cyberfeeder", "side_hustle"],
    );
    play(&mut b, "leech");
    play(&mut b, "film_critic");
    assert_eq!(b.game.runner.credits, 19);
    play(&mut b, "cyberfeeder");
    assert_eq!(b.game.runner.credits, 17);
    end_runner(&mut b);
    play(&mut b, "side_hustle");
    assert_eq!(b.game.runner.credits, 17);
}

#[test]
fn both_earth_station_faces_limit_remotes_and_charge_for_the_correct_run() {
    for (flip, server, credits) in [(false, "hq", 19), (true, "remote1", 14)] {
        let mut setup = remote("pad_campaign");
        setup["corp"] = json!({"hand":["pad_campaign"]});
        let mut b = board("earth_station_sea_headquarters", setup, &[], &[]);
        ready(&mut b, Corp);
        if flip {
            activate_identity(&mut b);
        }
        assert!(
            !b.offers()
                .iter()
                .any(|a| a["kind"] == "play" && a["server"] == "new")
        );
        run_at(&mut b, server);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, credits);
    }
}

#[test]
fn even_a_failed_central_run_unlocks_replicating_perfection_remotes() {
    let mut setup = ice("ice_wall");
    setup["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":["offworld_office"]}));
    let mut b = board("jinteki_replicating_perfection", setup, &[], &[]);
    ready(&mut b, Runner);
    assert!(!b.game.actions().contains(&Action::Run("remote1".into())));
    run_at(&mut b, "hq");
    ready(&mut b, Runner);
    assert!(b.game.this_turn.successful.is_empty());
    run_at(&mut b, "remote1");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 2);
}

#[test]
fn haarpsichord_blocks_the_second_steal_until_next_turn() {
    let mut b = deal_as(
        &[],
        &[],
        json!({}),
        "sure_gamble",
        "project_atlas",
        Some("haarpsichord_studios_entertainment_unleashed"),
    );
    run_at(&mut b, "rd");
    run_at(&mut b, "rd");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 2);
    end_runner(&mut b);
    run_at(&mut b, "rd");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 4);
}

fn check_grip(b: &Board, visible: bool) {
    for game in [b, &b.reopen()] {
        let projection = frame(game, Corp);
        let grip = projection["runner"]["hand"].as_array().unwrap();
        assert!(!grip.is_empty());
        assert!(grip.iter().all(|p| p["id"].is_string() == visible));
        assert_eq!(grip.iter().any(|p| p["id"] == "cleaver"), visible);
        assert!(
            frame(game, Runner)["runner"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == "cleaver")
        );
    }
}

#[test]
fn harishchandra_exposes_the_grip_only_while_tagged_even_on_restore() {
    let mut b = board(
        "harishchandra_ent_where_youre_the_star",
        json!({}),
        &[],
        &["jarogniew_mercs", "cleaver"],
    );
    ready(&mut b, Runner);
    check_grip(&b, false);
    play(&mut b, "jarogniew_mercs");
    ready(&mut b, Runner);
    check_grip(&b, true);
    exact(&mut b, Action::RemoveTag);
    check_grip(&b, false);
}

#[test]
fn sync_taxes_tag_removal_then_flips_for_a_free_resource_trash() {
    let mut b = board(
        "sync_everything_everywhere",
        json!({}),
        &["rogue_trading"],
        &["jarogniew_mercs", "jarogniew_mercs"],
    );
    play(&mut b, "jarogniew_mercs");
    exact(&mut b, Action::RemoveTag);
    assert_eq!(b.game.runner.credits, 17);
    play(&mut b, "jarogniew_mercs");
    end_runner(&mut b);
    ready(&mut b, Corp);
    let bank = b.game.corp.credits;
    activate_identity(&mut b);
    b.choose(|a| a["kind"] == "trash-resource" && a["id"] == "rogue_trading");
    assert_eq!(b.game.corp.credits, bank);
    assert!(!b.game.rig.iter().any(|p| p.id.name() == "rogue_trading"));
}

#[test]
fn acme_trashes_rachel_at_outer_ice_without_adding_a_tag() {
    let mut b = board(
        "acme_consulting_the_truth_you_need",
        ice("ice_wall"),
        &["rachel_beckman"],
        &[],
    );
    run_at(&mut b, "hq");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 0);
    assert!(!b.game.rig.iter().any(|p| p.id.name() == "rachel_beckman"));
}

#[test]
fn gagarin_quotes_access_before_revealing_the_agenda() {
    for pay in [true, false] {
        let mut b = board(
            "gagarin_deep_space_expanding_the_horizon",
            remote("offworld_office"),
            &[],
            &[],
        );
        run_at(&mut b, "remote1");
        until(&mut b, |b| {
            b.game
                .run
                .as_ref()
                .is_some_and(|r| matches!(r.phase, Window::RootFee { .. }))
        });
        assert_eq!(b.game.side, Runner);
        assert!(!frame(&b, Runner).to_string().contains("offworld_office"));
        boolean(&mut b, pay);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, if pay { 19 } else { 20 });
        assert_eq!(b.game.runner.points, if pay { 2 } else { 0 });
    }
}

#[test]
fn chronos_can_select_or_decline_the_first_net_damage_card_once_per_turn() {
    for inspect in [true, false] {
        let mut b = board(
            "chronos_protocol_selective_mind_mapping",
            ice("wall_of_thorns"),
            &[],
            &["cleaver"],
        );
        let target = b
            .game
            .runner
            .hand
            .iter()
            .find(|p| p.id.name() == "cleaver")
            .unwrap()
            .uid;
        run_at(&mut b, "hq");
        until(&mut b, |b| {
            b.game
                .prevention
                .as_ref()
                .is_some_and(|p| matches!(p.inspection, Some(Inspection::Offer)))
        });
        assert!(
            !frame(&b, Corp)["runner"]["hand"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["id"] == "cleaver")
        );
        boolean(&mut b, inspect);
        if inspect {
            choose(&mut b, target);
            assert!(has(&b.game.runner.discard, target));
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), 3);
        run_at(&mut b, "hq");
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), 1);
    }
}

#[test]
fn declining_skorpios_leaves_it_available_for_a_later_batch() {
    let mut b = board(
        "skorpios_defense_systems_persuasive_power",
        ice("wall_of_thorns"),
        &[],
        &[],
    );
    for remove in [false, true] {
        ready(&mut b, Runner);
        let grip = |b: &Board| b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
        let before = grip(&b);
        let heap_count = b.game.runner.discard.len();
        run_at(&mut b, "hq");
        until(&mut b, |b| {
            matches!(
                b.game.prompt.map(|p| p.effect),
                Some(Effect::Corp(CorpEffect::ReplaceHeapTrash))
            )
        });
        let choices: Vec<_> = b
            .offers()
            .into_iter()
            .filter(|a| a["kind"] == "select")
            .collect();
        assert_eq!(choices.len(), 2);
        // Damage selected real physical targets. No card moves before the
        // Corp answers, and the rest of the grip stays private.
        assert_eq!(grip(&b), before);
        assert_eq!(b.game.runner.discard.len(), heap_count);
        let menu = b.game.actions();
        let observed = b.game.observe(Corp, &menu).unwrap();
        assert_eq!(observed.runner.hand_size, before.len());
        assert!(observed.runner.visible_hand.is_empty());
        let view = crate::view::view(&b.game, Corp, &menu);
        let hidden = view["runner"]["hand"].as_array().unwrap();
        assert_eq!(hidden.len(), before.len());
        assert!(hidden.iter().all(|p| p.get("id").is_none()));
        let targets: Vec<_> = menu
            .iter()
            .filter_map(|a| match a {
                Action::Select(uid) => Some(*uid),
                _ => None,
            })
            .collect();
        assert_eq!(targets.len(), 2);
        assert_ne!(targets[0], targets[1]);
        for (&uid, choice) in targets.iter().zip(&choices) {
            assert_eq!(choice["id"], b.game.piece(uid).unwrap().id.name());
            assert!(choice.get("card").is_none());
        }
        let remaining: Vec<_> = before
            .into_iter()
            .filter(|uid| !targets.contains(uid))
            .collect();
        assert_eq!(remaining.len() + 2, hidden.len());
        let mut stale = b.reopen().game;
        let losses = stale.queue.iter_mut().find_map(|task| match task {
            crate::effects::Task::DamageLosses { losses, .. } => Some(losses),
            _ => None,
        });
        let losses = losses.unwrap();
        losses[1] = losses[0];
        assert_eq!(
            stale.bind(&b.seed, b.game.formats.each_ref().map(String::as_str)),
            Err("Invalid pending damage batch")
        );
        if remove {
            exact(&mut b, Action::Select(targets[1]));
        } else {
            decline(&mut b);
        }
        ready(&mut b, Runner);
        assert_eq!(grip(&b), remaining);
        let heap = &b.game.runner.discard;
        assert_eq!(heap.len(), if remove { 3 } else { 2 });
        assert!(heap.iter().any(|p| p.uid == targets[0]));
        assert_eq!(heap.iter().any(|p| p.uid == targets[1]), !remove);
        assert_eq!(
            b.game.runner.removed.iter().any(|p| p.uid == targets[1]),
            remove
        );
    }
}

#[test]
fn smoke_funds_only_the_first_wall_break() {
    let mut b = board(
        "ele_smoke_scovak_cynosure_of_the_net",
        ice("ice_wall"),
        &["corroder"],
        &[],
    );
    for remaining in [20, 19] {
        encounter_hq(&mut b);
        b.choose(|a| a["id"] == "corroder" && a["breakCount"].is_number());
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.credits, remaining);
        assert_eq!(b.game.runner.identity.credits, 0);
    }
}

#[test]
fn whizzard_funds_three_of_the_four_credits_to_trash_pad() {
    let mut b = board("whizzard_master_gamer", remote("pad_campaign"), &[], &[]);
    run_at(&mut b, "remote1");
    trash_accessed(&mut b);
    assert_eq!(b.game.runner.credits, 19);
    assert_eq!(b.game.runner.identity.credits, 0);
    assert!(
        b.game
            .corp
            .discard
            .iter()
            .any(|p| p.id.name() == "pad_campaign")
    );
}

#[test]
fn because_we_built_it_funds_ice_advancement_but_not_agendas() {
    let mut b = board(
        "weyland_consortium_because_we_built_it",
        json!({"servers":[{"id":"hq","ice":["ice_wall"]},{"id":"remote1","root":["offworld_office"]}]}),
        &[],
        &[],
    );
    ready(&mut b, Corp);
    for print in ["offworld_office", "ice_wall"] {
        b.choose(|a| a["kind"] == "advance" && a["id"] == print);
        assert_eq!(b.game.corp.credits, 4);
    }
    assert_eq!(b.game.corp.identity.credits, 0);
}

#[test]
fn making_news_spends_two_recurring_credits_on_the_hunter_trace() {
    let mut b = board("nbn_making_news", ice("hunter"), &[], &[]);
    ready(&mut b, Runner);
    let bank = b.game.corp.credits;
    run_at(&mut b, "hq");
    bids(&mut b, 3, 0);
    assert_eq!(b.game.corp.credits, bank - 1);
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn nisei_refunds_one_after_snowflake_reveals_the_psi_bids() {
    let mut b = board(
        "nisei_division_the_next_generation",
        ice("snowflake"),
        &[],
        &[],
    );
    ready(&mut b, Runner);
    let bank = b.game.corp.credits;
    run_at(&mut b, "hq");
    bids(&mut b, 2, 0);
    assert_eq!(b.game.corp.credits, bank - 1);
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn gamenet_gains_one_when_tollbooth_charges_the_runner_three() {
    let mut b = board("gamenet_where_dreams_are_real", ice("tollbooth"), &[], &[]);
    ready(&mut b, Runner);
    let bank = b.game.corp.credits;
    run_at(&mut b, "hq");
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.credits, bank + 1);
    assert_eq!(b.game.runner.credits, 17);
}

#[test]
fn gamenet_receives_one_reward_only_after_the_runner_funds_the_entire_toll() {
    let mut b = board(
        "gamenet_where_dreams_are_real",
        ice("tollbooth"),
        &["touchstone"],
        &[],
    );
    play(&mut b, "sure_gamble");
    ready(&mut b, Runner);
    b.game.manual_funding[Runner as usize] = true;
    let bank = b.game.corp.credits;
    run_at(&mut b, "hq");
    until(&mut b, |b| b.game.funding.is_some());
    assert_eq!(b.game.corp.credits, bank);
    for hardware in [0, 1] {
        let mut fork = b.reopen();
        exact(&mut fork, Action::Funding(hardware));
        ready(&mut fork, Runner);
        assert_eq!(fork.game.runner.credits, 21 + hardware);
        assert_eq!(fork.game.rig[0].credits, 1 - hardware);
        assert_eq!(fork.game.corp.credits, bank + 1);
    }
}

#[test]
fn industrial_genomics_charges_for_both_facedown_discards() {
    let mut b = board(
        "industrial_genomics_growing_solutions",
        remote("pad_campaign"),
        &[],
        &[],
    );
    ready(&mut b, Corp);
    b.kind("draw");
    run_at(&mut b, "remote1");
    assert_eq!(b.game.corp.discard.len(), 2);
    assert!(b.game.corp.discard.iter().all(|p| !p.faceup));
    trash_accessed(&mut b);
    assert_eq!(b.game.runner.credits, 14);
}

#[test]
fn kit_allows_a_decoder_to_break_only_the_first_barrier_encounter() {
    let mut b = board(
        "rielle_kit_peddler_transhuman",
        ice("ice_wall"),
        &["gordian_blade"],
        &[],
    );
    let decoder = |a: &Value| a["id"] == "gordian_blade" && a["breakCount"].is_number();
    encounter_hq(&mut b);
    b.choose(decoder);
    ready(&mut b, Runner);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    encounter_hq(&mut b);
    assert!(!b.offers().iter().any(decoder));
    ready(&mut b, Runner);
    assert_eq!(b.game.this_turn.successful.len(), 1);
}

#[test]
fn stronger_together_boosts_the_encountered_bioroid() {
    let mut b = board(
        "haas_bioroid_stronger_together",
        ice("viktor_1_0"),
        &["gordian_blade"],
        &[],
    );
    encounter_hq(&mut b);
    let uid = b.game.run.as_ref().unwrap().ice.unwrap();
    let printed = b.game.piece(uid).unwrap().id.card().strength.unwrap();
    assert_eq!(crate::run::strength(&b.game, uid), Some(printed + 1));
}

#[test]
fn reina_increases_only_the_first_ice_rez_cost() {
    let mut b = board(
        "reina_roja_freedom_fighter",
        json!({"servers":[{"id":"hq","ice":["ice_wall"]},{"id":"rd","ice":["ice_wall"]}]}),
        &[],
        &[],
    );
    ready(&mut b, Runner);
    let bank = b.game.corp.credits;
    for (server, total) in [("hq", 2), ("rd", 3)] {
        run_at(&mut b, server);
        until(&mut b, |b| b.offers().iter().any(|a| a["kind"] == "rez"));
        b.kind("rez");
        ready(&mut b, Runner);
        assert_eq!(b.game.corp.credits, bank - total);
    }
}

#[test]
fn jesminder_cannot_pay_a_prevented_funhouse_tag_to_continue() {
    let mut b = board(
        "jesminder_sareen_girl_behind_the_curtain",
        ice("funhouse"),
        &[],
        &[],
    );
    run_at(&mut b, "hq");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 0);
    assert!(b.game.this_turn.successful.is_empty());
}

#[test]
fn hoshikos_digital_reverse_unlocks_the_extra_dreamnet_payout() {
    let mut b = board(
        "hoshiko_shiro_untold_protagonist",
        json!({}),
        &["dreamnet"],
        &[],
    );
    run_at(&mut b, "rd");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 20);
    end_runner(&mut b);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 24);
    run_at(&mut b, "rd");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 25);
}

#[test]
fn sunnys_link_alone_funds_underworld_contact() {
    let mut b = board(
        "sunny_lebeau_security_specialist",
        json!({}),
        &["underworld_contact"],
        &[],
    );
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 21);
}

#[test]
fn harmony_and_issuaq_can_win_starter_by_scoring_five_points() {
    for (print, wait) in [
        ("harmony_medtech_biomedical_pioneer", false),
        ("issuaq_adaptics_sustaining_diversity", true),
    ] {
        let mut setup = remote("project_atlas");
        setup["corp"] = json!({"scoredAgenda":"bellona"});
        let mut b = board(print, setup, &[], &[]);
        ready(&mut b, Corp);
        for _ in 0..3 {
            b.kind("advance");
        }
        if wait {
            end_runner(&mut b);
            ready(&mut b, Corp);
        }
        b.kind("score");
        assert_eq!(b.game.corp.points, 5);
        until(&mut b, |b| b.game.winner.is_some());
        assert_eq!(b.game.winner, Some(Corp), "{print}");
    }
}

#[test]
fn chaos_theory_installs_the_fifth_memory_unit_without_trashing() {
    let mut b = board(
        "chaos_theory_wunderkind",
        json!({}),
        &["magnum_opus", "gordian_blade", "corroder"],
        &["leech"],
    );
    play(&mut b, "leech");
    ready(&mut b, Runner);
    assert_eq!(b.game.rig.len(), 4);
    assert!(b.game.runner.discard.is_empty());
}

#[test]
fn light_the_fire_trashing_two_cards_opens_a_single_ctm_trace() {
    let mut b = board(
        "nbn_controlling_the_message",
        json!({"servers":[{"id":"remote1","root":["pad_campaign","anoetic_void"]}]}),
        &["light_the_fire"],
        &[],
    );
    act(&mut b, "light_the_fire");
    until(&mut b, |b| {
        b.game.side == Corp && b.game.actions().contains(&Action::Answer(true))
    });
    boolean(&mut b, true);
    assert_eq!(frame(&b, Corp)["traceBid"]["base"], 4);
    bids(&mut b, 0, 0);
    assert_eq!(b.game.runner.tags, 1);
    for print in ["pad_campaign", "anoetic_void"] {
        assert!(b.game.corp.discard.iter().any(|p| p.id.name() == print));
    }
}

#[test]
fn hyoubu_rewards_only_the_first_of_the_stack_and_grip_reveals() {
    let mut b = board("hyoubu_institute_absolute_clarity", json!({}), &[], &[]);
    ready(&mut b, Corp);
    use trace7_cards::orders::modes::ModeId::{Grip, Stack};
    for pile in [Stack, Grip] {
        activate_identity(&mut b);
        exact(&mut b, Action::CorpChoice(Choice::Mode(pile)));
        assert_eq!(b.game.corp.credits, 6);
    }
}
