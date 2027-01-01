//! Being tagged, counting effective tags and removing physical tokens are
//! three distinct operations, including when the cost spends the last token.
use super::*;

mod status;

fn informer() -> Board {
    let mut b = fixture();
    let host = install(&mut b, "kati_jones", "");
    let op = hand(&mut b, "mca_informant");
    granted(&mut b, op, &[host]);
    assert_eq!(piece(&b, op).host, Some(host));
    b.game.corp.clicks = 3;
    b.game.corp.credits = 20;
    b.game.phase = Phase::Action;
    b.game.side = Corp;
    b
}

#[test]
fn an_informant_cannot_fund_a_stale_rez_answer_after_the_last_token_was_removed() {
    let mut b = informer();
    let source = install(&mut b, "piranhas", "hq");
    let price = piece(&b, source).id.card().cost.unwrap();
    b.game.runner.tags = 1;
    b.game.begin_rez(source, price).unwrap();
    b.game.settle().unwrap();
    assert!(b.game.actions().contains(&Action::Answer(false)));

    let mut expired = b.reopen();
    let balance = expired.game.corp.credits;
    expired.game.runner.tags = 0;
    assert!(expired.game.is_tagged());
    assert!(!expired.game.actions().contains(&Action::Answer(false)));
    assert!(
        expired
            .game
            .settle_rez(source, price, Action::Answer(false))
            .is_err()
    );
    assert_eq!(expired.game.corp.credits, balance);
    assert!(!piece(&expired, source).rezzed);
    expired.game.apply(Action::Answer(true)).unwrap();
    assert_eq!(expired.game.bad_pub, 1);

    b.game.apply(Action::Answer(false)).unwrap();
    assert_eq!((b.game.runner.tags, b.game.effective_tags()), (0, 1));
    assert_eq!(b.game.bad_pub, 0);
    assert!(piece(&b, source).rezzed);
}

#[test]
fn newly_funded_damage_counts_added_tags_without_disclosing_hq() {
    use crate::priority::{Decision, Mode, policy};
    for hidden in ["mindscaping", "hedge_fund"] {
        for grip in [1, 2] {
            let mut b = informer();
            b.game.formats = ["unlimited".into(), "unlimited".into()];
            let lunch = install(&mut b, "no_free_lunch", "");
            b.game.corp.hand.clear();
            hand(&mut b, hidden);
            b.game.corp.credits = 1;
            b.game.runner.hand.truncate(grip);
            b.game.runner.tags = 1;
            b.game.after_action().unwrap();
            explicit(&mut b, Action::Continue);
            let removal = Action::Ability {
                uid: lunch,
                index: 1,
            };
            assert!(b.game.actions().contains(&removal));
            explicit(&mut b, Action::Continue);
            explicit(&mut b, Action::Credit);
            explicit(&mut b, Action::Continue);
            let menu = b.game.actions();
            assert!(menu.contains(&removal));
            let response = policy(&b.game, &menu, Mode::Smart, true);
            if grip == 1 {
                assert_eq!(response, Decision::Stop);
                explicit(&mut b, removal);
                assert_eq!((b.game.runner.tags, b.game.effective_tags()), (0, 1));
            } else {
                assert!(matches!(response, Decision::Pass(i) if menu[i] == Action::Continue));
            }
        }
    }
}

#[test]
fn nihilo_removes_bad_publicity_even_when_the_only_tag_is_hosted() {
    for tokens in [0, 1, 2] {
        let mut b = informer();
        let source = live(&mut b, "nihilo_agent", "new");
        b.game.bad_pub = 1;
        b.game.runner.tags = tokens;
        b.game.trigger(source, crate::Event::TurnStarted).unwrap();
        let mut cold = b.reopen();
        for board in [&mut b, &mut cold] {
            board.game.begin_recording();
            board.game.settle().unwrap();
            assert_eq!(board.game.bad_pub, 0);
            assert_eq!(board.game.runner.tags, tokens.saturating_sub(1));
            assert_eq!(board.game.effective_tags(), board.game.runner.tags + 1);
            let removal = (tokens > 0).then_some((Corp, -1));
            assert_eq!(tag_changes(board), removal.as_slice());
        }
        assert_eq!(b.game.activity(), cold.game.activity());
    }
}

