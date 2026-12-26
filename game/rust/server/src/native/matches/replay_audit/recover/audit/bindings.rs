//! Offline alignment of two opaque namespaces after seed compaction.
//! A position identifies a *new* handle, never a substitute for an old one.
//! Deck order supplies prints only. Never infer deck handles from it.
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use trace7_archive::{Position, Viewer};
use trace7_rules::{
    Game, Piece, PrintId, Side, Uid,
    visibility::{Board, OffBoard},
};

mod forced;
mod hosted;

type Check<T = ()> = Result<T, &'static str>;

fn transfers(events: &[Value], owner: Side) -> impl Iterator<Item = &Value> {
    events.iter().filter(move |e| {
        e["kind"] == "transfer"
            && e["from"] == "hand"
            && e["destination"] == "deck"
            && e["side"] == owner.name()
    })
}

/// Keep repeated printed identities in their revealed positions. A
/// sample is drawn without replacement. Neither the ordering of copies
/// within one title nor the identity of an unused copy is a command.
fn complete_sample(hand: &[Piece], ids: &[Value], known: &[Uid]) -> Option<Vec<Uid>> {
    let mut sample = vec![None; ids.len()];
    for (i, uid) in known.iter().enumerate() {
        if known[..i].contains(uid) {
            return None;
        }
        let card = hand.iter().find(|p| p.uid == *uid)?;
        let slot = ids
            .iter()
            .enumerate()
            .position(|(i, id)| sample[i].is_none() && *id == card.id.name())?;
        sample[slot] = Some(*uid);
    }
    for (i, id) in ids.iter().enumerate() {
        if sample[i].is_none() {
            let card = hand
                .iter()
                .find(|p| *id == p.id.name() && !sample.contains(&Some(p.uid)))?;
            sample[i] = Some(card.uid);
        }
    }
    sample.into_iter().collect()
}

#[derive(Clone, PartialEq, Eq)]
struct Target {
    copy: Uid,
    handle: u64,
    print: PrintId,
    wire: String,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Bindings {
    issued: HashMap<String, Target>,
    handles: HashSet<u64>,
    active: HashSet<u64>,
    event_count: Option<u64>,
    log_count: Option<u64>,
    // Keep a conservative record of any title a public stack reveal or
    // Corp inspection could identify, even after its handle expires.
    disclosed_stack: HashSet<PrintId>,
    // An access alias has precisely one window of validity.
    focus: Option<(String, Target)>,
}

impl Bindings {
    /// Some older clients required explicit selection even for one
    /// eligible agenda. Preserve only the question. Its answer is
    /// independently checked when the next command is processed.
    pub(super) fn reveal_question(&self, g: &Game, b: &super::Boundary) -> Option<Uid> {
        let next = &b.following;
        let source = &next["source"];
        if b.phase() != Some("choice")
            || b.actor() != Some("corp")
            || next["actor"] != "corp"
            || next["kind"] != "select"
            || b.board["focus"]["uid"] != source["uid"]
            || b.board["focus"]["id"] != source["id"]
        {
            return None;
        }
        self.active_copy(source, &g.corp.scored)
    }

    pub(super) fn anonymous_deck_copy(&self, card: &Piece) -> bool {
        !self.disclosed_stack.contains(&card.id)
            && self.issued.values().all(|old| old.copy != card.uid)
            && self
                .focus
                .as_ref()
                .is_none_or(|(_, target)| target.copy != card.uid)
    }

