//! Playback of one verified branch. Each checkpoint supplies the projection
//! authorized for this request and its visible log line.
//! The live menu and its signed credentials never belong to a recording.
mod choice;
mod reference;
use reference::Reference;
mod detail;
pub(super) use detail::Detail;
pub(super) mod messages;
mod page;
mod stream;
mod tape;
pub(super) use stream::Stream;

use super::{board::Projected, grants::View, perspective::RecordingPrints};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use trace7_live::manual::{
    Action, Game, PrintId, Side,
    view::{self, PickPurpose},
};

#[derive(Clone)]
pub(super) struct Step {
    pub rev: i32,
    pub at: Option<u64>,
    pub label: String,
    pub message: Option<Value>,
    pub view: Projected,
    pub kind: String,
    pub by: Option<Side>,
    pub group: Option<Group>,
    pub detail: Option<Box<Detail>>,
}

#[derive(Clone, Serialize)]
pub(super) struct CardRef {
    id: PrintId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    uid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    face: Option<u64>,
}

/// Selected by the authenticated command, never inferred from button text
/// or a projected mode. Detailed references are an optional presentation.
#[derive(Clone, Copy)]
pub(super) enum Batch {
    Select,
    SkipFaceup,
    Order,
    Collect,
}

impl Batch {
    pub(super) fn kind(self) -> &'static str {
        match self {
            Self::Select => "select",
            Self::SkipFaceup => "archives-pass",
            Self::Order => "order",
            Self::Collect => "collect",
        }
    }

    pub(super) fn caption(self) -> &'static str {
        match self {
            Self::Select => "Choose",
            Self::SkipFaceup => "Skip",
            Self::Order => "Resolve in order",
            Self::Collect => "Collect",
        }
    }
}

/// An ordered list of authenticated public references from the acting
/// seat's *previous* board. Cards may already be gone in the new position.
#[derive(Clone)]
pub(super) struct Group {
    targets: Vec<Target>,
    action: GroupAction,
}

/// A named order entry can carry the authorized description of this
/// occurrence. Positional or hidden references never have instructions.
#[derive(Clone, Serialize)]
#[serde(untagged)]
enum Target {
    Card(Reference),
    Ordered {
        #[serde(flatten)]
        card: CardRef,
        instruction: Value,
    },
}

impl Target {
    fn title(&self) -> Value {
        match self {
            Self::Card(card) => card.title(),
            Self::Ordered { instruction, .. } => instruction.clone(),
        }
    }
}

#[derive(Clone)]
enum GroupAction {
    ArchivesPass {
        tools: Vec<CardRef>,
    },
    Collect(u32),
    Order,
    Select {
        verb: String,
        source: Option<CardRef>,
        purpose: Option<PickPurpose>,
    },
}

/// A private reveal permits naming a print. A trackable copy also needs
/// a public or owner-visible face on the board at the time of the command.
struct Faces<'a>(HashMap<&'a str, &'a Value>);

impl<'a> Faces<'a> {
    fn new(view: &'a Value) -> Self {
        fn index<'a>(card: &'a Value, visible: &mut HashMap<&'a str, &'a Value>) {
            if let Some(pile) = card.as_array() {
                for entry in pile {
                    index(entry, visible);
                }
                return;
            }
            if let Some(uid) = card["uid"].as_str()
                && card["id"].is_string()
            {
                visible.insert(uid, card);
            }
            for hosted in card["hosted"].as_array().into_iter().flatten() {
                index(hosted, visible);
            }
        }
        let mut visible = HashMap::new();
        index(&view["run"]["temporaryIce"], &mut visible);
        for server in view["servers"].as_array().into_iter().flatten() {
            index(&server["ice"], &mut visible);
            index(&server["root"], &mut visible);
        }
        for side in ["corp", "runner"] {
            for zone in ["identity", "hand", "scored", "discard", "other"] {
                index(&view[side][zone], &mut visible);
            }
        }
        index(&view["rig"], &mut visible);
        Self(visible)
    }
    fn reference(&self, key: &Value, print: &Value) -> Option<CardRef> {
        // A search or a resolving operation can reveal a print without
        // making that particular copy trackable on the actor's board.

        let face = key.as_str().and_then(|uid| self.0.get(uid));
        let id = face
            .and_then(|p| p["id"].as_str())
            .or_else(|| print.as_str())?
            .parse()
            .ok()?;
        Some(CardRef {
            id,
            uid: face.and_then(|p| p["uid"].as_str()).map(str::to_owned),
            face: face.and_then(|p| p["face"].as_u64()).filter(|n| *n != 0),
        })
    }
}

impl Group {
    /// These are the exact public copies selected by the Runner, before
    /// their handles change in the heap. Do not add unselected descendants
    /// or try to recreate a legal menu while reading a historical move.
    pub(super) fn program_removals(
        game: &trace7_live::manual::Game,
        ids: &[String],
    ) -> Option<Self> {
        let incoming = game.program_under_review()?;
        // An effect may offer an unseen stack card. Its owner can name
        // the program, but only a visible copy has a trackable handle.
        let source = CardRef {
            id: incoming.id,
            uid: game
                .runner
                .hand
                .iter()
                .chain(&game.runner.discard)
                .chain(&game.rig)
                .find(|p| p.uid == incoming.uid)
                .map(|p| game.handle(p)),
            face: None,
        };
        let mut programs: HashMap<_, _> = game
            .rig
            .iter()
            .filter(|p| p.faceup && p.id.card().kind == trace7_live::manual::Kind::Program)
            .map(|p| (game.handle(p), p.id))
            .collect();
        let targets = ids
            .iter()
            .map(|uid| {
                Some(Target::Card(Reference::Card(CardRef {
                    id: programs.remove(uid)?,
                    uid: Some(uid.clone()),
                    face: None,
                })))
            })
            .collect::<Option<Vec<_>>>()?;
        (!targets.is_empty()).then_some(Self {
            targets,
            action: GroupAction::Select {
                verb: "Trash".into(),
                source: Some(source),
                purpose: Some(PickPurpose::Trash),
            },
        })
    }

    /// A shortcut commits to the complete ordered list. Use the same
    /// interpretation for a recorded match and a puzzle demonstration.
    pub(super) fn planned(
        game: &Game,
        board: &Value,
        actions: &[Action],
        plan: trace7_live::manual::TriggerPlan,
    ) -> (Batch, Option<Self>) {
        use trace7_live::manual::{RunChoice, TriggerPlan};
        let batch = match (plan, actions.first()) {
            (TriggerPlan::Order, _) => Batch::Order,
            (_, Some(Action::Encounter(RunChoice::SkipFaceup(_)))) => Batch::SkipFaceup,
            (_, Some(Action::Name(_))) => Batch::Select,
            (TriggerPlan::Collect, _) => Batch::Collect,
        };
        let detail = match batch {
            Batch::Order => Self::ordered(game, board, actions.iter()),
            Batch::Select => Self::selected(board, game, actions.iter().cloned()),
            Batch::Collect | Batch::SkipFaceup => {
                Self::capture(board, actions.iter().map(|a| view::action(game, a)), batch)
            }
        };
        (batch, detail)
    }

