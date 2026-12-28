//! Interrupted card text. Each answer is executed both live and after a
//! snapshot round trip by Board, including choices after the source moved.
use super::{
    Board,
    identity::{exact, hand, start, through},
    roots::{finish, has, install, installed, live, select, table},
};
use crate::{
    Action,
    Side::{Corp, Runner},
    Uid,
    corp_extra::orders::Choice::Memory,
    runner::{self, Choice::Trash},
};

fn activate(b: &mut Board, source: Uid) {
    let handle = b.game.uid(source);
    let ability = |b: &Board| {
        b.offers()
            .iter()
            .any(|a| a["kind"] == "ability" && a["card"] == handle)
    };
    through(b, ability);
    b.choose(|a| a["kind"] == "ability" && a["card"] == handle);
    assert!(has(&b.game.corp.discard, source));
    assert_eq!(
        b.game.actions(),
        [Action::Answer(true), Action::Answer(false)]
    );
}

#[test]
fn a_trashed_source_keeps_both_modes_and_only_the_forced_target_can_be_automatic() {
    let mut b = table();
    let source = install(&mut b, "contract_killer", "new");
    let connection = install(&mut b, "kati_jones", "");
    let other = install(&mut b, "daily_casts", "");
    b.game.piece_mut(source).unwrap().advancement = 1;
    start(&mut b, Corp);
    b.game.corp.credits = 20;
    exact(&mut b, Action::Advance(source));
    assert_eq!(b.game.piece(source).unwrap().advancement, 2);
    assert_eq!(b.game.corp.credits, 19);
    let handle = b.game.uid(source);
    b.choose(|a| a["kind"] == "rez" && a["card"] == handle);
    activate(&mut b, source);

    let mut damage = b.reopen();
    exact(&mut damage, Action::Answer(true));
    assert!(installed(&damage, connection));
    assert_eq!(damage.game.runner.hand.len(), 3);
    assert_eq!(damage.game.corp.clicks, 1);
    assert!(has(&damage.game.corp.discard, source));

    // An isolated continuation stops on the legal question. At live
    // Smart timing the same selection is the only possible answer.
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    exact(&mut manual, Action::Answer(false));
    assert_eq!(manual.game.side, Corp);
    assert_eq!(manual.game.actions(), [Action::Select(connection)]);
    assert!(installed(&manual, connection));
    exact(&mut manual, Action::Select(connection));
    exact(&mut b, Action::Answer(false));
    for board in [&manual, &b] {
        assert!(has(&board.game.runner.discard, connection));
        assert!(installed(board, other));
        assert_eq!(board.game.runner.hand.len(), 5);
        assert_eq!(board.game.corp.clicks, 1);
    }
    assert_eq!(manual.game.random_index, b.game.random_index);
}

#[test]
fn turn_start_funds_the_final_counter_and_a_trashed_observer_still_reacts() {
    let mut b = table();
    let source = live(&mut b, "contract_killer", "new");
    let premiere = live(&mut b, "early_premiere", "new");
    b.game.piece_mut(source).unwrap().advancement = 1;
    let bank = b.game.corp.credits;
    b.kind("keep");
    b.kind("keep");
    select(&mut b, premiere, source);
    finish(&mut b);
    assert_eq!(b.game.piece(source).unwrap().advancement, 2);
    assert_eq!(b.game.corp.credits, bank - 1);
    let connection = install(&mut b, "kati_jones", "");
    install(&mut b, "daily_casts", "");
    b.game.corp.clicks = 2;
    activate(&mut b, source);
    exact(&mut b, Action::Answer(false));
    assert!(has(&b.game.runner.discard, connection));

    let observer = live(&mut b, "ronald_five", "new");
    b.game.runner.clicks = 2;
    b.game
        .trash_corp_group(Runner, vec![observer], true)
        .unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.runner.clicks, 1);
}

fn memory_loss<const N: usize>(rig: [&str; N]) -> (Board, Uid, [Uid; N]) {
    let mut b = table();
    let programs = rig.map(|p| install(&mut b, p, ""));
    let operation = hand(&mut b, "bad_times");
    start(&mut b, Corp);
    b.game.corp.credits = 30;
    b.game.runner.tags = 1;
    b.choose(|a| a["kind"] == "play" && a["id"] == "bad_times");
    (b, operation, programs)
}

fn allocate(chess: i16) -> Action {
    Action::CorpChoice(Memory {
        virus: 0,
        chess,
        utility: 0,
    })
}

