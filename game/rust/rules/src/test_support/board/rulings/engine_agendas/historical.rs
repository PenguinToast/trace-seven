use super::*;
use crate::corp_extra::orders::Choice;

fn counters(b: &mut Board, id: &str, n: i16) -> Uid {
    let uid = scored(b, Corp, id);
    edit(b, uid).agenda = n;
    uid
}
fn petition(b: &mut Board, targets: &[Uid]) {
    resolve(b, |b, a| {
        targets
            .iter()
            .filter(|uid| !installed(b, **uid))
            .find_map(|uid| card(b, a, *uid))
            .or_else(|| accept(b))
    });
}
fn project(with_root: bool) {
    let mut b = setup(Corp);
    let mut targets = vec![
        hand(&mut b, "ice_wall"),
        roots::archived(&mut b, "tollbooth"),
    ];
    if with_root {
        targets.push(hand(&mut b, "adonis_campaign"));
    }
    b.game.corp.credits = 0;
    score(&mut b, "director_haas_pet_project");
    petition(&mut b, &targets);
    assert!(targets.iter().all(|uid| installed(&b, *uid)));
    assert!(
        targets
            .iter()
            .all(|uid| site(&b, *uid) == site(&b, targets[0]))
    );
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn the_pet_project_combines_hq_and_archives_without_paying_for_the_second_ice() {
    project(true);
}

#[test]
fn buying_clicks_blocks_the_basic_advance_action_but_not_counter_placement() {
    let mut b = setup(Corp);
    let p = score(&mut b, "efficiency_committee");
    b.game.corp.clicks = 2;
    ability(&mut b, p, 0);
    assert_eq!((b.game.corp.clicks, piece(&b, p).agenda), (3, 2));
    let t = install(&mut b, "ice_wall", "rd");
    finish(&mut b);
    assert!(!b.game.actions().contains(&Action::Advance(t)));
    b.game.place_advancement(t, 1).unwrap();
    assert_eq!(piece(&b, t).advancement, 1);
}

#[test]
fn a_temporary_end_the_run_and_a_class_restriction_have_separate_lifetimes() {
    let mut b = setup(Corp);
    let source = counters(&mut b, "project_wotan", 3);
    let ice = live(&mut b, "heimdall_1_0", "rd");
    score(&mut b, "unorthodox_predictions");
    exact(
        &mut b,
        Action::CorpChoice(Choice::Restrict(trace7_cards::ice::Class::Barrier)),
    );
    assert_eq!(b.game.blocked_breaks, [trace7_cards::ice::Class::Barrier]);
    act(&mut b, Runner);
    let rows = |b: &Board| run::live_subroutines(&b.game, piece(b, ice)).count();
    let before = rows(&b);
    start_run(&mut b, "rd");
    let mut fired = false;
    resolve(&mut b, |b, a| {
        if fired {
            assert_eq!(rows(b), before + 1);
            fired = false;
        }
        if b.game.run.as_ref().is_some_and(|r| r.ice == Some(ice))
            && piece(b, source).agenda == 3
            && let Some(i) = next(
                b,
                Action::Ability {
                    uid: source,
                    index: 0,
                },
            )
        {
            assert!(
                b.game
                    .break_limits(b.game.runner.identity.uid)
                    .reason
                    .is_some()
            );
            fired = true;
            return Some(i);
        }
        a.iter().position(|x| x["kind"] == "fire")
    });
    assert_eq!(piece(&b, source).agenda, 2);
    assert_eq!(rows(&b), before);
}

#[test]
fn a_core_batch_draws_one_retaliation_and_a_meat_batch_one_bonus() {
    let mut b = setup(Corp);
    scored(&mut b, Corp, "the_cleaners");
    scored(&mut b, Corp, "sentinel_defense_program");
    grip(&mut b, 4);
    let n = b.game.runner.hand.len();
    b.game.damage(2, DamageType::Core).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.hand.len(), n - 3);
    let coverup = hand(&mut b, "vulcan_coverup");
    b.game.trigger(coverup, crate::Event::Scored).unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), n - 6);
}

fn max(b: &mut Board) {
    resolve(b, |_, a| Some(a.len() - 1))
}

