use super::*;
use crate::{
    Side::{Corp, Runner},
    view::view,
};
use serde_json::json;

fn pick(uid: Uid) -> Action {
    Action::Runner(Choice::Pick(uid))
}

const PASS: Action = Action::Runner(Choice::Pass);

fn protectors(manual: bool, reverse: bool) -> (Game, Uid, Uid, Uid) {
    let mut g = table();
    g.manual_windows = [manual; 2];
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 2;
    let host = install(&mut g, "off_campus_apartment");
    let hosted = install(&mut g, "fall_guy");
    g.rig.last_mut().unwrap().host = Some(host);
    let loose = install(&mut g, "fall_guy");
    let target = install(&mut g, "daily_casts");
    if reverse {
        g.rig.reverse();
    }
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    (g, hosted, loose, target)
}

#[test]
fn choosing_a_protector_is_private_and_does_not_pay_for_it() {
    for manual in [false, true] {
        let mut scope = None;
        for reverse in [false, true] {
            let (g, hosted, loose, target) = protectors(manual, reverse);
            let menu = g.actions();
            assert_eq!(menu.len(), 3);
            assert!(menu.contains(&PASS));
            assert!(g.has_bound_protection());
            let signed = serde_json::to_vec(&g.decision_scope()).unwrap();
            assert_eq!(&signed, scope.get_or_insert(signed.clone()));
            let runner = view(&g, Runner, &menu);
            assert!(runner.get("interchangeable").is_none());
            assert_eq!(view(&g, Corp, &menu)["actions"], json!([]));
            for (chosen, kept) in [(hosted, loose), (loose, hosted)] {
                assert!(menu.contains(&pick(chosen)));
                assert!(
                    runner["actions"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|a| a["card"] == g.uid(chosen))
                );
                let mut next = restore(&g);
                next.apply(pick(chosen)).unwrap();
                assert_eq!(next.actions(), [pick(target), PASS]);
                assert!(next.runner.discard.is_empty());
                assert_eq!(next.runner.credits, g.runner.credits);
                let mut next = restore(&next);
                next.apply(pick(target)).unwrap();
                assert_eq!((next.phase, next.side), (crate::Phase::Action, Corp));
                assert_eq!(next.runner.discard.len(), 1);
                assert_eq!(next.runner.discard[0].uid, chosen);
                assert!(next.rig.iter().any(|p| p.uid == target));
                assert!(next.rig.iter().any(|p| p.uid == kept));
                assert!(!next.has_bound_protection());
            }
        }
    }
}

#[test]
fn decline_all_or_decline_one_copy_and_keep_its_sibling_available() {
    let (g, hosted, loose, target) = protectors(false, false);
    let mut decline = restore(&g);
    decline.apply(PASS).unwrap();
    assert_eq!(decline.runner.discard.len(), 1);
    assert_eq!(decline.runner.discard[0].uid, target);
    for (first, other) in [(hosted, loose), (loose, hosted)] {
        let mut next = restore(&g);
        next.apply(pick(first)).unwrap();
        next.apply(PASS).unwrap();
        let mut next = restore(&next);
        assert!(next.runner.discard.is_empty());
        assert_eq!(next.actions(), [pick(target), PASS]);
        let Some(Pending::Protection(offer)) = &next.runner_pending else {
            panic!()
        };
        assert_eq!(offer.source(), other);
        let mut no = restore(&next);
        no.apply(PASS).unwrap();
        assert_eq!(no.runner.discard.len(), 1);
        assert_eq!(no.runner.discard[0].uid, target);
        next.apply(pick(target)).unwrap();
        assert_eq!(next.runner.discard.len(), 1);
        assert_eq!(next.runner.discard[0].uid, other);
        assert!(next.rig.iter().any(|p| p.uid == first));
    }
}

#[test]
fn smart_groups_only_identical_unthreatened_protectors() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let a = install(&mut g, "fall_guy");
    let b = install(&mut g, "fall_guy");
    let target = install(&mut g, "daily_casts");
    let mut threats = restore(&g);
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let menu = g.actions();
    assert!(menu.contains(&pick(a)) && menu.contains(&pick(b)));
    let groups = g.interchangeable(Runner, &menu);
    assert_eq!(groups.len(), 1);
    assert!(groups[0].contains(&a) && groups[0].contains(&b));
    assert!(g.interchangeable(Corp, &menu).is_empty());
    g.manual_windows = [true; 2];
    assert!(g.interchangeable(Runner, &menu).is_empty());
    g.manual_windows = [false; 2];
    g.rig[0].power = 1;
    assert!(g.interchangeable(Runner, &menu).is_empty());
    g.rig[0].power = 0;
    g.runner_state.designated.push((a, "hq".into()));
    assert!(g.interchangeable(Runner, &menu).is_empty());
    protect::Batch::selected(&threats, Corp, vec![a, target])
        .offer(&mut threats)
        .unwrap();
    assert!(
        threats
            .interchangeable(Runner, &threats.actions())
            .is_empty()
    );
    let mut next = restore(&threats);
    next.apply(pick(a)).unwrap();
    assert_eq!(next.actions(), [pick(target), PASS]);
    next.apply(pick(target)).unwrap();
    assert_eq!(next.runner.discard.len(), 1);
    assert_eq!(next.runner.discard[0].uid, a);
    assert!(next.rig.iter().any(|p| p.uid == b));
}

