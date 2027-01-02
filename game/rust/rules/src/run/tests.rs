use super::*;
use crate::observation::PickPurpose;
use crate::{
    TriggerPlan, id,
    test_support::{install, restore, table},
};
use Action::{Continue, Encounter};
use Side::{Corp, Runner};

fn pass(g: &mut Game, until: Window) {
    for _ in 0..32 {
        if active(g).is_ok_and(|r| r.phase == until) {
            return;
        }
        g.apply(Continue).unwrap_or_else(|err| {
            panic!(
                "{err} while continuing to {until:?} from {:?} with {:?}",
                g.phase,
                g.actions()
            )
        });
    }
    panic!("Never reached {until:?}")
}

#[test]
fn smart_movement_still_needs_consent_when_jacking_out_is_locked() {
    use crate::priority::{Decision, Mode, policy};

    for print in ["inazuma", "susanoo_no_mikoto"] {
        let mut g = table();
        g.manual_windows = [false; 2];
        install(&mut g, print);
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::Movement);
        assert!(combined_movement(&g), "{print}");
        let menu = g.actions();
        assert_eq!(menu, [Continue]);
        assert_eq!(policy(&g, &menu, Mode::Smart, true), Decision::Stop);
        assert_eq!(policy(&g, &menu, Mode::Pass, true), Decision::Pass(0));
    }
}

#[test]
fn a_named_agenda_is_stolen_on_access_without_an_additional_choice() {
    let mut g = table();
    let source = install(&mut g, "whistleblower");
    let agenda = id("offworld_office").unwrap();
    g.corp.deck[0].id = agenda;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Success);
    assert!(g.actions().contains(&Action::Answer(true)));
    g.apply(Action::Answer(true)).unwrap();
    assert!(
        g.actions()
            .iter()
            .all(|a| matches!(a,Action::Name(id) if id.card().kind==crate::Kind::Agenda))
    );
    let mut g = restore(&g);
    g.apply(Action::Name(agenda)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
    for _ in 0..16 {
        if !g.runner.scored.is_empty() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.runner.scored[0].id, agenda);
}

#[test]
fn replacing_a_breach_spends_the_last_counter_before_ordering_rd() {
    let mut g = table();
    let source = install(&mut g, "cataloguer");
    g.piece_mut(source).unwrap().power = 1;
    let fourth = g.corp.deck[3].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..16 {
        if g.actions().contains(&Action::Answer(true)) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
    let mut g = restore(&g);
    g.apply(Action::Select(fourth)).unwrap();
    for _ in 0..2 {
        let action = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Select(_)))
            .unwrap();
        g.apply(action).unwrap();
    }
    assert_eq!(g.corp.deck[0].uid, fourth);
    assert!(g.runner.scored.is_empty());
}

fn reach_rd_replacements(g: &mut Game) {
    g.apply(Action::Run("rd".into())).unwrap();
    for _ in 0..16 {
        if g.replacement_order().is_some() {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("Did not reach the replacement order");
}

#[test]
fn replacement_order_keeps_grip_sources_and_their_queue_private() {
    use crate::view::view;
    let mut g = table();
    let installed = install(&mut g, "cataloguer");
    g.piece_mut(installed).unwrap().power = 1;
    g.runner.hand[0].id = id("eden_shard").unwrap();
    let hidden = g.runner.hand[0].uid;
    reach_rd_replacements(&mut g);
    let own = view(&g, Runner, &g.actions());
    assert_eq!(own["reaction"]["order"]["cards"][1], g.uid(hidden));
    assert!(view(&g, Corp, &[])["reaction"]["ordering"].is_null());
    g.apply_order(&[installed, hidden].map(Action::Select), TriggerPlan::Order)
        .unwrap();
    let mut g = restore(&g);
    assert_eq!(
        view(&g, Runner, &g.actions())["reaction"]["queued"][0]["uid"],
        g.uid(hidden)
    );
    assert!(view(&g, Corp, &[])["reaction"]["queued"].is_null());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.prompt.unwrap().source, hidden);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.runner.hand.iter().any(|p| p.uid == hidden));
    assert!(!g.requires_schedule_reader());
}

#[test]
fn replacement_order_binds_copies_and_resumes_each_optional_answer() {
    let mut g = table();
    let [a, b, c] = std::array::from_fn(|_| {
        let uid = install(&mut g, "cataloguer");
        g.piece_mut(uid).unwrap().power = 2;
        uid
    });
    reach_rd_replacements(&mut g);
    let mut g = restore(&g);
    let menu = g.actions();
    assert_eq!(menu, [a, b, c].map(Action::Select));
    let observed = g.observe(Runner, &menu).unwrap();
    assert!(observed.ordering);
    assert!(
        observed
            .offers
            .iter()
            .all(|o| o.trigger && o.pick_purpose == Some(PickPurpose::Order))
    );
    let planned = [c, a, b].map(Action::Select);
    assert_eq!(g.ordered_source(&planned[0]), Some(c));
    assert!(g.check_order(&planned[..2], TriggerPlan::Order).is_err());
    assert!(
        g.check_order(&[c, a, a].map(Action::Select), TriggerPlan::Order)
            .is_err()
    );
    assert!(g.check_order(&planned, TriggerPlan::Collect).is_err());
    g.begin_recording();
    g.apply_order(&planned, TriggerPlan::Order).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, c);
    assert_eq!(
        g.queued_order(Runner)
            .unwrap()
            .map(|(uid, _)| uid)
            .collect::<Vec<_>>(),
        [a, b]
    );
    assert!(g.queued_order(Corp).is_none());

    let mut manual = restore(&g);
    manual.cancel_order(Runner).unwrap();
    manual.apply(Action::Answer(false)).unwrap();
    assert_eq!(manual.actions(), [a, b].map(Action::Select));
    manual.apply(Action::Select(b)).unwrap();
    assert_eq!(manual.prompt.unwrap().source, b);

    g.begin_recording();
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, a);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.prompt.unwrap().source, b);
    declined.apply(Action::Answer(false)).unwrap();
    assert!(!declined.requires_schedule_reader());
    assert_eq!(
        [a, b, c].map(|uid| declined.piece(uid).unwrap().power),
        [2, 2, 2]
    );

    let mut silent = restore(&g);
    silent.apply(Action::Answer(true)).unwrap();
    assert!(silent.activity().is_empty());
    let source = active(&restore(&silent))
        .unwrap()
        .replacement_source()
        .unwrap();
    assert_eq!(source.uid, a);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(!g.requires_schedule_reader());
    assert_eq!(active(&g).unwrap().replacement_source().unwrap(), source);
    assert_eq!([a, b, c].map(|uid| g.piece(uid).unwrap().power), [1, 2, 2]);
    assert!(
        g.actions()
            .iter()
            .all(|action| g.ordered_source(action).is_none())
    );
}

#[test]
fn rezzing_a_second_prefix_keeps_the_break_on_the_hosted_instruction() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let warden = install(&mut g, "warden_fatuma");
    g.derez(warden).unwrap();
    g.corp.credits = 12;
    let mut operation = g.corp.hand.pop().unwrap();
    operation.id = id("wetwork_refit").unwrap();
    g.play_card(operation).unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(ice)).unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let quote =
        |g: &Game, i| serde_json::to_vec(&g.offer_terms(&Encounter(Choice::Sub(i)))).unwrap();
    let damage = active(&g).unwrap().row_id(0).unwrap();
    let handle = g.row_handle(damage);
    g.apply(Encounter(Choice::ClickBreak(1))).unwrap();
    let mut g = restore(&g);
    let target = quote(&g, 1);
    let ordered = |g: &Game, i| {
        let mut game = restore(g);
        game.ask(Runner, Corp, ice, Effect::ChooseFiringOrder)
            .unwrap();
        assert!(game.actions().contains(&Encounter(Choice::Sub(i))));
        quote(&game, i)
    };
    let order_target = ordered(&g, 1);
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let clicks = g.runner.clicks;
    if g.side == Runner {
        g.apply(Continue).unwrap();
    }
    // Rezzing inside an encounter requires a card instruction. Exercise the
    // same free-rez path as a card effect, then drain the reaction queue.
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Action::Rez { uid, .. } if *uid == warden))
    );
    g.rez(warden, 0).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    let r = active(&g).unwrap();
    assert_eq!(r.row_index(damage), Some(1));
    assert_eq!(g.row_handle(r.row_id(1).unwrap()), handle);
    assert_eq!(quote(&g, 2), target);
    assert_ne!(quote(&g, 1), target);
    assert_eq!(ordered(&g, 2), order_target);
    assert_ne!(ordered(&g, 0), order_target);
    assert_ne!(g.row_handle(r.row_id(0).unwrap()), handle);
    assert_eq!(
        r.subs.iter().map(|row| row.broken).collect::<Vec<_>>(),
        [false, true, false, false]
    );
    for _ in 0..12 {
        if g.run.is_none() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.run.is_none());
    assert_eq!(g.runner.clicks, clicks - 1);
    assert_eq!(g.runner.core, 0);
}

#[test]
fn a_prevention_prompt_keeps_the_fired_damage_instruction_after_its_row_moves() {
    let mut g = table();
    let ice = install(&mut g, "karuna");
    let warden = install(&mut g, "warden_fatuma");
    g.derez(warden).unwrap();
    install(&mut g, "net_shield");
    g.apply(Action::Run("hq".into())).unwrap();
    current(&mut g)
        .unwrap()
        .run_effects_mut()
        .run_types
        .push((ice, "bioroid".into()));
    pass(&mut g, Window::EncounterIce);
    let first = active(&g).unwrap().row_id(0).unwrap();
    for _ in 0..8 {
        if g.prevention.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.prevention.is_some());
    // Model another reaction changing the prefix during prevention.
    g.activate(warden, 0).unwrap();
    encounter::refresh_rows(&mut g).unwrap();
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().row_index(first), Some(1));
    let hand = g.runner.hand.len();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert_eq!(active(&g).unwrap().phase, Window::LeaveIce);
}

#[test]
fn changing_a_global_bioroid_prefix_preserves_each_broken_group() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let source = install(&mut g, "warden_fatuma");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let rows = &mut current(&mut g).unwrap().subs;
    assert_eq!(rows.len(), 3);
    let removed = rows[0].id;
    let printed = rows[2].id;
    assert!(rows[0].granted);
    rows[0].broken = true;
    rows[2].broken = true;
    let mut g = restore(&g);
    g.derez(source).unwrap();
    encounter::refresh_rows(&mut g).unwrap();
    let rows = &active(&g).unwrap().subs;
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].broken && rows[1].broken);
    g.activate(source, 0).unwrap();
    encounter::refresh_rows(&mut g).unwrap();
    assert_eq!(live_subroutines(&g, g.piece(ice).unwrap()).count(), 3);
    let rows = &active(&g).unwrap().subs;
    assert!(rows[0].granted && !rows[0].broken && rows[2].broken);
    assert_ne!(rows[0].id, removed);
    assert_eq!(rows[2].id, printed);
}

#[test]
fn second_run_reuses_the_remainder_after_the_first_run_ends_and_restores() {
    let mut g = table();
    let card = g.corp.hand.pop().unwrap();
    g.servers.push(crate::Server {
        id: "remote1".into(),
        root: vec![card],
        ice: vec![],
    });
    g.runner.hand[0].id = id("trick_shot").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::Play { uid, cost: 1 }).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.piece(uid).unwrap().credits, 6);
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.run.as_ref().unwrap().phase, Window::RunEnd);
    assert_eq!(available(&g), g.runner.credits);
    g.apply(Action::Answer(true)).unwrap();
    if g.runner_pending.is_some() {
        g = restore(&g);
        let v = g.observe(crate::Side::Runner, &g.actions()).unwrap();
        assert_eq!(
            v.run.unwrap().instruction.unwrap().target,
            trace7_cards::Target::Rd
        );
        let next = v.pending_run.unwrap();
        assert_eq!(next.target, trace7_cards::Target::Remote);
        assert_eq!(next.credits, 6);
        assert!(next.follow_up.is_none());
        g.apply(Action::Runner(crate::runner::Choice::Run("remote1".into())))
            .unwrap();
    }
    let mut g = restore(&g);
    assert_eq!(available(&g), g.runner.credits + 6);
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.this_turn.ran.servers(), ["rd", "remote1"]);
    assert_eq!(g.runner.discard[0].uid, uid);
}

