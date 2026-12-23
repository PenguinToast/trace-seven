use super::*;
use trace7_cards::behavior::Damage;

#[test]
fn declining_each_start_effect_preserves_piles_counters_and_hidden_knowledge() {
    for print in [
        "api_s_keeper_isobel",
        "balanced_coverage",
        "c_i_fund",
        "charlotte_cacador",
        "clearinghouse",
        "clone_suffrage_movement",
        "cohort_guidance_program",
        "constellation_protocol",
        "corporate_town",
        "csr_campaign",
        "early_premiere",
        "executive_boot_camp",
        "federal_fundraising",
        "gaslight",
        "hearts_and_minds",
        "idiosyncresis",
        "kala_ghoda_real_tv",
        "kuwinda_k4h1u3",
        "luana_campos",
        "museum_of_history",
        "plutus",
        "rashida_jaheem",
        "reaper_function",
        "sensie_actors_union",
        "siu",
        "svyatogor_excavator",
        "tech_startup",
        "wall_to_wall",
        "warm_reception",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let ice = live(&mut b, "ice_wall", "rd");
        edit(&mut b, ice).advancement = 1;
        install(&mut b, "ice_wall", "hq");
        install(&mut b, "project_junebug", "new");
        install(&mut b, "daily_casts", "");
        archived(&mut b, "hedge_fund");
        b.game.bad_pub = 1;
        b.game.corp.credits = 20;
        if matches!(
            print,
            "charlotte_cacador" | "clearinghouse" | "idiosyncresis"
        ) {
            edit(&mut b, root).advancement = 2;
        }
        let snapshot = |b: &Board| {
            let g = &b.game;
            let c = &g.corp;
            let r = &g.runner;
            (
                (c.credits, r.credits, g.bad_pub, r.tags, r.core),
                ids(&c.hand),
                ids(&c.deck),
                c.discard
                    .iter()
                    .map(|p| (p.uid, p.faceup))
                    .collect::<Vec<_>>(),
                ids(&r.hand),
                ids(&r.deck),
                ids(&g.rig),
                g.installed()
                    .map(|p| {
                        (
                            p.uid,
                            p.rezzed,
                            p.advancement,
                            p.power,
                            p.credits,
                            p.agenda,
                            p.publicity,
                            p.virus,
                        )
                    })
                    .collect::<Vec<_>>(),
            )
        };
        let before = snapshot(&b);
        turn_start(&mut b, Corp);
        if print == "c_i_fund" && !b.game.corp_instructions().is_empty() {
            b.choose(|a| a["trigger"] == "fundDeposit");
        }
        let count = if matches!(
            print,
            "federal_fundraising" | "hearts_and_minds" | "warm_reception"
        ) {
            2
        } else {
            1
        };
        for _ in 0..count {
            question(&mut b, root);
            assert_eq!(b.game.side, Corp, "{print}");
            assert!(b.game.actions().len() >= 2, "{print}");
            b.choose(|a| {
                a["answer"] == false
                    || a["mode"] == "decline"
                    || a["mode"] == "done"
                    || a["defaultDecline"] == true
                    || a["mode"] == 0
                    || a["amountOffer"]["value"] == 0
            });
            if matches!(print, "kala_ghoda_real_tv" | "balanced_coverage") {
                assert!(
                    !b.game
                        .activity()
                        .events
                        .iter()
                        .any(|e| matches!(e.fact, Occurrence::Look { .. }))
                );
            }
        }
        finish(&mut b);
        assert_eq!(snapshot(&b), before, "{print}");
    }
}

#[test]
fn portal_still_draws_the_sixth_card_when_its_income_is_declined() {
    let mut b = table();
    let root = live(&mut b, "personalized_portal", "new");
    let first = b.game.runner.deck[0].uid;
    turn_start(&mut b, Corp);
    decline(&mut b, root);
    assert_eq!(b.game.corp.credits, 5);
    assert!(has(&b.game.runner.hand, first));
    assert_eq!(b.game.runner.hand.len(), 6);
}

#[test]
fn declining_access_effects_preserves_the_trash_offer_and_all_eligible_targets() {
    for print in [
        "aggressive_secretary",
        "behold",
        "byte",
        "cerebral_overwriter",
        "edge_of_world",
        "ghost_branch",
        "neurostasis",
        "plan_b",
        "project_junebug",
        "shattered_remains",
        "snare",
        "space_camp",
        "toshiyuki_sakai",
    ] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let server = site(&b, root);
        let wall = install(&mut b, "ice_wall", &server);
        let program = install(&mut b, "mimic", "");
        let hardware = install(&mut b, "astrolabe", "");
        let agenda = hand(&mut b, "hostile_takeover");
        if !matches!(
            print,
            "behold" | "byte" | "edge_of_world" | "snare" | "space_camp"
        ) {
            edit(&mut b, root).advancement = 2;
        }
        let price = piece(&b, root).id.card().trash.unwrap();
        let grip = ids(&b.game.runner.hand);
        let hq = ids(&b.game.corp.hand);
        attack(&mut b, root);
        decline(&mut b, root);
        assert_eq!(b.game.side, Runner, "{print}");
        during(&mut b, |a| a["access"] == "trash");
        finish(&mut b);
        let c = &b.game.corp;
        let r = &b.game.runner;
        assert!(has(&c.discard, root), "{print}");
        assert_eq!(
            (c.credits, r.credits, r.tags, r.core),
            (5, 5 - price, 0, 0),
            "{print}"
        );
        assert_eq!(ids(&r.hand), grip);
        assert_eq!(ids(&c.hand), hq);
        assert!(has(&c.hand, agenda));
        assert_eq!(piece(&b, wall).advancement, 0);
        assert!(has(&b.game.rig, program) && has(&b.game.rig, hardware));
    }
}

