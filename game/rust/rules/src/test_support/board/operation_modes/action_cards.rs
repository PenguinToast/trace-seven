//! tests/engine/actionCardsAudit.test.ts drives both operations and events
//! with empty hands and decks. Basic play costs are paid by the live menu.
use super::super::{
    identity::{amount, identity},
    roots::{edit, site},
};
use super::*;
use crate::{
    Side, run, runner,
    test_support::rig::{
        resource_table::{ready, until},
        runner_table::Pick::*,
    },
};

fn action_fixture(side: Side) -> Board {
    let mut b = fixture();
    b.game.serial = 2;
    b.game.goal = 20;
    b.game.active = side;
    b.game.side = side;
    for player in [&mut b.game.runner, &mut b.game.corp] {
        player.hand.clear();
        player.deck.clear();
        player.clicks = 3;
        player.credits = 20;
    }
    b
}

#[test]
fn zwicky_draws_the_ice_that_spends_the_full_greasing_the_palm_gain() {
    let mut b = action_fixture(Corp);
    identity(&mut b, "the_zwicky_group_invisible_hands");
    for _ in 0..5 {
        live(&mut b, "tithe", "hq");
    }
    let ice = top(&mut b, "palisade");
    let before = b.game.corp.credits;
    play(&mut b, "greasing_the_palm");
    resolve(&mut b, |b| {
        if b.game.actions().contains(&Action::Answer(true)) {
            return b
                .game
                .actions()
                .iter()
                .position(|a| *a == Action::Answer(true))
                .unwrap();
        }
        offered(b, ice)
            .or_else(|| {
                b.offers()
                    .iter()
                    .position(|r| r["server"] == "hq" || r["mode"] == "hq")
            })
            .unwrap_or_else(|| pass(b).0)
    });
    assert!(installed(&b, ice));
    assert_eq!(site(&b, ice), "hq");
    assert_eq!(b.game.corp.credits, before - price("greasing_the_palm"));
}

#[test]
fn rejig_returns_touchstone_before_the_first_event_of_the_turn() {
    let mut b = action_fixture(Runner);
    // Keep even the sole legal cost selection open for inspection.
    b.game.manual_windows[Runner as usize] = true;
    let returned = install(&mut b, "touchstone", "");
    let replacement = hand(&mut b, "buffer_drive");
    play(&mut b, "rejig");
    assert_eq!(piece(&b, returned).credits, 0);
    assert!(!b.game.runner_state.this_turn.event_played);
    select(&mut b, returned);
    b.finish_script("rejig", &[Card(replacement)], &[]);
    assert!(has(&b.game.runner.hand, returned));
    assert!(installed(&b, replacement));
    assert!(b.game.runner_state.this_turn.event_played);
}

#[test]
fn khusyuk_counts_the_two_faceup_programs_with_matching_printed_cost() {
    let mut b = action_fixture(Runner);
    install(&mut b, "cleaver", "");
    install(&mut b, "unity", "");
    let hidden = install(&mut b, "cleaver", "");
    edit(&mut b, hidden).faceup = false;
    let third = top(&mut b, "palisade");
    let agenda = top(&mut b, "offworld_office");
    let first = top(&mut b, "hedge_fund");
    let before = b.game.runner.credits;
    play(&mut b, "khusyuk");
    until(&mut b, |b| {
        b.offers()
            .iter()
            .enumerate()
            .any(|(i, a)| Number(3).offered(b, a, i))
    });
    amount(&mut b, 3);
    let names: Vec<_> = b
        .offers()
        .iter()
        .map(|a| a["card"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, [b.game.uid(first), b.game.uid(agenda)]);
    select(&mut b, agenda);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.credits, before - price("khusyuk"));
    assert_eq!(b.game.runner.scored.len(), 1);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(b.game.corp.deck.len(), 2);
    assert!(has(&b.game.corp.deck, third) && has(&b.game.corp.deck, first));
}

#[test]
fn a_facedown_program_neither_uses_memory_nor_pays_rejig_or_spec_work() {
    let mut b = action_fixture(Runner);
    b.game.manual_windows[Runner as usize] = true;
    let hidden = install(&mut b, "unity", "");
    let rejig = hand(&mut b, "rejig");
    let spec = hand(&mut b, "spec_work");
    edit(&mut b, hidden).faceup = false;
    finish(&mut b);
    assert_eq!(runner::memory(&b.game), 0);
    assert!(!runner::active(&b.game).any(|p| p.uid == hidden));
    assert!(!playable(&b, rejig) && !playable(&b, spec));
    let visible = install(&mut b, "cleaver", "");
    play_copy(&mut b, rejig);
    for _ in 0..2 {
        assert!(offered(&b, hidden).is_none());
        select(&mut b, visible);
    }
    ready(&mut b, Runner);
    assert!(installed(&b, visible));
    edit(&mut b, hidden).faceup = true;
    assert_eq!(
        runner::memory(&b.game),
        runner::memory_cost(&b.game, piece(&b, visible))
            + runner::memory_cost(&b.game, piece(&b, hidden))
    );
    assert!(runner::active(&b.game).any(|p| p.uid == hidden));
}

