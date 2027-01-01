use super::*;
use crate::{Side::Runner, run::Window, view};

fn as_corp(name: &str) -> Game {
    let mut g = corp();
    g.corp.identity.id = id(name).unwrap();
    g
}

#[test]
fn an_old_agenda_can_lower_the_goal_only_without_a_click_advance() {
    for click in [false, true] {
        let mut g = as_corp("issuaq_adaptics_sustaining_diversity");
        let uid = agenda(&mut g, "hostile_takeover");
        g.corp.points = g.goal - 2;
        g.piece_mut(uid).unwrap().advancement -= 1;
        if click {
            g.apply(Action::Advance(uid)).unwrap();
        } else {
            g.place_advancement(uid, 1).unwrap();
            g.after_action().unwrap();
        }
        let mut g = restore(&g);
        g.apply(Action::Score(uid)).unwrap();
        if g.actions().contains(&Action::Select(g.corp.identity.uid)) {
            g.apply(Action::Select(g.corp.identity.uid)).unwrap();
        }
        assert_eq!(g.goal_for(Runner), g.goal);
        assert_eq!(g.goal_for(Corp), g.goal - i16::from(!click));
        assert_eq!(g.winner.is_some(), !click);
    }
}

#[test]
fn operation_and_agenda_share_a_single_income_offer_even_after_a_decline() {
    let mut g = as_corp("the_zwicky_group_invisible_hands");
    let office = agenda(&mut g, "offworld_office");
    // Income from the basic click is not printed income.
    g.apply(Action::Credit).unwrap();
    assert!(!g.this_turn.agenda_op_credit);
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    let grip = g.corp.hand.len();
    play(&mut g, "hedge_fund");
    let mut g = restore(&g);
    g.apply(Action::Answer(false)).unwrap();
    assert!(g.this_turn.agenda_op_credit);
    assert_eq!(g.corp.hand.len(), grip - 1);
    g.apply(Action::Score(office)).unwrap();
    assert!(g.prompt.is_none());
    assert_eq!(g.corp.hand.len(), grip - 1);
}

#[test]
fn joint_income_resolves_publicity_and_prevention_before_the_bonus_draw() {
    for prevention in [None, Some(0), Some(3)] {
        let mut g = as_corp("the_zwicky_group_invisible_hands");
        if prevention.is_some() {
            install(&mut g, "broadcast_square");
        }
        g.corp.credits = 7;
        g.bad_pub = 2;
        let before = g.corp.hand.len();
        play(&mut g, "vulture_fund");
        if let Some(bid) = prevention {
            assert_eq!((g.corp.credits, g.bad_pub), (14, 2));
            g.apply(Action::Bid(0)).unwrap();
            g = restore(&g);
            g.apply(Action::Bid(bid)).unwrap();
        }
        let publicity = if prevention == Some(0) { 2 } else { 3 };
        assert_eq!(g.prompt.unwrap().source, g.corp.identity.uid);
        assert_eq!((g.corp.credits, g.bad_pub), (14, publicity));
        assert_eq!(g.corp.hand.len(), before - 1);
        for accept in [false, true] {
            let mut resumed = restore(&g);
            resumed.apply(Action::Answer(accept)).unwrap();
            assert_eq!(resumed.corp.hand.len(), before - 1 + usize::from(accept));
            assert_eq!((resumed.corp.credits, resumed.bad_pub), (14, publicity));
            assert!(resumed.prompt.is_none());
        }
    }
}

#[test]
fn joint_income_draws_the_printed_cards_before_the_optional_one() {
    use crate::Occurrence;

    let mut g = as_corp("the_zwicky_group_invisible_hands");
    let first = g.corp.deck[0].uid;
    let next = g.corp.deck[1].uid;
    g.begin_recording();
    play(&mut g, "green_level_clearance");
    let income = g
        .activity()
        .events
        .iter()
        .find(|event| matches!(event.fact, Occurrence::Credits(t) if t.delta == 3))
        .unwrap()
        .id;
    let mut g = restore(&g);
    assert_eq!(g.prompt.unwrap().source, g.corp.identity.uid);
    assert!(g.corp.hand.iter().any(|p| p.uid == first));
    assert_eq!(g.corp.deck[0].uid, next);
    g.begin_recording();
    g.apply(Action::Answer(true)).unwrap();
    assert!(g.corp.hand.iter().any(|p| p.uid == next));
    let bonus = g
        .activity()
        .events
        .iter()
        .find(|event| matches!(event.fact, Occurrence::Draw { .. }))
        .unwrap();
    assert_eq!(bonus.parent, Some(income));
}

#[test]
fn removing_a_tag_as_a_cost_reveals_and_installs_before_paying_out() {
    let mut g = as_corp("synapse_global_faster_than_thought");
    install(&mut g, "palisade");
    g.corp.credits = 0;
    g.runner.tags = 2;
    let incoming = g.corp.hand[0].uid;
    let ice = id("palisade").unwrap();
    g.corp.hand[0].id = ice;
    let take = Action::Ability {
        uid: g.corp.identity.uid,
        index: 0,
    };
    g.apply(take.clone()).unwrap();
    assert_eq!(g.corp.credits, 0);
    assert_eq!(g.runner.tags, 1);
    g.apply(Action::Select(incoming)).unwrap();
    let mut g = restore(&g);
    assert!(g.revealed.contains(&ice));
    g.apply(Action::Install {
        uid: incoming,
        server: Some("hq".into()),
        cost: 0,
    })
    .unwrap();
    // Decline to overwrite the existing layer. The installation cost stays
    // waived even after saving at this intermediate decision.
    let mut g = restore(&g);
    assert_eq!(g.phase, Phase::Replace);
    assert_eq!(g.corp.credits, 0);
    g.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.server("hq").unwrap().ice.len(), 2);
    let installed = g.piece(incoming).unwrap();
    assert!(installed.runner_seen);
    assert!(!installed.rezzed && !installed.faceup);
    assert_eq!(g.corp.credits, 2);
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(take).unwrap();
    assert_eq!(g.corp.credits, 4);
    assert_eq!(g.runner.tags, 0);
    assert!(g.prompt.is_none());
}

