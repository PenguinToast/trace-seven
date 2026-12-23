//! Paid installation, timing and duration cases from hardwareTurns.test.ts.
use super::{
    runner_table::{Pick::*, Table},
    *,
};
use crate::{Occurrence, Side, runner};

// hardwareTurns:20
#[test]
fn paid_installations_pay_damage_load_their_counters_and_apply_their_bonuses() {
    for (print, power, meat, core) in [
        ("airbladex_jsrf_ed", 3, 0, 0),
        ("plascrete_carapace", 4, 0, 0),
        ("poison_vial", 3, 0, 0),
        ("marrow", 0, 0, 1),
        ("brain_cage", 0, 0, 1),
        ("basilar_synthgland_2kvj", 0, 0, 2),
        ("skulljack", 0, 0, 1),
        ("ghosttongue", 0, 0, 1),
        ("hippocampic_mechanocytes", 2, 1, 0),
        ("net_ready_eyes", 0, 2, 0),
        ("titanium_ribs", 0, 2, 0),
    ] {
        let mut t = Table::new(print);
        let [a, b, c] = [(); 3].map(|_| t.add("sure_gamble"));
        if print == "titanium_ribs" {
            t.play_with(&[Card(a), Card(b)]);
            assert_eq!(t.copies(), [c]);
        } else {
            t.play();
        }
        let g = &t.b.game;
        assert_eq!(g.runner.credits, t.balance, "{print}");
        assert_eq!(t.piece().power, power, "{print}");
        assert_eq!(g.runner.core, core, "{print}");
        assert_eq!(g.runner.hand.len(), 3 - meat - usize::from(core), "{print}");
        if matches!(print, "marrow" | "brain_cage" | "hippocampic_mechanocytes") {
            assert_eq!(runner::hand_size(g), 7);
        }
        if print == "ghosttongue" {
            assert_eq!(runner::cost(g, &g.runner.hand[0]), 4);
        }
        if print == "basilar_synthgland_2kvj" {
            t.end_turn();
            t.end_turn();
            assert_eq!(t.b.game.runner.clicks, 5);
        }
    }
}

// hardwareTurns:40
#[test]
fn installing_with_existing_tags_does_not_charge_another_tag() {
    for tags in [0, 2] {
        let mut t = Table::new("borrowed_goods");
        t.b.game.runner.tags = tags;
        t.play();
        assert_eq!(t.b.game.runner.tags, tags.max(1));
        assert_eq!(runner::max_memory(&t.b.game), 5);
    }
}

// hardwareTurns:51
#[test]
fn draw_and_charge_conditions_are_checked_at_each_turn_boundary() {
    for print in ["amanuensis", "ubax", "vigil"] {
        for yes in [false, true] {
            let mut t = Table::new(print);
            t.b.game.runner.tags = u16::from(yes);
            if yes {
                for _ in 0..4 {
                    t.add("ice_wall");
                }
            }
            t.play();
            t.end_turn();
            t.end_turn();
            assert_eq!(
                t.copies().len(),
                usize::from(print == "ubax" || print == "vigil" && yes),
                "{print} {yes}"
            );
            assert_eq!(t.piece().power, i16::from(print == "amanuensis" && yes));
        }
    }
}

// hardwareTurns:65
#[test]
fn only_the_first_run_event_refunds_a_click_or_adds_a_credit() {
    for print in ["swift", "touchstone"] {
        let mut t = Table::new(print);
        let events = [(); 2].map(|_| t.add("legwork"));
        t.play();
        for event in events {
            t.play_card(event, &[]);
        }
        assert_eq!(t.b.game.runner.clicks, if print == "swift" { 4 } else { 3 });
        assert_eq!(t.piece().credits, i16::from(print == "touchstone"));
    }
}

// hardwareTurns:77
#[test]
fn two_new_remotes_on_the_corp_turn_give_two_reactions() {
    for print in ["astrolabe", "hijacked_router"] {
        let mut t = Table::new(print);
        let pads = [(); 2].map(|_| t.add("pad_campaign"));
        t.play();
        t.end_turn();
        for pad in pads {
            let uid = t.b.game.uid(pad);
            t.b.choose(|a| a["kind"] == "play" && a["server"] == "new" && a["card"] == uid);
            t.finish(&[]);
        }
        assert_eq!(t.copies().len(), if print == "astrolabe" { 2 } else { 0 });
        assert_eq!(
            t.b.game.corp.credits,
            if print == "hijacked_router" { 28 } else { 30 }
        );
    }
}

