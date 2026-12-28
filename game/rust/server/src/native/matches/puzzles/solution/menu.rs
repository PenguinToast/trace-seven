//! Resolve authored commands against the same filtered choices the engine
//! gives an acting player. This module never renders a board, reads a caption,
//! or accepts an internal card identifier from the puzzle.
mod corp;
mod record;
mod slots;
use super::{Command, CounterCost, ManualMatch, Print, PrintId, Side, Step, Target};
use sha2::{Digest, Sha256};
use trace7_live::manual::{
    Action, FundingSource, RunChoice, RunWindow, RunnerChoice, RunnerPending,
    observation::{Card, Observation, Offer},
};

pub(in super::super) struct Menu<'a> {
    pub(in super::super) game: &'a ManualMatch,
    pub(in super::super) seat: Observation,
    identities: [String; 2],
    keys: std::cell::OnceCell<Vec<String>>,
}

#[derive(Clone, Copy)]
pub(super) struct Face<'a> {
    pub(super) print: Option<PrintId>,
    pub(super) uid: &'a str,
}
impl<'a> From<&'a Card> for Face<'a> {
    fn from(c: &'a Card) -> Self {
        Self {
            print: c.id,
            uid: &c.uid,
        }
    }
}
fn slot(s: &str) -> Option<usize> {
    if s.starts_with('0') || !s.bytes().all(|n| n.is_ascii_digit()) {
        return None;
    }
    s.parse::<usize>().ok()?.checked_sub(1)
}