#[test]
fn power_counts_batches_and_the_filter_keeps_private_cards_in_order() {
    let mut g = as_corp("au_co_the_gold_standard_in_clones");
    let source = g.corp.identity.uid;
    g.trash_hand(Corp).unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.identity.power, 1);
    let ice = install(&mut g, "palisade");
    g.damage_from(ice, 2, trace7_cards::behavior::Damage::Net)
        .unwrap();
    g.settle().unwrap();
    assert_eq!(g.corp.identity.power, 2);
    let prints = ["phoneutria", "see_how_they_run", "longevity_serum"];
    for (p, print) in g.corp.deck.iter_mut().zip(prints) {
        p.id = id(print).unwrap();
    }
    g.trigger(source, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    g.apply(Action::Answer(true)).unwrap();
    let g = restore(&g);
    assert_eq!(g.corp.identity.power, 0);
    let top: Vec<_> = g.corp.deck.iter().take(3).map(|p| p.uid).collect();
    assert_eq!(g.actions(), [top[2], top[0], top[1]].map(Action::Select));
    let owner = g.observe(Corp, &g.actions()).unwrap();
    let depths: Vec<_> = owner.offers.iter().map(|a| a.deck_position).collect();
    assert_eq!(depths, [Some(3), Some(1), Some(2)]);
    let other = view::view(&g, Runner, &g.actions());
    assert_eq!(other["actions"], serde_json::json!([]));
    assert!(other["look"].is_null());
    for (index, depth) in [2, 0, 1].into_iter().enumerate() {
        let mut game = g.clone();
        game.apply(g.actions()[index].clone()).unwrap();
        let mut kept = top.clone();
        assert_eq!(game.corp.discard.last().unwrap().uid, kept.remove(depth));
        assert_eq!(
            game.corp.hand.iter().map(|p| p.uid).collect::<Vec<_>>(),
            kept
        );
        assert_eq!(game.corp.identity.power, 0);
    }
}

#[test]
fn only_rezzed_bioroids_at_the_attacked_server_can_pay_to_end_the_run() {
    let mut g = table();
    g.corp.identity.id = id("leo_construction_labor_solutions").unwrap();
    let uid = install(&mut g, "b_1001");
    install(&mut g, "palisade");
    let end = Action::Ability {
        uid: g.corp.identity.uid,
        index: 0,
    };
    let mut other = g.clone();
    other.apply(Action::Run("rd".into())).unwrap();
    other.apply(Action::Continue).unwrap();
    assert!(!other.actions().contains(&end));
    g.apply(Action::Run("hq".into())).unwrap();
    g.apply(Action::Continue).unwrap();
    g.apply(end).unwrap();
    let mut g = restore(&g);
    assert_eq!(g.actions(), [Action::Select(uid)]);
    g.apply(Action::Select(uid)).unwrap();
    assert!(g.run.is_none());
    assert!(g.corp.discard.iter().any(|p| p.uid == uid));
    assert_eq!(g.corp.identity.used, Some(g.serial));
}

#[test]
fn optional_faceup_install_does_not_rez_and_the_damage_precedes_stealing() {
    let mut g = as_corp("bangun_when_disaster_strikes");
    let incoming = g.corp.hand[0].uid;
    g.corp.hand[0].id = id("offworld_office").unwrap();
    g.apply(Action::Install {
        uid: incoming,
        server: Some("new".into()),
        cost: 0,
    })
    .unwrap();
    let mut g = restore(&g);
    let mut hidden = g.clone();
    hidden.apply(Action::Answer(false)).unwrap();
    g.apply(Action::Answer(true)).unwrap();
    assert!(!g.piece(incoming).unwrap().rezzed);
    assert!(g.piece(incoming).unwrap().faceup);
    for (mut g, damage) in [(g, 2), (hidden, 0)] {
        let grip = g.runner.hand.len();
        g.phase = Phase::Action;
        g.active = Runner;
        g.side = Runner;
        g.runner.clicks = 4;
        let server = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == incoming))
            .unwrap()
            .id
            .clone();
        g.apply(Action::Run(server)).unwrap();
        for _ in 0..20 {
            if g.run.as_ref().is_some_and(|r| r.phase == Window::Access) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.runner.hand.len(), grip - damage);
        assert_eq!(g.runner.tags, u16::from(damage > 0));
        assert!(g.runner.scored.is_empty());
    }
}

#[test]
fn end_of_turn_advance_requires_small_hq_unrezzed_target_and_a_credit() {
    let mut g = as_corp("pt_untaian_lifes_building_blocks");
    let uid = agenda(&mut g, "offworld_office");
    g.piece_mut(uid).unwrap().advancement = 0;
    g.phase = Phase::End;
    let mut large = g.clone();
    large.apply(Action::Continue).unwrap();
    large.apply(Action::Continue).unwrap();
    assert!(large.prompt.is_none());
    while g.corp.hand.len() > 3 {
        g.corp.deck.push(g.corp.hand.pop().unwrap())
    }
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    let mut g = restore(&g);
    let credits = g.corp.credits;
    g.apply(Action::Select(uid)).unwrap();
    assert_eq!(g.corp.credits, credits - 1);
    assert_eq!(g.piece(uid).unwrap().advancement, 1);
    assert_eq!(g.active, Runner);
}
