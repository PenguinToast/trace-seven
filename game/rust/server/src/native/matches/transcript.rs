//! The causal journal records facts in resolution order, including automatic
//! priority passes. Silent decisions add no log rows. Never parse a choice
//! caption to recover, label or authorize a fact.
use super::{
    ManualMatch, Side,
    events::Events,
    language, playback,
    receipts::{Report, Writer, archives, rule, title},
};
use serde_json::{Value, json};
use trace7_live::manual::view::printed_title;
use trace7_live::manual::{
    Cause, CounterKind, DamageType, JournalEntry, Occurrence as Fact, PaymentReason, Pool, Source,
    Transaction,
};

mod captions;
mod moves;
#[cfg(test)]
mod tests;

fn seat(side: Side) -> &'static str {
    match side {
        Side::Corp => "Corp",
        Side::Runner => "Runner",
    }
}

fn row(kind: &str, side: Option<Side>, message: Value) -> Value {
    let mut r = json!({"kind":kind,"message":message});
    if let Some(s) = side {
        r["side"] = s.name().into();
    }
    r["raw"] = playback::messages::english(&r["message"])
        .expect("valid transcript message")
        .into();
    r
}

fn lower(mut row: Value) -> Value {
    let text = row["raw"].as_str().unwrap();
    row["raw"] = format!("{}{}", text[..1].to_ascii_lowercase(), &text[1..]).into();
    row
}

fn attributed(msg: Value, source: Option<Source>) -> Value {
    if let Some(c) = source {
        json!({"key":"@join","args":{"0":msg,"1":title(c),"separator":" · "}})
    } else {
        msg
    }
}

fn click_change(side: Side, amount: i16, spent: bool, next: bool, origin: Option<Source>) -> Value {
    let verb = if spent {
        "spends"
    } else if amount > 0 {
        "gains"
    } else {
        "loses"
    };
    let n = amount.unsigned_abs();
    let noun = if n == 1 { "{n} click" } else { "{n} clicks" };
    let suffix = if next { " next turn" } else { "" };
    let key = format!("{} {verb} {{clicks}}{suffix}", seat(side));
    let msg = json!({"key":key,"args":{"clicks":{"key":noun,"args":{"n":n}}}});
    lower(row("economy", Some(side), attributed(msg, origin)))
}

fn damage(kind: DamageType, amount: usize) -> (&'static str, Value) {
    let ty = match kind {
        DamageType::Meat => "meat",
        DamageType::Net => "net",
        DamageType::Core => "core",
    };
    (
        ty,
        json!({"key":format!("{{n}} {ty} damage"),"args":{"n":amount}}),
    )
}

fn card_list(ids: &[trace7_live::manual::PrintId]) -> Value {
    if let [id] = ids {
        return printed_title(*id);
    }
    let mut args = json!({"separator":", "});
    for (i, id) in ids.iter().enumerate() {
        args[i.to_string()] = printed_title(*id);
    }
    json!({"key":"@join","args":args})
}

fn draw(side: Side, n: u64, source: Option<Source>) -> Value {
    let noun = if n == 1 { "card" } else { "cards" };
    let msg = json!({"key":format!("{} draws {{n}} {noun}",seat(side)),"args":{"n":n}});
    lower(row("other", Some(side), attributed(msg, source)))
}

fn site(id: &str) -> Value {
    match id
        .strip_prefix("remote")
        .and_then(|n| n.parse::<u32>().ok())
    {
        Some(n) => json!({"key":"Server {n}","args":{"n":n}}),
        None => language::msg(&language::server_label(id)),
    }
}

fn masked(w: &mut Writer<'_>) -> Value {
    w.report.mask_caption();
    row("other", None, language::msg("Opponent decision"))
}

pub(super) fn lines(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    events: &Events<'_>,
) -> Vec<String> {
    render(game, viewer, actor, kind, events).into_lines()
}

pub(super) fn render(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    events: &Events<'_>,
) -> Report {
    let state = game.trusted_game();
    let mut w = Writer::new(state, kind, events, viewer);
    if kind == "preference" {
        return w.report;
    }
    if kind == "keep" {
        let mut r = lower(row(
            "other",
            Some(actor),
            language::msg(&format!("{} keeps their hand", seat(actor))),
        ));
        r["cause"] = rule("setup");
        w.report.caption(r);
    }
    // The debit happens before the card is announced, but its receipt
    // belongs to the announcement. A later effect may spend more credits
    // from the same invocation. Keep its payment independent.
    let mut charges = Vec::new();
    // Announce placements after the action's captions. A shuffle in this
    // same instruction owns the batch, never expose its private origins.
    let mut placements: Vec<&JournalEntry> = Vec::new();
    let mut next = 0;
    for (i, entry) in events.journal.iter().enumerate() {
        if i < next {
            continue;
        }
        if let Some(n) = archive_tail(state, &events.journal[i..]) {
            let (line, event) = remaining_archives(n);
            w.record(entry, line, event);
            next = i + 2 * n;
            continue;
        }
        if let Fact::Credits(t) = entry.fact
            && t.is_payment()
            && let Some(play) = purchase(entry, t, &events.journal[i + 1..])
        {
            charges.push((play.id, t, w.resource_count() + charges.len()));
            continue;
        }
        match entry.fact {
            Fact::HandToDeck(_) | Fact::DiscardToDeck(_) => {
                placements.push(entry);
                continue;
            }
            Fact::Shuffled { side, .. } => placements.retain(|e| match e.fact {
                Fact::HandToDeck(card) => card.print.card().side != side,
                Fact::DiscardToDeck(owner) => owner != side,
                _ => true,
            }),
            _ => {}
        }
        fact(&mut w, viewer, state, entry);
        w.basic_click(entry);
        w.price(entry);
        if let Fact::Installed {
            swap: Some((old, public)),
            ..
        } = entry.fact
            && (public || w.discloses(Side::Corp))
        {
            w.detail(json!({"kind":"move","uid":w.uid(old)}));
        }
        if !charges.is_empty() {
            let mut pending = 0;
            charges.retain(|&(owner, t, position)| {
                if owner == entry.id {
                    credit_resources(&mut w, entry, t);
                    w.place_payment(position - pending);
                    false
                } else {
                    pending += 1;
                    true
                }
            });
        }
    }
    for entry in placements {
        moves::write(&mut w, entry);
    }
    w.clicks();
    w.stats();
    if let (Some(side), Some(reason)) = (state.winner, state.reason.as_deref())
        && let Some(line) = captions::result(side, reason)
    {
        w.report.caption(line);
    }
    w.report
}