    pub(super) fn messages<'a>(&self, board: &'a Value) -> Option<&'a [Value]> {
        let rows = board["logMessages"].as_array()?;
        let delta =
            usize::try_from(board["logCount"].as_u64()?.checked_sub(self.log_count?)?).ok()?;
        rows.get(rows.len().checked_sub(delta)?..)
    }

    pub(super) fn fresh_line(&self, board: &Value, line: &Value) -> Option<u64> {
        let at = line.as_u64()?;
        (at > self.log_count? && at <= board["logCount"].as_u64()?).then_some(at)
    }

    fn active_target(&self, face: &Value) -> Option<&Target> {
        let t = self.issued.get(face["uid"].as_str()?)?;
        (face["id"] == t.print.name() && self.active.contains(&t.handle)).then_some(t)
    }

    fn active_copy(&self, face: &Value, pile: &[Piece]) -> Option<Uid> {
        let t = self.active_target(face)?;
        pile.iter().any(|p| t.matches(p)).then_some(t.copy)
    }

    pub(super) fn bound_copy(&self, g: &Game, face: &Value) -> Option<Uid> {
        let t = self.active_target(face)?;
        t.matches(g.piece(t.copy)?).then_some(t.copy)
    }

    /// Stop Smart's automatic Archives tail only when an explicit selection
    /// names a copy bound before this move and still shown in the discard.
    /// The selection itself will be checked and played on the next step.
    pub(super) fn archives_pick(
        &self,
        g: &Game,
        b: &super::Boundary,
    ) -> Option<trace7_rules::RecoveryStop> {
        let next = &b.following;
        if b.actor() != Some("runner")
            || b.phase() != Some("choice")
            || b.board["run"]["server"] != "archives"
            || next["actor"] != "runner"
            || next["kind"] != "select"
            || next["purpose"] != "access"
        {
            return None;
        }
        let [card] = next["targets"].as_array()?.as_slice() else {
            return None;
        };
        let uid = self.active_copy(card, &g.corp.discard)?;
        b.board["corp"]["discard"]
            .as_array()?
            .iter()
            .any(|p| p["uid"] == card["uid"] && p["id"] == card["id"])
            .then_some(trace7_rules::RecoveryStop::ArchiveAccess(uid))
    }

    fn transfer<'a>(&self, hand: &'a [Piece], event: &Value) -> Option<&'a Piece> {
        let target = self.issued.get(event["handUid"].as_str()?)?;
        self.active.contains(&target.handle).then_some(())?;
        hand.iter().find(|p| target.matches(p))
    }

    /// An ordered batch leaves the rest of the grip untouched. Check
    /// each old handle and the complete resulting stack, including the
    /// original top. Any partial evidence invalidates the whole batch.
    pub(super) fn bottom_grip(&self, g: &Game, omni: &Value) -> Option<Vec<Uid>> {
        let events = self.fresh(omni)?;
        let mut batch = Vec::new();
        for event in transfers(events, Side::Runner) {
            let p = self.transfer(&g.runner.hand, event)?;
            if batch.iter().any(|q: &&Piece| q.uid == p.uid) {
                return None;
            }
            batch.push(p);
        }
        if batch.is_empty()
            || !g
                .runner
                .deck
                .iter()
                .chain(batch.iter().copied())
                .map(|p| Some(p.id.name()))
                .eq(omni["runner"]["deckOrder"]
                    .as_array()?
                    .iter()
                    .map(Value::as_str))
        {
            return None;
        }
        Some(batch.into_iter().map(|p| p.uid).collect())
    }

    /// A reveal records the sample by print. A later transfer binds one
    /// physical copy even if that title occurs several times. Reserve those
    /// copies first. Only unrecoverable, unused sample slots can be witnessed
    /// by another eligible copy. Every placement still executes separately.
    pub(super) fn placement_sample(
        &self,
        g: &Game,
        omni: &Value,
        history: &trace7_archive::MatchHistory,
        revision: i32,
    ) -> Option<Vec<Uid>> {
        let mut reveals = self
            .fresh(omni)?
            .iter()
            .filter(|e| e["kind"] == "reveal" && e["from"] == "hand" && e["side"] == "runner");
        let ids = reveals.next()?["ids"].as_array()?;
        if reveals.next().is_some() || ids.is_empty() || ids.len() > g.corp.hand.len() {
            return None;
        }
        let mut frames = history.positions().skip_while(|p| p.revision() <= revision);
        let mut known = Vec::new();
        let mut event_count = omni["eventCount"].as_u64();
        for _ in 0..ids.len() {
            let Some(pick) = frames.next() else { break };
            let pick = pick.visible_move(Viewer::Runner).ok()?;
            if pick["actor"] != "runner" || pick["kind"] != "select" {
                break;
            }
            let [target] = pick["targets"].as_array()?.as_slice() else {
                break;
            };
            let Some(next) = frames.next() else { break };
            let placement = next.visible_move(Viewer::Runner).ok()?;
            if placement["actor"] != "runner"
                || placement["kind"] != "choice"
                || !matches!(placement["mode"].as_str(), Some("top" | "bottom"))
            {
                break;
            }
            let board = next.trusted_omni().ok()?;
            let events = board["events"].as_array()?;
            let end = board["eventCount"].as_u64();
            let card = if let Some((start, end)) = event_count.zip(end) {
                let n = usize::try_from(end.checked_sub(start)?).ok()?;
                let mut moves = transfers(&events[events.len().checked_sub(n)?..], Side::Corp);
                let card = self.transfer(&g.corp.hand, moves.next()?)?;
                if moves.next().is_some() {
                    return None;
                }
                card
            } else {
                let last = board["logCount"].as_u64()?;
                let mut moves = transfers(events, Side::Corp).filter(|e| e["at"] == last);
                let card = self.transfer(&g.corp.hand, moves.next()?)?;
                if moves.next().is_some() {
                    return None;
                }
                card
            };
            if target["id"] != card.id.name() {
                return None;
            }
            known.push(card.uid);
            event_count = end;
        }
        complete_sample(&g.corp.hand, ids, &known)
    }

    /// Recover the optional access descriptor only from the current
    /// audience's own receipt. A previous access of a same-title card
    /// or an intervening decision is insufficient.
    pub(super) fn access_receipt(board: &Value) -> Option<&Value> {
        if board["phase"] != "access"
            || board["decision"] != "runner"
            || board["run"]["phase"] != "breach"
        {
            return None;
        }
        let at = board["logCount"].as_u64()?;
        let mut rows = board["events"]
            .as_array()?
            .iter()
            .filter(|e| e["kind"] == "run" && e["at"] == at && e.get("access").is_some());
        let row = rows.next()?;
        let access = &row["access"];
        let index = access["index"].as_u64()?;
        (rows.next().is_none()
            && row["side"] == "runner"
            && access["id"] == board["focus"]["id"].as_str()?
            && access["from"] == board["run"]["server"].as_str()?
            && index > 0
            && access
                .get("total")
                .is_none_or(|v| v.as_u64().is_some_and(|n| n >= index))
            && board.get("accessing").is_none_or(|a| a == access))
        .then_some(access)
    }

    /// A face-down selection can survive as only {hidden: true}. The
    /// subsequent access must identify the exact discard handle from the
    /// previous step, even when another copy has the same title.
    pub(super) fn accessed_discard(&self, g: &Game, after: &Value) -> Option<Uid> {
        let access = Self::access_receipt(after)?;
        if access["from"] != "archives"
            || !self
                .fresh(after)?
                .iter()
                .any(|r| r["access"] == *access && r["at"] == after["logCount"])
        {
            return None;
        }
        self.active_copy(&after["focus"], &g.corp.discard)
    }

    /// Older recordings entered the last access directly after a Quick pick.
    /// Today that card can still be ordered or batched. Replay only the exact
    /// recorded access, leaving the Runner's steal or replacement unanswered.
    pub(super) fn final_archive_access(
        &self,
        g: &Game,
        menu: &[trace7_rules::Action],
        board: &Value,
    ) -> Option<usize> {
        use trace7_rules::{
            Action,
            run::{Choice, Window},
        };
        let run = g.run.as_ref()?;
        if run.phase != Window::SelectAccess || g.side != Side::Runner || !g.archives_quick() {
            return None;
        }
        let receipt = Self::access_receipt(board)?;
        if receipt["index"] != receipt["total"]
            || receipt["index"].as_u64()? != run.index as u64 + 1
        {
            return None;
        }
        let uid = self.accessed_discard(g, board)?;
        let mut choices = menu.iter().enumerate().filter(|(_, a)| match a {
            Action::Encounter(Choice::SkipFaceup(_)) => false,
            Action::Encounter(Choice::Archives(_)) => g.automation().useful_offer(a),
            _ => true,
        });
        let (slot, only) = choices.next()?;
        (*only == Action::Encounter(Choice::Archives(uid)) && choices.next().is_none())
            .then_some(slot)
    }

    fn hq_focus(board: &Value) -> bool {
        let focus = &board["focus"];
        if let Some(access) = board.get("accessing") {
            return access["from"] == "hq" && access["id"] == focus["id"];
        }
        Self::access_receipt(board).is_some_and(|access| access["from"] == "hq")
            && board["corp"]["hand"].as_array().is_some_and(|pile| {
                pile.iter()
                    .any(|p| p["uid"] == focus["uid"] && p["id"] == focus["id"])
            })
    }

    /// The access may still be at a Corp reaction before the Runner's prompt.
    /// Accessing an installed card in HQ never authorizes a random selection.
    pub(super) fn hq_access(&self, g: &Game, omni: &Value) -> Option<Uid> {
        let face = &omni["focus"];
        Self::hq_focus(omni).then_some(())?;
        self.active_copy(face, &g.corp.hand).or_else(|| {
            // A card can enter HQ during the same decision as the access.
            // Require a movement event for that exact new hand handle.
            let events = self.fresh(omni)?;
            let uid = face["uid"].as_str()?;
            let hand = omni["corp"]["hand"].as_array()?;
            if self.issued.contains_key(uid)
                || !hand
                    .iter()
                    .any(|p| p["uid"] == uid && p["id"] == face["id"])
            {
                return None;
            }
            let mut moves = events
                .iter()
                .filter(|e| e["handUid"] == uid && e["side"] == "corp");
            let Some(event) = moves.next() else {
                let at = events
                    .iter()
                    .rposition(|e| e["access"]["from"] == "hq")
                    .unwrap_or(events.len());
                return self.drawn(g, Side::Corp, omni, events, at, face);
            };
            if moves.next().is_some() {
                return None;
            }
            match event["kind"].as_str()? {
                "return" if event["destination"] == "hand" && event["id"] == face["id"] => {
                    let t = self.issued.get(event["uid"].as_str()?)?;
                    (self.active.contains(&t.handle)
                        && face["id"] == t.print.name()
                        && g.corp_targets().any(|p| t.matches(p)))
                    .then_some(t.copy)
                }
                "recover" => {
                    let pile = omni["corp"]["discard"].as_array()?;
                    let mut exits = g.corp.discard.iter().filter(|p| {
                        !pile.iter().any(|row| {
                            self.active_copy(row, std::slice::from_ref(p)) == Some(p.uid)
                        })
                    });
                    let card = exits.next()?;
                    (exits.next().is_none() && face["id"] == card.id.name()).then_some(card.uid)
                }
                _ => None,
            }
        })
    }

    /// A single hand trash is identified by its event and the same card
    /// reaching the heap. An ambiguous batch is never sampled by title.
    pub(super) fn grip_trash(&self, g: &Game, omni: &Value) -> Option<Uid> {
        let mut trashes = self
            .fresh(omni)?
            .iter()
            .filter(|e| e["kind"] == "trash" && e["side"] == "runner" && e["zone"] == "hand");
        let lost = trashes.next()?;
        let uid = self.active_copy(lost, &g.runner.hand)?;
        (trashes.next().is_none()
            && omni["runner"]["discard"]
                .as_array()?
                .iter()
                .any(|face| face["uid"] == lost["uid"] && face["id"] == lost["id"]))
        .then_some(uid)
    }

    /// A private random rez payment reports the old HQ handle, then
    /// rotates it on the way to Archives. Require the exact departing
    /// copy, not merely an identically printed card in the new discard.
    pub(super) fn rez_hq(&self, g: &Game, command: &Value, omni: &Value) -> Option<(Uid, Uid)> {
        if command["actor"] != "corp" || command["kind"] != "rez" {
            return None;
        }
        let card = &command["card"];
        let source = self.bound_copy(g, card)?;
        let mut paid = self
            .fresh(omni)?
            .iter()
            .filter(|e| e["kind"] == "trash" && e["side"] == "corp" && e["zone"] == "hand");
        let lost = paid.next()?;
        if paid.next().is_some()
            || lost["from"] != "hq"
            || lost["cause"]["kind"] != "card"
            || lost["cause"]["id"] != card["id"]
            || lost["cause"]
                .get("uid")
                .is_some_and(|uid| *uid != card["uid"])
        {
            return None;
        }
        let target = self.active_copy(lost, &g.corp.hand)?;
        let mut survivors = g.corp.hand.iter().filter(|p| p.uid != target);
        let hand = omni["corp"]["hand"].as_array()?;
        for row in hand {
            if !self.active_target(row)?.matches(survivors.next()?) {
                return None;
            }
        }
        let discard = omni["corp"]["discard"].as_array()?;
        let face = discard.last()?;
        (survivors.next().is_none()
            && discard.len() == g.corp.discard.len() + 1
            && face["id"] == lost["id"]
            && face["facedown"] == true
            && !self.issued.contains_key(face["uid"].as_str()?))
        .then_some((source, target))
    }

    /// A faceup attachment retains both the host and the incoming HQ
    /// handle. Include the former to avoid satisfying a different effect.
    pub(super) fn host_hq(&self, g: &Game, omni: &Value) -> Option<(Uid, Uid)> {
        let mut picked = None;
        for host in omni["rig"].as_array()? {
            let Some(holding) = host["hosted"].as_array() else {
                continue;
            };
            for face in holding.iter().filter(|p| p["hostedState"] == "held") {
                if let Some(uid) = self.active_copy(face, &g.corp.hand) {
                    let owner = self.active_copy(host, &g.rig)?;
                    if picked.replace((owner, uid)).is_some() {
                        return None;
                    }
                }
            }
        }
        picked
    }

    /// DamageHit.lost contains the exact grip handles in resolution order.
    /// Never derive these from the new heap, where other effects can move or
    /// reorder the same cards. Discard all evidence on incomplete attribution.
    pub(super) fn damage(&self, g: &Game, omni: &Value) -> Vec<Uid> {
        self.losses(g, omni).unwrap_or_default()
    }

    pub(super) fn fresh<'a>(&self, omni: &'a Value) -> Option<&'a [Value]> {
        let events = omni["events"].as_array()?;
        match (self.event_count, omni["eventCount"].as_u64()) {
            (Some(before), Some(after)) => {
                let delta = usize::try_from(after.checked_sub(before)?).ok()?;
                Some(&events[events.len().checked_sub(delta)?..])
            }
            // Legacy boards omitted eventCount. Only use appended events
            // whose one-based ordinal is strictly above the old log head.
            (None, None) => {
                let (before, after) = (self.log_count?, omni["logCount"].as_u64()?);
                let start = events
                    .iter()
                    .rposition(|e| e["at"].as_u64().is_some_and(|n| n <= before))
                    .map_or(0, |i| i + 1);
                let fresh = &events[start..];
                fresh
                    .iter()
                    .all(|e| e["at"].as_u64().is_some_and(|n| n > before && n <= after))
                    .then_some(fresh)
            }
            _ => None,
        }
    }

    /// A cost and its reaction can each draw before the same damage or
    /// access. Validate the whole sequence against the remaining deck, but
    /// only a handle issued before the event can identify its target.
    fn drawn(
        &self,
        g: &Game,
        seat: Side,
        omni: &Value,
        events: &[Value],
        before: usize,
        face: &Value,
    ) -> Option<Uid> {
        let handle = face["uid"].as_str()?;
        let mut deck = g.player(seat).deck.iter();
        let mut unique = HashSet::new();
        let mut selected = None;
        for (at, event) in events.iter().enumerate() {
            if event["kind"] == "shuffle" {
                return None;
            }
            if event["side"] != seat.name() || event["kind"] != "draw" {
                continue;
            }
            let ids = event["uids"].as_array()?;
            if ids.is_empty() || event["count"] != ids.len() {
                return None;
            }
            for value in ids {
                let id = value.as_str()?;
                if id.is_empty() || self.issued.contains_key(id) || !unique.insert(id) {
                    return None;
                }
                let card = deck.next()?;
                if id == handle && at < before && face["id"] == card.id.name() {
                    selected = Some(card.uid);
                }
            }
        }
        if !deck
            .map(|p| Some(p.id.name()))
            .eq(omni[seat.name()]["deckOrder"]
                .as_array()?
                .iter()
                .map(Value::as_str))
        {
            return None;
        }
        selected
    }

    fn losses(&self, g: &Game, omni: &Value) -> Option<Vec<Uid>> {
        let fresh = self.fresh(omni)?;
        let mut losses = Vec::new();
        for (at, hit) in fresh
            .iter()
            .enumerate()
            .filter(|(_, e)| e["kind"] == "damage")
        {
            let lost = hit["lost"].as_array()?;
            if hit["lethal"] == true {
                if !lost.is_empty() {
                    return None;
                }
                continue;
            }
            if hit["amount"].as_u64()? != lost.len() as u64 {
                return None;
            }
            for face in lost {
                let uid = self
                    .active_copy(face, &g.runner.hand)
                    .or_else(|| self.drawn(g, Side::Runner, omni, fresh, at, face))?;
                if losses.contains(&uid) {
                    return None;
                }
                losses.push(uid);
            }
        }
        Some(losses)
    }

    /// Older records sometimes went straight to the subsequent prompt.
    /// Only enter an omitted, mandatory picker when the corresponding
    /// physical transfer is independently attested in this revision.
    pub(super) fn resume_forced_pick(
        &self,
        before: &Game,
        game: &mut trace7_live::manual::ManualMatch,
        b: &super::Boundary,
    ) -> Check {
        use trace7_rules::{
            Action, Effect,
            cards::{CorpEffect, Orders, Selection},
        };
        self.resume_host_pick(game, &b.board, &b.following)?;
        if b.phase() != Some("choice") || b.actor() != Some("corp") {
            return Ok(());
        }
        let Some([first, second]) = self.fresh(&b.board) else {
            return Ok(());
        };
        if first["side"] != "corp" || second["side"] != "corp" {
            return Ok(());
        }
        // A swap has at most two consecutive picks, one per endpoint.
        for _ in 0..2 {
            let g = game.trusted_game();
            let (Some(q), [Action::Select(uid)]) = (g.prompt, game.menu(Side::Corp)) else {
                break;
            };
            let source = g.piece(q.source).ok_or("missing pick source")?;
            if first["source"] != source.id.name() {
                break;
            }
            match q.effect {
                Effect::Corp(CorpEffect::Orders(Orders::ShuffleOneFromHq))
                    if first["kind"] == "draw"
                        && first["count"] == 1
                        && second["kind"] == "shuffle"
                        && second["count"] == 1
                        && second["from"] == "hand"
                        && second["source"] == first["source"]
                        && before.corp.hand.is_empty()
                        && b.board["corp"]["hand"]
                            .as_array()
                            .is_some_and(Vec::is_empty)
                        && self.active_copy(&b.board["focus"], std::slice::from_ref(source))
                            == Some(q.source)
                        && matches!(g.corp.hand.as_slice(), [card] if card.uid == *uid)
                        && before.corp.deck.first().is_some_and(|p| p.uid == *uid)
                        && before.corp.deck[1..].iter().map(|p| p.uid).eq(g
                            .corp
                            .deck
                            .iter()
                            .map(|p| p.uid)) => {}
                Effect::Corp(CorpEffect::SelectCards(
                    step @ (Selection::Swap | Selection::SwapIn(_)),
                )) if first["kind"] == "return"
                    && first["destination"] == "hand"
                    && second["kind"] == "install"
                    && second["zone"] == "hand"
                    && b.following["kind"] == "install"
                    && self
                        .active_copy(&b.board["focus"], std::slice::from_ref(&g.corp.identity))
                        == Some(g.corp.identity.uid) =>
                {
                    let Some(old) = first["uid"].as_str().and_then(|key| self.issued.get(key))
                    else {
                        break;
                    };
                    let Some(new) = second["handUid"]
                        .as_str()
                        .and_then(|key| self.issued.get(key))
                    else {
                        break;
                    };
                    if !self.active.contains(&old.handle)
                        || !self.active.contains(&new.handle)
                        || first["id"] != old.print.name()
                        || second["id"] != new.print.name()
                        || !g.piece(old.copy).is_some_and(|p| old.matches(p))
                        || !g.corp.hand.iter().any(|p| new.matches(p))
                        || !match step {
                            Selection::Swap => *uid == old.copy,
                            Selection::SwapIn(out) => out == old.copy && *uid == new.copy,
                            _ => false,
                        }
                    {
                        break;
                    }
                }
                _ => break,
            }
            game.apply_automatic(Side::Corp, game.revision(), 0)?;
        }
        Ok(())
    }

    /// Older engines skipped a mandatory one-card selection before asking
    /// where to host the program. Advance only that one legal choice. The
    /// archived destination question, staged copy and previous grip handle
    /// must all agree. The actual host choice belongs to the next command.
    fn resume_host_pick(
        &self,
        game: &mut trace7_live::manual::ManualMatch,
        board: &Value,
        following: &Value,
    ) -> Check {
        use trace7_rules::{
            Action,
            runner::{Choice, Pending},
        };
        let g = game.trusted_game();
        if following["purpose"] != "hostOnIce"
            || following["kind"] != "select"
            || following["actor"] != "runner"
            || g.side != Side::Runner
            || !matches!(
                g.runner_pending,
                Some(Pending::Discount { .. } | Pending::HostFromPile { area: Some(_), .. })
            )
        {
            return Ok(());
        }
        let [Action::Runner(Choice::Pick(uid))] = game.menu(Side::Runner) else {
            return Ok(());
        };
        let uid = *uid;
        let focus = &board["focus"];
        let is_incoming = |p: &Value| self.active_copy(p, &g.runner.hand) == Some(uid);
        if g.actions() != game.menu(Side::Runner)
            || !is_incoming(focus)
            || !is_incoming(&following["source"])
            || !board["runner"]["other"].as_array().is_some_and(|pile| {
                pile.iter()
                    .any(|p| p.get("otherZone").is_none() && is_incoming(p))
            })
        {
            return Ok(());
        }
        game.apply_automatic(Side::Runner, game.revision(), 0)?;
        match &game.trusted_game().runner_pending {
            Some(Pending::Host { incoming }) if incoming.uid == uid => Ok(()),
            _ => Err("host continuation"),
        }
    }

    /// A failed candidate must leave this branch's correspondence unchanged.
    pub(super) fn verify(&mut self, g: &Game, omni: &Value) -> Check {
        let mut frame = Frame {
            board: Board { g, seat: g.side },
            previous: self,
            new: HashMap::new(),
            active: HashSet::new(),
        };
        frame.visit(omni)?;
        frame.verify_hosted_moves(omni)?;
        let Frame { new, active, .. } = frame;
        self.handles.extend(new.values().map(|t| t.handle));
        self.issued.extend(new);
        self.active = active;
        self.event_count = omni["eventCount"].as_u64();
        self.log_count = omni["logCount"].as_u64();
        self.disclosed_stack.extend(g.revealed.iter().copied());
        self.disclosed_stack.extend(
            g.looks[Side::Corp as usize]
                .iter()
                .filter_map(|&(deck, id)| (deck == Side::Runner).then_some(id)),
        );
        self.focus = None;
        Ok(())
    }

    // A chance hint can be absent or incomplete. A retained public
    // reveal still constrains the entire group, including unpicked cards.
    fn verify_hand_reveals(&self, g: &Game, omni: &Value) -> Check {
        let Some(events) = self.fresh(omni) else {
            return Ok(());
        };
        let mut actual = g.activity().events.iter().filter_map(|e| match &e.fact {
            trace7_rules::Occurrence::Reveal {
                from: Some(trace7_rules::Location::Hand),
                side: Side::Runner,
                ids,
                ..
            } => Some(ids),
            _ => None,
        });
        for event in events.iter().filter(|e| {
            e["kind"] == "reveal"
                && e["from"] == "hand"
                && e["side"] == "runner"
                && e.get("ids").is_some()
        }) {
            let retained = event["ids"].as_array().ok_or("hand reveal")?;
            let ids = actual.next().ok_or("hand reveal")?;
            if ids.len() != retained.len()
                || ids.iter().zip(retained).any(|(p, id)| *id != p.name())
            {
                return Err("hand reveal");
            }
        }
        Ok(())
    }

    // TS records the command from the acting seat. An HQ/R&D alias
    // authorizes the current access alone. The mask belongs to the recorded
    // position, not today's rules for determining what the Runner can see.
    pub(super) fn verify_position(&mut self, g: &Game, omni: &Value, pos: &Position) -> Check {
        self.verify_hand_reveals(g, omni)?;
        self.verify(g, omni)?;
        if g.side != Side::Runner || omni["decision"] != "runner" {
            return Ok(());
        }
        let Some(p) = trace7_rules::run::viewed_access(g, g.side) else {
            return Ok(());
        };
        let print = p.id.name();
        let in_hand = g.corp.hand.iter().any(|q| q.uid == p.uid);
        let focused = |board: &Value| {
            board["focus"]["id"] == print
                && if in_hand {
                    Self::hq_focus(board) && g.access_position(p.uid).0 == "hq"
                } else {
                    board
                        .get("accessing")
                        .or_else(|| Self::access_receipt(board))
                        .is_some_and(|a| {
                            a["id"] == print && a["from"] == g.access_position(p.uid).0
                        })
                }
        };
        if !focused(omni) {
            return Ok(());
        }
        if in_hand {
            let uid = omni["focus"]["uid"].as_str().ok_or("HQ focus")?;
            if self.issued.get(uid).is_none_or(|t| t.handle != p.handle) {
                return Err("HQ focus");
            }
        } else if !g.corp.deck.iter().any(|q| q.uid == p.uid) {
            return Ok(());
        }
        let board = pos
            .project(Viewer::Runner)
            .map_err(|_| "access projection")?;
        if !focused(&board) || board["decision"] != "runner" {
            return Ok(());
        }
        let Some(alias) = board["focus"]["uid"].as_str() else {
            return Ok(());
        };
        if alias == "access"
            || in_hand
                && alias
                    .strip_prefix("seen-")
                    .and_then(|n| n.parse::<usize>().ok())
                    .and_then(|i| board["corp"]["hand"].get(i))
                    .is_some_and(|q| q["uid"] == alias && q["id"] == print)
        {
            self.focus = Some((alias.into(), target(g, p)));
        }
        Ok(())
    }

    /// A debit can exhaust its bank. Bind the recorded handle against
    /// the preceding board, before the paid ability removes the copy.
    pub(super) fn account(&self, old: &str) -> Option<String> {
        let target = self.issued.get(old)?;
        self.active
            .contains(&target.handle)
            .then(|| target.wire.clone())
    }

    pub(super) fn resolve(&self, played: &mut Value) -> Check {
        let role = match played["kind"].as_str() {
            Some("leave" | "steal" | "trash") => Some("card"),
            Some("ability") => Some("target"),
            Some("bid" | "choice" | "select") => Some("source"),
            _ => None,
        }
        .filter(|_| played["actor"] == "runner");
        if let Some(row) = played.as_object_mut() {
            for (key, value) in row {
                self.resolve_field(value, role == Some(key.as_str()))?;
            }
            Ok(())
        } else {
            Err("command")
        }
    }
    fn resolve_field(&self, played: &mut Value, allow_focus: bool) -> Check {
        match played {
            Value::Array(rows) => {
                for r in rows {
                    self.resolve_field(r, false)?
                }
            }
            Value::Object(row) => {
                if let Some(key) = row.get("uid") {
                    let old = key.as_str().ok_or("reference")?;
                    let target = self
                        .issued
                        .get(old)
                        .filter(|t| self.active.contains(&t.handle))
                        .or_else(|| {
                            self.focus
                                .as_ref()
                                .filter(|(alias, _)| allow_focus && alias == old)
                                .map(|(_, t)| t)
                        })
                        .ok_or("absent reference")?;
                    if row.get("id").and_then(Value::as_str) != Some(target.print.name()) {
                        return Err("reference print");
                    }
                    row.insert("uid".into(), target.wire.clone().into());
                } else {
                    for entry in row.values_mut() {
                        self.resolve_field(entry, false)?
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl Target {
    fn matches(&self, p: &Piece) -> bool {
        self.matches_source(p.into())
    }

    fn matches_source(&self, source: trace7_rules::Source) -> bool {
        (self.copy, self.handle, self.print) == (source.uid, source.handle, source.print)
    }
}

fn target(g: &Game, p: &Piece) -> Target {
    Target {
        copy: p.uid,
        handle: p.handle,
        print: p.id,
        wire: g.handle(p),
    }
}

struct Frame<'a> {
    board: Board<'a>,
    previous: &'a Bindings,
    new: HashMap<String, Target>,
    active: HashSet<u64>,
}

fn reserved_effect<'a>(visible: &Board<'a>) -> Option<&'a Piece> {
    let g = visible.g;
    // An effect may reserve a grip, heap or set-aside card before removing
    // it. The normal board already accounts for detached installs
    // and stack searches. Never promote an uncommitted search pick.
    g.funding.as_ref()?.committed_action()?;
    let placement = g.funded_placement()?;
    let p = placement.incoming;
    if placement.host.is_some() || visible.placements().any(|(q, _)| q.uid == p.uid) {
        return None;
    }
    let in_grip = g.runner.hand.iter().any(|q| q.uid == p.uid);
    let in_heap = visible.discard(Side::Runner).any(|q| q.uid == p.uid);
    let aside = visible.off_board(Side::Runner).any(|(q, kind)| {
        q.uid == p.uid && matches!(kind, OffBoard::Aside | OffBoard::PrivateAside)
    });
    (in_grip || in_heap || aside).then_some(p)
}

/// Release 183 moved each recycle pick to the top of R&D immediately.
/// Today's decision stages the exact copies until confirmation. Compare
/// both positions without granting a handle to a card already in R&D.
fn recycle_prefix<'a>(g: &'a Game, seat: Side, shown: &Value) -> &'a [Uid] {
    use trace7_rules::{Effect, cards::CorpEffect::*};
    if seat != Side::Corp || g.side != seat || g.selected.is_empty() {
        return &[];
    }
    let from = match g.prompt.map(|p| p.effect) {
        Some(Effect::Corp(Recycle(_) | RecycleIfChosen(_))) => &g.corp.discard,
        Some(Effect::Corp(ShuffleFromHand(_) | ShuffleUpToFromHand(_))) => &g.corp.hand,
        _ => return &[],
    };
    if let Some(order) = shown["deckOrder"].as_array()
        && order.len() == g.corp.deck.len() + g.selected.len()
        && g.selected
            .iter()
            .rev()
            .zip(order)
            .all(|(uid, print)| from.iter().any(|p| p.uid == *uid && print == p.id.name()))
    {
        return &g.selected;
    }
    &[]
}