impl<'a> Menu<'a> {
    pub(in super::super) fn new(game: &'a ManualMatch, side: Side) -> Option<Self> {
        let seat = game.observation(side).ok()?;
        let g = game.trusted_game();
        (seat.offers.len() == game.menu(side).len()).then(|| Self {
            game,
            seat,
            keys: Default::default(),
            identities: [g.handle(&g.corp.identity), g.handle(&g.runner.identity)],
        })
    }
    fn actions(&self) -> &[Action] {
        self.game.menu(self.seat.side)
    }
    pub(super) fn location(&self, path: &str) -> Option<Face<'_>> {
        let mut parts = path.split(".hosted.");
        let (name, n) = parts.next()?.rsplit_once('.')?;
        let i = slot(n)?;
        let v = &self.seat;
        let mut card = match name {
            "corp.identity" if i == 0 => {
                return Some(Face {
                    uid: &self.identities[0],
                    print: v.corp.identity,
                });
            }
            "runner.identity" if i == 0 => {
                return Some(Face {
                    uid: &self.identities[1],
                    print: v.runner.identity,
                });
            }
            "rig" => v.rig.get(i)?,
            "grip" if v.side == Side::Runner => v.hand.get(i)?,
            "hq" if v.side == Side::Corp => v.hand.get(i)?,
            "heap" => v.runner.discard.get(i)?,
            "archives" => v.corp.discard.get(i)?,
            "encounter" if i == 0 => v.run.as_ref().filter(|r| r.temporary)?.ice.as_ref()?,
            "runner.scored" => v.runner.scored.get(i)?,
            "corp.scored" => v.corp.scored.get(i)?,
            "corp.other" => v.corp.other.get(i)?,
            "runner.other" => v.runner.other.get(i)?,
            _ => {
                let (site, kind) = name.rsplit_once('.')?;
                let row = v.servers.iter().find(|s| s.id == site)?;
                match kind {
                    "ice" => row.ice.get(i)?,
                    "root" => row.root.get(i)?,
                    _ => return None,
                }
            }
        };
        for part in parts {
            card = card.hosted.get(slot(part)?)?;
        }
        Some(card.into())
    }
    fn visible_face(&self, uid: &str) -> Option<Face<'_>> {
        fn find<'a>(c: &'a Card, uid: &str) -> Option<&'a Card> {
            if c.uid == uid {
                return Some(c);
            }
            c.hosted.iter().find_map(|h| find(h, uid))
        }
        let v = &self.seat;
        if uid == self.identities[0] {
            return self.location("corp.identity.1");
        }
        if uid == self.identities[1] {
            return self.location("runner.identity.1");
        }
        v.hand
            .iter()
            .chain(&v.rig)
            .chain(v.servers.iter().flat_map(|s| s.ice.iter().chain(&s.root)))
            .chain(
                [&v.corp, &v.runner]
                    .into_iter()
                    .flat_map(|p| p.scored.iter().chain(&p.discard).chain(&p.other)),
            )
            .find_map(|c| find(c, uid))
            .map(Face::from)
    }
    pub(super) fn account(
        &self,
        source: FundingSource,
        kind: &str,
        card: Option<&Print>,
    ) -> Option<String> {
        match (source, kind, card) {
            (FundingSource::Pool, "pool", None) | (FundingSource::Run, "run", None) => {
                Some(kind.into())
            }
            (FundingSource::Card(uid), "card", Some(card)) => {
                let id = self.game.trusted_game().uid(uid);
                card.seen(self, self.visible_face(&id)?).then_some(id)
            }
            _ => None,
        }
    }
    pub(super) fn accounts(&self) -> impl Iterator<Item = FundingSource> + '_ {
        self.game
            .trusted_game()
            .funding
            .iter()
            .flat_map(|p| p.sources.iter().skip(p.assigned.len()).map(|x| x.source))
    }
    fn signed(&self, i: usize) -> Vec<u8> {
        let mut buf = Vec::new();
        self.game.write_offer(&self.actions()[i], &mut buf);
        buf
    }
    fn private_pick(&self, which: usize, slot: &str) -> bool {
        let Some((kind, n)) = slot.split_once('.') else {
            return false;
        };
        let Some(position) = self::slot(n) else {
            return false;
        };
        let a = &self.seat.offers[which];
        if kind == "top" {
            return a.deck_position == Some(position + 1);
        }
        if kind != "pick" || a.deck_position.is_some() {
            return false;
        }
        self.pick_rank(which) == Some(position)
    }
    fn candidates<'m>(&'m self, step: &'m Step) -> impl Iterator<Item = usize> + 'm {
        self.seat
            .offers
            .iter()
            .enumerate()
            .filter_map(move |(i, o)| {
                if matches!(step.command, Command::Break { .. }) {
                    return self.matches_break(step, i).then_some(i);
                }
                let matches_price =
                    if matches!(step.command, Command::Bid { .. } | Command::Pay { .. }) {
                        step.clicks.is_none()
                            && step
                                .credits
                                .is_some_and(|v| v >= 0 && o.amount == Some(i64::from(v)))
                    } else {
                        step.credits
                            .is_none_or(|n| self.price(i, o, &step.command) == i64::from(n))
                            && step.clicks.is_none_or(|n| o.click_cost == i64::from(n))
                    };
                (matches_price && self.matches(&step.command, i, o)).then_some(i)
            })
    }
    // A private rank orders unique signed offers, independently of how
    // the picker groups or sorts the buttons. Preserve older pick.N slots.
    fn pick_rank(&self, which: usize) -> Option<usize> {
        let a = &self.seat.offers[which];
        let mut copies = self
            .seat
            .offers
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                row.id == a.id
                    && row.kind == a.kind
                    && row.pick_purpose == a.pick_purpose
                    && row.credit_cost == a.credit_cost
                    && row.click_cost == a.click_cost
            })
            .map(|(i, _)| self.signed(i))
            .collect::<Vec<_>>();
        copies.sort_unstable();
        if copies.len() < 2 || copies.windows(2).any(|w| w[0] == w[1]) {
            return None;
        }
        copies.binary_search(&self.signed(which)).ok()
    }

    // The full shortcut is an alias only for the precise activation the
    // rules will execute. Both offers must match this step's ice, ordered
    // rows and cost in matches_break. A second ability on the same copy
    // can have identical costs and still be a different commitment.
    fn break_alias(&self, step: &Step, full: usize, direct: usize) -> bool {
        matches!(step.command, Command::Break { .. })
            && self
                .game
                .trusted_game()
                .action_terms(&self.actions()[full])
                .full_break
                .is_some_and(|terms| terms.activation() == &self.actions()[direct])
    }

    pub(super) fn represents(&self, step: &Step, resolved: usize, request: usize) -> bool {
        self.actions()[resolved] == self.actions()[request]
            || self.break_alias(step, resolved, request)
    }
    pub(in super::super) fn index(&self, step: &Step) -> Option<usize> {
        if step.actor != self.seat.side {
            return None;
        }
        let mut hits = self.candidates(step);
        let first = hits.next()?;
        let Some(variant) = &step.variant else {
            let Some(other) = hits.next() else {
                return Some(first);
            };
            if hits.next().is_some() {
                return None;
            }
            if self.break_alias(step, first, other) {
                return Some(first);
            }
            return self.break_alias(step, other, first).then_some(other);
        };
        let second = hits.next()?;
        let group = [first, second].into_iter().chain(hits).collect::<Vec<_>>();
        let mut found = group
            .iter()
            .filter(|&&i| variant_token(group.len(), &self.signed(i)) == *variant);
        let pick = *found.next()?;
        found.next().is_none().then_some(pick)
    }
}

