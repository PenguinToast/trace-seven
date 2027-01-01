use super::*;

// Hardware:37
#[test]
fn printed_link_lasts_only_while_the_hardware_is_installed() {
    for print in [
        "forger",
        "llds_memory_diamond",
        "polyhistor",
        "reflection",
        "sports_hopper",
        "the_toolbox",
        "security_nexus",
    ] {
        let mut b = board();
        let n = runner::link(&b.game);
        let uid = rig(&mut b, print);
        assert_eq!(
            runner::link(&b.game),
            n + if print == "the_toolbox" { 2 } else { 1 },
            "{print}"
        );
        if print == "reflection" {
            assert_eq!(runner::max_memory(&b.game), 5);
        }
        trash(&mut b, uid);
        assert_eq!(runner::link(&b.game), n, "{print}");
    }
}

// Hardware:48
#[test]
fn obelus_counts_removable_and_additional_tags_in_grip_limit() {
    let mut b = board();
    rig(&mut b, "obelus");
    b.game.runner.tags = 2;
    assert_eq!(runner::hand_size(&b.game), 7);
    set_identity(&mut b, "acme_consulting_the_truth_you_need");
    let ice = live(&mut b, "ice_wall", "rd");
    ice_rows::encounter(&mut b.game, ice);
    assert_eq!(runner::hand_size(&b.game), 8);
}

// Hardware:68
#[test]
fn titanium_ribs_exposes_the_precise_damage_choice_after_installation() {
    let mut b = board();
    for _ in 0..2 {
        hand(&mut b, "sure_gamble");
    }
    rig(&mut b, "titanium_ribs");
    assert!(b.game.runner.hand.is_empty());
    let keep = hand(&mut b, "stimhack");
    let lose = hand(&mut b, "diesel");
    b.game.damage(1, Damage::Net).unwrap();
    settle(&mut b);
    choose(&mut b, lose);
    assert!(has(&b.game.runner.discard, lose));
    assert!(has(&b.game.runner.hand, keep));
}

// Hardware:86
#[test]
fn bookmark_retrieves_every_held_copy_without_spending_a_click() {
    let mut b = board();
    let source = rig(&mut b, "bookmark");
    let pair = ["sure_gamble", "diesel"].map(|p| hand(&mut b, p));
    use_mode(&mut b, source, "store");
    for uid in pair {
        choose(&mut b, uid);
    }
    let clicks = b.game.runner.clicks;
    use_mode(&mut b, source, "trash-retrieve");
    assert_eq!(b.game.runner.clicks, clicks);
    assert!(pair.iter().all(|&uid| has(&b.game.runner.hand, uid)));
    assert!(has(&b.game.runner.discard, source));
}

// Hardware:106
#[test]
fn friday_chip_collects_a_virus_for_a_corp_trash_outside_a_run() {
    let mut b = board();
    let source = rig(&mut b, "friday_chip");
    let target = install(&mut b, "pad_campaign", "new");
    trash(&mut b, target);
    boolean(&mut b, true);
    assert_eq!(piece(&b, source).virus, 1);
}

// Hardware:113
#[test]
fn mache_spends_three_of_four_power_counters_on_the_top_card() {
    let mut b = board();
    let source = rig(&mut b, "mache");
    let draw = top(&mut b, "sure_gamble");
    edit(&mut b, source).power = 4;
    activate(&mut b, source);
    assert_eq!(piece(&b, source).power, 1);
    assert!(has(&b.game.runner.hand, draw));
}

// Hardware:122
#[test]
fn minds_eye_only_charges_for_rd_success() {
    let mut b = board();
    let source = rig(&mut b, "minds_eye");
    for site in ["hq", "rd"] {
        b.run(site);
        if site == "rd" {
            through(&mut b, |b| b.offers().iter().any(|o| o["answer"] == true));
            boolean(&mut b, true);
        }
        finish(&mut b);
        assert_eq!(piece(&b, source).power, i16::from(site == "rd"));
    }
}

// Hardware:131
#[test]
fn pennyshaver_adds_an_extra_credit_before_cashing_out() {
    let mut b = board();
    let source = rig(&mut b, "pennyshaver");
    b.run("rd");
    finish(&mut b);
    assert_eq!(piece(&b, source).credits, 1);
    let balance = b.game.runner.credits;
    activate(&mut b, source);
    assert_eq!(b.game.runner.credits, balance + 2);
    assert_eq!(piece(&b, source).credits, 0);
}

