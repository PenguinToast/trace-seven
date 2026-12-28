//! Display-only reasons from the authenticated seat projection. Never infer a
//! hidden face, borrow the other seat's menu, or turn a hint into an offer.
//! An absent offer alone does not establish which requirement failed.
use super::language::{amount, credits, msg};
use serde_json::{Map, Value, json};
use trace7_live::manual::cards::{Condition, Cost, Modifier, definition};
use trace7_live::manual::{Game, Kind, PrintId, funding, id, view};

mod abilities;
mod breakers;
#[cfg(test)]
mod tests;

fn rows(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn printed(piece: &Value) -> Option<(&str, PrintId)> {
    Some((piece["uid"].as_str()?, id(piece["id"].as_str()?).ok()?))
}

fn named_reason(print: PrintId, key: &str) -> Value {
    json!({"key":"@join","args":{"0":view::printed_title(print),"1":msg(key),"separator":"\n"}})
}

fn clicks(n: u64) -> Value {
    amount("{0}[click]", n)
}

fn click_price(count: u64, cost: Value) -> Value {
    json!({"key":"@join","args":{"0":clicks(count),"1":cost,"separator":" + "}})
}

fn short(required: Value, available: Value) -> Value {
    json!({"key":"Requires {0}. You have {1} available.","args":{"0":required,"1":available}})
}

// engine/actionTerms.ts. Unknown or dynamic prices are omitted rather than
// substituting a printed cost that discounts or other sources could change.
fn basic(effect: &str, count: u64, price: Option<u64>) -> Value {
    let mut terms = json!({"effect":msg(effect)});
    match (count, price) {
        (0, Some(n)) => terms["cost"] = credits(n),
        (0, None) => {}
        (_, Some(n)) => terms["cost"] = click_price(count, credits(n)),
        (_, None) => terms["cost"] = clicks(count),
    }
    terms
}

// Use only localized messages that exist for the applicable threshold.
fn requirement(c: Condition) -> Option<Value> {
    Some(match c {
        Condition::StoleThisTurn => msg("Play only if you stole an agenda this turn."),
        Condition::ScoredThisTurn => msg("Score an agenda this turn first."),
        Condition::CardInRd => msg("No eligible card"),
        Condition::ScoredOlderAgenda => {
            msg("Play only if you scored an agenda this turn that you did not install this turn.")
        }
        Condition::NoScoreLastTurn => msg("Corp scored last turn"),
        Condition::InstalledSubtype(_, reason) => msg(reason),
        Condition::FacedownAgenda => msg("No eligible card"),
        Condition::NoLockdown => msg("A lockdown is already active."),
        Condition::CanForfeit | Condition::CanForfeitOrReplace => msg("Forfeit an agenda"),
        Condition::RezzedIce => msg("No eligible ice"),
        Condition::ResourceInstalledLastTurn => {
            msg("The Runner must have installed a resource last turn.")
        }
        Condition::AccessedLastTurn => msg("Requires an access last turn."),
        Condition::FirstAction => {
            msg("Play only if you have not finished an action yet this turn.")
        }
        Condition::EachCentral => {
            json!({"key":"@join","args":{"0":msg("Successful run"),"1":msg("HQ"),"2":msg("R&D"),"3":msg("Archives"),"separator":" · "}})
        }
        Condition::AllCentrals => {
            msg("Requires a successful run on each central server this turn.")
        }
        Condition::StoleLastTurn(reason) => msg(reason),
        Condition::OtherCardInHq => msg("Not enough cards in HQ."),
        Condition::OtherCardsInHq(_, reason) => msg(reason),
        Condition::AfterFirstTurn => msg("Prevented this turn."),
        Condition::NoSuccessLastTurn => msg("Runner made a successful run last turn."),
        Condition::OtherCardsInGrip(_, reason) => msg(reason),
        Condition::TrashInstalledCards(n) => amount("Trash {0} installed cards", n.into()),
        Condition::TrashInstalled(_, reason) => msg(reason),
        Condition::ProgramGainedVirus => msg("No eligible program"),
        Condition::DamageCostAllowed => msg("Ability blocked"),
        Condition::SuccessfulRun => msg("Successful run"),
        Condition::SuccessfulHq => msg("Requires a successful run on HQ this turn."),
        Condition::InstalledKind(kind) => msg(if kind.name() == "program" {
            "Requires an installed program."
        } else {
            "Requires an installed resource."
        }),
        Condition::HardwareOrProgramInstalled => {
            msg("Requires an installed program or piece of hardware.")
        }
        Condition::SuccessfulLastTurn => {
            msg("Play only if the Runner made a successful run during their last turn.")
        }
        Condition::RunnerTagged => msg("The Runner must be tagged."),
        Condition::RunnerUntagged => msg("The Runner must be untagged."),
        Condition::AnyCentral(reason) => msg(reason),
        Condition::BadPublicity => amount("{0} bad publicity", 1),
        Condition::CreditsBelow(10) => msg("Requires fewer than 10 credits."),
        Condition::CreditsBelow(_) => return None,
        Condition::RunnerScored => msg("No eligible card"),
        Condition::RunnerHadTurn(reason)
        | Condition::NoSuccessfulHqLastTurn(reason)
        | Condition::RunnerCreditsAtLeast(_, reason)
        | Condition::RunnerCreditsBelow(_, reason) => msg(reason),
        Condition::RemovableTag => msg("Remove 1 tag"),
        Condition::TrashedCorpLastTurn => {
            msg("The Runner must have trashed a Corp card last turn.")
        }
        Condition::TargetAvailable => msg("No eligible card"),
        Condition::TrashedDuringAccessLastTurn => msg("Requires an access trash last turn."),
        Condition::RanLastTurn(reason)
        | Condition::MinimumTags(_, reason)
        | Condition::MinimumLink(_, reason) => msg(reason),
        Condition::UnsuccessfulLastTurn => msg("Requires an unsuccessful run last turn."),
        Condition::InterferenceLastTurn => {
            msg("Play only if the Runner stole or trashed a Corp card during their last turn.")
        }
        Condition::Threat(n) => amount("Requires Threat {0}.", n.into()),
        Condition::RunnerPoints(3) => msg("The Runner needs at least 3 agenda points."),
        Condition::RunnerPoints(_) => return None,
    })
}

struct Seat<'a> {
    encountered_ice: Option<&'a Value>,
    view: &'a Value,
    player: &'a Value,
    phase: &'a str,
    priority: bool,
    action: bool,
    game: &'a Game,
    hints: Map<String, Value>,
}

