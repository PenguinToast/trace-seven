//! Evaluate the public objective on top of ordinary passage and payment
//! planning. Route rewards use hundredths and menu priorities use tenths.
use super::*;
use trace7_rules::mission::Progress;

impl Seat<'_> {
    /// Terms rewards one R&D breach per turn. Quoting the visible route
    /// here keeps an activated run from outranking the credits it needs.
    pub(super) fn fund_objective(&self) -> Option<usize> {
        if self.view.phase != "action"
            || self.view.run.is_some()
            || !matches!(self.view.mission.as_ref()?.progress, Progress::Terms(_, 0))
        {
            return None;
        }
        let site = self.server("rd");
        let cost = site
            .ice
            .iter()
            .filter(|p| p.rezzed && p.subs.iter().any(|row| row.effect.end.is_some()))
            .try_fold(0, |n, p| Some(n + self.layer_cost(p).map(|q| q.total())?))?;
        if self.credits >= cost {
            return None;
        }
        self.view
            .offers
            .iter()
            .position(|a| a.kind == OfferKind::Credit && !a.secondary && !a.early_answer)
    }

    pub(super) fn mission_reward(&self, site: &Server, via: Option<PrintId>) -> Option<i64> {
        let mission = self.view.mission.as_ref()?;
        let event = via.map(|id| id.name());
        let trashable = |p: &Seen| {
            p.print()
                .and_then(|id| self.trash_price(p, id, true))
                .is_some_and(|n| n <= self.credits)
        };
        if event == Some("pinhole_threading")
            && matches!(mission.progress, Progress::Envelopes(_))
            && self.view.servers.iter().any(|s| {
                s.id != site.id
                    && mission.targets.contains(&s.id)
                    && s.root_contents().any(trashable)
            })
        {
            return Some(2000);
        }
        if matches!(
            event,
            Some(
                "pinhole_threading"
                    | "chastushka"
                    | "stargate"
                    | "maintenance_access"
                    | "clean_getaway"
            )
        ) || !mission.targets.contains(&site.id)
        {
            return None;
        }
        let easy = self.level == APPRENTICE;
        let hard = self.level == ARCHITECT;
        Some(match mission.progress {
            Progress::Receipt(_) => 1700,
            Progress::Terms(_, 0) => 1400,
            Progress::License(points, 0, _) => {
                if points >= 2 {
                    1800
                } else {
                    680
                }
            }
            Progress::Photo([n]) if n >= 7 => 2400,
            Progress::Renew(_, _, _, points) => {
                if site.id == "archives" && points < 3 {
                    600
                } else {
                    1200
                }
            }
            Progress::Envelopes(_)
                if site
                    .root_contents()
                    .any(|p| p.id.is_none() || agenda(p) || trashable(p)) =>
            {
                1300
            }
            progress @ (Progress::Line(_) | Progress::Ballots(_))
                if (matches!(progress, Progress::Ballots(_)) || !site.ice.is_empty())
                    && site.root_contents().any(|p| {
                        p.id.is_none() && self.memory.knowledge.known_root(&p.uid).is_none()
                    }) =>
            {
                if easy {
                    500
                } else {
                    1000
                }
            }
            Progress::Vault(_, breaches)
            | Progress::Clinic(_, breaches)
            | Progress::Seal(_, breaches) => {
                let visits = self.memory.runs.visits(&site.id);
                if (easy && visits > 0) || (!hard && visits >= 2) {
                    return None;
                }
                if breaches == 2 {
                    2400
                } else if hard {
                    1200
                } else {
                    800
                }
            }
            _ => return None,
        })
    }

    pub(crate) fn mission_preparation(&self, action: &Offer) -> Option<i64> {
        let mission = self.view.mission.as_ref()?;
        let r = &self.view.runner;
        let id = action.id.map(|id| id.name());
        if let Progress::License(_, breached, _) = mission.progress {
            match action.kind {
                OfferKind::EndTurn if breached == 1 && r.tags == 0 && r.points >= 2 => {
                    return Some(500);
                }
                OfferKind::RemoveTag => return Some(360),
                OfferKind::Play
                    if id == Some("marjanah") && !self.rig().any(|p| p.id == action.id) =>
                {
                    return Some(91);
                }
                OfferKind::Draw
                    if r.deck > 0
                        && self.hand.len() < 4
                        && self.memory.runs.successful()
                        && r.tags == 0
                        && !(breached == 1 && r.points >= 2)
                        && self.view.corp.credits >= 5 =>
                {
                    return Some(120);
                }
                OfferKind::Ability
                    if id == Some("telework_contract")
                        && r.tags > 0
                        && r.credits < r.basic_remove_tag_cost() =>
                {
                    return Some(320);
                }
                OfferKind::Credit
                    if r.tags > 0
                        && r.credits < r.basic_remove_tag_cost()
                        && r.clicks > r.basic_remove_tag_cost() - r.credits =>
                {
                    return Some(300);
                }
                OfferKind::Draw
                    if r.tags > 0
                        && r.credits < r.basic_remove_tag_cost()
                        && self.hand.len() < 4 =>
                {
                    return Some(290);
                }
                _ => (),
            }
        }
        if self.level == APPRENTICE
            || mission.targets.is_empty()
            || !matches!(
                mission.progress,
                Progress::License(..)
                    | Progress::Terms(..)
                    | Progress::Renew(..)
                    | Progress::Photo([7..=usize::MAX])
            )
        {
            return None;
        }
        let walls = || {
            self.view
                .servers
                .iter()
                .filter(|s| mission.targets.contains(&s.id))
                .flat_map(|s| &s.ice)
                .filter(|p| {
                    p.id.is_some()
                        && p.subs.iter().any(|row| row.effect.end.is_some())
                        && self.row_price(p).is_none()
                })
        };
        walls().next()?;
        let missing_tool = |p: &Seen| {
            !self.rig().any(|b| b.id == p.id)
                && walls().any(|ice| self.breaker_price(p, ice).is_some())
        };
        if action.kind == OfferKind::Play
            && self
                .hand
                .iter()
                .any(|p| p.id == action.id && missing_tool(p))
        {
            return Some(95);
        }
        if self.hand.iter().any(missing_tool) {
            return (action.kind == OfferKind::Credit && r.credits < 6).then_some(73);
        }
        match action.kind {
            OfferKind::Play if id == Some("mutual_favor") => Some(105),
            OfferKind::Draw if r.deck > 0 && self.hand.len() as i64 <= r.limit + 1 => {
                Some(if matches!(mission.progress, Progress::Photo(_)) {
                    89
                } else {
                    57
                })
            }
            _ => None,
        }
    }
}
