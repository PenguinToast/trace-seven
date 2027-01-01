//! Guests are in the root without occupying a direct installation slot.
use super::*;
use crate::{Server, Side::Runner, corp_extra::orders::Choice::Mode};
use trace7_cards::orders::modes::ModeId;

fn remote(g: &mut Game, roots: &[&str]) {
    let mut site = Server::new(format!("remote{}", g.next_remote));
    g.next_remote += 1;
    for print in roots {
        install(g, print);
        site.root
            .push(g.server_mut("hq").unwrap().root.pop().unwrap());
    }
    g.servers.push(site);
}

fn place(g: &mut Game, card: Uid, dest: &str) {
    g.apply(at(g, card, dest).unwrap()).unwrap();
    if g.phase == Phase::Replace {
        g.apply(Action::Answer(false)).unwrap();
    }
}

fn start_host(g: &mut Game, print: &str) -> Uid {
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    let parent = &g.server("remote1").unwrap().root[0];
    let uid = parent.uid;
    let dest = format!("host/{}", g.handle(parent));
    let card = incoming(g, print);
    place(g, card, &dest);
    assert_eq!(g.piece(card).unwrap().host, Some(uid));
    assert!(g.corp_installed_this_turn() && g.this_turn.installed_hq);
    assert_eq!(g.this_turn.installed_roots, ["remote1"]);
    card
}

fn host(g: &mut Game, print: &str) -> Uid {
    let card = start_host(g, print);
    assert_eq!(g.phase, Phase::Response);
    assert!(g.actions().contains(&Action::Continue), "{:?}", g.actions());
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    assert_eq!(g.phase, Phase::Action);
    card
}

#[test]
fn metamorph_exchanges_hosted_cards_without_moving_a_parent_into_its_own_slot() {
    let mut g = table();
    remote(&mut g, &["full_immersion_recstudio"]);
    remote(&mut g, &["pad_campaign"]);
    let guest = host(&mut g, "offworld_office");
    let parent = g.piece(guest).unwrap().host.unwrap();
    let other = g.server("remote2").unwrap().root[0].uid;
    let ice = install(&mut g, "metamorph");
    let handle = g.uid(guest);
    g.place_advancement(guest, 1).unwrap();
    g.effects(
        Corp,
        ice,
        &[trace7_cards::Effect::Corp(
            trace7_cards::CorpEffect::Orders(trace7_cards::Orders::SwapOther),
        )],
    )
    .unwrap();
    g.settle().unwrap();
    g.apply(Action::Select(guest)).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(other)]);
    g.apply(Action::Select(other)).unwrap();
    let g = restore(&g);
    assert_eq!(g.piece(other).unwrap().host, Some(parent));
    assert_eq!(g.installed_site(other).unwrap().id, "remote1");
    assert!(g.server("remote2").unwrap().in_root(guest));
    assert_eq!(g.piece(guest).unwrap().advancement, 1);
    assert_eq!(g.uid(guest), handle);
}

#[test]
fn a_replacement_can_name_the_host_but_not_its_installed_child() {
    let mut g = table();
    remote(&mut g, &["worlds_plaza"]);
    let guest = host(&mut g, "pad_campaign");
    let parent = g.piece(guest).unwrap().host.unwrap();
    let asset = incoming(&mut g, "spin_doctor");
    for g in [&g, &restore(&g)] {
        let action = at(g, asset, "remote1").unwrap();
        let row = g.installation_row(asset, "remote1").unwrap().map(|p| p.uid);
        assert_eq!(row.collect::<Vec<_>>(), [parent]);
        g.check_install_plan(&action, &[parent]).unwrap();
        assert!(g.check_install_plan(&action, &[parent, guest]).is_err());
    }
}

#[test]
fn local_credits_and_trash_taxes_apply_to_both_host_and_guest() {
    let mut g = table();
    remote(
        &mut g,
        &["worlds_plaza", "mahkota_langit_grid", "simone_diego"],
    );
    let guest = host(&mut g, "pad_campaign");
    let site = g.server("remote1").unwrap();
    let (parent, grid, simone) = (site.root[0].uid, site.root[1].uid, site.root[2].uid);
    g.piece_mut(grid).unwrap().credits = 2;
    g.piece_mut(simone).unwrap().credits = 2;
    g.piece_mut(parent).unwrap().rezzed = false;
    for g in [&g, &restore(&g)] {
        for uid in [guest, parent] {
            let bonus = 2;
            let p = g.piece(uid).unwrap();
            assert_eq!(g.rez_funds(uid), g.corp.credits + bonus);
            assert_eq!(g.advance_funds(uid), g.corp.credits + bonus);
            assert_eq!(g.trash_cost(p), Some(p.id.card().trash.unwrap() + bonus));
        }
    }
}

