use super::*;
use crate::Event::{RunnerTurnEnded, TurnEnded, TurnStarted};

#[test]
fn echo_replaces_lethal_core_damage_only_after_the_first_runner_turn_and_while_active() {
    let mut b = setup(Runner);
    let echo = identity(&mut b, "reboot_echo_memvaults_reality_reimagined");
    assert!(!b.game.corp_has_type(piece(&b, echo), "digital"));
    emit(&mut b, echo, RunnerTurnEnded);
    assert_eq!(b.game.runner.core, 2);
    assert!(b.game.corp_has_type(piece(&b, echo), "digital"));
    let n = b.game.runner.hand.len();
    let mut blank = b.reopen();
    blank
        .game
        .runner_state
        .muted
        .push((echo, blank.game.serial));
    blank.game.damage(n + 2, DamageType::Core).unwrap();
    settle(&mut blank);
    assert_eq!(blank.game.winner, Some(Corp));
    b.game.damage(n + 2, DamageType::Core).unwrap();
    settle(&mut b);
    assert_eq!(b.game.winner, None);
    assert!(b.game.runner.hand.is_empty());
    assert_eq!(usize::from(b.game.runner.core), n + 2);
    emit(&mut b, echo, RunnerTurnEnded);
    assert_eq!(usize::from(b.game.runner.core), n + 2);
}

#[test]
fn gandiva_gates_only_two_pointers_and_excludes_initiatives_from_the_discount() {
    let mut b = board(Corp);
    identity(&mut b, "reboot_gandiva_therapeutics_tailored_security");
    let a = add(&mut b, "project_vitruvius", 0);
    let i = add(&mut b, "nisei_mk_ii", 0);
    let h = add(&mut b, "hostile_takeover", 0);
    for (uid, discount, legal) in [(a, 1, false), (i, 0, false), (h, 0, true)] {
        let p = piece(&b, uid);
        assert_eq!(
            b.game.requirement(p),
            p.id.card().advancement.unwrap() - discount
        );
        assert_eq!(b.game.may_score_installed(p), legal);
    }
    b.game.serial += 1;
    assert!(b.game.may_score_installed(piece(&b, a)));
}

#[test]
fn a_second_scored_copy_does_not_earn_another_sizzler_reward() {
    let mut b = board(Corp);
    identity(&mut b, "reboot_sizzler_igniting_the_discourse");
    b.game.bad_pub = 2;
    let bank = b.game.corp.credits;
    for _ in 0..2 {
        let scored = claim(&mut b, "project_vitruvius", 0);
        resolve(&mut b, |b, a| card(b, a, scored));
    }
    assert_eq!((b.game.corp.credits, b.game.bad_pub), (bank + 1, 1));
}

#[test]
fn unrezzed_thistle_punishes_trash_then_can_decline_and_accept_later_reinstallation() {
    let mut b = setup(Corp);
    let t = install(&mut b, "reboot_thistle", "new");
    let grip = b.game.runner.hand.len();
    b.game.trash_by(Runner, t).unwrap();
    settle(&mut b);
    assert_eq!(b.game.runner.hand.len(), grip - 1);
    let first = claim(&mut b, "project_vitruvius", 0);
    resolve(&mut b, |b, a| card(b, a, first));
    assert!(has(&b.game.corp.discard, t));
    let second = claim(&mut b, "project_vitruvius", 0);
    resolve(&mut b, |b, a| {
        card(b, a, second)
            .or_else(|| mode(a, "new"))
            .or_else(|| accept(b))
    });
    assert!(installed(&b, t));
    b.game.rez(t, 0).unwrap();
    settle(&mut b);
    let bank = b.game.corp.credits;
    emit(&mut b, t, TurnStarted);
    assert_eq!(b.game.corp.credits, bank + 1);
}

#[test]
fn kampala_collects_only_here_and_only_a_tagged_runner_permits_recovery() {
    let mut b = board(Runner);
    let p = live(&mut b, "reboot_kampala_city_grid", "archives");
    b.game.runner.credits = 4;
    for (site, fee) in [("archives", 4), ("rd", 0)] {
        let terms = b.game.action_terms(&Action::Run(site.into()));
        assert_eq!(terms.credits.unwrap_or_default(), fee);
    }
    act(&mut b, Runner);
    b.run("archives");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.credits, 0);
    assert!(has(&b.game.corp.discard, p));
    for (tags, yes) in [(0, false), (1, false), (1, true)] {
        b.game.runner.tags = tags;
        b.game.begin_turn(Corp).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, _| {
            if next(b, Action::Answer(true)).is_some() {
                assert_eq!(tags, 1);
            }
            next(b, Action::Answer(yes))
        });
        assert_eq!(has(&b.game.corp.hand, p), yes);
        assert_eq!(has(&b.game.corp.discard, p), !yes);
    }
}

