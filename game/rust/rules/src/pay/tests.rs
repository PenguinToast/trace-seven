use super::*;
mod contests;
mod priority;
mod recovery;
mod reserves;
mod tolls;
use crate::{
    Event,
    Side::Corp,
    run, runner,
    test_support::{install as put, restore, table},
    view,
};

#[test]
fn a_deposit_uses_only_the_click_receipt_of_its_own_activation() {
    let mut g = table();
    let uid = put(&mut g, "kati_jones");
    g.begin_recording();
    g.apply(Action::Ability { uid, index: 0 }).unwrap();
    let entries = &g.activity().events;
    let spent = entries
        .iter()
        .find(|e| {
            matches!(
                e.fact,
                crate::Occurrence::Clicks {
                    amount: -1,
                    spent: true,
                    ..
                }
            )
        })
        .unwrap();
    let deposit = entries.iter().find(|e| matches!(e.fact, crate::Occurrence::Counter { card, kind: crate::CounterKind::Credits, delta: 3, .. } if card.uid == uid)).unwrap();
    assert!(deposit.initializes_balance_on(spent));
    assert!(!deposit.initializes_balance_on(deposit));
}

fn hand_card(g: &mut Game, index: usize, id: crate::PrintId) -> crate::Source {
    g.runner.hand[index].id = id;
    (&g.runner.hand[index]).into()
}

fn payments(g: &Game) -> Vec<(&crate::JournalEntry, crate::Transaction)> {
    g.activity()
        .events
        .iter()
        .filter_map(|entry| match entry.fact {
            crate::Occurrence::Credits(t) if t.is_payment() => Some((entry, t)),
            _ => None,
        })
        .collect()
}

fn loaded(g: &mut Game, card: &str, n: i16) -> Uid {
    let uid = put(g, card);
    g.piece_mut(uid).unwrap().credits = n;
    uid
}

#[test]
fn a_run_initiator_and_central_credits_offer_a_choice_with_recurring_suggested() {
    let mut g = table();
    let source = loaded(&mut g, "debbie_downtown_moreira", 3);
    let recurring = loaded(&mut g, "cezve", 2);
    let breaker = put(&mut g, "carmen");
    g.runner.credits = 0;
    g.apply(Action::Run("hq".into())).unwrap();
    g.run.as_mut().unwrap().source = Some(source);
    let cost = Purpose::Ability(breaker);
    let sources = accounts(&g, cost).collect::<Vec<_>>();
    assert_eq!(
        sources.iter().map(|a| a.source).collect::<Vec<_>>(),
        [Source::Card(source), Source::Card(recurring)]
    );
    assert_eq!(suggest(&g, cost, &sources, &[], 2), (vec![0, 2], true));
    ability_balance(&mut g, breaker, 2).unwrap();
    assert!(g.funding.is_some());
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.piece(source).unwrap().credits, 3);
    assert_eq!(g.piece(recurring).unwrap().credits, 0);
}

/// Stop on the real prompt, save, and switch timing before accepting the
/// recommendation. A change of policy cannot rewrite the signed decision.
fn compare_payment(mut manual: Game, action: Action, expected: &[i16]) -> Game {
    let seat = manual.side as usize;
    let mut smart = restore(&manual);
    manual.manual_windows[seat] = true;
    manual.manual_funding[seat] = true;
    smart.manual_windows[seat] = false;
    smart.manual_funding[seat] = false;
    assert_eq!(smart.actions(), manual.actions());
    smart.begin_recording();
    manual.begin_recording();
    smart.apply(action.clone()).unwrap();
    manual.apply(action).unwrap();
    let mut journal = manual.activity().clone();
    let menu = manual.actions();
    let quoted = manual.funding.as_ref().unwrap();
    assert_eq!(quoted.suggested(&manual), expected);
    let mut resumed = restore(&manual);
    resumed.manual_windows[seat] = false;
    resumed.manual_funding[seat] = false;
    assert_eq!(resumed.actions(), menu);
    let pending = resumed.funding.as_ref().unwrap();
    assert_eq!(pending.cost, quoted.cost);
    assert_eq!(pending.sources, quoted.sources);
    assert_eq!(pending.suggested(&resumed), expected);
    resumed.begin_recording();
    resumed.apply(Action::Funding(expected[0])).unwrap();
    assert!(resumed.funding.is_none() && smart.funding.is_none());
    let tail = resumed.activity();
    journal.events.extend_from_slice(&tail.events);
    journal.clicks.extend_from_slice(&tail.clicks);
    journal.modifiers.extend_from_slice(&tail.modifiers);
    assert_eq!(smart.activity(), &journal);
    assert_eq!(smart.actions(), resumed.actions());
    for side in [Corp, Runner] {
        let a = smart.player(side);
        let b = resumed.player(side);
        assert_eq!((a.credits, a.clicks), (b.credits, b.clicks));
    }
    resumed
}

#[test]
fn an_incoming_spend_reward_keeps_the_same_split_choices_on_every_pool() {
    for pool in [1, 4, 7, 8, crate::CURRENT_CARD_POOL] {
        for stored in [1, 3] {
            let mut g = table();
            g.pool_version = pool;
            g.runner.credits = 6;
            let uid = loaded(&mut g, "paladin_poemu", stored);
            g.runner.hand[0].id = crate::id("the_twinning").unwrap();
            let install = Action::Install {
                uid: g.runner.hand[0].uid,
                server: None,
                cost: 3,
            };
            g.apply(install).unwrap();
            let mut g = restore(&g);
            let pending = g.funding.as_ref().unwrap();
            assert_eq!(pending.suggested(&g), [stored, 3 - stored]);
            assert!(g.actions().contains(&Action::Funding(stored)));
            g.apply(Action::Funding(0)).unwrap();
            assert_eq!(g.runner.credits, 3);
            assert_eq!(g.piece(uid).unwrap().credits, stored);
            assert!(g.rig.iter().any(|p| p.id.name() == "the_twinning"));
        }
    }
}

#[test]
fn suggested_runner_event_and_corp_advancement_pay_the_same_after_a_timing_change() {
    let mut g = table();
    g.runner.credits = 4;
    let bank = loaded(&mut g, "mystic_maemi", 2);
    let uid = g.runner.hand[0].uid;
    let played = crate::Source::from(&g.runner.hand[0]);
    let payer = crate::Source::from(g.piece(bank).unwrap());
    let result = compare_payment(g, Action::Play { uid, cost: 5 }, &[2, 3]);
    let entries = payments(&result);
    assert_eq!(entries.len(), 2);
    for (entry, t) in &entries {
        assert_eq!(t.purpose, Some(PaymentReason::Play(played)));
        assert_eq!(entry.origin.cause, crate::Cause::Play(played));
        assert_eq!(entry.origin, entries[0].0.origin);
        assert_eq!(entry.parent, entries[0].0.parent);
    }
    assert_eq!(
        entries[0].1.pool,
        crate::Pool::Hosted {
            card: payer,
            remaining: 0
        }
    );
    assert_eq!(entries[1].1.pool, crate::Pool::Credits);
    assert_eq!(result.piece(bank).unwrap().credits, 0);
    assert_eq!(result.runner.credits, 10);

    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    let bank = loaded(&mut g, "simone_diego", 2);
    let ice = put(&mut g, "pharos");
    let result = compare_payment(g, Action::Advance(ice), &[1, 0]);
    assert_eq!(result.piece(bank).unwrap().credits, 1);
    assert_eq!(result.piece(ice).unwrap().advancement, 1);
}