/// A display shortcut only. Every physical card still resolves in the
/// rules journal. Never cross a prompt, a private access, a root card or
/// a reaction that needs a receipt or an attribution of its own.
fn archive_tail(game: &trace7_live::manual::Game, entries: &[JournalEntry]) -> Option<usize> {
    let first = entries.first()?;
    let Fact::Accessed {
        from,
        index,
        total: Some(total),
        public: true,
        ..
    } = &first.fact
    else {
        return None;
    };
    if from != "archives" || index >= total {
        return None;
    }
    let count = total - index + 1;
    for (step, pair) in entries
        .get(..count.checked_mul(2)?)?
        .chunks_exact(2)
        .enumerate()
    {
        let Fact::Accessed {
            card,
            from,
            index: n,
            total: t,
            public: true,
        } = &pair[0].fact
        else {
            return None;
        };
        if from != "archives"
            || *n != index + step
            || *t != Some(*total)
            || pair[0].parent != first.parent
            || pair[0].origin != first.origin
            || !matches!(pair[1].fact, Fact::AccessEnded)
            || card.print.card().kind == trace7_live::manual::Kind::Agenda
            || !game
                .corp
                .discard
                .iter()
                .any(|p| p.faceup && Source::from(p) == *card)
        {
            return None;
        }
    }
    Some(count)
}

fn remaining_archives(n: usize) -> (Value, Value) {
    let key = if n == 1 {
        "Access {n} remaining card in {server}"
    } else {
        "Access {n} remaining cards in {server}"
    };
    (
        row(
            "run",
            Some(Side::Runner),
            json!({"key":key,"args":{"n":n,"server":site("archives")}}),
        ),
        json!({"kind":"run","side":"runner"}),
    )
}

fn credit_message(n: u16) -> Value {
    let key = if n == 1 { "{n} credit" } else { "{n} credits" };
    json!({"key":key,"args":{"n":n}})
}

fn credits(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction) {
    let payment = t.is_payment();
    if w.activation_debit(entry)
        || w.pending_play_charge(entry)
        || Writer::unnamed_gain(entry)
        || t.purpose.is_some_and(PaymentReason::included)
    {
        return credit_resources(w, entry, t);
    }
    let n = t.delta.unsigned_abs();
    let verb = if payment {
        "pays"
    } else if t.delta > 0 {
        "gains"
    } else {
        "loses"
    };
    let mut message = json!({"key":format!("{} {verb} {{credits}}",seat(t.side)),
        "args":{"credits":credit_message(n)}});
    let mut source = w.origin(entry);
    let access = match t.purpose {
        Some(PaymentReason::Trash(_)) => Some("trash"),
        Some(PaymentReason::Steal(_)) => Some("steal"),
        _ => None,
    };
    if let Some(purpose) = access {
        message["key"] = format!("Runner pays {{credits}} to {purpose}").into();
        source = w.access_cost(entry);
    } else if payment && let Some(PaymentReason::Pump(boost)) = t.purpose {
        message["key"] = "Runner pays {credits} for +{n} strength".into();
        message["args"]["n"] = boost.into();
    }
    let mut r = lower(row("economy", Some(t.side), attributed(message, source)));
    if access.is_some() {
        r["cause"] = source.map_or_else(
            || json!({"kind":"hidden"}),
            |s| json!({"kind":"card","id":s.print.name()}),
        );
    }
    let kind = if payment { "payment" } else { "gain" };
    w.record(entry, r, json!({"kind":"effect","type":kind}));
    credit_resources(w, entry, t);
}

fn credit_resources(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction) {
    let pool = match t.pool {
        Pool::Credits => "credits",
        Pool::Run => "runCredits",
        Pool::Hosted { card, .. } => {
            w.resource(entry, t.side, "storedCredits", t.delta, Some(card), true);
            return;
        }
        Pool::Payout { card, .. } => {
            w.resource(
                entry,
                card.print.card().side,
                "storedCredits",
                -t.delta,
                Some(card),
                false,
            );
            "credits"
        }
    };
    w.resource(entry, t.side, pool, t.delta, None, t.is_payment());
}

