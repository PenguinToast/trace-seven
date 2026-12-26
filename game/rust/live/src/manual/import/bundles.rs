//! A recording can encode several choices in one move. Resolve every named
//! copy, account and encounter row in the original position before using the
//! ordinary native validators. Never commit the prefix of a failed bundle.
use super::{Checkpoint, ManualMatch, refs, single};
use serde_json::Value;
use trace7_archive::Error;
use trace7_rules::{
    Action, Game, Kind, Piece, Side, TriggerPlan, Uid, pay::Source, run::Choice as Run,
    runner::Choice as Runner, terms::BreakCost,
};

mod host;

const MAX_BINDINGS: usize = 64;

/// None delegates to the single-choice decoder. An empty candidate set
/// means this bundle cannot be proved against the native position.
pub(super) fn candidates(
    game: &ManualMatch,
    played: &Value,
    cp: &Checkpoint<'_>,
) -> Result<Option<Vec<ManualMatch>>, Error> {
    if let Some(choices) = host::candidates(
        game,
        played,
        cp.runtime.timing.version,
        &cp.runtime.resolution,
    )? {
        return Ok(Some(choices));
    }
    let review = if played["kind"] == "install" || played["kind"] == "play" {
        let target = cp
            .root
            .get("installs")
            .and_then(|v| v.get("programTarget"))
            .filter(|_| played["kind"] == "install" && game.trusted_game().side == Side::Runner);
        Review {
            target: target
                .map(|v| {
                    let incoming = v
                        .get("incoming")
                        .and_then(|n| n.as_str())
                        .ok_or(Error::Invalid)?;
                    let target = v
                        .get("target")
                        .and_then(|n| n.as_str())
                        .ok_or(Error::Invalid)?;
                    Ok::<_, Error>((incoming, target))
                })
                .transpose()?,
            pending: match cp.runtime.resolution.choice.choose {
                "trash-for-memory" => Pending::Program,
                "install-replacement" => Pending::Server,
                "funding-source" => Pending::Payment,
                "divide-install-discount" => Pending::Discount,
                _ => Pending::Other,
            },
        }
    } else {
        Review::default()
    };
    decode(game, played, review)
}

/// The old command omitted both optional program review and its suggested
/// replacement. The private successor retains the physical target while the
/// install is awaiting a host or a decision about memory.
#[derive(Default, Clone, Copy)]
struct Review<'a> {
    target: Option<(&'a str, &'a str)>,
    pending: Pending,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Pending {
    Program,
    Server,
    Payment,
    Discount,
    #[default]
    Other,
}

