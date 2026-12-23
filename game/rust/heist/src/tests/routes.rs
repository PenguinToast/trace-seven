use super::*;
use Job::*;
use Outcome::*;
use std::collections::BTreeSet;

fn locked_kit(attempt: u64, seed: Option<u32>, locked: &str) -> Vec<Site> {
    let owned: Vec<_> = SIGNATURES.into_iter().filter(|s| *s != locked).collect();
    let signature = owned[attempt as usize % owned.len()];
    let other = owned[(attempt as usize + 1) % owned.len()];
    let sites = layout(attempt, seed, signature, None).sites;
    let alternative = layout(attempt, seed, other, None);
    assert_eq!(
        sites.len(),
        if District::for_attempt(attempt, seed) == District::River {
            6
        } else {
            7
        }
    );
    for (i, site) in sites.iter().enumerate() {
        assert_ne!(site.loot, print(signature));
        assert!(
            sites[..i]
                .iter()
                .all(|p| p.job != site.job && p.system != site.system && p.loot != site.loot)
        );
        let other = &alternative.sites[i];
        assert_eq!(
            (site.job, site.system, site.grid),
            (other.job, other.system, other.grid)
        );
    }
    sites
}

#[test]
fn a_different_signature_never_rerolls_systems_or_locks_out_an_unowned_kit() {
    for locked in SIGNATURES {
        for group in 0..12 {
            let positions = (2 + 3 * group..5 + 3 * group)
                .flat_map(|n| locked_kit(n, None, locked))
                .collect::<Vec<_>>();
            assert!(positions.iter().any(|s| s.loot == print(locked)));
        }
    }
}

#[test]
fn the_tutorial_leads_into_damage_and_the_alternate_win_for_every_city() {
    let intro = layout(1, None, STARTER, None);
    assert_eq!(
        intro
            .sites
            .iter()
            .map(|s| s.loot.name())
            .collect::<Vec<_>>(),
        [
            "swift",
            "conduit",
            "pichacao",
            "chisel",
            "wake_implant_v2a_jrj"
        ]
    );
    let damage = "tsakhia_bankhar_gantulga";
    for seed in 0..32 {
        assert_eq!(layout(1, Some(seed), STARTER, None).sites, intro.sites);
        for signature in SIGNATURES {
            let two = layout(2, Some(seed), signature, None);
            assert!(
                two.sites
                    .iter()
                    .all(|s| s.loot.name() != "jeitinho" && s.loot.name() != signature)
            );
            if signature != damage && signature != "jeitinho" {
                assert!(two.sites.iter().any(|s| s.loot.name() == damage));
            }
            if signature != "jeitinho" {
                assert!(
                    layout(3, Some(seed), signature, None)
                        .sites
                        .iter()
                        .any(|s| s.loot.name() == "jeitinho")
                );
            }
            for i in (2..=14).step_by(3) {
                let offers = (i..i + 3)
                    .flat_map(|n| locked_kit(n, Some(seed), signature))
                    .collect::<Vec<_>>();
                assert!(offers.iter().any(|s| s.loot == print(signature)));
            }
        }
    }
}

#[test]
fn each_shuffled_district_is_reachable_on_both_nights_after_reopening_the_board() {
    let mut tours = BTreeSet::new();
    for seed in 1..=24 {
        let mut last = District::for_attempt(5, Some(seed));
        for start in (6..38).step_by(8) {
            let maps: [District; 8] =
                std::array::from_fn(|i| District::for_attempt(start + i as u64, Some(seed)));
            if start == 6 {
                tours.insert(maps.map(|map| map as u8));
            }
            for indices in [[0, 1, 2, 3], [4, 5, 6, 7], [0, 2, 4, 6], [1, 3, 5, 7]] {
                let mut distinct = indices.map(|i| maps[i] as u8);
                distinct.sort();
                assert_eq!(distinct, [0, 1, 2, 3]);
            }
            for (i, map) in maps.into_iter().enumerate() {
                let n = start + i as u64;
                assert_ne!(last, map);
                last = map;
                let sites = layout(n, Some(seed), STARTER, None).sites;
                assert_eq!(sites.iter().any(|s| s.audit), n % 2 == 1);
                for site in &sites {
                    let mut route = plan(n, Some(seed), STARTER, None, site.job);
                    assert_eq!(route.sites, sites);
                    assert_eq!(route.district(), map);
                    while route.job != site.job && route.stage < 3 {
                        let mut restored: Route =
                            serde_json::from_slice(&serde_json::to_vec(&route).unwrap()).unwrap();
                        assert_eq!(restored.district(), map);
                        assert_eq!(restored.next(), route.next());
                        let choices = restored.next();
                        let next = choices
                            .iter()
                            .find(|s| s.job == site.job)
                            .map_or(choices[0].job, |s| s.job);
                        restored.advance(Some(next), None, Lost).unwrap();
                        route = restored;
                    }
                    assert_eq!(route.job, site.job);
                }
            }
        }
    }
    assert!(tours.len() > 4);
}