#[test]
fn publicity_gained_and_removed_changes_advancement_but_never_the_steal_fee() {
    let mut b = setup(Corp);
    let before = b.game.corp.credits;
    score(&mut b, "profiteering");
    max(&mut b);
    assert_eq!((b.game.bad_pub, b.game.corp.credits), (3, before + 15));
    let target = agenda(&mut b, "napd_contract", "new");
    assert_eq!(b.game.requirement(piece(&b, target)), 7);
    for print in ["veterans_program", "clone_retirement"] {
        score(&mut b, print);
        max(&mut b);
    }
    assert_eq!(b.game.requirement(piece(&b, target)), 4);
    assert_eq!(b.game.steal_fee(piece(&b, target)), 4);
}

#[test]
fn economy_activations_spend_three_clicks_and_one_counter_with_publicity_for_fracking() {
    let mut b = setup(Corp);
    let fracking = counters(&mut b, "geothermal_fracking", 2);
    let gila = scored(&mut b, Corp, "gila_hands_arcology");
    let before = b.game.corp.credits;
    ability(&mut b, gila, 0);
    assert_eq!(b.game.bad_pub, 0);
    ability(&mut b, fracking, 0);
    assert_eq!(
        (
            b.game.corp.clicks,
            piece(&b, fracking).agenda,
            b.game.bad_pub,
            b.game.corp.credits
        ),
        (0, 1, 1, before + 10)
    );
}
#[test]
fn an_access_tag_increases_the_next_tag_dependent_score() {
    let mut b = setup(Runner);
    deck_score(&mut b, "tgtbt");
    assert_eq!(b.game.runner.tags, 1);
    let p = claim(&mut b, "market_research", 0);
    assert_eq!(
        piece(&b, p).score_points(Corp),
        Some(piece(&b, p).id.card().points.unwrap() + 1)
    );
}
#[test]
fn one_excess_advance_trashes_a_target_then_assassination_needs_no_tag() {
    let mut b = setup(Corp);
    let a = install(&mut b, "access_to_globalsec", "");
    let c = install(&mut b, "armitage_codebusting", "");
    claim(&mut b, "project_ares", 1);
    resolve(&mut b, |b, rows| card(b, rows, a));
    assert!(has(&b.game.runner.discard, a));
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(b.game.runner.tags, 0);
    score(&mut b, "character_assassination");
    resolve(&mut b, |b, rows| card(b, rows, c));
    assert!(has(&b.game.runner.discard, c));
}
#[test]
fn the_new_server_survives_the_restored_ice_install_without_a_root() {
    project(false);
}
#[test]
fn both_score_areas_count_for_the_discount_and_the_damage_refreshes_each_run() {
    let mut b = setup(Corp);
    let first = scored(&mut b, Corp, "medical_breakthrough");
    let second = agenda(&mut b, "medical_breakthrough", "new");
    assert_eq!(b.game.requirement(piece(&b, second)), 3);
    let moved = b.game.take_scored(Corp, first).unwrap();
    b.game.enter_score_area(moved, Runner, false).unwrap();
    assert_eq!(b.game.requirement(piece(&b, second)), 3);
    let before = b.game.runner.hand.len();
    score(&mut b, "philotic_entanglement");
    let h = score(&mut b, "house_of_knives");
    let action = Action::Ability { uid: h, index: 0 };
    assert!(!b.game.actions().contains(&action));
    act(&mut b, Runner);
    for n in 1..=2 {
        start_run(&mut b, "rd");
        resolve(&mut b, |b, _| next(b, action.clone()));
        assert_eq!(piece(&b, h).agenda, 3 - n);
        assert_eq!(b.game.runner.hand.len(), before - 1 - n as usize);
    }
}
#[test]
fn each_central_access_starts_a_new_psi_game_while_an_installed_copy_does_not() {
    let mut b = setup(Runner);
    let uid = top(&mut b, "the_future_perfect");
    for bid in [1, 0] {
        let mut sides = Vec::new();
        start_run(&mut b, "rd");
        resolve(&mut b, |b, _| {
            if next(b, Action::Bid(0)).is_some() {
                sides.push(b.game.side);
                return next(b, Action::Bid(if b.game.side == Corp { bid } else { 0 }));
            }
            take(b)
        });
        assert_eq!(sides, [Corp, Runner]);
        assert_eq!(has(&b.game.corp.deck, uid), bid != 0);
    }
    assert!(has(&b.game.runner.scored, uid));
    let mut b = setup(Runner);
    let uid = agenda(&mut b, "the_future_perfect", "new");
    let where_ = site(&b, uid);
    start_run(&mut b, &where_);
    resolve(&mut b, |b, _| {
        assert!(next(b, Action::Bid(0)).is_none());
        take(b)
    });
    assert!(has(&b.game.runner.scored, uid));
}

