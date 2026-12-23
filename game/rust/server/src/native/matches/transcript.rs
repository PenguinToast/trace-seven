//! The causal journal records facts in resolution order, including automatic
//! priority passes. A choice caption is only a fallback for an otherwise
//! silent command. Never parse it to recover, label or authorize a fact.
use super::{
    ManualMatch, Side,
    events::Events,
    language, playback,
    receipts::{Report, Writer, archives, rule, title},
};
use serde_json::{Value, json};
use trace7_live::manual::{
    CounterKind, DamageType, JournalEntry, Occurrence as Fact, Phase, Pool, Source, Transaction,
};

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

fn draw(side: Side, n: u64, source: Option<Source>) -> Value {
    let noun = if n == 1 { "card" } else { "cards" };
    let msg = json!({"key":format!("{} draws {{n}} {noun}",seat(side)),"args":{"n":n}});
    lower(row("other", Some(side), attributed(msg, source)))
}

fn site(id: &str) -> Value {
    match id.strip_prefix("remote") {
        Some(n) => json!({"key":"Server {n}","args":{"n":n}}),
        None => language::msg(&language::server_label(id)),
    }
}

fn masked() -> Value {
    row("other", None, language::msg("Opponent decision"))
}

pub(super) fn lines(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    caption: String,
    view: &Value,
    events: &Events,
) -> Vec<String> {
    render(game, viewer, actor, kind, caption, view, events)
        .rows
        .into_iter()
        .map(|mut row| row["raw"].take().as_str().unwrap().to_string())
        .collect()
}

