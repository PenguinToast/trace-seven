//! Try the alternatives the frozen TypeScript lines didn't take. Keep the
//! independent material, cost and parent checks in isolated::check as well.
use super::{Action, ManualMatch, Side, Value, check, digest, reload, settle};
use std::{collections::BTreeMap, io::Write, time::Instant};
use trace7_live::manual::{Frame, TriggerPlan, WindowPolicy};

enum Input {
    Single(usize),
    Picks(Vec<usize>),
    Order(Vec<usize>),
}

fn permutations(
    items: &[usize],
    len: usize,
    path: &mut Vec<usize>,
    visit: &mut impl FnMut(&[usize]),
) {
    if path.len() == len {
        visit(path);
        return;
    }
    for &item in items {
        if !path.contains(&item) {
            path.push(item);
            permutations(items, len, path, visit);
            path.pop();
        }
    }
}

fn terms(game: &ManualMatch) -> Vec<Vec<u8>> {
    let g = game.trusted_game();
    game.menu(g.side)
        .iter()
        .map(|a| {
            let mut bytes = vec![];
            game.write_offer(a, &mut bytes);
            bytes
        })
        .collect()
}

fn position(game: &ManualMatch) -> Vec<u8> {
    let mut bytes = vec![];
    game.write_position(&mut bytes);
    bytes
}

fn copy(action: &Action) -> u32 {
    let Action::Select(uid) = action else {
        unreachable!()
    };
    *uid
}

fn menu(game: &ManualMatch, keys: &[Vec<u8>], limit: usize) -> Vec<Input> {
    let g = game.trusted_game();
    let offered = game.menu(g.side);
    let mut singles: Vec<_> = (0..offered.len()).collect();
    singles.sort_by_key(|&i| &keys[i]);
    // Sample large menus in semantic order. Always retain both ends (e.g. bids).
    let sample = limit.min(singles.len());
    let mut out: Vec<_> = (0..sample)
        .map(|n| Input::Single(singles[n * (singles.len() - 1) / (sample - 1).max(1)]))
        .collect();
    if let Some(n) = g.picks_remaining() {
        singles.retain(|&i| matches!(offered[i], Action::Select(_)));
        if singles.len() <= 4 {
            for count in 1..=n.min(singles.len()) {
                permutations(&singles, count, &mut vec![], &mut |p| {
                    // A partial batch commits to stopping. That answer can
                    // become legal only after the first mandatory pick.
                    let mut staged = g.clone();
                    let (prefix, commit) = if count == n {
                        (&p[..count - 1], offered[p[count - 1]].clone())
                    } else {
                        (p, Action::Answer(false))
                    };
                    for &i in prefix {
                        if !staged.actions().contains(&offered[i]) {
                            return;
                        }
                        staged.selected.push(copy(&offered[i]));
                    }
                    if staged.actions().contains(&commit) {
                        out.push(Input::Picks(p.to_vec()));
                    }
                });
            }
        }
    } else {
        singles.retain(|&i| g.ordered_source(&offered[i]).is_some());
        if singles.len() > 4 {
            return out;
        }
        for count in 2..=singles.len() {
            permutations(&singles, count, &mut vec![], &mut |p| {
                let actions: Vec<_> = p.iter().map(|&i| offered[i].clone()).collect();
                if game
                    .check_order(g.side, &actions, TriggerPlan::Order)
                    .is_ok()
                {
                    out.push(Input::Order(p.to_vec()));
                }
            });
        }
    }
    out
}

/// Journal event IDs and frame numbering legitimately differ. The actual
/// decision, material, run progress and both seat views must agree.
fn same_decision(a: &ManualMatch, b: &ManualMatch, path: &str) {
    let left = a.trusted_game();
    let right = b.trusted_game();
    assert_eq!(left.side, right.side, "{path} acting seat");
    assert_eq!(left.phase, right.phase, "{path} phase");
    assert_eq!(left.winner, right.winner, "{path} winner");
    assert_eq!(left.reason, right.reason, "{path} ending");
    let progress = |m: &ManualMatch| {
        m.trusted_game()
            .run
            .as_ref()
            .map(|r| (r.phase, r.ice, r.bypassed, r.passed))
    };
    assert_eq!(progress(a), progress(b), "{path} run");
    assert!(terms(a) == terms(b), "{path} offer terms");
    for seat in [Side::Corp, Side::Runner] {
        assert_eq!(a.menu(seat), b.menu(seat), "{path} {seat:?} menu");
        let board = |m: &ManualMatch| {
            let mut view = trace7_live::manual::board(m, seat);
            // Cascades are the journal of completed subroutines. The run
            // itself, including individual rows, must still match.
            view.as_object_mut().unwrap().remove("cascades");
            view
        };
        assert!(board(a) == board(b), "{path} {seat:?} board");
    }
}

#[derive(Default, Debug)]
struct Counts {
    roots: usize,
    actions: usize,
    replies: usize,
    picks: usize,
    orders: usize,
    declines: usize,
    endings: usize,
    funding: usize,
    stale: usize,
}