pub(super) fn variant_token(count: usize, bytes: &[u8]) -> String {
    let id = Sha256::new()
        .chain_update(b"puzzle/variant/v1")
        .chain_update((count as u64).to_be_bytes())
        .chain_update(bytes)
        .finalize();
    format!("{id:x}")[..32].into()
}

impl Print {
    fn seen(&self, m: &Menu<'_>, face: Face<'_>) -> bool {
        face.print == Some(self.id)
            && self.uid.as_ref().is_none_or(|path| {
                m.location(path)
                    .is_some_and(|slot| slot.print == face.print && slot.uid == face.uid)
            })
    }
    fn offered(&self, m: &Menu<'_>, i: usize) -> bool {
        let o = &m.seat.offers[i];
        o.id == Some(self.id)
            && self.uid.as_deref().is_none_or(|path| {
                if path.starts_with("pick.") || path.starts_with("top.") {
                    return m.private_pick(i, path);
                }
                m.location(path)
                    .is_some_and(|slot| slot.print == o.id && Some(slot.uid) == o.card.as_deref())
            })
    }
}

impl Menu<'_> {
    // An approach names the next, inward ICE. A card hidden from this seat
    // has only a public one-based slot, even in an author's private script.
    fn approaching(&self) -> Option<(usize, &Card)> {
        let run = self.seat.run.as_ref()?;
        let server = self.seat.servers.iter().find(|s| s.id == run.server)?;
        let card = server.ice.get(run.ice_ahead.checked_sub(1)?)?;
        Some((run.ice_ahead, card))
    }

    /// Earlier portable moves encoded a whole Runner memory plan as
    /// select/trash with the incoming program as its source. Resolve each
    /// chosen copy against the original picker, before any leaves play.
    pub(super) fn replacement_copies(
        &self,
        incoming: &Print,
        targets: &[Target],
    ) -> Option<(usize, Vec<String>)> {
        if self.seat.side != Side::Runner
            || !self
                .seat
                .focus
                .as_ref()
                .is_some_and(|c| incoming.seen(self, c.into()))
            || targets.len() > self.actions().len()
        {
            return None;
        }
        let mut first = None;
        let mut ids = Vec::with_capacity(targets.len());
        for target in targets {
            let Target::Card(card) = target else {
                return None;
            };
            let mut matches = self.actions().iter().enumerate().filter_map(|(i, action)| {
                (matches!(action, Action::Runner(RunnerChoice::Replace(_)))
                    && card.offered(self, i))
                .then_some(i)
            });
            let i = matches.next()?;
            if matches.next().is_some() {
                return None;
            }
            first.get_or_insert(i);
            ids.push(self.seat.offers[i].card.clone()?);
        }
        Some((first?, ids))
    }

    fn access_source(&self, action: &Action) -> Option<u32> {
        use RunChoice::*;
        let Action::Encounter(c) = action else {
            return None;
        };
        match *c {
            FreeTrash(uid)
            | TrashWithVirus(uid)
            | TrashWithGrip { uid, .. }
            | TrashWithStealth { uid, .. }
            | TrashToDraw { uid, .. }
            | RemoveAccess { uid, .. }
            | SkipFaceup(uid) => Some(uid),
            _ => None,
        }
    }
    fn public_card(&self, p: &Print, uid: u32) -> bool {
        self.visible_face(&self.game.trusted_game().uid(uid))
            .is_some_and(|f| p.seen(self, f))
    }
    fn price(&self, i: usize, o: &Offer, cmd: &Command) -> i64 {
        if matches!(cmd, Command::Install { .. })
            && self.seat.side == Side::Runner
            && o.pick_purpose == Some("install")
        {
            let g = self.game.trusted_game();
            let action = &self.actions()[i];
            // A committed quote accounts for the selected host. A subsequent
            // memory or host choice may still be needed for a proposed install.
            if let Some((_, fee)) = trace7_live::manual::install_price(g, action) {
                return fee.into();
            }
            if let Action::Runner(RunnerChoice::Pick(uid)) = action
                && let Some(p) = g.piece(*uid)
            {
                return trace7_live::manual::runner_install_cost(g, p).into();
            }
        }
        o.credit_cost
    }

    fn purpose(&self, action: &Action, o: &Offer) -> Option<&'static str> {
        let g = self.game.trusted_game();
        match action {
            Action::Runner(RunnerChoice::Mode(_)) => Some("mode"),
            Action::Select(_)
                if g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == RunWindow::OtherRoot) =>
            {
                Some("access")
            }
            Action::Select(_)
                if g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == RunWindow::GripCost) =>
            {
                Some("trash")
            }
            Action::Runner(RunnerChoice::Pass)
                if matches!(
                    g.runner_pending,
                    Some(RunnerPending::RecycleInstalled { .. })
                ) =>
            {
                Some("trash")
            }
            Action::Runner(RunnerChoice::Amount(_))
                if matches!(
                    g.prompt.map(|q| q.effect),
                    Some(trace7_live::manual::cards::Effect::RunInstruction(
                        trace7_live::manual::cards::selection::RunInstruction::MatchRigCosts(_)
                    ))
                ) =>
            {
                Some("mode")
            }
            Action::Encounter(RunChoice::Order(_) | RunChoice::OrderPart(..)) => Some("order"),
            Action::Encounter(RunChoice::Root(_)) => Some("access"),
            _ => corp::purpose(g, action, o).or(o.pick_purpose),
        }
    }
    fn answer(
        &self,
        action: &Action,
        o: &Offer,
        purpose: Option<&'static str>,
    ) -> (Option<&'static str>, Option<String>, Option<bool>) {
        let g = self.game.trusted_game();
        let mut tag = o.mode.clone().or_else(|| g.playback_mode(action));
        let mut kind = purpose;
        if let Action::Encounter(run) = action {
            match run {
                RunChoice::EndRun | RunChoice::Pay(_) | RunChoice::Spend(_) => {
                    kind = Some("mode");
                    tag = Some(
                        match run {
                            RunChoice::EndRun => "end",
                            RunChoice::Pay(_) => "pay",
                            _ => "spend",
                        }
                        .into(),
                    );
                }
                RunChoice::SkipFaceup(_) => {
                    tag = Some("skip-faceup".into());
                }
                _ => {}
            }
        }
        let mut reply = o.answer;
        corp::augment(g, action, o, &mut tag, &mut reply);
        if let Action::Runner(RunnerChoice::Confirm(yes)) = action
            && let Some(RunnerPending::AccessPower { cost, .. }) = g.runner_pending.as_ref()
            && *cost > 0
        {
            reply = None;
            tag = Some(if *yes { *cost } else { 0 }.to_string());
        }
        if let Action::Runner(RunnerChoice::Amount(n)) = action {
            reply = None;
            tag = Some(n.to_string());
        }
        if matches!(
            kind,
            Some("fireSub" | "replace" | "install" | "recover" | "trash")
        ) && matches!(
            action,
            Action::Answer(false)
                | Action::CorpChoice(trace7_live::manual::CorpChoice::Decline)
                | Action::Runner(RunnerChoice::Pass)
        ) && tag.is_none()
        {
            reply = None;
            tag = Some("decline".into());
        }
        (kind, tag, reply)
    }

    fn matches(&self, cmd: &Command, i: usize, o: &Offer) -> bool {
        use Command::*;
        let v = &self.seat;
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let focus = |p: &Print| v.focus.as_ref().is_some_and(|c| p.seen(self, c.into()));
        let access = |p: &Print| {
            v.accessing
                .as_ref()
                .or(v.focus.as_ref())
                .is_some_and(|c| p.seen(self, c.into()))
        };
        let run_ice = || v.run.as_ref()?.ice.as_ref();
        let purpose = self.purpose(action, o);
        match cmd {
            Advance { card } => o.kind == "advance" && card.offered(self, i),
            Score { card } => o.kind == "score" && card.offered(self, i),
            Rez { card } => o.kind == "rez" && card.offered(self, i),
            Play { card } => o.kind == "play" && card.offered(self, i),
            Expend { card } => o.kind == "expend" && card.offered(self, i),
            Install { card, server } => {
                let site = o
                    .server
                    .as_deref()
                    .or_else(|| g.server_install(action).map(|(_, s, _)| s));
                if server.as_deref() != site {
                    return false;
                }
                if o.id.is_some() || o.card.is_some() {
                    (o.kind == "play" || purpose == Some("install")) && card.offered(self, i)
                } else {
                    purpose == Some("install") && site.is_some() && focus(card)
                }
            }
            Pause { .. } | Timing { .. } | CancelOrder {} => false,
            EndTurn {} => o.kind == "end-turn",
            JackOut {} => o.kind == "jack-out",
            RemoveTag {} => o.kind == "remove-tag",
            Purge {} => o.kind == "purge",
            Credit {} => o.kind == "credit",
            Draw {} => o.kind == "draw",
            Pass {} => o.kind == "continue" && !g.continue_approaches(),
            Bid { contest, source } => {
                matches!(action, Action::Bid(_))
                    && source.as_ref().is_none_or(focus)
                    && match contest.as_str() {
                        "psi" => v.psi.is_some(),
                        "trace" => v.trace.is_some(),
                        _ => false,
                    }
            }
            Pay {
                account, source, ..
            } => {
                matches!(action, Action::Funding(_))
                    && self
                        .accounts()
                        .next()
                        .is_some_and(|a| self.account(a, account, source.as_ref()).is_some())
            }
            Run { server } => {
                matches!(action,Action::Runner(RunnerChoice::Run(site)) if site==server)
                    || o.kind == "run" && o.server.as_ref() == Some(server)
                    || purpose == Some("run") && o.mode.as_ref() == Some(server)
            }
            Approach { server, ice } => {
                o.kind == "continue"
                    && v.phase == "movement"
                    && g.continue_approaches()
                    && v.run.as_ref().is_some_and(|r| r.server == *server)
                    && match (ice, self.approaching()) {
                        (None, None) => true,
                        (Some(Target::Card(p)), Some((_, c))) => p.seen(self, c.into()),
                        (
                            Some(Target::Slot {
                                server: site,
                                zone,
                                position,
                            }),
                            Some((slot, c)),
                        ) => c.id.is_none() && site == server && zone == "ice" && slot == *position,
                        _ => false,
                    }
            }
            Steal { card } => o.access == Some("steal") && access(card),
            Leave { card } => o.access == Some("leave") && access(card),
            Trash { card, source } => {
                if o.kind == "trash-resource" {
                    source.is_none() && card.offered(self, i)
                } else {
                    o.access == Some("trash")
                        && access(card)
                        && match (source, self.access_source(action)) {
                            (Some(p), Some(uid)) => self.public_card(p, uid),
                            (None, None) => !o.access_source,
                            _ => false,
                        }
                }
            }
            Choice {
                source,
                purpose: why,
                amount,
                server,
                mode,
                answer,
            } => {
                let (kind, tag, reply) = self.answer(action, o, purpose);
                let source_ok = source.as_ref().is_none_or(|p| {
                    if tag.as_deref() == Some("skip-faceup") {
                        self.access_source(action)
                            .is_some_and(|uid| self.public_card(p, uid))
                    } else {
                        focus(p)
                    }
                });
                o.kind == "choice"
                    && source_ok
                    && *answer == reply
                    && why.as_deref() == kind
                    && match (amount, server, mode) {
                        (Some(n), None, None) => {
                            o.amount == Some(i64::from(*n))
                                || tag.as_deref().is_some_and(|s| {
                                    s.len() <= 6
                                        && s.bytes().all(|b| b.is_ascii_digit())
                                        && s.parse::<u16>() == Ok(*n)
                                })
                        }
                        (None, Some(site), None) => {
                            o.server.as_ref() == Some(site)
                                || tag.as_ref() == Some(site)
                                || kind == Some("access")
                                    && matches!(action, Action::Encounter(RunChoice::Central))
                                    && v.run.as_ref().is_some_and(|r| r.server == *site)
                        }
                        (None, None, Some(m)) => tag.as_ref() == Some(m),
                        (None, None, None) => {
                            tag.is_none()
                                && (o.amount.is_none() || reply.is_some())
                                && o.sub_index.is_none()
                        }
                        _ => false,
                    }
            }
            Ability {
                source,
                target,
                mode,
                index,
            } => {
                if matches!(action, Action::Encounter(RunChoice::HostAccess { .. })) {
                    return source.offered(self, i)
                        && target.as_ref().is_some_and(access)
                        && mode.is_none()
                        && index.is_none();
                }
                let offered = o.playback_ability_mode();
                let subject = g.ordered_trigger_subject(action).map(|p| p.uid);
                let same_target = match (target, subject) {
                    (None, None) => true,
                    (Some(p), Some(uid)) => self.public_card(p, uid),
                    _ => false,
                };
                (subject.is_some()
                    || matches!(o.kind, "ability" | "runner-ability" | "dynamic-ability"))
                    && !o.auto_break
                    && source.offered(self, i)
                    && mode.as_deref() == offered
                    && same_target
                    && index.is_none()
            }
            Select {
                source,
                purpose: why,
                targets,
            } => {
                let [target] = targets.as_slice() else {
                    return false;
                };
                matches!(o.kind, "select" | "choice")
                    && source.as_ref().is_none_or(focus)
                    && (why.as_deref() == purpose
                        || why.is_none()
                            && (matches!(purpose, Some("addAgenda"))
                                || matches!(purpose, Some("access" | "order")) && o.card_pick))
                    && match target {
                        Target::Card(p) => p.offered(self, i),
                        Target::Slot {
                            server,
                            zone,
                            position,
                        } => {
                            matches!(zone.as_str(), "root" | "ice")
                                && self
                                    .location(&format!("{server}.{zone}.{position}"))
                                    .is_some_and(|f| Some(f.uid) == o.card.as_deref())
                        }
                    }
            }
            Subtypes { source, types } => {
                source.as_ref().is_none_or(focus)
                    && !types.is_empty()
                    && match action {
                        Action::Runner(RunnerChoice::Subtype(v)) => {
                            types.len() == 1 && types[0] == v.as_ref()
                        }
                        _ => o.ice_types.is_some_and(|mask| {
                            trace7_live::manual::cards::ice::declared_types(mask)
                                .eq(types.iter().map(String::as_str))
                        }),
                    }
            }
            Subroutine { ice, index, effect } => {
                let firing = purpose == Some("fireSub");
                if !matches!((firing, effect.as_str()), (false, "break") | (true, "fire"))
                    || o.sub_index != Some(*index)
                {
                    return false;
                }
                if firing
                    && v.focus
                        .as_ref()
                        .and_then(|c| c.id)
                        .is_some_and(|id| id.card().kind == trace7_live::manual::Kind::Ice)
                {
                    return focus(ice);
                }
                run_ice().is_some_and(|p| {
                    ice.seen(self, p.into())
                        && p.subs.get(*index).is_some_and(|s| !s.broken && !s.fired)
                })
            }
            Break { .. } => false, // Compared with the exact selected rows and price in matches_break.
        }
    }
}

