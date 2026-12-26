use super::*;
use crate::{
    Side::Runner,
    id,
    test_support::{install, restore, table},
};
use trace7_cards::orders::modes::ModeId;

#[test]
fn split_rez_discount_cannot_pay_the_per_subroutine_fee() {
    for (allowance, paid) in [(3, 1), (2, 1), (1, 1), (0, 2)] {
        let mut g = table();
        install(&mut g, "hernando_cortez");
        let ice = install(&mut g, "ice_wall");
        g.piece_mut(ice).unwrap().rezzed = false;
        g.corp.credits = 10;
        install::rez(&mut g, ice, allowance, None).unwrap();
        assert!(g.piece(ice).unwrap().rezzed);
        assert_eq!(g.corp.credits, 10 - paid);
    }
}

#[test]
fn forfeit_applies_only_to_the_remaining_rez_cost_after_a_split() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    install(&mut g, "hernando_cortez");
    let ice = install(&mut g, "biawak");
    g.piece_mut(ice).unwrap().rezzed = false;
    let mut agenda = g.corp.deck.pop().unwrap();
    agenda.id = id("offworld_office").unwrap();
    agenda.faceup = true;
    let chosen = agenda.uid;
    g.corp.scored.push(agenda);
    g.corp.points = 2;
    g.corp.credits = 10;
    install::rez(&mut g, ice, 5, None).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(chosen)]);
    g.apply(Action::Select(chosen)).unwrap();
    assert!(g.piece(ice).unwrap().rezzed);
    assert_eq!((g.corp.credits, g.corp.points), (7, 0));
}

fn play(g: &mut Game, name: &str) -> Uid {
    g.side = Corp;
    g.active = Corp;
    let mut card = g.corp.hand.pop().unwrap();
    card.id = id(name).unwrap();
    let uid = card.uid;
    g.play_card(card).unwrap();
    g.settle().unwrap();
    uid
}

#[test]
fn price_is_set_by_runner_and_can_be_declined_or_pay_for_a_private_search() {
    let mut g = table();
    g.corp.credits = 2;
    g.runner.credits = 1;
    play(&mut g, "reboot_rate_hike");
    assert_eq!(g.side, Runner);
    let price = |n| Action::CorpChoice(Choice::Amount(n));
    assert_eq!(g.actions(), (0..=3).map(price).collect::<Vec<_>>());
    let mut denied = restore(&g);
    denied.apply(price(3)).unwrap();
    assert_eq!((denied.corp.credits, denied.runner.credits), (2, 0));
    assert!(denied.prompt.is_none());

    for n in [0, 2] {
        let mut offer = restore(&g);
        offer.apply(price(n)).unwrap();
        assert_eq!(offer.side, Corp);
        let mut decline = restore(&offer);
        decline.apply(Action::Answer(false)).unwrap();
        assert_eq!(decline.corp.credits, 2);
        assert_eq!(decline.runner.credits, (1 - n).max(0));
        assert!(decline.prompt.is_none());
        let mut paid = restore(&offer);
        paid.apply(Action::Answer(true)).unwrap();
        assert_eq!(paid.corp.credits, 2 - n);
        assert_eq!(paid.runner.credits, 1);
        let target = paid.corp.deck[0].uid;
        let mut search = restore(&paid);
        assert!(!search.actions().contains(&Action::Answer(false)));
        search.apply(Action::Select(target)).unwrap();
        assert!(search.corp.hand.iter().any(|p| p.uid == target));
        assert!(search.revealed.is_empty());
    }
}

#[test]
fn scoring_uses_all_placements_even_if_the_runner_cannot_cover_the_loss() {
    let mut g = table();
    let agenda = install(&mut g, "false_lead");
    g.piece_mut(agenda).unwrap().advancement = 5;
    g.runner.credits = 2;
    let current = play(&mut g, "reboot_double_down");
    let before = g.corp.credits;
    g.award(agenda, Corp).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.credits, before + 5);
    assert_eq!(g.runner.credits, 0);
    assert!(g.corp.discard.iter().any(|p| p.uid == current));
    assert!(g.current(Corp).is_none());
}

