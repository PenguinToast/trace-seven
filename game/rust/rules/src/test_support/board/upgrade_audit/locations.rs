//! tests/engine/auditUpgradeLocations.test.ts
use super::*;
use std::collections::BTreeSet;

#[test]
fn every_region_replaces_crisium_but_leaves_the_nonregion_upgrade() {
    let mut count = 0;
    for card in trace7_catalog::all()
        .iter()
        .filter(|c| c.kind == Kind::Upgrade && !c.formats.is_empty() && c.has_subtype("region"))
    {
        let mut b = table(Corp);
        let incoming = hand(&mut b, &card.id);
        let destination = b
            .game
            .install_destinations(piece(&b, incoming))
            .next()
            .unwrap()
            .0
            .into_owned();
        let old = install(&mut b, "crisium_grid", &destination);
        let server = site(&b, old);
        let other = install(&mut b, "red_herrings", &server);
        b.game.install_corp(incoming, server.clone(), 0).unwrap();
        b.game.settle().unwrap();
        finish(&mut b);
        assert_eq!(site(&b, incoming), server, "{}", card.id);
        assert!(has(&b.game.corp.discard, old), "{}", card.id);
        assert_eq!(site(&b, other), server, "{}", card.id);
        count += 1;
    }
    assert_eq!(count, 53);
}

#[test]
fn upgrade_destinations_include_only_allowed_centrals_and_remotes() {
    let mut b = table(Corp);
    let root = install(&mut b, "pad_campaign", "new");
    let remote = site(&b, root);
    let both = &["new", remote.as_str()][..];
    for (print, expected) in [
        ("bio_vault", both),
        ("off_the_grid", both),
        ("self_destruct", both),
        ("mwanza_city_grid", &["hq", "rd"]),
        ("panic_button", &["hq"]),
        (
            "crisium_grid",
            &["hq", "rd", "archives", "new", remote.as_str()],
        ),
    ] {
        let uid = hand(&mut b, print);
        let sites = b
            .game
            .install_destinations(piece(&b, uid))
            .map(|(s, _)| s.into_owned())
            .collect::<BTreeSet<_>>();
        assert_eq!(
            sites,
            expected.iter().map(|s| s.to_string()).collect(),
            "{print}"
        );
    }
}

#[test]
fn bernice_traces_at_her_own_server_only() {
    let mut b = table(Runner);
    let root = live(&mut b, "bernice_mai", "hq");
    for (server, tags) in [("rd", 0), ("hq", 1)] {
        start(&mut b, server);
        finish(&mut b);
        assert_eq!(b.game.runner.tags, tags);
    }
    assert!(installed(&b, root));
}