#[test]
fn advancing_with_identity_credits_links_the_placement_to_the_actual_account() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 0;
    g.corp.identity.id = crate::id("weyland_consortium_because_we_built_it").unwrap();
    g.corp.identity.credits = 1;
    let identity = crate::Source::from(&g.corp.identity);
    let ice = put(&mut g, "pharos");
    let target = crate::Source::from(g.piece(ice).unwrap());
    g.begin_recording();
    g.apply(Action::Advance(ice)).unwrap();
    let debits = payments(&g);
    assert_eq!(debits.len(), 1);
    let (debit, t) = debits[0];
    assert_eq!(
        t.pool,
        crate::Pool::Hosted {
            card: identity,
            remaining: 0
        }
    );
    assert_eq!(t.purpose, Some(PaymentReason::Advance(target)));
    assert_eq!(g.corp.identity.credits, 0);
    assert!(
        g.activity()
            .events
            .iter()
            .any(|e| e.parent == Some(debit.id)
                && matches!(e.fact, crate::Occurrence::Counter {
            kind:crate::CounterKind::Advancement, card, delta:1, ..
        } if card==target))
    );
}

#[test]
fn install_only_credits_leave_the_discount_for_rez_in_both_modes() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 5;
    put(&mut g, "palisade");
    let team = loaded(&mut g, "dedicated_technician_team", 2);
    let ice = crate::id("palisade").unwrap();
    g.corp.hand[0].id = ice;
    let uid = g.corp.hand[0].uid;
    g.install_and_rez(uid, "hq".into(), 1, 2).unwrap();
    let mut smart = restore(&g);
    smart.manual_windows[Corp as usize] = false;
    g.manual_funding[Corp as usize] = true;
    smart.apply(Action::Answer(false)).unwrap();
    g.apply(Action::Answer(false)).unwrap();
    let mut g = restore(&g);
    let pick = Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(0));
    assert_eq!(g.actions().first(), Some(&pick));
    g.apply(pick).unwrap();
    let mut g = restore(&g);
    g.manual_windows[Corp as usize] = false;
    g.manual_funding[Corp as usize] = false;
    assert_eq!(g.funding.as_ref().unwrap().suggested(&g), [1, 0]);
    let mut repriced = g.clone();
    repriced.funding.as_mut().unwrap().cost = 2;
    assert_eq!(validate_commitment(&repriced), Err(INVALID));
    assert_eq!(repriced.apply(Action::Funding(2)), Err(INVALID));
    assert_eq!(repriced.piece(team).unwrap().credits, 2);
    assert_eq!(repriced.corp.credits, 5);
    assert!(repriced.corp.hand.iter().any(|p| p.uid == uid));
    g.apply(Action::Funding(1)).unwrap();
    for result in [&g, &smart] {
        assert!(result.piece(uid).unwrap().rezzed);
        assert_eq!(result.piece(team).unwrap().credits, 1);
        assert_eq!(result.corp.credits, 5 - (ice.card().cost.unwrap() - 2));
    }
    assert_eq!(g.actions(), smart.actions());
}

