//! A reactive route must pay for installing and using the same physical
//! program. Forecasts see the public rig and the Runner's own multiset.
use super::*;

fn rig(ice: &[&str], tools: &[&str], heap: &[&str], stack: &[&str]) -> Pilot {
    let guards = ice
        .iter()
        .map(|name| json!({"id":name,"rezzed":true}))
        .collect::<Vec<_>>();
    let mut p = remote(
        json!({"rig":tools,"runner":{"deck":stack,"discard":heap},"servers":[
            {"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]},
            {"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],"ice":guards}
        ]}),
        &[("project_atlas", 1)],
    );
    p.game.servers[3].root[0].faceup = true;
    for &print in tools.iter().chain(heap).chain(stack) {
        *p.own.entry(id(print).unwrap()).or_default() += 1;
    }
    p.own.insert(id("sure_gamble").unwrap(), 8);
    p
}

fn prize(p: &Pilot) -> Option<i64> {
    let v = p.observe();
    let memory = p.memory.observed(&v);
    let seat = Seat::new(&v, &memory, p.context());
    let site = seat.server("remote1");
    let target = site.root[0].id?;
    let (cash, clicks, grip) = seat.future_steal(site, target)?;
    let attack = super::odds::attack(&seat);
    let after = seat.approach_cost(
        &site.id,
        site.ice.iter(),
        attack.budget,
        attack.grip,
        0,
        Some(attack.entry),
    )?;
    (cash <= after.credits && clicks <= after.clicks && grip <= after.grip)
        .then_some(i64::from(target.card().points?))
}

fn steal(p: &mut Pilot) {
    let target = p.game.servers[3].root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == target));
}

// reactiveInstall:9
#[test]
fn a_heap_activation_buys_one_breaker_then_pays_for_each_wall() {
    for count in [1, 2] {
        let mut p = rig(
            &vec!["ice_wall"; count],
            &["reboot_clone_chip"],
            &["mimic", "corroder"],
            &[],
        );
        p.own.clear();
        let source = p.game.rig[0].uid;
        let tool = p
            .game
            .runner
            .discard
            .iter()
            .find(|p| Some(p.id) == id("corroder").ok())
            .unwrap()
            .uid;
        p.game.runner.credits = 1 + count as i16;
        assert_eq!(prize(&p), None);
        p.game.runner.credits += 1;
        assert_eq!(prize(&p), Some(2));
        if count == 2 {
            steal(&mut p);
            assert_eq!(p.game.runner.credits, 0);
            assert!(p.game.runner.discard.iter().any(|p| p.uid == source));
            assert!(p.game.rig.iter().any(|p| p.uid == tool));
        }
    }
}

#[test]
fn a_recovered_fracter_leaves_only_the_other_copies_in_the_heap() {
    for (copies, due) in [(1, 4), (2, 3)] {
        let mut p = rig(
            &["wall_of_static"],
            &["clone_chip"],
            &vec!["rising_tide"; copies],
            &[],
        );
        // One credit to install, one to break. Strength starts at one
        // plus the remaining fracters. Each missing point costs one.
        p.game.runner.credits = due - 1;
        assert_eq!(prize(&p), None, "{copies} in the heap");
        p.game.runner.credits = due;
        assert_eq!(prize(&p), Some(2));
        steal(&mut p);
        assert_eq!(p.game.runner.credits, 0);
        assert_eq!(
            p.game
                .runner
                .discard
                .iter()
                .filter(|p| p.id.name() == "rising_tide")
                .count(),
            copies - 1,
        );
    }
}

// reactiveInstall:35
#[test]
fn one_tutor_can_cover_two_walls_but_an_extra_code_gate_needs_a_second_tutor() {
    // Search (2), install Corroder (2), break one row per wall (2).
    for (guards, copies, cash, forecast) in [
        (2, 1, 5, None),
        (2, 1, 6, Some(2)),
        (3, 1, 20, None),
        (3, 2, 20, Some(2)),
    ] {
        let mut p = rig(
            &["ice_wall", "ice_wall", "enigma"][..guards],
            &vec!["self_modifying_code"; copies],
            &[],
            &["corroder", "gordian_blade"],
        );
        p.game.runner.credits = cash;
        assert_eq!(prize(&p), forecast);
        if forecast.is_some() {
            steal(&mut p);
            if cash == 6 {
                assert_eq!(p.game.runner.credits, 0);
            }
            assert_eq!(
                p.game
                    .runner
                    .discard
                    .iter()
                    .filter(|p| Some(p.id) == id("self_modifying_code").ok())
                    .count(),
                copies
            );
        }
    }
}

// reactiveInstall:66
#[test]
fn a_tutor_must_still_have_a_second_copy_after_a_breaker_trashes() {
    for n in [1, 2] {
        let p = rig(
            &["ice_wall"; 2],
            &["self_modifying_code"; 2],
            &[],
            &vec!["crypsis"; n],
        );
        assert_eq!(prize(&p), (n == 2).then_some(2));
    }
}

