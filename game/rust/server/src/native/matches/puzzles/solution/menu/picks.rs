//! Input-only spellings from older portable scripts. These predicates are
//! applied to one live candidate. Its source, target, price, location and
//! uniqueness must still be checked by the ordinary menu resolver.
use trace7_live::manual::{
    Action, Game, RunnerChoice, RunnerPending,
    cards::{
        CorpEffect as C, Effect as E, Orders as O, Selection as S, orders::Search,
        selection::RunnerPile as P,
    },
    observation::Offer,
};

/// These pickers originally omitted even the site supplied by the effect.
/// An explicit destination, including a new remote, must still match.
pub(super) fn omitted_install_site(g: &Game, a: &Action) -> bool {
    matches!(a, Action::Select(_))
        && matches!(
            g.prompt.map(|q| q.effect),
            Some(E::Corp(
                C::InstallAtSubject(_)
                    | C::BuildRemote { .. }
                    | C::Orders(O::InstallFrom(_) | O::InstallSeveral { .. })
            ))
        )
}

// The former recorder wrote Install for all branches of these choices.
pub(super) fn legacy_install(g: &Game, a: &Action, current: Option<&str>) -> bool {
    match (a, current) {
        (Action::Select(_), Some("playOperation")) => matches!(
            g.prompt.map(|q| q.effect),
            Some(E::Corp(C::Orders(O::PlayOrInstallAtThreat(_))))
        ),
        (Action::Runner(RunnerChoice::Pick(_)), Some("trash")) => {
            matches!(g.runner_pending, Some(RunnerPending::Temporary { .. }))
        }
        _ => false,
    }
}

pub(super) fn legacy_select(
    g: &Game,
    a: &Action,
    o: &Offer,
    saved: Option<&str>,
    current: Option<&str>,
) -> bool {
    // Some older selectors recorded an observation refinement (e.g.
    // shuffleHQ). It must still be the refinement on this exact offer.
    if matches!(a, Action::Select(_) | Action::Runner(RunnerChoice::Pick(_)))
        && saved.is_some()
        && saved == o.pick_purpose.map(|purpose| purpose.key())
    {
        return true;
    }
    match a {
        Action::Runner(RunnerChoice::Resource(_)) => {
            return saved == Some("recover") && current == Some("returnToDeck")
                || saved.is_none() && o.pick_purpose.is_none() && o.deck_position.is_some();
        }
        Action::Runner(RunnerChoice::Pick(_)) => {
            return saved.is_none()
                && (o.pick_purpose.is_none()
                    || matches!(
                        g.runner_pending,
                        Some(RunnerPending::BoardTarget { .. } | RunnerPending::InterfaceCost(_))
                    ));
        }
        Action::Select(_) => {}
        _ => return false,
    }
    let effect = g.prompt.map(|q| q.effect);
    match saved {
        Some("trash") => {
            current.is_none() && matches!(effect, Some(E::Corp(C::SelectCards(S::TrashOrReveal))))
        }
        Some("forfeit") => {
            current == Some("trash") && matches!(effect, Some(E::Corp(C::ForfeitCost)))
        }
        Some("discard") => matches!(
            effect,
            Some(
                E::BottomBeforeDraw(_)
                    | E::BottomBeforeSharedDraw(_)
                    | E::RunnerPile(P::Look(_) | P::BottomProgram)
            )
        ),
        Some("recover") => matches!(
            effect,
            Some(E::RunnerPile(
                P::RecycleDifferent(_) | P::ReserveRecycle { .. }
            ))
        ),
        Some(_) => false,
        None => match effect {
            // Only accept an omitted purpose for instructions on which
            // the former recorder did not supply one. Never treat a
            // missing purpose as a wildcard over the live menu.
            Some(E::Corp(C::Batch(batch))) => g.batch_terms(batch).purpose.is_none(),
            Some(E::Corp(C::Orders(O::OptionalPlaceAnywhere(_) | O::PlaceAnywhere(_)))) => {
                g.placement_offer().purpose.is_none()
            }
            Some(E::RunnerPile(P::MoveCards { movement, .. })) => movement.purpose().is_none(),
            Some(E::Corp(C::SelectCards(S::Installed { .. }))) => {
                o.pick_purpose.is_none()
                    || g.prompt
                        .and_then(|q| g.instruction_text(q.source)?.target())
                        .is_some_and(|t| t.purpose.named().is_none())
            }
            Some(E::Corp(
                C::InstallIceAnywhere
                | C::BuildRemote { .. }
                | C::DerezScheduledIce(_)
                | C::TrashResources { .. }
                | C::TrashRig { .. }
                | C::AdvanceTimes { .. }
                | C::ToHq(Search::RevealAgenda | Search::AgendaOrOperation(_))
                | C::Orders(
                    O::ChooseUpgrade
                    | O::PlayTopOperations(_)
                    | O::PlayOperations { .. }
                    | O::DerezOrPublicity(_)
                    | O::DerezWithSource
                    | O::TrashIceForInstall
                    | O::TrashVirus
                    | O::TrashGripToBreak
                    | O::OfferHqForResource
                    | O::ChooseTrashResource
                    | O::ShuffleOneFromHq
                    | O::ShuffleHandPick
                    | O::AdvanceFreshIce,
                )
                | C::SelectCards(
                    S::ArchiveOperation
                    | S::DerezCopies(_)
                    | S::DerezToBoost { .. }
                    | S::TrashProgramToExit
                    | S::TrashRevealedGrip
                    | S::PutOnTop
                    | S::BottomHq
                    | S::BottomDrawn
                    | S::ReturnTop
                    | S::BottomUsedBreaker
                    | S::OrderTop(_)
                    | S::RecycleAgendaForPoints
                    | S::ForfeitForRez { .. }
                    | S::RecycleAgendas { .. }
                    | S::OfferPaidRootAdvancement(_),
                ),
            )) => true,
            Some(E::RunnerPile(
                P::BottomDrawn { .. }
                | P::RecoverFaction
                | P::Recycle(_)
                | P::RecycleTrash(_)
                | P::ShuffleHeld(_)
                | P::ShuffleFromGrip
                | P::DerezIce
                | P::DerezMany(_)
                | P::CorpDerez
                | P::InstallFacedown
                | P::StoreGrip(_)
                | P::HostOnResource
                | P::AccessRoot
                | P::AdvanceRemote { .. }
                | P::TrashArchivedCopy
                | P::TrashPassedIce,
            )) => true,
            Some(
                E::RezPayment(_)
                | E::DiscardExcessGrip
                | E::TrashThenOrderStack(_)
                | E::ToGrip(_)
                | E::TrashProtectingIce(_)
                | E::Interrupt(_)
                | E::ChooseHost(_)
                | E::RunInstruction(_)
                | E::Aside(trace7_live::manual::cards::selection::Aside::Grip)
                | E::ReplaceBreach(
                    trace7_live::manual::cards::selection::Instead::RemoveAdvancement { .. },
                ),
            ) => true,
            None => !o.trigger && (g.prevention.is_some() || g.start_question().is_some()),
            Some(E::Corp(C::Orders(O::InstallFrom(_) | O::InstallSeveral { .. })))
            | Some(E::RunnerPile(P::Trade)) => o.pick_purpose.is_none(),
            _ => false,
        },
    }
}