fn joint(menu: &[Action]) -> Action {
    menu.iter()
        .find(|a| matches!(a, Action::Runner(Choice::SkipProtectionCopies { .. })))
        .unwrap()
        .clone()
}

#[test]
fn smart_only_chooses_the_interchangeable_source_and_waits_for_consent() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let a = install(&mut g, "fall_guy");
    let b = install(&mut g, "fall_guy");
    let (a, b) = (a.min(b), a.max(b));
    let target = install(&mut g, "daily_casts");
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let mut manual = restore(&g);
    manual.manual_windows = [true; 2];
    let sources = manual.resolve_forced().unwrap();
    assert_eq!(sources, [pick(a), pick(b), PASS]);
    assert_eq!(
        view(&manual, Runner, &sources)["actions"][2]["labelMessage"]["key"],
        "Skip all"
    );
    manual.apply(pick(b)).unwrap();
    assert_eq!(manual.actions(), [pick(target), PASS]);
    assert_eq!(
        view(&manual, Runner, &manual.actions())["actions"][1]["labelMessage"]["key"],
        "Skip one"
    );
    manual.apply(pick(target)).unwrap();
    assert_eq!(manual.runner.discard[0].uid, b);

    g.rig.sort_by_key(|p| std::cmp::Reverse(p.uid));
    let menu = g.resolve_forced().unwrap();
    let skip = joint(&menu);
    assert!(g.runner.discard.is_empty());
    assert_eq!(menu, [pick(target), PASS, skip.clone()]);
    assert!(!g.automation().useful_offer(&PASS));
    let shown = view(&g, Runner, &menu);
    assert_eq!(shown["reaction"]["pending"], json!(["fall_guy"]));
    assert_eq!(shown["actions"][2]["mode"], "skip-window");
    assert!(view(&g, Corp, &menu)["reaction"]["pending"].is_null());
    assert!(view(&g, Runner, &[])["reaction"]["pending"].is_null());
    let mut yes = restore(&g);
    yes.apply(pick(target)).unwrap();
    assert_eq!(yes.runner.discard.len(), 1);
    assert_eq!(yes.runner.discard[0].uid, a);
    assert!(yes.rig.iter().any(|p| p.uid == target));

    let mut one = restore(&g);
    one.apply(PASS).unwrap();
    assert_eq!(one.actions(), [pick(target), PASS]);
    assert!(one.automation().useful_offer(&PASS));
    one.apply(pick(target)).unwrap();
    assert_eq!(one.runner.discard[0].uid, b);
    let mut changed = restore(&g);
    changed.piece_mut(b).unwrap().incarnation += 1;
    assert!(changed.apply(skip.clone()).is_err());
    changed.manual_windows = [true; 2];
    assert_eq!(changed.actions(), [pick(target), PASS]);
    let mut no = restore(&g);
    no.apply(skip).unwrap();
    assert!(no.runner_pending.is_none());
    assert_eq!(no.runner.discard.len(), 1);
    assert_eq!(no.runner.discard[0].uid, target);
}

#[test]
fn declining_one_group_leaves_other_protectors_and_refreshes_after_a_payment() {
    let mut g = table();
    g.manual_windows = [false; 2];
    let a = install(&mut g, "fall_guy");
    let b = install(&mut g, "fall_guy");
    let other = install(&mut g, "dummy_box");
    g.runner.hand.truncate(1);
    g.runner.hand[0].id = id("telework_contract").unwrap();
    let payment = g.runner.hand[0].uid;
    let first = install(&mut g, "daily_casts");
    let last = install(&mut g, "telework_contract");
    protect::Batch::selected(&g, Corp, vec![first, last])
        .offer(&mut g)
        .unwrap();
    let menu = g.resolve_forced().unwrap();
    assert_eq!(menu.len(), 4);
    assert!(
        [pick(a), pick(b), pick(other), PASS]
            .iter()
            .all(|a| menu.contains(a))
    );
    g.apply(pick(b)).unwrap();
    let skip = joint(&g.actions());
    assert!(view(&g, Runner, &g.actions())["reaction"]["pending"].is_null());
    g.apply(skip).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [pick(first), pick(last), PASS]);
    g.apply(pick(first)).unwrap();
    assert!(g.actions().contains(&pick(payment)));
    g.apply(pick(payment)).unwrap();
    let menu = g.actions();
    assert_eq!(menu, [pick(last), PASS, joint(&menu)]);
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].uid, payment);
    assert!(g.rig.iter().any(|p| p.uid == first));
}

