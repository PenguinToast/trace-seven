//! Offline recovery from a trusted branch export. Never print the private
//! checkpoint, even when diagnosing a corrupt revision.
use std::io;
use trace7_live::{Checkpoint, Viewer, read_branch};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let viewer = match args.next().as_deref() {
        None => None,
        Some("corp") => Some(Viewer::Corp),
        Some("runner") => Some(Viewer::Runner),
        Some("spectator") => Some(Viewer::Spectator),
        _ => {
            return Err("usage: trace7-live [corp|runner|spectator [revision]] < branch.t7".into());
        }
    };
    let requested = args.next().map(|s| s.parse::<i32>()).transpose()?;
    if args.next().is_some() {
        return Err("too many arguments".into());
    }
    let history = read_branch(io::stdin().lock())?;
    let pos = match requested {
        Some(rev) => history.position(rev)?,
        None => history.head()?,
    };
    if pos.has_engine() {
        Checkpoint::load(pos)?;
    }
    let value = match viewer {
        Some(seat) => pos.project(seat)?,
        None => serde_json::json!({
            "positions":history.len(), "head": pos.revision(), "parent":pos.parent(),
            "checkpoint":pos.has_engine(), "recordedAt":pos.recorded_at(),
        }),
    };
    serde_json::to_writer(io::stdout().lock(), &value)?;
    println!();
    Ok(())
}
