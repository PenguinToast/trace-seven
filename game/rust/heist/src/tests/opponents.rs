//! A seed chooses one Corp for the entire job. The first sweep checks the
//! choice itself. Later sweeps use only reports from the locations visited.
use super::*;
use opponent::{Plan, Plan::*};
use serde_json::json;
use setup::{
    Central::{Hq, Rd},
    Deal, Server,
};
use std::collections::{BTreeMap, BTreeSet};
use trace7_catalog::{Kind, Side};

const TEAMS: [(Faction, [Division; 3]); 4] = {
    use Division::*;
    [
        (Faction::Jinteki, [Jinteki, Au, Untaian]),
        (Faction::Nbn, [Nbn, Epiphany, Synapse]),
        (Faction::Weyland, [Weyland, Bangun, Zwicky]),
        (Faction::Hb, [Hb, Leo, Thule]),
    ]
};

fn rivals() -> impl Iterator<Item = Opponent> {
    TEAMS
        .into_iter()
        .flat_map(|(corp, lineup)| lineup.map(|division| Opponent { corp, division }))
}

fn boss(corp: Faction) -> PrintId {
    print(match corp {
        Faction::Jinteki => "melies_u_only_the_brightest",
        Faction::Weyland => "earth_station_sea_headquarters",
        Faction::Nbn => "nebula_talent_management_making_stars",
        Faction::Hb => "mirrormorph_endless_iteration",
    })
}

fn expected(d: Division) -> (PrintId, &'static [Plan]) {
    use Division::*;
    let (name, plans): (_, &'static [Plan]) = match d {
        Jinteki => ("jinteki_restoring_humanity", &[Assets, Damage, Rush]),
        Au => ("au_co_the_gold_standard_in_clones", &[Damage, Recall]),
        Untaian => ("pt_untaian_lifes_building_blocks", &[Rush, Recall]),
        Nbn => ("nbn_reality_plus", &[Blackout, Paywall]),
        Epiphany => (
            "epiphany_analytica_nations_undivided",
            &[Paywall, Broadcast],
        ),
        Synapse => ("synapse_global_faster_than_thought", &[Blackout, Broadcast]),
        Weyland => ("weyland_consortium_built_to_last", &[Demolition, Fortress]),
        Bangun => ("bangun_when_disaster_strikes", &[Fortress, Seizure]),
        Zwicky => ("the_zwicky_group_invisible_hands", &[Demolition, Seizure]),
        Hb => ("haas_bioroid_precision_design", &[Skunkworks, Overwrite]),
        Leo => ("leo_construction_labor_solutions", &[Skunkworks, Assembly]),
        Thule => ("thule_subsea_safety_below", &[Overwrite, Assembly]),
    };
    (print(name), plans)
}

fn deal(a: &Attempt, seed: &str) -> Deal {
    a.briefing().deal(seed).unwrap()
}
fn server<'a>(d: &'a Deal, name: &str) -> &'a Server {
    d.setup.servers.iter().find(|s| s.id == name).unwrap()
}
fn guard(d: &Deal, name: &str) -> Option<PrintId> {
    d.setup
        .servers
        .iter()
        .find(|s| s.id == name)
        .and_then(|s| s.ice.first().copied())
}
fn installed_from_deck(d: &Deal) {
    let mut remaining = d.corp.cards.clone();
    for s in &d.setup.servers {
        for p in s.ice.iter().chain(s.root.iter().flatten()) {
            let count = remaining.get_mut(p).expect("not in Corp deck");
            assert!(*count > 0, "too many copies of {p}");
            *count -= 1;
        }
    }
}
fn class(id: PrintId, ice: Ice) -> bool {
    id.card().has_subtype(match ice {
        Ice::Barrier => "barrier",
        Ice::CodeGate => "code gate",
        Ice::Sentry => "sentry",
    })
}

#[test]
fn fresh_deals_can_draw_every_faction_except_the_previous_one() {
    for last in std::iter::once(None).chain(TEAMS.map(|(f, _)| Some(f))) {
        let choices: Vec<_> = (0..64)
            .map(|i| Opponent::choose(&format!("heist-draw/{i}"), last, &[]).corp)
            .collect();
        for (f, _) in TEAMS {
            assert_eq!(choices.contains(&f), Some(f) != last)
        }
    }
}

