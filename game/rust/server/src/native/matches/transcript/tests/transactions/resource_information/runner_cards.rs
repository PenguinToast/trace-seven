//! Exercise live and restored audience-specific logs with the physical payments.
use super::*;
use trace7_rules::runner::Choice;

fn messages(frames: &[Frame], seat: &str) -> Vec<Value> {
    frames
        .iter()
        .flat_map(|f| f.view(seat)["logMessages"].as_array().unwrap().clone())
        .map(|mut r| r["message"].take())
        .collect()
}

// runnerCardsAudit:22
#[test]
fn the_virus_and_cookbook_credit_their_own_placements_in_the_selected_order() {
    for virus in ["pelangi", "cordyceps"] {
        for own_first in [true, false] {
            let mut t = placed(&["cookbook"], |g| g.runner.hand[0].id = id(virus).unwrap());
            ready(&mut t, Runner);
            let g = t.game.trusted_game();
            let book = g.rig[0].uid;
            let program = g.runner.hand[0].uid;
            let action = t
                .game
                .menu(Runner)
                .iter()
                .find(|a| matches!(a,Action::Install{uid,..} if *uid==program))
                .unwrap()
                .clone();
            let start = t.frames.len();
            play(&mut t, action);
            let order = |uid| Action::Runner(Choice::Order(uid));
            assert!(t.game.menu(Runner).contains(&order(book)));
            assert!(t.game.menu(Runner).contains(&order(program)));
            play(&mut t, order(if own_first { program } else { book }));
            play(&mut t, Action::Runner(Choice::Confirm(true)));
            ready(&mut t, Runner);
            let g = t.game.trusted_game();
            let target = g.rig.iter().find(|p| p.uid == program).unwrap();
            assert_eq!(target.virus, 3);
            for seat in VIEWERS {
                let title = printed_title(id(virus).unwrap());
                let book = printed_title(id("cookbook").unwrap());
                let credit = t.frames[start..]
                    .iter()
                    .find_map(|frame| {
                        frame.view(seat)["boardReceipts"]
                            .as_array()?
                            .iter()
                            .find(|r| r["counter"] == "virus" && r["amount"] == 1)
                            .cloned()
                    })
                    .expect("single counter placement");
                assert_eq!(credit["uid"], g.handle(target));
                assert_eq!(credit["action"]["id"], "cookbook", "{seat}: {credit}");
                let unit = |n| serde_json::json!({"key":if n==1{"{n} virus counter"}else{"{n} virus counters"},"args":{"n":n}});
                let lines = messages(&t.frames[start..], seat)
                    .into_iter()
                    .filter(|m| has_argument(m, &unit(1)) || has_argument(m, &unit(2)))
                    .collect::<Vec<_>>();
                assert_eq!(lines.len(), 2, "{seat}: {lines:?}");
                let placement = &lines[usize::from(own_first)];
                assert!(has_argument(placement, &book), "{placement}");
                assert!(
                    has_argument(
                        placement,
                        &json!({"key":"Runner places {counter} on {card}","args":{"counter":unit(1),"card":title}})
                    ),
                    "{placement}"
                );
                let own = &lines[usize::from(!own_first)];
                assert!(has_argument(own, &title));
                assert!(has_argument(own, &unit(2)));
            }
        }
    }
}

// runnerCardsAudit:108
#[test]
fn the_counter_payment_precedes_the_corps_veto_and_neither_caption_names_the_top_card() {
    for stop in [false, true] {
        let mut t = placed(&["the_nihilist"], |g| {
            g.rig[0].virus = 2;
            g.corp.deck[1].id = id("offworld_office").unwrap();
        });
        decide(&mut t, true);
        // A queued start answer waits for the Corp's purge opportunity.
        if t.game.trusted_game().window() == Some("start-window") {
            assert_eq!(t.game.trusted_game().side, Corp);
            play(&mut t, Action::Continue);
        }
        let g = t.game.trusted_game();
        let nihilist = g.rig[0].uid;
        let grip = g.runner.hand.len();
        let top = g.corp.deck[0].uid;
        assert_eq!(g.corp.deck[0].id.name(), "offworld_office");
        for _ in 0..2 {
            if t.game.trusted_game().side == Runner {
                play(&mut t, Action::Runner(Choice::Pick(nihilist)));
            }
        }
        assert_eq!(t.game.trusted_game().side, Corp);
        assert_eq!(t.game.trusted_game().rig[0].virus, 0);
        let answer = t.frames.len();
        play(&mut t, Action::Answer(stop));
        ready(&mut t, Runner);
        let g = t.game.trusted_game();
        assert_eq!(g.runner.hand.len(), grip + if stop { 0 } else { 2 });
        assert_eq!(g.corp.discard.iter().any(|p| p.uid == top), stop);
        assert_eq!(g.corp.deck.iter().any(|p| p.uid == top), !stop);
        let source = printed_title(id("the_nihilist").unwrap());
        let payment = json!({"key":"Runner spends {counter} to draw {n} cards","args":{"n":2,"counter":{"key":"{n} virus counters","args":{"n":2}}}});
        let veto = json!({"key":"Corp trashes the top card of R&D to stop the draw ·"});
        for seat in VIEWERS {
            assert!(!named(&t, seat, "offworld_office"), "{seat}");
            let before = messages(&t.frames[..answer], seat);
            assert_eq!(
                before
                    .iter()
                    .filter(|m| has_argument(m, &source) && has_argument(m, &payment))
                    .count(),
                1,
                "{seat}: {before:?}"
            );
            let after = messages(&t.frames[answer..], seat);
            assert_eq!(
                after
                    .iter()
                    .filter(|m| has_argument(m, &source) && has_argument(m, &veto))
                    .count(),
                usize::from(stop),
                "{seat}: {after:?}"
            );
        }
    }
}
