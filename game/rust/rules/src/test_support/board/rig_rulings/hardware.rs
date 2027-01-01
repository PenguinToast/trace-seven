//! Historical hardware tests use printed targets and the actual install,
//! payment, prevention, access and encounter procedures.
use super::{vantage::top, *};
use crate::Occurrence;

#[test]
fn losing_a_netchip_invalidates_a_large_program_while_blanking_restores_memory_cost() {
    ruling!(netchip);
    let mut g = table();
    let chips = [(); 4].map(|_| rig(&mut g, "netchip"));
    let p = add(&mut g, "endless_hunger");
    install_on(&mut g, p, chips[0]);
    assert_eq!(piece(&g, p).host, Some(chips[0]));
    assert_eq!(runner::memory(&g), 0);
    g.runner_state.muted.push((chips[0], g.serial));
    assert_eq!(runner::memory(&g), 4);
    assert_eq!(piece(&g, p).host, Some(chips[0]));
    g.runner_state.muted.clear();
    g.trash_by(Runner, chips[3]).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, p));
}

#[test]
fn preventing_viktor_core_damage_prevents_sentinel_from_hitting_the_grip() {
    ruling!(ramujan_reliant_550_bmi);
    let mut g = table();
    let ice = rez(&mut g, "viktor_1_0", "rd");
    let hw = rig(&mut g, "ramujan_reliant_550_bmi");
    scored(&mut g, "sentinel_defense_program");
    let card = add(&mut g, "sure_gamble");
    encounter(&mut g, ice);
    fire(&mut g, ice, 0);
    play(&mut g, |g, m| {
        prefer(m, Action::Prevent(1))
            .or_else(|| target(g, m, hw))
            .or_else(|| prefer(m, Answer(true)))
    });
    assert_eq!(g.runner.core, 0);
    assert!(has(&g.runner.hand, card));
    assert!(has(&g.runner.discard, hw));
}

#[test]
fn maya_cannot_move_cards_already_trashed_or_stolen_from_rd() {
    ruling!(maya);
    let mut g = table();
    rig(&mut g, "maya");
    let asset = top(&mut g, "pad_campaign");
    let agenda = g.corp.deck[1].uid;
    g.corp.deck[1].id = id("hostile_takeover").unwrap();
    approach(&mut g, "rd");
    run::extra_access(&mut g, 1).unwrap();
    drive(&mut g, done, |_, m| {
        m.iter()
            .find(|a| matches!(a, Encounter(Choice::Trash(_) | Choice::Steal)))
            .cloned()
            .or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.corp.discard, asset));
    assert!(has(&g.runner.scored, agenda));
    assert_eq!(g.runner.tags, 0);
}

#[test]
fn emp_allows_one_more_rez_and_failed_howler_rez_leaves_both_installed() {
    ruling!(emp_device);
    let mut g = table();
    let earlier = put(&mut g, "ice_wall", "hq");
    let howler = put(&mut g, "howler", "rd");
    let [first, second] = [(); 2].map(|_| rig(&mut g, "emp_device"));
    rig(&mut g, "tech_trader");
    approach(&mut g, "rd");
    g.rez(earlier, 0).unwrap();
    settle(&mut g);
    activate(&mut g, first);
    settle(&mut g);
    g.rez(howler, 0).unwrap();
    settle(&mut g);
    assert!(piece(&g, howler).rezzed);
    let ice = add(&mut g, "viktor_1_0");
    drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
    fire(&mut g, howler, 0);
    play(&mut g, |g, m| {
        target(g, m, ice).or_else(|| prefer(m, Answer(false)))
    });
    assert!(has(&g.server("rd").unwrap().ice, ice));
    assert!(!piece(&g, ice).rezzed);
    let before = g.runner.credits;
    activate(&mut g, second);
    settle(&mut g);
    assert_eq!(g.runner.credits, before + 1);
    assert!(g.discounted_rez_cost(piece(&g, ice), i16::MAX).is_none());
    assert!(!piece(&g, ice).rezzed);
    drive(&mut g, done, |_, m| {
        prefer(m, Answer(false)).or_else(|| prefer(m, Encounter(Choice::JackOut)))
    });
    assert!(has(&g.server("rd").unwrap().ice, howler));
}

#[test]
fn sports_hopper_can_pay_its_trash_cost_with_an_empty_stack() {
    ruling!(sports_hopper);
    let mut g = table();
    let p = rig(&mut g, "sports_hopper");
    rig(&mut g, "tech_trader");
    g.runner.deck.clear();
    activate(&mut g, p);
    settle(&mut g);
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.credits, 31);
}