#[test]
fn archive_copy_offer_records_only_actual_accesses_and_lists_only_rezzed_duplicates() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let copy = install(&mut g, "ice_wall");
    let root = install(&mut g, "the_red_room");
    let root_piece = g
        .servers
        .iter_mut()
        .find(|s| s.id == "hq")
        .unwrap()
        .root
        .remove(0);
    g.servers
        .iter_mut()
        .find(|s| s.id == "archives")
        .unwrap()
        .root
        .push(root_piece);
    let hidden = install(&mut g, "ice_wall");
    g.piece_mut(hidden).unwrap().rezzed = false;
    let mut archived = g.corp.hand.pop().unwrap();
    archived.id = id("ice_wall").unwrap();
    archived.faceup = true;
    let copy_in_archives = archived.uid;
    g.corp.discard.push(archived);
    let event = id("charm_offensive").unwrap();
    g.runner.hand[0].id = event;
    g.apply(Action::Play {
        uid: g.runner.hand[0].uid,
        cost: event.card().cost.unwrap_or_default(),
    })
    .unwrap();
    for _ in 0..32 {
        if g.actions().contains(&Encounter(Choice::Root(root))) {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(
        g.actions()
            .contains(&Encounter(Choice::Archives(copy_in_archives)))
    );
    g.apply(Encounter(Choice::Root(root))).unwrap();
    for _ in 0..32 {
        if g.prompt.is_some() {
            break;
        }
        if g.actions().contains(&Encounter(Choice::Leave)) {
            g.apply(Encounter(Choice::Leave)).unwrap();
        } else if g
            .actions()
            .contains(&Encounter(Choice::Archives(copy_in_archives)))
        {
            g.apply(Encounter(Choice::Archives(copy_in_archives)))
                .unwrap();
        } else {
            g.apply(Continue)
                .unwrap_or_else(|error| panic!("{error}: {:?}", g.actions()));
        }
    }
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Select(copy)));
    assert!(!g.actions().contains(&Action::Select(hidden)));
    g.apply(Action::Select(copy)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == copy));
}

#[test]
fn an_exhausted_event_budget_stays_locked_until_the_source_leaves_play() {
    let mut g = table();
    let event = id("aircheck").unwrap();
    g.runner.hand[0].id = event;
    g.apply(Action::Play {
        uid: g.runner.hand[0].uid,
        cost: event.card().cost.unwrap_or_default(),
    })
    .unwrap();
    assert_eq!(crate::pay::ordinary(&g), 4);
    let pool = g.runner.credits;
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    crate::pay::debit(&mut g, 4).unwrap();
    let mut g = restore(&g);
    assert_eq!(crate::pay::ordinary(&g), 0);
    assert_eq!(g.lose_credits(Runner, 2), 0);
    assert_eq!(g.runner.credits, pool);
    finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(crate::pay::ordinary(&g), pool);
}

#[test]
fn free_retry_bypasses_the_previous_encounter_only_once() {
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let event = id("always_have_a_backup_plan").unwrap();
    g.runner.hand[0].id = event;
    g.apply(Action::Play {
        uid: g.runner.hand[0].uid,
        cost: event.card().cost.unwrap_or_default(),
    })
    .unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    for _ in 0..32 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(active(&g).unwrap().retry_ice, Some(ice));
    pass(&mut g, Window::Movement);
    assert_eq!(
        active(&g).unwrap().run_effects().passed_ice,
        [InstallationRef::bind(ice)]
    );
    assert!(active(&g).unwrap().spec.follow_up.is_none());
    assert_eq!(g.runner.clicks, 3);
}

fn bypass_prices(g: &Game, price: u8) {
    let choices = [Action::Answer(true), Action::Answer(false)];
    let offers = g.observe(Runner, &choices).unwrap();
    for ((action, due), offer) in choices.iter().zip([Some(price), None]).zip(offers.offers) {
        assert!(g.actions().contains(action));
        assert_eq!(g.selected_price(action), (None, due));
        assert_eq!(offer.click_cost, i64::from(due.unwrap_or_default()));
        assert_eq!(offer.credit_cost, 0);
    }
}

#[test]
fn central_event_bypasses_the_first_encounter_then_asks_once_for_a_click() {
    let mut g = table();
    install(&mut g, "palisade");
    install(&mut g, "ice_wall");
    g.corp.points = 4;
    g.runner.hand[0].id = id("s_dobrado").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::Play { uid, cost: 2 }).unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    for _ in 0..12 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().run_effects().encounters, 2);
    assert_eq!(g.runner.clicks, 3);
    bypass_prices(&g, 1);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.runner.clicks, 3);
    assert_eq!(active(&declined).unwrap().passed, 1);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    let receipts: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            crate::Occurrence::Clicks {
                side: Runner,
                amount,
                spent,
            } => Some((amount, spent)),
            _ => None,
        })
        .collect();
    assert_eq!(receipts, [(-1, true)]);
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(active(&g).unwrap().passed, 2);
}

#[test]
fn rehosting_pays_before_choosing_and_keeps_the_trojans_counters() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let trojan = install(&mut g, "botulus");
    install(&mut g, "tranquilizer");
    g.piece_mut(trojan).unwrap().virus = 2;
    g.runner.hand[0].id = id("spree").unwrap();
    let uid = g.runner.hand[0].uid;
    g.apply(Action::Play { uid, cost: 0 }).unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::ApproachIce);
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 2);
    assert_eq!(g.piece(trojan).unwrap().virus, 2);
    let mut prior = g.clone();
    prior.piece_mut(uid).unwrap().power = 3;
    prior.prompt.as_mut().unwrap().effect = crate::Effect::RehostTrojan;
    let mut prior = restore(&prior);
    prior.apply(Action::Select(trojan)).unwrap();
    assert_eq!(prior.piece(uid).unwrap().power, 2);
    let mut g = restore(&g);
    g.apply(Action::Select(trojan)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.piece(uid).unwrap().power, 2);
    g.apply(Action::Select(ice)).unwrap();
    assert_eq!(g.piece(uid).unwrap().power, 2);
    assert_eq!(g.piece(trojan).unwrap().host, Some(ice));
    assert_eq!(g.piece(trojan).unwrap().virus, 2);
}

#[test]
fn first_installed_trash_is_independent_of_access_trash_in_hq() {
    let mut g = table();
    let source = install(&mut g, "hostile_architecture");
    let hand = g.runner.hand.len();
    let hq = g.corp.hand[0].uid;
    g.trash_by(Runner, hq).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand);

    // The asset sees its own trash after the remaining active sources.
    let second = install(&mut g, "ronald_five");
    let clicks = g.runner.clicks;
    g.trash_by(Runner, source).unwrap();
    g.settle().unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.trigger_order(), &[second, source]);
    let mut g = restore(&g);
    g.apply(Action::Select(second)).unwrap();
    assert_eq!(g.runner.hand.len(), hand - 2);
    assert_eq!(g.runner.clicks, clicks - 1);
    let mut g = restore(&g);
    let later = install(&mut g, "hostile_architecture");
    g.trash_by(Runner, later).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), hand - 2);
    assert_eq!(g.runner.clicks, clicks - 2);
}

#[test]
fn tagged_run_end_waits_for_the_corp_and_survives_reopening() {
    let mut g = table();
    let first = install(&mut g, "dedicated_response_team");
    let second = install(&mut g, "dedicated_response_team");
    g.runner.tags = 1;
    let before = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.hand.len(), before);
    let mut g = restore(&g);
    assert_eq!(
        g.actions(),
        [first, second].map(|uid| Encounter(Choice::Order(uid)))
    );
    g.apply(Encounter(Choice::Order(second))).unwrap();
    assert_eq!(g.runner.hand.len(), before - 4);
    assert!(g.run.is_none());
}

#[test]
fn chained_traces_resume_after_payment_without_refiring_or_double_spending() {
    let mut g = table();
    install(&mut g, "caduceus");
    g.corp.credits = 2;
    g.runner.credits = 5;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    pass(&mut g, Window::Fire);
    assert_eq!(g.side, Corp);
    assert_eq!(
        g.actions(),
        [Action::Bid(0), Action::Bid(1), Action::Bid(2)]
    );
    g.apply(Action::Bid(1)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.side, Runner);
    assert_eq!(g.corp.credits, 1);
    g.apply(Action::Bid(2)).unwrap();
    assert_eq!((g.corp.credits, g.runner.credits), (4, 3));
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    assert!(g.actions().contains(&Action::Bid(4)));
    g.apply(Action::Bid(1)).unwrap();
    let mut tie = restore(&g);
    tie.apply(Action::Bid(3)).unwrap();
    assert_eq!(tie.runner.credits, 0);
    assert!(tie.run.is_some());
    assert_eq!(tie.corp.credits, 3);
    g.apply(Action::Bid(2)).unwrap();
    assert_eq!(g.corp.credits, 3);
    assert!(g.run.is_none());
}

#[test]
fn broke_players_must_confirm_ice_traces_and_before_trace_income_runs_once() {
    let mut g = table();
    install(&mut g, "hunter");
    g.runner.credits = 0;
    g.corp.credits = 0;
    let mut paid = g.clone();
    install(&mut paid, "power_tap");
    for (mut g, income) in [(g, 0), (paid, 1)] {
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        pass(&mut g, Window::Fire);
        assert_eq!(g.runner.credits, income);
        assert_eq!(g.actions(), [Action::Bid(0)]);
        g.apply(Action::Bid(0)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.actions().len(), (income + 1) as usize);
        g.apply(Action::Bid(0)).unwrap();
        assert_eq!(g.runner.tags, 1);
        assert_eq!(g.runner.credits, income);
    }
}

#[test]
fn mestnichestvo_spends_only_on_acceptance_and_caps_the_loss_at_the_pool() {
    let mut g = table();
    let ice = install(&mut g, "mestnichestvo");
    g.runner.credits = 2;
    let mut unadvanced = g.clone();
    unadvanced.apply(Action::Run("hq".into())).unwrap();
    pass(&mut unadvanced, Window::EncounterIce);
    assert!(unadvanced.prompt.is_none());

    g.piece_mut(ice).unwrap().advancement = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(g.side, Corp);
    for action in g.actions() {
        assert_eq!(crate::view::action(&g, &action)["pickPurpose"], "optional");
    }
    let mut accepted = restore(&g);
    accepted.apply(Action::Answer(true)).unwrap();
    assert_eq!(accepted.piece(ice).unwrap().advancement, 0);
    assert_eq!(accepted.runner.credits, 0);
    assert_eq!(active(&accepted).unwrap().phase, Window::EncounterIce);

    let mut declined = restore(&g);
    assert_eq!(
        declined.prompt.unwrap().effect,
        Effect::Resolve(Event::Encountered)
    );
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(ice).unwrap().advancement, 1);
    assert_eq!(declined.runner.credits, 2);
}

#[test]
fn smart_bypass_orders_the_pending_copy_even_if_joint_decline_is_displayed_first() {
    let mut g = table();
    install(&mut g, "palisade");
    let copies = [(); 2].map(|_| {
        let uid = install(&mut g, "malandragem");
        g.piece_mut(uid).unwrap().power = 2;
        uid
    });
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    configure(&mut g, [false; 2]);
    g.run.as_mut().unwrap().manual = false;
    let mut menu = g.actions();
    assert!(
        menu.iter()
            .any(|a| matches!(a, Encounter(Choice::SkipBypasses(_))))
    );
    for _ in 0..menu.len() {
        menu.rotate_right(1);
        let i = g.automatic_run_choice(&menu).unwrap();
        assert_eq!(menu[i], Encounter(Choice::Order(copies[0])));
    }
    g.apply(Encounter(Choice::Order(copies[0]))).unwrap();
    assert_eq!(g.run.as_ref().unwrap().focus, Some(copies[0]));
    assert!(g.actions().contains(&Encounter(Choice::BypassPower)));
}

#[test]
fn smart_archives_follows_the_breach_when_the_menu_is_reordered() {
    let mut g = table();
    g.corp.discard = g.corp.hand.split_off(1);
    let first = g.corp.discard[0].uid;
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    let mut menu = g.actions();
    assert!(menu.len() > 1);
    configure(&mut g, [false; 2]);
    for _ in 0..menu.len() {
        menu.rotate_left(1);
        let selected = g.automatic_run_choice(&menu).unwrap();
        assert_eq!(menu[selected], Encounter(Choice::Archives(first)));
    }
}

