//! Cross-card timing boundaries from engine/coreAudit.test.ts.
use super::super::{
    identity::{identity, through},
    roots::{edit, install as placed, site},
};
use super::*;
use crate::{
    Occurrence, OrderWindow, Side,
    runner::{self, Choice as Pick},
};

fn running() -> Board {
    let mut b = board();
    act(&mut b, Runner);
    for _ in 0..5 {
        hand(&mut b, "sure_gamble");
    }
    b
}

fn put(b: &mut Board, uid: Uid) {
    let i = b
        .game
        .actions()
        .iter()
        .position(|a| matches!(a,Action::Install{uid:id,..} if *id==uid))
        .unwrap_or_else(|| panic!("missing install for {uid}: {:?}", b.game.actions()));
    b.choose_index(i, None);
}

// Both movements must be recorded in the same resolution with the same
// actor, after all choices are committed. Each physical card moves once.
fn trashes(b: &Board, targets: &[Uid], actor: Option<Side>) {
    let mut origins = Vec::new();
    for uid in targets {
        let entries = b
            .game
            .activity()
            .events
            .iter()
            .filter(
                |e| matches!(e.fact,Occurrence::Trash{card,by,..} if card.uid==*uid && by==actor),
            )
            .collect::<Vec<_>>();
        assert_eq!(
            entries.len(),
            1,
            "trash {uid} by {actor:?}: {:?}",
            b.game.activity().events
        );
        origins.push(entries[0].origin);
    }
    assert!(origins.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn replacing_a_root_reserves_the_mandatory_and_optional_trash_then_preserves_each_face() {
    let mut b = board();
    let old = live(&mut b, "nico_campaign", "new");
    let remote = site(&b, old);
    let upgrade = placed(&mut b, "manegarm_skunkworks", &remote);
    let next = hand(&mut b, "offworld_office");
    act(&mut b, Corp);
    let install = b.game.actions().into_iter().find(|a| {
        matches!(a, Action::Install { uid, server: Some(server), .. } if *uid == next && *server == remote)
    }).unwrap();
    exact(&mut b, install);
    assert!(installed(&b, old));
    assert!(!b.game.actions().contains(&Action::Select(old)));
    exact(&mut b, Action::Select(upgrade));
    trashes(&b, &[old, upgrade], Some(Corp));
    for (uid, public) in [(old, true), (upgrade, false)] {
        assert!(has(&b.game.corp.discard, uid));
        assert_eq!(piece(&b, uid).faceup, public);
    }
    assert_eq!(ids(&b.game.server(&remote).unwrap().root), [next]);
}

#[test]
fn choosing_programs_for_room_trashes_both_together_by_runner() {
    let mut b = running();
    let [a, c, _, _] = ["cleaver", "unity", "carmen", "leech"].map(|id| install(&mut b, id, ""));
    let next = hand(&mut b, "stargate");
    put(&mut b, next);
    for uid in [a, c] {
        assert!(installed(&b, a) && installed(&b, c));
        exact(&mut b, Action::Runner(Pick::Replace(uid)));
    }
    if b.game.actions().contains(&Action::Runner(Pick::Keep)) {
        assert!(installed(&b, a) && installed(&b, c));
        exact(&mut b, Action::Runner(Pick::Keep));
    }
    trashes(&b, &[a, c], Some(Runner));
    assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, c));
    assert!(installed(&b, next));
    assert_eq!(runner::memory(&b.game), 4);
}

fn full_rig(b: &mut Board) -> (Uid, [Uid; 5]) {
    let console = install(b, "keiko", "");
    let programs =
        ["cleaver", "unity", "carmen", "leech", "stargate"].map(|name| install(b, name, ""));
    (console, programs)
}

#[test]
fn swapping_consoles_keeps_all_six_units_online_and_the_rule_removes_the_old_console() {
    let mut b = running();
    let (old, programs) = full_rig(&mut b);
    let next = hand(&mut b, "lilypad");
    put(&mut b, next);
    if b.game.actions().contains(&Action::Runner(Pick::Keep)) {
        exact(&mut b, Action::Runner(Pick::Keep));
    }
    assert_eq!(runner::max_memory(&b.game), 6);
    assert_eq!(runner::memory(&b.game), 6);
    trashes(&b, &[old], None);
    let mut expected = programs.to_vec();
    expected.push(next);
    assert_eq!(ids(&b.game.rig), expected);
}