    /// Every part is looked up against the same pre-move position. A
    /// missing occurrence must not silently shorten the recorded order.
    pub(super) fn ordered<'a>(
        game: &Game,
        board: &Value,
        actions: impl Iterator<Item = &'a Action>,
    ) -> Option<Self> {
        let visible = Faces::new(board);
        let targets = actions
            .map(|action| {
                let (id, handle, instruction) =
                    view::ordered_instruction(game, action)?.description();
                let face = visible
                    .0
                    .get(handle.as_str())
                    .filter(|p| p["id"] == id.name());
                let card = CardRef {
                    id,
                    uid: face.map(|_| handle),
                    face: face.and_then(|p| p["face"].as_u64()).filter(|n| *n != 0),
                };
                Some(Target::Ordered { card, instruction })
            })
            .collect::<Option<Vec<_>>>()?;
        (!targets.is_empty()).then_some(Self {
            targets,
            action: GroupAction::Order,
        })
    }

    pub(super) fn selected(
        view: &Value,
        game: &Game,
        actions: impl Iterator<Item = Action>,
    ) -> Option<Self> {
        Self::from_offers(
            view,
            actions.map(|a| (view::action(game, &a), game.recorded_selection(&a))),
            Batch::Select,
        )
    }

    pub(super) fn capture(
        view: &Value,
        offers: impl Iterator<Item = Value>,
        batch: Batch,
    ) -> Option<Self> {
        Self::from_offers(view, offers.map(|offer| (offer, None)), batch)
    }

    /// The engine validates the complete batch. Never turn a missing face
    /// or quote into an invalid move, a fabricated price, or a partial list.
    fn from_offers(
        view: &Value,
        offers: impl Iterator<Item = (Value, Option<PickPurpose>)>,
        batch: Batch,
    ) -> Option<Self> {
        let mut action = match batch {
            Batch::SkipFaceup => GroupAction::ArchivesPass { tools: Vec::new() },
            Batch::Select => GroupAction::Select {
                verb: view["pickGroup"]["commit"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(batch.caption())
                    .into(),
                source: None,
                purpose: None,
            },
            Batch::Collect => GroupAction::Collect(0),
            Batch::Order => GroupAction::Order,
        };

        let visible = Faces::new(view);
        if let GroupAction::Select { source, .. } = &mut action {
            let focus = &view["focus"];
            *source = visible.reference(&focus["uid"], &focus["id"]);
        }
        let mut targets = Vec::with_capacity(offers.size_hint().0);
        for (offer, term) in offers {
            if let GroupAction::Select { purpose, .. } = &mut action {
                if targets.is_empty() {
                    *purpose = term;
                } else if *purpose != term {
                    *purpose = None;
                }
            }
            if let GroupAction::ArchivesPass { tools } = &mut action
                && offer["accessSource"].is_string()
            {
                // A decline names a tool by title. The optional scope is a
                // separate list of faceup physical copies, including repeats.
                tools.push(visible.reference(&Value::Null, &offer["accessSource"])?);
                continue;
            }
            let target = if matches!(&action, GroupAction::Select { .. }) {
                Reference::at(&visible, view, &offer["card"], &offer["id"])?
            } else {
                Reference::Card(visible.reference(&offer["card"], &offer["id"])?)
            };
            targets.push(Target::Card(target));
            if let GroupAction::Collect(total) = &mut action {
                let n = offer["triggerIncome"].as_u64().filter(|n| *n > 0)?;
                *total = total.checked_add(u32::try_from(n).ok()?)?;
            }
        }
        match &action {
            GroupAction::ArchivesPass { tools } if tools.is_empty() => None,
            GroupAction::ArchivesPass { .. } => Some(Self { targets, action }),
            _ => (!targets.is_empty()).then_some(Self { targets, action }),
        }
    }

    pub(super) fn kind(&self) -> &'static str {
        match self.action {
            GroupAction::ArchivesPass { .. } => "archives-pass",
            GroupAction::Collect(_) => "collect",
            GroupAction::Order => "order",
            GroupAction::Select { .. } => "select",
        }
    }

    pub(super) fn caption(&self) -> String {
        let (prefix, separator) = match &self.action {
            GroupAction::ArchivesPass { tools } => {
                let names = tools
                    .iter()
                    .map(|t| t.id.card().title.as_str())
                    .collect::<Vec<_>>();
                (
                    format!("Skip {} on faceup discards this breach", names.join(", ")),
                    ", ",
                )
            }
            GroupAction::Collect(n) => (format!("Collect {n}₡"), ", "),
            GroupAction::Order => ("Resolve in order".to_owned(), " → "),
            GroupAction::Select { verb, .. } => (verb.clone(), ", "),
        };
        if self.targets.is_empty() {
            return prefix;
        }
        let titles = self
            .targets
            .iter()
            .map(|target| {
                messages::english(&target.title()).unwrap_or_else(|_| "Facedown card".into())
            })
            .collect::<Vec<_>>();
        format!("{prefix} · {}", titles.join(separator))
    }

    pub(super) fn message(&self) -> Value {
        let names = |cards: &[CardRef], separator: &str| {
            let mut list = json!({"key":"@join","args":{"separator":separator}});
            for (i, card) in cards.iter().enumerate() {
                list["args"][i.to_string()] = trace7_live::manual::view::printed_title(card.id);
            }
            list
        };
        let (prefix, separator) = match &self.action {
            GroupAction::ArchivesPass { tools } => (
                json!({"key":"Skip {0} on faceup discards this breach","args":{"0":names(tools,", ")}}),
                ", ",
            ),
            GroupAction::Collect(n) => (json!({"key":"Collect {0}₡","args":{"0":n}}), ", "),
            GroupAction::Order => (json!({"key":"Resolve in order"}), " → "),
            GroupAction::Select { verb, .. } => (json!({"key":verb}), ", "),
        };
        if self.targets.is_empty() {
            return prefix;
        }
        let mut targets = json!({"key":"@join","args":{"separator":separator}});
        for (i, target) in self.targets.iter().enumerate() {
            targets["args"][i.to_string()] = target.title();
        }
        json!({"key":"@join","args":{"separator":" · ","0":prefix,"1":targets}})
    }

    pub(super) fn movement(&self, actor: &str) -> Value {
        match &self.action {
            GroupAction::ArchivesPass { tools } => {
                let mut mov = json!({"kind":"archives-pass","actor":actor,"tools":tools});
                if !self.targets.is_empty() {
                    mov["targets"] = json!(self.targets);
                }
                mov
            }
            GroupAction::Collect(n) => {
                json!({"kind":"collect","actor":actor,"credits":n,"targets":self.targets})
            }
            GroupAction::Order => {
                json!({"kind":"order","actor":actor,"deck":false,"targets":self.targets})
            }
            GroupAction::Select {
                source, purpose, ..
            } => {
                let mut mov = json!({"kind":"select","actor":actor,"targets":self.targets});
                if let Some(s) = source {
                    mov["source"] = json!(s);
                }
                if let Some(p) = purpose {
                    mov["purpose"] = json!(p);
                }
                mov
            }
        }
    }
}

