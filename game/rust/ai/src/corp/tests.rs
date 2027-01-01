use super::*;
use crate::tests::{position, rezzed_ice};
use trace7_rules::{Side, id, observation::Run};

fn card(name: &str, handle: &str) -> Seen {
    Seen {
        id: Some(id(name).unwrap()),
        uid: handle.into(),
        ..Default::default()
    }
}
fn seat<'a>(v: &'a Observation, m: &'a Memory) -> Seat<'a> {
    Seat::new(
        v,
        m,
        Context {
            level: ARCHITECT,
            ..Context::default()
        },
    )
}
fn action(kind: &'static str, p: &Seen, price: i64) -> Offer {
    Offer {
        kind: OfferKind::from_key(kind).unwrap(),
        id: p.id,
        card: Some(p.uid.clone()),
        credit_cost: price,
        ..Default::default()
    }
}
fn credit() -> Offer {
    Offer {
        kind: OfferKind::Credit,
        click_cost: 1,
        ..Default::default()
    }
}

#[test]
fn score_payment_funds_the_next_lane_once_and_compulsory_draws_can_close_it() {
    let office = card("offworld_office", "A");
    let next = card("project_beale", "B");
    let bank = schedule::Bank {
        credits: 5,
        clicks: 3,
        points: 3,
        deck: 3,
        goal: trace7_rules::observation::PointGoal {
            target: 7,
            blocked: false,
        },
        refund: 0,
    };
    let [first, second] = bank.schedule([&office, &next], 2);
    let first = first.unwrap();
    assert_eq!(
        (
            first.install,
            first.exposed,
            first.at_install,
            first.after_score
        ),
        (0, 1, 5, 7)
    );
    let second = second.unwrap();
    assert_eq!(
        (
            second.install,
            second.score,
            second.points,
            second.after_score
        ),
        (2, 3, 7, 6)
    );
    let arcology = card("midnight_3_arcology", "C");
    assert!(bank.schedule([&arcology], 2)[0].is_none());
    let win = schedule::Bank { points: 5, ..bank };
    assert_eq!(win.schedule([&arcology], 2)[0].unwrap().points, 7);
}

#[test]
fn acceleration_requires_an_older_target_and_retains_its_physical_identity() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 1;
    v.corp.clicks = 1;
    v.corp.points = 5;
    for (name, handle) in [("remote1", "A"), ("remote2", "B")] {
        let mut agenda = card("offworld_office", handle);
        agenda.counters.advancement = 2;
        v.servers.push(Server {
            id: name.into(),
            root: vec![agenda],
            ..Default::default()
        });
    }
    v.servers[0].root[0].installed_this_turn = true;
    v.hand.push(card("seamless_launch", "launch"));
    v.offers = vec![credit(), action("play", &v.hand[0], 1)];
    for p in v.servers.iter().flat_map(|s| &s.root) {
        v.offers.push(action("advance", p, 1))
    }
    let ai = seat(&v, &memory);
    assert_eq!(ai.corp_target(&v.offers[1]).as_deref(), Some("B"));
    assert!(ai.fast_score().unwrap().wins);
    // With equally executable targets, a room iteration order change
    // cannot redirect the physical placement registered in memory.
    let mut tied = v.clone();
    tied.servers[0].root[0].installed_this_turn = false;
    for _ in 0..2 {
        let ai = seat(&tied, &memory);
        assert_eq!(ai.corp_target(&tied.offers[1]).as_deref(), Some("A"));
        let mut other = tied.offers[1].clone();
        other.credit_cost += 1;
        assert_eq!(ai.corp_target(&other), None);
        tied.servers.reverse();
    }

    // Only the action actually taken should leave an intent for a later
    // target prompt. Replaying a credit choice must drop the proposed plan.
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        ..Context::default()
    };
    let selected = decide(&v, &memory, ctx).unwrap();
    assert_eq!(selected.index, 1);
    let alternative = memory_after(&v, &memory, ctx, 0).unwrap();
    let mut prompt = position(Side::Corp, "choice");
    prompt.focus = Some(card("seamless_launch", "launch"));
    prompt.offers = v
        .servers
        .iter()
        .map(|s| Offer {
            pick_purpose: Some(PickPurpose::Advance),
            ..action("select", &s.root[0], 0)
        })
        .collect();
    assert_eq!(selected.memory.intent.follow(&prompt, ARCHITECT), Some(1));
    assert_eq!(alternative.intent.follow(&prompt, ARCHITECT), None);
    v.servers[1].root[0].cannot_score = true;
    assert!(seat(&v, &memory).fast_score().is_none());
}

fn install(p: &Seen, server: &str) -> Offer {
    Offer {
        server: Some(server.into()),
        ..action("play", p, 0)
    }
}

#[test]
fn a_later_scoring_window_splits_setup_between_savings_and_cards() {
    let mut v = position(Side::Corp, "action");
    v.runner.credits = 4;
    v.runner.limit = 5;
    v.runner.hand_size = 2;
    v.runner.deck = 18;
    v.rig.push(card("dzmz_optimizer", "discount"));
    v.servers.push(Server {
        id: "remote1".into(),
        ice: ["inner", "outer"]
            .map(|uid| rezzed_ice("whitespace", uid))
            .into(),
        ..Default::default()
    });
    let pool = List::from([(id("unity").unwrap(), 2), (id("mayfly").unwrap(), 1)]);
    let memory = Memory::default();
    let risk = |v: &Observation, turns| {
        let ai = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&pool),
                ..Default::default()
            },
        );
        ai.reveal_risk(
            &v.servers[0],
            defense::Layer::Current,
            0,
            turns,
            &card("superconducting_hub", "target"),
        )
    };
    // Three eligible copies in a shared pool of twenty. Count subsets
    // missing all three, independently of the planner's draw simulation.
    use crate::prizes::combinations;
    let chance = |seen| 1. - combinations(17, seen) / combinations(20, seen);
    // If no breaker is held, both extra draws can still find the
    // cheap singleton. On a miss it remains in the pool of eighteen.
    let late = |seen, draws: f64| chance(seen) + (1. - chance(seen)) * draws / (20 - seen) as f64;
    assert!((risk(&v, 0) - late(2, 2.)).abs() < 1e-9);
    assert!((risk(&v, 1) - chance(6)).abs() < 1e-9);
    // A hand at the limit can still draw and retain a useful breaker
    // through discard. Two preparation turns see four more cards.
    assert!((risk(&v, 2) - chance(8)).abs() < 1e-9);
    assert_eq!(risk(&v, 3), 1.);
    v.rig.clear();
    // Without the discount only the singleton fits today. After one
    // preparation turn the other two expire one draw earlier than it.
    assert!((risk(&v, 0) - 3. / 20.).abs() < 1e-9);
    assert!((risk(&v, 1) - late(5, 1.)).abs() < 1e-9);
}

#[test]
fn bioroid_breaks_and_an_approach_toll_compete_for_the_steal_click() {
    let mut v = position(Side::Corp, "action");
    v.runner.points = v.runner.goal - 2;
    v.runner.deck = 8;
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![rezzed_ice("bran_1_0", "ice")],
        root: vec![Seen {
            rezzed: true,
            ..card("manegarm_skunkworks", "gate")
        }],
        ..Default::default()
    });
    let pool = List::from([(id("sure_gamble").unwrap(), 8)]);
    let memory = Memory::default();
    let risk = |v: &Observation, name| {
        let ai = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&pool),
                ..Default::default()
            },
        );
        ai.reveal_risk(
            &v.servers[0],
            defense::Layer::Current,
            12,
            0,
            &card(name, "target"),
        )
    };
    v.runner.credits = 3;
    assert_eq!(risk(&v, "project_ingatan"), 0.);
    v.runner.credits = 4;
    assert_eq!(risk(&v, "project_ingatan"), 1.);
    assert_eq!(risk(&v, "melies_city_luxury_line"), 0.);
}

#[test]
fn a_flooded_hq_scores_the_payout_first_only_when_it_funds_the_last_window() {
    let mut v = position(Side::Corp, "action");
    v.turn = 3;
    v.corp.points = v.corp.goal - 5;
    v.corp.deck = 3;
    v.corp.clicks = 3;
    v.runner.credits = 30;
    v.runner.deck = 8;
    for name in ["hq", "rd", "remote1"] {
        v.servers.push(Server {
            id: name.into(),
            ice: vec![Seen {
                rezzed: name != "remote1",
                ..card("palisade", name)
            }],
            ..Default::default()
        });
    }
    v.hand = vec![
        card("offworld_office", "payout"),
        card("send_a_message", "prize"),
    ];
    v.offers = vec![
        credit(),
        Offer {
            kind: OfferKind::Draw,
            ..Default::default()
        },
    ];
    for agenda in &v.hand {
        v.offers.push(install(agenda, "remote1"));
        v.offers.push(install(agenda, "new"));
    }
    let mut prior = Memory::default();
    prior.knowledge.observe(&v, ARCHITECT, true);
    v.turn += 1;
    let pool = List::from([(id("sure_gamble").unwrap(), 3)]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&pool),
        ..Default::default()
    };
    for (credits, expected) in [(8, "payout"), (11, "prize")] {
        v.corp.credits = credits;
        let mut review = prior.clone();
        review.knowledge.observe(&v, ARCHITECT, true);
        let ai = Seat::new(&v, &review, ctx);
        let chosen = decide(&v, &prior, ctx).unwrap();
        assert_eq!(prior.knowledge.flood_turns(), 1);
        assert_eq!(ai.preferred(), Some(chosen.index));
        let a = &v.offers[chosen.index];
        assert_eq!(a.card.as_deref(), Some(expected));
        assert_eq!(a.server.as_deref(), Some("remote1"));
        if credits == 8 {
            let rez = defense::fee(&v.servers[2].ice[0]);
            let line = ai.bank().schedule([&v.hand[0], &v.hand[1]], rez);
            assert_eq!(
                line.map(|w| w.map(|w| (w.score, w.points))),
                [Some((1, 4)), Some((3, 7))]
            );
        }
    }
}