// reactiveInstall:84
#[test]
fn a_new_virus_must_kill_the_current_wall_without_targeting_the_hq_decoy() {
    for heap in [true, false] {
        let launcher = if heap {
            "reboot_clone_chip"
        } else {
            "self_modifying_code"
        };
        let virus = &["reboot_parasite"];
        let mut p = rig(
            &["wall_of_static"],
            &[launcher, "datasucker"],
            if heap { virus } else { &[] },
            if heap { &[] } else { virus },
        );
        p.game.runner.credits = if heap { 3 } else { 5 };
        let decoy = p.game.server("hq").unwrap().ice[0].uid;
        let wall = p.game.servers[3].ice[0].uid;
        let program = p
            .game
            .runner
            .deck
            .iter()
            .chain(&p.game.runner.discard)
            .find(|f| Some(f.id) == id("reboot_parasite").ok())
            .unwrap()
            .uid;
        for n in [2, 3] {
            p.game
                .rig
                .iter_mut()
                .find(|f| Some(f.id) == id("datasucker").ok())
                .unwrap()
                .virus = n;
            assert_eq!(prize(&p), (n == 3).then_some(2));
        }
        steal(&mut p);
        assert_eq!(p.game.server("hq").unwrap().ice[0].uid, decoy);
        assert!(p.game.corp.discard.iter().any(|p| p.uid == wall));
        assert!(p.game.runner.discard.iter().any(|p| p.uid == program));
    }
}

#[test]
fn install_on_a_live_guard_and_budget_the_counters_for_its_removal() {
    let mut p = remote(
        json!({
            "runner":{"credits":5,"hand":["parasite","surfer","surfer","surfer"]},
            "rig":[{"id":"datasucker","counters":{"virus":3}}],
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],
                "ice":[{"id":"wall_of_static","rezzed":true}]}]
        }),
        &[("project_atlas", 1)],
    );
    p.game.servers[3].root[0].faceup = true;
    let wall = p.game.servers[3].ice[0].uid;
    let a = p.step();
    assert_eq!(a.id, id("parasite").ok(), "{a:?}");
    settle(&mut p);
    for n in [2, 3] {
        p.game
            .rig
            .iter_mut()
            .find(|f| Some(f.id) == id("datasucker").ok())
            .unwrap()
            .virus = n;
        assert_eq!(prize(&p), (n == 3).then_some(2));
    }
    steal(&mut p);
    assert!(p.game.corp.discard.iter().any(|q| q.uid == wall));
}

#[test]
fn recover_a_funded_removal_and_a_different_virus_then_breach() {
    let mut p = remote(
        json!({
            "runner":{"credits":8,"hand":["deja_vu","surfer","surfer"],
                "discard":["imp","parasite","parasite"]},
            "rig":[{"id":"datasucker","counters":{"virus":3}}],
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false}],
                "ice":[{"id":"wall_of_static","rezzed":true}]}]
        }),
        &[("project_atlas", 1)],
    );
    p.game.servers[3].root[0].faceup = true;
    for play in ["deja_vu", "parasite"] {
        let a = p.step();
        assert_eq!(a.id, id(play).ok(), "{a:?}");
        settle(&mut p);
    }
    assert!(
        p.game
            .runner
            .hand
            .iter()
            .any(|q| Some(q.id) == id("imp").ok())
    );
    assert_eq!(prize(&p), Some(2));
    steal(&mut p);
}

#[test]
fn allowing_the_outer_tag_does_not_install_a_free_decoder_for_the_inner_stop() {
    let mut p = rig(
        &["flyswatter", "funhouse"],
        &["self_modifying_code"],
        &[],
        &["euler"],
    );
    // Taking the tags leaves the tutor in the rig. Euler's zero-cost
    // first-turn break on Flyswatter still requires paying for both
    // the search and the installation.
    for cash in [0, 2] {
        p.game.runner.credits = cash;
        assert_eq!(prize(&p), None);
    }
    p.game.runner.credits = 10;
    assert_eq!(prize(&p), Some(2));
    steal(&mut p);
    assert!(p.game.rig.iter().any(|q| Some(q.id) == id("euler").ok()));
}

// reactiveInstall:119
#[test]
fn two_approaches_need_two_activations_and_two_distinct_weakening_counters() {
    for (chips, usage) in [(1, 2), (2, 1), (2, 2)] {
        let tools = ["datasucker", "clone_chip", "clone_chip"];
        let mut p = rig(&["ice_wall"; 2], &tools[..=chips], &["parasite"; 2], &[]);
        p.game.rig[0].virus = usage;
        assert_eq!(prize(&p), (chips == 2 && usage == 2).then_some(2));
        if chips == 2 && usage == 2 {
            steal(&mut p);
        }
    }
}

#[test]
fn a_reactive_kill_and_the_next_break_share_weakening_counters() {
    // Two counters kill Enigma. Corroder needs one more against
    // Wall of Static with only a single credit left for the break.
    let mut p = rig(
        &["wall_of_static", "enigma"],
        &["datasucker", "clone_chip", "corroder"],
        &["parasite"],
        &[],
    );
    p.game.runner.credits = 3;
    for n in [2, 3] {
        p.game.rig[0].virus = n;
        assert_eq!(prize(&p), (n == 3).then_some(2));
    }
}