#[test]
fn declining_big_deals_optional_score_does_not_open_another_scoring_window() {
    let mut b = board();
    let target = install(&mut b, "offworld_office", "new");
    hand(&mut b, "big_deal");
    b.game.corp.credits = 17;
    b.game.corp.clicks = 3;
    act(&mut b, Corp);
    b.card("big_deal");
    assert_eq!(piece(&b, target).advancement, 4);
    boolean(&mut b, false);
    assert!(installed(&b, target));
    assert_eq!(piece(&b, target).advancement, 4);
    assert!(
        b.game.active != Corp || matches!(b.game.phase, Phase::Discard | Phase::End | Phase::Start)
    );
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Score(_)))
    );
}

#[test]
fn cezve_loads_credits_before_lilypad_offers_its_single_draw() {
    let mut b = running();
    install(&mut b, "lilypad", "");
    let next = hand(&mut b, "cezve");
    put(&mut b, next);
    assert_eq!(piece(&b, next).credits, 2);
    let prior = b.game.runner.hand.len();
    boolean(&mut b, true);
    assert_eq!(b.game.runner.hand.len(), prior + 1);
    passes(&mut b);
    assert_eq!(b.game.phase, Phase::Action);
}

#[test]
fn manual_payouts_identify_same_title_by_remote_and_only_trash_the_empty_copy() {
    let mut b = board();
    b.game.manual_windows[Corp as usize] = true;
    let a = live(&mut b, "nico_campaign", "new");
    let c = live(&mut b, "nico_campaign", "new");
    edit(&mut b, c).credits = 3;
    b.game.begin_turn(Corp).unwrap();
    b.game.settle().unwrap();
    b.present();
    through(&mut b, |b| b.game.trigger_order().len() == 2);
    for (uid, number) in [(a, "1"), (c, "2")] {
        let offer = b
            .offers()
            .into_iter()
            .find(|o| o["card"] == b.game.uid(uid))
            .unwrap();
        let server = &offer["labelMessage"]["args"]["1"]["args"]["0"];
        assert_eq!(server["key"], "Server {n}");
        assert_eq!(server["args"]["n"], number);
    }
    choose(&mut b, c);
    assert!(has(&b.game.corp.discard, c));
    assert!(installed(&b, a));
}

#[test]
fn ansel_forces_a_minimal_memory_set_before_removing_one_of_those_programs() {
    let mut b = running();
    live(&mut b, "ansel_2_0", "hq");
    let (console, [a, d, _, _, large]) = full_rig(&mut b);
    act(&mut b, Runner);
    b.run("hq");
    passes(&mut b);
    assert_eq!(b.game.side, Corp);
    choose(&mut b, console);
    for (uid, can_take_large) in [(a, true), (d, false)] {
        assert_eq!(b.game.side, Runner);
        assert_eq!(
            b.game
                .actions()
                .contains(&Action::Runner(Pick::Trash(large))),
            can_take_large
        );
        assert!(installed(&b, a) && installed(&b, d));
        exact(&mut b, Action::Runner(Pick::Trash(uid)));
    }
    trashes(&b, &[a, d], None);
    assert_ne!(
        b.game.runner_state.this_turn.trashed_own,
        Some(b.game.serial)
    );
    passes(&mut b);
    assert_eq!(runner::memory(&b.game), 4);
    assert!(has(&b.game.runner.discard, a) && has(&b.game.runner.discard, d));
    assert_eq!(b.game.side, Corp);
    choose(&mut b, a);
    assert!(has(&b.game.runner.removed, a));
    assert!(has(&b.game.runner.discard, d));
    assert!(installed(&b, large));
}

#[test]
fn two_companions_pay_for_one_install_and_keiko_pays_only_once() {
    let mut b = running();
    let companions = ["fencer_fueno", "paladin_poemu"].map(|id| install(&mut b, id, ""));
    install(&mut b, "keiko", "");
    b.game.serial += 1;
    for uid in companions {
        edit(&mut b, uid).credits = 1;
    }
    b.game.runner.credits = 0;
    crate::run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().successful = true;
    act(&mut b, Runner);
    let next = hand(&mut b, "cezve");
    put(&mut b, next);
    assert!(installed(&b, next));
    assert_eq!(companions.map(|uid| piece(&b, uid).credits), [0, 0]);
    assert_eq!(b.game.runner.credits, 1);
}

fn assert_payment_window(b: &Board, observer: Uid, window: OrderWindow, key: &str) {
    let choice = Pick::Order(observer);
    let trigger = b.game.ordered_runner_trigger(&choice).unwrap();
    assert_eq!(trigger.order_window(), Some(window));
    let handle = b.game.uid(observer);
    assert!(
        b.offers()
            .iter()
            .any(|row| row["card"] == handle && row["trigger"] == key)
    );
}

