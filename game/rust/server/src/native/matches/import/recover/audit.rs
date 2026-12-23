//! Offline conformance only. Compaction deliberately discards the engine image.
//! Never use an inferred command, or this harness, for live migration.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{collections::BTreeMap, io::BufRead, path::Path};
mod bindings;
mod breaks;
mod choices;
mod continuation;
mod cost;
mod explicit;
mod mark;
mod phase;
mod preview;
mod raid;
mod search;
use bindings::Bindings;
use serde_json::json;
use trace7_live::manual::{Action, import::playback_candidates};
use trace7_rules::{
    PrintId,
    replay_audit::{chance::Selection, scoped, verify},
};

struct Boundary {
    board: Value,
    // A retained answer is evidence that the previous revision stopped
    // for that question. It cannot supply the answer on this move.
    following: Value,
}

impl Boundary {
    fn read(pos: &Position, next: Option<&Position>) -> Check<Self> {
        Ok(Self {
            board: pos.trusted_omni().map_err(|_| "missing full board")?,
            following: next
                .map(actor_move)
                .transpose()?
                .map_or(Value::Null, |(_, m)| m),
        })
    }
    fn order(&self) -> Option<Side> {
        (self.following["purpose"] == "order"
            || self.following["kind"] == "collect"
            || self.following["kind"] == "order" && self.following["deck"] == false)
            .then(|| SIDES.into_iter().find(|s| self.actor() == Some(s.name())))
            .flatten()
    }
    fn phase(&self) -> Option<&str> {
        self.board["phase"].as_str()
    }
    fn actor(&self) -> Option<&str> {
        self.board["decision"].as_str()
    }
    fn stop(&self, m: &ManualMatch) -> bool {
        let g = m.trusted_game();
        if self.before_inward(g) {
            return false;
        }
        // Inward priority shares the display phase "movement". A retained
        // destination choice can only follow actual movement. An encounter
        // may have begun and ended without another input in between.
        if g.window() == Some("inward")
            && matches!(
                self.following["kind"].as_str(),
                Some("approach" | "jack-out")
            )
        {
            return false;
        }
        self.actor() == Some(g.side.name())
            && (self.phase() == Some(g.phase_name())
                || self.phase() == Some("choice")
                    && (self.before_start_resolution(g)
                        || self.before_approach_resolution(m)
                        || self.dormant_start(m)))
    }
    fn check(&self, m: &ManualMatch) -> Check<()> {
        let g = m.trusted_game();
        verify(g)?;
        // A pair of passes can encode a prepared answer. A generic
        // "choice" at the same window isn't the recorded stop if the
        // next command necessarily addresses an outstanding invoice.
        if self.following["kind"] == "pay" && g.funding.is_none() {
            return Err("funding question");
        }
        if mark::recorded(&self.board)?.map(|site| site.id()) != g.runner_state.mark.as_deref() {
            return Err("mark");
        }
        if self.board["winner"].as_str() != g.result().map(|r| r.name()) {
            return Err("winner");
        }
        if self.board["turn"] != g.turn || self.board["active"] != g.active.name() {
            return Err("turn");
        }
        for side in SIDES {
            let p = g.player(side);
            let s = &self.board[side.name()];
            for (name, n) in [
                ("credits", p.credits as i64),
                (
                    "clicks",
                    i64::from(trace7_rules::visibility::Board { g, seat: side }.clicks(side)),
                ),
                ("points", p.points as i64),
            ] {
                if s[name] != n {
                    return Err(name);
                }
            }
        }
        if let Some(site) = self.board["run"]["server"].as_str()
            && !g.is_finished()
            && g.run.as_ref().map(|r| r.displayed().server.as_str()) != Some(site)
        {
            return Err("run target");
        }
        if !g.is_finished() && !self.stop(m) {
            return Err(if self.actor() != Some(g.side.name()) {
                "actor"
            } else {
                "phase"
            });
        }
        Ok(())
    }
    fn orders(&self, opening: bool) -> Check<[Vec<PrintId>; 2]> {
        let board = &self.board;
        let mut orders = [vec![], vec![]];
        for (side, order) in SIDES.into_iter().zip(&mut orders) {
            let player = &board[side.name()];
            let mut pile = |a: &Value| -> Check<()> {
                for face in a.as_array().ok_or("pile")? {
                    let id = trace7_rules::id(face["id"].as_str().ok_or("print")?)
                        .map_err(|_| "print")?;
                    if !opening || id.card().set != "heist" {
                        order.push(id);
                    }
                }
                Ok(())
            };
            if opening {
                if side == Side::Corp {
                    for site in board["servers"].as_array().ok_or("site")? {
                        pile(&site["ice"])?;
                        pile(&site["root"])?;
                    }
                } else {
                    pile(&board["rig"])?;
                }
                pile(&player["discard"])?;
            }
            pile(&player["hand"])?;
            for print in player["deckOrder"].as_array().ok_or("deck order")? {
                order.push(trace7_rules::id(print.as_str().ok_or("deck")?).map_err(|_| "deck")?);
            }
        }
        Ok(orders)
    }
    fn settle(
        &self,
        mut m: ManualMatch,
        by: Option<Side>,
        mut t: Timing,
        bindings: &Bindings,
    ) -> Check<ManualMatch> {
        // A recorded response proves that the window remained distinct.
        // Retain the named seat's stop before Smart can fold both prospective
        // passes into a click. No preference carries to the next revision.
        if self.phase() == Some("response") {
            let responder = SIDES
                .into_iter()
                .find(|s| self.actor() == Some(s.name()))
                .ok_or("response actor")?;
            t.update(responder, "stop/response/always")
                .map_err(|_| "response policy")?;
        } else if self.phase() == Some("action")
            && self.board["active"] == self.board["decision"]
            && self.following["actor"] == self.board["decision"]
            && matches!(
                self.following["kind"].as_str(),
                Some("score" | "rez" | "ability")
            )
        {
            // A paid action on the active player's click menu requires
            // uncommitted priority. Recover the combined menu for this
            // revision only. The next move still has to match a legal
            // offer and reopens priority in the ordinary way.
            let active = SIDES
                .into_iter()
                .find(|s| self.actor() == Some(s.name()))
                .ok_or("active seat")?;
            t.update(active.other(), "stop/response/pass")
                .map_err(|_| "response policy")?;
        }
        for _ in 0..32 {
            t.settle_until(&mut m, by, |m| self.stop(m))
                .map_err(|_| "automatic")?;
            if self.check(&m).is_ok() {
                return Ok(m);
            }
            let g = m.trusted_game();
            if let Some(i) = bindings.final_archive_access(g, m.menu(Side::Runner), &self.board) {
                m.apply_automatic(Side::Runner, m.revision(), i)
                    .map_err(|_| "final Archives target")?;
                continue;
            }
            if g.is_finished()
                || g.window().is_none()
                || self.stop(&m)
                || g.combined()
                || trace7_live::manual::combined_movement(g)
            {
                break;
            }
            let Some(i) = m.menu(g.side).iter().position(|a| *a == Action::Continue) else {
                break;
            };
            m.apply_automatic(g.side, m.revision(), i)
                .map_err(|_| "automatic")?;
        }
        if std::env::var_os("AUDIT_VERBOSE").is_some() {
            let g = m.trusted_game();
            eprintln!(
                "   stopped {:?} {} {:?} {:?} balances {}/{} {}/{} ({:?})",
                g.side,
                g.phase_name(),
                g.window(),
                g.run.as_ref().map(|r| (r.server.as_str(), r.phase)),
                g.corp.clicks,
                g.corp.credits,
                g.runner.clicks,
                g.runner.credits,
                self.check(&m)
            );
        }
        self.check(&m)?;
        Ok(m)
    }
}

