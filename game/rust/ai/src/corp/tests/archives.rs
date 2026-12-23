//! Start-of-turn choices through a live Corp/Runner priority window.
use super::{office::Office, turn_assets::start};

#[test]
fn optional_filter_keeps_room_for_a_mandatory_draw_at_low_deck_counts() {
    for (hand, deck, drawn) in [(5, 16, 1), (3, 16, 3), (3, 8, 1), (2, 8, 3), (0, 4, 1)] {
        let mut t = Office::standard();
        t.identity("au_co_the_gold_standard_in_clones");
        t.game.corp.identity.power = 2;
        for _ in 0..hand {
            t.add("hedge_fund");
        }
        while t.game.corp.deck.len() < deck {
            t.top("hedge_fund");
        }
        t.game.corp.deck.truncate(deck);
        start(&mut t);
        assert_eq!(
            t.game.corp.hand.len() - hand,
            drawn,
            "{hand} in HQ, {deck} in R&D"
        );
    }
}

#[test]
fn second_payout_rechecks_deck_space_after_first_payment() {
    let mut t = Office::standard();
    t.live("cohort_guidance_program", "new");
    t.live("cohort_guidance_program", "new");
    t.add("hedge_fund");
    t.game.corp.deck.truncate(3);
    let before = t.game.corp.credits;
    start(&mut t);
    assert_eq!(t.game.corp.credits, before + 2);
    assert_eq!(t.game.corp.deck.len(), 1);
}

#[test]
fn place_the_advancement_without_turning_a_recyclable_agenda_faceup() {
    let mut t = Office::standard();
    let target = t.put("see_how_they_run", "new");
    t.live("cohort_guidance_program", "new");
    let mut spare = t.copy("hedge_fund");
    let mut agenda = t.copy("false_lead");
    spare.faceup = false;
    agenda.faceup = false;
    let (s, a) = (spare.uid, agenda.uid);
    t.game.corp.discard.extend([spare, agenda]);
    start(&mut t);
    assert_eq!(t.piece(target).advancement, 1);
    assert!(t.piece(s).faceup);
    assert!(!t.piece(a).faceup);
}

#[test]
fn an_upkeep_payout_keeps_both_halves_of_a_finish_requiring_one_basic_credit() {
    let mut t = Office::standard();
    t.live("cohort_guidance_program", "new");
    t.game.corp.credits = 4;
    t.game.runner.tags = 1;
    for _ in 0..4 {
        t.add("sure_gamble");
    }
    let hit = t.add("mindscaping");
    let spend = t.add("end_of_the_line");
    start(&mut t);
    assert!(t.in_hq(hit));
    assert!(t.in_hq(spend));
}