#[test]
fn bigger_picture_confirms_zero_when_the_only_tag_is_hosted() {
    let mut b = informer();
    let balances = (b.game.corp.credits, b.game.runner.credits);
    play(&mut b, "bigger_picture");
    b.choose(|a| a["mode"] == "take");
    let keep = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0));
    assert_eq!(b.game.actions(), std::slice::from_ref(&keep));
    explicit(&mut b, keep);
    assert_eq!((b.game.corp.credits, b.game.runner.credits), balances);
    assert_eq!((b.game.runner.tags, b.game.effective_tags()), (0, 1));
    assert!(tag_changes(&b).is_empty());
}

#[test]
fn hosted_tag_counts_toward_thresholds_advancement_and_net_damage() {
    let mut b = informer();
    let wall = install(&mut b, "ice_wall", "rd");
    b.game.runner.tags = 1;
    play(&mut b, "shipment_from_vladisibirsk");
    for _ in 0..4 {
        if !b.game.actions().contains(&Action::Select(wall)) {
            break;
        }
        select(&mut b, wall);
    }
    assert_eq!(piece(&b, wall).advancement, 4);
    play(&mut b, "psychographics");
    assert!(!b.game.actions().contains(&Action::CorpChoice(
        crate::corp_extra::orders::Choice::Amount(3)
    )));
    amount(&mut b, 2);
    if b.game.actions().contains(&Action::Select(wall)) {
        select(&mut b, wall);
    }
    assert_eq!(piece(&b, wall).advancement, 6);
    let grip = b.game.runner.hand.len();
    play(&mut b, "mindscaping");
    boolean(&mut b, false);
    assert_eq!(b.game.runner.hand.len(), grip - 2);
    assert_eq!(b.game.runner.tags, 1);
}

#[test]
fn psychographics_keeps_the_paid_amount_across_restore_at_the_byte_boundary() {
    use crate::corp_extra::orders::Choice;
    for n in [255_i16, 256] {
        let mut b = informer();
        b.game.corp.credits = n + 1;
        b.game.runner.tags = (n - 1) as u16;
        let first = install(&mut b, "ice_wall", "rd");
        let second = install(&mut b, "ice_wall", "hq");
        play(&mut b, "psychographics");
        let price = |x| Action::CorpChoice(Choice::Amount(x));
        let offers = b.game.actions();
        assert!(offers.contains(&price(n)));
        assert!(!offers.contains(&price(n + 1)));
        explicit(&mut b, price(n));
        assert_eq!(b.game.corp.credits, 1);
        assert!(b.game.actions().contains(&Action::Select(second)));
        let mut cold = b.reopen();
        select(&mut cold, second);
        assert_eq!(piece(&cold, first).advancement, 0);
        assert_eq!(piece(&cold, second).advancement, n);
        assert_eq!(cold.game.runner.tags, (n - 1) as u16);
        assert_eq!(cold.game.corp.credits, 1);
    }
}

#[test]
fn meteor_mining_counts_the_informant_without_spending_a_tag() {
    use super::super::{identity, operation_modes};
    use crate::corp_extra::orders::Choice;
    for tags in [0, 1] {
        let mut b = informer();
        b.game.runner.tags = tags;
        while b.game.runner.hand.len() < 7 {
            hand(&mut b, "diesel");
        }
        let agenda = identity::agenda(&mut b, "meteor_mining", "new");
        operation_modes::score(&mut b, agenda);
        let damage = Action::CorpChoice(Choice::Amount(2));
        assert_eq!(b.game.actions().contains(&damage), tags == 1);
        if tags == 1 {
            identity::exact(&mut b, damage);
            assert!(b.game.runner.hand.is_empty());
        } else {
            identity::exact(&mut b, Action::CorpChoice(Choice::Amount(1)));
            assert_eq!(b.game.runner.hand.len(), 7);
        }
        assert_eq!(b.game.runner.tags, tags);
        assert_eq!(b.game.effective_tags(), tags + 1);
    }
}

