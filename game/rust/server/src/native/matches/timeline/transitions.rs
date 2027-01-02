//! Exercise siblings the fixture author did not select. Compare the ordinary
//! move on the original parent with the same signed decision on a cold parent.
//! No synthetic action or journal is committed to the running fixture.
use super::{Command, ManualMatch, Match, SIDES, Side, Timing, board};
use crate::native::matches::plan::{self, Request};
use trace7_live::manual::{Action, Activity, Binding, Kind, Occurrence};

/// Check the intermediate state at a paid instruction, independently of
/// how either driver described the charge. A child reaction, funding or
/// an input that *sets* X is a different decision with different balances.
fn check_paid_prompt(parent: &ManualMatch, child: &ManualMatch, action: &Action) {
    use trace7_rules::cards::{
        CorpEffect::{Orders, SelectCards},
        Cost,
        Effect::Corp,
        Orders::*,
        Selection::RevealToProtect,
    };
    let Action::Ability { uid, index } = *action else {
        return;
    };
    let before = parent.trusted_game();
    let after = child.trusted_game();
    let Some(prompt) = after.prompt.as_ref().filter(|p| p.source == uid) else {
        return;
    };
    if !matches!(
        prompt.effect,
        Corp(
            Orders(AdvanceAt(_) | SwapInstalled | BoostWithPower | WithdrawUpTo(_))
                | SelectCards(RevealToProtect)
        )
    ) {
        return;
    }
    let source = before.piece(uid).unwrap();
    let ability = before.printed_ability(source, index).unwrap().ability;
    let price = ability.cost;
    if let Some(n) = price.clicks() {
        assert_eq!(
            before.corp.clicks.checked_sub(n),
            Some(after.corp.clicks),
            "{action:?}"
        );
    }
    if let Some(n) = price.credits().filter(|&n| n > 0) {
        assert_eq!(before.corp.credits - after.corp.credits, n, "{action:?}");
    }
    if price.trashes_self() {
        assert!(
            !after
                .installed()
                .any(|p| p.uid == uid && p.installed == source.installed),
            "{action:?}"
        );
        return;
    }
    let paid = after.piece(uid).unwrap();
    match price {
        Cost::Advancement(n) => assert_eq!(
            source.advancement - paid.advancement,
            i16::from(n),
            "{action:?}"
        ),
        Cost::Power(n) => assert_eq!(source.power - paid.power, i16::from(n), "{action:?}"),
        _ => {}
    }
    if ability.mark_on_activation() {
        assert_eq!(paid.used, Some(before.serial), "{action:?}");
    }
}

