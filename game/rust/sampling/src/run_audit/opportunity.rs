//! One denominator per Runner turn, including turns without a target.
use super::Choice;
use trace7_rules::{Occurrence as Fact, Side};

#[derive(Debug, PartialEq, Eq)]
pub struct OpportunitySite {
    pub server: String,
    pub ice: usize,
    pub rezzed: usize,
    pub advancement: i64,
    pub attempts: usize,
    pub accesses: usize,
    pub steals: usize,
    pub stolen_points: i16,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct FollowingTurn {
    pub scores: usize,
    pub points: i16,
    pub servers: Vec<Option<String>>,
    pub complete: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub turn: u32,
    pub step: usize,
    pub clicks: i64,
    pub credits: i64,
    pub first: Choice,
    pub sites: Vec<OpportunitySite>,
    pub next_corp: Option<FollowingTurn>,
}

impl Opportunity {
    pub(super) fn record(&mut self, event: &Fact) {
        if let Fact::Turn { side, turn } = event
            && *turn == self.turn + 1
        {
            if *side == Side::Corp {
                self.next_corp = Some(FollowingTurn::default());
            } else if let Some(next) = &mut self.next_corp {
                next.complete = true;
            }
        } else if let Some(next) = &mut self.next_corp {
            if !next.complete
                && let Fact::Scored {
                    side: Side::Corp,
                    from,
                    points,
                    ..
                } = event
            {
                next.scores += 1;
                next.points += points;
                next.servers
                    .push(from.origin(Side::Corp).map(str::to_owned));
            }
        } else {
            for site in &mut self.sites {
                match event {
                    Fact::RunStarted { server, .. } if *server == site.server => site.attempts += 1,
                    Fact::Accessed { from, .. } if *from == site.server => site.accesses += 1,
                    Fact::Scored {
                        side: Side::Runner,
                        from,
                        points,
                        ..
                    } if from.origin(Side::Corp) == Some(&site.server) => {
                        site.steals += 1;
                        site.stolen_points += points;
                    }
                    _ => {}
                }
            }
        }
    }
}
