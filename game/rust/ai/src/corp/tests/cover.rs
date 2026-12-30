//! Spending the last non-agenda from HQ can expose a game-winning
//! steal. Compare with the same known order available to the Corp pilot.
use super::office::*;
use crate::{Memory, Seat};
use trace7_rules::observation::{OfferKind, PickPurpose};
use trace7_rules::{
    Side::Runner,
    observation::{DistinctActions, Offer},
};

fn basics(t: &Office, top: &[&str]) -> Offer {
    let mut v = t.observe();
    v.offers.retain(|a| {
        matches!(
            a.kind,
            OfferKind::Credit
                | OfferKind::Draw
                | OfferKind::Play
                | OfferKind::Advance
                | OfferKind::EndTurn
                | OfferKind::Purge
        )
    });
    let mut memory = Memory::default();
    memory.knowledge.remember_public(top, &[]);
    let idx = Seat::new(&v, &memory, t.context()).preferred().unwrap();
    v.offers.swap_remove(idx)
}

#[test]
fn cover_the_only_winning_steal_unless_a_draw_exposes_a_bigger_risk_or_income_stops_entry() {
    let mut t = Office::listed(&[("sure_gamble", 8)]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 5;
    t.game.runner.points = t.game.goal_for(Runner) - 2;
    t.add("offworld_office");
    t.add("retribution");
    t.add("retribution");
    t.top("offworld_office");
    let list = |rd, hq| {
        pool(&[
            ("hedge_fund", 8),
            ("retribution", 2),
            ("offworld_office", 2),
            ("palisade", rd),
            ("pharos", hq),
        ])
    };
    t.own = list(0, 0);
    assert_eq!(basics(&t, &[]).kind, "draw");
    assert_eq!(
        basics(&t, &["hedge_fund", "offworld_office"]).kind,
        "credit"
    );
    t.live("palisade", "rd");
    t.own = list(1, 0);
    assert_eq!(basics(&t, &["offworld_office"]).kind, "credit");
    let ice = t.put("pharos", "hq");
    t.own = list(1, 1);
    t.game.corp.credits = t.piece(ice).id.card().cost.unwrap() - 1;
    assert_eq!(basics(&t, &[]).kind, "credit");
}

#[test]
fn spend_the_bonus_install_only_if_the_new_ice_can_defend_flooded_hq() {
    let mut t = Office::listed(&[("cleaver", 1)]);
    t.identity("mirrormorph_endless_iteration");
    t.game.runner.points = t.game.goal_for(Runner) - 2;
    t.add("offworld_office");
    t.add("offworld_office");
    t.add("palisade");
    let bonus = |t: &Office| {
        let mut v = t.observe();
        v.corp.distinct_actions = Some(DistinctActions {
            count: 3,
            operation: true,
            draw: true,
            credit: true,
            ..Default::default()
        });
        Seat::new(&v, &t.memory, t.context())
            .bonus_action()
            .unwrap()
    };
    assert!(bonus(&t));
    t.rig("cleaver");
    assert!(!bonus(&t));
}

#[test]
fn the_last_rd_layer_is_only_worth_spending_when_hq_stays_secure() {
    let mut t = Office::listed(&[
        ("cleaver", 1),
        ("sure_gamble", 10),
        ("shibboleth", 1),
        ("revolver", 1),
        ("wake_implant_v2a_jrj", 1),
    ]);
    t.game.corp.clicks = 1;
    t.game.corp.credits = 6;
    t.game.runner.points = t.game.goal_for(Runner) - 1;
    t.put("palisade", "hq");
    t.put("whitespace", "rd");
    t.put("ansel_1_0", "rd");
    t.add("orbital_superiority");
    t.add("tithe");
    for _ in 0..2 {
        t.top("offworld_office");
    }
    for _ in 0..3 {
        t.add("sure_gamble");
    }
    t.rig("shibboleth");
    // The installed trigger gives this breaker six live breaks.
    let revolver = t.rig("revolver");
    t.game.piece_mut(revolver).unwrap().power = 6;
    let wake = t.rig("wake_implant_v2a_jrj");
    t.game.piece_mut(wake).unwrap().power = 2;
    t.own = pool(&[
        ("hedge_fund", 8),
        ("offworld_office", 2),
        ("orbital_superiority", 1),
        ("tithe", 1),
        ("palisade", 1),
        ("whitespace", 1),
        ("ansel_1_0", 1),
    ]);
    t.game.runner.credits = 1;
    let a = basics(&t, &[]);
    assert_eq!(a.server.as_deref(), Some("rd"), "{}", a.kind);
    t.game.runner.credits = 9;
    assert_eq!(basics(&t, &[]).kind, "draw");
}

#[test]
fn a_future_free_rez_does_not_justify_trashing_live_defenses_during_install() {
    let mut t = Office::new();
    let wall = t.live("diviner", "new");
    let room = t.site(wall);
    let upgrade = t.live("manegarm_skunkworks", &room);
    t.add("send_a_message");
    t.choose(|p| p.kind == "play" && p.server.as_deref() == Some(room.as_str()));
    let v = t.observe();
    assert!(
        v.offers
            .iter()
            .any(|p| p.pick_purpose == Some(PickPurpose::Replace) && p.kind == "select")
    );
    let keep = t.step();
    assert_eq!(keep.mode.as_deref(), Some("decline"));
    assert!(t.piece(upgrade).rezzed);
}

#[test]
fn a_future_hq_trash_cost_does_not_trash_an_inner_layer_during_install() {
    for name in ["anemone", "boto"] {
        let mut t = Office::standard();
        let inner = t.live("tatu_bola", "hq");
        let outer = t.add(name);
        t.choose(|a| a.kind == "play" && a.server.as_deref() == Some("hq"));
        assert_eq!(t.step().mode.as_deref(), Some("decline"));
        assert_eq!(t.site(inner), "hq");
        assert_eq!(t.site(outer), "hq");
    }
}

#[test]
fn a_grip_contest_and_a_future_attack_sample_different_numbers_of_cards() {
    let mut t = Office::listed(&[("cleaver", 2), ("sure_gamble", 7)]);
    t.game.runner.credits = 18;
    t.add("sure_gamble");
    t.add("superconducting_hub");
    let wall = t.live("palisade", "new");
    let room = t.site(wall);
    let v = t.observe();
    let x = Seat::new(&v, &t.memory, t.context());
    let site = x.server(&room);
    let agenda = &x.hand[0];
    let current = crate::corp::defense::Layer::Current;
    let now = x.contest_risk(site, current, x.credits, agenda);
    let future = x.reveal_risk(site, current, x.credits, 0, agenda);
    assert!(0. < now && now < 1. / 3., "{now}");
    assert!(future > 1. / 3., "{future}");
}

#[test]
fn a_facedown_defense_can_represent_only_a_layer_still_unaccounted_for() {
    let mut t = Office::listed(&[("cleaver", 1), ("sure_gamble", 8)]);
    t.game.corp.credits = 12;
    t.game.runner.credits = 20;
    t.game.corp.points = 5;
    t.game.runner.points = 5;
    t.rig("cleaver");
    let wall = t.live("palisade", "new");
    let opened = t.site(wall);
    let hidden = t.put("palisade", "new");
    let masked = t.site(hidden);
    let answer = t.top("enigma");
    let prize = t.top("melies_city_luxury_line");
    let ambush = t.add("cerebral_overwriter");
    t.own = super::office::pool(&[
        ("hedge_fund", 8),
        ("palisade", 2),
        ("enigma", 1),
        ("melies_city_luxury_line", 1),
        ("cerebral_overwriter", 1),
    ]);
    let score = |t: &Office, room: &str| {
        let v = t.observe();
        let x = Seat::new(&v, &t.memory, t.context());
        let a = v
            .offers
            .iter()
            .find(|o| o.card == t.handle(ambush) && o.server.as_deref() == Some(room))
            .unwrap();
        x.rank(a)
    };
    assert!(score(&t, &opened) < 0);
    assert!(score(&t, &masked) > 0);
    let i = t
        .game
        .corp
        .deck
        .iter()
        .position(|p| p.uid == answer)
        .unwrap();
    let mut defender = t.game.corp.deck.remove(i);
    defender.rezzed = true;
    defender.faceup = true;
    t.game.server_mut("hq").unwrap().ice.push(defender);
    assert!(score(&t, &masked) < 0);
    while let Some(i) = t.game.corp.deck.iter().position(|p| p.uid != prize) {
        let p = t.game.corp.deck.remove(i);
        t.game.corp.discard.push(p);
    }
    assert!(score(&t, &opened) > 0);
    let mut spent = t.game.corp.deck.pop().unwrap();
    spent.faceup = true;
    t.game.corp.discard.push(spent);
    assert!(score(&t, &opened) < 0);
}