fn same_counter(cost: &Option<CounterCost>, terms: Option<(&str, usize)>) -> bool {
    match (cost, terms) {
        (None, None) => true,
        (Some(c), Some((name, n))) => {
            usize::from(c.count.get()) == n
                && matches!(
                    (&c.kind, name),
                    (super::PumpCounter::Power, "power") | (super::PumpCounter::Virus, "virus")
                )
        }
        _ => false,
    }
}

impl Menu<'_> {
    fn matches_break(&self, step: &Step, i: usize) -> bool {
        let Command::Break {
            ice,
            breaker,
            subroutines,
            break_counter,
            counter_boost,
        } = &step.command
        else {
            return false;
        };
        if !self
            .seat
            .run
            .as_ref()
            .and_then(|r| r.ice.as_ref())
            .is_some_and(|c| ice.seen(self, c.into()))
        {
            return false;
        }
        let g = self.game.trusted_game();
        let terms = g.action_terms(&self.actions()[i]);
        let price = if let Some(full) = terms.full_break {
            if !self.public_card(breaker, full.source) {
                return false;
            }
            let Some(run) = g.run.as_ref().map(|r| r.displayed_encounter()) else {
                return false;
            };
            if subroutines.len() != full.rows.len()
                || !subroutines
                    .iter()
                    .zip(&full.rows)
                    .all(|(&index, &row)| run.row_id(index) == Some(row))
            {
                return false;
            }
            full.cost
        } else if let Some(quote) = terms
            .breaks
            .filter(|q| self.public_card(breaker, q.source))
            .and_then(|q| q.cost(subroutines))
        {
            quote
        } else {
            return false;
        };
        step.credits.is_none_or(|n| n == price.credits)
            && step.clicks.is_none_or(|n| usize::from(n) == price.clicks)
            && same_counter(break_counter, price.break_counter)
            && same_counter(counter_boost, price.counter_boost)
    }
}
