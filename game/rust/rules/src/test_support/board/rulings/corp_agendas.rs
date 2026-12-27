use super::*;

pub(super) fn setup(side: Side) -> Board {
    let mut b = table();
    act(&mut b, side);
    b.game.turn = 2;
    b.game.serial = 1;
    b.game.runner.clicks = 4;
    b.game.corp.clicks = 3;
    b
}

fn destination(a: &[Value], server: &str) -> Option<usize> {
    a.iter()
        .position(|r| r["server"] == server || r["mode"] == server)
}

fn score_card(b: &mut Board, uid: Uid) {
    act(b, Corp);
    exact(b, Action::Score(uid));
}

#[test]
fn architect_deployment_preserves_unchosen_order_and_resolves_install_before_rez() {
    ruling!(
        [383, 1107],
        "Architect preserves unchosen order and reacts to installation before rezzing (fixture)"
    );
    let mut b = setup(Corp);
    // A real reaction checks the installed card before its automatic rez.
    let deployment = agenda(&mut b, "architect_deployment_test", "new");
    identity(&mut b, "419_amoral_scammer");
    b.game.serial += 1;
    b.game.installed_roots.clear();
    let before = ids(&b.game.corp.deck);
    let campaign = top(&mut b, "nico_campaign");
    score_card(&mut b, deployment);
    let mut observed = false;
    resolve(&mut b, |b, a| {
        if b.game.side == Runner && b.game.actions().contains(&Action::Answer(false)) {
            assert!(installed(b, campaign));
            assert!(!piece(b, campaign).rezzed);
            observed = true;
        }
        b.game
            .actions()
            .iter()
            .position(|x| *x == Action::Select(campaign))
            .or_else(|| destination(a, "new"))
    });
    assert_eq!(ids(&b.game.corp.deck), before);
    assert!(observed && piece(&b, campaign).rezzed);
}

#[test]
fn sting_counts_opposing_scored_copies_for_either_player() {
    ruling!(
        [388],
        "Sting counts only copies scored by the opposite player"
    );
    for side in [Corp, Runner] {
        for n in 0..=2 {
            let mut b = setup(side);
            for i in 0..2 {
                scored(&mut b, if i < n { side.other() } else { side }, "sting");
            }
            let target = agenda(&mut b, "sting", "new");
            if side == Corp {
                score_card(&mut b, target);
            } else {
                let server = site(&b, target);
                attack(&mut b, &server);
            }
            resolve(&mut b, |_, a| a.iter().position(|r| r["access"] == "steal"));
            assert_eq!(b.game.runner.hand.len(), 4 - n, "{side:?} {n}");
        }
    }
}

#[test]
fn winning_theft_precedes_divested_trust_and_fujii_damage() {
    ruling!(
        [395, 948],
        "game-winning theft wins before Divested Trust or Fujii damage (fixture)"
    );
    let mut b = setup(Runner);
    let trust = scored(&mut b, Corp, "divested_trust");
    b.game.runner.points = b.game.goal - 2;
    b.game.runner.deck.append(&mut b.game.runner.hand);
    let prize = top(&mut b, "fujii_asset_retrieval");
    b.run("rd");
    resolve(&mut b, |_, a| a.iter().position(|r| r["access"] == "steal"));
    assert_eq!(b.game.winner, Some(Runner));
    assert_eq!(ids(&b.game.corp.scored), [trust]);
    assert!(has(&b.game.runner.scored, prize));
}

#[test]
fn midnight_skips_an_overfull_discard_after_the_last_click() {
    ruling!([671], "Midnight-3 skips an overfull discard");
    let mut b = table();
    let arcology = agenda(&mut b, "midnight_3_arcology", "new");
    super::super::identity::start(&mut b, Corp);
    exact(&mut b, Action::Score(arcology));
    for _ in 0..3 {
        finish(&mut b);
        b.kind("credit");
    }
    finish(&mut b);
    b.kind("end-turn");
    super::super::identity::through(&mut b, |b| b.game.active == Runner);
    assert!(b.game.corp.hand.len() > b.game.hand_limit(Corp));
}

#[test]
fn blood_in_the_water_requirement_follows_grip_even_in_the_runner_score_area() {
    ruling!(
        [680, 681],
        "Blood in the Water exposes the current grip size for lookup before and after theft (fixture)"
    );
    let mut b = setup(Runner);
    let target = top(&mut b, "blood_in_the_water");
    b.run("rd");
    let mut checked = false;
    resolve(&mut b, |b, a| {
        if b.game.accessed_card() == Some(target) {
            checked = true;
            assert_eq!(b.game.requirement(piece(b, target)), 5);
        }
        a.iter().position(|r| r["access"] == "steal")
    });
    assert!(checked && has(&b.game.runner.scored, target));
    b.game.draw(Runner, 1).unwrap();
    assert_eq!(b.game.requirement(piece(&b, target)), 6);
}

