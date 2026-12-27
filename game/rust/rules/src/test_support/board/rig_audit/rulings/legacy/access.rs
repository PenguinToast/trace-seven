use super::*;

fn install_program(b: &mut Board, target: Uid, host: Uid) {
    let install = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==target))
        .unwrap();
    exact(b, install);
    complete(b, &[Card(host), Branch(true)]);
    assert_eq!(piece(b, target).host, Some(host));
}

fn change_to_corp(b: &mut Board) {
    action(b, Corp);
    b.game.corp.clicks = 3;
    b.game.acted = false;
}

// Legacy:998
#[test]
fn aeneas_pays_before_maw_or_after_an_access_replacement() {
    ruling!(
        [223, 286],
        "Aeneas pays even if the accessed card is removed or trashed afterwards by Maw"
    );
    for (slums, reveal_first) in [(false, false), (false, true), (true, false)] {
        let mut b = runner_board();
        let source = put(&mut b, if slums { "salsette_slums" } else { "maw" });
        let informant = put(&mut b, "aeneas_informant");
        let target = hand(&mut b, "pad_campaign");
        let print = piece(&b, target).id;
        complete(&mut b, &[]);
        b.run("hq");
        let picks = [
            Want::AccessSource("salsette_slums"),
            Card(if reveal_first { informant } else { source }),
            Branch(true),
            Answer(true),
        ];
        let mut sequence = Vec::new();
        until(&mut b, &picks, |b| {
            for event in &b.game.activity().events {
                match &event.fact {
                    Occurrence::Removed { card, .. } | Occurrence::Trash { card, .. }
                        if card.uid == target =>
                    {
                        sequence.push("moved")
                    }
                    Occurrence::Reveal { ids, .. } if ids == &[print] => {
                        assert_eq!(event.origin.cause.source().unwrap().uid, informant);
                        sequence.push("revealed");
                    }
                    Occurrence::Credits(t) if t.side == Runner && t.delta == 1 => {
                        assert_eq!(event.origin.cause.source().unwrap().uid, informant);
                        sequence.push("paid");
                    }
                    Occurrence::AccessEnded => sequence.push("closed"),
                    _ => (),
                }
            }
            done(b)
        });
        let expected = if reveal_first {
            ["revealed", "paid", "moved", "closed"]
        } else {
            ["moved", "revealed", "paid", "closed"]
        };
        assert_eq!(sequence, expected);
        assert_eq!(b.game.runner.credits, if slums { 27 } else { 31 });
        assert!(has(
            if slums {
                &b.game.corp.removed
            } else {
                &b.game.corp.discard
            },
            target
        ));
    }
}

#[test]
fn self_trashing_access_ends_before_a_hushed_defender_forces_the_run_to_end() {
    let mut b = runner_board();
    let prize = install(&mut b, "offworld_office", "new");
    let server = site(&b, prize);
    let trap = live(&mut b, "ganked", &server);
    let defender = live(&mut b, "palisade", &server);
    let hush = hand(&mut b, "hush");
    begin_install(&mut b, hush);
    complete(&mut b, &[Card(defender)]);
    assert_eq!(piece(&b, hush).host, Some(defender));
    assert!(b.game.suppressed(defender));

    // Already past the ice. Only the accessed card can cause the encounter.
    run::start(&mut b.game, &server, None, trace7_cards::Run::ANY).unwrap();
    let r = b.game.run.as_mut().unwrap();
    r.position = 0;
    r.ice = None;
    r.phase = run::Window::Success;
    r.successful = true;
    b.game.begin_recording();
    run::begin_breach(&mut b.game).unwrap();
    settle(&mut b);
    let mut sequence = Vec::new();
    until(&mut b, &[Card(trap), Card(defender), Answer(true)], |b| {
        for event in &b.game.activity().events {
            match event.fact {
                Occurrence::Accessed { card, .. } => assert_eq!(card.uid, trap),
                Occurrence::Trash { card, .. } if card.uid == trap => sequence.push("trash"),
                Occurrence::AccessEnded => sequence.push("close"),
                Occurrence::Encountered { ice, forced } => {
                    assert!(forced && ice.uid == defender);
                    assert_eq!(b.game.accessed_card(), None);
                    sequence.push("encounter");
                }
                Occurrence::Fired { index: 0, .. } => sequence.push("end"),
                _ => (),
            }
        }
        done(b)
    });
    assert_eq!(sequence, ["trash", "close", "encounter", "end"]);
    assert!(installed(&b, prize));
    assert!(has(&b.game.corp.discard, trap));
}

