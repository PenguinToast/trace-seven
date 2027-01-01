//! tests/engine/outcomesCorpUpgrades.test.ts
use super::super::roots::{self, activate, answer, through};
use super::*;
use crate::{Event, corp_extra::orders::Choice as Order};

fn fixture(seat: Side) -> Board {
    let mut b = roots::table();
    b.game.phase = Phase::Action;
    b.game.active = seat;
    b.game.side = seat;
    b.game.player_mut(seat).clicks = 3;
    b
}

#[test]
fn three_sysops_relocate_without_installing_and_advance_and_discount_the_same_ice() {
    let mut b = fixture(Corp);
    let ice = install(&mut b, "palisade", "rd");
    let movers = ["adrian_seis", "isaac_liberdade", "vovo_ozetti"].map(|p| live(&mut b, p, "hq"));
    let before = run::strength(&b.game, ice).unwrap();
    b.game.trigger_rezzed_roots(Event::TurnEnded).unwrap();
    b.game.settle().unwrap();
    resolve(&mut b, |b, menu| {
        let rd = CorpChoice(Order::MoveTo("rd".into()));
        menu.iter()
            .find(|a| **a == rd || **a == Select(ice) || b.game.ordered_instruction(a).is_some())
            .cloned()
    });
    for uid in movers {
        assert_eq!(site(&b, uid), "rd");
        assert!(piece(&b, uid).rezzed);
    }
    assert!(!b.game.this_turn.installed_roots.iter().any(|s| s == "rd"));
    assert_eq!(piece(&b, ice).advancement, 1);
    let price = b.game.discounted_rez_cost(piece(&b, ice), 0).unwrap();
    b.game.rez(ice, price).unwrap();
    b.game.settle().unwrap();
    assert_eq!(run::strength(&b.game, ice), Some(before + 2));
    assert_eq!(b.game.corp.credits, 4);
}

fn next_turn(b: &mut Board, seat: Side) {
    b.game.begin_turn(seat).unwrap();
    b.game.settle().unwrap();
    through(b, |b| b.game.phase == Phase::Action);
}

#[test]
fn cold_site_charges_both_tolls_only_before_the_run_and_resets_on_corp_turn() {
    let mut b = fixture(Corp);
    let root = live(&mut b, "cold_site_server", "archives");
    b.game.corp.clicks = 2;
    for _ in 0..2 {
        through(&mut b, |b| {
            b.game
                .actions()
                .iter()
                .any(|a| matches!(a, Ability { uid, .. } if *uid == root))
        });
        activate(&mut b, root);
    }
    assert_eq!(b.game.corp.clicks, 0);
    next_turn(&mut b, Runner);
    for (site, n) in [("archives", 2), ("hq", 0)] {
        let price = fees::quote(&b.game, b.game.server(site).unwrap());
        assert_eq!((price.credits, i16::from(price.clicks)), (n, n));
    }
    b.game.runner.clicks = 1;
    assert!(run::start(&mut b.game, "archives", None, trace7_cards::Run::ANY).is_err());
    assert!(b.game.this_turn.ran.is_empty());
    assert_eq!((b.game.runner.clicks, b.game.runner.credits), (1, 5));
    b.game.runner.clicks = 2;
    start(&mut b, "archives");
    finish(&mut b);
    assert_eq!((b.game.runner.clicks, b.game.runner.credits), (0, 3));
    next_turn(&mut b, Corp);
    assert_eq!(piece(&b, root).power, 0);
    assert_eq!(piece(&b, root).counter(crate::CounterKind::Power), Some(0));
    assert!(fees::quote(&b.game, b.game.server("archives").unwrap()).free());
}