type Board = Map<String, Value>;

/// A compact board and the grant that selected its contents. A public log,
/// a Runner recording and a full replay can all face the Runner. Neither
/// the orientation nor the presence of a deck order proves the audience.
/// Keep the proof private to the stream. It is never included in a tape.
pub(super) struct Recorded {
    grant: View,
    value: Value,
}

impl Recorded {
    pub(super) fn as_value(&self) -> &Value {
        &self.value
    }

    /// The archive reader authenticates the position and applies its own
    /// schema and disclosure masks. Bind the audience at projection, before
    /// any of the caller's replay metadata is attached.
    pub(super) fn archived(
        step: &trace7_archive::Position,
        authorized: &super::legacy::Projection,
    ) -> Result<Self, String> {
        use super::legacy::viewer;
        let (actor, grant) = authorized.audience();
        let value = match grant {
            View::Seat(side) => step.project(viewer(side)),
            View::Full => step.full_replay(viewer(actor)),
            View::Public => return Err(super::ARCHIVE.into()),
        }
        .map_err(|err| match err {
            trace7_archive::Error::MissingPerspective => "This recording lacks that perspective",
            _ => super::ARCHIVE,
        })?;
        Ok(Self { grant, value })
    }

    pub(super) fn watch(self, actor: Side, grant: View) -> Result<Value, String> {
        if self.grant != grant
            || !(grant == View::Seat(actor) || grant == View::Full)
            || self.value["side"] != actor.name()
        {
            return Err(super::ARCHIVE.into());
        }
        let mut view = self.value;
        messages::expand(&mut view)?;
        Ok(view)
    }
}

pub(super) fn recorded(view: Projected) -> Result<Recorded, String> {
    Ok(Recorded {
        grant: view.grant(),
        value: compact_fields(view.into_value())?,
    })
}

// Isolated caption, field and delta tests use synthetic board fragments
// which do not have a seat. They cannot be passed to a production stream.
#[cfg(test)]
pub(super) fn compact(view: Value) -> Result<Value, String> {
    compact_fields(view)
}

pub(super) struct Position {
    pub rev: i32,
    pub at: Option<u64>,
    pub view: Recorded,
    pub movement: Value,
    pub label: String,
}
const INVALID: &str = "Invalid request";
const INCOMPLETE: &str = "This recording is incomplete.";
const TOO_LARGE: &str = "Replay exceeds 32 MiB. Open the final board or match log instead.";
const MAX_BYTES: usize = 32 * 1024 * 1024;
const RECENT: usize = 64;
const PAGE_SIZE: usize = 1024;

#[derive(Copy, Clone, PartialEq, Eq)]
enum Format {
    Expanded = 1,
    Compact = 2,
    Playback = 3,
}

impl Format {
    // Early clients omitted the version. An explicit unsupported request
    // must never select a different cursor model or a larger response.
    fn requested(frame: &Value) -> Result<Self, String> {
        let Some(value) = frame.get("formatVersion") else {
            return Ok(Self::Expanded);
        };
        let version = integer(value)?;
        [Self::Expanded, Self::Compact, Self::Playback]
            .into_iter()
            .find(|format| *format as i64 == version)
            .ok_or_else(|| INVALID.into())
    }
}

fn integer(value: &Value) -> Result<i64, String> {
    value
        .as_f64()
        .filter(|n| n.fract() == 0.0 && n.abs() <= 9_007_199_254_740_991.0)
        .map(|n| n as i64)
        .ok_or_else(|| INVALID.into())
}

fn side(value: &Value) -> Result<Side, String> {
    match value.as_str() {
        Some("corp") => Ok(Side::Corp),
        Some("runner") => Ok(Side::Runner),
        _ => Err(INCOMPLETE.into()),
    }
}
fn seat(value: &Value) -> Result<&'static str, String> {
    Ok(side(value)?.name())
}

pub(super) const EXPIRED: &str = "The recording expired. The result is still in Match history.";

pub(super) fn available(brief: &Value) -> Result<(), String> {
    if brief["winner"].is_null() {
        return Ok(());
    }
    check_deadline(
        brief["replayExpired"] == true,
        brief["replayExpiresAt"].as_u64(),
        crate::native::now(),
    )
}

pub(super) fn check_deadline(expired: bool, deadline: Option<u64>, at: u64) -> Result<(), String> {
    if expired || deadline.is_some_and(|t| t <= at) {
        return Err(EXPIRED.into());
    }
    Ok(())
}

pub(super) fn log_through(frame: &Value, brief: &Value) -> Result<i64, String> {
    if integer(&frame["branch"]).ok() != Some(integer(&brief["branch"])?) {
        return Err("The match was rewound. Reopen the log.".into());
    }
    let through = integer(&frame["revision"])?;
    if !(0..=integer(&brief["revision"])?).contains(&through) {
        return Err(INVALID.into());
    }
    Ok(through)
}

fn detail_after(frame: &Value, through: i64) -> Result<Option<i64>, String> {
    let after = frame.get("after").map(integer).transpose()?;
    if after.is_some_and(|n| !(-1..through).contains(&n)) {
        return Err(INVALID.into());
    }
    Ok(after)
}

/// Limit board construction to the requested log page. Include the previous
/// board as context for the first browser delta. Branch links are still
/// checked across the whole recording before any of the result is returned.
pub(super) fn projection_range(
    op: &str,
    frame: &Value,
    brief: &Value,
    path: &[(i32, i32)],
) -> Result<std::ops::Range<usize>, String> {
    if op != "log" {
        return Ok(0..path.len());
    }
    let through = log_through(frame, brief)?;
    let end = path.partition_point(|&(rev, _)| i64::from(rev) <= through);
    if frame["details"] != true {
        return Ok(0..end);
    }
    let start = match detail_after(frame, through)? {
        None => end.saturating_sub(RECENT),
        Some(-1) => 0,
        Some(after) => {
            path[..end]
                .binary_search_by_key(&after, |&(rev, _)| i64::from(rev))
                .map_err(|_| INCOMPLETE)?
                + 1
        }
    };
    if start == end {
        return Err(INCOMPLETE.into());
    }
    Ok(start.saturating_sub(1)..end.min(start + PAGE_SIZE))
}

