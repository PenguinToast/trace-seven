//! Recycling decisions are projected onto specific physical copies. This
//! covers both forecast pricing and actual multi-step payment selection.
use super::office::{Office, pool};
use crate::Seat;
use trace7_rules::observation::PickPurpose;

fn discard(t: &mut Office, name: &str, faceup: bool) {
    let mut piece = t.copy(name);
    piece.faceup = faceup;
    t.game.corp.discard.push(piece);
}

#[test]
fn a_free_shuffle_refills_empty_rd_before_sacrificing_hq_cover() {
    use trace7_rules::{cards::ice::Pick, observation::Interaction};
    for (archives, left_in_rd, keep_hq) in [(true, 0, true), (false, 0, false), (false, 1, true)] {
        let mut t = Office::standard();
        t.live("sleipnir", "hq");
        t.game.corp.deck.truncate(left_in_rd);
        let cover = t.add("hedge_fund");
        if archives {
            discard(&mut t, "tyr", true);
        }
        for _ in 0..4 {
            t.add("sure_gamble");
        }
        let mut picked = false;
        super::secure::run_with(&mut t, "hq", |t| {
            let offer = t.step();
            if let Some(Interaction::IcePick(Pick::ShuffleIntoDeck)) = offer.interaction {
                assert_eq!(offer.pick_purpose, Some(PickPurpose::Recycle));
                picked = true;
            }
        });
        assert_eq!(picked, left_in_rd == 0);
        assert_eq!(t.game.corp.deck.len(), 1);
        assert_eq!(t.game.corp.hand.iter().any(|p| p.uid == cover), keep_hq);
        assert!(t.game.corp.discard.is_empty());
    }
}

#[test]
fn an_accelerator_needing_one_counter_uses_the_smallest_facedown_agenda_first() {
    let mut t = Office::standard();
    let target = t.put("false_lead", "new");
    t.game.piece_mut(target).unwrap().advancement = 2;
    discard(&mut t, "greenmail", true);
    discard(&mut t, "offworld_office", false);
    discard(&mut t, "send_a_message", false);
    t.add("greenmail");
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let p = x.recycling_plan(v.servers.iter().flat_map(|s| &s.root).next().unwrap(), 2);
    assert_eq!(
        p.from_archives
            .iter()
            .map(|p| p.id.unwrap().name())
            .collect::<Vec<_>>(),
        ["offworld_office"]
    );
    assert!(p.from_hand.is_empty());
}

#[test]
fn the_target_cannot_pay_for_itself_and_kingmaking_keeps_a_reveal_in_hq() {
    let mut t = Office::standard();
    for name in ["kingmaking", "false_lead", "offworld_office", "greenmail"] {
        t.add(name);
    }
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let target = v
        .hand
        .iter()
        .find(|p| p.id.unwrap().name() == "kingmaking")
        .unwrap();
    let p = x.recycling_plan(target, 2);
    assert_eq!(p.from_hand.len(), 2);
    assert!(
        p.from_hand
            .iter()
            .any(|p| p.id.unwrap().name() == "offworld_office")
    );
    assert!(p.from_hand.iter().all(|p| p.uid != target.uid));
}

#[test]
fn the_more_guarded_pile_keeps_the_deciding_prize_after_accounting_for_extra_accesses() {
    for guard in [Some("hq"), Some("rd"), None] {
        let mut t = Office::new();
        t.game.corp.deck.truncate(3);
        let scored = t.copy("send_a_message");
        t.game.runner.points = 3;
        t.game.runner.scored.push(scored);
        if let Some(server) = guard {
            t.live("palisade", server);
        }
        let target = t.put("false_lead", "new");
        t.game.piece_mut(target).unwrap().advancement = 2;
        t.add("send_a_message");
        t.add("greenmail");
        for _ in 0..3 {
            t.add("hedge_fund");
        }
        t.add("sure_gamble");
        for event in ["eye_for_an_eye", "trick_shot"] {
            t.opponent = pool(&[(event, 3)]);
            let v = t.observe();
            let x = Seat::new(&v, &t.memory, t.context());
            let p = x.recycling_plan(v.servers.iter().flat_map(|s| &s.root).next().unwrap(), 2);
            let hide = guard == Some("rd") || (guard.is_none() && event == "eye_for_an_eye");
            assert_eq!(
                p.from_hand
                    .iter()
                    .map(|p| p.id.unwrap().name())
                    .collect::<Vec<_>>(),
                [if hide { "send_a_message" } else { "greenmail" }],
                "{guard:?} {event}"
            );
        }
    }
}

