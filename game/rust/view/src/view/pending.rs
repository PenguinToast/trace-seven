mod breach;
mod inspect;
mod interrupt;
mod pile;
mod resource;
use super::*;
mod runner_choice;
pub(super) use inspect::choice as inspect_choice;
pub(super) use runner_choice::runner_choice;
use trace7_cards::{CorpEffect, Dividend};

fn break_question(g: &Game, question: Message) -> Message {
    if !g.group_break_declines() {
        return question;
    }
    Message {
        fields: json!({
            "key":"{0} ({1} skips repeats during this break.)",
            "args":{"0":question.fields, "1":msg("No").fields}
        }),
    }
}

fn contest_handle(g: &Game, p: &Piece) -> String {
    if g.anonymous_contest(p) {
        "access".into()
    } else {
        g.handle(p)
    }
}

pub fn psi_result(g: &Game, p: crate::psi::Resolution) -> Option<Value> {
    let rule = definition(p.template)?.psi?;
    let text = if p.corp == p.runner {
        rule.same
    } else {
        rule.different
    };
    let effect = Message::from_text(text, Some(p.source.print));
    let uid = if p.anonymous {
        "access".into()
    } else {
        g.journal_handle(p.source)
    };
    Some(
        json!({"kind":"psi","id":p.source.print.name(),"uid":uid,"corp":p.corp,
        "runner":p.runner,"effectMessage":effect.fields}),
    )
}

fn trace_info(
    trace: &trace7_cards::trace::Trace,
    print: PrintId,
    uid: String,
    base: i16,
    link: i16,
) -> Value {
    let message = Message::from_text(trace.consequence, Some(print));
    json!({"id":print.name(),"uid":uid,"base":base,"link":link,
        "consequenceMessage":message.fields})
}

pub fn trace_result(g: &Game, t: crate::trace::Resolution) -> Option<Value> {
    let uid = if t.anonymous {
        "access".into()
    } else {
        g.journal_handle(t.source)
    };
    let mut event = trace_info(t.rule()?, t.source.print, uid, t.base, t.link);
    event["kind"] = "trace".into();
    event["corp"] = t.corp.into();
    event["runner"] = t.runner.into();
    event["success"] = (t.strength() > t.resistance()).into();
    Some(event)
}

pub(super) fn location(g: &Game, uid: Uid) -> Option<Message> {
    g.servers.iter().find_map(|s| {
        [(&s.ice, "ice {0}"), (&s.root, "root {0}")]
            .into_iter()
            .find_map(|(pieces, key)| {
                pieces
                    .iter()
                    .position(|q| q.uid == uid)
                    .map(|i| server(&s.id).join(" · ", number(key, (i + 1) as i64)))
            })
    })
}

/// Reorder only the review list. Action indices still follow the current
/// trigger order, and missing sources never contribute a card handle.
fn order_review(g: &Game, order: &[Uid], learn: bool) -> Value {
    let prior = if learn { g.previous_order(g.side) } else { &[] };
    let mut cards = Vec::with_capacity(order.len());
    let mut changed = Vec::new();
    let mut remaining = order.to_vec();
    for source in prior {
        if let Some(i) = remaining.iter().position(|uid| *uid == source.uid) {
            let handle = g.uid(remaining.remove(i));
            if source.changed(g) {
                changed.push(handle.clone());
            }
            cards.push(handle);
        }
    }
    let missing = prior.len() - cards.len();
    let previous = !prior.is_empty();
    let mut added = Vec::new();
    for uid in remaining {
        let handle = g.uid(uid);
        if previous {
            added.push(handle.clone());
        }
        cards.push(handle);
    }
    json!({"cards":cards,"previous":previous,"added":added,"changed":changed,"missing":missing})
}

/// A public ordering window may be visible to both players. Only the
/// deciding player sees the source list and any private choices.
pub(super) fn reaction(g: &Game, seat: Side, v: &mut DecisionView) {
    current_reaction(g, seat, v);
    if let Some(queued) = g.queued_order(seat) {
        v.reaction["queued"] = Value::Array(
            queued
                .filter_map(|(uid, subject)| {
                    let p = g.piece(uid)?;
                    let mut row = json!({"uid":g.handle(p),"id":p.id.name()});
                    if let Some(print) = subject {
                        row["subject"] = print.name().into();
                    }
                    Some(row)
                })
                .collect(),
        );
    }
}

fn current_reaction(g: &Game, seat: Side, v: &mut DecisionView) {
    // Naming a server for a later breach suspends a turn-start trigger.
    // Everyone can see the installed source, only the actor gets the menu.
    if g.phase == Phase::Runner
        && let Some(runner::Pending::ChooseBreachServer { source, .. }) = &g.runner_pending
        && let Some(p) = g.public_piece(*source)
    {
        v.reaction = json!({"source":p.id});
        return;
    }
    if g.phase == Phase::Run
        && let Some(run) = &g.run
        && run.phase == run::Window::Bypass
        && let Some(p) = run.focus.and_then(|id| g.piece(id)).filter(|p| p.faceup)
    {
        v.reaction = json!({"source":p.id.name()});
        if seat == g.side {
            let pending: Vec<_> = run
                .pending_order()
                .filter_map(|(uid, _)| g.piece(uid).filter(|p| p.faceup).map(|p| p.id.name()))
                .collect();
            if !pending.is_empty() {
                v.reaction["pending"] = json!(pending);
            }
        }
        return;
    }
    if g.phase == Phase::Runner
        && let Some(run) = g.run.as_ref().filter(|r| r.successful)
        && let Some(source) = run.source
        && let Some(event) = g
            .runner
            .resolving
            .iter()
            .find(|p| p.uid == source && p.faceup)
        && match g.runner_pending.as_ref() {
            Some(runner::Pending::Modes(modes)) => modes.source == source,
            Some(
                runner::Pending::Discount { source: owner, .. }
                | runner::Pending::Stack { source: owner, .. }
                | runner::Pending::HeapBatch {
                    source: owner,
                    kind: Some(_),
                    ..
                },
            ) => *owner == source,
            Some(runner::Pending::Resource(pending)) => pending.source == source,
            _ => false,
        }
    {
        v.reaction = json!({"source":event.id});
        return;
    }
    if g.phase == Phase::Run
        && let Some(run) = g.run.as_ref()
        && matches!(
            run.phase,
            run::Window::Enter
                | run::Window::EncounterToll
                | run::Window::ApproachCost
                | run::Window::CorpToll
        )
        && let Some(source) = run.focus.and_then(|uid| g.piece(uid)).filter(|p| p.rezzed)
    {
        v.reaction = json!({"source":source.id.name()});
        return;
    }
    if g.phase == Phase::Runner
        && let Some(runner::Pending::Order { remaining }) = &g.runner_pending
    {
        let sources: Vec<_> = remaining
            .iter()
            .filter(|t| !t.deferred)
            .map(|t| t.source)
            .collect();
        let learn = remaining
            .iter()
            .all(|t| t.event == crate::Event::TurnStarted);
        show_order(g, seat, v, &sources, learn);
        return;
    }
    if g.phase == Phase::Run
        && let Some(run) = g.run.as_ref().filter(|r| r.order_key().is_some())
    {
        let sources: Vec<_> = run.pending_order().map(|(uid, _)| uid).collect();
        show_order(g, seat, v, &sources, false);
        return;
    }
    let Some(prompt) = g.prompt.filter(|_| g.phase == Phase::Choice) else {
        return;
    };
    if let Effect::OfferArchiveHost { target } | Effect::OfferArchiveRemoval { target, .. } =
        prompt.effect
        && let Some(source) = g.piece(prompt.source).filter(|p| p.faceup)
    {
        v.reaction = json!({"source":source.id.name()});
        if seat == g.side {
            let pending: Vec<_> = g
                .archives_alternates(target)
                .1
                .into_iter()
                .filter_map(|uid| g.piece(uid).filter(|p| p.faceup).map(|p| p.id.name()))
                .collect();
            if !pending.is_empty() {
                v.reaction["pending"] = json!(pending);
            }
        }
        return;
    }
    if matches!(
        prompt.effect,
        Effect::ReplaceBreach(_)
            | Effect::RunInstruction(_)
            | Effect::Aside(trace7_cards::selection::Aside::Pick)
            | Effect::OrderRd { .. }
    ) && g
        .run
        .as_ref()
        .is_some_and(|r| r.source == Some(prompt.source))
        && let Some(p) = g.piece(prompt.source)
    {
        v.reaction = json!({"source":p.id.name()});
        return;
    }
    if let Effect::Interrupt(rule) = prompt.effect {
        use trace7_cards::selection::Interrupt::*;
        if matches!(rule, TrashToReduce | RemoveToContinue)
            && let Some(p) = g.piece(prompt.source)
        {
            v.reaction = json!({"source":p.id.name()});
        }
        return;
    }
    // A choice within a firing subroutine belongs to the encounter.
    // The reaction banner is reserved for the separate triggered abilities.
    if prompt.event == Some(crate::Event::Subroutine) {
        return;
    }
    if let Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::DestinationFor { source, .. })) =
        prompt.effect
        && let Some(piece) = g
            .corp
            .resolving
            .iter()
            .find(|p| p.uid == source && p.faceup)
        && let Some(front) = definition(piece.id).and_then(|d| {
            d.modifiers.iter().find_map(|m| {
                if let trace7_cards::Modifier::FrontPrint(front) = m {
                    Some(*front)
                } else {
                    None
                }
            })
        })
    {
        v.reaction = json!({"source":piece.id.name(),"parent":front});
        return;
    }
    match prompt.effect {
        // A credit allocation suspends the bid question. Its public
        // outcome is recorded only after every source has settled.
        Effect::Trace(_) | Effect::Psi(_) if g.funding.is_some() => return,
        Effect::EncounterOffer => {
            if let Some(p) = g.piece(prompt.source).filter(|p| p.rezzed) {
                v.reaction = json!({"source":p.id.name()});
            }
            return;
        }
        Effect::Psi(_) => {
            if let Some(p) = g.piece(prompt.source)
                && let Some(rule) = g
                    .instruction_print(p.uid)
                    .and_then(definition)
                    .and_then(|d| d.psi)
            {
                let same = Message::from_text(rule.same, Some(p.id));
                let other = Message::from_text(rule.different, Some(p.id));
                let uid = contest_handle(g, p);
                v.psi_bid = json!({
                    "id":p.id.name(), "uid":uid,
                    "matchMessage":same.fields, "differMessage":other.fields,
                    "available":{"corp":crate::psi::available(g,Side::Corp),"runner":crate::psi::available(g,Side::Runner)}
                });
                if (p.rezzed
                    && matches!(
                        prompt.event,
                        Some(crate::Event::Encountered | crate::Event::FirstApproachHere)
                    ))
                    || (g.corp.scored.iter().any(|q| q.uid == p.uid)
                        && trace7_cards::effects(p.id, crate::Event::Scored)
                            .any(|e| matches!(e, Effect::Psi(_))))
                {
                    v.reaction = json!({"source":p.id.name()});
                }
                if let Some(print) = g
                    .instruction_print(p.uid)
                    .map(trace7_cards::rule_print)
                    .filter(|id| *id != p.id)
                {
                    v.psi_bid["copiedFrom"] = print.name().into();
                }
                let limit = crate::psi::limit(g);
                if g.locked_pool_event().is_some() {
                    v.psi_bid["poolLocked"] = true.into();
                }
                if limit < 2 {
                    v.psi_bid["limit"] = limit.into();
                }
            }
            return;
        }
        Effect::Trace(bid) => {
            if let Some(p) = g.piece(prompt.source)
                && let Some(trace) = crate::trace::rule(g, p.uid, bid)
            {
                let mut info = trace_info(
                    trace,
                    p.id,
                    contest_handle(g, p),
                    bid.base,
                    crate::trace::link(g, bid),
                );
                if bid.runner_first {
                    info["runnerFirst"] = true.into();
                }
                if let Some(paid) = bid.runner {
                    info["runner"] = paid.into();
                }
                if let Some(paid) = bid.corp {
                    info["corp"] = paid.into();
                }
                // The bid has its own continuation. Preserve a public
                // trigger across both bids, but not an ordinary fired row.
                let encounter = bid.row.is_none()
                    && p.rezzed
                    && g.run.as_ref().is_some_and(|r| {
                        r.phase == run::Window::EncounterIce && r.ice == Some(p.uid)
                    });
                let scored = g.corp.scored.iter().any(|q| q.uid == p.uid)
                    && trace7_cards::effects(p.id, crate::Event::Scored)
                        .any(|e| matches!(e, Effect::Trace(_)));
                if encounter || scored {
                    v.reaction = json!({"source":p.id.name()});
                }
                v.trace_bid = info;
            }
            return;
        }
        Effect::ClickToBypass
        | Effect::FollowUpRun
        | Effect::RunnerPile(trace7_cards::selection::RunnerPile::RecoverOne) => {
            if let Some(p) = g.runner.resolving.iter().find(|p| p.uid == prompt.source) {
                v.reaction = json!({"source":p.id.name()});
            }
            return;
        }
        Effect::Order(_) => {}
        _ => {
            // A mode that returned the source to HQ still belongs to the
            // same public activation. Never expose the card's new handle.
            if let Some(event) = prompt.event
                && crate::corp_extra::orders::modes::menu(g, prompt.source)
                    .is_some_and(|menu| menu.public_trigger == Some(event))
                && let Some(p) = g.corp.hand.iter().find(|p| p.uid == prompt.source)
            {
                v.reaction = json!({"source":p.id.name()});
                return;
            }
            // Only a public source can be identified to both players.
            let triggered = std::iter::once(&g.player(prompt.owner).identity).filter(|p| {
                prompt
                    .event
                    .is_some_and(|event| definition(p.id).and_then(|d| d.reaction(event)).is_some())
            });
            let mut public = triggered
                .chain(g.installed().filter(|p| p.rezzed && prompt.event.is_some()))
                .chain(&g.corp.scored)
                .chain(&g.runner.scored)
                .chain(g.corp.discard.iter().filter(|_| prompt.event.is_some()))
                .chain(g.rig.iter().filter(|_| {
                    (matches!(
                        prompt.event,
                        Some(crate::Event::TurnStarted | crate::Event::SuccessfulRdEnded)
                    ) && prompt.owner == Side::Runner)
                        || matches!(
                            prompt.effect,
                            Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)
                        )
                }));
            if let Some(source) = public.find(|p| p.uid == prompt.source && (p.faceup || p.rezzed))
            {
                v.reaction = json!({"source":source.id.name()});
            }
            return;
        }
    }
    show_order(
        g,
        seat,
        v,
        &g.trigger_order(),
        prompt.effect == Effect::Order(crate::Event::TurnStarted),
    );
}