#[test]
fn advancing_a_hosted_agenda_earns_the_first_root_placement_reward() {
    let mut g = table();
    remote(&mut g, &["full_immersion_recstudio", "neotokyo_grid"]);
    let guest = host(&mut g, "offworld_office");
    let parent = g.piece(guest).unwrap().host.unwrap();
    let pool = g.corp.credits;
    g.place_advancement(guest, 1).unwrap();
    assert_eq!(g.corp.credits, pool + 1);
    assert_eq!(g.this_turn.advanced_roots, ["remote1"]);
    let mut g = restore(&g);
    g.place_advancement(parent, 1).unwrap();
    assert_eq!(g.corp.credits, pool + 1);
    g.place_advancement(parent, 1).unwrap();
    assert_eq!(g.corp.credits, pool + 1);
}

#[test]
fn a_hosted_install_earns_the_first_root_rewards_exactly_once() {
    for print in ["worlds_plaza", "full_immersion_recstudio"] {
        let mut g = table();
        remote(&mut g, &[print, "tranquility_home_grid"]);
        install(&mut g, "lago_paranoa_shelter");
        let pool = g.corp.credits;
        start_host(&mut g, "pad_campaign");
        for mut branch in [g.clone(), restore(&g)] {
            assert_eq!(branch.side, Corp);
            branch
                .apply(Action::CorpChoice(Mode(ModeId::Gain)))
                .unwrap();
            assert_eq!(branch.corp.credits, pool + 2);
            assert_eq!(branch.side, Runner);
            for draw in [false, true] {
                let mut end = restore(&branch);
                end.apply(Action::Answer(draw)).unwrap();
                assert_eq!(
                    end.runner.discard.len(),
                    g.runner.discard.len() + usize::from(draw)
                );
                assert_eq!(
                    end.runner.hand.len(),
                    g.runner.hand.len() + usize::from(draw)
                );
                end.apply(Action::Continue).unwrap();
                end.apply(Action::Continue).unwrap();
                let upgrade = incoming(&mut end, "mavirus");
                place(&mut end, upgrade, "remote1");
                assert_eq!(end.phase, Phase::Response);
                assert_eq!(end.corp.credits, pool + 2);
            }
        }
    }
}

#[test]
fn a_teia_and_estelle_moon_see_hosted_installations_in_a_remote_root() {
    for (parent, guest) in [
        ("worlds_plaza", "pad_campaign"),
        ("awakening_center", "eli_1_0"),
    ] {
        let mut g = table();
        g.corp.identity.id = id("a_teia_ip_recovery").unwrap();
        remote(&mut g, &[parent]);
        remote(&mut g, &["estelle_moon"]);
        let moon = g.server("remote2").unwrap().root[0].uid;
        let follow = g.corp.hand[2].uid;
        g.corp.hand[2].id = id("ice_wall").unwrap();
        start_host(&mut g, guest);
        assert_eq!(g.corp.identity.used, Some(g.serial));
        for mut branch in [g.clone(), restore(&g)] {
            let order = branch.trigger_order();
            assert_eq!(order.len(), 2);
            assert!(order.contains(&branch.corp.identity.uid) && order.contains(&moon));
            branch.apply(Action::Select(moon)).unwrap();
            let pick = Action::Select(follow);
            assert_eq!(branch.fixed_install(&pick), Some((follow, "remote2", 0)));
            let mut resumed = restore(&branch);
            resumed.apply(Action::Answer(false)).unwrap();
            assert_eq!(resumed.piece(moon).unwrap().power, 1);
            assert!(resumed.corp.hand.iter().any(|p| p.uid == follow));
        }
    }
}