#[derive(Clone, Copy)]
struct StepRef<'a> {
    history: &'a MatchHistory,
    position: &'a Position,
    future: &'a [&'a Position],
    probe: Option<continuation::Probe>,
}

impl StepRef<'_> {
    fn selection(&self, b: &Boundary, links: &Bindings, m: &ManualMatch) -> Check<Selection> {
        let before = m.trusted_game();
        Ok(Selection {
            mark: mark::recorded(&b.board)?,
            hq: links.hq_access(before, &b.board),
            damage: links.damage(before, &b.board),
            grip_trash: links.grip_trash(before, &b.board),
            host_hq: links.host_hq(before, &b.board),
            place_hq: links.placement_sample(
                before,
                &b.board,
                self.history,
                self.position.revision(),
            ),
            bottom_grip: links.bottom_grip(before, &b.board),
            reveal_question: links.reveal_question(before, b),
        })
    }
}

fn transition(
    m: &Match,
    game: &ManualMatch,
    policy: &Timing,
    step: StepRef<'_>,
    b: &Boundary,
    bindings: &mut Bindings,
    verbose: bool,
) -> Check<(ManualMatch, search::Witness)> {
    let pos = step.position;
    let (by, mut played) = actor_move(pos)?;
    let counter = breaks::counter(game.trusted_game(), bindings, &played, &b.board);
    if let Some(credits) = breaks::callback(bindings, &played, &b.board) {
        played["credits"] = credits.into();
    }
    if let Some(command) = choices::recover(game.trusted_game(), bindings, &step, &played, &b.board)
    {
        played = command;
    }
    bindings.resolve(&mut played)?;
    let replacement = trace7_live::manual::import::pre_removal_price(game, &played);
    if let Some(price) = replacement {
        played["credits"] = price.into();
    }
    let kind = played["kind"].as_str().ok_or("kind")?;
    let mut start = game.clone();
    // Retain explicit ordering and account selection even where the
    // current policy would settle automatically.
    let stop = b
        .order()
        .map(|side| {
            // Success and breach can each offer an order during the
            // same move. Stop at the group containing the actual copy.
            use trace7_rules::RecoveryStop;
            bindings
                .bound_copy(game.trusted_game(), &b.following["targets"][0])
                .map_or(RecoveryStop::Order(side), |source| {
                    RecoveryStop::OrderFrom {
                        actor: side,
                        source,
                        batch: if b.following["kind"] == "order" && b.following["deck"] == false {
                            b.following["targets"].as_array().map(Vec::len)
                        } else {
                            None
                        },
                    }
                })
        })
        .or_else(|| cost::encounter(b, game.trusted_game(), bindings))
        .or_else(|| bindings.archives_pick(game.trusted_game(), b))
        .or_else(|| explicit::selection(b, game, bindings, &played));
    // A physical copy can be selected more than once. Never inherit a
    // previous decision boundary merely because its handles still match.
    trace7_live::manual::import::playback_stop(&mut start, stop);
    if b.following["kind"] == "pay" {
        start.set_manual_funding([true; 2]);
    }
    start.begin_revision(pos.revision() as u32);
    if verbose {
        let g = start.trusted_game();
        if g.phase_name() == "encounter-ice"
            && b.phase() == Some("choice")
            && let Some(r) = g.run.as_ref()
        {
            let rows: String = r
                .subs
                .iter()
                .map(|s| {
                    if s.broken {
                        'b'
                    } else if s.fired {
                        'f'
                    } else {
                        '-'
                    }
                })
                .collect();
            eprintln!("   encounter entering question: {rows}");
        }
        eprintln!(
            "{}: {:?} {} {} -> {:?} {:?}, menu {}",
            pos.revision(),
            by,
            kind,
            g.phase_name(),
            b.actor(),
            b.phase(),
            start.menu(g.side).len()
        );
    }
    let paths = match kind {
        "concede" => {
            start.concede(by).map_err(|_| "concede")?;
            vec![start]
        }
        "preference" => {
            let g = start.trusted_game();
            if b.phase() == Some("response") && g.combined() {
                start
                    .reopen_response(g.active.other())
                    .map_err(|_| "response")?;
            }
            vec![start]
        }
        "respond" => responses(m, &start, policy, by)?,
        "select"
            if by == Side::Runner
                && played["purpose"] == "access"
                && played["targets"] == json!([{"hidden":true}])
                && played.as_object().is_some_and(|m| m.len() == 4)
                && let Some(uid) = bindings.accessed_discard(start.trusted_game(), &b.board) =>
        {
            let action = trace7_rules::Action::Encounter(trace7_rules::run::Choice::Archives(uid));
            let slot = start
                .menu(by)
                .iter()
                .position(|a| *a == action)
                .ok_or("archives pick")?;
            start
                .apply(by, start.revision(), slot)
                .map_err(|_| "archives pick")?;
            vec![start]
        }
        _ => choices::firing(&start, bindings, &step, &played, b).unwrap_or_else(|| {
            let resolve = |command: &Value| {
                playback_candidates(&start, command, &b.following, pos, |key| {
                    bindings.account(key)
                })
            };
            let mut original = resolve(&played);
            // The same source can name the same target twice, for example
            // a mandatory transfer followed by an optional extra counter.
            // The retained pick alone cannot establish which prompt stopped.
            // Check ordinary settlement against the very same successor,
            // keeping distinct outcomes subject to the ambiguity check.
            if matches!(stop, Some(trace7_rules::RecoveryStop::Selected { .. })) {
                let mut automatic = start.clone();
                trace7_live::manual::import::playback_stop(&mut automatic, None);
                original.extend(playback_candidates(
                    &automatic,
                    &played,
                    &b.following,
                    pos,
                    |key| bindings.account(key),
                ));
            }
            // A manual activation can spend power separately from its
            // break cost, and another offer can self-trash instead.
            // Preserve both until the complete successor disambiguates.
            if let Some(counter) = counter {
                let mut priced = played.clone();
                priced["breakCounter"] = counter;
                original.extend(resolve(&priced));
            }
            original
        }),
    };
    if verbose && paths.is_empty() {
        eprintln!("   offered {:?}", game.menu(game.trusted_game().side));
    }
    // A compact install can mean immediate placement or an open review.
    // Each alternative must contradict a retained fact in its own right.
    let mut failure = None;
    let mut reject = |e| {
        let e = step.probe.map_or(e, |probe| probe.rejection(e));
        failure = Some(match failure {
            Some(prior) if prior != e => "ambiguous",
            _ => e,
        });
    };
    let mut found = vec![];
    for next in paths {
        match b.settle(next, Some(by), policy.clone(), bindings) {
            Ok(mut next) => {
                if let Some(price) = replacement
                    && !trace7_live::manual::import::proves_install_price(
                        next.trusted_game(),
                        price,
                        pos,
                        |key| bindings.account(key),
                    )
                {
                    reject("install payment");
                    continue;
                }
                let mut linked = bindings.clone();
                let confirmed = linked
                    .resume_forced_pick(game.trusted_game(), &mut next, b)
                    .and_then(|_| b.check(&next))
                    .and_then(|_| linked.verify_position(next.trusted_game(), &b.board, pos))
                    .and_then(|_| search::check_depth(bindings, &b.board, next.trusted_game()));
                if let Err(e) = confirmed {
                    reject(e);
                    continue;
                }
                if found.iter().all(|(prior, _)| !identical(prior, &next)) {
                    found.push((next, linked));
                }
            }
            Err(e) => reject(e),
        }
    }
    let mut witness = if replacement.is_some() {
        search::Witness::PreRemovalPrice
    } else {
        search::Witness::Exact
    };
    if found.len() > 1 {
        if !m.seed.is_empty() || replacement.is_some() {
            return Err("ambiguous");
        }
        witness = continuation::narrow(m, policy, step, &played, &mut found)?;
        let mut alternatives = search::Alternatives::default();
        for (other, _) in found.iter().skip(1) {
            alternatives.compare(bindings, game, &played, &found[0].0, other)?;
            witness = alternatives.witness();
        }
    }
    let (mut next, linked) = found.into_iter().next().ok_or(failure.unwrap_or("offer"))?;
    if m.seed.is_empty()
        && search::immediate_witness(bindings, game.trusted_game(), &played, next.trusted_game())?
    {
        witness = search::Witness::Search;
    }
    next.set_manual_funding([false; 2]);
    release_boundary(&mut next);
    *bindings = linked;
    Ok((next, witness))
}

