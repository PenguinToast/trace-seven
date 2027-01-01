//! Isolate system card behavior from random agenda accesses and identity
//! triggers, while preserving actual scenario placement and turn handling.
use super::super::{
    identity::{hand, top},
    roots::{ability, edit, install, live, piece, site},
};
use super::*;
use crate::{Phase, Uid, run};
use std::collections::BTreeMap;
use trace7_cards::Central::{self, Archives, Hq, Rd};
use trace7_heist::{Outcome::*, System, System::*};

pub(super) fn controlled(h: Attempt) -> Board {
    let mut d = deal(&h, "systems");
    let palisade = id("palisade").unwrap();
    let gamble = id("sure_gamble").unwrap();
    d.corp.identity = id("the_syndicate_profit_over_principle").unwrap();
    d.runner.identity = id("the_catalyst_convention_breaker").unwrap();
    d.corp.cards = BTreeMap::from([(palisade, 40)]);
    d.runner.cards = BTreeMap::from([(gamble, 30)]);
    d.setup.servers.clear();
    if d.setup.system_cards.iter().any(|p| p.lane == "remote1") {
        d.setup.servers.push(trace7_heist::setup::Server {
            id: "remote1",
            ice: vec![],
            root: Some(vec![]),
        });
    }
    d.setup.corp = trace7_heist::setup::Corp {
        credits: 5,
        ..Default::default()
    };
    d.setup.runner.hand = [gamble; 2];
    d.setup.runner.credits = 5;
    d.setup.rig.clear();
    d.setup.rig_power.clear();
    let finale = h.route.job == Job::Hq;
    let mut b = board("systems", h, d);
    if finale {
        b.kind("keep");
    }
    b.kind("keep");
    b.until_action();
    b
}

pub(super) fn finale(runner: &[System], corp: &[System]) -> Board {
    let mut h = first(1, "swift", 1);
    h.route.job = Job::Hq;
    h.route.stage = 4;
    h.route.sites.truncate(runner.len() + corp.len());
    for (site, (&key, result)) in h.route.sites.iter_mut().zip(
        runner
            .iter()
            .map(|s| (s, Stolen))
            .chain(corp.iter().map(|s| (s, Lost))),
    ) {
        site.system = key;
        site.result = Some(result);
    }
    controlled(h)
}

fn systems(b: &Board) -> Value {
    json!(b.game.heist_view(true).unwrap())["systems"].clone()
}
fn used(b: &Board) -> Value {
    systems(b)["used"].clone()
}

#[track_caller]
pub(super) fn end_turn(b: &mut Board) {
    let active = b.game.active;
    for _ in 0..40 {
        if b.game.winner.is_some() || b.game.active != active && b.game.phase == Phase::Action {
            return;
        }
        let menu = b.offers();
        let index = ["end-turn", "continue", "credit"]
            .iter()
            .find_map(|kind| menu.iter().position(|a| a["kind"] == *kind))
            .unwrap_or(0);
        b.choose_index(index, None);
    }
    panic!("unsettled end of turn: {:?}", b.offers())
}

fn ready(runner: &[System], corp: &[System]) -> Board {
    let mut b = finale(runner, corp);
    end_turn(&mut b);
    assert_eq!(b.game.active, Runner);
    b
}

fn on_rig(b: &mut Board, name: &str) -> Uid {
    install(b, name, "")
}

#[track_caller]
fn resolve(b: &mut Board, mut choose: impl FnMut(&Board, &Value) -> bool) {
    b.game.settle().unwrap();
    for _ in 0..96 {
        if b.game.winner.is_some() || b.game.phase == Phase::Action && b.game.run.is_none() {
            return;
        }
        let offers = b.offers();
        let i = offers
            .iter()
            .position(|a| choose(b, a))
            .or_else(|| {
                offers
                    .iter()
                    .position(|a| a["kind"] == "continue" || a["access"] == "leave")
            })
            .unwrap_or(0);
        b.choose_index(i, None)
    }
    panic!("unresolved system question {:?}", b.offers())
}

fn start_run(b: &mut Board, server: &str) {
    b.game.begin_recording();
    run::start(&mut b.game, server, None, trace7_cards::Run::ANY).unwrap();
    b.game.settle().unwrap();
}

