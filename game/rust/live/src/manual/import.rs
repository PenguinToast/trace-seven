//! Reconstruct native decisions from retained TypeScript positions.
//! Descriptions can omit targets or use a temporary hidden-card alias.
//! Require agreement with the private state before accepting any answer.
use super::ManualMatch;
use crate::{Checkpoint, Error};
use serde_json::Value;
use trace7_archive::{Node, Position, Viewer};
use trace7_rules::Phase;

mod allocation;
mod anonymous;
mod bundles;
mod funding;
mod intent;
mod priority;
mod refs;
mod single;
mod verify;
#[cfg(feature = "replay-audit")]
pub use anonymous::bottomed_draw;
pub use anonymous::hidden_order;
pub use priority::{recorded_order, release_boundary, retain_boundary, retained_run_question};

/// An order in a retained checkpoint or the next compact move can
/// identify both a nested reaction and its suspended parent. Keep every
/// admissible stop for the caller's full successor verification. This is
/// still one command, so neither the revision nor the journal is restarted.
pub fn order_candidates(
    mut paths: Vec<ManualMatch>,
) -> std::result::Result<Vec<ManualMatch>, &'static str> {
    let mut index = 0;
    while index < paths.len() {
        let path = &paths[index];
        if let Some((game, menu)) = path.game.suspended_recovery_order(&path.menu)? {
            if paths.len() >= 64 {
                return Err("history budget");
            }
            paths.push(ManualMatch {
                game,
                menu,
                revision: path.revision,
                #[cfg(feature = "checkpoint")]
                instance: Default::default(),
            });
        }
        index += 1;
    }
    Ok(paths)
}

type Result<T> = std::result::Result<T, Error>;

/// Only the original catalog predates both version and wire scope.
/// Some unversioned games later acquired an explicit version-one pin
/// in the match envelope. Never downgrade a partially missing header.
pub fn catalog(root: &Node, published: Option<u8>) -> Result<u8> {
    let pool = match (root.get("cardPoolVersion"), root.get("wire")) {
        (None, None) => trace7_rules::LAST_UNVERSIONED_POOL,
        (Some(value), Some(_)) => {
            u8::try_from(value.as_i64().ok_or(Error::Invalid)?).map_err(|_| Error::Invalid)?
        }
        _ => return Err(Error::Unsupported),
    };
    if !(1..=super::CURRENT_CARD_POOL).contains(&pool) || published.is_some_and(|v| v != pool) {
        return Err(Error::Unsupported);
    }
    Ok(pool)
}

/// Enumerate only moves consistent with the stored acting-seat description.
/// A description is a hint for reconstruction, never proof that a command
/// was made. The caller must verify the resulting checkpoint and uniqueness.
pub fn candidates(
    game: &ManualMatch,
    parent: &Position,
    cp: &Checkpoint<'_>,
) -> Result<Vec<ManualMatch>> {
    // The typed seat at the parent selects the private command. A caller
    // cannot substitute another move whose visible result happens to fit
    // this checkpoint, or use an alias from a sibling of a rewind.
    if parent.revision() != cp.position.parent() {
        return Err(Error::Invalid);
    }
    let seat = game.trusted_game().side;
    let mut played = cp.position.visible_move(if seat.is_corp() {
        Viewer::Corp
    } else {
        Viewer::Runner
    })?;
    if played["actor"] != seat.name() {
        return Err(Error::Invalid);
    }
    single::normalize_access(parent, &mut played, game)?;
    funding::recover(game, &played, cp, |start| {
        decode(start, parent, &played, cp)
    })
}

fn decode(
    game: &ManualMatch,
    parent: &Position,
    playback: &Value,
    cp: &Checkpoint<'_>,
) -> Result<Vec<ManualMatch>> {
    if let Some(batch) = bundles::candidates(game, playback, cp)? {
        return Ok(batch);
    }
    let choices = match intent::queued_pass(game, playback, cp)? {
        Some(index) => vec![index],
        None => single::candidates(game, playback),
    };
    if choices.len() > 64 {
        return Err(Error::Unsupported);
    }
    Ok(choices
        .into_iter()
        .filter_map(|i| {
            let mut next = game.clone();
            allocation::apply(&mut next, i, parent, cp).ok()?;
            Some(next)
        })
        .collect())
}