fn assert_payment_parent(b: &Board, observer: Uid, bank: Uid) {
    let Some(runner::Pending::Order { remaining }) = &b.game.runner_pending else {
        panic!(
            "expected simultaneous payment reactions: {:?}",
            b.game.actions()
        );
    };
    let triggering = remaining
        .iter()
        .find(|t| t.source == observer)
        .unwrap()
        .parent
        .unwrap();
    assert!(b.game.activity().events.iter().any(|e| {
        e.id == triggering.id
            && matches!(&e.fact, Occurrence::Credits(t)
            if matches!(t.pool, crate::Pool::Hosted {card,..} if card.uid == bank))
    }));
}

#[test]
fn identical_income_observers_keep_separate_choices_and_share_only_the_first_income() {
    let mut b = board();
    let taps = [
        install(&mut b, "pad_tap", ""),
        install(&mut b, "pad_tap", ""),
    ];
    let before = b.game.runner.credits;
    let first = hand(&mut b, "hedge_fund");
    let next = hand(&mut b, "hedge_fund");
    b.game.manual_windows = [true; 2];
    choose(&mut b, first);
    for uid in taps {
        assert_payment_window(&b, uid, OrderWindow::FirstCorpIncome, "firstCorpIncome");
    }
    for uid in taps {
        let mut fork = b.reopen();
        choose(&mut fork, uid);
        boolean(&mut fork, false);
        boolean(&mut fork, true);
        assert_eq!(fork.game.runner.credits, before + 1);
        passes(&mut fork);
        choose(&mut fork, next);
        assert!(fork.game.runner_pending.is_none());
        assert_eq!(fork.game.runner.credits, before + 1);
    }
}

#[test]
fn companion_and_installed_spend_observers_follow_the_card_debit_after_run_credits() {
    let mut b = running();
    let bank = install(&mut b, "paladin_poemu", "");
    let keiko = install(&mut b, "keiko", "");
    let twinning = install(&mut b, "the_twinning", "");
    b.game.serial += 1;
    edit(&mut b, bank).credits = 1;
    b.game.runner.credits = 0;
    crate::run::start(&mut b.game, "hq", None, trace7_cards::Run::ANY).unwrap();
    b.game.run.as_mut().unwrap().credits = 1;
    b.game.manual_windows[Runner as usize] = true;
    act(&mut b, Runner);
    let next = hand(&mut b, "cezve");
    put(&mut b, next);
    let first = b.game.activity().events.iter().find_map(|e| match &e.fact {
        Occurrence::Credits(t) if t.delta < 0 => Some(&t.pool),
        _ => None,
    });
    assert!(matches!(first, Some(crate::Pool::Run)));
    assert_payment_parent(&b, keiko, bank);
    assert_payment_parent(&b, twinning, bank);
    for uid in [keiko, twinning] {
        assert_payment_window(&b, uid, OrderWindow::SpendInstalled, "spendInstalled");
    }
    choose(&mut b, keiko);
    assert_eq!(piece(&b, twinning).power, 1);
    assert_eq!(b.game.runner.credits, 1);
    assert!(installed(&b, next));
}