impl Frame<'_> {
    fn visit(&mut self, omni: &Value) -> Check {
        let g = self.board.g;
        let visible = Board {
            g,
            seat: self.board.seat,
        };
        let staged = reserved_effect(&visible);
        for seat in [Side::Corp, Side::Runner] {
            let detached = staged.filter(|p| p.id.card().side == seat);
            let player = g.player(seat);
            let shown = &omni[seat.name()];
            let moved = recycle_prefix(g, seat, shown);
            let in_pile =
                |p: &&Piece| detached.is_none_or(|q| p.uid != q.uid) && !moved.contains(&p.uid);
            self.face(&player.identity, &shown["identity"], "identity print")?;
            self.pile(
                Board { g, seat }.hand(seat).flatten().filter(in_pile),
                &shown["hand"],
                "hand print",
            )?;
            self.pile(
                visible.discard(seat).filter(in_pile),
                &shown["discard"],
                "discard print",
            )?;
            self.pile(player.scored.iter(), &shown["scored"], "scored print")?;
            // TS interleaved different piles in "other". Match the next
            // copy in that disposition's own order, never by title.
            let mut outside = visible
                .off_board(seat)
                .filter(|(p, _)| in_pile(p))
                .map(|(p, zone)| {
                    (
                        p,
                        Some(match zone {
                            OffBoard::Removed => "removed",
                            OffBoard::Resolving => "resolving",
                            OffBoard::Aside | OffBoard::PrivateAside => "aside",
                        }),
                    )
                })
                .chain(visible.installing(seat).map(|p| (p, None)))
                .chain(detached.map(|p| (p, None)))
                .collect::<Vec<_>>();
            let rows = shown["other"].as_array().ok_or("other pile")?;
            // Before otherZone was recorded, a lone resolving play had
            // only its print and hand handle. Require that same bound
            // copy to own both the archived and the live question.
            if let ([row], [(p, Some("resolving"))]) = (rows.as_slice(), outside.as_slice())
                && row.get("otherZone").is_none()
                && omni["focus"]["uid"] == row["uid"]
                && omni["focus"]["id"] == row["id"]
                && g.prompt
                    .is_some_and(|q| q.source == p.uid && q.owner == seat)
                && row["uid"]
                    .as_str()
                    .and_then(|key| self.previous.issued.get(key))
                    .is_some_and(|t| t.matches(p) && self.previous.active.contains(&p.handle))
            {
                outside[0].1 = None;
            }
            for row in rows {
                let kind = row["otherZone"].as_str();
                let i = outside
                    .iter()
                    .position(|(_, z)| *z == kind)
                    .ok_or("other zone")?;
                self.face(outside.remove(i).0, row, "other print")?;
            }
            if !outside.is_empty() {
                return Err("other count");
            }
            if let Some(order) = shown.get("deckOrder") {
                let expected = order.as_array().ok_or("deck order")?;
                // A staged stack install has left the visible deck.
                let excluded = (visible.deck_count(seat) != player.deck.len())
                    .then(|| visible.placements().map(|(p, _)| p.uid).collect::<Vec<_>>());
                if !player
                    .deck
                    .iter()
                    .filter(|p| excluded.as_ref().is_none_or(|uids| !uids.contains(&p.uid)))
                    .map(|p| Some(p.id.name()))
                    .eq(expected[moved.len()..].iter().map(Value::as_str))
                {
                    return Err("deck order");
                }
            }
        }
        self.pile(
            visible.rig().filter(|p| p.host.is_none()),
            &omni["rig"],
            "rig print",
        )?;
        let servers = omni["servers"].as_array().ok_or("servers")?;
        if servers.len() != g.servers.len() {
            return Err("server count");
        }
        for (server, saved) in g.servers.iter().zip(servers) {
            if saved["id"] != server.id {
                return Err("server id");
            }
            self.pile(server.ice.iter(), &saved["ice"], "ice print")?;
            self.pile(
                server.root.iter().filter(|p| p.host.is_none()),
                &saved["root"],
                "root print",
            )?;
        }
        match (
            g.run
                .as_ref()
                .and_then(|r| r.displayed_encounter().temporary_ice()),
            omni["run"].get("temporaryIce"),
        ) {
            (Some(p), Some(face)) => self.face(p, face, "temporary ice"),
            (None, None) => Ok(()),
            _ => Err("temporary ice"),
        }
    }

    fn pile<'p>(
        &mut self,
        mut cards: impl Iterator<Item = &'p Piece>,
        shown: &Value,
        label: &'static str,
    ) -> Check {
        for face in shown.as_array().ok_or(label)? {
            self.face(cards.next().ok_or(label)?, face, label)?;
        }
        if cards.next().is_some() {
            return Err(label);
        }
        Ok(())
    }

    fn face(&mut self, p: &Piece, face: &Value, label: &'static str) -> Check {
        if face["id"] != p.id.name() {
            return Err(label);
        }
        let old = face["uid"]
            .as_str()
            .filter(|k| !k.is_empty())
            .ok_or("missing handle")?;
        if !self.active.insert(p.handle) {
            return Err("duplicate handle");
        }
        if let Some(t) = self.previous.issued.get(old) {
            if !t.matches(p) {
                return Err("changed binding");
            }
        } else if self.previous.handles.contains(&p.handle)
            || self
                .new
                .insert(old.into(), target(self.board.g, p))
                .is_some()
        {
            return Err("reused binding");
        }
        if p.rezzed != (face["rezzed"] == true) {
            return Err("rez state");
        }
        if face["hostedCondition"] == true && !p.is_condition() {
            return Err("hosted condition");
        }
        // Old displays could omit an empty bank. Compare the actual
        // balance, including the six distinct counter families.
        for (key, amount) in [
            ("advancement", p.advancement),
            ("agenda", p.agenda),
            (
                if p.hosts_bad_publicity() {
                    "hostedBadPub"
                } else {
                    "badPub"
                },
                p.publicity,
            ),
            ("credit", p.credits),
            ("power", p.power),
            ("virus", p.virus),
        ] {
            let saved = face["counters"].get(key).map_or(Some(0), Value::as_i64);
            if saved != Some(i64::from(amount)) {
                return Err(key);
            }
        }
        let board = Board {
            g: self.board.g,
            seat: self.board.seat,
        };
        let mut children = board
            .installed_children(p)
            .chain(board.installing_on(p))
            .chain(board.held_children(p));
        match face.get("hosted") {
            Some(rows) => self.pile(children, rows, "hosted print"),
            None if children.next().is_some() => Err("missing child"),
            None => Ok(()),
        }
    }
}

