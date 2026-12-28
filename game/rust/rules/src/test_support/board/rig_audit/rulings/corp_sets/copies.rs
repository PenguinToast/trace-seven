use super::*;
use crate::corp_extra::orders::Choice::SkipWindow;

#[track_caller]
fn repeated(b: &mut Board, accept: bool) {
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    assert_eq!(b.game.actions(), manual.game.actions());
    assert!(manual.game.actions().contains(&Action::Answer(false)));
    assert!(
        manual
            .game
            .automation()
            .useful_offer(&Action::Answer(false))
    );
    let menu = b
        .game
        .actions()
        .into_iter()
        .filter(|a| b.game.automation().useful_offer(a))
        .collect::<Vec<_>>();
    assert!(
        matches!(
            &menu[..],
            [Action::Answer(true), Action::CorpChoice(SkipWindow { .. })]
        ),
        "{menu:?}"
    );
    exact(b, menu[usize::from(!accept)].clone());
}

fn pair(b: &mut Board, name: &str) -> [Uid; 2] {
    [0, 1].map(|_| agenda_counters(b, name, 1))
}
fn joint_offer(b: &Board) -> bool {
    b.game
        .actions()
        .iter()
        .any(|a| matches!(a, Action::CorpChoice(SkipWindow { .. })))
}

// corpCopies:11
#[test]
fn a_joint_divested_decline_covers_only_that_theft_and_the_next_can_restore_the_second_stolen_card()
{
    let mut b = table();
    let first = award(&mut b, "divested_trust", &[]);
    let second = award(&mut b, "divested_trust", &[]);
    let before = b.game.corp.credits;
    action(&mut b, Runner);
    let mut taken = vec![];
    for accept in [false, true] {
        let current = discard(&mut b, "offworld_office");
        run::breach_server(&mut b.game, Central::Archives, false).unwrap();
        settle(&mut b);
        until(&mut b, &[Access("steal")], joint_offer);
        repeated(&mut b, accept);
        assert!(!joint_offer(&b));
        complete(&mut b, &[]);
        if !accept {
            taken.push(current);
            assert_eq!(
                b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
                [first, second]
            );
        } else {
            assert_eq!(
                b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
                [second]
            );
            assert!(has(&b.game.corp.hand, current));
            assert_eq!(b.game.corp.credits, before + 5);
        }
        assert_eq!(
            b.game
                .runner
                .scored
                .iter()
                .map(|p| p.uid)
                .collect::<Vec<_>>(),
            taken
        );
    }
}

// corpCopies:36
#[test]
fn run_start_groups_only_equal_agenda_copies_and_only_for_the_acting_corp() {
    for extra in [0, 1] {
        let mut b = fixture(Runner);
        let [first, second] = pair(&mut b, "lightning_laboratory");
        edit(&mut b, second).agenda += extra;
        agenda_counters(&mut b, "stegodon_mk_iv", 0);
        live(&mut b, "palisade", "rd");
        install(&mut b, "tithe", "hq");
        action(&mut b, Runner);
        b.run("hq");
        until(&mut b, &[], |b| {
            b.game.side == Corp && b.offers().iter().any(|a| a.get("trigger").is_some())
        });
        let actions = b.game.actions();
        assert_eq!(
            b.offers()
                .iter()
                .filter(|a| a.get("trigger").is_some())
                .count(),
            3
        );
        let corp = crate::view::view(&b.game, Corp, &actions);
        if extra == 0 {
            assert_eq!(
                corp["interchangeable"],
                serde_json::json!([[b.game.uid(first), b.game.uid(second)]])
            );
        } else {
            assert!(corp.get("interchangeable").is_none());
        }
        assert!(
            crate::view::view(&b.game, Runner, &actions)
                .get("interchangeable")
                .is_none()
        );
    }
}

// corpCopies:54
#[test]
fn different_remotes_preserve_the_corps_choice_of_which_nihilo_expires_first() {
    let mut b = table();
    let first = live(&mut b, "nihilo_agent", "new");
    let second = live(&mut b, "nihilo_agent", "new");
    for uid in [first, second] {
        edit(&mut b, uid).power = 1
    }
    end(&mut b);
    until(&mut b, &[], |b| offered(b, second).is_some());
    assert!(offered(&b, first).is_some());
    take(&mut b, second);
    complete(&mut b, &[]);
    assert_eq!(
        b.game
            .corp
            .discard
            .iter()
            .map(|p| p.uid)
            .collect::<Vec<_>>(),
        [second, first]
    );
}

