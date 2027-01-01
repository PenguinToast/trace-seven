//! Historical Runner deck interactions, covering tests/engine/historicalRunner.
use super::{liberation::remote, resources::site, vantage::top, *};
use crate::{pay, prevention::After};
use trace7_cards::behavior::Damage::{self, Meat, Net};

fn setup() -> Game {
    let mut g = table();
    g.serial = 7;
    grip(&mut g, 5);
    for print in ["hedge_fund", "sure_gamble"] {
        for _ in 0..4 {
            let p = g.create_copy(id(print).unwrap()).unwrap();
            g.player_mut(p.id.card().side).deck.push(p);
        }
    }
    g
}
fn ready(g: &mut Game) {
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
}
fn offer(g: &Game, p: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..}|Action::Install{uid,..} if *uid==p))
}
fn commit(g: &mut Game, p: Uid) {
    ready(g);
    let a = offer(g, p).unwrap_or_else(|| {
        panic!(
            "missing action on {} among {:?}",
            piece(g, p).id.name(),
            g.actions()
        )
    });
    g.apply(a).unwrap();
}
fn yes(m: &[Action]) -> Option<Action> {
    prefer(m, Answer(true)).or_else(|| prefer(m, Action::Runner(runner::Choice::Confirm(true))))
}
fn amount(g: &Game, m: &[Action], n: i16) -> Option<Action> {
    prefer(m, Action::Runner(runner::Choice::Amount(n)))
        .or_else(|| m.iter().find(|a| view::action(g, a)["mode"] == n).cloned())
}
fn hit(g: &mut Game, kind: Damage, n: usize) {
    g.offer_damage(None, n, kind, After::Continue).unwrap();
}

#[test]
fn noise_mills_as_grimoire_supplies_the_counter_that_destroys_parasites_host() {
    let mut g = setup();
    g.runner.identity.id = id("noise_hacker_extraordinaire").unwrap();
    rig(&mut g, "grimoire");
    let bank = rig(&mut g, "cyberfeeder");
    let ice = put(&mut g, "ice_wall", "hq");
    let p = add(&mut g, "parasite");
    assert!(offer(&g, p).is_none());
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    let top = g.corp.deck[0].uid;
    assert_eq!(pay::install(&g, piece(&g, p).id), g.runner.credits + 1);
    commit(&mut g, p);
    play(&mut g, |g, m| target(g, m, ice));
    assert_eq!(piece(&g, bank).credits, 0);
    assert!(has(&g.corp.discard, top));
    assert!(has(&g.corp.discard, ice));
    assert!(has(&g.runner.discard, p));
}

#[test]
fn djinn_caps_memory_then_deja_vu_recovers_both_lost_viruses() {
    let mut g = setup();
    let djinn = rig(&mut g, "djinn");
    let medium = top(&mut g, "medium");
    activate(&mut g, djinn);
    play(&mut g, |g, m| target(g, m, medium));
    assert!(has(&g.runner.hand, medium));
    let sucker = add(&mut g, "datasucker");
    let opus = add(&mut g, "magnum_opus");
    for p in [medium, sucker, opus] {
        runner::install_free(&mut g, p).unwrap();
        play(&mut g, |_, m| {
            prefer(m, Action::Runner(runner::Choice::Host(djinn)))
                .or_else(|| prefer(m, Action::Runner(runner::Choice::Keep)))
        });
    }
    for p in [medium, sucker] {
        assert_eq!(piece(&g, p).host, Some(djinn));
    }
    assert_eq!(piece(&g, opus).host, None);
    assert_eq!(runner::memory(&g), 3);
    g.trash_by(Runner, djinn).unwrap();
    settle(&mut g);
    cast(&mut g, "deja_vu");
    play(&mut g, |g, m| {
        target(g, m, medium).or_else(|| target(g, m, sucker))
    });
    assert!(has(&g.runner.hand, medium));
    assert!(has(&g.runner.hand, sucker));
    assert_eq!(runner::memory(&g), 2);
}