#[test]
fn run_only_and_unrestricted_event_credits_can_fund_the_same_run() {
    let mut g = table();
    g.runner.credits = 0;
    let terminal = loaded(&mut g, "public_terminal", 1);
    let other = loaded(&mut g, "mystic_maemi", 1);
    let run = crate::id("jailbreak").unwrap();
    assert_eq!(event(&g, crate::id("sure_gamble").unwrap()), 1);
    assert_eq!(event(&g, run), 2);
    g.begin_recording();
    let card = hand_card(&mut g, 0, run);
    super::play(&mut g, card, 2).unwrap();
    assert_eq!(g.piece(terminal).unwrap().credits, 0);
    assert_eq!(g.piece(other).unwrap().credits, 0);

    // Even if the terminal refills immediately, both card debits and the
    // refill must survive independently of the net balance change.
    runner::start(&mut g).unwrap();
    let counters = g
        .activity()
        .events
        .iter()
        .filter_map(|e| match &e.fact {
            crate::Occurrence::Counter {
                card,
                kind: crate::CounterKind::Credits,
                delta,
                remaining,
                ..
            } => Some((card.uid, *delta, *remaining)),
            crate::Occurrence::Credits(crate::Transaction {
                pool: crate::Pool::Hosted { card, remaining },
                delta,
                ..
            }) => Some((card.uid, *delta, *remaining)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(counters.contains(&(other, -1, 0)));
    let terminal_changes = counters
        .into_iter()
        .filter(|c| c.0 == terminal)
        .collect::<Vec<_>>();
    assert_eq!(terminal_changes, [(terminal, -1, 0), (terminal, 1, 1)]);
}

#[test]
fn nested_hq_access_quotes_and_debits_the_suspended_attack_across_restore() {
    for overclock in [false, true] {
        let mut g = table();
        put(&mut g, "kitsune");
        let asset = &mut g.corp.hand[0];
        asset.id = crate::id("pad_campaign").unwrap();
        let uid = asset.uid;
        g.runner.credits = i16::from(overclock);
        g.bad_pub = if overclock { 2 } else { 5 };
        g.manual_funding = [false; 2];
        let event = g.runner.hand[0].uid;
        let mut expected = vec![(Source::Run, i16::from(g.bad_pub))];
        if overclock {
            g.runner.hand[0].id = crate::id("overclock").unwrap();
            g.apply(Action::Play {
                uid: event,
                cost: 1,
            })
            .unwrap();
            g.apply(Action::Runner(runner::Choice::Run("hq".into())))
                .unwrap();
            expected.push((Source::Card(event), 5));
        } else {
            g.apply(Action::Run("hq".into())).unwrap();
        }
        for _ in 0..12 {
            if g.actions().contains(&Action::Select(uid)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        g.apply(Action::Select(uid)).unwrap();
        let mut g = restore(&g);
        let access = g.run.as_ref().unwrap();
        assert!(access.is_interruption());
        assert_eq!(access.breach.access, Some(uid));
        assert_eq!(access.credits, 0);
        assert_eq!(
            accounts(&g, Purpose::Trash)
                .map(|a| (a.source, a.total))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(access.displayed().displayed_credits(&g), trash(&g));
        let action = Action::Encounter(run::Choice::Trash(4));
        let mut blocked = g.clone();
        blocked.active_run_mut().unwrap().run_effects_mut().no_spend = true;
        assert_eq!(trash(&blocked), 0);
        assert!(!blocked.actions().contains(&action));
        g.apply(action).unwrap();
        let g = restore(&g);
        assert!(g.corp.discard.iter().any(|p| p.uid == uid));
        let run = g.active_run().unwrap();
        assert_eq!(run.phase, run::Window::Movement);
        assert_eq!(run.credits, if overclock { 0 } else { 1 });
        if overclock {
            assert_eq!(g.piece(event).unwrap().credits, 3);
        }
        assert_eq!(g.runner.credits, 0);
    }
}

#[test]
fn run_event_and_publicity_remain_distinct_through_a_saved_payment() {
    use crate::Occurrence;
    let mut g = table();
    g.bad_pub = 2;
    let card = &mut g.runner.hand[0];
    card.id = crate::id("overclock").unwrap();
    let event = card.uid;
    g.begin_recording();
    g.apply(Action::Play {
        uid: event,
        cost: 1,
    })
    .unwrap();
    assert_eq!(g.piece(event).unwrap().credits, 0);
    g.begin_recording();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    let journal = &g.activity().events;
    let start = journal
        .iter()
        .find(|e| matches!(e.fact, Occurrence::RunStarted { .. }))
        .unwrap();
    assert!(
        journal
            .iter()
            .any(|e| matches!(e.fact, Occurrence::Counter {
        card, kind:crate::CounterKind::Credits, delta:5,remaining:5, ..
    } if card.uid==event)
                && e.initializes_balance_on(start))
    );
    let sources = accounts(&g, Purpose::Ordinary)
        .map(|a| (a.source, a.total))
        .collect::<Vec<_>>();
    assert_eq!(
        sources,
        [
            (Source::Run, 2),
            (Source::Card(event), 5),
            (Source::Pool, 11)
        ]
    );
    let mut g = restore(&g);
    let source = crate::Source::from(g.piece(event).unwrap());
    // Moving an expiring balance behind an installed bank or the pool
    // changes the authorized split even when all four amounts still fit.
    let mut quoted = g.clone();
    quoted.side = Runner;
    quoted.manual_funding[Runner as usize] = true;
    loaded(&mut quoted, "ghost_runner", 3);
    mandatory(&mut quoted, 4).unwrap();
    let quoted = restore(&quoted);
    assert_eq!(quoted.funding.as_ref().unwrap().sources.len(), 4);
    for i in 0..3 {
        let mut invalid = quoted.clone();
        invalid.funding.as_mut().unwrap().sources.swap(i, i + 1);
        assert!(validate_commitment(&invalid).is_err());
        assert!(resume(&mut invalid, 1, None).is_err());
        assert_eq!(invalid.run.as_ref().unwrap().credits, 2);
        assert_eq!(invalid.piece(event).unwrap().credits, 5);
        assert_eq!(invalid.runner.credits, 11);
    }
    g.begin_recording();
    debit(&mut g, 4).unwrap();
    let spent = payments(&g);
    assert_eq!(spent.len(), 2);
    assert_eq!(spent[0].1.pool, crate::Pool::Run);
    assert_eq!(spent[0].1.purpose, Some(PaymentReason::Cost));
    assert_eq!(
        spent[1].1.pool,
        crate::Pool::Hosted {
            card: source,
            remaining: 3
        }
    );
    assert_eq!(
        spent[1].1.purpose,
        Some(PaymentReason::FundingShare(spent[0].0.id))
    );
    assert_eq!(g.runner.credits, 11);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    assert_eq!(g.piece(event).unwrap().credits, 3);
    let board = view::view(&g, Corp, &g.actions());
    assert_eq!(board["run"]["credits"], 3);
    assert_eq!(board["runner"]["other"][0]["counters"]["credit"], 3);
    g.begin_recording();
    run::finish(&mut g).unwrap();
    g.settle().unwrap();
    assert_eq!(g.runner.discard[0].credits, 0);
    assert_eq!(ordinary(&g), 11);
    let journal = &g.activity().events;
    let end = journal
        .iter()
        .find(|e| matches!(e.fact, Occurrence::RunEnded { .. }))
        .unwrap();
    let resolution = journal
        .iter()
        .find(|e| {
            matches!(e.fact,Occurrence::Resolved{card,by:Some(id),..}
        if card.uid==event&&id==end.id)
        })
        .unwrap();
    assert!(journal.iter().any(|e| e.parent == Some(resolution.id)
        && matches!(e.fact,Occurrence::Counter{
        card,kind:crate::CounterKind::Credits,delta:-3,remaining:0,..
    } if card.uid==event)));
}

#[test]
fn a_revealed_price_loads_once_before_the_run_and_funds_access_after_restore() {
    let mut g = table();
    let event = g.runner.hand[0].uid;
    g.runner.hand[0].id = crate::id("concerto").unwrap();
    let top = crate::id("cleaver").unwrap();
    g.runner.deck[0].id = top;
    let asset = put(&mut g, "regolith_mining_license");
    g.runner.credits = 0;
    g.begin_recording();
    g.apply(Action::Play {
        uid: event,
        cost: 0,
    })
    .unwrap();
    assert!(g.runner.hand.iter().any(|p| p.id == top));
    assert_eq!(g.piece(event).unwrap().credits, top.card().cost.unwrap());
    // The actual pending instruction declares the account, but it cannot
    // pay a run cost until that run starts.
    assert!(CreditSource::declared(&g, g.piece(event).unwrap()).is_some());
    assert_eq!(trash(&g), 0);
    let journal = &g.activity().events;
    let reveal = journal
        .iter()
        .find(|e| matches!(&e.fact, crate::Occurrence::Reveal { ids, .. } if ids == &[top]))
        .unwrap();
    assert!(journal.iter().any(|e| e.parent == Some(reveal.id) && matches!(
        e.fact,
        crate::Occurrence::ToHand {card, from: crate::Location::Deck, public: true, revealed: true}
        if card.print == top
    )));
    let play = journal
        .iter()
        .find(|e| matches!(e.fact,crate::Occurrence::Played{card,..} if card.uid==event))
        .unwrap();
    assert_eq!(
        journal
            .iter()
            .filter(|e| e.initializes_balance_on(play))
            .count(),
        1
    );
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Runner(runner::Choice::Run("hq".into())))
        .unwrap();
    assert!(!g.activity().events.iter().any(|e| matches!(e.fact,
        crate::Occurrence::Counter{kind:crate::CounterKind::Credits,card,..} if card.uid==event)));
    assert_eq!(trash(&g), top.card().cost.unwrap());
    let root = Action::Encounter(Choice::Root(asset));
    for _ in 0..32 {
        if g.actions().contains(&root) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(root).unwrap();
    let trash = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Trash(_))))
        .unwrap();
    g.apply(trash).unwrap();
    assert!(g.corp.discard.iter().any(|p| p.uid == asset));
    assert_eq!(g.runner.credits, 0);
}

#[test]
fn trash_retires_only_the_departing_copys_unspent_balance() {
    let mut g = table();
    let departing = loaded(&mut g, "ngo_front", 5);
    let retained = loaded(&mut g, "ngo_front", 4);
    g.begin_recording();
    g.trash_installed(Some(Corp), departing).unwrap();
    let entries = &g.activity().events;
    let movement = entries
        .iter()
        .find(|e| matches!(e.fact,crate::Occurrence::Trash{card,..} if card.uid==departing))
        .unwrap();
    assert!(entries.iter().any(|e|e.parent==Some(movement.id)&&matches!(e.fact,
        crate::Occurrence::Counter{card,kind:crate::CounterKind::Credits,delta:-5,remaining:0,..} if card.uid==departing)));
    assert_eq!(g.piece(retained).unwrap().credits, 4);
}

#[test]
fn stealth_and_trash_costs_keep_their_restrictions() {
    let mut g = table();
    g.runner.credits = 1;
    let program = put(&mut g, "cleaver");
    let hardware = put(&mut g, "endurance");
    let taka = loaded(&mut g, "trickster_taka", 3);
    let mantle = loaded(&mut g, "mantle", 1);
    let toolkit = loaded(&mut g, "penumbral_toolkit", 2);
    let azimat = loaded(&mut g, "azimat", 2);
    assert_eq!(stealth(&g, program), 1);
    assert_eq!(trash(&g), 3);
    g.bad_pub = 1;
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(stealth(&g, program), 6);
    assert_eq!(stealth(&g, hardware), 3);
    assert_eq!(ability(&g, program), 8);
    assert_eq!(trash(&g), 6);
    assert_eq!(ordinary(&g), 4);
    assert!(stealth_pay(&mut g, hardware, 4).is_err());
    assert_eq!(g.piece(mantle).unwrap().credits, 1);
    trash_pay(&mut g, 3).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 0);
    stealth_pay(&mut g, hardware, 3).unwrap();
    // Debiting the last hosted credit queues the printed empty reaction.
    g.settle().unwrap();
    assert_eq!(g.piece(taka).unwrap().credits, 3);
    assert_eq!(g.piece(mantle).unwrap().credits, 0);
    assert!(g.runner.discard.iter().any(|p| p.uid == toolkit));
    assert_eq!(g.runner.credits, 1);
}

#[test]
fn only_the_resolving_run_event_can_supply_a_trash_budget() {
    let mut g = table();
    g.runner.credits = 0;
    let azimat = loaded(&mut g, "azimat", 2);
    let mut event = g.runner.deck.pop().unwrap();
    let uid = event.uid;
    event.id = crate::id("bahia_bands").unwrap();
    event.credits = 4;
    event.faceup = true;
    g.runner.resolving.push(event);
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(trash(&g), 2);
    g.run.as_mut().unwrap().source = Some(uid);
    assert_eq!(trash(&g), 6);
    assert_eq!(ordinary(&g), 0);
    assert_eq!(ability(&g, azimat), 0);
    trash_pay(&mut g, 4).unwrap();
    assert_eq!(g.piece(azimat).unwrap().credits, 2);
    assert_eq!(g.runner.resolving[0].credits, 0);
}

#[test]
fn assigned_zero_survives_restore_and_cannot_be_replaced_by_later_split() {
    let mut g = table();
    let azimat = loaded(&mut g, "azimat", 2);
    let mantle = loaded(&mut g, "mantle", 1);
    let toolkit = loaded(&mut g, "penumbral_toolkit", 4);
    let uid = put(&mut g, "cleaver");
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    g.apply(pump).unwrap();
    let v = view::view(&g, Runner, &g.actions());
    let accounts = v["funding"]["sources"].as_array().unwrap();
    assert_eq!(accounts.len(), 4);
    assert_eq!(v["focus"]["uid"], g.uid(uid));
    assert_eq!(v["funding"]["reasonMessage"]["args"]["0"], "Cleaver");
    assert_eq!(accounts[1]["uid"], g.uid(mantle));
    assert_eq!(accounts[2]["uid"], g.uid(toolkit));
    assert_eq!(accounts[2]["trashOnEmpty"], true);
    let price = g.funding.as_ref().unwrap().cost;
    let parts = [
        ("pool".to_owned(), price),
        (g.uid(toolkit), 0),
        ("run".into(), 0),
        (g.uid(mantle), 0),
    ];
    let choices = g.funding.as_ref().unwrap().plan(&g, 0, &parts).unwrap();
    assert_eq!(choices.questions, 3);
    assert_eq!(
        choices.contributions,
        [
            (Source::Run, 0),
            (Source::Card(mantle), 0),
            (Source::Card(toolkit), 0),
            (Source::Pool, price)
        ]
    );
    g.apply(Action::Funding(0)).unwrap();
    let mut g = restore(&g);
    let funding = g.funding.as_ref().unwrap();
    assert!(funding.plan(&g, 0, &parts).is_err());
    assert_eq!(funding.assigned, [0]);
    let resumed = view::view(&g, Runner, &g.actions());
    assert_eq!(resumed["funding"]["sources"][0]["assigned"], 0);
    assert_eq!(resumed["focus"]["uid"], g.uid(mantle));
    assert_eq!(
        resumed["funding"]["reasonMessage"],
        v["funding"]["reasonMessage"]
    );
    assert!(view::view(&g, Corp, &[])["funding"].is_null());
    g.apply(Action::Funding(0)).unwrap();
    g.apply(Action::Funding(0)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.runner.credits, 12 - price);
    assert_eq!(g.run.as_ref().unwrap().credits, 1);
    assert_eq!(g.piece(mantle).unwrap().credits, 1);
    assert_eq!(g.piece(azimat).unwrap().credits, 2);
    assert_eq!(ability(&g, uid), 12 - price + 6);
}

#[test]
fn a_split_after_a_zero_uses_the_original_banks_and_the_forced_suffix() {
    let mut g = table();
    let first = loaded(&mut g, "mantle", 1);
    let second = loaded(&mut g, "mantle", 1);
    put(&mut g, "cleaver");
    g.runner.credits = 1;
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { cost: 2, .. })))
        .unwrap();
    g.apply(pump).unwrap();
    let parts = vec![("pool".into(), 1), (g.uid(second), 1), (g.uid(first), 0)];
    let mut whole = parts.clone();
    whole.push(("run".into(), 0));
    let mut complete = g.clone();
    complete.apply_funding(Action::Funding(0), whole).unwrap();

    g.apply(Action::Funding(0)).unwrap();
    let mut ordinary = restore(&g);
    ordinary.apply(Action::Funding(0)).unwrap();
    // No third question: both remaining credits are now required.
    assert!(ordinary.funding.is_none());
    assert_eq!(ordinary.generation, g.generation + 1);
    assert_eq!(complete.generation, ordinary.generation);

    g.rig.swap(0, 1);
    let mut reopened = restore(&g);
    assert_eq!(reopened.funding.as_ref().unwrap().assigned, [0]);
    let mut bad = parts.clone();
    bad[1].1 = 0;
    assert!(reopened.apply_funding(Action::Funding(0), bad).is_err());
    assert_eq!(reopened.generation, g.generation);
    assert_eq!(reopened.funding.as_ref().unwrap().assigned, [0]);
    reopened.begin_recording();
    reopened.apply_funding(Action::Funding(0), parts).unwrap();
    for paid in [&ordinary, &complete, &reopened] {
        assert!(paid.funding.is_none());
        assert_eq!(paid.generation, ordinary.generation);
        assert_eq!(paid.runner.credits, 0);
        assert_eq!(paid.run.as_ref().unwrap().credits, 1);
        assert_eq!(paid.piece(first).unwrap().credits, 1);
        assert_eq!(paid.piece(second).unwrap().credits, 0);
    }
    let debits = payments(&reopened);
    assert_eq!(debits.len(), 2);
    assert!(matches!(debits[0].1.pool, crate::Pool::Hosted { card, .. } if card.uid == second));
    assert_eq!(debits[1].1.pool, crate::Pool::Credits);
    assert_eq!([debits[0].1.delta, debits[1].1.delta], [-1, -1]);
}

