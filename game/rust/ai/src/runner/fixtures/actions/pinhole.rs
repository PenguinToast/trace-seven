//! A single installed-card access in another server replaces the entire
//! breach. Plan before the run and handle the resulting legal menus.
use super::*;
use crate::tests::pilot::deck;

fn pd(runner: &str, mut setup: Value) -> Pilot {
    setup["corp"]["identity"] = json!(deck("nrdb99046").identity.name());
    setup["runner"]["identity"] = json!(deck(runner).identity.name());
    let mut p = access_position(setup);
    p.opponent = registered("nrdb99046");
    p
}
fn cohort(exposed: bool, cup: bool) -> Pilot {
    let mut setup = json!({
        "runner":{"hand":["pinhole_threading"]},
        "servers":[{"id":"remote1","root":[{"id":"cohort_guidance_program","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]}]
    });
    if exposed {
        setup["servers"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}));
        setup["runner"]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!("deep_dive"));
    }
    if cup {
        setup["rig"] = json!(["cupellation"]);
    }
    let mut p = access_position(setup);
    p.opponent.insert(id("cohort_guidance_program").unwrap(), 1);
    p.opponent.insert(id("regenesis").unwrap(), 3);
    if exposed {
        p.opponent.insert(id("hostile_architecture").unwrap(), 1);
    }
    p
}
fn play(p: &mut Pilot) {
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let grades: Vec<_> = v
        .offers
        .iter()
        .map(|a| (a.kind.key(), a.id, seat.menu_score(a)))
        .collect();
    assert_eq!(p.step().id, id("pinhole_threading").ok(), "{grades:?}");
    settle(p);
}
fn hosted(p: &Pilot, target: trace7_rules::Uid) {
    let cup = p.game.rig[0].uid;
    assert_eq!(
        p.game
            .hosted
            .iter()
            .filter(|p| p.host == Some(cup))
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        vec![target]
    );
}

#[test]
fn enter_at_hq_then_host_wage_workers_instead_of_the_subscription() {
    let mut p = pd(
        "worlds26-03-runner",
        json!({
            "rig":["cupellation"],
            "runner":{"credits":2,"hand":["deep_dive","pinhole_threading"]},
            "servers":[
                {"id":"remote1","root":[{"id":"tiered_subscription","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]},
                {"id":"remote2","root":[{"id":"wage_workers","rezzed":true}],"ice":[{"id":"palisade","rezzed":true}]},
                {"id":"rd","ice":[{"id":"palisade","rezzed":true}]},
                {"id":"archives","ice":[{"id":"palisade","rezzed":true}]}]
        }),
    );
    let decoy = p.game.server("remote1").unwrap().root[0].uid;
    let wages = p.game.server("remote2").unwrap().root[0].uid;
    play(&mut p);
    assert!(p.memory.runs.reached_server("hq"));
    hosted(&p, wages);
    assert_eq!(p.game.server("remote1").unwrap().root[0].uid, decoy);
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn reserve_the_full_trash_payment_before_playing_the_event() {
    let mut p = cohort(false, false);
    let target = p.game.servers[3].root[0].uid;
    p.game.runner.credits = 2;
    assert_ne!(p.pick().id, id("pinhole_threading").ok());
    p.game.runner.credits += 1;
    play(&mut p);
    assert!(p.game.corp.discard.iter().any(|p| p.uid == target));
}

#[test]
fn a_remembered_agenda_in_another_root_cannot_be_stolen_through_archives() {
    let mut p = access_position(json!({
        "runner":{"hand":["pinhole_threading"]},
        "corp":{"discard":["send_a_message"]},
        "servers":[{"id":"remote1","root":[{"id":"send_a_message","rezzed":false}],"ice":[{"id":"palisade","rezzed":true}]}]
    }));
    p.game.corp.discard[0].faceup = true;
    p.opponent = registered("nrdb99046");
    let root = &p.game.servers[3].root[0];
    let uid = p.game.handle(root);
    p.memory.knowledge.observed_roots().insert(uid, root.id);
    let action = p.pick();
    assert_eq!(
        (action.kind.key(), action.server.as_deref()),
        ("run", Some("archives"))
    );
}

#[test]
fn event_and_access_companions_pay_their_respective_costs_in_both_hidden_worlds() {
    for print in ["humanoid_resources", "send_a_message"] {
        let mut p = pd(
            "nrdb99237",
            json!({
                "runner":{"credits":4,"hand":["pinhole_threading","deep_dive"]},
                "rig":["mystic_maemi","fencer_fueno"],
                "servers":[{"id":"remote1","root":[{"id":print,"rezzed":false}],"ice":[{"id":"scatter_field","rezzed":true}]}]
            }),
        );
        for f in &mut p.game.rig {
            f.credits = 1;
        }
        let uid = p.game.servers[3].root[0].uid;
        play(&mut p);
        if print == "humanoid_resources" {
            assert!(p.game.corp.discard.iter().any(|f| f.uid == uid));
        } else {
            assert_eq!(p.game.servers[3].root[0].uid, uid);
        }
        assert_eq!(p.game.runner.credits, 4);
    }
}

#[test]
fn avoid_a_lethal_global_trash_trigger_or_host_the_accessed_asset_instead() {
    for cup in [false, true] {
        let mut p = cohort(true, cup);
        if cup {
            let uid = p.game.servers[3].root[0].uid;
            play(&mut p);
            hosted(&p, uid);
            assert_eq!(p.game.runner.hand.len(), 1);
        } else {
            assert_ne!(p.pick().id, id("pinhole_threading").ok());
        }
    }
}

#[test]
fn load_a_regular_access_and_spend_it_on_a_later_hq_breach() {
    let mut p = super::historical_damage::listed_position(
        json!({
            "rig":["cupellation"], "runner":{"credits":5},
            "corp":{"hand":vec!["offworld_office";3]},
            "servers":[{"id":"remote1","root":["regolith_mining_license"]}]
        }),
        &[
            ("offworld_office", 3),
            ("hedge_fund", 3),
            ("regolith_mining_license", 1),
        ],
    );
    let target = p.game.server("remote1").unwrap().root[0].uid;
    super::historical_damage::attack(&mut p, "remote1");
    hosted(&p, target);
    assert_eq!(p.game.runner.credits, 4);
    let menu = [Action::Run("rd".into()), Action::Run("hq".into())];
    let view = p.game.observe(Runner, &menu).unwrap();
    let seat = Seat::new(&view, &p.memory, p.context());
    let bonus = |via| {
        seat.price_breach(seat.server("hq"), Access::None, via, 4, 0, 0)
            .2
    };
    // Revealing HQ replaces its breach. A voluntary transfer can
    // still be declined for the additional accesses.
    assert_eq!(bonus(Some(id("burner").unwrap())), 0);
    assert!(bonus(Some(id("account_siphon").unwrap())) > 0);
    let choice = decide(&view, &p.memory, p.context()).unwrap();
    assert_eq!(menu[choice.index], Action::Run("hq".into()));
    super::historical_damage::attack(&mut p, "hq");
    assert_eq!(p.game.runner.scored.len(), 3);
    assert_eq!(p.game.winner, Some(Runner));
}

#[test]
fn a_filled_tool_cannot_discount_a_second_remote_removal() {
    let mut p = cohort(false, true);
    let mut occupied = p.game.corp.deck.pop().unwrap();
    occupied.host = Some(p.game.rig[0].uid);
    p.game.hosted.push(occupied);
    p.game.runner.credits = 2;
    assert_ne!(p.pick().id, id("pinhole_threading").ok());
}

#[test]
fn hosting_an_upgrade_must_leave_the_next_steal_funded() {
    for credits in [3, 4] {
        let mut p = access_position(json!({"clicks":1,"runner":{"credits":credits},
            "rig":["cupellation"],
            "servers":[{"id":"remote1","root":[{"id":"magistrate_revontulet","rezzed":true}]},
            {"id":"remote2","root":["the_holo_man","kingmaking"]}]
        }));
        p.game.runner.points = 5;
        super::historical_damage::attack(&mut p, "remote2");
        assert_eq!(p.game.winner, Some(Runner));
        assert_eq!(p.game.hosted.len(), usize::from(credits > 3));
    }
}

#[test]
fn an_empty_host_denies_one_unaffordable_campaign_on_an_ordinary_attack() {
    let campaign = json!({"id":"regolith_mining_license","rezzed":true,"counters":{"credit":15}});
    let mut p = access_position(json!({
        "clicks":2, "runner":{"credits":2}, "rig":["cupellation"],
        "corp":{"credits":0,"hand":[]},
        "servers":[{"id":"remote1","root":[campaign]},{"id":"remote2","root":[campaign]}]
    }));
    p.opponent.insert(id("regolith_mining_license").unwrap(), 2);
    let action = p.step();
    assert!(
        action
            .server
            .as_deref()
            .is_some_and(|s| s.starts_with("remote")),
        "{action:?}"
    );
    settle(&mut p);
    assert_eq!(p.game.hosted.len(), 1);
    assert_eq!(p.game.runner.credits, 1);
    let action = p.step();
    assert!(
        !action
            .server
            .as_deref()
            .is_some_and(|s| s.starts_with("remote")),
        "{action:?}"
    );
}

#[test]
fn keep_a_loaded_tool_when_an_interface_already_covers_the_entire_hand() {
    let mut p = access_position(json!({
        "rig":["cupellation","hq_interface"],
        "runner":{"credits":5},
        "corp":{"hand":["project_atlas","project_atlas"]}
    }));
    let mut occupied = p.game.corp.deck.pop().unwrap();
    occupied.host = Some(p.game.rig[0].uid);
    let target = occupied.uid;
    p.game.hosted.push(occupied);
    super::historical_damage::attack(&mut p, "hq");
    hosted(&p, target);
    assert_eq!(p.game.runner.scored.len(), 2);
    assert_eq!(p.game.runner.credits, 5);
}
