//! Actor-only questions for Corp effects, including private search hints.
use super::*;
mod modes;
mod split;
use trace7_cards::{CorpEffect, Dividend};

pub(super) fn prompt(
    g: &Game,
    v: &mut DecisionView,
    effect: CorpEffect,
    source: Option<&Piece>,
) -> Message {
    use CorpEffect::*;
    use Dividend::*;
    if effect == Orders(trace7_cards::Orders::ShuffleHandPick) {
        v.selection.progress = json!({"picked":[],"limit":1});
        v.selection.group = json!({"commitMessage":msg("Shuffle").fields,"distinct":false});
    }
    if let Orders(trace7_cards::Orders::Modes(progress)) = effect
        && let Some(source) = source
    {
        return modes::prompt(g, v, source, progress);
    }
    let mut hint = |key: &str| {
        v.selection.hint = Some(msg(key));
    };
    use trace7_cards::Selection::*;
    match effect {
        Orders(orders) => instruction(g, source, orders, |m| {
            v.selection.hint = Some(m);
        }),
        SelectCards(InstallInOtherRemote(_)) => source.map_or_else(
            || msg("Install a card"),
            |p| msg(crate::corp_extra::orders::install::terms(g, p.uid).prompt),
        ),
        SelectCards(TrashInstalledRunner) => msg("Trash an installed Runner card"),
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
                v.selection.hint = Some(detail);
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
        SelectCards(PenaltyFor(..)) => g
            .prompt
            .and_then(|q| g.piece(q.source))
            .map_or_else(|| msg("Choose one effect"), |p| printed(p.id)),
        SelectCards(TrashEquipment(_)) => msg("Trash"),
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
                trace7_cards::selection::Destination::AdvanceAndLock(count) => {
                    number(target.prompt, count)
                }
                trace7_cards::selection::Destination::SpendAdvancementFor(amount) => {
                    number(target.prompt, amount)
                }
                trace7_cards::selection::Destination::TrashForQuoted(amount) => {
                    number(target.prompt, amount)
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
        SelectCards(SwapScored(None)) => msg("Choose an agenda"),
        SelectCards(SwapScored(Some(uid))) => g
            .piece(uid)
            .map_or_else(|| msg("Swap"), |p| nested("Swap with {0}", printed(p.id))),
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
                        v.selection.hint = Some(Message {
                            fields: json!({"key":rule.incoming_hint,
                            "args":{"0":card.fields,"1":site.fields,"2":slot.fields}}),
                        });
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
                        fields: json!({"key":after.prompt,"args":{"0":slot.fields,"1":site.fields}}),
                    }
                }
                _ => unreachable!(),
            }
        }
        SelectCards(RecycleAgendas { .. }) => msg("Reveal an agenda to shuffle into R&D"),
        SelectCards(SearchMatching | SearchToHq | SearchToTop) => {
            match source.and_then(|p| definition(p.id)?.order_rule) {
                Some(trace7_cards::orders::Rule::FindAndReveal { prompt, .. }) => msg(prompt),
                _ => msg("Reveal a card"),
            }
        }
        SelectCards(SearchSubtype(index)) => {
            let subtype = source
                .and_then(|p| crate::corp_extra::selection::search_subtype(g, p.uid, index))
                .unwrap_or_default();
            nested("Search R&D for a {0}", msg(subtype))
        }
        SelectCards(TrashKinds { kind, .. }) => nested("Trash an installed {0}", msg(kind.name())),
        SelectCards(TrashFromHq) => match source.and_then(|p| definition(p.id)?.order_rule) {
            Some(trace7_cards::orders::Rule::TrashFromHq { prompt, .. }) => {
                Message::from_text(*prompt, source.map(|p| p.id))
            }
            _ => msg("Trash from HQ"),
        },
        SelectCards(OfferFaceup) => source.map_or_else(
            || msg("Install faceup?"),
            |p| nested("Install {0} faceup?", printed(p.id)),
        ),
        SelectCards(FilterRd(_)) => msg("Trash 1 and add the rest to HQ"),
        SelectCards(ChooseTransferDestination) => {
            match source.and_then(|p| definition(p.id)?.order_rule) {
                Some(trace7_cards::orders::Rule::Transfer { destination, .. }) => msg(destination),
                _ => msg("Advancement counters"),
            }
        }
        SelectCards(Transfer { from, to }) => {
            let Some(trace7_cards::orders::Rule::Transfer {
                origin,
                destination,
                amount_limit,
                ..
            }) = source.and_then(|p| definition(p.id)?.order_rule)
            else {
                return msg("Advancement counters");
            };
            msg(match (from, to) {
                (None, _) => origin,
                (Some(_), None) => destination,
                (Some(_), Some(_)) => {
                    amount_limit.map_or("Advancement counters", |(_, prompt)| prompt)
                }
            })
        }
        SelectCards(OfferAdvancement) => msg("Place 1 advancement?"),
        SelectCards(SpendAgenda) => msg("Spend 1 agenda counter"),
        SelectCards(RevealAndProtect) => msg("Choose an agenda"),
        SelectCards(RecycleAgendaForPoints) => msg("Reveal"),
        SelectCards(ScoreMatchingPower) => msg("Score"),
        SelectCards(EncounterLocalIce) => {
            hint("Choose rezzed ice protecting this server. The Runner encounters it immediately.");
            source.map_or_else(
                || msg("Encounter"),
                |p| nested("Trash {0} to force an encounter?", printed(p.id)),
            )
        }
        SelectCards(DamageOrPoints { .. } | JackOutOrCore(_)) => msg("Choose one effect"),
        SelectCards(ShuffleExcept { .. } | OutsideRdAmount) => unreachable!("atomic payment"),
        SelectCards(DiscountedIce { .. }) => msg("Rez"),
        SelectCards(ForfeitForRez { .. }) => msg("Forfeit an agenda"),
        SelectCards(InterruptRez) => {
            source.map_or_else(|| msg("Rez"), |p| nested("Rez {0}", printed(p.id)))
        }
        SelectCards(ExposureCost(_)) => g
            .exposure_target()
            .and_then(|uid| g.piece(uid))
            .map_or_else(
                || msg("Prevent"),
                |p| nested("Prevent exposure of {0}?", printed(p.id)),
            ),
        SelectCards(WakeIce(_) | EncounterHosted(_)) => msg("Choose ice"),
        SelectCards(ProtectBreak) => msg("Prevent"),
        SelectCards(PaidTransaction) => msg("Play a transaction from Archives?"),
        SelectCards(AwardAdvancement { total, remaining }) => {
            if total == 1 {
                msg("Place 1 advancement counter?")
            } else {
                hint("You can choose the same card for both counters.");
                number("Place advancement counter {0} of 2?", total - remaining + 1)
            }
        }
        SelectCards(ArchiveOperation) => msg("Choose a card to play."),
        SelectCards(GrantedPlay) => msg("Play an operation?"),
        SelectCards(Alliance) => msg("Search R&D?"),
        SelectCards(ProtectCopies(_)) => {
            let detail =
                msg("The Runner can’t steal or trash copies of this card for the rest of the run.");
            v.selection.hint = Some(detail);
            msg("Reveal 1 card from HQ")
        }
        SelectCards(TrashProgramToExit) => msg("Trash a program"),
        SelectCards(DestroyServer | TraceDestroyed(_)) => unreachable!("Direct trace instructions"),
        SelectCards(SwapRoot(_)) => msg("Swap"),
        SelectCards(OfferRootSwap) => source.map_or_else(|| msg("Swap"), |p| printed(p.id)),
        SelectCards(OfferExit { .. }) => msg("Jack out"),
        SelectCards(SwapOnAccess) => msg("Choose a replacement from HQ"),
        SelectCards(AccessReplacement(_)) => msg("Access 1 additional card this breach?"),
        SelectCards(ReplaceOnApproach) => {
            hint("The Runner may jack out");
            msg("Choose a replacement from HQ")
        }
        SelectCards(PreserveAdvancement { target: None, .. }) => msg("Place advancement counters"),
        SelectCards(PreserveAdvancement {
            target: Some(_), ..
        }) => msg("Advancement counters"),
        SelectCards(PreventNetForCredits(n)) => {
            let key = "Prevent {0} to gain {1}₡ and add {2} power counter?";
            Message {
                fields: json!({"key":key,"args":{"0":1,"1":n,"2":1}}),
            }
        }
        SelectCards(ReplaceNetWithCore(_)) => msg("Pay 2₡ to do 1 core damage?"),
        SelectCards(OfferRun(None)) => msg("Choose a server"),
        SelectCards(OfferRun(Some(central))) => nested("Run {0}", server(central.id())),
        SelectCards(CopyRunnerScored) => msg("Choose an agenda"),
        SelectCards(RezToFire) => msg("Rez a piece of ice for free"),
        SelectCards(OptionalFireIce) => msg("Resolve one subroutine?"),
        SelectCards(ChooseFiringIce) => msg("Choose ice"),
        SelectCards(RevealArchivedIce) => {
            let hint =
                msg("Choose one of its subroutines to resolve next. The ice stays in Archives.");
            v.selection.hint = Some(hint);
            msg("Turn ice faceup in Archives?")
        }
        SelectCards(FireIce) => msg("Choose a subroutine to resolve now"),
        SelectCards(FireAndTrash(uid)) => g.piece(uid).map_or_else(
            || msg("Choose a subroutine to resolve now"),
            |p| {
                nested(
                    "Choose a subroutine. You may then trash {0} to resolve it now.",
                    printed(p.id),
                )
            },
        ),
        SelectCards(ConfirmFire { ice, row, .. }) => {
            let card = g.piece(ice).map_or_else(|| msg("Ice"), |p| printed(p.id));
            Message {
                fields: json!({"key":"Trash {0} to resolve #{1} now?", "args":{"0":card.fields,"1":row+1}}),
            }
        }
        SelectCards(UninstallBreaker) => {
            source.map_or_else(|| msg("Trash"), |p| nested("Trash {0}", printed(p.id)))
        }
        SelectCards(BottomUsedBreaker) => msg("Move"),
        SelectCards(PeekForSwap(_)) => msg("Top of R&D"),
        SelectCards(SwapWithRd { chosen: None, .. }) => msg("Swap"),
        SelectCards(SwapWithRd {
            chosen: Some(uid), ..
        }) => g
            .piece(uid)
            .map_or_else(|| msg("Swap"), |p| nested("Swap with {0}", printed(p.id))),
        SelectCards(BoostIce { .. }) => msg("Choose ice"),
        SelectCards(PayToBoostIce(_)) => msg("spend how many credits?"),
        SelectCards(HostAndRez(_)) => msg("Install and rez"),
        SelectCards(OptionalRez { uid, .. } | RezHosted { uid, .. }) => g
            .piece(uid)
            .map_or_else(|| msg("Rez"), |p| nested("Rez {0}", printed(p.id))),
        SelectCards(ExchangeIce(None)) => msg("Swap"),
        SelectCards(ExchangeIce(Some(_))) => msg("Swap with which ice?"),
        SelectCards(ScoreByAdvancement) => msg("Score an agenda."),
        SelectCards(ReturnForInstall) => msg("To HQ"),
        SelectCards(ReturnInstalled) => msg("Return a card to HQ"),
        SelectCards(OfferPaidRootAdvancement(cost)) => Message {
            fields: json!({"key":"Pay {0} credits to {1}?","args":{"0":cost,"1":msg("Place 1 advancement counter").fields}}),
        },
        SelectCards(InstallDrawn(uid) | InstallDrawnIce { uid, .. }) => g
            .piece(uid)
            .map_or_else(|| msg("Install"), |p| nested("Install {0}?", printed(p.id))),
        SelectCards(SwapDrawn(uid)) => g
            .piece(uid)
            .map_or_else(|| msg("Swap"), |p| nested("Swap with {0}", printed(p.id))),
        SelectCards(RevealGrip) => number("Reveal the grip and trash {0} card?", 1),
        SelectCards(TrashRevealedGrip) => number("Trash {0} card", 1),
        SelectCards(SwapHere(uid)) => g
            .piece(uid)
            .map_or_else(|| msg("Swap"), |p| nested("Swap with {0}", printed(p.id))),
        SelectCards(TrashToRepeat(_)) => source.map_or_else(|| msg("Approach"), |p| printed(p.id)),
        SelectCards(DerezToBoost { ice, amount }) => g.piece(ice).map_or_else(
            || msg("Derez"),
            |p| {
                nested(
                    &format!("Derez another ice to give {{0}} +{amount} strength for this run?"),
                    printed(p.id),
                )
            },
        ),
        SelectCards(RevealCopyToEncounter(uid)) => g.piece(uid).map_or_else(
            || msg("Reveal"),
            |p| nested("Reveal and trash {0}", printed(p.id)),
        ),
        SelectCards(MoveToRezzedIce(_)) => msg("Move advancement counters"),
        SelectCards(ChooseRez(_)) => msg("Rez"),
        SelectCards(trace7_cards::Selection::InstallFromArchives) => msg("Install"),
        SelectCards(ReturnFromArchives) => msg("Add to HQ"),
        SelectCards(TraceForRequirement(_)) => msg("Trace"),
        SelectCards(BottomAgenda { .. }) => msg("Bottom of R&D"),
        SelectCards(DerezCopies(_)) => msg("Derez a card"),
        SelectCards(RevealToHq(_)) => msg("To HQ"),
        SelectCards(OrderTop(_)) => msg("Top of R&D"),
        SelectCards(AdvanceRoot) => msg("Advance a card in this root"),
        SelectCards(AdvanceProtectingIce) => msg("Advance protecting ice"),
        SelectCards(OfferFirstAdvancement) => msg("Place a first advancement counter?"),
        SelectCards(TopOfDeck | PutOnTop) => msg("Put on top of R&D"),
        SelectCards(ReturnTop) => msg("Top of R&D"),
        SelectCards(BottomHq | BottomDrawn) => msg("Bottom of R&D"),
        TrashResourceOrLose(_) => msg("Trash a resource"),
        OptionalTrashResource => msg("Trash a resource?"),
        DerezToLockBioroids => msg("Derez a card to prevent bioroid click breaks"),
        DerezOtherIceForCredits(_) => msg("Derez to gain 1 credit"),
        OptionalDerez => msg("Derez a card"),
        OptionalTagForCredits { credits, tags, .. } => Message {
            fields: json!({"key":"Pay {0} credits to {1}?","args":{"0":credits,"1":msg(&format!("give {tags} more tags")).fields}}),
        },
        OptionalTrashTrojan => msg("Trash an installed Runner card"),
        OptionalRecover => msg("Return a card from Archives to HQ?"),
        ToHq(trace7_cards::orders::Search::AgendaOrOperation(minimum)) => {
            hint(if g.corp.points.max(g.runner.points) >= minimum {
                "Add it to HQ. Then you may play or install any eligible card from HQ."
            } else {
                "Add it to HQ and shuffle R&D."
            });
            msg("Reveal an agenda or operation from R&D")
        }
        ToHq(trace7_cards::orders::Search::RevealAgenda) => {
            let details = nested("Reveal one and add it to {0}.", msg("HQ"));
            v.selection.hint = Some(details);
            msg("Search for a card to reveal")
        }
        ToHq(trace7_cards::orders::Search::Product) => msg("Search R&D?"),
        ToHq(trace7_cards::orders::Search::Copies { first, .. }) => {
            if first.is_some() {
                pending::pick_group(g, v, "Reveal");
                msg("Search for a card to reveal")
            } else {
                pending::pick_group(g, v, "To HQ");
                msg("Add a card to HQ")
            }
        }
        ToHq(trace7_cards::orders::Search::Sysops(_)) => {
            pending::pick_group(g, v, "Reveal");
            v.selection.group["distinct"] = true.into();
            msg("Search for a card to reveal")
        }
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
            trace7_cards::orders::Search::RevealMatchingArchives => {
                "Add 1 card from Archives to HQ"
            }
            trace7_cards::orders::Search::OptionalArchives => "Return an Archives card to HQ",
            trace7_cards::orders::Search::Recover
            | trace7_cards::orders::Search::RecoverOperation => "Return a card to HQ",
            trace7_cards::orders::Search::RevealIce => "Reveal ice and add it to HQ",
            trace7_cards::orders::Search::Reveal => "Search for a card to reveal",
            trace7_cards::orders::Search::Any | trace7_cards::orders::Search::Unrestricted => {
                "Add to HQ"
            }
            _ => "Add a card to HQ",
        }),
        TrashFromHand if source.is_some_and(|p| p.id.card().side == Side::Runner) => {
            msg("Choose cards to trash")
        }
        Batch(batch) => {
            use trace7_cards::orders::Batch::*;
            pending::pick_group(g, v, batch.verb());
            if let RecycleForDraw(n) = batch
                && let Some(p) = source
            {
                let key = "Then draw {0} and remove {1} from the game.";
                let name = printed(p.id);
                v.selection.hint = Some(Message {
                    fields: json!({"key":key,"args":{"0":n,"1":name.fields}}),
                });
            }
            match batch {
                TrashForTags => {
                    let m = msg("Give the Runner 1 tag for each card trashed.");
                    v.selection.hint = Some(m);
                    msg("Choose rezzed cards to trash")
                }
                OrderIce { .. } => {
                    let m = msg("Order ice from innermost to outermost.");
                    v.selection.hint = Some(m);
                    number(
                        "Which card goes in position {0}?",
                        g.selected.len() as i32 + 1,
                    )
                }
                OrderTop(_) => msg("Top of R&D"),
                DerezForDiscount(_) => msg("Derez"),
                RunnerTrashKind(_) => msg("Trash"),
                CycleHq(n) => {
                    let m = msg(
                        "Then shuffle that many cards from Archives into R&D and draw that many.",
                    );
                    v.selection.hint = Some(m);
                    number("Trash up to {0} cards from HQ", n)
                }
                TrashAndConceal => {
                    let m = msg(
                        "All of Archives turns facedown. Then you may install a card from there with 2 advancement counters.",
                    );
                    v.selection.hint = Some(m);
                    msg("Trash any number of cards from HQ")
                }
                DerezIceForCost(_) => {
                    let hint = msg("Gain the printed rez cost of each in credits.");
                    v.selection.hint = Some(hint);
                    msg("Choose 2 pieces of ice to derez")
                }
                Advance {
                    single_prompt: true,
                    ..
                } => msg("Add an advancement counter"),
                Advance { .. } => msg("Place 1 advancement on each of up to 2 cards"),
                TrashHq { max: Some(n), .. } => number("Trash up to {0} cards from HQ", n),
                TrashInstalledKind {
                    kind: trace7_catalog::Kind::Program,
                    ..
                } => msg("Trash a program"),
                RevealTrashHq(_) => {
                    if let Some(p) = source {
                        let hint = nested("This pays the extra cost to rez {0}.", printed(p.id));
                        v.selection.hint = Some(hint);
                    }
                    msg("Reveal and trash 3 cards from HQ")
                }
                ConcealForRecycle(n) => {
                    let hint = msg(
                        "Next, shuffle up to 2 facedown cards from Archives into R&D. Each agenda revealed lets you place 1 advancement counter.",
                    );
                    v.selection.hint = Some(hint);
                    number("Trash up to {0} cards from HQ", n)
                }
                RevealForAdvance(_) => {
                    let hint = msg(
                        "Shuffle them into R&D. For each agenda you reveal, you may place 1 advancement counter.",
                    );
                    v.selection.hint = Some(hint);
                    msg("Reveal up to 2 facedown cards from Archives")
                }
                ExchangeHand(_) => msg("HQ"),
                ExchangeArchives(_) => msg("Archives"),
                ShuffleRig(_) => msg("Shuffle into stack"),
                RecoverFacedown(_) => msg("To HQ"),
                NominatePair => msg("Choose a card"),
                RecoverFromArchives(_) => msg("Add to HQ"),
                ShuffleHand(_) => msg("Shuffle into R&D"),
                ConvertIce { .. } => msg("Trash ice"),
                RevealAgendas { .. } => msg("Reveal"),
                RecycleAgendas(_) => msg("Shuffle into R&D"),
                RecycleForDraw(n) | RecycleArchives(n) => number(
                    "Shuffle {0} from Archives into R&D",
                    g.corp.discard.len().min(n.into()) as i64,
                ),
                _ => msg(batch.verb()),
            }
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
                v.selection.hint = Some(next);
            }
            pending::pick_group(g, v, "Trash");
            msg("Trash any number of cards from HQ")
        }
        ShuffleOneFromHq => msg("Shuffle into R&D"),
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
                source
                    .and_then(|p| crate::corp_extra::group_limit(g, p.uid, effect))
                    .unwrap_or_default() as i64,
            )
        }
        OptionalAgendaCounter => msg("Agenda counter"),
        Attach(host) => msg(host.prompt()),
        AttachAfterRez(_) | TrashHost(_) | TrashAndDerezHost | DerezCopy(_) => msg("Host"),
        AdvanceTimes { .. } => msg("Place advancement counters"),
        RemovePublicityForCredits(_) => msg("Remove bad publicity"),
        ForfeitCost => {
            let question = msg("Forfeit an agenda");
            if let Some(replacement) = g.forfeit_substitutes().next() {
                question.join(" / ", nested("Trash {0}", printed(replacement.id)))
            } else {
                question
            }
        }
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
        TrashPrograms(_) => {
            pending::pick_group(g, v, "Trash");
            msg("Trash a program")
        }
        TrashResources { count, .. } => {
            if count > 1 {
                pending::pick_group(g, v, "Trash");
            }
            msg("Trash a resource")
        }
        ShuffleInstalledForSteal(_) | UninstallToStack(_) => {
            pending::pick_group(g, v, "Shuffle");
            msg("Shuffle into stack")
        }
        FlipArchives { .. } => {
            pending::pick_group(g, v, "Flip");
            msg("Archives")
        }
        RecycleFlipped(count) => {
            pending::pick_group(g, v, "Shuffle");
            number(
                "Shuffle {0} from Archives into R&D",
                g.flipped_archives.len().min(usize::from(count)) as i64,
            )
        }
        StackFlipped => msg("Top of R&D"),
        Recycle(n) | RecycleIfChosen(n) => {
            pending::pick_group(g, v, "Shuffle");
            number(
                "Shuffle up to {0} from Archives into R&D",
                usize::from(n).min(g.corp.discard.len()) as i64,
            )
        }
        CycleToBottom | BottomFromHand => {
            pending::pick_group(
                g,
                v,
                if effect == BottomFromHand {
                    "Bottom"
                } else {
                    "Move"
                },
            );
            msg("Bottom of R&D")
        }
        GrantHqSelection | ChooseHqAccess => msg("Corp chooses the HQ cards"),
        BuildRemote { .. } => msg("Install a card"),
        KeepFromRd(_) | TrashFromRd(_) => {
            let keep = matches!(effect, KeepFromRd(_));
            pending::pick_group(g, v, if keep { "Add" } else { "Trash" });
            msg(if keep { "Add to HQ" } else { "Trash" })
        }
        Partition(group) => split::prompt(g, v, group),
        RunnerTrash(_) => msg("Trash 1 installed program"),
        ExchangeStorage => msg("Host a card from HQ"),
        PlayCurrent => msg("Choose a card to play."),
        SearchRezzed(_) => msg("Search R&D?"),
        FetchRezzed(_) => msg("Add a card to HQ"),
        CounterOnScored(uid) => {
            let card = g
                .piece(uid)
                .map_or_else(|| msg("Agenda"), |p| printed(p.id));
            nested("Place 1 agenda counter on {0}?", card)
        }
        ChooseFace => msg("Secretly choose a facility"),
        ReplaceHeapTrash => msg("Remove from game"),
        RevealFace | ShuffleArchives => unreachable!(),
        Build(step) => {
            use trace7_cards::orders::Build::*;
            match step {
                Protect { .. } => msg("Choose a card to install"),
                OfferTop(3) => msg("Look at the top 3 cards of R&D"),
                OfferTop(n) => msg("Top of R&D").join(" · ", number("{0} cards", n)),
                Top(_) => msg("Install and rez for free"),
                OfferSearch(_) => msg("Search, install and rez a cheaper card?"),
                Search(price) => number("Choose a card costing {0}", price),
            }
        }
        RevealGripOrStack => msg("Reveal from"),
        GuardServer | Reapproach(_) => msg("Install"),
        InstallIceAnywhere => msg("Install ice"),
        IcePosition => source.map_or_else(
            || msg("Install ice"),
            |p| nested("Where should {0} be installed?", printed(p.id)),
        ),
        TemporaryRez | DiscountedSubtypeRez => msg("Rez"),
        LeaseAttackedIce(_) => {
            msg("Spend 1 counter to rez up to 2 ice for free? Derez 2 here at turn end.")
        }
        RezAttackedIce(_) => {
            hint("At turn end, choose any 2 pieces of ice on this server to derez.");
            pending::pick_group(g, v, "Rez");
            msg("Rez up to 2 pieces of ice for free")
        }
        DerezScheduledIce(_) => {
            hint("Choose any 2 rezzed ice on this server.");
            pending::pick_group(g, v, "Derez");
            match g.deferred_derezzes.last() {
                Some(crate::corp::temporary::DelayedDerez::Ice { site, .. }) => {
                    nested("Derez ice protecting {0}", server(site))
                }
                _ => msg("Derez"),
            }
        }
        OptionalTrashTopRd => g.corp.deck.first().map_or_else(
            || msg("R&D"),
            |top| nested("Trash {0} from R&D?", printed(top.id)),
        ),
        PayOrTrashForEncounter { ice, .. } | EncounterPassed(ice) => g.piece(ice).map_or_else(
            || msg("Encounter"),
            |p| nested("Encounter {0} again?", printed(p.id)),
        ),
        TrashForEncounter(_) => msg("Trash from HQ"),
        NameType => msg("Choose a card type"),
        InstallAtSubject(_) => msg("Choose a card to install"),
        OfferExposure { price, prevent, .. } => {
            if prevent {
                number("Pay {0}₡", price)
            } else {
                msg("Expose")
            }
        }
        PayToBottomGrip { .. } => source.map_or_else(|| msg("Choose an amount"), |p| printed(p.id)),
        ForfeitToRecover { agenda, .. } => match (source, g.piece(agenda)) {
            (Some(source), Some(agenda)) => {
                let from = printed(source.id);
                let to = printed(agenda.id);
                Message {
                    fields: json!({"key":"Forfeit {0} to recover {1}?","args":{"0":from.fields,"1":to.fields}}),
                }
            }
            _ => msg("Forfeit"),
        },
        RecoverStolen(_) => unreachable!(),
        ChooseRunToDeny | ChooseServer { .. } | RedirectEncounter => msg("Choose a server"),
        DenyRunWithRez { .. } => msg("Rez"),
        RedirectArchives | TrashApproachedIce => unreachable!(),
        MoveAdvancement(None) => msg("Move 1 advancement from a card?"),
        MoveAdvancement(Some(_)) => msg("Move the advancement to"),
        SwapIce(_) => msg("Move ice"),
        AlternateTrash { .. } => msg("Trash"),
        TopFromArchives => msg("Top of R&D"),
        BottomFromArchives(limit) => {
            if limit > 1 {
                pending::pick_group(g, v, "Bottom of R&D");
            }
            msg("Bottom of R&D")
        }
        OptionalSearchNonAgenda => msg("Search R&D for a non-agenda?"),
        RevealNonAgenda => msg("Reveal 1 non-agenda"),
        OptionalAdvance { .. } => msg("Place 1 advancement counter"),
        OptionalPaidAdvance(price) => {
            number("Pay {0} credit to place an advancement counter", price)
        }
        MatchAdvancementOnOtherIce => number(
            "Place {0} advancement counters",
            source.map_or(0, |p| g.advancement(p)),
        ),
        AdvanceIce(1) => msg("Place an advancement on ice"),
        AdvanceIce(n) => msg(&format!("Place {n} advancements on ice")),
        SpendDividend(benefit) => nested(
            "Spend 1 agenda counter to {0}?",
            match benefit {
                Dividend::InstallFromArchives => msg("install a card from Archives for free"),
                Advance(n) => msg(&format!("place {n} advancement counters")),
                FindOperation => msg("find an operation and put it on top of R&D"),
                FindCard => msg("find a card in R&D and install it for free or add it to HQ"),
            },
        ),
        ResolveDividend(Dividend::InstallFromArchives) => msg("Install from Archives for free"),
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

