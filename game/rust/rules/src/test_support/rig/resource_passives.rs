//! The passive effects in resourcesPassives.test.ts are applied through
//! the full setup, including the Corp's opening turn and automatic draws.
use super::{
    resource_table::{deal, end_runner, play, ready, until},
    *,
};
use crate::{
    Side::{Corp, Runner},
    runner,
};

fn can_play(b: &Board, print: &str) -> bool {
    b.offers()
        .iter()
        .any(|a| a["kind"] == "play" && a["id"] == print)
}

// resourcesPassives:6
#[test]
fn both_sides_get_the_extra_click_and_genetics_replaces_both_lost_clicks() {
    let mut b = deal(
        &[
            "akshara_sareen",
            "adjusted_chronotype",
            "gene_conditioning_shoppe",
            "wyldside",
            "beach_party",
            "public_sympathy",
        ],
        &[],
        json!({}),
    );
    ready(&mut b, Corp);
    assert_eq!(b.game.corp.clicks, 4);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.clicks, 5);
    assert_eq!(b.game.runner.hand.len(), 7);
    assert_eq!(runner::hand_size(&b.game), 12);
}

// resourcesPassives:23
#[test]
fn only_the_first_basic_draw_receives_the_additional_genetics_bonuses() {
    use crate::Occurrence::{Credits, Draw};
    let mut b = deal(
        &[
            "symmetrical_visage",
            "verbal_plasticity",
            "laguna_velasco_district",
        ],
        &[],
        json!({}),
    );
    ready(&mut b, Runner);
    let visage = b
        .game
        .rig
        .iter()
        .find(|p| p.id.name() == "symmetrical_visage")
        .unwrap()
        .uid;
    b.kind("draw");
    assert_eq!(b.game.runner.hand.len(), 8);
    let mut events = b.game.activity().events.iter();
    let reward = events
        .find(|e| matches!(&e.fact, Credits(t) if t.side == Runner && t.delta == 1))
        .unwrap();
    assert_eq!(reward.origin.cause.source().unwrap().uid, visage);
    assert!(events.any(|e| matches!(e.fact, Draw { side: Runner, .. })));
    b.kind("draw");
    assert!(
        !b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Credits(_)))
    );
    assert_eq!(b.game.runner.hand.len(), 10);
    assert_eq!(b.game.runner.credits, 21);
}

// resourcesPassives:33
#[test]
fn a_single_tax_applies_to_both_the_operation_and_the_event() {
    let mut b = deal(&["donut_taganes"], &[], json!({"corp":{"credits":6}}));
    ready(&mut b, Corp);
    b.choose(|a| a["kind"] == "play" && a["id"] == "hedge_fund");
    assert_eq!(b.game.corp.credits, 9);
    play(&mut b, "sure_gamble");
    assert_eq!(b.game.runner.credits, 23);
}

// resourcesPassives:42
#[test]
fn the_cybernetic_install_uses_recurring_credits_and_prevents_core_damage() {
    let mut b = deal(&["inside_man", "chrome_parlor"], &["brain_cage"], json!({}));
    play(&mut b, "brain_cage");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 20);
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(b.game.runner.hand.len(), 4);
    assert_eq!(runner::hand_size(&b.game), 8);
}

// resourcesPassives:53
#[test]
fn the_second_link_unlocks_clearance_and_discounts_an_install() {
    for card in ["the_helpful_ai", "maxwell_james", "cybertrooper_talut"] {
        let hand = [
            "borrowed_satellite",
            "globalsec_security_clearance",
            "jak_sinclair",
        ];
        let mut b = deal(&[card], &hand, json!({}));
        ready(&mut b, Runner);
        assert!(!can_play(&b, hand[1]));
        for id in hand {
            play(&mut b, id);
        }
        assert_eq!(b.game.runner.credits, 14, "{card}");
        assert_eq!(runner::hand_size(&b.game), 6);
    }
}

// resourcesPassives:64
#[test]
fn damage_protection_blocks_a_damage_cost_without_reducing_the_grip() {
    let mut b = deal(
        &["guru_davinder"],
        &[],
        json!({"servers":[{"id":"remote1","root":["obokata_protocol"]}]}),
    );
    ready(&mut b, Runner);
    b.run("remote1");
    until(&mut b, |b| {
        b.offers().iter().any(|a| a["access"].is_string())
    });
    assert!(!b.offers().iter().any(|a| a["access"] == "steal"));
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 0);
    assert_eq!(b.game.runner.hand.len(), 5);
}

