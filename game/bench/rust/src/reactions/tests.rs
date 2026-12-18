use super::*;
use crate::catalog::id;
use crate::menu::test_game;

fn finish(g: &mut Game) -> Result {
    g.phase = Phase::Response;
    g.side = g.active;
    g.credits[0] += 1;
    Ok(())
}

fn pay(g: &mut Game, _: Action) -> Result {
    g.credits[g.side as usize] += 1;
    resume(g)
}

fn menu(g: &Game) -> Vec<Action> {
    let mut actions = Vec::new();
    g.actions(&mut actions);
    actions
}

#[test]
fn agenda_focus_follows_selected_copy_through_child_and_drops_removed_source() {
    use crate::{corp::agendas, tensor::focus::Source as Focus};
    let mut g = test_game(Side::Corp, &[], 3, 7);
    let hub = id("superconducting_hub").unwrap();
    g.scored[0] = vec![hub, hub];
    let award = Score {
        id: hub,
        parent: Phase::Response,
        advanced: 3,
    };
    let mut parent = Window::score(award, finish);
    parent.push(
        Source::corp_score(&g, 1).unwrap(),
        "score",
        agendas::order::printed,
    );
    parent.start(&mut g).unwrap();
    assert_eq!(g.phase, Phase::Agenda);
    // Other awards can append a card. Neither the first nor the last
    // matching print identifies this instruction.
    g.scored[0].push(hub);
    assert!(matches!(agendas::focus_source(&g), Some(Focus::Score(1))));

    // Only the top frame can lend its physical source. A child holding
    // priority must also rebase any suspended selections beneath it.
    let original = g.phase;
    let mut child = Window::new("break", Phase::Break, |g| {
        g.phase = Phase::Agenda;
        Ok(())
    });
    child.push(
        Source::retained(id("gold_farmer").unwrap()),
        "break",
        |_, _| Ok(()),
    );
    child.start(&mut g).unwrap();
    assert!(agenda_source(&g).is_none());
    g.scored[0].remove(0);
    agendas::removed(&mut g, Side::Corp, 0);
    resume(&mut g).unwrap();
    assert_eq!(g.phase, original);
    assert!(matches!(agendas::focus_source(&g), Some(Focus::Score(0))));
    g.scored[0].remove(0);
    agendas::removed(&mut g, Side::Corp, 0);
    assert_eq!(g.scored[0], [hub]);
    assert!(agendas::focus_source(&g).is_none());
    assert!(current(&g, "score"));
}

#[test]
fn stolen_focus_follows_retained_copy_to_hq_without_reviving_an_identical_neighbor() {
    use crate::{corp::agendas, tensor::focus::Source as Focus};
    let mut g = test_game(Side::Runner, &[], 4, 8);
    let spire = id("the_basalt_spire").unwrap();
    g.scored[1] = vec![spire, spire];
    g.deal.corp.hand = vec![spire];
    g.archive(id("palisade").unwrap(), true);
    let mut steal = Window::steal(finish);
    steal.push(
        Source::runner_score(&g, 1, false).unwrap(),
        "steal",
        agendas::stolen_text,
    );
    steal.start(&mut g).unwrap();
    assert_eq!(g.phase, Phase::Agenda);
    assert!(matches!(
        agendas::focus_source(&g),
        Some(Focus::RunnerScore(1))
    ));
    g.reactions.recover_agenda(1, 1);
    g.deal.corp.hand.push(g.scored[1].remove(1));
    agendas::removed(&mut g, Side::Runner, 1);
    assert!(matches!(agendas::focus_source(&g), Some(Focus::Hq(1))));
    g.side = Side::Runner;
    assert!(agendas::focus_source(&g).is_none());
    g.side = Side::Corp;
    g.deal.corp.hand.remove(0);
    g.reactions.hq_removed(0);
    assert!(matches!(agendas::focus_source(&g), Some(Focus::Hq(0))));
    g.deal.corp.hand.remove(0);
    g.reactions.hq_removed(0);
    g.deal.corp.hand.push(spire);
    assert!(agendas::focus_source(&g).is_none());
}

