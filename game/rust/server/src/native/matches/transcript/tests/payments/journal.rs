//! Independent journal fixtures exercise the boundary between the engine's
//! physical transactions and the authorized event stream for each viewer.
use super::*;
use trace7_live::manual::{Location, Side::Runner};

fn position() -> ManualMatch {
    ManualMatch::from_puzzle(&json!({
        "id":"charges","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
        "rig":["unity"]
    }))
    .unwrap()
}

fn movement(
    id: u64,
    origin: Origin,
    pool: Pool,
    delta: i16,
    purpose: Option<PaymentReason>,
) -> JournalEntry {
    JournalEntry {
        id: EventId::from_raw(id),
        parent: None,
        origin,
        fact: Fact::Credits(Transaction {
            side: Runner,
            pool,
            delta,
            loss: false,
            purpose,
        }),
    }
}

#[test]
fn later_accounts_keep_their_own_order_and_their_original_payment_across_an_interruption() {
    let game = position();
    let g = game.trusted_game();
    let source = Source::from(&g.rig[0]);
    let first = Origin {
        cause: Cause::Card(source),
        face: 0,
        invocation: 4,
        public_slot: true,
    };
    let nested = Origin {
        cause: Cause::Card(Source::from(&g.runner.identity)),
        invocation: 5,
        public_slot: false,
        ..first
    };
    let next = Origin {
        invocation: 6,
        ..first
    };
    let price = Some(PaymentReason::Ability {
        source: source.uid,
        stealth: false,
    });
    let log = Activity {
        events: vec![
            movement(1, first, Pool::Run, -2, price),
            movement(2, nested, Pool::Credits, 1, None),
            movement(
                3,
                first,
                Pool::Credits,
                -2,
                Some(PaymentReason::FundingShare(EventId::from_raw(1))),
            ),
            movement(4, next, Pool::Credits, -1, price),
        ],
        ..Activity::EMPTY
    };
    let events = Events::derive(&game, &log);
    for viewer in SIDES {
        let mut view = board::view(&game, viewer);
        events.project(&game, viewer, Runner, "ability", &mut view);
        let rows = view["resources"].as_array().unwrap();
        let facts = view["events"].as_array().unwrap();
        assert_eq!(facts.len(), 3);
        assert_eq!(
            rows.iter()
                .map(|r| r["amount"].as_i64().unwrap())
                .collect::<Vec<_>>(),
            [-2, 1, -2, -1]
        );
        for (i, owner) in [0, 1, 0, 2].into_iter().enumerate() {
            let kind = if i == 0 { "runCredits" } else { "credits" };
            assert_eq!(
                rows[i]["transactionId"],
                g.journal_transaction(log.events[i].id, kind)
            );
            assert_eq!(rows[i]["cause"]["event"], facts[owner]["eventId"]);
            assert_eq!(rows[i]["owner"], facts[owner]["at"]);
            assert_eq!(rows[i]["action"], facts[owner]["action"]);
        }
        assert_ne!(rows[0]["action"]["key"], rows[3]["action"]["key"]);
        assert_ne!(rows[0]["transactionId"], rows[2]["transactionId"]);
    }
}

#[test]
fn a_transient_play_is_public_only_when_announced_and_its_debit_keeps_its_identity() {
    let game = position();
    let g = game.trusted_game();
    // The copy returned to the stack and changed handles before either
    // viewer could see a settled table. Its former handle is still the
    // public play reference, never the new private one.
    let returned = Source::from(&g.runner.deck[0]);
    let card = Source {
        handle: returned.handle + 100,
        ..returned
    };
    let origin = Origin {
        cause: Cause::Play(card),
        invocation: 1,
        face: 0,
        public_slot: false,
    };
    let mut log = Activity {
        events: vec![movement(
            1,
            origin,
            Pool::Credits,
            -5,
            Some(PaymentReason::Play(card)),
        )],
        ..Activity::EMPTY
    };
    let mut hidden = board::view(&game, Side::Corp);
    Events::derive(&game, &log).project(&game, Side::Corp, Runner, "play", &mut hidden);
    let charge = &hidden["resources"][0];
    assert_eq!(charge["owner"], "payment");
    assert_eq!(charge["cause"]["kind"], "hidden");
    assert!(charge.get("action").is_none());
    assert!(!charge.to_string().contains(card.print.name()));
    assert!(!charge.to_string().contains(&g.journal_handle(card)));

    log.events.push(JournalEntry {
        id: EventId::from_raw(2),
        parent: None,
        origin,
        fact: Fact::Played {
            card,
            from: Location::Hand,
            grant: None,
            click_cost: 1,
        },
    });
    log.modifiers
        .push(trace7_live::manual::ModifierChange::Settlement {
            debit: log.events[0].id,
            result: log.events[1].id,
        });
    log.events.push(movement(3, origin, Pool::Credits, 9, None));
    log.events.push(JournalEntry {
        id: EventId::from_raw(4),
        parent: Some(EventId::from_raw(2)),
        origin,
        fact: Fact::Resolved {
            card,
            removal: None,
            by: None,
        },
    });
    let events = Events::derive(&game, &log);
    for viewer in SIDES {
        let mut view = board::view(&game, viewer);
        events.project(&game, viewer, Runner, "play", &mut view);
        let play = &view["events"][0];
        assert_eq!(play["kind"], "play");
        assert_eq!(play["uid"], g.journal_handle(card));
        assert_ne!(play["uid"], g.journal_handle(returned));
        assert_eq!(play["id"], card.print.name());
        assert_eq!(play["action"]["kind"], "play");
        let gain = &view["events"][1];
        assert_eq!(gain["action"], play["action"]);
        assert_eq!(gain["cause"]["playEvent"], play["eventId"]);
        let paid = &view["resources"][0];
        assert_eq!(paid["transactionId"], charge["transactionId"]);
        assert_eq!(paid["cause"]["event"], play["eventId"]);
    }
}