pub(in crate::native::matches) fn check(
    table: &Match,
    live: &ManualMatch,
    cold: &ManualMatch,
    at: &Binding<'_>,
) {
    let inventory = live.trusted_game().checked_inventory(live.trusted_game());
    assert_eq!(
        cold.trusted_game().checked_inventory(live.trusted_game()),
        inventory,
        "cold parent"
    );
    let side = live.trusted_game().side;
    let menu = live.menu(side);
    assert_eq!(menu, cold.menu(side));
    assert_eq!(
        menu.is_empty(),
        live.trusted_game().is_finished(),
        "{}: unreachable decision",
        at.seed
    );
    if menu.is_empty() {
        return;
    }
    super::super::puzzles::check_addresses(live, cold);
    check_disclosure(live);
    check_disclosure(cold);
    let signed = board::SignedMenu::new(table, live, side);
    let resolve = plan::alternatives(table, cold, side);
    let switched = switch_policy(cold, at);
    let mut peer = cold.clone();
    let mut funding = cold.trusted_game().manual_funding;
    funding[side.other() as usize] ^= true;
    peer.set_manual_funding(funding);
    // Isolate whose consent changed before testing the combined switch.
    let mut payer = cold.clone();
    let mut own = cold.trusted_game().manual_funding;
    own[side as usize] ^= true;
    payer.set_manual_funding(own);
    let mut review_only = cold.clone();
    if side == Side::Runner {
        let mut policy = cold.trusted_game().window_policy();
        policy.review_programs ^= true;
        review_only.set_window_policy(policy);
    }
    let mut reviews = 0;
    let mut suspended = 0;
    let mut repeats = std::collections::HashSet::new();
    for (i, action) in menu.iter().enumerate() {
        let mut direct = live.clone();
        let mut resumed = cold.clone();
        let input = serde_json::json!({"key":signed.key(i)});
        let choice = resolve(&input)
            .unwrap_or_else(|e| panic!("{}: {action:?} after restore: {e}", at.seed));
        assert_eq!(choice.action(), action);
        // Bind before the switch. Another seat's funding must never
        // withdraw this action. A new price-bearing action, in contrast,
        // cannot inherit the authority to choose different accounts.
        assert_eq!(choice.index(&peer).ok(), Some(i), "{action:?} peer funding");
        let bound = choice.index(&switched).ok();
        if let Action::Install { uid, cost, .. } = action {
            let game = cold.trusted_game();
            let card = game.piece(*uid).unwrap();
            // A waiver can zero the displayed price after selection.
            // An unallocated split commits no funding either.
            let priced = match side {
                Side::Corp => game.install_charge(card, *cost).is_some_and(|fee| fee > 0),
                Side::Runner => *cost > 0,
            };
            // Even a free program with no replaceable siblings consumes
            // the one-shot review request when it enters the rig.
            let program = side == Side::Runner && card.id.card().kind == Kind::Program;
            for (setting, parent, stale) in [
                ("funding", &payer, priced),
                ("program review", &review_only, program),
                (
                    "combined",
                    &switched,
                    priced || program || !switched.menu(side).contains(action),
                ),
            ] {
                let selected = choice.index(parent).ok().map(|j| &parent.menu(side)[j]);
                assert_eq!(
                    selected,
                    (!stale).then_some(action),
                    "{}: {action:?} {} {setting}",
                    at.seed,
                    card.id.name()
                );
            }
        } else if !switched.menu(side).contains(action)
            || matches!(action, Action::Rez { cost, .. } if *cost > 0)
            || side == Side::Runner && cold.trusted_game().program_review(action).is_some()
            || *action == Action::Answer(false)
                && cold.trusted_game().group_break_declines()
                    != switched.trusted_game().group_break_declines()
        {
            assert!(bound.is_none(), "{}: stale {action:?}", at.seed);
        } else if matches!(
            action,
            Action::Keep
                | Action::Mulligan
                | Action::Credit
                | Action::Draw
                | Action::EndTurn
                | Action::Funding(_)
        ) {
            assert_eq!(bound.map(|i| &switched.menu(side)[i]), Some(action));
        }
        direct.begin_recording();
        resumed.begin_recording();
        direct
            .apply(side, direct.revision(), i)
            .unwrap_or_else(|e| panic!("{}: {action:?}: {e}", at.seed));
        choice.apply(&mut resumed, side).unwrap();
        for game in [&direct, &resumed] {
            check_paid_prompt(live, game, action);
            assert_eq!(
                game.trusted_game().checked_inventory(live.trusted_game()),
                inventory,
                "{}: {action:?} changed physical copies",
                at.seed
            );
        }
        compare(&direct, &resumed, action);
        suspended += usize::from(check_suspension(at, &resumed, action));
        // A restored game's activity recorder is transient. Leave it
        // disabled here, exactly as in search. Journal numbers and causes
        // need not be allocated, but the legal outcomes must agree.
        let mut silent = cold.clone();
        silent
            .apply(side, silent.revision(), i)
            .unwrap_or_else(|e| panic!("{}: {action:?} without recording: {e}", at.seed));
        assert!(silent.trusted_game().activity().is_empty());
        check_paid_prompt(live, &silent, action);
        assert_eq!(
            silent.trusted_game().checked_inventory(live.trusted_game()),
            inventory,
            "silent {action:?}"
        );
        compare_silent(&direct, &silent, action);
        let repeat = |game: &ManualMatch| {
            let mut bytes = Vec::new();
            game.write_repeat(action, &mut bytes)?;
            Some(bytes)
        };
        let before = repeat(live);
        assert_eq!(before, repeat(cold), "restored repeat {action:?}");
        if let Some(terms) = before {
            assert!(repeats.insert(terms.clone()), "ambiguous repeat {action:?}");
            assert_eq!(repeat(&peer).as_ref(), Some(&terms), "opponent preference");
            if direct.menu(side).contains(action) {
                let next = repeat(&direct);
                assert_eq!(next, repeat(&resumed), "signed repeat {action:?}");
                assert_eq!(next, repeat(&silent), "silent repeat {action:?}");
                if next.as_ref() == Some(&terms) {
                    let old = live.trusted_game();
                    let new = direct.trusted_game();
                    assert_eq!(old.serial, new.serial);
                    assert_eq!(old.selected_price(action), new.selected_price(action));
                    if let Action::Ability { uid, .. } | Action::Advance(uid) = action {
                        assert_eq!(
                            old.piece(*uid).unwrap().installation_id(),
                            new.piece(*uid).unwrap().installation_id()
                        );
                    }
                }
            }
        }
        if !matches!(action, Action::Funding(_)) {
            reviews += usize::from(compare_review(live, side, i, &direct, at));
        }
    }
    let timed = [false, true].map(|smart| timed_siblings(table, cold, smart));
    let bill = live.trusted_game().funding.is_some();
    if bill {
        split(live, at);
    }
    let groups = picks(table, &signed, live, cold, at);
    if std::env::var_os("TRACE7_TRANSITIONS").is_some() {
        eprintln!(
            "transitions {} {reviews} {} {groups} {suspended} {} {}",
            menu.len(),
            usize::from(bill),
            timed[0],
            timed[1]
        );
    }
}