#[test]
fn regenesis_distinguishes_a_played_operation_from_moon_pool_removal() {
    ruling!(
        [682, 683],
        "Regenesis sees an operation entering Archives but not Moon Pool removal"
    );
    ruling!(
        [684, 685],
        "Moon Pool removes itself and shuffles zero cards without spoiling Regenesis"
    );
    for operation in [true, false] {
        let mut b = setup(Corp);
        let target = agenda(&mut b, "regenesis", "new");
        let bonus = roots::archived(&mut b, "greenmail");
        b.game.serial += 1;
        if operation {
            play(&mut b, "seamless_launch");
            resolve(&mut b, |b, a| card(b, a, target));
        } else {
            let moon = live(&mut b, "moon_pool", "new");
            let before = ids(&b.game.corp.deck);
            roots::activate(&mut b, moon);
            resolve(&mut b, |_, _| None);
            assert!(has(&b.game.corp.removed, moon));
            assert!(!b.game.added_archives);
            assert_ne!(ids(&b.game.corp.deck), before);
        }
        score_card(&mut b, target);
        resolve(&mut b, |b, a| {
            card(b, a, bonus).or_else(|| a.iter().position(|r| r["answer"] == true))
        });
        assert!(has(
            if operation {
                &b.game.corp.discard
            } else {
                &b.game.corp.scored
            },
            bonus
        ));
    }
}

#[test]
fn paying_azef_with_its_discount_cannot_score_the_underadvanced_agenda() {
    ruling!(
        [722],
        "losing a discount while paying Azef cannot score an underadvanced agenda (fixture)"
    );
    let mut b = setup(Corp);
    let target = agenda(&mut b, "azef_protocol", "new");
    let server = site(&b, target);
    // The reference replaces a card's text to model a one-point discount.
    // The printed SanSan supplies that exact local modifier.
    let tax = live(&mut b, "sansan_city_grid", &server);
    let needed = b.game.requirement(piece(&b, target));
    edit(&mut b, target).advancement = needed;
    score_card(&mut b, target);
    resolve(&mut b, |b, a| card(b, a, tax));
    assert!(has(&b.game.corp.discard, tax));
    assert!(installed(&b, target));
    assert_eq!(b.game.requirement(piece(&b, target)), needed + 1);
}

#[test]
fn hybrid_pays_after_optional_trash_and_hermes_returns_the_unrezzed_ice() {
    ruling!(
        [793, 794, 935],
        "Hybrid pays install after optional trash and Hermes returns the new unrezzed card"
    );
    for manual in [true, false] {
        for overwrite in [true, false] {
            let mut b = setup(Corp);
            b.game.manual_windows[Runner as usize] = manual;
            let target = agenda(&mut b, "hybrid_release", "new");
            let next = roots::archived(&mut b, "palisade");
            let old = install(&mut b, "tithe", "rd");
            install(&mut b, "hermes", "");
            score_card(&mut b, target);
            let mut prompted = false;
            resolve(&mut b, |b, a| {
                if b.game.side == Runner
                    && b.game
                        .actions()
                        .contains(&Action::Runner(runner::Choice::Pick(next)))
                {
                    assert!(installed(b, next) && !piece(b, next).rezzed);
                    assert!(!prompted);
                    assert_eq!(a.len(), if overwrite { 1 } else { 2 });
                    prompted = true;
                }
                card(b, a, next)
                    .or_else(|| destination(a, "rd"))
                    .or_else(|| if overwrite { card(b, a, old) } else { None })
            });
            // Only the overwrite leaves a single forced target. Both timing
            // modes must install the same piece and return it before any rez.
            assert_eq!(prompted, manual || !overwrite);
            assert!(b.installs.contains(&next));
            assert!(has(&b.game.corp.hand, next));
            assert_eq!(b.game.corp.credits, if overwrite { 5 } else { 4 });
            assert_eq!(has(&b.game.corp.discard, old), overwrite);
            assert_eq!(installed(&b, old), !overwrite);
        }
    }
}

