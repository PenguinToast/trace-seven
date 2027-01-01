//! Event costs, choices and physical card movement from matches/eventEconomy.
use super::runner_table::{Pick::*, Table};
use crate::{Action, Uid, id};

fn heap(t: &mut Table, print: &str) -> Uid {
    let p = t.b.game.create_copy(id(print).unwrap()).unwrap();
    let uid = p.uid;
    t.b.game.runner.discard.insert(0, p);
    uid
}

fn stack(t: &Table, n: usize) -> Vec<Uid> {
    t.b.game.runner.deck.iter().take(n).map(|p| p.uid).collect()
}

fn removed(t: &Table) -> bool {
    t.b.game.runner.removed.iter().any(|p| p.uid == t.source)
}

#[test]
fn event_draws_keep_the_exact_top_copies_and_settle_each_click_and_credit_price() {
    for (print, gain, draw, spent) in [
        ("creative_commission", 5, 0, 2),
        ("easy_mark", 3, 0, 1),
        ("build_script", 1, 2, 1),
        ("process_automation", 2, 1, 1),
        ("lucky_find", 9, 0, 2),
        ("day_job", 10, 0, 4),
        ("quality_time", 0, 5, 1),
        ("game_day", 0, 5, 2),
        ("ritual", 0, 5, 1),
        ("vrcation", 0, 4, 2),
        ("ive_had_worse", 0, 3, 1),
        ("fisk_investment_seminar", 0, 3, 1),
        ("power_nap", 4, 0, 2),
        ("exclusive_party", 2, 1, 1),
        ("calling_in_favors", 2, 0, 1),
        ("mars_for_martians", 2, 1, 1),
        ("diesel", 0, 3, 1),
        ("steelskin_scarring", 0, 3, 1),
        ("sure_gamble", 9, 0, 1),
        ("strike_fund", 4, 0, 1),
    ] {
        let mut t = Table::new(print);
        match print {
            "calling_in_favors" => {
                t.rig("professional_contacts");
                t.rig("kati_jones");
            }
            "mars_for_martians" => {
                t.rig("clan_vengeance");
                t.b.game.runner.tags = 2;
            }
            "power_nap" | "exclusive_party" => {
                heap(&mut t, print);
                heap(&mut t, print);
            }
            _ => {}
        }
        let mut expected = stack(&t, draw);
        t.play();
        let mut actual = t.copies();
        expected.sort_unstable();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{print}");
        assert_eq!(
            t.b.game.corp.hand.len(),
            if print == "fisk_investment_seminar" {
                3
            } else {
                0
            },
            "{print}"
        );
        assert_eq!(t.b.game.runner.credits, t.balance + gain, "{print}");
        assert_eq!(t.b.game.runner.clicks, 6 - spent, "{print}");
    }
}

#[test]
fn last_click_events_do_not_collect_a_second_click_from_the_following_turn() {
    for (print, draws, gain) in [
        ("creative_commission", 0, 5),
        ("vrcation", 4, 0),
        ("ritual", 0, 0),
    ] {
        let mut t = Table::new(print);
        t.b.game.runner.clicks = 1;
        t.play();
        assert_eq!(t.b.game.runner.clicks, 0);
        assert_eq!(t.copies().len(), draws);
        assert_eq!(t.b.game.runner.credits, t.balance + gain);
        t.end_turn();
        t.end_turn();
        assert_eq!(t.b.game.runner.clicks, 4);
    }
}

#[test]
fn selling_one_of_two_matching_installs_keeps_the_other_copy() {
    for (print, target, draw, gain) in [
        ("sell_out", "daily_casts", 2, 4),
        ("spec_work", "cleaver", 2, 4),
        ("isolation", "daily_casts", 0, 7),
    ] {
        let mut t = Table::new(print);
        let keep = t.rig(target);
        let sell = t.rig(target);
        t.play_with(&[Card(sell)]);
        assert!(t.in_rig(keep));
        assert!(t.discarded(sell));
        assert_eq!(t.copies().len(), draw);
        assert_eq!(t.b.game.runner.credits, t.balance + gain);
    }
}

