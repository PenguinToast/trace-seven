//! tests/ai/historicalRunner.test.ts
use super::*;
fn turn() -> Office {
    let mut t = rig(None);
    t.opponent = pool(&[("hedge_fund", 8), ("ice_wall", 2)]);
    t
}
fn prize(t: &mut Office) -> Uid {
    let p = t.copy("hostile_takeover");
    let uid = p.uid;
    t.game.corp.deck.insert(1, p);
    t.opponent = pool(&[("hedge_fund", 8), ("hostile_takeover", 1)]);
    uid
}
#[test]
fn leave_a_transaction_in_archives_to_check_a_facedown_card() {
    let mut t = rig(None);
    t.rig("record_reconstructor");
    let tx = discard(&mut t, "hedge_fund", true);
    let agenda = discard(&mut t, "project_vitruvius", false);
    run(&mut t, "archives");
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == tx));
}
#[test]
fn replace_a_lethal_archives_breach_and_remove_the_ambush() {
    let mut t = rig(None);
    t.rig("record_reconstructor");
    discard(&mut t, "hedge_fund", true);
    let hit = discard(&mut t, "shock", true);
    run(&mut t, "archives");
    assert_eq!(t.game.corp.deck[0].uid, hit);
    assert!(t.game.winner.is_none());
}
#[test]
fn reach_beneath_a_retained_top_card_with_a_second_medium_run() {
    let mut t = turn();
    t.rig("medium");
    let agenda = prize(&mut t);
    run(&mut t, "rd");
    assert!(!t.game.runner.scored.iter().any(|p| p.uid == agenda));
    let old = std::mem::replace(&mut t.opponent, pool(&[("hedge_fund", 8), ("ice_wall", 2)]));
    assert!(route(&t, None, "rd") > 400);
    t.opponent = old;
    run(&mut t, "rd");
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
}
#[test]
fn search_for_the_breaker_needed_on_the_central_over_a_duplicate_class() {
    let mut t = rig(None);
    t.opponent = pool(&[("ice_wall", 3)]);
    t.live("ice_wall", "rd");
    t.add("mimic");
    t.top("mimic");
    let answer = t.top("corroder");
    t.add("special_order");
    play(&mut t, "special_order");
    assert!(t.game.runner.hand.iter().any(|p| p.uid == answer));
}
#[test]
fn siphon_only_when_the_tags_can_be_cleared_before_a_lethal_response() {
    for (left, want) in [(4, (7, 2)), (0, (12, 0))] {
        let mut t = rig(None);
        t.opponent = pool(&[("scorched_earth", 2)]);
        // The reference starts after paying for play. Use a legal click.
        t.game.runner.clicks = left + 1;
        t.game.corp.credits = 12;
        t.add("hedge_fund");
        t.add("account_siphon");
        play(&mut t, "account_siphon");
        assert_eq!((t.game.corp.credits, t.game.runner.tags), want);
    }
}
#[test]
fn a_paid_designation_makes_a_second_run_to_a_stale_top_profitable() {
    let mut t = rig(None);
    t.opponent = pool(&[("ice_wall", 1), ("hedge_fund", 8)]);
    t.live("ice_wall", "hq");
    // With a one-card grip the planner refills before installation.
    t.add("mimic");
    t.add("mimic");
    let contract = t.add("temujin_contract");
    assert_eq!(t.pick().id, id("temujin_contract").ok());
    play(&mut t, "temujin_contract");
    let uid = t.game.uid(contract);
    assert_eq!(t.memory.runs.marked(&uid), Some("rd"));
    assert!(t.game.rig.iter().any(|p| p.uid == contract));
    t.game.runner.credits = 0;
    run(&mut t, "rd");
    assert_eq!(t.game.runner.credits, 4);
    assert!(route(&t, None, "rd") > 400);
}
#[test]
fn repeated_income_prefers_an_open_server_to_paying_for_each_access() {
    let mut t = rig(None);
    t.opponent = pool(&[("ice_wall", 2), ("hedge_fund", 8)]);
    t.live("ice_wall", "hq");
    t.live("ice_wall", "rd");
    // Better immediate access, but the server can disappear on trash.
    t.put("pad_campaign", "new");
    t.add("mimic");
    t.add("mimic");
    let contract = t.add("temujin_contract");
    play(&mut t, "temujin_contract");
    let uid = t.game.uid(contract);
    assert_eq!(t.memory.runs.marked(&uid), Some("archives"));
    t.game.runner.credits = 0;
    run(&mut t, "archives");
    assert_eq!(t.game.runner.credits, 4);
    assert!(route(&t, None, "archives") > 400);
    t.game.runner.credits = 10;
    let substitute = |t: &Office| {
        let v = t.observe();
        Seat::new(&v, &t.memory, t.context())
            .open_assignment()
            .is_some()
    };
    assert!(substitute(&t));
    discard(&mut t, "shock", true);
    assert!(!substitute(&t));
}
#[test]
fn bypass_a_wall_but_not_a_guard() {
    for (name, passable) in [("ice_wall", true), ("guard", false)] {
        let mut t = turn();
        t.live(name, "rd");
        t.add("inside_job");
        let score = route(&t, Some("inside_job"), "rd");
        // Unavailable routes have zero utility in this policy.
        assert_eq!(score > 0, passable, "{name} {score}");
    }
}
#[test]
fn protected_mill_can_empty_the_last_three_cards() {
    let mut t = turn();
    t.game.this_turn.successful.push("hq".into());
    t.rig("paparazzi");
    t.rig("data_leak_reversal");
    t.game.corp.deck.truncate(3);
    assert_eq!(t.pick().id, id("data_leak_reversal").ok());
}
#[test]
fn spend_wheel_counters_on_the_attacked_server() {
    let mut t = rig(None);
    let wheel = t.rig("the_turning_wheel");
    t.game.piece_mut(wheel).unwrap().power = 2;
    let agenda = prize(&mut t);
    run(&mut t, "rd");
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
}
#[test]
fn spend_only_enough_power_to_cover_the_remaining_pile() {
    let mut t = rig(None);
    let wheel = t.rig("the_turning_wheel");
    t.game.piece_mut(wheel).unwrap().power = 4;
    let agenda = prize(&mut t);
    t.game.corp.deck.truncate(2);
    run(&mut t, "rd");
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
    assert_eq!(t.game.piece_mut(wheel).unwrap().power, 2);
}

