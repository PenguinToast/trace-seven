//! Price tags at the point of the run where they are acquired, using
//! only the runner's visible route or the corporation's available bank.
use super::office::{Office, pool};
use crate::{Seat, corp::defense::Guard};
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
    id,
};

fn runner(t: &mut Office, site: &str, event: Option<&str>) -> i64 {
    t.game.active = Runner;
    t.game.side = Runner;
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    match event {
        None => seat.run(site, 0),
        Some(name) => seat.offered_route(
            v.offers
                .iter()
                .find(|a| a.kind == "play" && a.id == id(name).ok())
                .expect("the Runner can play the event"),
            site,
        ),
    }
}

fn guard(t: &Office, site: &str, bank: i64) -> Guard {
    let v = t.observe();
    assert_eq!(v.side, Corp);
    let x = Seat::new(&v, &t.memory, t.context());
    x.guard(x.server(site), bank)
}

#[test]
fn an_avoidable_trace_tag_does_not_deter_like_a_mandatory_encounter_tag() {
    let mut t = Office::standard();
    t.own = pool(&[
        ("scorched_earth", 2),
        ("matrix_analyzer", 1),
        ("data_raven", 1),
    ]);
    t.live("matrix_analyzer", "rd");
    t.live("data_raven", "hq");
    assert_eq!(guard(&t, "rd", 0).tax, 2.);
    assert_eq!(guard(&t, "hq", 0).tax, 3.);
    t.game.runner.tags = 1;
    assert_eq!(guard(&t, "rd", 0).tax, 1.);
    assert_eq!(guard(&t, "hq", 0).tax, 1.);
}

#[test]
fn knight_forecasts_count_attached_tags_and_prior_gains_but_not_paparazzi() {
    let mut t = Office::new();
    t.live("starlit_knight", "rd");
    t.rig("paparazzi");
    t.game.corp.points = 4;
    for extra in [0, 1] {
        if extra == 1 {
            t.informant();
        }
        for side in [Corp, Runner] {
            t.game.active = side;
            t.game.side = side;
            let v = t.observe();
            assert!(v.runner.tagged());
            assert_eq!(v.runner.tags, 0);
            let seat = Seat::new(&v, &t.memory, t.context());
            let ice = &seat.server("rd").ice[0];
            let granted = |counters| {
                seat.encounter_rows(ice, "rd", v.runner.hand_size, counters)
                    .map_or(0, |p| {
                        p.subs
                            .iter()
                            .filter(|r| r.granted && r.displayed_end)
                            .count()
                    })
            };
            assert_eq!(granted(0), extra);
            assert_eq!(granted(1), extra + 1);
            assert_eq!(granted(256), extra + 256);
        }
    }
}

#[test]
fn a_prior_tag_or_an_outer_pass_tag_activates_the_knight_only_at_threat_four() {
    let mut t = Office::new();
    t.opponent = pool(&[("starlit_knight", 1), ("virtual_service_agent", 1)]);
    t.live("starlit_knight", "rd");
    t.game.runner.tags = 1;
    t.game.runner.points = 3;
    assert_ne!(runner(&mut t, "rd", None), 0);
    t.game.runner.points = 4;
    assert_eq!(runner(&mut t, "rd", None), 0);
    t.game.runner.tags = 0;
    assert_ne!(runner(&mut t, "rd", None), 0);
    t.live("virtual_service_agent", "rd");
    assert_eq!(runner(&mut t, "rd", None), 0);
    t.rig("carmen");
    assert_ne!(runner(&mut t, "rd", None), 0);

    t.game.runner.clicks += 1;
    t.apply(Action::Run("rd".into()));
    for _ in 0..60 {
        let v = t.observe();
        if let Some(r) = &v.run
            && r.phase == "encounter-ice"
            && v.side == Runner
            && let Some(ice) = &r.ice
            && ice.id == id("starlit_knight").ok()
        {
            assert_eq!(v.runner.tags, 1);
            assert_eq!(
                Seat::new(&v, &t.memory, t.context()).row_price(ice),
                Some(3)
            );
            return;
        }
        let i = v
            .offers
            .iter()
            .position(|a| a.kind == "continue")
            .unwrap_or_default();
        let a = t.game.actions()[i].clone();
        t.apply(a);
    }
    panic!("missing knight encounter");
}

