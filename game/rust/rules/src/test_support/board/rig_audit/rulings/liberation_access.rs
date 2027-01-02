use super::*;

#[test]
fn privileged_access_below_threat_offers_only_a_discounted_resource_or_pass() {
    for install in [false, true] {
        let mut b = fixture(Runner);
        b.game.corp.points = 2;
        let program = discard(&mut b, "cleaver");
        let resource = discard(&mut b, "daily_casts");
        launch(&mut b, "privileged_access");
        let accept = Action::Runner(Pick::Pick(resource));
        let decline = Action::Runner(Pick::Pass);
        until(&mut b, &[Branch(true)], |b| {
            b.game.actions().contains(&accept)
        });
        let actions = b.game.actions();
        assert!(actions.contains(&decline));
        assert_eq!(actions.len(), 2);
        let credits = b.game.runner.credits;
        exact(&mut b, if install { accept } else { decline });
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.credits, credits - i16::from(install));
        assert!(has(&b.game.runner.discard, program));
        assert_eq!(has(&b.game.runner.discard, resource), !install);
        assert_eq!(b.game.rig.iter().any(|p| p.uid == resource), install);
    }
}

// Liberation:287
#[test]
fn privileged_access_only_installs_after_its_own_tag_and_honors_the_chosen_order() {
    ruling!(privileged_access);
    for first in ["program", "resource", "ping"] {
        let mut b = fixture(Runner);
        scored(&mut b, "send_a_message", Runner);
        let program = discard(&mut b, "cleaver");
        let resource = discard(&mut b, "daily_casts");
        if first == "ping" {
            install(&mut b, "ping", "archives");
        }
        let mode = if first == "program" {
            "install-a-program"
        } else {
            "install-a-resource"
        };
        cast(
            &mut b,
            "privileged_access",
            &[
                Mode(mode),
                Kind("rez"),
                Card(program),
                Card(resource),
                Branch(true),
            ],
        );
        let expected = match first {
            "program" => vec![program, resource],
            "resource" => vec![resource, program],
            _ => vec![],
        };
        assert_eq!(
            b.game.rig.iter().map(|p| p.uid).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(b.game.runner.tags, 1);
    }
}

// Liberation:307
#[test]
fn crew_needs_an_encounter_friend_works_untagged_and_valentina_funds_removal() {
    ruling!(arruaceiras_crew);
    let mut b = fixture(Runner);
    let crew = put(&mut b, "arruaceiras_crew");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..}if *uid==crew))
    );
    let friend = put(&mut b, "friend_of_a_friend");
    ability(&mut b, friend);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, 25);
    b.game.runner.tags = 1;
    scored(&mut b, "send_a_message", Runner);
    let card = hand(&mut b, "valentina_ferreira_carvalho");
    begin_install(&mut b, card);
    exact(
        &mut b,
        Action::Runner(Pick::Mode(trace7_cards::modes::Key::RemoveTags)),
    );
    complete(&mut b, &[]);
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (0, 26));
}

// Liberation:319
#[test]
fn access_count_uses_tags_when_breach_starts_even_if_an_access_adds_a_tag() {
    ruling!(manuel_tag_timing);
    for (tags, rotary, expected) in [(0, false, 1), (0, true, 2), (1, true, 3)] {
        let mut b = fixture(Runner);
        put(&mut b, "manuel_lattes_de_moura");
        if rotary {
            put(&mut b, "rotary");
        }
        b.game.runner.tags = tags;
        deck(&mut b, "hedge_fund", 4);
        b.run("rd");
        let mut count = 0;
        for _ in 0..32 {
            if done(&b) {
                break;
            }
            if b.game
                .actions()
                .contains(&Action::Encounter(AccessChoice::Leave))
            {
                count += 1;
                b.game.tag(1).unwrap();
                settle(&mut b);
            }
            step(&mut b, &[Branch(true)]);
        }
        assert!(done(&b));
        assert_eq!(count, expected, "{tags} {rotary}");
    }
}

// Liberation:342
#[test]
fn manuel_demands_a_specific_corp_chosen_card_when_trashed_at_threat() {
    ruling!(manuel_hq_choice);
    let mut b = fixture(Corp);
    let resource = put(&mut b, "manuel_lattes_de_moura");
    scored(&mut b, "send_a_message", Runner);
    b.game.runner.tags = 1;
    let paid = hand(&mut b, "hedge_fund");
    let left = hand(&mut b, "palisade");
    exact(&mut b, Action::trash(resource));
    assert_eq!(b.game.side, Corp);
    complete(&mut b, &[Card(paid)]);
    assert!(has(&b.game.corp.discard, paid) && has(&b.game.corp.hand, left));
    assert!(has(&b.game.runner.discard, resource));
}

// Liberation:357
#[test]
fn meeting_of_minds_can_reveal_the_newly_found_connection() {
    ruling!(meeting_of_minds);
    let mut b = fixture(Runner);
    let talut = top(&mut b, "cybertrooper_talut");
    cast(&mut b, "meeting_of_minds", &[Card(talut), Branch(true)]);
    assert!(has(&b.game.runner.hand, talut));
    assert_eq!(b.game.runner.credits, 17);
}

// Liberation:364
#[test]
fn window_cannot_draw_from_a_run_only_bank_before_declaring_the_run() {
    ruling!(window_of_opportunity);
    let mut b = fixture(Runner);
    let bank = put(&mut b, "cezve");
    let program = hand(&mut b, "cleaver");
    b.game.runner.credits = 2;
    cast(
        &mut b,
        "window_of_opportunity",
        &[Card(program), Site("hq")],
    );
    assert_eq!(piece(&b, bank).credits, 2);
    assert!(has(&b.game.runner.hand, program) && !b.game.this_turn.successful.is_empty());
}

