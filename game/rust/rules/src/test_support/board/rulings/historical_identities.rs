use super::super::identity::{deal, turn};
use super::*;

fn setup(print: &str) -> Board {
    deal("setup", print, "starter")
}

fn with_identity(print: &str) -> Board {
    let mut b = board(Runner);
    identity(&mut b, print);
    b
}

#[test]
fn adam_sees_both_identities_before_choosing_directives_and_drawing() {
    ruling!(adam_compulsive_hacker);
    let mut b = setup("adam_compulsive_hacker");
    assert_eq!(b.game.side, Runner);
    let v = frame(&b, Runner);
    assert_eq!(v["decision"], "runner");
    assert_eq!(v["corp"]["identity"]["id"], b.game.corp.identity.id.name());
    assert!(b.game.runner.hand.is_empty());
    exact(&mut b, Action::Name(id("find_the_truth").unwrap()));
    turn(&mut b, Corp);
    let mut rig = b.game.rig.iter().map(|p| p.id.name()).collect::<Vec<_>>();
    rig.sort_unstable();
    assert_eq!(
        rig,
        [
            "always_be_running",
            "neutralize_all_threats",
            "safety_first"
        ]
    );
}

#[test]
fn andromeda_takes_nine_again_after_mulligan() {
    ruling!(andromeda_dispossessed_ristie);
    let mut b = setup("andromeda_dispossessed_ristie");
    b.kind("keep");
    assert_eq!(b.game.runner.hand.len(), 9);
    b.kind("mulligan");
    assert_eq!(b.game.runner.hand.len(), 9);
}

#[test]
fn endless_hunger_cannot_pay_with_aylas_set_aside_copies() {
    ruling!(ayla_endless_hunger);
    let mut b = setup("ayla_bios_rahim_simulant_specialist");
    for _ in 0..2 {
        b.choose_index(0, None);
    }
    turn(&mut b, Runner);
    let hunger = install(&mut b, "endless_hunger", "");
    let res = install(&mut b, "daily_casts", "");
    let ice = live(&mut b, "ice_wall", "rd");
    let aside = ids(&b.game.hosted);
    assert_eq!(aside.len(), 4);
    start_run(&mut b, "rd");
    run::encounter_ice(&mut b.game, ice).unwrap();
    b.game.settle().unwrap();
    let offer = b
        .offers()
        .iter()
        .position(|a| {
            a["card"] == b.game.uid(hunger)
                && (a["kind"] == "ability" || a["breakCount"].is_number())
        })
        .unwrap();
    let action = b.game.actions()[offer].clone();
    explicit(&mut b, action);
    for uid in &aside {
        assert!(card(&b, &b.offers(), *uid).is_none());
    }
    let offer = card(&b, &b.offers(), res).unwrap();
    let action = b.game.actions()[offer].clone();
    explicit(&mut b, action);
    assert!(has(&b.game.runner.discard, res));
    assert!(b.game.run.as_ref().unwrap().subs[0].broken);
    assert_eq!(ids(&b.game.hosted), aside);
}

#[test]
fn chisel_leaves_a_vacant_position_that_cannot_trigger_khan() {
    ruling!(khan_savvy_skiptracer);
    let mut b = with_identity("khan_savvy_skiptracer");
    let wall = live(&mut b, "ice_wall", "rd");
    let chisel = hand(&mut b, "chisel");
    runner::install_free(&mut b.game, chisel).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, wall));
    edit(&mut b, chisel).virus = 1;
    let mimic = hand(&mut b, "mimic");
    attack(&mut b, "rd");
    resolve(&mut b, |b, a| card(b, a, mimic));
    assert!(has(&b.game.corp.discard, wall));
    assert!(has(&b.game.runner.hand, mimic));
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
}

