//! Live Runner decisions, including their consequences. The list is supplied
//! explicitly just as in tests/ai/aiRunner.test.ts, without a Corp list.
use super::*;
use crate::tests::pilot::{Pilot, registered};
use serde_json::{Value, json};
use trace7_rules::{Phase, Side::Runner, id};

fn pilot(deck: &str, mut setup: Value) -> Pilot {
    let seat = setup.as_object_mut().unwrap();
    seat.insert("side".into(), json!("runner"));
    seat.entry("clicks").or_insert(json!(4));
    for (side, identity, filler) in [
        ("corp", "the_syndicate_profit_over_principle", "hedge_fund"),
        ("runner", "the_catalyst_convention_breaker", "sure_gamble"),
    ] {
        let player = seat
            .entry(side)
            .or_insert(json!({}))
            .as_object_mut()
            .unwrap();
        player.entry("identity").or_insert(json!(identity));
        player.entry("credits").or_insert(json!(30));
        player
            .entry("deck")
            .or_insert(json!([]))
            .as_array_mut()
            .unwrap()
            .extend(std::iter::repeat_n(json!(filler), 8));
    }
    let mut p = Pilot::open(setup);
    p.game.turn = 1;
    p.game.serial = 2;
    p.game.goal = 6;
    p.game.corp.clicks = 4;
    p.game.phase = Phase::Action;
    p.own = registered(deck);
    p
}

/// Match the source fixtures' installation and rez checks before
/// using the seat-limited observation to quote any access.
pub(in crate::runner) fn access_position(setup: Value) -> Pilot {
    let mut p = pilot("spar-shaper", setup.clone());
    p.own.clear();
    let installed = |expected: &Value, cards: &[trace7_rules::Piece]| {
        let Some(placements) = expected.as_array() else {
            return;
        };
        assert_eq!(placements.len(), cards.len());
        let mut remaining: Vec<_> = cards.iter().collect();
        for placement in placements {
            let name = placement
                .as_str()
                .or_else(|| placement["id"].as_str())
                .unwrap();
            let print = id(name).unwrap();
            let rezzed = placement["rezzed"].as_bool();
            let index = remaining
                .iter()
                .position(|p| p.id == print && rezzed.is_none_or(|expected| p.rezzed == expected))
                .unwrap_or_else(|| panic!("missing installation {name} with rezzed={rezzed:?}"));
            remaining.swap_remove(index);
        }
    };
    installed(&setup["rig"], &p.game.rig);
    for site in setup["servers"].as_array().into_iter().flatten() {
        let s = p.game.server(site["id"].as_str().unwrap()).unwrap();
        installed(&site["root"], &s.root);
        installed(&site["ice"], &s.ice);
    }
    p
}

/// The Runner makes every choice until the action resolves. The Corp passes
/// priority or takes the first mandatory answer as the source driver does.
fn settle(p: &mut Pilot) {
    for _ in 0..100 {
        if p.game.phase == Phase::Action || p.game.winner.is_some() {
            return;
        }
        if p.game.side == Runner {
            p.step();
        } else {
            let mut menu = p.game.actions();
            if menu.contains(&Action::Continue) {
                p.pass();
            } else {
                p.apply(menu.remove(0));
            }
        }
    }
    panic!("Runner action stalled at {:?}", p.game.phase)
}

fn check_asset(deck: &str, level: u8, asset: &str, corp: i16, short: i16, paid: i16) {
    let mut p = pilot(
        deck,
        json!({
            "corp":{"credits":corp},
            "runner":{"credits":short,"hand":vec!["unity";4]},
            "servers":[{"id":"remote1","root":[{"id":asset,"rezzed":true}]}]
        }),
    );
    p.level = level;
    let target = &p.game.server("remote1").unwrap().root[0];
    assert!(target.rezzed);
    let uid = target.uid;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits = paid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
}

#[test]
fn medium_checks_the_trash_fee_before_attacking_a_known_asset() {
    check_asset("spar-shaper", 1, "wage_workers", 30, 3, 4);
}

#[test]
fn hard_denies_a_live_income_asset_only_when_it_can_pay_for_the_trash() {
    check_asset("spar-criminal", ARCHITECT, "nico_campaign", 2, 1, 6);
}

