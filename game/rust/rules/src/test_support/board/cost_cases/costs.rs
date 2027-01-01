//! tests/matches/iceCosts.test.ts
use super::*;
use crate::{Action::CorpChoice, corp_extra::orders::Choice};

#[test]
fn chosen_subtypes_link_to_exactly_the_matching_instructions() {
    let choices = [
        "barrier",
        "sentry",
        "code gate",
        "barrier/sentry",
        "barrier/code gate",
        "code gate/sentry",
        "barrier/code gate/sentry",
    ];
    for (print, n) in [("chimera", 3), ("lycian_multi_munition", 7)] {
        for pick in &choices[..n] {
            let mut b = rez(print, json!({}));
            pick_action(&mut b, |a| {
                let CorpChoice(Choice::GainTypes(mask)) = a else {
                    return false;
                };
                let offered: Vec<_> = trace7_cards::ice::declared_types(*mask).collect();
                offered.len() == pick.split('/').count()
                    && pick.split('/').all(|kind| offered.contains(&kind))
            });
            for subtype in &choices[..3] {
                assert_eq!(
                    b.game.ice_has_type(&hq(&b)[0], subtype),
                    pick.contains(subtype),
                    "{print} {pick} {subtype}"
                );
            }
            resolve(&mut b);
            assert_eq!(
                b.game.run.is_none(),
                print == "chimera" || pick.contains("barrier")
            );
            if print == "chimera" {
                continue;
            }
            assert_eq!(b.game.rig.len(), 7 - usize::from(pick.contains("sentry")));
            assert_eq!(
                b.game.runner.credits,
                16 - i16::from(pick.contains("code gate"))
            );
            assert_eq!(
                b.game.corp.credits,
                13 + i16::from(pick.contains("barrier"))
            );
            assert_eq!(
                b.game.runner.clicks,
                3 - u8::from(pick.contains("code gate"))
            );
        }
    }
}

#[test]
fn rez_forfeits_the_selected_agenda() {
    for (print, cost) in [
        ("archer", 4),
        ("enforcer_1_0", 1),
        ("tithonium", 0),
        ("biawak", 4),
    ] {
        let mut b = rez(
            print,
            json!({"corp":{"scored":["project_atlas","hostile_takeover"]}}),
        );
        choose(&mut b, "hostile_takeover");
        assert_eq!(b.game.corp.credits, 16 - cost, "{print}");
        assert_eq!(pile(&b.game.corp.scored), ["project_atlas"]);
        assert!(hq(&b)[0].rezzed);
    }
}

#[test]
fn biawak_can_continue_past_an_empty_program_trash() {
    for pick in ["end", "trash"] {
        let mut b = attack(json!("biawak"), json!({"rig":["daily_casts"]}));
        choose(&mut b, pick);
        resolve(&mut b);
        assert!(b.game.run.is_none());
        assert_eq!(b.game.rig.len(), usize::from(pick == "end"));
    }
}

#[test]
fn draco_gains_exactly_the_strength_paid_for() {
    for value in [0, 4] {
        let mut b = rez("draco", json!({}));
        choose(&mut b, if value == 0 { "#zero" } else { "4" });
        assert_eq!(strength(&b, 0), value);
        assert_eq!(b.game.corp.credits, 15 - value);
    }
}

