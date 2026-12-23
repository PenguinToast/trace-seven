//! tests/engine/outcomesIdentities.test.ts. The public identity action
//! survives a change of active player. Only its owner receives the profile.
use super::super::program_audit::{fixture, next};
use super::*;
use crate::{run, runner};
use serde_json::json;

fn active(b: &mut Board, side: Side) {
    b.game.active = side;
    b.game.side = side;
    b.game.combined = true;
    b.game.phase = Phase::Action;
}

fn finish(b: &mut Board) {
    b.game.settle().unwrap();
    for _ in 0..64 {
        if b.game.phase == Phase::Action && b.game.run.is_none() {
            return;
        }
        let actions = b.game.actions();
        let preferred = [
            Action::Encounter(run::Choice::Steal),
            Action::Encounter(run::Choice::Leave),
        ];
        let action = preferred
            .into_iter()
            .find(|a| actions.contains(a))
            .unwrap_or_else(|| next(&b.game));
        exact(b, action);
    }
    panic!("unresolved {:?}", b.game.actions());
}

fn ability(b: &Board, side: Side) -> Option<Action> {
    let id = b.game.player(side).identity.uid;
    b.game
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Ability{uid,..} if *uid==id))
}

fn use_identity(b: &mut Board, side: Side) {
    let action = ability(b, side).unwrap_or_else(|| panic!("{:?}", b.game.actions()));
    exact(b, action);
}

fn access(b: &mut Board, server: &str) {
    b.run(server);
    finish(b);
}

#[test]
fn flipping_changes_the_tax_and_hq_success_restores_the_front_even_off_turn() {
    let mut b = fixture();
    identity(&mut b, "earth_station_sea_headquarters");
    let terms = json!({"caption":"Flip identity","clickCost":1});
    assert_eq!(frame(&b, Corp)["corp"]["identityAbility"], terms);
    let nico = install(&mut b, "nico_campaign", "new");
    finish(&mut b);
    let server = site(&b, nico).to_owned();
    access(&mut b, "hq");
    assert_eq!(b.game.runner.credits, 29);
    active(&mut b, Corp);
    use_identity(&mut b, Corp);
    finish(&mut b);
    assert_eq!(b.game.corp.clicks, 3);
    assert!(ability(&b, Corp).is_none());
    assert!(frame(&b, Corp)["corp"].get("identityAbility").is_none());
    let ice = hand(&mut b, "palisade");
    assert!(
        !b.offers()
            .iter()
            .any(|a| a["card"] == b.game.uid(ice) && a["server"] == "new")
    );
    active(&mut b, Runner);
    access(&mut b, &server);
    assert_eq!(b.game.runner.credits, 23);
    assert_ne!(b.game.corp.identity.face, 0);
    access(&mut b, "hq");
    assert_eq!(b.game.runner.credits, 23);
    assert_eq!(b.game.corp.identity.face, 0);
    assert_eq!(frame(&b, Corp)["corp"]["identityAbility"], terms);
}

#[test]
fn theft_and_grouped_trash_share_an_identity_limit_even_if_the_first_theft_is_blanked() {
    for first in ["steal", "trash", "blanked-steal"] {
        let mut b = fixture();
        identity(&mut b, "epiphany_analytica_nations_undivided");
        let nico = install(&mut b, "nico_campaign", "new");
        finish(&mut b);
        let ice = install(&mut b, "palisade", "archives");
        finish(&mut b);
        let agenda = hand(&mut b, "offworld_office");
        let trash = |b: &mut Board| {
            b.game
                .trash_corp_group(Runner, vec![nico, ice], true)
                .unwrap();
            finish(b);
        };
        if first == "trash" {
            trash(&mut b)
        }
        if first == "blanked-steal" {
            let event = hand(&mut b, "direct_access");
            choose(&mut b, event);
            finish(&mut b);
        } else {
            access(&mut b, "hq");
        }
        assert!(has(&b.game.runner.scored, agenda), "{first}");
        if first != "trash" {
            trash(&mut b)
        }
        assert_eq!(
            b.game.corp.identity.power,
            i16::from(first != "blanked-steal"),
            "{first}"
        );
    }
}

#[test]
fn digital_face_grants_link_and_pays_for_the_next_draw_until_a_turn_without_access() {
    let mut b = fixture();
    identity(&mut b, "hoshiko_shiro_untold_protagonist");
    b.game.runner.clicks = 1;
    b.run("rd");
    turn(&mut b, Corp);
    let face = |b: &Board, digital: bool| {
        assert_eq!(runner::link(&b.game), i16::from(digital));
        assert_eq!(runner::identity_has_subtype(&b.game, "digital"), digital);
        assert_eq!(runner::identity_has_subtype(&b.game, "natural"), !digital);
        assert_eq!(b.game.runner.identity.face != 0, digital);
    };
    face(&b, true);
    assert_eq!(b.game.runner.credits, 32);
    turn(&mut b, Runner);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(b.game.runner.credits, 31);
    turn(&mut b, Corp);
    face(&b, false);
}

#[test]
fn only_a_successful_hq_or_rd_run_resets_nebulas_operation_reward() {
    let mut b = fixture();
    active(&mut b, Corp);
    identity(&mut b, "nebula_talent_management_making_stars");
    b.game.corp.clicks = 0;
    turn(&mut b, Runner);
    assert_eq!(b.game.corp.identity.face, 0);
    turn(&mut b, Corp);
    b.game.corp.clicks = 1;
    let hedge = hand(&mut b, "hedge_fund");
    choose(&mut b, hedge);
    turn(&mut b, Runner);
    assert_eq!(b.game.corp.credits, 35);
    assert_ne!(b.game.corp.identity.face, 0);
    access(&mut b, "archives");
    assert_ne!(b.game.corp.identity.face, 0);
    access(&mut b, "rd");
    assert_eq!(b.game.corp.identity.face, 0);
}