/// The reorder control must contain precisely the instructions on the
/// deciding seat's menu. A held menu can differ from an ordinary Smart one.
pub fn expose_order<'a>(
    g: &Game,
    seat: Side,
    v: &mut Value,
    actions: impl Iterator<Item = &'a Action>,
) {
    if seat != g.side || g.order_occurrences().next().is_none() {
        return;
    }
    let offered: Vec<_> = actions
        .filter_map(|action| g.ordered_source(action))
        .collect();
    if !offered.is_empty() && offered.len() != g.order_occurrences().count() {
        let learn = g
            .prompt
            .is_some_and(|p| p.effect == Effect::Order(crate::Event::TurnStarted));
        v["reaction"]["order"] = order_review(g, &offered, learn);
    }
}

fn show_order(g: &Game, seat: Side, v: &mut DecisionView, order: &[Uid], learn: bool) {
    if seat == g.side {
        v.reaction = json!({"ordering":true,"order":order_review(g,order,learn)});
    } else if !order.is_empty()
        && order
            .iter()
            .all(|uid| g.piece(*uid).is_some_and(|p| p.rezzed || p.faceup))
    {
        v.reaction = json!({"ordering":true});
    }
}

pub(super) fn order_choice(g: &Game, p: &Piece, action: &Action) -> Value {
    use crate::corp::temporary::DerezTarget;
    let Some(event) = g.ordered_event(action) else {
        return Value::Null;
    };
    // A batch can include several event kinds (e.g. on-rez and a
    // counter from that same rez). The menu names the shared window.
    // Keep the individual event for that instruction's own hints.
    let Some(Effect::Order(window)) = g.prompt.map(|p| p.effect) else {
        return Value::Null;
    };
    let key = match window {
        crate::Event::TurnStarted | crate::Event::OpponentTurnStarted => Some("turnStart"),
        crate::Event::RunnerRemovedTag => Some("removeTag"),
        crate::Event::TagAvoided => Some("avoidedTag"),
        crate::Event::CorpCardTrashedByRunner => Some("trash"),
        crate::Event::Scored => Some("score"),
        crate::Event::Forfeited => Some("forfeit"),
        crate::Event::Rezzed => Some("rez"),
        crate::Event::FirstAgenda | crate::Event::StolenFromServer => Some("steal"),
        crate::Event::TurnEnded => Some("turnEnd"),
        crate::Event::SuccessfulRun => Some("success"),
        crate::Event::RunStarted => Some("runStart"),
        crate::Event::SuccessfulTrace => Some("successfulTrace"),
        crate::Event::SecretBid => Some("secretBid"),
        _ => None,
    };
    let public = g.ordered_trigger_subject(action);
    let mut row = order_entry(
        g,
        p,
        Some(event),
        key,
        public
            .map(|subject| subject.id)
            .or_else(|| g.ordered_draw_subject(action)),
        g.order_occurrences().map(|(id, _)| id),
    );
    if let Some(subject) = public {
        row["triggerSubject"] = g.handle(subject).into();
    }
    if let Some(delay) = g.ordered_derez(action) {
        let text = match delay {
            DerezTarget::Ice { site, .. } if g.server(site).is_some() => {
                nested("Derez ice protecting {0}", server(site))
            }
            DerezTarget::Installation(card)
                if g.installed().any(|target| {
                    target.uid == card.uid && target.handle == card.handle && target.rezzed
                }) =>
            {
                let title = msg("Derez").join(" · ", printed(card.print));
                if let Some(position) = location(g, card.uid) {
                    title.join(" · ", position)
                } else {
                    title
                }
            }
            _ => msg("No effect if resolved now."),
        };
        row["triggerMessage"] = text.fields;
    }
    row
}

fn copy_label(g: &Game, p: &Piece) -> Option<Message> {
    if p.id.card().side == Side::Corp {
        return location(g, p.uid);
    }
    let mut group = g.rig.iter().filter(|q| q.host == p.host);
    if let Some(uid) = p.host {
        let host = g.piece(uid)?;
        let title = if host.faceup || host.rezzed || host.id.card().side == g.side {
            printed(host.id)
        } else {
            location(g, uid)?
        };
        let n = group.position(|q| q.uid == p.uid)? + 1;
        return Some(Message {
            fields: json!({"key":"on {0} · {1}","args":{"0":title.fields,"1":n}}),
        });
    }
    // Count every face-up copy, including copies that have already resolved.
    let n = group
        .filter(|q| q.faceup && q.id == p.id)
        .position(|q| q.uid == p.uid)?;
    Some(number("#{0}", (n + 1) as i64))
}

pub(super) fn order_entry(
    g: &Game,
    p: &Piece,
    event: Option<crate::Event>,
    key: Option<&str>,
    subject: Option<PrintId>,
    mut order: impl Iterator<Item = Uid>,
) -> Value {
    let mut label = printed(p.id);
    if order.any(|uid| uid != p.uid && g.piece(uid).is_some_and(|q| q.id == p.id))
        && let Some(suffix) = copy_label(g, p)
    {
        label = label.join(" · ", suffix);
    }
    if let Some(subject) = subject {
        label = label.join(" · ", printed(subject));
    }
    let mut row = actions::link(g, p, label.action("choice"));
    row["pickPurpose"] = "order".into();
    let key = match event {
        Some(crate::Event::CorpCardDrawn | crate::Event::RunnerCardDrawn) => Some("cardDrawn"),
        _ => key,
    };
    if let Some(key) = key {
        row["trigger"] = key.into();
    }
    if let Some((key, text)) = event.and_then(|event| g.order_label(p, event)) {
        let message = Message::from_text(text, Some(p.id));
        row["trigger"] = key.into();
        row["triggerMessage"] = message.fields;
    } else if let Some(quote) = event.and_then(|event| g.order_quote(p, event)) {
        if let Some(income) = quote.income {
            row["triggerIncome"] = income.into();
        }
        if let Some(message) = Message::from_parts(quote.parts, p.id) {
            row["triggerMessage"] = message.fields;
        }
    }
    row
}

/// Unrevealed installations are identified by a legal slot, independently
/// of the print seen by the other seat.
pub(super) fn target(g: &Game, p: &Piece, kind: &str, purpose: &str) -> Value {
    let mut row = if p.id.card().side == g.side || p.faceup || p.rezzed {
        actions::link(g, p, printed(p.id).action(kind))
    } else {
        let mut row = location(g, p.uid)
            .unwrap_or_else(|| msg("Facedown card"))
            .action(kind);
        row["card"] = g.handle(p).into();
        row
    };
    if !purpose.is_empty() {
        row["pickPurpose"] = purpose.into();
    }
    row
}

