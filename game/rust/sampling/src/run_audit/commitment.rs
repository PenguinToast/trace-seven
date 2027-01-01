//! Pre-run evidence is restricted to a single observation. Record every
//! legal target now, then keep just the declared server when the run begins.
use super::{Opportunity, OpportunitySite, RunAudit};
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Kind, PrintId, Side,
    observation::{Card, Observation, Offer, Server},
};

#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub id: PrintId,
    pub strength: Option<i64>,
    pub virus: i64,
    pub power: i64,
}

fn programs(rig: &[Card], out: &mut Vec<Program>) {
    for card in rig {
        if let Some(id) = card.id.filter(|id| id.card().kind == Kind::Program) {
            out.push(Program {
                id,
                strength: card.strength,
                virus: card.counters.virus,
                power: card.counters.power,
            });
        }
        programs(&card.hosted, out);
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Defense {
    pub id: PrintId,
    pub strength: Option<i64>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Site {
    pub server: String,
    pub ice: usize,
    pub roots: usize,
    pub advancement: i64,
    pub rezzed: Vec<Defense>,
}

impl From<&Server> for Site {
    fn from(s: &Server) -> Self {
        Self {
            server: s.id.clone(),
            ice: s.ice.len(),
            roots: s.root_contents().count(),
            advancement: s
                .root_contents()
                .map(|p| p.counters.advancement)
                .max()
                .unwrap_or(0),
            rezzed: s
                .ice
                .iter()
                .filter(|p| p.rezzed)
                .filter_map(|p| {
                    Some(Defense {
                        id: p.id?,
                        strength: p.strength,
                    })
                })
                .collect(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Choice {
    pub kind: OfferKind,
    pub id: Option<PrintId>,
    pub server: Option<String>,
}

impl From<&Offer> for Choice {
    fn from(offer: &Offer) -> Self {
        Self {
            kind: offer.kind,
            id: offer.id,
            server: offer.server.clone(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Commitment {
    pub step: usize,
    pub action: usize,
    pub turn: u32,
    pub choice: Choice,
    pub rd_known_top: Option<PrintId>,
    pub rd_retained: bool,
    pub rd_succeeded: bool,
    pub clicks: i64,
    pub credits: i64,
    pub corp_credits: i64,
    pub grip: usize,
    pub tags: i64,
    pub programs: Vec<Program>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Before {
    pub commitment: Commitment,
    pub target: Site,
}

impl RunAudit {
    pub(super) fn commit(&mut self, v: &Observation, offer: &Offer) {
        let mut rig = Vec::new();
        programs(&v.rig, &mut rig);
        let sites: Vec<Site> = v.servers.iter().map(Site::from).collect();
        if v.runner.clicks > 0 {
            self.summary.actions += 1;
            if v.active == Side::Runner
                && self
                    .summary
                    .opportunities
                    .last()
                    .is_none_or(|row| row.turn != v.turn)
            {
                let eligible = sites.iter().filter(|s| {
                    s.server.starts_with("remote")
                        && s.ice > 0
                        && s.advancement > 0
                        && v.offers.iter().any(|a| {
                            a.kind == OfferKind::Run && a.server.as_ref() == Some(&s.server)
                        })
                });
                self.summary.opportunities.push(Opportunity {
                    turn: v.turn,
                    step: self.step,
                    clicks: v.runner.clicks,
                    credits: v.runner.credits,
                    first: offer.into(),
                    sites: eligible
                        .map(|s| OpportunitySite {
                            server: s.server.clone(),
                            ice: s.ice,
                            rezzed: s.rezzed.len(),
                            advancement: s.advancement,
                            attempts: 0,
                            accesses: 0,
                            steals: 0,
                            stolen_points: 0,
                        })
                        .collect(),
                    next_corp: None,
                });
            }
        }
        self.committed = Some((
            Commitment {
                step: self.step,
                action: self.summary.actions,
                turn: v.turn,
                choice: offer.into(),
                rd_known_top: self.knowledge.top(),
                rd_retained: self.retained.is_some(),
                rd_succeeded: v.central_runs.iter().any(|s| s == "rd"),
                clicks: v.runner.clicks,
                credits: v.runner.credits,
                corp_credits: v.corp.credits,
                grip: v.runner.hand_size,
                tags: v.runner.tags,
                programs: rig,
            },
            sites,
        ));
    }
}
