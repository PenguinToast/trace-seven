//! Red Sand Runner behavior through legal offers and saved responses.
use super::{resources::site, vantage::top, *};
use crate::{Occurrence, pay, prevention::After};
use trace7_cards::behavior::Damage;

fn setup() -> Game {
    let mut g = table();
    g.serial = 7;
    g.runner.identity.id = id("iain_stirling_retired_spook").unwrap();
    while g.corp.deck.len() < 10 {
        let card = g.create_copy(id("hedge_fund").unwrap()).unwrap();
        g.corp.deck.push(card);
    }
    g
}
fn advance(g: &mut Game) {
    while g.phase == Phase::Response {
        g.apply(Continue).unwrap();
    }
}
fn yes(m: &[Action]) -> Option<Action> {
    prefer(m, Answer(true)).or_else(|| prefer(m, Encounter(Choice::Steal)))
}
fn central(m: &[Action], server: &str) -> Option<Action> {
    site(m, server).or_else(|| {
        prefer(
            m,
            Action::Runner(runner::Choice::Assign(Some(server.to_owned()))),
        )
    })
}

#[test]
fn los_and_keros_pay_only_once_as_ice_is_derezzed_swapped_and_rezzed_again() {
    let mut g = setup();
    let switch = rig(&mut g, "rubicon_switch");
    g.runner.identity.id = id("los_data_hijacker").unwrap();
    rig(&mut g, "keros_mcintyre");
    rig(&mut g, "network_exchange");
    let rd = put(&mut g, "ice_wall", "rd");
    let hq = add(&mut g, "ice_wall");
    let mut offers = Vec::new();
    g.install_options(piece(&g, hq), &mut offers);
    assert!(offers.iter().any(
        |a| matches!(a,Action::Install{uid,server:Some(server),cost:2} if *uid==hq&&server=="rd")
    ));
    g.install_corp(hq, "hq".into(), 0).unwrap();
    settle(&mut g);
    for uid in [rd, hq] {
        g.rez(uid, 0).unwrap();
        settle(&mut g);
    }
    assert_eq!(g.runner.credits, 32);
    activate(&mut g, switch);
    play(&mut g, |g, m| target(g, m, rd));
    assert_eq!(g.runner.credits, 33);
    assert!(!piece(&g, rd).rezzed);
    g.rez(rd, 0).unwrap();
    settle(&mut g);
    for s in ["rd", "hq", "archives"] {
        g.successful.push(s.into());
    }
    cast(&mut g, "exploit");
    play(&mut g, |g, m| target(g, m, rd).or_else(|| target(g, m, hq)));
    assert!(!piece(&g, rd).rezzed && !piece(&g, hq).rezzed);
    cast(&mut g, "reshape");
    play(&mut g, |g, m| target(g, m, rd).or_else(|| target(g, m, hq)));
    assert!(has(&g.server("hq").unwrap().ice, rd));
}

#[test]
fn spot_exposes_the_remote_then_mad_dash_scores_on_an_rd_steal() {
    let mut g = setup();
    let pad = put(&mut g, "pad_campaign", "new");
    add(&mut g, "hedge_fund");
    g.begin_recording();
    cast(&mut g, "spot_the_prey");
    drive(&mut g, done, |g, m| {
        central(m, "hq").or_else(|| {
            if g.side == Runner {
                target(g, m, pad)
            } else {
                None
            }
        })
    });
    assert!(g.activity().events.iter().any(|e|matches!(&e.fact,Occurrence::Reveal{ids,..} if ids.contains(&id("pad_campaign").unwrap()))));
    top(&mut g, "project_atlas");
    let dash = cast(&mut g, "mad_dash");
    drive(&mut g, done, |_, m| central(m, "rd").or_else(|| yes(m)));
    assert!(has(&g.runner.scored, dash));
    assert_eq!(g.runner.points, 3);
}

