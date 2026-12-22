use super::*;
use crate::test_support::{restore, table};
#[test]
fn sabotage_hq_is_private_until_the_ordered_batch_finishes() {
    let mut g = table();
    let uid = g.runner.identity.uid;
    let hand = g.corp.hand.len();
    let deck = g.corp.deck.len();
    sabotage(&mut g, uid, 2).unwrap();
    assert_eq!(g.side, Corp);
    let selected = g.actions()[0].clone();
    g.apply(selected).unwrap();
    assert_eq!(g.corp.hand.len(), hand);
    let mut g = restore(&g);
    g.apply(Action::Runner(Pick::Resource(Choice::Decline)))
        .unwrap();
    assert_eq!(g.corp.hand.len(), hand - 1);
    assert_eq!(g.corp.deck.len(), deck - 1);
    assert_eq!(g.corp.discard.len(), 2);
    let view = crate::view::view(&g, Runner, &g.actions());
    assert!(
        view["corp"]["discard"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p.get("id").is_none())
    );
}

fn play(g: &mut Game, name: &str) -> Uid {
    let p = &mut g.runner.hand[0];
    p.id = crate::id(name).unwrap();
    let uid = p.uid;
    let a = g
        .actions()
        .into_iter()
        .find(|a| matches!(a,Action::Install{uid:id,..}|Action::Play{uid:id,..} if *id==uid))
        .unwrap();
    g.apply(a).unwrap();
    uid
}

fn answer(g: &mut Game, choice: Choice) {
    g.apply(Action::Runner(Pick::Resource(choice))).unwrap();
}

#[test]
fn core_cost_interrupts_an_event_once_then_resumes_the_exact_run() {
    let mut g = table();
    g.runner.identity.id = crate::id("esa_afontov_eco_insurrectionist").unwrap();
    let event = play(&mut g, "finality");
    assert_eq!(g.runner.core, 1);
    assert!(g.run.is_none());
    assert_eq!(g.runner.hand.len(), 3);
    let mut g = restore(&g);
    answer(&mut g, Choice::Accept);
    assert_eq!(g.runner.hand.len(), 4);
    assert_eq!(g.side, Corp);
    answer(&mut g, Choice::Decline);
    let run = g.run.as_ref().unwrap();
    assert_eq!(run.source, Some(event));
    assert_eq!(run.server, "rd");
    assert_eq!(g.corp.discard.len(), 2);
    g.damage(1, trace7_cards::behavior::Damage::Core).unwrap();
    g.settle().unwrap();
    assert!(g.runner_pending.is_none());
    assert_eq!(g.runner.core, 2);
}