#[test]
fn opening_economy_is_compared_with_ice_even_at_the_lowest_level() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 5;
    v.corp.clicks = 3;
    v.corp.deck = 30;
    v.runner.hand_size = 5;
    v.hand = vec![
        card("palisade", "wall"),
        card("hedge_fund", "income"),
        card("predictive_planogram", "flex"),
    ];
    v.offers = vec![
        credit(),
        install(&v.hand[0], "rd"),
        action("play", &v.hand[2], 0),
        action("play", &v.hand[1], 5),
    ];
    let memory = Memory::default();
    for level in APPRENTICE..=ARCHITECT {
        let choose = |v: &Observation| {
            Seat::new(
                v,
                &memory,
                Context {
                    level,
                    ..Context::default()
                },
            )
            .preferred()
        };
        // Equal income priorities are resolved in menu order.
        assert_eq!(choose(&v), Some(2));
        v.corp.credits = 12;
        assert_eq!(choose(&v), Some(1));
        v.corp.credits = 5;
    }
}

#[test]
fn a_thin_hq_is_priced_after_the_defender_has_left_the_hand() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 7;
    v.corp.clicks = 3;
    v.corp.deck = 30;
    v.hand = vec![
        card("palisade", "wall"),
        card("hedge_fund", "income"),
        card("offworld_office", "agenda1"),
        card("offworld_office", "agenda2"),
        card("tithe", "tax"),
    ];
    v.offers = vec![
        credit(),
        action("play", &v.hand[1], 5),
        install(&v.hand[0], "hq"),
        install(&v.hand[4], "hq"),
    ];
    let memory = Memory::default();
    let list = List::default();
    let choose = |v: &Observation| {
        Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Context::default()
            },
        )
        .preferred()
    };
    assert_eq!(seat(&v, &memory).hq_after_install(), (0.5, 0.));
    assert_eq!(choose(&v), Some(2));
    // Even below the urgent 50% threshold a strong stop at 40%
    // outweighs income. With one fewer agenda, take the credits.
    v.hand.push(card("seamless_launch", "other"));
    assert_eq!(choose(&v), Some(2));
    v.hand[3] = card("public_trail", "operation");
    assert_eq!(choose(&v), Some(1));
}

#[test]
fn reserve_the_affordable_stop_behind_an_unaffordable_layer() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "run");
    v.corp.credits = 8;
    v.runner.clicks = 2;
    v.runner.hand_size = 5;
    let mut diversion = card("neural_katana", "A");
    // Include the real passage and consequence, just as an installed
    // layer does. A preview flag alone is not a damage instruction.
    diversion.subs = trace7_rules::observation::row::printed_rows(diversion.id.unwrap(), None);
    assert_eq!(diversion.subs[0].effect.damage, Some(3));
    v.offers = vec![action("rez", &diversion, 4)];
    v.servers = vec![
        Server {
            id: "rd".into(),
            ice: vec![diversion],
            ..Default::default()
        },
        Server {
            id: "remote1".into(),
            ice: vec![card("tollbooth", "B"), card("janus_1_0", "C")],
            root: vec![card("project_beale", "D")],
            ..Default::default()
        },
    ];
    v.run = Some(Run {
        server: "rd".into(),
        ice: Some(card("neural_katana", "A")),
        ..Default::default()
    });
    assert_eq!(seat(&v, &memory).rez(&v.offers[0]), 0);
    v.corp.credits = 12;
    assert!(seat(&v, &memory).rez(&v.offers[0]) > 0);
    v.corp.credits = 8;
    v.runner.hand_size = 2;
    assert!(seat(&v, &memory).rez(&v.offers[0]) > 0);
}

#[test]
fn a_buyout_tag_needs_a_payoff_and_a_credit_to_spare() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 2;
    v.corp.credits = 10;
    v.corp.deck = 18;
    v.runner.hand_size = 5;
    let tag = card("public_trail", "tag");
    v.offers = vec![action("play", &tag, 4), credit()];
    v.hand.push(tag);
    assert_eq!(seat(&v, &memory).preferred(), Some(1));
    v.hand.push(card("retribution", "trash"));
    assert_eq!(seat(&v, &memory).preferred(), Some(0));
    v.corp.credits = 4;
    assert_eq!(seat(&v, &memory).preferred(), Some(1));

    // A first-tag payout can cover the follow-up, but there still
    // needs to be an installed target to trash.
    v.corp.identity = Some(id("nbn_reality_plus").unwrap());
    assert_eq!(seat(&v, &memory).preferred(), Some(1));
    v.rig.push(card("corroder", "program"));
    assert_eq!(seat(&v, &memory).preferred(), Some(0));
    v.runner.tags = 1;
    assert_eq!(seat(&v, &memory).preferred(), Some(1));
}

#[test]
fn a_campaign_waits_for_the_corp_start_instead_of_rezzing_before_access() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "approach-server");
    v.active = Side::Runner;
    v.corp.credits = 10;
    let campaign = card("nico_campaign", "campaign");
    v.offers = vec![
        action("rez", &campaign, 2),
        Offer {
            kind: OfferKind::Continue,
            ..Default::default()
        },
    ];
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![campaign],
        ..Default::default()
    });
    v.run = Some(Run {
        server: "remote1".into(),
        phase: "approach-server",
        ..Default::default()
    });
    assert_eq!(seat(&v, &memory).preferred(), Some(1));
    v.run = None;
    v.active = Side::Corp;
    v.phase = "start-window";
    v.window = Some("start-window");
    v.corp.deck = 10;
    v.offers[0].rez.reaction = Some(trace7_rules::cards::Event::TurnStarted);
    assert_eq!(seat(&v, &memory).preferred(), Some(0));
}

#[test]
fn a_paid_mode_can_complete_a_two_hit_line_but_a_spent_tag_cannot_be_used_twice() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "action");
    v.runner.hand_size = 4;
    v.runner.tags = 1;
    v.corp.credits = 4;
    v.corp.clicks = 3;
    v.hand = vec![card("end_of_the_line", "A"), card("mindscaping", "B")];
    v.offers = vec![
        credit(),
        action("play", &v.hand[0], 3),
        action("play", &v.hand[1], 2),
    ];
    assert_eq!(
        seat(&v, &memory).corp_plan(&crate::Menu::default()),
        Some(0)
    );
    v.corp.credits = 5;
    v.corp.clicks = 2;
    assert_eq!(
        seat(&v, &memory).corp_plan(&crate::Menu::default()),
        Some(2)
    );
    v.hand[1] = card("end_of_the_line", "C");
    v.offers[2] = action("play", &v.hand[1], 3);
    v.corp.credits = 6;
    assert!(seat(&v, &memory).damage_plan().is_none());
    v.runner.tags = 2;
    assert_eq!(seat(&v, &memory).damage_plan(), Some(1));
}

#[test]
fn hq_discards_preserve_acceleration_and_prefer_a_redundant_copy() {
    let mut v = position(Side::Corp, "choice");
    v.hand = vec![
        card("seamless_launch", "first"),
        card("palisade", "wall"),
        card("offworld_office", "agenda"),
        card("manegarm_skunkworks", "upgrade"),
    ];
    v.offers = v
        .hand
        .iter()
        .map(|p| Offer {
            pick_purpose: Some(PickPurpose::Discard),
            ..action("select", p, 0)
        })
        .collect();
    for level in 0..ARCHITECT {
        assert_eq!(choose(&v, level).unwrap(), 3);
    }
    v.hand.push(card("palisade", "extra"));
    v.offers.push(Offer {
        pick_purpose: Some(PickPurpose::Discard),
        ..action("select", &v.hand[4], 0)
    });
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 1);
}

