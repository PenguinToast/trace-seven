use crate::{
    Action, Event,
    Side::Runner,
    run::{Choice, Window},
    test_support::{install, table},
    view,
};

#[test]
fn gaining_credits_and_removing_a_tag_have_independent_stable_ability_quotes() {
    let mut g = table();
    g.phase = crate::Phase::Response;
    let uid = install(&mut g, "no_free_lunch");
    let offers = |g: &crate::Game| {
        g.actions()
            .into_iter()
            .filter(|a| matches!(a, Action::Ability{uid:id,..} if *id==uid))
            .collect::<Vec<_>>()
    };
    let [gain]: [Action; 1] = offers(&g).try_into().unwrap();
    let before = serde_json::to_vec(&g.offer_terms(&gain)).unwrap();
    let credits = g.runner.credits;
    g.runner.tags = 1;
    let mut reordered = offers(&g);
    assert_eq!(reordered.len(), 2);
    reordered.reverse();
    let untag = reordered.iter().find(|a| **a != gain).unwrap();
    assert!(reordered.contains(&gain));
    assert_eq!(before, serde_json::to_vec(&g.offer_terms(&gain)).unwrap());
    assert_ne!(before, serde_json::to_vec(&g.offer_terms(untag)).unwrap());
    let mut saved = crate::test_support::restore(&g);
    saved.apply(untag.clone()).unwrap();
    g.apply(gain).unwrap();
    assert_eq!((saved.runner.credits, saved.runner.tags), (credits, 0));
    assert_eq!((g.runner.credits, g.runner.tags), (credits + 3, 1));
}

#[test]
fn a_host_shortcut_is_bound_to_the_incoming_copy_and_current_ice_handle() {
    let mut g = table();
    let ice = install(&mut g, "palisade");
    install(&mut g, "palisade");
    let target = crate::ClickTarget::Host(g.uid(ice));
    let wrong_kind = crate::ClickTarget::Rig(g.uid(ice));
    let id = crate::id("botulus").unwrap();
    g.runner.hand[0].id = id;
    g.runner.hand[1].id = id;
    let installs = g
        .actions()
        .into_iter()
        .filter(|a| matches!(a, Action::Install { .. }))
        .collect::<Vec<_>>();
    assert!(wrong_kind.bind(&g, &installs[0]).is_none());
    let follow = target.bind(&g, &installs[0]).unwrap();
    let unrelated = target.bind(&g, &installs[1]).unwrap();
    g.apply(installs[0].clone()).unwrap();
    let mut g = crate::test_support::restore(&g);
    let menu = g.actions();
    assert!(unrelated.follow(&g, &menu).is_none());
    let i = follow.follow(&g, &menu).unwrap();
    assert_eq!(menu[i], Action::Runner(crate::runner::Choice::Host(ice)));
    // A newly issued handle on the same physical card must invalidate
    // the old shortcut, even when its print and subtypes haven't changed.
    g.piece_mut(ice).unwrap().handle = g.next_handle;
    g.next_handle += 1;
    assert!(follow.follow(&g, &menu).is_none());
}

#[test]
fn a_rig_shortcut_expires_when_the_same_host_returns_with_the_same_handle() {
    let mut g = table();
    let host = install(&mut g, "leprechaun");
    let target = crate::ClickTarget::Rig(g.uid(host));
    g.runner.hand[0].id = crate::id("cleaver").unwrap();
    let install = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == g.runner.hand[0].uid))
        .unwrap();
    let shortcut = target.bind(&g, &install).unwrap();
    g.apply(install).unwrap();
    let mut g = crate::test_support::restore(&g);
    let menu = g.actions();
    let index = shortcut.follow(&g, &menu).unwrap();
    assert_eq!(
        menu[index],
        Action::Runner(crate::runner::Choice::Host(host))
    );

    // Isolate the interval between two ordinary decisions. Nothing about
    // the second offer changes except the lifetime of the chosen host.
    let before = g.uid(host);
    let copy = g.take(host).unwrap();
    g.rig.push(copy);
    let g = crate::test_support::restore(&g);
    assert_eq!(g.uid(host), before);
    assert_eq!(g.actions(), menu);
    assert!(shortcut.follow(&g, &g.actions()).is_none());
}

