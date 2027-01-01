//! Optional identity effects before and during Corp windows.
use super::*;
use crate::{Effect, Event, Kind};

fn third_action(op: &str, credits: i16) -> Board {
    let mut b = deal("mirrormorph_endless_iteration");
    b.game.corp.credits = credits;
    let op = hand(&mut b, op);
    start(&mut b);
    b.kind("credit");
    b.kind("draw");
    choose(&mut b, op);
    b
}

// IdentityOptional:17
#[test]
fn mirrormorph_distinguishes_no_bonus_gain_and_an_unused_action() {
    for mode in ["decline", "gain", "action"] {
        let mut b = third_action("hedge_fund", 5);
        b.choose(|a| a["mode"] == mode);
        assert_eq!(b.game.corp.credits, 10 + i16::from(mode == "gain"));
        assert_eq!(b.game.corp.clicks, u8::from(mode == "action"));
        assert_eq!(
            b.game.this_turn.distinct_action_from.is_some(),
            mode == "action"
        );
    }
}

// IdentityOptional:35
#[test]
fn terminal_ipo_leaves_optional_income_but_no_fourth_action() {
    let mut b = third_action("ipo", 12);
    assert!(!b.offers().iter().any(|a| a["mode"] == "action"));
    b.choose(|a| a["mode"] == "decline");
    assert_eq!(
        b.game.corp.credits,
        26 - id("ipo").unwrap().card().cost.unwrap()
    );
    assert_eq!(b.game.corp.clicks, 0);
}

// IdentityOptional:53
#[test]
fn synapse_requires_a_removable_tag_and_retains_income_on_declining_install() {
    let mut b = table();
    let source = set_identity(&mut b, "synapse_global_faster_than_thought");
    install(&mut b, "paparazzi", "");
    let wall = hand(&mut b, "ice_wall");
    start(&mut b);
    let before = b.game.corp.credits;
    assert!(!offered(&b, source));
    b.game.runner.tags = 1;
    b.kind("credit");
    activate(&mut b, source);
    b.choose(|a| a["mode"] == "decline");
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.corp.hand, wall));
    assert_eq!(b.game.corp.credits, before + 3);
    assert_eq!(b.game.corp.clicks, 1);
}

// IdentityOptional:71
#[test]
fn azmari_retains_the_previous_name_on_a_later_decline() {
    for (kind, print) in [
        (Kind::Hardware, "akamatsu_mem_chip"),
        (Kind::Resource, "daily_casts"),
    ] {
        let mut b = fixture(Corp);
        let me = set_identity(&mut b, "azmari_edtech_shaping_the_future");
        name_type(&mut b, kind);
        b.game.serial += 2;
        trigger(&mut b, me, Event::DiscardEnded);
        identity::decline(&mut b);
        active(&mut b, Runner);
        let before = b.game.corp.credits;
        for card in ["cleaver", print, print] {
            rig(&mut b, card);
        }
        assert_eq!(b.game.corp.credits, before + 2);
    }
}

// IdentityOptional:87
#[test]
fn sportsmetal_can_take_income_for_both_a_score_and_a_theft() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "sportsmetal_go_big_or_go_home");
    let target = agenda(&mut b, "project_atlas", "new");
    let before = b.game.corp.credits;
    let hand = b.game.corp.hand.len();
    score(&mut b, target);
    boolean(&mut b, true);
    active(&mut b, Runner);
    top(&mut b, "project_atlas");
    b.run("rd");
    steal(&mut b);
    through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
    boolean(&mut b, true);
    finish(&mut b);
    assert_eq!(b.game.corp.credits, before + 4);
    assert_eq!(b.game.corp.hand.len(), hand);
}

// IdentityOptional:110
#[test]
fn editorial_division_can_take_only_a_liability_and_decline_or_fail_the_search() {
    for mode in ["take", "decline", "shuffle"] {
        let mut b = fixture(Corp);
        let me = set_identity(&mut b, "editorial_division_ad_nihilum");
        let liability = top(&mut b, "piranhas");
        let wall = top(&mut b, "ice_wall");
        let before = b.game.uid(wall);
        let publicity = |b: &mut Board| {
            b.game
                .effects(Corp, me, &[Effect::BadPublicity(1)])
                .unwrap();
            settle(b);
        };
        publicity(&mut b);
        assert!(!offered(&b, wall));
        boolean(&mut b, mode != "decline");
        if mode != "decline" {
            assert!(offered(&b, liability));
            assert!(!offered(&b, wall));
            if mode == "take" {
                choose(&mut b, liability);
            } else {
                identity::decline(&mut b);
            }
        }
        let revealed=b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id("piranhas").unwrap())));
        publicity(&mut b);
        assert_eq!(b.game.phase, Phase::Action);
        assert_eq!(has(&b.game.corp.hand, liability), mode == "take");
        assert_eq!(has(&b.game.corp.deck, liability), mode != "take");
        assert_eq!(revealed, mode == "take");
        assert_eq!(b.game.uid(wall) == before, mode == "decline");
    }
}