#[test]
fn kate_and_modded_stack_discounts_and_tinkering_grants_a_turn_long_subtype() {
    let mut g = setup();
    g.runner.identity.id = id("kate_mac_mccaffrey_digital_tinker").unwrap();
    let blade = top(&mut g, "gordian_blade");
    let touch = add(&mut g, "the_personal_touch");
    assert!(offer(&g, touch).is_none());
    cast(&mut g, "special_order");
    play(&mut g, |g, m| target(g, m, blade));
    assert!(has(&g.runner.hand, blade));
    let n = g.runner.credits;
    cast(&mut g, "modded");
    play(&mut g, |g, m| target(g, m, blade));
    assert_eq!(g.runner.credits, n);
    assert_eq!(
        runner::cost(&g, piece(&g, touch)),
        piece(&g, touch).id.card().cost.unwrap()
    );
    commit(&mut g, touch);
    play(&mut g, |g, m| target(g, m, blade));
    assert_eq!(piece(&g, touch).host, Some(blade));
    assert_eq!(
        run::strength(&g, blade),
        Some(piece(&g, blade).id.card().strength.unwrap() + 1)
    );
    rig(&mut g, "the_toolbox");
    assert_eq!(pay::ability(&g, blade), g.runner.credits + 2);
    let wall = put(&mut g, "ice_wall", "hq");
    cast(&mut g, "tinkering");
    play(&mut g, |g, m| target(g, m, wall));
    g.rez(wall, 0).unwrap();
    settle(&mut g);
    assert!(g.ice_has_type(piece(&g, wall), "code gate"));
    g.begin_turn(Corp).unwrap();
    assert!(!g.ice_has_type(piece(&g, wall), "code gate"));
}

#[test]
fn siphon_drains_only_available_credits_pays_gabriel_and_allows_decoy() {
    let mut g = setup();
    g.runner.identity.id = id("gabriel_santiago_consummate_professional").unwrap();
    rig(&mut g, "desperado");
    let decoy = rig(&mut g, "decoy");
    g.corp.credits = 3;
    cast(&mut g, "account_siphon");
    drive(&mut g, done, |g, m| amount(g, m, 3).or_else(|| yes(m)));
    assert_eq!(
        (g.runner.credits, g.corp.credits, g.runner.tags),
        (39, 0, 1)
    );
    assert!(has(&g.runner.discard, decoy));
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn sneakdoor_declares_success_on_hq_even_behind_the_hq_ice() {
    let mut g = setup();
    g.runner.identity.id = id("gabriel_santiago_consummate_professional").unwrap();
    rez(&mut g, "ice_wall", "hq");
    let sneak = rig(&mut g, "sneakdoor_beta");
    let agent = rig(&mut g, "nerve_agent");
    rig(&mut g, "hq_interface");
    activate(&mut g, sneak);
    pass(&mut g);
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    assert_eq!(g.this_turn.breached, ["hq"]);
    assert_eq!(piece(&g, agent).virus, 1);
    assert_eq!(g.runner.credits, 32);
}

#[test]
fn makers_eye_combines_with_interface_and_medium_without_spending_counters() {
    let mut g = setup();
    let medium = rig(&mut g, "medium");
    g.piece_mut(medium).unwrap().virus = 2;
    rig(&mut g, "r_d_interface");
    g.begin_recording();
    cast(&mut g, "the_makers_eye");
    drive(&mut g, done, |g, m| amount(g, m, 2));
    assert_eq!(piece(&g, medium).virus, 3);
    assert_eq!(access_count(&g), 6);
}

#[test]
fn net_shield_applies_once_and_crash_space_pays_for_removal_then_prevents_meat_damage() {
    let mut g = setup();
    rig(&mut g, "net_shield");
    let crash = rig(&mut g, "crash_space");
    g.runner.credits = 1;
    let n = g.runner.hand.len();
    hit(&mut g, Net, 2);
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.runner.hand.len(), n - 1);
    g.runner.credits += 1;
    hit(&mut g, Net, 1);
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.runner.hand.len(), n - 2);
    assert_eq!(pay::remove_tag(&g), 3);
    pay::pay_remove_tag(&mut g, 2).unwrap();
    assert_eq!(g.runner.credits, 1);
    hit(&mut g, Meat, 3);
    play(&mut g, |g, m| {
        amount(g, m, 3)
            .or_else(|| yes(m))
            .or_else(|| m.last().cloned())
    });
    assert!(has(&g.runner.discard, crash));
    assert_eq!(g.runner.hand.len(), n - 2);
}

