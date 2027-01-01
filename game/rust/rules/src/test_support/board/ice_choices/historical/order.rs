//! tests/engine/encounterOrder.test.ts
use super::*;
use crate::Action::Encounter;
use crate::Occurrence;
use Choice::{BypassDecline, BypassPower, BypassRemove, SkipBypasses};
fn smart() -> Game {
    let mut g = table();
    g.manual_windows = [false; 2];
    g
}
fn mix(g: &mut Game) {
    for _ in 0..2 {
        let uid = add(g, "offworld_office");
        let card = g.take(uid).unwrap();
        g.add_to_score_area(card, Runner, false).unwrap();
    }
    assert_eq!(g.runner.points, 4);
}
fn order(menu: &[Action]) -> Vec<Uid> {
    menu.iter()
        .filter_map(|a| match *a {
            Encounter(Choice::Order(uid)) | Action::Runner(runner::Choice::Order(uid)) => Some(uid),
            _ => None,
        })
        .collect()
}
fn bypass(g: &Game) -> Option<Uid> {
    let r = g.run.as_ref()?;
    (r.phase == Window::Bypass).then_some(r.focus).flatten()
}
fn skip(menu: &[Action]) -> Vec<Uid> {
    menu.iter()
        .filter_map(|a| match *a {
            Encounter(SkipBypasses(uid))
            | Action::Runner(runner::Choice::SkipEncounterCopies(uid)) => Some(uid),
            _ => None,
        })
        .collect()
}
fn answer(menu: &[Action], choice: Action) -> Option<Action> {
    menu.contains(&choice).then_some(choice)
}
#[track_caller]
fn resolve(g: &mut Game, mut pick: impl FnMut(&Game, &[Action]) -> Option<Action>) {
    drive(
        g,
        |g| g.run.is_none() && matches!(g.phase, Phase::Action | Phase::Response),
        |g, a| {
            pick(g, a)
                .or_else(|| answer(a, Action::Continue))
                .or_else(|| answer(a, Action::Answer(true)))
        },
    )
}
fn remote(g: &Game, ice: Uid) -> String {
    g.servers
        .iter()
        .find(|s| has(&s.ice, ice))
        .unwrap()
        .id
        .clone()
}