#[test]
fn turn_limits_distinguish_unaffordable_spent_and_repeatable_identity_actions() {
    let mut b = fixture();
    identity(&mut b, "virtual_intelligence_p_i_you_can_call_me_vic");
    identity(&mut b, "synapse_global_faster_than_thought");
    b.game.runner.credits = 0;
    assert!(ability(&b, Runner).is_none());
    assert!(
        frame(&b, Runner)["runner"]["identityAbility"]
            .get("used")
            .is_none()
    );
    assert!(frame(&b, Corp)["runner"].get("identityAbility").is_none());
    b.game.runner.credits = 1;
    let terms = &frame(&b, Runner)["runner"]["identityAbility"];
    assert_eq!(terms["creditCost"], 1);
    assert_eq!(terms["clickCost"], 1);
    use_identity(&mut b, Runner);
    finish(&mut b);
    assert_eq!(b.game.runner.credits, 0);
    assert_eq!(b.game.runner.clicks, 3);
    assert_eq!(b.game.runner.hand.len(), 1);
    assert_eq!(frame(&b, Runner)["runner"]["identityAbility"]["used"], true);
    b.game.runner.credits = 1;
    assert!(ability(&b, Runner).is_none());
    b.game.serial += 1;
    assert!(
        frame(&b, Runner)["runner"]["identityAbility"]
            .get("used")
            .is_none()
    );
    assert!(ability(&b, Runner).is_some());
    active(&mut b, Corp);
    b.game.runner.tags = 2;
    use_identity(&mut b, Corp);
    finish(&mut b);
    assert!(
        frame(&b, Corp)["corp"]["identityAbility"]
            .get("used")
            .is_none()
    );
    assert!(ability(&b, Corp).is_some());
}

#[test]
fn optional_turn_end_payment_requires_three_or_fewer_cards_in_hq_and_an_unrezzed_target() {
    for count in [4, 3] {
        let mut b = fixture();
        active(&mut b, Corp);
        identity(&mut b, "pt_untaian_lifes_building_blocks");
        let goal = install(&mut b, "offworld_office", "new");
        finish(&mut b);
        install(&mut b, "nico_campaign", "new");
        finish(&mut b);
        let defender = install(&mut b, "akhet", "hq");
        finish(&mut b);
        b.game.rez(defender, 0).unwrap();
        finish(&mut b);
        assert!(b.game.piece(defender).unwrap().rezzed);
        for _ in 0..count {
            hand(&mut b, "hedge_fund");
        }
        b.game.corp.clicks = 0;
        b.game.discard_step().unwrap();
        exact(&mut b, Action::Continue);
        for _ in 0..12 {
            if b.game.active == Runner {
                break;
            }
            let offers = b.offers();
            let targets = offers
                .iter()
                .filter_map(|a| a["card"].as_str())
                .collect::<Vec<_>>();
            if !targets.is_empty() {
                assert_eq!(count, 3);
                assert_eq!(targets, [b.game.uid(goal)]);
                choose(&mut b, goal);
            } else {
                exact(&mut b, Action::Continue);
            }
        }
        assert_eq!(
            b.game.active, Runner,
            "end-of-turn decisions did not settle"
        );
        assert_eq!(
            b.game.piece(goal).unwrap().advancement,
            i16::from(count == 3)
        );
        assert_eq!(b.game.corp.credits, if count == 3 { 29 } else { 30 });
    }
}

#[test]
fn first_removed_tag_installs_for_free_on_either_turn_and_only_once() {
    for side in [Corp, Runner] {
        let mut b = fixture();
        active(&mut b, side);
        identity(&mut b, "virtual_intelligence_p_i_you_can_call_me_vic");
        identity(&mut b, "synapse_global_faster_than_thought");
        b.game.runner.tags = 2;
        install(&mut b, "tithe", "hq");
        finish(&mut b);
        let ice = hand(&mut b, "palisade");
        use_identity(&mut b, side);
        for _ in 0..12 {
            if b.game.phase == Phase::Action {
                break;
            }
            let handle = b.game.uid(ice);
            let index = b.offers().iter().position(|a| {
                if a["card"].is_null() {
                    a["server"] == "hq"
                } else {
                    a["card"] == handle && (a["server"].is_null() || a["server"] == "hq")
                }
            });
            if let Some(i) = index {
                b.choose_index(i, None)
            } else {
                let a = next(&b.game);
                exact(&mut b, a);
            }
        }
        assert_eq!(b.game.phase, Phase::Action);
        assert_eq!(b.game.player(side).clicks, 3);
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(site(&b, ice), "hq");
        if side == Runner {
            assert_eq!(b.game.runner.hand.len(), 1);
            assert_eq!(b.game.runner.credits, 29);
            assert_eq!(b.game.corp.credits, 30);
        } else {
            let second = hand(&mut b, "palisade");
            use_identity(&mut b, Corp);
            finish(&mut b);
            assert_eq!(b.game.corp.credits, 34);
            assert!(has(&b.game.corp.hand, second));
        }
        assert!(ability(&b, side).is_none());
    }
}
