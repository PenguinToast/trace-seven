//! Cross-card interactions in corpCardsAudit.test.ts.
use super::*;
mod runs;
mod swaps;
use crate::{Event, Occurrence, run::strength};

fn pick(b: &mut Board, mode: &str) {
    b.choose(|a| a["mode"] == mode || a["server"] == mode || a["id"] == mode);
}

#[test]
fn moon_pool_trashes_a_single_batch_and_can_advance_the_same_copy_twice() {
    let mut b = table();
    let source = live(&mut b, "moon_pool", "new");
    let target = install(&mut b, "urtica_cipher", "new");
    let pair = ["offworld_office", "greenmail"].map(|print| hand(&mut b, print));
    let faceup = archived(&mut b, "send_a_message");
    edit(&mut b, faceup).faceup = true;
    act(&mut b, Corp);
    activate(&mut b, source);
    for uid in pair {
        assert!(pair.iter().all(|&u| has(&b.game.corp.hand, u)));
        select(&mut b, source, uid);
    }
    let trash: Vec<_> = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash { card, .. } if pair.contains(&card.uid) => Some(e.origin.invocation),
            _ => None,
        })
        .collect();
    assert_eq!(trash.len(), 2);
    assert_eq!(trash[0], trash[1]);
    for uid in pair {
        assert!(
            pair.iter()
                .all(|&u| has(&b.game.corp.discard, u) && !piece(&b, u).faceup)
        );
        assert!(!offered(&b, faceup));
        select(&mut b, source, uid);
    }
    for _ in 0..2 {
        select(&mut b, source, target);
    }
    assert!(pair.iter().all(|&u| has(&b.game.corp.deck, u)));
    assert_eq!(piece(&b, target).advancement, 2);
}

#[test]
fn transferred_isaac_advances_and_strengthens_ice_in_the_destination_root() {
    let mut b = table();
    hold_agendas(&mut b, "lotus_haze", 1, 3);
    let source = b.game.corp.scored[0].uid;
    let isaac = live(&mut b, "isaac_liberdade", "hq");
    let ice = live(&mut b, "palisade", "rd");
    let initial = strength(&b.game, ice).unwrap();
    act(&mut b, Corp);
    identity::choose(&mut b, source);
    if offered(&b, isaac) {
        identity::choose(&mut b, isaac);
    }
    pick(&mut b, "rd");
    if offered(&b, ice) {
        identity::choose(&mut b, ice);
    }
    assert_eq!(site(&b, isaac), "rd");
    assert_eq!(piece(&b, ice).advancement, 1);
    assert_eq!(strength(&b.game, ice), Some(initial + 2));
}

#[test]
fn plutus_can_forfeit_greenmail_instead_of_trashing_hq_for_its_rez() {
    let mut b = table();
    let root = install(&mut b, "plutus", "new");
    hold_agendas(&mut b, "greenmail", 1, 0);
    let agenda = b.game.corp.scored[0].uid;
    b.game.corp.credits = 0;
    act(&mut b, Corp);
    rez(&mut b, root);
    answer(&mut b, root, true);
    if offered(&b, agenda) {
        select(&mut b, root, agenda);
    }
    finish(&mut b);
    assert!(piece(&b, root).rezzed);
    assert!(has(&b.game.corp.removed, agenda));
    assert_eq!(b.game.corp.credits, 4);
}

#[test]
fn trust_operation_waives_both_additional_costs_for_plutus() {
    let mut b = table();
    let root = archived(&mut b, "plutus");
    let corp = &mut b.game.corp;
    corp.deck.append(&mut corp.hand);
    let op = hand(&mut b, "trust_operation");
    b.game.runner.tags = 1;
    b.game.corp.credits = piece(&b, op).id.card().cost.unwrap();
    act(&mut b, Corp);
    identity::choose(&mut b, op);
    if offered(&b, root) {
        identity::choose(&mut b, root);
    }
    if b.offers()
        .iter()
        .any(|a| a["mode"] == "new" || a["server"] == "new")
    {
        pick(&mut b, "new");
    }
    finish(&mut b);
    assert!(installed(&b, root) && piece(&b, root).rezzed);
    assert_eq!(b.game.corp.credits, 0);
}