#[test]
fn smart_archives_and_explicit_access_have_identical_domain_facts() {
    use crate::Occurrence::{Accessed, ArchivesFlipped, RemainingArchives};
    let mut g = table();
    let pile = g.corp.hand.split_off(1);
    g.corp.discard = pile;
    g.corp.discard[0].faceup = false;
    g.begin_recording();
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut manual = g.clone();
    pass(&mut manual, Window::SelectAccess);
    assert_eq!(manual.actions().len(), manual.corp.discard.len());
    let mut ordered = manual.clone();
    let picked = crate::Source::from(&manual.corp.discard[1]);
    manual
        .apply(Encounter(Choice::Archives(picked.uid)))
        .unwrap();
    assert!(manual.activity().events.iter().any(|e| {
        matches!(&e.fact, Accessed {card, direct: false, from, public: true, index: 1, total: Some(n), origin: Some(AccessOrigin::Archives), ..}
            if *card == picked && from == "archives" && *n == manual.corp.discard.len())
    }));

    configure(&mut g, [false; 2]);
    let mut mixed = g.clone();
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert!(g.corp.discard.iter().all(|p| p.faceup));
    // Explicitly pick the same public order and decline each access. These
    // decisions must have the same effects and journal as the shortcut.
    for _ in 0..32 {
        if ordered.run.is_none() {
            break;
        }
        let next = ordered
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Archives(_) | Choice::Leave) | Continue))
            .unwrap();
        ordered.apply(next).unwrap();
    }
    assert!(ordered.run.is_none());
    let facts = |game: &Game| {
        game.activity()
            .events
            .iter()
            .map(|e| e.fact.clone())
            .collect::<Vec<_>>()
    };
    let journal = facts(&g);
    assert_eq!(journal, facts(&ordered));
    assert!(journal.contains(&ArchivesFlipped(g.this_turn.archives_revealed.clone())));
    assert_eq!(
        journal
            .iter()
            .filter(|e| matches!(e, Accessed { .. }))
            .count(),
        g.corp.discard.len()
    );
    assert!(
        !journal
            .iter()
            .any(|e| matches!(e, RemainingArchives { .. }))
    );

    mixed.corp.discard[0].id = id("offworld_office").unwrap();
    mixed.corp.discard[1].id = id("nightmare_archive").unwrap();
    pass(&mut mixed, Window::SelectAccess);
    let [agenda, ambush] = [0, 1].map(|i| Encounter(Choice::Archives(mixed.corp.discard[i].uid)));
    let menu = mixed.legal_actions();
    assert!(menu.contains(&agenda) && menu.contains(&ambush));
    assert_eq!(menu.len(), mixed.corp.discard.len());
    assert_eq!(mixed.actions(), menu);
    assert_eq!(
        active(&mixed).unwrap().breach.total,
        mixed.corp.discard.len()
    );
    assert!(
        !mixed
            .activity()
            .events
            .iter()
            .any(|entry| matches!(entry.fact, Accessed { .. } | RemainingArchives { .. }))
    );
    mixed.apply(agenda).unwrap();
    assert_eq!(mixed.actions(), [Encounter(Choice::Steal)]);
}

/// tests/server/frozenPositions.test.ts:91 (Warehouse). Choosing the
/// only meaningful access is independent of agreeing to steal its agenda.
#[test]
fn smart_archives_opens_the_only_public_agenda_without_paying_for_it() {
    let mut manual = table();
    manual.corp.discard = manual.corp.hand.split_off(2);
    manual.corp.discard[1].id = id("offworld_office").unwrap();
    let agenda = manual.corp.discard[1].uid;
    let mut smart = manual.clone();
    configure(&mut smart, [false; 2]);
    for g in [&mut manual, &mut smart] {
        g.begin_recording();
        g.apply(Action::Run("archives".into())).unwrap();
    }
    pass(&mut manual, Window::SelectAccess);
    let options = manual.legal_actions();
    assert_eq!(options.len(), manual.corp.discard.len());
    assert!(options.contains(&Encounter(Choice::Archives(agenda))));
    manual.apply(Encounter(Choice::Archives(agenda))).unwrap();
    pass(&mut smart, Window::Access);
    assert_eq!(active(&smart).unwrap().breach.access, Some(agenda));
    assert_eq!(smart.runner.points, 0);
    assert_eq!(smart.legal_actions(), manual.legal_actions());
    assert_eq!(smart.legal_actions(), [Encounter(Choice::Steal)]);
    for g in [&mut manual, &mut smart] {
        g.apply(Encounter(Choice::Steal)).unwrap();
        for _ in 0..24 {
            if g.run.is_none() {
                break;
            }
            let next = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Encounter(Choice::Archives(_) | Choice::Leave) | Continue))
                .unwrap();
            g.apply(next).unwrap();
        }
        assert!(g.run.is_none());
        assert_eq!(g.runner.points, 2);
    }
    let facts = |g: &Game| {
        g.activity()
            .events
            .iter()
            .map(|e| e.fact.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(facts(&manual), facts(&smart));
}

#[test]
fn nurse_hanh_counts_only_new_archives_flips_on_each_breach() {
    let position = serde_json::json!({
        "id":"archive-batches", "target":{"kind":"points"}, "side":"runner", "clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "discard":["hedge_fund", {"id":"hedge_fund","faceup":false}],
                "deck":vec!["hedge_fund"; 4]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":2,
                  "deck":vec!["sure_gamble"; 4]},
        "rig":["nurse_hanh"]
    });
    let mut g = serde_json::from_value::<crate::puzzle::Position>(position)
        .unwrap()
        .open()
        .unwrap();
    configure(&mut g, [false; 2]);
    assert!(g.corp.discard[0].faceup && !g.corp.discard[1].faceup);
    for (new, drawn) in [(0, 0), (2, 2), (0, 2), (2, 4)] {
        while g.phase == Phase::Response {
            g.apply(Continue).unwrap();
        }
        g.corp.discard.extend(g.corp.deck.drain(..new));
        g.apply(Action::Run("archives".into())).unwrap();
        while g.run.is_some() {
            g.apply(Continue).unwrap();
        }
        assert!(g.corp.discard.iter().all(|p| p.faceup));
        assert_eq!(g.runner.hand.len(), drawn);
        assert_eq!(
            g.this_turn.archives_revealed.len(),
            if drawn == 0 { 1 } else { new }
        );
    }
    g.begin_turn(Corp).unwrap();
    assert!(g.this_turn.archives_revealed.is_empty());
}

#[test]
fn nurse_hanh_draw_resumes_after_a_private_filter_before_the_first_access() {
    let mut g = table();
    install(&mut g, "nurse_hanh");
    install(&mut g, "the_class_act");
    let before = g.runner.hand.len();
    g.corp.discard = g.corp.deck.drain(..3).collect();
    let agenda = &mut g.corp.discard[0];
    agenda.id = id("offworld_office").unwrap();
    let uid = agenda.uid;
    g.apply(Action::Run("archives".into())).unwrap();
    for _ in 0..20 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert!(g.corp.discard.iter().all(|p| p.faceup));
    assert_eq!(active(&g).unwrap().breach.index, 0);
    let mut g = restore(&g);
    assert_eq!(g.actions().len(), 3);
    assert!(
        crate::view::view(&g, Corp, &[])
            .get("pickHintMessage")
            .is_none()
    );
    let bottom = g.runner.deck[1].uid;
    g.apply(Action::Select(bottom)).unwrap();
    assert_eq!(g.runner.deck.last().unwrap().uid, bottom);
    assert_eq!(g.runner.hand.len(), before + 2);
    assert_eq!(active(&g).unwrap().phase, Window::SelectAccess);
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Archives(uid))).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Steal)]);
    assert_eq!(g.runner.hand.len(), before + 2);
    let frozen = crate::view::view(&g, Runner, &[])["archivesRevealed"].clone();
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert_eq!(g.runner.scored[0].uid, uid);
    assert_eq!(
        crate::view::view(&g, Runner, &[])["archivesRevealed"],
        frozen
    );
}

#[test]
fn a_success_question_keeps_its_focus_while_other_success_triggers_wait() {
    let mut g = table();
    g.runner.identity.id = id("reboot_silhouette_stealth_operative").unwrap();
    let console = install(&mut g, "reboot_desperado");
    let program = install(&mut g, "reboot_pheromones");
    let root = install(&mut g, "pad_campaign");
    g.piece_mut(root).unwrap().rezzed = false;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Success);
    let order = |uid| Encounter(Choice::Order(uid));
    let identity = g.runner.identity.uid;
    assert_eq!(
        g.actions(),
        [order(identity), order(console), order(program)]
    );
    assert!(g.observe(Runner, &g.actions()).unwrap().ordering);
    g.apply(order(identity)).unwrap();
    let g = restore(&g);
    let menu = g.actions();
    let observation = g.observe(Runner, &menu).unwrap();
    assert!(!observation.ordering);
    assert_eq!(observation.focus.unwrap().uid, g.uid(identity));
    assert!(menu.contains(&Action::Select(root)));
    for action in menu {
        let mut branch = restore(&g);
        branch.apply(action).unwrap();
        assert_eq!(branch.actions(), [order(console), order(program)]);
        assert!(branch.observe(Runner, &branch.actions()).unwrap().ordering);
    }
}

#[test]
fn a_successful_access_grant_orders_with_draw_and_survives_its_interruption_once() {
    use crate::Occurrence;
    for (event, cost, bonus) in [("finality", 2, 3), ("tailgate", 3, 2)] {
        let mut g = table();
        let draw = install(&mut g, "dreamnet");
        install(&mut g, "the_class_act");
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id(event).unwrap();
        g.begin_recording();
        g.apply(Action::Play { uid, cost }).unwrap();
        pass(&mut g, Window::Success);
        let order = |source| Encounter(Choice::Order(source));
        assert_eq!(g.actions(), [order(draw), order(uid)], "{event}");
        let success = active(&g).unwrap().trigger_parent.unwrap().id;
        for first in [uid, draw] {
            let mut branch = restore(&g);
            branch.begin_recording();
            branch.apply(order(first)).unwrap();
            assert_eq!(branch.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
            let granted = |g: &Game| {
                g.activity()
                    .events
                    .iter()
                    .filter(|entry| {
                        let Occurrence::ExtraAccess(count) = entry.fact else {
                            return false;
                        };
                        assert_eq!(count, bonus);
                        assert_eq!(entry.origin.cause.source().unwrap().uid, uid);
                        assert_eq!(entry.parent, Some(success));
                        true
                    })
                    .count()
            };
            assert_eq!(granted(&branch), usize::from(first == uid));
            let mut resumed = restore(&branch);
            resumed.begin_recording();
            resumed
                .apply(Action::Select(resumed.runner.deck[0].uid))
                .unwrap();
            assert_eq!(granted(&resumed), usize::from(first == draw));
            let run = active(&resumed).unwrap();
            assert_eq!(run.phase, Window::Access);
            assert_eq!(run.breach.total, bonus + 1);
        }
    }
}

#[test]
fn a_passive_breach_bonus_has_no_success_order_of_its_own() {
    for event in ["the_makers_eye", "legwork"] {
        let mut g = table();
        install(&mut g, "dreamnet");
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id(event).unwrap();
        let original = g.runner.hand.len();
        g.apply(Action::Play { uid, cost: 2 }).unwrap();
        pass(&mut g, Window::Access);
        assert_eq!(g.runner.hand.len(), original);
        assert_eq!(active(&g).unwrap().breach.total, 3, "{event}");
    }
}

#[test]
fn success_draws_and_counters_skip_ordering_only_when_independent() {
    for (manual, filter) in [(false, false), (true, false), (false, true)] {
        let mut g = table();
        configure(&mut g, [manual; 2]);
        let hardware = install(&mut g, "pennyshaver");
        if filter {
            install(&mut g, "the_class_act");
        }
        let original = g.runner.hand.len();
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("jailbreak").unwrap();
        g.begin_recording();
        g.apply(Action::Play { uid, cost: 0 }).unwrap();
        g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
            .unwrap();
        if manual || filter {
            pass(&mut g, Window::Success);
            assert_eq!(g.piece(hardware).unwrap().credits, 0);
            assert!(g.actions().contains(&Encounter(Choice::Order(uid))));
            assert!(g.actions().contains(&Encounter(Choice::Order(hardware))));
            let run = active(&g).unwrap();
            let (start, success) = (run.started.unwrap(), run.trigger_parent.unwrap());
            assert!(g.activity().events.iter().any(|e| {
                e.id == success.id
                    && e.parent == Some(start.id)
                    && matches!(e.fact, crate::Occurrence::SuccessfulRun(_))
            }));
            let mut resumed = restore(&g);
            resumed.begin_recording();
            assert!(
                resumed
                    .pending_receipts()
                    .any(|r| r == crate::Receipt::Event(success.id))
            );
            resumed.apply(Encounter(Choice::Order(hardware))).unwrap();
            assert!(resumed.activity().events.iter().any(|e| {
                e.parent == Some(success.id)
                    && matches!(e.fact, crate::Occurrence::Counter {
                    card, kind: crate::CounterKind::Credits, delta: 1, ..
                } if card.uid == hardware)
            }));
        } else {
            pass(&mut g, Window::Access);
            assert_eq!(g.piece(hardware).unwrap().credits, 1);
            assert_eq!(g.runner.hand.len(), original);
            assert_eq!(active(&g).unwrap().breach.total, 2);
        }
    }
}

#[test]
fn scheduled_success_resumes_across_questions_unless_an_install_removed_a_source() {
    use crate::runner::{Choice as Pick, Mode, resource::Choice as Reward};
    let mut g = table();
    let console = install(&mut g, "pennyshaver");
    let draw = install(&mut g, "dreamnet");
    let virus = install(&mut g, "leech");
    install(&mut g, "the_class_act");
    g.runner.hand[0].id = id("bahia_bands").unwrap();
    g.runner.hand[1].id = id("endurance").unwrap();
    let event = g.runner.hand[0].uid;
    let replacement = g.runner.hand[1].uid;
    g.apply(Action::Play {
        uid: event,
        cost: 2,
    })
    .unwrap();
    g.apply(Action::Runner(Pick::Run("hq".into()))).unwrap();
    pass(&mut g, Window::Success);
    let order = |uid| Encounter(Choice::Order(uid));
    g.apply_order(
        &[event, draw, virus, console].map(order),
        TriggerPlan::Order,
    )
    .unwrap();
    let mode = |key| Action::Runner(Pick::Mode(key));
    let mut changed = restore(&g);
    changed.apply(mode(Mode::Install)).unwrap();
    changed
        .apply(Action::Runner(Pick::Resource(Reward::Card(replacement))))
        .unwrap();
    changed.apply(mode(Mode::RemoveTags)).unwrap();
    assert!(!changed.requires_schedule_reader());
    assert_eq!(changed.actions(), [order(draw), order(virus)]);
    assert!(changed.runner.discard.iter().any(|p| p.uid == console));

    // Isolate the lifetime check during the same nested question. The
    // installation that observed success is gone even though the exact
    // same program is back in the rig before its turn in the order.
    let mut returned = restore(&g);
    let old = returned.piece(virus).unwrap().installation_id();
    let copy = returned.take(virus).unwrap();
    returned.rig.push(copy);
    let mut returned = restore(&returned);
    assert!(old.in_rig(&returned).is_none());
    assert_eq!(returned.uid(virus), g.uid(virus));
    returned.apply(mode(Mode::RemoveTags)).unwrap();
    returned.apply(mode(Mode::TrashBudget)).unwrap();
    assert!(!returned.requires_schedule_reader());
    assert_eq!(returned.actions(), [order(console), order(draw)]);
    assert_eq!(returned.piece(virus).unwrap().virus, 0);

    g.apply(mode(Mode::RemoveTags)).unwrap();
    g.apply(mode(Mode::TrashBudget)).unwrap();
    assert_eq!(g.prompt.unwrap().effect, Effect::BottomBeforeDraw(1));
    assert_eq!(g.piece(console).unwrap().credits, 0);
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    g = restore(&g);
    g.apply(Action::Select(g.runner.deck[0].uid)).unwrap();
    assert!(!g.requires_schedule_reader());
    assert_eq!(g.piece(console).unwrap().credits, 1);
    assert_eq!(g.piece(virus).unwrap().virus, 1);
    assert_eq!(active(&g).unwrap().phase, Window::Access);
}

#[test]
fn smart_approach_defers_an_unaffordable_optional_toll_without_answering_the_runner() {
    let mut g = table();
    let corp = install(&mut g, "anoetic_void");
    let runner = install(&mut g, "manegarm_skunkworks");
    g.corp.credits = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachOrder);
    let mut manual = restore(&g);
    let menu = manual.actions();
    assert_eq!(g.side, Corp);
    assert!(menu.contains(&Encounter(Choice::Order(corp))));
    assert_eq!(manual.automatic_run_choice(&menu), None);
    g.manual_windows[Corp as usize] = false;
    assert_eq!(manual.legal_actions(), g.legal_actions());
    assert_eq!(g.actions(), menu);
    let picked = menu[g.automatic_run_choice(&menu).unwrap()].clone();
    assert_eq!(picked, Encounter(Choice::Order(runner)));
    let mut ready = restore(&g);
    ready.corp.credits = 2;
    assert_eq!(ready.automatic_run_choice(&menu), None);

    manual.apply(picked).unwrap();
    g.resolve_forced().unwrap();
    assert_eq!(g.actions(), manual.actions());
    assert_eq!(g.side, Runner);
    assert_eq!(active(&g).unwrap().focus, Some(runner));
    assert!(g.actions().contains(&Encounter(Choice::Pay(5))));
    assert_eq!(g.runner.credits, 12);
    assert!(active(&g).unwrap().pending.iter().any(|t| t.uid == corp));
}

