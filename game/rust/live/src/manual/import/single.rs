//! Resolve a TS PlaybackMove against the legal decisions at its parent.
//! The archive intentionally loses information (for instance, a search can
//! record a print without identifying a copy). Keep every matching offer.
//! Only the caller's verified successor can authorize a conversion.
use super::refs;
use crate::manual::{
    Action, CorpChoice, Game, Kind, ManualMatch, RunChoice, RunWindow, RunnerChoice, RunnerPending,
    cards, early_approach, install_price,
    observation::{Observation, Offer},
    runner_install_cost,
};
use serde_json::Value;
use trace7_rules::observation::{AccessKind, OfferKind, PickPurpose, RowAction};
use trace7_rules::runner::resource;

/// TS privateBoard can replace the accessed card's handle with a temporary
/// HQ slot. Resolve this *one decision's* alias in the authenticated parent.
/// Never change a card in the saved position, or resolve by print or by the
/// number in a "seen-N" slot alone. Only the temporary command is rewritten.
pub(super) fn normalize_access(
    parent: &trace7_archive::Position,
    playback: &mut Value,
    game: &ManualMatch,
) -> Result<(), crate::Error> {
    use crate::{Error, Viewer};
    let g = game.trusted_game();
    if g.side.is_corp() || playback["actor"] != g.side.name() {
        return Ok(());
    }
    let role = match playback["kind"].as_str() {
        Some("leave" | "steal" | "trash") => "card",
        Some("ability") => "target",
        // A reaction, including a contest, may interrupt access.
        Some("bid" | "choice" | "select") => "source",
        _ => return Ok(()),
    };
    let Some(alias) = playback[role]["uid"].as_str() else {
        return Ok(());
    };
    let Some(accessed) = trace7_rules::run::viewed_access(g, g.side) else {
        return Ok(());
    };
    let uid = g.handle(accessed);
    let print = accessed.id.name();
    if alias == uid || playback[role]["id"] != print {
        return Ok(());
    }
    let board = parent.project(Viewer::Runner)?;
    let image = parent.engine().ok_or(Error::Unsupported)?;
    if access_alias(&board, image, print, alias, &uid)? {
        playback[role]["uid"] = uid.into();
    }
    Ok(())
}

fn access_alias(
    board: &Value,
    image: &trace7_archive::Node,
    print: &str,
    alias: &str,
    uid: &str,
) -> Result<bool, crate::Error> {
    use crate::Error;
    // The legacy access summary carries the print and ordinal. The focus
    // holds the acting player's reference, including any anonymization.
    if board["decision"] != "runner"
        || board["accessing"]["id"] != print
        || board["focus"]["id"] != print
        || board["focus"]["uid"] != alias
    {
        // It could be another source on an interrupted access. The normal
        // physical-copy matcher will still require the original handle.
        return Ok(false);
    }
    // These are the only aliases emitted by mask_central_access. In HQ
    // the Runner must actually see that specific temporary slot. A
    // different live handle in the focus is never an alias.
    if alias != "access"
        && !alias
            .strip_prefix("seen-")
            .and_then(|slot| slot.parse::<usize>().ok())
            .and_then(|slot| board["corp"]["hand"].get(slot))
            .is_some_and(|row| row["uid"] == alias && row["id"] == print)
    {
        return Err(Error::Unsupported);
    }
    // A public focus discloses the selected print, but cannot distinguish
    // two copies with the same title. Require the live row itself. A
    // snapshot can share its uid while having a distinct table key.
    let key = image
        .get("root")
        .and_then(|root| root.get("accessing"))
        .and_then(|access| access.get("piece"))
        .and_then(|piece| piece.as_str())
        .ok_or(Error::Unsupported)?;
    let piece = image
        .get("pieces")
        .and_then(|pieces| pieces.get(key))
        .ok_or(Error::Invalid)?;
    if key != uid
        || piece.get("id").and_then(|v| v.as_str()) != Some(print)
        || piece.get("uid").is_some()
    {
        return Err(Error::Unsupported);
    }
    Ok(true)
}

pub(super) fn candidates(game: &ManualMatch, playback: &Value) -> Vec<usize> {
    let g = game.trusted_game();
    let Some(kind) = playback["kind"].as_str() else {
        return vec![];
    };
    if playback["actor"] != g.side.name() {
        return vec![];
    }
    let actions = game.menu(g.side);
    // These variants contain no card or quote, and do not need an observation.
    let basic = match kind {
        "keep" => Some(Action::Keep),
        "mulligan" => Some(Action::Mulligan),
        "end-turn" => Some(Action::EndTurn),
        "credit" => Some(Action::Credit),
        "draw" => Some(Action::Draw),
        "pass" => Some(Action::Continue),
        "purge" => Some(Action::Purge),
        "remove-tag" => Some(Action::RemoveTag),
        "jack-out" => Some(Action::Encounter(RunChoice::JackOut)),
        _ => None,
    };
    if let Some(basic) = basic {
        return actions
            .iter()
            .enumerate()
            .filter_map(|(i, a)| (*a == basic).then_some(i))
            .collect();
    }
    if kind == "select" {
        let Some([target]) = playback["targets"].as_array().map(Vec::as_slice) else {
            return vec![];
        };
        return select(game, playback, target);
    }
    offered(game, playback, |parent, a, o| parent.matches(kind, a, o))
}

/// A bundled pick has one common source and purpose. Resolve each target
/// independently in that decision rather than stripping its other terms.
pub(super) fn select(game: &ManualMatch, playback: &Value, target: &Value) -> Vec<usize> {
    offered(game, playback, |parent, a, o| {
        // A single trigger was a selection, while a planned sequence
        // was an order. Both name the source of the same instruction.
        if playback["kind"] == "select"
            && playback["purpose"] == "order"
            && let Some(uid) = parent.g.ordered_source(a)
        {
            return refs::card(parent.g, target, uid) && parent.source_matches(a, o);
        }
        // The ordinary policy pick uses hand visibility, which would
        // hide the print of a faceup Corp card set aside from R&D.
        let matches_target = match (parent.g.prompt.map(|q| q.effect), a) {
            (Some(cards::Effect::Aside(cards::selection::Aside::Pick)), Action::Select(uid)) => {
                parent
                    .g
                    .aside_pieces()
                    .any(|p| p.uid == *uid && p.faceup && refs::matches(parent.g, target, p))
            }
            _ => refs::offered(parent.g, target, o) || target["hidden"] == true && o.card_pick,
        };
        matches!(o.kind, OfferKind::Select | OfferKind::Choice)
            && (playback["kind"] != "order"
                || o.pick_purpose == Some(PickPurpose::Order) && o.deck_position.is_some())
            && matches_target
            && parent.question(a, o)
    })
}

fn offered(
    game: &ManualMatch,
    playback: &Value,
    accepts: impl Fn(&Parent<'_>, &Action, &Offer) -> bool,
) -> Vec<usize> {
    let g = game.trusted_game();
    if playback["actor"] != g.side.name() {
        return vec![];
    }
    let actions = game.menu(g.side);
    let Ok(seat) = game.observation(g.side) else {
        return vec![];
    };
    if seat.offers.len() != actions.len() {
        return vec![];
    }
    let parent = Parent { g, seat, playback };
    actions
        .iter()
        .zip(&parent.seat.offers)
        .enumerate()
        .filter_map(|(i, (a, o))| accepts(&parent, a, o).then_some(i))
        .collect()
}

struct Parent<'a> {
    g: &'a Game,
    seat: Observation,
    playback: &'a Value,
}

/// Historical moves can carry the signed selection instead of the fixed
/// charge after a waiver. Never substitute any other amount. A split
/// without an allocation has no charge to put on a new recording.
pub(super) fn install_credits(quote: trace7_rules::terms::ServerQuote<'_>, played: &Value) -> i16 {
    if played["credits"] == quote.selected {
        return quote.selected;
    }
    quote.credits.unwrap_or(quote.selected)
}

