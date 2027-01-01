use super::*;
use trace7_live::manual::{Activity, Origin};
use trace7_rules::EventId;

mod journal;

#[test]
fn a_deferred_activation_keeps_one_public_action_across_target_selection_and_restore() {
    use trace7_live::manual::{Action, Side::Corp};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":6,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":"offworld_office"},{"id":"the_holo_man","rezzed":true}]}]
    })).unwrap();
    for _ in 0..2 {
        submit_as(&mut game, Action::Continue, "continue");
    }
    let g = game.trusted_game();
    assert_eq!(g.phase, trace7_rules::Phase::Action);
    assert_eq!((g.corp.clicks, g.corp.credits), (3, 6));
    let root = &g.server("remote1").unwrap().root;
    let agenda = root[0].uid;
    let handle = g.handle(&root[0]);
    let source = root[1].uid;
    let action = game
        .menu(Corp)
        .iter()
        .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == source))
        .unwrap()
        .clone();

    // Each submission restores the saved game. Only placement is still pending.
    let paid = submit_as(&mut game, action, "ability");
    let g = game.trusted_game();
    assert_eq!((g.corp.clicks, g.corp.credits), (2, 2));
    assert_eq!(g.piece(agenda).unwrap().advancement, 0);
    let placed = submit(&mut game, Action::Select(agenda));
    let g = game.trusted_game();
    assert_eq!((g.corp.clicks, g.corp.credits), (2, 2));
    assert_eq!(g.piece(agenda).unwrap().advancement, 3);

    for (first, last) in super::journal::seats(&paid)
        .iter()
        .zip(super::journal::seats(&placed))
    {
        for view in [first, &last] {
            assert_eq!(view["corp"]["clicks"], 2);
            assert_eq!(view["corp"]["credits"], 2);
            assert_eq!(view["boardReceipts"].as_array().unwrap().len(), 1);
        }
        assert!(first.get("advancements").is_none());
        assert_eq!(first["events"].as_array().unwrap().len(), 1);
        assert_eq!(first["events"][0]["type"], "payment");
        assert_eq!(first["logMessages"].as_array().unwrap().len(), 1);
        let cost = &first["logMessages"][0]["message"]["args"]["0"]["args"];
        assert_eq!(cost["clicks"]["args"]["n"], 1);
        assert_eq!(cost["credits"]["args"]["n"], 4);
        assert_eq!(first["resources"].as_array().unwrap().len(), 1);
        let click = &first["boardReceipts"][0];
        let charge = &first["resources"][0];
        assert_eq!(click["kind"], "clicks");
        assert_eq!(click["amount"], -1);
        assert_eq!(click["action"]["kind"], "ability");
        assert_eq!(click["action"]["id"], "the_holo_man");
        assert_eq!(first["logMessages"][0]["action"], click["action"]);
        assert_eq!(first["events"][0]["eventId"], click["event"]);
        assert_eq!(charge["kind"], "credits");
        assert_eq!(charge["amount"], -4);
        assert_eq!(charge["cause"]["event"], click["event"]);
        assert_eq!(charge["owner"], click["at"]);
        assert_eq!(charge["action"], click["action"]);
        assert!(charge["transactionId"].is_string());

        assert!(last["resources"].as_array().is_none_or(Vec::is_empty));
        let placement = &last["boardReceipts"][0];
        assert_eq!(placement["counter"], "advancement");
        assert_eq!(placement["uid"], handle);
        assert_eq!(placement["amount"], 3);
        assert_eq!(placement["action"], click["action"]);
        assert_eq!(last["logMessages"][0]["action"], click["action"]);
        assert_eq!(last["events"][0]["eventId"], placement["event"]);
        assert_ne!(placement["event"], click["event"]);
    }
}

