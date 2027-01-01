//! Runner resource outcomes from the eight-card piles in tests/rulings/rigCases.ts.
use super::*;
use crate::pay;

pub(super) fn fixture() -> Board {
    let mut b = table();
    super::super::identity::identity(&mut b, "the_catalyst_convention_breaker");
    b.game.turn = 1;
    b.game.serial = 2;
    b.game.corp.deck.clear();
    b.game.runner.deck.clear();
    for _ in 0..8 {
        top(&mut b, "hedge_fund");
        top(&mut b, "sure_gamble");
    }
    b
}

fn enabled(b: &Board, uid: Uid) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a,Action::Ability{uid:source,..} if *source==uid))
}

// outcomesRunnerResources:5
#[test]
fn companion_credits_accrue_on_start_and_steal_but_remain_purpose_specific() {
    let mut b = fixture();
    let spirits = [
        "fencer_fueno",
        "mystic_maemi",
        "paladin_poemu",
        "trickster_taka",
    ]
    .map(|name| rig(&mut b, name));
    start(&mut b);
    finish(&mut b);
    for uid in spirits {
        assert_eq!(piece(&b, uid).credits, 1);
    }
    let agenda = hand(&mut b, "offworld_office");
    b.run("hq");
    finish(&mut b);
    assert!(has(&b.game.runner.scored, agenda));
    for uid in spirits {
        assert_eq!(piece(&b, uid).credits, 2);
    }
    b.game.runner.credits = 0;
    let program = hand(&mut b, "cleaver");
    let connection = hand(&mut b, "the_artist");
    let event = hand(&mut b, "sure_gamble");
    assert_eq!(pay::event(&b.game, piece(&b, event).id), 2);
    assert_eq!(pay::install(&b.game, piece(&b, program).id), 2);
    assert_eq!(pay::install(&b.game, piece(&b, connection).id), 0);
    assert_eq!(pay::ability(&b.game, program), 0);
}

// outcomesRunnerResources:20
#[test]
fn fencer_charges_the_pool_and_paladin_requires_an_installed_sacrifice() {
    let mut b = fixture();
    let fencer = rig(&mut b, "fencer_fueno");
    let paladin = rig(&mut b, "paladin_poemu");
    let target = rig(&mut b, "cleaver");
    edit(&mut b, fencer).credits = 3;
    edit(&mut b, paladin).credits = 3;
    runner::turn_end(&mut b.game).unwrap();
    settle(&mut b);
    if b.game
        .actions()
        .contains(&Action::Runner(Pick::Order(fencer)))
    {
        exact(&mut b, Action::Runner(Pick::Order(fencer)));
    }
    yes(&mut b);
    take(&mut b, target);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 29);
    assert_eq!(piece(&b, fencer).credits, 3);
    assert!(has(&b.game.runner.discard, target));
    assert!(installed(&b, paladin));
}

// outcomesRunnerResources:31
#[test]
fn each_mark_source_selects_exactly_one_central_only_on_the_runner_turn() {
    for name in ["backstitching", "info_bounty"] {
        let mut b = fixture();
        rig(&mut b, name);
        install(&mut b, "palisade", "new");
        b.game.begin_turn(Corp).unwrap();
        settle(&mut b);
        finish(&mut b);
        assert!(b.game.runner_state.this_turn.mark.is_none(), "{name}");
        b.game.begin_turn(Runner).unwrap();
        settle(&mut b);
        finish(&mut b);
        assert!(
            matches!(
                b.game.runner_state.this_turn.mark.as_deref(),
                Some("hq" | "rd" | "archives")
            ),
            "{name}"
        );
    }
}

// outcomesRunnerResources:47
#[test]
fn backstitching_bypasses_the_shared_mark_for_the_info_bounty() {
    let mut b = fixture();
    let p = rig(&mut b, "backstitching");
    rig(&mut b, "info_bounty");
    start(&mut b);
    finish(&mut b);
    let site = b.game.runner_state.this_turn.mark.clone().unwrap();
    assert!(matches!(site.as_str(), "hq" | "rd" | "archives"));
    live(&mut b, "palisade", &site);
    finish(&mut b);
    b.run(&site);
    through(&mut b, |b| b.game.actions().contains(&Action::Answer(true)));
    yes(&mut b);
    finish(&mut b);
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.this_turn.successful.servers(), [site]);
    assert_eq!(b.game.runner.credits, 32);
}

