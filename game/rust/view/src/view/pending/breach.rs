//! Anonymous R&D positions are visible only as prints. Corp orders use
//! its own handles, and every remaining position keeps a distinct action.
use super::*;
use trace7_cards::selection::Instead::{self, *};

pub(super) fn position(g: &Game, p: &Piece, side: Side) -> Value {
    let Some(i) = g.corp.deck.iter().position(|card| card.uid == p.uid) else {
        return Value::Null;
    };
    let mut row = if side == Side::Corp {
        actions::select(g, p, "order")
    } else {
        let mut printed = printed(p.id).action("choice");
        printed["id"] = p.id.name().into();
        printed["cardPick"] = true.into();
        printed
    };
    row["deckPosition"] = (i + 1).into();
    row
}

pub(super) fn order_offer(source: Option<&Piece>, power: u8, count: u8) -> Message {
    let mut prompt = if let Some(p) = source.filter(|p| p.power == i16::from(power)) {
        let name = printed(p.id);
        let mut prompt = msg(
            "Spend {0} power counter to reorder the top {1} cards instead of breaching R&D? Spending the last counter trashes {2}.",
        );
        prompt.fields["args"]["2"] = name.fields;
        prompt
    } else {
        msg("Spend {0} power counter to reorder the top {1} cards instead of breaching R&D?")
    };
    prompt.fields["args"]["0"] = power.into();
    prompt.fields["args"]["1"] = count.into();
    prompt
}

pub(super) fn order(g: &Game, v: &mut DecisionView, side: Side, count: u8) -> Message {
    if let Some(prompt) = g.prompt
        && let Some(p) = g.piece(prompt.source)
        && matches!(
            definition(p.id).and_then(|d| d.alternative_breach),
            Some(trace7_cards::AlternativeBreach::OrderTop { .. })
        )
    {
        let hint = msg("This replaces the breach. You won’t access these cards now.");
        v.selection.hint = Some(hint);
    }
    let picked: Vec<_> = if side == Side::Corp {
        g.selected.iter().map(|uid| g.uid(*uid)).collect()
    } else {
        Vec::new()
    };
    let ordered: Vec<_> = g
        .selected
        .iter()
        .filter_map(|uid| {
            g.corp
                .deck
                .iter()
                .take(usize::from(count))
                .find(|p| p.uid == *uid)
                .map(|p| p.id.name())
        })
        .collect();
    v.selection.group = json!({"commitMessage":msg("Apply order").fields});
    v.selection.progress = json!({"picked":picked,"limit":count,"orderedPrints":ordered});
    rd_position(g.selected.len() + 1)
}

fn random_cards(count: u16) -> Message {
    number(
        if count == 1 {
            "{0} random HQ card"
        } else {
            "{0} random HQ cards"
        },
        count,
    )
}

pub(super) fn stop_prompt(g: &Game, source: Uid, count: u16) -> Message {
    let card = g
        .piece(source)
        .map_or_else(|| msg("Run"), |p| printed(p.id));
    if count == 0 {
        return nested(
            "The root is empty. {0} costs you no HQ cards. Let the run end?",
            card,
        );
    }
    let mut prompt = nested(
        "Reveal and trash {0} to get past {1}? That’s one card for each in the root.",
        random_cards(count),
    );
    prompt.fields["args"]["1"] = card.fields;
    prompt
}

pub(super) fn stop_answer(yes: bool, count: u16) -> Value {
    let label = if !yes {
        msg("Let the run continue")
    } else if count == 0 {
        msg("Let the run end")
    } else {
        nested("Reveal and trash {0}", random_cards(count))
    };
    let mut row = label.action("choice");
    row["answer"] = yes.into();
    row
}

