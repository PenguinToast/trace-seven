use super::*;
use crate::Event::{Scored, ScoredTurnEnded, TurnStarted};
use crate::corp_extra::orders::Choice;

fn scored_trigger(b: &mut Board, name: &str) -> Uid {
    let source = scored(b, Corp, name);
    emit(b, source, Scored);
    source
}
fn paid_card(b: &Board) -> Option<usize> {
    b.game
        .runner
        .hand
        .iter()
        .find_map(|p| next(b, Action::Select(p.uid)))
}
#[test]
fn stacked_armored_servers_charges_twice_per_row_and_twice_to_jack_out() {
    ruling!(
        [219],
        "Armored Servers stacks per subroutine and bars an unaffordable jack out"
    );
    let mut b = board(Runner);
    live(&mut b, "wall_of_thorns", "rd");
    let breaker = install(&mut b, "corroder", "");
    grip(&mut b, 5);
    for _ in 0..2 {
        let tax = scored(&mut b, Corp, "armored_servers");
        edit(&mut b, tax).agenda = 1;
    }
    act(&mut b, Runner);
    b.hold(Corp, "initiation");
    b.hold(Runner, "encounter-ice");
    b.run("rd");
    for _ in 0..2 {
        roots::during(&mut b, |a| {
            a["id"] == "armored_servers" && a["kind"] == "ability"
        });
    }
    roots::through(&mut b, |b| {
        b.game.side == Runner && b.game.window() == Some("encounter-ice")
    });
    run::select(
        &mut b.game,
        breaker,
        trace7_cards::ice::BreakLimit::Fixed(2),
    )
    .unwrap();
    for sub in 0..2 {
        exact(&mut b, Action::Encounter(run::Choice::Sub(sub)));
    }
    while let Some(i) = paid_card(&b) {
        b.choose_index(i, None)
    }
    let r = b.game.run.as_ref().unwrap();
    assert_eq!(r.subs.iter().filter(|s| s.broken).count(), 2);
    assert_eq!(b.game.runner.hand.len(), 1);
    b.hold(Runner, "movement");
    roots::through(&mut b, |b| {
        b.game.side == Runner && b.game.window() == Some("movement")
    });
    let jack = Action::Encounter(run::Choice::JackOut);
    assert!(next(&b, jack.clone()).is_none());
    assert!(b.game.run.is_some());
    grip(&mut b, 1);
    exact(&mut b, jack);
    resolve(&mut b, |b, _| paid_card(b));
    assert!(b.game.runner.hand.is_empty());
    assert!(b.game.run.is_none());
}

#[test]
fn obokata_requires_four_grip_and_the_damage_cost_cannot_be_prevented() {
    let mut b = board(Runner);
    let target = top(&mut b, "obokata_protocol");
    install(&mut b, "feedback_filter", "");
    grip(&mut b, 3);
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        assert!(take(b).is_none());
        None
    });
    assert!(has(&b.game.corp.deck, target));
    grip(&mut b, 1);
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        assert!(b.game.prevention.is_none());
        take(b)
    });
    assert!(has(&b.game.runner.scored, target));
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn rewiring_at_two_draws_one_then_reeducation_leaves_the_smaller_grip_alone() {
    let mut b = setup(Corp);
    let n = b.game.runner.hand.len();
    let top = b.game.runner.deck[0].uid;
    let bank = b.game.corp.credits;
    scored_trigger(&mut b, "brain_rewiring");
    amount(&mut b, 2);
    assert_eq!(b.game.corp.credits, bank - 2);
    assert_eq!(b.game.runner.hand.len(), n - 1);
    assert!(has(&b.game.runner.hand, top));
    let hq = b.game.corp.hand.len();
    scored_trigger(&mut b, "reeducation");
    resolve(&mut b, |_, _| Some(0));
    assert_eq!(b.game.corp.hand.len(), hq);
    assert_eq!(b.game.runner.hand.len(), n - 1);
}

#[test]
fn free_field_test_installs_allow_a_slot_preserving_seed_swap() {
    ruling!(
        [255],
        "Field Test repeats free installs. Mandatory Seed Replacement swaps occupied slots without new installs"
    );
    let mut b = board(Corp);
    let first = hand(&mut b, "ice_wall");
    let second = hand(&mut b, "enigma");
    let bank = b.game.corp.credits;
    scored_trigger(&mut b, "successful_field_test");
    resolve(&mut b, |b, a| {
        if !installed(b, first) {
            card(b, a, first).or_else(|| mode(a, "rd"))
        } else if !installed(b, second) {
            card(b, a, second).or_else(|| mode(a, "rd"))
        } else {
            None
        }
    });
    assert!(installed(&b, first) && installed(&b, second));
    assert_eq!(b.game.corp.credits, bank);
    let slots = |b: &Board| {
        b.game
            .servers
            .iter()
            .map(|s| (s.id.clone(), s.ice.len()))
            .collect::<Vec<_>>()
    };
    let before = slots(&b);
    let server = site(&b, first);
    scored_trigger(&mut b, "mandatory_seed_replacement");
    choose(&mut b, first);
    choose(&mut b, second);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.server(&server).unwrap().ice[0].uid, second);
    assert_eq!(slots(&b), before);
}

