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
        kinds.push(t.step().kind);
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