#[test]
fn scheduled_approach_stays_private_during_runner_payment_and_expires_on_end() {
    let mut g = table();
    let corp = install(&mut g, "anoetic_void");
    let runner = install(&mut g, "manegarm_skunkworks");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachOrder);
    assert_eq!(g.side, Corp);
    let picks = [runner, corp].map(|uid| Encounter(Choice::Order(uid)));
    g.apply_order(&picks, TriggerPlan::Order).unwrap();
    assert_eq!(g.side, Runner);
    assert!(g.requires_schedule_reader());
    assert!(g.queued_order(Runner).is_none());
    assert!(g.cancel_order(Runner).is_err());
    let mut ended = restore(&g);
    ended.apply(Encounter(Choice::EndRun)).unwrap();
    assert!(ended.run.is_none());
    assert!(!ended.requires_schedule_reader());

    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(active(&g).unwrap().focus, Some(corp));
    assert!(!g.requires_schedule_reader());
}

#[test]
fn a_run_event_stopped_by_ice_resolves_on_the_outcome_after_restore() {
    use crate::Occurrence;
    let mut g = table();
    let ice = install(&mut g, "ice_wall");
    let uid = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("dirty_laundry").unwrap();
    g.begin_recording();
    g.apply(Action::Play { uid, cost: 2 }).unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::EncounterIce);
    let play = active(&g).unwrap().started.unwrap().origin;

    let mut g = restore(&g);
    g.begin_recording();
    for _ in 0..8 {
        if g.run.is_none() {
            break;
        }
        g.apply(Continue).unwrap();
    }
    let entries = &g.activity().events;
    let end = entries
        .iter()
        .find(|e| {
            matches!(e.fact, Occurrence::RunEnded {
        successful: false, via: Some(p), ..
    } if p.uid == ice)
        })
        .unwrap();
    let resolve = entries
        .iter()
        .find(|e| {
            matches!(e.fact, Occurrence::Resolved {
        card, by: Some(id), ..
    } if card.uid == uid && id == end.id)
        })
        .unwrap();
    assert_eq!(resolve.origin, play);
    assert_ne!(resolve.origin, end.origin);
}

#[test]
fn scheduled_run_end_preserves_event_income_between_optional_reactions() {
    let mut g = table();
    g.runner.identity.id = id("zahya_sadeghi_versatile_smuggler").unwrap();
    let program = install(&mut g, "conduit");
    let event = g.runner.hand[0].uid;
    g.runner.hand[0].id = id("dirty_laundry").unwrap();
    g.begin_recording();
    g.apply(Action::Play {
        uid: event,
        cost: 2,
    })
    .unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("rd".into())))
        .unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    let credits = g.runner.credits;
    let ended = active(&g).unwrap().trigger_parent.unwrap();
    let play = active(&g).unwrap().initiating_play().unwrap();
    assert!(g.activity().events.iter().any(|e| e.id == ended.id
        && matches!(
            e.fact,
            crate::Occurrence::RunEnded {
                successful: true,
                ..
            }
        )));
    let picks = [program, event, g.runner.identity.uid].map(|uid| Encounter(Choice::Order(uid)));
    g.apply_order(&picks, TriggerPlan::Order).unwrap();
    assert_eq!(g.runner.credits, credits);
    g = restore(&g);
    g.begin_recording();
    assert!(
        g.pending_receipts()
            .any(|r| r == crate::Receipt::Event(ended.id))
    );
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(program).unwrap().virus, 1);
    assert_eq!(g.runner.credits, credits + 5);
    assert!(g.activity().events.iter().any(|e| {
        e.parent == Some(ended.id)
            && e.origin == play
            && matches!(&e.fact, crate::Occurrence::Credits(t)
            if t.side == Runner && t.delta == 5)
    }));
    g.apply(Action::Runner(crate::runner::Choice::Confirm(true)))
        .unwrap();
    assert_eq!(g.runner.credits, credits + 6);
    assert!(g.activity().events.iter().any(|e| {
        e.origin != play
            && matches!(&e.fact, crate::Occurrence::Credits(t)
            if t.side == Runner && t.delta == 1)
    }));
    assert!(g.run.is_none());
    assert!(!g.requires_schedule_reader());
}

#[test]
fn a_paid_break_resumes_without_buying_the_second_row() {
    let mut g = table();
    install(&mut g, "bran_1_0");
    let cleaver = install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    while !g
        .actions()
        .iter()
        .any(|a| matches!(a, Encounter(Choice::Break { .. })))
    {
        let pump = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Pump { .. })))
            .unwrap();
        g.apply(pump).unwrap();
    }
    let credits = g.runner.credits;
    g.apply(Encounter(Choice::Break {
        uid: cleaver,
        cost: 1,
        count: trace7_cards::ice::BreakLimit::Fixed(2),
    }))
    .unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Encounter(Choice::Done)));
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    assert_eq!(g.runner.credits, credits - 1);
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
    let mut card = g.corp.hand[0].clone();
    card.id = id("tithe").unwrap();
    g.corp.hand[0] = card.clone();
    pass(&mut g, Window::InwardInstall);
    assert_eq!(g.side, Corp);
    g.apply(Encounter(Choice::InstallIce(card.uid))).unwrap();
    assert_eq!(g.phase, Phase::Replace);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&g).unwrap().position, 2);
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(card.uid));
    assert_eq!(
        strength(&g, cleaver),
        g.piece(cleaver).unwrap().id.card().strength
    );
}

#[test]
fn chosen_hq_access_resumes_without_rerolling_or_offering_the_first_card_twice() {
    let mut g = table();
    install(&mut g, "docklands_pass");
    g.apply(Action::Run("hq".into())).unwrap();
    let source = g.corp.identity.uid;
    g.effects(
        Corp,
        source,
        &[Effect::Corp(trace7_cards::CorpEffect::GrantHqSelection)],
    )
    .unwrap();
    g.settle().unwrap();
    for _ in 0..12 {
        if g.phase == crate::Phase::Choice {
            break;
        }
        g.apply(Continue).unwrap();
    }
    assert_eq!(g.side, Corp);
    assert!(active(&g).unwrap().known_hq().is_empty());
    let first = g.corp.hand[0].uid;
    let next = g.corp.hand[1].uid;
    let random = g.random_index;
    let mut g = restore(&g);
    assert!(g.actions().contains(&Action::Select(first)));
    g.apply(Action::Select(first)).unwrap();
    assert_eq!(active(&g).unwrap().breach.access, Some(first));
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.side, Corp);
    assert!(!g.actions().contains(&Action::Select(first)));
    g.apply(Action::Select(next)).unwrap();
    assert_eq!(active(&g).unwrap().breach.access, Some(next));
    assert_eq!(g.random_index, random);
    assert_eq!(active(&g).unwrap().known_hq(), [first, next]);
}

#[test]
fn hq_access_is_without_replacement_and_deterministic_across_saves() {
    let mut g = table();
    install(&mut g, "docklands_pass");
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Access);
    let first = active(&g).unwrap().breach.access;
    assert!(access_visible(&g, Corp));
    assert_eq!(active(&g).unwrap().breach.total, 2);
    let runner_hand_grants = |g: &Game| {
        let mut handles = Vec::new();
        crate::visibility::visit_slots(g, Runner, |handle, zone, print, _| {
            if zone == "hand" && print.is_some_and(|id| id.card().side == Corp) {
                handles.push(handle);
            }
        });
        handles
    };
    assert_eq!(
        runner_hand_grants(&g),
        [g.piece(first.unwrap()).unwrap().handle]
    );
    let mut other = restore(&g);
    for state in [&mut g, &mut other] {
        state.apply(Encounter(Choice::Leave)).unwrap();
        assert_ne!(active(state).unwrap().breach.access, first);
    }
    assert_eq!(
        active(&g).unwrap().known_hq(),
        active(&other).unwrap().known_hq()
    );
    assert_eq!(runner_hand_grants(&g).len(), 2);
    assert_eq!(runner_hand_grants(&g), runner_hand_grants(&other));
    assert_eq!(g.random_index, other.random_index);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
    assert!(runner_hand_grants(&g).is_empty());
    // Both copies have the same print. The final board no longer carries
    // either access, but each physical copy and step must still be present.
    let cards: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Accessed {
                card,
                direct: false,
                from,
                index,
                total: Some(2),
                public: true,
                origin: Some(AccessOrigin::Hand),
                ..
            } if from == "hq" => Some((*card, *index)),
            _ => None,
        })
        .collect();
    assert_eq!(cards.len(), 2);
    assert_eq!(cards[0].0.print, cards[1].0.print);
    assert_ne!(cards[0].0.uid, cards[1].0.uid);
    assert_eq!((cards[0].1, cards[1].1), (1, 2));
}

