use super::*;
use crate::runner::Choice::Pick;

fn search(manual: bool, running: bool) -> Game {
    let mut g = table();
    g.runner.credits = 3;
    g.corp.credits = 8;
    g.corp.identity.id = crate::id("gamenet_where_dreams_are_real").unwrap();
    for _ in 0..2 {
        loaded(&mut g, "mantle", 1);
    }
    let code = put(&mut g, "self_modifying_code");
    g.runner.deck[0].id = crate::id("mantle").unwrap();
    g.manual_funding[Runner as usize] = manual;
    if running {
        g.apply(Action::Run("hq".into())).unwrap();
        assert_eq!(g.run.as_ref().unwrap().server, "hq");
    } else {
        g.phase = crate::Phase::Response;
    }
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    g
}

fn assert_search(g: &Game, first: i16, second: i16) {
    assert_eq!(g.rig.len(), 2);
    assert_eq!(
        (g.rig[0].credits, g.rig[1].credits),
        (1 - first, 1 - second)
    );
    assert_eq!(g.runner.credits, 1 + first + second);
    assert_eq!(g.corp.credits, 8);
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].id.name(), "self_modifying_code");
    assert!(
        g.actions()
            .contains(&Action::Runner(Pick(g.runner.deck[0].uid)))
    );
}

#[test]
fn automatic_search_uses_both_recurring_credits_before_the_pool() {
    let g = search(false, false);
    assert_search(&restore(&g), 1, 1);
}

#[test]
fn resuming_a_manual_action_reviews_the_first_install_from_the_actual_active_sources() {
    let mut g = table();
    let bank = loaded(&mut g, "paladin_poemu", 1);
    g.runner.hand[0].id = crate::id("mantle").unwrap();
    let uid = g.runner.hand[0].uid;
    let before = g.runner.credits;
    g.manual_funding[Runner as usize] = true;
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid,
        server: None,
        cost: 1,
    })
    .unwrap();
    let p = g.funding.as_ref().unwrap();
    assert_eq!(
        p.sources.iter().map(|a| a.source).collect::<Vec<_>>(),
        [Source::Card(bank), Source::Pool]
    );
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.rig.iter().map(|p| p.uid).collect::<Vec<_>>(), [bank, uid]);
    assert_eq!(g.rig[0].credits, 1);
    assert_eq!(g.runner.credits, before - 1);
}

#[test]
fn the_click_loss_and_its_credit_penalty_wait_for_the_last_steal_debit() {
    let mut g = table();
    let grid = put(&mut g, "heinlein_grid");
    g.corp.identity.id = crate::id("thule_subsea_safety_below").unwrap();
    for p in &mut g.corp.hand {
        p.id = crate::id("greenmail").unwrap();
    }
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.funding.is_some() {
            break;
        }
        let menu = g.actions();
        let step = [
            Action::Encounter(Choice::Root(grid)),
            Action::Encounter(Choice::Steal),
            Action::Answer(true),
            Action::Encounter(Choice::Leave),
            Action::Continue,
        ]
        .into_iter()
        .find(|a| menu.contains(a))
        .or_else(|| (menu.len() == 1).then(|| menu[0].clone()))
        .unwrap_or_else(|| panic!("{menu:?}"));
        g.apply(step).unwrap();
    }
    assert_eq!(g.funding.as_ref().unwrap().cost, 2);
    let restored = restore(&g);
    let settle = |mut g: Game| {
        assert_eq!(g.runner.clicks, 3);
        g.begin_recording();
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(
            (g.runner.clicks, g.runner.credits, g.runner.core),
            (2, 0, 0)
        );
        serde_json::to_vec(&g.activity().events).unwrap()
    };
    assert_eq!(settle(g), settle(restored));
}

#[test]
fn a_runner_search_never_pays_gamenet_and_tracks_the_original_copies_on_both_forks() {
    let initial = search(true, true);
    let ids = [initial.rig[0].uid, initial.rig[1].uid];
    let board = |g: &Game| view::view(g, Runner, &g.actions())["funding"].clone();
    let mut reordered = initial.clone();
    reordered.rig.swap(0, 1);
    let mut reordered = restore(&reordered);
    assert_eq!(board(&reordered), board(&initial));
    reordered.apply(Action::Funding(1)).unwrap();
    for first in [0, 1] {
        let mut branch = initial.clone();
        branch.apply(Action::Funding(first)).unwrap();
        assert_eq!(branch.corp.credits, 8);
        if first == 1 {
            assert_eq!(board(&branch), board(&reordered));
        }
        let quote = board(&branch);
        let menu = branch.actions();
        branch.rig.swap(0, 1);
        for second in [0, 1] {
            let mut g = restore(&branch);
            assert_eq!(g.actions(), menu);
            assert_eq!(board(&g), quote);
            assert!(view::view(&g, Corp, &[])["funding"].is_null());
            let pending = g.funding.as_ref().unwrap();
            assert_eq!(pending.assigned, [first]);
            assert_eq!(
                pending.sources.iter().map(|a| a.source).collect::<Vec<_>>(),
                [Source::Card(ids[0]), Source::Card(ids[1]), Source::Pool]
            );
            assert_eq!(g.runner.credits, 3);
            assert_eq!(ids.map(|id| g.piece(id).unwrap().credits), [1, 1]);
            g.apply(Action::Funding(second)).unwrap();
            assert_eq!(
                ids.map(|id| g.piece(id).unwrap().credits),
                [1 - first, 1 - second]
            );
            g.rig.swap(0, 1);
            assert_search(&restore(&g), first, second);
        }
    }
}

