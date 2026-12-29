//! A card pick is interpreted in the position which offers it. The verb
//! on a button, the order of siblings and the result of resolving it are
//! never inputs. In particular, a trash that pays instead of forfeiting
//! an agenda is a trash even when both choices share one prompt.
use crate::{Action, Effect, Game, Phase, Side, Uid, corp_extra, run, runner};
use trace7_cards::{
    CorpEffect, Orders, Selection,
    selection::{Aside, Inspection, Instead, RunInstruction, RunnerPile, Sift},
};

// Existing printed specifications still use static keys. One vocabulary
// covers that input, the observation protocol and the serialized choice.
macro_rules! purposes {
    ($($name:ident => $key:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
        pub enum PickPurpose {
            $(#[serde(rename=$key)] $name),+
        }
        impl PickPurpose {
            pub const fn key(self) -> &'static str {
                match self { $(Self::$name => $key),+ }
            }
        }
        fn declared(key:&str) -> Option<PickPurpose> {
            match key { $($key => Some(PickPurpose::$name),)+ _ => None }
        }
    }
}

purposes! {
    Access => "access",
    Advance => "advance",
    Derez => "derez",
    Discard => "discard",
    Draw => "draw",
    Forfeit => "forfeit",
    Host => "host",
    HostOnIce => "hostOnIce",
    Install => "install",
    MarkIce => "markIce",
    MoveUpgrade => "moveUpgrade",
    Order => "order",
    PlayOperation => "playOperation",
    Purge => "purge",
    PreventDamage => "preventDamage",
    Recover => "recover",
    RecoverAgenda => "recoverAgenda",
    Recycle => "recycle",
    RemoveAdvancement => "removeAdvancement",
    RemoveTags => "removeTags",
    Replace => "replace",
    ReturnToDeck => "returnToDeck",
    Trash => "trash",
}

use PickPurpose::*;

impl Game {
    pub fn selection_purpose(&self, action: &Action) -> Option<PickPurpose> {
        use runner::Choice as R;
        Some(match action {
            Action::Discard(_) => Discard,
            Action::Select(uid) => return self.select_purpose(*uid),
            Action::Runner(R::Pick(_)) => return self.runner_pick(),
            Action::Runner(R::Trash(_)) => Trash,
            Action::Runner(R::Replace(_)) => Replace,
            Action::Runner(R::Host(uid)) => {
                if self.piece(*uid)?.id.card().side == Side::Corp {
                    HostOnIce
                } else {
                    Host
                }
            }
            Action::Runner(R::Reveal(_))
                if matches!(
                    self.runner_pending,
                    Some(runner::Pending::Stack {
                        search: trace7_cards::selection::StackChoice::Resource(_),
                        ..
                    })
                ) =>
            {
                Recover
            }
            Action::Runner(R::Resource(crate::resource::Choice::Card(_))) => {
                use crate::resource::Question as Q;
                let runner::Pending::Resource(p) = self.runner_pending.as_ref()? else {
                    return None;
                };
                match p.question {
                    Q::Install => Install,
                    Q::Recover { .. } => ReturnToDeck,
                    Q::Exchange | Q::Sabotage { .. } | Q::Reveal(_) => Trash,
                }
            }
            Action::Encounter(run::Choice::Root(_) | run::Choice::Archives(_)) => Access,
            Action::Encounter(run::Choice::InstallIce(_)) => Install,
            _ => return None,
        })
    }

    fn runner_pick(&self) -> Option<PickPurpose> {
        use runner::{Pending as P, ProgramPrompt, protect::Step};
        Some(match self.runner_pending.as_ref()? {
            P::BoardTarget { source, paid } => {
                return declared(
                    runner::targets::pending_rule(self, *source, *paid)?
                        .action
                        .purpose(),
                );
            }
            P::TradeRig { source } => return declared(self.trade(*source)?.purpose),
            P::Protection(offer) if matches!(offer.step, Step::TrashFromGrip(_)) => Trash,
            P::InterfaceCost(_)
            | P::Temporary {
                prompt: ProgramPrompt::Used,
                ..
            }
            | P::TrashGrip { .. }
            | P::TradeProgram { .. }
            | P::RecycleInstalled { .. }
            | P::TrashInstalled { .. } => Trash,
            P::SelectForStorage { .. } => Host,
            P::InstallHeld { .. }
            | P::HostFromPile { area: Some(_), .. }
            | P::InstallOtherProgram { .. }
            | P::Grip { .. }
            | P::ChooseSetAside { .. }
            | P::Discount { .. }
            | P::Temporary { .. }
            | P::HeapProgram { .. }
            | P::HeapBatch { .. }
            | P::StackInstall { .. }
            | P::Stack { .. } => Install,
            P::MarkIce { .. } => MarkIce,
            _ => return None,
        })
    }

    fn select_purpose(&self, uid: Uid) -> Option<PickPurpose> {
        if let Some(batch) = &self.prevention
            && self.funding.is_none()
        {
            return if batch.choosing_trash
                || batch.selection.is_some()
                || matches!(
                    batch.inspection,
                    Some(crate::prevention::Inspection::Choose)
                ) {
                Some(Trash)
            } else {
                batch.selection_cost(self, uid).map(|_| PreventDamage)
            };
        }
        if self.phase == Phase::Replace {
            return Some(Replace);
        }
        let effect = self
            .prompt
            .map(|q| q.effect)
            .or_else(|| self.start_question().map(|q| q.instruction()));
        Some(match effect {
            Some(Effect::RezPayment(_)) => {
                return self
                    .additional_payment(self.prompt?.source, &Action::Select(uid))
                    .ok()?
                    .pick_purpose();
            }
            Some(Effect::Forfeit(_)) => Forfeit,
            Some(Effect::DiscardExcessGrip) => Discard,
            Some(Effect::BottomBeforeDraw(_) | Effect::BottomBeforeSharedDraw(_)) => ReturnToDeck,
            Some(Effect::TrashThenOrderStack(_)) => Trash,
            Some(Effect::ChooseReplacement | Effect::Order(_)) => Order,
            Some(Effect::ToGrip(trace7_cards::selection::ToGrip::Heap { .. })) => Recover,
            Some(Effect::StackFromGrip(_) | Effect::OrderRd { .. } | Effect::OrderStack(_)) => {
                Order
            }
            Some(Effect::Aside(Aside::Pick)) => Access,
            Some(
                Effect::Aside(Aside::Grip)
                | Effect::TrashAsCost(_)
                | Effect::TrashProgramOrHardware
                | Effect::TrashProtectingIce(_)
                | Effect::Interrupt(_),
            ) => Trash,
            Some(Effect::ChooseHost(_)) => HostOnIce,
            Some(Effect::AdvancePrevious(_)) => Advance,
            Some(Effect::Inspect(step)) => match step {
                Inspection::AdvanceThenName { .. } | Inspection::PlacePaid(_) => Advance,
                _ => {
                    return declared(crate::effects::inspect::hand_pick(self, step, uid)?.purpose?);
                }
            },
            Some(Effect::SiftRd { step, .. }) => match step {
                Sift::Trash => Trash,
                Sift::Recover(_) => Recover,
                Sift::Arrange { .. } => Order,
            },
            Some(Effect::RunInstruction(rule)) => match rule {
                RunInstruction::DerezProtector | RunInstruction::DerezUpTo(_) => Derez,
                RunInstruction::TrashMatchingIce(_) | RunInstruction::PayWithRig { .. } => Trash,
                RunInstruction::InstallFacedown(_) => Install,
                _ => return None,
            },
            Some(Effect::ReplaceBreach(rule)) => match rule {
                Instead::TrashTopRd(_) => Trash,
                Instead::HeapProgram => Install,
                Instead::OrderHand => Order,
                Instead::RemoveAdvancement { .. } => RemoveAdvancement,
                _ => return None,
            },
            Some(Effect::RunnerPile(rule)) => return self.pile_purpose(rule),
            Some(Effect::Corp(e)) => return self.corp_pick(uid, e),
            Some(_) => return None,
            None => match self.run.as_ref()?.phase {
                run::Window::OtherRoot => Access,
                run::Window::Install => Install,
                run::Window::CostCards | run::Window::SelectTrash | run::Window::GripCost => Trash,
                run::Window::Pick(pick) => return declared(pick.pick_purpose()?),
                _ => return None,
            },
        })
    }

    pub fn pile_purpose(&self, rule: RunnerPile) -> Option<PickPurpose> {
        use RunnerPile as P;
        Some(match rule {
            P::InstallProgramFree(_) | P::ReserveProgram(_) | P::ReserveInstall { .. } => Install,
            P::Storage(step) => {
                return declared(self.storage_choice(self.prompt?.source, step)?.purpose);
            }
            P::MoveCards { movement, .. } => {
                return declared(movement.purpose().unwrap_or("trash"));
            }
            P::OrderPrefix { .. } => Order,
            P::Trade => return declared(self.trade(self.prompt?.source)?.purpose),
            P::Look(_) | P::BottomProgram | P::BottomDrawn { .. } => ReturnToDeck,
            P::RecoverOne | P::RecoverFaction => Recover,
            P::RecycleDifferent(_)
            | P::ReserveRecycle { .. }
            | P::Recycle(_)
            | P::RecycleTrash(_)
            | P::ShuffleHeld(_)
            | P::ShuffleFromGrip => Recycle,
            P::DerezIce | P::DerezMany(_) | P::CorpDerez => Derez,
            P::InstallFacedown => Install,
            P::StoreGrip(_) | P::HostOnResource => Host,
            P::AccessRoot => Access,
            P::AdvanceRemote { .. } => Advance,
            P::TrashArchivedCopy | P::TrashPassedIce => Trash,
            P::TrashPrefix(_)
            | P::TrashConnection
            | P::TrashAsCost(_)
            | P::ChallengeIce { .. }
            | P::TrashCorp(_)
            | P::TrashForPrice(_)
            | P::TrashNewIce
            | P::TrashOne
            | P::TrashGrip(_)
            | P::TrashBeforeRun(_)
            | P::RunToll(_)
            | P::TrashToWeakenIce(_) => Trash,
            // These select a source, reveal, change visibility or make
            // another choice outside the public pick vocabulary.
            P::RetrieveHosted(_)
            | P::ReturnHostedHq { .. }
            | P::CorpRez
            | P::ReturnInstalled(_)
            | P::ReturnUnrezzed(_)
            | P::ExposeOptional
            | P::OmitStartingCard
            | P::CreateEvents
            | P::ReplayEvent { .. }
            | P::ExtraEvent
            | P::SwapStolen(_)
            | P::PlayHeld
            | P::TakeHeld
            | P::ExpiringInstall
            | P::TakeProgram(_)
            | P::SwapUnrezzedIce
            | P::AgendaOrPeek(_)
            | P::RevealSubtype(_)
            | P::OfferHeapPair
            | P::RemoveFromPair(_)
            | P::VirusOnEmpty(_)
            | P::VirusOnCorp
            | P::VirusOnGains(_)
            | P::AddPrimarySubtypes
            | P::ExposeRemote
            | P::BlockRemoteRez
            | P::WatchRez
            | P::ForceRez
            | P::Expose
            | P::ExposeRoot
            | P::ExposeIce
            | P::PredictExposure { .. }
            | P::ExposeMany(_) => return None,
        })
    }

    fn corp_pick(&self, uid: Uid, e: CorpEffect) -> Option<PickPurpose> {
        use CorpEffect as C;
        use Orders as O;
        use Selection as S;
        use trace7_cards::orders::Search;
        let source = || {
            self.prompt
                .map(|p| p.source)
                .or_else(|| self.start_question().map(|q| q.source))
        };
        Some(match e {
            C::ForfeitCost => match self.play_payment(source()?, uid)?.0 {
                trace7_cards::payment::Payment::Forfeit(_) => Forfeit,
                trace7_cards::payment::Payment::Substitute => Trash,
                _ => return None,
            },
            C::Build(_)
            | C::InstallAtSubject(_)
            | C::Orders(O::Recover(_) | O::InstallPair { .. })
            | C::SelectCards(S::InstallInOtherRemote(_)) => Install,
            C::Orders(O::PlayOrInstallAtThreat(_)) => {
                if self.piece(uid)?.id.card().kind == crate::Kind::Operation {
                    PlayOperation
                } else {
                    Install
                }
            }
            C::InstallIceAnywhere
            | C::BuildRemote { .. }
            | C::Orders(O::InstallFrom(_) | O::InstallSeveral { .. }) => Install,
            C::Orders(O::Arrange(_)) => Order,
            C::Orders(O::ChooseUpgrade) => MoveUpgrade,
            C::Orders(O::PlayTopOperations(_) | O::PlayOperations { .. })
            | C::SelectCards(S::ArchiveOperation) => PlayOperation,
            C::Orders(O::DerezOrPublicity(_)) | C::SelectCards(S::DerezCopies(_)) => Derez,
            C::Orders(O::TrashIceForInstall | O::TrashVirus) => Trash,
            C::Orders(O::ClearViruses) => Purge,
            C::Orders(O::PlayNonterminal) | C::SelectCards(S::GrantedPlay | S::PaidTransaction) => {
                PlayOperation
            }
            C::DerezScheduledIce(_)
            | C::Orders(O::DerezWithSource)
            | C::SelectCards(S::DerezToBoost { .. }) => Derez,
            C::TrashForEncounter(_)
            | C::AlternateTrash { .. }
            | C::TrashResourceOrLose(_)
            | C::OptionalTrashResource
            | C::OptionalTrashTrojan
            | C::TrashFromHand
            | C::DiscardAny
            | C::TrashResources { .. }
            | C::TrashPrograms(_)
            | C::TrashRig { .. }
            | C::Orders(
                O::TrashInstalled(_)
                | O::ProtectPrinted
                | O::TrashIceForSlot
                | O::TrashGripToBreak
                | O::OfferHqForResource
                | O::ChooseTrashResource,
            )
            | C::SelectCards(
                S::TrashProgramToExit | S::FilterRd(_) | S::TrashFromHq | S::TrashRevealedGrip,
            ) => Trash,
            C::SelectCards(S::TrashOrReveal) => {
                return self.corp.hand.iter().any(|q| q.uid == uid).then_some(Trash);
            }
            C::SelectCards(S::Transfer { from, .. }) => {
                if from.is_some() {
                    Advance
                } else {
                    RemoveAdvancement
                }
            }
            C::SelectCards(S::Installed { .. }) => {
                let t = corp_extra::selection::target(self, source()?)?;
                if matches!(
                    t.destination,
                    trace7_cards::selection::Destination::MatchTrashCost
                ) {
                    Trash
                } else {
                    return declared(t.purpose);
                }
            }
            C::SelectCards(
                S::PutOnTop
                | S::TopOfDeck
                | S::BottomHq
                | S::BottomDrawn
                | S::ReturnTop
                | S::BottomUsedBreaker
                | S::OrderTop(_),
            ) => ReturnToDeck,
            C::SelectCards(S::RecycleAgendaForPoints) => Recycle,
            C::SelectCards(S::ForfeitForRez { .. }) => Forfeit,
            C::Batch(batch) => {
                use trace7_cards::orders::Batch as B;
                if let Some(key) = self.batch_terms(batch).purpose {
                    return declared(key);
                }
                match batch {
                    B::RunnerTrashKind { .. }
                    | B::TrashHq { .. }
                    | B::TrashExceptProgram(_)
                    | B::PartitionRd(_) => Trash,
                    B::DiscardHq(_) => Discard,
                    B::Derez => Derez,
                    B::OrderTop(_) => Order,
                    B::TopStaged | B::BottomHq => ReturnToDeck,
                    B::ShuffleHand { .. } | B::ShuffleRig(_) | B::RecycleAgendas(_) => Recycle,
                    B::RecoverFromArchives(_) | B::RecoverFacedown(_) => Recover,
                    _ => return None,
                }
            }
            C::ShuffleUpToFromHand(_)
            | C::Recycle(_)
            | C::RecycleIfChosen(_)
            | C::ShuffleFromHand(_)
            | C::Orders(O::ShuffleOneFromHq | O::ShuffleHandPick)
            | C::SelectCards(S::RecycleAgendas { .. }) => Recycle,
            C::Orders(O::PlaceAnywhere(_) | O::OptionalPlaceAnywhere(_)) => Advance,
            C::AdvanceTimes { .. }
            | C::Orders(O::MoveAllAdvancements | O::PlaceIndividually(_) | O::AdvanceFreshIce)
            | C::SelectCards(S::ChooseTransferDestination | S::OfferPaidRootAdvancement(_)) => {
                Advance
            }
            C::OptionalAdvance { .. }
            | C::OptionalPaidAdvance(_)
            | C::MatchAdvancementOnOtherIce
            | C::AdvanceIce(_)
            | C::Orders(
                O::AdvanceThenAccess { .. }
                | O::AdvanceLocal
                | O::BuyAdvancement(_)
                | O::Place(_)
                | O::PlaceOn { .. }
                | O::Distribute(_),
            )
            | C::SelectCards(
                S::OfferAdvancement
                | S::AdvanceRoot
                | S::AdvanceProtectingIce
                | S::OfferFirstAdvancement
                | S::AwardAdvancement { .. },
            ) => Advance,
            C::OptionalRecover
            | C::ToHq(
                Search::FromArchives
                | Search::OptionalArchives
                | Search::Recover
                | Search::RevealAgenda
                | Search::AgendaOrOperation(_),
            ) => Recover,
            C::ResolveDividend(benefit) => return declared(benefit.pick_purpose()?),
            C::SelectCards(step) => return declared(corp_extra::selection::pick_purpose(step)?),
            _ => return None,
        })
    }
}