// encounterOrder:5
#[test]
fn a_joint_decline_covers_just_the_selected_title_for_this_encounter() {
    let mut g = smart();
    let inner = rez(&mut g, "palisade", "hq");
    let chisel = put(&mut g, "chisel", "");
    let outer = rez(&mut g, "palisade", "hq");
    let mal = [(); 2].map(|_| put(&mut g, "malandragem", ""));
    let back = [(); 2].map(|_| put(&mut g, "backstitching", ""));
    g.runner_state.this_turn.mark = Some("hq".into());
    let mut offers = vec![];
    approach(&mut g, "hq");
    resolve(&mut g, |g, a| {
        let r = g.run.as_ref()?;
        if !order(a).is_empty() {
            let skips = skip(a);
            offers.push(skips.iter().map(|u| piece(g, *u).id).collect::<Vec<_>>());
            if r.ice == Some(outer) {
                return Some(Encounter(SkipBypasses(
                    *skips.iter().find(|u| back.contains(u)).unwrap(),
                )));
            }
            assert_eq!(r.ice, Some(inner));
            return Some(Encounter(
                skips
                    .first()
                    .copied()
                    .map(SkipBypasses)
                    .unwrap_or(Choice::Order(chisel)),
            ));
        }
        if let Some(uid) = bypass(g) {
            assert!(mal.contains(&uid));
            if r.ice == Some(outer) {
                assert_eq!(uid, mal[0]);
                assert_eq!(skip(a), [uid]);
            }
            return Some(Encounter(BypassPower));
        }
        None
    });
    let m = crate::id("malandragem").unwrap();
    let b = crate::id("backstitching").unwrap();
    assert_eq!(offers, [vec![m, b], vec![b], vec![]]);
    assert_eq!(piece(&g, chisel).virus, 1);
    assert!(back.into_iter().all(|uid| has(&g.rig, uid)));
    assert_eq!(mal.map(|uid| piece(&g, uid).power), [1, 1]);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:40
#[test]
fn smart_combines_equal_bypasses_and_manual_can_use_the_last_one() {
    for manual in [false, true] {
        let mut g = smart();
        g.manual_windows[Runner as usize] = manual;
        rez(&mut g, "palisade", "hq");
        let copies = [(); 3].map(|_| put(&mut g, "malandragem", ""));
        let mut orders = vec![];
        let mut answers = 0;
        approach(&mut g, "hq");
        resolve(&mut g, |g, a| {
            if !order(a).is_empty() {
                orders.push(skip(a).len());
                return a.first().cloned();
            }
            if let Some(uid) = bypass(g) {
                answers += 1;
                if manual {
                    assert_eq!(a, [Encounter(BypassDecline), Encounter(BypassPower)]);
                    return Some(Encounter(if answers < 3 {
                        BypassDecline
                    } else {
                        BypassPower
                    }));
                }
                assert_eq!(a, [Encounter(BypassPower), Encounter(SkipBypasses(uid))]);
                return Some(Encounter(BypassPower));
            }
            None
        });
        assert_eq!(orders, if manual { vec![0, 0] } else { vec![] });
        assert_eq!(answers, if manual { 3 } else { 1 });
        assert_eq!(
            copies.map(|u| piece(&g, u).power),
            if manual { [2, 2, 1] } else { [1, 2, 2] }
        );
        assert!(!g.this_turn.successful.is_empty());
    }
}

// encounterOrder:66
#[test]
fn joint_threat_four_quote_retains_both_costs_without_touching_the_other_copy() {
    for mode in 0..3 {
        let mut g = smart();
        rez(&mut g, "palisade", "hq");
        let first = put(&mut g, "malandragem", "");
        let second = put(&mut g, "malandragem", "");
        mix(&mut g);
        approach(&mut g, "hq");
        let mut offered = false;
        resolve(&mut g, |g, a| {
            if bypass(g) == Some(first) {
                assert!(!offered);
                offered = true;
                assert_eq!(
                    a,
                    [
                        Encounter(BypassPower),
                        Encounter(BypassRemove),
                        Encounter(SkipBypasses(first))
                    ]
                );
                return Some(a[mode].clone());
            }
            None
        });
        assert!(offered);
        assert_eq!(g.this_turn.successful.is_empty(), mode == 2);
        if mode == 1 {
            assert!(has(&g.runner.removed, first));
        } else {
            assert_eq!(piece(&g, first).power, if mode == 0 { 1 } else { 2 });
        }
        assert_eq!(piece(&g, second).power, 2);
    }
}

// encounterOrder:84
#[test]
fn bypass_order_uses_current_strength_counters_usage_and_threat() {
    for case in ["short", "strong", "spent", "threat"] {
        let mut g = smart();
        let ice = rez(
            &mut g,
            "palisade",
            if matches!(case, "strong" | "threat") {
                "new"
            } else {
                "hq"
            },
        );
        let cur = put(&mut g, "curupira", "");
        let mal = put(&mut g, "malandragem", "");
        g.piece_mut(cur).unwrap().power = if case == "short" { 2 } else { 3 };
        if matches!(case, "spent" | "threat") {
            g.piece_mut(mal).unwrap().used = Some(g.serial);
        }
        if case == "threat" {
            mix(&mut g);
        }
        let site = remote(&g, ice);
        approach(&mut g, &site);
        let mut orders = vec![];
        resolve(&mut g, |g, a| {
            if !order(a).is_empty() {
                orders.push(order(a));
                return Some(Encounter(Choice::Order(mal)));
            }
            if bypass(g) == Some(mal) {
                return Some(Encounter(if case == "threat" {
                    BypassRemove
                } else {
                    BypassPower
                }));
            }
            None
        });
        assert_eq!(
            orders,
            if case == "threat" {
                vec![vec![cur, mal]]
            } else {
                vec![]
            },
            "{case}"
        );
        assert_eq!(
            piece(&g, cur).power,
            match case {
                "short" => 2,
                "threat" => 3,
                _ => 0,
            }
        );
        if case == "threat" {
            assert!(has(&g.runner.removed, mal));
        } else {
            assert_eq!(piece(&g, mal).power, if case == "short" { 1 } else { 2 });
        }
        assert!(!g.this_turn.successful.is_empty());
    }
}

#[test]
fn a_barrier_and_a_charge_shortfall_leave_orderable_but_inert_encounters() {
    let mut g = smart();
    rez(&mut g, "resistor", "hq");
    let cur = put(&mut g, "curupira", "");
    let copies = [(); 2].map(|_| put(&mut g, "physarum_entangler", ""));
    let credits = g.runner.credits;
    g.manual_windows[Runner as usize] = true;
    approach(&mut g, "hq");
    drive(&mut g, |g| !order(&g.actions()).is_empty(), |_, _| None);
    let ids = [cur, copies[0], copies[1]];
    assert_eq!(order(&g.legal_actions()), ids);
    assert_eq!(order(&g.actions()), ids);
    let run = g.run.as_ref().unwrap();
    for uid in ids {
        assert!(matches!(
            run.bypass_hint(&g, piece(&g, uid)),
            Some(trace7_cards::ability::Text::Key(
                "Can’t use this ability right now."
            ))
        ));
    }
    g.apply(Encounter(Choice::Order(cur))).unwrap();
    let mut g = restore(&g);
    assert_eq!(order(&g.actions()), copies);
    assert!(g.apply(Encounter(Choice::Order(cur))).is_err());
    g.apply(Encounter(Choice::Order(copies[1]))).unwrap();
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.run.as_ref().unwrap().phase, Window::EncounterIce);
}