#[test]
fn a_resolving_jailbreak_is_not_a_second_heap_card_for_steve() {
    ruling!(steve_jailbreak);
    let mut b = with_identity("steve_cambridge_master_grifter");
    let heap = discard(&mut b, "sure_gamble");
    let event = hand(&mut b, "jailbreak");
    play_copy(&mut b, event);
    resolve(&mut b, |b, a| {
        assert!(
            !b.game
                .prompt
                .is_some_and(|p| p.source == b.game.runner.identity.uid)
        );
        a.iter()
            .position(|r| r["server"] == "hq" || r["mode"] == "hq")
    });
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
    assert!(has(&b.game.runner.discard, heap) && has(&b.game.runner.discard, event));
}

#[test]
fn find_the_truth_may_resolve_before_steves_heap_choice() {
    ruling!(steve_hq_order);
    let mut b = with_identity("steve_cambridge_master_grifter");
    let directive = install(&mut b, "find_the_truth", "");
    let event = discard(&mut b, "sure_gamble");
    let program = discard(&mut b, "corroder");
    attack(&mut b, "hq");
    let mut looked = false;
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == directive) {
            looked = true;
            return a.iter().position(|r| r["answer"] == true);
        }
        if b.game
            .prompt
            .is_some_and(|p| p.source == b.game.runner.identity.uid)
        {
            assert!(looked);
        }
        card(b, a, directive)
            .or_else(|| card(b, a, program))
            .or_else(|| card(b, a, event))
            .or_else(|| a.iter().position(|r| r["answer"] == true))
    });
    assert!(looked);
    assert!(has(&b.game.runner.hand, event));
}

#[test]
fn alice_trashes_an_hq_agenda_before_the_archives_breach() {
    ruling!(alice_merchant_clan_agitator);
    let mut b = with_identity("alice_merchant_clan_agitator");
    let prize = hand(&mut b, "hostile_takeover");
    b.run("archives");
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.runner.scored, prize));
}

#[test]
fn wu_loses_a_reinstalled_program_and_can_order_both_chameleon_triggers() {
    ruling!(kabonesa_wu_netspace_thrillseeker);
    for first in ["scavenge", "wu", "chameleon"] {
        let mut b = with_identity("kabonesa_wu_netspace_thrillseeker");
        let wu = b.game.runner.identity.uid;
        let program = top(
            &mut b,
            if first == "scavenge" {
                "corroder"
            } else {
                "chameleon"
            },
        );
        roots::activate(&mut b, wu);
        resolve(&mut b, |b, a| {
            card(b, a, program).or_else(|| a.iter().position(|r| r["mode"] == "barrier"))
        });
        if first == "scavenge" {
            play(&mut b, "scavenge");
            resolve(&mut b, |b, a| card(b, a, program));
        }
        assert!(installed(&b, program));
        runner::turn_end(&mut b.game).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            card(b, a, if first == "wu" { wu } else { program })
        });
        match first {
            "wu" => assert!(has(&b.game.runner.removed, program)),
            "chameleon" => assert!(has(&b.game.runner.hand, program)),
            _ => assert!(installed(&b, program)),
        }
    }
}

#[test]
fn building_blocks_waits_for_both_install_reactions_before_rezzing() {
    ruling!(building_blocks);
    ruling!(four_nineteen);
    for (server, demand) in [("hq", false), ("hq", true), ("rd", true)] {
        let mut b = with_identity("419_amoral_scammer");
        act(&mut b, Corp);
        let wall = hand(&mut b, "ice_wall");
        play(&mut b, "building_blocks");
        let mut asks = Vec::new();
        resolve(&mut b, |b, a| {
            if a.iter().any(|r| r["answer"] == true) {
                assert!(!piece(b, wall).rezzed);
                asks.push(b.game.side);
                return a.iter().position(|r| r["answer"] == demand);
            }
            card(b, a, wall).or_else(|| {
                a.iter()
                    .position(|r| r["server"] == server || r["mode"] == server)
            })
        });
        assert!(piece(&b, wall).rezzed);
        assert!(has(&b.game.server(server).unwrap().ice, wall));
        assert_eq!(
            asks,
            if demand {
                vec![Runner, Corp]
            } else {
                vec![Runner]
            }
        );
    }
}

