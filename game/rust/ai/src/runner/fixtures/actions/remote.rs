//! Runner's evidence about the remote is limited to its public identity,
//! spending history and authorized opposing registration.
use super::*;
mod odds;
mod reactive;
use crate::knowledge::Remote;
use trace7_rules::Side::Corp;

fn remote(setup: Value, list: &[(&str, u16)]) -> Pilot {
    let mut p = access_position(setup);
    // The TS rig fixture installs the tools in the current turn.
    for tool in &mut p.game.rig {
        tool.installed = p.game.serial;
    }
    p.opponent = list.iter().map(|&(s, n)| (id(s).unwrap(), n)).collect();
    p
}
fn read(p: &Pilot) -> Remote {
    let v = p.observe();
    let mut m = p.memory.clone();
    let context = p.context();
    m.knowledge.observe(&v, p.level, !p.opponent.is_empty());
    let seat = Seat::new(&v, &m, context);
    let site = seat.server("remote1");
    assert!(site.root[0].print().is_none());
    let result = m.knowledge.remote(&v, site, seat.opponent);
    if let Some(list) = seat.opponent {
        assert_eq!(m.agenda_probability(&v, site, list), Some(result.estimate));
    }
    result
}
fn replace_hidden(p: &mut Pilot, name: &str) {
    let mut source = p.game.server("remote1").unwrap().root[0].clone();
    source.id = id(name).unwrap();
    p.game.rotate(&mut source);
    source.uid = source.handle.try_into().unwrap();
    p.game.server_mut("remote1").unwrap().root[0] = source;
}

// remoteBelief:9
#[test]
fn hidden_print_and_opaque_identifier_do_not_enter_runner_features() {
    let mut p = remote(
        json!({"servers":[{"id":"remote1","root":[{"id":"offworld_office","rezzed":false}]}]}),
        &[],
    );
    let registration = crate::tests::pilot::deck("starter-runner");
    p.own = registration
        .copies
        .iter()
        .fold(List::new(), |mut counts, print| {
            *counts.entry(*print).or_default() += 1;
            counts
        });
    let v = p.observe();
    let unseen = read(&p);
    assert!(0. < unseen.estimate && unseen.estimate < 1.);
    assert_eq!(p.context().own, Some(&registered("starter-runner")));
    assert!(v.stack.top.is_empty());
    p.own.clear();
    assert_eq!(read(&p), unseen);
    // Only the caller's separate authorized quantities enter context.
    assert!(p.context().own.is_none());
    assert!(p.game.observe(Corp, &[]).is_err());
    assert!(!v.servers[3].root[0].uid.is_empty());
    replace_hidden(&mut p, "urtica_cipher");
    p.game.corp.deck[0].id = id("ice_wall").unwrap();
    p.game.corp.deck.rotate_right(1);
    let masked = p.observe();
    assert_ne!(masked.servers[3].root[0].uid, v.servers[3].root[0].uid);
    assert_eq!(read(&p), unseen);
    p.game.active = Corp;
    p.game.side = Corp;
    let corp = p.observe();
    assert_eq!(
        p.memory
            .agenda_probability(&corp, &corp.servers[3], &p.opponent),
        None
    );
}

// remoteBelief:29
#[test]
fn reusing_a_remote_does_not_transfer_the_previous_install_age() {
    let mut p = remote(
        json!({"servers":[{"id":"remote1","root":[{"id":"nico_campaign","rezzed":false}]}]}),
        &[],
    );
    let v = p.observe();
    let old = &v.servers[3].root[0].uid;
    let before = p.memory.observed(&v);
    p.game.turn += 3;
    assert_eq!(
        before.observed(&p.observe()).knowledge.first_seen(old),
        Some(1)
    );
    replace_hidden(&mut p, "offworld_office");
    let v = p.observe();
    let now = before.observed(&v);
    assert_eq!(now.knowledge.first_seen(old), None);
    assert_eq!(
        now.knowledge.first_seen(&v.servers[3].root[0].uid),
        Some(v.turn)
    );
}

