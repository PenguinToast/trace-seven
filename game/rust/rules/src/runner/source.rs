//! A question's physical source is distinct from what a policy may observe.
//! State the relationship for every continuation, including those that
//! have no single owner (trigger ordering or freeing memory).
use super::Pending;
use crate::{Game, Piece, Side, Uid};

enum Focus {
    Visible(Uid),
    RunnerOnly(Uid),
    Unfocused(Uid),
}

impl Pending {
    fn attribution(&self) -> Option<Focus> {
        use Focus::*;
        use Pending::*;
        Some(match self {
            Order { .. } | OverMemory { .. } | ProtectWith(_) => return None,
            Host { incoming } | Memory { incoming, .. } => RunnerOnly(incoming.uid),
            RevealedStack(offer) => RunnerOnly(offer.source),
            InterfaceCost(payment) => RunnerOnly(payment.source),
            DiscountCost(payment) => RunnerOnly(payment.source),
            Search { source } | Searched { source, .. } => RunnerOnly(*source),
            // A paid release trashed this host. Its owner still needs
            // the source of the discount while picking a detached card.
            InstallHeld {
                source,
                grant: super::holding::Grant::Detached(_),
            } => RunnerOnly(*source),

            // A recording may bind a source even if the observation only
            // presents the targets. Do not grant visibility by association.
            HostFromPile { source, .. }
            | SelectForStorage { source, .. }
            | ShuffleCopy { source }
            | Grip { source, .. }
            | Stack { source, .. }
            | TrashInstalled { source }
            | InstallHeld { source, .. }
            | SearchToGrip { source, .. }
            | MoveProgram { source, .. }
            | RemoveFromHeap { source, .. }
            | Replenish { source }
            | PaintIce { source, .. }
            | InstallOtherProgram { source, .. }
            | ServerIceTrash { source }
            | ChallengeServer { source, .. }
            | AdjustPower { source }
            | BoostBreaker { source, .. }
            | PlaceVirus { source, .. }
            | TransferViruses { source, .. }
            | Return { source, .. }
            | VariablePump { source, .. }
            | SwapAdjacent { source, .. } => Unfocused(*source),
            Protection(offer) => Unfocused(offer.source()),
            SpendVirus(payment) => Unfocused(payment.source),
            VariableInstall { incoming, .. } => Unfocused(incoming.uid),
            ScoreToll { owner, .. } => Unfocused(*owner),
            PaidMove(super::PaidMove::Swap(program, _)) => Unfocused(program.uid),
            PaidMove(super::PaidMove::Rehost(program)) => Visible(program.uid),

            MarkIce { source }
            | BoardTarget { source, .. }
            | TradeRig { source }
            | Discount { source, .. }
            | RunBoost { source, .. }
            | ChooseInstallType { source, .. }
            | ChooseSetAside { source, .. }
            | Charge { source, .. }
            | ChargeInstalled { source, .. }
            | MoveHost { source, .. }
            | RecycleInstalled { source, .. }
            | SwapPassed { source, .. }
            | HeapBatch { source, .. }
            | RunToll { source, .. }
            | TrashGrip { source, .. }
            | ChooseSubtype { source, .. }
            | Swap { source, .. }
            | CombinedPump { source, .. }
            | BuyPower { source, .. }
            | DesignateServer { source, .. }
            | DeclareClass { source, .. }
            | RunTarget { source }
            | ChooseBreachServer { source, .. }
            | CentralAccess { source, .. }
            | StackInstall { source, .. }
            | Temporary { source, .. }
            | HeapProgram { source }
            | InstallFromHeap { source, .. }
            | TradeProgram { source, .. }
            | Virus { source, .. }
            | AccessCredits { source, .. }
            | Mark { source }
            | OptionalRun { source, .. }
            | CounterRewards { source, .. }
            | TrashReward { source, .. }
            | Route { source, .. }
            | DerezPower { source, .. }
            | AccessPower { source, .. }
            | AccessVirus { source, .. }
            | Reward { source } => Visible(*source),
            Modes(m) => Visible(m.source),
            Resource(q) => Visible(q.source),
        })
    }

    /// For trusted decision matching only. Never send this identifier to a seat.
    pub fn decision_source(&self) -> Option<Uid> {
        match self.attribution()? {
            Focus::Visible(uid) | Focus::RunnerOnly(uid) | Focus::Unfocused(uid) => Some(uid),
        }
    }

    pub(crate) fn decision_focus<'a>(&self, game: &'a Game, seat: Side) -> Option<&'a Piece> {
        let uid = match self.attribution()? {
            Focus::Visible(uid) => uid,
            Focus::RunnerOnly(uid) if seat == Side::Runner => uid,
            _ => return None,
        };
        game.piece(uid)
            .or_else(|| game.player(seat).resolving.iter().find(|p| p.uid == uid))
            .filter(|p| p.faceup || p.rezzed || p.id.card().side == seat)
    }
}
