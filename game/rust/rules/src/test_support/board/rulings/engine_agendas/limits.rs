use super::*;

fn used(v: &Value) -> Vec<bool> {
    v["turnLimits"]
        .as_array()
        .unwrap_or_else(|| panic!("missing limits: {v:?}"))
        .iter()
        .map(|x| x["used"].as_bool().unwrap())
        .collect()
}
fn root(b: &Board, uid: Uid) -> Value {
    let v = frame(b, Runner);
    v["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == site(b, uid))
        .unwrap()["root"][0]
        .clone()
}
fn rig() -> Board {
    let mut b = board(Runner);
    b.game.corp.hand.clear();
    b.game.runner.hand.clear();
    identity(&mut b, "the_syndicate_profit_over_principle");
    b.game.corp.credits = 50;
    b.game.runner.credits = 50;
    b
}
fn run(b: &mut Board, site: &str) {
    start_run(b, site);
    resolve(b, |b, _| next(b, Action::Encounter(run::Choice::Pay(3))))
}

#[test]
fn first_run_and_first_archives_run_are_independent_even_for_a_late_rez() {
    let mut b = rig();
    let front = live(&mut b, "front_company", "new");
    let tiered = install(&mut b, "tiered_subscription", "new");
    assert_eq!(used(&root(&b, front)), [false, false]);
    run(&mut b, "hq");
    assert_eq!(used(&root(&b, front)), [true, false]);
    assert!(root(&b, tiered).get("turnLimits").is_none());
    b.game.rez(tiered, 0).unwrap();
    settle(&mut b);
    assert_eq!(used(&root(&b, tiered)), [true]);
    grip(&mut b, 2);
    run(&mut b, "archives");
    assert_eq!(used(&root(&b, front)), [true, true]);
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.winner.is_none());
}

#[test]
fn declining_damage_preserves_that_use_but_scoring_clears_both_limits() {
    let mut b = setup(Corp);
    let uid = install(&mut b, "sacrifice_zone_expansion", "new");
    finish(&mut b);
    exact(&mut b, Action::Advance(uid));
    assert_eq!(used(&root(&b, uid)), [true, false]);
    act(&mut b, Runner);
    b.game.serial += 1;
    run(&mut b, "archives");
    assert_eq!(used(&root(&b, uid)), [false, false]);
    start_run(&mut b, "archives");
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(used(&root(&b, uid)), [false, true]);
    assert_eq!(piece(&b, uid).advancement, 0);
    act(&mut b, Corp);
    edit(&mut b, uid).advancement = 5;
    exact(&mut b, Action::Score(uid));
    assert!(
        frame(&b, Runner)["corp"]["scored"][0]
            .get("turnLimits")
            .is_none()
    );
}

#[test]
fn empty_scored_ability_shows_last_use_until_the_next_turn() {
    let mut b = setup(Corp);
    let uid = scored(&mut b, Corp, "flower_sermon");
    edit(&mut b, uid).agenda = 1;
    let status = |b: &Board| frame(b, Runner)["corp"]["scored"][0].clone();
    assert_eq!(used(&status(&b)), [false]);
    ability(&mut b, uid, 0);
    resolve(&mut b, |_, a| a.iter().position(|x| x["card"].is_string()));
    assert_eq!(piece(&b, uid).agenda, 0);
    assert_eq!(used(&status(&b)), [true]);
    b.game.serial += 1;
    assert!(status(&b).get("turnLimits").is_none());
}

fn direct(b: &mut Board, site: &str) {
    resolve(b, |_, _| None);
    play(b, "direct_access");
    resolve(b, |b, a| {
        if let Some(i) = b.game.actions().iter().position(|offer| {
            matches!(
                offer,
                Action::Encounter(run::Choice::Pay(3) | run::Choice::FullBreak { .. })
            )
        }) {
            return Some(i);
        }
        a.iter()
            .position(|x| {
                x["mode"] == site
                    || x["server"] == site && x["kind"] == "choice"
                    || x["kind"] == "rez"
            })
            .or_else(|| {
                a.iter()
                    .position(|x| matches!(x["id"].as_str(), Some("docklands_pass" | "tithe")))
            })
    });
}

