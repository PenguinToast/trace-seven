//! One-time conversion. A playback instruction may omit hidden options.
//! Only a unique legal successor that also satisfies the independent
//! private checkpoint may enter the native history.
use super::super::Timing;
use super::{
    Decision, ManualMatch, Match, MatchHistory, SIDES, Side, Step, Viewer, metadata, timing,
};
use serde_json::Value;
use trace7_archive::{Node, Position};
use trace7_live::{
    Checkpoint,
    manual::import::{
        candidates, hidden_order, matches_checkpoint, recorded_order, release_boundary,
        retain_boundary, retained_run_question,
    },
};

type Check<T> = std::result::Result<T, &'static str>;
fn header(m: &Match, cp: &Checkpoint<'_>, expected: Option<&str>) -> Check<()> {
    if let Some(wire) = cp.root.get("wire") {
        let branch = wire
            .get("branch")
            .and_then(Node::as_i64)
            .ok_or("wire branch")?;
        if wire.get("scope").and_then(Node::as_str) != Some(&m.id)
            || wire.get("version").and_then(Node::as_str) != Some("h1")
            || !(0..=m.branch.into()).contains(&branch)
        {
            return Err("wire");
        }
    }
    let format = cp
        .root
        .get("publicFormat")
        .map(|v| v.as_str().ok_or("format"))
        .transpose()?;
    if format != expected {
        return Err("format");
    }
    Ok(())
}

fn actor_move(pos: &Position) -> Check<(Side, Value)> {
    let mut v = pos.visible_move(Viewer::Corp).map_err(|_| "move")?;
    let by = match v["actor"].as_str() {
        Some("corp") => Side::Corp,
        Some("runner") => {
            v = pos.visible_move(Viewer::Runner).map_err(|_| "move")?;
            Side::Runner
        }
        _ => return Err("actor"),
    };
    Ok((by, v))
}

/// A saved early answer is still a paid window, even if one viewer
/// saw a question in its place. A saved question may also precede an
/// automatic choice which today's defaults would take on its own.
fn retained(game: &ManualMatch, cp: &Checkpoint<'_>) -> bool {
    let g = game.trusted_game();
    if cp.decision.as_deref() != Some(g.side.name()) {
        return false;
    }
    if let Some(matched) = retained_run_question(game, cp) {
        return matched;
    }
    match cp.active_window() {
        Some(name) => !g.combined() && g.window() == Some(name),
        None => {
            cp.phase.as_deref() == Some("choice")
                && g.phase_name() == "choice"
                && g.window().is_none()
        }
    }
}

/// A combined response still leaves the active seat's opportunity open.
/// Retain this exact pass count before current Smart policy can close it.
fn recorded_combination(game: &ManualMatch, cp: &Checkpoint<'_>) -> bool {
    let g = game.trusted_game();
    let resolution = &cp.runtime.resolution;
    g.phase == trace7_live::manual::Phase::Response
        && g.active == g.side
        && cp.decision.as_deref() == Some(g.side.name())
        && resolution.choice.choose == "action"
        && resolution.selection.get("priority").and_then(Node::as_str)
            == Some(if g.passed { "last" } else { "response" })
}

/// Older Smart policies could pass a window that the current interface
/// would show. Cross only an offered pass, never a payment or an answer.
/// A recorded stop at that very window must stay open.
fn settle(
    game: &mut ManualMatch,
    policy: &mut Timing,
    cp: &Checkpoint<'_>,
    actor: Side,
) -> Check<()> {
    use trace7_live::manual::Action;
    for _ in 0..32 {
        policy
            .settle_until(game, Some(actor), |game| {
                retained(game, cp) || recorded_combination(game, cp)
            })
            .map_err(|_| "automatic")?;
        let g = game.trusted_game();
        if policy.can_recover_pass(g.side)
            && let Some(index) = recorded_order(game, cp)
        {
            game.apply_automatic(g.side, game.revision(), index)
                .map_err(|_| "order")?;
            return Ok(());
        }
        if retained(game, cp)
            || trace7_live::manual::combined_movement(g)
            || g.combined()
            || g.window().is_none()
            || g.is_finished()
        {
            return Ok(());
        }
        if recorded_combination(game, cp) && (g.passed || policy.can_recover_pass(g.side.other())) {
            return game
                .combine_with(trace7_live::manual::priority::Mode::Pass)
                .map_err(|_| "action-priority");
        }
        let side = g.side;
        if !policy.can_recover_pass(side) {
            return Ok(());
        }
        let Some(index) = game.menu(side).iter().position(|a| *a == Action::Continue) else {
            return Ok(());
        };
        game.apply_automatic(side, game.revision(), index)
            .map_err(|_| "automatic")?;
    }
    Err("window limit")
}

fn responses(
    m: &Match,
    initial: &ManualMatch,
    policy: &Timing,
    by: Side,
) -> Check<Vec<ManualMatch>> {
    // The old command records the request but omits its private
    // optional activation. Use the same response menu and dispatch
    // as a signed request. An unprovable activation blocks import.
    let preview = m.response_menu(initial, policy, by).ok_or("response")?;
    let mut paths = Vec::new();
    let offers = preview
        .actions()
        .into_iter()
        .filter(|a| *a != trace7_live::manual::Action::Continue)
        .map(|a| Some(super::super::timing::Offer::new(&preview, &a)));
    for offer in std::iter::once(None).chain(offers) {
        if paths.len() >= 64 {
            return Err("response limit");
        }
        let mut state = initial.clone();
        let mut timing = policy.clone();
        timing.configure(&mut state);
        if timing.respond(&mut state, by, offer).is_ok() {
            paths.push(state);
        }
    }
    Ok(paths)
}