#[test]
fn both_payment_questions_agree_and_leave_no_excess_facedown_agenda() {
    for waiting in 0..=2 {
        let mut t = Office::standard();
        let target = t.put("see_how_they_run", "new");
        t.live("moon_pool", "new");
        t.add("false_lead");
        t.add("fujii_asset_retrieval");
        discard(&mut t, "false_lead", true);
        for _ in 0..waiting {
            discard(&mut t, "fujii_asset_retrieval", false);
        }
        t.choose(|a| a.kind == "ability" && a.id.is_some_and(|i| i.name() == "moon_pool"));
        t.settle();
        assert_eq!(t.piece(target).advancement, 2, "{waiting}");
        assert_eq!(t.game.corp.hand.len(), waiting);
        assert_eq!(t.game.corp.discard.len(), 1);
    }
}

#[test]
fn a_held_score_award_must_survive_the_advancement_payment() {
    for (copies, score, wins) in [(1, 4, false), (2, 2, false), (2, 4, true)] {
        let mut t = Office::standard();
        t.game.goal = 7;
        t.game.corp.points = score;
        t.game.corp.credits = 12;
        t.live("moon_pool", "new");
        if wins {
            // The first installed agenda isn't the recipient of this
            // payment. Its award must not govern which cards we shuffle.
            t.put("government_takeover", "new");
        }
        t.add("kingmaking");
        t.add("oracle_thinktank");
        for _ in 0..copies {
            t.add("let_them_dream");
        }
        let view = t.observe();
        let seat = Seat::new(&view, &t.memory, t.context());
        let best = seat.fast_score().expect("funded two-counter placement");
        assert_eq!(best.wins, wins);
        if copies == 1 {
            // Recycling the potential award can enable the score, but
            // finding that same card on the optional draw is uncertain.
            assert_eq!(best.quality.0, 2);
            continue;
        }
        assert_eq!(best.quality.0, 3);
        assert_eq!(t.act().id, trace7_rules::id("kingmaking").ok());
        for _ in 0..8 {
            if t.game.corp.points > score {
                break;
            }
            t.act();
        }
        assert_eq!(t.game.corp.points, score + 3);
        assert!(
            t.game
                .corp
                .scored
                .iter()
                .any(|p| p.id.name() == "oracle_thinktank")
        );
        assert_eq!(t.game.winner.is_some(), wins);
    }
}

#[test]
fn an_hq_shuffle_hides_the_winning_steal_without_recovering_it_or_spending_cover() {
    for (target, points, credits, hide) in [
        ("hq", 4, 4, true),
        ("hq", 4, 3, false),
        ("rd", 4, 4, false),
        ("hq", 2, 4, false),
    ] {
        let mut t = Office::standard();
        t.live("next_sapphire", target);
        t.live("next_bronze", "archives");
        t.game.runner.points = points;
        t.game.runner.credits = credits;
        let prize = t.add("napd_contract");
        let cover = t.add("hedge_fund");
        discard(&mut t, "napd_contract", true);
        let mut checked = false;
        super::secure::run_with(&mut t, target, |t| {
            let menu = t.observe();
            let has_hq_pick = menu.offers.iter().any(|a| {
                a.kind == "select" && menu.hand.iter().any(|p| a.card.as_ref() == Some(&p.uid))
            });
            let pick = t.step();
            if has_hq_pick {
                checked = true;
                if pick.kind == "select" {
                    assert!(!pick.unselect);
                    assert_eq!(pick.id.unwrap().name(), "napd_contract");
                } else {
                    assert_eq!(t.game.corp.deck.iter().any(|p| p.uid == prize), hide);
                    assert!(t.game.corp.hand.iter().any(|p| p.uid == cover));
                    assert_eq!(t.game.corp.discard.len(), 1);
                }
            }
        });
        assert!(checked);
        assert_eq!(t.game.corp.deck.iter().any(|p| p.uid == prize), hide);
    }
}

#[test]
fn an_hq_shuffle_counts_remaining_steals_and_only_their_net_points() {
    for (limited, taxed, hide) in [(false, false, 1), (true, false, 0), (false, true, 0)] {
        let mut t = Office::standard();
        if limited {
            t.identity("haarpsichord_studios_entertainment_unleashed");
        }
        if taxed {
            t.live("the_board", "new");
        }
        t.live("next_sapphire", "hq");
        t.live("next_bronze", "archives");
        t.rig("docklands_pass");
        t.game.runner.points = 3;
        let prizes = [t.add("project_vitruvius"), t.add("project_vitruvius")];
        let cover = t.add("hedge_fund");
        super::secure::run(&mut t, "hq");
        assert_eq!(
            t.game
                .corp
                .deck
                .iter()
                .filter(|p| prizes.contains(&p.uid))
                .count(),
            hide,
            "limited={limited} taxed={taxed}"
        );
        assert!(t.game.corp.hand.iter().any(|p| p.uid == cover));
    }
}
