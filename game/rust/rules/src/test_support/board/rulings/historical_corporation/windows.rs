use super::*;

#[test]
fn palana_counts_the_first_runner_draw_separately_on_each_turn() {
    ruling!(
        [52],
        "Pālanā counts the first Runner draw separately on each player’s turn"
    );
    let mut b = setup(Runner);
    identity(&mut b, "palana_foods_sustainable_growth");
    let credits = b.game.corp.credits;
    for seat in [Runner, Corp] {
        act(&mut b, seat);
        b.game.serial += 1;
        for _ in 0..2 {
            b.game.draw(Runner, 1).unwrap();
            settle(&mut b);
            resolve(&mut b, |_, _| None);
        }
    }
    assert_eq!(b.game.corp.credits, credits + 2);
}

#[test]
fn one_trace_after_a_mass_trash_has_no_departed_credit_observer_but_hits_per_copy() {
    ruling!(
        [70, 1111],
        "Mass trash deals damage per card but causes only one CTM trace, after Aryabhata leaves play"
    );
    let mut b = setup(Corp);
    identity(&mut b, "nbn_controlling_the_message");
    let hostile = live(&mut b, "hostile_infrastructure", "new");
    let tech = live(&mut b, "aryabhata_tech", "new");
    let credits = b.game.runner.credits;
    let wall = install(&mut b, "ice_wall", "hq");
    b.game.trash_corp_group(Corp, vec![wall], false).unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), 5);
    b.game
        .trash_corp_group(Runner, vec![hostile, tech], true)
        .unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        accept(b)
            .or_else(|| card(b, a, hostile))
            .or_else(|| a.iter().position(|x| x["mode"] == 0))
    });
    assert_eq!(b.game.runner.hand.len(), 3);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(b.game.runner.credits, credits);
}

fn host_virus(b: &mut Board, name: &str, host: Uid, amount: i16) -> Uid {
    let uid = hand(b, name);
    runner::install_free(&mut b.game, uid).unwrap();
    settle(b);
    resolve(b, |b, a| card(b, a, host));
    edit(b, uid).virus = amount;
    uid
}

#[test]
fn payment_weakens_sandburg_before_the_operation_can_restore_it() {
    ruling!(
        [71],
        "Paying for Hedge Fund drops Ice Wall to zero before the income can restore Sandburg"
    );
    let mut b = setup(Corp);
    live(&mut b, "sandburg", "new");
    let wall = live(&mut b, "ice_wall", "rd");
    b.game.corp.credits = 10;
    let parasite = host_virus(&mut b, "parasite", wall, 1);
    assert_eq!(run::strength(&b.game, wall), Some(2));
    play(&mut b, "hedge_fund");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.credits, 14);
    assert!(has(&b.game.corp.discard, wall));
    assert!(has(&b.game.runner.discard, parasite));
}

#[test]
fn observer_and_loyalty_can_choose_corp_installs_but_best_defense_cannot() {
    ruling!(
        [83, 98, 109, 277],
        "Loyalty and Observe can select Corp cards where Best Defense needs a printed Runner install cost"
    );
    let mut b = setup(Corp);
    let wall = install(&mut b, "ice_wall", "rd");
    let pad = install(&mut b, "pad_campaign", "new");
    b.game.successful.push("hq".into());
    let hidden = install(&mut b, "data_leak_reversal", "");
    let neutral = install(&mut b, "kati_jones", "");
    let other = install(&mut b, "professional_contacts", "");
    edit(&mut b, hidden).faceup = false;
    b.game.runner.credits = 2;
    b.game.corp.clicks = 6;
    b.game.runner.tags = 7;
    b.game.corp.credits = 15;
    play(&mut b, "best_defense");
    resolve(&mut b, |b, a| {
        for p in [wall, pad, hidden] {
            assert!(card(b, a, p).is_none());
        }
        card(b, a, other)
    });
    assert!(has(&b.game.runner.discard, other));
    play(&mut b, "enforcing_loyalty");
    resolve(&mut b, |b, a| {
        if let Some(i) = card(b, a, wall) {
            assert!(card(b, a, neutral).is_some());
            return Some(i);
        }
        a.iter().position(|x| x["mode"] == 0)
    });
    assert!(has(&b.game.corp.discard, wall));
    play(&mut b, "observe_and_destroy");
    resolve(&mut b, |b, a| card(b, a, pad));
    assert!(has(&b.game.corp.discard, pad));
}

