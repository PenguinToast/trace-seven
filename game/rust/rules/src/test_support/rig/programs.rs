//! tests/matches/rigPrograms.test.ts — rewards, hosting and turn boundaries.
use super::*;

/// The puzzle description handles installed cards. Complete pre-existing host
/// links before the first move so that every checkpoint contains physical UIDs.
fn attach_to_ice(b: &mut Board) {
    let ice = b.game.servers[0].ice[0].uid;
    b.game.rig.last_mut().unwrap().host = Some(ice);
}

fn begin_turn(mut b: Board) -> Board {
    b.kind("credit");
    b.kind("end-turn");
    b
}

// rigPrograms:240
#[test]
fn morning_turns_the_hosted_copy_faceup_and_another_can_join_it_uninstalled() {
    let print = "matryoshka";
    let mut p = corp(json!([print, print]), 1);
    p["runner"]["hand"] = json!([print]);
    let mut b = Board::open(p);
    let uid = b.game.rig[0].uid;
    let copy = b.game.rig.pop().unwrap();
    b.game.host_card(copy, uid, false).unwrap();
    assert!(!b.game.hosted[0].faceup);
    let mut b = begin_turn(b);
    b.choose(|a| a["id"] == print && a["kind"] == "ability");
    assert_eq!(pile(&b.game.rig), [print]);
    assert_eq!(b.held(), [print, print]);
    assert!(
        b.game
            .hosted
            .iter()
            .all(|p| p.faceup && p.host == Some(uid))
    );
}

// rigPrograms:250
#[test]
fn installing_a_program_only_rewards_an_accepted_host() {
    let mut b = table(json!(["scheherazade"]), &["cache"], json!([]), &[]);
    b.card("cache");
    let uid = b.game.rig[0].uid;
    for host in [true, false] {
        let mut branch = b.reopen();
        if host {
            branch.card("scheherazade");
        } else {
            branch.decline();
        }
        assert_eq!(branch.game.runner.credits, if host { 24 } else { 23 });
        assert_eq!(
            installed(&branch, "cache").unwrap().host,
            host.then_some(uid)
        );
    }
}

// rigPrograms:259
#[test]
fn a_morning_exchange_can_set_aside_a_facedown_grip_card_or_decline() {
    let mut p = corp(json!(["read_write_share"]), 1);
    p["runner"]["hand"] = json!(["diesel"]);
    let mut b = begin_turn(Board::open(p));
    let mut skip = b.reopen();
    skip.decline();
    assert_eq!(pile(&skip.game.runner.hand), ["diesel"]);
    b.card("diesel");
    assert_eq!(pile(&b.game.runner.hand), ["sure_gamble"]);
    assert_eq!(b.held(), ["diesel"]);
    assert!(!b.game.hosted[0].faceup);
}

// rigPrograms:269
#[test]
fn morning_charges_hosted_and_unhosted_programs_and_marks_exactly_one_central() {
    for print in ["botulus", "parasite", "fermenter", "incubator", "trope"] {
        let on_ice = matches!(print, "botulus" | "parasite");
        let mut p = corp(json!([print]), 1);
        if on_ice {
            p["servers"][0]["ice"] = json!(["wall_of_static"]);
        }
        let mut b = Board::open(p);
        if on_ice {
            attach_to_ice(&mut b);
        }
        let b = begin_turn(b);
        let tool = installed(&b, print).unwrap();
        assert_eq!(
            if print == "trope" {
                tool.power
            } else {
                tool.virus
            },
            1,
            "{print}"
        );
    }
    let b = begin_turn(Board::open(corp(json!(["tunnel_vision"]), 1)));
    assert!(matches!(
        b.game.runner_state.this_turn.mark.as_deref(),
        Some("rd" | "hq" | "archives")
    ));
}

// rigPrograms:279
#[test]
fn transferring_a_single_virus_satisfies_either_host_destruction_threshold() {
    for (print, n) in [("trypano", 4), ("parasite", 0)] {
        let mut b = table(
            json!([{"id":"incubator","counters":{"virus":1}},{"id":print,"counters":{"virus":n}}]),
            &[],
            json!(["ice_wall"]),
            &[],
        );
        attach_to_ice(&mut b);
        b.card("incubator");
        assert_eq!(pile(&b.game.corp.discard), ["ice_wall"]);
        let mut actual = pile(&b.game.runner.discard);
        actual.sort_unstable();
        assert_eq!(actual, ["incubator", print]);
    }
}

