//! tests/engine/auditOperationModes.test.ts
use super::super::identity::{through, turn};
use super::*;

#[test]
fn oxygen_shortage_only_returns_clicks_if_no_grip_card_is_surrendered() {
    let mut b = fixture();
    b.game.corp.credits = 15;
    let grip = b.game.runner.hand.len();
    let clicks = b.game.corp.clicks;
    play(&mut b, "o_shortage");
    boolean(&mut b, true);
    finish(&mut b);
    assert_eq!(b.game.runner.hand.len(), grip - 1);
    // The fixture plays from the click menu. Count the clicks spent to play.
    assert_eq!(b.game.corp.clicks + 1, clicks);
    let other = std::mem::take(&mut b.game.runner.hand);
    b.game.runner.discard.extend(other);
    play(&mut b, "o_shortage");
    finish(&mut b);
    assert_eq!(b.game.corp.clicks + 2, clicks + 2);
}

#[test]
fn kill_switch_publicly_reveals_even_when_the_trace_misses_and_stealing_is_impossible() {
    let mut b = fixture();
    b.game.corp.credits = 10;
    let k = play(&mut b, "kill_switch");
    let agenda = top(&mut b, "napd_contract");
    runner(&mut b);
    b.game.runner.credits = 3;
    b.run("rd");
    through(&mut b, |b| b.game.actions().contains(&Action::Bid(0)));
    let target = piece(&b, agenda).id;
    assert!(b.game.activity().events.iter().any(|e| {
        matches!(&e.fact, crate::Occurrence::Reveal { side: Corp, ids, .. } if ids == &[target])
    }));
    exact(&mut b, Action::Bid(0));
    exact(&mut b, Action::Bid(3));
    finish(&mut b);
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.corp.deck, agenda));
    assert_eq!(b.game.current(Corp).unwrap().uid, k);
}

fn resolve_lockdown(b: &mut Board) {
    if b.game
        .actions()
        .contains(&Action::Runner(crate::runner::Choice::Assign(Some(
            "archives".into(),
        ))))
    {
        central(b, "archives");
    }
    finish(b);
}

#[test]
fn lockdowns_exclude_each_other_until_the_next_corp_turn_begins() {
    let names = [
        "next_activation_command",
        "hyoubu_precog_manifold",
        "sync_rerouting",
        "argus_crackdown",
        "napd_cordon",
    ];
    for (i, name) in names.iter().enumerate() {
        let mut b = fixture();
        b.game.corp.hand.truncate(2);
        live(&mut b, "ice_wall", "rd");
        let current = hand(&mut b, name);
        let next = hand(&mut b, names[(i + 1) % names.len()]);
        b.game.corp.credits = 20;
        play_copy(&mut b, current);
        resolve_lockdown(&mut b);
        assert!(!playable(&b, next), "{name}");
        turn(&mut b, Runner);
        assert_eq!(b.game.lockdown().unwrap().uid, current);
        assert!(has(&b.game.corp.hand, next));
        turn(&mut b, Corp);
        assert!(has(&b.game.corp.discard, current));
        play_copy(&mut b, next);
        resolve_lockdown(&mut b);
        assert_eq!(b.game.lockdown().unwrap().uid, next);
    }
}

fn current(b: &mut Board, print: &str) -> Uid {
    let uid = play(b, print);
    if print == "targeted_marketing" {
        exact(b, Action::Name(id("daily_casts").unwrap()));
    }
    finish(b);
    assert_eq!(b.game.current(Corp).unwrap().uid, uid, "{print}");
    uid
}

#[test]
fn replacing_a_current_discards_the_first_copy_and_stealing_an_agenda_discards_the_next() {
    for print in [
        "enhanced_login_protocol",
        "cerebral_static",
        "targeted_marketing",
        "paywall_implementation",
        "lag_time",
        "manhunt",
        "housekeeping",
        "predictive_algorithm",
        "defective_brainchips",
        "media_blitz",
        "surveillance_sweep",
        "clones_are_not_people",
        "service_outage",
        "door_to_door",
        "scarcity_of_resources",
        "enforced_curfew",
        "rolling_brownout",
        "death_and_taxes",
        "kill_switch",
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        b.game.runner.credits = 10;
        let first = current(&mut b, print);
        let next = current(&mut b, print);
        assert!(has(&b.game.corp.discard, first), "{print}");
        let target = top(&mut b, "hostile_takeover");
        runner(&mut b);
        b.run("rd");
        for _ in 0..32 {
            if b.offers().iter().any(|a| a["access"] == "steal") {
                b.choose(|a| a["access"] == "steal");
                break;
            }
            let menu = b.game.actions();
            let index = menu
                .iter()
                .position(|a| matches!(a, Action::Continue | Action::Bid(0) | Action::Answer(true)))
                .unwrap_or_else(|| panic!("{print} unable to reach steal: {menu:?}"));
            b.choose_index(index, None);
        }
        assert!(has(&b.game.runner.scored, target), "{print}");
        assert!(has(&b.game.corp.discard, next), "{print}");
    }
}

