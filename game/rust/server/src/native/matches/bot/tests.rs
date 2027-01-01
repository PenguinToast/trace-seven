mod psi;
mod saved;
mod storage;
mod variation;
use super::super::fixed_game;
use super::choose;
use trace7_live::manual::observation::{
    Card as Seen, Observation, Offer, OfferKind, PickPurpose, Player, Row, Server,
};
const ARCHITECT: u8 = 2;
use crate::native::rooms::deck::opponent;
use serde_json::Value;
use trace7_command::Side;
use trace7_live::manual::{
    ManualMatch, Side as Role, id,
    observation::{Consequence, Counters, Interaction, Run, Steal, Toll, Trace},
};

fn position(side: Role, phase: &'static str) -> Observation {
    Observation {
        continuation: None,
        pool: trace7_live::manual::observation::PublicPool::current_solo(),
        restrictions: vec![],
        active_lockdown: None,
        stack: Default::default(),
        side,
        phase,
        window: None,
        active: side,
        turn: 1,
        damage_attempts: 0,
        corp: Player {
            goal: 7,
            // Model an ongoing game. Empty R&D gives the Runner a win
            // on the next mandatory draw and can supersede income.
            deck: 8,
            ..Default::default()
        },
        runner: Player {
            goal: 7,
            max_memory: 4,
            ..Default::default()
        },
        hand: vec![],
        rig: vec![],
        servers: vec![],
        offers: vec![],
        central_runs: vec![],
        focus: None,
        accessing: None,
        before_archive: None,
        run: None,
        trace: None,
        psi: None,
        suggested_funding: None,
        access_server: None,
        access_origin: None,
        access_index: 0,
        access_total: None,
        heist: None,
        mission: None,
        run_events: vec![],
        run_event_count: 0,
        corp_shuffles: 0,
        corp_draws: 0,
        hq_changes: Default::default(),
        run_bottom_access: false,
        pending_run: None,
        pending_weakening: 0,
        reveals: vec![],
        ordering: false,
        psi_result: None,
    }
}

fn action(kind: OfferKind) -> Offer {
    Offer {
        kind,
        ..Default::default()
    }
}

fn printed_ability(source: &Seen, mode: Option<&str>) -> Offer {
    let definition = trace7_rules::cards::definition(source.id.unwrap()).unwrap();
    let mut matches = definition
        .abilities
        .iter()
        .filter(|a| a.mode.and_then(|m| m.id) == mode);
    let ability = matches.next().expect("missing printed ability");
    assert!(matches.next().is_none(), "ambiguous printed ability");
    Offer {
        id: source.id,
        card: Some(source.uid.clone()),
        ability_id: Some(ability.id),
        ability_mode: ability.mode.and_then(|m| m.id),
        ability_order: ability.mode.and_then(|m| m.order),
        click_cost: i64::from(ability.cost.clicks().unwrap()),
        ..action(OfferKind::Ability)
    }
}