/// Start with the actual grant for every visible hand slot. Comparing the
/// two clients alone would miss a common mistake in their alias allocator.
fn check_disclosure(game: &ManualMatch) {
    let g = game.trusted_game();
    if g.is_finished() {
        return;
    }
    // The acting observation exists only on the Runner's turn to answer.
    // The same disclosure is still required when the Corp has priority.
    let runner = (g.side == Side::Runner).then(|| game.observation(Side::Runner).unwrap());
    let mut expected = Vec::new();
    trace7_live::manual::view::visit_slots(g, Side::Runner, |handle, zone, face, _| {
        if zone == "hand"
            && let Some(id) = face
            && g.corp.hand.iter().any(|p| p.handle == handle)
        {
            expected.push(id.name());
        }
    });
    expected.sort_unstable();
    if let Some(view) = &runner {
        assert_eq!(view.corp.visible_hand.len(), expected.len());
    }
    let board = board::view(game, Side::Runner);
    let hand = board["corp"]["hand"].as_array().unwrap();
    assert_eq!(hand.len(), g.corp.hand.len());
    for (i, entry) in hand.iter().enumerate() {
        if let Some(&print) = expected.get(i) {
            let alias = format!("seen-{i}");
            if let Some(view) = &runner {
                let card = &view.corp.visible_hand[i];
                assert_eq!(card.uid, alias);
                assert_eq!(card.id.unwrap().name(), print);
            }
            assert_eq!(entry["uid"], alias);
            assert_eq!(entry["id"], print);
        } else {
            assert!(entry.get("id").is_none());
            assert_eq!(entry["uid"], format!("hidden-{i}"));
        }
    }
    if let Some(runner) = runner
        && let Some(active) = g.runner_pile_access()
    {
        let access = runner.accessing.as_ref().expect("unlinked central access");
        let slot = if g.corp.hand.iter().any(|p| g.handle(p) == active) {
            if let Some(origin) = runner.access_origin {
                assert_eq!(origin, trace7_live::manual::observation::AccessOrigin::Hand);
            }
            expected
                .iter()
                .position(|&name| name == access.id.unwrap().name())
        } else {
            if let Some(origin) = runner.access_origin {
                assert_eq!(origin, trace7_live::manual::observation::AccessOrigin::Deck);
            }
            None
        };
        assert_eq!(
            access.uid,
            slot.map_or_else(|| "access".into(), |i| format!("seen-{i}"))
        );
        assert_ne!(access.uid, active);
        if runner.phase == "access" {
            assert_eq!(runner.focus.as_ref().unwrap().uid, access.uid);
            assert_eq!(board["focus"]["uid"], access.uid);
        }
    }
}

