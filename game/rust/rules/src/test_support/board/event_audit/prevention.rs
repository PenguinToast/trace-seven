//! Costs and prevention across grants, identity changes and encounters.
use super::*;
use trace7_cards::behavior::Damage::{Core, Net};

fn rebirth(b: &mut Board) {
    launch(b, "rebirth");
    let target = id("gabriel_santiago_consummate_professional").unwrap();
    exact(b, Action::Name(target));
    ready(b, Runner);
    assert_eq!(b.game.runner.identity.id, target);
}

fn leverage(b: &mut Board, pay: bool) {
    run(b, "hq");
    resolve(b, "leverage", &[Answer(pay)]);
    assert_eq!(b.game.bad_pub, if pay { 2 } else { 0 });
}

#[test]
fn lam_prevents_only_three_of_four_net_damage_and_leaves_the_host() {
    let mut b = opening();
    let host = install(&mut b, "daily_casts", "");
    start(&mut b, Runner);
    let lam = resolve(&mut b, "on_the_lam", &[]);
    for _ in 0..4 {
        hand(&mut b, "sure_gamble");
    }
    b.game.damage(4, Net).unwrap();
    answer(&mut b, Number(3));
    assert!(has(&b.game.runner.discard, lam));
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(installed(&b, host));
}

#[test]
fn leverage_prevents_damage_past_rebirth_but_expires_on_the_next_runner_turn() {
    for pay in [true, false] {
        let mut b = runner();
        leverage(&mut b, pay);
        rebirth(&mut b);
        hand(&mut b, "sure_gamble");
        b.game.damage(1, Core).unwrap();
        b.game.resolve_forced().unwrap();
        assert_eq!(b.game.runner.core, u8::from(pay));
        if !pay {
            end_runner(&mut b);
            ready(&mut b, Runner);
            b.game.damage(1, Core).unwrap();
            assert_eq!(b.game.runner.core, 1);
        }
    }
}

#[test]
fn the_noble_path_protects_the_cards_drawn_by_the_grip_trash() {
    let mut b = opening();
    let card = hand(&mut b, "steelskin_scarring");
    live(&mut b, "yagura", "hq");
    start(&mut b, Runner);
    launch(&mut b, "the_noble_path");
    b.finish_script(
        "the_noble_path",
        &[],
        &[Answer(true), Site("hq"), Answer(true), Mode("decline")],
    );
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(has(&b.game.runner.discard, card));
    assert_eq!(b.game.this_turn.successful.servers(), ["hq"]);
}

#[test]
fn rip_deal_uses_the_final_nerve_agent_access_quota_in_both_timing_modes() {
    for manual in [false, true] {
        let mut b = opening();
        let agent = install(&mut b, "nerve_agent", "");
        b.game.piece_mut(agent).unwrap().virus = 2;
        hand(&mut b, "project_atlas");
        let cards = [(); 3].map(|_| discard(&mut b, "sure_gamble"));
        start(&mut b, Runner);
        b.game.manual_windows[Runner as usize] = manual;
        let event = launch(&mut b, "rip_deal");
        b.finish_script(
            "rip_deal",
            &[Number(2), Answer(true)],
            &[Card(cards[0]), Card(cards[1]), Card(cards[2])],
        );
        assert_eq!(b.game.runner.hand.len(), 3);
        assert!(cards.iter().all(|&uid| has(&b.game.runner.hand, uid)));
        assert_eq!(b.game.runner.points, 0);
        assert!(removed(&b, event));
    }
}

#[test]
fn navi_mumbai_blocks_armor_but_does_not_blank_on_the_lam() {
    let mut b = opening();
    let host = install(&mut b, "daily_casts", "");
    let armor = install(&mut b, "plascrete_carapace", "");
    live(&mut b, "navi_mumbai_city_grid", "hq");
    live(&mut b, "checkpoint", "hq");
    start(&mut b, Runner);
    let lam = resolve(&mut b, "on_the_lam", &[]);
    let grip = hand(&mut b, "sure_gamble");
    b.run("hq");
    until(&mut b, |b| {
        let selected = b.game.prevention.as_ref().and_then(|p| p.selected);
        assert_ne!(selected, Some(armor));
        selected == Some(lam) || b.game.actions().contains(&Action::Bid(0))
    });
    while b.game.actions().contains(&Action::Bid(0)) {
        exact(&mut b, Action::Bid(0));
    }
    until(&mut b, |b| {
        let selected = b.game.prevention.as_ref().and_then(|p| p.selected);
        assert_ne!(selected, Some(armor));
        selected == Some(lam)
    });
    answer(&mut b, Number(2));
    ready(&mut b, Runner);
    assert!(has(&b.game.runner.discard, lam) && has(&b.game.runner.discard, grip));
    assert!(b.game.winner.is_none());
    assert_eq!(piece(&b, armor).power, 4);
    assert!(installed(&b, host));
}

