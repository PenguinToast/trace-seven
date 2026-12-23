//! Runner-only choices from the stack and heap. Deck positions carry
//! information, so this is deliberately separate from public pile cards.
use super::*;
use trace7_cards::selection::RunnerPile::{self, *};

impl Board<'_> {
    pub(super) fn aside_prompt(
        &self,
        v: &mut DecisionView,
        step: trace7_cards::selection::Aside,
    ) -> Message {
        use trace7_cards::selection::Aside;
        let g = self.g;
        if step == Aside::Pick {
            let hint = if !g.aside_second()
                && g.runner_state.aside.as_ref().is_some_and(|s| s.second)
                && g.aside_pieces().nth(1).is_some()
            {
                number(
                    "A second access costs {0} click. Cards left here shuffle back into R&D.",
                    1,
                )
            } else {
                msg("Cards left here shuffle back into R&D.")
            };
            v.selection.hint = Some(hint);
            return msg(if g.aside_second() {
                "Spend one click to access a second card?"
            } else {
                "Access one of the set-aside cards"
            });
        }
        let Some(card) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
            return msg("Access");
        };
        v.focus = self.face(card, Zone::Revealed);
        v.focus["otherZone"] = "aside".into();
        if let Some((count, selected)) = g.aside_grip() {
            let hint = nested("Pay this cost to trash {0}.", printed(card.id));
            v.selection.hint = Some(hint);
            v.selection.progress = json!({"limit":count,"picked":selected.iter().map(|id|g.uid(*id)).collect::<Vec<_>>()});
            return number("Trash {0} cards from your grip", count);
        }
        nested("Access · {0}", printed(card.id))
    }
}

pub(super) fn focus(rule: RunnerPile) -> bool {
    !matches!(
        rule,
        ReserveProgram(_)
            | RevealSubtype(_)
            | HostEquipment
            | TrashCorp(_)
            | RecoverOne
            | BottomProgram
            | RecycleDifferent(_)
    )
}

fn purpose(rule: RunnerPile) -> &'static str {
    match rule {
        ReserveProgram(_) | ReserveInstall { .. } => "install",
        HostFromStack | HostPrograms | HostEquipment => "host",
        BottomAndDraw | OrderPrefix { .. } => "order",
        TrashEquipmentForDraw { .. }
        | TrashOtherForAccess(_)
        | TrashPrefix(_)
        | TrashConnection
        | TrashAsCost(_)
        | TrashHardwareToStore(_)
        | TrashCopies(_) => "trash",
        Look(_) | BottomProgram => "discard",
        RecoverOne | RecycleDifferent(_) => "recover",
        ChallengeIce { .. }
        | TrashCorp(_)
        | TrashForPrice(_)
        | TrashNewIce
        | TrashOne
        | TrashGrip(_)
        | TrashBeforeRun(_)
        | RunToll(_)
        | TrashPrograms { .. }
        | TrashToWeakenIce(_) => "trash",
        CounterForfeit(_) | ForfeitForPoints(_) | Forfeit => "forfeit",
        _ => "",
    }
}

