//! Encounter target selections from tests/matches/iceTargets.test.ts.
//! Track physical copies even when a move rotates the public handle.
use super::{
    Board,
    cost_cases::{attack, break_row, choose, pick_action, position, proceed, resolve, rez},
};
use crate::{
    Action, Kind, Piece,
    Side::{Corp, Runner},
    Uid, run, view,
};
use serde_json::{Value, json};

mod triggers;

fn encounter(print: &str) -> Board {
    attack(json!(print), json!({}))
}

fn ice(b: &Board) -> &[Piece] {
    &b.game.server("hq").unwrap().ice
}

fn copies(cards: &[Piece]) -> Vec<Uid> {
    cards.iter().map(|p| p.uid).collect()
}

fn names(cards: &[Piece]) -> Vec<&'static str> {
    cards.iter().map(|p| p.id.name()).collect()
}

fn at_end(cards: &[Piece], bottom: bool) -> Uid {
    if bottom {
        cards.last().unwrap().uid
    } else {
        cards[0].uid
    }
}

#[track_caller]
fn picks(b: &mut Board, answers: &[&str]) {
    for answer in answers {
        choose(b, answer);
    }
}

// Install effects can ask for a server, then offer replacement or a second
// installation. Keep all existing defenders and decline further targets.
#[track_caller]
fn finish_install(b: &mut Board) {
    for _ in 0..16 {
        proceed(b);
        if b.game
            .run
            .as_ref()
            .is_none_or(|r| r.phase == run::Window::Movement)
        {
            return;
        }
        let offers = b.offers();
        let index = offers
            .iter()
            .position(|a| a["mode"] == "decline" || a["defaultDecline"] == true)
            .unwrap_or(0);
        b.choose_index(index, None);
    }
    panic!("installation did not finish")
}

#[test]
fn llds_below_three_credits_only_offers_self_trash_to_the_runner() {
    for protect in [true, false] {
        let mut b = attack(
            json!("trebuchet"),
            json!({
                "rig":["llds_energy_regulator","desperado"],"runner":{"credits":2}
            }),
        );
        let source = b.game.rig[0].uid;
        let target = b.game.rig[1].uid;
        choose(&mut b, "desperado");
        let g = &b.game;
        let menu = g.actions();
        assert_eq!(
            view::view(g, Runner, &menu)["promptMessage"],
            json!({
                "key":"Trash {0} to protect a card?",
                "args":{"0":{"key":"@card","args":{"0":"LLDS Energy Regulator"}}}
            })
        );
        assert!(view::view(g, Corp, &menu).get("promptMessage").is_none());
        choose(&mut b, if protect { "desperado" } else { "decline" });
        assert_eq!(b.game.runner.credits, 2);
        assert_eq!(copies(&b.game.rig), [if protect { target } else { source }]);
        assert!(copies(&b.game.runner.discard).contains(&if protect { source } else { target }));
    }
}

fn remote_agenda() -> Value {
    json!({"neighbors":[{"id":"remote1","root":["project_atlas"]}]})
}

#[test]
fn optional_draws_and_advancements_apply_the_selected_count_and_price() {
    for n in 0..=3i16 {
        let amount = format!("#{n}");
        let mut b = encounter("gatekeeper");
        let agenda = b.game.corp.hand[3].uid;
        picks(
            &mut b,
            &[&amount, if n > 0 { "project_atlas" } else { "decline" }],
        );
        resolve(&mut b);
        assert_eq!(b.game.corp.hand.len(), 4 + n as usize - usize::from(n > 0));
        assert_eq!(copies(&b.game.corp.deck).contains(&agenda), n > 0);

        let mut b = attack(json!("otoroshi"), remote_agenda());
        picks(&mut b, &["project_atlas", &amount, "pay"]);
        resolve(&mut b);
        assert_eq!(b.game.runner.credits, 13);
        assert_eq!(b.game.server("remote1").unwrap().root[0].advancement, n);
        if n > 2 {
            continue;
        }

        let mut b = encounter("vampyronassa");
        choose(&mut b, &amount);
        resolve(&mut b);
        assert_eq!(b.game.corp.hand.len(), 4 + n as usize);
        assert_eq!(b.game.runner.hand.len(), 3);

        let mut b = attack(json!("herald"), json!({"inner":["ice_wall"]}));
        picks(&mut b, &["ice_wall", &amount]);
        resolve(&mut b);
        assert_eq!(b.game.corp.credits, 18 - n);
        assert_eq!(ice(&b)[0].advancement, n);
    }
    for print in ["herald", "otoroshi"] {
        let mut b = attack(json!(print), remote_agenda());
        choose(&mut b, "decline");
        assert_eq!(b.game.run.as_ref().unwrap().phase, run::Window::Movement);
        assert_eq!(b.game.corp.credits, if print == "herald" { 18 } else { 16 });
        assert_eq!(b.game.runner.credits, 16);
        assert_eq!(b.game.server("remote1").unwrap().root[0].advancement, 0);
    }
}

