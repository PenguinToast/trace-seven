//! Actor-only questions for Corp effects, including private search hints.
use super::*;
mod modes;
use trace7_cards::{CorpEffect, Dividend};

pub(super) fn prompt(
    g: &Game,
    v: &mut Value,
    effect: CorpEffect,
    source: Option<&Piece>,
) -> Message {
    use CorpEffect::*;
    use Dividend::*;
    if let Orders(trace7_cards::Orders::Modes(progress)) = effect
        && let Some(source) = source
    {
        return modes::prompt(g, v, source, progress);
    }
    let mut hint = |key: &str| {
        v["pickHint"] = key.into();
        v["pickHintMessage"] = msg(key).fields;
    };
    use trace7_cards::Selection::*;
    match effect {
        Orders(orders) => instruction(g, source, orders, hint),
        SelectCards(InstallInOtherRemote(_)) => source.map_or_else(
            || msg("Install a card"),
            |p| msg(crate::corp_extra::orders::install::terms(g, p.uid).prompt),
        ),
        SelectCards(TrashRunnerUpTo(max)) => {
            number("Trash a Runner card costing {0}₡ or less", max)
        }
        SelectCards(TrashOrReveal) => {
            let hand = !g.corp.hand.is_empty();
            let hidden = g.corp.discard.iter().any(|p| !p.faceup);
            if let Some(trace7_cards::orders::Rule::TrashOrReveal {
                trash_hint,
                reveal_hint,
                ..
            }) = source.and_then(|p| definition(p.id)?.order_rule)
            {
                let detail = if hand && hidden {
                    msg(trash_hint).join(" ", msg(reveal_hint))
                } else if hand {
                    msg(trash_hint)
                } else {
                    msg(reveal_hint)
                };
                v["pickHint"] = detail.text.into();
                v["pickHintMessage"] = detail.fields;
            }
            msg(if hand && hidden {
                "Choose 1 card in HQ or Archives"
            } else {
                "Choose 1 card"
            })
        }
        SelectCards(PayTrash) => source
            .and_then(|p| {
                let (_, prompt) = definition(p.id)?.steal_trash?;
                Some(if prompt.contains("{0}") {
                    nested(prompt, printed(p.id))
                } else {
                    msg(prompt)
                })
            })
            .unwrap_or_else(|| msg("Trash")),
        SelectCards(TagToPreventTrash) => nested(
            "Take a tag to prevent trashing {0}?",
            source.map_or_else(|| msg("this card"), |p| printed(p.id)),
        ),
        SelectCards(Installed { .. }) => {
            let Some(target) = source.and_then(|p| definition(p.id)?.target()) else {
                return msg("Choose a card");
            };
            if let Some(trace7_cards::orders::Rule::TargetThenInstall { hint: next, .. }) =
                source.and_then(|p| definition(p.id)?.order_rule)
            {
                hint(next);
            }
            if matches!(
                target.destination,
                trace7_cards::selection::Destination::MatchTrashCost
            ) {
                hint(
                    "Then trash a Runner card. Its printed install cost can’t exceed your card’s printed rez cost.",
                );
            }
            let prompt = match target.destination {
                trace7_cards::selection::Destination::PayToAdvance(cost) => {
                    number(target.prompt, cost)
                }
                trace7_cards::selection::Destination::Advance(amount) => {
                    number(target.prompt, amount(source.map_or(0, |p| p.advancement)))
                }
                _ => msg(target.prompt),
            };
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
        SelectCards(RecycleAgendas { .. }) => msg("Reveal an agenda to shuffle into R&D"),
        SelectCards(SearchSubtype(index)) => {
            let subtype = source
                .and_then(|p| crate::corp_extra::selection::search_subtype(g, p.uid, index))
                .unwrap_or_default();
            nested("Search R&D for a {0}", msg(subtype))
        }
        SelectCards(TrashKinds { kind, .. }) => nested("Trash an installed {0}", msg(kind.name())),
        SelectCards(TrashFromHq) => match source.and_then(|p| definition(p.id)?.order_rule) {
            Some(trace7_cards::orders::Rule::TrashFromHq { prompt, .. }) => msg(prompt),
            _ => msg("Trash from HQ"),
        },
        SelectCards(OfferFaceup) => source.map_or_else(
            || msg("Install faceup?"),
            |p| nested("Install {0} faceup?", printed(p.id)),
        ),
        SelectCards(FilterRd(_)) => msg("Trash 1 and add the rest to HQ"),
        SelectCards(AdvanceRoot) => msg("Advance a card in this root"),
        SelectCards(AdvanceProtectingIce) => msg("Advance protecting ice"),
        SelectCards(OfferFirstAdvancement) => msg("Place a first advancement counter?"),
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
        ToHq(trace7_cards::orders::Search::UpTo(_)) => {
            pending::pick_group(g, v, "Add to HQ");
            msg("Add to HQ")
        }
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
        TrashFromHand if source.is_some_and(|p| p.id.card().side == Side::Runner) => {
            msg("Choose cards to trash")
        }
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
        TrashRig { .. } => {
            pending::pick_group(g, v, "Trash");
            msg("Trash one installed card")
        }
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
        AdvanceIce(1) => msg("Place an advancement on ice"),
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
        Choice::Mode(index) => modes::choice(g, *index),
        Choice::Done => modes::done(g),
        Choice::Gain(n) => {
            let effect = number("Gain {0}₡", *n);
            let terms = json!({"effect":effect.fields,"creditGain":true});
            let mut row = encounter::mode(effect, "gain");
            row["terms"] = terms;
            row
        }
        Choice::Different => {
            let effect = msg("Take a different action");
            let detail = nested("Costs {0} less", number("{0}[click]", 1));
            let mut row = encounter::mode(
                Message {
                    text: format!("{} · {}", effect.text, detail.text),
                    fields: json!({"key":"{effect} · {detail}","args":{"effect":effect.fields,"detail":detail.fields}}),
                },
                "action",
            );
            row["terms"] = json!({"effect":effect.fields,"detail":detail.fields});
            row
        }
        Choice::Decline => encounter::mode(msg("Decline"), "decline"),
        Choice::Server(central) => {
            let index = usize::from(crate::corp_extra::orders::central_face(*central) - 1);
            let Some(face) = g.corp.identity.id.card().faces.get(index) else {
                return Value::Null;
            };
            let effect = message::title(&face.title);
            let detail = server(central.id());
            let terms = json!({"effect":effect.fields,"detail":detail.fields});
            let mut row = effect.join(" · ", detail).action("choice");
            row["mode"] = central.id().into();
            row["terms"] = terms;
            row
        }
        Choice::Revealed(uid) => {
            let Some(p) = g.runner.hand.iter().find(|p| p.uid == *uid) else {
                return Value::Null;
            };
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row
        }
        Choice::Type(kind) => msg(&format!("{kind:?}")).action("choice"),
        Choice::Predict(kind) => encounter::mode(msg(kind.name()), kind.name()),
        Choice::Restrict(class) => msg(class.subtype().unwrap_or("Ice")).action("choice"),
        Choice::Shuffle => {
            let mut row = msg("Shuffle only").action("choice");
            row["mode"] = "shuffle".into();
            row
        }
        Choice::SearchPile(zone) => {
            use trace7_cards::Origin;
            let (name, mode) = match zone {
                Some(Origin::Hand) => ("HQ", "hq"),
                Some(Origin::Deck) => ("R&D", "rd"),
                Some(Origin::Archives) => ("Archives", "archives"),
                None => ("Skip search", "decline"),
                _ => return Value::Null,
            };
            let mut row = encounter::mode(msg(name), mode);
            row["pickPurpose"] = "targetServer".into();
            row
        }
        Choice::HandOrBottom(bottom) => {
            let in_hq = g
                .prompt
                .is_some_and(|q| g.corp.hand.iter().any(|p| p.uid == q.source));
            let (name, mode) = if *bottom {
                ("Bottom of R&D", "bottom")
            } else if in_hq {
                ("Keep in HQ", "hq")
            } else {
                ("Add to HQ", "hq")
            };
            let mut row = msg(name).action("choice");
            row["mode"] = mode.into();
            row
        }
        Choice::MoveTo(site) => {
            let mut row = encounter::mode(server(site), site);
            row["pickPurpose"] = "moveUpgrade".into();
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::PlaceCounters(..)))
                )
            }) =>
        {
            let mut row = Message {
                text: n.to_string(),
                fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
            }
            .action("choice");
            row["mode"] = (*n).into();
            row
        }
        Choice::Amount(n) => {
            if let Some(Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::DivideDiscount {
                total,
                full,
            }))) = g.prompt.map(|q| q.effect)
            {
                let mut row = Message::from_text(
                    trace7_cards::ability::Text::Numbers(
                        "{0} off install · {1} off rez",
                        (*n).into(),
                        (total - *n).into(),
                    ),
                    None,
                )
                .action("choice");
                row["mode"] = (*n).into();
                if *n == total.min(full) && total - (full - g.corp.credits).max(0) >= 4 {
                    row["amountOffer"] = json!({"value": n, "preferred": true});
                }
                return row;
            }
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
            } else if !printed.purpose.is_empty() {
                // Named choices carry the string answer (including "0").
                row["mode"] = n.to_string().into();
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
            if budget.run_fee_per_power > 0 && quote.pay.is_some() {
                let credits = format!("{n}₡");
                row["labelMessage"] = json!({"key":"{0}","args":{"0":credits}});
                row["label"] = credits.into();
                if (printed.limit)(budget) >= 4 {
                    let fee = budget
                        .run_fee
                        .saturating_add(budget.run_fee_per_power.saturating_mul(*n));
                    let detail = msg("Run cost").join(" ", number("+{0}₡", fee));
                    let preview = number("Pay {0}₡", *n).join(" · ", detail);
                    row["amountOffer"] =
                        json!({"value":n,"preferred":preferred,"preview":preview.fields});
                }
            } else if let Some(pay) = quote.pay {
                row["amountOffer"] = json!({"value":n,"preferred":preferred,"pay":pay});
            } else if preferred && (printed.limit)(budget) >= 4 {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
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
        Modes(_) => msg("Choose one effect"),
        ShuffleOneFromHq => msg("Choose 1 card in HQ to shuffle into R&D"),
        BlockBreaks => msg("Choose ice subtypes"),
        Move { .. } => nested("Move {0}?", name()),
        MoveUpgrade => msg("Move to which root?"),
        ChooseUpgrade => {
            hint("Choose its new server next. The upgrade stays rezzed.");
            msg("Choose an upgrade to move")
        }
        ChooseCentral => msg("Which central server will you search for an agenda?"),
        RevealAgenda(_) => {
            hint("Then choose HQ or the bottom of R&D.");
            msg("Reveal an agenda")
        }
        PlaceRevealed => msg("Where should the revealed agenda go?"),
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
        PlaceOn { count: 1, .. }
            if matches!(
                rule(),
                Some(trace7_cards::orders::Rule::TrashOrReveal { .. })
            ) =>
        {
            msg("Place 1 advancement")
        }
        PlaceOn { count: 1, .. } => number("Place {0} advancement counter", 1),
        PlaceOn { count, .. } => number("Place {0} advancement counters", count),
        InstallFrom(origin) | InstallSeveral { origin, .. } => {
            let Some(p) = source else {
                return msg("Install a card");
            };
            let spec = crate::corp_extra::orders::install::terms(g, p.uid);
            if let Some(text) = spec.hint.and_then(|format| {
                format(trace7_cards::orders::Installed {
                    tags: g.runner.tags,
                })
            }) {
                hint(text);
            } else if let Some(note) = spec.empty_hint
                && origin == trace7_cards::Origin::Search
                && !crate::corp_extra::orders::install::can_search(g, spec)
            {
                hint(note);
            }
            msg(spec.prompt)
        }
        Recover(_) => source.map_or_else(
            || msg("Install a card"),
            |p| msg(crate::corp_extra::orders::install::terms(g, p.uid).prompt),
        ),
        DivideDiscount { .. } => msg("Divide the install and rez discount"),
        ConfirmAdditionalRez(_) | DiscountedRez(_) => msg("Pay the additional rez cost?"),
        DestinationFor { source: by } => {
            if let Some(label) = crate::corp_extra::orders::install::terms(g, by).destination {
                msg(label)
            } else {
                nested("Where should {0} be installed?", name())
            }
        }
        KeepHidden => msg("Keep one card hidden"),
        OfferRez => msg("Rez"),
        AdvanceForTag { target } => nested(
            "Remove 1 tag to place 1 advancement counter on {0}?",
            g.piece(target)
                .map_or_else(|| msg("this card"), |p| printed(p.id)),
        ),
        DerezWithSource => nested("Derez {0} and another card?", name()),
        AddAgenda(_) => msg("Add an agenda to your score area"),
        PlaceCounters(counter, _) => match counter {
            trace7_cards::orders::Counter::Advancement => msg("Advancement counters"),
            trace7_cards::orders::Counter::Power => msg("Power counters"),
        },
        ChooseAmount => source
            .and_then(|p| crate::corp_extra::orders::amount(g, p.uid))
            .and_then(|(a, budget)| (a.prompt)(budget))
            .map_or_else(name, |text| Message::from_text(text, source.map(|p| p.id))),
        ReturnResource => msg("Return a resource to the top of the stack"),
        DistinctReward { actions, .. } => number("After {0} different actions", actions),
        SecretCentral => match rule() {
            Some(trace7_cards::orders::Rule::SecretCentral { prompt, .. }) => msg(prompt),
            _ => msg("Choose a server"),
        },
        TrashTopToRecover => nested(
            "Trash {0} from R&D?",
            g.corp
                .deck
                .first()
                .map_or_else(|| msg("this card"), |p| printed(p.id)),
        ),
        RevealCentral => msg("Choose a server"),
        TrashRevealedType => msg("Trash a revealed card"),
        ChooseCardType if g.pool_version < 6 => msg("Choose a Runner card type"),
        ChooseCardType => msg("Choose a card type"),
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