impl Counts {
    fn add(&mut self, other: &Self) {
        self.roots += other.roots;
        self.actions += other.actions;
        self.replies += other.replies;
        self.picks += other.picks;
        self.orders += other.orders;
        self.declines += other.declines;
        self.endings += other.endings;
        self.funding += other.funding;
        self.stale += other.stale;
    }
}

struct Walk<'a> {
    seed: &'a str,
    key: &'a str,
    smart: bool,
    wide: bool,
    lethal_hit: bool,
    stats: &'a mut Counts,
}

impl Walk<'_> {
    fn branch(&mut self, game: &ManualMatch, parent: Option<&Frame>, path: &str, depth: u32) {
        let g = game.trusted_game();
        let seat = g.side;
        let offered = game.menu(seat);
        let mut scope = vec![];
        game.write_decision(&mut scope);
        let path = format!("{path}/{seat:?}.{}@{}", g.phase_name(), digest(&scope));
        let (cold, frame) = reload(game, self.seed, self.key, depth, parent);
        let keys = terms(game);
        assert!(keys == terms(&cold), "{path} offers changed after reopen");
        let mut reopened = vec![];
        cold.write_decision(&mut reopened);
        assert!(scope == reopened, "{path} scope changed after reopen");
        assert!(
            game.menu(seat.other()).is_empty() && cold.menu(seat.other()).is_empty(),
            "{path} wrong seat"
        );
        if g.is_finished() {
            assert!(
                g.reason.is_some() && offered.is_empty(),
                "{path} invalid ending"
            );
            self.stats.endings += 1;
            return;
        }
        assert!(!offered.is_empty(), "{path} no way forward");
        if depth == if self.wide { 3 } else { 2 } {
            return;
        }
        if g.funding.is_some() {
            self.stats.funding += 1;
        }
        let rev = game.revision();
        let mut stale = cold.clone();
        let before = position(&stale);
        assert_eq!(
            stale.apply(seat, rev.wrapping_sub(1), 0),
            Err("Invalid or stale input"),
            "{path}"
        );
        assert!(
            position(&stale) == before && stale.revision() == rev && stale.menu(seat) == offered,
            "{path} stale action changed the game"
        );
        self.stats.stale += 1;
        // Only the checked-in synthetic fixtures reach this test. Keep
        // action terms on failure paths, never dump full boards or frames.
        let describe = |i: usize| format!("{:?}@{}", offered[i], digest(&keys[i]));
        let group = |p: &[usize]| p.iter().map(|&i| describe(i)).collect::<Vec<_>>().join(",");
        for input in menu(game, &keys, if self.wide { 24 } else { 6 }) {
            if depth == 0 {
                self.stats.actions += 1;
            } else {
                self.stats.replies += 1;
            }
            let mark = match &input {
                Input::Single(i) => {
                    if matches!(game.menu(seat)[*i], Action::Answer(false)) {
                        self.stats.declines += 1;
                    }
                    describe(*i)
                }
                Input::Picks(p) => {
                    self.stats.picks += 1;
                    format!("picks[{}]", group(p))
                }
                Input::Order(order) => {
                    self.stats.orders += 1;
                    format!("order[{}]", group(order))
                }
            };
            let path = format!("{path}:{mark}");
            let play = |mut next: ManualMatch, record: bool| {
                if record {
                    next.begin_revision(depth + 1);
                }
                let result = match &input {
                    Input::Single(i) => next.apply(seat, rev, *i),
                    Input::Picks(p) => {
                        next.apply_picks(seat, rev, p.iter().map(|&i| copy(&offered[i])).collect())
                    }
                    Input::Order(p) => {
                        let actions: Vec<_> = p.iter().map(|&i| offered[i].clone()).collect();
                        next.apply_order(seat, rev, &actions, TriggerPlan::Order)
                    }
                };
                result.unwrap_or_else(|e| panic!("offered choice rejected at {path}: {e}"));
                if self.lethal_hit && depth == 0 {
                    // Biometric Spoofing can absorb both core damage. The
                    // empty grip makes declining immediately lethal.
                    let Input::Single(i) = input else {
                        panic!("unexpected group {path}")
                    };
                    let Action::Answer(prevent) = offered[i] else {
                        panic!("expected prevention {path}")
                    };
                    let end = next.trusted_game();
                    assert_eq!(end.is_finished(), !prevent, "{path}");
                    assert_eq!(end.winner, (!prevent).then_some(Side::Corp), "{path}");
                    assert_eq!(
                        end.reason.as_deref(),
                        (!prevent).then_some("flatline"),
                        "{path}"
                    );
                }
                if self.smart && !next.trusted_game().is_finished() {
                    settle(&mut next);
                }
                assert!(next.revision() > rev, "{path} did not advance");
                next
            };
            let hot = play(game.clone(), true);
            let resumed = play(cold.clone(), true);
            // Activity is transient, so the restored root is the same
            // position without the previous command's journal.
            let simulated = play(cold.clone(), false);
            assert!(simulated.trusted_game().activity().events.is_empty());
            same_decision(&hot, &simulated, &format!("{path} without recording"));
            assert!(
                hot.trusted_game().activity() == resumed.trusted_game().activity(),
                "{path} receipts changed after reopening"
            );
            assert!(
                position(&hot) == position(&resumed),
                "{path} changed after reopening"
            );
            if let Input::Picks(indices) = &input {
                // Use the current ordinary menu for each physical card.
                // A shorter submission also commits to the legal stop.
                let mut ordinary = cold.clone();
                let stop = indices.len() < g.picks_remaining().unwrap();
                for (n, action) in indices
                    .iter()
                    .map(|&i| offered[i].clone())
                    .chain(stop.then_some(Action::Answer(false)))
                    .enumerate()
                {
                    // Smart can finish a mandatory order (e.g. CBI Raid)
                    // with the last remaining copy after the previous click.
                    if self.smart && n > 0 && !stop && n + 1 == indices.len() {
                        let mut staged = g.clone();
                        staged
                            .selected
                            .extend(indices[..n].iter().map(|&i| copy(&offered[i])));
                        if staged.actions() == [action.clone()]
                            && ordinary.trusted_game().selected != staged.selected
                        {
                            break;
                        }
                    }
                    let i = ordinary
                        .menu(seat)
                        .iter()
                        .position(|a| a == &action)
                        .unwrap_or_else(|| panic!("{path} missing ordinary pick {action:?}"));
                    ordinary.apply(seat, ordinary.revision(), i).unwrap();
                }
                if self.smart && !ordinary.trusted_game().is_finished() {
                    settle(&mut ordinary);
                }
                same_decision(&simulated, &ordinary, &format!("{path} individual picks"));
            }
            self.branch(&hot, Some(&frame), &path, depth + 1);
        }
    }
}