#[test]
fn placement_and_decline_change_only_the_selected_counters_and_accounts() {
    for use_ice in [true, false] {
        for print in ["akhet", "oduduwa", "syailendra", "matrix_analyzer"] {
            let config = json!({"inner":["ice_wall"]});
            let mut b = if print == "matrix_analyzer" {
                rez(print, config)
            } else {
                attack(json!({"id":print,"counters":{"advancement":3}}), config)
            };
            let target = if use_ice {
                "ice_wall"
            } else if print == "akhet" {
                "corroder"
            } else {
                "decline"
            };
            choose(&mut b, target);
            if print == "syailendra" {
                choose(&mut b, target);
            }
            resolve(&mut b);
            let advances = match print {
                _ if !use_ice => 0,
                "oduduwa" => 4,
                "syailendra" => 2,
                _ => 1,
            };
            assert_eq!(ice(&b)[0].advancement, advances, "{print}");
            if print == "akhet" {
                assert_eq!(b.game.rig[0].advancement, i16::from(!use_ice));
            }
            if print == "matrix_analyzer" {
                assert_eq!(b.game.corp.credits, 15 - i16::from(use_ice));
            }
        }
        let mut b = attack(
            json!({"id":"mestnichestvo","counters":{"advancement":1}}),
            json!({}),
        );
        choose(&mut b, if use_ice { "yes" } else { "no" });
        resolve(&mut b);
        assert_eq!(ice(&b)[0].advancement, i16::from(!use_ice));
        assert_eq!(b.game.runner.credits, if use_ice { 10 } else { 13 });
    }
}

#[test]
fn wave_and_dark_pool_distinguish_skipping_search_from_searching_unsuccessfully() {
    for (search, found) in [(false, false), (true, false), (true, true)] {
        for print in ["wave", "reboot_dark_pool"] {
            let mut b = if print == "wave" {
                rez(print, json!({}))
            } else {
                encounter(print)
            };
            let original = copies(&b.game.corp.deck);
            choose(&mut b, if search { "yes" } else { "no" });
            if search {
                choose(
                    &mut b,
                    if !found {
                        "decline"
                    } else if print == "wave" {
                        "ballista"
                    } else {
                        "hedge_fund"
                    },
                );
            }
            resolve(&mut b);
            let corp = &b.game.corp;
            if !search {
                assert_eq!(copies(&corp.deck), original);
            }
            if print == "wave" {
                assert_eq!(corp.hand.len(), 4 + usize::from(found));
                if found {
                    assert_eq!(corp.hand.last().unwrap().uid, original[1]);
                }
            } else {
                assert_eq!(corp.credits, if found { 21 } else { 16 });
                assert_eq!(names(&corp.discard).contains(&"hedge_fund"), found);
            }
        }
    }
}

#[test]
fn next_sapphire_separates_drawing_recovering_and_shuffling() {
    for accept in [true, false] {
        let mut b = encounter("next_sapphire");
        picks(
            &mut b,
            if accept {
                &["#positive", "adonis_campaign", "ice_wall"]
            } else {
                &["#zero", "decline", "decline"]
            },
        );
        resolve(&mut b);
        let hq = names(&b.game.corp.hand);
        assert_eq!(hq.len(), 4 + usize::from(accept));
        assert_eq!(hq.contains(&"adonis_campaign"), accept);
        assert_eq!(hq.contains(&"ice_wall"), !accept);
    }
}