#[test]
fn two_stegodons_stack_after_an_independent_derez_for_a_later_installed_breaker() {
    ruling!(
        [875, 876, 877],
        "Stegodon stacks and affects breakers installed after another source derezzed ice"
    );
    let mut b = setup(Runner);
    for _ in 0..2 {
        scored(&mut b, Corp, "stegodon_mk_iv");
    }
    let ice = live(&mut b, "tithe", "rd");
    start_run(&mut b, "rd");
    b.game.derez(ice).unwrap();
    b.game.settle().unwrap();
    let program = install(&mut b, "cleaver", "");
    let strength = piece(&b, program).id.card().strength.unwrap();
    assert_eq!(run::strength(&b.game, program), Some(strength - 4));
}

#[test]
fn slash_and_burn_expends_only_from_hq_and_enters_archives_faceup() {
    ruling!(
        [893, 894],
        "Slash and Burn expends only from HQ and enters Archives faceup"
    );
    let mut b = table();
    let source = hand(&mut b, "slash_and_burn_agriculture");
    let past = scored(&mut b, Corp, "slash_and_burn_agriculture");
    super::super::identity::start(&mut b, Corp);
    assert!(!b.offers().iter().any(|a| a["card"] == b.game.uid(past)));
    b.kind("expend");
    assert!(has(&b.game.corp.discard, source));
    assert!(piece(&b, source).faceup);
}

#[test]
fn the_runner_cannot_use_stolen_activated_abilities() {
    ruling!(
        [909, 1133],
        "neither stolen activated ability is usable by the Runner"
    );
    for print in ["oracle_thinktank", "next_big_thing"] {
        let mut b = setup(Runner);
        let target = top(&mut b, print);
        b.run("rd");
        resolve(&mut b, |_, a| a.iter().position(|r| r["access"] == "steal"));
        assert!(has(&b.game.runner.scored, target));
        assert!(
            !b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Ability{uid,..}if *uid==target))
        );
        b.game.corp.clicks = 1;
        b.game.runner.clicks = 1;
        assert_eq!(
            crate::definition(piece(&b, target).id)
                .unwrap()
                .abilities
                .iter()
                .filter(|a| a.usable(Corp, Corp))
                .count(),
            1
        );
        act(&mut b, Corp);
        assert_eq!(
            b.game
                .actions()
                .iter()
                .filter(|a| matches!(a,Action::Ability{uid,..}if *uid==target))
                .count(),
            1
        );
    }
}

#[test]
fn kingmaking_can_decline_the_search_and_draw_nothing() {
    ruling!([1032], "Kingmaking permits zero draws");
    let mut b = setup(Corp);
    let before = b.game.corp.deck.len();
    score(&mut b, "kingmaking");
    resolve(&mut b, |b, _| {
        b.game.actions().iter().position(|a| {
            matches!(
                a,
                Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0))
            )
        })
    });
    assert_eq!(b.game.corp.deck.len(), before);
}

#[test]
fn the_basalt_spire_may_reclaim_the_card_just_milled() {
    ruling!([1045], "Basalt Spire can reclaim the card just milled");
    let mut b = setup(Corp);
    let agenda = scored(&mut b, Corp, "the_basalt_spire");
    edit(&mut b, agenda).agenda = 2;
    let target = b.game.corp.deck[0].uid;
    roots::activate(&mut b, agenda);
    resolve(&mut b, |b, a| card(b, a, target));
    assert!(has(&b.game.corp.hand, target));
}

#[test]
fn copying_megaprix_on_score_counts_the_actual_megaprix() {
    ruling!(
        [1114],
        "an agenda copying Megaprix on-score sees the actual Megaprix (Bifrost fixture)"
    );
    let mut b = setup(Corp);
    let original = scored(&mut b, Runner, "megaprix_qualifier");
    let target = scored(&mut b, Corp, "offworld_office");
    // Model the ruling's copied-text fixture, keeping both physical cards.
    b.game.announce_current(Corp, target, false).unwrap();
    b.game.copy_scored_text(target, original).unwrap();
    b.game.trigger(target, crate::Event::Scored).unwrap();
    settle(&mut b);
    assert_eq!(piece(&b, target).agenda, 1);
}

#[test]
fn excess_advancements_consider_the_actual_reduced_scoring_requirement() {
    ruling!(
        [1132, 1163, 1175, 1219],
        "excess advancements count against the reduced scoring requirement (fixture)"
    );
    for print in [
        "embedded_reporting",
        "project_ingatan",
        "sericulture_expansion",
        "off_the_books",
    ] {
        let mut b = setup(Corp);
        let target = agenda(&mut b, print, "new");
        let server = site(&b, target);
        live(&mut b, "sansan_city_grid", &server);
        assert_eq!(b.game.requirement(piece(&b, target)), 2);
        edit(&mut b, target).advancement = 3;
        score_card(&mut b, target);
        resolve(&mut b, |_, _| None);
        assert_eq!(
            piece(&b, target).agenda,
            if print == "embedded_reporting" { 2 } else { 1 },
            "{print}"
        );
    }
}

