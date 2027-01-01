//! Translate the archived TS call frame to the pending native instruction.
//! Explicit targets are references into the original immutable inventory.
//! The expected menu and final position are never available to this adapter.
use super::{Game, Value, json};
use trace7_rules::{
    Effect,
    Side::{self, Corp},
    Uid,
    cards::{CorpEffect, Orders, Selection, selection::Passing},
    effects::Task,
};

#[derive(serde::Deserialize)]
pub(super) enum Step {
    SuccessfulRunCopy,
    StrengthAfterDerez,
    PaidHost,
    InstalledUntilTurnEnd,
    InstalledUntilRunEnd,
    ProtectTitle,
    AfterExpend,
    ReportPreventedHit,
    NameAgenda,
    ProgramSwap,
    DetachedOffer,
    ReturnForSteal,
    Purchase,
    PowerRemains,
    FinishLease,
    RunDenied,
    DerezRemainder,
    NoModesLeft,
    CommittedProtection,
    ShuffleHeld,
    MoveToHq,
    FinishGroup,
    RemoveAccess,
    HostAccess,
    PaidSwap,
    TrashAtRunEnd,
    PreventScore,
    RedrawIfAble,
    BoostForTurn,
    FireAfterRez,
    TrashUpTo,
    ProtectRig,
    ProtectBreak,
    RezOrReturn,
    FollowCopy,
    AccessReplacement,
    BottomBreaker,
    DerezForPower,
    DerezAndLock,
    Redirect,
    PointConversion,
    ReverseInstall,
    ResumeDeal,
    InstallWithDiscount,
    Reorder,
    CounterSurvey,
    RecallAgendas,
    AfterAgendaInstall,
    OrderInspected,
    RunNow,
    RandomBottom,
    ReverseToScore,
    EnterHosted,
    EnterOnAccess,
}

fn apply(owner: Side, source: Uid, effect: Effect) -> Task {
    Task::Apply {
        owner,
        source,
        subject: None,
        event: None,
        sibling: None,
        effect,
    }
}

