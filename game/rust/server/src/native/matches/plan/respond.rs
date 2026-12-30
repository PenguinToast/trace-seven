//! Between-click priority is an off-turn *decision*, unlike preparation
//! for a future paid window. A live request races the active player's click
//! under the same branch, head and seat lock as any other action.
use super::super::{Input, Timing, signing_key, timing::Offer};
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

    pub(in super::super) fn response_menu(
        &self,
        game: &ManualMatch,
        timing: &Timing,
        side: Side,
    ) -> Option<Game> {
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
        Some(preview)
    }

    fn responses(&self, preview: &Game) -> impl Iterator<Item = (Action, Offer, String)> {
        preview
            .actions()
            .into_iter()
            .filter(|a| *a != Action::Continue)
            .map(|action| {
                let offer = Offer::new(preview, &action);
                let key = self.response_key(preview.side, offer);
                (action, offer, key)
            })
    }

    fn response_key(&self, side: Side, offer: Offer) -> String {
        let sig = tag(
            signing_key(),
            b"respond",
            &[
                self.id.as_bytes(),
                &self.branch.to_be_bytes(),
                &self.head.to_be_bytes(),
                side.name().as_bytes(),
                offer.bytes(),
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
        if let Some(preview) = self.response_menu(game, timing, side) {
            // An empty list still permits an explicit request for priority.
            out["responses"] = Value::Array(
                self.responses(&preview)
                    .map(|(action, _, key)| {
                        let mut row = view::action(&preview, &action);
                        row["key"] = key.into();
                        row
                    })
                    .collect(),
            );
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
    ) -> Result<Input> {
        let preview = m.response_menu(game, timing, side).ok_or(INVALID)?;
        if self.key == "respond" && matches!(self.submission, Submission::Direct(Plan::Single)) {
            return Ok(Input::Respond(None, None));
        }
        let mut selected = m
            .responses(&preview)
            .filter(|(_, _, key)| bool::from(key.as_bytes().ct_eq(self.key.as_bytes())));
        let (action, offer, _) = selected.next().ok_or(INVALID)?;
        if selected.next().is_some() {
            return Err(INVALID.into());
        }
        let payment = match self.submission {
            Submission::Direct(Plan::Single) => None,
            Submission::Direct(Plan::Grip(selection)) if side == Side::Runner => {
                Some(selection.payment(&preview, &action)?)
            }
            _ => return Err(INVALID.into()),
        };
        Ok(Input::Respond(Some((action, offer)), payment))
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
            "revision":7,"branch":1,"head":7,"score":{},"seats":crate::native::matches::test_seats()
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
        let mut out = json!({});
        m.expose_responses(&game, &timing, Corp, &mut out);
        let offers = out["responses"].as_array().unwrap();
        assert!(m.response_menu(&game, &timing, Runner).is_none());
        assert_eq!(offers.len(), 2);
        assert_ne!(offers[0]["key"], offers[1]["key"]);
        let frame = json!({"key":offers[1]["key"]});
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
        let Input::Respond(Some((play, offer)), None) = request(&m, Corp).unwrap() else {
            panic!()
        };
        let Action::Rez { uid, cost } = play else {
            panic!()
        };
        assert_eq!(
            uid,
            game.trusted_game().server("remote2").unwrap().root[0].uid
        );
        // An old tab cannot authorize a rez under different funding terms.
        // Even a previously delivered request must return to the Corp at
        // its window without charging or resolving that activation.
        let mut changed = game.clone();
        let mut policy = timing.clone();
        let payment = policy
            .preference(Corp, "stop/payment/always")
            .unwrap()
            .unwrap();
        policy
            .apply_private(&mut m, &mut changed, Corp, payment)
            .unwrap();
        assert!(
            Request::parse(Corp, &frame)
                .unwrap()
                .response(&m, &changed, &policy, Corp)
                .is_err()
        );
        policy.respond(&mut changed, Corp, Some(offer)).unwrap();
        assert!(changed.menu(Corp).contains(&play));
        assert_eq!(changed.trusted_game().corp.credits, 10);
        assert!(!changed.trusted_game().piece(uid).unwrap().rezzed);

        // A response can be delivered after a priority pass. Even if the
        // same raw rez and price are still legal, a new handle must stop.
        let mut replaced = game.trusted_game().clone();
        let handle = replaced.next_handle();
        replaced.piece_mut(uid).unwrap().handle = handle;
        let mut changed = ManualMatch::opened(replaced);
        let mut resumed = timing.clone();
        resumed.respond(&mut changed, Corp, Some(offer)).unwrap();
        assert_eq!(changed.trusted_game().side, Corp);
        assert!(changed.menu(Corp).contains(&play));
        assert_eq!(changed.trusted_game().corp.credits, 10);
        assert!(!changed.trusted_game().piece(uid).unwrap().rezzed);

        timing.respond(&mut game, Corp, Some(offer)).unwrap();
        assert_eq!(game.trusted_game().corp.credits, 10 - cost);
        assert!(game.trusted_game().piece(uid).unwrap().rezzed);
        assert!(!game.trusted_game().server("remote1").unwrap().root[0].rezzed);
        assert_eq!(game.trusted_game().runner.clicks, 3);
        assert!(m.response_menu(&game, &timing, Corp).is_none());
    }
}
