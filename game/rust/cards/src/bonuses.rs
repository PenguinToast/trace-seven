//! Continuous Runner effects read only public counts. Recalculate from the
//! active cards when the rig changes, including during an installation.
#[derive(Clone, Copy)]
pub struct Facts {
    pub grip: i16,
    pub power: i16,
    pub credits: i16,
}

impl crate::Definition {
    /// Deduction per card in the Runner's score area. The caller owns
    /// activation and suppression of this specific copy.
    pub fn runner_point_tax(&self) -> Option<i16> {
        self.modifiers
            .iter()
            .filter_map(|m| match *m {
                crate::Modifier::RunnerPointTax(amount) => Some(amount),
                _ => None,
            })
            .reduce(i16::saturating_add)
    }

    /// Printed power placed on install, before outside reactions. Effects
    /// that require a later choice cannot be counted as a starting balance.
    pub fn install_power(&self) -> Option<i16> {
        self.triggers
            .iter()
            .filter(|t| t.on == crate::Event::Installed)
            .filter_map(|t| match t.body {
                crate::Body::Instruction(
                    crate::Effect::Runner(crate::RunnerEffect::Power(n)),
                    _,
                ) => Some(n),
                _ => None,
            })
            .reduce(i16::saturating_add)
    }
}

#[derive(Clone, Copy, Default)]
pub struct Changes {
    pub memory: i16,
    pub hand: i16,
    pub link: i16,
    pub clicks: i16,
    pub opposing_clicks: i16,
    pub basic_draw_reward: i16,
    pub trash_cost: i16,
}

#[derive(Clone, Copy, Debug)]
pub struct Bonuses {
    pub reverse_identity: Option<(i16, &'static [&'static str])>,
    pub changes: Option<fn(Facts) -> Changes>,
    pub opening_hand: usize,
    pub starting_credits: i16,
    pub starting_bad_pub: u8,
    pub recurring: Option<Recurring>,
    pub first_install_discount: Option<fn(trace7_catalog::PrintId) -> i16>,
}

impl Bonuses {
    pub const NONE: Self = Self {
        reverse_identity: None,
        changes: None,
        opening_hand: 0,
        starting_credits: 0,
        starting_bad_pub: 0,
        recurring: None,
        first_install_discount: None,
    };

    pub(crate) const fn recurring(amount: i16, accepts: fn(Spend) -> bool) -> Self {
        Self {
            recurring: Some(Recurring {
                amount: Balance::Fixed(amount),
                accepts,
            }),
            ..Self::NONE
        }
    }

    pub(crate) const fn continuous(changes: fn(Facts) -> Changes) -> Self {
        Self {
            changes: Some(changes),
            ..Self::NONE
        }
    }
}

/// A recurring balance restricted by the card being installed or used.
#[derive(Clone, Copy, Debug)]
pub struct Recurring {
    pub amount: Balance,
    pub accepts: fn(Spend) -> bool,
}

/// Which alternative uses a balance has. Only used to recommend a split
/// between sources already accepted by the printed spending rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CreditScope {
    Unspecified,
    Any,
    Run,
    CentralRun,
    HqRun,
    OwnRun,
    SuccessfulRun,
    ProgramOrHardware,
    Program,
    HostedProgram,
    ProgramDuringRun,
    Icebreaker,
    BreakerClass,
    EncounterBreaker,
    BreakerUseOrVirusInstall,
    BreakerUseOrInstall,
    Event,
    RunEvent,
    Install,
    NonConnectionInstall,
    ProgramOrHardwareInstall,
    ResourceInstall,
    Trash,
    ActualTrash,
    InstalledTrash,
    AssetTrash,
    Build,
    CorpInstall,
    LocalIceInstall,
    AdvanceIce,
    LocalAdvance,
    Rez,
    RezIce,
    LocalRezIceOrAsset,
    LocalRezIce,
    RemoveTag,
    Trace,
}

impl CreditScope {
    /// Select the first account with no strictly narrower eligible peer.
    /// Callers supply their tie order. Incomparable scopes cannot be
    /// ranked with a pairwise sort.
    pub fn first_narrowest(scopes: &[Self]) -> Option<usize> {
        scopes
            .iter()
            .position(|&scope| !scopes.iter().any(|s| s.narrower_than(scope)))
    }