fn fact(w: &mut Writer<'_>, viewer: Side, game: &trace7_live::manual::Game, entry: &JournalEntry) {
    let origin = w.origin(entry);
    let (r, event) = match &entry.fact {
        Fact::Mulligan(side) => {
            let mut r = lower(row(
                "other",
                Some(*side),
                language::msg(&format!("{} takes a mulligan", seat(*side))),
            ));
            r["cause"] = rule("setup");
            (r, json!({"kind":"mulligan","side":side}))
        }
        Fact::ToHand { .. }
        | Fact::Returned { .. }
        | Fact::HandToDeck(_)
        | Fact::DiscardToDeck(_)
        | Fact::DiscardedFromHand(_)
        | Fact::Shuffled { .. } => {
            return moves::write(w, entry);
        }
        Fact::Purged {
            removed,
            click_cost,
        } => {
            let mut total = 0i64;
            let cards = removed
                .iter()
                .map(|&(card, amount)| {
                    total += i64::from(amount);
                    json!({"uid":w.uid(card),"amount":amount})
                })
                .collect::<Vec<_>>();
            let message = if total == 0 {
                language::msg("Corp purges virus counters")
            } else {
                let key = if total == 1 {
                    "{n} virus counter"
                } else {
                    "{n} virus counters"
                };
                json!({"key":"Corp purges {counter}","args":{"counter":{"key":key,"args":{"n":total}}}})
            };
            let mut event = json!({"kind":"purge","side":"corp","removed":cards});
            if *click_cost != 0 {
                event["clickCost"] = (*click_cost).into();
            }
            (
                row("other", Some(Side::Corp), attributed(message, origin)),
                event,
            )
        }
        Fact::BottomDrawPending { side } => {
            let mut line = row(
                "economy",
                Some(*side),
                json!({"key":format!("{} spends {{clicks}}",seat(*side)),
                    "args":{"clicks":{"key":"{n} click","args":{"n":1}}}}),
            );
            line["cause"] = rule("draw");
            (line, json!({"kind":"effect","type":"payment"}))
        }
        Fact::AssignedServer(server) => {
            if let Some(source) = origin {
                let msg = json!({"key":"@join","args":{"0":title(source),"1":{
                    "key":"{server}","args":{"server":site(server)}},"separator":" · "}});
                w.reminder(entry, row("other", Some(Side::Runner), msg));
            } else {
                let placeholder = masked(w);
                w.report.caption(placeholder);
            }
            return;
        }
        Fact::Clicks {
            side,
            amount,
            spent,
        } => {
            if *spent && let Some(credits) = w.activation_price(entry) {
                let n = amount.unsigned_abs();
                let clicks = if n == 1 { "{n} click" } else { "{n} clicks" };
                let message = json!({
                    "key": format!("{} spends {{clicks}} and {{credits}}",seat(*side)),
                    "args":{"clicks":{"key":clicks,"args":{"n":n}},"credits":credit_message(credits)}
                });
                w.record(
                    entry,
                    lower(row("economy", Some(*side), attributed(message, origin))),
                    json!({"kind":"effect","type":"payment"}),
                );
                w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
                return;
            }
            let line = click_change(*side, *amount, *spent, false, origin);
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
            return;
        }
        Fact::NextClicks { side, amount } => {
            w.reminder(entry, click_change(*side, *amount, false, true, origin));
            return;
        }
        Fact::PuzzleTitle { title, community } => {
            w.report.caption(captions::puzzle(title, *community));
            return;
        }
        Fact::Turn { side, turn } => {
            let mut r = row(
                "other",
                Some(*side),
                json!({"key":"@join","args":{
                    "0":{"key":"Turn {0}","args":{"0":turn}},"1":{"key":seat(*side)},"separator":" · "
                }}),
            );
            r["turn"] = (*turn).into();
            r["raw"] = format!("Turn {turn} · {}", side.name()).into();
            // The solver can open in the opponent’s turn. That heading
            // marks the authored position without starting a new turn.
            if matches!(
                entry.origin.cause,
                Cause::Rule(trace7_live::manual::Rule::Setup)
            ) {
                r["cause"] = rule("turn");
                w.report.caption(r);
                return;
            }
            (r, json!({"kind":"turn","turn":turn,"side":side}))
        }
        Fact::Draw { side, cards } => {
            let count = cards.len() as u64;
            let mut event = json!({"kind":"draw","side":side,"count":count});
            if viewer == *side {
                event["uids"] = cards.iter().map(|card| Value::from(w.uid(*card))).collect();
            }
            if let Some(source) = origin {
                event["source"] = source.print.name().into();
            }
            (draw(*side, count, origin), event)
        }
        Fact::Look {
            side,
            deck,
            ids,
            public_count,
        } => {
            if !w.discloses(*side) {
                if *public_count && !ids.is_empty() {
                    w.peek(entry, *side, *deck, ids.len());
                }
                return;
            }
            let zone = if *deck == Side::Corp {
                json!({"key":"Top of {server}","args":{"server":{"key":"R&D"}}})
            } else {
                language::msg("Top of stack")
            };
            let msg = json!({"key":"@join","args":{"0":zone,"1":card_list(ids),"separator":" · "}});
            (
                row("other", None, msg),
                json!({"kind":"look","side":side,"deck":deck,"ids":ids.iter().map(|id|id.name()).collect::<Vec<_>>()}),
            )
        }
        Fact::TypeChosen(kind) => {
            let choice = json!({"key":"Corp chooses {0}","args":{"0":{"key":format!("{kind:?}")}}});
            w.reminder(
                entry,
                row("other", Some(Side::Corp), attributed(choice, origin)),
            );
            return;
        }
        Fact::Reveal {
            side,
            ids,
            from,
            by_source,
        } => {
            let list = card_list(ids);
            let mut event = json!({"kind":"reveal","side":side,"ids":ids.iter().map(|id|id.name()).collect::<Vec<_>>()});
            let source_reveal = matches!(entry.origin.cause, Cause::PrintOnly(_));
            if !source_reveal && let Some(source) = origin {
                event["source"] = source.print.name().into();
            }
            if let Some(from) = from {
                event["from"] = from.zone().into();
            }
            let line = if *by_source && let Some(source) = origin {
                row(
                    "other",
                    Some(*side),
                    json!({"key":"{card} reveals {card2}","args":{"card":title(source),"card2":list}}),
                )
            } else {
                let msg =
                    json!({"key":format!("{} reveals {{card}}", seat(*side)),"args":{"card":list}});
                let line = row(
                    "other",
                    Some(*side),
                    attributed(msg, origin.filter(|s| !ids.contains(&s.print))),
                );
                if source_reveal { line } else { lower(line) }
            };
            (line, event)
        }
        Fact::Credits(t) => return credits(w, entry, *t),
        Fact::Tags { by, delta } => {
            let line = captions::tags(*by, *delta, origin);
            w.record(entry, line, json!({"kind":"effect","type":"tags"}));
            return w.resource(entry, Side::Runner, "tags", *delta, None, false);
        }
        Fact::BadPublicity(delta) => {
            let key = if *delta > 0 {
                "Corp takes {counter}"
            } else {
                "Corp removes {counter}"
            };
            let message = json!({"key":key,"args":{"counter":{"key":"{n} bad publicity","args":{"n":delta.unsigned_abs()}}}});
            let line = row("other", Some(Side::Corp), attributed(message, origin));
            w.record(entry, line, json!({"kind":"effect","type":"badPub"}));
            return w.resource(entry, Side::Corp, "badPub", *delta, None, false);
        }
        Fact::DamagePrevented(prevention) => {
            let card = prevention.card;
            let side = card.print.card().side;
            let (ty, amount) = damage(prevention.kind, prevention.prevented);
            let mut effect = json!({"key":"Prevented {damage}","args":{"damage":amount}});
            if prevention.remaining == 0 {
                effect = json!({"key":"@join","args":{"0":{"key":"No hit"},"1":effect,"separator":" · "}});
            }
            let text = playback::messages::english(&effect).expect("valid prevention message");
            let event = json!({
                "kind":"prevent","side":side,"id":card.print.name(),"uid":w.uid(card),
                "effect":text,"effectMessage":effect,
                "damage":{"type":ty,"prevented":prevention.prevented,"remaining":prevention.remaining}
            });
            let message =
                json!({"key":"@join","args":{"0":title(card),"1":effect,"separator":" · "}});
            (row("other", Some(side), message), event)
        }
        Fact::Damage {
            kind,
            amount,
            lethal,
            installed_source,
            lost,
        } => {
            let (ty, damage) = damage(*kind, *amount);
            let message = json!({"key":"Runner suffers {damage}", "args":{"damage":damage}});
            let line = row("damage", Some(Side::Runner), attributed(message, origin));
            let event = if *amount == 0 {
                json!({"kind":"effect","type":"damage"})
            } else {
                let losses: Vec<_> = lost
                    .iter()
                    .map(|&card| {
                        let mut loss = json!({"id":card.print.name()});
                        if viewer == Side::Runner {
                            loss["uid"] = w.uid(card).into();
                        }
                        loss
                    })
                    .collect();
                let mut event = json!({"kind":"damage","type":ty,"amount":amount,"lethal":lethal,"lost":losses});
                if let Some(card) = origin {
                    event["source"] = card.print.name().into();
                    if *installed_source && w.visible_slot(card) {
                        event["sourceUid"] = w.uid(card).into();
                    }
                }
                event
            };
            w.record(entry, line, event);
            // One damage event owns every loss. Their public captions link
            // to the hit, including when a subroutine caused the damage.
            for &card in lost {
                w.annotation(captions::trash(Some(card), None));
            }
            return;
        }
        Fact::Removed {
            card,
            from,
            public,
            announce,
        } => {
            let owner = card.print.card().side;
            let mut event = json!({"kind":"remove","side":owner,"zone":from.zone()});
            if *public || w.named(*card).is_some() {
                event["id"] = card.print.name().into();
                event["uid"] = w.uid(*card).into();
            }
            if let Some(site) = from.origin(owner) {
                event["from"] = site.into();
            }
            if *public && *announce {
                let msg =
                    json!({"key":"Removed {card} from the game","args":{"card":title(*card)}});
                return w.record(entry, row("other", None, msg), event);
            }
            return w.silent(entry, event);
        }
        Fact::Resolved { card, removed, .. } => {
            let Some(source) = origin.filter(|source| source == card) else {
                // A private play or a legacy suspended instruction may not
                // have an authorized physical announcement for this viewer.
                w.partial();
                return;
            };
            let destination = if *removed { "removed" } else { "discard" };
            return w.silent(
                entry,
                json!({"kind":"resolve","side":source.print.card().side,
                "id":source.print.name(), "uid":w.uid(source), "destination":destination}),
            );
        }
        Fact::Discard { side, count } => {
            let message =
                json!({"key":format!("{} discards {{n}}", seat(*side)),"args":{"n":count}});
            let mut line = lower(row("other", Some(*side), message));
            line["cause"] = rule("turn");
            (line, json!({"kind":"discard","side":side,"count":count}))
        }
        Fact::Sabotage { source, hq, cards } => {
            let rd = cards.len().saturating_sub(*hq);
            let mut event = json!({"kind":"sabotage","side":"corp","hq":hq,"rd":rd});
            if viewer == Side::Corp {
                event["ids"] = json!(cards.iter().map(|id| id.name()).collect::<Vec<_>>());
            }
            let mut args = json!({"0":{"key":"Sabotage {n}", "args":{"n":cards.len()}}});
            let mut next = 1;
            for (n, server) in [(*hq, "HQ"), (rd, "R&D")] {
                if n > 0 {
                    args[next.to_string()] =
                        json!({"key":"{n} from {server}","args":{"n":n,"server":{"key":server}}});
                    next += 1;
                }
            }
            if let Some(id) = source {
                event["source"] = id.name().into();
                args[next.to_string()] = printed_title(*id);
            }
            args["separator"] = " · ".into();
            (
                row(
                    "other",
                    Some(Side::Corp),
                    json!({"key":"@join","args":args}),
                ),
                event,
            )
        }
        Fact::RunStarted(server) => {
            let mut event = json!({"kind":"run","side":"runner","start":{"server":server}});
            if let Some(source) = origin {
                event["start"]["sourceId"] = source.print.name().into();
                event["start"]["sourceUid"] = w.uid(source).into();
            }
            (
                row(
                    "run",
                    Some(Side::Runner),
                    attributed(
                        json!({"key":"Runner runs {server}","args":{"server":site(server)}}),
                        origin,
                    ),
                ),
                event,
            )
        }
        Fact::BreachReplaced {
            server,
            target,
            power,
        } => {
            let Some(card) = origin else {
                return w.partial();
            };
            let mut replacement = json!({"server":server,
                "source":{"id":card.print.name(),"uid":w.uid(card)}});
            let operation = if let Some(target) = target {
                replacement["target"] = target.id().into();
                json!({"key":"Breach {server} instead of {server2}",
                    "args":{"server":site(target.id()),"server2":site(server)}})
            } else {
                json!({"key":"Replaces the breach of {server}","args":{"server":site(server)}})
            };
            let mut args = json!({"0":title(card),"1":operation,"separator":" · "});
            if *power > 0 {
                let key = if *power == 1 {
                    "{n} power counter"
                } else {
                    "{n} power counters"
                };
                args["2"] = json!({"key":"{counter} to reorder {server}",
                    "args":{"counter":{"key":key,"args":{"n":power}},"server":site(server)}});
            }
            (
                row(
                    "other",
                    Some(Side::Runner),
                    json!({"key":"@join","args":args}),
                ),
                json!({"kind":"run","side":"runner","replacement":replacement}),
            )
        }
        Fact::Encountered(ice) => (
            row(
                "ice",
                Some(Side::Runner),
                json!({"key":"Encounter {card}","args":{"card":title(*ice)}}),
            ),
            json!({"kind":"run","side":"runner"}),
        ),
        Fact::SuccessfulRun(server) => (
            row(
                "run",
                Some(Side::Runner),
                json!({"key":"Successful run on {server}","args":{"server":site(server)}}),
            ),
            json!({"kind":"successfulRun","remote":server.starts_with("remote"),
                "outcome":{"kind":"success", "server":server, "iceAhead":0}}),
        ),
        Fact::RunEnded {
            stopped,
            ice_ahead,
            via,
            ..
        } => {
            let mut line = captions::run_end(entry);
            let event = if let Some((server, reason)) = stopped {
                let mut result =
                    json!({"kind":reason.name(), "server":server, "iceAhead":ice_ahead});
                if let Some(card) = via {
                    result["sourceUid"] = w.uid(*card).into();
                    result["sourceId"] = card.print.name().into();
                } else if reason.name() == "jack" {
                    line["cause"] = rule("jack-out");
                }
                json!({"kind":"run","side":"runner","outcome":result})
            } else {
                json!({"kind":"effect","type":"runEnd"})
            };
            (line, event)
        }
        Fact::Accessed {
            card,
            from,
            index,
            total,
            public,
        } => {
            let mut event = json!({"kind":"run","side":"runner"});
            if !*public && !w.discloses(Side::Runner) {
                return;
            }
            let line = {
                // Access discloses the print, never a handle for tracking
                // that copy in a central pile, even when both seats see it.
                event["access"] = json!({"id":card.print.name(),"from":from,"index":index});
                if let Some(total) = total {
                    event["access"]["total"] = (*total).into();
                }
                row(
                    "run",
                    Some(Side::Runner),
                    json!({"key":"Access {card}","args":{"card":title(*card)}}),
                )
            };
            (line, event)
        }
        Fact::RemainingArchives { cards, .. } => remaining_archives(cards.len()),
        Fact::ExtraAccess(n) => {
            let key = if *n == 1 {
                "Runner gains {n} extra access"
            } else {
                "Runner gains {n} extra accesses"
            };
            let msg = attributed(json!({"key":key,"args":{"n":n}}), origin);
            w.reminder(entry, row("run", Some(Side::Runner), msg));
            return;
        }
        Fact::ForcedChoice { side, id, prompt } => {
            if w.discloses(*side) {
                let msg = trace7_live::manual::view::forced_choice(*prompt, *id);
                w.reminder(entry, row("other", None, msg));
            }
            return;
        }
        Fact::StealDeclined { id, restrictions } => {
            if w.discloses(Side::Runner) {
                let msg = trace7_live::manual::view::steal_declined(*id, restrictions);
                let side = if restrictions.is_empty() {
                    Side::Runner
                } else {
                    Side::Corp
                };
                let mut line = row("other", Some(side), msg);
                line["cause"] = rule("access");
                w.report.caption(line);
            }
            return;
        }
        Fact::AccessEnded => return,
        Fact::ArchivesRevealed => {
            let Some(r) = archives::entry(game.archives_revealed()) else {
                return;
            };
            let r = playback::messages::line(r).expect("public archives reveal");
            w.flipped();
            w.report.caption(r);
            return;
        }
        Fact::HostedFaceup { card, host } => {
            let message = json!({"key":"{card} hosts {card2}",
                "args":{"card":title(*host),"card2":title(*card)}});
            let line = row("other", Some(host.print.card().side), message);
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"move","uid":w.uid(*card),"host":w.uid(*host)}));
            return;
        }
        Fact::RootMoved { card, server } => {
            let uid = w.uid(*card);
            let public = w.named(*card).is_some() && w.stayed_rezzed(*card);
            let r = if public {
                row(
                    "other",
                    Some(Side::Corp),
                    json!({"key":"{card} moves to {server}",
                    "args":{"card":title(*card),"server":site(server)}}),
                )
            } else {
                masked(w)
            };
            w.record(entry, r, json!({"kind":"effect","type":"board"}));
            if public {
                w.detail(json!({"kind":"move","uid":uid}));
            }
            return;
        }
        Fact::Counter {
            card, kind, delta, ..
        } => return counter(w, game, entry, *card, *kind, *delta),
        Fact::ScoreLeft {
            reason: trace7_live::manual::ScoreExit::Exchange | trace7_live::manual::ScoreExit::Move,
            ..
        } => return,
        Fact::Scored {
            card, side, points, ..
        }
        | Fact::AddedToScore {
            card, side, points, ..
        }
        | Fact::ScoreLeft {
            card, side, points, ..
        } => {
            let kind = match (&entry.fact, card.print.card().points, side) {
                (Fact::ScoreLeft { .. }, _, _) => "forfeit",
                (Fact::AddedToScore { .. }, _, _) | (_, None, _) => "addToScore",
                (_, _, Side::Runner) => "steal",
                _ => "score",
            };
            let mut event = json!({"kind":kind,"side":side,"points":points});
            if let Some(uid) = w.named(*card) {
                event["id"] = card.print.name().into();
                event["uid"] = uid.into();
                if let Fact::Scored { from, .. }
                | Fact::AddedToScore {
                    from: Some(from), ..
                } = &entry.fact
                    && let Some(server) = from.origin(card.print.card().side)
                {
                    event["from"] = server.into();
                }
                (captions::score(*card, *side, *points, kind, origin), event)
            } else {
                (masked(w), event)
            }
        }
        Fact::Trash {
            card, from, faceup, ..
        } => {
            let side = card.print.card().side;
            let uid = w.uid(*card);
            let mut event = json!({"kind":"trash","side":side,"zone":from.zone()});
            if let Some(server) = from.origin(side) {
                event["from"] = server.into();
            }
            let known = *faceup || w.named(*card).is_some();
            if matches!(
                from,
                trace7_live::manual::Location::Installed(_) | trace7_live::manual::Location::Hosted
            ) || (matches!(from, trace7_live::manual::Location::Hand) && viewer == side)
            {
                event["uid"] = uid.into();
            }
            if known {
                event["id"] = card.print.name().into();
            }
            if side == Side::Corp
                && viewer == side
                && matches!(from, trace7_live::manual::Location::Deck)
            {
                // The owner sees this print in Archives, even though
                // trashing it directly from R&D never exposed a handle.
                event["id"] = card.print.name().into();
                event["facedown"] = (!faceup).into();
            }
            let mut line = captions::trash(
                faceup.then_some(*card),
                origin.filter(|s| s.uid != card.uid),
            );
            if matches!(entry.origin.cause, Cause::Access(source) if source.uid == card.uid) {
                line["cause"] = rule("access-trash");
            }
            (line, event)
        }
        Fact::Rezzed { card, .. } | Fact::Derezzed { card, .. } => {
            // The flip itself discloses the print. Only a handle actually
            // present in this viewer's historical position may animate it.
            let (verb, side, message) = match &entry.fact {
                Fact::Rezzed { paid, .. } => (
                    "rez",
                    Side::Corp,
                    json!({
                        "key":"Corp rezzes {card} for {credits}",
                        "args":{"card":title(*card),"credits":credit_message(paid.unsigned_abs())}
                    }),
                ),
                Fact::Derezzed { by, .. } => (
                    "derez",
                    *by,
                    json!({
                        "key": if by.is_corp() { "Corp derezzes {card}" } else { "{card} derezzed" },
                        "args":{"card":title(*card)}
                    }),
                ),
                _ => unreachable!(),
            };
            let via = origin.filter(|source| source.uid != card.uid);
            let kind = if verb == "rez" && card.print.card().kind == trace7_live::manual::Kind::Ice
            {
                "ice"
            } else {
                "other"
            };
            let mut line = row(kind, Some(side), attributed(message, via));
            if verb == "rez" && via.is_none() {
                line["cause"] = rule("rez");
            }
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            let uid = w.uid(*card);
            if w.visible_slot(*card) {
                w.detail(json!({"kind":verb, "uid":uid}));
            }
            return;
        }
        Fact::DeckOrder {
            side,
            actor,
            bottom,
            public,
        } => {
            let card = public.map_or_else(|| language::msg("a card"), printed_title);
            let position = if *bottom {
                "on the bottom of"
            } else {
                "on top of"
            };
            let msg = match side {
                Side::Corp => json!({
                    "key":format!("{} puts {{card}} {position} {{server}}",seat(*actor)),
                    "args":{"card":card,"server":site("rd")}
                }),
                Side::Runner => json!({
                    "key":format!("Runner puts {{card}} {position} the stack"),
                    "args":{"card":card}
                }),
            };
            (
                row("other", Some(*actor), attributed(msg, origin)),
                json!({"kind":"order","side":side}),
            )
        }
        Fact::IdentityFace { identity, face } => {
            let id = identity.print;
            let title = id
                .card()
                .faces
                .get(usize::from(*face) - 1)
                .map_or(&id.card().title, |f| &f.title);
            let message = json!({"key":"@join","args":{"0":{"key":"Identity"},"1":{"key":"@card","args":{"0":title,"id":id,"face":face}},"separator":" · "}});
            let mut line = row("other", None, message);
            line["cause"] = json!({"kind":"card","id":id,"uid":w.uid(*identity),"face":face});
            (line, json!({"kind":"effect","type":"board"}))
        }
        Fact::IdentityChanged(card) => (
            row("other", Some(card.print.card().side), title(*card)),
            json!({"kind":"effect","type":"board"}),
        ),
        Fact::Played { card, from, .. } | Fact::Installed { card, from, .. } => {
            let side = card.print.card().side;
            let zone = from.zone();
            let mut event = if let Fact::Installed {
                hand, host, swap, ..
            } = &entry.fact
            {
                let mut event = json!({"kind":"install","side":side});
                // Even on an explicit HQ swap the incoming pile belongs
                // to the owner. The public return is reported separately.
                let private = if swap.is_some() {
                    w.discloses(side)
                } else {
                    viewer == side
                };
                if private
                    || swap.is_none() && matches!(zone, "hand" | "deck" | "discard" | "hosted")
                {
                    event["zone"] = zone.into();
                }
                if private && let Some(previous) = hand {
                    event["handUid"] = w.uid(*previous).into();
                }
                if let Some(host) = host
                    && w.visible_slot(*host)
                {
                    event["host"] = w.uid(*host).into();
                }
                if let Some(grant) = origin.filter(|s| s.uid != card.uid) {
                    event["source"] = grant.print.name().into();
                }
                event
            } else {
                json!({"kind":"play","side":side,"zone":zone})
            };
            let uid = w.uid(*card);
            if w.visible_slot(*card) {
                event["uid"] = uid.into();
            }
            let visible = match &entry.fact {
                Fact::Installed { public, .. } => *public || viewer == side,
                _ => w.named(*card).is_some(),
            };
            if visible {
                event["id"] = card.print.name().into();
                event["uid"] = uid.into();
            }
            let line = match &entry.fact {
                Fact::Installed {
                    server,
                    swap,
                    public,
                    ..
                } => captions::install(*card, swap.is_some(), server.as_deref(), *public, origin)
                    .unwrap_or_else(|| masked(w)),
                Fact::Played { click_cost, .. } if w.named(*card).is_some() => {
                    let mut line = lower(row(
                        "other",
                        Some(side),
                        json!({"key":format!("{} plays {{card}}",seat(side)),"args":{"card":title(*card)}}),
                    ));
                    if *click_cost > 0 {
                        event["clickCost"] = (*click_cost).into();
                    }
                    if entry.origin.cause == Cause::Play(*card) {
                        line["cause"] = rule("play");
                    }
                    line
                }
                _ => masked(w),
            };
            (line, event)
        }
        Fact::Boost {
            source,
            ice,
            from,
            to,
            matched,
        } => {
            let mut boost = json!({"source":w.uid(*source), "ice":w.uid(*ice),
                "from":from, "to":to});
            if let Some(value) = matched {
                boost["matched"] = (*value).into();
            }
            return w.silent(entry, json!({"kind":"run","side":"runner","boost":boost}));
        }
        Fact::Broken {
            source,
            ice,
            indices,
            live,
            full,
            paid,
        } => {
            let mut event = json!({"kind":"run","side":"runner"});
            let line = if let (Some(uid), Some(target)) =
                (w.public_uid(*source), w.public_uid(*ice))
            {
                event["break"] = json!({"source":{"uid":uid,"id":source.print.name()},
                    "ice":{"uid":target,"id":ice.print.name()}, "indices":indices,"live":live,"full":full});
                let key = if indices.len() == 1 {
                    "{card} breaks {n} subroutine"
                } else {
                    "{card} breaks {n} subroutines"
                };
                let label = if source.uid == ice.uid {
                    json!({"key":"Runner"})
                } else {
                    title(*source)
                };
                let mut message = json!({"key":key,"args":{"card":label,"n":indices.len()}});
                if *paid > 0 {
                    message = json!({"key":"@join","args":{"0":message,"separator":" · ",
                        "1":{"key":"{credits}","args":{"credits":credit_message(*paid)}}}});
                }
                row("ice", Some(Side::Runner), message)
            } else {
                masked(w)
            };
            (line, event)
        }
        Fact::Psi(p) => {
            let Some(event) = trace7_live::manual::view::psi_result(game, *p) else {
                w.partial();
                return;
            };
            let outcome = if p.corp == p.runner {
                "Psi bids match"
            } else {
                "Psi bids differ"
            };
            let msg = json!({"key":"@join","args":{"separator":" · ","0":title(p.source),
                "1":language::msg(outcome),
                "2":{"key":"Corp {credits} / Runner {credits2}","args":{
                    "credits":credit_message(p.corp.into()),"credits2":credit_message(p.runner.into())}}}});
            let kind = if p.source.print.card().kind == trace7_live::manual::Kind::Ice {
                "ice"
            } else {
                "other"
            };
            (row(kind, Some(p.source.print.card().side), msg), event)
        }
        Fact::Trace(t) => {
            let Some(event) = trace7_live::manual::view::trace_result(game, *t) else {
                w.partial();
                return;
            };
            let (n, n2) = (t.strength(), t.resistance());
            let outcome = match n.cmp(&n2) {
                std::cmp::Ordering::Greater => language::msg("Trace successful"),
                std::cmp::Ordering::Less => language::msg("Runner evades"),
                std::cmp::Ordering::Equal => json!({"key":"@join","args":{
                    "0":language::msg("Tie"),"1":language::msg("Runner evades"),"separator":" · "}}),
            };
            let msg = json!({"key":"@join","args":{"separator":" · ","0":title(t.source),
                "1":{"key":"Trace {n} vs link {n2}","args":{"n":n,"n2":n2}},
                "2":outcome,
                "3":{"key":"Corp paid {credits} / Runner paid {credits2}","args":{
                    "credits":credit_message(t.corp.unsigned_abs()),"credits2":credit_message(t.runner.unsigned_abs())}}}});
            let kind = if t.source.print.card().kind == trace7_live::manual::Kind::Ice {
                "ice"
            } else {
                "other"
            };
            (row(kind, Some(t.source.print.card().side), msg), event)
        }
        Fact::Fired {
            index, replaced_by, ..
        } => {
            let text = trace7_live::manual::view::fired_message(game, entry.id)
                .unwrap_or_else(|| playback::literal(&format!("Subroutine {} fires", index + 1)));
            let message = if let Some(ice) = origin {
                json!({"key":"@join","args":{"0":title(ice),"1":text,"separator":" · "}})
            } else {
                text
            };
            let mut event = json!({"kind":"run","side":"corp"});
            if let Some(card) = replaced_by {
                event["replacedBy"] =
                    json!({"id":card.print.name(),"uid":game.journal_handle(*card)});
            }
            (row("ice", Some(Side::Corp), message), event)
        }
    };
    w.record(entry, r, event);
}