#[test]
fn random_trash_requires_an_actual_card_and_is_the_runners_decision() {
    let mut g = table();
    let before = g.corp.clicks;
    let cards = g.runner.hand.len();
    play(&mut g, "o_shortage");
    assert_eq!(g.side, Runner);
    let mut decline = restore(&g);
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(decline.corp.clicks, before + 2);
    assert_eq!(decline.runner.hand.len(), cards);
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.corp.clicks, before);
    assert_eq!(g.runner.hand.len(), cards - 1);

    let mut empty = table();
    empty.runner.deck.append(&mut empty.runner.hand);
    play(&mut empty, "reboot_o_shortage");
    assert!(empty.prompt.is_none());
    assert_eq!(empty.corp.clicks, before + 2);
}

#[test]
fn memory_loss_follows_restricted_capacity_then_expires_at_turn_change() {
    let mut g = table();
    let virus = install(&mut g, "memstrips");
    install(&mut g, "deep_red");
    g.runner.tags = 1;
    play(&mut g, "bad_times");
    assert_eq!(g.side, Runner);
    assert_eq!(g.actions().len(), 6);
    let mut g = restore(&g);
    g.apply(Action::CorpChoice(Choice::Memory {
        virus: 1,
        chess: 1,
        utility: 0,
    }))
    .unwrap();
    assert_eq!(crate::runner::max_memory(&g), 4);
    assert_eq!(crate::runner::unused_memory(&g), 8);
    g.trash(virus).unwrap();
    assert_eq!(crate::runner::max_memory(&g), 3);
    assert_eq!(crate::runner::unused_memory(&g), 5);
    g.begin_turn(Runner).unwrap();
    assert_eq!(crate::runner::max_memory(&g), 4);
    assert_eq!(crate::runner::unused_memory(&g), 7);
}

#[test]
fn scoring_older_requires_an_earlier_install_but_can_be_advanced_this_turn() {
    let mut g = table();
    let rule = definition(id("myoshu").unwrap()).unwrap();
    for age in [0, 1] {
        let agenda = install(&mut g, "false_lead");
        let serial = g.serial;
        let p = g.piece_mut(agenda).unwrap();
        p.installed = serial - age;
        p.advanced = serial;
        g.award(agenda, Corp).unwrap();
        g.settle().unwrap();
        assert_eq!(g.unmet_requirement(rule).is_none(), age == 1);
    }
    let before = g.corp.points;
    let source = play(&mut g, "myoshu");
    assert!(g.corp.scored.iter().any(|p| p.uid == source));
    assert_eq!(g.corp.points, before + 2);
}

#[test]
fn reinstall_uses_the_same_copy_then_offers_a_different_mode() {
    let mut g = table();
    g.corp.credits = 1;
    let ice = install(&mut g, "ice_wall");
    let virus = install(&mut g, "leech");
    g.piece_mut(virus).unwrap().virus = 2;
    play(&mut g, "reboot_mise_en_place");
    let mode = |i| Action::CorpChoice(Choice::Mode(i));
    g.apply(mode(ModeId::Reinstall)).unwrap();
    g.apply(Action::Select(ice)).unwrap();
    let mut g = restore(&g);
    g.apply(Action::Install {
        uid: ice,
        server: Some("rd".into()),
        cost: 0,
    })
    .unwrap();
    assert!(
        g.server("rd")
            .unwrap()
            .ice
            .iter()
            .any(|p| p.uid == ice && p.rezzed)
    );
    assert!(!g.actions().contains(&mode(ModeId::Reinstall)));
    g.apply(mode(ModeId::Purge)).unwrap();
    assert_eq!(g.piece(virus).unwrap().virus, 0);
    assert_eq!(g.corp.credits, 0);
}
