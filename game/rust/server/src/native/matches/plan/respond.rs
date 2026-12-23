//! Between-click priority is an off-turn *decision*, unlike preparation
//! for a future paid window. A live request races the active player's click
//! under the same branch, head and seat lock as any other action.
use super::super::{Input, Timing, signing_key};
use super::{Action, INVALID, ManualMatch, Match, Plan, Request, Result, Side, Submission};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde_json::Value;
use subtle::ConstantTimeEq;
use trace7_entropy::tag;
use trace7_live::manual::{Game, view};

impl Match {
    pub(in super::super) fn can_respond(&self) -> bool {
        self.option("room").is_string()
            && self.allow_turn_pass()
            && self.winner.is_none()
            && self.rewind.is_none()
    }

    fn response_menu(
        &self,
        game: &ManualMatch,
        timing: &Timing,
        side: Side,
    ) -> Option<Vec<(Action, Value)>> {
        let state = game.trusted_game();
        if !self.can_respond()
            || !state.combined()
            || state.side == side
            || !timing.can_request(side)
        {
            return None;
        }
        // The combined window is still open. Forecast only the responding
        // seat's paid options, never any of the active seat's click actions.
        let mut preview = state.clone();
        preview.reopen_response(side).ok()?;
        preview.side = side;
        preview.passed = true;
        Some(
            preview
                .actions()
                .into_iter()
                .filter(|a| *a != Action::Continue)
                .map(|a| {
                    let mut row = view::action(&preview, &a);
                    row["key"] = self.response_key(&preview, &a, &row).into();
                    (a, row)
                })
                .collect(),
        )
    }

    fn response_key(&self, g: &Game, action: &Action, row: &Value) -> String {
        let terms = serde_json::to_vec(&(
            action,
            &row["mode"],
            &row["creditCost"],
            &row["clickCost"],
            &row["gripPump"],
        ))
        .expect("typed response terms");
        let sig = tag(
            signing_key(),
            b"respond",
            &[
                self.id.as_bytes(),
                &self.branch.to_be_bytes(),
                &self.head.to_be_bytes(),
                g.side.name().as_bytes(),
                &terms,
            ],
        );
        format!("respond/{}.{}", self.head, URL_SAFE_NO_PAD.encode(sig))
    }

    pub(in super::super) fn expose_responses(
        &self,
        game: &ManualMatch,
        timing: &Timing,
        side: Side,
        out: &mut Value,
    ) {
        if let Some(options) = self.response_menu(game, timing, side) {
            // An empty list still permits an explicit request for priority.
            out["responses"] = Value::Array(options.into_iter().map(|(_, row)| row).collect());
        }
    }
}

impl Request<'_> {
    pub(in super::super) fn response(
        self,
        m: &Match,
        game: &ManualMatch,
        timing: &Timing,
        side: Side,
    ) -> Result<Input<'static>> {
        let options = m.response_menu(game, timing, side).ok_or(INVALID)?;
        if self.key == "respond" && matches!(self.submission, Submission::Direct(Plan::Single)) {
            return Ok(Input::Respond(None, None));
        }
        let mut selected = options.into_iter().filter(|(_, a)| {
            a["key"]
                .as_str()
                .is_some_and(|k| bool::from(k.as_bytes().ct_eq(self.key.as_bytes())))
        });
        let (action, offer) = selected.next().ok_or(INVALID)?;
        if selected.next().is_some() {
            return Err(INVALID.into());
        }
        let payment = match self.submission {
            Submission::Direct(Plan::Single) => None,
            Submission::Direct(Plan::Grip(selection)) if side == Side::Runner => {
                Some(selection.payment(game, &offer)?)
            }
            _ => return Err(INVALID.into()),
        };
        Ok(Input::Respond(Some(action), payment))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Side::{Corp, Runner};
    use serde_json::json;

    #[test]
    fn only_one_responder_can_claim_a_combined_window_and_the_key_names_the_copy() {
        crate::native::KEY.get_or_init(|| [42; 32]);
        let mut m: Match = serde_json::from_value(json!({
            "id":"response","title":"Response","seed":"seed","at":10,"room":"abc",
            "revision":7,"branch":1,"head":7,"score":null,"seats":{}
        }))
        .unwrap();
        let mut game = ManualMatch::from_puzzle(&json!({
            "id":"response","side":"runner","target":{"kind":"points"},"clicks":3,
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,"deck":["hedge_fund"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":5},
            "servers":[{"id":"remote1","root":["nico_campaign"]},{"id":"remote2","root":["nico_campaign"]}]
        })).unwrap();
        let mut timing = Timing::smart();
        timing.configure(&mut game);
        game.combine().unwrap();
        let offers = m.response_menu(&game, &timing, Corp).unwrap();
        assert!(m.response_menu(&game, &timing, Runner).is_none());
        assert_eq!(offers.len(), 2);
        assert_ne!(offers[0].1["key"], offers[1].1["key"]);
        let frame = json!({"key":offers[1].1["key"]});
        let request = |m: &Match, side| {
            Request::parse(side, &frame)
                .unwrap()
                .response(m, &game, &timing, side)
        };
        assert!(request(&m, Runner).is_err());
        m.branch += 1;
        assert!(request(&m, Corp).is_err());
        m.branch -= 1;
        m.head += 1;
        assert!(request(&m, Corp).is_err());
        m.head -= 1;
        let mut stopped = game.clone();
        let mut alternate = timing.clone();
        alternate.respond(&mut stopped, Corp, None).unwrap();
        assert_eq!(stopped.trusted_game().side, Corp);
        assert_eq!(stopped.trusted_game().corp.credits, 10);
        assert!(m.response_menu(&stopped, &alternate, Corp).is_none());
        let Input::Respond(Some(play), None) = request(&m, Corp).unwrap() else {
            panic!()
        };
        let Action::Rez { uid, cost } = play else {
            panic!()
        };
        assert_eq!(
            uid,
            game.trusted_game().server("remote2").unwrap().root[0].uid
        );
        timing.respond(&mut game, Corp, Some(play)).unwrap();
        assert_eq!(game.trusted_game().corp.credits, 10 - cost);
        assert!(game.trusted_game().piece(uid).unwrap().rezzed);
        assert!(!game.trusted_game().server("remote1").unwrap().root[0].rezzed);
        assert_eq!(game.trusted_game().runner.clicks, 3);
        assert!(m.response_menu(&game, &timing, Corp).is_none());
    }
}
