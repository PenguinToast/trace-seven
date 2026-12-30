//! A vote stores an edge, not either player's description of it.
use super::{ARCHIVE, DecisionPoint, ManualMatch, Point, Proposal, Result, SIDES, Side};
use serde_json::{Value, json};
use trace7_live::manual::view;

pub(in super::super) struct Review {
    points: [DecisionPoint; 2],
    board: Value,
}

impl Review {
    pub(super) fn new(before: &ManualMatch, point: &Point) -> Result<Self> {
        let decision = point.decision.as_ref().ok_or(ARCHIVE)?;
        let points = SIDES.map(|side| {
            if side == decision.by {
                point.info(decision, side)
            } else {
                decision.info(point.parent, side)
            }
        });
        let g = before.trusted_game();
        let mut parts = vec![];
        if let Some(run) = &g.run
            && g.servers.iter().any(|s| s.id == run.server)
        {
            parts.push(json!({"key":"@join","args":{"separator":" ","0":{"key":"Run on"},"1":view::server_message(&run.server)}}));
        }
        parts.push(json!({"key":"Corp {0}₡","args":{"0":g.corp.credits}}));
        parts.push(json!({"key":"Runner {0}₡","args":{"0":g.runner.credits}}));
        Ok(Self {
            points,
            board: super::super::transcript::join(parts),
        })
    }

    pub(in super::super) fn for_seat(&self, vote: &Proposal, side: Side) -> Value {
        let count = vote.count;
        let distance = if count == 1 {
            "{0} decision back"
        } else {
            "{0} decisions back"
        };
        json!({"to":vote.to,"proposal":vote.proposal,"count":count,"by":vote.by,
            "point":self.points[side as usize],"contextMessages":{
                "distance":{"key":distance,"args":{"0":count}},
                "board":self.board}})
    }
}

#[cfg(test)]
impl Review {
    pub(in super::super) fn from_menu(before: &ManualMatch, after: &mut Point, index: usize) {
        let side = before.trusted_game().side;
        let choice = super::super::plan::Choice::single(before, side, index).unwrap();
        after.decision = Some(
            super::Command::select(&choice)
                .unwrap()
                .describe(side, before, None),
        );
        after.review = Some(Box::new(Self::new(before, after).unwrap()));
    }
}