// Hardware:143
#[test]
fn reflection_reveals_the_hq_print_on_jack_out_without_moving_the_copy() {
    let mut b = board();
    let target = hand(&mut b, "hedge_fund");
    rig(&mut b, "reflection");
    b.run("rd");
    during(&mut b, |a| a["kind"] == "jack-out");
    let print = piece(&b, target).id;
    assert!(
        b.game.activity().events.iter().any(|e| {
            matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&print))
        })
    );
    assert!(has(&b.game.corp.hand, target));
}

// Hardware:152
#[test]
fn spinal_modem_funds_icebreaker_abilities_exclusively() {
    let mut b = board();
    let modem = rig(&mut b, "spinal_modem");
    let breaker = rig(&mut b, "corroder");
    b.game.runner.credits = 0;
    assert_eq!(pay::ability(&b.game, breaker), 2);
    assert_eq!(pay::trace(&b.game), 0);
    assert_eq!(pay::ability(&b.game, modem), 0);
}

// Hardware:161
#[test]
fn respirocytes_draws_on_a_later_turn_with_an_empty_grip() {
    let mut b = board();
    hand(&mut b, "sure_gamble");
    let source = rig(&mut b, "respirocytes");
    assert_eq!(piece(&b, source).power, 1);
    let uid = b.game.runner.hand[0].uid;
    trash(&mut b, uid);
    assert!(b.game.runner.hand.is_empty());
    let draw = top(&mut b, "diesel");
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.hand, draw));
    assert_eq!(piece(&b, source).power, 2);
}

// Hardware:211
#[test]
fn personal_evolution_steal_inflicts_net_damage_on_the_only_grip_card() {
    let mut b = board();
    set_identity(&mut b, "jinteki_personal_evolution");
    hand(&mut b, "hostile_takeover");
    let victim = hand(&mut b, "sure_gamble");
    b.run("hq");
    during(&mut b, |a| a["access"] == "steal");
    finish(&mut b);
    assert!(has(&b.game.runner.discard, victim));
    assert_eq!(b.game.runner.core, 0);
}

// Hardware:248
#[test]
fn corp_identities_refill_their_printed_recurring_credits_at_turn_start() {
    for (print, n) in [
        ("nbn_making_news", 2),
        ("weyland_consortium_because_we_built_it", 1),
    ] {
        let mut b = table();
        let uid = set_identity(&mut b, print);
        start(&mut b);
        assert_eq!(piece(&b, uid).credits, n, "{print}");
    }
}

// Hardware:265
#[test]
fn knobkierie_reserves_three_memory_for_viruses_only() {
    let mut b = board();
    rig(&mut b, "knobkierie");
    for print in ["datasucker", "imp", "medium"] {
        rig(&mut b, print);
    }
    assert_eq!(runner::memory(&b.game), 0);
    rig(&mut b, "corroder");
    assert_eq!(runner::memory(&b.game), 1);
    rig(&mut b, "datasucker");
    assert_eq!(runner::memory(&b.game), 2);
}

// Hardware:307
#[test]
fn every_unlimited_console_replaces_a_different_console_and_preserves_ordinary_hardware() {
    for print in trace7_catalog::prints().filter(|p| {
        p.card().has_subtype("console") && p.card().formats.iter().any(|f| f == "unlimited")
    }) {
        let mut b = board();
        let kept = rig(&mut b, "akamatsu_mem_chip");
        let old = rig(
            &mut b,
            if print.name() == "pennyshaver" {
                "desperado"
            } else {
                "pennyshaver"
            },
        );
        for _ in 0..4 {
            hand(&mut b, "sure_gamble");
        }
        let incoming = rig(&mut b, print.name());
        assert!(installed(&b, incoming), "{}", print.name());
        assert!(has(&b.game.runner.discard, old), "{}", print.name());
        assert!(installed(&b, kept), "{}", print.name());
    }
}

