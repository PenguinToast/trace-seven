//! Display-only reasons from the authenticated seat projection. Never infer a
//! hidden face, borrow the other seat's menu, or turn a hint into an offer.
//! An absent offer alone does not establish which requirement failed.
use super::language::{amount, credits, msg};
use serde_json::{Map, Value, json};
use trace7_live::manual::{Card, Game, Kind, card, id};

fn rows(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

fn printed(piece: &Value) -> Option<(&str, &'static Card)> {
    Some((
        piece["uid"].as_str()?,
        card(id(piece["id"].as_str()?).ok()?),
    ))
}

fn clicks(n: u64) -> Value {
    amount("{0}[click]", n)
}

fn short(required: Value, available: Value) -> Value {
    json!({"key":"Requires {0}. You have {1} available.","args":{"0":required,"1":available}})
}

// engine/actionTerms.ts. Unknown or dynamic prices are omitted rather than
// substituting a printed cost that discounts or other sources could change.
fn basic(effect: &str, click: bool, price: Option<u64>) -> Value {
    let mut terms = json!({"effect":msg(effect)});
    match (click, price) {
        (true, Some(n)) => {
            terms["cost"] =
                json!({"key":"@join","args":{"0":clicks(1),"1":credits(n),"separator":" + "}})
        }
        (true, None) => terms["cost"] = clicks(1),
        (false, Some(n)) => terms["cost"] = credits(n),
        (false, None) => {}
    }
    terms
}

// Restrict access to the game to public run history and the usage of
// already disclosed installations. Older projections remain usable when
// they have no corresponding engine snapshot.
struct History {
    success: Option<bool>,
    program_discount: Option<u64>,
}

impl History {
    fn current(view: &Value, game: Option<&Game>) -> Self {
        let game = game.filter(|g| view["active"] == g.active.name() && view["turn"] == g.turn);
        let program_discount = rows(&view["rig"])
            .iter()
            .enumerate()
            .filter(|(_, p)| view["side"] == "runner" && p["id"] == "dzmz_optimizer")
            .try_fold(0, |sum, (i, _)| {
                let g = game?;
                let p = g.rig.pieces.get(i)?;
                (card(p.id).id == "dzmz_optimizer")
                    .then(|| sum + u64::from(!g.rig.limit_used(p, g.serial)))
            });
        // Game.success resets on Runner turn start. On Corp turns this
        // still reports the previous Runner turn, never a fresh discount.
        Self {
            success: game.map(|g| g.success),
            program_discount,
        }
    }
}

struct Seat<'a> {
    view: &'a Value,
    player: &'a Value,
    phase: &'a str,
    priority: bool,
    action: bool,
    fixed: bool,
    history: History,
    hints: Map<String, Value>,
}