#[test]
fn a_complete_split_stops_at_the_next_identically_priced_pump() {
    let mut g = table();
    put(&mut g, "pharos");
    let breaker = put(&mut g, "cleaver");
    let bank = loaded(&mut g, "mantle", 1);
    g.bad_pub = 2;
    g.runner.credits = 6;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.window() == Some("encounter-ice") {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    let full = g
        .actions()
        .into_iter()
        .find(|a| {
            matches!(a,
        Action::Encounter(Choice::FullBreak { uid, cost: 6, .. }) if *uid == breaker)
        })
        .unwrap();
    g.apply(full).unwrap();
    let mut ordinary = restore(&g);
    ordinary.apply(Action::Funding(1)).unwrap();
    ordinary.apply(Action::Funding(0)).unwrap();
    let parts = vec![(g.uid(bank), 0), ("pool".into(), 1), ("run".into(), 1)];
    let mut planned = restore(&g);
    planned.apply_funding(Action::Funding(1), parts).unwrap();
    assert_eq!(planned.generation, g.generation + 2);
    assert_eq!(
        serde_json::to_vec(&planned).unwrap(),
        serde_json::to_vec(&ordinary).unwrap()
    );
    let mut next = restore(&planned);
    let bill = next.funding.as_ref().unwrap();
    assert_eq!(bill.cost, 2);
    assert!(bill.assigned.is_empty());
    assert_eq!(bill.sources[0].source, Source::Run);
    assert_eq!(next.runner.credits, 5);
    assert_eq!(next.run.as_ref().unwrap().credits, 1);
    assert_eq!(next.piece(bank).unwrap().credits, 1);
    assert!(next.run.as_ref().unwrap().subs.iter().all(|s| !s.broken));
    next.apply(Action::Funding(0)).unwrap();
    assert_eq!(next.funding.as_ref().unwrap().assigned, [0]);
    assert_eq!(next.runner.credits, 5);
}

#[test]
fn interrupted_payment_keeps_debits_on_the_original_copies_after_a_rig_reorder() {
    let mut g = table();
    let taka = loaded(&mut g, "trickster_taka", 3);
    let mantle = loaded(&mut g, "mantle", 1);
    put(&mut g, "cleaver");
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    g.apply(pump).unwrap();
    g.apply(Action::Funding(1)).unwrap();
    g.rig.swap(0, 1);
    let mut resumed = restore(&g);
    let mut stale = resumed.clone();
    stale.piece_mut(mantle).unwrap().credits = 2;
    assert!(stale.apply(Action::Funding(0)).is_err());
    assert_eq!(stale.piece(taka).unwrap().credits, 3);
    assert_eq!(stale.runner.credits, g.runner.credits);

    // The saved first credit was Taka's, despite Mantle moving first.
    resumed.apply(Action::Funding(0)).unwrap();
    assert!(resumed.funding.is_none());
    assert_eq!(resumed.piece(taka).unwrap().credits, 2);
    assert_eq!(resumed.piece(mantle).unwrap().credits, 1);
    assert_eq!(resumed.runner.credits, g.runner.credits - 1);
}

#[test]
fn a_rez_cannot_use_a_global_bank_to_pay_for_ice_that_left_play() {
    let mut start = table();
    start.side = Corp;
    start.active = Corp;
    start.corp.credits = 3;
    start.manual_funding[Corp as usize] = true;
    let bank = loaded(&mut start, "the_root", 3);
    let ice = put(&mut start, "wall_of_static");
    start.piece_mut(ice).unwrap().rezzed = false;
    let remove = |g: &mut Game| {
        let card = g.take(ice).unwrap();
        g.corp.discard.push(card);
    };

    let mut split = start.clone();
    split.rez(ice, 3).unwrap();
    let mut valid = restore(&split);
    valid.apply(Action::Funding(2)).unwrap();
    assert!(valid.piece(ice).unwrap().rezzed);
    assert_eq!(valid.piece(bank).unwrap().credits, 1);
    assert_eq!(valid.corp.credits, 2);

    remove(&mut split);
    assert_eq!(validate_commitment(&split), Err(INVALID));
    assert_eq!(split.apply(Action::Funding(2)), Err(INVALID));
    assert!(!split.piece(ice).unwrap().rezzed);
    assert_eq!(split.piece(bank).unwrap().credits, 3);
    assert_eq!(split.corp.credits, 3);

    // An earlier cost may have caused the move before funding began.
    // Finish the interrupted instruction without opening a new bill.
    start.queue.push(crate::effects::Task::CompleteRez {
        source: ice,
        cost: 2,
        quote: Box::default(),
    });
    remove(&mut start);
    start.settle().unwrap();
    assert!(start.funding.is_none());
    assert!(!start.piece(ice).unwrap().rezzed);
    assert_eq!(start.piece(bank).unwrap().credits, 3);
    assert_eq!(start.corp.credits, 3);
}

#[test]
fn corp_advancement_debits_the_quoted_upgrade_after_a_root_reorder() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.manual_funding[Corp as usize] = true;
    let simone = loaded(&mut g, "simone_diego", 2);
    let root = loaded(&mut g, "the_root", 3);
    let ice = put(&mut g, "pharos");
    g.apply(Action::Advance(ice)).unwrap();
    g.server_mut("hq").unwrap().root.swap(0, 1);
    let mut resumed = restore(&g);
    resumed.apply(Action::Funding(1)).unwrap();
    assert_eq!(resumed.piece(simone).unwrap().credits, 1);
    assert_eq!(resumed.piece(root).unwrap().credits, 3);
    assert_eq!(resumed.piece(ice).unwrap().advancement, 1);
    assert_eq!(resumed.corp.clicks, 2);
}