// resourcesPassives:74
#[test]
fn both_subtypes_are_needed_for_the_grip_bonus_but_each_hosted_card_is_discounted() {
    let cards = ["trickster_taka", "kati_jones"];
    let mut b = deal(&["hackerspace"], &cards, json!({}));
    let host = installed(&b, "hackerspace").unwrap().uid;
    for card in cards {
        let target = play(&mut b, card);
        let uid = b.game.uid(host);
        b.choose(|a| a["card"] == uid);
        ready(&mut b, Runner);
        assert_eq!(b.game.piece(target).unwrap().host, Some(host));
        assert_eq!(
            runner::hand_size(&b.game),
            if card == "kati_jones" { 7 } else { 5 }
        );
    }
    assert_eq!(b.game.runner.credits, 19);
}

// resourcesPassives:88
#[test]
fn program_protection_can_spend_the_construct_or_a_matching_card_from_the_grip() {
    for print in ["dummy_box", "sacrificial_construct"] {
        for yes in [true, false] {
            let mut b = deal(
                &[print, "leech"],
                &["unity", "cleaver"],
                json!({"servers":[{"id":"rd","ice":["rototurret"]}],"corp":{"readyIce":"rd"}}),
            );
            let uid = b.game.uid(installed(&b, "leech").unwrap().uid);
            ready(&mut b, Runner);
            b.run("rd");
            until(&mut b, |b| {
                b.offers()
                    .iter()
                    .any(|a| a["kind"] == "select" && a["card"] == uid)
            });
            b.choose(|a| a["card"] == uid);
            until(&mut b, |b| {
                b.offers().iter().any(|a| a["mode"] == "decline")
            });
            if yes {
                b.choose(|a| a["card"] == uid);
            } else {
                b.decline();
            }
            if yes && print == "dummy_box" {
                b.card("unity");
            }
            ready(&mut b, Runner);
            assert_eq!(installed(&b, "leech").is_some(), yes);
            assert_eq!(pile(&b.game.runner.discard).contains(&"leech"), !yes);
            assert_eq!(
                installed(&b, print).is_some(),
                !(yes && print == "sacrificial_construct")
            );
            assert_eq!(
                pile(&b.game.runner.discard).contains(&"unity"),
                yes && print == "dummy_box"
            );
            assert!(pile(&b.game.runner.hand).contains(&"cleaver"));
        }
    }
}

// resourcesPassives:124
#[test]
fn trash_recurring_credits_can_pay_the_access_removal_price() {
    let mut b = deal(
        &["salsette_slums", "scrubber"],
        &[],
        json!({"servers":[{"id":"remote1","root":["pad_campaign"]}],"runner":{"credits":2}}),
    );
    ready(&mut b, Runner);
    b.run("remote1");
    until(&mut b, |b| {
        b.offers().iter().any(|a| a["access"].is_string())
    });
    // An actual-trash restriction is narrower than a trash-price credit.
    // Keep the ordinary trash affordable but leave the removal unaffordable.
    let mut restricted = b.reopen();
    let scrubber = installed(&restricted, "scrubber").unwrap().uid;
    restricted.game.piece_mut(scrubber).unwrap().credits = 0;
    restricted.game.runner.identity.id = id("whizzard_master_gamer").unwrap();
    restricted.game.runner.identity.credits = 3;
    let menu = restricted.offers();
    assert!(menu.iter().any(|a| a["access"] == "trash"));
    assert!(!menu.iter().any(|a| a["accessSource"] == "salsette_slums"));

    b.choose(|a| a["accessSource"] == "salsette_slums");
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.piece(scrubber).unwrap().credits, 0);
    assert!(!pile(&b.game.corp.discard).contains(&"pad_campaign"));
}

// resourcesPassives:157
#[test]
fn the_outer_ice_surcharge_applies_to_install_and_rez_and_strength_recovers_after_the_encounter() {
    let mut b = deal(
        &[
            "network_exchange",
            "hernando_cortez",
            "xanadu",
            "ice_carver",
            "cleaver",
        ],
        &[],
        json!({
            "servers":[{"id":"rd","ice":["ice_wall"]}],
            "corp":{"hand":["ice_wall"],"credits":15}
        }),
    );
    ready(&mut b, Corp);
    let wall = b
        .game
        .corp
        .hand
        .iter()
        .find(|p| p.id.name() == "ice_wall")
        .unwrap()
        .uid;
    let card = b.game.uid(wall);
    b.choose(|a| a["kind"] == "play" && a["card"] == card && a["server"] == "rd");
    b.decline();
    ready(&mut b, Corp);
    assert_eq!(b.game.corp.credits, 13);
    ready(&mut b, Runner);
    let bank = b.game.corp.credits;
    b.run("rd");
    until(&mut b, |b| b.offers().iter().any(|a| a["kind"] == "rez"));
    b.kind("rez");
    until(&mut b, |b| b.game.window() == Some("encounter-ice"));
    assert_eq!(b.game.corp.credits, bank - 3);
    assert_eq!(run::strength(&b.game, wall), Some(0));
    ready(&mut b, Runner);
    assert_eq!(run::strength(&b.game, wall), Some(1));
}

