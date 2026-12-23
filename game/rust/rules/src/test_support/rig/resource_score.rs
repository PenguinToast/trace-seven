//! tests/matches/resourcesScore.test.ts. Advance, score, steal and forfeit
//! actual copies, allowing all reactions on the opposing turn to resolve.
use super::{resource_table::*, *};
use crate::{
    Action::{Bid, Runner as Pick},
    Side::{Corp, Runner},
    Uid,
    runner::Choice::Amount,
};

fn remote(name: &str) -> Value {
    json!({"servers":[{"id":"remote1","root":[name]}]})
}
fn score(b: &mut Board, n: usize) {
    for _ in 0..n {
        ready(b, Corp);
        b.kind("advance");
    }
    until(b, |b| b.offers().iter().any(|a| a["kind"] == "score"));
    b.kind("score");
}
fn play_corp(b: &mut Board, id: &str) {
    b.choose(|a| a["kind"] == "play" && a["id"] == id);
}
fn pads(rig: &[&str], hand: &[&str]) -> (Board, [Uid; 2]) {
    let b = deal(
        rig,
        hand,
        json!({"servers":[{"id":"remote1","root":["pad_campaign"]},{"id":"remote2","root":["pad_campaign"]}]}),
    );
    let ids = ["remote1", "remote2"].map(|s| b.game.server(s).unwrap().root[0].uid);
    (b, ids)
}
fn rez(b: &mut Board, uid: Uid) {
    let key = b.game.uid(uid);
    b.choose(|a| a["kind"] == "rez" && a["card"] == key);
}
fn two_pads(rig: &[&str], hand: &[&str]) -> (Board, [Uid; 2]) {
    let (mut b, ids) = pads(rig, hand);
    ready(&mut b, Corp);
    for uid in ids {
        rez(&mut b, uid);
    }
    (b, ids)
}

// resourcesScore:22
#[test]
fn spending_the_stolen_point_bonus_at_turn_end_sabotages_three_from_rd() {
    for yes in [true, false] {
        let mut b = deal(
            &["cacophony"],
            &[],
            json!({"servers":[{"id":"remote1","root":["offworld_office"]}],"rigPower":{"cacophony":1}}),
        );
        run_at(&mut b, "remote1");
        ready(&mut b, Runner);
        let before = b.game.corp.discard.len();
        end_runner(&mut b);
        answer(&mut b, yes);
        assert_eq!(
            installed(&b, "cacophony").unwrap().power,
            if yes { 0 } else { 2 }
        );
        if yes {
            b.decline();
        }
        assert_eq!(b.game.corp.discard.len(), before + if yes { 3 } else { 0 });
    }
}

// resourcesScore:37
#[test]
fn forfeits_leave_the_other_stolen_agenda_in_place_and_fund_the_selected_reward() {
    for name in [
        "data_dealer",
        "artist_colony",
        "the_shadow_net",
        "liberated_chela",
    ] {
        let chela = name == "liberated_chela";
        for take in [true, false] {
            if !take && !chela && name != "artist_colony" {
                continue;
            }
            let mut rig = vec![name];
            if chela {
                rig.push("joshua_b");
            }
            let mut b = from_piles(
                &rig,
                &[],
                json!({"servers":[{"id":"remote1","root":["offworld_office"]}],"corp":{"scoredAgenda":"project_atlas"},"runner":{"discard":["sure_gamble","easy_mark"]}}),
                "cleaver",
                "project_vitruvius",
            );
            if chela {
                answer(&mut b, false);
            }
            run_at(&mut b, "rd");
            run_at(&mut b, "remote1");
            ready(&mut b, Runner);
            if chela {
                end_runner(&mut b);
                answer(&mut b, true);
            }
            let source = installed(&b, name).unwrap().uid;
            act(&mut b, name);
            b.card("offworld_office");
            if chela {
                // The earlier cost is committed. Only the Corp may answer
                // this optional counteroffer after restoring the position.
                b = b.reopen();
                assert_eq!(b.game.side, Corp);
                assert_eq!(b.game.runner.points, 2);
                if take {
                    b.card("project_atlas");
                } else {
                    b.choose(|a| a["mode"] == "decline" || a["answer"] == false);
                }
                assert_eq!(b.game.corp.points, if take { 0 } else { 2 });
                assert_eq!(b.game.runner.scored.iter().any(|p| p.uid == source), !take);
            }
            if name == "artist_colony" {
                if take {
                    b.card("cleaver");
                } else {
                    b.decline();
                }
                assert_eq!(installed(&b, "cleaver").is_some(), take);
            }
            if name == "the_shadow_net" {
                b.card("sure_gamble");
            }
            if matches!(name, "the_shadow_net" | "data_dealer") {
                assert_eq!(b.game.runner.credits, 29);
            }
            assert_eq!(b.game.runner.points, if chela && !take { 4 } else { 2 });
            for (print, kept) in [("project_vitruvius", true), ("offworld_office", false)] {
                assert_eq!(
                    b.game.runner.scored.iter().any(|p| p.id.name() == print),
                    kept
                );
            }
        }
    }
}