#[test]
fn declining_the_trash_reaction_preserves_hq_and_rd() {
    for print in [
        "calvin_b4l3y",
        "marilyn_campaign",
        "nanoetching_matrix",
        "vaporframe_fabricator",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let card = hand(&mut b, "ice_wall");
        let hq = ids(&b.game.corp.hand);
        let rd = ids(&b.game.corp.deck);
        attack(&mut b, root);
        during(&mut b, |a| a["access"] == "trash");
        decline(&mut b, root);
        finish(&mut b);
        let c = &b.game.corp;
        assert!(has(&c.discard, root) && has(&c.hand, card), "{print}");
        assert_eq!((c.credits, ids(&c.hand), ids(&c.deck)), (5, hq, rd));
    }
}

#[test]
fn declining_the_agenda_reaction_keeps_both_points_and_every_target() {
    for print in [
        "amani_senai",
        "team_sponsorship",
        "the_powers_that_be",
        "vera_ivanovna_shuyskaya",
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let agenda = atlas(&mut b);
        let spare = archived(&mut b, "ice_wall");
        let program = install(&mut b, "mimic", "");
        let grip = ids(&b.game.runner.hand);
        let hq = ids(&b.game.corp.hand);
        score(&mut b, agenda);
        decline(&mut b, root);
        finish(&mut b);
        assert_eq!(b.game.corp.points, 2, "{print}");
        assert_eq!(ids(&b.game.runner.hand), grip);
        assert!(installed(&b, program));
        assert_eq!(ids(&b.game.corp.hand), hq);
        assert!(has(&b.game.corp.discard, spare));
    }
}

#[test]
fn anson_may_retain_all_three_advancements_when_rezzing_ice() {
    let mut b = table();
    let root = live(&mut b, "anson_rose", "new");
    edit(&mut b, root).advancement = 3;
    let wall = install(&mut b, "ice_wall", "rd");
    act(&mut b, Corp);
    b.game.rez(wall, 1).unwrap();
    b.game.settle().unwrap();
    amount(&mut b, root, 0);
    assert_eq!(
        (piece(&b, root).advancement, piece(&b, wall).advancement),
        (3, 0)
    );
    assert!(piece(&b, wall).rezzed);
}

#[test]
fn city_surveillance_can_charge_the_last_credit_or_give_a_tag() {
    for avoid in [true, false] {
        let mut b = table();
        let root = live(&mut b, "city_surveillance", "new");
        b.game.runner.credits = 1;
        turn_start(&mut b, Runner);
        answer(&mut b, root, !avoid);
        assert_eq!(
            (b.game.runner.tags, b.game.runner.credits),
            (u16::from(!avoid), i16::from(!avoid))
        );
    }
}

#[test]
fn humanoid_resources_can_decline_installation_and_operation_after_drawing() {
    let mut b = table();
    let root = live(&mut b, "humanoid_resources", "new");
    let mut keep = ids(&b.game.corp.deck[..3]);
    keep.extend([hand(&mut b, "hedge_fund"), hand(&mut b, "pad_campaign")]);
    act(&mut b, Corp);
    activate(&mut b, root);
    for _ in 0..2 {
        decline(&mut b, root);
    }
    finish(&mut b);
    let c = &b.game.corp;
    assert!(has(&c.discard, root));
    assert_eq!((c.clicks, c.credits), (0, 9));
    assert!(keep.iter().all(|&uid| has(&c.hand, uid)));
}

#[test]
fn janaina_returns_to_hq_and_collects_without_an_install() {
    let mut b = table();
    let root = live(&mut b, "janaina_jk_dumont_kindelan", "new");
    turn_start(&mut b, Corp);
    activate(&mut b, root);
    decline(&mut b, root);
    assert!(has(&b.game.corp.hand, root));
    assert_eq!((b.game.corp.clicks, b.game.corp.credits), (2, 8));
    assert!(b.game.installed().next().is_none());
}

#[test]
fn declining_damage_reactions_applies_both_damage_and_no_counters() {
    for (print, kind) in [
        ("prana_condenser", Damage::Net),
        ("reconstruction_contract", Damage::Meat),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        act(&mut b, Corp);
        b.game.damage(2, kind).unwrap();
        b.game.settle().unwrap();
        decline(&mut b, root);
        assert_eq!((b.game.runner.hand.len(), b.game.corp.credits), (3, 5));
        assert_eq!((piece(&b, root).power, piece(&b, root).advancement), (0, 0));
    }
}

