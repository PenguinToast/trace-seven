use super::{corp_agendas::setup, *};

pub(super) fn turn_start(b: &mut Board) {
    b.game.corp_start_triggers().unwrap();
    settle(b);
}

fn rez(b: &mut Board, source: Uid) {
    b.game.rez(source, 0).unwrap();
    settle(b);
}

fn choose_rez(b: &mut Board, target: Uid) {
    let handle = b.game.uid(target);
    roots::during(b, |row| row["card"] == handle && row["kind"] == "rez");
}

pub(super) fn accept(b: &Board) -> Option<usize> {
    b.game
        .actions()
        .iter()
        .position(|x| *x == Action::Answer(true))
}

#[test]
fn only_rezzed_copies_pay_their_draw_or_pool_bonus_when_trashed() {
    ruling!(
        [384, 385],
        "Calvin and Nanoetching pay only from an active installed copy"
    );
    for print in ["calvin_b4l3y", "nanoetching_matrix"] {
        for zone in ["hq", "down", "up"] {
            let mut b = setup(Corp);
            let target = match zone {
                "hq" => hand(&mut b, print),
                "down" => install(&mut b, print, "new"),
                _ => live(&mut b, print, "new"),
            };
            let (size, credits) = (b.game.corp.deck.len(), b.game.corp.credits);
            b.game.trash_by(Runner, target).unwrap();
            settle(&mut b);
            resolve(&mut b, |b, _| accept(b));
            assert_eq!(
                size - b.game.corp.deck.len(),
                if zone == "up" && print == "calvin_b4l3y" {
                    2
                } else {
                    0
                },
                "{print} {zone}"
            );
            assert_eq!(
                b.game.corp.credits - credits,
                if zone == "up" && print == "nanoetching_matrix" {
                    2
                } else {
                    0
                },
                "{print} {zone}"
            );
        }
    }
}

#[test]
fn vaporframe_can_replace_itself_by_click_but_cannot_target_its_origin_after_trash() {
    ruling!(
        [426],
        "Vaporframe can overwrite itself by click but its trash trigger cannot replace itself"
    );
    for click in [true, false] {
        let mut b = setup(Corp);
        b.game.corp.hand.clear();
        let vapor = live(&mut b, "vaporframe_fabricator", "new");
        let spot = site(&b, vapor);
        install(&mut b, "palisade", &spot);
        let next = hand(&mut b, "nico_campaign");
        if click {
            finish(&mut b);
            roots::activate(&mut b, vapor);
        } else {
            b.game.trash_by(Runner, vapor).unwrap();
            settle(&mut b);
        }
        resolve(&mut b, |b, a| {
            card(b, a, next)
                .or_else(|| a.iter().position(|r| r["server"] == spot))
                .or_else(|| a.iter().position(|r| r["server"] == "new"))
                .or_else(|| accept(b))
        });
        assert!(installed(&b, next));
        assert_eq!(site(&b, next) == spot, click);
    }
}

#[test]
fn the_active_player_prevents_first_and_a_fully_prevented_hit_closes_prevention() {
    ruling!(
        [432],
        "active player prevents first and an irrelevant net prevention does not trigger (fixture)"
    );
    for active in [Corp, Runner] {
        let mut b = setup(active);
        let condenser = live(&mut b, "prana_condenser", "new");
        let shield = install(&mut b, "airbladex_jsrf_ed", "");
        start_run(&mut b, "rd");
        let before = ids(&b.game.runner.hand);
        b.game.damage(1, DamageType::Net).unwrap();
        settle(&mut b);
        assert_eq!(b.game.side, active);
        explicit(
            &mut b,
            if active == Runner {
                Action::Prevent(1)
            } else {
                Action::Answer(true)
            },
        );
        assert!(b.game.prevention.is_none());
        assert_eq!(ids(&b.game.runner.hand), before);
        assert_eq!(
            piece(&b, shield).power,
            if active == Runner { 2 } else { 3 }
        );
        assert_eq!(piece(&b, condenser).power, i16::from(active == Corp));
    }
}