#[test]
fn hidden_rd_order_exposes_only_the_root_and_defers_ambush_until_access() {
    let mut g = table();
    let uid = install(&mut g, "urtica_cipher");
    let mut card = g.server_mut("hq").unwrap().root.pop().unwrap();
    card.rezzed = false;
    card.advancement = 1;
    g.server_mut("rd").unwrap().root.push(card);
    g.begin_recording();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Root(uid)), Encounter(Choice::Central)]
    );
    let hand = g.runner.hand.len();
    g.apply(Encounter(Choice::Central)).unwrap();
    assert!(!access_visible(&g, Corp));
    assert!(access_visible(&g, Runner));
    assert_eq!(g.runner.hand.len(), hand);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(access_visible(&g, Corp));
    assert_eq!(g.runner.hand.len(), hand - 3);
    assert!(g.activity().events.iter().any(|e| matches!(
        e.fact,
        crate::Occurrence::Damage {
            amount: 3,
            formula: Some(crate::cards::behavior::DamageFormula {
                base: 2,
                bonus: 1,
                reason: crate::cards::behavior::DamageBonus::Advancement
            }),
            ..
        }
    )));
    assert_eq!(active(&g).unwrap().breach.access, Some(uid));
    let seen: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Accessed {
                card,
                direct: false,
                from,
                index,
                public,
                total: Some(2),
                origin,
                ..
            } if from == "rd" => Some((card.uid, *index, *public, *origin)),
            _ => None,
        })
        .collect();
    assert_eq!(
        seen,
        [
            (g.corp.deck[0].uid, 1, false, Some(AccessOrigin::Deck)),
            (uid, 2, true, Some(AccessOrigin::Installed))
        ]
    );
}

#[test]
fn agenda_access_is_public_even_after_the_revealing_asset_has_scored_itself() {
    let mut g = table();
    let observer = install(&mut g, "franchise_city");
    g.corp.deck[0].id = id("offworld_office").unwrap();
    let agenda = crate::Source::from(&g.corp.deck[0]);
    g.begin_recording();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    assert!(g.corp.scored.iter().any(|p| p.uid == observer));
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert!(g.activity().events.iter().any(|e| {
        matches!(&e.fact, crate::Occurrence::Accessed {card, direct: false, from, index: 1, public: true, total: Some(1), ..}
            if *card == agenda && from == "rd")
    }));
}

#[test]
fn trashing_a_persistent_upgrade_does_not_prevent_its_run_end_tags() {
    let mut g = table();
    let upgrade = install(&mut g, "amaze_amusements");
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(upgrade))).unwrap();
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert_eq!(g.runner.tags, 0);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.runner.tags, 2);
    assert_eq!(g.runner.points, 2);
}

#[test]
fn replacing_unrezzed_ice_can_make_an_unaffordable_install_free() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 2;
    g.corp.credits = 0;
    let existing = install(&mut g, "tithe");
    g.piece_mut(existing).unwrap().rezzed = false;
    g.corp.hand[0].id = id("bran_1_0").unwrap();
    let incoming = g.corp.hand[0].uid;
    g.apply(Action::Install {
        uid: incoming,
        cost: 1,
        server: Some("hq".into()),
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(existing)]);
    let mut g = restore(&g);
    g.apply(Action::Select(existing)).unwrap();
    assert_eq!(g.corp.clicks, 1);
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, incoming);
    assert!(!g.corp.discard[0].faceup);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn a_paid_response_interrupts_an_early_answer_before_any_payment() {
    let mut g = table();
    configure(&mut g, [false; 2]);
    let source = install(&mut g, "manegarm_skunkworks");
    let upgrade = install(&mut g, "amaze_amusements");
    g.piece_mut(upgrade).unwrap().rezzed = false;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachServer);
    assert_eq!(early(&g), Some(source));
    let credits = g.runner.credits;
    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.credits, credits);
    let mut interrupted = restore(&g);
    // A stale consent in a recovered position cannot transfer to a
    // subsequent installation of the very same physical copy.
    let mut changed = restore(&g);
    let mut copy = changed.take(source).unwrap();
    changed.rotate(&mut copy);
    changed.server_mut("hq").unwrap().root.push(copy);
    assert!(changed.approach_answer(Runner).is_none());
    changed.begin_recording();
    changed.apply(Continue).unwrap();
    assert!(!changed.answer_committed());
    assert_eq!(changed.runner.credits, credits);
    assert_eq!(active(&changed).unwrap().phase, Window::ApproachCost);
    g.begin_recording();
    let previous = g.disclosure();
    g.apply(Continue).unwrap();
    assert!(g.answer_committed());
    assert!(!g.reversible_since(previous));
    assert_eq!(g.runner.credits, credits - 5);
    let rez = interrupted
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..} if *uid==upgrade))
        .unwrap();
    interrupted.apply(rez).unwrap();
    assert_eq!(interrupted.runner.credits, credits);
    pass(&mut interrupted, Window::ApproachCost);
    interrupted.apply(Encounter(Choice::EndRun)).unwrap();
    assert_eq!(interrupted.runner.credits, credits);
    assert!(interrupted.this_turn.successful.is_empty());
}

#[test]
fn only_the_lone_remaining_grip_cost_is_automatic_in_smart_timing() {
    let mut g = table();
    let tool = install(&mut g, "carnivore");
    g.runner.hand.truncate(2);
    let [first, last] = [1, 0].map(|i| g.runner.hand[i].uid);
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let target = active(&g).unwrap().breach.access.unwrap();
    let pay = Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    });
    for manual in [false, true] {
        let mut trial = g.clone();
        configure(&mut trial, [false, manual]);
        trial.apply(pay.clone()).unwrap();
        let picker = crate::view::view(&trial, Runner, &trial.actions());
        assert_eq!(
            picker["promptMessage"],
            serde_json::json!({"key":"Trash {0} cards from your grip","args":{"0":2}})
        );
        assert_eq!(
            picker["pickHintMessage"]["args"]["0"]["args"]["0"],
            "Hedge Fund"
        );
        assert_eq!(picker["actions"][0]["pickVerbMessage"]["key"], "Trash");
        assert_eq!(
            trial.actions(),
            [Action::Select(last), Action::Select(first)]
        );
        trial.apply(Action::Select(first)).unwrap();
        if manual {
            assert_eq!(trial.actions(), [Action::Select(last)]);
            assert!(trial.runner.discard.is_empty());
            assert_eq!(trial.corp.deck[0].uid, target);
            trial = restore(&trial);
            let actor = crate::view::view(&trial, Runner, &trial.actions());
            assert_eq!(actor["pickProgress"]["picked"][0], trial.uid(first));
            let other = crate::view::view(&trial, Corp, &[]);
            for field in [
                "focus",
                "pickProgress",
                "pickHintMessage",
                "promptMessage",
                "accessing",
            ] {
                assert!(other.get(field).is_none());
            }
            trial.apply(Action::Select(last)).unwrap();
        }
        assert!(trial.runner.hand.is_empty());
        assert_eq!(trial.runner.discard.len(), 2);
        assert_eq!(trial.corp.discard.last().unwrap().uid, target);
    }
}

#[test]
fn the_accessed_copy_waits_for_grip_cost_reactions_across_restore() {
    use crate::runner::{Choice as Reply, Pending};
    let mut g = table();
    let tool = install(&mut g, "carnivore");
    g.runner.hand[0].id = id("steelskin_scarring").unwrap();
    let [first, second] = [0, 1].map(|i| g.runner.hand[i].uid);
    let target = g.corp.deck[0].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    }))
    .unwrap();
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(second)).unwrap();
    assert!(matches!(g.runner_pending, Some(Pending::TrashReward { source,.. }) if source==first));
    assert_eq!(
        g.runner.discard.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [first, second]
    );
    assert_eq!(g.accessed_card(), Some(target));
    assert_eq!(g.corp.deck[0].uid, target);
    assert!(g.corp.discard.is_empty());
    assert!(!access_visible(&g, Corp));
    for take in [true, false] {
        let mut next = restore(&g);
        next.apply(Action::Runner(Reply::Confirm(take))).unwrap();
        assert_eq!(
            next.runner.hand.len(),
            g.runner.hand.len() + if take { 2 } else { 0 }
        );
        assert_eq!(next.runner.discard.len(), 2);
        assert_eq!(next.corp.discard.len(), 1);
        assert_eq!(next.corp.discard[0].uid, target);
        assert!(next.accessed_card().is_none());
    }
}

#[test]
fn grip_cost_and_trash_bonus_survive_a_save_without_leaking_rd() {
    let mut g = table();
    let tool = install(&mut g, "carnivore");
    g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    let credits = g.runner.credits;
    let size = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let target = active(&g).unwrap().breach.access.unwrap();
    g.apply(Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    }))
    .unwrap();
    let first = g.runner.hand[0].uid;
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    assert!(!access_visible(&g, Corp));
    g.apply(Action::Select(g.runner.hand[1].uid)).unwrap();
    assert_eq!(g.corp.discard.last().unwrap().uid, target);
    assert_eq!(g.runner.discard.len(), 2);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.runner.hand.len(), size - 1);
    assert_eq!(g.piece(tool).unwrap().used, Some(g.serial));
}

#[test]
fn dynamic_end_rows_precede_the_printed_self_trash() {
    let mut g = table();
    let uid = install(&mut g, "envelopment");
    g.piece_mut(uid).unwrap().power = 2;
    install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().subs.len(), 3);
    let mut early = restore(&g);
    early.apply(Continue).unwrap();
    early.apply(Continue).unwrap();
    assert!(early.run.is_none());
    assert!(early.piece(uid).unwrap().rezzed);
    let sub = |g: &Game| {
        g.actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Break { .. })))
    };
    while sub(&g).is_none() {
        let pump = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Pump { .. })))
            .unwrap();
        g.apply(pump).unwrap();
    }
    g.apply(sub(&g).unwrap()).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(g.corp.discard.last().unwrap().uid, uid);
    assert!(g.server("hq").unwrap().ice.is_empty());
}

#[test]
fn hq_limit_forbids_a_second_break_even_with_another_decoder() {
    let mut g = table();
    install(&mut g, "afshar");
    install(&mut g, "unity");
    install(&mut g, "buzzsaw");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Encounter(Choice::FullBreak { .. })))
    );
    let first = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break { .. })))
        .unwrap();
    g.apply(first).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().iter().any(|a| matches!(
        a,
        Encounter(Choice::Break { .. } | Choice::FullBreak { .. })
    )));
    let credits = g.runner.credits;
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.credits, credits - 2);
}

#[test]
fn movement_commit_counts_each_passed_ice_even_on_a_failed_run() {
    let mut g = table();
    configure(&mut g, [false; 2]);
    let ice = install(&mut g, "tithe");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.runner.hand[0].id = id("bravado").unwrap();
    let event = g.runner.hand[0].uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==event))
        .unwrap();
    g.apply(action).unwrap();
    let credits = g.runner.credits;
    pass(&mut g, Window::Movement);
    let offer = g.actions();
    assert!(offer.contains(&Encounter(Choice::JackOut)));
    configure(&mut g, [true; 2]);
    assert_eq!(g.actions(), offer);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert!(g.this_turn.successful.is_empty());
    assert_eq!(g.runner.credits, credits + 7);
}

#[test]
fn a_new_prefix_does_not_take_credit_for_the_printed_decoder_break() {
    for decoder_first in [false, true] {
        let mut g = table();
        let ice = install(&mut g, "virtual_service_agent");
        let edge = install(&mut g, "kongamato");
        let decoder = install(&mut g, "unity");
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        for first in [true, false] {
            if !first {
                grants::add_prefix(&mut g, ice, id("marker").unwrap()).unwrap();
                g = restore(&g);
            }
            let action = if first == decoder_first {
                g.actions()
                    .into_iter()
                    .find(|a| {
                        matches!(a,
                    Encounter(Choice::FullBreak { uid, .. }) if *uid == decoder)
                    })
                    .unwrap()
            } else {
                Action::Ability {
                    uid: edge,
                    index: 0,
                }
            };
            g.apply(action).unwrap();
        }
        pass(&mut g, Window::Movement);
        assert_eq!(g.runner.tags, if decoder_first { 0 } else { 1 });
    }
}

#[test]
fn decoder_and_power_breaks_are_distinct_for_pass_abilities() {
    let mut g = table();
    install(&mut g, "virtual_service_agent");
    let boat = install(&mut g, "endurance");
    g.piece_mut(boat).unwrap().power = 3;
    let unity = install(&mut g, "unity");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut decoder = restore(&g);
    let full = decoder
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { uid, .. }) if *uid == unity))
        .unwrap();
    decoder.apply(full).unwrap();
    pass(&mut decoder, Window::Movement);
    assert_eq!(decoder.runner.tags, 0);
    g.apply(Action::Ability {
        uid: boat,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(boat).unwrap().power, 1);
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.piece(boat).unwrap().power, 2);
}