fn make_run(b: &mut Board, server: &str, rez: bool) {
    start_run(b, server);
    resolve(b, |_, a| rez && a["kind"] == "rez");
}

fn accesses(b: &mut Board, server: Central) -> usize {
    b.game.begin_recording();
    run::breach_server(&mut b.game, server, false).unwrap();
    b.game.settle().unwrap();
    b.present();
    // An automatic Archives tail journals the accesses but opens no
    // individual decision. This helper counts decisions, as on the table.
    let mut count = 0;
    for _ in 0..96 {
        if b.game.winner.is_some() || b.game.phase == Phase::Action && b.game.run.is_none() {
            return count;
        }
        count += usize::from(
            b.game
                .run
                .as_ref()
                .is_some_and(|r| r.phase == run::Window::Access),
        );
        let menu = b.offers();
        let i = menu
            .iter()
            .position(|a| a["kind"] == "continue" || a["access"] == "leave")
            .unwrap_or(0);
        b.choose_index(i, None);
    }
    panic!("unresolved access {:?}", b.offers())
}

#[test]
fn the_probe_replaces_an_old_loan_with_the_current_breaker_and_uses_canonical_gear_order() {
    let mut h = first(5, "swift", 3);
    h.route.job = Job::Relay;
    h.route.stage = 2;
    let site = h
        .route
        .sites
        .iter_mut()
        .find(|s| s.job == Job::Warehouse)
        .unwrap();
    site.system = Probe;
    site.result = Some(Stolen);
    let mut pin = h.loadout.preset(Job::Relay).unwrap();
    pin[0] = id("sang_kancil").unwrap();
    h.loadout.sideboard = Some(pin);
    assert_eq!(h.probe_host(), Some(pin[0]));
    h.route.job = Job::Hq;
    h.route.stage = 4;
    let makler = id("makler").unwrap();
    let carmen = id("carmen").unwrap();
    for pair in [[makler, carmen], [carmen, makler]] {
        h.loadout.gear = Some(pair);
        assert_eq!(h.probe_host(), Some(makler));
    }
    for s in &mut h.route.sites {
        s.result = Some(Off)
    }
    assert!(h.probe_host().is_none());
}

#[test]
fn only_a_fresh_rez_that_stops_a_run_with_the_patched_breaker_pays_the_probe() {
    let mut b = ready(&[Probe], &[]);
    b.game.corp.credits = 20;
    install(&mut b, "palisade", "hq");
    make_run(&mut b, "hq", true);
    assert_eq!(used(&b), json!([]));
    on_rig(&mut b, "makler");
    make_run(&mut b, "hq", true);
    assert_eq!(used(&b), json!([]));
    let before = b.game.runner.credits;
    let grip = b.game.runner.hand.len();
    for lane in ["rd", "archives"] {
        install(&mut b, "palisade", lane);
        make_run(&mut b, lane, true);
        assert_eq!(used(&b), json!(["probe"]));
        assert_eq!(b.game.runner.credits, before + 5);
        assert_eq!(b.game.runner.hand.len(), grip + 1);
    }
}

#[test]
fn a_successful_run_leaves_the_patched_breaker_ready_for_a_fresh_rez_and_jack_out() {
    let mut b = ready(&[Probe], &[]);
    on_rig(&mut b, "makler");
    b.game.runner.credits = 20;
    install(&mut b, "whitespace", "hq");
    make_run(&mut b, "hq", true);
    assert!(
        b.game
            .this_turn
            .successful
            .servers()
            .iter()
            .any(|s| s == "hq")
    );
    assert_eq!(used(&b), json!([]));
    install(&mut b, "whitespace", "rd");
    start_run(&mut b, "rd");
    let mut jack = false;
    resolve(&mut b, |b, a| {
        if a["kind"] == "jack-out" {
            assert_eq!(systems(b)["probe"]["live"], true);
            jack = true;
            true
        } else {
            a["kind"] == "rez"
        }
    });
    assert!(jack);
    assert_eq!(used(&b), json!(["probe"]));
}