// resourcesPassives:179
#[test]
fn only_the_first_expenditure_to_zero_gets_refunded() {
    let mut b = deal(
        &["order_of_sol"],
        &["leech", "leech"],
        json!({"runner":{"credits":1}}),
    );
    play(&mut b, "leech");
    assert_eq!(b.game.runner.credits, 1);
    play(&mut b, "leech");
    assert_eq!(b.game.runner.credits, 0);
}

// resourcesPassives:226
#[test]
fn the_hq_success_and_bad_publicity_unlock_separate_installs() {
    let mut b = deal(
        &["tallie_perrault"],
        &["investigative_journalism", "political_operative"],
        json!({"corp":{"hand":["subliminal_messaging"]}}),
    );
    ready(&mut b, Runner);
    assert!(!can_play(&b, "political_operative") && !can_play(&b, "investigative_journalism"));
    b.run("hq");
    play(&mut b, "political_operative");
    assert!(!can_play(&b, "investigative_journalism"));
    end_runner(&mut b);
    ready(&mut b, Corp);
    b.choose(|a| a["kind"] == "play" && a["id"] == "subliminal_messaging");
    until(&mut b, |b| b.offers().iter().any(|a| a["answer"] == true));
    b.answer(true);
    play(&mut b, "investigative_journalism");
    assert!(
        installed(&b, "political_operative").is_some()
            && installed(&b, "investigative_journalism").is_some()
    );
}

// resourcesPassives:262
#[test]
fn paying_a_toll_from_hardware_charges_both_resources() {
    let mut b = deal(
        &["the_back", "the_twinning", "touchstone"],
        &[],
        json!({"servers":[{"id":"hq","ice":["tollbooth"]}],"corp":{"readyIce":"hq"}}),
    );
    play(&mut b, "sure_gamble");
    ready(&mut b, Runner);
    b.run("hq");
    until(&mut b, |b| b.game.funding.is_some());
    b.choose(|a| a["mode"] == 1);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, 22);
    for print in ["the_back", "the_twinning"] {
        assert_eq!(installed(&b, print).unwrap().power, 1);
    }
}

// resourcesPassives:112
#[test]
fn the_firing_order_can_stop_the_run_before_or_after_damage() {
    for stop_first in [true, false] {
        let mut b = deal(
            &["street_magic"],
            &[],
            json!({
                "servers":[{"id":"rd","ice":["wall_of_thorns"]}],
                "corp":{"readyIce":"rd"}
            }),
        );
        ready(&mut b, Runner);
        b.run("rd");
        until(&mut b, |b| {
            b.offers().iter().any(|a| a["orderSub"].is_number())
        });
        b.choose(|a| a["orderSub"] == u8::from(stop_first));
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.hand.len(), if stop_first { 5 } else { 3 });
        assert!(b.game.this_turn.successful.is_empty());
    }
}

// resourcesPassives:133
#[test]
fn a_tagged_runner_can_prevent_trash_after_both_additional_prices_are_paid() {
    for protect in [true, false] {
        let mut b = deal(
            &[
                "wireless_net_pavilion",
                "manuel_lattes_de_moura",
                "fall_guy",
            ],
            &["jarogniew_mercs"],
            json!({"corp":{"scoredAgenda":"bellona"}}),
        );
        let print = "manuel_lattes_de_moura";
        let target = installed(&b, print).unwrap().uid;
        let uid = b.game.uid(target);
        play(&mut b, "jarogniew_mercs");
        end_runner(&mut b);
        ready(&mut b, Corp);
        assert!(
            !b.offers()
                .iter()
                .any(|a| a["kind"] == "trash-resource" && a["id"] == "jarogniew_mercs")
        );
        let (bank, size) = (b.game.corp.credits, b.game.corp.hand.len());
        let mut empty = b.reopen();
        empty.game.corp.hand.clear();
        assert!(!empty.game.actions().contains(&crate::Action::trash(target)));
        let terms = b.game.action_terms(&crate::Action::trash(target));
        assert_eq!(terms.credits, Some(4));
        assert_eq!(terms.trash_from_hq(), Some(1));
        b.choose(|a| a["kind"] == "trash-resource" && a["card"] == uid);
        let hq = b.game.uid(b.game.corp.hand[0].uid);
        b.choose(|a| a["card"] == hq);
        until(&mut b, |b| {
            matches!(b.game.runner_pending, Some(runner::Pending::Protection(_)))
        });
        if protect {
            b.choose(|a| a["card"] == uid);
        } else {
            b.decline();
        }
        ready(&mut b, Corp);
        assert_eq!(b.game.corp.credits, bank - 4);
        assert_eq!(b.game.corp.hand.len(), size - 1);
        assert_eq!(installed(&b, print).is_some(), protect);
        assert_eq!(pile(&b.game.runner.discard).contains(&print), !protect);
        assert_eq!(installed(&b, "fall_guy").is_some(), !protect);
    }
}

