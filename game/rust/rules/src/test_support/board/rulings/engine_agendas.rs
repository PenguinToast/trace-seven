//! Printed scoring, activated agendas and historical printings. Exercise
//! the same decision before and after serializing every interruption.
use super::{corp_agendas::setup, corp_assets::accept, *};

mod corporation;
mod historical;
mod ice;
mod late;
mod limits;
mod operations;
mod patches;
mod reboot;
mod reverse;

fn add(b: &mut Board, print: &str, excess: i16) -> Uid {
    let uid = agenda(b, print, "new");
    edit(b, uid).advancement += excess;
    uid
}
fn claim(b: &mut Board, print: &str, extra: i16) -> Uid {
    let uid = add(b, print, extra);
    act(b, Corp);
    exact(b, Action::Score(uid));
    uid
}
fn next(b: &Board, x: Action) -> Option<usize> {
    b.game.actions().iter().position(|a| *a == x)
}
fn take(b: &Board) -> Option<usize> {
    next(b, Action::Encounter(run::Choice::Steal))
}
fn deck_score(b: &mut Board, print: &str) -> Uid {
    let uid = top(b, print);
    act(b, Runner);
    start_run(b, "rd");
    resolve(b, |b, _| take(b));
    assert!(has(&b.game.runner.scored, uid), "{print}");
    uid
}

#[test]
fn an_unrelated_agenda_counter_never_turns_an_immediate_steal_into_a_countdown() {
    ruling!(
        [424, 425],
        "delayed agenda points do not award an early win"
    );
    let mut b = setup(Runner);
    let uid = deck_score(&mut b, "megaprix_qualifier");
    edit(&mut b, uid).agenda = 1;
    let points = id("megaprix_qualifier").unwrap().card().points.unwrap();
    assert_eq!(piece(&b, uid).score_points(Runner), Some(points));
}

#[test]
fn overadvancing_does_not_retain_excess_or_require_more_virus_counters_or_funds() {
    ruling!(
        [450, 697, 1364],
        "scoring with empty virus counters, insufficient credits or excess advances"
    );
    let mut b = setup(Corp);
    let pool = b.game.corp.credits;
    claim(&mut b, "cyberdex_sandbox", 1);
    resolve(&mut b, |b, _| accept(b));
    assert_eq!(b.game.corp.credits, pool + 4);
    claim(&mut b, "artificial_cryptocrash", 1);
    resolve(&mut b, |_, _| None);
    assert_eq!(b.game.runner.credits, 0);
    let uid = claim(&mut b, "sacrifice_zone_expansion", 1);
    assert_eq!(piece(&b, uid).advancement, 0);
}

#[test]
fn transport_monopoly_blocks_success_but_allows_the_breach_and_steal() {
    ruling!([445], "a blocked success still breaches and allows steals");
    let mut b = setup(Runner);
    let source = scored(&mut b, Corp, "transport_monopoly");
    edit(&mut b, source).agenda = 2;
    let target = top(&mut b, "greenmail");
    start_run(&mut b, "rd");
    resolve(&mut b, |b, _| {
        next(
            b,
            Action::Ability {
                uid: source,
                index: 0,
            },
        )
        .or_else(|| take(b))
    });
    assert_eq!(b.game.runner.points, 1);
    assert!(has(&b.game.runner.scored, target));
    assert!(b.game.successful.is_empty());
}

#[test]
fn recall_survives_its_source_but_blind_trash_can_still_hit_the_named_copy() {
    ruling!(
        [1333, 1334],
        "Perfect Recall survives its source but cannot stop a blind trash"
    );
    let mut b = setup(Runner);
    let recall = live(&mut b, "perfect_recall", "hq");
    let blind = hand(&mut b, "palisade");
    start_run(&mut b, "hq");
    explicit(&mut b, Action::Continue);
    explicit(
        &mut b,
        Action::Ability {
            uid: recall,
            index: 0,
        },
    );
    explicit(&mut b, Action::Select(blind));
    b.game.trash_corp_group(Runner, vec![recall], true).unwrap();
    let open = live(&mut b, "palisade", "hq");
    b.game.trash_by(Runner, blind).unwrap();
    b.game.trash_by(Runner, open).unwrap();
    assert!(installed(&b, open));
    assert!(has(&b.game.corp.discard, blind));
    assert!(has(&b.game.corp.discard, recall));
}
fn mode(a: &[Value], key: &str) -> Option<usize> {
    a.iter()
        .position(|row| row["mode"] == key || row["server"] == key)
}
fn number(a: &[Value], n: i16) -> Option<usize> {
    a.iter()
        .position(|v| v["mode"] == n || v["bid"] == n || v["amountOffer"]["value"] == n)
}
fn emit(b: &mut Board, source: Uid, event: crate::Event) {
    b.game.trigger(source, event).unwrap();
    settle(b);
}

fn pass_turn(b: &mut Board) {
    let active = b.game.active;
    while b.game.player(active).clicks > 0 {
        finish(b);
        exact(b, Action::Credit);
    }
    finish(b);
    exact(b, Action::EndTurn);
    resolve(b, |_, _| None);
    assert_ne!(active, b.game.active);
}
