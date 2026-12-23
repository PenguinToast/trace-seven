//! Access, exposure, and successful-run consequences in rootsConsequences.test.ts.
use super::super::agenda::{bids, hold_agendas};
use super::*;

#[test]
fn unrezzed_access_triggers_apply_the_printed_damage_tags_and_credits() {
    for (print, damage, tags, loss, gain) in [
        ("esca", 0, 0, 1, 0),
        ("shock", 1, 0, 0, 0),
        ("breached_dome", 1, 0, 0, 0),
        ("chekist_scion", 0, 4, 0, 0),
        ("false_flag", 0, 1, 0, 0),
        ("gene_splicer", 3, 0, 0, 0),
        ("urtica_cipher", 5, 0, 0, 0),
        ("honeyfarm", 0, 0, 1, 0),
        ("product_placement", 0, 0, 0, 2),
        ("forced_connection", 0, 2, 0, 0),
    ] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let top = b.game.runner.deck[0].uid;
        if matches!(
            print,
            "chekist_scion" | "false_flag" | "gene_splicer" | "urtica_cipher"
        ) {
            edit(&mut b, root).advancement = 3;
        }
        attack(&mut b, root);
        finish(&mut b);
        let r = &b.game.runner;
        assert_eq!(
            (r.hand.len(), r.tags, r.credits, b.game.corp.credits),
            (5 - damage, tags, 5 - loss, 5 + gain),
            "{print}"
        );
        if print == "breached_dome" {
            assert!(has(&r.discard, top));
        }
    }
}

#[test]
fn paying_the_trash_cost_adds_the_accessed_executive_to_the_runner_score_area() {
    for print in [
        "chairman_hiro",
        "director_haas",
        "the_board",
        "victoria_jenkins",
    ] {
        let mut b = table();
        let root = install(&mut b, print, "new");
        let price = piece(&b, root).id.card().trash.unwrap();
        b.game.runner.credits = 15;
        attack(&mut b, root);
        during(&mut b, |a| a["access"] == "trash");
        finish(&mut b);
        let r = &b.game.runner;
        assert!(has(&r.scored, root), "{print}");
        assert_eq!((r.points, r.credits), (2, 15 - price), "{print}");
    }
}

#[test]
fn a_trashed_root_can_react_to_its_own_removal() {
    for (print, damage, bp, gain, click, tags) in [
        ("hostile_architecture", 2, 0, 0, 0, 0),
        ("hostile_infrastructure", 1, 0, 0, 0, 0),
        ("illegal_arms_factory", 0, 1, 0, 0, 0),
        ("ronald_five", 0, 0, 0, 1, 0),
        ("public_access_plaza", 0, 0, 0, 0, 1),
        ("yakov_erikovich_avdakov", 0, 0, 2, 0, 0),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        b.game.runner.credits = 15;
        if print == "public_access_plaza" {
            hold_agendas(&mut b, "project_atlas", 1, 0);
        }
        attack(&mut b, root);
        during(&mut b, |a| a["access"] == "trash");
        finish(&mut b);
        assert!(has(&b.game.corp.discard, root), "{print}");
        let r = &b.game.runner;
        assert_eq!(
            (
                r.hand.len(),
                b.game.bad_pub,
                b.game.corp.credits,
                r.clicks,
                r.tags
            ),
            (5 - damage, bp, 5 + gain, 3 - click, tags),
            "{print}"
        );
    }
}

#[test]
fn a_successful_run_resolves_root_effects_without_a_trash() {
    for (print, damage, gain) in [
        ("tiered_subscription", 0, 1),
        ("dedicated_response_team", 2, 0),
        ("hokusai_grid", 1, 0),
        ("drone_screen", 1, 0),
        ("manta_grid", 0, 0),
        ("embolus", 0, 0),
    ] {
        let mut b = table();
        let root = live(&mut b, print, "new");
        b.game.runner.tags = 1;
        if print == "embolus" {
            edit(&mut b, root).power = 2;
        }
        attack(&mut b, root);
        finish(&mut b);
        assert_eq!(
            (b.game.runner.hand.len(), b.game.corp.credits),
            (5 - damage, 5 + gain),
            "{print}"
        );
        match print {
            "manta_grid" => assert_eq!(b.game.next_clicks, 1),
            "embolus" => assert_eq!(piece(&b, root).power, 1),
            _ => {}
        }
    }
}

fn bid(b: &mut Board, corp: i16, runner: i16) {
    through(b, |b| b.game.actions().contains(&Action::Bid(corp)));
    bids(b, corp, runner);
}

fn finish_access(b: &mut Board, root: Uid) {
    let access = Action::Encounter(crate::run::Choice::Root(root));
    through(b, |b| {
        b.game.phase == Phase::Action || b.game.actions().contains(&access)
    });
    if b.game.phase != Phase::Action {
        let handle = b.game.uid(root);
        b.choose(|a| a["card"] == handle);
    }
    finish(b);
}

