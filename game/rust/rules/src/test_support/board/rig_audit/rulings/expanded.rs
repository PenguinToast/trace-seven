//! Cross-card windows from tests/engine/expanded.test.ts. Inspect the
//! resolved pieces and authoritative events before and after interrupted play.
use super::*;

#[test]
fn every_printed_event_operation_resource_and_upgrade_has_a_definition() {
    use trace7_catalog::Kind::{Event, Operation, Resource, Upgrade};
    for id in trace7_catalog::prints() {
        if id.card().set != "heist"
            && matches!(id.card().kind, Event | Operation | Resource | Upgrade)
        {
            assert!(trace7_cards::definition(id).is_some(), "{}", id.name());
        }
    }
}

#[test]
fn enforcement_reclaims_the_stolen_copy_and_uses_only_remaining_tags() {
    ruling!(
        [1135, 1138],
        "IP Enforcement takes the agenda from the Runner, loses old counters, charges X and checks remaining tags"
    );
    let mut b = fixture(Corp);
    let agenda = scored(&mut b, "offworld_office", Runner);
    assert_eq!(b.game.runner.points, 2);
    edit(&mut b, agenda).agenda = 3;
    b.game.runner.tags = 3;
    cast(
        &mut b,
        "ip_enforcement",
        &[Card(agenda), Number(2), Site("new")],
    );
    assert_eq!(b.game.runner.tags, 1);
    assert!(b.game.runner.scored.is_empty());
    assert_eq!(b.game.runner.points, 0);
    assert!(installed(&b, agenda));
    assert_eq!(piece(&b, agenda).agenda, 0);
    assert_eq!(piece(&b, agenda).advancement, 1);
    assert_eq!(b.game.corp.credits, 18);
}

#[test]
fn maintenance_skips_archives_and_applies_the_toll_only_at_the_arrival_server() {
    ruling!(
        [1142],
        "Maintenance Access passes Archives and faces HQ approach effects"
    );
    for site in ["archives", "hq"] {
        let mut b = fixture(Runner);
        live(&mut b, "manegarm_skunkworks", site);
        b.game.runner.credits = 0;
        // Include the click to initiate the action. Its additional cost
        // spends the only remaining click before approaching.
        b.game.runner.clicks = 2;
        cast(&mut b, "maintenance_access", &[]);
        assert_eq!(successful(&b, "hq"), site == "archives");
        assert!(!successful(&b, "archives"));
    }
}

#[test]
fn sabotage_three_cannot_select_a_shortfall_while_either_pile_has_cards() {
    ruling!(
        [1207, 1208, 1209],
        "Sabotage cannot elect a shortage when the other pile still has cards"
    );
    for (hq, rd) in [(1, 4), (4, 1), (0, 1)] {
        let mut b = fixture(Runner);
        grip(&mut b, "hedge_fund", hq);
        deck(&mut b, "ice_wall", rd);
        let id = b.game.runner.identity.uid;
        runner::resource::resolve_effect(&mut b.game, id, trace7_cards::Response::Sabotage(3))
            .unwrap();
        settle(&mut b);
        for _ in 0..12 {
            if done(&b) {
                break;
            }
            let last = b.game.actions().len() - 1;
            b.choose_index(last, None);
        }
        assert!(done(&b));
        assert_eq!(b.game.corp.discard.len(), (hq + rd).min(3));
        assert!(b.game.corp.discard.iter().all(|p| !p.faceup));
        assert!(!b.game.trashed_corp_this_turn);
    }
}

#[test]
fn capture_ends_the_access_limit_but_trashing_keeps_remaining_totals_private() {
    ruling!(
        [1371, 1372, 1373, 1374],
        "Flagship limits additional accesses after payment or trash but stops on capture"
    );
    for capture in [false, true] {
        let mut b = fixture(Runner);
        let grid = live(&mut b, "flagship", "rd");
        live(&mut b, "perfect_recall", "rd");
        let host = capture.then(|| put(&mut b, "cupellation"));
        let twin = put(&mut b, "the_twinning");
        edit(&mut b, twin).power = 2;
        deck(&mut b, "hedge_fund", 3);
        b.run("rd");
        let mut totals = vec![];
        for _ in 0..56 {
            for e in &b.game.activity().events {
                if let Occurrence::Accessed { total, .. } = &e.fact {
                    totals.push(*total);
                }
            }
            if done(&b) {
                break;
            }
            if b.game.accessed_card() == Some(grid) {
                step(
                    &mut b,
                    &[
                        Access(if capture { "ability" } else { "trash" }),
                        Answer(true),
                    ],
                );
            } else {
                step(&mut b, &[Number(2), Card(grid), Access("leave")]);
            }
        }
        assert!(done(&b));
        if let Some(host) = host {
            assert_eq!(piece(&b, grid).host, Some(host));
            assert_eq!(totals, [None, Some(5), Some(5), Some(5), Some(5)]);
        } else {
            assert!(has(&b.game.corp.discard, grid));
            assert_eq!(totals, [None, None]);
        }
        assert_eq!(b.accesses.len(), if capture { 5 } else { 2 });
        assert_eq!(piece(&b, twin).power, 0);
        assert!(!successful(&b, "rd"));
        assert_eq!(b.game.breached, ["rd"]);
    }
}

