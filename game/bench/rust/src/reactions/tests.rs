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
    parent.push(Source::identity(&g, Side::Corp), "break", pay);
    parent.push(Source::identity(&g, Side::Runner), "break", interrupt);
    parent.push(Source::identity(&g, Side::Runner), "fullBreak", pay);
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