// Legacy:1014
#[test]
fn rosetta_applies_the_full_printed_cost_after_a_discounted_hosted_install() {
    ruling!(
        [224],
        "Rosetta discounts the full printed cost of a program installed cheaply on Dhegdheer"
    );
    let mut b = runner_board();
    let rosetta = put(&mut b, "rosetta_2_0");
    let host = put(&mut b, "dhegdheer");
    let old = hand(&mut b, "corroder");
    install_program(&mut b, old, host);
    assert_eq!(b.game.runner.credits, 29);
    let next = top(&mut b, "mimic");
    ability(&mut b, rosetta);
    complete(
        &mut b,
        &[
            Card(old),
            Card(next),
            Mode("separate"),
            Mode("decline"),
            Answer(false),
        ],
    );
    assert!(installed(&b, next));
    assert_eq!(piece(&b, next).host, None);
    assert_eq!(b.game.runner.credits, 29 - cost(&b, next) + cost(&b, old));
}

// Legacy:1029
#[test]
fn dadiana_reacts_before_gamble_pays_and_order_of_sol_cannot_stop_the_flatline() {
    ruling!(
        [227, 1266],
        "Emptying the pool to play Sure Gamble triggers Dadiana before its payout"
    );
    for order in [false, true] {
        let mut b = runner_board();
        let dadiana = put(&mut b, "dadiana_chacon");
        if order {
            put(&mut b, "order_of_sol");
        }
        grip(&mut b, "sure_gamble", 2);
        b.game.runner.credits = 5;
        let event = cast(&mut b, "sure_gamble", &[]);
        assert_eq!(b.game.reason.as_deref(), Some("flatline"));
        assert_eq!(b.game.runner.credits, i16::from(order));
        assert!(has(&b.game.runner.discard, dadiana));
        assert!(has(&b.game.runner.resolving, event));
    }
}

// Legacy:1048
#[test]
fn mercs_count_the_install_tag_and_survive_a_simultaneous_resource_trash() {
    ruling!(
        [235],
        "Jarogniew counts the new tag and survives simultaneous Corp resource destruction"
    );
    for op in ["the_all_seeing_i", "freelancer"] {
        let mut b = runner_board();
        let mercs = put(&mut b, "jarogniew_mercs");
        let other = put(&mut b, "scrubber");
        assert_eq!(piece(&b, mercs).power, 4);
        change_to_corp(&mut b);
        cast(&mut b, op, &[Card(mercs), Card(other)]);
        assert!(installed(&b, mercs));
        assert!(has(&b.game.runner.discard, other));
    }
}

// Legacy:1060
#[test]
fn bug_out_bag_counts_x_before_discounts_costs_zero_and_draws_before_prevention() {
    ruling!(
        [237, 962],
        "Bug Out Bag counts X before discounts, costs zero once installed and draws before trash prevention"
    );
    for defense in [false, true] {
        let mut b = runner_board();
        let bag = hand(&mut b, "bug_out_bag");
        b.game.runner_state.offer_install_discount(3);
        play(&mut b, bag);
        complete(&mut b, &[Number(5)]);
        assert_eq!((piece(&b, bag).power, b.game.runner.credits), (5, 28));
        if defense {
            change_to_corp(&mut b);
            cast(&mut b, "best_defense", &[Card(bag)]);
            assert!(has(&b.game.runner.discard, bag));
        } else {
            let guard = put(&mut b, "fall_guy");
            runner::turn_end(&mut b.game).unwrap();
            settle(&mut b);
            until(&mut b, &[Card(guard), Card(bag), Branch(true)], |b| {
                if offered(b, guard).is_some() && !done(b) {
                    assert_eq!(b.game.runner.hand.len(), 5);
                }
                done(b)
            });
            assert_eq!(b.game.runner.hand.len(), 5);
            assert!(has(&b.game.runner.discard, guard) && installed(&b, bag));
        }
    }
}

// Legacy:1080
#[test]
fn keros_distinguishes_corp_derez_from_an_emergency_shutdown() {
    ruling!(
        [238],
        "Keros does not pay when Muertos instructs the Corp to derez"
    );
    let mut b = runner_board();
    let wall = live(&mut b, "ice_wall", "hq");
    put(&mut b, "keros_mcintyre");
    put(&mut b, "muertos_gang_member");
    assert!(!piece(&b, wall).rezzed);
    assert_eq!(b.game.runner.credits, 30);
    b.game.rez(wall, 0).unwrap();
    b.game.successful = ["hq".into()].into();
    cast(&mut b, "emergency_shutdown", &[Card(wall)]);
    assert_eq!(b.game.runner.credits, 32);
}