// Hardware:357
#[test]
fn merged_spy_camera_modes_keep_distinct_terms_in_either_menu_order() {
    use std::collections::BTreeMap;
    let mut b = board();
    let camera = rig(&mut b, "spy_camera");
    let mut actions = b
        .game
        .actions()
        .into_iter()
        .zip(b.offers())
        .filter(|(a, _)| matches!(a,Action::Ability{uid,..} if *uid==camera))
        .collect::<Vec<_>>();
    assert_eq!(actions.len(), 2);
    let terms = |rows: &[(Action, serde_json::Value)]| {
        rows.iter()
            .map(|(action, row)| {
                (
                    row["abilityMode"].as_str().unwrap().to_owned(),
                    serde_json::to_vec(&b.game.offer_terms(action)).unwrap(),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    let original = terms(&actions);
    assert_ne!(original["stack-order"], original["look-rd"]);
    actions.reverse();
    assert_eq!(terms(&actions), original);
}

// Hardware:174
#[test]
fn sunny_plus_nexus_bypasses_ice_by_tying_the_trace_with_two_credits() {
    let mut b = board();
    set_identity(&mut b, "sunny_lebeau_security_specialist");
    rig(&mut b, "security_nexus");
    live(&mut b, "ice_wall", "rd");
    b.game.corp.credits = 0;
    active(&mut b, Runner);
    b.run("rd");
    through(&mut b, |b| b.offers().iter().any(|o| o["answer"] == true));
    boolean(&mut b, true);
    if b.game.actions().contains(&Action::Bid(0)) && b.game.side == Corp {
        choose_action(&mut b, Action::Bid(0));
    }
    choose_action(&mut b, Action::Bid(2));
    finish(&mut b);
    assert!(
        b.game
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "rd")
    );
    assert_eq!(b.game.runner.tags, 0);
}

// Hardware:185
#[test]
fn silhouette_and_zamba_only_expose_and_pay_on_the_first_hq_success() {
    let mut b = board();
    set_identity(&mut b, "silhouette_stealth_operative");
    let target = install(&mut b, "pad_campaign", "new");
    rig(&mut b, "zamba");
    let before = b.game.runner.credits;
    for first in [true, false] {
        b.run("hq");
        if first {
            through(&mut b, |b| {
                offered(b, target) || b.game.actions().contains(&Action::Answer(true))
            });
            if !offered(&b, target) {
                boolean(&mut b, true);
            }
            choose(&mut b, target);
            boolean(&mut b, true);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.credits, before + 1);
        assert!(!piece(&b, target).rezzed);
        assert!(piece(&b, target).runner_seen);
    }
}

// Hardware:199
#[test]
fn azmari_only_earns_two_credits_for_the_first_matching_event() {
    let mut b = board();
    set_identity(&mut b, "azmari_edtech_shaping_the_future");
    active(&mut b, Corp);
    name_type(&mut b, crate::Kind::Event);
    active(&mut b, Runner);
    let before = b.game.corp.credits;
    for _ in 0..2 {
        let card = hand(&mut b, "sure_gamble");
        choose(&mut b, card);
        finish(&mut b);
        assert_eq!(b.game.corp.credits, before + 2);
    }
}

// Hardware:221
#[test]
fn replicating_perfection_requires_a_central_attempt_but_no_success_or_fee() {
    let mut b = board();
    set_identity(&mut b, "jinteki_replicating_perfection");
    install(&mut b, "pad_campaign", "new");
    let free = |b: &Board, server: &str| {
        let site = b.game.server(server).unwrap();
        run::fees::prohibition(&b.game, site).is_none() && run::fees::basic(&b.game, site).free()
    };
    assert!(free(&b, "rd"));
    assert!(!free(&b, "remote1"));
    active(&mut b, Runner);
    b.run("rd");
    during(&mut b, |a| a["kind"] == "jack-out");
    finish(&mut b);
    assert!(b.game.this_turn.successful.is_empty());
    assert!(free(&b, "remote1"));
}

// Hardware:229
#[test]
fn new_angeles_sol_plays_surveillance_sweep_from_archives_after_scoring() {
    let mut b = board();
    active(&mut b, Corp);
    set_identity(&mut b, "new_angeles_sol_your_news");
    let current = identity::discard(&mut b, "surveillance_sweep");
    let held = hand(&mut b, "surveillance_sweep");
    let target = agenda(&mut b, "hostile_takeover", "new");
    score(&mut b, target);
    assert_eq!(
        b.game.actions(),
        [
            Action::Select(held),
            Action::Select(current),
            Action::Answer(false)
        ]
    );
    let offers = b.offers();
    assert_eq!(offers[0]["card"], b.game.uid(held));
    assert!(offers[0].get("pickByTitle").is_none());
    assert_eq!(offers[1]["card"], b.game.uid(current));
    assert_eq!(offers[1]["pickByTitle"], true);
    choose(&mut b, current);
    assert_eq!(b.game.current(Corp).unwrap().uid, current);
    assert!(b.game.corp.hand.iter().any(|p| p.uid == held));
}

// Hardware:256
#[test]
fn an_authored_gamedragon_attachment_requires_a_non_ai_breaker() {
    use serde_json::json;
    let position = |host: &str| {
        crate::test_support::rig::position(
            json!([{"id":host,"hosted":[{"id":"gamedragon_pro","installed":2}]}]),
            &[],
            json!([]),
            &[],
        )
    };
    let b = Board::open(position("corroder")).reopen();
    let [host, child] = &b.game.rig[..] else {
        panic!("missing hosted hardware")
    };
    assert_eq!(child.id.name(), "gamedragon_pro");
    assert_eq!(child.host, Some(host.uid));
    assert_eq!(child.installed, 2);
    assert_eq!(run::strength(&b.game, host.uid), Some(3));
    assert_eq!(runner::memory(&b.game), 1);
    for host in ["crypsis", "daily_casts"] {
        let puzzle = serde_json::from_value::<crate::puzzle::Position>(position(host)).unwrap();
        assert!(puzzle.open().is_err(), "{host}");
    }
    for child in [
        json!({"id":"gamedragon_pro", "faceup":false}),
        json!({"id":"gamedragon_pro", "hosted":["gamedragon_pro"]}),
    ] {
        let mut spec = position("corroder");
        spec["rig"][0]["hosted"][0] = child;
        let puzzle = serde_json::from_value::<crate::puzzle::Position>(spec).unwrap();
        assert!(puzzle.open().is_err());
    }
}

// Hardware:275
#[test]
fn dorm_computer_prevents_the_tag_cost_and_funhouse_ends_the_run() {
    let mut b = board();
    let dorm = rig(&mut b, "dorm_computer");
    live(&mut b, "funhouse", "rd");
    active(&mut b, Runner);
    activate(&mut b, dorm);
    destination(&mut b, "rd");
    finish(&mut b);
    assert!(b.game.this_turn.successful.is_empty());
    assert_eq!(b.game.runner.tags, 0);
}

// Hardware:287
#[test]
fn navi_mumbai_allows_the_conditional_e3_break_after_mimic() {
    let mut b = board();
    let extra = rig(&mut b, "e3_feedback_implants");
    let camera = rig(&mut b, "spy_camera");
    assert!(offered(&b, camera));
    let mimic = rig(&mut b, "mimic");
    live(&mut b, "rototurret", "hq");
    live(&mut b, "navi_mumbai_city_grid", "hq");
    active(&mut b, Runner);
    let before = b.game.runner.credits;
    b.run("hq");
    through(&mut b, |b| {
        b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Encounter(run::Choice::Break{uid,..}) if *uid==mimic))
    });
    let i = b
        .game
        .actions()
        .iter()
        .position(|a| matches!(a, Action::Encounter(run::Choice::Break{uid,..}) if *uid==mimic))
        .unwrap();
    assert!(!offered(&b, camera));
    b.choose_index(i, None);
    if b.offers().iter().any(|a| a["subIndex"] == 0) {
        b.choose(|a| a["subIndex"] == 0);
    }
    let offer = b.game.offered_break().unwrap();
    assert_eq!(
        (offer.source, offer.rate.credits, offer.eligible),
        (extra, 1, vec![1])
    );
    boolean(&mut b, true);
    finish(&mut b);
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert_eq!(b.game.runner.credits, before - 2);
}

// Hardware:319
#[test]
fn mu_safecracker_needs_two_stealth_credits_even_with_a_full_pool() {
    let mut b = board();
    rig(&mut b, "mu_safecracker");
    let mantle = rig(&mut b, "mantle");
    let before = b.game.runner.credits;
    for n in [1, 2] {
        edit(&mut b, mantle).credits = n;
        let prior = b.accesses.len();
        b.run("rd");
        if n == 2 {
            through(&mut b, |b| b.offers().iter().any(|o| o["answer"] == true));
            boolean(&mut b, true);
        }
        finish(&mut b);
        assert_eq!(b.accesses.len() - prior, n as usize);
        assert_eq!(piece(&b, mantle).credits, 2 - n);
        assert_eq!(b.game.runner.credits, before);
    }
}

// Hardware:334
#[test]
fn bookmark_and_spy_camera_keep_all_five_click_and_paid_offers_distinct() {
    let mut b = table();
    let bookmark = install(&mut b, "bookmark", "");
    let camera = install(&mut b, "spy_camera", "");
    start(&mut b);
    for _ in 0..3 {
        through(&mut b, |b| b.game.actions().contains(&Action::Credit));
        b.kind("credit");
    }
    through(&mut b, |b| b.game.actions().contains(&Action::EndTurn));
    b.kind("end-turn");
    while b.game.phase == Phase::Discard {
        b.kind("select");
    }
    finish(&mut b);
    let actions = b.game.actions();
    for (i, action) in actions.iter().enumerate() {
        assert!(!actions[..i].contains(action));
    }
    for (uid, count) in [(camera, 2), (bookmark, 3)] {
        assert_eq!(
            b.offers()
                .iter()
                .filter(|o| o["card"] == b.game.uid(uid))
                .count(),
            count
        );
    }
    let clicks = b.game.runner.clicks;
    use_mode(&mut b, bookmark, "trash-retrieve");
    assert!(has(&b.game.runner.discard, bookmark));
    assert_eq!(b.game.runner.clicks, clicks);
    assert!(installed(&b, camera));
}