#[test]
fn retiring_a_projected_tutor_leaves_only_the_original_memory() {
    for guard in ["enigma", "lotus_field"] {
        let p = rig(&[guard], &[], &[], &["sage"]);
        let v = p.observe();
        let actor = Seat::new(&v, &p.memory, p.context());
        let site = actor.server("remote1");
        let tutor = actor
            .new_install(id("self_modifying_code").unwrap())
            .program(site);
        let route = actor.reactive_route(Some(&tutor), None).unwrap();
        assert_eq!(
            route
                .quote(
                    &actor,
                    &site.ice[0],
                    &site.id,
                    &Default::default(),
                    &Default::default()
                )
                .is_some(),
            guard == "enigma",
        );
    }
}

#[test]
fn a_second_install_uses_the_same_surviving_memory_for_power_and_strength() {
    let p = rig(
        &["enigma"],
        &["clone_chip", "self_modifying_code"],
        &["corroder"],
        &["sage"],
    );
    let view = p.observe();
    let seat = Seat::new(&view, &p.memory, p.context());
    let site = seat.server("remote1");
    let chip = seat.rig().find(|p| p.id == id("clone_chip").ok()).unwrap();
    let tutor = seat
        .rig()
        .find(|p| p.id == id("self_modifying_code").ok())
        .unwrap();
    let old = &view.runner.discard[0];
    let earlier = [seat
        .heap_install(old)
        .unwrap()
        .retiring(Some(chip))
        .program(site)];
    let spent = [chip.uid.as_str(), old.uid.as_str()];
    let next = |name| {
        seat.new_install(id(name).unwrap())
            .retiring(Some(tutor))
            .after_layers(None, &earlier, &spent)
    };
    // Releasing the tutor leaves four MU, of which the first purchase
    // still occupies one. Sage needs two, Overmind needs one.
    assert_eq!(next("sage").space(), 1);
    assert_eq!(next("sage").program(site).strength, Some(1));
    assert_eq!(next("overmind").program(site).counters.power, 2);
    assert_eq!(next("rising_tide").program(site).strength, Some(1));
}

// reactiveInstall:140
#[test]
fn a_stored_decoder_uses_the_discount_and_the_run_credit() {
    let mut p = remote(
        json!({"runner":{"credits":4,"hand":["street_peddler"],"deck":["reboot_yog_0","corroder","sure_gamble"]},
        "corp":{"deck":["project_atlas"]},"servers":[{"id":"rd","ice":[{"id":"enigma","rezzed":true}]}]}),
        &[],
    );
    p.game.runner.deck.truncate(3);
    let source = p.game.runner.hand[0].uid;
    let decoder = p.game.runner.deck[0].uid;
    let prize = p.game.corp.deck[0].uid;
    p.choose(|a| a.kind == "play" && a.id == id("street_peddler").ok());
    settle(&mut p);
    assert!(p.game.rig.iter().any(|p| p.uid == source));
    p.game.bad_pub = 1;
    p.apply(Action::Run("rd".into()));
    settle(&mut p);
    assert!(p.game.runner.discard.iter().any(|p| p.uid == source));
    assert!(p.game.rig.iter().any(|p| p.uid == decoder));
    assert!(p.game.runner.scored.iter().any(|p| p.uid == prize));
}

// reactiveInstall:158
#[test]
fn the_reinstalled_counter_tool_enters_with_enough_for_exactly_three_rows() {
    for outer in ["hadrians_wall", "tollbooth"] {
        let mut p = rig(
            &["hadrians_wall", outer],
            &["reboot_clone_chip"],
            &["reboot_d4v1d"],
            &[],
        );
        let uid = p.game.runner.discard[0].uid;
        p.game.runner.credits = 12;
        if outer == "hadrians_wall" {
            assert_eq!(prize(&p), None);
        } else {
            assert_eq!(prize(&p), Some(2));
            steal(&mut p);
            assert_eq!(p.game.rig.iter().find(|p| p.uid == uid).unwrap().power, 0);
        }
    }
}

// reactiveInstall:180
#[test]
fn a_virus_bonus_makes_the_host_fall_on_the_install() {
    let tools = ["clone_chip", "grimoire"];
    for n in [1, 2] {
        let mut p = rig(&["ice_wall"], &tools[..n], &["parasite"], &[]);
        p.game.runner.credits = 8;
        assert_eq!(prize(&p), (n == 2).then_some(2));
        if n == 2 {
            steal(&mut p);
        }
    }
}

#[test]
fn an_ordinary_remote_steal_needs_a_breaker_that_preserves_access() {
    let mut p = rig(&["wall_of_static"], &["eater"], &[], &[]);
    p.game.runner.credits = 8;
    assert_eq!(prize(&p), None);
    let mut p = rig(&["wall_of_static"], &["eater", "corroder"], &[], &[]);
    p.game.runner.credits = 8;
    assert_eq!(prize(&p), Some(2));
    steal(&mut p);
}