// Legacy:1094
#[test]
fn rip_deal_uses_nerve_agent_even_with_a_short_heap_and_still_accesses_the_root() {
    ruling!(
        [250, 826],
        "Rip Deal counts Nerve Agent even with a short HQ or heap and keeps root accesses"
    );
    for n in [2, 3] {
        let mut b = runner_board();
        let agent = put(&mut b, "nerve_agent");
        edit(&mut b, agent).virus = 2;
        hand(&mut b, "project_atlas");
        let grid = install(&mut b, "crisium_grid", "hq");
        for _ in 0..n {
            discard(&mut b, "sure_gamble");
        }
        cast(
            &mut b,
            "rip_deal",
            &[Number(2), Branch(true), Answer(true), Access("trash")],
        );
        assert_eq!((b.game.runner.hand.len(), b.game.runner.points), (n, 0));
        assert!(has(&b.game.corp.discard, grid));
        assert_eq!(piece(&b, agent).virus, 3);
    }
}

fn black_hat(b: &mut Board) {
    launch(b, "black_hat");
    for _ in 0..32 {
        if done(b) {
            return;
        }
        if b.game.side == Runner && b.game.actions().contains(&Action::Bid(3)) {
            exact(b, Action::Bid(3));
        } else {
            step(b, &[Number(0)]);
        }
    }
    panic!("unresolved trace")
}

// Legacy:1114
#[test]
fn rip_deal_uses_both_black_hat_bonuses_with_only_one_card_in_hq() {
    let mut b = runner_board();
    black_hat(&mut b);
    black_hat(&mut b);
    for _ in 0..4 {
        discard(&mut b, "sure_gamble");
    }
    let atlas = hand(&mut b, "project_atlas");
    cast(&mut b, "rip_deal", &[Branch(true), Answer(true)]);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert!(has(&b.game.corp.hand, atlas));
}

// Legacy:1125
#[test]
fn black_hat_qualifies_pretty_mary_for_a_fourth_rd_access() {
    let mut b = runner_board();
    put(&mut b, "pretty_mary_da_silva");
    black_hat(&mut b);
    deck(&mut b, "hostile_takeover", 4);
    attack(&mut b, "rd", &[Branch(true), Answer(true), Access("steal")]);
    assert_eq!(b.game.runner.points, 4);
}

// Legacy:1134
#[test]
fn moose_can_remove_a_program_sold_at_the_same_turn_start() {
    ruling!(
        [253],
        "Bloo Moose removes the card Aesop sold at the same turn start"
    );
    let mut b = runner_board();
    let shop = put(&mut b, "aesops_pawnshop");
    let card = put(&mut b, "corroder");
    put(&mut b, "bloo_moose");
    start(&mut b);
    complete(
        &mut b,
        &[Card(shop), Card(card), Answer(true), Branch(true)],
    );
    assert!(has(&b.game.runner.removed, card));
    assert_eq!(b.game.runner.credits, 35);
}

// Legacy:1144
#[test]
fn mining_accident_forces_bad_publicity_with_less_than_five_credits() {
    ruling!(
        [262],
        "Mining Accident gives bad publicity when the Corp has less than five credits"
    );
    let mut b = runner_board();
    b.game.successful = ["rd".into()].into();
    b.game.corp.credits = 4;
    cast(&mut b, "mining_accident", &[Answer(true), Branch(true)]);
    assert_eq!((b.game.bad_pub, b.game.corp.credits), (1, 4));
}

// Legacy:1153
#[test]
fn femme_installed_during_the_encounter_cannot_use_its_own_encounter_trigger() {
    ruling!(
        [264],
        "Femme installed by Diana’s Hunt misses the current encounter trigger"
    );
    let mut b = runner_board();
    let wall = live(&mut b, "ice_wall", "hq");
    let femme = hand(&mut b, "femme_fatale");
    cast(
        &mut b,
        "dianas_hunt",
        &[Site("hq"), Card(femme), Card(wall), Branch(true)],
    );
    assert!(has(&b.game.runner.discard, femme));
    assert!(b.game.successful.is_empty());
}

// Legacy:1163
#[test]
fn dummy_box_cannot_prevent_dependent_loss_or_conundrums_trash() {
    ruling!(
        [265],
        "Dummy Box cannot prevent losing a program to its host leaving or to Conundrum"
    );
    for host in [false, true] {
        let mut b = runner_board();
        put(&mut b, "dummy_box");
        let chip = put(&mut b, "netchip");
        let program = hand(&mut b, "corroder");
        install_program(&mut b, program, chip);
        let spare = hand(&mut b, "corroder");
        if host {
            b.game.trash_by(Corp, chip).unwrap();
            settle(&mut b);
            complete(&mut b, &[Card(program), Card(spare)]);
        } else {
            live(&mut b, "conundrum", "hq");
            attack(&mut b, "hq", &[Card(program), Card(spare)]);
        }
        assert!(has(&b.game.runner.discard, program));
        assert!(has(&b.game.runner.hand, spare));
    }
}