pub(super) fn duplicate_deal() -> Game {
    use trace7_rules::{Deck, id};
    let deck = |identity, print| Deck {
        identity: id(identity).unwrap(),
        format: "starter".into(),
        copies: vec![id(print).unwrap(); 8],
    };
    Game::new(
        "bindings",
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund"),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap()
}

pub(super) fn snapshot(g: &Game) -> Value {
    use trace7_live::manual::view::view;
    let mut v = view(g, Side::Corp, &[]);
    v["runner"] = view(g, Side::Runner, &[])["runner"].take();
    v
}

#[test]
fn hidden_archives_selection_requires_a_fresh_access_and_a_surviving_copy() {
    use serde_json::json;
    let mut g = duplicate_deal();
    for _ in 0..2 {
        let card = g.corp.hand.pop().unwrap();
        g.corp.discard.push(card);
    }
    let mut links = Bindings::default();
    let before = snapshot(&g);
    links.verify(&g, &before).unwrap();
    let event_count = links.event_count.unwrap_or_default();
    let target = &before["corp"]["discard"][1];
    let mut after = json!({
        "phase":"access","decision":"runner","run":{"phase":"breach","server":"archives"},
        "focus":target,"logCount":7,"eventCount":event_count+1,
        "events":[{"kind":"run","side":"runner","at":7,"access":{
            "index":2,"total":3,"id":target["id"],"from":"archives"}}]
    });
    links.event_count = Some(event_count);
    assert_eq!(
        links.accessed_discard(&g, &after),
        Some(g.corp.discard[1].uid)
    );
    after["eventCount"] = event_count.into();
    assert_eq!(links.accessed_discard(&g, &after), None);
    after["eventCount"] = (event_count + 1).into();
    after["focus"]["uid"] = "unbound".into();
    assert_eq!(links.accessed_discard(&g, &after), None);
    after["focus"] = target.clone();
    g.corp.discard.pop();
    assert_eq!(links.accessed_discard(&g, &after), None);
}

#[test]
fn an_explicit_archives_pick_keeps_the_question_without_answering_it() {
    use serde_json::json;
    use trace7_rules::{Action, Phase, RecoveryStop, run::Choice};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.manual_windows = [false; 2];
    for _ in 0..2 {
        let mut p = g.corp.hand.pop().unwrap();
        p.faceup = true;
        g.corp.discard.push(p);
    }
    let mut links = Bindings::default();
    let mut board = snapshot(&g);
    links.verify(&g, &board).unwrap();
    board["run"] = json!({"server":"archives"});
    board["phase"] = "choice".into();
    board["decision"] = "runner".into();
    let mut b = super::Boundary {
        following: json!({"actor":"runner","kind":"select","purpose":"access",
            "targets":[board["corp"]["discard"][1]]}),
        board,
    };
    let stop = links.archives_pick(&g, &b);
    let second = g.corp.discard[1].uid;
    assert_eq!(stop, Some(RecoveryStop::ArchiveAccess(second)));
    b.following["targets"][0] = b.board["corp"]["hand"][0].clone();
    assert_eq!(links.archives_pick(&g, &b), None);
    g.set_recovery_stop(stop);
    g.apply(Action::Run("archives".into())).unwrap();
    let first = g.corp.discard[0].uid;
    let pick = |uid| Action::Encounter(Choice::Archives(uid));
    for _ in 0..16 {
        if g.actions().contains(&pick(second)) {
            assert!(g.actions().contains(&pick(first)));
            g.set_recovery_stop(None);
            g.apply(pick(second)).unwrap();
            assert!(g.run.is_none());
            return;
        }
        g.apply(Action::Continue).unwrap();
    }
    panic!("did not reach the recorded Archives selection");
}

#[test]
fn a_sequential_recycle_must_put_only_the_exact_staged_copies_on_top() {
    use serde_json::json;
    use trace7_rules::{Effect, cards::CorpEffect, id};
    let mut g = duplicate_deal();
    let mut first = g.corp.hand.pop().unwrap();
    first.id = id("oppo_research").unwrap();
    g.corp.discard.push(first);
    let duplicate = g.corp.hand.pop().unwrap();
    g.corp.discard.push(duplicate);
    let mut links = Bindings::default();
    let mut prior = snapshot(&g);
    links.verify(&g, &prior).unwrap();
    g.ask(
        Side::Corp,
        Side::Corp,
        g.corp.identity.uid,
        Effect::Corp(CorpEffect::Recycle(2)),
    )
    .unwrap();
    g.selected = vec![g.corp.discard[0].uid];
    links.clone().verify(&g, &prior).unwrap();
    let removed = prior["corp"]["discard"].as_array_mut().unwrap().remove(0);
    let deck = &g.corp.deck;
    let order = std::iter::once(removed["id"].as_str().unwrap())
        .chain(deck.iter().map(|p| p.id.name()))
        .collect::<Vec<_>>();
    prior["corp"]["deckOrder"] = json!(order);
    let mut wrong = prior.clone();
    wrong["corp"]["deckOrder"][0] = "hedge_fund".into();
    assert!(links.clone().verify(&g, &wrong).is_err());
    wrong = prior.clone();
    wrong["corp"]["deckOrder"][1] = "oppo_research".into();
    assert!(links.clone().verify(&g, &wrong).is_err());
    links.verify(&g, &prior).unwrap();
    let mut stale = json!({"kind":"select","targets":[removed]});
    assert!(links.resolve(&mut stale).is_err());
}

#[test]
fn an_unlabelled_play_needs_the_same_bound_hand_copy_and_the_live_question() {
    use trace7_rules::{Action, Phase, Server, id};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.side = Side::Corp;
    g.active = Side::Corp;
    g.corp.clicks = 3;
    g.serial = 2;
    g.manual_windows = [true; 2]; // Retain the single explicit advancement target.
    let mut target = g.corp.hand.pop().unwrap();
    target.id = id("offworld_office").unwrap();
    target.installed = 1;
    g.servers.push(Server {
        id: "remote1".into(),
        root: vec![target],
        ice: vec![],
    });
    let play = id("seamless_launch").unwrap();
    g.corp.hand[0].id = play;
    g.corp.hand[1].id = play;
    let uid = g.corp.hand[0].uid;
    let other = g.handle(&g.corp.hand[1]);
    let mut links = Bindings::default();
    links.verify(&g, &snapshot(&g)).unwrap();
    g.apply(Action::Play { uid, cost: 1 }).unwrap();
    let mut recorded = snapshot(&g);
    recorded["corp"]["other"][0]
        .as_object_mut()
        .unwrap()
        .remove("otherZone");
    links.clone().verify(&g, &recorded).unwrap();
    assert!(Bindings::default().verify(&g, &recorded).is_err());
    recorded["focus"]["uid"] = other.clone().into();
    assert!(links.clone().verify(&g, &recorded).is_err());
    recorded["corp"]["other"][0]["uid"] = other.into();
    assert!(links.verify(&g, &recorded).is_err());
}

#[test]
fn an_interleaved_resolving_event_does_not_reorder_removed_copies() {
    let mut game = duplicate_deal();
    let mut links = Bindings::default();
    links.verify(&game, &snapshot(&game)).unwrap();
    let runner = &mut game.runner;
    runner.resolving.push(runner.hand.pop().unwrap());
    runner.removed.extend(runner.hand.drain(..2));
    let mut shown = snapshot(&game);
    // The archival zone appends removals to an existing play.
    shown["runner"]["other"]
        .as_array_mut()
        .unwrap()
        .rotate_right(1);
    links.verify(&game, &shown).unwrap();
    shown["runner"]["other"].as_array_mut().unwrap().swap(1, 2);
    assert_eq!(links.verify(&game, &shown), Err("changed binding"));
}

#[test]
fn random_rez_payment_needs_the_old_hq_copy_and_its_new_private_destination() {
    use serde_json::json;
    let mut g = duplicate_deal();
    let mut asset = g.corp.deck.pop().unwrap();
    asset.id = trace7_rules::id("pad_campaign").unwrap();
    let source = asset.uid;
    g.servers[0].root.push(asset);
    let mut prior = snapshot(&g);
    prior["eventCount"] = 4.into();
    let mut bindings = Bindings::default();
    bindings.verify(&g, &prior).unwrap();
    let command = json!({"actor":"corp","kind":"rez","card":prior["servers"][0]["root"][0]});
    let mut survivors = prior["corp"]["hand"].clone();
    let paid = survivors.as_array_mut().unwrap().remove(1);
    let mut after = json!({
        "corp":{"hand":survivors,"discard":[{"id":paid["id"],"uid":"new","facedown":true}]},
        "eventCount":5,"events":[{"kind":"trash","side":"corp","zone":"hand","from":"hq",
            "id":paid["id"],"uid":paid["uid"],"cause":{"kind":"card","id":"pad_campaign"}}]
    });
    let proof = |board: &Value| bindings.rez_hq(&g, &command, board);
    assert_eq!(proof(&after), Some((source, g.corp.hand[1].uid)));
    for (field, changed) in [
        ("/eventCount", json!(4)),
        ("/events/0/uid", survivors[0]["uid"].clone()),
        ("/events/0/cause/id", json!("another_card")),
        ("/corp/discard/0/uid", paid["uid"].clone()),
        ("/corp/discard/0/facedown", json!(false)),
    ] {
        let mut bad = after.clone();
        *bad.pointer_mut(field).unwrap() = changed;
        assert_eq!(proof(&bad), None);
    }
    after["corp"]["hand"].as_array_mut().unwrap().swap(0, 1);
    assert_eq!(proof(&after), None);
}

#[test]
fn only_fresh_damage_hits_with_exact_prior_grip_handles_can_supply_loss_order() {
    use serde_json::json;
    let game = duplicate_deal();
    let mut prior = snapshot(&game);
    prior["logCount"] = 9.into();
    let first = &prior["runner"]["hand"][0];
    let second = &prior["runner"]["hand"][1];
    let next = json!({"logCount":11,"events":[
        {"at":9,"kind":"damage","amount":1,"lost":[first]},
        {"at":10,"kind":"damage","amount":1,"lost":[second]},
        {"at":11,"kind":"damage","amount":1,"lost":[first]}
    ]});
    for counted in [false, true] {
        let mut prior = prior.clone();
        let mut next = next.clone();
        if counted {
            prior["eventCount"] = 11.into();
            next["eventCount"] = 13.into();
        }
        let mut links = Bindings::default();
        links.verify(&game, &prior).unwrap();
        assert_eq!(
            links.damage(&game, &next),
            [game.runner.hand[1].uid, game.runner.hand[0].uid]
        );
        for bad in [
            second.clone(),
            json!({"id":"sure_gamble"}),
            json!({"id":"sure_gamble","uid":"unknown"}),
        ] {
            next["events"][2]["lost"][0] = bad;
            assert!(links.damage(&game, &next).is_empty());
        }
    }
}

#[test]
fn old_central_focus_requires_the_right_hand_copy_and_an_actual_breach() {
    use serde_json::json;
    let g = duplicate_deal();
    let board = snapshot(&g);
    let mut links = Bindings::default();
    links.verify(&g, &board).unwrap();
    let mut access = json!({
        "phase":"access", "decision":"runner", "run":{"phase":"breach", "server":"hq"},
        "corp":{"hand":board["corp"]["hand"]}, "focus":board["corp"]["hand"][1],
        "logCount":3, "events":[{"kind":"run","at":3,"side":"runner",
            "access":{"id":"hedge_fund","from":"hq","index":1}}],
    });
    assert_eq!(links.hq_access(&g, &access), Some(g.corp.hand[1].uid));
    for (field, value) in [
        ("/run/phase", "encounter"),
        ("/events/0/access/id", "ice_wall"),
        ("/events/0/side", "corp"),
        ("/run/server", "rd"),
        ("/focus/uid", "unissued"),
        ("/decision", "corp"),
        ("/corp/hand/1/id", "ice_wall"),
    ] {
        let mut forged = access.clone();
        *forged.pointer_mut(field).unwrap() = value.into();
        assert_eq!(links.hq_access(&g, &forged), None);
    }
    let mut stale = access.clone();
    stale["logCount"] = 4.into();
    assert_eq!(links.hq_access(&g, &stale), None);
    access["accessing"] = json!({"from":"rd","id":"hedge_fund"});
    assert_eq!(links.hq_access(&g, &access), None);
}

#[test]
fn damage_can_consume_a_new_draw_only_after_the_recorded_draw_and_with_the_same_stack() {
    use serde_json::json;
    let g = duplicate_deal();
    let mut board = snapshot(&g);
    board["eventCount"] = 7.into();
    let mut links = Bindings::default();
    links.verify(&g, &board).unwrap();
    let mut after = json!({
        "eventCount":9,
        "events":[
            {"kind":"draw","side":"runner","count":2,"uids":["left","right"]},
            {"kind":"damage","amount":1,"lost":[{"uid":"right","id":"sure_gamble"}]}
        ],
        "runner":{"deckOrder":g.runner.deck[2..].iter().map(|p| p.id.name()).collect::<Vec<_>>()},
    });
    assert_eq!(links.damage(&g, &after), [g.runner.deck[1].uid]);
    for (field, value) in [
        ("/events/0/uids/0", "right".into()),
        (
            "/events/0/uids/0",
            board["runner"]["hand"][0]["uid"].clone(),
        ),
        ("/events/0/count", 1.into()),
        ("/runner/deckOrder/0", "ice_wall".into()),
        ("/events/1/lost/0/uid", "neither".into()),
    ] {
        let mut forged = after.clone();
        *forged.pointer_mut(field).unwrap() = value;
        assert!(links.damage(&g, &forged).is_empty());
    }
    after["events"].as_array_mut().unwrap().swap(0, 1);
    assert!(links.damage(&g, &after).is_empty());
}

#[test]
fn interleaved_draws_bind_damage_to_the_copy_already_in_grip() {
    use serde_json::json;
    let g = duplicate_deal();
    let mut board = snapshot(&g);
    board["eventCount"] = 7.into();
    let mut links = Bindings::default();
    links.verify(&g, &board).unwrap();
    let existing = &board["runner"]["hand"][0];
    let mut after = json!({
        "eventCount":11,
        "events":[
            {"kind":"draw","side":"runner","count":1,"uids":["first"]},
            {"kind":"effect"},
            {"kind":"draw","side":"runner","count":1,"uids":["second"]},
            {"kind":"damage","amount":2,"lost":[{"uid":"first","id":g.runner.deck[0].id.name()},existing]}
        ],
        "runner":{"deckOrder":g.runner.deck[2..].iter().map(|p| p.id.name()).collect::<Vec<_>>()},
    });
    let expected = [g.runner.deck[0].uid, g.runner.hand[0].uid];
    assert_eq!(links.damage(&g, &after), expected);
    after["events"].as_array_mut().unwrap().swap(2, 3);
    assert_eq!(links.damage(&g, &after), expected);
    for (field, value) in [
        ("/events/2/lost/0/uid", "second"),
        ("/events/3/uids/0", "first"),
        ("/events/1/kind", "shuffle"),
    ] {
        let mut forged = after.clone();
        *forged.pointer_mut(field).unwrap() = value.into();
        assert!(links.damage(&g, &forged).is_empty());
    }
}

#[test]
fn batch_transfers_and_random_trash_require_distinct_matching_prior_handles() {
    use serde_json::json;
    let g = duplicate_deal();
    let mut board = snapshot(&g);
    board["eventCount"] = 1.into();
    let mut links = Bindings::default();
    links.verify(&g, &board).unwrap();
    let hand = &board["runner"]["hand"];
    let to_stack = |i: usize| {
        json!({
            "kind":"transfer", "side":"runner", "from":"hand", "destination":"deck",
            "handUid":hand[i]["uid"]
        })
    };
    let mut after = json!({
        "eventCount":3, "events":[to_stack(3),to_stack(1)],
        "runner":{"deckOrder": vec!["sure_gamble"; g.runner.deck.len()+2]},
    });
    assert_eq!(
        links.bottom_grip(&g, &after),
        Some(vec![g.runner.hand[3].uid, g.runner.hand[1].uid])
    );
    after["events"][1] = to_stack(3);
    assert_eq!(links.bottom_grip(&g, &after), None);
    let mut trashed = json!({
        "eventCount":2, "events":[{
            "kind":"trash","side":"runner","zone":"hand","id":"sure_gamble","uid":hand[3]["uid"]
        }],
        "runner":{"discard":[hand[3]]},
    });
    assert_eq!(links.grip_trash(&g, &trashed), Some(g.runner.hand[3].uid));
    trashed["runner"]["discard"][0] = hand[0].clone();
    assert_eq!(links.grip_trash(&g, &trashed), None);
}

#[test]
fn identical_prints_do_not_authorize_swaps_or_survive_a_mulligan() {
    use serde_json::json;
    use trace7_rules::Action;
    let mut game = duplicate_deal();
    let mut shown = snapshot(&game);
    shown["corp"]["hand"][0]["uid"] = "left".into();
    shown["corp"]["hand"][1]["uid"] = "right".into();
    shown["corp"]["deckOrder"] = json!(
        game.corp
            .deck
            .iter()
            .map(|p| p.id.name())
            .collect::<Vec<_>>()
    );
    let mut links = Bindings::default();
    links.verify(&game, &shown).unwrap();
    let mut access =
        json!({"accessing":{"id":"hedge_fund","from":"hq"},"focus":shown["corp"]["hand"][1]});
    assert_eq!(links.hq_access(&game, &access), Some(game.corp.hand[1].uid));
    access["accessing"]["from"] = "rd".into();
    assert_eq!(links.hq_access(&game, &access), None);
    let mut changed = shown.clone();
    changed["corp"]["deckOrder"][0] = "ice_wall".into();
    assert_eq!(links.verify(&game, &changed), Err("deck order"));
    let pick = json!({"kind":"discard","targets":[{"uid":"right","id":"hedge_fund"}]});
    shown["corp"]["hand"].as_array_mut().unwrap().swap(0, 1);
    assert_eq!(links.verify(&game, &shown), Err("changed binding"));
    let mut bound = pick.clone();
    links.resolve(&mut bound).unwrap();
    assert_eq!(bound["targets"][0]["uid"], game.handle(&game.corp.hand[1]));
    // The temporary credential is issued for this actor, purpose and copy.
    links.focus = Some(("seen-0".into(), links.issued["right"].clone()));
    let access = json!({"kind":"leave","actor":"runner","card":{"uid":"seen-0","id":"hedge_fund"}});
    let mut wrong = access.clone();
    wrong["kind"] = "play".into();
    assert_eq!(links.resolve(&mut wrong), Err("absent reference"));
    let mut bound = access.clone();
    links.resolve(&mut bound).unwrap();
    assert_eq!(bound["card"]["uid"], game.handle(&game.corp.hand[1]));
    game.apply(Action::Mulligan).unwrap();
    links.verify(&game, &snapshot(&game)).unwrap();
    assert_eq!(links.resolve(&mut pick.clone()), Err("absent reference"));
    assert_eq!(links.resolve(&mut access.clone()), Err("absent reference"));
}

#[test]
fn final_archive_access_requires_one_remaining_target_and_its_receipt() {
    use serde_json::json;
    use trace7_rules::{Action, Phase, RecoveryStop, id, run::Choice};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.manual_windows = [false; 2];
    for print in ["hedge_fund", "hostile_takeover"] {
        let mut p = g.corp.hand.pop().unwrap();
        p.id = id(print).unwrap();
        p.faceup = true;
        g.corp.discard.push(p);
    }
    let mut links = Bindings::default();
    let before = snapshot(&g);
    links.verify(&g, &before).unwrap();
    links.event_count = Some(0);
    let target = &before["corp"]["discard"][1];
    let mut after = json!({
        "phase":"access","decision":"runner","run":{"phase":"breach","server":"archives"},
        "focus":target,"logCount":7,"eventCount":1,
        "events":[{"kind":"run","side":"runner","at":7,"access":{
            "index":1,"total":1,"id":target["id"],"from":"archives"}}]
    });
    let uid = g.corp.discard[1].uid;
    let pick = Action::Encounter(Choice::Archives(uid));
    g.set_recovery_stop(Some(RecoveryStop::ArchiveAccess(uid)));
    g.apply(Action::Run("archives".into())).unwrap();
    for _ in 0..16 {
        if g.actions().contains(&pick) {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    g.set_recovery_stop(None);
    let actions = g.actions();
    let slot = links.final_archive_access(&g, &actions, &after).unwrap();
    assert_eq!(actions[slot], pick);
    after["events"][0]["access"]["total"] = 2.into();
    assert_eq!(links.final_archive_access(&g, &actions, &after), None);
    after["events"][0]["access"]["total"] = 1.into();
    after["eventCount"] = 0.into();
    assert_eq!(links.final_archive_access(&g, &actions, &after), None);
    after["eventCount"] = 1.into();
    g.corp.discard[0].id = id("hostile_takeover").unwrap();
    assert_eq!(links.final_archive_access(&g, &g.actions(), &after), None);
}

#[test]
fn a_repeated_hq_sample_reserves_each_transferred_copy_before_filling_unused_slots() {
    let mut g = duplicate_deal();
    let hand = &mut g.corp.hand;
    hand[1].id = trace7_rules::id("ice_wall").unwrap();
    let ids = serde_json::json!(["hedge_fund", "ice_wall", "hedge_fund"]);
    let ids = ids.as_array().unwrap();
    let (a, b) = (hand[3].uid, hand[2].uid);
    assert_eq!(
        complete_sample(hand, ids, &[a, b]),
        Some(vec![a, hand[1].uid, b])
    );
    let possible = complete_sample(hand, ids, &[a]).unwrap();
    assert_eq!(possible[0], a);
    assert_ne!(possible[0], possible[2]);
    assert!(complete_sample(hand, ids, &[a, a]).is_none());
    assert!(complete_sample(hand, ids, &[a, b, hand[0].uid]).is_none());
    assert!(complete_sample(&hand[1..], ids, &[hand[0].uid]).is_none());
}

#[test]
fn even_an_unused_revealed_card_must_match_the_sample() {
    use trace7_rules::{Action, Phase, id};
    let mut g = duplicate_deal();
    g.phase = Phase::Action;
    g.active = Side::Runner;
    g.side = Side::Runner;
    g.runner.clicks = 4;
    g.runner.hand[0].id = id("burner").unwrap();
    g.begin_recording();
    let p = &g.runner.hand[0];
    g.apply(Action::Play {
        uid: p.uid,
        cost: p.id.card().cost.unwrap_or(0),
    })
    .unwrap();
    for _ in 0..16 {
        if g.prompt.is_some() {
            break;
        }
        g.apply(Action::Continue).unwrap();
    }
    assert_eq!(g.selected.len(), 3);
    let bindings = Bindings {
        event_count: Some(0),
        ..Bindings::default()
    };
    let mut retained = serde_json::json!({"eventCount":1,"events":[{
        "kind":"reveal","from":"hand","side":"runner",
        "ids":["hedge_fund","hedge_fund","hedge_fund"]
    }]});
    bindings.verify_hand_reveals(&g, &retained).unwrap();
    retained["events"][0]["ids"][2] = "ice_wall".into();
    assert_eq!(
        bindings.verify_hand_reveals(&g, &retained),
        Err("hand reveal")
    );
}