#[test]
fn greenmail_cannot_finance_biawak_before_the_rez_is_paid() {
    ruling!(
        [1216, 1217],
        "forfeiting Greenmail cannot finance the remaining Biawak rez cost"
    );
    for credits in [0, 4] {
        let mut b = setup(Runner);
        let mail = scored(&mut b, Corp, "greenmail");
        let ice = install(&mut b, "biawak", "rd");
        b.game.corp.credits = credits;
        b.hold(Corp, "approach-ice");
        attack(&mut b, "rd");
        roots::through(&mut b, |b| {
            b.game.window() == Some("approach-ice") && b.game.side == Corp
        });
        let menu = b.game.actions();
        assert!(
            !menu
                .iter()
                .any(|a| matches!(a,Action::Ability{uid,..}if *uid==mail))
        );
        let offer = menu
            .into_iter()
            .find(|a| matches!(a,Action::Rez{uid,..}if *uid==ice));
        assert_eq!(offer.is_some(), credits == 4);
        if let Some(offer) = offer {
            exact(&mut b, offer);
            if has(&b.game.corp.scored, mail) {
                select(&mut b, mail);
            }
        }
        assert_eq!(piece(&b, ice).rezzed, credits == 4);
        assert_eq!(b.game.corp.credits, credits);
        assert_eq!(has(&b.game.corp.scored, mail), credits == 0);
    }
}

#[test]
fn two_false_leads_consume_the_full_runner_click_allotment() {
    ruling!(
        [1277],
        "consecutive False Leads spend all four allotted Runner clicks"
    );
    let mut b = table();
    let first = scored(&mut b, Corp, "false_lead");
    let second = scored(&mut b, Corp, "false_lead");
    super::super::identity::start(&mut b, Corp);
    super::super::identity::through(&mut b, |b| b.game.active == Runner);
    assert_eq!(b.game.runner.clicks, 4);
    roots::activate(&mut b, first);
    roots::activate(&mut b, second);
    assert_eq!(b.game.runner.clicks, 0);
    assert!(!b.game.actions().contains(&Action::Credit));
}

fn repeat_encounter(b: &Board, rows: &[Value]) -> Option<usize> {
    b.game
        .actions()
        .iter()
        .position(|a| {
            matches!(
                a,
                Action::CorpChoice(crate::corp_extra::orders::Choice::Pay(1))
            )
        })
        .or_else(|| {
            b.game.actions().iter().position(|a| {
                matches!(
                    a,
                    Action::Answer(true) | Action::Encounter(run::Choice::JackOut)
                )
            })
        })
        .or_else(|| rows.iter().position(|r| r["kind"] == "jack-out"))
        .or_else(|| {
            b.game
                .actions()
                .iter()
                .position(|a| matches!(a, Action::Select(_)))
        })
}

#[test]
fn repeated_encounters_offer_fresh_bypasses_without_repeating_the_pass() {
    ruling!(
        [1066, 1070, 1071],
        "forced encounters bypass independently and do not pass ice again (Kyuban fixture)"
    );
    let mut b = setup(Runner);
    for _ in 0..2 {
        scored(&mut b, Corp, "sisyphus_protocol");
    }
    let ice = live(&mut b, "tithe", "rd");
    act(&mut b, Runner);
    for print in ["physarum_entangler", "kyuban"] {
        let p = super::super::program_audit::put(&mut b, print);
        assert_eq!(piece(&b, p).host, Some(ice));
    }
    b.game.runner.credits = 10;
    act(&mut b, Runner);
    b.run("rd");
    resolve(&mut b, repeat_encounter);
    assert_eq!(b.game.runner_state.encounter_count, 3);
    assert_eq!(b.game.runner.hand.len(), 5);
    // Three bypasses cost two each. Kyuban pays two just once.
    assert_eq!(b.game.runner.credits, 6);
}

