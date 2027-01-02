//! The causal journal records facts in resolution order, including automatic
//! priority passes. Silent decisions add no log rows. Never parse a choice
//! caption to recover, label or authorize a fact.
use super::{
    ManualMatch, Side,
    events::Events,
    language, playback,
    receipts::{ReceiptCause, Report, Writer, archives, rule, title},
};
use serde_json::{Value, json};
use trace7_live::manual::cards::{Removal, TranscriptStyle, definition};
pub(super) use trace7_live::manual::view::identity_title;
use trace7_live::manual::view::printed_title;
use trace7_live::manual::{
    BypassCharge, Cause, CounterKind, DamageType, JournalEntry, Occurrence as Fact, PaymentReason,
    Pool, PrintId, Source, Transaction,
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

fn attributed(msg: Value, source: Option<PrintId>) -> Value {
    with_title(msg, source.map(printed_title))
}

fn with_title(msg: Value, title: Option<Value>) -> Value {
    if let Some(name) = title {
        json!({"key":"@join","args":{"0":msg,"1":name,"separator":" · "}})
    } else {
        msg
    }
}

fn click_message(n: u16) -> Value {
    let key = if n == 1 { "{n} click" } else { "{n} clicks" };
    json!({"key":key,"args":{"n":n}})
}

fn power_check(
    w: &Writer<'_>,
    check: &JournalEntry,
    spent: i16,
    source: Option<PrintId>,
    derezzed: Option<Source>,
) -> Value {
    let result = match derezzed {
        Some(card) => json!({"key": "Derezzed {card}", "args": {"card": title(card)}}),
        None => language::msg("No derez"),
    };
    // A replacement decision in an earlier frame already disclosed the
    // payment. A zero price or an older save has no separate debit.
    if spent > 0 && check.parent.is_some() && w.parent_of(check).is_none() {
        return attributed(result, source);
    }
    let key = if spent == 1 {
        "{n} power counter"
    } else {
        "{n} power counters"
    };
    let counter = json!({"key": key, "args": {"n": spent}});
    let mut parts = vec![json!({"key": "Runner spends {counter}", "args": {"counter": counter}})];
    parts.extend(source.map(printed_title));
    parts.push(result);
    join(parts)
}

fn click_change(side: Side, amount: i16, spent: bool, next: bool, title: Option<Value>) -> Value {
    row(
        "economy",
        Some(side),
        with_title(click_message_for(side, amount, spent, next), title),
    )
}

fn click_message_for(side: Side, amount: i16, spent: bool, next: bool) -> Value {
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
    json!({"key":key,"args":{"clicks":click_message(n)}})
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

/// The preventing card and the inherited cause can be different. A
/// prevention receipt requires both a public title and a physical slot.
fn prevention(
    w: &Writer<'_>,
    entry: &JournalEntry,
    side: Side,
    effect: Value,
    detail: (&str, Value),
) -> (Value, Value) {
    let subject = w.prevention_subject(entry);
    let event = if let (Some(print), Some(uid)) = (subject.print(), subject.uid()) {
        let mut event = json!({
            "kind":"prevent","side":side,"id":print.name(),"uid":uid,"effectMessage":effect,
        });
        event[detail.0] = detail.1;
        event
    } else {
        json!({"kind":"effect","type":"board"})
    };
    let message = if let Some(name) = subject.title() {
        json!({"key":"@join","args":{"0":name,"1":effect,"separator":" · "}})
    } else {
        effect
    };
    (row("other", Some(side), message), event)
}

// Select caption metadata only from the origin already disclosed to this
// viewer. An unseen source must not be identifiable from the punctuation.
pub(super) fn style(visible: Option<PrintId>) -> &'static TranscriptStyle {
    visible
        .and_then(definition)
        .map_or(&TranscriptStyle::STANDARD, |def| def.transcript)
}

pub(super) fn card_list(ids: &[trace7_live::manual::PrintId]) -> Value {
    joined_cards(ids, ", ")
}

/// Earlier journals may have recorded a full hand in acquisition order.
/// Showing the prints does not grant that ordering to the other seat.
fn hand_prints(
    ids: &[trace7_live::manual::PrintId],
) -> std::borrow::Cow<'_, [trace7_live::manual::PrintId]> {
    let mut visible = std::borrow::Cow::Borrowed(ids);
    let order = |id: &trace7_live::manual::PrintId| trace7_live::manual::hand_order(*id);
    if !ids.is_sorted_by_key(order) {
        visible.to_mut().sort_unstable_by_key(order);
    }
    visible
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

fn draw(side: Side, n: u64, source: Option<PrintId>) -> Value {
    let noun = if n == 1 { "card" } else { "cards" };
    let msg = json!({"key":format!("{} draws {{n}} {noun}",seat(side)),"args":{"n":n}});
    row("other", Some(side), attributed(msg, source))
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
        let mut r = row(
            "other",
            Some(actor),
            language::msg(&format!("{} keeps their hand", seat(actor))),
        );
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
                if let Fact::Credits(_) = entry.fact {
                    w.resource(entry, entry);
                }
                continue;
            }
        }
        if let Fact::Credits(t) = entry.fact
            && t.is_payment()
        {
            // A later account belongs to the same quote, even when a
            // reaction has produced another receipt in the meantime.
            if let Some(PaymentReason::FundingShare(first)) = t.purpose
                && let Some(owner) = events.journal[..i].iter().rev().find(|e| e.id == first)
                && matches!(owner.fact, Fact::Credits(parent) if parent.purpose.is_some_and(PaymentReason::standalone))
            {
                w.resource(owner, entry);
                continue;
            }
            if t.purpose.is_some_and(PaymentReason::standalone) {
                receipt(&mut w, entry, t, &events.journal[i + 1..]);
                continue;
            }
            let play = purchase(entry, t, events.modifiers, &events.journal[i + 1..]);
            let mut funding = None;
            if (t.purpose == Some(PaymentReason::Break)
                || play.is_some_and(|p| matches!(p.fact, Fact::Bypassed { .. })))
                && let Some((bank, _)) = w.paying_bank(entry)
            {
                let msg = json!({"key":"Spent {credits} from {card}",
                    "args":{"credits":credit_message(t.delta.unsigned_abs()),"card":printed_title(bank)}});
                w.record(
                    entry,
                    row("economy", None, msg),
                    json!({"kind":"effect","type":"funding"}),
                );
                funding = w.funding_receipt(entry.id);
            }
            if let Some(play) = play {
                charges.push((play.id, entry, w.resource_count() + charges.len(), funding));
                continue;
            }
            // Even when the target prompt interrupts the break, the
            // public bank spend is complete and owns its own receipt.
            if let Some(funding) = funding {
                w.payment(entry, entry, None, Some(funding));
                continue;
            }
        }
        match entry.fact {
            // Fold only this check's own debit into its result. If the
            // check is still pending, show the spend immediately.
            Fact::Counter {
                kind: CounterKind::Power,
                delta,
                ..
            } if delta < 0
                && events.journal[i + 1..].iter().any(|e| {
                    e.parent == Some(entry.id)
                        && e.origin == entry.origin
                        && matches!(e.fact, Fact::PowerCheck { spent, .. } if spent == -delta)
                }) =>
            {
                continue;
            }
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
            w.detail(json!({"kind":"move","uid":w.subject_uid(entry, old)}));
        }
        if !charges.is_empty() {
            let mut pending = 0;
            charges.retain(|&(owner, debit, position, funding)| {
                if owner == entry.id {
                    w.payment(entry, debit, Some(position - pending), funding);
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
        w.report.caption_result(line);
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
            ..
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
    credited(n, false)
}

fn credited(n: u16, stealth: bool) -> Value {
    let key = match (n, stealth) {
        (1, false) => "{n} credit",
        (_, false) => "{n} credits",
        (1, true) => "{n} stealth credit",
        (_, true) => "{n} stealth credits",
    };
    json!({"key":key,"args":{"n":n}})
}

/// One price has one event even when several accounts funded it. The
/// engine links each debit to that payment, independent of other effects.
fn receipt(w: &mut Writer<'_>, entry: &JournalEntry, t: Transaction, tail: &[JournalEntry]) {
    use trace7_live::manual::cards::{Central, orders::Bonus};
    let accounts = || {
        std::iter::once((entry, t)).chain(tail.iter().filter_map(|e| match e.fact {
            Fact::Credits(part) if part.purpose == Some(PaymentReason::FundingShare(entry.id)) => {
                Some((e, part))
            }
            _ => None,
        }))
    };
    let total: u16 = accounts().map(|(_, p)| p.delta.unsigned_abs()).sum();
    let toll = w.run_toll(entry);
    let access = matches!(
        t.purpose,
        Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. })
    );
    // A public surcharge does not authorize disclosure of the agenda
    // under access. Choose the template using the access audience, then
    // independently name only the cards that imposed this price.
    let access = access.then(|| w.access_cost(entry));
    let source = if let Some(access) = access {
        access.print()
    } else if toll.is_some() {
        None
    } else {
        w.disclosure(entry).print()
    };
    let key = match t.purpose {
        Some(PaymentReason::Ability { .. } | PaymentReason::Cost) => match t.side {
            Side::Runner => "Runner pays {credits}",
            Side::Corp => "Corp pays {credits}",
        },
        Some(PaymentReason::PreventSubroutineEnd { .. }) => "Runner spends {credits}",
        Some(PaymentReason::Pump(_)) => "Runner pays {credits} for +{n} strength",
        Some(PaymentReason::RunToll) => "Runner pays {credits} to run",
        Some(PaymentReason::ApproachToll(_)) => "Runner pays {credits}",
        Some(PaymentReason::ThreatBonus(bonus)) => match bonus {
            Bonus::GainClick => "Corp pays {credits} to gain a click",
            Bonus::LoseClick => "Corp pays {credits} to remove another click",
            Bonus::ShuffleGrip => "Corp pays {credits} to shuffle another card away",
            Bonus::GiveTags(_) => "Corp pays {credits} to give {n} more tags",
        },
        Some(PaymentReason::GiveTags(_)) => "Corp pays {credits} to give {n} more tags",
        Some(PaymentReason::Save(_)) => "Runner saved {card} for {credits}",
        Some(PaymentReason::ExtraAccess { count: 1, .. }) => {
            "Runner pays {credits} for {n} extra {server} access"
        }
        Some(PaymentReason::ExtraAccess { .. }) => {
            "Runner pays {credits} for {n} extra {server} accesses"
        }
        Some(PaymentReason::AvoidTag) => "Runner pays {credits} to avoid {tags}",
        Some(PaymentReason::AvoidDamage { .. }) => {
            "Runner spends {clicks} and {credits} to avoid {damage}"
        }
        Some(PaymentReason::Steal { .. } | PaymentReason::Trash { .. }) if source.is_none() => {
            "Runner pays {credits} on access"
        }
        Some(PaymentReason::Steal { .. }) => "Runner pays {credits} to steal",
        Some(PaymentReason::Trash { .. }) => "Runner pays {credits} to trash",
        _ => unreachable!("included payment requires its owning receipt"),
    };
    let stealth = matches!(
        t.purpose,
        Some(
            PaymentReason::Ability { stealth: true, .. }
                | PaymentReason::ExtraAccess { stealth: true, .. }
        )
    );
    let mut message = json!({"key":key,"args":{"credits":credited(total, stealth)}});
    match t.purpose {
        Some(PaymentReason::Save(saved)) => {
            message["args"]["card"] = title(saved);
            if let (Some(card), Some(uid)) = (source, w.disclosure(entry).uid()) {
                let event = json!({"kind":"prevent","side":t.side,"id":card.name(),
                    "uid":uid,"effectMessage":message});
                let msg = join(vec![printed_title(card), message]);
                w.record(entry, row("other", Some(t.side), msg), event);
                w.resource(entry, entry);
                return;
            }
        }
        Some(PaymentReason::GiveTags(n) | PaymentReason::ThreatBonus(Bonus::GiveTags(n))) => {
            message["args"]["n"] = n.into();
        }
        Some(PaymentReason::ExtraAccess { server, count, .. }) => {
            message["args"]["n"] = count.into();
            message["args"]["server"] = site(match server {
                Central::Hq => "hq",
                Central::Rd => "rd",
                Central::Archives => "archives",
            });
        }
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
    } else if let Some(card) = source {
        parts.push(printed_title(card));
    }
    if let Some(PaymentReason::PreventSubroutineEnd { ice }) = t.purpose {
        parts.push(match ice {
            Some(card) => json!({"key":"{card}’s subroutines can’t end the run this encounter",
                                  "args":{"card":title(card)}}),
            None => language::msg("This ice’s subroutines can’t end the run this encounter"),
        });
    }
    for (account, debit) in accounts() {
        let n = debit.delta.unsigned_abs();
        match debit.pool {
            Pool::Run => parts.push(json!({"key":"{n} from run credits","args":{"n":n}})),
            Pool::Hosted { .. } => {
                if let Some((bank, _)) = w.paying_bank(account) {
                    parts.push(
                        json!({"key":"{n} from {card}","args":{"n":n,"card":printed_title(bank)}}),
                    );
                }
            }
            Pool::Credits if account.id != entry.id => {
                parts.push(json!({"key":"{n} from pool","args":{"n":n}}))
            }
            _ => {}
        }
    }
    let msg = join(parts);
    let line = row("economy", Some(t.side), msg);
    let cause = toll
        .map(|t| t.cause)
        .or_else(|| access.map(ReceiptCause::Card));
    w.record_as(
        entry,
        line,
        json!({"kind":"effect","type":"payment"}),
        cause,
    );
    w.resource(entry, entry);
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
        return w.resource(entry, entry);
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
        let line =
            json!({"key":"@join","args":{"0":printed_title(system),"1":message,"separator":" · "}});
        (row("other", Some(t.side), line), "system")
    } else {
        (
            row(
                "economy",
                Some(t.side),
                attributed(message, w.disclosure(entry).print()),
            ),
            if payment { "payment" } else { "gain" },
        )
    };
    w.record(entry, r, json!({"kind":"effect","type":kind}));
    w.resource(entry, entry);
}

