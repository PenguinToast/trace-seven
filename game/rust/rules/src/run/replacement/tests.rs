use crate::{
    Action, Game, Phase,
    Side::{Corp, Runner},
    id,
    run::{Choice, Window},
    runner,
    test_support::{restore, table},
    view::view,
};

fn attempt(g: &mut Game, name: &str) {
    let p = &mut g.runner.hand[0];
    p.id = id(name).unwrap();
    let play = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or(0),
    };
    g.apply(play).unwrap();
    for _ in 0..16 {
        if g.prompt.is_some() {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Did not reach the replacement question");
}

fn amount(n: i16) -> Action {
    Action::Runner(runner::Choice::Amount(n))
}

#[test]
fn a_random_sample_keeps_physical_hq_copies_distinct_after_resuming() {
    let mut g = table();
    let size = g.corp.hand.len();
    attempt(&mut g, "burner");
    let [first, second, left] = g.selected[..] else {
        panic!("missing HQ sample")
    };
    assert_eq!(g.actions().len(), 3);
    g.apply(Action::Select(first)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(second), Action::Select(left)]);
    g.apply(Action::Select(second)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == left));
    assert_eq!(g.corp.hand.len(), size - 2);
    assert_eq!(g.corp.deck.first().unwrap().uid, second);
    assert_eq!(g.corp.deck.last().unwrap().uid, first);
    assert!(g.selected.is_empty());
}

#[test]
fn attacked_breach_can_suspend_for_two_central_accesses_without_their_roots() {
    let mut g = table();
    crate::test_support::install(&mut g, "pad_campaign");
    let p = &mut g.runner.hand[0];
    p.id = id("divide_and_conquer").unwrap();
    let play = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or(0),
    };
    g.begin_recording();
    g.apply(play).unwrap();
    let origin = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Played { .. }))
        .unwrap()
        .origin;
    for _ in 0..16 {
        if g.run.as_ref().is_some_and(|r| r.is_interruption()) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    for server in ["hq", "rd"] {
        let access = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(&e.fact, crate::Occurrence::Accessed { from, .. } if from == server))
            .unwrap();
        assert_eq!(access.origin, origin);
        g = restore(&g);
        g.begin_recording();
        assert_eq!(g.run.as_ref().unwrap().server, server);
        let board = view(&g, Runner, &g.actions());
        assert_eq!(board["run"]["server"], "archives");
        assert_eq!(board["accessing"]["from"], server);
        let run = g.run.as_ref().unwrap();
        assert!(run.is_interruption());
        if server == "hq" {
            assert_eq!(run.known_hq(), [run.breach.access.unwrap()]);
        } else {
            assert!(run.known_hq().is_empty());
        }
        g.apply(Action::Encounter(Choice::Leave)).unwrap();
    }
    assert_eq!(g.this_turn.breached, ["archives", "hq", "rd"]);
    assert_eq!(g.this_turn.ran.servers(), ["archives"]);
    assert!(g.run.as_ref().is_none_or(|r| !r.is_interruption()));
}

