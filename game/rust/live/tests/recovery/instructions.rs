//! Test-only reconstruction of an interrupted printed instruction.
//! Resolve the recorded copy against the frozen inventory first. A
//! reviewed instruction address describes what was still pending, never
//! what the answer should do. Rules supply all effects, prices and menus.
use super::synchronous::remaining;
use super::{Action, Game, ManualMatch, Phase, Value, json};
use serde::Deserialize;
use trace7_archive::Position;
use trace7_live::Checkpoint;
use trace7_rules::{
    Effect, Event, Uid,
    cards::{self, Run},
    definition,
    effects::Task,
    run::{self, Window},
};

#[derive(Deserialize, Debug)]
pub(super) enum Body {
    Play,
    Ability(usize),
    Trigger(Event),
    Protection,
    Run(super::replace::Question),
    Funding,
    ScheduledIce {
        rez: bool,
        server: String,
    },
    Equipment(i16),
    PaidAmount(i16),
    Copies,
    TrashHq,
    Ambush(Option<trace7_rules::Kind>),
    ReserveProgram,
    TrashedStack,
    AfterRowDraw,
    Overadvance(u16),
    Converted(u8),
    BreakFee(u8),
    Recycle(u8),
    RecoverFacedown(i16),
    Install(super::installs::Pick),
    BeforeDraw(u16),
    AfterVariableDraw,
    Purchase(i16),
    AfterGuess,
    PaidSearch,
    AfterDividend,
    AfterPayment(i16),
    RevealedFace(u8),
    CashOut {
        counter: String,
        amount: i16,
    },
    InstallQuota {
        left: u16,
        draw: bool,
    },
    AfterReveal,
    RecycleFlipped,
    StackFlipped,
    LastMode(cards::orders::modes::ModeId),
    Trace {
        base: i16,
        corp: i16,
        runner: i16,
        link: i16,
        #[serde(default)]
        row: Option<u16>,
    },
    Psi {
        corp: u8,
        runner: u8,
    },
}

