//! Regressions for Corp operations naming a card, taxing a decision or choosing an installed copy.
use super::{
    Action, Board, Game, Piece, Side, Value, amount, answer, id, installed, json, pick, table,
};
use crate::corp_extra::orders::Choice;

fn fixture(print: &str) -> Value {
    let mut p = table(json!([]));
    p["id"] = "rules".into();
    p["corp"] = json!({"identity":"the_syndicate_profit_over_principle","credits":30,"hand":[print,"hedge_fund","pad_campaign","ice_wall","enigma","hostile_takeover"],"deck":vec!["hedge_fund";12]});
    p["runner"] = json!({"identity":"the_catalyst_convention_breaker","credits":5,"hand":vec!["diesel";5],"deck":vec!["diesel";10]});
    p["rig"] = json!([]);
    p
}

fn play(p: Value, prepare: impl FnOnce(&mut Game)) -> Board {
    let mut b = Board::open(p);
    prepare(&mut b.game);
    let uid = b.game.uid(b.game.corp.hand[0].uid);
    b.choose(|a| a["kind"] == "play" && a["card"] == uid);
    b
}

fn name_kind(b: &mut Board, kind: &str) {
    let index = b
        .game
        .actions()
        .iter()
        .position(|a| matches!(a,Action::CorpChoice(Choice::Type(t)) if t.name()==kind))
        .unwrap();
    b.choose_index(index, None);
}

fn names(pile: &[Piece]) -> Vec<&'static str> {
    pile.iter().map(|c| c.id.name()).collect()
}

#[test]
fn named_type_grip_effects_count_duplicates_and_keep_unrelated_cards_out_of_the_menu() {
    for print in ["focus_group", "standard_procedure", "touch_ups"] {
        for kind in [
            "agenda",
            "asset",
            "event",
            "hardware",
            "ice",
            "identity",
            "operation",
            "program",
            "resource",
            "upgrade",
        ] {
            let mut p = fixture(print);
            p["servers"] =
                json!([{"id":"remote1","root":["offworld_office"]},{"id":"rd","ice":["ice_wall"]}]);
            p["runner"]["hand"] = json!([
                "daily_casts",
                "cleaver",
                "akamatsu_mem_chip",
                "sure_gamble",
                "sure_gamble"
            ]);
            let mut b = play(p, |g| g.successful_last_turn = true);
            if print == "touch_ups" {
                pick(&mut b, "offworld_office");
            }
            let matching: Vec<_> = b
                .game
                .runner
                .hand
                .iter()
                .filter(|p| p.id.card().kind.name() == kind)
                .map(|p| p.id.name())
                .collect();
            let count = matching.len() as i16;
            name_kind(&mut b, kind);
            match print {
                "focus_group" => {
                    let spend = if kind == "event" { count } else { 0 };
                    if count > 0 {
                        assert_eq!(
                            b.offers()
                                .iter()
                                .map(|a| a["mode"].as_i64().unwrap())
                                .collect::<Vec<_>>(),
                            (0..=i64::from(count)).collect::<Vec<_>>()
                        );
                        amount(&mut b, spend);
                    }
                    if spend > 0 {
                        pick(&mut b, "offworld_office");
                        let events = &b.game.activity().events;
                        let payment = events.iter().find(|e| {
                            matches!(e.fact, crate::Occurrence::Credits(t)
                                if t.purpose == Some(crate::PaymentReason::Cost) && t.delta == -spend)
                        }).unwrap();
                        assert!(events.iter().any(|e| {
                            e.parent == Some(payment.id)
                                && e.origin == payment.origin
                                && matches!(e.fact, crate::Occurrence::Counter {
                                    kind: crate::CounterKind::Advancement, delta,
                                    purpose: Some(crate::CounterPurpose::Placement { public: true }), ..
                                } if delta == spend)
                        }));
                    }
                    assert_eq!(installed(&b, "offworld_office").unwrap().advancement, spend);
                    assert_eq!(b.game.corp.credits, 27 - spend);
                }
                "standard_procedure" => assert_eq!(b.game.corp.credits, 30 + 2 * count),
                _ => {
                    if count > 0 {
                        let targets = |b: &Board| {
                            b.offers()
                                .into_iter()
                                .filter(|a| a["cardPick"] == true)
                                .map(|a| a["id"].as_str().unwrap().to_owned())
                                .collect::<Vec<_>>()
                        };
                        assert_eq!(targets(&b), matching);
                        if kind == "event" {
                            pick(&mut b, "sure_gamble");
                            assert_eq!(targets(&b), ["sure_gamble"]);
                        }
                        pick(&mut b, "decline");
                    }
                    assert_eq!(
                        b.game.runner.hand.len(),
                        if kind == "event" { 4 } else { 5 }
                    );
                    assert_eq!(installed(&b, "offworld_office").unwrap().advancement, 2);
                }
            }
            assert_eq!(b.game.phase, crate::Phase::Action, "{print} {kind}");
        }
    }
}