#[test]
fn trading_core_damage_for_clicks_loses_the_only_grip_card() {
    for print in ["amped_up", "running_hot"] {
        let mut t = Table::new(print);
        let lost = t.add("diesel");
        t.play();
        assert_eq!(t.b.game.runner.clicks, 8);
        assert_eq!(t.b.game.runner.core, 1);
        assert!(t.discarded(lost));
    }
}

#[test]
fn recycling_events_combine_grip_and_heap_but_remove_themselves() {
    for (print, remaining) in [("levy_ar_lab_access", 6), ("ashen_epilogue", 1)] {
        let mut t = Table::new(print);
        t.add("diesel");
        heap(&mut t, "torch");
        heap(&mut t, "daily_casts");
        t.play();
        assert_eq!(t.copies().len(), 5);
        assert!(t.b.game.runner.discard.is_empty());
        assert_eq!(t.b.game.runner.deck.len(), remaining);
        assert!(removed(&t));
    }
}

#[test]
fn windfall_only_pays_an_install_cost() {
    for (print, gain) in [("torch", 9), ("sure_gamble", 0)] {
        let mut t = Table::new("windfall");
        t.b.game.runner.deck.clear();
        t.top(print, 1);
        let uid = stack(&t, 1)[0];
        t.play();
        assert!(t.discarded(uid));
        assert_eq!(t.b.game.runner.credits, t.balance + gain);
    }
}

#[test]
fn moshing_exchanges_exactly_the_three_selected_matching_copies() {
    let mut t = Table::new("moshing");
    let keep = t.add("diesel");
    let paid = [t.add("diesel"), t.add("diesel"), t.add("diesel")];
    let mut expected = stack(&t, 3);
    t.play_with(&paid.map(Card));
    expected.push(keep);
    expected.sort_unstable();
    let mut actual = t.copies();
    actual.sort_unstable();
    assert_eq!(actual, expected);
    assert!(paid.iter().all(|&uid| t.discarded(uid)));
    assert_eq!(t.b.game.runner.credits, t.balance + 3);
}

#[test]
fn inject_grants_one_credit_for_each_program_and_keeps_the_other_draws() {
    let mut t = Table::new("inject");
    t.top("torch", 1);
    let mut top = stack(&t, 4);
    let program = top.remove(0);
    t.play();
    assert!(t.discarded(program));
    top.sort_unstable();
    let mut actual = t.copies();
    actual.sort_unstable();
    assert_eq!(actual, top);
    assert_eq!(t.b.game.runner.credits, t.balance + 1);
}

#[test]
fn losing_ive_had_worse_to_a_katana_draws_after_all_damage() {
    let mut t = Table::new("ive_had_worse");
    t.add("diesel");
    t.add("torch");
    t.rez("neural_katana");
    t.run("hq", &[]);
    assert!(t.discarded(t.source));
    assert_eq!(t.copies().len(), 3);
    assert!(
        t.b.game
            .runner
            .hand
            .iter()
            .all(|p| p.id.name() == "sure_gamble")
    );
}

#[test]
fn paper_tripping_clears_every_tag() {
    let mut t = Table::new("paper_tripping");
    t.b.game.runner.tags = 5;
    t.play();
    assert_eq!(t.b.game.runner.tags, 0);
}

// Secret parity guesses and some printed branches have no public answer or
// mode field. Choose their rules action and let the board replay it from save.
fn submit(t: &mut Table, action: Action) {
    let actions = t.b.game.actions();
    let index = actions
        .iter()
        .position(|a| a == &action)
        .unwrap_or_else(|| panic!("{}: expected {action:?} in {actions:?}", t.print));
    t.b.choose_index(index, None);
}

fn begin(t: &mut Table) {
    let uid = t.b.game.uid(t.source);
    t.b.choose(|a| a["kind"] == "play" && a["card"] == uid);
}

