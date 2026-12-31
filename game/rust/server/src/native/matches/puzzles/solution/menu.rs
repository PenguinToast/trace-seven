//! Resolve authored commands against the same filtered choices the engine
//! gives an acting player. This module never renders a board, reads a caption,
//! or accepts an internal card identifier from the puzzle.
use crate::native::matches::portable::{Access, Destination, Operation, Price, central};
use trace7_live::manual::observation::{OfferKind, PickPurpose};
mod corp;
mod history;
mod identity;
mod picks;
use identity::PrivateSlot;
#[cfg(test)]
mod pick_tests;
#[cfg(test)]
mod portable_tests;
mod record;
mod slots;
use super::{Command, CounterCost, ManualMatch, Print, PrintId, Side, Step, Target};
use trace7_live::manual::{
    Action, FundingSource, RunChoice, RunnerChoice, RunnerPending,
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
        let mut seat = game.observation(side).ok()?;
        let g = game.trusted_game();
        let actions = game.menu(side);
        if seat.offers.len() != actions.len() {
            return None;
        }
        g.recorded_grant_modes(actions, &mut seat.offers);
        Some(Self {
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
        // Use the same coordinates as the writer, including an encounter
        // copy which has no slot among the installed ice.
        self.location(&self.slot_of(uid)?)
            .filter(|face| face.uid == uid)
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
    pub(super) fn candidates<'m>(&'m self, step: &'m Step) -> impl Iterator<Item = usize> + 'm {
        self.seat
            .offers
            .iter()
            .enumerate()
            .filter_map(move |(i, o)| {
                if matches!(step.command, Command::Break { .. }) {
                    return self.matches_break(step, i).then_some(i);
                }
                if !self.matches(step, i, o) {
                    return None;
                }
                let matches_price =
                    if matches!(step.command, Command::Bid { .. } | Command::Pay { .. }) {
                        step.clicks.is_none()
                            && step
                                .credits
                                .is_some_and(|v| v >= 0 && o.amount == Some(i64::from(v)))
                    } else if step.credits.is_none() && step.clicks.is_none() {
                        true
                    } else if matches!(step.command, Command::Install { .. })
                        && let Some((_, _, cost)) =
                            self.game.trusted_game().fixed_install(&self.actions()[i])
                    {
                        // Earlier picks carried the empty display estimate.
                        // A bundled review still has to match its final bill.
                        // New picks bind zero as strictly as a positive fee.
                        step.clicks.is_none()
                            && step.credits.is_none_or(|n| {
                                n == cost
                                    || n == 0 && (step.variant.is_none() || step.bundle.is_some())
                            })
                    } else {
                        // An old script may supply only one amount, or omit
                        // both. Preserve its original constraints. In a new
                        // recording a zero and a single click are explicit.
                        let price = self.selection_price(i, &step.command)?;
                        // Prior recorders could quote a later bill (such
                        // as an install allowance). Only a legacy selector
                        // can match that displayed estimate.
                        step.credits.is_none_or(|n| {
                            price.credits.map(i64::from).unwrap_or(o.credit_cost) == i64::from(n)
                        }) && step
                            .clicks
                            .is_none_or(|n| price.clicks.unwrap_or_default() == n)
                    };
                matches_price.then_some(i)
            })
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
    fn unique(
        &self,
        step: &Step,
        first: usize,
        mut others: impl Iterator<Item = usize>,
    ) -> Option<usize> {
        let Some(second) = others.next() else {
            return Some(first);
        };
        if others.next().is_some() {
            return None;
        }
        if self.break_alias(step, first, second) {
            return Some(first);
        }
        self.break_alias(step, second, first).then_some(second)
    }

    pub(in super::super) fn index(&self, step: &Step) -> Option<usize> {
        if step.actor != self.seat.side {
            return None;
        }
        let mut hits = self.candidates(step);
        let first = hits.next()?;
        let Some(variant) = &step.variant else {
            return self.unique(step, first, hits);
        };
        let Some(second) = hits.next() else {
            // An exact selector keeps its subject even when no
            // sibling remains. Ordinary collision variants still require a collision.
            return (self.subject(step, first).as_ref() == Some(variant)).then_some(first);
        };
        let group = [first, second].into_iter().chain(hits).collect::<Vec<_>>();
        let mut found = group
            .iter()
            .copied()
            .filter(|&i| self.variant(step, i).as_ref() == Some(variant));
        let Some(pick) = found.next() else {
            return self.historical_variant(step, &group, variant);
        };
        self.unique(step, pick, found)
    }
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
                if let Some(slot) = PrivateSlot::read(path) {
                    return slot.matches(m, i);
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

    fn site<'a>(&'a self, action: &'a Action, offer: &'a Offer) -> Option<&'a str> {
        offer.server.as_deref().or_else(|| {
            self.game
                .trusted_game()
                .server_install(action)
                .map(|(_, s, _)| s)
        })
    }
    fn public_card(&self, p: &Print, uid: u32) -> bool {
        self.visible_face(&self.game.trusted_game().uid(uid))
            .is_some_and(|f| p.seen(self, f))
    }
    /// The rules own fixed amounts. Some choices expose an additional
    /// amount only on the actor's offer. Don't promote a later ability bill
    /// or an install's lower bound into a fixed charge.
    fn selection_price(&self, i: usize, cmd: &Command) -> Option<Price> {
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let o = &self.seat.offers[i];
        if let Some(access) = Access::capture(g, action) {
            return Some(access.price);
        }
        let mut price = Price::ordinary(g, action);
        // Selecting an incoming card with a destination still to choose
        // commits no price, even when the minimum shown is zero.
        if self.seat.side == Side::Corp && matches!(cmd, Command::Install { .. }) {
            return Some(price);
        }
        if price.credits.is_none()
            && !matches!(action, Action::Ability { .. } | Action::Install { .. })
        {
            let n = self.price(i, o, cmd);
            if n != 0 || matches!(cmd, Command::Install { .. }) {
                price.credits = Some(n.try_into().ok()?);
            }
        }
        if price.clicks.is_none() && o.click_cost != 0 {
            price.clicks = Some(o.click_cost.try_into().ok()?);
        }
        Some(price)
    }

    fn price(&self, i: usize, o: &Offer, cmd: &Command) -> i64 {
        if matches!(cmd, Command::Install { .. }) && self.seat.side == Side::Runner {
            let g = self.game.trusted_game();
            let action = &self.actions()[i];
            // A legacy Install selector also included the program's
            // install price when identifying a used program to trash.
            if o.pick_purpose != Some(PickPurpose::Install)
                && !picks::legacy_install(g, action, self.purpose(action, o))
            {
                return o.credit_cost;
            }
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
            Action::Runner(RunnerChoice::Pick(_))
                if matches!(g.runner_pending, Some(RunnerPending::BoardTarget { .. })) =>
            {
                o.pick_purpose
                    .and_then(PickPurpose::board_marker)
                    .map(PickPurpose::key)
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
            _ => g
                .selection_purpose(action)
                .map(|p| p.key())
                .or_else(|| corp::purpose(g, action, o))
                .or(o.pick_purpose.map(PickPurpose::key)),
        }
    }
    fn answer(
        &self,
        action: &Action,
        o: &Offer,
        purpose: Option<&'static str>,
    ) -> (Option<&'static str>, Option<String>, Option<bool>) {
        let g = self.game.trusted_game();
        if let Some(scope) = o.decline_scope() {
            return (purpose, Some(scope.mode().into()), None);
        }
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
                _ => {}
            }
        }
        let mut reply = o.answer;
        corp::augment(g, action, o, &mut tag, &mut reply);
        if matches!(action, Action::Runner(_) | Action::Deposit(_))
            && let Some(trace7_live::manual::ReplyValue::Amount(n)) =
                g.reply(action).and_then(|r| r.value())
        {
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

    fn matches_access(&self, step: &Step, access: Access) -> bool {
        use Command::*;
        let Some(target) = self.seat.accessing.as_ref() else {
            return false;
        };
        let price = access.price;
        let seen = |p: &Print| p.seen(self, target.into());
        let quoted = |cost: &Option<super::AccessCost>| {
            // Older steals and trashes can omit the additional price.
            cost.is_none() || cost == &price.access_cost
        };
        match (&step.command, access.operation) {
            (Leave { card }, Operation::Leave) => seen(card),
            (Steal { card, access_cost }, Operation::Steal) => seen(card) && quoted(access_cost),
            (
                Trash {
                    card,
                    source,
                    access_cost,
                },
                Operation::Trash(tool),
            ) => {
                seen(card)
                    && quoted(access_cost)
                    && match (source, tool) {
                        (Some(p), Some(uid)) => self.public_card(p, uid),
                        (None, None) => true,
                        _ => false,
                    }
            }
            (
                Ability {
                    source,
                    target: Some(card),
                    mode,
                    index: None,
                    access_cost,
                },
                Operation::Ability {
                    source: tool,
                    mode: op,
                },
            ) => {
                seen(card)
                    && self.public_card(source, tool)
                    && access_cost == &price.access_cost
                    && match mode {
                        // First-generation hosting abilities omitted the mode.
                        None => op == "host",
                        Some(mode) => {
                            mode == op
                                && step.credits == price.credits
                                && step.clicks == price.clicks
                        }
                    }
            }
            _ => false,
        }
    }

    fn matches(&self, step: &Step, i: usize, o: &Offer) -> bool {
        use Command::*;
        let cmd = &step.command;
        let v = &self.seat;
        let g = self.game.trusted_game();
        let action = &self.actions()[i];
        let focus = |p: &Print| v.focus.as_ref().is_some_and(|c| p.seen(self, c.into()));
        if matches!(
            cmd,
            Steal { .. } | Leave { .. } | Trash { .. } | Ability { .. }
        ) && let Some(access) = Access::capture(g, action)
        {
            return self.matches_access(step, access);
        }
        let purpose = self.purpose(action, o);
        match cmd {
            Advance { card } => o.kind == OfferKind::Advance && card.offered(self, i),
            Score { card } => o.kind == OfferKind::Score && card.offered(self, i),
            Rez { card } => o.kind == OfferKind::Rez && card.offered(self, i),
            Play { card } => o.kind == OfferKind::Play && card.offered(self, i),
            Expend { card } => o.kind == OfferKind::Expend && card.offered(self, i),
            Install { card, server, host } => {
                let site = self.site(action, o);
                if let Some(host) = host {
                    let Some(Destination::Host(uid)) =
                        site.and_then(|s| Destination::resolve(g, s))
                    else {
                        return false;
                    };
                    if server.is_some() || host.uid.is_none() || !self.public_card(host, uid) {
                        return false;
                    }
                } else if server.as_deref() != site
                    && !(server.is_none()
                        && step.variant.is_none()
                        && picks::omitted_install_site(g, action))
                {
                    // Historical host/<handle> strings match that exact live key only.
                    return false;
                }
                if o.id.is_some() || o.card.is_some() {
                    (o.kind == OfferKind::Play
                        || purpose == Some("install")
                        || picks::legacy_install(g, action, purpose))
                        && card.offered(self, i)
                } else {
                    purpose == Some("install") && site.is_some() && focus(card)
                }
            }
            Pause { .. } | Timing { .. } | CancelOrder {} => false,
            EndTurn {} => o.kind == OfferKind::EndTurn,
            JackOut {} => o.kind == OfferKind::JackOut,
            RemoveTag {} => o.kind == OfferKind::RemoveTag,
            Purge {} => o.kind == OfferKind::Purge,
            Credit {} => o.kind == OfferKind::Credit,
            Draw {} => o.kind == OfferKind::Draw,
            Pass {} => o.kind == OfferKind::Continue && !g.continue_approaches(),
            Bid { contest, source } => {
                o.contest == Some(*contest) && source.as_ref().is_none_or(focus)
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
                    || o.kind == OfferKind::Run && o.server.as_ref() == Some(server)
                    || purpose == Some("run") && o.mode.as_ref() == Some(server)
            }
            Approach { server, ice } => {
                o.kind == OfferKind::Continue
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
            Steal { .. } | Leave { .. } => false,
            Trash {
                card,
                source,
                access_cost,
            } => {
                o.kind == OfferKind::TrashResource
                    && source.is_none()
                    && access_cost.is_none()
                    && card.offered(self, i)
            }
            Choice {
                source,
                purpose: why,
                amount,
                server,
                mode,
                answer,
            } => {
                // Older books ranked rows as an amount and chose a new
                // paid exception as a generic answer. Breaks, firing and
                // copies have always required an explicit ice and row.
                use trace7_live::manual::RowOperation;
                if g.row_choice(action).is_some_and(|r| {
                    matches!(
                        r.operation,
                        RowOperation::Break | RowOperation::Fire | RowOperation::Copy
                    )
                }) {
                    return false;
                }
                let (kind, tag, reply) = self.answer(action, o, purpose);
                if let Some(breach) = central(g, action) {
                    // Original books name the attacked server, including
                    // when the breach was redirected. A bound selector
                    // always names the actual central pile.
                    let Some(server) = server else { return false };
                    return why.as_deref() == Some("access")
                        && source.as_ref().is_none_or(focus)
                        && amount.is_none()
                        && mode.is_none()
                        && answer.is_none()
                        && if step.variant.is_some() {
                            server == breach
                        } else {
                            v.run.as_ref().is_some_and(|r| r.server == *server)
                        };
                }
                let scoped = o.decline_scope().is_some();
                if scoped && mode != &tag {
                    return o.kind == OfferKind::Choice
                        && why.as_deref() == kind
                        && amount.is_none()
                        && server.is_none()
                        && self.historical_decline(action, *answer, mode.as_deref())
                        && source.as_ref().is_none_or(focus);
                }
                let source_ok = source.as_ref().is_none_or(|p| {
                    // The issuer and the focused subject can be different.
                    if scoped || matches!(action, Action::Deposit(_)) {
                        g.reply_source(action)
                            .is_some_and(|uid| self.public_card(p, uid))
                    } else {
                        focus(p)
                    }
                });
                o.kind == OfferKind::Choice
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
                            o.server.as_ref() == Some(site) || tag.as_ref() == Some(site)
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
                access_cost,
            } => {
                if access_cost.is_some() {
                    return false;
                }
                let offered = o.playback_ability_mode();
                let subject = g.ordered_trigger_subject(action).map(|p| p.uid);
                let same_target = match (target, subject) {
                    (None, None) => true,
                    (Some(p), Some(uid)) => self.public_card(p, uid),
                    _ => false,
                };
                (subject.is_some()
                    || matches!(
                        o.kind,
                        OfferKind::Ability | OfferKind::RunnerAbility | OfferKind::DynamicAbility
                    ))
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
                matches!(o.kind, OfferKind::Select | OfferKind::Choice)
                    && source.as_ref().is_none_or(focus)
                    && (why.as_deref() == purpose
                        || picks::legacy_select(g, action, o, why.as_deref(), purpose)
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
                            // One declaration chooses a set. Counterfeit
                            // duplicates cannot fill in for a missing name.
                            types.len() == mask.count_ones() as usize
                                && trace7_live::manual::cards::ice::declared_types(mask)
                                    .all(|kind| types.iter().any(|name| name == kind))
                        }),
                    }
            }
            Subroutine {
                ice,
                index,
                effect,
                breaker,
            } => {
                use trace7_live::manual::RowOperation;
                let Some(row) = g.row_choice(action) else {
                    return false;
                };
                // Only an initial exception trashes a breaker. A replacement
                // choice after payment cannot select another copy to spend.
                let source = match row.operation {
                    RowOperation::Keep(uid) => {
                        breaker.as_ref().is_some_and(|p| self.public_card(p, uid))
                    }
                    _ => breaker.is_none(),
                };
                // Older scripts called a copy a fire. It remains a copy at this window.
                source
                    && (effect == row.operation.key()
                        || effect == "fire" && row.operation == RowOperation::Copy)
                    && *index == row.index
                    && self.public_card(ice, row.ice)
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
        let omitted = break_counter.is_none()
            && terms
                .breaks
                .as_ref()
                .is_some_and(|q| q.rate.omitted_counter());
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
            && (omitted || same_counter(break_counter, price.break_counter))
            && same_counter(counter_boost, price.counter_boost)
    }
}
