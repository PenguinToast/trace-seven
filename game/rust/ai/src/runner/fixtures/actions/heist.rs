//! Finale policy uses the Runner's observation of real, installed systems.
//! No opponent roster or private headquarters package enters the pilot.
use super::*;
use trace7_heist::{
    Attempt, Job, Outcome, Route, System,
    loadout::{Loadout, Runner as Crew},
    opponent::{Opponent, Plan},
};
use trace7_rules::{cards::heist::design, heist::Raid};

pub(super) mod prep;

pub(super) fn headquarters(mut setup: Value, systems: &[System], plan: Option<Plan>) -> Pilot {
    let rig = setup
        .as_object_mut()
        .unwrap()
        .entry("rig")
        .or_insert(json!([]))
        .as_array_mut()
        .unwrap();
    rig.extend(systems.iter().map(|&key| json!(design(key).print(Runner))));
    let mut p = pilot("spar-criminal", setup);
    let signature = id("swift").unwrap();
    let mut route = Route::deal(2, None, signature, None, Job::Vault).unwrap();
    route.job = Job::Hq;
    route.sites.truncate(systems.len());
    assert_eq!(route.sites.len(), systems.len());
    for (site, &key) in route.sites.iter_mut().zip(systems) {
        site.system = key;
        site.result = Some(Outcome::Stolen);
        site.audit = false;
    }
    let mut h = criminal(route, signature, 2);
    h.dossier.plan = plan;
    p.game.heist = Some(Raid::new(h, None));
    p.game.begin_raid().unwrap();
    p
}

#[test]
fn pair_stolen_central_access_with_a_different_breach_even_after_memory_loss() {
    for (first, second, key) in [
        ("hq", "rd", System::Switchboard),
        ("rd", "hq", System::Index),
    ] {
        let mut p = headquarters(
            json!({
                "corp":{"identity":"nbn_reality_plus","hand":["hedge_fund","hedge_fund"]},
                "runner":{"credits":0,"hand":vec!["sure_gamble";4]}
            }),
            &[System::Express, key],
            None,
        );
        assert_eq!(p.step().server.as_deref(), Some(first));
        settle(&mut p);
        p.memory = Memory::default();
        assert_eq!(p.step().server.as_deref(), Some(second));
        settle(&mut p);
        assert_eq!(p.game.runner.credits, 4);
    }
}

#[test]
fn blackout_changes_grip_preparation_only_after_discovery() {
    for plan in [None, Some(Plan::Blackout)] {
        let p = headquarters(
            json!({
                "clicks":1, "corp":{"identity":"nbn_reality_plus"},
                "runner":{"credits":5,"hand":["unity","unity","sure_gamble"]}
            }),
            &[],
            plan,
        );
        assert_eq!(p.game.heist_view(false).unwrap().plan, None);
        assert_eq!(p.observe().heist.unwrap().plan, plan);
        if plan.is_some() {
            assert_eq!(p.pick().kind, "draw");
        } else {
            assert_eq!(p.pick().id, Some(id("sure_gamble").unwrap()));
        }
    }
}

#[test]
fn pay_for_the_barrier_before_an_express_payout_can_cover_the_steal() {
    for protected in [false, true] {
        let mut systems = vec![System::Express];
        if protected {
            systems.push(System::Perimeter);
        }
        let mut p = headquarters(
            json!({
                "corp":{"identity":"nbn_reality_plus"},
                "runner":{"credits":3}, "rig":["cleaver"],
                "servers":[{"id":"remote1","ice":["ablative_barrier"],"root":["bellona"]}]
            }),
            &systems,
            None,
        );
        let prize = &mut p.game.server_mut("remote1").unwrap().root[0];
        prize.faceup = true;
        let uid = prize.uid;
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        if protected {
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
        } else {
            assert_ne!(p.pick().server.as_deref(), Some("remote1"));
        }
    }
}