#[derive(Deserialize, Debug, Copy, Clone, PartialEq, Eq)]
pub(super) enum Parent {
    Response,
    Run,
    Access,
    StartWindow,
    MandatoryDraw,
    EndTurn,
    FirstTurn,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(super) struct Remainder {
    source: String,
    trigger: Option<Event>,
    ability: Option<usize>,
    completed: usize,
    subject: Option<String>,
    #[serde(default)]
    detached: bool,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(super) struct Stage {
    pub instruction: Body,
    /// Completed steps in the archived instruction, before native grouping.
    #[serde(default)]
    pub completed: usize,
    pub source: String,
    pub subject: Option<String>,
    /// Both full matches and isolated answers unwind the active play
    /// owner on completion (answerQuestion in engine/effects.ts).
    #[serde(default)]
    pub finish: bool,
    pub play_tail: Option<PlayTail>,
    /// The suspended outer instruction or priority window. A bare
    /// instruction probe has no such parent, even if a run exists.
    pub parent: Option<Parent>,
    /// A parent trigger interrupted by this question, or the remaining
    /// simultaneous trigger which was already selected for resolution.
    #[serde(default)]
    pub remaining: Vec<Remainder>,
    /// Earlier answers inside this instruction that only routed the player
    /// to this question. The complete material must still equal the archive.
    #[serde(default)]
    pub prior: Vec<Action>,
    pub selected: Option<String>,
    pub previous_pick: Option<String>,
}

#[derive(Deserialize, Debug)]
pub(super) enum PlayTail {
    After(usize),
    ReturnToDeck,
}

impl Body {
    pub fn effects(&self, g: &Game, uid: Uid, subject: Option<Uid>) -> Vec<Effect> {
        use cards::{
            RunnerEffect::{RunBoost, StrengthenByGrip},
            selection::RunBoost::Bind,
        };
        let id = g.piece(uid).expect("instruction source").id;
        let def = definition(id).expect("printed rule");
        // The archived breaker choice still owed [trash]. Once selected,
        // its old Activated trigger contained both the cost and the boost.
        // The recorded completion count skips the already paid cost.
        if let [ability] = def.abilities
            && let Some((_, steps)) = ability.prior_trash_sequence()
            && let [Effect::Runner(RunBoost(Bind(Event::Activated)))] = steps
        {
            match self {
                Self::Ability(0) => return steps.to_vec(),
                Self::Trigger(Event::Activated) => {
                    let target = subject.expect("selected icebreaker");
                    return vec![
                        Effect::TrashSourceAsCost,
                        Effect::Runner(StrengthenByGrip(target)),
                    ];
                }
                _ => {}
            }
        }
        match self {
            Self::Install(_) => unreachable!(),
            Self::Play => def.play.to_vec(),
            Self::BeforeDraw(n) => {
                assert!(def.modifiers.contains(&cards::Modifier::FilterFirstDraw));
                vec![Effect::BottomBeforeDraw(*n)]
            }
            Self::PaidAmount(n) => {
                let (name, budget) = trace7_rules::corp_extra::orders::amount(g, uid).unwrap();
                assert!(name.play_cost);
                let quote = (name.quote)(budget, *n);
                assert_eq!(quote.pay, Some(*n));
                quote.then.into_vec()
            }
            Self::Copies => {
                let print = g
                    .corp
                    .discard
                    .iter()
                    .find(|p| Some(p.uid) == subject)
                    .unwrap()
                    .id;
                vec![Effect::Corp(cards::CorpEffect::ToHq(
                    cards::orders::Search::Copies { print, first: None },
                ))]
            }
            Self::TrashHq => {
                assert!(matches!(def.abilities[0].cost, cards::Cost::TrashGrip));
                vec![Effect::Corp(cards::CorpEffect::SelectCards(
                    cards::Selection::TrashFromHq,
                ))]
            }
            Self::Ambush(kind) => {
                // The optional cost has already been paid. Resume the
                // post-payment selection without charging it twice.
                use cards::orders::Batch;
                let max = g.piece(uid).unwrap().advancement as u16;
                let batch = if def
                    .triggers
                    .iter()
                    .any(|t| t.on == Event::AccessedInstalled)
                {
                    let kind = kind.unwrap();
                    Batch::TrashInstalledKind { kind, max }
                } else {
                    Batch::ShuffleRig(max)
                };
                vec![Effect::Corp(cards::CorpEffect::Batch(batch))]
            }
            Self::ReserveProgram => vec![
                Effect::RunnerPile(cards::selection::RunnerPile::ReserveProgram(uid)),
                Effect::Runner(cards::RunnerEffect::ReturnReserved),
            ],
            Self::TrashedStack => unreachable!(),
            Self::AfterRowDraw => unreachable!(),
            Self::Overadvance(n) => vec![Effect::Corp(cards::CorpEffect::TrashRig {
                count: *n,
                publicity: 1,
            })],
            Self::Converted(n) => vec![Effect::Corp(cards::CorpEffect::Orders(
                cards::Orders::PlaceOn {
                    count: i16::from(*n),
                    target: cards::orders::Placement::Installed,
                },
            ))],
            Self::BreakFee(n) => vec![Effect::RunnerPile(cards::selection::RunnerPile::RunToll(
                usize::from(*n),
            ))],
            Self::Recycle(count) => vec![Effect::RunnerPile(
                cards::selection::RunnerPile::Recycle(*count),
            )],
            Self::RecoverFacedown(amount) => vec![cash_out(g, uid, "advancement", *amount)],
            Self::Equipment(amount) => {
                assert!(matches!(
                    def.play,
                    [Effect::RunnerPile(
                        cards::selection::RunnerPile::MoveCards {
                            movement: cards::selection::batch::Movement::TrashGrip(
                                cards::selection::batch::GripCards::Equipment
                            ),
                            ..
                        }
                    )]
                ));
                let search = cards::selection::StackChoice::Equipment(*amount);
                vec![Effect::Runner(cards::RunnerEffect::SearchStack(search))]
            }
            Self::RecycleFlipped | Self::StackFlipped => {
                use cards::{CorpEffect::Batch, orders::Batch as Group};
                let effects = Body::Trigger(Event::Scored).effects(g, uid, None);
                let [Effect::Corp(Batch(step @ Group::StageFacedown(count)))] = effects.as_slice()
                else {
                    panic!("expected a printed archive selection")
                };
                let n = g.staged_archives.len();
                let max = usize::from(*count);
                assert!(n > 0 && n <= max);
                // A later frozen top decision includes the copies remaining
                // after recycling. Rebuild the card's scheduled suffix only.
                let resume_top = matches!(self, Self::StackFlipped);
                let moved = if resume_top { max } else { n };
                let effects = (def.batch_plan(*step).after)(
                    cards::batches::Outcome {
                        selected: moved,
                        moved,
                        targets: &[],
                    },
                    max,
                )
                .unwrap();
                let Some(Effect::Corp(Batch(Group::ShuffleStaged(limit)))) = effects.first() else {
                    panic!("expected a printed shuffle");
                };
                if resume_top {
                    assert!(n <= max - usize::from(*limit));
                    assert!(matches!(
                        effects.get(1),
                        Some(Effect::Corp(Batch(Group::TopStaged)))
                    ));
                    effects[1..].to_vec()
                } else {
                    effects.into_vec()
                }
            }
            Self::Purchase(n) => {
                use cards::selection::{GripMatch, Inspection::*};
                assert!(matches!(
                    def.play,
                    [Effect::Inspect(Name(GripMatch::BuyAdvancements))]
                ));
                vec![Effect::Inspect(PlacePaid(*n))]
            }
            Self::AfterGuess => {
                use cards::selection::RunInstruction::*;
                assert!(matches!(def.play, [Effect::RunInstruction(SecretBid)]));
                vec![Effect::RunInstruction(ChooseBypass)]
            }
            Self::PaidSearch => {
                use cards::{CorpEffect, Orders};
                assert!(matches!(
                    def.play,
                    [Effect::Corp(CorpEffect::Orders(Orders::PriceSearch))]
                ));
                vec![Effect::Corp(CorpEffect::ToHq(cards::orders::Search::Deck))]
            }
            Self::Protection | Self::Run(_) | Self::Funding | Self::ScheduledIce { .. } => {
                unreachable!()
            }
            Self::Psi { corp, runner } => {
                let stakes = def.psi.expect("printed psi stakes");
                if corp == runner {
                    stakes.on_same
                } else {
                    stakes.on_different
                }
                .to_vec()
            }
            Self::Trace {
                base,
                corp,
                runner,
                link,
                row,
            } => {
                // The bids and link are historical facts. Only the as-yet
                // unfulfilled consequence comes from current printed rules.
                let trace = trace7_rules::trace::rule(
                    g,
                    uid,
                    cards::trace::Bid {
                        row: row.map(|number| cards::ice::Template::Printed(id, number)),
                        ..cards::trace::Bid::ABILITY
                    },
                )
                .expect("trace instruction");
                assert!(trace.ice_success.is_none() && trace.repeat_at.is_none());
                let margin =
                    i32::from(*base) + i32::from(*corp) - i32::from(*runner) - i32::from(*link);
                if margin <= 0 {
                    return trace.failure.to_vec();
                }
                let mut effects = trace.success.to_vec();
                if let Some(extra) = trace.on_success {
                    effects.push(extra.effect(margin).unwrap());
                }
                effects
            }
            Self::AfterReveal => {
                let cards::orders::Rule::TrashOrReveal { reveal, .. } = def.order_rule.unwrap()
                else {
                    panic!("missing reveal benefit")
                };
                reveal.to_vec()
            }
            Self::LastMode(mode) => {
                use cards::orders::{Rule, modes::Benefit};
                let Rule::Modes(menu) = def.order_rule.unwrap() else {
                    panic!("missing mode menu")
                };
                match menu.benefit(*mode).unwrap() {
                    Benefit::Install { .. } => vec![Effect::Corp(cards::CorpEffect::Orders(
                        cards::Orders::InstallFrom(cards::Origin::Hand),
                    ))],
                    Benefit::AdvanceIce(_) => vec![Effect::Corp(cards::CorpEffect::AdvanceIce(1))],
                    _ => panic!("unsupported pending benefit"),
                }
            }
            Self::CashOut { counter, amount } => vec![cash_out(g, uid, counter, *amount)],
            Self::InstallQuota { left, draw } => {
                use cards::{CorpEffect::Orders as Order, Orders, Origin};
                let mut effects = Vec::new();
                if *draw {
                    effects.push(Effect::Corp(Order(Orders::DrawUpTo(*left))));
                }
                effects.push(Effect::Corp(Order(Orders::InstallSeveral {
                    origin: Origin::HandTogether(None),
                    left: *left,
                })));
                effects
            }
            Self::AfterDividend => {
                use cards::CorpEffect::{ResolveDividend, SpendDividend};
                let printed = cards::effects(id, Event::DiscardEnded).collect::<Vec<_>>();
                let [Effect::Corp(SpendDividend(benefit))] = printed.as_slice() else {
                    panic!("missing dividend benefit")
                };
                vec![Effect::Corp(ResolveDividend(*benefit))]
            }
            Self::AfterPayment(amount) => {
                let (rule, budget) = trace7_rules::corp_extra::orders::amount(g, uid).unwrap();
                let quote = (rule.quote)(budget, *amount);
                assert_eq!(quote.pay, Some(*amount));
                quote.then.to_vec()
            }
            Self::RevealedFace(face) => {
                let (_, effect) = def.identity_faces[usize::from(*face) - 1];
                vec![effect]
            }
            Self::AfterVariableDraw => {
                // The completed draw count was never saved. Its result is
                // already in HQ. Accept only a shared, choice-independent
                // suffix for every possible number of cards drawn.
                let (rule, budget) = trace7_rules::corp_extra::orders::amount(g, uid).unwrap();
                let mut common = None;
                for n in 0..=(rule.limit)(budget) {
                    let quote = (rule.quote)(budget, n);
                    let [Effect::Draw(count), tail @ ..] = quote.then.as_slice() else {
                        panic!("missing draw")
                    };
                    assert_eq!(n, i16::from(*count));
                    assert_eq!(common.get_or_insert_with(|| tail.to_vec()), tail);
                }
                common.unwrap()
            }
            Self::Ability(id) => {
                let a = def.ability(*id).expect("printed ability");
                match super::interruptions::unpaid_picker(a) {
                    Some(question) => vec![question],
                    None => a.effects().to_vec(),
                }
            }
            // The frozen Umbrella pauses predate moving the draw from a
            // generic break trigger onto the successful paid ability.
            Self::Trigger(Event::Break)
                if def.breaker.is_some_and(|b| {
                    matches!(b.after_break, cards::ice::AfterBreak::OfferBothDrawIfBroken)
                }) =>
            {
                vec![Effect::OfferBothDraw(None)]
            }
            Self::Trigger(event) => {
                assert!(def.triggers.iter().any(|t| t.on == *event));
                let print = subject.map(|u| g.piece(u).unwrap().id);
                cards::effects_on(id, *event, subject, print).collect()
            }
        }
    }
}

/// Recover the pre-trash count from the interrupted instruction only.
/// The actual discarded source must already have lost its counters.
pub(super) fn cash_out(g: &Game, uid: Uid, counter: &str, amount: i16) -> Effect {
    let print = g.piece(uid).unwrap().id;
    let piece = g
        .player(print.card().side)
        .discard
        .iter()
        .find(|p| p.uid == uid)
        .expect("already trashed");
    assert_eq!(
        (piece.credits, piece.virus, piece.power, piece.advancement),
        (0, 0, 0, 0)
    );
    let mut counters = g.ability_counters(piece);
    match counter {
        "virus" => counters.physical_viruses = amount,
        "credits" => counters.credits = amount,
        "power" => counters.power = amount,
        "advancement" => counters.advancement = amount,
        _ => panic!("unknown captured counter"),
    }
    let [ability] = definition(print).unwrap().abilities else {
        panic!("ambiguous cash-out")
    };
    ability.cash_out_effect(counters).expect("cash-out effect")
}

/// Use the native serialized queue schema to supply the pending stack.
/// This path is deliberately confined to the fixture reader. It cannot
/// register commands or bypass any move validation on a running server.
pub(super) fn pending(g: Game, seed: &str, stack: Vec<Task>) -> Game {
    let mut value = serde_json::to_value(&g).unwrap();
    assert!(value["queue"].get("pending").is_none());
    value["queue"]["pending"] = stack.into_iter().map(|task| json!({"task":task})).collect();
    let mut staged: Game = serde_json::from_value(value).unwrap();
    staged.bind(seed, [&g.formats[0], &g.formats[1]]).unwrap();
    staged
}

pub(super) fn resume(mut g: Game, seed: &str, pos: &Position, record: &Value) -> ManualMatch {
    let archive = Checkpoint::load(pos).unwrap();
    let lookup = |uid: &str| {
        archive
            .runtime
            .pieces
            .iter()
            .position(|p| p.uid == uid)
            .expect("archived copy") as Uid
    };
    let mut stage: Stage = serde_json::from_value(record["stage"].clone()).unwrap();
    let source = lookup(&stage.source);
    if matches!(stage.instruction, Body::RecycleFlipped | Body::StackFlipped) {
        let selection = &archive.runtime.resolution.selection;
        assert!(g.staged_archives.is_empty());
        if let Body::RecycleFlipped = stage.instruction {
            assert!(
                selection
                    .get("picked")
                    .unwrap()
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
        }
        for card in selection.get("rest").unwrap().as_array().unwrap() {
            let uid = super::continuations::physical_copy(&archive, card);
            assert!(g.corp.discard.iter().any(|p| p.uid == uid && !p.faceup));
            assert!(!g.staged_archives.contains(&uid));
            g.staged_archives.push(uid);
        }
    }
    let subject = stage.subject.as_deref().map(lookup);
    let id = g.piece(source).expect("missing task source").id;
    let owner = id.card().side;
    if let Body::AfterPayment(amount) | Body::Purchase(amount) = stage.instruction {
        assert_eq!(
            archive
                .runtime
                .resolution
                .selection
                .get("amount")
                .unwrap()
                .as_i64(),
            Some(i64::from(amount))
        );
    }
    // Never infer a committed amount from the current price or the cards
    // still in play. Check the quote against the interrupted instruction.
    match stage.instruction {
        Body::Overadvance(n) => {
            let pieces = &archive.runtime.pieces;
            let saved = pieces.iter().find(|p| p.uid == stage.source).unwrap();
            assert_eq!(
                pieces.marks(saved).unwrap().get("excess").unwrap().as_i64(),
                Some(i64::from(n))
            );
        }
        Body::Install(super::installs::Pick::Reinstall(n)) => {
            let pieces = &archive.runtime.pieces;
            let saved = pieces.iter().find(|p| p.uid == stage.source).unwrap();
            assert_eq!(
                pieces
                    .marks(saved)
                    .unwrap()
                    .get("discount")
                    .unwrap()
                    .as_i64(),
                Some(i64::from(n))
            );
        }
        Body::Converted(n) | Body::BreakFee(n) => {
            let field = if matches!(stage.instruction, Body::BreakFee(_)) {
                "count"
            } else {
                "n"
            };
            assert_eq!(
                archive
                    .runtime
                    .resolution
                    .selection
                    .get(field)
                    .unwrap()
                    .as_i64(),
                Some(i64::from(n))
            );
        }
        _ => {}
    }
    if let Body::RevealedFace(face) = stage.instruction {
        assert_eq!(g.player(owner).identity.uid, source);
        g.player_mut(owner).identity.face = face;
    }
    if let Body::Trace { row, .. } = &mut stage.instruction {
        assert!(row.is_none());
        if record.get("standalone").is_some() {
            let printed = super::standalone::instruction(archive.root, &stage.source, id.name());
            *row = Some(printed.try_into().unwrap());
        }
    }
    let owner_key = record["owner"].as_str().unwrap().split('/').next().unwrap();
    // Shared questions sometimes name a mechanic rather than a print.
    // Bind those to the archived selection's exact physical source.
    if matches!(stage.instruction, Body::Funding) {
        assert_eq!(record["owner"], "/funding-source");
    } else if record["owner"] == "/install-destination" {
        let target = super::continuations::physical_copy(
            &archive,
            archive.runtime.resolution.selection.get("p").unwrap(),
        );
        assert_eq!(target, lookup(stage.selected.as_deref().unwrap()));
        assert!(archive.runtime.resolution.active.iter().any(|frame| {
            frame
                .progress
                .get("p")
                .is_some_and(|p| super::continuations::physical_copy(&archive, p) == source)
        }));
    } else if let Body::Install(super::installs::Pick::Mode(ref key)) = stage.instruction {
        let modes = archive.runtime.resolution.active.last().unwrap();
        assert_eq!(
            super::continuations::physical_copy(&archive, modes.progress.get("p").unwrap()),
            source
        );
        assert_eq!(
            modes
                .progress
                .get("taken")
                .unwrap()
                .to_json()
                .as_array()
                .unwrap()
                .last()
                .unwrap(),
            key
        );
    } else if (owner_key.is_empty() || owner_key == "@install" || owner_key == "@card-modes")
        && stage.finish
        && archive.runtime.resolution.selection.get("p").is_none()
    {
        let outer = archive.runtime.resolution.active.first().unwrap();
        assert_eq!(
            source,
            super::continuations::physical_copy(&archive, outer.progress.get("p").unwrap())
        );
    } else if owner_key.is_empty() || owner_key.starts_with('@') {
        let key = archive
            .runtime
            .resolution
            .selection
            .get("p")
            .unwrap()
            .get("$piece")
            .unwrap()
            .as_str()
            .unwrap();
        let piece = archive.runtime.pieces.piece(key).unwrap();
        assert_eq!(stage.source, piece.uid);
    } else {
        assert_eq!(owner_key, id.name());
    }
    if let Some(route) = record.get("route") {
        let printed = archive
            .root
            .get("run")
            .unwrap()
            .get("subs")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|sub| {
                let [print, number] = sub.get("instruction").unwrap().as_array().unwrap() else {
                    panic!("expected a printed row")
                };
                Address::Printed(print.as_str().unwrap(), number.as_i64().unwrap())
            })
            .collect::<Vec<_>>();
        restore_run(&mut g, seed, route, &printed, lookup);
        if let Some(key) = route["access"].as_str() {
            let uid = lookup(key);
            assert_eq!(subject, Some(uid));
            g.run.as_mut().unwrap().breach.access = Some(uid);
        }
    }
    if matches!(stage.instruction, Body::Funding) {
        return super::funding::resume(g, &archive, source);
    }
    if stage.parent == Some(Parent::Access) {
        let outer = archive.runtime.resolution.active.first().unwrap();
        assert!(matches!(
            outer.owner,
            trace7_archive::resolution::Owner::Mechanic("access-card")
        ));
        let accessed =
            super::continuations::physical_copy(&archive, outer.progress.get("p").unwrap());
        let zone = outer.progress.get("zone").unwrap().as_str().unwrap();
        direct_access(&mut g, accessed, zone);
    }
    if matches!(stage.instruction, Body::Protection) {
        return super::standalone::protection(g, &archive, stage, seed);
    }
    if matches!(stage.instruction, Body::Trigger(Event::FirstCorpDraw)) {
        // The legacy batch marks its members individually. Native rules
        // rotate the cards together and recognize the fresh handle range.
        let pieces = &archive.runtime.pieces;
        let mut handles = pieces
            .iter()
            .filter(|p| {
                pieces
                    .marks(p)
                    .and_then(|marks| marks.get("extraDraw"))
                    .and_then(trace7_archive::Node::as_i64)
                    == Some(i64::from(g.serial))
            })
            .filter_map(|p| {
                g.corp
                    .hand
                    .iter()
                    .find(|c| c.uid == lookup(p.uid))
                    .map(|c| c.handle)
            })
            .collect::<Vec<_>>();
        handles.sort_unstable();
        let first = handles[0];
        assert!(handles.windows(2).all(|p| p[1] == p[0] + 1));
        let mut image = json!(g);
        image["draw_batch"] = json!(first..(first + handles.len() as u64));
        let mut loaded: Game = serde_json::from_value(image).unwrap();
        loaded.bind(seed, [&g.formats[0], &g.formats[1]]).unwrap();
        g = loaded;
    }
    let mut stack = Vec::new();
    match stage.parent {
        Some(Parent::MandatoryDraw) => {
            assert_eq!(g.active, trace7_rules::Side::Corp);
            stack.push(Task::MandatoryDraw);
        }
        Some(Parent::EndTurn) => stack.push(Task::EndTurn),
        Some(Parent::FirstTurn) => stack.push(Task::OpenFirstTurn),
        _ => {}
    }
    let def = definition(id).unwrap();
    if matches!(stage.instruction, Body::Trigger(Event::FirstAgendaOpCredit)) {
        g.this_turn.agenda_op_credit = true;
    }
    if stage.finish {
        // A trigger can suspend an unrelated play. Always finish the
        // actual card on the play frame, never the source of the question.
        let outer = archive.runtime.resolution.active.first().unwrap();
        assert!(matches!(
            outer.owner,
            trace7_archive::resolution::Owner::Mechanic("play")
        ));
        let source =
            super::continuations::physical_copy(&archive, outer.progress.get("p").unwrap());
        let card = g.piece(source).unwrap().id;
        let def = definition(card).unwrap();
        let owner = card.card().side;
        assert!(g.player(owner).resolving.iter().any(|p| p.uid == source));
        stack.push(Task::FinishPlay {
            owner,
            source,
            remove_after: def.remove_after_play,
        });
        if def.triggers.iter().any(|t| t.on == Event::PlayEnded) {
            stack.push(Task::AfterPlay(source));
        }
        if let Some(tail) = stage.play_tail {
            let effects = match tail {
                PlayTail::After(skip) => {
                    let body = if def.play.is_empty() {
                        Body::Trigger(Event::Played)
                    } else {
                        Body::Play
                    };
                    assert!(skip > 0);
                    remaining(&body.effects(&g, source, None), skip)
                }
                PlayTail::ReturnToDeck => {
                    // This mode commits income and both draws before credit reactions.
                    let selected = archive
                        .runtime
                        .resolution
                        .active
                        .iter()
                        .find(|frame| {
                            matches!(
                                frame.owner,
                                trace7_archive::resolution::Owner::Mechanic("card-modes")
                            )
                        })
                        .unwrap();
                    assert_eq!(
                        super::continuations::physical_copy(
                            &archive,
                            selected.progress.get("p").unwrap()
                        ),
                        source
                    );
                    assert_eq!(
                        selected.progress.get("taken").unwrap().to_json(),
                        json!(["gain-4-credits-draw-2-return-1-to-r-d"])
                    );
                    vec![Effect::Corp(cards::CorpEffect::SelectCards(
                        cards::Selection::TopOfDeck,
                    ))]
                }
            };
            stack.extend(effects.into_iter().rev().map(|effect| Task::Apply {
                owner,
                source,
                subject: None,
                event: Some(Event::Played),
                sibling: None,
                effect,
            }));
        }
    } else {
        assert!(stage.play_tail.is_none());
    }
    if stage.parent == Some(Parent::Run)
        && let Some(parent) = record.get("later")
        && let Some(task) = super::later::run_parent(&mut g, source, parent)
    {
        stack.push(task);
    }
    let mut ordering = Vec::new();
    for tail in stage.remaining.iter().rev() {
        let uid = lookup(&tail.source);
        let subject = tail.subject.as_deref().map(lookup);
        let body = match (tail.trigger, tail.ability) {
            (Some(event), None) => Body::Trigger(event),
            (None, Some(slot)) => Body::Ability(slot),
            _ => panic!("unbound instruction"),
        };
        let pending = remaining(&body.effects(&g, uid, subject), tail.completed);
        let card = g.piece(uid).unwrap();
        assert!(
            card.rezzed
                || (card.faceup && g.rig.iter().any(|p| p.uid == uid))
                || g.corp.scored.iter().any(|p| p.uid == uid)
                || (tail.detached && g.corp.discard.iter().any(|p| p.uid == uid))
                || g.runner.identity.uid == uid
                || (stage.finish && g.runner.resolving.iter().any(|p| p.uid == uid))
        );
        if stage.remaining.len() > 1 {
            assert!(tail.trigger.is_some());
            assert_eq!(tail.completed, 0);
            assert!(uid == g.runner.identity.uid || g.rig.iter().any(|p| p.uid == uid && p.faceup));
            ordering.push(serde_json::from_value(json!({"binding":{"id":0,"split":false},"source":uid,"event":tail.trigger,"target":subject})).unwrap());
            continue;
        }
        stack.extend(pending.into_iter().rev().map(|effect| Task::Apply {
            owner: card.id.card().side,
            source: uid,
            subject,
            event: tail.trigger,
            sibling: None,
            effect,
        }));
    }
    if !ordering.is_empty() {
        ordering.reverse();
        stack.push(Task::RunnerTriggers(ordering));
    }
    if record["hosted"] == true {
        let pending = g
            .runner
            .resolving
            .extract_if(.., |p| p.host == Some(source));
        let n = g.hosted.len();
        g.hosted.extend(pending);
        g.hosted
            .extend(g.corp.resolving.extract_if(.., |p| p.host == Some(source)));
        assert!(g.hosted.len() > n);
    }
    if let Body::Trigger(Event::FirstCorpInstall) = stage.instruction {
        let target = subject.unwrap();
        let server = g
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == target))
            .unwrap();
        g.this_turn.installed_roots.push(server.id.clone());
    }
    if record["breakerUse"] == true {
        let flags = archive.root.get("run").unwrap().get("flags").unwrap();
        let mut run = json!(g.run.as_ref().unwrap());
        let used = archive
            .runtime
            .pieces
            .iter()
            .filter(|p| flags.get(&format!("breaker:{}", p.uid)).is_some())
            .map(|p| lookup(p.uid))
            .collect::<Vec<_>>();
        assert!(!used.is_empty());
        run["used_breakers"] = json!(used);
        g.run = Some(serde_json::from_value(run).unwrap());
    }
    let selected_set = || {
        let facts = &archive.runtime.resolution;
        // An active caller and its picker may share an anchored array.
        let set = facts.resolve(facts.selection.get("set").unwrap()).unwrap();
        set.get("$array")
            .unwrap_or(set)
            .as_array()
            .unwrap()
            .iter()
            .map(|card| super::continuations::physical_copy(&archive, facts.resolve(card).unwrap()))
            .collect::<Vec<_>>()
    };
    if let Body::ReserveProgram = stage.instruction {
        let [Effect::Runner(cards::RunnerEffect::ReserveToProgram(discount))] = def.play else {
            panic!("expected a program reserve")
        };
        for uid in selected_set() {
            assert!(g.runner.resolving.iter().any(|p| p.uid == uid && p.faceup));
            g.runner_state.reserved.push((source, uid));
        }
        g.runner_state.offer_install_discount(*discount);
    }
    if let Body::BreakFee(total) = stage.instruction {
        let frame = &archive.runtime.resolution.active[0];
        let breaker =
            super::continuations::physical_copy(&archive, frame.progress.get("p").unwrap());
        let n = frame
            .progress
            .get("indices")
            .unwrap()
            .to_json()
            .as_array()
            .unwrap()
            .len();
        assert_eq!(usize::from(total) % n, 0);
        let run = g.run.as_mut().unwrap();
        assert_eq!(run.subs.iter().filter(|row| row.broken).count(), n);
        run.fixture_effects().grip_fee =
            Some((source, u8::try_from(usize::from(total) / n).unwrap()));
        stack.push(Task::ReportBreak {
            source: breaker,
            resolution: None,
            broken: std::num::NonZeroUsize::new(n).unwrap(),
            printed: n,
        });
    }
    let mut staged =
        if let Body::TrashedStack = stage.instruction {
            let [Effect::TrashStackAndInstall { count, discount }] = def.play else {
                panic!("expected a stack trash")
            };
            let candidates = selected_set();
            assert!(candidates.len() <= usize::from(*count));
            assert!(
                candidates
                    .iter()
                    .all(|&uid| g.runner.discard.iter().any(|p| p.uid == uid))
            );
            stack.push(Task::InstallFromTrash {
                source,
                candidates,
                discount: *discount,
            });
            g.phase = Phase::Response;
            g.passed = true;
            let mut staged = pending(g, seed, stack);
            staged.apply(Action::Continue).unwrap();
            staged
        } else if let Body::Install(ref question) = stage.instruction {
            question.resume(pending(g, seed, stack), source, subject)
        } else if let Body::ScheduledIce { rez, server } = &stage.instruction {
            use cards::CorpEffect::{DerezScheduledIce, LeaseAttackedIce, RezAttackedIce};
            use trace7_rules::Side::Corp;
            // A delayed derez is already registered when the agenda counter
            // leaves. Restore the public server declaration, even if the ice
            // to select at turn end differs from the ice originally rezzed.
            let printed = Body::Trigger(Event::RunStarted).effects(&g, source, None);
            let [Effect::Corp(LeaseAttackedIce(count))] = printed.as_slice() else {
                panic!("expected a printed temporary rez")
            };
            let agenda = g.corp.scored.iter().find(|p| p.uid == source).unwrap();
            assert_eq!(agenda.agenda, 0);
            let declaration = trace7_rules::Source::from(agenda);
            g.deferred_derezzes.push(serde_json::from_value(json!({
            "source": declaration, "target":{"Ice":{"site":server,"count":count}}, "scope":null
        })).unwrap());
            assert!(stack.is_empty());
            assert!(g.selected.is_empty());
            let effect = if *rez {
                assert_eq!(g.run.as_ref().unwrap().server, *server);
                RezAttackedIce(*count)
            } else {
                DerezScheduledIce(*count)
            };
            g.phase = Phase::Response;
            g.ask(Corp, Corp, source, Effect::Corp(effect)).unwrap();
            // Import the legacy declaration through the checkpoint reader.
            // The rez schedules it. The derez binds it to this question.
            pending(g, seed, stack)
        } else if let Body::Run(question) = &stage.instruction {
            question.resume(g, seed, stack, source, &archive)
        } else {
            let mut effects = if matches!(stage.instruction, Body::AfterRowDraw) {
                let printed =
                    super::standalone::instruction(archive.root, &stage.source, id.name());
                let cards::Subroutine::Resolve(effects) = def.ice.unwrap().subs[printed] else {
                    panic!("missing two-part instruction")
                };
                let [
                    Effect::DrawFor(..)
                    | Effect::Corp(cards::CorpEffect::Orders(cards::Orders::ChooseAmount)),
                    suffix,
                ] = effects
                else {
                    panic!("expected a draw followed by a selection")
                };
                vec![*suffix]
            } else {
                stage.instruction.effects(&g, source, subject)
            };
            if let Body::Trigger(event) = stage.instruction
                && let Some(site) = archive
                    .runtime
                    .pieces
                    .iter()
                    .find(|piece| piece.uid == stage.source)
                    .and_then(|piece| piece.server)
                    .and_then(cards::selection::Site::from_id)
            {
                // A trashed copy keeps its previous site even when the remote
                // no longer exists. Never substitute the current run server.
                for trigger in def.triggers.iter().filter(|t| t.on == event) {
                    if let Some(effect) = trigger.at_site(site) {
                        assert!(effects.is_empty(), "ambiguous site trigger");
                        effects.push(effect);
                    }
                }
            }
            let suffix = remaining(&effects, stage.completed);
            let event = match stage.instruction {
                Body::Trigger(e) => Some(e),
                _ => None,
            };
            stack.extend(suffix.into_iter().rev().map(|effect| Task::Apply {
                owner,
                source,
                subject,
                event,
                sibling: None,
                effect,
            }));
            g.manual_windows = [true; 2];
            g.phase = Phase::Response;
            // An already open paid response expires on a second consecutive
            // pass. A synthetic advance must not close the window it restores.
            let responding = archive
                .root
                .get("flags")
                .and_then(|f| f.get("hqWindow"))
                .and_then(trace7_archive::Node::as_i64)
                == Some(1);
            g.passed = !responding;
            if responding {
                g.side = g.active.other();
            }
            let mut staged = pending(g, seed, stack);
            staged.apply(Action::Continue).unwrap();
            staged
        };
    if matches!(stage.parent, Some(Parent::Response)) {
        // Terminal operations must finish their play and discard before
        // closing the action phase, including when the install is declined.
        assert!(stage.finish);
        staged.prompt.as_mut().unwrap().resume = Phase::Response;
    }
    for prior in stage.prior {
        assert!(staged.actions().contains(&prior), "invalid earlier choice");
        staged.apply(prior).unwrap();
    }
    if let Some(copy) = stage.previous_pick {
        staged
            .apply(Action::Runner(trace7_rules::runner::Choice::Pick(lookup(
                &copy,
            ))))
            .unwrap();
    }
    if let Some(copy) = stage.selected {
        staged.apply(Action::Select(lookup(&copy))).unwrap();
    }
    if let Some(parent @ (Parent::Run | Parent::Access | Parent::StartWindow)) = stage.parent {
        let (resume, priority) = if parent != Parent::StartWindow {
            staged.run.as_ref().expect("missing parent run");
            (Phase::Run, trace7_rules::Side::Runner)
        } else {
            (Phase::Start, staged.active)
        };
        // A synthetic continue used to open the question is not a pass
        // from either player in the restored window.
        staged.passed = false;
        if let Some(prompt) = &mut staged.prompt {
            prompt.resume = resume;
            let mut snapshot = json!(prompt);
            snapshot["priority"] = json!(priority);
            *prompt = serde_json::from_value(snapshot).unwrap();
        } else {
            assert!(staged.runner_pending.is_some());
            let mut state = json!(staged.runner_state);
            state["return_to"] = json!([resume, priority]);
            staged.runner_state = serde_json::from_value(state).unwrap();
        }
    }
    staged.generation = 0;
    let mut game = ManualMatch::opened(staged);
    game.set_priority([false; 2], false, false);
    if matches!(stage.instruction, Body::Run(_)) {
        let funding = archive.root.get("manualFunding").unwrap();
        game.set_manual_funding(
            ["corp", "runner"].map(|seat| funding.get(seat).unwrap().as_bool().unwrap()),
        );
    }
    game.set_smart(record["movement"] == true, [true; 2]);
    game
}