#[test]
fn dinosaurus_hosts_at_full_memory_and_loses_a_breaker_that_becomes_ai() {
    ruling!(adjusted_matrix_dinosaurus);
    let mut g = table();
    let host = rig(&mut g, "dinosaurus");
    for _ in 0..2 {
        rig(&mut g, "magnum_opus");
    }
    assert_eq!(runner::memory(&g), 4);
    let p = add(&mut g, "corroder");
    install_on(&mut g, p, host);
    assert_eq!(piece(&g, p).host, Some(host));
    assert_eq!(runner::memory(&g), 4);
    let matrix = add(&mut g, "adjusted_matrix");
    runner::install_free(&mut g, matrix).unwrap();
    play(&mut g, |g, m| target(g, m, p));
    assert!(has(&g.runner.discard, p));
    assert!(has(&g.runner.discard, matrix));
    let mimic = add(&mut g, "mimic");
    install_on(&mut g, mimic, host);
    g.trash_by(Runner, mimic).unwrap();
    settle(&mut g);
    assert!(!g.rig.iter().any(|p| p.host == Some(host)));
}

#[test]
fn dedicated_processor_survives_ai_and_grants_its_pump_to_baba_yaga() {
    ruling!(processor_baba_pump);
    let mut g = table();
    let p = rig(&mut g, "corroder");
    let processor = rig(&mut g, "dedicated_processor");
    assert_eq!(piece(&g, processor).host, Some(p));
    let baba = rig(&mut g, "baba_yaga");
    g.piece_mut(p).unwrap().host = Some(baba);
    let ice = rez(&mut g, "ice_wall", "rd");
    encounter(&mut g, ice);
    let n = run::strength(&g, baba).unwrap();
    let pump=g.actions().into_iter().find(|a|matches!(a,Encounter(Choice::Granted{uid,from,..}) if *uid==baba && *from==processor)).unwrap();
    g.apply(pump).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, baba), Some(n + 4));
    assert_eq!(g.runner.credits, 28);

    let mut g = table();
    let p = rig(&mut g, "corroder");
    let processor = rig(&mut g, "dedicated_processor");
    rig(&mut g, "adjusted_matrix");
    assert!(g.is_ai(piece(&g, p)));
    assert_eq!(piece(&g, processor).host, Some(p));
}

#[test]
fn maui_recomputes_capacity_but_preserves_its_stored_credits_when_hq_changes() {
    ruling!(maui);
    let mut g = table();
    let ice = put(&mut g, "ice_wall", "hq");
    let hw = rig(&mut g, "maui");
    assert_eq!(piece(&g, hw).credits, 1);
    approach(&mut g, "hq");
    let other = put(&mut g, "ice_wall", "hq");
    assert_eq!(piece(&g, hw).credits, 1);
    for p in [ice, other] {
        g.trash_by(Corp, p).unwrap();
    }
    settle(&mut g);
    assert_eq!(piece(&g, hw).credits, 1);
    let card = piece(&g, hw);
    let amount = trace7_cards::definition(card.id)
        .unwrap()
        .bonuses
        .recurring
        .unwrap()
        .amount;
    assert_eq!(crate::bonus::refill(&g, card, amount), 0);
}

#[test]
fn waiver_checks_the_remaining_grip_and_a_refill_before_the_checkpoint_is_enough() {
    for (limit, refill, draws) in [(4, false, false), (5, false, true), (5, true, false)] {
        let mut g = table();
        grip(&mut g, 2);
        let cell = rig(&mut g, "respirocytes");
        let waiver = put(&mut g, "waiver", "hq");
        let last = g.runner.hand[0].uid;
        if refill {
            // PayToBottomGrip returns and draws in a single instruction.
            g.return_random_grip(1).unwrap();
            g.draw(Runner, 1).unwrap();
        } else {
            g.effects(Corp, waiver, &[crate::Effect::RevealAndTrashByCost(limit)])
                .unwrap();
        }
        settle(&mut g);
        assert_eq!(has(&g.runner.discard, last), limit == 5 && !refill);
        assert_eq!(g.runner.hand.len(), 1);
        assert_eq!(piece(&g, cell).power, i16::from(draws));
    }
}

