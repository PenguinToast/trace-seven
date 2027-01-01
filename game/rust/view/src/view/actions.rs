//! Translate an authenticated engine option to the actor's offer. Never
//! serialize Action directly. The actor signs the terms after projection.
use super::*;
use trace7_cards::Warning;

pub(super) fn link(g: &Game, p: &Piece, mut row: Value) -> Value {
    row["card"] = g.handle(p).into();
    row["id"] = p.id.name().into();
    row
}

/// Identify the eligible print without making a private copy trackable.
/// The signed action still selects one specific physical target.
pub(super) fn print_pick(id: PrintId, kind: &str) -> Value {
    let mut row = printed(id).action(kind);
    row["id"] = id.name().into();
    row["cardPick"] = true.into();
    row
}

pub(super) fn priced(kind: &str, label: Message, cost: i16) -> Value {
    let mut row = label.priced(cost).action(kind);
    row["creditCost"] = cost.into();
    row
}

fn targeted(g: &Game, uid: Uid, kind: &str, key: &str, cost: Option<i16>) -> Value {
    let Some(p) = g.piece(uid) else {
        return Value::Null;
    };
    let label = nested(key, printed(p.id));
    let row = match cost {
        Some(price) => priced(kind, label, price),
        None => label.action(kind),
    };
    link(g, p, row)
}

fn quote_targets(g: &Game, row: &mut Value, action: &Action) {
    if let Some(quote) = g.run_offer(action) {
        if quote.servers.is_empty() {
            play_warning(row, &run_fee::unavailable(&quote));
        }
        row["runTargets"] = Value::Array(quote.servers.into_iter().map(Value::from).collect());
    }
}

pub fn archive_terms(terms: trace7_cards::orders::ArchivePlay, cost: i16) -> Value {
    let clicks = number("{0}[click]", terms.refund);
    json!({
        "effect": number("Gain {0}₡", terms.gain).fields,
        "creditGain": true,
        "detail": msg("Remove this operation from the game.").fields,
        "cost": {"key":"{first} + {second}","args":{
            "first": nested("Spend and regain {0}", clicks).fields,
            "second": number("Pay {0}₡",cost).fields
        }}
    })
}

fn play_warning(row: &mut Value, warning: &Message) {
    row["secondary"] = true.into();
    row["playWarningMessage"] = warning.fields.clone();
}

fn play(g: &Game, p: &Piece, cost: i16, action: &Action) -> Value {
    let rule = definition(p.id);
    if let Some(terms) = rule.and_then(|d| d.archive_play)
        && g.corp.discard.iter().any(|q| q.uid == p.uid)
    {
        let title = nested("Play {0} from Archives", printed(p.id));
        let mut row = priced("play", title, cost);
        row["dynamic"] = "discard-action".into();
        row["terms"] = archive_terms(terms, cost);
        return link(g, p, row);
    }
    let variable = rule.is_some_and(|d| d.variable_play_cost());
    let title = nested("Play {0}", printed(p.id));
    let mut label = if variable {
        title.join(
            " · ",
            Message {
                fields: json!({"key":"{0}₡","args":{"0":"X"}}),
            },
        )
    } else {
        title.priced(cost)
    };
    let mut row = json!({});
    if let Some(d) = rule {
        quote_targets(g, &mut row, action);
        let warning = match g.play_warning(p, d) {
            Some(Warning::NoScoredPoints) => Some(number("{0} damage", 0)),
            Some(Warning::NoInstallFromHq) => Some(msg("Nothing to install")),
            Some(Warning::NoPreviousInstall) => Some(msg("No eligible installed card")),
            Some(Warning::NoProgramOrHardware) => Some(msg("Nothing to trash")),
            _ => None,
        };
        if let Some(warning) = warning {
            play_warning(&mut row, &warning);
            row["poolAfter"] = (g.player(g.side).credits - cost).into();
            label = label.join(" · ", warning);
        }
    }
    row["creditCost"] = (!variable).then_some(cost).into();
    row["kind"] = "play".into();
    run_fee::explain_play(g, &mut row);
    let clicks = g.play_clicks(p.id);
    if clicks != 1 {
        row["clickCost"] = clicks.into();
    }
    row["labelMessage"] = label.fields;
    link(g, p, row)
}

