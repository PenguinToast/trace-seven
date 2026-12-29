//! Seat-limited plans and real settlement of the same encounter.
use super::super::allocation::inspect;
use super::*;
use trace7_rules::Side::Corp;

fn contest(ice: &[&str], rig: Value, params: Value) -> Pilot {
    let mut pos = params;
    if pos["servers"].is_null() {
        pos["servers"] = json!([])
    }
    pos["servers"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"remote1","ice":ice,
        "root":[{"id":"priority_requisition","faceup":true}]}));
    pos["rig"] = rig;
    setup(pos)
}

fn prize(p: &Pilot, event: Option<&str>) -> Option<i64> {
    decide(p, |s| {
        let site = s.server("remote1");
        let target = site.root[0].id?;
        let (cash, clicks, grip) = s.future_steal(site, target)?;
        let entry = routes::Entry {
            event: event.map(|name| id(name).unwrap()),
            cash: s.credits,
            clicks: s.clicks - 1,
            setup: Default::default(),
            pending_install: false,
        };
        let after = s.approach_cost(
            &site.id,
            site.ice.iter(),
            s.credits + s.runner_accounts(site).ordinary,
            s.hand.len() as i64,
            0,
            Some(entry),
        )?;
        (cash <= after.credits && clicks <= after.clicks && grip <= after.grip)
            .then_some(i64::from(target.card().points?))
    })
}

fn attack(p: &mut Pilot) {
    let uid = p.game.server("remote1").unwrap().root[0].uid;
    launch(p, "remote1");
    assert!(scored(p, uid));
}

fn reserved(s: &Seat<'_>, site: &str, index: usize) -> Option<(i64, i64, i64)> {
    let layers = &s.server(site).ice;
    let payment = s
        .allocation(layers.iter().rev(), s.view.runner.hand_size as i64, None)?
        .layer(&layers[index])??;
    Some((payment.price.credits, payment.price.grip, payment.power))
}

// rebootEncounters:28
#[test]
fn a_once_only_free_break_and_a_strong_ice_charge_are_not_interchangeable() {
    let mut p = setup(json!({"runner":{"identity":"quetzal_free_spirit"},
        "rig":[{"id":"reboot_d4v1d","counters":{"power":1}}],
        "servers":[{"id":"rd","ice":["ice_wall","ice_wall","tollbooth"]}]}));
    decide(&p, |s| {
        assert_eq!(reserved(s, "rd", 2), Some((0, 0, 1)));
        assert_eq!(
            [reserved(s, "rd", 0), reserved(s, "rd", 1)]
                .iter()
                .filter(|q| q == &&Some((0, 0, 0)))
                .count(),
            1
        );
    });
    p.game.server_mut("rd").unwrap().ice.remove(1);
    launch(&mut p, "rd");
    assert_eq!(p.game.rig[0].power, 0);
    assert!(successful(&p, "rd") > 0);
}

#[test]
fn a_granted_free_break_belongs_to_the_host_for_both_seats() {
    let mut p = setup(json!({
        "runner":{"identity":"the_catalyst_convention_breaker","deck":["diesel"]},
        "rig":["dj_fenris"],"servers":[{"id":"rd","ice":["ice_wall","ice_wall"]}]
    }));
    let mut guest = p.game.runner.deck.pop().unwrap();
    guest.id = id("quetzal_free_spirit").unwrap();
    guest.faceup = true;
    guest.host = Some(p.game.rig[0].uid);
    p.game.hosted.push(guest);
    for seat in [Runner, Corp] {
        p.game.side = seat;
        for (spent, muted, expected) in [(false, false, 1), (true, false, 0), (false, true, 0)] {
            p.game.rig[0].used = spent.then_some(p.game.serial);
            let mut v = p.observe();
            assert_eq!(v.rig[0].borrowed_print, id("quetzal_free_spirit").ok());
            v.rig[0].suppressed = muted;
            let s = Seat::new(&v, &p.memory, p.context());
            let free = (0..2)
                .filter(|&i| reserved(&s, "rd", i) == Some((0, 0, 0)))
                .count();
            assert_eq!(free, expected, "{seat:?} spent {spent} muted {muted}");
        }
        p.game.rig[0].used = None;
        let mut v = p.observe();
        v.rig.clear();
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(reserved(&s, "rd", 0), None);
        assert_eq!(reserved(&s, "rd", 1), None);
    }
    p.game.side = Runner;
    p.game.server_mut("rd").unwrap().ice.remove(1);
    launch(&mut p, "rd");
    assert!(successful(&p, "rd") > 0);
    assert_eq!(p.game.rig[0].used, Some(p.game.serial));
    assert_eq!(p.game.hosted[0].used, None);
}