// resourcesPassives:187
#[test]
fn two_attempts_to_trash_a_chip_can_be_paid_then_prevented_by_sacrificing_the_protector() {
    let print = "llds_energy_regulator";
    let mut b = deal(
        &[print, "akamatsu_mem_chip"],
        &[],
        json!({"servers":[{"id":"rd","ice":["zed_2_0"]}],"corp":{"readyIce":"rd"}}),
    );
    let target = installed(&b, "akamatsu_mem_chip").unwrap().uid;
    let uid = b.game.uid(target);
    ready(&mut b, Runner);
    b.run("rd");
    for cash in [true, false] {
        until(&mut b, |b| {
            b.offers()
                .iter()
                .any(|a| a["kind"] == "select" && a["card"] == uid)
        });
        b.choose(|a| a["card"] == uid);
        until(&mut b, |b| {
            matches!(b.game.runner_pending, Some(runner::Pending::Protection(_)))
        });
        b.choose(|a| a["card"] == uid);
        let menu = b.game.actions();
        assert_eq!(
            menu,
            [
                crate::Action::Runner(runner::Choice::Amount(0)),
                crate::Action::Runner(runner::Choice::Amount(1))
            ]
        );
        b.choose_index(usize::from(!cash), None);
        assert_eq!(b.game.runner.credits, 17);
        assert_eq!(installed(&b, print).is_some(), cash);
    }
    ready(&mut b, Runner);
    assert_eq!(installed(&b, "akamatsu_mem_chip").unwrap().uid, target);
}

// resourcesPassives:208
#[test]
fn the_third_counter_lifts_the_corp_victory_block_in_a_starter_game() {
    let mut b = deal(
        &["the_black_file"],
        &[],
        json!({
            "corp":{"scoredAgenda":"vanity_project"},
            "servers":[{"id":"remote1","root":["project_atlas"]}],
            "rigPower":{"the_black_file":1}
        }),
    );
    ready(&mut b, Corp);
    for _ in 0..3 {
        b.kind("advance");
    }
    b.kind("score");
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.points, 6);
    assert_eq!(b.game.winner, None);
    end_runner(&mut b);
    until(&mut b, |b| b.game.winner.is_some());
    assert_eq!(b.game.winner, Some(Corp));
    assert!(installed(&b, "the_black_file").is_none());
}

// resourcesPassives:244
#[test]
fn the_borrowed_identity_replenishes_only_on_the_next_turn_and_pays_for_a_break() {
    let mut b = deal(
        &["corroder"],
        &["dj_fenris"],
        json!({"servers":[{"id":"hq","ice":["ice_wall"]}],"corp":{"readyIce":"hq"}}),
    );
    let dj = play(&mut b, "dj_fenris");
    let identity = id("ele_smoke_scovak_cynosure_of_the_net").unwrap();
    let smoke = crate::Action::Name(identity);
    until(&mut b, |b| b.game.actions().contains(&smoke));
    let index = b.game.actions().iter().position(|a| a == &smoke).unwrap();
    b.choose_index(index, None);
    assert_eq!(b.game.piece(dj).unwrap().credits, 0);
    end_runner(&mut b);
    ready(&mut b, Runner);
    let bank = b.game.runner.credits;
    assert_eq!(b.game.piece(dj).unwrap().credits, 1);
    b.run("hq");
    until(&mut b, |b| b.game.window() == Some("encounter-ice"));
    b.choose(|a| a["id"] == "corroder" && a["breakCount"].is_number());
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, bank);
    assert_eq!(b.game.piece(dj).unwrap().credits, 0);
    assert!(!b.game.this_turn.successful.is_empty());
}
