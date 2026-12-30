//! Access restrictions can be beaten immediately or removed before
//! returning for the steal. Cases from tests/ai/accessTrace.test.ts.
use super::*;

const GUARD: &str = "ash_2x3zb9cy";
const TARGET: &str = "remote1";
const PAID: &str = "napd_contract";
const FREE: &str = "private_security_force";

#[derive(Debug, Default)]
struct Attempt {
    bids: Vec<i64>,
    actions: Vec<String>,
    accessed: Vec<String>,
}

fn attempt(p: &mut Pilot, cash: i16, clicks: u8, committed: bool) -> Attempt {
    p.game.runner.clicks = clicks;
    p.game.runner.credits = cash;
    let mut result = Attempt::default();
    for i in 0..clicks {
        if p.game.winner.is_some() || p.game.runner.clicks == 0 {
            break;
        }
        assert_eq!(p.game.phase, Phase::Action);
        if i == 0 && committed {
            p.apply(Action::Run(TARGET.into()));
            result.actions.push(TARGET.into());
        } else {
            let chosen = p.step();
            result
                .actions
                .push(chosen.server.unwrap_or_else(|| chosen.kind.key().into()));
        }
        for _ in 0..100 {
            if p.game.winner.is_some() || p.game.phase == Phase::Action {
                break;
            }
            let v = p.observe();
            if p.game.side == Runner {
                let a = p.step();
                if v.trace.is_some() {
                    result.bids.push(a.amount.unwrap());
                }
                if v.phase == "access" && a.access.is_some() {
                    result
                        .accessed
                        .push(v.accessing.unwrap().id.unwrap().name().into());
                }
            } else if v.trace.is_some() {
                let bid = v.offers.iter().filter_map(|a| a.amount).max().unwrap();
                p.choose(|a| a.amount == Some(bid));
            } else if p.game.actions().contains(&Action::Continue) {
                p.pass();
            } else {
                p.apply(p.game.actions().remove(0));
            }
        }
        assert!(
            p.game.winner.is_some() || p.game.phase == Phase::Action,
            "{result:?}"
        );
    }
    result
}

fn remote(prize: &str, first: bool, ice: bool, alternate: Option<&str>) -> Pilot {
    let mut root = vec![
        json!({"id":prize,"counters":{"advancement":if alternate.is_some(){3}else{2}}}),
        json!({"id":GUARD,"rezzed":true}),
    ];
    if first {
        root.reverse();
    }
    let mut p = access_position(json!({
       "corp":{"identity":"weyland_consortium_building_a_better_world","credits":if ice {6}else{0},
               "scored":["project_vitruvius","project_vitruvius"],"deck":alternate.into_iter().collect::<Vec<_>>()},
       "runner":{"identity":"noise_hacker_extraordinaire","scored":["project_vitruvius","project_vitruvius"]},
       "rig":if ice {vec!["corroder"]} else {vec![]},
       "servers":[{"id":TARGET,"root":root,
           "ice":if ice {vec![json!({"id":"ice_wall","rezzed":true})]}else{vec![]}}]
    }));
    p.opponent = List::from([
        (id("hedge_fund").unwrap(), 8),
        (id(GUARD).unwrap(), 1),
        (id(prize).unwrap(), 1),
    ]);
    if ice {
        p.opponent.insert(id("ice_wall").unwrap(), 1);
    }
    if let Some(other) = alternate {
        p.opponent.insert(id(other).unwrap(), 1);
    }
    p
}

fn discarded(p: &Pilot) -> bool {
    p.game.corp.discard.iter().any(|c| c.id.name() == GUARD)
}

#[test]
fn save_the_bid_when_the_only_affordable_card_is_already_accessible() {
    for (campaign, cash) in [
        (None, 4),
        (Some("adonis_campaign"), 5),
        (Some("eve_campaign"), 6),
    ] {
        let mut root = vec![json!({"id": GUARD, "rezzed": true})];
        if let Some(name) = campaign {
            root.push(json!({"id": name, "rezzed": true, "counters": {"credit": 12}}));
        }
        let mut p = access_position(json!({
            "corp": {"credits": 0},
            "runner": {"identity": "noise_hacker_extraordinaire"},
            "rig": ["aumakua", "the_turning_wheel"],
            "servers": [{"id": TARGET, "root": root}]
        }));
        p.opponent.clear();
        if let Some(name) = campaign {
            p.opponent = List::from([
                (id(GUARD).unwrap(), 1),
                (id(name).unwrap(), 1),
                (id(FREE).unwrap(), 3),
            ]);
        }
        let a = attempt(&mut p, cash, 1, true);
        assert_eq!(a.bids, [0], "{campaign:?} {a:?}");
        assert_eq!(a.accessed, [GUARD], "{campaign:?} {a:?}");
        assert!(!discarded(&p), "{campaign:?} {a:?}");
    }
}