#[test]
fn tag_removal_events_allow_zero_one_or_two_tags() {
    for print in ["lie_low", "lawyer_up"] {
        for n in 0..=2 {
            let mut t = Table::new(print);
            t.b.game.runner.tags = 2;
            begin(&mut t);
            if print == "lie_low" {
                t.b.choose(|a| a["mode"] == "remove-tags");
            }
            submit(
                &mut t,
                Action::Runner(crate::runner::Choice::Amount(i16::try_from(n).unwrap())),
            );
            t.finish(&[]);
            assert_eq!(t.b.game.runner.tags, 2 - n);
            assert_eq!(t.copies().len(), if print == "lie_low" { 0 } else { 3 });
            assert_eq!(t.b.game.runner.clicks, 4);
            assert_eq!(t.b.game.runner.credits, t.balance);
        }
    }
}

#[test]
fn selecting_a_draw_or_payout_resolves_only_the_chosen_instruction() {
    for (print, payout) in [
        ("office_supplies", 4),
        ("wildcat_strike", 6),
        ("lie_low", 0),
    ] {
        for draw in [true, false] {
            if !draw && payout == 0 {
                continue;
            }
            let mut t = Table::new(print);
            t.b.game.runner.tags = 2;
            if print == "office_supplies" {
                begin(&mut t);
                submit(&mut t, Action::Answer(!draw));
                t.finish(&[]);
            } else {
                t.play_with(&[Mode(if draw { "draw" } else { "gain" })]);
            }
            assert_eq!(t.b.game.runner.tags, 2);
            assert_eq!(
                t.b.game.runner.credits,
                t.balance + if draw { 0 } else { payout }
            );
            assert_eq!(t.copies().len(), if draw { 4 } else { 0 });
        }
    }
}

#[test]
fn networking_removes_one_tag_before_its_optional_buyback() {
    for yes in [false, true] {
        let mut t = Table::new("networking");
        t.b.game.runner.tags = 2;
        begin(&mut t);
        assert_eq!(t.b.game.runner.tags, 1);
        assert_eq!(t.b.game.runner.credits, t.balance);
        t.finish(&[Answer(yes)]);
        assert_eq!(t.b.game.runner.tags, 1);
        assert_eq!(t.copies().contains(&t.source), yes);
        assert_eq!(t.discarded(t.source), !yes);
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(yes));
    }
}

#[test]
fn mining_accident_removes_itself_after_either_corp_choice() {
    for pay in [false, true] {
        let mut t = Table::new("mining_accident");
        for site in ["hq", "rd", "archives"] {
            t.b.game.this_turn.successful.push(site.into());
        }
        t.play_with(&[Answer(pay)]);
        assert_eq!(t.b.game.bad_pub, u8::from(!pay));
        assert_eq!(t.b.game.corp.credits, if pay { 25 } else { 30 });
        assert!(removed(&t));
    }
}

#[test]
fn grip_trash_rewards_can_be_declined_without_losing_the_event_payout() {
    for (print, draw, gain) in [("steelskin_scarring", 2, 0), ("strike_fund", 0, 2)] {
        for yes in [false, true] {
            let mut t = Table::new("guinea_pig");
            let trashed = t.add(print);
            t.play_with(&[Answer(yes)]);
            assert_eq!(t.copies().len(), if yes { draw } else { 0 });
            assert_eq!(
                t.b.game.runner.credits,
                t.balance + 10 + if yes { gain } else { 0 }
            );
            assert!(t.discarded(trashed));
        }
    }
}

#[test]
fn carpe_diem_pays_whether_or_not_the_mark_is_run() {
    for run in [false, true] {
        let mut t = Table::new("carpe_diem");
        t.play_with(&[Answer(run)]);
        assert_eq!(t.b.game.this_turn.successful.len(), usize::from(run));
        assert_eq!(t.b.game.runner.credits, t.balance + 4);
    }
}

