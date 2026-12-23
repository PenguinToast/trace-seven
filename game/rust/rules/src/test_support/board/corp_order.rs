//! Simultaneous Corp effects from tests/engine/corpOrder.test.ts.
use super::{
    Board,
    identity::{exact, identity, through, turn},
    roots::{answer, begin, edit, finish, has, live, piece, question, select, site, start, table},
};
use crate::{
    Action::{self, Answer, CorpChoice, Select},
    Side::{self, Corp, Runner},
    TriggerPlan::{Collect, Order},
    Uid,
    corp_extra::orders::Choice::MoveTo,
    view::view,
};
use serde_json::{Value, json};

fn frame(b: &Board, side: Side) -> Value {
    view(&b.game, side, &b.game.actions())
}

fn assets<const N: usize>(b: &mut Board, prints: [&str; N]) -> [Uid; N] {
    prints.map(|p| live(b, p, "new"))
}

#[test]
fn nico_and_otto_finish_together_without_an_order_prompt() {
    let mut b = table();
    let [nico, otto] = assets(&mut b, ["nico_campaign", "otto_campaign"]);
    edit(&mut b, nico).credits = 3;
    edit(&mut b, otto).credits = 2;
    let corp = &b.game.corp;
    let (credits, hand, top) = (corp.credits, corp.hand.len(), corp.deck[0].uid);
    start(&mut b);
    let corp = &b.game.corp;
    assert!(has(&corp.discard, nico) && has(&corp.discard, otto));
    assert!(has(&corp.hand, top));
    assert_eq!(corp.hand.len(), hand + 2); // Nico plus the mandatory draw.
    assert_eq!(corp.credits, credits + 5);
    assert_eq!(corp.clicks, 5);
}

#[test]
fn independent_campus_and_upgrade_choices_do_not_ask_for_order() {
    let mut b = table();
    let campus = identity(&mut b, "melies_u_only_the_brightest");
    let adrian = live(&mut b, "adrian_seis", "new");
    start(&mut b);
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    through(&mut manual, |b| !b.game.trigger_order().is_empty());
    assert_eq!(manual.game.trigger_order(), [campus, adrian]);
    for first in [campus, adrian] {
        let mut fork = manual.reopen();
        exact(&mut fork, Select(first));
        for source in [first, if first == campus { adrian } else { campus }] {
            question(&mut fork, source);
            if source == campus {
                fork.choose(|a| a["mode"] == "rd");
            } else {
                exact(&mut fork, CorpChoice(MoveTo("rd".into())));
            }
        }
        turn(&mut fork, Runner);
        assert_eq!(frame(&fork, Corp)["choices"][0]["server"], "rd");
        assert!(frame(&fork, Runner)["choices"].is_null());
        assert_eq!(site(&fork, adrian), "rd");
    }
    through(&mut b, |b| b.game.prompt.is_some());
    for _ in 0..2 {
        assert!(b.game.trigger_order().is_empty());
        let source = b.game.prompt.unwrap().source;
        if source == campus {
            b.choose(|a| a["mode"] == "rd");
        } else {
            assert_eq!(source, adrian);
            exact(&mut b, CorpChoice(MoveTo("rd".into())));
        }
    }
    turn(&mut b, Runner);
    assert_eq!(frame(&b, Corp)["choices"][0]["server"], "rd");
    assert_eq!(site(&b, adrian), "rd");
}

#[test]
fn moving_the_only_upgrade_first_removes_the_other_upgrades_destination() {
    for move_out_first in [true, false] {
        let mut b = table();
        let adrian = live(&mut b, "adrian_seis", "new");
        let origin = site(&b, adrian);
        let vovo = live(&mut b, "vovo_ozetti", "rd");
        start(&mut b);
        through(&mut b, |b| !b.game.trigger_order().is_empty());
        let first = if move_out_first { adrian } else { vovo };
        exact(&mut b, Select(first));
        for source in [first, if move_out_first { vovo } else { adrian }] {
            question(&mut b, source);
            if source == adrian {
                exact(&mut b, CorpChoice(MoveTo("hq".into())));
            } else {
                let enter = CorpChoice(MoveTo(origin.clone()));
                assert_eq!(b.game.actions().contains(&enter), !move_out_first);
                exact(&mut b, if move_out_first { Answer(false) } else { enter });
            }
        }
        turn(&mut b, Runner);
        assert_eq!(site(&b, adrian), "hq");
        assert_eq!(b.game.server(&origin).is_some(), !move_out_first);
        assert_eq!(site(&b, vovo), if move_out_first { "rd" } else { &origin });
    }
}