#[test]
fn illicit_sales_uses_final_bad_publicity_and_graft_moves_three_copies_to_hq() {
    let mut b = board(Corp);
    b.game.bad_pub = 2;
    let bank = b.game.corp.credits;
    scored_trigger(&mut b, "illicit_sales");
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(b.game.corp.credits, bank + 9);
    let before = b.game.corp.hand.len();
    scored_trigger(&mut b, "graft");
    resolve(&mut b, |_, _| Some(0));
    assert_eq!(b.game.corp.hand.len(), before + 3);
}

#[test]
fn a_standoff_repeats_after_both_pay_until_only_the_corp_remains() {
    let mut b = board(Corp);
    let runner = install(&mut b, "daily_casts", "");
    let corp = install(&mut b, "pad_campaign", "new");
    let bank = b.game.corp.credits;
    scored_trigger(&mut b, "standoff");
    resolve(&mut b, |b, a| {
        card(b, a, runner)
            .or_else(|| card(b, a, corp))
            .or_else(|| accept(b))
    });
    assert!(has(&b.game.runner.discard, runner));
    assert!(has(&b.game.corp.discard, corp));
    assert_eq!(b.game.corp.credits, bank + 5);
}

#[test]
fn next_wave_checks_rezzed_ice_and_meteor_mining_checks_the_second_tag() {
    let mut b = setup(Corp);
    let ice = install(&mut b, "next_bronze", "rd");
    let wave = scored_trigger(&mut b, "next_wave_2");
    assert_eq!(b.game.phase, Phase::Action);
    edit(&mut b, ice).rezzed = true;
    let n = b.game.runner.hand.len();
    emit(&mut b, wave, Scored);
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(b.game.runner.hand.len(), n - 1);
    let meteor = scored(&mut b, Corp, "meteor_mining");
    for tags in 1..=2 {
        b.game.runner.tags = tags;
        emit(&mut b, meteor, Scored);
        assert_eq!(b.game.actions().len(), tags as usize + 1);
        b.choose_index(1, None);
        resolve(&mut b, |_, _| None);
    }
}

#[test]
fn paper_trail_winning_trace_trashes_only_jobs_and_connections() {
    let mut b = board(Corp);
    let kati = install(&mut b, "kati_jones", "");
    let casts = install(&mut b, "daily_casts", "");
    scored_trigger(&mut b, "paper_trail");
    resolve(&mut b, |b, _| next(b, Action::Bid(0)));
    assert!(has(&b.game.runner.discard, kati));
    assert!(installed(&b, casts));
}

#[test]
fn bacterial_theft_splits_seven_then_reverses_only_the_remaining_five() {
    let mut b = board(Runner);
    let before = ids(&b.game.corp.deck[..7]);
    let p = top(&mut b, "bacterial_programming");
    start_run(&mut b, "rd");
    let mut taken = false;
    let mut trashed = false;
    let mut reverse = before[2..].iter().rev();
    resolve(&mut b, |b, a| {
        if b.game.side == Runner {
            return take(b);
        }
        if let Some(i) = accept(b) {
            return Some(i);
        }
        if !taken && let Some(i) = card(b, a, before[0]) {
            taken = true;
            return Some(i);
        }
        if taken && !trashed && !has(&b.game.corp.hand, before[0]) {
            return pass(a);
        }
        if !trashed && let Some(i) = card(b, a, before[1]) {
            trashed = true;
            return Some(i);
        }
        if let Some(i) = pass(a) {
            return Some(i);
        }
        reverse.next().and_then(|uid| card(b, a, *uid))
    });
    assert!(has(&b.game.runner.scored, p));
    assert!(has(&b.game.corp.hand, before[0]));
    assert!(has(&b.game.corp.discard, before[1]));
    assert_eq!(
        ids(&b.game.corp.deck[..5]),
        before[2..].iter().copied().rev().collect::<Vec<_>>()
    );
}

#[test]
fn ikawah_spends_the_last_click_and_degree_mill_returns_two_chosen_installs() {
    let mut b = board(Runner);
    b.game.runner.clicks = 1;
    b.game.runner.credits = 2;
    let prize = deck_score(&mut b, "ikawah_project");
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!((b.game.runner.clicks, b.game.runner.credits), (0, 0));
    let mut b = board(Runner);
    let degree = top(&mut b, "degree_mill");
    let casts = install(&mut b, "daily_casts", "");
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        assert!(take(b).is_none());
        None
    });
    assert!(has(&b.game.corp.deck, degree));
    let access = install(&mut b, "access_to_globalsec", "");
    let breaker = install(&mut b, "corroder", "");
    start_run(&mut b, "rd");
    resolve(&mut b, |b, a| {
        take(b)
            .or_else(|| card(b, a, casts))
            .or_else(|| card(b, a, access))
    });
    assert!(has(&b.game.runner.scored, degree));
    assert_eq!(ids(&b.game.rig), [breaker]);
    assert!(has(&b.game.runner.deck, casts) && has(&b.game.runner.deck, access));
}