fn decode(
    game: &ManualMatch,
    played: &Value,
    review: Review<'_>,
) -> Result<Option<Vec<ManualMatch>>, Error> {
    let g = game.trusted_game();
    let one = match played["kind"].as_str().ok_or(Error::Invalid)? {
        "break" => return Ok(Some(breaks(game, played))),
        "pay" => payment(game, played),
        "discard" => discard(game, played),
        "install" | "play" if played["kind"] == "install" || review.pending == Pending::Payment => {
            // If the old engine actually stopped at payment, preserve the
            // player's choice of accounts even if today's suggestion could
            // be automatic. Never infer or debit an unrecorded split.
            let mut prepared;
            let input = if matches!(review.pending, Pending::Payment | Pending::Discount)
                && !g.manual_funding[g.side as usize]
            {
                prepared = game.clone();
                let mut manual = g.manual_funding;
                manual[g.side as usize] = true;
                prepared.set_manual_funding(manual);
                &prepared
            } else {
                game
            };
            let mut results = begin_action(input, played, &review)?;
            for result in &mut results {
                result.set_manual_funding(g.manual_funding);
            }
            return Ok(Some(results));
        }
        "select" if hand_cost(g).is_some() => pay_from_hand(game, played),
        "select"
            if played["purpose"] == "trash"
                && g.program_under_review().is_some()
                && g.side == Side::Runner =>
        {
            program_review(game, played)
        }
        "select" => return Ok(picks(game, played)),
        "order" if played["deck"] == true => return Ok(picks(game, played)),
        "order" => triggers(game, played, TriggerPlan::Order),
        "collect" => triggers(game, played, TriggerPlan::Collect),
        "archives-pass" => archives(game, played),
        "cancel-order" => {
            let mut next = game.clone();
            next.cancel_order(g.side).ok().map(|()| next)
        }
        _ => return Ok(None),
    };
    Ok(Some(one.into_iter().collect()))
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> Option<T> {
    let first = items.next()?;
    items.next().is_none().then_some(first)
}

fn handles(g: &Game, refs: &Value, pieces: &[Piece]) -> Option<Vec<String>> {
    let refs = refs.as_array()?;
    if refs.is_empty() || refs.len() > pieces.len() {
        return None;
    }
    refs.iter()
        .map(|r| unique(pieces.iter().filter(|p| refs::matches(g, r, p))).map(|p| g.handle(p)))
        .collect()
}

fn discard(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let targets = handles(g, &played["targets"], &g.player(g.side).hand)?;
    let end = played["endTurn"].as_bool()?;
    let first = game.menu(g.side).iter().position(|a| match a {
        Action::EndTurn => end,
        Action::Discard(uid) => !end && g.uid(*uid) == targets[0],
        _ => false,
    })?;
    let mut next = game.clone();
    next.apply_discards(g.side, game.revision(), first, &targets)
        .ok()?;
    Some(next)
}

fn action_indices(game: &ManualMatch, played: &Value) -> Result<Vec<usize>, Error> {
    // Resolve the same source, destination, and clicks as an individual
    // install. A removal plan replaces the *credit* quote with the actual
    // post-removal charge, checked below against the selected copies.
    let mut before;
    let ordinary = if played.get("removed").is_some() {
        before = played.clone();
        let fields = before.as_object_mut().ok_or(Error::Invalid)?;
        fields.remove("removed");
        fields.remove("credits");
        &before
    } else {
        played
    };
    Ok(single::candidates(game, ordinary))
}

fn begin_action(
    game: &ManualMatch,
    played: &Value,
    review: &Review<'_>,
) -> Result<Vec<ManualMatch>, Error> {
    let g = game.trusted_game();
    let choices = action_indices(game, played)?;
    if choices.len() > MAX_BINDINGS {
        return Err(Error::Unsupported);
    }
    let mut out = Vec::new();
    for index in choices {
        let action = &game.menu(g.side)[index];
        let mut next = game.clone();
        if played.get("removed").is_some() {
            if let Some(removed) = replacements(g, action, played)
                && next
                    .apply_install(g.side, game.revision(), index, &removed)
                    .is_ok()
            {
                out.push(next);
            }
            continue;
        }
        if let Some((incoming, target)) = review.target
            && g.runner_state.program_target.is_none()
        {
            // A suggestion only preselects a card. No program is trashed
            // until the Runner subsequently confirms the replacement plan.
            if g.program_review(action)
                .is_some_and(|offer| g.uid(offer.incoming) == incoming)
                && next
                    .apply_review(g.side, game.revision(), index, Some(target))
                    .is_ok()
                && next.game.runner_state.program_target.is_some()
            {
                out.push(next);
            }
            continue;
        }
        if next.apply(g.side, game.revision(), index).is_err() {
            continue;
        }
        // An empty trashInstalled array and an absent plan have the same
        // playback record. Preserve a real stop as well as confirmation of
        // keeping every eligible layer. An unoccupied row and a completed
        // mandatory replacement never need a second copy of the same move.
        if g.side == Side::Corp
            && next.game.phase == trace7_rules::Phase::Replace
            && let Some((uid, site, _)) = g.server_install(action)
            && next
                .game
                .replacement
                .as_ref()
                .is_some_and(|p| p.uid == uid && p.server == site)
        {
            if review.pending == Pending::Server {
                out.push(next);
                continue;
            }
            let mut kept = game.clone();
            if kept
                .apply_install(g.side, game.revision(), index, &[])
                .is_ok()
            {
                out.push(kept);
            }
            if matches!(review.pending, Pending::Payment | Pending::Discount) {
                continue;
            }
        }
        if review.pending == Pending::Program
            && next.game.program_under_review().is_none()
            && let Some(offer) = g.program_review(action)
        {
            let mut requested = game.clone();
            if requested
                .apply_review(g.side, game.revision(), index, None)
                .is_ok()
                && requested
                    .game
                    .program_under_review()
                    .is_some_and(|p| p.uid == offer.incoming)
            {
                out.push(requested);
                continue;
            }
        }
        out.push(next);
    }
    Ok(out)
}

fn replacements(g: &Game, action: &Action, played: &Value) -> Option<Vec<String>> {
    let (removed, price) = replacement_plan(g, action, played)?;
    played
        .get("credits")
        .is_none_or(|c| c == price)
        .then_some(removed)
}

fn replacement_plan(g: &Game, action: &Action, played: &Value) -> Option<(Vec<String>, i16)> {
    let (uid, site, cost) = g.server_install(action)?;
    let removed = handles(g, &played["removed"], g.installation_row(uid, site)?)?;
    let price = if g.piece(uid)?.id.card().kind == Kind::Ice {
        g.ice_price_after(site, cost, removed.len())?
    } else {
        cost
    };
    Some((removed, single::install_credits(g, uid, price, played)))
}

/// Before 4ad9ef2bd TS wrote the original server quote even when the Corp
/// replaced ice. Only the offline auditor can reinterpret that exact quote,
/// and only with a separate check of the original payment receipts.
#[cfg(any(test, feature = "replay-audit"))]
pub fn pre_removal_price(game: &ManualMatch, played: &Value) -> Option<i16> {
    if played["kind"] != "install"
        || played["actor"] != "corp"
        || !played["removed"]
            .as_array()?
            .iter()
            .all(|r| r["uid"].is_string() && r.get("server").is_none())
    {
        return None;
    }
    let candidates = action_indices(game, played).ok()?;
    let [index] = candidates.as_slice() else {
        return None;
    };
    let action = game.menu(Side::Corp).get(*index)?;
    let (_, _, full) = game.server_install(action)?;
    let (_, price) = replacement_plan(&game.game, action, played)?;
    (played["credits"] == full && full > price).then_some(price)
}

fn program_review(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let incoming = g.program_under_review()?;
    if played
        .get("source")
        .is_some_and(|r| !refs::matches(g, r, incoming))
    {
        return None;
    }
    let ids = handles(g, &played["targets"], &g.rig)?;
    let first = game
        .menu(g.side)
        .iter()
        .position(|a| matches!(a, Action::Runner(Runner::Replace(uid)) if g.uid(*uid) == ids[0]))?;
    let mut next = game.clone();
    next.apply_install(g.side, game.revision(), first, &ids)
        .ok()?;
    Some(next)
}

fn same_counter(saved: Option<&Value>, debit: Option<(&str, usize)>) -> bool {
    match (saved, debit) {
        (None, None) => true,
        (Some(v), Some((kind, n))) => v["type"] == kind && v["count"] == n,
        _ => false,
    }
}

fn same_cost(played: &Value, cost: BreakCost) -> bool {
    played.get("credits").is_none_or(|n| n == cost.credits)
        && played.get("clicks").is_none_or(|n| n == cost.clicks)
        && same_counter(played.get("breakCounter"), cost.break_counter)
        && same_counter(played.get("counterBoost"), cost.counter_boost)
}

fn break_target(
    g: &Game,
    played: &Value,
) -> Option<(Uid, Vec<usize>, Vec<trace7_rules::run::RowId>)> {
    let run = g.run.as_ref()?.displayed_encounter();
    let ice = run.ice.filter(|&ice| refs::card(g, &played["ice"], ice))?;
    let selected = played["subroutines"].as_array()?;
    // TS records row positions. Bind them to the verified encounter here.
    // A later grant, removal or payment prompt will keep the native row IDs.
    let subs = selected
        .iter()
        .map(|n| usize::try_from(n.as_u64()?).ok())
        .collect::<Option<Vec<_>>>()?;
    let rows = subs
        .iter()
        .map(|&i| run.row_id(i))
        .collect::<Option<Vec<_>>>()?;
    Some((ice, subs, rows))
}

fn breaks(game: &ManualMatch, played: &Value) -> Vec<ManualMatch> {
    let g = game.trusted_game();
    let Some((ice, subs, rows)) = break_target(g, played) else {
        return vec![];
    };
    let handles = rows
        .iter()
        .map(|&row| g.row_handle(row))
        .collect::<Vec<_>>();
    let breaker = |source: Uid| {
        played
            .get("breaker")
            .is_none_or(|r| refs::card(g, r, source))
    };
    let mut full_offers = Vec::new();
    let mut batches = Vec::new();
    for (i, action) in game.menu(g.side).iter().enumerate() {
        let terms = g.action_terms(action);
        if let Some(full) = terms.full_break {
            if full.ice == ice
                && full.rows == rows
                && breaker(full.source)
                && same_cost(played, full.cost)
            {
                full_offers.push((i, full));
            }
        } else if let Some(quote) = terms.breaks
            && quote.ice == Some(ice)
            && breaker(quote.source)
            && let Some(cost) = quote.cost(&subs)
            && same_cost(played, cost)
        {
            batches.push((i, action, quote.source, cost));
        }
        if full_offers.len() + batches.len() > MAX_BINDINGS {
            return vec![];
        }
    }
    // TS uses one planned break for the full shortcut and a manual selection
    // of all live rows. Both serialize identically. Only collapse the exact
    // underlying activation on this ice with the same rows and total cost.
    let mut candidates = Vec::new();
    for (i, full) in full_offers {
        let mut next = game.clone();
        if next.apply(g.side, game.revision(), i).is_ok() {
            batches.retain(|&(_, action, source, cost)| {
                action != full.activation() || source != full.source || cost != full.cost
            });
            candidates.push(next);
        }
    }
    let target = g.uid(ice);
    for (i, ..) in batches {
        let mut next = game.clone();
        if next
            .apply_break(g.side, game.revision(), i, &target, &handles)
            .is_ok()
        {
            candidates.push(next);
        }
    }
    candidates
}

/// Some old plans used a printed activation even when an alternate
/// made the current shortcut cheaper. An offline witness can use the
/// still-legal manual actions. Never substitute the shortcut, and never
/// synthesize a funding answer. The caller requires the original ledger.
#[cfg(any(test, feature = "replay-audit"))]
pub(super) fn printed_break(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    use trace7_rules::run::Window;
    let g = game.trusted_game();
    let (ice, subs, rows) = break_target(g, played)?;
    played["breaker"]["uid"].as_str()?;
    played["ice"]["uid"].as_str()?;
    played["credits"].as_u64()?;
    let source = unique(
        g.rig
            .iter()
            .filter(|p| refs::matches(g, &played["breaker"], p)),
    )?;
    let uid = source.uid;
    g.preferred_break(source)?;
    let run = g.run.as_ref()?;
    if rows.is_empty()
        || subs.iter().enumerate().any(|(i, n)| {
            subs[..i].contains(n) || run.subs.get(*n).is_none_or(|s| s.broken || s.fired)
        })
    {
        return None;
    }
    let mut result = game.clone();
    let mut total = 0i16;
    let mut remaining = MAX_BINDINGS;
    let mut play = |m: &mut ManualMatch, i| {
        remaining = remaining.checked_sub(1)?;
        let revision = m.revision();
        if revision == game.revision() {
            m.apply(Side::Runner, revision, i).ok()
        } else {
            m.apply_planned(Side::Runner, revision, i).ok()
        }
    };
    // A manual pump is necessary only until this exact paid activation
    // becomes legal. Re-read costs and target identity after every use.
    loop {
        let r = result.trusted_game().run.as_ref()?;
        if r.ice != Some(ice) || r.phase != Window::EncounterIce {
            return None;
        }
        let menu = result.menu(Side::Runner);
        if let Some((i, price)) = unique(menu.iter().enumerate().filter_map(|(i, a)| match a {
            Action::Encounter(Run::Break { uid: u, cost, .. }) if *u == uid => Some((i, *cost)),
            _ => None,
        })) {
            total = total.checked_add(price)?;
            if !same_cost(
                played,
                BreakCost {
                    credits: total,
                    clicks: 0,
                    break_counter: None,
                    counter_boost: None,
                },
            ) {
                return None;
            }
            play(&mut result, i)?;
            break;
        }
        let (i, price) = unique(menu.iter().enumerate().filter_map(|(i, a)| match a {
            Action::Encounter(Run::Pump {
                uid: u,
                cost,
                amount,
            }) if *u == uid && *cost > 0 && *amount > 0 => Some((i, *cost)),
            _ => None,
        }))?;
        total = total.checked_add(price)?;
        play(&mut result, i)?;
    }
    for id in rows {
        let r = result.trusted_game().run.as_ref()?;
        let index = r.row_index(id)?;
        if r.ice != Some(ice) {
            return None;
        }
        if r.phase == Window::Break && r.focus == Some(uid) {
            let i = result
                .menu(Side::Runner)
                .iter()
                .position(|a| *a == Action::Encounter(Run::Sub(index)))?;
            play(&mut result, i)?;
        } else if !r.subs[index].broken || r.subs[index].by != Some(uid) {
            return None;
        }
    }
    if result
        .trusted_game()
        .run
        .as_ref()
        .is_some_and(|r| r.ice == Some(ice) && r.phase == Window::Break && r.focus == Some(uid))
        && let Some(i) = result
            .menu(Side::Runner)
            .iter()
            .position(|a| *a == Action::Encounter(Run::Done))
    {
        play(&mut result, i)?;
    }
    Some(result)
}

/// Access and approach costs stage a selection on the run. Retain the
/// physical source and existing picks across a partial answer, including
/// a set-aside access outside a run.
fn hand_cost(g: &Game) -> Option<(Uid, u8, &[Uid])> {
    use crate::manual::cards::selection::Aside;
    use trace7_rules::{Effect, Phase, run::Window};
    if g.side == Side::Runner
        && g.phase == Phase::Choice
        && let Some((count, picked)) = g.aside_grip()
    {
        let prompt = g.prompt?;
        return matches!(prompt.effect, Effect::Aside(Aside::Grip)).then_some((
            prompt.source,
            count,
            picked,
        ));
    }
    let run = g.run.as_ref()?;
    let (count, picked) = match (g.phase, g.side, &run.phase) {
        (Phase::Run, Side::Corp, Window::CostCards) => run.cost_cards_progress()?,
        (Phase::Run, Side::Runner, Window::GripCost) => run.grip_progress()?,
        _ => return None,
    };
    Some((run.focus?, count, picked))
}

fn pay_from_hand(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let (source, count, picked) = hand_cost(g)?;
    let targets = played["targets"].as_array()?;
    if played["actor"] != g.side.name()
        || played["purpose"] != "trash"
        || !refs::card(g, &played["source"], source)
        || targets.is_empty()
        || targets.len() > usize::from(count).checked_sub(picked.len())?
    {
        return None;
    }
    // Resolve every target in the original offer. Never carry a bad tail
    // into another selection opened by a cost or access reaction.
    let mut selected = picked.to_vec();
    for target in targets {
        let piece = unique(
            g.player(g.side)
                .hand
                .iter()
                .filter(|p| refs::matches(g, target, p)),
        )?;
        if selected.contains(&piece.uid) || !game.menu(g.side).contains(&Action::Select(piece.uid))
        {
            return None;
        }
        selected.push(piece.uid);
    }
    let mut next = game.clone();
    for i in picked.len()..selected.len() {
        if next.game.side != g.side || hand_cost(&next.game)? != (source, count, &selected[..i]) {
            return None;
        }
        let index = next
            .menu(g.side)
            .iter()
            .position(|a| *a == Action::Select(selected[i]))?;
        // Don't let Smart consume the next explicitly recorded answer.
        next.game.manual_windows[g.side as usize] =
            i + 1 < selected.len() || g.manual_windows[g.side as usize];
        if i == picked.len() {
            next.apply(g.side, next.revision(), index).ok()?;
        } else {
            next.apply_planned(g.side, next.revision(), index).ok()?;
        }
    }
    Some(next)
}

fn picks(game: &ManualMatch, played: &Value) -> Option<Vec<ManualMatch>> {
    let g = game.trusted_game();
    let targets = played["targets"].as_array()?;
    let ordering = played["kind"] == "order";
    // TS choosePrints offers designs, not physical cards. Enforce the
    // same source and role for one name and for a grouped opening.
    if let Some(prompt) = g.prompt
        && prompt.effect
            == trace7_rules::Effect::RunnerPile(
                trace7_rules::cards::selection::RunnerPile::CreateEvents,
            )
        && (played.get("purpose").is_some()
            || played
                .get("source")
                .is_some_and(|r| !refs::card(g, r, prompt.source)))
    {
        return Some(vec![]);
    }
    let Some(left) = g.picks_remaining() else {
        if ordering {
            return Some(vec![]);
        }
        return (targets.len() > 1).then(|| names(game, played).into_iter().collect());
    };
    if targets.is_empty() || targets.len() > left || (ordering && targets.len() != left) {
        return Some(vec![]);
    }
    if !ordering && targets.len() == 1 && left == 1 {
        return None;
    }
    // Opposing deck orders only record prints. Keep the possible bindings
    // to distinct copies until the private checkpoint establishes their
    // actual order. Bound incomplete permutations before cloning any game.
    let mut groups = vec![Vec::new()];
    let mut out = Vec::new();
    for target in targets {
        let choices = single::select(game, played, target);
        // A TS select of one card could also have been a staged pick.
        if !ordering && targets.len() == 1 {
            if choices.len() > MAX_BINDINGS / 2 {
                return Some(vec![]);
            }
            for &i in &choices {
                let mut next = game.clone();
                if next.apply(g.side, game.revision(), i).is_ok() {
                    out.push(next);
                }
            }
        }
        let mut expanded = Vec::new();
        for i in choices {
            let Action::Select(uid) = game.menu(g.side)[i] else {
                continue;
            };
            for group in &groups {
                if !group.contains(&uid) {
                    if expanded.len() + out.len() >= MAX_BINDINGS {
                        return Some(vec![]);
                    }
                    let mut next = group.clone();
                    next.push(uid);
                    expanded.push(next);
                }
            }
        }
        if expanded.is_empty() {
            return Some(out);
        }
        groups = expanded;
    }
    for picks in groups {
        let mut next = game.clone();
        if next.apply_picks(g.side, game.revision(), picks).is_ok() {
            out.push(next);
        }
    }
    Some(out)
}

fn names(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    // Ordered names designate prints, never a current copy of that print.
    let picks = played["targets"]
        .as_array()?
        .iter()
        .map(|r| {
            unique(
                game.menu(g.side)
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| match a {
                        Action::Name(id) if refs::print(r, *id) => Some(i),
                        _ => None,
                    }),
            )
        })
        .collect::<Option<Vec<_>>>()?;
    let mut next = game.clone();
    next.apply_order(g.side, game.revision(), &picks, TriggerPlan::Collect)
        .ok()?;
    Some(next)
}

