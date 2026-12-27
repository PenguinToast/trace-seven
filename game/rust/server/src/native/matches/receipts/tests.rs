use super::*;
use trace7_live::manual::{Activity, ManualMatch, Origin, Pool, Transaction};

#[test]
fn first_public_history_split_cannot_inherit_a_private_invocation_or_alias() {
    let mut corp = Anchors::default();
    let mut runner = Anchors::default();
    let common = Link {
        id: EventId::from_raw(6),
        at: 3,
        ordinal: 4,
    };
    for seat in [&mut corp, &mut runner] {
        seat.active.insert(Receipt::Invocation(3), common);
        seat.titles.insert(3);
        seat.offset = 2;
    }
    corp.active.insert(Receipt::Invocation(5), common);
    corp.titles.insert(5);
    let conflict = Receipt::Invocation(7);
    corp.active.insert(conflict, common);
    runner.active.insert(
        conflict,
        Link {
            id: EventId::from_raw(8),
            ..common
        },
    );
    for public in [corp.common(&runner), runner.common(&corp)] {
        assert_eq!(public.active.len(), 1);
        assert!(public.active.contains_key(&Receipt::Invocation(3)));
        assert_eq!(public.titles, [3].into());
        assert_eq!(public.offset, 2);
    }
}

fn table() -> ManualMatch {
    ManualMatch::from_puzzle(&json!({
        "id":"receipts","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"earth_station_sea_headquarters","credits":5,"deck":["hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "rig":["side_hustle"],
        "servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":false}]}]
    }))
    .unwrap()
}

fn project(game: &ManualMatch, entries: Vec<JournalEntry>, seat: Side) -> Value {
    let activity = Activity {
        events: entries,
        ..Activity::default()
    };
    let events = Events::derive(game, &activity);
    let mut view = json!({});
    events.project(game, seat, Side::Runner, "ability", &mut view);
    view
}

fn credit(
    id: u64,
    origin: Origin,
    delta: i16,
    pool: Pool,
    purpose: Option<PaymentReason>,
) -> JournalEntry {
    JournalEntry {
        id: EventId::from_raw(id),
        origin,
        parent: None,
        fact: Occurrence::Credits(Transaction {
            side: Side::Runner,
            pool,
            delta,
            loss: false,
            purpose,
        }),
    }
}

#[test]
fn a_split_charge_keeps_its_own_action_across_another_invocation_of_the_same_copy() {
    let game = table();
    let g = game.trusted_game();
    let origin = Origin {
        invocation: 5,
        public_slot: true,
        face: 0,
        cause: Cause::Card(Source::from(&g.rig[0])),
    };
    let cost = credit(21, origin, -1, Pool::Run, Some(PaymentReason::Cost));
    let other = credit(
        22,
        Origin {
            invocation: 6,
            ..origin
        },
        1,
        Pool::Credits,
        None,
    );
    let share = credit(
        23,
        origin,
        -1,
        Pool::Credits,
        Some(PaymentReason::FundingShare(cost.id)),
    );
    let change = g.journal_transaction(share.id, "credits");
    for viewer in [Side::Runner, Side::Corp] {
        let view = project(
            &game,
            vec![cost.clone(), other.clone(), share.clone()],
            viewer,
        );
        let [first, reaction, last] = view["resources"].as_array().unwrap().as_slice() else {
            panic!("the debit, reaction, and funding share must remain separate");
        };
        assert_eq!(first["action"]["key"], g.journal_action(5));
        assert_eq!(reaction["action"]["key"], g.journal_action(6));
        assert_eq!(last["action"], first["action"]);
        assert_eq!(last["owner"], first["owner"]);
        assert_eq!(last["cause"]["event"], g.journal_event(cost.id));
        assert_eq!(last["transactionId"], change);
        assert_ne!(last["transactionId"], first["transactionId"]);
    }
}

