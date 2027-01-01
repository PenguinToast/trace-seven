//! Frozen choices before the first debit. Reconstruct the original activation
//! from the archived command and bind every source to its physical copy.
use super::{Action, Game, ManualMatch, Phase, Side, continuations::physical_copy};
use trace7_live::Checkpoint;
use trace7_rules::{
    Uid,
    pay::Source,
    run::{Choice, Window},
};

pub(super) fn resume(mut g: Game, cp: &Checkpoint<'_>, source: Uid) -> ManualMatch {
    use Side::{Corp, Runner};
    let selection = &cp.runtime.resolution.selection;
    let payment = selection.get("payment").unwrap();
    let target = physical_copy(cp, payment.get("target").unwrap());
    assert_eq!(source, target);
    g.side = match payment.get("side").unwrap().as_str().unwrap() {
        "runner" => Runner,
        "corp" => Corp,
        side => panic!("unknown side {side}"),
    };
    assert!(
        selection
            .get("assigned")
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty()
    );
    let cost: i16 = payment
        .get("amount")
        .unwrap()
        .as_i64()
        .unwrap()
        .try_into()
        .unwrap();
    let progress = &cp.runtime.resolution.active.last().unwrap().progress;
    g.phase = if let Some(r) = &mut g.run {
        if let Some(target) = progress.get("t") {
            assert_eq!(r.phase, Window::Breach);
            r.phase = Window::Access;
            r.breach.index = 1;
            r.breach.total = 1;
            r.breach.access = Some(physical_copy(cp, target));
        }
        Phase::Run
    } else if g.side == Corp {
        // The original frame already spent the install click. Refund it
        // before issuing the command and assert the full board on return.
        g.corp.clicks += 1;
        Phase::Action
    } else {
        Phase::Response
    };
    g.passed = false;
    g.manual_funding = [true; 2];
    let purpose = payment.get("purpose").unwrap().as_str().unwrap();
    let mut offers = g.actions().into_iter().filter(|a| match a {
        Action::Install {
            uid,
            server: Some(site),
            cost: n,
        } => {
            *uid == source
                && *n == cost
                && purpose == "install"
                && progress
                    .get("site")
                    .unwrap()
                    .get("$server")
                    .unwrap()
                    .as_str()
                    == Some(site.as_str())
        }
        Action::Encounter(Choice::TrashWithStealth { uid, cost: n }) => {
            *uid == source && *n == cost && purpose == "stealth"
        }
        Action::Ability { uid, .. } => *uid == source && purpose == "ability",
        Action::Encounter(Choice::Pump { uid, cost: n, .. }) => {
            *uid == source && *n == cost && purpose == "stealth"
        }
        _ => false,
    });
    let offer = offers
        .next()
        .unwrap_or_else(|| panic!("missing payment offer {:?}", g.actions()));
    assert!(offers.next().is_none());
    g.apply(offer).unwrap();
    if purpose == "install" {
        // The Corp declined replacement before choosing its funding sources.
        assert!(g.actions().contains(&Action::Answer(false)));
        g.apply(Action::Answer(false)).unwrap();
    }
    let due = g.funding.as_ref().expect("manual funding");
    assert_eq!(due.cost, cost);
    assert!(due.assigned.is_empty());
    let accounts = selection
        .get("remaining")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|a| match a.as_str() {
            Some("pool") => Source::Pool,
            Some("run") => Source::Run,
            None => Source::Card(physical_copy(cp, a)),
            x => panic!("unknown account {x:?}"),
        })
        .collect::<Vec<_>>();
    assert_eq!(
        due.sources.iter().map(|a| a.source).collect::<Vec<_>>(),
        accounts
    );
    g.generation = 0;
    let mut game = ManualMatch::opened(g);
    game.set_priority([false; 2], false, false);
    game.set_manual_funding([true; 2]);
    game.set_smart(true, [true; 2]);
    game
}

/// The next source may offer exactly the same amounts. Validate both
/// sides of the cursor after reopening, including an explicit skip.
pub(super) fn check_allocation(game: &Game, names: &[String], expected: &super::Value) {
    let pending = game.funding.as_ref().expect("unfinished funding");
    let accounts: Vec<_> = pending
        .sources
        .iter()
        .map(|account| match account.source {
            Source::Pool => "pool",
            Source::Run => "run",
            Source::Card(uid) => &names[uid as usize],
        })
        .collect();
    let (prefix, remaining) = accounts.split_at(pending.assigned.len());
    let assigned: Vec<_> = prefix.iter().zip(&pending.assigned).collect();
    assert_eq!(
        expected,
        &serde_json::json!({"assigned": assigned, "remaining": remaining})
    );
}