#[test]
fn a_named_runner_title_moves_all_copies_from_the_appropriate_zone() {
    for (print, from) in [("ark_lockdown", "discard"), ("salems_hospitality", "hand")] {
        let mut p = fixture(print);
        p["runner"][from] = json!(["sure_gamble", "sure_gamble", "diesel"]);
        let mut b = play(p, |_| {});
        pick(&mut b, "sure_gamble");
        if from == "discard" {
            assert_eq!(
                names(&b.game.runner.removed),
                ["sure_gamble", "sure_gamble"]
            );
            assert_eq!(names(&b.game.runner.discard), ["diesel"]);
        } else {
            assert_eq!(names(&b.game.runner.hand), ["diesel"]);
            assert_eq!(
                names(&b.game.runner.discard),
                ["sure_gamble", "sure_gamble"]
            );
        }
    }
}

#[test]
fn matching_damage_repeats_only_until_the_first_incorrect_name() {
    let mut p = fixture("complete_image");
    p["runner"]["scored"] = json!(["send_a_message"]);
    p["runner"]["hand"] = json!(["sure_gamble", "sure_gamble", "sure_gamble"]);
    let mut b = play(p, |g| g.successful_last_turn = true);
    pick(&mut b, "sure_gamble");
    pick(&mut b, "cleaver");
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(b.game.runner.discard.len(), 2);
    assert_eq!(b.game.phase, crate::Phase::Action);
}

#[test]
fn protecting_a_single_copy_and_exempting_icebreakers_changes_only_the_eligible_cards() {
    for kind in ["event", "hardware", "identity", "resource", "program"] {
        let mut p = fixture("game_over");
        p["rig"] = json!([
            "akamatsu_mem_chip",
            "akamatsu_mem_chip",
            "cleaver",
            "leech",
            "daily_casts"
        ]);
        let mut b = play(p, |g| g.stolen_last_turn = true);
        let installed = b.game.rig.clone();
        name_kind(&mut b, kind);
        match kind {
            "hardware" => {
                let uid = b.game.uid(installed[0].uid);
                assert!(b.offers().iter().any(|a| a["card"] == uid));
                b.choose(|a| a["card"] == uid);
            }
            "resource" | "program" => pick(&mut b, "decline"),
            _ => {}
        }
        for (n, p) in installed.iter().enumerate() {
            let trashed = n != 0 && n != 2 && p.id.card().kind.name() == kind;
            assert_eq!(
                b.game.rig.iter().any(|q| q.uid == p.uid),
                !trashed,
                "{kind} {n}"
            );
            if trashed {
                assert!(b.game.runner.discard.iter().any(|q| q.id == p.id));
            }
        }
        assert_eq!(
            b.game.runner.credits,
            if kind == "hardware" { 2 } else { 5 }
        );
        assert_eq!(b.game.bad_pub, 1);
    }
}

#[derive(Clone, Copy)]
enum Total {
    Credits,
    Actions,
    Publicity,
    Wallet,
    Tags,
    Core,
    Grip,
    Next,
}

impl Total {
    fn value(self, g: &Game) -> i16 {
        match self {
            Self::Credits => g.corp.credits,
            Self::Actions => g.corp.clicks.into(),
            Self::Publicity => g.bad_pub.into(),
            Self::Wallet => g.runner.credits,
            Self::Tags => g.runner.tags.try_into().unwrap(),
            Self::Core => g.runner.core.into(),
            Self::Grip => g.runner.hand.len() as i16,
            // Terminal operations can already have started the next turn.
            Self::Next if g.active == Side::Runner => i16::from(g.runner.clicks) - 4,
            Self::Next => g.next_clicks,
        }
    }
}