// One policy change per position covers every already-bound sibling.
// A shortcut can disappear, but a preference cannot change the ordinary
// rules menu. Reopening must see exactly the same interactive alternatives.
fn switch_policy(parent: &ManualMatch, at: &Binding<'_>) -> ManualMatch {
    let g = parent.trusted_game();
    let mut changed = parent.clone();
    let mut policy = g.window_policy();
    let actor = g.side as usize;
    policy.manual[actor] ^= true;
    policy.start_smart = Some(policy.manual.map(|manual| !manual));
    policy.encounter_smart = policy.start_smart;
    if g.side == Side::Runner {
        policy.review_programs ^= true;
    }
    changed.set_window_policy(policy);
    let mut funding = g.manual_funding;
    funding[actor] ^= true;
    changed.set_manual_funding(funding);
    assert_eq!(changed.revision(), parent.revision());
    assert_eq!(changed.trusted_game().legal_actions(), g.legal_actions());
    let (_, frame) = at.save_step(&changed, &(), None).unwrap();
    let (cold, ()) = at.resume_step(&frame).unwrap();
    for seat in SIDES {
        assert_eq!(changed.menu(seat), cold.menu(seat), "{}: {seat:?}", at.seed);
    }
    cold
}

// The low-level comparison above deliberately stops before priority.
// Now use both complete policies, rebuilding each parent's offered menu.
// Compare a signed, recorded server step with the editor and a separately
// owned simulator branch. The latter has no server timing or command layer.
fn timed_siblings(table: &Match, cold: &ManualMatch, smart: bool) -> usize {
    let policy = if smart {
        Timing::smart()
    } else {
        Timing::manual()
    };
    let mut parent = cold.clone();
    policy.configure(&mut parent);
    let inventory = parent
        .trusted_game()
        .checked_inventory(parent.trusted_game());
    let side = parent.trusted_game().side;
    let menu = parent.menu(side);
    let mut reversed = menu.to_vec();
    reversed.reverse();
    let signed = board::SignedMenu::reordered(table, &parent, side, &reversed);
    let resolve = plan::alternatives(table, &parent, side);
    let simulation = trace7_rules::DecisionPoint::new(parent.trusted_game().clone());
    assert_eq!(simulation.menu(), menu);
    for (i, action) in menu.iter().enumerate() {
        let request = serde_json::json!({"key":signed.key(menu.len() - 1 - i)});
        let answer = resolve(&request).unwrap();
        let Command::Move(recorded) = Command::select(&answer).unwrap() else {
            unreachable!()
        };
        assert_eq!(&recorded.action, action);
        let mut live = parent.clone();
        live.begin_recording();
        answer
            .play_step(&mut live, side, &mut policy.clone())
            .unwrap_or_else(|e| panic!("live {action:?} smart={smart}: {e}"));
        let mut scripted = parent.clone();
        plan::Choice::single(&scripted, side, i)
            .unwrap()
            .apply_scripted(&mut scripted, side, &mut policy.clone())
            .unwrap();
        assert!(scripted.trusted_game().activity().is_empty());
        compare_silent(&live, &scripted, action);

        let branch = simulation.clone().play(i).unwrap();
        let branch = if smart {
            branch.settle_smart().unwrap().0
        } else {
            branch
        };
        let expected = branch.game();
        let actual = scripted.trusted_game();
        for outcome in [expected, actual, live.trusted_game()] {
            assert_eq!(
                outcome.checked_inventory(parent.trusted_game()),
                inventory,
                "{action:?} smart={smart}"
            );
        }
        assert_eq!(
            actual.generation, expected.generation,
            "{action:?} smart={smart}"
        );
        assert_eq!(actual.side, expected.side, "{action:?} smart={smart}");
        assert_eq!(actual.waiting_for_answer(), expected.waiting_for_answer());
        assert_eq!(
            scripted.menu(expected.side),
            branch.menu(),
            "{action:?} smart={smart}"
        );
        for seat in SIDES {
            assert!(
                board::view(&scripted, seat) == trace7_live::manual::view::recorded(expected, seat),
                "different {seat:?} simulation view after {action:?} smart={smart}"
            );
        }
    }
    menu.len()
}