#[test]
fn a_free_rez_takes_the_costliest_offered_ice_even_when_the_pool_is_empty() {
    let mut v = position(Side::Corp, "choice");
    v.focus = Some(card("send_a_message", "scored"));
    v.offers = vec![
        Offer {
            kind: OfferKind::Choice,
            answer: Some(false),
            ..Default::default()
        },
        action("select", &card("tithe", "outer"), 0),
        action("select", &card("whitespace", "inner"), 0),
    ];
    assert_eq!(choose(&v, 1).unwrap(), 2);
    v.offers.pop();
    assert_eq!(choose(&v, 1).unwrap(), 1);
}

#[test]
fn when_the_runner_gets_the_reward_the_corp_denies_them_cash() {
    let mut v = position(Side::Corp, "choice");
    v.hand = vec![
        card("hedge_fund", "a"),
        card("palisade", "b"),
        card("send_a_message", "c"),
    ];
    v.offers = ["gain", "draw"]
        .into_iter()
        .map(|mode| Offer {
            kind: OfferKind::Choice,
            mode: Some(mode.into()),
            ..Default::default()
        })
        .collect();
    v.active = Side::Runner;
    v.focus = Some(card("wildcat_strike", "event"));
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 1);
    v.focus = Some(card("nbn_reality_plus", "identity"));
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 0);
}

#[test]
fn a_future_layer_uses_all_printed_rows_and_the_destinations_strength_bonus() {
    let mut v = position(Side::Corp, "action");
    v.rig = vec![card("unity", "decoder"), card("cleaver", "fracter")];
    v.hand = vec![card("whitespace", "gate"), card("palisade", "wall")];
    let hq = Server {
        id: "hq".into(),
        ..Default::default()
    };
    let remote = Server {
        id: "remote".into(),
        ..Default::default()
    };
    let memory = Memory::default();
    let seat = Seat::new(
        &v,
        &memory,
        Context {
            level: APPRENTICE,
            ..Default::default()
        },
    );
    assert_eq!(seat.install_threat(&v.hand[0], &remote), 2.);
    assert!(seat.install_threat(&v.hand[1], &remote) > seat.install_threat(&v.hand[1], &hq));
}

#[test]
fn the_corp_keeps_an_upgrade_slot_open_on_a_defended_scoring_remote() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 2;
    v.corp.credits = 15;
    v.corp.deck = 20;
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![card("bran_1_0", "defender")],
        ..Default::default()
    });
    v.hand = vec![
        card("offworld_office", "agenda"),
        card("manegarm_skunkworks", "gate"),
    ];
    v.offers = vec![
        install(&v.hand[0], "remote1"),
        install(&v.hand[1], "remote1"),
        credit(),
    ];
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 1);
    v.servers[0]
        .root
        .push(card("manegarm_skunkworks", "previous"));
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 0);
}

#[test]
fn an_unprotected_central_with_live_multiaccess_comes_before_extra_income() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 3;
    v.corp.credits = 9;
    v.corp.deck = 25;
    v.rig = vec![card("conduit", "virus")];
    v.servers = vec![Server {
        id: "rd".into(),
        ..Default::default()
    }];
    v.hand = vec![card("palisade", "wall"), card("hedge_fund", "money")];
    v.offers = vec![
        action("play", &v.hand[1], 5),
        install(&v.hand[0], "rd"),
        credit(),
    ];
    assert_eq!(choose(&v, 1).unwrap(), 1);
    v.rig.clear();
    assert_eq!(choose(&v, 1).unwrap(), 0);
}

#[test]
fn the_corp_does_not_open_a_click_asset_when_there_is_no_click_left() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 5;
    v.corp.deck = 20;
    let mine = card("regolith_mining_license", "mine");
    v.offers = vec![
        action("rez", &mine, 2),
        Offer {
            kind: OfferKind::EndTurn,
            ..Default::default()
        },
    ];
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![mine],
        ..Default::default()
    });
    v.corp.clicks = 1;
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 0);
    v.corp.clicks = 0;
    assert_eq!(choose(&v, APPRENTICE).unwrap(), 1);
}

#[test]
fn a_staged_ambush_only_shows_counters_an_unscored_agenda_could_need() {
    let mut v = position(Side::Corp, "action");
    v.corp.points = 6;
    v.runner.points = 6;
    v.corp.credits = 12;
    v.corp.deck = 9;
    let ice = rezzed_ice("palisade", "wall");
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![ice],
        root: vec![Seen {
            installed_this_turn: true,
            ..card("urtica_cipher", "ambush")
        }],
        ..Default::default()
    });
    let memory = Memory::default();
    let opponent = List::from([(id("sure_gamble").unwrap(), 8)]);
    for target in [
        "elivagar_bifurcation",
        "project_ingatan",
        "offworld_office",
        "melies_city_luxury_line",
    ] {
        let own = List::from([
            (id("hedge_fund").unwrap(), 8),
            (id("palisade").unwrap(), 1),
            (id("urtica_cipher").unwrap(), 1),
            (id(target).unwrap(), 1),
        ]);
        for shown in [1, 2] {
            v.corp.clicks = 3 - shown;
            v.servers[0].root[0].counters.advancement = shown - 1;
            let x = Seat::new(
                &v,
                &memory,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    own: Some(&own),
                    opponent: Some(&opponent),
                    ..Default::default()
                },
            );
            let s = &v.servers[0];
            assert_eq!(
                x.plausible_decoy(s, &s.root[0]),
                target == "melies_city_luxury_line" || target == "offworld_office" && shown == 1,
                "{target} with {shown} visible"
            );
        }
    }
}

#[test]
fn a_campaign_disguises_an_ambush_only_until_the_first_advancement() {
    let memory = Memory::default();
    let opponent = List::from([(id("sure_gamble").unwrap(), 9)]);
    for (trap, cover) in [
        ("urtica_cipher", "nico_campaign"),
        ("cerebral_overwriter", "nico_campaign"),
        ("cerebral_overwriter", "clearinghouse"),
        ("cerebral_overwriter", "idiosyncresis"),
    ] {
        let mut v = position(Side::Corp, "action");
        v.corp.deck = 9;
        v.corp.clicks = 3;
        v.corp.credits = 7;
        v.runner.hand_size = 1;
        v.hand.push(card(trap, "hidden"));
        v.servers.push(Server {
            id: "remote1".into(),
            ice: vec![card("hadrians_wall", "wall")],
            ..Default::default()
        });
        let own = List::from([
            (id("hedge_fund").unwrap(), 8),
            (id("hadrians_wall").unwrap(), 1),
            (id(trap).unwrap(), 1),
            (id(cover).unwrap(), 1),
        ]);
        let context = Context {
            level: ARCHITECT,
            practice: true,
            own: Some(&own),
            opponent: Some(&opponent),
            ..Default::default()
        };
        let x = Seat::new(&v, &memory, context);
        let counters_pay = cover != "nico_campaign";
        assert_eq!(
            x.rank(&install(&v.hand[0], "remote1")) > 0,
            counters_pay || trap == "urtica_cipher",
            "{trap} with {cover}"
        );
        v.servers[0].root.push(v.hand.pop().unwrap());
        v.corp.clicks -= 1;
        let x = Seat::new(&v, &memory, context);
        assert_eq!(
            x.advance_decoy(&action("advance", &v.servers[0].root[0], 1)) > 0,
            counters_pay,
            "{trap} with {cover}"
        );
    }
}

#[test]
fn add_a_counter_to_a_core_ambush_only_at_a_funded_threshold() {
    let memory = Memory::default();
    let mut v = position(Side::Corp, "action");
    let mut trap = card("reboot_cerebral_overwriter", "hidden");
    trap.counters.advancement = 3;
    let advance = action("advance", &trap, 1);
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![trap],
        ..Default::default()
    });
    v.runner.hand_size = 5;
    for (limit, credits, worth_it) in [(5, 4, false), (4, 4, true), (4, 3, false)] {
        v.runner.limit = limit;
        v.corp.credits = credits;
        assert_eq!(seat(&v, &memory).advance_decoy(&advance) > 0, worth_it);
    }
}

#[test]
fn compare_the_current_run_payout_with_the_other_rooms_score_budget() {
    let mut v = position(Side::Corp, "response");
    v.active = Side::Runner;
    v.corp.deck = 12;
    v.runner.clicks = 1;
    v.runner.hand_size = 4;
    v.rig
        .extend([card("corroder", "breaker"), card("desperado", "income")]);
    let wall = card("ice_wall", "outer");
    let rez = action("rez", &wall, 1);
    v.run = Some(Run {
        server: "archives".into(),
        ice: Some(wall.clone()),
        ..Default::default()
    });
    v.servers.push(Server {
        id: "archives".into(),
        ice: vec![wall],
        ..Default::default()
    });
    let mut gate = rezzed_ice("n_pot", "defense");
    let memory = Memory::default();
    gate.subs = trace7_rules::observation::row::printed_rows(
        gate.id.unwrap(),
        Some(seat(&v, &memory).agenda_stats(v.runner.hand_size)),
    );
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![card("project_vitruvius", "agenda")],
        ice: vec![gate],
        ..Default::default()
    });
    // A free success buys the third credit for the remote. Paying to
    // break or giving up this payout both leave the Runner a credit shy.
    v.runner.credits = 2;
    v.corp.credits = 4;
    assert!(seat(&v, &memory).ice_rez(&rez) > 0);
    // The remote already holds. Spending one now postpones the score
    // and buys the Runner a full turn to earn that missing credit.
    v.runner.credits = 1;
    v.corp.credits = 3;
    assert_eq!(seat(&v, &memory).ice_rez(&rez), 0);

    // Five advances require at least two Corp turns. Price the extra
    // Runner turn and the five-credit steal, including the payout for
    // the second success. Both decisions should still reverse.
    v.servers[1].root[0] = card("bellona", "agenda");
    v.runner.credits = 2;
    v.corp.credits = 5;
    let x = seat(&v, &memory);
    let site = &v.servers[1];
    let mut after = x.balances();
    after.corp -= 1;
    let paid = x.contest_timing(site, &site.root[0], after).unwrap();
    assert_eq!((paid.score, paid.contest), (Some(2), Some(2)));
    assert!(x.ice_rez(&rez) > 0);
    v.runner.credits = 1;
    v.corp.credits = 4;
    assert_eq!(seat(&v, &memory).ice_rez(&rez), 0);
}

