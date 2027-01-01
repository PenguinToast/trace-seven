//! The active breach, not the remaining board, determines which site
//! counts. A removed remote and a replacement breach must not be confused.
use super::*;
use trace7_heist::Job::*;

impl Raid {
    fn route(&self) -> &'static [&'static str] {
        match self.job() {
            Warehouse => &["archives", "hq"],
            Skyhook => &["rd", "hq", "rd"],
            Sluice => &["remote", "archives"],
            _ => &[],
        }
    }
    fn complete(&self) -> bool {
        self.progress
            >= match self.job() {
                Hq => return false,
                Exchange => 6,
                Skyhook | Switchyard => 3,
                _ => 2,
            }
    }
    fn missing(&self) -> impl Iterator<Item = &'static str> + '_ {
        [Central::Hq, Central::Rd]
            .into_iter()
            .filter(|s| !self.scouted.contains(s))
            .map(Central::name)
    }

    pub(super) fn targets<'a>(&self, g: &'a Game) -> Vec<&'a str> {
        if g.is_finished() || self.job() == Hq {
            return vec![];
        }
        if self.audit() {
            let lane = match self.target.as_ref().map(|t| t.status) {
                Some(Status::Remote1) => Some("remote1"),
                Some(Status::Archives) => Some("archives"),
                _ => None,
            };
            return self.missing().chain(lane).collect();
        }
        if self.complete() {
            return vec![];
        }
        let remotes = || {
            g.servers
                .iter()
                .map(|s| s.id.as_str())
                .filter(|s| !run::central(s))
        };
        if let Some(&next) = self.route().get(usize::from(self.progress)) {
            return if next == "remote" {
                remotes().collect()
            } else {
                vec![next]
            };
        }
        match self.job() {
            Switchyard => self
                .missing()
                .chain((!self.archives_hit).then_some("archives"))
                .collect(),
            Exchange => vec!["hq", "rd"],
            Vault => remotes()
                .filter(|&s| Some(s) != self.first.as_deref())
                .collect(),
            Lab if self.lab_turn != g.turn => vec!["rd"],
            Relay => ["hq", "rd"]
                .into_iter()
                .filter(|&s| Some(s) != self.first.as_deref())
                .collect(),
            // A hidden discard might be an agenda. Never derive a hint
            // from the type of a card that the Runner cannot see.
            Evidence => g
                .servers
                .iter()
                .filter(|s| {
                    matches!(s.id.as_str(), "hq" | "rd")
                        || s.root_slots().next().is_some()
                        || (s.id == "archives"
                            && g.corp
                                .discard
                                .iter()
                                .any(|p| !p.faceup || p.id.card().kind == Kind::Agenda))
                })
                .map(|s| s.id.as_str())
                .collect(),
            _ => vec![],
        }
    }

    fn breached(&mut self, server: &str, active: Side, turn: u32) {
        if self.job() == Hq {
            return;
        }
        if let Some(central) = match server {
            "hq" => Some(Central::Hq),
            "rd" => Some(Central::Rd),
            _ => None,
        } && !self.scouted.contains(&central)
        {
            self.scouted.push(central);
            if let Some(setup) = &self.setup {
                Arc::make_mut(&mut self.attempt).report(setup, &self.scouted);
            }
            if self.audit() {
                self.progress = self.scouted.len() as u8;
            }
        }
        if self.complete() {
            return;
        }
        if let Some(&next) = self.route().get(usize::from(self.progress)) {
            if next == server || (next == "remote" && !run::central(server)) {
                self.progress += 1;
            }
            return;
        }
        match self.job() {
            Vault if !run::central(server) && self.first.as_deref() != Some(server) => {
                self.first = Some(server.to_owned());
                self.progress += 1;
            }
            Relay
                if active == Side::Runner
                    && matches!(server, "hq" | "rd")
                    && self.first.as_deref() != Some(server) =>
            {
                self.first = Some(server.to_owned());
                self.progress += 1;
            }
            Lab if server == "rd" && self.lab_turn != turn => {
                self.lab_turn = turn;
                self.progress += 1;
            }
            Switchyard => {
                self.archives_hit |= server == "archives";
                self.progress = self.scouted.len() as u8 + u8::from(self.archives_hit);
            }
            _ => (),
        }
    }

    pub(crate) fn secured_audit(&self) -> bool {
        self.audit()
            && self.complete()
            && self
                .target
                .as_ref()
                .is_some_and(|t| t.status == Status::Stolen)
    }
    fn reward(&mut self, payout: Payload) {
        self.payout = Some(payout);
        let attempt = Arc::make_mut(&mut self.attempt);
        attempt.bonus = true;
        attempt.payload = Some(payout);
    }
}

impl Game {
    pub(crate) fn begin_raid_breach(&mut self, server: &str) -> Result<usize> {
        let Some(raid) = &mut self.heist else {
            return Ok(0);
        };
        raid.breaching = Some(server.to_owned());
        systems::breach(self, server)
    }

    pub(crate) fn raid_access(&mut self, uid: Uid) {
        if self.heist.is_none() {
            return;
        }
        let Some(id) = self.piece(uid).map(|p| p.id) else {
            return;
        };
        if let Some(raid) = &mut self.heist {
            raid.observe(id);
            if raid.job() == Exchange
                && !raid.complete()
                && matches!(raid.breaching.as_deref(), Some("hq" | "rd"))
            {
                raid.progress += 1;
            }
        }
    }

    pub(crate) fn complete_raid_breach(&mut self) {
        if let Some(raid) = &mut self.heist
            && let Some(server) = raid.breaching.take()
        {
            let known = raid.scouted.len();
            raid.breached(&server, self.active, self.turn);
            if raid.scouted.len() != known {
                self.disclose();
            }
        }
    }

    // On an immediate points victory there is no ordinary run-end or
    // subsequent payout prompt. The Audit defaults to publication.
    pub(crate) fn winning_raid_breach(&mut self) {
        if self.heist.as_ref().is_some_and(Raid::audit) {
            self.complete_raid_breach();
            if let Some(raid) = &mut self.heist
                && raid.secured_audit()
                && raid.payout.is_none()
            {
                raid.reward(Payload::Publish);
            }
        }
    }

    pub(crate) fn raid_exit(&mut self) {
        let Some(raid) = &self.heist else { return };
        if self.is_finished() || !raid.complete() {
            return;
        }
        if raid.secured_audit() {
            self.phase = Phase::RaidPayout;
            self.side = Side::Runner;
            self.passed = false;
            self.combined = false;
        } else {
            self.win(
                Side::Runner,
                if raid.attempt.bonus {
                    "bonusSecured"
                } else {
                    "jobComplete"
                },
            );
        }
    }

    pub(crate) fn choose_payout(&mut self, payload: Payload) -> Result<()> {
        let raid = self
            .heist
            .as_mut()
            .filter(|r| r.secured_audit())
            .ok_or("No Audit payout")?;
        raid.reward(payload);
        self.win(Side::Runner, "bonusSecured");
        Ok(())
    }

    pub(crate) fn end_raid_turn(&mut self) -> Result<()> {
        if self.heist.is_none() || self.active != Side::Runner {
            return Ok(());
        }
        systems::end_turn(self)?;
        if let Some(raid) = &mut self.heist {
            match raid.job() {
                Evidence => self.raid_exit(),
                Relay if self.turn >= 3 => self.win(Side::Corp, "lockdown"),
                Relay => {
                    raid.progress = 0;
                    raid.first = None;
                }
                _ => (),
            }
        }
        Ok(())
    }
}