#[test]
fn returning_the_approached_ice_keeps_priority_but_does_not_count_as_a_pass() {
    let mut g = table();
    g.runner.identity.id = id("khan_savvy_skiptracer").unwrap();
    g.corp.credits = 10;
    let inner = install(&mut g, "palisade");
    let outer = install(&mut g, "himitsu_bako");
    let upgrade = install(&mut g, "ash_2x3zb9cy");
    for uid in [inner, outer, upgrade] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(outer));
    g.apply(Continue).unwrap();
    g.apply(Action::Rez {
        uid: outer,
        cost: 2,
    })
    .unwrap();
    g.apply(Action::Ability {
        uid: outer,
        index: 0,
    })
    .unwrap();

    let mut g = restore(&g);
    assert!(g.corp.hand.iter().any(|c| c.uid == outer));
    let menu = g.actions();
    assert!(menu.contains(&Action::Rez {
        uid: upgrade,
        cost: 2
    }));
    assert!(
        !menu
            .iter()
            .any(|a| matches!(a, Action::Rez { uid, .. } if *uid == outer || *uid == inner))
    );
    let view = g.observe(Corp, &menu).unwrap();
    assert_eq!(view.phase, "approach-ice");
    assert_eq!(view.window, Some("approach-ice"));
    assert_eq!(view.run.unwrap().phase, "movement");

    pass(&mut g, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 0);
    assert_ne!(g.runner.identity.used, Some(g.serial));
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(inner));
    pass(&mut g, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 1);
    assert_eq!(g.runner.identity.used, Some(g.serial));
}

#[test]
fn trash_reactions_resolve_before_the_paid_encounter_becomes_displaced() {
    let mut g = table();
    g.corp.identity.id = id("nbn_controlling_the_message").unwrap();
    let ice = install(&mut g, "pop_up_window");
    let crew = install(&mut g, "arruaceiras_crew");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let credits = g.runner.credits;
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.corp.discard.last().unwrap().uid, ice);
    assert_eq!(g.runner.discard.last().unwrap().uid, crew);
    let mut g = restore(&g);
    let menu = g.actions();
    assert!(menu.contains(&Action::Answer(true)));
    assert_eq!(
        g.observe(Corp, &menu).unwrap().run.unwrap().phase,
        "encounter-ice"
    );
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&g).unwrap().phase, Window::Displaced);
    assert_eq!(g.phase_name(), "encounter-ice");
    assert_eq!(g.runner.credits, credits - 2);
    pass(&mut g, Window::Movement);
    assert_eq!(active(&g).unwrap().passed, 0);
}

#[test]
fn trashing_the_encountered_ice_preserves_manual_priority_and_skips_pass_effects() {
    let mut g = table();
    let ice = install(&mut g, "virtual_service_agent");
    let crew = install(&mut g, "arruaceiras_crew");
    let money = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    assert!(!g.actions().contains(&Action::Ability {
        uid: crew,
        index: 0
    }));
    assert!(strength(&g, ice).unwrap() <= 0);
    let mut replacement = restore(&g);
    replacement.corp.identity.id = id("skorpios_defense_systems_persuasive_power").unwrap();
    replacement
        .apply(Action::Ability {
            uid: crew,
            index: 1,
        })
        .unwrap();
    assert_eq!(replacement.side, Corp);
    assert_eq!(replacement.runner.credits, money - 2);
    assert_eq!(active(&replacement).unwrap().phase, Window::EncounterIce);
    assert!(replacement.corp.discard.is_empty());
    for answer in [Action::Answer(false), Action::Select(crew)] {
        let mut resumed = restore(&replacement);
        resumed.apply(answer).unwrap();
        assert_eq!(resumed.runner.credits, money - 2);
        assert_eq!(resumed.corp.discard.last().unwrap().uid, ice);
        // The encounter still has a paid window after the ice leaves.
        assert_eq!(active(&resumed).unwrap().phase, Window::Displaced);
        assert_eq!(resumed.phase_name(), "encounter-ice");
        pass(&mut resumed, Window::Movement);
        assert_eq!(resumed.runner.tags, 1);
    }
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert_eq!(g.phase_name(), "encounter-ice");
    assert_eq!(active(&g).unwrap().phase.name(), "movement");
    let mut g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.credits, money - 2);
    assert_eq!(g.runner.discard.last().unwrap().uid, crew);
    assert_eq!(g.corp.discard.last().unwrap().uid, ice);
}

#[test]
fn bioroid_breaks_apply_to_next_turn_and_derezzing_can_lock_them() {
    let mut g = table();
    install(&mut g, "tyr");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut locked = restore(&g);
    let source = install(&mut locked, "hakarl_1_0");
    let lock = crate::Source::from(locked.piece(source).unwrap());
    locked.turn_effects.printed_ice_locks.push(lock);
    let spend = Encounter(Choice::ClickBreak(1));
    assert!(!locked.actions().contains(&spend));
    g.apply(spend).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.runner.core, 0);
    assert_eq!(g.corp.credits, credits + 3);
    g.begin_turn(Corp).unwrap();
    assert_eq!(g.corp.clicks, 4);
    g.begin_turn(Runner).unwrap();
    assert_eq!(g.runner.clicks, 4);
}

mod movement;
mod printed;
mod prior_access;
mod programs;
mod roots;
mod routes;
mod subroutines;
mod upgrades;

#[test]
fn first_tag_prevention_is_per_run_and_never_applies_to_a_tag_paid_as_cost() {
    let mut g = table();
    g.runner.identity.id = id("jesminder_sareen_girl_behind_the_curtain").unwrap();
    g.tag(1).unwrap();
    assert_eq!(g.runner.tags, 1);
    g.apply(Action::Run("archives".into())).unwrap();
    assert!(g.cannot_pay_tag());
    g.unpreventable_tag(1).unwrap();
    assert!(g.cannot_pay_tag());
    g.tag(2).unwrap();
    // The mandatory prevention resolves through the same BeforeTag window
    // as optional responses. Restore while the batch is still pending.
    let mut g = restore(&g);
    g.settle().unwrap();
    assert_eq!(g.runner.tags, 3);
    let mut g = restore(&g);
    assert!(!g.cannot_pay_tag());
    g.tag(1).unwrap();
    assert_eq!(g.runner.tags, 4);
}

#[test]
fn remote_success_does_not_spend_the_first_central_or_first_hq_reward() {
    let mut g = table();
    g.runner.identity.id = id("liza_talking_thunder_prominent_legislator").unwrap();
    let hardware = install(&mut g, "pan_weave");
    g.this_turn.successful.push("remote1".into());
    let hand = g.runner.hand.len();
    let credits = g.runner.credits;
    let corp = g.corp.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Success);
    assert!(g.actions().contains(&Encounter(Choice::Order(hardware))));
    g.apply(Encounter(Choice::Order(hardware))).unwrap();
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.corp.credits, corp - 1);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.hand.len(), hand + 2);
}

#[test]
fn marked_breaker_defers_the_choice_of_heap_copy_until_a_successful_run_ends() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    let tool = install(&mut g, "boomerang");
    let other = install(&mut g, "boomerang");
    g.trash_by(Corp, other).unwrap();
    g.trigger(tool, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Pick(ice)))
        .unwrap();
    let mut g = restore(&g);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let use_tool = Action::Ability {
        uid: tool,
        index: 0,
    };
    let mut unlinked = g.clone();
    unlinked.runner_state.marked_ice[0].1 = None;
    assert!(!unlinked.actions().contains(&use_tool));
    g.apply(use_tool).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == tool));
    let mut aborted = restore(&g);
    finish(&mut aborted).unwrap();
    aborted.settle().unwrap();
    assert!(aborted.runner_pending.is_none());
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    let mut g = restore(&g);
    let pick = |uid| Action::Runner(crate::runner::Choice::Pick(uid));
    assert!(g.actions().contains(&pick(tool)));
    assert!(g.actions().contains(&pick(other)));
    assert!(
        g.actions()
            .contains(&Action::Runner(crate::runner::Choice::Pass))
    );
    g.apply(pick(other)).unwrap();
    assert!(g.runner.deck.iter().any(|p| p.uid == other));
    assert!(g.runner.discard.iter().any(|p| p.uid == tool));
}

#[test]
fn dynamic_recurring_credits_refill_from_their_own_sources_and_are_restricted_to_hq() {
    let mut g = table();
    let console = install(&mut g, "maui");
    let virus = install(&mut g, "pheromones");
    g.piece_mut(virus).unwrap().virus = 2;
    install(&mut g, "palisade");
    g.runner.credits = 0;
    crate::runner::start(&mut g).unwrap();
    assert_eq!(g.piece(console).unwrap().credits, 1);
    assert_eq!(g.piece(virus).unwrap().credits, 2);
    assert_eq!(crate::pay::ordinary(&g), 0);
    // The amount is sampled once. Future counters and ice affect the next refill.
    install(&mut g, "palisade");
    g.piece_mut(virus).unwrap().virus += 1;
    let mut rd = g.clone();
    rd.apply(Action::Run("rd".into())).unwrap();
    assert_eq!(crate::pay::ordinary(&rd), 0);
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(crate::pay::ordinary(&g), 3);
    crate::pay::debit(&mut g, 3).unwrap();
    assert_eq!(g.piece(virus).unwrap().credits, 0);
    assert_eq!(g.piece(console).unwrap().credits, 0);
}

#[test]
fn repeated_ice_rez_limits_include_free_choices_and_never_refresh_a_spent_allowance() {
    let mut g = table();
    let device = install(&mut g, "emp_device");
    let another = install(&mut g, "emp_device");
    let first = install(&mut g, "palisade");
    let second = install(&mut g, "palisade");
    for uid in [first, second] {
        g.piece_mut(uid).unwrap().rezzed = false;
    }
    let use_limit = |uid| Action::Ability { uid, index: 0 };
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(use_limit(device)).unwrap();
    assert_eq!(g.free_rez_targets().count(), 2);
    g.rez(first, 0).unwrap();
    g.settle().unwrap();
    assert_eq!(g.free_rez_targets().count(), 0);
    let mut g = restore(&g);
    g.apply(use_limit(another)).unwrap();
    assert_eq!(g.free_rez_targets().count(), 0);
    assert_eq!(g.rez(second, 1), Err("Cannot rez"));
    assert!(!g.piece(second).unwrap().rezzed);
}

#[test]
fn run_source_protects_against_each_batch_only_while_it_remains_active() {
    let mut g = table();
    let source = install(&mut g, "dorm_computer");
    g.piece_mut(source).unwrap().power = 1;
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    g.tag(2).unwrap();
    let mut g = restore(&g);
    g.tag(1).unwrap();
    assert_eq!(g.runner.tags, 0);
    g.trash_by(Corp, source).unwrap();
    g.tag(1).unwrap();
    assert_eq!(g.runner.tags, 1);
}

#[test]
fn first_archives_success_forces_the_corp_to_choose_before_the_breach_reveals_its_trash() {
    let mut g = table();
    g.runner.identity.id = id("alice_merchant_clan_agitator").unwrap();
    g.this_turn.successful.push("rd".into());
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::Success);
    let mut g = restore(&g);
    assert_eq!(g.side, Corp);
    let hq: Vec<_> = g.corp.hand.iter().map(|p| Action::Select(p.uid)).collect();
    assert_eq!(g.actions(), hq);
    let old = g.corp.hand[0].handle;
    g.apply(Action::Select(g.corp.hand[0].uid)).unwrap();
    let discarded = g.corp.discard.last().unwrap();
    assert!(discarded.faceup);
    assert_ne!(discarded.handle, old);
}

#[test]
fn only_a_success_after_an_actual_subroutine_spends_the_identity_limit() {
    let mut g = table();
    g.runner.identity.id = id("ryo_phoenix_ono_out_of_the_ashes").unwrap();
    let credits = g.runner.credits;
    let mut clean = g.clone();
    clean.apply(Action::Run("hq".into())).unwrap();
    pass(&mut clean, Window::Access);
    assert_eq!(clean.runner.credits, credits);
    assert_eq!(clean.runner.identity.used, None);

    install(&mut g, "anemone");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut g = restore(&g);
    pass(&mut g, Window::Success);
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.runner.identity.used, Some(g.serial));
    assert!(!g.actions().contains(&Action::Answer(false)));
    // The same forced trash stays facedown on a breach of HQ.
    let old = g.corp.hand[0].handle;
    g.apply(Action::Select(g.corp.hand[0].uid)).unwrap();
    let discarded = g.corp.discard.last().unwrap();
    assert!(!discarded.faceup);
    assert_ne!(discarded.handle, old);
}

