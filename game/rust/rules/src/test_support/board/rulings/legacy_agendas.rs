use super::*;

#[test]
fn quarantine_zeroes_only_first_trace_link_and_preserves_cloud_memory() {
    ruling!(
        [118],
        "Quarantine zeroes the first trace including hardware link but leaves cloud memory free"
    );
    let mut b = board(Corp);
    identity(&mut b, "kate_mac_mccaffrey_digital_tinker");
    roots::install(&mut b, "rabbit_hole", "");
    resolve(&mut b, |_, _| None);
    install(&mut b, "zu_13_key_master", "");
    scored(&mut b, Corp, "net_quarantine");
    for link in [0, 2] {
        let source = hand(&mut b, "sea_source");
        crate::trace::begin_at(
            &mut b.game,
            source,
            crate::cards::trace::Bid {
                base: 1,
                ..crate::cards::trace::Bid::ABILITY
            },
        )
        .unwrap();
        settle(&mut b);
        for side in [Corp, Runner] {
            assert_eq!(b.game.side, side);
            assert_eq!(frame(&b, side)["traceBid"]["link"], link);
            assert_eq!(runner::memory(&b.game), 0);
            exact(&mut b, Action::Bid(0));
        }
        finish(&mut b);
    }
}

#[test]
fn information_sifting_supersedes_hq_selection_after_losing_psi() {
    ruling!(
        [187],
        "Information Sifting replaces the normal HQ choices even if the Corp wins psi"
    );
    let mut b = board(Runner);
    scored(&mut b, Corp, "dedicated_neural_net");
    let agenda = hand(&mut b, "hostile_takeover");
    let other = hand(&mut b, "hedge_fund");
    play(&mut b, "information_sifting");
    let mut chosen = false;
    resolve(&mut b, |b, offers| {
        if b.game.actions().contains(&Action::Bid(0)) {
            return b
                .game
                .actions()
                .iter()
                .position(|a| *a == Action::Bid(i16::from(b.game.side == Corp)));
        }
        if b.game.side == Corp {
            return card(b, offers, agenda);
        }
        let first = b
            .game
            .actions()
            .iter()
            .position(|a| *a == Action::Runner(runner::Choice::Amount(0)));
        if first.is_some() {
            assert!(b.game.run.as_ref().unwrap().hq_selector.is_some());
            chosen = true;
        }
        first
    });
    assert!(chosen);
    assert!(has(&b.game.runner.scored, agenda));
    assert_eq!(ids(&b.game.corp.hand), [other]);
}

#[test]
fn rewiring_samples_the_shrinking_grip_and_preserves_random_bottom_order() {
    ruling!(
        [213],
        "Brain Rewiring samples the grip without replacement in random bottom order"
    );
    let mut b = board(Corp);
    for name in ["sure_gamble", "corroder", "diesel"] {
        hand(&mut b, name);
    }
    let drawn = b.game.runner.deck[0].uid;
    score(&mut b, "brain_rewiring");
    let mut expected = b.game.clone();
    let mut grip = ids(&expected.runner.hand);
    let bottom = [
        grip.remove(expected.random(3)),
        grip.remove(expected.random(2)),
    ];
    amount(&mut b, 2);
    assert_eq!(b.game.random_index, expected.random_index);
    let stack = ids(&b.game.runner.deck);
    assert_eq!(&stack[stack.len() - 2..], bottom);
    assert_eq!(b.game.runner.hand.len(), 2);
    assert!(has(&b.game.runner.hand, grip[0]) && has(&b.game.runner.hand, drawn));
}

#[test]
fn a_multi_break_can_stop_after_one_armored_servers_payment() {
    ruling!(
        [219],
        "A multi-break can stop after paying Armored Servers for one row"
    );
    let mut b = board(Runner);
    live(&mut b, "wall_of_thorns", "rd");
    let breaker = install(&mut b, "corroder", "");
    grip(&mut b, 4);
    let tax = scored(&mut b, Corp, "armored_servers");
    edit(&mut b, tax).agenda = 1;
    act(&mut b, Runner);
    b.hold(Corp, "initiation");
    b.run("rd");
    roots::during(&mut b, |a| {
        a["id"] == "armored_servers" && a["kind"] == "ability"
    });
    b.hold(Runner, "encounter-ice");
    roots::through(&mut b, |b| {
        b.game.side == Runner && b.game.window() == Some("encounter-ice")
    });
    run::select(
        &mut b.game,
        breaker,
        trace7_cards::ice::BreakLimit::Fixed(2),
    )
    .unwrap();
    exact(&mut b, Action::Encounter(run::Choice::Sub(0)));
    let paid = b.game.runner.hand[0].uid;
    exact(&mut b, Action::Encounter(run::Choice::Done));
    exact(&mut b, Action::Select(paid));
    assert_eq!(
        b.game
            .run
            .as_ref()
            .unwrap()
            .subs
            .iter()
            .filter(|r| r.broken)
            .count(),
        1
    );
    assert_eq!(b.game.runner.hand.len(), 3);
    assert!(has(&b.game.runner.discard, paid));
}

