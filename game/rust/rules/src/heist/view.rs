//! A projection contains only public site progress and intel learned by
//! this Runner. Never serialize the opening, guards or attempt as the view.
use super::*;
use std::collections::BTreeMap;
use trace7_heist::{Contact, Ice, opponent::Plan};

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SystemTarget {
    pub id: PrintId,
    pub lane: &'static str,
    pub status: Status,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeistView<'a> {
    pub job: Job,
    pub edition: u8,
    pub board_cards: bool,
    pub progress: u8,
    pub targets: Vec<&'a str>,
    pub pushing: bool,
    pub bonus: bool,
    pub systems: SystemsView<'a>,
    pub intel: &'a [PrintId],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scouted: Option<&'a [Central]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub contract: Option<Contact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_target: Option<SystemTarget>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_advancement: Option<i16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<Payload>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ice: Option<Ice>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub central_runs: Option<Vec<&'static str>>,
    /// A missing key is unscouted. A present key with no guard is known empty.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub scouts: BTreeMap<Central, Option<PrintId>>,
}

impl Game {
    pub fn heist_view(&self, private: bool) -> Option<HeistView<'_>> {
        let raid = self.heist.as_ref()?;
        let attempt = raid.attempt();
        let job = raid.job();
        let site = attempt.route.current();
        let mut view = HeistView {
            job,
            edition: trace7_heist::EDITION,
            board_cards: true,
            progress: raid.progress,
            targets: raid.targets(self),
            pushing: false,
            bonus: self.winner == Some(Side::Runner) && attempt.bonus,
            systems: systems::system_view(self),
            intel: &[],
            scouted: (job != Job::Hq).then_some(raid.scouted.as_slice()),
            contract: site.and_then(|s| s.contract),
            system_target: None,
            project: None,
            project_advancement: None,
            payload: raid.payout,
            plan: None,
            ice: None,
            central_runs: None,
            scouts: BTreeMap::new(),
        };
        if let (Some(site), Some(target)) = (site, &raid.target) {
            if let Some(prize) = site.prize() {
                view.system_target = Some(SystemTarget {
                    id: prize.id,
                    lane: prize.lane,
                    status: target.status,
                });
            } else {
                view.project = Some(target.status);
                if target.status == Status::Remote1
                    && let Some(p) = self.piece(target.uid)
                    && p.advancement > 0
                {
                    view.project_advancement = Some(p.advancement);
                }
            }
        }
        if !private {
            return Some(view);
        }
        view.intel = &raid.seen;
        if job == Job::Hq {
            view.plan = attempt.dossier.plan;
            if attempt.tracks_central_runs() {
                view.central_runs = Some(
                    ["hq", "rd", "archives"]
                        .into_iter()
                        .filter(|s| {
                            self.this_turn
                                .successful
                                .servers()
                                .iter()
                                .any(|site| site == s)
                        })
                        .collect(),
                );
            }
        }
        if let Some(setup) = &raid.setup {
            for site in setup.known.iter().chain(&raid.scouted) {
                let guard = match site {
                    Central::Hq => {
                        view.plan = Some(setup.profile.plan);
                        setup.guards.hq
                    }
                    Central::Rd => {
                        view.ice = Some(setup.profile.ice);
                        setup.guards.rd
                    }
                };
                view.scouts.insert(*site, guard);
            }
        }
        Some(view)
    }
}