/// These interrupted breaches have consumed exactly one physical copy.
/// Its original zone is in the frozen visit, even if the card has since
/// moved to Archives or the score area.
pub(super) fn single_visit(cp: &Checkpoint<'_>, accessed: Uid) -> Value {
    use trace7_archive::resolution::Owner;
    #[derive(serde::Serialize)]
    enum Area {
        Root,
        Hand,
        Deck,
        Discard,
    }

    let access = cp
        .runtime
        .resolution
        .active
        .iter()
        .rev()
        .find(|f| matches!(f.owner, Owner::Mechanic("access" | "access-card")))
        .expect("interrupted access");
    let subject = access.progress.get("p").unwrap();
    assert_eq!(super::continuations::physical_copy(cp, subject), accessed);
    let step = access.progress.get("step").unwrap();
    let visited = step.get("breach").unwrap().get("visited").unwrap();
    let [only] = visited.get("$set").unwrap().as_array().unwrap() else {
        panic!("expected one frozen visit")
    };
    let (uid, zone) = only.as_str().unwrap().rsplit_once(':').unwrap();
    let copy = cp.runtime.pieces.iter().nth(accessed as usize).unwrap();
    assert_eq!(uid, copy.uid);
    let area = match zone {
        "installed" => Area::Root,
        "hand" => Area::Hand,
        "deck" => Area::Deck,
        "discard" => Area::Discard,
        _ => panic!("unexpected access zone {zone}"),
    };
    json!([(accessed, area)])
}