// rebootEncounters:42
#[test]
fn the_payment_lock_allows_a_free_steal_but_prevents_a_tax_or_later_paid_break() {
    let mut p = contest(
        &["reboot_rsvp"],
        json!(["gordian_blade"]),
        json!({
        "runner":{"credits":12},"corp":{"hand":["reboot_predictive_algorithm"]}}),
    );
    let decoder = p.game.rig.pop().unwrap();
    assert_eq!(prize(&p, None), Some(3));
    p.game.side = Corp;
    p.game.active = Corp;
    p.choose(|a| a.kind == "play" && a.id == id("reboot_predictive_algorithm").ok());
    settle(&mut p);
    p.game.side = Runner;
    p.game.active = Runner;
    assert_eq!(prize(&p, None), None);
    p.game.rig.push(decoder);
    assert_eq!(prize(&p, None), Some(3));
    attack(&mut p);
    let p = contest(&["ice_wall", "reboot_rsvp"], json!(["corroder"]), json!({}));
    assert_eq!(prize(&p, None), None);
}

#[test]
fn only_an_unresolved_visible_payment_lock_can_block_later_purchases() {
    use crate::runner::passage::encounters::payment_lock;
    let mut ice = Seen::default();
    assert!(!payment_lock(&ice));
    ice.seen_id = id("reboot_rsvp").ok();
    assert!(payment_lock(&ice));
    ice.subs = ice.forecast_rows(None).into_owned();
    ice.subs[0].broken = true;
    assert!(!payment_lock(&ice));
    ice.subs[0].broken = false;
    ice.subs[0].fired = true;
    assert!(!payment_lock(&ice));

    // A live replacement takes precedence over the printed instruction.
    let p = contest(&["ice_wall"], json!([]), json!({}));
    decide(&p, |s| {
        let mut wall = s.server("remote1").ice[0].clone();
        ice.subs[0].fired = false;
        std::mem::swap(&mut wall.subs, &mut ice.subs);
        assert!(!payment_lock(&ice));
        assert!(payment_lock(&wall));
    });
}

// rebootEncounters:63
#[test]
fn unactivated_bioroid_bonus_and_first_only_rez_tax_use_the_corp_observation() {
    let mut p = setup(
        json!({"corp":{"identity":"reboot_haas_bioroid_stronger_together"},
        "runner":{"identity":"reina_roja_freedom_fighter"},"servers":[{"id":"rd","ice":[{"id":"eli_1_0","rezzed":false}]}]}),
    );
    inspect(&mut p, Corp, |s| {
        let site = s.server("rd");
        let ice = &site.ice[0];
        assert_eq!(s.encounter_strength(ice), 5);
        let route = passage::Route::launch(s, site, None).unwrap();
        assert_eq!(route.estimate(ice, ice.id.unwrap()), Some(4));
        assert_eq!(route.later_price(ice, ice.id.unwrap()), Some(3));
    })
}

// rebootEncounters:73
#[test]
fn free_first_break_precedes_the_hook() {
    let mut p = contest(
        &["hadrians_wall"],
        json!(["grappling_hook"]),
        json!({"runner":{"identity":"quetzal_free_spirit"}}),
    );
    attack(&mut p);
}

// rebootEncounters:83
#[test]
fn shove_a_barrier_past_the_unbreakable_gate() {
    let mut p = contest(
        &["enigma", "ice_wall"],
        json!(["corroder", "surfer"]),
        json!({}),
    );
    assert_eq!(prize(&p, None), Some(3));
    assert!(!inspect(&mut p, Corp, |s| s.defense_at("remote1", 0).1));
    attack(&mut p);
}