#[test]
fn divide_and_conquer_steals_count_once_for_the_attacked_archives_at_run_end() {
    for trash in [false, true] {
        let mut g = table();
        let uid = crate::test_support::install(&mut g, "amaze_amusements");
        let upgrade = g.take(uid).unwrap();
        g.server_mut("archives").unwrap().root.push(upgrade);
        for card in g.corp.hand.iter_mut().chain(&mut g.corp.deck) {
            card.id = id("hostile_takeover").unwrap();
        }
        let p = &mut g.runner.hand[0];
        p.id = id("divide_and_conquer").unwrap();
        let play = Action::Play {
            uid: p.uid,
            cost: p.id.card().cost.unwrap_or(0),
        };
        g.apply(play).unwrap();
        for _ in 0..16 {
            if g.accessed_card() == Some(uid) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.accessed_card(), Some(uid));
        let action = if trash {
            Choice::Trash(g.piece(uid).unwrap().id.card().trash.unwrap())
        } else {
            Choice::Leave
        };
        g.apply(Action::Encounter(action)).unwrap();
        for server in ["hq", "rd"] {
            for _ in 0..20 {
                let actions = g.actions();
                if actions.contains(&Action::Encounter(Choice::Steal)) {
                    break;
                }
                // A trashed root can now be accessed in Archives itself.
                if g.accessed_card() == Some(uid) {
                    assert!(trash);
                    assert_eq!(actions, [Action::Encounter(Choice::Leave)]);
                    g.apply(Action::Encounter(Choice::Leave)).unwrap();
                } else {
                    assert!(
                        actions.contains(&Action::Continue),
                        "{trash} {server} {actions:?}"
                    );
                    g.apply(Action::Continue).unwrap();
                }
            }
            assert_eq!(g.run.as_ref().unwrap().server, server);
            assert_eq!(g.active_run().unwrap().server, "archives");
            assert_eq!(g.runner.tags, 0);
            g = restore(&g);
            if trash {
                g.begin_recording();
            }
            g.apply(Action::Encounter(Choice::Steal)).unwrap();
        }
        assert_eq!(g.runner.scored.len(), 2);
        assert_eq!(g.runner.tags, 2);
        assert!(g.run.is_none());
    }
}

#[test]
fn off_run_steals_keep_the_actual_origin_even_while_the_attacked_server_is_archives() {
    let mut g = table();
    for card in g.corp.hand.iter_mut().chain(&mut g.corp.deck) {
        card.id = id("hostile_takeover").unwrap();
    }
    let p = &mut g.runner.hand[0];
    p.id = id("divide_and_conquer").unwrap();
    let play = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or(0),
    };
    g.apply(play).unwrap();
    for server in ["hq", "rd"] {
        for _ in 0..20 {
            if g.actions().contains(&Action::Encounter(Choice::Steal)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        g = restore(&g);
        assert_eq!(view(&g, Runner, &g.actions())["run"]["server"], "archives");
        g.begin_recording();
        g.apply(Action::Encounter(Choice::Steal)).unwrap();
        assert!(g.activity().events.iter().any(|event| matches!(&event.fact,
          crate::Occurrence::Scored{from,side:Runner,..} if from.origin(Corp)==Some(server))));
    }
}

#[test]
fn zero_replaces_hq_without_opening_a_breach_or_taking_a_card() {
    for name in [
        "account_siphon",
        "diversion_of_funds",
        "wanton_destruction",
        "vamp",
    ] {
        let mut g = table();
        g.serial = 7;
        g.runner.identity.id = id("iain_stirling_retired_spook").unwrap();
        g.runner.credits = 30;
        g.corp.credits = 30;
        g.corp.hand.truncate(1);
        g.corp.hand[0].id = id("project_atlas").unwrap();
        let agenda = g.corp.hand[0].uid;
        let cost = id(name).unwrap().card().cost.unwrap_or(0);
        attempt(&mut g, name);
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(amount(0)).unwrap();
        assert_eq!(g.corp.credits, 30, "{name}");
        assert_eq!(g.runner.credits, 30 - cost, "{name}");
        assert_eq!(
            g.runner.tags,
            if name == "account_siphon" { 2 } else { 0 },
            "{name}"
        );
        // The public action also pays the ordinary play click. Check the
        // replacement's extra click cost independently from that action.
        assert_eq!(
            g.runner.clicks + 1,
            if name == "diversion_of_funds" { 3 } else { 4 },
            "{name}"
        );
        assert_eq!(g.corp.hand[0].uid, agenda);
        assert_eq!(g.runner.points, 0);
        assert!(g.this_turn.breached.is_empty() && g.run.is_none(), "{name}");
        assert_eq!(
            g.activity()
                .events
                .iter()
                .filter(|e| matches!(e.fact, crate::Occurrence::BreachReplaced { .. }))
                .count(),
            1,
            "{name}"
        );
    }
}

#[test]
fn choosing_zero_replaces_hq_but_declining_reaches_access() {
    let mut g = table();
    g.corp.credits = 3;
    g.begin_recording();
    attempt(&mut g, "account_siphon");
    let played = g
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Played { .. }))
        .unwrap()
        .origin;
    let mut saved = restore(&g);
    assert_eq!(
        saved.actions(),
        [
            Action::Answer(false),
            amount(3),
            amount(2),
            amount(1),
            amount(0)
        ]
    );
    let menu = view(&g, Runner, &g.actions());
    assert_eq!(menu["actions"][0]["mode"], "breach");
    assert_eq!(menu["actions"][1]["amountOffer"]["value"], 3);
    assert_eq!(menu["actions"][1]["amountOffer"]["preferred"], true);
    assert_eq!(
        menu["actions"][1]["labelMessage"],
        serde_json::json!({"key":"@join","args":{"separator":" · ",
            "0":{"key":"Gain {0}₡","args":{"0":6}},"1":{"key":"Take 2 tags"}
        }})
    );
    assert!(saved.apply(amount(4)).is_err());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.run.as_ref().unwrap().phase, Window::Access);
    assert_eq!(g.this_turn.breached, ["hq"]);
    assert_eq!(g.runner.tags, 0);
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::BreachReplaced { .. }))
    );
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    let mut zero = restore(&saved);
    zero.begin_recording();
    zero.apply(amount(0)).unwrap();
    let mut replacements = zero.activity().events.iter().filter(|e| matches!(&e.fact, crate::Occurrence::BreachReplaced { server, target:None, .. } if server=="hq"));
    assert_eq!(replacements.next().unwrap().origin, played);
    assert!(replacements.next().is_none());
    assert_eq!(zero.runner.tags, 2);
    assert_eq!(zero.corp.credits, 3);
    assert!(zero.this_turn.breached.is_empty());
    let before = saved.runner.credits;
    saved.apply(amount(3)).unwrap();
    assert_eq!(saved.runner.credits, before + 6);
    assert_eq!(saved.corp.credits, 0);
    assert_eq!(saved.runner.tags, 2);
    assert_eq!(saved.this_turn.successful.len(), 1);
    assert!(saved.run.is_none());
    assert!(saved.this_turn.breached.is_empty());
}