#[test]
fn direct_access_suppresses_identity_matches_but_not_the_award_or_first_occurrence() {
    let mut g = test_game(Side::Runner, &[], 4, 5);
    let tao = id("tao_salonga_telepresence_magician").unwrap();
    let epiphany = id("epiphany_analytica_nations_undivided").unwrap();
    let headline = id("tomorrows_headline").unwrap();
    g.identities = [epiphany, tao];
    g.run = Some(crate::run::Run::default());
    g.resolving = Some(id("direct_access").unwrap());
    let steal = |g: &mut Game| {
        g.scored[1].push(headline);
        let mut w = Window::steal(finish);
        steal::collect(g, &mut w, headline).unwrap();
        w.pending.iter().map(|p| p.source.id).collect::<Vec<_>>()
    };

    // No ice means Tao has no swap to offer. A prompt-only check would
    // miss the difference between no match and firing with no target.
    assert_eq!(steal(&mut g), [headline]);
    g.resolving = None;
    assert_eq!(steal(&mut g), [headline, tao]);
    g.serial += 2;
    assert_eq!(steal(&mut g), [headline, tao, epiphany]);
}

#[test]
fn check_every_print_before_a_valid_singleton_can_resolve() {
    let mut g = test_game(Side::Corp, &[], 3, 7);
    let before = g.credits;
    let mut w = Window::new("break", Phase::Break, finish);
    w.push(Source::retained(id("gold_farmer").unwrap()), "break", pay);
    // Bukhgalter sees only a full break. An opposing match would be
    // invisible until after the Corp had resolved their own singleton.
    w.push(Source::retained(id("bukhgalter").unwrap()), "break", pay);
    assert_eq!(
        w.start(&mut g),
        Err("Missing printed reaction for queued event")
    );
    assert_eq!(g.credits, before);
    assert!(g.reactions.0.is_empty());
}

#[test]
fn a_removed_root_is_not_a_listener_on_a_later_trash_from_archives() {
    let mut g = test_game(Side::Corp, &[], 3, 7);
    let yakov = id("yakov_erikovich_avdakov").unwrap();
    g.archive(yakov, true);
    let mut w = Window::new("trash", Phase::Trigger, finish);
    w.push(Source::archive(&g, 0).unwrap(), "trash", pay);
    assert!(w.prepare().is_err());
    assert!(Source::removed_root(&g, id("hostile_architecture").unwrap()).is_err());
    let mut retained = Window::new("trash", Phase::Trigger, finish);
    retained.push(Source::removed_root(&g, yakov).unwrap(), "trash", pay);
    retained.prepare().unwrap();
}

#[test]
fn one_or_more_trashes_match_the_first_receipt_per_physical_copy() {
    let mut w = Window::new("damage", Phase::Damage, finish);
    let source = |instance| Source {
        id: id("buffer_drive").unwrap(),
        origin: Origin::Rig(RigTarget(instance)),
    };
    for i in 0..3 {
        for copy in 1..=2 {
            w.push_for(source(copy), "trash", Some(TriggerSubject::Heap(i)), pay);
        }
    }
    w.prepare().unwrap();
    assert_eq!(w.pending.len(), 2);
    assert_eq!(w.pending[0].source, source(1));
    assert_eq!(w.pending[1].source, source(2));
    for p in &w.pending {
        assert!(matches!(
            p.subject,
            Some(Subject::Label(TriggerSubject::Heap(0)))
        ));
    }
}

#[test]
fn matching_priority_cannot_skip_a_registered_effect_return() {
    fn suspend(g: &mut Game, _: Action) -> Result {
        after_effect(g, |g| {
            g.credits[1] += 1;
            resume(g)
        })
    }

    let mut g = test_game(Side::Runner, &[], 4, 5);
    g.identities[1] = id("barry_baz_wong_tri_maf_veteran").unwrap();
    g.phase = Phase::Response;
    let before = g.credits;
    let mut parent = Window::interrupt(&g, "rez", Phase::RootChoice, finish);
    parent.push(Source::identity(&g, Side::Runner), "rez", suspend);
    parent.start(&mut g).unwrap();
    assert!(current(&g, "rez"));
    assert!(!ordering(&g));
    assert!(after_effect(&mut g, finish).is_err());
    assert!(resume(&mut g).is_err());
    assert!(restore_interrupt(&mut g, "rez").is_err());
    returned(&mut g).unwrap();
    assert_eq!(g.credits, before);
    assert!(current(&g, "rez"));

    g.phase = Phase::RootChoice;
    effect_returned(&mut g).unwrap();
    assert_eq!(g.credits, before);
    g.phase = Phase::Response;
    effect_returned(&mut g).unwrap();
    effect_returned(&mut g).unwrap();
    assert_eq!(g.credits, [before[0] + 1, before[1] + 1]);
    assert!(g.reactions.0.is_empty());
}