#[test]
fn the_first_rez_during_a_run_refunds_the_corp_only_once_per_turn() {
    let mut b = ready(&[], &[Probe]);
    b.game.corp.credits = 20;
    let hq = install(&mut b, "palisade", "hq");
    b.game.rez(hq, 3).unwrap();
    b.game.settle().unwrap();
    assert_eq!(used(&b), json!([]));
    for server in ["rd", "archives"] {
        install(&mut b, "palisade", server);
        make_run(&mut b, server, true);
        assert_eq!(used(&b), json!(["probe"]));
    }
    assert_eq!(b.game.corp.credits, 13);
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(used(&b), json!([]));
}

#[test]
fn only_stolen_hardware_is_active_on_the_next_job_and_skipped_upgrades_wait_for_hq() {
    let one = first(1, STARTER, 1);
    let skipped = one
        .route
        .sites
        .iter()
        .find(|s| s.job == Job::Exchange)
        .unwrap()
        .system;
    let two = next(one, Stolen, Some(Job::Lab));
    let mut prep = controlled(two.clone());
    assert_eq!(accesses(&mut prep, Hq), 2);
    assert_eq!(systems(&prep)["corp"], json!([]));
    let three = next(two, Off, Some(Job::Relay));
    assert_eq!(systems(&controlled(three.clone()))["corp"], json!([]));
    let end = controlled(next(three, Off, None));
    assert_eq!(systems(&end)["runner"], json!(["switchboard"]));
    assert_eq!(systems(&end)["corp"], json!([skipped]));
}

#[test]
fn switchboard_stacks_with_docklands_pass_and_index_recharges_independently() {
    let mut b = ready(&[Switchboard, Index], &[]);
    on_rig(&mut b, "docklands_pass");
    let credits = b.game.runner.credits;
    assert_eq!(accesses(&mut b, Hq), 3);
    assert_eq!(b.game.runner.credits, credits + 2);
    assert_eq!(used(&b), json!(["switchboard"]));
    assert_eq!(accesses(&mut b, Rd), 2);
    assert_eq!(accesses(&mut b, Hq), 1);
    assert_eq!(accesses(&mut b, Rd), 1);
    assert_eq!(b.game.runner.credits, credits + 4);
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(used(&b), json!([]));
    let before = b.game.runner.credits;
    assert_eq!(accesses(&mut b, Rd), 2);
    assert_eq!(accesses(&mut b, Hq), 3);
    assert_eq!(b.game.runner.credits, before + 4);
}

#[test]
fn afterimage_records_centrals_and_spends_its_bonus_on_one_repeat() {
    let mut b = ready(&[Afterimage, Index], &[]);
    let available = |b: &Board| systems(b)["repeatTargets"].clone();
    assert_eq!(accesses(&mut b, Archives), 0);
    assert_eq!(available(&b), json!([]));
    assert_eq!(accesses(&mut b, Rd), 2);
    assert_eq!(available(&b), json!(["rd"]));
    assert_eq!(accesses(&mut b, Hq), 1);
    assert_eq!(available(&b), json!(["hq", "rd"]));
    let credits = b.game.runner.credits;
    assert_eq!(accesses(&mut b, Rd), 3);
    assert_eq!(b.game.runner.credits, credits + 2);
    assert_eq!(available(&b), Value::Null);
    assert_eq!(accesses(&mut b, Hq), 1);
    assert_eq!(b.game.runner.credits, credits + 2);
    end_turn(&mut b);
    end_turn(&mut b);
    assert_eq!(available(&b), json!([]));
    assert_eq!(accesses(&mut b, Hq), 1);
    assert_eq!(accesses(&mut b, Hq), 3);
}

#[test]
fn crosslink_refunds_one_archives_breach_afterimage_counts_a_failed_run() {
    let mut b = ready(&[Crosslink], &[Afterimage]);
    live(&mut b, "palisade", "hq");
    let corp = b.game.corp.credits;
    let cash = b.game.runner.credits;
    let clicks = b.game.runner.clicks;
    make_run(&mut b, "hq", false);
    assert!(b.game.this_turn.successful.servers().is_empty());
    assert_eq!(b.game.corp.credits, corp);
    for _ in 0..2 {
        make_run(&mut b, "archives", false);
        assert_eq!(b.game.corp.credits, corp + 3);
        assert_eq!(b.game.runner.credits, cash + 1);
        assert_eq!(b.game.runner.clicks, clicks + 1);
    }
    assert_eq!(used(&b), json!(["crosslink", "afterimage"]));
}

mod prices;
mod rewards;
