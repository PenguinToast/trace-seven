//! Runner-only choices from the stack and heap. Deck positions carry
//! information, so this is deliberately separate from public pile cards.
use super::*;
use trace7_cards::selection::RunnerPile::{self, *};

impl Board<'_> {
    pub(super) fn aside_prompt(
        &self,
        v: &mut Value,
        step: trace7_cards::selection::Aside,
    ) -> Message {
        use trace7_cards::selection::Aside;
        let g = self.g;
        if step == Aside::Pick {
            let hint = if !g.aside_second() && g.aside_pieces().nth(1).is_some() {
                number(
                    "A second access costs {0} click. Cards left here shuffle back into R&D.",
                    1,
                )
            } else {
                msg("Cards left here shuffle back into R&D.")
            };
            v["pickHint"] = hint.text.into();
            v["pickHintMessage"] = hint.fields;
            return msg(if g.aside_second() {
                "Spend one click to access a second card?"
            } else {
                "Access one of the set-aside cards"
            });
        }
        let Some(card) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
            return msg("Access");
        };
        v["focus"] = self.face(card, Zone::Revealed);
        v["focus"]["otherZone"] = "aside".into();
        if let Some((count, selected)) = g.aside_grip() {
            let hint = nested("Pay this cost to trash {0}.", printed(card.id));
            v["pickHint"] = hint.text.into();
            v["pickHintMessage"] = hint.fields;
            v["pickProgress"] = json!({"limit":count,"picked":selected.iter().map(|id|g.uid(*id)).collect::<Vec<_>>()});
            return number("Trash {0} cards from your grip", count);
        }
        nested("Access · {0}", printed(card.id))
    }
}

pub(super) fn focus(rule: RunnerPile) -> bool {
    !matches!(rule, RecoverOne | BottomProgram | RecycleDifferent(_))
}

fn purpose(rule: RunnerPile) -> &'static str {
    match rule {
        BottomAndDraw | OrderPrefix { .. } => "order",
        TrashAsCost(_) | TrashHardwareToStore(_) | TrashCopies(_) => "trash",
        Look(_) | BottomProgram => "discard",
        RecoverOne | RecycleDifferent(_) => "recover",
        TrashForPrice(_)
        | TrashNewIce
        | TrashOne
        | TrashGrip(_)
        | RunToll(_)
        | TrashPrograms { .. }
        | TrashToWeakenIce(_) => "trash",
        Forfeit => "forfeit",
        _ => "",
    }
}

pub(super) fn option(g: &Game, p: &Piece, rule: RunnerPile) -> Value {
    let mut row = target(g, p, "select", purpose(rule));
    let verb = match rule {
        TakeProgram(_) | OrderPrefix { .. } => {
            if let Some(index) = g.runner.deck.iter().position(|q| q.uid == p.uid) {
                row["deckPosition"] = (index + 1).into();
            }
            matches!(rule, OrderPrefix { .. }).then_some("Apply order")
        }
        StoreFacedown(_) => Some("Host"),
        TrashCopies(_) => Some("Trash"),
        Look(_) => {
            if let Some(index) = g.runner.deck.iter().position(|q| q.uid == p.uid) {
                row["deckPosition"] = (index + 1).into();
            }
            Some("Move to bottom")
        }
        RecoverOne | BottomProgram | RecycleDifferent(_) | Recycle(_) => {
            if !matches!(rule, Recycle(_)) {
                row["pickByTitle"] = true.into();
            }
            matches!(rule, RecycleDifferent(_) | Recycle(_)).then_some("Shuffle")
        }
        ShuffleHeld(_) => Some("Shuffle"),
        OfferHeapPair => Some("Select"),
        RemoveFromPair(_) => {
            row["pickByTitle"] = true.into();
            None
        }
        BottomAndDraw => Some("Bottom"),
        TrashAsCost(_) | TrashForDraw { .. } | TrashGrip(_) | RunToll(_) | TrashPrograms { .. } => {
            Some("Trash")
        }
        ExposeMany(_) => Some("Expose"),
        DerezMany(_) => Some("Derez"),
        _ => None,
    };
    if let Some(verb) = verb {
        row["pickVerb"] = verb.into();
        row["pickVerbMessage"] = msg(verb).fields;
    }
    row
}

pub(super) fn decline(rule: RunnerPile) -> Value {
    let keep = matches!(rule, Look(_));
    let mut row = msg(if keep { "Keep on top" } else { "Decline" }).action("choice");
    row["mode"] = "decline".into();
    row["defaultDecline"] = (!keep).into();
    if !purpose(rule).is_empty() {
        row["pickPurpose"] = purpose(rule).into();
    }
    row
}