fn fact(
    w: &mut Writer<'_>,
    viewer: Side,
    game: &trace7_live::manual::Game,
    entry: &JournalEntry,
    joined_charge: bool,
) {
    let disclosure = w.disclosure(entry);
    let origin = disclosure.print();
    let other = |card: Source| origin.filter(|_| !disclosure.same(card));
    let mut cause = None;
    let (r, event) = match &entry.fact {
        Fact::Mulligan(side) => {
            let r = row(
                "other",
                Some(*side),
                language::msg(&format!("{} takes a mulligan", seat(*side))),
            );
            cause = Some(ReceiptCause::Rule("setup"));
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
        Fact::Purged { click_cost, .. } => {
            let (total, cards) = w.purged(entry);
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
            let line = row(
                "economy",
                Some(*side),
                json!({"key":format!("{} spends {{clicks}}",seat(*side)),
                    "args":{"clicks":{"key":"{n} click","args":{"n":1}}}}),
            );
            cause = Some(ReceiptCause::Rule("draw"));
            (line, json!({"kind":"effect","type":"payment"}))
        }
        Fact::SelectedServer { server, focus } => {
            let message = if *focus {
                let Some(source) = origin else {
                    return w.partial();
                };
                json!({"key":"@join","args":{"0":printed_title(source),"1":site(server),"separator":" · "}})
            } else {
                json!({"key":"Corp selects {server}","args":{"server":site(server)}})
            };
            return w.reminder(entry, row("other", Some(Side::Corp), message));
        }
        Fact::AssignedServer(server) => {
            if let Some(source) = origin {
                let msg = json!({"key":"@join","args":{"0":printed_title(source),"1":{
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
                let line = row("economy", Some(*side), join(parts));
                w.record_as(
                    entry,
                    line,
                    json!({"kind":"effect","type":"board"}),
                    Some(toll.cause),
                );
                w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
                return;
            }
            if *spent && let Some(credits) = w.activation_price(entry) {
                let n = amount.unsigned_abs();
                let key = match entry.origin.cause {
                    Cause::Expend(_) => "Corp spends {clicks} and {credits} to expend",
                    _ if *side == Side::Corp => "Corp spends {clicks} and {credits}",
                    _ => "Runner spends {clicks} and {credits}",
                };
                let message = json!({
                    "key": key,
                    "args":{"clicks":click_message(n),"credits":credit_message(credits)}
                });
                w.record(
                    entry,
                    row("economy", Some(*side), attributed(message, origin)),
                    json!({"kind":"effect","type":"payment"}),
                );
                w.detail(json!({"kind":"clicks","side":side,"amount":amount}));
                return;
            }
            let via = if let Cause::PrintOnly(source) = entry.origin.cause {
                // Keep the expired instruction's caption generic. The
                // disclosure carries its per-audience attribution.
                w.discloses(source.print.card().side);
                None
            } else {
                disclosure.title()
            };
            let line = click_change(*side, *amount, *spent, false, via);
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
            let message = json!({"key":"@join","args":{"0":printed_title(owner),"1":language::msg(name),"separator":" · "}});
            return w.reminder(entry, row("other", Some(owner.card().side), message));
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
                json!({"key":"@join","args":{"0":printed_title(owner),"1":note,"separator":" · "}});
            return w.reminder(entry, row("other", Some(owner.card().side), message));
        }
        Fact::NextClicks { side, amount } => {
            w.reminder(
                entry,
                click_change(*side, *amount, false, true, disclosure.title()),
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
            if let Some(uids) = w.draw_uids(entry) {
                event["uids"] = uids;
            }
            if let Some(source) = origin {
                event["source"] = source.name().into();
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
            let cards = joined_cards(&hand_prints(ids), " · ");
            let message = if let Some(owner) = origin {
                json!({"key":"@join","args":{"0":printed_title(owner),"1":cards,"separator":" · "}})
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
            host,
            public,
        } => {
            let effect = if *public {
                title(*target)
            } else {
                trace7_live::manual::view::ice_location_message(site(server), *position, *host)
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
            let message = json!({"key":"@join","args":{"0":printed_title(source),"1":target,"2":restriction,"separator":" · "}});
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::PrintedBreakLimit { count } => {
            let Some(source) = origin else { return };
            let restriction = json!({"key":"Runner can break only {n} printed subroutine per encounter this run","args":{"n":count}});
            let message = json!({"key":"@join","args":{"0":printed_title(source),"1":restriction,"separator":" · "}});
            w.reminder(entry, row("ice", Some(Side::Corp), message));
            return;
        }
        Fact::PrintedBreaksProtected => {
            let Some(source) = origin else { return };
            let restriction =
                language::msg("Runner can’t break printed subroutines this encounter");
            let message = json!({"key":"@join","args":{"0":printed_title(source),"1":restriction,"separator":" · "}});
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
                json!({"key":"@join","args":{"0":printed_title(source),"1":title(*ice),"2":boost,"3":language::msg("Extra subroutine"),"separator":" · "}})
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
            w.record(
                entry,
                row("ice", Some(Side::Corp), attributed(effect, origin)),
                json!({"kind":"effect","type":"board"}),
            );
            w.detail(json!({"kind":"subtype","uid":w.subject_uid(entry, *ice)}));
            return;
        }
        Fact::Reveal {
            side,
            ids,
            from,
            by_source,
        } => {
            let hand;
            let ids = if matches!(from, Some(trace7_live::manual::Location::Hand)) {
                hand = hand_prints(ids);
                &*hand
            } else {
                ids.as_slice()
            };
            let list = card_list(ids);
            let mut event = json!({"kind":"reveal","side":side,"ids":ids.iter().map(|id|id.name()).collect::<Vec<_>>()});
            if !entry.origin.cause.print_only()
                && let Some(source) = origin
            {
                event["source"] = source.name().into();
            }
            if let Some(from) = from {
                event["from"] = from.zone().into();
            }
            let line = if *by_source && let Some(source) = origin {
                row(
                    "other",
                    Some(*side),
                    json!({"key":"{card} reveals {card2}","args":{"card":printed_title(source),"card2":list}}),
                )
            } else {
                let msg =
                    json!({"key":format!("{} reveals {{card}}", seat(*side)),"args":{"card":list}});
                row(
                    "other",
                    Some(*side),
                    attributed(msg, origin.filter(|s| !ids.contains(s))),
                )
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
            line["cause"] = toll.cause.render(game);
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
        Fact::RunToll { .. } | Fact::StealFees { .. } => return,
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
            return w.resource(entry, entry);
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
            return w.resource(entry, entry);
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
            prevention(
                w,
                entry,
                card.print.card().side,
                effect,
                ("intercept", intercept.into()),
            )
        }
        Fact::DamagePrevented(hit) => {
            let side = hit.buyout.unwrap_or(hit.card.print.card().side);
            let (ty, amount) = damage(hit.kind, hit.prevented);
            let mut effect = json!({"key":"Prevented {damage}","args":{"damage":amount}});
            if hit.buyout.is_none() && hit.remaining == 0 {
                effect = json!({"key":"@join","args":{"0":{"key":"No hit"},"1":effect,"separator":" · "}});
            }
            let result = json!({"type":ty,"prevented":hit.prevented,"remaining":hit.remaining});
            prevention(w, entry, side, effect, ("damage", result))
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
                with_title(message, disclosure.title()),
            );
            let event = if *amount == 0 {
                json!({"kind":"effect","type":"damage"})
            } else {
                let losses = w.damage_losses(entry);
                let mut event = json!({"kind":"damage","type":ty,"amount":amount,"lethal":lethal,"lost":losses});
                if let Some(card) = origin {
                    event["source"] = card.name().into();
                    if let Some(formula) = formula {
                        event["formula"] = json!(formula);
                    }
                    // The source was installed at impact. A reaction can
                    // remove it before either adjacent board shows it.
                    if *installed_source && let Some(uid) = disclosure.uid() {
                        event["sourceUid"] = uid.into();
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
            if *public || w.has_view(owner) {
                event["id"] = card.print.name().into();
                event["uid"] = w.subject_uid(entry, *card).into();
            }
            if let Some(site) = from.origin(owner) {
                event["from"] = site.into();
            }
            if *public && let Some(line) = removal_line(*card, *reason) {
                return w.record(entry, line, event);
            }
            return w.silent(entry, event);
        }
        Fact::Resolved { card, removal, .. } => {
            let Some(uid) = disclosure.uid().filter(|_| disclosure.identifies(*card)) else {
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
            let event = json!({"kind":"resolve","side":card.print.card().side,
                "id":card.print.name(), "uid":uid, "destination":destination});
            if let Some(line) = removal.and_then(|reason| removal_line(*card, reason)) {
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
            let line = row("other", Some(*side), message);
            cause = Some(ReceiptCause::Rule("turn"));
            (line, json!({"kind":"discard","side":side,"count":count}))
        }
        Fact::Sabotage { source, hq, cards } => {
            let rd = cards.len().saturating_sub(*hq);
            let mut event = json!({"kind":"sabotage","side":"corp","hq":hq,"rd":rd});
            if w.has_view(Side::Corp) {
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
            if let (Some(source), Some(uid)) = (origin, disclosure.uid()) {
                event["start"]["sourceId"] = source.name().into();
                event["start"]["sourceUid"] = uid.into();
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
                w.resource(entry, entry);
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
                        amount, stealth, ..
                    } => credited(amount, stealth),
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
            let (Some(card), Some(uid)) = (origin, disclosure.uid()) else {
                return w.partial();
            };
            let mut replacement = json!({"server":server,
                "source":{"id":card.name(),"uid":uid}});
            let operation = if let Some(target) = target {
                replacement["target"] = target.id().into();
                json!({"key":"Breach {server} instead of {server2}",
                    "args":{"server":site(target.id()),"server2":site(server)}})
            } else {
                json!({"key":"Replaces the breach of {server}","args":{"server":site(server)}})
            };
            let mut args = json!({"0":printed_title(card),"1":operation,"separator":" · "});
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
        Fact::RunCreditsExpired(_) => return w.expire_run_credits(entry),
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
                    result["sourceUid"] = w.subject_uid(entry, *card).into();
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
            ..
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
            if let Some(parent) = w.parent_of(entry)
                && parent.origin == entry.origin
                && matches!(parent.fact, Fact::Credits(Transaction {
                    purpose: Some(PaymentReason::ExtraAccess { count, .. }), ..
                }) if usize::from(count) == *n)
            {
                // The payment already announced this same bonus. A
                // later, separately triggered bonus has its own reminder.
                return;
            }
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
            unpaid,
            from,
        } => {
            if w.discloses(Side::Runner) {
                let msg = trace7_live::manual::view::steal_declined(*id, restrictions, unpaid);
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
        Fact::ArchivesRevealed | Fact::ArchivesFlipped(_) => {
            let batch = match &entry.fact {
                Fact::ArchivesFlipped(cards) => cards.as_slice(),
                _ => game.archives_revealed(), // Older journals stored only the latest batch.
            };
            let Some(r) = archives::entry(batch) else {
                return;
            };
            let r = playback::messages::line(r).expect("public archives reveal");
            w.flipped(batch);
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
            w.detail(json!({"kind":"move","uid":w.subject_uid(entry, *card),"host":w.subject_uid(entry, *host)}));
            return;
        }
        Fact::HostedFaceup { card, host } | Fact::HostedFacedown { card, host, .. } => {
            // Hosting a facedown card discloses the destination, but
            // neither the print nor the handle it had before the move.
            let message = if matches!(entry.fact, Fact::HostedFaceup { .. }) {
                json!({"key":"{card} hosts {card2}",
                    "args":{"card":title(*host),"card2":title(*card)}})
            } else {
                json!({"key":"{card} hosts a facedown card","args":{"card":title(*host)}})
            };
            let line = row("other", Some(host.print.card().side), message);
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            let mut detail = json!({"kind":"move","uid":w.subject_uid(entry, *card),"host":w.subject_uid(entry, *host)});
            if let Some(uid) = w.hand_uid(entry) {
                detail["fromHand"] = json!({"side":card.print.card().side,"uid":uid});
            }
            w.detail(detail);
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
                w.detail(json!({"kind":"move","uid":w.subject_uid(entry, *card)}));
            }
            return;
        }
        Fact::RootSwap { from } => {
            let [(a, first), (b, second)] = from.as_ref();
            let msg = join(vec![language::msg("Swap"), site(first), site(second)]);
            w.record(
                entry,
                row("ice", Some(Side::Corp), msg),
                json!({"kind":"effect","type":"board"}),
            );
            for card in [a, b] {
                w.detail(json!({"kind":"move","uid":w.subject_uid(entry, *card)}));
            }
            return;
        }
        Fact::RootMoved { card, server, .. } => {
            let uid = w.subject_uid(entry, *card);
            let public = uid.is_some();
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
            w.detail(json!({
                "kind":"counter","counter":"advancement","uid":w.subject_uid(entry, *from),"amount":-amount
            }));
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
            // Scoring and forfeiting both announce the precise copy. A
            // subsequent score swap or removal cannot retract that fact.
            event["id"] = card.print.name().into();
            event["uid"] = w.subject_uid(entry, *card).into();
            if let Fact::Scored { from, .. }
            | Fact::AddedToScore {
                from: Some(from), ..
            } = &entry.fact
                && let Some(server) = from.origin(card.print.card().side)
            {
                event["from"] = server.into();
            }
            (
                captions::score(*card, *side, *points, kind, other(*card)),
                event,
            )
        }
        Fact::Trash {
            card,
            from,
            faceup,
            by,
            prevented_draw,
            payment,
            into_deck,
        } => {
            let side = card.print.card().side;
            let uid = w.subject_uid(entry, *card);
            let mut event = json!({"kind":"trash","side":side,"zone":from.zone()});
            if let Some(payment) = payment {
                event["cardPayment"] = json!(payment);
            }
            if *into_deck {
                event["destination"] = "deck".into();
            } else if w.removed_on_trash(entry.id, *card, from) {
                event["removed"] = true.into();
            }
            if let Some(server) = from.origin(side) {
                event["from"] = server.into();
            }
            // A later Archives breach can expose a card trashed facedown
            // from HQ, R&D or play. Use its orientation at the move
            // (engine/transcript.ts, Transcript.trash), never a later slot.
            let from_rd = side == Side::Corp && matches!(from, trace7_live::manual::Location::Deck);
            let known = *faceup || w.has_view(side);
            if let Some(uid) = uid {
                event["uid"] = uid.into();
            }
            if known {
                event["id"] = card.print.name().into();
            }
            if from_rd && w.has_view(side) {
                event["facedown"] = (!faceup).into();
            }
            if *prevented_draw && let Some(source) = origin {
                let reason = language::msg("Corp trashes the top card of R&D to stop the draw ·");
                let message = json!({"key":"@join","args":{"0":reason,"1":printed_title(source),"separator":" "}});
                w.record(entry, row("other", Some(Side::Corp), message), event);
                return;
            }
            let line = captions::trash(
                faceup.then_some(*card),
                other(*card),
                (matches!(from, trace7_live::manual::Location::Hand) && *by == Some(side))
                    .then_some(side),
            );
            if matches!(entry.origin.cause, Cause::Access { card: source, .. } if source.uid == card.uid)
            {
                cause = Some(ReceiptCause::Rule("access-trash"));
            }
            (line, event)
        }
        Fact::PowerCheck { met: true, .. } => return, // Announced by the resulting derez.
        Fact::PowerCheck {
            spent, met: false, ..
        } => (
            row(
                "other",
                Some(Side::Runner),
                power_check(w, entry, *spent, origin, None),
            ),
            json!({"kind":"effect","type":"board"}),
        ),
        Fact::Rezzed { card, .. } | Fact::Derezzed { card, .. } => {
            // The flip itself discloses the installed slot and print.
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
            let via = disclosure.caption().filter(|_| !disclosure.same(*card));
            let kind = if verb == "rez" && card.print.card().kind == trace7_live::manual::Kind::Ice
            {
                "ice"
            } else {
                "other"
            };
            let mut message = if verb == "derez"
                && let Some(parent) = w.parent_of(entry)
                && parent.origin == entry.origin
                && let Fact::PowerCheck {
                    target,
                    spent,
                    met: true,
                } = parent.fact
                && target == *card
            {
                power_check(w, parent, spent, via, Some(*card))
            } else {
                attributed(message, via)
            };
            if let Fact::Derezzed {
                lock: Some(source), ..
            } = &entry.fact
                && let Some(lock) = trace7_live::manual::cards::definition(source.print)
                    .and_then(|d| d.ice?.paid_lock)
            {
                message = json!({"key":"@join","args":{"0":message,"1":language::msg(lock.effect),"separator":" · "}});
            }
            let line = row(kind, Some(side), message);
            let cause = (verb == "rez" && via.is_none()).then_some(ReceiptCause::Rule("rez"));
            w.record_as(entry, line, json!({"kind":"effect","type":"board"}), cause);
            let uid = w.subject_uid(entry, *card);
            w.detail(json!({"kind":verb, "uid":uid}));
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
        Fact::HostedCopyPaid => (
            row("other", Some(Side::Runner), language::msg("flip one copy")),
            json!({"kind":"effect","type":"board","cardPayment":trace7_live::manual::CardPayment::FlipHostedCopy}),
        ),
        Fact::Flipped(card) => {
            let line = row("other", Some(card.print.card().side), title(*card));
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"flip","uid":w.subject_uid(entry, *card)}));
            return;
        }
        Fact::IdentityFace { identity, face } => {
            let id = identity.print;
            let message = json!({"key":"@join","args":{"0":{"key":"Identity"},"1":identity_title(id, *face),"separator":" · "}});
            let line = row("other", None, message);
            w.record(entry, line, json!({"kind":"effect","type":"board"}));
            w.detail(json!({"kind":"flip","uid":w.subject_uid(entry, *identity)}));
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
            let grant = origin.filter(|_| !disclosure.same_handle(*card));
            let mut event = if let Fact::Installed {
                host, swap, public, ..
            } = &entry.fact
            {
                let mut event = json!({"kind":"install","side":side});
                // Even on an explicit HQ swap the incoming pile belongs
                // to the owner. The public return is reported separately.
                let private = if swap.is_some() {
                    w.discloses(side)
                } else {
                    w.has_view(side)
                };
                if private
                    || swap.is_none() && matches!(zone, "hand" | "deck" | "discard" | "hosted")
                {
                    event["zone"] = zone.into();
                }
                if let Some(uid) = w.hand_uid(entry) {
                    event["handUid"] = uid.into();
                }
                if let Some(host) = host {
                    event["host"] = w.subject_uid(entry, *host).into();
                }
                if (*public || side == Side::Corp)
                    && let Some(grant) = grant
                {
                    event["source"] = grant.name().into();
                }
                event
            } else {
                json!({"kind":"play","side":side,"zone":zone})
            };
            // Installation announces a board slot, even if a reaction
            // immediately removes it. Only the owner sees the hand link.
            let visible = match &entry.fact {
                Fact::Installed { public, .. } => *public || w.has_view(side),
                _ => disclosure.identifies(*card),
            };
            if visible || matches!(entry.fact, Fact::Installed { .. }) {
                event["uid"] = w.subject_uid(entry, *card).into();
            }
            if visible {
                event["id"] = card.print.name().into();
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
                } if visible => {
                    let grant = grant.and_then(|origin| w.play_grant(origin));
                    let message = json!({"key":format!("{} plays {{card}}",seat(side)),"args":{"card":title(*card)}});
                    let line = row(
                        "other",
                        Some(side),
                        attributed(message, grant.as_ref().map(|(print, _, _)| *print)),
                    );
                    if *click_cost > 0 {
                        event["clickCost"] = (*click_cost).into();
                    }
                    if let Some((_, grant, action)) = grant {
                        cause = Some(grant);
                        event["grantedBy"] = action;
                    } else if entry.origin.cause == Cause::Play(*card) {
                        cause = Some(ReceiptCause::Rule("play"));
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
            let mut boost = json!({"source":w.subject_uid(entry, *source), "ice":w.subject_uid(entry, *ice),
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
            rows,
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
                // These are the same opaque handles as the visible ice.
                // Never disclose the grant or the Runner's intended rows.
                if !rows.is_empty() {
                    event["break"]["rowIds"] = json!(
                        rows.iter()
                            .map(|&id| game.row_handle(id))
                            .collect::<Vec<_>>()
                    );
                }
                if source.uid == ice.uid && paid > 0 {
                    let key = if indices.len() == 1 {
                        "Runner spends {credits} and breaks {n} subroutine"
                    } else {
                        "Runner spends {credits} and breaks {n} subroutines"
                    };
                    let args = json!({"n":indices.len(), "credits":credit_message(paid)});
                    let text = attributed(json!({"key":key,"args":args}), Some(ice.print));
                    return w.record(entry, row("ice", Some(Side::Runner), text), event);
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
                if *clicks > 0 {
                    // A printed or granted click break loses its full trigger
                    // cost once, even when only part of the batch resolves.
                    let delta = -i16::from(*clicks);
                    let loss = click_message_for(Side::Runner, delta, false, false);
                    let title = (source.uid == ice.uid).then_some(ice.print);
                    let text = attributed(join(vec![loss, message]), title);
                    w.record(entry, row("ice", Some(Side::Runner), text), event);
                    w.detail(json!({"kind":"clicks","side":"runner","amount":delta}));
                    return;
                }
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
            let mut args = json!({"separator":" · ","0":printed_title(source)});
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
                json!({"key":"@join","args":{"0":printed_title(ice),"1":text,"separator":" · "}})
            } else {
                text
            };
            let mut event = json!({"kind":"run","side":"corp"});
            if let Some(card) = replaced_by {
                event["replacedBy"] =
                    json!({"id":card.print.name(),"uid":w.subject_uid(entry, *card)});
            }
            (row("ice", Some(Side::Corp), message), event)
        }
    };
    w.record_as(entry, r, event, cause);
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

/// A purchased result can be interrupted or cancelled. Only an explicit
/// engine link may fold a payment into another caption. An earlier decision
/// keeps its original receipt when the result comes in a later step.
fn purchase<'a>(
    entry: &JournalEntry,
    t: Transaction,
    modifiers: &[trace7_live::manual::ModifierChange],
    later: &'a [JournalEntry],
) -> Option<&'a JournalEntry> {
    use trace7_live::manual::ModifierChange::Settlement;
    if matches!(
        t.purpose,
        Some(PaymentReason::Bypass | PaymentReason::FundingShare(_))
    ) {
        return bypass_result(entry, t, later);
    }
    let mut claims = modifiers.iter().filter_map(|change| match *change {
        Settlement { debit, result } if debit == entry.id => Some(result),
        _ => None,
    });
    let result = claims.next()?;
    if claims.next().is_some() {
        return None;
    }
    later
        .iter()
        .find(|e| e.id == result && e.origin.invocation == entry.origin.invocation)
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
    let initial = w.initial_balance(entry);
    if !initial && kind == CounterKind::Credits && w.silent_balance(entry, card, delta) {
        return;
    }
    // A transfer identifies both installed slots even when they leave
    // play before the next decision. Captions separately authorize names.
    let slot = w.subject_uid(entry, card);
    if !initial {
        let (line, cause) = if slot.is_none() {
            (masked(w), None)
        } else if kind == CounterKind::Advancement
            && delta == 1
            && entry.origin.cause == Cause::Rule(trace7_live::manual::Rule::Action)
        {
            (
                captions::advance(w, game, entry, card),
                Some(ReceiptCause::Rule("advance")),
            )
        } else {
            (captions::counter(w, entry, label), None)
        };
        w.record_as(entry, line, json!({"kind":"effect","type":"board"}), cause);
    }
    if matches!(kind, CounterKind::Credits) {
        w.resource(entry, entry);
    } else if let Some(uid) = slot {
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