fn triggers(game: &ManualMatch, played: &Value, plan: TriggerPlan) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let mut selected = Vec::new();
    let mut credits = 0i64;
    for target in played["targets"].as_array()? {
        let (index, source) = unique(game.menu(g.side).iter().enumerate().filter_map(|(i, a)| {
            let uid = g.ordered_source(a)?;
            let source = g.piece(uid)?;
            refs::matches(g, target, source).then_some((i, source))
        }))?;
        selected.push(index);
        if plan == TriggerPlan::Collect {
            credits += i64::from(
                g.order_quote(source, trace7_rules::cards::Event::TurnStarted)?
                    .income?,
            );
        }
    }
    if plan == TriggerPlan::Collect && played["credits"] != credits {
        return None;
    }
    let mut next = game.clone();
    next.apply_order(g.side, game.revision(), &selected, plan)
        .ok()?;
    Some(next)
}

fn archives(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let mut selected = Vec::new();
    for tool in played["tools"].as_array()? {
        selected.push(unique(game.menu(g.side).iter().enumerate().filter_map(
            |(i, a)| match a {
                Action::Encounter(Run::SkipFaceup(uid)) if refs::card(g, tool, *uid) => Some(i),
                _ => None,
            },
        ))?);
    }
    if let Some(targets) = played.get("targets") {
        for target in targets.as_array()? {
            selected.push(unique(game.menu(g.side).iter().enumerate().filter_map(
                |(i, a)| match a {
                    Action::Encounter(Run::Archives(uid)) if refs::card(g, target, *uid) => Some(i),
                    _ => None,
                },
            ))?);
        }
    }
    let mut next = game.clone();
    next.apply_order(g.side, game.revision(), &selected, TriggerPlan::Collect)
        .ok()?;
    Some(next)
}