#[test]
fn hatchet_job_returns_facedown_virtual_cards_but_cannot_cross_ownership() {
    ruling!(
        [84],
        "Hatchet Job returns a facedown Virtual card but cannot cross ownership"
    );
    let mut b = setup(Corp);
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.successful.push("hq".into());
    let hidden = install(&mut b, "data_leak_reversal", "");
    install(&mut b, "professional_contacts", "");
    edit(&mut b, hidden).faceup = false;
    play(&mut b, "hatchet_job");
    resolve(&mut b, |b, a| {
        assert!(card(b, a, wall).is_none());
        card(b, a, hidden).or_else(|| a.iter().position(|x| x["mode"] == 0))
    });
    assert!(has(&b.game.runner.hand, hidden));
}

#[test]
fn operations_without_explicit_target_requirements_can_be_played_for_no_effect() {
    ruling!(
        [85, 86, 88, 94, 197, 343],
        "No targets are needed to play a card unless explicitly required"
    );
    let mut b = setup(Corp);
    b.game.corp.discard.append(&mut b.game.corp.hand);
    b.game.corp.discard.append(&mut b.game.corp.deck);
    b.game.corp.clicks = 6;
    let report = hand(&mut b, "special_report");
    assert!(playable(&b, report));
    let ice = top(&mut b, "ice_wall");
    assert!(playable(&b, report));
    play_copy(&mut b, report);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.deck[0].uid, ice);
    let election = hand(&mut b, "election_day");
    assert!(!playable(&b, election));
    let liquid = hand(&mut b, "liquidation");
    assert!(playable(&b, election) && playable(&b, liquid));
    b.game.runner.credits = 6;
    let collapse = play(&mut b, "financial_collapse");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.credits, 6);
    assert!(has(&b.game.corp.discard, collapse));
    let divert = hand(&mut b, "divert_power");
    assert!(playable(&b, divert));
    let wall = live(&mut b, "ice_wall", "rd");
    for op in [divert, liquid] {
        play_copy(&mut b, op);
        resolve(&mut b, |_, _| None);
        assert!(piece(&b, wall).rezzed);
    }
    let target = discard(&mut b, "sure_gamble");
    play(&mut b, "ark_lockdown");
    exact(&mut b, Action::Name(id("daily_casts").unwrap()));
    assert!(has(&b.game.runner.discard, target));
}

#[test]
fn nasx_accepts_income_even_when_the_cost_emptied_the_pool() {
    ruling!(
        [120],
        "NASX accepts money from an operation whose cost emptied the pool"
    );
    let mut b = setup(Corp);
    let bank = live(&mut b, "nasx", "new");
    b.game.corp.credits = 5;
    play(&mut b, "hedge_fund");
    resolve(&mut b, |b, a| {
        a.iter()
            .position(|x| x["mode"] == 1 || x["amountOffer"]["value"] == 1)
            .or_else(|| accept(b))
    });
    assert_eq!(piece(&b, bank).power, 1);
    assert_eq!(b.game.corp.credits, 8);
}

