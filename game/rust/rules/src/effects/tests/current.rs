//! A pool pin limits public names. It never freezes an older instruction or
//! restores a previously optional payment after the cost was committed.
use super::*;

#[test]
fn oracle_predictions_use_the_full_menu_after_a_restore() {
    use crate::Kind::*;

    let cases = [
        ("sure_gamble", Event),
        ("akamatsu_mem_chip", Hardware),
        ("imp", Program),
        ("kati_jones", Resource),
        ("sure_gamble", Agenda),
        ("sure_gamble", Asset),
        ("sure_gamble", Ice),
        ("sure_gamble", Operation),
        ("sure_gamble", Upgrade),
        ("sure_gamble", Identity),
    ];
    let pick = |kind| Action::Runner(runner::Choice::Type(kind));
    for pool in [5, crate::CURRENT_CARD_POOL] {
        for (name, prediction) in cases {
            let mut g = table();
            g.pool_version = pool;
            g.runner.credits = 30;
            let uid = install(&mut g, "oracle_may");
            let print = id(name).unwrap();
            let top = g.runner.deck[0].uid;
            g.runner.deck[0].id = print;
            let click = Action::Ability { uid, index: 0 };
            assert!(g.actions().contains(&click));
            g.apply(click).unwrap();
            let mut g = restore(&g);
            let trace7_cards::behavior::Decision::CardType { kinds, .. } =
                g.decision_for(uid, crate::Event::Activated).unwrap()
            else {
                panic!("expected Oracle May's prediction");
            };
            assert_eq!(kinds, cases.map(|(_, kind)| kind));
            assert_eq!(g.actions(), cases.map(|(_, kind)| pick(kind)));
            assert!(g.apply(Action::Runner(runner::Choice::Amount(0))).is_err());
            g.apply(pick(prediction)).unwrap();
            let correct = print.card().kind == prediction;
            assert_eq!(g.revealed, [print]);
            assert_eq!(g.runner.hand.iter().any(|p| p.uid == top), correct);
            assert_eq!(g.runner.discard.iter().any(|p| p.uid == top), !correct);
            assert_eq!(g.runner.credits, if correct { 32 } else { 30 });
            assert_eq!(g.runner.clicks, 3);
        }
    }
}

#[test]
fn discounted_installs_are_mandatory_only_when_there_is_a_legal_target() {
    for pool in [5, crate::CURRENT_CARD_POOL] {
        for name in ["modded", "credit_kiting"] {
            for able in [false, true] {
                let mut g = table();
                g.pool_version = pool;
                g.runner.credits = 30;
                let play = printed(&mut g, name);
                let card = &mut g.runner.hand[1];
                card.id = id(if able { "corroder" } else { "sure_gamble" }).unwrap();
                let target = card.uid;
                g.apply(Action::Run("archives".into())).unwrap();
                for _ in 0..100 {
                    if g.phase == Phase::Action && g.run.is_none() {
                        break;
                    }
                    g.apply(Action::Continue).unwrap();
                }
                assert!(g.actions().contains(&play));
                g.apply(play).unwrap();
                if able {
                    g = restore(&g);
                    let install = Action::Runner(runner::Choice::Pick(target));
                    assert_eq!(g.actions().as_slice(), std::slice::from_ref(&install));
                    g.apply(install).unwrap();
                }
                assert_eq!(g.runner.tags, u16::from(name == "credit_kiting"));
                assert_eq!(g.rig.iter().any(|p| p.uid == target), able);
                assert_eq!(g.runner.hand.iter().any(|p| p.uid == target), !able);
                assert_eq!(
                    g.runner.credits,
                    30 - id(name).unwrap().card().cost.unwrap()
                );
            }
        }
    }
}