// corpCopies:69
#[test]
fn perfect_recall_groups_the_two_rezzed_copies_and_keeps_the_unrezzed_one_private_and_inactive() {
    let mut b = table();
    let card = agenda(&mut b, "offworld_office", "new");
    let server = site(&b, card);
    agenda_counters(&mut b, "salvo_testing", 0);
    let first = live(&mut b, "perfect_recall", &server);
    let second = live(&mut b, "perfect_recall", &server);
    let hidden = install(&mut b, "perfect_recall", &server);
    exact(&mut b, Action::Score(card));
    take(&mut b, card);
    let menu = b.game.actions();
    let corp = crate::view::view(&b.game, Corp, &menu);
    assert_eq!(
        corp["interchangeable"],
        serde_json::json!([[b.game.uid(first), b.game.uid(second)]])
    );
    let runner = crate::view::view(&b.game, Runner, &menu);
    assert!(runner.get("interchangeable").is_none());
    let slot = runner["servers"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["root"].as_array().unwrap())
        .find(|p| p["uid"] == b.game.uid(hidden))
        .unwrap();
    assert!(slot.get("id").is_none());
    take(&mut b, second);
    take(&mut b, first);
    assert_eq!(piece(&b, first).power, 2);
    assert_eq!(piece(&b, second).power, 2);
    assert_eq!(piece(&b, hidden).power, 0);
}

// corpCopies:90
#[test]
fn two_salvos_can_skip_both_or_use_one_or_both_core_damage_triggers() {
    for damage in [0, 1, 2] {
        let mut b = table();
        grip(&mut b, "sure_gamble", 2);
        b.game.goal = 7;
        award(&mut b, "salvo_testing", &[Branch(false)]);
        let second = agenda(&mut b, "salvo_testing", "new");
        b.present();
        exact(&mut b, Action::Score(second));
        repeated(&mut b, damage > 0);
        if damage > 0 {
            assert_eq!(
                b.game.actions(),
                [Action::Answer(true), Action::Answer(false)]
            );
            exact(&mut b, Action::Answer(damage == 2));
        }
        assert_eq!(b.game.phase, Phase::Action);
        assert_eq!(b.game.corp.points, 6);
        assert_eq!(b.game.runner.core, damage);
    }
}

// corpCopies:108
#[test]
fn one_decline_preserves_both_agenda_counters_at_run_start_and_end_turn() {
    for name in [
        "lightning_laboratory",
        "project_ingatan",
        "sericulture_expansion",
        "embedded_reporting",
        "off_the_books",
    ] {
        let mut b = table();
        let ids = pair(&mut b, name);
        install(&mut b, "tithe", "hq");
        discard(&mut b, "palisade");
        if name == "lightning_laboratory" {
            action(&mut b, Runner);
            b.run("hq");
        } else {
            end(&mut b);
        }
        until(&mut b, &[], joint_offer);
        repeated(&mut b, false);
        assert!(!joint_offer(&b));
        assert_eq!(ids.map(|id| piece(&b, id).agenda), [1, 1]);
    }
}

// corpCopies:127
#[test]
fn spending_one_dividend_then_selecting_an_ice_reoffers_a_joint_decline_for_the_other_two() {
    let mut b = table();
    let ids = [0, 1, 2].map(|_| agenda_counters(&mut b, "sericulture_expansion", 1));
    let target = install(&mut b, "tithe", "hq");
    install(&mut b, "palisade", "rd");
    end(&mut b);
    until(&mut b, &[], joint_offer);
    let menu = b.game.actions();
    let corp = crate::view::view(&b.game, Corp, &menu);
    assert_eq!(corp["reaction"]["source"], "sericulture_expansion");
    assert_eq!(
        corp["reaction"]["pending"],
        serde_json::json!(["sericulture_expansion", "sericulture_expansion"])
    );
    let runner = crate::view::view(&b.game, Runner, &menu);
    assert!(runner["reaction"]["pending"].is_null());
    repeated(&mut b, true);
    let selecting = crate::view::view(&b.game, Corp, &b.game.actions());
    assert!(selecting["reaction"]["pending"].is_null());
    take(&mut b, target);
    let next = crate::view::view(&b.game, Corp, &b.game.actions());
    assert_eq!(
        next["reaction"]["pending"],
        serde_json::json!(["sericulture_expansion"])
    );
    repeated(&mut b, false);
    assert!(!joint_offer(&b));
    assert_eq!(piece(&b, target).advancement, 2);
    assert_eq!(ids.map(|id| piece(&b, id).agenda), [0, 1, 1]);
}