#[test]
fn all_divisions_debut_before_the_first_repeat() {
    let mut identities = BTreeSet::new();
    for (corp, lineup) in TEAMS {
        let last = TEAMS.into_iter().map(|(f, _)| f).find(|&f| f != corp);
        let mut seen = Vec::new();
        for i in 0..120 {
            let seed = format!("career/{i}");
            let draw = |prior: &[Division]| Opponent::choose(&seed, last, prior);
            let a = draw(&[]);
            assert_ne!(Some(a.corp), last);
            if a.corp != corp {
                continue;
            }
            assert_eq!(a.division, lineup[0]);
            let b = draw(&[a.division]);
            let c = draw(&[a.division, b.division]);
            let group = [a.division, b.division, c.division];
            assert!(lineup.iter().all(|d| group.contains(d)));
            let d = draw(&group);
            assert_eq!(d.corp, corp);
            assert!(group.contains(&d.division));
            seen.push(d.division);
            let mut h = first(1, STARTER, 1);
            h.opponent = d;
            identities.insert(deal(&h, &seed).corp.identity);
        }
        assert!(lineup.iter().all(|d| seen.contains(d)));
    }
    assert_eq!(identities.len(), 12)
}

#[test]
fn fourth_security_changes_the_commander_only_at_headquarters() {
    for rival in rivals() {
        let mut a = first(4, STARTER, 4);
        a.opponent = rival;
        let seed = format!("rematch/{}", json!(rival.corp).as_str().unwrap());
        let opening = deal(&a, &seed);
        let intel = opening.setup.heist_intel.as_ref().unwrap();
        a.report(intel, &[Hq, Rd]);
        let finale = hq(a.clone());
        assert_eq!(a.route.opponent_level(), 1);
        assert_eq!(finale.route.opponent_level(), 2);
        let fourth = deal(&finale, &seed);
        a.security = 3;
        let lower = deal(&a, &seed);
        assert_eq!(
            json!(lower.setup.heist_intel.as_ref().unwrap().profile),
            json!(intel.profile)
        );
        assert_eq!(
            lower.setup.heist_intel.as_ref().unwrap().guards,
            intel.guards
        );
        let third = deal(&hq(a), &seed);
        assert_eq!(opening.corp.identity, third.corp.identity);
        assert_ne!(third.corp.identity, fourth.corp.identity);
        assert_eq!(fourth.corp.identity, boss(rival.corp));
        assert_eq!(third.corp.cards, fourth.corp.cards);
        assert_eq!(json!(third.setup.servers), json!(fourth.setup.servers));
        assert_eq!(third.setup.corp.ready_ice, None);
        assert_eq!(
            fourth.setup.corp.ready_ice,
            Some(if rival.corp == Faction::Weyland {
                "rd"
            } else {
                "remote1"
            })
        );
    }
}

#[test]
fn reinforced_fortresses_scout_both_centrals_without_spoiling_the_remote() {
    let mut hb = first(2, "swift", 3);
    hb.opponent = Opponent {
        corp: Faction::Hb,
        division: Division::Hb,
    };
    let mut wey = hb.clone();
    wey.opponent = Opponent {
        corp: Faction::Weyland,
        division: Division::Weyland,
    };
    for seed in ["keep/0", "keep/1", "keep/4", "core/2", "core/3", "core/4"] {
        let keep = seed.starts_with("keep");
        let h = if keep { &wey } else { &hb };
        for security in [3, 4] {
            let mut a = h.clone();
            a.security = security;
            let intel = deal(&a, seed).setup.heist_intel.unwrap();
            a.report(&intel, &[Hq, Rd]);
            assert_eq!(
                a.dossier.plan,
                Some(if keep { Fortress } else { Overwrite })
            );
            let wall = a.scouts[&Hq].unwrap();
            assert_eq!(a.scouts[&Rd], Some(wall));
            let ice = a.dossier.ice.unwrap();
            assert!(!class(wall, ice));
            let finale = deal(&hq(a), seed);
            for central in ["hq", "rd"] {
                assert_eq!(server(&finale, central).ice, [wall])
            }
            assert!(class(server(&finale, "remote1").ice[0], ice));
        }
    }
    let wipe = deal(&hb, "core/2").corp.cards;
    assert_eq!(wipe[&print("nightmare_archive")], 3);
    assert!(!wipe.contains_key(&print("nico_campaign")));
    assert_eq!(deal(&hq(hb.clone()), "core/2").corp.cards, wipe);
    hb.security = 2;
    assert_eq!(deal(&hb, "core/2").corp.cards, wipe);
    wey.security = 2;
    let lower = deal(&wey, "keep/0").setup.heist_intel.unwrap().guards;
    assert_eq!([lower.hq, lower.rd].into_iter().flatten().count(), 1);
}

