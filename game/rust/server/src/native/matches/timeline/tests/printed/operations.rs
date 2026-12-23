use super::*;

#[test]
fn a_spent_red_level_mode_is_absent_when_the_remaining_modes_are_rebuilt() {
    let mut t = Table::open(Corp, json!({"corp":{"hand":["red_level_clearance"]}}));
    t.play("red_level_clearance");
    let gain = t.offer(|a| a["mode"] == "gain-2-credits");
    t.apply(&gain);
    let before = t.game.trusted_game();
    let (clicks, credits) = (before.corp.clicks, before.corp.credits);
    t.resume();
    assert_eq!(t.game.trusted_game().corp.credits, credits);
    assert!(!t.menu().iter().any(|a| a["mode"] == "gain-2-credits"));
    t.stale(&gain);
    t.act("gain-1-click");
    let g = t.game.trusted_game();
    assert_eq!(g.corp.clicks, clicks + 1);
    assert_eq!(g.corp.credits, credits);
}

#[test]
fn mitosis_installs_and_locks_exactly_the_chosen_pair_or_singleton() {
    let mut base = Table::open(
        Corp,
        json!({"corp":{"hand":["mitosis","nico_campaign","clearinghouse"]}}),
    );
    base.play("mitosis");
    base.take(|a| a["id"] == "nico_campaign");
    for extra in [false, true] {
        let mut t = base.fork();
        if extra {
            t.take(|a| a["id"] == "clearinghouse");
        } else {
            t.act("decline");
        }
        t.resume();
        let g = t.game.trusted_game();
        let cards: Vec<_> = g.servers.iter().flat_map(|s| &s.root).collect();
        assert_eq!(cards.len(), 1 + usize::from(extra));
        assert_eq!(g.score_locks.len(), cards.len());
        assert!(cards.iter().any(|p| p.id.name() == "nico_campaign"));
        assert_eq!(cards.iter().any(|p| p.id.name() == "clearinghouse"), extra);
        for p in cards {
            assert_eq!(p.advancement, 2);
            assert!(g.score_locks.iter().any(
                |l| l.target == Some(p.uid) && l.scope == trace7_rules::ScoreScope::ScoreAndRez
            ));
        }
    }
}

#[test]
fn a_class_act_draw_still_owes_two_cards_while_sprint_has_already_drawn_three() {
    let mut t = Table::open(
        Runner,
        json!({
            "runner":{"deck":["sure_gamble","unity","mayfly","cleaver"]},
            "rig":["the_class_act","verbal_plasticity"]
        }),
    );
    let cards: Vec<_> = t
        .game
        .trusted_game()
        .runner
        .deck
        .iter()
        .map(|p| p.uid)
        .collect();
    let top = t
        .game
        .trusted_game()
        .handle(&t.game.trusted_game().runner.deck[0]);
    t.act("draw");
    let bottom = t.offer(|a| a["card"] == top);
    assert!(t.game.trusted_game().runner.hand.is_empty());
    t.resume();
    t.apply(&bottom);
    let player = &t.game.trusted_game().runner;
    assert_eq!(player.hand.len(), 2);
    for &uid in &cards[1..3] {
        assert!(player.hand.iter().any(|p| p.uid == uid));
    }
    assert_eq!(player.deck.last().unwrap().uid, cards[0]);

    let mut corp = Table::open(
        Corp,
        json!({"corp":{"hand":["sprint"],"deck":["hedge_fund","ice_wall","palisade","clearinghouse"]}}),
    );
    let n = corp.game.trusted_game().corp.deck.len();
    corp.play("sprint");
    assert_eq!(corp.game.trusted_game().corp.deck.len(), n - 3);
    corp.resume();
    assert_eq!(corp.game.trusted_game().corp.deck.len(), n - 3);
    for _ in 0..2 {
        corp.act("select");
    }
    assert_eq!(corp.game.trusted_game().corp.deck.len(), n - 1);
}

#[test]
fn the_optional_oppo_payment_cannot_repeat_the_original_two_tags() {
    let mut t = Table::open(
        Corp,
        json!({
            "corp":{"credits":10,"hand":["oppo_research"]},
            "flags":{"lastTrash":1},
            "runner":{"scored":["send_a_message"]}
        }),
    );
    t.act("credit");
    t.play("oppo_research");
    for pay in [false, true] {
        let mut restored = t.fork();
        let g = restored.game.trusted_game();
        assert_eq!(g.runner.tags, 2);
        assert_eq!(g.corp.credits, 9);
        assert_eq!(restored.menu().len(), 2);
        restored.take(|a| a["answer"] == pay);
        let g = restored.game.trusted_game();
        assert_eq!(g.corp.credits, if pay { 4 } else { 9 });
        assert_eq!(g.runner.tags, if pay { 4 } else { 2 });
    }
}

#[test]
fn bling_remembers_which_play_left_the_console_even_with_a_duplicate_in_grip() {
    let mut t = Table::open(
        Runner,
        json!({
            "rig":[{"id":"bling","hosted":["botulus","privileged_access"]}],
            "runner":{"hand":["privileged_access"]},
            "servers":[{"id":"hq","ice":["palisade"]},{"id":"rd","ice":["palisade"]}]
        }),
    );
    let g = t.game.trusted_game();
    let hq = g.servers.iter().find(|s| s.id == "hq").unwrap().ice[0].clone();
    let ice = g.handle(&hq);
    let event = g
        .hosted
        .iter()
        .find(|p| p.id.name() == "privileged_access")
        .unwrap();
    let (grip, hosted, handle) = (g.runner.hand[0].uid, event.uid, g.handle(event));
    t.play("botulus");
    t.resume();
    t.take(|a| a["card"] == ice);
    let g = t.game.trusted_game();
    assert!(
        g.rig
            .iter()
            .any(|p| p.id.name() == "botulus" && p.host == Some(hq.uid))
    );
    t.take(|a| a["kind"] == "play" && a["card"] == handle);
    t.resume();
    assert_eq!(t.view(Runner)["run"]["server"], "archives");
    t.act("continue");
    let r = &t.game.trusted_game().runner;
    assert_eq!(r.tags, 1);
    assert!(r.discard.iter().any(|p| p.uid == hosted));
    assert!(r.hand.iter().any(|p| p.uid == grip));
}