#[test]
fn a_private_install_can_replace_a_breach_after_declining_the_run_event() {
    let mut g = table();
    let event = g.runner.hand[0].uid;
    g.runner.hand[1].id = id("utopia_shard").unwrap();
    let copy = g.runner.hand[1].uid;
    attempt(&mut g, "vamp");
    let credits = g.runner.credits;
    let clicks = g.runner.clicks;
    assert!(g.actions().contains(&Action::Select(copy)));
    assert!(!view(&g, Corp, &[]).to_string().contains("utopia_shard"));
    let mut g = restore(&g);
    g.apply(Action::Select(event)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    assert!(!view(&g, Corp, &[]).to_string().contains("utopia_shard"));
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(
        !g.activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, crate::Occurrence::BreachReplaced { .. }))
    );
    assert!(g.rig.iter().any(|p| p.uid == copy));
    assert_eq!((g.runner.clicks, g.runner.credits), (clicks, credits));
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn quoted_loss_caps_at_hq_but_voluntary_payment_can_exceed_it() {
    let mut g = table();
    g.corp.credits = 2;
    attempt(&mut g, "vamp");
    let before = g.runner.credits;
    let menu = view(&g, Runner, &g.actions());
    assert_eq!(menu["actions"][3]["amountOffer"]["preferred"], true);
    assert_eq!(menu["actions"][4]["amountOffer"]["preferred"], false);
    assert_eq!(menu["actions"][4]["mode"], 3);
    assert!(g.apply(amount(before + 1)).is_err());
    let mut zero = restore(&g);
    zero.apply(amount(0)).unwrap();
    assert_eq!(zero.runner.tags, 0);
    assert_eq!(zero.corp.credits, 2);
    assert!(zero.this_turn.breached.is_empty());
    g.apply(amount(3)).unwrap();
    assert_eq!(g.runner.credits, before - 3);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.corp.credits, 0);
}

