use super::*;
use trace7_live::manual::{Activity, EventId, ManualMatch};
use trace7_rules::psi;

fn table() -> ManualMatch {
    ManualMatch::from_puzzle(&json!({
        "id":"source","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["psychic_field"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":["psychic_field"]}]
    })).unwrap()
}

fn entry(invocation: u64, cause: Cause) -> JournalEntry {
    JournalEntry {
        id: EventId::from_raw(invocation),
        origin: Origin {
            invocation,
            cause,
            public_slot: false,
            face: 0,
        },
        parent: None,
        fact: Occurrence::BadPublicity(1),
    }
}

#[test]
fn anonymous_contests_private_titles_and_announced_prints_never_authorize_a_copy() {
    let game = table();
    let g = game.trusted_game();
    let hand = Source::from(&g.corp.hand[0]);
    let root = Source::from(&g.server("remote1").unwrap().root[0]);
    let activity = Activity {
        events: vec![
            entry(1, Cause::PrintOnly(hand)),
            entry(2, Cause::Expend(hand)),
            entry(
                3,
                Cause::Access {
                    card: root,
                    public: true,
                },
            ),
            JournalEntry {
                fact: Occurrence::Psi(psi::Resolution {
                    source: hand,
                    anonymous: true,
                    template: hand.print,
                    corp: 0,
                    runner: 0,
                }),
                ..entry(
                    4,
                    Cause::Access {
                        card: hand,
                        public: true,
                    },
                )
            },
            // A missing PrintOnly marker must not allow even the owner to
            // correlate a private activation with that exact HQ slot.
            entry(5, Cause::Card(hand)),
            entry(6, Cause::CardOnly(hand)),
            entry(7, Cause::Play(hand)),
        ],
        ..Activity::default()
    };
    let mut events = Events::derive(&game, &activity);
    for (audience, seat, owns) in [
        (Audience::Player, Side::Corp, true),
        (Audience::Player, Side::Runner, false),
        (Audience::Public, Side::Corp, false),
        (Audience::Public, Side::Runner, false),
        (Audience::Omniscient, Side::Corp, true),
        (Audience::Omniscient, Side::Runner, true),
    ] {
        events.audience = audience;
        let writer = Writer::new(g, "choice", &events, seat);
        for (e, named) in events
            .journal
            .iter()
            .zip([owns, true, true, false, owns, owns, owns])
        {
            let source = writer.disclosure(e);
            assert_eq!(source.print(), named.then_some(hand.print));
            assert_eq!(source.caption(), source.print());
            assert!(source.action(g).is_none());
            assert!(!source.identifies(hand));
            assert!(source.uid().is_none());
            assert_eq!(
                source.linked_cause(g),
                if named {
                    json!({"kind":"card","id":"psychic_field"})
                } else {
                    json!({"kind":"hidden"})
                }
            );
        }
    }
}

#[test]
fn a_prior_play_authorizes_only_its_original_handle_and_invocation() {
    let game = table();
    let g = game.trusted_game();
    // The same physical card is now in HQ under a rotated handle.
    let hand = Source::from(&g.corp.hand[0]);
    let prior = Source {
        handle: hand.handle + 100,
        ..hand
    };
    let activity = Activity {
        events: vec![entry(5, Cause::Play(prior)), entry(6, Cause::Play(prior))],
        ..Activity::default()
    };
    let mut events = Events::derive(&game, &activity);
    let play = Link {
        id: EventId::from_raw(1),
        at: 4,
        ordinal: 5,
    };
    events.anchors[Side::Runner as usize]
        .active
        .insert(Receipt::Invocation(5), play);
    let writer = Writer::new(g, "choice", &events, Side::Runner);
    let source = writer.disclosure(&events.journal[0]);
    assert!(source.identifies(prior));
    assert_eq!(source.uid(), Some(g.journal_handle(prior).as_str()));
    assert_ne!(source.uid(), Some(g.journal_handle(hand).as_str()));
    assert_eq!(source.action(g).unwrap()["key"], g.journal_action(5));
    assert_eq!(source.linked_cause(g)["playEvent"], play.reference(g));
    let active = source.activation().unwrap();
    let own = ReceiptCause::Card(Disclosure::known(prior, active.uid));
    assert_eq!(own.for_action(g, Some(active)), source.linked_cause(g));
    let hand_uid = g.journal_handle(hand);
    let front = Source {
        print: trace7_live::manual::id("pinhole_threading").unwrap(),
        ..prior
    };
    let earlier = Link {
        id: EventId::from_raw(2),
        ..play
    };
    let replayed = Disclosure::authorized(
        prior,
        active.uid,
        events.journal[1].origin,
        Some(earlier),
        None,
    );
    for cause in [
        ReceiptCause::Card(Disclosure::hidden()),
        ReceiptCause::Card(Disclosure::printed(prior.print)),
        ReceiptCause::Card(Disclosure::known(hand, &hand_uid)),
        ReceiptCause::Card(Disclosure::known(front, active.uid)),
        ReceiptCause::Rule("access"),
        ReceiptCause::Event(earlier),
        ReceiptCause::Card(replayed),
    ] {
        assert_eq!(cause.for_action(g, Some(active)), cause.render(g));
    }
    assert_eq!(replayed.linked_cause(g)["playEvent"], earlier.reference(g));
    let other = writer.disclosure(&events.journal[1]);
    assert!(other.print().is_none());
    assert!(other.action(g).is_none());
    assert_eq!(other.linked_cause(g), json!({"kind":"hidden"}));
}