#[test]
fn rabbit_hole_and_memory_hardware_enable_link_based_income() {
    let mut g = setup();
    g.runner.identity.id = id("chaos_theory_wunderkind").unwrap();
    for print in ["dyson_mem_chip", "akamatsu_mem_chip", "access_to_globalsec"] {
        rig(&mut g, print);
    }
    let second = top(&mut g, "rabbit_hole");
    let first = add(&mut g, "rabbit_hole");
    commit(&mut g, first);
    play(&mut g, |g, m| target(g, m, second).or_else(|| yes(m)));
    assert_eq!(runner::link(&g), 4);
    assert_eq!(runner::max_memory(&g), 7);
    let underworld = rig(&mut g, "underworld_contact");
    let before = g.runner.credits;
    g.trigger(underworld, Event::TurnStarted).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 1);
}

#[test]
fn carver_only_applies_during_encounter_and_inside_job_only_bypasses_the_first_wall() {
    let mut g = setup();
    rig(&mut g, "ice_carver");
    let wall = rez(&mut g, "ice_wall", "hq");
    assert_eq!(run::strength(&g, wall), Some(1));
    encounter(&mut g, wall);
    assert_eq!(run::strength(&g, wall), Some(0));
    pass(&mut g);
    assert_eq!(run::strength(&g, wall), Some(1));
    cast(&mut g, "inside_job");
    drive(&mut g, done, |_, m| site(m, "hq"));
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    rez(&mut g, "ice_wall", "hq");
    cast(&mut g, "inside_job");
    drive(&mut g, done, |_, m| site(m, "hq"));
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
}

#[test]
fn constructs_can_protect_two_in_a_batch_but_cannot_prevent_aesops_cost() {
    let mut g = setup();
    let [first, second] = [(); 2].map(|_| rig(&mut g, "sacrificial_construct"));
    let program = rig(&mut g, "magnum_opus");
    let hw = rig(&mut g, "akamatsu_mem_chip");
    let decoy = rig(&mut g, "decoy");
    runner::protect::Batch::selected(&g, Corp, vec![program, hw, decoy])
        .offer(&mut g)
        .unwrap();
    play(&mut g, |g, m| {
        target(g, m, first)
            .or_else(|| target(g, m, program))
            .or_else(|| target(g, m, hw))
    });
    for p in [first, second, decoy] {
        assert!(has(&g.runner.discard, p));
    }
    for p in [program, hw] {
        assert!(has(&g.rig, p));
    }
    let third = rig(&mut g, "sacrificial_construct");
    let shop = rig(&mut g, "aesops_pawnshop");
    let before = g.runner.credits;
    g.trigger(shop, Event::TurnStarted).unwrap();
    play(&mut g, |g, m| target(g, m, program));
    assert!(has(&g.runner.discard, program));
    assert!(has(&g.rig, third));
    assert_eq!(g.runner.credits, before + 3);
}

#[test]
fn bank_job_replaces_each_breach_and_trashes_only_when_empty() {
    let mut g = setup();
    let bank = rig(&mut g, "bank_job");
    let asset = put(&mut g, "pad_campaign", "new");
    let server = remote(&g, asset);
    for n in [3, 5] {
        approach(&mut g, &server);
        drive(&mut g, done, |g, m| amount(g, m, n));
        assert_eq!(has(&g.rig, bank), n == 3);
    }
    assert!(g.this_turn.breached.is_empty());
    assert_eq!(g.runner.credits, 38);
    assert!(has(&g.runner.discard, bank));
}

#[test]
fn stimhack_funds_trash_then_expires_and_demolition_can_trash_operations() {
    let mut g = setup();
    for (event, print) in [
        ("stimhack", "pad_campaign"),
        ("demolition_run", "hedge_fund"),
    ] {
        let p = top(&mut g, print);
        cast(&mut g, event);
        drive(&mut g, done, |g, m| {
            site(m, "rd").or_else(|| {
                m.iter()
                    .find(|a| view::action(g, a)["access"] == "trash")
                    .cloned()
            })
        });
        assert!(has(&g.corp.discard, p));
        if event == "stimhack" {
            assert_eq!(g.runner.core, 1);
            assert_eq!(g.runner.credits, 30);
            assert_eq!(pay::trash(&g), 30);
        }
    }
}