#[test]
fn mavirus_can_purge_in_rd_but_only_the_rezzed_copy_deals_damage_on_decline() {
    let mut b = fixture(Runner);
    let virus = install(&mut b, "pelangi", "");
    let trap = top(&mut b, "mavirus");
    assert!(piece(&b, virus).virus > 0);
    run::breach_server(&mut b.game, trace7_cards::Central::Rd, true).unwrap();
    b.game.settle().unwrap();
    answer(&mut b, trap, true);
    finish(&mut b);
    assert_eq!(piece(&b, virus).virus, 0);
    assert_eq!(b.game.runner.hand.len(), 5);
    b.game.piece_mut(virus).unwrap().virus = 2;
    let root = live(&mut b, "mavirus", "rd");
    run::access_root(&mut b.game, root).unwrap();
    b.game.settle().unwrap();
    answer(&mut b, root, false);
    finish(&mut b);
    assert_eq!(piece(&b, virus).virus, 2);
    assert_eq!(b.game.runner.hand.len(), 4);
}

#[test]
fn red_room_charges_once_per_turn_while_recall_charges_for_each_hq_theft() {
    let mut b = fixture(Corp);
    let room = live(&mut b, "the_red_room", "rd");
    let recall = live(&mut b, "perfect_recall", "hq");
    let score = super::super::identity::agenda(&mut b, "greenmail", "new");
    through(&mut b, |b| b.game.actions().contains(&Score(score)));
    take(&mut b, Score(score));
    let order = |b: &Board, menu: &[Action]| {
        menu.iter()
            .find(|a| b.game.ordered_instruction(a).is_some())
            .cloned()
    };
    resolve(&mut b, order);
    assert_eq!((piece(&b, room).power, piece(&b, recall).power), (1, 1));
    next_turn(&mut b, Runner);
    for _ in 0..2 {
        let stolen = hand(&mut b, "greenmail");
        run::breach_hq_first(&mut b.game, stolen).unwrap();
        b.game.settle().unwrap();
        resolve(&mut b, order);
        assert!(has(&b.game.runner.scored, stolen));
    }
    assert_eq!((piece(&b, room).power, piece(&b, recall).power), (2, 3));
    let mut same = b.reopen();
    start(&mut same, "rd");
    for _ in 0..12 {
        if same.game.side == Corp
            && same.game.run.as_ref().unwrap().phase == run::Window::ApproachServer
        {
            break;
        }
        explicit(&mut same, Continue);
    }
    assert_eq!(same.game.side, Corp);
    assert_eq!(
        same.game.run.as_ref().unwrap().phase,
        run::Window::ApproachServer
    );
    assert!(
        !same
            .game
            .actions()
            .iter()
            .any(|a| matches!(a, Ability { uid, .. } if *uid == room))
    );
    start(&mut b, "hq");
    paid_during_run(&mut b, room);
    finish(&mut b);
    assert_eq!(piece(&b, room).power, 1);
    assert!(b.game.run.is_none());
    assert!(!success(&b, "hq"));
}

#[test]
fn stealing_a_set_aside_agenda_fires_only_rd_listeners_and_preserves_the_origin() {
    let servers = ["rd", "hq"].map(|id| {
        serde_json::json!({"id":id,"root":[{"id":"perfect_recall","rezzed":true,"counters":{"power":1}}]})
    });
    let mut b = Board::open(serde_json::json!({
        "id":"aside","target":{"kind":"steal","server":"rd","count":2},
        "side":"runner","clicks":4,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":5,"deck":["project_atlas","hedge_fund"]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":5,"hand":["deep_dive"],"deck":["diesel"]},
        "servers":servers
    }));
    b.until_action();
    let [rd, hq] = ["rd", "hq"].map(|id| b.game.server(id).unwrap().root[0].uid);
    let agenda = b.game.corp.deck[0].uid;
    let source = b.game.runner.hand[0].uid;
    run::aside::set_aside(&mut b.game, source, 1, false).unwrap();
    b.game.settle().unwrap();
    take(&mut b, Select(agenda));
    take(&mut b, Encounter(Run::Steal));
    assert!(b.game.activity().events.iter().any(|e| matches!(
        &e.fact,
        crate::Occurrence::Scored { side: Runner, from, card, .. }
            if card.uid == agenda && from.origin(Corp) == Some("rd")
    )));
    finish(&mut b);
    assert_eq!(piece(&b, rd).power, 2);
    assert_eq!(piece(&b, hq).power, 1);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.objective.as_ref().unwrap().progress(Runner), Some(1));
}