#[test]
fn fragments_change_the_first_install_bottom_position_and_actual_steal_surcharge() {
    let mut b = setup(Corp);
    scored(&mut b, Corp, "eden_fragment");
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.this_turn.installed_ice = false;
    let before = b.game.corp.credits;
    for fee in [0, 2] {
        let uid = hand(&mut b, "ice_wall");
        finish(&mut b);
        exact(
            &mut b,
            Action::Install {
                uid,
                server: Some("rd".into()),
                cost: fee,
            },
        );
        resolve(&mut b, |_, _| None);
        assert_eq!(b.game.corp.credits, before - fee);
        assert!(installed(&b, wall));
    }
    // Each fragment is an independent situation. Stacking the agendas
    // would end the game at the next checkpoint.
    let mut b = setup(Corp);
    let hades = scored(&mut b, Corp, "hades_fragment");
    let card_id = roots::archived(&mut b, "hedge_fund");
    emit(&mut b, hades, crate::Event::TurnStarted);
    resolve(&mut b, |b, a| card(b, a, card_id).or_else(|| accept(b)));
    assert_eq!(b.game.corp.deck.last().unwrap().uid, card_id);
    let mut b = setup(Corp);
    scored(&mut b, Corp, "utopia_fragment");
    let target = agenda(&mut b, "philotic_entanglement", "new");
    let p = piece(&b, target);
    assert_eq!(b.game.steal_fee(p), 2 * p.advancement);
}

#[test]
fn barrier_and_code_gate_payouts_count_only_rezzed_ice_and_keep_the_strength_bonus() {
    for (print, ice) in [
        ("superior_cyberwalls", "ice_wall"),
        ("encrypted_portals", "tollbooth"),
    ] {
        let mut b = setup(Corp);
        let wall = live(&mut b, ice, "rd");
        install(&mut b, ice, "hq");
        let before = run::strength(&b.game, wall).unwrap();
        let credits = b.game.corp.credits;
        score(&mut b, print);
        assert_eq!(run::strength(&b.game, wall), Some(before + 1));
        assert_eq!(b.game.corp.credits, credits + 1);
    }
}

#[test]
fn installed_power_excludes_scored_agendas_and_preventing_a_jack_out_locks_the_run() {
    let mut b = setup(Corp);
    let source = score(&mut b, "labyrinthine_servers");
    let armor = install(&mut b, "plascrete_carapace", "");
    score(&mut b, "helium_3_deposit");
    resolve(&mut b, |b, a| {
        assert!(card(b, a, source).is_none());
        card(b, a, armor)
            .or_else(|| number(a, 2))
            .or_else(|| accept(b))
    });
    assert_eq!((piece(&b, armor).power, piece(&b, source).power), (6, 2));
    act(&mut b, Runner);
    start_run(&mut b, "rd");
    let mut locked = false;
    resolve(&mut b, |b, rows| {
        if b.game
            .run
            .as_ref()
            .is_some_and(|r| r.run_effects().no_jack_out)
        {
            locked = true;
            assert!(next(b, Action::Encounter(run::Choice::JackOut)).is_none());
        }
        next(b, Action::Encounter(run::Choice::JackOut))
            .or_else(|| accept(b))
            .or_else(|| card(b, rows, source))
    });
    assert!(locked);
    assert_eq!(piece(&b, source).power, 1);
}