#[test]
fn medium_needs_both_the_barrier_break_and_known_steal_fee() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "runner":{"credits":5,"hand":vec!["unity";4]},
            "rig":["cleaver"],
            "servers":[{"id":"remote1","ice":["ablative_barrier"],
                "root":["bellona"]}]
        }),
    );
    p.level = 1;
    p.game.server_mut("remote1").unwrap().root[0].faceup = true;
    let site = p.game.server("remote1").unwrap();
    assert!(site.ice[0].rezzed);
    let uid = site.root[0].uid;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits = 6;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn reach_gamble_before_installing_setup_using_the_available_income_source() {
    for job in [false, true] {
        let mut p = pilot(
            "depthsounder",
            json!({
                "runner":{"credits":4,"hand":["dzmz_optimizer","sure_gamble"]},
                "rig":if job {json!([{"id":"telework_contract","counters":{"credit":9}}])} else {json!([])}
            }),
        );
        let gamble = p.game.handle(&p.game.runner.hand[1]);
        let first = p.step();
        if job {
            assert_eq!(first.id, Some(id("telework_contract").unwrap()));
        } else {
            assert_eq!(first.kind, "credit");
        }
        settle(&mut p);
        assert_eq!(p.pick().card, Some(gamble));
    }
}

#[test]
fn optional_damage_is_only_accepted_with_enough_cards_to_survive_the_ice() {
    for grip in [2, 3] {
        let mut p = pilot(
            "nightshift",
            json!({
                "corp":{"deck":["send_a_message"]},
                "runner":{"hand":vec!["sure_gamble";grip]},
                "servers":[{"id":"rd","ice":["semak_samun"]}]
            }),
        );
        let agenda = p.game.corp.deck[0].uid;
        assert!(p.game.server("rd").unwrap().ice[0].rezzed);
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.winner, None);
        assert_eq!(
            p.game.runner.scored.iter().any(|c| c.uid == agenda),
            grip == 3
        );
    }
}

#[test]
fn blocked_centrals_prevent_an_empty_archives_setup_run_for_a_combo() {
    for name in ["deep_dive", "chain_reaction"] {
        let mut p = pilot(
            "spar-shaper",
            json!({
                "corp":{"hand":["hedge_fund"]},
                "runner":{"credits":4,"hand":["sure_gamble","sure_gamble",name]},
                "servers":[{"id":"rd","ice":["maskirovka"]},{"id":"hq","ice":["maskirovka"]}]
            }),
        );
        for site in ["rd", "hq"] {
            assert!(p.game.server(site).unwrap().ice[0].rezzed);
        }
        p.own = List::from([(id(name).unwrap(), 1), (id("sure_gamble").unwrap(), 2)]);
        assert_eq!(p.pick().kind, "credit", "{name}");
    }
}

#[test]
fn a_plain_rd_breach_repeats_only_when_its_top_card_was_removed() {
    for steal in [false, true] {
        let mut p = pilot(
            "spar-shaper",
            json!({
                "corp":{"deck":[if steal {"offworld_office"} else {"hedge_fund"}]},
                "runner":{"hand":vec!["unity";4]},
            }),
        );
        let top = p.game.corp.deck[0].uid;
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.runner.scored.iter().any(|c| c.uid == top), steal);
        assert_eq!(p.memory.runs.fresh_rd(), Some(steal));
        assert_eq!(p.pick().server.as_deref() == Some("rd"), steal);
    }
}

#[test]
fn budget_an_ice_hit_and_the_next_steal_even_with_virus_counters_to_spend() {
    for grip in [4, 5] {
        let mut p = pilot(
            "nrdb92519",
            json!({
                "corp":{"identity":"au_co_the_gold_standard_in_clones","deck":["fujii_asset_retrieval"]},
                "runner":{"hand":vec!["sure_gamble";grip]},
                "rig":[{"id":"audrey_v2","counters":{"virus":2}}],
                "servers":[{"id":"rd","ice":["semak_samun"]}]
            }),
        );
        let top = p.game.corp.deck[0].uid;
        assert!(p.game.server("rd").unwrap().ice[0].rezzed);
        p.apply(Action::Run("rd".into()));
        settle(&mut p);
        assert_eq!(p.game.winner, None);
        assert_eq!(p.game.runner.scored.iter().any(|c| c.uid == top), grip == 5);
        assert_eq!(p.game.runner.hand.len(), if grip == 5 { 0 } else { grip });
    }
}

#[test]
fn the_last_ice_hit_can_make_access_to_an_advanced_root_lethal() {
    let mut p = pilot(
        "nightshift",
        json!({
            "corp":{"identity":"jinteki_restoring_humanity"},
            "runner":{"hand":vec!["sure_gamble";3]},
            "servers":[{"id":"remote1","ice":["tithe"],"root":[{"id":"urtica_cipher","counters":{"advancement":1}}]}]
        }),
    );
    assert!(p.game.server("remote1").unwrap().ice[0].rezzed);
    assert_eq!(p.pick().kind, "draw");
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 2);
    assert_eq!(p.game.winner, None);
    p.game.runner.deck.clear();
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
}