#[test]
fn scouting_the_two_centrals_preserves_one_private_deck_across_all_three_jobs() {
    let mut combinations = 0;
    let mut roots = BTreeSet::new();
    for rival in rivals() {
        let (identity, plans) = expected(rival.division);
        let mut seeds = BTreeMap::new();
        for i in 0..70 {
            let seed = format!("briefing/{i}");
            let p = rival.profile(&seed);
            seeds.insert((p.plan, p.ice), seed);
        }
        for ((plan, ice), seed) in seeds {
            for security in 1..=4 {
                let mut a = first(1, STARTER, security);
                a.opponent = rival;
                let prep = deal(&a, &seed);
                let intel = prep.setup.heist_intel.as_ref().unwrap();
                let mut only_rd = a.clone();
                only_rd.report(intel, &[Rd]);
                assert_eq!(only_rd.scouts, BTreeMap::from([(Rd, intel.guards.rd)]));
                assert_eq!(json!(only_rd.dossier), json!({"ice":ice}));
                if security > 1 {
                    a.security = 1;
                    assert_eq!(json!(deal(&a, &seed).corp), json!(prep.corp));
                    a.security = security;
                }
                a.report(intel, &[Hq]);
                assert_eq!(a.scouts, BTreeMap::from([(Hq, intel.guards.hq)]));
                assert_eq!(json!(a.dossier), json!({"plan":plan}));
                let mut lab = next(a, Outcome::Lost, None);
                let second = deal(&lab, &seed);
                assert_eq!(json!(second.corp), json!(prep.corp));
                lab.report(second.setup.heist_intel.as_ref().unwrap(), &[Rd]);
                let third = next(lab, Outcome::Lost, None);
                assert_eq!(json!(deal(&third, &seed).corp), json!(prep.corp));
                let end = hq(third);
                assert_eq!(json!(end.dossier), json!({"plan":plan,"ice":ice}));
                let finale = deal(&end, &seed);
                let corp = &finale.corp;
                assert_eq!(corp.cards, prep.corp.cards);
                assert!(plans.contains(&plan));
                assert_eq!(prep.corp.identity, identity);
                assert_eq!(identity.card().faction, boss(rival.corp).card().faction);
                assert_eq!(
                    corp.identity,
                    if security == 4 {
                        boss(rival.corp)
                    } else {
                        identity
                    }
                );
                for lane in [Hq, Rd] {
                    assert_eq!(guard(&finale, lane.name()), end.scouts[&lane])
                }
                let archives = guard(&finale, "archives");
                assert_eq!(
                    archives.is_some(),
                    security >= 3 && matches!(plan, Damage | Rush)
                );
                assert_eq!(archives, intel.guards.archives);
                if let Some(archive) = archives {
                    assert_eq!(end.scouts[&Hq], None);
                    assert!(!class(archive, ice));
                }
                installed_from_deck(&prep);
                installed_from_deck(&finale);
                let mut size = 0;
                let mut points = 0;
                let mut assets = 0;
                let mut defenses = 0;
                let mut specialists = 0;
                for (&id, &count) in &corp.cards {
                    let c = id.card();
                    assert_eq!(c.side, Side::Corp);
                    assert!(count <= c.copies);
                    size += count;
                    points += i16::from(count) * c.points.unwrap_or(0);
                    match c.kind {
                        Kind::Agenda => assert!(
                            c.faction == "neutral_corp"
                                || c.faction == corp.identity.card().faction
                        ),
                        Kind::Asset => assets += count,
                        Kind::Ice => {
                            defenses += count;
                            if class(id, ice) {
                                specialists += count
                            }
                        }
                        _ => {}
                    }
                }
                assert_eq!((size, points, defenses, specialists), (44, 18, 15, 11));
                match plan {
                    Assets => assert_eq!(assets, 18),
                    Rush => assert_eq!(assets, 0),
                    Damage => assert_eq!(
                        corp.cards[&print("fujii_asset_retrieval")] + corp.cards[&print("sting")],
                        6
                    ),
                    _ => {}
                }
                let remote = server(&finale, "remote1");
                let first = remote.ice[0];
                assert!(class(first, ice));
                if rival.corp != Faction::Jinteki {
                    assert_eq!(first.card().faction, corp.identity.card().faction)
                }
                roots.insert(remote.root.as_ref().unwrap()[0]);
                combinations += 1;
            }
        }
    }
    assert_eq!((combinations, roots.len()), (300, 13));
}