#[test]
fn copying_a_score_never_scores_again_and_an_archives_asset_installs_rezzed() {
    let mut b = setup(Corp);
    let p = scored(&mut b, Corp, "chronos_project");
    let gone = discard(&mut b, "sure_gamble");
    score(&mut b, "bifrost_array");
    resolve(&mut b, |b, a| card(b, a, p).or_else(|| accept(b)));
    assert!(has(&b.game.runner.removed, gone));
    assert_eq!(b.game.corp.scored.len(), 2);
    let ad = discard(&mut b, "adonis_campaign");
    score(&mut b, "license_acquisition");
    resolve(&mut b, |b, a| {
        card(b, a, ad)
            .or_else(|| mode(a, "new"))
            .or_else(|| accept(b))
    });
    assert!(installed(&b, ad) && piece(&b, ad).rezzed);
}

#[test]
fn score_area_click_powers_charge_their_actual_costs_and_return_hidden_hq_copies() {
    let mut b = setup(Corp);
    b.game.corp.clicks = 8;
    let sleeper = scored(&mut b, Corp, "domestic_sleepers");
    ability(&mut b, sleeper, 0);
    assert_eq!(piece(&b, sleeper).score_points(Corp), Some(1));
    assert_eq!(b.game.corp.clicks, 5);
    let station = scored(&mut b, Corp, "glenn_station");
    let target = b.game.corp.hand[0].uid;
    ability(&mut b, station, 0);
    resolve(&mut b, |b, a| card(b, a, target));
    assert_eq!(piece(&b, target).host, Some(station));
    assert!(!piece(&b, target).faceup);
    let retrieve = b
        .game
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Ability{uid,..} if *uid==station))
        .unwrap();
    exact(&mut b, retrieve);
    assert!(has(&b.game.corp.hand, target));
    let firmware = counters(&mut b, "firmware_updates", 3);
    let wall = install(&mut b, "ice_wall", "rd");
    roots::through(&mut b, |b| {
        next(
            b,
            Action::Ability {
                uid: firmware,
                index: 0,
            },
        )
        .is_some()
    });
    ability(&mut b, firmware, 0);
    resolve(&mut b, |b, a| card(b, a, wall));
    assert_eq!(piece(&b, wall).advancement, 1);
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Ability{uid,..} if *uid==firmware))
    );
    let mut b = setup(Corp);
    b.game.corp.clicks = 1;
    let before = b.game.corp.credits;
    let p = counters(&mut b, "high_risk_investment", 1);
    ability(&mut b, p, 0);
    assert_eq!(b.game.corp.credits, before + b.game.runner.credits);
    assert_eq!(b.game.corp.clicks, 0);

    let mut b = setup(Corp);
    b.game.goal = 7;
    b.game.corp.clicks = 1;
    let before = b.game.corp.credits;
    let takeover = scored(&mut b, Corp, "government_takeover");
    ability(&mut b, takeover, 0);
    assert_eq!(b.game.corp.credits, before + 3);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn faceup_renovations_check_the_count_after_advancement_and_ignore_placements() {
    let mut b = setup(Corp);
    let [a, u, h] = [
        "oaktown_renovation",
        "underway_renovation",
        "hollywood_renovation",
    ]
    .map(|p| install(&mut b, p, "new"));
    assert!([a, u, h].iter().all(|&u| piece(&b, u).faceup));
    let credits = b.game.corp.credits;
    b.game.place_advancement(a, 5).unwrap();
    assert_eq!(b.game.corp.credits, credits);
    emit(&mut b, a, crate::Event::Advanced);
    assert_eq!(b.game.corp.credits, credits + 3);
    let n = b.game.runner.deck.len();
    edit(&mut b, u).advancement = 4;
    emit(&mut b, u, crate::Event::Advanced);
    assert_eq!(b.game.runner.deck.len(), n - 2);
    edit(&mut b, h).advancement = 6;
    emit(&mut b, h, crate::Event::Advanced);
    resolve(&mut b, |b, r| card(b, r, a));
    assert_eq!(piece(&b, a).advancement, 7);
    assert_eq!(b.game.corp.credits, credits + 3);
}