// rigPrograms:335
#[test]
fn only_the_first_installed_card_trashed_draws_for_reaver() {
    let mut b = table(
        json!(["reaver", "fermenter", "fermenter"]),
        &[],
        json!([]),
        &[],
    );
    b.card("fermenter");
    b.card("fermenter");
    assert_eq!(pile(&b.game.runner.hand), ["sure_gamble"]);
    assert_eq!(pile(&b.game.runner.discard), ["fermenter", "fermenter"]);
}

// rigPrograms:342
#[test]
fn nanuq_is_removed_on_both_a_score_and_a_steal() {
    let mut p = corp(json!(["nanuq"]), 1);
    p["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","root":[{"id":"project_atlas","counters":{"advancement":3}}]}));
    let mut scored = Board::open(p);
    scored.kind("score");
    let mut p = position(json!(["nanuq"]), &[], json!([]), &[]);
    p["corp"]["hand"] = json!(["project_atlas"]);
    let mut stolen = Board::open(p);
    stolen.run("hq");
    stolen.pass();
    stolen.choose(|a| a["access"] == "steal");
    for b in [scored, stolen] {
        assert!(installed(&b, "nanuq").is_none());
        assert_eq!(pile(&b.game.runner.removed), ["nanuq"]);
    }
}

// rigPrograms:355
#[test]
fn turn_end_returns_the_breaker_clears_power_and_trashes_an_unfulfilled_bonus() {
    let mut p = position(
        json!(["chameleon",{"id":"mammon","counters":{"power":2}}]),
        &[],
        json!([]),
        &[],
    );
    p["clicks"] = 1.into();
    let mut b = begin_turn(Board::open(p));
    b.card("mammon");
    assert_eq!(pile(&b.game.runner.hand), ["chameleon"]);
    assert_eq!(installed(&b, "mammon").unwrap().power, 0);
    let mut extra = begin_turn(Board::open(corp(json!(["algernon"]), 1)));
    extra.answer(true);
    for _ in 0..5 {
        extra.kind("credit");
    }
    extra.kind("end-turn");
    assert_eq!(pile(&extra.game.runner.discard), ["algernon"]);
}

// rigPrograms:366
#[test]
fn recurring_and_click_income_each_pay_at_their_own_time() {
    let b = begin_turn(Board::open(corp(json!(["rezeki"]), 1)));
    assert_eq!(b.game.runner.credits, 25);
    let mut pay = table(
        json!([{"id":"coalescence","counters":{"power":1}}]),
        &[],
        json!([]),
        &[],
    );
    pay.card("coalescence");
    assert_eq!(pay.game.runner.credits, 26);
    assert_eq!(installed(&pay, "coalescence").unwrap().power, 0);
}

// rigPrograms:374
#[test]
fn a_third_virus_derezzes_ice_and_a_zero_strength_encounter_destroys_it() {
    let mut p = corp(json!([{"id":"tranquilizer","counters":{"virus":2}}]), 1);
    p["servers"][0]["ice"] = json!(["ice_wall"]);
    let mut b = Board::open(p);
    attach_to_ice(&mut b);
    let b = begin_turn(b);
    assert!(!b.game.servers[0].ice[0].rezzed);
    assert_eq!(installed(&b, "tranquilizer").unwrap().virus, 3);
    let mut b = table(
        json!([{"id":"chisel","counters":{"virus":1}}]),
        &[],
        json!(["ice_wall"]),
        &[],
    );
    attach_to_ice(&mut b);
    b.run("hq");
    assert_eq!(pile(&b.game.corp.discard), ["ice_wall"]);
    assert_eq!(pile(&b.game.runner.discard), ["chisel"]);
}

// rigPrograms:383
#[test]
fn a_silenced_host_loses_its_dynamic_strength_bonus() {
    let mut b = table(json!([]), &["hush"], json!(["wraparound"]), &[]);
    let target = b.game.servers[0].ice[0].uid;
    assert_eq!(run::strength(&b.game, target), Some(7));
    b.card("hush");
    assert_eq!(installed(&b, "hush").unwrap().host, Some(target));
    assert_eq!(run::strength(&b.game, target), Some(0));
}

// rigPrograms:392
#[test]
fn the_search_cost_and_sacrifice_stand_even_without_an_install() {
    let mut p = position(json!(["self_modifying_code"]), &[], json!([]), &[]);
    p["runner"]["deck"] = json!(["mimic", "diesel"]);
    let mut start = Board::open(p);
    start.card("self_modifying_code");
    for find in [true, false] {
        let mut b = start.reopen();
        if find {
            b.card("mimic");
        } else {
            b.decline();
        }
        assert_eq!(pile(&b.game.runner.discard), ["self_modifying_code"]);
        assert_eq!(b.game.runner.credits, if find { 19 } else { 22 });
        assert_eq!(installed(&b, "mimic").is_some(), find);
    }
}