impl Parent<'_> {
    fn matches(&self, kind: &str, a: &Action, o: &Offer) -> bool {
        let Self {
            g,
            seat,
            playback: p,
        } = self;
        let server = p["server"].as_str();
        let card = &p["card"];
        let price = match kind {
            "bid" => {
                return matches!(a, Action::Bid(n) if p["credits"] == *n)
                    && self.source_matches(a, o)
                    && match p["contest"].as_str() {
                        Some("psi") => seat.psi.is_some(),
                        Some("trace") => seat.trace.is_some(),
                        _ => false,
                    };
            }
            "install" => match a {
                // A direct play carries its quote before replacements.
                Action::Install {
                    server: None, cost, ..
                } => i64::from(*cost),
                _ => g
                    .server_quote(a, 0)
                    .map(|quote| i64::from(install_credits(quote, p)))
                    .or_else(|| install_price(g, a).map(|(_, n)| i64::from(n)))
                    // The decision may still have a memory or host review.
                    // In that case the picker quotes the proposed install.
                    .or_else(|| {
                        if g.side.is_corp() || o.pick_purpose != Some(PickPurpose::Install) {
                            return None;
                        }
                        let uid = match a {
                            Action::Runner(
                                RunnerChoice::Pick(uid)
                                | RunnerChoice::Resource(resource::Choice::Card(uid)),
                            ) => *uid,
                            // A program selected from a public set-aside
                            // group uses the generic physical-card picker.
                            Action::Select(_) => g.program_review(a)?.incoming,
                            _ => return None,
                        };
                        Some(i64::from(runner_install_cost(g, g.piece(uid)?)))
                    })
                    .unwrap_or(o.credit_cost),
            },
            _ => o.credit_cost,
        };
        if p.get("credits").is_some_and(|n| n != price)
            || p.get("clicks").is_some_and(|n| n != o.click_cost)
        {
            return false;
        }
        match kind {
            "approach" => {
                *a == Action::Continue
                    && seat.phase == "movement"
                    && seat.run.as_ref().is_some_and(|run| {
                        Some(run.server.as_str()) == server
                            && p.get("ice").is_none_or(|ice| {
                                seat.servers
                                    .iter()
                                    .find(|s| s.id == run.server)
                                    .and_then(|s| s.ice.get(run.ice_ahead.checked_sub(1)?))
                                    .is_some_and(|next| refs::seen(g, ice, next))
                            })
                    })
            }
            "run" => match a {
                Action::Run(site) | Action::Runner(RunnerChoice::Run(site)) => {
                    Some(site.as_str()) == server
                }
                _ => o.pick_purpose == Some(PickPurpose::Run) && o.mode.as_deref() == server,
            },
            "rez" | "advance" | "score" | "expend" | "play" => {
                o.kind == kind && !matches!(a, Action::Install { .. }) && refs::offered(g, card, o)
            }
            "install" => {
                if p.get("removed").is_some() {
                    return false; // Replacement plans are handled as bundles.
                }
                if let Some((uid, site, _)) = g.server_install(a) {
                    let destination = match p.get("host") {
                        Some(host) => {
                            server.is_none()
                                && g.install_host(site)
                                    .is_some_and(|(piece, _)| refs::matches(g, host, piece))
                        }
                        None => server == Some(site),
                    };
                    return destination && refs::card(g, card, uid);
                }
                (matches!(a, Action::Install { .. })
                    || o.pick_purpose == Some(PickPurpose::Install))
                    && p.get("host").is_none()
                    && o.server.as_deref() == server
                    && refs::offered(g, card, o)
            }
            "trash" if o.kind == OfferKind::TrashResource => {
                p.get("source").is_none() && refs::offered(g, card, o)
            }
            "steal" | "leave" | "trash" => {
                o.access.map(AccessKind::key) == Some(kind)
                    && self.access(card)
                    && match (p.get("source"), access_source(a)) {
                        (Some(source), Some(uid)) => refs::card(g, source, uid),
                        (None, None) => !o.access_source,
                        _ => false,
                    }
            }
            "ability" => self.ability(a, o),
            "stealth-pump" | "counter-pump" => {
                let Action::Encounter(RunChoice::Pump { uid, amount, .. }) = a else {
                    return false;
                };
                if !refs::card(g, &p["source"], *uid) {
                    return false;
                }
                if kind == "stealth-pump" {
                    p["change"] == *amount
                        && (*amount < 0 || trace7_rules::run::stealth_cost(g, a).is_some())
                } else {
                    o.id.and_then(trace7_rules::definition)
                        .and_then(|d| d.breaker)
                        .and_then(|b| b.pump.counter())
                        .is_some_and(|counter| p["counter"] == counter)
                }
            }
            "subroutine" => {
                let firing = o.sub_operation.is_some_and(RowAction::fires);
                let ice = seat
                    .focus
                    .as_ref()
                    .filter(|f| firing && f.id.is_some_and(|id| id.card().kind == Kind::Ice))
                    .or_else(|| seat.run.as_ref()?.ice.as_ref());
                p["effect"] == if firing { "fire" } else { "break" }
                    && o.sub_index.is_some_and(|i| p["index"] == i)
                    && ice.is_some_and(|c| refs::seen(g, &p["ice"], c))
            }
            "subtypes" => {
                self.source_matches(a, o)
                    && p["types"].as_array().is_some_and(|types| match a {
                        Action::Runner(RunnerChoice::Subtype(name)) => {
                            types.len() == 1 && types[0] == name.as_ref()
                        }
                        _ => o
                            .ice_types
                            .is_some_and(|mask| types.iter().eq(cards::ice::declared_types(mask))),
                    })
            }
            // TS writes picks and subroutine rows as their own command
            // types even when the underlying menu calls them choices. In
            // particular a central breach and the root cards can all have
            // the same purpose and server.
            "choice" => {
                o.kind == OfferKind::Choice
                    && !o.card_pick
                    && o.sub_index.is_none()
                    && o.access.is_none()
                    && !matches!(
                        a,
                        Action::Encounter(RunChoice::Root(_) | RunChoice::Archives(_))
                    )
                    && self.question(a, o)
            }
            _ => false,
        }
    }

    fn access(&self, card: &Value) -> bool {
        // The policy observation deliberately uses a synthetic "access"
        // handle. TS recorded a public discard's actual handle, a hidden
        // server slot, or just the print for an anonymous central access.
        // Bind every form to the one copy being accessed in the parent.
        trace7_rules::run::viewed_access(self.g, self.g.side)
            .is_some_and(|piece| refs::matches(self.g, card, piece))
    }

    fn source_matches(&self, action: &Action, offer: &Offer) -> bool {
        let Some(source) = self.playback.get("source") else {
            return true;
        };
        // TS records the focused stack card, without a persistent handle,
        // when a confirmation is about taking, installing or burying it.
        // A reveal alone doesn't imply this: some questions name the owner.
        use cards::Effect::{InstallRevealedTop, OfferBottomStack, OfferTopToGrip};
        if matches!(action, Action::Answer(_)) {
            let top = self.g.runner.deck.first();
            match self.g.prompt.map(|q| q.effect) {
                Some(OfferTopToGrip(uid) | InstallRevealedTop(uid)) => {
                    return top.is_some_and(|p| p.uid == uid && refs::print(source, p.id));
                }
                Some(OfferBottomStack) => {
                    return top.is_some_and(|p| refs::print(source, p.id));
                }
                _ => {}
            }
        }
        if let Some((uid, _)) = self.g.decline_scope(action) {
            return refs::card(self.g, source, uid);
        }
        if offer.early_answer {
            if let Some(question) = self.g.start_question() {
                return refs::card(self.g, source, question.source);
            }
            if let Some(uid) = early_approach(self.g) {
                return refs::card(self.g, source, uid);
            }
        }
        // The actor's visible focus may be absent or show the incoming
        // card. A recorded source must identify the pending instruction.
        if let Some(uid) = self
            .g
            .runner_pending
            .as_ref()
            .and_then(RunnerPending::decision_source)
        {
            return refs::card(self.g, source, uid);
        }
        // A masked reference carries no identifying evidence. A supplied
        // reference must bind to an actual source, even for an offer whose
        // policy observation omits the focus.
        source["hidden"] == true
            || self
                .seat
                .focus
                .as_ref()
                .is_some_and(|f| refs::seen(self.g, source, f))
            || self
                .g
                .prompt
                .is_some_and(|prompt| refs::card(self.g, source, prompt.source))
            || matches!(action, Action::Encounter(_))
                && self
                    .g
                    .run
                    .as_ref()
                    .and_then(|r| r.focus)
                    .is_some_and(|uid| refs::card(self.g, source, uid))
    }

    fn ability(&self, a: &Action, o: &Offer) -> bool {
        let p = self.playback;
        let source = &p["source"];
        if let Some(uid) = access_source(a) {
            return o.access == Some(AccessKind::Ability)
                && refs::card(self.g, source, uid)
                && self.access(&p["target"]);
        }
        if let Some(target) = self.g.ordered_trigger_subject(a) {
            return refs::offered(self.g, source, o) && refs::matches(self.g, &p["target"], target);
        }
        if !matches!(
            o.kind,
            OfferKind::Ability | OfferKind::RunnerAbility | OfferKind::DynamicAbility
        ) || o.auto_break
            || !refs::offered(self.g, source, o)
        {
            return false;
        }
        if let Some(target) = p.get("target")
            && !(matches!(a, Action::Encounter(RunChoice::HostAccess { .. }))
                && self.access(target))
        {
            return false;
        }
        // Historical indices addressed the then-current menu. Never interpret
        // one as a native ability ID after printed abilities have moved.
        p.get("mode").is_none_or(|m| {
            m.as_str()
                .is_some_and(|id| o.playback_ability_mode() == Some(id))
        })
    }

    fn question(&self, a: &Action, o: &Offer) -> bool {
        let p = self.playback;
        if let (Some(given), Some(actual)) = (p["purpose"].as_str(), o.pick_purpose)
            && !same_purpose(given, actual.key())
        {
            return false;
        }
        if !self.source_matches(a, o) {
            return false;
        }
        // TS never writes a mode or a value for an individual card pick.
        if p["kind"] != "choice" {
            return true;
        }
        let saved_mode = self.g.playback_mode(a);
        let mode = self
            .g
            .decline_scope(a)
            .map(|(_, scope)| scope.mode())
            .or_else(|| self.g.printed_choice(a).map(|(id, _)| id))
            .or(o.mode.as_deref())
            .or(saved_mode.as_deref())
            .or_else(|| self.legacy_mode(a));
        if let Some(site) = p["server"].as_str()
            && o.server.as_deref() != Some(site)
            && mode != Some(site)
            && !(matches!(a, Action::Encounter(RunChoice::Central))
                && self.seat.run.as_ref().is_some_and(|r| r.server == site))
        {
            return false;
        }
        let reply = o.answer.or(match a {
            Action::Answer(yes)
            | Action::Runner(RunnerChoice::Confirm(yes) | RunnerChoice::Install(yes)) => Some(*yes),
            Action::Encounter(RunChoice::Pay(_) | RunChoice::EndRun)
                if trace7_rules::run::advanced_toll(self.g).is_some() =>
            {
                Some(matches!(a, Action::Encounter(RunChoice::Pay(_))))
            }
            _ => None,
        });
        if p.get("answer")
            .is_some_and(|given| !given.is_boolean() || given.as_bool() != reply)
        {
            return false;
        }
        if let Some(given) = p.get("amount") {
            // A value and "Decline" can have the same result at this
            // step. Never let a missing value act as a wildcard.
            let amount = o.amount.or_else(|| mode?.parse().ok());
            if !given.is_i64() || given.as_i64() != amount {
                return false;
            }
        }
        if let Some(value) = p.get("mode") {
            let Some(value) = value.as_str() else {
                return false;
            };
            if mode == Some(value) {
                return true;
            }
            // The TS program search used generic zone names. Keep the
            // conversion scoped to typed zone choices, not arbitrary modes.
            use cards::selection::ProgramArea;
            return matches!(
                (a, value),
                (
                    Action::Runner(RunnerChoice::Area(ProgramArea::Stack)),
                    "deck"
                ) | (
                    Action::Runner(RunnerChoice::Area(ProgramArea::Heap)),
                    "discard"
                ) | (
                    Action::Runner(RunnerChoice::Area(ProgramArea::Grip)),
                    "hand"
                )
            );
        }
        true
    }

    /// TS used public mode IDs for several decisions that map directly
    /// to typed actions. Translate at the archive boundary, including
    /// early offers, which can share a menu with ordinary paid actions.
    fn legacy_mode(&self, a: &Action) -> Option<&'static str> {
        use cards::{Effect, behavior::BranchChoice, modes::Key, selection::Instead};
        match a {
            Action::Encounter(choice) => encounter_mode(self.g, *choice),
            Action::CorpChoice(CorpChoice::Mode(id)) => Some(id.name()),
            Action::CorpChoice(CorpChoice::Bottom(bottom)) => {
                Some(if *bottom { "bottom" } else { "top" })
            }
            Action::Runner(RunnerChoice::Mode(key)) => {
                let reward = self.g.reward(self.g.reward_source()?, *key)?;
                reward.mode.or(match reward.key {
                    Key::Draw => Some("draw"),
                    Key::RemoveTags => Some("remove-tag"),
                    Key::Gain => Some("gain"),
                    _ => None,
                })
            }
            Action::Answer(yes) => {
                if let Some(branch) = self.g.answer_branch(a) {
                    return branch.mode().or(match branch.choice {
                        BranchChoice::Tag => Some("tag"),
                        BranchChoice::TakeTags(_) => Some("take-tag"),
                        BranchChoice::Pay { .. } => Some("pay"),
                        BranchChoice::EndRun(_) => Some("end"),
                        _ => None,
                    });
                }
                match self.g.prompt.map(|p| p.effect) {
                    Some(Effect::OfferResourceSearch(None)) => {
                        return Some(if *yes { "virtual" } else { "connection" });
                    }
                    Some(Effect::Wager(Some(_))) => {
                        return Some(if *yes { "odd" } else { "even" });
                    }
                    Some(Effect::ReplaceBreach(Instead::PlaceHq { card: Some(_), .. })) => {
                        return Some(if *yes { "top" } else { "bottom" });
                    }
                    _ => {}
                }
                // An optional picker has a negative answer and physical
                // picks, but no affirmative answer. This also covers an
                // empty private search where only the decline is legal.
                (!*yes && !self.seat.offers.iter().any(|o| o.answer == Some(true)))
                    .then_some("decline")
            }
            _ => None,
        }
    }
}