// remoteBelief:44
#[test]
fn only_architect_with_an_open_list_counts_unseen_alternatives() {
    let mut p = remote(
        json!({"servers":[
            {"id":"remote1","root":[{"id":"offworld_office","rezzed":false}]},
            {"id":"remote2","root":[{"id":"nico_campaign","rezzed":false}]}
        ]}),
        &[
            ("offworld_office", 2),
            ("urtica_cipher", 1),
            ("nico_campaign", 1),
            ("manegarm_skunkworks", 1),
        ],
    );
    fn check(p: &mut Pilot) -> Remote {
        let listed = read(p);
        let list = std::mem::take(&mut p.opponent);
        let closed = read(p);
        p.opponent = list;
        p.level = 1;
        assert_eq!(read(p), closed);
        p.level = ARCHITECT;
        p.practice = false;
        assert_eq!(read(p), closed);
        p.practice = true;
        listed
    }
    let x = check(&mut p);
    assert_eq!(x.features[18..22], [0.4, 0.4, 0.2, 0.2]);
    replace_hidden(&mut p, "urtica_cipher");
    assert_eq!(check(&mut p), x);
    let asset = &mut p.game.server_mut("remote2").unwrap().root[0];
    asset.faceup = true;
    asset.rezzed = true;
    assert_eq!(check(&mut p).features[18..22], [0.5, 0.25, 0.25, 0.25]);
}

// remoteBelief:69
#[test]
fn use_the_last_click_once_every_nonagenda_alternative_is_accounted_for() {
    let mut p = remote(
        json!({
            "runner":{"credits":5,"hand":["sure_gamble"]},"clicks":1,
            "corp":{"discard":["nico_campaign","manegarm_skunkworks"]},
            "servers":[{"id":"remote1","root":[{"id":"above_the_law","rezzed":false}]}]
        }),
        &[
            ("above_the_law", 1),
            ("send_a_message", 1),
            ("nico_campaign", 1),
            ("manegarm_skunkworks", 1),
            ("hedge_fund", 8),
        ],
    );
    for hidden in [0, 1] {
        for (i, a) in p.game.corp.discard.iter_mut().enumerate() {
            a.faceup = hidden != i;
        }
        assert!(read(&p).estimate < 1.);
    }
    for a in &mut p.game.corp.discard {
        a.faceup = true;
    }
    assert_eq!(read(&p).estimate, 1.);
    let uid = p.game.servers[3].root[0].uid;
    assert_eq!(p.step().server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert!(p.game.runner.scored.iter().any(|c| c.uid == uid));
}

// remoteBelief:101
#[test]
fn after_the_hq_steal_remove_the_guard_if_time_remains_otherwise_undo_the_advancement() {
    for spare in [1, 0] {
        let mut p = remote(
            json!({
                "clicks":1+spare,"rig":["hermes"],"corp":{"hand":["offworld_office"]},
                "servers":[{"id":"rd","ice":[{"id":"palisade","rezzed":false}]},
                {"id":"remote1","ice":[{"id":"palisade","rezzed":false}],"root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":1}}]}]
            }),
            &[("offworld_office", 2), ("palisade", 2), ("hedge_fund", 8)],
        );
        let site = &p.game.servers[3];
        let (prize, wall) = (site.root[0].uid, site.ice[0].uid);
        p.apply(Action::Run("hq".into()));
        settle(&mut p);
        if spare == 0 {
            assert!(
                p.game
                    .corp
                    .hand
                    .iter()
                    .any(|c| c.uid == prize && c.advancement == 0)
            );
        } else {
            assert!(p.game.corp.hand.iter().any(|c| c.uid == wall));
            assert_eq!(p.step().server.as_deref(), Some("remote1"));
            settle(&mut p);
            assert!(p.game.runner.scored.iter().any(|c| c.uid == prize));
        }
    }
}