#[test]
fn effect_and_payment_consequences_survive_every_branch_of_the_runner_and_corp_responses() {
    use Total::*;
    type Branch<'a> = (&'a str, &'a [&'a str], &'a [(Total, i16)]);
    let cases: &[Branch<'_>] = &[
        (
            "active_policing",
            &["decline", "yes"],
            &[(Credits, 28), (Next, -2), (Actions, 0)],
        ),
        (
            "active_policing",
            &["decline", "no"],
            &[(Credits, 30), (Next, -1), (Actions, 0)],
        ),
        (
            "bring_them_home",
            &["yes"],
            &[(Credits, 28), (Grip, 2), (Actions, 0)],
        ),
        (
            "bring_them_home",
            &["no"],
            &[(Credits, 30), (Grip, 3), (Actions, 0)],
        ),
        (
            "oppo_research",
            &["yes"],
            &[(Credits, 23), (Tags, 6), (Actions, 0)],
        ),
        (
            "oppo_research",
            &["no"],
            &[(Credits, 28), (Tags, 4), (Actions, 0)],
        ),
        (
            "sudden_commandment",
            &["decline", "yes"],
            &[(Credits, 26), (Actions, 3)],
        ),
        (
            "sudden_commandment",
            &["decline", "no"],
            &[(Credits, 29), (Actions, 2)],
        ),
        (
            "nonequivalent_exchange",
            &["yes"],
            &[(Credits, 35), (Wallet, 12)],
        ),
        (
            "nonequivalent_exchange",
            &["no"],
            &[(Credits, 33), (Wallet, 10)],
        ),
        ("o_shortage", &["yes"], &[(Grip, 4), (Actions, 2)]),
        ("o_shortage", &["no"], &[(Grip, 5), (Actions, 4)]),
        ("riot_suppression", &["yes"], &[(Core, 1), (Grip, 4)]),
        ("riot_suppression", &["no"], &[(Next, -3), (Grip, 5)]),
        (
            "caveat_emptor",
            &["gain-click"],
            &[(Credits, 35), (Next, 1)],
        ),
        (
            "caveat_emptor",
            &["lose-click"],
            &[(Credits, 31), (Next, -1)],
        ),
        ("bigger_picture", &["tag"], &[(Tags, 3), (Credits, 30)]),
        (
            "bigger_picture",
            &["take", "0"],
            &[(Tags, 2), (Credits, 30), (Wallet, 10)],
        ),
        ("cerebral_cast", &["1", "0", "tag"], &[(Grip, 5), (Tags, 3)]),
        ("bigger_picture", &["take", "1"], &[(Tags, 1), (Wallet, 5)]),
        ("measured_response", &["yes"], &[(Grip, 5), (Wallet, 2)]),
        ("measured_response", &["no"], &[(Grip, 1), (Wallet, 10)]),
        ("reverse_infection", &["no"], &[(Credits, 32)]),
        (
            "cerebral_cast",
            &["1", "0", "core"],
            &[(Core, 1), (Grip, 4), (Tags, 2)],
        ),
        ("witness_tampering", &["2"], &[(Publicity, 0)]),
        ("witness_tampering", &["0"], &[(Publicity, 2)]),
        (
            "consulting_visit",
            &["decline"],
            &[(Credits, 28), (Actions, 1)],
        ),
        (
            "reboot_rate_hike",
            &["2", "no"],
            &[(Credits, 30), (Wallet, 8)],
        ),
    ];
    for &(print, sequence, expected) in cases {
        let mut p = fixture(print);
        p["corp"]["scored"] = json!(["offworld_office", "offworld_office"]);
        p["runner"]["tags"] = 2.into();
        p["runner"]["credits"] = 10.into();
        let mut b = play(p, |g| {
            g.bad_pub = 2;
            g.successful_last_turn = true;
            g.stolen_last_turn = true;
            g.trashed_corp_last_turn = true;
            g.interference_last_turn = true;
        });
        use crate::{Occurrence, PaymentReason, observation::Interaction};
        use trace7_cards::orders::Bonus;
        let expected_purchase = match print {
            "active_policing" => Some((Bonus::LoseClick, 2)),
            "oppo_research" => Some((Bonus::GiveTags(2), 5)),
            "bring_them_home" => Some((Bonus::ShuffleGrip, 2)),
            "sudden_commandment" => Some((Bonus::GainClick, 3)),
            _ => None,
        };
        for &name in sequence {
            if let Some((reward, price)) = expected_purchase
                && matches!(name, "yes" | "no")
            {
                let menu = b.game.actions();
                let seat = b.game.observe(Side::Corp, &menu).unwrap();
                assert_eq!(seat.offers.len(), 2);
                for choice in &seat.offers {
                    let Some(Interaction::ThreatPurchase(offer)) = choice.interaction else {
                        panic!("{print}: missing purchase terms")
                    };
                    assert_eq!((offer.reward, offer.credits), (reward, price));
                    assert_eq!(
                        choice.credit_cost,
                        if choice.answer.unwrap() {
                            i64::from(price)
                        } else {
                            0
                        }
                    );
                }
            }
            match name {
                "yes" | "lose-click" => answer(&mut b, true),
                "no" | "gain-click" | "core" => answer(&mut b, false),
                "tag" if print == "cerebral_cast" => answer(&mut b, true),
                "take" => {
                    pick(&mut b, name);
                    assert_eq!(b.game.runner.tags, 2);
                }
                "0" | "1" | "2" => amount(&mut b, name.parse().unwrap()),
                _ => pick(&mut b, name),
            }
        }
        for &(counter, expected) in expected {
            assert_eq!(counter.value(&b.game), expected, "{print}: {sequence:?}");
        }
        let Some((reward, price)) = expected_purchase else {
            continue;
        };
        let reason = PaymentReason::ThreatBonus(reward);
        let events = &b.game.activity().events;
        let paid = events
            .iter()
            .find(|e| matches!(e.fact, Occurrence::Credits(t) if t.purpose == Some(reason)));
        assert_eq!(paid.is_some(), sequence.last() == Some(&"yes"));
        if let Some(paid) = paid {
            assert!(matches!(paid.fact, Occurrence::Credits(t) if t.delta == -price));
            assert_eq!(paid.origin.cause.source().unwrap().print.name(), print);
            assert!(events.iter().any(|e| {
                e.parent == Some(paid.id)
                    && e.origin == paid.origin
                    && matches!(
                        (&e.fact, reward),
                        (Occurrence::NextClicks { amount: -1, .. }, Bonus::LoseClick)
                            | (Occurrence::Tags { delta: 2, .. }, Bonus::GiveTags(2))
                            | (
                                Occurrence::Clicks {
                                    amount: 1,
                                    spent: false,
                                    ..
                                },
                                Bonus::GainClick
                            )
                            | (
                                Occurrence::Reveal {
                                    from: Some(crate::Location::Hand),
                                    ..
                                },
                                Bonus::ShuffleGrip
                            )
                    )
            }));
        }
    }
}