// resourcesScore:83
#[test]
fn resources_can_accept_or_decline_the_exact_corp_play_response() {
    for (print, op) in [
        ("lago_paranoa_shelter", "pad_campaign"),
        ("pad_tap", "hedge_fund"),
        ("tallie_perrault", "subliminal_messaging"),
    ] {
        for yes in [true, false] {
            let mut b = deal(&[print], &[], json!({"corp":{"hand":[op]}}));
            ready(&mut b, Corp);
            let top = b.game.runner.deck[0].uid;
            play_corp(&mut b, op);
            answer(&mut b, yes);
            match print {
                "pad_tap" => assert_eq!(b.game.runner.credits, 20 + i16::from(yes)),
                "tallie_perrault" => {
                    assert_eq!(b.game.bad_pub, u8::from(yes));
                    assert_eq!(b.game.runner.tags, u16::from(yes));
                }
                _ => {
                    let pile = if yes {
                        &b.game.runner.discard
                    } else {
                        &b.game.runner.deck
                    };
                    assert!(pile.iter().any(|p| p.uid == top));
                    assert_eq!(b.game.runner.hand.len(), 5 + usize::from(yes));
                }
            }
        }
    }
}

// resourcesScore:103
#[test]
fn a_scored_agenda_can_return_the_original_resource_from_the_heap() {
    for yes in [true, false] {
        let mut b = deal(
            &[],
            &[],
            json!({"runner":{"discard":["reboot_vipaka"]},"servers":[{"id":"remote1","root":["project_atlas"]}]}),
        );
        let copy = b.game.runner.discard[0].uid;
        ready(&mut b, Corp);
        score(&mut b, 3);
        answer(&mut b, yes);
        assert_eq!(b.game.corp.points, 2);
        assert_eq!(
            installed(&b, "reboot_vipaka").map(|p| p.uid),
            yes.then_some(copy)
        );
    }
}

// resourcesScore:118
#[test]
fn optional_derez_charges_the_rez_price_and_locks_the_asset() {
    for yes in [true, false] {
        let mut b = deal(&["councilman"], &[], remote("pad_campaign"));
        ready(&mut b, Corp);
        let pad = b.game.server("remote1").unwrap().root[0].uid;
        rez(&mut b, pad);
        answer(&mut b, yes);
        assert_eq!(b.game.piece(pad).unwrap().rezzed, !yes);
        assert_eq!(b.game.runner.credits, if yes { 18 } else { 20 });
        let key = b.game.uid(pad);
        assert!(
            !b.offers()
                .iter()
                .any(|a| a["kind"] == "rez" && a["card"] == key)
        );
    }
}

// resourcesScore:131
#[test]
fn exposure_only_reveals_the_selected_copy_of_the_same_asset() {
    let (mut b, [first, second]) = pads(&["raymond_flint"], &[]);
    act(&mut b, "raymond_flint");
    target(&mut b, second);
    assert!(b.game.piece(second).unwrap().runner_seen);
    assert!(!b.game.piece(first).unwrap().runner_seen);
}

// resourcesScore:140
#[test]
fn paying_the_printed_trash_cost_only_removes_the_selected_pad() {
    let (mut b, [first, second]) = two_pads(&["political_operative"], &[]);
    act(&mut b, "political_operative");
    target(&mut b, second);
    assert!(
        b.game
            .servers
            .iter()
            .any(|s| s.root.iter().any(|p| p.uid == first))
    );
    assert!(b.game.corp.discard.iter().any(|p| p.uid == second));
    assert_eq!(b.game.runner.credits, 16);
}