fn new_rez_with_entangler(print: &str, credits: i16) -> (Game, Uid, Uid) {
    let mut g = table();
    g.runner.identity.id = crate::id("nasir_meidan_cyber_explorer").unwrap();
    let identity = g.runner.identity.uid;
    let ice = put(&mut g, print, "hq");
    let tool = put(&mut g, "physarum_entangler", "");
    assert_eq!(piece(&g, tool).host, Some(ice));
    g.runner.credits = credits;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| !order(&g.actions()).is_empty(),
        |_, actions| {
            actions
                .iter()
                .find(|a| matches!(a, Action::Rez { uid, .. } if *uid == ice))
                .cloned()
        },
    );
    assert_eq!(order(&g.legal_actions()), [identity, tool]);
    assert_eq!(g.runner.credits, credits);
    (g, identity, tool)
}

#[test]
fn nasir_and_a_dormant_hosted_bypass_share_the_manual_encounter() {
    let (g, identity, tool) = new_rez_with_entangler("vanilla", 6);
    for uid in [identity, tool] {
        let row = view::action(&g, &Encounter(Choice::Order(uid)));
        assert_eq!(row["trigger"], "encounter");
        assert_eq!(row["pickPurpose"], "order");
        assert_eq!(row.get("triggerMessage").is_some(), uid == tool);
        let mut branch = restore(&g);
        branch.apply(Encounter(Choice::Order(uid))).unwrap();
        assert_eq!(branch.runner.credits, 0);
        assert_eq!(branch.window(), Some("encounter-ice"));
        assert!(bypass(&branch).is_none());
    }
    // Inspect the same position before Smart takes its sole ready action.
    // An uninterrupted Smart approach would already have moved past it.
    let mut smart = restore(&g);
    smart.manual_windows[Runner as usize] = false;
    assert!(!run::resume(&mut smart).unwrap());
    assert_eq!(smart.legal_actions(), g.legal_actions());
    let offers = smart.actions();
    assert_eq!(order(&offers), [identity]);
    assert_eq!(smart.automatic_run_choice(&offers), Some(0));
    smart.resolve_forced().unwrap();
    assert_eq!(smart.runner.credits, 0);
}

#[test]
fn a_successful_bypass_closes_pending_encounter_effects_and_a_decline_preserves_them() {
    let (mut g, _, tool) = new_rez_with_entangler("neural_katana", 6);
    g.apply(Encounter(Choice::Order(tool))).unwrap();
    assert_eq!(bypass(&g), Some(tool));
    assert_eq!(g.runner.credits, 6);
    for accept in [false, true] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(accept)).unwrap();
        // Bypassing costs one, while declining resolves Nasir's reset.
        assert_eq!(branch.runner.credits, if accept { 5 } else { 4 });
        assert_eq!(branch.window() == Some("encounter-ice"), !accept);
    }

    // Ordering the reset first can make a previously dormant bypass payable.
    let (mut broke, identity, tool) = new_rez_with_entangler("neural_katana", 0);
    broke.apply(Encounter(Choice::Order(identity))).unwrap();
    assert_eq!(broke.runner.credits, 4);
    assert_eq!(bypass(&broke), Some(tool));
    let mut paid = restore(&broke);
    paid.apply(Action::Answer(true)).unwrap();
    assert_eq!(paid.runner.credits, 3);
}