#[test]
fn wall_to_wall_resolves_the_remaining_distinct_modes_after_returning_to_hq() {
    ruling!(
        [446],
        "Wall to Wall chooses distinct modes sequentially and keeps resolving in HQ"
    );
    let mut b = setup(Corp);
    let wall = live(&mut b, "wall_to_wall", "new");
    let (hand, credits) = (b.game.corp.hand.len(), b.game.corp.credits);
    turn_start(&mut b);
    for (step, target) in ["return", "gain", "draw"].into_iter().enumerate() {
        let rows = b.offers();
        let mode = |target: &str| rows.iter().position(|v| v["mode"] == target);
        if step >= 1 {
            assert!(has(&b.game.corp.hand, wall));
            assert_eq!(mode("return"), None);
        }
        if step == 2 {
            assert_eq!(mode("gain"), None);
            assert_eq!(b.game.corp.credits, credits + 1);
        }
        let index = mode(target).unwrap_or_else(|| panic!("{rows:?}"));
        b.choose_index(index, None);
    }
    assert_eq!(b.game.corp.hand.len(), hand + 2);
}

#[test]
fn trieste_keeps_the_chosen_ice_through_subtype_loss_until_the_asset_derezzes() {
    ruling!(
        [672, 673, 674, 675],
        "Trieste binds one ice through derez and subtype loss, blocking identity breaks (fixture)"
    );
    let mut b = setup(Runner);
    let first = live(&mut b, "ansel_1_0", "rd");
    let other = live(&mut b, "ansel_1_0", "hq");
    let trieste = live(&mut b, "trieste_model_bioroids", "new");
    select(&mut b, first);
    b.game.derez(first).unwrap();
    rez(&mut b, first);
    // Swap the test print to remove the bioroid subtype from this same copy.
    edit(&mut b, first).id = id("palisade").unwrap();
    start_run(&mut b, "rd");
    run::encounter_ice(&mut b.game, first).unwrap();
    settle(&mut b);
    let breaker = b.game.runner.identity.uid;
    assert_eq!(b.game.break_limits(breaker).total, 0);
    assert!(b.game.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
    b.game.derez(trieste).unwrap();
    let marked = trace7_cards::Modifier::PreventBreakMarked;
    assert!(!b.game.marked_by(first, marked));
    rez(&mut b, trieste);
    if b.game.prompt.is_some() {
        select(&mut b, other);
    }
    assert!(!b.game.marked_by(first, marked));
    assert!(b.game.marked_by(other, marked));
}

#[test]
fn each_bladderwort_checks_the_pool_after_its_own_gain() {
    ruling!(
        [686, 687],
        "each Bladderwort checks the pool after its own gain"
    );
    let mut b = setup(Corp);
    for _ in 0..2 {
        live(&mut b, "bladderwort", "new");
    }
    b.game.corp.credits = 3;
    turn_start(&mut b);
    resolve(&mut b, |_, _| Some(0));
    assert_eq!(b.game.corp.credits, 5);
    assert_eq!(b.game.runner.hand.len(), 4);
}

#[test]
fn nightmare_archive_leaves_hq_before_sabotage_and_its_core_hit_is_preventable() {
    ruling!(
        [785, 786],
        "Nightmare Archive leaves HQ before sabotage and its damage can be prevented (fixture)"
    );
    for shield in [false, true] {
        let mut b = setup(Runner);
        identity(&mut b, "esa_afontov_eco_insurrectionist");
        if shield {
            install(&mut b, "caldera", "");
        }
        b.game.corp.hand.clear();
        let nightmare = hand(&mut b, "nightmare_archive");
        start_run(&mut b, "hq");
        roots::through(&mut b, |b| {
            b.game.prompt.is_some_and(|p| p.source == nightmare)
        });
        // While Nightmare Archive is the access, leave other cards in HQ
        // so the Corp has a real sabotage decision.
        for _ in 0..4 {
            hand(&mut b, "hedge_fund");
        }
        let mut sabotage = false;
        resolve(&mut b, |b, a| {
            if b.game.side == Corp && b.game.runner.core == 1 {
                assert!(has(&b.game.corp.removed, nightmare));
                assert!(card(b, a, nightmare).is_none());
                sabotage = true;
            }
            a.iter()
                .position(|v| v["mode"] == "damage")
                .or_else(|| {
                    b.game
                        .actions()
                        .iter()
                        .position(|x| *x == Action::Prevent(1))
                })
                .or_else(|| accept(b))
        });
        assert_eq!(sabotage, !shield);
        assert_eq!(b.game.runner.core, u8::from(!shield));
    }
}

#[test]
fn keeling_stacks_with_core_damage_and_keeps_power_through_derez() {
    ruling!(
        [796, 797],
        "Dr. Keeling stacks with core damage and retains counters across derez"
    );
    let mut b = setup(Corp);
    let dr = live(&mut b, "dr_vientiane_keeling", "new");
    b.game.runner.core = 1;
    assert_eq!(b.game.hand_limit(Runner), 3);
    b.game.derez(dr).unwrap();
    assert_eq!(b.game.hand_limit(Runner), 4);
    rez(&mut b, dr);
    assert_eq!(piece(&b, dr).power, 2);
    assert_eq!(b.game.hand_limit(Runner), 2);
}

#[test]
fn vera_can_resolve_before_or_after_azef_damage() {
    ruling!([807], "Vera and Azef allow either scoring order");
    for first in [true, false] {
        let mut b = setup(Corp);
        let vera = live(&mut b, "vera_ivanovna_shuyskaya", "new");
        let target = install(&mut b, "nico_campaign", "new");
        let azef = score(&mut b, "azef_protocol");
        let mut observed = false;
        resolve(&mut b, |b, a| {
            if b.game.prompt.is_some_and(|p| p.source == vera)
                && b.game.actions().contains(&Action::Answer(false))
            {
                observed = true;
                assert_eq!(b.game.runner.hand.len(), if first { 5 } else { 3 });
                return None;
            }
            card(b, a, target).or_else(|| card(b, a, if first { vera } else { azef }))
        });
        assert!(observed);
    }
}

#[test]
fn borehole_counters_cannot_be_removed_from_the_corp_or_used_on_runs() {
    ruling!(
        [810, 811],
        "Superdeep Borehole counters are neither spendable nor part of the run fund"
    );
    let mut b = setup(Corp);
    let hole = live(&mut b, "superdeep_borehole", "new");
    b.game
        .effects(Corp, hole, &[crate::Effect::RemoveBadPublicity(1)])
        .unwrap();
    settle(&mut b);
    assert_eq!(piece(&b, hole).publicity, 6);
    act(&mut b, Runner);
    start_run(&mut b, "rd");
    assert_eq!(b.game.run.as_ref().unwrap().credits, 0);
}

#[test]
fn the_start_window_ignores_the_new_campaign_installed_by_ob() {
    ruling!(
        [718, 723],
        "Ob rezzing another turn-start card during Excavator cannot join the pending window (fixture)"
    );
    let mut b = setup(Corp);
    identity(&mut b, "ob_superheavy_logistics_extract_export_excel");
    live(&mut b, "svyatogor_excavator", "new");
    let victim = live(&mut b, "bass_ch1r180g4", "new");
    let nico = top(&mut b, "nico_campaign");
    let credits = b.game.corp.credits;
    turn_start(&mut b);
    resolve(&mut b, |b, a| {
        card(b, a, victim)
            .or_else(|| card(b, a, nico))
            .or_else(|| a.iter().position(|v| v["server"] == "new"))
            .or_else(|| accept(b))
    });
    assert!(piece(&b, nico).rezzed);
    assert_eq!(piece(&b, nico).credits, 9);
    assert_eq!(b.game.corp.credits, credits + 3);
}

#[test]
fn moving_subliminal_to_archives_during_turn_start_waits_for_the_next_turn() {
    ruling!(
        [1073],
        "moving a card to Archives after the turn begins cannot enable a same-window return (fixture)"
    );
    let mut b = roots::with_corp_card("subliminal_messaging");
    act(&mut b, Corp);
    b.game.turn = 2;
    b.game.serial = 3;
    b.game.corp.hand.clear();
    live(&mut b, "cohort_guidance_program", "new");
    let message = hand(&mut b, "subliminal_messaging");
    turn_start(&mut b);
    resolve(&mut b, |b, a| card(b, a, message).or_else(|| accept(b)));
    assert!(has(&b.game.corp.discard, message));
    b.game.serial += 2;
    turn_start(&mut b);
    resolve(&mut b, |b, a| {
        if b.game.prompt.is_some_and(|p| p.source == message) {
            accept(b)
        } else if has(&b.game.corp.discard, message) {
            card(b, a, message)
        } else {
            None
        }
    });
    assert!(has(&b.game.corp.hand, message));
}

#[test]
fn wage_workers_counts_actions_before_rez_but_only_rewards_the_third_of_each() {
    ruling!(
        [878, 879, 880, 881],
        "Wage Workers counts action completions before rez and only the third per action"
    );
    let mut b = roots::with_corp_card("wage_workers");
    let wages = install(&mut b, "wage_workers", "new");
    super::super::identity::start(&mut b, Corp);
    b.game.corp.clicks = 9;
    for _ in 0..2 {
        b.kind("credit");
    }
    choose_rez(&mut b, wages);
    assert!(piece(&b, wages).rezzed);
    assert_eq!(b.game.corp.clicks, 7);
    b.kind("credit");
    assert_eq!(b.game.corp.clicks, 7);
    for _ in 0..3 {
        b.kind("credit");
    }
    assert_eq!(b.game.corp.clicks, 4);
    for _ in 0..3 {
        b.kind("draw");
    }
    assert_eq!(b.game.corp.clicks, 2);
}

#[test]
fn different_activated_copies_and_a_multi_click_purge_are_never_three_of_one_action() {
    ruling!(
        [882, 883, 884],
        "three copies and a three-click purge never count as three identical actions"
    );
    let mut b = roots::with_corp_card("wage_workers");
    live(&mut b, "wage_workers", "new");
    let copies: [_; 3] = std::array::from_fn(|_| live(&mut b, "nanoetching_matrix", "new"));
    super::super::identity::start(&mut b, Corp);
    b.game.corp.clicks = 6;
    for uid in copies {
        roots::activate(&mut b, uid);
    }
    assert_eq!(b.game.corp.clicks, 3);
    exact(&mut b, Action::Purge);
    assert_eq!(b.game.corp.clicks, 0);
}

#[test]
fn playing_from_archives_and_playing_an_operation_are_different_click_actions() {
    ruling!(
        [1237, 1238],
        "playing Petty Cash from Archives is distinct from playing an operation"
    );
    let mut b = roots::with_corp_card("wage_workers");
    identity(&mut b, "mirrormorph_endless_iteration");
    live(&mut b, "wage_workers", "new");
    let petty = roots::archived(&mut b, "petty_cash");
    let hedge = hand(&mut b, "hedge_fund");
    super::super::identity::start(&mut b, Corp);
    play_copy(&mut b, petty);
    play_copy(&mut b, hedge);
    assert!(b.game.distinct_actions(2));
    assert_eq!(b.game.action_count(), 1);
}

#[test]
fn rez_tags_leave_corp_priority_but_encounter_tags_open_a_new_runner_window() {
    ruling!(
        [888, 891],
        "Ping leaves priority with Corp, Funhouse opens a new Runner-first window"
    );
    for ice_print in ["ping", "funhouse"] {
        let mut b = setup(Runner);
        let gun = live(&mut b, "b_1001", "new");
        let ice = install(&mut b, ice_print, "rd");
        let lunch = install(&mut b, "no_free_lunch", "");
        b.game.corp.credits = 20;
        start_run(&mut b, "rd");
        let mut acted = false;
        resolve(&mut b, |b, rows| {
            if b.game.runner.tags > 0 && !acted {
                acted = true;
                assert_eq!(b.game.side, if ice_print == "ping" { Corp } else { Runner });
                let target = if ice_print == "ping" { gun } else { lunch };
                return Some(
                    rows.iter()
                        .position(|row| {
                            row["card"] == b.game.uid(target)
                                && (target == gun || row["abilityMode"] == "remove-tag")
                        })
                        .unwrap_or_else(|| panic!("{rows:?}")),
                );
            }
            b.game.actions().iter().position(|a| {
                matches!(a,Action::Rez{uid,..} if *uid==ice)
                    || matches!(
                        a,
                        Action::Encounter(run::Choice::JackOut | run::Choice::TakeTags(1))
                    )
            })
        });
        assert!(acted);
        assert_eq!(installed(&b, lunch), ice_print == "ping");
    }
}

#[test]
fn harvester_and_prototype_resolve_without_a_credit_counter_or_resource_target() {
    ruling!(
        [895, 1057],
        "abilities resolve with no credits on Harvester or no resources for Working Prototype"
    );
    let mut b = setup(Corp);
    let harvester = live(&mut b, "cybersand_harvester", "new");
    let prototype = live(&mut b, "working_prototype", "new");
    roots::activate(&mut b, harvester);
    assert!(has(&b.game.corp.discard, harvester));
    edit(&mut b, prototype).power = 5;
    b.game.corp.clicks = 1;
    ability(&mut b, prototype, 1);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(b.game.corp.credits, 11);
}

#[test]
fn reality_plus_drawing_the_current_or_earlier_cards_preserves_remaining_accesses() {
    ruling!(
        [915, 917, 919],
        "Reality Plus draws away Behold or earlier cards during multi-access"
    );
    for n in [0, 2] {
        let mut b = setup(Runner);
        identity(&mut b, "nbn_reality_plus");
        let mut sequence = vec!["palisade"; n];
        sequence.extend(["behold", "nico_campaign", "tithe"]);
        let mut copies = sequence
            .into_iter()
            .rev()
            .map(|p| top(&mut b, p))
            .collect::<Vec<_>>();
        copies.reverse();
        start_run(&mut b, "rd");
        run::extra_access(&mut b.game, n + 1).unwrap();
        let mut seen = Vec::new();
        resolve(&mut b, |b, a| {
            if let Some(card) = b.game.run.as_ref().and_then(|r| r.access)
                && a.iter().any(|v| v["access"] == "leave")
            {
                seen.push(card);
            }
            a.iter()
                .position(|v| v["mode"] == "draw")
                .or_else(|| accept(b))
        });
        assert_eq!(b.game.runner.tags, 2);
        assert_eq!(seen, if n == 0 { &copies[2..3] } else { &copies[..4] });
    }
}

#[test]
fn front_company_restricts_declarations_without_stopping_an_existing_run_redirect() {
    ruling!(
        [949],
        "Front Company stops initial declarations only (fixture)"
    );
    let mut b = setup(Runner);
    let front = live(&mut b, "front_company", "new");
    let server = site(&b, front);
    assert!(run::fees::prohibition(&b.game, b.game.server(&server).unwrap()).is_some());
    assert!(!b.game.actions().contains(&Action::Run(server.clone())));
    start_run(&mut b, "rd");
    b.game.run.as_mut().unwrap().server = server.clone();
    resolve(&mut b, |_, _| None);
    assert!(b.game.successful.servers().contains(&server));
}

#[test]
fn hearts_and_minds_only_offers_an_advanceable_target() {
    ruling!(
        [1046],
        "Hearts and Minds targets only advanceable cards (fixture)"
    );
    let mut b = setup(Corp);
    live(&mut b, "hearts_and_minds", "new");
    let ordinary = install(&mut b, "nico_campaign", "new");
    let target = install(&mut b, "urtica_cipher", "new");
    turn_start(&mut b);
    resolve(&mut b, |b, a| {
        assert!(card(b, a, ordinary).is_none());
        card(b, a, target).or_else(|| accept(b))
    });
    assert_eq!(piece(&b, target).advancement, 1);
}

#[test]
fn charlotte_can_spend_the_counter_added_by_la_costa_in_the_same_window() {
    ruling!(
        [1072],
        "Charlotte can spend a counter added by La Costa in the same window"
    );
    let mut b = setup(Corp);
    let charlotte = live(&mut b, "charlotte_cacador", "new");
    let remote = site(&b, charlotte);
    let costa = live(&mut b, "la_costa_grid", &remote);
    turn_start(&mut b);
    resolve(&mut b, |b, a| {
        if !b.game.trigger_order().is_empty() {
            return card(b, a, costa);
        }
        accept(b).or_else(|| card(b, a, charlotte))
    });
    assert_eq!(piece(&b, charlotte).advancement, 0);
    assert_eq!(b.game.corp.credits, 9);
    assert_eq!(b.game.corp.hand.len(), 6);
}

#[test]
fn humanoid_can_install_a_newly_drawn_card_and_still_play_a_first_action_operation() {
    ruling!(
        [1164, 1165],
        "Humanoid Resources can install the Tranquility draw and play first-action Petty Cash"
    );
    let mut b = setup(Corp);
    let hr = live(&mut b, "humanoid_resources", "new");
    let grid = live(&mut b, "tranquility_home_grid", "new");
    let remote = site(&b, grid);
    let first = hand(&mut b, "nico_campaign");
    let second = top(&mut b, "otto_campaign");
    let petty = hand(&mut b, "petty_cash");
    for _ in 0..3 {
        top(&mut b, "palisade");
    }
    b.game.installed_roots.clear();
    finish(&mut b);
    roots::activate(&mut b, hr);
    resolve(&mut b, |b, a| {
        if let Some(i)=b.game.actions().iter().position(|x|
            matches!(x,Action::Install{uid,server:Some(s),..} if (*uid==first && s==&remote)||(*uid==second&&s=="new"))) {return Some(i);}
        card(b, a, first)
            .or_else(|| card(b, a, second))
            .or_else(|| card(b, a, petty))
            .or_else(|| a.iter().position(|x| x["mode"] == "draw"))
            .or_else(|| accept(b))
    });
    assert_eq!(site(&b, first), remote);
    assert!(installed(&b, second));
    assert_eq!(b.game.corp.credits, 11);
    assert!(has(&b.game.corp.discard, petty));
}

#[test]
fn phat_deals_base_damage_even_when_no_extra_power_is_spent() {
    ruling!(
        [1176, 1177],
        "Phật cannot decline the base damage even if no power is removed"
    );
    for power in [0, 1] {
        let mut b = setup(Runner);
        let phat = live(&mut b, "phat_gioan_baotixita", "new");
        edit(&mut b, phat).power = power;
        b.game.corp.hand.clear();
        hand(&mut b, "greenmail");
        start_run(&mut b, "hq");
        let mut asked = 0;
        resolve(&mut b, |b, a| {
            if b.game.prompt.is_some_and(|p| p.source == phat) {
                asked += 1;
                let values = a.iter().map(|x| x["mode"].clone()).collect::<Vec<_>>();
                assert_eq!(values, [0, 1]);
                return Some(0);
            }
            b.game
                .actions()
                .iter()
                .position(|x| *x == Action::Encounter(run::Choice::Steal))
        });
        assert_eq!(asked, power);
        assert_eq!(b.game.runner.hand.len(), 4);
    }
}

#[test]
fn plutus_exposes_the_rez_cost_and_removes_the_transaction_directly() {
    ruling!(
        [1220, 1221, 1222],
        "Plutus reveals its cost and plays a transaction directly into removal"
    );
    let mut b = setup(Corp);
    b.game.corp.credits = 20;
    let plutus = install(&mut b, "plutus", "new");
    choose_rez(&mut b, plutus);
    resolve(&mut b, |b, _| accept(b).or(Some(0)));
    assert!(piece(&b, plutus).rezzed);
    assert_eq!(b.game.corp.discard.len(), 3);
    assert!(b.game.corp.discard.iter().all(|p| p.faceup));
    let hedge = roots::archived(&mut b, "hedge_fund");
    let pool = b.game.corp.credits;
    b.game.corp.clicks = 0;
    b.game.added_archives = false;
    turn_start(&mut b);
    resolve(&mut b, |b, a| card(b, a, hedge).or_else(|| accept(b)));
    assert_eq!(b.game.corp.credits, pool + 4);
    assert_eq!(b.game.corp.clicks, 0);
    assert!(has(&b.game.corp.removed, hedge));
    assert!(!b.game.added_archives);
}

#[test]
fn synchrocyclotron_allows_a_first_double_with_a_single_click_left() {
    ruling!(
        [1332],
        "Synchrocyclotron allows the first double with one click left"
    );
    let mut b = table();
    live(&mut b, "synchrocyclotron", "new");
    let op = hand(&mut b, "corporate_hospitality");
    super::super::identity::start(&mut b, Corp);
    b.kind("credit");
    b.kind("credit");
    play_copy(&mut b, op);
    assert_eq!(b.game.corp.clicks, 0);
    assert_eq!(b.game.played_double, Some(b.game.serial));
}

#[test]
fn a_tagged_runner_accessing_esca_in_archives_loses_a_credit_and_a_card() {
    ruling!([1351], "Esca resolves from Archives");
    let mut b = setup(Runner);
    roots::archived(&mut b, "esca");
    b.game.runner.tags = 1;
    start_run(&mut b, "archives");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.credits, 4);
    assert_eq!(b.game.runner.hand.len(), 4);
}