#[test]
fn exposing_then_forcing_a_rez_and_shutdown_leaves_ice_visible() {
    let mut g = setup();
    let wall = put(&mut g, "ice_wall", "hq");
    rig(&mut g, "xanadu");
    let decoder = rig(&mut g, "lemuria_codecracker");
    let shut = add(&mut g, "emergency_shutdown");
    assert!(offer(&g, shut).is_none());
    approach(&mut g, "hq");
    pass(&mut g);
    activate(&mut g, decoder);
    settle(&mut g);
    assert!(piece(&g, wall).runner_seen);
    let before = g.corp.credits;
    cast(&mut g, "forged_activation_orders");
    play(&mut g, |_, m| yes(m));
    assert!(piece(&g, wall).rezzed);
    assert_eq!(g.corp.credits, before - 2);
    commit(&mut g, shut);
    settle(&mut g);
    assert!(!piece(&g, wall).rezzed);
    g.corp.credits = 0;
    cast(&mut g, "forged_activation_orders");
    settle(&mut g);
    assert!(has(&g.corp.discard, wall));
}

#[test]
fn data_dealer_forfeits_without_triggering_the_corps_forfeit_income() {
    let mut g = setup();
    let agenda = g.create_copy(id("greenmail").unwrap()).unwrap();
    let uid = agenda.uid;
    g.add_to_score_area(agenda, Runner, false).unwrap();
    let dealer = rig(&mut g, "data_dealer");
    let corp = g.corp.credits;
    activate(&mut g, dealer);
    settle(&mut g);
    assert!(g.runner.scored.is_empty());
    assert!(has(&g.corp.removed, uid));
    assert_eq!(g.runner.credits, 39);
    assert_eq!(g.corp.credits, corp);
}

#[test]
fn historical_income_includes_restricted_recurring_funds_and_finite_cashouts() {
    let mut g = setup();
    rig(&mut g, "inside_man");
    rig(&mut g, "scrubber");
    let chip = add(&mut g, "akamatsu_mem_chip");
    assert_eq!(pay::install(&g, piece(&g, chip).id), 32);
    assert_eq!(pay::trash(&g), 32);
    assert_eq!(pay::ordinary(&g), 30);
    cast(&mut g, "easy_mark");
    settle(&mut g);
    cast(&mut g, "infiltration");
    settle(&mut g);
    let opus = rig(&mut g, "magnum_opus");
    activate(&mut g, opus);
    settle(&mut g);
    for (print, n) in [("armitage_codebusting", 6), ("liberated_account", 4)] {
        let p = rig(&mut g, print);
        g.runner.clicks = n;
        for _ in 0..n {
            activate(&mut g, p);
            settle(&mut g);
        }
        assert!(has(&g.runner.discard, p));
    }
    assert_eq!(g.runner.credits, 65);
}

#[test]
fn draw_events_and_wyldside_use_normal_draw_and_click_rules() {
    let mut g = setup();
    rig(&mut g, "public_sympathy");
    let wyldside = rig(&mut g, "wyldside");
    let before = g.runner.hand.len();
    for card in ["diesel", "quality_time"] {
        cast(&mut g, card);
        settle(&mut g);
    }
    let clicks = g.runner.clicks;
    g.trigger(wyldside, Event::TurnStarted).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.clicks, clicks - 1);
    assert_eq!(g.runner.hand.len(), before + 10);
    assert_eq!(g.hand_limit(Runner), 7);
}

#[test]
fn restoring_a_suspended_trash_interrupt_keeps_the_menu_and_permits_both_answers() {
    let mut g = setup();
    let protect = rig(&mut g, "sacrificial_construct");
    let program = rig(&mut g, "magnum_opus");
    rez(&mut g, "rototurret", "hq");
    ready(&mut g);
    g.apply(Action::Run("hq".to_owned())).unwrap();
    let mut n = 0;
    drive(
        &mut g,
        |g| matches!(g.runner_pending, Some(runner::Pending::Protection(_))),
        |g, m| {
            n += 1;
            assert!(n < 30);
            target(g, m, program)
        },
    );
    let mut restored = super::super::ice_rows::restore(&g);
    assert_eq!(
        view::view(&g, Runner, &g.actions()),
        view::view(&restored, Runner, &restored.actions())
    );
    g.apply(Action::Runner(runner::Choice::Pick(program)))
        .unwrap();
    restored
        .apply(Action::Runner(runner::Choice::Pass))
        .unwrap();
    assert!(has(&g.runner.discard, protect));
    assert!(has(&g.rig, program));
    assert!(has(&restored.runner.discard, program));
    assert!(has(&restored.rig, protect));
}

