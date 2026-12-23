//! Translate an authenticated engine option to the actor's offer. Never
//! serialize Action directly. The actor signs the terms after projection.
use super::*;
use trace7_cards::Warning;

pub(super) fn link(g: &Game, p: &Piece, mut row: Value) -> Value {
    row["card"] = g.handle(p).into();
    row["id"] = p.id.name().into();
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

fn quote_targets(g: &Game, row: &mut Value, effects: &[Effect]) {
    for e in effects {
        if let Effect::StartRun(spec) = e {
            let ids = runner::targets(g, spec.target).map(Value::from).collect();
            row["runTargets"] = Value::Array(ids);
        }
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
    row["playWarning"] = warning.text.as_str().into();
    row["playWarningMessage"] = warning.fields.clone();
}

fn play(g: &Game, p: &Piece, cost: i16) -> Value {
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
                text: "X₡".into(),
                fields: json!({"key":"{0}₡","args":{"0":"X"}}),
            },
        )
    } else {
        title.priced(cost)
    };
    let mut row = json!({});
    if let Some(d) = rule {
        if !d.run_notes.deferred_target && !runner::additional_run_cost(p) {
            quote_targets(g, &mut row, d.play);
        }
        if row["runTargets"].as_array().is_some_and(Vec::is_empty)
            && let Some(reason) = d.play.iter().find_map(|e| {
                let Effect::StartRun(spec) = e else {
                    return None;
                };
                if g.runner_state.runs_blocked {
                    return Some("No more runs this turn.");
                }
                match spec.target {
                    trace7_cards::Target::Protected => Some("No server has ice."),
                    trace7_cards::Target::WithUnrezzedIce | trace7_cards::Target::Remote => {
                        Some("No affordable server for this run")
                    }
                    _ => None,
                }
            })
        {
            let clicks = number("{0}[click]", g.play_clicks(p.id));
            let paid = if cost > 0 {
                Message {
                    text: format!("{} + {cost}₡", clicks.text),
                    fields: json!({"key":"{first} + {second}","args":{"first":clicks.fields,"second":number("{0}₡",cost).fields}}),
                }
            } else {
                clicks
            };
            let warning = msg(reason).join("\n", nested("You’ll still spend {0}.", paid));
            row["secondary"] = true.into();
            row["playWarning"] = warning.text.into();
            row["playWarningMessage"] = warning.fields;
        }
        let warning = match d.warning {
            Some(Warning::NoScoredPoints) if g.scored_points == 0 => Some(number("{0} damage", 0)),
            Some(Warning::NoInstallFromHq) => {
                let spec = crate::corp_extra::orders::install::terms(g, p.uid);
                (!g.corp.hand.iter().any(|card| {
                    card.uid != p.uid && crate::corp_extra::orders::install::eligible(g, spec, card)
                }))
                .then(|| msg("Nothing to install"))
            }
            Some(Warning::NoPreviousInstall) if g.installed().all(|q| q.installed == g.serial) => {
                Some(msg("No eligible installed card"))
            }
            Some(Warning::NoProgramOrHardware)
                if g.installed_hardware_or_programs().next().is_none() =>
            {
                Some(msg("Nothing to trash"))
            }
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
    row["label"] = label.text.into();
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
    let by = g.prompt.and_then(|d| match d.effect {
        Effect::Corp(trace7_cards::CorpEffect::Orders(trace7_cards::Orders::DestinationFor {
            source,
        })) if d.source == p.uid => Some(source),
        _ => None,
    });
    let split = by.is_some_and(|source| {
        matches!(
            crate::corp_extra::orders::install::terms(g, source).price,
            trace7_cards::orders::InstallPrice::Split(_)
        )
    });
    let mut row = if let Some(site) = destination
        && ((g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.installing == Some(p.uid)))
            || by.is_some())
    {
        let mut row = site_name(site).action("choice");
        row["pickPurpose"] = "install".into();
        if !split {
            row["installCost"] = cost.into();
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
            row["pickVerb"] = "Install".into();
            row
        } else if definition(p.id).and_then(|d| d.warning) == Some(Warning::NoIceToMark)
            && g.servers.iter().all(|site| site.ice.is_empty())
        {
            let warning = msg("No ice to choose");
            let mut row = json!({"kind":"play", "creditCost":cost});
            play_warning(&mut row, &warning);
            let label = label.priced(cost).join(" · ", warning);
            row["label"] = label.text.into();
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
        if let Some(site) = g.server(id) {
            let ice = p.id.card().kind == Kind::Ice;
            let pile = if ice { &site.ice } else { &site.root };
            if !pile.is_empty() && !pile.iter().any(Piece::immune_to_trash) {
                let minimum = (cost - g.installation_funds(p.id, id)).max(0);
                row["serverInstall"] =
                    json!({"server":id,"zone":if ice{"ice"}else{"root"},"minimum":minimum});
                if !split {
                    row["serverInstall"]["cost"] = cost.into();
                }
                let required: Vec<_> = pile
                    .iter()
                    .filter(|q| crate::Replacement::required(p.id.card(), q.id.card()))
                    .collect();
                if !required.is_empty() {
                    row["serverInstall"]["required"] =
                        json!(required.iter().map(|q| g.handle(q)).collect::<Vec<_>>());
                    row["replaces"] = json!(
                        required
                            .iter()
                            .map(|q| &q.id.card().title)
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
    } else {
        install_runner(g, p, &mut row, true);
    }
    row
}

fn install_runner(g: &Game, p: &Piece, row: &mut Value, direct: bool) {
    let replaces = runner::conflicts(g, p)
        .map(|q| Value::from(q.id.card().title.as_str()))
        .collect::<Vec<_>>();
    if !replaces.is_empty() {
        row["replaces"] = Value::Array(replaces);
    }
    if p.id.card().kind == Kind::Program {
        let mut targets = runner::replacement_options(g, p, &[]).peekable();
        let available = targets.peek().is_some();
        if runner::needs_memory(g, p, &[]) {
            row["programInstall"] = "required".into();
        } else if available {
            row["programInstall"] = "optional".into();
        }
        // An install picked during another effect has its own replacement
        // step. Only a direct play can name a replacement up front.
        if direct && available {
            row["programTargets"] =
                Value::Array(targets.map(|q| Value::from(g.handle(q))).collect());
        }
        if direct && row.get("replaces").is_none() {
            let hosts: Vec<_> = runner::program_hosts::choices(g, p, 0)
                .map(|(host, price)| json!({"uid":g.handle(host),"cost":price}))
                .collect();
            if !hosts.is_empty() {
                row["rigHosts"] = Value::Array(hosts);
            }
        }
        if direct && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::HostIce)) {
            row["iceHosts"] = Value::Array(
                g.ice_hosts_for(p.id)
                    .map(|p| Value::from(g.handle(p)))
                    .collect(),
            );
        }
    }
}

/// Stack and grip picks share the same install quote. A pool balance is
/// definite only if no replacement or credit allocation can change it.
pub(super) fn pick_install(g: &Game, p: &Piece) -> Value {
    let mut row = select(g, p, "install");
    install_runner(g, p, &mut row, false);
    let cost = runner::cost(g, p);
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

pub(super) fn select(g: &Game, p: &Piece, purpose: &str) -> Value {
    let mut row = link(g, p, printed(p.id).action("select"));
    if !purpose.is_empty() {
        row["pickPurpose"] = purpose.into();
    }
    row
}

pub(super) fn answer(yes: bool) -> Value {
    let mut row = msg(if yes { "Yes" } else { "No" }).action("choice");
    row["answer"] = yes.into();
    row
}

pub fn action(g: &Game, a: &Action) -> Value {
    if let Some(batch) = &g.prevention
        && g.funding.is_none()
    {
        return prevention::action(g, batch, a);
    }
    let mut row = offer(g, a);
    if matches!(g.phase, Phase::Start | Phase::End) {
        if *a == Action::Continue && g.can_keep_turn_pass() {
            row["keepTurnPass"] = true.into();
        }
        if matches!(
            a,
            Action::CorpChoice(_)
                | Action::Answer(_)
                | Action::Runner(crate::runner::Choice::Assign(_))
        ) && g.start_question().is_some()
        {
            row["earlyAnswer"] = true.into();
        }
    }
    if matches!(a, Action::Encounter(run::Choice::Redirect(_))) {
        row["pickPurpose"] = "targetServer".into();
    }
    if matches!(
        a,
        Action::Answer(_)
            | Action::Encounter(
                run::Choice::Redirect(_)
                    | run::Choice::Pay(_)
                    | run::Choice::Spend(_)
                    | run::Choice::EndRun
            )
    ) && run::early(g).is_some()
    {
        row["earlyAnswer"] = true.into();
    }
    row
}

fn offer(g: &Game, a: &Action) -> Value {
    use Action::*;
    let remaining = || {
        g.player(g.side)
            .hand
            .len()
            .saturating_sub(limit(g, g.side) + g.selected.len())
    };
    match a {
        Funding(amount) => funding::offer(g, *amount),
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
        CorpChoice(crate::corp_extra::orders::Choice::Amount(n))
            if matches!(g.prompt.map(|p| p.effect), Some(Effect::Inspect(_))) =>
        {
            pending::inspect_amount(g, *n)
        }
        CorpChoice(choice) => corp::choice(g, choice),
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
            let count = remaining();
            // An action-phase-end trigger can still affect the grip or its
            // limit. Wait for the actual discard step before quoting a batch.
            if count > 0 && !g.skip_discard && !g.has_end_action_observer() {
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
            let mut row = select(g, p, "discard");
            row["discardCount"] = remaining().into();
            row
        }
        Play { uid, cost } => g.piece(*uid).map_or(Value::Null, |p| play(g, p, *cost)),
        Install { uid, server, cost } => g
            .piece(*uid)
            .map_or(Value::Null, |p| install(g, p, server.as_deref(), *cost)),
        Rez { uid, cost } => targeted(g, *uid, "rez", "Rez {0}", Some(*cost)),
        Advance(uid) => targeted(g, *uid, "advance", "Advance {0}", Some(1)),
        Score(uid) => targeted(g, *uid, "score", "Score {0}", None),
        Trash(uid) => targeted(
            g,
            *uid,
            "trash-resource",
            "Trash {0}",
            Some(g.resource_trash_cost(*uid)),
        ),
        Ability { uid, index } => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let Some(ability) = definition(p.id).and_then(|d| d.abilities.get(*index)) else {
                return Value::Null;
            };
            let mut row = link(g, p, abilities::offer(g, ability, p));
            if let Some(trace7_cards::orders::Rule::Target(t)) =
                definition(p.id).and_then(|d| d.order_rule)
                && let trace7_cards::selection::Destination::MoveAdvancement(n) = t.destination
            {
                if p.advancement < i16::from(n) {
                    play_warning(&mut row, &msg("No advancement counters"));
                } else if !crate::corp_extra::selection::has_target(g, p) {
                    play_warning(&mut row, &msg("No target"));
                }
            }
            if matches!(ability.cost, trace7_cards::Cost::Expend { .. }) {
                row["kind"] = "expend".into();
            }
            // A nonrefundable additional cost must resolve before the choice.
            if ability.extra.is_none() {
                quote_targets(g, &mut row, ability.effects());
            }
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
            row["id"] = id.name().into();
            row["cardPick"] = true.into();
            row
        }
        Answer(yes) => pending::response(g, *yes),
        Bid(n) => {
            let label = format!("{n}₡");
            let mut row = json!({"kind":"choice","mode":n,"label":label,"labelMessage":{"key":"{0}","args":{"0":label}}});
            if matches!(g.prompt.map(|p| p.effect), Some(Effect::Psi(_))) {
                row["pickPurpose"] = "psiBid".into();
            }
            row
        }
        Both(gain_first) => {
            let Some(Effect::GainOrDraw { credits, cards, .. }) = g.prompt.map(|d| d.effect) else {
                return Value::Null;
            };
            let (key, a, b, mode) = if *gain_first {
                (
                    "Gain {0}₡, then draw {1} cards",
                    credits,
                    i16::from(cards),
                    "gain-draw",
                )
            } else {
                (
                    "Draw {0} cards, then gain {1}₡",
                    i16::from(cards),
                    credits,
                    "draw-gain",
                )
            };
            let text = key
                .replace("{0}", &a.to_string())
                .replace("{1}", &b.to_string());
            encounter::mode(
                Message {
                    text,
                    fields: json!({"key":key,"args":{"0":a,"1":b}}),
                },
                mode,
            )
        }
        Runner(choice) => pending::runner_choice(g, choice),
        Encounter(choice) => encounter::choice(g, *choice),
    }
}