impl<'a> Seat<'a> {
    /// During a combined action window the responding seat can act via
    /// its own live response menu. Preparation quotes belong to a later window.
    fn menu(&self) -> &'a [Value] {
        self.view["responses"]
            .as_array()
            .map_or_else(|| rows(&self.view["actions"]), Vec::as_slice)
    }

    fn paid_window(&self) -> Option<&str> {
        if self.view["responses"].is_array() || (self.priority && self.game.combined()) {
            Some("response")
        } else if !self.priority && self.phase == "action" {
            None
        } else {
            self.view["window"].as_str()
        }
    }

    /// A printed activation checks timing before targets and affordability.
    /// Basic encounter actions have their own timing restrictions.
    fn closed_ability(&self) -> Option<Value> {
        self.paid_window()
            .is_none()
            .then(|| msg("Requires priority in a paid ability window."))
    }

    fn offered(&self, slot: &str, kinds: &[&str]) -> bool {
        self.menu()
            .iter()
            .any(|a| a["card"] == slot && a["kind"].as_str().is_some_and(|k| kinds.contains(&k)))
    }

    fn runner_card(&mut self, slot: &str, p: &Value, print: PrintId, host: Option<&Value>) {
        self.abilities(slot, p, print, host);
        self.breaker(slot, p, print);
        // The two builders can each contribute part of one printed group.
        // Preserve the declared positions even when a mode is legal and
        // therefore absent here. Basic actions follow the printed group.
        if let Some(hints) = self.hints.get_mut(slot).and_then(Value::as_array_mut)
            && hints.len() > 1
            && hints.iter().any(|row| row["abilityOrder"].is_number())
        {
            hints.sort_by_key(|row| row["abilityOrder"].as_u64().unwrap_or(u64::MAX));
        }
    }

    fn add(&mut self, slot: &str, kind: &str, terms: Value, reason: Value) -> &mut Value {
        let mut row = Value::Object(Map::from_iter([
            ("terms".into(), terms),
            ("reason".into(), reason),
        ]));
        if !kind.is_empty() {
            row["kind"] = kind.into();
        }
        let hints = self
            .hints
            .entry(slot)
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .unwrap();
        hints.push(row);
        hints.last_mut().unwrap()
    }

    fn click_reason(&self, price: Option<u64>, count: u64) -> Option<Value> {
        if !self.action {
            return Some(msg("Only as an action on your turn."));
        }
        if let Some(available) = self.player["clicks"].as_u64()
            && count > available
        {
            return Some(short(clicks(count), clicks(available)));
        }
        self.pool_reason(price?)
    }

    fn pool_reason(&self, cost: u64) -> Option<Value> {
        let available = self.player["credits"].as_u64()?;
        (cost > available).then(|| short(credits(cost), credits(available)))
    }

    fn hand_price(&self, print: PrintId) -> Option<u64> {
        let c = print.card();
        if c.kind == Kind::Ice {
            return None;
        }
        if c.side.is_corp() && c.kind != Kind::Operation {
            return Some(0);
        }
        if !c.side.is_corp() {
            return u64::try_from(self.game.runner_hand_cost(print)).ok();
        }
        c.cost?;
        u64::try_from(self.game.operation_cost(print)).ok()
    }

    fn hand(&mut self, piece: &Value, side: &str) {
        let Some((slot, print)) = printed(piece) else {
            return;
        };
        let c = print.card();
        if c.side.name() != side || c.kind == Kind::Identity {
            return;
        }
        let Some(rule) = definition(print) else {
            return;
        };
        for a in rule.abilities {
            if let Cost::Expend { clicks, credits } = a.cost
                && !self.offered(slot, &["expend"])
                && let Some(reason) = self.click_reason(credits.try_into().ok(), clicks.into())
            {
                let terms = view::ability_terms(
                    a,
                    print,
                    trace7_live::manual::cards::ability::Counters {
                        installed_hq: self.game.installed_hq,
                        ..Default::default()
                    },
                );
                self.add(slot, "expend", terms, reason);
            }
        }
        if self.offered(slot, &["play", "install", "select"]) {
            return;
        }
        let play = matches!(c.kind, Kind::Event | Kind::Operation);
        let placements = (!c.side.is_corp() && !play)
            .then(|| {
                self.game
                    .runner
                    .hand
                    .iter()
                    .find(|p| p.id == print && self.game.handle(p) == slot)
                    .map(|p| self.game.hand_destinations(p))
            })
            .flatten();
        let variable = placements.as_ref().is_some_and(|d| d.minimum != d.unhosted);
        let price = placements
            .and_then(|d| u64::try_from(d.minimum).ok())
            .or_else(|| self.hand_price(print));
        let count = u64::from(self.game.play_clicks(print));
        let reason = if let Some(reason) = self.click_reason(None, count) {
            Some(reason)
        } else if let Some(condition) = self.game.unmet_requirement(rule) {
            requirement(condition)
        } else if rule.modifiers.contains(&Modifier::HostIce)
            && self.game.ice_hosts_for(print).next().is_none()
        {
            Some(msg("No eligible ice"))
        } else if rule.modifiers.contains(&Modifier::AttachToBreaker)
            && !self.game.has_attachment_target()
        {
            Some(msg("No eligible installed card"))
        } else if c.memory.is_some_and(|m| {
            self.player["maxMemory"]
                .as_i64()
                .is_some_and(|max| i64::from(m) > max)
        }) {
            Some(msg("Exceeds your memory limit."))
        } else {
            self.click_reason(price, count)
        };
        if let Some(reason) = reason {
            let (kind, effect) = if play {
                ("play", "Play")
            } else {
                ("install", "Install")
            };
            let mut terms = basic(effect, count, if variable { None } else { price });
            if variable {
                terms["detail"] = msg("Choose where to install");
            }
            if play && rule.variable_play_cost() {
                terms["cost"] = click_price(count, json!({"key":"{0}₡","args":{"0":"X"}}));
            }
            self.add(slot, kind, terms, reason);
        }
    }

    fn archives(&mut self, piece: &Value) {
        let Some((slot, print)) = printed(piece) else {
            return;
        };
        let Some(rule) = definition(print) else {
            return;
        };
        let Some(terms) = rule.archive_play else {
            return;
        };
        if self.offered(slot, &["select", "play"]) {
            return;
        }
        let cost = self.game.operation_cost(print);
        let count = u64::from(self.game.play_clicks(print));
        let reason = self
            .click_reason(None, count)
            .or_else(|| self.game.unmet_requirement(rule).and_then(requirement))
            .or_else(|| self.click_reason(cost.try_into().ok(), count));
        if let Some(reason) = reason {
            self.add(slot, "play", view::archive_terms(terms, cost), reason);
        }
    }

    fn score(&mut self, slot: &str, piece: &Value) {
        if self.offered(slot, &["score"]) {
            return;
        }
        let needed = piece["advancement"].as_u64();
        let placed = piece["counters"]["advancement"].as_u64().unwrap_or(0);
        let reason = if self.view["active"] != "corp"
            || !matches!(
                self.paid_window().unwrap_or(self.phase),
                "start-window" | "response"
            ) {
            msg("Requires a scoring window.")
        } else if let Some(lock) = self
            .game
            .installed()
            .find(|p| self.game.handle(p) == slot)
            .and_then(|p| self.game.scoring_lock(p.uid))
        {
            lock.declaration.map_or_else(
                || msg("Prevented this turn."),
                |source| named_reason(source.print, view::score_lock_key(lock)),
            )
        } else if let Some((_, print)) = printed(piece)
            && definition(print)
                .is_some_and(|d| d.modifiers.contains(&Modifier::CannotScoreOnInstallTurn))
            && self.game.installed().any(|q| {
                q.id == print && q.installed == self.game.serial && self.game.handle(q) == slot
            })
        {
            msg("Installed this turn.")
        } else if let Some(reason) = self
            .game
            .installed()
            .find(|p| self.game.handle(p) == slot)
            .and_then(|p| self.game.score_restriction(p))
        {
            msg(reason)
        } else if let Some(n) = needed.filter(|&n| n > placed) {
            // The board carries the *effective* advancement requirement.
            let key = if n == 1 {
                "{n} advancement counter"
            } else {
                "{n} advancement counters"
            };
            json!({"key":"Requires {0} on this card.","args":{"0":{"key":key,"args":{"n":n}}}})
        } else if !self.priority {
            msg("Requires priority in a paid ability window.")
        } else {
            return;
        };
        self.add(slot, "score", basic("Score", 0, None), reason);
    }

    fn rez(&mut self, slot: &str, id: PrintId, server: &Value, index: usize) {
        if self.offered(slot, &["rez", "select"]) {
            return;
        }
        let print = id.card();
        let ice = print.kind == Kind::Ice;
        let run = &self.view["run"];
        let attacked = run["server"] == server["id"];
        let approach = self.phase == "approach-ice" && attacked && run["position"] == index + 1;
        let target = server["id"]
            .as_str()
            .and_then(|id| self.game.server(id))
            .and_then(|site| if ice { &site.ice } else { &site.root }.get(index))
            .filter(|p| p.id == id);
        let Some(target) = target else { return };
        let quote = self.game.rez_quote(target);
        let price = quote.as_ref().map(|q| q.paid);
        let minimum = price.map(|n| self.game.rez_minimum_for(target, n));
        let reason = if ice && !approach {
            msg("Only when the Runner approaches this ice.")
        } else if !matches!(
            self.paid_window().unwrap_or(self.phase),
            "response"
                | "start-window"
                | "end-window"
                | "initiation"
                | "inward"
                | "approach-ice"
                | "approach-server"
        ) {
            msg("Requires a rez window.")
        } else if let Some(Err(reason)) = minimum {
            msg(reason)
        } else if let Some(Ok(n)) = minimum
            && let Some(quote) = &quote
            && let Some(reason) = view::rez_shortfall(self.game, target, quote, n)
        {
            reason
        } else if !self.priority {
            msg("Requires priority in a paid ability window.")
        } else {
            return;
        };
        self.add(
            slot,
            "rez",
            basic("Rez", 0, price.map(|n| n as u64)),
            reason,
        );
    }

    fn installed(&mut self, server: &Value, index: usize, piece: &Value) {
        let Some((slot, print)) = printed(piece) else {
            return;
        };
        let Some(rule) = definition(print) else {
            return;
        };
        let c = print.card();
        if c.kind == Kind::Agenda {
            self.score(slot, piece);
        } else if piece["facedown"] == true
            && matches!(c.kind, Kind::Ice | Kind::Asset | Kind::Upgrade)
        {
            self.rez(slot, print, server, index);
        }
        if (c.kind == Kind::Agenda || rule.advanceable(piece["facedown"] != true))
            && !self.offered(slot, &["advance"])
            && let Some(target) = server["id"]
                .as_str()
                .and_then(|s| self.game.server(s))
                .and_then(|s| if c.kind == Kind::Ice { &s.ice } else { &s.root }.get(index))
                .filter(|p| p.id == print && self.game.can_advance_now(p))
            && let Some(reason) =
                self.click_reason((self.game.advance_funds(target.uid) < 1).then_some(1), 1)
        {
            self.add(slot, "advance", basic("Advance", 1, Some(1)), reason);
        }
        // A scored agenda has active text. The installed copy is a score target.
        if c.kind != Kind::Agenda {
            self.abilities(slot, piece, print, None);
        }
    }

    fn trash_resources(&mut self) {
        if !self.action || self.view["runner"]["tags"].as_u64().unwrap_or(0) == 0 {
            return;
        }
        for piece in rows(&self.view["rig"]) {
            if let Some((slot, print)) = printed(piece)
                && print.card().kind == Kind::Resource
                && !self.offered(slot, &["trash-resource"])
                && let Some(source) = self
                    .game
                    .rig
                    .iter()
                    .find(|p| p.faceup && p.id == print && self.game.handle(p) == slot)
                && self.game.resource_trashable(source)
            {
                let quote = self
                    .game
                    .action_terms(&trace7_live::manual::Action::trash(source.uid));
                let Some(price) = quote.credits.and_then(|n| u64::try_from(n).ok()) else {
                    continue;
                };
                let hq = quote.trash_from_hq().unwrap_or_default();
                let Some(reason) = self.click_reason(Some(price), 1).or_else(|| {
                    if self.game.corp.hand.len() >= hq {
                        return None;
                    }
                    let reason = msg("Not enough cards in HQ.");
                    quote
                        .hq_cost
                        .as_deref()
                        .and_then(|cost| {
                            view::hq_explanation(cost, source.uid, Some(reason.clone()))
                        })
                        .or(Some(reason))
                }) else {
                    continue;
                };
                let mut cost = json!({"key":"{first} + {second}","args":{"first":clicks(1),"second":credits(price)}});
                if hq > 0 {
                    cost = json!({"key":"{first} + {second}", "args":{"first":{"key":"Trash {0} from HQ","args":{"0":hq}},"second":cost}});
                }
                self.add(
                    slot,
                    "trash-resource",
                    json!({"effect":msg("Trash"),"cost":cost}),
                    reason.clone(),
                );
            }
        }
    }

    // Match the disclosed copy before requesting its purpose-specific quote.
    // A stale or opaque handle cannot authorize a lookup by print alone.
    fn ability_credits(&self, piece: &Value) -> Option<u64> {
        let (slot, print) = printed(piece)?;
        let source = self
            .game
            .rig
            .iter()
            .find(|p| p.faceup && p.id == print && self.game.handle(p) == slot)?;
        u64::try_from(funding::ability(self.game, source.uid)).ok()
    }

    fn access(&mut self) {
        let access = &self.view["accessing"];
        let Some((slot, print)) = printed(&self.view["focus"]) else {
            return;
        };
        if !self.priority
            || self.phase != "access"
            || access["id"] != print.name()
            || !access["from"].is_string()
        {
            return;
        }
        if print.card().kind == Kind::Agenda {
            if let Some(q) = self.game.steal_shortfall(print)
                && let Some(reason) = self.view.get("pickHintMessage")
            {
                let mut terms = basic("Steal", 0, (q.fee > 0).then_some(q.fee as u64));
                if let Some(cost) = view::cost_message(&q) {
                    terms["cost"] = cost;
                }
                self.hints.insert(
                    slot.into(),
                    json!([{"access":"steal","terms":terms,"reason":reason}]),
                );
            }
            return;
        }
        if access["from"] == "archives"
            || rows(&self.view["actions"])
                .iter()
                .any(|a| a["access"] == "trash" && a.get("accessSource").is_none())
        {
            return;
        }
        if let Some((cost, reason)) = view::trash_shortfall(self.game, print) {
            let mut terms = basic("Trash", 0, None);
            terms["cost"] = cost;
            self.hints.insert(
                slot.into(),
                json!([{"access":"trash","terms":terms,"reason":reason}]),
            );
        }
    }
}

