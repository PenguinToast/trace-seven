use super::*;

fn unchanged_inventory_after_shuffle(b: &Board, hand: &[Uid], deck: &[Uid]) {
    let c = &b.game.corp;
    assert_eq!(ids(&c.hand), hand);
    let mut shuffled = ids(&c.deck);
    assert_ne!(shuffled, deck);
    shuffled.sort_unstable();
    let mut initial = deck.to_vec();
    initial.sort_unstable();
    assert_eq!(shuffled, initial);
}

#[test]
fn a_failed_search_still_spends_costs_and_shuffles_without_a_public_reveal() {
    for (print, clicks, credits, trash) in [
        ("gaslight", 0, 0, true),
        ("tech_startup", 0, 0, true),
        ("executive_boot_camp", 0, 1, true),
        ("executive_search_firm", 1, 0, false),
        ("levy_university", 1, 1, false),
        ("lily_lockwell", 1, 0, false),
        ("mumbad_city_hall", 1, 0, false),
        ("shannon_claire", 0, 0, true),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        b.game.runner.tags = 1;
        b.game.corp.credits = 20;
        top(&mut b, "director_haas");
        top(&mut b, "mumba_temple");
        let hand = ids(&b.game.corp.hand);
        let deck = ids(&b.game.corp.deck);
        act(&mut b, Corp);
        match print {
            "gaslight" | "tech_startup" => {
                turn_start(&mut b, Corp);
                answer(&mut b, root, true);
            }
            "shannon_claire" => {
                ability(&mut b, root, 1);
                if b.game.actions().contains(&Action::Answer(true)) {
                    answer(&mut b, root, true);
                }
            }
            _ => activate(&mut b, root),
        }
        question(&mut b, root);
        assert!(deck.iter().any(|&uid| offered(&b, uid)), "{print}");
        decline(&mut b, root);
        assert!(
            b.game
                .activity()
                .events
                .iter()
                .all(|e| !matches!(e.fact, Occurrence::Reveal { .. }))
        );
        let c = &b.game.corp;
        assert_eq!(has(&c.discard, root), trash, "{print}");
        assert_eq!(installed(&b, root), !trash);
        assert_eq!((c.credits, c.clicks), (20 - credits, 3 - clicks));
        assert_eq!(b.game.runner.tags, u16::from(print != "lily_lockwell"));
        unchanged_inventory_after_shuffle(&b, &hand, &deck);
    }
}

#[test]
fn removing_the_asset_can_return_no_cards_without_exposing_archives() {
    for print in ["jackson_howard", "spin_doctor", "moon_pool"] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        let agenda = archived(&mut b, "hostile_takeover");
        let deck = ids(&b.game.corp.deck);
        let hand = ids(&b.game.corp.hand);
        act(&mut b, Corp);
        b.game.corp.clicks = 1;
        ability(&mut b, root, usize::from(print == "jackson_howard"));
        if print == "moon_pool" {
            decline(&mut b, root);
        }
        decline(&mut b, root);
        assert!(has(&b.game.corp.removed, root), "{print}");
        assert!(has(&b.game.corp.discard, agenda));
        assert!(!piece(&b, agenda).faceup);
        unchanged_inventory_after_shuffle(&b, &hand, &deck);
    }
}

#[test]
fn declining_a_second_discounted_rez_does_not_refund_the_forfeit() {
    let mut b = table();
    let root = live(&mut b, "quarantine_system", "new");
    let center = live(&mut b, "awakening_center", "rd");
    let address = format!("host/{}", b.game.uid(center));
    let first = install(&mut b, "eli_1_0", &address);
    let second = install(&mut b, "ice_wall", "hq");
    hold_agendas(&mut b, "hostile_takeover", 1, 0);
    let agenda = b.game.corp.scored[0].uid;
    act(&mut b, Corp);
    activate(&mut b, root);
    if offered(&b, agenda) {
        select(&mut b, root, agenda);
    }
    select(&mut b, root, first);
    decline(&mut b, root);
    assert!(!has(&b.game.corp.scored, agenda));
    assert!(piece(&b, first).rezzed);
    assert!(!piece(&b, second).rezzed);
    assert_eq!(b.game.corp.credits, 4);
}

#[test]
fn plutus_can_pay_with_three_faceup_hq_cards_despite_a_forfeitable_agenda() {
    let mut b = table();
    let root = install(&mut b, "plutus", "new");
    hold_agendas(&mut b, "hostile_takeover", 1, 0);
    let agenda = b.game.corp.scored[0].uid;
    let payments = ids(&b.game.corp.hand[..3]);
    b.game.corp.credits = 20;
    act(&mut b, Corp);
    rez(&mut b, root);
    assert!(b.game.actions().contains(&Action::Answer(true)));
    answer(&mut b, root, false);
    for &uid in &payments {
        select(&mut b, root, uid);
    }
    assert!(piece(&b, root).rezzed);
    assert!(has(&b.game.corp.scored, agenda));
    assert!(
        payments
            .iter()
            .all(|&uid| has(&b.game.corp.discard, uid) && piece(&b, uid).faceup)
    );
    assert_eq!(
        b.game.corp.credits,
        20 - piece(&b, root).id.card().cost.unwrap()
    );
}

#[test]
fn wall_to_wall_can_stop_after_the_credit_gain_without_drawing_or_returning() {
    let mut b = table();
    let root = live(&mut b, "wall_to_wall", "new");
    let first = b.game.corp.deck[0].uid;
    turn_start(&mut b, Corp);
    b.choose(|a| a["mode"] == "gain");
    b.choose(|a| a["mode"] == "done");
    assert_eq!(b.game.corp.credits, 6);
    assert_eq!(b.game.corp.deck[0].uid, first);
    assert!(installed(&b, root));
}
