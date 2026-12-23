//! Identity-triggered disclosure on the live and restored transaction paths.
use super::*;
use trace7_rules::{cards::orders::modes::ModeId, corp_extra::orders::Choice::Mode};

fn descent(identity: &str, agendas: bool) -> Table {
    let mut hand = vec!["descent"];
    let mut discard = Vec::new();
    if agendas {
        hand.push("offworld_office");
        discard.push("send_a_message");
    }
    Table::position(json!({
        "id":"quoted", "target":{"kind":"points"}, "side":"corp", "clicks":4,
        "corp":{"identity":identity, "credits":30, "hand":hand, "discard":discard,
            "deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker", "credits":30,
            "hand":["overclock"], "deck":["cleaver", "sure_gamble"]}
    }))
}

// outcomesIdentities:68
#[test]
fn hyoubu_collects_for_the_expend_reveal_only_and_leaves_both_runner_cards_in_place() {
    let mut t = descent("hyoubu_institute_absolute_clarity", false);
    let g = t.game.trusted_game();
    let (ice, hyoubu) = (g.corp.hand[0].uid, g.corp.identity.uid);
    let (grip, stack) = (g.runner.hand[0].uid, g.runner.deck[0].uid);
    t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == ice));
    if t.game.menu(Corp) == [Action::Answer(false)] {
        t.apply(Action::Answer(false));
    }
    let g = t.game.trusted_game();
    assert_eq!(g.corp.credits, 30);
    assert!(g.corp.discard.iter().any(|p| p.uid == ice && p.faceup));
    for (pile, print) in [(ModeId::Grip, "overclock"), (ModeId::Stack, "cleaver")] {
        let start = t.frames.len();
        t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == hyoubu));
        t.step(Action::CorpChoice(Mode(pile)));
        assert_eq!(
            disclosures(&t.frames[start..], "corp", "reveal", print).len(),
            1
        );
    }
    let g = t.game.trusted_game();
    assert_eq!((g.corp.credits, g.corp.clicks), (30, 1));
    assert_eq!((g.runner.hand[0].uid, g.runner.deck[0].uid), (grip, stack));
}

// outcomesIdentities:86
#[test]
fn descent_reveals_both_agendas_before_nuvem_inspects_the_shuffled_deck() {
    let mut t = descent("nuvem_sa_law_of_the_land", true);
    let g = t.game.trusted_game();
    let (ice, drawn, before) = (g.corp.hand[0].uid, g.corp.deck[0].uid, g.corp.credits);
    let agendas = [g.corp.hand[1].uid, g.corp.discard[0].uid];
    t.choose(|a| matches!(a, Action::Ability { uid, .. } if *uid == ice));
    for target in agendas {
        t.step(Action::Select(target));
    }
    assert!(t.game.menu(Corp).contains(&Action::Answer(true)));
    let g = t.game.trusted_game();
    assert!(
        agendas
            .iter()
            .all(|&uid| g.corp.deck.iter().any(|p| p.uid == uid))
    );
    let inspected = g.corp.deck[0].uid;
    t.step(Action::Answer(true));
    let g = t.game.trusted_game();
    assert!(g.corp.hand.iter().any(|p| p.uid == drawn));
    assert!(g.corp.discard.iter().any(|p| p.uid == ice && p.faceup));
    assert!(g.corp.discard.iter().any(|p| p.uid == inspected));
    assert_eq!(g.corp.credits, before + 1);
    let shown = reveals(&t, "runner");
    assert_eq!(shown.len(), 3);
    for (i, print) in ["descent", "offworld_office", "send_a_message"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(shown[i]["ids"], json!([print]));
        assert_eq!(shown[i].get("from"), (i == 0).then_some(&json!("hand")));
    }
}

// outcomesIdentities:111
#[test]
fn muslihat_only_identifies_a_taken_run_event_or_icebreaker_to_the_corp() {
    for print in ["overclock", "cleaver", "buffer_drive"] {
        let mut t = placed(&[], |g| {
            g.runner.identity.id = id("muslihat_multifarious_marketeer").unwrap();
            g.runner.deck[0].id = id(print).unwrap();
        });
        let top = t.game.trusted_game().runner.deck[0].uid;
        let taken = print != "buffer_drive";
        if taken {
            decide(&mut t, true);
        }
        ready(&mut t, Runner);
        let g = t.game.trusted_game();
        assert_eq!(g.runner.hand.iter().any(|p| p.uid == top), taken, "{print}");
        assert_eq!(
            g.runner.deck.iter().any(|p| p.uid == top),
            !taken,
            "{print}"
        );
        for seat in ["corp", "public"] {
            assert_eq!(named(&t, seat, print), taken, "{print} {seat}");
            let shown = reveals(&t, seat);
            assert_eq!(shown.len(), usize::from(taken), "{print} {seat}");
            if taken {
                assert_eq!(shown[0]["ids"], json!([print]));
            }
        }
        assert!(named(&t, "runner", print));
    }
}