#[test]
fn an_ssl_stolen_payout_goes_to_the_corp_and_the_runner_can_choose_intimidation_tags() {
    let mut b = board(Runner);
    let ssl = deck_score(&mut b, "ssl_endorsement");
    assert_eq!(piece(&b, ssl).credits, 9);
    let bank = b.game.corp.credits;
    act(&mut b, Corp);
    emit(&mut b, ssl, TurnStarted);
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(piece(&b, ssl).credits, 6);
    assert_eq!(b.game.corp.credits, bank + 3);
    scored_trigger(&mut b, "armed_intimidation");
    assert_eq!(b.game.side, Runner);
    boolean(&mut b, false);
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn enforcement_leaves_archer_unrezzed_then_release_inserts_an_innermost_ice_for_free() {
    ruling!(
        [312],
        "Remote Enforcement can leave Archer unrezzed. Timely Public Release inserts inside existing ice"
    );
    let mut b = board(Corp);
    let archer = top(&mut b, "archer");
    let pad = install(&mut b, "pad_campaign", "new");
    let remote = site(&b, pad);
    scored_trigger(&mut b, "remote_enforcement");
    resolve(&mut b, |b, a| {
        card(b, a, archer)
            .or_else(|| mode(a, &remote))
            .or_else(|| next(b, Action::Answer(false)))
    });
    assert!(site(&b, archer).starts_with("remote"));
    assert!(!piece(&b, archer).rezzed);
    let release = scored(&mut b, Corp, "timely_public_release");
    edit(&mut b, release).agenda = 1;
    let ice = discard(&mut b, "ice_wall");
    hand(&mut b, "palisade");
    let bank = b.game.corp.credits;
    ability(&mut b, release, 0);
    resolve(&mut b, |b, a| {
        card(b, a, ice).or_else(|| {
            next(
                b,
                Action::CorpChoice(Choice::IceSlot {
                    server: remote.clone(),
                    position: 0,
                }),
            )
        })
    });
    assert_eq!(b.game.corp.credits, bank);
    assert_eq!(ids(&b.game.server(&remote).unwrap().ice), [ice, archer]);
}

#[test]
fn citizen_tags_once_jumon_places_without_advancing_and_daylight_uses_final_publicity() {
    let mut b = board(Runner);
    scored(&mut b, Corp, "better_citizen_program");
    for print in ["corroder", "mimic"] {
        let target = hand(&mut b, print);
        runner::install_free(&mut b.game, target).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, _| accept(b));
        assert!(installed(&b, target));
        assert_eq!(b.game.runner.tags, 1);
    }
    act(&mut b, Corp);
    let jumon = scored(&mut b, Corp, "jumon");
    let pad = install(&mut b, "pad_campaign", "new");
    install(&mut b, "pad_campaign", "new");
    emit(&mut b, jumon, ScoredTurnEnded);
    resolve(&mut b, |b, a| card(b, a, pad));
    assert_eq!(piece(&b, pad).advancement, 2);
    b.game.bad_pub = 1;
    let broad = scored_trigger(&mut b, "broad_daylight");
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(piece(&b, broad).agenda, 2);
}

#[test]
fn field_test_can_resume_a_legal_score_and_install_destination() {
    let mut b = table();
    let source = agenda(&mut b, "successful_field_test", "new");
    let ice = hand(&mut b, "enigma");
    exact(&mut b, Action::Keep);
    exact(&mut b, Action::Keep);
    finish(&mut b);
    exact(&mut b, Action::Score(source));
    resolve(&mut b, |b, a| {
        if installed(b, ice) {
            None
        } else {
            card(b, a, ice).or_else(|| mode(a, "rd"))
        }
    });
    assert!(installed(&b, ice) && !piece(&b, ice).rezzed);
}

#[test]
fn viral_weaponization_empties_the_grip_and_draws_three_while_still_the_corp_turn() {
    ruling!(
        [314],
        "Viral Weaponization trashes I’ve Had Worse while it is still the Corp turn"
    );
    let mut b = board(Corp);
    live(&mut b, "genetics_pavilion", "new");
    let worse = hand(&mut b, "ive_had_worse");
    let viral = score(&mut b, "viral_weaponization");
    hand(&mut b, "sure_gamble");
    assert_eq!(b.game.runner.hand.len(), 2);
    emit(&mut b, viral, ScoredTurnEnded);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.runner.discard, worse));
    assert_eq!(b.game.active, Corp);
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn bifrost_repeats_hyperloop_without_scoring_a_second_copy() {
    ruling!(
        [341],
        "Bifrost Array repeats Hyperloop Extension without scoring it again"
    );
    let mut b = board(Corp);
    let repeated = scored(&mut b, Corp, "hyperloop_extension");
    let bank = b.game.corp.credits;
    score(&mut b, "bifrost_array");
    resolve(&mut b, |b, a| card(b, a, repeated).or_else(|| accept(b)));
    assert_eq!(b.game.corp.credits, bank + 3);
    assert_eq!(b.game.corp.scored.len(), 2);
}