#[test]
fn invitations_keep_the_route_and_do_not_use_the_crossing() {
    use Contact::*;
    for contact in [Courier, Technician, Dockworker, Fence, Journalist] {
        for n in 2..32 {
            let plain = layout(n, None, "swift", None);
            let job = contact.job();
            let a = at(n, "swift", 2, job, Some(contact));
            let route = &a.route;
            assert_eq!(route.sites.len(), plain.sites.len());
            for (s, p) in route.sites.iter().zip(plain.sites) {
                assert_eq!(
                    (s.job, s.system, s.loot, s.grid),
                    (p.job, p.system, p.loot, p.grid)
                );
                if route.district() == District::River && s.result.is_some() {
                    assert_eq!(bank(route, s.job), bank(route, job));
                }
            }
            assert_eq!(route.current().unwrap().contract, Some(contact));
            assert_eq!(route.current().unwrap().audit, contact == Journalist);
            assert_eq!(
                route.sites.iter().filter(|s| s.contract.is_some()).count(),
                1
            );
        }
    }
    assert_eq!(
        layout(1, None, "swift", Some(Fence)).sites,
        layout(1, None, "swift", None).sites
    );
}

#[test]
fn the_tutorial_opens_both_exits_from_either_bank() {
    let a = first(1, STARTER, 1);
    assert_eq!(
        a.route.choices().iter().map(|s| s.job).collect::<Vec<_>>(),
        [Warehouse]
    );
    assert_eq!(
        a.route.next().iter().map(|s| s.job).collect::<Vec<_>>(),
        [Lab, Evidence]
    );
    for s in a.route.next() {
        let second = next(a.clone(), Off, Some(s.job));
        assert_eq!(second.route.job, s.job);
        let exits = second.route.next();
        assert_eq!(exits.len(), 2);
        assert!(exits.iter().any(|p| p.job == Relay));
        assert!(exits.iter().any(|p| p.job == Exchange));
    }
}

#[test]
fn every_prep_can_land_in_each_bank_of_each_row() {
    let mut seen = [[false; 6]; 6];
    for i in 7..67 {
        let route = layout(i, None, STARTER, None);
        for (slot, job) in route
            .sites
            .iter()
            .filter_map(|s| PREP.iter().position(|p| *p == s.job))
            .enumerate()
        {
            seen[slot][job] = true;
        }
    }
    assert_eq!(seen, [[true; 6]; 6]);
}

#[test]
fn an_early_crossing_locks_the_final_bank_after_a_loss() {
    let sites = layout(2, None, STARTER, None).sites;
    for bank in 0..2 {
        let first = start(plan(2, None, STARTER, None, sites[bank].job), STARTER, 1);
        assert_eq!(first.route.job, sites[bank].job);
        assert_eq!(first.route.choices(), [&sites[0], &sites[1]]);
        assert_eq!(first.route.next(), [&sites[2 + bank], &sites[3 - bank]]);
        for side in 0..2 {
            let second = next(first.clone(), Off, Some(sites[2 + side].job));
            let mut ends = vec![&sites[4 + side]];
            if side == bank {
                ends.push(&sites[5 - side]);
            }
            assert_eq!(second.route.next(), ends);
            for end in &ends {
                let third = next(second.clone(), Lost, Some(end.job));
                assert_eq!(third.route.choices(), ends);
                assert_eq!(third.route.choices().len() == 1, side != bank);
                assert_eq!(third.route.job, end.job);
                let done = next(third, Off, None);
                let kept = sites[4..].iter().find(|s| s.job != end.job).unwrap();
                assert_eq!(
                    done.route.control()[0],
                    [sites[2 + side].system, kept.system]
                );
                assert_eq!(done.loadout.loot, [sites[bank].loot, end.loot]);
                assert_eq!(
                    done.briefing().deal("river").unwrap().setup.runner.credits,
                    13
                );
            }
        }
    }
}

