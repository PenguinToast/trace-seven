//! Actor-only questions for Corp effects, including private search hints.
use super::*;
use trace7_cards::{CorpEffect, Dividend};

pub(super) fn prompt(
    g: &Game,
    v: &mut Value,
    effect: CorpEffect,
    source: Option<&Piece>,
) -> Message {
    use CorpEffect::*;
    use Dividend::*;
    let mut hint = |key: &str| {
        v["pickHint"] = key.into();
        v["pickHintMessage"] = msg(key).fields;
    };
    use trace7_cards::Selection::*;
    match effect {
        Orders(orders) => instruction(g, source, orders, hint),
        SelectCards(InstallInOtherRemote(_)) => install_prompt(source),
        SelectCards(Swap) => msg("Return which card to HQ?"),
        SelectCards(SwapIn(_)) => msg("Choose a replacement from HQ"),
        SelectCards(JackOut { ice, position }) => {
            let slot = number(if ice { "ice {0}" } else { "root {0}" }, position as i64);
            let site = server(g.run.as_ref().map_or("", |r| &r.server));
            Message {
                text: format!("Corp replaced {} in {}. Jack out?", slot.text, site.text),
                fields: json!({"key":"Corp replaced {0} in {1}. Jack out?","args":{"0":slot.fields,"1":site.fields}}),
            }
        }
        SelectCards(TrashForNet(n)) => msg(&format!("Trash a card from HQ to do {n} net damage")),
        SelectCards(AdvanceRoot) => msg("Advance a card in this root"),
        SelectCards(TopOfDeck) => msg("Put on top of R&D"),
        SelectCards(AdvanceForLoss(n)) => {
            msg(&format!("Remove 1 advancement to drain {n} credits?"))
        }
        OptionalTrashResource => msg("Trash a resource?"),
        DerezToLockBioroids => msg("Derez a card to prevent bioroid click breaks"),
        OptionalDerez => msg("Derez a card"),
        OptionalTagForCredits { credits, tags, .. } => Message {
            text: format!("Pay {credits} credits to give {tags} more tags?"),
            fields: json!({"key":"Pay {0} credits to {1}?","args":{"0":credits,"1":msg(&format!("give {tags} more tags")).fields}}),
        },
        OptionalTrashTrojan => msg("Trash an installed Runner card"),
        OptionalRecover => msg("Return a card from Archives to HQ?"),
        TrashFromHand | DiscardAny => msg("Trash from HQ"),
        ShuffleFromHand(_) => msg("Shuffle from HQ into R&D"),
        Recycle(_) => msg("Shuffle from Archives into R&D"),
        OptionalSearchNonAgenda => msg("Search R&D for a non-agenda?"),
        RevealNonAgenda => msg("Reveal 1 non-agenda"),
        OptionalAdvance { .. } => msg("Place 1 advancement counter"),
        AdvanceIce(n) => msg(&format!("Place {n} advancements on ice")),
        SpendDividend(benefit) => nested(
            "Spend 1 agenda counter to {0}?",
            match benefit {
                InstallFromArchives => msg("install a card from Archives for free"),
                Advance(n) => msg(&format!("place {n} advancement counters")),
                FindOperation => msg("find an operation and put it on top of R&D"),
                FindCard => msg("find a card in R&D and install it for free or add it to HQ"),
            },
        ),
        ResolveDividend(InstallFromArchives) => msg("Install from Archives for free"),
        ResolveDividend(Advance(n)) => {
            hint("You can’t score the chosen card this turn.");
            msg(&format!("Place {n} advancement counters"))
        }
        ResolveDividend(FindOperation) => {
            hint("Shuffle R&D and put the revealed operation on top.");
            msg("Reveal an operation")
        }
        ResolveDividend(FindCard) => {
            hint("Then you can install it for free or add it to HQ.");
            msg("Reveal a card from R&D")
        }
        ConfirmFreeInstall => msg("Install for free? If you decline, add it to HQ."),
        _ => source.map_or_else(|| msg("Choose one effect"), |p| printed(p.id)),
    }
}