#[test]
fn a_prior_tag_purchase_continuation_uses_the_same_quote_and_pays_once() {
    let mut p = fixture("oppo_research");
    p["corp"]["scored"] = json!(["offworld_office", "offworld_office"]);
    let mut current = play(p, |g| g.interference_last_turn = true);
    let mut prior = current.reopen();
    let prompt = prior.game.prompt.as_mut().unwrap();
    prompt.effect = serde_json::from_value(json!({
        "Corp": { "OptionalTagForCredits": { "minimum": 3, "credits": 5, "tags": 2 } }
    }))
    .unwrap();
    let mut prior = prior.reopen();
    assert_eq!(prior.game.threat_offer(), current.game.threat_offer());
    assert_eq!(prior.offers(), current.offers());
    for b in [&mut current, &mut prior] {
        let credits = b.game.corp.credits;
        assert_eq!(b.game.runner.tags, 2);
        answer(b, true);
        assert_eq!(b.game.runner.tags, 4);
        assert_eq!(b.game.corp.credits, credits - 5);
    }
    assert_eq!(current.game.activity(), prior.game.activity());
}

fn choose_copy(b: &mut Board, uid: crate::Uid) {
    b.choose_copy(uid, |_| true);
}

fn bid_when_prompted(b: &mut Board, n: i16) {
    if b.game.actions().iter().any(|a| matches!(a, Action::Bid(_))) {
        amount(b, n);
        amount(b, 0);
    }
}