#[test]
fn a_later_funding_share_cannot_reattach_an_action_hidden_by_the_purchase() {
    let game = table();
    let g = game.trusted_game();
    let origin = Origin {
        invocation: 5,
        public_slot: true,
        face: 0,
        cause: Cause::Card(Source::from(&g.rig[0])),
    };
    let target = Source::from(&g.server("remote1").unwrap().root[0]);
    let cost = credit(
        21,
        origin,
        -1,
        Pool::Run,
        Some(PaymentReason::Trash {
            card: target,
            public: false,
        }),
    );
    let reaction = credit(
        22,
        Origin {
            invocation: 6,
            ..origin
        },
        1,
        Pool::Credits,
        None,
    );
    let share = credit(
        23,
        origin,
        -1,
        Pool::Credits,
        Some(PaymentReason::FundingShare(cost.id)),
    );
    for seat in [Side::Corp, Side::Runner] {
        let view = project(
            &game,
            vec![cost.clone(), reaction.clone(), share.clone()],
            seat,
        );
        let payment = &view["events"][0];
        let [first, other, last] = view["resources"].as_array().unwrap().as_slice() else {
            panic!("expected both accounts and the intervening reaction");
        };
        assert_eq!(other["action"]["key"], g.journal_action(6));
        if seat == Side::Runner {
            assert_eq!(payment["action"]["key"], g.journal_action(5));
        } else {
            assert!(payment.get("action").is_none());
            assert!(!view.to_string().contains(&g.journal_action(5)));
        }
        for debit in [first, last] {
            assert_eq!(debit.get("action"), payment.get("action"));
            assert_eq!(debit["cause"]["event"], payment["eventId"]);
        }
    }
}

#[test]
fn a_funding_share_uses_its_own_invocation_even_when_another_debit_aliases_its_receipt() {
    let game = table();
    let g = game.trusted_game();
    let source = Source::from(&g.rig[0]);
    let origin = Origin {
        invocation: 5,
        public_slot: true,
        face: 0,
        cause: Cause::Card(source),
    };
    let cost = credit(21, origin, -1, Pool::Run, Some(PaymentReason::Cost));
    // A run cleanup can reuse the triggering event's log slot. Its action
    // is unrelated to the remainder of the first quoted price.
    let expiry = JournalEntry {
        id: EventId::from_raw(22),
        parent: Some(cost.id),
        origin: Origin {
            invocation: 6,
            ..origin
        },
        fact: Occurrence::RunCreditsExpired(1),
    };
    let share = credit(
        23,
        origin,
        -1,
        Pool::Credits,
        Some(PaymentReason::FundingShare(cost.id)),
    );
    for seat in [Side::Corp, Side::Runner] {
        let view = project(
            &game,
            vec![cost.clone(), expiry.clone(), share.clone()],
            seat,
        );
        let [first, cleanup, last] = view["resources"].as_array().unwrap().as_slice() else {
            panic!("expected the first account, cleanup, then the last account")
        };
        assert_eq!(first["action"]["key"], g.journal_action(5));
        assert_eq!(cleanup["cause"]["event"], g.journal_event(cost.id));
        assert_eq!(cleanup["owner"], first["owner"]);
        assert_eq!(last["owner"], first["owner"]);
        assert_eq!(last["action"], first["action"]);
        assert_ne!(last["transactionId"], first["transactionId"]);
    }
}

#[test]
fn an_earlier_hand_inspection_and_reveal_never_expose_acquisition_order() {
    let game = table();
    let g = game.trusted_game();
    let source = Source::from(&g.rig[0]);
    let origin = Origin {
        invocation: 5,
        public_slot: true,
        face: 0,
        cause: Cause::Card(source),
    };
    let a = g.corp.deck[0].id;
    let b = g.server("remote1").unwrap().root[0].id;
    let render = |seat, ids: Vec<_>| {
        let inspect = JournalEntry {
            id: EventId::from_raw(11),
            parent: None,
            origin,
            fact: Occurrence::InspectHand {
                side: Side::Runner,
                owner: Side::Corp,
                ids: ids.clone(),
            },
        };
        let reveal = JournalEntry {
            id: EventId::from_raw(12),
            parent: None,
            origin,
            fact: Occurrence::Reveal {
                side: Side::Corp,
                ids,
                from: Some(trace7_live::manual::Location::Hand),
                by_source: false,
            },
        };
        project(&game, vec![inspect, reveal], seat)
    };
    for seat in [Side::Corp, Side::Runner] {
        let first = render(seat, vec![a, b, a]);
        assert_eq!(first, render(seat, vec![b, a, a]));
        let reveal = first["events"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "reveal")
            .unwrap();
        assert_eq!(reveal["ids"].as_array().unwrap().len(), 3);
    }
}