/// A debit and the public result it buys share one receipt. Use a
/// matching invocation and actual effect, never proximity across abilities.
fn purchase<'a>(
    entry: &JournalEntry,
    t: Transaction,
    later: &'a [JournalEntry],
) -> Option<&'a JournalEntry> {
    use trace7_live::manual::Rule;
    later.iter().find(|result| {
        if entry.origin != result.origin {
            return false;
        }
        if let Some(purpose) = t.purpose {
            if let PaymentReason::Rez(target) = purpose {
                return matches!(result.fact, Fact::Rezzed { card, paid:1.. } if card==target);
            }
            return matches!(
                (purpose, &result.fact),
                (PaymentReason::Trace, Fact::Trace(_))
                    | (PaymentReason::Psi, Fact::Psi(_))
                    | (PaymentReason::Break, Fact::Broken { paid: 1.., .. })
            );
        }
        match (entry.origin.cause, &result.fact) {
            (Cause::Play(source), Fact::Played { card, .. }) => {
                *card == source && source.print.card().side == t.side
            }
            (Cause::Card(source), Fact::Rezzed { card, paid }) => {
                source.uid == card.uid && t.side == Side::Corp && *paid > 0
            }
            (_, Fact::Installed { card, .. }) => card.print.card().side == t.side,
            (
                Cause::Rule(Rule::Action),
                Fact::Counter {
                    kind: CounterKind::Advancement,
                    delta: 1,
                    ..
                },
            ) => t.side == Side::Corp,
            _ => false,
        }
    })
}