#[test]
fn derezzing_a_passed_ice_cancels_a_pending_repeat_without_opening_another() {
    ruling!(
        [1068, 1353],
        "Capybara stops an already-pending encounter while Knowledge Seeker never triggers one"
    );
    for cap in [true, false] {
        let mut b = setup(Runner);
        let source = scored(&mut b, Corp, "sisyphus_protocol");
        let ice = live(&mut b, if cap { "tithe" } else { "knowledge_seeker" }, "rd");
        if cap {
            super::super::program_audit::put(&mut b, "physarum_entangler");
            install(&mut b, "capybara", "");
        } else {
            edit(&mut b, ice).virus = 3;
        }
        b.game.corp.credits = 5;
        act(&mut b, Runner);
        b.run("rd");
        let mut prompted = false;
        resolve(&mut b, |b, a| {
            prompted |= b.game.prompt.is_some_and(|p| p.source == source);
            repeat_encounter(b, a)
        });
        assert_eq!(prompted, cap);
        assert_eq!(b.game.runner_state.encounter_count, 1);
        assert!(!piece(&b, ice).rezzed);
        if cap {
            assert_eq!(b.game.corp.credits, 4);
        }
    }
}

#[test]
fn paid_redirection_completes_the_original_window_before_starting_the_new_route() {
    use crate::run::{Choice::ClickBreak, Window::*};

    for window in [ApproachIce, EncounterIce, ApproachServer] {
        let mut b = setup(Runner);
        let source = scored(&mut b, Corp, "proprionegation");
        edit(&mut b, source).agenda = 1;
        let asset = install(&mut b, "urtica_cipher", "new");
        let ice = match window {
            ApproachIce => Some(install(&mut b, "ice_wall", "rd")),
            EncounterIce => Some(live(&mut b, "eli_1_0", "rd")),
            _ => None,
        };
        start_run(&mut b, "rd");
        for _ in 0..16 {
            if b.game.side == Runner && b.game.run.as_ref().unwrap().phase == window {
                break;
            }
            explicit(&mut b, Action::Continue);
        }
        assert_eq!(b.game.window(), window.paid());
        let click_break = |a: &Action| matches!(a, Action::Encounter(ClickBreak(_)));
        let rez_ice = |a: &Action| matches!(a, Action::Rez { uid, .. } if Some(*uid) == ice);
        assert_eq!(
            b.game.actions().iter().any(click_break),
            window == EncounterIce
        );
        explicit(&mut b, Action::Continue);
        assert_eq!(b.game.actions().iter().any(rez_ice), window == ApproachIce);
        let activate = b
            .game
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Ability { uid, .. } if *uid == source))
            .unwrap();
        explicit(&mut b, activate);

        let mut b = b.reopen();
        assert_eq!((b.game.side, b.game.window()), (Corp, window.paid()));
        let seat = b.game.observe(Corp, &b.game.actions()).unwrap();
        let run = seat.run.unwrap();
        assert_eq!((run.server.as_str(), run.phase), ("archives", "movement"));
        assert!(!b.game.actions().iter().any(rez_ice));
        if window != EncounterIce {
            explicit(
                &mut b,
                Action::Rez {
                    uid: asset,
                    cost: 0,
                },
            );
            assert!(piece(&b, asset).rezzed);
        }
        explicit(&mut b, Action::Continue);
        assert_eq!((b.game.side, b.game.window()), (Runner, window.paid()));
        assert!(!b.game.actions().iter().any(click_break));
        explicit(&mut b, Action::Continue);
        assert_eq!(b.game.window(), Some("movement"));
        assert!(b.game.run.as_ref().unwrap().ice.is_none());
        assert_eq!(piece(&b, source).agenda, 0);
    }
}

#[test]
fn archive_redirection_allows_jacking_out_only_after_passing_the_outermost_ice() {
    ruling!(
        [1173, 1174],
        "Archives redirection allows a jack out only after the outermost ice"
    );
    for defended in [true, false] {
        let mut b = setup(Runner);
        let source = scored(&mut b, Corp, "proprionegation");
        edit(&mut b, source).agenda = 1;
        if defended {
            live(&mut b, "tithe", "archives");
        }
        act(&mut b, Runner);
        b.hold(Corp, "initiation");
        b.run("rd");
        let mut jacked = false;
        resolve(&mut b, |b, a| {
            if let Some(i) = a.iter().position(|x| x["card"] == b.game.uid(source)) {
                return Some(i);
            }
            if let Some(i) = a.iter().position(|x| x["kind"] == "jack-out") {
                let r = b.game.run.as_ref().unwrap();
                assert_eq!(r.server, "archives");
                assert_eq!(r.encounters, u16::from(defended));
                jacked = true;
                return Some(i);
            }
            None
        });
        assert!(jacked);
    }
}

