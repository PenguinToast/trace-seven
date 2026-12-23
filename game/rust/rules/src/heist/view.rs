//! A projection contains only public site progress and intel learned by
//! this Runner. Never serialize the opening, guards or attempt as the view.
use super::*;
use serde_json::{Value, json};

impl Game {
    pub fn heist_view(&self, private: bool) -> Option<Value> {
        let raid = self.heist.as_ref()?;
        let attempt = raid.attempt();
        let job = raid.job();
        let mut view = json!({
            "job":job, "edition":trace7_heist::EDITION,"boardCards":true,
            "progress":raid.progress,"targets":raid.targets(self),"pushing":false,
            "bonus":self.winner==Some(Side::Runner) && attempt.bonus,
            "systems":systems::system_view(self),"intel":[]
        });
        if job != Job::Hq {
            view["scouted"] = json!(raid.scouted);
        }
        if let Some(site) = attempt.route.current() {
            if let Some(contract) = site.contract {
                view["contract"] = json!(contract);
            }
            if let Some(t) = &raid.target {
                if let Some(prize) = site.prize() {
                    view["systemTarget"] =
                        json!({"id":prize.id,"lane":prize.lane,"status":t.status});
                } else {
                    view["project"] = json!(t.status);
                    if t.status == Status::Remote1
                        && let Some(p) = self.piece(t.uid)
                        && p.advancement > 0
                    {
                        view["projectAdvancement"] = p.advancement.into();
                    }
                }
            }
        }
        if let Some(payout) = raid.payout {
            view["payload"] = json!(payout);
        }
        if private {
            view["intel"] = json!(raid.seen);
            if job == Job::Hq {
                if let Some(plan) = attempt.dossier.plan {
                    view["plan"] = json!(plan);
                }
                if attempt.tracks_central_runs() {
                    view["centralRuns"] = ["hq", "rd", "archives"]
                        .into_iter()
                        .filter(|s| self.successful.servers().iter().any(|site| site == s))
                        .map(Value::from)
                        .collect();
                }
            }
            if let Some(setup) = &raid.setup {
                for site in setup.known.iter().chain(&raid.scouted) {
                    let guard = match site {
                        Central::Hq => {
                            view["plan"] = json!(setup.profile.plan);
                            setup.guards.hq
                        }
                        Central::Rd => {
                            view["ice"] = json!(setup.profile.ice);
                            setup.guards.rd
                        }
                    };
                    view["scouts"][site.name()] = json!(guard);
                }
            }
        }
        Some(view)
    }
}