#[test]
fn optional_rez_abilities_can_be_accepted_and_declined() {
    for pay in [true, false] {
        for print in [
            "stavka",
            "hakarl_1_0",
            "hafrun",
            "anemone",
            "unsmiling_tsarevna",
            "klevetnik",
        ] {
            let mut b = rez(print, json!({"inner":["ice_wall"]}));
            let (wall, ice) = (hq(&b)[0].uid, hq(&b)[1].uid);
            choose(
                &mut b,
                match (print, pay) {
                    ("unsmiling_tsarevna", true) => "yes",
                    ("unsmiling_tsarevna", false) => "no",
                    (_, false) => "decline",
                    ("klevetnik", true) => "daily_casts",
                    _ => "ice_wall",
                },
            );
            if print == "hafrun" && pay {
                assert_eq!(pile(&b.game.corp.discard).last(), Some(&"ice_wall"));
                choose(&mut b, "aurora");
            }
            let r = b.game.run.as_ref().unwrap();
            match print {
                "stavka" => {
                    assert_eq!(
                        run::strength(&b.game, ice),
                        Some(id(print).unwrap().card().strength.unwrap() + if pay { 5 } else { 0 })
                    );
                    assert_eq!(b.game.corp.discard.iter().any(|p| p.uid == wall), pay);
                }
                "hakarl_1_0" => assert_eq!(hq(&b)[0].rezzed, !pay),
                "hafrun" => assert_eq!(r.break_lock(b.game.rig[2].uid).is_some(), pay),
                "anemone" => assert_eq!(b.game.runner.hand.len(), if pay { 3 } else { 5 }),
                "unsmiling_tsarevna" => {
                    assert_eq!(
                        r.run_effects()
                            .printed_limits
                            .iter()
                            .any(|&(uid, _)| uid == ice),
                        pay
                    )
                }
                "klevetnik" => {}
                _ => unreachable!(),
            }
            if matches!(print, "anemone" | "hafrun") {
                assert_eq!(b.game.corp.hand.len(), if pay { 3 } else { 4 });
            }
            if matches!(print, "unsmiling_tsarevna" | "klevetnik") {
                assert_eq!(b.game.runner.credits, if pay { 18 } else { 16 });
            }
        }
    }
}

#[test]
fn cloud_eater_applies_the_chosen_cost_after_its_printed_rows() {
    for cost in ["tags", "trash", "net"] {
        let mut b = rez("cloud_eater", json!({"runner":{"hand":vec!["diesel";6]}}));
        choose(&mut b, "desperado");
        choose(&mut b, cost);
        if cost == "trash" {
            b.card("crypsis");
        }
        assert_eq!(b.game.runner.hand.len(), if cost == "net" { 0 } else { 3 });
        assert_eq!(b.game.rig.len(), if cost == "trash" { 5 } else { 6 });
        assert_eq!(b.game.runner.tags, if cost == "tags" { 4 } else { 2 });
    }
}

#[test]
fn kyuudoka_forfeits_then_allows_declining_the_draw_before_damage() {
    let mut b = rez(
        "reboot_kyuudoka",
        json!({"corp":{"scored":["project_atlas","hostile_takeover"]}}),
    );
    choose(&mut b, "hostile_takeover");
    choose(&mut b, "no");
    resolve(&mut b);
    assert_eq!(pile(&b.game.corp.scored), ["project_atlas"]);
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(b.game.run.is_none());
}

fn corp_turn(ice: Value, config: Value) -> Board {
    Board::open(position(ice, config, Corp))
}

#[test]
fn click_abilities_move_ice_to_the_selected_positions() {
    for dest in ["hq", "rd", "archives"] {
        let mut b = corp_turn(json!("ice_wall"), json!({"inner":["builder"]}));
        activate(&mut b, "builder", "ability");
        pick_action(
            &mut b,
            |a| matches!(a, CorpChoice(Choice::MoveTo(site)) if site == dest),
        );
        assert_eq!(
            b.game.server(dest).unwrap().ice.last().unwrap().id.name(),
            "builder"
        );
        assert_eq!(b.game.corp.clicks, 2);
    }
    let mut b = corp_turn(json!("ezam"), json!({"inner":["ice_wall","pup"]}));
    activate(&mut b, "ezam", "ability");
    assert_eq!(b.game.corp.clicks, 2);
    let mut b = b.reopen();
    choose(&mut b, "ice_wall");
    assert_eq!(pile(hq(&b)), ["ezam", "pup", "ice_wall"]);
    assert_eq!(b.game.corp.clicks, 2);
}

#[test]
fn trashing_ice_from_hq_pays_once_and_resolves_only_selected_effects() {
    for print in ["descent", "tocsin", "tree_line"] {
        let mut b = corp_turn(
            json!("ice_wall"),
            json!({"inner":["pup"],"corp":{
                "hand":[print,"project_atlas","hostile_takeover"],"deck":["hedge_fund","pup","palisade"]
            }}),
        );
        b.choose(|a| a["id"] == print && a["kind"] != "install");
        if print == "tree_line" {
            choose(&mut b, "ice_wall");
            assert_eq!(hq(&b)[1].advancement, 3);
        } else {
            choose(
                &mut b,
                if print == "tocsin" {
                    "palisade"
                } else {
                    "hostile_takeover"
                },
            );
            if print == "descent" {
                assert!(pile(&b.game.corp.deck).contains(&"hostile_takeover"));
            }
            choose(&mut b, "decline");
            let mut hand = pile(&b.game.corp.hand);
            hand.sort_unstable();
            if print == "tocsin" {
                assert_eq!(hand, ["hostile_takeover", "palisade", "project_atlas"]);
            } else {
                assert_eq!(hand, ["hedge_fund", "project_atlas"]);
            }
        }
        assert_eq!(b.game.corp.credits, 15, "{print}");
        assert_eq!(b.game.corp.clicks, 2);
        assert!(pile(&b.game.corp.discard).contains(&print));
    }
}