fn install(g: &Game, p: &Piece, destination: Option<&str>, cost: i16) -> Value {
    let site_name = |id: &str| match g.install_host(id) {
        Some((host, site)) => msg("Host")
            .join(" · ", printed(host.id))
            .join(" · ", server(site)),
        None => server(id),
    };
    // A resolving effect already picked the card. Sign just its destination
    // and quote the cost as part of that choice, without another play.
    let by = g.install_destination(p);
    let mut row = if let Some(site) = destination
        && ((g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.installing == Some(p.uid)))
            || by.is_some())
    {
        if g.phase == Phase::Run
            && g.run.as_ref().is_some_and(|r| {
                r.installing == Some(p.uid)
                    && r.install_source == trace7_cards::ice::InstallFrom::FreeOtherIce
            })
        {
            return site_name(site).action("choice");
        }
        let mut row = site_name(site).action("choice");
        row["pickPurpose"] = "install".into();
        if let Some(charge) = g.install_charge(p, cost) {
            row["installCost"] = charge.into();
        }
        row
    } else {
        let mut label = nested("Install {0}", printed(p.id));
        if let Some(site) = destination {
            label = label.join(" → ", site_name(site));
        }
        let row = if destination.is_none()
            && cost > 0
            && runner::program_hosts::choices(g, p, 0).next().is_some()
        {
            let mut row = label
                .join(" · ", msg("Choose where to install"))
                .action("play");
            row["creditCost"] = cost.into();
            row["pickVerbMessage"] = msg("Install").fields;
            row
        } else if g.no_ice_to_mark(p) {
            let warning = msg("No ice to choose");
            let mut row = json!({"kind":"play", "creditCost":cost});
            play_warning(&mut row, &warning);
            let label = label.priced(cost).join(" · ", warning);
            row["labelMessage"] = label.fields;
            if cost > 0 && crate::pay::install(g, p.id) == g.runner.credits {
                row["poolAfter"] = (g.runner.credits - cost).into();
            }
            row
        } else {
            priced("play", label, cost)
        };
        link(g, p, row)
    };
    if let Some(id) = destination {
        row["server"] = id.into();
        server_review(g, p, id, cost, &mut row);
    } else {
        install_runner(g, p, &mut row, true);
    }
    row
}

pub(super) fn install_review(id: &str, server: crate::terms::ServerInstall) -> Value {
    let mut review = json!({
        "server":id, "zone":if server.ice {"ice"} else {"root"}, "minimum":server.minimum
    });
    if let Some(price) = server.price {
        review["cost"] = price.into();
    }
    if let Some(price) = server.empty_price {
        review["emptyCost"] = price.into();
    }
    if let Some(costs) = server.costs_by_removal() {
        review["costsByRemoval"] = Value::Array(costs.map(Value::from).collect());
    }
    review
}

pub(super) fn server_review(g: &Game, p: &Piece, id: &str, cost: i16, row: &mut Value) {
    let terms = g.server_placement(p, id, cost);
    if let Some(server) = terms.server {
        row["serverInstall"] = install_review(id, server);
        if !terms.replaces.is_empty() {
            row["serverInstall"]["required"] = json!(
                terms
                    .replaces
                    .iter()
                    .map(|&uid| g.uid(uid))
                    .collect::<Vec<_>>()
            );
            replacements(g, &terms.replaces, row);
        }
    }
}

fn replacements(g: &Game, ids: &[Uid], row: &mut Value) {
    if !ids.is_empty() {
        row["replaces"] = Value::Array(
            ids.iter()
                .filter_map(|&uid| g.piece(uid))
                .map(|q| Value::from(q.id.card().title.as_str()))
                .collect(),
        );
    }
}

fn install_runner(g: &Game, p: &Piece, row: &mut Value, direct: bool) {
    let terms = g.rig_placement(p, direct);
    replacements(g, &terms.replaces, row);
    if let Some(review) = terms.review {
        row["programInstall"] = if review.required {
            "required"
        } else {
            "optional"
        }
        .into();
        if !review.targets.is_empty() {
            row["programTargets"] = Value::Array(
                review
                    .targets
                    .into_iter()
                    .map(|uid| g.uid(uid).into())
                    .collect(),
            );
        }
    }
    if !terms.rig_hosts.is_empty() {
        row["rigHosts"] = Value::Array(
            terms
                .rig_hosts
                .into_iter()
                .map(|(host, price)| json!({"uid":g.uid(host),"cost":price}))
                .collect(),
        );
    }
    if let Some(hosts) = terms.ice_hosts {
        row["iceHosts"] = Value::Array(hosts.into_iter().map(|uid| g.uid(uid).into()).collect());
    }
}