#[test]
fn breach_prices_and_capped_consequences_survive_funding_and_restore() {
    use trace7_cards::selection::breach::Outcome;
    for (name, expected) in [
        (
            "vamp",
            Outcome::Drain {
                credits: 3,
                loss: 1,
                tags: 1,
            },
        ),
        (
            "wanton_destruction",
            Outcome::RandomTrash {
                clicks: 3,
                count: 1,
            },
        ),
    ] {
        let mut g = table();
        g.corp.credits = 1;
        g.corp.hand.truncate(1);
        attempt(&mut g, name);
        let action = amount(3);
        let credits = g.runner.credits;
        let clicks = g.runner.clicks;
        g.manual_funding[Runner as usize] = true;
        g.run.as_mut().unwrap().credits = 2;
        let terms = g.action_terms(&action);
        let quote = terms.breach.unwrap();
        assert_eq!(quote.outcome, expected);
        assert!(!quote.preferred);
        assert_eq!(terms.credits, expected.credits());
        assert_eq!(terms.clicks, expected.clicks());
        let menu = g.actions();
        let i = menu.iter().position(|a| *a == action).unwrap();
        let observed = g.observe(Runner, &menu).unwrap();
        let offer = &observed.offers[i];
        assert_eq!(offer.breach, Some(quote));
        assert_eq!(
            (offer.credit_cost, offer.click_cost),
            if name == "vamp" { (3, 0) } else { (0, 3) }
        );
        assert_eq!(
            view(&g, Runner, &menu)["actions"][i]["amountOffer"]["preferred"],
            false
        );
        // A different loss changes consent even though the selected payment
        // is unchanged. The identity of a random HQ card remains private.
        let signed = |g: &Game| serde_json::to_vec(&g.offer_terms(&action)).unwrap();
        let mut changed = g.clone();
        changed.corp.hand[0].id = id("project_atlas").unwrap();
        assert_eq!(signed(&g), signed(&changed));
        changed.corp.credits = 2;
        changed.corp.hand.push(changed.corp.deck.pop().unwrap());
        assert_ne!(signed(&g), signed(&changed));
        let mut g = restore(&g);
        g.apply(action).unwrap();
        if name == "vamp" {
            assert_eq!(g.funding.as_ref().unwrap().owed(), 3);
            assert_eq!((g.corp.credits, g.runner.tags), (1, 0));
            let mut g = restore(&g);
            g.apply(Action::Funding(2)).unwrap();
            assert_eq!((g.runner.credits, g.runner.clicks), (credits - 1, clicks));
            assert_eq!((g.corp.credits, g.runner.tags), (0, 1));
            assert!(g.funding.is_none() && g.run.is_none());
        } else {
            assert_eq!((g.runner.credits, g.runner.clicks), (credits, clicks - 3));
            assert_eq!(g.corp.discard.len(), 1);
            assert!(!g.corp.discard[0].faceup);
        }
    }
}

#[test]
fn vamp_drains_the_paid_amount_after_the_spending_reaction() {
    let mut g = table();
    let grid = crate::test_support::install(&mut g, "shackleton_grid");
    g.corp.credits = 1;
    attempt(&mut g, "vamp");
    g.run.as_mut().unwrap().credits = 3;
    g.runner.credits = 0;
    g.apply(amount(3)).unwrap();
    assert_eq!(g.prompt.unwrap().source, grid);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    assert_eq!((g.corp.credits, g.runner.tags), (1, 0));

    // Isolate a balance change while payment observers own priority.
    // The earlier offer predicted a loss of one, but X was three.
    for (balance, left) in [(0, 0), (1, 0), (5, 2)] {
        let mut after = restore(&g);
        after.corp.credits = balance;
        after.apply(Action::Answer(false)).unwrap();
        assert_eq!((after.corp.credits, after.runner.tags), (left, 1));
        assert!(after.run.is_none() && after.this_turn.breached.is_empty());
    }
}