#[test]
fn only_uninterrupted_hq_tenure_pays_after_flood_the_zone_is_revealed() {
    let mut b = board(Corp);
    let p = hand(&mut b, "reboot_flood_the_zone");
    let bank = b.game.corp.credits;
    for (reveal, remove) in [(false, false), (true, true), (true, false)] {
        emit(&mut b, p, TurnEnded);
        boolean(&mut b, reveal);
        assert_eq!(b.game.awaiting_cycle.contains(&piece(&b, p).handle), reveal);
        if !reveal {
            assert!(b.game.revealed.is_empty());
            assert!(has(&b.game.corp.hand, p));
        }
        if remove {
            b.game.trash_by(Corp, p).unwrap();
            let moved = b.game.take(p).unwrap();
            b.game.give_to_hand(moved, crate::Location::Discard);
            settle(&mut b);
        }
        let n = b.game.corp.hand.len();
        emit(&mut b, p, TurnStarted);
        assert_eq!(b.game.corp.hand.len(), n);
        assert_eq!(
            b.game.corp.credits,
            bank + if reveal && !remove { 2 } else { 0 }
        );
        if !reveal || remove {
            assert!(has(&b.game.corp.hand, p));
        }
    }
}

#[test]
fn kaede_recovers_to_hq_where_the_same_copy_no_longer_deals_access_damage() {
    let mut b = board(Runner);
    grip(&mut b, 5);
    let p = live(&mut b, "reboot_kaede_ueno", "new");
    let site = site(&b, p);
    start_run(&mut b, &site);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), 4);
    let bank = b.game.corp.credits;
    act(&mut b, Corp);
    emit(&mut b, p, TurnStarted);
    assert_eq!(b.game.corp.credits, bank + 2);
    assert!(has(&b.game.corp.hand, p));
    act(&mut b, Runner);
    start_run(&mut b, "hq");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), 4);
    let moved = b.game.take(p).unwrap();
    b.game.corp.deck.insert(0, moved);
    start_run(&mut b, "rd");
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.hand.len(), 3);
}