fn operation_board(operation: &str, credits: i16, deck: &[&str]) -> trace7_rules::Game {
    let position: trace7_rules::puzzle::Position = serde_json::from_value(serde_json::json!({
        "id":"corp-decision","side":"corp","clicks":2,
        "target":{"kind":"score","card":"send_a_message"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":credits,
                "hand":[operation,"send_a_message"],"deck":deck},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"deck":["sure_gamble"]},
    }))
    .unwrap();
    let mut g = position.open().unwrap();
    g.phase = trace7_rules::Phase::Action;
    g
}

// Apply the actual legal action, including any follow-up prompts, rather
// than treating the predicted payout or discarded card as an outcome.
fn corp_click(g: &mut trace7_rules::Game) -> trace7_rules::Action {
    use trace7_rules::{Action, Phase};
    let mut memory = Memory::default();
    for _ in 0..4 {
        if g.phase != Phase::Response {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.phase, Phase::Action);
    let mut played = None;
    for _ in 0..4 {
        let menu = g.actions();
        let board = g.observe(Side::Corp, &menu).unwrap();
        let pick = decide(
            &board,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                ..Context::default()
            },
        )
        .unwrap();
        memory = pick.memory;
        let action = menu[pick.index].clone();
        played.get_or_insert_with(|| action.clone());
        g.apply(action).unwrap();
        if g.phase != Phase::Choice {
            break;
        }
    }
    assert_ne!(g.phase, Phase::Choice);
    played.unwrap()
}

#[test]
fn retribution_targets_extra_access_when_removing_a_fracter_would_close_no_route() {
    use trace7_rules::Action;
    let p: trace7_rules::puzzle::Position = serde_json::from_value(serde_json::json!({
        "id":"deny-hq","side":"corp","clicks":1,
        "target":{"kind":"score","card":"orbital_superiority"},
        "corp":{"identity":"nbn_reality_plus","credits":3,
                "hand":["orbital_superiority","hedge_fund","retribution"],"deck":vec!["hedge_fund"; 8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"tags":1,
                  "deck":vec!["sure_gamble"; 8]},
        "servers":[{"id":"hq","ice":["ballista"]}],
        "rig":["principia","docklands_pass"]
    })).unwrap();
    let mut g = p.open().unwrap();
    g.phase = trace7_rules::Phase::Action;
    let play = g.corp.hand[2].uid;
    let target = g.rig[1].uid;
    assert!(matches!(corp_click(&mut g), Action::Play {uid,..} if uid == play));
    assert!(g.runner.discard.iter().any(|p| p.uid == target));
}

#[test]
fn trashing_a_duplicate_breaker_does_not_close_the_scoring_remote() {
    let mut v = position(Side::Corp, "choice");
    v.focus = Some(card("retribution", "operation"));
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![rezzed_ice("whitespace", "gate")],
        ..Default::default()
    });
    v.rig = vec![card("docklands_pass", "access"), card("unity", "one")];
    v.offers = v
        .rig
        .iter()
        .map(|p| Offer {
            pick_purpose: Some(PickPurpose::Trash),
            ..action("select", p, 0)
        })
        .collect();
    let memory = Memory::default();
    assert_eq!(seat(&v, &memory).preferred(), Some(1));
    v.rig.push(card("unity", "two"));
    assert_eq!(seat(&v, &memory).preferred(), Some(0));
}

#[test]
fn draw_a_spare_before_an_income_operation_would_expose_an_agenda_in_archives() {
    use trace7_rules::Action;
    let mut g = operation_board(
        "hansei_review",
        7,
        &["urtica_cipher", "hedge_fund", "hedge_fund"],
    );
    let op = g.corp.hand[0].uid;
    let agenda = g.corp.hand[1].uid;
    let spare = g.corp.deck[0].uid;
    assert_eq!(corp_click(&mut g), Action::Draw);
    assert!(matches!(corp_click(&mut g), Action::Play {uid,..} if uid == op));
    assert!(g.corp.discard.iter().any(|p| p.uid == spare));
    assert!(g.corp.hand.iter().any(|p| p.uid == agenda));
}

#[test]
fn flexible_income_refills_a_small_hq_but_does_not_exhaust_rd() {
    for scarce in [false, true] {
        let mut g = operation_board(
            "predictive_planogram",
            9,
            &vec!["hedge_fund"; if scarce { 2 } else { 8 }],
        );
        g.runner.tags = u16::from(scarce);
        let op = g.corp.hand[0].uid;
        assert!(matches!(corp_click(&mut g), trace7_rules::Action::Play {uid,..} if uid==op));
        assert_eq!(g.corp.credits, if scarce { 12 } else { 9 });
        assert_eq!(g.corp.hand.len(), if scarce { 1 } else { 4 });
    }
}

#[test]
fn save_the_complete_agenda_defense_before_spending_on_another_server() {
    let mut v = position(Side::Corp, "approach-ice");
    v.runner.clicks = 2;
    v.active = Side::Runner;
    v.servers = vec![
        Server {
            id: "hq".into(),
            ice: vec![card("palisade", "gate")],
            ..Default::default()
        },
        Server {
            id: "remote1".into(),
            ice: vec![card("whitespace", "inner"), card("palisade", "outer")],
            root: vec![card("offworld_office", "score")],
            ..Default::default()
        },
    ];
    let fee = defense::fee(&v.servers[0].ice[0]);
    v.run = Some(Run {
        server: "hq".into(),
        ice: Some(card("palisade", "gate")),
        ..Default::default()
    });
    v.offers = vec![
        action("rez", &v.servers[0].ice[0], fee),
        Offer {
            kind: OfferKind::Continue,
            ..Default::default()
        },
    ];
    let reserve = v.servers[1].ice.iter().map(defense::fee).sum::<i64>();
    for level in [APPRENTICE, 1] {
        v.corp.credits = reserve + fee - 1;
        assert_eq!(choose(&v, level).unwrap(), 1);
        v.corp.credits += 1;
        assert_eq!(choose(&v, level).unwrap(), 0);
    }
}

#[test]
fn a_transaction_can_free_the_last_click_for_a_draw_but_not_displace_a_useful_play() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 2;
    v.corp.credits = 9;
    v.corp.limit = 5;
    v.corp.deck = 12;
    v.hand.push(card("hedge_fund", "income"));
    let mut mine = card("regolith_mining_license", "mine");
    mine.rezzed = true;
    mine.counters.credit = 9;
    v.offers = vec![
        credit(),
        Offer {
            kind: OfferKind::Draw,
            click_cost: 1,
            ..Default::default()
        },
        action("play", &v.hand[0], 5),
        Offer {
            click_cost: 1,
            ..action("ability", &mine, 0)
        },
    ];
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![mine],
        ..Default::default()
    });
    let pool = List::from([(id("sure_gamble").unwrap(), 8)]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        opponent: Some(&pool),
        ..Default::default()
    };
    let choice = |v: &Observation| decide(v, &Memory::default(), ctx).unwrap().index;
    assert_eq!(choice(&v), 1);
    v.hand.push(card("palisade", "wall"));
    v.offers.push(install(&v.hand[1], "rd"));
    assert_eq!(choice(&v), 2);
}

#[test]
fn draw_before_an_income_play_only_if_it_remains_legal_after_the_draw() {
    let opponent = List::from([(id("sure_gamble").unwrap(), 8)]);
    for (print, first) in [("hedge_fund", "draw"), ("petty_cash", "play")] {
        let mut v = position(Side::Corp, "action");
        v.corp.clicks = 3;
        v.corp.limit = 5;
        v.corp.credits = 5;
        v.corp.deck = 8;
        v.hand.push(card(print, "income"));
        v.offers = vec![
            credit(),
            action(
                "play",
                &v.hand[0],
                i64::from(v.hand[0].id.unwrap().card().cost.unwrap()),
            ),
            Offer {
                kind: OfferKind::Draw,
                click_cost: 1,
                ..Default::default()
            },
        ];
        let context = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&opponent),
            ..Default::default()
        };
        let pick = decide(&v, &Memory::default(), context).unwrap();
        assert_eq!(v.offers[pick.index].kind, first, "{print}");
    }
}

