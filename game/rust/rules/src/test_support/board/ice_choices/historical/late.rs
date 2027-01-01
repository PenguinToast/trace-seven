use super::*;

fn play_card(g: &mut Game, uid: Uid) {
    drive(g, |g| g.phase == Phase::Action, |_, _| None);
    choose(g, |a| matches!(a,Action::Play{uid:other,..}if *other==uid));
}

// historicalIce:1292
#[test]
fn formicary_moves_on_server_approach_then_stops_the_run_on_declining_damage() {
    let mut g = table();
    grip(&mut g, 4);
    let ice = put(&mut g, "formicary", "rd");
    g.corp.credits = 10;
    approach(&mut g, "hq");
    drive(
        &mut g,
        |g| g.run.is_none(),
        |g, a| {
            let answer = Action::Answer(g.side == Corp);
            a.contains(&answer).then_some(answer)
        },
    );
    assert!(piece(&g, ice).rezzed);
    assert_eq!(ice_row(&g, "hq"), [ice]);
    assert!(g.this_turn.successful.is_empty());
}

// historicalIce:1301
#[test]
fn rotating_the_stack_determines_income_and_advancement_before_border_control_ends_the_run() {
    let mut g = table();
    let border = rez(&mut g, "border_control", "rd");
    let slots = rez(&mut g, "slot_machine", "rd");
    for _ in 0..3 {
        zone(&mut g, "sure_gamble", "deck");
    }
    let top = zone(&mut g, "corroder", "deck");
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| {
            g.phase == Phase::Run
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == Window::EncounterIce)
        },
        |_, a| pick(a, top),
    );
    assert_eq!(g.runner.deck.last().unwrap().uid, top);
    let start = g.corp.credits;
    first(&mut g, slots, 1);
    row(&mut g, slots, 2, |_, a| pick(a, border));
    assert_eq!(g.corp.credits, start + 3);
    assert_eq!(piece(&g, border).advancement, 3);
    drive(&mut g, |g| g.side == Corp, |_, _| None);
    ability(&mut g, border);
    assert!(ended(&g));
    assert!(has(&g.corp.discard, border));
}

// historicalIce:1327
#[test]
fn failed_rez_trace_allows_the_corp_to_rez_the_same_ice_and_bid_again() {
    let mut g = table();
    let ice = put(&mut g, "tmi", "rd");
    g.corp.credits = 10;
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| {
            g.actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..}if *uid==ice))
        },
        |_, _| None,
    );
    for boost in [2, 0] {
        choose(&mut g, |a| matches!(a,Action::Rez{uid,..}if *uid==ice));
        g.apply(Action::Bid(0)).unwrap();
        g.apply(Action::Bid(boost)).unwrap();
        assert_eq!(piece(&g, ice).rezzed, boost == 0);
        assert_eq!(g.side, Corp);
    }
    assert_eq!(g.corp.credits, 4);
}

// historicalIce:1342
#[test]
fn resuming_information_sifting_does_not_grant_an_additional_hq_access() {
    let mut g = table();
    let op = add(&mut g, "information_sifting");
    let first = add(&mut g, "offworld_office");
    let second = add(&mut g, "pad_campaign");
    let outside = add(&mut g, "offworld_office");
    add(&mut g, "hedge_fund");
    play_card(&mut g, op);
    drive(
        &mut g,
        |g| g.side == Corp && pick(&g.actions(), first).is_some(),
        |_, _| None,
    );
    pick_one(&mut g, first);
    pick_one(&mut g, second);
    choose(&mut g, |a| decline(std::slice::from_ref(a)).is_some());
    assert_eq!(g.side, Runner);
    let pile = g.actions()[0].clone();
    g.apply(pile).unwrap();
    for uid in [first, second] {
        g = restore(&g);
        assert_eq!(g.run.as_ref().unwrap().breach.access, Some(uid));
        let a = if uid == first {
            Choice::Steal
        } else {
            Choice::Leave
        };
        g.apply(Action::Encounter(a)).unwrap();
    }
    drive(
        &mut g,
        |g| g.run.is_none(),
        |g, _| {
            assert!(g.run.as_ref().unwrap().breach.access.is_none());
            None
        },
    );
    assert_eq!(ids(&g.runner.scored), [first]);
    assert!(has(&g.corp.hand, second) && has(&g.corp.hand, outside));
}

// historicalIce:1359
#[test]
fn free_rez_after_losing_muertos_precedes_the_draw_or_prey_trash_on_restore() {
    for hunt in [false, true] {
        let mut g = table();
        let pad = put(&mut g, "pad_campaign", "new");
        let gang = put(&mut g, "muertos_gang_member", "");
        let grip = g.runner.hand.len();
        let wall = if hunt {
            let wall = rez(&mut g, "ice_wall", "rd");
            let breaker = put(&mut g, "corroder", "");
            let prey = add(&mut g, "prey");
            play_card(&mut g, prey);
            drive(
                &mut g,
                |g| g.side == Corp && pick(&g.actions(), pad).is_some(),
                |g, a| {
                    let dest = Action::Runner(runner::Choice::Run("rd".to_string()));
                    full(g, breaker)
                        .or_else(|| a.contains(&dest).then_some(dest))
                        .or_else(|| pick(a, gang))
                        .or_else(|| {
                            a.contains(&Action::Answer(true))
                                .then_some(Action::Answer(true))
                        })
                },
            );
            assert!(has(&g.server("rd").unwrap().ice, wall));
            Some(wall)
        } else {
            g.phase = Phase::Response;
            ability(&mut g, gang);
            assert_eq!(g.runner.hand.len(), grip);
            None
        };
        assert!(has(&g.runner.discard, gang));
        let credits = g.corp.credits;
        let mut g = restore(&g);
        assert_eq!(g.side, Corp);
        pick_one(&mut g, pad);
        assert!(piece(&g, pad).rezzed);
        assert_eq!(g.corp.credits, credits);
        if let Some(wall) = wall {
            assert!(has(&g.corp.discard, wall))
        } else {
            assert_eq!(g.runner.hand.len(), grip + 1)
        }
    }
}