#[test]
fn crossing_bladderworts_damage_threshold_requires_a_choice() {
    for first in [None, Some("nico_campaign"), Some("bladderwort")] {
        let mut b = table();
        let [nico, bladderwort] = assets(&mut b, ["nico_campaign", "bladderwort"]);
        let before = b.game.runner.hand.len();
        let credits = if first.is_none() { 4 } else { 3 };
        b.game.corp.credits = credits;
        begin(&mut b);
        if let Some(print) = first {
            through(&mut b, |b| !b.game.trigger_order().is_empty());
            assert_eq!(b.game.trigger_order(), [nico, bladderwort]);
            b.card(print);
        }
        finish(&mut b);
        assert_eq!(
            b.game.runner.hand.len(),
            before - usize::from(first == Some("bladderwort"))
        );
        assert_eq!(b.game.corp.credits, credits + 4);
        assert_eq!(piece(&b, nico).credits, 6);
    }
}

#[test]
fn three_independent_csr_questions_follow_the_fixed_payout() {
    let mut b = table();
    let copies = assets(&mut b, ["csr_campaign"; 3]);
    live(&mut b, "refuge_campaign", "new");
    let (balance, hand) = (b.game.corp.credits, b.game.corp.hand.len());
    begin(&mut b);
    for (i, uid) in copies.into_iter().enumerate() {
        question(&mut b, uid);
        assert!(b.game.trigger_order().is_empty());
        assert_eq!(b.game.corp.credits, balance + 2);
        answer(&mut b, uid, i != 1);
    }
    finish(&mut b);
    assert_eq!(b.game.corp.hand.len(), hand + 3); // Two optional and one mandatory.
}

fn opening(b: &mut Board) {
    begin(b);
    through(b, |b| !b.game.trigger_order().is_empty());
    assert!(frame(b, Corp)["reaction"]["order"].is_object());
}

// Resolve the original card handles against a newly presented, reversed menu.
// The server signs each semantic action separately.
fn reordered<const N: usize>(b: &Board, cards: [String; N]) -> [Action; N] {
    let mut menu = b.game.actions();
    menu.reverse();
    let projected = view(&b.game, Corp, &menu);
    let rows = projected["actions"].as_array().unwrap();
    cards.map(|handle| {
        let i = rows.iter().position(|a| a["card"] == handle).unwrap();
        menu[i].clone()
    })
}

#[test]
fn collect_only_fixed_income_atomically_after_a_restart() {
    let mut b = table();
    let [nico, last, refuge, bladderwort, clearinghouse] = assets(
        &mut b,
        [
            "nico_campaign",
            "nico_campaign",
            "refuge_campaign",
            "bladderwort",
            "clearinghouse",
        ],
    );
    edit(&mut b, last).credits = 3;
    edit(&mut b, clearinghouse).advancement = 1;
    b.game.corp.credits = 3;
    opening(&mut b);
    let mut copy = b.reopen();
    let before = json!(b.game);
    let payouts = b
        .offers()
        .into_iter()
        .filter_map(|a| Some((a["card"].as_str()?.to_owned(), a["triggerIncome"].as_i64()?)))
        .collect::<Vec<_>>();
    assert_eq!(payouts, [(b.game.uid(nico), 3), (b.game.uid(refuge), 2)]);
    for other in [nico, last, bladderwort, clearinghouse] {
        assert!(
            b.game
                .apply_order(&[nico, other].map(Select), Collect)
                .is_err()
        );
        assert_eq!(json!(b.game), before);
    }
    let handles = [nico, refuge].map(|uid| b.game.uid(uid));
    b.game.begin_recording();
    copy.game.begin_recording();
    b.game
        .apply_order(&[nico, refuge].map(Select), Collect)
        .unwrap();
    copy.game
        .apply_order(&reordered(&copy, handles), Collect)
        .unwrap();
    b.compare(&copy);
    assert_eq!(b.game.activity(), copy.game.activity());
    assert_eq!(b.game.corp.credits, 8);
    assert!(b.game.corp.discard.is_empty());
    assert_eq!(b.game.trigger_order(), [last, bladderwort, clearinghouse]);
    assert_eq!(frame(&b, Runner)["actions"], json!([]));
}