#[test]
fn the_reverse_keeps_its_front_action_without_claiming_the_front_play() {
    use crate::native::matches::events::Audience;
    use trace7_live::manual::{Action, Side::Runner};
    use trace7_rules::runner::Choice;
    let front = "reboot_futureproofing";
    let reverse = "reboot_epiph4ny";
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"reverse","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":[front],"deck":["sure_gamble"]}
    }))
    .unwrap();
    let slots = Slots::capture(&game);
    game.begin_recording();
    for _ in 0..32 {
        if game
            .trusted_game()
            .rig
            .iter()
            .any(|p| p.id.name() == reverse)
        {
            break;
        }
        let actor = game.trusted_game().side;
        let menu = game.menu(actor);
        let index = menu
            .iter()
            .position(|action| {
                matches!(action, Action::Play { .. })
                    || matches!(action, Action::Runner(Choice::Run(site)) if site == "hq")
            })
            .or_else(|| menu.iter().position(|action| action == &Action::Continue))
            .unwrap_or_else(|| panic!("Expected to play and complete a run, got {menu:?}"));
        game.apply(actor, game.revision(), index).unwrap();
    }
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    for (side, audience) in [
        (Side::Corp, Audience::Player),
        (Runner, Audience::Player),
        (Runner, Audience::Omniscient),
    ] {
        events.audience = audience;
        let mut view = board::view(&game, side);
        events.project(&game, side, Runner, "play", &mut view);
        let lines = view["logMessages"].as_array().unwrap();
        let flip = lines
            .iter()
            .find(|row| row["cause"]["id"] == reverse)
            .unwrap();
        assert_eq!(flip["cause"]["kind"], "card");
        assert_eq!(flip["action"]["id"], front);
        assert!(flip["cause"].get("playEvent").is_none());
        assert!(flip["cause"].get("playAt").is_none());
        let installed = view["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|event| event["kind"] == "install")
            .unwrap();
        assert_eq!(installed["id"], reverse);
        assert_eq!(installed["cause"], rule("install"));
        if events.audience.discloses(side, Runner) {
            assert_eq!(installed["zone"], "other");
        }
        assert!(installed.get("action").is_none());
        let price = view["boardReceipts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|receipt| receipt["kind"] == "price")
            .unwrap();
        assert_eq!(price["event"], installed["eventId"]);
        assert_eq!(price["paid"], 0);
        assert_eq!(price["base"], 2);
        assert_eq!(
            price["parts"],
            json!([{"amount":-2,"label":{"key":"Card ability"}}])
        );
        let balance = view["resources"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["kind"] == "storedCredits")
            .unwrap();
        assert_eq!(balance["action"]["id"], reverse);
        assert_eq!(balance["cause"]["event"], installed["eventId"]);
        assert_eq!(balance["amount"], 7);
    }
}

#[test]
fn scoring_before_a_flip_discloses_only_the_public_copy() {
    use trace7_live::manual::{Action, Side::Corp};
    let front = "reboot_patent_acquisition";
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"patent","target":{"kind":"points"},"side":"corp","clicks":3,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":[{"id":front,"counters":{"advancement":5}}]},
                   {"id":"remote2","root":[{"id":front}]}]
    }))
    .unwrap();
    let score = game
        .menu(Corp)
        .iter()
        .position(|a| matches!(a, Action::Score(_)))
        .unwrap();
    let private = Source::from(&game.trusted_game().server("remote2").unwrap().root[0]);
    let slots = Slots::capture(&game);
    game.begin_recording();
    game.apply(Corp, game.revision(), score).unwrap();
    // Mention the other physical copy in a separate projection to ensure
    // its slot is tracked. Its face must remain private to the Corp.
    let mut mentions = game.trusted_game().activity().clone();
    mentions.clicks.push(trace7_live::manual::ClickChange {
        side: Corp,
        before: 3,
        amount: -1,
        source: Some(private),
    });
    let mut observed = Events::derive(&game, &mentions);
    observed.bind_slots(&slots);
    assert!(observed.known(Corp, private));
    assert!(!observed.known(Side::Runner, private));
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    for side in SIDES {
        let mut view = board::view(&game, side);
        events.project(&game, side, Corp, "score", &mut view);
        let score = &view["events"][0];
        let flip = &view["events"][1];
        assert_eq!(score["from"], "remote1");
        assert_eq!(score["id"], front);
        assert_ne!(score["uid"], game.trusted_game().journal_handle(private));
        assert_eq!(flip["action"]["id"], front);
        assert_eq!(flip["cause"]["id"], "reboot_injunction");
        assert_eq!(flip["cause"]["uid"], score["uid"]);
    }
}

