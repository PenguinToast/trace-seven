//! Score costs and subroutines can offer the Corp cards from opposite
//! boards. The same trash instruction should keep valuable friendly cards
//! and deny the Runner the most useful target.
use super::office::Office;
use trace7_rules::{
    Action,
    Side::{Corp, Runner},
    id,
    run::Choice,
};

#[test]
fn a_fired_trash_instruction_chooses_the_breaker_from_the_rig() {
    let mut t = Office::new();
    t.live("event_horizon", "hq");
    t.rig("leech");
    t.rig("fermenter");
    let breaker = t.rig("abaasy");
    t.game.active = Runner;
    t.game.side = Runner;
    t.game.runner.credits = 0;
    t.apply(Action::Run("hq".into()));
    for _ in 0..24 {
        let menu = t.game.actions();
        if menu.contains(&Action::Select(breaker)) {
            assert_eq!(t.game.side, Corp);
            let v = t.observe();
            assert_eq!(v.offers.len(), 3);
            assert!(v.offers.iter().all(|o| o.pick_purpose == Some("trash")));
            let answer = t.step();
            assert_eq!(answer.id, id("abaasy").ok());
            assert!(t.game.runner.discard.iter().any(|p| p.uid == breaker));
            return;
        }
        let next = menu
            .iter()
            .find(|a| matches!(a, Action::Encounter(Choice::Resolve(_))))
            .or_else(|| menu.iter().find(|a| matches!(a, Action::Continue)))
            .unwrap_or_else(|| panic!("unexpected menu {menu:?}"));
        t.apply(next.clone());
    }
    panic!("ice failed to fire");
}

#[test]
fn a_score_spends_the_expendable_installed_copy_and_offers_the_search_once() {
    let mut t = Office::new();
    t.identity("ob_superheavy_logistics_extract_export_excel");
    let gate = t.live("event_horizon", "hq");
    let asset = t.live("spin_doctor", "new");
    let prize = t.put("azef_protocol", "new");
    t.game.piece_mut(prize).unwrap().advancement = 3;
    t.add("sure_gamble");
    t.add("sure_gamble");
    t.apply(Action::Score(prize));
    let cost = t.step();
    assert_eq!(cost.pick_purpose, Some("trash"));
    assert_eq!(cost.id, id("spin_doctor").ok());
    assert!(t.game.corp.discard.iter().any(|p| p.uid == asset));
    assert_eq!(t.site(gate), "hq");
    assert_eq!(t.step().answer, Some(true));
    assert_eq!(t.game.corp.identity.used, Some(t.game.serial));
}

#[test]
fn take_the_first_rd_trash_reward_without_exposing_a_prize_or_emptying_the_pile() {
    for (top, used, last, trashed) in [
        ("pharos", false, false, true),
        ("pharos", true, false, false),
        ("pharos", false, true, false),
        ("offworld_office", false, false, false),
    ] {
        let mut t = Office::standard();
        t.identity("nuvem_sa_law_of_the_land");
        if used {
            t.game.corp.identity.used = Some(t.game.serial);
        }
        if last {
            t.game.corp.deck.clear();
        }
        let uid = t.top(top);
        t.game.corp.credits = 5;
        t.add("hedge_fund");
        t.choose(|a| a.kind == "play" && a.id == id("hedge_fund").ok());
        t.settle();
        assert_eq!(
            t.game.corp.discard.iter().any(|p| p.uid == uid),
            trashed,
            "{top}"
        );
        assert_eq!(t.game.corp.credits, if trashed { 11 } else { 9 });
    }
}
