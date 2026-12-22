use super::*;
use crate::{
    id,
    test_support::{install, restore, table},
};
use Action::{Continue, Encounter};
use Side::{Corp, Runner};

fn pass(g: &mut Game, until: Window) {
    for _ in 0..32 {
        if active(g).is_ok_and(|r| r.phase == until) {
            return;
        }
        g.apply(Continue).unwrap();
    }
    panic!("Never reached {until:?}")
}

#[test]
fn archives_defers_only_public_inert_cards_under_smart_timing() {
    let mut g = table();
    let pile = g.corp.hand.split_off(1);
    g.corp.discard = pile;
    g.apply(Action::Run("archives".into())).unwrap();
    pass(&mut g, Window::Movement);
    let mut manual = g.clone();
    pass(&mut manual, Window::SelectAccess);
    assert_eq!(manual.actions().len(), manual.corp.discard.len());

    configure(&mut g, [false; 2]);
    let mut mixed = g.clone();
    while g.run.is_some() {
        g.apply(Continue).unwrap();
    }
    assert!(g.corp.discard.iter().all(|p| p.faceup));

    mixed.corp.discard[0].id = id("offworld_office").unwrap();
    mixed.corp.discard[1].id = id("nightmare_archive").unwrap();
    pass(&mut mixed, Window::SelectAccess);
    let [agenda, ambush] = [0, 1].map(|i| Encounter(Choice::Archives(mixed.corp.discard[i].uid)));
    assert_eq!(mixed.actions(), [agenda.clone(), ambush]);
    assert_eq!(active(&mixed).unwrap().total, 2);
    mixed.apply(agenda).unwrap();
    assert_eq!(mixed.actions(), [Encounter(Choice::Steal)]);
}

#[test]
fn success_draws_and_counters_skip_ordering_only_when_independent() {
    for (manual, filter) in [(false, false), (true, false), (false, true)] {
        let mut g = table();
        configure(&mut g, [manual; 2]);
        let hardware = install(&mut g, "pennyshaver");
        if filter {
            install(&mut g, "the_class_act");
        }
        let original = g.runner.hand.len();
        let uid = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("jailbreak").unwrap();
        g.apply(Action::Play { uid, cost: 0 }).unwrap();
        g.apply(Action::Runner(crate::runner::Choice::Run("hq".into())))
            .unwrap();
        if manual || filter {
            pass(&mut g, Window::Success);
            assert_eq!(g.piece(hardware).unwrap().credits, 0);
            assert!(g.actions().contains(&Encounter(Choice::Order(uid))));
            assert!(g.actions().contains(&Encounter(Choice::Order(hardware))));
        } else {
            pass(&mut g, Window::Access);
            assert_eq!(g.piece(hardware).unwrap().credits, 1);
            assert_eq!(g.runner.hand.len(), original);
            assert_eq!(active(&g).unwrap().total, 2);
        }
    }
}

#[test]
fn a_paid_break_resumes_without_buying_the_second_row() {
    let mut g = table();
    install(&mut g, "bran_1_0");
    let cleaver = install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    while !g
        .actions()
        .iter()
        .any(|a| matches!(a, Encounter(Choice::Break { .. })))
    {
        let pump = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Pump { .. })))
            .unwrap();
        g.apply(pump).unwrap();
    }
    let credits = g.runner.credits;
    g.apply(Encounter(Choice::Break {
        uid: cleaver,
        cost: 1,
        count: 2,
    }))
    .unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert!(g.actions().contains(&Encounter(Choice::Done)));
    g.apply(Encounter(Choice::Sub(2))).unwrap();
    assert_eq!(g.runner.credits, credits - 1);
    assert_eq!(active(&g).unwrap().phase, Window::EncounterIce);
    let mut card = g.corp.hand[0].clone();
    card.id = id("tithe").unwrap();
    g.corp.hand[0] = card.clone();
    pass(&mut g, Window::InwardInstall);
    assert_eq!(g.side, Corp);
    g.apply(Encounter(Choice::InstallIce(card.uid))).unwrap();
    assert_eq!(g.phase, Phase::Replace);
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(active(&g).unwrap().position, 2);
    pass(&mut g, Window::ApproachIce);
    assert_eq!(active(&g).unwrap().ice, Some(card.uid));
    assert_eq!(
        strength(&g, cleaver),
        g.piece(cleaver).unwrap().id.card().strength
    );
}