#[test]
fn a_revealed_empty_room_does_not_become_a_prize_when_deck_lists_are_visible() {
    for listed in [false, true] {
        let mut p = access_position(json!({
            "corp": {"credits": 0},
            "runner": {"identity": "noise_hacker_extraordinaire"},
            "servers": [{"id": TARGET, "root": [{"id": GUARD, "rezzed": true}]},
                {"id":"remote2", "root":[{"id":"encryption_protocol","rezzed":true}]}]
        }));
        p.opponent.clear();
        if listed {
            p.opponent = List::from([
                (id(GUARD).unwrap(), 1),
                (id("hedge_fund").unwrap(), 20),
                (id("encryption_protocol").unwrap(), 1),
                (id(FREE).unwrap(), 3),
            ]);
        }
        p.game.runner.credits = 4;
        p.game.runner.clicks = 1;
        assert_ne!(p.pick().server.as_deref(), Some(TARGET), "listed {listed}");
        // Also test the access policy if the run has already started.
        let a = attempt(&mut p, 4, 1, true);
        assert_eq!(a.bids, [0], "{a:?}");
        assert!(!discarded(&p), "{a:?}");
        assert_eq!(p.game.runner.credits, 4);
    }
}

#[test]
fn the_trace_and_the_trash_for_points_must_fit_the_same_bank() {
    for (cash, bid) in [(8, 0), (9, 4)] {
        let mut p = access_position(json!({
            "corp": {"credits": 0},
            "runner": {"identity": "noise_hacker_extraordinaire"},
            "servers": [{"id": TARGET, "root": [
                {"id": "director_haas", "rezzed": true},
                {"id": GUARD, "rezzed": true}
            ]}]
        }));
        p.opponent = List::from([(id(GUARD).unwrap(), 1), (id("director_haas").unwrap(), 1)]);
        p.game.runner.points = p.game.goal - 2;
        let a = attempt(&mut p, cash, 1, bid == 0);
        assert_eq!(a.bids, [bid], "{cash} {a:?}");
        assert_eq!(p.game.winner == Some(Runner), bid == 4, "{cash} {a:?}");
    }
}

#[test]
fn beat_a_lone_upgrade_when_a_successful_trace_would_flatline_the_runner() {
    let mut p = access_position(json!({
        "corp": {"credits": 0},
        "runner": {"identity": "noise_hacker_extraordinaire", "hand": []},
        "rig": ["spinal_modem"],
        "servers": [{"id": TARGET, "root": [{"id": GUARD, "rezzed": true}]}]
    }));
    let a = attempt(&mut p, 4, 1, true);
    assert_eq!(a.bids, [4], "{a:?}");
    assert!(p.game.winner.is_none());
}

#[test]
fn skip_the_last_click_when_crossing_ice_strands_both_answers() {
    let mut p = remote("project_atlas", true, true, None);
    p.game.corp.scored.clear();
    p.game.corp.points = 0;
    let a = attempt(&mut p, 3, 1, false);
    assert_ne!(a.actions[0], TARGET);
}

