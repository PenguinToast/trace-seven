//! Cross-card timing, payment and hosting regressions.
use super::*;
use crate::pay;

fn position() -> Game {
    let mut g = table();
    grip(&mut g, 5);
    g.runner.credits = 20;
    g.corp.credits = 20;
    g
}

fn past_ice(g: &Game) -> bool {
    at(g, Window::Movement) || ended(g)
}
fn full(m: &[Action], b: Uid) -> Option<Action> {
    m.iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak{uid,..}) if *uid == b))
        .cloned()
}

#[test]
fn gold_farmer_charges_each_broken_row_again_without_triggering_airbladex() {
    let mut g = position();
    let ice = rez(&mut g, "gold_farmer", "rd");
    let b = rig(&mut g, "gauss");
    let air = rig(&mut g, "airbladex_jsrf_ed");
    for expected in [16, 12] {
        approach(&mut g, "rd");
        drive(&mut g, past_ice, |_, m| full(m, b));
        assert_eq!(g.runner.credits, expected);
        assert!(!ended(&g));
        assert!(piece(&g, ice).rezzed);
        run::finish(&mut g).unwrap();
        settle(&mut g);
    }
    assert_eq!(piece(&g, air).power, 3);
}

#[test]
fn airbladex_prevents_the_saisentan_name_then_two_damage_in_one_activation() {
    ruling!(
        [833, 835],
        "AirbladeX prevents Saisentan before type selection, then prevents multiple damage"
    );
    let mut g = position();
    rez(&mut g, "saisentan", "rd");
    let tool = rig(&mut g, "airbladex_jsrf_ed");
    let hand = g.runner.hand.len();
    approach(&mut g, "rd");
    drive(&mut g, past_ice, |g, m| {
        if g.phase != Phase::Run {
            assert_eq!(g.side, Runner, "{m:?}");
            return m.first().cloned();
        }
        None
    });
    assert_eq!(piece(&g, tool).power, 2);
    assert_eq!(g.runner.hand.len(), hand - 3);
    g.damage(2, trace7_cards::behavior::Damage::Net).unwrap();
    play(&mut g, |_, m| prefer(m, Action::Prevent(2)));
    assert!(has(&g.runner.discard, tool));
    assert_eq!(g.runner.hand.len(), hand - 3);
}

#[test]
fn hush_waives_bloops_derez_requirement_without_removing_printed_rows() {
    ruling!(
        [746],
        "Hush removes a rez requirement and leaves printed subroutines"
    );
    let mut g = position();
    let ice = put(&mut g, "bloop", "rd");
    g.combined = true;
    g.active = Corp;
    g.side = Corp;
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a,Action::Rez{uid,..} if *uid == ice))
    );
    assert!(!piece(&g, ice).rezzed);
    g.active = Runner;
    g.side = Runner;
    let h = rig(&mut g, "hush");
    assert_eq!(piece(&g, h).host, Some(ice));
    g.rez(ice, 0).unwrap();
    settle(&mut g);
    assert!(piece(&g, ice).rezzed);
    assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 3);
    g.trash_by(Runner, h).unwrap();
    settle(&mut g);
    assert!(!g.suppressed(ice));
}

#[test]
fn stealth_and_access_money_do_not_enter_the_general_pool() {
    let mut g = position();
    let stealth = rig(&mut g, "mantle");
    let trash = rig(&mut g, "azimat");
    let b = rig(&mut g, "corsair");
    let funds = g.runner.credits;
    approach(&mut g, "rd");
    g.run.as_mut().unwrap().credits = 3;
    assert_eq!(pay::stealth(&g, b), 1);
    assert_eq!(pay::ordinary(&g), funds + 3);
    assert_eq!(pay::trash(&g), funds + 5);
    assert!(pay::stealth_pay(&mut g, b, 2).is_err());
    pay::stealth_pay(&mut g, b, 1).unwrap();
    assert_eq!(piece(&g, stealth).credits, 0);
    assert_eq!(piece(&g, trash).credits, 2);
    assert_eq!(g.run.as_ref().unwrap().credits, 3);
    assert_eq!(g.runner.credits, funds);
}