pub(super) fn select(g: &Game, uid: Uid) -> Value {
    let Some(p) = g.piece(uid) else {
        return Value::Null;
    };
    if g.phase == Phase::Replace {
        return actions::select(g, p, "replace");
    }
    use trace7_cards::Orders::*;
    let purpose = match g
        .prompt
        .as_ref()
        .map(|d| d.effect)
        .or_else(|| g.start_question().map(|q| q.instruction()))
    {
        Some(Effect::Resolve(_)) => "",
        Some(Effect::DiscardExcessGrip) => {
            let mut row = target(g, p, "select", "");
            row["pickVerbMessage"] = msg("Discard").fields;
            return row;
        }
        Some(Effect::StackFromGrip(_)) => {
            let mut row = target(g, p, "select", "order");
            row["pickVerbMessage"] = msg("Apply order").fields;
            return row;
        }
        Some(Effect::RezPayment(_)) => {
            let cost = g.prompt.and_then(|prompt| g.rez_cost(prompt.source));
            let Some(trace7_cards::rez::Cost::Forfeit { verb, discount, .. }) = cost else {
                return target(g, p, "select", "");
            };
            if discount.is_none() && g.forfeit_substitutes().next().is_some() {
                return target(g, p, "select", "");
            }
            let mut row = target(g, p, "select", "forfeit");
            if verb {
                row["pickVerbMessage"] = msg("Forfeit").fields;
            }
            return row;
        }
        Some(Effect::RehostTrojan) => {
            let mut row = target(g, p, "select", "");
            row["pickVerbMessage"] = msg("Move").fields;
            return row;
        }
        Some(Effect::Inspect(step)) => return inspect::target_card(g, p, step),
        Some(Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::TrashRevealedGrip))) => {
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            return row;
        }
        Some(Effect::OrderRd { side, .. }) => return breach::position(g, p, side),
        Some(Effect::SiftRd { step, .. }) => return breach::sift_target(g, p, step),
        Some(Effect::TrashThenOrderStack(_) | Effect::OrderStack(_)) => {
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            if let Some(index) = g.runner.deck.iter().position(|q| q.uid == p.uid) {
                row["deckPosition"] = (index + 1).into();
            }
            return row;
        }
        Some(Effect::Predict(_)) | Some(Effect::OnPass { .. }) => {
            return target(g, p, "select", "");
        }
        Some(Effect::ChooseReplacement) => {
            let Some(run) = &g.run else {
                return Value::Null;
            };
            return order_entry(
                g,
                p,
                None,
                Some("replaceBreach"),
                None,
                run.breach_choices.iter().copied(),
            );
        }
        Some(Effect::OfferReplacement(trace7_cards::AlternativeBreach::ReturnArchive)) => {
            return target(g, p, "select", "");
        }
        Some(Effect::Interrupt(_)) => return interrupt::pick(g, p),
        Some(Effect::RunInstruction(rule)) => return breach::instruction_pick(g, p, rule),
        Some(Effect::ReplaceBreach(rule)) => return breach::select(g, p, rule),
        Some(Effect::ChooseHost(_)) => return target(g, p, "select", "hostOnIce"),
        Some(Effect::Aside(trace7_cards::selection::Aside::Pick)) => {
            let mut row = target(g, p, "select", "");
            row["pickVerbMessage"] = msg("Access").fields;
            row["pickByTitle"] = true.into();
            return row;
        }
        Some(Effect::Aside(trace7_cards::selection::Aside::Grip)) => {
            return target(g, p, "select", "trash");
        }
        Some(Effect::TrashProtectingIce(_)) => return target(g, p, "select", "trash"),
        Some(Effect::RunnerPile(rule)) => return pile::option(g, p, rule),
        Some(Effect::ToGrip(rule)) => {
            let mut row = target(g, p, "select", "");
            if let Some((_, verb)) = rule.group() {
                row["pickVerbMessage"] = msg(verb).fields;
            } else if !matches!(rule, trace7_cards::selection::ToGrip::Installed { .. }) {
                row["pickByTitle"] = true.into();
            }
            return row;
        }
        Some(Effect::Order(_)) => return order_choice(g, p, &Action::Select(p.uid)),
        Some(Effect::Corp(e)) => match e {
            CorpEffect::OptionalAgendaCounter | CorpEffect::RepeatScore { .. } => "",
            CorpEffect::ForfeitCost if g.forfeit_substitutes().next().is_some() => "",
            CorpEffect::ForfeitCost | CorpEffect::Forfeit { count: 1, .. } => "forfeit",
            CorpEffect::AdvanceTimes { .. } => "",
            CorpEffect::Forfeit { .. } => {
                let mut row = target(g, p, "select", "forfeit");
                row["pickVerbMessage"] = msg("Forfeit").fields;
                return row;
            }
            CorpEffect::ShuffleInstalledForSteal(_) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Shuffle").fields;
                return row;
            }
            CorpEffect::ExchangeStorage => "",
            CorpEffect::RunnerTrash(_) => "",
            CorpEffect::KeepFromRd(_) | CorpEffect::TrashFromRd(_) => {
                let verb = if matches!(e, CorpEffect::KeepFromRd(_)) {
                    "Add"
                } else {
                    "Trash"
                };
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::FlipArchives { .. } | CorpEffect::RecycleFlipped(_) => {
                let (purpose, verb) = if matches!(e, CorpEffect::FlipArchives { .. }) {
                    ("", "Flip")
                } else {
                    ("recycle", "Shuffle")
                };
                let mut row = target(g, p, "select", purpose);
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::StackFlipped => "",
            CorpEffect::InstallIceAnywhere | CorpEffect::BuildRemote { .. } => {
                let mut row = target(g, p, "select", "");
                row["installCost"] = 0.into();
                if g.corp.discard.iter().any(|q| q.uid == uid) {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            CorpEffect::ReplaceHeapTrash => {
                let mut row = actions::select(g, p, "");
                row["pickByTitle"] = true.into();
                return row;
            }
            CorpEffect::Build(step) => {
                use trace7_cards::orders::Build::*;
                let mut row = target(g, p, "select", "install");
                if let Top(top) = step
                    && let Some(index) = top.into_iter().flatten().position(|id| id == uid)
                {
                    row["deckPosition"] = (index + 1).into();
                }
                if let Search(_) = step {
                    row["pickByTitle"] = true.into();
                    row["installCost"] = 0.into();
                }
                return row;
            }
            CorpEffect::TemporaryRez
            | CorpEffect::DiscountedSubtypeRez
            | CorpEffect::ChooseHqAccess => "",
            CorpEffect::Orders(ClearViruses) => {
                let mut row = target(g, p, "select", "purge");
                row["pickVerbMessage"] = msg("Clear viruses").fields;
                return row;
            }
            CorpEffect::Orders(PlayOrInstallAtThreat(_)) => "install",
            CorpEffect::Orders(PlayNonterminal) => "playOperation",
            CorpEffect::DenyRunWithRez { .. } => "",
            CorpEffect::RezAttackedIce(_) | CorpEffect::DerezScheduledIce(_) => {
                let (purpose, verb) = if matches!(e, CorpEffect::DerezScheduledIce(_)) {
                    ("derez", "Derez")
                } else {
                    ("", "Rez")
                };
                let mut row = target(g, p, "select", purpose);
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }

            CorpEffect::TrashForEncounter(_) => "trash",
            CorpEffect::InstallAtSubject(_) => "install",
            CorpEffect::SwapIce(_) | CorpEffect::MoveAdvancement(_) => "",
            CorpEffect::SelectCards(trace7_cards::Selection::Transfer { from, .. }) => {
                match g
                    .prompt
                    .and_then(|q| g.piece(q.source))
                    .and_then(|p| definition(p.id)?.order_rule)
                {
                    Some(trace7_cards::orders::Rule::Transfer { purposes: true, .. }) => {
                        if from.is_some() {
                            "advance"
                        } else {
                            "removeAdvancement"
                        }
                    }
                    _ => "",
                }
            }
            CorpEffect::SelectCards(trace7_cards::Selection::OfferAdvancement) => "advance",
            CorpEffect::SelectCards(trace7_cards::Selection::RecycleAgendaForPoints) => {
                let mut row = target(g, p, "select", "");
                if g.corp.discard.iter().any(|q| q.uid == uid)
                    && g.run
                        .as_ref()
                        .is_none_or(|r| r.breach_server() != "archives" || r.index == 0)
                {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            CorpEffect::AlternateTrash { .. } => "trash",
            CorpEffect::CycleToBottom | CorpEffect::BottomFromHand => {
                let verb = if e == CorpEffect::BottomFromHand {
                    "Bottom"
                } else {
                    "Move"
                };
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::RedrawFromHand | CorpEffect::ReturnToGrip(_) => {
                let verb = if e == CorpEffect::RedrawFromHand {
                    "Shuffle"
                } else {
                    "Return"
                };
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::Batch(batch) => {
                let mut row = target(g, p, "select", batch.purpose());
                if !matches!(batch, trace7_cards::orders::Batch::OrderIce { .. }) {
                    row["pickVerbMessage"] = msg(batch.verb()).fields;
                }
                if let trace7_cards::orders::Batch::RunnerTrashKind { per, .. } = batch {
                    row["pickGain"] = per.into();
                }
                if matches!(batch, trace7_cards::orders::Batch::DerezIceForCost(_)) {
                    row["pickGain"] = p.id.card().cost.unwrap_or_default().into();
                }
                if let Some(per) = g
                    .prompt
                    .and_then(|q| g.piece(q.source))
                    .and_then(|p| definition(p.id)?.batch_plan(batch).gain)
                {
                    row["pickGain"] = per.into();
                }
                return row;
            }
            CorpEffect::ShuffleUpToFromHand(_)
            | CorpEffect::Recycle(_)
            | CorpEffect::RecycleIfChosen(_)
            | CorpEffect::ShuffleFromHand(_) => {
                let mut row = target(g, p, "select", "recycle");
                row["pickVerbMessage"] = msg("Shuffle").fields;
                return row;
            }
            CorpEffect::Orders(TrashIceForInstall | RezForDiscount(_)) => "",
            CorpEffect::Orders(Recover(_)) => "install",
            CorpEffect::Orders(TrashInstalled(_) | ProtectPrinted) => "trash",
            CorpEffect::Orders(ChooseUpgrade | ForceAnotherEncounter | RevealAgenda(_)) => {
                let verb = match e {
                    CorpEffect::Orders(ChooseUpgrade) => "Move",
                    CorpEffect::Orders(ForceAnotherEncounter) => "Encounter",
                    _ => "Reveal",
                };
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg(verb).fields;
                if matches!(
                    e,
                    CorpEffect::Orders(RevealAgenda(
                        trace7_cards::Origin::Deck | trace7_cards::Origin::Archives
                    ))
                ) {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            CorpEffect::Orders(AddAgenda(source)) => {
                let mut row = target(g, p, "select", "");
                if matches!(
                    source,
                    trace7_cards::orders::AgendaSource::FacedownArchives { .. }
                ) {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            CorpEffect::Orders(InstallPair { .. }) => {
                let mut row = target(g, p, "select", "install");
                row["fixedServer"] = "new".into();
                if let Some((_, cost)) = g.install_destinations(p).find(|(site, _)| *site == "new")
                {
                    row["installCost"] = cost.into();
                }
                return row;
            }
            CorpEffect::Orders(InstallFrom(origin) | InstallSeveral { origin, .. }) => {
                let spec = g
                    .prompt
                    .map(|d| crate::corp_extra::orders::install::terms(g, d.source));
                let mut row = target(
                    g,
                    p,
                    "select",
                    if spec.is_none_or(|s| s.purpose) {
                        "install"
                    } else {
                        ""
                    },
                );
                if let Some((verb, _)) = spec.and_then(|s| s.pick) {
                    row["pickVerbMessage"] = msg(verb).fields;
                }
                if spec.is_some_and(|s| {
                    s.quote
                        && (s.price == trace7_cards::orders::InstallPrice::Free
                            || p.id.card().kind != Kind::Ice)
                }) {
                    row["installCost"] = 0.into();
                }
                if matches!(
                    origin,
                    trace7_cards::Origin::Deck | trace7_cards::Origin::Search
                ) || g.corp.discard.iter().any(|q| q.uid == uid)
                {
                    row["pickByTitle"] = true.into();
                }
                if let trace7_cards::Origin::Top(_) = origin
                    && let Some(i) = g.corp.deck.iter().position(|q| q.uid == uid)
                {
                    row["deckPosition"] = (i + 1).into();
                }
                return row;
            }
            CorpEffect::Orders(PlaceOn {
                target: trace7_cards::orders::Placement::AdvanceableIce,
                ..
            }) => "",
            CorpEffect::Orders(AdvanceLocal)
                if g.prompt
                    .and_then(|p| g.piece(p.source))
                    .and_then(|p| definition(p.id))
                    .is_some_and(|d| {
                        matches!(
                            d.order_rule,
                            Some(trace7_cards::orders::Rule::AdvanceLocal {
                                targets: trace7_cards::orders::LocalCards::OtherRoot,
                                ..
                            })
                        )
                    }) =>
            {
                ""
            }
            CorpEffect::Orders(
                AdvanceThenAccess { .. }
                | AdvanceLocal
                | BuyAdvancement(_)
                | Place(_)
                | PlaceOn { .. }
                | Distribute(_),
            ) => "advance",
            CorpEffect::Orders(DerezWithSource) => "derez",
            CorpEffect::SelectCards(trace7_cards::Selection::InstallInOtherRemote(_)) => {
                let mut row = target(g, p, "select", "install");
                if let Some((site, cost)) = g.fixed_remote_install(uid) {
                    row["fixedServer"] = site.into();
                    actions::server_review(g, p, site, cost, &mut row);
                }
                return row;
            }
            CorpEffect::SelectCards(
                trace7_cards::Selection::AdvanceRoot
                | trace7_cards::Selection::AdvanceProtectingIce
                | trace7_cards::Selection::OfferFirstAdvancement,
            ) => "advance",
            CorpEffect::SelectCards(
                trace7_cards::Selection::SearchMatching
                | trace7_cards::Selection::SearchToTop
                | trace7_cards::Selection::BottomAgenda { archives: false }
                | trace7_cards::Selection::OrderTop(_)
                | trace7_cards::Selection::RevealToHq(_),
            ) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                return row;
            }
            CorpEffect::SelectCards(
                trace7_cards::Selection::SearchToHq | trace7_cards::Selection::ReturnInstalled,
            ) => {
                let mut row = target(g, p, "select", "");
                if matches!(
                    e,
                    CorpEffect::SelectCards(trace7_cards::Selection::SearchToHq)
                ) {
                    row["pickByTitle"] = true.into();
                }
                row["pickVerbMessage"] = msg("To HQ").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::SearchSubtype(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                row["pickVerbMessage"] = msg("Reveal").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::RecycleAgendas { .. }) => "recycle",
            CorpEffect::SelectCards(
                trace7_cards::Selection::PayTrash | trace7_cards::Selection::TrashKinds { .. },
            ) => "trash",
            CorpEffect::SelectCards(
                trace7_cards::Selection::TrashInstalledRunner
                | trace7_cards::Selection::TrashRunnerUpTo(_)
                | trace7_cards::Selection::TrashEquipment(_),
            ) => "trash",
            CorpEffect::SelectCards(
                step @ (trace7_cards::Selection::TrashOrReveal
                | trace7_cards::Selection::Installed { .. }),
            ) if step == trace7_cards::Selection::TrashOrReveal
                || g.prompt
                    .and_then(|q| crate::corp_extra::selection::target(g, q.source))
                    .is_some_and(|t| {
                        matches!(
                            t.destination,
                            trace7_cards::selection::Destination::MatchTrashCost
                        )
                    }) =>
            {
                let label = if step == trace7_cards::Selection::TrashOrReveal {
                    msg(if g.corp.hand.iter().any(|q| q.uid == uid) {
                        "Trash"
                    } else {
                        "Turn faceup"
                    })
                } else {
                    number("Limit {0}₡", p.id.card().cost.unwrap_or(0))
                };
                let mut row = target(g, p, "select", "trash");
                if step == trace7_cards::Selection::TrashOrReveal
                    && g.corp.discard.iter().any(|q| q.uid == uid)
                {
                    row["pickByTitle"] = true.into();
                }
                row["pickVerbMessage"] = label.fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::Installed { .. }) => {
                let spec = g
                    .prompt
                    .map(|q| q.source)
                    .or_else(|| g.start_question().map(|q| q.source))
                    .and_then(|source| crate::corp_extra::selection::target(g, source));
                if let Some(t) = spec
                    && matches!(
                        t.destination,
                        trace7_cards::selection::Destination::ShuffleIntoStack
                    )
                {
                    let mut row = target(g, p, "select", t.purpose);
                    row["pickVerbMessage"] = msg("Shuffle in").fields;
                    return row;
                }
                if let Some(t) = spec
                    && let trace7_cards::selection::Destination::TrashForQuoted(n) = t.destination
                {
                    let mut row = target(g, p, "select", t.purpose);
                    row["pickVerb"] = "Trash".into();
                    row["pickGain"] = n.into();
                    return row;
                }
                spec.map_or("", |t| t.purpose)
            }
            CorpEffect::SelectCards(trace7_cards::Selection::SwapApproached) => {
                let mut row = target(g, p, "select", "");
                if let Some(trace7_cards::orders::Rule::ReplaceIce { verb, .. }) = g
                    .prompt
                    .and_then(|d| g.piece(d.source))
                    .and_then(|q| definition(q.id))
                    .and_then(|d| d.order_rule)
                {
                    row["pickVerbMessage"] = msg(verb).fields;
                }
                return row;
            }
            CorpEffect::Orders(TrashIceForSlot) => "trash",
            CorpEffect::Orders(PlayTopOperations(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Play").fields;
                if let Some(i) = crate::corp_extra::orders::top::position(g, p.handle) {
                    row["deckPosition"] = (i + 1).into();
                }
                return row;
            }
            CorpEffect::Orders(PlayOperations {
                origin: trace7_cards::Origin::Deck,
                ..
            }) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                if g.prompt
                    .and_then(|q| g.piece(q.source))
                    .and_then(|card| definition(card.id)?.order_rule)
                    .is_some_and(|rule| {
                        matches!(
                            rule,
                            trace7_cards::orders::Rule::PlayFromDeck { reveal: false, .. }
                        )
                    })
                {
                    row["pickVerbMessage"] = msg("Play").fields;
                }
                return row;
            }
            CorpEffect::Orders(TrashGripToBreak | OfferHqForResource | ChooseTrashResource) => {
                "trash"
            }
            CorpEffect::Orders(
                ReturnForExit | StackNominated(_) | SwapOther | SwapPartner(_) | MuteResource(_)
                | TakeHostedProgram | InheritDefense,
            ) => "",
            CorpEffect::Orders(ExchangeSelfIce(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Swap in").fields;
                return row;
            }
            CorpEffect::Orders(ShuffleOneFromHq | ShuffleHandPick) => {
                let verb = if e == CorpEffect::Orders(ShuffleHandPick) {
                    "Shuffle"
                } else {
                    "Shuffle in"
                };
                let mut row = target(g, p, "select", "recycle");
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::PutOnTop) => "returnToDeck",
            CorpEffect::SelectCards(trace7_cards::Selection::TopOfDeck) => {
                let mut row = target(g, p, "select", "returnToDeck");
                row["pickVerbMessage"] = msg("Put on top").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::ForfeitForRez { .. }) => {
                return target(g, p, "select", "forfeit");
            }
            CorpEffect::SelectCards(trace7_cards::Selection::WakeIce(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Rez").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::AwardAdvancement { .. }) => {
                return target(g, p, "select", "advance");
            }
            CorpEffect::SelectCards(
                trace7_cards::Selection::GrantedPlay | trace7_cards::Selection::PaidTransaction,
            ) => return target(g, p, "select", "playOperation"),
            CorpEffect::SelectCards(trace7_cards::Selection::Alliance) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::ProtectCopies(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Reveal").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::TrashProgramToExit) => {
                return target(g, p, "select", "trash");
            }
            CorpEffect::SelectCards(trace7_cards::Selection::RevealArchivedIce) => {
                let mut row = target(g, p, "select", "");
                let verb = msg("Turn faceup");
                row["pickVerbMessage"] = verb.fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::SwapWithRd {
                chosen: None, ..
            }) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                if let Some(i) = g.corp.deck.iter().position(|p| p.uid == uid) {
                    row["deckPosition"] = (i + 1).into();
                }
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::FilterRd(_)) => {
                let mut row = target(g, p, "select", "trash");
                if let Some(i) = g.corp.deck.iter().position(|p| p.uid == uid) {
                    row["deckPosition"] = (i + 1).into();
                }
                return row;
            }
            CorpEffect::BottomFromArchives { count: 1, .. }
            | CorpEffect::SelectCards(trace7_cards::Selection::BottomAgenda { archives: true }) => {
                let mut row = target(g, p, "select", "");
                if g.run
                    .as_ref()
                    .is_none_or(|r| r.breach_server() != "archives" || r.index == 0)
                {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::DerezToBoost { .. }) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Derez").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::EncounterLocalIce) => {
                let mut row = target(g, p, "select", "");
                row["pickVerbMessage"] = msg("Encounter").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::TrashFromHq) => "trash",
            CorpEffect::ToHq(
                trace7_cards::orders::Search::RevealMatchingArchives
                | trace7_cards::orders::Search::RevealIce,
            ) => "",
            CorpEffect::ToHq(trace7_cards::orders::Search::FromArchives) => "recover",
            CorpEffect::OptionalRecover
            | CorpEffect::ToHq(trace7_cards::orders::Search::OptionalArchives) => "recover",
            CorpEffect::ToHq(trace7_cards::orders::Search::Recover) => {
                let mut row = target(g, p, "select", "recover");
                row["pickByTitle"] = true.into();
                return row;
            }
            CorpEffect::ToHq(search) => {
                let purpose =
                    if matches!(search, Search::RevealAgenda | Search::AgendaOrOperation(_)) {
                        "recover"
                    } else {
                        ""
                    };
                let mut row = target(g, p, "select", purpose);
                use trace7_cards::orders::Search;
                if !matches!(
                    search,
                    Search::Copies { .. }
                        | Search::Many { .. }
                        | Search::UpTo(_)
                        | Search::Sysops(_)
                ) {
                    row["pickByTitle"] = true.into();
                }
                if !matches!(
                    search,
                    Search::Product | Search::Any | Search::Unrestricted | Search::RecoverOperation
                ) {
                    let verb = match search {
                        Search::Copies { first: Some(_), .. }
                        | Search::Sysops(_)
                        | Search::AgendaOrOperation(_)
                        | Search::RevealAgenda => "Reveal",
                        Search::Many { reveal: true, .. } => "Add",
                        Search::UpTo(_) => "Add to HQ",
                        _ => "To HQ",
                    };
                    row["pickVerbMessage"] = msg(verb).fields;
                }
                return row;
            }
            CorpEffect::TrashResourceOrLose(_)
            | CorpEffect::OptionalTrashResource
            | CorpEffect::OptionalTrashTrojan
            | CorpEffect::TrashFromHand => "trash",
            CorpEffect::TrashResources { count: 1, .. } => "",
            CorpEffect::DiscardAny
            | CorpEffect::TrashResources { .. }
            | CorpEffect::TrashPrograms(_)
            | CorpEffect::TrashRig { .. } => {
                let mut row = target(g, p, "select", "trash");
                row["pickVerbMessage"] = msg("Trash").fields;
                return row;
            }
            CorpEffect::OptionalAdvance { .. }
            | CorpEffect::OptionalPaidAdvance(_)
            | CorpEffect::MatchAdvancementOnOtherIce
            | CorpEffect::AdvanceIce(_)
            | CorpEffect::ResolveDividend(Dividend::Advance(_)) => "advance",
            CorpEffect::ResolveDividend(Dividend::InstallFromArchives) => "install",
            _ => "",
        },
        Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => "discard",
        Some(Effect::AdvancePrevious(_)) => "advance",
        Some(Effect::TrashAsCost(_) | Effect::TrashProgramOrHardware) => "trash",
        Some(Effect::RequireRezIce(_)) => {
            let mut row = target(g, p, "select", "");
            row["pickVerbMessage"] = msg("Rez").fields;
            return row;
        }
        Some(Effect::OptionalRezIce | Effect::SelectRezIce(_) | Effect::RezFree) => "",
        _ => match g.run.as_ref().map(|r| r.phase) {
            Some(run::Window::OtherRoot) => "access",
            Some(run::Window::Install) => {
                let mut row = target(g, p, "select", "install");
                if let Some((site, price)) = g.fixed_ice_install() {
                    row["fixedServer"] = site.into();
                    row["installCost"] = price.into();
                    row["serverInstall"] =
                        json!({"server":site,"zone":"ice","minimum":0,"cost":price});
                } else if p.id.card().kind != Kind::Ice
                    || g.run.as_ref().is_some_and(|r| {
                        matches!(
                            r.install_source,
                            trace7_cards::ice::InstallFrom::FreeOtherIce
                                | trace7_cards::ice::InstallFrom::FreeProtectOther
                                | trace7_cards::ice::InstallFrom::FreeIceFromArchives
                        )
                    })
                {
                    row["installCost"] = 0.into();
                }
                return row;
            }
            Some(run::Window::SelectTrash)
                if g.run.as_ref().and_then(|r| r.trash).is_some_and(|rule| {
                    rule.alternative == trace7_cards::ice::TrashChoice::DeclineEnds
                }) =>
            {
                ""
            }
            Some(run::Window::CostCards | run::Window::SelectTrash) => "trash",
            Some(run::Window::Pick(trace7_cards::ice::Pick::TrashGrip)) => "trash",
            Some(run::Window::Pick(trace7_cards::ice::Pick::Advance)) => "advance",
            Some(run::Window::Pick(trace7_cards::ice::Pick::ReturnToDeck)) => "returnToDeck",
            Some(run::Window::Pick(trace7_cards::ice::Pick::ShuffleIntoDeck)) => "recycle",
            Some(run::Window::GripCost) => {
                let mut row = target(g, p, "select", "trash");
                if g.run
                    .as_ref()
                    .and_then(|r| r.grip_progress())
                    .is_some_and(|(n, _)| n == 1)
                {
                    return row;
                }
                row["pickVerbMessage"] = msg("Trash").fields;
                return row;
            }
            _ => "",
        },
    };
    let mut row = target(g, p, "select", purpose);
    if matches!(
        g.prompt.map(|d| d.effect),
        Some(Effect::Corp(CorpEffect::Orders(Arrange(_))))
    ) && let Some(i) = g.corp.deck.iter().position(|p| p.uid == uid)
    {
        row["deckPosition"] = (i + 1).into();
    }
    if matches!(
        g.prompt.map(|p| p.effect),
        Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_))
    ) && let Some(index) = g.runner.deck.iter().position(|p| p.uid == uid)
    {
        row["deckPosition"] = (index + 1).into();
        row["pickVerbMessage"] = msg("To bottom").fields;
    }
    if matches!(
        g.prompt.as_ref().map(|p| p.effect),
        Some(Effect::Corp(
            CorpEffect::RevealNonAgenda
                | CorpEffect::ResolveDividend(Dividend::FindOperation | Dividend::FindCard)
        ))
    ) {
        row["pickByTitle"] = true.into();
        row["pickVerbMessage"] = msg("Reveal").fields;
    }
    row
}

impl Board<'_> {
    pub(super) fn decision(&self, v: &mut DecisionView) {
        let g = self.g;
        match g.phase {
            Phase::Start | Phase::End | Phase::Action if g.start_question().is_some() => {
                if let Some(q) = g.start_question()
                    && let Some(p) = g.piece(q.source)
                {
                    v.phase = "choice";
                    v.focus = self.face(p, Zone::Installed);
                    if v.early_choice.is_null() {
                        v.early_choice = json!({"state":"open","id":p.id.name()});
                    }
                    if let Some(pending) = q.runner_pending() {
                        self.runner_prompt(v, &pending);
                        return;
                    }
                    match q.instruction() {
                        Effect::Corp(effect) => corp::prompt(g, v, effect, Some(p)),
                        Effect::RunnerPile(rule) => pile::prompt(g, v, q.source, rule),
                        Effect::CompanionUpkeep => nested("Take a tag to keep {0}?", printed(p.id)),
                        _ => behavior::question(g, q.source, q.event, v),
                    }
                    .prompt(v);
                }
            }
            Phase::RaidPayout => msg("Choose the payout for the Audit agenda.").prompt(v),
            Phase::Mulligan if g.player(g.side).hand.len() != 5 => {
                let n = g.player(g.side).hand.len() - g.kept_opening(g.side);
                msg("Keep hand")
                    .join(" · ", number("Redraw {0}", n as i64))
                    .prompt(v);
            }
            Phase::Mulligan if g.kept_opening(g.side) > 0 => {
                msg("Keep all five or redraw three? The two marked cards stay.").prompt(v)
            }
            Phase::Mulligan => msg("Keep these five cards or redraw once?").prompt(v),
            Phase::Replace => {
                if let Some(replacing) = &g.replacement {
                    if let Some(p) = g.piece(replacing.uid) {
                        v.focus = self.face(p, Zone::Hand);
                    }
                    msg(if replacing.cost() > replacing.funds(g) {
                        "Trash ice to afford this install"
                    } else {
                        "Trash an existing card before installing?"
                    })
                    .prompt(v);
                }
            }
            Phase::Discard => {
                number("Discard down to {0} cards", limit(g, g.side) as i64).prompt(v)
            }
            Phase::Runner => {
                if let Some(p) = &g.runner_pending {
                    self.runner_prompt(v, p)
                }
            }
            Phase::Choice => {
                if let Some(prompt) = &g.prompt {
                    if matches!(prompt.effect, Effect::Order(_) | Effect::ChooseReplacement) {
                        msg("Resolve which ability first?").prompt(v);
                        return;
                    }
                    let source = match prompt.effect {
                        Effect::OfferBottomStack => g.runner.deck.first(),
                        Effect::InstallRevealedTop(top) | Effect::OfferTopToGrip(top) => {
                            g.runner.deck.first().filter(|p| p.uid == top)
                        }
                        Effect::Corp(CorpEffect::Orders(
                            trace7_cards::Orders::TrashTopToRecover,
                        )) => g.corp.deck.first(),
                        Effect::Trace(_) => g
                            .piece(prompt.source)
                            .filter(|p| p.id.card().kind == Kind::Ice),
                        Effect::ChooseTags(trace7_cards::selection::TagOffer::Amount(_)) => None,
                        Effect::Psi(_) => g
                            .piece(prompt.source)
                            .filter(|p| matches!(p.id.card().kind, Kind::Agenda | Kind::Ice)),
                        Effect::Corp(CorpEffect::SelectCards(
                            trace7_cards::Selection::PenaltyFor(uid, _),
                        )) => g.piece(uid),
                        Effect::Corp(CorpEffect::ToHq(
                            trace7_cards::orders::Search::RevealAgenda,
                        )) => None,
                        Effect::Corp(CorpEffect::Orders(
                            trace7_cards::Orders::ClearViruses
                            | trace7_cards::Orders::PlayNonterminal
                            | trace7_cards::Orders::PlayOrInstallAtThreat(_),
                        )) => None,
                        Effect::Corp(CorpEffect::ToHq(
                            trace7_cards::orders::Search::AgendaOrOperation(_),
                        )) => None,
                        Effect::Corp(CorpEffect::ChooseServer { focus: false }) => None,
                        Effect::Corp(CorpEffect::OptionalTrashTopRd) => g.corp.deck.first(),
                        Effect::Corp(
                            CorpEffect::ChooseHqAccess | CorpEffect::TrashForEncounter(_),
                        ) => None,
                        Effect::Corp(CorpEffect::OfferExposure { target, .. }) => g.piece(target),
                        Effect::Corp(CorpEffect::SwapIce(Some(first))) => g.piece(first),
                        Effect::Corp(CorpEffect::Batch(
                            trace7_cards::orders::Batch::DerezIceForCost(_)
                            | trace7_cards::orders::Batch::Advance { focus: false, .. },
                        )) => None,
                        Effect::Inspect(step) if !inspect::focus(step) => None,
                        Effect::OfferJackOut { named: true }
                            if g.piece(prompt.source).is_some_and(|p| {
                                definition(p.id).is_some_and(|d| d.prompt_alias.is_some())
                            }) =>
                        {
                            None
                        }
                        Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::PlaceOn {
                            target: trace7_cards::orders::Placement::InstalledThenScore,
                            ..
                        })) => None,
                        Effect::Corp(CorpEffect::SelectCards(
                            trace7_cards::Selection::TrashInstalledRunner,
                        )) => None,
                        Effect::Corp(CorpEffect::SelectCards(
                            trace7_cards::Selection::RezToFire,
                        ))
                        | Effect::SiftRd { .. } => None,
                        Effect::Aside(_)
                        | Effect::RunInstruction(
                            trace7_cards::selection::RunInstruction::MatchRigCosts(_)
                            | trace7_cards::selection::RunInstruction::DerezProtector,
                        ) => None,
                        Effect::RehostTrojan | Effect::ChooseHost(_) => None,
                        Effect::RunnerPile(rule) if !pile::focus(g, prompt.source, rule) => None,
                        Effect::ReplaceBreach(trace7_cards::selection::Instead::PlaceHq {
                            ..
                        }) => None,
                        Effect::Corp(CorpEffect::ToHq(trace7_cards::orders::Search::Recover)) => {
                            (prompt.source == g.corp.identity.uid).then_some(&g.corp.identity)
                        }
                        Effect::Corp(CorpEffect::SelectCards(
                            trace7_cards::Selection::TopOfDeck,
                        )) => None,
                        _ => g.piece(prompt.source),
                    };
                    if let Some(p) = source
                        && !matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Batch(batch))
                                if definition(p.id).is_some_and(|d| !d.batch_plan(batch).focus)
                        )
                        && !matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(
                                trace7_cards::Orders::KeepHidden
                                    | trace7_cards::Orders::ShuffleOneFromHq
                            ))
                        )
                        && !(matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(
                                trace7_cards::Orders::InstallFrom(_)
                                    | trace7_cards::Orders::InstallPair { .. }
                                    | trace7_cards::Orders::InstallSeveral { .. }
                            ))
                        ) && !crate::corp_extra::orders::install::terms(g, p.uid).focus)
                        && !(matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::SelectCards(
                                trace7_cards::Selection::Installed { .. }
                            ))
                        ) && definition(p.id)
                            .and_then(|d| d.target())
                            .is_some_and(|t| !t.focus))
                        && !(matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::AdvanceLocal))
                        ) && p.id.card().kind != Kind::Ice)
                        && !(matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::ChooseAmount))
                        ) && !matches!(p.id.card().kind, Kind::Ice | Kind::Agenda)
                            && definition(p.id)
                                .and_then(|d| d.amount)
                                .is_some_and(|a| a.play_cost || !a.purpose.is_empty()))
                        && !matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::Recover(_)))
                                | Effect::Corp(CorpEffect::SelectCards(
                                    trace7_cards::Selection::SwapApproached
                                        | trace7_cards::Selection::IncludeInBreach
                                        | trace7_cards::Selection::IncludeReplacement
                                ))
                        )
                    {
                        let accessed = g.run.as_ref().is_some_and(|r| r.access == Some(p.uid));
                        let installed = g.installed().any(|t| t.uid == p.uid);
                        let in_deck = g.corp.deck.iter().any(|t| t.uid == p.uid);
                        if !accessed || run::access_visible(g, self.seat) {
                            v.focus = self.face(
                                p,
                                if p.uid == g.player(prompt.owner).identity.uid {
                                    Zone::Identity
                                } else if accessed {
                                    Zone::Revealed
                                } else if installed {
                                    Zone::Installed
                                } else {
                                    Zone::Hand
                                },
                            );
                            // A trigger's focus omits score-area badges but still
                            // carries the active agenda's usage indicators.
                            if g.serial > 0
                                && g.corp.scored.iter().any(|q| q.uid == p.uid)
                                && let Some(limits) = super::cards::turn_limits(g, p, Side::Corp)
                            {
                                v.focus["turnLimits"] = limits;
                            }
                            if accessed && installed && !p.rezzed && !p.faceup {
                                v.focus["facedown"] = true.into();
                            }
                            if accessed && in_deck && self.seat == Side::Corp {
                                v.focus["uid"] = "access".into();
                            }
                            let owner = g.player(p.id.card().side);
                            if owner.resolving.iter().any(|q| q.uid == p.uid) {
                                v.focus["otherZone"] = if g.is_set_aside(p.uid) {
                                    "aside"
                                } else {
                                    "resolving"
                                }
                                .into();
                            } else if owner.removed.iter().any(|q| q.uid == p.uid) {
                                v.focus["otherZone"] = "removed".into();
                            }
                        }
                    }
                    let question = match prompt.effect {
                        Effect::EncounterOffer => {
                            let Some(p) = g.piece(prompt.source) else {
                                return;
                            };
                            printed(p.id)
                        }
                        Effect::DiscardExcessGrip => {
                            pick_group(g, v, "Discard");
                            let Some(p) = g.piece(prompt.source) else {
                                return;
                            };
                            printed(p.id)
                        }
                        Effect::StackFromGrip(_) => {
                            pick_group(g, v, "Apply order");
                            msg("Return a card to the top of your stack")
                        }
                        Effect::RezPayment(_) => match g.rez_cost(prompt.source) {
                            Some(trace7_cards::rez::Cost::ForfeitOrTrashHq(_)) => {
                                msg("How will you pay the extra rez cost?")
                            }
                            Some(trace7_cards::rez::Cost::Forfeit {
                                discount: None,
                                prompt,
                                ..
                            }) => {
                                let question = msg(prompt);
                                if let Some(replacement) = g.forfeit_substitutes().next() {
                                    question
                                        .join(" / ", nested("Trash {0}", printed(replacement.id)))
                                } else {
                                    question
                                }
                            }
                            Some(
                                trace7_cards::rez::Cost::Forfeit { prompt, .. }
                                | trace7_cards::rez::Cost::DerezIce { prompt, .. },
                            ) => msg(prompt),
                            _ => source.map_or_else(|| msg("Rez"), |p| printed(p.id)),
                        },
                        Effect::Psi(_) => {
                            let Some(p) = g.piece(prompt.source) else {
                                return;
                            };
                            let Some(rule) = definition(p.id).and_then(|d| d.psi) else {
                                return;
                            };
                            let same = Message::from_text(rule.same, Some(p.id));
                            let other = Message::from_text(rule.different, Some(p.id));
                            Message {
                                fields: json!({"key":"Psi game · Matching bids · {0} · Different bids · {1}",
                                    "args":{"0":same.fields,"1":other.fields}}),
                            }
                        }
                        Effect::OfferResourceSearch(None) => msg(
                            "Choose a subtype. You can fetch one resource, then reveal cards for 1₡ each.",
                        ),
                        Effect::OfferResourceSearch(Some(kind)) => nested(
                            "Search your stack for a {0} resource before revealing from your grip?",
                            msg(kind.name()),
                        ),
                        Effect::Wager(_) => g
                            .piece(prompt.source)
                            .map_or_else(|| msg("Secret bid"), |p| printed(p.id)),
                        Effect::Trace(bid) => {
                            let strength =
                                i32::from(bid.base) + i32::from(bid.corp.unwrap_or_default());
                            let link = crate::trace::link(g, bid);
                            let ice = source.is_some_and(|p| p.id.card().kind == Kind::Ice);
                            let label = if g.side == Side::Corp {
                                number("Trace {0}", strength)
                            } else if ice {
                                Message {
                                    fields: json!({"key":"Trace {n} vs link {n2}","args":{"n":strength,"n2":link}}),
                                }
                            } else {
                                number("Trace {0}", strength).join(" ", number("vs {0} link", link))
                            };
                            label.join(
                                " · ",
                                msg(if ice {
                                    "spend credits"
                                } else {
                                    "spend how many credits?"
                                }),
                            )
                        }
                        Effect::FollowUpRun
                            if g.run.as_ref().is_some_and(|run| run.retries_with_bypass()) =>
                        {
                            let Some(run) = &g.run else { return };
                            let question = nested("Run {0} again for free?", server(&run.server));
                            if let Some(ice) = run
                                .last_encountered
                                .and_then(|uid| g.piece(uid))
                                .filter(|p| p.rezzed)
                            {
                                question.join(
                                    " ",
                                    nested(
                                        "Bypass {0} if you encounter it again.",
                                        printed(ice.id),
                                    ),
                                )
                            } else {
                                question
                            }
                        }
                        Effect::FollowUpRun
                            if g.follow_up_target() == Some(trace7_cards::Target::Rd) =>
                        {
                            msg("Run R&D again?")
                        }
                        Effect::FollowUpRun => {
                            let Some(p) = source else {
                                return;
                            };
                            let key = "Run a remote server? {0} has {1}₡ left.";
                            let label = printed(p.id);
                            let question = Message {
                                fields: json!({"key":key,"args":{"0":label.fields,"1":p.credits}}),
                            };
                            if g.locked_pool_event().is_some() {
                                question.join(" ", msg("Your credit pool stays locked."))
                            } else {
                                question
                            }
                        }
                        Effect::OfferAgendaHost { target } => {
                            let Some(card) = g.piece(target) else { return };
                            nested("Host {0}?", printed(card.id))
                        }
                        Effect::OfferArchiveRemoval { target, .. } => {
                            let title = g
                                .piece(target)
                                .filter(|p| p.faceup)
                                .map_or_else(|| msg("a facedown card"), |p| printed(p.id));
                            nested("Remove {0} from the game?", title)
                        }
                        Effect::OfferArchiveHost { target } => {
                            let title = g
                                .piece(target)
                                .filter(|p| p.faceup)
                                .map_or_else(|| msg("a facedown card"), |p| printed(p.id));
                            nested("Host {0} instead of accessing it?", title)
                        }
                        Effect::OfferBottomStack => msg("Bottom of stack"),
                        Effect::RevealAndOfferBottom => {
                            msg("Move one to the bottom of your stack?")
                        }
                        Effect::InstallRevealedTop(_) => {
                            let Some(p) = source else { return };
                            nested("Install {0}?", printed(p.id))
                        }
                        Effect::OfferTopToGrip(_) => {
                            let Some(p) = source else { return };
                            nested("Reveal {0} and add it to your grip?", printed(p.id))
                        }
                        Effect::PreventEncounter(_) => {
                            let Some(ice) = g
                                .run
                                .as_ref()
                                .and_then(|r| r.ice)
                                .and_then(|uid| g.piece(uid))
                            else {
                                return;
                            };
                            let key = "Prevent the encounter ability on {0}? {1}";
                            let name = printed(ice.id);
                            let note = msg("This does not break subroutines.");
                            Message {
                                fields: json!({"key":key, "args":{"0":name.fields, "1":note.fields}}),
                            }
                        }
                        Effect::ClickToBypass => {
                            let Some((_, key)) =
                                g.run_bypass().and_then(|limit| limit.click_prompt)
                            else {
                                return;
                            };
                            let Some(ice) = g
                                .run
                                .as_ref()
                                .and_then(|r| r.ice)
                                .and_then(|uid| g.piece(uid))
                            else {
                                return;
                            };
                            nested(key, printed(ice.id))
                        }
                        Effect::RehostTrojan => {
                            let Some(run) = g.run.as_ref() else {
                                return;
                            };
                            let hint = msg("Then choose its host. The trojan keeps its counters.");
                            v.selection.hint = Some(hint);
                            nested("Move a trojan to ice on {0}", server(&run.server))
                        }
                        Effect::ChooseHost(uid) => {
                            let Some(p) = g.piece(uid) else {
                                return;
                            };
                            nested("Host {0} on which ice?", printed(p.id))
                        }
                        Effect::Inspect(step) => inspect::prompt(g, v, prompt.source, step),
                        Effect::ChooseFiringOrder => msg("Choose a subroutine"),
                        Effect::PredictExposure(_) => msg("Choose a card type"),
                        Effect::OptionalRandomHqAccess => msg("Access a card from HQ at random?"),
                        Effect::RequireRez(_) => msg("Pay the additional rez cost?"),
                        Effect::OfferDerezLock(uid) => {
                            g.piece(uid).map_or_else(|| msg("Derez"), |p| printed(p.id))
                        }
                        Effect::OfferOrderRd(_) => msg("Apply order"),
                        Effect::Predict(trace7_cards::selection::Prediction::Number(_)) => {
                            msg("Choose a number")
                        }
                        Effect::Predict(trace7_cards::selection::Prediction::Expose(_)) => {
                            msg("Expose")
                        }
                        Effect::Predict(_) => {
                            source.map_or_else(|| msg("Choose"), |p| printed(p.id))
                        }
                        Effect::OfferBothDraw(_) => number("Draw {0} card?", 1),
                        Effect::KeepRemotes(1) => msg("Keep one remote server"),
                        Effect::KeepRemotes(_) => {
                            number("Keep remote {0} of 2", g.selected.len() as i64 + 1)
                        }
                        Effect::AdvanceForCredits { .. } => msg("Advancement counters"),
                        Effect::RezOrTrash(_) => {
                            source.map_or_else(|| msg("Rez"), |p| printed(p.id))
                        }
                        Effect::OnPass { ice, offer } => {
                            use trace7_cards::selection::Passing::*;
                            match offer {
                                TrashForCopy | TrashToForceRez => msg("Trash this card"),
                                TrashToReapproach => {
                                    msg("Trash this card").join(" · ", msg("Choose ice"))
                                }
                                Reapproach => unreachable!(),
                                FollowCopy => msg("Choose another piece of ice"),
                                SwapOnce => msg("Swap"),
                                MillForFired => {
                                    let n = g
                                        .run
                                        .as_ref()
                                        .map_or(0, |r| r.subs.iter().filter(|s| s.fired).count());
                                    msg("Trash")
                                        .join(" · ", msg("Stack"))
                                        .join(" · ", number("{0} cards", 1))
                                        .join(" · ", msg("R&D"))
                                        .join(" · ", number("{0} cards", n as i64))
                                }
                                TrashRd(_) => msg("Trash"),
                                RezOrReturn => {
                                    g.piece(ice).map_or_else(|| msg("Rez"), |p| printed(p.id))
                                }
                            }
                        }
                        Effect::OfferReplacement(rule) => {
                            use trace7_cards::AlternativeBreach::*;
                            match rule {
                                Install(_) => source.map_or_else(
                                    || msg("Choose"),
                                    |p| nested("Install {0} for free?", printed(p.id)),
                                ),
                                OrderTop { power, count } => {
                                    breach::order_offer(source, power, count)
                                }
                                ReturnArchive => msg("Put on top of R&D"),
                                _ => source.map_or_else(|| msg("Choose"), |p| printed(p.id)),
                            }
                        }
                        Effect::Interrupt(rule) => interrupt::prompt(g, prompt.source, rule),
                        Effect::RunInstruction(rule) => breach::instruction(g, v, rule),
                        Effect::ReplaceBreach(rule) => breach::question(g, v, prompt.source, rule),
                        Effect::OrderRd { side, count } => breach::order(g, v, side, count),
                        Effect::SiftRd { count, step } => breach::sift(g, v, count, step),
                        Effect::TrashThenOrderStack(_) => msg("Trash"),
                        Effect::OrderStack(_) if prompt.owner == Side::Runner => {
                            msg("Top of stack")
                        }
                        Effect::OrderStack(count) => {
                            let ordered: Vec<_> = g
                                .runner
                                .deck
                                .iter()
                                .take(g.selected.len())
                                .map(|p| p.id)
                                .collect();
                            v.selection.ordered(Vec::new(), count.into(), ordered);
                            number(
                                "Which card goes in position {0}?",
                                g.selected.len() as i64 + 1,
                            )
                        }
                        Effect::Aside(step) => self.aside_prompt(v, step),
                        Effect::TrashProtectingIce(_) => msg("Choose ice"),
                        Effect::RunnerPile(rule) => pile::prompt(g, v, prompt.source, rule),
                        Effect::ChooseTags(trace7_cards::selection::TagOffer::Amount(_)) => {
                            msg("How many tags will you remove?")
                        }
                        Effect::ToGrip(rule) => {
                            use trace7_cards::selection::ToGrip::*;
                            if let Some((_, verb)) = rule.group() {
                                pick_group(g, v, verb);
                            }
                            msg(match rule {
                                Heap { .. } | Installed { .. } => "Return a card to the grip",
                                Breaker => "Reveal an icebreaker from your stack",
                                Top { .. } => "Choose a card for the Runner to take",
                            })
                        }
                        Effect::ExtraAccessForHost { .. } => nested(
                            "Pay 1 and trash {0} to access 2 more cards?",
                            source.map_or_else(|| msg("this card"), |p| printed(p.id)),
                        ),
                        Effect::CompanionUpkeep => nested(
                            "Take a tag to keep {0}?",
                            source.map_or_else(|| msg("this card"), |p| printed(p.id)),
                        ),
                        Effect::BottomBeforeDraw(n) | Effect::BottomBeforeSharedDraw(n) => {
                            let hint = if g.runner.deck.len() <= usize::from(n) {
                                msg("You will still draw the whole stack, including this card.")
                            } else if n == 1 {
                                msg("Draw the other card.")
                            } else {
                                number("Draw the other {0} cards.", n)
                            };
                            v.selection.hint = Some(hint);
                            msg("Put one card on the bottom of the stack")
                        }
                        Effect::ClaimAndTrash => msg("Trash this card"),
                        Effect::OptionalPurgeCredits => {
                            number("Gain {0} credits", g.runner_state.purged_counters)
                                .join(" · ", msg("Trash this card"))
                        }
                        Effect::OptionalPower(n) => {
                            nested("+{0}", encounter::counter_cost(n.max(0) as usize, "power"))
                        }
                        Effect::OptionalVirus(n) => {
                            nested("+{0}", encounter::counter_cost(n.into(), "virus"))
                        }
                        Effect::Deposit(_) if prompt.owner == Side::Runner => {
                            source.map_or_else(|| msg("Credit pool"), |p| printed(p.id))
                        }
                        Effect::Deposit(_) => msg("spend how many credits?"),
                        Effect::OptionalDraw(1) => number("Draw {0} card?", 1),
                        Effect::OptionalDraw(n) => number("Draw {0} cards?", n),
                        Effect::OptionalRezIce => msg("Rez a piece of ice for free?"),
                        Effect::RezFree => msg("Rez for free"),
                        Effect::SelectRezIce(_) | Effect::RequireRezIce(_) => {
                            pick_group(g, v, "Rez");
                            msg("Rez a piece of ice for free")
                        }
                        Effect::Corp(effect) => corp::prompt(g, v, effect, source),
                        Effect::Resolve(event) => {
                            break_question(g, behavior::question(g, prompt.source, event, v))
                        }
                        Effect::OfferJackOut { named: true } => {
                            let Some(p) = g.piece(prompt.source) else {
                                return;
                            };
                            nested(
                                "{0} sent you back outside the server. Jack out?",
                                message::alias(p.id),
                            )
                        }
                        Effect::TrashForRun { .. } => msg("Trash"),
                        Effect::OfferExtraBreak(price) => {
                            let question = if price == 1 {
                                msg("Break 1 · 1₡")
                            } else {
                                number("Break 1 · {0}₡", price)
                            };
                            break_question(g, question)
                        }
                        Effect::OfferJackOut { named: false } => msg("Jack out"),
                        Effect::MoveAndTrashIce | Effect::MoveIceOutermost => {
                            msg("Choose a server")
                        }
                        Effect::AdvancePrevious(_) => msg("Place 2 advancement counters"),
                        Effect::TrashAsCost(kind) => {
                            nested("Trash an installed {0}", msg(kind.name()))
                        }
                        Effect::TrashProgramOrHardware => {
                            msg(trace7_cards::ice::Trash::INSTALLED.prompt())
                        }
                        Effect::GainOrDraw {
                            both_if_tagged: true,
                            ..
                        } if g.is_tagged() => msg("Runner tagged. Choose one effect or both."),
                        Effect::GainOrDraw {
                            both_if_tagged: true,
                            ..
                        } => msg("Choose one effect"),
                        Effect::GainOrDraw { chooser, .. } if chooser == prompt.owner => source
                            .map_or_else(|| msg("Choose one effect"), |p| message::alias(p.id)),
                        Effect::GainOrDraw { .. } => msg("Choose what the Runner receives"),
                        _ => source.map_or_else(|| msg("Choose one effect"), |p| printed(p.id)),
                    };
                    question.prompt(v);
                }
            }
            _ => (),
        }
    }
}