#[test]
fn canceled_copy_order_preserves_the_question_and_learns_the_actual_finish() {
    let mut b = table();
    let [a, nico, c, portal] = assets(
        &mut b,
        [
            "csr_campaign",
            "nico_campaign",
            "csr_campaign",
            "public_health_portal",
        ],
    );
    opening(&mut b);
    let before = json!(b.game);
    for invalid in [vec![nico, c, portal], vec![nico, c, portal, nico]] {
        let plan = invalid.into_iter().map(Select).collect::<Vec<_>>();
        assert!(b.game.apply_order(&plan, Order).is_err());
        assert_eq!(json!(b.game), before);
    }
    let handles = [nico, c, portal, a].map(|uid| b.game.uid(uid));
    let plan = reordered(&b, handles);
    b.game.apply_order(&plan, Order).unwrap();
    let mut copy = b.reopen();
    let v = frame(&b, Corp);
    assert_eq!(v["focus"]["uid"], b.game.uid(c));
    assert_eq!(piece(&b, nico).credits, 6);
    let queued = v["reaction"]["queued"].as_array().unwrap();
    assert_eq!(
        queued.iter().map(|a| a["uid"].clone()).collect::<Vec<_>>(),
        [portal, a].map(|uid| json!(b.game.uid(uid)))
    );
    assert!(frame(&b, Runner)["reaction"].get("queued").is_none());
    assert!(b.game.cancel_order(Runner).is_err());
    for game in [&mut b.game, &mut copy.game] {
        game.cancel_order(Corp).unwrap();
    }
    b.compare(&copy);
    let after = frame(&b, Corp);
    assert!(v["promptMessage"].is_object());
    assert_eq!(after["promptMessage"], v["promptMessage"]);
    assert!(after["reaction"].get("queued").is_none());
    assert!(b.game.apply_order(&[Answer(false)], Order).is_err());
    answer(&mut b, c, false);
    assert_eq!(frame(&b, Corp)["reaction"]["ordering"], true);
    exact(&mut b, Select(a));
    answer(&mut b, a, false);
    through(&mut b, |b| !b.game.trigger_order().is_empty());
    let actual = [nico, c, a, portal].map(|uid| b.game.uid(uid));
    assert_eq!(
        frame(&b, Corp)["reaction"]["order"],
        json!({
            "previous":true,"cards":actual,
            "changed":[],"added":[],"missing":0
        })
    );
    assert!(frame(&b, Runner)["reaction"].get("order").is_none());
}

#[test]
fn trashing_a_queued_campaign_reopens_the_remaining_order_before_any_payout() {
    let mut b = table();
    let cards = assets(
        &mut b,
        [
            "svyatogor_excavator",
            "public_health_portal",
            "csr_campaign",
            "nico_campaign",
        ],
    );
    let [excavator, portal, csr, nico] = cards;
    opening(&mut b);
    let credits = b.game.corp.credits;
    b.game.apply_order(&cards.map(Select), Order).unwrap();
    assert_eq!(
        frame(&b, Corp)["reaction"]["queued"]
            .as_array()
            .unwrap()
            .len(),
        3
    );
    select(&mut b, excavator, nico);
    assert!(has(&b.game.corp.discard, nico));
    assert_eq!(b.game.corp.credits, credits + 3);
    let v = frame(&b, Corp);
    assert!(v["reaction"].get("queued").is_none());
    assert_eq!(
        v["reaction"]["order"]["cards"],
        json!([b.game.uid(portal), b.game.uid(csr)])
    );
}