#[test]
fn a_placement_names_its_slot_at_resolution_without_announcing_an_activation() {
    let game = table();
    let g = game.trusted_game();
    let root = Source::from(&g.server("remote1").unwrap().root[0]);
    let uid = g.journal_handle(root);
    for public in [true, false] {
        // The same copy is now facedown. Capturing the placement's
        // audience, rather than looking at that endpoint, distinguishes
        // a public placement followed by a derez from a private source.
        let activity = Activity {
            events: vec![JournalEntry {
                fact: Occurrence::Counter {
                    card: root,
                    kind: trace7_live::manual::CounterKind::Advancement,
                    delta: 1,
                    remaining: 1,
                    purpose: Some(CounterPurpose::Placement { public }),
                },
                ..entry(1, Cause::PrintOnly(root))
            }],
            ..Activity::default()
        };
        let mut events = Events::derive(&game, &activity);
        for (audience, seat, owns) in [
            (Audience::Player, Side::Corp, true),
            (Audience::Player, Side::Runner, false),
            (Audience::Public, Side::Corp, false),
            (Audience::Omniscient, Side::Runner, true),
        ] {
            events.audience = audience;
            let mut view = json!({});
            events.project(&game, seat, Side::Corp, "choice", &mut view);
            let placement = &view["advancements"][0];
            assert_eq!(placement["amount"], 1);
            assert_eq!(placement["uid"], uid);
            assert_eq!(placement["source"]["uid"], uid);
            assert_eq!(
                placement["source"]["id"].as_str(),
                (public || owns).then_some(root.print.name())
            );
            assert!(view["events"][0].get("action").is_none());
            assert!(view["events"][0]["cause"].get("uid").is_none());
            assert!(view["logMessages"][0].get("action").is_none());
        }
    }
}

#[test]
fn an_install_grants_only_its_new_slot_and_the_owners_former_hand_link() {
    let game = table();
    let g = game.trusted_game();
    let hand = Source::from(&g.corp.hand[0]);
    let target = Source::from(&g.server("remote1").unwrap().root[0]);
    // A third copy of the same print granted the install. Neither the
    // movement nor the public target identifies that copy.
    let grant = Source {
        uid: hand.uid + 100,
        handle: hand.handle + 100,
        ..hand
    };
    let activity = Activity {
        events: vec![JournalEntry {
            fact: Occurrence::Installed {
                public: false,
                card: target,
                from: trace7_live::manual::Location::Hand,
                server: Some("remote1".into()),
                hand: Some(hand),
                host: None,
                click_cost: 0,
                swap: None,
            },
            ..entry(1, Cause::PrintOnly(grant))
        }],
        ..Activity::default()
    };
    let mut events = Events::derive(&game, &activity);
    for (audience, seat, private) in [
        (Audience::Player, Side::Corp, true),
        (Audience::Player, Side::Runner, false),
        (Audience::Public, Side::Corp, false),
        (Audience::Omniscient, Side::Runner, true),
    ] {
        events.audience = audience;
        let w = Writer::new(g, "choice", &events, seat);
        let install = &events.journal[0];
        assert_eq!(
            w.subject_uid(install, target),
            Some(g.journal_handle(target).as_str())
        );
        assert_eq!(
            w.hand_uid(install),
            private.then_some(g.journal_handle(hand).as_str())
        );
        assert_eq!(w.subject_uid(install, hand), None);
        assert_eq!(w.subject_uid(install, grant), None);
        assert!(w.disclosure(install).uid().is_none());
        assert!(w.disclosure(install).action(g).is_none());
        assert_eq!(w.paying_bank(install), None);
    }
}

#[test]
fn a_stat_claim_cannot_name_a_hand_copy_or_invent_its_activation() {
    let game = table();
    let g = game.trusted_game();
    let hidden = Source::from(&g.corp.hand[0]);
    let activity = Activity::default();
    let mut events = Events::derive(&game, &activity);
    events.bind_previous(&game);
    let forged = Origin {
        cause: Cause::Card(hidden),
        public_slot: true,
        invocation: 7,
        face: 0,
    };
    for seat in [Side::Runner, Side::Corp] {
        let w = Writer::new(g, "choice", &events, seat);
        assert!(
            w.stat_row(hidden, StatField::Advancement, 3.into(), 4.into())
                .is_none()
        );
        let mut row = json!({});
        assert_eq!(w.stat_source(&mut row, hidden), json!({"kind":"hidden"}));
        assert_eq!(
            w.stat_activation(forged, &mut row),
            json!({"kind":"hidden"})
        );
        assert!(row.get("action").is_none());
    }
}