#[test]
fn stage_behind_a_wall_unless_a_revealed_breaker_can_be_installed() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 8;
    v.corp.clicks = 3;
    v.corp.deck = 20;
    v.runner.credits = 9;
    v.runner.hand_size = 4;
    v.hand = vec![card("orbital_superiority", "agenda")];
    v.servers = vec![Server {
        id: "remote1".into(),
        ice: vec![Seen {
            strength: Some(4),
            ..card("palisade", "gate")
        }],
        ..Default::default()
    }];
    v.offers = vec![install(&v.hand[0], "remote1"), credit()];
    let opponent = List::from([(id("mayfly").unwrap(), 1), (id("sure_gamble").unwrap(), 3)]);
    let stage = |v: &Observation| {
        let context = Context {
            level: ARCHITECT,
            practice: true,
            opponent: Some(&opponent),
            ..Default::default()
        };
        let mut memory = Memory::default();
        memory.knowledge.observe(v, ARCHITECT, true);
        Seat::new(v, &memory, context).rank(&v.offers[0]) > 0
    };
    assert!(stage(&v));
    v.reveals.push(card("mayfly", "known"));
    assert!(!stage(&v));
    v.rig
        .extend([card("magnum_opus", "opus"), card("garrote", "garrote")]);
    assert!(stage(&v));
}

#[test]
fn spare_ice_guards_an_agenda_in_archives_or_an_open_income_run() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 1;
    v.corp.credits = 5;
    v.corp.deck = 20;
    v.hand.push(card("ping", "spare"));
    for name in ["hq", "rd", "remote1", "archives"] {
        v.servers.push(Server {
            id: name.into(),
            ice: if name == "archives" {
                vec![]
            } else {
                vec![rezzed_ice("palisade", name)]
            },
            ..Default::default()
        });
        v.offers.push(install(&v.hand[0], name));
    }
    v.offers.push(credit());
    let own = List::from([(id("ping").unwrap(), 3), (id("nico_campaign").unwrap(), 3)]);
    let protects_archives = |v: &Observation| {
        let pick = decide(
            v,
            &Memory::default(),
            Context {
                level: ARCHITECT,
                practice: true,
                own: Some(&own),
                ..Default::default()
            },
        )
        .unwrap();
        v.offers[pick.index].server.as_deref() == Some("archives")
    };
    assert!(!protects_archives(&v));
    let mut team = card("red_team", "team");
    team.counters.credit = 12;
    v.rig.push(team);
    assert!(protects_archives(&v));
    v.rig.clear();
    v.corp.discard.push(card("send_a_message", "agenda"));
    assert!(protects_archives(&v));
}

fn expect_risk(actual: (f64, f64), hit: f64, win: f64) {
    assert!((actual.0 - hit).abs() < 1e-10, "hit: {actual:?}");
    assert!((actual.1 - win).abs() < 1e-10, "win: {actual:?}");
}

// agendaRisk:15
#[test]
fn multiaccess_can_win_with_a_pair_in_hq_but_cannot_steal_the_same_card_twice() {
    let mut v = position(Side::Corp, "action");
    v.runner.goal = 6;
    v.runner.scored.push(card("send_a_message", "stolen"));
    v.runner.points = i64::from(v.runner.scored[0].id.unwrap().card().points.unwrap());
    assert_eq!(v.runner.goal - v.runner.points, 3);
    v.hand = vec![
        card("offworld_office", "office"),
        card("greenmail", "small"),
        card("hedge_fund", "operation"),
        card("hedge_fund", "other"),
    ];
    let memory = Memory::default();
    let x = seat(&v, &memory);
    expect_risk(x.hq_risk(None, 1), 0.5, 0.);
    expect_risk(x.hq_risk(None, 2), 5. / 6., 1. / 6.);
    expect_risk(x.hq_risk(None, 10), 1., 1.);
    expect_risk(x.hq_risk(Some(&v.hand[2]), 2), 1., 1. / 3.);
    expect_risk(x.hq_risk(Some(&v.hand[0]), 2), 2. / 3., 0.);
    expect_risk(x.hq_risk(None, 2), 5. / 6., 1. / 6.);
}

// agendaRisk:37
#[test]
fn rd_risk_uses_the_accounted_list_not_the_order_of_the_actual_deck() {
    let position: trace7_rules::puzzle::Position = serde_json::from_value(serde_json::json!({
        "id":"rd-risk","side":"corp","clicks":2,
        "target":{"kind":"score","card":"offworld_office"},
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,
                "hand":["greenmail"],"scored":["greenmail"],"discard":["offworld_office"],
                "deck":["greenmail","send_a_message","hedge_fund","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,
                  "deck":["sure_gamble"],"scored":["send_a_message"]},
        "servers":[{"id":"remote1","root":["offworld_office"]}]
    }))
    .unwrap();
    let mut game = position.open().unwrap();
    game.phase = trace7_rules::Phase::Action;
    let view = |g: &trace7_rules::Game| {
        let mut v = g.observe(Side::Corp, &g.actions()).unwrap();
        v.runner.goal = 6;
        v
    };
    let own = List::from([
        (id("greenmail").unwrap(), 3),
        (id("send_a_message").unwrap(), 2),
        (id("offworld_office").unwrap(), 2),
        (id("hedge_fund").unwrap(), 2),
    ]);
    let memory = Memory::default();
    let risk = |v: &Observation, n| {
        Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                own: Some(&own),
                ..Context::default()
            },
        )
        .rd_risk(n)
    };
    let v = view(&game);
    expect_risk(risk(&v, 1).unwrap(), 0.5, 0.25);
    expect_risk(risk(&v, 2).unwrap(), 5. / 6., 0.5);
    game.corp.deck.reverse();
    let mut reversed = view(&game);
    assert_eq!(risk(&v, 2), risk(&reversed, 2));
    assert_eq!(seat(&v, &memory).rd_risk(2), None);
    reversed.corp.deck += 1;
    assert_eq!(risk(&reversed, 1), None);
}

// agendaRisk:86
#[test]
fn archives_combines_all_agendas_but_each_remote_only_exposes_its_own_root() {
    let mut v = position(Side::Corp, "action");
    v.runner.goal = 6;
    v.runner.scored.push(card("send_a_message", "stolen"));
    v.runner.points = 3;
    v.corp.discard = vec![
        card("greenmail", "discard-a"),
        card("offworld_office", "discard-b"),
        card("palisade", "discard-c"),
    ];
    let memory = Memory::default();
    for (id, print, draws, hit, win) in [
        ("archives", None, 1, 1., 1.),
        ("remote1", Some("greenmail"), 3, 1., 0.),
        ("remote2", Some("send_a_message"), 1, 1., 1.),
        ("remote3", Some("nico_campaign"), 1, 0., 0.),
        ("hq", None, 2, 0., 0.),
    ] {
        v.servers.push(Server {
            id: id.into(),
            root: print.map(|p| card(p, id)).into_iter().collect(),
            ..Default::default()
        });
        let site = v.servers.last().unwrap();
        expect_risk(
            seat(&v, &memory)
                .breach_risk(site, draws, |_| true)
                .unwrap(),
            hit,
            win,
        );
    }
}

#[test]
fn a_click_breakable_outer_layer_never_promises_a_locked_scoring_window() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 18;
    v.runner.credits = 19;
    v.hand.push(card("bran_1_0", "outer"));
    v.rig.push(card("red_team", "team"));
    v.servers.push(Server {
        id: "rd".into(),
        ice: vec![card("bran_1_0", "inner")],
        ..Default::default()
    });
    let memory = Memory::default();
    let x = seat(&v, &memory);
    let single = x.guard(&v.servers[0], 18);
    let both = x.coverage_after(&v.servers[0], 17, Some(&v.hand[0]));
    assert_eq!(single.tax, 4.5);
    assert_eq!(both.tax, 9.);
    assert!(!single.stop && !both.stop);
}

#[test]
fn opening_a_scoring_remote_requires_both_the_rez_and_all_advances() {
    let mut v = position(Side::Corp, "action");
    v.corp.limit = 5;
    v.corp.deck = 16;
    v.corp.clicks = 3;
    v.runner.credits = 6;
    v.hand = vec![
        card("palisade", "wall"),
        card("offworld_office", "one"),
        card("offworld_office", "two"),
    ];
    v.servers.push(Server {
        id: "hq".into(),
        ..Default::default()
    });
    v.offers = vec![
        install(&v.hand[0], "hq"),
        install(&v.hand[0], "new"),
        install(&v.hand[1], "new"),
        credit(),
    ];
    let pool = List::from([(id("unity").unwrap(), 1)]);
    let pick = |v: &Observation| {
        let ctx = Context {
            level: ARCHITECT,
            opponent: Some(&pool),
            practice: true,
            ..Default::default()
        };
        decide(v, &Memory::default(), ctx).unwrap().index
    };
    // Pay three for the wall and four to advance, including one today.
    v.corp.credits = 6;
    assert_eq!(v.offers[pick(&v)].server.as_deref(), Some("hq"));
    v.corp.credits = 7;
    assert_eq!(pick(&v), 1);
    let wall = v.hand.remove(0);
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![wall],
        ..Default::default()
    });
    v.corp.clicks = 2;
    v.offers = vec![
        install(&v.hand[0], "remote1"),
        install(&v.hand[1], "new"),
        credit(),
    ];
    let stage = &v.offers[pick(&v)];
    assert_eq!(stage.id, v.hand[0].id);
    assert_eq!(stage.server.as_deref(), Some("remote1"));
}

