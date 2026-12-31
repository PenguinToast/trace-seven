//! A restored allocation still belongs to the contest that opened it.
//! Restore every suspension and never settle a completed debit again.
use super::*;
use crate::{Occurrence, Pool};

fn at_bid(ice: &str, grid: bool) -> (Game, Uid) {
    let mut g = table();
    g.corp.credits = 8;
    g.runner.credits = 5;
    g.corp.identity.id = crate::id("gamenet_where_dreams_are_real").unwrap();
    g.manual_funding = [true; 2];
    g.bad_pub = 1;
    let source = put(&mut g, ice);
    if grid {
        put(&mut g, "shackleton_grid");
    }
    g.begin_recording();
    g.apply(Action::Run("hq".into())).unwrap();
    for _ in 0..20 {
        if g.actions().contains(&Action::Bid(2)) {
            assert_eq!(g.side, Corp);
            assert_eq!(g.prompt.unwrap().source, source);
            return (g, source);
        }
        assert!(g.actions().contains(&Action::Continue), "{:?}", g.actions());
        g.apply(Action::Continue).unwrap();
    }
    panic!("missing {ice} bid")
}

fn bids(g: &Game) -> Vec<(&'static str, i16, i16)> {
    g.activity()
        .events
        .iter()
        .filter_map(|e| match e.fact {
            Occurrence::Psi(b) => Some(("psi", b.corp.into(), b.runner.into())),
            Occurrence::Trace(b) => Some(("trace", b.corp, b.runner)),
            _ => None,
        })
        .collect()
}

fn rejected(g: &Game, corrupt: impl FnOnce(&mut Game)) {
    let mut bad = g.clone();
    corrupt(&mut bad);
    let prior = serde_json::to_vec(&bad).unwrap();
    bad.bind_recording("production-rules", ["starter"; 2])
        .unwrap();
    assert!(bad.bind("production-rules", ["starter"; 2]).is_err());
    assert_eq!(serde_json::to_vec(&bad).unwrap(), prior);
}

fn balances(g: &Game) -> (i16, i16, i16) {
    (
        g.corp.credits,
        g.runner.credits,
        g.run.as_ref().unwrap().credits,
    )
}

#[test]
fn sealed_bids_only_change_the_commitment_and_reject_malformed_choices() {
    let (start, source) = at_bid("konjin", false);
    let mut before = None;
    for corp in [0, 1] {
        let mut g = restore(&start);
        g.begin_recording();
        g.apply(Action::Bid(corp)).unwrap();
        assert!(bids(&g).is_empty());
        assert_eq!(balances(&g), (8, 5, 1));
        let seat = view::view(&g, Runner, &g.actions());
        assert!(!seat.to_string().contains("corpBid"));
        if let Some(v) = &before {
            assert_eq!(&seat, v);
        }
        before = Some(seat);
        assert_eq!(g.prompt.unwrap().effect, Effect::Psi(Some(corp)));
        rejected(&g, |g| {
            g.prompt.as_mut().unwrap().effect = Effect::Psi(Some(3))
        });
        rejected(&g, |g| {
            g.prompt.as_mut().unwrap().effect = Effect::Psi(None)
        });
        rejected(&g, |g| {
            g.piece_mut(source).unwrap().id = crate::id("palisade").unwrap()
        });
        rejected(&g, |g| g.side = Corp);
        let mut invalid = g.clone();
        invalid.random_index = u64::MAX;
        assert!(
            invalid
                .bind_recording("production-rules", ["starter"; 2])
                .is_err()
        );
        assert!(invalid.bind("production-rules", ["starter"; 2]).is_err());
        let mut g = restore(&g);
        g.apply(Action::Bid(2)).unwrap();
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Funding(0)).unwrap();
        assert_eq!(bids(&g), [("psi", corp, 2)]);
        assert_eq!(balances(&g), (9 - corp, 3, 1));
    }
}

