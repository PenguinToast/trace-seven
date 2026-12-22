//! Private paid-window policies. Store the policy alongside a point so a
//! reconnect or branch change never picks up another table's preferences.
//! Treat an unrecognized stop as a reason to wait, never as consent to pass.
use super::{INVALID, ManualMatch, Match, Result, SIDES, Side, store::database};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use tokio_postgres::Transaction;
use trace7_live::manual::Phase;

const WINDOWS: &[&str] = &[
    "start-window",
    "response",
    "end-window",
    "initiation",
    "approach-ice",
    "encounter-ice",
    "movement",
    "inward",
    "approach-server",
];

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Smart,
    Always,
    Able,
    Pass,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Seat {
    manual: bool,
    hold: bool,
    stops: BTreeMap<String, Mode>,
}

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Timing([Seat; 2]);

impl Default for Timing {
    fn default() -> Self {
        // All openings written before policy support used manual timing.
        Self(SIDES.map(|_| Seat {
            manual: true,
            ..Seat::default()
        }))
    }
}

impl Timing {
    pub(super) async fn initial(tx: &Transaction<'_>, m: &Match) -> Result<Self> {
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
                for &name in WINDOWS {
                    if let Ok(mode) = serde_json::from_value::<Mode>(saved[name].clone())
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
        view["manualWindows"] = seat.manual.into();
        view["holding"] = seat.hold.into();
        view["stops"] = json!(seat.stops);
    }

    pub(super) fn preference(key: &str) -> bool {
        key == "hold" || key == "windows" || key.starts_with("stop/")
    }

    pub(super) async fn change(
        &mut self,
        tx: &Transaction<'_>,
        m: &Match,
        side: Side,
        key: &str,
    ) -> Result<()> {
        let seat = &mut self.0[side as usize];
        let patch = match key {
            "hold" => {
                seat.hold = !seat.hold;
                return Ok(());
            }
            "windows" => {
                seat.manual = !seat.manual;
                json!({"manualWindows":seat.manual})
            }
            _ => {
                let (name, raw) = key
                    .strip_prefix("stop/")
                    .and_then(|s| s.split_once('/'))
                    .ok_or(INVALID)?;
                if !WINDOWS.contains(&name) {
                    return Err(INVALID.into());
                }
                let mode = serde_json::from_value(raw.into()).map_err(|_| INVALID)?;
                if mode == Mode::Smart {
                    seat.stops.remove(name);
                } else {
                    seat.stops.insert(name.into(), mode);
                }
                json!({(name):mode})
            }
        };
        // A concurrent preference change in a different match may update a
        // different window. Merge just this field, keeping the profile version.
        tx.execute("UPDATE accounts SET timing_defaults=jsonb_set(coalesce(timing_defaults,'{}'), ARRAY[$2::text],
              coalesce(timing_defaults->$2::text,'{}') || $3::jsonb) WHERE owner=$1",
            &[&m.owner(side),&side.name(),&patch]).await.map_err(database)?;
        Ok(())
    }

    pub(super) fn settle(&mut self, game: &mut ManualMatch) -> Result<()> {
        // An automatic pass is part of the triggering decision. It must not
        // create a new externally addressable step, log line, or undo point.
        for _ in 0..64 {
            let state = game.trusted_game();
            if state.winner.is_some() {
                return Ok(());
            }
            let side = state.side;
            let seat = &mut self.0[side as usize];
            let options = game.menu(side);
            if state.phase == Phase::Access
                && side == Side::Runner
                && !seat.manual
                && !seat.hold
                && state
                    .run
                    .as_ref()
                    .is_some_and(|r| r.public_archive_access(state))
                && matches!(options, [a] if a.access == Some("leave"))
            {
                game.apply(side, game.revision(), 0).map_err(|_| INVALID)?;
                continue;
            }
            let Some(window) = state.phase.window() else {
                return Ok(());
            };
            if std::mem::take(&mut seat.hold) || seat.manual {
                return Ok(());
            }
            let Some(pass) = options.iter().position(|a| a.kind == "continue") else {
                return Ok(());
            };
            let mode = seat.stops.get(window).copied().unwrap_or_default();
            let wait = match mode {
                Mode::Always => true,
                Mode::Pass => false,
                Mode::Able => options.len() > 1,
                Mode::Smart => options.len() > 1 || public_stop(game, side),
            };
            if wait {
                return Ok(());
            }
            game.apply(side, game.revision(), pass)
                .map_err(|_| INVALID)?;
        }
        Err("Unable to resolve priority".into())
    }
}

// An empty menu still needs a bluff opportunity in front of an unrezzed
// card. Only public facts may affect these stops, never a hidden identity.
fn public_stop(game: &ManualMatch, side: Side) -> bool {
    let state = game.trusted_game();
    if side == Side::Runner {
        return state.phase == Phase::EncounterIce;
    }
    match state.phase {
        Phase::ApproachIce => true,
        Phase::Start | Phase::ApproachServer | Phase::Inward | Phase::Initiation => state
            .servers
            .sites
            .iter()
            .any(|s| s.root.iter().any(|c| !c.rezzed)),
        _ => false,
    }
}