pub(super) fn question(g: &Game, v: &mut DecisionView, source: Uid, rule: Instead) -> Message {
    match rule {
        Transfer { .. } | PayToDrain => g
            .piece(source)
            .map_or_else(|| msg("Choose"), |p| printed(p.id)),
        TrashPerClick => msg("Trash from HQ"),
        PayForTagAccess => msg("Access"),
        PlaceHqSample(_) => unreachable!("sampled before the prompt"),
        PlaceHq { previous, card } => {
            if let Some(p) = card.and_then(|uid| g.piece(uid)) {
                return nested("Where in R&D should {0} go?", printed(p.id));
            }
            let (index, total, hint) = if let Some((uid, top)) = previous {
                let hint = g.piece(uid).map_or_else(
                    || msg("R&D"),
                    |p| {
                        nested(
                            if top {
                                "{0} is on the top of R&D."
                            } else {
                                "{0} is on the bottom of R&D."
                            },
                            printed(p.id),
                        )
                    },
                );
                (2, 2, hint)
            } else {
                (
                    1,
                    g.selected.len().min(2) as i32,
                    msg(
                        "Choose a card, then put it on top or bottom. Any card left over stays in HQ.",
                    ),
                )
            };
            v.selection.hint = Some(hint);
            Message::from_text(
                trace7_cards::ability::Text::Numbers(
                    "Move a card to R&D · {0} of {1}",
                    index,
                    total,
                ),
                None,
            )
        }
        RevealHq => msg("Reveal").join(" · ", msg("HQ")),
        TrashTopRd(_) => msg("Choose cards to trash"),
        ShuffleUnadvancedRoot | ShuffleRoot => msg("Shuffle into R&D"),
        HeapProgram => msg("Install a program from your heap?"),
        InstallFromStack { .. } => msg("Install a program from the stack?"),
        OrderRd(_) => msg("Reorder R&D instead of breaching it"),
        RevealAndTrash { .. } => msg("Choose a card type"),
        SwapPairs(None) => msg("Choose ice"),
        SwapPairs(Some(_)) => msg("Choose another piece of ice"),
        RevealToMill(_) => {
            pick_group(g, v, "Reveal");
            msg("Reveal")
        }
        OrderHand => {
            pick_group(g, v, "Apply order");
            msg("Apply order")
        }
        RemoveAdvancement { target: None, .. } => msg("Advancement counters"),
        RemoveAdvancement {
            target: Some(_), ..
        } => g
            .piece(source)
            .map_or_else(|| msg("Choose"), |p| printed(p.id)),
        RestoreAndTrash(_) => {
            pick_group(g, v, "Return");
            msg("HQ")
        }
        Execute(_) | TrashRoot => unreachable!("Immediate replacements do not offer a choice"),
    }
}

pub(super) fn select(g: &Game, p: &Piece, rule: Instead) -> Value {
    match rule {
        PlaceHq { .. } => {
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row
        }
        TrashTopRd(_) => {
            let mut row = printed(p.id).action("select");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row["pickPurpose"] = "trash".into();
            row
        }
        ShuffleUnadvancedRoot => target(g, p, "select", ""),
        HeapProgram => {
            let mut row = actions::pick_install(g, p);
            row["pickByTitle"] = true.into();
            row
        }
        SwapPairs(_) => target(g, p, "select", ""),
        RevealToMill(_) => {
            let mut row = actions::select(g, p, "");
            row["pickVerbMessage"] = msg("Reveal").fields;
            row
        }
        OrderHand => {
            let mut row = actions::select(g, p, "order");
            row["pickVerbMessage"] = msg("Apply order").fields;
            row
        }
        RemoveAdvancement { .. } => target(g, p, "select", ""),
        RestoreAndTrash(_) => {
            let mut row = actions::select(g, p, "");
            row["pickVerb"] = "Return".into();
            row
        }
        _ => Value::Null,
    }
}