pub(super) fn approach_intent(g: &Game, seat: Side, v: &mut DecisionView) {
    let Some(answer) = g.approach_answer(seat) else {
        return;
    };
    let label = match answer.action() {
        Action::Encounter(crate::run::Choice::Pay(n))
            if definition(answer.source.print)
                .and_then(|d| d.approach_offer())
                .is_some_and(|offer| {
                    matches!(offer, trace7_cards::ApproachOffer::AdvancedIce(_))
                }) =>
        {
            encounter::advanced_toll_label(n).fields
        }
        Action::Encounter(choice) => encounter::choice(g, choice)["labelMessage"].take(),
        Action::Answer(yes) => actions::answer(yes)["labelMessage"].take(),
        _ => return,
    };
    v.early_choice = json!({
        "state": if answer.interrupted { "interrupted" } else { "queued" },
        "id": answer.source.print, "answer": label
    });
    if let Some(q) = answer.intervened
        && g.public_piece(q.uid).is_some_and(|p| p.handle == q.handle)
    {
        v.early_choice["interruptedBy"] = q.print.name().into();
    }
}

fn turn_result(g: &Game, q: crate::StartQuestion, yes: bool) -> Value {
    match q.instruction() {
        Effect::Corp(
            CorpEffect::SpendDividend(_) | CorpEffect::Orders(trace7_cards::Orders::Look(_)),
        ) => actions::answer(yes),
        Effect::Corp(effect) => decline(g, effect),
        _ => turn_answer(g, q.source, q.event, yes),
    }
}