#[test]
fn whampoa_can_pay_with_its_only_recovery_target() {
    ruling!(
        [247],
        "Whampoa pays with the card it recovers even with empty Archives"
    );
    let mut b = table();
    let whampoa = live(&mut b, "whampoa_reclamation", "new");
    let cost = hand(&mut b, "hedge_fund");
    roots::start(&mut b);
    assert!(b.game.corp.discard.is_empty());
    roots::activate(&mut b, whampoa);
    resolve(&mut b, |b, a| card(b, a, cost));
    assert_eq!(b.game.corp.deck.last().unwrap().uid, cost);
}

#[test]
fn ice_trashed_at_encounter_retains_its_effective_advancement_and_unbroken_rows() {
    ruling!(
        [87, 108],
        "Trash during encounter retains advancement and unbroken rows even for variable ice"
    );
    for name in ["hive", "komainu"] {
        let mut b = setup(Corp);
        identity(&mut b, "weyland_consortium_builder_of_nations");
        let slee = live(&mut b, "chief_slee", "new");
        let ice = live(&mut b, name, "rd");
        if name == "hive" {
            scored(&mut b, Corp, "project_beale");
            b.game.corp.points = 2;
            edit(&mut b, ice).advancement = 1;
        } else {
            live(&mut b, "satellite_grid", "rd");
        }
        host_virus(&mut b, "chisel", ice, 10);
        start_run(&mut b, "rd");

        resolve(&mut b, |_, _| None);
        assert!(has(&b.game.corp.discard, ice));
        assert_eq!(b.game.runner.hand.len(), 4);
        assert_eq!(piece(&b, slee).power, if name == "hive" { 3 } else { 5 });
    }
}

#[test]
fn chisel_destruction_leaves_architects_unused_for_the_next_real_pass() {
    ruling!(
        [106],
        "Chisel destroys a bioroid without consuming Architects of Tomorrow"
    );
    let mut b = setup(Runner);
    identity(&mut b, "haas_bioroid_architects_of_tomorrow");
    let eli = live(&mut b, "eli_1_0", "rd");
    host_virus(&mut b, "chisel", eli, 4);
    let target = install(&mut b, "eli_1_0", "hq");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, eli));
    assert!(!piece(&b, target).rezzed);
    live(&mut b, "eli_1_0", "rd");
    let event = discard(&mut b, "inside_job");
    run::start(&mut b.game, "rd", Some(event), crate::cards::Run::ANY).unwrap();
    b.game.settle().unwrap();
    resolve(&mut b, |b, a| {
        card(b, a, target)
            .or_else(|| {
                b.game
                    .actions()
                    .iter()
                    .position(|v| matches!(v, Action::Encounter(run::Choice::BypassPower)))
            })
            .or_else(|| accept(b))
    });
    assert!(piece(&b, target).rezzed);
}

#[test]
fn the_active_players_priority_orders_damage_reactions_once_per_batch() {
    ruling!(
        [97],
        "Active player resolves Potential Unleashed or I’ve Had Worse first, once per damage batch"
    );
    for active in [Corp, Runner] {
        let mut b = setup(active);
        let source = identity(&mut b, "jinteki_potential_unleashed");
        b.game.runner.hand.clear();
        hand(&mut b, "ive_had_worse");
        hand(&mut b, "sure_gamble");
        let stack = ids(&b.game.runner.deck);
        b.game.start_card(source);
        b.game.damage(2, DamageType::Net).unwrap();
        settle(&mut b);
        resolve(&mut b, |_, _| None);
        assert_eq!(b.game.runner.hand.len(), 3);
        assert!(has(
            &b.game.runner.discard,
            stack[if active == Corp { 0 } else { 3 }]
        ));
        assert_eq!(b.game.runner.deck[0].uid, stack[4]);
    }
}

