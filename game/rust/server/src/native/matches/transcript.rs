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
use trace7_live::manual::cards::{Removal, TranscriptStyle, definition};
pub(super) use trace7_live::manual::view::identity_title;
use trace7_live::manual::view::printed_title;
use trace7_live::manual::{
    BypassCharge, Cause, CounterKind, DamageType, JournalEntry, Occurrence as Fact, PaymentReason,
    Pool, Source, Transaction,
};

mod captions;
mod moves;
#[cfg(test)]
mod tests;

fn removal_line(card: Source, reason: Removal) -> Option<Value> {
    let (key, side) = match reason {
        Removal::Cleanup => return None,
        Removal::LeaveGame => ("{card} leaves the game", Some(card.print.card().side)),
        Removal::RemoveTarget | Removal::ReplaceTrash => ("Removed {card} from the game", None),
    };
    Some(row(
        "other",
        side,
        json!({"key":key,"args":{"card":title(card)}}),
    ))
}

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
    attributed_on_face(msg, source, 0)
}

fn attributed_on_face(msg: Value, source: Option<Source>, face: u8) -> Value {
    if let Some(c) = source {
        let name = if face == 0 {
            title(c)
        } else {
            identity_title(c.print, face)
        };
        json!({"key":"@join","args":{"0":msg,"1":name,"separator":" · "}})
    } else {
        msg
    }
}

fn click_message(n: u16) -> Value {
    let key = if n == 1 { "{n} click" } else { "{n} clicks" };
    json!({"key":key,"args":{"n":n}})
}

fn click_change(
    side: Side,
    amount: i16,
    spent: bool,
    next: bool,
    origin: Option<Source>,
    face: u8,
) -> Value {
    let verb = if spent {
        "spends"
    } else if amount > 0 {
        "gains"
    } else {
        "loses"
    };
    let n = amount.unsigned_abs();
    let suffix = if next { " next turn" } else { "" };
    let key = format!("{} {verb} {{clicks}}{suffix}", seat(side));
    let msg = json!({"key":key,"args":{"clicks":click_message(n)}});
    lower(row(
        "economy",
        Some(side),
        attributed_on_face(msg, origin, face),
    ))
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

// Select caption metadata only from the origin already disclosed to this
// viewer. An unseen source must not be identifiable from the punctuation.
fn style(visible: Option<Source>) -> &'static TranscriptStyle {
    visible
        .and_then(|source| definition(source.print))
        .map_or(&TranscriptStyle::STANDARD, |def| def.transcript)
}

pub(super) fn card_list(ids: &[trace7_live::manual::PrintId]) -> Value {
    joined_cards(ids, ", ")
}

fn joined_cards(ids: &[trace7_live::manual::PrintId], separator: &str) -> Value {
    if let [id] = ids {
        return printed_title(*id);
    }
    let mut args = json!({"separator":separator});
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
        if let Cause::Rule(trace7_live::manual::Rule::TrashResource { target, hq }) =
            entry.origin.cause
        {
            let paid = match entry.fact {
                Fact::Credits(t) if t.is_payment() => Some(t.delta.unsigned_abs()),
                Fact::Clicks { spent: true, .. } => Some(0),
                _ => None,
            };
            if let Some(price) = paid {
                let mut args = json!({"separator":" · ",
                    "0":{"key":"Corp spends {clicks} and {credits} to trash a resource",
                        "args":{"clicks":{"key":"{n} click","args":{"n":1}},"credits":credit_message(price)}},
                    "1":title(target)});
                if hq > 0 {
                    args["2"] = json!({"key":"Trash {0} from HQ","args":{"0":hq}});
                }
                let line = row(
                    "economy",
                    Some(Side::Corp),
                    json!({"key":"@join","args":args}),
                );
                w.record(entry, line, json!({"kind":"effect","type":"payment"}));
                w.detail(json!({"kind":"clicks","side":"corp","amount":-1}));
                if hq > 0 {
                    let extra=events.modifiers.iter().filter_map(|modifier| {
                        let trace7_live::manual::ModifierChange::TrashFromHand{receipt,source,count}=*modifier else {return None};
                        (receipt==entry.id).then(||json!({"key":"@join","args":{"separator":" · ","0":title(source),"1":{"key":"Trash {0} from HQ","args":{"0":count}}}}))
                    }).reduce(|a,b|json!({"key":"@join","args":{"separator":"\n","0":a,"1":b}}));
                    if let Some(extra) = extra {
                        w.detail(json!({"kind":"price","base":price,"paid":price,"parts":[],"extra":extra}));
                    }
                }
                if let Fact::Credits(t) = entry.fact {
                    credit_resources(&mut w, entry, t);
                }
                continue;
            }
        }
        if let Fact::Credits(t) = entry.fact {
            match t.purpose {
                Some(PaymentReason::FundingShare(_))
                    if bypass_result(entry, t, &events.journal[i + 1..]).is_none() =>
                {
                    continue;
                }
                Some(
                    PaymentReason::AvoidTag
                    | PaymentReason::Pump(_)
                    | PaymentReason::RunToll
                    | PaymentReason::ApproachToll(_)
                    | PaymentReason::PreventSubroutineEnd { .. }
                    | PaymentReason::AvoidDamage { .. }
                    | PaymentReason::Steal { .. }
                    | PaymentReason::Trash { .. },
                ) => {
                    receipt(&mut w, entry, t, &events.journal[i + 1..]);
                    continue;
                }
                _ => {}
            }
        }
        if let Fact::Credits(t) = entry.fact
            && t.is_payment()
        {
            let play = purchase(entry, t, &events.journal[i + 1..]);
            let mut funding = None;
            if let Pool::Hosted { card, .. } = t.pool
                && (t.purpose == Some(PaymentReason::Break)
                    || play.is_some_and(|p| matches!(p.fact, Fact::Bypassed { .. })))
                && w.named(card).is_some()
            {
                let msg = json!({"key":"Spent {credits} from {card}",
                    "args":{"credits":credit_message(t.delta.unsigned_abs()),"card":title(card)}});
                w.record(
                    entry,
                    row("economy", None, msg),
                    json!({"kind":"effect","type":"funding"}),
                );
                funding = w.funding_receipt();
            }
            if let Some(play) = play {
                charges.push((play.id, t, w.resource_count() + charges.len(), funding));
                continue;
            }
            // Even when the target prompt interrupts the break, the
            // public bank spend is complete and owns its own receipt.
            if let Some(funding) = funding {
                credit_resources(&mut w, entry, t);
                w.funding_without_target(funding);
                continue;
            }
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
        let joined_charge = charges.iter().any(|(owner, ..)| *owner == entry.id);
        fact(&mut w, viewer, state, entry, joined_charge);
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
            charges.retain(|&(owner, t, position, funding)| {
                if owner == entry.id {
                    credit_resources(&mut w, entry, t);
                    if let Some(funding) = funding {
                        w.link_funding(funding);
                    }
                    w.place_payment(position - pending);
                    false
                } else {
                    pending += 1;
                    true
                }
            });
        }
    }
    if let (Some(result), Some(reason)) = (state.result(), state.reason.as_deref())
        && let Some(line) = captions::result(result, reason)
    {
        w.report.caption(line);
    }
    // Deferred placements are silent and follow every caption, including
    // the result when a later instruction ended the game in this step.
    for entry in placements {
        moves::write(&mut w, entry);
    }
    w.clicks();
    w.stats();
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
            direct: false,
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