impl Seat<'_> {
    fn offered(&self, slot: &str, kinds: &[&str]) -> bool {
        rows(&self.view["actions"])
            .iter()
            .any(|a| a["card"] == slot && a["kind"].as_str().is_some_and(|k| kinds.contains(&k)))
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

    fn click_reason(&self, price: Option<u64>, single: bool) -> Option<Value> {
        if !self.action {
            return Some(msg("Only as an action on your turn."));
        }
        if single && self.player["clicks"] == 0 {
            return Some(short(clicks(1), clicks(0)));
        }
        let cost = price?;
        let available = self.player["credits"].as_u64()?;
        (cost > available).then(|| short(credits(cost), credits(available)))
    }

    fn hand_price(&self, print: &Card, known_operation: bool) -> Option<u64> {
        if print.kind == Kind::Ice || (!self.fixed && !known_operation && print.id != "carmen") {
            return None;
        }
        if print.side.is_corp() && print.kind != Kind::Operation {
            return Some(0);
        }
        let mut price = u64::try_from(print.cost?).ok()?;
        if print.kind == Kind::Program {
            price = price.saturating_sub(self.history.program_discount?);
            if print.id == "carmen" && self.view["active"] == "runner" && self.history.success? {
                price = price.saturating_sub(2);
            }
        }
        Some(price)
    }

    fn hand(&mut self, piece: &Value, side: &str) {
        let Some((slot, print)) = printed(piece) else {
            return;
        };
        if print.side.name() != side
            || print.kind == Kind::Identity
            || self.offered(slot, &["play", "install", "select"])
        {
            return;
        }
        let play = matches!(print.kind, Kind::Event | Kind::Operation);
        let needs_success = matches!(
            print.id.as_str(),
            "public_trail" | "focus_group" | "scapenet"
        );
        let needs_tag = print.id == "retribution";
        let operation = needs_success || needs_tag;
        let price = self.hand_price(print, operation);
        let single = !play || self.fixed || operation;
        let reason = if !self.action || self.player["clicks"] == 0 {
            self.click_reason(None, single)
        } else if needs_success && self.history.success == Some(false) {
            Some(msg(
                "Play only if the Runner made a successful run during their last turn.",
            ))
        } else if needs_tag && self.view["runner"]["tags"] == 0 {
            Some(msg("The Runner must be tagged."))
        } else if needs_success && self.history.success.is_none() {
            None
        } else {
            // Other Runner decks can have additional sources of funding.
            self.click_reason(price.filter(|_| self.fixed || operation), single)
        };
        if let Some(reason) = reason {
            let (kind, effect) = if play {
                ("play", "Play")
            } else {
                ("install", "Install")
            };
            self.add(slot, kind, basic(effect, single, price), reason);
        }
    }

    fn score(&mut self, slot: &str, piece: &Value) {
        if self.offered(slot, &["score"]) {
            return;
        }
        let needed = piece["advancement"].as_u64();
        let placed = piece["counters"]["advancement"].as_u64().unwrap_or(0);
        let reason = if self.view["active"] != "corp"
            || !matches!(self.phase, "start-window" | "response")
        {
            msg("Requires a scoring window.")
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
        self.add(slot, "score", basic("Score", false, None), reason);
    }

    fn rez(&mut self, slot: &str, print: &Card, server: &Value, index: usize) {
        if self.offered(slot, &["rez", "select"]) {
            return;
        }
        let ice = print.kind == Kind::Ice;
        let run = &self.view["run"];
        let attacked = run["server"] == server["id"];
        let approach = self.phase == "approach-ice" && attacked && run["position"] == index + 1;
        // The starter pool has no removed events. A public Tread Lightly
        // in the Runner's play area is the source of this run.
        let area = &self.view["runner"]["other"];
        let surcharge =
            ice && !run.is_null() && rows(area).iter().any(|p| p["id"] == "tread_lightly");
        let price = print
            .cost
            .and_then(|n| u64::try_from(n).ok())
            .filter(|_| self.fixed && (!ice || run.is_null() || area.is_array()))
            .map(|n| if surcharge { n + 3 } else { n });
        let reason = if ice && !approach && !(print.id == "rime" && attacked) {
            msg("Only when the Runner approaches this ice.")
        } else if self.phase == "movement" {
            // Includes the inward window as well as movement itself.
            return;
        } else if !matches!(
            self.phase,
            "response"
                | "start-window"
                | "end-window"
                | "initiation"
                | "approach-ice"
                | "approach-server"
        ) {
            msg("Requires a rez window.")
        } else if let (Some(n), Some(available)) = (price, self.player["credits"].as_u64())
            && n > available
        {
            json!({"key":"Rezzing costs {0}₡. You’re {1}₡ short.","args":{"0":n,"1":n-available}})
        } else if !self.priority {
            msg("Requires priority in a paid ability window.")
        } else {
            return;
        };
        self.add(slot, "rez", basic("Rez", false, price), reason);
    }

    fn installed(&mut self, server: &Value, index: usize, piece: &Value) {
        let Some((slot, print)) = printed(piece) else {
            return;
        };
        if print.kind == Kind::Agenda {
            self.score(slot, piece);
        } else if piece["facedown"] == true
            && matches!(print.kind, Kind::Ice | Kind::Asset | Kind::Upgrade)
        {
            self.rez(slot, print, server, index);
        }
        if (print.kind == Kind::Agenda || print.id == "urtica_cipher")
            && !self.offered(slot, &["advance"])
            && let Some(reason) = self.click_reason(self.fixed.then_some(1), true)
        {
            self.add(slot, "advance", basic("Advance", true, Some(1)), reason);
        }
        if print.id == "regolith_mining_license" {
            self.click_ability(slot, piece, print);
        }
    }

    fn trash_resources(&mut self) {
        if !self.fixed || !self.action || self.view["runner"]["tags"].as_u64().unwrap_or(0) == 0 {
            return;
        }
        let Some(reason) = self.click_reason(Some(2), true) else {
            return;
        };
        for piece in rows(&self.view["rig"]) {
            if let Some((slot, print)) = printed(piece)
                && print.kind == Kind::Resource
                && !self.offered(slot, &["trash-resource"])
            {
                let cost = json!({"key":"{first} + {second}","args":{"first":clicks(1),"second":credits(2)}});
                self.add(
                    slot,
                    "trash-resource",
                    json!({"effect":msg("Trash"),"cost":cost}),
                    reason.clone(),
                );
            }
        }
    }

    fn click_ability(&mut self, slot: &str, piece: &Value, print: &Card) {
        if self.offered(slot, &["ability"]) {
            return;
        }
        let reason = if print.kind == Kind::Asset && piece["facedown"] == true {
            msg("Abilities require this card to be rezzed.")
        } else if let Some(reason) = self.click_reason(None, true) {
            reason
        } else {
            return;
        };
        let available = piece["counters"]["credit"].as_u64().unwrap_or(0).min(3);
        let mut terms = match print.id.as_str() {
            "regolith_mining_license" | "telework_contract" => json!({
                "effect":amount("Take {0}₡", available),"detail":msg("Trashed when empty"),"creditGain":true
            }),
            "pennyshaver" => json!({"effect":msg("Load 1 and take all credits")}),
            "smartware_distributor" => json!({"effect":amount("Place {0}₡", 3),"stores":"credit",
                "detail":msg("When your turn begins, take 1[credit] from this resource.")}),
            "red_team" => {
                json!({"effect":msg("Run a central you haven’t run this turn"),"cue":"run",
                "detail":{"key":"@join","args":{"0":amount("Take {0}₡ on success",available),
                    "1":msg("Trashed when empty"),"separator":" · "}}})
            }
            _ => return,
        };
        terms["cost"] = json!({"key":"Spend {0}","args":{"0":clicks(1)}});
        self.add(slot, "", terms, reason);
    }

    // The fixed starter pool has no other sources for these two payments.
    // Run credits already include Overclock and any bad publicity.
    fn run_credits(&self) -> Option<u64> {
        let pool = self.player["credits"].as_u64()?;
        let run = &self.view["run"];
        if run.is_null() {
            Some(pool)
        } else {
            pool.checked_add(run["credits"].as_u64()?)
        }
    }

    fn access(&mut self) {
        let access = &self.view["accessing"];
        let Some((slot, print)) = printed(&self.view["focus"]) else {
            return;
        };
        if !self.priority
            || self.phase != "access"
            || access["id"] != print.id
            || !access["from"].is_string()
            || access["from"] == "archives"
            || rows(&self.view["actions"])
                .iter()
                .any(|a| a["access"] == "trash")
        {
            return;
        }
        if let Some(cost) = print.trash.map(u64::from)
            && let Some(available) = self.run_credits()
            && cost > available
        {
            let reason =
                json!({"key":"Trash costs {0}₡ · {1}₡ available.","args":{"0":cost,"1":available}});
            let terms = basic("Trash", false, Some(cost));
            self.hints.insert(
                slot.into(),
                json!([{"access":"trash","terms":terms,"reason":reason}]),
            );
        }
    }

    fn encountered_ice(&self) -> Option<&Value> {
        let run = &self.view["run"];
        let server = rows(&self.view["servers"])
            .iter()
            .find(|s| s["id"] == run["server"])?;
        let position = run["position"].as_u64()?.checked_sub(1)?;
        let ice = rows(&server["ice"]).get(usize::try_from(position).ok()?)?;
        (ice["rezzed"] == true).then_some(ice)
    }

    // A printed break on the ice itself spends a click. Programs in these
    // lists spend one credit and must match the subtype and strength.
    fn break_reason(&self, piece: &Value, target: Option<&str>) -> Option<(Value, Option<String>)> {
        let blocked = |message| Some((message, None));
        if self.phase != "encounter-ice" {
            return blocked(if self.view["run"]["phase"] == "encounter-ice" {
                msg("Requires priority in a paid ability window.")
            } else {
                msg("Only while encountering ice.")
            });
        }
        let ice = self.encountered_ice()?;
        let (slot, print) = printed(ice)?;
        if let Some(target) = target {
            if target != "all" && !print.subtypes.iter().any(|s| s == target) {
                return blocked(msg("Wrong ice subtype."));
            }
        } else if piece["uid"] != slot {
            return blocked(msg("Only while encountering this ice."));
        }
        if ice["subs"]
            .as_array()?
            .iter()
            .all(|s| s["broken"] == true || s["fired"] == true)
        {
            return blocked(msg("No subroutines left to break."));
        }
        let gap = |message| Some((message, self.priority.then(|| slot.to_owned())));
        if target.is_some() {
            let strength = ice["strength"].as_u64()?;
            if strength > piece["strength"].as_u64()? {
                return gap(amount("Requires strength {0}.", strength));
            }
            if self.run_credits()? == 0 {
                return gap(short(credits(1), credits(0)));
            }
        } else if self.player["clicks"] == 0 {
            return gap(short(clicks(1), clicks(0)));
        }
        (!self.priority).then(|| (msg("Requires priority in a paid ability window."), None))
    }

    fn break_offer(&mut self, slot: &str, piece: &Value, target: Option<&str>) {
        if rows(&self.view["actions"])
            .iter()
            .any(|a| a["card"] == slot && a["breakCount"].is_number())
        {
            return;
        }
        let Some((reason, encounter)) = self.break_reason(piece, target) else {
            return;
        };
        let effect = if target == Some("barrier") {
            amount("Break up to {0}", 2)
        } else {
            amount("Break {0}", 1)
        };
        let cost = if target.is_some() {
            credits(1)
        } else {
            clicks(1)
        };
        let hint = self.add(slot, "break", json!({"effect":effect, "cost":cost}), reason);
        if let Some(ice) = encounter {
            hint["encounterBreak"] = ice.into();
        }
    }

    fn breaker(&mut self, slot: &str, piece: &Value, print: &Card) {
        let (target, price, boost) = match print.id.as_str() {
            "carmen" => ("sentry", 2, 3),
            "unity" => (
                "code gate",
                1,
                rows(&self.view["rig"])
                    .iter()
                    .filter(|p| {
                        printed(p)
                            .is_some_and(|(_, c)| c.subtypes.iter().any(|s| s == "icebreaker"))
                    })
                    .count() as u64,
            ),
            "cleaver" => ("barrier", 2, 1),
            "mayfly" => ("all", 1, 1),
            _ => return,
        };
        self.break_offer(slot, piece, Some(target));
        let menu = rows(&self.view["actions"]);
        if menu
            .iter()
            .any(|a| a["card"] == slot && a["dynamic"] == "pump")
        {
            return;
        }
        // "movement" also covers the separate decision to jack out.
        let closed = matches!(self.phase, "choice" | "action" | "access")
            || self.phase == "movement" && menu.iter().any(|a| a["kind"] == "jack-out");
        let reason = if !closed
            && let Some(available) = self.run_credits()
            && available < price
        {
            short(credits(price), credits(available))
        } else if closed || !self.priority {
            msg("Requires priority in a paid ability window.")
        } else {
            return;
        };
        let mut terms = json!({"effect":amount("+{0} strength", boost),"cost":credits(price)});
        if self.phase != "encounter-ice" && self.view["run"]["phase"] != "encounter-ice" {
            terms["detail"] = msg("expires immediately");
        }
        self.add(slot, "pump", terms, reason);
    }
}

pub(super) fn explain(view: &Value, game: Option<&Game>) -> Option<Value> {
    let side = view["side"].as_str()?;
    let phase = view["phase"].as_str()?;
    if !matches!(side, "runner" | "corp")
        || matches!(phase, "mulligan" | "finished")
        || !view["winner"].is_null()
    {
        return None;
    }
    let priority = view["decision"] == side;
    let player = &view[side];
    let mut seat = Seat {
        view,
        player,
        phase,
        priority,
        action: phase == "action" && priority && view["active"] == side,
        // Both starter formats require exact lists. These neutral identities
        // are unavailable in any constructed format the controller accepts.
        fixed: view["corp"]["identity"]["id"] == "the_syndicate_profit_over_principle"
            && view["runner"]["identity"]["id"] == "the_catalyst_convention_breaker",
        history: History::current(view, game),
        hints: Map::new(),
    };
    for p in rows(&player["hand"]) {
        seat.hand(p, side);
    }
    if side == "corp" {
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
                seat.click_ability(slot, p, print);
                if seat.fixed {
                    seat.breaker(slot, p, print);
                }
            }
        }
        if seat.fixed {
            for server in rows(&view["servers"]) {
                for ice in rows(&server["ice"]) {
                    if ice["rezzed"] == true
                        && ice["id"] == "bran_1_0"
                        && let Some(slot) = ice["uid"].as_str()
                    {
                        seat.break_offer(slot, ice, None);
                    }
                }
            }
            seat.access();
        }
    }
    (!seat.hints.is_empty()).then_some(Value::Object(seat.hints))
}

