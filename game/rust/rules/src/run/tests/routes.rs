use super::*;
use trace7_cards::Target;

fn play(g: &mut Game, name: &str) {
    g.runner.hand[0].id = id(name).unwrap();
    let uid = g.runner.hand[0].uid;
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid:u,..}|Action::Install{uid:u,..} if *u==uid))
        .unwrap();
    g.apply(a).unwrap();
}

fn next_action(g: &mut Game) {
    for _ in 0..8 {
        if g.phase == Phase::Action {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("Expected next action");
}

#[test]
fn redirect_enters_hq_inside_existing_ice_and_uses_the_destination_toll() {
    let mut g = table();
    install(&mut g, "tithe");
    let toll = install(&mut g, "manegarm_skunkworks");
    play(&mut g, "maintenance_access");
    assert_eq!(active(&g).unwrap().server, "archives");
    pass(&mut g, Window::ApproachCost);
    let mut g = restore(&g);
    assert_eq!(active(&g).unwrap().focus, Some(toll));
    assert_eq!(active(&g).unwrap().server, "hq");
    assert_eq!(passed_count(&g), 0);
    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.successful.servers(), ["hq"]);
    assert_eq!(active(&g).unwrap().total, 2); // HQ plus the rezzed root
}

#[test]
fn redirected_access_uses_stealth_and_bonus_is_consumed_only_on_acceptance() {
    let mut g = table();
    g.runner.identity.id = id("mercury_chrome_libertador").unwrap();
    let baker = install(&mut g, "baker");
    let battery = install(&mut g, "penumbral_toolkit");
    g.piece_mut(battery).unwrap().credits = 4;
    g.apply(Action::Ability {
        uid: baker,
        index: 0,
    })
    .unwrap();
    pass(&mut g, Window::Redirect);
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Redirect(Target::Rd))).unwrap();
    assert_eq!(g.piece(battery).unwrap().credits, 3);
    assert_eq!(active(&g).unwrap().phase, Window::AdditionalAccess);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_ne!(decline.runner.identity.used, Some(g.serial));
    assert_eq!(remaining(&decline), 0);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(active(&g).unwrap().total, 2);
    assert_eq!(g.runner.identity.used, Some(g.serial));
    assert!(!access_visible(&g, Corp));
}

#[test]
fn replacement_protects_the_agenda_and_cannot_access_the_attacked_root() {
    let mut g = table();
    let excluded = install(&mut g, "nico_campaign");
    let other = install(&mut g, "offworld_office");
    let p = g.take(other).unwrap();
    g.server_mut("rd").unwrap().root.push(p);
    let second = install(&mut g, "nico_campaign");
    let p = g.take(second).unwrap();
    g.server_mut("rd").unwrap().root.push(p);
    play(&mut g, "pinhole_threading");
    g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
        .unwrap();
    pass(&mut g, Window::OtherRoot);
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(excluded)));
    g.apply(Action::Select(other)).unwrap();
    assert_eq!(g.actions(), [Encounter(Choice::Leave)]);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
    assert!(g.breached.is_empty());
    assert_eq!(g.runner.points, 0);
    assert!(g.piece(other).unwrap().runner_seen);
}

#[test]
fn bypass_spends_only_stealth_and_avoids_unbroken_damage() {
    let mut g = table();
    install(&mut g, "tithe");
    let killer = install(&mut g, "afterimage");
    play(&mut g, "penumbral_toolkit");
    next_action(&mut g);
    let battery = g.rig.last().unwrap().uid;
    let credits = g.runner.credits;
    let cards = g.runner.hand.len();
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Bypass);
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.activity().events.iter().any(|e| matches!(e.fact,
        crate::Occurrence::Bypassed { ice, public: true, .. } if ice.print.name() == "tithe")));
    assert_eq!(g.piece(killer).unwrap().used, Some(g.serial));
    assert_eq!(g.piece(battery).unwrap().credits, 2);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(g.runner.hand.len(), cards);
    assert_eq!(passed_count(&g), 1);
    assert_eq!(active(&g).unwrap().phase, Window::Movement);
}

#[test]
fn a_recurring_credit_can_buy_the_hq_access_but_no_pool_can_buy_an_rd_access() {
    let mut g = table();
    install(&mut g, "mu_safecracker");
    play(&mut g, "mantle");
    next_action(&mut g);
    let battery = g.rig.last().unwrap().uid;
    let mut rd = restore(&g);
    rd.apply(Action::Run("rd".into())).unwrap();
    pass(&mut rd, Window::Access);
    assert_eq!(active(&rd).unwrap().total, 1);
    let credits = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::AccessCost);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.piece(battery).unwrap().credits, 0);
    assert_eq!(g.runner.credits, credits);
    assert_eq!(active(&g).unwrap().total, 2);
}