#[test]
fn a_staged_installation_outside_hq_can_reveal_stoke_without_turning_it_faceup() {
    ruling!(
        [1033],
        "Stoke installed while set aside is not installed from HQ (fixture)"
    );
    let mut b = setup(Corp);
    let stoke = top(&mut b, "stoke_the_embers");
    let staged = b.game.corp.deck.remove(0);
    b.game.corp.resolving.push(staged);
    b.game.install_corp(stoke, "new".into(), 0).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| {
        card(b, a, stoke).or_else(|| {
            b.game
                .actions()
                .iter()
                .position(|x| *x == Action::Answer(true))
        })
    });
    assert_eq!(b.game.corp.credits, 7);
    assert_eq!(piece(&b, stoke).advancement, 1);
    let board = frame(&b, Runner);
    let server = board["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == site(&b, stoke))
        .unwrap();
    assert_eq!(
        server["root"][0],
        serde_json::json!({"uid":b.game.uid(stoke),"seenId":"stoke_the_embers","counters":{"advancement":1}})
    );
}

#[test]
fn a_copied_forfeit_reaction_outside_the_score_area_cannot_pay_the_cost() {
    ruling!(
        [395],
        "copied Divested Trust outside the score area cannot forfeit (fixture)"
    );
    let mut b = setup(Corp);
    let copy = live(&mut b, "nico_campaign", "new");
    let agenda = scored(&mut b, Runner, "greenmail");
    let trust = scored(&mut b, Runner, "divested_trust");
    b.game.announce_current(Corp, copy, false).unwrap();
    b.game.copy_scored_text(copy, trust).unwrap();
    b.game
        .trigger_on(copy, crate::Event::AgendaStolen, Some(agenda))
        .unwrap();
    settle(&mut b);
    assert!(b.game.prompt.is_none());
    assert!(has(&b.game.runner.scored, agenda));
    assert!(installed(&b, copy));
}

#[test]
fn lotus_moves_a_blanked_grid_to_the_only_eligible_server_and_restores_its_income() {
    ruling!(
        [1343, 1344, 1345, 1346, 1347, 1349],
        "Lotus respects locations and regions and restores moved upgrade abilities"
    );
    let mut b = setup(Corp);
    let lotus = scored(&mut b, Corp, "lotus_haze");
    edit(&mut b, lotus).agenda = 3;
    let grid = live(&mut b, "tranquility_home_grid", "new");
    let from = site(&b, grid);
    live(&mut b, "la_costa_grid", "new");
    let target = live(&mut b, "nico_campaign", "new");
    let dest = site(&b, target);
    b.game.serial += 1;
    b.game.installed_roots.clear();
    let pool = b.game.corp.credits;
    install(&mut b, "nico_campaign", &from);
    resolve(&mut b, |_, a| a.iter().position(|r| r["mode"] == "gain"));
    assert_eq!(b.game.corp.credits, pool + 2);
    act(&mut b, Runner);
    start_run(&mut b, &from);
    b.game.run.as_mut().unwrap().spec.suppress_root = true;
    assert!(b.game.suppressed(grid));
    let handle = b.game.uid(lotus);
    roots::during(&mut b, |r| r["card"] == handle);
    if card(&b, &b.offers(), grid).is_some() {
        select(&mut b, grid);
    }
    let offers = b.offers();
    assert_eq!(offers.len(), 1, "{offers:?}");
    assert_eq!(destination(&offers, &dest), Some(0));
    b.choose_index(0, None);
    assert_eq!(site(&b, grid), dest);
    assert!(!b.game.suppressed(grid) && piece(&b, target).rezzed);
    install(&mut b, "malapert_data_vault", &dest);
    resolve(&mut b, |_, a| a.iter().position(|r| r["mode"] == "gain"));
    assert_eq!(b.game.corp.credits, pool + 4);
}

#[test]
fn end_of_turn_installs_or_draws_after_discard_do_not_reopen_the_hand_limit() {
    ruling!(
        [1162, 1218],
        "discard happens once before Ingatan or Off the Books"
    );
    for books in [true, false] {
        let mut b = table();
        let agenda = scored(
            &mut b,
            Corp,
            if books {
                "off_the_books"
            } else {
                "project_ingatan"
            },
        );
        edit(&mut b, agenda).agenda = 1;
        let target = if books {
            let target = top(&mut b, "hedge_fund");
            top(&mut b, "palisade");
            target
        } else {
            hand(&mut b, "palisade")
        };
        super::super::identity::start(&mut b, Corp);
        for _ in 0..3 {
            b.kind("credit");
        }
        b.kind("end-turn");
        for _ in 0..32 {
            if b.game.active != Corp {
                break;
            }
            let rows = b.offers();
            let i = card(&b, &rows, target).unwrap_or(0);
            b.choose_index(i, None);
        }
        assert_eq!(b.game.active, Runner);
        assert!(if books {
            has(&b.game.corp.hand, target)
        } else {
            installed(&b, target)
        });
        assert_eq!(b.game.corp.hand.len(), if books { 6 } else { 5 });
    }
}