// hardwareTurns:87
#[test]
fn the_meat_shield_applies_once_in_a_turn() {
    let mut t = Table::new("muresh_bodysuit");
    let a = t.add("pan_weave");
    let b = t.add("net_ready_eyes");
    t.add("diesel");
    t.add("diesel");
    t.play();
    t.play_card(a, &[]);
    assert_eq!(t.copies().len(), 3);
    t.play_card(b, &[]);
    assert!(t.copies().is_empty());
}

// hardwareTurns:100
#[test]
fn the_first_installed_program_refunds_one_click_until_a_failed_run_trashes_the_source() {
    let mut t = Table::new("autoscripter");
    let a = t.add("cleaver");
    let b = t.add("torch");
    t.rez("ice_wall");
    t.play();
    t.play_card(a, &[]);
    t.play_card(b, &[]);
    assert_eq!(t.b.game.runner.clicks, 4);
    t.run("hq", &[]);
    assert!(t.discarded(t.source));
}

// hardwareTurns:113
#[test]
fn the_installation_counter_persists_and_the_processor_boost_expires() {
    let mut t = Table::new("grimoire");
    let b = t.add("cleaver");
    let v = t.add("datasucker");
    t.rig("llds_processor");
    t.play();
    t.play_card(b, &[]);
    t.play_card(v, &[]);
    assert_eq!(t.b.game.piece(v).unwrap().virus, 1);
    assert_eq!(run::strength(&t.b.game, b), Some(4));
    t.end_turn();
    assert_eq!(run::strength(&t.b.game, b), Some(3));
}

// hardwareTurns:128
#[test]
fn the_draw_ability_pays_the_right_cost_and_takes_the_right_physical_cards() {
    for print in ["zer0", "sports_hopper", "window", "mache"] {
        let mut t = Table::new(print);
        if print == "zer0" {
            t.add("diesel");
        }
        t.play();
        if print == "mache" {
            t.b.game.piece_mut(t.source).unwrap().power = 3;
        }
        let deck = &t.b.game.runner.deck;
        let n = match print {
            "sports_hopper" => 3,
            "zer0" => 2,
            _ => 1,
        };
        let expected = if print == "window" {
            &deck[deck.len() - 1..]
        } else {
            &deck[..n]
        };
        let ids: Vec<_> = expected.iter().map(|p| p.uid).collect();
        t.finish(&[Use(print)]);
        assert_eq!(t.copies().len(), ids.len());
        assert!(ids.iter().all(|uid| t.copies().contains(uid)), "{print}");
        if print == "sports_hopper" {
            assert!(t.discarded(t.source));
        } else {
            assert!(t.in_rig(t.source));
        }
        assert_eq!(
            t.b.game.runner.credits,
            t.balance + i16::from(print == "zer0")
        );
        assert_eq!(
            t.b.game.runner.clicks,
            if matches!(print, "window" | "zer0") {
                4
            } else {
                5
            }
        );
        if print == "mache" {
            assert_eq!(t.piece().power, 0);
        }
    }
}

// hardwareTurns:148
#[test]
fn losing_two_events_at_once_draws_only_one_replacement() {
    let mut t = Table::new("aniccam");
    t.add("diesel");
    t.add("diesel");
    let eyes = t.add("net_ready_eyes");
    t.play();
    t.play_card(eyes, &[]);
    assert_eq!(
        t.b.game
            .runner
            .hand
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>(),
        ["sure_gamble"]
    );
}

// hardwareTurns:161
#[test]
fn unused_top_card_is_trashed_at_turn_end_while_the_host_stays_installed() {
    let mut t = Table::new("bling");
    let b = t.add("bookmark");
    let top = t.b.game.runner.deck[0].uid;
    t.play();
    t.play_card(b, &[Answer(true)]);
    assert_eq!(t.b.game.piece(top).unwrap().host, Some(t.source));
    t.end_turn();
    assert!(t.discarded(top));
    assert!(t.in_rig(t.source));
}

fn ability(t: &mut Table, mode: &str) {
    t.b.choose(|a| a["id"] == t.print && a["kind"] == "ability" && a["abilityMode"] == mode);
    t.finish(&[]);
}

// hardwareTurns:173
#[test]
fn the_click_and_trash_modes_both_return_the_stored_card() {
    for pay in [false, true] {
        let mut t = Table::new("bookmark");
        let card = t.add("sure_gamble");
        t.play();
        t.finish(&[Use(t.print), Card(card)]);
        assert_eq!(t.b.game.piece(card).unwrap().host, Some(t.source));
        ability(&mut t, if pay { "retrieve" } else { "trash-retrieve" });
        assert!(t.copies().contains(&card));
        assert_eq!(t.b.game.runner.clicks, if pay { 3 } else { 4 });
        assert_eq!(t.in_rig(t.source), pay);
        assert_eq!(t.discarded(t.source), !pay);
    }
}