#[test]
fn grant_scores_an_unadvanced_copy_gene_refills_another_copy_and_an_rd_search_makes_hq() {
    let mut b = setup(Corp);
    let a = agenda(&mut b, "research_grant", "new");
    let copy = install(&mut b, "research_grant", "new");
    roots::through(&mut b, |b| next(b, Action::Score(a)).is_some());
    exact(&mut b, Action::Score(a));
    resolve(&mut b, |b, r| card(b, r, copy).or_else(|| accept(b)));
    assert!(has(&b.game.corp.scored, copy));
    let mut b = setup(Corp);
    let target = counters(&mut b, "house_of_knives", 2);
    score(&mut b, "genetic_resequencing");
    resolve(&mut b, |b, a| card(b, a, target));
    assert_eq!(piece(&b, target).agenda, 3);
    let chosen = b.game.corp.deck[0].uid;
    score(&mut b, "the_future_is_now");
    resolve(&mut b, |b, a| card(b, a, chosen).or_else(|| accept(b)));
    assert!(has(&b.game.corp.hand, chosen));
}

#[test]
fn central_access_places_advancements_gains_credits_and_moves_a_tagged_agenda_to_corp() {
    let mut b = setup(Runner);
    let t = install(&mut b, "ice_wall", "hq");
    for print in [
        "award_bait",
        "explode_a_palooza",
        "quantum_predictive_model",
    ] {
        let uid = top(&mut b, print);
        let before = b.game.corp.credits;
        if print == "quantum_predictive_model" {
            b.game.runner.tags = 1;
        }
        start_run(&mut b, "rd");
        resolve(&mut b, |b, a| {
            number(a, 2)
                .or_else(|| card(b, a, t))
                .or_else(|| accept(b))
                .or_else(|| take(b))
        });
        match print {
            "award_bait" => assert_eq!(piece(&b, t).advancement, 2),
            "explode_a_palooza" => assert_eq!(b.game.corp.credits, before + 5),
            _ => assert!(has(&b.game.corp.scored, uid)),
        }
    }
}

#[test]
fn current_score_modifiers_apply_only_to_matching_subtypes_and_trace_rows() {
    let mut b = setup(Runner);
    let minutes = deck_score(&mut b, "15_minutes");
    act(&mut b, Corp);
    b.game.corp.clicks = 1;
    ability(&mut b, minutes, 0);
    assert!(has(&b.game.corp.deck, minutes));
    deck_score(&mut b, "global_food_initiative");
    assert_eq!(b.game.runner.points, 2);
    scored(&mut b, Corp, "self_destruct_chips");
    assert_eq!(b.game.hand_limit(Runner), 4);
    scored(&mut b, Corp, "rebranding_team");
    let pad = hand(&mut b, "pad_campaign");
    assert!(b.game.corp_has_type(piece(&b, pad), "advertisement"));
    let raven = live(&mut b, "data_raven", "hq");
    let shadow = live(&mut b, "shadow", "rd");
    let before = run::strength(&b.game, raven).unwrap();
    scored(&mut b, Corp, "improved_tracers");
    assert_eq!(run::strength(&b.game, raven), Some(before + 1));
    act(&mut b, Runner);
    start_run(&mut b, "rd");
    let mut trace = false;
    resolve(&mut b, |b, a| {
        if b.game.side == Runner && next(b, Action::Bid(3)).is_some() {
            trace = true;
            return next(b, Action::Bid(3));
        }
        a.iter().position(|v| v["kind"] == "fire")
    });
    assert!(trace && installed(&b, shadow));
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(id("vanity_project").unwrap().card().points, Some(4));
}

#[test]
fn an_actual_jack_out_after_prevention_is_declined_deals_damage() {
    let mut b = setup(Runner);
    scored(&mut b, Corp, "ancestral_imager");
    let before = b.game.runner.hand.len();
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        next(b, Action::Encounter(run::Choice::JackOut))
    });
    assert_eq!(b.game.runner.hand.len(), before - 1);
}