pub(super) fn answer(g: &Game, rule: Instead, yes: bool) -> Value {
    match rule {
        PlaceHq { previous, .. } => {
            let edge = msg(if yes { "Top" } else { "Bottom" });
            if let Some((uid, top)) = previous
                && top == yes
                && let Some(p) = g.piece(uid)
            {
                let detail = nested(if top { "Above {0}" } else { "Below {0}" }, printed(p.id));
                let mut row = nested(
                    if top {
                        "Top · above {0}"
                    } else {
                        "Bottom · below {0}"
                    },
                    printed(p.id),
                )
                .action("choice");
                row["terms"] = json!({"effect":edge.fields,"detail":detail.fields});
                row
            } else {
                edge.action("choice")
            }
        }
        InstallFromStack { tags: 1, .. } if yes => {
            let mut row = actions::answer(true);
            let effect = msg("Install a program from the stack");
            let detail = msg("Take 1 tag");
            row["terms"] = json!({"effect":effect.fields,"detail":detail.fields});
            row
        }
        RemoveAdvancement { .. } | SwapPairs(_) | RevealToMill(_) => {
            let done = rule == SwapPairs(None);
            let mut row = msg(if done { "Done" } else { "Decline" }).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = (!done).into();
            row
        }
        Transfer { tags: 0, .. } => msg("Decline").action("choice"),
        Transfer { .. } | PayToDrain => {
            let mut row = msg("Breach HQ").action("choice");
            row["mode"] = "breach".into();
            row
        }
        TrashPerClick => msg("Breach HQ").action("choice"),
        HeapProgram => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["pickPurpose"] = "install".into();
            row["defaultDecline"] = true.into();
            row
        }
        ShuffleUnadvancedRoot => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            row
        }
        _ => actions::answer(yes),
    }
}

pub(super) fn card_type(kind: Option<Kind>) -> Value {
    let Some(kind) = kind else { return Value::Null };
    let label = match kind {
        Kind::Asset => "Asset",
        Kind::Ice => "Ice",
        Kind::Operation => "Operation",
        Kind::Upgrade => "Upgrade",
        Kind::Agenda => "Agenda",
        Kind::Event => "Event",
        Kind::Program => "Program",
        Kind::Hardware => "Hardware",
        Kind::Resource => "Resource",
        Kind::Identity => "Identity",
    };
    msg(label).action("choice")
}

fn opaque(text: String) -> Message {
    Message {
        fields: json!({"key":"{0}","args":{"0":text}}),
    }
}

pub(super) fn amount(g: &Game, rule: Instead, n: i16) -> Value {
    let max = run::replacement::maximum(g, rule);
    let loss = || {
        let credits = format!("{}₡", n.min(g.corp.credits));
        Message {
            fields: json!({"key":"Corp loses {credits}","args":{"credits":credits}}),
        }
    };
    if rule == PayForTagAccess {
        let mut row = Message {
            fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
        }
        .action("choice");
        row["mode"] = n.into();
        if max >= 4 {
            row["amountOffer"] = json!({
                "value":n, "preferred":n==max, "preview":number("Access {0}", n).fields,
            });
        }
        return row;
    }
    let (label, preferred, preview) = match rule {
        Transfer {
            multiplier, tags, ..
        } => {
            let gain = || number("Gain {0}₡", n * i16::from(multiplier));
            let label = if tags == 0 {
                opaque(n.to_string())
            } else {
                gain().join(" · ", msg("Take 2 tags"))
            };
            let detail = if tags == 0 {
                gain()
            } else {
                gain().join(" · ", msg("Take 2 tags"))
            };
            (label, n == max, loss().join(" · ", detail))
        }
        PayToDrain => {
            let label = number("{0}₡", n).join(" · ", number("{0} tag", i16::from(n > 0)));
            let pay = number("Pay {0}₡", n);
            let preview = if n == 0 {
                pay
            } else {
                Message::series([pay, loss(), msg("Take 1 tag")].into_iter()).expect("nonempty")
            };
            (label, n == max.min(g.corp.credits), preview)
        }
        TrashPerClick => {
            let label = number(if n == 1 { "{0} click" } else { "{0} clicks" }, n);
            let count = usize::try_from(n).unwrap_or(0).min(g.corp.hand.len());
            let preview = if count == 0 {
                opaque(format!("{n}[click]")).join(" · ", number("Trash {0} from HQ", 0))
            } else {
                Message {
                    fields: json!({"key":"{0}[click] · Trash {1} at random","args":{"0":n,"1":count}}),
                }
            };
            (
                label,
                n as usize == (max as usize).min(g.corp.hand.len()),
                preview,
            )
        }
        RevealAndTrash { .. } => return card_type(run::replacement::named(n)),
        RemoveAdvancement { .. } => {
            let mut row = number("Remove {0}", n).action("choice");
            row["mode"] = n.into();
            return row;
        }
        _ => return Value::Null,
    };
    let mut row = label.action("choice");
    if rule != TrashPerClick {
        row["mode"] = n.into();
    }
    row["amountOffer"] =
        json!({"value":n,"preferred":preferred,"preview":preview.fields,"replaces":true});
    row
}