fn encounter_mode(g: &Game, choice: RunChoice) -> Option<&'static str> {
    use RunChoice::*;
    use cards::ice::{Alternative as Cost, CoreOffer};
    let phase = g.run.as_ref().map(|r| r.phase);
    Some(match choice {
        Spend(_) if matches!(phase, Some(RunWindow::IceToll | RunWindow::EncounterToll)) => "spend",
        Spend(_) => "click",
        Pay(_) => "pay",
        Resolve(_) => "resolve",
        EndRun if phase == Some(RunWindow::SelectTrash) => "decline",
        EndRun => "end",
        TakeTags(_) | AcceptTag(_) => "take-tag",
        TakeDamage(_) | CoreDamage(CoreOffer::Deal(_)) => "damage",
        CoreDamage(CoreOffer::Suffer) => "core",
        Alternative(Cost::LoseCredits(_)) => "credits",
        Alternative(Cost::PayNet(_)) => "net",
        Alternative(Cost::PayTags(_)) => "tags",
        Alternative(Cost::CorpTrashesInstalled) | TrashOwn => "trash",
        TrashProgram
            if g.run
                .as_ref()?
                .trash
                .is_some_and(|t| t.alternative.offers_stack()) =>
        {
            "program"
        }
        TrashProgram => "trash",
        Mill(_) if g.run.as_ref()?.trash.is_some() => "stack",
        Mill(_) => "mill",
        BypassPower => "spend",
        BypassRemove => "remove",
        Done => "done",
        _ => return None,
    })
}

/// TS records a smaller, public vocabulary. The seat observation also
/// describes why the pick is offered (e.g. trash from hand vs installed).
/// Only compare like terms. Missing purpose never chooses a default.
fn same_purpose(recorded: &str, offered: &str) -> bool {
    let purpose = match offered {
        "trashHQ" | "damageTrash" => "trash",
        "shuffleHQ" | "shuffleOptional" => "recycle",
        "moveFrom" => "removeAdvancement",
        "access" | "markIce" | "hostOnIce" | "host" | "install" | "replace" | "trash"
        | "discard" | "recover" | "order" | "run" | "targetServer" | "mode" | "jackOut"
        | "fireSub" | "playOperation" | "moveUpgrade" | "advance" | "removeAdvancement"
        | "derez" | "recycle" | "returnToDeck" | "draw" | "forfeit" | "psiBid"
        | "preventDamage" | "removeTags" | "recoverAgenda" | "purge" | "optional"
        | "accessLimit" => offered,
        _ => return true,
    };
    purpose == recorded
}