fn surveillance(g: &mut Game) -> Uid {
    let p = rig(g, "counter_surveillance");
    g.runner.tags = 2;
    activate(g, p);
    p
}
fn buy_two(m: &[Action]) -> Option<Action> {
    central(m, "rd")
        .or_else(|| prefer(m, Action::Runner(runner::Choice::Amount(2))))
        .or_else(|| yes(m))
}
#[test]
fn surveillance_spends_after_self_trash_to_steal_two_different_copies() {
    let mut g = setup();
    let first = top(&mut g, "project_atlas");
    g.corp.deck[1].id = id("project_atlas").unwrap();
    let second = g.corp.deck[1].uid;
    let p = surveillance(&mut g);
    drive(&mut g, done, |_, m| buy_two(m));
    assert!(has(&g.runner.discard, p));
    assert_eq!(g.runner.credits, 28);
    assert_eq!(g.runner.points, 4);
    assert!(has(&g.runner.scored, first) && has(&g.runner.scored, second));
}

#[test]
fn mobius_pays_on_second_success_and_both_visits_can_inform_but_only_one_triggers_maw() {
    let mut g = setup();
    rig(&mut g, "maw");
    rig(&mut g, "aeneas_informant");
    add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    top(&mut g, "pad_campaign");
    let p = cast(&mut g, "mobius");
    drive(&mut g, done, |_, m| {
        yes(m).or_else(|| prefer(m, Encounter(Choice::Leave)))
    });
    assert_eq!(g.runner.credits, 36 - piece(&g, p).id.card().cost.unwrap());
    assert_eq!(g.corp.hand.len(), 1);
}
#[test]
fn secretary_installs_a_revealed_program_then_rosetta_exchanges_it_at_a_discount() {
    ruling!(
        [47],
        "Secretary hosts a revealed program for later installation and Rosetta swaps it for a non-virus"
    );
    let mut g = setup();
    let secretary = add(&mut g, "customized_secretary");
    let b = top(&mut g, "corroder");
    runner::install_free(&mut g, secretary).unwrap();
    play(&mut g, |g, m| {
        target(g, m, b).or_else(|| prefer(m, Answer(false)))
    });
    assert_eq!(piece(&g, b).host, Some(secretary));
    activate(&mut g, secretary);
    play(&mut g, |g, m| target(g, m, b));
    assert!(has(&g.rig, b));
    assert_eq!(piece(&g, b).host, None);
    let q = rig(&mut g, "rosetta_2_0");
    let t = top(&mut g, "yog_0");
    activate(&mut g, q);
    play(&mut g, |g, m| target(g, m, b).or_else(|| target(g, m, t)));
    assert!(has(&g.rig, t));
    assert!(has(&g.runner.removed, b));
    assert_eq!(g.runner.credits, 25);
}

#[test]
fn seizure_extends_the_granted_processors_boost_after_a_matrix_break() {
    let mut g = setup();
    let b = rig(&mut g, "corroder");
    let ice = rez(&mut g, "ice_wall", "rd");
    let processor = rig(&mut g, "dedicated_processor");
    let matrix = rig(&mut g, "adjusted_matrix");
    cast(&mut g, "system_seizure");
    settle(&mut g);
    assert!(g.is_ai(piece(&g, b)));
    encounter(&mut g, ice);
    for host in [processor, matrix] {
        let a = g
            .actions()
            .into_iter()
            .find(|a| matches!(a,Encounter(Choice::Granted{uid,from,..}) if *uid==b&&*from==host))
            .unwrap_or_else(|| panic!("missing granted action {:?}", g.actions()));
        g.apply(a).unwrap();
        settle(&mut g);
    }
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    // Leave through the real cleanup. Paid and granted boosts share the
    // same duration check, and Seizure retains this one until the run ends.
    drive(
        &mut g,
        |g| g.run.as_ref().is_some_and(|r| r.phase == Window::Movement),
        |_, _| None,
    );
    assert_eq!(run::strength(&g, b), Some(6));
    pass(&mut g);
    assert!(g.run.is_none());
    assert_eq!(run::strength(&g, b), Some(2));
}
#[test]
fn alice_forces_a_discard_and_bloo_moose_removes_a_spent_event_after_mining_accident() {
    let mut g = setup();
    g.runner.identity.id = id("alice_merchant_clan_agitator").unwrap();
    let q = add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    approach(&mut g, "archives");
    drive(&mut g, done, |g, m| target(g, m, q));
    assert!(has(&g.corp.discard, q));
    g.corp.credits = 6;
    cast(&mut g, "mining_accident");
    play(&mut g, |_, m| yes(m));
    assert_eq!(g.corp.credits, 1);
    let moose = rig(&mut g, "bloo_moose");
    let t = discard(&mut g, "sure_gamble");
    let credits = g.runner.credits;
    g.trigger(moose, Event::TurnStarted).unwrap();
    play(&mut g, |g, m| target(g, m, t).or_else(|| yes(m)));
    assert_eq!(g.runner.credits, credits + 2);
    assert!(has(&g.runner.removed, t));
}
#[test]
fn stim_trades_two_grip_cards_for_one_extra_access_then_rip_deal_replaces_a_steal() {
    ruling!(
        [43],
        "Stim trades grip cards for extra central accesses and Rip Deal recovers cards without stealing"
    );
    let mut g = setup();
    let stim = rig(&mut g, "severnius_stim_implant");
    top(&mut g, "project_atlas");
    g.corp.deck[1].id = id("project_atlas").unwrap();
    let first = add(&mut g, "sure_gamble");
    let last = add(&mut g, "sure_gamble");
    activate(&mut g, stim);
    drive(&mut g, done, |g, m| {
        target(g, m, first)
            .or_else(|| target(g, m, last))
            .or_else(|| buy_two(m))
    });
    assert_eq!(g.runner.points, 4);
    assert!(has(&g.runner.discard, first) && has(&g.runner.discard, last));
    g.corp.deck[1].id = id("hostile_takeover").unwrap();
    let hidden = g.corp.deck[1].uid;
    approach(&mut g, "rd");
    pass(&mut g);
    assert!(has(&g.corp.deck, hidden));
    add(&mut g, "project_atlas");
    cast(&mut g, "rip_deal");
    drive(&mut g, done, |g, m| target(g, m, first).or_else(|| yes(m)));
    assert!(has(&g.runner.hand, first));
    assert_eq!(g.runner.points, 4);
}