#[test]
fn a_free_steal_counts_vacheron_as_a_theft_and_score_transfers_keep_its_counters() {
    ruling!(
        [425],
        "Vacheron counts as a theft through Whistleblower and keeps counters across score areas (fixture)"
    );
    let mut b = setup(Runner);
    b.game.corp.hand.clear();
    let v = hand(&mut b, "project_vacheron");
    let whistler = hand(&mut b, "whistleblower");
    let free = (piece(&b, v).id, crate::Source::from(piece(&b, whistler)));
    start_run(&mut b, "hq");
    b.game.run.as_mut().unwrap().free_steals.push(free);
    resolve(&mut b, |_, a| {
        assert!(!a.iter().any(|r| r["access"] == "steal"));
        None
    });
    assert!(has(&b.game.runner.scored, v));
    assert_eq!(b.game.stolen_points, 3);
    assert_eq!(b.game.runner.points, 0);
    b.game.stolen_last_turn = b.game.stolen_this_turn;
    act(&mut b, Corp);
    let game_over = hand(&mut b, "game_over");
    assert!(playable(&b, game_over));
    let other = scored(&mut b, Corp, "offworld_office");
    b.game.swap_scores(other, v).unwrap();
    assert_eq!(piece(&b, v).score_points(Corp), Some(3));
    assert_eq!(piece(&b, v).agenda, 4);
    b.game.begin_turn(Runner).unwrap();
    settle(&mut b);
    resolve(&mut b, |_, _| None);
    assert_eq!(piece(&b, v).agenda, 4);
    b.game.swap_scores(v, other).unwrap();
    assert_eq!(piece(&b, v).agenda, 8);
    let host = install(&mut b, "leech", "");
    let mut copy = super::super::identity::copy(&mut b, "project_vacheron");
    let hosted = copy.uid;
    copy.host = Some(host);
    b.game.rig.push(copy);
    let source = b.game.detach(hosted).unwrap();
    b.game.enter_score_area(source, Runner, false).unwrap();
    assert_eq!(piece(&b, hosted).score_points(Runner), Some(0));
    assert_eq!(piece(&b, hosted).agenda, 4);
}

#[test]
fn a_pending_repeat_follows_the_passed_copy_but_a_destroyed_ice_cannot_start_one() {
    ruling!(
        [1067, 1069],
        "Sisyphus follows swapped ice but cannot react to destroyed ice (fixture)"
    );
    let mut b = setup(Runner);
    let source = scored(&mut b, Corp, "sisyphus_protocol");
    let ice = live(&mut b, "tithe", "rd");
    let other = install(&mut b, "palisade", "hq");
    act(&mut b, Runner);
    b.run("rd");
    roots::through(&mut b, |b| {
        b.game.prompt.is_some_and(|p| p.source == source)
    });
    runner::swap_ice(&mut b.game, Runner, ice, other).unwrap();
    assert_eq!(site(&b, ice), "hq");
    resolve(&mut b, repeat_encounter);
    assert_eq!(b.game.runner_state.encounter_count, 2);
    assert_eq!(b.game.runner.hand.len(), 3);
    b.game.serial += 1;
    b.hold(Runner, "encounter-ice");
    b.run("hq");
    roots::through(&mut b, |b| b.game.window() == Some("encounter-ice"));
    b.game.trash_by(Runner, ice).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, _| {
        assert!(!b.game.prompt.is_some_and(|p| p.source == source));
        None
    });
    assert_ne!(piece(&b, source).used, Some(b.game.serial));
    assert!(has(&b.game.corp.discard, ice));
}