#[test]
fn clear_the_global_steal_tax_before_chasing_a_paywall_agenda() {
    let mut p = headquarters(
        json!({
            "corp":{"identity":"nbn_reality_plus"},
            "runner":{"credits":4,"hand":vec!["sure_gamble";4]},
            "servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]}]
        }),
        &[],
        None,
    );
    let asset = &p.game.server("remote1").unwrap().root[0];
    assert!(asset.rezzed);
    let uid = asset.uid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
}

#[test]
fn count_collection_draws_before_a_trash_reaction_but_never_allow_a_flatline() {
    for backup in [false, true] {
        let mut p = headquarters(
            json!({
                "servers":[{"id":"remote1","root":[{"id":"hostile_architecture","rezzed":true}]}]
            }),
            &[if backup {
                System::Backup
            } else {
                System::Salvage
            }],
            None,
        );
        let asset = &p.game.server("remote1").unwrap().root[0];
        assert!(asset.rezzed);
        let uid = asset.uid;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert_eq!(p.game.corp.discard.iter().any(|c| c.uid == uid), backup);
        assert_eq!(p.game.winner, None);
    }
}

#[test]
fn protect_both_the_grip_and_the_resulting_discard_limit() {
    let mut p = headquarters(
        json!({
            "clicks":1, "corp":{"identity":"haas_bioroid_precision_design"},
            "runner":{"credits":0,"hand":vec!["sure_gamble";4]},
            "servers":[{"id":"remote1","root":[{"id":"cerebral_overwriter","counters":{"advancement":2}}]}]
        }),
        &[],
        Some(Plan::Overwrite),
    );
    assert_eq!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.core = 4;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
}

#[test]
fn give_up_a_point_to_avoid_lethal_or_debilitating_core_damage_in_archives() {
    for (grip, before, endure) in [(1, 0, true), (0, 0, false), (1, 3, false)] {
        let mut p = headquarters(
            json!({
                "corp":{"identity":"haas_bioroid_precision_design","discard":["nightmare_archive"]},
                "runner":{"hand":vec!["sure_gamble";grip]}
            }),
            &[],
            None,
        );
        let nightmare = p.game.corp.discard[0].uid;
        p.game.runner.core = before;
        p.apply(Action::Run("archives".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.core, before + u8::from(endure));
        assert_eq!(
            p.game.runner.scored.iter().any(|c| c.uid == nightmare),
            !endure
        );
        assert_eq!(p.game.winner, None);
    }
}

#[test]
fn spend_three_counters_for_extra_accesses_even_with_the_largest_offer_first() {
    let mut p = headquarters(
        json!({
            "runner":{"hand":["sure_gamble"]},
            "rig":[{"id":"wake_implant_v2a_jrj","counters":{"power":3}}]
        }),
        &[],
        None,
    );
    p.apply(Action::Run("rd".into()));
    let mut highest = 0;
    for _ in 0..100 {
        if p.game.side != Runner {
            p.pass();
            continue;
        }
        let mut menu = p.game.actions();
        menu.reverse();
        let v = p.game.observe(Runner, &menu).unwrap();
        if v.access_total.is_some() {
            assert_eq!(v.access_total, Some(4));
            assert_eq!(p.game.rig[0].power, 0);
            assert_eq!(highest, 3);
            return;
        }
        if let Some(amount) = v.offers.first().and_then(|a| a.amount) {
            highest = highest.max(amount);
        }
        let next = decide(&v, &p.memory, p.context()).unwrap();
        p.memory = next.memory;
        p.apply(menu[next.index].clone());
    }
    panic!("R&D access did not begin");
}

fn criminal(route: Route, signature: trace7_rules::PrintId, security: u8) -> Attempt {
    let kit = Loadout {
        runner: Crew::Criminal,
        signature,
        loot: vec![],
        kit_count: None,
        guests: vec![],
        suppliers: vec![],
        lender: None,
        lead: None,
        sideboard: None,
        gear: None,
    };
    Attempt::new(route, kit, Opponent::choose("raid", None, &[]), security).unwrap()
}