#[test]
fn child_order_suspends_both_seats_without_replaying_the_selected_parent() {
    fn interrupt(g: &mut Game, _: Action) -> Result {
        let mut nested = Window::new("install", Phase::Trigger, resume);
        for i in 0..2 {
            nested.push(Source::archive(g, i)?, "trash", pay);
        }
        nested.start(g)
    }

    let mut g = test_game(Side::Runner, &[], 4, 5);
    g.archive(id("nanoetching_matrix").unwrap(), true);
    g.archive(id("vaporframe_fabricator").unwrap(), true);
    let before = g.credits;
    let mut parent = Window::new("break", Phase::Break, finish);
    parent.push(Source::retained(id("gold_farmer").unwrap()), "break", pay);
    parent.push(
        Source::retained(id("flux_capacitor").unwrap()),
        "break",
        interrupt,
    );
    parent.push(Source::retained(id("makler").unwrap()), "fullBreak", pay);
    parent.start(&mut g).unwrap();
    assert_eq!(g.side, Side::Runner);
    let options = menu(&g);
    assert_eq!(options.len(), 2);
    assert!(current(&g, "break"));
    assert_eq!(options[0].trigger, Some("break"));
    assert_eq!(options[1].trigger, Some("fullBreak"));
    choose(&mut g, options[0]).unwrap();
    assert_eq!(g.side, Side::Corp);
    assert!(current(&g, "install"));
    assert!(resolving(&g, "break"));
    assert!(!current(&g, "break"));
    assert_eq!(g.credits, before);
    let options = menu(&g);
    assert_eq!(options.len(), 2);
    assert_eq!(options[1].archives, Some(1));
    assert!(resume(&mut g).is_err());
    choose(&mut g, options[1]).unwrap();
    assert_eq!(g.credits, [before[0] + 4, before[1] + 1]);
    assert!(g.reactions.0.is_empty());
    assert!(!current(&g, "install") && !current(&g, "break"));
    assert!(resume(&mut g).is_err());
}

#[test]
fn derez_rez_retires_the_match_even_when_the_instance_still_occupies_its_slot() {
    let mut g = test_game(Side::Corp, &["working_prototype"], 3, 8);
    let install = menu(&g)
        .into_iter()
        .find(|a| a.hand == Some(0) && a.server == Some("new"))
        .unwrap();
    g.apply(install).unwrap();
    let rez = menu(&g).into_iter().find(|a| a.kind == "rez").unwrap();
    g.apply(rez).unwrap();
    let site = ("remote1", false, 0);
    let source = Source::installed(&g, site).unwrap();
    assert_eq!(source.resolve(&g).unwrap().site, Some(site));
    let p = g.servers.get_mut(site).unwrap();
    p.derez();
    p.rezzed = true;
    assert!(source.resolve(&g).is_none());
    assert!(Source::installed(&g, site).unwrap().resolve(&g).is_some());
}

#[test]
fn a_moved_archive_copy_is_cancelled_while_its_identical_neighbor_rebases() {
    fn remove(g: &mut Game, _: Action) -> Result {
        let id = g.discard[0].remove(0);
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 0);
        g.archive(id, true);
        resume(g)
    }
    fn second(g: &mut Game, a: Action) -> Result {
        assert_eq!(a.archives, Some(0));
        pay(g, a)
    }
    let mut g = test_game(Side::Corp, &[], 3, 7);
    g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
    let mut w = Window::new("trash", Phase::AccessChoice, finish);
    w.push(Source::identity(&g, Side::Corp), "trash", remove);
    for i in 0..2 {
        g.archive(id("nanoetching_matrix").unwrap(), true);
        w.push(
            Source::archive(&g, i).unwrap(),
            "trash",
            if i == 0 {
                |_, _| panic!("stale copy")
            } else {
                second
            },
        );
    }
    w.start(&mut g).unwrap();
    let options = menu(&g);
    choose(&mut g, options[0]).unwrap();
    assert_eq!(g.credits[0], 9);
    assert!(g.reactions.0.is_empty());
}

// A single Working Prototype matched each of two identically printed ice.
fn paired_rez(handler: Handler) -> (Game, Window) {
    let mut g = test_game(Side::Corp, &[], 3, 7);
    let installed = |name, instance| crate::servers::Installed {
        instance,
        id: id(name).unwrap(),
        rezzed: true,
        seen: false,
        serial: 1,
        advancement: 0,
        faceup_agenda: false,
        credit: 0,
        power: 0,
        extra: Default::default(),
    };
    for n in 1..=2 {
        g.servers.sites[0].ice.push(installed("palisade", n));
    }
    g.servers.sites[0]
        .root
        .push(installed("working_prototype", 3));
    let source = Source::installed(&g, ("hq", false, 0)).unwrap();
    let mut w = Window::new("rez", Phase::Trigger, finish);
    for i in 0..2 {
        w.push_installed(&g, source, "rez", ("hq", true, i), handler)
            .unwrap();
    }
    (g, w)
}