#[test]
fn a_discount_is_optional_and_applies_after_additional_trash_costs() {
    let mut b = setup(Runner);
    let sync = identity(&mut b, "sync_everything_everywhere");
    b.game.runner.tags = 2;
    b.game.runner.credits = 2;
    assert_eq!(frame(&b, Runner)["runner"]["tagPrice"], 3);
    assert!(next(&b, Action::RemoveTag).is_none());
    b.game.runner.credits = 3;
    exact(&mut b, Action::RemoveTag);
    assert_eq!(b.game.runner.credits, 0);
    act(&mut b, Corp);
    let daily = install(&mut b, "daily_casts", "");
    ability(&mut b, sync, 0);
    finish(&mut b);
    let offers = |b: &Board| {
        b.game
            .actions()
            .into_iter()
            .filter(|a| matches!(a,Action::Trash{uid,..} if *uid==daily))
            .map(|a| (a.clone(), b.game.action_terms(&a).credits.unwrap()))
            .collect::<Vec<_>>()
    };
    let discount = Action::trash(daily);
    let full = Action::Trash {
        uid: daily,
        rate: crate::TrashRate::Full,
    };
    assert_eq!(offers(&b), [(discount.clone(), 0), (full.clone(), 2)]);
    install(&mut b, "wireless_net_pavilion", "");
    assert_eq!(offers(&b), [(discount.clone(), 2), (full.clone(), 4)]);
    for (action, price) in offers(&b) {
        let mut branch = b.game.clone();
        let credits = branch.corp.credits;
        branch.apply(action).unwrap();
        branch.settle().unwrap();
        assert_eq!(branch.corp.credits, credits - price);
        assert!(has(&branch.runner.discard, daily));
    }
    b.game.corp.credits = 2;
    assert_eq!(offers(&b), [(discount.clone(), 2)]);
    b.game.corp.credits = 4;
    ability(&mut b, sync, 0);
    finish(&mut b);
    assert_eq!(offers(&b), [(discount, 4)]);
    assert!(b.game.apply(full).is_err());
}

#[test]
fn neural_net_selects_distinct_hq_cards_after_an_unequal_bid() {
    ruling!(neural_net_distinct_cards);
    let mut b = board(Runner);
    scored(&mut b, Corp, "dedicated_neural_net");
    let first = hand(&mut b, "hedge_fund");
    let second = hand(&mut b, "project_atlas");
    install(&mut b, "hq_interface", "");
    start_run(&mut b, "hq");
    let mut chosen = 0;
    resolve(&mut b, |b, a| {
        if next(b, Action::Bid(0)).is_some() {
            return next(b, Action::Bid(i16::from(b.game.side == Corp)));
        }
        if b.game.side == Corp
            && let Some(i) = card(b, a, second)
        {
            let r = b.game.run.as_ref().unwrap();
            assert!(r.run_effects().hq_selector.is_some());
            chosen += 1;
            if chosen == 1 {
                return Some(card(b, a, first).unwrap());
            }
            assert_eq!(r.run_effects().actual_accesses, 1);
            assert!(card(b, a, first).is_none());
            return Some(i);
        }
        take(b)
    });
    assert!(chosen > 0);
    assert!(has(&b.game.runner.scored, second));
    assert!(has(&b.game.corp.hand, first));
}

#[test]
fn new_construction_uses_a_fresh_remote_and_only_rezzes_at_five() {
    ruling!(new_construction);
    let mut b = board(Corp);
    let source = agenda(&mut b, "new_construction", "new");
    let wall = hand(&mut b, "ice_wall");
    for n in [4, 5] {
        let target = hand(&mut b, "pad_campaign");
        edit(&mut b, source).advancement = n - 1;
        finish(&mut b);
        exact(&mut b, Action::Advance(source));
        resolve(&mut b, |b, a| {
            assert!(card(b, a, wall).is_none());
            card(b, a, target).or_else(|| accept(b))
        });
        assert!(installed(&b, target));
        assert_eq!(piece(&b, target).rezzed, n == 5);
        assert_ne!(site(&b, source), site(&b, target));
    }
    let puppet = scored(&mut b, Corp, "puppet_master");
    emit(&mut b, puppet, crate::Event::SuccessfulRun);
    resolve(&mut b, |b, a| card(b, a, source).or_else(|| accept(b)));
    assert_eq!(piece(&b, source).advancement, 6);
}