// outcomesRunnerResources:59
#[test]
fn a_steal_and_a_trash_share_one_cacophony_trigger_in_either_order() {
    for steal_first in [true, false] {
        let mut b = fixture();
        let p = rig(&mut b, "cacophony");
        for steal in [steal_first, !steal_first] {
            let target = hand(
                &mut b,
                if steal {
                    "offworld_office"
                } else {
                    "regolith_mining_license"
                },
            );
            b.run("hq");
            if !steal {
                through(&mut b, |b| {
                    b.game
                        .actions()
                        .contains(&Action::Encounter(run::Choice::Trash(3)))
                });
                exact(&mut b, Action::Encounter(run::Choice::Trash(3)));
            }
            finish(&mut b);
            assert!(has(
                if steal {
                    &b.game.runner.scored
                } else {
                    &b.game.corp.discard
                },
                target
            ));
            assert_eq!(piece(&b, p).power, 1);
        }
        assert_eq!(b.game.runner.points, 2);
        assert_eq!(b.game.corp.discard.len(), 1);
    }
}

// outcomesRunnerResources:72
#[test]
fn daeg_charges_only_an_already_powered_runner_card_after_the_corp_scores() {
    let mut b = fixture();
    rig(&mut b, "daeg_first_net_cat");
    let empty = rig(&mut b, "solidarity_badge");
    let charged = rig(&mut b, "endurance");
    b.game.begin_turn(Corp).unwrap();
    settle(&mut b);
    finish(&mut b);
    let agenda = install(&mut b, "offworld_office", "new");
    edit(&mut b, agenda).advancement = 4;
    through(&mut b, |b| {
        b.game.actions().contains(&Action::Score(agenda))
    });
    exact(&mut b, Action::Score(agenda));
    order_listeners(&mut b);
    assert!(offered(&b, empty).is_none());
    if offered(&b, charged).is_none() {
        yes(&mut b);
    }
    assert!(offered(&b, empty).is_none());
    if offered(&b, charged).is_some() {
        take(&mut b, charged);
    }
    finish(&mut b);
    assert_eq!(piece(&b, empty).power, 0);
    assert_eq!(piece(&b, charged).power, 4);
}

// outcomesRunnerResources:86
#[test]
fn debbie_gains_a_run_event_credit_but_funds_trash_only_on_her_own_run() {
    let mut b = fixture();
    b.game.corp.points = 4;
    let debbie = rig(&mut b, "debbie_downtown_moreira");
    assert_eq!(piece(&b, debbie).credits, 2);
    let asset = hand(&mut b, "regolith_mining_license");
    let event = hand(&mut b, "take_a_dive");
    b.game.runner.credits = piece(&b, event).id.card().cost.unwrap();
    play(&mut b, event);
    route(&mut b, "hq");
    through(&mut b, |b| {
        b.game
            .actions()
            .contains(&Action::Encounter(run::Choice::Leave))
    });
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Encounter(run::Choice::Trash(_))))
    );
    finish(&mut b);
    assert!(has(&b.game.corp.hand, asset));
    assert_eq!(piece(&b, debbie).credits, 3);
    ability(&mut b, debbie);
    route(&mut b, "hq");
    let trash = Action::Encounter(run::Choice::Trash(3));
    through(&mut b, |b| b.game.actions().contains(&trash));
    exact(&mut b, trash);
    finish(&mut b);
    assert!(has(&b.game.corp.discard, asset));
    assert_eq!(piece(&b, debbie).credits, 0);
    assert_eq!(b.game.runner.credits, 0);
}

// outcomesRunnerResources:116
#[test]
fn daily_casts_exhausts_but_smartware_survives_an_empty_balance_and_reloads() {
    let mut b = fixture();
    let casts = rig(&mut b, "daily_casts");
    let distributor = rig(&mut b, "smartware_distributor");
    ability(&mut b, distributor);
    for expected in [33, 36, 39, 41] {
        b.game.serial += 1;
        start(&mut b);
        finish(&mut b);
        assert_eq!(b.game.runner.credits, expected);
    }
    assert!(has(&b.game.runner.discard, casts));
    assert!(installed(&b, distributor));
    assert_eq!(piece(&b, distributor).credits, 0);
    ability(&mut b, distributor);
    assert_eq!(piece(&b, distributor).credits, 3);
}