#[test]
fn the_archives_credit_and_power_counter_resolve_in_either_order() {
    let mut b = table();
    let id = identity(&mut b, "jinteki_restoring_humanity");
    let asset = live(&mut b, "phat_gioan_baotixita", "new");
    let hidden = super::roots::archived(&mut b, "hedge_fund");
    edit(&mut b, hidden).faceup = false;
    start(&mut b);
    through(&mut b, |b| b.game.actions().contains(&Action::EndTurn));
    let before = b.game.corp.credits;
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    through(&mut manual, |b| !b.game.trigger_order().is_empty());
    assert_eq!(manual.game.trigger_order(), [id, asset]);
    assert_eq!(manual.game.corp.credits, before);
    assert_eq!(piece(&manual, asset).power, 0);

    // Smart must reach the Runner without an ordering prompt. A player
    // opening that prompt manually can still resolve either ability first.
    turn(&mut b, Runner);
    assert_eq!(b.game.corp.credits, before + 1);
    assert_eq!(piece(&b, asset).power, 1);
    for first in [asset, id] {
        let mut branch = manual.reopen();
        exact(&mut branch, Select(first));
        turn(&mut branch, Runner);
        assert_eq!(branch.game.corp.credits, b.game.corp.credits);
        assert_eq!(piece(&branch, asset).power, piece(&b, asset).power);
        assert!(!piece(&branch, hidden).faceup);
    }
}

#[test]
fn facedown_archives_and_an_upgrade_share_the_corp_end_window() {
    let mut b = table();
    let id = identity(&mut b, "jinteki_restoring_humanity");
    let moving = live(&mut b, "adrian_seis", "new");
    let hidden = super::roots::archived(&mut b, "hedge_fund");
    edit(&mut b, hidden).faceup = false;
    start(&mut b);
    b.game.manual_windows[Corp as usize] = true;
    through(&mut b, |b| !b.game.trigger_order().is_empty());
    assert_eq!(b.game.trigger_order(), [id, moving]);
    let before = b.game.corp.credits;
    for first in [moving, id] {
        let mut fork = b.reopen();
        exact(&mut fork, Select(first));
        question(&mut fork, moving);
        assert_eq!(fork.game.corp.credits, before + i16::from(first == id));
        fork = fork.reopen();
        exact(&mut fork, CorpChoice(MoveTo("hq".into())));
        turn(&mut fork, Runner);
        assert_eq!(site(&fork, moving), "hq");
        assert_eq!(fork.game.corp.credits, before + 1);
    }
}

#[test]
fn an_access_trash_may_award_points_before_or_after_the_identity_trace_offer() {
    let mut b = table();
    let id = identity(&mut b, "nbn_controlling_the_message");
    let executive = super::roots::install(&mut b, "victoria_jenkins", "new");
    super::roots::runner(&mut b);
    b.game.trash_accessed(executive).unwrap();
    b.game.settle().unwrap();
    assert_eq!(b.game.trigger_order(), [executive, id]);
    for first in [executive, id] {
        let mut fork = b.reopen();
        fork.game.apply(Select(first)).unwrap();
        assert_eq!(
            fork.game.runner.points,
            if first == executive { 2 } else { 0 }
        );
        let mut answer = fork.reopen();
        answer.game.apply(Answer(false)).unwrap();
        assert_eq!(answer.game.runner.points, 2);
        assert!(has(&answer.game.runner.scored, executive));
    }
}

#[test]
fn the_corp_end_window_includes_discard_requirements_before_either_effect_runs() {
    let mut b = table();
    let id = identity(&mut b, "pt_untaian_lifes_building_blocks");
    let moving = live(&mut b, "adrian_seis", "new");
    let ice = super::roots::install(&mut b, "ice_wall", "hq");
    start(&mut b);
    b.game.corp.hand.truncate(3);
    let mut manual = b.reopen();
    manual.game.manual_windows[Corp as usize] = true;
    through(&mut manual, |b| !b.game.trigger_order().is_empty());
    assert_eq!(manual.game.trigger_order(), [id, moving]);
    let credits = manual.game.corp.credits;
    for first in [id, moving] {
        let mut fork = manual.reopen();
        exact(&mut fork, Select(first));
        if first == moving {
            question(&mut fork, moving);
            exact(&mut fork, CorpChoice(MoveTo("rd".into())));
        }
        question(&mut fork, id);
        assert_eq!(fork.game.corp.credits, credits);
        assert_eq!(piece(&fork, ice).advancement, 0);
        exact(&mut fork, Select(ice));
        assert_eq!(piece(&fork, ice).advancement, 1);
        assert_eq!(fork.game.corp.credits, credits - 1);
        if first == id {
            question(&mut fork, moving);
            exact(&mut fork, CorpChoice(MoveTo("rd".into())));
        }
        assert_eq!(site(&fork, moving), "rd");
    }

    // Moving a rezzed upgrade cannot change the set of unrezzed
    // advancement targets. Smart can omit the order, but neither choice.
    through(&mut b, |b| b.game.prompt.is_some());
    assert!(b.game.trigger_order().is_empty());
    question(&mut b, id);
    for accept in [false, true] {
        let mut fork = b.reopen();
        exact(&mut fork, if accept { Select(ice) } else { Answer(false) });
        assert_eq!(piece(&fork, ice).advancement, i16::from(accept));
        assert_eq!(fork.game.corp.credits, credits - i16::from(accept));
        question(&mut fork, moving);
        exact(&mut fork, CorpChoice(MoveTo("rd".into())));
        assert_eq!(site(&fork, moving), "rd");
    }
}