#[test]
fn rebirth_preserves_the_unused_qianju_shield_and_sifr_hand_penalty() {
    let mut b = opening();
    install(&mut b, "qianju_pt", "");
    install(&mut b, "sifr", "");
    live(&mut b, "ice_wall", "hq");
    b.kind("keep");
    b.game.begin_turn(Runner).unwrap();
    b.game.resolve_forced().unwrap();
    b.present();
    b.finish_script("qianju_pt", &[Answer(true)], &[]);
    b.run("hq");
    b.finish_script("sifr", &[Answer(true)], &[]);
    assert_eq!(b.game.hand_limit(Runner), 4);
    rebirth(&mut b);
    assert_eq!(b.game.hand_limit(Runner), 4);
    b.game.tag(2).unwrap();
    assert_eq!(b.game.runner.tags, 1);
    b.game.tag(1).unwrap();
    assert_eq!(b.game.runner.tags, 2);
}

#[test]
fn leverage_blocks_core_costs_until_planned_assault_waives_them() {
    let mut b = runner();
    b.game.runner.clicks += 3;
    leverage(&mut b, false);
    let event = hand(&mut b, "finality");
    let other = hand(&mut b, "running_hot");
    for card in [event, other] {
        assert!(!offered(&b, card));
        let cost = piece(&b, card).id.card().cost.unwrap_or_default();
        assert!(b.game.apply(Action::Play { uid: card, cost }).is_err());
        assert!(has(&b.game.runner.hand, card));
    }
    let run = b.game.take(event).unwrap();
    b.game.runner.deck.insert(0, run);
    let atlas = top(&mut b, "project_atlas");
    top(&mut b, "hedge_fund");
    launch(&mut b, "planned_assault");
    b.finish_script("planned_assault", &[Card(event)], &[Access("leave")]);
    assert!(has(&b.game.runner.scored, atlas));
    assert!(has(&b.game.runner.discard, event));
    assert_eq!(b.game.runner.core, 0);
}

#[test]
fn mandatory_prevention_blocks_the_combined_obokata_and_musashi_steal_cost() {
    for protect in ["guru_davinder", "leverage", "the_noble_path"] {
        let mut b = opening();
        if protect == "guru_davinder" {
            install(&mut b, protect, "");
        }
        start(&mut b, Runner);
        if protect == "leverage" {
            leverage(&mut b, false);
        }
        let noble = protect == "the_noble_path";
        for _ in 0..if noble { 3 } else { 6 } {
            hand(
                &mut b,
                if noble {
                    "steelskin_scarring"
                } else {
                    "sure_gamble"
                },
            );
        }
        let ben = live(&mut b, "ben_musashi", "hq");
        let atlas = hand(&mut b, "obokata_protocol");
        ready(&mut b, Runner);
        if noble {
            launch(&mut b, protect);
        } else {
            b.run("hq");
        }
        b.finish_script(
            protect,
            &[],
            &[
                Print("steelskin_scarring"),
                Answer(true),
                Print("steelskin_scarring"),
                Answer(true),
                Answer(true),
                Site("hq"),
                Card(ben),
                Access("steal"),
                Access("leave"),
                Access("leave"),
            ],
        );
        assert_eq!(b.game.runner.hand.len(), 6, "{protect}");
        assert!(has(&b.game.corp.hand, atlas));
        assert_eq!(b.game.runner.points, 0);
    }
}

#[test]
fn shadow_net_can_waive_the_cost_but_normal_spec_work_must_trash_a_program() {
    let mut b = opening();
    let net = install(&mut b, "the_shadow_net", "");
    let card = super::super::identity::copy(&mut b, "project_atlas");
    let agenda = card.uid;
    b.game.runner.scored.push(card);
    b.game.runner.points = 2;
    let spec = discard(&mut b, "spec_work");
    start(&mut b, Runner);
    choose(&mut b, net);
    b.finish_script("the_shadow_net", &[], &[Card(agenda), Card(spec)]);
    assert_eq!(b.game.runner.credits, 34);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert_eq!(b.game.runner.points, 0);
    let breaker = install(&mut b, "corroder", "");
    let safe = install(&mut b, "sacrificial_construct", "");
    ready(&mut b, Runner);
    launch(&mut b, "spec_work");
    b.finish_script("spec_work", &[], &[Card(breaker)]);
    assert!(has(&b.game.runner.discard, breaker));
    assert!(installed(&b, safe));
    assert_eq!(b.game.runner.hand.len(), 4);
}
