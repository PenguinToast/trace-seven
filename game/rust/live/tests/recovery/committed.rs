//! A legacy generator can suspend inside a payment or trash and leave
//! a scalar obligation in its activity. Translate the *input*, never the
//! outcome digest. A credit amount has already been quoted, whereas
//! a count of trashed cards still needs the source's printed rate.
use super::{Game, Value, instructions::Body};
use serde::Deserialize;
use trace7_rules::{
    Effect, Side, Uid,
    cards::{
        Access, CorpEffect as Corp, Run, RunnerEffect as Runner,
        modes::{Count, Key, Reward},
        orders::{Build, Orders},
        selection::{
            GripInstall, Instead, RunnerPile, StackChoice,
            batch::{GripCards, Movement},
        },
    },
    effects::Task,
};

#[derive(Deserialize)]
pub(super) enum Commitment {
    /// The original frame was between two primitive instructions.
    /// Only the remaining, already authorized queue is restored here.
    Pending(Vec<Effect>),
    FinishPlay,
    Expose,
    RevealHq,
    PaidBreak,
    RunAtSite,
    RunCost,
    BottomDrawn,
    MillCost,
    PaidInterface,
    PaidInteraction,
    PaidPump,
    InstallBenefit,
    AdvanceLocal,
    CashOut,
    BreakerSearch,
    Encounter(String),
    TrashTarget,
    AfterSubject {
        event: trace7_rules::Event,
        target: String,
        completed: usize,
    },
    AttachAfterRez,
    AttachInstalled,
    TrashInspected,
    InstallSeveral,
    Trace,
    QuotedAmount,
    Derez,
    DerezIce,
    AfterTrade,
    DrawForMoved,
    ToGripAfterTrash,
    PredictExposure,
    NetAfterTags,
    BonusForBadPublicity,
    PublicityAfterTrash,
    DrawOrTag,
    RetrievedEquipment,
    DamageMill,
    Credit,
    Advance(String),
    Place(String),
    Mill(Side),
    ClearTags,
    Replacement,
    TagPayment,
    Distribution,
    AfterDamage,
    ScoredAdvancement,
    Printed(Body),
}

