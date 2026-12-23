//! Public Heist objectives, compared to ordinary games in the same position.
use super::office::*;
use trace7_heist::{
    Attempt, Job, Route,
    loadout::{Loadout, Runner},
    opponent::Opponent,
};
use trace7_rules::{heist::Raid, id};

fn raid(t: &mut Office, signature: &str, security: u8, attempt: u64, job: Job) {
    let signature = id(signature).unwrap();
    let mut route = Route::deal(
        attempt,
        None,
        signature,
        None,
        if job == Job::Hq && attempt == 1 {
            Job::Warehouse
        } else if job == Job::Hq {
            Job::Lab
        } else {
            job
        },
    )
    .unwrap();
    if job == Job::Hq {
        route.job = Job::Hq;
        route.sites.clear();
    }
    let loadout = Loadout {
        runner: Runner::Criminal,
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
    let plan = Attempt::new(
        route,
        loadout,
        Opponent::choose("raid", None, &[]),
        security,
    )
    .unwrap();
    t.game.heist = Some(Raid::new(plan, None));
}

#[test]
fn paywall_protects_magistrate_and_builds_another_server_for_the_agenda() {
    let mut t = Office::new();
    t.identity("nbn_reality_plus");
    raid(&mut t, "jeitinho", 3, 2, Job::Hq);
    let magistrate = t.live("magistrate_revontulet", "new");
    for server in ["remote1", "hq", "rd"] {
        t.live("ping", server);
    }
    t.game.corp.clicks = 3;
    let wall = t.add("capacitor");
    let agenda = t.add("artificial_cryptocrash");
    t.own = pool(&[
        ("artificial_cryptocrash", 3),
        ("ping", 3),
        ("capacitor", 2),
        ("magistrate_revontulet", 1),
    ]);
    t.act();
    let dest = t.site(wall);
    t.act();
    assert_eq!(t.site(agenda), dest);
    assert_ne!(dest, t.site(magistrate));
}

#[test]
fn a_lab_raid_needs_a_scoring_server_despite_a_protected_campaign() {
    for horizontal in [false, true] {
        let mut t = Office::new();
        t.identity("nbn_reality_plus");
        raid(&mut t, "docklands_pass", 1, 2, Job::Lab);
        let paying = t.live("nico_campaign", "new");
        for site in ["remote1", "rd", "hq"] {
            t.live("ping", site);
        }
        t.game.corp.clicks = 3;
        t.game.corp.credits = 20;
        let wall = t.add("capacitor");
        let agenda = t.add("artificial_cryptocrash");
        let asset = t.add("public_health_portal");
        t.own = pool(&[
            ("artificial_cryptocrash", 3),
            ("ping", 3),
            ("capacitor", 2),
            ("nico_campaign", 2),
            ("flood_the_market", if horizontal { 3 } else { 0 }),
        ]);
        t.level = 1;
        t.act();
        assert_ne!(t.site(wall), t.site(paying));
        t.act();
        assert_eq!(t.site(agenda), t.site(wall));
        assert_eq!(t.site(paying), "remote1");
        assert!(t.in_hq(asset));
    }
}

#[test]
fn short_rd_moves_nbns_scoring_attempt_forward_during_the_finale() {
    let mut t = Office::new();
    t.identity("nbn_reality_plus");
    let gate = t.live("whitespace", "new");
    t.rig("unity");
    t.game.corp.clicks = 3;
    let agenda = t.add("artificial_cryptocrash");
    t.own = pool(&[("artificial_cryptocrash", 3), ("whitespace", 3)]);
    assert_ne!(t.pick().card, t.handle(agenda));
    raid(&mut t, "jeitinho", 3, 2, Job::Hq);
    t.act();
    assert_eq!(t.site(agenda), t.site(gate));
}

fn scoring(heist: bool) -> Office {
    let mut t = Office::new();
    t.identity("jinteki_restoring_humanity");
    if heist {
        raid(&mut t, "docklands_pass", 1, 1, Job::Hq);
    }
    t.game.corp.clicks = 3;
    t.own = pool(&[
        ("flood_the_market", 2),
        ("project_yagi_uda", 3),
        ("nico_campaign", 3),
        ("palisade", 3),
    ]);
    t
}

#[test]
fn save_phat_and_build_a_second_remote_for_the_score() {
    let mut t = scoring(true);
    t.game.runner.credits = 0;
    let phat = t.live("phat_gioan_baotixita", "new");
    for site in ["remote1", "hq", "rd"] {
        t.live("palisade", site);
    }
    let ice = t.add("karuna");
    let agenda = t.add("offworld_office");
    t.own = pool(&[
        ("offworld_office", 3),
        ("karuna", 3),
        ("palisade", 3),
        ("phat_gioan_baotixita", 1),
    ]);
    t.act();
    assert!(t.site(ice).starts_with("remote"));
    assert_ne!(t.site(ice), t.site(phat));
    t.act();
    assert_eq!(t.site(agenda), t.site(ice));
    assert_eq!(t.site(phat), "remote1");
}

#[test]
fn a_funded_guard_and_then_a_purge_precede_economy_against_conduit() {
    let mut t = scoring(true);
    let conduit = t.rig("conduit");
    t.game.piece_mut(conduit).unwrap().virus = 4;
    t.add("hedge_fund");
    let ice = t.add("karuna");
    t.own = pool(&[("hedge_fund", 3), ("karuna", 3)]);
    t.act();
    assert_eq!(t.site(ice), "rd");
    t.game.corp.clicks = 3;
    assert_eq!(t.act().kind, "purge");
    assert_eq!(t.piece(conduit).virus, 0);
}

#[test]
fn a_funded_corp_trades_a_campaign_for_a_safe_score_in_both_modes() {
    for heist in [false, true] {
        let mut t = scoring(heist);
        let nico = t.live("nico_campaign", "new");
        let site = t.site(nico);
        t.live("palisade", &site);
        let target = t.add("let_them_dream");
        t.act();
        assert_eq!(t.site(target), site);
        assert!(t.game.corp.discard.iter().any(|p| p.uid == nico));
        t.act();
        assert!(t.piece(target).advancement > 0);
    }
}

#[test]
fn prefer_a_vacant_remote_to_a_campaign_and_keep_the_steal_tax() {
    for vacant in [false, true] {
        let mut t = scoring(false);
        let asset = t.live(
            if vacant {
                "nico_campaign"
            } else {
                "magistrate_revontulet"
            },
            "new",
        );
        t.live("palisade", "remote1");
        let other = vacant.then(|| t.live("palisade", "new"));
        let agenda = t.add("project_yagi_uda");
        t.act();
        assert_eq!(t.site(asset), "remote1");
        if let Some(other) = other {
            assert_eq!(t.site(agenda), t.site(other));
        } else {
            assert!(t.in_hq(agenda));
        }
    }
}

#[test]
fn draw_for_agendas_before_a_fourth_economic_asset() {
    for heist in [false, true] {
        let mut t = scoring(heist);
        for _ in 0..3 {
            let asset = t.live("regolith_mining_license", "new");
            t.live("palisade", &t.site(asset));
        }
        t.add("nico_campaign");
        let agenda = t.top("project_yagi_uda");
        assert_eq!(t.act().kind, "draw");
        assert!(t.in_hq(agenda));
        t.act();
        assert!(t.site(agenda).starts_with("remote"));
    }
}

#[test]
fn close_empty_hq_after_rd_has_two_layers() {
    for heist in [false, true] {
        let mut t = scoring(heist);
        t.live("whitespace", "rd");
        t.live("whitespace", "rd");
        t.rig("conduit");
        t.rig("makler");
        let gate = t.add("palisade");
        t.own = pool(&[("palisade", 3), ("whitespace", 3), ("hedge_fund", 3)]);
        t.act();
        assert_eq!(t.site(gate), "hq");
    }
}

#[test]
fn fully_operational_fills_the_protected_remote_before_reserving_one() {
    let mut t = scoring(false);
    let guard = t.live("whitespace", "new");
    t.rig("unity");
    let asset = t.add("nico_campaign");
    t.add("send_a_message");
    t.own.insert(id("fully_operational").unwrap(), 3);
    t.act();
    assert_eq!(t.site(asset), t.site(guard));
}