// remoteEvidence:10
#[test]
fn an_old_unadvanced_card_can_win_only_with_enough_defended_remotes_and_both_operations() {
    let mut p = remote(
        json!({
            "clicks":1,"runner":{"credits":12,"hand":["gauss","gauss"]},"rig":["gauss"],
            "corp":{"discard":["seamless_launch","flood_the_market"]},
            "servers":[
            {"id":"remote1","root":[{"id":"send_a_message","rezzed":false}],"ice":[{"id":"tatu_bola","rezzed":true}]},
            {"id":"remote2","root":[{"id":"nico_campaign","rezzed":true}],"ice":[{"id":"pharos","rezzed":true}]},
            {"id":"remote3","root":[{"id":"nico_campaign","rezzed":true}],"ice":[{"id":"pharos","rezzed":true}]}]
        }),
        &[
            ("flood_the_market", 1),
            ("seamless_launch", 1),
            ("nico_campaign", 3),
            ("send_a_message", 3),
            ("regolith_mining_license", 3),
        ],
    );
    for card in &mut p.game.corp.discard {
        card.faceup = false;
    }
    p.memory = p.memory.observed(&p.observe());
    p.game.turn = 6;
    p.game.corp.points = p.game.goal - 4;
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
    p.game.corp.points = p.game.goal - 3;
    assert_eq!(p.pick().server.as_deref(), Some("remote1"));
    for i in 0..2 {
        p.game.corp.discard[i].faceup = true;
        assert_ne!(
            p.pick().server.as_deref(),
            Some("remote1"),
            "visible operation {i}"
        );
        p.game.corp.discard[i].faceup = false;
    }
    let old = p.game.servers[5].root.pop().unwrap();
    p.game.corp.discard.push(old);
    assert_ne!(p.pick().server.as_deref(), Some("remote1"));
}

// remoteEvidence:45
#[test]
fn save_the_fujii_steal_until_every_advanceable_alternative_is_visible() {
    let mut p = remote(
        json!({
            "clicks":2,"runner":{"credits":5,"hand":["sure_gamble","sure_gamble","sure_gamble","gauss","gauss"]},"rig":["gauss"],
            "corp":{"deck":["fujii_asset_retrieval"],"discard":vec!["charlotte_cacador";3]},
            "servers":[
            {"id":"remote1","root":[{"id":"send_a_message","rezzed":false,"counters":{"advancement":1}}],"ice":[{"id":"tatu_bola","rezzed":true}]},
            {"id":"rd","ice":[{"id":"pharos","rezzed":true}]}]
        }),
        &[
            ("charlotte_cacador", 3),
            ("nico_campaign", 3),
            ("send_a_message", 3),
            ("fujii_asset_retrieval", 3),
        ],
    );
    for card in &mut p.game.corp.discard {
        card.faceup = false;
    }
    p.memory = p.memory.observed(&p.observe());
    p.memory.runs.prior_success(p.game.turn);
    p.memory
        .knowledge
        .remember_public(&["fujii_asset_retrieval"], &[]);
    assert_eq!(read(&p).advanceable_alternatives, 3);

    assert_eq!(p.pick().server.as_deref(), Some("rd"));
    for card in &mut p.game.corp.discard {
        card.faceup = true;
    }
    assert_eq!(read(&p).advanceable_alternatives, 0);
    assert_eq!(p.pick().server.as_deref(), Some("remote1"));
}

#[test]
fn fund_a_fresh_charged_fracter_before_the_incumbent_score() {
    let mut p = remote(
        json!({
            "clicks":3,
            "runner":{"credits":3,"hand":["cerberus_lady_h1","surfer","surfer","surfer"]},
            "corp":{"credits":6,"scored":["offworld_office","offworld_office"],
                      "hand":["hedge_fund"],"deck":["hedge_fund","project_atlas"]},
            "servers":[{"id":"remote1","ice":["wall_of_static"],
                 "root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":1}}]}]
        }),
        &[
            ("offworld_office", 3),
            ("wall_of_static", 1),
            ("hedge_fund", 11),
            ("project_atlas", 2),
        ],
    );
    let next = p.step();
    assert_eq!(next.kind, "credit", "{next:?}");
    settle(&mut p);
    let next = p.step();
    assert_eq!(next.id, Some(id("cerberus_lady_h1").unwrap()), "{next:?}");
    settle(&mut p);
    let next = p.step();
    assert_eq!(next.server.as_deref(), Some("remote1"), "{next:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn a_fresh_breaker_spends_each_starting_counter_only_once() {
    // One spends two counters on the break, the other on boosts.
    for (solver, guard) in [
        ("cerberus_lady_h1", "spiderweb"),
        ("propeller", "wall_of_static"),
    ] {
        let p = remote(
            json!({
              "runner":{"credits":15,"hand":[solver,"surfer"]},
              "servers":[{"id":"remote1","ice":[guard,guard,guard],
                "root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":1}}]}]
            }),
            &[("offworld_office", 3), (guard, 3)],
        );
        let v = p.observe();
        let seat = Seat::new(&v, &p.memory, p.context());
        let site = seat.server("remote1");
        let tool = seat.project_install(id(solver).unwrap(), site, None);
        let quote = |n: usize, event| {
            seat.approach_cost(
                &site.id,
                site.ice[..n].iter(),
                11,
                1,
                0,
                Some(crate::runner::routes::Entry {
                    event,
                    clicks: 2,
                    cash: 11,
                    pending_install: false,
                    setup: crate::runner::preparation::Step {
                        install: Some(&tool),
                        ..Default::default()
                    },
                }),
            )
        };
        assert!(quote(2, None).is_some());
        assert!(quote(3, None).is_none());
        assert!(quote(3, Some(id("inside_job").unwrap())).is_some());
    }
}