#[test]
fn tagged_facedown_cards_cannot_be_targeted_by_type() {
    let mut b = action_fixture(Corp);
    b.game.runner.tags = 1;
    let resource = install(&mut b, "daily_casts", "");
    let program = install(&mut b, "cleaver", "");
    for uid in [resource, program] {
        edit(&mut b, uid).faceup = false;
    }
    finish(&mut b);
    assert!(
        !b.game
            .actions()
            .iter()
            .any(|a| matches!(a, Action::Trash { .. }))
    );
    let asset = discard(&mut b, "nico_campaign");
    for print in ["trust_operation", "retribution"] {
        play(&mut b, print);
        resolve(&mut b, |b| {
            assert!(offered(b, resource).is_none() && offered(b, program).is_none());
            offered(b, asset).unwrap_or_else(|| pass(b).0)
        });
    }
    assert!(piece(&b, asset).rezzed);
    assert!(installed(&b, resource) && installed(&b, program));
}

#[test]
fn backroom_machinations_pays_the_tag_before_synapse_installs_ice() {
    let mut b = action_fixture(Corp);
    identity(&mut b, "synapse_global_faster_than_thought");
    b.game.runner.tags = 1;
    let ice = hand(&mut b, "tithe");
    let source = play(&mut b, "backroom_machinations");
    assert_eq!(b.game.runner.tags, 0);
    assert!(!b.game.this_turn.operation_played);
    select(&mut b, ice);
    skip(&mut b);
    assert!(installed(&b, ice));
    assert!(has(&b.game.corp.scored, source));
}

#[test]
fn focus_group_and_big_deal_can_both_advance_an_installed_runner_program() {
    let mut b = action_fixture(Corp);
    let target = install(&mut b, "cleaver", "");
    hand(&mut b, "sure_gamble");
    b.game.last_runner.successful.ensure_total(1);
    b.game.corp.credits = 30;
    b.game.corp.clicks = 4;
    play(&mut b, "focus_group");
    named_kind(&mut b, crate::Kind::Event);
    amount(&mut b, 1);
    if pending(&b) {
        select(&mut b, target);
    }
    assert_eq!(piece(&b, target).advancement, 1);
    play(&mut b, "big_deal");
    resolve(&mut b, |b| offered(b, target).unwrap_or_else(|| pass(b).0));
    assert_eq!(piece(&b, target).advancement, 5);
    assert!(installed(&b, target));
}

#[test]
fn hyoubu_earns_for_the_corp_revealing_an_agenda_during_the_runner_turn() {
    let mut b = action_fixture(Runner);
    identity(&mut b, "hyoubu_institute_absolute_clarity");
    let agenda = hand(&mut b, "offworld_office");
    let before = b.game.corp.credits;
    play(&mut b, "chrysopoeian_skimming");
    b.finish_script("chrysopoeian_skimming", &[Card(agenda)], &[]);
    assert_eq!(b.game.corp.credits, before + 1);
}

#[test]
fn mitosis_installs_into_separate_remotes_before_advancing_either_card() {
    let mut b = action_fixture(Corp);
    let agenda = hand(&mut b, "offworld_office");
    let asset = hand(&mut b, "nico_campaign");
    play(&mut b, "mitosis");
    select(&mut b, agenda);
    assert!(installed(&b, agenda) && has(&b.game.corp.hand, asset));
    assert_eq!(piece(&b, agenda).advancement, 0);
    select(&mut b, asset);
    skip(&mut b);
    assert_eq!(piece(&b, agenda).advancement, 2);
    assert_eq!(piece(&b, asset).advancement, 2);
    assert_ne!(site(&b, agenda), site(&b, asset));
}

