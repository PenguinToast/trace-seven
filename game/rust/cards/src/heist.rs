//! Heist systems are physical cards. A prize describes its future hardware,
//! but only the hardware and finale upgrade have abilities in this raid.
use crate::{
    Definition, Modifier,
    bonuses::{Bonuses, Changes},
    limits::{TurnLimit, Usage},
};
use trace7_catalog::{Kind, PrintId, Side};
use trace7_heist::System;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boon {
    FirstBreach {
        server: &'static str,
        credits: i16,
        accesses: usize,
        clicks: u8,
    },
    BreakerStrength(i16),
    /// All effects are provided by the standard card modifiers.
    Passive,
    DifferentServers(i16),
    ProtectedRemote {
        maximum: i16,
    },
    Collect {
        cards: u8,
    },
    FailedProbe {
        credits: i16,
        cards: u8,
    },
    RunEvent(i16),
    ProgramInstall {
        credits: i16,
        cards: u8,
    },
    Grip {
        minimum: usize,
        payout: i16,
    },
    LowPool {
        maximum: i16,
        credits: i16,
    },
    RepeatCentral {
        credits: i16,
        accesses: usize,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Threat {
    Unbreached(&'static str, i16),
    IceStrength { remote_only: bool, amount: i16 },
    RemoteRoots(i16),
    Advancement { server: &'static str, amount: i16 },
    FirstSteal { net: u8 },
    RezIce(i16),
    NoSuccess(i16),
    RunnerInstall(i16),
    SmallGrip { below: usize, payout: i16 },
    IceRezDiscount(i16),
    SecondRun(i16),
}

#[derive(Debug)]
pub struct Design {
    pub system: System,
    pub boon: Boon,
    pub threat: Threat,
    hardware: &'static str,
    upgrade: &'static str,
}

impl Design {
    pub fn print(&self, side: Side) -> PrintId {
        let name = match side {
            Side::Corp => self.upgrade,
            Side::Runner => self.hardware,
        };
        trace7_catalog::id(name).expect("registered Heist printing")
    }
}

pub(super) const SETS: &[&str] = &["heist"];

// Keep all four printings adjacent to one source of rules and limit text.
// A missing design is an exhaustive-match error, not a card with blank text.
macro_rules! systems {
    ($($key:ident $name:literal $( { $field:ident: $extra:expr } )? : $boon:expr $(, $rl:literal)? => $threat:expr $(, $cl:literal)?;)+) => {
        pub const fn design(key: System) -> &'static Design {
            match key {
                $(System::$key => &Design {
                    system: System::$key,
                    boon: $boon,
                    threat: $threat,
                    hardware: concat!("heist_hardware_", $name),
                    upgrade: concat!("heist_upgrade_", $name),
                },)+
            }
        }
        pub(super) const TYPES: &[(Kind, crate::Definitions)] = &[
            (Kind::Agenda, &[$((concat!("heist_agenda_", $name), &Definition::EMPTY),)+]),
            (Kind::Upgrade, &[$(
                (concat!("heist_contract_", $name), &Definition::EMPTY),
                (concat!("heist_upgrade_", $name), &Definition {
                    system: Some(design(System::$key)),
                    turn_limits: &[$(TurnLimit::new($cl, Usage::System))?],
                    ..Definition::EMPTY
                }),
            )+]),
            (Kind::Hardware, &[$(
                (concat!("heist_hardware_", $name), &Definition {
                    system: Some(design(System::$key)),
                    turn_limits: &[$(TurnLimit::new($rl, Usage::System))?],
                    $($field: $extra,)?
                    ..Definition::EMPTY
                }),
            )+]),
        ];
    }
}

systems! {
    Switchboard "switchboard":
        Boon::FirstBreach {server: "hq", credits: 2, accesses: 1, clicks: 0}, "HQ breach bonus"
        => Threat::Unbreached("hq", 1);
    Index "index":
        Boon::FirstBreach {server: "rd", credits: 2, accesses: 1, clicks: 0}, "R&D breach bonus"
        => Threat::Unbreached("rd", 1);
    Voltage "voltage":
        Boon::BreakerStrength(2) => Threat::IceStrength {remote_only: false, amount: 1};
    Salvage "salvage" { bonuses: Bonuses::continuous(|_| Changes { trash_cost: -2, ..Changes::default() }) }:
        Boon::Passive => Threat::RemoteRoots(1);
    Express "express":
        Boon::DifferentServers(2), "Two-server bonus" => Threat::Advancement {server: "remote1", amount: -1};
    Perimeter "perimeter":
        Boon::ProtectedRemote {maximum: 2}, "Remote run credits"
        => Threat::IceStrength {remote_only: true, amount: 2};
    Backup "backup":
        Boon::Collect {cards: 2}, "Bonus draw"
        => Threat::FirstSteal {net: 1}, "Net damage";
    Probe "probe":
        Boon::FailedProbe {credits: 5, cards: 1}, "Unsuccessful run bonus"
        => Threat::RezIce(2), "Ice rez refund";
    Slipstream "slipstream":
        Boon::RunEvent(4), "Run event credits" => Threat::NoSuccess(2);
    Workbench "workbench":
        Boon::ProgramInstall {credits: 2, cards: 1}, "Program install bonus"
        => Threat::RunnerInstall(2), "Runner install bonus";
    Haven "haven" { modifiers: &[Modifier::MaxHand(2)] }:
        Boon::Grip {minimum: 5, payout: 2}
        => Threat::SmallGrip {below: 3, payout: 2};
    Capacitor "capacitor":
        Boon::LowPool {maximum: 2, credits: 3}, "Run credits"
        => Threat::IceRezDiscount(1);
    Crosslink "crosslink":
        Boon::FirstBreach {server: "archives", credits: 1, accesses: 0, clicks: 1}, "Archives breach bonus"
        => Threat::Unbreached("archives", 2);
    Afterimage "afterimage":
        Boon::RepeatCentral {credits: 2, accesses: 2}, "Repeat breach bonus"
        => Threat::SecondRun(3), "Second run bonus";
}