pub(super) fn option(g: &Game, p: &Piece, rule: RunnerPile) -> Value {
    match rule {
        InstallProgramFree(_) => return actions::pick_install_at(g, p, 0),
        ReserveProgram(_) => return actions::pick_install(g, p),
        ReserveInstall { .. } => {
            let mut row = actions::pick_install(g, p);
            row["pickByTitle"] = true.into();
            return row;
        }
        _ => {}
    }
    let mut row = target(g, p, "select", purpose(rule));
    let verb = match rule {
        TrashPrefix(_) | TakeProgram(_) | OrderPrefix { .. } => {
            if let Some(index) = g.runner.deck.iter().position(|q| q.uid == p.uid) {
                row["deckPosition"] = (index + 1).into();
            }
            match rule {
                TrashPrefix(_) => Some("Trash"),
                OrderPrefix { .. } => Some("Apply order"),
                _ => None,
            }
        }
        ScrapEquipment => Some("Trash"),
        SwapUnrezzedIce => Some("Select"),
        AgendaOrPeek(_) => Some("Reveal"),
        RevealSubtype(_) => {
            row["pickGain"] = 1.into();
            Some("Reveal")
        }
        ReturnHostedHq { .. } => Some("Return"),
        RetrieveHosted(_) => Some("To grip"),
        HostFromStack => {
            row["pickByTitle"] = true.into();
            None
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
        ShuffleHeld(_) | ReserveRecycle { .. } => Some("Shuffle"),
        OfferHeapPair => Some("Select"),
        RemoveFromPair(_) => {
            row["pickByTitle"] = true.into();
            None
        }
        BottomAndDraw => Some("Bottom"),
        TrashCorp(_)
        | TrashAsCost(_)
        | TrashForDraw { .. }
        | TrashGrip(_)
        | TrashBeforeRun(_)
        | RunToll(_)
        | TrashPrograms { .. } => Some("Trash"),
        ExposeMany(_) => Some("Expose"),
        DerezMany(_) => Some("Derez"),
        _ => None,
    };
    if let Some(verb) = verb {
        row["pickVerbMessage"] = msg(verb).fields;
    }
    row
}

pub(super) fn decline(g: &Game, rule: RunnerPile) -> Value {
    let explicit_choice = matches!(rule, Look(_) | ReserveProgram(_) | ReserveInstall { .. });
    let label = match rule {
        AgendaOrPeek(_) => "Allow R&D peek",
        ReserveProgram(_) | ReserveInstall { .. } => "Skip install",
        HostFromStack if !g.selected.is_empty() => "Keep 1",
        HostPrograms | HostFromStack if g.selected.is_empty() => "Host none",
        RetrieveHosted(_) => "Leave hosted",
        Look(_) => "Keep on top",
        _ => "Decline",
    };
    let mut row = msg(label).action("choice");
    row["mode"] = "decline".into();
    row["defaultDecline"] = (!explicit_choice).into();
    if !purpose(rule).is_empty() {
        row["pickPurpose"] = purpose(rule).into();
    }
    row
}

pub(super) fn prompt(g: &Game, v: &mut DecisionView, source: Uid, rule: RunnerPile) -> Message {
    let (prompt, hint) = match rule {
        BottomDrawn { .. } => return msg("Return to stack bottom"),
        ShuffleFromGrip => return msg("Shuffle"),
        TakeProgram(_) => return msg("Add to grip"),
        TrashCopies(_) => {
            pick_group(g, v, "Trash");
            return msg("Choose cards to trash");
        }
        AgendaOrPeek(_) => (
            "Reveal an agenda from HQ?",
            msg(
                "If you reveal it, the Runner gains 1 click and draws 1 card. Otherwise they look at the top 3 cards of R&D.",
            ),
        ),
        RevealSubtype(kind) => {
            pick_group(g, v, "Reveal");
            let hint = msg("Show them to the Corp. They stay in your grip.");
            v.selection.hint = Some(hint);
            return nested("Reveal {0} cards for 1₡ each", msg(kind.name()));
        }
        SwapUnrezzedIce => {
            pick_group(g, v, "Select");
            return msg("Choose ice");
        }
        ScrapEquipment | TrashPrefix(_) => {
            pick_group(g, v, "Trash");
            return msg("Trash");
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
            v.selection.group = json!({"commitMessage":msg("Host").fields, "distinct":true});
            v.selection.progress = json!({"limit":limit,"picked":picked});
            return msg(supply.prompt);
        }
        TrashEquipmentForDraw { cards, credits } => (
            "Trash a card from the grip",
            number("Draw {0} cards", cards).join(" · ", number("Gain {0}₡", credits)),
        ),
        TrashOtherForAccess(_) => (
            "Trash one installed card",
            msg("Access 1 additional card this breach?"),
        ),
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
                fields: json!({"key":"{n} virus counters","args":{"n":n}}),
            };
            let hint = nested("−{0}", cost);
            v.selection.hint = Some(hint);
            return msg("Play an event");
        }
        ExposeOptional => return msg("Expose"),
        ReturnUnrezzed(_) => return msg("Return a card to HQ"),
        TrashToInstall => return msg("Trash a card from the grip"),
        StoreFacedown(_) => {
            pick_group(g, v, "Host");
            return msg("Choose a card to host");
        }
        ReturnHostedHq { count, .. } => {
            let hint = msg("Then the Runner may access 1 random card from HQ.");
            v.selection.hint = Some(hint);
            pick_group(g, v, "Return");
            return number("Return {0} hosted cards to HQ", count);
        }
        ReserveProgram(_) => (
            "Choose a card to install",
            number(
                "Costs shown include the {0}₡ discount.",
                g.runner_state.install_discount,
            ),
        ),
        ReserveInstall { host, keep } => {
            let count = g
                .runner_state
                .reserved
                .iter()
                .filter(|(s, _)| *s == host)
                .count();
            let hint = msg(if count > usize::from(keep) {
                "Next, shuffle 3 back into your stack. Remove any cards left over from the game."
            } else {
                "Any cards left over go back into your stack."
            });
            v.selection.hint = Some(hint);
            return msg("Install one for 2₡ less?");
        }
        ReserveRecycle { host, keep } => {
            let count = g
                .runner_state
                .reserved
                .iter()
                .filter(|(s, _)| *s == host)
                .count();
            let limit = count.min(usize::from(keep));
            pick_group(g, v, "Shuffle");
            let remainder = msg("Remove from game");
            v.selection.group["remainderMessage"] = remainder.fields;
            if count > limit {
                let hint = if count == limit + 1 {
                    msg("The other card is removed from the game.")
                } else {
                    number(
                        "The other {0} cards are removed from the game.",
                        (count - limit) as i32,
                    )
                };
                v.selection.hint = Some(hint);
            }
            return number("Shuffle {0} back into your stack", limit as i32);
        }
        ChallengeIce { site, .. } => {
            let hint = msg(
                "Otherwise, the Runner accesses 2 extra cards on their next breach of HQ or R&D this turn.",
            );
            v.selection.hint = Some(hint);
            return g.servers.get(site).map_or_else(
                || msg("Trash"),
                |s| nested("Trash 1 ice protecting {0}?", server(&s.id)),
            );
        }
        CorpDerez => return msg("Derez"),
        CorpRez => return msg("Rez"),
        InstallProgramFree(_) => return msg("Choose a card to install"),
        ReturnInstalled(_) => return msg("Return a card to the grip"),
        HostFromStack => {
            let hint=g.selected.first().and_then(|uid|g.piece(*uid)).map_or_else(
                ||msg("Choose up to 2 different titles. You can take 1 into your grip each turn."),
                |p|nested("Already chosen · {0}",printed(p.id)));
            v.selection.hint = Some(hint);
            return g.piece(source).map_or_else(
                || msg("Host"),
                |p| nested("Host a virus or weapon on {0}?", printed(p.id)),
            );
        }
        RetrieveHosted(host) => {
            if g.hosted.iter().filter(|p| p.host == Some(host)).count() == 1
                && let Some(p) = g.piece(host)
            {
                let hint = nested("Taking the last card trashes {0}.", printed(p.id));
                v.selection.hint = Some(hint);
            }
            return msg("Take a hosted card into your grip?");
        }
        HostEquipment | HostPrograms => {
            if rule == HostPrograms {
                let picked: Vec<_> = g.selected.iter().map(|uid| g.uid(*uid)).collect();
                let limit = picked.len()
                    + g.runner
                        .hand
                        .iter()
                        .filter(|p| p.id.card().kind == crate::Kind::Program)
                        .count();
                v.selection.progress = json!({"picked":picked,"limit":limit});
                if !g.selected.is_empty() {
                    return msg("Host another program?");
                }
            }
            let (prompt, hint) = if rule == HostPrograms {
                (
                    "Host programs on {0}",
                    msg("They stay inactive. Once per turn you can pay to install one."),
                )
            } else {
                (
                    "Host equipment on {0}",
                    msg("It stays uninstalled until you pay to install it."),
                )
            };
            v.selection.hint = Some(hint);
            return g
                .piece(source)
                .map_or_else(|| msg("Host"), |p| nested(prompt, printed(p.id)));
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
        HostOnResource => return msg("Choose a resource"),
        TrashConnection => return msg("Trash"),
        TrashForPrice(Kind::Hardware) => return msg("Trash 1 hardware"),
        TrashForPrice(_) => return msg("Choose programs to trash"),
        AccessRoot => return msg("Access"),
        AdvanceRemote { .. } => return msg("Advancement counters"),
        BlockRemoteRez => return msg("Cannot rez"),
        ExposeIce => return msg("Choose ice"),
        ExposeRemote => return msg("Expose"),
        TrashArchivedCopy => return msg("Trash a rezzed copy?"),
        WatchRez | ForceRez | AddPrimarySubtypes | DerezIce | TrashNewIce | TrashPassedIce => {
            return msg("Choose ice");
        }
        TrashForDraw { .. } => {
            pick_group(g, v, "Trash");
            return msg("Trash");
        }
        TrashCorp(n) => {
            pick_group(g, v, "Trash");
            let hint = msg("Then the Corp chooses 1 of your installed cards to trash.");
            v.selection.hint = Some(hint);
            return if n == 2 {
                msg("Trash 2 installed Corp cards")
            } else {
                number("Trash {0} installed Corp cards", n)
            };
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
        CounterForfeit(_) | ForfeitForPoints(_) | Forfeit => return msg("Forfeit an agenda"),
        Expose | ExposeRoot | PredictExposure { .. } => return msg("Expose"),
        ExposeMany(_) => {
            pick_group(g, v, "Expose");
            return msg("Expose");
        }
        RecycleTrash(_) => return msg("Shuffle back a card with a trash ability?"),
        Recycle(_) => {
            pick_group(g, v, "Shuffle");
            return msg("Shuffle into stack");
        }
        TrashOne | TrashToWeakenIce(_) => return msg("Trash a card from the grip"),
        RunToll(_) => {
            pick_group(g, v, "Trash");
            return msg("Trash from grip to break or jack out");
        }
        TrashBeforeRun(_) => {
            pick_group(g, v, "Trash");
            return msg("Trash");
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
            v.selection.group["distinct"] = true.into();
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
    v.selection.hint = Some(hint);
    msg(prompt)
}