// IdentityOptional:128
#[test]
fn ob_can_pass_then_find_and_rez_piranhas_by_taking_publicity() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
    let first = live(&mut b, "ansel_1_0", "hq");
    let second = live(&mut b, "ansel_1_0", "rd");
    let next = top(&mut b, "piranhas");
    b.game.corp.credits = 0;
    trash(&mut b, first);
    identity::decline(&mut b);
    assert!(has(&b.game.corp.deck, next));
    trash(&mut b, second);
    boolean(&mut b, true);
    choose(&mut b, next);
    destination(&mut b, "hq");
    boolean(&mut b, true);
    assert!(installed(&b, next) && piece(&b, next).rezzed);
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.corp.credits, 0);
}

// IdentityOptional:145
#[test]
fn first_install_bonus_is_consumed_even_if_the_corp_skips_it() {
    for print in ["a_teia_ip_recovery", "asa_group_security_through_vigilance"] {
        let mut b = fixture(Corp);
        set_identity(&mut b, print);
        let spare = hand(&mut b, "ice_wall");
        install(&mut b, "pad_campaign", "new");
        identity::decline(&mut b);
        install(&mut b, "hostile_takeover", "new");
        finish(&mut b);
        assert_eq!(b.game.phase, Phase::Action, "{print}");
        assert!(has(&b.game.corp.hand, spare));
        assert_eq!(
            b.game
                .installed()
                .filter(|p| p.id.card().side == Corp)
                .count(),
            2
        );
    }
}

// IdentityOptional:159
#[test]
fn scoring_and_theft_can_leave_identity_bonuses_unclaimed() {
    for print in [
        "titan_transnational_investing_in_your_future",
        "haas_bioroid_precision_design",
        "new_angeles_sol_your_news",
        "poetri_luxury_brands_all_the_rage",
        "tao_salonga_telepresence_magician",
    ] {
        let mut b = fixture(Corp);
        set_identity(&mut b, print);
        let a = live(&mut b, "ice_wall", "hq");
        let c = live(&mut b, "ice_wall", "rd");
        let lag = identity::discard(&mut b, "lag_time");
        let pad = top(&mut b, "pad_campaign");
        let target = agenda(&mut b, "project_atlas", "new");
        score(&mut b, target);
        if print == "new_angeles_sol_your_news" {
            b.choose(|a| {
                a["mode"] == "decline" && a["defaultDecline"] == true && a.get("answer").is_none()
            });
        } else {
            identity::decline(&mut b);
        }
        let untouched = |b: &Board| {
            assert!(has(&b.game.corp.discard, lag));
            assert_eq!(site(b, a), "hq");
            assert_eq!(site(b, c), "rd");
        };
        assert!(has(&b.game.corp.scored, target));
        assert_eq!(piece(&b, target).agenda, 0);
        assert!(has(&b.game.corp.deck, pad));
        untouched(&b);
        if matches!(
            print,
            "new_angeles_sol_your_news"
                | "poetri_luxury_brands_all_the_rage"
                | "tao_salonga_telepresence_magician"
        ) {
            let hq = hand(&mut b, "pad_campaign");
            let stolen = top(&mut b, "hostile_takeover");
            active(&mut b, Runner);
            run::begin(&mut b.game, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
            settle(&mut b);
            steal(&mut b);
            identity::decline(&mut b);
            assert!(has(&b.game.runner.scored, stolen));
            assert!(has(&b.game.corp.hand, hq));
            untouched(&b);
        }
    }
}

// IdentityOptional:189
#[test]
fn declining_a_turn_start_keeps_the_grip_ice_and_top_cards_intact() {
    for print in [
        "blue_sun_powering_the_future",
        "tennin_institute_the_secrets_within",
        "au_co_the_gold_standard_in_clones",
        "apex_invasive_predator",
    ] {
        let mut b = fixture(id(print).unwrap().card().side);
        let me = set_identity(&mut b, print);
        let wall = live(&mut b, "ice_wall", "hq");
        let before = b.game.corp.credits;
        let decks = |b: &Board| {
            (
                b.game.runner.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
                b.game
                    .corp
                    .deck
                    .iter()
                    .take(3)
                    .map(|p| p.uid)
                    .collect::<Vec<_>>(),
            )
        };
        let cards = decks(&b);
        let counters = if print.starts_with("au_co") { 2 } else { 0 };
        edit(&mut b, me).power = counters;
        trigger(&mut b, me, Event::TurnStarted);
        identity::decline(&mut b);
        assert_eq!(decks(&b), cards);
        assert!(installed(&b, wall) && piece(&b, wall).rezzed);
        assert_eq!(piece(&b, wall).advancement, 0);
        assert_eq!(b.game.corp.credits, before);
        assert_eq!(piece(&b, me).power, counters);
    }
}

// IdentityOptional:208
#[test]
fn bangun_facedown_agenda_deals_no_meat_damage_on_access() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "bangun_when_disaster_strikes");
    let target = install(&mut b, "project_atlas", "new");
    identity::decline(&mut b);
    assert!(!piece(&b, target).faceup);
    let grip = b.game.runner.hand.len();
    active(&mut b, Runner);
    b.run("remote1");
    steal(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.hand.len(), grip);
    assert!(has(&b.game.runner.scored, target));
}

