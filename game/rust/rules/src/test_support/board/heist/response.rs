//! A response is earned by reports in separate raids. The private guard
//! remains the same physical card when the finale diverts it to a central.
use super::*;
use trace7_heist::{
    Outcome::*,
    Payload,
    Response::{self, *},
    setup::Central::{self, Hq, Rd},
};

fn report(mut h: Attempt, seed: &str, sites: &[Central]) -> Attempt {
    let intel = deal(&h, seed).setup.heist_intel.unwrap();
    h.report(&intel, sites);
    h
}

#[test]
fn repeated_breaches_in_one_raid_cannot_trigger_a_response_before_a_distinct_raid() {
    let seed = "watch-a";
    let one = first(3, "swift", 3);
    let scout = |h: Attempt, sites: &[Central]| report(h, seed, sites);
    let seen = next(scout(one.clone(), &[Hq, Hq]), Lost, None);
    assert_eq!(seen.response, Some(First));
    let both = scout(seen.clone(), &[Hq]);
    assert_eq!(both.response, Some(Triggered));
    let no_repeat = next(scout(seen, &[Rd]), Lost, None);
    assert!(!no_repeat.briefing().response);
    let missed = next(scout(one.clone(), &[Rd]), Lost, None);
    let second = scout(missed, &[Hq, Hq]);
    assert_eq!(second.response, Some(Late));
    let saved = scout(second, &[Hq]);
    assert!(!saved.briefing().response);
    let last = next(saved, Lost, None);
    assert_eq!(last.response, Some(Late));
    assert!(scout(last.clone(), &[Hq]).briefing().response);
    for path in [last.clone(), no_repeat] {
        let end = next(scout(path, &[Hq]), Lost, None);
        assert_eq!(end.route.job, Job::Hq);
        assert_eq!(end.response, Some(Triggered));
    }
    assert!(!next(scout(last, &[Rd]), Lost, None).briefing().response);
    let early = next(both, Lost, None);
    assert!(early.briefing().response);
    assert!(early.loadout.loot.is_empty());
    assert!(next(early, Lost, None).briefing().response);
    let mut low = one;
    low.security = 2;
    let missed = next(scout(low, &[Hq]), Lost, None);
    assert_eq!(scout(missed, &[Hq]).response, None);
}

#[test]
fn a_response_repositions_one_guard_without_changing_the_hand_deck_or_ready_ice() {
    for rival in rivals().step_by(3) {
        for attempt in [2, 3] {
            for security in [3, 4] {
                for i in 0..9 {
                    let seed = format!("bait/{i}");
                    let (site, lane) = if attempt == 2 { (Rd, "rd") } else { (Hq, "hq") };
                    let mut first = first(attempt, STARTER, security);
                    first.opponent = rival;
                    let second = next(report(first, &seed, &[site]), Lost, None);
                    let finale = hq(report(second, &seed, &[site]));
                    assert_eq!(finale.response, Some(Response::Triggered));
                    let start = |h: Attempt| {
                        let d = deal(&h, &seed);
                        Game::from_heist(&seed, h, d).unwrap()
                    };
                    let mut original = finale.clone();
                    original.response = Some(First);
                    let (live, old) = (start(finale), start(original));
                    let guards = |g: &Game, lane: &str| {
                        g.servers
                            .iter()
                            .find(|s| s.id == lane)
                            .unwrap()
                            .ice
                            .iter()
                            .map(|p| (p.id, p.rezzed))
                            .collect::<Vec<_>>()
                    };
                    let remote = guards(&old, "remote1");
                    assert_eq!(remote.len(), 1);
                    let mut expected = guards(&old, lane);
                    expected.extend(remote);
                    assert_eq!(guards(&live, lane), expected);
                    assert!(guards(&live, "remote1").is_empty());
                    assert!(!expected.is_empty());
                    let cards = |pile: &[crate::Piece]| {
                        pile.iter().map(|p| (p.id, p.uid)).collect::<Vec<_>>()
                    };
                    assert_eq!(cards(&live.corp.hand), cards(&old.corp.hand));
                    assert_eq!(cards(&live.corp.deck), cards(&old.corp.deck));
                    assert_eq!(
                        live.servers
                            .iter()
                            .flat_map(|s| &s.ice)
                            .filter(|p| p.rezzed)
                            .count(),
                        usize::from(security == 4)
                    );
                }
            }
        }
    }
}

#[test]
fn finale_security_controls_the_budget_independently_of_the_opponent_level() {
    let opening = first(1, STARTER, 1);
    assert_eq!(deal(&opening, "first").setup.corp.credits, 9);
    assert_eq!(opening.route.opponent_level(), 1);
    let mut finale = hq(opening);
    for (security, credits) in [(1, 3), (2, 5), (3, 8), (4, 8)] {
        finale.security = security;
        assert_eq!(finale.route.opponent_level(), 2);
        assert_eq!(deal(&finale, "first").setup.corp.credits, credits);
    }
}

#[test]
fn two_stolen_systems_keep_known_guards_open_lanes_and_all_three_boomerangs() {
    for rival in rivals().step_by(3) {
        for security in [1, 2] {
            let seed = format!(
                "two-powers/{}{security}",
                json!(rival.corp).as_str().unwrap()
            );
            let mut one = first(2, STARTER, security);
            one.opponent = rival;
            assert!(one.scouts.is_empty());
            let one = report(one, &seed, &[Hq, Rd]);
            assert_eq!(
                one.scouts.values().flatten().count(),
                usize::from(security - 1)
            );
            let scouts = one.scouts.clone();
            let second = next(one, Stolen, Some(Job::Warehouse));
            let third = next(second, Stolen, None);
            let finale = next(third, Lost, None);
            assert_eq!(finale.route.control()[1].len(), 2);
            let d = deal(&finale, &seed);
            assert_eq!(finale.scouts, scouts);
            for (site, lane) in [(Hq, "hq"), (Rd, "rd")] {
                let guard = d
                    .setup
                    .servers
                    .iter()
                    .find(|s| s.id == lane)
                    .map_or(&[][..], |s| &s.ice);
                assert_eq!(guard, scouts[&site].as_slice());
                if let Some(print) = scouts[&site] {
                    assert!(d.corp.cards[&print] > 0);
                }
            }
            let boom = id("boomerang").unwrap();
            assert!(!d.setup.runner.hand.contains(&boom));
            let b = board(&seed, finale, d);
            assert_eq!(b.game.runner.hand.len(), 5);
            assert_eq!(
                b.game
                    .runner
                    .hand
                    .iter()
                    .chain(&b.game.runner.deck)
                    .filter(|p| p.id == boom)
                    .count(),
                3
            );
        }
    }
}

#[test]
fn warehouse_hides_its_guard_and_an_audit_payload_does_not_reinforce_the_centrals() {
    let first = first(1, STARTER, 1);
    let d = deal(&first, "gate");
    assert_eq!(d.setup.corp.credits, 9);
    let b = board("gate/warehouse", first, d);
    let v = frame(&b, Runner);
    let gate = &server(&v, "remote1")["ice"][0];
    assert!(gate.get("id").is_none());
    assert_ne!(gate["rezzed"], true);
    let mut audit = at(5, "swift", 1, Job::Evidence, None);
    assert!(audit.route.current().unwrap().audit);
    audit.payload = Some(Payload::Publish);
    let after = next(audit, Stolen, None);
    let finale = hq(next(after, Off, None));
    let d = deal(&finale, "skip");
    assert!(!d.setup.servers.iter().any(|s| matches!(s.id, "hq" | "rd")));
}