pub(super) fn advances_to_score(g: &Game, max: i16) -> Option<i16> {
    let needed = g.goal_for(Side::Corp) - g.corp.points;
    g.corp_targets()
        .filter(|p| p.id.card().kind == Kind::Agenda && g.score_restriction(p).is_none())
        .map(|p| {
            (
                p.id.card().points.unwrap_or_default() < needed,
                g.requirement(p) - p.advancement,
            )
        })
        .filter(|&(_, remaining)| remaining > 0 && remaining <= max)
        .min()
        .map(|(_, amount)| amount)
}

pub(super) fn face(g: &Game, n: u8) -> Option<(Message, Message)> {
    let id = g.corp.identity.id;
    let index = usize::from(n.checked_sub(1)?);
    let title = &id.card().faces.get(index)?.title;
    let (detail, _) = definition(id)?.identity_faces.get(index)?;
    Some((
        Message {
            fields: json!({"key":"@card","args":{"0":title,"id":id,"face":n}}),
        },
        Message::from_text(*detail, Some(id)),
    ))
}

// Amount selectors display a literal string (sometimes including a unit).
// The separate mode field keeps the printed choice's numeric or string type.
fn amount_label(value: impl std::fmt::Display) -> Message {
    Message {
        fields: json!({"key":"{0}", "args":{"0":value.to_string()}}),
    }
}