#[test]
fn do_not_repeat_a_defended_run_that_cannot_clear_the_restriction() {
    let list = List::from(
        [
            ("priority_requisition", 2),
            (PAID, 3),
            ("project_vitruvius", 2),
            (FREE, 2),
            (GUARD, 2),
            ("red_herrings", 2),
            ("encryption_protocol", 2),
            ("architect", 3),
            ("wraparound", 3),
            ("bastion", 3),
            ("hedge_fund", 3),
            ("adonis_campaign", 3),
            ("eve_campaign", 3),
            ("wall_of_static", 3),
            ("eli_1_0", 3),
            ("viktor_1_0", 3),
            ("restructure", 3),
        ]
        .map(|(name, n)| (id(name).unwrap(), n)),
    );
    for prize in ["priority_requisition", PAID] {
        let mut setup = json!({
          "corp":{"identity":"haas_bioroid_engineering_the_future","credits":29,
                 "scored":["project_vitruvius",FREE],"discard":[GUARD]},
          "runner":{"identity":"hayley_kaplan_universal_scholar","scored":["project_vitruvius",FREE]},
          "rig":["professional_contacts","inti",{"id":"cerberus_lady_h1","counters":{"power":2}}],
          "servers":[{"id":TARGET,"root":[{"id":"red_herrings","rezzed":true},{"id":"red_herrings","rezzed":true},
                         {"id":GUARD,"rezzed":true},{"id":prize,"counters":{"advancement":3}}],
                        "ice":[{"id":"architect","rezzed":true},{"id":"wraparound","rezzed":true},{"id":"bastion","rezzed":true}]},
                     {"id":"remote2","root":[{"id":"encryption_protocol","rezzed":true}]},
                     {"id":"remote3","root":[{"id":"encryption_protocol","rezzed":true}]},
                     {"id":"hq","ice":["bastion"]},{"id":"rd","ice":[{"id":"architect","rezzed":true}]}]
        });
        let fixture = access_position(setup.clone());
        let played = fixture
            .game
            .servers
            .iter()
            .flat_map(|s| s.ice.iter().chain(&s.root))
            .chain(&fixture.game.corp.scored)
            .chain(&fixture.game.runner.scored)
            .chain(&fixture.game.corp.discard);
        let mut left = list.clone();
        for piece in played {
            *left.get_mut(&piece.id).unwrap() -= 1;
        }
        let cards = left
            .into_iter()
            .flat_map(|(id, n)| std::iter::repeat_n(id.name(), usize::from(n)))
            .collect::<Vec<_>>();
        setup["corp"]["deck"] = json!(cards);
        let mut p = access_position(setup);
        // Keep just the remaining registered cards, excluding the padding
        // that small test positions use to avoid a mandatory-draw loss.
        p.game.corp.deck.truncate(cards.len());
        p.game.turn = 14;
        p.game.goal = 7;
        p.opponent = list.clone();
        let a = attempt(&mut p, 2, 4, false);
        assert_eq!(p.game.runner.clicks, 0);
        assert!(a.actions.iter().all(|s| s != TARGET), "{a:?}");
        assert!(p.game.runner.credits > 2, "{a:?}");
    }
}

#[test]
fn save_before_crossing_when_the_access_restriction_costs_another_trip() {
    let mut p = remote("project_atlas", true, true, None);
    let a = attempt(&mut p, 3, 4, false);
    assert_eq!(a.actions[0], "credit", "{a:?}");
    assert_eq!(
        a.actions.iter().filter(|s| *s == TARGET).count(),
        2,
        "{a:?}"
    );
    assert!(discarded(&p));
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn accept_a_restriction_instead_of_stranding_a_paid_steal() {
    let mut p = remote(PAID, false, false, None);
    let a = attempt(&mut p, 7, 2, true);
    assert_eq!(a.bids, [0], "{a:?}");
    assert_eq!(a.actions, [TARGET, TARGET], "{a:?}");
    assert!(discarded(&p));
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn pay_for_the_return_that_can_steal_either_hidden_winning_agenda() {
    for won in [true, false] {
        for (prize, other) in [(PAID, FREE), (FREE, PAID)] {
            let mut p = remote(prize, false, false, Some(other));
            if !won {
                p.game.runner.points = 0;
                p.game.runner.scored.clear();
            }
            let a = attempt(&mut p, 7, 2, true);
            assert_eq!(a.bids, [0], "{a:?} {prize} {won}");
            assert_eq!(a.actions, [TARGET, TARGET], "{a:?}");
            assert!(p.game.runner.scored.iter().any(|c| c.id.name() == prize));
            if won {
                assert_eq!(p.game.winner, Some(Runner));
            }
        }
    }
}

#[test]
fn the_final_click_beats_the_trace_and_steals_before_the_upgrade_in_either_order() {
    for first in [true, false] {
        let mut p = remote(PAID, first, false, None);
        let a = attempt(&mut p, 8, 1, false);
        assert_eq!(a.bids, [4], "{a:?}");
        assert_eq!(p.game.winner, Some(Runner));
        assert!(
            p.game
                .server(TARGET)
                .unwrap()
                .root
                .iter()
                .any(|c| c.id.name() == GUARD)
        );
    }
}

#[test]
fn an_unbeatable_trace_without_removal_denies_even_an_unadvanced_prize() {
    let mut p = remote(FREE, false, false, None);
    p.game.runner.credits = 1;
    p.game.server_mut(TARGET).unwrap().root[0].advancement = 0;
    let v = p.observe();
    let s = Seat::new(&v, &p.memory, p.context());
    let run = v
        .offers
        .iter()
        .find(|a| a.server.as_deref() == Some(TARGET))
        .unwrap();
    assert!(s.offered_route(run, TARGET) <= 0);
}