#[test]
fn public_agendas_draw_one_outer_guard_without_spending_a_fourth_copy() {
    for rival in rivals() {
        for job in [
            Job::Warehouse,
            Job::Lab,
            Job::Relay,
            Job::Exchange,
            Job::Vault,
        ] {
            let mut h = at(2, "swift", 1, job, None);
            h.opponent = rival;
            let end = hq(h.clone());
            let mut guards = BTreeSet::new();
            for n in 0..24 {
                let seed = format!("public-guard/{n}");
                let d = deal(&h, &seed);
                assert_eq!(d.corp.cards, deal(&end, &seed).corp.cards);
                let remote = server(&d, "remote1");
                let outer = *remote.ice.last().unwrap();
                assert!(d.corp.cards[&outer] > 0);
                guards.insert(outer);
                if job == Job::Vault {
                    assert!(class(remote.ice[0], rival.profile(&seed).ice));
                    installed_from_deck(&d);
                }
            }
            assert_eq!(guards.len(), 3)
        }
    }
    let contract = at(3, "swift", 1, Job::Warehouse, Some(Contact::Courier));
    let d = deal(&contract, "courier");
    assert_eq!(d.setup.corp.ready_ice, None);
    assert_eq!(d.setup.corp.credits, 9);
}

#[test]
fn warehouse_bonus_guard_is_an_extra_code_gate_only_in_later_contracts() {
    for (corp, division) in [
        (Faction::Nbn, Division::Nbn),
        (Faction::Weyland, Division::Weyland),
    ] {
        // This is the secondary (non-prize) placement, before a public
        // agenda replaces the defending ice with its secret random guard.
        let remote = |mut h: Attempt, job| {
            h.route.job = job;
            Opponent { corp, division }
                .deal(&h.route, "warehouse guards")
                .remote
                .ice
        };
        let later = first(2, "swift", 1);
        let extra = remote(later.clone(), Job::Warehouse);
        assert!(class(extra[0], Ice::CodeGate));
        assert_eq!(&extra[1..], remote(first(1, "swift", 1), Job::Warehouse));
        assert_eq!(
            &extra[1..],
            remote(next(later, Outcome::Lost, None), Job::Lab)
        );
    }
}

#[test]
fn relay_and_evidence_reserve_only_the_signature_and_pin() {
    for rival in rivals() {
        for i in 0..50 {
            let seed = format!("sites/{i}");
            let mut h = at(2, "swift", 2, Job::Relay, None);
            h.loadout.runner = Runner::ALL[i % Runner::ALL.len()];
            h.opponent = rival;
            let relay = deal(&h, &seed);
            let ev = next(h.clone(), Outcome::Lost, Some(Job::Evidence));
            let evidence = deal(&ev, &seed);
            let pin = h.loadout.preset(Job::Relay).unwrap()[0];
            for d in [&relay, &evidence] {
                assert!(d.setup.rig.is_empty());
                assert_eq!(d.setup.runner.hand, [print("swift"), pin]);
                installed_from_deck(d);
            }
            let killer = h
                .loadout
                .equipment(&h.route)
                .into_iter()
                .find(|id| id.card().has_subtype("killer"))
                .unwrap();
            let mut six = h.loadout.preset(Job::Relay).unwrap();
            six[0] = killer;
            h.loadout.sideboard = Some(six);
            let custom = deal(&h, &seed);
            assert!(custom.setup.rig.is_empty());
            assert!(custom.setup.runner.hand.contains(&killer));
            assert_eq!(next(h, Outcome::Lost, None).loadout.gear, None);
            let mut classes = [Ice::Barrier, Ice::CodeGate, Ice::Sentry];
            classes.rotate_left(rival.profile(&seed).ice as usize);
            for (lane, c) in ["hq", "rd", "archives"].into_iter().zip(classes) {
                assert!(class(server(&relay, lane).ice[0], c));
            }
            assert_eq!(json!(relay.corp), json!(evidence.corp));
            let first = server(&evidence, "remote1");
            let second = server(&evidence, "remote2");
            assert!(first.root.as_ref().unwrap().is_empty());
            let prize = evidence
                .setup
                .system_cards
                .iter()
                .find(|card| card.lane == first.id)
                .unwrap();
            assert_eq!(prize.id.card().kind, Kind::Agenda);
            assert!(second.root.as_ref().unwrap()[0].card().trash.is_some());
            assert!(!first.ice.is_empty() && !second.ice.is_empty());
        }
    }
}