#[test]
fn whizzard_refreshes_only_trash_credits_while_pheromones_funds_hq_runs() {
    let mut g = setup();
    g.runner.identity.id = id("whizzard_master_gamer").unwrap();
    let scent = rig(&mut g, "pheromones");
    approach(&mut g, "hq");
    pass(&mut g);
    g.begin_turn(Runner).unwrap();
    drive(&mut g, done, |_, _| None);
    assert_eq!(g.runner.identity.credits, 3);
    assert_eq!(pay::trash(&g), g.runner.credits + 3);
    assert_eq!(piece(&g, scent).credits, 1);
    approach(&mut g, "hq");
    assert_eq!(pay::ordinary(&g), g.runner.credits + 1);
}

#[test]
fn personal_workshop_releases_onto_dinosaurus_and_helpful_ai_strength_expires() {
    let mut g = setup();
    let shop = rig(&mut g, "personal_workshop");
    let dino = rig(&mut g, "dinosaurus");
    let ai = rig(&mut g, "the_helpful_ai");
    let breaker = add(&mut g, "corroder");
    activate(&mut g, shop);
    play(&mut g, |g, m| target(g, m, breaker));
    assert_eq!(piece(&g, breaker).host, Some(shop));
    assert_eq!(piece(&g, breaker).power, 2);
    g.trigger(shop, Event::TurnStarted).unwrap();
    play(&mut g, |g, m| target(g, m, breaker));
    ready(&mut g);
    g.combined = true;
    g.apply(Action::Ability {
        uid: shop,
        index: 1,
    })
    .unwrap();
    play(&mut g, |g, m| {
        target(g, m, dino).or_else(|| target(g, m, breaker))
    });
    assert_eq!(g.runner.credits, 29);
    assert_eq!(piece(&g, breaker).host, Some(dino));
    assert_eq!(runner::memory(&g), 0);
    activate(&mut g, ai);
    play(&mut g, |g, m| target(g, m, breaker));
    let strength = piece(&g, breaker).id.card().strength.unwrap();
    assert_eq!(run::strength(&g, breaker), Some(strength + 4));
    g.begin_turn(Corp).unwrap();
    assert_eq!(run::strength(&g, breaker), Some(strength + 2));
}

#[test]
fn test_run_returns_only_the_original_install_and_retrieval_keeps_the_new_one() {
    ruling!(test_run);
    for reinstall in [false, true] {
        let mut g = setup();
        let p = discard(&mut g, "magnum_opus");
        cast(&mut g, "test_run");
        play(&mut g, |g, m| {
            target(g, m, p).or_else(|| {
                prefer(
                    m,
                    Action::Runner(runner::Choice::Area(
                        trace7_cards::selection::ProgramArea::Heap,
                    )),
                )
            })
        });
        assert!(has(&g.rig, p));
        if reinstall {
            g.trash_by(Runner, p).unwrap();
            settle(&mut g);
            cast(&mut g, "retrieval_run");
            drive(&mut g, done, |g, m| target(g, m, p).or_else(|| yes(m)));
            assert!(g.this_turn.breached.is_empty());
        }
        ready(&mut g);
        g.runner.clicks = 0;
        g.apply(Action::EndTurn).unwrap();
        drive(
            &mut g,
            |g| g.active == Corp,
            |_, m| prefer(m, Answer(false)),
        );
        assert_eq!(has(&g.rig, p), reinstall);
        if !reinstall {
            assert_eq!(g.runner.deck[0].uid, p);
        }
    }
}

#[test]
fn surge_can_charge_a_new_imp_but_only_one_counter_can_be_spent_on_multiaccess() {
    let mut g = setup();
    let surge = add(&mut g, "surge");
    assert!(offer(&g, surge).is_none());
    let imp = rig(&mut g, "imp");
    commit(&mut g, surge);
    settle(&mut g);
    assert_eq!(piece(&g, imp).virus, 4);
    let top: Vec<_> = g.corp.deck.iter().take(3).map(|p| p.uid).collect();
    cast(&mut g, "the_makers_eye");
    drive(&mut g, done, |g, m| {
        m.iter()
            .find(|a| view::action(g, a)["access"] == "trash")
            .cloned()
    });
    assert_eq!(piece(&g, imp).virus, 3);
    assert!(has(&g.corp.discard, top[0]));
    assert!(top[1..].iter().all(|p| has(&g.corp.deck, *p)));
}