// hardwareTurns:188
#[test]
fn trashing_a_tag_remover_leaves_exactly_one_of_two_tags() {
    for print in ["flip_switch", "forger"] {
        let mut t = Table::new(print);
        t.b.game.runner.tags = 2;
        t.play();
        t.finish(&[Use(print)]);
        assert_eq!(t.b.game.runner.tags, 1);
        assert!(t.discarded(t.source));
    }
}

// hardwareTurns:197
#[test]
fn the_private_camera_look_neither_moves_the_card_nor_reports_it_to_the_corp() {
    let mut t = Table::new("spy_camera");
    t.top("project_atlas", 1);
    let top = &t.b.game.corp.deck[0];
    let (uid, print) = (top.uid, top.id);
    t.play();
    ability(&mut t, "look-rd");
    assert!(t.discarded(t.source));
    assert_eq!(t.b.game.corp.deck[0].uid, uid);
    for seat in [Side::Runner, Side::Corp] {
        let looks =
            t.b.game
                .activity()
                .events
                .iter()
                .find_map(|e| match &e.fact {
                    Occurrence::Look {
                        side,
                        deck: Side::Corp,
                        ids,
                        ..
                    } if *side == seat => Some(ids.as_slice()),
                    _ => None,
                });
        if seat == Side::Runner {
            assert_eq!(looks, Some([print].as_slice()));
        } else {
            assert!(looks.is_none_or(|ids| !ids.contains(&print)));
        }
        assert_eq!(
            t.b.game.looks[seat as usize].contains(&(Side::Corp, print)),
            seat == Side::Runner
        );
    }
    assert_eq!(t.b.game.runner.clicks, 5);
}

// hardwareTurns:209
#[test]
fn only_a_tagged_runner_allows_the_corp_to_buy_rotarys_trash() {
    for tagged in [false, true] {
        let mut t = Table::new("rotary");
        t.b.game.runner.tags = u16::from(tagged);
        t.play();
        t.end_turn();
        if tagged {
            t.finish(&[Use(t.print)]);
        } else {
            assert!(!t.known_ability());
        }
        assert_eq!(t.in_rig(t.source), !tagged);
        assert_eq!(t.discarded(t.source), tagged);
        assert_eq!(t.b.game.corp.credits, if tagged { 28 } else { 30 });
    }
}

// hardwareTurns:222
#[test]
fn an_empty_grip_counts_once_each_turn_and_expires_on_the_third_charge() {
    let mut t = Table::new("respirocytes");
    t.add("sure_gamble");
    t.play();
    assert_eq!(t.piece().power, 1);
    t.play_card(t.copies()[0], &[]);
    assert!(t.copies().is_empty());
    t.end_turn();
    assert_eq!(t.piece().power, 2);
    t.end_turn();
    t.play_card(t.copies()[0], &[]);
    assert!(t.discarded(t.source));
    assert_eq!(t.copies().len(), 1);
}

// hardwareTurns:237
#[test]
fn the_third_turn_start_sabotages_three_cards_and_trashes_the_bomb() {
    let mut t = Table::new("time_bomb");
    t.run("archives", &[]);
    t.play();
    for n in 1..=3 {
        assert_eq!(t.piece().power, n);
        t.end_turn();
        t.end_with(if n == 3 { &[Mode("decline")] } else { &[] });
    }
    assert!(t.discarded(t.source));
    assert_eq!(t.b.game.corp.discard.len(), 3);
}

// hardwareTurns:252
#[test]
fn a_corp_score_can_sabotage_return_ice_or_pay_for_a_program() {
    for print in ["hermes", "pantograph", "marrow"] {
        let mut t = Table::new(print);
        let agenda = t.put("project_atlas", "new", false);
        let ice = t.put("ice_wall", "hq", false);
        t.b.game.piece_mut(agenda).unwrap().advancement = 3;
        let b = t.add("cleaver");
        t.play();
        t.end_turn();
        match print {
            "marrow" => t.finish(&[Kind("score"), Mode("decline")]),
            "pantograph" => t.finish(&[Kind("score"), Card(b)]),
            _ => t.finish(&[Kind("score")]),
        }
        assert_eq!(t.b.game.corp.points, 2);
        match print {
            "marrow" => assert_eq!(t.b.game.corp.discard.len(), 1),
            "hermes" => assert!(t.b.game.corp.hand.iter().any(|p| p.uid == ice)),
            _ => {
                assert!(t.in_rig(b));
                assert_eq!(t.b.game.runner.credits, t.balance + 5 + 1 - 3);
            }
        }
    }
}

