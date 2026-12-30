//! Timing, credit floors and the end of the Corp turn matter more
//! than the isolated face value of an asset.
use super::office::*;
use crate::tests::pilot::Pilot;
use serde_json::json;
use trace7_rules::{
    Action, Phase,
    Side::{Corp, Runner},
};

fn advance(bank: i16, clicks: u8, active: bool) -> (bool, bool, Vec<&'static str>) {
    let mut t = Office::prepared(Pilot::open(json!({
        "side":"corp", "clicks":clicks,
        "corp":{"identity":"the_syndicate_profit_over_principle","credits":bank,"deck":vec!["hedge_fund";8]},
        "runner":{"identity":"the_catalyst_convention_breaker","credits":30,"deck":vec!["sure_gamble";8]},
        "servers":[
            {"id":"remote1","root":["stoke_the_embers"]},
            {"id":"remote2","root":[{"id":"wage_workers","rezzed":active}]},
            {"id":"remote3","root":[{"id":"working_prototype","rezzed":true,"counters":{"power":4}}]}
        ]
    })));
    t.opponent = pool(&[("sure_gamble", 3)]);
    let target = t.game.server("remote1").unwrap().root[0].uid;
    let worker = t.game.server("remote2").unwrap().root[0].uid;
    let mut kinds = Vec::new();
    for _ in 0..40 {
        if t.game.active != Corp || t.game.winner.is_some() {
            break;
        }
        if t.game.can_combine() {
            t.game.combine().unwrap();
        }
        if t.game.side == Runner {
            t.pass();
            continue;
        }
        kinds.push(t.step().kind.key());
    }
    (t.scored(target), t.piece(worker).rezzed, kinds)
}
#[test]
fn fund_the_repeated_advance_before_spending_a_click_on_income() {
    let (score, _, actions) = advance(6, 3, false);
    assert!(score, "{actions:?}");
    assert_eq!(
        &actions[..6],
        ["rez", "advance", "advance", "advance", "advance", "score"]
    );
    assert!(advance(4, 3, true).0);
    assert_eq!(advance(5, 3, false).2[0], "ability");
    assert!(!advance(6, 2, false).1);
}

fn open_turn(level: u8, n: usize, assets: &[&str]) -> usize {
    let mut t = Office::standard();
    t.level = level;
    if level < 2 {
        t.opponent.clear();
    }
    for _ in 0..n {
        t.add("hedge_fund");
    }
    for asset in assets {
        t.live(asset, "new");
    }
    t.game.reopen_response(Runner).unwrap();
    t.game.phase = Phase::Start;
    for _ in 0..32 {
        if t.game.phase == Phase::Action || t.game.phase == Phase::Response && t.game.can_combine()
        {
            return t.game.corp.hand.len();
        }
        if t.game.side == Corp {
            t.step();
        } else {
            t.apply(Action::Continue);
        }
    }
    panic!("unsettled open turn {:?}", t.game.actions());
}

#[test]
fn optional_draws_share_space_and_reserve_the_mandatory_draw_at_every_level() {
    for level in 0..=2 {
        for (n, assets) in [
            (3, &["federal_fundraising", "csr_campaign"][..]),
            (4, &["federal_fundraising"][..]),
            (4, &["csr_campaign"][..]),
            (4, &["reboot_cdo_portfolio"][..]),
            (4, &["reboot_nootropics_campaign"][..]),
            (3, &["reboot_cdo_portfolio"][..]),
            (3, &["reboot_nootropics_campaign"][..]),
            (2, &["federal_fundraising", "csr_campaign"][..]),
        ] {
            assert_eq!(open_turn(level, n, assets), 5, "{level} {n} {assets:?}");
        }
    }
}

#[test]
fn optional_subroutine_draws_use_the_quoted_quantity_and_reserve_rd() {
    use trace7_rules::observation::Interaction;
    for (ice, count) in [("sleipnir", 1), ("unsmiling_tsarevna", 2)] {
        for (remaining, draw) in [(0, false), (1, false), (8, true)] {
            let mut t = Office::standard();
            t.live(ice, "hq");
            for _ in 0..4 {
                t.add("sure_gamble");
            }
            t.game.corp.deck.truncate(remaining);
            let mut answered = false;
            super::secure::run_with(&mut t, "hq", |t| {
                let offer = t.step();
                if let Some(Interaction::OptionalDraw(n)) = offer.interaction {
                    assert_eq!(n, count);
                    assert_eq!(offer.answer, Some(draw), "{ice} with {remaining} in R&D");
                    answered = true;
                }
            });
            assert!(answered);
            assert_eq!(t.game.winner, None);
            assert_eq!(
                t.game.corp.hand.len(),
                if draw { usize::from(count) } else { 0 }
            );
        }
    }
}