#[test]
fn dummy_box_pays_the_matching_grip_card_in_a_simultaneous_corp_trash() {
    let mut g = setup();
    let shield = rig(&mut g, "dummy_box");
    let p = rig(&mut g, "corroder");
    let q = add(&mut g, "corroder");
    runner::protect::Batch::selected(Corp, vec![p, shield])
        .offer(&mut g)
        .unwrap();
    play(&mut g, |g, m| {
        target(g, m, p)
            .or_else(|| target(g, m, q))
            .or_else(|| yes(m))
    });
    assert!(has(&g.runner.discard, shield) && has(&g.runner.discard, q));
    assert!(has(&g.rig, p));
}
#[test]
fn clan_counts_hits_while_armory_counts_cards_in_a_single_damage_instance() {
    let mut g = setup();
    let arm = rig(&mut g, "salvaged_vanadis_armory");
    let clan = rig(&mut g, "clan_vengeance");
    grip(&mut g, 3);
    add(&mut g, "hedge_fund");
    add(&mut g, "hedge_fund");
    g.offer_damage(None, 2, Damage::Net, After::Continue)
        .unwrap();
    settle(&mut g);
    assert_eq!(piece(&g, clan).power, 1);
    activate(&mut g, clan);
    settle(&mut g);
    activate(&mut g, arm);
    settle(&mut g);
    assert_eq!(g.corp.deck.len(), 8);
    assert_eq!(g.corp.hand.len(), 1);
}

#[test]
fn bag_refills_empty_grip_before_respirocytes_and_dadiana_empty_the_pool() {
    let mut g = setup();
    let bag = add(&mut g, "bug_out_bag");
    let install = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==bag))
        .unwrap();
    g.apply(install).unwrap();
    play(&mut g, |_, m| {
        prefer(m, Action::Runner(runner::Choice::Amount(4)))
    });
    g.trigger(bag, Event::DiscardEnded).unwrap();
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 4);
    let cell = rig(&mut g, "respirocytes");
    let d = rig(&mut g, "dadiana_chacon");
    g.gain(Runner, -g.runner.credits).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, d));
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(piece(&g, cell).power, 1);
}

