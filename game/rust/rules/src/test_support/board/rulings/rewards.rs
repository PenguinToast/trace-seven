//! Optional reactions and the two presentations of an identical payout.
use super::*;
use crate::{
    Event,
    runner::{Choice, Pending},
};

fn batch(b: &mut Board, count: u16) -> Vec<Uid> {
    let cards = (0..count)
        .map(|_| hand(b, "hedge_fund"))
        .collect::<Vec<_>>();
    b.game.trash_random_hq(Runner, count).unwrap();
    settle(b);
    cards
}

fn counter_offer(b: &Board) -> Vec<Value> {
    let actions = b.game.actions();
    let smart = b.game.automation();
    let offers = actions
        .into_iter()
        .filter(|a| smart.useful_offer(a))
        .collect::<Vec<_>>();
    view::view(&b.game, Runner, &offers)["actions"]
        .as_array()
        .unwrap()
        .clone()
}

fn counter_modes(b: &Board) -> Vec<i64> {
    counter_offer(b)
        .iter()
        .map(|a| a["mode"].as_i64().expect("expected only aggregate options"))
        .collect()
}

fn pay(b: &mut Board, n: i16) {
    exact(b, Action::Runner(Choice::Amount(n)));
}

// optionalRewards:27
#[test]
fn one_amount_covers_each_partial_virus_reward_then_a_single_trash_asks_again() {
    for name in ["friday_chip", "consume"] {
        for n in 0..=3 {
            let mut b = board(Runner);
            let source = install(&mut b, name, "");
            let targets = batch(&mut b, 3);
            assert!(
                matches!(b.game.runner_pending, Some(Pending::CounterRewards { source: uid, .. }) if uid == source)
            );
            assert_eq!(counter_modes(&b), [0, 1, 2, 3]);
            let mut manual = b.reopen();
            manual.game.manual_windows[Runner as usize] = true;
            assert_eq!(manual.game.actions(), b.game.actions());
            let explicit = counter_offer(&manual);
            assert!(explicit.iter().any(|o| o["answer"] == false));
            assert!(explicit.iter().any(|o| o["answer"] == true));
            pay(&mut manual, n);
            pay(&mut b, n);
            assert_eq!(manual.game.activity(), b.game.activity());
            assert_eq!(piece(&manual, source).virus, piece(&b, source).virus);
            assert!(b.game.runner_pending.is_none() && b.game.prompt.is_none());
            assert!(targets.iter().all(|uid| has(&b.game.corp.discard, *uid)));
            assert_eq!(piece(&b, source).virus, n);
            batch(&mut b, 1);
            let i = b
                .offers()
                .iter()
                .position(|a| a["answer"] == true)
                .expect("single reward");
            b.choose_index(i, None);
            assert_eq!(piece(&b, source).virus, n + 1);
        }
    }
}

// optionalRewards:52
#[test]
fn order_each_reward_by_source_and_answer_individually_or_in_bulk() {
    for policy in ["smart", "manual", "old"] {
        let mut b = board(Runner);
        let kept = install(&mut b, "friday_chip", "");
        let other = install(&mut b, "consume", "");
        if policy == "old" {
            b.game.pool_version = 5;
        }
        b.game.manual_windows[Runner as usize] = policy == "manual";
        batch(&mut b, 3);
        let mut questions = 0;
        let mut grouped = 0;
        resolve(&mut b, |b, a| {
            if a.iter().any(|m| m["pickPurpose"] == "order") {
                return card(b, a, kept).or_else(|| card(b, a, other));
            }
            let source = b
                .game
                .observe(Runner, &b.game.actions())
                .unwrap()
                .focus?
                .uid;
            let yes = b.game.uid(kept) == source;
            if policy != "manual"
                && let Some(i) = a.iter().position(|m| m["mode"] == if yes { 3 } else { 0 })
            {
                grouped += 1;
                return Some(i);
            }
            if let Some(i) = a.iter().position(|m| m["answer"] == yes) {
                questions += 1;
                return Some(i);
            }
            None
        });
        assert_eq!((piece(&b, kept).virus, piece(&b, other).virus), (3, 0));
        if policy == "manual" {
            assert_eq!(questions, 6)
        } else {
            assert!(grouped > 0);
        }
    }
}