#[test]
fn wanton_destruction_counts_live_hq_only_after_spending_the_clicks() {
    let mut g = table();
    g.corp.hand.truncate(1);
    attempt(&mut g, "wanton_destruction");
    let clicks = g.runner.clicks;
    // Stop at the instruction boundary to model an intervening HQ change.
    g.begin_recording();
    assert_eq!(g.selected_price(&amount(3)).1, Some(3));
    g.advance(amount(3)).unwrap();
    assert_eq!(
        g.activity()
            .events
            .iter()
            .filter(|e| matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    side: Runner,
                    amount: -3,
                    spent: true
                }
            ))
            .count(),
        1
    );
    assert_eq!(g.runner.clicks, clicks - 3);
    assert_eq!(g.corp.hand.len(), 1);
    for _ in 0..3 {
        g.corp.hand.push(g.corp.deck.pop().unwrap());
    }
    g.settle().unwrap();
    assert_eq!(g.corp.hand.len(), 1);
    assert_eq!(g.corp.discard.len(), 3);
    assert!(g.corp.discard.iter().all(|p| !p.faceup));
    assert!(g.run.is_none() && g.this_turn.breached.is_empty());
}

#[test]
fn stack_replacement_binds_the_discount_and_tags_once_even_after_a_failed_search() {
    use trace7_cards::selection::breach::Outcome;
    for (name, discount) in [("code_siphon", 3), ("reboot_code_siphon", 5)] {
        let mut g = table();
        let program = id("torch").unwrap();
        g.runner.deck[0].id = program;
        let target = g.runner.deck[0].uid;
        let mut ice = g.corp.deck.pop().unwrap();
        ice.id = id("ice_wall").unwrap();
        g.server_mut("rd").unwrap().ice.push(ice);
        attempt(&mut g, name);
        let accept = Action::Answer(true);
        let quote = g.action_terms(&accept).breach.unwrap();
        assert_eq!(quote.outcome, Outcome::InstallProgram { discount, tags: 1 });
        let menu = g.actions();
        let i = menu.iter().position(|a| *a == accept).unwrap();
        assert_eq!(
            g.observe(Runner, &menu).unwrap().offers[i].breach,
            Some(quote)
        );
        assert_eq!(
            view(&g, Runner, &menu)["actions"][i]["terms"]["detail"]["key"],
            "Take 1 tag"
        );
        assert!(g.breach_quote(&Action::Answer(false)).is_none());
        let mut changed = g.clone();
        changed.server_mut("rd").unwrap().ice.clear();
        let signed = |g: &Game| serde_json::to_vec(&g.offer_terms(&accept)).unwrap();
        assert_ne!(signed(&g), signed(&changed));
        let mut g = restore(&g);
        let credits = g.runner.credits;
        g.apply(accept).unwrap();
        assert_eq!(g.runner.tags, 0);
        for install in [true, false] {
            let mut resumed = restore(&g);
            let pick = if install {
                runner::Choice::Pick(target)
            } else {
                runner::Choice::Pass
            };
            resumed.apply(Action::Runner(pick)).unwrap();
            assert_eq!(resumed.runner.tags, 1);
            assert_eq!(resumed.rig.iter().any(|p| p.uid == target), install);
            let cost = if install {
                program.card().cost.unwrap() - discount
            } else {
                0
            };
            assert_eq!(resumed.runner.credits, credits - cost);
            assert!(resumed.run.is_none() && resumed.this_turn.breached.is_empty());
        }
    }
}

