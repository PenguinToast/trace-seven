use super::*;
use trace7_rules::run::strength;

// rebootRig:11
#[test]
fn a_winning_steal_precedes_the_otherwise_lethal_run_end_hit() {
    let mut p = setup(json!({"clicks":1,"runner":{"credits":0},
        "rig":[{"id":"reboot_stim_graft","counters":{"power":6}},"corroder"],
        "servers":[{"id":"remote1","ice":["ice_wall"],"root":[{"id":"priority_requisition","faceup":true}]}]}));
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    let priority = decide(&p, |x| {
        let a = x
            .view
            .offers
            .iter()
            .find(|a| a.kind == "ability" && a.id == id("reboot_stim_graft").ok())
            .unwrap();
        x.offered_route(a, "remote1")
    });
    assert!(priority < 0, "{priority}");
    p.game.runner.points = p.game.goal - 3;
    finish_turn(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert!(scored(&p, prize));
}

// rebootRig:29
#[test]
fn a_three_click_payout_uses_the_live_power_for_both_draws_and_cost() {
    for power in [4, 2] {
        let mut p = setup(
            json!({"clicks":3,"runner":{"credits":0},"rig":[{"id":"reboot_cartographer","counters":{"power":power}}]}),
        );
        let quote = decide(&p, |x| {
            let a = x
                .view
                .offers
                .iter()
                .find(|a| a.kind == "ability" && a.id == id("reboot_cartographer").ok())
                .unwrap();
            let pay = x.paid_draw(a).unwrap();
            (
                x.clicks - pay.clicks,
                x.credits + pay.credits - pay.cost,
                x.view.runner.hand_size as i64 + pay.draw,
            )
        });
        assert_eq!(quote, (0, 6 - power, power));
        finish_turn(&mut p);
        assert_eq!(p.game.runner.hand.len() as i64, power);
        assert_eq!(i64::from(p.game.runner.credits), 6 - power);
    }
}

// rebootRig:56
#[test]
fn a_salvaged_program_grants_access_from_its_installed_reverse() {
    let mut p = setup(
        json!({"clicks":1,"runner":{"identity":"reboot_sonia_nahar_steadfast_salvager","discard":["reboot_hype"]}}),
    );
    let uid = p.game.runner.discard[0].uid;
    finish_turn(&mut p);
    let installed = p.game.rig.iter().find(|c| c.uid == uid).unwrap();
    assert_eq!(installed.id.name(), "reboot_hope");
    assert_eq!(decide(&p, |x| x.installed_multiaccess(true, false)), 1);
}

// rebootRig:66
#[test]
fn a_third_central_success_requires_one_cover_card() {
    let mut p = setup(json!({"runner":{"identity":"reboot_the_horde_defiant_disenfrancistos"}}));
    p.game.runner.identity.power = 2;
    assert!(decide(&p, |x| x.run("rd", 0)) < 0);
    assert!(!decide(&p, |x| x.damage_at_success("archives", 0)));
    for power in [3, 4, 5] {
        p.game.runner.identity.power = power;
        assert!(!decide(&p, |x| x.damage_at_success("hq", 0)));
    }
    p.game.runner.identity.power = 2;
    let cover = p.game.runner.deck.remove(0);
    p.game.runner.hand.push(cover);
    assert!(decide(&p, |x| x.run("rd", 0)) > 0);
    p.game.successful.push("hq".to_string());
    assert!(!decide(&p, |x| x.damage_at_success("rd", 0)));
}

// rebootRig:78
#[test]
fn no_install_can_safely_spend_the_last_cover_or_leave_a_negative_limit() {
    for tool in [
        "reboot_lab_rat",
        "reboot_gyrodrive_soles",
        "reboot_synaptic_remodulator",
        "reboot_brain_cage",
    ] {
        let mut p = setup(json!({"clicks":1,"runner":{"hand":[tool]}}));
        let uid = p.game.runner.hand[0].uid;
        p.game.runner.core = 1;
        finish_turn(&mut p);
        assert!(p.game.runner.hand.iter().any(|c| c.uid == uid), "{tool}");
    }
}

// rebootRig:89
#[test]
fn reserve_the_live_installer_price_and_a_matching_break() {
    for tool in ["savoir_faire", "reboot_savoir_faire"] {
        let mut p = setup(
            json!({"clicks":1,"runner":{"credits":4,"hand":["mimic","corroder"]},"rig":[tool],
            "servers":[{"id":"rd","ice":["ice_wall"]}]}),
        );
        let uid = p.game.runner.hand[1].uid;
        launch(&mut p, "rd");
        let cheaper = tool == "reboot_savoir_faire";
        assert_eq!(successful(&p, "rd"), usize::from(cheaper), "{tool}");
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), cheaper);
        assert_eq!(p.game.runner.hand.iter().any(|c| c.uid == uid), !cheaper);
    }
}

// rebootRig:105
#[test]
fn remove_each_visible_archive_hazard_before_claiming_the_remaining_agenda() {
    let mut p = setup(json!({"rig":["reboot_archives_interface"],
        "corp":{"discard":["shock","shock","shock","project_beale"]}}));
    for c in &mut p.game.corp.discard {
        c.faceup = true;
    }
    let traps: Vec<_> = p.game.corp.discard.iter().take(3).map(|p| p.uid).collect();
    let agenda = p.game.corp.discard[3].uid;
    launch(&mut p, "archives");
    assert!(scored(&p, agenda));
    assert!(
        traps
            .iter()
            .all(|uid| p.game.corp.removed.iter().any(|c| c.uid == *uid))
    );
}