pub(super) fn join(mut parts: Vec<Value>) -> Value {
    if parts.len() == 1 {
        parts.remove(0)
    } else {
        let mut args = json!({"separator":" · "});
        for (i, part) in parts.into_iter().enumerate() {
            args[i.to_string()] = part;
        }
        json!({"key":"@join","args":args})
    }
}

fn credit_message(n: u16) -> Value {
    let key = if n == 1 { "{n} credit" } else { "{n} credits" };
    json!({"key":key,"args":{"n":n}})
}

/// One price has one event even when several accounts funded it. The
/// engine links each debit to that payment, independent of other effects.
fn receipt(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction, tail: &[JournalEntry]) {
    let accounts = || {
        std::iter::once(t).chain(tail.iter().filter_map(|e| match e.fact {
            Fact::Credits(part) if part.purpose == Some(PaymentReason::FundingShare(entry.id)) => {
                Some(part)
            }
            _ => None,
        }))
    };
    let total: u16 = accounts().map(|p| p.delta.unsigned_abs()).sum();
    let toll = w.run_toll(entry);
    let access = matches!(
        t.purpose,
        Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })
    );
    let source = if toll.is_some() {
        None
    } else if access {
        w.access_cost(entry)
    } else {
        w.origin(entry)
    };
    let key = match t.purpose {
        Some(PaymentReason::PreventSubroutineEnd { .. }) => "Runner spends {credits}",
        Some(PaymentReason::Pump(_)) => "Runner pays {credits} for +{n} strength",
        Some(PaymentReason::RunToll) => "Runner pays {credits} to run",
        Some(PaymentReason::ApproachToll(_)) => "Runner pays {credits}",
        Some(PaymentReason::AvoidTag) => "Runner pays {credits} to avoid {tags}",
        Some(PaymentReason::AvoidDamage { .. }) => {
            "Runner spends {clicks} and {credits} to avoid {damage}"
        }
        _ if source.is_none() => "Runner pays {credits} on access",
        Some(PaymentReason::Steal { .. }) => "Runner pays {credits} to steal",
        _ => "Runner pays {credits} to trash",
    };
    let mut message = json!({"key":key,"args":{"credits":credit_message(total)}});
    match t.purpose {
        Some(PaymentReason::Pump(boost)) => message["args"]["n"] = boost.into(),
        Some(PaymentReason::AvoidTag) => {
            message["args"]["tags"] = json!({"key":"{n} tag","args":{"n":1}});
        }
        Some(PaymentReason::AvoidDamage {
            kind,
            amount,
            clicks,
        }) => {
            message["args"]["damage"] = damage(kind, amount.into()).1;
            message["args"]["clicks"] = click_message(clicks.into());
        }
        _ => {}
    }
    let mut parts = vec![message];
    if let Some(toll) = &toll {
        parts.extend(toll.names.iter().cloned());
    }
    if let Some(card) = source {
        parts.push(title(card));
    }
    if let Some(PaymentReason::PreventSubroutineEnd { ice }) = t.purpose {
        parts.push(match ice {
            Some(card) => json!({"key":"{card}’s subroutines can’t end the run this encounter",
                                  "args":{"card":title(card)}}),
            None => language::msg("This ice’s subroutines can’t end the run this encounter"),
        });
    }
    for debit in accounts() {
        let n = debit.delta.unsigned_abs();
        match debit.pool {
            Pool::Run => parts.push(json!({"key":"{n} from run credits","args":{"n":n}})),
            Pool::Hosted { card, .. } if w.named(card).is_some() => {
                parts.push(json!({"key":"{n} from {card}","args":{"n":n,"card":title(card)}}));
            }
            Pool::Credits if debit != t => {
                parts.push(json!({"key":"{n} from pool","args":{"n":n}}))
            }
            _ => {}
        }
    }
    let msg = join(parts);
    let mut line = row("economy", Some(t.side), msg);
    if !matches!(t.purpose, Some(PaymentReason::PreventSubroutineEnd { .. })) {
        line = lower(line);
    }
    if let Some(toll) = toll {
        line["cause"] = toll.cause;
    } else if access {
        line["cause"] = source.map_or_else(
            || json!({"kind":"hidden"}),
            |s| json!({"kind":"card","id":s.print.name()}),
        );
    }
    w.record(entry, line, json!({"kind":"effect","type":"payment"}));
    for debit in accounts() {
        credit_resources(w, entry, debit);
    }
}