pub(super) fn payment(game: &ManualMatch, played: &Value) -> Option<ManualMatch> {
    let g = game.trusted_game();
    let pending = g.funding.as_ref()?;
    let accounts = pending.sources.get(pending.assigned.len()..)?;
    let amount = |part: &Value| i16::try_from(part["credits"].as_u64()?).ok();
    let rest = match played.get("remaining") {
        Some(list) => list.as_array()?.as_slice(),
        None => &[],
    };
    if !rest.is_empty() && rest.len() + 1 != accounts.len() {
        return None;
    }
    let mut parts = Vec::new();
    for (index, part) in std::iter::once(played).chain(rest).enumerate() {
        let kind = part["account"].as_str()?;
        let account =
            unique(
                accounts
                    .iter()
                    .filter(|a| match (a.source, kind, part.get("source")) {
                        (Source::Pool, "pool", None) | (Source::Run, "run", None) => true,
                        (Source::Card(uid), "card", Some(source)) => refs::card(g, source, uid),
                        _ => false,
                    }),
            )?;
        // TS orderedFundingPlan normalized the user's arbitrary presentation
        // order into the bill's sequence before writing PlaybackMove. Never
        // move the recorded first answer to a different active account.
        if account.source != accounts.get(index)?.source {
            return None;
        }
        parts.push((account.name(g), amount(part)?));
    }
    let first = parts.first()?.1;
    let choices = if rest.is_empty() {
        vec![first]
    } else {
        pending.plan(g, first, &parts).ok()?.decisions
    };
    let mut next = game.clone();
    for (ordinal, amount) in choices.into_iter().enumerate() {
        let index = next
            .menu(g.side)
            .iter()
            .position(|a| *a == Action::Funding(amount))?;
        if ordinal == 0 {
            next.apply(g.side, next.revision(), index).ok()?;
        } else {
            next.apply_automatic(g.side, next.revision(), index).ok()?;
        }
    }
    Some(next)
}

/// TS records individual memory picks and keeping the rig as "replace",
/// but a complete removal plan as "trash". Both require the same review.
/// The follow-up identifies the question only. Never use its answer or
/// removal targets to commit the install on this step.
#[cfg(any(test, feature = "replay-audit"))]
pub fn program_review_source(following: &Value) -> Option<&Value> {
    let review = matches!(
        (following["kind"].as_str(), following["purpose"].as_str()),
        (Some("choice" | "select"), Some("replace")) | (Some("select"), Some("trash"))
    );
    (review && following["actor"] == "runner").then(|| &following["source"])
}

#[cfg(any(test, feature = "replay-audit"))]
fn playback_pending(
    played: &Value,
    following: &Value,
    prior_handle: impl Fn(&str) -> Option<String>,
) -> Pending {
    if following["kind"] == "pay" {
        return Pending::Payment;
    }
    if played["actor"] == "runner"
        && played["kind"] == "install"
        && let Some(source) = program_review_source(following)
        && let Some(id) = played["card"]["id"].as_str()
        && source["id"] == id
        && let Some(handle) = source["uid"].as_str().and_then(prior_handle)
        && played["card"]["uid"] == handle
    {
        return Pending::Program;
    }
    Pending::Other
}