// rebootEncounters:95
#[test]
fn both_seats_price_a_first_infection_then_the_free_repeat() {
    let mut p = contest(
        &["ice_wall", "enigma"],
        json!(["reboot_moha", "reboot_dvesha"]),
        json!({"runner":{"credits":5}}),
    );
    for seat in [Corp, Runner] {
        inspect(&mut p, seat, |s| {
            let ice = &s.server("remote1").ice;
            assert_eq!(s.row_price(&ice[0]), Some(3));
            assert_eq!(s.row_price(&ice[1]), Some(2));
        })
    }
    attack(&mut p);
    assert_eq!(p.game.runner.credits, 0);
    assert_eq!(
        p.game
            .server("remote1")
            .unwrap()
            .ice
            .iter()
            .map(|p| p.virus)
            .collect::<Vec<_>>(),
        [1, 1]
    );
    assert_eq!(
        decide(&p, |s| s.row_price(&s.server("remote1").ice[1])),
        Some(0)
    );
}

// rebootEncounters:113
#[test]
fn a_spent_remote_breaker_still_works_at_hq_and_hides_its_history_facedown() {
    let mut p = contest(
        &["reboot_rototurret", "reboot_rototurret"],
        json!(["reboot_trailblazer"]),
        json!({"servers":[{"id":"hq","ice":["reboot_rototurret"]}]}),
    );
    attack(&mut p);
    for seat in [Corp, Runner] {
        inspect(&mut p, seat, |s| {
            assert_eq!(s.row_price(&s.server("remote1").ice[0]), None);
            assert_eq!(s.row_price(&s.server("hq").ice[0]), Some(2));
        });
    }
    p.game.rig[0].faceup = false;
    inspect(&mut p, Corp, |s| {
        let hidden = &s.view.rig[0];
        assert!(hidden.id.is_none());
        assert!(hidden.blocked_servers.is_empty());
    })
}

fn walrus(ice: &[&str], bank: i64) -> Pilot {
    contest(
        ice,
        json!([{"id":"reboot_walrus","counters":{"power":2}}]),
        json!({"runner":{"credits":bank}}),
    )
}

// rebootEncounters:130
#[test]
fn power_for_a_destroyer_leaves_the_credit_ability_intact() {
    let mut p = walrus(&["ice_wall", "reboot_rototurret"], 3);
    decide(&p, |s| {
        assert_eq!(reserved(s, "remote1", 1), Some((0, 0, 2)));
        assert_eq!(reserved(s, "remote1", 0), Some((3, 0, 0)));
    });
    p.game.rig[0].power = 0;
    assert_eq!(
        decide(&p, |s| s.row_price(&s.server("remote1").ice[1])),
        None
    );
    p.game.rig[0].power = 2;
    attack(&mut p);
    assert_eq!(p.game.rig[0].power, 0);
}

// rebootEncounters:145
#[test]
fn save_power_on_the_ap_barrier_only_for_an_inner_destroyer() {
    for destroyer in [false, true] {
        let mut ice = vec!["reboot_wall_of_thorns"];
        if destroyer {
            ice.insert(0, "reboot_rototurret")
        }
        let mut p = walrus(&ice, 5);
        assert_eq!(
            decide(&p, |s| reserved(s, "remote1", ice.len() - 1).map(|q| q.0)),
            Some(if destroyer { 5 } else { 2 })
        );
        attack(&mut p);
        assert_eq!(p.game.rig[0].power, 0);
        assert_eq!(p.game.runner.credits, if destroyer { 0 } else { 3 });
    }
}

// rebootEncounters:160
#[test]
fn a_run_event_flips_the_guard_for_both_planners() {
    let mut p = contest(
        &["reboot_foxtrot"],
        json!(["reboot_sniper"]),
        json!({"runner":{"hand":["stimhack"]}}),
    );
    assert_eq!(prize(&p, None), Some(3));
    assert_eq!(prize(&p, Some("stimhack")), None);
    assert!(inspect(&mut p, Corp, |s| s
        .run_defense("remote1", 0, id("stimhack").ok())
        .2));
}