#[cfg(test)]
fn reply(op: &str, frame: &Value, brief: &Value, steps: Vec<Step>) -> Result<Value, String> {
    let mut stream = if op == "adminReplay" {
        Stream::granted(op, frame, brief, side(&brief["side"])?, View::Full)?
    } else {
        Stream::new(op, frame, brief)?
    };
    for step in steps {
        stream.push(step)?;
    }
    stream.finish()
}

// Preserve assembled English literally, including braces in printed titles.
// The browser can localize the surrounding seat and standard move names.
pub(super) fn literal(text: &str) -> Value {
    if matches!(
        text,
        "Keep hand" | "Redraw hand" | "Gain 1 credit" | "End turn" | "Jack out" | "Pass priority"
    ) {
        return json!({"key":text});
    }
    json!({"key":"@legacy","args":{"0":text}})
}

/// Project exactly one caption per visible event. The parallel English
/// array can supply a missing caption for a text-only recording, but can
/// never supply a card reference, a link or another spelling of a message.
pub(super) fn log_rows(view: &Value) -> Result<Value, String> {
    let typed = view
        .get("logMessages")
        .map(|value| value.as_array().ok_or(INCOMPLETE))
        .transpose()?;
    let mut rows = if let Some(lines) = view.get("log") {
        let lines = lines.as_array().ok_or(INCOMPLETE)?;
        if typed.is_some_and(|rows| rows.len() != lines.len()) {
            return Err(INCOMPLETE.into());
        }
        let mut result = Vec::with_capacity(lines.len());
        for (i, line) in lines.iter().enumerate() {
            let text = line.as_str().ok_or(INCOMPLETE)?;
            let entry = match typed.map(|rows| &rows[i]) {
                Some(row) => {
                    if row.get("raw").is_some_and(|raw| raw != line) {
                        return Err(INCOMPLETE.into());
                    }
                    row.clone()
                }
                None => json!({"kind":"other","message":literal(text)}),
            };
            result.push(entry);
        }
        result
    } else {
        typed.ok_or(INCOMPLETE)?.clone()
    };
    for row in &mut rows {
        messages::canonical(row)?;
    }
    Ok(Value::Array(rows))
}

/// A few historical views arrive with only an English array. Make the
/// expanded representation agree with the same projection used for export.
pub(super) fn populate_log(view: &mut Value) -> Result<(), String> {
    let Value::Array(mut rows) = log_rows(view)? else {
        return Err(INCOMPLETE.into());
    };
    let mut text = Vec::with_capacity(rows.len());
    for row in &mut rows {
        row["raw"] = Value::String(messages::english(&row["message"])?);
        text.push(row["raw"].clone());
    }
    view["log"] = Value::Array(text);
    view["logMessages"] = Value::Array(rows);
    Ok(())
}

// Match engine/playbackBoard.ts for native browser projections. Opt in to
// visible fields. A future live control cannot expand the archive by default.
fn compact_fields(mut view: Value) -> Result<Value, String> {
    let drawn = view["winner"] == "draw";
    if drawn != (view["winCondition"] == "simultaneousPoints")
        || drawn && (view["phase"] != "finished" || !view["agendaWin"].is_null())
    {
        return Err(INCOMPLETE.into());
    }
    let messages = log_rows(&view)?;
    let fields = view.as_object_mut().ok_or(INCOMPLETE)?;
    if let Some(label) = fields
        .get("winCondition")
        .and_then(Value::as_str)
        .and_then(trace7_live::manual::view::win_label)
        && fields.get("reason").and_then(Value::as_str) == Some(label)
    {
        fields.remove("reason");
    }

    fields.insert("logMessages".into(), messages);
    if let Some(resources) = fields.get_mut("resources").and_then(Value::as_array_mut) {
        for resource in resources {
            let row = resource.as_object_mut().ok_or(INCOMPLETE)?;
            // The compact wire carries localizable messages. Expanded
            // labels are reconstructed by the reader for its locale.
            for (field, message) in [("source", "sourceMessage"), ("bank", "bankMessage")] {
                if row.contains_key(message) {
                    row.remove(field);
                }
            }
        }
    }
    super::perspective::ReadOnly::Recording
        .filter(&mut view)
        .map_err(|_| INCOMPLETE)?;
    super::wire::history(&mut view);
    // The browser expands these markers only against this same seat's
    // visible event or exact cause, never a following view.
    messages::compact_links(&mut view)?;
    Ok(view)
}

// Reuse a verified suffix only. Counts distinguish identical consecutive
// events, including native one-line windows. Older archives had no counts.
fn overlap(before: &[Value], next: &[Value], old: Option<u64>, new: Option<u64>) -> usize {
    if let (Some(old), Some(new)) = (old, new) {
        let Some(added) = new.checked_sub(old) else {
            return 0;
        };
        let keep = next.len().saturating_sub(added as usize);
        if keep <= before.len() && before[before.len() - keep..] == next[..keep] {
            return keep;
        }
        return 0;
    }
    let mut keep = before.len().min(next.len());
    while keep > 0 && before[before.len() - keep..] != next[..keep] {
        keep -= 1;
    }
    keep
}