use trace7_cards::selection::Sift;

pub(super) fn sift_target(g: &Game, p: &Piece, step: Sift) -> Value {
    let mut row = position(g, p, Side::Corp);
    match step {
        Sift::Trash => row["pickPurpose"] = "trash".into(),
        Sift::Recover(_) => {
            row["pickPurpose"] = "recover".into();
            row["pickVerbMessage"] = msg("To HQ").fields;
        }
        Sift::Arrange { .. } => {}
    }
    row
}

pub(super) fn sift(g: &Game, v: &mut DecisionView, count: u8, step: Sift) -> Message {
    let (total, discarded, added) = match step {
        Sift::Trash => (count, None, None),
        Sift::Recover(id) => (count + 1, Some(id), None),
        Sift::Arrange { trashed, added } => (count + 2, Some(trashed), Some(added)),
    };
    let mut steps = Vec::new();
    for (zone, task, id) in [
        (msg("Archives"), number("Trash {0}", 1), discarded),
        (msg("HQ"), msg("Add 1"), added),
        (
            msg("R&D"),
            number("Order {0}", total.saturating_sub(2)),
            None,
        ),
    ]
    .into_iter()
    .take(total.into())
    {
        let mut row = json!({"zoneMessage":zone.fields,
            "taskMessage":task.fields});
        if let Some(id) = id {
            row["id"] = id.name().into();
        }
        steps.push(row);
    }
    v.selection.steps = steps.into();
    match step {
        Sift::Trash => msg("Trash a card from R&D"),
        Sift::Recover(_) => msg("Add a card to HQ"),
        Sift::Arrange { .. } => order(g, v, Side::Corp, count),
    }
}

use trace7_cards::selection::RunInstruction::{self as Instruction, *};

pub(super) fn instruction(g: &Game, v: &mut DecisionView, rule: Instruction) -> Message {
    match rule {
        SecretBid => g
            .prompt
            .and_then(|p| g.piece(p.source))
            .map_or_else(|| msg("Choose"), |p| printed(p.id)),
        DerezProtector => {
            let hint = msg(
                "The Corp may pay to rez it again on approach, or rez it for free when the run ends.",
            );
            v.selection.hint = Some(hint);
            g.run.as_ref().map_or_else(
                || msg("Derez"),
                |r| nested("Derez 1 ice on {0}", server(&r.server)),
            )
        }
        RestoreIce => crate::run::instructions::restore_ice(g).map_or_else(
            || msg("Rez"),
            |p| nested("Rez {0} for free?", printed(p.id)),
        ),
        RemoveToRun => g.prompt.and_then(|p| g.piece(p.source)).map_or_else(
            || msg("Choose"),
            |p| nested("Remove {0} from the game to make a run?", printed(p.id)),
        ),
        MatchRigCosts(limit) => {
            let name = g
                .prompt
                .and_then(|p| g.piece(p.source))
                .map(|p| message::alias(p.id));
            if crate::run::instructions::rig_costs(g, limit).is_empty() {
                nested(
                    "{0} needs an installed card with a printed cost above 0₡. You can’t access any cards.",
                    name.unwrap_or_else(|| msg("this card")),
                )
            } else {
                let detail = if g.run.as_ref().is_some_and(|r| !r.access_only.is_empty()) {
                    msg("You can set cards aside but not access them.")
                } else {
                    msg("Access 1 of the cards set aside.")
                };
                nested(
                    "Match a printed cost in your rig without paying it. {0}",
                    detail,
                )
            }
        }
        InstallFacedown(_) => {
            pick_group(g, v, "Install");
            msg("Install facedown")
        }
        DivideHand => {
            pick_group(g, v, "Select");
            v.selection.group["minimum"] = 1.into();
            msg("Select cards for the first pile")
        }
        ChoosePile => msg("Choose a pile"),
        HostOnCorpScore => msg("Choose an agenda"),
        DerezUpTo(_) => msg("Derez"),
        Guess(_) => msg("Guess the secret bid"),
        ChooseBypass => msg("Choose ice"),
        Protect { .. } => g
            .prompt
            .and_then(|p| g.piece(p.source))
            .map_or_else(|| msg("Prevent trash"), |p| printed(p.id)),
        TrashMatchingIce(_) => msg("Trash"),
        PayWithRig { .. } => {
            pick_group(g, v, "Trash");
            msg("Trash")
        }
        OfferPassedIce(target) => g
            .piece(target)
            .map_or_else(|| msg("Trash"), |p| printed(p.id)),
        RecoverCount(n) => number(
            "Return {0} from the heap instead of accessing HQ?",
            n as i64,
        ),
        PickFromHeap(_) => {
            pick_group(g, v, "Select");
            msg("Add to grip")
        }
        _ => unreachable!("Only interactive instructions open prompts"),
    }
}