/// Stack and grip picks share the same install quote. A pool balance is
/// definite only if no replacement or credit allocation can change it.
pub(super) fn pick_install(g: &Game, p: &Piece) -> Value {
    pick_install_at(g, p, runner::cost(g, p))
}

pub(super) fn pick_install_at(g: &Game, p: &Piece, cost: i16) -> Value {
    let mut row = select(g, p);
    install_runner(g, p, &mut row, false);
    if cost > 0 && runner::program_hosts::destinations(g, p).next().is_some() {
        return row;
    }
    if p.id.card().kind == Kind::Program {
        let review = runner::needs_memory(g, p, &[]);
        if review
            && definition(p.id).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::IcebreakerDiscount(_)))
            })
        {
            return row;
        }
        if !review
            && runner::conflicts(g, p).next().is_none()
            && cost > 0
            && cost <= g.runner.credits
            && crate::pay::install(g, p.id) == g.runner.credits
        {
            row["poolAfter"] = (g.runner.credits - cost).into();
        }
    }
    row["installCost"] = cost.into();
    row
}

pub(super) fn select(g: &Game, p: &Piece) -> Value {
    link(g, p, printed(p.id).action("select"))
}

pub(super) fn answer_message(yes: bool) -> Message {
    msg(if yes { "Yes" } else { "No" })
}

pub(super) fn answer(yes: bool) -> Value {
    let mut row = answer_message(yes).action("choice");
    row["answer"] = yes.into();
    row
}

pub(super) fn decline() -> Value {
    let mut row = msg("Decline").action("choice");
    row["mode"] = "decline".into();
    row["defaultDecline"] = true.into();
    row
}

/// An amount hint can inspect every visible ice and every live breaker.
/// Share that calculation across all offered values in the same menu.
pub fn action_offers(g: &Game, menu: &[Action]) -> Vec<Value> {
    let hint = g.breaker_amount_hint();
    menu.iter().map(|a| render(g, a, hint.as_ref())).collect()
}

pub fn action(g: &Game, a: &Action) -> Value {
    render(g, a, g.breaker_amount_hint().as_ref())
}

