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