#[test]
fn three_respirocytes_all_observe_the_same_empty_grip() {
    ruling!(respirocytes);
    let mut g = table();
    grip(&mut g, 5);
    let copies = [(); 3].map(|_| rig(&mut g, "respirocytes"));
    g.trash_hand(Runner).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 3);
    assert!(copies.iter().all(|p| piece(&g, *p).power == 1));
}

#[test]
fn acacia_retains_its_purge_payout_when_protected_by_llds() {
    ruling!(acacia);
    let mut g = table();
    let acacia = rig(&mut g, "acacia");
    rig(&mut g, "llds_energy_regulator");
    let virus = rig(&mut g, "fermenter");
    g.piece_mut(virus).unwrap().virus = 5;
    g.purge().unwrap();
    play(&mut g, |g, m| {
        target(g, m, acacia).or_else(|| prefer(m, Answer(true)))
    });
    assert!(has(&g.rig, acacia));
    assert_eq!(g.runner.credits, 32);
}

#[test]
fn maw_observes_film_critic_and_archives_root_but_only_reveals_visible_hq_trash() {
    ruling!(maw_access_trash);
    for mode in ["host", "root", "hq"] {
        let mut g = table();
        rig(&mut g, "maw");
        let q = add(&mut g, "hedge_fund");
        if mode == "host" {
            let critic = rig(&mut g, "film_critic");
            let agenda = top(&mut g, "hostile_takeover");
            approach(&mut g, "rd");
            drive(&mut g, done, |_, m| prefer(m, Answer(true)));
            assert_eq!(piece(&g, agenda).host, Some(critic));
        } else {
            let site = if mode == "root" {
                put(&mut g, "crisium_grid", "archives");
                "archives"
            } else {
                "hq"
            };
            approach(&mut g, site);
            drive(&mut g, done, |_, m| {
                prefer(m, Encounter(Choice::Leave)).or_else(|| prefer(m, Answer(false)))
            });
        }
        assert!(has(&g.corp.discard, q), "{mode}");
        assert_eq!(piece(&g, q).faceup, mode == "hq", "{mode}");
    }
}

#[test]
fn zer0_cost_cannot_be_reduced_by_optional_damage_prevention() {
    ruling!(zer0_optional_prevention);
    let mut g = table();
    let p = rig(&mut g, "zer0");
    let ramujan = rig(&mut g, "ramujan_reliant_550_bmi");
    let card = add(&mut g, "sure_gamble");
    activate(&mut g, p);
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.runner.discard, card));
    assert!(has(&g.rig, ramujan));
    assert_eq!(g.runner.hand.len(), 2);
}

fn full_break(g: &mut Game, ice: Uid, breaker: Uid) {
    let r = g.run.as_ref().unwrap();
    let rows = (0..r.subs.len()).map(|i| r.row_id(i).unwrap()).collect();
    run::confirm_break(g, ice, breaker, rows, None).unwrap();
}

#[test]
fn hippo_trashes_the_outermost_ice_before_it_can_redirect_or_swap() {
    ruling!(hippo_before_redirect);
    for card in ["miraju", "tatu_bola"] {
        let mut g = table();
        let ice = rez(&mut g, card, "rd");
        let q = add(&mut g, "ice_wall");
        rig(&mut g, "hippo");
        let breaker = rig(&mut g, "crypsis");
        encounter(&mut g, ice);
        full_break(&mut g, ice, breaker);
        play(&mut g, |_, m| prefer(m, Answer(true)));
        assert!(has(&g.corp.discard, ice));
        assert_eq!(g.run.as_ref().unwrap().server, "rd");
        pass(&mut g);
        assert!(g.this_turn.successful.servers().iter().any(|s| s == "rd"));
        assert!(has(&g.corp.hand, q));
    }
}

#[test]
fn hippo_only_offers_the_first_outermost_break_on_the_attacked_server() {
    ruling!(hippo_outermost);
    let mut g = table();
    let hippo = rig(&mut g, "hippo");
    let breaker = rig(&mut g, "corroder");
    let inner = rez(&mut g, "ice_wall", "rd");
    let outer = rez(&mut g, "ice_wall", "rd");
    let hq = rez(&mut g, "ice_wall", "hq");
    for (i, (ice, server)) in [(inner, "rd"), (hq, "rd"), (outer, "rd"), (hq, "hq")]
        .into_iter()
        .enumerate()
    {
        encounter(&mut g, ice);
        g.run.as_mut().unwrap().server = server.to_owned();
        full_break(&mut g, ice, breaker);
        let mut offered = false;
        play(&mut g, |g, m| {
            offered |= g.prompt.is_some_and(|p| p.source == hippo) || target(g, m, hippo).is_some();
            prefer(m, Answer(i == 3))
        });
        assert_eq!(offered, i == 2);
        assert!(has(&g.rig, hippo));
        g.run = None;
        g.phase = Phase::Action;
        g.side = Runner;
    }
}