// resourcesScore:152
#[test]
fn installing_requires_a_derez_but_trashing_for_draw_allows_a_free_rez() {
    for yes in [true, false] {
        let name = "muertos_gang_member";
        let (mut b, [first, second]) = two_pads(&[], &[name]);
        play(&mut b, name);
        target(&mut b, second);
        assert!(b.game.piece(first).unwrap().rezzed);
        assert!(!b.game.piece(second).unwrap().rezzed);
        let credits = b.game.corp.credits;
        act(&mut b, name);
        if yes {
            target(&mut b, second);
        } else {
            b.choose(|a| a["mode"] == "decline" || a["answer"] == false);
        }
        ready(&mut b, Runner);
        assert_eq!(b.game.piece(second).unwrap().rezzed, yes);
        assert_eq!(b.game.corp.credits, credits);
        assert_eq!(b.game.runner.hand.len(), 5);
    }
}

// resourcesScore:172
#[test]
fn an_agenda_added_from_the_host_scores_without_setting_the_steal_flag() {
    for host in [true, false] {
        let mut b = deal(&["film_critic"], &[], remote("offworld_office"));
        run_at(&mut b, "remote1");
        answer(&mut b, host);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.points, if host { 0 } else { 2 });
        if host {
            act(&mut b, "film_critic");
        }
        assert_eq!(b.game.runner.points, 2);
        assert_eq!(b.game.stolen_this_turn, !host);
        assert_eq!(b.game.runner.clicks, if host { 1 } else { 3 });
    }
}

// resourcesScore:186
#[test]
fn charging_the_same_arena_on_both_scoring_and_stealing() {
    let mut b = from_piles(
        &["daeg_first_net_cat", "angel_arena"],
        &[],
        json!({"servers":[{"id":"remote1","root":["project_atlas"]}],"rigPower":{"angel_arena":2}}),
        "sure_gamble",
        "project_atlas",
    );
    ready(&mut b, Corp);
    score(&mut b, 3);
    let arena = installed(&b, "angel_arena").unwrap().uid;
    until(&mut b, |b| {
        b.offers()
            .iter()
            .any(|a| a["kind"] == "select" && a["card"] == b.game.uid(arena))
    });
    target(&mut b, arena);
    ready(&mut b, Runner);
    assert_eq!(b.game.piece(arena).unwrap().power, 3);
    run_at(&mut b, "rd");
    until(&mut b, |b| {
        b.game.runner.points == 2
            && b.game.run.as_ref().is_none_or(|r| r.ice.is_none())
            && b.offers()
                .iter()
                .any(|a| a["kind"] == "select" && a["card"] == b.game.uid(arena))
    });
    target(&mut b, arena);
    assert_eq!(b.game.piece(arena).unwrap().power, 4);
}

// resourcesScore:207
#[test]
fn a_charge_converts_the_resource_and_enables_an_immediate_claim() {
    let mut b = deal(
        &["kasi_string", "stoneship_chart_room", "jackpot"],
        &[],
        json!({"rigPower":{"kasi_string":3}}),
    );
    answer(&mut b, true);
    ready(&mut b, Runner);
    mode(&mut b, "stoneship_chart_room", "charge");
    if !b.game.actions().contains(&Pick(Amount(1))) {
        let uid = installed(&b, "kasi_string").unwrap().uid;
        target(&mut b, uid);
    }
    pick(&mut b, Pick(Amount(1)));
    assert_eq!(b.game.runner.points, 1);
    assert_eq!(b.game.runner.credits, 21);
}

// resourcesScore:217
#[test]
fn an_older_agenda_resolves_all_six_score_observers() {
    let mut b = deal(
        &[
            "word_on_the_street",
            "the_source",
            "fan_site",
            "spoilers",
            "human_first",
            "aaron_marron",
        ],
        &[],
        remote("hostile_takeover"),
    );
    ready(&mut b, Corp);
    let top = b.game.corp.deck[0].uid;
    score(&mut b, 3);
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.points, 1);
    assert_eq!(b.game.runner.points, 0);
    assert_eq!(b.game.runner.scored[0].id.name(), "fan_site");
    assert_eq!(b.game.runner.credits, 25);
    assert_eq!(b.game.runner.hand.len(), 6);
    assert!(b.game.corp.discard.iter().any(|p| p.uid == top));
    assert_eq!(installed(&b, "aaron_marron").unwrap().power, 2);
    assert!(installed(&b, "the_source").is_none() && installed(&b, "word_on_the_street").is_none());
}

