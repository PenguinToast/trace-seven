//! Event resolutions, run targets, and private Runner installations.
use super::*;
use runner::{Choice, HeapOffer, Pending, ProgramPrompt};
use trace7_cards::selection::{GripInstall, StackChoice};
mod modes;

fn protection_name(g: &Game, p: &Piece) -> Message {
    let matches = || {
        g.rig
            .iter()
            .filter(|q| q.faceup && q.host.is_none() && q.id == p.id)
    };
    if matches().count() > 1
        && let Some(i) = matches().position(|q| q.uid == p.uid)
    {
        printed(p.id).join(" ", number("#{0}", i as i64 + 1))
    } else {
        printed(p.id)
    }
}

fn stack_recovery(g: &Game) -> bool {
    matches!(
        g.runner_pending,
        Some(Pending::Stack {
            search: trace7_cards::selection::StackChoice::Resource(_),
            ..
        })
    )
}

fn quantity(n: i16) -> Value {
    let mut row = Message {
        fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
    }
    .action("choice");
    row["mode"] = n.into();
    row
}

pub(in crate::view) fn runner_choice(g: &Game, a: &Choice) -> Value {
    if matches!(&g.runner_pending, Some(Pending::DiscountCost(_))) {
        return match a {
            Choice::Pick(uid) => g
                .piece(*uid)
                .map_or(Value::Null, |p| actions::select(g, p, "")),
            Choice::Pass => {
                let mut row = msg("Decline").action("choice");
                row["mode"] = "decline".into();
                row["defaultDecline"] = true.into();
                row
            }
            _ => Value::Null,
        };
    }
    if let Some(Pending::Protection(offer)) = &g.runner_pending {
        use runner::protect::{Cost, Step};
        match (offer.step, a) {
            (Step::Protect, Choice::Pick(uid)) => {
                let Some(p) = g.piece(*uid) else {
                    return Value::Null;
                };
                let mut row = target(g, p, "select", "");
                let verb = msg("Protect");
                row["pickVerbMessage"] = verb.fields;
                return row;
            }
            (Step::TrashFromGrip(_), Choice::Pick(uid)) => {
                let Some(p) = g.piece(*uid) else {
                    return Value::Null;
                };
                return target(g, p, "select", "trash");
            }
            (Step::Fund(_), Choice::Amount(option)) => {
                let Cost::Hardware(price) = offer.cost else {
                    return Value::Null;
                };
                let Some(source) = g.piece(offer.source) else {
                    return Value::Null;
                };
                return if *option == 0 {
                    number("Pay {0}₡", price).action("choice")
                } else {
                    nested("Trash {0}", protection_name(g, source)).action("choice")
                };
            }
            _ => {}
        }
    }
    match a {
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::CounterRewards { .. })) => {
            let Some(Pending::CounterRewards {
                each, remaining, ..
            }) = &g.runner_pending
            else {
                return Value::Null;
            };
            let mut row = if *n == 0 {
                msg("Decline")
            } else {
                encounter::counter_cost(usize::from(*each) * (*n as usize), "virus")
            }
            .action("choice");
            row["mode"] = (*n).into();
            if remaining.len() >= 5 && *n as usize == remaining.len() {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::VariableInstall { .. })) => {
            let Some(Pending::VariableInstall { price, .. }) = &g.runner_pending else {
                return Value::Null;
            };
            let pay = price.cost(*n);
            let mut row = number("{0}₡", *n).action("choice");
            let heading = msg(if price.rate == 1 {
                "Power counters"
            } else {
                "Install cost"
            });
            let mut offer = json!({"value":*n,"pay":pay,"heading":heading.fields});
            if price.draw && price.adjustment >= 0 {
                let wanted = runner::hand_size(g)
                    .min(g.runner.deck.len())
                    .min(price.maximum as usize);
                if *n as usize == wanted {
                    offer["preferred"] = true.into();
                }
            } else if !price.draw && *n == 0 {
                offer["preview"] = msg("Trash this card")
                    .join(" · ", number("Pay {0}₡", pay))
                    .fields;
            }
            row["amountOffer"] = offer;
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::Stack { .. })) => match n {
            -1 => msg("Decline"),
            0 => msg("Shuffle only"),
            _ => number("Move {0} copies to the heap", *n),
        }
        .action("choice"),
        Choice::Pick(uid) if matches!(g.runner_pending, Some(Pending::InterfaceCost(_))) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let mut row = target(g, p, "select", "trash");
            if let Some(Pending::InterfaceCost(payment)) = &g.runner_pending
                && matches!(payment.terms.cost, trace7_cards::ice::InterfaceCost::TrashGrip(n) if n > 1)
            {
                row["pickVerb"] = "Trash".into();
            }
            row
        }
        Choice::Pick(uid) if matches!(g.runner_pending, Some(Pending::BoardTarget { .. })) => {
            let Some(Pending::BoardTarget { source }) = g.runner_pending else {
                return Value::Null;
            };
            let Some(rule) = runner::targets::rule(g, source) else {
                return Value::Null;
            };
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let mut row = target(g, p, "select", rule.action.purpose());
            if matches!(
                rule.action,
                trace7_cards::selection::BoardAction::RehostNonAi { optional: true }
            ) {
                let verb = msg("Host here");
                row["pickVerbMessage"] = verb.fields;
            }
            row
        }
        Choice::Mode(key) => {
            let Some(source) = g.reward_source() else {
                return modes::offer(g, *key);
            };
            let Some(reward) = g.reward(source, *key) else {
                return Value::Null;
            };
            let label = Message::from_text(reward.label, g.piece(source).map(|p| p.id));
            let gain = matches!(reward.effect, Some(trace7_cards::Effect::Gain(_)))
                .then(|| label.fields.clone());
            let mut row = label.action("choice");
            if let Some(mode) = reward.mode {
                row["mode"] = mode.into();
                row["pickPurpose"] = "mode".into();
            }
            if let Some(effect) = gain {
                row["terms"] = json!({"effect":effect, "creditGain":true});
            }
            row
        }
        Choice::Assign(site)
            if matches!(g.runner_pending, Some(Pending::ChooseBreachServer { .. })) =>
        {
            let mut row = site
                .as_deref()
                .map_or_else(|| msg("Decline"), server)
                .action("choice");
            if matches!(
                g.runner_pending,
                Some(Pending::ChooseBreachServer {
                    skip_first: true,
                    ..
                })
            ) {
                row["mode"] = site.as_deref().unwrap_or("skip").into();
            }
            row
        }
        Choice::Assign(Some(site))
            if g.prompt.is_some_and(|p| {
                p.effect
                    == crate::Effect::Corp(trace7_cards::CorpEffect::SelectCards(
                        trace7_cards::Selection::OfferRun(None),
                    ))
            }) =>
        {
            server(site).action("choice")
        }
        Choice::Assign(site)
            if matches!(g.runner_pending, Some(Pending::RunTarget { .. }))
                || g.prompt.is_some_and(|p| {
                    p.effect == crate::Effect::Corp(trace7_cards::CorpEffect::ChooseRunToDeny)
                }) =>
        {
            site.as_deref()
                .map_or_else(|| msg("Decline"), server)
                .action("choice")
        }
        Choice::Assign(Some(id))
            if matches!(g.runner_pending, Some(Pending::ChallengeServer { .. })) =>
        {
            let mut row = server(id).action("choice");
            row["pickPurpose"] = "targetServer".into();
            row
        }
        Choice::Assign(Some(id))
            if matches!(g.runner_pending, Some(Pending::ServerIceTrash { .. })) =>
        {
            let mut row = server(id).action("choice");
            row["mode"] = id.as_str().into();
            row["pickPurpose"] = "targetServer".into();
            row
        }
        Choice::Assign(Some(id))
            if matches!(g.runner_pending, Some(Pending::CentralAccess { .. })) =>
        {
            let mut row = server(id).action("choice");
            row["mode"] = id.as_str().into();
            row
        }
        Choice::Assign(Some(id))
            if matches!(g.runner_pending, Some(Pending::DesignateServer { .. })) =>
        {
            let mut row = server(id).action("choice");
            if let Some(Pending::DesignateServer { source }) = g.runner_pending
                && let Some(p) = g.piece(source)
                && crate::view::choices::designated_reward(p.id).is_some()
            {
                row["mode"] = id.as_str().into();
                row["pickPurpose"] = "targetServer".into();
            } else if let Some(Pending::DesignateServer { source }) = g.runner_pending
                && let Some(p) = g.piece(source)
                && definition(p.id).is_some_and(|d| {
                    d.modifiers.iter().any(|m| {
                        matches!(
                            m,
                            trace7_cards::Modifier::BreakAtDesignation(_)
                                | trace7_cards::Modifier::DesignatedInstallTax(_)
                        )
                    })
                })
            {
                row["mode"] = id.as_str().into();
            }
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::AdjustPower { .. })) => {
            let mut row = msg(if *n == 1 {
                "+1 power"
            } else {
                "Spend 1 power counter"
            })
            .action("choice");
            row["mode"] = if *n == 1 { "add" } else { "remove" }.into();
            row["pickPurpose"] = "mode".into();
            row
        }
        Choice::Assign(Some(id))
            if g.prompt.is_some_and(|prompt| {
                prompt.effect == crate::Effect::Corp(trace7_cards::CorpEffect::RedirectEncounter)
            }) =>
        {
            let mut row = server(id).action("choice");
            row["mode"] = id.as_str().into();
            row
        }
        Choice::Assign(site) => {
            let mut row = site
                .as_deref()
                .map_or_else(|| msg("Decline"), server)
                .action("choice");
            row["mode"] = site.as_deref().unwrap_or("decline").into();
            row["pickPurpose"] = "targetServer".into();
            row
        }
        Choice::Type(kind)
            if matches!(g.runner_pending, Some(Pending::ChooseInstallType { .. })) =>
        {
            let mut row = msg(kind.name()).action("choice");
            row["mode"] = kind.name().into();
            row
        }
        Choice::Type(kind) => breach::card_type(*kind),
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::DerezPower { .. })) => {
            let Some(Pending::DerezPower { source, target, .. }) = g.runner_pending else {
                return Value::Null;
            };
            let total = g.piece(source).map_or(0, |p| p.power);
            let strength = crate::run::strength(g, target).unwrap_or(0);
            let result = if *n >= strength { "Derez" } else { "No derez" };
            let mut row = number("{0}", *n).join(" · ", msg(result)).action("choice");
            row["mode"] = (*n).into();
            if total >= 4
                && *n
                    == if strength <= total {
                        strength.max(0)
                    } else {
                        0
                    }
            {
                row["amountOffer"] = json!({"value": n, "preferred": true});
            }
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::AccessPower { .. })) => {
            let Some(Pending::AccessPower { source, .. }) = g.runner_pending else {
                return Value::Null;
            };
            let label = g
                .piece(source)
                .and_then(|p| definition(p.id)?.access_amounts?.amounts.get(*n as usize));
            let mut row = if let Some(label) = label {
                msg(label)
            } else if *n == 0 {
                msg("None")
            } else {
                number("Spend {0}", *n)
            }
            .action("choice");
            row["mode"] = (*n).into();
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::AccessVirus { .. })) => {
            let Some(Pending::AccessVirus { source }) = g.runner_pending else {
                return Value::Null;
            };
            let amount = format!("+{n}");
            let mut row = Message {
                fields: json!({"key":"Access {0}","args":{"0":amount}}),
            }
            .action("choice");
            row["mode"] = (*n).into();
            if *n >= 4 && g.piece(source).is_some_and(|p| g.viruses(p) == n + 1) {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Subtype(kind)
            if matches!(
                g.prompt.map(|p| p.effect),
                Some(Effect::Predict(
                    trace7_cards::selection::Prediction::NameClass
                ))
            ) =>
        {
            let name = match kind.as_ref() {
                "code gate" => "Code gate",
                "sentry" => "Sentry",
                "barrier" => "Barrier",
                _ => return Value::Null,
            };
            msg(name).action("choice")
        }
        Choice::Subtype(kind) => {
            let kind = kind.as_ref();
            let name = || msg(if kind == "next" { "NEXT" } else { kind });
            let Some(Pending::ChooseSubtype { ice, .. }) = g.runner_pending else {
                let mut row = name().action("choice");
                if matches!(g.runner_pending, Some(Pending::DeclareClass { .. })) {
                    row["mode"] = kind.into();
                }
                return row;
            };
            let present = g.piece(ice).is_some_and(|p| g.ice_has_type(p, kind));
            let mut row = if present {
                nested("{0} · already present", name())
            } else {
                name()
            }
            .action("choice");
            row["message"] = json!({"kind":"iceType", "type":kind, "present":present});
            if present {
                row["terms"] = json!({"effect":name().fields, "detail":{"key":"already present"}});
            }
            row
        }
        Choice::Area(area) => msg(area.label()).action("choice"),
        Choice::Decline
            if matches!(
                g.runner_pending,
                Some(Pending::Temporary {
                    prompt: ProgramPrompt::ChoosePile,
                    ..
                })
            ) =>
        {
            msg("Decline").action("choice")
        }
        Choice::Amount(n) => {
            let text = match g.prompt.map(|p| p.effect) {
                Some(Effect::Predict(trace7_cards::selection::Prediction::Number(_))) => {
                    let mut row = quantity(*n);
                    row["amountOffer"] = json!({"value":n,"deliberate":true});
                    return row;
                }
                Some(Effect::AdvanceForCredits { reward, .. }) => {
                    let key = if *n == 1 {
                        "{n} advancement counter"
                    } else {
                        "{n} advancement counters"
                    };
                    let count = Message {
                        fields: json!({"key":key,"args":{"n":n}}),
                    };
                    return count
                        .join(" · ", number("Gain {0}₡.", *n * reward))
                        .action("choice");
                }
                Some(Effect::TrashForRun {
                    minimum,
                    per_access,
                    ..
                }) => {
                    let mut row = quantity(*n);
                    if g.runner.hand.len() >= usize::from(minimum) + 4 {
                        let extra = format!("+{}", *n / i16::from(per_access));
                        let accesses = Message {
                            fields: json!({"key":"Access {0}", "args":{"0":extra}}),
                        };
                        let preview =
                            number("Trash {0} cards from your grip", *n).join(" · ", accesses);
                        row["amountOffer"] = json!({
                            "value":n, "preferred":*n == i16::from(minimum), "preview":preview.fields,
                        });
                    }
                    return row;
                }
                Some(Effect::ClaimAndTrash) => {
                    let mut row = quantity(*n);
                    if let Some(max) = g.prompt.and_then(|q| g.piece(q.source)).map(|p| p.credits)
                        && max >= 4
                    {
                        let preview = number("Take {0}₡", *n).join(" · ", msg("Trash this card"));
                        row["amountOffer"] = json!({
                            "value":n, "preferred":*n == max, "preview":preview.fields,
                        });
                    }
                    return row;
                }
                Some(Effect::OfferReplacement(trace7_cards::AlternativeBreach::Payout)) => {
                    let mut row = number("Take {0}₡", *n).action("choice");
                    row["mode"] = (*n).into();
                    if let Some(max) = g.prompt.and_then(|q| g.piece(q.source)).map(|p| p.credits)
                        && max >= 3
                    {
                        row["amountOffer"] = json!({"value":*n,"preferred":*n==max});
                    }
                    return row;
                }
                Some(Effect::OfferReplacement(trace7_cards::AlternativeBreach::Position(_))) => {
                    return number("Position {0}", *n).action("choice");
                }
                Some(Effect::RunInstruction(rule)) => {
                    return breach::instruction_amount(g, rule, *n);
                }
                Some(Effect::ReplaceBreach(rule)) => return breach::amount(g, rule, *n),
                Some(Effect::ChooseTags(trace7_cards::selection::TagOffer::TrashToAvoid(_))) => {
                    let mut row = if *n == 0 {
                        msg("Decline")
                    } else {
                        number("Prevent {0}", *n)
                    }
                    .action("choice");
                    row["mode"] = (*n).into();
                    return row;
                }
                Some(Effect::ChooseTags(trace7_cards::selection::TagOffer::PayToAvoid(unit))) => {
                    let mut row = if *n == 0 {
                        msg("Decline")
                    } else {
                        number("Prevent {0}", *n).join(" · ", number("{0}₡", n * unit))
                    }
                    .action("choice");
                    row["mode"] = (*n).into();
                    // The separate decline is not a purchasable quantity.
                    // Short menus use direct buttons with no preferred amount.
                    if *n >= 5
                        && !g.is_tagged()
                        && g.runner_state
                            .tag_windows
                            .last()
                            .is_some_and(|window| i16::from(window.remaining) == *n)
                    {
                        row["amountOffer"] = json!({"value":n,"preferred":true});
                    }
                    return row;
                }
                Some(Effect::ChooseTags(trace7_cards::selection::TagOffer::Remove(_))) => {
                    return nested("Remove {0}", number("{0} tag", *n)).action("choice");
                }
                Some(Effect::ChooseTags(trace7_cards::selection::TagOffer::Amount(_))) => {
                    n.to_string()
                }
                _ => format!("{n}₡"),
            };
            let mut row = Message {
                fields: json!({"key":"{0}","args":{"0":text}}),
            }
            .action("choice");
            row["mode"] = (*n).into();
            if let Some(prompt) = g.prompt
                && matches!(
                    prompt.effect,
                    Effect::ChooseTags(trace7_cards::selection::TagOffer::PayToRemove)
                )
                && g.removable_for_credits(prompt.source) >= 4
            {
                let maximum = i16::from(g.removable_for_credits(prompt.source));
                let tag = Message::from_text(
                    trace7_cards::ability::Text::Count(
                        if *n == 1 { "{n} tag" } else { "{n} tags" },
                        i32::from(*n),
                    ),
                    None,
                );
                let preview = number("Pay {0}₡", *n).join(" · ", nested("Remove {0}", tag));
                row["amountOffer"] =
                    json!({"value":n,"preferred":*n==maximum,"preview":preview.fields});
            }
            if let Some(Pending::CombinedPump { fee, .. }) = g.runner_pending
                && fee > 0
            {
                row["creditCost"] = (n + fee).into();
                row["amountOffer"] = json!({"value":n,"pay":n + fee});
            }
            row
        }
        Choice::Resource(c) => resource::offer(g, *c),
        Choice::SkipEncounterCopies(uid) | Choice::SkipArchiveCopies(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            skip_copies(
                p,
                if matches!(a, Choice::SkipArchiveCopies(_)) {
                    DeclineScope::Card
                } else {
                    DeclineScope::Encounter
                },
            )
        }
        Choice::Order(uid) | Choice::OrderPart(uid, _) => {
            use crate::Event::*;
            let Some(Pending::Order { remaining }) = &g.runner_pending else {
                return Value::Null;
            };
            let offered = remaining.iter().filter(|t| !t.deferred);
            let Some(trigger) = g.ordered_runner_trigger(a) else {
                return Value::Null;
            };
            let key = match trigger.event {
                TurnStarted => Some("turnStart"),
                EncounterFromHeap
                | EncounteredIce
                | OwnEncounter
                | OwnFirstEncounter
                | FirstEncounterThisRun
                | EncounterAfterRez
                | HostEncountered => Some("encounter"),
                FirstCore | GeneticsDamage => Some("damage"),
                DiscardEnded | DelayedTurnEnd | InstallationTurnEnded | CreditSpentTurnEnded => {
                    Some("turnEnd")
                }
                RunStarted | FirstRunStarted | FirstRdRun => Some("runStart"),
                WouldEndRun => Some("wouldEndRun"),
                FirstResourceAction => Some("action"),
                RunnerActionPhaseEnded => Some("actionEnd"),
                UnsuccessfulRunEnded => Some("runEnd"),
                RunnerPoolEmptied => Some("noCredits"),
                MemoryFull => Some("memoryFull"),
                WhileTagged => Some("tag"),
                FirstTagEscape => Some("removeTag"),
                GripOrDeckTrash
                | NetOrMeatDamageTrash
                | FirstGripOrStackTrash
                | PaidTrash
                | FirstRigTrash
                | FirstTrashedOwn
                | FirstEventTrashed
                | RunnerTrashedHardware
                | FirstCorpCardTrashedByRunner
                | InstalledProgramTrashed => Some("trash"),
                FirstEventPlayed | FirstRunEventPlayed => Some("played"),
                Installed
                | NonzeroCostInstall
                | VirusInstalled
                | FirstVirusInstalled
                | HostedProgramInstalled
                | HostedCardInstalled
                | EquipmentInstalled
                | FirstGripProgramInstalled
                | FirstProgramInstalled
                | HeapInstalled => Some("install"),
                Scored => Some("score"),
                Stolen => Some("steal"),
                IceRezzed | FirstIceRezzed => Some("rez"),
                RemoteCreated | FirstRootInstall => Some("install"),
                RdBreach | HqBreach => Some("breach"),
                FirstInstalledSpend | FirstCompanion => Some("spendInstalled"),
                HqAccessCount | RdAccessCount => Some("accessCount"),
                RdMultiAccess => Some("accessCount"),
                ArchivesFlipped => Some("archivesFlipped"),
                LeftOutsideArchives | LeftTrashableCard | LeftRdCard => Some("accessEnd"),
                BeforeArchivesAccess => Some("beforeArchivesAccess"),
                _ => None,
            };
            g.piece(*uid).map_or(Value::Null, |p| {
                let public = trigger.public_subject(g);
                let title = public.map(|p| p.id).or_else(|| {
                    if matches!(a, Choice::OrderPart(..)) && trigger.event == RunnerCardDrawn {
                        g.ordered_draw_subject(&crate::Action::Runner(a.clone()))
                    } else {
                        None
                    }
                });
                let mut row = order_entry(
                    g,
                    p,
                    Some(trigger.event),
                    key,
                    title,
                    offered.map(|t| t.source),
                );
                if let Some(subject) = public {
                    row["triggerSubject"] = g.handle(subject).into();
                }
                if let Some(play) = trigger.original_source() {
                    // The current hand slot may be private. The order menu
                    // refers to the original play, just like its receipts.
                    row["card"] = g.journal_handle(play).into();
                    if trigger.event == DelayedTurnEnd
                        && let Some(program) = public
                    {
                        row["triggerMessage"] = printed(program.id).fields;
                    }
                    let mut same = remaining.iter().filter(|t| {
                        t.source == trigger.source
                            && t.event == trigger.event
                            && t.public_subject(g).map(|q| q.uid) == public.map(|q| q.uid)
                    });
                    if same.clone().nth(1).is_some()
                        && let Some(i) = same.position(|t| std::ptr::eq(t, trigger))
                    {
                        row["labelMessage"] = printed(play.print)
                            .join(" · ", number("#{0}", i as i64 + 1))
                            .fields;
                    }
                }
                row
            })
        }
        Choice::Pick(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            match g.runner_pending {
                Some(Pending::ScoreToll { .. }) => return target(g, p, "select", ""),
                Some(Pending::SpendVirus(ref payment)) if payment.installment().is_some() => {
                    let mut row = target(g, p, "select", "");
                    row["pickVerbMessage"] = msg("Spend 1").fields;
                    return row;
                }
                Some(Pending::Temporary {
                    prompt: ProgramPrompt::Used,
                    ..
                }) => {
                    return target(g, p, "select", "trash");
                }
                Some(Pending::SelectForStorage { source, .. }) => {
                    let mut action = actions::link(g, p, printed(p.id).action("select"));
                    if let Some(rule) = runner::holding::batch_rule(g, source) {
                        if let Some(group) = rule.group {
                            action["pickVerbMessage"] = msg(group).fields;
                        } else {
                            action["pickPurpose"] = "host".into();
                        }
                        if matches!(rule.area, trace7_cards::selection::BatchArea::Stack) {
                            action["pickByTitle"] = true.into();
                        }
                    }
                    return action;
                }
                Some(Pending::InstallHeld { .. }) => return actions::pick_install(g, p),
                _ => {}
            }
            if let Some(Pending::HostFromPile {
                source,
                area: Some(area),
            }) = g.runner_pending
            {
                let Some(offered) = runner::program_hosts::proposed(g, source, p) else {
                    return Value::Null;
                };
                let mut row = actions::pick_install(g, &offered);
                if area != trace7_cards::selection::ProgramArea::Grip {
                    row["pickByTitle"] = true.into();
                }
                return row;
            }
            if matches!(g.runner_pending, Some(Pending::Replenish { .. })) {
                return target(g, p, "select", "");
            }
            if let Some(Pending::Swap { source, .. }) = g.runner_pending
                && let Some(key) = g.ice_exchange(source).and_then(|rule| rule.verb)
            {
                let mut row = target(g, p, "select", "");
                let verb = msg(key);
                row["pickVerbMessage"] = verb.fields;
                return row;
            }
            if matches!(g.runner_pending, Some(Pending::MoveProgram { .. })) {
                return target(g, p, "select", "");
            }
            if let Some(Pending::TradeRig { source }) = g.runner_pending
                && let Some(trade) = g.trade(source)
            {
                let mut row = target(g, p, "select", trade.purpose);
                if matches!(
                    trade.payment,
                    trace7_cards::selection::trade::Payment::ReturnToGrip
                ) {
                    row["pickVerbMessage"] = msg("To grip").fields;
                }
                return row;
            }
            if matches!(
                g.runner_pending,
                Some(Pending::RemoveFromHeap { .. } | Pending::RunBoost { .. })
            ) {
                return target(g, p, "select", "");
            }
            if matches!(g.runner_pending, Some(Pending::InstallOtherProgram { .. })) {
                return actions::pick_install(g, p);
            }
            if matches!(g.runner_pending, Some(Pending::MarkIce { .. })) {
                return target(g, p, "select", "markIce");
            }
            if matches!(
                g.runner_pending,
                Some(
                    Pending::TrashGrip { .. }
                        | Pending::TradeProgram { .. }
                        | Pending::RecycleInstalled { .. }
                        | Pending::TrashInstalled { .. }
                )
            ) {
                return target(g, p, "select", "trash");
            }
            if matches!(
                g.runner_pending,
                Some(Pending::Return {
                    owner: Side::Runner,
                    ..
                })
            ) {
                let mut row = target(g, p, "select", "");
                let verb = number("Return −{0}₡", p.id.card().cost.unwrap_or(0));
                row["pickVerbMessage"] = verb.fields;
                row
            } else if matches!(
                g.runner_pending,
                Some(
                    Pending::Grip { .. }
                        | Pending::ChooseSetAside { .. }
                        | Pending::Discount { .. }
                        | Pending::Temporary { .. }
                        | Pending::HeapProgram { .. }
                        | Pending::HeapBatch { .. }
                        | Pending::StackInstall { .. }
                        | Pending::Stack { .. }
                )
            ) {
                let mut row = actions::pick_install(g, p);
                if matches!(
                    g.runner_pending,
                    Some(Pending::Stack {
                        search: StackChoice::InstallFromTop { .. },
                        ..
                    })
                ) {
                    // Top cards retain their physical positions, including duplicate prints.
                    if let Some(slot) = g.runner.deck.iter().position(|q| p.uid == q.uid) {
                        row["deckPosition"] = (slot + 1).into();
                    }
                    return row;
                }
                let private_pile = match g.runner_pending {
                    Some(Pending::Temporary {
                        prompt: ProgramPrompt::Heap | ProgramPrompt::Stack,
                        ..
                    }) => true,
                    Some(Pending::Discount {
                        cards: Some(GripInstall::RevealedTop { .. }),
                        ..
                    }) => true,
                    Some(Pending::Discount {
                        cards: Some(trace7_cards::selection::GripInstall::ReinstallProgram),
                        ..
                    }) => g.runner.discard.iter().any(|q| q.uid == p.uid),
                    _ => false,
                };
                if private_pile
                    || matches!(
                        g.runner_pending,
                        Some(
                            Pending::StackInstall { .. }
                                | Pending::Stack { .. }
                                | Pending::HeapProgram { .. }
                                | Pending::HeapBatch { .. }
                        )
                    )
                {
                    row["pickByTitle"] = true.into();
                }
                row
            } else {
                target(g, p, "select", "")
            }
        }
        Choice::Pass if matches!(g.runner_pending, Some(Pending::SelectForStorage { .. })) => {
            let Some(Pending::SelectForStorage { source, picked, .. }) = g.runner_pending.as_ref()
            else {
                unreachable!()
            };
            let Some(rule) = runner::holding::batch_rule(g, *source) else {
                return msg("Decline").action("choice");
            };
            let mut row =
                Message::from_text((rule.decline)(picked.len()), g.piece(*source).map(|p| p.id))
                    .action("choice");
            row["mode"] = "decline".into();
            if rule.group.is_none() {
                row["pickPurpose"] = "host".into();
            }
            row["defaultDecline"] =
                matches!(rule.area, trace7_cards::selection::BatchArea::Stack).into();
            row
        }
        Choice::Pass
            if matches!(
                g.runner_pending,
                Some(Pending::RunToll { .. } | Pending::Route { .. })
            ) =>
        {
            msg("Continue without running").action("choice")
        }
        Choice::Pass
            if let Some(Pending::Swap { source, .. }) = g.runner_pending
                && let Some(key) = g.ice_exchange(source).and_then(|rule| rule.decline) =>
        {
            let mut row = msg(key).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row
        }
        Choice::Pass => {
            if let Some(Pending::BoardTarget { source }) = g.runner_pending
                && let Some(host) = g
                    .piece(source)
                    .and_then(|p| p.host)
                    .and_then(|id| g.piece(id))
            {
                let mut row = nested("Keep on {0}", printed(host.id)).action("choice");
                row["mode"] = "decline".into();
                row["defaultDecline"] = true.into();
                return row;
            }
            let stack = match g.runner_pending {
                Some(Pending::Stack { search, .. }) => Some(search),
                _ => None,
            };
            let play = matches!(stack, Some(StackChoice::PlayMatching));
            let inspect = matches!(stack, Some(StackChoice::InstallFromTop { .. }));
            let search = matches!(
                g.runner_pending,
                Some(Pending::Temporary {
                    prompt: ProgramPrompt::Stack,
                    ..
                })
            ) || matches!(
                g.runner_pending,
                Some(Pending::StackInstall { .. } | Pending::HostFromPile { .. })
            ) || play
                || (!inspect && stack.is_some_and(StackChoice::installs));
            let heap = matches!(
                g.runner_pending,
                Some(
                    Pending::HeapBatch { .. }
                        | Pending::Temporary {
                            prompt: ProgramPrompt::Heap,
                            ..
                        }
                )
            );
            let discount = matches!(
                g.runner_pending,
                Some(
                    Pending::Temporary {
                        prompt: ProgramPrompt::Grip,
                        ..
                    } | Pending::Discount { .. }
                        | Pending::ChooseSetAside { .. }
                )
            );
            let trash_on_skip = matches!(
                g.runner_pending,
                Some(Pending::Discount {
                    cards: Some(rule), ..
                }) if rule.trash_on_skip().is_some()
            );
            let found = matches!(
                g.runner_pending,
                Some(Pending::Discount {
                    cards: Some(trace7_cards::selection::GripInstall::JustFound(_)),
                    ..
                })
            );
            let explicit_skip = matches!(
                g.runner_pending,
                Some(Pending::Discount {
                    cards: Some(GripInstall::UpTo(_) | GripInstall::OptionalEquipment),
                    ..
                })
            );
            let mut row = msg(
                if let Some(Pending::RunBoost { ref selected, .. }) = g.runner_pending {
                    if selected.is_empty() { "None" } else { "Done" }
                } else if trash_on_skip {
                    "Trash"
                } else if search {
                    "Shuffle only"
                } else if matches!(g.runner_pending, Some(Pending::RecycleInstalled { .. })) {
                    "Keep your cards"
                } else if matches!(
                    g.runner_pending,
                    Some(Pending::Discount {
                        cards: Some(
                            trace7_cards::selection::GripInstall::ProgramsUpTo(_)
                                | trace7_cards::selection::GripInstall::HardwareOrResourcesUpTo(_)
                        ),
                        ..
                    })
                ) {
                    "Decline"
                } else if discount || heap {
                    "Skip install"
                } else {
                    "Decline"
                },
            )
            .action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] =
                (!search && !heap && !trash_on_skip && !found && !explicit_skip).into();
            if matches!(g.runner_pending, Some(Pending::RecycleInstalled { .. })) {
                row["pickPurpose"] = "trash".into();
                row["defaultDecline"] = false.into();
            }
            if let Some(Pending::TradeRig { source }) = g.runner_pending
                && let Some(trade) = g.trade(source)
            {
                row["pickPurpose"] = trade.purpose.into();
            }
            if (search && !play)
                || inspect
                || heap
                || discount
                || matches!(g.runner_pending, Some(Pending::Grip { .. }))
            {
                row["pickPurpose"] = "install".into();
            }
            row
        }
        Choice::Run(id) => {
            let mut row = server(id).action("choice");
            if !g.route_is_direct() {
                return row;
            }
            row["mode"] = id.as_str().into();
            row["pickPurpose"] = "run".into();
            run_fee::picker(g, id, &mut row);
            row
        }
        Choice::Replace(uid) | Choice::Trash(uid) | Choice::Host(uid) | Choice::Reveal(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            match a {
                Choice::Reveal(_) => {
                    let recovery = stack_recovery(g);
                    let mut row = actions::select(g, p, if recovery { "recover" } else { "" });
                    if recovery
                        || !matches!(
                            g.runner_pending,
                            Some(
                                Pending::SearchToGrip { .. }
                                    | Pending::Stack { .. }
                                    | Pending::RevealedStack(_)
                            )
                        )
                    {
                        row["pickVerbMessage"] = msg("Reveal").fields;
                    }
                    row["pickByTitle"] = true.into();
                    row
                }
                Choice::Host(_) if p.id.card().side == Side::Runner => {
                    let Some(Pending::Host { incoming }) = g.runner_pending.as_ref() else {
                        return Value::Null;
                    };
                    let Some((_, price)) = runner::program_hosts::choices(g, incoming, 0)
                        .find(|(q, _)| q.uid == p.uid)
                    else {
                        return Value::Null;
                    };
                    let mut row = target(g, p, "select", "host");
                    let verb = msg("Host here").join(" · ", number("{0}₡", price));
                    row["pickVerbMessage"] = verb.fields;
                    row
                }
                Choice::Host(_) => target(g, p, "select", "hostOnIce"),
                Choice::Trash(_) => actions::select(g, p, "trash"),
                _ => actions::select(g, p, "replace"),
            }
        }
        Choice::Decline if matches!(g.runner_pending, Some(Pending::Host { .. })) => {
            let Some(Pending::Host { incoming }) = g.runner_pending.as_ref() else {
                return Value::Null;
            };
            let mut row =
                number("Install separately · {0}₡", runner::cost(g, incoming)).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "host".into();
            row
        }
        Choice::Keep | Choice::Decline => {
            let replace = matches!(a, Choice::Keep);
            let mut row = msg(if replace { "Decline" } else { "Shuffle only" }).action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = replace.into();
            if replace {
                row["pickPurpose"] = "replace".into();
            } else if stack_recovery(g) {
                row["pickPurpose"] = "recover".into();
            }
            row
        }
        Choice::Install(yes) | Choice::Confirm(yes) => {
            if let Some(Pending::InstallFromHeap {
                source,
                offer: HeapOffer::Install,
            }) = &g.runner_pending
                && let Some(p) = g.piece(*source)
            {
                let mut row = msg(if *yes { "Yes" } else { "No" }).action("choice");
                row["answer"] = (*yes).into();
                if *yes {
                    row["terms"] = json!({"effect":msg("Install").fields,
                        "cost":number("{0}₡",runner::cost(g,p)).fields});
                }
                return row;
            }
            if let Some(Pending::InstallFromHeap {
                source,
                offer: HeapOffer::LoseClick,
            }) = &g.runner_pending
                && let Some(p) = g.piece(*source)
            {
                let mut row = if *yes {
                    number("Install · 1 click + {0}₡", runner::cost(g, p))
                } else {
                    msg("Leave in heap")
                }
                .action("choice");
                row["answer"] = (*yes).into();
                return row;
            }
            if let Some(Pending::AccessPower { cost, .. }) = &g.runner_pending
                && *cost > 0
            {
                let mut row = if *yes {
                    number("Spend {0}", *cost)
                } else {
                    msg("None")
                }
                .action("choice");
                row["mode"] = if *yes { *cost } else { 0 }.into();
                return row;
            }
            let mut row = actions::answer(*yes);
            if matches!(
                g.runner_pending,
                Some(Pending::Mark { .. } | Pending::OptionalRun { .. })
            ) {
                row["pickPurpose"] = "run".into();
            }
            row
        }
    }
}