#[test]
fn run_shortcuts_must_match_both_the_owners_offer_and_the_next_route() {
    let mut g = table();
    let source = install(&mut g, "red_team");
    g.trigger(source, Event::Installed).unwrap();
    g.settle().unwrap();
    g.this_turn.ran.push("rd".into());
    let activate = Action::Ability {
        uid: source,
        index: 0,
    };
    let allowed = crate::ClickTarget::Run("hq".into());
    let stale = crate::ClickTarget::Run("rd".into());
    assert!(g.actions().contains(&activate));
    assert!(stale.bind(&g, &activate).is_none());
    let bound = allowed.bind(&g, &activate).unwrap();
    assert!(bound.follow(&g, &g.actions()).is_none());
    g.apply(activate).unwrap();
    let menu = g.actions();
    let i = bound.follow(&g, &menu).unwrap();
    assert_eq!(
        menu[i],
        Action::Runner(crate::runner::Choice::Run("hq".into()))
    );
    // Even if the same route becomes legal again, a later visit or turn
    // must ask afresh. This branch has no event recording enabled.
    let mut later = crate::test_support::restore(&g);
    later.open_attack().unwrap();
    assert!(later.actions().contains(&menu[i]));
    assert!(bound.follow(&later, &later.actions()).is_none());
    later.run_clock = g.run_clock;
    later.serial += 1;
    assert!(bound.follow(&later, &later.actions()).is_none());
    g.side = crate::Side::Corp;
    assert!(bound.follow(&g, &menu).is_none());
}

#[test]
fn prepared_pump_cannot_choose_break_targets_or_reuse_a_stale_counter_quote() {
    let mut g = table();
    install(&mut g, "eli_2_0");
    let uid = install(&mut g, "cerberus_lady_h1");
    g.trigger(uid, Event::Installed).unwrap();
    g.settle().unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run.as_ref().unwrap().phase == Window::EncounterIce {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let a = Action::Encounter(Choice::Pump {
        uid,
        cost: 1,
        amount: 1,
    });
    assert!(g.actions().contains(&a));
    let before = serde_json::to_vec(&g.click_terms(&a)).unwrap();
    let terms = g.action_terms(&a);
    assert!(terms.counts_for_priority());
    assert!(!terms.preparable(&g));
    assert_eq!(
        terms.breaks.unwrap().max,
        g.run.as_ref().unwrap().subs.len()
    );

    g.piece_mut(uid).unwrap().power = 1;
    assert_ne!(before, serde_json::to_vec(&g.click_terms(&a)).unwrap());
    assert_eq!(g.action_terms(&a).breaks.unwrap().max, 2);
    assert_eq!(view::action(&g, &a)["breakQuote"]["max"], 2);
    g.run.as_mut().unwrap().subs.truncate(1);
    assert!(g.action_terms(&a).preparable(&g));
}

#[test]
fn private_click_quote_binds_replacement_copies_and_excludes_unchanged_credit_balances() {
    let mut g = table();
    let first = install(&mut g, "buzzsaw");
    g.runner.hand[0].id = crate::id("cleaver").unwrap();
    let uid = g.runner.hand[0].uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:id,..} if *id==uid))
        .unwrap();
    let quote = |game: &crate::Game| serde_json::to_vec(&game.click_terms(&action)).unwrap();
    let initial = quote(&g);
    assert_eq!(g.program_review(&action).unwrap().targets, [first]);
    g.runner.credits += 1;
    assert_eq!(initial, quote(&g));
    g.trash_by(Runner, first).unwrap();
    let other = install(&mut g, "buzzsaw");
    assert_eq!(g.program_review(&action).unwrap().targets, [other]);
    assert_ne!(initial, quote(&g));
}