#[test]
fn a_projected_discard_breaker_needs_another_card_to_pay_the_break() {
    let p = remote(
        json!({
            "runner":{"credits":6,"hand":["faust"]},
            "servers":[{"id":"remote1","ice":["ice_wall"],
                "root":[{"id":"offworld_office","rezzed":false}]}]
        }),
        &[("offworld_office", 3), ("ice_wall", 1)],
    );
    let v = p.observe();
    let seat = Seat::new(&v, &p.memory, p.context());
    let site = seat.server("remote1");
    let tool = seat.project_install(id("faust").unwrap(), site, None);
    let quote = |grip| {
        seat.approach_cost(
            &site.id,
            site.ice.iter(),
            3,
            grip,
            0,
            Some(crate::runner::routes::Entry {
                event: None,
                clicks: 2,
                cash: 3,
                pending_install: false,
                setup: crate::runner::preparation::Step {
                    install: Some(&tool),
                    ..Default::default()
                },
            }),
        )
    };
    assert!(quote(0).is_none());
    assert_eq!(quote(1).unwrap().grip, 0);
}

#[test]
fn put_a_search_program_on_the_board_before_the_scoring_window_closes() {
    let mut p = remote(
        json!({
            "clicks":2,
            "runner":{"credits":6,"hand":["self_modifying_code","sure_gamble"],"deck":["surfer","surfer","corroder"]},
            "corp":{"credits":6,"scored":["offworld_office","offworld_office"],
                      "hand":["hedge_fund"],"deck":["hedge_fund","project_atlas"]},
            "servers":[{"id":"remote1","ice":["wall_of_static"],
                 "root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":1}}]}]
        }),
        &[
            ("offworld_office", 3),
            ("wall_of_static", 1),
            ("hedge_fund", 11),
            ("project_atlas", 2),
        ],
    );
    for p0 in p.game.runner.hand.iter().chain(&p.game.runner.deck) {
        *p.own.entry(p0.id).or_default() += 1;
    }
    let next = p.step();
    assert_eq!(
        next.id,
        Some(id("self_modifying_code").unwrap()),
        "{next:?}"
    );
    settle(&mut p);
    let next = p.step();
    assert_eq!(next.server.as_deref(), Some("remote1"), "{next:?}");
    settle(&mut p);
    assert_eq!(p.game.runner.points, 2);
}

#[test]
fn save_two_credits_for_a_bypass_before_the_corp_scores() {
    for ice in ["ice_wall", "wall_of_static"] {
        let mut p = remote(
            json!({
               "clicks":3,
               "runner":{"credits":0,"hand":["inside_job","inside_job","inside_job","inside_job"]},
               "corp":{"credits":8,"scored":["offworld_office","offworld_office"],
                       "deck":["hedge_fund","project_atlas"],"hand":["hedge_fund"]},
               "servers":[{"id":"remote1","ice":[{"id":ice,"rezzed":false}],
                 "root":[{"id":"offworld_office","rezzed":false,"counters":{"advancement":2}}]}]
            }),
            &[
                ("offworld_office", 3),
                ("project_atlas", 2),
                ("hedge_fund", 11),
                ("ice_wall", 3),
                ("wall_of_static", 3),
            ],
        );
        for _ in 0..2 {
            let bank = p.step();
            settle(&mut p);
            assert_eq!(bank.kind, "credit", "{bank:?}");
        }
        let offer = p.step();
        assert_eq!(offer.id, Some(id("inside_job").unwrap()), "{offer:?}");
        settle(&mut p);
        assert_eq!(p.game.runner.points, 2);
    }
}