// Two masked selectors may denote the same action. Check the serialized
// state, the transient journal omitted by its encoder and the live menu.
// The same balances and card prints alone cannot establish equivalence.
fn identical(a: &ManualMatch, b: &ManualMatch) -> bool {
    let seat = a.trusted_game().side;
    if a.revision() != b.revision()
        || a.trusted_game().activity() != b.trusted_game().activity()
        || a.menu(seat) != b.menu(seat)
    {
        return false;
    }
    let (mut first, mut second) = (Vec::new(), Vec::new());
    a.write_position(&mut first);
    b.write_position(&mut second);
    first == second
}

fn advance(
    m: &Match,
    prefix: &[Step],
    from: &Position,
    pos: &Position,
    after: &Timing,
    cp: &Checkpoint<'_>,
) -> Check<(ManualMatch, Decision)> {
    let parent = prefix.last().ok_or("parent")?;
    let (by, played) = actor_move(pos)?;
    let name = played["kind"].as_str().ok_or("kind")?.to_owned();
    let kind = name.as_str();
    let mut initial = parent.game.clone();
    initial.begin_revision(pos.revision() as u32);
    retain_boundary(&mut initial, cp);
    let before = parent.game.trusted_game();
    let paths = match kind {
        "preference" => {
            after.configure(&mut initial);
            if before.combined() && cp.active_window() == Some("response") {
                initial
                    .reopen_response(before.active.other())
                    .map_err(|_| "response")?;
            }
            vec![initial]
        }
        "respond" => responses(m, &initial, &parent.timing, by)?,
        _ => candidates(&initial, from, cp).map_err(|_| "command")?,
    };
    let mut matched: Option<ManualMatch> = None;
    let mut error = "offer";
    for mut next in trace7_live::manual::import::order_candidates(paths)? {
        let mut timing = parent.timing.clone();
        if kind == "preference" {
            timing = after.clone()
        }
        if kind != "respond" && settle(&mut next, &mut timing, cp, by).is_err() {
            error = "automatic";
            continue;
        }
        release_boundary(&mut next);
        after.configure(&mut next);
        match matches_checkpoint(&mut next, pos, cp) {
            Ok(()) => {
                if let Some(previous) = &matched {
                    if identical(previous, &next) {
                        continue;
                    }
                    match hidden_order(prefix.iter().map(|s| &s.game), from, pos, previous, &next) {
                        Some(std::cmp::Ordering::Less) => continue,
                        Some(std::cmp::Ordering::Greater) => (),
                        _ => return Err("ambiguous"),
                    }
                }
                matched = Some(next);
            }
            Err(reason) => error = reason,
        }
    }
    let game = matched.ok_or(error)?;
    Ok((
        game,
        Decision::recovered(by, before.turn, before.phase_name(), kind),
    ))
}

pub(super) fn branch(m: &Match, history: &MatchHistory) -> Check<Vec<Step>> {
    // A backup without an envelope pin can establish its catalog only
    // from the opening. Every subsequent frame must agree with that pin.
    let published = metadata::published_pool(m.settings.get("cardPoolVersion"))?;
    let mut positions = history.positions();
    let first = positions.next().ok_or("opening")?;
    let opening = Checkpoint::load(first).map_err(|_| "checkpoint")?;
    let pool = trace7_live::manual::import::catalog(opening.root, published).map_err(|_| "pool")?;
    if m.is_heist() && metadata::retired_heist(m.option("heist")) {
        return Err("retired heist edition");
    }
    let mut game = metadata::open(m, pool).map_err(|_| "setup")?;
    let scope = game.trusted_game().pool_scope().map_err(|_| "pool")?;
    let [corp, runner] = SIDES.map(|side| m.deck(side).cards.as_ref());
    let decks = [corp.ok_or("deck")?, runner.ok_or("deck")?];
    let check_frame = |cp: &Checkpoint<'_>, ordinal: usize, game: &ManualMatch| {
        header(m, cp, scope.format())?;
        if cp.generation != ordinal as u64 {
            return Err("step counter");
        }
        let random = cp.resume_chance(&m.seed, decks).map_err(|_| "deal")?;
        if game.trusted_game().random_index != random.counter() {
            return Err("random stream");
        }
        Ok(())
    };

    let timing = timing::read(first).map_err(|_| "timing")?;
    timing.configure(&mut game);
    timing.clone().settle(&mut game).map_err(|_| "opening")?;
    matches_checkpoint(&mut game, first, &opening)?;
    check_frame(&opening, 0, &game)?;
    let mut previous = first;
    let mut steps = Vec::with_capacity(positions.len() + 1);
    steps.push(Step::recovered(first, game, None, timing));
    for pos in positions {
        let parent = steps.last().ok_or("opening")?;
        if pos.parent() != parent.rev {
            return Err("parent");
        }
        let cp = Checkpoint::load(pos).map_err(|_| "checkpoint")?;
        trace7_live::manual::import::catalog(cp.root, Some(pool)).map_err(|_| "pool change")?;
        let timing = timing::read(pos).map_err(|_| "timing")?;
        let (game, decision) = advance(m, &steps, previous, pos, &timing, &cp)?;
        check_frame(&cp, steps.len(), &game)?;
        steps.push(Step::recovered(pos, game, Some(decision), timing));
        previous = pos;
    }
    Ok(steps)
}

impl Step {
    fn recovered(
        pos: &Position,
        game: ManualMatch,
        decision: Option<Decision>,
        timing: Timing,
    ) -> Self {
        Self {
            memory: None,
            rev: pos.revision(),
            parent: pos.parent(),
            at: pos.recorded_at().and_then(|n| u64::try_from(n).ok()),
            game,
            decision,
            timing,
        }
    }
}

#[cfg(all(test, feature = "replay-audit"))]
mod audit;