#[test]
fn a_transient_bank_keeps_its_public_handle_and_distinct_payout_legs() {
    let game = table();
    let g = game.trusted_game();
    // A prior public installation is gone. The same physical card now
    // has a different handle, which the payout must never identify.
    let current = Source::from(&g.rig[0]);
    let prior = Source {
        handle: current.handle + 500,
        ..current
    };
    let origin = Origin {
        invocation: 5,
        public_slot: true,
        face: 0,
        cause: Cause::Card(prior),
    };
    let payout = credit(
        21,
        origin,
        3,
        Pool::Payout {
            card: prior,
            remaining: 0,
        },
        None,
    );
    for seat in [Side::Corp, Side::Runner] {
        let view = project(&game, vec![payout.clone()], seat);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        let transfer = |kind: &str| rows.iter().find(|row| row["kind"] == kind).unwrap();
        let bank = transfer("storedCredits");
        let pool = transfer("credits");
        assert_eq!(bank["bankUid"], g.journal_handle(prior));
        assert_eq!(pool["sourceUid"], bank["bankUid"]);
        assert_eq!(pool["cause"], bank["cause"]);
        assert_eq!(bank["amount"], -3);
        assert_eq!(pool["amount"], 3);
        assert_ne!(bank["transactionId"], pool["transactionId"]);
    }
}

#[test]
fn an_uninstall_clears_the_bank_without_borrowing_the_latest_caption() {
    let game = table();
    let g = game.trusted_game();
    let identity = Source::from(&g.corp.identity);
    let origin = Origin {
        invocation: 5,
        public_slot: false,
        face: 1,
        cause: Cause::Card(identity),
    };
    let gain = credit(21, origin, 1, Pool::Credits, None);
    let public = Source::from(&g.rig[0]);
    let secret = Source::from(&g.server("remote1").unwrap().root[0]);
    let clear = |id, card, purpose| JournalEntry {
        id: EventId::from_raw(id),
        origin,
        parent: Some(gain.id),
        fact: Occurrence::Counter {
            card,
            kind: CounterKind::Credits,
            delta: -1,
            remaining: 0,
            purpose: Some(purpose),
        },
    };
    for seat in [Side::Corp, Side::Runner] {
        let view = project(
            &game,
            vec![
                gain.clone(),
                clear(22, public, CounterPurpose::RetiredBalance),
                clear(23, secret, CounterPurpose::PrivateBalance),
            ],
            seat,
        );
        assert_eq!(view["events"].as_array().unwrap().len(), 1);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows[0]["source"], identity.print.card().faces[0].title);
        assert_eq!(rows[1]["owner"], "movement");
        assert_eq!(rows[1]["bankUid"], g.journal_handle(public));
        assert_eq!(rows[2]["owner"], "movement");
        assert!(rows[2].get("bankUid").is_none());
        assert_eq!(rows[2].get("bank").is_some(), seat == Side::Corp);
    }
}

#[test]
fn the_install_announcement_fixes_the_charge_visibility_even_if_the_copy_moved() {
    use trace7_live::manual::Location;
    let game = table();
    let g = game.trusted_game();
    let now = Source::from(&g.server("remote1").unwrap().root[0]);
    let card = Source {
        handle: now.handle + 500,
        ..now
    };
    let origin = Origin {
        cause: Cause::Rule(Rule::Install),
        invocation: 2,
        face: 0,
        public_slot: false,
    };
    let cost = JournalEntry {
        id: EventId::from_raw(2),
        origin,
        parent: None,
        fact: Occurrence::Credits(Transaction {
            side: Side::Corp,
            delta: -1,
            pool: Pool::Credits,
            loss: false,
            purpose: Some(PaymentReason::Install(card.uid)),
        }),
    };
    for public in [true, false] {
        let install = JournalEntry {
            id: EventId::from_raw(3),
            origin,
            parent: Some(cost.id),
            fact: Occurrence::Installed {
                card,
                public,
                server: Some("remote1".into()),
                from: Location::Hand,
                host: None,
                hand: None,
                swap: None,
                click_cost: 1,
            },
        };
        for seat in [Side::Corp, Side::Runner] {
            let log = Activity {
                events: vec![cost.clone(), install.clone()],
                modifiers: vec![trace7_live::manual::ModifierChange::Settlement {
                    debit: cost.id,
                    result: install.id,
                }],
                ..Activity::default()
            };
            let mut view = json!({});
            Events::derive(&game, &log).project(&game, seat, Side::Corp, "install", &mut view);
            let row = &view["resources"][0];
            assert_eq!(row["cause"]["event"], g.journal_event(install.id));
            assert_eq!(
                row["transactionId"],
                g.journal_transaction(cost.id, "credits")
            );
            if public || seat == Side::Corp {
                assert_eq!(row["sourceId"], card.print.name());
            } else {
                assert_eq!(row["source"], "Install");
                assert!(row.get("sourceId").is_none());
            }
        }
    }
}