fn counter(
    w: &mut Writer<'_>,
    game: &trace7_live::manual::Game,
    entry: &JournalEntry,
    card: Source,
    kind: CounterKind,
    delta: i16,
) {
    let label = match kind {
        CounterKind::Credits => "credit",
        CounterKind::Agenda => "agenda",
        CounterKind::Advancement => "advancement",
        CounterKind::BadPublicity => "badPub",
        CounterKind::Power => "power",
        CounterKind::Virus => "virus",
    };
    let uid = w.uid(card);
    let initial = w.initial_balance(entry);
    if !initial && kind == CounterKind::Credits && w.silent_balance(entry, card, delta) {
        return;
    }
    if !initial {
        let line = if w.named(card).is_some() || w.visible_slot(card) {
            captions::counter(w, game, entry, label)
        } else {
            masked(w)
        };
        w.record(entry, line, json!({"kind":"effect","type":"board"}));
    }
    if matches!(kind, CounterKind::Credits) {
        w.resource(
            entry,
            card.print.card().side,
            "storedCredits",
            delta,
            Some(card),
            false,
        );
    } else if w.named(card).is_some() || w.visible_slot(card) {
        let mut detail = json!({"kind":"counter","counter":label,"uid":uid,"amount":delta});
        if initial {
            detail["initial"] = true.into();
        }
        w.detail(detail);
        if matches!(kind, CounterKind::Advancement) && delta > 0 {
            w.placement(entry, uid, delta);
        }
    }
}