impl Board<'_> {
    pub(super) fn runner_prompt(&self, v: &mut DecisionView, p: &Pending) {
        let g = self.g;
        let (question, focus) = match p {
            Pending::RevealedStack(offer) => (
                number("Pay {0}₡", offer.fee).join(" · ", msg("Add to grip")),
                g.piece(offer.source),
            ),
            Pending::Replenish { source } => (msg("Refill 1 recurring credit"), g.piece(*source)),
            Pending::Protection(offer) => {
                use runner::protect::{Cost, Step};
                let Some(source) = g.piece(offer.source) else {
                    return;
                };
                let prompt = match offer.step {
                    Step::Protect => match offer.cost {
                        Cost::Grip => {
                            msg("Trash a card from your grip to protect one of the same type?")
                        }
                        Cost::Hardware(n) if crate::pay::ability(g, source.uid) >= n => {
                            number("Pay {0}₡ or trash this card to protect hardware?", n)
                        }
                        _ => nested("Trash {0} to protect a card?", protection_name(g, source)),
                    },
                    Step::TrashFromGrip(uid) | Step::Fund(uid) => {
                        let Some(target) = g.piece(uid) else { return };
                        let prompt = if matches!(offer.step, Step::Fund(_)) {
                            "Protect {0}"
                        } else {
                            "Trash from your grip to protect {0}"
                        };
                        nested(prompt, protection_name(g, target))
                    }
                };
                (prompt, Some(source))
            }
            Pending::ChooseInstallType { source, .. } => {
                (msg("Choose a card type"), g.piece(*source))
            }
            Pending::ChooseSetAside { source, .. } => (msg("Install at no cost"), g.piece(*source)),
            Pending::Resource(p) => resource::question(g, p, v),
            Pending::Return {
                owner: Side::Corp, ..
            } => (msg("Return a Corp card to HQ"), None),
            Pending::Return {
                owner: Side::Runner,
                source,
            } => {
                if let Some(p) = g.piece(*source) {
                    let hint = nested(
                        "{0} discounts your next install by the printed cost. You can reinstall the same card.",
                        printed(p.id),
                    );
                    v.selection.hint = Some(hint);
                }
                (msg("Return a card to the grip"), None)
            }
            Pending::InstallFromHeap {
                source,
                offer: HeapOffer::Install,
            } => {
                let Some(p) = g.piece(*source) else { return };
                (printed(p.id), Some(p))
            }
            Pending::InstallFromHeap {
                source,
                offer: HeapOffer::Encounter,
            } => {
                let Some(p) = g.piece(*source) else { return };
                (nested("Install {0}?", printed(p.id)), Some(p))
            }
            Pending::InstallFromHeap {
                source,
                offer: HeapOffer::LoseClick,
            } => {
                let Some(p) = g.piece(*source) else { return };
                (nested("Install {0} from the heap?", printed(p.id)), Some(p))
            }
            Pending::OptionalRun { source, target } => (
                msg(if *target == trace7_cards::Target::Hq {
                    "Run HQ?"
                } else {
                    "Run a server?"
                }),
                g.piece(*source),
            ),
            Pending::Discount { source, .. }
                if g.piece(*source)
                    .and_then(|p| definition(p.id)?.run_notes.install_before_run)
                    .is_some() =>
            {
                let Some((question, hint)) = g
                    .piece(*source)
                    .and_then(|p| definition(p.id)?.run_notes.install_before_run)
                else {
                    return;
                };
                v.selection.hint = Some(msg(hint));
                (msg(question), None)
            }
            Pending::Discount {
                source,
                amount,
                cards,
                ..
            } => (
                match cards {
                    Some(
                        trace7_cards::selection::GripInstall::JustFound(_)
                        | GripInstall::RevealedTop { .. },
                    ) => msg("Choose a card to install"),
                    Some(trace7_cards::selection::GripInstall::Equipment)
                        if !g.runner_state.equipped.is_empty()
                            && g.runner_state.equipped.contains(source) =>
                    {
                        msg("Install from grip")
                    }
                    Some(trace7_cards::selection::GripInstall::Connection) => {
                        msg("Install from hand?")
                    }
                    Some(
                        trace7_cards::selection::GripInstall::HardwareOrResourcesUpTo(_)
                        | trace7_cards::selection::GripInstall::Copy(_)
                        | trace7_cards::selection::GripInstall::SameType(_),
                    ) => msg("Choose a card to install"),
                    Some(
                        trace7_cards::selection::GripInstall::Icebreaker
                        | trace7_cards::selection::GripInstall::ReinstallProgram,
                    ) => {
                        if *amount > 0 {
                            resource::hint(
                                v,
                                number("Costs shown include the {0}₡ discount.", *amount),
                            );
                        }
                        msg("Choose a card to install")
                    }
                    Some(trace7_cards::selection::GripInstall::Hardware) => {
                        msg("Install hardware for 1 credit more?")
                    }
                    Some(
                        trace7_cards::selection::GripInstall::Programs
                        | trace7_cards::selection::GripInstall::ProgramsOnPower
                        | trace7_cards::selection::GripInstall::ProgramsUpTo(_),
                    ) => msg("Install a program from your grip"),
                    Some(trace7_cards::selection::GripInstall::ProgramsDuringRun) => {
                        resource::hint(v, msg("When the run ends, trash it unless it’s a trojan."));
                        msg("Install a program from your grip")
                    }
                    Some(trace7_cards::selection::GripInstall::PrintedCostAtMost(_)) => {
                        msg("Choose a card to install")
                    }
                    Some(trace7_cards::selection::GripInstall::Any) => {
                        msg("Install with a discount of 2")
                    }
                    _ => resource::install_prompt(v, *amount),
                },
                cards
                    .filter(|c| !matches!(c, trace7_cards::selection::GripInstall::UpTo(_)))
                    .and_then(|_| g.piece(*source)),
            ),
            Pending::Modes(progress) => (modes::prompt(g, *progress, v), g.piece(progress.source)),
            Pending::DerezPower {
                source,
                grantor,
                index,
                ..
            } => {
                let p = g.piece(*source);
                let ability = crate::run::granted::ability(g, *source, *grantor, *index)
                    .and_then(|a| a.encounter());
                let label = match ability {
                    Some(trace7_cards::ability::Encounter::TrashToDerez { prompt, .. }) => prompt,
                    _ => "Spend how many power counters?",
                };
                (msg(label), p)
            }
            Pending::AccessPower { source, cost } => {
                let piece = g.piece(*source);
                let prompt = if let Some((piece, terms)) =
                    piece.and_then(|p| Some((p, definition(p.id)?.access_amounts?)))
                {
                    let site = server(g.run.as_ref().map_or("rd", |run| run.breach_server()));
                    Message {
                        fields: json!({"key":terms.prompt,"args":{"0":site.fields,"1":piece.power}}),
                    }
                } else if *cost == 0 {
                    msg("Access an additional R&D card?")
                } else {
                    msg("Spend power counters for extra accesses?")
                };
                (prompt, piece)
            }
            Pending::Charge { source, .. } => (msg("Charge an installed card"), g.piece(*source)),
            Pending::ChargeInstalled { source, target } => {
                let q = g.piece(*target).map_or_else(
                    || msg("Charge an installed card"),
                    |p| nested("Charge {0}?", printed(p.id)),
                );
                (q, g.piece(*source))
            }
            Pending::HeapBatch {
                source,
                discarded: true,
                ..
            } => (msg("Install a discarded card?"), g.piece(*source)),
            Pending::HeapBatch {
                kind: Some(kind), ..
            } => {
                let discount = g.runner_state.install_discount;
                if discount > 0 {
                    let hint = number("Costs shown include the {0}₡ discount.", discount);
                    v.selection.hint = Some(hint);
                }
                (
                    msg(match kind {
                        Kind::Resource => "Install a resource from your heap?",
                        Kind::Program => "Install a program from your heap?",
                        _ => "Install from the heap?",
                    }),
                    None,
                )
            }
            Pending::HeapBatch { source, .. } => {
                let hint = number(
                    "Costs shown include the {0}₡ discount.",
                    g.runner_state.install_discount,
                );
                v.selection.hint = Some(hint);
                (
                    msg("Install one of the cards just trashed?"),
                    g.piece(*source),
                )
            }
            Pending::TradeProgram { source, .. } | Pending::HeapProgram { source } => {
                let Some(card) = g.piece(*source) else { return };
                let Some(terms) = crate::definition(card.id).and_then(|d| d.heap_install) else {
                    return;
                };
                let question = if matches!(p, Pending::TradeProgram { .. }) {
                    if let Some(hint) = terms.trade_hint.map(msg) {
                        v.selection.hint = Some(hint);
                    }
                    nested("Trash a program with {0}", printed(card.id))
                } else {
                    msg(terms.prompt)
                };
                (
                    question,
                    (card.id.card().kind != Kind::Event).then_some(card),
                )
            }
            Pending::SelectForStorage {
                source,
                candidates,
                picked,
            } => {
                let Some(rule) = runner::holding::batch_rule(g, *source) else {
                    return;
                };
                let host = g.piece(*source);
                let print = host.map(|p| p.id);
                let first = picked.first().and_then(|id| g.piece(*id)).map(|p| p.id);
                v.selection.hint = (rule.hint)(first).map(|text| Message::from_text(text, print));
                if let Some(group) = rule.group {
                    v.selection.group(group);
                    v.selection
                        .picked(g, picked, candidates.len().min(rule.limit));
                }
                (
                    Message::from_text(rule.prompt, print),
                    host.filter(|_| rule.focus),
                )
            }
            Pending::InstallHeld { source, grant } => {
                let question = match grant {
                    runner::holding::Grant::Storage { .. } => g
                        .piece(*source)
                        .and_then(|p| {
                            runner::holding::storage_install(p)
                                .map(|rule| Message::from_text(rule.prompt, Some(p.id)))
                        })
                        .unwrap_or_else(|| msg("Install")),
                    runner::holding::Grant::Detached(_) => msg("Install"),
                    _ => msg("Choose a card to install"),
                };
                (question, g.piece(*source))
            }
            Pending::Temporary { source, prompt } => {
                let Some(p) = g.piece(*source) else { return };
                let question = match prompt {
                    ProgramPrompt::ChoosePile | ProgramPrompt::Stack | ProgramPrompt::Heap
                        if g.install_for_run(*source) =>
                    {
                        msg("Install")
                    }
                    ProgramPrompt::ChoosePile => printed(p.id),
                    ProgramPrompt::Grip => msg("Install a program from your grip"),
                    ProgramPrompt::Heap | ProgramPrompt::Stack => msg("Choose a card to install"),
                    ProgramPrompt::Used => msg("Trash"),
                };
                (question, Some(p))
            }
            Pending::HostFromPile { source, area } => {
                let Some(p) = g.piece(*source) else { return };
                let question = if area.is_none() {
                    nested("Where should {0} search?", printed(p.id))
                } else {
                    let Some(terms) = definition(p.id).and_then(|d| d.program_host?.search) else {
                        return;
                    };
                    msg(terms.prompt)
                };
                (question, Some(p))
            }
            Pending::BoardTarget { source } => {
                let Some(rule) = runner::targets::rule(g, *source) else {
                    return;
                };
                (msg(rule.prompt), g.piece(*source))
            }
            Pending::Stack {
                source,
                search,
                offer,
            } => {
                use trace7_cards::selection::StackChoice as Search;
                let prompt = match *search {
                    Search::MillCopies(id) => printed(id),
                    Search::Take => msg("Choose a card for the Runner to take"),
                    Search::PlayMatching => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("Run event"));
                        }
                        nested("Search your stack for a {0}", msg("Run event"))
                    }
                    Search::InstallFromTop { .. } => msg("Choose a card to install"),
                    Search::Resource(kind) => {
                        resource::hint(
                            v,
                            nested("Reveal one and add it to {0}.", msg("your grip")),
                        );
                        nested("Find a {0} resource", msg(kind.name()))
                    }
                    Search::Connection => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("No eligible resource"));
                        }
                        nested("Search your stack for a {0}", msg("Connection"))
                    }
                    Search::Hardware => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("Hardware"));
                        }
                        nested("Search your stack for a {0}", msg("Hardware"))
                    }
                    Search::InstallCopy(id) | Search::RevealCopy(id) if *offer => {
                        nested("Search your stack for a {0}", printed(id))
                    }
                    Search::RevealCopy(id) => {
                        nested("Reveal {0} and add it to your grip?", printed(id))
                    }
                    Search::RunProgram => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("No card can be installed now"));
                        }
                        msg(
                            "Install a non-virus program for free. It returns to the top of your stack after the run.",
                        )
                    }
                    Search::Equipment(_) => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("No card can be installed now"));
                        }
                        msg("Choose a card to install")
                    }
                    Search::TemporaryProgram(_) => msg("Install"),
                    Search::AnyProgram(_) => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("No eligible program"));
                        }
                        msg("Choose a card to install")
                    }
                    Search::InstallMatching { .. }
                    | Search::InstallCopy(_)
                    | Search::Install
                    | Search::Program { .. } => {
                        if runner::stack::targets(g, *source, *search).next().is_none() {
                            resource::hint(v, msg("No card can be installed now"));
                        }
                        msg("Choose a card to install")
                    }
                };
                let focus = match search {
                    Search::Resource(_) => None,
                    _ => g.piece(*source),
                };
                (prompt, focus)
            }
            Pending::RecycleInstalled { source, .. } => {
                let mut hint = msg("Install a card of the same type for 3₡ less.");
                if g.rig.iter().any(|p| !p.faceup) {
                    hint = hint.join(" ", msg("Facedown cards have no type."));
                }
                v.selection.hint = Some(hint);
                (msg("Trash a card to search your stack?"), g.piece(*source))
            }
            Pending::StackInstall { source, replacing } => {
                if runner::stack_choices(g, *replacing).next().is_none() {
                    let hint = msg("No card can be installed now");
                    v.selection.hint = Some(hint);
                }
                if let Some((old, _)) = replacing {
                    (
                        nested("Replace {0} for 3₡ less", printed(*old)),
                        g.piece(*source),
                    )
                } else if g
                    .runner
                    .resolving
                    .iter()
                    .any(|p| p.uid == *source && p.id.card().kind == Kind::Event)
                {
                    (msg("Install a program from the stack?"), None)
                } else {
                    (msg("Install a program from your stack"), g.piece(*source))
                }
            }
            Pending::ShuffleCopy { source } => {
                let Some(card) = g.piece(*source) else { return };
                (
                    nested("Shuffle a copy of {0} into the stack", printed(card.id)),
                    Some(card),
                )
            }
            Pending::PaintIce { source, ice } => {
                let Some(p) = g.piece(*source) else { return };
                (
                    if ice.is_some() {
                        printed(p.id)
                    } else {
                        msg("Choose ice")
                    },
                    Some(p),
                )
            }
            Pending::ChooseSubtype { source, ice } => {
                let Some(ice) = g.piece(*ice) else { return };
                (
                    nested(
                        "Which subtype should {0} gain for this encounter?",
                        printed(ice.id),
                    ),
                    g.piece(*source),
                )
            }
            Pending::InterfaceCost(payment) => {
                use trace7_cards::ice::InterfaceCost;
                let question = match payment.terms.cost {
                    InterfaceCost::TrashInstalled => msg("Trash an installed Runner card"),
                    InterfaceCost::TrashGrip(1) => msg("Trash a card from the grip"),
                    InterfaceCost::TrashGrip(n) => {
                        v.selection.group("Trash");
                        v.selection.picked(g, &payment.picked, n.into());
                        number("Trash {0} cards from your grip", n)
                    }
                    InterfaceCost::Credits(_) => return,
                };
                (question, g.piece(payment.source))
            }
            Pending::TrashGrip { source, .. } => {
                (msg("Trash a card from the grip"), g.piece(*source))
            }
            Pending::TradeRig { source } => {
                let Some(trade) = g.trade(*source) else {
                    return;
                };
                (msg(trade.prompt), g.piece(*source))
            }
            Pending::Reward { source } => {
                let Some(p) = g.piece(*source) else { return };
                let prompt = g
                    .rewards(*source)
                    .and_then(|r| r.prompt)
                    .map_or_else(|| printed(p.id), msg);
                (prompt, Some(p))
            }
            Pending::RemoveFromHeap { source, .. } => (msg("Remove from game"), g.piece(*source)),
            Pending::RunBoost { source, boost, .. } => {
                (crate::view::run_boost_prompt(*boost), g.piece(*source))
            }
            Pending::TrashInstalled { source } => {
                (msg("Trash one installed card"), g.piece(*source))
            }
            Pending::BoostBreaker { source, amount, .. } => {
                (number("+{0} strength", *amount), g.piece(*source))
            }
            Pending::AdjustPower { source } => (msg("Power counters"), g.piece(*source)),
            Pending::MoveHost {
                source,
                price: Some(_),
                ..
            } => (msg("Choose ice"), g.piece(*source)),
            Pending::MoveHost { source, .. } => (msg("Choose a new host"), g.piece(*source)),
            Pending::InstallOtherProgram { source, .. } => (msg("Install"), g.piece(*source)),
            Pending::DeclareClass { source, .. } => (msg("Choose ice subtypes"), g.piece(*source)),
            Pending::ChallengeServer { .. } => (msg("Challenge a server"), None),
            Pending::ChooseBreachServer { source, .. }
            | Pending::RunTarget { source }
            | Pending::ServerIceTrash { source }
            | Pending::DesignateServer { source }
            | Pending::CentralAccess { source, .. } => (msg("Choose a server"), g.piece(*source)),
            Pending::PlaceVirus { source, kind } => {
                use trace7_cards::selection::VirusGrant::*;
                let prompt = match kind {
                    Program => nested(
                        "+{0}",
                        Message::from_text(
                            trace7_cards::ability::Text::Count("{n} virus counter", 1),
                            None,
                        ),
                    ),
                    Transfer => msg("Move 1 virus counter"),
                    Bearing => msg("Move virus counters"),
                    Installed => nested(
                        "Place {0}",
                        Message::from_text(
                            trace7_cards::ability::Text::Count("{n} virus counter", 1),
                            None,
                        ),
                    ),
                };
                (prompt, g.piece(*source))
            }
            Pending::TransferViruses { source, .. } => (msg("Choose a virus"), g.piece(*source)),
            Pending::SpendVirus(payment) => {
                if let Some(n) = payment.installment() {
                    (number("Spend virus counter {0} of 2", n), None)
                } else {
                    (msg("Spend virus counter"), g.piece(payment.source))
                }
            }
            Pending::CombinedPump { source, .. }
            | Pending::VariablePump { source, .. }
            | Pending::AccessVirus { source } => {
                let Some(card) = g.piece(*source) else { return };
                (printed(card.id), Some(card))
            }
            Pending::BuyPower { source, .. } => {
                let Some(card) = g.piece(*source) else { return };
                let Some(terms) = crate::definition(card.id).and_then(|d| d.power_purchase) else {
                    return;
                };
                (msg(terms.prompt), Some(card))
            }
            Pending::MarkIce { source } => {
                let Some(card) = g.piece(*source) else { return };
                (nested("Mark ice for {0}", printed(card.id)), Some(card))
            }
            Pending::Mark { source } => (msg("Run your mark?"), g.piece(*source)),
            Pending::CounterRewards { source, .. } => {
                (msg("Choose how many counters to place"), g.piece(*source))
            }
            Pending::TrashReward { source, reward } => {
                let p = g.piece(*source);
                let question = match reward {
                    Effect::Gain(n) => format!("Gain {n}₡ for trashing {{0}}?"),
                    Effect::Draw(n) => format!("Draw {n} cards for trashing {{0}}?"),
                    _ => "Use {0}?".into(),
                };
                (
                    p.map_or_else(
                        || msg("Use this ability?"),
                        |p| nested(&question, printed(p.id)),
                    ),
                    p,
                )
            }
            Pending::AccessCredits { source, amount } => {
                let source = g.piece(*source);
                let alias = source.map_or_else(|| msg("this card"), |p| message::alias(p.id));
                let unit = if *amount == 1 { "credit" } else { "credits" };
                let message = Message {
                    fields: json!({"key":"Use {1} to gain {0}? Once per turn.","args":{
                        "0":{"key":format!("{{n}} {unit}"),"args":{"n":amount}},
                        "1":alias.fields
                    }}),
                };
                (message, source)
            }
            Pending::Order { remaining } => {
                if remaining
                    .iter()
                    .all(|t| t.event == crate::Event::WouldEndRun)
                {
                    let stop = crate::prevention::interrupt::cause(
                        g,
                        trace7_cards::selection::Interrupt::RemoveToContinue,
                    );
                    v.selection.hint = Some(stop.map_or_else(
                        || msg("Only one can prevent this stop."),
                        |p| nested("Only one can prevent this {0} effect.", printed(p.id)),
                    ));
                }
                (
                    msg("Resolve which ability first?"),
                    g.archives_order_focus().and_then(|uid| g.piece(uid)),
                )
            }
            Pending::Grip {
                source,
                hardware_or_resource,
            } => (
                msg(if *hardware_or_resource {
                    "Install from hand?"
                } else {
                    "Install a card from your grip?"
                }),
                g.piece(*source),
            ),
            Pending::SwapPassed { source, .. } => (
                msg("Swap the outermost ice with another ice"),
                g.piece(*source),
            ),
            Pending::SwapAdjacent { source, .. } => (msg("Swap"), g.piece(*source)),
            Pending::Swap { source, first, .. } => {
                use trace7_cards::selection::PartnerPrompt;
                let Some(rule) = g.ice_exchange(*source) else {
                    return;
                };
                let prompt = match (first, &rule.partner) {
                    (None, _) => {
                        v.selection.hint = rule.hint.map(msg);
                        msg(rule.prompt)
                    }
                    (Some(_), PartnerPrompt::Simple(key)) => msg(key),
                    (Some(uid), PartnerPrompt::ByLocation { rezzed, unrezzed }) => {
                        let Some(from) = location(g, *uid) else {
                            return;
                        };
                        if let Some(p) = g.piece(*uid).filter(|p| p.rezzed) {
                            let mut prompt = nested(rezzed, printed(p.id));
                            prompt.fields["args"]["1"] = from.fields;
                            prompt
                        } else {
                            nested(unrezzed, from)
                        }
                    }
                };
                (prompt, g.piece(*source))
            }
            Pending::Virus {
                source,
                target,
                count,
            } => (
                g.piece(*target).map_or_else(
                    || msg(&format!("Place {count} virus?")),
                    |p| nested(&format!("Place {count} virus on {{0}}?"), printed(p.id)),
                ),
                g.piece(*source),
            ),
            Pending::ScoreToll { owner, .. } => {
                (msg("Trash an agenda from your score area"), g.piece(*owner))
            }
            Pending::RunToll { source, server, .. } => {
                (run_fee::prompt(g, server), g.piece(*source))
            }
            Pending::Route { source, spec } => {
                let mut missing = None;
                let legal = g.has_run_target(spec.target);
                for (server, why) in g.prohibited_runs(spec.target) {
                    let reason = run_fee::warning(why);
                    v.prohibited_runs[server] = reason.fields.clone();
                    if !legal && missing.is_none() {
                        missing = Some(reason)
                    }
                }
                let p = g.piece(*source);
                let notes = p
                    .and_then(|p| definition(p.id))
                    .map_or(trace7_cards::RunNotes::STANDARD, |d| d.run_notes);
                (
                    missing.unwrap_or_else(|| msg(notes.server_prompt)),
                    if notes.retain_source {
                        p
                    } else {
                        g.route_focus(*source)
                    },
                )
            }
            Pending::Memory {
                incoming,
                replacing,
                ..
            } => {
                if replacing.is_empty() {
                    let mut programs = Vec::new();
                    let mut target = None;
                    let plan = g.program_quote(incoming);
                    for contribution in plan.programs {
                        let p = contribution.piece;
                        let mut row = json!({
                            "uid":g.handle(p),
                            "memory":contribution.memory,
                            "discount":contribution.discount,
                            "credits":contribution.credits,
                        });
                        if let Some(host) = p.host {
                            row["host"] = g.uid(host).into();
                        }
                        if g.runner_state.program_target == Some((incoming.uid, p.uid)) {
                            target = Some(g.handle(p));
                        }
                        programs.push(row);
                    }
                    let mut quote = json!({
                        "memory":plan.memory, "maxMemory":plan.max_memory,
                        "cost":plan.cost, "credits":plan.credits, "programs":programs,
                    });
                    if let Some(uid) = target {
                        quote["target"] = uid.into();
                    }
                    v.program_install = quote;
                }
                let label = if runner::needs_memory(g, incoming, replacing) {
                    "Free memory · Trash a program"
                } else {
                    "Trash a program before installing?"
                };
                (msg(label), Some(incoming))
            }
            Pending::Host { incoming }
                if !definition(incoming.id)
                    .is_some_and(|d| d.modifiers.contains(&trace7_cards::Modifier::HostIce)) =>
            {
                resource::hint(
                    v,
                    msg("If the host leaves play, its hosted cards are trashed."),
                );
                (
                    nested("Where do you want to install {0}?", printed(incoming.id)),
                    Some(incoming),
                )
            }
            Pending::DiscountCost(payment) if payment.is_virus() => {
                let cost = Message::from_text(
                    trace7_cards::ability::Text::Count("{n} virus counter", 1),
                    None,
                );
                (
                    nested("−{0}", cost).join(" · ", msg("Install with a discount of 2")),
                    Some(&payment.incoming),
                )
            }
            Pending::DiscountCost(payment) => {
                let price = nested("−{0}", number("{0}₡", payment.amount));
                let prompt = msg("Trash a card from the grip")
                    .join(" · ", printed(payment.incoming.id))
                    .join(" · ", price);
                (prompt, g.piece(payment.source))
            }
            Pending::VariableInstall { incoming, .. } => (printed(incoming.id), Some(incoming)),
            Pending::Host { incoming } => (
                nested("Choose ice to host {0}", printed(incoming.id)),
                Some(incoming),
            ),
            Pending::OverMemory { .. } => (msg("Free memory · Trash a program"), None),
            Pending::MoveProgram {
                source, swap_cost, ..
            } => (
                msg(if swap_cost.is_some() {
                    "Swap"
                } else {
                    "Return a card to the top of your stack"
                }),
                g.piece(*source),
            ),
            Pending::SearchToGrip { source, filter } => {
                let label = match filter {
                    trace7_cards::selection::Program::Caissa => "Caïssa",
                    trace7_cards::selection::Program::Virus => "Virus",
                    trace7_cards::selection::Program::Deva => "Deva",
                    trace7_cards::selection::Program::NonVirus => "non-virus program",
                };
                (
                    nested("Search your stack for a {0}", msg(label)),
                    g.piece(*source),
                )
            }
            Pending::Search { source } => {
                let hint = if g.successful.is_empty() {
                    "Shuffle your stack, then add it to your grip."
                } else {
                    "Add it to your grip or pay to install it now."
                };
                v.selection.hint = Some(msg(hint));
                (
                    msg("Reveal an icebreaker from your stack"),
                    g.piece(*source),
                )
            }
            Pending::Searched { found, source, .. } => (
                nested("Install {0} now?", printed(found.id)),
                g.piece(*source),
            ),
        };
        if let Some(piece) = focus {
            let zone = if piece.uid == g.runner.identity.uid {
                Zone::Identity
            } else if g.installed().any(|p| p.uid == piece.uid) {
                Zone::Installed
            } else {
                Zone::Hand
            };
            v.focus = self.face(piece, zone);
            if g.runner.resolving.iter().any(|q| q.uid == piece.uid) {
                v.focus["otherZone"] = "resolving".into();
            }
        }
        question.prompt(v);
    }
}