#[test]
fn no_free_install_prompt_when_the_only_remaining_card_is_an_operation() {
    let mut b = table();
    let id = identity(&mut b, "a_teia_ip_recovery");
    start(&mut b);
    let operation = super::identity::hand(&mut b, "hedge_fund");
    b.game.corp.hand.retain(|p| p.uid == operation);
    super::roots::install(&mut b, "project_yagi_uda", "new");
    assert!(b.game.prompt.is_none());
    assert_eq!(piece(&b, id).used, Some(b.game.serial));
    super::identity::hand(&mut b, "nico_campaign");
    super::roots::install(&mut b, "ice_wall", "new");
    assert!(b.game.prompt.is_none());
}

#[test]
fn creating_a_remote_binds_all_install_reactions_to_the_same_unrezzed_copy() {
    let mut b = table();
    let turtle = live(&mut b, "turtlebacks", "new");
    let id = identity(&mut b, "near_earth_hub_broadcast_center");
    start(&mut b);
    let before = (b.game.corp.hand.len(), b.game.corp.credits);
    let installed = super::roots::install(&mut b, "disposable_hq", "new");
    assert_eq!(b.game.trigger_order(), [id, turtle]);
    assert!(b.game.public_piece(installed).is_none());
    for first in [turtle, id] {
        let mut fork = b.reopen();
        assert_eq!(fork.game.order_subject(&Select(first)), Some(installed));
        assert!(fork.game.ordered_trigger_subject(&Select(first)).is_none());
        assert!(
            frame(&fork, Runner)["actions"]
                .as_array()
                .is_none_or(Vec::is_empty)
        );
        exact(&mut fork, Select(first));
        assert_eq!(fork.game.corp.hand.len(), before.0 + 1);
        assert_eq!(fork.game.corp.credits, before.1 + 1);
        super::roots::install(&mut fork, "ice_wall", "new");
        assert!(fork.game.trigger_order().is_empty());
        assert_eq!(fork.game.corp.hand.len(), before.0 + 1);
        assert_eq!(fork.game.corp.credits, before.1 + 2);
    }
}

#[test]
fn trash_order_remembers_whether_the_departing_source_was_rezzed() {
    for (rezzed, accessed) in [(false, true), (true, true), (false, false)] {
        let mut b = table();
        let id = identity(&mut b, "epiphany_analytica_nations_undivided");
        let plaza = if rezzed {
            live(&mut b, "public_access_plaza", "new")
        } else {
            super::roots::install(&mut b, "public_access_plaza", "new")
        };
        super::roots::runner(&mut b);
        b.game.runner.points = 2;
        if accessed {
            b.game.trash_accessed(plaza).unwrap();
        } else {
            b.game.trash_installed(Some(Runner), plaza).unwrap();
        }
        b.game.settle().unwrap();
        assert_eq!(b.game.trigger_order(), [plaza, id]);
        for first in [plaza, id] {
            let mut fork = b.reopen();
            assert_eq!(
                fork.game.order_subject(&Select(first)),
                (accessed || rezzed).then_some(plaza),
            );
            exact(&mut fork, Select(first));
            assert_eq!(fork.game.runner.tags, u16::from(rezzed));
            assert_eq!(fork.game.corp.identity.power, 1);
        }
    }
}