// The fixture visits just one sibling. Also reopen every alternative that
// stopped for a decision, including a new question from the same source.
// Playback may display the position but must never offer an answer.
fn check_suspension(at: &Binding<'_>, child: &ManualMatch, action: &Action) -> bool {
    if !child.trusted_game().waiting_for_answer() {
        return false;
    }
    let (_, frame) = at.save_step(child, &(), None).unwrap();
    let (live, ()) = at
        .resume_step(&frame)
        .unwrap_or_else(|e| panic!("{}: reloading child of {action:?}: {e:?}", at.seed));
    let (history, ()) = at.read_step(&frame).unwrap();
    assert!(live.trusted_game().waiting_for_answer());
    compare_seats(child, &live, action);
    for seat in SIDES {
        assert!(history.menu(seat).is_empty());
        assert!(
            board::view(child, seat) == board::view(&history, seat),
            "{}: {action:?} changed {seat:?} playback",
            at.seed
        );
    }
    true
}

// Take one complete legal order and its reverse where possible. Re-read
// the ordinary menu between choices (e.g. a second copy may be excluded).
// A short prefix is a commitment only when the player can stop there.
fn picks(
    table: &Match,
    signed: &board::SignedMenu,
    live: &ManualMatch,
    cold: &ManualMatch,
    at: &Binding<'_>,
) -> usize {
    let Some(left) = live.trusted_game().picks_remaining().filter(|n| *n > 1) else {
        return 0;
    };
    let side = live.trusted_game().side;
    let menu = live.menu(side);
    let mut count = 0;
    for reverse in [false, true] {
        let mut ordinary = live.clone();
        let mut keys = Vec::new();
        let mut staged = live.trusted_game().clone();
        for n in 0..left {
            let current = ordinary.menu(side);
            let available = menu.iter().enumerate().filter(|(_, a)| {
                matches!(a, Action::Select(uid) if !staged.selected.contains(uid))
                    && current.contains(a)
            });
            let choice = if reverse {
                available.into_iter().next_back()
            } else {
                available.into_iter().next()
            };
            let action = if let Some((i, a)) = choice {
                keys.push(signed.key(i));
                let Action::Select(uid) = a else {
                    unreachable!()
                };
                staged.selected.push(*uid);
                a
            } else if !keys.is_empty() && current.contains(&Action::Answer(false)) {
                &Action::Answer(false)
            } else {
                break;
            };
            let i = current.iter().position(|a| a == action).unwrap();
            ordinary.begin_recording();
            ordinary.apply(side, ordinary.revision(), i).unwrap();
            // The ordinary picker can infer the final card of an order.
            // The envelope still contains that copy. Require it to be the
            // sole legal completion of the same staged prefix, without
            // answering a newly opened picker on the child.
            let after = ordinary.trusted_game();
            if n + 1 < left && after.selected != staged.selected && *action != Action::Answer(false)
            {
                assert_eq!(n + 2, left, "{}: unexpected early completion", at.seed);
                let final_menu = staged.actions();
                let [last @ Action::Select(_)] = final_menu.as_slice() else {
                    panic!("{}: ambiguous completion {final_menu:?}", at.seed);
                };
                keys.push(signed.key(menu.iter().position(|a| a == last).unwrap()));
            }
            if keys.len() == left || *action == Action::Answer(false) {
                let input = serde_json::json!({"key":format!("pick/{}",keys[0]),"pickKeys":keys});
                let mut grouped = cold.clone();
                grouped.begin_recording();
                Request::parse(side, &input)
                    .unwrap()
                    .resolve(table, &grouped, side)
                    .unwrap()
                    .apply(&mut grouped, side)
                    .unwrap();
                // An envelope advances one decision. The ordinary picker
                // also advanced the revision for each uncommitted prefix.
                assert_eq!(grouped.revision(), cold.revision() + 1);
                assert_eq!(ordinary.revision(), live.revision() + n as u64 + 1);
                let log = after.activity();
                let other = grouped.trusted_game().activity();
                // When Smart picked the sole remaining card it can say so
                // in a private reminder. The explicit order has no such
                // reminder. Check its subject and every effect following it.
                if keys.len() == n + 2
                    && let Some((first, rest)) = log.events.split_first()
                    && let Occurrence::ForcedChoice {
                        side: actor, id, ..
                    } = &first.fact
                {
                    let [Action::Select(uid)] = staged.actions()[..] else {
                        unreachable!()
                    };
                    assert_eq!((*actor, *id), (side, staged.piece(uid).unwrap().id));
                    assert_eq!(log.clicks, other.clicks);
                    assert_eq!(log.modifiers, other.modifiers);
                    assert_eq!(log.break_activations, other.break_activations);
                    assert_eq!(rest.len(), other.events.len());
                    // Match local references by event, keeping links to
                    // earlier decisions unchanged. A reminder consumes
                    // a number, but cannot become a cause of any effect.
                    let related = |id| {
                        rest.iter()
                            .zip(&other.events)
                            .find_map(|(a, b)| (b.id == id).then_some(a.id))
                            .unwrap_or(id)
                    };
                    for (actual, explicit) in rest.iter().zip(&other.events) {
                        let mut expected = explicit.clone();
                        expected.id = related(expected.id);
                        expected.parent = expected.parent.map(related);
                        if let Occurrence::Resolved { by, .. } = &mut expected.fact {
                            *by = by.map(related);
                        }
                        assert_eq!(actual, &expected);
                    }
                    compare_seats(&ordinary, &grouped, action);
                } else {
                    compare_outcome(&ordinary, &grouped, action);
                }
                check_suspension(at, &grouped, action);
                count += 1;
                break;
            }
            // Revealing or ordering a prefix can be visible. Staging
            // must not spend credits or clicks before commitment.
            let facts = ordinary.trusted_game().activity();
            assert!(facts.transactions().next().is_none() && facts.clicks.is_empty());
            assert_eq!(after.selected, staged.selected);
            let (_, frame) = at.save_step(&ordinary, &(), None).unwrap();
            ordinary = at.resume_step::<()>(&frame).unwrap().0;
        }
    }
    count
}