#[test]
fn unpaid_and_declined_event_runs_preserve_the_first_run_charge() {
    ruling!(
        [99, 1381],
        "Declining an event run’s extra cost keeps the first-run tax live"
    );
    let mut b = setup(Corp);
    play(&mut b, "service_outage");
    finish(&mut b);
    act(&mut b, Runner);
    let event = hand(&mut b, "the_makers_eye");
    b.game.bad_pub = 1;
    for (funds, accept) in [(0, false), (5, false), (5, true)] {
        b.game.runner.credits = funds;
        run::start(&mut b.game, "rd", Some(event), crate::cards::Run::ANY).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, _| {
            b.game
                .actions()
                .iter()
                .position(|a| *a == Action::Runner(runner::Choice::Confirm(accept)))
        });
        assert_eq!(b.game.ran.is_empty(), !accept);
        assert_eq!(b.game.runner.credits, funds - i16::from(accept));
    }
}

#[test]
fn door_to_door_distinguishes_failed_trace_first_tag_and_subsequent_damage() {
    ruling!(
        [100],
        "Door to Door gives a tag only on success against an untagged Runner"
    );
    let mut b = setup(Corp);
    let current = play(&mut b, "door_to_door");
    finish(&mut b);
    act(&mut b, Runner);
    for (response, tags, cards) in [(2, 0, 5), (0, 1, 5), (0, 1, 4)] {
        b.game
            .trigger(current, crate::Event::OpponentTurnStarted)
            .unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            bid(a, if b.game.side == Runner { response } else { 0 })
        });
        assert_eq!(b.game.runner.tags, tags);
        assert_eq!(b.game.runner.hand.len(), cards);
    }
}

#[test]
fn mti_can_replace_ice_and_trigger_lynn_at_both_approaches() {
    ruling!(
        [327],
        "Mti may trash existing ice and trigger K. P. Lynn twice"
    );
    let mut b = setup(Runner);
    let mti = identity(&mut b, "mti_mwekundu_life_improved");
    let wall = install(&mut b, "ice_wall", "rd");
    live(&mut b, "k_p_lynn", "rd");
    let next = hand(&mut b, "ice_wall");
    start_run(&mut b, "rd");
    let mut installs = 0;
    let mut replaced = false;
    let mut jack_out = false;
    resolve(&mut b, |b, a| {
        if b.game.side == Corp {
            if let Some(plan) = &b.game.replacement {
                // Board restores each decision before answering. The chosen
                // installation and the unused jack-out must survive separately.
                assert_eq!(plan.uid, next);
                assert_eq!(plan.server, "rd");
                assert_eq!(piece(b, mti).used, Some(b.game.serial));
                replaced = true;
            }
            if b.game.prompt.is_some_and(|p| p.source == mti) {
                installs += 1;
            }
            card(b, a, next)
                .or_else(|| card(b, a, wall))
                .or_else(|| accept(b))
        } else {
            if b.game.prompt.is_some_and(|p| p.source == mti) {
                assert!(replaced);
                assert_eq!(site(b, next), "rd");
                assert!(has(&b.game.corp.discard, wall));
                jack_out = true;
                return pass(a);
            }
            accept(b).or_else(|| {
                b.game
                    .actions()
                    .iter()
                    .position(|a| matches!(a, Action::Encounter(run::Choice::TakeTags(_))))
            })
        }
    });
    assert_eq!(installs, 1);
    assert!(replaced && jack_out);
    assert_eq!(site(&b, next), "rd");
    assert!(has(&b.game.corp.discard, wall));
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn resolving_aryabhata_before_virgo_can_leave_city_hall_unaffordable() {
    ruling!(
        [178],
        "The Corp orders Virgo and Aryabhata, so City Hall may have too few credits"
    );
    for drain in [true, false] {
        let mut b = setup(Runner);
        let tech = live(&mut b, "aryabhata_tech", "new");
        let ice = live(&mut b, "virgo", "rd");
        let hall = install(&mut b, "new_angeles_city_hall", "");
        b.game.runner.credits = 2;
        start_run(&mut b, "rd");

        resolve(&mut b, |b, a| {
            if card(b, a, tech).is_some() {
                return card(b, a, if drain { tech } else { ice });
            }
            if b.game.prompt.is_some_and(|p| p.source == hall) {
                return b
                    .game
                    .actions()
                    .iter()
                    .position(|v| matches!(v, Action::Runner(runner::Choice::Amount(1))))
                    .or_else(|| accept(b));
            }
            bid(a, 0)
        });
        assert_eq!(b.game.runner.tags, u16::from(drain));
        assert_eq!(b.game.runner.credits, i16::from(drain));
    }
}

#[test]
fn fumiko_opens_prevention_while_caprices_run_is_still_live() {
    ruling!(
        [107],
        "Fumiko opens the damage prevention window before Caprice ends the run"
    );
    let mut b = setup(Runner);
    live(&mut b, "fumiko_yamamori", "new");
    live(&mut b, "caprice_nisei", "rd");
    install(&mut b, "plascrete_carapace", "");
    let mut before = false;
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        if b.game.prevention.is_some() {
            before = b.game.run.is_some();
        }
        bid(a, if b.game.side == Corp { 1 } else { 0 })
    });
    assert!(before);
    assert!(b.game.run.is_none() && b.game.successful.is_empty());
}