// outcomesRunnerResources:130
#[test]
fn open_market_spends_its_last_credits_on_a_job_but_cannot_fund_a_breaker() {
    let mut b = fixture();
    let market = rig(&mut b, "open_market");
    b.game.runner.credits = 0;
    start(&mut b);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 1);
    let program = hand(&mut b, "cleaver");
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a,Action::Install{uid,..} if *uid==program))
    );
    let job = hand(&mut b, "red_team");
    b.game.manual_funding[Runner as usize] = true;
    play(&mut b, job);
    let payment = b
        .game
        .funding
        .as_ref()
        .expect("choose whether to empty the market");
    assert_eq!(payment.cost, 5);
    assert_eq!(
        payment.sources[payment.assigned.len()].source,
        pay::Source::Card(market)
    );
    exact(&mut b, Action::Funding(5));
    finish(&mut b);
    assert!(installed(&b, job));
    assert_eq!(b.game.runner.credits, 1);
    assert!(has(&b.game.runner.discard, market));
}

// outcomesRunnerResources:143
#[test]
fn five_failed_runs_cash_out_side_hustle_and_draw_a_card() {
    let mut b = fixture();
    let source = rig(&mut b, "side_hustle");
    live(&mut b, "palisade", "hq");
    finish(&mut b);
    for count in 1..=5 {
        run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
        settle(&mut b);
        finish(&mut b);
        assert_eq!(b.game.this_turn.ran.len(), count);
        assert!(b.game.this_turn.successful.is_empty());
        if count == 4 {
            assert_eq!(piece(&b, source).credits, 5);
            assert_eq!(b.game.runner.credits, 30);
        }
    }
    assert!(has(&b.game.runner.discard, source));
    assert_eq!(b.game.runner.credits, 36);
    assert_eq!(b.game.runner.hand.len(), 1);
}

// outcomesRunnerResources:155
#[test]
fn telework_limits_payout_to_one_click_per_turn_and_self_trashes_after_three() {
    let mut b = fixture();
    let p = rig(&mut b, "telework_contract");
    for turn in 1..=3 {
        b.game.serial += 1;
        ability(&mut b, p);
        finish(&mut b);
        if turn < 3 {
            assert!(!enabled(&b, p));
        }
        assert_eq!(b.game.runner.credits, 30 + turn * 3);
    }
    assert!(has(&b.game.runner.discard, p));
    assert_eq!(b.game.runner.clicks, 1);
}

// outcomesRunnerResources:178
#[test]
fn the_artist_can_use_both_distinct_once_per_turn_abilities() {
    let mut b = fixture();
    let p = rig(&mut b, "the_artist");
    let program = hand(&mut b, "cleaver");
    b.game.runner.credits = 0;
    ability(&mut b, p);
    assert_eq!(b.game.runner.credits, 2);
    ability(&mut b, p);
    if !installed(&b, program) {
        take(&mut b, program);
    }
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 0);
    assert!(installed(&b, program));
    hand(&mut b, "cleaver");
    b.game.runner.credits = 10;
    assert!(!enabled(&b, p));
}

// outcomesRunnerResources:208
#[test]
fn arruaceiras_can_weaken_then_trash_the_barrier_in_one_encounter() {
    let mut b = fixture();
    let crew = rig(&mut b, "arruaceiras_crew");
    let wall = live(&mut b, "palisade", "hq");
    finish(&mut b);
    b.run("hq");
    through(&mut b, |b| enabled(b, crew));
    ability(&mut b, crew);
    assert!(strength(&b, wall) <= 0);
    ability(&mut b, crew);
    finish(&mut b);
    assert_eq!((b.game.runner.tags, b.game.runner.credits), (1, 28));
    assert!(has(&b.game.runner.discard, crew));
    assert!(has(&b.game.corp.discard, wall));
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}