// resourcesScore:236
#[test]
fn installing_and_scoring_this_turn_gives_the_corp_a_negative_point() {
    let mut b = deal(
        &["word_on_the_street"],
        &[],
        json!({"corp":{"hand":["hostile_takeover"]}}),
    );
    ready(&mut b, Corp);
    play_corp(&mut b, "hostile_takeover");
    score(&mut b, 2);
    ready(&mut b, Runner);
    assert_eq!(b.game.corp.points, 0);
    assert_eq!(b.game.corp.scored.len(), 2);
}

// resourcesScore:247
#[test]
fn the_defensive_trace_gives_bad_publicity_and_pays_the_tap() {
    let mut b = deal(
        &["the_archivist", "power_tap"],
        &[],
        remote("clone_retirement"),
    );
    ready(&mut b, Corp);
    score(&mut b, 2);
    pick(&mut b, Bid(0));
    pick(&mut b, Bid(0));
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.runner.credits, 21);
}

// resourcesScore:259
#[test]
fn stealing_from_hq_on_the_corp_turn_removes_city_hall_and_powers_the_tag_ability() {
    let mut b = from_piles(
        &["gang_sign", "aaron_marron", "new_angeles_city_hall"],
        &["jarogniew_mercs"],
        remote("project_atlas"),
        "sure_gamble",
        "offworld_office",
    );
    ready(&mut b, Corp);
    score(&mut b, 3);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 2);
    assert!(installed(&b, "new_angeles_city_hall").is_none());
    play(&mut b, "jarogniew_mercs");
    act(&mut b, "aaron_marron");
    assert_eq!(installed(&b, "aaron_marron").unwrap().power, 3);
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.runner.hand.len(), 5);
}

// resourcesScore:282
#[test]
fn paying_the_agenda_surcharge_consumes_its_source() {
    let mut b = deal(&["the_source"], &[], remote("offworld_office"));
    run_at(&mut b, "remote1");
    until(&mut b, |b| {
        b.offers().iter().any(|a| a["access"] == "steal")
    });
    b.choose(|a| a["access"] == "steal");
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.runner.credits, 17);
    assert!(installed(&b, "the_source").is_none());
}

// resourcesScore:304
#[test]
fn trashing_the_runner_resource_consumes_a_corp_click_and_three_credits() {
    let mut b = deal(&["pad_tap"], &[], json!({}));
    ready(&mut b, Corp);
    let uid = installed(&b, "pad_tap").unwrap().uid;
    target(&mut b, uid);
    assert_eq!(b.game.corp.credits, 2);
    assert_eq!(b.game.corp.clicks, 2);
    assert!(b.game.rig.is_empty());
}

// resourcesScore:313
#[test]
fn a_return_to_grip_opens_the_free_rez_even_without_a_trash() {
    let mut b = deal(
        &["muertos_gang_member"],
        &[],
        json!({"servers":[{"id":"remote1","root":["pad_campaign"]}],"corp":{"hand":["hatchet_job"]}}),
    );
    let member = installed(&b, "muertos_gang_member").unwrap().uid;
    let pad = b.game.server("remote1").unwrap().root[0].uid;
    ready(&mut b, Corp);
    play_corp(&mut b, "hatchet_job");
    b.mode(0);
    b.mode(0);
    target(&mut b, pad);
    assert!(b.game.runner.hand.iter().any(|p| p.uid == member));
    assert!(b.game.piece(pad).unwrap().rezzed);
}

// resourcesScore:325
#[test]
fn journalism_triggers_an_hq_access_steal_and_a_draw() {
    let mut b = from_piles(
        &[
            "investigative_journalism",
            "raymond_flint",
            "tallie_perrault",
            "human_first",
        ],
        &[],
        json!({}),
        "sure_gamble",
        "project_atlas",
    );
    act(&mut b, "investigative_journalism");
    ready(&mut b, Runner);
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.runner.points, 2);
    assert_eq!(b.game.runner.credits, 22);
    act(&mut b, "tallie_perrault");
    assert_eq!(b.game.runner.hand.len(), 6);
}