#[test]
fn preserve_central_power_on_a_stopped_run() {
    let mut t = rig(None);
    let wheel = t.rig("the_turning_wheel");
    t.game.piece_mut(wheel).unwrap().power = 2;
    t.live("ice_wall", "rd");
    run(&mut t, "rd");
    // No paid access was spent. The unsuccessful run earns one more.
    assert_eq!(t.game.piece_mut(wheel).unwrap().power, 3);
}

#[test]
fn fund_equipment_rebates_only_before_rig_construction() {
    let mut t = turn();
    t.add("technical_writer");
    let bid = |t: &Office| {
        let v = t.observe();
        let seat = Seat::new(&v, &t.memory, t.context());
        let writer = v
            .offers
            .iter()
            .find(|a| a.id == id("technical_writer").ok())
            .unwrap();
        seat.play(writer)
    };
    assert_eq!(bid(&t), 0);
    for name in ["corroder", "gordian_blade", "mimic", "datasucker"] {
        t.add(name);
    }
    assert!(bid(&t) > 0);
    let mut t = turn();
    let writer = t.rig("technical_writer");
    t.game.piece_mut(writer).unwrap().credits = 4;
    t.game.runner.credits = 1;
    assert_eq!(t.pick().id, id("technical_writer").ok());
}

#[test]
fn preserve_a_card_for_cybernetic_damage_unless_the_rig_prevents_it() {
    let mut t = turn();
    t.add("net_ready_eyes");
    t.add("corroder");
    t.game.runner.clicks = 1;
    assert_ne!(t.pick().id, id("net_ready_eyes").ok());
    t.rig("chrome_parlor");
    assert_eq!(t.pick().id, id("net_ready_eyes").ok());
}
#[test]
fn runner_trades_the_expensive_stop_for_a_breakable_barrier_once() {
    let mut t = rig(None);
    t.opponent = pool(&[("ice_wall", 1), ("tollbooth", 1)]);
    t.rig("corroder");
    let hard = t.live("tollbooth", "rd");
    let easy = t.live("ice_wall", "archives");
    t.add("escher");
    t.choose(|a| a.kind == "play" && a.id == id("escher").ok());
    finish(&mut t, Runner, 20);
    assert_eq!(t.site(hard), "archives");
    assert_eq!(t.site(easy), "rd");
}
#[test]
fn corp_reinforces_rd_and_leaves_the_better_layout_intact() {
    let mut t = Office::listed(&[("corroder", 1)]);
    t.rig("corroder");
    let hard = t.live("tollbooth", "archives");
    let easy = t.live("ice_wall", "rd");
    let agenda = t.put("mandatory_seed_replacement", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 6;
    t.apply(Action::Score(agenda));
    finish(&mut t, Corp, 20);
    assert_eq!(t.site(hard), "rd");
    assert_eq!(t.site(easy), "archives");
}

fn protected(t: &mut Office) -> (String, Uid) {
    let agenda = t.put("priority_requisition", "new");
    t.game.piece_mut(agenda).unwrap().advancement = 2;
    for _ in 0..4 {
        t.add("diesel");
    }
    (t.site(agenda), agenda)
}
#[test]
fn fetch_a_run_event_then_steal_when_rezzing_is_blocked() {
    let mut t = turn();
    let (site, agenda) = protected(&mut t);
    t.put("ice_wall", &site);
    t.game.bad_pub = 1;
    let event = discard(&mut t, "blackmail", true);
    discard(&mut t, "same_old_thing", true);
    t.add("deja_vu");
    t.game.runner.credits = 3;
    t.game.runner.clicks = 2;
    assert_eq!(t.pick().id, id("deja_vu").ok());
    let deck = std::mem::replace(
        &mut t.opponent,
        pool(&[("ice_wall", 3), ("priority_requisition", 3)]),
    );
    play(&mut t, "deja_vu");
    assert!(t.game.runner.hand.iter().any(|p| p.uid == event));
    let prior = std::mem::replace(&mut t.opponent, deck);
    assert_eq!(t.pick().id, id("blackmail").ok());
    t.opponent = prior;
    play(&mut t, "blackmail");
    assert!(t.game.runner.scored.iter().any(|p| p.uid == agenda));
}
#[test]
fn bypass_rez_opportunities_only_when_needed() {
    let mut t = turn();
    let (site, _) = protected(&mut t);
    t.add("blackmail");
    t.game.bad_pub = 1;
    assert_eq!(t.pick().server.as_deref(), Some(site.as_str()));
    t.put("ice_wall", &site);
    assert_eq!(t.pick().id, id("blackmail").ok());
    t.live("ice_wall", &site);
    assert!(route(&t, Some("blackmail"), &site) <= 0);
}
#[test]
fn spend_two_replay_clicks_only_with_bad_publicity() {
    let mut t = turn();
    let (site, _) = protected(&mut t);
    t.put("ice_wall", &site);
    t.rig("same_old_thing");
    discard(&mut t, "blackmail", true);
    discard(&mut t, "diesel", true);
    t.game.runner.credits = 1;
    t.game.runner.clicks = 2;
    assert_ne!(t.pick().id, id("same_old_thing").ok());
    t.game.bad_pub = 1;
    assert_eq!(t.pick().id, id("same_old_thing").ok());
}