#[test]
fn yagura_and_ezam_change_only_the_requested_end_of_rd() {
    for print in ["yagura", "ezam"] {
        for bottom in [true, false] {
            let mut b = encounter(print);
            let top = b.game.corp.deck[0].uid;
            choose(&mut b, if bottom { "yes" } else { "no" });
            resolve(&mut b);
            assert_eq!(at_end(&b.game.corp.deck, bottom), top);
            if print == "yagura" {
                assert_eq!(b.game.runner.hand.len(), 4);
            } else {
                let p = &ice(&b)[0];
                assert_eq!(
                    run::strength(&b.game, p.uid),
                    Some(p.id.card().strength.unwrap() + 1)
                );
            }
        }
    }
}

#[test]
fn lethe_recycles_to_either_end_before_returning_the_chosen_program() {
    for side in ["decline", "top", "bottom"] {
        let mut b = encounter("lethe");
        let archive = b.game.corp.discard[1].uid;
        let program = b.game.rig[1].uid;
        if side == "decline" {
            choose(&mut b, side);
        } else {
            choose(&mut b, "adonis_campaign");
            let place =
                Action::CorpChoice(crate::corp_extra::orders::Choice::Bottom(side == "bottom"));
            pick_action(&mut b, |a| *a == place);
        }
        choose(&mut b, "crypsis");
        resolve(&mut b);
        assert_eq!(
            b.game.corp.discard.len(),
            if side == "decline" { 2 } else { 1 }
        );
        assert!(copies(&b.game.runner.hand).contains(&program));
        if side == "decline" {
            assert!(copies(&b.game.corp.discard).contains(&archive));
        } else {
            assert_eq!(at_end(&b.game.corp.deck, side == "bottom"), archive);
        }
    }
}

#[test]
fn searches_ordering_and_draws_keep_the_exact_selected_cards() {
    let mut b = attack(
        json!({"id":"hortum","counters":{"advancement":3}}),
        json!({}),
    );
    picks(&mut b, &["ballista", "decline"]);
    resolve(&mut b);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert_eq!(b.game.corp.credits, 20);

    let mut b = encounter("watchtower");
    choose(&mut b, "offworld_office");
    resolve(&mut b);
    assert_eq!(
        b.game.corp.hand.last().unwrap().id.name(),
        "offworld_office"
    );

    let mut b = encounter("knowledge_seeker");
    picks(&mut b, &["palisade", "hedge_fund", "ballista"]);
    resolve(&mut b);
    assert_eq!(
        names(&b.game.corp.deck[..4]),
        ["palisade", "hedge_fund", "ballista", "hedge_fund"]
    );

    let mut b = encounter("errand_boy");
    picks(&mut b, &["credit", "draw", "credit"]);
    resolve(&mut b);
    assert_eq!(b.game.corp.hand.len(), 5);
    assert_eq!(b.game.corp.credits, 18);
}

#[test]
fn forced_discards_and_returns_keep_grip_rig_and_heap_targets_distinct() {
    let mut b = encounter("harvester");
    picks(
        &mut b,
        &[
            "corroder",
            "akamatsu_mem_chip",
            "daily_casts",
            "corroder",
            "daily_casts",
            "aurora",
        ],
    );
    resolve(&mut b);
    assert!(
        b.game
            .runner
            .hand
            .iter()
            .all(|p| p.id.card().kind == Kind::Event)
    );
    assert_eq!(b.game.runner.hand.len(), 5);

    let mut b = encounter("weir");
    choose(&mut b, "akamatsu_mem_chip");
    resolve(&mut b);
    assert_eq!(
        b.game.runner.discard.last().unwrap().id.name(),
        "akamatsu_mem_chip"
    );

    let mut b = encounter("data_loop");
    picks(&mut b, &["akamatsu_mem_chip", "daily_casts"]);
    resolve(&mut b);
    assert_eq!(
        names(&b.game.runner.deck[..2]),
        ["akamatsu_mem_chip", "daily_casts"]
    );

    let mut b = encounter("jua");
    picks(&mut b, &["corroder", "aurora", "aurora"]);
    resolve(&mut b);
    assert_eq!(b.game.runner.deck[0].id.name(), "aurora");
    assert_eq!(b.game.rig[0].id.name(), "corroder");

    let mut b = encounter("hailstorm");
    let gone = b.game.runner.discard[1].uid;
    choose(&mut b, "aurora");
    resolve(&mut b);
    assert!(!copies(&b.game.runner.discard).contains(&gone));
}