#[test]
fn assignment_is_private_until_both_pass_then_replaces_only_one_encounter() {
    use crate::runner::Choice::Assign;
    let mut g = table();
    let source = install(&mut g, "tsakhia_bankhar_gantulga");
    install(&mut g, "palisade");
    g.manual_windows = [true, false];
    g.begin_turn(Runner).unwrap();
    let mut declined = g.clone();
    declined.apply(Action::Runner(Assign(None))).unwrap();
    g.apply(Action::Runner(Assign(Some("hq".into())))).unwrap();
    let hint = |g: &Game| {
        g.server_choice(g.piece(source).unwrap())
            .map(|(site, label)| (site.to_owned(), label))
    };
    assert!(hint(&g).is_none());
    assert_eq!(
        crate::view::view(&g, Corp, &g.actions()),
        crate::view::view(&declined, Corp, &declined.actions())
    );
    let mut g = restore(&g);
    g.apply(Continue).unwrap();
    assert_eq!(g.runner_state.turn_effects.assignments[0].source, source);
    let committed = hint(&g).unwrap();
    assert_eq!(committed.0, "hq");
    assert_eq!(
        committed.1,
        "First encounter here this turn. Each subroutine resolves as 1 net damage."
    );
    g.manual_windows = [true; 2];
    start(&mut g, "hq", None, trace7_cards::Run::ANY).unwrap();
    pass(&mut g, Window::EncounterIce);
    let hand = g.runner.hand.len();
    let mut g = restore(&g);
    g.begin_recording();
    assert_eq!(hint(&g), Some(committed));
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.hand.len(), hand - 1);
    assert!(hint(&g).is_none());
    assert!(g.activity().events.iter().any(|entry| matches!(entry.fact,
        crate::Occurrence::Fired { replaced_by: Some(card), .. } if card.uid == source)));
    let r = active(&g).unwrap();
    assert_eq!(r.subs[0].replacement, Some(g.piece(source).unwrap().id));
    // A second approach at this same server uses the printed instruction.
    encounter::enter(&mut g).unwrap();
    assert!(active(&g).unwrap().assigned.is_empty());
}

#[test]
fn mark_bypass_costs_the_resource_only_if_accepted() {
    let mut g = table();
    let uid = install(&mut g, "backstitching");
    install(&mut g, "palisade");
    g.runner_state.this_turn.mark = Some("rd".into());
    let mut off_mark = g.clone();
    off_mark.apply(Action::Run("hq".into())).unwrap();
    pass(&mut off_mark, Window::EncounterIce);
    g.runner_state.this_turn.mark = Some("hq".into());
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert!(declined.rig.iter().any(|p| p.uid == uid));
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn private_stack_peek_survives_restoring_the_optional_reveal() {
    let mut g = table();
    g.runner.identity.id = id("muslihat_multifarious_marketeer").unwrap();
    let top = id("cleaver").unwrap();
    g.runner.deck[0].id = top;
    let hand = g.runner.hand.len();
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.looks[Runner as usize], [(Runner, top)]);
    assert!(g.revealed.is_empty());
    let runner = crate::view::view(&g, Runner, &g.actions());
    let other = crate::view::view(&g, Corp, &[]);
    assert_eq!(runner["reaction"]["source"], g.runner.identity.id.name());
    assert_eq!(other["reaction"], runner["reaction"]);
    assert_eq!(runner["focus"]["id"], top.name());
    assert!(!other.to_string().contains(top.name()));
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.runner.deck[0].id, top);
    assert!(declined.revealed.is_empty());
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.revealed, [top]);
    assert_eq!(g.runner.hand.len(), hand + 1);
}

#[test]
fn identity_flip_checks_access_this_turn_then_updates_link_and_start_effects_together() {
    let mut g = table();
    g.runner.identity.id = id("hoshiko_shiro_untold_protagonist").unwrap();
    let cash = g.runner.credits;
    let grip = g.runner.hand.len();
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), grip);
    g.accessed_turn = Some(g.serial);
    crate::runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    assert_eq!(g.runner.credits, cash + 2);
    assert_eq!(crate::runner::link(&g), 1);
    assert!(crate::runner::identity_has_subtype(&g, "digital"));
    g.serial += 2;
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.hand.len(), grip + 1);
    assert_eq!(g.runner.credits, cash + 1);
    crate::runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(crate::runner::link(&g), 0);
    assert_eq!(g.runner.identity.face, 0);
}

#[test]
fn identity_discount_enables_install_and_meat_damage_is_due_after_the_card_enters_play() {
    let mut g = table();
    g.runner.identity.id = id("topan_ormas_leader").unwrap();
    let source = g.runner.identity.uid;
    g.runner.hand[0].id = id("cleaver").unwrap();
    let uid = g.runner.hand[0].uid;
    let grip = g.runner.hand.len();
    g.runner.credits = g.runner.hand[0].id.card().cost.unwrap() - 2;
    let play = Action::Ability {
        uid: source,
        index: 0,
    };
    g.apply(play.clone()).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(crate::runner::Choice::Pick(uid)))
        .unwrap();
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.runner.clicks, 3);
    assert_eq!(g.runner.hand.len(), grip - 2);
    assert_eq!(g.runner.discard.len(), 1);
    assert!(g.rig.iter().any(|p| p.uid == uid));
    assert_eq!(g.runner.identity.used, Some(g.serial));
}

#[test]
fn free_install_commits_only_one_set_aside_card_and_returns_the_rest() {
    use crate::runner::Choice::{Pick, Type};
    let mut g = table();
    let chest = install(&mut g, "the_wizards_chest");
    g.phase = crate::Phase::Response;
    g.runner.credits = 0;
    let activate = Action::Ability {
        uid: chest,
        index: 0,
    };
    assert!(!g.actions().contains(&activate));
    g.this_turn.successful = ["hq", "archives", "rd"].map(String::from).into();
    let n = g.runner.deck.len();
    let chosen = g.runner.deck[1].uid;
    g.runner.deck[1].id = id("cleaver").unwrap();
    g.runner.deck[3].id = id("buzzsaw").unwrap();
    g.apply(activate).unwrap();
    g.apply(Action::Runner(Type(crate::Kind::Program))).unwrap();
    assert_eq!(g.runner.deck.len(), n - 4);
    assert_eq!(g.runner_state.held_install.len(), 4);
    let mut g = restore(&g);
    g.apply(Action::Runner(Pick(chosen))).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == chosen));
    assert_eq!(g.runner.deck.len(), n - 1);
    assert!(g.runner.resolving.is_empty());
    assert!(!g.runner_state.free_install());
    assert_eq!(g.runner.credits, 0);
    assert_eq!(crate::runner::printed_cost(&g, id("cleaver").unwrap()), 3);
}

#[test]
fn encounter_prevention_cancels_only_the_intrinsic_instruction_and_spends_remaining_power_on_net_damage()
 {
    let mut g = table();
    let shield = install(&mut g, "airbladex_jsrf_ed");
    let reward = install(&mut g, "the_back");
    let ice = install(&mut g, "mestnichestvo");
    g.piece_mut(ice).unwrap().advancement = 1;
    g.piece_mut(shield).unwrap().power = 3;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(g.side, Runner);
    let mut allow = restore(&g);
    allow.apply(Action::Answer(false)).unwrap();
    assert_eq!(allow.side, Corp);
    assert_eq!(allow.piece(shield).unwrap().power, 3);
    assert_eq!(allow.piece(reward).unwrap().power, 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(shield).unwrap().power, 2);
    assert_eq!(g.piece(reward).unwrap().power, 1);
    assert!(g.prompt.is_none());
    assert!(active(&g).unwrap().subs.iter().all(|s| !s.broken));
    let grip = g.runner.hand.len();
    g.damage(3, trace7_cards::behavior::Damage::Net).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Prevent(2)).unwrap();
    assert_eq!(g.runner.hand.len(), grip - 1);
    assert!(g.runner.discard.iter().any(|p| p.uid == shield));
    assert_eq!(g.piece(reward).unwrap().power, 1);
}

#[test]
fn losing_a_break_cost_does_not_spend_the_first_click_or_use_up_a_refund() {
    use crate::runner::Choice::Confirm;
    for recording in [false, true] {
        let mut g = table();
        install(&mut g, "alarm_clock");
        install(&mut g, "adjusted_chronotype");
        install(&mut g, "sundew");
        let ice = install(&mut g, "eli_1_0");
        crate::runner::start(&mut g).unwrap();
        g.settle().unwrap();
        g.apply(Action::Runner(Confirm(true))).unwrap();
        pass(&mut g, Window::Bypass);
        g.apply(Action::Answer(false)).unwrap();
        pass(&mut g, Window::EncounterIce);
        let corp = g.corp.credits;
        let acted = g.this_turn.acted;
        if recording {
            g.begin_recording();
        }
        g.apply(Encounter(Choice::ClickBreak(1))).unwrap();
        assert_eq!(g.runner.clicks, 3);
        assert_eq!(g.corp.credits, corp);
        assert_eq!(g.this_turn.acted, acted);
        assert_eq!(g.first_runner_click_income(), 2);
        let mut g = restore(&g);
        if recording {
            g.begin_recording();
        }
        g.apply(Encounter(Choice::Sub(1))).unwrap();
        assert_eq!(g.runner.clicks, 3);
        assert_eq!(active(&g).unwrap().run_effects().click_lost, 1);
        if recording {
            assert_eq!(g.activity().events.iter().filter(|e| matches!(
                e.fact, crate::Occurrence::Broken { source, clicks: 1, .. } if source.uid == ice
            )).count(), 1);
        }
        // The first ordinary loss can still be refunded. The next actual
        // spend, and only that spend, must pay Sundew.
        g.lose_clicks(Runner, 1).unwrap();
        assert_eq!(g.runner.clicks, 3);
        assert_eq!(g.corp.credits, corp);
        g.spend_instruction(Runner, 1).unwrap();
        assert_eq!(g.runner.clicks, 2);
        assert_eq!(g.corp.credits, corp + 2);
        assert_eq!(g.first_runner_click_income(), 0);
        if recording {
            assert_eq!(
                g.activity()
                    .events
                    .iter()
                    .filter_map(|e| match e.fact {
                        crate::Occurrence::Clicks {
                            side: Runner,
                            amount,
                            spent,
                        } => Some((amount, spent)),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                [(-1, false), (1, false), (-1, true)]
            );
        }
    }
}

#[test]
fn only_accepting_the_click_bypass_uses_hardware_during_the_run() {
    use crate::runner::Choice::Confirm;
    let mut g = table();
    let clock = install(&mut g, "alarm_clock");
    let reward = install(&mut g, "the_back");
    install(&mut g, "palisade");
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Confirm(true))).unwrap();
    pass(&mut g, Window::Bypass);
    assert_eq!(g.prompt.unwrap().source, clock);
    bypass_prices(&g, 2);
    assert_eq!(g.piece(reward).unwrap().power, 0);

    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(declined.piece(reward).unwrap().power, 0);
    assert_eq!(declined.runner.clicks, 4);
    assert!(declined.first_run_hardware_use(clock));

    let mut accepted = restore(&g);
    accepted.apply(Action::Answer(true)).unwrap();
    assert_eq!(accepted.runner.clicks, 2);
    assert_eq!(accepted.piece(reward).unwrap().power, 1);
    assert!(!accepted.first_run_hardware_use(clock));
    assert_eq!(active(&accepted).unwrap().passed, 1);
}

#[test]
fn trashing_a_run_source_keeps_its_delayed_encounter_bypass_and_attribution() {
    let mut g = table();
    let clock = install(&mut g, "alarm_clock");
    install(&mut g, "palisade");
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(crate::runner::Choice::Confirm(true)))
        .unwrap();
    pass(&mut g, Window::ApproachIce);
    g.trash(clock).unwrap();
    let mut g = restore(&g);
    pass(&mut g, Window::Bypass);
    assert_eq!(active(&g).unwrap().source, Some(clock));
    assert!(g.runner.discard.iter().any(|p| p.uid == clock));
    assert_eq!(g.prompt.as_ref().unwrap().source, clock);
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let mut declined = restore(&g);
    declined.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&declined).unwrap().phase, Window::EncounterIce);
    assert_eq!(declined.runner.clicks, 4);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.clicks, 2);
    assert_eq!(active(&g).unwrap().passed, 1);
}

#[test]
fn click_bypass_uses_its_own_runs_first_encounter_and_opens_the_heap_install_window() {
    use crate::runner::Choice::Confirm;
    let mut g = table();
    let clock = install(&mut g, "alarm_clock");
    install(&mut g, "palisade");
    g.corp.points = 3;
    install(&mut g, "adjusted_chronotype");
    let mut card = g.runner.deck.pop().unwrap();
    card.id = id("jeitinho").unwrap();
    card.faceup = true;
    let replacement = card.uid;
    g.runner.discard.push(card);
    crate::runner::start(&mut g).unwrap();
    g.settle().unwrap();
    g.apply(Action::Runner(Confirm(true))).unwrap();
    assert_eq!(active(&g).unwrap().source, Some(clock));
    // The click offer belongs to the encounter order, before priority.
    pass(&mut g, Window::Bypass);
    assert_eq!(g.actions(), [Action::Answer(true), Action::Answer(false)]);
    let mut g = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.clicks, 2);
    let mut g = restore(&g);
    let accept = Action::Runner(Confirm(true));
    let decline = Action::Runner(Confirm(false));
    assert_eq!(g.selected_price(&accept).1, Some(1));
    assert_eq!(g.selected_price(&decline), (None, None));
    let mut declined = restore(&g);
    declined.apply(decline).unwrap();
    assert_eq!(declined.runner.clicks, 2);
    assert!(declined.runner.discard.iter().any(|p| p.uid == replacement));
    g.begin_recording();
    g.apply(accept).unwrap();
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    side: Runner,
                    amount: -1,
                    spent: true
                }
            ))
            .count(),
        1
    );
    assert!(g.rig.iter().any(|p| p.uid == replacement));
    assert_eq!(g.runner.clicks, 1);
    assert_eq!(active(&g).unwrap().passed, 1);
}