fn trash(uid: Uid) -> Action {
    Action::Runner(Trash(uid))
}

#[test]
fn losing_a_memory_chip_can_release_either_user_of_overlapping_slots() {
    for pair in [
        ["reboot_bishop", "magnum_opus"],
        ["magnum_opus", "reboot_bishop"],
    ] {
        let mut b = table();
        let chip = install(&mut b, "akamatsu_mem_chip", "");
        let space = install(&mut b, "reboot_negative_space", "");
        let users = pair.map(|name| install(&mut b, name, ""));
        for name in ["corroder", "gordian_blade", "mimic", "corroder"] {
            install(&mut b, name, "");
        }
        start(&mut b, Runner);
        assert_eq!(
            (runner::memory(&b.game), runner::max_memory(&b.game)),
            (5, 5)
        );
        b.game.trash(chip).unwrap();
        b.game.settle().unwrap();
        assert_eq!(
            (runner::memory(&b.game), runner::max_memory(&b.game)),
            (5, 4)
        );
        assert!(!b.game.actions().contains(&trash(space)));
        for uid in users {
            // Either remaining user fits the two utility slots. The other
            // four programs must use ordinary MU in both orders.
            let mut branch = b.reopen();
            exact(&mut branch, trash(uid));
            assert!(has(&branch.game.runner.discard, uid));
            assert!(installed(&branch, space));
            assert_eq!(branch.game.rig.len(), 6);
            for side in [Runner, Corp] {
                let v = crate::view::view(&branch.game, side, &branch.game.actions());
                assert_eq!(v["runner"]["memory"], 4);
                assert_eq!(v["runner"]["maxMemory"], 4);
            }
        }
    }
}

#[test]
fn memory_loss_keeps_its_operation_resolving_until_the_last_required_program() {
    let (base, operation, rig) = memory_loss([
        "deep_red",
        "corroder",
        "mimic",
        "gordian_blade",
        "mimic",
        "rook",
        "bishop",
        "knight",
    ]);
    let ordinary = &rig[1..5];
    let chess = &rig[5..];
    assert_eq!(base.game.side, Runner);
    assert_eq!(base.game.actions(), [allocate(0), allocate(1), allocate(2)]);
    for (loss, picks) in [
        (0, [ordinary[0], ordinary[1]]),
        (1, [chess[0], ordinary[0]]),
        (2, [chess[0], chess[1]]),
    ] {
        let mut b = base.reopen();
        exact(&mut b, allocate(loss));
        let available = if loss == 0 { ordinary } else { &rig[1..] };
        assert_eq!(
            b.game.actions(),
            available.iter().copied().map(trash).collect::<Vec<_>>()
        );
        for uid in picks {
            assert_eq!(b.game.side, Runner);
            assert!(has(&b.game.corp.resolving, operation));
            assert!(!has(&b.game.corp.discard, operation));
            assert!(picks.iter().all(|&p| installed(&b, p)));
            exact(&mut b, trash(uid));
        }
        assert!(picks.iter().all(|&p| has(&b.game.runner.discard, p)));
        assert_eq!(runner::memory(&b.game), runner::max_memory(&b.game));
        assert!(!has(&b.game.corp.resolving, operation));
        assert!(has(&b.game.corp.discard, operation));
    }
}

#[test]
fn reallocating_virus_memory_makes_a_second_virus_an_invalid_trash() {
    let (mut b, operation, rig) = memory_loss([
        "memstrips",
        "hivemind",
        "yusuf",
        "corroder",
        "mimic",
        "gordian_blade",
    ]);
    let [_, first, second, regular, ..] = rig;
    exact(&mut b, allocate(0));
    exact(&mut b, trash(first));
    // The first two-MU program releases one ordinary slot. The remaining
    // Virus fits in the restricted pool and cannot release another slot.
    assert!(installed(&b, first));
    assert!(has(&b.game.corp.resolving, operation));
    assert!(!b.game.actions().contains(&trash(second)));
    assert!(b.game.apply(trash(second)).is_err());
    exact(&mut b, trash(regular));
    assert!(has(&b.game.runner.discard, first));
    assert!(has(&b.game.runner.discard, regular));
    assert!(installed(&b, second));
    assert_eq!(runner::memory(&b.game), runner::max_memory(&b.game));
    assert!(has(&b.game.corp.discard, operation));
}
