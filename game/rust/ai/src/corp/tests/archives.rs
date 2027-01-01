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

#[test]
fn protect_the_tag_plan_from_the_return_to_rd_and_the_next_start_payment() {
    use trace7_rules::id;
    let mut t = Office::standard();
    let trap = t.add("byte");
    let spare = t.add("cohort_guidance_program");
    let op = t.add("mindscaping");
    let prize = t.top("longevity_serum");
    let tags = t.top("oppo_research");
    t.game.corp.credits = 12;
    let handle = t.handle(op);
    t.choose(|o| o.card == handle);
    t.settle();
    assert_eq!(t.game.corp.deck[0].uid, spare);
    assert!(t.in_hq(tags) && t.in_hq(prize) && t.in_hq(trap));
    let expendable = t.add("phat_gioan_baotixita");
    let outlet = t.put("cohort_guidance_program", "new");
    let bank = t.game.corp.credits;
    start(&mut t);
    assert!(t.piece(outlet).rezzed);
    assert_eq!(t.game.corp.credits, bank + 1);
    assert!(t.in_hq(tags) && t.in_hq(prize));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == expendable));
    assert!(
        t.game
            .corp
            .hand
            .iter()
            .any(|p| Some(p.id) == id("cohort_guidance_program").ok())
    );
}

#[test]
fn protect_the_tag_payoff_before_spreading_assets_for_a_bluff() {
    use super::office::pool;
    let mut t = Office::standard();
    t.own = pool(&[
        ("oppo_research", 2),
        ("end_of_the_line", 2),
        ("petty_cash", 2),
        ("cohort_guidance_program", 3),
        ("bladderwort", 2),
        ("byte", 1),
        ("longevity_serum", 1),
        ("diviner", 1),
    ]);
    // Hansei Review and Mindscaping net seven. The extra two credits
    // from Archives reach the reserve for drawing with an exposed agenda.
    t.game.corp.credits = 12;
    t.game.turn = 2;
    t.game.corp.clicks = 3;
    t.put("diviner", "rd");
    t.add("oppo_research");
    let outlet = t.add("cohort_guidance_program");
    t.add("longevity_serum");
    t.add("byte");
    t.top("bladderwort");
    t.top("phat_gioan_baotixita");
    let cash = t.copy("petty_cash");
    let uid = cash.uid;
    t.game.corp.discard.push(cash);
    let first = t.handle(uid);
    assert_eq!(t.act().card, first);
    assert_eq!(t.game.corp.credits, 14);
    assert_eq!(t.game.corp.clicks, 3);
    assert_eq!(t.act().kind, "draw");
    assert_eq!(t.act().kind, "draw");
    let handle = t.handle(outlet);
    let install = t.act();
    assert_eq!(install.card, handle);
    assert_eq!(install.server.as_deref(), Some("new"));
}

#[test]
fn a_won_bid_can_force_a_live_damaging_encounter_on_another_server() {
    use trace7_rules::{
        Action,
        Side::{Corp, Runner},
    };
    let mut t = Office::standard();
    t.live("konjin", "hq");
    let other = t.live("diviner", "rd");
    t.add("sure_gamble");
    t.game.active = Runner;
    t.game.side = Runner;
    t.apply(Action::Run("hq".into()));
    for _ in 0..40 {
        let actions = t.game.actions();
        if actions.contains(&Action::Select(other)) {
            let selected = t.step();
            assert_eq!(selected.card, t.handle(other));
            assert!(t.game.run.as_ref().unwrap().forced_encounter());
            return;
        }
        let bid = Action::Bid(if t.game.side == Corp { 1 } else { 0 });
        t.apply(if actions.contains(&bid) {
            bid
        } else {
            Action::Continue
        });
    }
    panic!("the two bids never offered the rezzed layer");
}

#[test]
fn terminal_tags_leave_the_earlier_click_for_funding() {
    let mut t = Office::standard();
    t.game.last_runner.trashed_corp = true;
    t.game.corp.clicks = 2;
    t.game.corp.credits = 8;
    t.add("hedge_fund");
    let source = t.add("oppo_research");
    let handle = t.handle(source);
    assert!(t.observe().offers.iter().any(|a| a.card == handle));
    assert_ne!(t.act().card, handle);
    assert_eq!(t.game.corp.clicks, 1);
    assert_eq!(t.act().card, handle);
    assert_eq!(t.game.runner.tags, 2);
}