#[test]
fn complete_either_half_of_a_remote_with_one_click_left_to_collect_income() {
    for ice in [true, false] {
        let mut t = Office::listed(&[("red_team", 3)]);
        t.game.corp.credits = 1;
        let mine = t.put("regolith_mining_license", "new");
        t.put("palisade", &t.site(mine));
        let half = t.put(
            if ice {
                "tiered_subscription"
            } else {
                "palisade"
            },
            "new",
        );
        let card = t.add(if ice {
            "drafter"
        } else {
            "tiered_subscription"
        });
        let income = t.add("fully_operational");
        t.own = pool(&[
            ("fully_operational", 2),
            ("regolith_mining_license", 1),
            ("tiered_subscription", 1),
            ("palisade", if ice { 1 } else { 2 }),
            ("drafter", u16::from(ice)),
        ]);
        t.game.corp.clicks = 2;
        let first = t.pick();
        assert_eq!(
            first.card,
            t.handle(card),
            "{ice} {} {:?}",
            first.kind,
            first.server
        );
        assert_eq!(first.server, Some(t.site(half)));
        t.game.corp.clicks = 1;
        assert_eq!(t.pick().card, t.handle(income));
    }
}

#[test]
fn protect_three_remotes_unless_a_fourth_unlocks_an_advancement_operation() {
    let mut t = Office::listed(&[("red_team", 3)]);
    t.game.corp.credits = 1;
    t.game.corp.clicks = 2;
    let mines = (0..3)
        .map(|_| t.put("regolith_mining_license", "new"))
        .collect::<Vec<_>>();
    for &mine in &mines {
        t.put("palisade", &t.site(mine));
    }
    let lane = t.put("drafter", "new");
    let asset = t.add("tiered_subscription");
    let income = t.add("fully_operational");
    let flood = t.copy("flood_the_market");
    t.game.corp.discard.push(flood);
    t.own = pool(&[
        ("fully_operational", 2),
        ("flood_the_market", 1),
        ("regolith_mining_license", 3),
        ("tiered_subscription", 1),
        ("palisade", 3),
        ("drafter", 1),
    ]);
    assert_eq!(t.pick().card, t.handle(income));
    let c = &mut t.game.corp;
    c.hand.push(c.discard.pop().unwrap());
    let next = t.pick();
    assert_eq!(next.card, t.handle(asset));
    assert_eq!(next.server, Some(t.site(lane)));
    let c = &mut t.game.corp;
    c.discard.push(c.hand.pop().unwrap());
    assert_eq!(t.pick().card, t.handle(income));
    let room = t.site(mines[0]);
    let mine = t.game.server_mut(&room).unwrap().root.pop().unwrap();
    t.game.corp.discard.push(mine);
    assert_eq!(t.pick().card, t.handle(asset));
}

#[test]
fn store_a_spare_click_for_a_score_from_hand_next_turn() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 7;
    let tool = t.add("bass_ch1r180g4");
    assert_eq!(
        t.act().id,
        Some(trace7_rules::id("bass_ch1r180g4").unwrap())
    );
    let target = t.add("project_atlas");
    t.turn(3);
    assert!(t.scored(target));
    assert!(t.game.corp.discard.iter().any(|p| p.uid == tool));
}

#[test]
fn develop_a_global_run_stop_when_tags_are_live() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 7;
    t.game.runner.tags = 1;
    t.add("b_1001");
    assert_eq!(t.step().id, Some(trace7_rules::id("b_1001").unwrap()));
}

#[test]
fn develop_score_rewards_and_selectable_turn_income_on_an_empty_remote() {
    for id in [
        "phat_gioan_baotixita",
        "the_powers_that_be",
        "wall_to_wall",
        "federal_fundraising",
        "magistrate_revontulet",
        "sundew",
        "reboot_jackson_howard",
    ] {
        let mut t = Office::standard();
        t.game.corp.clicks = 1;
        t.game.corp.credits = 7;
        let goal = t.add(id);
        assert_eq!(t.pick().card, t.handle(goal), "{id}");
    }
}