pub(super) fn prompt(g: &Game, v: &mut Value, source: Uid, rule: RunnerPile) -> Message {
    let (prompt, hint) = match rule {
        BottomDrawn { .. } => return msg("Return to stack bottom"),
        ShuffleFromGrip => return msg("Shuffle"),
        TakeProgram(_) => return msg("Add to grip"),
        TrashCopies(_) => {
            pick_group(g, v, "Trash");
            return msg("Choose cards to trash");
        }
        OrderPrefix { .. } => {
            pick_group(g, v, "Apply order");
            return msg("Apply order");
        }
        Look(_) => (
            "Put one on the bottom of the stack?",
            msg("Then draw 2 cards."),
        ),
        ShuffleHeld(_) => {
            pick_group(g, v, "Shuffle");
            return msg("Shuffle into stack");
        }
        CreateEvents => {
            let Some(supply) = definition(g.runner.identity.id).and_then(|d| d.event_supply) else {
                return msg("Host");
            };
            let picked: Vec<_> = g
                .hosted
                .iter()
                .filter(|p| p.host == Some(source))
                .map(|p| g.handle(p))
                .collect();
            let limit = usize::from(supply.count)
                .min(picked.len() + crate::effects::pile::event_choices(g).len());
            v["pickGroup"] =
                json!({"commit":"Host", "commitMessage":msg("Host").fields, "distinct":true});
            v["pickProgress"] = json!({"limit":limit,"picked":picked});
            return msg(supply.prompt);
        }
        TrashHardwareToStore(_) => {
            return msg("Trash a hardware from your grip for 2 hosted credits");
        }
        SwapStolen(agenda) => {
            return g
                .piece(agenda)
                .map_or_else(|| msg("Choose"), |p| nested("Swap with {0}", printed(p.id)));
        }
        RecoverFaction => return msg("Grip"),
        ReplayEvent { free: false } => return msg("Play an event from the heap"),
        ReplayEvent { free: true } | ExtraEvent => return msg("Play an event"),
        PlayHeld => {
            let n = g.runner.identity.virus;
            let cost = Message {
                text: format!("{n} virus counters"),
                fields: json!({"key":"{n} virus counters","args":{"n":n}}),
            };
            let hint = nested("−{0}", cost);
            v["pickHint"] = hint.text.into();
            v["pickHintMessage"] = hint.fields;
            return msg("Play an event");
        }
        ExposeOptional => return msg("Expose"),
        ReturnUnrezzed(_) => return msg("Return a card to HQ"),
        TrashToInstall => return msg("Trash a card from the grip"),
        StoreFacedown(_) => {
            pick_group(g, v, "Host");
            return msg("Choose a card to host");
        }
        StoreNonProgram => return msg("Choose a card to host"),
        StartProject => return msg("Host"),
        AdvanceProject(_) => return number("Spend {0} power counter", 1),
        InstallFacedown => return msg("Install facedown"),
        OmitStartingCard => return msg("Choose the directive to leave out"),
        TakeHeld => return msg("Add to grip"),
        OfferHeapPair => {
            pick_group(g, v, "Select");
            return msg("Choose 2 cards");
        }
        ExpiringInstall => return msg("Remove from game"),
        RemoveFromPair(_) => return msg("Remove from game"),
        RecoverOne => return msg("Return a card to the grip"),
        VirusOnGains(n) => return number("{0} virus", n),
        TrashForPrice(Kind::Hardware) => return msg("Trash 1 hardware"),
        TrashForPrice(_) => return msg("Choose programs to trash"),
        AccessRoot => return msg("Access"),
        AdvanceRemote { .. } => return msg("Advancement counters"),
        BlockRemoteRez => return msg("Cannot rez"),
        ExposeRemote => return msg("Expose"),
        WatchRez | ForceRez | AddPrimarySubtypes | DerezIce | TrashNewIce | TrashPassedIce => {
            return msg("Choose ice");
        }
        TrashForDraw { .. } => {
            pick_group(g, v, "Trash");
            return msg("Trash");
        }
        DerezMany(_) => {
            pick_group(g, v, "Derez");
            return msg("Derez");
        }
        BottomAndDraw => {
            pick_group(g, v, "Bottom");
            return msg("Bottom of stack");
        }
        TrashAsCost(n) => {
            pick_group(g, v, "Trash");
            return number("Trash {0} installed cards", n);
        }
        VirusOnCorp => return msg("Place 1 virus counter here."),
        VirusOnEmpty(n) => {
            return nested(
                "+{0}",
                Message::from_text(
                    trace7_cards::ability::Text::Count(
                        if n == 1 {
                            "{n} virus counter"
                        } else {
                            "{n} virus counters"
                        },
                        i32::from(n),
                    ),
                    None,
                ),
            );
        }
        Forfeit => return msg("Forfeit an agenda"),
        Expose | ExposeRoot | PredictExposure { .. } => return msg("Expose"),
        ExposeMany(_) => {
            pick_group(g, v, "Expose");
            return msg("Expose");
        }
        Recycle(_) => {
            pick_group(g, v, "Shuffle");
            return msg("Shuffle into stack");
        }
        TrashOne | TrashToWeakenIce(_) => return msg("Trash a card from the grip"),
        RunToll(_) => {
            pick_group(g, v, "Trash");
            return msg("Trash from grip to break or jack out");
        }
        TrashGrip(n) => {
            pick_group(g, v, "Trash");
            resource::hint(v, msg("Then gain 3₡ and draw 3 cards."));
            return number("Trash {0} cards from your grip", n);
        }
        TrashPrograms { .. } => {
            pick_group(g, v, "Trash");
            return msg("Choose programs to trash");
        }
        BottomProgram => return msg("Put a program on the bottom of the stack?"),
        RecycleDifferent(_) => {
            pick_group(g, v, "Shuffle");
            v["pickGroup"]["distinct"] = true.into();
            let card = g
                .piece(source)
                .map_or_else(|| msg("this card"), |p| printed(p.id));
            (
                "Shuffle up to five different cards into the stack",
                nested(
                    "Choose one copy per title. Remove {0} from the game afterward.",
                    card,
                ),
            )
        }
    };
    v["pickHint"] = hint.text.into();
    v["pickHintMessage"] = hint.fields;
    msg(prompt)
}