// Some prompts deliberately use their own verb or a neutral mixed menu.
// The underlying selection still has the same meaning in a recording.
fn selection_hint(g: &Game, a: &Action, row: &mut Value) {
    use trace7_cards::{
        CorpEffect as C, Orders as O, Selection as S,
        selection::{Aside, Instead, RunInstruction},
    };
    let Some(purpose) = g.recorded_selection(a) else {
        return;
    };
    if row.is_null() {
        return;
    }
    match a {
        Action::Select(_) if purpose == PickPurpose::PreventDamage => return,
        Action::Select(_) if g.prevention.is_none() && g.phase != Phase::Replace => {
            match g
                .prompt
                .map(|q| q.effect)
                .or_else(|| g.start_question().map(|q| q.instruction()))
            {
                Some(Effect::RunnerPile(rule)) => {
                    if let Some(marker) = pending::pile_marker(g, rule) {
                        row["pickPurpose"] = marker.key().into();
                    }
                    return;
                }
                Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => {
                    row["pickPurpose"] = PickPurpose::Discard.key().into();
                    return;
                }
                Some(Effect::Corp(C::Batch(batch))) if g.batch_terms(batch).purpose.is_none() => {
                    return;
                }
                Some(Effect::Corp(C::Orders(
                    O::PlaceAnywhere(_) | O::OptionalPlaceAnywhere(_),
                ))) if g.placement_offer().purpose.is_none() => return,
                Some(Effect::Corp(C::SelectCards(S::Transfer { .. })))
                    if !matches!(
                        g.prompt
                            .and_then(|q| crate::corp_extra::orders::printed(g, q.source)),
                        Some(trace7_cards::orders::Rule::Transfer { purposes: true, .. })
                    ) =>
                {
                    return;
                }
                Some(
                    Effect::DiscardExcessGrip
                    | Effect::TrashThenOrderStack(_)
                    | Effect::ToGrip(_)
                    | Effect::Corp(
                        C::InstallIceAnywhere
                        | C::BuildRemote { .. }
                        | C::AdvanceTimes { .. }
                        | C::SelectCards(
                            S::ChooseTransferDestination
                            | S::OfferPaidRootAdvancement(_)
                            | S::ArchiveOperation
                            | S::DerezCopies(_)
                            | S::BottomHq
                            | S::BottomDrawn
                            | S::ReturnTop
                            | S::BottomUsedBreaker
                            | S::OrderTop(_)
                            | S::RecycleAgendaForPoints,
                        )
                        | C::Orders(
                            O::MoveAllAdvancements
                            | O::PlaceIndividually(_)
                            | O::AdvanceFreshIce
                            | O::Arrange(_)
                            | O::ChooseUpgrade
                            | O::PlayTopOperations(_)
                            | O::PlayOperations { .. }
                            | O::DerezOrPublicity(_)
                            | O::TrashIceForInstall
                            | O::TrashVirus,
                        ),
                    )
                    | Effect::OrderRd {
                        side: Side::Runner, ..
                    }
                    | Effect::OrderStack(_)
                    | Effect::Aside(Aside::Pick)
                    | Effect::RunInstruction(
                        RunInstruction::DerezUpTo(_)
                        | RunInstruction::PayWithRig { .. }
                        | RunInstruction::InstallFacedown(_),
                    )
                    | Effect::ReplaceBreach(Instead::RemoveAdvancement { .. })
                    | Effect::Corp(
                        C::TrashResources { count: 1, .. }
                        | C::SelectCards(S::TrashRevealedGrip | S::DerezToBoost { .. })
                        | C::Orders(O::PlaceOn {
                            target: trace7_cards::orders::Placement::AdvanceableIce,
                            ..
                        }),
                    ),
                ) => return,
                Some(Effect::RezPayment(_))
                    if purpose == PickPurpose::Derez
                        || g.forfeit_substitutes().next().is_some() =>
                {
                    return;
                }
                Some(Effect::Corp(C::ForfeitCost)) if g.forfeit_substitutes().next().is_some() => {
                    return;
                }
                Some(Effect::Corp(C::Orders(O::InstallFrom(_) | O::InstallSeveral { .. })))
                    if g.prompt.is_some_and(|q| {
                        !crate::corp_extra::orders::install::terms(g, q.source).purpose
                    }) =>
                {
                    return;
                }
                Some(Effect::Corp(C::Orders(O::AdvanceLocal | O::AdvanceAt(_))))
                    if matches!(
                        g.prompt
                            .and_then(|q| crate::corp_extra::orders::printed(g, q.source)),
                        Some(trace7_cards::orders::Rule::AdvanceLocal {
                            targets: trace7_cards::orders::LocalCards::OtherRoot,
                            ..
                        })
                    ) =>
                {
                    return;
                }
                None if g.run.as_ref().is_some_and(|r| {
                    matches!(r.phase, run::Window::SelectTrash)
                        && r.trash.is_some_and(|rule| {
                            rule.alternative.prompt() == trace7_cards::ice::TrashPrompt::ContinueRun
                        })
                }) =>
                {
                    return;
                }
                _ => {}
            }
        }
        Action::Runner(runner::Choice::Pick(_))
            if purpose.board_marker().is_none()
                && matches!(g.runner_pending, Some(runner::Pending::BoardTarget { .. })) =>
        {
            return;
        }
        Action::Runner(runner::Choice::Pick(_)) if matches!(g.runner_pending,Some(runner::Pending::SelectForStorage{source,..}) if runner::holding::batch_rule(g,source).is_none_or(|rule|rule.group.is_some())) =>
        {
            return;
        }
        Action::Runner(runner::Choice::Resource(_)) => {
            if let Some(runner::Pending::Resource(p)) = &g.runner_pending {
                match p.question {
                    crate::resource::Question::Recover { .. } => {
                        row["pickPurpose"] = PickPurpose::Recover.key().into();
                        return;
                    }
                    crate::resource::Question::Reveal(_) => return,
                    _ => {}
                }
            }
        }
        Action::Encounter(run::Choice::Root(_) | run::Choice::Archives(_))
            if g.run
                .as_ref()
                .is_some_and(|r| r.breach.direct_accesses.is_some()) =>
        {
            return;
        }
        _ => {}
    }
    row["pickPurpose"] = purpose.key().into();
}