#[test]
fn first_encounter_subtype_and_advanced_damage_are_limited_to_once_per_turn() {
    let mut g = table();
    g.runner.identity.id = id("rielle_kit_peddler_transhuman").unwrap();
    g.corp.identity.id = id("weyland_consortium_builder_of_nations").unwrap();
    let ice = install(&mut g, "ice_wall");
    g.piece_mut(ice).unwrap().advancement = 1;
    let initial = g.runner.hand.len();
    for first in [true, false] {
        for _ in 0..4 {
            if g.actions().contains(&Action::Run("hq".into())) {
                break;
            }
            g.apply(Continue).unwrap();
        }
        g.apply(Action::Run("hq".into())).unwrap();
        pass(&mut g, Window::EncounterIce);
        let mut restored = restore(&g);
        assert_eq!(
            restored.ice_has_type(restored.piece(ice).unwrap(), "code gate"),
            first
        );
        for _ in 0..24 {
            if restored.run.is_none() {
                break;
            }
            restored.apply(Continue).unwrap();
        }
        assert!(restored.run.is_none());
        assert!(!restored.ice_has_type(restored.piece(ice).unwrap(), "code gate"));
        assert_eq!(restored.runner.hand.len(), initial - 1);
        g = restored;
    }
}

mod traces;

mod access_lifetimes;
mod breach_timing;
mod fired;
mod lifecycle;

#[test]
fn stealing_requires_two_different_installed_cards_even_after_restoring_a_pick() {
    let mut g = table();
    g.corp.hand.truncate(1);
    g.corp.hand[0].id = id("degree_mill").unwrap();
    let agenda = g.corp.hand[0].uid;
    let first = install(&mut g, "cleaver");
    let second = install(&mut g, "buzzsaw");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Steal)).unwrap();
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    assert!(g.runner.scored.is_empty());
    g.apply(Action::Select(second)).unwrap();
    assert_eq!(g.runner.scored[0].uid, agenda);
    assert!(
        [first, second]
            .iter()
            .all(|&uid| g.runner.deck.iter().any(|p| p.uid == uid))
    );
    assert!(g.rig.is_empty());
}

#[test]
fn installing_an_inner_guard_returns_to_the_new_approach_only_once() {
    let mut g = table();
    g.corp.identity.id = id("mti_mwekundu_life_improved").unwrap();
    g.corp.hand[0].id = id("eli_1_0").unwrap();
    let installed = g.corp.hand[0].uid;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..16 {
        if g.phase == crate::Phase::Choice {
            break;
        }
        g.apply(Continue).unwrap();
    }
    let mut g = restore(&g);
    g.apply(Action::Select(installed)).unwrap();
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(installed));
    assert_eq!(g.corp.identity.used, Some(g.serial));
    assert_eq!(g.server("hq").unwrap().ice[0].uid, installed);
}

#[test]
fn a_paid_grip_toll_precedes_break_and_jack_out_reactions() {
    let mut g = table();
    let ice = install(&mut g, "eli_1_0");
    let agenda = install(&mut g, "armored_servers");
    let mut scored = g.take(agenda).unwrap();
    scored.faceup = true;
    scored.rezzed = false;
    scored.agenda = 1;
    g.corp.scored.push(scored);
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.side = Corp;
    g.apply(Action::Ability {
        uid: agenda,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(agenda).unwrap().agenda, 0);
    let mut g = restore(&g);
    g.side = Runner;
    let cost = g.runner.hand[0].uid;
    let exit = g.runner.hand[1].uid;
    g.apply(Encounter(Choice::ClickBreak(1))).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    assert!(g.actions().contains(&Action::Select(cost)));
    g.apply(Action::Select(cost)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == cost));
    assert_eq!(g.run.as_ref().unwrap().ice, Some(ice));
    assert!(g.run.as_ref().unwrap().subs[0].broken);
    // A stack of payments uses the same source and counts once per row.
    current(&mut g).unwrap().run_effects_mut().grip_fee = Some((agenda, 2));
    assert_eq!(g.break_limits(ice).total, 2);
    current(&mut g).unwrap().open(Window::JackOut);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    g.apply(Action::Select(exit)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(exit)));
    let other = g.runner.hand.iter().find(|p| p.uid != exit).unwrap().uid;
    g.begin_recording();
    g.apply(Action::Select(other)).unwrap();
    // The restored toll is paid before the end event is emitted. Despite
    // the active encounter, the cause is a jack out, not an ice stop.
    assert!(g.activity().events.iter().any(|event| matches!(
        &event.fact,
        crate::Occurrence::RunEnded {
            successful: false,
            stopped: Some((server, RunStop::Jack)),
            ..
        } if server == "hq" && event.origin.cause == crate::Cause::Rule(crate::Rule::JackOut)
    )));
    assert_eq!(g.runner.hand.len(), 2);
    assert!(g.runner.discard.iter().any(|p| p.uid == exit));
    assert!(g.runner.discard.iter().any(|p| p.uid == other));
}

#[test]
fn a_second_refragmenter_keeps_the_original_rd_access_audience_across_restore() {
    for (print, public) in [("pad_campaign", false), ("honeyfarm", true)] {
        let mut g = table();
        let first = install(&mut g, "reboot_refragmenter");
        let second = install(&mut g, "reboot_refragmenter");
        for chip in [first, second] {
            g.piece_mut(chip).unwrap().power = 3;
        }
        g.corp.deck[0].id = id(print).unwrap();
        let card = g.corp.deck[0].uid;
        g.apply(Action::Run("rd".into())).unwrap();
        pass(&mut g, Window::Access);
        assert_eq!(access_visible(&g, Corp), public);
        g.apply(Encounter(Choice::Leave)).unwrap();
        g.apply(Action::Runner(crate::runner::Choice::Order(first)))
            .unwrap();
        g.apply(Action::Answer(true)).unwrap();
        // The first chip moved the card, but the second still has its choice.
        let g = restore(&g);
        assert!(active(&g).unwrap().is_deferred_rd(card));
        assert_eq!(g.accessed_card(), Some(card));
        for seat in [Corp, Runner] {
            let view = crate::view::view(&g, seat, &[]);
            assert_eq!(
                view["accessing"]["id"].as_str(),
                (seat == Runner || public).then_some(print)
            );
        }
        for accept in [true, false] {
            let mut resumed = restore(&g);
            resumed.apply(Action::Answer(accept)).unwrap();
            assert_eq!(resumed.piece(first).unwrap().power, 2);
            assert_eq!(resumed.piece(second).unwrap().power, 3);
            assert_eq!(resumed.accessed_card(), None);
            assert_eq!(resumed.corp.deck.last().unwrap().uid, card);
            assert_eq!(
                resumed.corp.deck.iter().filter(|p| p.uid == card).count(),
                1
            );
        }
    }
}

#[test]
fn refragmenter_draw_waits_for_trash_prevention_and_returns_the_same_copy_once() {
    use crate::runner::Choice::{Pass, Pick};
    let mut g = table();
    let chip = install(&mut g, "reboot_refragmenter");
    let guard = install(&mut g, "sacrificial_construct");
    g.piece_mut(chip).unwrap().power = 1;
    g.corp.deck[0].id = id("nico_campaign").unwrap();
    let accessed = g.corp.deck[0].uid;
    let hand = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.hand.len(), hand);
    assert_eq!(g.piece(chip).unwrap().power, 0);
    assert!(g.corp.resolving.iter().any(|p| p.uid == accessed));
    for protect in [true, false] {
        let mut resumed = restore(&g);
        resumed
            .apply(Action::Runner(if protect { Pick(chip) } else { Pass }))
            .unwrap();
        assert_eq!(resumed.rig.iter().any(|p| p.uid == chip), protect);
        assert_eq!(resumed.rig.iter().any(|p| p.uid == guard), !protect);
        assert_eq!(resumed.runner.hand.len(), hand + 2);
        assert!(resumed.corp.resolving.is_empty());
        assert_eq!(resumed.corp.deck.last().unwrap().uid, accessed);
    }
}

#[test]
fn a_set_aside_access_returns_after_the_run_even_when_the_source_was_depleted() {
    let mut g = table();
    let chip = install(&mut g, "reboot_refragmenter");
    g.piece_mut(chip).unwrap().power = 1;
    g.corp.deck[0].id = id("nico_campaign").unwrap();
    install(&mut g, "exer");
    let hand = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let first = g.accessed_card().unwrap();
    let accessed_handle = g.uid(first);
    g.apply(Encounter(Choice::Leave)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == chip));
    assert_eq!(g.runner.hand.len(), hand + 2);
    assert_ne!(g.accessed_card(), Some(first));
    assert!(g.corp.resolving.iter().any(|p| p.uid == first));
    // The public facedown slot must not identify a copy previously seen in
    // R&D. Its handle survives a reload but expires when the card returns.
    let aside_handle = g.uid(first);
    assert_ne!(aside_handle, accessed_handle);
    let mut g = restore(&g);
    let view = crate::view::view(&g, Runner, &g.actions());
    let aside = &view["corp"]["other"][0];
    assert_eq!(aside["uid"], aside_handle);
    assert_eq!(aside["otherZone"], "aside");
    assert!(aside.get("id").is_none());
    assert!(aside.get("seenId").is_none());
    let held = g.corp.resolving.iter().find(|p| p.uid == first).unwrap();
    for viewer in [Corp, Runner] {
        let mut found = false;
        crate::visibility::visit_slots(&g, viewer, |handle, zone, print, _| {
            if handle == held.handle {
                found = true;
                assert_eq!(zone, "other");
                assert_eq!(print, (viewer == Corp).then_some(held.id));
            }
        });
        assert!(found);
    }
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.corp.resolving.is_empty());
    assert_eq!(g.corp.deck.last().unwrap().uid, first);
    let returned_handle = g.uid(first);
    assert_ne!(returned_handle, aside_handle);
    assert_ne!(returned_handle, accessed_handle);
}

#[test]
fn a_declared_trash_charges_only_the_tool_actually_used() {
    let mut g = table();
    let tool = install(&mut g, "reboot_neutralizing_agent");
    g.trigger(tool, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Name(id("hedge_fund").unwrap())).unwrap();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let card = g.accessed_card().unwrap();
    let mut leave = restore(&g);
    leave.apply(Encounter(Choice::Leave)).unwrap();
    assert_eq!(leave.piece(tool).unwrap().power, 0);
    g.apply(Encounter(Choice::FreeTrash(tool))).unwrap();
    assert_eq!(g.piece(tool).unwrap().power, 1);
    assert!(g.corp.discard.iter().any(|p| p.uid == card));
}

#[test]
fn repeated_delayed_moves_are_individually_orderable_and_only_link_the_public_source() {
    let mut g = table();
    let tool = install(&mut g, "reboot_refragmenter");
    g.piece_mut(tool).unwrap().power = 3;
    install(&mut g, "exer");
    g.corp.deck[0].id = id("ice_wall").unwrap();
    let first = g.corp.deck[0].uid;
    let second = g.corp.deck[1].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    for expected in [first, second] {
        assert_eq!(g.accessed_card(), Some(expected));
        g.apply(Encounter(Choice::Leave)).unwrap();
        g.apply(Action::Answer(true)).unwrap();
    }
    let order = [second, first].map(|target| {
        let t = active(&g)
            .unwrap()
            .pending
            .iter()
            .find(|t| matches!(t.event, RunEvent::BottomRd(uid) if uid == target))
            .unwrap();
        Encounter(t.order())
    });
    assert_ne!(order[0], order[1]);
    assert!(!g.actions().contains(&Encounter(Choice::Order(tool))));
    current(&mut g).unwrap().pending.reverse();
    let mut g = restore(&g);
    assert!(order.iter().all(|action| g.actions().contains(action)));
    let view = crate::view::view(&g, Runner, &g.actions());
    for row in view["actions"].as_array().unwrap() {
        assert_eq!(row["card"], g.handle(g.piece(tool).unwrap()));
    }
    g.apply_order(&order, TriggerPlan::Order).unwrap();
    assert_eq!(
        g.corp
            .deck
            .iter()
            .rev()
            .take(2)
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [first, second]
    );
}