#[test]
fn freedom_can_trash_a_free_operation_without_viruses_but_not_an_agenda() {
    ruling!(freedom_khumalo_crypto_anarchist);
    let mut b = with_identity("freedom_khumalo_crypto_anarchist");
    let agenda = hand(&mut b, "hostile_takeover");
    b.run("hq");
    resolve(&mut b, |b, a| {
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(run::Choice::TrashWithVirus(_))))
        );
        a.iter().position(|r| r["access"] == "steal")
    });
    assert!(has(&b.game.runner.scored, agenda));
    let target = hand(&mut b, "active_policing");
    assert_eq!(piece(&b, target).id.card().cost, Some(0));
    b.run("hq");
    resolve(&mut b, |b, _| {
        b.game
            .actions()
            .iter()
            .position(|a| matches!(a, Action::Encounter(run::Choice::TrashWithVirus(_))))
    });
    assert!(has(&b.game.corp.discard, target));
}

#[test]
fn liza_draws_both_cards_even_when_city_hall_prevents_the_tag() {
    ruling!(liza_talking_thunder_prominent_legislator);
    let mut b = with_identity("liza_talking_thunder_prominent_legislator");
    let hall = install(&mut b, "new_angeles_city_hall", "");
    attack(&mut b, "rd");
    resolve(&mut b, |b, a| {
        card(b, a, hall).or_else(|| {
            b.game.actions().iter().position(|a| {
                matches!(
                    a,
                    Action::Prevent(1) | Action::Runner(runner::Choice::Amount(1))
                )
            })
        })
    });
    assert_eq!(b.game.runner.tags, 0);
    assert_eq!(b.game.runner.credits, 28);
    assert_eq!(b.game.runner.hand.len(), 2);
}

const JESMINDER: &str = "jesminder_sareen_girl_behind_the_curtain";

#[test]
fn funhouse_cannot_offer_a_tag_jesminder_would_prevent() {
    ruling!(jesminder_funhouse);
    let mut b = with_identity(JESMINDER);
    live(&mut b, "funhouse", "rd");
    attack(&mut b, "rd");
    resolve(&mut b, |b, _| {
        assert!(
            !b.game
                .run
                .as_ref()
                .is_some_and(|r| r.run_effects().tag_attempted)
        );
        assert!(
            !b.game
                .prompt
                .is_some_and(|p| piece(b, p.source).id.name() == "funhouse")
        );
        None
    });
    assert!(b.game.run.is_none() && b.game.this_turn.successful.is_empty());
    assert_eq!(b.game.runner.tags, 0);
}

#[test]
fn city_hall_still_consumes_jesminders_first_tag_opportunity() {
    ruling!(jesminder_opportunity);
    let mut b = with_identity(JESMINDER);
    let hall = install(&mut b, "new_angeles_city_hall", "");
    for _ in 0..2 {
        live(&mut b, "data_raven", "rd");
    }
    b.hold(Runner, "encounter-ice");
    attack(&mut b, "rd");
    let mut encounters = Vec::new();
    resolve(&mut b, |b, a| {
        if b.game.window() == Some("encounter-ice")
            && let Some(r) = &b.game.run
            && let Some(ice) = r.ice
            && !encounters.contains(&ice)
            && b.game.actions().contains(&Action::Continue)
        {
            assert_eq!(usize::from(b.game.runner.tags), encounters.len());
            encounters.push(ice);
        }
        if encounters.is_empty()
            && let Some(i) = card(b, a, hall).or_else(|| {
                b.game.actions().iter().position(|r| {
                    matches!(
                        r,
                        Action::Prevent(1) | Action::Runner(runner::Choice::Amount(1))
                    )
                })
            })
        {
            return Some(i);
        }
        b.game.actions().iter().position(|a| {
            matches!(
                a,
                Action::Encounter(run::Choice::AcceptTag(1))
                    | Action::Runner(runner::Choice::Amount(0))
            )
        })
    });
    assert_eq!(encounters.len(), 2);
    assert_eq!(b.game.runner.credits, 28);
}