#[test]
fn without_a_stack_to_refill_from_contest_the_corp_game_point() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "corp":{"identity":"jinteki_restoring_humanity","scored":["send_a_message","sericulture_expansion"]},
            "runner":{"hand":["sure_gamble"]},
            "servers":[{"id":"remote1","root":[{"id":"sericulture_expansion","counters":{"advancement":2}}]}]
        }),
    );
    p.game.runner.deck.clear();
    p.game.corp.points = 5;
    let prize = p.game.server("remote1").unwrap().root[0].uid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
}

#[test]
fn after_checking_a_lethal_asset_draw_cover_if_its_trash_is_out_of_reach() {
    let mut p = pilot(
        "spar-shaper",
        json!({
            "corp":{"identity":"weyland_consortium_built_to_last","hand":["hedge_fund"]},
            "runner":{"credits":0,"hand":["carmen","unity"]},
            "servers":[{"id":"remote1","root":[{"id":"clearinghouse","counters":{"advancement":3}}]}]
        }),
    );
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    p.game.runner.clicks = 1;
    assert_eq!(p.step().kind, "draw");
    assert_eq!(p.game.runner.hand.len(), 3);
}

#[test]
fn on_the_last_click_let_click_loss_fire_and_keep_the_steal_fee() {
    let mut p = pilot(
        "starter-runner",
        json!({
            "clicks":1,
            "runner":{"credits":5,"scored":["offworld_office","offworld_office"]},
            "rig":["gordian_blade"],
            "servers":[{"id":"remote1","ice":["enigma"],"root":["napd_contract"]}]
        }),
    );
    p.opponent = List::from([
        (id("enigma").unwrap(), 1),
        (id("napd_contract").unwrap(), 1),
    ]);
    let site = p.game.server_mut("remote1").unwrap();
    site.root[0].faceup = true;
    assert!(site.ice[0].rezzed);
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.winner, Some(Runner));
    assert_eq!(p.game.runner.credits, 0);
}

mod access;
mod access_trace;
mod allocation;
mod alternate;
mod caissa;
mod denial;
mod development;
mod economy;
mod follow;
mod funding;
mod heist;
mod historical_breakers;
mod historical_damage;
mod hosted_ice;
mod pairs;
mod pinhole;
mod prices;
mod reboot;
mod remote;
mod run_funding;
mod run_horizon;
mod runs;
mod scouting;
mod tags;
mod trace_passage;

#[test]
fn pay_only_for_conditional_stops_that_are_live_at_the_current_threat() {
    for (scored, price) in [(0, 3), (1, 6), (2, 9)] {
        let mut p = pilot(
            "spar-criminal",
            json!({
                "corp":{"identity":"nbn_reality_plus","scored":vec!["offworld_office";scored]},
                "runner":{"credits":12},
                "servers":[{"id":"remote1","ice":["n_pot"],"root":["offworld_office"]}]
            }),
        );
        let site = p.game.server("remote1").unwrap();
        assert!(site.ice[0].rezzed);
        let uid = site.root[0].uid;
        p.apply(Action::Run("remote1".into()));
        settle(&mut p);
        assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
        assert_eq!(p.game.runner.credits, 12 - price);
    }
}

#[test]
fn install_a_matching_breaker_during_an_encounter_instead_of_a_different_program() {
    let mut p = pilot(
        "depthsounder",
        json!({
            "runner":{"deck":["gauss","azimat","carmen"],"hand":vec!["stargate";5]},
            "rig":["self_modifying_code"],
            "servers":[{"id":"remote1","ice":["palisade"],"root":[{"id":"offworld_office","counters":{"advancement":1}}]}]
        }),
    );
    let code = p.game.rig[0].uid;
    let breaker = p.game.runner.deck[0].uid;
    let site = p.game.server("remote1").unwrap();
    assert!(site.ice[0].rezzed);
    let uid = site.root[0].uid;
    p.apply(Action::Run("remote1".into()));
    settle(&mut p);
    assert!(p.game.runner.discard.iter().any(|c| c.uid == code));
    assert!(p.game.rig.iter().any(|c| c.uid == breaker));
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
}

mod result;
mod root_rezzes;

mod boundary;
mod credit_denial;

mod denied_score;
mod grinder;
mod survival;

mod central_memory;
mod combos;
mod last_access;
mod optional;
mod server_replies;

mod short_grip;