#[test]
fn direct_transfer_is_ascending_and_decline_is_last() {
    let mut g = table();
    g.corp.credits = 7;
    attempt(&mut g, "diversion_of_funds");
    let mut expected: Vec<_> = (0..=5).map(amount).collect();
    expected.push(Action::Answer(false));
    assert_eq!(g.actions(), expected);
    let before = g.runner.credits;
    g.apply(amount(5)).unwrap();
    assert_eq!(g.runner.credits, before + 5);
    assert_eq!(g.corp.credits, 2);
    assert_eq!(g.runner.tags, 0);
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn private_arrangement_survives_a_partial_pick_without_leaking_copy_handles() {
    let mut g = table();
    attempt(&mut g, "indexing");
    assert!(
        view(&g, Runner, &g.actions())["run"]
            .get("replacement")
            .is_none()
    );
    g.apply(Action::Answer(true)).unwrap();
    let cards: Vec<_> = g.corp.deck.iter().map(|p| p.uid).collect();
    let own = view(&g, Runner, &g.actions());
    assert_eq!(own["actions"][0]["id"], "hedge_fund");
    assert!(own["actions"][0].get("card").is_none());
    assert_eq!(own["run"]["replacement"]["source"]["id"], "indexing");
    assert_eq!(own["actions"][3]["deckPosition"], 4);
    let peer = view(&g, Corp, &[]);
    assert!(peer.get("pickProgress").is_none());
    assert_eq!(peer["actions"], serde_json::json!([]));
    g.apply(Action::Select(cards[2])).unwrap();
    let mut saved = restore(&g);
    assert_eq!(saved.corp.deck[0].uid, cards[2]);
    assert_eq!(saved.picks_remaining(), Some(4));
    assert!(
        saved
            .apply_picks(vec![cards[1], cards[1], cards[0], cards[3]])
            .is_err()
    );
    assert!(
        saved
            .apply_picks(vec![cards[2], cards[0], cards[3], cards[4]])
            .is_err()
    );
    saved
        .apply_picks(vec![cards[4], cards[3], cards[0], cards[1]])
        .unwrap();
    for i in [4, 3, 0] {
        g.apply(Action::Select(cards[i])).unwrap();
    }
    assert_eq!(
        g.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>(),
        saved.corp.deck.iter().map(|p| p.uid).collect::<Vec<_>>()
    );
    assert!(saved.this_turn.breached.is_empty());
    assert!(saved.run.is_none());
}

#[test]
fn heap_program_installs_free_before_returning_to_the_action_window() {
    let mut g = table();
    let mut program = g.runner.deck.pop().unwrap();
    program.id = id("cleaver").unwrap();
    program.faceup = true;
    let uid = program.uid;
    g.runner.discard.push(program);
    attempt(&mut g, "retrieval_run");
    let mut saved = restore(&g);
    let before = saved.runner.credits;
    saved.apply(Action::Select(uid)).unwrap();
    assert_eq!(saved.runner.credits, before);
    assert!(!saved.runner_state.free_install());
    assert!(saved.rig.iter().any(|p| p.uid == uid));
    assert!(saved.run.is_none());
    assert!(saved.this_turn.breached.is_empty());
    assert_eq!(saved.phase, Phase::Response);
}

#[test]
fn hidden_hand_random_trash_is_reproducible_and_spends_only_the_pledged_clicks() {
    let mut g = table();
    attempt(&mut g, "wanton_destruction");
    let before = g.runner.clicks;
    let mut saved = restore(&g);
    for next in [&mut g, &mut saved] {
        let observed = next.observe(Runner, &next.actions()).unwrap();
        // Breaching HQ and paying zero clicks are distinct decisions.
        assert!(
            observed
                .offers
                .iter()
                .any(|o| o.mode.as_deref() == Some("breach") && o.amount.is_none())
        );
        assert!(
            observed
                .offers
                .iter()
                .any(|o| o.amount == Some(0) && o.mode.is_none())
        );
        next.apply(amount(2)).unwrap();
        assert_eq!(next.runner.clicks, before - 2);
        assert_eq!(next.corp.discard.len(), 2);
        assert!(next.corp.discard.iter().all(|p| !p.faceup));
        assert!(next.this_turn.breached.is_empty());
    }
    let ids = |g: &Game| g.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(ids(&g), ids(&saved));
}

#[test]
fn replacing_hq_recovers_the_chosen_copy_and_still_accesses_the_root() {
    let mut g = table();
    let root = crate::test_support::install(&mut g, "pad_campaign");
    g.runner.discard = g.runner.deck.drain(..2).collect();
    let recovered = g.runner.discard[1].uid;
    g.begin_recording();
    attempt(&mut g, "rip_deal");
    let origin = g.run.as_ref().unwrap().initiating_play().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.picks_remaining(), Some(1));
    let mut g = restore(&g);
    g.begin_recording();
    g.apply_picks(vec![recovered]).unwrap();
    assert!(g.activity().events.iter().any(|entry| {
        entry.origin == origin
            && matches!(
                entry.fact,
                crate::Occurrence::ToHand { card, from: crate::Location::Discard, .. }
                    if card.uid == recovered
            )
    }));
    assert!(g.runner.hand.iter().any(|p| p.uid == recovered));
    assert_eq!(g.accessed_card(), Some(root));
    assert_eq!(g.run.as_ref().unwrap().breach.hq_accessed, 0);
}