#[test]
fn n_pot_retains_three_rows_while_two_are_inert_below_threat() {
    ruling!(
        [1134],
        "N-Pot always has three subroutines; lower threat makes two inert"
    );
    let mut g = position();
    let ice = rez(&mut g, "n_pot", "rd");
    assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 3);
    encounter(&mut g, ice);
    arrow(&mut g, ice, 1);
    arrow(&mut g, ice, 2);
    assert!(!ended(&g));
    g.corp.points = 2;
    arrow(&mut g, ice, 1);
    assert!(ended(&g));
}

#[test]
fn banner_prevents_tree_line_after_the_row_fires_without_breaking_it() {
    ruling!(
        [861, 862, 863, 864],
        "Banner prevents Tree Line ending the run but does not break the subroutine"
    );
    let mut g = position();
    let ice = rez(&mut g, "tree_line", "rd");
    let b = rig(&mut g, "banner");
    let before = g.corp.credits;
    approach(&mut g, "rd");
    let lock = run::BreakLock {
        source: piece(&g, ice).into(),
        target: piece(&g, b).into(),
    };
    g.run.as_mut().unwrap().break_locks.push(lock);
    drive(&mut g, past_ice, |g, _| ability(g, b));
    assert_eq!(g.corp.credits, before + 1);
    assert!(!ended(&g));
    assert!(
        g.run
            .as_ref()
            .unwrap()
            .subroutine_end_prevention()
            .is_none()
    );
    let sub = &g.run.as_ref().unwrap().subs[0];
    assert!(sub.fired && !sub.broken);
}

#[test]
fn two_mark_sources_identify_once_at_turn_start_and_leave_the_mark_in_place() {
    ruling!(
        [638, 639, 640, 762, 763, 764],
        "mark identification is shared, persists when cards leave, and waits for turn start"
    );
    let mut g = position();
    let a = rig(&mut g, "virtuoso");
    let b = rig(&mut g, "tunnel_vision");
    assert!(g.runner_state.mark.is_none());
    runner::notify_on(&mut g, Event::TurnStarted, None).unwrap();
    settle(&mut g);
    let mark = g.runner_state.mark.clone().unwrap();
    for p in [a, b] {
        g.trash_by(Runner, p).unwrap();
        settle(&mut g);
        assert_eq!(g.runner_state.mark.as_ref(), Some(&mark));
    }
}

#[test]
fn starlit_knight_adds_threat_tags_before_counting_rows() {
    ruling!(
        [920],
        "Starlit Knight counts tags before the subroutines resolve"
    );
    let mut g = position();
    g.corp.points = 4;
    let ice = rez(&mut g, "starlit_knight", "hq");
    approach(&mut g, "hq");
    drive(&mut g, past_ice, |_, _| None);
    assert_eq!(g.runner.tags, 2);
    assert!(!ended(&g));
    assert_eq!(run::live_subroutines(&g, piece(&g, ice)).count(), 2);
}

#[test]
fn descent_returns_to_hq_while_its_hosted_trojan_goes_to_heap() {
    let mut g = position();
    let ice = rez(&mut g, "descent", "rd");
    let trojan = rig(&mut g, "saci");
    g.active = Corp;
    g.trigger(ice, Event::TurnStarted).unwrap();
    play(&mut g, |_, m| prefer(m, Answer(true)));
    assert!(has(&g.corp.hand, ice));
    assert!(has(&g.runner.discard, trojan));
    assert!(!has(&g.rig, trojan));
}