pub(super) fn explain(view: &Value, game: &Game) -> Option<Value> {
    let side = view["side"].as_str()?;
    let phase = view["phase"].as_str()?;
    if !matches!(side, "runner" | "corp")
        || matches!(phase, "mulligan" | "finished")
        || !view["winner"].is_null()
        || view["active"] != game.active.name()
        || view["turn"] != game.turn
    {
        return None;
    }
    let priority = view["decision"] == side;
    let player = &view[side];
    let mut seat = Seat {
        encountered_ice: super::board::encountered_ice(view).filter(|ice| ice["rezzed"] == true),
        view,
        player,
        phase,
        priority: priority || view["responses"].is_array(),
        action: phase == "action" && priority && view["active"] == side,
        game,
        hints: Map::new(),
    };
    for p in rows(&player["hand"]) {
        seat.hand(p, side);
    }
    if side == "corp" {
        for card in rows(&player["discard"]) {
            seat.archives(card);
        }
    }
    if let Some((slot, print)) = printed(&player["identity"]) {
        seat.abilities(slot, &player["identity"], print, None);
    }
    if side == "corp" {
        use trace7_live::manual::Side;
        for owner in [Side::Corp, Side::Runner] {
            for p in rows(&view[owner.name()]["scored"]) {
                if let Some((slot, print)) = printed(p)
                    && definition(print).is_some_and(|d| d.abilities_in_score(owner))
                {
                    seat.abilities(slot, p, print, None);
                }
            }
        }
        // Public hardware can authorize either player. Empty or hidden
        // opponent slots have no terms for this seat.
        for p in rows(&view["rig"]) {
            if let Some((slot, print)) = printed(p)
                && p["facedown"] != true
                && definition(print).is_some_and(|d| {
                    d.abilities
                        .iter()
                        .any(|a| a.usable(print.card().side, trace7_live::manual::Side::Corp))
                })
            {
                seat.abilities(slot, p, print, None);
            }
        }
        seat.trash_resources();
        for server in rows(&view["servers"]) {
            for zone in ["root", "ice"] {
                for (index, p) in rows(&server[zone]).iter().enumerate() {
                    seat.installed(server, index, p);
                }
            }
        }
    } else {
        for p in rows(&view["rig"]) {
            if let Some((slot, print)) = printed(p)
                && p["facedown"] != true
            {
                seat.runner_card(slot, p, print, None);
            }
        }
        let mut current = seat.encountered_ice;
        for server in rows(&view["servers"]) {
            for ice in rows(&server["ice"]) {
                if current.is_some_and(|p| p["uid"] == ice["uid"]) {
                    current = None;
                }
                for hosted in rows(&ice["hosted"]) {
                    if let Some((slot, print)) = printed(hosted)
                        && !print.card().side.is_corp()
                        && hosted["facedown"] != true
                    {
                        seat.runner_card(slot, hosted, print, Some(ice));
                    }
                }
                seat.ice_ability(ice);
            }
        }
        if let Some(ice) = current {
            seat.ice_ability(ice);
        }
        seat.access();
    }
    (!seat.hints.is_empty()).then_some(Value::Object(seat.hints))
}
