//! Printed subroutines and icebreaker characteristics.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ice {
    pub subs: &'static [Subroutine],
    pub remote_strength: i16,
    /// Zero disables the Runner's click-to-break ability.
    pub break_clicks: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Subroutine {
    TrashInstalledRunnerAndGain(i16),
    EndRun,
    NetDamage(u8),
    NetDamageThenJackOut(u8),
    NetDamageEndIfOdd(u8),
    InstallIceInward,
    Tag(u8),
    TrashProgramOrEndRun,
    TrashProgram,
    CoreDamage(u8),
    NetDamageIfTagged { minimum: u8, amount: u8 },
    EndAtThreat(u8),
    EndUnlessNetDamage(u8),
    OptionalAdvance,
    TrashThisIce,
    GainAndEndRun(i16),
    TrashInstalledRunner,
    OptionalInstallFromHq,
    OptionalInstallFromHqOrArchives,
    PreventStealTrash,
    Gain(i16),
    LoseCredits(i16),
    EndIfCreditsAtMost(i16),
    TagUnlessPay { credits: i16, tags: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breaker {
    pub class: Class,
    pub break_cost: i16,
    pub break_count: u8,
    pub pump_cost: i16,
    pub pump: Pump,
    pub trash_after_run: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Barrier,
    CodeGate,
    Sentry,
    Any,
}

impl Class {
    pub fn subtype(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Barrier => Some("barrier"),
            Self::Sentry => Some("sentry"),
            Self::CodeGate => Some("code gate"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pump {
    Fixed(i16),
    Icebreakers,
}