// Liberation:374
#[test]
fn amelia_counts_upgrades_as_well_as_the_rd_card() {
    ruling!(amelia_earhart);
    let mut b = fixture(Runner);
    let amelia = put(&mut b, "amelia_earhart");
    top(&mut b, "hedge_fund");
    live(&mut b, "vovo_ozetti", "rd");
    live(&mut b, "isaac_liberdade", "rd");
    complete(&mut b, &[]);
    b.run("rd");
    complete(&mut b, &[]);
    assert_eq!(piece(&b, amelia).power, 1);
}

// Liberation:383
#[test]
fn juli_ignores_paid_abilities_and_refunds_only_one_click_even_after_self_trash() {
    ruling!(juli_moreira_lee);
    let mut b = fixture(Runner);
    b.game.runner.clicks = 4;
    let juli = put(&mut b, "juli_moreira_lee");
    let lunch = put(&mut b, "no_free_lunch");
    let friend = put(&mut b, "friend_of_a_friend");
    let distributor = put(&mut b, "smartware_distributor");
    for (uid, power, clicks) in [(lunch, 4, 4), (friend, 3, 4), (distributor, 3, 3)] {
        ability(&mut b, uid);
        complete(&mut b, &[Branch(true)]);
        assert_eq!(
            (piece(&b, juli).power, b.game.runner.clicks),
            (power, clicks)
        );
    }
    assert!(has(&b.game.runner.discard, friend));
}

// Liberation:419
#[test]
fn spree_moves_only_an_installed_trojan_to_the_attacked_server() {
    ruling!(spree);
    let mut b = fixture(Runner);
    let first = live(&mut b, "palisade", "hq");
    let trojan = put(&mut b, "monkeywrench");
    let second = live(&mut b, "tithe", "rd");
    let fresh = hand(&mut b, "monkeywrench");
    assert_eq!(piece(&b, trojan).host, Some(first));
    let event = launch(&mut b, "spree");
    until(
        &mut b,
        &[Site("rd"), Use("spree"), Card(trojan), Card(second)],
        |b| piece(b, trojan).host == Some(second),
    );
    assert_eq!(piece(&b, event).power, 2);
    assert_eq!(piece(&b, trojan).host, Some(second));
    assert!(has(&b.game.runner.hand, fresh));
}

// Liberation:433
#[test]
fn arissanas_temporary_program_can_be_trashed_before_or_after_the_followup() {
    ruling!(trick_shot_arissana);
    for keep in [false, true] {
        let mut b = fixture(Runner);
        let runner = identity(&mut b, "arissana_rocha_nahu_street_artist");
        let program = hand(&mut b, "cleaver");
        let nico = live(&mut b, "nico_campaign", "new");
        let remote = site(&b, nico);
        let trick = launch(&mut b, "trick_shot");
        let priority = if keep { trick } else { runner };
        until(
            &mut b,
            &[
                Card(priority),
                Card(runner),
                Card(program),
                Site(&remote),
                Branch(true),
            ],
            |b| b.game.run.as_ref().is_some_and(|r| r.server == remote),
        );
        assert_eq!(installed(&b, program), keep);
        assert_eq!(has(&b.game.runner.discard, program), !keep);
        complete(&mut b, &[]);
        assert!(has(&b.game.runner.discard, program) && b.game.run.is_none());
    }
}

// Liberation:460
#[test]
fn redirecting_both_trick_shot_runs_cannot_collect_first_run_rd_rewards() {
    ruling!(trick_shot_first_run);
    let mut b = fixture(Runner);
    let nico = live(&mut b, "nico_campaign", "new");
    let remote = site(&b, nico);
    grip(&mut b, "hedge_fund", 2);
    deck(&mut b, "hedge_fund", 3);
    b.hold(Runner, "approach-server");
    let trick = launch(&mut b, "trick_shot");
    let mut recorded = Vec::new();
    for destination in ["hq", "rd"] {
        until(&mut b, &[Site(&remote), Branch(true)], |b| {
            b.game
                .run
                .as_ref()
                .is_some_and(|r| r.server == if destination == "hq" { "rd" } else { &remote })
        });
        b.game.run.as_mut().unwrap().server = destination.to_owned();
        until(&mut b, &[], |b| {
            b.game
                .run
                .as_ref()
                .is_some_and(|r| r.breach.access.is_some())
        });
        recorded.push(piece(&b, trick).credits);
    }
    complete(&mut b, &[]);
    assert_eq!(recorded, [4, 4]);
    assert_eq!(b.accesses, ["hq", "rd"]);
}

// Liberation:478
#[test]
fn pretty_mary_does_not_count_root_cards_but_counts_modified_rd_accesses() {
    ruling!(pretty_mary_da_silva);
    for extra in [0, 2] {
        let mut b = fixture(Runner);
        put(&mut b, "pretty_mary_da_silva");
        live(&mut b, "vovo_ozetti", "rd");
        deck(&mut b, "hedge_fund", 6);
        b.game.turn_effects.central_extra_access = extra;
        complete(&mut b, &[]);
        b.run("rd");
        complete(&mut b, &[Answer(true)]);
        assert_eq!(b.accesses.len(), if extra == 0 { 2 } else { 5 });
    }
}