#[test]
fn tori_never_replaces_runner_damage_paid_to_steal_obokata() {
    ruling!(
        [242],
        "Tori cannot replace the Runner’s damage as an Obokata steal cost"
    );
    let mut b = board(Runner);
    grip(&mut b, 5);
    let tori = live(&mut b, "tori_hanzo", "rd");
    let prize = top(&mut b, "obokata_protocol");
    act(&mut b, Runner);
    b.run("rd");
    resolve(&mut b, |b, a| {
        assert!(!(b.game.side == Corp && b.game.prompt.is_some_and(|p| p.source == tori)));
        a.iter()
            .position(|r| r["access"] == "steal")
            .or_else(|| a.iter().position(|r| r["accessSource"] == "rd"))
    });
    assert!(has(&b.game.runner.scored, prize));
    assert_eq!(b.game.runner.core, 0);
    assert_eq!(b.game.runner.hand.len(), 1);
}

#[test]
fn reeducation_leaves_a_smaller_grip_intact_but_returns_hq_in_order() {
    ruling!(
        [245],
        "Reeducation moves no grip cards when the Corp returns more cards than the Runner holds"
    );
    let mut b = board(Corp);
    let a = hand(&mut b, "sure_gamble");
    let h = hand(&mut b, "hedge_fund");
    let t = hand(&mut b, "hostile_takeover");
    score(&mut b, "reeducation");
    choose(&mut b, h);
    choose(&mut b, t);
    assert_eq!(ids(&b.game.runner.hand), [a]);
    let deck = ids(&b.game.corp.deck);
    assert_eq!(&deck[deck.len() - 2..], [h, t]);
    assert_eq!(b.game.corp.hand.len(), 2);
}

#[test]
fn bacterial_reordering_renews_the_top_access_but_not_its_buried_neighbor() {
    ruling!(
        [283],
        "Reordering with Bacterial Programming makes a previously accessed top card eligible again"
    );
    let mut b = board(Runner);
    let buried = top(&mut b, "hostile_takeover");
    let agenda = top(&mut b, "bacterial_programming");
    let gift = top(&mut b, "celebrity_gift");
    play(&mut b, "the_makers_eye");
    let mut count = 0;
    resolve(&mut b, |b, offers| {
        count += b
            .game
            .activity()
            .events
            .iter()
            .filter(|e| matches!(&e.fact,crate::Occurrence::Accessed{card,..} if card.uid==gift))
            .count();
        if b.game.side == Corp {
            return offers
                .iter()
                .position(|a| a["answer"] == true)
                .or_else(|| pass(offers))
                .or_else(|| card(b, offers, gift))
                .or(Some(0));
        }
        offers.iter().position(|a| a["access"] == "steal")
    });
    assert!(has(&b.game.runner.scored, agenda));
    assert!(has(&b.game.corp.deck, buried));
    assert_eq!(count, 2);
}

#[test]
fn bacterial_hq_and_archives_additions_preserve_remaining_access_limits_and_visibility() {
    ruling!(
        [283],
        "New HQ candidates use remaining accesses only. New Archives candidates stay facedown"
    );
    for site in ["hq", "archives"] {
        let mut b = board(Runner);
        install(&mut b, "hq_interface", "");
        let a = top(&mut b, "hostile_takeover");
        let c = top(
            &mut b,
            if site == "hq" {
                "hostile_takeover"
            } else {
                "celebrity_gift"
            },
        );
        let agenda = if site == "hq" {
            hand(&mut b, "bacterial_programming")
        } else {
            roots::archived(&mut b, "bacterial_programming")
        };
        b.run(site);
        let mut stage = 0;
        resolve(&mut b, |b, offers| {
            if b.game.side == Corp {
                if let Some(yes) = offers.iter().position(|a| a["answer"] == true) {
                    return Some(yes);
                }
                if let Some(stop) = pass(offers) {
                    if stage == usize::from(site == "archives")
                        && let Some(i) = card(b, offers, a).or_else(|| card(b, offers, c))
                    {
                        return Some(i);
                    }
                    stage += 1;
                    return Some(stop);
                }
                return Some(0);
            }
            offers.iter().position(|a| a["access"] == "steal")
        });
        assert!(has(&b.game.runner.scored, agenda));
        assert_eq!(b.game.runner.scored.len(), 2, "{site}");
        if site == "hq" {
            assert_eq!(b.game.corp.hand.len(), 1);
        } else {
            assert!(has(&b.game.runner.scored, a));
            assert!(has(&b.game.corp.discard, c));
            assert!(!piece(&b, c).faceup);
        }
    }
}