// optionalRewards:101
#[test]
fn each_optional_income_or_counter_award_applies_only_the_named_delta_on_acceptance() {
    use Event::*;
    for (name, event, credit, virus, power) in [
        ("zamba", Exposed, 1, 0, 0),
        ("technoco", TechnologyInstalled, 1, 0, 0),
        ("death_and_taxes", RunnerCardInstalled, 1, 0, 0),
        ("death_and_taxes", InstalledTrashedByRunner, 1, 0, 0),
        ("pad_tap", FirstCorpIncome, 1, 0, 0),
        ("psych_mike", FirstRdAccessEnded, 4, 0, 0),
        ("friday_chip", RunnerTrashedCorp, 0, 1, 0),
        ("consume", RunnerTrashedCorp, 0, 1, 0),
        ("plague", SuccessfulRun, 0, 2, 0),
        ("crypt", SuccessfulArchives, 0, 1, 0),
        ("takobi", FullBreakObserved, 0, 0, 1),
        ("upya", SuccessfulRd, 0, 0, 1),
        ("district_99", FirstEquipmentTrashed, 0, 0, 1),
        ("minds_eye", SuccessfulRd, 0, 0, 1),
        ("mache", FirstPricedAccessTrash, 0, 0, 4),
    ] {
        for yes in [false, true] {
            let mut b = board(Runner);
            let source = if power > 0 || virus > 0 {
                install(&mut b, name, "")
            } else {
                hand(&mut b, name)
            };
            if matches!(b.game.runner_pending, Some(Pending::DesignateServer { .. })) {
                exact(&mut b, Action::Runner(Choice::Assign(Some("rd".into()))));
            }
            let subject = hand(&mut b, "pad_campaign");
            start_run(&mut b, "rd");
            b.game.run.as_mut().unwrap().run_effects_mut().rd_accessed = 4;
            let balances = [b.game.corp.credits, b.game.runner.credits];
            b.game
                .trigger_on(
                    source,
                    event,
                    (event == FirstPricedAccessTrash).then_some(subject),
                )
                .unwrap();
            settle(&mut b);
            let i = b
                .offers()
                .iter()
                .position(|a| a["answer"] == yes)
                .unwrap_or_else(|| panic!("{name} {event:?} {:?}", b.offers()));
            b.choose_index(i, None);
            for (side, bank) in [Corp, Runner].into_iter().zip(balances) {
                let payout = if side == id(name).unwrap().card().side && yes {
                    credit
                } else {
                    0
                };
                assert_eq!(
                    b.game.player(side).credits,
                    bank + payout,
                    "{name} {event:?}"
                );
            }
            let p = piece(&b, source);
            assert_eq!(p.virus, if yes { virus } else { 0 }, "{name}");
            assert_eq!(p.power, if yes { power } else { 0 }, "{name}");
        }
    }
}

// optionalRewards:129
#[test]
fn reopen_the_amount_prompt_before_apocalypse_turns_the_rig_facedown() {
    let mut b = board(Runner);
    let source = install(&mut b, "consume", "");
    for _ in 0..3 {
        install(&mut b, "pad_campaign", "new");
    }
    let event = hand(&mut b, "apocalypse");
    b.game.this_turn.successful = ["hq".into(), "rd".into(), "archives".into()].into();
    act(&mut b, Runner);
    exact(&mut b, Action::Credit);
    play_copy(&mut b, event);
    let ordinary = counter_offer(&b);
    assert_eq!(counter_modes(&b), [0, 1, 2, 3]);
    assert!(piece(&b, source).faceup);
    let restored = b.reopen();
    for (mut b, take) in [(b, 0), (restored, 2)] {
        assert_eq!(counter_offer(&b), ordinary);
        pay(&mut b, take);
        assert_eq!(piece(&b, source).virus, take);
        assert!(!piece(&b, source).faceup);
        assert_eq!(
            b.game
                .corp
                .discard
                .iter()
                .filter(|p| p.id.name() == "pad_campaign")
                .count(),
            3
        );
    }
}