#[test]
fn hq_access_is_without_replacement_and_deterministic_across_saves() {
    let mut g = table();
    install(&mut g, "docklands_pass");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::Access);
    let first = active(&g).unwrap().access;
    assert!(access_visible(&g, Corp));
    assert_eq!(active(&g).unwrap().total, 2);
    let mut other = restore(&g);
    for state in [&mut g, &mut other] {
        state.apply(Encounter(Choice::Leave)).unwrap();
        assert_ne!(active(state).unwrap().access, first);
    }
    assert_eq!(active(&g).unwrap().seen_hq, active(&other).unwrap().seen_hq);
    assert_eq!(g.random_index, other.random_index);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(g.run.is_none());
}

#[test]
fn hidden_rd_order_exposes_only_the_root_and_defers_ambush_until_access() {
    let mut g = table();
    let uid = install(&mut g, "urtica_cipher");
    let mut card = g.server_mut("hq").unwrap().root.pop().unwrap();
    card.rezzed = false;
    card.advancement = 1;
    g.server_mut("rd").unwrap().root.push(card);
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    assert_eq!(
        g.actions(),
        [Encounter(Choice::Root(uid)), Encounter(Choice::Central)]
    );
    let hand = g.runner.hand.len();
    g.apply(Encounter(Choice::Central)).unwrap();
    assert!(!access_visible(&g, Corp));
    assert!(access_visible(&g, Runner));
    assert_eq!(g.runner.hand.len(), hand);
    g.apply(Encounter(Choice::Leave)).unwrap();
    assert!(access_visible(&g, Corp));
    assert_eq!(g.runner.hand.len(), hand - 3);
    assert_eq!(active(&g).unwrap().access, Some(uid));
}

#[test]
fn trashing_a_persistent_upgrade_does_not_prevent_its_run_end_tags() {
    let mut g = table();
    let upgrade = install(&mut g, "amaze_amusements");
    for p in &mut g.corp.hand {
        p.id = id("offworld_office").unwrap();
    }
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::SelectAccess);
    g.apply(Encounter(Choice::Root(upgrade))).unwrap();
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert_eq!(g.runner.tags, 0);
    g.apply(Encounter(Choice::Steal)).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.runner.tags, 2);
    assert_eq!(g.runner.points, 2);
}

#[test]
fn replacing_unrezzed_ice_can_make_an_unaffordable_install_free() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 2;
    g.corp.credits = 0;
    let existing = install(&mut g, "tithe");
    g.piece_mut(existing).unwrap().rezzed = false;
    g.corp.hand[0].id = id("bran_1_0").unwrap();
    let incoming = g.corp.hand[0].uid;
    g.apply(Action::Install {
        uid: incoming,
        cost: 1,
        server: Some("hq".into()),
    })
    .unwrap();
    assert_eq!(g.actions(), [Action::Select(existing)]);
    let mut g = restore(&g);
    g.apply(Action::Select(existing)).unwrap();
    assert_eq!(g.corp.clicks, 1);
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.server("hq").unwrap().ice[0].uid, incoming);
    assert!(!g.corp.discard[0].faceup);
    assert_eq!(g.phase, Phase::Response);
}