fn compare(a: &ManualMatch, b: &ManualMatch, action: &Action) {
    let first = a.trusted_game();
    let second = b.trusted_game();
    // The queue and its owners are private, but part of the next position.
    // Include them even when the rendered views would agree.
    assert!(
        serde_json::to_value(first).unwrap() == serde_json::to_value(second).unwrap(),
        "different child positions for {action:?}"
    );
    compare_outcome(a, b, action);
}

fn compare_outcome(a: &ManualMatch, b: &ManualMatch, action: &Action) {
    assert_eq!(
        a.trusted_game().activity(),
        b.trusted_game().activity(),
        "{action:?} journal"
    );
    compare_seats(a, b, action);
}

fn compare_seats(a: &ManualMatch, b: &ManualMatch, action: &Action) {
    compare_views(a, b, action, false);
}

fn compare_silent(a: &ManualMatch, b: &ManualMatch, action: &Action) {
    let detail = |g: &ManualMatch| g.trusted_game().outcome.as_ref().map(|o| o.detail.clone());
    assert_eq!(detail(a), detail(b), "{action:?} result");
    compare_views(a, b, action, true);
}

fn compare_views(a: &ManualMatch, b: &ManualMatch, action: &Action, silent: bool) {
    for seat in SIDES {
        assert_eq!(a.menu(seat), b.menu(seat), "{action:?} next choices");
        let mut left = board::view(a, seat);
        let mut right = board::view(b, seat);
        if silent {
            // Cascades are the last revision's subroutine journal, which
            // is absent (or still from the parent) without a new recording.
            // The winner and exact finish still agree. Attribution to a
            // private recorded source can only change the cause label.
            for view in [&mut left, &mut right] {
                view.as_object_mut().unwrap().remove("cascades");
            }
            if left["resultCause"] != right["resultCause"] {
                assert!(a.trusted_game().is_finished());
                assert!(
                    ["rule", "hidden"].contains(&left["resultCause"]["kind"].as_str().unwrap())
                );
                assert!(
                    ["rule", "hidden"].contains(&right["resultCause"]["kind"].as_str().unwrap())
                );
                assert_ne!(left["resultCause"]["kind"], right["resultCause"]["kind"]);
                for view in [&mut left, &mut right] {
                    view.as_object_mut().unwrap().remove("resultCause");
                }
            }
        }
        if left != right {
            let fields = |v: &serde_json::Value| {
                v.as_object()
                    .unwrap()
                    .keys()
                    .filter(|k| left[*k] != right[*k])
                    .cloned()
                    .collect::<Vec<_>>()
            };
            panic!(
                "{action:?} {seat:?} view {:?} {:?}",
                fields(&left),
                fields(&right)
            );
        }
    }
}