#[test]
fn selected_rez_target_survives_child_order_and_sibling_moves_without_a_label() {
    fn after_child(g: &mut Game) -> Result {
        assert_eq!(target_site(g), Some(("hq", true, 0)));
        resume(g)
    }
    fn decide(g: &mut Game, a: Action) -> Result {
        assert_eq!(a.site, Some(("hq", false, 0)));
        if a.trigger_subject.is_none() {
            assert_eq!(target_site(g), Some(("rd", true, 0)));
            assert!(!g.servers.sites[1].ice[0].rezzed);
            return pay(g, a);
        }
        assert_eq!(
            a.trigger_subject,
            Some(TriggerSubject::Server(("hq", true, 1)))
        );
        assert_eq!(target_site(g), Some(("hq", true, 1)));
        let mut other = g.servers.sites[0].ice.remove(0);
        other.derez();
        g.servers.sites[1].ice.push(other);
        assert_eq!(target_site(g), Some(("hq", true, 0)));
        let mut child = Window::new("trash", Phase::Trigger, after_child);
        for i in 0..2 {
            g.archive(id("nanoetching_matrix").unwrap(), true);
            child.push(Source::archive(g, i)?, "trash", |g, a| {
                assert_eq!(target_site(g), None);
                pay(g, a)
            });
        }
        child.start(g)
    }
    let (mut g, w) = paired_rez(decide);
    w.start(&mut g).unwrap();
    assert_eq!(target_site(&g), None);
    let choices = menu(&g);
    assert_eq!(choices.len(), 2);
    for (i, a) in choices.iter().enumerate() {
        assert_eq!(
            a.trigger_subject,
            Some(TriggerSubject::Server(("hq", true, i)))
        );
        assert_eq!(a.stack_slot, None);
    }
    choose(&mut g, choices[1]).unwrap();
    assert!(current(&g, "trash"));
    assert_eq!(target_site(&g), None);
    let choices = menu(&g);
    choose(&mut g, choices[0]).unwrap();
    assert_eq!(g.credits[0], 11);
    assert!(g.reactions.0.is_empty());
}

#[test]
fn private_choice_index_distinguishes_identical_hidden_rez_options() {
    fn mark(g: &mut Game, a: Action) -> Result {
        assert_eq!(a.trigger_subject, None);
        assert_eq!(a.stack_slot, None);
        let target = target_site(g).unwrap();
        g.servers.get_mut(target).unwrap().power = g.credits[0] as u8;
        pay(g, a)
    }
    for first in 0..2 {
        let (mut g, w) = paired_rez(mark);
        for p in &mut g.servers.sites[0].ice {
            p.derez();
        }
        w.start(&mut g).unwrap();
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        let mut public = choices.clone();
        for (i, a) in public.iter_mut().enumerate() {
            assert_eq!(a.trigger_subject, None);
            assert_eq!(a.stack_slot.take(), Some(i));
        }
        assert_eq!(public[0], public[1]);
        assert!(choose(&mut g, public[0]).is_err());
        assert!(
            choose(
                &mut g,
                Action {
                    stack_slot: Some(2),
                    ..public[0]
                }
            )
            .is_err()
        );
        assert_eq!(menu(&g), choices);
        choose(&mut g, choices[first]).unwrap();
        assert_eq!(g.servers.sites[0].ice[first].power, 7);
        assert_eq!(g.servers.sites[0].ice[1 - first].power, 8);
        assert!(g.reactions.0.is_empty());
    }
}

#[test]
fn rez_target_labels_follow_movement_and_never_bind_a_replacement() {
    fn detached(g: &mut Game, a: Action) -> Result {
        assert_eq!(a.trigger_subject, None);
        if g.credits[0] == 7 {
            assert_eq!(target_site(g), None);
        } else {
            assert_eq!(target_site(g), Some(("hq", true, 1)));
        }
        pay(g, a)
    }
    let (mut g, w) = paired_rez(detached);
    g.servers.sites[0].ice.swap(0, 1);
    g.servers.sites[0].ice[0].instance = 4;
    w.start(&mut g).unwrap();
    let choices = menu(&g);
    assert_eq!(
        choices[0].trigger_subject,
        Some(TriggerSubject::Server(("hq", true, 1)))
    );
    assert_eq!(choices[1].trigger_subject, None);
    assert!(choices.iter().all(|a| a.stack_slot.is_none()));
    choose(&mut g, choices[1]).unwrap();
    assert_eq!(g.credits[0], 10);
}
