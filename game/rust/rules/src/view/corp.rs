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
        SelectCards(TagToPreventTrash) => nested(
            "Take a tag to prevent trashing {0}?",
            source.map_or_else(|| msg("this card"), |p| printed(p.id)),
        ),
        SelectCards(Installed { .. }) => {
            let Some(target) = source.and_then(|p| definition(p.id)?.target()) else {
                return msg("Choose a card");
            };
            let prompt = msg(target.prompt);
            if let Some(detail) = target.detail {
                prompt.join(" · ", msg(detail))
            } else {
                prompt
            }
        }
        SelectCards(SwapApproached) => {
            let Some(trace7_cards::orders::Rule::ReplaceIce {
                prompt, hint: note, ..
            }) = source
                .and_then(|p| definition(p.id))
                .and_then(|d| d.order_rule)
            else {
                return msg("Choose ice");
            };
            hint(note);
            let ice = crate::corp_extra::selection::approached(g).and_then(|uid| g.piece(uid));
            nested(prompt, ice.map_or_else(|| msg("ice"), |p| printed(p.id)))
        }
        SelectCards(step @ (Swap | SwapIn(_) | JackOut { .. })) => {
            let Some(rule) = source.and_then(|p| definition(p.id)).and_then(|d| d.swap()) else {
                return msg("Choose one effect");
            };
            let slot =
                |ice, position| number(if ice { "ice {0}" } else { "root {0}" }, position as i64);
            match step {
                Swap => {
                    hint(rule.outgoing_hint);
                    msg(rule.outgoing)
                }
                SwapIn(uid) => {
                    if let Some(old) = crate::corp_extra::selection::placement(g, uid) {
                        let card = printed(old.piece.id);
                        let site = server(&old.site.id);
                        let slot = slot(old.ice, old.index + 1);
                        v["pickHint"] = rule
                            .incoming_hint
                            .replace("{0}", &card.text)
                            .replace("{1}", &site.text)
                            .replace("{2}", &slot.text)
                            .into();
                        v["pickHintMessage"] = json!({"key":rule.incoming_hint,
                            "args":{"0":card.fields,"1":site.fields,"2":slot.fields}});
                    }
                    msg(rule.incoming)
                }
                JackOut {
                    ice,
                    position,
                    site,
                } => {
                    let Some(after) = &rule.after else {
                        return msg("Jack out?");
                    };
                    let slot = slot(ice, position);
                    let site = server(&site.id());
                    Message {
                        text: after
                            .prompt
                            .replace("{0}", &slot.text)
                            .replace("{1}", &site.text),
                        fields: json!({"key":after.prompt,"args":{"0":slot.fields,"1":site.fields}}),
                    }
                }
                _ => unreachable!(),
            }
        }
        SelectCards(TrashForNet(n)) => msg(&format!("Trash a card from HQ to do {n} net damage")),
        SelectCards(AdvanceRoot) => msg("Advance a card in this root"),
        SelectCards(TopOfDeck) => msg("Put on top of R&D"),
        SelectCards(ReturnTop) => msg("Top of R&D"),
        OptionalTrashResource => msg("Trash a resource?"),
        DerezToLockBioroids => msg("Derez a card to prevent bioroid click breaks"),
        OptionalDerez => msg("Derez a card"),
        OptionalTagForCredits { credits, tags, .. } => Message {
            text: format!("Pay {credits} credits to give {tags} more tags?"),
            fields: json!({"key":"Pay {0} credits to {1}?","args":{"0":credits,"1":msg(&format!("give {tags} more tags")).fields}}),
        },
        OptionalTrashTrojan => msg("Trash an installed Runner card"),
        OptionalRecover => msg("Return a card from Archives to HQ?"),
        ToHq(trace7_cards::orders::Search::Many { reveal, .. }) => {
            pending::pick_group(g, v, if reveal { "Add" } else { "To HQ" });
            msg(if reveal {
                "Add to HQ"
            } else {
                "Add a card to HQ"
            })
        }
        ToHq(search) => msg(match search {
            trace7_cards::orders::Search::OptionalArchives => "Return an Archives card to HQ",
            trace7_cards::orders::Search::Recover => "Return a card to HQ",
            trace7_cards::orders::Search::Reveal => "Search for a card to reveal",
            trace7_cards::orders::Search::Any | trace7_cards::orders::Search::Unrestricted => {
                "Add to HQ"
            }
            _ => "Add a card to HQ",
        }),
        TrashFromHand => msg("Trash from HQ"),
        DiscardAny => {
            if let Some(n) = source.and_then(|p| {
                trace7_cards::effects(p.id, trace7_cards::Event::Scored).find_map(|effect| {
                    if let Effect::Corp(Recycle(n)) = effect {
                        Some(n)
                    } else {
                        None
                    }
                })
            }) {
                let next = number(
                    "Next, shuffle up to {0} cards from Archives into R&D, including cards you trash now.",
                    n,
                );
                v["pickHint"] = next.text.into();
                v["pickHintMessage"] = next.fields;
            }
            pending::pick_group(g, v, "Trash");
            msg("Trash any number of cards from HQ")
        }
        ShuffleFromHand(n) => {
            pending::pick_group(g, v, "Shuffle");
            number(
                "Shuffle {0} from HQ into R&D",
                usize::from(n).min(g.corp.hand.len()) as i64,
            )
        }
        ReturnToGrip(_) => {
            pending::pick_group(g, v, "Return");
            msg("Return an installed card to the grip")
        }
        ShuffleUpToFromHand(_) | RedrawFromHand => {
            if effect == ShuffleUpToFromHand(None) {
                hint("You can choose cards you just drew, too.");
            }
            pending::pick_group(g, v, "Shuffle");
            number(
                "Shuffle up to {0} from HQ into R&D",
                crate::corp_extra::group_limit(g, effect).unwrap_or_default() as i64,
            )
        }
        OptionalAgendaCounter => msg("Agenda counter"),
        Forfeit { count, .. } => {
            if count > 1 {
                pending::pick_group(g, v, "Forfeit");
            }
            msg("Forfeit an agenda")
        }
        RepeatScore { .. } => msg("Choose an agenda"),
        TrashResources { count, .. } => {
            if count > 1 {
                pending::pick_group(g, v, "Trash");
            }
            msg("Trash a resource")
        }
        Recycle(n) => {
            pending::pick_group(g, v, "Shuffle");
            number(
                "Shuffle up to {0} from Archives into R&D",
                usize::from(n).min(g.corp.discard.len()) as i64,
            )
        }
        BottomFromArchives(limit) => {
            if limit > 1 {
                pending::pick_group(g, v, "Bottom of R&D");
            }
            msg("Bottom of R&D")
        }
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
    use crate::corp_extra::orders::{Choice, amount};
    use trace7_cards::orders::Scored;
    match choice {
        Choice::Predict(kind) => encounter::mode(msg(kind.name()), kind.name()),
        Choice::MoveTo(site) => {
            let mut row = encounter::mode(server(site), site);
            row["pickPurpose"] = "moveUpgrade".into();
            row
        }
        Choice::Amount(n) => {
            let Some((printed, budget)) = g.prompt.and_then(|q| amount(g, q.source)) else {
                return Value::Null;
            };
            let quote = (printed.quote)(budget, *n);
            let label = match quote.label {
                Some(text) => Message::from_text(text, None),
                None => Message {
                    text: n.to_string(),
                    fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
                },
            };
            let mut row = label.action("choice");
            if printed.numeric {
                row["mode"] = (*n).into();
            }
            if !printed.purpose.is_empty() {
                row["pickPurpose"] = printed.purpose.into();
            }
            let mut agendas = g.runner.scored.iter().filter_map(|p| {
                let printed = p.id.card().points?;
                Some(Scored {
                    printed,
                    value: p.score_points(Side::Runner)?,
                })
            });
            let preferred = *n == (printed.preferred)(budget, &mut agendas);
            // Short unpriced menus use direct buttons (engine/amounts.ts).
            if let Some(pay) = quote.pay {
                row["amountOffer"] = json!({"value":n,"preferred":preferred,"pay":pay});
            } else if preferred && (printed.limit)(budget) >= 4 {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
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
        AdvanceLocal => match rule() {
            Some(trace7_cards::orders::Rule::AdvanceLocal { prompt, .. }) => msg(prompt),
            _ => msg("Choose a card"),
        },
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
        PlaceOn {
            target: trace7_cards::orders::Placement::AdvanceableIce,
            ..
        } => msg("Advance ice"),
        PlaceOn {
            target: trace7_cards::orders::Placement::PreviouslyInstalled,
            count: 1,
        } => msg("Place 1 advancement counter"),
        PlaceOn { count, .. } => number("Place {0} advancement counters", count),
        InstallFrom(_) | Recover(_) => install_prompt(source),
        DestinationFor { .. } => msg("Choose a server"),
        DerezWithSource => nested("Derez {0} and another card?", name()),
        ChooseAmount => source
            .and_then(|p| crate::corp_extra::orders::amount(g, p.uid))
            .and_then(|(a, budget)| (a.prompt)(budget))
            .map_or_else(name, |text| Message::from_text(text, source.map(|p| p.id))),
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
        AfterInstall { .. } => name(),
    }
}