#[test]
fn draw_first_reserves_a_click_for_immediate_losses_not_for_every_bonus_access() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 3;
    v.corp.limit = 5;
    v.corp.deck = 10;
    v.runner.points = v.runner.goal - 2;
    v.hand = vec![card("palisade", "wall")];
    v.rig.push(card("docklands_pass", "access"));
    let own = List::from([
        (id("palisade").unwrap(), 1),
        (id("offworld_office").unwrap(), 1),
        (id("hedge_fund").unwrap(), 9),
    ]);
    let pool = List::from([(id("unity").unwrap(), 1)]);
    let ctx = Context {
        level: ARCHITECT,
        own: Some(&own),
        opponent: Some(&pool),
        practice: true,
        ..Default::default()
    };
    let memory = Memory::default();
    let seat = Seat::new(&v, &memory, ctx);
    assert_eq!(seat.installed_accesses("hq"), 2.);
    assert!(!seat.urgent_central("hq"));
    assert!(seat.urgent_central("rd"));
    v.runner.points -= 1;
    assert!(!Seat::new(&v, &memory, ctx).urgent_central("rd"));
}

// agendaRisk:67
#[test]
fn bonus_accesses_stack_but_a_run_event_cannot_borrow_a_programs_counter_pool() {
    let mut v = position(Side::Corp, "action");
    v.runner.active_identity = Some(id("mercury_chrome_libertador").unwrap());
    let mut conduit = card("conduit", "run");
    conduit.counters.virus = 3;
    let mut hardware = card("the_twinning", "bank");
    hardware.counters.power = 3;
    v.rig = vec![conduit, hardware, card("docklands_pass", "hq")];
    let m = Memory::default();
    assert_eq!(seat(&v, &m).installed_accesses("hq"), 5.);
    assert_eq!(seat(&v, &m).installed_accesses("rd"), 7.);
    let program = trace7_rules::definition(id("conduit").unwrap()).unwrap();
    let event = trace7_rules::definition(id("jailbreak").unwrap()).unwrap();
    let (_, activated) = program.run_abilities().next().unwrap();
    let played = event.play_runs().next().unwrap();
    v.rig.push(card("conduit", "empty"));
    for (via, handle, step, expected) in [
        ("conduit", "run", activated, 7.),
        ("conduit", "empty", activated, 4.),
        ("jailbreak", "event", played, 5.),
    ] {
        v.run = Some(Run {
            instruction: Some(*step.run),
            source: Some(id(via).unwrap()),
            source_handle: Some(handle.into()),
            server: "rd".into(),
            ..Default::default()
        });
        assert_eq!(seat(&v, &m).installed_accesses("rd"), expected);
        v.side = Side::Runner;
        assert_eq!(
            seat(&v, &m).access_width(true, step.run.extra_access, Some(id(via).unwrap())),
            expected as i64
        );
        v.side = Side::Corp;
    }
}

#[test]
fn both_seats_distinguish_neutral_breach_from_success_and_apply_the_multiaccess_threshold_last() {
    let mut v = position(Side::Corp, "run");
    v.runner.active_identity = Some(id("mercury_chrome_libertador").unwrap());
    // Medium and Corroder occupy two MU, leaving two for Deep Data Mining.
    v.rig = vec![
        card("pretty_mary_da_silva", "mary"),
        card("medium", "virus"),
        card("manuel_lattes_de_moura", "tags"),
        card("corroder", "breaker"),
    ];
    assert_eq!(v.unused_memory(), 2);
    v.rig[1].counters.virus = 1;
    let mut grid = card("crisium_grid", "grid");
    grid.rezzed = true;
    v.servers = vec![Server {
        id: "rd".into(),
        root: vec![grid],
        ..Default::default()
    }];
    let m = Memory::default();
    for (event, blocked, broke, tagged, expected) in [
        ("jailbreak", true, true, false, 1),
        ("jailbreak", true, false, false, 3),
        ("jailbreak", true, true, true, 3),
        ("jailbreak", false, true, false, 4),
        ("deep_data_mining", true, true, false, 1),
        ("deep_data_mining", false, true, false, 5),
    ] {
        let via = id(event).unwrap();
        let run = *definition(via).unwrap().play_runs().next().unwrap().run;
        v.servers[0].root[0].suppressed = !blocked;
        v.runner.tags = i64::from(tagged);
        v.run = Some(Run {
            server: "rd".into(),
            instruction: Some(run),
            source: Some(via),
            broke_subroutine: broke,
            ..Default::default()
        });
        v.side = Side::Corp;
        assert_eq!(
            seat(&v, &m).installed_accesses("rd"),
            expected as f64,
            "{event}"
        );
        v.side = Side::Runner;
        let x = seat(&v, &m);
        let access = run.extra_access.on_arrival(x.arrival_succeeds("rd"));
        assert_eq!(x.access_width(true, access, Some(via)), expected, "{event}");
    }
}

#[test]
fn the_first_advance_refund_is_funded_upfront_and_counted_once_across_turns() {
    let mut v = position(Side::Corp, "action");
    v.corp.active_identity = Some(id("weyland_consortium_built_to_last").unwrap());
    v.corp.deck = 15;
    v.corp.limit = 5;
    v.hand = vec![
        card("send_a_message", "long"),
        card("off_the_books", "short"),
        card("hedge_fund", "a"),
        card("hedge_fund", "b"),
        card("hedge_fund", "c"),
    ];
    v.servers = vec![
        Server {
            id: "remote1".into(),
            ice: vec![card("palisade", "wall")],
            ..Default::default()
        },
        Server {
            id: "hq".into(),
            ..Default::default()
        },
    ];
    let memory = Memory::default();
    let pool = List::from([(id("sure_gamble").unwrap(), 8)]);
    let commits = |v: &mut Observation, slot: usize, extra: i64, clicks: i64| {
        v.corp.credits = 3 + extra;
        v.corp.clicks = clicks;
        let s = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                opponent: Some(&pool),
                practice: true,
                ..Default::default()
            },
        );
        let target = &v.hand[slot];
        s.stage_agenda(target.id, printed(target).unwrap(), &v.servers[0]) > 0
    };
    // A five-advance score starts today and needs three more credits tomorrow.
    assert!(!commits(&mut v, 0, 2, 3));
    assert!(commits(&mut v, 0, 3, 3));
    // A three-advance score starts tomorrow and needs one spendable credit.
    assert!(!commits(&mut v, 1, 0, 1));
    assert!(commits(&mut v, 1, 1, 1));
    assert!(commits(&mut v, 1, 0, 2));
    v.runner.points = v.runner.goal - 3;
    assert!(commits(&mut v, 0, 2, 3));
    v.servers[1].ice.push(rezzed_ice("palisade", "hq"));
    assert!(!commits(&mut v, 0, 2, 3));
}

#[test]
fn pressure_from_a_third_agenda_can_justify_a_contestable_remote_but_not_a_winning_steal() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 14;
    v.corp.clicks = 3;
    v.corp.limit = 5;
    v.corp.deck = 16;
    v.runner.credits = 5;
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![card("bran_1_0", "outer")],
        ..Default::default()
    });
    v.hand = vec![card("offworld_office", "a"), card("offworld_office", "b")];
    v.offers = vec![install(&v.hand[0], "remote1"), credit()];
    let pool = List::from([(id("sure_gamble").unwrap(), 8)]);
    let ctx = Context {
        practice: true,
        level: ARCHITECT,
        opponent: Some(&pool),
        ..Default::default()
    };
    let commit = |v: &Observation| decide(v, &Memory::default(), ctx).unwrap().index == 0;
    assert!(!commit(&v));
    v.hand.push(card("offworld_office", "c"));
    assert!(commit(&v));
    v.runner.points = v.runner.goal - 2;
    assert!(!commit(&v));
}

