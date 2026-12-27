use super::*;

// redCorp:208
#[test]
fn the_runner_pays_to_remove_the_informants_host_and_loses_the_extra_tag() {
    let mut b = corp();
    let workshop = install(&mut b, "personal_workshop", "");
    let kati = install(&mut b, "kati_jones", "");
    install(&mut b, "professional_contacts", "");
    let informer = play(&mut b, "mca_informant");
    complete(&mut b, &[Card(kati)]);
    assert_eq!(b.game.effective_tags(), 1);
    as_runner(&mut b);
    activate(&mut b, informer);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, kati));
    assert!(installed(&b, workshop));
    assert_eq!(b.game.effective_tags(), 0);
}

// redCorp:224
#[test]
fn austerity_and_shortage_grant_clicks_then_clyde_mills_the_top_card() {
    ruling!(
        [266],
        "Austerity and Load Testing drain clicks, shortages can be refused and Clyde takes the stack top"
    );
    let mut b = corp();
    let policy = live(&mut b, "mca_austerity_policy", "new");
    let clyde = live(&mut b, "clyde_van_rite", "new");
    b.game.corp.credits = 30;
    edit(&mut b, policy).power = 2;
    finish(&mut b);
    ability(&mut b, policy, 0);
    play(&mut b, "load_testing");
    finish(&mut b);
    assert_eq!(b.game.runner.start_loss, 2);
    assert_eq!(piece(&b, policy).power, 3);
    let before = b.game.corp.clicks;
    ability(&mut b, policy, 1);
    finish(&mut b);
    assert_eq!(b.game.corp.clicks, before + 3);
    let before = b.game.corp.clicks;
    play(&mut b, "o_shortage");
    complete(&mut b, &[Answer(false), Branch(false)]);
    // The full play command additionally costs a click.
    assert_eq!(b.game.corp.clicks + 1, before + 2);
    let top = b.game.runner.deck[0].uid;
    b.game.trigger(clyde, Event::TurnStarted).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, top));
}

// redCorp:245
#[test]
fn warroid_triggers_on_removal_and_reporting_pays_both_sides_after_one_surrender() {
    ruling!(
        [258],
        "Warroid triggers on its own removal and Reporting pays each side for remaining and surrendered cards"
    );
    let mut b = corp();
    let root = live(&mut b, "warroid_tracker", "hq");
    let access = install(&mut b, "access_to_globalsec", "");
    let casts = install(&mut b, "daily_casts", "");
    let kati = install(&mut b, "kati_jones", "");
    let chip = install(&mut b, "clone_chip", "");
    b.game.trash_corp_group(Runner, vec![root], false).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(casts), Card(chip)]);
    assert_eq!(b.game.rig.len(), 2);
    assert!(installed(&b, access) && installed(&b, kati));
    assert!(has(&b.game.runner.discard, casts) && has(&b.game.runner.discard, chip));
    let q = b.game.rig[0].uid;
    let corp = b.game.corp.credits;
    let runner = b.game.runner.credits;
    play(&mut b, "biased_reporting");
    choose_action(
        &mut b,
        Action::CorpChoice(crate::corp_extra::orders::Choice::Type(
            crate::Kind::Resource,
        )),
    );
    complete(&mut b, &[Card(q), Branch(false), Answer(false)]);
    assert_eq!(b.game.runner.credits, runner + 1);
    assert_eq!(
        b.game.corp.credits,
        corp - face_cost("biased_reporting") + 2
    );
    assert_eq!(b.game.rig.len(), 1);
}

// redCorp:274
#[test]
fn work_crew_installs_after_the_operation_and_advancing_the_public_host_pays() {
    let mut b = corp();
    let crew = live(&mut b, "bioroid_work_crew", "new");
    let host = install(&mut b, "hostile_takeover", "new");
    install(&mut b, "hostile_takeover", "new");
    let wall = hand(&mut b, "ice_wall");
    play(&mut b, "transparency_initiative");
    until(&mut b, &[Card(host)], |b| {
        b.offers()
            .iter()
            .any(|r| r["kind"] == "ability" && r["card"] == b.game.uid(crew))
    });
    activate(&mut b, crew);
    complete(&mut b, &[Card(wall), Site("rd")]);
    assert_eq!(site(&b, wall), "rd");
    assert!(b.game.corp_has_type(piece(&b, host), "public"));
    let money = b.game.corp.credits;
    b.game.complete_advance(host).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, money + 1);
}