#[test]
fn lie_low_quotes_only_removable_tags() {
    use super::super::{identity, operation_modes, roots};
    for tags in [0, 1] {
        let mut b = informer();
        operation_modes::runner(&mut b);
        b.game.runner.tags = tags;
        play(&mut b, "lie_low");
        let remove = b
            .offers()
            .into_iter()
            .find(|offer| offer["mode"] == "remove-tags")
            .unwrap();
        assert_eq!(remove["terms"]["detail"]["key"] == "No tags", tags == 0);
        b.choose(|offer| offer["mode"] == "remove-tags");
        if tags == 1 {
            let remove = |n| Action::Runner(crate::runner::Choice::Amount(n));
            assert!(!b.game.actions().contains(&remove(2)));
            identity::exact(&mut b, remove(1));
        }
        roots::finish(&mut b);
        assert_eq!(b.game.runner.tags, 0);
        assert_eq!(b.game.effective_tags(), 1);
    }
}

#[test]
fn borrowed_goods_still_gives_a_tag_with_an_informant() {
    use super::super::operation_modes;
    for tags in [0, 1] {
        let mut b = informer();
        operation_modes::runner(&mut b);
        b.game.runner.tags = tags;
        let hardware = hand(&mut b, "borrowed_goods");
        b.card("borrowed_goods");
        assert!(installed(&b, hardware));
        assert_eq!(b.game.runner.tags, 1);
        assert_eq!(b.game.effective_tags(), 2);
    }
}

#[test]
fn hosted_tags_cannot_pay_for_operations_or_an_install_bonus() {
    let mut b = informer();
    install(&mut b, "ice_wall", "hq");
    super::super::roots::finish(&mut b);
    for print in ["backroom_machinations", "unleash", "end_of_the_line"] {
        let op = hand(&mut b, print);
        denied(&mut b, op);
        // A granted play can reach the payment boundary without going
        // through the ordinary action menu. An unpaid play cannot resolve.
        let mut stale = b.reopen();
        let card = stale.game.take(op).unwrap();
        assert_eq!(
            stale
                .game
                .play_with_costs(card, None, false, crate::Location::Other),
            Err("Missing tag"),
        );
        assert!(stale.game.corp.resolving.is_empty());
        b.game.runner.tags = 1;
        assert!(playable(&b, op), "{print}");
        b.game.runner.tags = 0;
    }
    let agenda = hand(&mut b, "project_atlas");
    play(&mut b, "greasing_the_palm");
    install_from_offer(&mut b, agenda);
    assert!(!b.game.actions().contains(&Action::Answer(true)));
    assert_eq!(piece(&b, agenda).advancement, 0);
}

#[test]
fn enforcement_spends_only_counters_then_checks_whether_the_runner_is_still_tagged() {
    for source in ["mca", "paparazzi", "neither"] {
        let mut b = if source == "mca" {
            informer()
        } else {
            fixture()
        };
        if source == "paparazzi" {
            install(&mut b, "paparazzi", "");
        }
        let stolen = scored(&mut b, Runner, "hostile_takeover");
        b.game.runner.tags = 1;
        play(&mut b, "ip_enforcement");
        assert!(!b.game.actions().contains(&Action::CorpChoice(
            crate::corp_extra::orders::Choice::Amount(2)
        )));
        amount(&mut b, 1);
        install_from_offer(&mut b, stolen);
        assert_eq!(b.game.runner.tags, 0, "{source}");
        assert_eq!(
            piece(&b, stolen).advancement,
            i16::from(source != "neither"),
            "{source}"
        );
    }
}

#[test]
fn always_tagged_satisfies_the_play_restriction_even_without_counters() {
    for print in [
        "closed_accounts",
        "scorched_earth",
        "big_brother",
        "freelancer",
        "bad_times",
        "the_all_seeing_i",
        "exchange_of_information",
        "subcontract",
        "self_growth_program",
        "market_forces",
        "high_profile_target",
        "retribution",
        "trust_operation",
        "hypoxia",
        "bigger_picture",
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        install(&mut b, "kati_jones", "");
        install(&mut b, "cleaver", "");
        scored(&mut b, Corp, "hostile_takeover");
        scored(&mut b, Runner, "project_atlas");
        let op = hand(&mut b, print);
        denied(&mut b, op);
        install(&mut b, "paparazzi", "");
        assert!(playable(&b, op), "{print}");
    }
}