// The wire protocol merges player fields, with null denoting removal.
// A changed server updates just its slot if no site appeared or moved.
fn changes(old: &Board, new: &Board, root: bool) -> Board {
    let mut delta = Board::new();
    for (k, v) in new {
        if root
            && matches!(k.as_str(), "logMessages" | "events")
            && let (Some(before), Some(next)) = (old.get(k).and_then(Value::as_array), v.as_array())
        {
            let log = k == "logMessages";
            let counter = if log { "logCount" } else { "eventCount" };
            let keep = overlap(
                before,
                next,
                old.get(counter).and_then(Value::as_u64),
                new.get(counter).and_then(Value::as_u64),
            );
            // playbackDelta.ts always replaces an event window with zero
            // overlap, even across consecutive steps with no events.
            if !log && keep == 0 {
                delta.insert(k.clone(), v.clone());
            } else if keep != before.len() || keep != next.len() {
                if !log || keep != before.len() {
                    delta.insert(
                        if log { "logDrop" } else { "eventDrop" }.into(),
                        json!(before.len() - keep),
                    );
                }
                if keep < next.len() {
                    delta.insert(k.clone(), Value::Array(next[keep..].to_vec()));
                }
            }
            continue;
        }
        if old.get(k) == Some(v) {
            continue;
        }
        if root && matches!(k.as_str(), "corp" | "runner") {
            let part = changes(old[k].as_object().unwrap(), v.as_object().unwrap(), false);
            delta.insert(k.clone(), Value::Object(part));
        } else if root
            && k == "servers"
            && let (Some(a), Some(b)) = (old.get(k).and_then(Value::as_array), v.as_array())
            && a.len() == b.len()
            && a.iter()
                .zip(b)
                .all(|(x, y)| x.is_object() && y.is_object() && x["id"] == y["id"])
        {
            let mut sites = Board::new();
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    sites.insert(
                        i.to_string(),
                        Value::Object(changes(
                            x.as_object().unwrap(),
                            y.as_object().unwrap(),
                            false,
                        )),
                    );
                }
            }
            delta.insert("serverChanges".into(), Value::Object(sites));
        } else {
            delta.insert(k.clone(), v.clone());
        }
    }
    for k in old.keys() {
        if !new.contains_key(k) {
            delta.insert(k.clone(), Value::Null);
        }
    }
    delta
}

fn append(
    previous: &mut Option<Board>,
    board: Board,
    mut entry: Value,
    at: Option<u64>,
    private: bool,
) -> Value {
    let patch = match previous.as_ref() {
        Some(old) => changes(old, &board, true),
        None => board.clone(),
    };
    // Re-emitting an unchanged empty window is a wire detail. It must
    // not reveal the time of an otherwise invisible private decision.
    let visible = || {
        patch.keys().any(|key| {
            key != "events" || previous.as_ref().and_then(|p| p.get(key)) != board.get(key)
        })
    };
    if let Some(at) = at
        && (!private || visible())
    {
        entry["recordedAt"] = json!(at);
    }
    entry["board"] = Value::Object(patch);
    *previous = Some(board);
    entry
}

pub(super) fn first_new_line(
    previous: &[Value],
    next: &[Value],
    count: Option<u64>,
    end: Option<u64>,
) -> usize {
    match (count, end) {
        (Some(before), Some(after)) => next
            .len()
            .saturating_sub(after.saturating_sub(before) as usize),
        _ => overlap(previous, next, count, end),
    }
}

#[test]
fn old_log_windows_compare_disclosures_even_when_the_words_are_identical() {
    let runner = json!({"kind":"other","side":"runner","message":{"key":"Keep hand"}});
    let corp = json!({"kind":"other","side":"corp","message":{"key":"Keep hand"}});
    let first = json!({"cause":{"kind":"rule","rule":"opening"}, "side":"corp",
                       "kind":"other","message":{"key":"Keep hand"}});
    let second = json!({"cause":{"kind":"hidden"}, "side":"corp",
                        "kind":"other","message":{"key":"Keep hand"}});
    let before = [first.clone()];
    assert_eq!(first_new_line(&[runner], &[corp], None, None), 0);
    assert_eq!(first_new_line(&before, &[first, second], None, None), 1);
}

fn playback_move(
    actor: &str,
    side: &str,
    kind: &str,
    label: &str,
    message: Option<Value>,
) -> Value {
    if actor != side && side != "omni" {
        return json!({"kind":"private","actor":actor});
    }
    match kind {
        "keep" | "mulligan" | "end-turn" | "jack-out" | "credit" | "draw" | "purge"
        | "remove-tag" | "concede" | "respond" | "cancel-order" | "pass" => {
            json!({"kind":kind,"actor":actor})
        }
        // A label doesn't prove the exact target, host, or price of a more
        // complex action. Retain its caption without inventing those facts.
        _ => {
            json!({"kind":"legacy","actor":actor,"message":message.unwrap_or_else(||literal(label))})
        }
    }
}