fn trash_two(rig: Value) -> Board {
    let mut p = position(rig, &["apocalypse"], json!(["ice_wall", "yagura"]), &[]);
    p["flags"] = json!({"success:hq":1,"success:rd":1,"success:archives":1});
    let mut b = Board::open(p);
    b.card("apocalypse");
    b
}

#[test]
fn the_counter_shortcut_preserves_single_answers_and_never_combines_distinct_sources() {
    let mut b = trash_two(json!(["consume"]));
    b.answer(true);
    assert!(b.game.rig[0].faceup);
    assert_eq!(b.game.rig[0].virus, 1);
    b.answer(false);
    assert_eq!(b.game.rig[0].virus, 1);
    assert!(!b.game.rig[0].faceup);

    let mut competing = trash_two(json!(["consume", "reaver"]));
    assert!(!competing.offers().iter().any(|a| a["mode"].is_number()));
    competing.card("reaver");
    assert_eq!(pile(&competing.game.runner.hand), ["sure_gamble"]);
    competing.mode(2);
    assert_eq!(competing.game.rig[0].virus, 2);
}

// rigPrograms:402
#[test]
fn the_runner_can_collect_zero_one_or_both_trash_rewards_before_flipping_facedown() {
    let start = trash_two(json!(["consume"]));
    let trash: Vec<_> = start
        .game
        .activity()
        .events
        .iter()
        .filter(|e| matches!(e.fact, crate::Occurrence::Trash { .. }))
        .map(|e| Some(e.id))
        .collect();
    assert_eq!(trash.len(), 2);
    for n in [0_i16, 1, 2] {
        let mut b = start.reopen();
        b.mode(n);
        let parents: Vec<_> = b
            .game
            .activity()
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.fact,
                    crate::Occurrence::Counter {
                        kind: CounterKind::Virus,
                        ..
                    }
                )
            })
            .map(|e| e.parent)
            .collect();
        assert_eq!(parents, trash[..n as usize]);
        assert_eq!(b.game.rig[0].virus, n);
        assert!(!b.game.rig[0].faceup);
        assert_eq!(b.game.corp.discard.len(), 2);
    }
}

// rigPrograms:414
#[test]
fn a_free_archives_replacement_and_a_paid_hq_access_host_the_right_card() {
    let mut p = position(json!(["heliamphora"]), &[], json!([]), &[]);
    p["corp"]["discard"] = json!(["hedge_fund"]);
    let mut start = Board::open(p);
    start.run("archives");
    start.pass();
    for accept in [true, false] {
        let mut b = start.reopen();
        b.answer(accept);
        assert_eq!(b.game.corp.discard.len(), usize::from(!accept));
        assert_eq!(
            b.game.hosted.first().and_then(|p| p.host),
            accept.then_some(b.game.rig[0].uid)
        );
        assert_eq!(b.game.runner.credits, 24);
    }
    let mut b = table(json!(["cupellation"]), &[], json!([]), &[]);
    b.run("hq");
    b.pass();
    b.choose(|a| a["accessSource"] == "cupellation");
    assert_eq!(b.game.hosted[0].host, Some(b.game.rig[0].uid));
    assert_eq!(b.game.runner.credits, 23);
}

// rigPrograms:427
#[test]
fn a_purge_returns_the_hosted_asset_and_trashes_two_other_hq_cards() {
    let mut p = corp(json!(["heliamphora", "physarum_entangler"]), 3);
    p["servers"][0]["ice"] = json!(["ice_wall"]);
    p["corp"]["hand"] = json!(["yagura", "hedge_fund", "ice_wall"]);
    p["corp"]["discard"] = json!(["pad_campaign"]);
    let mut b = Board::open(p);
    attach_to_ice(&mut b);
    let held = b.game.corp.discard.pop().unwrap();
    b.game.host_card(held, b.game.rig[0].uid, true).unwrap();
    b.kind("purge");
    b.card("heliamphora");
    assert_eq!(b.game.corp.hand.len(), 1);
    assert_eq!(b.game.corp.discard.len(), 3);
    assert!(pile(&b.game.corp.discard).contains(&"pad_campaign"));
    assert_eq!(b.game.runner.discard.len(), 2);
    assert_eq!(b.game.servers[0].ice[0].id.name(), "ice_wall");
}