#[test]
fn temporary_payment_interrupts_the_trash_before_the_grid_leaves_play_only_once() {
    ruling!(
        [1379],
        "Shackleton checks the source of a payment before it is trashed"
    );
    for temporary in [false, true] {
        let mut b = fixture(Runner);
        let grid = live(&mut b, "shackleton_grid", "hq");
        grip(&mut b, "diesel", 5);
        b.game.bad_pub = u8::from(temporary);
        b.game.manual_funding[1] = false;
        complete(&mut b, &[]);
        b.run("hq");
        until(&mut b, &[Card(grid)], |b| {
            b.game
                .actions()
                .iter()
                .any(|a| matches!(a, Action::Encounter(AccessChoice::Trash(_))))
        });
        b.choose(|a| a["access"] == "trash");
        if temporary {
            // The public grid makes temporary credits risky. Accept the
            // warned payment explicitly instead of choosing the pool.
            assert!(
                b.game.funding.is_some(),
                "expected a funding choice, got {:?}",
                b.game.actions()
            );
            exact(&mut b, Action::Funding(1));
            assert_eq!(b.game.side, Corp);
            assert!(installed(&b, grid));
            super::super::super::roots::answer(&mut b, grid, true);
        }
        for _ in 0..48 {
            if done(&b) {
                break;
            }
            assert!(
                !b.game.actions().contains(&Action::Answer(true)),
                "duplicate outside-spend reaction"
            );
            step(&mut b, &[]);
        }
        assert!(done(&b));
        assert!(has(&b.game.corp.discard, grid));
        let left = 5 - 4 * usize::from(temporary);
        assert_eq!(b.game.runner.hand.len(), left);
        b.run("hq");
        complete(&mut b, &[]);
        assert_eq!(b.game.runner.hand.len(), left);
    }
}

#[test]
fn paying_the_on_encounter_unless_clause_preserves_the_next_ice_intervention() {
    ruling!(
        [1196],
        "Paying Funhouse’s unless clause preserves Shred for the next ice"
    );
    let mut b = fixture(Runner);
    let wall = live(&mut b, "palisade", "hq");
    live(&mut b, "funhouse", "hq");
    live(&mut b, "perfect_recall", "hq");
    grip(&mut b, "hedge_fund", 2);
    let event = launch(&mut b, "shred");
    let mut count = 0;
    for _ in 0..48 {
        if done(&b) {
            break;
        }
        if b.game.side == Corp && b.game.prompt.is_some_and(|p| p.source == event) {
            count += 1;
            assert_eq!(b.game.run.as_ref().unwrap().ice, Some(wall));
            exact(&mut b, Action::Answer(false));
        } else {
            step(
                &mut b,
                &[Site("hq"), Mode("take-tag"), Mode("pay"), Answer(false)],
            );
        }
    }
    assert_eq!(count, 1);
    assert!(successful(&b, "hq"));
}

#[test]
fn whitespace_cannot_touch_the_pool_while_only_the_prepaid_second_run_can_spend() {
    let mut b = fixture(Runner);
    live(&mut b, "whitespace", "hq");
    let asset = live(&mut b, "nico_campaign", "new");
    let server = site(&b, asset);
    launch(&mut b, "aircheck");
    until(&mut b, &[Site("hq"), Site(&server), Answer(true)], |b| {
        b.game.accessed_card() == Some(asset)
    });
    assert_eq!(b.game.runner.credits, 19);
    assert_eq!(run::available(&b.game), 4);
    complete(&mut b, &[Access("trash")]);
    assert_eq!(b.game.runner.credits, 19);
    assert!(has(&b.game.corp.discard, asset));
    assert_eq!(run::available(&b.game), 19);
}

#[test]
fn returning_ice_to_hq_discards_its_trojan_and_releases_the_memory() {
    let mut b = fixture(Runner);
    let ice = live(&mut b, "palisade", "hq");
    let trojan = put(&mut b, "botulus");
    assert_eq!(piece(&b, trojan).host, Some(ice));
    b.game.stolen_this_turn = true;
    cast(&mut b, "reprise", &[Card(ice), Answer(false)]);
    assert!(has(&b.game.corp.hand, ice));
    let dead = b
        .game
        .runner
        .discard
        .iter()
        .find(|p| p.uid == trojan)
        .unwrap();
    assert_eq!(dead.host, None);
    assert_eq!(runner::memory(&b.game), 0);
}