#[test]
fn flame_out_can_pay_for_smc_but_not_the_install() {
    ruling!(flame_out);
    let mut g = table();
    let hw = rig(&mut g, "flame_out");
    let smc = add(&mut g, "self_modifying_code");
    install_on(&mut g, smc, hw);
    g.runner.credits = 0;
    let p = top(&mut g, "corroder");
    let id = piece(&g, p).id;
    assert!(crate::pay::ability(&g, smc) >= 2);
    assert_eq!(crate::pay::install(&g, id), 0);
    g.trash_by(Runner, smc).unwrap();
    settle(&mut g);
    assert_eq!(crate::pay::install(&g, id), 0);
}

#[test]
fn femme_fatale_bypass_spends_cyberfeeders_recurring_credit() {
    ruling!(cyberfeeder);
    let mut g = table();
    let ice = rez(&mut g, "ice_wall", "rd");
    let bank = rig(&mut g, "cyberfeeder");
    rig(&mut g, "femme_fatale");
    g.runner.credits = 0;
    g.begin_recording();
    approach(&mut g, "rd");
    drive(&mut g, done, |_, m| prefer(m, Answer(true)));
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact,Occurrence::Bypassed{ice:q,..}if q.uid==ice))
    );
    assert_eq!(piece(&g, bank).credits, 0);
}

fn patchwork(g: &mut Game, print: &str, fodder: &str, hidden: Option<Uid>) -> (Uid, Uid) {
    let p = add(g, print);
    let cost = add(g, fodder);
    let event = print == "sure_gamble";
    let a = g
        .actions()
        .into_iter()
        .find(|a| match a {
            Action::Play { uid, .. } => event && *uid == p,
            Action::Install { uid, .. } => !event && *uid == p,
            _ => false,
        })
        .unwrap();
    g.apply(a).unwrap();
    play(g, |g, m| {
        if let Some(hidden) = hidden {
            assert!(target(g, m, hidden).is_none());
        }
        target(g, m, cost).or_else(|| prefer(m, Answer(true)))
    });
    (p, cost)
}

#[test]
fn patchwork_reserves_only_the_selected_copy_in_the_grip_until_payment() {
    for print in ["sure_gamble", "gordian_blade"] {
        let mut g = table();
        let discount = rig(&mut g, "patchwork");
        let duplicate = add(&mut g, print);
        let reserved = add(&mut g, print);
        let last = add(&mut g, "diesel");
        let handles = g
            .runner
            .hand
            .iter()
            .map(|p| g.uid(p.uid))
            .collect::<Vec<_>>();
        let start = g
            .actions()
            .into_iter()
            .find(|a| {
                matches!(
                    a, Action::Play { uid, .. } | Action::Install { uid, .. } if *uid == reserved
                )
            })
            .unwrap();
        g.apply(start).unwrap();
        let mut g = super::super::ice_rows::restore(&g);
        let choices = g.actions();
        let owner = view::view(&g, Runner, &choices);
        let other = view::view(&g, Corp, &[]);
        assert_eq!(owner["focus"]["uid"], g.uid(discount));
        assert_eq!(
            g.observe(Runner, &choices).unwrap().focus.unwrap().uid,
            g.uid(discount)
        );
        assert_eq!(owner["runner"]["hand"].as_array().unwrap().len(), 3);
        assert_eq!(other["runner"]["hand"].as_array().unwrap().len(), 3);
        for (i, handle) in handles.iter().enumerate() {
            assert_eq!(owner["runner"]["hand"][i]["uid"], *handle);
            let hidden = &other["runner"]["hand"][i];
            assert!(hidden.get("id").is_none());
            assert_ne!(hidden["uid"], *handle);
        }
        assert!(target(&g, &choices, reserved).is_none());
        assert!(target(&g, &choices, last).is_some());
        g.apply(target(&g, &choices, duplicate).unwrap()).unwrap();
        assert!(has(&g.runner.discard, duplicate));
        assert!(has(
            if print == "sure_gamble" {
                &g.runner.discard
            } else {
                &g.rig
            },
            reserved
        ));
        assert_eq!(g.runner.hand.len(), 1);
        assert_eq!(g.runner.hand[0].uid, last);
    }
}