#[test]
fn success_damage_applies_before_access_and_is_worth_removing_for_later_visits() {
    let mut p = remote(
        json!({"clicks":2,
            "runner":{"credits":8,"hand":["gauss","gauss","gauss","gauss"]},
            "servers":[{"id":"remote1","root":[{"id":"project_atlas","rezzed":false,"counters":{"advancement":2}},{"id":"hokusai_grid","rezzed":true}]}]
        }),
        &[("project_atlas", 3), ("hokusai_grid", 1)],
    );
    let start = p.step();
    assert_eq!(start.server.as_deref(), Some("remote1"));
    settle(&mut p);
    assert_eq!(p.game.runner.hand.len(), 3);
    assert_eq!(p.game.runner.points, 2);
    assert!(
        p.game
            .corp
            .discard
            .iter()
            .any(|c| c.id == id("hokusai_grid").unwrap())
    );
}

#[test]
fn removing_an_asset_leaves_its_neighbor_an_upgrade_until_replacement() {
    let mut p = remote(
        json!({
            "runner":{"credits":10,"hand":["sure_gamble"]},"clicks":1,
            "rig":["corroder"],
            "servers":[{"id":"remote1","ice":[{"id":"wall_of_static","rezzed":true}],
               "root":[{"id":"manegarm_skunkworks","rezzed":false},
                       {"id":"regolith_mining_license","rezzed":true}]}]
        }),
        &[
            ("above_the_law", 3),
            ("regolith_mining_license", 1),
            ("manegarm_skunkworks", 1),
            ("wall_of_static", 1),
            ("hedge_fund", 8),
        ],
    );
    let v = p.observe();
    p.memory.knowledge.observe(&v, p.level, true);
    assert_eq!(read(&p).estimate, 0.);
    // Payment and the following action may load independent checkpoints.
    p.memory = serde_json::from_value(serde_json::to_value(&p.memory).unwrap()).unwrap();
    let mut asset = p.game.server_mut("remote1").unwrap().root.pop().unwrap();
    asset.faceup = true;
    p.game.corp.discard.push(asset);
    assert_eq!(read(&p).estimate, 0.);
    let v = p.observe();
    let uid = &v.servers.iter().find(|s| s.id == "remote1").unwrap().root[0].uid;
    assert_eq!(p.memory.knowledge.known_root(uid), None);
    let seat = Seat::new(&v, &p.memory, p.context());
    for (name, possible) in [("manegarm_skunkworks", true), ("above_the_law", false)] {
        assert_eq!(
            seat.reachable_on_breach("remote1", id(name).unwrap()),
            Some(possible)
        );
    }
    let existing = p.game.servers[3].root[0].clone();
    replace_hidden(&mut p, "above_the_law");
    assert!(read(&p).estimate > 0.);
    p.game.servers[3].root[0] = existing;
    assert_ne!(p.step().server.as_deref(), Some("remote1"));
}

#[test]
fn removing_an_unidentified_scoring_upgrade_requires_money_after_passage() {
    let mut t = remote(
        json!({"runner":{"credits":12,"hand":["sure_gamble"]},
            "servers":[{"id":"remote1","root":[
              {"id":"sansan_city_grid","rezzed":false},
              {"id":"regolith_mining_license","rezzed":true}]}]}),
        &[
            ("project_atlas", 3),
            ("regolith_mining_license", 1),
            ("sansan_city_grid", 1),
            ("hedge_fund", 8),
        ],
    );
    let v = t.observe();
    t.memory.knowledge.observe(&v, t.level, true);
    let seat = Seat::new(&v, &t.memory, t.context());
    let site = seat.server("remote1");
    let p = &site.root[0];
    assert!(!seat.unknown_prize(p));
    let bid = |cash| {
        seat.upgrade_removal(
            site,
            p,
            crate::runner::access::Funding {
                cash,
                cards: 1,
                ..Default::default()
            },
        )
        .unwrap()
    };
    assert_eq!(bid(0), 0);
    assert!(bid(10) > 0);
}
