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
fn attacked_breach_can_suspend_for_two_central_accesses_without_their_roots() {
    let mut g = table();
    crate::test_support::install(&mut g, "pad_campaign");
    let p = &mut g.runner.hand[0];
    p.id = id("divide_and_conquer").unwrap();
    let play = Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or(0),
    };
    g.apply(play).unwrap();
    for _ in 0..16 {
        if g.run.as_ref().is_some_and(|r| r.off_run()) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    for server in ["hq", "rd"] {
        g = restore(&g);
        assert_eq!(g.run.as_ref().unwrap().server, server);
        let board = view(&g, Runner, &g.actions());
        assert_eq!(board["run"]["server"], "archives");
        assert_eq!(board["accessing"]["from"], server);
        assert!(g.run.as_ref().unwrap().off_run());
        g.apply(Action::Encounter(Choice::Leave)).unwrap();
    }
    assert_eq!(g.breached, ["archives", "hq", "rd"]);
    assert_eq!(g.ran.servers(), ["archives"]);
    assert!(g.run.as_ref().is_none_or(|r| !r.off_run()));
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
fn choosing_zero_replaces_hq_but_declining_reaches_access() {
    let mut g = table();
    g.corp.credits = 3;
    attempt(&mut g, "account_siphon");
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
    assert_eq!(menu["actions"][1]["label"], "Gain 6₡ · Take 2 tags");
    assert!(saved.apply(amount(4)).is_err());
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.run.as_ref().unwrap().phase, Window::Access);
    assert_eq!(g.breached, ["hq"]);
    assert_eq!(g.runner.tags, 0);
    g.apply(Action::Encounter(Choice::Leave)).unwrap();
    let mut zero = restore(&saved);
    zero.apply(amount(0)).unwrap();
    assert_eq!(zero.runner.tags, 2);
    assert_eq!(zero.corp.credits, 3);
    assert!(zero.breached.is_empty());
    let before = saved.runner.credits;
    saved.apply(amount(3)).unwrap();
    assert_eq!(saved.runner.credits, before + 6);
    assert_eq!(saved.corp.credits, 0);
    assert_eq!(saved.runner.tags, 2);
    assert_eq!(saved.successful.len(), 1);
    assert!(saved.run.is_none());
    assert!(saved.breached.is_empty());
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
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == copy));
    assert_eq!((g.runner.clicks, g.runner.credits), (clicks, credits));
    assert!(g.breached.is_empty());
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
    assert!(zero.breached.is_empty());
    g.apply(amount(3)).unwrap();
    assert_eq!(g.runner.credits, before - 3);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.corp.credits, 0);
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
    assert!(g.breached.is_empty());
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
    assert!(saved.breached.is_empty());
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
    assert!(!saved.runner_state.free_install);
    assert!(saved.rig.iter().any(|p| p.uid == uid));
    assert!(saved.run.is_none());
    assert!(saved.breached.is_empty());
    assert_eq!(saved.phase, Phase::Response);
}

#[test]
fn hidden_hand_random_trash_is_reproducible_and_spends_only_the_pledged_clicks() {
    let mut g = table();
    attempt(&mut g, "wanton_destruction");
    let before = g.runner.clicks;
    let mut saved = restore(&g);
    for next in [&mut g, &mut saved] {
        next.apply(amount(2)).unwrap();
        assert_eq!(next.runner.clicks, before - 2);
        assert_eq!(next.corp.discard.len(), 2);
        assert!(next.corp.discard.iter().all(|p| !p.faceup));
        assert!(next.breached.is_empty());
    }
    let ids = |g: &Game| g.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>();
    assert_eq!(ids(&g), ids(&saved));
}