#[test]
fn a_free_non_decoder_break_leaves_the_pass_tag_exposed_to_punishment() {
    let mut t = Office::listed(&[("buzzsaw", 1), ("botulus", 1), ("sure_gamble", 8)]);
    let ice = t.live("virtual_service_agent", "rd");
    let host = t.rig("botulus");
    let p = t.game.piece_mut(host).unwrap();
    p.host = Some(ice);
    p.virus = 1;
    t.own = pool(&[("hedge_fund", 6), ("virtual_service_agent", 1)]);
    assert!(t.piece(host).virus > 0);
    assert_eq!(guard(&t, "rd", 0).tax, 0.);
    t.own.insert(id("end_of_the_line").unwrap(), 2);
    assert_eq!(guard(&t, "rd", 0).tax, 3.);
    t.rig("buzzsaw");
    assert_eq!(guard(&t, "rd", 0).tax, 1.);
}

#[test]
fn fund_a_tag_spender_on_another_server_after_rezzing_the_tagger() {
    let mut t = Office::listed(&[("buzzsaw", 1), ("sure_gamble", 8)]);
    t.own = pool(&[
        ("b_1001", 1),
        ("virtual_service_agent", 2),
        ("end_of_the_line", 2),
    ]);
    let source = t.put("b_1001", "new");
    let site = t.site(source);
    t.put("virtual_service_agent", &site);
    t.put("virtual_service_agent", "rd");
    let solo = guard(&t, "rd", 2);
    assert_eq!(guard(&t, &site, 3), solo);
    let backed = guard(&t, "rd", 3);
    assert!(backed.tax > solo.tax);
    assert_eq!(backed.paid, 3);
    t.rig("buzzsaw");
    assert_eq!(guard(&t, "rd", 3).paid, 2);
}

#[test]
fn a_visible_repeatable_pass_tag_stop_cannot_protect_its_own_server() {
    let mut t = Office::new();
    t.opponent = pool(&[
        ("b_1001", 1),
        ("virtual_service_agent", 2),
        ("hedge_fund", 9),
    ]);
    let source = t.put("b_1001", "new");
    let site = t.site(source);
    t.live("virtual_service_agent", "hq");
    t.live("virtual_service_agent", &site);
    t.add("hedge_fund");
    t.game.runner.credits = 12;
    assert_ne!(runner(&mut t, "hq", None), 0);
    t.game.piece_mut(source).unwrap().rezzed = true;
    assert_eq!(runner(&mut t, "hq", None), 0);
    assert_ne!(runner(&mut t, &site, None), 0);
    t.rig("buzzsaw");
    assert_ne!(runner(&mut t, "hq", None), 0);
}

#[test]
fn breaking_every_row_does_not_prevent_an_encounter_tag() {
    let mut t = Office::new();
    // Finality spends itself and one other card before the encounter.
    t.add("finality");
    t.add("sure_gamble");
    t.live("funhouse", "rd");
    t.rig("buzzsaw");
    let source = t.live("b_1001", "new");
    for level in 0..=2 {
        t.level = level;
        assert_eq!(runner(&mut t, "rd", None), 0);
        assert_eq!(runner(&mut t, "rd", Some("finality")), 0);
    }
    let site = t.site(source);
    let p = t.game.server_mut(&site).unwrap().root.remove(0);
    t.game.corp.discard.push(p);
    assert_ne!(runner(&mut t, "rd", None), 0);
    assert!(runner(&mut t, "rd", Some("finality")) > 0);
}

#[test]
fn a_rez_tag_only_funds_a_stop_on_the_first_approach() {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    t.own = pool(&[("b_1001", 1), ("ping", 1), ("end_of_the_line", 2)]);
    let ice = t.put("ping", "rd");
    t.put("b_1001", "new");
    t.rig("cleaver");
    assert_eq!(guard(&t, "rd", 3).paid, 3);
    t.game.piece_mut(ice).unwrap().rezzed = true;
    assert_eq!(guard(&t, "rd", 3).paid, 0);
}

#[test]
fn an_active_guard_that_lost_its_last_row_cannot_protect_a_score() {
    let mut t = Office::standard();
    let ice = t.live("hive", "new");
    let site = t.site(ice);
    t.game.corp.points = 4;
    assert!(guard(&t, &site, 8).stop);
    t.game.corp.points = 5;
    assert!(!guard(&t, &site, 8).stop);
}