impl Commitment {
    pub fn tasks(
        &self,
        game: &mut Game,
        source: Uid,
        settlement: &Value,
        aliases: &super::Aliases,
    ) -> Vec<Task> {
        let progress = &settlement["progress"];
        let id = game.piece(source).unwrap().id;
        let owner = id.card().side;
        let mut amounts = ["n", "amount", "count", "remaining", "left"]
            .into_iter()
            .filter_map(|name| progress[name].as_i64());
        let n = amounts.next().map(|n| i16::try_from(n).unwrap());
        assert!(amounts.next().is_none(), "ambiguous interrupted amount");
        let copy = |reference: &Value| {
            let key = reference["$piece"].as_str().expect("physical reference");
            let index = settlement["image"]["pieces"]
                .as_object()
                .unwrap()
                .keys()
                .position(|k| k == key)
                .unwrap() as Uid;
            let card = game.piece(index).expect("missing archived copy");
            assert_eq!(aliases[&game.handle(card)], key);
            index
        };
        let effects = match self {
            Self::FinishPlay => {
                assert!(game.player(owner).resolving.iter().any(|p| p.uid == source));
                let remove_after = trace7_rules::definition(id)
                    .unwrap()
                    .remove_after_play
                    .expect("missing cleanup");
                return vec![Task::FinishPlay {
                    source,
                    owner,
                    remove_after: Some(remove_after),
                }];
            }
            Self::Expose => {
                let card = if let Some(cards) = progress["cards"].as_array() {
                    let [card] = cards.as_slice() else {
                        panic!("unfinished exposure group")
                    };
                    card
                } else {
                    &progress["t"]
                };
                let uid = copy(card);
                assert!(game.can_expose(game.piece(uid).unwrap()));
                return vec![Task::Expose(uid)];
            }
            Self::RevealHq => {
                let target = copy(&progress["t"]);
                assert!(game.corp.hand.iter().any(|p| p.uid == target));
                vec![Effect::RevealInHq(target)]
            }
            Self::InstallBenefit => vec![Effect::Corp(Corp::Orders(Orders::AfterInstall {
                target: copy(&progress["t"]),
            }))],
            Self::AdvanceLocal => {
                use trace7_rules::cards::orders::{LocalAdvancement, Rule};
                let Some(Rule::AdvanceLocal {
                    counters: LocalAdvancement::Place(rate),
                    ..
                }) = trace7_rules::definition(id).unwrap().order_rule
                else {
                    panic!("missing local advancement")
                };
                return vec![Task::AdvanceInstalled {
                    uid: copy(&progress["q"]),
                    counters: rate(game.this_turn.installed_hq),
                }];
            }
            Self::CashOut => {
                let [ability] = trace7_rules::definition(id).unwrap().abilities else {
                    panic!("ambiguous cash-out")
                };
                let card = game.piece(source).unwrap();
                let effect = ability
                    .cash_out_effect(game.ability_counters(card))
                    .unwrap();
                vec![Effect::TrashSourceAsCost, effect]
            }
            Self::BreakerSearch => {
                return vec![Task::RunnerAfter(
                    trace7_rules::runner::After::RevealBreaker(source),
                )];
            }
            Self::Encounter(target) => vec![Effect::EncounterIce(copy(&progress[target]))],
            Self::AfterSubject {
                event,
                target,
                completed,
            } => {
                let subject = copy(&progress[target]);
                let steps = Body::Trigger(*event).effects(game, source, Some(subject));
                assert!(*completed < steps.len());
                steps[*completed..].to_vec()
            }
            Self::AttachAfterRez => vec![Effect::Corp(Corp::AttachAfterRez(copy(&progress["t"])))],
            Self::AttachInstalled => {
                return vec![Task::RunnerAfter(
                    trace7_rules::runner::After::AttachInstalled {
                        source,
                        target: game.piece(copy(&progress["t"])).unwrap().installation_id(),
                    },
                )];
            }
            Self::TrashInspected => {
                let handles = progress["cards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| game.piece(copy(p)).unwrap().handle)
                    .collect();
                return vec![Task::RunnerAfter(
                    trace7_rules::runner::After::TrashInspected(handles),
                )];
            }
            Self::TrashTarget => {
                assert_eq!(progress["paid"], false);
                vec![
                    Effect::TrashSourceAsCost,
                    Effect::TrashChosen(copy(&progress["t"])),
                ]
            }
            Self::InstallSeveral => vec![Effect::Corp(Corp::Orders(Orders::InstallSeveral {
                origin: trace7_rules::cards::Origin::HandTogether(None),
                left: n.unwrap().try_into().unwrap(),
            }))],
            Self::Trace => vec![Effect::Trace(trace7_rules::cards::trace::Bid::ABILITY)],
            Self::QuotedAmount => {
                let (rule, budget) =
                    trace7_rules::corp_extra::orders::amount(game, source).unwrap();
                (rule.quote)(budget, n.unwrap()).then.to_vec()
            }
            Self::RunAtSite => {
                use trace7_rules::cards::selection::Site;
                let key = progress["p"]["$piece"].as_str().unwrap();
                let marks = &settlement["image"]["pieces"][key]["marks"];
                let (target, spec) = if let Some(name) = progress["server"].as_str() {
                    let target = Site::from_id(name).unwrap();
                    let spec = trace7_rules::definition(id)
                        .and_then(|d| d.designated_run(target))
                        .expect("expected a designated run");
                    (target, spec)
                } else {
                    let mut sites = marks.as_object().unwrap().iter().filter_map(|(key, n)| {
                        key.strip_prefix("target:")
                            .filter(|_| *n == game.serial)
                            .and_then(Site::from_id)
                    });
                    let site = sites.next().unwrap();
                    assert!(sites.next().is_none());
                    let effects = Body::Ability(0).effects(game, source, None);
                    let [Effect::Runner(Runner::RunSelected(spec))] = effects.as_slice() else {
                        panic!("expected run")
                    };
                    (site, *spec)
                };
                vec![Effect::Runner(Runner::RunAt { target, spec })]
            }
            Self::RunCost => {
                let ability = trace7_rules::definition(id).unwrap().ability(0).unwrap();
                assert_eq!(progress["cost"], "trash");
                let [run @ Effect::StartRun(_)] = ability.effects() else {
                    panic!("expected run")
                };
                let mut pending = ability.extra.expect("remaining cost").effects.to_vec();
                pending.push(*run);
                pending
            }
            Self::BottomDrawn => {
                let cards = progress["drawn"].as_array().unwrap();
                let count = cards.len().try_into().unwrap();
                let first = game.piece(copy(&cards[0])).unwrap().handle;
                for (offset, card) in cards.iter().enumerate() {
                    let piece = game
                        .runner
                        .hand
                        .iter()
                        .find(|p| p.uid == copy(card))
                        .expect("drawn to grip");
                    assert_eq!(piece.handle, first + offset as u64);
                }
                vec![Effect::RunnerPile(RunnerPile::BottomDrawn { first, count })]
            }
            Self::MillCost => {
                let amount = progress["cost"].as_i64().unwrap().try_into().unwrap();
                let (rule, budget) =
                    trace7_rules::corp_extra::orders::amount(game, source).unwrap();
                let quote = (rule.quote)(budget, amount);
                let [Effect::TrashFromRd(n), next] = quote.then.as_slice() else {
                    panic!("expected mill cost")
                };
                assert_eq!(i16::try_from(*n).unwrap(), amount);
                vec![*next]
            }
            Self::PaidInteraction => {
                use trace7_rules::cards::ability::Encounter;
                let print = settlement["owner"]["card"]
                    .as_str()
                    .map(|name| super::id(name).unwrap())
                    .unwrap_or(id);
                let def = trace7_rules::definition(print).unwrap();
                let mut abilities = if print == id {
                    def.abilities
                } else {
                    def.grants_host
                }
                .iter()
                .filter(|a| {
                    progress["cost"] != "tag"
                        || matches!(a.cost, trace7_rules::cards::Cost::TakeTags(_))
                })
                .filter_map(|a| a.encounter());
                let action = abilities.next().unwrap();
                let run = game.run.as_ref().unwrap();
                let instruction = match action {
                    Encounter::Weaken(n) => {
                        assert_eq!(progress["cost"], "tag");
                        assert!(game.runner.tags > 0);
                        serde_json::json!({"Weaken":n})
                    }
                    Encounter::WeakenIfStrong(n) => serde_json::json!({"Weaken":n}),
                    Encounter::BoostSelf(n) => {
                        assert_eq!(copy(&progress["t"]), source);
                        serde_json::json!({"Boost":n})
                    }
                    Encounter::BreakEdge(edge) => {
                        assert!(game.runner.discard.iter().any(|p| p.uid == source));
                        let index = edge.index(run.subs.len()).unwrap();
                        assert!(!run.subs[index].broken);
                        serde_json::json!({"BreakRow":run.row_id(index).unwrap()})
                    }
                    Encounter::ReturnAfterFullBreak(_) => {
                        // This archive stores the paid instruction and row
                        // flags, without a native encounter award. Verify
                        // its evidence directly before resuming the effect.
                        let ice = copy(&progress["ice"]);
                        assert_eq!(run.ice, Some(ice));
                        assert!(game.piece(ice).unwrap().rezzed);
                        assert!(!run.subs.is_empty());
                        assert!(run.subs.iter().all(|row| row.broken));
                        serde_json::json!({"Derez":{"return_source":true}})
                    }
                    Encounter::Bypass { lose_clicks, .. } => {
                        assert!(game.runner.discard.iter().any(|p| p.uid == source));
                        serde_json::json!({"Bypass":{"lose_clicks":lose_clicks}})
                    }
                    _ => panic!("unexpected paid interaction"),
                };
                assert!(abilities.next().is_none());
                // These snapshots all suspend at one outer encounter.
                assert_eq!(
                    run.run_effects().encounters,
                    u16::from(!run.subs.is_empty())
                );
                assert!(!run.forced_encounter());
                // The archived frame is inserted after binding this game.
                // Name its live run just as a newly paid interaction does.
                let owner = trace7_rules::run::RunOwner::current(game).unwrap();
                let paid = serde_json::from_value(serde_json::json!({
                    "source": source, "plan": null,
                    "effect":{"Encounter":{"run":null, "owner":owner, "ice":run.ice.unwrap(),
                        "encounter":run.run_effects().encounters, "instruction":instruction}}
                }))
                .unwrap();
                return vec![Task::PaidActivation(Box::new(paid))];
            }
            Self::PaidPump => {
                let amount = progress["boost"].as_i64().unwrap().try_into().unwrap();
                return vec![if let Some(fee) = progress["fee"].as_i64() {
                    assert_eq!(fee, i64::from(amount));
                    Task::BoostAndBreak {
                        owner: None,
                        source,
                        from: source,
                        ice: game.run.as_ref().unwrap().ice,
                        amount,
                    }
                } else {
                    let n = n.unwrap();
                    assert!(n > 1 && progress.get("rest").is_none());
                    return vec![
                        Task::BoostAfterPayment {
                            source,
                            amount,
                            owner: None,
                        },
                        Task::AbilityBalance {
                            source,
                            cost: n - 1,
                        },
                    ];
                }];
            }
            Self::PaidInterface => {
                // The debit belongs to this installation, even if another
                // copy of the same program is available when play resumes.
                let installed = game
                    .rig
                    .iter()
                    .find(|p| p.uid == source && p.faceup)
                    .unwrap();
                let ice = game.run.as_ref().unwrap().ice.unwrap();
                assert_eq!(
                    aliases[&game.handle(game.piece(ice).unwrap())],
                    settlement["image"]["root"]["run"]["ice"]
                );
                let terms = game.manual_interface(source, false).unwrap();
                let paid = serde_json::from_value(serde_json::json!({
                    "source": source, "installation": installed.handle, "terms": terms,
                    "picked": [], "pump": false, "ice": ice, "batch": null
                }))
                .unwrap();
                return vec![Task::ResolveInterface(Box::new(paid))];
            }
            Self::PaidBreak => {
                let count = trace7_rules::cards::ice::BreakLimit::Fixed(1);
                let paid = serde_json::from_value(serde_json::json!({
                    "source":source, "effect":{"Break":{"count":count,"alternate":true}},"plan":null
                }))
                .unwrap();
                return vec![Task::PaidActivation(Box::new(paid))];
            }
            Self::Pending(effects) => {
                assert!(!effects.is_empty());
                effects.to_vec()
            }
            Self::DrawOrTag => {
                assert_eq!(progress["draw"], false);
                vec![Effect::Tag(1)]
            }
            Self::PublicityAfterTrash => {
                assert!(
                    progress["targets"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|target| {
                            let key = target["$piece"].as_str().unwrap();
                            let marks = &settlement["image"]["pieces"][key]["marks"];
                            marks["fromInstalled"] == 1 && marks["byGame"] == 0
                        })
                );
                vec![Effect::BadPublicity(1)]
            }
            Self::RetrievedEquipment | Self::AfterTrade => {
                if matches!(self, Self::RetrievedEquipment) {
                    assert!(progress["drawn"].is_null());
                }
                let target = progress
                    .get("q")
                    .filter(|q| q.get("$piece").is_some())
                    .map(copy);
                game.trade(source)
                    .expect("missing trade")
                    .benefit
                    .effects(target)
                    .expect("missing trade target")
                    .into_owned()
            }
            Self::Derez | Self::DerezIce => {
                let uid = match self {
                    Self::Derez => copy(&progress["t"]),
                    _ => game.run.as_ref().unwrap().ice.unwrap(),
                };
                assert!(game.piece(uid).unwrap().rezzed);
                vec![Effect::DerezTarget(uid)]
            }
            Self::ToGripAfterTrash => {
                let pending = progress["cards"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(copy)
                    .collect::<Vec<_>>();
                let cards = pending
                    .into_iter()
                    .map(|uid| {
                        let i = game
                            .runner
                            .resolving
                            .iter()
                            .position(|p| p.uid == uid)
                            .unwrap();
                        game.runner.resolving.remove(i)
                    })
                    .collect();
                return vec![Task::ToGripAfterTrash {
                    source,
                    cards,
                    credits: n.unwrap(),
                }];
            }
            Self::PredictExposure => {
                let [Effect::PredictExposure(reward)] = trace7_rules::definition(id).unwrap().play
                else {
                    panic!("not a prediction")
                };
                let target = copy(&progress["t"]);
                let key = progress["t"]["$piece"].as_str().unwrap();
                let exposed = &settlement["image"]["root"]["flags"][format!("exposedBy:{key}")];
                assert_eq!(exposed, game.serial);
                let guess =
                    trace7_rules::effects::pile::PREDICTIONS[usize::try_from(n.unwrap()).unwrap()];
                assert_eq!(game.piece(target).unwrap().id.card().kind, guess);
                vec![Effect::Gain(*reward)]
            }
            Self::DrawForMoved => {
                let source = trace7_rules::Source::from(game.piece(source).unwrap());
                let targets = progress["chosen"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|entry| {
                        let uid = copy(&entry["t"]);
                        let p = game.piece(uid).unwrap();
                        // The archived flag records whether this was an active
                        // directive *before* trash moved it out of the rig.
                        let directive = entry["directive"].as_bool().unwrap();
                        assert!(!directive || p.id.card().has_subtype("directive"));
                        trace7_rules::cards::batches::Target {
                            uid,
                            id: p.id,
                            faceup: if p.id.card().has_subtype("directive") {
                                directive
                            } else {
                                p.faceup
                            },
                            installed_copy: false,
                        }
                    })
                    .collect();
                return vec![Task::AfterRigTrash { source, targets }];
            }
            Self::NetAfterTags => {
                return vec![Task::NetAfterTags {
                    source,
                    remaining: 3,
                }];
            }
            Self::BonusForBadPublicity => {
                let first = progress["before"].as_i64().unwrap();
                let bonus = i64::from(game.bad_pub) - first;
                let (rule, budget) =
                    trace7_rules::corp_extra::orders::amount(game, source).unwrap();
                let quote = (rule.quote)(budget, bonus.try_into().unwrap());
                let [Effect::BadPublicity(_), rest @ ..] = quote.then.as_slice() else {
                    panic!("missing bad publicity")
                };
                rest.to_vec()
            }
            Self::DamageMill => {
                let count = settlement["image"]["root"]["flags"]["damagePoints"]
                    .as_i64()
                    .unwrap();
                vec![Effect::TrashFromRd(count.try_into().unwrap())]
            }
            Self::Advance(key) | Self::Place(key) => {
                let uid = progress[key]["$piece"].as_str().expect("paid target");
                let counters = match self {
                    Self::Advance(_) => {
                        assert!(n.is_none());
                        1
                    }
                    _ => n.unwrap(),
                };
                assert!(counters > 0);
                let target = game
                    .servers
                    .iter()
                    .flat_map(|s| s.root.iter().chain(&s.ice))
                    .chain(&game.rig)
                    .find(|p| aliases[&game.handle(p)] == uid)
                    .expect("installed target");
                return vec![Task::AdvanceInstalled {
                    uid: target.uid,
                    counters,
                }];
            }
            Self::TagPayment => {
                let (rule, budget) =
                    trace7_rules::corp_extra::orders::amount(game, source).unwrap();
                let count: i16 = progress["tagsRemoved"]
                    .as_i64()
                    .unwrap()
                    .try_into()
                    .unwrap();
                let quote = (rule.quote)(budget, count);
                assert_eq!(quote.remove_tags, u16::try_from(count).unwrap());
                assert!(quote.pay.is_none());
                quote.then.to_vec()
            }
            Self::AfterDamage => {
                let menu = trace7_rules::definition(id).unwrap().modes.unwrap();
                assert!(matches!(menu.count, Count::PowerCycle(_)));
                let Reward::Instructions(Key::GainClick, [Effect::Damage(_, 1), after]) =
                    menu.choices[usize::try_from(n.unwrap() - 1).unwrap()].reward
                else {
                    panic!("missing post-damage action")
                };
                assert_eq!(progress["reset"], true);
                vec![*after, Effect::ClearPower]
            }
            Self::Distribution => {
                use trace7_rules::{
                    Event,
                    cards::{
                        behavior::{Answer, Decision},
                        orders::Batch,
                    },
                };
                // Recover the two printed rates from the selected type. Reopen the
                // question on a disposable copy, never replay the completed trash.
                let kind = serde_json::from_value(progress["category"].clone()).unwrap();
                let mut preview = game.clone();
                preview
                    .ask(owner, owner, source, Effect::Resolve(Event::Played))
                    .unwrap();
                let Decision::CardType {
                    kinds,
                    then: Answer::Queue(build),
                    ..
                } = preview.decision_for(source, Event::Played).unwrap()
                else {
                    panic!("missing recorded type question")
                };
                assert!(kinds.contains(&kind));
                let steps = build(kind).unwrap();
                let [
                    Effect::Corp(Corp::Batch(Batch::RunnerTrashKind {
                        kind: selected,
                        per,
                    })),
                    payout @ Effect::Corp(Corp::Orders(Orders::GainForInstalled(remaining, _))),
                ] = steps.as_slice()
                else {
                    panic!("missing printed rates")
                };
                assert_eq!((*selected, *remaining), (kind, kind));
                vec![Effect::GainFor(Side::Runner, n.unwrap() * per), *payout]
            }
            Self::Replacement => {
                let amount = n.unwrap();
                match trace7_rules::definition(id)
                    .unwrap()
                    .run_notes
                    .instead
                    .unwrap()
                {
                    Instead::PayToDrain if amount > 0 => {
                        vec![Effect::GainFor(Side::Corp, -amount), Effect::Tag(1)]
                    }
                    Instead::RevealAndTrash { reward, .. } => vec![Effect::Gain(reward * amount)],
                    _ => panic!("unexpected replacement"),
                }
            }
            Self::ScoredAdvancement => {
                let amount = n.unwrap();
                vec![
                    Effect::Corp(Corp::LoseRunnerCredits(amount)),
                    Effect::Gain(amount),
                ]
            }
            Self::Credit => vec![Effect::Gain(n.unwrap())],
            Self::ClearTags => vec![Effect::RemoveTags(n.unwrap().try_into().unwrap())],
            Self::Mill(Side::Corp) => vec![Effect::TrashFromRd(n.unwrap().try_into().unwrap())],
            Self::Mill(Side::Runner) => vec![Effect::TrashStack {
                by: Side::Runner,
                count: n.unwrap().try_into().unwrap(),
            }],
            Self::Printed(instruction) => {
                let original = instruction.effects(game, source, None);
                let [printed] = original.as_slice() else {
                    panic!("expected one printed instruction")
                };
                let amount = n.unwrap();
                assert!(amount >= 0);
                vec![match *printed {
                    Effect::Corp(Corp::Batch(batch)) => {
                        let plan = trace7_rules::definition(id).unwrap().batch_plan(batch);
                        let moved = usize::try_from(amount).unwrap();
                        let effects = (plan.after)(
                            trace7_rules::cards::batches::Outcome {
                                selected: moved,
                                moved,
                                targets: &[],
                            },
                            moved,
                        )
                        .unwrap();
                        let [effect] = effects.as_slice() else {
                            panic!("expected one committed effect");
                        };
                        *effect
                    }
                    Effect::RunnerPile(RunnerPile::MoveCards { movement, limit }) => {
                        let n = usize::try_from(amount).unwrap();
                        assert!(limit.is_none_or(|max| n <= usize::from(max)));
                        match movement {
                            Movement::TrashGrip(GripCards::Programs) => {
                                let then = trace7_rules::definition(id)
                                    .unwrap()
                                    .after_runner_batch
                                    .unwrap();
                                then(trace7_rules::cards::batches::Outcome {
                                    selected: n,
                                    moved: n,
                                    ..Default::default()
                                })
                                .unwrap()
                                .unwrap()
                            }
                            // The original generator had already multiplied the
                            // draw and summed the selected equipment's prices.
                            Movement::TrashGrip(GripCards::Any) => {
                                Effect::Draw(n.try_into().unwrap())
                            }
                            Movement::TrashGrip(GripCards::Equipment) => {
                                Effect::Runner(Runner::SearchStack(StackChoice::Equipment(amount)))
                            }
                            _ => panic!("unexpected grip obligation"),
                        }
                    }
                    Effect::Runner(Runner::BuyPower) => Effect::Runner(Runner::Power(amount)),
                    Effect::Corp(Corp::Orders(Orders::BuyIcePower)) => {
                        Effect::Corp(Corp::ChangePower(amount))
                    }
                    Effect::Wager(None) if progress["won"] == true => Effect::Gain(amount * 2),
                    Effect::Corp(Corp::Build(Build::Protect { left, refill })) => {
                        assert!((1..=i16::from(left)).contains(&amount));
                        Effect::Corp(Corp::Build(Build::Protect {
                            left: amount.try_into().unwrap(),
                            refill,
                        }))
                    }
                    Effect::Runner(Runner::DiscountInstall {
                        review_target,
                        cards: GripInstall::ProgramsUpTo(limit),
                        amount: discount,
                    }) => {
                        assert!((1..=i16::from(limit)).contains(&amount));
                        Effect::Runner(Runner::DiscountInstall {
                            review_target,
                            cards: GripInstall::ProgramsUpTo(amount.try_into().unwrap()),
                            amount: discount,
                        })
                    }
                    Effect::TrashForRun {
                        target, per_access, ..
                    } => Effect::StartRun(Run {
                        target,
                        extra_access: Access::Extra(u8::try_from(amount).unwrap() / per_access),
                        ..Run::ANY
                    }),
                    _ => panic!("unrecognized commitment {printed:?}"),
                }]
            }
        };
        effects
            .into_iter()
            .rev()
            .map(|effect| Task::Apply {
                owner,
                source,
                subject: None,
                event: None,
                sibling: None,
                effect,
            })
            .collect()
    }
}