#[test]
fn ice_install_review_and_restored_payment_agree_when_the_outer_tax_disappears() {
    use crate::{Side::Corp, id, test_support::restore};
    for all in [false, true] {
        let mut g = table();
        let inside = install(&mut g, "ice_wall");
        let outside = install(&mut g, "palisade");
        install(&mut g, "network_exchange");
        g.corp.hand[0].id = id("archer").unwrap();
        g.side = Corp;
        g.active = Corp;
        g.corp.clicks = 3;
        g.corp.credits = if all { 0 } else { 2 };
        let incoming = g.corp.hand[0].uid;
        let play=g.actions().into_iter().find(|a|matches!(a, Action::Install{uid,server:Some(name),..} if *uid==incoming && name=="hq")).unwrap();
        let row = view::action(&g, &play);
        let quote = &row["serverInstall"];
        assert_eq!(quote["minimum"], if all { 2 } else { 1 });
        assert_eq!(quote["cost"], 3);
        assert_eq!(quote["emptyCost"], 0);
        assert_eq!(quote["costsByRemoval"], serde_json::json!([3, 2, 0]));
        let mut g = restore(&g);
        assert_eq!(view::action(&g, &play)["serverInstall"], *quote);
        g.apply(play).unwrap();
        g.apply(Action::Select(outside)).unwrap();
        let mut g = restore(&g);
        if all {
            assert!(!g.actions().contains(&Action::Answer(false)));
            g.apply(Action::Select(inside)).unwrap();
        } else {
            g.apply(Action::Answer(false)).unwrap();
        }
        assert_eq!(g.corp.credits, 0);
        let row = &g.server("hq").unwrap().ice;
        assert_eq!(row.last().unwrap().uid, incoming);
        assert_eq!(row.len(), if all { 1 } else { 2 });
    }
}

// Every installed ability is either priced by its declaration, or must
// collect a genuine payment input. Old unpaid pickers are read-only.
#[test]
fn activation_instructions_have_one_price_and_only_cost_choices_precede_it() {
    use trace7_cards::{
        CorpEffect::{Orders, SelectCards, TrashApproachedIce},
        Cost,
        Effect::{Corp, RehostTrojan},
        Orders::*,
        Selection::*,
        ability::Counters,
        orders::{Rule, Transfer},
    };
    for print in trace7_catalog::prints() {
        let Some(def) = crate::definition(print) else {
            continue;
        };
        let mut local = def.abilities.iter().filter(|a| a.advances_here());
        if local.next().is_some() {
            assert!(
                local.next().is_none() && matches!(def.order_rule, Some(Rule::AdvanceLocal { .. })),
                "{print:?}"
            );
        }
        for a in def.abilities {
            let collect = matches!(
                a.effects().first(),
                Some(Corp(
                    SelectCards(ForfeitForRez { .. } | SpendAgenda | SpendForAgenda)
                        | Orders(SpendToBoost)
                        | TrashApproachedIce
                ))
            );
            assert_eq!(
                a.cost == Cost::SelectPayment,
                collect,
                "{print:?} {:?}",
                a.id
            );
            let bound = a.cash_out_effect(Counters {
                credits: 4,
                ..Default::default()
            });
            for effect in a.effects().iter().chain(bound.iter()) {
                match effect {
                    RehostTrojan
                    | Corp(
                        SelectCards(
                            BoostIce { .. }
                            | PayToBoostIce(_)
                            | RevealAndProtect
                            | ProtectCopies(_),
                        )
                        | Orders(
                            SwapIce(Some(_))
                            | TransferCredits(Transfer::Withdraw { trash: true, .. }),
                        ),
                    ) => panic!("{print:?} declares a retired payment picker"),
                    Corp(Orders(AdvanceLocal)) => assert!(a.advances_here(), "{print:?}"),
                    Corp(Orders(WithdrawUpTo(_))) => assert!(a.cost.trashes_self(), "{print:?}"),
                    Corp(Orders(BoostWithPower) | SelectCards(RevealToProtect)) => {
                        assert!(matches!(a.cost, Cost::Power(_)), "{print:?}")
                    }
                    Corp(Orders(SwapInstalled)) => {
                        assert!(matches!(a.cost, Cost::Click(_)), "{print:?}")
                    }
                    _ => {}
                }
            }
        }
    }
}