#[test]
fn buy_funded_tag_transfers_without_wasting_extra_tags() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 7;
    t.game.runner.tags = 3;
    let goal = t.add("bigger_picture");
    t.game.runner.credits = 0;
    assert_ne!(t.pick().card, t.handle(goal));
    t.game.runner.credits = 6;
    assert_eq!(t.pick().card, t.handle(goal));
    t.step();
    for _ in 0..12 {
        if t.game.runner.credits == 0 {
            break;
        }
        t.step();
    }
    assert_eq!((t.game.runner.tags, t.game.runner.credits), (1, 0));
}

#[test]
fn a_multi_click_reveal_pays_only_for_cards_left_in_hq() {
    let mut t = Office::standard();
    t.game.corp.hand.clear();
    t.game.corp.clicks = 2;
    t.game.corp.credits = 5;
    let gift = t.add("celebrity_gift");
    t.add("psychographics");
    t.add("psychographics");
    assert_ne!(t.pick().card, t.handle(gift));
    t.add("psychographics");
    t.add("psychographics");
    assert_eq!(t.pick().card, t.handle(gift));
    t.act();
    assert_eq!(t.game.corp.credits, 10);
}

#[test]
fn fund_revealed_income_in_a_bare_room_and_keep_the_iced_room_for_scoring() {
    let mut t = Office::standard();
    t.game.corp.clicks = 1;
    t.game.corp.credits = 7;
    t.put("ice_wall", "new");
    t.put("ice_wall", "new");
    let income = t.add("commercial_bankers_group");
    let prior = t.handle(income);
    let action = t.act();
    assert_eq!(action.card, prior);
    assert_eq!(action.server.as_deref(), Some("new"));
}

#[test]
fn keep_the_best_guard_for_an_agenda_and_use_the_spare_for_development() {
    for print in [
        "moon_pool",
        "charlotte_cacador",
        "nico_campaign",
        "regolith_mining_license",
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 10;
        t.game.corp.clicks = 1;
        t.roll = Some(0.99);
        t.own = pool(&[(print, 3), ("ice_wall", 3), ("send_a_message", 1)]);
        let spare = t.put("ice_wall", "new");
        let main = t.put("ice_wall", "new");
        t.put("ice_wall", &t.site(main));
        t.add("send_a_message");
        let asset = t.add(print);
        let action = t.pick();
        assert_eq!(action.card, t.handle(asset), "{print} {:?}", action.kind);
        assert_eq!(action.server, Some(t.site(spare)), "{print}");
    }
}

#[test]
fn count_only_defense_that_can_be_funded_alongside_the_asset() {
    for (held, affordable, protected) in [
        (false, false, true),
        (true, false, false),
        (true, true, true),
    ] {
        let mut t = Office::standard();
        t.game.corp.credits = 5;
        t.game.corp.clicks = 1;
        let wall = t.live("ice_wall", "new");
        let second = t.put(
            if affordable {
                "ice_wall"
            } else {
                "heimdall_2_0"
            },
            "new",
        );
        if held {
            t.add("send_a_message");
        }
        let asset = t.add("nico_campaign");
        let action = t.pick();
        assert_eq!(action.card, t.handle(asset));
        let expected = if !protected {
            "new".to_owned()
        } else if held {
            t.site(second)
        } else {
            t.site(wall)
        };
        assert_eq!(action.server, Some(expected), "{held} {affordable}");
    }
}

#[test]
fn a_bank_can_survive_a_trash_threat_behind_a_paid_stop() {
    let mut t = Office::standard();
    t.game.corp.credits = 10;
    t.game.corp.clicks = 1;
    t.rig("gourmand");
    let guard = t.live("ice_wall", "new");
    let income = t.add("regolith_mining_license");
    // Drawing may still beat installing. The bank is only worth
    // considering if it can survive the Runner's free trash.
    let v = t.observe();
    let (_, values) = crate::ranked(&v, &t.memory, t.context()).unwrap();
    let value = |site: &str| {
        let i = v
            .offers
            .iter()
            .position(|a| a.card == t.handle(income) && a.server.as_deref() == Some(site))
            .unwrap();
        values[i]
    };
    assert_eq!(value("new"), 0.);
    assert!(value(&t.site(guard)) > 0.);
}