#[test]
fn the_chosen_hardware_protector_owns_the_manual_split_until_it_finishes() {
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    let wallet = install(&mut g, "net_mercur");
    g.piece_mut(wallet).unwrap().credits = 1;
    let other = install(&mut g, "sacrificial_construct");
    let source = install(&mut g, "llds_energy_regulator");
    let target = install(&mut g, "akamatsu_mem_chip");
    g.runner.credits = 3;
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    assert!(g.actions().contains(&pick(other)));
    g.apply(pick(source)).unwrap();
    g.apply(pick(target)).unwrap();
    assert_eq!(g.runner.credits, 3);
    assert_eq!(g.piece(wallet).unwrap().credits, 1);
    let mut sacrifice = restore(&g);
    sacrifice.apply(Action::Runner(Choice::Amount(1))).unwrap();
    assert_eq!(sacrifice.runner.credits, 3);
    assert_eq!(sacrifice.runner.discard[0].uid, source);
    assert!(sacrifice.rig.iter().any(|p| p.uid == target));
    g.apply(Action::Runner(Choice::Amount(0))).unwrap();
    let mut g = restore(&g);
    let pending = g.funding.as_ref().unwrap();
    assert_eq!(pending.target(&g).unwrap().uid, source);
    assert_eq!(pending.cost, 3);
    assert!(g.has_bound_protection());
    assert_eq!(g.runner.credits, 3);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.runner.credits, 1);
    assert_eq!(g.piece(wallet).unwrap().credits, 0);
    assert!(g.runner.discard.is_empty());
    assert!(g.funding.is_none());
    assert!(!g.has_bound_protection());
}

#[test]
fn an_interrupted_batch_never_trashes_a_reinstalled_target_or_pays_for_it() {
    let mut g = table();
    let source = install(&mut g, "aesops_pawnshop");
    let old = install(&mut g, "daily_casts");
    let other = install(&mut g, "telework_contract");
    let batch = protect::Batch::for_credits(&g, Runner, vec![old, other], source, 2);
    g.queue
        .push(crate::effects::Task::ProtectRig(Box::new(batch)));
    assert!(g.has_bound_protection());
    let mut g = restore(&g);
    let mut reinstalled = g.take(old).unwrap();
    reinstalled.faceup = true;
    g.rig.push(reinstalled);
    let credits = g.runner.credits;
    g.settle().unwrap();
    assert_eq!(g.runner.credits, credits + 2);
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].uid, other);
    assert!(g.rig.iter().any(|p| p.uid == old));
    assert!(!g.has_bound_protection());
}

#[test]
fn old_saves_keep_physical_bindings_and_print_wide_declines() {
    let mut g = table();
    let source = install(&mut g, "dummy_box");
    let target = install(&mut g, "daily_casts");
    g.rig[0].incarnation = 2;
    g.rig[1].incarnation = 4;
    g.runner.hand[0].id = id("telework_contract").unwrap();
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let mut legacy = serde_json::to_value(&g.runner_pending).unwrap();
    legacy["Protection"]["source"] = source.into();
    legacy["Protection"]["batch"]["targets"] = json!([target]);
    legacy["Protection"]["batch"]["skipped"] = json!(["fall_guy"]);
    g.runner_pending = serde_json::from_value(legacy.clone()).unwrap();
    install(&mut g, "fall_guy");
    install(&mut g, "fall_guy");
    let mut g = restore(&g);
    assert_eq!(serde_json::to_value(&g.runner_pending).unwrap(), legacy);
    assert_eq!(g.actions(), [pick(target), PASS]);
    assert!(!g.has_bound_protection());
    g.apply(PASS).unwrap();
    assert!(g.runner_pending.is_none());
    assert_eq!(g.runner.discard.len(), 1);
    assert_eq!(g.runner.discard[0].uid, target);
}

#[test]
fn a_reopened_source_choice_can_decline_just_the_hosted_copy() {
    let mut g = table();
    let host = install(&mut g, "off_campus_apartment");
    let hosted = install(&mut g, "fall_guy");
    g.rig.last_mut().unwrap().host = Some(host);
    let loose = install(&mut g, "fall_guy");
    let target = install(&mut g, "daily_casts");
    g.trash_by(Corp, target).unwrap();
    g.settle().unwrap();
    let saved = serde_json::to_value(&g.runner_pending).unwrap();
    let offer = saved.get("Protection").unwrap_or(&saved["ProtectWith"]);
    let mut batch = offer["batch"].clone();
    let id = |uid| g.piece(uid).unwrap().installation_id();
    batch["targets"] = json!([{"installation":id(target)}]);
    g.runner_pending = serde_json::from_value(json!({"ProtectWith":{
        "batch":batch,"resume":offer["resume"],
        "eligible":[[id(hosted),"SelfTrash"],[id(loose),"SelfTrash"]]
    }}))
    .unwrap();
    let mut g = restore(&g);
    assert!(g.has_bound_protection());
    assert!(g.actions().contains(&pick(hosted)));
    g.apply(pick(hosted)).unwrap();
    g.apply(PASS).unwrap();
    let mut g = restore(&g);
    assert!(g.has_bound_protection());
    g.apply(pick(target)).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == target));
    assert!(g.rig.iter().any(|p| p.uid == hosted));
    assert!(g.runner.discard.iter().any(|p| p.uid == loose));
}