#[test]
fn joshuas_delayed_tag_survives_trash_then_city_hall_and_kraken_observe_the_steal() {
    let mut g = setup();
    let josh = rig(&mut g, "joshua_b");
    let hall = rig(&mut g, "new_angeles_city_hall");
    g.trigger(josh, Event::TurnStarted).unwrap();
    play(&mut g, |_, m| yes(m));
    g.trash_by(Runner, josh).unwrap();
    settle(&mut g);
    ready(&mut g);
    g.runner.clicks = 0;
    g.apply(Action::EndTurn).unwrap();
    drive(
        &mut g,
        |g| g.active == Corp,
        |_, m| prefer(m, Answer(false)),
    );
    assert_eq!(g.runner.tags, 1);
    g.begin_turn(Runner).unwrap();
    drive(&mut g, done, |_, _| None);
    let net = cast(&mut g, "networking");
    play(&mut g, |_, m| yes(m));
    assert!(has(&g.runner.hand, net));
    g.tag(2).unwrap();
    play(&mut g, |_, m| m.last().cloned());
    assert_eq!(g.runner.tags, 0);
    let kraken = add(&mut g, "kraken");
    assert!(offer(&g, kraken).is_none());
    let ice = put(&mut g, "ice_wall", "rd");
    g.corp.hand.clear();
    let agenda = add(&mut g, "greenmail");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| prefer(m, Encounter(Choice::Steal)));
    assert!(has(&g.runner.scored, agenda));
    assert!(has(&g.runner.discard, hall));
    commit(&mut g, kraken);
    play(&mut g, |g, m| {
        target(g, m, ice)
            .or_else(|| prefer(m, Action::Runner(runner::Choice::Assign(Some("rd".into())))))
    });
    assert!(has(&g.corp.discard, ice));
}

#[test]
fn trace_funds_and_interrupts_apply_before_successful_trace_damage() {
    let mut g = setup();
    rig(&mut g, "spinal_modem");
    rig(&mut g, "compromised_employee");
    let p = rig(&mut g, "disrupter");
    let ice = rez(&mut g, "hunter", "hq");
    assert_eq!(pay::trace(&g), 32);
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |_, m| yes(m).or_else(|| prefer(m, Action::Bid(0))));
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.core, 0);
    fire(&mut g, ice, 0);
    play(&mut g, |_, m| prefer(m, Action::Bid(0)));
    assert_eq!(g.runner.core, 1);
}

#[test]
fn kati_and_all_nighter_account_for_clicks_while_li_and_replicator_move_the_requested_cards() {
    let mut g = setup();
    let kati = rig(&mut g, "kati_jones");
    activate(&mut g, kati);
    settle(&mut g);
    ready(&mut g);
    assert!(ability(&g, kati).is_none());
    g.serial += 1;
    g.apply(Action::Ability {
        uid: kati,
        index: 1,
    })
    .unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, 33);
    let night = rig(&mut g, "all_nighter");
    activate(&mut g, night);
    settle(&mut g);
    assert_eq!(g.runner.clicks, 3);
    let li = rig(&mut g, "mr_li");
    let top_card = g.runner.deck[0].uid;
    let next = g.runner.deck[1].uid;
    activate(&mut g, li);
    play(&mut g, |g, m| target(g, m, next));
    assert!(has(&g.runner.hand, top_card));
    assert_eq!(g.runner.deck.last().unwrap().uid, next);
    let copy = top(&mut g, "replicator");
    let p = add(&mut g, "replicator");
    commit(&mut g, p);
    play(&mut g, |g, m| target(g, m, copy).or_else(|| yes(m)));
    assert!(has(&g.runner.hand, copy));
}