#[test]
fn hopper_pays_only_on_the_first_run_and_both_turn_starts_collect_sales() {
    use crate::Event::{OpponentTurnStarted, TurnStarted};
    use trace7_cards::orders::modes::ModeId::Gain;
    let mut b = board(Runner);
    // Keep the three scored agendas active together without ending the game.
    b.game.goal = 8;
    let hopper = scored(&mut b, Corp, "advanced_concept_hopper");
    let bank = b.game.corp.credits;
    for i in 1..=2 {
        start_run(&mut b, "rd");
        resolve(&mut b, |b, _| {
            let option = next(b, Action::CorpChoice(Choice::Mode(Gain)));
            if i == 2 {
                assert!(option.is_none())
            }
            option
        });
        assert_eq!(b.game.corp.credits, bank + 1);
    }
    act(&mut b, Corp);
    let sales = score(&mut b, "corporate_sales_team");
    emit(&mut b, sales, TurnStarted);
    act(&mut b, Runner);
    emit(&mut b, sales, OpponentTurnStarted);
    assert_eq!(piece(&b, sales).credits, 8);
    let vote = counters(&mut b, "voting_machine_initiative", 1);
    assert!(b.game.winner.is_none());
    b.game.runner.clicks = 4;
    emit(&mut b, vote, OpponentTurnStarted);
    boolean(&mut b, true);
    assert!(b.game.winner.is_none());
    assert_eq!(b.game.runner.clicks, 3);
    assert_eq!(piece(&b, vote).agenda, 0);
    assert!(has(&b.game.corp.scored, hopper));
}

#[test]
fn a_temporarily_rezzed_bioroid_can_gain_a_row_and_derezzes_at_turn_end() {
    let mut b = board(Runner);
    let ice = install(&mut b, "heimdall_1_0", "hq");
    install(&mut b, "ichi_1_0", "archives");
    let sensor = counters(&mut b, "sensor_net_activation", 1);
    let k = counters(&mut b, "project_kusanagi", 1);
    b.hold(Corp, "initiation");
    attack(&mut b, "rd");
    let mut granted = false;
    resolve(&mut b, |b, a| {
        if piece(b, ice).rezzed && piece(b, k).agenda == 0 && b.game.prompt.is_none() {
            assert_eq!(run::live_subroutines(&b.game, piece(b, ice)).count(), 4);
            granted = true;
        }
        next(
            b,
            Action::Ability {
                uid: sensor,
                index: 0,
            },
        )
        .or_else(|| card(b, a, ice))
        .or_else(|| next(b, Action::Ability { uid: k, index: 0 }))
    });
    assert!(granted && piece(&b, ice).rezzed);
    pass_turn(&mut b);
    assert!(!piece(&b, ice).rezzed);
}

#[test]
fn profiles_discriminates_between_a_shuffle_stack_search_and_heap_install() {
    let mut b = setup(Runner);
    scored(&mut b, Corp, "personality_profiles");
    let breaker = top(&mut b, "corroder");
    let n = b.game.runner.hand.len();
    b.game.shuffle(Runner);
    settle(&mut b);
    assert_eq!(b.game.runner.hand.len(), n);
    play(&mut b, "special_order");
    resolve(&mut b, |b, a| card(b, a, breaker));
    assert!(has(&b.game.runner.hand, breaker));
    assert_eq!(b.game.runner.hand.len(), n);
    let hardware = discard(&mut b, "access_to_globalsec");
    runner::effect(
        &mut b.game,
        hardware,
        trace7_cards::RunnerEffect::InstallFromHeapFree,
    )
    .unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert!(installed(&b, hardware));
    assert_eq!(b.game.runner.hand.len(), n - 1);
    let program = top(&mut b, "mimic");
    let code = install(&mut b, "self_modifying_code", "");
    b.game.runner.credits = 12;
    ability(&mut b, code, 0);
    resolve(&mut b, |b, a| card(b, a, program));
    assert!(installed(&b, program));
    assert_eq!(b.game.runner.hand.len(), n - 2);
}

#[test]
fn both_grip_losses_resolve_before_a_hostage_adds_the_connection() {
    ruling!(personality_profiles);
    let mut b = board(Runner);
    let first = scored(&mut b, Corp, "personality_profiles");
    scored(&mut b, Corp, "personality_profiles");
    hand(&mut b, "sure_gamble");
    let target = top(&mut b, "kati_jones");
    play(&mut b, "hostage");
    resolve(&mut b, |b, a| {
        if has(&b.game.runner.deck, target) {
            card(b, a, target).or_else(|| card(b, a, first))
        } else {
            mode(a, "decline")
        }
    });
    assert_eq!(ids(&b.game.runner.hand), [target]);
}