fn legacy_caption(actor: &str, side: &str, label: &str, opening: bool) -> (String, Value) {
    if opening {
        return ("Opening deal".into(), json!({"key":"Opening deal"}));
    }
    if actor != side && side != "omni" {
        let key = format!("{actor} decision");
        return (key.clone(), json!({"key":key}));
    }
    let message =
        json!({"key":"@join","args":{"0":{"key":actor},"1":literal(label),"separator":" · "}});
    (format!("{actor} · {label}"), message)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(super) fn recording(side: &str) -> (Value, Vec<Step>) {
        let actor = match side {
            "runner" => Side::Runner,
            "corp" => Side::Corp,
            _ => panic!("invalid fixture seat"),
        };
        recording_for(side, View::Seat(actor))
    }

    fn recording_for(side: &str, grant: View) -> (Value, Vec<Step>) {
        // 2 and 3 were discarded by an earlier rewind. Both surviving
        // decisions have the same public caption, but distinct timestamps.
        let opening = json!({
            "side":side, "decision":"runner", "actions":[{"key":"private-capability"}],
            "corp":{}, "runner":{}, "log":[], "logCount":0, "servers":[{"id":"hq","ice":[]}],
        });
        let mut first = opening.clone();
        first["log"] = json!(["Opponent decision"]);
        first["logCount"] = 1.into();
        let mut last = first.clone();
        last["winner"] = "corp".into();
        last["logCount"] = 2.into();
        last["servers"][0]["ice"] = json!([{"uid":"a"}]);
        let brief = json!({"winner":"corp","side":side,"revision":4,"branch":1,"version":"test"});
        (
            brief,
            vec![
                Step {
                    rev: 0,
                    at: Some(100),
                    label: String::new(),
                    message: None,
                    view: Projected::for_test(grant, opening),
                    kind: String::new(),
                    by: None,
                    group: None,
                    detail: None,
                },
                Step {
                    rev: 1,
                    at: Some(101),
                    label: "Draw".into(),
                    message: None,
                    view: Projected::for_test(grant, first),
                    kind: "draw".into(),
                    by: Some(Side::Runner),
                    group: None,
                    detail: None,
                },
                Step {
                    rev: 4,
                    at: Some(104),
                    label: "hidden choice".into(),
                    message: None,
                    view: Projected::for_test(grant, last),
                    kind: "select".into(),
                    by: Some(Side::Runner),
                    group: None,
                    detail: None,
                },
            ],
        )
    }

    #[test]
    fn same_orientation_does_not_authorize_another_audiences_history() {
        let runner = Side::Runner;
        let frame = json!({"details":true,"branch":1,"revision":0});
        let audiences = [View::Seat(runner), View::Public, View::Full];
        for grant in audiences {
            for source in audiences {
                if grant == source {
                    continue;
                }
                // No deck order or distinguishing metadata. Public and
                // full projections can legitimately face the same player.
                let (brief, mut other) = recording_for("runner", source);
                let mut stream = Stream::granted("log", &frame, &brief, runner, grant).unwrap();
                let step = other.remove(0);
                assert!(stream.push(step.clone()).is_err());
                let position = Position {
                    rev: 0,
                    at: step.at,
                    view: recorded(step.view).unwrap(),
                    movement: json!({"kind":"opening"}),
                    label: String::new(),
                };
                assert!(stream.position(position).is_err());
                // Neither attempt advances the stream's authenticated head.
                stream
                    .push(recording_for("runner", grant).1.remove(0))
                    .unwrap();
                assert_eq!(
                    stream.finish().unwrap()["steps"].as_array().unwrap().len(),
                    1
                );
            }
        }
    }

    #[test]
    fn incomplete_group_projection_never_claims_a_partial_payout_or_links_a_hidden_focus() {
        let view = json!({
            "focus":{"uid":"hidden"},
            "rig":[{"uid":"a","id":"daily_casts"},{"uid":"b","id":"daily_casts"}]
        });
        let offers = [json!({"card":"a","triggerIncome":2}), json!({"card":"b"})];
        assert!(Group::capture(&view, offers.into_iter(), Batch::Collect).is_none());

        let group =
            Group::capture(&view, [json!({"card":"a"})].into_iter(), Batch::Select).unwrap();
        assert_eq!(group.caption(), "Choose · Daily Casts");
        assert_eq!(
            group.movement("runner"),
            json!({
                "kind":"select","actor":"runner","targets":[{"uid":"a","id":"daily_casts"}]
            })
        );
    }

    #[test]
    fn grouped_payouts_keep_duplicate_copy_order_and_only_reveal_it_to_the_actor() {
        let prior = json!({"rig":[
            {"uid":"a", "id":"daily_casts"}, {"uid":"b", "id":"daily_casts"}
        ]});
        let offers = ["b", "a"].map(|uid| {
            json!({
                "id":"daily_casts","card":uid,"triggerIncome":2,"key":"private-capability"
            })
        });
        for side in ["runner", "corp"] {
            let (brief, mut steps) = recording(side);
            let group = Group::capture(&prior, offers.clone().into_iter(), Batch::Collect).unwrap();
            assert_eq!(group.caption(), "Collect 4₡ · Daily Casts, Daily Casts");
            steps[1].label = group.caption();
            steps[1].kind = group.kind().into();
            steps[1].group = Some(group);
            let tape = reply(
                "replay",
                &json!({"formatVersion":3,"perspective":side}),
                &brief,
                steps,
            )
            .unwrap();
            let expected = if side == "runner" {
                json!({"kind":"collect","actor":"runner","credits":4,"targets":[
                    {"id":"daily_casts","uid":"b"},{"id":"daily_casts","uid":"a"}
                ]})
            } else {
                assert!(!tape.to_string().contains("daily_casts"));
                json!({"kind":"private","actor":"runner"})
            };
            assert_eq!(tape["steps"][1]["move"], expected);
            assert!(!tape.to_string().contains("private-capability"));
        }
    }

    #[test]
    fn a_repeated_trigger_preserves_the_order_of_visible_targets_only_for_the_actor() {
        let prior =
            json!({"rig":[{"uid":"fund","id":"algo_trading"},{"uid":"other","id":"daily_casts"}]});
        for side in ["runner", "corp"] {
            let offers = [
                ("fund", "fundDeposit"),
                ("other", "turnStart"),
                ("fund", "fundInterest"),
            ]
            .map(|(card, trigger)| json!({"card":card,"trigger":trigger,"key":"private-key"}));
            let group = Group::capture(&prior, offers.into_iter(), Batch::Order).unwrap();
            let (brief, mut steps) = recording(side);
            steps[1].kind = group.kind().into();
            steps[1].label = group.caption();
            steps[1].group = Some(group);
            let tape = reply(
                "replay",
                &json!({"formatVersion":3,"perspective":side}),
                &brief,
                steps,
            )
            .unwrap();
            let movement = &tape["steps"][1]["move"];
            if side == "runner" {
                assert_eq!(
                    movement["targets"],
                    json!([
                        {"id":"algo_trading","uid":"fund"},
                        {"id":"daily_casts","uid":"other"},
                        {"id":"algo_trading","uid":"fund"}
                    ])
                );
            } else {
                assert_eq!(movement, &json!({"kind":"private","actor":"runner"}));
                assert!(!tape.to_string().contains("algo_trading"));
            }
            for hidden in ["private-key", "fundDeposit", "fundInterest"] {
                assert!(!tape.to_string().contains(hidden));
            }
        }
    }

    #[test]
    fn order_uses_visible_hosted_copies_and_cancellation_uses_the_recorded_actor() {
        let prior = json!({"servers":[{"ice":[{"uid":"hidden-slot",
            "hosted":[{"uid":"program","id":"botulus"}]
        }]}]});
        let offers = [
            json!({"id":"botulus","card":"program"}),
            json!({"id":"fermenter","card":"not-on-board"}),
        ];
        let order = Group::capture(&prior, offers.into_iter(), Batch::Order).unwrap();
        assert_eq!(order.caption(), "Resolve in order · Botulus → Fermenter");
        let (brief, mut steps) = recording("runner");
        steps[1].kind = order.kind().into();
        steps[1].group = Some(order);
        steps[1].view.test_mut()["decision"] = "corp".into();
        steps[2].kind = "cancel-order".into();
        let tape = reply(
            "replay",
            &json!({"formatVersion":3,"perspective":"runner"}),
            &brief,
            steps,
        )
        .unwrap();
        assert_eq!(
            tape["steps"][1]["move"],
            json!({
                "kind":"order","actor":"runner","deck":false,
                "targets":[{"id":"botulus","uid":"program"},{"id":"fermenter"}]
            })
        );
        assert_eq!(
            tape["steps"][2]["move"],
            json!({"kind":"cancel-order","actor":"runner"})
        );
    }

    #[test]
    fn empty_event_windows_round_trip_without_dating_hidden_moves() {
        let (brief, mut steps) = recording("corp");
        steps[0].view.test_mut()["events"] = json!([]);
        steps[0].view.test_mut()["eventCount"] = json!(0);
        steps[1].view = steps[0].view.clone();
        steps[2].view.test_mut()["events"] = json!([]);
        steps[2].view.test_mut()["eventCount"] = json!(0);
        let frame = json!({"formatVersion":3,"perspective":"corp"});
        let tape = reply("replay", &frame, &brief, steps).unwrap();
        let quiet = &tape["steps"][1];
        assert_eq!(quiet["board"], json!({"events":[]}));
        assert!(quiet.get("recordedAt").is_none());
        let last = &tape["steps"][2];
        assert_eq!(last["board"]["events"], json!([]));
        assert_eq!(last["recordedAt"], 104);
    }

    #[test]
    fn event_links_survive_a_rewind_and_a_replay_page_boundary() {
        let (brief, mut steps) = recording("corp");
        let initial = json!({"kind":"reveal","eventId":"opening","at":1});
        let result = json!({"kind":"toHand","eventId":"result","at":2,
            "revealEvent":"opening","ownerEvent":"opening","cause":{"kind":"event","event":"opening"}});
        steps[1].view.test_mut()["eventCount"] = 1.into();
        steps[1].view.test_mut()["events"] = json!([initial]);
        steps[2].view.test_mut()["eventCount"] = 2.into();
        steps[2].view.test_mut()["events"] = json!([initial, result]);
        steps[2].view.test_mut()["resources"] = json!([{"transactionId":"debit-a","bankUid":"bank-a","fundingEvent":"result",
                "cause":{"kind":"card","playEvent":"opening"}},
                {"transactionId":"debit-b","bankUid":"bank-b","fundingEvent":"result",
                "cause":{"kind":"card","playEvent":"opening"}}]);
        steps[2].view.test_mut()["boardReceipts"] = json!([{"event":"result","kind":"move"}]);

        let cursor = json!({"details":true,"branch":1,"revision":4,"after":1});
        let page = reply("log", &cursor, &brief, steps.clone()).unwrap();
        assert_eq!(page["previous"]["board"]["events"], json!([initial]));
        let frame = json!({"formatVersion":3,"perspective":"corp"});
        let replay = reply("replay", &frame, &brief, steps).unwrap();
        for patch in [&page["steps"][0]["board"], &replay["steps"][2]["board"]] {
            assert_eq!(patch["events"], json!([result]));
            assert_eq!(patch["eventCount"], 2);
            assert_eq!(patch["resources"][0]["fundingEvent"], result["eventId"]);
            for (i, (transaction, bank)) in [("debit-a", "bank-a"), ("debit-b", "bank-b")]
                .iter()
                .enumerate()
            {
                assert_eq!(patch["resources"][i]["transactionId"], *transaction);
                assert_eq!(patch["resources"][i]["bankUid"], *bank);
            }
            assert_eq!(
                patch["resources"][0]["cause"]["playEvent"],
                initial["eventId"]
            );
            assert_eq!(patch["boardReceipts"][0]["event"], result["eventId"]);
        }
    }

    #[test]
    fn a_caption_cannot_supply_a_native_payment_source() {
        let mut board = json!({
            "logCount":1, "logMessages":[{"kind":"economy","message":{"key":"Gain credit"},
                "cause":{"kind":"card","id":"daily_casts","uid":"other-copy"}}],
            "resources":[{"owner":1,"sourceId":"daily_casts","transactionId":"debit"}]
        });
        messages::compact_links(&mut board).unwrap();
        assert_eq!(board["resources"][0]["sourceId"], "daily_casts");
        assert!(board["resources"][0].get("via").is_none());
        let mut roundtrip = board.clone();
        messages::expand(&mut roundtrip).unwrap();
        assert_eq!(roundtrip["resources"], board["resources"]);
        let mut forged = board.clone();
        forged["resources"][0]
            .as_object_mut()
            .unwrap()
            .remove("sourceId");
        forged["resources"][0]["via"] = "copy".into();
        assert!(messages::expand(&mut forged).is_err());
        board["resources"][0]
            .as_object_mut()
            .unwrap()
            .remove("transactionId");
        messages::compact_links(&mut board).unwrap();
        assert_eq!(board["resources"][0]["via"], "card");
    }

    #[test]
    fn expanding_a_payment_must_not_substitute_another_visible_event() {
        let compact = json!({
            "logMessages":[],"eventCount":12,
            "events":[
                {"eventId":"12","cause":{"kind":"card","id":"daily_casts","uid":"one"}},
                {"eventId":"second","cause":{"kind":"card","id":"telework_contract","uid":"two"}}
            ],
            "resources":[{"via":"copy","cause":{"kind":"event","event":"12"}}]
        });
        let mut view = compact.clone();
        messages::expand(&mut view).unwrap();
        assert_eq!(view["resources"][0]["sourceUid"], "one");
        for reference in [json!("hidden"), json!(12)] {
            let mut missing = compact.clone();
            missing["resources"][0]["cause"]["event"] = reference;
            assert!(messages::expand(&mut missing).is_err());
        }
        let mut legacy = compact;
        for event in legacy["events"].as_array_mut().unwrap() {
            event.as_object_mut().unwrap().remove("eventId");
        }
        legacy["resources"][0]["cause"]["event"] = 12.into();
        messages::expand(&mut legacy).unwrap();
        assert_eq!(legacy["resources"][0]["sourceUid"], "two");
    }

    #[test]
    fn report_cursors_use_authorized_branch_and_skip_preferences() {
        let (mut brief, mut steps) = recording_for("runner", View::Full);
        let frame =
            json!({"formatVersion":3,"admin":true,"perspective":"omni","reportedRevision":0});
        assert!(reply("replay", &frame, &brief, steps.clone()).is_err());
        brief["reportedRevision"] = 4.into();
        steps[1].kind = "preference".into();
        let tape = reply("adminReplay", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(tape["reportedMove"], 1);
        assert_eq!(tape["steps"].as_array().unwrap().len(), 2);
        assert!(!tape.to_string().contains("private-capability"));
        brief["reportedRevision"] = 2.into();
        assert!(reply("adminReplay", &frame, &brief, steps).is_err());
    }

    #[test]
    fn repeated_lines_survive_paging_on_a_rewound_branch() {
        let (brief, steps) = recording("corp");
        let mut frame = json!({"details":true,"branch":1,"revision":4,"after":1});
        let page = reply("log", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(page["previous"]["step"], 1);
        let row = &page["steps"][0];
        assert_eq!(row["step"], 4);
        assert_eq!(row["recordedAt"], 104);
        assert_eq!(row["board"]["logDrop"], 1);
        assert_eq!(row["board"]["logMessages"].as_array().unwrap().len(), 1);
        assert_eq!(row["board"]["serverChanges"]["0"]["ice"][0]["uid"], "a");
        frame["after"] = 2.into();
        assert_eq!(
            reply("log", &frame, &brief, steps.clone()).unwrap_err(),
            INCOMPLETE
        );
        frame["details"] = false.into();
        frame["revision"] = 1.into();
        assert_eq!(
            reply("log", &frame, &brief, steps.clone()).unwrap(),
            json!(["Opponent decision"])
        );
        frame["branch"] = 0.into();
        assert_eq!(
            reply("log", &frame, &brief, steps).unwrap_err(),
            "The match was rewound. Reopen the log."
        );
    }

    #[test]
    fn spectator_logs_never_include_draw_order_even_with_full_visibility() {
        let (mut brief, mut steps) = recording_for("runner", View::Full);
        steps[0].view.test_mut()["corp"]["deckOrder"] = json!(["hedge_fund"]);
        steps[0].view.test_mut()["runner"]["hand"] = json!([{"id":"sure_gamble","uid":"card"}]);
        let frame = json!({"details":true,"branch":1,"revision":4,"spectatorPerspective":"omni"});
        assert!(reply("log", &frame, &brief, steps.clone()).is_err());
        brief["spectatorPerspective"] = "omni".into();
        assert!(reply("log", &frame, &brief, steps.clone()).is_err());
        let mut stream = Stream::granted("log", &frame, &brief, Side::Runner, View::Full).unwrap();
        let pins = json!({"hedge_fund":"01110","sure_gamble":"01050"});
        stream.prints = RecordingPrints::new([Some(&pins), None]);
        for step in steps {
            stream.push(step).unwrap();
        }
        let page = stream.finish().unwrap();
        assert!(!page.to_string().contains("deckOrder"));
        assert!(!page.to_string().contains("hedge_fund"));
        assert_eq!(page["printings"], json!({"sure_gamble":"01050"}));
        assert!(page.get("spectatorPerspective").is_none());
    }

    #[test]
    fn sharing_grants_only_the_selected_perspective() {
        use super::super::grants::Access;
        use trace7_command::{
            Side::{Corp, Runner},
            replay::{Consent, Mode},
        };
        use trace7_database::Recording;

        fn replay(
            frame: &Value,
            brief: &Value,
            consent: Consent,
            steps: Vec<Step>,
        ) -> Result<Value, String> {
            let recording = Recording {
                brief: brief.clone(),
                consent,
            };
            let selected = Access::archived(&recording).authorize(&frame["perspective"])?;
            let mut stream = Stream::granted(
                "replay",
                frame,
                brief,
                super::super::lifecycle::live_side(consent.actor()),
                selected,
            )?;
            for step in steps {
                stream.push(step)?;
            }
            stream.finish()
        }
        let (mut brief, steps) = recording("corp");
        let mut frame = json!({"formatVersion":3,"perspective":"runner","stats":true});
        let (_, other) = recording("runner");
        assert!(reply("replay", &frame, &brief, other.clone()).is_err());
        brief["grantedView"] = "runner".into();
        assert!(reply("replay", &frame, &brief, other.clone()).is_err());
        let consent = |votes: &[trace7_command::Side]| {
            Consent::for_seat(Corp, "opponent", true, Mode::Ordinary, votes, Some(Runner))
        };
        assert!(replay(&frame, &brief, consent(&[Corp]), other.clone()).is_err());
        assert!(replay(&frame, &brief, consent(&[Runner]), steps.clone()).is_err());
        let tape = replay(&frame, &brief, consent(&[Runner]), other).unwrap();
        assert_eq!(tape["steps"][1]["move"]["kind"], "draw");
        assert!(tape.get("opponentClicks").is_none());
        frame["perspective"] = "omni".into();
        brief["shared"] = true.into();
        assert!(replay(&frame, &brief, consent(&[Runner]), steps.clone()).is_err());
        assert!(replay(&frame, &brief, consent(&[Corp, Runner]), steps).is_err());
        let (_, steps) = recording_for("corp", View::Full);
        let tape = replay(&frame, &brief, consent(&[Corp, Runner]), steps.clone()).unwrap();
        assert_eq!(tape["steps"][2]["move"]["actor"], "runner");
        assert!(tape.to_string().contains("hidden choice"));
        brief["replayExpiresAt"] = 0.into();
        assert!(replay(&frame, &brief, consent(&[Corp, Runner]), steps).is_err());
    }

    #[test]
    fn only_an_omitted_replay_version_defaults_to_the_first_format() {
        let (brief, steps) = recording("corp");
        let mut frame = json!({"perspective":"corp","stats":true,"legacyMove":1});
        let first = reply("replay", &frame, &brief, steps.clone()).unwrap();
        assert_eq!(first["formatVersion"], 1);
        assert!(first["views"].is_array() && first["decisions"].is_array());
        frame["formatVersion"] = 1.into();
        assert_eq!(
            reply("replay", &frame, &brief, steps.clone()).unwrap(),
            first
        );
        for invalid in [
            json!(0),
            json!(4),
            json!(2.5),
            json!("3"),
            json!(null),
            json!(true),
        ] {
            frame["formatVersion"] = invalid;
            assert_eq!(
                reply("replay", &frame, &brief, steps.clone()).unwrap_err(),
                INVALID
            );
        }
    }

    #[test]
    fn older_files_and_compact_private_moves_hide_targets_and_capabilities() {
        let (mut brief, mut steps) = recording("corp");
        let mut quiet = steps[0].clone();
        quiet.rev = 2;
        quiet.kind = "preference".into();
        quiet.by = Some(Side::Runner);
        steps.insert(2, quiet);
        steps[1].view = steps[0].view.clone();
        for format in 1..=3 {
            let frame =
                json!({"formatVersion":format,"perspective":"corp","stats":true,"legacyMove":2});
            let data = reply("replay", &frame, &brief, steps.clone()).unwrap();
            assert!(!data.to_string().contains("hidden choice"));
            assert!(!data.to_string().contains("private-capability"));
            if format == 3 {
                assert_eq!(data["bookmark"], 1);
                let tape = &data["replay"];
                assert_eq!(
                    tape["opponentClicks"],
                    json!({"basicDraw":1,"basicCredit":0})
                );
                assert_eq!(
                    tape["steps"][1],
                    json!({"move":{"kind":"private","actor":"runner"},"board":{}})
                );
            } else {
                assert_eq!(data["decisionMessages"][1]["key"], "runner decision");
                assert_eq!(data["views"][0].get("log").is_some(), format == 1);
            }
        }
        brief["reportedRevision"] = 2.into();
        let frame = json!({"formatVersion":3,"perspective":"corp","legacyMove":999});
        let tail = reply("replay", &frame, &brief, steps).unwrap();
        assert_eq!(tail["bookmark"], 2);
        assert_eq!(tail["replay"]["reportedMove"], 1);
    }
}

#[cfg(test)]
mod historical_actions;