#[test]
fn companion_excess_still_prompts_and_explicit_splits_override_the_recommendation() {
    let mut g = table();
    let taka = loaded(&mut g, "trickster_taka", 4);
    let mantle = loaded(&mut g, "mantle", 1);
    put(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    for (credits, from_card) in [(4, 2), (3, 1), (2, 2)] {
        let mut game = g.clone();
        game.piece_mut(taka).unwrap().credits = credits;
        game.apply(pump.clone()).unwrap();
        if credits >= 3 {
            game = restore(&game);
            let view = view::view(&game, Runner, &game.actions());
            let sources = &view["funding"]["sources"];
            assert_eq!(sources[0]["suggested"], 2);
            assert_eq!(sources[1]["suggested"], 0);
            game.apply(Action::Funding(from_card)).unwrap();
            if from_card == 1 {
                game.apply(Action::Funding(1)).unwrap();
            }
        }
        assert!(game.funding.is_none());
        assert_eq!(game.piece(taka).unwrap().credits, credits - from_card);
        assert_eq!(game.piece(mantle).unwrap().credits, from_card - 1);
        assert_eq!(game.runner.credits, g.runner.credits);
    }
}

#[test]
fn companion_upkeep_waits_for_runner_turn_end_then_tags_or_trashes() {
    let mut g = table();
    let taka = loaded(&mut g, "trickster_taka", 1);
    runner::notify(&mut g, Event::TurnStarted).unwrap();
    g.settle().unwrap();
    let mut below = g.clone();
    runner::turn_end(&mut below).unwrap();
    below.settle().unwrap();
    assert!(below.prompt.is_none());
    runner::notify(&mut g, Event::Stolen).unwrap();
    g.settle().unwrap();
    assert_eq!(g.piece(taka).unwrap().credits, 3);
    g.active = Corp;
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(g.prompt.is_none());
    g.active = Runner;
    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    assert!(
        view::view(&g, Runner, &g.actions())["promptMessage"]["key"]
            .as_str()
            .unwrap()
            .contains("tag")
    );
    let mut decline = restore(&g);
    g.apply(Action::Answer(true)).unwrap();
    decline.apply(Action::Answer(false)).unwrap();
    assert_eq!(g.runner.tags, 1);
    assert!(g.rig.iter().any(|p| p.uid == taka));
    assert_eq!(decline.runner.tags, 0);
    assert!(decline.runner.discard.iter().any(|p| p.uid == taka));
}

fn toll(pool: i16, manual: bool) -> Game {
    let mut g = table();
    run::configure(&mut g, [false; 2]);
    g.manual_funding[Runner as usize] = manual;
    g.runner.credits = pool;
    g.bad_pub = 3;
    put(&mut g, "manegarm_skunkworks");
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if run::early(&g).is_some() {
            g.apply(Action::Encounter(Choice::Pay(5))).unwrap();
            // The Corp gets its response before any payment or split.
            assert_eq!(g.side, Corp);
            assert!(g.funding.is_none());
            assert_eq!(g.runner.credits, pool);
            g.apply(Action::Continue).unwrap();
            return g;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("Missing approach");
}

#[test]
fn saved_split_is_private_and_preserves_the_offered_cost_and_sources() {
    let mut g = restore(&toll(4, true));
    assert_eq!(
        g.actions(),
        [Action::Funding(3), Action::Funding(2), Action::Funding(1)]
    );
    assert_eq!(g.runner.credits, 4);
    assert_eq!(g.run.as_ref().unwrap().credits, 3);
    let pending = g.funding.as_ref().unwrap();
    let split = |run, pool| [("pool".to_string(), pool), ("run".to_string(), run)];
    assert!(pending.plan(&g, 1, &split(1, 4)).is_ok());
    assert!(pending.plan(&g, 1, &split(2, 3)).is_err());
    assert!(pending.plan(&g, 1, &split(1, 3)).is_err());
    assert!(pending.plan(&g, 0, &split(0, 5)).is_err());
    assert!(
        pending
            .plan(&g, 1, &[("hidden".into(), 1), ("pool".into(), 4)])
            .is_err()
    );
    let v = view::view(&g, Runner, &g.actions());
    assert_eq!(v["funding"]["sources"][0]["suggested"], 3);
    assert_eq!(v["funding"]["sources"][1]["suggested"], 2);
    assert_eq!(v["actions"][2]["mode"], 1);
    assert!(view::view(&g, Corp, &[])["funding"].is_null());
    assert!(g.apply(Action::Funding(0)).is_err());
    let mut stale = g.clone();
    stale.runner.credits += 1;
    assert!(stale.apply(Action::Funding(1)).is_err());
    assert_eq!(stale.runner.credits, 5);
    assert_eq!(stale.run.unwrap().credits, 3);
    g.apply(Action::Funding(1)).unwrap();
    assert!(g.funding.is_none());
    assert_eq!(g.runner.credits, 0);
    assert_eq!(g.run.as_ref().unwrap().credits, 2);
    assert!(g.apply(Action::Funding(1)).is_err());
}

#[test]
fn access_payment_waits_to_spend_the_click_until_the_split_is_confirmed() {
    let mut g = table();
    g.corp.identity.id = crate::id("thule_subsea_safety_below").unwrap();
    g.corp.deck[0].id = crate::id("ontological_dependence").unwrap();
    g.runner.credits = 3;
    g.bad_pub = 1;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("rd".into())).unwrap();
    let steal = Action::Encounter(Choice::Steal);
    for _ in 0..32 {
        if g.actions().contains(&steal) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(steal).unwrap();
    let clicks = g.runner.clicks;
    g.apply(Action::Answer(true)).unwrap();
    assert_eq!(g.runner.clicks, clicks);
    assert_eq!(g.runner.credits, 3);
    let mut g = restore(&g);
    let action = g.funding.as_ref().unwrap().committed_action().unwrap();
    assert_eq!(g.answer_branch(action).unwrap().price.clicks, 1);
    for seat in [Corp, Runner] {
        let board = crate::visibility::Board { g: &g, seat };
        assert_eq!(board.clicks(Runner), clicks - 1);
        assert_eq!(board.clicks(Corp), g.corp.clicks);
    }
    assert_eq!(g.runner.clicks, clicks);
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(
        crate::visibility::Board {
            g: &g,
            seat: Runner
        }
        .clicks(Runner),
        clicks - 1
    );
    assert_eq!(
        (g.runner.clicks, g.runner.credits, g.runner.core),
        (clicks - 1, 1, 0)
    );
}

#[test]
fn trash_as_cost_is_reserved_until_the_selected_credits_are_paid() {
    let mut g = table();
    let ice = put(&mut g, "tithe");
    let crew = put(&mut g, "arruaceiras_crew");
    g.bad_pub = 2;
    g.manual_funding[Runner as usize] = true;
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..32 {
        if g.run.as_ref().unwrap().phase == run::Window::EncounterIce {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.apply(Action::Ability {
        uid: crew,
        index: 0,
    })
    .unwrap();
    let activated = crate::Source::from(g.piece(crew).unwrap());
    g.begin_recording();
    g.apply(Action::Ability {
        uid: crew,
        index: 1,
    })
    .unwrap();
    assert!(g.rig.iter().any(|p| p.uid == crew));
    assert_eq!(g.runner.credits, 12);
    assert!(payments(&g).is_empty());
    let mut g = restore(&g);
    g.begin_recording();
    g.apply(Action::Funding(1)).unwrap();
    let spent = payments(&g);
    assert_eq!(spent.len(), 2);
    assert_eq!(
        spent[0].1.purpose,
        Some(PaymentReason::Ability {
            source: crew,
            stealth: false
        })
    );
    assert_eq!(spent[0].1.pool, crate::Pool::Run);
    assert_eq!(spent[1].1.pool, crate::Pool::Credits);
    assert_eq!(
        spent[1].1.purpose,
        Some(PaymentReason::FundingShare(spent[0].0.id))
    );
    assert_eq!(spent[0].0.origin.cause, crate::Cause::Card(activated));
    assert!(spent[0].0.origin.public_slot);
    assert_eq!(spent[0].0.origin, spent[1].0.origin);
    assert!(g.activity().events.iter().any(|e| e.id > spent[1].0.id
        && matches!(e.fact,crate::Occurrence::Trash {card,..} if card==activated)));
    assert!(g.runner.discard.iter().any(|p| p.uid == crew));
    assert!(g.corp.discard.iter().any(|p| p.uid == ice));
    assert_eq!(g.runner.credits, 11);
}

#[test]
fn automatic_and_forced_splits_spend_expiring_money_first() {
    let automatic = toll(4, false);
    let forced = toll(2, true);
    let mut confirmed = restore(&toll(4, true));
    confirmed
        .apply_funding(
            Action::Funding(3),
            vec![("pool".into(), 2), ("run".into(), 3)],
        )
        .unwrap();
    for (game, left) in [(&automatic, 2), (&forced, 0), (&confirmed, 2)] {
        assert!(game.funding.is_none());
        assert_eq!(game.runner.credits, left);
        assert_eq!(game.run.as_ref().unwrap().credits, 0);
    }
    assert_eq!(confirmed.side, automatic.side);
    assert_eq!(confirmed.actions(), automatic.actions());
}

#[test]
fn only_a_public_avoidable_reaction_interrupts_the_suggested_run_payment() {
    let mut g = table();
    let grid = put(&mut g, "shackleton_grid");
    put(&mut g, "cleaver");
    g.bad_pub = 2;
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    for (rezzed, used, pool) in [(false, false, 2), (true, true, 2), (true, false, 1)] {
        let mut game = g.clone();
        let serial = game.serial;
        let card = game.piece_mut(grid).unwrap();
        card.rezzed = rezzed;
        card.used = used.then_some(serial);
        game.runner.credits = pool;
        game.apply(pump.clone()).unwrap();
        assert!(game.funding.is_none());
        assert_eq!(game.run.as_ref().unwrap().credits, 0);
    }
    g.apply(pump).unwrap();
    let mut g = restore(&g);
    let menu = g.actions();
    let own = view::view(&g, Runner, &menu);
    assert_eq!(own["funding"]["warning"], "shackleton_grid");
    assert_eq!(own["funding"]["sources"][1]["suggested"], 2);
    assert!(view::view(&g, Corp, &menu)["funding"].is_null());
    g.apply(Action::Funding(0)).unwrap();
    assert_eq!(g.runner.credits, 10);
    assert_eq!(g.run.as_ref().unwrap().credits, 2);
    assert!(g.prompt.is_none());
}

#[test]
fn standalone_access_and_run_end_keep_payment_effects_but_skip_run_only_reactions() {
    for access in [true, false] {
        let mut g = table();
        let grid = put(&mut g, "shackleton_grid");
        let back = put(&mut g, "the_back");
        let hardware = loaded(&mut g, "cybsoft_macrodrive", 1);
        let market = loaded(&mut g, "open_market", 1);
        if access {
            run::access_root(&mut g, grid).unwrap();
            assert!(g.run.as_ref().unwrap().is_interruption());
        } else {
            g.apply(Action::Run("hq".into())).unwrap();
            g.run.as_mut().unwrap().phase = run::Window::RunEnd;
        }
        let program = crate::id("cleaver").unwrap();
        let purpose = Purpose::Install(program);
        let quote = Pending {
            resume: Resume::Debit,
            purpose,
            cost: 1,
            sources: accounts(&g, purpose).collect(),
            assigned: Vec::new(),
            paid_corp_bid: None,
            batch: None,
        };
        assert_eq!(quote.sources.len(), 2);
        assert_eq!(quote.advice(&g).warning, None);
        g.runner.credits = 0;
        let before = g.queue.len();
        let program = hand_card(&mut g, 0, program);
        install_pay(&mut g, program, 1).unwrap();
        assert_eq!(g.piece(hardware).unwrap().credits, 0);
        assert_eq!(g.queue.len(), before);
        assert_ne!(g.runner_state.this_turn.hardware_during_run, Some(g.serial));
        assert_eq!(g.piece(back).unwrap().power, 0);
        let contact = hand_card(&mut g, 1, crate::id("decoy").unwrap());
        install_pay(&mut g, contact, 1).unwrap();
        g.settle().unwrap();
        assert!(g.runner.discard.iter().any(|p| p.uid == market));
        assert_ne!(g.piece(grid).unwrap().used, Some(g.serial));
    }
}

#[test]
fn missed_companion_reward_is_private_and_consumed_once_per_payment_or_install() {
    let mut g = table();
    let console = put(&mut g, "keiko");
    let companion = loaded(&mut g, "trickster_taka", 2);
    loaded(&mut g, "mantle", 2);
    put(&mut g, "cleaver");
    g.apply(Action::Run("hq".into())).unwrap();
    let pump = g
        .actions()
        .into_iter()
        .find(|a| matches!(a, Action::Encounter(Choice::Pump { .. })))
        .unwrap();
    let initial = g.runner.credits;
    g.apply(pump).unwrap();
    let mut g = restore(&g);
    let view = view::view(&g, Runner, &g.actions());
    assert_eq!(view["funding"]["sources"][0]["rewards"][0], "keiko");
    assert!(view::view(&g, Corp, &g.actions())["funding"].is_null());
    g.apply(Action::Funding(2)).unwrap();
    assert_eq!(g.runner.credits, initial + 1);
    assert_eq!(g.piece(companion).unwrap().credits, 0);
    assert_eq!(g.piece(console).unwrap().used, Some(g.serial));
}

#[test]
fn a_success_only_companion_cannot_use_its_own_credits_for_upkeep() {
    let mut g = table();
    let uid = loaded(&mut g, "fencer_fueno", 3);
    g.runner.credits = 0;
    let mut end = g.clone();
    g.apply(Action::Run("hq".into())).unwrap();
    assert_eq!(ordinary(&g), 0);
    g.run.as_mut().unwrap().successful = true;
    let mut g = restore(&g);
    debit(&mut g, 2).unwrap();
    assert_eq!(g.piece(uid).unwrap().credits, 1);

    runner::turn_end(&mut end).unwrap();
    end.settle().unwrap();
    assert!(end.runner.discard.iter().any(|p| p.uid == uid));
    assert!(end.prompt.is_none());
}

#[test]
fn companion_accounts_observe_the_payment_purpose_and_forced_end_of_turn_cost() {
    let mut g = table();
    let maemi = loaded(&mut g, "mystic_maemi", 2);
    let poemu = loaded(&mut g, "paladin_poemu", 3);
    g.runner.credits = 0;
    assert_eq!(ordinary(&g), 0);
    assert_eq!(install(&g, crate::id("cleaver").unwrap()), 3);
    assert_eq!(install(&g, crate::id("professional_contacts").unwrap()), 0);
    let event_card = crate::id("sure_gamble").unwrap();
    assert_eq!(event(&g, event_card), 2);
    let card = hand_card(&mut g, 0, event_card);
    super::play(&mut g, card, 1).unwrap();
    assert_eq!(g.piece(maemi).unwrap().credits, 1);

    runner::turn_end(&mut g).unwrap();
    g.settle().unwrap();
    let mut g = restore(&g);
    g.apply(Action::Runner(runner::Choice::Pick(maemi)))
        .unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == maemi));
    assert!(g.rig.iter().any(|p| p.uid == poemu));
}

#[test]
fn corp_advancement_can_resume_a_private_split_without_double_charging() {
    let mut g = table();
    g.active = Corp;
    g.side = Corp;
    g.corp.clicks = 3;
    g.corp.credits = 1;
    g.manual_funding[Corp as usize] = true;
    let source = loaded(&mut g, "simone_diego", 2);
    let ice = put(&mut g, "pharos");
    g.apply(Action::Advance(ice)).unwrap();
    assert_eq!(g.piece(ice).unwrap().advancement, 0);
    let menu = g.actions();
    assert_eq!(
        view::view(&g, Corp, &menu)["funding"]["sources"][0]["total"],
        2
    );
    assert!(view::view(&g, Runner, &menu).get("funding").is_none());
    // Both sources still cover the charge, even when the target has
    // lost permission or the one-credit cost has been changed.
    let reject = |mut stale: Game| {
        assert_eq!(validate_commitment(&stale), Err(INVALID));
        assert_eq!(stale.apply(Action::Funding(1)), Err(INVALID));
        assert_eq!(stale.corp.clicks, 2);
        assert_eq!(stale.corp.credits, 1);
        assert_eq!(stale.piece(source).unwrap().credits, 2);
        assert_eq!(stale.piece(ice).unwrap().advancement, 0);
    };
    let mut repriced = g.clone();
    repriced.funding.as_mut().unwrap().cost = 2;
    reject(repriced);
    let mut blocked = g.clone();
    blocked.advancement_blocked = Some(g.serial);
    reject(blocked);
    let mut from_pool = restore(&g);
    from_pool.apply(Action::Funding(0)).unwrap();
    assert_eq!(from_pool.corp.credits, 0);
    assert_eq!(from_pool.piece(source).unwrap().credits, 2);
    g.apply(Action::Funding(1)).unwrap();
    assert_eq!(g.corp.credits, 1);
    assert_eq!(g.piece(source).unwrap().credits, 1);
    for result in [&g, &from_pool] {
        assert_eq!(result.corp.clicks, 2);
        assert_eq!(result.piece(ice).unwrap().advancement, 1);
        assert!(result.funding.is_none());
    }
}

#[test]
fn recurring_corp_credits_check_both_server_and_purpose() {
    let mut g = table();
    g.corp.credits = 0;
    let team = put(&mut g, "dedicated_technician_team");
    let plaza = put(&mut g, "khondi_plaza");
    put(&mut g, "primary_transmission_dish");
    let target = put(&mut g, "pharos");
    let print = g.piece(target).unwrap().id;
    g.servers.push(crate::Server::new("remote1".into()));
    corp::start(&mut g);
    assert_eq!(g.installation_funds(print, "hq"), 2);
    assert_eq!(g.installation_funds(print, "rd"), 0);
    assert_eq!(g.installation_funds(g.piece(team).unwrap().id, "hq"), 0);
    assert_eq!(g.rez_funds(target), 1);
    assert_eq!(g.rez_funds(team), 0);
    assert_eq!(g.advance_funds(target), 0);
    assert_eq!(corp::trace_funds(&g), 3);
    let ice = g.server_mut("hq").unwrap().ice.pop().unwrap();
    g.server_mut("rd").unwrap().ice.push(ice);
    assert_eq!(g.rez_funds(target), 0);
    g.servers.push(crate::Server::new("remote2".into()));
    assert_eq!(g.piece(plaza).unwrap().credits, 1);
    corp::start(&mut g);
    assert_eq!(g.piece(plaza).unwrap().credits, 2);
}

#[test]
fn hosted_accounts_follow_the_install_target_and_the_printed_empty_rule() {
    let mut g = table();
    g.runner.credits = 0;
    let analyzer = loaded(&mut g, "ice_analyzer", 1);
    let market = loaded(&mut g, "open_market", 1);
    let program = crate::id("cleaver").unwrap();
    let contact = crate::id("decoy").unwrap();
    let hardware = crate::id("forger").unwrap();
    assert_eq!(ordinary(&g), 0);
    assert_eq!(install(&g, program), 1);
    assert_eq!(install(&g, contact), 1);
    assert_eq!(install(&g, hardware), 0);
    let program = hand_card(&mut g, 0, program);
    let contact = hand_card(&mut g, 1, contact);
    install_pay(&mut g, program, 1).unwrap();
    assert!(g.rig.iter().any(|p| p.uid == analyzer && p.credits == 0));
    install_pay(&mut g, contact, 1).unwrap();
    g.settle().unwrap();
    assert!(g.runner.discard.iter().any(|p| p.uid == market));
}

#[test]
fn only_positive_demand_in_an_active_run_pays_the_identity_once_per_cost() {
    let mut g = table();
    g.corp.identity.id = crate::id("gamenet_where_dreams_are_real").unwrap();
    let start = g.corp.credits;
    demand(&mut g, 1).unwrap();
    g.apply(Action::Run("hq".into())).unwrap();
    let identity = crate::Source::from(&g.corp.identity);
    g.begin_recording();
    debit(&mut g, 1).unwrap();
    demand(&mut g, 0).unwrap();
    assert_eq!(g.corp.credits, start);
    g.run.as_mut().unwrap().credits = 1;
    demand(&mut g, 2).unwrap();
    let spent = payments(&g);
    assert_eq!(spent.len(), 3);
    assert_eq!(spent[1].1.pool, crate::Pool::Run);
    assert_eq!(
        spent[2].1.purpose,
        Some(PaymentReason::FundingShare(spent[1].0.id))
    );
    let reward = g
        .activity()
        .events
        .iter()
        .find(|e| e.origin.cause == crate::Cause::Card(identity))
        .unwrap();
    assert_eq!(reward.parent, Some(spent[1].0.id));
    assert_eq!(g.corp.credits, start + 1);
    g.lose_to_corp(1);
    assert_eq!(g.corp.credits, start + 2);
    let rewards: Vec<_> = g
        .activity()
        .events
        .iter()
        .filter(|e| e.origin.cause == crate::Cause::Card(identity))
        .map(|e| e.origin.invocation)
        .collect();
    assert_eq!(rewards.len(), 2);
    assert_ne!(rewards[0], rewards[1]);
}

#[test]
fn a_whole_hand_and_each_additional_reveal_pay_only_once_per_turn() {
    let mut g = table();
    g.corp.identity.id = crate::id("hyoubu_institute_absolute_clarity").unwrap();
    let start = g.corp.credits;
    g.reveal_rd(0);
    assert_eq!(g.corp.credits, start);
    g.reveal_hq();
    g.reveal_rd(1);
    assert_eq!(g.corp.credits, start + 1);
    g.serial += 1;
    let mut g = restore(&g);
    g.reveal_rd(2);
    assert_eq!(g.corp.credits, start + 2);
}