#[test]
fn an_unusable_bypass_can_be_enabled_by_chisel_unless_already_resolved() {
    let mut g = smart();
    let ice = rez(&mut g, "palisade", "new");
    let cur = put(&mut g, "curupira", "");
    let mal = put(&mut g, "malandragem", "");
    let chisel = put(&mut g, "chisel", "");
    g.piece_mut(cur).unwrap().power = 3;
    g.manual_windows[Runner as usize] = true;
    let site = remote(&g, ice);
    approach(&mut g, &site);
    drive(&mut g, |g| !order(&g.actions()).is_empty(), |_, _| None);
    assert_eq!(order(&g.actions()), [cur, mal, chisel]);
    let mut spent = restore(&g);
    spent.apply(Encounter(Choice::Order(mal))).unwrap();
    assert_eq!(order(&spent.actions()), [cur, chisel]);
    spent.apply(Encounter(Choice::Order(chisel))).unwrap();
    assert_eq!(bypass(&spent), Some(cur));
    assert_eq!(piece(&spent, mal).power, 2);
    g.apply(Encounter(Choice::Order(chisel))).unwrap();
    let mut g = restore(&g);
    assert_eq!(order(&g.actions()), [cur, mal]);
    g.apply(Encounter(Choice::Order(mal))).unwrap();
    assert_eq!(bypass(&g), Some(mal));
    g.apply(Encounter(BypassPower)).unwrap();
    assert_eq!(piece(&g, mal).power, 1);
}