#[test]
fn phat_leaves_two_power_and_still_deals_one_damage_on_scoring() {
    let mut b = table();
    let root = live(&mut b, "phat_gioan_baotixita", "new");
    edit(&mut b, root).power = 2;
    let agenda = atlas(&mut b);
    score(&mut b, agenda);
    amount(&mut b, root, 0);
    finish(&mut b);
    assert_eq!((b.game.runner.hand.len(), piece(&b, root).power), (4, 2));
    top(&mut b, "offworld_office");
    act(&mut b, Runner);
    b.run("rd");
    during(&mut b, |a| a["access"] == "steal");
    finish(&mut b);
    assert_eq!((b.game.runner.hand.len(), piece(&b, root).power), (4, 2));
}

fn draw(b: &mut Board, print: &str) -> Uid {
    let first = top(b, print);
    b.game.begin_recording();
    b.game.draw(Corp, 1).unwrap();
    b.game.settle().unwrap();
    first
}

#[test]
fn political_dealings_keeps_a_declined_agenda_private() {
    let mut b = table();
    start(&mut b);
    let root = live(&mut b, "political_dealings", "new");
    finish(&mut b);
    let card = draw(&mut b, "hostile_takeover");
    let leaked = |b: &Board| {
        b.game.activity().events.iter().any(
            |e| matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.contains(&piece(b,card).id)),
        )
    };
    assert!(!leaked(&b));
    decline(&mut b, root);
    assert!(has(&b.game.corp.hand, card));
    assert!(!piece(&b, card).runner_seen && !leaked(&b));
}

#[test]
fn raman_can_save_the_click_and_swap_for_the_second_draw() {
    let mut b = table();
    start(&mut b);
    let root = live(&mut b, "raman_rai", "new");
    finish(&mut b);
    let archived = archived(&mut b, "product_recall");
    let first = draw(&mut b, "hedge_fund");
    decline(&mut b, root);
    assert!(has(&b.game.corp.discard, archived) && has(&b.game.corp.hand, first));
    assert_eq!(b.game.corp.clicks, 3);
    let second = draw(&mut b, "hedge_fund");
    select(&mut b, root, archived);
    assert!(has(&b.game.corp.hand, archived) && has(&b.game.corp.discard, second));
    assert_eq!(b.game.corp.clicks, 2);
}

#[test]
fn declining_technoco_income_still_charges_the_full_install_tax() {
    let mut b = table();
    let program = hand(&mut b, "corroder");
    let root = live(&mut b, "technoco", "new");
    let cost = piece(&b, program).id.card().cost.unwrap();
    runner(&mut b);
    identity::choose(&mut b, program);
    decline(&mut b, root);
    assert_eq!(
        (b.game.corp.credits, b.game.runner.credits),
        (5, 5 - cost - 1)
    );
    assert!(installed(&b, program));
}

#[test]
fn net_analytics_can_decline_the_draw_on_tag_removal() {
    let mut b = table();
    let root = live(&mut b, "net_analytics", "new");
    let first = b.game.corp.deck[0].uid;
    b.game.runner.tags = 1;
    runner(&mut b);
    choose_action(&mut b, Action::RemoveTag);
    decline(&mut b, root);
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.corp.deck, first));
}

#[test]
fn declining_roughnecks_bad_publicity_removal_still_pays_in_full() {
    let mut b = table();
    let root = live(&mut b, "roughneck_repair_squad", "new");
    b.game.bad_pub = 1;
    act(&mut b, Corp);
    activate(&mut b, root);
    decline(&mut b, root);
    assert_eq!(
        (b.game.corp.credits, b.game.corp.clicks, b.game.bad_pub),
        (11, 0, 1)
    );
}

#[test]
fn declining_nasx_keeps_the_full_proceeds_of_hedge_fund() {
    let mut b = table();
    let root = live(&mut b, "nasx", "new");
    let operation = hand(&mut b, "hedge_fund");
    act(&mut b, Corp);
    identity::choose(&mut b, operation);
    amount(&mut b, root, 0);
    assert_eq!((b.game.corp.credits, piece(&b, root).power), (9, 0));
}

#[test]
fn declining_zaibatsu_keeps_its_rez_state_and_allows_the_expose() {
    for ready in [true, false] {
        let mut b = table();
        let root = if ready {
            live(&mut b, "zaibatsu_loyalty", "new")
        } else {
            install(&mut b, "zaibatsu_loyalty", "new")
        };
        let trap = install(&mut b, "project_junebug", "new");
        let before = b.game.corp.credits;
        expose(&mut b, trap);
        choose_action(&mut b, Action::Answer(false));
        assert!(installed(&b, root));
        assert_eq!(piece(&b, root).rezzed, ready);
        assert_eq!(b.game.corp.credits, before);
        assert!(piece(&b, trap).runner_seen);
    }
}