impl Step {
    pub(super) fn tasks(&self, g: &mut Game, source: Uid, activity: &Value) -> Vec<Task> {
        let original = &activity["image"];
        let progress = &activity["progress"];
        let pieces = original["pieces"].as_object().unwrap();
        let lookup = |key: &str| pieces.keys().position(|n| n == key).unwrap() as Uid;
        let copy = |r: &Value| lookup(r["$piece"].as_str().unwrap());
        let target = |k: &str| copy(&progress[k]);
        let select = |s| Effect::Corp(CorpEffect::SelectCards(s));
        let order = |o| Effect::Corp(CorpEffect::Orders(o));
        let p = g.piece(source).unwrap();
        let owner = p.id.card().side;
        let rule = |effect| apply(owner, source, effect);
        let root = &original["root"];
        let saved = &root["run"];
        let effect = match self {
            Self::ShuffleHeld => {
                let held = progress["hostedCards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|q| {
                        let ix = g
                            .runner
                            .resolving
                            .iter()
                            .position(|p| p.uid == copy(q))
                            .unwrap();
                        g.runner.resolving.remove(ix)
                    })
                    .collect();
                return vec![Task::ShuffleHeld(held)];
            }
            Self::MoveToHq => {
                let ids = progress["cards"].as_array().unwrap();
                assert!(
                    ids.iter()
                        .map(copy)
                        .eq(g.corp.deck.iter().take(ids.len()).map(|p| p.uid))
                );
                Effect::Draw(ids.len().try_into().unwrap())
            }
            Self::FinishGroup => {
                let group = progress["group"].as_array().unwrap();
                let mut tasks = Vec::new();
                for outcome in progress["outcomes"].as_array().unwrap() {
                    assert_eq!(outcome["event"], "rez");
                    let target = copy(&outcome["target"]);
                    let q = g.piece(target).unwrap();
                    assert!(q.rezzed);
                    let print = q.id;
                    for uid in group.iter().map(copy).chain([target]) {
                        let id = g.piece(uid).unwrap().id;
                        for effect in trace7_rules::cards::effects_on(
                            id,
                            trace7_rules::Event::CardRezzed,
                            Some(target),
                            Some(print),
                        ) {
                            tasks.push(apply(Corp, uid, effect));
                        }
                    }
                }
                tasks.extend(group.iter().rev().map(|q| Task::CompleteRez {
                    source: copy(q),
                    cost: 0,
                    quote: Default::default(),
                }));
                return tasks;
            }
            Self::RemoveAccess | Self::HostAccess => {
                let target = target("t");
                if g.run.is_none() {
                    super::super::instructions::direct_access(g, target, "deck");
                }
                let run = g.run.as_mut().unwrap();
                run.breach.access = Some(target);
                run.phase = trace7_rules::run::Window::Access;
                if matches!(self, Self::RemoveAccess) {
                    // The earlier handoff still owes the once-per-turn use.
                    return vec![Task::RemoveAccess {
                        source,
                        target,
                        claimed: false,
                    }];
                }
                Effect::OfferAgendaHost { target }
            }
            Self::PaidSwap => {
                let r = g.run.as_ref().unwrap();
                let owner = trace7_rules::run::RunOwner::current(g).unwrap();
                let paid = serde_json::from_value(json!({
                    "source":source,"plan":null,
                    "effect":{"Encounter":{"run":null,"owner":owner,"ice":r.ice.unwrap(),
                        "encounter":r.run_effects().encounters,"instruction":"SwapAdjacent"}}
                }))
                .unwrap();
                return vec![Task::PaidActivation(Box::new(paid))];
            }
            Self::TrashAtRunEnd => {
                let target = if progress.get("q").is_some() {
                    target("q")
                } else {
                    target("t")
                };
                return vec![Task::RunnerAfter(
                    trace7_rules::runner::After::ExpireProgram {
                        source,
                        target: g.piece(target).unwrap().installation_id(),
                        attack: None,
                    },
                )];
            }
            Self::PreventScore => order(Orders::AfterInstall {
                target: target("q"),
            }),
            Self::RedrawIfAble => Effect::RandomGripToBottomIfAble(
                progress["n"].as_u64().unwrap().try_into().unwrap(),
            ),

            Self::CommittedProtection => {
                let run = g.run.as_mut().unwrap();
                assert_eq!(run.ice, Some(source));
                assert!(
                    g.corp
                        .discard
                        .iter()
                        .any(|p| p.id.card().kind == trace7_rules::Kind::Ice)
                );
                // Native ProtectPrinted commits the trash and its restriction
                // atomically. Reconstruct the already-paid record here, then
                // verify real break eligibility on the cold state.
                let mut saved = json!(run);
                saved["printed_protected"] = true.into();
                *run = serde_json::from_value(saved).unwrap();
                return Vec::new();
            }

            Self::AfterExpend => {
                let definition = trace7_rules::definition(p.id).unwrap();
                let ability = definition.ability(0).unwrap();
                assert!(matches!(
                    ability.cost,
                    trace7_rules::cards::Cost::Expend { .. }
                ));
                assert_eq!(progress["revealed"], false);
                let mut tasks: Vec<Task> =
                    ability.effects().iter().rev().cloned().map(rule).collect();
                tasks.push(rule(Effect::TrashSelf));
                return tasks;
            }
            Self::ReportPreventedHit => {
                return vec![Task::ReportPrevention(serde_json::from_value(json!({
                "kind":"Meat","card":trace7_rules::Source::from(p),"prevented":4,"remaining":0
            })).unwrap())];
            }
            Self::NameAgenda => {
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
                let title = super::super::id(progress["q"]["$print"].as_str().unwrap()).unwrap();
                Effect::WaiveNextSteal(title)
            }
            Self::ProgramSwap => {
                g.phase = trace7_rules::Phase::Response;
                g.side = g.active;
                trace7_rules::runner::resolve_paid(g, source, 0).unwrap();
                // The archived instruction already paid for this exchange.
                let Some(trace7_rules::runner::Pending::MoveProgram { swap_cost, .. }) =
                    g.runner_pending.as_mut()
                else {
                    panic!("missing exchange prompt")
                };
                assert_eq!(swap_cost.replace(0), Some(2));
                return vec![];
            }
            Self::DetachedOffer => {
                let q = target("t");
                let ix = g.runner.resolving.iter().position(|p| p.uid == q).unwrap();
                let cards = vec![g.runner.resolving.remove(ix)];
                return vec![Task::ChooseHeldInstall {
                    source,
                    discount: 1,
                    cards,
                }];
            }
            Self::ReturnForSteal => {
                let remaining = progress["remaining"].as_array().unwrap();
                let mut tasks = vec![rule(Effect::ShuffleDeck(Side::Runner))];
                tasks.extend(
                    remaining
                        .iter()
                        .rev()
                        .map(|q| rule(Effect::Corp(CorpEffect::UninstallToStack(copy(q))))),
                );
                return tasks;
            }
            Self::Purchase => {
                let target = target("t");
                let remaining = progress["remaining"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(copy)
                    .filter(|u| *u != target)
                    .collect::<Vec<_>>();
                let offer =
                    serde_json::from_value(json!({"source":source,"fee":1,"remaining":remaining}))
                        .unwrap();
                return vec![Task::RunnerAfter(
                    trace7_rules::runner::After::StackPurchase { offer, target },
                )];
            }
            Self::PowerRemains => {
                assert_eq!(progress["event"], "beforeDamage");
                assert!(p.power > 0);
                return Vec::new();
            }
            Self::FinishLease => {
                assert!(progress["picked"].as_array().unwrap().is_empty());
                assert!(
                    g.servers
                        .iter()
                        .flat_map(|s| s.ice.iter())
                        .all(|p| !p.rezzed)
                );
                return Vec::new();
            }
            Self::RunDenied => {
                let ice = target("t");
                let server = progress["server"].as_str().unwrap();
                let next = g
                    .server(server)
                    .unwrap()
                    .ice
                    .iter()
                    .find(|p| p.uid == ice)
                    .unwrap();
                assert!(next.rezzed);
                return Vec::new();
            }
            Self::DerezRemainder => {
                let left = progress["left"].as_array().unwrap();
                return left
                    .iter()
                    .rev()
                    .filter(|q| g.piece(copy(q)).is_some_and(|p| p.rezzed))
                    .map(|q| rule(Effect::DerezTarget(copy(q))))
                    .collect();
            }
            Self::NoModesLeft => {
                assert_eq!(progress["remaining"], 0);
                assert!(trace7_rules::definition(p.id).unwrap().partition.is_some());
                return Vec::new();
            }

            Self::SuccessfulRunCopy => {
                // Native activation registers the delayed trigger at the
                // instant the source is trashed, before any priority opens.
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
                let run = g.run.as_mut().unwrap();
                let mut encoded = json!(run);
                encoded["deferred"] = json!([source]);
                *run = serde_json::from_value(encoded).unwrap();
                return vec![];
            }
            Self::StrengthAfterDerez => {
                let target = target("t");
                let handle = g.handle(p);
                let id = p.id;
                let run = g.run.as_mut().unwrap();
                assert_eq!(run.ice, Some(target));
                run.fixture_effects()
                    .ice_boosts
                    .push((handle, id, target, 3));
                run.fixture_effects().ice_strength.push((target, 3));
                return vec![];
            }
            Self::PaidHost => {
                let target = target("t");
                assert_eq!(progress["payment"], "access");
                let r = g.run.as_mut().unwrap();
                r.breach.access = Some(target);
                // This frozen owner predates installation-bound hosting.
                return vec![Task::PaidAccessHost {
                    source,
                    target,
                    installation: None,
                }];
            }
            Self::InstalledUntilTurnEnd | Self::InstalledUntilRunEnd => {
                // Rust installs the selected program and records the return
                // obligation atomically. Carry the exact installed uid forward.
                let target = target("t");
                assert!(g.rig.iter().any(|p| p.uid == target && p.faceup));
                if matches!(self, Self::InstalledUntilTurnEnd) {
                    let mut s = json!(g.runner_state);
                    s["expiring_installs"] = json!([target]);
                    g.runner_state = serde_json::from_value(s).unwrap();
                } else {
                    let run = g.run.as_mut().unwrap();
                    let mut s = json!(run);
                    s["marked_programs"] = json!([target]);
                    *run = serde_json::from_value(s).unwrap();
                }
                return vec![];
            }
            Self::ProtectTitle => {
                assert!(!g.cannot_steal(p, &g.steal_taxes(p)));
                let mut image = json!(g);
                image["protected_titles"] = json!([[p.id, g.serial]]);
                *g = serde_json::from_value(image).unwrap();
                return vec![];
            }

            Self::BoostForTurn => {
                let amount = progress["amount"].as_i64().unwrap().try_into().unwrap();
                return vec![
                    rule(Effect::TurnStrength(target("t"), amount)),
                    rule(Effect::TrashSourceAsCost),
                ];
            }
            Self::FireAfterRez => {
                let ice = target("q");
                assert!(g.piece(ice).unwrap().rezzed);
                return vec![apply(Corp, ice, select(Selection::OptionalFireIce))];
            }
            Self::TrashUpTo => {
                let trashed = target("q");
                let p = g.corp.discard.iter().find(|p| p.uid == trashed).unwrap();
                select(Selection::TrashRunnerUpTo(
                    p.id.card().cost.unwrap_or_default(),
                ))
            }
            Self::ProtectRig => {
                let direct = progress["direct"]["$map"].as_array().unwrap();
                let pending = progress["targets"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(|p| {
                        direct.iter().find(|entry| entry[0] == *p).map(|entry| {
                            assert_eq!(entry[1], "corp");
                            copy(p)
                        })
                    })
                    .collect::<Vec<_>>();
                assert!(g.runner.discard.iter().any(|p| p.uid == source));
                let batch =
                    serde_json::from_value(json!({"actor":"corp","targets":pending,"skipped":[]}))
                        .unwrap();
                return vec![Task::ProtectRig(batch)];
            }
            Self::ProtectBreak => {
                let r = g.run.as_mut().unwrap();
                let ice = r.ice.unwrap();
                let mut rows = vec![];
                let mut breaker = None;
                for (i, row) in r.subs.iter_mut().enumerate() {
                    if saved["boosts"][format!("breaking:{i}")] != 1 {
                        continue;
                    }
                    assert!(row.broken);
                    let uid = row.by.take().unwrap();
                    assert_eq!(*breaker.get_or_insert(uid), uid);
                    // The TS decision is suspended between tentative and
                    // final breaks. Native rows are committed on confirmation.
                    row.broken = false;
                    rows.push(i);
                }
                return vec![
                    Task::ConfirmBreak {
                        resolution: None,
                        source: breaker.unwrap(),
                        ice,
                        rows: rows.into_iter().map(|i| r.row_id(i).unwrap()).collect(),
                    },
                    rule(select(Selection::ProtectBreak)),
                ];
            }
            Self::RezOrReturn | Self::FollowCopy => Effect::OnPass {
                ice: target("t"),
                offer: if matches!(self, Self::RezOrReturn) {
                    Passing::RezOrReturn
                } else {
                    Passing::FollowCopy
                },
            },
            Self::AccessReplacement => select(Selection::AccessReplacement(target("t"))),
            Self::BottomBreaker => {
                let r = g.run.as_mut().unwrap();
                let mut paid = vec![];
                for row in &r.subs {
                    if let Some(uid) = row.by
                        && !paid.contains(&uid)
                    {
                        paid.push(uid)
                    }
                }
                let mut fields = serde_json::to_value(&*r).unwrap();
                fields["used_breakers"] = json!(paid);
                *r = serde_json::from_value(fields).unwrap();
                select(Selection::BottomUsedBreaker)
            }
            Self::DerezForPower => {
                let ice = target("t");
                assert!(progress["spentPower"].as_i64().unwrap() > 0);
                return vec![rule(Effect::Tag(1)), rule(Effect::DerezTarget(ice))];
            }
            Self::DerezAndLock => {
                assert_eq!(progress["paid"], false);
                return vec![
                    rule(Effect::DerezAndLock(target("t"))),
                    rule(Effect::TrashSourceAsCost),
                ];
            }
            Self::Redirect => Effect::OnPass {
                ice: target("t"),
                offer: Passing::Reapproach,
            },
            Self::PointConversion => {
                let key = progress["p"]["$piece"].as_str().unwrap();
                let count = original["pieces"][key]["marks"]["directTrashes"]
                    .as_u64()
                    .unwrap()
                    .try_into()
                    .unwrap();
                order(Orders::PlaceOn {
                    target: trace7_rules::cards::orders::Placement::Installed,
                    count,
                })
            }
            Self::CounterSurvey => {
                let n = progress["n"].as_i64().unwrap();
                assert_eq!(n, i64::from(p.power) - 1);
                let mut steps = vec![rule(Effect::Countdown)];
                for _ in 0..n {
                    steps.push(rule(Effect::Draw(1)));
                    steps.push(rule(Effect::Gain(-1)));
                }
                return steps;
            }
            Self::ResumeDeal => return vec![Task::OpenFirstTurn],
            Self::InstallWithDiscount => {
                return vec![Task::CompleteRez {
                    source: target("t"),
                    cost: 0,
                    quote: Default::default(),
                }];
            }
            Self::Reorder => {
                Effect::RunnerPile(trace7_rules::cards::selection::RunnerPile::OrderPrefix {
                    count: progress["cards"]
                        .as_array()
                        .unwrap()
                        .len()
                        .try_into()
                        .unwrap(),
                    bottom: false,
                })
            }
            Self::RecallAgendas => {
                return vec![
                    rule(Effect::Gain(5)),
                    rule(Effect::ReturnFromScore {
                        side: Side::Runner,
                        uid: target("t"),
                    }),
                ];
            }
            Self::AfterAgendaInstall => {
                return vec![apply(
                    Corp,
                    target("q"),
                    order(Orders::DestinationFor {
                        source,
                        except_root: None,
                    }),
                )];
            }
            Self::OrderInspected => {
                return vec![Task::OrderAfterTrash {
                    source,
                    remaining: progress["remaining"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(copy)
                        .collect(),
                    runner: false,
                }];
            }
            Self::RunNow => Effect::StartRun(trace7_rules::cards::Run::ANY),
            Self::RandomBottom => {
                let n = progress["n"].as_u64().unwrap().try_into().unwrap();
                return vec![
                    apply(Side::Runner, source, Effect::Draw(1)),
                    rule(Effect::RandomGripToBottomIfAble(n)),
                ];
            }
            Self::EnterHosted => {
                let uid = target("t");
                let index = g
                    .hosted
                    .iter()
                    .position(|p| p.uid == uid && p.host == Some(source) && p.rezzed)
                    .unwrap();
                let card = g.hosted.remove(index);
                let server = g
                    .servers
                    .iter_mut()
                    .find(|s| s.root.iter().any(|p| p.uid == source))
                    .unwrap();
                server.root.push(card);
                select(Selection::EncounterHosted(uid))
            }
            Self::EnterOnAccess => {
                let r = g.run.as_mut().unwrap();
                assert_eq!(r.phase, trace7_rules::run::Window::Breach);
                Effect::EncounterIce(target("target"))
            }
            Self::ReverseToScore | Self::ReverseInstall => {
                let install = matches!(self, Self::ReverseInstall);
                assert!(g.corp.resolving.iter().any(|p| p.uid == source));
                let back = if pieces
                    .values()
                    .any(|p| p["zone"] == "identity" && p["marks"]["genesis"] == 1)
                {
                    trace7_rules::id("reboot_cocytus").unwrap()
                } else {
                    trace7_rules::id("reboot_injunction").unwrap()
                };
                if !install {
                    let index = g
                        .corp
                        .resolving
                        .iter()
                        .position(|p| p.uid == source)
                        .unwrap();
                    let mut card = g.corp.resolving.remove(index);
                    let server = pieces[progress["p"]["$piece"].as_str().unwrap()]["server"]
                        .as_str()
                        .unwrap();
                    card.rezzed = true;
                    g.server_mut(server).unwrap().ice.push(card);
                }
                let follow = if install {
                    order(Orders::DestinationFor {
                        source,
                        except_root: None,
                    })
                } else {
                    Effect::Resolve(trace7_rules::Event::Activated)
                };
                return vec![rule(follow), rule(Effect::FlipTo(back))];
            }
        };
        vec![rule(effect)]
    }
}