// redCorp:288
#[test]
fn current_prices_the_play_then_credit_and_tag_listeners_fire_once() {
    let mut b = corp();
    live(&mut b, "cpc_generator", "new");
    live(&mut b, "net_analytics", "new");
    b.game.corp.credits = 20;
    play(&mut b, "rolling_brownout");
    finish(&mut b);
    let alpha = hand(&mut b, "threat_level_alpha");
    assert!(b.game.actions().contains(&Action::Play {
        uid: alpha,
        cost: face_cost("threat_level_alpha") + 1
    }));
    b.game.runner.tags = 3;
    play_copy(&mut b, alpha);
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.tags, 6);
    let money = b.game.corp.credits;
    as_runner(&mut b);
    for _ in 0..2 {
        choose_action(&mut b, Action::Credit);
        complete(&mut b, &[]);
    }
    assert_eq!(b.game.corp.credits, money + 1);
    let count = b.game.corp.hand.len();
    b.game.remove_tags_by(Runner, 2).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(true), Answer(true)]);
    assert_eq!(b.game.corp.hand.len(), count + 1);
}

// redCorp:400
#[test]
fn ultraviolet_installs_after_drawing_hunter_seeker_trashes_and_ipo_ends_actions() {
    let mut b = table();
    let op = hand(&mut b, "ultraviolet_clearance");
    let wall = hand(&mut b, "ice_wall");
    b.game.corp.credits = 20;
    start(&mut b);
    play_copy(&mut b, op);
    complete(&mut b, &[Card(wall), Site("rd")]);
    assert_eq!(site(&b, wall), "rd");
    b.game.corp.clicks = 3;
    b.game.stolen_last_turn = true;
    let victim = install(&mut b, "daily_casts", "");
    play(&mut b, "hunter_seeker");
    complete(&mut b, &[Card(victim)]);
    assert!(has(&b.game.runner.discard, victim));
    let money = b.game.corp.credits;
    play(&mut b, "ipo");
    assert_eq!(b.game.corp.credits, money + 13 - face_cost("ipo"));
    assert!(b.game.corp.clicks == 0 || b.game.active != Corp);
}

// redCorp:420
#[test]
fn shipment_requires_a_previous_turn_and_commercialization_counts_runner_advancements() {
    ruling!(
        [244, 248],
        "Shipment needs a previous Runner turn; advances on Runner cards also contribute to commercialization"
    );
    let mut b = corp();
    let op = hand(&mut b, "shipment_from_tennin");
    let target = install(&mut b, "daily_casts", "");
    b.game.turn = 1;
    assert!(!playable(&b, op));
    b.game.turn = 2;
    play_copy(&mut b, op);
    complete(&mut b, &[Card(target)]);
    assert_eq!(piece(&b, target).advancement, 2);
    let cash = b.game.corp.credits;
    play(&mut b, "mass_commercialization");
    complete(&mut b, &[]);
    assert_eq!(
        b.game.corp.credits,
        cash + 2 - face_cost("mass_commercialization")
    );
}

// redCorp:443
#[test]
fn fall_guy_cannot_interrupt_a_trash_cost_to_prevent_financial_collapse() {
    ruling!(
        [88],
        "Fall Guy cannot interrupt a trash cost paid to prevent Financial Collapse"
    );
    let mut b = table();
    let cost = install(&mut b, "daily_casts", "");
    let guard = install(&mut b, "fall_guy", "");
    let op = hand(&mut b, "financial_collapse");
    b.game.runner.credits = 7;
    start(&mut b);
    play_copy(&mut b, op);
    choose_action(&mut b, Action::Select(cost));
    assert!(has(&b.game.runner.discard, cost));
    finish(&mut b);
    assert!(installed(&b, guard));
    assert_eq!(b.game.runner.credits, 7);
}

// redCorp:456
#[test]
fn sync_reverse_offers_both_free_and_full_price_trash_when_funded() {
    for price in [0, 2] {
        let mut b = table();
        let corp = identity(&mut b, "sync_everything_everywhere");
        let target = install(&mut b, "daily_casts", "");
        b.game.runner.tags = 1;
        edit(&mut b, corp).face = 1;
        b.game.corp.credits = price;
        start(&mut b);
        let uid = b.game.uid(target);
        b.choose(|r| r["kind"] == "trash-resource" && r["card"] == uid && r["creditCost"] == price);
        assert!(has(&b.game.runner.discard, target));
        assert_eq!(b.game.corp.credits, 0);
    }
}