fn access_source(action: &Action) -> Option<u32> {
    use RunChoice::*;
    match action {
        Action::Encounter(
            FreeTrash(uid)
            | TrashWithVirus(uid)
            | TrashWithGrip { uid, .. }
            | TrashWithStealth { uid, .. }
            | TrashToDraw { uid, .. }
            | RemoveAccess { uid, .. },
        ) => Some(*uid),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manual::{Phase, Side, id, tests::starter};
    use serde_json::json;

    fn runner_turn() -> ManualMatch {
        let mut game = starter("archived-choice");
        let g = &mut game.game;
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        game
    }

    fn only(game: &ManualMatch, saved: &Value) -> Action {
        let hits = candidates(game, saved);
        assert_eq!(hits.len(), 1, "{saved} in {:?}", game.menu);
        game.menu[hits[0]].clone()
    }

    #[test]
    fn a_fixed_new_remote_pick_cannot_be_retargeted_to_an_existing_server() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.corp.clicks = 3;
        g.corp.credits = 10;
        g.corp.hand[0].id = id("mitosis").unwrap();
        g.corp.hand[1].id = id("flyswatter").unwrap();
        let source = g.corp.hand[0].uid;
        let ice = g.corp.hand[1].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        *menu = g.apply_and_offer(play).unwrap();
        let mut saved = json!({
            "kind":"install","actor":"corp","card":{"id":"flyswatter","uid":g.uid(ice)},
            "credits":0,"server":"new"
        });
        let choice = only(&game, &saved);
        assert_eq!(choice, Action::Select(ice));
        assert_eq!(game.game.server_install(&choice), Some((ice, "new", 0)));
        let visible = crate::manual::view::action(&game.game, &choice);
        assert_eq!(visible["fixedServer"], "new");
        assert_eq!(visible["installCost"], 0);
        saved["server"] = "hq".into();
        assert!(candidates(&game, &saved).is_empty());
        saved["server"] = "new".into();
        saved["credits"] = 1.into();
        assert!(candidates(&game, &saved).is_empty());
        game.game.apply(choice).unwrap();
        assert_eq!(game.game.server("remote1").unwrap().ice[0].uid, ice);
    }

    #[test]
    fn named_operations_recover_the_same_branch_even_when_the_target_description_changes() {
        for (operation, yes, no) in [
            ("scapegoat", "publicity", "shuffle"),
            ("caveat_emptor", "lose-click", "gain-click"),
        ] {
            for has_target in [false, true] {
                let mut game = runner_turn();
                let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
                g.side = Side::Corp;
                g.active = Side::Corp;
                g.corp.clicks = 3;
                g.corp.credits = 10;
                g.bad_pub = 2;
                if has_target {
                    let mut target = g.runner.hand.pop().unwrap();
                    target.id = id("cleaver").unwrap();
                    target.faceup = true;
                    g.rig.push(target);
                }
                g.corp.hand[0].id = id(operation).unwrap();
                let source = g.corp.hand[0].uid;
                let play = g
                    .actions()
                    .into_iter()
                    .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
                    .unwrap();
                *menu = g.apply_and_offer(play).unwrap();
                let mut saved = json!({
                    "kind":"choice","actor":g.side.name(),"source":{"id":operation,"uid":g.uid(source)},
                    "mode":yes
                });
                let choice = only(&game, &saved);
                assert_eq!(choice, Action::Answer(true));
                saved["mode"] = no.into();
                assert_eq!(only(&game, &saved), Action::Answer(false));
                game.game.apply(choice).unwrap();
                if operation == "scapegoat" {
                    assert_eq!(game.game.bad_pub, 0);
                }
            }
        }
    }

    #[test]
    fn consecutive_breach_answers_cannot_switch_their_sources() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.manual_windows = [true; 2];
        g.runner.identity.id = id("mercury_chrome_libertador").unwrap();
        let identity = g.runner.identity.uid;
        let mut device = g.runner.hand.pop().unwrap();
        device.id = id("rotary").unwrap();
        device.faceup = true;
        let extra = json!({
            "kind":"choice","actor":"runner","answer":true,
            "source":{"id":g.runner.identity.id.name(),"uid":g.handle(&g.runner.identity)}
        });
        let decline = json!({
            "kind":"choice","actor":"runner","purpose":"optional","answer":false,
            "source":{"id":device.id.name(),"uid":g.handle(&device)}
        });
        g.rig.push(device);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.iter().any(|a| g.ordered_source(a) == Some(identity)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        // A recorded answer does not itself authorize an ordering.
        assert!(candidates(&game, &extra).is_empty());
        let first = only(
            &game,
            &json!({
                "kind":"select","actor":"runner","purpose":"order","targets":[extra["source"]]
            }),
        );
        game.menu = game.game.apply_and_offer(first).unwrap();
        assert!(candidates(&game, &decline).is_empty());
        let yes = only(&game, &extra);
        game.menu = game.game.apply_and_offer(yes).unwrap();
        assert!(candidates(&game, &extra).is_empty());
        let no = only(&game, &decline);
        game.game.apply(no).unwrap();
        assert_eq!(game.game.runner.tags, 0);
        assert_eq!(game.game.run.as_ref().unwrap().breach.total, 2);
        assert_eq!(game.game.runner.identity.used, Some(game.game.serial));
    }

    #[test]
    fn a_paid_success_answer_must_name_the_pending_source_not_the_credit_account() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut device = g.runner.hand.pop().unwrap();
        device.id = id("mu_safecracker").unwrap();
        device.faceup = true;
        let source = json!({"id":device.id.name(),"uid":g.handle(&device)});
        g.rig.push(device);
        let mut account = g.runner.hand.pop().unwrap();
        account.id = id("mantle").unwrap();
        account.faceup = true;
        account.credits = 1;
        let bank = account.uid;
        let wrong = json!({"id":account.id.name(),"uid":g.handle(&account)});
        g.rig.push(account);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Answer(true)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":source,"answer":true
        });
        let yes = only(&game, &saved);
        assert_eq!(yes, Action::Answer(true));
        saved["answer"] = false.into();
        assert_eq!(only(&game, &saved), Action::Answer(false));
        saved["source"]["uid"] = "other-copy".into();
        assert!(candidates(&game, &saved).is_empty());
        saved["source"] = wrong;
        assert!(candidates(&game, &saved).is_empty());
        let pool = game.game.runner.credits;
        game.game.apply(yes).unwrap();
        assert_eq!(game.game.piece(bank).unwrap().credits, 0);
        assert_eq!(game.game.runner.credits, pool);
        assert_eq!(game.game.run.as_ref().unwrap().breach.total, 2);
    }

    #[test]
    fn a_numbered_access_spends_the_recorded_counter_on_the_pending_source() {
        for (print, held, limit, confirm) in [
            ("the_twinning", 1, 1, false),
            ("the_twinning", 3, 2, false),
            ("nyashia", 2, 1, true),
            ("wake_implant_v2a_jrj", 1, 1, true),
            ("wake_implant_v2a_jrj", 4, 3, false),
        ] {
            let mut game = runner_turn();
            let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
            let mut card = g.runner.hand.pop().unwrap();
            card.id = id(print).unwrap();
            card.faceup = true;
            card.power = held;
            let source = card.uid;
            g.rig.push(card);
            g.apply(Action::Run("rd".into())).unwrap();
            for _ in 0..32 {
                *menu = g.actions();
                if matches!(g.runner_pending, Some(RunnerPending::AccessPower { .. })) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            let mut saved = json!({
                "kind":"choice","actor":"runner",
                "source":{"id":print,"uid":g.uid(source)}
            });
            game.menu.reverse();
            let offers = game.observation(Side::Runner).unwrap().offers;
            assert_eq!(offers.len(), 1 + limit as usize);
            for n in 0..=limit {
                saved["amount"] = n.into();
                let selected = only(&game, &saved);
                let expected = if confirm {
                    RunnerChoice::Confirm(n == 1)
                } else {
                    RunnerChoice::Amount(n)
                };
                assert_eq!(selected, Action::Runner(expected));
                let i = game.menu.iter().position(|a| a == &selected).unwrap();
                assert_eq!(offers[i].amount, Some(i64::from(n)));
                let mut branch = game.game.clone();
                branch.apply(selected).unwrap();
                assert_eq!(branch.piece(source).unwrap().power, held - n);
                assert_eq!(branch.run.as_ref().unwrap().breach.total, 1 + n as usize);
            }
            saved["amount"] = (limit + 1).into();
            assert!(candidates(&game, &saved).is_empty());
            saved["amount"] = 1.into();
            saved["source"]["uid"] = "other-copy".into();
            assert!(candidates(&game, &saved).is_empty());
        }
    }

    #[test]
    fn trash_or_reveal_distinguishes_same_title_in_hq_and_archives() {
        let mut game = runner_turn();
        let g = &mut game.game;
        g.phase = Phase::Start;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.manual_windows = [true; 2];
        let mut asset = g.corp.hand.pop().unwrap();
        asset.id = id("cohort_guidance_program").unwrap();
        asset.rezzed = true;
        let source = json!({"id":asset.id.name(),"uid":g.handle(&asset)});
        g.server_mut("hq").unwrap().root.push(asset);
        let mut old = g.corp.deck.pop().unwrap();
        old.faceup = false;
        old.id = id("ice_wall").unwrap();
        let archive = old.uid;
        g.corp.discard.push(old);
        g.corp.hand[0].id = id("ice_wall").unwrap();
        let hand = g.corp.hand[0].uid;
        g.apply(Action::Continue).unwrap();
        game.menu = g.apply_and_offer(Action::Continue).unwrap();
        let pick = |uid| {
            json!({
                "kind":"select","actor":"corp","purpose":"trash","source":source,
                "targets":[{"id":"ice_wall","uid":game.game.uid(uid)}]
            })
        };
        let trash = only(&game, &pick(hand));
        let reveal = only(&game, &pick(archive));
        let mut invalid = pick(hand);
        invalid["source"]["uid"] = "other-copy".into();
        assert!(candidates(&game, &invalid).is_empty());
        let credits = game.game.corp.credits;
        let mut alternate = game.game.clone();
        alternate.apply(trash).unwrap();
        assert_eq!(alternate.corp.credits, credits + 2);
        assert!(alternate.corp.discard.iter().any(|p| p.uid == hand));
        game.game.apply(reveal).unwrap();
        assert_eq!(game.game.corp.credits, credits);
        assert!(game.game.corp.hand.iter().any(|p| p.uid == hand));
        assert!(
            game.game
                .corp
                .discard
                .iter()
                .any(|p| p.uid == archive && p.faceup)
        );
    }

    #[test]
    fn optional_upkeep_must_be_offered_before_it_can_be_queued() {
        for (print, keep) in [("trickster_taka", false), ("fencer_fueno", true)] {
            let mut game = runner_turn();
            let g = &mut game.game;
            g.phase = Phase::End;
            g.runner.clicks = 0;
            let mut card = g.runner.hand.pop().unwrap();
            card.id = id(print).unwrap();
            card.faceup = true;
            card.credits = 3;
            let uid = card.uid;
            let saved = json!({
                "kind":"choice","actor":"runner","purpose":"optional","answer":keep,
                "source":{"id":print,"uid":g.handle(&card)}
            });
            g.rig.push(card);
            // A sibling with an identical end-window affordance but not
            // enough hosted credits has no upkeep occurrence to order.
            let mut sibling = g.runner.hand.pop().unwrap();
            sibling.id = id("mystic_maemi").unwrap();
            sibling.faceup = true;
            sibling.credits = 2;
            let other = sibling.uid;
            g.rig.push(sibling);
            g.manual_windows = [true; 2];
            game.menu = g.actions();
            assert!(candidates(&game, &saved).is_empty());
            game.game.manual_windows = [true, false];
            game.menu = game.game.actions();
            let choice = only(&game, &saved);
            let mut simultaneous = game.clone();
            simultaneous.game.piece_mut(other).unwrap().credits = 3;
            simultaneous.menu = simultaneous.game.actions();
            assert!(candidates(&simultaneous, &saved).is_empty());
            let g = &mut game.game;
            let credits = g.runner.credits;
            g.apply(choice).unwrap();
            assert_eq!(g.queued_start(), Some((uid, &Action::Answer(keep))));
            assert_eq!(g.runner.credits, credits);
            assert!(g.rig.iter().any(|p| p.uid == uid));
            g.apply(Action::Continue).unwrap();
            assert_eq!(g.runner.credits, credits - i16::from(keep));
            assert_eq!(g.rig.iter().any(|p| p.uid == uid), keep);
            assert_eq!(g.piece(other).unwrap().credits, 2);
            assert_eq!(g.runner.tags, 0);
        }
    }

    #[test]
    fn an_early_draw_answer_commits_to_one_source_without_spending_before_priority_passes() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.phase = Phase::Start;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.manual_windows = [false, true];
        let mut asset = g.corp.hand.pop().unwrap();
        asset.id = id("charlotte_cacador").unwrap();
        asset.rezzed = true;
        asset.advancement = 1;
        let source = asset.uid;
        g.server_mut("hq").unwrap().root.push(asset);
        *menu = g.actions();
        let mut saved = json!({
            "kind":"choice","actor":"corp","source":{"id":"charlotte_cacador","uid":g.uid(source)},
            "purpose":"draw","answer":true
        });
        let answer = only(&game, &saved);
        let mut later = game.clone();
        later.game.apply(Action::Continue).unwrap();
        later.menu = later.game.apply_and_offer(Action::Continue).unwrap();
        let direct = only(&later, &saved);
        assert!(!later.game.early_answer(&direct));
        later.game.apply(direct).unwrap();
        saved["source"]["uid"] = "other-copy".into();
        assert!(candidates(&game, &saved).is_empty());
        let g = &mut game.game;
        let credits = g.corp.credits;
        let hand = g.corp.hand.len();
        g.apply(answer).unwrap();
        assert_eq!(g.queued_start(), Some((source, &Action::Answer(true))));
        assert_eq!(g.piece(source).unwrap().advancement, 1);
        assert_eq!(g.corp.credits, credits);
        g.apply(Action::Continue).unwrap();
        assert_eq!(g.piece(source).unwrap().advancement, 0);
        assert_eq!(g.corp.credits, credits + 4);
        assert_eq!(g.corp.hand.len(), hand + 2);
        assert_eq!(later.game.corp.credits, g.corp.credits);
        assert_eq!(later.game.corp.hand.len(), g.corp.hand.len());
    }

    #[test]
    fn a_single_tag_is_a_different_answer_from_paying_to_avoid_it() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.corp.clicks = 3;
        g.corp.credits = 4;
        g.runner.credits = 8;
        g.successful_last_turn = true;
        g.corp.hand[0].id = id("public_trail").unwrap();
        let source = g.corp.hand[0].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        *menu = g.apply_and_offer(play).unwrap();
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":{"id":"public_trail","uid":g.uid(source)},
            "purpose":"mode","mode":"take-tag"
        });
        let take = only(&game, &saved);
        saved["mode"] = "pay".into();
        saved["credits"] = 8.into();
        let pay = only(&game, &saved);
        saved["credits"] = 7.into();
        assert!(candidates(&game, &saved).is_empty());
        let mut paid = game.clone();
        paid.game.apply(pay).unwrap();
        game.game.apply(take).unwrap();
        assert_eq!((game.game.runner.tags, game.game.runner.credits), (1, 8));
        assert_eq!((paid.game.runner.tags, paid.game.runner.credits), (0, 0));
    }

    #[test]
    fn raid_payouts_bind_the_chosen_reward_independently_of_menu_order() {
        use trace7_heist::Payload;

        let mut game = runner_turn();
        game.game.phase = Phase::RaidPayout;
        game.menu = game.game.actions();
        game.menu.reverse();
        for (mode, payload) in [("sell", Payload::Sell), ("publish", Payload::Publish)] {
            let saved = json!({"actor":"runner","kind":"choice","mode":mode});
            assert_eq!(only(&game, &saved), Action::RaidPayout(payload));
        }
        let stale = json!({"actor":"runner","kind":"choice","mode":"other"});
        assert!(candidates(&game, &stale).is_empty());
    }

    #[test]
    fn repeating_an_encounter_preserves_the_agenda_and_payment_method() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut agenda = g.corp.deck.pop().unwrap();
        agenda.id = id("sisyphus_protocol").unwrap();
        agenda.faceup = true;
        let source = g.handle(&agenda);
        g.corp.scored.push(agenda);
        let mut ice = g.corp.deck.pop().unwrap();
        ice.id = id("neural_katana").unwrap();
        ice.rezzed = true;
        g.server_mut("rd").unwrap().ice.push(ice);
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if !menu.contains(&Action::Continue) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        for (mode, cost) in [
            ("decline", CorpChoice::Decline),
            ("pay", CorpChoice::Pay(1)),
            ("trash", CorpChoice::TrashFromHand),
        ] {
            let saved = json!({
                "actor":"corp","kind":"choice","purpose":"mode","mode":mode,
                "source":{"id":"sisyphus_protocol","uid":source}
            });
            assert_eq!(only(&game, &saved), Action::CorpChoice(cost));
        }
    }

    #[test]
    fn the_jack_out_answer_binds_to_the_ice_that_would_deal_damage() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let [source, other] = ["hq", "rd"].map(|site| {
            let mut ice = g.corp.deck.pop().unwrap();
            ice.id = id("lionsmane").unwrap();
            ice.rezzed = true;
            let handle = g.handle(&ice);
            g.server_mut(site).unwrap().ice.push(ice);
            handle
        });
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Answer(true)) {
                break;
            }
            let pay = Action::Encounter(RunChoice::Pay(3));
            g.apply(if menu.contains(&pay) {
                pay
            } else {
                Action::Continue
            })
            .unwrap();
        }
        let mut saved = json!({
            "kind":"choice","actor":"runner","purpose":"jackOut","answer":true,
            "source":{"id":"lionsmane","uid":source}
        });
        let leave = only(&game, &saved);
        assert_eq!(leave, Action::Answer(true));
        saved["source"]["uid"] = other.into();
        assert!(candidates(&game, &saved).is_empty());
        let grip = game.game.runner.hand.len();
        game.game.apply(leave).unwrap();
        assert!(game.game.run.is_none());
        assert_eq!(game.game.runner.hand.len(), grip);
    }

    #[test]
    fn continuing_through_ice_pays_the_chosen_cost_on_the_encountered_copy() {
        for (ice, mode, tags, lost) in [
            ("funhouse", "take-tag", 1, 0),
            ("semak_samun", "damage", 0, 3),
        ] {
            let mut game = runner_turn();
            let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
            let mut wall = g.corp.hand.pop().unwrap();
            wall.id = id(ice).unwrap();
            wall.rezzed = true;
            wall.faceup = true;
            let source = g.handle(&wall);
            g.server_mut("hq").unwrap().ice.push(wall);
            let mut other = g.corp.hand.pop().unwrap();
            other.id = id(ice).unwrap();
            other.rezzed = true;
            other.faceup = true;
            let wrong = g.handle(&other);
            g.server_mut("rd").unwrap().ice.push(other);
            let hand = g.runner.hand.len();
            g.apply(Action::Run("hq".into())).unwrap();
            for _ in 0..32 {
                *menu = g.actions();
                if menu.contains(&Action::Encounter(RunChoice::EndRun)) {
                    break;
                }
                g.apply(Action::Continue).unwrap();
            }
            let mut saved = json!({
                "kind":"choice","actor":"runner","purpose":"mode","mode":mode,
                "source":{"id":ice,"uid":source}
            });
            let cost = only(&game, &saved);
            saved["mode"] = "end".into();
            assert_eq!(only(&game, &saved), Action::Encounter(RunChoice::EndRun));
            saved["source"]["uid"] = wrong.into();
            assert!(candidates(&game, &saved).is_empty());
            game.game.apply(cost).unwrap();
            assert_eq!(game.game.runner.tags, tags);
            assert_eq!(game.game.runner.hand.len(), hand - lost);
        }
    }

    #[test]
    fn paying_an_encounter_cost_requires_the_recorded_effect_and_live_eligibility() {
        use cards::ice::Alternative;
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut ice = g.corp.hand.pop().unwrap();
        ice.id = id("cloud_eater").unwrap();
        ice.rezzed = true;
        let source = ice.uid;
        g.server_mut("hq").unwrap().ice.push(ice);
        g.ask(
            Side::Runner,
            Side::Corp,
            source,
            cards::Effect::EncounterOffer,
        )
        .unwrap();
        *menu = g.actions();
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":{"id":"cloud_eater","uid":g.uid(source)},
            "purpose":"mode"
        });
        for (mode, expected) in [
            ("trash", Alternative::CorpTrashesInstalled),
            ("tags", Alternative::PayTags(2)),
            ("net", Alternative::PayNet(3)),
        ] {
            saved["mode"] = mode.into();
            assert_eq!(
                only(&game, &saved),
                Action::Encounter(RunChoice::Alternative(expected))
            );
        }
        game.game.runner.hand.truncate(2);
        game.menu = game.game.actions();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn selecting_one_trigger_preserves_the_next_question_before_the_other_install_effect() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut hardware = g.runner.hand.pop().unwrap();
        hardware.id = id("lilypad").unwrap();
        hardware.faceup = true;
        let source = hardware.uid;
        g.rig.push(hardware);
        g.runner.hand[0].id = id("read_write_share").unwrap();
        let incoming = g.runner.hand[0].uid;
        *menu = g
            .apply_and_offer(Action::Install {
                uid: incoming,
                server: None,
                cost: 0,
            })
            .unwrap();
        let copy = json!({"id":"lilypad","uid":g.uid(source)});
        let selected = only(
            &game,
            &json!({
                "kind":"select","actor":"runner","purpose":"order","targets":[copy]
            }),
        );
        assert_eq!(game.game.ordered_source(&selected), Some(source));
        game.menu = game.game.apply_and_offer(selected).unwrap();
        let draw = only(
            &game,
            &json!({
                "kind":"choice","actor":"runner","answer":true,"source":copy
            }),
        );
        let count = game.game.runner.hand.len();
        game.game.apply(draw).unwrap();
        assert_eq!(game.game.runner.hand.len(), count + 1);
        assert!(matches!(
            game.game.runner_pending,
            Some(RunnerPending::SelectForStorage {source, ..}) if source == incoming
        ));
    }

    #[test]
    fn a_heap_pick_and_its_decline_bind_the_same_active_resource() {
        for remove in [false, true] {
            let mut game = runner_turn();
            let g = &mut game.game;
            let mut resource = g.runner.hand.pop().unwrap();
            resource.id = id("bloo_moose").unwrap();
            resource.faceup = true;
            let host = resource.uid;
            let source = json!({"id":resource.id.name(),"uid":g.handle(&resource)});
            g.rig.push(resource);
            let mut card = g.runner.hand.pop().unwrap();
            card.faceup = true;
            let target = json!({"id":card.id.name(),"uid":g.handle(&card)});
            let lost = card.uid;
            g.runner.discard.push(card);
            g.phase = Phase::Runner;
            g.runner_pending = Some(RunnerPending::RemoveFromHeap {
                source: host,
                credits: 2,
            });
            game.menu = g.actions();
            assert!(game.observation(Side::Runner).unwrap().focus.is_none());
            let mut saved = if remove {
                json!({"kind":"select","actor":"runner","source":source,"targets":[target]})
            } else {
                json!({"kind":"choice","actor":"runner","source":source,"mode":"decline"})
            };
            let action = only(&game, &saved);
            saved["source"]["uid"] = target["uid"].clone();
            assert!(candidates(&game, &saved).is_empty());
            let before = game.game.runner.credits;
            game.game.apply(action).unwrap();
            assert_eq!(
                game.game.runner.removed.iter().any(|p| p.uid == lost),
                remove
            );
            assert_eq!(
                game.game.runner.credits - before,
                if remove { 2 } else { 0 }
            );
        }
    }

    #[test]
    fn a_private_grip_selection_checks_the_storage_host_and_target_independently() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let program = id("read_write_share").unwrap();
        g.runner.hand[0].id = program;
        g.runner.hand[1].id = program;
        let first = g.runner.hand[0].uid;
        let other = g.runner.hand[1].uid;
        let target = g.runner.hand[2].uid;
        let card = g.runner.hand[2].id;
        *menu = g
            .apply_and_offer(Action::Install {
                uid: first,
                cost: 0,
                server: None,
            })
            .unwrap();
        let mut saved = json!({
            "kind":"select","actor":"runner","purpose":"host",
            "source":{"id":program.name(), "uid":g.uid(first)},
            "targets":[{"id":card.name(), "uid":g.uid(target)}]
        });
        let selected = only(&game, &saved);
        saved["source"]["uid"] = game.game.uid(other).into();
        assert!(candidates(&game, &saved).is_empty());
        game.game.apply(selected).unwrap();
        assert!(
            game.game
                .hosted
                .iter()
                .any(|p| p.uid == target && p.host == Some(first))
        );
    }

    #[test]
    fn declining_a_private_stack_pick_does_not_bottom_either_card() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.runner.hand[0].id = id("blueberry_diesel").unwrap();
        let source = g.runner.hand[0].uid;
        let top = g.runner.deck[0].uid;
        let second = g.runner.deck[1].uid;
        *menu = g
            .apply_and_offer(Action::Play {
                uid: source,
                cost: 0,
            })
            .unwrap();
        let saved = json!({
            "kind":"choice","actor":"runner","purpose":"discard","mode":"decline",
            "source":{"id":"blueberry_diesel","uid":g.uid(source)}
        });
        let decline = only(&game, &saved);
        game.game.apply(decline).unwrap();
        for uid in [top, second] {
            assert!(game.game.runner.hand.iter().any(|p| p.uid == uid));
        }
    }

    #[test]
    fn a_private_reveal_refers_to_the_offered_top_card_instead_of_the_trigger() {
        let mut game = runner_turn();
        let g = &mut game.game;
        g.runner.identity.id = id("muslihat_multifarious_marketeer").unwrap();
        let event = id("pinhole_threading").unwrap();
        g.runner.deck[0].id = event;
        g.runner.deck[1].id = event;
        let top = g.runner.deck[0].uid;
        g.ask(
            Side::Runner,
            Side::Runner,
            g.runner.identity.uid,
            cards::Effect::OfferTopToGrip(top),
        )
        .unwrap();
        game.menu = g.actions();
        let mut saved = json!({
            "kind":"choice", "actor":"runner",
            "source":{"id":"pinhole_threading"}, "answer":true
        });
        let yes = only(&game, &saved);
        assert_eq!(yes, Action::Answer(true));
        saved["source"]["uid"] = game.game.uid(top).into();
        assert!(candidates(&game, &saved).is_empty());
        saved["source"] = json!({"id":"muslihat_multifarious_marketeer"});
        assert!(candidates(&game, &saved).is_empty());
        saved["source"] = json!({"id":"pinhole_threading"});
        game.game.runner.deck.swap(0, 1);
        assert!(candidates(&game, &saved).is_empty());
        game.game.runner.deck.swap(0, 1);
        game.game.apply(yes).unwrap();
        assert!(game.game.runner.hand.iter().any(|p| p.uid == top));
    }

    #[test]
    fn a_revealed_install_answer_binds_the_original_top_copy_before_payment() {
        let mut game = runner_turn();
        let g = &mut game.game;
        g.phase = Phase::Response;
        let mut tool = g.runner.hand.pop().unwrap();
        tool.id = id("prognostic_q_loop").unwrap();
        tool.faceup = true;
        let uid = tool.uid;
        g.rig.push(tool);
        g.runner.deck[0].id = id("corroder").unwrap();
        g.runner.deck[1].id = g.runner.deck[0].id;
        let top = g.runner.deck[0].uid;
        game.menu = g
            .apply_and_offer(Action::Ability { uid, index: 0 })
            .unwrap();
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":{"id":"corroder"},"answer":false
        });
        assert_eq!(only(&game, &saved), Action::Answer(false));
        saved["answer"] = true.into();
        let install = only(&game, &saved);
        game.game.runner.deck.swap(0, 1);
        assert!(candidates(&game, &saved).is_empty());
        game.game.runner.deck.swap(0, 1);
        saved["source"] = json!({"id":"prognostic_q_loop"});
        assert!(candidates(&game, &saved).is_empty());
        game.game.apply(install).unwrap();
        assert_eq!(game.game.runner.credits, 2);
        assert!(game.game.rig.iter().any(|p| p.uid == top));
    }

    #[test]
    fn putting_a_card_on_the_bottom_can_focus_the_subject_or_the_ability_owner() {
        use cards::Effect::{OfferBottomStack, RevealAndOfferBottom};
        for (owner, effect, focus) in [
            ("paragon", OfferBottomStack, "sure_gamble"),
            ("angel_arena", RevealAndOfferBottom, "angel_arena"),
        ] {
            let mut game = runner_turn();
            let g = &mut game.game;
            let mut card = g.runner.hand.pop().unwrap();
            card.id = id(owner).unwrap();
            card.faceup = true;
            let uid = card.uid;
            g.rig.push(card);
            g.runner.deck[0].id = id("sure_gamble").unwrap();
            g.ask(Side::Runner, Side::Runner, uid, effect).unwrap();
            game.menu = g.actions();
            for source in ["sure_gamble", owner] {
                let saved = json!({
                    "kind":"choice","actor":"runner","source":{"id":source},"answer":true
                });
                assert_eq!(
                    candidates(&game, &saved).len(),
                    usize::from(source == focus)
                );
            }
        }
    }

    #[test]
    fn choosing_a_set_aside_card_preserves_the_public_handle_across_duplicate_prints() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.successful = ["hq", "rd", "archives"].map(String::from).into();
        let source = g.runner.hand[0].uid;
        g.runner.hand[0].id = id("deep_dive").unwrap();
        let print = id("hedge_fund").unwrap();
        g.corp.deck[0].id = print;
        g.corp.deck[1].id = print;
        let chosen = g.corp.deck[1].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        *menu = g.apply_and_offer(play).unwrap();
        let mut saved = json!({
            "kind":"select", "actor":"runner",
            "targets":[{"id":"hedge_fund","uid":g.uid(chosen)}]
        });
        assert_eq!(only(&game, &saved), Action::Select(chosen));
        saved["targets"][0]["uid"] = game.game.uid(source).into();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn approach_toll_clicks_cannot_be_confused_with_the_credit_payment() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut upgrade = g.corp.hand.pop().unwrap();
        upgrade.id = id("manegarm_skunkworks").unwrap();
        upgrade.rezzed = true;
        let source = g.handle(&upgrade);
        g.server_mut("hq").unwrap().root.push(upgrade);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Encounter(RunChoice::Spend(2))) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let mut saved = json!({
            "kind":"choice","actor":"runner","purpose":"mode","mode":"click","clicks":2,
            "source":{"id":"manegarm_skunkworks","uid":source}
        });
        assert_eq!(only(&game, &saved), Action::Encounter(RunChoice::Spend(2)));
        saved["mode"] = "pay".into();
        assert!(candidates(&game, &saved).is_empty());
        saved.as_object_mut().unwrap().remove("clicks");
        saved["credits"] = 5.into();
        assert_eq!(only(&game, &saved), Action::Encounter(RunChoice::Pay(5)));
        saved["source"]["uid"] = "different-upgrade".into();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn a_subtype_choice_is_distinct_from_the_following_search_confirmation() {
        let mut game = runner_turn();
        let g = &mut game.game;
        let p = &mut g.runner.hand[0];
        p.id = id("meeting_of_minds").unwrap();
        let source = p.uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        game.menu = g.apply_and_offer(play).unwrap();
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":{"id":"meeting_of_minds"}
        });
        for (value, yes) in [("connection", false), ("virtual", true)] {
            saved["mode"] = value.into();
            assert_eq!(only(&game, &saved), Action::Answer(yes));
        }
        game.menu = game.game.apply_and_offer(Action::Answer(true)).unwrap();
        assert!(candidates(&game, &saved).is_empty());
        saved.as_object_mut().unwrap().remove("mode");
        saved["answer"] = true.into();
        assert_eq!(only(&game, &saved), Action::Answer(true));
    }

    #[test]
    fn a_prediction_of_zero_never_picks_decline() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut tool = g.runner.hand.pop().unwrap();
        tool.id = id("rng_key").unwrap();
        tool.faceup = true;
        g.rig.push(tool);
        g.apply(Action::Run("rd".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Runner(RunnerChoice::Amount(0))) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let mut saved = json!({
            "kind":"choice","actor":"runner","source":{"id":"rng_key"},"amount":0
        });
        assert_eq!(only(&game, &saved), Action::Runner(RunnerChoice::Amount(0)));
        saved["amount"] = 26.into();
        assert!(candidates(&game, &saved).is_empty());
        saved.as_object_mut().unwrap().remove("amount");
        saved["mode"] = "decline".into();
        assert_eq!(only(&game, &saved), Action::Answer(false));
    }

    #[test]
    fn a_faceup_set_aside_install_preserves_the_discount_and_the_chosen_copy() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.phase = Phase::Response;
        let mut installed = g.runner.hand.pop().unwrap();
        installed.id = id("cleaver").unwrap();
        installed.faceup = true;
        g.rig.push(installed);
        let mut tool = g.runner.hand.pop().unwrap();
        tool.id = id("gachapon").unwrap();
        tool.faceup = true;
        let uid = tool.uid;
        g.rig.push(tool);
        g.runner.deck[0].id = id("afterimage").unwrap();
        g.runner.deck[1].id = id("afterimage").unwrap();
        let chosen = g.runner.deck[1].uid;
        *menu = g
            .apply_and_offer(Action::Ability { uid, index: 0 })
            .unwrap();
        let mut saved = json!({
            "actor":"runner","kind":"install","card":{"id":"afterimage","uid":g.uid(chosen)},
            "credits":2
        });
        let action = only(&game, &saved);
        assert_eq!(action, Action::Select(chosen));
        assert_eq!(game.game.program_review(&action).unwrap().incoming, chosen);
        saved["credits"] = 4.into();
        assert!(candidates(&game, &saved).is_empty());
        let credits = game.game.runner.credits;
        // The recorded move did not request the optional program review.
        // Smart can keep every installed program and pay immediately.
        game.game.apply(action).unwrap();
        assert!(game.game.rig.iter().any(|p| p.uid == chosen));
        assert_eq!(game.game.runner.credits, credits - 2);
    }

    #[test]
    fn a_charge_after_install_answers_the_resolving_event_not_the_installed_program() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.runner.hand[0].id = id("rigging_up").unwrap();
        g.runner.hand[1].id = id("hyperbaric").unwrap();
        let event = g.runner.hand[0].uid;
        let program = g.runner.hand[1].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == event))
            .unwrap();
        g.apply(play).unwrap();
        *menu = g
            .apply_and_offer(Action::Runner(RunnerChoice::Pick(program)))
            .unwrap();
        let mut saved = json!({
            "actor":"runner","kind":"choice","answer":true,
            "source":{"id":"rigging_up","uid":g.uid(event)}
        });
        assert_eq!(g.piece(program).unwrap().power, 1);
        let credits = g.runner.credits;
        for yes in [true, false] {
            saved["answer"] = yes.into();
            let action = only(&game, &saved);
            assert_eq!(action, Action::Runner(RunnerChoice::Confirm(yes)));
            let mut branch = game.clone();
            branch.game.apply(action).unwrap();
            assert_eq!(branch.game.runner.credits, credits);
            assert_eq!(
                branch.game.piece(program).unwrap().power,
                if yes { 2 } else { 1 }
            );
        }
        saved["source"]["uid"] = game.game.uid(program).into();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn a_discounted_install_keeps_its_quote_before_the_program_review() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        let mut event = g.runner.hand.pop().unwrap();
        event.id = id("bahia_bands").unwrap();
        let source = event.uid;
        g.runner.resolving.push(event);
        let mut installed = g.runner.hand.pop().unwrap();
        installed.id = id("cleaver").unwrap();
        installed.faceup = true;
        g.rig.push(installed);
        g.runner.hand[0].id = id("revolver").unwrap();
        let incoming = g.runner.hand[0].uid;
        g.phase = Phase::Runner;
        g.runner_state.offer_install_discount(1);
        g.runner_pending = Some(RunnerPending::Resource(Box::new(resource::Pending {
            source,
            question: resource::Question::Install,
        })));
        *menu = g.actions();
        let mut saved = json!({
            "actor":"runner","kind":"install","card":{"id":"revolver","uid":g.uid(incoming)},
            "credits":1
        });
        let action = only(&game, &saved);
        assert_eq!(
            action,
            Action::Runner(RunnerChoice::Resource(resource::Choice::Card(incoming)))
        );
        assert!(game.game.program_review(&action).is_some());
        assert!(install_price(&game.game, &action).is_none());
        saved["credits"] = 2.into();
        assert!(candidates(&game, &saved).is_empty());
        saved["credits"] = 0.into();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn a_stored_pump_binds_its_mode_and_price_even_below_break_strength() {
        let mut game = runner_turn();
        let g = &mut game.game;
        let mut gate = g.corp.hand.pop().unwrap();
        gate.id = id("piranhas").unwrap();
        gate.rezzed = true;
        gate.faceup = true;
        g.server_mut("hq").unwrap().ice.push(gate);
        let mut tool = g.runner.hand.pop().unwrap();
        tool.id = id("hyperbaric").unwrap();
        tool.faceup = true;
        tool.power = 1;
        let uid = tool.uid;
        let mut saved = json!({
            "kind":"ability", "actor":"runner", "mode":"pump", "credits":2,
            "source":{"id":"hyperbaric", "uid":g.handle(&tool)}
        });
        g.rig.push(tool);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..16 {
            if g.side == Side::Runner
                && g.run
                    .as_ref()
                    .is_some_and(|r| r.phase == RunWindow::EncounterIce)
            {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        assert_eq!(g.run.as_ref().unwrap().phase, RunWindow::EncounterIce);
        for power in [2, 3] {
            game.menu = game.game.actions();
            let action = only(&game, &saved);
            assert!(matches!(action, Action::Ability { uid: a, .. } if a == uid));
            saved["mode"] = "break".into();
            assert!(candidates(&game, &saved).is_empty());
            saved["mode"] = "pump".into();
            saved["credits"] = 1.into();
            assert!(candidates(&game, &saved).is_empty());
            saved["credits"] = 2.into();
            game.game.apply(action).unwrap();
            assert_eq!(game.game.piece(uid).unwrap().power, power);
            assert_eq!(game.game.runner.credits, 5 - 2 * (power - 1));
        }
    }

    #[test]
    fn bypass_costs_keep_the_recorded_mode_when_both_are_affordable() {
        let mut game = runner_turn();
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.corp.points = 4;
        let mut wall = g.corp.hand.pop().unwrap();
        wall.id = id("ice_wall").unwrap();
        wall.rezzed = true;
        wall.faceup = true;
        g.server_mut("hq").unwrap().ice.push(wall);
        let mut tool = g.runner.hand.pop().unwrap();
        tool.id = id("malandragem").unwrap();
        tool.faceup = true;
        tool.power = 2;
        let source = g.handle(&tool);
        g.rig.push(tool);
        g.apply(Action::Run("hq".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Encounter(RunChoice::BypassPower)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        for (mode, expected) in [
            ("spend", RunChoice::BypassPower),
            ("remove", RunChoice::BypassRemove),
            ("decline", RunChoice::BypassDecline),
        ] {
            let saved = json!({
                "kind":"choice","actor":"runner","purpose":"mode","mode":mode,
                "source":{"id":"malandragem", "uid":source}
            });
            assert_eq!(only(&game, &saved), Action::Encounter(expected));
        }
    }

    #[test]
    fn the_access_slot_is_bound_to_the_private_copy_even_for_duplicate_prints() {
        let mut board = json!({
            "decision": "runner",
            "corp": {"hand": [
                {"uid":"first", "id":"hedge_fund"},
                {"uid":"second", "id":"hedge_fund"}
            ]},
            "focus": {"uid":"second", "id":"hedge_fund"},
            "accessing": {"id":"hedge_fund", "from":"hq","index":1}
        });
        let image: trace7_archive::Node = serde_json::from_value(json!({
            "root": {"accessing": {"piece":"second"}},
            "pieces": {
                "first": {"id":"hedge_fund"},
                "second": {"id":"hedge_fund"}
            }
        }))
        .unwrap();
        trace7_archive::mask_central_access(&mut board, |_, _| false);
        assert!(access_alias(&board, &image, "hedge_fund", "seen-0", "second").unwrap());
        assert!(!access_alias(&board, &image, "hedge_fund", "seen-1", "second").unwrap());
        assert!(access_alias(&board, &image, "hedge_fund", "seen-0", "first").is_err());
        let snapshot = serde_json::from_value(json!({
            "root": {"accessing": {"piece":"second@1"}},
            "pieces": {
                "second": {"id":"hedge_fund"},
                "second@1": {"id":"hedge_fund","uid":"second"}
            }
        }))
        .unwrap();
        assert!(access_alias(&board, &snapshot, "hedge_fund", "seen-0", "second").is_err());
        let mut wrong = board.clone();
        wrong["focus"]["uid"] = "first".into();
        assert!(access_alias(&wrong, &image, "hedge_fund", "first", "second").is_err());
        wrong["focus"]["uid"] = "access".into();
        wrong["accessing"]["from"] = "rd".into();
        wrong["corp"]["hand"] = json!([]);
        assert!(access_alias(&wrong, &image, "hedge_fund", "access", "second").unwrap());
        wrong["focus"]["uid"] = "seen-0".into();
        assert!(access_alias(&wrong, &image, "hedge_fund", "seen-0", "second").is_err());
        board["decision"] = "corp".into();
        assert!(!access_alias(&board, &image, "hedge_fund", "seen-0", "second").unwrap());
    }

    #[test]
    fn legacy_program_search_keeps_the_zone_and_host_copy() {
        use cards::selection::ProgramArea;
        let mut game = starter("archived-search");
        let g = &mut game.game;
        g.phase = Phase::Runner;
        g.side = Side::Runner;
        g.active = Side::Runner;
        let mut host = g.runner.hand.pop().unwrap();
        host.id = id("muse").unwrap();
        host.faceup = true;
        let source = host.uid;
        let handle = g.handle(&host);
        g.rig.push(host);
        g.runner_pending = Some(RunnerPending::HostFromPile { source, area: None });
        game.menu = g.actions();
        for (mode, expected) in [
            ("deck", ProgramArea::Stack),
            ("hand", ProgramArea::Grip),
            ("discard", ProgramArea::Heap),
        ] {
            let mut saved = json!({
                "actor":"runner", "kind":"choice", "mode": mode,
                "source":{"id":"muse", "uid":handle}
            });
            let hits = candidates(&game, &saved);
            assert_eq!(hits.len(), 1);
            assert_eq!(
                game.menu[hits[0]],
                Action::Runner(RunnerChoice::Area(expected))
            );
            saved["source"]["uid"] = "another-host".into();
            assert!(candidates(&game, &saved).is_empty());
        }
    }

    #[test]
    fn an_access_picks_the_recorded_server_slot_even_when_the_observation_masks_its_handle() {
        let mut game = starter("archived-access");
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.phase = Phase::Action;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.runner.clicks = 4;
        g.runner.credits = 5;
        let mut card = g.corp.deck.pop().unwrap();
        card.id = id("pad_campaign").unwrap();
        g.servers.push(trace7_rules::Server {
            id: "remote1".into(),
            root: vec![card],
            ice: vec![],
        });
        g.apply(Action::Run("remote1".into())).unwrap();
        for _ in 0..32 {
            *menu = g.actions();
            if menu.contains(&Action::Encounter(RunChoice::Leave)) {
                break;
            }
            g.apply(Action::Continue).unwrap();
        }
        let mut saved = json!({
            "actor": "runner", "kind": "leave",
            "card": {"server":"remote1", "zone":"root", "position":1}
        });
        let hits = candidates(&game, &saved);
        assert_eq!(hits.len(), 1);
        assert_eq!(game.menu[hits[0]], Action::Encounter(RunChoice::Leave));
        saved["kind"] = "trash".into();
        saved["credits"] = 4.into();
        let hits = candidates(&game, &saved);
        assert_eq!(hits.len(), 1);
        assert_eq!(game.menu[hits[0]], Action::Encounter(RunChoice::Trash(4)));
        saved["card"]["position"] = 2.into();
        assert!(candidates(&game, &saved).is_empty());
    }

    #[test]
    fn hansei_uses_the_archived_public_purpose_and_only_discards_the_picked_copy() {
        let mut game = starter("archived-trash");
        let trace7_rules::DecisionSnapshot { game: g, menu } = game.point.fixture_mut();
        g.phase = Phase::Action;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.corp.clicks = 3;
        g.corp.credits = 5;
        g.corp.hand[0].id = id("hansei_review").unwrap();
        g.corp.hand[1].id = id("hedge_fund").unwrap();
        g.corp.hand[2].id = id("hedge_fund").unwrap();
        let source = g.corp.hand[0].uid;
        let target = g.corp.hand[2].uid;
        let other = g.corp.hand[1].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        *menu = g.apply_and_offer(play).unwrap();
        let mut pick = json!({
            "actor": "corp", "kind": "select", "purpose": "trash",
            "source": {"id": "hansei_review"},
            "targets": [{"id": "hedge_fund", "uid": g.uid(target)}]
        });
        let hits = candidates(&game, &pick);
        assert_eq!(hits.len(), 1);
        pick["purpose"] = "recycle".into();
        assert!(candidates(&game, &pick).is_empty());
        game.apply(Side::Corp, game.revision(), hits[0]).unwrap();
        assert!(game.game.corp.discard.iter().any(|p| p.uid == target));
        assert!(game.game.corp.hand.iter().any(|p| p.uid == other));
    }

    #[test]
    fn resolving_an_archived_install_binds_the_copy_server_and_paid_price() {
        let mut game = starter("archived-install");
        let g = &mut game.game;
        g.phase = Phase::Action;
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.corp.clicks = 3;
        let mut cards = g.corp.hand.split_off(2);
        for ice in &mut g.corp.hand {
            ice.id = id("whitespace").unwrap();
        }
        let mut layer = cards.pop().unwrap();
        layer.id = id("palisade").unwrap();
        g.server_mut("hq").unwrap().ice.push(layer);
        g.corp.deck.extend(cards);
        let target = g.corp.hand[1].uid;
        game.menu = g.actions();
        let mut saved = json!({
            "actor": "corp", "kind": "install", "card": {"id": "whitespace"},
            "server": "hq", "credits": 1
        });
        assert_eq!(candidates(&game, &saved).len(), 2);
        saved["card"]["uid"] = game.game.uid(target).into();
        for _ in 0..2 {
            let hits = candidates(&game, &saved);
            assert_eq!(hits.len(), 1);
            assert_eq!(
                game.menu[hits[0]],
                Action::Install {
                    uid: target,
                    server: Some("hq".into()),
                    cost: 1,
                }
            );
            game.menu.reverse();
        }
        saved["credits"] = 0.into();
        assert!(candidates(&game, &saved).is_empty());
        saved["credits"] = 1.into();
        saved["card"]["uid"] = "wrong-copy".into();
        assert!(candidates(&game, &saved).is_empty());
    }
}
