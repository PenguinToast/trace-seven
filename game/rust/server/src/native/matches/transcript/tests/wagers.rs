use super::*;
use trace7_live::manual::{Action, Activity, Origin, Side::Runner};
use trace7_rules::{EventId, psi, runner::Choice};

#[test]
fn a_sealed_guess_reveals_both_values_under_the_play_without_spending_an_event() {
    for (print, bid, guess, key) in [
        (
            "push_your_luck",
            Action::Bid(0),
            Action::Answer(false),
            "Even",
        ),
        (
            "rigged_results",
            Action::Runner(Choice::Amount(0)),
            Action::Runner(Choice::Amount(0)),
            "Runner {0}₡ · Corp {1}₡",
        ),
    ] {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"wager","target":{"kind":"points"},"side":"runner","clicks":4,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":[print]},
            "servers":[{"id":"hq","ice":[{"id":"ice_wall","rezzed":true}]}]
        }))
        .unwrap();
        for _ in 0..2 {
            let side = game.trusted_game().side;
            let Some(i) = game.menu(side).iter().position(|a| *a == Action::Continue) else {
                break;
            };
            game.apply(side, game.revision(), i).unwrap();
        }
        let before = Slots::capture(&game);
        game.begin_recording();
        let play = game
            .menu(Runner)
            .iter()
            .position(|a| matches!(a, Action::Play { .. }))
            .unwrap();
        game.apply(Runner, game.revision(), play).unwrap();
        for (side, choice) in [(Runner, bid), (Side::Corp, guess)] {
            let i = game.menu(side).iter().position(|a| *a == choice).unwrap();
            game.apply(side, game.revision(), i).unwrap();
        }
        let mut events = Events::capture(&game);
        events.bind_slots(&before);
        for viewer in SIDES {
            let mut v = board::view(&game, viewer);
            events.project(&game, viewer, Runner, "play", &mut v);
            let events = v["events"].as_array().unwrap();
            let reveal = &v["logMessages"][1];
            assert_eq!(events.len(), 2);
            assert_eq!(events[0]["kind"], "play");
            assert_eq!(events[1]["kind"], "resolve");
            // This capture includes both the play and the later reveal.
            // Log positions are one-based, and resolution adds no caption.
            assert_eq!(v["logMessages"].as_array().unwrap().len(), 2);
            assert_eq!(events[0]["at"], 1);
            assert_eq!(events[1]["at"], 2);
            assert_eq!(reveal["message"]["args"]["1"]["key"], key);
            assert_eq!(reveal["cause"]["playEvent"], events[0]["eventId"]);
            assert_eq!(reveal["action"], events[0]["action"]);
        }
    }
}

#[test]
fn an_access_psi_names_the_installed_copy_but_never_an_hq_slot() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"psi-source","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"hand":["psychic_field"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":["psychic_field"]}]
    })).unwrap();
    let g = game.trusted_game();
    for p in [&g.server("remote1").unwrap().root[0], &g.corp.hand[0]] {
        let source = Source::from(p);
        let anonymous = g.anonymous_contest(p);
        let mut history = Activity::default();
        history.events.push(JournalEntry {
            id: EventId::from_raw(1),
            origin: Origin {
                invocation: 1,
                public_slot: false,
                face: 0,
                cause: Cause::Access {
                    card: source,
                    public: true,
                },
            },
            parent: None,
            fact: Fact::Psi(psi::Resolution {
                source,
                anonymous,
                template: p.id,
                corp: 0,
                runner: 0,
            }),
        });
        let events = Events::derive(&game, &history);
        for viewer in SIDES {
            let mut v = board::view(&game, viewer);
            events.project(&game, viewer, Runner, "choice", &mut v);
            let result = &v["events"][0];
            assert_eq!(result["kind"], "psi");
            assert!(result.get("action").is_none());
            assert_eq!(v["logMessages"][0]["cause"], result["cause"]);
            if anonymous {
                assert_eq!(result["uid"], "access");
                assert!(result["cause"].get("uid").is_none());
            } else {
                assert_eq!(result["uid"], g.journal_handle(source));
                assert_eq!(result["cause"]["uid"], result["uid"]);
            }
        }
    }
}

#[test]
fn a_private_access_reminder_names_the_print_without_an_installation_handle() {
    let game = ManualMatch::from_puzzle(&json!({
        "id":"access-reminder","target":{"kind":"points"},"side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
        "servers":[{"id":"remote1","root":["neurostasis"]}]
    }))
    .unwrap();
    let source = Source::from(&game.trusted_game().server("remote1").unwrap().root[0]);
    let mut activity = Activity::default();
    activity.events.push(JournalEntry {
        id: EventId::from_raw(1),
        parent: None,
        origin: Origin {
            invocation: 1,
            face: 0,
            public_slot: false,
            cause: Cause::Access {
                card: source,
                public: true,
            },
        },
        fact: Fact::ForcedChoice {
            side: Side::Corp,
            id: source.print,
            prompt: trace7_rules::ForcedPrompt::ShuffleIntoStack,
        },
    });
    let events = Events::derive(&game, &activity);
    for viewer in SIDES {
        let mut v = board::view(&game, viewer);
        events.project(&game, viewer, Side::Corp, "choice", &mut v);
        let row = &v["logMessages"][0];
        if viewer == Side::Corp {
            assert_eq!(row["cause"], json!({"kind":"card","id":"neurostasis"}));
            assert!(row.get("action").is_none());
        } else {
            assert!(row.is_null());
        }
    }
}