#[cfg(test)]
mod tests {
    use super::*;

    use trace7_live::manual::{ManualMatch, Phase, Side, registered};

    fn boosted() -> Game {
        ManualMatch::new(
            "seat hints",
            registered("boosted-corp").unwrap(),
            registered("boosted-runner").unwrap(),
        )
        .unwrap()
        .trusted_game()
        .clone()
    }

    #[test]
    fn success_expires_for_carmen_but_not_last_turn_operations() {
        let mut game = boosted();
        game.active = Side::Runner;
        game.turn = 4;
        let mut view = json!({
            "turn":4, "side":"runner","active":"runner","decision":"runner","phase":"action",
            "corp":{"identity":{"id":"the_syndicate_profit_over_principle"},"credits":1,"clicks":3,
                "hand":[{"uid":"op","id":"public_trail"}]},
            "runner":{"identity":{"id":"the_catalyst_convention_breaker"},"clicks":2,"credits":1,
                "hand":[{"uid":"program","id":"carmen"}]}
        });
        assert!(explain(&view, None).is_none());
        for (successful, price) in [(false, 5), (true, 3)] {
            game.success = successful;
            let row = &explain(&view, Some(&game)).unwrap()["program"][0];
            assert_eq!(row["reason"], short(credits(price), credits(1)));
            assert_eq!(row["terms"]["cost"]["args"]["1"], credits(price));
        }
        game.active = Side::Corp;
        game.turn = 5;
        view["turn"] = 5.into();
        view["active"] = "corp".into();
        view["decision"] = "corp".into();
        assert_eq!(
            explain(&view, Some(&game)).unwrap()["program"][0]["terms"]["cost"]["args"]["1"],
            credits(5)
        );
        view["side"] = "corp".into();
        assert_eq!(
            explain(&view, Some(&game)).unwrap()["op"][0]["reason"],
            short(credits(4), credits(1))
        );
        game.success = false;
        for name in ["public_trail", "focus_group", "scapenet"] {
            view["corp"]["hand"][0]["id"] = name.into();
            assert_eq!(
                explain(&view, Some(&game)).unwrap()["op"][0]["reason"],
                msg("Play only if the Runner made a successful run during their last turn.")
            );
        }
        view["turn"] = 6.into();
        assert!(explain(&view, Some(&game)).is_none());
    }