#[test]
fn an_archive_replacement_consumes_one_slot_without_accessing_the_print() {
    let mut g = table();
    let defender = crate::test_support::install(&mut g, "tithe");
    g.corp.discard = g.corp.deck.drain(..2).collect();
    for p in &mut g.corp.discard {
        p.id = id("tithe").unwrap();
        p.faceup = true;
    }
    let target = g.corp.discard[0].uid;
    let p = &mut g.runner.hand[0];
    p.id = id("immolation_script").unwrap();
    let play = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or_default(),
    };
    g.apply(play).unwrap();
    let pick = Action::Encounter(Choice::Archives(target));
    for _ in 0..16 {
        if g.actions().contains(&pick) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(pick.clone()).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Select(defender)).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == target));
    assert!(g.corp.discard.iter().any(|p| p.uid == defender));
    assert!(!g.actions().contains(&pick));
    assert_ne!(g.accessed_card(), Some(target));
    assert!(
        g.before_archives_access(g.corp.discard[1].uid)
            .next()
            .is_none()
    );
}

#[test]
fn dividing_hq_keeps_first_pile_private_and_preserves_the_chosen_order_on_restore() {
    let mut g = table();
    attempt(&mut g, "information_sifting");
    let hand: Vec<_> = g.corp.hand.iter().map(|p| p.uid).collect();
    assert_eq!(g.side, Corp);
    assert!(!g.actions().contains(&Action::Answer(false)));
    g.apply(Action::Select(hand[2])).unwrap();
    let peer = view(&g, Runner, &[]);
    assert!(peer.get("pickProgress").is_none());
    assert!(peer.get("pickGroup").is_none());
    let mut g = restore(&g);
    g.apply(Action::Select(hand[0])).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.side, Runner);
    assert_eq!(g.actions(), [amount(0), amount(1), amount(2), amount(3)]);
    g.apply(amount(0)).unwrap();
    assert_eq!(g.accessed_card(), Some(hand[2]));
    let mut g = restore(&g);
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    assert_eq!(g.accessed_card(), Some(hand[0]));
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    assert!(g.accessed_card().is_none());
    assert!(g.this_turn.breached.is_empty());
}

#[test]
fn purging_a_scored_condition_restores_only_the_point_it_subtracted() {
    let mut g = table();
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("hostile_takeover").unwrap();
    let uid = agenda.uid;
    g.enter_score_area(agenda, Corp, false).unwrap();
    let points = g.corp.points;
    attempt(&mut g, "political_graffiti");
    let source = g.prompt.unwrap().source;
    g.apply(Action::Select(uid)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.corp.points, points - 1);
    assert_eq!(g.piece(source).unwrap().host, Some(uid));
    g.purge().unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.points, points);
    assert!(g.runner.discard.iter().any(|p| p.uid == source));
}

#[test]
fn variable_event_payment_derezzes_only_an_affordable_target_after_committing_x() {
    let mut g = table();
    let cheap = crate::test_support::install(&mut g, "tithe");
    let expensive = crate::test_support::install(&mut g, "palisade");
    let price = g.piece(cheap).unwrap().id.card().cost.unwrap();
    let credits = g.runner.credits;
    attempt(&mut g, "brute_force_hack");
    assert_eq!(g.runner.credits, credits);
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(price),
    ))
    .unwrap();
    assert_eq!(g.runner.credits, credits - price);
    assert_eq!(g.actions(), [Action::Select(cheap)]);
    g.apply(Action::Select(cheap)).unwrap();
    assert!(!g.piece(cheap).unwrap().rezzed);
    assert!(g.piece(expensive).unwrap().rezzed);
}