fn seen(pile: &[Piece], name: &str) -> usize {
    pile.iter().filter(|p| p.id.name() == name).count()
}

#[test]
fn targeted_operation_moves_only_the_chosen_second_physical_copy() {
    for (print, copy, destination) in [
        ("retribution", "cleaver", "discard"),
        ("retribution", "akamatsu_mem_chip", "discard"),
        ("scapenet", "akamatsu_mem_chip", "removed"),
        ("scapenet", "ghost_runner", "removed"),
        ("foxfire", "access_to_globalsec", "discard"),
        ("foxfire", "ghost_runner", "discard"),
        ("power_grid_overload", "akamatsu_mem_chip", "discard"),
        ("trojan_horse", "cleaver", "discard"),
        ("hunter_seeker", "cleaver", "discard"),
        ("observe_and_destroy", "cleaver", "discard"),
        ("enforcing_loyalty", "akamatsu_mem_chip", "discard"),
        ("best_defense", "akamatsu_mem_chip", "discard"),
        ("under_the_bus", "film_critic", "discard"),
        ("voter_intimidation", "film_critic", "discard"),
        ("hatchet_job", "cleaver", "hand"),
        ("hellion_alpha_test", "daily_casts", "deck"),
        ("power_shutdown", "cortez_chip", "discard"),
        ("power_shutdown", "cleaver", "discard"),
        ("power_shutdown", "akamatsu_mem_chip", "discard"),
    ] {
        let mut p = fixture(print);
        p["rig"] = json!([copy, copy]);
        p["runner"]["tags"] = 2.into();
        p["runner"]["scored"] = json!(["offworld_office"]);
        let mut b = play(p, |g| {
            g.ran_last_turn = true;
            g.successful_last_turn = true;
            g.stolen_last_turn = true;
            g.interference_last_turn = true;
            g.accessed_turn = g.serial.checked_sub(1);
            g.runner_state.installed_resource = g.serial.checked_sub(1);
        });
        if print == "power_shutdown" {
            let price = id(copy).unwrap().card().cost.unwrap();
            let before = b.game.corp.deck.len();
            amount(&mut b, price);
            assert_eq!(b.game.corp.deck.len(), before - price as usize);
        }
        bid_when_prompted(&mut b, 1);
        let keep = b.game.rig[0].uid;
        let target = b.game.rig[1].uid;
        choose_copy(&mut b, target);
        assert!(b.game.rig.iter().any(|p| p.uid == keep), "{print} {copy}");
        assert!(!b.game.rig.iter().any(|p| p.uid == target));
        let pile = match destination {
            "hand" => &b.game.runner.hand,
            "removed" => &b.game.runner.removed,
            "deck" => {
                assert_eq!(b.game.runner.deck[0].id.name(), copy);
                &b.game.runner.deck
            }
            _ => &b.game.runner.discard,
        };
        assert_eq!(seen(pile, copy), 1, "{print} {copy}");
    }
}

