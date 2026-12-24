//! Score and install timing in five protected remotes (remotePayoffs).
use super::office::Office;
use crate::{Offer, tests::pilot::registered};
use trace7_rules::{Action, Phase, Side::Corp, id};

fn network(credits: i16, roots: &[&str]) -> Office {
    // Register the installed cards at construction, so spending a click
    // records the history used by a facedown repeat-action observer.
    let sites: Vec<_> = ["drafter","drafter","drafter","ablative_barrier","ablative_barrier"]
        .into_iter().enumerate().map(|(i,gate)|serde_json::json!({
            "id":format!("remote{}",i+1), "ice":[gate], "root":roots.get(i).into_iter().collect::<Vec<_>>(),
        })).collect();
    let mut t = Office::prepared(crate::tests::pilot::Pilot::open(serde_json::json!({
        "side":"corp","clicks":3,
        "corp":{"identity":"haas_bioroid_precision_design","credits":credits,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":sites
    })));
    t.game.goal = 7;
    t.own = registered("nrdb99046");
    t.opponent = registered("worlds26-03-runner");
    t
}

fn turn(t: &mut Office) -> Vec<Offer> {
    let mut decisions = vec![];
    for _ in 0..100 {
        if t.game.winner.is_some()
            || t.game.phase == Phase::Action
                && t.game.corp.clicks == 0
                && !t
                    .game
                    .actions()
                    .iter()
                    .any(|a| matches!(a, Action::Score(_)))
        {
            return decisions;
        }
        if t.game.phase == Phase::Response && t.game.can_combine() {
            t.game.combine().unwrap()
        } else if t.game.side == Corp && t.game.phase != Phase::Response {
            decisions.push(t.step())
        } else {
            let menu = t.game.actions();
            let a = menu
                .iter()
                .find(|a| matches!(a, Action::Continue))
                .unwrap_or(&menu[0])
                .clone();
            t.apply(a)
        }
    }
    panic!("unresolved Corp action phase")
}

#[test]
fn recover_and_replay_a_double_with_the_score_click_only_when_funded() {
    for credits in [10, 9] {
        let mut t = network(
            credits,
            &[
                "the_powers_that_be",
                "synchrocyclotron",
                "wage_workers",
                "tiered_subscription",
            ],
        );
        let first = t.add("melies_city_luxury_line");
        t.add("send_a_message");
        t.add("flood_the_market");
        let discard = t.copy("fully_operational");
        t.game.corp.discard.push(discard);
        let log = turn(&mut t);
        assert_eq!(
            t.game.corp.scored.first().map(|p| p.uid),
            Some(first),
            "{credits}"
        );
        assert_eq!(
            log.iter()
                .filter(|a| a.kind == "play" && a.id == Some(id("flood_the_market").unwrap()))
                .count(),
            if credits == 10 { 2 } else { 1 }
        );
        assert_eq!(t.game.corp.points, if credits == 10 { 6 } else { 3 });
    }
}

#[test]
fn refilling_the_vacated_remote_still_requires_the_double_discount() {
    for active in [true, false] {
        let mut t = network(
            1,
            &[
                "synchrocyclotron",
                "wage_workers",
                "tiered_subscription",
                "tiered_subscription",
                "humanoid_resources",
            ],
        );
        let machine = &mut t.game.servers[3].root[0];
        machine.rezzed = active;
        machine.faceup = active;
        let uid = machine.uid;
        let agenda = t.top("send_a_message");
        t.add("flood_the_market");
        turn(&mut t);
        assert_eq!(t.scored(agenda), active);
        assert_eq!(t.in_hq(agenda), !active);
        assert_eq!(t.site(uid), "remote1");
    }
}

#[test]
fn fill_a_third_remote_before_the_payoff_only_when_it_refunds_a_click() {
    for credits in [3, 2] {
        let mut t = network(credits, &["wage_workers", "tiered_subscription"]);
        let workers = t.game.servers[3].root[0].uid;
        t.add("the_powers_that_be");
        t.add("synchrocyclotron");
        let spare = t.add("wage_workers");
        t.add("fully_operational");
        let log = turn(&mut t);
        assert_eq!(t.piece(workers).rezzed, credits == 3);
        if credits == 3 {
            assert!(t.site(spare).starts_with("remote"));
        } else {
            assert!(t.in_hq(spare));
        }
        assert_eq!(
            log.iter()
                .filter(|a| matches!(a.mode.as_deref(), Some("gain-2-credits" | "draw-2-cards")))
                .count(),
            if credits == 3 { 6 } else { 5 }
        );
    }
}

#[test]
fn dig_above_the_hand_limit_once_for_the_missing_agenda() {
    let mut t = network(
        11,
        &[
            "synchrocyclotron",
            "tiered_subscription",
            "tiered_subscription",
            "wage_workers",
        ],
    );
    for print in [
        "fully_operational",
        "flood_the_market",
        "predictive_planogram",
        "predictive_planogram",
        "top_down_solutions",
        "top_down_solutions",
    ] {
        t.add(print);
    }
    let agenda = t.top("send_a_message");
    let log = turn(&mut t);
    assert_eq!(log[0].id, Some(id("fully_operational").unwrap()));
    assert_eq!(
        log.iter()
            .filter(|a| a.mode.as_deref() == Some("draw-2-cards"))
            .count(),
        1
    );
    assert!(t.scored(agenda));
}

#[test]
fn a_score_trigger_develops_a_room_instead_of_exposing_an_unfunded_agenda() {
    let mut t = network(0, &["wage_workers", "tiered_subscription", "spin_doctor"]);
    t.live("the_powers_that_be", "remote4");
    let first = t.put("project_ingatan", "remote5");
    t.game.piece_mut(first).unwrap().advancement = 3;
    let prize = t.add("send_a_message");
    t.add("flood_the_market");
    let development = t.add("humanoid_resources");
    t.game.corp.clicks = 0;
    t.apply(Action::Score(first));
    turn(&mut t);
    assert!(t.in_hq(prize));
    assert_eq!(t.site(development), "remote5");
}

#[test]
fn draw_the_missing_remote_setup_before_banking_idle_credits() {
    let mut t = network(6, &["tiered_subscription", "tiered_subscription"]);
    t.add("send_a_message");
    t.add("melies_city_luxury_line");
    t.add("flood_the_market");
    t.game.corp.clicks = 1;
    let rank = |t: &Office| {
        let v = t.observe();
        let seat = crate::Seat::new(&v, &t.memory, t.context());
        seat.draw_priority(v.corp.hand_size as i64) > seat.credit_priority()
    };
    assert!(rank(&t));
    t.game.corp.deck.truncate(3);
    assert!(!rank(&t));
}
