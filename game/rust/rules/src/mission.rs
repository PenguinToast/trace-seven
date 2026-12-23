//! Story goals consume completed game events. Progress contains only public
//! counts and server names. Ordinary matches have no mission state.
use crate::{
    Game, Result, Side,
    Side::{Corp, Runner},
    Uid,
    run::central,
};
use serde::{
    Deserialize, Serialize,
    de::value::{Error, StrDeserializer},
};

// Correspond to story/setup.ts and the rendered chapter objectives.
const CENTRALS: [&str; 3] = ["hq", "rd", "archives"];
const RECEIPT: [&str; 2] = ["hq", "archives"];
const DEFEND_TURNS: u32 = 6;
const BREACH_LIMIT: u32 = 3;
const PHOTO_SIZE: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Id {
    Theft,
    Receipt,
    Terms,
    License,
    Line,
    Vault,
    Clinic,
    Photo,
    Fraud,
    Envelopes,
    Ballots,
    Renew,
    Seal,
}
use Id::*;

/// A breach can suspend for access prompts or trigger ordering. The size
/// of Archives for Photo is the one at the start of that breach.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mission {
    id: Id,
    visits: Vec<String>,
    breaches: u32,
    rd_round: Option<u32>,
    hq_turn: Option<u32>,
    turns: u32,
    tags: u32,
    scores: u32,
    photo: Option<usize>,
    breach_start: Option<usize>,
    #[serde(default)]
    pending: bool,
}

impl Mission {
    pub fn new(name: &str) -> Result<Self> {
        let id =
            Id::deserialize(StrDeserializer::<Error>::new(name)).map_err(|_| "Unknown mission")?;
        Ok(Self {
            id,
            visits: Vec::new(),
            breaches: 0,
            rd_round: None,
            hq_turn: None,
            turns: 0,
            tags: 0,
            scores: 0,
            photo: None,
            breach_start: None,
            pending: false,
        })
    }

    fn protected(&self) -> &'static str {
        match self.id {
            Vault => "hq",
            Clinic => "rd",
            _ => "archives",
        }
    }
    fn visited(&self, site: &str) -> bool {
        self.visits.iter().any(|s| s == site)
    }
    fn visit(&mut self, site: &str) {
        if !self.visited(site) {
            self.visits.push(site.to_owned());
        }
    }
    pub(crate) fn tag(&mut self, n: u16) {
        self.tags += u32::from(n);
    }
    pub(crate) fn begin_breach(&mut self, count: usize) {
        self.breach_start = Some(count);
    }
    fn breach(&mut self, site: &str, active: Side, turn: u32, serial: u32) {
        let Some(count) = self.breach_start.take() else {
            return;
        };
        match self.id {
            Receipt if RECEIPT.get(self.breaches as usize) == Some(&site) => self.breaches += 1,
            Terms if site == "rd" && self.rd_round != Some(turn) => {
                self.rd_round = Some(turn);
                self.breaches += 1;
            }
            License if site == "hq" && active == Runner => self.hq_turn = Some(serial),
            Vault | Clinic | Seal if site == self.protected() => self.breaches += 1,
            Photo if site == "archives" && count >= PHOTO_SIZE => self.photo = Some(count),
            Renew if central(site) => self.visit(site),
            _ => {}
        }
    }
}

/// The chapter and its progress travel together. Tuple order follows the
/// story objectives. In particular, agenda points can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "id", content = "progress", rename_all = "lowercase")]
pub enum Progress {
    Theft([i16; 1]),
    Receipt([u32; 1]),
    Terms(u32, u8),
    License(i16, u8, u16),
    Line([u32; 1]),
    Vault(u32, u32),
    Clinic(u32, u32),
    Photo([usize; 1]),
    Fraud(u32, u32),
    Envelopes([usize; 1]),
    Ballots([usize; 1]),
    Renew(u8, u8, u8, i16),
    Seal(i16, u32),
}