fn render(g: &Game, a: &Action, hint: Option<&Action>) -> Value {
    if let Some(batch) = &g.prevention
        && g.funding.is_none()
    {
        let mut row = prevention::action(g, batch, a);
        selection_hint(g, a, &mut row);
        return row;
    }
    let mut row = offer(g, a);
    selection_hint(g, a, &mut row);
    if let Some((credits, clicks)) = g.granted_price(a) {
        // The offer tile pairs the card title with this verb. The same
        // verb appears on the selected card, with the price shown once.
        let mut verb = msg("Play");
        if let Some(n) = credits {
            row["creditCost"] = n.into();
            verb = verb.priced(n);
        }
        if clicks > 0 {
            row["clickCost"] = clicks.into();
            verb = verb.join(" · ", number("{0}[click]", clicks));
        }
        row["pickVerbMessage"] = verb.fields;
    }
    // Only hide the printed activation that the full shortcut actually uses.
    if let Action::Encounter(run::Choice::Break { uid, .. } | run::Choice::Alternate { uid, .. })
    | Action::Ability { uid, .. } = a
        && row.get("breakQuote").is_some()
        && g.full_break_activation(*uid).as_ref() == Some(a)
    {
        row["fullBreakActivation"] = true.into();
    }
    if Some(a) == hint
        && let Action::Runner(runner::Choice::Amount(n))
        | Action::CorpChoice(crate::corp_extra::orders::Choice::Amount(n)) = a
    {
        row["amountOffer"]["value"] = (*n).into();
        row["amountOffer"]["preferred"] = true.into();
    }
    if matches!(g.phase, Phase::Start | Phase::End)
        && *a == Action::Continue
        && g.can_keep_turn_pass()
    {
        row["keepTurnPass"] = true.into();
    }
    if matches!(a, Action::Encounter(run::Choice::Redirect(_))) {
        row["pickPurpose"] = "targetServer".into();
    }
    if g.early_answer(a) {
        row["earlyAnswer"] = true.into();
    }
    row
}