#[test]
fn both_armed_intimidation_penalties_allow_prevention() {
    ruling!(
        [293],
        "Either choice on Armed Intimidation permits prevention"
    );
    for tags in [true, false] {
        let mut b = board(Corp);
        let tool = install(&mut b, if tags { "decoy" } else { "crash_space" }, "");
        grip(&mut b, 6);
        score(&mut b, "armed_intimidation");
        boolean(&mut b, !tags);
        resolve(&mut b, |b, a| {
            b.game
                .actions()
                .iter()
                .position(|a| *a == Action::Prevent(3))
                .or_else(|| card(b, a, tool))
                .or_else(|| a.iter().position(|r| r["answer"] == true))
        });
        assert!(has(&b.game.runner.discard, tool));
        assert_eq!(b.game.runner.tags, u16::from(tags));
        assert_eq!(b.game.runner.hand.len(), if tags { 6 } else { 4 });
    }
}

#[test]
fn news_cycle_forfeits_only_the_other_agenda_and_repeats_hyperloop_income() {
    ruling!([341], "24/7 News Cycle repeats Hyperloop’s credits");
    let mut b = board(Corp);
    let main = scored(&mut b, Corp, "hyperloop_extension");
    let other = scored(&mut b, Corp, "hostile_takeover");
    let operation = play(&mut b, "24_7_news_cycle");
    resolve(&mut b, |b, a| {
        card(b, a, other).or_else(|| card(b, a, main))
    });
    assert_eq!(
        b.game.corp.credits,
        33 - piece(&b, operation).id.card().cost.unwrap()
    );
    assert_eq!(ids(&b.game.corp.scored), [main]);
}

#[test]
fn placing_advancement_with_seamless_does_not_pay_oaktown_income() {
    ruling!(
        [509],
        "Seamless adds two counters to Oaktown without advance income"
    );
    let mut b = board(Corp);
    let uid = install(&mut b, "oaktown_renovation", "new");
    b.game.serial += 1;
    let operation = play(&mut b, "seamless_launch");
    resolve(&mut b, |b, offers| card(b, offers, uid));
    assert_eq!(piece(&b, uid).advancement, 2);
    assert_eq!(
        b.game.corp.credits,
        30 - piece(&b, operation).id.card().cost.unwrap()
    );
}

#[test]
fn active_prevention_can_preempt_the_cleaners_damage_bonus() {
    ruling!(
        [1130],
        "Preventing all meat damage on the Runner turn preempts The Cleaners"
    );
    for side in [Runner, Corp] {
        let mut b = board(side);
        scored(&mut b, Corp, "the_cleaners");
        let shelter = install(&mut b, "crash_space", "");
        grip(&mut b, 5);
        let source = hand(&mut b, "scorched_earth");
        b.game.damage_from(source, 3, DamageType::Meat).unwrap();
        settle(&mut b);
        resolve(&mut b, |b, a| {
            b.game
                .actions()
                .iter()
                .position(|a| *a == Action::Prevent(3))
                .or_else(|| card(b, a, shelter))
        });
        assert!(has(&b.game.runner.discard, shelter));
        assert_eq!(b.game.runner.hand.len(), if side == Runner { 5 } else { 4 });
    }
}

#[test]
fn flare_receives_the_cleaners_bonus_but_cannot_be_prevented() {
    ruling!(
        [1130],
        "The Cleaners increases Flare to three unpreventable meat damage"
    );
    let mut b = board(Runner);
    scored(&mut b, Corp, "the_cleaners");
    let shelter = install(&mut b, "crash_space", "");
    live(&mut b, "flare", "rd");
    grip(&mut b, 4);
    act(&mut b, Runner);
    b.run("rd");
    resolve(&mut b, |_, a| a.iter().position(|r| r["answer"] == true));
    assert!(installed(&b, shelter));
    assert_eq!(b.game.runner.hand.len(), 1);
}

#[test]
fn napd_contract_remains_private_until_payment_from_rd() {
    ruling!([1259], "An unpaid NAPD Contract stays private in R&D");
    let mut b = board(Runner);
    let agenda = top(&mut b, "napd_contract");
    for pay in [false, true] {
        b.run("rd");
        let mut seen = false;
        resolve(&mut b, |b, offers| {
            for event in &b.game.activity().events {
                if let crate::Occurrence::Accessed { card, public, .. } = &event.fact {
                    assert_eq!(card.uid, agenda);
                    assert!(!public);
                    seen = true;
                }
            }
            offers
                .iter()
                .position(|a| a["access"] == if pay { "steal" } else { "leave" })
        });
        assert!(seen);
        if !pay {
            assert!(has(&b.game.corp.deck, agenda));
        }
    }
    assert_eq!(b.game.runner.credits, 26);
    assert!(has(&b.game.runner.scored, agenda));
}

#[test]
fn forfeiting_mandatory_upgrades_changes_future_clicks_only() {
    ruling!(
        [1387],
        "Forfeiting Mandatory Upgrades leaves this turn’s allotted clicks intact"
    );
    let mut b = table();
    let uid = scored(&mut b, Corp, "mandatory_upgrades");
    roots::start(&mut b);
    assert_eq!(b.game.corp.clicks, 4);
    b.game.forfeit(uid).unwrap();
    assert_eq!(b.game.corp.clicks, 4);
    assert_eq!(b.game.corp_clicks(), 3);
}