#[test]
fn push_your_luck_settles_both_parities_including_a_zero_bid() {
    for bid in [0, 3, 4] {
        for even in [false, true] {
            let mut t = Table::new("push_your_luck");
            begin(&mut t);
            submit(&mut t, Action::Bid(bid));
            submit(&mut t, Action::Answer(!even));
            t.finish(&[]);
            let guessed = (bid % 2 == 0) == even;
            assert_eq!(
                t.b.game.runner.credits,
                t.balance + if guessed { -bid } else { bid }
            );
        }
    }
}

#[test]
fn blueberry_diesel_can_bottom_one_of_two_without_disrupting_the_other_cards() {
    for bottom in [false, true] {
        let mut t = Table::new("blueberry_diesel");
        t.top("diesel", 1);
        let top = stack(&t, 3);
        t.play_with(&[if bottom {
            Card(top[0])
        } else {
            Mode("decline")
        }]);
        assert_eq!(t.copies(), if bottom { &top[1..] } else { &top[..2] });
        if bottom {
            assert_eq!(t.b.game.runner.deck.last().unwrap().uid, top[0]);
        }
    }
}

#[test]
fn express_delivery_takes_only_the_selected_copies_in_selection_order() {
    for (print, n) in [("express_delivery", 1), ("reboot_express_delivery", 2)] {
        let mut t = Table::new(print);
        t.top("torch", 1);
        t.top("cleaver", 1);
        let top = stack(&t, 2);
        let chosen = [top[1], top[0]];
        t.play_with(&chosen.map(Card)[..n]);
        assert_eq!(t.copies(), &chosen[..n]);
        assert_eq!(t.b.game.runner.deck.len(), 10 - n);
    }
}

#[test]
fn stakeout_only_charges_for_the_extra_non_run_card() {
    for extra in [false, true] {
        let mut t = Table::new("reboot_stakeout");
        t.top("inside_job", 1);
        t.top("cleaver", 1);
        let top = stack(&t, 2);
        begin(&mut t);
        t.finish_with(
            &[if extra { Card(top[0]) } else { Mode("decline") }],
            &[Mode("decline")],
        );
        assert_eq!(t.b.game.runner.credits, t.balance - i16::from(extra));
        let chosen = [top[1], top[0]];
        assert_eq!(t.copies(), &chosen[..1 + usize::from(extra)]);
    }
}

#[test]
fn company_mixer_redraws_only_for_copies_actually_bottomed() {
    for exchange in [false, true] {
        let mut t = Table::new("reboot_company_mixer");
        let card = t.add("cleaver");
        let top = stack(&t, 2);
        begin(&mut t);
        t.finish_with(
            &[if exchange {
                Card(card)
            } else {
                Mode("decline")
            }],
            &[Mode("decline")],
        );
        if exchange {
            assert_eq!(t.b.game.runner.deck.last().unwrap().uid, card);
            assert_eq!(t.copies(), top);
        } else {
            assert_eq!(t.copies(), [card, top[0]]);
        }
    }
}

#[test]
fn repurpose_trashes_exactly_three_installs_to_draw_seven() {
    let mut t = Table::new("reboot_repurpose");
    let rig = ["unity", "cleaver", "akamatsu_mem_chip", "daily_casts"].map(|name| t.rig(name));
    t.play_with(&rig.map(Card)[..3]);
    assert!(rig[..3].iter().all(|&uid| t.discarded(uid)));
    assert!(t.in_rig(rig[3]));
    assert_eq!(t.copies().len(), 7);
}

#[test]
fn independent_thinking_doubles_its_entire_draw_when_a_directive_is_trashed() {
    for n in 0..=2 {
        let mut t = Table::new("independent_thinking");
        let targets = [t.rig("unity"), t.rig("find_the_truth")];
        let mut picks = targets.map(Card)[..n].to_vec();
        if n < 2 {
            picks.push(Mode("decline"));
        }
        t.play_with(&picks);
        assert_eq!(t.b.game.rig.len(), 2 - n);
        assert_eq!(t.copies().len(), if n == 2 { 4 } else { n });
    }
}

