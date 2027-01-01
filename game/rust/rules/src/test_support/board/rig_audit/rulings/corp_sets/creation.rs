use super::*;

fn break_for_click(b: &mut Board) {
    let click = Action::Encounter(AccessChoice::ClickBreak(1));
    until(b, &[], |b| b.game.actions().contains(&click));
    exact(b, click);
    let sub = Action::Encounter(AccessChoice::Sub(0));
    if b.game.actions().contains(&sub) {
        exact(b, sub);
    }
}

// creationCorp:7
#[test]
fn tyr_protects_the_end_the_run_row_and_research_only_derezzes_after_the_last_break() {
    let mut b = table();
    let ice = install(&mut b, "viktor_1_0", "rd");
    let hand = install(&mut b, "tyrs_hand", "rd");
    let research = cast(&mut b, "bioroid_efficiency_research", &[Card(ice)]);
    assert_eq!(piece(&b, research).host, Some(ice));
    encounter(&mut b, "rd");
    run::select(&mut b.game, ice, trace7_cards::ice::BreakLimit::Fixed(2)).unwrap();
    let sub = Action::Encounter(AccessChoice::Sub(0));
    exact(&mut b, sub);
    let last = Action::Encounter(AccessChoice::Sub(1));
    if b.game.actions().contains(&last) {
        exact(&mut b, last)
    }
    guard(&mut b, 1);
    assert!(has(&b.game.corp.discard, hand));
    let rows = &b.game.run.as_ref().unwrap().subs;
    assert!(rows[0].broken && !rows[1].broken);
    assert!(piece(&b, ice).rezzed);
    run::select(&mut b.game, ice, trace7_cards::ice::BreakLimit::Fixed(1)).unwrap();
    let last = Action::Encounter(AccessChoice::Sub(1));
    if b.game.actions().contains(&last) {
        exact(&mut b, last);
    }
    settle(&mut b);
    assert!(!piece(&b, ice).rezzed);
    assert!(has(&b.game.corp.discard, research));
}

// creationCorp:26
#[test]
fn awakening_center_installs_unrezzed_then_rezzes_the_hosted_bioroid_and_cleans_up_on_end_the_run()
{
    let mut b = fixture(Runner);
    let center = live(&mut b, "awakening_center", "rd");
    let host = format!("host/{}", b.game.uid(center));
    let ice = install(&mut b, "viktor_1_0", &host);
    hand(&mut b, "sure_gamble");
    b.game.corp.credits = 0;
    assert_eq!(piece(&b, ice).host, Some(center));
    assert!(!piece(&b, ice).rezzed);
    action(&mut b, Runner);
    b.run("rd");
    until(&mut b, &[Card(ice), Branch(true), Answer(true)], |b| {
        piece(b, ice).rezzed
    });
    complete(&mut b, &[]);
    assert!(b.game.run.is_none() && !successful(&b, "rd"));
    assert!(has(&b.game.corp.discard, ice));
}

// creationCorp:45
#[test]
fn next_design_setup_stops_at_three_distinct_installations_then_fills_hq() {
    let mut b = table();
    let me = identity(&mut b, "next_design_guarding_the_net");
    grip(&mut b, "ice_wall", 4);
    deck(&mut b, "hedge_fund", 5);
    fire(
        &mut b,
        me,
        Event::Setup,
        &[Site("hq"), Site("rd"), Site("archives"), Print("ice_wall")],
    );
    assert_eq!(b.game.corp.hand.len(), 5);
    assert_eq!(
        b.game
            .servers
            .iter()
            .map(|s| s.ice.len())
            .collect::<Vec<_>>(),
        [1, 1, 1]
    );
}

// creationCorp:55
#[test]
fn levy_finds_ice_that_trashes_diagnostics_and_funds_alix_and_thomas_under_cerebral_imaging() {
    let mut b = table();
    let alix = live(&mut b, "alix_t4lb07", "new");
    let levy = live(&mut b, "levy_university", "new");
    let diagnostics = live(&mut b, "server_diagnostics", "new");
    let ice = top(&mut b, "ice_wall");
    identity(&mut b, "cerebral_imaging_infinite_frontiers");
    b.game.corp.clicks = 2;
    b.game.corp.credits = 4;
    use_card(&mut b, levy, &[Card(ice)]);
    install_hand(&mut b, ice, "rd");
    assert!(has(&b.game.corp.discard, diagnostics));
    assert_eq!(piece(&b, alix).power, 3);
    use_card(&mut b, alix, &[]);
    assert_eq!(b.game.hand_limit(Corp), 9);
    let thomas = live(&mut b, "thomas_haas", "new");
    edit(&mut b, thomas).advancement = 2;
    action(&mut b, Corp);
    use_card(&mut b, thomas, &[]);
    assert_eq!(b.game.hand_limit(Corp), 13);
}

// creationCorp:76
#[test]
fn arcology_closes_advancement_on_rez_director_scores_on_access_and_demo_needs_a_failed_run() {
    let mut b = table();
    let ai = install(&mut b, "haas_arcology_ai", "new");
    assert!(b.game.advanceable(piece(&b, ai)));
    edit(&mut b, ai).advancement = 2;
    rez(&mut b, ai, 0);
    assert!(!b.game.advanceable(piece(&b, ai)));
    b.game.serial += 1;
    b.game.corp.clicks = 1;
    use_card(&mut b, ai, &[]);
    assert_eq!(b.game.corp.clicks, 2);
    assert_eq!(piece(&b, ai).advancement, 1);
    let director = live(&mut b, "director_haas", "new");
    assert_eq!(b.game.corp_clicks(), 4);
    access(&mut b, director, &[Access("trash")]);
    assert_eq!(b.game.runner.points, 2);
    let op = hand(&mut b, "successful_demonstration");
    b.game.last_runner.successful.ensure_total(1);
    b.game.last_runner.attempted = true;
    assert!(!playable(&b, op));
    b.game.failed_run = Some(b.game.serial - 1);
    assert!(playable(&b, op));
}

// creationCorp:99
#[test]
fn tyr_does_not_refund_the_click_already_paid_to_break_the_first_viktor_row() {
    let mut b = fixture(Runner);
    live(&mut b, "viktor_1_0", "rd");
    let tyr = live(&mut b, "tyrs_hand", "rd");
    encounter(&mut b, "rd");
    let n = b.game.runner.clicks;
    break_for_click(&mut b);
    guard(&mut b, 0);
    assert!(has(&b.game.corp.discard, tyr));
    assert_eq!(b.game.runner.clicks, n - 1);
    assert!(!b.game.run.as_ref().unwrap().subs[0].broken);
}