fn credits(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction) {
    let payment = t.is_payment();
    // A completed rez was matched to its public flip by purchase(). If
    // another decision intervenes, the debit remains a pending payment.
    if matches!(t.purpose, Some(PaymentReason::Rez(_)))
        || w.activation_debit(entry)
        || w.pending_play_charge(entry)
        || Writer::unnamed_gain(entry)
        // A suspended break has paid, but its target has not been chosen.
        // Preserve the pending receipt without inventing a second caption.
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
    let (r, kind) = if let Some(system) = w.system_reward(entry) {
        if t.pool == Pool::Run {
            message["key"] = "{credits} for this run".into();
        }
        let line = json!({"key":"@join","args":{"0":title(system),"1":message,"separator":" · "}});
        (row("other", Some(t.side), line), "system")
    } else {
        (
            lower(row(
                "economy",
                Some(t.side),
                attributed(message, w.origin(entry)),
            )),
            if payment { "payment" } else { "gain" },
        )
    };
    w.record(entry, r, json!({"kind":"effect","type":kind}));
    credit_resources(w, entry, t);
}

fn credit_resources(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction) {
    let pool = match t.pool {
        Pool::Credits => "credits",
        Pool::Run => "runCredits",
        Pool::Hosted { card, .. } => {
            w.resource(
                entry,
                t.side,
                "storedCredits",
                t.delta.into(),
                Some(card),
                true,
            );
            return;
        }
        Pool::Payout { card, .. } => {
            let pool_first = style(w.named(card).map(|_| card)).pool_first;
            if pool_first {
                w.resource(entry, t.side, "credits", t.delta.into(), None, false);
            }
            w.resource(
                entry,
                card.print.card().side,
                "storedCredits",
                -i32::from(t.delta),
                Some(card),
                false,
            );
            if pool_first {
                return;
            }
            "credits"
        }
    };
    w.resource(entry, t.side, pool, t.delta.into(), None, t.is_payment());
}