// rebootEncounters:171
#[test]
fn printed_break_demands_one_actual_grip_card_per_row() {
    let mut p = contest(
        &["reboot_thicket"],
        json!([]),
        json!({"runner":{"hand":["sure_gamble","sure_gamble"]}}),
    );
    let card = p.game.runner.hand.pop().unwrap();
    assert_eq!(decide(&p, |s| reserved(s, "remote1", 0)), None);
    p.game.runner.hand.push(card);
    assert_eq!(
        decide(&p, |s| reserved(s, "remote1", 0).map(|q| q.1)),
        Some(2)
    );
    attack(&mut p);
    assert!(p.game.runner.hand.is_empty());
}

// rebootEncounters:184
#[test]
fn a_rez_before_bypass_is_a_stop_only_while_the_runner_lacks_a_fracter() {
    let mut p = contest(&["reboot_bouncer"], json!(["corroder"]), json!({}));
    p.game.server_mut("remote1").unwrap().ice[0].rezzed = false;
    let breaker = p.game.rig.pop().unwrap();
    let defended = |p: &mut Pilot| {
        inspect(p, Corp, |s| {
            s.run_defense("remote1", 20, id("inside_job").ok()).2
        })
    };
    assert!(defended(&mut p));
    p.game.rig.push(breaker);
    assert!(!defended(&mut p));
}

// rebootEncounters:196
#[test]
fn reserve_two_clicks_to_break_both_access_denials() {
    let mut p = contest(&["reboot_hudson_1_0"], json!([]), json!({"clicks":2}));
    assert_eq!(prize(&p, None), None);
    p.game.runner.clicks = 3;
    assert_eq!(prize(&p, None), Some(3));
    attack(&mut p);
}

// rebootEncounters:208
#[test]
fn encounter_damage_survives_the_breaker() {
    use crate::runner::passage::encounters::encounter_hit;
    let mut p = contest(&["reboot_anglerfish"], json!(["reboot_sniper"]), json!({}));
    assert_eq!(prize(&p, None), Some(3));
    decide(&p, |s| {
        assert_eq!(encounter_hit(&s.server("remote1").ice[0]), 0)
    });
    for counters in [1, 3] {
        p.game.server_mut("remote1").unwrap().ice[0].advancement = counters;
        assert_eq!(prize(&p, None), None);
        decide(&p, |s| {
            let mut ice = s.server("remote1").ice[0].clone();
            assert_eq!(encounter_hit(&ice), 1);
            ice.suppressed = true;
            assert_eq!(encounter_hit(&ice), 0);
            ice.suppressed = false;
            ice.id = None;
            ice.seen_id = None;
            assert_eq!(encounter_hit(&ice), 0);
        });
    }
}

// rebootEncounters:218
#[test]
fn restricted_breaker_funding_is_spent_once_across_two_walls() {
    let mut p = contest(
        &["ice_wall", "ice_wall"],
        json!(["corroder",{"id":"reboot_epiph4ny","counters":{"credit":1}}]),
        json!({"runner":{"credits":0}}),
    );
    assert_eq!(prize(&p, None), None);
    assert_eq!(inspect(&mut p, Corp, |s| s.defense_at("remote1", 0).0), 1.);
    p.game.rig[1].credits = 2;
    assert_eq!(prize(&p, None), Some(3));
    attack(&mut p);
    assert_eq!(p.game.rig[1].credits, 0);
}

#[test]
fn a_mixed_rig_spends_only_the_chosen_breakers_account() {
    for (sponsor, expected) in [("dyson_fractal_generator", true), ("lockpick", false)] {
        let mut p = contest(
            &["ice_wall"],
            json!(["cleaver","gordian_blade",{"id":sponsor,"counters":{"credit":1}}]),
            json!({"runner":{"credits":0}}),
        );
        assert_eq!(prize(&p, None), expected.then_some(3), "{sponsor}");
        assert_eq!(
            inspect(&mut p, Corp, |s| s.run_defense("remote1", 0, None).0),
            i64::from(!expected),
            "{sponsor}"
        );
        if expected {
            attack(&mut p);
            assert_eq!((p.game.runner.credits, p.game.rig[2].credits), (0, 0));
        }
    }
}