/// Restore a direct access which the source fixture opened outside a
/// run. Resolve the archived zone and physical copy, even in Archives.
/// The active trigger now owes exactly the remainder of that one access.
pub(super) fn direct_access(g: &mut Game, uid: Uid, zone: &str) {
    let site = match zone {
        "hand" => {
            assert!(g.corp.hand.iter().any(|p| p.uid == uid));
            "hq"
        }
        "deck" => {
            assert!(g.corp.deck.iter().any(|p| p.uid == uid));
            "rd"
        }
        "discard" => {
            assert!(g.corp.discard.iter().any(|p| p.uid == uid));
            "archives"
        }
        "installed" => {
            &g.servers
                .iter()
                .find(|s| s.root.iter().any(|p| p.uid == uid))
                .unwrap()
                .id
        }
        other => panic!("unsupported access zone {other}"),
    };
    assert!(g.run.is_none());
    let mut setup = g.clone();
    run::start(&mut setup, site, None, Run::ANY).unwrap();
    let mut r = setup.run.unwrap();
    r.phase = Window::Access;
    r.breach.single_access = true;
    r.breach.index = 1;
    r.breach.total = 1;
    r.breach.access = Some(uid);
    r.ice = None;
    r.position = 0;
    let mut image = json!(r);
    image["interrupted"] = json!({
        "phase": Phase::Action,
        "side": g.active,
        "passed": false,
        "pending": 0,
        "skip_root": zone != "installed",
    });
    g.run = Some(serde_json::from_value(image).unwrap());
}

