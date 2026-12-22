//! Printed subroutines and icebreaker characteristics.
use crate::{
    Effect,
    behavior::{Damage, DamageReport, Stats},
};
use serde::{Deserialize, Serialize};
use trace7_catalog::Kind;

#[derive(Clone, Copy, Debug)]
pub struct Ice {
    pub subs: &'static [Subroutine],
    pub extra: Option<ExtraRows>,
    /// For ice whose strength depends on the protected server, emit a
    /// localized explanation even when the current adjustment is zero.
    pub server_label: Option<fn(i16) -> &'static str>,
    /// Zero disables the Runner's click-to-break ability.
    pub break_clicks: u8,
}

/// Read public facts on demand. Computing a counter bonus needs no
/// traversal of the rig, heap or servers.
pub trait Strength {
    fn advancement(&self) -> i16;
    fn viruses(&self) -> i16;
    fn power(&self) -> i16;
    fn installed_this_turn(&self) -> bool;
    fn core(&self) -> i16;
    fn icebreakers(&self) -> i16;
    fn heap_subtype(&self, subtype: &str) -> i16;
    fn protects_remote(&self) -> bool;
    fn only_ice(&self) -> bool;
}

/// A continuous prefix follows the counters on the copy. A grant on
/// encounter is evaluated once, before its first row can change the board.
#[derive(Clone, Copy, Debug)]
pub struct ExtraRows {
    pub label: &'static str,
    pub instruction: Subroutine,
    pub count: RowCount,
}

#[derive(Clone, Copy, Debug)]
pub enum RowCount {
    Before(fn(i16) -> usize),
    OnEncounter(fn(Stats) -> usize),
}

#[derive(Clone, Copy, Debug)]
pub enum RowLabel {
    Printed(usize),
    Granted(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub label: RowLabel,
    pub instruction: Subroutine,
}

impl Ice {
    /// The printed index stays independent of inserted and granted rows.
    pub fn rows(self, power: i16, active_count: usize) -> impl Iterator<Item = Row> {
        let mut before = None;
        let mut after = None;
        if let Some(extra) = self.extra {
            let row = Row {
                label: RowLabel::Granted(extra.label),
                instruction: extra.instruction,
            };
            match extra.count {
                RowCount::Before(count) => before = Some(std::iter::repeat_n(row, count(power))),
                RowCount::OnEncounter(_) => {
                    after = Some(std::iter::repeat_n(
                        row,
                        active_count.saturating_sub(self.subs.len()),
                    ));
                }
            }
        }
        let printed = self.subs.iter().enumerate().map(|(i, &instruction)| Row {
            label: RowLabel::Printed(i),
            instruction,
        });
        before
            .into_iter()
            .flatten()
            .chain(printed)
            .chain(after.into_iter().flatten())
    }

    pub fn row_count(self, power: i16, stats: Stats) -> usize {
        self.subs.len()
            + match self.extra.map(|e| e.count) {
                Some(RowCount::Before(count)) => count(power),
                Some(RowCount::OnEncounter(count)) => count(stats),
                None => 0,
            }
    }
}

/// Printed instructions are static. Only the fired/broken state and a
/// pending decision belong in a checkpoint.
#[derive(Clone, Copy, Debug)]
pub enum Subroutine {
    EndRun,
    Damage(Hit),
    InstallIceInward,
    Tag(u8),
    Trash(Trash),
    EndIf(fn(Stats) -> bool),
    EndUnlessNetDamage(u8),
    OptionalAdvance,
    TrashThisIce,
    Resolve {
        effects: &'static [Effect],
        credit: bool,
        end: bool,
    },
    OptionalInstall(InstallFrom),
    PreventStealTrash,
    Gain(i16),
    LoseCredits(i16),
    LoseClicks(u8),
    TagUnlessPay {
        credits: i16,
        tags: u8,
    },
}

/// A follow-up sees only the cards trashed by this hit. A replacement
/// may already have moved one of those cards out of the heap.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub amount: u8,
    pub kind: Damage,
    pub minimum_tags: u8,
    pub after: AfterDamage,
}

#[derive(Clone, Copy, Debug)]
pub enum AfterDamage {
    Continue,
    OfferJackOut,
    EndIf {
        test: fn(&DamageReport) -> bool,
        risk: &'static str,
    },
}

impl Hit {
    pub const fn net(amount: u8) -> Self {
        Self {
            amount,
            kind: Damage::Net,
            minimum_tags: 0,
            after: AfterDamage::Continue,
        }
    }

    pub const fn core(amount: u8) -> Self {
        Self {
            kind: Damage::Core,
            ..Self::net(amount)
        }
    }

    pub fn ends_run(self, report: &DamageReport) -> bool {
        matches!(self.after, AfterDamage::EndIf {test,..} if test(report))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trash {
    pub programs_only: bool,
    pub or_end_run: bool,
    pub gain: i16,
}

impl Trash {
    pub const INSTALLED: Self = Self {
        programs_only: false,
        or_end_run: false,
        gain: 0,
    };
    pub const PROGRAM: Self = Self {
        programs_only: true,
        ..Self::INSTALLED
    };
    pub const PROMPT: &'static str = "Trash an installed Runner card";

    pub fn accepts(self, kind: Kind) -> bool {
        !self.programs_only || kind == Kind::Program
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallFrom {
    Hq,
    HqOrArchives,
}

impl InstallFrom {
    pub const fn prompt(self) -> &'static str {
        match self {
            Self::Hq => "Install a card",
            Self::HqOrArchives => "Install from HQ or Archives?",
        }
    }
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