fn check(m: &mut Match, h: &MatchHistory, summary: &mut Value, verbose: bool) -> Check<()> {
    if h.head().is_ok_and(Position::has_engine) {
        summary["mode"] = "checkpoint".into();
        return branch(m, h).map(drop);
    }
    // A finished header describes the last revision. Feeding its winner to
    // the live response menu would close both players' windows from turn one.
    // Keep the recorded result only as an independent final assertion.
    let expected_winner = m.winner.take();
    let compact = m.seed.is_empty();
    summary["mode"] = if compact { "recorded" } else { "seeded" }.into();
    let pool = metadata::published_pool(m.settings.get("cardPoolVersion"))?.unwrap_or(1);
    let policy = if m.option("puzzle").is_string() {
        Timing::puzzle(m.option("puzzleDefinition")).map_err(|_| "puzzle timing")?
    } else {
        Timing::smart()
    };
    let mut game: Option<ManualMatch> = None;
    let mut bindings = Bindings::default();
    let mut prior = "opening";
    let mut last: Option<Value> = None;
    let mut consumed = 0;
    let mut searches = 0;
    let mut draws = 0;
    let mut continuations = 0;
    let mut preview = preview::Preview::default();
    let positions: Vec<_> = h.positions().collect();
    for (index, &p) in positions.iter().enumerate() {
        let future = &positions[index + 1..];
        let step = StepRef {
            history: h,
            position: p,
            future,
            probe: None,
        };
        let current = future.first().copied();
        let r = p.revision();
        let b = Boundary::read(p, current)?;
        let split = b.separate_movement(current, future.get(1).copied())?;
        if split && let Some(start) = game.as_mut() {
            let mut window = policy.clone();
            window
                .update(Side::Runner, "stop/movement/always")
                .map_err(|_| "movement policy")?;
            window.configure(start);
        }
        let mv = if r == 0 {
            json!({"kind":"opening"})
        } else {
            actor_move(p)?.1
        };
        if breaks::callback(&bindings, &mv, &b.board).is_some() {
            summary["tsCallbackBreakPrice"] = true.into();
        }
        let selection = if compact && let Some(prev) = &game {
            step.selection(&b, &bindings, prev)?
        } else {
            Selection::default()
        };
        let mut apply = || -> Check<ManualMatch> {
            if let Some(g) = &game {
                let (next, witness) = transition(m, g, &policy, step, &b, &mut bindings, verbose)
                    .or_else(|error| {
                    preview.confirm(m, &policy, step, &b, &mut bindings, error)
                })?;
                preview.clear();
                if mv["kind"] == "pass" {
                    preview.retain(g, g.trusted_game().side, p, &b, &bindings);
                }
                searches += usize::from(witness == search::Witness::Search);
                draws += usize::from(witness == search::Witness::Draw);
                continuations += usize::from(witness == search::Witness::Continuation);
                if witness == search::Witness::PreRemovalPrice {
                    summary["tsPreRemovalInstallPrice"] = true.into();
                }
                Ok(next)
            } else {
                let mut first = metadata::open(m, pool).map_err(|_| "setup")?;
                policy.configure(&mut first);
                let first = b.settle(first, None, policy.clone(), &bindings)?;
                bindings.verify_position(first.trusted_game(), &b.board, p)?;
                Ok(first)
            }
        };
        let step = if compact {
            let orders = search::orders(
                game.as_ref().map(|m| m.trusted_game()),
                &mv,
                &b.board,
                b.orders(r == 0)?,
            );
            scoped(orders, selection, || {
                let next = apply()?;
                let used = verify(next.trusted_game())?;
                consumed += used.iter().filter(|v| **v).count();
                Ok(next)
            })
        } else {
            apply()
        };
        match step {
            Ok(mut next) => {
                // Only the newly opened window retains its timing. The
                // recorded pass and destination still execute separately.
                if split {
                    policy.configure(&mut next);
                }
                game = Some(next);
            }
            Err(e) => {
                summary["rev"] = r.into();
                summary["kind"] = mv["kind"].clone();
                summary["before"] = prior.into();
                summary["phase"] = b.phase().into();
                summary["previous"] = last.into();
                return Err(e);
            }
        }
        prior = game.as_ref().unwrap().trusted_game().phase_name();
        last = Some(mv["kind"].clone());
    }
    summary["shuffles"] = consumed.into();
    if preview.recovered > 0 {
        summary["witnessPreviews"] = preview.recovered.into();
    }
    if searches > 0 {
        summary["witnessSearches"] = searches.into();
    }
    if draws > 0 {
        summary["witnessDraws"] = draws.into();
    }
    if continuations > 0 {
        summary["verifiedContinuations"] = continuations.into();
    }
    if game.ok_or("opening")?.trusted_game().result() != expected_winner {
        return Err("outcome");
    }
    Ok(())
}