/// The authorized private state must agree as well as the visible board.
/// Report only static categories so diagnostics never carry cards or seeds.
pub fn matches_checkpoint(
    game: &mut ManualMatch,
    position: &Position,
    cp: &Checkpoint<'_>,
) -> std::result::Result<(), &'static str> {
    let g = game.trusted_game();
    if g.is_finished() {
        return Err("finished");
    }
    if cp.decision.as_deref() != Some(g.side.name()) {
        return Err("priority");
    }
    let phase = if g.phase == Phase::Discard {
        "choice"
    } else {
        g.phase_name()
    };
    if cp.active_window().is_none() && cp.phase.as_deref() != Some(phase) {
        return Err("phase");
    }
    priority::verify(game, cp)?;
    if cp.root.get("turn").and_then(|n| n.as_i64()) != Some(g.turn.into())
        || cp.root.get("serial").and_then(|n| n.as_i64()) != Some(g.serial.into())
        || cp.root.get("active").and_then(|n| n.as_str()) != Some(g.active.name())
        || cp.root.get("goal").and_then(|n| n.as_i64()) != Some(g.goal.into())
    {
        return Err("turn");
    }
    if g.next_handle() != cp.next_uid {
        return Err("uid");
    }
    if cp.runner.tags != i64::from(g.runner.tags) || cp.corp.bad_publicity != i64::from(g.bad_pub) {
        return Err("counters");
    }
    for (saved, seat) in [(&cp.corp, &g.corp), (&cp.runner, &g.runner)] {
        if i64::from(seat.credits) != saved.credits {
            return Err("credits");
        }
        if funding::clicks(g, cp, seat)? != saved.clicks {
            return Err("clicks");
        }
        if i64::from(seat.points) != saved.points || i64::from(seat.core) != saved.core {
            return Err("score");
        }
    }
    funding::verify(g, position, cp)?;
    verify::compare(game, position, cp)
}

#[cfg(feature = "replay-audit")]
pub use bundles::{playback_candidates, pre_removal_price, program_review_source};
#[cfg(feature = "replay-audit")]
pub use funding::proves_install_price;

/// Check the next bound command without advancing a compacted recording.
#[cfg(feature = "replay-audit")]
pub fn playback_priority_offer(game: &ManualMatch, played: &Value) -> bool {
    let source = match played["kind"].as_str() {
        Some("rez") if played["credits"].is_i64() => &played["card"],
        Some("ability") => &played["source"],
        _ => return false,
    };
    source["uid"].is_string()
        && source.get("server").is_none()
        && single::candidates(game, played).len() == 1
}

#[cfg(feature = "replay-audit")]
pub fn playback_stop(game: &mut ManualMatch, stop: Option<trace7_rules::RecoveryStop>) {
    game.game.set_recovery_stop(stop);
}

#[cfg(test)]
mod tests {
    use super::super::Pair;
    use super::*;
    use serde_json::json;
    use trace7_rules::{Action, Side};

    fn read(image: Value, published: Option<u8>) -> Result<u8> {
        catalog(&serde_json::from_value(image).unwrap(), published)
    }

    #[test]
    fn recorded_timing_survives_image_loading_without_accepting_unknown_versions() {
        use trace7_archive::{Error as ImageError, Runtime};
        let load = |version: Value| {
            let image: Node = serde_json::from_value(json!({
                "schema":2, "pieces":{}, "resolution":{"choice":{"choose":"mulligan"}},
                "root":{"flags":{}, "responsePass":false, "timingVersion":version}
            }))
            .unwrap();
            Runtime::load(&image).map(|r| r.timing.version)
        };
        for version in [0, 10, 11, trace7_rules::CURRENT_TIMING] {
            assert_eq!(load(json!(version)), Ok(version));
        }
        assert_eq!(
            load(json!(trace7_rules::CURRENT_TIMING + 1)),
            Err(ImageError::Unsupported)
        );
        assert_eq!(load(json!(-1)), Err(ImageError::Invalid));
        assert_eq!(load(json!("12")), Err(ImageError::Invalid));
    }