#[test]
fn a_bad_credit_quote_cannot_resume_live_or_commit_even_one_debit() {
    let mut g = search(true, false);
    let target = g.rig[2].uid;
    g.apply(Action::Funding(0)).unwrap();
    let original = g.funding.as_ref().unwrap();
    let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
    for fault in [
        "missing",
        "duplicate",
        "ineligible",
        "order",
        "overdraw",
        "negative",
        "settled",
        "excess",
        "bid",
        "cause",
        "balance",
    ] {
        let mut invalid = g.clone();
        let p = invalid.funding.as_mut().unwrap();
        match fault {
            "missing" => {
                p.sources.remove(1);
            }
            "duplicate" => p.sources[1] = original.sources[0],
            "ineligible" => p.sources[1].source = Source::Card(target),
            "order" => p.sources.swap(1, 2),
            "overdraw" => p.assigned[0] = 2,
            "negative" => p.assigned[0] = -1,
            "settled" => p.assigned = vec![1, 1, 0],
            "excess" => p.assigned = vec![0; 4],
            "bid" => p.paid_corp_bid = Some(1),
            "cause" => p.purpose = Purpose::Trash,
            "balance" => invalid.rig[1].credits += 1,
            _ => unreachable!(),
        }
        let before = serde_json::to_vec(&invalid).unwrap();
        assert!(validate_commitment(&invalid).is_err(), "saved {fault}");
        invalid.bind_recording("production-rules", formats).unwrap();
        assert!(
            invalid.bind("production-rules", formats).is_err(),
            "{fault}"
        );
        assert_eq!(serde_json::to_vec(&invalid).unwrap(), before, "{fault}");
    }
    g.rig[1].credits += 1;
    let before = serde_json::to_vec(&g).unwrap();
    assert!(g.apply(Action::Funding(0)).is_err());
    assert_eq!(serde_json::to_vec(&g).unwrap(), before);
}

#[test]
fn a_mid_run_search_can_save_stealth_for_the_incoming_breaker_after_each_resume() {
    let mut g = table();
    g.runner_state.review_programs = true;
    let mantle = loaded(&mut g, "mantle", 1);
    let code = put(&mut g, "self_modifying_code");
    let console = loaded(&mut g, "methuselah", 2);
    let found = g.runner.deck[0].uid;
    g.runner.deck[0].id = crate::id("afterimage").unwrap();
    g.runner.credits = 8;
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Ability {
        uid: code,
        index: 0,
    })
    .unwrap();
    let search = g.funding.as_ref().unwrap();
    assert_eq!(search.suggested(&g), [0, 0, 2]);
    g.apply(Action::Funding(0)).unwrap();
    let advised = &g.funding.as_ref().unwrap();
    assert_eq!(advised.assigned, [0]);
    assert_eq!(advised.suggested(&g), [0, 2]);
    let mut alternate = restore(&g);
    assert_eq!(
        view::view(&alternate, Runner, &alternate.actions())["funding"],
        view::view(&g, Runner, &g.actions())["funding"]
    );
    alternate.apply(Action::Funding(1)).unwrap();
    assert_eq!(
        (
            alternate.piece(mantle).unwrap().credits,
            alternate.piece(console).unwrap().credits,
            alternate.runner.credits
        ),
        (1, 1, 7)
    );
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.runner.credits, 6);
    g.apply(Action::Runner(Pick(found))).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(crate::runner::Choice::Keep))
        .unwrap();
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.cost, 4);
    assert_eq!(pending.suggested(&g)[0], 0);
    assert_eq!(
        pending.sources.iter().map(|p| p.source).collect::<Vec<_>>(),
        [Source::Card(console), Source::Pool]
    );
    assert!(view::view(&g, Corp, &[])["funding"].is_null());
    let before = view::view(&g, Runner, &g.actions());
    for spend in [0, 1, 2] {
        let mut next = restore(&g);
        assert_eq!(
            view::view(&next, Runner, &next.actions())["funding"],
            before["funding"]
        );
        next.apply(Action::Funding(spend)).unwrap();
        let paid = restore(&next);
        assert!(paid.rig.iter().any(|p| p.uid == found));
        assert_eq!(paid.runner.credits, 2 + spend);
        assert_eq!(paid.piece(mantle).unwrap().credits, 1);
        assert_eq!(stealth(&paid, found), 3 - spend);
    }
}