#[test]
fn only_cards_that_charged_a_steal_fee_appear_in_its_receipt() {
    use trace7_live::manual::id;
    let game = table();
    let g = game.trusted_game();
    let grant = Source::from(&g.server("remote1").unwrap().root[0]);
    let fee = Source {
        print: id("red_herrings").unwrap(),
        handle: grant.handle + 500,
        ..grant
    };
    let origin = Origin {
        cause: Cause::Rule(Rule::Access),
        invocation: 2,
        face: 0,
        public_slot: false,
    };
    for printed in [false, true] {
        let card = Source {
            print: id(if printed { "bellona" } else { "project_atlas" }).unwrap(),
            ..Source::from(&g.corp.deck[0])
        };
        let cost = credit(
            11,
            origin,
            if printed { -10 } else { -5 },
            Pool::Credits,
            Some(PaymentReason::Steal {
                card,
                public: false,
            }),
        );
        let charges = JournalEntry {
            id: EventId::from_raw(12),
            origin,
            parent: Some(cost.id),
            fact: Occurrence::StealFees {
                printed,
                sources: vec![fee],
            },
        };
        for seat in [Side::Corp, Side::Runner] {
            let view = project(&game, vec![cost.clone(), charges.clone()], seat);
            let row = &view["resources"][0];
            let cause = &view["events"][0]["cause"];
            if printed {
                let label = if seat == Side::Runner {
                    "Bellona"
                } else {
                    "Access"
                };
                assert_eq!(row["source"], format!("{label} + Red Herrings"));
                assert!(row.get("sourceId").is_none());
                assert_eq!(cause["kind"], "sources");
                assert!(!cause.to_string().contains(&g.journal_handle(card)));
                assert_eq!(cause.to_string().contains("bellona"), seat == Side::Runner);
            } else {
                assert_eq!(row["sourceId"], "red_herrings");
                assert_eq!(cause["uid"], g.journal_handle(fee));
                assert!(!cause.to_string().contains(card.print.name()));
            }
            assert_eq!(row["cause"]["event"], g.journal_event(cost.id));
        }
    }
}

#[test]
fn swapping_private_banks_preserves_both_public_projections_and_the_real_grant() {
    use super::super::events::Audience;
    use trace7_live::manual::id;
    let game = table();
    let g = game.trusted_game();
    let hidden = Source::from(&g.server("remote1").unwrap().root[0]);
    let other = Source {
        print: id("regolith_mining_license").unwrap(),
        handle: hidden.handle + 100,
        ..hidden
    };
    let grant = Source::from(&g.rig[0]);
    let render = |card, seat, audience| {
        let retirement = |n, source, public_slot| JournalEntry {
            id: EventId::from_raw(n),
            origin: Origin {
                invocation: n,
                face: 0,
                public_slot,
                cause: Cause::Card(source),
            },
            parent: None,
            fact: Occurrence::Counter {
                card,
                kind: CounterKind::Credits,
                delta: -1,
                remaining: 0,
                purpose: Some(CounterPurpose::PrivateBalance),
            },
        };
        let activity = Activity {
            events: vec![retirement(5, card, false), retirement(6, grant, true)],
            ..Activity::default()
        };
        let mut events = Events::derive(&game, &activity);
        events.audience = audience;
        let mut view = json!({});
        events.project(&game, seat, Side::Runner, "ability", &mut view);
        let rows = view["resources"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1]["action"]["key"], g.journal_action(6));
        assert_eq!(rows[1]["action"]["uid"], g.journal_handle(grant));
        assert!(rows[0].get("action").is_none());
        assert!(!view.to_string().contains(&g.journal_handle(card)));
        view
    };
    for seat in [Side::Corp, Side::Runner] {
        let public = render(hidden, seat, Audience::Public);
        assert_eq!(public, render(other, seat, Audience::Public));
        assert_eq!(public["resources"][0]["cause"]["kind"], "hidden");
        assert_eq!(public, render(hidden, Side::Runner, Audience::Player));
        for card in [hidden, other] {
            let private = render(card, seat, Audience::Omniscient);
            assert_eq!(private, render(card, Side::Corp, Audience::Player));
            assert_eq!(private["resources"][0]["sourceId"], card.print.name());
            assert_eq!(
                private["resources"][1]["bank"],
                card.print.card().title.as_str()
            );
        }
    }
}