fn run(path: &Path, summary: &mut Value, verbose: bool) -> Check<()> {
    let mut rows = std::io::BufReader::new(std::fs::File::open(path).map_err(|_| "file")?).lines();
    let mut h: Value = serde_json::from_str(&rows.next().unwrap().unwrap()).map_err(|_| "file")?;
    if h["replayExpired"] == true && h["head"] == -1 && rows.next().is_none() {
        summary["mode"] = "expired".into();
        return Ok(());
    }
    h["score"] = json!({});
    h["title"] = "audit".into();
    let mut m = serde_json::from_value::<Match>(h).map_err(|_| "header")?;
    let mode = ["puzzle", "heist", "lesson", "chapter", "room"]
        .into_iter()
        .find(|k| !m.option(k).is_null())
        .unwrap_or("solo");
    summary["family"] = mode.into();
    if m.seed.is_empty() && mode == "puzzle" {
        m.seed = super::super::super::puzzles::seed(&m).map_err(|_| "puzzle")?;
    }
    if mode == "lesson" && !m.settings.contains_key("setup") {
        super::super::super::lessons::restore_placement(&mut m);
    }
    let mut frames = BTreeMap::new();
    for row in rows {
        let row = row.map_err(|_| "row")?;
        let mut cols = row.split('\t');
        let rev = cols
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or("rev")?;
        let parent = cols
            .next()
            .and_then(|v| v.parse::<i32>().ok())
            .ok_or("parent")?;
        if rev <= parent
            || frames
                .insert(
                    rev,
                    (
                        parent,
                        STANDARD
                            .decode(cols.nth(1).ok_or("frame")?)
                            .map_err(|_| "frame")?,
                    ),
                )
                .is_some()
        {
            return Err("chain");
        }
    }
    let mut at = m.head;
    let mut path = vec![];
    while at >= 0 {
        let (parent, bytes) = frames.get(&at).ok_or("missing parent")?;
        path.push((at, *parent, bytes));
        at = *parent;
    }
    let mut hist = MatchHistory::new();
    for (rev, parent, bytes) in path.into_iter().rev() {
        hist.push(rev, parent, bytes).map_err(|_| "frame")?;
    }
    summary["length"] = hist.len().into();
    summary["siblings"] = (frames.len() - hist.len()).into();
    if mode == "heist" {
        if m.winner.is_some() && m.option("heist")["job"] != "hq" {
            raid::opening(m.settings.get_mut("heist").ok_or("heist")?, &hist)?;
        }
        if !m.settings.contains_key("setup") {
            metadata::restore_placement(&mut m).map_err(|_| "heist briefing")?;
        }
    }
    check(&mut m, &hist, summary, verbose)
}

#[test]
#[ignore = "private recording corpus"]
fn audit_recordings() {
    let dir = std::path::PathBuf::from(std::env::var_os("REPLAY_AUDIT_DIR").unwrap());
    let verbose = std::env::var_os("AUDIT_VERBOSE").is_some();
    let mut failed = 0;
    let mut total = 0;
    for line in std::io::stdin().lock().lines() {
        let k: usize = line.unwrap().trim().parse().unwrap();
        let mut summary = json!({"index":k});
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run(&dir.join(format!("{k:05}.play")), &mut summary, verbose)
        }))
        .unwrap_or(Err("panic"));
        if let Err(e) = result {
            summary["error"] = e.into();
            failed += 1
        }
        total += 1;
        println!("{summary}");
    }
    assert!(failed == 0 && total > 0, "{failed}/{total} failed");
}