#[test]
fn baz_orders_both_payment_reactions_before_shackleton_and_install() {
    for (empty_first, hardware) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut b = running();
        identity(&mut b, "barry_baz_wong_tri_maf_veteran");
        let grid = live(&mut b, "shackleton_grid", "hq");
        let ice = placed(&mut b, "palisade", "hq");
        let toolkit = placed(&mut b, "penumbral_toolkit", "");
        let twinning = placed(&mut b, "the_twinning", "");
        let additional = hardware.then(|| {
            let bank = placed(&mut b, "touchstone", "");
            let back = placed(&mut b, "the_back", "");
            edit(&mut b, bank).credits = 1;
            edit(&mut b, toolkit).credits = 3;
            (bank, back)
        });
        let incoming = hand(&mut b, "lilypad");
        b.game.runner.credits = 0;
        act(&mut b, Runner);
        b.run("hq");
        through(&mut b, |b| {
            b.game
                .actions()
                .iter()
                .any(|a| matches!(a,Action::Rez{uid,..} if *uid==ice))
        });
        b.choose(|a| a["kind"] == "rez" && a["id"] == "palisade");
        through(&mut b, |b| offered(b, incoming));
        for manual in [false, true] {
            let mut b = b.reopen();
            b.game.manual_windows = [manual; 2];
            choose(&mut b, incoming);
            assert_eq!(b.game.side, Runner);
            assert_payment_window(&b, toolkit, OrderWindow::Empty, "empty");
            assert_payment_window(&b, twinning, OrderWindow::SpendInstalled, "spendInstalled");
            if let Some((bank, back)) = additional {
                assert_payment_window(&b, back, OrderWindow::UsedHardware, "usedHardware");
                assert_payment_parent(&b, back, bank);
                choose(&mut b, back);
                assert_eq!(piece(&b, back).power, 1);
                assert_eq!(b.game.side, Runner);
                assert!(offered(&b, toolkit) && offered(&b, twinning));
            }
            choose(&mut b, if empty_first { toolkit } else { twinning });
            assert_eq!(b.game.side, Corp);
            assert!(has(&b.game.runner.discard, toolkit));
            assert_eq!(piece(&b, twinning).power, 1);
            assert!(!has(&b.game.runner.hand, incoming));
            assert!(!runner::active(&b.game).any(|p| p.uid == incoming));
            for fire in [false, true] {
                let mut b = b.reopen();
                super::super::roots::answer(&mut b, grid, fire);
                assert_eq!(b.game.runner.hand.len(), if fire { 1 } else { 5 });
                assert!(installed(&b, incoming));
                assert_eq!(b.game.runner.credits, 0);
                assert_eq!(piece(&b, twinning).power, 1);
                assert_eq!(
                    b.game
                        .runner
                        .discard
                        .iter()
                        .filter(|p| p.uid == toolkit)
                        .count(),
                    1
                );
            }
        }
    }
}

#[test]
fn aniccam_draws_on_lost_hosted_event_before_environmental_testing_counts_its_install() {
    let mut b = running();
    let testing = placed(&mut b, "environmental_testing", "");
    placed(&mut b, "the_class_act", "");
    let event = top(&mut b, "sure_gamble");
    let bling = placed(&mut b, "bling", "");
    b.present();
    if b.game
        .actions()
        .contains(&Action::Runner(Pick::Order(bling)))
    {
        exact(&mut b, Action::Runner(Pick::Order(bling)));
    }
    boolean(&mut b, true);
    passes(&mut b);
    assert_eq!(piece(&b, event).host, Some(bling));
    let next = hand(&mut b, "aniccam");
    let prior = piece(&b, testing).power;
    let bottom = b.game.runner.deck[0].uid;
    act(&mut b, Runner);
    put(&mut b, next);
    assert_eq!(piece(&b, next).installed, b.game.serial);
    assert!(has(&b.game.runner.discard, event));
    trashes(&b, &[event], None);
    assert_eq!(piece(&b, testing).power, prior);
    assert_eq!(b.game.side, Runner);
    exact(&mut b, Action::Select(bottom));
    assert_eq!(b.game.runner.deck.last().unwrap().uid, bottom);
    assert_eq!(piece(&b, testing).power, prior + 1);
}

#[test]
fn padma_and_depths_charge_environmental_testing_before_the_bellona_payment() {
    let mut b = running();
    identity(&mut b, "captain_padma_isbister_intrepid_explorer");
    let testing = placed(&mut b, "environmental_testing", "");
    let breaker = placed(&mut b, "cleaver", "");
    placed(&mut b, "unity", "");
    assert_eq!(piece(&b, testing).power, 2);
    live(&mut b, "palisade", "rd");
    let target = top(&mut b, "bellona");
    b.game.runner.credits = 2;
    hand(&mut b, "into_the_depths");
    act(&mut b, Runner);
    b.card("into_the_depths");
    b.choose(|a| a["server"] == "rd" || a["mode"] == "rd");
    choose(&mut b, testing);
    assert_eq!(piece(&b, testing).power, 3);
    through(&mut b, |b| {
        b.offers()
            .iter()
            .any(|a| a["card"] == b.game.uid(breaker) && a["breakCount"].is_number())
    });
    b.choose(|a| a["id"] == "cleaver" && a["breakCount"].is_number());
    passes(&mut b);
    b.choose(|a| a["mode"] == "charge-an-installed-card");
    if offered(&b, testing) {
        choose(&mut b, testing);
    }
    assert!(has(&b.game.runner.discard, testing));
    passes(&mut b);
    b.choose(|a| a["access"] == "steal");
    assert!(has(&b.game.runner.scored, target));
    assert_eq!(b.game.runner.credits, 4);
}