#[test]
fn pivot_can_install_another_card_only_at_threat_three() {
    for points in [2, 3] {
        let mut b = fixture();
        let target = top(&mut b, "hostile_takeover");
        let other = hand(&mut b, "ice_wall");
        b.game.runner.points = points;
        play(&mut b, "pivot");
        select(&mut b, target);
        if points == 3 {
            if b.game.actions().contains(&Action::Select(other)) {
                select(&mut b, other);
            }
            let action = b
                .game
                .actions()
                .into_iter()
                .find(|a| {
                    matches!(a, Action::Install { uid, server: Some(s), .. }
                                    if *uid == other && s == "hq")
                })
                .unwrap();
            exact(&mut b, action);
        }
        finish(&mut b);
        assert!(has(&b.game.corp.hand, target));
        assert_eq!(has(&b.game.corp.hand, other), points == 2);
        assert_eq!(installed(&b, other), points == 3);
    }
}

#[test]
fn mindscaping_can_return_an_older_hq_card_and_keep_both_draws() {
    let mut b = fixture();
    let before = b.game.corp.credits;
    let [one, two] = std::array::from_fn(|i| b.game.corp.deck[i].uid);
    let old = b.game.corp.hand[0].uid;
    let op = play(&mut b, "mindscaping");
    boolean(&mut b, true);
    select(&mut b, old);
    finish(&mut b);
    assert_eq!(
        b.game.corp.credits,
        before + 4 - piece(&b, op).id.card().cost.unwrap()
    );
    assert_eq!(b.game.corp.deck[0].uid, old);
    for uid in [one, two] {
        assert!(has(&b.game.corp.hand, uid));
    }
}

#[test]
fn biased_reporting_pays_only_for_unprevented_targets_regardless_of_pool() {
    for (second, legacy) in [(false, false), (true, false), (true, true)] {
        let mut b = fixture();
        if legacy {
            b.game.pool_version = 4;
        }
        let guard = install(&mut b, "sacrificial_construct", "");
        let safe = install(&mut b, "cleaver", "");
        let surrendered = second.then(|| install(&mut b, "consume", ""));
        let runner = b.game.runner.credits;
        let corp = b.game.corp.credits;
        let op = play(&mut b, "biased_reporting");
        named_kind(&mut b, crate::Kind::Program);
        select(&mut b, safe);
        if let Some(uid) = surrendered {
            select(&mut b, uid);
        }
        if b.game.actions().contains(&Action::Answer(false)) {
            decline(&mut b);
        }
        let after_cost = corp - price("biased_reporting");
        assert_eq!(b.game.corp.credits, after_cost);
        assert_eq!(b.game.runner.credits, runner);
        exact(&mut b, Action::Runner(crate::runner::Choice::Pick(safe)));
        let income: Vec<_> = b
            .game
            .activity()
            .events
            .iter()
            .filter_map(|e| {
                if let crate::Occurrence::Credits(tx) = &e.fact
                    && tx.delta > 0
                {
                    assert_eq!(e.origin.cause.source().map(|s| s.uid), Some(op));
                    return Some((tx.side, tx.delta));
                }
                None
            })
            .collect();
        assert_eq!(
            income,
            if second {
                vec![(Runner, 1), (Corp, 2)]
            } else {
                vec![(Corp, 2)]
            }
        );
        finish(&mut b);
        assert!(has(&b.game.runner.discard, guard));
        assert!(installed(&b, safe));
        if let Some(uid) = surrendered {
            assert!(has(&b.game.runner.discard, uid));
        }
        assert_eq!(b.game.corp.credits, after_cost + 2);
        assert_eq!(b.game.runner.credits, runner + i16::from(second));
    }
}
