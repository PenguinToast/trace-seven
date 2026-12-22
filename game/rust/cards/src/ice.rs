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
    /// Remove printed rows from the end before applying granted rows.
    pub lose_rows: Option<fn(&dyn Strength) -> usize>,
    pub extra: Option<ExtraRows>,
    pub rez_adjustment: Option<fn(&dyn Strength) -> i16>,
    /// For ice whose strength depends on the protected server, emit a
    /// localized explanation even when the current adjustment is zero.
    pub server_label: Option<fn(i16) -> &'static str>,
    /// Zero disables the Runner's click-to-break ability.
    pub break_clicks: u8,
    pub break_count: u8,
}

/// Read public facts on demand. Computing a counter bonus needs no
/// traversal of the rig, heap or servers.
pub trait Strength {
    fn advancement(&self) -> i16;
    fn viruses(&self) -> i16;
    fn power(&self) -> i16;
    fn installed_this_turn(&self) -> bool;
    fn used_this_turn(&self) -> bool;
    fn core(&self) -> i16;
    fn icebreakers(&self) -> i16;
    fn heap_subtype(&self, subtype: &str) -> i16;
    fn protects_remote(&self) -> bool;
    fn only_ice(&self) -> bool;
    fn server_name(&self) -> Option<&str>;
    fn protecting_count(&self) -> usize;
    fn protecting_outermost(&self) -> bool;
    fn installed_subtype(&self, subtype: &str) -> i16;
    fn rezzed_subtype(&self, subtype: &str) -> i16;
    fn hand(&self) -> usize;
    fn tagged(&self) -> bool;
    fn tags(&self) -> i16;
    fn threat(&self) -> i16;
    fn grip(&self) -> i16;
    fn programs(&self) -> i16;
    fn attacked_ice(&self) -> i16;
    fn rezzed_assets(&self) -> usize;
    fn other_unrezzed_ice(&self) -> i16;
    fn bad_publicity(&self) -> usize;
    fn corp_points(&self) -> i16;
}

/// A continuous prefix follows the live board. A grant on
/// encounter is evaluated once, before its first row can change the board.
#[derive(Clone, Copy, Debug)]
pub struct ExtraRows {
    pub label: crate::ability::Text,
    pub instruction: Subroutine,
    pub count: RowCount,
}

#[derive(Clone, Copy, Debug)]
pub enum RowCount {
    Before(fn(&dyn Strength) -> usize),
    OnEncounter(fn(Stats) -> usize),
}

#[derive(Clone, Copy, Debug)]
pub enum RowLabel {
    Printed(usize),
    Granted(crate::ability::Text),
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub label: RowLabel,
    pub instruction: Subroutine,
}

impl Ice {
    fn printed(self, facts: &dyn Strength) -> &'static [Subroutine] {
        let removed = self.lose_rows.map_or(0, |count| count(facts));
        &self.subs[..self.subs.len().saturating_sub(removed)]
    }

    /// The printed index stays independent of inserted and granted rows.
    pub fn rows(
        self,
        facts: &dyn Strength,
        active_count: usize,
    ) -> impl Iterator<Item = Row> + use<> {
        let printed = self.printed(facts);
        let mut before = None;
        let mut after = None;
        if let Some(extra) = self.extra {
            let row = Row {
                label: RowLabel::Granted(extra.label),
                instruction: extra.instruction,
            };
            match extra.count {
                RowCount::Before(count) => before = Some(std::iter::repeat_n(row, count(facts))),
                RowCount::OnEncounter(_) => {
                    after = Some(std::iter::repeat_n(
                        row,
                        active_count.saturating_sub(printed.len()),
                    ));
                }
            }
        }
        let printed = printed.iter().enumerate().map(|(i, &instruction)| Row {
            label: RowLabel::Printed(i),
            instruction,
        });
        before
            .into_iter()
            .flatten()
            .chain(printed)
            .chain(after.into_iter().flatten())
    }

    pub fn row_count(self, facts: &dyn Strength, stats: Stats) -> usize {
        self.printed(facts).len()
            + match self.extra.map(|e| e.count) {
                Some(RowCount::Before(count)) => count(facts),
                Some(RowCount::OnEncounter(count)) => count(stats),
                None => 0,
            }
    }
}

/// Printed instructions are static. Only the fired/broken state and a
/// pending decision belong in a checkpoint.
#[derive(Clone, Copy, Debug)]
pub enum Subroutine {
    Trace(&'static crate::trace::Trace),
    EndRun,
    /// Offer a credit payment only when the Runner can afford it.
    PayOr {
        credits: i16,
        penalty: Penalty,
    },
    MandatoryPayment(i16),
    RunnerGain(i16),
    /// Card-owned dynamic effects publish only their static risk.
    OnFire(Risk),
    Strengthen(i16),
    Damage(Hit),
    InstallIceInward,
    Tag(u8),
    Trash(Trash),
    EndIf(fn(Stats) -> bool),
    EndUnlessNetDamage(u8),
    NetUnlessJackOut(u8),
    OptionalAdvance,
    TrashThisIce,
    Resolve(&'static [Effect]),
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Penalty {
    EndRun,
    Tag,
    NetDamage(u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Risk {
    None,
    Credits,
    Damage(u8),
    DamageAndTagsPerTag,
}

pub const fn pay_end(credits: i16) -> Subroutine {
    Subroutine::PayOr {
        credits,
        penalty: Penalty::EndRun,
    }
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
    pub target: TrashTarget,
    pub or_end_run: bool,
    pub gain: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrashTarget {
    Installed,
    Program,
    NonSpecialistProgram,
}

impl Trash {
    pub const INSTALLED: Self = Self {
        target: TrashTarget::Installed,
        or_end_run: false,
        gain: 0,
    };
    pub const PROGRAM: Self = Self {
        target: TrashTarget::Program,
        ..Self::INSTALLED
    };
    pub const PROMPT: &'static str = "Trash an installed Runner card";

    pub fn accepts(self, card: &trace7_catalog::Card) -> bool {
        match self.target {
            TrashTarget::Installed => true,
            TrashTarget::Program => card.kind == Kind::Program,
            TrashTarget::NonSpecialistProgram => {
                card.kind == Kind::Program
                    && !["fracter", "killer", "decoder"]
                        .iter()
                        .any(|class| card.has_subtype(class))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstallFrom {
    Hq,
    HqOrArchives,
    FreeFromHqOrArchives,
}

impl InstallFrom {
    pub const fn prompt(self) -> &'static str {
        match self {
            Self::Hq | Self::FreeFromHqOrArchives => "Install a card",
            Self::HqOrArchives => "Install from HQ or Archives?",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Breaker {
    pub class: Class,
    #[serde(default)]
    pub payment: BreakPayment,
    pub break_cost: i16,
    pub break_count: u8,
    pub pump_cost: i16,
    pub pump: Pump,
    pub trash_after_run: bool,
}

/// Non-credit costs apply once per activation, never once per subroutine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BreakPayment {
    #[default]
    Credits,
    Power(u8),
    TrashSelf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Class {
    Barrier,
    CodeGate,
    Sentry,
    Tracer,
    Any,
}

impl Class {
    pub fn subtype(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Barrier => Some("barrier"),
            Self::Sentry => Some("sentry"),
            Self::Tracer => Some("tracer"),
            Self::CodeGate => Some("code gate"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pump {
    Fixed(i16),
    Icebreakers,
}