#[test]
fn forced_connection_traces_at_three_from_rd_and_never_in_archives() {
    let mut b = table(Runner);
    let trap = top(&mut b, "forced_connection");
    start(&mut b, "rd");
    let mut bids = Vec::new();
    resolve(&mut b, |b, _| {
        if let Some(base) = trace(b) {
            bids.push((b.game.side, base));
        }
        None
    });
    assert_eq!(bids, [(Corp, 3), (Runner, 3)]);
    assert_eq!(b.game.runner.tags, 2);
    let p = b.game.take(trap).unwrap();
    b.game.corp.discard.insert(0, p);
    start(&mut b, "archives");
    resolve(&mut b, |b, _| {
        assert_eq!(trace(b), None);
        None
    });
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn successes_elsewhere_remove_one_embolus_counter_per_run() {
    let mut b = table(Runner);
    let p = live(&mut b, "embolus", "hq");
    b.game.piece_mut(p).unwrap().power = 2;
    for count in [1, 0] {
        start(&mut b, "rd");
        finish(&mut b);
        assert_eq!(piece(&b, p).power, count);
    }
}

#[test]
fn an_unrezzed_defense_construct_can_be_advanced_for_one_credit() {
    let mut b = table(Corp);
    let p = install(&mut b, "defense_construct", "archives");
    super::super::roots::through(&mut b, |b| b.game.actions().contains(&Advance(p)));
    take(&mut b, Advance(p));
    assert!(!piece(&b, p).rezzed);
    assert_eq!(piece(&b, p).advancement, 1);
    assert_eq!(b.game.corp.credits, 29);
}

#[test]
fn hired_help_stops_requiring_an_agenda_after_hq_success() {
    let mut b = table(Runner);
    let root = live(&mut b, "hired_help", "rd");
    let blocked =
        |b: &Board, server: &str| fees::prohibition(&b.game, b.game.server(server).unwrap());
    assert_eq!(
        fees::score_toll(&b.game, b.game.server("rd").unwrap()),
        Some(root)
    );
    assert!(
        matches!(blocked(&b, "rd"), Some(fees::RunWarning::NeedAgenda(print)) if print == piece(&b, root).id)
    );
    assert!(blocked(&b, "hq").is_none());
    start(&mut b, "hq");
    finish(&mut b);
    assert!(blocked(&b, "rd").is_none());
    assert_eq!(
        fees::score_toll(&b.game, b.game.server("rd").unwrap()),
        None
    );
}

#[test]
fn ruhr_valley_collects_its_additional_click_from_a_run_event() {
    let mut b = table(Runner);
    live(&mut b, "ruhr_valley", "rd");
    for (s, price) in [("rd", 1), ("hq", 0)] {
        assert_eq!(
            fees::quote(&b.game, b.game.server(s).unwrap()).clicks,
            price
        );
    }
    let eye = copy(&mut b, "the_makers_eye");
    b.game.play_card(eye).unwrap();
    b.game.settle().unwrap();
    take(&mut b, Action::Runner(crate::runner::Choice::Confirm(true)));
    finish(&mut b);
    assert!(success(&b, "rd"));
    assert_eq!(b.game.runner.clicks, 3);
}

#[test]
fn oberth_rez_forfeits_only_the_nominated_agenda() {
    let mut b = table(Corp);
    let p = install(&mut b, "oberth_protocol", "hq");
    let price = |b: &Board| b.game.discounted_rez_cost(piece(b, p), 0);
    assert!(price(&b).is_none());
    let lost = scored(&mut b, "hostile_takeover", Corp);
    let keep = scored(&mut b, "project_beale", Corp);
    let cost = price(&b).unwrap();
    take(&mut b, Rez { uid: p, cost });
    take(&mut b, Select(lost));
    finish(&mut b);
    assert!(piece(&b, p).rezzed);
    assert_eq!(
        b.game.corp.scored.iter().map(|p| p.uid).collect::<Vec<_>>(),
        [keep]
    );
}

fn trash_root_first(b: &mut Board, root: Uid) {
    start(b, "rd");
    resolve(b, |b, menu| {
        if b.game.side == Corp && menu.contains(&Answer(true)) {
            return Some(Answer(true));
        }
        menu.iter()
            .find(|a| {
                matches!(a, Encounter(Run::Root(uid)) if *uid == root)
                    || matches!(a, Encounter(Run::Trash(_)))
            })
            .cloned()
    });
}

#[test]
fn old_hollywood_survives_its_own_trash_for_one_breach() {
    let mut b = table(Runner);
    let grid = live(&mut b, "old_hollywood_grid", "rd");
    let agenda = top(&mut b, "hostile_takeover");
    trash_root_first(&mut b, grid);
    assert!(has(&b.game.corp.discard, grid));
    assert!(has(&b.game.corp.deck, agenda));
    start(&mut b, "rd");
    finish(&mut b);
    assert!(has(&b.game.runner.scored, agenda));
}

#[test]
fn overseer_can_tag_for_itself_and_a_later_trash_in_the_same_breach() {
    let mut b = table(Runner);
    let matrix = live(&mut b, "overseer_matrix", "rd");
    let pad = top(&mut b, "pad_campaign");
    trash_root_first(&mut b, matrix);
    assert!(has(&b.game.corp.discard, matrix));
    assert!(has(&b.game.corp.discard, pad));
    assert_eq!(b.game.runner.tags, 2);
    assert_eq!(b.game.corp.credits, 28);
}

#[test]
fn emergency_credit_window_accounts_for_the_approach_toll_and_the_trash_cost() {
    for (print, toll) in [("manegarm_skunkworks", 5), ("cayambe_grid", 2)] {
        let mut b = table(Runner);
        let root = live(&mut b, print, "new");
        let server = site(&b, root);
        let wall = live(&mut b, "ice_wall", &server);
        b.game.piece_mut(wall).unwrap().advancement = 3;
        start(&mut b, &server);
        b.game.runner.clicks = 0;
        b.game.runner.credits = piece(&b, root).id.card().trash.unwrap() + toll;
        assert!(!run::needs_access_credits(&b.game), "{print}");
        b.game.runner.credits -= 1;
        assert!(run::needs_access_credits(&b.game), "{print}");
    }
}