#[test]
fn a_current_deposit_remembers_its_play_but_keeps_its_own_bank_receipt() {
    use trace7_live::manual::{Action, Side::Runner};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"reserve","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
            "hand":["net_celebrity"],"deck":["sure_gamble"]}
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let play = game
        .menu(Runner)
        .iter()
        .position(|a| matches!(a, Action::Play { .. }))
        .unwrap();
    let slots = Slots::capture(&game);
    game.begin_recording();
    game.apply(Runner, game.revision(), play).unwrap();
    let mut events = Events::capture(&game);
    events.bind_slots(&slots);
    for side in SIDES {
        let mut view = board::view(&game, side);
        events.project(&game, side, Runner, "play", &mut view);
        assert_eq!(view["events"].as_array().unwrap().len(), 1);
        let announced = &view["events"][0];
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["owner"], announced["at"]);
        assert_eq!(rows[0]["amount"], -1);
        assert_eq!(rows[1]["amount"], 1);
        assert_eq!(rows[1]["owner"], "bank");
        assert_eq!(rows[1]["bankUid"], announced["uid"]);
        assert_eq!(rows[1]["action"], announced["action"]);
        assert_eq!(rows[1]["cause"]["playEvent"], announced["eventId"]);
    }
}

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
        face: 0,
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
        break_activations: Vec::new(),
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
        face: 0,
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
        break_activations: Vec::new(),
        clicks: vec![],
        modifiers: vec![trace7_live::manual::ModifierChange::Settlement {
            debit: EventId::from_raw(1),
            result: EventId::from_raw(3),
        }],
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

// outcomesShared.test.ts:100. The action pays the adjusted install price.
// Resolve the receipt by its public event ID and check the caption separately.
#[test]
fn dzmz_discount_names_the_optimizer_and_links_the_unity_install() {
    use trace7_live::manual::{Action, Side::Runner, id, view::printed_title};
    let mut game = ManualMatch::from_puzzle(&json!({
        "id":"quoted","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,
            "hand":["unity","cleaver"],"deck":["sure_gamble"]},
        "rig":["dzmz_optimizer","t400_memory_diamond"]
    }))
    .unwrap();
    for _ in 0..2 {
        let actor = game.trusted_game().side;
        let Some(i) = game.menu(actor).iter().position(|a| a == &Action::Continue) else {
            break;
        };
        game.apply(actor, game.revision(), i).unwrap();
    }
    let unity = game
        .trusted_game()
        .runner
        .hand
        .iter()
        .find(|p| p.id.name() == "unity")
        .unwrap()
        .uid;
    let install = game
        .menu(Runner)
        .iter()
        .find(|a| matches!(a, Action::Install { uid, .. } if *uid == unity))
        .unwrap()
        .clone();
    let views = submit_as(&mut game, install, "play");
    let v = &views[Runner as usize];
    let charge = &v["resources"][0];
    assert_eq!(charge["amount"], -2);
    assert_eq!(charge["sourceId"], "unity");
    let price = v["boardReceipts"]
        .as_array()
        .unwrap()
        .iter()
        .rfind(|r| r["kind"] == "price")
        .unwrap();
    assert_eq!(price["base"], 3);
    assert_eq!(price["paid"], 2);
    assert_eq!(
        price["parts"],
        json!([{"label":printed_title(id("dzmz_optimizer").unwrap()),"amount":-1}])
    );
    let event = v["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["eventId"] == price["event"])
        .unwrap();
    assert_eq!(event["kind"], "install");
    assert_eq!(event["id"], "unity");
    assert_eq!(charge["cause"]["event"], event["eventId"]);
    let lines = v["logMessages"].as_array().unwrap();
    let offset = v["logCount"].as_u64().unwrap() - price["at"].as_u64().unwrap();
    let line = &lines[lines.len() - 1 - offset as usize]["message"];
    assert_eq!(line["key"], "Runner installs {card}");
    assert_eq!(line["args"]["card"], printed_title(id("unity").unwrap()));
}