#[test]
fn blanking_an_identity_consumes_the_first_occurrence_but_not_an_optional_use() {
    for (name, optional) in [
        ("nyusha_sable_sintashta_symphonic_prodigy", false),
        ("zahya_sadeghi_versatile_smuggler", true),
    ] {
        let mut b = rig();
        identity(&mut b, name);
        hand(&mut b, "hedge_fund");
        b.game.runner_state.this_turn.mark = Some("hq".into());
        direct(&mut b, "hq");
        let spent = |b: &Board| used(&frame(b, Corp)["runner"]["identity"]);
        assert_eq!(spent(&b), [!optional], "{name}");
        let (clicks, credits) = (b.game.runner.clicks, b.game.runner.credits);
        start_run(&mut b, "hq");
        resolve(&mut b, |b, _| {
            next(b, Action::Runner(runner::Choice::Confirm(true)))
        });
        assert_eq!(b.game.runner.clicks, clicks);
        assert_eq!(
            b.game.runner.credits,
            credits + i16::from(optional),
            "{name}"
        );
        assert_eq!(spent(&b), [true]);
    }
}

#[test]
fn bad_publicity_and_success_after_firing_count_for_both_blanked_identities() {
    let mut b = rig();
    identity(&mut b, "editorial_division_ad_nihilum");
    identity(&mut b, "ryo_phoenix_ono_out_of_the_ashes");
    install(&mut b, "grubber", "hq");
    let target = hand(&mut b, "hedge_fund");
    direct(&mut b, "hq");
    assert_eq!(b.game.bad_pub, 1);
    assert_eq!(used(&frame(&b, Runner)["corp"]["identity"]), [true]);
    assert_eq!(used(&frame(&b, Corp)["runner"]["identity"]), [true]);
    b.game.queue.push(crate::effects::Task::GainBadPublicity(1));
    settle(&mut b);
    assert_eq!(b.game.phase, Phase::Action);
    assert_eq!(b.game.bad_pub, 2);
    run(&mut b, "hq");
    assert!(has(&b.game.corp.hand, target));
}

#[test]
fn masterwork_and_tatu_bola_installs_each_consume_the_first_install() {
    let mut b = rig();
    identity(&mut b, "a_teia_ip_recovery");
    identity(&mut b, "az_mccaffrey_mechanical_prodigy");
    let ice = live(&mut b, "tatu_bola", "new");
    let remote = site(&b, ice);
    install(&mut b, "mayfly", "");
    let console = install(&mut b, "masterwork_v37", "");
    resolve(&mut b, |b, _| {
        b.game
            .actions()
            .iter()
            .position(|a| *a == Action::Runner(crate::runner::Choice::Order(console)))
    });
    assert_eq!(b.game.runner.identity.used, Some(b.game.serial));
    b.game.serial += 1;
    let docklands = hand(&mut b, "docklands_pass");
    let tithe = hand(&mut b, "tithe");
    direct(&mut b, &remote);
    assert!(installed(&b, docklands));
    assert_eq!(site(&b, tithe), remote);
    assert_eq!(used(&frame(&b, Corp)["runner"]["identity"]), [true]);
    assert_eq!(used(&frame(&b, Runner)["corp"]["identity"]), [true]);
    let next = hand(&mut b, "buffer_drive");
    let before = b.game.runner.credits;
    let cost = piece(&b, next).id.card().cost.unwrap();
    assert_eq!(runner::cost(&b.game, piece(&b, next)), cost);
    exact(
        &mut b,
        Action::Install {
            uid: next,
            server: None,
            cost,
        },
    );
    resolve(&mut b, |_, _| None);
    assert_eq!(before - b.game.runner.credits, cost);
    // A normal paid window can open, but not a second install trigger.
    install(&mut b, "nico_campaign", &remote);
    assert!(b.game.prompt.is_none());
    finish(&mut b);
}
