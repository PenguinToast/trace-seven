//! Reaction ownership, hidden-information boundaries and timing.
use super::*;
use crate::Occurrence;

// The server renders the access from this journal entry after the window
// closes. Inspect the actual copy even if a reaction has already moved it.
fn recorded_rd_access(b: &mut Board, uid: Uid) -> bool {
    if b.game.active != Runner {
        runner(b);
    }
    b.run("rd");
    through(b, |b| {
        b.game
            .activity()
            .events
            .iter()
            .any(|entry| matches!(entry.fact, Occurrence::Accessed { .. }))
    });
    b.game
        .activity()
        .events
        .iter()
        .find_map(|entry| match &entry.fact {
            Occurrence::Accessed {
                card, from, public, ..
            } => {
                assert_eq!(from, "rd");
                assert_eq!(card.uid, uid);
                assert_eq!(card.print, piece(b, uid).id);
                Some(*public)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn the_access_event_names_the_copy_to_the_runner_and_discloses_only_revealed_rd_cards() {
    for print in [
        "breached_dome",
        "honeyfarm",
        "news_team",
        "shock",
        "snare",
        "space_camp",
        "esca",
        "byte",
        "behold",
        "nightmare_archive",
        "pad_campaign",
    ] {
        let mut b = table();
        let card = top(&mut b, print);
        assert_eq!(
            recorded_rd_access(&mut b, card),
            print != "pad_campaign",
            "{print}"
        );
    }
}

#[test]
fn franchise_city_reveals_the_rd_agenda_before_both_sides_score() {
    let mut b = table();
    let root = live(&mut b, "franchise_city", "new");
    let agenda = top(&mut b, "project_atlas");
    assert!(recorded_rd_access(&mut b, agenda));
    assert!(has(&b.game.corp.scored, root));
    during(&mut b, |a| a["access"] == "steal");
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!((b.game.corp.points, b.game.runner.points), (1, 2));
}

#[test]
fn immediate_steal_records_the_rd_access_before_skipping_its_triggers() {
    for public in [false, true] {
        let mut b = table();
        if public {
            live(&mut b, "franchise_city", "new");
        }
        install(&mut b, "whistleblower", "");
        let agenda = top(&mut b, "offworld_office");
        runner(&mut b);
        b.run("rd");
        through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
        choose_action(&mut b, Action::Answer(true));
        let before = b.game.disclosure();
        choose_action(&mut b, Action::Name(crate::id("offworld_office").unwrap()));
        through(&mut b, |b| has(&b.game.runner.scored, agenda));

        assert!(!b.game.reversible_since(before));
        assert!(b.game.corp.scored.is_empty());
        let mut events = b
            .game
            .activity()
            .events
            .iter()
            .map(|e| &e.fact)
            .filter(|e| matches!(e, Occurrence::Accessed { .. } | Occurrence::Scored { .. }));
        assert!(matches!(events.next(),
            Some(Occurrence::Accessed { card, from, public: shared, .. })
                if card.uid == agenda && from == "rd" && *shared == public));
        assert!(matches!(events.next(),
            Some(Occurrence::Scored { card, side: Runner, .. }) if card.uid == agenda));
        assert!(events.next().is_none());
    }
}

#[test]
fn only_live_franchise_cities_order_and_disclose_an_agenda_access() {
    let mut b = table();
    let first = live(&mut b, "franchise_city", "new");
    let second = live(&mut b, "franchise_city", "new");
    let agenda = top(&mut b, "project_atlas");
    assert!(recorded_rd_access(&mut b, agenda));
    assert_eq!(b.game.side, Corp);
    assert_eq!(b.game.trigger_order(), [first, second]);
    assert!(b.offers().iter().all(|a| a["trigger"] == "access"));
    choose_action(&mut b, Action::Select(second));
    assert_eq!(
        b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [second, first]
    );
    assert_eq!(b.game.corp.points, 2);
    during(&mut b, |a| a["access"] == "steal");
    finish(&mut b);

    // Adding these assets to the score area turns off both their access
    // reactions and their continuous disclosure of agendas in R&D.
    let mut b = b.reopen();
    let next = top(&mut b, "project_atlas");
    assert!(!recorded_rd_access(&mut b, next));
    assert!(b.game.trigger_order().is_empty());
    assert_eq!(b.game.side, Runner);
    assert_eq!(b.game.corp.points, 2);
    assert_eq!(
        b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [second, first]
    );
    during(&mut b, |a| a["access"] == "steal");
    assert!(has(&b.game.runner.scored, next));
}

#[test]
fn amani_returns_the_program_only_for_a_winning_trace_on_theft() {
    for bid in [2, 3] {
        let mut b = table();
        let program = install(&mut b, "mimic", "");
        let root = live(&mut b, "amani_senai", "new");
        top(&mut b, "project_atlas");
        runner(&mut b);
        b.run("rd");
        during(&mut b, |a| a["access"] == "steal");
        answer(&mut b, root, true);
        bids(&mut b, 0, bid);
        finish(&mut b);
        assert_eq!(b.game.runner.points, 2);
        assert_eq!(has(&b.game.runner.hand, program), bid == 2);
        assert_eq!(installed(&b, program), bid == 3);
    }
}

#[test]
fn chief_slee_spends_five_of_six_power_and_a_click() {
    let mut b = table();
    let root = live(&mut b, "chief_slee", "new");
    edit(&mut b, root).power = 6;
    start(&mut b);
    activate(&mut b, root);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!((b.game.corp.clicks, piece(&b, root).power), (2, 1));
    assert!(!offered(&b, root));
}

#[test]
fn forfeiting_one_of_two_agendas_still_charges_the_full_rez_price() {
    for print in ["corporate_town", "ibrahim_salem"] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let cost = piece(&b, root).id.card().cost.unwrap();
        b.game.corp.credits = 15;
        start(&mut b);
        assert!(!offered(&b, root));
        let [keep, pay] = ["project_atlas", "hostile_takeover"].map(|print| {
            let mut p = identity::copy(&mut b, print);
            let uid = p.uid;
            p.faceup = true;
            b.game.enter_score_area(p, Corp, false).unwrap();
            uid
        });
        rez(&mut b, root);
        select(&mut b, root, pay);
        finish(&mut b);
        assert!(piece(&b, root).rezzed);
        let c = &b.game.corp;
        assert!(has(&c.scored, keep) && !has(&c.scored, pay));
        assert_eq!((c.points, c.credits), (2, 15 - cost));
    }
}

#[test]
fn kala_ghoda_shows_the_stack_to_the_corp_before_a_separate_mill() {
    let mut b = table();
    let root = live(&mut b, "kala_ghoda_real_tv", "new");
    let first = b.game.runner.deck[0].uid;
    turn_start(&mut b, Corp);
    answer(&mut b, root, true);
    private_top(&b, Runner, first);
    assert_eq!(b.game.runner.deck[0].uid, first);
    activate(&mut b, root);
    assert!(has(&b.game.runner.discard, first));
}

#[test]
fn liberty_adds_an_exact_value_without_hostile_takeovers_score_trigger() {
    let mut b = table();
    let root = live(&mut b, "lady_liberty", "new");
    let small = hand(&mut b, "hostile_takeover");
    let big = hand(&mut b, "offworld_office");
    turn_start(&mut b, Corp);
    assert_eq!(piece(&b, root).power, 1);
    activate(&mut b, root);
    assert!(!offered(&b, big));
    select(&mut b, root, small);
    assert!(has(&b.game.corp.scored, small));
    assert!(has(&b.game.corp.hand, big));
    assert_eq!(
        (b.game.corp.points, b.game.bad_pub, b.game.corp.clicks),
        (1, 0, 0)
    );
}

#[test]
fn assembly_lines_earns_three_on_rez_and_lily_draws_the_top_three() {
    let mut b = table();
    let lily = install(&mut b, "lily_lockwell", "new");
    let lines = install(&mut b, "advanced_assembly_lines", "new");
    act(&mut b, Corp);
    let top: Vec<_> = b.game.corp.deck[..3].iter().map(|p| p.uid).collect();
    let cost = piece(&b, lines).id.card().cost.unwrap();
    rez(&mut b, lines);
    assert_eq!(b.game.corp.credits, 5 - cost + 3);
    b.game.rez(lily, 0).unwrap();
    b.game.settle().unwrap();
    assert!(top.iter().all(|&uid| has(&b.game.corp.hand, uid)));
}

#[test]
fn start_income_is_paid_only_on_the_corps_turn() {
    for (print, n) in [
        ("mental_health_clinic", 1),
        ("nasx", 1),
        ("server_diagnostics", 2),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        turn_start(&mut b, Corp);
        if print == "nasx" && b.game.prompt.is_some() {
            let offer = b.offers();
            if offer
                .iter()
                .any(|a| a["mode"] == 1 || a["amountOffer"]["value"] == 1)
            {
                amount(&mut b, root, 1);
            } else {
                decline(&mut b, root);
            }
        }
        finish(&mut b);
        assert_eq!(b.game.corp.credits, 5 + n, "{print}");
        assert_eq!(piece(&b, root).power, 0);
        turn_start(&mut b, Runner);
        assert_eq!(b.game.corp.credits, 5 + n, "{print}");
    }
}

#[test]
fn agroplex_draws_for_both_players_only_on_the_corps_turn() {
    let mut b = table();
    live(&mut b, "palana_agroplex", "new");
    let corp = b.game.corp.deck[0].uid;
    let runner = b.game.runner.deck[0].uid;
    turn_start(&mut b, Runner);
    assert!(has(&b.game.corp.deck, corp) && has(&b.game.runner.deck, runner));
    turn_start(&mut b, Corp);
    assert!(has(&b.game.corp.hand, corp) && has(&b.game.runner.hand, runner));
}

#[test]
fn net_analytics_can_pay_out_for_a_tag_avoided_by_forger() {
    let mut b = table();
    let forger = install(&mut b, "forger", "");
    let root = live(&mut b, "net_analytics", "new");
    let card = b.game.corp.deck[0].uid;
    act(&mut b, Runner);
    b.game.tag(1).unwrap();
    b.game.settle().unwrap();
    identity::boolean(&mut b, true);
    answer(&mut b, root, true);
    assert!(has(&b.game.runner.discard, forger));
    assert_eq!(b.game.runner.tags, 0);
    assert!(has(&b.game.corp.hand, card));
}

#[test]
fn net_police_funds_a_link_based_bid_after_sea_source_empties_the_pool() {
    let mut b = table();
    install(&mut b, "access_to_globalsec", "");
    let police = live(&mut b, "net_police", "new");
    let op = hand(&mut b, "sea_source");
    b.game.this_turn.successful.push("rd".into());
    b.game.corp.credits = 2;
    b.game.runner.credits = 2;
    start(&mut b);
    identity::choose(&mut b, op);
    bids(&mut b, 1, 2);
    finish(&mut b);
    assert_eq!(
        (
            piece(&b, police).credits,
            b.game.corp.credits,
            b.game.runner.tags
        ),
        (0, 0, 1)
    );
}

#[test]
fn the_third_countdown_scores_public_support_or_detonates_urban_renewal() {
    for print in ["urban_renewal", "public_support"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        for n in (1..=3).rev() {
            assert!(installed(&b, root));
            assert_eq!(piece(&b, root).power, n);
            turn_start(&mut b, Corp);
        }
        let scored = print == "public_support";
        let c = &b.game.corp;
        assert!(has(if scored { &c.scored } else { &c.discard }, root));
        assert_eq!(
            (c.points, b.game.runner.hand.len()),
            if scored { (1, 5) } else { (0, 1) }
        );
    }
}

#[test]
fn only_the_installed_copy_counts_down_after_public_support_scores() {
    for (print, another) in [("public_support", false), ("reboot_public_support", true)] {
        let mut b = table();
        let first = live(&mut b, print, "new");
        for _ in 0..3 {
            turn_start(&mut b, Corp);
        }
        assert!(has(&b.game.corp.scored, first));
        let second = another.then(|| live(&mut b, print, "new"));
        let mut b = b.reopen();
        turn_start(&mut b, Corp);
        assert!(b.game.trigger_order().is_empty());
        assert_eq!((b.game.corp.points, b.game.corp.scored.len()), (1, 1));
        assert!(b.game.corp.forfeitable_agendas().any(|p| p.uid == first));
        assert!(
            !b.game
                .activity()
                .events
                .iter()
                .any(|entry| matches!(entry.fact, Occurrence::AddedToScore { .. }))
        );
        if let Some(second) = second {
            assert_eq!(piece(&b, second).power, 2);
        }
    }
}

#[test]
fn a_restored_score_area_pays_corporate_sales_team_without_reactivating_public_support() {
    let mut b = table();
    let support = live(&mut b, "public_support", "new");
    for _ in 0..3 {
        turn_start(&mut b, Corp);
    }
    let sales = identity::agenda(&mut b, "corporate_sales_team", "new");
    score(&mut b, sales);
    assert_eq!(piece(&b, sales).credits, 10);
    let credits = b.game.corp.credits;
    let mut b = b.reopen();
    turn_start(&mut b, Corp);
    assert!(b.game.trigger_order().is_empty());
    assert_eq!(piece(&b, sales).credits, 9);
    assert_eq!(b.game.corp.credits, credits + 1);
    assert_eq!(b.game.corp.points, 3);
    assert_eq!(
        b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [support, sales]
    );
}

#[test]
fn a_scored_echo_chamber_cannot_spend_another_turn_scoring_itself() {
    let mut b = table();
    let root = live(&mut b, "echo_chamber", "new");
    act(&mut b, Corp);
    activate(&mut b, root);
    turn_start(&mut b, Corp);
    assert!(has(&b.game.corp.scored, root));
    assert_eq!(b.game.corp.clicks, 3);
    assert!(abilities(&b.reopen(), root).is_empty());
}

#[test]
fn b_1001_can_spend_a_tag_only_for_another_server() {
    let mut b = table();
    let root = live(&mut b, "b_1001", "new");
    let server = site(&b, root);
    b.game.runner.tags = 2;
    runner(&mut b);
    explicit(&mut b, Action::Run("rd".into()));
    through(&mut b, |b| !abilities(b, root).is_empty());
    activate(&mut b, root);
    finish(&mut b);
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.this_turn.successful.is_empty());
    explicit(&mut b, Action::Run(server.clone()));
    pass_without_ability(&mut b, root);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.this_turn.successful.servers(), [server]);
}

#[test]
fn installing_liberty_trashes_crisium_and_leaves_red_herrings() {
    let mut b = table();
    let grid = install(&mut b, "crisium_grid", "new");
    let server = site(&b, grid);
    let other = install(&mut b, "red_herrings", &server);
    let liberty = install(&mut b, "lady_liberty", &server);
    assert!(installed(&b, liberty) && installed(&b, other));
    assert!(has(&b.game.corp.discard, grid));
}