#[test]
fn a_paid_response_interrupts_an_early_answer_before_any_payment() {
    let mut g = table();
    configure(&mut g, [false; 2]);
    let source = install(&mut g, "manegarm_skunkworks");
    let upgrade = install(&mut g, "amaze_amusements");
    g.piece_mut(upgrade).unwrap().rezzed = false;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::ApproachServer);
    assert_eq!(early(&g), Some(source));
    let credits = g.runner.credits;
    g.apply(Encounter(Choice::Pay(5))).unwrap();
    assert_eq!(g.side, Corp);
    assert_eq!(g.runner.credits, credits);
    let mut interrupted = restore(&g);
    g.apply(Continue).unwrap();
    assert_eq!(g.runner.credits, credits - 5);
    let rez = interrupted
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Rez{uid,..} if *uid==upgrade))
        .unwrap();
    interrupted.apply(rez).unwrap();
    assert_eq!(interrupted.runner.credits, credits);
    pass(&mut interrupted, Window::ApproachCost);
    interrupted.apply(Encounter(Choice::EndRun)).unwrap();
    assert_eq!(interrupted.runner.credits, credits);
    assert!(interrupted.successful.is_empty());
}

#[test]
fn grip_cost_and_trash_bonus_survive_a_save_without_leaking_rd() {
    let mut g = table();
    let tool = install(&mut g, "carnivore");
    g.runner.identity.id = id("rene_loup_arcemont_party_animal").unwrap();
    let credits = g.runner.credits;
    let size = g.runner.hand.len();
    g.apply(Action::Run("rd".into())).unwrap();
    pass(&mut g, Window::Access);
    let target = active(&g).unwrap().access.unwrap();
    g.apply(Encounter(Choice::TrashWithGrip {
        uid: tool,
        count: 2,
    }))
    .unwrap();
    let first = g.runner.hand[0].uid;
    g.apply(Action::Select(first)).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().contains(&Action::Select(first)));
    assert!(!access_visible(&g, Corp));
    g.apply(Action::Select(g.runner.hand[1].uid)).unwrap();
    assert_eq!(g.corp.discard.last().unwrap().uid, target);
    assert_eq!(g.runner.discard.len(), 2);
    assert_eq!(g.runner.credits, credits + 1);
    assert_eq!(g.runner.hand.len(), size - 1);
    assert_eq!(g.piece(tool).unwrap().used, Some(g.serial));
}

#[test]
fn dynamic_end_rows_precede_the_printed_self_trash() {
    let mut g = table();
    let uid = install(&mut g, "envelopment");
    g.piece_mut(uid).unwrap().power = 2;
    install(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert_eq!(active(&g).unwrap().subs.len(), 3);
    let mut early = restore(&g);
    early.apply(Continue).unwrap();
    early.apply(Continue).unwrap();
    assert!(early.run.is_none());
    assert!(early.piece(uid).unwrap().rezzed);
    let sub = |g: &Game| {
        g.actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Break { .. })))
    };
    while sub(&g).is_none() {
        let pump = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Encounter(Choice::Pump { .. })))
            .unwrap();
        g.apply(pump).unwrap();
    }
    g.apply(sub(&g).unwrap()).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    pass(&mut g, Window::Movement);
    assert_eq!(g.corp.discard.last().unwrap().uid, uid);
    assert!(g.server("hq").unwrap().ice.is_empty());
}

#[test]
fn hq_limit_forbids_a_second_break_even_with_another_decoder() {
    let mut g = table();
    install(&mut g, "afshar");
    install(&mut g, "unity");
    install(&mut g, "buzzsaw");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    assert!(
        !g.actions()
            .iter()
            .any(|a| matches!(a, Encounter(Choice::FullBreak { .. })))
    );
    let first = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::Break { .. })))
        .unwrap();
    g.apply(first).unwrap();
    g.apply(Encounter(Choice::Sub(1))).unwrap();
    let mut g = restore(&g);
    assert!(!g.actions().iter().any(|a| matches!(
        a,
        Encounter(Choice::Break { .. } | Choice::FullBreak { .. })
    )));
    let credits = g.runner.credits;
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.credits, credits - 2);
}