#[test]
fn split_bids_preserve_both_debits_and_wait_for_spend_reactions() {
    use crate::terms::Contest;
    for (ice, kind, contest) in [
        ("konjin", "psi", Contest::Psi),
        ("winchester", "trace", Contest::Trace),
    ] {
        let (mut g, source) = at_bid(ice, false);
        let bid = g.bid(&Action::Bid(2)).unwrap();
        assert_eq!((bid.contest, bid.source, bid.credits), (contest, source, 2));
        g.apply(Action::Bid(2)).unwrap();
        let mut g = restore(&g);
        assert_eq!(g.bid(&Action::Bid(2)), Some(bid));
        g.begin_recording();
        g.apply(Action::Bid(2)).unwrap();
        assert_eq!(g.bid(&Action::Bid(2)), None);
        let menu = g.actions();
        let funding = view::view(&g, Runner, &menu)["funding"].clone();
        assert!(funding.is_object(), "{ice} {menu:?}");
        assert!(view::view(&g, Corp, &menu).get("funding").is_none());
        assert!(bids(&g).is_empty());
        assert_eq!(balances(&g), (6, 5, 1));
        let bill = g.funding.as_ref().unwrap();
        assert_eq!(bill.cost, 2);
        assert_eq!(bill.paid_corp_bid, (kind == "psi").then_some(2));
        rejected(&g, |bad| {
            let replacement = crate::id("palisade").unwrap();
            if let Effect::Trace(bid) = &mut bad.prompt.as_mut().unwrap().effect {
                bid.row = Some(crate::cards::ice::Template::Printed(replacement, 0));
            } else {
                bad.piece_mut(source).unwrap().id = replacement;
            }
        });
        rejected(&g, |g| g.side = Corp);
        rejected(&g, |g| g.funding.as_mut().unwrap().cost = 1);
        rejected(&g, |g| g.funding.as_mut().unwrap().purpose = Purpose::Trash);
        rejected(&g, |g| {
            g.funding.as_mut().unwrap().resume = Resume::Action(Action::Bid(1))
        });
        rejected(&g, |g| g.funding.as_mut().unwrap().paid_corp_bid = Some(1));
        if kind == "psi" {
            rejected(&g, |g| g.funding.as_mut().unwrap().paid_corp_bid = None);
        }
        for used in [0, 1] {
            let mut settled = restore(&g);
            assert_eq!(settled.bid(&Action::Bid(2)), None);
            assert_eq!(
                view::view(&settled, Runner, &settled.actions())["funding"],
                funding
            );
            settled.begin_recording();
            settled.apply(Action::Funding(used)).unwrap();
            assert_eq!(balances(&settled), (7, 3 + used, 1 - used));
            assert_eq!(bids(&settled), [(kind, 2, 2)]);
            assert!(settled.funding.is_none());
        }
        let grid = put(&mut g, "shackleton_grid");
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Funding(1)).unwrap();
        assert_eq!(g.prompt.unwrap().source, grid);
        assert!(bids(&g).is_empty());
        let debit = g
            .activity()
            .events
            .iter()
            .find(|e| matches!(e.fact,Occurrence::Credits(t) if t.pool==Pool::Run && t.delta==-1))
            .unwrap();
        assert_eq!(g.queue.current_parent(), Some(debit.id));
        let spent = payments(&g);
        assert_eq!(spent.len(), 2);
        assert_eq!(spent[0].0.id, debit.id);
        assert_eq!(spent[1].0.origin, debit.origin);
        assert_eq!(spent[1].0.parent, debit.parent);
        let purpose = if kind == "psi" {
            PaymentReason::Psi
        } else {
            PaymentReason::Trace
        };
        assert!(spent.iter().all(|(_, t)| t.purpose == Some(purpose)));
        assert!(g.activity().events.iter().any(|e| e.parent==Some(debit.id)
              && e.origin.cause == crate::Cause::Card((&g.corp.identity).into())
              && matches!(e.fact,Occurrence::Credits(t) if t.delta==1 && t.purpose.is_none())));
        assert_eq!(balances(&g), (7, 4, 0));
        rejected(&g, |g| {
            for task in g.queue.iter_mut() {
                match task {
                    crate::effects::Task::TraceBids { bid, .. } => bid.corp = None,
                    crate::effects::Task::RevealBids { result, .. } => result.corp = 3,
                    _ => {}
                }
            }
        });
        let mut g = restore(&g);
        g.begin_recording();
        g.apply(Action::Answer(false)).unwrap();
        assert_eq!(balances(&g), (7, 4, 0));
        assert_eq!(bids(&g), [(kind, 2, 2)]);
        assert!(g.activity().events.iter().any(|e| match e.fact {
            Occurrence::Trace(t) => t.source.uid == source,
            Occurrence::Psi(t) => t.source.uid == source,
            _ => false,
        }));
    }
}

#[test]
fn inner_zero_bids_finish_before_the_interrupted_contest_after_both_splits() {
    // The TS fixture patches a printed credit permission and a trigger.
    // Use a real two-sided trace split too: a transmission dish legally
    // funds a trace. Queue the inner psi as the spend observer's effect.
    for (ice, kind) in [("konjin", "psi"), ("winchester", "trace")] {
        let (mut g, _) = at_bid(ice, true);
        let bank = (kind == "trace").then(|| loaded(&mut g, "primary_transmission_dish", 1));
        let inner = put(&mut g, "konjin");
        g.apply(Action::Bid(1)).unwrap();
        if bank.is_some() {
            g = restore(&g);
            assert_eq!(g.side, Corp);
            rejected(&g, |bad| bad.side = Runner);
            rejected(&g, |bad| {
                let Resume::Corp(bill, _) = &mut bad.funding.as_mut().unwrap().resume else {
                    panic!("missing Corp bill")
                };
                let corp::Bill::Trace(_, bid) = bill.as_mut() else {
                    panic!("missing trace")
                };
                bid.runner = Some(1);
            });
            g.apply(Action::Funding(1)).unwrap();
        }
        g = restore(&g);
        assert_eq!(g.side, Runner);
        g.apply(Action::Bid(1)).unwrap();
        g = restore(&g);
        rejected(&g, |bad| bad.side = Corp);
        g.begin_recording();
        g.apply(Action::Funding(1)).unwrap();
        assert!(bids(&g).is_empty());
        g.enqueue(Corp, inner, None, &[Effect::Psi(None)]);
        g.apply(Action::Answer(false)).unwrap();
        for side in [Corp, Runner] {
            assert!(bids(&g).is_empty());
            g = restore(&g);
            g.begin_recording();
            assert_eq!(g.side, side);
            assert_eq!(g.prompt.unwrap().source, inner);
            assert_eq!(
                g.prompt.unwrap().effect,
                Effect::Psi((side == Runner).then_some(0))
            );
            assert!(g.queue.iter().any(|task| match task {
                crate::effects::Task::RevealBids { result, .. } =>
                    kind == "psi" && (result.corp, result.runner) == (1, 1),
                crate::effects::Task::TraceBids { bid, .. } =>
                    kind == "trace" && (bid.corp, bid.runner) == (Some(1), Some(1)),
                _ => false,
            }));
            g.apply(Action::Bid(0)).unwrap();
        }
        assert_eq!(bids(&g), [("psi", 0, 0), (kind, 1, 1)]);
        if let Some(uid) = bank {
            assert_eq!(g.piece(uid).unwrap().credits, 0);
        }
        assert_eq!(balances(&g), (8 + i16::from(bank.is_some()), 5, 0));
    }
}