// IdentityOptional:220
#[test]
fn four_nineteen_exposes_the_exact_install_when_corp_declines_to_pay() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "419_amoral_scammer");
    let credits = b.game.corp.credits;
    let wall = install(&mut b, "ice_wall", "hq");
    boolean(&mut b, true);
    boolean(&mut b, false);
    assert_eq!(b.game.corp.credits, credits);
    assert!(b.game.activity().events.iter().any(|e|matches!(&e.fact,crate::Occurrence::Reveal{ids,..} if ids.contains(&id("ice_wall").unwrap()))));
    assert!(installed(&b, wall));
    assert!(!piece(&b, wall).rezzed);
}

// IdentityOptional:232
#[test]
fn ctm_cannot_trace_a_later_trash_after_skipping_the_first() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "nbn_controlling_the_message");
    let first = install(&mut b, "pad_campaign", "new");
    let second = install(&mut b, "pad_campaign", "new");
    trash(&mut b, first);
    identity::decline(&mut b);
    trash(&mut b, second);
    assert_eq!(b.game.phase, Phase::Action);
    assert!(has(&b.game.corp.discard, first) && has(&b.game.corp.discard, second));
    assert_eq!(b.game.runner.tags, 0);
}

// IdentityOptional:245
#[test]
fn nuvem_and_zwicky_can_leave_the_top_copy_after_hedge_fund_income() {
    for print in [
        "nuvem_sa_law_of_the_land",
        "the_zwicky_group_invisible_hands",
    ] {
        let mut b = fixture(Corp);
        set_identity(&mut b, print);
        let n = b.game.corp.hand.len();
        let next = b.game.corp.deck[0].uid;
        let op = hand(&mut b, "hedge_fund");
        choose(&mut b, op);
        identity::decline(&mut b);
        assert_eq!(b.game.corp.deck[0].uid, next);
        assert_eq!(b.game.corp.hand.len(), n);
        assert_eq!(b.game.corp.credits, 9);
    }
}

// IdentityOptional:257
#[test]
fn epiphany_pays_a_click_and_counter_even_when_the_top_card_stays() {
    let mut b = fixture(Corp);
    let me = set_identity(&mut b, "epiphany_analytica_nations_undivided");
    let card = top(&mut b, "pad_campaign");
    edit(&mut b, me).power = 1;
    activate(&mut b, me);
    let mut b = b.reopen();
    let copy = b.game.uid(card);
    assert!(
        b.offers()
            .iter()
            .any(|o| o["card"] == copy && o["installCost"] == 0)
    );
    identity::decline(&mut b);
    assert_eq!(b.game.corp.clicks, 2);
    assert_eq!(piece(&b, me).power, 0);
    assert!(has(&b.game.corp.deck, card));
}

// IdentityOptional:269
#[test]
fn foundry_decline_keeps_the_next_wall_and_its_handle_in_place() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "the_foundry_refining_the_process");
    let wall = install(&mut b, "ice_wall", "hq");
    let other = top(&mut b, "ice_wall");
    let handle = b.game.uid(other);
    b.game.rez(wall, 1).unwrap();
    settle(&mut b);
    // Starting the search commits a shuffle even if no card is taken.
    let mut searched = b.reopen();
    boolean(&mut searched, true);
    assert!(searched.offers().iter().any(|o| {
        o["mode"] == "decline" && o["defaultDecline"] == false && o.get("answer").is_none()
    }));
    identity::decline(&mut searched);
    assert!(has(&searched.game.corp.deck, other));
    assert_ne!(searched.game.uid(other), handle);
    identity::decline(&mut b);
    assert!(piece(&b, wall).rezzed);
    assert_eq!(b.game.corp.deck[0].uid, other);
    assert_eq!(b.game.uid(other), handle);
}