#[test]
fn spree_moves_hush_suppression_and_trashing_hush_restores_both_hosts() {
    let mut b = action_fixture(Runner);
    let a = live(&mut b, "palisade", "new");
    let c = live(&mut b, "palisade", "new");
    let hush = hand(&mut b, "hush");
    runner::install_free(&mut b.game, hush).unwrap();
    b.game.settle().unwrap();
    exact(&mut b, Action::Runner(runner::Choice::Host(a)));
    let strengths = |b: &Board| [a, c].map(|uid| run::strength(&b.game, uid).unwrap());
    assert_eq!(piece(&b, hush).host, Some(a));
    assert_eq!(strengths(&b), [2, 4]);
    let remote = site(&b, c);
    play(&mut b, "spree");
    b.finish_script(
        "spree",
        &[Site(&remote), Use("spree")],
        &[Card(hush), Card(c)],
    );
    assert_eq!(piece(&b, hush).host, Some(c));
    assert_eq!(strengths(&b), [4, 2]);
    b.game.trash(hush).unwrap();
    assert_eq!(strengths(&b), [4, 4]);
}

#[test]
fn beta_build_shuffles_the_remaining_stack_before_in_the_groove_draws() {
    let mut b = action_fixture(Runner);
    play(&mut b, "in_the_groove");
    ready(&mut b, Runner);
    let bottom = top(&mut b, "sure_gamble");
    let other = top(&mut b, "overclock");
    let breaker = top(&mut b, "cleaver");
    // Select a deterministic cursor with the two-card swap in the reference deal.
    let mut stream = b.game.chance.clone().unwrap();
    let skip = (0..16).find(|_| stream.random(2) == 0).unwrap();
    for _ in 0..skip {
        b.game.random(2);
    }
    play(&mut b, "beta_build");
    b.finish_script(
        "beta_build",
        &[Card(breaker), Mode("draw-1-card"), Site("hq")],
        &[],
    );
    assert!(has(&b.game.runner.hand, bottom));
    assert_eq!(b.game.runner.deck[0].uid, breaker);
    assert_eq!(b.game.runner.deck[1].uid, other);
}

#[test]
fn chain_reaction_trashes_both_assets_and_resolves_hostile_before_the_corp_chooses() {
    use crate::Occurrence;
    let mut b = action_fixture(Runner);
    let hostile = live(&mut b, "hostile_architecture", "new");
    let asset = live(&mut b, "nico_campaign", "new");
    let breaker = install(&mut b, "cleaver", "");
    let survivor = install(&mut b, "buzzsaw", "");
    hand(&mut b, "sure_gamble");
    hand(&mut b, "overclock");
    let source = hand(&mut b, "chain_reaction");
    b.game.runner.clicks = 4;
    for central in ["hq", "rd", "archives"] {
        ready(&mut b, Runner);
        b.run(central);
        ready(&mut b, Runner);
        assert_eq!(playable(&b, source), central == "archives");
    }
    play_copy(&mut b, source);
    for target in [hostile, asset] {
        if offered(&b, target).is_some() {
            select(&mut b, target);
        }
    }
    assert_eq!(b.game.side, Corp);
    assert!(has(&b.game.corp.discard, hostile) && has(&b.game.corp.discard, asset));
    assert!(b.game.runner.hand.is_empty());
    let batch: Vec<_> = b
        .game
        .activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Trash {
                card,
                by: Some(Runner),
                ..
            } => Some((card.uid, e.origin.invocation)),
            _ => None,
        })
        .collect();
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].1, batch[1].1);
    assert!(batch.iter().all(|(uid, _)| [hostile, asset].contains(uid)));
    select(&mut b, breaker);
    assert!(b.game.activity().events.iter().any(
        |e| matches!(e.fact,Occurrence::Trash { card, by:Some(Corp), .. } if card.uid==breaker)
    ));
    assert!(has(&b.game.runner.discard, breaker));
    assert!(installed(&b, survivor));
}