#[test]
fn a_second_central_has_its_own_disclosure_index_and_only_counts_available_cards() {
    let mut g = table();
    g.corp.hand.truncate(1);
    let held = g.corp.hand[0].uid;
    g.apply(Action::Run("rd".into())).unwrap();
    let outer = g.run.as_mut().unwrap();
    outer.breach.index = 2;
    outer.run_effects_mut().actual_accesses = 2;
    outer.run_effects_mut().rd_accessed = 2;
    outer.breach.total = 3;
    g.begin_recording();
    crate::run::additional_breach(&mut g, "hq").unwrap();
    g.settle().unwrap();
    for _ in 0..6 {
        if g.run
            .as_ref()
            .is_some_and(|r| r.breach.access == Some(held))
        {
            break;
        }
        let actions = g.actions();
        let next = [
            Action::Continue,
            Action::Answer(false),
            Action::Encounter(Choice::Decline),
            Action::Encounter(Choice::Central),
        ]
        .into_iter()
        .find(|a| actions.contains(a))
        .unwrap_or_else(|| panic!("no pass at {:?} {:?}", g.phase, actions));
        g.apply(next).unwrap();
    }
    assert_eq!(g.access_position(held), ("hq", 1, Some(1)));
    let accesses: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Accessed {
                card,
                from,
                index,
                total,
                public,
                ..
            } => Some((card.uid, from.as_str(), *index, *total, *public)),
            _ => None,
        })
        .collect();
    assert_eq!(accesses, [(held, "hq", 1, Some(1), true)]);
    let mut g = restore(&g);
    for seat in [Runner, Corp] {
        let v = view(&g, seat, &g.actions());
        assert_eq!(v["run"]["server"], "rd");
    }
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    let r = g.run.as_ref().unwrap();
    assert_eq!(r.server, "rd");
    assert_eq!(r.run_effects().actual_accesses, 3);
}

#[test]
fn access_order_names_only_the_exposed_root_and_never_the_central_pile() {
    for server in ["hq", "rd"] {
        let mut g = table();
        let hidden = crate::test_support::install(&mut g, "manegarm_skunkworks");
        let known = crate::test_support::install(&mut g, "anoetic_void");
        g.piece_mut(hidden).unwrap().rezzed = false;
        if server == "rd" {
            let root = std::mem::take(&mut g.server_mut("hq").unwrap().root);
            g.server_mut("rd").unwrap().root = root;
        }
        g.apply(Action::Run(server.into())).unwrap();
        for _ in 0..24 {
            if g.actions()
                .contains(&Action::Encounter(Choice::Root(hidden)))
            {
                break;
            }
            let actions = g.actions();
            let next = [
                Action::Continue,
                Action::Answer(false),
                Action::Encounter(Choice::Decline),
                Action::Encounter(Choice::Central),
            ]
            .into_iter()
            .find(|a| actions.contains(a))
            .unwrap_or_else(|| panic!("no pass at {:?} {:?}", g.phase, actions));
            g.apply(next).unwrap();
        }
        let mut g = restore(&g);
        let actions = g.actions();
        let display = |action| crate::view::action(&g, &Action::Encounter(action));
        let concealed = display(Choice::Root(hidden));
        assert_eq!(concealed["card"], g.uid(hidden));
        assert_eq!(concealed["cardPick"], true);
        assert!(concealed.get("id").is_none());
        assert!(
            !concealed
                .to_string()
                .to_ascii_lowercase()
                .contains("manegarm")
        );
        assert!(actions.contains(&Action::Encounter(Choice::Root(known))));
        let visible = display(Choice::Root(known));
        assert_eq!(visible["card"], g.uid(known));
        assert_eq!(visible["id"], "anoetic_void");
        assert_eq!(actions.last(), Some(&Action::Encounter(Choice::Central)));
        let central = display(Choice::Central);
        for key in ["id", "card", "cardPick"] {
            assert!(central.get(key).is_none(), "{central}");
        }
        g.apply(Action::Encounter(Choice::Root(hidden))).unwrap();
    }
}