// IdentityOptional:281
#[test]
fn architects_cannot_defer_a_declined_first_bioroid_discount() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "haas_bioroid_architects_of_tomorrow");
    let ice = live(&mut b, "eli_1_0", "hq");
    let target = install(&mut b, "eli_1_0", "rd");
    active(&mut b, Runner);
    for first in [true, false] {
        b.game
            .first_identity_trigger(Event::FirstMatchingIcePassed, Some(ice))
            .unwrap();
        settle(&mut b);
        assert_eq!(offered(&b, target), first);
        if first {
            identity::decline(&mut b);
        }
        assert!(!piece(&b, target).rezzed);
    }
}

// IdentityOptional:292
#[test]
fn the_corp_may_leave_turn_end_advancements_and_credits_untouched() {
    for print in [
        "sso_industries_fueling_innovation",
        "pt_untaian_lifes_building_blocks",
    ] {
        let mut b = fixture(Corp);
        set_identity(&mut b, print);
        install(&mut b, "oaktown_renovation", "new");
        let wall = install(&mut b, "ice_wall", "hq");
        b.game.corp.hand.truncate(3);
        let before = b.game.corp.credits;
        // Use the turn boundary itself so each identity is offered its
        // own instruction after the Corp finishes discarding.
        b.game.discard_step().unwrap();
        b.present();
        through(&mut b, |b| b.game.actions().contains(&Action::Select(wall)));
        identity::decline(&mut b);
        assert_eq!(b.game.corp.credits, before);
        assert_eq!(piece(&b, wall).advancement, 0);
    }
}

// IdentityOptional:305
#[test]
fn next_can_protect_a_new_remote_and_stop_after_one_install() {
    let mut b = fixture(Corp);
    let me = set_identity(&mut b, "next_design_guarding_the_net");
    b.game.corp.deck.append(&mut b.game.corp.hand);
    let extra = hand(&mut b, "ice_wall");
    let first = hand(&mut b, "ice_wall");
    trigger(&mut b, me, Event::Setup);
    choose(&mut b, first);
    destination(&mut b, "new");
    identity::decline(&mut b);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert!(has(&b.game.corp.hand, extra));
    assert!(site(&b, first).starts_with("remote"));
}

// IdentityOptional:317
#[test]
fn chronos_cannot_select_a_second_net_damage_after_declining_the_first() {
    let mut b = fixture(Corp);
    set_identity(&mut b, "chronos_protocol_selective_mind_mapping");
    let grip = b.game.runner.hand.len();
    for first in [true, false] {
        b.game.damage(1, Damage::Net).unwrap();
        settle(&mut b);
        if first {
            identity::decline(&mut b);
        }
        assert_eq!(b.game.phase, Phase::Action);
    }
    assert_eq!(b.game.runner.hand.len(), grip - 2);
}

// IdentityOptional:326
#[test]
fn skorpios_can_pass_on_two_and_remove_the_later_trashed_card() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let batch: Vec<_> = b.game.runner.hand.drain(..2).collect();
    let first = batch[0].uid;
    let second = batch[1].uid;
    let third = b.game.runner.hand[0].uid;
    b.game.trash_grip_batch(batch).unwrap();
    settle(&mut b);
    identity::decline(&mut b);
    let batch = vec![b.game.runner.hand.remove(0)];
    b.game.trash_grip_batch(batch).unwrap();
    settle(&mut b);
    identity::exact(&mut b, Action::Select(third));
    assert!(has(&b.game.runner.discard, first) && has(&b.game.runner.discard, second));
    assert!(has(&b.game.runner.removed, third));
}

// IdentityOptional:337
#[test]
fn seidr_can_leave_archives_and_the_top_of_rd_after_losing_a_click() {
    let mut b = fixture(Runner);
    set_identity(&mut b, "seidr_laboratories_destiny_defined");
    let recover = identity::discard(&mut b, "ice_wall");
    let next = b.game.corp.deck[0].uid;
    run::begin(&mut b.game, "rd", 0, None, trace7_cards::Run::ANY).unwrap();
    b.game.runner.clicks = 2;
    b.game.lose_clicks(Runner, 1).unwrap();
    settle(&mut b);
    identity::decline(&mut b);
    assert_eq!(b.game.runner.clicks, 1);
    assert_eq!(b.game.corp.deck[0].uid, next);
    assert!(has(&b.game.corp.discard, recover));
}