#[test]
fn dianas_hunt_temporary_program_leaves_and_leave_no_trace_derezzes_fresh_ice() {
    let mut g = setup();
    let wall = rez(&mut g, "ice_wall", "rd");
    let b = add(&mut g, "corroder");
    cast(&mut g, "dianas_hunt");
    drive(&mut g, done, |g, m| {
        central(m, "rd")
            .or_else(|| target(g, m, b).filter(|a| !matches!(a, Encounter(_))))
            .or_else(|| yes(m))
    });
    assert!(has(&g.runner.discard, b));
    g.derez(wall).unwrap();
    settle(&mut g);
    cast(&mut g, "leave_no_trace");
    let mut rezzed = false;
    drive(&mut g, done, |_, m| {
        if let Some(a) = m
            .iter()
            .find(|a| matches!(a,Action::Rez{uid,..} if *uid==wall))
        {
            rezzed = true;
            return Some(a.clone());
        }
        central(m, "rd")
    });
    assert!(rezzed);
    assert!(!piece(&g, wall).rezzed);
}
#[test]
fn both_run_events_boost_a_single_program_after_mars_counts_clan_and_tags() {
    let mut g = setup();
    let p = rig(&mut g, "corroder");
    rig(&mut g, "clan_vengeance");
    g.runner.tags = 2;
    cast(&mut g, "mars_for_martians");
    settle(&mut g);
    for event in ["lean_and_mean", "pushing_the_envelope"] {
        let mut boosted = false;
        cast(&mut g, event);
        drive(&mut g, done, |g, m| {
            boosted |= g.run.is_some() && run::strength(g, p) == Some(4);
            central(m, "rd")
        });
        assert!(boosted, "{event}");
    }
}
#[test]
fn simulchip_reinstall_drops_the_old_run_bonus_or_end_of_run_trash() {
    for event in ["lean_and_mean", "dianas_hunt"] {
        let mut g = setup();
        rez(&mut g, "ice_wall", "rd");
        let chip = rig(&mut g, "simulchip");
        let program = if event == "dianas_hunt" {
            add(&mut g, "corroder")
        } else {
            rig(&mut g, "corroder")
        };
        cast(&mut g, event);
        drive(
            &mut g,
            |g| at(g, Window::EncounterIce) && has(&g.rig, program) && ability(g, chip).is_some(),
            |g, m| {
                central(m, "rd")
                    .or_else(|| target(g, m, program).filter(|a| !matches!(a, Encounter(_))))
                    .or_else(|| yes(m))
            },
        );
        assert_eq!(
            run::strength(&g, program),
            Some(if event == "lean_and_mean" { 4 } else { 2 })
        );
        let original = g.piece(program).unwrap().installation_id();
        let handle = g.piece(program).unwrap().handle;
        activate(&mut g, chip);
        for mut branch in [super::super::ice_rows::restore(&g), g] {
            let pick = Action::Runner(runner::Choice::Pick(program));
            branch.apply(pick.clone()).unwrap();
            assert!(has(&branch.runner.discard, program));
            assert!(has(&branch.runner.discard, chip));
            let mut branch = super::super::ice_rows::restore(&branch);
            branch.apply(pick).unwrap();
            assert!(branch.runner_state.installation_ids);
            assert_eq!(branch.piece(program).unwrap().handle, handle);
            assert!(original.in_rig(&branch).is_none());
            assert!(has(&branch.rig, program));
            assert_eq!(run::strength(&branch, program), Some(2));
            let mut branch = super::super::ice_rows::restore(&branch);
            drive(&mut branch, done, |_, _| None);
            assert!(has(&branch.rig, program));
        }
    }
}