#[test]
fn a_long_score_can_split_hq_only_when_funded_and_harder_to_reach() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 3;
    v.corp.limit = 5;
    v.corp.deck = 16;
    v.runner.credits = 3;
    v.runner.hand_size = 3;
    v.runner.deck = 8;
    v.servers = vec![
        Server {
            id: "remote1".into(),
            ice: vec![card("bran_1_0", "wall")],
            ..Default::default()
        },
        Server {
            id: "hq".into(),
            ..Default::default()
        },
    ];
    v.hand = vec![
        card("send_a_message", "long"),
        card("offworld_office", "short"),
        card("hedge_fund", "1"),
        card("hedge_fund", "2"),
        card("hedge_fund", "3"),
    ];
    let pool = List::from([
        (id("sure_gamble").unwrap(), 8),
        (id("tailgate").unwrap(), 3),
    ]);
    let ctx = Context {
        practice: true,
        level: ARCHITECT,
        opponent: Some(&pool),
        ..Default::default()
    };
    let commits = |v: &Observation, slot: usize| {
        let p = &v.hand[slot];
        Seat::new(v, &Memory::default(), ctx).stage_agenda(p.id, printed(p).unwrap(), &v.servers[0])
            > 0
    };
    v.corp.credits = 4 + defense::fee(&v.servers[0].ice[0]);
    assert!(!commits(&v, 0));
    v.corp.credits += 1;
    assert!(commits(&v, 0));
    assert!(!commits(&v, 1));
    v.hand.push(card("seamless_launch", "advance"));
    assert!(!commits(&v, 0));
    v.hand.pop();
    v.runner.credits = 5;
    assert!(!commits(&v, 0));
    v.runner.credits = 3;
    v.servers[1].ice.push(rezzed_ice("palisade", "hq"));
    assert!(!commits(&v, 0));
    v.servers[1].ice.clear();
    assert!(commits(&v, 0));
    v.runner.points = v.runner.goal - 3;
    assert!(!commits(&v, 0));
}

#[test]
fn purge_a_cheap_winning_breach_before_installing_another_layer() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 3;
    v.corp.credits = 10;
    v.corp.deck = 8;
    v.runner.credits = 2;
    v.runner.points = v.runner.goal - 2;
    let mut conduit = card("conduit", "multi");
    conduit.counters.virus = 4;
    v.rig.push(conduit);
    v.hand.push(card("bran_1_0", "ice"));
    v.servers.push(Server {
        id: "rd".into(),
        ice: vec![rezzed_ice("tithe", "inside")],
        ..Default::default()
    });
    v.offers = vec![
        Offer {
            credit_cost: 1,
            ..install(&v.hand[0], "rd")
        },
        Offer {
            kind: OfferKind::Purge,
            click_cost: 3,
            ..Default::default()
        },
    ];
    let own = List::from([
        (id("offworld_office").unwrap(), 1),
        (id("hedge_fund").unwrap(), 7),
        (id("tithe").unwrap(), 1),
        (id("bran_1_0").unwrap(), 1),
    ]);
    let pool = List::from([(id("conduit").unwrap(), 1)]);
    let ctx = Context {
        level: ARCHITECT,
        practice: true,
        own: Some(&own),
        opponent: Some(&pool),
        ..Default::default()
    };
    let choice = |v: &Observation| decide(v, &Memory::default(), ctx).unwrap().index;
    assert_eq!(choice(&v), 1);
    let mut hive = card("hivemind", "donor");
    hive.counters.virus = 2;
    v.rig[0].counters.virus = 2;
    v.rig.push(hive);
    assert_eq!(choice(&v), 1, "the same four extra accesses are at stake");
    // Holding the same board but no winning steal, improve R&D first.
    v.runner.points = 0;
    assert_eq!(choice(&v), 0);
}

#[test]
fn medium_builds_a_scoring_room_before_purging_three_conduit_counters() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 15;
    v.corp.clicks = 3;
    v.corp.limit = 5;
    v.corp.deck = 31;
    v.runner.points = v.runner.goal - 2;
    let mut conduit = card("conduit", "program");
    conduit.counters.virus = 3;
    v.rig.push(conduit);
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![card("regolith_mining_license", "mine")],
        ..Default::default()
    });
    v.hand = vec![
        card("send_a_message", "a"),
        card("offworld_office", "b"),
        card("palisade", "wall"),
    ];
    v.offers = vec![
        Offer {
            kind: OfferKind::Purge,
            click_cost: 3,
            ..Default::default()
        },
        install(&v.hand[2], "new"),
        credit(),
    ];
    let pick = decide(
        &v,
        &Memory::default(),
        Context {
            level: 1,
            practice: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(pick.index, 1);
}

#[test]
fn another_layer_must_improve_the_route_after_paying_to_install() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 1;
    v.servers = vec![Server {
        id: "hq".into(),
        ice: vec![card("palisade", "wall")],
        ..Default::default()
    }];
    v.hand = vec![
        card("virtual_service_agent", "agent"),
        card("offworld_office", "prize"),
    ];
    let offer = install(&v.hand[0], "hq");
    let pool = List::from([(id("red_team").unwrap(), 3)]);
    let quote = |v: &Observation| {
        let memory = Memory::default();
        let x = Seat::new(
            v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&pool),
                ..Default::default()
            },
        );
        x.ice_install(&offer, printed(&v.hand[0]).unwrap(), &v.servers[0])
    };
    v.corp.credits = 3;
    assert_eq!(quote(&v), 0.);
    v.corp.credits = 6;
    assert!(quote(&v) > 0.);
}

#[test]
fn a_funded_inner_stop_is_kept_when_an_outer_tag_would_exhaust_the_budget() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 3;
    v.corp.credits = 6;
    v.servers = vec![Server {
        id: "remote1".into(),
        ice: vec![
            card("bran_1_0", "inside"),
            rezzed_ice("diviner", "middle"),
            card("funhouse", "outside"),
        ],
        ..Default::default()
    }];
    let m = Memory::default();
    let x = Seat::new(
        &v,
        &m,
        Context {
            level: 1,
            ..Default::default()
        },
    );
    let funded = x.guard(&v.servers[0], 6);
    assert_eq!(funded.paid, 6);
    assert!((funded.tax - 6.4).abs() < 0.001);
    let both = x.guard(&v.servers[0], 11);
    assert_eq!(both.paid, 11);
    assert!(both.tax > funded.tax);
}

#[test]
fn a_cash_out_can_open_one_conditional_stop_but_cannot_pay_two_losses() {
    let mut v = position(Side::Corp, "action");
    v.runner.credits = 2;
    v.rig.push(card("fermenter", "cash"));
    let wall = |uid| rezzed_ice("whitespace", uid);
    v.servers.push(Server {
        id: "hq".into(),
        ice: vec![wall("inner")],
        ..Default::default()
    });
    let memory = Memory::default();
    let guard = |v: &Observation| seat(v, &memory).guard(&v.servers[0], 0);
    v.rig[0].counters.virus = 1;
    assert!(guard(&v).stop);
    v.rig[0].counters.virus = 2;
    assert!(!guard(&v).stop);
    assert_eq!(guard(&v).tax, 3.);
    v.servers[0].ice.push(wall("outer"));
    assert!(guard(&v).stop);
    v.corp.bad_pub = 4;
    assert!(guard(&v).stop);
    v.runner.credits += 3;
    assert!(!guard(&v).stop);
}

#[test]
fn plain_damage_no_longer_defends_a_winning_steal_when_the_runner_can_draw_enough() {
    let mut v = position(Side::Corp, "action");
    v.runner.points = 6;
    v.runner.credits = 0;
    v.runner.hand_size = 3;
    v.corp.deck = 12;
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![rezzed_ice("karuna", "wall")],
        ..Default::default()
    });
    let memory = Memory::default();
    let exposed = |v: &Observation| {
        let x = seat(v, &memory);
        let site = &v.servers[0];
        x.exposes_score(id("offworld_office").unwrap(), site, x.guard(site, 0))
    };
    assert!(!exposed(&v));
    v.runner.deck = 1;
    assert!(exposed(&v));
    v.runner.points = 2;
    assert!(!exposed(&v));
}

#[test]
fn a_previous_theft_discourages_reusing_only_that_remote_while_time_allows() {
    let mut v = position(Side::Corp, "action");
    v.corp.points = 5;
    v.corp.deck = 9;
    v.runner.credits = 4;
    v.runner.points = 1;
    v.hand.push(card("project_ingatan", "agenda"));
    let wall = rezzed_ice("bran_1_0", "wall");
    v.servers.push(Server {
        id: "remote2".into(),
        ice: vec![wall],
        ..Default::default()
    });
    let memory = Memory::default();
    let avoid = |v: &Observation| {
        let x = seat(v, &memory);
        let site = &v.servers[0];
        x.exposes_score(v.hand[0].id.unwrap(), site, x.guard(site, 0))
    };
    assert!(!avoid(&v));
    v.runner.stolen_from.push("remote1".to_owned());
    assert!(!avoid(&v));
    v.runner.stolen_from.push("remote2".to_owned());
    assert!(avoid(&v));
    v.turn += 1;
    assert!(avoid(&v));
    // Two stolen two-point agendas would win. A funded hard stop on
    // HQ removes that urgency even when every held card is an agenda.
    v.runner.points = 3;
    v.hand.push(card("project_ingatan", "second"));
    v.hand.push(card("project_ingatan", "third"));
    v.servers.push(Server {
        id: "hq".into(),
        ..Default::default()
    });
    assert!(!avoid(&v));
    v.servers[1].ice.push(rezzed_ice("palisade", "hq-wall"));
    assert!(avoid(&v));
    v.corp.deck = 4;
    assert!(!avoid(&v));
}