#[test]
fn owl_and_sherlock_return_the_correct_programs_in_stack_order() {
    for print in ["owl", "sherlock_1_0", "sherlock_2_0"] {
        let mut b = encounter(print);
        let first = b.game.rig[0].uid;
        let second = b.game.rig[1].uid;
        resolve(&mut b);
        let deck = copies(&b.game.runner.deck);
        match print {
            "owl" => assert_eq!(deck[0], first),
            "sherlock_1_0" => assert_eq!(deck[..2], [second, first]),
            _ => assert_eq!(deck[deck.len() - 2..], [first, second]),
        }
    }
}

#[test]
fn ablative_barrier_only_installs_non_agendas_away_from_its_server() {
    for target in [
        "ice_wall",
        "pad_campaign",
        "wall_of_static",
        "adonis_campaign",
        "decline",
    ] {
        let mut b = rez(
            "ablative_barrier",
            json!({"corp":{"scored":["project_atlas","hostile_takeover"]}}),
        );
        let source = b
            .game
            .corp
            .hand
            .iter()
            .chain(&b.game.corp.discard)
            .find(|p| p.id.name() == target)
            .map(|p| p.uid);
        assert!(!b.offers().iter().any(|a| a["id"] == "project_atlas"));
        choose(&mut b, target);
        resolve(&mut b);
        if let Some(uid) = source {
            assert!(
                b.game
                    .servers
                    .iter()
                    .any(|s| s.id != "hq" && s.ice.iter().chain(&s.root).any(|p| p.uid == uid))
            );
        } else {
            assert_eq!(target, "decline");
            assert_eq!(b.game.corp.hand.len() + b.game.corp.discard.len(), 6);
        }
    }
}

#[test]
fn crick_and_ansel_install_the_selected_copy_from_archives() {
    for target in ["wall_of_static", "adonis_campaign"] {
        for print in ["crick", "ansel_1_0"] {
            let mut b = encounter(print);
            let source = b
                .game
                .corp
                .discard
                .iter()
                .find(|p| p.id.name() == target)
                .unwrap()
                .uid;
            if print == "ansel_1_0" {
                choose(&mut b, "crypsis");
            }
            choose(&mut b, target);
            resolve(&mut b);
            assert!(
                b.game
                    .servers
                    .iter()
                    .any(|s| s.ice.iter().chain(&s.root).any(|p| p.uid == source))
            );
        }
    }
}

#[test]
fn optional_installation_recovery_and_protection_change_only_the_paying_side() {
    for accept in [true, false] {
        let target = |name| if accept { name } else { "decline" };
        let mut b = encounter("architect");
        let first = b.game.corp.deck[1].uid;
        choose(&mut b, target("ballista"));
        finish_install(&mut b);
        assert_eq!(copies(&b.game.corp.deck).contains(&first), !accept);

        let mut b = encounter("drafter");
        choose(&mut b, target("adonis_campaign"));
        finish_install(&mut b);
        assert_eq!(b.game.corp.hand.len(), if accept { 5 } else { 4 });
        assert_eq!(b.game.corp.discard.len(), if accept { 1 } else { 2 });
        assert_eq!(
            names(&b.game.corp.hand).contains(&"adonis_campaign"),
            accept
        );

        let mut b = attack(json!("vasilisa"), json!({"inner":["ice_wall"]}));
        choose(&mut b, target("ice_wall"));
        resolve(&mut b);
        assert_eq!(ice(&b)[0].advancement, i16::from(accept));
        assert_eq!(b.game.corp.credits, 16 - i16::from(accept));

        let mut b = attack(json!("anvil"), json!({"inner":["ice_wall"]}));
        choose(&mut b, target("ice_wall"));
        resolve(&mut b);
        assert_eq!(ice(&b).len(), 2 - usize::from(accept));
        assert_eq!(b.game.rig.len(), 6);

        for print in ["howler", "minelayer", "bran_1_0"] {
            let mut b = attack(json!(print), json!({"corp":{"hand":["eli_1_0"]}}));
            choose(&mut b, target("eli_1_0"));
            finish_install(&mut b);
            assert_eq!(b.game.corp.hand.len(), usize::from(!accept), "{print}");
            assert_eq!(ice(&b).len(), 1 + usize::from(accept), "{print}");
            if accept && print == "howler" {
                assert!(ice(&b)[0].rezzed);
            }
        }
    }
}