#[derive(Debug, PartialEq)]
pub(super) enum Address<'a> {
    Printed(&'a str, i64),
    Granted(trace7_rules::PrintId),
    Extra(trace7_rules::PrintId),
    Borrowed(cards::ice::Template),
}

/// Materialize just the recorded run context, without performing a click,
/// resolving a start reaction or charging a toll a second time.
pub(super) fn restore_run(
    g: &mut Game,
    seed: &str,
    route: &Value,
    printed: &[Address<'_>],
    lookup: impl Fn(&str) -> Uid,
) {
    let site = route["run"][0].as_str().unwrap();
    let mut setup = g.clone();
    // An access may already have removed the last card in a remote.
    // A detached server allows the original run to exist until its
    // remaining steal or trash reactions finish. Never revive it in g.
    if setup.server(site).is_none() {
        assert_eq!(route["phase"], "breach");
        assert!(site.starts_with("remote"));
        setup.servers.push(trace7_rules::Server {
            id: site.into(),
            ice: vec![],
            root: vec![],
        });
    }
    run::start(&mut setup, site, None, Run::ANY).unwrap();
    let mut r = setup.run.take().unwrap();
    r.position = route["run"][1].as_u64().unwrap() as usize;
    r.credits = route["run"][2].as_i64().unwrap().try_into().unwrap();
    r.ice = route["ice"].as_str().map(&lookup);
    r.source = route["source"].as_str().map(&lookup);
    let phase = match route["phase"].as_str().unwrap() {
        "initiation" => Window::Initiation,
        "approach-ice" => Window::ApproachIce,
        "approach-server" => Window::ApproachServer,
        "movement" => Window::Movement,
        "success" => Window::Success,
        "breach" => Window::Breach,
        "encounter-ice" => Window::EncounterIce,
        "run-end" => Window::RunEnd,
        phase => panic!("unsupported run {phase}"),
    };
    let rows: Vec<(bool, bool)> = serde_json::from_value(route["rows"].clone()).unwrap();
    assert_eq!(rows.len(), printed.len());
    if !rows.is_empty() {
        // Construct the native row identities in a detached encounter.
        // Keep only the rows. The saved state already includes on-encounter effects.
        let mut sandbox = g.clone();
        // A paid trash may already have taken the encountered card off
        // the server. Generate its row identities on the detached board
        // only. The actual discard and unrezzed state stay untouched.
        if let Some(index) = sandbox
            .corp
            .discard
            .iter()
            .position(|p| Some(p.uid) == r.ice)
        {
            let mut card = sandbox.corp.discard.remove(index);
            assert_eq!(card.id.card().kind, trace7_rules::Kind::Ice);
            card.rezzed = true;
            sandbox
                .server_mut(site)
                .unwrap()
                .ice
                .insert(r.position - 1, card);
        }
        // A granted row retains its caller even if the grant was made
        // at an earlier ice. Keep the run encounter counter with its rows.
        let mut state = json!(r);
        state["encounter_index"] = json!(1);
        state["encounters"] = json!(1);
        if let Some(grants) = route.get("grants") {
            state["grants"] = grants.clone();
        }
        r = serde_json::from_value(state).unwrap();
        let mut approach = r.clone();
        approach.fixture_effects().encounters = 0;
        approach.phase = Window::ApproachIce;
        sandbox.run = Some(approach);
        sandbox.phase = Phase::Run;
        sandbox.passed = true;
        run::apply(&mut sandbox, Action::Continue).unwrap();
        let ice = sandbox.piece(r.ice.unwrap()).unwrap();
        let layout = run::live_subroutines(&sandbox, ice)
            .map(|row| match row.label {
                cards::ice::RowLabel::Printed(n) => Address::Printed(ice.id.name(), n as i64 + 1),
                cards::ice::RowLabel::Borrowed(template) => Address::Borrowed(template),
                cards::ice::RowLabel::GrantedBy(by, _) => Address::Granted(by),
                cards::ice::RowLabel::NamedGrant(_) | cards::ice::RowLabel::Granted(_) => {
                    Address::Extra(ice.id)
                }
                other => panic!("unsupported row {other:?}"),
            })
            .collect::<Vec<_>>();
        assert_eq!(layout, printed, "printed instruction identity");
        // Reserve all identities allocated in the detached encounter
        // before a nested encounter can allocate any more.
        let fresh = serde_json::to_value(&sandbox).unwrap();
        let mut image = serde_json::to_value(&*g).unwrap();
        if let Some(allocated) = fresh.get("next_row") {
            image["next_row"] = allocated.clone();
        }
        let mut restored: Game = serde_json::from_value(image).unwrap();
        restored.bind(seed, [&g.formats[0], &g.formats[1]]).unwrap();
        *g = restored;
        let mut generated = sandbox.run.expect("encounter lost");
        assert_eq!(generated.ice, r.ice);
        assert_eq!(generated.subs.len(), rows.len(), "encounter layout");
        r.subs = std::mem::take(&mut generated.subs);
        for (row, (broken, fired)) in r.subs.iter_mut().zip(rows) {
            row.broken = broken;
            row.fired = fired;
        }
    }
    r.phase = phase;
    if route["combined"] == true {
        assert_eq!(phase, Window::Movement);
        let mut image = json!(r);
        image["manual"] = json!(false);
        r = serde_json::from_value(image).unwrap();
    }
    r.successful = route["successful"]
        .as_bool()
        .unwrap_or(matches!(phase, Window::Success | Window::Breach));
    r.fixture_effects().stolen = route["stolen"].as_u64().unwrap_or(0) > 0;
    g.run = Some(r);
}

#[test]
fn credit_reactions_resume_at_the_exact_operation_instruction() {
    super::verify_group(include_str!("credit-reaction.json"), 5);
}

#[test]
fn filtered_draw_restores_the_caller_and_every_remaining_consequence() {
    super::verify_group(include_str!("filtered-draw.json"), 6);
}

#[test]
fn costs_stay_paid_on_fresh_copy_selection_and_restored_follow_up_questions() {
    super::verify_group(include_str!("committed-picks.json"), 10);
}

#[test]
fn partial_instructions_retain_paid_effects_targets_and_deferred_triggers() {
    super::verify_group(include_str!("partial-instructions.json"), 12);
}

/// These parents are constructed after the fixture has been bound. Open
/// the breach with its current reduction, including zero. Omitting the
/// snapshot would construct a pre-migration window only on the hot path.
pub(super) fn open_breach(run: &mut serde_json::Value) {
    run["active_breach"] =
        serde_json::json!({"penalty":run["access_penalty"].as_u64().unwrap_or(0)});
}