fn turn_answer(g: &Game, source: Uid, event: crate::Event, yes: bool) -> Value {
    let a = behavior::answer(g, source, event, yes);
    if a.is_null() { actions::answer(yes) } else { a }
}

pub(super) fn start_intent(g: &Game, seat: Side, v: &mut DecisionView) {
    if seat != g.active {
        return;
    }
    let Some(answer) = g.start_answer() else {
        return;
    };
    let Some(p) = g.piece(answer.question.source) else {
        return;
    };
    let row = match &answer.selection {
        Action::Select(uid) => {
            let mut row = select(g, *uid);
            // The same print may occupy several installed slots. Reuse the
            // localized board address to identify this exact queued copy.
            if let Some(address) = location(g, *uid) {
                row["labelMessage"] = address.fields;
            }
            row
        }
        Action::Runner(choice) => runner_choice(g, choice),
        Action::CorpChoice(choice) => corp::choice(g, choice),
        Action::Answer(yes) => turn_result(g, answer.question, *yes),
        _ => return,
    };
    v.early_choice = json!({
        "state": if answer.interrupted { "interrupted" } else { "queued" },
        "id":p.id.name(), "answer": row["labelMessage"]
    });
    if answer.changed {
        v.early_choice["changed"] = true.into();
    }
    if let Some(q) = answer
        .intervened
        .and_then(|uid| g.piece(uid))
        .filter(|p| p.faceup)
    {
        v.early_choice["interruptedBy"] = q.id.name().into();
    }
}