#[test]
fn engagement_metrics_delays_the_tag_until_after_the_last_installment_and_trash() {
    let mut b = board(Corp);
    let campaign = live(&mut b, "reboot_engagement_metrics", "new");
    let bank = b.game.corp.credits;
    for i in 1..=4 {
        emit(&mut b, campaign, TurnStarted);
        assert_eq!(b.game.corp.credits, bank + i * 2);
    }
    assert!(has(&b.game.corp.discard, campaign));
    assert_eq!(b.game.runner.tags, 0);
    b.game.corp.clicks = 0;
    pass_turn(&mut b);
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn recycling_and_nootropics_deny_deferred_income_and_cdo_alternates_draw_and_take() {
    let mut b = setup(Corp);
    let campaign = live(&mut b, "reboot_cerevue_campaign", "new");
    let recycle = live(&mut b, "reboot_recycling_plant", "new");
    let q = hand(&mut b, "hedge_fund");
    let bank = b.game.corp.credits;
    emit(&mut b, recycle, TurnStarted);
    resolve(&mut b, |_, _| None);
    assert!(has(&b.game.corp.hand, q));
    assert_eq!(b.game.corp.credits, bank);
    emit(&mut b, recycle, TurnStarted);
    resolve(&mut b, |b, a| card(b, a, q));
    emit(&mut b, campaign, TurnEnded);
    assert!(has(&b.game.corp.discard, q));
    assert_eq!(b.game.corp.credits, bank + 1);
    b.game.trash(recycle).unwrap();
    let ad = live(&mut b, "reboot_nootropics_campaign", "new");
    while b.game.corp.hand.len() < b.game.runner.hand.len() + 3 {
        hand(&mut b, "hedge_fund");
    }
    let n = b.game.corp.hand.len();
    emit(&mut b, ad, TurnStarted);
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(b.game.corp.hand.len(), n + 1);
    emit(&mut b, campaign, TurnEnded);
    b.game.trash(ad).unwrap();
    let cdo = live(&mut b, "reboot_cdo_portfolio", "new");
    emit(&mut b, cdo, TurnStarted);
    resolve(&mut b, |b, _| accept(b));
    emit(&mut b, cdo, TurnStarted);
    assert_eq!(b.game.corp.hand.len(), n + 2);
    assert_eq!(b.game.corp.credits, bank + 3);
    assert_eq!(piece(&b, cdo).credits, 0);
}

#[test]
fn vulcan_reverts_on_exit_and_only_a_complete_break_creates_a_code_gate() {
    for full in [false, true] {
        let mut b = setup(Runner);
        let ice = live(&mut b, "reboot_vulcan_1_0", "rd");
        act(&mut b, Runner);
        b.hold(Runner, "encounter-ice");
        b.run("rd");
        roots::through(&mut b, |b| b.game.window() == Some("encounter-ice"));
        b.hold(Runner, "movement");
        let rows = &mut b.game.run.as_mut().unwrap().subs;
        rows[0].broken = true;
        rows[1].broken = full;
        roots::through(&mut b, |b| b.game.window() == Some("movement"));
        if full {
            assert_eq!(piece(&b, ice).id.name(), "reboot_mind_maze");
            assert!(b.game.ice_has_type(piece(&b, ice), "code gate"));
            assert_eq!(
                run::strength(&b.game, ice),
                Some(9 - b.game.runner.hand.len() as i16)
            );
            b.game.return_to_hand(ice).unwrap();
        }
        assert_eq!(piece(&b, ice).id.name(), "reboot_vulcan_1_0");
    }
}

#[test]
fn a_three_turn_caterpillar_preserves_the_monarch_until_it_leaves_play() {
    let mut b = board(Corp);
    let ice = live(&mut b, "reboot_caterpillar", "rd");
    for _ in 0..3 {
        emit(&mut b, ice, TurnStarted);
    }
    assert_eq!(piece(&b, ice).id.name(), "reboot_monarch");
    assert_eq!(run::live_subroutines(&b.game, piece(&b, ice)).count(), 3);
    let mut b = b.reopen();
    assert_eq!(piece(&b, ice).id.name(), "reboot_monarch");
    b.game.trash(ice).unwrap();
    assert_eq!(piece(&b, ice).id.name(), "reboot_caterpillar");
}

#[test]
fn talent_scout_flips_on_a_tagged_start_and_foxtrot_on_a_run_event() {
    let mut b = board(Corp);
    let scout = live(&mut b, "reboot_talent_scout", "rd");
    let fox = live(&mut b, "reboot_foxtrot", "rd");
    for tags in [0, 1] {
        b.game.runner.tags = tags;
        b.game.begin_turn(Corp).unwrap();
        settle(&mut b);
        resolve(&mut b, |_, _| None);
        assert_eq!(
            piece(&b, scout).id.name(),
            if tags == 0 {
                "reboot_talent_scout"
            } else {
                "reboot_red_carpet"
            }
        );
    }
    act(&mut b, Runner);
    start_run(&mut b, "hq");
    assert_eq!(piece(&b, fox).id.name(), "reboot_foxtrot");
    resolve(&mut b, |_, _| None);
    play(&mut b, "dirty_laundry");
    resolve(&mut b, |_, a| mode(a, "rd"));
    assert_eq!(piece(&b, fox).id.name(), "reboot_blockade");
    assert_eq!(run::live_subroutines(&b.game, piece(&b, fox)).count(), 3);
}

#[test]
fn bowstring_can_substitute_for_a_forfeit_even_with_no_scored_agenda() {
    for with_score in [false, true] {
        let mut b = board(Corp);
        let keep = with_score.then(|| scored(&mut b, Corp, "hostile_takeover"));
        let bow = live(&mut b, "reboot_bowstring", "hq");
        let ice = install(&mut b, "reboot_kyuudoka", "rd");
        b.game.corp.credits = 10;
        act(&mut b, Runner);
        b.hold(Runner, "approach-ice");
        b.run("rd");
        roots::during(&mut b, |a| {
            a["kind"] == "rez" && a["id"] == "reboot_kyuudoka"
        });
        if !piece(&b, ice).rezzed {
            choose(&mut b, bow);
        }
        assert!(piece(&b, ice).rezzed && has(&b.game.corp.discard, bow));
        if let Some(keep) = keep {
            assert!(has(&b.game.corp.scored, keep));
        } else {
            let archer = install(&mut b, "archer", "rd");
            b.game.corp.credits = 10;
            assert!(b.game.discounted_rez_cost(piece(&b, archer), 0).is_none());
        }
    }
}