#[test]
fn two_tag_operations_refuse_one_then_resolve_in_full() {
    for (print, damage) in [
        ("traffic_accident", 2),
        ("boom", 7),
        ("shipment_from_vladisibirsk", 0),
    ] {
        let mut b = fixture();
        b.game.corp.credits = 20;
        let wall = install(&mut b, "ice_wall", "rd");
        for _ in 0..3 {
            hand(&mut b, "sure_gamble");
        }
        let grip = b.game.runner.hand.len();
        let op = hand(&mut b, print);
        b.game.runner.tags = 1;
        denied(&mut b, op);
        b.game.runner.tags = 2;
        granted(&mut b, op, &[wall]);
        assert_eq!(b.game.runner.hand.len(), grip - damage, "{print}");
        if damage == 0 {
            assert_eq!(piece(&b, wall).advancement, 4);
        }
    }
}

fn tag_changes(b: &Board) -> Vec<(Side, i32)> {
    b.game
        .activity()
        .events
        .iter()
        .filter_map(|event| match event.fact {
            crate::Occurrence::Tags { by, delta, .. } => Some((by, delta)),
            _ => None,
        })
        .collect()
}

fn score_with_informant(print: &str) -> Board {
    let mut b = informer();
    let agenda = super::super::identity::agenda(&mut b, print, "new");
    b.game.phase = Phase::Response;
    explicit(&mut b, Action::Score(agenda));
    b.game.phase = Phase::Action;
    b.game.corp.clicks = 0;
    b
}

#[test]
fn witch_hunt_removes_only_counters_before_giving_three_new_tags() {
    for (tokens, changes) in [
        (0, vec![(Runner, 3)]),
        (300, vec![(Corp, -300), (Runner, 3)]),
    ] {
        let mut b = score_with_informant("witch_hunt");
        b.game.runner.tags = tokens;
        explicit(&mut b, Action::EndTurn);
        assert_eq!(tag_changes(&b), changes);
        assert_eq!(b.game.this_turn.removed_tag, tokens > 0);
        assert_eq!((b.game.runner.tags, b.game.effective_tags()), (3, 4));
        assert_eq!(b.game.phase, Phase::End);
        explicit(&mut b, Action::Continue);
        explicit(&mut b, Action::Continue);
        assert!(tag_changes(&b).is_empty());
        assert_eq!((b.game.runner.tags, b.game.effective_tags()), (3, 4));
    }
}

#[test]
fn breaking_news_expires_only_available_tag_counters_at_turn_end() {
    for (print, awarded) in [("breaking_news", 2), ("reboot_breaking_news", 1)] {
        for remaining in 0..=awarded {
            let mut b = score_with_informant(print);
            assert_eq!(b.game.runner.tags, awarded);
            assert_eq!(tag_changes(&b), [(Runner, i32::from(awarded))]);
            b.game.remove_tags_by(Runner, awarded - remaining).unwrap();
            b.game.settle().unwrap();
            explicit(&mut b, Action::EndTurn);
            assert!(tag_changes(&b).is_empty());
            assert_eq!(b.game.runner.tags, remaining);
            explicit(&mut b, Action::Continue);
            explicit(&mut b, Action::Continue);
            let removal = (remaining > 0).then_some((Corp, -i32::from(remaining)));
            assert_eq!(tag_changes(&b), removal.as_slice());
            assert_eq!(b.game.active, Runner);
            assert_eq!((b.game.runner.tags, b.game.effective_tags()), (0, 1));
        }
    }
}

#[test]
fn paper_tripping_leaves_the_hosted_tag_and_reports_only_counter_losses() {
    for tokens in [0, 300] {
        let mut b = informer();
        super::super::operation_modes::runner(&mut b);
        b.game.this_turn.acted = false;
        b.game.runner.tags = tokens;
        play(&mut b, "paper_tripping");
        let removal = (tokens > 0).then_some((Runner, -i32::from(tokens)));
        assert_eq!(tag_changes(&b), removal.as_slice());
        assert_eq!(b.game.this_turn.removed_tag, tokens > 0);
        assert_eq!((b.game.runner.tags, b.game.effective_tags()), (0, 1));
        assert!(!b.game.actions().contains(&Action::RemoveTag));
    }
}
