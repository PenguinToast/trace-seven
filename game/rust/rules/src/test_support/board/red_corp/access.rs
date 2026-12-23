use super::*;

// redCorp:197
#[test]
fn trashing_ben_during_access_keeps_the_damage_cost_for_the_same_breach() {
    let mut b = corp();
    let ben = live(&mut b, "ben_musashi", "rd");
    let agenda = top(&mut b, "hostile_takeover");
    as_runner(&mut b);
    let grip = b.game.runner.hand.len();
    b.run("rd");
    complete(&mut b, &[Card(ben), Access("trash"), Access("steal")]);
    assert!(has(&b.game.corp.discard, ben));
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.runner.hand.len(), grip - 2);
}

// redCorp:307
#[test]
fn breached_dome_deals_one_damage_and_trashes_the_stack_top() {
    let mut b = corp();
    top(&mut b, "breached_dome");
    as_runner(&mut b);
    let stack = b.game.runner.deck[0].uid;
    let grip = b.game.runner.hand.len();
    b.run("rd");
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.hand.len(), grip - 1);
    assert!(has(&b.game.runner.discard, stack));
}

// redCorp:316
#[test]
fn skorpios_declines_one_trash_then_removes_one_copy_from_a_mixed_batch() {
    let mut b = corp();
    identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let grip = b.game.runner.hand[0].uid;
    let stack = b.game.runner.deck[0].uid;
    let casts = install(&mut b, "daily_casts", "");
    b.game.trash(grip).unwrap();
    settle(&mut b);
    complete(&mut b, &[Branch(false)]);
    assert!(has(&b.game.runner.discard, grip));
    b.game.trash_by(Corp, stack).unwrap();
    b.game.trash_by(Corp, casts).unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(casts)]);
    assert!(has(&b.game.runner.discard, stack));
    assert!(has(&b.game.runner.removed, casts));
    let next = b.game.runner.deck[0].uid;
    b.game.trash(next).unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.discard, next));
}

// redCorp:351
#[test]
fn estelle_counts_only_remote_roots_then_marilyn_can_recycle_after_four_payouts() {
    let mut b = corp();
    let estelle = live(&mut b, "estelle_moon", "new");
    let marilyn = live(&mut b, "marilyn_campaign", "new");
    install(&mut b, "ice_wall", "hq");
    install(&mut b, "hostile_takeover", "new");
    install(&mut b, "pad_campaign", "new");
    assert_eq!(piece(&b, estelle).power, 3);
    let cash = b.game.corp.credits;
    let count = b.game.corp.hand.len();
    activate(&mut b, estelle);
    complete(&mut b, &[]);
    assert_eq!(b.game.corp.credits, cash + 6);
    assert_eq!(b.game.corp.hand.len(), count + 3);
    for _ in 0..4 {
        b.game.trigger(marilyn, Event::TurnStarted).unwrap();
        settle(&mut b);
        complete(&mut b, &[Answer(true), Branch(true)]);
    }
    assert!(has(&b.game.corp.deck, marilyn));
    assert_eq!(b.game.corp.credits, cash + 14);
}

// redCorp:384
#[test]
fn investment_bank_and_factory_income_are_separate_from_publicity_and_honeyfarm_costs() {
    let mut b = corp();
    let fund = live(&mut b, "long_term_investment", "new");
    let factory = live(&mut b, "illegal_arms_factory", "new");
    let cash = b.game.corp.credits;
    let count = b.game.corp.hand.len();
    for _ in 0..4 {
        b.game.trigger_rezzed_roots(Event::TurnStarted).unwrap();
        settle(&mut b);
        complete(&mut b, &[]);
    }
    assert_eq!(b.game.corp.hand.len(), count + 4);
    activate(&mut b, fund);
    complete(&mut b, &[Number(3)]);
    assert_eq!(b.game.corp.credits, cash + 7);
    assert_eq!(piece(&b, fund).credits, 5);
    b.game
        .trash_corp_group(Runner, vec![factory], false)
        .unwrap();
    settle(&mut b);
    complete(&mut b, &[]);
    assert_eq!(b.game.bad_pub, 1);
    let before = b.game.runner.credits;
    top(&mut b, "honeyfarm");
    as_runner(&mut b);
    b.run("rd");
    complete(&mut b, &[]);
    assert_eq!(b.game.runner.credits, before - 1);
}

// redCorp:434
#[test]
fn skorpios_removes_ive_had_worse_before_the_heap_draw() {
    let mut b = corp();
    let source = identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let grip = std::mem::take(&mut b.game.runner.hand);
    b.game.runner.deck.extend(grip);
    let card = hand(&mut b, "ive_had_worse");
    b.game
        .damage_from(source, 1, trace7_cards::behavior::Damage::Meat)
        .unwrap();
    settle(&mut b);
    complete(&mut b, &[Card(card)]);
    assert!(has(&b.game.runner.removed, card));
    assert!(b.game.runner.hand.is_empty());
}

// redCorp:489
#[test]
fn sync_bre_reduces_the_entire_breach_and_the_runner_can_omit_a_root() {
    for server in ["rd", "archives", "new"] {
        let mut b = corp();
        let upgrade = install(&mut b, "prisec", server);
        let target = site(&b, upgrade);
        let agenda = match server {
            "rd" => top(&mut b, "hostile_takeover"),
            "archives" => archived(&mut b, "hostile_takeover"),
            _ => install(&mut b, "hostile_takeover", &target),
        };
        as_runner(&mut b);
        run::start(&mut b.game, &target, None, trace7_cards::Run::ANY).unwrap();
        b.game.run.as_mut().unwrap().access_penalty = 1;
        settle(&mut b);
        if server == "rd" {
            let next = Action::Encounter(run::Choice::Central);
            until(&mut b, &[], |b| b.game.actions().contains(&next));
            choose_action(&mut b, next);
        }
        complete(&mut b, &[Card(agenda), Access("steal")]);
        assert!(has(&b.game.runner.scored, agenda), "{server}");
        assert_eq!(b.accesses, [target]);
    }
}

// redCorp:506
#[test]
fn ben_stacks_with_obokatas_printed_cost_but_fujii_damage_is_a_reaction() {
    let mut b = corp();
    live(&mut b, "ben_musashi", "rd");
    let obokata = top(&mut b, "obokata_protocol");
    as_runner(&mut b);
    assert_eq!(b.game.runner.hand.len(), 5);
    b.run("rd");
    complete(&mut b, &[Access("steal")]);
    assert!(has(&b.game.corp.deck, obokata));
    hand(&mut b, "sure_gamble");
    b.run("rd");
    complete(&mut b, &[Access("steal")]);
    assert!(has(&b.game.runner.scored, obokata));
    assert!(b.game.runner.hand.is_empty());
    hand(&mut b, "sure_gamble");
    hand(&mut b, "sure_gamble");
    top(&mut b, "fujii_asset_retrieval");
    b.run("rd");
    until(&mut b, &[], |b| {
        choose_preferred(b, &[Access("steal")]).is_some()
    });
    b.choose(|a| a["access"] == "leave");
    complete(&mut b, &[]);
}