#[test]
fn tithonium_forfeit_ignores_reinas_rez_surcharge() {
    ruling!(reina_roja_freedom_fighter);
    let mut b = with_identity("reina_roja_freedom_fighter");
    let ice = install(&mut b, "tithonium", "rd");
    let score = scored(&mut b, Corp, "hostile_takeover");
    b.game.corp.credits = 0;
    b.hold(Corp, "approach-ice");
    attack(&mut b, "rd");
    let handle = b.game.uid(ice);
    roots::during(&mut b, |a| a["kind"] == "rez" && a["card"] == handle);
    if has(&b.game.corp.scored, score) {
        select(&mut b, score);
    }
    assert!(b.game.corp.scored.is_empty());
    assert!(piece(&b, ice).rezzed);
}

#[test]
fn leelas_new_hq_copy_joins_docklands_pass_candidates() {
    ruling!(leela_patel_trained_pragmatist);
    let mut b = with_identity("leela_patel_trained_pragmatist");
    install(&mut b, "docklands_pass", "");
    let hidden = install(&mut b, "hostile_takeover", "new");
    let first = hand(&mut b, "project_atlas");
    attack(&mut b, "hq");
    resolve(&mut b, |b, a| {
        card(b, a, hidden).or_else(|| {
            a.iter()
                .position(|r| r["access"] == "steal" || r["answer"] == true)
        })
    });
    assert_eq!(ids(&b.game.runner.scored), [first, hidden]);
}

#[test]
fn nasir_keeps_bad_publicity_separate_and_excludes_additional_rez_costs() {
    ruling!(nasir_meidan_cyber_explorer);
    for event in ["bribery", "tread_lightly"] {
        let mut b = with_identity("nasir_meidan_cyber_explorer");
        let target = install(&mut b, "tithe", "hq");
        b.game.bad_pub = 2;
        b.hold(Corp, "approach-ice");
        act(&mut b, Runner);
        play(&mut b, event);
        if event == "bribery" {
            amount(&mut b, 3);
        }
        b.choose(|a| a["server"] == "hq" || a["mode"] == "hq");
        roots::through(&mut b, |b| {
            b.game.side == Corp && b.game.window() == Some("approach-ice")
        });
        b.hold(Runner, "encounter-ice");
        let handle = b.game.uid(target);
        b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
        assert_eq!(b.game.corp.credits, 26);
        roots::through(&mut b, |b| {
            b.game.side == Runner && b.game.window() == Some("encounter-ice")
        });
        assert_eq!(
            b.game.runner.credits,
            if event == "bribery" { 1 } else { 4 }
        );
        assert_eq!(b.game.run.as_ref().unwrap().credits, 2);
    }
}

#[test]
fn noise_mills_the_top_copy_facedown() {
    ruling!(noise_hacker_extraordinaire);
    let mut b = with_identity("noise_hacker_extraordinaire");
    let top = b.game.corp.deck[0].uid;
    install(&mut b, "datasucker", "");
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.discard, top));
    assert!(!piece(&b, top).faceup);
}

#[test]
fn rebirth_does_not_restart_the_first_operation_of_the_turn() {
    for earlier in [true, false] {
        let mut b = with_identity("noise_hacker_extraordinaire");
        let copy = top(&mut b, "hedge_fund");
        if earlier {
            b.run("rd");
            resolve(&mut b, |_, _| None);
            assert!(has(&b.game.corp.deck, copy));
        }
        play(&mut b, "rebirth");
        exact(
            &mut b,
            Action::Name(id("edward_kim_humanitys_hammer").unwrap()),
        );
        resolve(&mut b, |_, _| None);
        let mut b = b.reopen();
        b.run("rd");
        resolve(&mut b, |_, _| None);
        assert_eq!(has(&b.game.corp.discard, copy), !earlier);
        assert_eq!(has(&b.game.corp.deck, copy), earlier);
    }
}