pub(super) fn pick_group<'a>(
    g: &Game,
    v: &'a mut DecisionView,
    verb: &str,
) -> &'a mut selection::PickGroup {
    let limit = g.selected.len() + g.picks_remaining().unwrap_or_default();
    v.selection.picked(g, &g.selected, limit);
    v.selection.group(verb)
}

fn decline(g: &Game, effect: CorpEffect) -> Value {
    use CorpEffect::*;
    use trace7_cards::Orders::Move;
    let mut row = msg("Decline").action("choice");
    row["mode"] = "decline".into();
    if matches!(effect, Orders(Move { optional: true })) {
        row["pickPurpose"] = "moveUpgrade".into();
    } else {
        row["defaultDecline"] = true.into();
    }
    match effect {
        SelectCards(trace7_cards::Selection::InstallInOtherRemote(_)) => {
            row["pickPurpose"] = "install".into()
        }
        Orders(trace7_cards::Orders::PlayNonterminal) => {
            row["pickPurpose"] = "playOperation".into()
        }
        SelectCards(
            trace7_cards::Selection::BottomAgenda { archives: false }
            | trace7_cards::Selection::SearchToTop
            | trace7_cards::Selection::SearchToHq
            | trace7_cards::Selection::SearchMatching,
        ) if !matches!(effect, SelectCards(trace7_cards::Selection::SearchMatching))
            || matches!(
                g.prompt
                    .and_then(|q| g.piece(q.source))
                    .and_then(|p| definition(p.id)?.order_rule),
                Some(trace7_cards::orders::Rule::FindAndReveal {
                    shuffle_only: true,
                    ..
                })
            ) =>
        {
            row["defaultDecline"] = false.into();
            row["labelMessage"] = msg("Shuffle only").fields;
        }
        SelectCards(trace7_cards::Selection::Transfer { .. }) => {
            if matches!(
                g.prompt
                    .and_then(|q| g.piece(q.source))
                    .and_then(|p| definition(p.id)?.order_rule),
                Some(trace7_cards::orders::Rule::Transfer { purposes: true, .. })
            ) {
                row["pickPurpose"] = "removeAdvancement".into();
            }
        }
        SelectCards(
            trace7_cards::Selection::OfferFirstAdvancement
            | trace7_cards::Selection::OfferAdvancement,
        ) => {
            row["pickPurpose"] = "advance".into();
        }
        SelectCards(trace7_cards::Selection::DerezToBoost { .. }) => {
            row = msg("Skip boost").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
        }
        SelectCards(trace7_cards::Selection::TrashOrReveal) => {
            row = msg("Skip").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "trash".into();
        }
        SelectCards(trace7_cards::Selection::RecycleAgendas { .. }) => {
            row["pickPurpose"] = "recycle".into();
        }
        SelectCards(trace7_cards::Selection::SearchSubtype(index)) => {
            let subtype = g
                .prompt
                .and_then(|d| crate::corp_extra::selection::search_subtype(g, d.source, index))
                .unwrap_or_default();
            row = nested("Skip {0}", msg(subtype)).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
        }
        SelectCards(trace7_cards::Selection::Installed { .. }) => {
            if let Some(rule) = g
                .prompt
                .map(|q| q.source)
                .or_else(|| g.start_question().map(|q| q.source))
                .and_then(|uid| crate::corp_extra::selection::target(g, uid))
                && !rule.purpose.is_empty()
            {
                if matches!(
                    rule.destination,
                    trace7_cards::selection::Destination::MatchTrashCost
                ) {
                    row = msg("Trash nothing").action("choice");
                    row["mode"] = "decline".into();
                    row["defaultDecline"] = false.into();
                }
                row["pickPurpose"] = rule.purpose.into();
            }
        }
        Orders(trace7_cards::Orders::BuyAdvancement(_)) => row["pickPurpose"] = "advance".into(),
        Orders(trace7_cards::Orders::ProtectPrinted)
        | SelectCards(trace7_cards::Selection::TrashFromHq) => row["pickPurpose"] = "trash".into(),
        Orders(trace7_cards::Orders::PlayOperations {
            origin: trace7_cards::Origin::Deck,
            ..
        })
        | ToHq(
            trace7_cards::orders::Search::Product
            | trace7_cards::orders::Search::Copies { first: Some(_), .. }
            | trace7_cards::orders::Search::RevealAgenda
            | trace7_cards::orders::Search::AgendaOrOperation(_)
            | trace7_cards::orders::Search::IceUnder {
                archives: false, ..
            }
            | trace7_cards::orders::Search::Any
            | trace7_cards::orders::Search::Agenda
            | trace7_cards::orders::Search::UpTo(_)
            | trace7_cards::orders::Search::Sysops(_)
            | trace7_cards::orders::Search::Many { .. },
        ) => {
            if matches!(
                effect,
                ToHq(
                    trace7_cards::orders::Search::RevealAgenda
                        | trace7_cards::orders::Search::AgendaOrOperation(_)
                )
            ) {
                row["pickPurpose"] = "recover".into();
            }
            row["defaultDecline"] = false.into();
            row["labelMessage"] = msg("Shuffle only").fields;
        }
        Orders(trace7_cards::Orders::PlayOrInstallAtThreat(_)) => {
            if let Some(p) = g.prompt.and_then(|q| g.piece(q.source)) {
                let end = nested("Finish {0}", message::alias(p.id));
                row["defaultDecline"] = false.into();
                row["labelMessage"] = end.fields;
            }
        }
        SwapIce(None) | KeepFromRd(_) | TrashFromRd(_) => {
            row["labelMessage"] = msg("Done").fields;
        }
        InstallAtSubject(_) => row["pickPurpose"] = "install".into(),
        AlternateTrash { .. } => row["pickPurpose"] = "trash".into(),
        OptionalRecover | ToHq(trace7_cards::orders::Search::OptionalArchives) => {
            row["pickPurpose"] = "recover".into()
        }
        Batch(batch) if !batch.purpose().is_empty() => row["pickPurpose"] = batch.purpose().into(),
        OptionalAdvance { .. } | OptionalPaidAdvance(_) | MatchAdvancementOnOtherIce => {
            row["pickPurpose"] = "advance".into()
        }
        ShuffleUpToFromHand(_) | Recycle(_) | RecycleIfChosen(_) => {
            row["pickPurpose"] = "recycle".into()
        }
        TrashResourceOrLose(rate) => {
            let count = g
                .rig
                .iter()
                .filter(|p| p.faceup && p.id.card().kind == Kind::Resource)
                .count();
            let label = number("Lose {0}₡", i64::from(rate) * count as i64);
            row["pickPurpose"] = "trash".into();
            row["defaultDecline"] = false.into();
            row["labelMessage"] = label.fields;
        }
        OptionalTrashResource | OptionalTrashTrojan | DiscardAny | TrashResources { .. } => {
            row["pickPurpose"] = "trash".into()
        }
        _ => (),
    }
    row
}