impl Progress {
    pub fn rule(self) -> &'static str {
        match self {
            Self::Theft(..) => "mission-theft",
            Self::Receipt(..) => "mission-receipt",
            Self::Terms(..) => "mission-terms",
            Self::License(..) => "mission-license",
            Self::Line(..) => "mission-line",
            Self::Vault(..) => "mission-vault",
            Self::Clinic(..) => "mission-clinic",
            Self::Photo(..) => "mission-photo",
            Self::Fraud(..) => "mission-fraud",
            Self::Envelopes(..) => "mission-envelopes",
            Self::Ballots(..) => "mission-ballots",
            Self::Renew(..) => "mission-renew",
            Self::Seal(..) => "mission-seal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MissionView<T = String> {
    #[serde(flatten)]
    pub progress: Progress,
    pub targets: Vec<T>,
}

impl MissionView<&str> {
    /// The previous decision can outlive the servers named by a goal.
    pub fn into_owned(self) -> MissionView {
        MissionView {
            progress: self.progress,
            targets: self.targets.into_iter().map(str::to_owned).collect(),
        }
    }
}

impl Game {
    pub fn mission_view(&self) -> Option<MissionView<&str>> {
        let m = self.mission.as_ref()?;
        let mut targets = Vec::new();
        let progress = match m.id {
            Theft => Progress::Theft([self.runner.points]),
            Receipt => {
                targets.extend(RECEIPT.get(m.breaches as usize).copied());
                Progress::Receipt([m.breaches])
            }
            Terms => {
                let done = m.rd_round == Some(self.turn);
                if !done {
                    targets.push("rd");
                }
                Progress::Terms(m.breaches, u8::from(done))
            }
            License => {
                let done = m.hq_turn == Some(self.serial);
                if !done {
                    targets.push("hq");
                }
                Progress::License(self.runner.points, u8::from(done), self.runner.tags)
            }
            Line | Envelopes | Ballots => {
                targets.extend(
                    self.servers
                        .iter()
                        .filter(|s| {
                            !central(&s.id)
                                && !m.visited(&s.id)
                                && (m.id != Envelopes || !s.root.is_empty())
                        })
                        .map(|s| s.id.as_str()),
                );
                if m.id == Line {
                    Progress::Line([m.scores])
                } else if m.id == Envelopes {
                    Progress::Envelopes([m.visits.len()])
                } else {
                    Progress::Ballots([m.visits.len()])
                }
            }
            Vault | Clinic => {
                targets.push(m.protected());
                if m.id == Vault {
                    Progress::Vault(m.turns, m.breaches)
                } else {
                    Progress::Clinic(m.turns, m.breaches)
                }
            }
            Photo => {
                targets.push("archives");
                Progress::Photo([m.photo.unwrap_or(self.corp.discard.len())])
            }
            Fraud => Progress::Fraud(m.tags, m.scores),
            Renew => {
                targets.extend(CENTRALS.into_iter().filter(|s| !m.visited(s)));
                let [hq, rd, archives] = CENTRALS.map(|s| u8::from(m.visited(s)));
                Progress::Renew(hq, rd, archives, self.runner.points)
            }
            Seal => {
                targets.push("archives");
                Progress::Seal(self.corp.points, m.breaches)
            }
        };
        Some(MissionView { progress, targets })
    }
}

impl Game {
    /// Accessed-root objectives remember a server only when the access
    /// results in a collection. Record it before the card leaves that root.
    pub(crate) fn mission_collect(&mut self, uid: Uid) {
        let Some(m) = &mut self.mission else { return };
        // Explicit root accesses (e.g. a breach replacement) can be
        // collected without ever starting a breach at the run target.
        if m.id != Envelopes {
            return;
        }
        if let Some(site) = self
            .servers
            .iter()
            .find(|s| !central(&s.id) && s.root.iter().any(|p| p.uid == uid))
        {
            m.visit(&site.id);
            // A regular breach checks only after its last access. Otherwise
            // wait for this trash or steal and its reactions to finish.
            self.defer_mission();
        }
    }

    pub(crate) fn mission_score(&mut self, uid: Uid) {
        let Some(m) = &mut self.mission else {
            return;
        };
        if m.id == Fraud {
            m.scores += 1;
        }
        let Some(site) = self
            .servers
            .iter()
            .find(|s| !central(&s.id) && s.root.iter().any(|p| p.uid == uid))
        else {
            return;
        };
        match m.id {
            Line if !site.ice.is_empty() => m.scores += 1,
            Ballots => m.visit(&site.id),
            _ => {}
        }
    }

    /// Scoring and taking tags can create nested prompts. The outermost
    /// pending instruction owns one check, even if a reaction gives tags.
    pub(crate) fn defer_mission(&mut self) {
        if let Some(m) = &mut self.mission
            && !m.pending
            && m.breach_start.is_none()
        {
            m.pending = true;
            self.queue.push(crate::effects::Task::CheckMission);
        }
    }
    pub(crate) fn resolve_mission(&mut self) {
        if let Some(m) = &mut self.mission {
            m.pending = false;
        }
        self.check_mission(None);
    }

    /// The last access may have removed its entire server. Use the run's
    /// declared destination even when the physical remote no longer exists.
    pub(crate) fn complete_mission_breach(&mut self) {
        if let Some(m) = &mut self.mission
            && m.breach_start.is_some()
            && let Some(run) = &self.run
        {
            m.breach(&run.server, self.active, self.turn, self.serial);
            self.check_mission(None);
        }
    }

    pub(crate) fn check_mission(&mut self, end: Option<Side>) {
        if self.is_finished() {
            return;
        }
        let Some(m) = &mut self.mission else {
            return;
        };
        if m.pending || m.breach_start.is_some() {
            return;
        }
        let win = match m.id {
            Theft if self.runner.points > 0 => Runner,
            Receipt if m.breaches as usize >= RECEIPT.len() => Runner,
            Terms if m.breaches >= 3 => Runner,
            License
                if end == Some(Runner)
                    && m.hq_turn == Some(self.serial)
                    && self.runner.points >= 2
                    && self.runner.tags == 0 =>
            {
                Runner
            }
            Line if m.scores > 0 => Corp,
            Vault | Clinic | Seal if m.breaches >= BREACH_LIMIT => {
                return self.win(Runner, "missionBreach");
            }
            Vault | Clinic if end == Some(Runner) => {
                m.turns += 1;
                if m.turns < DEFEND_TURNS {
                    return;
                }
                Corp
            }
            Photo if m.photo.is_some() => Runner,
            Fraud if m.tags >= 3 && m.scores > 0 => Corp,
            Envelopes if m.visits.len() >= 3 => Runner,
            Ballots if m.visits.len() >= 2 => Corp,
            Renew if m.visits.len() == CENTRALS.len() && self.runner.points >= 3 => Runner,
            Renew if end == Some(Runner) && self.turn >= 10 => {
                return self.win(Corp, "missionDeadline");
            }
            Seal if self.corp.points >= 4 => Corp,
            Seal if end == Some(Corp) && self.turn >= 8 => {
                return self.win(Runner, "missionDeadline");
            }
            _ => return,
        };
        self.win(win, "missionComplete");
    }
}

#[cfg(test)]
mod tests;