#[test]
fn the_contest_budget_tracks_active_funding_for_each_destination() {
    let mut v = position(Side::Corp, "action");
    v.corp.bad_pub = 1;
    for print in [
        "penumbral_toolkit",
        "mantle",
        "trickster_taka",
        "cezve",
        "paladin_poemu",
    ] {
        let mut p = card(print, print);
        p.counters.credit = 2;
        v.rig.push(p);
    }
    let memory = Memory::default();
    let funds = |v: &Observation, id: &str| {
        let actor = seat(v, &memory);
        let site = Server {
            id: id.into(),
            ..Default::default()
        };
        (
            actor.run_funding(&site),
            actor
                .runner_accounts(&site)
                .program
                .usable_by(actor.rig().filter(|p| p.uid == "breaker"), ""),
        )
    };
    // Mantle can fund a breaker ability only when there's an active
    // breaker to operate. Having credits on the card is insufficient.
    assert_eq!(funds(&v, "hq"), (5, 0));
    v.rig.push(card("cleaver", "breaker"));
    assert_eq!(funds(&v, "hq"), (5, 4));
    assert_eq!(funds(&v, "archives"), (5, 4));
    assert_eq!(funds(&v, "remote1"), (3, 4));
    v.rig.last_mut().unwrap().suppressed = true;
    assert_eq!(funds(&v, "remote1"), (3, 0));
    v.rig.last_mut().unwrap().suppressed = false;
    v.rig[0].suppressed = true;
    v.rig[1].counters.credit = 0;
    assert_eq!(funds(&v, "remote1"), (1, 2));
}

#[test]
fn first_breach_bonus_is_not_refreshed_by_resampling_hq() {
    let mut v = position(Side::Corp, "action");
    v.runner.points = v.runner.goal - 2;
    v.hand = vec![
        card("offworld_office", "agenda"),
        card("hedge_fund", "1"),
        card("hedge_fund", "2"),
        card("hedge_fund", "3"),
    ];
    v.rig.push(card("docklands_pass", "pass"));
    let hq = Server {
        id: "hq".into(),
        ..Default::default()
    };
    let memory = Memory::default();
    let x = seat(&v, &memory);
    let guard = x.guard(&hq, 0);
    let chance = 1. - 0.5 * 0.75_f64.powi(3);
    assert_eq!(x.central_odds(&hq, guard, None), Some((chance, chance)));
    assert_eq!(x.central_odds(&hq, guard, Some(&v.hand[0])), Some((0., 0.)));
}

#[test]
fn a_funded_remote_changes_the_value_of_an_extra_central_layer() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 1;
    v.corp.credits = 18;
    v.corp.deck = 12;
    v.servers.push(Server {
        id: "rd".into(),
        ice: vec![card("tithe", "inner"), card("bran_1_0", "middle")],
        ..Default::default()
    });
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![card("send_a_message", "score")],
        ..Default::default()
    });
    v.rig.push(card("cleaver", "tool"));
    v.hand.push(card("palisade", "outer"));
    let own = List::from([
        (id("tithe").unwrap(), 1),
        (id("bran_1_0").unwrap(), 1),
        (id("send_a_message").unwrap(), 1),
        (id("palisade").unwrap(), 1),
        (id("offworld_office").unwrap(), 3),
        (id("hedge_fund").unwrap(), 9),
    ]);
    let opponent = List::default();
    let m = Memory::default();
    let score = |v: &Observation| {
        let x = Seat::new(
            v,
            &m,
            Context {
                practice: true,
                level: ARCHITECT,
                own: Some(&own),
                opponent: Some(&opponent),
                ..Default::default()
            },
        );
        let mut a = action("play", &v.hand[0], 2);
        a.server = Some("rd".into());
        x.ice_install(&a, id("palisade").unwrap().card(), &v.servers[0])
    };
    // One spare credit after clicking through two rows covers the
    // original route, but not that same route plus the barrier.
    assert_eq!(score(&v), 7.25);
    v.runner.credits = 1;
    assert_eq!(score(&v), 0.);
}

#[test]
fn freeing_a_scoring_turn_install_requires_another_agenda_and_its_credit_reserve() {
    let mut v = position(Side::Corp, "action");
    v.corp.clicks = 1;
    v.corp.credits = 9;
    v.corp.deck = 8;
    let first = Seen {
        installed_this_turn: true,
        ..card("send_a_message", "first")
    };
    let a = action("advance", &first, 1);
    v.servers.push(Server {
        id: "remote1".into(),
        root: vec![first],
        ice: vec![card("palisade", "ice")],
        ..Default::default()
    });
    v.hand = vec![card("seamless_launch", "a"), card("seamless_launch", "b")];
    let memory = Memory::default();
    let opponent = List::default();
    let rank = |v: &Observation| {
        Seat::new(
            v,
            &memory,
            Context {
                practice: true,
                level: ARCHITECT,
                opponent: Some(&opponent),
                ..Default::default()
            },
        )
        .advance(&a)
    };
    assert_eq!(rank(&v), 0);
    v.hand.push(card("superconducting_hub", "next"));
    assert_eq!(rank(&v), 48);
    v.corp.credits -= 1;
    assert_eq!(rank(&v), 0);
    v.corp.credits += 1;
    v.corp.points = 3;
    assert_eq!(rank(&v), 70);
}

mod ambush;
mod archives;
mod assets;
mod copies;
mod damage_discovery;
mod damage_plan;
mod discovery;
mod exhaustion;
mod historical;
mod history;
mod horizon;
pub(crate) mod office;
mod open;
mod policy;
mod pressure;
mod raids;
mod reboot;
mod recycle;
mod redirect;
mod remote_answers;
mod remote_payoffs;
mod replies;
mod research;
mod retry;
mod score_again;
mod secure;
mod shared_breaks;

#[test]
fn a_last_click_install_reserves_two_full_turns_only_for_fixed_six_advance_agendas() {
    let mut v = position(Side::Corp, "action");
    v.corp.credits = 10;
    v.corp.clicks = 1;
    v.corp.deck = 25;
    v.runner.credits = 7;
    v.servers.push(Server {
        id: "remote1".into(),
        ice: vec![card("palisade", "wall")],
        ..Default::default()
    });
    let list = List::from([(id("sure_gamble").unwrap(), 8)]);
    let memory = Memory::default();
    let commits = |name: &str| {
        let id = id(name).unwrap();
        let seat = Seat::new(
            &v,
            &memory,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        );
        seat.stage_agenda(Some(id), id.card(), &v.servers[0]) > 0
    };
    assert!(commits("vanity_project"));
    for name in [
        "send_a_message",
        "orbital_superiority",
        "offworld_office",
        "regulatory_capture",
    ] {
        assert!(!commits(name), "{name}");
    }
}
mod basic_policy;
mod combo;
mod contest;
mod distinct;
mod next_window;
mod paid_pressure;
mod purge;
mod race_windows;

mod asset_plan;
mod cover;
mod dive;
mod investments;
mod planning;
mod split;
mod turn_assets;
mod worlds;

mod advanced;

mod glacier;
mod sparring;

mod corp_economy;
mod dig;
mod follow_up;
mod forfeit;
mod grinder;
mod hand_recovery;
mod optional_defense;
mod placement;
mod practice;
mod reveal_risk;
mod rez_assets;
mod rez_review;
mod scouting;
mod tag_planning;
mod tutor;
mod upgrades;

mod tag_ice;
mod trash_choices;

mod central_access;

#[test]
fn a_remote_and_the_next_central_can_lose_together() {
    let mut v = position(Side::Corp, "action");
    v.runner.points = v.runner.goal - 4;
    v.runner.credits = 8;
    v.corp.deck = 4;
    v.hand = vec![card("project_atlas", "a")];
    v.corp.hand_size = 1;
    v.servers = ["hq", "rd", "remote1"]
        .into_iter()
        .map(|name| Server {
            id: name.into(),
            ..Default::default()
        })
        .collect();
    v.servers[0].ice.push(rezzed_ice("ice_wall", "wall"));
    let own = office::pool(&[("project_atlas", 2), ("ice_wall", 1), ("hedge_fund", 3)]);
    let others = office::pool(&[("sure_gamble", 3)]);
    let memory = Memory::default();
    let grade = |view: &Observation| {
        let seat = Seat::new(
            view,
            &memory,
            Context {
                level: ARCHITECT,
                own: Some(&own),
                opponent: Some(&others),
                practice: true,
                ..Default::default()
            },
        );
        seat.staging_relief(&view.servers[2], &view.hand[0], 0, 8)
    };
    assert!(grade(&v) <= -0.2);
    v.runner.points -= 1;
    assert_eq!(grade(&v), 0.);
}