#[test]
fn only_an_active_luana_releases_bad_publicity_when_leaving_play() {
    ruling!(
        [1359, 1360, 1365, 1366, 1368, 1369],
        "Luana releases bad publicity only when active, including uniqueness"
    );
    for mode in ["return", "derezzed", "blank", "duplicate"] {
        let mut b = setup(Corp);
        identity(&mut b, "editorial_division_ad_nihilum");
        let id = b.game.corp.identity.uid;
        let luana = live(&mut b, "luana_campos", "new");
        b.game.bad_pub = 1;
        turn_start(&mut b);
        resolve(&mut b, |b, _| accept(b));
        assert_eq!(b.game.bad_pub, 0);
        match mode {
            "return" => {
                b.game.return_to_hand(luana).unwrap();
            }
            "duplicate" => {
                live(&mut b, "luana_campos", "new");
            }
            "derezzed" => {
                b.game.derez(luana).unwrap();
                act(&mut b, Runner);
                start_run(&mut b, "rd");
                assert_eq!(b.game.run.as_ref().unwrap().credits, 0);
                resolve(&mut b, |b, _| {
                    b.game
                        .actions()
                        .iter()
                        .position(|x| *x == Action::Encounter(run::Choice::JackOut))
                });
                b.game.trash(luana).unwrap();
            }
            _ => {
                act(&mut b, Runner);
                let remote = site(&b, luana);
                start_run(&mut b, &remote);
                b.game.run.as_mut().unwrap().spec.suppress_root = true;
                b.game.trash(luana).unwrap();
            }
        }
        settle(&mut b);
        let mut offered = false;
        resolve(&mut b, |b, _| {
            offered |= b.game.prompt.is_some_and(|p| p.source == id);
            None
        });
        let active = matches!(mode, "return" | "duplicate");
        assert_eq!(b.game.bad_pub, u8::from(active), "{mode}");
        assert_eq!(offered, active, "{mode}");
    }
}