pub(super) fn instruction_pick(g: &Game, p: &Piece, rule: Instruction) -> Value {
    if let DerezProtector = rule {
        return target(g, p, "select", "derez");
    }
    if let ChooseBypass | DerezUpTo(_) | HostOnCorpScore = rule {
        return target(g, p, "select", "");
    }
    if let TrashMatchingIce(_) = rule {
        return target(g, p, "select", "trash");
    }
    let mut row = target(g, p, "select", "");
    let verb = match rule {
        PayWithRig { .. } => "Trash",
        InstallFacedown(_) => "Install",
        _ => "Select",
    };
    row["pickVerbMessage"] = msg(verb).fields;
    row
}

pub(super) fn instruction_answer(g: &Game, rule: Instruction, yes: bool) -> Value {
    if let MatchRigCosts(_) = rule {
        let mut row = msg("No match · No access").action("choice");
        row["mode"] = "unmatched".into();
        row["pickPurpose"] = "mode".into();
        row["terms"] =
            json!({"effect":msg("No match").fields,"detail":msg("Access no cards").fields});
        return row;
    }
    if let TrashMatchingIce(_) | DivideHand | InstallFacedown(_) = rule {
        let mut row = msg("Decline").action("choice");
        row["mode"] = "decline".into();
        row["defaultDecline"] = true.into();
        if matches!(rule, TrashMatchingIce(_)) {
            row["pickPurpose"] = "trash".into();
        }
        return row;
    }
    let mut row = actions::answer(yes);
    if yes && let Protect { cost, .. } = rule {
        row["terms"] =
            json!({"effect":msg("Prevent trash").fields,"cost":number("{0}₡",cost).fields});
    }
    if yes
        && let OfferPassedIce(uid) = rule
        && let Some(p) = g.piece(uid)
    {
        let fee = crate::run::strength(g, uid).unwrap_or_default().max(0);
        row["terms"] = json!({"effect":nested("Trash {0}", printed(p.id)).fields,
            "cost":number("Trash {0} installed cards",fee).fields});
    }
    row
}

pub(super) fn instruction_amount(g: &Game, rule: Instruction, n: i16) -> Value {
    if let MatchRigCosts(limit) = rule {
        let Some(count) = crate::run::instructions::rig_costs(g, limit)
            .get(&n)
            .copied()
        else {
            return Value::Null;
        };
        let price = number("{0}₡", n);
        let detail = number("Set aside {0}", count);
        let terms = json!({"effect":price.fields,"detail":detail.fields});
        let mut row = price.join(" · ", detail).action("choice");
        row["terms"] = terms;
        row["mode"] = n.into();
        row["pickPurpose"] = "mode".into();
        return row;
    }
    if !matches!(rule, ChoosePile) {
        return number("{0}₡", n).action("choice");
    }
    let Some((_, count)) = crate::run::instructions::piles(g).find(|(key, _)| *key == n) else {
        return Value::Null;
    };
    let pile = 1 + n % 2;
    let mut title = Message {
        fields: json!({"key":"Pile {0} · {1} cards","args":{"0":pile,"1":count}}),
    };
    if n >= 2 {
        title = title.join(" · ", msg("Shuffle"));
    }
    title.action("choice")
}