#[test]
fn flower_sermon_reveals_the_original_top_and_returns_a_card_after_draw_replacements() {
    ruling!(
        [431],
        "Flower Sermon reveals before draw modifiers, then returns a card even if drawn cards were diverted (fixture)"
    );
    let mut b = setup(Corp);
    let source = scored(&mut b, Corp, "flower_sermon");
    b.game.piece_mut(source).unwrap().agenda = 5;
    let back = hand(&mut b, "tithe");
    let third = top(&mut b, "palisade");
    let second = top(&mut b, "offworld_office");
    let first = top(&mut b, "ice_wall");
    let print = piece(&b, first).id;
    let instructions = trace7_cards::definition(piece(&b, source).id)
        .unwrap()
        .abilities[0]
        .effects();
    let [reveal, crate::Effect::Draw(count), return_to_rd] = instructions else {
        panic!("{instructions:?}")
    };
    // Inject the ruling's synthetic before/after-draw observers precisely at
    // the draw instruction, while resolving the card's real ordered effects.
    b.game.begin_recording();
    b.game.effects(Corp, source, &[*reveal]).unwrap();
    settle(&mut b);
    assert_eq!(*count, 2);
    assert!(b.game.activity().events.iter().any(|e| matches!(&e.fact,
        crate::Occurrence::Reveal{side:Corp,ids,..} if ids==&[print])));
    let changed = b.game.corp.deck.remove(1);
    b.game.corp.deck.push(changed);
    b.game
        .effects(Corp, source, &[crate::Effect::Draw(*count)])
        .unwrap();
    settle(&mut b);
    for uid in [first, third] {
        assert!(has(&b.game.corp.hand, uid));
        b.game.remove_from_game(uid).unwrap();
    }
    b.game.effects(Corp, source, &[*return_to_rd]).unwrap();
    settle(&mut b);
    resolve(&mut b, |b, a| card(b, a, back));
    assert_eq!(b.game.corp.deck[0].uid, back);
    assert_eq!(b.game.corp.deck.last().unwrap().uid, second);
}

#[test]
fn longevity_serum_finishes_before_the_opposing_score_reaction_can_mill() {
    ruling!(
        [514],
        "Longevity Serum finishes before the opposing score-triggered mill (fixture)"
    );
    let mut b = setup(Corp);
    let serum = agenda(&mut b, "longevity_serum", "new");
    b.game.corp.hand.clear();
    hand(&mut b, "spin_doctor");
    b.game.corp.discard.clear();
    install(&mut b, "gang_sign", "");
    let top = b.game.corp.deck[0].uid;
    score_card(&mut b, serum);
    // The synthetic mill is injected at the Runner's first score reaction.
    // Use Gang Sign's access to stop at that exact ordering boundary.
    for _ in 0..8 {
        if b.game.side == Runner {
            break;
        }
        let offers = b.offers();
        let skip = pass(&offers).unwrap_or_else(|| panic!("{offers:?}"));
        b.choose_index(skip, None);
    }
    assert_eq!(b.game.side, Runner);
    assert!(b.game.corp.discard.is_empty());
    b.game.trash_by(Runner, top).unwrap();
    resolve(&mut b, |b, _| {
        assert_eq!(b.game.side, Runner);
        None
    });
    assert_eq!(ids(&b.game.corp.discard), [top]);
}

#[test]
fn expending_keeps_a_single_activation_through_the_install_and_rez() {
    let mut b = setup(Corp);
    install(&mut b, "palisade", "rd");
    finish(&mut b);
    b.game.corp.hand.clear();
    let source = hand(&mut b, "eminent_domain");
    let ice = hand(&mut b, "logjam");
    b.kind("expend");
    let invocation = b
        .game
        .activity()
        .events
        .iter()
        .find(|e| e.origin.cause.source().is_some_and(|s| s.uid == source))
        .unwrap()
        .origin;
    let mut installed = false;
    let mut rezzed = false;
    for _ in 0..10 {
        if b.game.phase == Phase::Action {
            break;
        }
        let menu = b.game.actions();
        let next = menu
            .iter()
            .find(|a| matches!(a,Action::Install{uid,server:Some(s),..} if *uid==ice&&s=="rd"))
            .or_else(|| menu.iter().find(|a| **a == Action::Select(ice)))
            .or_else(|| {
                menu.iter()
                    .find(|a| matches!(a, Action::Continue | Action::Answer(false)))
            })
            .unwrap_or_else(|| panic!("{menu:?}"))
            .clone();
        exact(&mut b, next);
        for entry in &b.game.activity().events {
            match entry.fact {
                crate::Occurrence::Installed { card, .. } if card.uid == ice => installed = true,
                crate::Occurrence::Rezzed { card, .. } if card.uid == ice => rezzed = true,
                _ => continue,
            }
            assert_eq!(entry.origin, invocation, "{:?}", entry.fact);
        }
    }
    assert!(installed && rezzed);
}
