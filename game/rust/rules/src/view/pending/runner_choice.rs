//! Event resolutions, run targets, and private Runner installations.
use super::*;
use runner::{Choice, Pending};
mod modes;

pub(in crate::view) fn runner_choice(g: &Game, a: &Choice) -> Value {
    match a {
        Choice::Assign(Some(id))
            if matches!(g.runner_pending, Some(Pending::DesignateServer { .. })) =>
        {
            server(id).action("choice")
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
        Choice::Amount(n) => {
            let text = format!("{n}₡");
            let mut row = Message {
                fields: json!({"key":"{0}","args":{"0":text}}),
                text,
            }
            .action("choice");
            row["mode"] = (*n).into();
            if matches!(&g.runner_pending, Some(Pending::BuyPower { preferred: Some(value), .. }) if value == n)
            {
                row["amountOffer"] = json!({"value":n,"preferred":true});
            }
            row
        }
        Choice::Resource(c) => resource::offer(g, *c),
        Choice::Mode(key) => modes::offer(g, *key),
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
                FirstCore | GeneticsDamage => Some("damage"),
                DiscardEnded | TurnEndsWithEqualHands | InstallationTurnEnded => Some("turnEnd"),
                RunStarted | FirstRdRun => Some("runStart"),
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
                | EquipmentInstalled
                | FirstProgramInstalled
                | HeapProgramInstalled => Some("install"),
                Scored => Some("score"),
                Stolen => Some("steal"),
                IceRezzed | FirstIceRezzed => Some("rez"),
                RemoteCreated => Some("install"),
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
            if matches!(g.runner_pending, Some(Pending::MarkIce { .. })) {
                return target(g, p, "select", "markIce");
            }
            if matches!(
                g.runner_pending,
                Some(
                    Pending::TrashGrip { .. }
                        | Pending::TradeProgram { .. }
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
                        | Pending::ProgramSearch { .. }
                )
            ) {
                let mut row = actions::pick_install(g, p);
                if matches!(
                    g.runner_pending,
                    Some(
                        Pending::ProgramSearch { .. }
                            | Pending::HeapProgram { .. }
                            | Pending::HeapBatch { .. }
                    )
                ) {
                    row["pickByTitle"] = true.into();
                }
                row
            } else {
                target(g, p, "select", "")
            }
        }
        Choice::Pass if matches!(g.runner_pending, Some(Pending::RunToll { .. })) => {
            let mut row = msg("Continue without running").action("choice");
            row["mode"] = "skip".into();
            row
        }
        Choice::Pass => {
            let search = matches!(g.runner_pending, Some(Pending::ProgramSearch { .. }));
            let heap = matches!(g.runner_pending, Some(Pending::HeapBatch { .. }));
            let discount = matches!(
                g.runner_pending,
                Some(Pending::Discount { .. } | Pending::ChooseSetAside { .. })
            );
            let mut row = msg(if search {
                "Shuffle only"
            } else if discount || heap {
                "Skip install"
            } else {
                "Decline"
            })
            .action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = (!search && !heap).into();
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
                    row["pickVerb"] = "Reveal".into();
                    row["pickVerbMessage"] = msg("Reveal").fields;
                    row["pickByTitle"] = true.into();
                    row
                }
                Choice::Host(_) => target(g, p, "select", "hostOnIce"),
                Choice::Trash(_) => actions::select(g, p, "trash"),
                _ => actions::select(g, p, "replace"),
            }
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
            if let Some(Pending::InstallFromHeap { source }) = &g.runner_pending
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
            Pending::InstallFromHeap { source } => {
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
                    Some(trace7_cards::selection::GripInstall::ProgramsDuringRun) => {
                        resource::hint(v, msg("When the run ends, trash it unless it’s a trojan."));
                        msg("Install a program from your grip")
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
            Pending::ProgramSearch { source } => {
                if runner::programs(g).next().is_none() {
                    let hint = msg("No card can be installed now");
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }
                if g.runner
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
            Pending::TrashGrip { source, .. } => {
                (msg("Trash a card from the grip"), g.piece(*source))
            }
            Pending::TrashInstalled { source } => {
                (msg("Trash one installed card"), g.piece(*source))
            }
            Pending::BoostBreaker { source, amount, .. } => {
                (number("+{0} strength", *amount), g.piece(*source))
            }
            Pending::AdjustPower { source } => (msg("Power counters"), g.piece(*source)),
            Pending::DesignateServer { source } => (msg("Choose a server"), g.piece(*source)),
            Pending::TransferViruses { source, .. } => (msg("Choose a virus"), g.piece(*source)),
            Pending::SpendVirus(payment) => (msg("Spend virus counter"), g.piece(payment.source)),
            Pending::AccessVirus { source } => {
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
            Pending::Host { incoming } => (
                nested("Choose ice to host {0}", printed(incoming.id)),
                Some(incoming),
            ),
            Pending::OverMemory { .. } => (msg("Free memory · Trash a program"), None),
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