    #[test]
    fn first_program_discount_stacks_with_run_success_and_expires_on_install() {
        let mut game = boosted();
        game.turn = 2;
        game.serial = 2;
        game.active = Side::Runner;
        game.success = true;
        game.credits[1] = 10;
        game.clicks[1] = 3;
        game.deal.runner.hand = ["dzmz_optimizer", "mayfly", "carmen"]
            .map(|p| id(p).unwrap())
            .into();
        let view = json!({
            "turn":2,"side":"runner","active":"runner","decision":"runner","phase":"response",
            "rig":[{"uid":"rig_0","id":"dzmz_optimizer"}],
            "corp":{"identity":{"id":"the_syndicate_profit_over_principle"}},
            "runner":{"identity":{"id":"the_catalyst_convention_breaker"},"hand":[{"uid":"program","id":"carmen"}]}
        });
        let mut actions = Vec::new();
        for (card, price) in [("dzmz_optimizer", 2), ("mayfly", 3)] {
            game.phase = Phase::Action;
            game.side = Side::Runner;
            game.actions(&mut actions);
            let action = actions
                .iter()
                .find(|a| a.kind == "play" && a.id == id(card).ok())
                .unwrap();
            game.apply(*action).unwrap();
            let hints = explain(&view, Some(&game)).unwrap();
            assert_eq!(
                hints["program"][0]["terms"]["cost"]["args"]["1"],
                credits(price)
            );
        }
    }

