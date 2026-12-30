//! The public objective changes the value of protecting or scoring at a
//! particular site. Ordinary defense pricing still determines affordability.
use super::*;
use trace7_rules::mission::{MissionView, Progress};

fn protected(m: &MissionView, site: &Server) -> bool {
    if remote(site) {
        return false;
    }
    match m.progress {
        Progress::Terms(..) => site.id == "rd",
        Progress::License(..) => site.id == "hq",
        Progress::Photo(_) | Progress::Seal(..) => site.id == "archives",
        Progress::Receipt([n]) => site.id == "archives" || (n == 0 && site.id == "hq"),
        Progress::Vault(..) | Progress::Clinic(..) | Progress::Renew(..) => {
            m.targets.contains(&site.id)
        }
        _ => false,
    }
}

impl Seat<'_> {
    /// A public objective can give an otherwise empty server a value.
    /// The normal live rez policy still checks reachability and spending.
    pub(super) fn defense_objective(
        &self,
        site: &Server,
        ice: &Seen,
        action: &Offer,
    ) -> Option<i64> {
        if self
            .view
            .heist
            .as_ref()
            .is_some_and(|raid| raid.targets.contains(&site.id))
        {
            return Some(250);
        }
        let mission = self.view.mission.as_ref()?;
        if protected(mission, site) {
            return Some(250);
        }
        (matches!(mission.progress, Progress::Fraud(0..=2, _))
            && (ice.encounter_tag().is_some()
                || ice.forecast_rows(None).iter().any(|r| r.effect.tag)
                || action
                    .rez
                    .ice
                    .iter()
                    .any(|effect| matches!(effect, trace7_rules::observation::IceRez::Tag(1..)))))
        .then_some(200)
    }

    pub(crate) fn mission_defense(&self, a: &Offer) -> Option<i64> {
        let m = self.view.mission.as_ref()?;
        let id = a.id.map(|p| p.name());
        let ice = printed(a).is_some_and(|c| c.kind == Kind::Ice);
        let attacked = self.view.run.as_ref().map(|r| self.server(&r.server));
        let roots = || self.view.servers.iter().flat_map(|s| &s.root);
        let hold = matches!(m.progress, Progress::Vault(..) | Progress::Clinic(..));
        if matches!(m.progress, Progress::Seal(..)) {
            let wanted = (4 - self.view.corp.points).min(2);
            match a.kind {
                OfferKind::Play if id == Some("hedge_fund") && self.credits <= 6 => {
                    return Some(220);
                }
                OfferKind::Play if ice && self.credits < 6 && roots().any(agenda) => {
                    return Some(0);
                }
                OfferKind::Draw
                    if self.view.corp.deck > 4
                        && self.hand.len() as i64 <= self.view.corp.limit
                        && !self.hand.iter().any(|p| {
                            i64::from(printed(p).and_then(|p| p.points).unwrap_or(0)) >= wanted
                        })
                        && !roots().any(agenda) =>
                {
                    return Some(71);
                }
                _ => (),
            }
        }
        if let Progress::Fraud(0..=2, _) = m.progress {
            match (a.kind, id) {
                (OfferKind::Play, Some("public_trail")) => return Some(150),
                (OfferKind::Play, Some("oppo_research")) => return Some(210),
                _ => (),
            }
        }
        if hold && matches!(a.kind, OfferKind::Draw | OfferKind::Credit | OfferKind::Rez) {
            let site = self.server(m.targets.first()?);
            let need = self.guard(site, i64::MAX / 2).paid;
            match a.kind {
                OfferKind::Credit if self.credits < need => return Some(79),
                OfferKind::Draw
                    if self.view.corp.deck > 4
                        && site.ice.len() < 3
                        && self.credits >= need
                        && !self
                            .hand
                            .iter()
                            .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Ice)) =>
                {
                    return Some(78);
                }
                OfferKind::Rez
                    if attacked.is_some_and(|s| s.id != site.id)
                        && self.credits - a.rez_pool_cost() < need =>
                {
                    return Some(0);
                }
                _ => (),
            }
        }
        if a.kind != OfferKind::Play {
            return None;
        }
        let name = a.server.as_deref()?;
        let site = self.server(name);
        if agenda(a) {
            let bonus = match m.progress {
                Progress::Line(_) if !site.ice.is_empty() => 60,
                Progress::Ballots(_) if name == "new" || m.targets.contains(&site.id) => 50,
                Progress::Fraud(_, 0) => {
                    if id == Some("tomorrows_headline") {
                        50
                    } else {
                        10
                    }
                }
                Progress::Seal(..) => 10 * i64::from(printed(a)?.points.unwrap_or(0)),
                _ => return None,
            };
            let normal = self.corp_play(a, printed(a)?, rules(a)?);
            return Some(if normal > 0 { normal + bonus } else { normal });
        }
        if !ice {
            return None;
        }
        if matches!(m.progress, Progress::Seal(..)) && matches!(name, "rd" | "hq") {
            return Some(0);
        }
        let primary = protected(m, site);
        let signing = matches!(m.progress, Progress::Envelopes(_)) && m.targets.contains(&site.id);
        let ballot = matches!(m.progress, Progress::Ballots(_))
            && m.targets.contains(&site.id)
            && !site
                .root
                .iter()
                .any(|p| printed(p).is_some_and(|f| f.kind == Kind::Asset));
        if !primary && !signing && !ballot {
            return (matches!(m.progress, Progress::Ballots(_))
                && remote(site)
                && !m.targets.contains(&site.id))
            .then_some(0);
        }
        let hard = self.level == ARCHITECT;
        let easy = self.level == APPRENTICE;
        let depth = if hold {
            5
        } else if easy || signing {
            1
        } else if ballot || hard {
            3
        } else {
            2
        };
        if site.ice.len() >= depth {
            return Some(0);
        }
        let guard = self.guard(site, i64::MAX / 2);
        let card = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
        let threat = self.install_threat(card, site);
        let short = (defense::fee(card) + guard.paid - self.credits - self.clicks).max(0);
        let base = if hold {
            130
        } else if primary {
            if easy { 60 } else { 100 }
        } else if signing {
            if matches!(m.progress, Progress::Envelopes([2])) {
                170
            } else {
                130
            }
        } else {
            74
        };
        let covered = if guard.stop && !hold {
            if matches!(m.progress, Progress::Seal(..)) && site.ice.len() == 1 {
                20
            } else {
                40
            }
        } else {
            0
        };
        let duplicate = site.ice.iter().any(|p| p.id == a.id);
        Some(
            base + (threat * 3.7).round() as i64
                - short * 6
                - covered
                - 20 * i64::from(duplicate)
                - 11 * site.ice.len() as i64,
        )
    }
}