#[test]
fn gamedragon_extends_an_existing_pump_only_while_it_remains_hosted() {
    ruling!(
        [1154, 1155],
        "GameDragon extends current pumps only while hosted"
    );
    let mut g = position();
    rez(&mut g, "karuna", "rd");
    let b = rig(&mut g, "echelon");
    let base = run::strength(&g, b).unwrap();
    let sources = |g: &Game| {
        let v = view::view(g, Runner, &g.actions());
        let card = v["rig"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["uid"] == g.uid(b))
            .unwrap();
        card["strengthSources"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| (r["label"].clone(), r["amount"].as_i64().unwrap()))
            .collect::<Vec<_>>()
    };
    let before = sources(&g);
    approach(&mut g, "rd");
    drive(
        &mut g,
        |g| at(g, Window::EncounterIce) && g.side == Runner,
        |_, _| None,
    );
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Encounter(Choice::Pump{uid,amount:2,..}) if *uid==b))
        .unwrap();
    g.apply(pump).unwrap();
    let mut transient = before.clone();
    transient.push((serde_json::json!({"key":"This encounter"}), 2));
    assert_eq!(sources(&g), transient);
    let tool = rig(&mut g, "gamedragon_pro");
    assert_eq!(piece(&g, tool).host, Some(b));
    drive(&mut g, past_ice, |_, m| full(m, b));
    assert_eq!(run::strength(&g, b), Some(base + 3));
    let mut extended = before.clone();
    extended.push((serde_json::json!({"key":"This run"}), 2));
    extended.push((view::printed_title(piece(&g, tool).id), 1));
    assert_eq!(sources(&g), extended);
    g.trash_by(Runner, tool).unwrap();
    settle(&mut g);
    assert_eq!(run::strength(&g, b), Some(base));
    assert_eq!(sources(&g), before);
}

#[test]
fn bling_only_trashes_its_own_facedown_cards_on_runner_discard() {
    ruling!(
        [1199, 1200],
        "Bling only trashes cards on itself at the end of the Runner turn"
    );
    let mut g = position();
    let bling = rig(&mut g, "bling");
    let read = rig(&mut g, "read_write_share");
    let pile = |g: &Game, uid| {
        g.hosted
            .iter()
            .filter(|p| p.host == Some(uid))
            .map(|p| p.uid)
            .collect::<Vec<_>>()
    };
    let held = pile(&g, read);
    assert!(!held.is_empty());
    let view = view::view(&g, Corp, &[]);
    let visible = view["rig"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "read_write_share")
        .unwrap();
    assert_eq!(visible["hosted"].as_array().unwrap().len(), held.len());
    assert!(visible["hosted"][0].get("id").is_none());
    g.active = Corp;
    rig(&mut g, "t400_memory_diamond");
    let extras = pile(&g, bling);
    assert!(!extras.is_empty());
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert_eq!(pile(&g, bling), extras);
    g.active = Runner;
    runner::turn_end(&mut g).unwrap();
    settle(&mut g);
    assert!(extras.iter().all(|&uid| has(&g.runner.discard, uid)));
    assert_eq!(pile(&g, read), held);
}

fn installation(g: &Game, p: Uid) -> Option<Action> {
    g.actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid,..} if *uid==p))
}

#[test]
fn principia_only_counts_breakers_that_survive_making_room() {
    let mut g = position();
    let breakers: [Uid; 4] = std::array::from_fn(|_| rig(&mut g, "unity"));
    g.runner.credits = 0;
    let p = add(&mut g, "principia");
    assert!(installation(&g, p).is_none());
    assert!(has(&g.runner.hand, p));
    g.trash_by(Runner, breakers[0]).unwrap();
    settle(&mut g);
    let other = rig(&mut g, "conduit");
    g.runner.credits = 1;
    let install = installation(&g, p).unwrap();
    g.apply(install).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, other));
    assert!(has(&g.rig, p));
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn cezve_must_survive_the_memory_payment_if_it_funds_principia() {
    ruling!(
        [650],
        "Cezve cannot pay for a program if trashed to free memory"
    );
    let mut g = position();
    let funding = rig(&mut g, "cezve");
    for _ in 0..3 {
        rig(&mut g, "unity");
    }
    approach(&mut g, "rd");
    g.runner.credits = 0;
    let uid = add(&mut g, "principia");
    let cost = runner::cost(&g, piece(&g, uid));
    runner::resolve(
        &mut g,
        &Action::Install {
            uid,
            server: None,
            cost,
        },
    )
    .unwrap();
    settle(&mut g);
    assert!(has(&g.rig, uid));
    assert!(has(&g.rig, funding));
    assert_eq!(piece(&g, funding).credits, 0);
    assert_eq!(runner::memory(&g), 4);
}