#[test]
fn vamp_and_data_leak_set_up_notoriety_after_all_three_centrals() {
    let mut g = setup();
    let leak = add(&mut g, "data_leak_reversal");
    let notoriety = add(&mut g, "notoriety");
    assert!(offer(&g, leak).is_none());
    g.corp.credits = 3;
    cast(&mut g, "vamp");
    drive(&mut g, done, |g, m| amount(g, m, 5).or_else(|| yes(m)));
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.runner.tags, 1);
    commit(&mut g, leak);
    settle(&mut g);
    let card = g.corp.deck[0].uid;
    activate(&mut g, leak);
    settle(&mut g);
    assert!(has(&g.corp.discard, card));
    assert!(offer(&g, notoriety).is_none());
    let thought = rig(&mut g, "deep_thought");
    g.piece_mut(thought).unwrap().virus = 2;
    rig(&mut g, "doppelganger");
    approach(&mut g, "rd");
    drive(&mut g, done, |_, m| site(m, "archives").or_else(|| yes(m)));
    assert_eq!(piece(&g, thought).virus, 3);
    g.trigger(thought, Event::TurnStarted).unwrap();
    play(&mut g, |_, m| yes(m));
    commit(&mut g, notoriety);
    settle(&mut g);
    assert!(has(&g.runner.scored, notoriety));
    assert_eq!(g.runner.points, 1);
}

#[test]
fn satellite_exposes_both_ice_before_snitch_and_stacked_cortez_surcharges() {
    let mut g = setup();
    let wall = put(&mut g, "ice_wall", "hq");
    let other = put(&mut g, "ice_wall", "rd");
    cast(&mut g, "satellite_uplink");
    play(&mut g, |g, m| {
        target(g, m, wall).or_else(|| target(g, m, other))
    });
    for p in [wall, other] {
        assert!(piece(&g, p).runner_seen);
    }
    rig(&mut g, "snitch");
    approach(&mut g, "hq");
    drive(&mut g, done, |_, m| yes(m));
    assert!(g.this_turn.successful.is_empty());
    for _ in 0..2 {
        let chip = rig(&mut g, "cortez_chip");
        activate(&mut g, chip);
        play(&mut g, |g, m| target(g, m, wall));
    }
    g.corp.credits = 3;
    assert_eq!(g.discounted_rez_cost(piece(&g, wall), 10), None);
    assert_eq!(g.discounted_rez_cost(piece(&g, wall), i16::MAX), Some(0));
    g.corp.credits = 5;
    assert_eq!(g.discounted_rez_cost(piece(&g, wall), 0), Some(5));
    let price = g.discounted_rez_cost(piece(&g, wall), 10).unwrap();
    assert_eq!(price, 4);
    g.begin_rez(wall, price).unwrap();
    settle(&mut g);
    assert_eq!(g.corp.credits, 1);
    assert!(piece(&g, wall).rezzed);
}

#[test]
fn feedback_finishes_the_break_for_crescentus_and_indexing_reverses_only_five() {
    let mut g = setup();
    rig(&mut g, "e3_feedback_implants");
    let crescentus = rig(&mut g, "crescentus");
    let ice = rez(&mut g, "rototurret", "hq");
    let mimic = rig(&mut g, "mimic");
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| {
        breaking(m, mimic)
            .or_else(|| ability(g, crescentus))
            .or_else(|| yes(m))
    });
    assert!(!piece(&g, ice).rezzed);
    assert!(has(&g.runner.discard, crescentus));
    assert_eq!(g.runner.credits, 28);
    assert_eq!(g.this_turn.successful.servers(), ["hq"]);
    let mut order: Vec<_> = g.corp.deck.iter().take(6).map(|p| p.uid).collect();
    order[..5].reverse();
    cast(&mut g, "indexing");
    drive(&mut g, done, |_, m| {
        m.iter()
            .rev()
            .find(|a| matches!(a, Action::Select(_)))
            .cloned()
            .or_else(|| yes(m))
    });
    assert!(!g.this_turn.breached.iter().any(|s| s == "rd"));
    assert_eq!(
        g.corp
            .deck
            .iter()
            .take(6)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        order
    );
}

#[test]
fn infiltration_can_expose_without_credits_and_nerve_agent_adds_an_optional_hq_access() {
    let mut g = setup();
    let ice = put(&mut g, "ice_wall", "rd");
    let n = g.runner.credits;
    cast(&mut g, "infiltration");
    play(&mut g, |g, m| {
        target(g, m, ice).or_else(|| prefer(m, Answer(false)))
    });
    assert_eq!(g.runner.credits, n);
    assert!(!piece(&g, ice).rezzed && !piece(&g, ice).faceup && piece(&g, ice).runner_seen);
    let agent = rig(&mut g, "nerve_agent");
    for _ in 0..2 {
        add(&mut g, "hedge_fund");
    }
    approach(&mut g, "hq");
    pass(&mut g);
    g.begin_recording();
    approach(&mut g, "hq");
    drive(&mut g, done, |g, m| amount(g, m, 1));
    assert_eq!(access_count(&g), 2);
    assert_eq!(piece(&g, agent).virus, 2);
}