#[test]
fn strike_fund_can_pay_the_remaining_price_of_a_patchwork_play_or_install() {
    ruling!(patchwork_strike_fund);
    for print in ["sure_gamble", "gordian_blade"] {
        let mut g = table();
        rig(&mut g, "patchwork");
        g.runner.credits = 1;
        let (p, cost) = patchwork(&mut g, print, "strike_fund", None);
        assert!(has(&g.runner.discard, cost));
        let event = print == "sure_gamble";
        assert!(has(if event { &g.runner.discard } else { &g.rig }, p));
        assert_eq!(g.runner.credits, if event { 9 } else { 1 });
    }
}

#[test]
fn gebrselassie_does_not_lock_in_continuous_strength() {
    ruling!(gebrselassie_continuous_strength);
    let mut g = table();
    let breaker = rig(&mut g, "nanotk");
    let hw = rig(&mut g, "gebrselassie");
    activate(&mut g, hw);
    play(&mut g, |g, m| target(g, m, breaker));
    let ice = put(&mut g, "ice_wall", "rd");
    approach(&mut g, "rd");
    let n = run::strength(&g, breaker).unwrap();
    g.trash_by(Corp, ice).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, breaker), Some(n - 1));
}

#[test]
fn patchwork_locks_the_event_before_steelskin_draws() {
    ruling!(patchwork_steelskin);
    let mut g = table();
    rig(&mut g, "patchwork");
    let diesel = top(&mut g, "diesel");
    let (event, _) = patchwork(&mut g, "sure_gamble", "steelskin_scarring", Some(diesel));
    assert!(has(&g.runner.hand, diesel));
    assert!(has(&g.runner.discard, event));
    assert_eq!(g.runner.credits, 36);
}

#[test]
fn patchwork_resumes_the_prices_heap_install_after_a_nested_trash_reward() {
    use runner::Choice::{Confirm, Pass, Pick};

    let mut g = table();
    let discount = rig(&mut g, "patchwork");
    let cost = add(&mut g, "steelskin_scarring");
    let incoming = top(&mut g, "torch");
    cast(&mut g, "the_price");
    g.apply(Action::Runner(Pass)).unwrap(); // Save Patchwork for the install.
    g.apply(Action::Runner(Pick(incoming))).unwrap();
    let credits = g.runner.credits;
    g.apply(Action::Runner(Pick(cost))).unwrap();
    assert!(matches!(
        g.runner_pending,
        Some(runner::Pending::TrashReward { source, .. }) if source == cost
    ));
    assert!(has(&g.runner.discard, incoming) && has(&g.runner.discard, cost));
    assert_eq!(g.runner.credits, credits);
    assert_eq!(piece(&g, discount).used, Some(g.serial));

    for draw in [true, false] {
        let mut g = super::super::ice_rows::restore(&g);
        g.apply(Action::Runner(Confirm(draw))).unwrap();
        assert_eq!(g.runner.hand.len(), if draw { 2 } else { 0 });
        assert!(has(&g.rig, incoming));
        assert_eq!(g.runner.credits, credits - 4); // Torch, less 3 and 2.
        assert_eq!(g.runner.clicks, 3);
        assert_eq!((g.phase, g.side), (Phase::Response, Runner));
        assert!(g.runner_pending.is_none());
    }
}

#[test]
fn news_team_cannot_turn_brain_chip_into_a_memory_or_hand_size_penalty() {
    ruling!(brain_chip);
    let mut g = table();
    rig(&mut g, "brain_chip");
    discard(&mut g, "news_team");
    approach(&mut g, "archives");
    drive(&mut g, done, |_, m| prefer(m, Answer(false)));
    assert_eq!(g.runner.points, -1);
    assert_eq!(runner::max_memory(&g), 4);
    assert_eq!(g.hand_limit(Runner), 5);
}

#[test]
fn e3_can_invoke_itself_after_one_bioroid_click_break() {
    ruling!(e3_feedback_implants);
    let mut g = table();
    let ice = rez(&mut g, "ansel_1_0", "rd");
    rig(&mut g, "e3_feedback_implants");
    encounter(&mut g, ice);
    g.apply(Encounter(Choice::ClickBreak(1))).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert!(g.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
    assert_eq!((g.runner.clicks, g.runner.credits), (3, 28));
}