#[test]
fn rezzing_keeling_after_the_last_action_changes_the_forced_discard() {
    ruling!(
        [795],
        "rezzing Dr. Keeling after the last action still changes the forced discard"
    );
    let mut b = table();
    let dr = install(&mut b, "dr_vientiane_keeling", "new");
    b.game.corp.credits = 30;
    roots::runner(&mut b);
    for _ in 0..3 {
        b.kind("credit");
    }
    b.hold(Corp, "response");
    b.kind("credit");
    assert_eq!(b.game.runner.clicks, 0);
    choose_rez(&mut b, dr);
    finish(&mut b);
    b.kind("end-turn");
    assert_eq!(b.game.phase, Phase::Discard);
    assert_eq!(b.game.hand_limit(Runner), 4);
    assert_eq!(frame(&b, Runner)["promptMessage"]["args"]["0"], 4);
}

#[test]
fn preventing_the_first_damage_does_not_allow_net_shield_to_prevent_the_next_hit() {
    ruling!(
        [432],
        "preventing the first damage cannot move a first-damage interrupt to Prāna’s later damage (fixture)"
    );
    let mut b = setup(Corp);
    let prana = live(&mut b, "prana_condenser", "new");
    install(&mut b, "net_shield", "");
    b.game.damage(1, DamageType::Net).unwrap();
    settle(&mut b);
    explicit(&mut b, Action::Answer(true));
    assert_eq!(b.game.runner.hand.len(), 5);
    assert!(b.game.prevention.is_none());
    b.game.corp.clicks = 2;
    finish(&mut b);
    roots::activate(&mut b, prana);
    assert!(b.game.prevention.is_none());
    assert_eq!(b.game.runner.hand.len(), 4);
    assert_eq!(b.game.runner_state.damage_hits, 1);
}
