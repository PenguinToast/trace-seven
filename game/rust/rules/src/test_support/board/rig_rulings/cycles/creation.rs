use super::*;

fn setup() -> Game {
    game("exile_streethawk")
}

#[test]
fn exile_draws_twice_when_reinstalling_with_scavenge_and_clone_chip() {
    let mut g = setup();
    let chip = rig(&mut g, "clone_chip");
    let scav = add(&mut g, "scavenge");
    assert!(legal_play(&g, scav).is_none());
    let opus = rig(&mut g, "magnum_opus");
    assert_eq!(g.runner.hand.len(), 1);
    use_event(&mut g, scav);
    play(&mut g, |g, m| target(g, m, opus));
    assert!(has(&g.rig, opus));
    assert_eq!(g.runner.credits, 30);
    assert_eq!(g.runner.hand.len(), 1);
    let other = discard(&mut g, "datasucker");
    activate(&mut g, chip);
    play(&mut g, |g, m| target(g, m, other));
    assert!(has(&g.runner.discard, chip));
    assert!(has(&g.rig, other));
    assert_eq!(g.runner.hand.len(), 2);
}

#[test]
fn freelance_sells_two_then_same_old_thing_returns_to_the_stack_with_levy() {
    let mut g = setup();
    let thing = rig(&mut g, "same_old_thing");
    let levy = discard(&mut g, "levy_ar_lab_access");
    let a = add(&mut g, "magnum_opus");
    let b = add(&mut g, "cloak");
    let contract = cast(&mut g, "freelance_coding_contract");
    play(&mut g, |g, m| targets(g, m, &[a, b]));
    assert_eq!(
        g.runner.credits,
        34 - piece(&g, contract).id.card().cost.unwrap()
    );
    // The TS fixture played the first event as an effect, outside its click action.
    assert_eq!(g.runner.clicks, 3);
    g.runner.clicks = 4;
    activate(&mut g, thing);
    play(&mut g, |g, m| target(g, m, levy));
    assert_eq!(g.runner.clicks, 2);
    assert!(has(&g.runner.removed, levy));
    assert_eq!(g.runner.hand.len(), 5);
    for card in [a, b, thing, contract] {
        assert!(has(&g.runner.deck, card) || has(&g.runner.hand, card));
    }
}

#[test]
fn monolith_and_omni_drive_discounts_keep_each_funding_account_restricted() {
    let mut g = setup();
    let contacts = rig(&mut g, "professional_contacts");
    let link = runner::link(&g);
    rig(&mut g, "borrowed_satellite");
    assert_eq!(runner::link(&g), link + 1);
    assert_eq!(g.hand_limit(Runner), 6);
    activate(&mut g, contacts);
    settle(&mut g);
    assert_eq!(g.runner.hand.len(), 1);
    assert_eq!(g.runner.credits, 31);
    let cards = ["magnum_opus", "cloak", "paricia"].map(|name| add(&mut g, name));
    let mono = add(&mut g, "monolith");
    runner::install_free(&mut g, mono).unwrap();
    play(&mut g, |g, m| targets(g, m, &cards));
    assert_eq!(g.runner.credits, 30);
    assert_eq!(runner::max_memory(&g), 7);
    assert!(cards.iter().all(|c| has(&g.rig, *c)));
    let drive_card = rig(&mut g, "omni_drive");
    let breaker = add(&mut g, "corroder");
    install_on(&mut g, breaker, drive_card);
    assert_eq!(piece(&g, breaker).host, Some(drive_card));
    assert_eq!(runner::memory(&g), 4);
    assert_eq!(pay::ability(&g, breaker), g.runner.credits + 2);
    assert_eq!(pay::stealth(&g, breaker), 1);
    for (print, server, n) in [("pad_campaign", "new", 2), ("ash_2x3zb9cy", "hq", 0)] {
        let mut g = g.clone();
        let uid = put(&mut g, print, server);
        let remote = g
            .servers
            .iter()
            .find(|s| has(&s.root, uid))
            .unwrap()
            .id
            .clone();
        approach(&mut g, &remote);
        drive(&mut g, |g| g.accessed_card() == Some(uid), |_, _| None);
        assert_eq!(pay::trash(&g), g.runner.credits + n);
    }
}

#[test]
fn analyzer_and_sahasrara_are_program_only_and_kit_changes_only_first_encounter() {
    let mut g = game("rielle_kit_peddler_transhuman");
    let analyzer = rig(&mut g, "ice_analyzer");
    rig(&mut g, "sahasrara");
    let wall = rez(&mut g, "ice_wall", "rd");
    assert_eq!(piece(&g, analyzer).credits, 1);
    g.runner.credits = 0;
    assert_eq!(pay::install(&g, id("corroder").unwrap()), 3);
    assert_eq!(pay::install(&g, id("monolith").unwrap()), 0);
    for first in [true, false] {
        approach(&mut g, "rd");
        drive(&mut g, |g| at(g, Window::EncounterIce), |_, _| None);
        assert_eq!(g.ice_has_type(piece(&g, wall), "code gate"), first);
        pass(&mut g);
    }
}

#[test]
fn laundry_and_chakana_leave_the_bonus_after_the_source_sees_a_score() {
    let mut g = setup();
    let virus = rig(&mut g, "chakana");
    let source = rig(&mut g, "the_source");
    let agenda = add(&mut g, "hostile_takeover");
    let base = piece(&g, agenda).id.card().advancement.unwrap();
    for _ in 0..2 {
        approach(&mut g, "rd");
        pass(&mut g);
    }
    assert_eq!(g.requirement(piece(&g, agenda)), base + 1);
    cast(&mut g, "dirty_laundry");
    drive(&mut g, done, |_, m| site(m, "rd"));
    assert_eq!(g.runner.credits, 33);
    assert_eq!(piece(&g, virus).virus, 3);
    assert_eq!(g.requirement(piece(&g, agenda)), base + 2);
    assert_eq!(g.steal_fee(piece(&g, agenda)), 3);
    g.trigger_on(source, Event::Scored, Some(agenda)).unwrap();
    settle(&mut g);
    assert!(has(&g.runner.discard, source));
    assert_eq!(g.requirement(piece(&g, agenda)), base + 1);
}

#[test]
fn escher_keeps_rez_state_and_exploratory_romp_removes_only_three_advancements() {
    let mut g = setup();
    let wall = put(&mut g, "ice_wall", "rd");
    let outer = rez(&mut g, "ice_wall", "archives");
    cast(&mut g, "escher");
    let mut swapped = false;
    drive(&mut g, done, |g, m| {
        if swapped {
            return skip(m);
        }
        if let Some(a) = target(g, m, wall) {
            return Some(a);
        }
        if let Some(a) = target(g, m, outer) {
            swapped = true;
            return Some(a);
        }
        None
    });
    assert!(has(&g.server("rd").unwrap().ice, outer));
    assert!(piece(&g, outer).rezzed);
    assert!(has(&g.server("archives").unwrap().ice, wall));
    g.piece_mut(wall).unwrap().advancement = 5;
    cast(&mut g, "exploratory_romp");
    drive(&mut g, done, |g, m| {
        site(m, "archives")
            .or_else(|| (g.side == Runner).then(|| target(g, m, wall)).flatten())
            .or_else(|| amount(g, m, 3))
    });
    assert_eq!(piece(&g, wall).advancement, 2);
}