#[test]
fn the_identity_balance_covers_one_activation_then_refreshes_once_per_turn() {
    let mut p = contest(
        &["ice_wall", "ice_wall"],
        json!(["cleaver","gordian_blade",{"id":"dyson_fractal_generator","counters":{"credit":0}}]),
        json!({"runner":{"credits":0}}),
    );
    p.game.runner.identity.id = id("ele_smoke_scovak_cynosure_of_the_net").unwrap();
    p.game.runner.identity.credits = 1;
    assert_eq!(prize(&p, None), None);
    for side in [Corp, Runner] {
        inspect(&mut p, side, |s| {
            let site = s.server("remote1");
            let mut held = s.runner_accounts(site).program;
            let mut refreshed = s.accounts_after(site, None, None, true).program;
            let outer = &site.ice[1];
            let inner = &site.ice[0];
            assert_eq!(held.total(), 1);
            assert_eq!(refreshed.total(), 2);
            assert_eq!(
                s.funded_rows(outer, &held).unwrap().pay(&mut 0, &mut held),
                Some(0)
            );
            assert_eq!(
                s.funded_rows(inner, &held).unwrap().pay(&mut 0, &mut held),
                None
            );
            for wall in [outer, inner] {
                assert_eq!(
                    s.funded_rows(wall, &refreshed)
                        .unwrap()
                        .pay(&mut 0, &mut refreshed),
                    Some(0)
                );
            }
            assert_eq!(refreshed.total(), 0);
        });
    }
    p.game.rig[2].credits = 1;
    assert_eq!(prize(&p, None), Some(3));
    assert_eq!(
        inspect(&mut p, Corp, |s| s.run_defense("remote1", 0, None).0),
        0
    );
    attack(&mut p);
    assert_eq!(
        (
            p.game.runner.credits,
            p.game.runner.identity.credits,
            p.game.rig[2].credits
        ),
        (0, 0, 0)
    );
}

#[test]
fn a_spent_stealth_pump_cannot_be_replaced_by_pool_money_on_the_inner_gate() {
    for manual in [false, true] {
        for lady in [false, true] {
            let mut rig = json!(["refractor",{"id":"cloak","counters":{"credit":0}}]);
            if lady {
                rig.as_array_mut()
                    .unwrap()
                    .push(json!({"id":"cerberus_lady_h1","counters":{"power":2}}));
            }
            let mut p = contest(
                &["tollbooth", "tollbooth"],
                rig,
                json!({"runner":{"credits":9}}),
            );
            p.game.manual_funding[Runner as usize] = manual;
            p.game.runner.identity.id = id("ele_smoke_scovak_cynosure_of_the_net").unwrap();
            p.game.runner.identity.credits = 1;
            assert_eq!(prize(&p, None), None);
            p.game.rig[1].credits = 1;
            p.game.runner.credits = 7;
            assert_eq!(prize(&p, None), None);
            p.game.runner.credits = 8;
            assert_eq!(prize(&p, None), Some(3));
            attack(&mut p);
            assert_eq!(
                (
                    p.game.runner.credits,
                    p.game.runner.identity.credits,
                    p.game.rig[1].credits
                ),
                (0, 0, 0)
            );
        }
    }
}