#[test]
fn hellion_checks_actual_access_trash_and_can_force_corp_self_trash() {
    ruling!(
        [95],
        "Slums and later trash do not enable Hellion, whose trace can force Corp self-trash"
    );
    let mut b = setup(Runner);
    let slums = install(&mut b, "salsette_slums", "");
    let first = top(&mut b, "pad_campaign");
    b.game.runner.credits = 16;
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| {
        a.iter().position(|v| v["accessSource"] == "salsette_slums")
    });
    assert!(has(&b.game.corp.removed, first));
    let pad = install(&mut b, "pad_campaign", "new");
    let site = site(&b, pad);
    start_run(&mut b, &site);
    resolve(&mut b, |_, _| None);
    b.game.trash_by(Runner, pad).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner_state.access_trash, None);
    let trash = top(&mut b, "pad_campaign");
    start_run(&mut b, "rd");
    resolve(&mut b, |_, a| a.iter().position(|v| v["access"] == "trash"));
    assert!(has(&b.game.corp.discard, trash));
    assert_eq!(b.game.runner_state.access_trash, Some(b.game.serial));
    b.game.serial += 1;
    act(&mut b, Corp);
    let wall = install(&mut b, "ice_wall", "rd");
    play(&mut b, "hellion_beta_test");
    resolve(&mut b, |b, a| {
        bid(a, 0)
            .or_else(|| card(b, a, slums))
            .or_else(|| card(b, a, wall))
    });
    assert!(has(&b.game.runner.discard, slums));
    assert!(has(&b.game.corp.discard, wall));
}

#[test]
fn tennin_and_pad_factory_advance_runner_installs_but_never_an_identity_or_hand_card() {
    ruling!(
        [137, 1119],
        "Tennin and PAD Factory place counters even on Runner cards, never on an identity"
    );
    let mut b = table();
    let who = identity(&mut b, "tennin_institute_the_secrets_within");
    let pad = live(&mut b, "pad_factory", "new");
    let target = install(&mut b, "kati_jones", "");
    let pick = |b: &Board, a: &[Value]| {
        assert!(card(b, a, who).is_none() && card(b, a, b.game.corp.hand[0].uid).is_none());
        card(b, a, target)
    };
    act(&mut b, Corp);
    b.game.corp.clicks = 2;
    turn_start(&mut b);
    resolve(&mut b, pick);
    roots::activate(&mut b, pad);
    resolve(&mut b, pick);
    assert_eq!(piece(&b, target).advancement, 2);
}