pub(super) fn choice(g: &Game, choice: &crate::corp_extra::orders::Choice) -> Value {
    use crate::corp_extra::orders::{Choice, amount};
    use trace7_cards::orders::Scored;
    match choice {
        Choice::IceSlot {
            server: site,
            position,
        } => {
            let site = server(site);
            let number = *position + 1;
            Message {
                fields: json!({"key":"{0} · position {1} from the server","args":{"0":site.fields,"1":number}}),
            }.action("choice")
        }
        Choice::Partition(mask) => split::choice(g, *mask, true),
        Choice::ChooseGroup(mask) => split::choice(g, *mask, false),
        Choice::RevealGrip(grip) => {
            let (effect, detail) = if *grip {
                (msg("Grip"), msg("1 random card"))
            } else {
                (msg("Stack"), msg("Top card"))
            };
            let mut row = Message {
                fields: json!({"key":"{effect} · {detail}", "args":{"effect":effect.fields, "detail":detail.fields}}),
            }.action("choice");
            row["terms"] = json!({"effect":effect.fields, "detail":detail.fields});
            row
        }
        Choice::Pay(n) => encounter::mode(number("Pay {0}₡", *n), "pay"),
        Choice::TrashFromHand => encounter::mode(msg("Trash 1 card from HQ"), "trash"),
        Choice::Mode(id) => modes::choice(g, *id),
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
                    fields: json!({"key":"{effect} · {detail}","args":{"effect":effect.fields,"detail":detail.fields}}),
                },
                "action",
            );
            row["terms"] = json!({"effect":effect.fields,"detail":detail.fields});
            row
        }
        Choice::Decline => encounter::mode(msg("Decline"), "decline"),
        Choice::KeepRemote(name) => {
            let mut row = server(name).action("choice");
            row["pickPurpose"] = "targetServer".into();
            row
        }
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
        Choice::OrderPart(uid, id) => g.piece(*uid).map_or(Value::Null, |p| {
            let Some(event) =
                g.ordered_event(&crate::Action::CorpChoice(Choice::OrderPart(*uid, *id)))
            else {
                return Value::Null;
            };
            pending::order_entry(
                g,
                p,
                Some(event),
                None,
                g.order_occurrences().map(|(id, _)| id),
            )
        }),
        Choice::Subroutine(i) => {
            let Some(prompt) = g.prompt.as_ref() else {
                return Value::Null;
            };
            let uid = match prompt.effect {
                Effect::Corp(CorpEffect::SelectCards(trace7_cards::Selection::FireAndTrash(
                    uid,
                ))) => uid,
                _ => prompt.source,
            };
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let Some(sub) = crate::run::live_subroutines(g, p).nth((*i).into()) else {
                return Value::Null;
            };
            let mut row = super::cards::subroutine(p.id, sub);
            row.as_object_mut().unwrap().remove("granted");
            row["kind"] = "choice".into();
            row["mode"] = (*i).into();
            row["pickPurpose"] = "fireSub".into();
            row
        }
        Choice::Reverse(back) => {
            let mut row = printed(*back).action("choice");
            row["id"] = back.name().into();
            row["cardPick"] = true.into();
            row
        }
        Choice::Revealed(uid) => {
            // A public reveal can be selected without identifying a hidden
            // hand slot or the order of the underlying deck.
            let Some(p) = g
                .runner
                .hand
                .iter()
                .chain(&g.runner.deck)
                .find(|p| p.uid == *uid)
            else {
                return Value::Null;
            };
            let mut row = printed(p.id).action("choice");
            row["id"] = p.id.name().into();
            row["cardPick"] = true.into();
            row["pickByTitle"] = true.into();
            row
        }
        Choice::GainTypes(mask) => Message::ice_types(*mask).action("choice"),
        Choice::Type(kind)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(
                        CorpEffect::Orders(trace7_cards::Orders::GrantByGrip)
                            | CorpEffect::NameType
                    )
                )
            }) =>
        {
            encounter::mode(msg(&format!("{kind:?}")), kind.name())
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
        Choice::Bottom(bottom) => msg(if *bottom { "Bottom" } else { "Top" }).action("choice"),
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
        Choice::MoveTo(site)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::MoveAndTrashIce
                        | Effect::MoveIceOutermost
                        | Effect::Corp(CorpEffect::Orders(
                            trace7_cards::Orders::MoveFromHere
                                | trace7_cards::Orders::RedirectAndTaxExit
                        ))
                )
            }) =>
        {
            server(site).action("choice")
        }
        Choice::MoveTo(site)
            if g.prompt.is_some_and(|p| {
                p.effect == Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::ChooseIceToOrder))
            }) =>
        {
            server(site).action("choice")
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
                    Effect::Corp(CorpEffect::SelectCards(
                        trace7_cards::Selection::ExposureCost(_)
                    ))
                )
            }) =>
        {
            if *n == 0 {
                msg("Trash this card")
            } else {
                number("Pay {0}₡", *n)
            }
            .action("choice")
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(CorpEffect::SelectCards(
                        trace7_cards::Selection::ProtectBreak
                    ))
                )
            }) =>
        {
            let Some(ice) = g.run.as_ref().and_then(|r| r.ice).and_then(|u| g.piece(u)) else {
                return Value::Null;
            };
            let i = *n as usize;
            let Some(sub) = crate::run::live_subroutines(g, ice).nth(i) else {
                return Value::Null;
            };
            let label = super::cards::displayed_sub(g, ice, i, sub);
            let effect = msg("Protect").join(" · ", number("Subroutine {0}", *n + 1));
            let mut row = json!({"kind":"choice","protectSub":i,"labelMessage":label["labelMessage"],
                "terms":{"cost":msg("Trash this card").fields,"effect":effect.fields,"detail":label["labelMessage"]}});
            if let Some(breaker) = g.breaking_card(i) {
                row["breakingCard"] = g.handle(breaker).into();
            }
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(CorpEffect::Orders(
                        trace7_cards::Orders::SetAdvance { .. } | trace7_cards::Orders::DrawUpTo(_)
                    ))
                )
            }) =>
        {
            let mut row = amount_label(n).action("choice");
            row["mode"] = (*n).into();
            if let Some(Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::DrawUpTo(limit)))) =
                g.prompt.map(|p| p.effect)
            {
                let preferred = (limit as usize).min(g.corp.deck.len().saturating_sub(1));
                let preview = if *n == 1 {
                    msg("Draw 1 card")
                } else {
                    number("Draw {0} cards", *n)
                };
                row["amountOffer"] =
                    json!({"value":n,"preferred":*n as usize==preferred,"preview":preview.fields});
            }
            row
        }
        Choice::Amount(n)
            if g.prompt
                .is_some_and(|p| p.effect == Effect::Corp(CorpEffect::ChooseFace)) =>
        {
            let Some((label, detail)) = face(g, *n as u8) else {
                return Value::Null;
            };
            let terms = json!({"effect":label.fields,"detail":detail.fields});
            let mut row = label.join(" · ", detail).action("choice");
            row["terms"] = terms;
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(p.effect, Effect::Corp(CorpEffect::PayToBottomGrip { .. }))
            }) =>
        {
            let mut row = amount_label(n).action("choice");
            let grip = g.runner.hand.len() as i16;
            let heading = msg("Grip")
                .join(" → ", msg("Bottom of stack"))
                .join(" · ", number("{0}", grip.min(*n)));
            let draw = Message {
                fields: json!({"key":"Runner draws {n} card","args":{"n":1}}),
            };
            let preview = number("Pay {0}₡", *n).join(" · ", draw);
            row["mode"] = (*n).into();
            row["amountOffer"] = json!({"value": n, "preferred": *n == grip.min(g.corp.credits),
                "heading": heading.fields, "preview": preview.fields});
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::PlaceCounters(..)))
                        | Effect::Corp(CorpEffect::SelectCards(
                            trace7_cards::Selection::Transfer { to: Some(_), .. }
                                | trace7_cards::Selection::MoveToRezzedIce(_)
                                | trace7_cards::Selection::PreserveAdvancement {
                                    target: Some(_),
                                    ..
                                }
                        ))
                )
            }) =>
        {
            let mut row = amount_label(n).action("choice");
            row["mode"] = (*n).into();
            if let Some(prompt) = g.prompt
                && let Effect::Corp(CorpEffect::SelectCards(
                    trace7_cards::Selection::PreserveAdvancement { counters, .. },
                )) = prompt.effect
                && counters >= 4
            {
                let key = if *n == 1 {
                    "{n} advancement counter"
                } else {
                    "{n} advancement counters"
                };
                row["amountOffer"] = json!({"value":n,"preferred":*n==counters,"preview":{"key":key,"args":{"n":n}}});
            }
            if let Some(prompt) = g.prompt
                && let Effect::Corp(CorpEffect::SelectCards(
                    trace7_cards::Selection::MoveToRezzedIce(uid),
                )) = prompt.effect
                && let Some(max) = g
                    .piece(prompt.source)
                    .map(|p| p.advancement)
                    .filter(|&max| max >= 4)
                && let Some(ice) = g.piece(uid)
                && let Some(d) = definition(ice.id)
            {
                let first = ice.advancement == 0
                    && g.local_modifiers(ice, true)
                        .any(|m| matches!(m, trace7_cards::Modifier::AdvancedIceStrengthHere(_)));
                let useful = d
                    .modifiers
                    .iter()
                    .find_map(|m| match *m {
                        trace7_cards::Modifier::LimitPrintedBreaks { advancement, .. } => {
                            Some((i16::from(advancement) - g.advancement(ice)).max(0))
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| {
                        i16::from(
                            d.advanceable && d.ice.is_some_and(|i| i.rez_adjustment.is_none()),
                        )
                    });
                let preferred = max.min(useful.max(i16::from(first)));
                let key = if *n == 1 {
                    "{n} advancement counter"
                } else {
                    "{n} advancement counters"
                };
                row["amountOffer"] = json!({"value":n,"preferred":preferred == *n,"preview":{"key":key,"args":{"n":n}}});
            }
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                matches!(
                    p.effect,
                    Effect::Corp(CorpEffect::Orders(
                        trace7_cards::Orders::BuyIcePower
                            | trace7_cards::Orders::ChooseAdvancement(_)
                    ))
                )
            }) =>
        {
            let mut row = amount_label(format_args!("{n}₡")).action("choice");
            row["mode"] = (*n).into();
            if g.prompt
                .filter(|p| {
                    p.effect == Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::BuyIcePower))
                })
                .and_then(|p| g.ice_boost_amount(p.source, g.corp.credits))
                == Some(*n)
            {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Amount(n)
            if g.prompt.is_some_and(|p| {
                p.effect == Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::PriceSearch))
            }) =>
        {
            let n = *n;
            let loss = n.min(g.runner.credits);
            let label = if n <= g.corp.credits {
                Message::from_text(
                    trace7_cards::ability::Text::Numbers(
                        "Corp pays {0}₡ to search or you lose {1}₡",
                        n.into(),
                        loss.into(),
                    ),
                    None,
                )
            } else {
                amount_label(format_args!("X = {n}")).join(" · ", number("Lose {0}₡", loss))
            };
            let mut row = label.action("choice");
            row["mode"] = n.into();
            let deny = g.corp.credits.saturating_add(1);
            let preferred = if g.runner.credits == 0 { deny } else { 1 };
            if n == preferred && deny.max(g.runner.credits) >= 4 {
                row["amountOffer"] = json!({"value":n, "preferred":true});
            }
            row
        }
        Choice::Memory {
            virus,
            chess,
            utility,
        } => {
            let total = match g.prompt.map(|p| p.effect) {
                Some(Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::ReduceMemory(n)))) => {
                    crate::runner::memory::available_loss(g, n)
                }
                _ => 0,
            };
            let mut parts = Vec::new();
            let general = total - virus - chess - utility;
            if general > 0 {
                parts.push(number("Unrestricted MU −{0}", general));
            }
            if *virus > 0 {
                parts.push(number("Virus MU −{0}", *virus));
            }
            if *chess > 0 {
                parts.push(number("Caïssa MU −{0}", *chess));
            }
            if *utility > 0
                && let Some(id) = crate::runner::memory::utility_source(g)
            {
                parts.push(printed(id).join(" · ", number("−{0}", *utility)));
            }
            parts
                .into_iter()
                .reduce(|a, b| a.join(" · ", b))
                .unwrap_or_else(|| number("Unrestricted MU −{0}", 0))
                .action("choice")
        }
        Choice::Amount(n) => {
            if let Some(Effect::Corp(CorpEffect::SelectCards(
                trace7_cards::Selection::PayToBoostIce(uid),
            ))) = g.prompt.map(|p| p.effect)
            {
                let mut row = amount_label(format_args!("{n}₡")).action("choice");
                row["mode"] = (*n).into();
                if g.ice_boost_amount(uid, g.corp.credits) == Some(*n) {
                    row["amountOffer"] = json!({"value":n,"preferred":true});
                }
                return row;
            }
            if let Some((
                source,
                Effect::Corp(CorpEffect::Orders(trace7_cards::Orders::TransferCredits(op))),
            )) = g.prompt.map(|p| (p.source, p.effect))
            {
                let max = crate::corp_extra::orders::transfer_limit(g, source, op);
                let mut row = amount_label(n).action("choice");
                row["mode"] = (*n).into();
                let deposit = matches!(op, trace7_cards::orders::Transfer::Deposit);
                if !deposit || max >= 4 {
                    let preview = number(
                        if deposit {
                            "Place {0}₡"
                        } else {
                            "Take {0}₡"
                        },
                        *n,
                    );
                    row["amountOffer"] =
                        json!({"value":n,"preferred":*n==max,"preview":preview.fields});
                }
                return row;
            }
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
                if let Some(split) = g.install_discount(total, full)
                    && *n == split.preferred
                    && total - split.minimum >= 4
                {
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
                None => amount_label(n),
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
                    value: g.runner_card_points(p)?,
                })
            });
            if let Some(trace7_cards::orders::Rule::AmountHint(hint)) = g
                .prompt
                .and_then(|q| g.piece(q.source))
                .and_then(|p| definition(p.id)?.order_rule)
            {
                let limit = (printed.limit)(budget);
                match hint {
                    trace7_cards::orders::AmountHint::DamageOrPoints if limit >= 4 => {
                        let lethal = g.runner.hand.len() + 1;
                        let preferred = *n
                            == if lethal <= limit as usize {
                                lethal as i16
                            } else {
                                1
                            };
                        let effect =
                            number("{0} net damage", *n).join(" / ", msg("−1 agenda point"));
                        let preview = number("Pay {0}₡", *n).join(" · ", effect);
                        row["amountOffer"] =
                            json!({"value":n, "preferred":preferred, "preview":preview.fields});
                    }
                    trace7_cards::orders::AmountHint::ProtectHq { per_card } if limit >= 4 => {
                        let keep = |value: i16| (value / per_card).min(g.corp.hand.len() as i16);
                        let preferred = *n == per_card * keep(limit);
                        let preview = Message::series(
                            [
                                number("Pay {0}₡", *n),
                                msg("HQ"),
                                number("Keep {0}", keep(*n)),
                            ]
                            .into_iter(),
                        )
                        .unwrap();
                        row["amountOffer"] =
                            json!({"value":n, "preferred":preferred, "preview":preview.fields});
                    }
                    trace7_cards::orders::AmountHint::ProtectHq { .. }
                    | trace7_cards::orders::AmountHint::DamageOrPoints => {}
                    trace7_cards::orders::AmountHint::Draw => {
                        let preview = if *n == 1 {
                            msg("Draw 1 card")
                        } else {
                            number("Draw {0} cards", *n)
                        };
                        row["amountOffer"] = json!({"value":n,"preferred":*n == (printed.preferred)(budget, &mut agendas),
                            "preview":preview.fields});
                    }
                    trace7_cards::orders::AmountHint::Advance => {
                        let preferred = advances_to_score(g, limit) == Some(*n);
                        row["amountOffer"] =
                            json!({"value":n,"preferred":preferred,"pay":quote.pay});
                    }
                    trace7_cards::orders::AmountHint::TrashEquipment => {
                        let cheapest = g
                            .installed_hardware_or_programs()
                            .map(|p| p.id.card().cost.unwrap_or_default())
                            .min()
                            .filter(|&cost| cost <= limit)
                            .unwrap_or_default();
                        row["amountOffer"] = json!({"value":n,"preferred":*n==cheapest,
                            "preview":number("Trash {0} from R&D",*n).fields});
                    }
                }
                return row;
            }
            let preferred = *n == (printed.preferred)(budget, &mut agendas);
            // Short unpriced menus use direct buttons (engine/amounts.ts).
            if budget.run_fee_per_power > 0 && quote.pay.is_some() {
                row["labelMessage"] = amount_label(format_args!("{n}₡")).fields;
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
    hint: impl FnOnce(Message),
) -> Message {
    use trace7_cards::Orders::*;
    let name = || source.map_or_else(|| msg("this card"), |p| printed(p.id));
    let rule = || {
        source
            .and_then(|p| definition(p.id))
            .and_then(|d| d.order_rule)
    };
    match instruction {
        ChooseReverse => msg("Secretly choose the reverse side for all copies."),
        InstallReverse(_) => msg("Install"),
        Modes(_) => msg("Choose one effect"),
        ShuffleOneFromHq => msg("Choose 1 card in HQ to shuffle into R&D"),
        ShuffleHandPick => number("Shuffle {0} from HQ into R&D", 1),
        BlockBreaks => msg("Choose ice subtypes"),
        Move { .. } => nested("Move {0}?", name()),
        MoveUpgrade => msg("Move to which root?"),
        ChooseUpgrade => {
            hint(msg("Choose its new server next. The upgrade stays rezzed."));
            msg("Choose an upgrade to move")
        }
        ChooseCentral => msg("Which central server will you search for an agenda?"),
        RevealAgenda(_) => {
            hint(msg("Then choose HQ or the bottom of R&D."));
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
                hint(msg(detail));
                number(prompt, total - n + 1)
            } else {
                msg("Place 1 advancement counter")
            }
        }
        RefundRez => msg("Return a card to HQ"),
        PlaceAnywhere(_)
        | OptionalPlaceAnywhere(_)
        | AdvanceFreshIce
        | PlaceIndividually(_)
        | MoveAllAdvancements => msg("Place advancement counters"),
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
        PlaceOn { count: 1, .. }
            if source
                .and_then(|p| definition(p.id))
                .is_some_and(|d| d.amount.is_some()) =>
        {
            number("Place {0} advancement counters", 1)
        }
        PlaceOn { count: 1, .. } if matches!(g.prompt.map(|p| p.resume), Some(Phase::Run)) => {
            msg("Place 1 advancement counter")
        }
        PlaceOn { count: 1, .. }
            if matches!(
                rule(),
                Some(trace7_cards::orders::Rule::AmountHint(
                    trace7_cards::orders::AmountHint::Advance
                ))
            ) =>
        {
            number("Place {0} advancement counters", 1)
        }
        PlaceOn { count: 1, .. } => number("Place {0} advancement counter", 1),
        PlaceOn { count, .. } => number("Place {0} advancement counters", count),
        FinishPair { .. } => name(),
        InstallPair { first, counters } => {
            let detail = number(
                "Once you finish, each gets {0} advancement counters. You can’t score or rez them this turn.",
                counters,
            );
            if let Some(p) = first.and_then(|uid| g.piece(uid)) {
                hint(nested("Installed {0}.", printed(p.id)).join(" ", detail));
                msg("Install a second card from HQ?")
            } else {
                hint(detail);
                number("Install up to {0} cards from HQ", 2)
            }
        }
        InstallFrom(origin) | InstallSeveral { origin, .. } => {
            let Some(p) = source else {
                return msg("Install a card");
            };
            let spec = crate::corp_extra::orders::install::terms(g, p.uid);
            if let Some(text) = spec.note {
                hint(Message::from_text(text, Some(p.id)));
            } else if let Some((_, text)) = spec.pick {
                hint(Message::from_text(text, Some(p.id)));
            } else if let Some(text) = spec.hint.and_then(|format| {
                format(trace7_cards::orders::Installed {
                    source_advancement: p.advancement,
                    tags: g.effective_tags(),
                })
            }) {
                hint(msg(text));
            } else if let Some(note) = spec.empty_hint
                && origin == trace7_cards::Origin::Search
                && !crate::corp_extra::orders::install::can_search(g, spec)
            {
                hint(msg(note));
            }
            let top = matches!(origin, trace7_cards::Origin::Top(_));
            msg(spec.top_prompt.filter(|_| top).unwrap_or(spec.prompt))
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
        OfferAtThreat {
            credits, reward, ..
        } => Message {
            fields: json!({"key":"Pay {0} credits to {1}?","args":{"0":credits,"1":msg(reward.label()).fields}}),
        },
        PlayOrInstallAtThreat(_) => {
            hint(msg("Use any eligible card in HQ and pay its usual costs."));
            msg("Play or install from HQ?")
        }
        ClearViruses => msg("Remove all virus counters from which card?"),
        PlayNonterminal => msg("Play a non-terminal operation?"),
        TrashIceForSlot => msg("Choose ice"),
        InstallFirstIce(_) | RezInstalledIce(_) => msg("Rez"),
        PlayTopOperations(_) => msg("Play"),
        OfferRez => msg("Rez"),
        DerezOrPublicity(1) => msg("Derez ice to avoid 1 bad publicity?"),
        DerezOrPublicity(n) => number("Derez ice to avoid {0} bad publicity?", n),
        OfferScore(uid) => nested(
            "Score {0}?",
            g.piece(uid)
                .map_or_else(|| msg("this card"), |p| printed(p.id)),
        ),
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
        BuyBreakLimit { .. } => msg(
            "Give the Runner 2 credits to limit them to breaking 1 printed subroutine per encounter this run?",
        ),
        GiveFromStack(_) => msg("Choose a card for the Runner to take"),
        OfferIceSearch => msg("Search R&D for ice?"),
        ForceAnotherEncounter => {
            hint(nested(
                "Afterward, if the run continues, the Runner returns to {0}.",
                name(),
            ));
            msg("Force an encounter with another rezzed ice")
        }
        RecycleToRd => msg("Move a card from Archives to R&D"),
        PlaceInRd(_) => msg("Where in R&D?"),
        SwapIce(None) => msg("Swap"),
        SwapIce(Some(_)) => msg("Swap with which ice?"),
        OfferBottom { inspect: false } => name(),
        OfferBottom { inspect: true } => nested("Put {0} on the bottom of R&D?", name()),
        BuyAdvancement(max) | ChooseAdvancement(max) => Message {
            fields: json!({"key":"Place {0} advancement counters","args":{"0":format!("0–{max}")}}),
        },
        TransferCredits(op) => Message::from_text(op.prompt(), None),
        BuyIcePower => msg("Pay for power counters"),
        PreventBreaking => msg("Prevent this card from breaking subroutines"),
        TrashVirus => msg("Trash a program"),
        RemoveHeapVirus => msg("Remove a card in the heap from the game"),
        ProtectPrinted => nested(
            "Trash another installed card to protect {0}’s printed subroutines this encounter",
            name(),
        ),
        DisableProgram => msg("Cannot use this program during this run."),
        TrashInstalled(_) => msg("Trash an installed Runner card"),
        RevealGrip => msg("Reveal"),
        RevealAndTrashGrip => msg("Trash"),
        TrashRevealedType => msg("Trash a revealed card"),
        GainIceTypes { .. } => msg("Choose ice subtypes"),
        TrashGripToBreak => msg("Trash a card from the grip"),
        AdvanceThenAccess { max, .. } => Message {
            fields: json!({"key":"Place {0} advancement counters","args":{"0":format!("0–{max}")}}),
        },
        SetAdvance { .. } => msg("Advancement counters"),
        PayOrAccess { .. } => name(),
        DamageOrEnd(n) => msg(&format!("Suffer {n} net damage")),
        RezAndIntercept => {
            let cost = g
                .prompt
                .and_then(|q| g.piece(q.source))
                .and_then(|p| g.discounted_rez_cost(p, 0))
                .unwrap_or_default();
            nested("Rez {0}", name()).join(" · ", number("Pay {0}₡", cost))
        }
        Intercept => name(),
        MoveFromHere | RedirectAndTaxExit => msg("Choose a server"),
        ReturnForExit => msg("Move to bottom"),
        SwapOther | SwapPartner(_) => msg("Swap"),
        MuteResource(n) => msg(&format!("Give the Runner {n} credits to blank a resource")),
        TakeHostedProgram => msg("Choose a new host"),
        InheritDefense => msg("Choose ice"),
        ShuffleGripOrEnd => Message::from_text(
            trace7_cards::ability::Text::Series(&[
                trace7_cards::ability::Text::Key("Shuffle"),
                trace7_cards::ability::Text::Key("Grip"),
                trace7_cards::ability::Text::Key("Stack"),
            ]),
            None,
        ),
        DrawUpTo(_) => msg("Draw"),
        OrderOrShuffle(_) | TrashIfInstalled | RevealToStack { .. } => name(),
        OfferHqForResource => msg("Trash from HQ"),
        ChooseTrashResource => msg("Trash an installed Runner card"),
        ForbidRunnerInstall => name(),
        StackNominated(_) => msg("Return a card to the top of your stack"),
        OfferOutermost => {
            let site = g
                .run
                .as_ref()
                .map(|r| server(&r.server))
                .unwrap_or_else(|| msg("Server"));
            let card = name();
            let key = "Make {1} the first ice the Runner approaches on {0}?";
            Message {
                fields: json!({"key":key,"args":{"0":site.fields,"1":card.fields}}),
            }
        }
        ExchangeSelfIce(_) => {
            hint(nested(
                "{0} returns to HQ. The new ice goes in its place, unrezzed, at no cost.",
                name(),
            ));
            nested("Swap {0} with ice from HQ to gain 4₡?", name())
        }
        OfferChosenHqBreach => msg("Breach HQ"),
        DiscountIceRez(2) => msg("Rez ice for 2 credits less"),
        DiscountIceRez(discount) => number("Rez ice for {0} credits less", discount),
        LeaseInward(_) => msg("Rez"),
        PlayOperations {
            origin: trace7_cards::Origin::Hand,
            ..
        } => msg("Choose a card to play."),
        PlayOperations { .. }
            if source
                .and_then(|p| definition(p.id)?.order_rule)
                .is_some_and(|rule| {
                    matches!(
                        rule,
                        trace7_cards::orders::Rule::PlayFromDeck { reveal: true, .. }
                    )
                }) =>
        {
            msg("Search R&D?")
        }
        PlayOperations { .. } => msg("Play"),
        ChooseCardType | GrantByGrip => msg("Choose a card type"),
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
        AfterInstall { .. }
        | TrashForScoredAdvancement(_)
        | TrashStackPerPurged(_)
        | RevealAccessInRd => name(),
        ChooseIceToOrder => msg("Choose a server"),
        ChooseRigKind => msg("Name a card type"),
        GainForInstalled(..) => name(),
        RezForDiscount(n) => msg("Rez").join(" · ", nested("−{0}", number("{0}₡", n))),
        ReduceMemory(_) => msg("Which memory will you lose?"),
        TrashIceForInstall => msg("Trash ice"),
        InstallIfInArchives(_) => name(),
        PriceSearch => msg("Set the price for the Corp’s R&D search"),
        PayToSearch(_) => msg("Search R&D?"),
    }
}