#[test]
fn a_narrow_outer_payment_saves_the_shared_account_for_a_different_breaker() {
    let mut p = contest(
        &["enigma", "ice_wall"],
        json!(["cleaver","gordian_blade",{"id":"spinal_modem","counters":{"credit":2}},{"id":"dyson_fractal_generator","counters":{"credit":1}}]),
        json!({"runner":{"credits":0}}),
    );
    for side in [Corp, Runner] {
        inspect(&mut p, side, |s| {
            let site = s.server("remote1");
            let mut held = s.runner_accounts(site).program;
            let mut cash = 0;
            let outer = &site.ice[1];
            let inner = &site.ice[0];
            assert_eq!(
                s.funded_rows(outer, &held)
                    .unwrap()
                    .pay(&mut cash, &mut held),
                Some(0)
            );
            let decoder = s.rig().find(|q| q.id == id("gordian_blade").ok()).unwrap();
            let bill = s.tool_bill(inner, decoder).unwrap();
            assert_eq!(bill.total(), 2);
            assert_eq!(bill.pay(&mut cash, &mut held), Some(0));
            assert_eq!(held.total(), 0);
        });
    }
    assert_eq!(prize(&p, None), Some(3));
    attack(&mut p);
    assert_eq!((p.game.rig[2].credits, p.game.rig[3].credits), (0, 0));
}

// rebootEncounters:236
#[test]
fn a_borrowed_stop_requires_an_eligible_rezzed_donor() {
    let mut p = contest(
        &["reboot_tenuki"],
        json!([]),
        json!({"runner":{"hand":vec!["sure_gamble";5]},"servers":[
        {"id":"hq","ice":[{"id":"reboot_wall_of_thorns","rezzed":false}]},
        {"id":"rd","ice":["ice_wall","reboot_neural_katana"]}]}),
    );
    assert_eq!(prize(&p, None), Some(3));
    p.game.server_mut("hq").unwrap().ice[0].rezzed = true;
    assert_eq!(prize(&p, None), None);
    p.apply(Action::Run("remote1".into()));
    let mut memory = Memory::default();
    for _ in 0..60 {
        if p.game.run.is_none() {
            break;
        }
        if p.game.side == Corp {
            let choice = crate::decide(&p.observe(), &memory, p.context()).unwrap();
            memory = choice.memory;
            p.apply(p.game.actions()[choice.index].clone());
        } else {
            p.pass();
        }
    }
    assert!(p.game.run.is_none());
    assert_eq!(successful(&p, "remote1"), 0);
}

#[test]
fn a_free_break_still_pays_the_encounter_before_the_steal() {
    let mut p = setup(json!({
        "runner":{"credits":4},
        "clicks":1,
        "rig":[{"id":"d4v1d","counters":{"power":2}}],
        "servers":[{"id":"remote1","ice":[{"id":"tollbooth","rezzed":true}],
            "root":[{"id":"napd_contract","faceup":true}]}]
    }));
    p.opponent.insert(id("napd_contract").unwrap(), 3);
    assert_eq!(prize(&p, None), None);
    // This helper starts with the balance after paying for a run event.
    assert_eq!(prize(&p, Some("inside_job")), Some(2));
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits = 7;
    assert_eq!(prize(&p, None), Some(2));
    attack(&mut p);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn a_breaker_account_discounts_the_break_once_before_a_paid_steal() {
    let mut p = setup(json!({
        "runner":{"credits":9},
        "clicks":1,
        "rig":["gordian_blade",{"id":"mantle","counters":{"credit":1}}],
        "servers":[{"id":"remote1","ice":[{"id":"tollbooth","rezzed":true}],
            "root":[{"id":"napd_contract","faceup":true}]}]
    }));
    p.opponent.insert(id("napd_contract").unwrap(), 3);
    assert_eq!(prize(&p, None), None);
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits = 10;
    assert_eq!(prize(&p, None), Some(2));
    attack(&mut p);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn a_toll_uses_pool_money_when_the_only_stealth_pays_for_the_pump() {
    for manual in [false, true] {
        let mut p = contest(
            &["tollbooth"],
            json!(["refractor",{"id":"ghost_runner","counters":{"credit":1}}]),
            json!({"runner":{"credits":3}}),
        );
        p.game.manual_funding[Runner as usize] = manual;
        assert_eq!(prize(&p, None), None);
        p.game.runner.credits = 4;
        assert_eq!(prize(&p, None), Some(3));
        let ghost = p.game.rig[1].uid;
        attack(&mut p);
        assert_eq!(p.game.runner.credits, 0);
        assert!(p.game.runner.discard.iter().any(|piece| piece.uid == ghost));
    }
}
