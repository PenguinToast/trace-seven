//! tests/ai/runnerGrinder.test.ts, with actual purchases and punitive
//! damage settling through the ordinary run and access windows.
use super::{historical_damage::listed_position, *};
/// These references start at the actual access. Reach it through a legal
/// run, preserving the remaining actions and explicitly passing movement.
fn access(p: &mut Pilot, site: &str) {
    p.game.runner.clicks += 1;
    p.apply(Action::Run(site.to_owned()));
    for _ in 0..16 {
        let menu = p.game.actions();
        if !menu.contains(&Action::Continue) || p.game.run.is_none() {
            break;
        }
        p.pass();
    }
    settle(p);
}

const GRINDER: &[(&str, u16)] = &[
    ("hostile_infrastructure", 2),
    ("bio_ethics_association", 2),
    ("neural_emp", 3),
    ("shock", 2),
];

#[test]
fn a_second_hostile_source_and_the_trashed_copy_each_deal_damage() {
    let mut p = listed_position(
        json!({"corp":{"identity":"jinteki_potential_unleashed"},"runner":{"hand":["sure_gamble"]},"servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]},{"id":"remote2","root":[{"id":"hostile_infrastructure","rezzed":true}]}]}),
        GRINDER,
    );
    let uid = p.game.server("remote1").unwrap().root[0].uid;
    access(&mut p, "remote1");
    assert!(p.game.installed().any(|c| c.uid == uid));
    let mut diesel = p.game.corp.deck.pop().unwrap();
    diesel.id = id("diesel").unwrap();
    p.game.runner.hand.push(diesel);
    access(&mut p, "remote1");
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
    assert!(p.game.runner.hand.is_empty());
    assert_eq!(p.game.runner.deck.len(), 6);
}

#[test]
fn intercept_the_engine_in_hq_before_it_can_retaliate() {
    let list = [GRINDER, &[("fetal_ai", 2)]].concat();
    let mut p = listed_position(
        json!({"corp":{"identity":"jinteki_potential_unleashed","hand":["hostile_infrastructure"]},"runner":{"credits":8}}),
        &list,
    );
    let uid = p.game.corp.hand[0].uid;
    access(&mut p, "hq");
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
    assert_eq!((p.game.runner.credits, p.game.runner.deck.len()), (3, 8));
}

#[test]
fn install_a_host_before_a_multiaccess_against_paid_steals_and_traps() {
    let mut p = listed_position(
        json!({"corp":{"identity":"palana_foods_sustainable_growth","hand":["obokata_protocol"]},"runner":{"hand":["film_critic","the_makers_eye","sure_gamble","sure_gamble","sure_gamble"]}}),
        &[("obokata_protocol", 2), ("snare", 2), ("hedge_fund", 4)],
    );
    let host = p.game.runner.hand[0].uid;
    let agenda = p.game.corp.hand[0].uid;
    assert_eq!(p.step().id, id("film_critic").ok());
    settle(&mut p);
    access(&mut p, "hq");
    assert!(
        p.game
            .hosted
            .iter()
            .any(|c| c.uid == agenda && c.host == Some(host))
    );
    assert_eq!(p.game.runner.hand.len(), 4);
}

#[test]
fn the_spare_host_waives_an_optional_steal_but_never_an_access_hit() {
    let mut p = listed_position(
        json!({"corp":{"identity":"jinteki_personal_evolution","hand":["obokata_protocol"]},"runner":{"hand":vec!["sure_gamble";4]},"rig":["film_critic","medium"]}),
        &[("obokata_protocol", 2), ("fetal_ai", 2), ("hedge_fund", 4)],
    );
    p.game.runner.clicks = 0;
    let host = p.game.rig[0].uid;
    let extra = |p: &Pilot, suppressed, n| {
        let mut v = p.observe();
        v.rig[0].suppressed = suppressed;
        let x = Seat::new(&v, &p.memory, p.context());
        x.virus_access(AccessSite::Rd, id("obokata_protocol").ok(), n)
    };
    assert!(extra(&p, false, 1) > 0);
    assert!(extra(&p, false, 3) < 0);
    assert!(extra(&p, true, 1) < 0);
    access(&mut p, "hq");
    assert!(p.game.hosted.iter().any(|c| c.host == Some(host)));
    assert!(extra(&p, false, 1) < 0);
}

#[test]
fn a_host_is_worth_more_when_the_server_also_charges_for_the_steal() {
    let value = |tax| {
        let root = if tax {
            json!([{"id":"red_herrings","rezzed":true}])
        } else {
            json!([])
        };
        let p = listed_position(
            json!({"servers":[{"id":"rd","root":root}],"runner":{"hand":["film_critic"]}}),
            &[("city_works_project", 2)],
        );
        let v = p.observe();
        let x = Seat::new(&v, &p.memory, p.context());
        x.host_value()
    };
    assert!(value(true) > value(false));
}

#[test]
fn prefer_the_open_hand_to_repeated_hits_on_a_wide_breach_regardless_of_the_actual_hidden_card() {
    for hidden in ["snare", "project_atlas"] {
        let p = listed_position(
            json!({"corp":{"identity":"blue_sun_powering_the_future","hand":[hidden]},"runner":{"credits":4,"hand":vec!["sure_gamble";5]},"rig":["corroder","r_d_interface"],"servers":[{"id":"rd","ice":[{"id":"kakugo","rezzed":true}]}]}),
            &[
                ("snare", 2),
                ("kakugo", 1),
                ("project_atlas", 3),
                ("hedge_fund", 4),
            ],
        );
        assert_eq!(p.pick().server.as_deref(), Some("hq"));
    }
}

#[test]
fn replay_a_milled_refresh_instead_of_taking_the_cash() {
    let mut heap = vec!["sure_gamble"; 10];
    heap.push("levy_ar_lab_access");
    let mut p = listed_position(
        json!({"clicks":2,"corp":{"identity":"jinteki_potential_unleashed"},"runner":{"credits":5,"discard":heap},"rig":["same_old_thing"]}),
        GRINDER,
    );
    let levy = p
        .game
        .runner
        .discard
        .iter()
        .find(|c| c.id == id("levy_ar_lab_access").unwrap())
        .unwrap()
        .uid;
    assert_eq!(p.step().id, id("same_old_thing").ok());
    settle(&mut p);
    assert!(!p.game.runner.discard.iter().any(|c| c.uid == levy));
    assert_eq!(p.game.runner.hand.len(), 5);
    assert!(p.game.runner.deck.len() >= 13);
}

#[test]
fn draw_instead_of_installing_into_two_start_of_turn_hits() {
    let p = listed_position(
        json!({"clicks":1,"corp":{"identity":"jinteki_potential_unleashed"},"runner":{"credits":1,"hand":["desperado"]},"servers":[{"id":"remote1","root":[{"id":"bio_ethics_association","rezzed":true}]},{"id":"remote2","root":[{"id":"bio_ethics_association","rezzed":true}]}]}),
        GRINDER,
    );
    assert_eq!(p.pick().kind, "draw");
}

#[test]
fn a_central_attempt_or_required_success_opens_the_advanced_remote_in_time() {
    for (grid, blocked) in [(false, false), (false, true), (true, false)] {
        let mut root = vec![json!({"id":"project_atlas","counters":{"advancement":2}})];
        let corp = if grid {
            root.push(json!({"id":"off_the_grid","rezzed":true}));
            "blue_sun_powering_the_future"
        } else {
            "jinteki_replicating_perfection"
        };
        let ice = |active| {
            if active {
                json!([{"id":"ice_wall","rezzed":true}])
            } else {
                json!([])
            }
        };
        let mut p = listed_position(
            json!({"clicks":2,"corp":{"identity":corp},"runner":{"hand":vec!["sure_gamble";4]},"servers":[{"id":"remote1","root":root},{"id":"rd","ice":ice(true)},{"id":"archives","ice":ice(blocked)},{"id":"hq","ice":ice(!grid)}]}),
            &[
                ("project_atlas", 3),
                ("ice_wall", 2),
                ("hedge_fund", 8),
                ("off_the_grid", 1),
            ],
        );
        let first = p.step().server.unwrap();
        if blocked {
            assert!(matches!(first.as_str(), "rd" | "hq" | "archives"))
        } else {
            assert_eq!(first, if grid { "hq" } else { "archives" })
        }
        settle(&mut p);
        assert_eq!(p.game.runner.clicks, 1);
        assert_eq!(p.pick().server.as_deref(), Some("remote1"));
    }
}

#[test]
fn respect_draw_limits_when_costing_the_steal_and_next_turn_response() {
    for limited in [false, true] {
        let mut sites = vec![json!({"id":"remote1","root":["obokata_protocol"]})];
        if limited {
            sites.push(json!({"id":"remote2","root":[{"id":"genetics_pavilion","rezzed":true}]}));
        }
        let list = [GRINDER, &[("obokata_protocol", 3)]].concat();
        let mut p = listed_position(
            json!({"clicks":2,"corp":{"identity":"jinteki_potential_unleashed","hand":["neural_emp"]},"runner":{"hand":vec!["sure_gamble";2]},"servers":sites}),
            &list,
        );
        p.game.draw(Runner, 2).unwrap();
        let agenda = p.game.server("remote1").unwrap().root[0].uid;
        access(&mut p, "remote1");
        assert_eq!(p.game.installed().any(|c| c.uid == agenda), limited);
        assert_eq!(
            p.game.runner.scored.iter().any(|c| c.uid == agenda),
            !limited
        );
    }
}

#[test]
fn pay_for_the_remote_from_the_pool_and_the_asset_from_recurring_credits() {
    let mut p = listed_position(
        json!({"corp":{"identity":"gagarin_deep_space_expanding_the_horizon"},"runner":{"identity":"whizzard_master_gamer","hand":vec!["sure_gamble";5],"credits":2},"servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]}]}),
        &[("hostile_infrastructure", 3)],
    );
    p.game.runner.identity.credits = 3;
    let asset = p.game.server("remote1").unwrap().root[0].uid;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.runner.credits += 1;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.corp.discard.iter().any(|c| c.uid == asset));
    assert_eq!(p.game.runner.credits, 0);
}

#[test]
fn a_first_installed_trash_penalty_is_spent_before_the_second_purchase() {
    let mut p = listed_position(
        json!({"runner":{"credits":15,"hand":["sure_gamble","diesel","corroder"]},
           "servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]},
              {"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}]}),
        &[("hostile_infrastructure", 1), ("hostile_architecture", 1)],
    );
    let uid = p.game.server("remote2").unwrap().root[0].uid;
    access(&mut p, "remote1");
    assert!(p.game.runner.hand.is_empty());
    access(&mut p, "remote2");
    assert!(p.game.winner.is_none());
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
}

#[test]
fn voluntary_removal_and_a_paid_theft_protect_the_same_next_reply() {
    let list = &[
        ("hostile_infrastructure", 1),
        ("neural_emp", 1),
        ("hedge_fund", 9),
    ];
    for (clicks, removed) in [(0, false), (1, true)] {
        let mut p = listed_position(
            json!({
                "clicks":clicks,
                "runner":{"credits":6, "hand":["sure_gamble"], "deck":["unity","unity"]},
                "corp":{"credits":5,"hand":["neural_emp"]},
                "servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]}],
            }),
            list,
        );
        let uid = p.game.server("remote1").unwrap().root[0].uid;
        let v = p.observe();
        p.memory.knowledge.observe(&v, ARCHITECT, true);
        p.memory.knowledge.remember_public(&[], &["neural_emp"]);
        let s = Seat::new(&v, &p.memory, p.context());
        assert_eq!(s.exposed_after_steal(0, clicks, 1), !removed);
        let mut b = crate::runner::access::Breach::start(
            &s,
            crate::runner::access::Funding {
                cash: 6,
                cards: 1,
                ..Default::default()
            },
            clicks,
        );
        let room = s.server("remote1");
        let outcome = b.visit(&s, room, &room.root[0], true);
        assert_eq!(
            outcome == Some(crate::runner::access::Outcome::Trash),
            removed
        );
        access(&mut p, "remote1");
        assert_eq!(p.game.corp.discard.iter().any(|c| c.uid == uid), removed);
        if removed {
            assert_eq!(p.step().kind, "draw");
            settle(&mut p);
            assert_eq!(p.game.runner.hand.len(), 1);
        }
    }
}

#[test]
fn reserve_the_trash_price_prevention_and_the_following_turn_from_one_pool() {
    // The purchased copy is still an observer. Each shot costs three,
    // and one more shot is due on the Corp's turn.
    for (shield, cash, buy) in [
        ("feedback_filter", 10, false),
        ("feedback_filter", 13, false),
        ("feedback_filter", 14, true),
        ("caldera", 14, true),
        ("net_shield", 14, false),
    ] {
        let mut p = listed_position(
            json!({"clicks":0, "runner":{"credits":cash}, "rig":[shield],
            "servers":[
                 {"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]},
                 {"id":"remote2","root":[{"id":"hostile_infrastructure","rezzed":true}]},
                 {"id":"remote3","root":[{"id":"bio_ethics_association","rezzed":true}]}
            ]}),
            &[
                ("hostile_infrastructure", 2),
                ("bio_ethics_association", 1),
                ("hedge_fund", 8),
            ],
        );
        let uid = p.game.server("remote1").unwrap().root[0].uid;
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let funds = crate::runner::access::Funding {
            cash,
            ..Default::default()
        };
        let target = &seat.server("remote1").root[0];
        let after = seat.purchase(target, true, false, funds);
        assert_eq!(
            after.map(|m| (m.cash, m.cards)),
            buy.then_some((3, 0)),
            "{shield} {cash}"
        );
        access(&mut p, "remote1");
        assert!(p.game.winner.is_none());
        assert_eq!(
            p.game.corp.discard.iter().any(|c| c.uid == uid),
            buy,
            "{shield} {cash}"
        );
        assert_eq!(i64::from(p.game.runner.credits), if buy { 3 } else { cash });
    }
}

#[test]
fn remove_a_recurring_refill_before_the_last_draw_even_with_a_paid_hit() {
    // Two facedown discards raise the trash price to five. Prevention
    // costs another three, but leaving a refill online costs every turn.
    let mut p = listed_position(
        json!({
            "clicks":3,
            "runner":{"credits":11,"hand":vec!["sure_gamble";3]},
            "rig":["feedback_filter"],
            "corp":{"identity":"industrial_genomics_growing_solutions",
                    "deck":vec!["hedge_fund";19],
                    "discard":vec![json!({"id":"hedge_fund","faceup":false});2]},
            "servers":[{"id":"remote1","root":[{"id":"museum_of_history","rezzed":true}]},
                       {"id":"remote2","root":[{"id":"hostile_infrastructure","rezzed":true}]}]
        }),
        &[
            ("museum_of_history", 1),
            ("hostile_infrastructure", 1),
            ("hedge_fund", 21),
        ],
    );
    let uid = p.game.server("remote1").unwrap().root[0].uid;
    assert!(p.game.corp.deck.len() > 1);
    access(&mut p, "remote1");
    assert!(p.game.corp.discard.iter().any(|c| c.uid == uid));
    assert_eq!((p.game.runner.credits, p.game.runner.hand.len()), (3, 3));
}

#[test]
fn net_prevention_cannot_cover_the_first_installed_meat_trigger() {
    let p = listed_position(
        json!({"runner":{"credits":30}, "rig":["feedback_filter"],
           "servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]},
              {"id":"remote2","root":[{"id":"hostile_architecture","rezzed":true}]}]}),
        &[("hostile_infrastructure", 1), ("hostile_architecture", 1)],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let target = &seat.server("remote1").root[0];
    assert_eq!(seat.trash_loss(target, true, 30), (2, 3));
    assert_eq!(seat.trash_loss(target, false, 30), (0, 3));
    assert_eq!(seat.trash_loss(target, true, 2), (3, 0));
}

#[test]
fn a_free_trash_still_has_to_fund_observers_from_the_arrival_pool() {
    let p = listed_position(
        json!({
            "runner":{"credits":30}, "rig":["feedback_filter",{"id":"imp","counters":{"virus":1}}],
            "servers":[{"id":"remote1","root":[{"id":"hostile_infrastructure","rezzed":true}]}]
        }),
        &[("hostile_infrastructure", 1), ("hedge_fund", 8)],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let target = &seat.server("remote1").root[0];
    let after = |cash| {
        seat.tool_trash(
            target,
            crate::runner::access::Funding {
                cash,
                ..Default::default()
            },
        )
    };
    assert!(after(2).is_none());
    assert_eq!(after(3).unwrap().cash, 0);
}