#[test]
fn resource_threats_respect_the_selected_copy_protection_choice_and_payment() {
    for print in [
        "financial_collapse",
        "the_all_seeing_i",
        "threat_assessment",
        "snatch_and_grab",
        "wake_up_call",
        "freelancer",
        "hellion_beta_test",
        "self_growth_program",
    ] {
        for protect in [false, true] {
            let mut p = fixture(print);
            p["rig"] = json!(["film_critic", "film_critic", "film_critic"]);
            p["runner"]["credits"] = 9.into();
            p["runner"]["tags"] = 1.into();
            let mut b = play(p, |g| {
                g.bad_pub = 1;
                g.trashed_corp_last_turn = true;
                g.interference_last_turn = true;
                g.runner_state.access_trash = g.serial.checked_sub(1);
            });
            bid_when_prompted(&mut b, 0);
            let first = b.game.rig[0].uid;
            let second = b.game.rig[1].uid;
            let third = b.game.rig[2].uid;
            let remains = |b: &Board, uid| b.game.rig.iter().any(|p| p.uid == uid);
            match print {
                "financial_collapse" => {
                    if protect {
                        choose_copy(&mut b, second);
                    } else {
                        pick(&mut b, "decline");
                    }
                    assert_eq!(b.game.runner.credits, if protect { 9 } else { 3 });
                    assert_eq!(remains(&b, second), !protect);
                    assert_eq!(
                        seen(&b.game.runner.discard, "film_critic"),
                        usize::from(protect)
                    );
                }
                "the_all_seeing_i" => {
                    answer(&mut b, protect);
                    assert_eq!(b.game.bad_pub, u8::from(!protect));
                    assert_eq!(b.game.rig.len(), if protect { 3 } else { 0 });
                }
                "freelancer" | "hellion_beta_test" | "self_growth_program" => {
                    choose_copy(&mut b, first);
                    if protect && print == "freelancer" {
                        pick(&mut b, "decline");
                    } else {
                        choose_copy(&mut b, if protect { third } else { second });
                    }
                    assert!(!remains(&b, first));
                    assert_eq!(remains(&b, second), protect);
                    let pile = if print == "self_growth_program" {
                        &b.game.runner.hand
                    } else {
                        &b.game.runner.discard
                    };
                    assert_eq!(
                        seen(pile, "film_critic"),
                        if protect && print == "freelancer" {
                            1
                        } else {
                            2
                        }
                    );
                }
                _ => {
                    choose_copy(&mut b, second);
                    answer(&mut b, protect != (print == "wake_up_call"));
                    assert!(remains(&b, first));
                    assert_eq!(remains(&b, second), protect);
                    let pile = if print == "threat_assessment" {
                        &b.game.runner.deck
                    } else {
                        &b.game.runner.discard
                    };
                    assert_eq!(seen(pile, "film_critic"), usize::from(!protect));
                    if print == "wake_up_call" {
                        assert_eq!(b.game.runner.hand.len(), if protect { 1 } else { 5 });
                    } else {
                        assert_eq!(
                            b.game.runner.tags,
                            1 + if !protect {
                                0
                            } else if print == "threat_assessment" {
                                2
                            } else {
                                1
                            }
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn named_target_type_preserves_all_other_installed_copies() {
    for reporting in [true, false] {
        for i in 0..3 {
            let print = if reporting {
                "biased_reporting"
            } else {
                "restoring_face"
            };
            let mut p = fixture(print);
            let list = if reporting {
                ["daily_casts", "cleaver", "akamatsu_mem_chip"]
            } else {
                ["bernice_mai", "drago_ivanov", "charlotte_cacador"]
            };
            if reporting {
                p["rig"] = json!(list);
                if i == 0 {
                    p["rig"].as_array_mut().unwrap().push(json!("daily_casts"));
                }
            } else {
                p["servers"] = json!(
                    list.iter()
                        .enumerate()
                        .map(|(n, id)| json!({"id":format!("remote{}",n+1),"root":[id]}))
                        .collect::<Vec<_>>()
                );
            }
            let mut b = play(p, |g| g.bad_pub = 2);
            let target = installed(&b, list[i]).unwrap().uid;
            let others: Vec<_> = b
                .game
                .installed()
                .filter(|p| p.uid != target)
                .map(|p| p.uid)
                .collect();
            if reporting {
                name_kind(&mut b, id(list[i]).unwrap().card().kind.name());
                assert!(b.offers().iter().any(|a| a["card"] == b.game.uid(target)));
                if i == 0 {
                    pick(&mut b, "decline");
                } else {
                    choose_copy(&mut b, target);
                }
                assert_eq!(b.game.corp.credits, if i == 0 { 32 } else { 28 });
                assert_eq!(b.game.runner.credits, if i == 0 { 5 } else { 6 });
            } else {
                choose_copy(&mut b, target);
                amount(&mut b, i as i16);
                assert_eq!(b.game.bad_pub, 2 - i as u8);
            }
            assert_eq!(
                b.game.installed().any(|p| p.uid == target),
                reporting && i == 0
            );
            let pile = if reporting {
                &b.game.runner.discard
            } else {
                &b.game.corp.discard
            };
            assert_eq!(seen(pile, list[i]), usize::from(!(reporting && i == 0)));
            assert!(
                others
                    .into_iter()
                    .all(|u| b.game.installed().any(|p| p.uid == u))
            );
        }
    }
}

#[test]
fn memory_penalties_are_allocated_between_virus_chess_and_general_pools() {
    for (v, c) in [(0, 0), (0, 1), (0, 2), (1, 0), (1, 1), (2, 0)] {
        let mut p = fixture("bad_times");
        p["rig"] = json!(["deep_red", "memstrips"]);
        p["runner"]["tags"] = 1.into();
        let mut b = play(p, |_| {});
        let index=b.game.actions().iter().position(|a|matches!(a,Action::CorpChoice(Choice::Memory{virus,chess,..}) if *virus==v&&*chess==c)).unwrap();
        b.choose_index(index, None);
        assert_eq!(crate::runner::max_memory(&b.game), 2 + v + c);
    }
}

#[test]
fn a_damage_cap_of_three_and_a_specific_hq_return_remain_alternatives() {
    for damage in [true, false] {
        let mut p = fixture("mindscaping");
        p["runner"]["tags"] = 5.into();
        p["corp"]["hand"]
            .as_array_mut()
            .unwrap()
            .push(json!("offworld_office"));
        let mut b = play(p, |_| {});
        let hq = b.game.corp.hand.len();
        let grip = b.game.runner.hand.len();
        if damage {
            pick(&mut b, "deal-net-damage-per-tag-up-to-3");
        } else {
            pick(&mut b, "gain-4-credits-draw-2-return-1-to-r-d");
            pick(&mut b, "offworld_office");
            assert_eq!(b.game.corp.deck[0].id.name(), "offworld_office");
        }
        assert_eq!(b.game.corp.credits, if damage { 28 } else { 32 });
        assert_eq!(b.game.runner.hand.len(), grip - if damage { 3 } else { 0 });
        assert_eq!(b.game.corp.hand.len(), hq + usize::from(!damage));
    }
}

#[test]
fn only_the_runner_can_choose_the_alternative_to_removing_publicity() {
    for shuffle in [true, false] {
        let mut p = fixture("scapegoat");
        p["rig"] = json!(["cleaver", "akamatsu_mem_chip"]);
        let mut b = play(p, |g| g.bad_pub = 3);
        assert_eq!(b.game.side, Side::Runner);
        answer(&mut b, !shuffle);
        if shuffle {
            assert_eq!(b.game.bad_pub, 3);
            pick(&mut b, "cleaver");
        }
        assert_eq!(seen(&b.game.runner.deck, "cleaver"), usize::from(shuffle));
        assert_eq!(installed(&b, "cleaver").is_none(), shuffle);
        assert_eq!(b.game.bad_pub, if shuffle { 3 } else { 1 });
    }
}

#[test]
fn virus_counters_are_removed_before_testing_whether_the_stack_loses_a_card() {
    for print in ["business_as_usual", "reverse_infection"] {
        let mut p = fixture(print);
        p["rig"] = json!([{"id":"leech","counters":{"virus":4}}]);
        p["servers"] = json!([{"id":"hq","ice":["ice_wall"]}]);
        p["runner"]["deck"][0] = "sure_gamble".into();
        let mut b = play(p, |_| {});
        if print == "reverse_infection" {
            answer(&mut b, true);
        } else {
            pick(&mut b, "remove-virus");
            if b.offers().len() == 1 {
                pick(&mut b, "leech");
            }
        }
        assert_eq!(installed(&b, "leech").unwrap().virus, 0);
        assert_eq!(
            seen(&b.game.runner.discard, "sure_gamble"),
            usize::from(print == "reverse_infection")
        );
        assert_eq!(
            seen(&b.game.runner.deck, "sure_gamble"),
            usize::from(print != "reverse_infection")
        );
    }
}
mod search;
mod servers;