// Legacy:1183
#[test]
fn by_any_means_preempts_access_traps_but_allows_steals_in_archives() {
    ruling!(
        [269],
        "By Any Means destroys access traps first and leaves only Archives agendas stealable"
    );
    let mut b = runner_board();
    let trap = install(&mut b, "project_junebug", "new");
    edit(&mut b, trap).advancement = 2;
    let source = cast(&mut b, "by_any_means", &[]);
    assert!(has(&b.game.runner.discard, source));
    assert!(b.game.runner_state.access_from_heap.contains(&source));
    grip(&mut b, "sure_gamble", 3);
    let credits = b.game.corp.credits;
    let ice = hand(&mut b, "archangel");
    let atlas = top(&mut b, "project_atlas");
    run::access_root(&mut b.game, trap).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert!(has(&b.game.corp.discard, trap));
    for (central, uid) in [(Central::Hq, ice), (Central::Rd, atlas)] {
        breach(&mut b, central, &[Branch(true), Answer(true)]);
        assert!(has(&b.game.corp.discard, uid));
    }
    assert_eq!(
        (
            b.game.runner.hand.len(),
            b.game.runner.points,
            b.game.corp.credits
        ),
        (0, 0, credits)
    );
    let agenda = archived(&mut b, "project_atlas");
    let old = b.game.detach(atlas).unwrap();
    b.game.corp.removed.push(old);
    breach(&mut b, Central::Archives, &[Card(agenda), Access("steal")]);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.points, 2);
}

// Legacy:1201
#[test]
fn fall_guy_can_save_lewi_after_declining_the_upkeep() {
    ruling!(
        [271],
        "Fall Guy can save Lewi when choosing to trash him at turn start"
    );
    let mut b = runner_board();
    let lewi = put(&mut b, "lewi_guilherme");
    let guard = put(&mut b, "fall_guy");
    start(&mut b);
    complete(
        &mut b,
        &[Mode("trash"), Card(guard), Card(lewi), Branch(false)],
    );
    assert!(installed(&b, lewi));
    assert!(has(&b.game.runner.discard, guard));
    assert_eq!(b.game.runner.credits, 30);
}

// Legacy:1211
#[test]
fn assimilator_skips_install_effects_and_only_keeps_the_newly_active_console() {
    ruling!(
        [273, 961],
        "Assimilator skips install effects and keeps only the newly active console"
    );
    let mut b = runner_board();
    let source = put(&mut b, "assimilator");
    let old = put(&mut b, "desperado");
    identity(&mut b, "apex_invasive_predator");
    let flip = |b: &mut Board, print: &str| {
        let target = hand(b, print);
        b.game.install_facedown(target).unwrap();
        settle(b);
        b.game.runner.clicks = 2;
        ability(b, source);
        complete(b, &[Card(target)]);
        target
    };
    let decoder = flip(&mut b, "cyber_cypher");
    let wall = install(&mut b, "enigma", "rd");
    run::start(&mut b.game, "rd", None, trace7_cards::Run::ANY).unwrap();
    let r = b.game.run.as_mut().unwrap();
    r.ice = Some(wall);
    r.phase = run::Window::EncounterIce;
    assert_eq!(b.game.breaker_restriction(piece(&b, decoder)), None);
    b.game.run = None;
    action(&mut b, Runner);
    let daily = flip(&mut b, "daily_casts");
    assert_eq!(piece(&b, daily).credits, 0);
    let event = flip(&mut b, "corporate_scandal");
    assert!(has(&b.game.runner.discard, event));
    let next = flip(&mut b, "grimoire");
    assert!(installed(&b, next));
    assert!(has(&b.game.runner.discard, old));
}

// Legacy:1234
#[test]
fn avoiding_the_credit_kiting_tag_preserves_the_installed_program() {
    ruling!(
        [279],
        "Avoiding the tag with Decoy preserves the Credit Kiting install"
    );
    let mut b = runner_board();
    let decoy = put(&mut b, "decoy");
    let target = hand(&mut b, "gordian_blade");
    b.game.successful = ["hq".into()].into();
    cast(
        &mut b,
        "credit_kiting",
        &[Card(target), Card(decoy), Answer(true), Branch(true)],
    );
    assert!(has(&b.game.runner.discard, decoy));
    assert!(installed(&b, target));
    assert_eq!(b.game.runner.tags, 0);
}