    fn opening(bytes: &[u8]) -> ManualMatch {
        let pair = Pair::parse(bytes).unwrap();
        let version = read(json!({}), None).unwrap();
        ManualMatch::from_room_at("old-pool", pair, version).unwrap()
    }

    #[cfg(feature = "checkpoint")]
    /// tests/server/cardPoolRewind.test.ts:10. A restored branch must not
    /// take its public pool from the version of the process writing it.
    #[test]
    fn a_cold_rewind_and_the_replacement_credit_keep_the_unpinned_rooms_pool() {
        use crate::manual::Binding;
        let decks: Value =
            serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
        let bytes =
            serde_json::to_vec(&[&decks["starter-corp"], &decks["starter-runner"]]).unwrap();
        let binding = |step| Binding {
            key: &[17; 32],
            id: "frozen",
            seed: "old-pool",
            formats: ["starter"; 2],
            step,
        };
        let mut game = opening(&bytes);
        let mut frames = Vec::new();
        for _ in 0..12 {
            let side = game.trusted_game().side;
            let options = game.menu(side);
            let index = options
                .iter()
                .position(|a| matches!(a, Action::Keep | Action::Credit | Action::Continue))
                .unwrap();
            let credit = matches!(options[index], Action::Credit);
            let (bytes, frame) = binding(frames.len() as u32)
                .save_step(&game, &(), frames.last().map(|(_, frame)| frame))
                .unwrap();
            frames.push((bytes, frame));
            game.apply(side, game.revision(), index).unwrap();
            if credit {
                break;
            }
        }
        let (parent_bytes, parent) = frames.pop().unwrap();
        let step = frames.len() as u32;
        let (old, _) = binding(step + 1)
            .save_step(&game, &(), Some(&parent))
            .unwrap();
        let original = binding(step + 1).open_step(&old, Some(&parent)).unwrap();
        assert_eq!(original.parent(), Some(step));
        let cold = binding(step)
            .open_step(&parent_bytes, frames.last().map(|(_, frame)| frame))
            .unwrap();
        let (mut resumed, ()): (_, ()) = binding(step).resume_step(&cold).unwrap();
        assert_eq!(resumed.trusted_game().pool_version, 1);
        assert_eq!(resumed.trusted_game().corp.credits, 5);
        let credit = resumed
            .menu(Side::Corp)
            .iter()
            .position(|a| *a == Action::Credit)
            .unwrap();
        resumed
            .apply(Side::Corp, resumed.revision(), credit)
            .unwrap();
        let writer = binding(step + 2);
        let (branch, _) = writer.save_step(&resumed, &(), Some(&cold)).unwrap();
        let fork = writer.open_step(&branch, Some(&cold)).unwrap();
        assert_eq!(fork.parent(), Some(step));
        let (restarted, ()): (_, ()) = writer.resume_step(&fork).unwrap();
        assert_eq!(restarted.trusted_game().pool_version, 1);
        assert_eq!(restarted.trusted_game().corp.credits, 6);
    }

    /// tests/server/cardPoolRewind.test.ts:10. Only the original unpinned
    /// writer omits both the pool and public wire scope.
    #[test]
    fn an_unpinned_room_starts_in_the_original_pool_before_its_first_decision() {
        let decks: Value =
            serde_json::from_str(include_str!("../../../../data/decks.json")).unwrap();
        let bytes =
            serde_json::to_vec(&[&decks["starter-corp"], &decks["starter-runner"]]).unwrap();
        let game = opening(&bytes);
        let scope = game.trusted_game().pool_scope().unwrap();
        assert_eq!(scope.version(), 1);
        assert_eq!(scope.format(), Some("starter"));
        assert!(!game.menu(Side::Corp).is_empty());

        let pinned =
            json!({"cardPoolVersion": 2, "wire": {"version":"h1","scope":"table","branch":0}});
        assert_eq!(read(pinned.clone(), Some(2)).unwrap(), 2);
        assert!(read(pinned.clone(), Some(1)).is_err());
        assert!(read(json!({}), Some(2)).is_err());
        assert!(read(json!({"wire":{}}), None).is_err());
        assert!(read(json!({"cardPoolVersion":2}), None).is_err());
        assert!(read(json!({"wire":{}, "cardPoolVersion":0}), None).is_err());
    }
}