pub(super) fn render(
    game: &ManualMatch,
    viewer: Side,
    actor: Side,
    kind: &str,
    caption: String,
    view: &Value,
    events: &Events,
) -> Report {
    let state = game.trusted_game();
    let mut w = Writer::new(state, kind, events, viewer);
    if kind == "preference" {
        return w.report;
    }
    match kind {
        "keep" | "mulligan" => {
            let verb = if kind == "keep" {
                "keeps their hand"
            } else {
                "takes a mulligan"
            };
            let mut r = lower(row(
                "other",
                Some(actor),
                language::msg(&format!("{} {verb}", seat(actor))),
            ));
            r["cause"] = rule("setup");
            if kind == "mulligan" {
                w.record(None, r, json!({"kind":"mulligan","side":actor}));
            } else {
                w.report.rows.push(r);
            }
        }
        "opening" | "continue" | "end-turn" | "pass" => (),
        "select" if state.phase == Phase::Discard || !state.revealed.is_empty() => (),
        _ if events.journal.is_empty() && !caption.is_empty() => {
            w.plain(caption);
            w.partial();
        }
        _ => (),
    }
    for entry in &events.journal {
        fact(&mut w, viewer, view, entry);
    }
    if !matches!(kind, "opening" | "concede") {
        for who in [Side::Corp, Side::Runner] {
            for group in state.looks[who as usize].chunk_by(|a, b| a.0 == b.0) {
                w.plain(if viewer == who {
                    let zone = if group[0].0 == Side::Corp {
                        "R&D"
                    } else {
                        "stack"
                    };
                    let titles = group
                        .iter()
                        .map(|(_, id)| id.card().title.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("Top of {zone} · {titles}")
                } else {
                    "Opponent decision".into()
                });
            }
        }
        for print in &state.revealed {
            let c = print.card();
            w.plain(format!("{} reveals {}", c.side.name(), c.title));
        }
    }
    w.report
}

fn credits(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction) {
    let payment = t.is_payment();
    let n = t.delta.unsigned_abs();
    let verb = if payment {
        "pays"
    } else if t.delta > 0 {
        "gains"
    } else {
        "loses"
    };
    let credits = if n == 1 { "{n} credit" } else { "{n} credits" };
    let msg = json!({"key":format!("{} {verb} {{credits}}",seat(t.side)),
        "args":{"credits":{"key":credits,"args":{"n":n}}}});
    let r = lower(row(
        "economy",
        Some(t.side),
        attributed(msg, w.origin(entry)),
    ));
    let kind = if payment { "payment" } else { "gain" };
    w.record(Some(entry), r, json!({"kind":"effect","type":kind}));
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
    w.resource(entry, t.side, pool, t.delta, None, payment);
}

fn fact(w: &mut Writer<'_>, viewer: Side, view: &Value, entry: &JournalEntry) {
    let origin = w.origin(entry);
    let (r, event) = match &entry.fact {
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
            (r, json!({"kind":"turn","turn":turn,"side":side}))
        }
        Fact::Draw { side, count } => {
            let mut event = json!({"kind":"draw","side":side,"count":count});
            if let Some(source) = origin {
                event["source"] = source.print.name().into();
            }
            (draw(*side, *count, origin), event)
        }
        Fact::Credits(t) => return credits(w, entry, *t),
        Fact::Tags { by, delta } => {
            let n = delta.unsigned_abs();
            let key = if *delta > 0 {
                "Runner takes {tags}"
            } else if *by == Side::Corp {
                "Corp removes {tags}"
            } else {
                "Runner removes {tags}"
            };
            let noun = if n == 1 { "{n} tag" } else { "{n} tags" };
            let message = json!({"key":key,"args":{"tags":{"key":noun,"args":{"n":n}}}});
            let mut line = row("tags", Some(*by), attributed(message, origin));
            line["tagChange"] = if *delta > 0 { "gain" } else { "loss" }.into();
            w.record(Some(entry), line, json!({"kind":"effect","type":"tags"}));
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
            w.record(Some(entry), line, json!({"kind":"effect","type":"badPub"}));
            return w.resource(entry, Side::Corp, "badPub", *delta, None, false);
        }
        Fact::Damage {
            kind,
            amount,
            lethal,
            lost,
        } => {
            let ty = match kind {
                DamageType::Meat => "meat",
                DamageType::Net => "net",
                DamageType::Core => "core",
            };
            let message = json!({"key":"Runner suffers {damage}", "args":{"damage":{
                "key":format!("{{n}} {ty} damage"), "args":{"n":amount}
            }}});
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
                }
                event
            };
            (line, event)
        }
        Fact::Discard { side, count } => {
            let text = format!("{} discards {count}", side.name());
            (
                row("other", Some(*side), playback::literal(&text)),
                json!({"kind":"discard","side":side,"count":count}),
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
                    json!({"key":"Runner runs {server}","args":{"server":site(server)}}),
                ),
                event,
            )
        }
        Fact::SuccessfulRun(server) => (
            row(
                "run",
                Some(Side::Runner),
                json!({"key":"Successful run on {server}","args":{"server":site(server)}}),
            ),
            json!({"kind":"successfulRun","remote":server.starts_with("remote")}),
        ),
        Fact::RunEnded { successful } => (
            row(
                "run",
                Some(Side::Runner),
                language::msg(if *successful {
                    "Run ends · successful"
                } else {
                    "Run ends"
                }),
            ),
            json!({"kind":"effect","type":"runEnd"}),
        ),
        Fact::Accessed {
            card,
            from,
            index,
            total,
            public,
        } => {
            let mut event = json!({"kind":"run","side":"runner"});
            let line = if *public || viewer == Side::Runner {
                // Access discloses the print, never a handle for tracking
                // that copy in a central pile, even when both seats see it.
                event["access"] = json!({"id":card.print.name(),"from":from,"index":index});
                if let Some(total) = total {
                    event["access"]["total"] = (*total).into();
                }
                row(
                    "run",
                    Some(Side::Runner),
                    attributed(
                        json!({"key":"Access {card}","args":{"card":title(*card)}}),
                        origin.filter(|s| s.uid != card.uid),
                    ),
                )
            } else {
                masked()
            };
            (line, event)
        }
        Fact::RemainingArchives { cards, .. } => {
            let key = if cards.len() == 1 {
                "Access {n} remaining card in {server}"
            } else {
                "Access {n} remaining cards in {server}"
            };
            (
                row(
                    "run",
                    Some(Side::Runner),
                    json!({"key":key,"args":{"n":cards.len(),"server":site("archives")}}),
                ),
                json!({"kind":"run","side":"runner"}),
            )
        }
        Fact::AccessEnded => return,
        Fact::ArchivesRevealed => {
            let Some(r) = archives::entry(view) else {
                return;
            };
            let r = playback::messages::line(r).expect("public archives reveal");
            w.flipped();
            (r, json!({"kind":"effect","type":"board"}))
        }
        Fact::RootMoved { card, server } => {
            let uid = w.uid(*card);
            let public = w.named(*card).is_some()
                && w.seat.previous(uid).is_some_and(|s| s.rezzed)
                && w.seat.current(uid).is_some_and(|s| s.rezzed);
            let r = if public {
                row(
                    "other",
                    Some(Side::Corp),
                    json!({"key":"{card} moves to {server}",
                    "args":{"card":title(*card),"server":site(server)}}),
                )
            } else {
                masked()
            };
            w.record(Some(entry), r, json!({"kind":"effect","type":"board"}));
            if public {
                w.detail(json!({"kind":"move","uid":uid}));
            }
            return;
        }
        Fact::Counter {
            card,
            kind,
            delta,
            remaining,
        } => return counter(w, entry, *card, *kind, *delta, *remaining),
        Fact::ScoreLeft {
            reason: trace7_live::manual::ScoreExit::Exchange | trace7_live::manual::ScoreExit::Move,
            ..
        } => return,
        Fact::Scored {
            card, side, points, ..
        }
        | Fact::AddedToScore { card, side, points }
        | Fact::ScoreLeft {
            card, side, points, ..
        } => {
            let (kind, verb) = match (&entry.fact, card.print.card().points, side) {
                (Fact::ScoreLeft { .. }, _, _) => ("forfeit", "forfeits"),
                (Fact::AddedToScore { .. }, _, _) | (_, None, _) => ("addToScore", "adds to score"),
                (_, _, Side::Runner) => ("steal", "steals"),
                _ => ("score", "scores"),
            };
            let mut event = json!({"kind":kind,"side":side,"points":points});
            if let Some(uid) = w.named(*card) {
                event["id"] = card.print.name().into();
                event["uid"] = uid.into();
                if let Fact::Scored { from, .. } = &entry.fact
                    && let Some(server) = from.origin(card.print.card().side)
                {
                    event["from"] = server.into();
                }
                (
                    row(
                        "other",
                        Some(*side),
                        json!({"key":format!("{} {verb} {{card}}",seat(*side)),"args":{"card":title(*card)}}),
                    ),
                    event,
                )
            } else {
                (masked(), event)
            }
        }
        Fact::Trash { card, from, .. } => {
            let side = card.print.card().side;
            let uid = w.uid(*card);
            let mut event = json!({"kind":"trash","side":side,"zone":from.zone()});
            if let Some(server) = from.origin(side) {
                event["from"] = server.into();
            }
            let known = w.named(*card).is_some();
            if matches!(
                from,
                trace7_live::manual::Location::Installed(_) | trace7_live::manual::Location::Hosted
            ) || (matches!(from, trace7_live::manual::Location::Hand) && viewer == side)
            {
                event["uid"] = uid.into();
            }
            if known {
                event["id"] = card.print.name().into();
                (
                    row(
                        "other",
                        None,
                        json!({"key":"Trashed {card}","args":{"card":title(*card)}}),
                    ),
                    event,
                )
            } else {
                (masked(), event)
            }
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
                        "args":{"card":title(*card),"credits":language::credits(*paid as u64)}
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
            let line = row(kind, Some(side), attributed(message, via));
            w.record(Some(entry), line, json!({"kind":"effect","type":"board"}));
            let uid = w.uid(*card);
            if w.seat.visible_slot(uid) {
                w.detail(json!({"kind":verb, "uid":uid}));
            }
            return;
        }
        Fact::Played(card) | Fact::Installed(card) => {
            let side = card.print.card().side;
            let (kind, verb) = if matches!(entry.fact, Fact::Installed(_)) {
                ("install", "installs")
            } else {
                ("play", "plays")
            };
            let mut event = json!({"kind":kind,"side":side});
            let uid = w.uid(*card);
            if w.seat.visible_slot(uid) {
                event["uid"] = uid.into();
            }
            if let Some(uid) = w.named(*card) {
                event["id"] = card.print.name().into();
                event["uid"] = uid.into();
                (
                    row(
                        "other",
                        Some(side),
                        json!({"key":format!("{} {verb} {{card}}",seat(side)),"args":{"card":title(*card)}}),
                    ),
                    event,
                )
            } else {
                (masked(), event)
            }
        }
        Fact::Broken {
            source,
            ice,
            indices,
            live,
            full,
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
                row(
                    "ice",
                    Some(Side::Runner),
                    json!({"key":key,"args":{"card":label,"n":indices.len()}}),
                )
            } else {
                masked()
            };
            (line, event)
        }
        Fact::Fired { index, .. } => {
            let text = playback::literal(&format!("Subroutine {} fires", index + 1));
            (
                row("ice", Some(Side::Corp), attributed(text, origin)),
                json!({"kind":"run","side":"corp"}),
            )
        }
    };
    w.record(Some(entry), r, event);
}

fn counter(
    w: &mut Writer<'_>,
    entry: &JournalEntry,
    card: Source,
    kind: CounterKind,
    delta: i16,
    remaining: i16,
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
    let line = if w.named(card).is_some() {
        let sign = if delta < 0 { "−" } else { "+" };
        let n = delta.unsigned_abs();
        let noun = if n == 1 { "counter" } else { "counters" };
        let text = format!("{sign}{n} {label} {noun} ({remaining} total)");
        row(
            "other",
            None,
            json!({"key":"@join","args":{"0":title(card),"1":playback::literal(&text),"separator":" · "}}),
        )
    } else {
        masked()
    };
    w.record(Some(entry), line, json!({"kind":"effect","type":"board"}));
    if matches!(kind, CounterKind::Credits) {
        w.resource(
            entry,
            card.print.card().side,
            "storedCredits",
            delta,
            Some(card),
            false,
        );
    } else if w.named(card).is_some() || w.seat.visible_slot(uid) {
        w.detail(json!({"kind":"counter","counter":label,"uid":uid,"amount":delta}));
        if matches!(kind, CounterKind::Advancement) && delta > 0 {
            w.placement(uid, delta);
        }
    }
}