// hardwareTurns:270
#[test]
fn paying_an_event_from_grip_can_force_a_memory_choice() {
    let mut t = Table::new("ekomind");
    let a = t.rig("torch");
    let b = t.rig("cleaver");
    let event = t.add("sure_gamble");
    t.add("sure_gamble");
    t.play();
    t.play_card(event, &[Card(b)]);
    assert_eq!(runner::memory(&t.b.game), 1);
    assert!(t.in_rig(a));
    assert!(t.discarded(b));
}

// hardwareTurns:283
#[test]
fn the_memory_waiver_only_applies_to_viruses() {
    let mut t = Table::new("memstrips");
    t.rig("garrote");
    t.rig("cleaver");
    let torch = t.rig("torch");
    let v = t.add("datasucker");
    let b = t.add("unity");
    t.play();
    t.play_card(v, &[]);
    assert_eq!(runner::memory(&t.b.game), 4);
    t.play_card(b, &[Card(torch)]);
    assert!(t.discarded(torch));
    assert!(t.in_rig(v));
    assert_eq!(runner::memory(&t.b.game), 4);
}

// hardwareTurns:306
#[test]
fn expanded_memory_keeps_an_extra_program_and_only_discards_to_the_new_hand_limit() {
    for (print, max_hand, mu) in [
        ("box_e", 7, 6),
        ("brain_chip", 7, 6),
        ("cybersolutions_mem_chip", 5, 6),
        ("llds_memory_diamond", 6, 5),
        ("t400_memory_diamond", 6, 5),
    ] {
        let mut t = Table::new(print);
        let uid = t.add("project_atlas");
        let mut atlas = t.b.game.take(uid).unwrap();
        atlas.faceup = true;
        t.b.game.runner.points = 2;
        t.b.game.runner.scored.push(atlas);
        t.rig("garrote");
        t.rig("cleaver");
        t.rig("torch");
        let extra = t.add("unity");
        t.play();
        t.play_card(extra, &[]);
        assert_eq!(runner::memory(&t.b.game), 5);
        assert_eq!(runner::max_memory(&t.b.game), mu);
        let grip = [(); 8].map(|_| t.add("sure_gamble"));
        let (drop, keep) = grip.split_at(8 - max_hand);
        t.end_with(&drop.iter().copied().map(Card).collect::<Vec<_>>());
        assert_eq!(
            t.copies(),
            keep.iter().rev().copied().collect::<Vec<_>>(),
            "{print}"
        );
    }
}

// hardwareTurns:332
#[test]
fn the_link_bonus_saves_trace_credits_while_still_accessing_three_cards() {
    for print in [
        "dyson_mem_chip",
        "forger",
        "polyhistor",
        "reflection",
        "sports_hopper",
        "the_toolbox",
        "llds_memory_diamond",
    ] {
        let mut t = Table::new(print);
        let amount = if print == "the_toolbox" { 2 } else { 3 };
        let hat = t.add("black_hat");
        let cost = t.b.game.piece(hat).unwrap().id.card().cost.unwrap();
        t.top("hostile_takeover", 4);
        t.play();
        t.play_card(hat, &[Number(0), Number(amount)]);
        t.run("rd", &[]);
        assert_eq!(t.b.game.runner.points, 3, "{print}");
        assert_eq!(
            t.b.game.runner.credits,
            t.balance - cost - amount,
            "{print}"
        );
    }
}

// hardwareTurns:362
#[test]
fn each_console_replaces_the_previous_copy_and_can_itself_be_replaced() {
    for print in [
        "blackguard",
        "comet",
        "detente",
        "doppelganger",
        "heartbeat",
        "lilypad",
        "logos",
        "madani",
        "masterwork_v37",
        "maya",
        "mirror",
        "paragon",
        "sifr",
        "supercorridor",
        "turntable",
        "zamba",
    ] {
        let mut t = Table::new(print);
        let previous = t.rig("box_e");
        let next = t.add("box_e");
        t.play();
        assert!(t.discarded(previous), "{print}");
        assert!(t.in_rig(t.source));
        t.play_card(next, &[]);
        assert!(t.discarded(t.source));
        assert!(t.in_rig(next));
        assert_eq!(runner::hand_size(&t.b.game), 7);
    }
}
