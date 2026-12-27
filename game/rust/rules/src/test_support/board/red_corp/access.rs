use super::*;
use crate::{Location, Occurrence};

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

fn check_replacement(before: &Board, uid: Uid, origin: Location, handle: Option<String>) -> Board {
    use crate::{Receipt, cards::Removal};
    let movement = before
        .game
        .activity()
        .events
        .iter()
        .find(|event| {
            matches!(&event.fact, Occurrence::Trash { card, from, .. }
                if card.uid == uid && *from == origin)
        })
        .expect("recorded the original trash")
        .id;
    let mut after = before.reopen();
    for b in [before, &after] {
        let menu = b.game.actions();
        let i = menu.iter().position(|a| *a == Action::Select(uid)).unwrap();
        let observed = b.game.observe(Corp, &menu).unwrap();
        let wire = &b.offers()[i];
        assert_eq!(observed.offers[i].card, handle);
        assert_eq!(wire.get("card").is_some(), handle.is_some());
        assert_eq!(wire.get("card").and_then(|v| v.as_str()), handle.as_deref());
        assert_eq!(observed.offers[i].id, Some(piece(b, uid).id));
        assert_eq!(wire["id"], piece(b, uid).id.name());
        assert_eq!(wire["pickByTitle"], true);
    }
    assert!(
        after
            .game
            .pending_receipts()
            .any(|link| link == Receipt::Event(movement))
    );
    super::super::identity::exact(&mut after, Action::Select(uid));
    let removals = after
        .game
        .activity()
        .events
        .iter()
        .filter(|event| matches!(&event.fact, Occurrence::Removed { .. }))
        .collect::<Vec<_>>();
    assert_eq!(removals.len(), 1);
    let event = removals[0];
    assert_eq!(event.parent, Some(movement));
    assert!(matches!(&event.fact, Occurrence::Removed {
            card, from, reason: Removal::ReplaceTrash, public: true,
        } if card.uid == uid && *from == origin));
    assert!(!has(&after.game.runner.discard, uid));
    assert!(has(&after.game.runner.removed, uid));
    after
}

#[test]
fn skorpios_inspects_the_print_but_links_only_previously_public_copies() {
    let mut b = corp();
    identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let card = install(&mut b, "harbinger", "");
    let handle = b.game.uid(card);
    b.game.begin_recording();
    b.game.trash_by(Corp, card).unwrap();
    settle(&mut b);
    // The physical card has turned facedown, but its original installation
    // is still visible until the destination is selected.
    assert!(!piece(&b, card).faceup);
    let seen = b.game.observe(Corp, &[]).unwrap();
    assert!(
        seen.rig
            .iter()
            .any(|p| p.uid == handle && p.id == Some(id("harbinger").unwrap()))
    );
    check_replacement(&b, card, Location::Installed(None), Some(handle));
    super::super::identity::exact(&mut b, Action::Answer(false));
    assert!(!piece(&b, card).faceup);
    b.game.begin_recording();
    b.game.trash(card).unwrap();
    settle(&mut b);
    check_replacement(&b, card, Location::Installed(None), None);

    for (host_name, faceup) in [("the_supplier", true), ("street_peddler", false)] {
        let mut b = corp();
        identity(&mut b, "skorpios_defense_systems_persuasive_power");
        let card = top(&mut b, "akamatsu_mem_chip");
        let host = install(&mut b, host_name, "");
        if faceup {
            let held = b.game.take(card).unwrap();
            b.game.host_card(held, host, true).unwrap();
        }
        assert_eq!(piece(&b, card).host, Some(host));
        let handle = b.game.uid(card);
        let seen = b.game.observe(Corp, &[]).unwrap();
        let held = seen
            .rig
            .iter()
            .flat_map(|p| &p.held)
            .find(|p| p.uid == handle)
            .unwrap();
        assert_eq!(held.id, faceup.then(|| piece(&b, card).id));
        b.game.begin_recording();
        b.game.trash_by(Corp, host).unwrap();
        settle(&mut b);
        let removed = check_replacement(&b, card, Location::Hosted, faceup.then_some(handle));
        assert!(has(&removed.game.runner.discard, host));
    }
}