fn offer(g: &Game, a: &Action) -> Value {
    use crate::terms::Contest;
    use Action::*;
    match a {
        Funding(amount) => funding::offer(g, *amount),
        Deposit(n) => {
            let label = if g.side == Side::Runner {
                number("{0}₡", *n)
            } else {
                msg(&n.to_string())
            };
            let mut row = label.action("choice");
            row["mode"] = (*n).into();
            row
        }
        RaidPayout(value) => {
            use trace7_heist::Payload::*;
            let (label, effect, detail) = match value {
                Sell => (
                    number("Sell · Start with {0} extra credits", 9),
                    msg("Sell"),
                    number("Start with {0} extra credits", 9),
                ),
                Publish => (
                    msg("Publish · Corp starts with 1 bad publicity"),
                    msg("Publish"),
                    number("Corp starts with {0} bad publicity", 1),
                ),
            };
            let mut row = label.action("choice");
            row["mode"] = json!(value);
            row["terms"] = json!({"effect":effect.fields,"detail":detail.fields});
            row
        }
        Prevent(_) => Value::Null,
        CorpChoice(choice) if matches!(g.prompt.map(|p| p.effect), Some(Effect::Inspect(_))) => {
            pending::inspect_choice(g, choice)
        }
        CorpChoice(choice) => corp::choice(g, choice, None),
        Keep => msg("Keep hand").action("keep"),
        Mulligan if g.kept_opening(g.side) > 0 => number(
            "Redraw {0}",
            (g.opening_size(g.side) - g.kept_opening(g.side)) as i64,
        )
        .action("mulligan"),
        Mulligan => msg("Redraw hand").action("mulligan"),
        Continue => encounter::pass(g),
        EndTurn => {
            let mut row = msg("End turn").action("end-turn");
            if let Some(count) = g.discard_count(a) {
                row["discardCount"] = count.into();
            }
            row
        }
        Credit => msg("Gain 1 credit").action("credit"),
        Draw => {
            let bonus = if g.side == Side::Runner {
                runner::first_draw_bonus(g)
            } else {
                0
            };
            number("Draw {0} card", 1 + bonus).action("draw")
        }
        Discard(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let mut row = select(g, p);
            row["discardCount"] = g.discard_count(a).into();
            row
        }
        Play { uid, cost } => g.piece(*uid).map_or(Value::Null, |p| play(g, p, *cost, a)),
        Install { uid, server, cost } => g
            .piece(*uid)
            .map_or(Value::Null, |p| install(g, p, server.as_deref(), *cost)),
        Rez { uid, cost } => {
            let mut row = targeted(g, *uid, "rez", "Rez {0}", Some(*cost));
            if let Some(quote) = g.action_terms(a).price
                && let Some(explanation) = price_explanation(&quote, *uid, None)
            {
                row["costExplanation"] = explanation;
            }
            row
        }
        Advance(uid) => targeted(g, *uid, "advance", "Advance {0}", Some(1)),
        Score(uid) => targeted(g, *uid, "score", "Score {0}", None),
        Trash { uid, .. } => {
            let quote = g.action_terms(a);
            let mut row = targeted(g, *uid, "trash-resource", "Trash {0}", quote.credits);
            if let Some(hq) = quote.hq_cost {
                row["trashFromHQ"] = hq.count().into();
                if let Some(detail) = hq_explanation(&hq, *uid, None) {
                    row["costExplanation"] = detail;
                }
            }
            row
        }
        Ability { uid, index } => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let Some(text) = g.printed_ability(p, *index) else {
                return Value::Null;
            };
            let ability = text.ability;
            let warning = g.ability_warning(p, ability);
            let single =
                text.definition.abilities.len() == 1 && ability.mode.is_none() && warning.is_none();
            let mut row = link(
                g,
                p,
                abilities::offer(g, ability, p, single, &g.action_terms(a)),
            );
            if let Some(warning) = warning {
                play_warning(&mut row, &msg(warning));
            }
            if ability.is_expend() {
                row["kind"] = "expend".into();
            }
            quote_targets(g, &mut row, a);
            row
        }
        Run(id) => run_fee::action(g, id),
        RemoveTag => priced("remove-tag", msg("Remove a tag"), g.remove_tag_price()),
        Purge => {
            let mut row = msg("Purge virus counters · 3 clicks").action("purge");
            row["clickCost"] = 3.into();
            if !g.has_purge_effect() {
                row["emptyPurge"] = true.into();
            }
            row
        }
        Select(uid) => pending::select(g, *uid),
        Name(id) => {
            let mut row = printed(*id).action("choice");
            if id.card().kind == Kind::Identity
                && let Some(prompt) = g.prompt
                && let Effect::Resolve(event) = prompt.effect
                && matches!(
                    g.decision_for(prompt.source, event),
                    Ok(trace7_cards::behavior::Decision::Identity { sort: true, .. })
                )
            {
                return row;
            }
            row["id"] = id.name().into();
            row["cardPick"] = true.into();
            row
        }
        Answer(yes) => pending::response(g, *yes),
        Bid(n) if g.bid(a).is_some_and(|bid| bid.contest == Contest::Parity) => {
            let mut row = number("{0}₡", *n).action("choice");
            let preview =
                number("Pay {0}₡", *n).join(" · ", msg(if n % 2 == 0 { "Even" } else { "Odd" }));
            row["amountOffer"] = json!({"value":n,"deliberate":true,
                "heading":msg("Secret bid").fields,"preview":preview.fields});
            row
        }
        Bid(n) => {
            let label = format!("{n}₡");
            let mut row =
                json!({"kind":"choice","mode":n,"labelMessage":{"key":"{0}","args":{"0":label}}});
            if g.bid(a).is_some_and(|bid| bid.contest == Contest::Psi) {
                row["pickPurpose"] = "psiBid".into();
            }
            row
        }
        Both(gain_first) => {
            let Some(Effect::GainOrDraw { credits, cards, .. }) = g.prompt.map(|d| d.effect) else {
                return Value::Null;
            };
            let (key, a, b) = if *gain_first {
                ("Gain {0}₡, then draw {1} cards", credits, i16::from(cards))
            } else {
                ("Draw {0} cards, then gain {1}₡", i16::from(cards), credits)
            };
            encounter::mode(
                Message {
                    fields: json!({"key":key,"args":{"0":a,"1":b}}),
                },
                crate::terms::Reply::sequence(*gain_first),
            )
        }
        Runner(choice) => pending::runner_choice(g, choice),
        Encounter(choice) => encounter::choice(g, *choice),
    }
}