#[test]
fn a_vanity_steal_saves_four_points_and_data_farm_expands_only_hq() {
    let mut b = setup(Corp);
    score(&mut b, "remote_data_farm");
    deck_score(&mut b, "vanity_project");
    assert_eq!(b.game.runner.points, 4);
    assert_eq!(b.game.hand_limit(Corp), 7);
    assert_eq!(b.game.hand_limit(Runner), 5);
}

#[test]
fn protein_source_rewards_the_runner_on_either_claim() {
    let mut b = setup(Corp);
    let bank = b.game.runner.credits;
    score(&mut b, "improved_protein_source");
    assert_eq!(b.game.runner.credits, bank + 4);
    deck_score(&mut b, "improved_protein_source");
    assert_eq!(b.game.runner.credits, bank + 8);
}

#[test]
fn crisis_management_needs_a_tag_at_turn_start_but_show_of_force_is_immediate() {
    let mut b = setup(Corp);
    let n = b.game.runner.hand.len();
    scored(&mut b, Corp, "crisis_management");
    b.game
        .scored_reactions(crate::Event::TurnStarted, false)
        .unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.hand.len(), n);
    claim(&mut b, "fly_on_the_wall", 0);
    assert_eq!(b.game.runner.tags, 1);
    b.game
        .scored_reactions(crate::Event::TurnStarted, false)
        .unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.hand.len(), n - 1);
    claim(&mut b, "show_of_force", 0);
    assert_eq!(b.game.runner.hand.len(), n - 3);
}

#[test]
fn an_elective_upgrade_spends_one_click_and_one_counter_only_once_per_turn() {
    let mut b = setup(Corp);
    let source = score(&mut b, "elective_upgrade");
    b.game.corp.clicks = 1;
    ability(&mut b, source, 0);
    assert_eq!((b.game.corp.clicks, piece(&b, source).agenda), (2, 1));
    assert!(
        next(
            &b,
            Action::Ability {
                uid: source,
                index: 0
            }
        )
        .is_none()
    );
}

#[test]
fn a_single_trash_batch_gives_one_additional_tag_and_vitriol_pays_for_both() {
    let mut b = board(Corp);
    let one = live(&mut b, "ice_wall", "rd");
    let two = live(&mut b, "ice_wall", "hq");
    scored(&mut b, Corp, "ar_enhanced_security");
    let vitriol = scored(&mut b, Corp, "escalate_vitriol");
    b.game.runner.tags = 1;
    b.game
        .trash_corp_group(Runner, vec![one, two], true)
        .unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.tags, 2);
    b.game.corp.clicks = 3;
    let bank = b.game.corp.credits;
    ability(&mut b, vitriol, 0);
    assert_eq!((b.game.corp.credits, b.game.corp.clicks), (bank + 2, 2));
}

#[test]
fn monopoly_exempts_virtual_resources_and_the_contract_counts_only_rezzed_bioroids() {
    let mut b = board(Corp);
    scored(&mut b, Corp, "water_monopoly");
    for (name, surcharge) in [("data_leak_reversal", 0), ("kati_jones", 1)] {
        let target = hand(&mut b, name);
        let p = piece(&b, target);
        assert_eq!(
            runner::cost(&b.game, p),
            p.id.card().cost.unwrap() + surcharge
        );
    }
    live(&mut b, "eli_1_0", "rd");
    live(&mut b, "ice_wall", "hq");
    install(&mut b, "eli_1_0", "archives");
    let bank = b.game.corp.credits;
    claim(&mut b, "cfc_excavation_contract", 0);
    assert_eq!(b.game.corp.credits, bank + 2);
}

#[test]
fn only_installed_city_works_deals_damage_on_the_way_to_three_points() {
    for remote in [false, true] {
        let mut b = setup(Runner);
        let n = b.game.runner.hand.len();
        if remote {
            let target = install(&mut b, "city_works_project", "new");
            assert!(piece(&b, target).faceup);
            edit(&mut b, target).advancement = 2;
            let server = site(&b, target);
            start_run(&mut b, &server);
            resolve(&mut b, |b, _| take(b));
            assert!(has(&b.game.runner.scored, target));
        } else {
            deck_score(&mut b, "city_works_project");
        }
        assert_eq!(b.game.runner.points, 3);
        assert_eq!(b.game.runner.hand.len(), if remote { n - 4 } else { n });
    }
}