#[test]
fn a_public_play_can_pay_a_private_charge_without_granting_its_target_a_play_link() {
    use super::super::events::Audience;
    let game = ManualMatch::from_puzzle(&json!({
        "id":"payment","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["pinhole_threading"]},
        "servers":[{"id":"remote1","root":[{"id":"manegarm_skunkworks","rezzed":false}]}]
    })).unwrap();
    let g = game.trusted_game();
    let target = Source::from(&g.server("remote1").unwrap().root[0]);
    // An earlier play authorized its own slot. A later hand handle and
    // the newly accessed target remain independent of that announcement.
    let hand = Source::from(&g.runner.hand[0]);
    let source = Source {
        handle: hand.handle + 100,
        ..hand
    };
    let origin = Origin {
        invocation: 3,
        public_slot: true,
        face: 0,
        cause: Cause::Play(source),
    };
    let cost = credit(
        8,
        origin,
        -2,
        Pool::Credits,
        Some(PaymentReason::Trash {
            card: target,
            public: false,
        }),
    );
    let share = credit(
        9,
        origin,
        -1,
        Pool::Run,
        Some(PaymentReason::FundingShare(cost.id)),
    );
    let activity = Activity {
        events: vec![cost, share],
        ..Activity::default()
    };
    let mut events = Events::derive(&game, &activity);
    for (seat, audience, named) in [
        (Side::Runner, Audience::Player, true),
        (Side::Corp, Audience::Player, false),
        (Side::Runner, Audience::Public, false),
        (Side::Corp, Audience::Omniscient, true),
    ] {
        events.audience = audience;
        events.anchors[seat as usize].active.insert(
            Receipt::Invocation(origin.invocation),
            Link {
                id: EventId::from_raw(3),
                at: 1,
                ordinal: 1,
            },
        );
        events.log[seat as usize] = 1;
        events.counts[seat as usize] = 1;
        let mut view = json!({});
        events.project(&game, seat, Side::Runner, "choice", &mut view);
        let payment = &view["events"][0];
        let line = &view["logMessages"][0];
        let expected = if named {
            json!({"kind":"card","id":target.print.name()})
        } else {
            json!({"kind":"hidden"})
        };
        assert_eq!(line["cause"], expected);
        assert_eq!(payment["cause"], expected);
        assert_eq!(
            payment["action"],
            json!({
                "kind":"play","id":"pinhole_threading","uid":g.journal_handle(source),
                "key":g.journal_action(origin.invocation)
            })
        );
        assert_eq!(line["action"], payment["action"]);
        let debits = view["resources"].as_array().unwrap();
        assert_eq!(debits.len(), 2);
        for debit in debits {
            assert_eq!(debit["cause"]["event"], payment["eventId"]);
            assert_eq!(debit["action"], payment["action"]);
            assert_eq!(debit["sourceId"] == target.print.name(), named);
        }
        assert!(!view.to_string().contains(&g.journal_handle(target)));
        assert!(!view.to_string().contains(&g.journal_handle(hand)));
    }
}

#[test]
fn an_access_payment_can_name_its_bank_without_creating_a_handle_for_the_access() {
    use super::super::events::Audience;
    let game = table();
    let g = game.trusted_game();
    let accessed = Source::from(&g.corp.deck[0]);
    let bank = Source::from(&g.rig[0]);
    let activity = Activity {
        events: vec![credit(
            14,
            Origin {
                cause: Cause::Access {
                    card: accessed,
                    public: false,
                },
                invocation: 7,
                public_slot: false,
                face: 0,
            },
            -1,
            Pool::Hosted {
                card: bank,
                remaining: 0,
            },
            Some(PaymentReason::Psi),
        )],
        ..Activity::default()
    };
    for (seat, audience, sees_print) in [
        (Side::Runner, Audience::Player, true),
        (Side::Corp, Audience::Player, false),
        (Side::Runner, Audience::Public, false),
        (Side::Corp, Audience::Omniscient, true),
    ] {
        let mut events = Events::derive(&game, &activity);
        events.audience = audience;
        let mut view = json!({});
        events.project(&game, seat, Side::Runner, "bid", &mut view);
        let row = &view["resources"][0];
        assert_eq!(row["owner"], "payment");
        assert_eq!(row["bankUid"], g.journal_handle(bank));
        assert_eq!(row["sourceId"] == accessed.print.name(), sees_print);
        assert_eq!(row["cause"]["id"] == accessed.print.name(), sees_print);
        assert!(row.get("action").is_none() && row.get("sourceUid").is_none());
        assert!(!view.to_string().contains(&g.journal_handle(accessed)));
    }
}
