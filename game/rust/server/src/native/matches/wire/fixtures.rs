//! Opt-in handoff from synthetic tests to tests/checkNativeViews.ts. Only
//! export seat-filtered boards and moves, never a match or socket envelope.
use super::super::{ManualMatch, Match, Side, Timing, board};
use serde_json::Value;
use std::fs::File;
use std::io::Write;
use std::sync::{LazyLock, Mutex};

static OUTPUT: LazyLock<Option<Mutex<File>>> = LazyLock::new(|| {
    let dir = std::path::PathBuf::from(std::env::var_os("TRACE7_WIRE_DIR")?);
    let path = dir.join(format!("{}.jsonl", std::process::id()));
    Some(Mutex::new(File::create_new(path).unwrap()))
});

/// The socket fixtures already carry the final live representation.
pub(in crate::native::matches) fn capture(group: &str, role: &str, view: &Value) {
    if let Some(file) = OUTPUT.as_ref() {
        let thread = std::thread::current();
        let mut line = serde_json::to_vec(&(thread.name(), group, role, view)).unwrap();
        line.push(b'\n');
        file.lock().unwrap().write_all(&line).unwrap();
    }
}

/// Exercise the production log and caption compactor on unit-test boards.
/// Exporting pre-rendered English would skip the client's log decoder.
pub(in crate::native::matches) fn compact(group: &str, role: &str, view: &Value) {
    if OUTPUT.is_some() {
        let mut board = view.clone();
        super::live(&mut board).unwrap();
        capture(group, role, &board);
    }
}

fn decisions(
    group: &str,
    seat: Side,
    game: &ManualMatch,
    table: &Match,
    timing: &Timing,
    mut view: Value,
) {
    let moves = super::super::timeline::consistency::check(table, game, seat, timing, &view);
    super::live(&mut view).unwrap();
    capture(group, seat.name(), &view);
    for movement in moves {
        capture("playback", seat.name(), &movement);
    }
}

static TABLE: LazyLock<Match> = LazyLock::new(|| {
    crate::native::KEY.get_or_init(|| [42; 32]);
    serde_json::from_value(serde_json::json!({
        "id":"transcript","title":"Transcript","seed":"puzzle/transcript","at":10,
        "revision":0,"branch":0,"head":0,"score":{},"seats":super::super::test_seats()
    }))
    .unwrap()
});

pub(in crate::native::matches) fn transitions(
    live: &ManualMatch,
    restored: &ManualMatch,
    at: &trace7_live::manual::Binding<'_>,
) {
    if OUTPUT.is_some() || std::env::var_os("TRACE7_TRANSITIONS").is_some() {
        super::super::timeline::transitions::check(&TABLE, live, restored, at);
    }
}

/// The transcript fixtures carry real receipt windows but no table metadata.
/// Sign the live controls separately, leaving the recorded views untouched.
pub(in crate::native::matches) fn checkpoint(
    group: &str,
    game: &ManualMatch,
    timing: Option<&Timing>,
    seat: Side,
    view: &Value,
) {
    if OUTPUT.is_none() {
        return;
    }
    if game.trusted_game().is_finished() {
        return compact(group, seat.name(), view);
    }
    static MANUAL: LazyLock<Timing> = LazyLock::new(Timing::manual);
    let timing = timing.unwrap_or(&MANUAL);
    let board = TABLE.interactive_view(game, timing, seat, view.clone());
    decisions(group, seat, game, &TABLE, timing, board);
}

/// The rules harness uses unsigned actions. Give React the same controls
/// and distinct keys it would receive from the synthetic match server.
pub(in crate::native::matches) fn interactive(
    group: &str,
    table: &Match,
    game: &ManualMatch,
    timing: &Timing,
    seat: Side,
) {
    if OUTPUT.is_some() {
        let view = table.interactive_view(game, timing, seat, board::view(game, seat));
        decisions(group, seat, game, table, timing, view);
    }
}