fn exercise(wide: bool) {
    let start = Instant::now();
    let mut totals = BTreeMap::<_, Counts>::new();
    // Stable fixture IDs, never menu offsets. Each record retains its own
    // seed, card pool, ordered registrations and independent outcome oracle.
    for (family, data, ids) in [
        (
            "rez",
            include_str!("rez-payments.json"),
            &[450, 452, 454, 621, 1410][..],
        ),
        (
            "funding",
            include_str!("funding.json"),
            &[60, 151, 202, 225, 1745],
        ),
        ("picks", include_str!("plays.json"), &[59, 127, 153]),
        ("order", include_str!("early-windows.json"), &[138]),
        ("order", include_str!("responses.json"), &[189]),
        ("picks", include_str!("responses.json"), &[1248]),
        ("prevention", include_str!("responses.json"), &[1153]),
        (
            "interruption",
            include_str!("later-interruptions.json"),
            &[314, 1135],
        ),
        ("nested", include_str!("nested.json"), &[354, 430, 684]),
        ("destination", include_str!("run-questions.json"), &[180]),
        ("movement", include_str!("later-commitments.json"), &[300]),
        (
            "encounter",
            include_str!("stops.json"),
            &[670, 671, 694, 1013],
        ),
        ("exposure", include_str!("triggered.json"), &[896, 1002]),
    ] {
        let records: Vec<Value> = serde_json::from_str(data).unwrap();
        for id in ids {
            let record = records
                .iter()
                .find(|r| r["index"] == *id)
                .expect("missing branch fixture");
            let mut entered = false;
            check(record, |game, seed, key| {
                entered = true;
                for smart in [false, true] {
                    let mut game = game.clone();
                    game.set_window_policy(WindowPolicy {
                        manual: [!smart; 2],
                        start_smart: Some([smart; 2]),
                        encounter_smart: Some([smart; 2]),
                        review_programs: false,
                        always_review_programs: false,
                    });
                    game.set_smart(smart, [smart; 2]);
                    let path = format!(
                        "{family}/{key} {} seed={seed:?} smart={smart}",
                        record["owner"]
                    );
                    let stats = totals.entry(family).or_default();
                    stats.roots += 1;
                    Walk {
                        seed,
                        key,
                        smart,
                        wide,
                        lethal_hit: *id == 1153,
                        stats,
                    }
                    .branch(&game, None, &path, 0);
                }
            });
            assert!(entered, "fixture {id} bypassed the branch check");
        }
    }
    // Cargo captures println! from passing tests. Write the aggregate
    // coverage directly so the release job also gets it under --quiet.
    let mut log = std::io::stderr().lock();
    let mut all = Counts::default();
    for (family, c) in &totals {
        all.add(c);
        writeln!(log, "recovery {family} {c:?}").unwrap();
    }
    writeln!(log, "recovery total {all:?} elapsed={:?}", start.elapsed()).unwrap();
    for (family, c) in &totals {
        assert!(c.actions >= c.roots && c.replies > 0, "{family}");
    }
    assert!(
        totals["order"].orders > 0 && totals["picks"].picks > 0 && totals["funding"].funding > 0
    );
    assert!(totals["prevention"].endings >= 2 && all.declines > 0);
}

#[test]
fn offered_choices_survive_reopen_and_reply() {
    exercise(false);
}

#[test]
#[ignore = "wider three-decision search for offline investigation"]
fn extended_decision_search() {
    exercise(true);
}