    #[test]
    fn slots_are_seat_scoped_and_legal_copies_stay_enabled() {
        let mut view = json!({
            "side":"runner","active":"runner","decision":"runner","phase":"action",
            "corp":{"identity":{"id":"the_syndicate_profit_over_principle"},"hand":[{"uid":"other","id":"hedge_fund"}]},
            "runner":{"identity":{"id":"the_catalyst_convention_breaker"},"clicks":1,"credits":1,"hand":[
                {"uid":"one","id":"sure_gamble"},{"uid":"two","id":"sure_gamble"},
                {"uid":"unknown"},{"uid":"variable","id":"carmen"}
            ]},
            "actions":[{"kind":"select","card":"two","key":"signed"}]
        });
        let hints = explain(&view, None).unwrap();
        assert_eq!(hints.as_object().unwrap().len(), 1);
        assert_eq!(hints["one"][0]["reason"], short(credits(5), credits(1)));
        assert_eq!(hints["one"][0]["terms"]["cost"]["args"]["0"], clicks(1));
        assert!(hints["one"][0].get("key").is_none());
        // No exact payment quote can be inferred with custom funding sources.
        view["runner"]["identity"]["id"] = "other".into();
        assert!(explain(&view, None).is_none());
        view["phase"] = "response".into();
        assert_eq!(
            explain(&view, None).unwrap()["one"][0]["reason"],
            msg("Only as an action on your turn.")
        );
        view["side"] = "omni".into();
        assert!(explain(&view, None).is_none());
    }