#[test]
fn freelance_coding_contract_pays_for_only_the_programs_surrendered() {
    for n in 0..=2 {
        let mut t = Table::new("freelance_coding_contract");
        let targets = [t.add("unity"), t.add("cleaver")];
        let mut picks = targets.map(Card)[..n].to_vec();
        if n < 2 {
            picks.push(Mode("decline"));
        }
        t.play_with(&picks);
        assert_eq!(t.b.game.runner.credits, t.balance + 2 * n as i16);
        assert_eq!(t.copies().len(), 2 - n);
    }
}

#[test]
fn katorga_breakout_returns_the_chosen_copy_from_the_heap() {
    let mut t = Table::new("katorga_breakout");
    let diesel = heap(&mut t, "diesel");
    let torch = heap(&mut t, "torch");
    t.play_with(&[Site("hq"), Card(diesel)]);
    assert_eq!(t.copies(), [diesel]);
    assert!(t.discarded(torch));
}

#[test]
fn labor_rights_recovers_three_selected_copies_then_draws_one() {
    let mut t = Table::new("labor_rights");
    let diesel = heap(&mut t, "diesel");
    let top = stack(&t, 3);
    t.play_with(&[Card(diesel), Card(top[0]), Card(top[2])]);
    assert_eq!(t.b.game.runner.discard.len(), 1);
    assert!(t.discarded(top[1]));
    assert_eq!(t.copies().len(), 1);
    assert!(removed(&t));
}

#[test]
fn deuces_wild_only_exposes_and_runs_when_chosen() {
    for run in [false, true] {
        let mut t = Table::new("deuces_wild");
        t.b.game.runner.tags = 1;
        let ice = t.put("ice_wall", "rd", false);
        t.put("enigma", "hq", false);
        t.add("project_atlas");
        if run {
            begin(&mut t);
            t.finish_with(&[Mode("tag"), Mode("run")], &[Card(ice), Site("hq")]);
        } else {
            t.play_with(&[Mode("gain"), Mode("draw")]);
        }
        assert_eq!(t.b.game.runner.tags, u16::from(!run));
        assert_eq!(t.b.game.runner.credits, t.balance + if run { 0 } else { 3 });
        assert_eq!(t.copies().len(), if run { 0 } else { 2 });
        assert_eq!(t.b.game.runner.points, if run { 2 } else { 0 });
        assert_eq!(t.b.game.piece(ice).unwrap().runner_seen, run);
    }
}

#[test]
fn making_an_entrance_orders_only_the_untrashed_remainder() {
    for trash in [false, true] {
        let mut t = Table::new("making_an_entrance");
        let mut order = stack(&t, 6);
        let first = order[0];
        if trash {
            order.remove(0);
        }
        order.reverse();
        let mut picks = vec![Mode("decline")];
        picks.extend(order.iter().copied().map(Card));
        begin(&mut t);
        t.finish_with(&[if trash { Card(first) } else { Mode("decline") }], &picks);
        assert_eq!(t.discarded(first), trash);
        assert_eq!(stack(&t, order.len()), order);
    }
}

#[test]
fn harmony_ar_therapy_leaves_a_duplicate_title_in_the_heap() {
    for yes in [false, true] {
        let mut t = Table::new("harmony_ar_therapy");
        let a = heap(&mut t, "diesel");
        let b = heap(&mut t, "diesel");
        let c = heap(&mut t, "torch");
        begin(&mut t);
        t.finish_with(
            &[if yes { Card(a) } else { Mode("decline") }],
            &[Card(c), Mode("decline")],
        );
        assert!(t.discarded(b));
        for uid in [a, c] {
            assert_eq!(t.discarded(uid), !yes);
            assert_eq!(t.b.game.runner.deck.iter().any(|p| p.uid == uid), yes);
        }
        assert!(removed(&t));
    }
}