    /// Partial order. For example, a central-only balance and a balance
    /// for one card's own run overlap, but neither can replace the other.
    pub fn narrower_than(self, other: Self) -> bool {
        use CreditScope::*;
        match other {
            Any => !matches!(self, Unspecified | Any),
            Run => matches!(
                self,
                CentralRun | HqRun | OwnRun | SuccessfulRun | ProgramDuringRun | EncounterBreaker
            ),
            CentralRun => self == HqRun,
            ProgramOrHardware => matches!(
                self,
                Program
                    | HostedProgram
                    | ProgramDuringRun
                    | Icebreaker
                    | BreakerClass
                    | EncounterBreaker
            ),
            Program => matches!(
                self,
                HostedProgram | ProgramDuringRun | Icebreaker | BreakerClass | EncounterBreaker
            ),
            Icebreaker => matches!(self, BreakerClass | EncounterBreaker),
            ProgramDuringRun => self == EncounterBreaker,
            BreakerUseOrVirusInstall | BreakerUseOrInstall => {
                matches!(self, Icebreaker | BreakerClass | EncounterBreaker)
            }
            Event => self == RunEvent,
            Install => matches!(
                self,
                NonConnectionInstall | ProgramOrHardwareInstall | ResourceInstall
            ),
            NonConnectionInstall => self == ProgramOrHardwareInstall,
            Trash => matches!(self, ActualTrash | InstalledTrash | AssetTrash),
            ActualTrash => self == InstalledTrash,
            Build => matches!(
                self,
                CorpInstall
                    | LocalIceInstall
                    | AdvanceIce
                    | LocalAdvance
                    | Rez
                    | RezIce
                    | LocalRezIceOrAsset
                    | LocalRezIce
            ),
            CorpInstall => self == LocalIceInstall,
            Rez => matches!(self, RezIce | LocalRezIceOrAsset | LocalRezIce),
            RezIce | LocalRezIceOrAsset => self == LocalRezIce,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Balance {
    Fixed(i16),
    Virus,
    IceProtecting(crate::Central),
    Remotes,
    RunnerLink,
    PerRunnerPoints(std::num::NonZeroU8),
}

impl Balance {
    /// Compute the target only when a card becomes active or refreshes.
    /// Query the board lazily, so fixed credits never scan the rig or servers.
    pub fn target<'a>(
        self,
        points: i16,
        servers: impl ExactSizeIterator<Item = (&'a str, usize)>,
        link: impl FnOnce() -> i16,
        viruses: impl FnOnce() -> i16,
    ) -> i16 {
        match self {
            Self::Fixed(n) => n,
            Self::Virus => viruses(),
            Self::PerRunnerPoints(step) => points.max(0) / i16::from(step.get()),
            Self::RunnerLink => link(),
            Self::Remotes => servers.len().saturating_sub(3) as i16,
            Self::IceProtecting(site) => servers
                .into_iter()
                .find(|&(id, _)| id == site.id())
                .map_or(0, |(_, count)| count as i16),
        }
    }
}

#[derive(Clone, Copy)]
pub enum TrashReason {
    Installed,
    Other,
    /// Another instruction pays the trash cost without trashing the card.
    PriceOnly,
}

#[derive(Clone, Copy)]
pub enum Spend {
    /// A recurring balance may also be legal for any payment during this run.
    Run {
        central: bool,
        hq: bool,
    },
    Trash {
        target: Option<trace7_catalog::PrintId>,
        reason: TrashReason,
    },
    Ordinary,
    HostedAbility,
    EncounterHostAbility(trace7_catalog::PrintId),
    Ability(trace7_catalog::PrintId),
    Install(trace7_catalog::PrintId),
    CorpInstall {
        card: trace7_catalog::PrintId,
        here: bool,
    },
    Advance {
        card: trace7_catalog::PrintId,
        here: bool,
    },
    Rez {
        card: trace7_catalog::PrintId,
        here: bool,
    },
    PlayEvent,
    PlayRunEvent,
    OwnRun,
    Trace,
    RemoveTag,
}