#[test]
fn pay_for_the_asset_and_spare_ice_then_reassess_the_last_room() {
    for bank in [8, 9] {
        let mut t = Office::standard();
        t.game.corp.credits = bank;
        t.game.corp.clicks = 1;
        let wall = t.live("ice_wall", "new");
        t.live("ice_wall", &t.site(wall));
        let spare = t.put("boto", "new");
        t.add("send_a_message");
        let asset = t.add("moon_pool");
        let first = t.pick();
        assert_eq!(first.card, t.handle(asset));
        if bank == 8 {
            assert_eq!(first.server.as_deref(), Some("new"));
        } else {
            assert_eq!(first.server, Some(t.site(spare)));
            t.put("nico_campaign", &t.site(spare));
            assert_eq!(t.pick().server.as_deref(), Some("new"));
        }
    }
}

#[test]
fn avoid_an_operation_when_the_runner_can_grant_no_effect() {
    for (publicity, rig, grant_publicity) in [(0, true, true), (1, false, false)] {
        let mut t = Office::standard();
        t.game.bad_pub = publicity;
        if rig {
            t.rig("mimic");
        }
        let op = t.add("scapegoat");
        assert_ne!(t.pick().card, t.handle(op));
        // A human can still play the card. The Runner should grant the
        // blank alternative, preserving all publicity and installed cards.
        let key = t.handle(op);
        t.choose(|a| a.kind == "play" && a.card == key);
        let v = t.observe();
        assert_eq!(v.side, trace7_rules::Side::Runner);
        let i = crate::choose(&v, crate::ARCHITECT).unwrap();
        assert_eq!(v.offers[i].answer, Some(grant_publicity));
        let command = t.game.actions()[i].clone();
        t.apply(command);
        t.settle();
        assert_eq!(t.game.bad_pub, publicity);
        assert_eq!(!t.game.rig.is_empty(), rig);
    }
}

#[test]
fn price_the_whole_exposed_resource_row_and_the_runners_veto() {
    for (publicity, resources) in [(0, true), (1, true), (1, false)] {
        let mut t = Office::new();
        t.game.bad_pub = publicity;
        t.game.runner.tags = 1;
        t.game.corp.credits = 5;
        if resources {
            t.rig("professional_contacts");
            t.rig("kati_jones");
        }
        let op = t.add("the_all_seeing_i");
        let key = t.handle(op);
        if publicity == 0 {
            assert_eq!(t.step().card, key);
            t.settle();
            assert!(t.game.rig.is_empty());
        } else {
            if !resources {
                assert_ne!(t.pick().card, key);
            }
            t.choose(|a| a.kind == "play" && a.card == key);
            let v = t.observe();
            assert_eq!(v.side, Runner);
            let i = crate::choose(&v, crate::ARCHITECT).unwrap();
            assert_eq!(v.offers[i].answer, Some(resources));
            let command = t.game.actions()[i].clone();
            t.apply(command);
            t.settle();
            assert_eq!(t.game.bad_pub, if resources { 0 } else { 1 });
            assert_eq!(!t.game.rig.is_empty(), resources);
        }
    }
}

#[test]
fn spend_the_double_only_for_live_rez_savings_and_select_the_expensive_ice() {
    let mut t = Office::new();
    t.game.corp.credits = 5;
    let op = t.add("shoot_the_moon");
    let cheap = t.put("ice_wall", "hq");
    let hq = t.put("tollbooth", "hq");
    let rd = t.put("tollbooth", "rd");
    let key = t.handle(op);
    assert_ne!(t.pick().card, key);
    t.game.runner.tags = 2;
    assert_eq!(t.step().card, key);
    t.settle();
    assert!(!t.game.piece(cheap).unwrap().rezzed);
    assert!(t.game.piece(hq).unwrap().rezzed);
    assert!(t.game.piece(rd).unwrap().rezzed);
    assert_eq!(t.game.corp.credits, 2);
}

#[test]
fn preserve_a_live_tag_payoff_over_a_marginal_operation() {
    for name in ["the_all_seeing_i", "shoot_the_moon"] {
        let mut t = Office::new();
        t.game.corp.credits = 5;
        t.game.runner.tags = 2;
        t.put("tollbooth", "hq");
        t.put("tollbooth", "rd");
        t.rig("professional_contacts");
        t.rig("kati_jones");
        for filler in [
            "project_beale",
            "project_atlas",
            "hedge_fund",
            "beanstalk_royalties",
            "scorched_earth",
        ] {
            t.add(filler);
        }
        let op = t.add(name);
        t.game.phase = Phase::Discard;
        t.game.corp.clicks = 0;
        assert_ne!(t.pick().card, t.handle(op));
    }
}