// A single bill may take several answers. Stop exactly at the revision the
// grouped command reached. A new bill can open with the same account list.
fn split(parent: &ManualMatch, at: &Binding<'_>) {
    let g = parent.trusted_game();
    let side = g.side;
    let bill = g.funding.as_ref().unwrap();
    let suggested = bill.suggested(g);
    let parts: Vec<_> = bill.sources[bill.assigned.len()..]
        .iter()
        .zip(&suggested)
        .map(|(a, n)| (a.name(g), *n))
        .collect();
    let first = Action::Funding(suggested[0]);
    let index = parent.menu(side).iter().position(|a| a == &first).unwrap();
    let mut grouped = parent.clone();
    grouped.begin_recording();
    grouped
        .apply_funding(side, parent.revision(), index, parts)
        .unwrap();
    let mut ordinary = parent.clone();
    ordinary.begin_recording();
    for _ in 0..suggested.len() {
        let state = ordinary.trusted_game();
        let current = state.funding.as_ref().expect("ended a bill too early");
        let amount = suggested[current.assigned.len() - bill.assigned.len()];
        let i = ordinary
            .menu(side)
            .iter()
            .position(|a| *a == Action::Funding(amount))
            .unwrap();
        ordinary.apply(side, ordinary.revision(), i).unwrap();
        if ordinary.revision() == grouped.revision() {
            compare(&ordinary, &grouped, &first);
            check_suspension(at, &grouped, &first);
            return;
        }
        assert!(
            ordinary.trusted_game().activity().events.is_empty(),
            "uncommitted allocation debited an account"
        );
        let (_, frame) = at.save_step(&ordinary, &(), None).unwrap();
        ordinary = at.resume_step::<()>(&frame).unwrap().0;
        ordinary.begin_recording();
    }
    panic!("grouped allocation crossed into another bill");
}

// Turning review on may expose a split but cannot change the price. Stop
// comparing at genuine consent or a second independent bill.
fn compare_review(
    parent: &ManualMatch,
    side: Side,
    index: usize,
    automatic: &ManualMatch,
    at: &Binding<'_>,
) -> bool {
    let g = parent.trusted_game();
    if g.manual_funding[side as usize] || automatic.trusted_game().funding.is_some() {
        return false;
    }
    let action = &parent.menu(side)[index];
    let mut reviewed = parent.clone();
    let mut policy = g.manual_funding;
    policy[side as usize] = true;
    reviewed.set_manual_funding(policy);
    reviewed.begin_recording();
    reviewed.apply(side, parent.revision(), index).unwrap();
    let state = reviewed.trusted_game();
    let Some(bill) = &state.funding else {
        return false;
    };
    // The unmodified path reached a child without a funding prompt.
    // A bill requiring consent would already have stopped it above.
    if state.side != side {
        return false;
    }
    let amounts = bill.suggested(state);
    let parts = bill.sources[bill.assigned.len()..]
        .iter()
        .zip(&amounts)
        .map(|(a, n)| (a.name(state), *n))
        .collect();
    let i = reviewed
        .menu(side)
        .iter()
        .position(|a| *a == Action::Funding(amounts[0]))
        .unwrap();
    let (_, frame) = at.save_step(&reviewed, state.activity(), None).unwrap();
    let (mut next, mut journal) = at.resume_step::<Activity>(&frame).unwrap();
    next.set_manual_funding(g.manual_funding);
    next.begin_recording();
    next.apply_funding(side, next.revision(), i, parts).unwrap();
    check_suspension(at, &next, action);
    let tail = next.trusted_game().activity();
    journal
        .break_activations
        .extend_from_slice(&tail.break_activations);
    journal.events.extend_from_slice(&tail.events);
    journal.clicks.extend_from_slice(&tail.clicks);
    journal.modifiers.extend_from_slice(&tail.modifiers);
    assert_eq!(
        automatic.trusted_game().activity(),
        &journal,
        "{action:?} after manual allocation"
    );
    for seat in SIDES {
        assert_eq!(
            automatic.menu(seat),
            next.menu(seat),
            "{action:?} manual payment"
        );
        assert!(
            board::view(automatic, seat) == board::view(&next, seat),
            "{action:?} {seat:?} manual payment"
        );
    }
    true
}