#[test]
fn rezzing_between_steals_cannot_claim_the_first_agenda_of_the_turn() {
    let mut b = table();
    act(&mut b, Runner);
    let steal = |b: &mut Board| {
        let uid = hand(b, "greenmail");
        b.game.steal(uid).unwrap();
        b.game.settle().unwrap();
        b.present();
    };
    steal(&mut b);
    let phat = live(&mut b, "phat_gioan_baotixita", "new");
    let red = live(&mut b, "the_red_room", "rd");
    steal(&mut b);
    assert_eq!(b.game.runner.scored.len(), 2);
    assert_eq!(b.game.runner.hand.len(), 5);
    assert_eq!((piece(&b, phat).power, piece(&b, red).power), (0, 0));
}

#[test]
fn the_first_installed_trash_batch_cannot_reward_a_late_observer() {
    let mut b = table();
    act(&mut b, Runner);
    hold_agendas(&mut b, "aggressive_trendsetting", 1, 0);
    let first = live(&mut b, "hostile_architecture", "new");
    let later = install(&mut b, "hostile_architecture", "new");
    let card = hand(&mut b, "hedge_fund");
    b.game.trash_accessed(card).unwrap();
    b.game.settle().unwrap();
    let ice = install(&mut b, "palisade", "rd");
    for targets in [vec![ice, first], vec![later]] {
        if targets == [later] {
            b.game.rez(later, 0).unwrap();
            b.game.settle().unwrap();
        }
        b.game.trash_corp_group(Runner, targets, false).unwrap();
        b.game.settle().unwrap();
        b.present();
        if b.game.trigger_order().contains(&first) {
            identity::choose(&mut b, first);
        }
        if b.game.actions().contains(&Action::Answer(false)) {
            identity::decline(&mut b);
        }
        finish(&mut b);
        assert_eq!(b.game.runner.hand.len(), 3);
        assert_eq!(b.game.next_clicks, 1);
    }
}

#[test]
fn sericulture_advances_at_discard_and_the_scoring_lock_ends_with_the_turn() {
    let mut b = table();
    let expansion = identity::agenda(&mut b, "sericulture_expansion", "new");
    edit(&mut b, expansion).advancement += 1;
    score(&mut b, expansion);
    let target = identity::agenda(&mut b, "greenmail", "new");
    let full = piece(&b, target).advancement;
    edit(&mut b, target).advancement -= 2;
    b.game.scored_reactions(Event::DiscardEnded, false).unwrap();
    b.game.settle().unwrap();
    b.present();
    answer(&mut b, expansion, true);
    if offered(&b, target) {
        identity::choose(&mut b, target);
    }
    assert_eq!(piece(&b, expansion).agenda, 0);
    assert_eq!(piece(&b, target).advancement, full);
    assert!(!b.game.may_score_installed(piece(&b, target)));
    b.game.begin_turn(Runner).unwrap();
    b.game.begin_turn(Corp).unwrap();
    assert!(b.game.may_score_installed(piece(&b, target)));
}

fn hosted(b: &mut Board, card: &str, host: Uid) -> Uid {
    let uid = hand(b, card);
    crate::runner::install_free(&mut b.game, uid).unwrap();
    b.game.settle().unwrap();
    if !installed(b, uid) {
        identity::choose(b, host);
    }
    assert_eq!(piece(b, uid).host, Some(host));
    uid
}

#[test]
fn returning_a_host_to_the_stack_trashes_its_program_by_game_rule() {
    let mut b = table();
    let prototype = live(&mut b, "working_prototype", "new");
    let cafe = install(&mut b, "paules_cafe", "");
    let program = hand(&mut b, "cleaver");
    act(&mut b, Runner);
    b.game.runner.clicks = 1;
    ability(&mut b, cafe, 0);
    identity::choose(&mut b, program);
    assert_eq!(piece(&b, program).host, Some(cafe));
    edit(&mut b, prototype).power = 5;
    act(&mut b, Corp);
    b.game.corp.clicks = 1;
    let mut explicit = b.reopen();
    explicit.game.manual_windows[Corp as usize] = true;
    assert_eq!(explicit.game.actions(), b.game.actions());
    for (mut board, review) in [(b, false), (explicit, true)] {
        ability(&mut board, prototype, 1);
        if review {
            select(&mut board, prototype, cafe);
        }
        assert_eq!(board.game.runner.deck[0].uid, cafe);
        assert!(has(&board.game.runner.discard, program));
        assert!(
            board
                .game
                .activity()
                .events
                .iter()
                .any(|e| matches!(e.fact,Occurrence::Trash{card,by:None,..} if card.uid==program))
        );
    }
}
