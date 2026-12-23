mod pile;
mod resource;
use super::*;
mod runner_choice;
pub(super) use runner_choice::runner_choice;
use trace7_cards::{CorpEffect, Dividend};

fn location(g: &Game, uid: Uid) -> Option<Message> {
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
pub(super) fn reaction(g: &Game, seat: Side, v: &mut Value) {
    current_reaction(g, seat, v);
    if let Some(queued) = g.queued_order(seat) {
        v["reaction"]["queued"] = Value::Array(
            queued
                .filter_map(|uid| g.piece(uid))
                .map(|p| json!({"uid":g.handle(p),"id":p.id.name()}))
                .collect(),
        );
    }
}

fn current_reaction(g: &Game, seat: Side, v: &mut Value) {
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
            Some(runner::Pending::Resource(pending)) => pending.source == source,
            _ => false,
        }
    {
        v["reaction"] = json!({"source":event.id});
        return;
    }
    if g.phase == Phase::Run
        && let Some(run) = g.run.as_ref()
        && matches!(run.phase, run::Window::Enter | run::Window::EncounterToll)
        && let Some(source) = run.focus.and_then(|uid| g.piece(uid)).filter(|p| p.rezzed)
    {
        v["reaction"] = json!({"source":source.id.name()});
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
    // A choice within a firing subroutine belongs to the encounter.
    // The reaction banner is reserved for the separate triggered abilities.
    if prompt.event == Some(crate::Event::Subroutine) {
        return;
    }
    match prompt.effect {
        Effect::Trace(bid) => {
            if let Some(p) = g.piece(prompt.source)
                && let Some(trace) = crate::trace::rule(g, p.uid, bid)
            {
                let message = Message::from_text(trace.consequence, Some(p.id));
                let mut info = json!({"id":p.id.name(),"uid":g.handle(p),"base":bid.base,
                    "consequence":message.text,"consequenceMessage":message.fields,
                    "link":crate::trace::link(g,bid)});
                if let Some(paid) = bid.corp {
                    info["corp"] = paid.into();
                }
                // The bid has its own continuation, but a public score
                // trigger still identifies the agenda across both bids.
                if g.corp.scored.iter().any(|q| q.uid == p.uid)
                    && trace7_cards::effects(p.id, crate::Event::Scored)
                        .any(|e| matches!(e, Effect::Trace(_)))
                {
                    v["reaction"] = json!({"source":p.id.name()});
                }
                v["traceBid"] = info;
            }
            return;
        }
        Effect::ClickToBypass
        | Effect::FollowUpRun
        | Effect::RunnerPile(trace7_cards::selection::RunnerPile::RecoverOne) => {
            if let Some(p) = g.runner.resolving.iter().find(|p| p.uid == prompt.source) {
                v["reaction"] = json!({"source":p.id.name()});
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
                v["reaction"] = json!({"source":p.id.name()});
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
                    (prompt.event == Some(crate::Event::TurnStarted)
                        && prompt.owner == Side::Runner)
                        || matches!(
                            prompt.effect,
                            Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)
                        )
                }));
            if let Some(source) = public.find(|p| p.uid == prompt.source && (p.faceup || p.rezzed))
            {
                v["reaction"] = json!({"source":source.id.name()});
            }
            return;
        }
    }
    show_order(
        g,
        seat,
        v,
        g.trigger_order(),
        prompt.effect == Effect::Order(crate::Event::TurnStarted),
    );
}

fn show_order(g: &Game, seat: Side, v: &mut Value, order: &[Uid], learn: bool) {
    if seat == g.side {
        v["reaction"] = json!({"ordering":true,"order":order_review(g,order,learn)});
    } else if !order.is_empty()
        && order
            .iter()
            .all(|uid| g.piece(*uid).is_some_and(|p| p.rezzed || p.faceup))
    {
        v["reaction"] = json!({"ordering":true});
    }
}