#[test]
fn a_payout_uses_the_visible_counters_of_the_selected_copy() {
    let mut board = position(Role::Runner, "action");
    board.runner.credits = 2;
    board.runner.clicks = 3;
    board.rig = vec![
        Seen {
            id: Some(id("telework_contract").unwrap()),
            uid: "a".into(),
            counters: Counters {
                credit: 3,
                ..Default::default()
            },
            ..Default::default()
        },
        Seen {
            id: Some(id("pennyshaver").unwrap()),
            uid: "b".into(),
            counters: Counters {
                credit: 2,
                ..Default::default()
            },
            ..Default::default()
        },
    ];
    board.offers = vec![
        action(OfferKind::Credit),
        printed_ability(&board.rig[1], None),
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.rig[1].counters.credit = 0;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn income_uses_the_larger_available_power_payout_before_the_ordinary_one() {
    let mut board = position(Role::Corp, "action");
    board.corp.credits = 1;
    board.corp.clicks = 2;
    let mut source = Seen {
        id: Some(id("working_prototype").unwrap()),
        uid: "p".into(),
        rezzed: true,
        ..Default::default()
    };
    source.counters.power = 5;
    board.offers = vec![
        printed_ability(&source, Some("gain")),
        action(OfferKind::Credit),
        printed_ability(&source, Some("return-resource")),
    ];
    board.servers.push(Server {
        id: "remote1".into(),
        root: vec![source],
        ..Default::default()
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board.servers[0].root[0].counters.power = 4;
    board.offers.pop();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn refill_survives_an_optional_run_and_trash_only_credits_do_not_count_as_income() {
    let mut board = position(Role::Runner, "action");
    board.runner.credits = 4;
    board.runner.clicks = 3;
    board.offers = vec![
        Offer {
            kind: OfferKind::Play,
            id: Some(id("azimat").unwrap()),
            credit_cost: 1,
            ..Default::default()
        },
        action(OfferKind::Credit),
        Offer {
            kind: OfferKind::Play,
            id: Some(id("carpe_diem").unwrap()),
            credit_cost: 1,
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board.offers.pop();
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn never_repeat_a_free_ability_when_the_window_can_close() {
    let mut board = position(Role::Runner, "movement");
    board.offers = vec![action(OfferKind::Ability), action(OfferKind::Continue)];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.offers = vec![
        Offer {
            kind: OfferKind::Choice,
            pick_purpose: Some(PickPurpose::Optional),
            answer: Some(true),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Choice,
            pick_purpose: Some(PickPurpose::Optional),
            answer: Some(false),
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

fn play(
    mut game: ManualMatch,
    level: u8,
    seed: &str,
    lists: Option<&[trace7_ai::List; 2]>,
) -> (bool, u64, usize, usize) {
    let mut memory = [trace7_ai::Memory::default(), trace7_ai::Memory::default()];
    let (mut runs, mut basic) = (0, 0);
    for _ in 0..4200 {
        let actor = game.trusted_game().side;
        let Ok(board) = game.observation(actor) else {
            break;
        };
        let seat = usize::from(!actor.is_corp());
        let context = trace7_ai::Context {
            level,
            practice: true,
            own: lists.map(|decks| &decks[seat]),
            opponent: lists.filter(|_| level == 2).map(|decks| &decks[1 - seat]),
            roll: super::sample(seed, &board, game.trusted_game().decision_number()),
        };
        let next = trace7_ai::decide(&board, &memory[seat], context)
            .unwrap_or_else(|e| panic!("{seed} rev {}: {e}", game.revision()));
        let choice = next.index;
        basic += usize::from(board.offers[choice].kind == "run");
        game.begin_recording();
        game.apply(actor, game.revision(), choice)
            .unwrap_or_else(|e| {
                panic!(
                    "{seed} rev {} {:?}: {e}",
                    game.revision(),
                    board.offers[choice]
                )
            });
        memory[seat] = next.memory;
        runs += game
            .trusted_game()
            .activity()
            .events
            .iter()
            .filter(|entry| {
                matches!(
                    entry.fact,
                    trace7_live::manual::Occurrence::RunStarted { .. }
                )
            })
            .count();
    }
    assert!(runs >= basic, "{seed} missed a basic run in the journal");
    assert!(runs > 0, "{seed} ended without a run");
    let winner = game.trusted_game().winner.unwrap_or_else(|| {
        panic!(
            "{seed} stalled at turn {}, phase {}",
            game.trusted_game().turn,
            game.trusted_game().phase_name()
        )
    });
    (winner.is_corp(), game.revision(), runs, basic)
}

#[test]
fn both_seats_finish_registered_games_from_their_own_views() {
    for (format, level) in [("starter", 0), ("boosted", 1), ("boosted", 2)] {
        play(
            fixed_game("native-solo", format),
            level,
            "native-solo",
            None,
        );
    }
}

#[test]
#[ignore = "play the full library comparison described in rust/AI.md"]
fn compare_library_decks() {
    // Use the room resolver so all presets go through ordinary registration.
    let mut basic_total = 0;
    let mut compare = |corp: &str, runner: &str, n: u8| {
        let decks = [
            opponent(&Value::from(corp), Side::Corp).unwrap(),
            opponent(&Value::from(runner), Side::Runner).unwrap(),
        ];
        let lists = decks.each_ref().map(|deck| {
            serde_json::from_value::<std::collections::BTreeMap<String, u16>>(deck["cards"].clone())
                .unwrap()
                .into_iter()
                .map(|(name, n)| (id(&name).unwrap(), n))
                .collect::<trace7_ai::List>()
        });
        let pair = serde_json::to_vec(&decks).unwrap();
        let mut corp_wins = 0;
        let (mut decisions, mut runs, mut basics) = (0, 0, 0);
        for i in 0..n {
            let seed = format!("t7-native-{corp}-{runner}-{i}");
            let game = ManualMatch::from_decks(&seed, &pair).unwrap();
            let (corp_won, steps, initiated, basic) = play(game, i % 3, &seed, Some(&lists));
            corp_wins += u8::from(corp_won);
            decisions += steps;
            runs += initiated;
            basics += basic;
            basic_total += basic;
        }
        println!(
            "{corp} vs {runner} | {corp_wins}–{} | {decisions} | {runs} runs ({basics} basic)",
            n - corp_wins
        );
    };
    compare("starter-corp", "starter-runner", 12);
    compare("boosted-corp", "boosted-runner", 12);
    for corp in [
        "spar-hb",
        "spar-jinteki",
        "spar-nbn",
        "spar-weyland",
        "switchyard",
    ] {
        for runner in [
            "nightshift",
            "spar-anarch",
            "spar-criminal",
            "spar-shaper",
            "adv-anarch",
        ] {
            compare(corp, runner, 3);
        }
    }
    assert!(basic_total > 0, "no basic runs across the deck comparison");
}

#[test]
fn route_uses_the_visible_ice_and_the_actual_breaker_budget() {
    let mut board = position(Role::Runner, "action");
    board.runner.credits = 5;
    board.runner.clicks = 2;
    board.rig = vec![Seen {
        id: Some(id("cleaver").unwrap()),
        strength: Some(3),
        ..Default::default()
    }];
    board.servers = vec![
        Server {
            id: "rd".into(),
            ..Default::default()
        },
        Server {
            lingering: vec![],
            marked: false,
            id: "remote1".into(),
            root: vec![Seen {
                seen_id: Some(id("above_the_law").unwrap()),
                ..Default::default()
            }],
            ice: vec![Seen {
                id: Some(id("palisade").unwrap()),
                rezzed: true,
                strength: Some(3),
                subs: vec![Row {
                    effect: Consequence {
                        end: Some("run"),
                        ..Default::default()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            }],
        },
    ];
    board.offers = vec![
        Offer {
            kind: OfferKind::Run,
            server: Some("rd".into()),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Run,
            server: Some("remote1".into()),
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.runner.credits = 0;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.runner.credits = 8;
    board.rig = vec![Seen {
        id: Some(id("unity").unwrap()),
        strength: Some(7),
        ..Default::default()
    }];
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn traces_defend_a_tie_and_conserve_an_unwinnable_bid() {
    let mut board = position(Role::Runner, "choice");
    board.corp.credits = 3;
    board.runner.credits = 2;
    board.trace = Some(Trace {
        base: 2,
        link: 1,
        corp: Some(1),
        ..Default::default()
    });
    board.offers = vec![
        Offer {
            kind: OfferKind::Choice,
            amount: Some(1),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Choice,
            amount: Some(2),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Choice,
            amount: Some(0),
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.trace.as_mut().unwrap().corp = Some(2);
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board.side = Role::Corp;
    board.trace = Some(Trace {
        base: 1,
        link: 1,
        runner: Some(1),
        runner_first: true,
        ..Default::default()
    });
    // The Corp needs to exceed link, even when the Runner bids first.
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn a_lethal_steal_is_worth_taking_only_for_the_winning_points() {
    let mut board = position(Role::Runner, "access");
    board.corp.active_identity = Some(id("jinteki_personal_evolution").unwrap());
    board.hand = (0..4).map(|_| Seen::default()).collect();
    board.runner.hand_size = board.hand.len();
    board.offers = vec![
        Offer {
            access: Some(trace7_live::manual::observation::AccessKind::Leave),
            ..action(OfferKind::Choice)
        },
        Offer {
            id: Some(id("obokata_protocol").unwrap()),
            access: Some(trace7_live::manual::observation::AccessKind::Steal),
            steal: Some(Steal {
                cards: 4,
                points: 3,
                corp_copies: 0,
                suppressed: false,
            }),
            ..action(OfferKind::Choice)
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.runner.points = 4;
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.runner.points = 0;
    board.corp.active_identity = None;
    assert_eq!(choose(&board, ARCHITECT), Ok(1));

    // A local tax plus two public copies raises damage beyond the grip.
    board.offers[1].id = Some(id("sting").unwrap());
    board.offers[1].steal = Some(Steal {
        cards: 2,
        points: 1,
        corp_copies: 2,
        suppressed: false,
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.offers[1].steal.as_mut().unwrap().suppressed = true;
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn the_payer_and_the_remaining_grip_change_which_toll_is_safe() {
    let toll = |value| Offer {
        toll: Some(value),
        ..action(OfferKind::Choice)
    };
    let mut board = position(Role::Corp, "encounter-ice");
    board.runner.hand_size = 1;
    board.offers = vec![
        Offer {
            credit_cost: 2,
            ..toll(Toll::Pay)
        },
        toll(Toll::EndRun),
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.offers[0] = toll(Toll::CoreDamage(1));
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.runner.hand_size = 0;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));

    board.side = Role::Runner;
    board.run = Some(Run {
        ice_ahead: 1,
        ..Default::default()
    });
    board.offers[0] = toll(Toll::Damage(1));
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.runner.hand_size = 1;
    board.hand.push(Seen::default());
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.run.as_mut().unwrap().ice_ahead = 2;
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.runner.credits = 4;
    board.runner.clicks = 3;
    board.offers.push(Offer {
        click_cost: 2,
        ..toll(Toll::Spend)
    });
    board.offers[0] = Offer {
        credit_cost: 5,
        ..toll(Toll::Pay)
    };
    board.run.as_mut().unwrap().credits = 1;
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board.run.as_mut().unwrap().credits = 5;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn an_extra_paid_break_only_values_eligible_live_rows() {
    let mut board = position(Role::Runner, "choice");
    board.runner.credits = 3;
    board.run = Some(Run {
        ice: Some(Seen {
            subs: vec![
                Row {
                    effect: Consequence {
                        end: Some("run"),
                        ..Default::default()
                    },
                    ..Default::default()
                },
                Row {
                    effect: Consequence {
                        safe_to_fire: true,
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    board.offers = vec![
        Offer {
            answer: Some(false),
            ..action(OfferKind::Choice)
        },
        Offer {
            answer: Some(true),
            credit_cost: 1,
            interaction: Some(Interaction::ExtraBreak { eligible: vec![1] }),
            ..action(OfferKind::Choice)
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.offers[1].interaction = Some(Interaction::ExtraBreak {
        eligible: vec![0, 1],
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.run.as_mut().unwrap().ice.as_mut().unwrap().subs[0].broken = true;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn an_optional_run_uses_only_the_offered_routes_and_the_remaining_budget() {
    let mut board = position(Role::Runner, "choice");
    board.servers = vec![
        Server {
            id: "rd".into(),
            ..Default::default()
        },
        Server {
            id: "hq".into(),
            ..Default::default()
        },
    ];
    board.offers = vec![
        Offer {
            answer: Some(false),
            pick_purpose: Some(PickPurpose::Run),
            ..action(OfferKind::Choice)
        },
        Offer {
            answer: Some(true),
            pick_purpose: Some(PickPurpose::Run),
            run_targets: vec!["hq".into()],
            ..action(OfferKind::Choice)
        },
    ];
    // An empty HQ has no card to access. Empty Archives still has
    // a small success value, so it would not test a dead route.
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.offers[1].run_targets.push("rd".into());
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.servers[0].ice.push(Seen {
        rezzed: true,
        subs: vec![Row {
            effect: Consequence {
                end: Some("run"),
                ..Default::default()
            },
            ..Default::default()
        }],
        ..Default::default()
    });
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn taking_a_tag_for_access_respects_the_limit_and_the_post_run_bank() {
    let mut board = position(Role::Runner, "choice");
    board.focus = Some(Seen {
        id: Some(id("rotary").unwrap()),
        ..Default::default()
    });
    board.runner.clicks = 1;
    board.runner.credits = 1;
    board.run = Some(Run {
        credits: 4,
        ..Default::default()
    });
    board.offers = vec![
        Offer {
            answer: Some(false),
            ..action(OfferKind::Choice)
        },
        Offer {
            answer: Some(true),
            pick_purpose: Some(PickPurpose::Optional),
            ..action(OfferKind::Choice)
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.runner.credits += 1;
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.offers[1].pick_purpose = Some(PickPurpose::AccessLimit);
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn prefers_the_cheapest_complete_quote_and_breaks_lethal_rows_first() {
    let mut board = position(Role::Runner, "encounter-ice");
    board.runner.credits = 4;
    board.runner.hand_size = 1;
    board.hand = vec![Seen::default()];
    board.run = Some(Run {
        server: "hq".into(),
        ice: Some(Seen {
            uid: "layer".into(),
            subs: vec![
                Row {
                    effect: Consequence {
                        credit: true,
                        ..Default::default()
                    },
                    ..Default::default()
                },
                Row {
                    effect: Consequence {
                        damage: Some(2),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    board.offers = vec![
        Offer {
            kind: OfferKind::DynamicAbility,
            auto_break: true,
            credit_cost: 4,
            ..Default::default()
        },
        action(OfferKind::Continue),
        Offer {
            kind: OfferKind::DynamicAbility,
            auto_break: true,
            credit_cost: 2,
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(2));
    board.offers = vec![
        Offer {
            kind: OfferKind::Choice,
            sub_index: Some(0),
            row: Row {
                effect: Consequence {
                    credit: true,
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Choice,
            sub_index: Some(1),
            row: Row {
                effect: Consequence {
                    damage: Some(2),
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn can_win_this_turn_before_starting_a_second_score_window() {
    let mut board = position(Role::Corp, "action");
    board.corp.credits = 2;
    board.corp.clicks = 2;
    board.corp.points = 5;
    board.servers = vec![
        Server {
            id: "remote1".into(),
            root: vec![Seen {
                uid: "a".into(),
                id: Some(id("above_the_law").unwrap()),
                advancement: Some(4),
                ..Default::default()
            }],
            ..Default::default()
        },
        Server {
            id: "remote2".into(),
            root: vec![Seen {
                uid: "b".into(),
                id: Some(id("above_the_law").unwrap()),
                advancement: Some(4),
                counters: Counters {
                    advancement: 2,
                    ..Default::default()
                },
                ..Default::default()
            }],
            ..Default::default()
        },
    ];
    board.offers = vec![
        Offer {
            kind: OfferKind::Advance,
            id: Some(id("above_the_law").unwrap()),
            card: Some("a".into()),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Advance,
            id: Some(id("above_the_law").unwrap()),
            card: Some("b".into()),
            ..Default::default()
        },
        action(OfferKind::Credit),
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
}

#[test]
fn forecast_reserves_the_second_operation_cost_and_requires_a_flatline() {
    let mut board = position(Role::Corp, "action");
    board.corp.credits = 6;
    board.corp.clicks = 3;
    board.corp.hand_size = 3;
    board.hand = vec![
        Seen {
            id: Some(id("distributed_tracing").unwrap()),
            uid: "tag".into(),
            ..Default::default()
        },
        Seen {
            id: Some(id("end_of_the_line").unwrap()),
            uid: "hit".into(),
            ..Default::default()
        },
        Seen {
            id: Some(id("hedge_fund").unwrap()),
            uid: "money".into(),
            ..Default::default()
        },
    ];
    board.runner.credits = 5;
    board.runner.hand_size = 3;
    board.runner.tags = 0;
    board.offers = vec![
        Offer {
            kind: OfferKind::Play,
            id: Some(id("hedge_fund").unwrap()),
            card: Some("money".into()),
            credit_cost: 5,
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Play,
            id: Some(id("distributed_tracing").unwrap()),
            card: Some("tag".into()),
            credit_cost: 3,
            click_cost: 2,
            ..Default::default()
        },
    ];
    assert_eq!(choose(&board, ARCHITECT), Ok(1));
    board.corp.clicks = 2;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.corp.clicks = 3;
    board.corp.credits = 5;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
    board.corp.credits = 6;
    board.runner.hand_size = 4;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn a_jack_out_between_hits_only_counts_rows_still_to_fire() {
    let mut board = position(Role::Runner, "action");
    board.runner.credits = 5;
    board.runner.hand_size = 1;
    board.hand = vec![Seen::default()];
    board.run = Some(Run {
        server: "rd".into(),
        ice: Some(Seen {
            uid: "outer".into(),
            rezzed: true,
            subs: vec![
                Row {
                    effect: Consequence {
                        damage: Some(2),
                        ..Default::default()
                    },
                    fired: true,
                    ..Default::default()
                },
                Row {
                    effect: Consequence {
                        damage: Some(2),
                        ..Default::default()
                    },
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    board.offers = vec![
        Offer {
            kind: OfferKind::Choice,
            pick_purpose: Some(PickPurpose::JackOut),
            answer: Some(false),
            ..Default::default()
        },
        Offer {
            kind: OfferKind::Choice,
            pick_purpose: Some(PickPurpose::JackOut),
            answer: Some(true),
            ..Default::default()
        },
    ];
    for level in 0..=ARCHITECT {
        assert_eq!(choose(&board, level), Ok(1));
    }
    board.run.as_mut().unwrap().ice.as_mut().unwrap().subs[1].broken = true;
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn priced_runs_reserve_the_played_card_and_tally_damage_across_layers() {
    let mut board = position(Role::Runner, "action");
    board.runner.credits = 5;
    board.runner.hand_size = 4;
    board.hand = vec![
        Seen::default(),
        Seen::default(),
        Seen::default(),
        Seen::default(),
    ];
    board.servers = vec![Server {
        id: "rd".into(),
        ice: vec![
            Seen {
                rezzed: true,
                subs: vec![Row {
                    effect: Consequence {
                        damage: Some(2),
                        ..Default::default()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            },
            Seen {
                rezzed: true,
                subs: vec![Row {
                    effect: Consequence {
                        damage: Some(2),
                        ..Default::default()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    }];
    board.offers = vec![
        Offer {
            kind: OfferKind::Play,
            id: Some(id("jailbreak").unwrap()),
            credit_cost: 1,
            run_targets: vec!["rd".into()],
            ..Default::default()
        },
        action(OfferKind::Credit),
    ];
    for level in 0..=ARCHITECT {
        assert_eq!(choose(&board, level), Ok(1));
    }
    board.servers[0].ice.clear();
    assert_eq!(choose(&board, ARCHITECT), Ok(0));
}

#[test]
fn hard_choices_and_memory_survive_every_private_policy_roundtrip() {
    use trace7_ai::{Context, Memory, decide};
    let decks: Value =
        serde_json::from_str(include_str!("../../../../../../data/decks.json")).unwrap();
    let lists = serde_json::to_vec(&[&decks["built"], &decks["docklands"]]).unwrap();
    let mut game = ManualMatch::from_decks("policy", &lists).unwrap();
    let mut memories = [Memory::default(), Memory::default()];
    let mut steps = 0;
    while game.trusted_game().winner.is_none() {
        steps += 1;
        assert!(steps < 1200);
        let side = game.trusted_game().side;
        let view = game.observation(side).unwrap();
        let saved = &mut memories[side as usize];
        let restored = serde_json::from_slice(&serde_json::to_vec(&*saved).unwrap()).unwrap();
        let hard = || Context {
            level: 2,
            ..Default::default()
        };
        let original = decide(&view, saved, hard()).unwrap();
        let replay = decide(&view, &restored, hard()).unwrap();
        assert_eq!(replay.index, original.index, "{steps} {side:?}");
        assert_eq!(
            serde_json::to_value(replay.memory).unwrap(),
            serde_json::to_value(&original.memory).unwrap()
        );
        game.apply(side, game.revision(), original.index).unwrap();
        *saved = original.memory;
    }
}
