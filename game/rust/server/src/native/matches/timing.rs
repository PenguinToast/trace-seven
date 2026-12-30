//! Private paid-window policies. Store the policy alongside a point so a
//! reconnect or branch change never picks up another table's preferences.
//! Treat an unrecognized stop as a reason to wait, never as consent to pass.
mod approach;
#[cfg(test)]
mod menus;
#[cfg(test)]
mod movement;
mod preferences;
mod preparation;
pub(super) use approach::Offer;
pub(super) use preferences::{Pause, Preference, Stop};

use super::{INVALID, ManualMatch, Match, Point, Result, SIDES, STALE, Side, store::database};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio_postgres::Transaction;
use trace7_live::manual::priority::{self, Decision, Mode, Opening, PaidWindow, WINDOWS};
use trace7_live::manual::{Phase, WindowPolicy};

/// A prepared answer (including a confirmed approach) has player consent.
/// A pass inferred by policy must not preauthorize later choices.
enum Consent {
    Planned(usize),
    Automatic(usize),
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Seat {
    manual: bool,
    hold: bool,
    // Preferences can change after this window was offered. Remember only
    // overrides of Smart, never an ability index or a signed button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    opening: Option<Opening>,
    #[serde(default)]
    review_programs: bool,
    #[serde(default)]
    manual_funding: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    forget: Vec<Side>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approach: Option<[u8; 32]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    prepared: Option<preparation::Prepared>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    closed: bool,
    stops: BTreeMap<String, Mode>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Timing([Seat; 2]);

impl Match {
    /// An automatic opponent step can beat Pause next to the row lock.
    /// Decode the toggle at its authenticated parent as well as the live
    /// head. Only an unambiguous request to arm a future stop can survive.
    pub(super) async fn check_pause_next(
        &self,
        tx: &Transaction<'_>,
        side: Side,
        stamped: i32,
        game: &ManualMatch,
        point: &Point,
    ) -> Result<()> {
        let can_arm = |p: &Point| {
            let seat = &p.timing.0[side as usize];
            !seat.hold && seat.prepared.is_none() && !p.timing.requested()
        };
        if point.parent != stamped
            || point.decision.as_ref().is_none_or(|d| d.by != side.other())
            || !self.bot_turn(game)
            || self.next_action.is_some()
            || self.pending_timing.is_some()
            || !can_arm(point)
        {
            return Err(STALE.into());
        }
        let (previous, parent) = self.position(tx, point.parent).await?;
        let before = previous.trusted_game();
        let now = game.trusted_game();
        // A hold on an open combined menu would have claimed that specific
        // response. Never move a missed response or a cancellation forward.
        if !self.bot_turn(&previous)
            || before.turn != now.turn
            || before.active != now.active
            || (before.combined() && parent.timing.can_request(side))
            || !can_arm(&parent)
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

impl Timing {
    #[cfg(test)]
    pub(super) fn manual() -> Self {
        Self(SIDES.map(|_| Seat {
            manual: true,
            opening: Some(Opening::Policy(Mode::Always)),
            ..Seat::default()
        }))
    }
}

impl Seat {
    /// A preparation can cross automatic passes, but expires when its
    /// owner gets a live paid decision before the quoted window.
    fn stop(&mut self, opening: Opening) {
        self.prepared = None;
        self.opening = (opening != Opening::Policy(Mode::Smart)).then_some(opening);
    }

    fn mode(&self, stop: Stop) -> Mode {
        self.stops.get(stop.key()).copied().unwrap_or_else(|| {
            if stop == Stop::Payment && self.manual_funding {
                Mode::Always
            } else {
                Mode::Smart
            }
        })
    }
    fn smart(&self, window: PaidWindow) -> bool {
        !self.manual && !self.hold && self.mode(Stop::Window(window)) == Mode::Smart
    }
}

/// Opening settings are shared by unrecorded drafts, the editor and the
/// playable puzzle. No stored live-seat or account fields are accepted.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::native) struct PuzzleTiming {
    corp: Option<InitialStops>,
    runner: Option<InitialStops>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct InitialStops {
    manual_windows: Option<bool>,
    #[serde(default)]
    stops: BTreeMap<String, Mode>,
}

impl PuzzleTiming {
    pub(in crate::native) fn valid(&self) -> bool {
        [(Side::Corp, &self.corp), (Side::Runner, &self.runner)]
            .into_iter()
            .all(|(side, settings)| {
                settings.as_ref().is_none_or(|s| {
                    s.stops.iter().all(|(name, &mode)| {
                        Stop::parse(name).is_ok_and(|stop| stop.allows(side, mode))
                    })
                })
            })
    }
}

impl Timing {
    pub(super) fn smart() -> Self {
        Self(SIDES.map(|_| Seat::default()))
    }

    /// Use the author's opening policy on both the playable board and the
    /// recorded demonstration. Neither can inherit a solver's account defaults.
    pub(super) fn puzzle(definition: &Value) -> Result<Self> {
        let Some(opening) =
            Option::<PuzzleTiming>::deserialize(&definition["timing"]).map_err(|_| INVALID)?
        else {
            return Ok(Self::smart());
        };
        if !opening.valid() {
            return Err(INVALID.into());
        }
        let mut policy = Self::smart();
        for (side, settings) in [(Side::Corp, opening.corp), (Side::Runner, opening.runner)] {
            if let Some(settings) = settings {
                let seat = &mut policy.0[side as usize];
                seat.manual = settings.manual_windows.unwrap_or(false);
                seat.stops = settings.stops;
            }
        }
        Ok(policy)
    }

    pub(super) fn configure(&self, game: &mut ManualMatch) {
        // A held stop has already consumed the hold flag. Preserve its
        // original menu until the owner acts, even after a reconnect.
        let state = game.trusted_game();
        let preserve = (state.phase == Phase::Start).then(|| (state.side, state.smart_start()));
        self.configure_start(game, preserve);
    }

    pub(super) fn apply_preference(
        &mut self,
        game: &mut ManualMatch,
        actor: Side,
        setting: Preference,
    ) -> Result<()> {
        if !self.set(actor, setting)? {
            return Ok(());
        }
        if matches!(
            setting,
            Preference::Pause(Pause::All, _)
                | Preference::Timing(Stop::Window(PaidWindow::Start), _)
        ) {
            self.configure_start(game, None);
        } else {
            self.configure(game);
        }
        // A combined click menu includes the uncommitted response window.
        // Reconsider its automatic passes under the new preferences, keeping
        // the active seat's first priority and any explicit pass intact.
        let state = game.trusted_game();
        let responder = state.active.other();
        // A hold claims the owner's next paid window. In a combined menu
        // this is still the current window, unless the responder has
        // already passed back and cannot claim priority again.
        if setting.affects(PaidWindow::Response) && state.combined() && self.can_request(responder)
        {
            game.reopen_response(responder)?;
            self.settle_move(game, Some(actor))?;
        }
        Ok(())
    }

    fn configure_start(&self, game: &mut ManualMatch, preserve: Option<(Side, bool)>) {
        let runner = &self.0[Side::Runner as usize];
        let mut start = SIDES.map(|side| self.0[side as usize].smart(PaidWindow::Start));
        if let Some((seat, mode)) = preserve {
            start[seat as usize] = mode;
        }
        game.set_window_policy(WindowPolicy {
            manual: SIDES.map(|side| self.0[side as usize].manual),
            start_smart: Some(start),
            encounter_smart: Some(
                SIDES.map(|side| self.0[side as usize].smart(PaidWindow::EncounterIce)),
            ),
            review_programs: runner.review_programs,
            always_review_programs: runner.mode(Stop::Program) == Mode::Always,
        });
        game.set_smart(
            runner.smart(PaidWindow::Movement),
            SIDES.map(|side| self.0[side as usize].smart(PaidWindow::ApproachServer)),
        );
        game.set_manual_funding(SIDES.map(|side| {
            let seat = &self.0[side as usize];
            seat.manual || seat.mode(Stop::Payment) == Mode::Always
        }));
    }

    // Cancellations belong to the live head only. A reconnect re-applies
    // them, then the next checkpoint carries the changed game itself.
    pub(super) fn forget(&mut self, game: &mut ManualMatch, side: Side, turn: Side) -> Result<()> {
        game.forget_turn_pass(side, turn)?;
        self.0[side as usize].forget.push(turn);
        Ok(())
    }

    pub(super) fn turn_passes(&self, game: &ManualMatch, side: Side) -> Option<Vec<&'static str>> {
        let turns = game.trusted_game().kept_turns(side);
        // While cancellations are pending, even an empty set supersedes
        // the passes on the last committed frame.
        (!turns.is_empty() || !self.0[side as usize].forget.is_empty()).then_some(turns)
    }

    pub(super) fn resume_pending(&self, game: &mut ManualMatch) -> Result<()> {
        self.configure(game);
        for side in SIDES {
            for &turn in &self.0[side as usize].forget {
                game.forget_turn_pass(side, turn)?;
            }
        }
        Ok(())
    }

    pub(super) fn committed(&self) -> Self {
        let mut timing = self.clone();
        for seat in &mut timing.0 {
            seat.forget.clear();
        }
        timing
    }

    pub(super) async fn initial(tx: &Transaction<'_>, m: &Match) -> Result<Self> {
        if m.option("puzzle").is_string() {
            return Self::puzzle(m.option("puzzleDefinition"));
        }
        if m.option("runId") == "lessons" {
            return Ok(Self::smart());
        }
        let mut seats = SIDES.map(|_| Seat::default());
        let owners = SIDES.map(|s| m.owner(s));
        for row in tx
            .query(
                "SELECT owner,timing_defaults FROM accounts WHERE owner=ANY($1)",
                &[&&owners[..]],
            )
            .await
            .map_err(database)?
        {
            let Some(settings) = row.try_get::<_, Option<Value>>(1).map_err(database)? else {
                continue;
            };
            let owner: &str = row.get(0);
            for side in SIDES {
                if owners[side as usize] != owner {
                    continue;
                }
                let saved = &settings[side.name()];
                let seat = &mut seats[side as usize];
                seat.manual = saved["manualWindows"] == true;
                for stop in Stop::all() {
                    let name = stop.key();
                    if let Ok(mode) = serde_json::from_value::<Mode>(saved[name].clone())
                        && stop.allows(side, mode)
                        && mode != Mode::Smart
                    {
                        seat.stops.insert(name.into(), mode);
                    }
                }
            }
        }
        Ok(Self(seats))
    }

    pub(super) fn expose(&self, side: Side, view: &mut Value) {
        let seat = &self.0[side as usize];
        // After a responder returns priority the active player can still
        // use paid abilities. The opponent no longer has an open window.
        if view["phase"] == "action"
            && view["window"] == "response"
            && SIDES.iter().any(|s| self.0[*s as usize].closed)
        {
            view.as_object_mut()
                .expect("player projection")
                .remove("window");
        }
        view["manualWindows"] = seat.manual.into();
        view["holding"] = seat.hold.into();
        view["manualFunding"] = seat.manual_funding.into();
        if side == Side::Runner && seat.review_programs {
            view["reviewPrograms"] = true.into();
        } else if let Some(object) = view.as_object_mut() {
            object.remove("reviewPrograms");
        }
        view["stops"] = json!(seat.stops);
    }

    /// Filter only after signing and resolving any pause or approach
    /// indexes against the complete legal menu. A hold exposes every spend.
    pub(super) fn player_indices<'a>(
        &self,
        game: &'a ManualMatch,
        side: Side,
    ) -> impl Iterator<Item = usize> + 'a + use<'a> {
        let seat = &self.0[side as usize];
        let all = seat.manual || seat.hold || seat.opening == Some(Opening::Held);
        let policy = game.trusted_game().automation();
        game.menu(side)
            .iter()
            .enumerate()
            .filter_map(move |(i, action)| (all || policy.useful_offer(action)).then_some(i))
    }

    pub(super) fn expose_menu(
        &self,
        game: &ManualMatch,
        side: Side,
        view: &mut Value,
        offers: &mut [Value],
    ) {
        debug_assert_eq!(game.menu(side).len(), offers.len());
        view["actions"] = Value::Array(
            self.player_indices(game, side)
                .map(|i| offers[i].take())
                .collect(),
        );
        let visible = self.player_indices(game, side).map(|i| &game.menu(side)[i]);
        trace7_live::manual::view::expose_order(game.trusted_game(), side, view, visible);
    }

    pub(super) fn pause(&self, game: &ManualMatch, side: Side) -> Option<priority::Pause> {
        let state = game.trusted_game();
        let seat = &self.0[side as usize];
        let opening = seat.opening.unwrap_or(Opening::Policy(Mode::Smart));
        priority::pause(state, game.menu(side), opening)
    }

    /// An off-turn change belongs to this seat's pending state. Refresh the
    /// private forecast, without taking priority back from the other player.
    pub(super) fn apply_private(
        &mut self,
        m: &mut Match,
        game: &mut ManualMatch,
        side: Side,
        setting: Preference,
    ) -> Result<()> {
        if self.set(side, setting)? {
            self.configure(game);
            if setting.affects(PaidWindow::Response) && m.queued_for(side) {
                m.cancel_click(side)?;
            } else {
                m.recheck_click(game, side);
            }
            self.recheck_preparation(m, game, side);
        }
        Ok(())
    }

    pub(super) async fn save_preference(
        tx: &Transaction<'_>,
        m: &Match,
        side: Side,
        setting: Preference,
    ) -> Result<()> {
        let Some(patch) = setting.account_patch() else {
            return Ok(());
        };
        if m.option("runId") == "lessons" || m.option("puzzle").is_string() {
            return Ok(());
        }
        // A concurrent preference change in a different match may update a
        // different window. Merge just this field, keeping the profile version.
        tx.execute("UPDATE accounts SET timing_defaults=jsonb_set(coalesce(timing_defaults,'{}'), ARRAY[$2::text],
              coalesce(timing_defaults->$2::text,'{}') || $3::jsonb) WHERE owner=$1",
            &[&m.owner(side),&side.name(),&patch]).await.map_err(database)?;
        Ok(())
    }

    pub(super) fn settle(&mut self, game: &mut ManualMatch) -> Result<()> {
        self.settle_move(game, None).map(drop)
    }

    /// Return whether an intervening prepared action replaced a plain pass.
    pub(super) fn settle_move(
        &mut self,
        game: &mut ManualMatch,
        actor: Option<Side>,
    ) -> Result<bool> {
        self.settle_until(game, actor, |_| false)
    }

    /// Conversion may encounter a stop that an older Smart policy offered
    /// before today's default pass. Never consume the saved player's turn.
    pub(super) fn settle_until(
        &mut self,
        game: &mut ManualMatch,
        actor: Option<Side>,
        stop: impl Fn(&ManualMatch) -> bool,
    ) -> Result<bool> {
        let mut played = false;
        for seat in &mut self.0 {
            seat.closed = false;
            seat.opening = None;
        }
        // A paid window can cascade into triggers and another paid window.
        // Keep all of these inside the initiating action's checkpoint.
        let budget = 128 + 2 * game.trusted_game().corp.discard.len();
        priority::settle(
            &mut (self, game),
            budget,
            |(timing, game)| {
                let state = game.trusted_game();
                // Installation consumes this once, after any host choice and
                // before reactions that can themselves install another program.
                timing.0[Side::Runner as usize].review_programs =
                    state.runner_state.review_programs;
                if state.is_finished() || stop(game) {
                    Decision::Stop
                } else {
                    timing.decision(game, actor)
                }
            },
            |(timing, game), answer| -> Result<()> {
                let side = game.trusted_game().side;
                match answer {
                    Consent::Planned(i) => {
                        if game.menu(side)[i] != trace7_live::manual::Action::Continue {
                            played = true;
                            for seat in &mut timing.0 {
                                seat.approach = None;
                            }
                        }
                        game.apply_planned(side, game.revision(), i)
                    }
                    Consent::Automatic(i) => game.apply_automatic(side, game.revision(), i),
                }
                .map_err(|_| INVALID.into())
            },
            |(_, game), responder| Ok(game.combine_with(responder)?),
        )?;
        Ok(played)
    }

    fn decision(&mut self, game: &mut ManualMatch, actor: Option<Side>) -> Decision<Consent> {
        let state = game.trusted_game();
        let side = state.side;
        let window = state.paid_window();
        let requested = self.requested();
        let prepared = self.prepared_step(game);
        let approach = self.approach_pass(game);
        let seat = &mut self.0[side as usize];
        if (seat.manual || seat.hold) && !(requested && prepared.is_some()) {
            // Pause next is spent at a paid window only. It survives
            // ordinary questions and decisions for the other seat.
            if window.is_some() {
                seat.stop(if seat.hold {
                    Opening::Held
                } else {
                    Opening::Policy(Mode::Always)
                });
                seat.hold = false;
            }
            if actor.is_some_and(|actor| {
                priority::discloses(state, actor, game.menu(side), Mode::Always, Decision::Stop)
            }) {
                game.disclose();
            }
            return Decision::Stop;
        }
        let mode = window.map_or(Mode::Smart, |window| seat.mode(Stop::Window(window)));
        // Folding a prospective pass into the active click menu is
        // independent of closing the opportunity to respond. A previous
        // explicit pass, by contrast, cannot be taken back here.
        let other = &self.0[side.other() as usize];
        let allow_response = !other.manual && !other.hold && other.prepared.is_none();
        let responder = if allow_response {
            other.mode(Stop::Window(PaidWindow::Response))
        } else {
            Mode::Always
        };
        let decision = prepared
            .or_else(|| approach.map(Decision::Pass))
            .unwrap_or_else(|| {
                priority::policy_with_responder(state, game.menu(side), mode, responder)
            });
        let passed = state.passed;
        let policy = if prepared == Some(Decision::Stop) {
            Mode::Always
        } else {
            mode
        };
        if actor.is_some_and(|actor| {
            approach.is_some()
                || matches!(prepared, Some(Decision::Pass(_)))
                || priority::discloses(state, actor, game.menu(side), policy, decision)
        }) {
            game.disclose();
        }
        match decision {
            Decision::Stop => {
                if window.is_some() {
                    self.0[side as usize].stop(if prepared.is_some() {
                        Opening::Held
                    } else {
                        Opening::Policy(mode)
                    });
                }
            }
            Decision::Combine(_) => self.0[side.other() as usize].closed = passed,
            Decision::Pass(_) => {}
        }
        decision.map_pass(|index| {
            if prepared.is_some() || approach.is_some() {
                Consent::Planned(index)
            } else {
                Consent::Automatic(index)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use trace7_live::manual::{Action, Phase};

    #[test]
    fn hold_waits_for_its_owners_window_then_allows_normal_combining() {
        let mut game = super::super::fixed_game("held priority", "starter");
        let mut timing = Timing(SIDES.map(|_| Seat::default()));
        timing.0[Side::Runner as usize].hold = true;
        timing.configure(&mut game);
        for side in SIDES {
            assert_eq!(game.menu(side)[0], Action::Keep);
            game.apply(side, game.revision(), 0).unwrap();
            timing.settle(&mut game).unwrap();
        }
        assert_eq!(game.trusted_game().phase, Phase::Start);
        assert_eq!(game.trusted_game().side, Side::Runner);
        assert!(!timing.0[Side::Runner as usize].hold);
        let pass = game
            .menu(Side::Runner)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        game.apply(Side::Runner, game.revision(), pass).unwrap();
        timing.settle(&mut game).unwrap();
        assert!(game.trusted_game().combined());
        assert_eq!(game.trusted_game().side, Side::Corp);
    }
}