fn order_choice(g: &Game, p: &Piece, event: crate::Event) -> Value {
    let key = match event {
        crate::Event::TurnStarted | crate::Event::OpponentTurnStarted => Some("turnStart"),
        crate::Event::RunnerRemovedTag => Some("removeTag"),
        crate::Event::TagAvoided => Some("avoidedTag"),
        crate::Event::CorpCardTrashedByRunner => Some("trash"),
        crate::Event::Scored => Some("score"),
        crate::Event::FirstAgenda => Some("steal"),
        crate::Event::TurnEnded => Some("turnEnd"),
        crate::Event::SuccessfulRun => Some("success"),
        _ => None,
    };
    let matched = g.ordered_event(event, p.uid);
    order_entry(g, p, Some(matched), key, g.trigger_order().iter().copied())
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
            text: format!("on {} · {n}", title.text),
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
    mut order: impl Iterator<Item = Uid>,
) -> Value {
    let mut label = printed(p.id);
    if order.any(|uid| uid != p.uid && g.piece(uid).is_some_and(|q| q.id == p.id))
        && let Some(suffix) = copy_label(g, p)
    {
        label = label.join(" · ", suffix);
    }
    let mut row = actions::link(g, p, label.action("choice"));
    row["pickPurpose"] = "order".into();
    if let Some(key) = key {
        row["trigger"] = key.into();
    }
    if let Some(quote) = event.and_then(|event| g.order_quote(p, event)) {
        if let Some(income) = quote.income {
            row["triggerIncome"] = income.into();
        }
        if let Some(message) = Message::from_parts(quote.parts, p.id) {
            row["triggerText"] = message.text.into();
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
    let purpose = match g.prompt.as_ref().map(|d| d.effect) {
        Some(Effect::StackFromGrip(_)) => {
            let mut row = target(g, p, "select", "order");
            row["pickVerb"] = "Apply order".into();
            row["pickVerbMessage"] = msg("Apply order").fields;
            return row;
        }
        Some(Effect::RezPayment(_)) => {
            let cost = g.prompt.and_then(|prompt| g.rez_cost(prompt.source));
            let Some(trace7_cards::rez::Cost::Forfeit { verb, .. }) = cost else {
                return target(g, p, "select", "");
            };
            let mut row = target(g, p, "select", "forfeit");
            if verb {
                row["pickVerb"] = "Forfeit".into();
                row["pickVerbMessage"] = msg("Forfeit").fields;
            }
            return row;
        }
        Some(Effect::RehostTrojan) => {
            let mut row = target(g, p, "select", "");
            row["pickVerb"] = "Move".into();
            row["pickVerbMessage"] = msg("Move").fields;
            return row;
        }
        Some(Effect::ChooseHost(_)) => return target(g, p, "select", "hostOnIce"),
        Some(Effect::Aside(trace7_cards::selection::Aside::Pick)) => {
            let mut row = target(g, p, "select", "");
            row["pickVerb"] = "Access".into();
            row["pickVerbMessage"] = msg("Access").fields;
            row["pickByTitle"] = true.into();
            return row;
        }
        Some(Effect::Aside(trace7_cards::selection::Aside::Grip)) => {
            return target(g, p, "select", "trash");
        }
        Some(Effect::RunnerPile(rule)) => return pile::option(g, p, rule),
        Some(Effect::ToGrip(rule)) => {
            let mut row = target(g, p, "select", "");
            if let Some((_, verb)) = rule.group() {
                row["pickVerb"] = verb.into();
                row["pickVerbMessage"] = msg(verb).fields;
            } else if !matches!(rule, trace7_cards::selection::ToGrip::Installed { .. }) {
                row["pickByTitle"] = true.into();
            }
            return row;
        }
        Some(Effect::Order(event)) => return order_choice(g, p, event),
        Some(Effect::Corp(e)) => match e {
            CorpEffect::OptionalAgendaCounter | CorpEffect::RepeatScore { .. } => "",
            CorpEffect::Forfeit { count: 1, .. } => "forfeit",
            CorpEffect::Forfeit { .. } => {
                let mut row = target(g, p, "select", "forfeit");
                row["pickVerb"] = "Forfeit".into();
                row["pickVerbMessage"] = msg("Forfeit").fields;
                return row;
            }
            CorpEffect::RedrawFromHand | CorpEffect::ReturnToGrip(_) => {
                let verb = if e == CorpEffect::RedrawFromHand {
                    "Shuffle"
                } else {
                    "Return"
                };
                let mut row = target(g, p, "select", "");
                row["pickVerb"] = verb.into();
                row["pickVerbMessage"] = msg(verb).fields;
                return row;
            }
            CorpEffect::ShuffleUpToFromHand(_)
            | CorpEffect::Recycle(_)
            | CorpEffect::ShuffleFromHand(_) => {
                let mut row = target(g, p, "select", "recycle");
                row["pickVerb"] = "Shuffle".into();
                row["pickVerbMessage"] = msg("Shuffle").fields;
                return row;
            }
            CorpEffect::Orders(Recover(_)) => "install",
            CorpEffect::Orders(ChooseUpgrade | RevealAgenda(_)) => {
                let verb = if matches!(e, CorpEffect::Orders(ChooseUpgrade)) {
                    "Move"
                } else {
                    "Reveal"
                };
                let mut row = target(g, p, "select", "");
                row["pickVerb"] = verb.into();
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
            CorpEffect::Orders(AdvanceLocal | Place(_) | PlaceOn { .. } | Distribute(_)) => {
                "advance"
            }
            CorpEffect::Orders(DerezWithSource) => "derez",
            CorpEffect::SelectCards(trace7_cards::Selection::InstallInOtherRemote(_)) => "install",
            CorpEffect::SelectCards(
                trace7_cards::Selection::AdvanceRoot
                | trace7_cards::Selection::AdvanceProtectingIce
                | trace7_cards::Selection::OfferFirstAdvancement,
            ) => "advance",
            CorpEffect::SelectCards(trace7_cards::Selection::SearchSubtype(_)) => {
                let mut row = target(g, p, "select", "");
                row["pickByTitle"] = true.into();
                row["pickVerb"] = "Reveal".into();
                row["pickVerbMessage"] = msg("Reveal").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::RecycleAgendas { .. }) => "recycle",
            CorpEffect::SelectCards(
                trace7_cards::Selection::PayTrash | trace7_cards::Selection::TrashKinds { .. },
            ) => "trash",
            CorpEffect::SelectCards(trace7_cards::Selection::TrashRunnerUpTo(_)) => "trash",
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
                row["pickVerb"] = label.text.into();
                row["pickVerbMessage"] = label.fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::Installed { .. }) => g
                .prompt
                .and_then(|p| crate::corp_extra::selection::target(g, p.source))
                .map_or("", |t| t.purpose),
            CorpEffect::SelectCards(trace7_cards::Selection::SwapApproached) => {
                let mut row = target(g, p, "select", "");
                if let Some(trace7_cards::orders::Rule::ReplaceIce { verb, .. }) = g
                    .prompt
                    .and_then(|d| g.piece(d.source))
                    .and_then(|q| definition(q.id))
                    .and_then(|d| d.order_rule)
                {
                    row["pickVerb"] = (*verb).into();
                    row["pickVerbMessage"] = msg(verb).fields;
                }
                return row;
            }
            CorpEffect::Orders(ShuffleOneFromHq) => {
                let mut row = target(g, p, "select", "recycle");
                row["pickVerb"] = "Shuffle in".into();
                row["pickVerbMessage"] = msg("Shuffle in").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::TopOfDeck) => {
                let mut row = target(g, p, "select", "returnToDeck");
                row["pickVerb"] = "Put on top".into();
                row["pickVerbMessage"] = msg("Put on top").fields;
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::FilterRd(_)) => {
                let mut row = target(g, p, "select", "trash");
                if let Some(i) = g.corp.deck.iter().position(|p| p.uid == uid) {
                    row["deckPosition"] = (i + 1).into();
                }
                return row;
            }
            CorpEffect::SelectCards(trace7_cards::Selection::TrashFromHq) => "trash",
            CorpEffect::OptionalRecover
            | CorpEffect::ToHq(trace7_cards::orders::Search::OptionalArchives) => "recover",
            CorpEffect::ToHq(trace7_cards::orders::Search::Recover) => {
                let mut row = target(g, p, "select", "recover");
                row["pickByTitle"] = true.into();
                return row;
            }
            CorpEffect::ToHq(search) => {
                let mut row = target(g, p, "select", "");
                use trace7_cards::orders::Search;
                if !matches!(search, Search::Many { .. } | Search::UpTo(_)) {
                    row["pickByTitle"] = true.into();
                }
                if !matches!(search, Search::Any | Search::Unrestricted) {
                    let verb = match search {
                        Search::Many { reveal: true, .. } => "Add",
                        Search::UpTo(_) => "Add to HQ",
                        _ => "To HQ",
                    };
                    row["pickVerb"] = verb.into();
                    row["pickVerbMessage"] = msg(verb).fields;
                }
                return row;
            }
            CorpEffect::OptionalTrashResource
            | CorpEffect::OptionalTrashTrojan
            | CorpEffect::TrashFromHand => "trash",
            CorpEffect::TrashResources { count: 1, .. } => "",
            CorpEffect::DiscardAny
            | CorpEffect::TrashResources { .. }
            | CorpEffect::TrashRig { .. } => {
                let mut row = target(g, p, "select", "trash");
                row["pickVerb"] = "Trash".into();
                row["pickVerbMessage"] = msg("Trash").fields;
                return row;
            }
            CorpEffect::OptionalAdvance { .. }
            | CorpEffect::AdvanceIce(_)
            | CorpEffect::ResolveDividend(Dividend::Advance(_)) => "advance",
            CorpEffect::ResolveDividend(Dividend::InstallFromArchives) => "install",
            _ => "",
        },
        Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => "discard",
        Some(Effect::AdvancePrevious(_)) => "advance",
        Some(Effect::TrashAsCost(_) | Effect::TrashProgramOrHardware) => "trash",
        Some(Effect::OptionalRezIce | Effect::SelectRezIce(_) | Effect::RezFree) => "",
        _ => match g.run.as_ref().map(|r| r.phase) {
            Some(run::Window::OtherRoot) => "access",
            Some(run::Window::Install) => {
                let mut row = target(g, p, "select", "install");
                if let Some(r) = &g.run
                    && r.install_source == trace7_cards::ice::InstallFrom::FreeIceFromHq
                {
                    row["fixedServer"] = r.server.as_str().into();
                    row["installCost"] = 0.into();
                    row["serverInstall"] =
                        json!({"server":r.server,"zone":"ice","minimum":0,"cost":0});
                } else if p.id.card().kind != Kind::Ice {
                    row["installCost"] = 0.into();
                }
                return row;
            }
            Some(run::Window::CostCards | run::Window::SelectTrash) => "trash",
            Some(run::Window::Pick(trace7_cards::ice::Pick::TrashGrip)) => "trash",
            Some(run::Window::Pick(trace7_cards::ice::Pick::Advance)) => "advance",
            Some(run::Window::Pick(trace7_cards::ice::Pick::ReturnToDeck)) => "returnToDeck",
            Some(run::Window::Pick(trace7_cards::ice::Pick::ShuffleIntoDeck)) => "recycle",
            Some(run::Window::GripCost) => {
                let mut row = target(g, p, "select", "trash");
                row["pickVerb"] = "Trash".into();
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
        row["pickVerb"] = "To bottom".into();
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
        row["pickVerb"] = "Reveal".into();
        row["pickVerbMessage"] = msg("Reveal").fields;
    }
    row
}

impl Board<'_> {
    pub fn decision(&self, v: &mut Value) {
        let g = self.g;
        match g.phase {
            Phase::Start | Phase::End => {
                if let Some(q) = g.start_question()
                    && let Some(p) = g.piece(q.source)
                {
                    v["phase"] = "choice".into();
                    v["focus"] = self.face(p, Zone::Installed);
                    v["earlyChoice"] = json!({"state":"open","id":p.id.name()});
                    match q.effect {
                        Some(effect) => corp::prompt(g, v, effect, Some(p)),
                        None => behavior::question(g, q.source, crate::Event::TurnStarted, v),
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
                        v["focus"] = self.face(p, Zone::Hand);
                    }
                    msg(if replacing.cost() > g.corp.credits {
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
                    if matches!(prompt.effect, Effect::Order(_)) {
                        msg("Resolve which ability first?").prompt(v);
                        return;
                    }
                    let source = match prompt.effect {
                        Effect::OfferTopToGrip(top) => {
                            g.runner.deck.first().filter(|p| p.uid == top)
                        }
                        Effect::Corp(CorpEffect::Orders(
                            trace7_cards::Orders::TrashTopToRecover,
                        )) => g.corp.deck.first(),
                        Effect::Trace(bid) if bid.row.is_none() => None,
                        Effect::Aside(_) => None,
                        Effect::RehostTrojan | Effect::ChooseHost(_) => None,
                        Effect::RunnerPile(rule) if !pile::focus(rule) => None,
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
                            Effect::Corp(CorpEffect::Orders(
                                trace7_cards::Orders::KeepHidden
                                    | trace7_cards::Orders::ShuffleOneFromHq
                            ))
                        )
                        && !(matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(
                                trace7_cards::Orders::InstallFrom(_)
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
                            Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::ChooseAmount))
                        ) && !matches!(p.id.card().kind, Kind::Ice | Kind::Agenda)
                            && definition(p.id)
                                .and_then(|d| d.amount)
                                .is_some_and(|a| !a.purpose.is_empty()))
                        && !matches!(
                            prompt.effect,
                            Effect::Corp(CorpEffect::Orders(
                                trace7_cards::Orders::AdvanceLocal
                                    | trace7_cards::Orders::Recover(_)
                            )) | Effect::Corp(CorpEffect::SelectCards(
                                trace7_cards::Selection::SwapApproached
                            ))
                        )
                    {
                        let accessed = g.run.as_ref().is_some_and(|r| r.access == Some(p.uid));
                        let installed = g.installed().any(|t| t.uid == p.uid);
                        let in_deck = g.corp.deck.iter().any(|t| t.uid == p.uid);
                        if !accessed || run::access_visible(g, self.seat) {
                            v["focus"] = self.face(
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
                                && let Some(limits) = super::cards::turn_limits(g, p)
                            {
                                v["focus"]["turnLimits"] = limits;
                            }
                            if accessed && installed && !p.rezzed && !p.faceup {
                                v["focus"]["facedown"] = true.into();
                            }
                            if accessed && in_deck && self.seat == Side::Corp {
                                v["focus"]["uid"] = "access".into();
                            }
                            let owner = g.player(p.id.card().side);
                            if owner.resolving.iter().any(|q| q.uid == p.uid) {
                                v["focus"]["otherZone"] = "resolving".into();
                            } else if owner.removed.iter().any(|q| q.uid == p.uid) {
                                v["focus"]["otherZone"] = "removed".into();
                            }
                        }
                    }
                    let question = match prompt.effect {
                        Effect::StackFromGrip(_) => {
                            pick_group(g, v, "Apply order");
                            msg("Return a card to the top of your stack")
                        }
                        Effect::RezPayment(_) => match g.rez_cost(prompt.source) {
                            Some(
                                trace7_cards::rez::Cost::Forfeit { prompt, .. }
                                | trace7_cards::rez::Cost::DerezIce { prompt, .. },
                            ) => msg(prompt),
                            _ => source.map_or_else(|| msg("Rez"), |p| printed(p.id)),
                        },
                        Effect::Trace(bid) => {
                            let strength =
                                i32::from(bid.base) + i32::from(bid.corp.unwrap_or_default());
                            let link = crate::trace::link(g, bid);
                            let ice = bid.row.is_some();
                            let label = if bid.corp.is_none() {
                                number("Trace {0}", strength)
                            } else if ice {
                                Message {
                                    text: format!("Trace {strength} vs link {link}"),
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
                            Message {
                                text: key
                                    .replace("{0}", &label.text)
                                    .replace("{1}", &p.credits.to_string()),
                                fields: json!({"key":key,"args":{"0":label.fields,"1":p.credits}}),
                            }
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
                                text: key.replace("{0}", &name.text).replace("{1}", &note.text),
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
                            v["pickHint"] = hint.text.into();
                            v["pickHintMessage"] = hint.fields;
                            nested("Move a trojan to ice on {0}", server(&run.server))
                        }
                        Effect::ChooseHost(uid) => {
                            let Some(p) = g.piece(uid) else {
                                return;
                            };
                            nested("Host {0} on which ice?", printed(p.id))
                        }
                        Effect::Aside(step) => self.aside_prompt(v, step),
                        Effect::RunnerPile(rule) => pile::prompt(g, v, prompt.source, rule),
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
                            v["pickHint"] = hint.text.into();
                            v["pickHintMessage"] = hint.fields;
                            msg("Put one card on the bottom of the stack")
                        }
                        Effect::OptionalDraw(1) => number("Draw {0} card?", 1),
                        Effect::OptionalDraw(n) => number("Draw {0} cards?", n),
                        Effect::OptionalRezIce => msg("Rez a piece of ice for free?"),
                        Effect::RezFree => msg("Rez for free"),
                        Effect::SelectRezIce(_) => {
                            pick_group(g, v, "Rez");
                            msg("Rez a piece of ice for free")
                        }
                        Effect::Corp(effect) => corp::prompt(g, v, effect, source),
                        Effect::Resolve(event) => behavior::question(g, prompt.source, event, v),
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
                        } if g.runner.tags > 0 => msg("Runner tagged. Choose one effect or both."),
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

pub(super) fn start_intent(g: &Game, seat: Side, v: &mut Value) {
    if seat != g.active {
        return;
    }
    let Some(answer) = &g.start_answer else {
        return;
    };
    let Some(p) = g.piece(answer.question.source) else {
        return;
    };
    let row = match &answer.selection {
        Action::Runner(choice) => runner_choice(g, choice),
        Action::CorpChoice(choice) => corp::choice(g, choice),
        Action::Answer(yes) => answer
            .question
            .effect
            .map_or_else(|| actions::answer(*yes), |effect| decline(g, effect)),
        _ => return,
    };
    v["earlyChoice"] = json!({
        "state": if answer.interrupted { "interrupted" } else { "queued" },
        "id":p.id.name(), "answer": row["labelMessage"]
    });
    if let Some(q) = answer
        .intervened
        .and_then(|uid| g.piece(uid))
        .filter(|p| p.faceup)
    {
        v["earlyChoice"]["interruptedBy"] = q.id.name().into();
    }
}

pub(super) fn pick_group(g: &Game, v: &mut Value, verb: &str) {
    v["pickGroup"] = json!({
        "commit": verb, "commitMessage": msg(verb).fields, "distinct": false,
    });
    v["pickProgress"] = json!({
        "limit": g.selected.len() + g.picks_remaining().unwrap_or_default(),
        "picked": g.selected.iter().map(|&uid|g.uid(uid)).collect::<Vec<_>>(),
    });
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
        SelectCards(trace7_cards::Selection::OfferFirstAdvancement) => {
            row["pickPurpose"] = "advance".into();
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
                .and_then(|p| crate::corp_extra::selection::target(g, p.source))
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
        SelectCards(trace7_cards::Selection::TrashFromHq) => row["pickPurpose"] = "trash".into(),
        ToHq(
            trace7_cards::orders::Search::Any
            | trace7_cards::orders::Search::Agenda
            | trace7_cards::orders::Search::UpTo(_)
            | trace7_cards::orders::Search::Many { .. },
        ) => {
            row["defaultDecline"] = false.into();
            row["label"] = "Shuffle only".into();
            row["labelMessage"] = msg("Shuffle only").fields;
        }
        OptionalRecover | ToHq(trace7_cards::orders::Search::OptionalArchives) => {
            row["pickPurpose"] = "recover".into()
        }
        OptionalAdvance { .. } => row["pickPurpose"] = "advance".into(),
        ShuffleUpToFromHand(_) | Recycle(_) => row["pickPurpose"] = "recycle".into(),
        OptionalTrashResource | OptionalTrashTrojan | DiscardAny | TrashResources { .. } => {
            row["pickPurpose"] = "trash".into()
        }
        _ => (),
    }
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
            return match q.effect {
                Some(effect) => decline(g, effect),
                None => behavior::answer(g, q.source, crate::Event::TurnStarted, yes),
            };
        }
        if let Some(uid) = run::ice_preview(g) {
            return behavior::answer(g, uid, crate::Event::ApproachIce, yes);
        }
        let mut row = actions::answer(yes);
        match g.run.as_ref().map(|r| r.phase) {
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
                Some(trace7_cards::rez::Cost::BadPublicityOrTag)
            ) {
                return msg(if yes {
                    "Take 1 bad publicity"
                } else {
                    "Remove 1 tag"
                })
                .action("choice");
            }
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row["pickPurpose"] = "forfeit".into();
            row
        }
        Effect::Corp(Orders(trace7_cards::Orders::TrashRevealedType)) => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row
        }
        Effect::Corp(SelectCards(TagToPreventTrash)) => actions::answer(yes),
        Effect::Corp(Orders(DrawIfBare(_))) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "draw".into();
            row
        }
        Effect::Corp(SelectCards(JackOut { .. })) => {
            let mut row = actions::answer(yes);
            row["pickPurpose"] = "jackOut".into();
            row
        }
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
        Effect::Aside(trace7_cards::selection::Aside::Pick) => {
            let mut row = msg("Keep click").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Effect::RunnerPile(rule) => pile::decline(rule),
        Effect::ToGrip(rule) => {
            let search = rule == trace7_cards::selection::ToGrip::Breaker;
            let mut row = msg(if search { "Shuffle only" } else { "Decline" }).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = (!search).into();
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
        | Effect::Corp(OptionalTagForCredits { .. }) => {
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
        Effect::Corp(Orders(InstallFrom(_) | InstallSeveral { .. })) if !yes => {
            let spec = crate::corp_extra::orders::install::terms(g, prompt.source);
            let label = spec.decline;
            let mut row = msg(label.unwrap_or("Decline")).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = label.is_none().into();
            if spec.purpose {
                row["pickPurpose"] = "install".into();
            }
            row
        }
        Effect::OptionalRezIce
        | Effect::SelectRezIce(_)
        | Effect::Corp(
            Orders(DerezWithSource | Move { optional: true } | Predict(_) | AddAgenda(_))
            | SelectCards(
                TrashFromHq
                | TrashOrReveal
                | OfferFirstAdvancement
                | InstallInOtherRemote(_)
                | Installed { .. }
                | RecycleAgendas { .. }
                | SearchSubtype(_),
            )
            | DerezToLockBioroids
            | OptionalDerez
            | OptionalTrashResource
            | OptionalTrashTrojan
            | OptionalAdvance { .. }
            | OptionalRecover
            | ToHq(_)
            | DiscardAny
            | ShuffleUpToFromHand(_)
            | RedrawFromHand
            | OptionalAgendaCounter
            | TrashResources { .. }
            | Recycle(_)
            | BottomFromArchives(_)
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