/// Offline diagnostics only. Compaction drops private pending instructions.
/// Never use a playback description to authorize a live transition.
#[cfg(feature = "replay-audit")]
pub fn playback_candidates(
    game: &ManualMatch,
    played: &Value,
    following: &Value,
    position: &trace7_archive::Position,
    prior_handle: impl Fn(&str) -> Option<String>,
) -> Vec<ManualMatch> {
    let pending = playback_pending(played, following, &prior_handle);
    let apply = |start: &ManualMatch| playback(start, played, pending);
    // The next command establishes whether a split was still open. Its
    // answer and the next position's receipts must never cross this boundary.
    super::funding::recorded_payments(
        game,
        played,
        position,
        pending == Pending::Payment,
        prior_handle,
        apply,
    )
    .unwrap_or_default()
}

#[cfg(feature = "replay-audit")]
fn playback(game: &ManualMatch, played: &Value, pending: Pending) -> Vec<ManualMatch> {
    match decode(
        game,
        played,
        Review {
            pending,
            target: None,
        },
    ) {
        Ok(Some(paths)) => return paths,
        Err(_) => return Vec::new(),
        Ok(None) => {}
    }
    let actor = game.game.side;
    single::candidates(game, played)
        .into_iter()
        .filter_map(|index| {
            let mut next = game.clone();
            next.apply(actor, game.revision(), index).ok()?;
            Some(next)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::tests::starter;
    use serde_json::json;
    use trace7_rules::Phase;

    fn candidates(game: &ManualMatch, played: &Value) -> Result<Option<Vec<ManualMatch>>, Error> {
        decode(game, played, Review::default())
    }

    #[test]
    fn a_waived_install_replays_its_old_selection_or_its_zero_charge() {
        use trace7_rules::{
            Effect, Server,
            Side::Corp,
            cards::{CorpEffect, Orders, Origin},
            id,
        };
        let mut game = starter("waived-install");
        let g = &mut game.game;
        g.side = Corp;
        g.active = Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 2;
        g.corp.credits = 0;
        let mut operation = g.corp.hand.pop().unwrap();
        operation.id = id("priority_construction").unwrap();
        let source = operation.uid;
        g.corp.resolving.push(operation);
        g.corp.hand[0].id = id("ice_wall").unwrap();
        let incoming = g.corp.hand[0].uid;
        let mut remote = Server::new("remote1".into());
        for _ in 0..2 {
            let mut old = g.corp.deck.pop().unwrap();
            old.id = id("palisade").unwrap();
            remote.ice.push(old);
        }
        let guard = json!({"id":"palisade","uid":g.handle(&remote.ice[0])});
        g.servers.push(remote);
        g.next_remote = 2;
        g.ask(
            Corp,
            Corp,
            source,
            Effect::Corp(CorpEffect::Orders(Orders::InstallFrom(Origin::Hand))),
        )
        .unwrap();
        game.menu = g.apply_and_offer(Action::Select(incoming)).unwrap();
        game.revision = g.generation;
        let mut played = json!({"actor":"corp","kind":"install","server":"remote1",
            "card":{"id":"ice_wall","uid":g.uid(incoming)}});
        for (removed, legacy) in [(false, 2), (true, 1)] {
            if removed {
                played["removed"] = json!([guard]);
            }
            for price in [0, legacy, 3] {
                played["credits"] = price.into();
                let paths = candidates(&game, &played).unwrap().unwrap();
                if price == 3 {
                    assert!(paths.is_empty());
                    continue;
                }
                let kept = paths.iter().find(|m| m.game.replacement.is_none()).unwrap();
                let row = &kept.game.server("remote1").unwrap().ice;
                assert_eq!(row.len(), if removed { 2 } else { 3 });
                assert_eq!(row.last().unwrap().uid, incoming);
                assert_eq!(kept.game.corp.credits, 0);
            }
        }
    }

    #[test]
    fn an_absent_removal_list_can_keep_the_server_or_wait_for_confirmation() {
        use trace7_rules::id;
        let mut game = starter("saved-corp-review");
        let g = &mut game.game;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        g.corp.credits = 2;
        g.corp.hand[0].id = id("whitespace").unwrap();
        let incoming = g.corp.hand[0].uid;
        let mut old = g.corp.deck.pop().unwrap();
        old.id = id("palisade").unwrap();
        let old_ref = json!({"id":"palisade","uid":g.handle(&old)});
        g.server_mut("hq").unwrap().ice.push(old);
        game.menu = g.actions();
        let mut saved = json!({"actor":"corp","kind":"install","server":"hq","credits":1,
            "card":{"id":"whitespace","uid":g.uid(incoming)}});
        let possible = candidates(&game, &saved).unwrap().unwrap();
        assert_eq!(possible.len(), 2);
        let keep = possible
            .iter()
            .find(|m| m.game.replacement.is_none())
            .unwrap();
        assert_eq!(keep.game.server("hq").unwrap().ice[1].uid, incoming);
        assert_eq!(keep.game.corp.credits, 1);
        let stop = decode(
            &game,
            &saved,
            Review {
                pending: Pending::Server,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(stop.len(), 1);
        assert_eq!(stop[0].game.replacement.as_ref().unwrap().uid, incoming);
        assert_eq!(stop[0].game.corp.credits, 2);

        // The empty plan may also have stopped at another decision before
        // changing the board. Preserve the payment window and debit it once.
        let mut funded = game.clone();
        funded.set_manual_funding([false; 2]);
        let mut root = funded.game.corp.deck.pop().unwrap();
        root.id = id("the_root").unwrap();
        root.rezzed = true;
        root.credits = 3;
        let bank = root.uid;
        let account = json!({"id":"the_root","uid":funded.game.handle(&root)});
        funded.game.servers.push(trace7_rules::Server {
            id: "remote1".into(),
            root: vec![root],
            ice: vec![],
        });
        funded.game.next_remote = 2;
        funded.menu = funded.game.actions();
        let waiting = decode(
            &funded,
            &saved,
            Review {
                pending: Pending::Payment,
                ..Default::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(waiting.len(), 1);
        assert!(waiting[0].game.funding.is_some());
        assert_eq!(waiting[0].game.manual_funding, [false; 2]);
        assert_eq!(waiting[0].game.piece(bank).unwrap().credits, 3);
        let payment = json!({"actor":"corp","kind":"pay","account":"card","credits":1,
            "source":account,"remaining":[{"account":"pool","credits":0}]});
        let settled = candidates(&waiting[0], &payment).unwrap().unwrap();
        assert_eq!(settled.len(), 1);
        assert_eq!(settled[0].game.piece(bank).unwrap().credits, 2);
        assert_eq!(settled[0].game.corp.credits, 2);
        assert_eq!(settled[0].game.server("hq").unwrap().ice[1].uid, incoming);
        assert!(
            candidates(&settled[0], &payment)
                .unwrap()
                .unwrap()
                .is_empty()
        );

        saved["removed"] = json!([old_ref]);
        assert!(candidates(&game, &saved).unwrap().unwrap().is_empty());
        // Only the audit reader can recognize the old full quote. A price
        // other than the original or the adjusted amount remains invalid.
        assert_eq!(pre_removal_price(&game, &saved), Some(0));
        saved["credits"] = 2.into();
        assert_eq!(pre_removal_price(&game, &saved), None);
        saved["credits"] = 0.into();
        assert_eq!(pre_removal_price(&game, &saved), None);
        let removed = candidates(&game, &saved).unwrap().unwrap();
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].game.server("hq").unwrap().ice[0].uid, incoming);
        assert_eq!(removed[0].game.corp.credits, 2);
        let mut stale = saved.clone();
        stale["clicks"] = 2.into();
        assert!(candidates(&game, &stale).unwrap().unwrap().is_empty());
        saved["removed"][0]["uid"] = "stale".into();
        assert!(candidates(&game, &saved).unwrap().unwrap().is_empty());
        saved["credits"] = 1.into();
        assert_eq!(pre_removal_price(&game, &saved), None);
        saved["removed"][0] = json!({"id":"palisade"});
        assert_eq!(pre_removal_price(&game, &saved), None);
        assert_eq!(game.game.corp.clicks, 3);
    }

    #[test]
    fn the_private_program_target_only_preselects_a_current_replacement() {
        use trace7_rules::id;
        let mut game = starter("saved-memory-review");
        game.set_priority([false; 2], false, false);
        let g = &mut game.game;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        let mut old = g.runner.deck.pop().unwrap();
        old.id = id("buzzsaw").unwrap();
        old.faceup = true;
        let old_uid = old.uid;
        g.rig.push(old);
        g.runner.hand[0].id = id("cleaver").unwrap();
        let incoming = g.runner.hand[0].uid;
        let target = g.uid(old_uid);
        let handle = g.uid(incoming);
        let saved = json!({"actor":"runner","kind":"install","credits":3,
            "card":{"id":"cleaver","uid":handle}});
        game.menu = g.actions();
        let review = |target| {
            decode(
                &game,
                &saved,
                Review {
                    target,
                    pending: Pending::Program,
                },
            )
            .unwrap()
            .unwrap()
        };
        assert!(review(Some(("unknown", &target))).is_empty());
        assert!(review(Some((&handle, "stale"))).is_empty());
        for intent in [None, Some((handle.as_str(), target.as_str()))] {
            let imports = review(intent);
            assert_eq!(imports.len(), 1);
            let g = &imports[0].game;
            assert_eq!(g.program_under_review().unwrap().uid, incoming);
            assert_eq!(
                g.runner_state.program_target,
                intent.map(|_| (incoming, old_uid))
            );
            assert_eq!(g.rig[0].uid, old_uid);
            assert_eq!(g.runner.credits, 5);
        }
        let prior = |key: &str| match key {
            "incoming" => Some(handle.clone()),
            "different" => Some(target.clone()),
            _ => None,
        };
        for (kind, purpose) in [
            ("select", "trash"),
            ("select", "replace"),
            ("choice", "replace"),
        ] {
            let mut answer = json!({"kind":kind, "actor":"runner", "purpose":purpose,
                "source":{"id":"cleaver","uid":"incoming"}});
            assert!(playback_pending(&saved, &answer, prior) == Pending::Program);
            answer["source"]["uid"] = "different".into();
            assert!(playback_pending(&saved, &answer, prior) == Pending::Other);
        }
        // An empty plan has an explicit decline. Preserve both steps and
        // take payment on that answer, even though there is enough MU.
        let mut resumed = review(None).pop().unwrap();
        let keep = json!({"kind":"choice", "actor":"runner", "purpose":"replace",
            "source":{"id":"cleaver","uid":handle}, "mode":"decline"});
        let picks = single::candidates(&resumed, &keep);
        assert_eq!(picks.len(), 1);
        resumed
            .apply(Side::Runner, resumed.revision(), picks[0])
            .unwrap();
        assert_eq!(resumed.game.runner.credits, 2);
        assert!(resumed.game.rig.iter().any(|p| p.uid == incoming));
        assert!(resumed.game.rig.iter().any(|p| p.uid == old_uid));
    }

    #[test]
    fn grouped_access_cost_preserves_grip_order_and_resumes_only_the_unpaid_tail() {
        const SEED: &str = "grip-payment";
        let mut game = starter(SEED);
        game.set_priority([true; 2], false, false);
        let g = &mut game.game;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        let mut tool = g.runner.deck.pop().unwrap();
        tool.id = trace7_rules::id("carnivore").unwrap();
        tool.faceup = true;
        let source = json!({"id":"carnivore","uid":g.handle(&tool)});
        let cost = Action::Encounter(Run::TrashWithGrip {
            uid: tool.uid,
            count: 2,
        });
        g.rig.push(tool);
        g.runner.hand.truncate(2);
        g.runner.hand[1].id = g.runner.hand[0].id;
        g.corp.deck[0].id = trace7_rules::id("hedge_fund").unwrap();
        let target = g.corp.deck[0].uid;
        let [first, last] = [1, 0].map(|i| g.runner.hand[i].uid);
        let [a, b] = [1, 0]
            .map(|i| json!({"id":g.runner.hand[i].id.name(),"uid":g.handle(&g.runner.hand[i])}));
        game.menu = g.actions();
        for _ in 0..24 {
            let actor = game.game.side;
            let menu = game.menu(actor);
            if let Some(index) = menu.iter().position(|a| *a == cost) {
                game.apply(actor, game.revision(), index).unwrap();
                break;
            }
            let index = menu
                .iter()
                .position(|a| matches!(a,Action::Run(s) if s=="rd"))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(actor, game.revision(), index).unwrap();
        }
        let pick = |m: &ManualMatch, src: &Value, targets: Value| {
            candidates(
                m,
                &json!({"kind":"select","actor":"runner","purpose":"trash",
                "source":src,"targets":targets}),
            )
            .unwrap()
            .unwrap()
        };
        assert!(pick(&game, &source, json!([a, a])).is_empty());
        assert!(
            pick(
                &game,
                &json!({"id":"carnivore","uid":"other"}),
                json!([a, b])
            )
            .is_empty()
        );
        assert_eq!(game.game.runner.hand.len(), 2);
        let prefix = pick(&game, &source, json!([a])).pop().unwrap();
        assert!(prefix.game.runner.discard.is_empty());
        assert_eq!(hand_cost(&prefix.game).unwrap().2, &[first]);
        #[cfg(feature = "checkpoint")]
        let prefix = {
            let binding = crate::manual::Binding {
                key: &[31; 32],
                id: SEED,
                seed: SEED,
                formats: ["starter"; 2],
                step: prefix.revision() as u32,
            };
            let (_, frame) = binding.save_step(&prefix, &(), None).unwrap();
            let (restored, ()) = binding.resume_step(&frame).unwrap();
            restored
        };
        assert!(pick(&prefix, &source, json!([a])).is_empty());
        let staged = pick(&prefix, &source, json!([b])).pop().unwrap();
        game.set_priority([false; 2], false, false);
        let grouped = pick(&game, &source, json!([a, b])).pop().unwrap();
        assert_eq!(grouped.game.manual_windows, [false; 2]);
        for completed in [&grouped, &staged] {
            let game = &completed.game;
            assert!(game.runner.hand.is_empty());
            assert_eq!(
                game.runner
                    .discard
                    .iter()
                    .map(|p| p.uid)
                    .collect::<Vec<_>>(),
                [first, last]
            );
            assert!(game.corp.discard.iter().any(|p| p.uid == target));
        }
    }

    #[test]
    fn a_grouped_approach_payment_trashes_just_the_two_committed_copies() {
        let mut game = starter("approach-payment");
        game.set_priority([true; 2], false, false);
        let g = &mut game.game;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.corp.credits = 3;
        let mut upgrade = g.corp.deck.pop().unwrap();
        upgrade.id = trace7_rules::id("anoetic_void").unwrap();
        upgrade.rezzed = true;
        let source = json!({"id":upgrade.id.name(),"uid":g.handle(&upgrade)});
        g.server_mut("hq").unwrap().root.push(upgrade);
        g.corp.hand.truncate(2);
        g.corp.hand[1].id = g.corp.hand[0].id;
        let targets = [1, 0].map(|i| {
            let p = &g.corp.hand[i];
            json!({"id":p.id.name(),"uid":g.handle(p)})
        });
        game.menu = g.actions();
        for _ in 0..24 {
            let actor = game.game.side;
            let menu = game.menu(actor);
            if let Some(index) = menu.iter().position(|a| *a == Action::Answer(true)) {
                game.apply(actor, game.revision(), index).unwrap();
                break;
            }
            let index = menu
                .iter()
                .position(|a| matches!(a, Action::Run(s) if s == "hq"))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(actor, game.revision(), index).unwrap();
        }
        assert_eq!(game.game.corp.credits, 1);
        game.set_priority([false; 2], false, false);
        let pay = |targets: Value| {
            candidates(
                &game,
                &json!({"kind":"select", "actor":"corp", "purpose":"trash",
                "source":source, "targets":targets}),
            )
            .unwrap()
            .unwrap()
        };
        assert!(pay(json!([targets[0], targets[0]])).is_empty());
        let done = pay(json!(targets)).pop().unwrap();
        assert_eq!(done.game.corp.credits, 1);
        assert!(done.game.run.is_none());
        assert!(done.game.corp.hand.is_empty());
        assert_eq!(done.game.corp.discard.len(), 2);
        assert_eq!(game.game.corp.hand.len(), 2);
    }

    #[test]
    fn a_corp_deck_order_keeps_its_post_order_draw_decision() {
        use trace7_rules::{
            Effect,
            cards::{CorpEffect, Orders},
        };
        let mut game = starter("prior-corp-deck-order");
        let g = &mut game.game;
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        let mut asset = g.corp.deck.pop().unwrap();
        asset.id = trace7_rules::id("federal_fundraising").unwrap();
        asset.rezzed = true;
        let source = asset.uid;
        g.servers.push(trace7_rules::Server {
            id: "remote1".into(),
            root: vec![asset],
            ice: vec![],
        });
        g.next_remote = 2;
        for (card, id) in g
            .corp
            .deck
            .iter_mut()
            .zip(["hedge_fund", "whitespace", "spin_doctor"])
        {
            card.id = trace7_rules::id(id).unwrap();
        }
        g.ask(
            Side::Corp,
            Side::Corp,
            source,
            Effect::Corp(CorpEffect::Orders(Orders::Arrange(3))),
        )
        .unwrap();
        game.menu = g.actions();
        game.menu.reverse();
        let targets = [2, 0, 1].map(|i| json!({"id":g.corp.deck[i].id.name()}));
        let expected = [2, 0, 1, 3].map(|i| g.corp.deck[i].uid);
        let order = |targets: Value| {
            candidates(
                &game,
                &json!({"kind":"order","actor":"corp","deck":true,
                "targets":targets}),
            )
            .unwrap()
            .unwrap()
        };
        assert!(order(json!([targets[0], targets[1], targets[0]])).is_empty());
        assert!(order(json!([targets[0], targets[1]])).is_empty());
        let mut completed = order(json!(targets));
        assert_eq!(completed.len(), 1);
        let after = completed.pop().unwrap();
        assert_eq!(
            expected,
            std::array::from_fn(|i| after.game.corp.deck[i].uid)
        );
        assert!(matches!(
            after.game.prompt.unwrap().effect,
            Effect::Corp(CorpEffect::Orders(Orders::DrawIfBare(true)))
        ));
    }

    #[test]
    fn a_private_print_supply_checks_the_host_before_creating_any_cards() {
        let deck = |identity: &str, print: &str| trace7_rules::Deck {
            identity: identity.parse().unwrap(),
            copies: vec![print.parse().unwrap(); 12],
            format: "history:reboot-new_normal:".into(),
        };
        let game = ManualMatch::opened(
            Game::new(
                "opening-host",
                [
                    deck("the_syndicate_profit_over_principle", "hedge_fund"),
                    deck("reboot_mako_shuusei_black_sheep", "sure_gamble"),
                ],
            )
            .unwrap(),
        );
        let g = game.trusted_game();
        let host = &g.runner.identity;
        let names = game
            .menu(Side::Runner)
            .iter()
            .filter_map(|a| match a {
                Action::Name(print) => Some(json!({"id":print.name()})),
                _ => None,
            })
            .take(5)
            .collect::<Vec<_>>();
        let played = json!({
            "actor":"runner", "kind":"select", "targets":names,
            "source":{"id":host.id.name(), "uid":g.handle(host)}
        });
        let imported = candidates(&game, &played).unwrap().unwrap();
        assert_eq!(imported.len(), 1);
        let held = &imported[0].game.hosted;
        assert_eq!(held.len(), 5);
        for (i, card) in held.iter().enumerate() {
            assert_eq!(card.host, Some(host.uid));
            assert_eq!(card.id.name(), names[i]["id"].as_str().unwrap());
            assert!(!card.faceup);
        }
        for n in [1, 5] {
            let mut wrong = played.clone();
            wrong["targets"].as_array_mut().unwrap().truncate(n);
            wrong["source"]["uid"] = g.handle(&g.corp.identity).into();
            assert!(candidates(&game, &wrong).unwrap().unwrap().is_empty());
            wrong["source"] = played["source"].clone();
            wrong["purpose"] = "trash".into();
            assert!(candidates(&game, &wrong).unwrap().unwrap().is_empty());
        }
        assert!(g.hosted.is_empty());
    }

    #[test]
    fn a_print_only_deck_order_leaves_duplicate_copies_for_checkpoint_verification() {
        let mut game = starter("import-private-order");
        let g = &mut game.game;
        g.active = Side::Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.corp.deck[1].id = g.corp.deck[0].id;
        let source = g.runner.identity.uid;
        g.ask(
            Side::Runner,
            Side::Runner,
            source,
            trace7_rules::Effect::OrderRd {
                side: Side::Runner,
                count: 2,
            },
        )
        .unwrap();
        game.menu = g.actions();
        let copies = [g.corp.deck[0].uid, g.corp.deck[1].uid];
        let card = json!({"id":g.corp.deck[0].id.name()});
        game.begin_recording();
        let order = |first: Value| {
            candidates(
                &game,
                &json!({
                    "kind":"order","actor":"runner","deck":true,
                    "targets":[first,card]
                }),
            )
            .unwrap()
            .unwrap()
        };
        let outcomes = order(card.clone());
        let mut actual = outcomes
            .iter()
            .map(|m| m.game.corp.deck[0].uid)
            .collect::<Vec<_>>();
        actual.sort_unstable();
        let mut expected = copies;
        expected.sort_unstable();
        assert_eq!(actual, expected);
        assert!(order(json!({"id":card["id"],"uid":"invented"})).is_empty());
        assert_eq!(game.game.corp.deck[0].uid, copies[0]);
    }

    #[test]
    fn break_import_binds_the_encounter_row_and_the_exact_counter_price() {
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"prior-encounter","side":"runner","clicks":3,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                    "hand":["hedge_fund"],"deck":["offworld_office"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                      "hand":["sure_gamble"],"deck":["creative_commission"]},
            "rig":[],
            "servers":[{"id":"rd","root":[],"ice":[{"id":"ansel_2_0","rezzed":true,
                "hosted":[{"id":"botulus","counters":{"virus":1}}]}]}]
        }))
        .unwrap();
        for _ in 0..24 {
            let g = game.trusted_game();
            let actor = g.side;
            if actor == Side::Runner && g.phase_name() == "encounter-ice" {
                break;
            }
            let menu = game.menu(actor);
            let index = menu
                .iter()
                .position(|a| matches!(a, Action::Run(id) if id == "rd"))
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap();
            game.apply(actor, game.revision(), index).unwrap();
        }
        game.begin_recording();
        let g = game.trusted_game();
        let virus = g.rig.iter().find(|p| p.id.name() == "botulus").unwrap();
        let ice = g.server("rd").unwrap().ice.first().unwrap();
        let play = |parent: &ManualMatch, rows: &[usize], price: usize| {
            candidates(
                parent,
                &json!({
                    "kind":"break","actor":"runner",
                    "breaker":{"id":"botulus","uid":g.handle(virus)},
                    "ice":{"id":"ansel_2_0","uid":g.handle(ice)},
                    "subroutines":rows,"credits":0,"clicks":0,
                    "breakCounter":{"type":"virus","count":price}
                }),
            )
            .unwrap()
            .unwrap()
        };
        assert!(play(&game, &[2], 2).is_empty());
        assert!(play(&game, &[2, 3], 2).is_empty());
        assert!(play(&game, &[4], 1).is_empty());
        let result = play(&game, &[2], 1);
        assert_eq!(result.len(), 1);
        let after = result[0].trusted_game();
        assert_eq!(after.piece(virus.uid).unwrap().virus, 0);
        assert_eq!(virus.virus, 1);
        assert!(
            after
                .run
                .as_ref()
                .unwrap()
                .subs
                .iter()
                .map(|s| s.broken)
                .eq([false, false, true, false])
        );

        // With enough counters the same recorded break also has a shortcut.
        let mut all = game.clone();
        all.game.piece_mut(virus.uid).unwrap().virus = 4;
        all.menu = all.game.actions();
        let full = all
            .menu
            .iter()
            .find_map(|a| all.game.action_terms(a).full_break)
            .unwrap();
        assert!(all.menu.contains(full.activation()));
        for _ in 0..2 {
            let result = play(&all, &[0, 1, 2, 3], 4);
            assert_eq!(result.len(), 1);
            let after = result[0].trusted_game();
            assert_eq!(after.piece(virus.uid).unwrap().virus, 0);
            assert!(after.run.as_ref().unwrap().subs.iter().all(|s| s.broken));
            all.menu.reverse();
        }
    }

    #[test]
    fn sprint_recycles_the_exact_ordered_hq_copies_with_one_shuffle() {
        use trace7_rules::id;
        let mut game = starter("recorded-sprint");
        let g = &mut game.game;
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        g.corp.hand[0].id = id("sprint").unwrap();
        let source = g.corp.hand[0].uid;
        for card in &mut g.corp.hand[1..=2] {
            card.id = id("hedge_fund").unwrap();
        }
        let selected = [g.corp.hand[2].uid, g.corp.hand[1].uid];
        game.menu = g.actions();
        let play = game
            .menu
            .iter()
            .position(|a| matches!(a,Action::Play {uid,..} if *uid == source))
            .unwrap();
        game.apply(Side::Corp, game.revision(), play).unwrap();
        game.begin_recording();
        let targets = selected.map(|uid| json!({"id":"hedge_fund","uid":game.game.uid(uid)}));
        let saved = json!({"actor":"corp","kind":"select","purpose":"recycle",
            "source":{"id":"sprint"},"targets":targets});
        let mut individually = game.clone();
        for uid in selected {
            let index = individually
                .menu
                .iter()
                .position(|a| *a == Action::Select(uid))
                .unwrap();
            individually
                .apply(Side::Corp, individually.revision(), index)
                .unwrap();
        }
        game.menu.reverse();
        let imported = candidates(&game, &saved).unwrap().unwrap();
        assert_eq!(imported.len(), 1);
        let actual = imported[0].trusted_game();
        let expected = individually.trusted_game();
        assert!(
            actual
                .corp
                .deck
                .iter()
                .map(|p| p.uid)
                .eq(expected.corp.deck.iter().map(|p| p.uid))
        );
        assert_eq!(actual.random_index, expected.random_index);
        assert!(actual.random_index > game.game.random_index);
        assert!(!actual.corp.hand.iter().any(|p| selected.contains(&p.uid)));
    }

    #[test]
    fn discard_import_binds_each_copy_and_never_keeps_a_partial_selection() {
        let mut game = starter("import-bundled-discard");
        let g = &mut game.game;
        g.side = Side::Runner;
        g.active = g.side;
        g.phase = Phase::Discard;
        g.runner.clicks = 0;
        while g.runner.hand.len() < 7 {
            g.runner.hand.push(g.runner.deck.pop().unwrap());
        }
        g.runner.hand[1].id = g.runner.hand[0].id;
        let targets = g
            .runner
            .hand
            .iter()
            .take(2)
            .map(|p| json!({"uid":g.handle(p),"id":p.id.name()}))
            .collect::<Vec<_>>();
        let expected = [g.runner.hand[1].uid, g.runner.hand[0].uid];
        game.menu = g.actions();
        game.begin_recording();
        let play = |second: &Value| {
            candidates(
                &game,
                &json!({
                    "kind":"discard","actor":"runner","endTurn":false,
                    "targets":[targets[1],second],
                }),
            )
            .unwrap()
            .unwrap()
        };
        assert!(play(&targets[1]).is_empty());
        assert!(play(&json!({"id":targets[0]["id"]})).is_empty());
        assert!(play(&json!({"id":targets[0]["id"],"uid":"unrecognized"})).is_empty());
        let result = play(&targets[0]);
        assert_eq!(result.len(), 1);
        assert!(
            result[0]
                .game
                .runner
                .discard
                .iter()
                .map(|p| p.uid)
                .eq(expected)
        );
        assert_eq!(game.game.runner.hand.len(), 7);
        assert!(game.game.runner.discard.is_empty());
    }
}