#[test]
fn thicket_trashes_one_selected_grip_card_per_broken_subroutine() {
    let mut b = attack(json!("reboot_thicket"), json!({}));
    let grip_break = crate::Action::Encounter(run::Choice::GripBreak);
    let handle = b.game.handle(&hq(&b)[0]);
    let rows = |b: &Board| {
        b.game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .map(|row| row.broken)
            .collect::<Vec<_>>()
    };
    assert!(b.game.actions().contains(&grip_break));
    assert!(
        b.game
            .apply_break(grip_break.clone(), &handle, vec![0, 1])
            .is_err()
    );
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!(rows(&b), [false, false]);
    for i in [1, 0] {
        let (uid, name) = (b.game.runner.hand[i].uid, b.game.runner.hand[i].id.name());
        assert!(b.game.actions().contains(&grip_break));
        break_row(&mut b, "reboot_thicket", i);
        assert_eq!(rows(&b), [false, i == 0]);
        assert!(b.game.actions().contains(&crate::Action::Select(uid)));
        choose(&mut b, name);
        assert_eq!(rows(&b), [i == 0, true]);
        assert!(b.game.runner.discard.iter().any(|p| p.uid == uid));
    }
    resolve(&mut b);
    assert!(b.game.run.is_some());
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn snoop_spends_power_to_trash_the_selected_copy() {
    let mut b = corp_turn(json!({"id":"snoop","counters":{"power":1}}), json!({}));
    let (uid, name) = (b.game.runner.hand[2].uid, b.game.runner.hand[2].id.name());
    activate(&mut b, "snoop", "ability");
    let visible = b.game.observe(Corp, &b.game.actions()).unwrap();
    assert_eq!(visible.offers.len(), b.game.runner.hand.len());
    for (offer, card) in visible.offers.iter().zip(&b.game.runner.hand) {
        assert_eq!(offer.id, Some(card.id));
        assert!(offer.card_pick && offer.card.is_none() && offer.deck_position.is_none());
    }
    choose(&mut b, name);
    assert!(b.game.runner.discard.iter().any(|p| p.uid == uid));
    assert_eq!(hq(&b)[0].power, 0);
}

#[test]
fn mic_leaves_play_even_when_the_runner_spends_a_click() {
    for pay in [true, false] {
        let mut b = start_run(json!("m_i_c"), json!({}), true);
        activate(&mut b, "m_i_c", "ability");
        choose(&mut b, if pay { "spend" } else { "resolve" });
        assert_eq!(b.game.run.is_some(), pay);
        assert_eq!(b.game.runner.clicks, 3 - u8::from(pay));
        assert_eq!(pile(&b.game.corp.discard).last(), Some(&"m_i_c"));
    }
}

#[test]
fn rez_penalties_apply_once_and_flyswatter_purges_installed_viruses() {
    for print in [
        "bulwark",
        "checkpoint",
        "fenris",
        "grim",
        "grubber",
        "muckraker",
        "shinobi",
        "swarm",
        "trebuchet",
    ] {
        let b = rez(print, json!({}));
        assert_eq!(b.game.bad_pub, 1, "{print}");
        assert!(hq(&b)[0].rezzed);
    }
    let b = rez(
        "flyswatter",
        json!({"rig":[{"id":"datasucker","counters":{"virus":3}}]}),
    );
    assert_eq!(b.game.rig[0].virus, 0);
}

#[test]
fn rez_counters_strength_and_encounter_effects_apply_during_a_run() {
    let mut b = rez("masvingo", json!({}));
    resolve(&mut b);
    assert_eq!(hq(&b)[0].advancement, 1);
    assert!(b.game.run.is_none());
    assert_eq!(hq(&rez("logjam", json!({})))[0].advancement, 3);
    assert_eq!(hq(&rez("envelopment", json!({})))[0].power, 4);
    assert_eq!(
        strength(&rez("gatekeeper", json!({})), 0),
        id("gatekeeper").unwrap().card().strength.unwrap() + 6
    );
    for first in ["pulse", "echo"] {
        let mut b = rez("pulse", json!({"inner":["echo"]}));
        let pulse = hq(&b)[1].uid;
        let rez_id = b
            .game
            .activity()
            .events
            .iter()
            .find_map(|entry| match entry.fact {
                crate::Occurrence::Rezzed { card, .. } if card.uid == pulse => Some(entry.id),
                _ => None,
            })
            .unwrap();
        assert_eq!(b.game.trigger_order().len(), 2);
        assert!(b.offers().iter().all(|a| a["trigger"] == "rez"));
        assert_eq!(b.game.runner.clicks, 3);
        assert_eq!(hq(&b)[0].power, 0);
        choose(&mut b, first);
        assert_eq!(b.game.runner.clicks, 2);
        assert_eq!(hq(&b)[0].power, 1);
        let reactions: Vec<_> = b
            .game
            .activity()
            .events
            .iter()
            .filter_map(|entry| {
                let source = match entry.fact {
                    crate::Occurrence::Clicks { side: Runner, .. } => "pulse",
                    crate::Occurrence::Counter { card, .. } if card.uid == hq(&b)[0].uid => "echo",
                    _ => return None,
                };
                assert_eq!(entry.parent, Some(rez_id));
                Some(source)
            })
            .collect();
        assert_eq!(reactions.len(), 2);
        assert_eq!(reactions[0], first);
    }
    assert_eq!(rez("ping", json!({})).game.runner.tags, 1);
    let mut b = rez("tmi", json!({}));
    choose(&mut b, "0");
    choose(&mut b, "2");
    assert!(!hq(&b)[0].rezzed);
    assert!(b.game.run.is_some());
}

#[test]
fn corp_abilities_spend_power_or_return_the_ice_to_hq() {
    for print in ["free_lunch", "data_raven", "viktor_2_0", "himitsu_bako"] {
        let mut b = corp_turn(json!({"id":print,"counters":{"power":1}}), json!({}));
        let ice = hq(&b)[0].uid;
        activate(&mut b, print, "ability");
        if print == "himitsu_bako" {
            assert!(b.game.corp.hand.iter().any(|p| p.uid == ice));
            assert_eq!(b.game.corp.credits, 15);
        } else {
            assert_eq!(hq(&b)[0].power, 0);
        }
        assert_eq!(b.game.runner.core, u8::from(print == "viktor_2_0"));
        assert_eq!(b.game.runner.tags, u16::from(print == "data_raven"));
        assert_eq!(b.game.runner.credits, 16 - i16::from(print == "free_lunch"));
    }
    let mut b = attack(json!("free_lunch"), json!({}));
    resolve(&mut b);
    assert_eq!(hq(&b)[0].power, 2);
}

#[test]
fn approach_activations_end_the_run_or_damage_without_firing() {
    for print in ["border_control", "event_horizon", "mamba"] {
        let mut b = start_run(json!({"id":print,"counters":{"power":1}}), json!({}), true);
        activate(&mut b, print, "ability");
        assert_eq!(b.game.run.is_some(), print == "mamba");
        assert_eq!(
            pile(&b.game.corp.discard).contains(&print),
            print != "mamba"
        );
        assert_eq!(
            b.game.runner.hand.len(),
            if print == "mamba" { 4 } else { 5 }
        );
    }
}

// tests/engine/corpOrder.test.ts:68
#[test]
fn smart_orders_fixed_echo_counters_and_ignores_the_unrelated_rez() {
    let mut b = attack(
        json!({"id":"echo","rezzed":false}),
        json!({
            "server":"rd",
            "inner":[{"id":"echo","counters":{"power":1}}],
            "neighbors":[{"id":"remote1","root":["spin_doctor"]}]
        }),
    );
    let before = b.game.corp.hand.len();
    for print in ["echo", "spin_doctor"] {
        activate(&mut b, print, "rez");
        assert!(b.game.trigger_order().is_empty());
        let ice = &b.game.server("rd").unwrap().ice;
        assert_eq!(ice[0].power, 2);
        assert_eq!(ice[1].power, 1);
    }
    assert_eq!(b.game.corp.hand.len(), before + 2);
}

#[test]
fn two_fixed_rez_observers_have_the_same_choices_before_automation() {
    for manual in [false, true] {
        let mut b = Board::open(position(
            json!("ice_wall"),
            json!({"root":[
                "spin_doctor",
                {"id":"working_prototype","rezzed":true},
                {"id":"lakshmi_smartfabrics","rezzed":true},
                {"id":"anson_rose","rezzed":true,"counters":{"advancement":1}},
                {"id":"brasilia_government_grid","rezzed":true}
            ]}),
            Corp,
        ));
        let g = &mut b.game;
        g.manual_windows = [manual; 2];
        let root = &g.server("hq").unwrap().root;
        let (spin, first, second) = (root[0].uid, root[1].uid, root[2].uid);
        let hand = g.corp.hand.len();
        g.rez(spin, 0).unwrap();
        g.settle().unwrap();
        // Rezzing an asset never matches the ice-only observers.
        assert_eq!(g.trigger_order(), [spin, first, second]);
        assert_eq!(
            g.actions(),
            [spin, first, second].map(crate::Action::Select)
        );
        let mut cold = b.reopen();
        cold.card("spin_doctor");
        if manual {
            assert_eq!(cold.game.trigger_order(), [first, second]);
            cold.card("lakshmi_smartfabrics");
        }
        assert!(cold.game.trigger_order().is_empty());
        assert_eq!(cold.game.corp.hand.len(), hand + 2);
        assert_eq!(cold.game.piece(first).unwrap().power, 1);
        assert_eq!(cold.game.piece(second).unwrap().power, 1);
    }
}

#[test]
fn the_grid_reacts_only_from_the_attacked_root_and_before_its_first_use() {
    for (local, used) in [(true, false), (true, true), (false, false)] {
        let grid = json!({"id":"brasilia_government_grid","rezzed":true});
        let mut b = attack(
            json!({"id":"pulse","rezzed":false}),
            json!({
                "inner":["echo"],
                "root": if local { json!([grid]) } else { json!([]) },
                "neighbors":[{"id":"rd","root":if local { json!([]) } else { json!([grid]) }}]
            }),
        );
        let source = b.game.server(if local { "hq" } else { "rd" }).unwrap().root[0].uid;
        if used {
            b.game.piece_mut(source).unwrap().used = Some(b.game.serial);
        }
        activate(&mut b, "pulse", "rez");
        assert_eq!(b.game.trigger_order().contains(&source), local && !used);
        assert!(b.game.trigger_order().contains(&hq(&b)[0].uid));
        assert!(b.game.trigger_order().contains(&hq(&b)[1].uid));
    }
}

#[test]
fn a_grid_without_a_derez_target_remains_in_the_legal_rez_order() {
    let mut b = attack(
        json!({"id":"pulse","rezzed":false}),
        json!({"root":[{"id":"brasilia_government_grid","rezzed":true}]}),
    );
    if b.game.side == Runner {
        b.kind("continue");
    }
    let ice = hq(&b)[0].uid;
    let grid = b.game.server("hq").unwrap().root[0].uid;
    let action = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a, crate::Action::Rez { .. }))
        .unwrap();
    for mode in [[false, false], [true, false], [false, true], [true, true]] {
        let mut cold = b.reopen();
        let g = &mut cold.game;
        g.manual_windows = mode;
        // Inspect the legal menu before resolve_forced lets Smart choose
        // an order for the Corp. The unavailable hint is advisory only.
        assert!(g.actions().contains(&action));
        g.advance(action.clone()).unwrap();
        g.settle().unwrap();
        assert_eq!(g.actions(), [ice, grid].map(crate::Action::Select));
        assert!(!g.trigger_available(grid, crate::Event::IceRezzed));
        g.apply_and_offer(crate::Action::Select(grid)).unwrap();
        assert_eq!(g.runner.clicks, 2);
        assert!(g.trigger_order().is_empty());
        assert!(g.piece(grid).unwrap().used.is_none());
    }
}