fn change_identity_after_installing(program: &str) -> (Board, Uid, String) {
    let mut b = with_identity("kabonesa_wu_netspace_thrillseeker");
    let wu = b.game.runner.identity.uid;
    let original = b.game.uid(wu);
    let copy = top(&mut b, program);
    roots::activate(&mut b, wu);
    resolve(&mut b, |b, a| {
        card(b, a, copy).or_else(|| a.iter().position(|r| r["mode"] == "barrier"))
    });
    assert!(installed(&b, copy));
    play(&mut b, "rebirth");
    exact(
        &mut b,
        Action::Name(id("ele_smoke_scovak_cynosure_of_the_net").unwrap()),
    );
    resolve(&mut b, |_, _| None);
    assert!(b.game.piece(wu).is_none());
    (b, copy, original)
}

#[test]
fn rebirth_does_not_cancel_a_temporary_installation() {
    let (b, copy, _) = change_identity_after_installing("corroder");
    for mut branch in [b.reopen(), b] {
        runner::turn_end(&mut branch.game).unwrap();
        settle(&mut branch);
        resolve(&mut branch, |b, a| card(b, a, copy));
        assert!(has(&branch.game.runner.removed, copy));
        assert!(!installed(&branch, copy));
    }
}

#[test]
fn rebirth_keeps_the_choice_between_return_and_removal() {
    let (mut b, copy, wu) = change_identity_after_installing("chameleon");
    runner::turn_end(&mut b.game).unwrap();
    settle(&mut b);
    let rows = b.offers();
    assert_eq!(rows.len(), 2);
    let i = rows.iter().position(|r| r["card"] == wu).unwrap();
    assert_eq!(rows[i]["id"], "kabonesa_wu_netspace_thrillseeker");
    assert_eq!(rows[i]["trigger"], "turnEnd");
    let order = &frame(&b, Runner)["reaction"]["order"]["cards"];
    assert_eq!(order[i], wu);
    assert!(frame(&b, Corp)["reaction"]["order"].is_null());
    let obs = b.game.observe(Runner, &b.game.actions()).unwrap();
    assert_eq!(obs.offers[i].card.as_ref(), Some(&wu));
    assert_eq!(
        obs.offers[i].id,
        Some(id("kabonesa_wu_netspace_thrillseeker").unwrap())
    );
    for first in [i, 1 - i] {
        let mut branch = b.reopen();
        branch.choose_index(first, None);
        resolve(&mut branch, |_, _| None);
        assert_eq!(has(&branch.game.runner.removed, copy), first == i);
        assert_eq!(has(&branch.game.runner.hand, copy), first != i);
    }
}

#[test]
fn rebirth_keeps_a_scheduled_removal_through_an_intervening_question() {
    let (mut b, copy, wu) = change_identity_after_installing("corroder");
    let taka = install(&mut b, "trickster_taka", "");
    edit(&mut b, taka).credits = 3;
    runner::turn_end(&mut b.game).unwrap();
    settle(&mut b);
    let mut order = b.game.actions();
    assert_eq!(order.len(), 2);
    order.sort_by_key(|a| *a != Action::Runner(runner::Choice::Order(taka)));
    b.game
        .apply_order(&order, crate::TriggerPlan::Order)
        .unwrap();
    assert_eq!(frame(&b, Runner)["reaction"]["queued"][0]["uid"], wu);
    assert!(frame(&b, Corp)["reaction"]["queued"].is_null());
    for mut branch in [b.reopen(), b] {
        exact(&mut branch, Action::Answer(false));
        resolve(&mut branch, |b, a| card(b, a, copy));
        assert!(has(&branch.game.runner.discard, taka));
        assert!(has(&branch.game.runner.removed, copy));
        assert!(!branch.game.requires_schedule_reader());
    }
}