    #[test]
    fn score_uses_effective_requirement_and_rez_respects_the_window() {
        let mut view = json!({
            "side":"corp","active":"corp","decision":"runner","phase":"response",
            "corp":{"credits":1,"identity":{"id":"the_syndicate_profit_over_principle"}},"runner":{"identity":{"id":"the_catalyst_convention_breaker"}},
            "servers":[{"id":"remote1","root":[
                {"uid":"agenda","id":"offworld_office","advancement":5,"counters":{"advancement":4}},
                {"uid":"asset","id":"nico_campaign","facedown":true}
            ], "ice":[{"uid":"ice","id":"palisade","facedown":true}]}]
        });
        let hints = explain(&view, None).unwrap();
        assert_eq!(hints["agenda"][0]["reason"]["args"]["0"]["args"]["n"], 5);
        assert_eq!(hints["asset"][0]["reason"]["args"]["1"], 1);
        assert_eq!(
            hints["ice"][0]["reason"],
            msg("Only when the Runner approaches this ice.")
        );
        view["phase"] = "action".into();
        view["decision"] = "corp".into();
        view["actions"] = json!([{"kind":"advance","card":"agenda"}]);
        let hints = explain(&view, None).unwrap();
        assert_eq!(hints["asset"][0]["reason"], msg("Requires a rez window."));
        assert_eq!(hints["agenda"].as_array().unwrap().len(), 1);
        assert_eq!(
            hints["agenda"][0]["reason"],
            msg("Requires a scoring window.")
        );
    }

    #[test]
    fn runner_payment_and_strength_use_only_disclosed_run_values() {
        let mut view = json!({
            "side":"runner","active":"runner","decision":"runner","phase":"access",
            "corp":{"identity":{"id":"the_syndicate_profit_over_principle"}},"runner":{"credits":0,"identity":{"id":"the_catalyst_convention_breaker"}},
            "focus":{"uid":"focus","id":"nico_campaign"},
            "accessing":{"from":"rd","id":"nico_campaign"},
            "run":{"server":"rd","position":1,"credits":1}
        });
        let hints = explain(&view, None).unwrap();
        assert_eq!(hints["focus"][0]["access"], "trash");
        assert_eq!(hints["focus"][0]["reason"]["args"]["1"], 1);
        view["accessing"]["from"] = "archives".into();
        assert!(explain(&view, None).is_none());
        view["phase"] = "encounter-ice".into();
        view["rig"] = json!([{"uid":"rig_0","id":"cleaver","strength":3}]);
        view["servers"] = json!([{"id":"rd","ice":[{
            "uid":"rd_ice_0","rezzed":true,"id":"bran_1_0","strength":6,"subs":[{"broken":false,"fired":false}]
        }]}]);
        assert_eq!(
            explain(&view, None).unwrap()["rig_0"][0]["reason"],
            amount("Requires strength {0}.", 6)
        );
        view["rig"][0]["strength"] = 6.into();
        assert_eq!(explain(&view, None).unwrap()["rig_0"][0]["kind"], "pump");
        view["run"]["credits"] = 2.into();
        assert!(explain(&view, None).is_none());
    }
}
