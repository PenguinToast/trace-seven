//! Run access, score timing and successive action costs.
use super::*;

// Early:430
#[test]
fn the_run_tax_is_added_before_flooring_a_negative_rez_price() {
    ruling!(tread_lightly);
    let mut b = fixture(Runner);
    let ice = install(&mut b, "asteroid_belt", "hq");
    edit(&mut b, ice).advancement = 4;
    b.game.corp.credits = 0;
    cast(&mut b, "tread_lightly", &[Site("hq"), Kind("rez")]);
    assert!(piece(&b, ice).rezzed);
    assert_eq!(b.game.corp.credits, 0);
}

// Early:439
#[test]
fn install_order_determines_whether_the_third_counter_derezzes_the_host() {
    ruling!(cookbook);
    ruling!(tranquilizer);
    for cook_first in [true, false] {
        let mut b = fixture(Runner);
        let host = live(&mut b, "palisade", "hq");
        let book = put(&mut b, "cookbook");
        let program = hand(&mut b, "tranquilizer");
        edit(&mut b, program).virus = 1;
        begin_install(&mut b, program);
        complete(
            &mut b,
            &[
                Card(if cook_first { book } else { program }),
                Card(host),
                Answer(true),
            ],
        );
        assert_eq!(piece(&b, program).virus, 3);
        assert_eq!(!piece(&b, host).rezzed, cook_first);
    }
}

// Early:480
#[test]
fn a_companion_installed_in_response_to_a_score_or_steal_misses_the_trigger() {
    ruling!(mystic_maemi_pantograph);
    for score in [true, false] {
        let mut b = fixture(if score { Corp } else { Runner });
        let gear = put(&mut b, "pantograph");
        let companion = hand(&mut b, "mystic_maemi");
        let prize = agenda(&mut b, "offworld_office", "new");
        let remote = site(&b, prize);
        if score {
            exact(&mut b, Action::Score(prize));
        } else {
            complete(&mut b, &[]);
            b.run(&remote)
        }
        complete(
            &mut b,
            &[Card(gear), Card(companion), Access("steal"), Answer(true)],
        );
        assert!(installed(&b, companion));
        assert_eq!(piece(&b, companion).credits, 0);
    }
}

// Early:492
#[test]
fn jailbreak_waits_outside_the_heap_and_grants_both_bonuses_only_after_success() {
    ruling!(jailbreak);
    for suppressed in [false, true] {
        let mut b = fixture(Runner);
        deck(&mut b, "sure_gamble", 1);
        grip(&mut b, "hedge_fund", 2);
        if suppressed {
            live(&mut b, "crisium_grid", "hq");
        }
        let event = launch(&mut b, "jailbreak");
        let mut seen = 0;
        until(&mut b, &[Site("hq")], |b| {
            if let Some(uid) = b.game.accessed_card()
                && has(&b.game.corp.hand, uid)
            {
                assert!(has(&b.game.runner.resolving, event));
                assert!(b.game.runner.discard.is_empty());
                assert_eq!(b.game.runner.hand.len(), usize::from(!suppressed));
            }
            seen+=b.game.activity().events.iter().filter(|e|matches!(&e.fact,Occurrence::Accessed{card,..} if has(&b.game.corp.hand,card.uid))).count();
            done(b)
        });
        assert_eq!(seen, if suppressed { 1 } else { 2 });
        assert_eq!(b.game.runner.hand.len(), usize::from(!suppressed));
    }
}

// Early:514
#[test]
fn score_reactions_keep_the_original_remote_and_printed_points_survive_forfeit() {
    ruling!(neurospike);
    let mut b = fixture(Corp);
    let vault = live(&mut b, "malapert_data_vault", "new");
    let server = site(&b, vault);
    let prize = install(&mut b, "offworld_office", &server);
    edit(&mut b, prize).advancement = 4;
    let card = top(&mut b, "hedge_fund");
    exact(&mut b, Action::Score(prize));
    complete(&mut b, &[Card(vault), Card(card), Answer(true)]);
    assert!(has(&b.game.corp.hand, card));
    b.game.forfeit(prize).unwrap();
    settle(&mut b);
    grip(&mut b, "sure_gamble", 5);
    cast(&mut b, "neurospike", &[]);
    assert_eq!(b.game.runner.hand.len(), 3);
}

// Early:527
#[test]
fn the_tag_from_public_trail_triggers_reality_plus() {
    ruling!(public_trail);
    let mut b = fixture(Corp);
    identity(&mut b, "nbn_reality_plus");
    b.game.last_runner.successful.ensure_total(1);
    let op = cast(&mut b, "public_trail", &[Mode("credits"), Branch(true)]);
    assert_eq!(b.game.runner.tags, 1);
    assert_eq!(
        b.game.corp.credits,
        22 - piece(&b, op).id.card().cost.unwrap()
    );
}

// Early:535
#[test]
fn tagged_planogram_commits_both_effects_in_the_selected_order() {
    ruling!(predictive_planogram);
    for draw_first in [false, true] {
        let mut b = fixture(Corp);
        b.game.runner.tags = 1;
        deck(&mut b, "hedge_fund", 3);
        let op = launch(&mut b, "predictive_planogram");
        assert_eq!(b.game.actions().len(), 4);
        b.choose_index(if draw_first { 3 } else { 2 }, None);
        let events = &b.game.activity().events;
        let draw = events
            .iter()
            .position(|e| matches!(e.fact, Occurrence::Draw { side: Corp, .. }))
            .unwrap();
        let gain = events
            .iter()
            .position(|e| matches!(&e.fact,Occurrence::Credits(t)if t.delta==3))
            .unwrap();
        assert_eq!(draw < gain, draw_first);
        complete(&mut b, &[]);
        assert_eq!(b.game.corp.hand.len(), 3);
        assert_eq!(
            b.game.corp.credits,
            23 - piece(&b, op).id.card().cost.unwrap()
        );
    }
}

// Early:555
#[test]
fn whitespace_only_empties_the_credit_pool() {
    ruling!(penumbral_toolkit);
    let mut b = fixture(Runner);
    let bank = put(&mut b, "penumbral_toolkit");
    live(&mut b, "whitespace", "hq");
    complete(&mut b, &[]);
    b.game.runner.credits = 2;
    b.run("hq");
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(piece(&b, bank).credits, 4);
}