#[test]
fn movement_commit_counts_each_passed_ice_even_on_a_failed_run() {
    let mut g = table();
    configure(&mut g, [false; 2]);
    let ice = install(&mut g, "tithe");
    g.piece_mut(ice).unwrap().rezzed = false;
    g.runner.hand[0].id = id("bravado").unwrap();
    let event = g.runner.hand[0].uid;
    let action = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Play{uid,..} if *uid==event))
        .unwrap();
    g.apply(action).unwrap();
    let credits = g.runner.credits;
    pass(&mut g, Window::Movement);
    let offer = g.actions();
    assert!(offer.contains(&Encounter(Choice::JackOut)));
    configure(&mut g, [true; 2]);
    assert_eq!(g.actions(), offer);
    g.apply(Encounter(Choice::JackOut)).unwrap();
    assert_eq!(g.side, Corp);
    let mut g = restore(&g);
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert!(g.successful.is_empty());
    assert_eq!(g.runner.credits, credits + 7);
}

#[test]
fn decoder_and_power_breaks_are_distinct_for_pass_abilities() {
    let mut g = table();
    install(&mut g, "virtual_service_agent");
    let boat = install(&mut g, "endurance");
    g.piece_mut(boat).unwrap().power = 3;
    install(&mut g, "unity");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut decoder = restore(&g);
    let full = decoder
        .actions()
        .into_iter()
        .find(|a| matches!(a, Encounter(Choice::FullBreak { .. })))
        .unwrap();
    decoder.apply(full).unwrap();
    pass(&mut decoder, Window::Movement);
    assert_eq!(decoder.runner.tags, 0);
    g.apply(Action::Ability {
        uid: boat,
        index: 0,
    })
    .unwrap();
    assert_eq!(g.piece(boat).unwrap().power, 1);
    pass(&mut g, Window::Access);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.piece(boat).unwrap().power, 2);
}

#[test]
fn trashing_the_encountered_ice_preserves_manual_priority_and_skips_pass_effects() {
    let mut g = table();
    let ice = install(&mut g, "virtual_service_agent");
    let crew = install(&mut g, "arruaceiras_crew");
    let money = g.runner.credits;
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    assert!(!g.actions().contains(&Action::Ability {
        uid: crew,
        index: 0
    }));
    assert!(strength(&g, ice).unwrap() <= 0);
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert_eq!(g.phase_name(), "encounter-ice");
    assert_eq!(active(&g).unwrap().phase.name(), "movement");
    let mut g = restore(&g);
    pass(&mut g, Window::Movement);
    assert_eq!(g.runner.tags, 1);
    assert_eq!(g.runner.credits, money - 2);
    assert_eq!(g.runner.discard.last().unwrap().uid, crew);
    assert_eq!(g.corp.discard.last().unwrap().uid, ice);
}

#[test]
fn bioroid_breaks_apply_to_next_turn_and_derezzing_can_lock_them() {
    let mut g = table();
    install(&mut g, "tyr");
    g.apply(Action::Run("hq".into())).unwrap();
    pass(&mut g, Window::EncounterIce);
    let mut locked = restore(&g);
    locked.bioroid_lock = Some(g.serial);
    let spend = Encounter(Choice::ClickBreak(1));
    assert!(!locked.actions().contains(&spend));
    g.apply(spend).unwrap();
    g.apply(Encounter(Choice::Sub(0))).unwrap();
    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Continue).unwrap();
    g.apply(Continue).unwrap();
    assert!(g.run.is_none());
    assert_eq!(g.runner.core, 0);
    assert_eq!(g.corp.credits, credits + 3);
    g.begin_turn(Corp).unwrap();
    assert_eq!(g.corp.clicks, 4);
    g.begin_turn(Runner).unwrap();
    assert_eq!(g.runner.clicks, 4);
}

mod routes;
mod subroutines;