fn fact(
    w: &mut Writer<'_>,
    viewer: Side,
    game: &trace7_live::manual::Game,
    entry: &JournalEntry,
    joined_charge: bool,
) {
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
        Fact::KnownHqInstall(print) => {
            // Only the players knew the accessed HQ copy.
            if w.discloses(viewer) {
                w.report.caption(row(
                    "other",
                    Some(Side::Corp),
                    json!({
                        "key":"Corp installs {card} from {server}",
                        "args":{"card":printed_title(*print),"server":site("hq")}
                    }),
                ));
            }
            return;
        }
        Fact::RdInstallDepth(depth) | Fact::RdTrashDepth(depth) => {
            let key = if matches!(entry.fact, Fact::RdInstallDepth(_)) {
                "Corp installs card {n} from the top of {server}"
            } else {
                "Corp trashes card {n} from the top of {server}"
            };
            w.report.caption(row(
                "other",
                Some(Side::Corp),
                json!({
                    "key":key,"args":{"n":depth,"server":site("rd")}
                }),
            ));
            return;
        }
        Fact::IceSwap { .. }
        | Fact::SetAside { .. }
        | Fact::ToHand { .. }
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
            let caption = if style(origin).plain_purge {
                message
            } else {
                attributed(message, origin)
            };
            (row("other", Some(Side::Corp), caption), event)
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
        Fact::SelectedServer { server, focus } => {
            let message = if *focus {
                let Some(source) = origin else {
                    return w.partial();
                };
                json!({"key":"@join","args":{"0":title(source),"1":site(server),"separator":" · "}})
            } else {
                json!({"key":"Corp selects {server}","args":{"server":site(server)}})
            };
            return w.reminder(entry, row("other", Some(Side::Corp), message));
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
            if let Some(toll) = w.run_toll(entry) {
                let mut parts = vec![
                    json!({"key":"Runner spends {clicks}","args":{"clicks":click_message(amount.unsigned_abs())}}),
                ];
                parts.extend(toll.names);
                let mut line = lower(row("economy", Some(*side), join(parts)));
                line["cause"] = toll.cause;
                w.record(entry, line, json!({"kind":"effect","type":"board"}));
                w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
                return;
            }
            if *spent && let Some(credits) = w.activation_price(entry) {
                let n = amount.unsigned_abs();
                let message = json!({
                    "key": format!("{} spends {{clicks}} and {{credits}}",seat(*side)),
                    "args":{"clicks":click_message(n),"credits":credit_message(credits)}
                });
                w.record(
                    entry,
                    lower(row("economy", Some(*side), attributed(message, origin))),
                    json!({"kind":"effect","type":"payment"}),
                );
                w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
                return;
            }
            let via = origin.filter(|_| !matches!(entry.origin.cause, Cause::PrintOnly(_)));
            let mut line = click_change(*side, *amount, *spent, false, via, entry.origin.face);
            // A post-play click change belongs to the expired instruction,
            // not to a publicly active copy of the former play.
            if let Cause::PrintOnly(source) = entry.origin.cause
                && !w.discloses(source.print.card().side)
            {
                line["cause"] = json!({"kind":"hidden"});
            }
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
            return;
        }
        Fact::NamedCard { side, print } => {
            let key = match side {
                Side::Corp => "Corp names {card}",
                Side::Runner => "Runner names {card}",
            };
            let message = json!({"key":key,"args":{"card":printed_title(*print)}});
            return w.reminder(entry, row("other", Some(*side), message));
        }
        Fact::NamedType(kind) => {
            let Some(owner) = origin else { return };
            let name = trace7_live::manual::view::kind_label(*kind);
            let message = json!({"key":"@join","args":{"0":title(owner),"1":language::msg(name),"separator":" · "}});
            return w.reminder(entry, row("other", Some(owner.print.card().side), message));
        }
        Fact::PredictedType(kind) => {
            let name = trace7_live::manual::view::kind_label(*kind);
            return w.reminder(entry, row("other", Some(Side::Runner), language::msg(name)));
        }
        Fact::PlayRepeats(n) => {
            let Some(owner) = origin else { return };
            let key = if *n == 1 { "{0} repeat" } else { "{0} repeats" };
            let note = json!({"key":key,"args":{"0":n}});
            let message =
                json!({"key":"@join","args":{"0":title(owner),"1":note,"separator":" · "}});
            return w.reminder(entry, row("other", Some(owner.print.card().side), message));
        }
        Fact::NextClicks { side, amount } => {
            w.reminder(
                entry,
                click_change(*side, *amount, false, true, origin, entry.origin.face),
            );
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
            let caption = if Writer::reward_draw(entry) {
                None
            } else {
                origin
            };
            (draw(*side, count, caption), event)
        }
        Fact::Look {
            side,
            deck,
            ids,
            public_count,
            revealed,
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
            let cards = joined_cards(ids, style(origin).look_separator);
            let msg = json!({"key":"@join","args":{"0":zone,"1":cards,"separator":" · "}});
            let mut event = json!({"kind":"look","side":side,"deck":deck,"ids":ids.iter().map(|id|id.name()).collect::<Vec<_>>()});
            if *revealed {
                event["revealed"] = true.into();
            }
            (row("other", None, msg), event)
        }
        Fact::InspectHand { side, ids, .. } => {
            if !w.discloses(*side) || ids.is_empty() {
                return;
            }
            let cards = joined_cards(ids, " · ");
            let message = if let Some(owner) = origin {
                json!({"key":"@join","args":{"0":title(owner),"1":cards,"separator":" · "}})
            } else {
                cards
            };
            return w.reminder(entry, row("other", Some(*side), message));
        }
        Fact::IceMarked {
            source,
            target,
            server,
            position,
            public,
        } => {
            let effect = if *public {
                title(*target)
            } else {
                json!({"key":"@join","args":{"0":site(server),
                      "1":{"key":"ice {0}","args":{"0":position}},"separator":" · "}})
            };
            let message = json!({"key":"{card} targets {effect}", "args":{"card":title(*source),"effect":effect}});
            return w.reminder(entry, row("other", Some(Side::Runner), message));
        }
        Fact::BreaksPrevented { target, public } => {
            let Some(source) = origin else { return };
            let target = if *public {
                title(*target)
            } else {
                language::msg("A facedown card")
            };
            let restriction = language::msg("Can’t break subroutines this run");
            let message = json!({"key":"@join","args":{"0":title(source),"1":target,"2":restriction,"separator":" · "}});
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::PrintedBreakLimit { count } => {
            let Some(source) = origin else { return };
            let restriction = json!({"key":"Runner can break only {n} printed subroutine per encounter this run","args":{"n":count}});
            let message =
                json!({"key":"@join","args":{"0":title(source),"1":restriction,"separator":" · "}});
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::PrintedBreaksProtected => {
            let Some(source) = origin else { return };
            let restriction =
                language::msg("Runner can’t break printed subroutines this encounter");
            let message =
                json!({"key":"@join","args":{"0":title(source),"1":restriction,"separator":" · "}});
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::IceStrengthThisRun {
            ice,
            amount,
            extra_row,
        } => {
            let Some(source) = origin else { return };
            let message = if *extra_row {
                let boost = json!({"key":"+{0} strength","args":{"0":amount}});
                json!({"key":"@join","args":{"0":title(source),"1":title(*ice),"2":boost,"3":language::msg("Extra subroutine"),"separator":" · "}})
            } else {
                let boost = json!({"key":"{card} gains {n} strength this run","args":{"card":title(*ice),"n":amount}});
                attributed(boost, Some(source))
            };
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::TypeChosen(kind) => {
            let choice = json!({"key":"Corp chooses {0}","args":{"0":{"key":format!("{kind:?}")}}});
            w.reminder(
                entry,
                row("other", Some(Side::Corp), attributed(choice, origin)),
            );
            return;
        }
        Fact::EncounterSubtype { ice, subtype } => {
            let kind = if subtype == "next" { "NEXT" } else { subtype };
            let effect = json!({"key":"{card} gains {types} this encounter",
                "args":{"card":title(*ice),"types":language::msg(kind)}});
            return w.record(
                entry,
                row("ice", Some(Side::Corp), attributed(effect, origin)),
                json!({"kind":"subtype","uid":w.uid(*ice)}),
            );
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
            if !entry.origin.cause.print_only()
                && let Some(source) = origin
            {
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
        Fact::GripCost { count, sources } => {
            let toll = w.charging_cards(sources.iter().map(|&source| (source, 0)));
            let key = if *count == 1 {
                "Runner puts {n} random card from grip on the bottom of the stack"
            } else {
                "Runner puts {n} random cards from grip on the bottom of the stack"
            };
            let mut parts = vec![json!({"key":key,"args":{"n":count}})];
            parts.extend(toll.names);
            let mut line = row("run", Some(Side::Runner), join(parts));
            line["cause"] = toll.cause;
            w.report.caption(line);
            return;
        }
        Fact::RunRefused {
            server,
            credits,
            clicks,
            unaffordable,
            ..
        } => {
            if w.discloses(Side::Runner)
                && let Some(toll) = w.run_toll(entry)
            {
                let mut args = json!({"server":site(server)});
                if *credits > 0 {
                    args["credits"] = credit_message(credits.unsigned_abs());
                }
                if *clicks > 0 {
                    args["clicks"] = click_message((*clicks).into());
                }
                let cost = match (*credits > 0, *clicks > 0) {
                    (true, true) => "{credits} and {clicks}",
                    (true, false) => "{credits}",
                    (false, true) => "{clicks}",
                    (false, false) => return,
                };
                let verb = if *unaffordable {
                    "can’t pay"
                } else {
                    "declines to pay"
                };
                let mut parts = vec![
                    json!({"key":format!("Runner {verb} {cost} to run {{server}}"),"args":args}),
                ];
                parts.extend(toll.names);
                w.reminder(entry, row("run", Some(Side::Runner), join(parts)));
            }
            return;
        }
        Fact::RunToll { .. } => return,
        Fact::Tags { by, delta, purpose } => {
            let basic = match entry.origin.cause {
                Cause::Rule(trace7_live::manual::Rule::RemoveTag { price }) => Some(price),
                _ => None,
            };
            let via = origin.filter(|_| *purpose != Some(trace7_live::manual::TagPurpose::Rez));
            let line = captions::tags(*by, *delta, via, basic, *purpose);
            w.record(entry, line, json!({"kind":"effect","type":"tags"}));
            if basic.is_some() {
                w.detail(json!({"kind":"clicks","side":Side::Runner,"amount":-1}));
            }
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
            return w.resource(entry, Side::Corp, "badPub", i32::from(*delta), None, false);
        }
        Fact::RunEndPrevented { card, .. } | Fact::EncounterAbilityPrevented { card, .. } => {
            let (intercept, effect) = match &entry.fact {
                Fact::EncounterAbilityPrevented { ice, .. } => (
                    "encounter",
                    json!({"key":"Prevented encounter ability on {card}","args":{"card":title(*ice)}}),
                ),
                Fact::RunEndPrevented {
                    against: Some(id), ..
                } => (
                    "endRun",
                    json!({"key":"Prevented {card} from ending the run","args":{"card":printed_title(*id)}}),
                ),
                _ => ("endRun", language::msg("Prevented the run from ending")),
            };
            let side = card.print.card().side;
            let event = json!({
                "kind":"prevent","side":side,"id":card.print.name(),"uid":w.uid(*card),
                "intercept":intercept,"effectMessage":effect,
            });
            let message =
                json!({"key":"@join","args":{"0":title(*card),"1":effect,"separator":" · "}});
            (row("other", Some(side), message), event)
        }
        Fact::DamagePrevented(prevention) => {
            let card = prevention.card;
            let side = prevention.buyout.unwrap_or(card.print.card().side);
            let (ty, amount) = damage(prevention.kind, prevention.prevented);
            let mut effect = json!({"key":"Prevented {damage}","args":{"damage":amount}});
            if prevention.buyout.is_none() && prevention.remaining == 0 {
                effect = json!({"key":"@join","args":{"0":{"key":"No hit"},"1":effect,"separator":" · "}});
            }
            let event = json!({
                "kind":"prevent","side":side,"id":card.print.name(),"uid":w.uid(card),
                "effectMessage":effect,
                "damage":{"type":ty,"prevented":prevention.prevented,"remaining":prevention.remaining}
            });
            let message =
                json!({"key":"@join","args":{"0":title(card),"1":effect,"separator":" · "}});
            (row("other", Some(side), message), event)
        }
        Fact::Damage {
            kind,
            amount,
            formula,
            lethal,
            installed_source,
            lost,
        } => {
            let (ty, damage) = damage(*kind, *amount);
            let message = json!({"key":"Runner suffers {damage}", "args":{"damage":damage}});
            let line = row(
                "damage",
                Some(Side::Runner),
                attributed_on_face(message, origin, entry.origin.face),
            );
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
                    if let Some(formula) = formula {
                        event["formula"] = json!(formula);
                    }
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
                w.annotation(captions::trash(Some(card), None, None));
            }
            return;
        }
        Fact::Removed {
            card,
            from,
            public,
            reason,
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
            // Keep the action responsible for the removal on its caption.
            // The movement itself can link directly to the event it replaced.
            if *public
                && *reason == Removal::ReplaceTrash
                && let Some(cause) = w.parent_cause(entry)
            {
                event["cause"] = cause;
            }
            if *public && let Some(line) = removal_line(*card, *reason) {
                return w.record(entry, line, event);
            }
            return w.silent(entry, event);
        }
        Fact::Resolved { card, removal, .. } => {
            let Some(source) = origin.filter(|source| source == card) else {
                // A private play or a legacy suspended instruction may not
                // have an authorized physical announcement for this viewer.
                w.partial();
                return;
            };
            let destination = if removal.is_some() {
                "removed"
            } else {
                "discard"
            };
            let event = json!({"kind":"resolve","side":source.print.card().side,
                "id":source.print.name(), "uid":w.uid(source), "destination":destination});
            if let Some(line) = removal.and_then(|reason| removal_line(source, reason)) {
                return w.record(entry, line, event);
            }
            return w.silent(entry, event);
        }
        Fact::HandLimit(limit) => {
            let message =
                json!({"key":"Runner’s maximum hand size is {n} at discard","args":{"n":limit}});
            (
                row("other", Some(Side::Runner), message),
                json!({"kind":"effect","type":"handLimit"}),
            )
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
                row("other", None, json!({"key":"@join","args":args})),
                event,
            )
        }
        Fact::RunStarted {
            server,
            bad_publicity,
        } => {
            let mut event = json!({"kind":"run","side":"runner","start":{"server":server}});
            if let Some(source) =
                origin.filter(|_| !matches!(entry.origin.cause, Cause::PrintOnly(_)))
            {
                event["start"]["sourceId"] = source.print.name().into();
                event["start"]["sourceUid"] = w.uid(source).into();
            }
            let line = row(
                "run",
                Some(Side::Runner),
                attributed(
                    json!({"key":"Runner runs {server}","args":{"server":site(server)}}),
                    origin,
                ),
            );
            w.record(entry, line, event);
            if *bad_publicity > 0 {
                w.resource(
                    entry,
                    Side::Runner,
                    "runCredits",
                    i32::from(*bad_publicity),
                    None,
                    false,
                );
            }
            return;
        }
        Fact::Redirected {
            from,
            from_ice_ahead,
            server,
            ice_ahead,
            outside,
        } => {
            let key = if *outside && from == server {
                "Runner moves to the outermost position of {server}"
            } else {
                "Run redirected to {server}"
            };
            let message = json!({"key":key, "args":{"server":site(server)}});
            let redirect = json!({"from":from,"fromIceAhead":from_ice_ahead,
                "server":server,"iceAhead":ice_ahead});
            (
                row("run", Some(Side::Runner), attributed(message, origin)),
                json!({"kind":"run","side":"runner","redirect":redirect}),
            )
        }
        Fact::Bypassed {
            ice,
            public,
            payment,
        } => {
            let message = if *public {
                json!({"key":"Bypassed {card}","args":{"card":title(*ice)}})
            } else {
                language::msg("Bypassed ice")
            };
            let message = attributed(message, origin);
            let message = if let Some(payment) = payment.filter(|_| origin.is_some()) {
                let cost = match payment {
                    BypassCharge::Power(n) => {
                        let key = if n == 1 {
                            "{n} power counter"
                        } else {
                            "{n} power counters"
                        };
                        json!({"key":key,"args":{"n":n}})
                    }
                    BypassCharge::Credits {
                        amount,
                        stealth: true,
                        ..
                    } => {
                        let key = if amount == 1 {
                            "{n} stealth credit"
                        } else {
                            "{n} stealth credits"
                        };
                        json!({"key":key,"args":{"n":amount}})
                    }
                    BypassCharge::Credits { amount, .. } => credit_message(amount),
                };
                join(vec![message, cost])
            } else {
                message
            };
            (
                row("ice", Some(Side::Runner), message),
                json!({"kind":"run","side":"runner","bypass":true}),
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
        Fact::Encountered { ice, forced } => (
            row(
                "ice",
                Some(Side::Runner),
                attributed(
                    json!({"key":"Encounter {card}","args":{"card":title(*ice)}}),
                    origin.filter(|_| *forced),
                ),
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
        Fact::RunCreditsExpired(amount) => return w.expire_run_credits(entry, *amount),
        Fact::RunEnded {
            stopped,
            ice_ahead,
            via,
            ..
        } => {
            let line = captions::run_end(entry);
            let event = if let Some((server, reason)) = stopped {
                let mut result =
                    json!({"kind":reason.name(), "server":server, "iceAhead":ice_ahead});
                if let Some(card) = via {
                    result["sourceUid"] = w.uid(*card).into();
                    result["sourceId"] = card.print.name().into();
                }
                json!({"kind":"run","side":"runner","outcome":result})
            } else {
                json!({"kind":"effect","type":"runEnd"})
            };
            (line, event)
        }
        Fact::Accessed {
            card,
            direct,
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
                    attributed(
                        json!({"key":"Access {card}","args":{"card":title(*card)}}),
                        origin.filter(|_| *direct),
                    ),
                )
            };
            (line, event)
        }
        Fact::RemainingArchives { cards, .. } => remaining_archives(cards.len()),
        Fact::RunSuccessSuppressed(server) => {
            let msg = json!({"key":"Run on {server} does not count as successful","args":{"server":site(server)}});
            w.reminder(entry, row("run", Some(Side::Runner), msg));
            return;
        }
        Fact::StandaloneBreach(server) => {
            let msg = json!({"key":"Breach {servers}","args":{"servers":site(server.id())}});
            w.reminder(
                entry,
                row("run", Some(Side::Runner), attributed(msg, origin)),
            );
            return;
        }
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
        Fact::StealDeclined {
            id,
            restrictions,
            from,
        } => {
            if w.discloses(Side::Runner) {
                let msg = trace7_live::manual::view::steal_declined(*id, restrictions);
                // A faceup Archives agenda can be passed in the same
                // decision as the rest of the breach. Preserve the Runner's
                // missed-steal receipt even if the card has since moved.
                if !restrictions.is_empty()
                    && matches!(from, Some(trace7_live::manual::Location::Discard))
                {
                    return w.record(
                        entry,
                        row("run", Some(Side::Runner), msg),
                        json!({"kind":"run","side":"runner","blockedSteal":id.name()}),
                    );
                }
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
        Fact::Rehosted {
            card,
            host,
            hidden_server,
        } => {
            let destination = match hidden_server {
                Some(server) => json!({"key":"ice on {0}","args":{"0":site(server)}}),
                None => title(*host),
            };
            let message = json!({"key":"{card} hosts {card2}",
                "args":{"card":destination,"card2":title(*card)}});
            let line = row("other", Some(card.print.card().side), message);
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"move","uid":w.uid(*card),"host":w.uid(*host)}));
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
        Fact::IceMoved {
            card,
            server,
            public,
            outermost,
        } => {
            let line = if *public {
                let mut msg = json!({"key":"{card} moves to {server}",
                    "args":{"card":title(*card),"server":site(server)}});
                if *outermost {
                    msg = json!({"key":"@join","args":{"0":msg,"1":{"key":"Outermost"},"separator":" · "}});
                }
                row("ice", Some(Side::Corp), msg)
            } else {
                masked(w)
            };
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            if *public {
                w.detail(json!({"kind":"move","uid":w.uid(*card)}));
            }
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
        Fact::AdvancementMoved {
            from, to, amount, ..
        } => {
            counter(w, game, entry, *to, CounterKind::Advancement, *amount);
            if w.visible_slot(*from) {
                w.detail(json!({
                    "kind":"counter","counter":"advancement","uid":w.uid(*from),"amount":-amount
                }));
            }
            return;
        }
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
            card,
            from,
            faceup,
            by,
            prevented_draw,
        } => {
            let side = card.print.card().side;
            let uid = w.uid(*card);
            let mut event = json!({"kind":"trash","side":side,"zone":from.zone()});
            if w.removed_on_trash(entry.id, *card) {
                event["removed"] = true.into();
            }
            if let Some(server) = from.origin(side) {
                event["from"] = server.into();
            }
            // A later Archives breach can expose a copy trashed from R&D
            // within this decision. Its original orientation belongs to
            // the trash event, even if the final slot is now public.
            let from_rd = side == Side::Corp && matches!(from, trace7_live::manual::Location::Deck);
            let known = *faceup || (!from_rd && w.named(*card).is_some());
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
            if from_rd && w.has_view(side) {
                // The owner sees this print in Archives, even though
                // trashing it directly from R&D never exposed a handle.
                event["id"] = card.print.name().into();
                event["facedown"] = (!faceup).into();
            }
            if *prevented_draw && let Some(source) = origin {
                let reason = language::msg("Corp trashes the top card of R&D to stop the draw ·");
                let message =
                    json!({"key":"@join","args":{"0":reason,"1":title(source),"separator":" "}});
                w.record(entry, row("other", Some(Side::Corp), message), event);
                return;
            }
            let mut line = captions::trash(
                faceup.then_some(*card),
                origin.filter(|s| s.uid != card.uid),
                (matches!(from, trace7_live::manual::Location::Hand) && *by == Some(side))
                    .then_some(side),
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
            let via = w
                .caption_origin(entry)
                .filter(|source| source.uid != card.uid);
            let kind = if verb == "rez" && card.print.card().kind == trace7_live::manual::Kind::Ice
            {
                "ice"
            } else {
                "other"
            };
            let mut message = attributed(message, via);
            if let Fact::Derezzed {
                lock: Some(source), ..
            } = &entry.fact
                && let Some(lock) = trace7_live::manual::cards::definition(source.print)
                    .and_then(|d| d.ice?.paid_lock)
            {
                message = json!({"key":"@join","args":{"0":message,"1":language::msg(lock.effect),"separator":" · "}});
            }
            let mut line = row(kind, Some(side), message);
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
        Fact::MarkIdentified(id) => {
            let message = json!({"key":"@join","args":{"0":{"key":"Mark"},"1":{"key":"{server}","args":{"server":site(id)}},"separator":" · "}});
            w.record(
                entry,
                row("other", None, message),
                json!({"kind":"effect","type":"board"}),
            );
            w.detail(json!({"kind":"mark","server":id}));
            return;
        }
        Fact::Flipped(card) => {
            let mut line = row("other", Some(card.print.card().side), title(*card));
            line["cause"] = json!({"kind":"card","id":card.print,"uid":w.uid(*card)});
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"flip","uid":w.uid(*card)}));
            return;
        }
        Fact::IdentityFace { identity, face } => {
            let id = identity.print;
            let message = json!({"key":"@join","args":{"0":{"key":"Identity"},"1":identity_title(id, *face),"separator":" · "}});
            let mut line = row("other", None, message);
            line["cause"] = json!({"kind":"card","id":id,"uid":w.uid(*identity),"face":face});
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"flip","uid":w.uid(*identity)}));
            return;
        }
        Fact::IdentityChanged(card) => (
            row("other", Some(card.print.card().side), title(*card)),
            json!({"kind":"effect","type":"board"}),
        ),
        Fact::Played { card, from, .. } | Fact::Installed { card, from, .. } => {
            let side = card.print.card().side;
            let zone = from.zone();
            // A grant identifies the previously announced installation. Once it
            // returns to HQ the new handle must look the same as any other pick.
            // Comparing physical UIDs here would disclose the selected card.
            let grant = origin.filter(|s| s.handle != card.handle);
            let mut event = if let Fact::Installed {
                hand,
                host,
                swap,
                public,
                ..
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
                if (*public || side == Side::Corp)
                    && let Some(grant) = grant
                {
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
                } => captions::install(*card, swap.is_some(), server.as_deref(), *public, grant)
                    .unwrap_or_else(|| masked(w)),
                Fact::Played {
                    click_cost, grant, ..
                } if w.named(*card).is_some() => {
                    let grant = grant.and_then(|origin| w.play_grant(origin));
                    let message = json!({"key":format!("{} plays {{card}}",seat(side)),"args":{"card":title(*card)}});
                    let mut line = lower(row(
                        "other",
                        Some(side),
                        attributed(message, grant.as_ref().map(|(card, _, _)| *card)),
                    ));
                    if *click_cost > 0 {
                        event["clickCost"] = (*click_cost).into();
                    }
                    if let Some((_, cause, action)) = grant {
                        line["cause"] = cause;
                        event["grantedBy"] = action;
                    } else if entry.origin.cause == Cause::Play(*card) {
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
            clicks,
            paid,
        } => {
            let mut event = json!({"kind":"run","side":"runner"});
            let paid = if joined_charge { *paid } else { 0 };
            let line = if let (Some(uid), Some(target)) =
                (w.public_uid(*source), w.public_uid(*ice))
            {
                event["break"] = json!({"source":{"uid":uid,"id":source.print.name()},
                    "ice":{"uid":target,"id":ice.print.name()}, "indices":indices,"live":live,"full":full});
                if source.uid == ice.uid && (paid > 0 || *clicks > 0) {
                    let key = match (*clicks > 0, indices.len() == 1) {
                        (true, true) => "Runner spends {clicks} and breaks {n} subroutine",
                        (true, false) => "Runner spends {clicks} and breaks {n} subroutines",
                        (false, true) => "Runner spends {credits} and breaks {n} subroutine",
                        (false, false) => "Runner spends {credits} and breaks {n} subroutines",
                    };
                    let mut args = json!({"n":indices.len()});
                    if *clicks > 0 {
                        args["clicks"] = click_message((*clicks).into());
                    } else {
                        args["credits"] = credit_message(paid);
                    }
                    let text = attributed(json!({"key":key,"args":args}), Some(*ice));
                    w.record(entry, row("ice", Some(Side::Runner), text), event);
                    if *clicks > 0 {
                        w.detail(
                            json!({"kind":"clicks","side":"runner","amount":-i16::from(*clicks)}),
                        );
                    }
                    return;
                }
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
                if paid > 0 {
                    message = json!({"key":"@join","args":{"0":message,"separator":" · ",
                        "1":{"key":"{credits}","args":{"credits":credit_message(paid)}}}});
                }
                row("ice", Some(Side::Runner), message)
            } else {
                masked(w)
            };
            (line, event)
        }
        Fact::Wager { bid, guess } => {
            use trace7_live::manual::WagerGuess;
            let Some(source) = origin else {
                let line = masked(w);
                w.report.caption(line);
                return;
            };
            let mut args = json!({"separator":" · ","0":title(source)});
            match guess {
                WagerGuess::Parity { odd } => {
                    args["1"] = language::msg(if *odd { "Odd" } else { "Even" });
                    args["2"] = json!({"key":"{0}₡","args":{"0":bid}});
                }
                WagerGuess::Exact(n) => {
                    args["1"] = json!({"key":"Runner {0}₡ · Corp {1}₡","args":{"0":bid,"1":n}});
                }
            }
            let message = json!({"key":"@join","args":args});
            return w.reminder(entry, row("other", Some(Side::Runner), message));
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
fn bypass_result<'a>(
    entry: &JournalEntry,
    t: Transaction,
    later: &'a [JournalEntry],
) -> Option<&'a JournalEntry> {
    let debit = match t.purpose? {
        PaymentReason::Bypass => entry.id,
        PaymentReason::FundingShare(first) => first,
        _ => return None,
    };
    later.iter().find(|result| {
        matches!(
            result.fact,
            Fact::Bypassed { payment: Some(BypassCharge::Credits { first, .. }), .. }
                if first == debit
        )
    })
}

fn purchase<'a>(
    entry: &JournalEntry,
    t: Transaction,
    later: &'a [JournalEntry],
) -> Option<&'a JournalEntry> {
    use trace7_live::manual::Rule;
    if matches!(
        t.purpose,
        Some(PaymentReason::Bypass | PaymentReason::FundingShare(_))
    ) {
        return bypass_result(entry, t, later);
    }
    later.iter().find(|result| {
        if entry.origin != result.origin {
            return false;
        }
        if let Some(purpose) = t.purpose {
            if let PaymentReason::PowerAndStealth(uid) = purpose {
                return matches!(result.fact, Fact::Counter { card, purpose:Some(trace7_live::manual::CounterPurpose::PayWithStealth { .. }),.. } if card.uid==uid);
            }
            if let PaymentReason::Install(uid) = purpose {
                return matches!(result.fact, Fact::Installed { card, .. } if card.uid == uid);
            }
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
            (
                Cause::Rule(Rule::RemoveTag { .. }),
                Fact::Tags {
                    by: Side::Runner,
                    delta: -1,
                    purpose: None,
                },
            ) => t.side == Side::Runner,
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
            delta.into(),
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
