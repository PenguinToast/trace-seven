use super::{ledger::owner, *};
use trace7_live::manual::{EventId, Origin, Rule};

fn before_bypass(twinning: bool) -> Table {
    let mut rig = json!(["afterimage",{"id":"penumbral_toolkit","counters":{"credit":4}}]);
    if twinning {
        rig.as_array_mut().unwrap().push(json!("the_twinning"));
    }
    let mut t = ledger::table(
        "the_syndicate_profit_over_principle",
        json!(["hedge_fund"]),
        rig,
        json!([{"id":"hq","ice":[{"id":"lethe","rezzed":true}]}]),
        30,
        0,
    );
    t.step(Action::Run("hq".into()));
    for _ in 0..26 {
        let menu = t.game.menu(t.game.trusted_game().side);
        if menu.contains(&Action::Answer(true)) {
            return t;
        }
        assert!(menu.contains(&Action::Continue), "{menu:?}");
        t.apply(Action::Continue);
    }
    panic!("no bypass offered")
}

fn payment(view: &Value) -> &Value {
    view["resources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["reason"] == "paid")
        .unwrap_or_else(|| panic!("no payment in {view}"))
}

#[test]
fn afterimage_owns_the_toolkit_payment_even_as_the_twinning_gains_a_counter() {
    let mut t = before_bypass(true);
    t.step(Action::Answer(true));
    for seat in ["runner", "corp"] {
        let view = t.frames.last().unwrap().view(seat);
        let debit = payment(&view);
        assert_eq!(debit["amount"], -2);
        let bypass = owner(&view, debit);
        assert_eq!(bypass["kind"], "run");
        assert_eq!(bypass["bypass"], true);
        let funding = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["eventId"] == debit["fundingEvent"])
            .unwrap();
        assert_eq!(funding["kind"], "effect");
        assert_eq!(funding["type"], "funding");
        assert_eq!(funding["at"], debit["fundingAt"]);
        assert_eq!(debit["action"]["id"], "afterimage");
        assert_eq!(debit["action"], funding["action"]);
        assert_eq!(debit["action"], bypass["action"]);
        let lines = t.lines(seat);
        let paid = debit["fundingAt"].as_u64().unwrap() as usize;
        let announced = debit["owner"].as_u64().unwrap() as usize;
        // The current creditMessage contains the unit for plural credits.
        assert_eq!(lines[paid - 1], "Spent 2 credits from Penumbral Toolkit");
        assert!(lines[paid].starts_with("The Twinning"), "{lines:?}");
        assert_eq!(
            lines[announced - 1],
            "Bypassed Lethe · Afterimage · 2 stealth credits"
        );
    }
}

#[test]
fn unrelated_public_and_private_events_around_the_bypass_cannot_take_its_payment() {
    let mut t = before_bypass(false);
    let actor = t.game.trusted_game().side;
    let i = t
        .game
        .menu(actor)
        .iter()
        .position(|a| a == &Action::Answer(true))
        .unwrap();
    let slots = Slots::capture(&t.game);
    t.game.begin_recording();
    t.game.apply(actor, t.game.revision(), i).unwrap();
    let mut log = t.game.trusted_game().activity().clone();
    let result = log
        .events
        .iter()
        .position(|e| matches!(e.fact, Fact::Bypassed { .. }))
        .unwrap();
    let make = |n, private: bool| JournalEntry {
        id: EventId::from_raw(n),
        parent: None,
        origin: Origin {
            invocation: n,
            cause: Cause::Rule(Rule::Setup),
            public_slot: false,
            face: 0,
        },
        fact: if private {
            Fact::Look {
                side: Runner,
                deck: Runner,
                ids: vec![t.game.trusted_game().runner.deck[0].id],
                public_count: false,
                revealed: false,
            }
        } else {
            Fact::Reveal {
                side: Corp,
                ids: vec![t.game.trusted_game().corp.deck[0].id],
                from: None,
                by_source: false,
            }
        },
    };
    log.events.insert(result + 1, make(913, true));
    log.events.insert(result, make(912, true));
    log.events.insert(result, make(911, false));
    let mut facts = Events::derive(&t.game, &log);
    facts.bind_slots(&slots);
    let seats = SIDES.map(|seat| {
        let mut v = board::view(&t.game, seat);
        facts.project(&t.game, seat, actor, "answer", &mut v);
        v
    });
    let (observers, _) = crate::native::matches::timeline::test_tracks(
        &t.game, facts, actor, "answer", &seats, None,
    );
    let positions = [&seats[0], &seats[1], &observers[1]].map(|v| {
        let row = payment(v);
        let result = owner(v, row);
        assert_eq!(result["bypass"], true);
        result["at"].as_u64().unwrap()
    });
    assert_eq!(positions[0] + 1, positions[1]);
    assert_eq!(positions[1], positions[2]);
}