// redCorp:316
#[test]
fn skorpios_declines_one_trash_then_removes_one_copy_from_a_mixed_batch() {
    ruling!(
        [358],
        "Skorpios can decline removal, then select a single card from a simultaneous batch"
    );
    let mut b = corp();
    identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let grip = b.game.runner.hand[0].uid;
    let stack = b.game.runner.deck[0].uid;
    let casts = install(&mut b, "daily_casts", "");
    b.game.begin_recording();
    b.game.trash(grip).unwrap();
    settle(&mut b);
    check_replacement(&b, grip, Location::Hand, None);
    complete(&mut b, &[Branch(false)]);
    assert!(has(&b.game.runner.discard, grip));
    assert!(
        !b.game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Removed { .. }))
    );
    b.game.begin_recording();
    let rig = |board: &Board, seat| crate::view::recorded(&board.game, seat)["rig"].clone();
    let pending = [rig(&b, Corp), rig(&b, Runner)];
    b.game.trash_by(Corp, stack).unwrap();
    b.game.trash_by(Corp, casts).unwrap();
    settle(&mut b);
    let restored = b.reopen();
    assert_eq!([rig(&restored, Corp), rig(&restored, Runner)], pending);
    let observer = restored.game.observe(Corp, &[]).unwrap();
    assert_eq!(
        observer.rig.last().unwrap().id.unwrap().name(),
        "daily_casts"
    );
    let other = check_replacement(&b, stack, Location::Deck, None);
    assert!(has(&other.game.runner.discard, casts));
    assert!(rig(&other, Corp).as_array().unwrap().is_empty());
    let mut decline = b.reopen();
    super::super::identity::exact(&mut decline, Action::Answer(false));
    assert!(has(&decline.game.runner.discard, casts));
    assert!(rig(&decline, Runner).as_array().unwrap().is_empty());
    assert!(has(&decline.game.runner.discard, stack));
    assert!(
        !decline
            .game
            .activity()
            .events
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Removed { .. }))
    );
    let mut b = check_replacement(
        &b,
        casts,
        Location::Installed(None),
        Some(b.game.uid(casts)),
    );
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
    ruling!(
        [214],
        "Estelle accumulates remote root installs and Marilyn can recycle after its final payout"
    );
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
    ruling!(
        [1403],
        "Skorpios removes a damaged copy of I’ve Had Worse before its heap ability can draw"
    );
    let mut b = corp();
    let source = identity(&mut b, "skorpios_defense_systems_persuasive_power");
    let grip = std::mem::take(&mut b.game.runner.hand);
    b.game.runner.deck.extend(grip);
    let card = hand(&mut b, "ive_had_worse");
    b.game
        .damage_from(source, 1, trace7_cards::behavior::Damage::Meat)
        .unwrap();
    settle(&mut b);
    let mut b = b.reopen();
    let observation = b.game.observe(Corp, &b.game.actions()).unwrap();
    let pending = observation.offers.iter().find(|o| o.card_pick).unwrap();
    assert_eq!(pending.id, Some(id("ive_had_worse").unwrap()));
    assert!(pending.card.is_none(), "opposing grip handle");
    choose_action(&mut b, Action::Select(card));
    complete(&mut b, &[]);
    assert!(has(&b.game.runner.removed, card));
    assert!(b.game.runner.hand.is_empty());
}

#[test]
fn replacing_a_grip_trash_preserves_rewards_that_only_require_its_origin() {
    for removed in ["strike_fund", "steelskin_scarring"] {
        for accept in [true, false] {
            let mut b = corp();
            let source = identity(&mut b, "skorpios_defense_systems_persuasive_power");
            let grip = std::mem::take(&mut b.game.runner.hand);
            b.game.runner.deck.extend(grip);
            let gain = hand(&mut b, "strike_fund");
            let draw = hand(&mut b, "steelskin_scarring");
            let (chosen, other) = if removed == "strike_fund" {
                (gain, draw)
            } else {
                (draw, gain)
            };
            let credits = b.game.runner.credits;
            b.game
                .damage_from(source, 2, trace7_cards::behavior::Damage::Net)
                .unwrap();
            settle(&mut b);
            choose_action(&mut b, Action::Select(chosen));
            assert!(has(&b.game.runner.removed, chosen));
            assert!(has(&b.game.runner.discard, other));
            choose_action(&mut b, Action::Runner(runner_rules::Choice::Order(chosen)));
            for (card, yes) in [(chosen, accept), (other, true)] {
                assert!(matches!(
                    b.game.runner_pending,
                    Some(runner_rules::Pending::TrashReward { source, .. }) if source == card
                ));
                choose_action(&mut b, Action::Runner(runner_rules::Choice::Confirm(yes)));
            }
            assert_eq!(
                b.game.runner.credits,
                credits + 2 * i16::from(gain != chosen || accept)
            );
            assert_eq!(
                b.game.runner.hand.len(),
                2 * usize::from(draw != chosen || accept)
            );
        }
    }
}

// redCorp:489
#[test]
fn sync_bre_reduces_the_entire_breach_and_the_runner_can_omit_a_root() {
    ruling!(
        [40],
        "SYNC BRE reduces the whole breach and lets the Runner omit a root or a pile card"
    );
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