#[test]
fn every_landmark_path_cuts_one_feed_and_only_local_lifts_pay_freight() {
    for n in [3, 4, 5, 7, 8, 10] {
        let start = first(n, STARTER, 1);
        let map = start.route.district();
        let (landmark, expected): (Job, &[&str]) = match map {
            District::Underway => (Switchyard, &["LLL", "LLR", "CLL", "CRR", "RRL", "RRR"][..]),
            District::Beanstalk => (Skyhook, &["LLL", "LCL", "LCR", "RCL", "RCR", "RRR"]),
            District::Floodplain => (
                Sluice,
                &["LLL", "LLC", "LRR", "LRC", "RLL", "RLC", "RRR", "RRC"],
            ),
            District::River => panic!("expected a landmark on attempt {n}"),
        };
        assert_eq!(
            start
                .route
                .sites
                .iter()
                .map(|s| s.job)
                .filter(|j| !PREP.contains(j))
                .collect::<Vec<_>>(),
            [landmark]
        );
        let mut paths = Vec::new();
        for a in start.route.choices() {
            let first = super::start(plan(n, None, STARTER, None, a.job), STARTER, 1);
            for b in first.route.next() {
                let second = next(first.clone(), Lost, Some(b.job));
                assert_eq!(second.route.choices(), first.route.next());
                let feeds = second
                    .route
                    .headquarters_sites()
                    .filter(|s| s.grid.is_some())
                    .collect::<Vec<_>>();
                assert_eq!(feeds.len(), 2);
                for c in second.route.next() {
                    paths.push(
                        [a, b, c]
                            .map(|site| bank(&start.route, site.job))
                            .into_iter()
                            .collect::<String>(),
                    );
                    let third = next(second.clone(), Lost, Some(c.job));
                    assert_eq!(third.route.choices(), second.route.next());
                    assert_eq!(third.route.job, c.job);
                    let before = third.route.grid_shift();
                    let finale = next(third, Lost, None);
                    let kept = feeds.iter().find(|s| s.job != c.job).unwrap();
                    let shift = Some((c.grid.unwrap(), kept.grid.unwrap()));
                    assert_eq!(before, shift);
                    assert_eq!(finale.route.grid_shift(), shift);
                    let mut active = finale.route.control()[0].clone();
                    active.sort();
                    let mut systems = [a.system, b.system, c.system, kept.system];
                    systems.sort();
                    assert_eq!(active, systems);
                    let freight = map == District::Beanstalk && b.job != Skyhook;
                    assert_eq!(
                        finale
                            .briefing()
                            .deal("district")
                            .unwrap()
                            .setup
                            .runner
                            .credits,
                        if freight { 10 } else { 7 }
                    );
                }
            }
        }
        paths.sort();
        let mut expected = expected.to_vec();
        expected.sort();
        assert_eq!(paths, expected);
    }
}

#[test]
fn river_cash_and_loot_distinguish_offline_stolen_and_lost_systems() {
    for a in [Lost, Off, Stolen] {
        for b in [Lost, Off, Stolen] {
            for c in [Lost, Off, Stolen] {
                let mut h = first(2, "swift", 3);
                for result in [a, b, c] {
                    h = next(h, result, None);
                }
                let deal = h.briefing().deal("cash-or-power").unwrap();
                assert_eq!(h.route.job, Hq);
                let offline = [a, b, c].iter().filter(|&&x| x == Off).count();
                assert_eq!(deal.setup.runner.credits, 7 + 3 * offline as i16);
                assert_eq!(h.loadout.loot.len(), offline + usize::from(h.caches));
                assert_eq!(
                    deal.setup.runner.hand,
                    [h.loadout.signature, h.loadout.preset(Hq).unwrap()[0]]
                );
                for card in h.loadout.loot {
                    assert!(deal.runner.cards[&card] >= 2);
                }
            }
        }
    }
}
