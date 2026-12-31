//! Public history of firing subroutines. The copy and the instruction are
//! captured while visible. A later derez, move or replacement cannot make
//! a completed row describe a different card, or reveal a new private slot.
use super::{Game, Run, Side, Uid, live_subroutines};
use crate::{
    Cause, DamageType, EventId, EventRef, JournalEntry, Occurrence, Player, Pool, PrintId, Receipt,
    Source,
};
use serde::{Deserialize, Serialize};
use trace7_cards::ice::{Row, Template};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Live,
    Resolving,
    Fired,
    Broken,
    Skipped,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Change {
    Credits { side: Side, before: i16, after: i16 },
    Tags { before: i32, after: i32 },
    Damage { kind: DamageType, amount: usize },
    EndRun,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Prevented {
    Damage {
        source: PrintId,
        kind: DamageType,
        amount: usize,
    },
    EndRun {
        source: PrintId,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Line {
    token: super::RowId,
    pub instruction: Template,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replacement: Option<PrintId>,
    #[serde(default, skip_serializing_if = "crate::is_default")]
    pub no_end: bool,
    pub status: Status,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Change>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prevented: Vec<Prevented>,
    /// The private journal key for this firing, never a seat-local ordinal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<EventId>,
}

impl Line {
    fn new(token: super::RowId, instruction: Template) -> Self {
        Self {
            token,
            instruction,
            replacement: None,
            no_end: false,
            status: Status::Live,
            effects: vec![],
            prevented: vec![],
            receipt: None,
        }
    }
}

/// The same ice can be encountered recursively. A copied subroutine may
/// suspend either encounter while it resolves its own prompts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Frame {
    run: usize,
    encounter: u16,
    external: usize,
}

impl Frame {
    fn from(r: &Run) -> Self {
        Self {
            run: std::iter::successors(r.suspended.as_deref(), |s| s.suspended.as_deref()).count(),
            encounter: r.active_encounter(),
            external: r.external.len(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Cascade {
    frame: Frame,
    pub seq: u64,
    pub ice: Source,
    pub standalone: bool,
    pub rows: Vec<Line>,
    pub complete: bool,
    /// The last instruction owns the display, even after a prompt resumes.
    pub firing: Option<EventRef>,
    /// Granted plays keep their own receipts, while their payments and
    /// effects still count toward the resolving instruction.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    plays: Vec<u64>,
}

impl Cascade {
    fn owns(&self, invocation: u64) -> bool {
        self.firing
            .is_some_and(|entry| entry.origin.invocation == invocation)
            || self.plays.contains(&invocation)
    }

    fn executing(&mut self) -> Option<&mut Line> {
        self.rows
            .iter_mut()
            .find(|row| row.status == Status::Resolving)
    }

    fn settle(&mut self) {
        self.plays.clear();
        if let Some(line) = self.executing() {
            line.status = Status::Fired;
        }
    }

    // Share the encounter's row identity. A new prefix can move repeated,
    // identical labels without changing which row was broken or fired.
    fn sync(
        &mut self,
        r: &Run,
        templates: Vec<Template>,
        replacement: Option<PrintId>,
        no_end: bool,
    ) {
        for (i, (sub, template)) in r.subs.iter().zip(templates).enumerate() {
            let pos = if self.rows.get(i).is_some_and(|row| row.token == sub.id) {
                Some(i)
            } else {
                self.rows.iter().position(|row| row.token == sub.id)
            };
            let pos = pos.unwrap_or_else(|| {
                self.rows.insert(i, Line::new(sub.id, template));
                i
            });
            let row = &mut self.rows[pos];
            if row.status == Status::Live {
                row.instruction = template;
                row.replacement = replacement;
                row.no_end = if sub.broken || sub.fired {
                    sub.no_end
                } else {
                    no_end
                };
            }
            if sub.broken {
                row.status = Status::Broken;
            }
        }
        if self.rows.len() == r.subs.len() {
            return;
        }
        for row in &mut self.rows {
            if row.status == Status::Live && !r.subs.iter().any(|s| s.id == row.token) {
                row.status = Status::Skipped;
            }
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(crate) struct Log {
    seq: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    open: Vec<Cascade>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    closed: Vec<Cascade>,
}

impl Log {
    pub(crate) fn reset(&mut self) {
        self.closed.clear();
    }

    fn begin(&mut self, frame: Frame, ice: Source, standalone: bool) {
        self.seq += 1;
        self.open.push(Cascade {
            frame,
            seq: self.seq,
            ice,
            standalone,
            rows: vec![],
            complete: false,
            firing: None,
            plays: vec![],
        });
    }

    fn finish(&mut self) {
        let Some(mut finished) = self.open.pop() else {
            return;
        };
        finished.settle();
        for row in &mut finished.rows {
            if row.status == Status::Live {
                row.status = Status::Skipped;
            }
        }
        finished.complete = true;
        if self.closed.len() == 8 {
            self.closed.remove(0);
        }
        self.closed.push(finished);
    }

    pub(crate) fn finish_all(&mut self, conceded: bool) {
        if conceded {
            self.open.clear();
        }
        while !self.open.is_empty() {
            self.finish();
        }
    }

    pub(crate) fn grant_play(&mut self, parent: u64, play: u64) {
        if let Some(c) = self.open.last_mut()
            && c.owns(parent)
            && c.executing().is_some()
        {
            c.plays.push(play);
        }
    }

    pub(crate) fn record(&mut self, entry: &JournalEntry, corp: &Player, runner: &Player) {
        let Some(active) = self.open.last_mut() else {
            return;
        };
        // Triggered abilities and nested firings have their own scopes.
        if !active.owns(entry.origin.invocation) {
            return;
        }
        let change = match &entry.fact {
            Occurrence::Credits(t) if matches!(t.pool, Pool::Credits | Pool::Payout { .. }) => {
                let after = if t.side == Side::Corp {
                    corp.credits
                } else {
                    runner.credits
                };
                Change::Credits {
                    side: t.side,
                    before: after - t.delta,
                    after,
                }
            }
            Occurrence::Tags { delta, .. } => {
                let after = i32::from(runner.tags);
                Change::Tags {
                    before: after - delta,
                    after,
                }
            }
            Occurrence::Damage { kind, amount, .. } if *amount > 0 => Change::Damage {
                kind: *kind,
                amount: *amount,
            },
            _ => return,
        };
        if let Some(line) = active.executing() {
            line.effects.push(change);
        }
    }
}

impl Game {
    pub fn cascades(&self) -> impl Iterator<Item = &Cascade> {
        self.queue
            .cascades
            .iter()
            .flat_map(|history| history.closed.iter().chain(&history.open))
    }

    /// Keep the receipt of each suspended firing in the seat's anchor map.
    pub(crate) fn cascade_receipts(&self) -> impl Iterator<Item = Receipt> + '_ {
        self.queue
            .cascades
            .iter()
            .flat_map(|s| &s.open)
            .filter_map(|c| c.firing)
            .flat_map(EventRef::receipts)
    }

    pub(crate) fn prevent_in_cascade(
        &mut self,
        source: Uid,
        ice: Option<Uid>,
        damage: Option<(DamageType, usize)>,
    ) {
        if self
            .queue
            .cascades
            .as_ref()
            .and_then(|s| s.open.last())
            .is_none_or(|c| Some(c.ice.uid) != ice)
        {
            return;
        }
        let Some(print) = self.public_piece(source).map(|p| p.id) else {
            return;
        };
        if let Some(line) = self
            .queue
            .cascades
            .as_mut()
            .and_then(|s| s.open.last_mut())
            .and_then(Cascade::executing)
        {
            line.prevented.push(match damage {
                Some((kind, amount)) => Prevented::Damage {
                    source: print,
                    kind,
                    amount,
                },
                None => Prevented::EndRun { source: print },
            });
        }
    }
}

/// Synchronize before executing or ignoring an arrow. An ignored instruction
/// consumes its encounter row without ever acquiring an action or a receipt.
pub(super) fn sync(g: &mut Game, uid: Uid) {
    if g.activity.is_none() {
        return;
    }
    let Some(r) = &g.run else { return };
    let Some(piece) = g.piece(uid) else { return };
    if !visible(g, r, piece) {
        return;
    }
    let ice = Source::from(piece);
    let frame = Frame::from(r);
    let replacement = g.assigned_sub(uid).map(|p| p.id);
    let no_end = r.subroutine_end_prevented();
    let Some(templates) = live_subroutines(g, piece)
        .map(|row| Template::capture(piece.id, row.label))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    if templates.len() != r.subs.len() {
        return;
    }
    let log = g.queue.cascades.get_or_insert_with(Default::default);
    if log
        .open
        .last()
        .is_none_or(|c| c.frame != frame || c.standalone || c.ice != ice)
    {
        log.begin(frame, ice, false);
    }
    log.open
        .last_mut()
        .expect("open cascade")
        .sync(r, templates, replacement, no_end);
}

fn visible(g: &Game, r: &Run, p: &crate::Piece) -> bool {
    (p.rezzed || p.faceup)
        && (g.installed().any(|q| q.uid == p.uid)
            || g.corp.discard.iter().any(|q| q.uid == p.uid)
            || r.temporary_ice().is_some_and(|q| q.uid == p.uid))
}

/// A standalone copy has one row and cannot alter the status of any row
/// on the ice it borrowed from.
pub(super) fn firing(
    g: &mut Game,
    event: EventRef,
    index: usize,
    standalone: bool,
    instruction: Row,
) {
    let Cause::Subroutine(ice) = event.origin.cause else {
        return;
    };
    let uid = ice.uid;
    let Some(template) = Template::capture(ice.print, instruction.label) else {
        return;
    };
    if !standalone {
        sync(g, uid);
    }
    let Some(r) = &g.run else { return };
    let frame = Frame::from(r);
    if standalone {
        let Some(piece) = g.piece(uid) else { return };
        if !visible(g, r, piece) {
            return;
        }
        let log = g.queue.cascades.get_or_insert_with(Default::default);
        log.begin(frame, ice, true);
        let mut row = Line::new(super::RowId::default(), template);
        row.no_end = r.ice == Some(uid) && r.subroutine_end_prevented();
        log.open.last_mut().expect("open cascade").rows.push(row);
    }
    let Some(current) = g
        .queue
        .cascades
        .as_mut()
        .and_then(|s| s.open.last_mut())
        .filter(|c| c.ice == ice && c.frame == frame && c.standalone == standalone)
    else {
        return;
    };
    let row = if standalone {
        &mut current.rows[0]
    } else {
        let Some(sub) = r.subs.get(index) else { return };
        let Some(line) = current.rows.iter_mut().find(|row| row.token == sub.id) else {
            return;
        };
        line
    };
    current.firing = Some(event);
    row.status = Status::Resolving;
    row.receipt = Some(event.id);
    row.instruction = template;
}

/// An external instruction returns to its old window. In a normal
/// encounter, the next row can now fire after reactions have drained.
pub(super) fn resume(g: &mut Game) {
    let Some(log) = &mut g.queue.cascades else {
        return;
    };
    if log.open.is_empty() {
        return;
    }
    let Some(r) = &g.run else { return };
    let frame = Frame::from(r);
    while let Some(c) = log.open.last_mut().filter(|c| c.frame == frame) {
        if !c.standalone {
            c.settle();
            break;
        }
        log.finish();
    }
}

pub(super) fn leave(g: &mut Game) {
    let Some(log) = &mut g.queue.cascades else {
        return;
    };
    if let Some(r) = &g.run
        && log.open.last().is_some_and(|c| c.frame == Frame::from(r))
    {
        log.finish();
    }
}

pub(super) fn finish_run(g: &mut Game, ended: bool) {
    let Some(log) = &mut g.queue.cascades else {
        return;
    };
    if log.open.is_empty() {
        return;
    }
    let Some(r) = &g.run else { return };
    let depth = Frame::from(r).run;
    if ended
        && r.attack().is_some()
        && let Some(line) = log
            .open
            .last_mut()
            .filter(|c| c.frame.run == depth)
            .and_then(Cascade::executing)
    {
        line.effects.push(Change::EndRun);
    }
    while log.open.last().is_some_and(|c| c.frame.run >= depth) {
        log.finish();
    }
}