#[test]
fn skorpios_may_replace_a_played_event_only_once_the_run_and_accesses_end() {
    let mut b = action_fixture(Runner);
    let identity = identity(&mut b, "skorpios_defense_systems_persuasive_power");
    install(&mut b, "aniccam", "");
    top(&mut b, "hedge_fund");
    top(&mut b, "hedge_fund");
    let spare = top(&mut b, "sure_gamble");
    let bonus = top(&mut b, "sure_gamble");
    let reward = top(&mut b, "sure_gamble");
    let event = play(&mut b, "jailbreak");
    b.choose(|a| a["server"] == "rd" || a["mode"] == "rd");
    until(&mut b, |b| b.game.run.is_none());
    assert_eq!(b.game.this_turn.successful.servers(), ["rd"]);
    assert!(has(&b.game.runner.hand, reward));
    assert!(!has(&b.game.runner.hand, bonus));
    assert_eq!(b.game.side, Corp);
    assert!(has(&b.game.runner.resolving, event));
    assert!(!has(&b.game.runner.discard, event));
    assert_eq!(
        b.game.actions(),
        [Action::Select(event), Action::Answer(false)]
    );
    // Earlier writers left the resolving row in a conceded match. Sharing
    // that replay still opens the finished head with the interactive reader.
    let waiting = serde_json::to_value(&b.game).unwrap();
    let mut conceded = b.reopen();
    conceded.game.win(Runner, "concession");
    let mut saved = serde_json::to_value(&conceded.game).unwrap();
    saved["runner_state"]["heap_targets"] = waiting["runner_state"]["heap_targets"].clone();
    assert_eq!(saved["runner_state"]["heap_targets"][0]["uid"], event);
    let finished = conceded.reopen_saved(serde_json::from_value(saved).unwrap());
    assert!(finished.game.actions().is_empty());
    assert_eq!(finished.game.winner, Some(Runner));
    assert!(has(&finished.game.runner.resolving, event));

    let mut decline = b.reopen();
    exact(&mut decline, Action::Answer(false));
    assert!(has(&decline.game.runner.discard, event));
    assert!(has(&decline.game.runner.hand, bonus));
    assert_ne!(piece(&decline, identity).used, Some(decline.game.serial));
    let mut b = b.reopen();
    exact(&mut b, Action::Select(event));
    assert!(!has(&b.game.runner.discard, event));
    assert!(has(&b.game.runner.removed, event));
    assert!(has(&b.game.runner.hand, bonus));
    assert!(b.game.activity().events.iter().any(|e| matches!(
        e.fact,
        crate::Occurrence::Resolved {
            card,
            removal: Some(trace7_cards::Removal::ReplaceTrash),
            ..
        } if card.uid == event
    )));
    assert_eq!(piece(&b, identity).used, Some(b.game.serial));
    ready(&mut b, Runner);
    play_copy(&mut b, reward);
    assert!(has(&b.game.runner.discard, reward));
    assert!(has(&b.game.runner.deck, spare));
}

#[test]
fn printed_removal_does_not_consume_the_first_event_trash() {
    let mut b = action_fixture(Runner);
    install(&mut b, "aniccam", "");
    top(&mut b, "hedge_fund");
    let bonus = top(&mut b, "sure_gamble");
    let event = play(&mut b, "take_a_dive");
    b.choose(|a| a["server"] == "rd" || a["mode"] == "rd");
    until(&mut b, |b| b.game.run.is_none());
    assert!(has(&b.game.runner.removed, event));
    assert!(has(&b.game.runner.deck, bonus));
    ready(&mut b, Runner);
    play(&mut b, "sure_gamble");
    assert!(has(&b.game.runner.hand, bonus));
}

#[test]
fn tagged_runner_orders_the_grip_install_and_privileged_access_before_reality_plus() {
    for grip_first in [true, false] {
        let mut b = action_fixture(Runner);
        let active = identity(&mut b, "sebastiao_souza_pessoa_activist_organizer");
        identity(&mut b, "nbn_reality_plus");
        let grip = hand(&mut b, "friend_of_a_friend");
        let heap = discard(&mut b, "daily_casts");
        let corp_credits = b.game.corp.credits;
        let event = play(&mut b, "privileged_access");
        until(&mut b, |b| b.game.runner.tags == 1);
        let order = |uid| Action::Runner(runner::Choice::Order(uid));
        assert_eq!(b.game.side, Runner);
        assert_eq!(b.game.actions(), [order(active), order(event)]);
        exact(&mut b, order(if grip_first { active } else { event }));
        for uid in if grip_first {
            [grip, heap]
        } else {
            [heap, grip]
        } {
            assert_eq!(b.game.side, Runner);
            select(&mut b, uid);
            assert!(installed(&b, uid));
        }
        assert_eq!(b.game.side, Corp);
        assert_eq!(b.game.corp.credits, corp_credits);
        boolean(&mut b, true);
        ready(&mut b, Runner);
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.corp.credits, corp_credits + 2);
    }
}

#[test]
fn privileged_access_installs_before_the_reality_plus_tag_reward() {
    let mut b = action_fixture(Runner);
    identity(&mut b, "nbn_reality_plus");
    let resource = discard(&mut b, "daily_casts");
    let before = b.game.corp.credits;
    play(&mut b, "privileged_access");
    until(&mut b, |b| offered(b, resource).is_some());
    select(&mut b, resource);
    assert!(installed(&b, resource));
    assert_eq!(b.game.side, Corp);
    assert_eq!(b.game.corp.credits, before);
    boolean(&mut b, true);
    ready(&mut b, Runner);
    assert_eq!(b.game.runner.tags, 1);
    assert!(installed(&b, resource));
    assert_eq!(b.game.corp.credits, before + 2);
}