// rebootRig:116
#[test]
fn strengthen_the_fixed_breaker_that_crosses_a_visible_threshold() {
    for tool in ["the_personal_touch", "reboot_the_personal_touch"] {
        let mut p = setup(
            json!({"rig":["corroder","mimic"],"runner":{"hand":[tool]},"servers":[{"id":"hq","ice":["hunter"]}]}),
        );
        let uid = p.game.runner.hand[0].uid;
        let killer = p.game.rig[1].uid;
        let ice = p.game.server("hq").unwrap().ice[0].uid;
        p.choose(|a| a.kind == "play" && a.id == id(tool).ok());
        settle(&mut p);
        assert_eq!(p.game.piece(uid).unwrap().host, Some(killer), "{tool}");
        assert_eq!(
            strength(&p.game, killer).unwrap(),
            strength(&p.game, ice).unwrap()
        );
    }
}

// rebootRig:128
#[test]
fn a_free_install_is_worth_replacing_an_empty_breach_but_never_a_known_steal() {
    for known in [true, false] {
        let discard = if known {
            vec![json!({"id":"project_beale","faceup":true})]
        } else {
            vec![]
        };
        let mut p = setup(json!({"runner":{"hand":["hades_shard"]},"corp":{"discard":discard}}));
        let uid = p.game.runner.hand[0].uid;
        launch(&mut p, "archives");
        assert_eq!(p.game.runner.hand.iter().any(|c| c.uid == uid), known);
        assert_eq!(p.game.rig.iter().any(|c| c.uid == uid), !known);
        assert_eq!(p.game.runner.points, if known { 2 } else { 0 });
    }
}

// rebootRig:138
#[test]
fn convert_a_zero_point_asset_and_keep_the_actual_agenda() {
    let mut p = setup(
        json!({"clicks":1,"rig":["data_dealer"],"runner":{"credits":0,"scored":["project_beale"],"hand":["fan_site"]}}),
    );
    let mut zero = p.game.runner.hand.pop().unwrap();
    zero.faceup = true;
    zero.score_value = Some(0);
    p.game.runner.scored.push(zero);
    let agenda = p.game.runner.scored[0].uid;
    let points = p.game.runner.points;
    finish_turn(&mut p);
    assert_eq!(p.game.runner.credits, 9);
    assert_eq!(p.game.runner.points, points);
    assert_eq!(p.game.runner.scored.len(), 1);
    assert!(scored(&p, agenda));
}

// rebootRig:154
#[test]
fn an_encounter_heap_install_opens_the_guarded_central() {
    let mut p = setup(
        json!({"runner":{"credits":3,"discard":["mimic","corroder"]},"rig":["reboot_clone_chip"],
        "servers":[{"id":"rd","ice":["ice_wall"]}]}),
    );
    let breaker = p.game.runner.discard[1].uid;
    launch(&mut p, "rd");
    assert!(p.game.rig.iter().any(|c| c.uid == breaker));
    assert_eq!(successful(&p, "rd"), 1);
}

// rebootRig:166
#[test]
fn forecast_encounter_only_modifiers_once_and_respect_cannot_lower() {
    let mut p = setup(
        json!({"rig":["ice_carver","mimic"],"servers":[{"id":"rd","ice":["hunter"]},{"id":"hq","ice":["lotus_field"]}]}),
    );
    let protected = p.game.server("hq").unwrap().ice[0].uid;
    let quoted = |p: &Pilot, site: &str| {
        decide(p, |x| {
            let ice = &x.view.servers.iter().find(|s| s.id == site).unwrap().ice[0];
            x.encounter_strength(ice)
        })
    };
    assert_eq!(quoted(&p, "rd"), 3);
    assert_eq!(
        quoted(&p, "hq"),
        i64::from(strength(&p.game, protected).unwrap())
    );
    p.apply(Action::Run("rd".to_owned()));
    let mut checked = false;
    for _ in 0..80 {
        if p.game.phase == Phase::Action || p.game.is_finished() {
            break;
        }
        if p.game.side == Runner {
            if p.observe()
                .run
                .as_ref()
                .is_some_and(|r| r.phase == "encounter-ice")
            {
                assert_eq!(quoted(&p, "rd"), 3);
                checked = true;
            }
            p.step();
        } else {
            p.pass()
        }
    }
    assert!(checked);
}

// rebootRig:189
#[test]
fn extra_capacity_can_cover_a_temporary_hand_limit_penalty() {
    let mut p = setup(
        json!({"clicks":1,"rig":["reboot_brain_cage"],"runner":{"credits":3,"hand":["easy_mark","femme_fatale","femme_fatale","femme_fatale","reboot_lab_rat"]}}),
    );
    // The hardware entered play before the fixture filled the grip.
    p.game.runner.core = 1;
    let uid = p.game.runner.hand[4].uid;
    finish_turn(&mut p);
    assert!(p.game.rig.iter().any(|c| c.uid == uid));
    assert_eq!(p.observe().runner.limit, 3);
}