// encounterOrder:112
#[test]
fn chisel_refreshes_a_previously_unaffordable_bypass() {
    let mut g = smart();
    let ice = rez(&mut g, "palisade", "new");
    let cur = put(&mut g, "curupira", "");
    let mal = put(&mut g, "malandragem", "");
    let chisel = put(&mut g, "chisel", "");
    g.piece_mut(cur).unwrap().power = 3;
    let site = remote(&g, ice);
    approach(&mut g, &site);
    let mut orders = vec![];
    resolve(&mut g, |_, a| {
        if !order(a).is_empty() {
            orders.push(order(a));
            return Some(Encounter(Choice::Order(if orders.len() == 1 {
                chisel
            } else {
                mal
            })));
        }
        answer(a, Encounter(BypassPower))
    });
    assert_eq!(orders, [vec![cur, chisel], vec![cur, mal]]);
    assert_eq!(strength(&g, ice), Some(3));
    assert_eq!(piece(&g, mal).power, 1);
    assert_eq!(piece(&g, cur).power, 3);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:131
#[test]
fn trashing_encountered_ice_removes_all_later_bypasses_and_the_paid_window() {
    let mut g = smart();
    let ice = rez(&mut g, "palisade", "hq");
    let chisel = put(&mut g, "chisel", "");
    let mal = put(&mut g, "malandragem", "");
    g.piece_mut(chisel).unwrap().virus = 2;
    approach(&mut g, "hq");
    resolve(&mut g, |g, a| {
        assert_ne!(bypass(g), Some(mal));
        assert_ne!(
            g.window(),
            Some("encounter-ice"),
            "{a:?} {:?}",
            g.run.as_ref().map(|r| r.ice)
        );
        answer(a, Encounter(Choice::Order(chisel)))
    });
    assert!(has(&g.corp.discard, ice));
    assert_eq!(piece(&g, mal).power, 2);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:147
#[test]
fn physarum_competes_only_on_affordable_nonbarrier_ice_and_attributes_the_bypass() {
    for (print, credits, available) in [
        ("palisade", 3, false),
        ("whitespace", 1, false),
        ("whitespace", 2, true),
    ] {
        let mut g = smart();
        let ice = rez(&mut g, print, "hq");
        let mal = put(&mut g, "malandragem", "");
        let phys = put(&mut g, "physarum_entangler", "");
        g.runner.credits = credits;
        let mut orders = 0;
        g.begin_recording();
        approach(&mut g, "hq");
        resolve(&mut g, |_, a| {
            if !order(a).is_empty() {
                orders += 1;
                return Some(Encounter(Choice::Order(phys)));
            }
            answer(a, Encounter(BypassPower))
        });
        assert_eq!(orders, i32::from(available));
        assert_eq!(g.runner.credits, if available { 0 } else { credits });
        assert_eq!(piece(&g, mal).power, if available { 2 } else { 1 });
        let log: Vec<_> = g
            .activity()
            .events
            .iter()
            .filter_map(|e| {
                if let Occurrence::Bypassed {
                    ice, public: true, ..
                } = e.fact
                {
                    Some((ice.uid, e.origin.cause.source().map(|s| s.uid)))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(log, [(ice, Some(if available { phys } else { mal }))]);
        assert!(!g.this_turn.successful.is_empty());
    }
}

// encounterOrder:171
#[test]
fn stick_and_poke_increases_the_bypass_price_before_the_next_decision() {
    let mut g = smart();
    rez(&mut g, "whitespace", "hq");
    let phys = put(&mut g, "physarum_entangler", "");
    let mal = put(&mut g, "malandragem", "");
    let stick = put(&mut g, "stick_and_poke", "");
    g.runner.credits = 2;
    let mut orders = vec![];
    approach(&mut g, "hq");
    resolve(&mut g, |_, a| {
        if !order(a).is_empty() {
            orders.push(order(a));
            return Some(Encounter(Choice::Order(stick)));
        }
        answer(a, Encounter(BypassPower))
    });
    assert_eq!(orders, [vec![phys, mal, stick]]);
    assert_eq!(g.runner.credits, 2);
    assert_eq!(piece(&g, mal).power, 1);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:190
#[test]
fn accepting_another_bypass_consumes_the_run_sources_first_encounter() {
    for print in ["s_dobrado", "alarm_clock"] {
        let mut g = smart();
        rez(&mut g, "palisade", "hq");
        let outer = rez(&mut g, "palisade", "hq");
        let mal = put(&mut g, "malandragem", "");
        if print == "alarm_clock" {
            let clock = put(&mut g, print, "");
            g.trigger(clock, Event::TurnStarted).unwrap();
            g.settle().unwrap();
        } else {
            let uid = add(&mut g, print);
            drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
            choose(&mut g, |a| matches!(a,Action::Play{uid:p,..}if *p==uid));
        }
        let mut orders = 0;
        let mut encounters = 0;
        resolve(&mut g, |g, a| {
            if let Some(r) = &g.run {
                encounters = encounters.max(r.run_effects().encounters);
            }
            if !order(a).is_empty() {
                orders += 1;
                assert_eq!(g.run.as_ref().unwrap().ice, Some(outer));
                return Some(Encounter(Choice::Order(mal)));
            }
            answer(a, Encounter(BypassPower)).or_else(|| server(a, "hq"))
        });
        assert_eq!(orders, 1, "{print}");
        assert_eq!(piece(&g, mal).power, 1);
        assert_eq!(encounters, 2);
        assert!(g.this_turn.successful.is_empty());
    }
}

// encounterOrder:212
#[test]
fn flux_capacitor_waits_for_curupira_and_offsite_lethe_stays_silent() {
    let mut g = smart();
    rez(&mut g, "palisade", "hq");
    let cur = put(&mut g, "curupira", "");
    put(&mut g, "flux_capacitor", "");
    rez(&mut g, "lethe", "rd");
    rez(&mut g, "lethe", "archives");
    approach(&mut g, "hq");
    resolve(&mut g, |g, a| {
        assert!(order(a).is_empty(), "{a:?}");
        full(g, cur).or_else(|| pick(a, cur))
    });
    assert_eq!(piece(&g, cur).power, 2);
    assert_eq!(g.runner.tags, 0);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:228
#[test]
fn backup_plan_competes_only_on_the_retry_at_the_recorded_ice() {
    let mut g = smart();
    rez(&mut g, "palisade", "hq");
    let mal = put(&mut g, "malandragem", "");
    let event = add(&mut g, "always_have_a_backup_plan");
    drive(&mut g, |g| g.phase == Phase::Action, |_, _| None);
    choose(&mut g, |a| matches!(a,Action::Play{uid:p,..}if *p==event));
    let mut orders = vec![];
    let mut runs = 0;
    resolve(&mut g, |g, a| {
        if g.window() == Some("initiation") && g.side == Runner {
            runs += 1;
        }
        if !order(a).is_empty() {
            orders.push(runs);
            return Some(Encounter(Choice::Order(event)));
        }
        answer(a, Encounter(BypassDecline)).or_else(|| server(a, "hq"))
    });
    assert_eq!(orders, [2]);
    assert_eq!(piece(&g, mal).power, 2);
    assert!(!g.this_turn.successful.is_empty());
}

// encounterOrder:245
#[test]
fn twinning_can_spend_the_power_earned_by_funding_cupellation_in_this_breach() {
    let mut g = smart();
    let twin = put(&mut g, "the_twinning", "");
    let cup = put(&mut g, "cupellation", "");
    let hosted = add(&mut g, "hedge_fund");
    let mut hosted = g.take(hosted).unwrap();
    hosted.host = Some(cup);
    hosted.faceup = true;
    g.hosted.push(hosted);
    let credits = put(&mut g, "methuselah", "");
    g.piece_mut(credits).unwrap().credits = 1;
    g.runner.credits = 0;
    for _ in 0..4 {
        add(&mut g, "hedge_fund");
    }
    g.begin_recording();
    approach(&mut g, "hq");
    resolve(&mut g, |_, a| {
        assert!(order(a).is_empty(), "{a:?}");
        answer(a, Action::Runner(runner::Choice::Amount(1)))
    });
    assert!(has(&g.runner.discard, cup));
    assert_eq!(piece(&g, credits).credits, 0);
    assert_eq!(piece(&g, twin).power, 0);
    let activity = g.activity();
    let reason = crate::PaymentReason::ExtraAccess {
        server: trace7_cards::Central::Hq,
        count: 2,
        stealth: false,
    };
    let paid = activity
        .events
        .iter()
        .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.purpose == Some(reason)))
        .unwrap();
    assert_eq!(paid.origin.cause.source().unwrap().uid, cup);
    assert!(
        activity
            .events
            .iter()
            .any(|e| { e.parent == Some(paid.id) && matches!(e.fact, Occurrence::ExtraAccess(2)) })
    );
    assert_eq!(
        activity
            .events
            .iter()
            .filter(|e| matches!(e.fact, Occurrence::Accessed { .. }))
            .count(),
        4
    );
    let sources: Vec<_> = activity
        .events
        .iter()
        .filter_map(|e| {
            let amount = match e.fact {
                Occurrence::ExtraAccess(n) => n,
                Occurrence::Counter {
                    purpose: Some(crate::CounterPurpose::Access { count, server }),
                    card,
                    delta,
                    ..
                } => {
                    assert_eq!(card.uid, twin);
                    assert_eq!(server.id(), "hq");
                    assert_eq!(delta, -1);
                    usize::from(count)
                }
                _ => return None,
            };
            Some((e.origin.cause.source().map(|s| s.uid), amount))
        })
        .collect();
    assert_eq!(sources, [(Some(cup), 2), (Some(twin), 1)]);
}

#[test]
fn manual_heap_encounter_orders_the_same_copies_without_a_joint_decline() {
    let mut g = smart();
    rez(&mut g, "tollbooth", "hq");
    let copies = [(); 2].map(|_| zone(&mut g, "black_orchestra", "discard"));
    g.runner.credits = 6;
    g.manual_windows[Runner as usize] = true;
    approach(&mut g, "hq");
    drive(&mut g, |g| !order(&g.actions()).is_empty(), |_, _| None);
    let mut g = restore(&g);
    let legal = g.legal_actions();
    assert_eq!(order(&legal), copies);
    assert_eq!(g.actions(), legal);
    g.manual_windows[Runner as usize] = false;
    assert_eq!(g.legal_actions(), legal);
    assert_eq!(skip(&g.actions()).len(), 1);
}

// encounterOrder:270
#[test]
fn a_joint_decline_preserves_every_copy_for_the_next_encounter() {
    for (print, ice, heap) in [
        ("paperclip", "ice_wall", true),
        ("black_orchestra", "enigma", true),
        ("mkultra", "neural_katana", true),
        ("panchatantra", "ice_wall", false),
        ("laamb", "enigma", false),
        ("engolo", "ice_wall", false),
        ("femme_fatale", "ice_wall", false),
    ] {
        let mut g = smart();
        grip(&mut g, 8);
        let wall = rez(&mut g, ice, "hq");
        let copies = [(); 2].map(|_| {
            if heap {
                zone(&mut g, print, "discard")
            } else {
                put(&mut g, print, "")
            }
        });
        if print == "femme_fatale" {
            for uid in copies {
                assert!(g.runner_state.marked_ice.contains(&(uid, Some(wall))));
            }
        }
        let money = g.runner.credits;
        for _ in 0..2 {
            approach(&mut g, "hq");
            let mut skips = 0;
            resolve(&mut g, |_, a| {
                a.iter()
                    .find(|c| !skip(std::slice::from_ref(c)).is_empty())
                    .map(|a| {
                        skips += 1;
                        a.clone()
                    })
            });
            assert_eq!(skips, 1, "{print}");
            for uid in copies {
                assert!(has(if heap { &g.runner.discard } else { &g.rig }, uid));
                assert_eq!(piece(&g, uid).used, None);
            }
            assert_eq!(g.runner.credits, money);
        }
    }
}