#[test]
fn bloom_can_install_across_centrals_in_a_new_remote_or_directly_inward() {
    for destination in ["rd", "hq", "archives", "new", "inward"] {
        let server = if destination == "hq" { "rd" } else { "hq" };
        let mut b = attack(json!("bloom"), json!({"server":server}));
        if destination == "inward" {
            picks(&mut b, &["decline", "ice_wall"]);
        } else {
            let uid = b.game.corp.hand[0].uid;
            choose(&mut b, "ice_wall");
            let install = Action::Install {
                uid,
                server: Some(destination.into()),
                cost: 0,
            };
            pick_action(&mut b, |a| *a == install);
        }
        finish_install(&mut b);
        let installed = b
            .game
            .servers
            .iter()
            .find(|s| s.ice.first().is_some_and(|p| p.id.name() == "ice_wall"))
            .unwrap();
        match destination {
            "new" => assert!(installed.id.starts_with("remote")),
            "inward" => assert_eq!(installed.id, server),
            _ => assert_eq!(installed.id, destination),
        }
        assert_eq!(b.game.corp.credits, 16);
    }
}

#[test]
fn harmonic_and_hosted_targets_are_chosen_separately_on_rez() {
    // Issue hosted programs as ordinary puzzle pieces, then bind each to
    // its own defender before the Runner declares a run.
    fn host_and_rez(print: &str) -> Board {
        let mut setup = position(
            json!({"id":print,"rezzed":false}),
            json!({"inner":["pulse","wave"]}),
            Runner,
        );
        let rig = setup["rig"].as_array_mut().unwrap();
        let first = rig.len();
        rig.extend([json!("parasite"), json!("knight")]);
        let mut b = Board::open(setup);
        for i in 0..2 {
            b.game.rig[first + i].host = Some(ice(&b)[i].uid);
        }
        b.until_action();
        b.run("hq");
        if b.game.side == Runner {
            b.kind("continue");
        }
        b.choose(|a| a["id"] == print && a["kind"] == "rez");
        b
    }
    let mut b = host_and_rez("bloop");
    choose(&mut b, "wave");
    assert_eq!(
        ice(&b).iter().map(|p| p.rezzed).collect::<Vec<_>>(),
        [true, false, true]
    );

    let mut b = host_and_rez("magnet");
    choose(&mut b, "knight");
    assert_eq!(
        b.game
            .rig
            .iter()
            .find(|p| p.host == Some(ice(&b)[2].uid))
            .unwrap()
            .id
            .name(),
        "knight"
    );

    for accept in [false, true] {
        let mut b = host_and_rez("bumi_1_0");
        choose(&mut b, if accept { "parasite" } else { "decline" });
        assert_eq!(names(&b.game.runner.discard).contains(&"parasite"), accept);
    }
}

#[test]
fn macrophage_purges_trashes_and_removes_different_viruses() {
    let mut b = attack(
        json!("macrophage"),
        json!({"rig":[{"id":"crypsis","counters":{"virus":2}},"datasucker"]}),
    );
    let keep = b.game.rig[0].uid;
    let trash = b.game.rig[1].uid;
    let heap = b.game.runner.discard[0].uid;
    picks(
        &mut b,
        &[
            "#zero",
            "#zero",
            "#zero",
            "#zero",
            "datasucker",
            "#zero",
            "#zero",
            "crypsis",
        ],
    );
    resolve(&mut b);
    assert!(b.game.run.is_none());
    assert_eq!(b.game.piece(keep).unwrap().virus, 0);
    assert!(copies(&b.game.rig).contains(&keep));
    assert!(copies(&b.game.runner.discard).contains(&trash));
    assert!(copies(&b.game.runner.removed).contains(&heap));
}