#[test]
fn damage_recovery_is_limited_to_the_first_batch_and_preserves_stack_order() {
    let mut g = table();
    crate::test_support::install(&mut g, "buffer_drive");
    let first = g.runner.deck[0].uid;
    g.damage(2, trace7_cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    let target = g.runner.discard[1].uid;
    assert_eq!(g.actions().len(), 3);
    let mut g = restore(&g);
    answer(&mut g, Choice::Card(target));
    assert_eq!(g.runner.deck[0].uid, first);
    assert_eq!(g.runner.deck.last().unwrap().uid, target);
    g.damage(1, trace7_cards::behavior::Damage::Net).unwrap();
    g.settle().unwrap();
    assert!(g.runner_pending.is_none());
}

#[test]
fn reveal_instead_of_breach_trashes_exactly_the_selected_copy() {
    let mut g = table();
    g.corp.identity.id = crate::id("epiphany_analytica_nations_undivided").unwrap();
    let source = crate::test_support::install(&mut g, "stargate");
    let top = g
        .corp
        .deck
        .iter()
        .take(3)
        .map(|p| p.uid)
        .collect::<Vec<_>>();
    g.apply(Action::Ability {
        uid: source,
        index: 0,
    })
    .unwrap();
    for _ in 0..20 {
        if g.runner_pending.is_some() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.actions().len(), 3);
    assert_eq!(g.revealed.len(), 3);
    let mut g = restore(&g);
    answer(&mut g, Choice::Card(top[1]));
    assert_eq!(g.corp.deck[0].uid, top[0]);
    assert_eq!(g.corp.deck[1].uid, top[2]);
    assert_eq!(g.corp.discard[0].uid, top[1]);
    assert!(g.trashed_corp_this_turn);
    assert_eq!(g.corp.identity.power, 1);
    assert!(g.breached.is_empty());
}

#[test]
fn core_damage_modifies_breaker_strength_and_console_hand_limit() {
    let mut g = table();
    let source = play(&mut g, "begemot");
    let printed = g.piece(source).unwrap().id.card().strength.unwrap();
    assert_eq!(run::strength(&g, source), Some(printed + 1));
    g.apply(Action::Continue).unwrap();
    g.apply(Action::Continue).unwrap();
    play(&mut g, "marrow");
    assert_eq!(g.runner.core, 2);
    assert_eq!(run::strength(&g, source), Some(printed + 2));
    assert_eq!(g.hand_limit(Runner), 6);
}

fn start_rewards(g: &mut Game) {
    play(g, "bahia_bands");
    g.apply(Action::Runner(Pick::Run("archives".into())))
        .unwrap();
    for _ in 0..12 {
        if matches!(&g.runner_pending, Some(Waiting::Resource(p)) if matches!(p.question, Question::Rewards(0)))
        {
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("successful run did not reach its first reward");
}

#[test]
fn unaffordable_install_consumes_only_the_reward_and_clears_its_discount() {
    let mut g = table();
    g.runner.hand[1].id = crate::id("hyperbaric").unwrap();
    g.runner.credits = 2;
    start_rewards(&mut g);
    assert_eq!(g.runner.credits, 0);
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["limit"], 2);
    assert_eq!(
        prompt["effectChoices"]["rows"][1]["warning"],
        "Nothing to install"
    );
    assert_eq!(prompt["effectChoices"]["rows"][2]["warning"], "No tags");
    assert!(
        crate::view::view(&g, Corp, &g.actions())
            .get("effectChoices")
            .is_none()
    );
    answer(&mut g, Choice::Choose(1));
    g = restore(&g);
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert_eq!(prompt["effectChoices"]["rows"][1]["taken"], 1);
    assert!(prompt["effectChoices"]["rows"][1].get("warning").is_none());
    assert_eq!(prompt["actions"][1]["mode"], "remove-1-tag");
    assert_eq!(g.runner_state.install_discount, 0);
    assert_eq!(
        g.actions(),
        [0, 2, 3].map(|i| Action::Runner(Pick::Resource(Choice::Choose(i))))
    );
    answer(&mut g, Choice::Choose(3));
    assert!(g.run.is_none());
    assert!(g.rig.is_empty());
    assert_eq!(install::cost(&g, &g.runner.hand[0]), 3);
}

#[test]
fn reward_install_filters_costs_and_resumes_a_manual_split_before_installing() {
    let mut g = table();
    g.manual_funding[Runner as usize] = true;
    g.runner.hand[1].id = crate::id("hyperbaric").unwrap();
    let target = g.runner.hand[1].uid;
    g.runner.hand[2].id = crate::id("endurance").unwrap();
    let expensive = g.runner.hand[2].uid;
    g.runner.credits = 3;
    g.bad_pub = 2;
    start_rewards(&mut g);
    answer(&mut g, Choice::Choose(3));
    let prompt = crate::view::view(&g, Runner, &g.actions());
    assert!(prompt["effectChoices"]["rows"][1].get("warning").is_none());
    // The trash credit reward does not increase installation funds.
    answer(&mut g, Choice::Choose(1));
    assert_eq!(
        g.actions(),
        [Action::Runner(Pick::Resource(Choice::Card(target)))]
    );
    assert!(
        g.apply(Action::Runner(Pick::Resource(Choice::Card(expensive))))
            .is_err()
    );
    g = restore(&g);
    answer(&mut g, Choice::Card(target));
    assert_eq!(g.actions(), [Action::Funding(2), Action::Funding(1)]);
    assert_eq!(g.runner.credits, 1);
    assert!(g.runner.hand.iter().any(|p| p.uid == target));
    let mut from_pool = restore(&g);
    from_pool.apply(Action::Funding(1)).unwrap();
    assert_eq!(from_pool.runner.credits, 0);
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!(g.runner.credits, 1);
    for end in [g, from_pool] {
        assert_eq!(end.runner_state.install_discount, 0);
        assert_eq!(end.rig.len(), 1);
        assert_eq!(end.rig[0].uid, target);
        assert_eq!(end.rig[0].power, 1);
        assert!(end.run.is_none());
    }
}