#[test]
fn a_resumed_window_can_review_the_next_search_without_reopening_a_paid_one() {
    let mut window = table();
    window.runner.credits = 3;
    let first = loaded(&mut window, "mantle", 1);
    let second = loaded(&mut window, "mantle", 1);
    let code = put(&mut window, "self_modifying_code");
    let bank = loaded(&mut window, "paladin_poemu", 1);
    let found = window.runner.deck[0].uid;
    window.runner.deck[0].id = crate::id("mantle").unwrap();
    window.phase = crate::Phase::Response;
    let activate = Action::Ability {
        uid: code,
        index: 0,
    };
    let mut fresh = restore(&window);
    fresh.manual_funding[Runner as usize] = true;
    fresh.apply(activate.clone()).unwrap();
    assert_eq!(fresh.funding.as_ref().unwrap().cost, 2);
    fresh.apply(Action::Funding(0)).unwrap();
    let mut fresh = restore(&fresh);
    fresh.apply(Action::Funding(0)).unwrap();
    assert_eq!(fresh.runner.credits, 1);
    assert_eq!(
        [first, second].map(|u| fresh.piece(u).unwrap().credits),
        [1, 1]
    );

    window.manual_funding[Runner as usize] = false;
    window.apply(activate).unwrap();
    let mut paid = restore(&window);
    paid.runner_state.review_programs = true;
    assert!(paid.funding.is_none());
    assert_eq!(paid.runner.credits, 3);
    assert_eq!(
        [first, second].map(|u| paid.piece(u).unwrap().credits),
        [0, 0]
    );
    paid.apply(Action::Runner(Pick(found))).unwrap();
    let mut next = restore(&paid);
    next.apply(Action::Runner(crate::runner::Choice::Keep))
        .unwrap();
    assert_eq!(
        [first, second, bank, found].map(|id| next.piece(id).unwrap().credits),
        [0, 0, 0, 1]
    );
    assert_eq!(next.runner.credits, 3);
}

#[test]
fn an_ability_payment_cannot_claim_a_corp_cause_or_turn_into_a_steal() {
    let mut g = search(true, true);
    g.apply(Action::Funding(1)).unwrap();
    let funding = g.funding.as_ref().unwrap();
    let code = g.rig[2].uid;
    assert_eq!(funding.purpose, Purpose::Ability(code));
    assert_eq!(funding.cost, 2);
    assert_eq!(
        funding.committed_action(),
        Some(&Action::Ability {
            uid: code,
            index: 0
        })
    );
    assert_eq!(funding.target(&g).unwrap().uid, code);
    assert!(!funding.is_steal());
    let encoded = serde_json::to_value(funding).unwrap();
    // These former flags have no authority. Unknown extensions are
    // tolerated, but only the bound activation decides who paid for what.
    for (name, value) in [
        ("causedBy", serde_json::json!("corp")),
        ("stealFee", serde_json::json!(true)),
    ] {
        assert!(encoded.get(name).is_none());
        let mut position = g.clone();
        let mut modified = encoded.clone();
        modified[name] = value;
        position.funding = Some(serde_json::from_value(modified).unwrap());
        validate_commitment(&position).unwrap();
        let mut resumed = restore(&position);
        assert!(!resumed.funding.as_ref().unwrap().is_steal());
        resumed.apply(Action::Funding(1)).unwrap();
        assert_eq!(resumed.corp.credits, 8);
        assert_search(&resumed, 1, 1);
    }
    for action in [
        Action::Encounter(crate::run::Choice::Steal),
        Action::Ability {
            uid: g.corp.identity.uid,
            index: 0,
        },
    ] {
        let mut forged = g.clone();
        forged.funding.as_mut().unwrap().resume = Resume::Action(action);
        assert!(validate_commitment(&forged).is_err());
        let formats = [g.formats[0].as_str(), g.formats[1].as_str()];
        assert!(forged.bind("production-rules", formats).is_err());
        assert!(forged.apply(Action::Funding(1)).is_err());
        assert_eq!((forged.corp.credits, forged.runner.credits), (8, 3));
    }
}