#[test]
fn psychic_field_empties_the_grip_on_access_or_exposure_from_infiltration() {
    for expose in [true, false] {
        let mut b = table();
        let root = install(&mut b, "psychic_field", "new");
        if expose {
            let event = hand(&mut b, "infiltration");
            runner(&mut b);
            b.choose(|a| a["kind"] == "play" && a["id"] == "infiltration");
            answer(&mut b, event, false);
            assert_eq!(b.game.runner.credits, 5);
            let handle = b.game.uid(root);
            if b.offers().iter().any(|a| a["card"] == handle) {
                b.choose(|a| a["card"] == handle);
            }
        } else {
            attack(&mut b, root);
        }
        bid(&mut b, 1, 0);
        finish(&mut b);
        assert!(b.game.runner.hand.is_empty());
    }
}

#[test]
fn different_caprice_bids_trigger_both_observers_and_protect_the_agenda() {
    let mut b = table();
    let root = live(&mut b, "caprice_nisei", "new");
    let server = site(&b, root);
    let agenda = install(&mut b, "project_atlas", &server);
    let fumiko = live(&mut b, "fumiko_yamamori", "new");
    let facility = live(&mut b, "hyoubu_research_facility", "new");
    attack(&mut b, root);
    bid(&mut b, 2, 0);
    assert_eq!((b.game.corp.credits, b.game.runner.hand.len()), (3, 5));
    let psi = b
        .game
        .activity()
        .events
        .iter()
        .find(|e| matches!(e.fact, crate::Occurrence::Psi(_)))
        .unwrap()
        .id;
    for order in [[facility, fumiko], [fumiko, facility]] {
        let mut branch = b.reopen();
        let handle = branch.game.uid(order[0]);
        branch.choose(|a| a["card"] == handle && a["trigger"] == "secretBid");
        let reactions = branch
            .game
            .activity()
            .events
            .iter()
            .filter(|e| {
                matches!(
                    e.fact,
                    crate::Occurrence::Credits(_) | crate::Occurrence::Damage { .. }
                )
            })
            .map(|e| (e.origin.cause.source().unwrap().uid, e.parent))
            .collect::<Vec<_>>();
        assert_eq!(reactions, order.map(|uid| (uid, Some(psi))));
        finish(&mut branch);
        assert_eq!(
            (branch.game.corp.credits, branch.game.runner.hand.len()),
            (5, 4)
        );
        assert!(installed(&branch, agenda));
    }
}

#[test]
fn a_successful_ash_trace_protects_the_unrezzed_agenda() {
    let mut b = table();
    let root = live(&mut b, "ash_2x3zb9cy", "new");
    let server = site(&b, root);
    let agenda = install(&mut b, "project_atlas", &server);
    attack(&mut b, root);
    finish(&mut b);
    assert!(installed(&b, agenda));
    assert!(!piece(&b, agenda).rezzed);
}

#[test]
fn bernice_and_trace_observers_tag_and_tax_only_on_success() {
    for boost in [0, 5] {
        let mut b = table();
        let root = live(&mut b, "bernice_mai", "new");
        let server = site(&b, root);
        let tech = live(&mut b, "aryabhata_tech", "new");
        let grid = live(&mut b, "chilo_city_grid", &server);
        attack(&mut b, root);
        bid(&mut b, 0, boost);
        if boost == 0 {
            let trace = b
                .game
                .activity()
                .events
                .iter()
                .find(|e| matches!(e.fact, crate::Occurrence::Trace(_)))
                .unwrap()
                .id;
            let tag_source = |b: &Board| {
                let tag = b
                    .game
                    .activity()
                    .events
                    .iter()
                    .find(|e| matches!(e.fact, crate::Occurrence::Tags { delta: 1, .. }))
                    .unwrap();
                assert_eq!(tag.parent, Some(trace));
                tag.origin.cause.source().unwrap().uid
            };
            let handle = b.game.uid(grid);
            b.choose(|a| a["card"] == handle && a["trigger"] == "successfulTrace");
            assert_eq!(tag_source(&b), grid);
            assert_eq!((b.game.runner.tags, b.game.corp.credits), (1, 5));
            assert!(b.game.trigger_order().contains(&tech));
            b.card("bernice_mai");
            assert_eq!(tag_source(&b), root);
        }
        finish_access(&mut b, root);
        let r = &b.game.runner;
        assert_eq!(
            (r.tags, r.credits, b.game.corp.credits),
            if boost == 0 { (2, 4, 6) } else { (0, 0, 5) }
        );
        assert_eq!(installed(&b, root), boost == 0);
        assert_eq!(has(&b.game.corp.discard, root), boost != 0);
    }
}

#[test]
fn sundew_forfeits_income_only_for_a_first_click_run_on_its_own_server() {
    for own in [true, false] {
        let mut b = with_corp_card("sundew");
        let root = live(&mut b, "sundew", "new");
        let pad = install(&mut b, "pad_campaign", "new");
        attack(&mut b, if own { root } else { pad });
        finish(&mut b);
        assert_eq!(b.game.corp.credits, if own { 5 } else { 7 });
    }
}

mod contests;
