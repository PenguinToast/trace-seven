use super::*;
use trace7_live::manual::{Activity, Origin};
use trace7_rules::EventId;

#[test]
fn only_the_activation_cost_shares_the_click_even_when_a_later_debit_matches() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"cost","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"virtual_intelligence_p_i_you_can_call_me_vic","credits":5}
    }))
    .unwrap();
    let source = Source::from(&game.trusted_game().runner.identity);
    let click = EventId::from_raw(1);
    let origin = Origin {
        public_slot: false,
        invocation: 1,
        cause: Cause::Card(source),
    };
    let charge = |id, purpose| JournalEntry {
        id: EventId::from_raw(id),
        parent: Some(click),
        origin,
        fact: Fact::Credits(Transaction {
            side: Side::Runner,
            pool: Pool::Credits,
            delta: -1,
            loss: false,
            purpose,
        }),
    };
    let log = Activity {
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            JournalEntry {
                id: click,
                parent: None,
                origin,
                fact: Fact::Clicks {
                    side: Side::Runner,
                    amount: -1,
                    spent: true,
                },
            },
            charge(2, Some(PaymentReason::Activation)),
            charge(3, None),
        ],
    };
    let events = Events::derive(&game, &log);
    for side in SIDES {
        let mut view = board::view(&game, side);
        events.project(&game, side, Side::Runner, "ability", &mut view);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(view["events"].as_array().unwrap().len(), 2);
        assert_eq!(view["events"][0]["type"], "payment");
        assert_eq!(rows[0]["identity"], source.print.name());
        assert_eq!(rows[0]["owner"], view["boardReceipts"][0]["at"]);
        assert_eq!(rows[0]["cause"]["event"], view["boardReceipts"][0]["event"]);
        assert_ne!(rows[0]["owner"], rows[1]["owner"]);
    }
}

#[test]
fn a_granted_rez_pays_for_the_exact_ice_even_if_another_copy_costs_the_same() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"granted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"hq","ice":[{"id":"ice_wall"},{"id":"ice_wall"}],"root":[]}]
    }))
    .unwrap();
    let g = game.trusted_game();
    let ice = &g.server("hq").unwrap().ice;
    let first = Source::from(&ice[0]);
    let second = Source::from(&ice[1]);
    let origin = Origin {
        public_slot: false,
        invocation: 1,
        cause: Cause::Card(Source::from(&g.corp.identity)),
    };
    let fact = |id, fact| JournalEntry {
        id: EventId::from_raw(id),
        parent: None,
        origin,
        fact,
    };
    let log = Activity {
        clicks: vec![],
        modifiers: vec![],
        events: vec![
            fact(
                1,
                Fact::Credits(Transaction {
                    side: Side::Corp,
                    pool: Pool::Credits,
                    delta: -1,
                    loss: false,
                    purpose: Some(PaymentReason::Rez(second)),
                }),
            ),
            fact(
                2,
                Fact::Rezzed {
                    card: first,
                    paid: 1,
                },
            ),
            fact(
                3,
                Fact::Rezzed {
                    card: second,
                    paid: 1,
                },
            ),
        ],
    };
    let events = Events::derive(&game, &log);
    for side in SIDES {
        let mut view = board::view(&game, side);
        events.project(&game, side, Side::Corp, "ability", &mut view);
        assert_eq!(view["events"].as_array().unwrap().len(), 2);
        let receipt = &view["boardReceipts"][1];
        assert_eq!(receipt["uid"], g.journal_handle(second));
        let charge = &view["resources"][0];
        assert_eq!(charge["sourceId"], "ice_wall");
        assert_eq!(charge["cause"]["event"], receipt["event"]);
        assert_eq!(charge["owner"], receipt["at"]);
    }
}