#[test]
fn builder_splits_advances_and_metamorph_exchanges_the_selected_pair() {
    let config = json!({"inner":["ice_wall","fire_wall","pup"]});
    let mut b = attack(json!("builder"), config.clone());
    picks(&mut b, &["fire_wall", "ice_wall"]);
    resolve(&mut b);
    assert_eq!(
        ice(&b).iter().map(|p| p.advancement).collect::<Vec<_>>(),
        [1, 1, 0, 0]
    );
    let mut b = attack(json!("metamorph"), config);
    picks(&mut b, &["pup", "ice_wall"]);
    resolve(&mut b);
    assert_eq!(
        names(ice(&b)),
        ["pup", "fire_wall", "ice_wall", "metamorph"]
    );
}

#[test]
fn data_hound_trashes_one_card_and_reorders_only_the_exposed_prefix() {
    let mut b = encounter("data_hound");
    let mut order = copies(&b.game.runner.deck);
    let trash = order.remove(1);
    order.swap(0, 1);
    picks(&mut b, &["#positive", "#zero", "sure_gamble", "corroder"]);
    resolve(&mut b);
    assert_eq!(copies(&b.game.runner.deck), order);
    assert!(copies(&b.game.runner.discard).contains(&trash));
}

#[test]
fn kitsune_and_otoroshi_allow_theft_of_the_exact_accessed_agenda() {
    for print in ["kitsune", "otoroshi"] {
        let mut b = attack(json!(print), remote_agenda());
        let source = if print == "kitsune" {
            b.game.corp.hand.last().unwrap().uid
        } else {
            b.game.server("remote1").unwrap().root[0].uid
        };
        choose(&mut b, "project_atlas");
        if print == "otoroshi" {
            picks(&mut b, &["#3", "access"]);
        }
        resolve(&mut b);
        assert!(copies(&b.game.runner.scored).contains(&source));
        assert_eq!(
            names(&b.game.corp.discard).contains(&print),
            print == "kitsune"
        );
    }
}

#[test]
fn sadaka_orders_then_trades_for_one_resource_and_miraju_draws_before_shuffling() {
    let mut b = encounter("sadaka");
    let target = b.game.rig.last().unwrap().uid;
    let rest = copies(&b.game.corp.deck[3..]);
    choose(&mut b, "order");
    assert_eq!(copies(&b.game.corp.deck[3..]), rest);
    picks(&mut b, &["ballista", "hedge_fund", "yes", "pad_campaign"]);
    assert!(names(&b.game.corp.discard).contains(&"pad_campaign"));
    let handle = b.game.uid(target);
    proceed(&mut b);
    b.choose(|a| a["card"] == handle);
    resolve(&mut b);
    assert!(names(&b.game.corp.hand).contains(&"ballista"));
    assert!(copies(&b.game.runner.discard).contains(&target));
    assert_eq!(
        b.game
            .rig
            .iter()
            .filter(|p| p.id.name() == "daily_casts")
            .count(),
        1
    );

    let mut b = encounter("miraju");
    picks(&mut b, &["yes", "ice_wall"]);
    resolve(&mut b);
    assert_eq!(b.game.corp.hand.len(), 4);
    assert!(names(&b.game.corp.deck).contains(&"ice_wall"));
}

#[test]
fn wendigo_suppresses_only_the_selected_installed_program_for_this_run() {
    let mut b = encounter("wendigo");
    choose(&mut b, "crypsis");
    resolve(&mut b);
    let run = b.game.run.as_ref().unwrap();
    for p in &b.game.rig {
        assert_eq!(
            run.run_effects().disabled.contains(&p.uid),
            p.id.name() == "crypsis"
        );
    }
}