pub(super) fn pay_or_damage(g: &Game, yes: bool, damage: u8, credits: i16, kind: &str) -> Value {
    let mut row = if yes {
        number("Pay {0}₡", credits)
    } else if g.runner.hand.len() < usize::from(damage) {
        msg(&format!("Take {damage} · flatline"))
    } else {
        number("Take {0}", damage)
    }
    .action("choice");
    row["answer"] = yes.into();
    if yes {
        row["terms"] = json!({"effect":number("Prevent {0}", damage).fields,
            "cost":number("{0}₡", credits).fields,
            "prevention":{"amount":damage,"avoids":kind}});
    }
    row
}

pub(super) fn choice(g: &Game, choice: &crate::corp_extra::orders::Choice) -> Value {
    use crate::corp_extra::orders::Choice;
    use trace7_cards::Orders;
    match choice {
        Choice::Predict(kind) => encounter::mode(msg(kind.name()), kind.name()),
        Choice::MoveTo(site) => encounter::mode(server(site), site),
        Choice::Amount(n) => {
            let tag = if let Some(Effect::Corp(CorpEffect::Orders(Orders::RemoveTags(rate)))) =
                g.prompt.map(|p| p.effect)
            {
                Some(rate)
            } else {
                None
            };
            let label = match tag {
                Some(_) if *n == 0 => msg("Keep all tags"),
                Some(rate) => {
                    let take = (*n * rate).min(g.runner.credits);
                    Message {
                        text: format!("Remove {n} · take {take}₡"),
                        fields: json!({"key":"Remove {0} · take {1}₡","args":{"0":n,"1":take}}),
                    }
                }
                None => number("{0}₡", *n),
            };
            let mut row = label.action("choice");
            row["mode"] = (*n).into();
            row["pickPurpose"] = if tag.is_some() {
                "removeTags"
            } else {
                "recoverAgenda"
            }
            .into();
            row
        }
    }
}

fn install_prompt(source: Option<&Piece>) -> Message {
    match source
        .and_then(|p| definition(p.id))
        .and_then(|d| d.order_rule)
    {
        Some(trace7_cards::orders::Rule::Install { prompt, .. }) => msg(prompt),
        _ => msg("Install a card"),
    }
}

fn instruction(
    g: &Game,
    source: Option<&Piece>,
    instruction: trace7_cards::Orders,
    hint: impl FnOnce(&str),
) -> Message {
    use trace7_cards::Orders::*;
    let name = || source.map_or_else(|| msg("this card"), |p| printed(p.id));
    let rule = || {
        source
            .and_then(|p| definition(p.id))
            .and_then(|d| d.order_rule)
    };
    match instruction {
        Move => nested("Move {0}?", name()),
        AdvanceLocal { .. } => msg("Place advancement counters"),
        RevealAndAdvance(_) => nested("Reveal {0}?", name()),
        Distribute(n) => {
            if let Some(trace7_cards::orders::Rule::Distribution {
                total,
                prompt,
                hint: detail,
            }) = rule()
                && (1..=*total).contains(&n)
            {
                hint(detail);
                number(prompt, total - n + 1)
            } else {
                msg("Place 1 advancement counter")
            }
        }
        Place(_) => msg("Place 1 advancement counter"),
        InstallFrom(_) | Recover(_) => install_prompt(source),
        Destination(_) | DestinationFor { .. } => msg("Choose a server"),
        PairDerez => nested("Derez {0} and another card?", name()),
        ChooseTagOrTake(_) => msg("Add a tag or take credits from the Runner?"),
        RemoveTags(_) => msg("How many tags will you remove?"),
        PayForRecovery => msg("Pay X credits and remove X tags"),
        ReturnResource => msg("Return a resource to the top of the stack"),
        Predict(_) => match rule() {
            Some(trace7_cards::orders::Rule::Prediction { prompt, .. }) => msg(prompt),
            _ => name(),
        },
        Reveal(n) => msg(&format!("Reveal for {n} credits?")),
        Look(n) => msg(&format!("Look at and arrange the top {n} of R&D?")),
        Arrange(_) => msg("Arrange the top cards of R&D"),
        DrawIfBare(known) => {
            let top = known.then(|| g.corp.deck.first()).flatten();
            nested(
                "Draw {0} before your mandatory draw?",
                top.map_or_else(|| msg("a card"), |p| printed(p.id)),
            )
        }
        ThreatTag(_) | AfterRecovery | AfterInstall { .. } => name(),
    }
}