pub(super) enum DeclineScope {
    Trashes,
    Card,
    Encounter,
    Window,
}

pub(super) fn skip_copies(p: &Piece, scope: DeclineScope) -> Value {
    let (label, mode) = match scope {
        DeclineScope::Trashes => ("Skip {0} for these trashes", "skip-trashes"),
        DeclineScope::Card => ("Skip {0} for this card", "skip-card"),
        DeclineScope::Encounter => ("Skip {0} this encounter", "skip-encounter"),
        DeclineScope::Window => ("Skip {0} this time", "skip-window"),
    };
    let mut row = nested(label, printed(p.id)).action("choice");
    row["id"] = p.id.name().into();
    row["mode"] = mode.into();
    row
}

pub(super) fn response(g: &Game, yes: bool) -> Value {
    use CorpEffect::*;
    if g.phase == Phase::Replace {
        let mut row = msg("Decline").action("choice");
        row["mode"] = "decline".into();
        row["defaultDecline"] = true.into();
        row["pickPurpose"] = "replace".into();
        return row;
    }
    let Some(prompt) = g.prompt else {
        if let Some(q) = g.start_question() {
            return turn_result(g, q, yes);
        }
        if let Some(uid) = run::ice_preview(g) {
            return behavior::answer(g, uid, crate::Event::ApproachIce, yes);
        }
        let mut row = actions::answer(yes);
        match g.run.as_ref().map(|r| r.phase) {
            Some(run::Window::Bypass) => row["pickPurpose"] = "optional".into(),
            Some(run::Window::LeaveIce | run::Window::JackOutOrDamage(_)) => {
                row["pickPurpose"] = "jackOut".into()
            }
            Some(run::Window::CorpToll | run::Window::ApproachServer) => {
                row = msg(if yes {
                    "Pay 2₡ and choose cards"
                } else {
                    "Decline"
                })
                .action("choice");
                row["answer"] = yes.into();
            }
            _ => (),
        }
        return row;
    };
    use trace7_cards::{Orders::*, Selection::*};
    match prompt.effect {
        Effect::RezPayment(_) => {
            if matches!(
                g.rez_cost(prompt.source),
                Some(trace7_cards::rez::Cost::ForfeitOrTrashHq(_))
            ) {
                let mut row = msg(if yes {
                    "Forfeit an agenda"
                } else {
                    "Reveal and trash 3 from HQ"
                })
                .action("choice");
                row["answer"] = yes.into();
                row["pickPurpose"] = "forfeit".into();
                return row;
            }
            if let Some((mode, label)) = g.printed_choice(&Action::Answer(yes)) {
                let mut row = msg(label).action("choice");
                row["mode"] = mode.into();
                return row;
            }
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row["pickPurpose"] = "forfeit".into();
            row
        }
        Effect::Corp(Build(step)) => {
            use trace7_cards::orders::Build::*;
            match step {
                OfferSearch(_) => actions::answer(yes),
                OfferTop(_) => {
                    let mut row = actions::answer(yes);
                    row["pickPurpose"] = "optional".into();
                    row
                }
                _ => {
                    let mut row = decline(g, Build(step));
                    if matches!(step, Search(_)) {
                        row = msg("Shuffle only").action("choice");
                        row["defaultDecline"] = false.into();
                        row["mode"] = "decline".into();
                    }
                    row["pickPurpose"] = "install".into();
                    row
                }
            }
        }
        Effect::Corp(CounterOnScored(_) | SearchRezzed(_)) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Corp(SelectCards(trace7_cards::Selection::Alliance))
        | Effect::Corp(Orders(PlayOperations {
            origin: trace7_cards::Origin::Deck,
            ..
        })) => {
            let mut row = msg("Shuffle only").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::Corp(Orders(OrderOrShuffle(_))) => {
            let mut row = msg(if yes { "Apply order" } else { "Shuffle" }).action("choice");
            row["mode"] = (if yes { "order" } else { "shuffle" }).into();
            row["pickPurpose"] = "mode".into();
            row
        }
        Effect::Corp(Orders(OfferHqForResource)) => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row["pickPurpose"] = "trash".into();
            row
        }
        Effect::Corp(Orders(AdvanceThenAccess { .. })) => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row["pickPurpose"] = "advance".into();
            row
        }
        Effect::Corp(Orders(PayOrAccess { fee, .. })) => {
            let mut row = if yes {
                number("Pay {0}₡", fee)
            } else {
                msg("Access")
            }
            .action("choice");
            row["mode"] = if yes { "pay" } else { "access" }.into();
            if yes {
                row["creditCost"] = fee.into();
            }
            row["pickPurpose"] = "mode".into();
            row
        }
        Effect::Corp(Orders(ExchangeSelfIce(_))) => {
            let mut row = g
                .piece(prompt.source)
                .map_or_else(|| msg("Decline"), |p| nested("Keep {0}", printed(p.id)))
                .action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::Corp(Orders(OfferOutermost)) => {
            let mut row = if !yes {
                msg("Leave in place")
            } else if let Some(r) = g.run.as_ref()
                && !g
                    .server(&r.server)
                    .is_some_and(|s| s.ice.iter().any(|p| p.uid == prompt.source))
            {
                nested("Move to {0}", super::server(&r.server))
            } else {
                msg("Move outermost")
            }
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::Corp(Orders(OfferBottom { inspect: false })) => {
            let mut row = msg(if yes { "Move to bottom" } else { "Keep on top" }).action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::Corp(Orders(trace7_cards::Orders::TrashRevealedType)) => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row
        }
        Effect::Corp(SelectCards(PenaltyFor(uid, penalty))) => {
            use trace7_cards::selection::Penalty::*;
            let Some(t) = g.piece(uid) else {
                return Value::Null;
            };
            let card = if t.faceup {
                printed(t.id)
            } else {
                msg("Facedown card")
            };
            match (penalty, yes) {
                (AccessOrLosePoint, true) => msg("Access"),
                (AccessOrLosePoint, false) => msg("−1 agenda point"),
                (TrashOrMeat(_), true) => nested("Trash {0}", card),
                (TrashOrMeat(n), false) => number("{0} meat damage", n),
                (TagsOrStack(2), true) => msg("Take 2 tags"),
                (TagsOrStack(n), true) => number("Take {0} tags", n),
                (TagsOrStack(_), false) => card.join(" · ", msg("Top of stack")),
            }
            .action("choice")
        }
        Effect::Corp(SelectCards(TagToPreventTrash)) => actions::answer(yes),
        Effect::Corp(Orders(DrawIfBare(_))) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "draw".into();
            row
        }
        Effect::Corp(SelectCards(JackOutOrCore(n))) => if yes {
            number("{0} core damage", n)
        } else {
            msg("Jack out")
        }
        .action("choice"),
        Effect::Corp(SelectCards(DamageOrPoints { damage, .. })) => {
            if yes {
                let mut row = number("{0} net damage", damage).action("choice");
                row["subEffect"] = json!({"damage":damage});
                row
            } else {
                msg("Add to your score area for −1 agenda point").action("choice")
            }
        }
        Effect::Corp(SelectCards(TrashToRepeat(ice))) => {
            let mut row = actions::answer(yes);
            if yes && let Some(p) = g.piece(ice) {
                row["terms"] = json!({"cost":msg("Trash this card").fields,
                    "effect":nested("Approach {0}", printed(p.id)).fields});
            }
            row
        }
        Effect::OfferExtraBreak(_) => {
            let mut row = actions::answer(yes);
            if yes
                && let Some(quote) = g.offered_break()
                && let Some(ice) = quote.ice
            {
                row["paidSub"] = json!({
                    "ice":g.uid(ice), "price":quote.rate.credits,
                    "eligible":quote.eligible, "skipRepeats":g.group_break_declines(),
                });
            }
            row
        }
        Effect::OfferJackOut { .. } | Effect::Corp(SelectCards(JackOut { .. })) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "jackOut".into();
            row
        }
        Effect::OfferResourceSearch(None) => {
            msg(if yes { "Virtual" } else { "Connection" }).action("choice")
        }
        Effect::Wager(Some(_)) => msg(if yes { "Odd" } else { "Even" }).action("choice"),
        Effect::FollowUpRun if g.follow_up_target() == Some(trace7_cards::Target::Remote) => {
            let mut sites = runner::targets(g, trace7_cards::Target::Remote);
            let label = if !yes {
                msg("Skip second run")
            } else if let (Some(site), None) = (sites.next(), sites.next()) {
                nested("Run {0}", server(site))
            } else {
                msg("Choose remote")
            };
            let mut row = label.action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::Inspect(step) => inspect::decline(g, step),
        Effect::OfferArchiveRemoval { target, .. } | Effect::OfferArchiveHost { target } => {
            if !yes
                && g.archives_alternates(target).0
                && let Some(p) = g.piece(prompt.source)
            {
                return skip_copies(p, DeclineScope::Card);
            }
            let mut row = actions::answer(yes);
            if yes
                && matches!(prompt.effect, Effect::OfferArchiveRemoval { .. })
                && let Some(p) = g.piece(target).filter(|p| p.faceup)
            {
                row["knownTarget"] = p.id.name().into();
            }
            row
        }
        Effect::RezOrTrash(cost) => {
            let mut row = if yes {
                msg("Rez").join(" · ", number("{0}₡", cost))
            } else {
                msg("Trash this card")
            }
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::OfferRevealDraw { price, .. } => {
            let mut row = actions::answer(yes);
            if yes {
                row["terms"] =
                    json!({"effect": msg("Reveal").fields, "cost": number("{0}₡",price).fields});
            }
            row
        }
        Effect::OfferRunSubtype(_)
        | Effect::Predict(trace7_cards::selection::Prediction::Number(_)) => {
            msg("Decline").action("choice")
        }
        Effect::OnPass {
            offer:
                trace7_cards::selection::Passing::SwapOnce
                | trace7_cards::selection::Passing::TrashToReapproach,
            ..
        } => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row
        }
        Effect::OnPass {
            ice,
            offer: trace7_cards::selection::Passing::RezOrReturn,
        } => {
            let Some(p) = g.piece(ice) else {
                return Value::Null;
            };
            let mut row = if yes {
                msg("Rez")
            } else {
                nested("Return {0} to HQ", printed(p.id))
            }
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::OfferReplacement(rule) => {
            use trace7_cards::AlternativeBreach::*;
            match rule {
                Payout => {
                    let mut row = msg("Breach").action("choice");
                    row["mode"] = "breach".into();
                    row
                }
                OrderTop { .. } => {
                    let mut row =
                        msg(if yes { "Reorder R&D" } else { "Keep breach" }).action("choice");
                    row["answer"] = yes.into();
                    row
                }
                Position(_) => msg("Decline").action("choice"),
                ReturnArchive => {
                    let mut row = msg("Decline").action("choice");
                    row["mode"] = "decline".into();
                    row["defaultDecline"] = true.into();
                    row
                }
                _ => actions::answer(yes),
            }
        }
        Effect::OfferDerezLock(uid) if yes => {
            let n = g
                .piece(uid)
                .and_then(|p| g.root_rez_cost(p))
                .unwrap_or_default();
            let effect = msg("Derez");
            let cost = number("{0}₡", n);
            let detail = msg("Trash this card");
            let mut row = abilities::pair(
                "{cost} · {effect}",
                "cost",
                &cost,
                "effect",
                &abilities::pair("{effect} · {detail}", "effect", &effect, "detail", &detail),
            )
            .action("choice");
            row["answer"] = true.into();
            row["terms"] =
                json!({"effect":effect.fields,"cost":cost.fields,"detail":detail.fields});
            row
        }
        Effect::Interrupt(rule) => interrupt::answer(g, prompt.source, rule, yes),
        Effect::RunInstruction(rule) => breach::instruction_answer(g, rule, yes),
        Effect::ReplaceBreach(rule) => breach::answer(g, rule, yes),
        Effect::Aside(trace7_cards::selection::Aside::Pick) => {
            let mut row = msg("Keep click").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::ClaimAndTrash => msg("Decline").action("choice"),
        Effect::RunnerPile(rule) => pile::decline(g, rule),
        Effect::ToGrip(rule) => {
            let search = rule == trace7_cards::selection::ToGrip::Breaker;
            let mut row = msg(if search { "Shuffle only" } else { "Decline" }).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = (!search).into();
            row
        }
        Effect::Corp(SelectCards(InterruptRez)) => {
            let mut row = msg(if yes { "Yes" } else { "No" }).action("choice");
            row["answer"] = yes.into();
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Corp(SelectCards(ExposureCost(_))) => msg("No").action("choice"),
        Effect::Corp(SelectCards(ProtectBreak)) => msg("Decline").action("choice"),
        Effect::Corp(SelectCards(AwardAdvancement { .. })) => {
            let mut row = msg("Skip this counter").action("choice");
            row["mode"] = "decline".into();
            row
        }
        Effect::Corp(SelectCards(OfferExit { purpose })) => {
            let mut row = actions::answer(yes);
            if purpose {
                row["pickPurpose"] = "jackOut".into();
            }
            row
        }
        Effect::Corp(SelectCards(PreventNetForCredits(_) | ReplaceNetWithCore(_))) => {
            let (amount, detail) = match prompt.effect {
                Effect::Corp(SelectCards(PreventNetForCredits(n))) => {
                    let gain = number("Gain {0}₡", n).join(
                        " · ",
                        Message {
                            fields: json!({"key":"{0} power","args":{"0":"+1"}}),
                        },
                    );
                    (1, json!({"prevention":{"amount":1,"gain":gain.fields}}))
                }
                Effect::Corp(SelectCards(ReplaceNetWithCore(n))) => {
                    let hits = g.pending_net() as i64;
                    (
                        hits,
                        json!({"prevention":{"amount":hits},"cost":number("Pay {0}₡",n).fields,"detail":msg("Do 1 core damage").fields}),
                    )
                }
                _ => unreachable!(),
            };
            let mut row = if yes {
                number("Prevent {0}", amount).action("choice")
            } else {
                msg("Decline").action("choice")
            };
            row["answer"] = yes.into();
            if yes {
                row["terms"] = detail;
                row["terms"]["effect"] = row["labelMessage"].clone();
            }
            row
        }
        Effect::Corp(SelectCards(IncludeInBreach | IncludeReplacement)) => {
            let mut row = actions::answer(yes);
            if g.run.as_ref().is_some_and(|r| r.locked) {
                row["pickPurpose"] = "accessLimit".into();
            }
            row
        }
        Effect::Corp(SelectCards(OfferRootSwap)) => {
            let mut row = actions::answer(yes);
            if yes {
                row["terms"] =
                    json!({"effect":msg("Swap").fields,"cost":msg("Trash this card").fields});
            }
            row
        }
        Effect::Corp(SelectCards(SwapApproached)) => {
            let Some(trace7_cards::orders::Rule::ReplaceIce { decline, .. }) = g
                .piece(prompt.source)
                .and_then(|p| definition(p.id))
                .and_then(|d| d.order_rule)
            else {
                return actions::answer(false);
            };
            let mut row = msg(decline).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::InstallRevealedTop(uid) => {
            let mut row = if yes {
                let Some(p) = g.piece(uid) else {
                    return Value::Null;
                };
                number("Install · {0}₡", crate::runner::cost(g, p))
            } else {
                msg("Keep on top")
            }
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::PreventEncounter(n) => {
            let last = g
                .piece(prompt.source)
                .is_some_and(|p| p.power == i16::from(n));
            let mut row = msg(if !yes {
                "Let it resolve"
            } else if last {
                "Spend last power · trash"
            } else {
                "Spend 1 power"
            })
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::ClickToBypass
        | Effect::CompanionUpkeep
        | Effect::ExtraAccessForHost { .. }
        | Effect::Corp(OptionalTagForCredits { .. }) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Corp(SelectCards(InstallFromArchives | ReturnFromArchives | OfferRun(Some(_)))) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Resolve(event) => behavior::answer(g, prompt.source, event, yes),
        Effect::GainOrDraw {
            credits,
            cards,
            both_if_tagged,
            ..
        } => {
            let mut row = if yes {
                encounter::mode(number("Gain {0}₡", credits), "gain")
            } else {
                encounter::mode(number("Draw {0} cards", cards), "draw")
            };
            if !both_if_tagged {
                row["terms"]["effect"] = row["labelMessage"].clone();
                if yes {
                    row["terms"]["creditGain"] = true.into();
                } else {
                    row["terms"]["cue"] = "draw".into();
                }
            }
            row
        }
        Effect::OptionalDraw(_) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "draw".into();
            row
        }
        Effect::Corp(ResolveDividend(Dividend::FindOperation | Dividend::FindCard)) if !yes => {
            let mut row = msg("Shuffle only").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::Corp(Orders(RevealAgenda(trace7_cards::Origin::Deck))) if !yes => {
            let mut row = msg("Shuffle only").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::Corp(Orders(InstallPair { first, .. })) if !yes => {
            let mut row = msg(if first.is_some() {
                "Finish with 1"
            } else {
                "Install none"
            })
            .action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "install".into();
            row
        }
        Effect::Corp(Orders(PayToSearch(n))) => {
            if yes {
                let mut row = actions::answer(true);
                row["terms"] = json!({
                    "cost":number("Pay {0}₡", n).fields,
                    "effect":msg("Add a card to HQ").fields,
                });
                row
            } else {
                let mut row = Message::from_text(
                    trace7_cards::ability::Text::Credits(
                        "Runner loses {credits}",
                        n.min(g.runner.credits),
                    ),
                    None,
                )
                .action("choice");
                row["answer"] = false.into();
                row
            }
        }
        Effect::Corp(Orders(InstallFrom(origin) | InstallSeveral { origin, .. })) if !yes => {
            let spec = crate::corp_extra::orders::install::terms(g, prompt.source);
            let label = spec
                .decline
                .or((origin == trace7_cards::Origin::Deck).then_some("Shuffle only"));
            let mut row = msg(label.unwrap_or("Decline")).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] =
                (label.is_none() && origin != trace7_cards::Origin::Deck).into();
            if spec.purpose {
                row["pickPurpose"] = "install".into();
            }
            row
        }
        Effect::Corp(SelectCards(trace7_cards::Selection::OptionalRez { uid, discount })) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            if yes
                && let Some(price) = g
                    .piece(uid)
                    .and_then(|p| g.discounted_rez_cost(p, discount))
            {
                let label = number("Pay {0}₡", price);
                row["labelMessage"] = label.fields;
            }
            row
        }
        Effect::Corp(SelectCards(trace7_cards::Selection::OptionalFireIce)) => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["pickPurpose"] = "fireSub".into();
            row
        }
        Effect::Corp(SelectCards(trace7_cards::Selection::ConfirmFire { row, .. })) => {
            let mut row = if yes {
                number("Trash · fire #{0}", row + 1)
            } else {
                msg("Keep ice")
            }
            .action("choice");
            row["answer"] = yes.into();
            row
        }
        Effect::Corp(SelectCards(
            trace7_cards::Selection::InstallDrawn(_)
            | trace7_cards::Selection::UninstallBreaker
            | trace7_cards::Selection::PeekForSwap(_),
        )) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Corp(LeaseAttackedIce(_)) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "optional".into();
            row
        }
        Effect::Corp(PayToBottomGrip { .. }) => msg("Decline").action("choice"),
        Effect::Corp(ForfeitToRecover { .. }) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "forfeit".into();
            row
        }
        Effect::OptionalRezIce
        | Effect::SelectRezIce(_)
        | Effect::Corp(
            Orders(
                PlayOrInstallAtThreat(_)
                | PlayNonterminal
                | PlayTopOperations(_)
                | MuteResource(_)
                | RezForDiscount(_)
                | OfferChosenHqBreach
                | DiscountIceRez(_)
                | PlayOperations { .. }
                | DerezWithSource
                | ForceAnotherEncounter
                | RecycleToRd
                | trace7_cards::Orders::SwapIce(None)
                | BuyAdvancement(_)
                | ProtectPrinted
                | Move { optional: true }
                | Predict(_)
                | AddAgenda(_)
                | RefundRez
                | AdvanceFreshIce
                | OptionalPlaceAnywhere(_),
            )
            | SelectCards(
                TrashFromHq
                | TrashOrReveal
                | OfferFirstAdvancement
                | ChooseRez(_)
                | EncounterLocalIce
                | RevealCopyToEncounter(_)
                | SwapHere(_)
                | SwapDrawn(_)
                | SwapWithRd { chosen: None, .. }
                | RevealArchivedIce
                | DiscountedIce { .. }
                | WakeIce(_)
                | GrantedPlay
                | PaidTransaction
                | ReplaceOnApproach
                | SwapOnAccess
                | ScoreByAdvancement
                | OfferPaidRootAdvancement(_)
                | SearchToHq
                | DerezToBoost { .. }
                | Transfer { from: None, .. }
                | OfferAdvancement
                | InstallInOtherRemote(_)
                | Installed { .. }
                | RecycleAgendas { .. }
                | SearchMatching
                | SearchToTop
                | BottomAgenda { archives: false }
                | SearchSubtype(_),
            )
            | ReplaceHeapTrash
            | DerezToLockIceAbilities
            | RezAttackedIce(_)
            | DiscountedSubtypeRez
            | BuildRemote { .. }
            | InstallAtSubject(_)
            | DerezOtherIceForCredits(_)
            | OptionalDerez
            | TrashResourceOrLose(_)
            | OptionalTrashResource
            | OptionalTrashTrojan
            | OptionalAdvance { .. }
            | OptionalPaidAdvance(_)
            | MatchAdvancementOnOtherIce
            | OptionalRecover
            | ToHq(_)
            | Batch(_)
            | DiscardAny
            | ShuffleUpToFromHand(_)
            | MoveAdvancement(None)
            | trace7_cards::CorpEffect::SwapIce(_)
            | AlternateTrash { .. }
            | CycleToBottom
            | BottomFromHand
            | RecycleIfChosen(_)
            | RedrawFromHand
            | OptionalAgendaCounter
            | TrashResources { .. }
            | Recycle(_)
            | BottomFromArchives { .. }
            | TopFromArchives
            | RevealNonAgenda,
        ) if !yes => match prompt.effect {
            Effect::Corp(effect) => decline(g, effect),
            _ => {
                let mut row = msg("Decline").action("choice");
                row["mode"] = "decline".into();
                row["defaultDecline"] = true.into();
                row
            }
        },
        _ => actions::answer(yes),
    }
}