#[test]
fn product_recall_uses_the_modified_genomics_trash_price() {
    ruling!(
        [138],
        "Product Recall receives the modified Industrial Genomics trash price"
    );
    let mut b = setup(Corp);
    identity(&mut b, "industrial_genomics_growing_solutions");
    let pad = live(&mut b, "pad_campaign", "new");
    let trash = piece(&b, pad).id.card().trash.unwrap();
    let ice = roots::archived(&mut b, "ice_wall");
    edit(&mut b, ice).faceup = false;
    play(&mut b, "product_recall");
    resolve(&mut b, |b, a| card(b, a, pad));
    assert_eq!(b.game.corp.credits, 5 + trash + 1);
}

#[test]
fn installing_first_prevents_raman_rai_swapping_the_newly_drawn_agenda() {
    ruling!(
        [139],
        "Political Dealings sees a swapped agenda, while installing first prevents a swap"
    );
    for swap in [true, false] {
        let mut b = setup(Corp);
        let deal = live(&mut b, "political_dealings", "new");
        let rai = live(&mut b, "raman_rai", "new");
        let draw = top(&mut b, "project_beale");
        let archived = roots::archived(&mut b, "hostile_takeover");
        b.game.draw(Corp, 1).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            card(b, a, if swap { rai } else { deal })
                .or_else(|| card(b, a, archived))
                .or_else(|| accept(b))
                .or_else(|| a.iter().position(|v| v["server"] == "new"))
        });
        let (installed, discarded) = if swap {
            (archived, draw)
        } else {
            (draw, archived)
        };
        assert!(super::installed(&b, installed));
        assert!(has(&b.game.corp.discard, discarded));
    }
}

#[test]
fn public_agendas_cannot_host_transparency_and_ignore_placement_and_transfer() {
    ruling!(
        [149, 157, 260],
        "Public agendas do not trigger on placement or transfer and cannot host Transparency"
    );
    let mut b = table();
    let co = live(&mut b, "mumbad_construction_co", "new");
    let arc = live(&mut b, "haas_arcology_ai", "new");
    let agenda = install(&mut b, "oaktown_renovation", "new");
    roots::start(&mut b);
    let ti = hand(&mut b, "transparency_initiative");
    assert!(!playable(&b, ti));
    assert!(piece(&b, ti).host.is_none());
    edit(&mut b, co).advancement = 1;
    b.game.corp.credits = 10;
    for target in [agenda, arc] {
        play(&mut b, "dedication_ceremony");
        resolve(&mut b, |b, a| card(b, a, target));
    }
    roots::activate(&mut b, co);
    resolve(&mut b, |b, a| card(b, a, agenda));
    assert_eq!(
        b.game.corp.credits,
        8 - 2 * id("dedication_ceremony").unwrap().card().cost.unwrap()
    );
    assert_eq!(piece(&b, agenda).advancement, 4);
    assert_eq!(piece(&b, arc).advancement, 3);
}

#[test]
fn fast_track_adds_without_drawing_and_new_installs_are_excluded_from_daily_business_show() {
    ruling!(
        [169, 1097],
        "Fast Track adds without drawing, and installed draws cannot be put back by Daily Business Show"
    );
    for both in [false, true] {
        let mut b = setup(Corp);
        let deals = live(&mut b, "political_dealings", "new");
        let target = top(&mut b, "hostile_takeover");
        play(&mut b, "fast_track");
        resolve(&mut b, |b, a| card(b, a, target).or_else(|| accept(b)));
        assert!(has(&b.game.corp.hand, target));
        live(&mut b, "daily_business_show", "new");
        b.game.serial += 1;
        let second = top(&mut b, if both { "project_beale" } else { "ice_wall" });
        let first = top(&mut b, "hostile_takeover");
        b.game.draw(Corp, 1).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            card(b, a, deals)
                .or_else(|| accept(b))
                .or_else(|| a.iter().position(|v| v["server"] == "new"))
        });
        assert!(installed(&b, first));
        if both {
            assert!(installed(&b, second));
        } else {
            assert_eq!(b.game.corp.deck.last().unwrap().uid, second);
        }
    }
}