#[test]
fn hosted_ice_uses_root_discounts_and_only_qualifying_local_credits() {
    for (grid, discount) in [
        ("breaker_bay_grid", 5),
        ("akitaro_watanabe", 0),
        ("mahkota_langit_grid", 0),
    ] {
        let mut g = table();
        remote(&mut g, &["awakening_center", grid, "simone_diego"]);
        let guest = host(&mut g, "heimdall_1_0");
        let site = g.server("remote1").unwrap();
        let (support, simone) = (site.root[1].uid, site.root[2].uid);
        g.piece_mut(support).unwrap().credits = 2;
        g.piece_mut(simone).unwrap().credits = 2;
        let p = g.piece(guest).unwrap();
        assert_eq!(
            g.ice_rez_cost(p),
            Some(p.id.card().cost.unwrap() - discount)
        );
        assert_eq!(g.rez_funds(guest), g.corp.credits);
        assert_eq!(g.advance_funds(guest), g.corp.credits + 2);
    }
}

#[test]
fn a_mirrored_subtype_can_earn_a_slot_but_cannot_reopen_it_after_the_donor_derezzes() {
    let mut g = table();
    remote(&mut g, &["awakening_center"]);
    let guest = host(&mut g, "eli_1_0");
    let center = g.piece(guest).unwrap().host.unwrap();
    let mirror = install(&mut g, "mother_goddess");
    let wall = install(&mut g, "ice_wall");
    let permits = |g: &Game, incoming| {
        g.can_exchange(Corp, g.piece(incoming).unwrap(), g.piece(guest).unwrap())
    };
    assert!(!permits(&g, mirror));
    g.piece_mut(guest).unwrap().rezzed = true;
    assert!(permits(&g, mirror));
    assert!(!permits(&g, wall));
    crate::runner::swap_ice(&mut g, Corp, mirror, guest).unwrap();
    g.derez_by(Corp, guest).unwrap();
    for state in [&g, &restore(&g)] {
        let p = state.piece(mirror).unwrap();
        let owner = state.piece(center).unwrap();
        assert!(!state.ice_has_type(p, "bioroid"));
        assert_eq!(p.host, Some(center));
        assert!(state.existing_host(owner, p));
        assert!(!state.accepts_install(owner, p));
        assert!(!state.existing_host(owner, state.piece(wall).unwrap()));
    }
}

#[test]
fn only_protecting_ice_can_rez_at_amazons_discount() {
    let mut g = table();
    remote(&mut g, &["awakening_center", "amazon_industrial_zone"]);
    let guest = host(&mut g, "eli_1_0");
    assert!(g.this_turn.installed_ice);
    assert!(!g.piece(guest).unwrap().rezzed);
    let direct = incoming(&mut g, "architect");
    place(&mut g, direct, "remote1");
    let pool = g.corp.credits;
    for accept in [true, false] {
        let mut branch = restore(&g);
        branch.apply(Action::Answer(accept)).unwrap();
        assert!(!branch.piece(guest).unwrap().rezzed);
        assert_eq!(branch.piece(direct).unwrap().rezzed, accept);
        assert_eq!(branch.corp.credits, pool - i16::from(accept));
    }
}

#[test]
fn an_install_from_archives_lasts_as_a_fact_after_the_hosted_card_leaves() {
    let mut g = table();
    g.side = Corp;
    g.active = Corp;
    g.corp.clicks = 3;
    g.corp.identity.id = id("haas_bioroid_engineering_the_future").unwrap();
    remote(&mut g, &["full_immersion_recstudio"]);
    let dest = format!("host/{}", g.handle(&g.server("remote1").unwrap().root[0]));
    let mut pad = g.corp.deck.pop().unwrap();
    pad.id = id("pad_campaign").unwrap();
    let guest = pad.uid;
    g.corp.discard.push(pad);
    let op = incoming(&mut g, "interns");
    let pool = g.corp.credits;
    g.apply(Action::Play { uid: op, cost: 0 }).unwrap();
    g.apply(Action::Select(guest)).unwrap();
    place(&mut g, guest, &dest);
    assert_eq!(g.corp.credits, pool + 1);
    // Isolate losing the child before a second installation.
    g.trash(guest).unwrap();
    g.settle().unwrap();
    for mut branch in [g.clone(), restore(&g)] {
        assert!(!branch.this_turn.installed_hq && !branch.this_turn.installed_ice);
        assert_eq!(branch.this_turn.installed_roots, ["remote1"]);
        assert!(branch.observe(Corp, &[]).unwrap().corp.installed_any);
        branch.apply(Action::Continue).unwrap();
        assert!(!branch.observe(Runner, &[]).unwrap().corp.installed_any);
        branch.apply(Action::Continue).unwrap();
        let upgrade = incoming(&mut branch, "mavirus");
        place(&mut branch, upgrade, "remote1");
        assert_eq!(branch.corp.credits, pool + 1);
    }
}
