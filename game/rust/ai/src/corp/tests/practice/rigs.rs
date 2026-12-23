use super::*;

#[test]
fn batch_storage_installs_income_before_bringing_the_breaker_online_at_the_wall() {
    let mut t = runner(Some(MAGDALENE));
    let host = t.rig("madani");
    t.rig("dzmz_optimizer");
    t.live("palisade", "rd");
    let gauss = t.add("gauss");
    let income = t.add("coalescence");
    add(&mut t, "pinhole_threading", 2);
    t.opponent = pool(&[("palisade", 3), ("hedge_fund", 3)]);
    assert_eq!(action(&t).card, t.handle(gauss));
    t.game.runner.credits = 4;
    assert_eq!(action(&t).ability_mode, Some("host"));
    use_mode(&mut t, host, Some("host"));
    assert_eq!(
        t.game
            .hosted
            .iter()
            .filter(|p| p.host == Some(host))
            .count(),
        2
    );
    assert_eq!(action(&t).ability_mode, Some("install"));
    use_mode(&mut t, host, Some("install"));
    assert!(t.game.rig.iter().any(|p| p.uid == income));
    assert!(
        t.game
            .hosted
            .iter()
            .any(|p| p.uid == gauss && p.host == Some(host))
    );
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    assert!(!seat.rig().any(|p| p.id == id("gauss").ok()));

    t.game.serial += 2;
    t.game.runner.credits = 2;
    let menu = t.observe();
    assert!(
        menu.rig
            .iter()
            .any(|p| p.stored.iter().any(|(key, _)| key.name() == "gauss"))
    );
    t.game.side = Corp;
    let other = t.game.observe(Corp, &[]).unwrap();
    assert!(other.rig.iter().all(|p| p.stored.is_empty()));
    t.game.side = Runner;
    let prize = t.top("offworld_office");
    t.apply(Action::Run("rd".into()));
    settle(&mut t);
    assert!(t.game.rig.iter().any(|p| p.uid == gauss));
    assert!(stolen(&t, prize));
}

#[test]
fn an_installed_hosted_breaker_counts_for_khusyuk_and_survives_the_program_trade() {
    let mut t = runner(Some(MAGDALENE));
    t.opponent = pool(&[("hedge_fund", 3), ("offworld_office", 1)]);
    t.rig("dzmz_optimizer");
    t.rig("simulchip");
    t.rig("fermenter");
    let gauss = t.top("gauss");
    let host = t.add("muse");
    play(&mut t, host);
    assert_eq!(t.piece(gauss).host, Some(host));
    let v = t.observe();
    let seat = Seat::new(&v, &t.memory, t.context());
    assert!(
        seat.rig()
            .any(|p| p.uid == t.game.uid(gauss) && p.id == id("gauss").ok())
    );
    let prize = t.top("offworld_office");
    t.top("hedge_fund");
    t.top("hedge_fund");
    add(&mut t, "pinhole_threading", 2);
    let search = t.add("khusyuk");
    assert_eq!(action(&t).card, t.handle(search));
    play(&mut t, search);
    assert!(stolen(&t, prize));
    let spent = t.rig("coalescence");
    let trade = t.add("spec_work");
    play(&mut t, trade);
    assert!(t.game.runner.discard.iter().any(|p| p.uid == spent));
    assert_eq!(t.piece(gauss).host, Some(host));
    assert!(t.game.rig.iter().any(|p| p.uid == gauss));
}

#[test]
fn a_grip_filter_keeps_the_only_payoff_for_a_central_sweep() {
    let mut t = runner(Some(MAGDALENE));
    let spare = t.add("pinhole_threading");
    let payoff = t.add("deep_dive");
    let host = t.add("read_write_share");
    play(&mut t, host);
    assert!(
        t.game
            .hosted
            .iter()
            .any(|p| p.uid == spare && p.host == Some(host))
    );
    assert!(t.game.runner.hand.iter().any(|p| p.uid == payoff));
}

#[test]
fn the_fifth_click_funds_two_deep_dive_accesses_after_installing_a_stored_breaker() {
    let mut t = runner(None);
    let host = t.rig("madani");
    let mut answer = t.copy("gauss");
    answer.host = Some(host);
    answer.faceup = true;
    t.game.hosted.push(answer);
    t.live("palisade", "hq");
    t.add("hedge_fund");
    let first = t.top("offworld_office");
    let second = t.top("superconducting_hub");
    t.top("hedge_fund");
    t.add("deep_dive");
    t.add("dr_nuka_vrolyck");
    t.add("pinhole_threading");
    t.own = pool(&[
        ("deep_dive", 1),
        ("gauss", 1),
        ("madani", 1),
        ("dr_nuka_vrolyck", 1),
        ("pinhole_threading", 1),
    ]);
    t.opponent = pool(&[
        ("palisade", 1),
        ("hedge_fund", 3),
        ("offworld_office", 1),
        ("superconducting_hub", 1),
    ]);
    t.game.runner.clicks = 5;
    t.game.runner.credits = 2;
    assert_ne!(action(&t).kind, "run");
    t.game.runner.credits = 7;
    for _ in 0..3 {
        assert_eq!(respond(&mut t).kind, "run");
        settle(&mut t);
    }
    assert_eq!(t.game.runner.clicks, 2);
    assert_eq!(respond(&mut t).id, id("deep_dive").ok());
    settle(&mut t);
    assert!(stolen(&t, first) && stolen(&t, second));
    assert_eq!(t.game.runner.clicks, 0);
}

#[test]
fn the_central_sweep_payoff_outlasts_replaceable_income_at_discard() {
    let mut t = runner(None);
    t.opponent = safe();
    let dive = t.add("deep_dive");
    add(&mut t, "sure_gamble", 5);
    discard(&mut t);
    assert!(t.game.runner.hand.iter().any(|p| p.uid == dive));
    assert_eq!(t.game.runner.hand.len(), 5);
}