#[test]
fn restored_surveillance_reopens_the_same_hidden_access_before_the_next_agenda() {
    let mut g = setup();
    top(&mut g, "pad_campaign");
    g.corp.deck[1].id = id("project_atlas").unwrap();
    surveillance(&mut g);
    drive(&mut g, |g| at(g, Window::Access), |_, m| buy_two(m));
    assert!(g.run.is_some());
    let mut restored = super::super::ice_rows::restore(&g);
    assert_eq!(
        view::view(&g, Runner, &g.actions())["actions"],
        view::view(&restored, Runner, &restored.actions())["actions"]
    );
    for state in [&mut g, &mut restored] {
        drive(state, done, |_, m| {
            prefer(m, Encounter(Choice::Leave)).or_else(|| yes(m))
        });
        assert_eq!(state.runner.points, 2);
    }
}
#[test]
fn muertos_rez_choice_restores_before_finishing_prey_or_its_own_ability() {
    for prey in [true, false] {
        let mut g = setup();
        let p = rig(&mut g, "muertos_gang_member");
        let q = put(&mut g, "pad_campaign", "new");
        let wall = rez(&mut g, "ice_wall", "hq");
        let breaker = rig(&mut g, "corroder");
        if prey {
            cast(&mut g, "prey");
        } else {
            activate(&mut g, p);
        }
        drive(
            &mut g,
            |g| g.side == Corp && has(&g.runner.discard, p) && target(g, &g.actions(), q).is_some(),
            |g, m| {
                central(m,"hq")
            .or_else(||m.iter().find(|a|matches!(a,Encounter(Choice::FullBreak{uid,..}) if *uid==breaker)).cloned())
            .or_else(||breaking(m,breaker))
            .or_else(||target(g,m,p).filter(|a|!matches!(a,Action::Ability{..})))
            .or_else(||yes(m))
            },
        );
        assert!(!piece(&g, q).rezzed);
        if prey {
            assert!(!has(&g.corp.discard, wall));
        }
        let mut restored = super::super::ice_rows::restore(&g);
        assert_eq!(
            view::view(&g, Corp, &g.actions()),
            view::view(&restored, Corp, &restored.actions())
        );
        for state in [&mut g, &mut restored] {
            let rez = target(state, &state.actions(), q).unwrap();
            state.apply(rez).unwrap();
            drive(state, done, |_, m| prefer(m, Answer(false)));
            assert!(piece(state, q).rezzed);
            if prey {
                assert!(has(&state.corp.discard, wall));
            }
        }
    }
}
#[test]
fn maui_loads_from_hq_ice_immediately_but_funds_only_that_server() {
    let mut g = setup();
    put(&mut g, "ice_wall", "hq");
    put(&mut g, "ice_wall", "hq");
    let m = rig(&mut g, "maui");
    assert_eq!(piece(&g, m).credits, 2);
    approach(&mut g, "rd");
    assert_eq!(pay::ordinary(&g), 30);
    g.run.as_mut().unwrap().server = "hq".into();
    assert_eq!(pay::ordinary(&g), 32);
}
#[test]
fn daredevil_draws_only_on_the_first_heavily_defended_run_independently_of_build_script() {
    let mut g = setup();
    put(&mut g, "ice_wall", "hq");
    put(&mut g, "ice_wall", "hq");
    rig(&mut g, "daredevil");
    cast(&mut g, "build_script");
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 2);
    for (s, expected) in [("rd", 2), ("hq", 4), ("hq", 4)] {
        approach(&mut g, s);
        pass(&mut g);
        assert_eq!(g.runner.hand.len(), expected);
    }
}
#[test]
fn archivist_imposes_a_trace_and_its_link_ties_the_security_agenda_trace() {
    let mut g = setup();
    rig(&mut g, "the_archivist");
    let agenda = add(&mut g, "azef_protocol");
    runner::notify_on(&mut g, Event::Scored, Some(agenda)).unwrap();
    settle(&mut g);
    assert_eq!(g.bad_pub, 1);
}
#[test]
fn defector_reveals_the_basic_draw_without_disclosing_the_mandatory_draw() {
    let mut g = setup();
    let defector = rig(&mut g, "corporate_defector");
    top(&mut g, "project_atlas");
    g.begin_recording();
    g.begin_turn(Corp).unwrap();
    drive(&mut g, done, |_, _| None);
    assert!(
        g.corp
            .hand
            .iter()
            .any(|p| p.id == id("project_atlas").unwrap())
    );
    top(&mut g, "hedge_fund");
    advance(&mut g);
    g.apply(Action::Draw).unwrap();
    settle(&mut g);
    let revealed: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            Occurrence::Reveal { ids, .. } => Some(ids.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(revealed, [id("hedge_fund").unwrap()]);
    let events = &g.activity().events;
    let reveal = events
        .iter()
        .find(|e| {
            matches!(
                e.fact,
                Occurrence::Reveal {
                    by_source: true,
                    ..
                }
            )
        })
        .unwrap();
    assert!(matches!(reveal.origin.cause, crate::Cause::Card(p) if p.uid==defector));
    assert!(events.iter().any(|e| Some(e.id)==reveal.parent && matches!(&e.fact, Occurrence::Draw{side:Corp,cards} if cards[0].print==id("hedge_fund").unwrap())));
}