#[test]
fn plascrete_spends_only_two_counters_then_exhausts_on_the_second_hit() {
    let mut g = setup();
    let armor = rig(&mut g, "plascrete_carapace");
    let n = g.runner.hand.len();
    hit(&mut g, Meat, 3);
    play(&mut g, |g, m| {
        amount(g, m, if piece(g, armor).power == 4 { 2 } else { 0 })
    });
    assert_eq!(piece(&g, armor).power, 2);
    assert_eq!(g.runner.hand.len(), n - 1);
    hit(&mut g, Meat, 2);
    play(&mut g, |g, m| amount(g, m, 2));
    assert!(has(&g.runner.discard, armor));
    assert_eq!(g.runner.hand.len(), n - 1);
}

#[test]
fn workshop_keeps_the_same_held_copy_and_payment_across_each_interrupted_pick() {
    use super::super::ice_rows::restore;
    let mut g = setup();
    let workshop = rig(&mut g, "personal_workshop");
    let other = rig(&mut g, "personal_workshop");
    let dino = rig(&mut g, "dinosaurus");
    let a = add(&mut g, "corroder");
    let b = add(&mut g, "corroder");
    let bank = g.runner.credits;
    for card in [a, b] {
        ready(&mut g);
        activate(&mut g, workshop);
        g = restore(&g);
        assert_eq!(
            view::view(&g, Runner, &g.actions())["promptMessage"]["key"],
            "Host"
        );
        assert!(
            g.actions()
                .iter()
                .all(|a| matches!(a,Action::Select(id) if [card,b].contains(id)))
        );
        g.apply(Action::Select(card)).unwrap();
        settle(&mut g);
        assert_eq!(
            (piece(&g, card).host, piece(&g, card).power),
            (Some(workshop), 2)
        );
    }
    ready(&mut g);
    g.trigger(workshop, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g = restore(&g);
    assert!(g.actions().contains(&Action::Select(a)));
    assert!(g.actions().contains(&Action::Select(b)));
    g.apply(Action::Select(b)).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, bank);
    assert_eq!(piece(&g, b).power, 1);
    ready(&mut g);
    g.combined = true;
    g.apply(Action::Ability {
        uid: workshop,
        index: 1,
    })
    .unwrap();
    g = restore(&g);
    assert_eq!(g.runner.credits, bank - 1);
    let prompt = view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["promptMessage"]["key"], "Spend {0} power counter");
    assert_eq!(prompt["promptMessage"]["args"]["0"], 1);
    let mut stale = restore(&g);
    stale.piece_mut(b).unwrap().host = Some(other);
    assert!(!stale.actions().contains(&Action::Select(b)));
    assert!(stale.apply(Action::Select(b)).is_err());
    assert_eq!(piece(&stale, b).power, 1);
    assert_eq!(piece(&stale, a).power, 2);
    assert_eq!(stale.runner.credits, bank - 1);

    g.apply(Action::Select(b)).unwrap();
    g = restore(&g);
    let host = target(&g, &g.actions(), dino).expect("the final counter opens installation");
    g.apply(host).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.credits, bank - 1);
    assert_eq!((piece(&g, a).host, piece(&g, a).power), (Some(workshop), 2));
    assert_eq!((piece(&g, b).host, piece(&g, b).power), (Some(dino), 0));
    assert_eq!(runner::memory(&g), 0);
}

#[test]
fn workshop_releases_zero_cost_hardware_without_a_payment_window() {
    let mut g = setup();
    let shop = rig(&mut g, "personal_workshop");
    let free = add(&mut g, "gachapon");
    assert_eq!(piece(&g, free).id.card().cost, Some(0));
    let bank = g.runner.credits;
    activate(&mut g, shop);
    play(&mut g, |g, m| target(g, m, free));
    assert!(has(&g.rig, free));
    assert!(!has(&g.hosted, free));
    ready(&mut g);
    g.combined = true;
    assert_eq!(g.runner.credits, bank);
    assert!(!g.actions().contains(&Action::Ability {
        uid: shop,
        index: 1
    }));
}
