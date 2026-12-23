//! Event resolutions, run targets, and private Runner installations.
use super::*;
use runner::{Choice, Pending};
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

pub(in crate::view) fn runner_choice(g: &Game, a: &Choice) -> Value {
    if let Some(Pending::Protection(offer)) = &g.runner_pending {
        use runner::protect::{Cost, Step};
        match (offer.step, a) {
            (Step::Protect, Choice::Pick(uid)) => {
                let Some(p) = g.piece(*uid) else {
                    return Value::Null;
                };
                let mut row = target(g, p, "select", "");
                let verb = msg("Protect");
                row["pickVerb"] = verb.text.into();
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
                row["pickVerb"] = verb.text.into();
                row["pickVerbMessage"] = verb.fields;
            }
            row
        }
        Choice::Amount(index) if matches!(g.runner_pending, Some(Pending::Reward { .. })) => {
            let Some(Pending::Reward { source }) = g.runner_pending else {
                return Value::Null;
            };
            let Some(reward) = g
                .rewards(source)
                .and_then(|r| r.options.get(*index as usize))
            else {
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
        Choice::Assign(site) if matches!(g.runner_pending, Some(Pending::RunTarget { .. })) => site
            .as_deref()
            .map_or_else(|| msg("Decline"), server)
            .action("choice"),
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
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::DeclareClass { .. })) => {
            let Some(Pending::DeclareClass { types, .. }) = g.runner_pending else {
                return Value::Null;
            };
            let Some(label) = types.get(*n as usize).and_then(|class| class.subtype()) else {
                return Value::Null;
            };
            let mut row = msg(label).action("choice");
            row["mode"] = label.into();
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
        Choice::Amount(n)
            if matches!(g.runner_pending, Some(Pending::ChooseInstallType { .. })) =>
        {
            let Some(&(_, name)) = runner::set_aside::TYPES.get(*n as usize) else {
                return Value::Null;
            };
            let mut row = msg(name).action("choice");
            row["mode"] = name.into();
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
                text: format!("Access {amount}"),
            }
            .action("choice");
            row["mode"] = (*n).into();
            if *n >= 4 && g.piece(source).is_some_and(|p| g.viruses(p) == n + 1) {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::PaintIce { .. })) => {
            let Some(kind) = runner::PAINT_TYPES
                .get(*n as usize)
                .and_then(|c| c.subtype())
            else {
                return Value::Null;
            };
            msg(kind).action("choice")
        }
        Choice::Amount(n) if matches!(g.runner_pending, Some(Pending::ChooseSubtype { .. })) => {
            let Some(Pending::ChooseSubtype { ice, .. }) = g.runner_pending else {
                return Value::Null;
            };
            let Some(&kind) = run::ICE_TYPES.get(*n as usize) else {
                return Value::Null;
            };
            let name = || msg(if kind == "next" { "NEXT" } else { kind });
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
        Choice::Amount(n)
            if matches!(
                g.runner_pending,
                Some(Pending::HostFromPile { area: None, .. })
            ) =>
        {
            let Some(area) = trace7_cards::selection::ProgramArea::ALL.get(*n as usize) else {
                return Value::Null;
            };
            msg(area.label()).action("choice")
        }
        Choice::Amount(n) => {
            let text = match g.prompt.map(|p| p.effect) {
                Some(Effect::Predict(trace7_cards::selection::Prediction::NameClass)) => {
                    let Some(class) = crate::effects::prediction::CLASSES.get(*n as usize) else {
                        return Value::Null;
                    };
                    return msg(match class {
                        trace7_cards::Class::CodeGate => "Code gate",
                        trace7_cards::Class::Sentry => "Sentry",
                        _ => "Barrier",
                    })
                    .action("choice");
                }
                Some(Effect::Predict(trace7_cards::selection::Prediction::Number(_))) => {
                    let mut row = Message {
                        fields: json!({"key":"{0}","args":{"0":n.to_string()}}),
                        text: n.to_string(),
                    }
                    .action("choice");
                    row["mode"] = (*n).into();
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
                        text: key.replace("{n}", &n.to_string()),
                    };
                    return count
                        .join(" · ", number("Gain {0}₡.", *n * reward))
                        .action("choice");
                }
                Some(Effect::OfferRunSubtype(_)) => {
                    let subtypes = g.secondary_subtypes();
                    let Some(&name) = subtypes.get(*n as usize) else {
                        return Value::Null;
                    };
                    return msg(if name == "next" { "NEXT" } else { name }).action("choice");
                }
                Some(Effect::ClaimAndTrash) => {
                    let max = g.prompt.and_then(|q| g.piece(q.source)).map(|p| p.credits);
                    let mut row = number("Take {0}₡", *n)
                        .join(" · ", msg("Trash this card"))
                        .action("choice");
                    row["mode"] = (*n).into();
                    row["amountOffer"] = json!({"value":n,"preferred":Some(*n)==max});
                    return row;
                }
                Some(Effect::PredictStack(_)) => {
                    return breach::card_type(
                        crate::effects::pile::stack_predictions(g)
                            .get(*n as usize)
                            .copied(),
                    );
                }
                Some(Effect::PredictExposure(_)) => {
                    return breach::card_type(
                        crate::effects::pile::predictions(g)
                            .get(*n as usize)
                            .copied(),
                    );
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
                Some(Effect::ReplaceBreach(rule)) => return breach::amount(g, rule, *n),
                Some(Effect::ChooseTags(trace7_cards::selection::TagOffer::PayToAvoid(unit))) => {
                    let mut row = if *n == 0 {
                        msg("Decline")
                    } else {
                        number("Prevent {0}", *n).join(" · ", number("{0}₡", n * unit))
                    }
                    .action("choice");
                    row["mode"] = (*n).into();
                    if *n > 0
                        && !g.is_tagged()
                        && g.runner_state
                            .tag_windows
                            .last()
                            .is_some_and(|&(_, remaining)| i16::from(remaining) == *n)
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
                text,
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
            if let Some(Pending::CombinedPump { preferred, fee, .. }) = g.runner_pending {
                if fee > 0 {
                    row["creditCost"] = (n + fee).into();
                    row["amountOffer"] = json!({"value":n,"pay":n + fee});
                }
                if preferred == Some(*n) {
                    row["amountOffer"]["value"] = (*n).into();
                    row["amountOffer"]["preferred"] = true.into();
                }
            }
            if matches!(&g.runner_pending, Some(Pending::BuyPower { preferred: Some(value), .. } | Pending::VariablePump { preferred: Some(value), .. }) if value == n)
            {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Resource(c) => resource::offer(g, *c),
        Choice::Mode(key) => modes::offer(g, *key),
        Choice::SkipEncounterCopies(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            let mut row = nested("Skip {0} this encounter", printed(p.id)).action("choice");
            row["id"] = p.id.name().into();
            row["mode"] = "skip-encounter".into();
            row
        }
        Choice::Order(uid) => {
            use crate::Event::*;
            let Some(Pending::Order { remaining }) = &g.runner_pending else {
                return Value::Null;
            };
            let offered = remaining.iter().filter(|t| !t.deferred);
            let Some(trigger) = offered.clone().find(|t| t.source == *uid) else {
                return Value::Null;
            };
            let key = match trigger.event {
                TurnStarted => Some("turnStart"),
                EncounterFromHeap | EncounteredIce => Some("encounter"),
                FirstCore | GeneticsDamage => Some("damage"),
                DiscardEnded
                | TurnEndsWithEqualHands
                | InstallationTurnEnded
                | CreditSpentTurnEnded => Some("turnEnd"),
                RunStarted | FirstRunStarted | FirstRdRun => Some("runStart"),
                FirstResourceAction => Some("action"),
                RunnerActionPhaseEnded => Some("actionEnd"),
                UnsuccessfulRunEnded => Some("runEnd"),
                RunnerPoolEmptied => Some("noCredits"),
                WhileTagged => Some("tag"),
                FirstTagEscape => Some("removeTag"),
                GripOrDeckTrash
                | NetOrMeatDamageTrash
                | FirstGripOrStackTrash
                | PaidTrash
                | FirstRigTrash
                | FirstTrashedOwn
                | FirstEventTrashed
                | FirstCorpCardTrashedByRunner
                | InstalledProgramTrashed => Some("trash"),
                FirstEventPlayed | FirstRunEventPlayed => Some("played"),
                Installed
                | VirusInstalled
                | FirstVirusInstalled
                | HostedProgramInstalled
                | HostedCardInstalled
                | EquipmentInstalled
                | FirstGripProgramInstalled
                | FirstProgramInstalled
                | HeapProgramInstalled => Some("install"),
                Scored => Some("score"),
                Stolen => Some("steal"),
                IceRezzed | FirstIceRezzed => Some("rez"),
                RemoteCreated | FirstRootInstall => Some("install"),
                RdBreach | HqBreach => Some("breach"),
                FirstInstalledSpend | FirstCompanion => Some("spendInstalled"),
                HqAccessCount | RdAccessCount => Some("accessCount"),
                RdMultiAccess => Some("accessCount"),
                ArchivesFlipped => Some("archivesFlipped"),
                _ => None,
            };
            g.piece(*uid).map_or(Value::Null, |p| {
                order_entry(g, p, Some(trigger.event), key, offered.map(|t| t.source))
            })
        }
        Choice::Pick(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            match g.runner_pending {
                Some(Pending::HoldFromGrip { .. }) => {
                    let mut action = actions::link(g, p, printed(p.id).action("select"));
                    action["pickPurpose"] = "host".into();
                    return action;
                }
                Some(Pending::HoldPrograms { .. }) => {
                    let mut action = actions::link(g, p, printed(p.id).action("select"));
                    action["pickVerb"] = "Host".into();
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
            if matches!(g.runner_pending, Some(Pending::SwapForVirus { .. })) {
                let mut row = target(g, p, "select", "");
                let verb = msg("Swap");
                row["pickVerb"] = verb.text.into();
                row["pickVerbMessage"] = verb.fields;
                return row;
            }
            if matches!(g.runner_pending, Some(Pending::MoveProgram { .. })) {
                return target(g, p, "select", "");
            }
            if let Some(Pending::TradeRig { source }) = g.runner_pending
                && let Some(trade) = g.rig_trade(source)
            {
                if !trade.exchange.returns() {
                    return target(g, p, "select", "trash");
                }
                let mut row = target(g, p, "select", "recover");
                let verb = msg("To grip");
                row["pickVerb"] = verb.text.into();
                row["pickVerbMessage"] = verb.fields;
                return row;
            }
            if matches!(
                g.runner_pending,
                Some(Pending::RemoveFromHeap { .. } | Pending::RunBoost { .. })
            ) {
                return target(g, p, "select", "");
            }
            if matches!(g.runner_pending, Some(Pending::Promote { .. })) {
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
                row["pickVerb"] = verb.text.into();
                row["pickVerbMessage"] = verb.fields;
                row
            } else if matches!(
                g.runner_pending,
                Some(
                    Pending::Grip { .. }
                        | Pending::ChooseSetAside { .. }
                        | Pending::Discount { .. }
                        | Pending::HeapProgram { .. }
                        | Pending::HeapBatch { .. }
                        | Pending::StackInstall { .. }
                        | Pending::Stack { .. }
                )
            ) {
                let mut row = actions::pick_install(g, p);
                let private_pile = match g.runner_pending {
                    Some(Pending::Discount {
                        cards: Some(trace7_cards::selection::GripInstall::RevealedTop(_)),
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
        Choice::Pass if matches!(g.runner_pending, Some(Pending::HoldFromGrip { .. })) => {
            let mut row = msg("Skip draw").action("choice");
            row["mode"] = "decline".into();
            row["pickPurpose"] = "host".into();
            row["defaultDecline"] = false.into();
            row
        }
        Choice::Pass if matches!(g.runner_pending, Some(Pending::RunToll { .. })) => {
            let mut row = msg("Continue without running").action("choice");
            row["mode"] = "skip".into();
            row
        }
        Choice::Pass if matches!(g.runner_pending, Some(Pending::SwapForVirus { .. })) => {
            let mut row = msg("Keep counter").action("choice");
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
            let search = matches!(
                g.runner_pending,
                Some(
                    Pending::StackInstall { .. }
                        | Pending::HostFromPile { .. }
                        | Pending::HoldPrograms { .. }
                )
            ) || matches!(g.runner_pending, Some(Pending::Stack {search, ..}) if search.installs());
            let heap = matches!(g.runner_pending, Some(Pending::HeapBatch { .. }));
            let discount = matches!(
                g.runner_pending,
                Some(Pending::Discount { .. } | Pending::ChooseSetAside { .. })
            );
            let top = matches!(
                g.runner_pending,
                Some(Pending::Discount {
                    cards: Some(trace7_cards::selection::GripInstall::RevealedTop(_)),
                    ..
                })
            );
            let found = matches!(
                g.runner_pending,
                Some(Pending::Discount {
                    cards: Some(trace7_cards::selection::GripInstall::JustFound(_)),
                    ..
                })
            );
            let mut row = msg(
                if let Some(Pending::RunBoost { ref selected, .. }) = g.runner_pending {
                    if selected.is_empty() { "None" } else { "Done" }
                } else if top {
                    "Trash"
                } else if search {
                    "Shuffle only"
                } else if matches!(g.runner_pending, Some(Pending::RecycleInstalled { .. })) {
                    "Keep your cards"
                } else if matches!(
                    g.runner_pending,
                    Some(Pending::Discount {
                        cards: Some(trace7_cards::selection::GripInstall::ProgramsUpTo(_)),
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
            row["defaultDecline"] = (!search && !heap && !top && !found).into();
            if matches!(g.runner_pending, Some(Pending::RecycleInstalled { .. })) {
                row["pickPurpose"] = "trash".into();
                row["defaultDecline"] = false.into();
            }
            if let Some(Pending::TradeRig { source }) = g.runner_pending
                && let Some(trade) = g.rig_trade(source)
            {
                row["pickPurpose"] = if trade.exchange.returns() {
                    "recover"
                } else {
                    "trash"
                }
                .into();
            }
            if search || heap || discount || matches!(g.runner_pending, Some(Pending::Grip { .. }))
            {
                row["pickPurpose"] = "install".into();
            }
            row
        }
        Choice::Run(id) => {
            let mut row = server(id).action("choice");
            row["mode"] = id.as_str().into();
            row["pickPurpose"] = "run".into();
            row
        }
        Choice::Replace(uid) | Choice::Trash(uid) | Choice::Host(uid) | Choice::Reveal(uid) => {
            let Some(p) = g.piece(*uid) else {
                return Value::Null;
            };
            match a {
                Choice::Reveal(_) => {
                    let mut row = actions::select(g, p, "");
                    if !matches!(
                        g.runner_pending,
                        Some(Pending::SearchToGrip { .. } | Pending::Stack { .. })
                    ) {
                        row["pickVerb"] = "Reveal".into();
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
                    row["pickVerb"] = verb.text.into();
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
            }
            row
        }
        Choice::Install(yes) | Choice::Confirm(yes) => {
            if let Some(Pending::InstallFromHeap {
                source,
                on_encounter: false,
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
    pub(super) fn runner_prompt(&self, v: &mut Value, p: &Pending) {
        let g = self.g;
        let (question, focus) = match p {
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
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }
                (msg("Return a card to the grip"), None)
            }
            Pending::InstallFromHeap {
                source,
                on_encounter: true,
            } => {
                let Some(p) = g.piece(*source) else { return };
                (nested("Install {0}?", printed(p.id)), Some(p))
            }
            Pending::InstallFromHeap {
                source,
                on_encounter: false,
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
            Pending::Discount {
                source,
                amount,
                cards,
                ..
            } => (
                match cards {
                    Some(
                        trace7_cards::selection::GripInstall::JustFound(_)
                        | trace7_cards::selection::GripInstall::RevealedTop(_),
                    ) => msg("Choose a card to install"),
                    Some(trace7_cards::selection::GripInstall::Connection) => {
                        msg("Install from hand?")
                    }
                    Some(
                        trace7_cards::selection::GripInstall::Copy(_)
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
                cards.and_then(|_| g.piece(*source)),
            ),
            Pending::Modes(progress) => (modes::prompt(g, *progress, v), g.piece(progress.source)),
            Pending::AccessPower { source, cost } => {
                let piece = g.piece(*source);
                let prompt = if let Some((piece, terms)) =
                    piece.and_then(|p| Some((p, definition(p.id)?.access_amounts?)))
                {
                    let site = server(g.run.as_ref().map_or("rd", |run| run.breach_server()));
                    Message {
                        text: terms
                            .prompt
                            .replace("{0}", &site.text)
                            .replace("{1}", &piece.power.to_string()),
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
            Pending::HeapBatch { source, .. } => {
                let hint = number(
                    "Costs shown include the {0}₡ discount.",
                    g.runner_state.install_discount,
                );
                v["pickHint"] = hint.text.into();
                v["pickHintMessage"] = hint.fields;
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
                        v["pickHint"] = hint.text.into();
                        v["pickHintMessage"] = hint.fields;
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
            Pending::HoldFromGrip { source } => {
                (msg("Host a card facedown to draw 1"), g.piece(*source))
            }
            Pending::HoldPrograms {
                source,
                candidates,
                picked,
            } => {
                v["pickGroup"] =
                    json!({"commit":"Host","commitMessage":msg("Host").fields,"distinct":false});
                v["pickProgress"] = json!({
                    "limit":candidates.len(),
                    "picked":picked.iter().map(|id|g.uid(*id)).collect::<Vec<_>>(),
                });
                (msg("Host"), g.piece(*source))
            }
            Pending::InstallHeld { source, grant } => {
                let question = match grant {
                    runner::holding::Grant::ChooseBeforeTrash
                    | runner::holding::Grant::Detached(_) => msg("Install"),
                    _ => msg("Choose a card to install"),
                };
                (question, g.piece(*source))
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
                    Search::Connection => {
                        if runner::stack::targets(g, *search).next().is_none() {
                            resource::hint(v, msg("No eligible resource"));
                        }
                        nested("Search your stack for a {0}", msg("Connection"))
                    }
                    Search::Hardware => {
                        if runner::stack::targets(g, *search).next().is_none() {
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
                    Search::TemporaryProgram(_) => msg("Install"),
                    Search::InstallCopy(_) | Search::Install | Search::Program { .. } => {
                        if runner::stack::targets(g, *search).next().is_none() {
                            resource::hint(v, msg("No card can be installed now"));
                        }
                        msg("Choose a card to install")
                    }
                };
                (prompt, g.piece(*source))
            }
            Pending::RecycleInstalled { source, .. } => {
                let mut hint = msg("Install a card of the same type for 3₡ less.");
                if g.rig.iter().any(|p| !p.faceup) {
                    hint = hint.join(" ", msg("Facedown cards have no type."));
                }
                v["pickHint"] = hint.text.into();
                v["pickHintMessage"] = hint.fields;
                (msg("Trash a card to search your stack?"), g.piece(*source))
            }
            Pending::StackInstall { source, replacing } => {
                if runner::stack_choices(g, *replacing).next().is_none() {
                    let hint = msg("No card can be installed now");
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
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
                        v["pickGroup"] = json!({"commit":"Trash", "commitMessage":msg("Trash").fields,"distinct":false});
                        v["pickProgress"] = json!({
                            "limit":n, "picked":payment.picked.iter().map(|id|g.uid(*id)).collect::<Vec<_>>(),
                        });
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
                let Some(trade) = g.rig_trade(*source) else {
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
                let key = if matches!(boost, trace7_cards::selection::RunBoost::TurnStrength(_)) {
                    "Choose a breaker"
                } else {
                    "Choose an icebreaker"
                };
                (msg(key), g.piece(*source))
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
            Pending::Promote { source } => (msg("Install"), g.piece(*source)),
            Pending::DeclareClass { source, .. } => (msg("Choose ice subtypes"), g.piece(*source)),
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
                };
                (prompt, g.piece(*source))
            }
            Pending::TransferViruses { source, .. } => (msg("Choose a virus"), g.piece(*source)),
            Pending::SpendVirus(payment) => (msg("Spend virus counter"), g.piece(payment.source)),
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
                    text: format!("Use {} to gain {amount} {unit}? Once per turn.", alias.text),
                    fields: json!({"key":"Use {1} to gain {0}? Once per turn.","args":{
                        "0":{"key":format!("{{n}} {unit}"),"args":{"n":amount}},
                        "1":alias.fields
                    }}),
                };
                (message, source)
            }
            Pending::Order { .. } => (msg("Resolve which ability first?"), None),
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
            Pending::SwapForVirus { source, first } => {
                let prompt = if let Some(uid) = first {
                    let Some(from) = location(g, *uid) else {
                        return;
                    };
                    if let Some(p) = g.piece(*uid).filter(|p| p.rezzed) {
                        let mut prompt = nested("Swap with {0} on {1}", printed(p.id));
                        prompt.text = prompt.text.replace("{1}", &from.text);
                        prompt.fields["args"]["1"] = from.fields;
                        prompt
                    } else {
                        nested("Swap with {0}", from)
                    }
                } else {
                    let hint = msg("Pick ice here, then the ice it trades places with.");
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                    msg("Spend 1 virus counter to swap ice?")
                };
                (prompt, g.piece(*source))
            }
            Pending::Swap { source, first } => (
                msg(if first.is_none() {
                    "Swap two pieces of ice?"
                } else {
                    "Choose another piece of ice"
                }),
                g.piece(*source),
            ),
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
            Pending::RunToll { source, server, .. } => {
                (run_fee::prompt(g, server), g.piece(*source))
            }
            Pending::Route { source, .. } => {
                let p = g.piece(*source);
                let notes = p
                    .and_then(|p| definition(p.id))
                    .map_or(trace7_cards::RunNotes::STANDARD, |d| d.run_notes);
                (msg(notes.server_prompt), route_focus(g, *source))
            }
            Pending::Memory {
                incoming,
                replacing,
            } => {
                if replacing.is_empty() {
                    let mut programs = Vec::new();
                    let mut target = None;
                    for p in runner::replacement_options(g, incoming, replacing) {
                        let mut row = json!({"uid":g.handle(p),"memory":runner::memory_cost(g,p),"discount":0,"credits":0});
                        if let Some(host) = p.host {
                            row["host"] = g.uid(host).into();
                        }
                        if g.runner_state.program_target == Some((incoming.uid, p.uid)) {
                            target = Some(g.handle(p));
                        }
                        programs.push(row);
                    }
                    let mut quote = json!({"memory":runner::memory(g)+runner::memory_cost(g,incoming),"maxMemory":runner::max_memory(g),
                        "cost":runner::cost(g,incoming),"credits":g.runner.credits});
                    quote["programs"] = Value::Array(programs);
                    if let Some(uid) = target {
                        quote["target"] = uid.into();
                    }
                    v["programInstall"] = quote;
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
                v["pickHint"] = hint.into();
                v["pickHintMessage"] = msg(hint).fields;
                (
                    msg("Reveal an icebreaker from your stack"),
                    g.piece(*source),
                )
            }
            Pending::Searched { found, source } => (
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
            v["focus"] = self.face(piece, zone);
            if g.runner.resolving.iter().any(|q| q.uid == piece.uid) {
                v["focus"]["otherZone"] = "resolving".into();
            }
        }
        question.prompt(v);
    }
}
