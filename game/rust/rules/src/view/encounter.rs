//! Run positions, access audience and legal interaction quotes.
use super::*;
use run::{Choice, Window};
use trace7_cards::{
    ApproachOffer,
    ice::{BreakPayment, TrashChoice, TrashTarget},
};

fn alternate_target(r: &run::Run) -> Option<&'static str> {
    let rule = r
        .trash
        .filter(|rule| rule.alternative == TrashChoice::SelectOrEnd)?;
    Some(match rule.target {
        TrashTarget::Program => "program",
        TrashTarget::Resource => "resource",
        _ => return None,
    })
}

fn return_grip(count: u8) -> Option<Message> {
    (count > 0).then(|| number("return {0} random cards", count))
}

fn grip_reason(verb: &str, sources: &[PrintId], count: u8, short: bool) -> Option<Message> {
    let source = sources
        .iter()
        .map(|&id| printed(id))
        .reduce(|a, b| a.join(", ", b))?;
    let action = msg(verb);
    if short {
        Some(Message {
            text: format!(
                "Can’t {verb} · {} requires {count} cards in your grip.",
                source.text
            ),
            fields: json!({"key":"Can’t {0} · {1} requires {2} cards in your grip.",
                "args":{"0":action.fields,"1":source.fields,"2":count}}),
        })
    } else {
        let cost = number("{0} random cards from your grip", count);
        Some(Message {
            text: format!(
                "{} · To {verb}, put {} on the bottom of your stack.",
                source.text, cost.text
            ),
            fields: json!({"key":"{0} · To {1}, put {2} on the bottom of your stack.",
                "args":{"0":source.fields,"1":action.fields,"2":cost.fields}}),
        })
    }
}

fn trash_terms(g: &Game, p: &Piece, cost: i16) -> Option<Message> {
    let count = g.trash_grip(p);
    let short = usize::from(count) > g.runner.hand.len();
    let available = crate::pay::trash(g);
    let grip = if count > 0 {
        grip_reason("trash", &[p.id], count, short)
    } else {
        None
    };
    let price = (cost > available).then(|| {
        Message::from_text(
            trace7_cards::ability::Text::Numbers(
                "Trash costs {0}₡ · {1}₡ available.",
                cost.into(),
                available.into(),
            ),
            None,
        )
    });
    grip.into_iter().chain(price).reduce(|a, b| a.join(" ", b))
}

impl Game {
    /// Disabled actions are projected only after the active Runner has
    /// seen the matching card. Do not inspect another copy by its title.
    pub fn trash_shortfall(&self, expected: PrintId) -> Option<(Value, Value)> {
        let r = self.run.as_ref()?;
        if self.side != Side::Runner
            || self.phase != Phase::Run
            || r.locked
            || r.phase != Window::Access
        {
            return None;
        }
        let p = run::viewed_access(self, Side::Runner)?;
        if p.id != expected
            || self.runner_trash_blocked(p)
            || self.corp.discard.iter().any(|q| q.uid == p.uid)
        {
            return None;
        }
        let cost = self.trash_cost(p)?;
        let count = self.trash_grip(p);
        let short = usize::from(count) > self.runner.hand.len();
        if !short && cost <= crate::pay::trash(self) {
            return None;
        }
        let reason = trash_terms(self, p, cost)?;
        let price =
            Message::series(std::iter::once(number("{0}₡", cost)).chain(return_grip(count)))?;
        Some((price.fields, reason.fields))
    }
}

fn steal_clicks(n: u8) -> Message {
    if n == 1 {
        msg("spend 1 click")
    } else {
        number("spend {0} clicks", n)
    }
}

impl run::StealQuote {
    fn printed_price(&self) -> Option<Message> {
        if let Some(key) = self.trash {
            Some(msg(key))
        } else if self.net > self.taxes.net {
            Some(number("{0} net damage", self.net - self.taxes.net))
        } else {
            (self.clicks > self.taxes.clicks).then(|| steal_clicks(self.clicks - self.taxes.clicks))
        }
    }

    fn prices(&self) -> impl Iterator<Item = Message> {
        let clicks = self.taxes.clicks;
        [
            (self.taxes.net > 0).then(|| number("{0} net damage", self.taxes.net)),
            (clicks > 0).then(|| {
                let key = if clicks == 1 {
                    "{n} click"
                } else {
                    "{n} clicks"
                };
                Message {
                    text: key.replace("{n}", &clicks.to_string()),
                    fields: json!({"key":key,"args":{"n":clicks}}),
                }
            }),
            (self.fee > 0).then(|| number("{0}₡", self.fee)),
            self.printed_price(),
            return_grip(self.taxes.grip),
        ]
        .into_iter()
        .flatten()
    }

    /// Use the same cost parts as the enabled access option.
    pub fn cost_message(&self) -> Option<Value> {
        Message::series(self.prices()).map(|m| m.fields)
    }
}

impl Board<'_> {
    pub fn run(&self, v: &mut Value, r: &run::Run) {
        let g = self.g;
        let passed = matches!(r.phase, Window::Movement | Window::JackOut) && r.ice.is_some();
        let ahead = r
            .position
            .saturating_sub(usize::from(passed))
            .min(g.server(&r.server).map_or(0, |site| site.ice.len()));
        let reached = r.successful
            || matches!(
                r.phase,
                Window::Success | Window::Breach | Window::Access | Window::SelectAccess
            );
        let credits = r
            .credits
            .saturating_add(r.funded_event(g).map_or(0, |event| event.credits));
        let mut state = json!({"server":r.server,"position":r.position,"phase":r.phase.name(),"credits":credits,
            "traversal":{"iceAhead":ahead,"reached":reached}});
        if let Some(ice) = r
            .bypassed
            .filter(|uid| Some(*uid) == r.ice && passed)
            .and_then(|uid| g.piece(uid))
        {
            state["traversal"]["bypassed"] = g.handle(ice).into();
        }
        if let Some(ice) = r.ice.and_then(|uid| g.piece(uid)) {
            state["ice"] = g.handle(ice).into();
        }
        if let Some(p) = r.source.and_then(|uid| g.piece(uid)) {
            v["runSource"] = json!({"id":p.id.name(),"uid":g.handle(p)});
        }
        if (r.single_access || r.phase == Window::OtherRoot || crate::resource::replacing(g))
            && let Some(source) = r.source.and_then(|uid| g.piece(uid))
        {
            state["replacement"] =
                json!({"server":r.server,"source":{"uid":g.handle(source),"id":source.id.name()}});
            state["phase"] = "success".into();
        }
        if let Some(target) = r.breach_target
            && r.phase != Window::RunEnd
            && let Some(source) = r.source.and_then(|u| g.piece(u))
        {
            let mut replacement = json!({"server":r.server,"source":{"uid":g.handle(source),"id":source.id.name()},"target":target.id()});
            if r.total > 0 {
                replacement["total"] = r.total.into();
            }
            state["replacement"] = replacement;
        }
        if r.locked && !r.single_access {
            state["noSteal"] = true.into();
        }
        if r.no_spend {
            state["noSpend"] = true.into();
        }
        v["run"] = state;
        if let Some(p) = run::viewed_access(g, self.seat) {
            let from = if r.single_access
                && let Some(site) = g
                    .servers
                    .iter()
                    .find(|s| s.root.iter().any(|q| q.uid == p.uid))
            {
                &site.id
            } else {
                r.breach_server()
            };
            v["accessing"] = json!({"id":p.id.name(),"from":from,"index":r.index});
            if !r.single_access && r.access_limit.is_none() && r.one_other.is_none() {
                v["accessing"]["total"] = r.total.into();
            }
            if self.seat == g.side && g.phase == Phase::Run && r.phase == Window::Access {
                if self.seat == Side::Runner && p.id.card().kind == Kind::Agenda && !r.locked {
                    let q = g.steal_quote(p);
                    let count = q.taxes.grip;
                    let grip = grip_reason(
                        "steal",
                        &q.taxes.grip_sources,
                        count,
                        usize::from(count) > g.runner.hand.len(),
                    );
                    let money = (q.fee > q.available).then(|| {
                        Message::from_text(
                            trace7_cards::ability::Text::Numbers(
                                "Can’t steal · need {0}₡ · {1}₡ available.",
                                q.fee.into(),
                                q.available.into(),
                            ),
                            None,
                        )
                    });
                    let missing = q.clicks > g.runner.clicks
                        || q.missing_target
                        || q.net > 0
                            && usize::from(q.net) + usize::from(count) > g.runner.hand.len();
                    let extra = missing.then(|| {
                        if let Some(label) = q.printed_price() {
                            nested("Can’t steal · you must {0}.", label)
                        } else {
                            nested(
                                "Additional cost · {0}",
                                Message::series(q.prices()).expect("unpaid cost"),
                            )
                        }
                    });
                    if let Some(hint) = grip
                        .into_iter()
                        .chain(money)
                        .chain(extra)
                        .reduce(|a, b| a.join(" ", b))
                    {
                        v["pickHint"] = hint.text.into();
                        v["pickHintMessage"] = hint.fields;
                    }
                }
                if self.seat == Side::Runner
                    && let Some(cost) = g.trash_cost(p)
                    && !g.runner_trash_blocked(p)
                    && !g.corp.discard.iter().any(|q| q.uid == p.uid)
                    && let Some(hint) = trash_terms(g, p, cost)
                {
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }
                if r.single_access
                    && p.id.card().kind == Kind::Agenda
                    && let Some(source) = r.source.and_then(|uid| g.piece(uid))
                {
                    let hint = nested(
                        "{0} prevents stealing or trashing this agenda on this access.",
                        printed(source.id),
                    );
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }

                let mut focus = self.face(p, Zone::Revealed);
                if !p.rezzed && !p.faceup && g.installed().any(|q| q.uid == p.uid) {
                    focus["facedown"] = true.into();
                }
                v["focus"] = focus;
                nested("Access · {0}", printed(p.id)).prompt(v);
            }
        }
        // A replacement breach can suspend while the Runner pays a cost.
        // Both sources are public. Only the payer sees the chosen cards.
        if g.phase == Phase::Run
            && r.phase == Window::GripCost
            && r.single_access
            && let Some(tool) = g.rig.iter().find(|p| p.faceup && Some(p.uid) == r.focus)
            && let Some(source) = r.source.and_then(|uid| g.piece(uid))
        {
            v["reaction"] = json!({"source":tool.id.name(), "parent":source.id.name()});
        }
        if self.seat != g.side || g.phase != Phase::Run {
            return;
        }
        if let Some(p) = run::early(g).and_then(|uid| g.piece(uid)) {
            v["phase"] = "choice".into();
            v["earlyChoice"] = json!({"state":"open","id":p.id.name()});
            v["focus"] = self.face(p, Zone::Installed);
            match definition(p.id).and_then(|rule| rule.approach_offer()) {
                Some(ApproachOffer::AdvancedIce(_)) => {}
                Some(ApproachOffer::Runner { clicks, credits }) => {
                    let key = "Spend {0} clicks or pay {1}₡ to keep running?";
                    let text = key
                        .replace("{0}", &clicks.to_string())
                        .replace("{1}", &credits.to_string());
                    Message {
                        text,
                        fields: json!({"key":key,"args":{"0":clicks,"1":credits}}),
                    }
                    .prompt(v);
                }
                Some(ApproachOffer::Corp { .. }) => corp_toll().prompt(v),
                _ if run::ice_preview(g).is_some() => {
                    behavior::question(g, p.uid, crate::Event::ApproachIce, v).prompt(v)
                }
                _ if r.source == Some(p.uid) => redirect(g, r, v),
                _ => (),
            }
        }
        if let Some(p) = r.focus.and_then(|uid| g.piece(uid)) {
            v["focus"] = self.face(p, Zone::Installed);
        }
        if let Some(price) = run::advanced_toll(g) {
            msg(if price > 0 {
                "Pay 2₡ per advanced ice to continue?"
            } else {
                "No ice is advanced. Continue for free?"
            })
            .prompt(v);
            return;
        }
        match r.phase {
            Window::Redirect => redirect(g, r, v),
            Window::AdditionalAccess => msg("Access 1 additional card this breach?").prompt(v),
            Window::OtherRoot => {
                msg("Access a card in the root of another server").prompt(v);
                v["focus"]["otherZone"] = "resolving".into();
                let hint =
                    msg("If you find an agenda, you can’t steal or trash it on this access.");
                v["pickHint"] = hint.text.into();
                v["pickHintMessage"] = hint.fields;
            }
            Window::AccessCost => {
                nested("Pay {0} for an extra access?", stealth(r.stealth)).prompt(v)
            }
            Window::Bypass => {
                use trace7_cards::ice::{BypassCost, BypassPrompt};
                if let Some(ice) = r.ice.and_then(|uid| g.piece(uid))
                    && let Some(rule) = r.bypass(g)
                {
                    let question = match rule.prompt {
                        BypassPrompt::Source(key) => {
                            let Some(source) = r.focus.and_then(|uid| g.piece(uid)) else {
                                return;
                            };
                            nested(key, printed(source.id))
                        }
                        BypassPrompt::Question(key) => msg(key),
                        BypassPrompt::Ice(key) => nested(key, printed(ice.id)),
                        BypassPrompt::AmountAndIce(key) => {
                            let BypassCost::PerSubroutine(unit) = rule.cost else {
                                return;
                            };
                            let Some(n) = r.per_row(unit) else { return };
                            let label = printed(ice.id);
                            Message {
                                text: key
                                    .replace("{0}", &n.to_string())
                                    .replace("{1}", &label.text),
                                fields: json!({"key":key,"args":{"0":n,"1":label.fields}}),
                            }
                        }
                    };
                    question.prompt(v);
                }
            }
            Window::SelectAccess => {
                server(r.breach_server())
                    .join(" · ", msg("Choose a card to access"))
                    .prompt(v);
                if let Some((_, source)) = r.one_other {
                    let hint = nested("{0} limits you to 1 other card.", printed(source));
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }
            }
            Window::Break => {
                if let Some(ice) = r.ice.and_then(|uid| g.piece(uid)) {
                    nested("Break a subroutine · {0}", printed(ice.id)).prompt(v);
                }
            }
            Window::InwardInstall => {
                if let Some(p) = r.focus.and_then(|uid| g.piece(uid)) {
                    nested("Install ice inward from {0} for free?", printed(p.id)).prompt(v);
                }
            }
            Window::LeaveIce => msg("Jack out before the next subroutine?").prompt(v),
            Window::JackOutOrDamage(n) => {
                msg(&format!("Jack out to avoid {n} net damage?")).prompt(v)
            }
            Window::Install => msg(r.install_source.prompt()).prompt(v),
            Window::InstallAt => {
                if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                    v["focus"] = self.face(p, Zone::Hand);
                    nested("Where should {0} be installed?", printed(p.id)).prompt(v);
                }
            }
            Window::CostCards => msg("Trash from HQ").prompt(v),
            Window::GripCost => {
                if let Some((count, selected)) = r.grip_progress()
                    && let Some(target) = run::viewed_access(g, self.seat)
                {
                    let prompt = number("Trash {0} cards from your grip", count);
                    let hint = if g.runner_trash_blocked(target) {
                        number("Trash {0} cards from your grip", count)
                    } else {
                        nested("Pay this cost to trash {0}.", printed(target.id))
                    };
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                    v["pickProgress"] = json!({
                        "limit": count,
                        "picked": selected.iter().map(|uid|g.uid(*uid)).collect::<Vec<_>>(),
                    });
                    prompt.prompt(v);
                }
            }
            Window::CorpToll => corp_toll().prompt(v),
            Window::Pick(pick) => msg(pick.prompt()).prompt(v),
            Window::SelectTrash => {
                if let Some(rule) = r.trash {
                    if let Some(name) = alternate_target(r) {
                        nested("Trash a {0} or end the run", msg(name)).prompt(v);
                    } else if matches!(rule.alternative, TrashChoice::PayOrEnd { explicit: true }) {
                        msg(rule.prompt()).join(" / ", msg("End the run")).prompt(v);
                    } else if rule.once {
                        let name = match rule.target {
                            trace7_cards::ice::TrashTarget::Program => "program",
                            trace7_cards::ice::TrashTarget::Resource => "resource",
                            _ => "hardware",
                        };
                        nested("Trash one installed {0}", msg(name)).prompt(v);
                    } else {
                        msg(rule.prompt()).prompt(v);
                    }
                }
            }
            Window::SufferDamage
            | Window::IceToll
            | Window::EncounterToll
            | Window::CorpContinue
            | Window::PayOrTrash => {
                if let Some(p) = r.focus.or(r.ice).and_then(|uid| g.piece(uid)) {
                    printed(p.id).prompt(v);
                }
            }
            _ if r.order_key().is_some() => msg("Resolve which ability first?").prompt(v),
            Window::AvoidTag => number("Avoid {0} tag?", 1).prompt(v),
            Window::TrashProgram
                if r.trash
                    .is_some_and(|t| t.alternative != TrashChoice::EndOrTrash) =>
            {
                if let Some(p) = r.focus.and_then(|uid| g.piece(uid)) {
                    printed(p.id).prompt(v);
                }
            }
            Window::Enter | Window::TrashProgram | Window::ApproachCost => {
                if let Some(p) = r.focus.and_then(|uid| g.piece(uid)) {
                    let label = match r.phase {
                        Window::Enter => "Enter {0}?",
                        Window::TrashProgram => "Resolve {0}",
                        _ => "Pay to pass {0}?",
                    };
                    nested(label, printed(p.id)).prompt(v)
                }
            }
            _ => (),
        }
    }
}

fn corp_toll() -> Message {
    msg("Pay 2₡ and trash 2 cards from HQ to end the run?")
}

pub(super) fn pass(g: &Game) -> Value {
    let Some(r) = g.run.as_ref() else {
        return msg("Pass priority").action("continue");
    };
    let label = match r.phase {
        Window::Movement | Window::JackOut
            if r.phase == Window::JackOut || run::combined_movement(g) =>
        {
            if r.position > 1 {
                msg("Approach next ice")
            } else {
                nested("Approach {0}", server(&r.server))
            }
        }
        Window::ApproachIce
            if g.side == Side::Corp
                && r.ice
                    .and_then(|uid| g.piece(uid))
                    .is_some_and(|ice| !ice.rezzed) =>
        {
            msg("Leave unrezzed")
        }
        Window::EncounterIce if g.side == Side::Runner => {
            msg(if r.subs.iter().any(|s| !s.broken && !s.fired) {
                "Resolve remaining subroutines"
            } else {
                "Continue past ice"
            })
        }
        _ => msg("Pass priority"),
    };
    label.action("continue")
}

fn redirect(g: &Game, r: &run::Run, v: &mut Value) {
    if let Some(trace7_cards::Redirect::Optional { prompt, .. }) = r.redirect_rule(g) {
        msg(prompt).prompt(v);
    }
}

pub(super) fn stealth(cost: i16) -> Message {
    let key = if cost == 1 {
        "{n} stealth credit"
    } else {
        "{n} stealth credits"
    };
    Message {
        text: key.replace("{n}", &cost.to_string()),
        fields: json!({"key":key,"args":{"n":cost}}),
    }
}

fn eligible(r: &run::Run) -> Vec<usize> {
    r.subs
        .iter()
        .enumerate()
        .filter_map(|(i, s)| (!s.broken && !s.fired).then_some(i))
        .collect()
}

pub(super) fn quote(g: &Game, r: &run::Run, source: Uid, mut terms: Value, max: usize) -> Value {
    let limits = g.break_limits(source);
    let mut eligible = Vec::new();
    let mut printed = Vec::new();
    for (i, s) in r.subs.iter().enumerate() {
        if limits.eligible(s) {
            eligible.push(i);
            if !s.granted && limits.printed != usize::MAX {
                printed.push(i)
            }
        }
    }
    if printed.len() > limits.printed {
        terms["native"] = json!(printed);
        terms["nativeLimit"] = limits.printed.into();
    }
    terms["max"] = max.min(eligible.len()).min(limits.total).into();
    terms["eligible"] = json!(eligible);
    terms
}

fn break_count(per: u8) -> u16 {
    // The browser represents an unbounded activation with a 999 quote.
    if per == u8::MAX { 999 } else { u16::from(per) }
}

pub(super) fn pump_can_help(g: &Game, p: &Piece) -> bool {
    g.run
        .as_ref()
        .filter(|r| r.phase == Window::EncounterIce)
        .and_then(|r| r.ice)
        .and_then(|uid| g.piece(uid))
        .is_some_and(|ice| {
            run::strength(g, p.uid) < run::strength(g, ice.uid)
                && g.breaker_restriction(p).is_none()
                && g.break_limits(p.uid).total > 0
                && g.preferred_break(p)
                    .or_else(|| run::breaker(g, p.id))
                    .is_some_and(|b| b.class.subtype().is_none_or(|t| g.ice_has_type(ice, t)))
        })
}

fn pump(g: &Game, p: &Piece, cost: i16, amount: i16) -> Value {
    if amount < 0 {
        let effect = number("This ice gets −{0} strength this encounter", -amount);
        let price = stealth(cost);
        let mut row = Message {
            text: format!("{} · {}", price.text, effect.text),
            fields: json!({"key":"{cost} · {effect}","args":{"cost":price.fields,"effect":effect.fields}}),
        }.action("ability");
        row["terms"] = json!({"effect":effect.fields, "cost":price.fields, "cue":"weaken"});
        row["message"] = json!({"kind":"stealth","change":amount});
        row["dynamic"] = "pump".into();
        row["creditCost"] = cost.into();
        if g.run
            .as_ref()
            .and_then(|r| r.ice)
            .and_then(|uid| run::strength(g, uid))
            .is_none_or(|s| s <= 0)
        {
            row["secondary"] = true.into();
        }
        return actions::link(g, p, row);
    }
    let effect = number("+{0} strength", amount);
    let stealth_only = run::stealth_cost(
        g,
        &Action::Encounter(Choice::Pump {
            uid: p.uid,
            cost,
            amount,
        }),
    )
    .is_some();
    let counter = definition(p.id)
        .and_then(|d| d.breaker)
        .and_then(|b| b.pump.counter());
    let price = if let Some(kind) = counter {
        counter_cost(1, kind)
    } else if stealth_only {
        stealth(cost)
    } else {
        number("{0}₡", cost)
    };
    let mut terms = json!({"effect":effect.fields,"cost":price.fields});
    let mut label = if stealth_only || counter.is_some() {
        Message {
            text: format!("Spend {} for +{amount} strength", price.text),
            fields: json!({"key":"Spend {credits} for {change} strength","args":{"credits":price.fields,"change":format!("+{amount}")}}),
        }
    } else {
        effect.join(" · ", price)
    };
    if !g
        .run
        .as_ref()
        .is_some_and(|r| r.phase == Window::EncounterIce)
    {
        let detail = msg("expires immediately");
        terms["detail"] = detail.fields.clone();
        if stealth_only || counter.is_some() {
            label = label.join(" · ", detail)
        } else {
            label.text.push_str(" · ");
            label.text.push_str(&detail.text);
            label.fields["args"]["2"] = detail.fields;
        }
    }
    let mut row = actions::link(g, p, label.action("ability"));
    if stealth_only {
        row["message"] = json!({"kind":"stealth","change":amount});
    }
    row["dynamic"] = "pump".into();
    row["terms"] = terms;
    if let Some(kind) = counter {
        row["message"] = json!({"kind":"counterPump","type":kind});
    } else {
        row["creditCost"] = cost.into();
    }
    let can_help = pump_can_help(g, p);
    if can_help
        && !stealth_only
        && let Some(r) = &g.run
        && let Some(ice) = r.ice
        && let Some(plan) = run::break_plan(g, p.uid)
    {
        row["breakQuote"] = quote(
            g,
            r,
            p.uid,
            json!({
                "ice":g.uid(ice), "boost":plan.boost,
                "price":plan.price, "per":break_count(plan.per),
            }),
            plan.max,
        );
        if let Some(kind) = counter {
            row["breakQuote"]["counterBoost"] = json!({"type":kind,"count":plan.times});
        }
        if let Some(mode) = definition(p.id).and_then(|d| d.break_mode) {
            row["breakMode"] = mode.id.into();
        }
        if let Some((kind, n)) = plan.payment.counter() {
            row["breakQuote"]["breakCounter"] = json!({"type":kind,"count":n});
        }
    }
    if !can_help && !run::combined_movement(g) {
        row["secondary"] = true.into();
    }
    row
}

fn counter_cost(n: usize, kind: &str) -> Message {
    let key = match (kind, n) {
        ("power", 1) => "{n} power counter",
        ("power", _) => "{n} power counters",
        (_, 1) => "{n} virus counter",
        _ => "{n} virus counters",
    };
    Message {
        text: key.replace("{n}", &n.to_string()),
        fields: json!({"key":key,"args":{"n":n}}),
    }
}

fn noncredit(g: &Game, r: &run::Run, p: &Piece, plan: run::BreakPlan) -> Value {
    let Some(ice) = r.ice else { return Value::Null };
    let live = eligible(r);
    let count = plan.max.min(usize::from(plan.per));
    let effect = if count == 1 {
        number("Break {0}", 1)
    } else {
        number("Break up to {0}", count as i64)
    };
    let cost = match plan.payment {
        BreakPayment::Power(n) => counter_cost(usize::from(n), "power"),
        BreakPayment::Virus(n) => counter_cost(usize::from(n), "virus"),
        BreakPayment::TrashSelf => msg("Trash this card"),
        BreakPayment::OncePerEncounter => number("{0}₡", plan.price),
        BreakPayment::Credits => return Value::Null,
    };
    let terms = json!({"effect":effect.fields,"cost":cost.fields});
    let mut row = effect.join(" · ", cost).action("ability");
    if let Some(mode) = definition(p.id).and_then(|d| d.break_mode) {
        row["breakMode"] = mode.id.into();
        row["abilityMode"] = mode.id.into();
        if let Some(order) = mode.order {
            row["abilityOrder"] = order.into();
        }
    }
    row["terms"] = terms;
    row["breakCount"] = count.into();
    row["breakQuote"] = quote(
        g,
        r,
        p.uid,
        json!({"ice":g.uid(ice),"boost":0,"price":plan.price,"per":plan.per}),
        plan.max,
    );
    match plan.payment {
        BreakPayment::Power(n) | BreakPayment::Virus(n) => {
            let kind = if matches!(plan.payment, BreakPayment::Power(_)) {
                "power"
            } else {
                "virus"
            };
            row["breakQuote"]["breakCounter"] = json!({"type":kind,"count":n});
            if plan.max == live.len() {
                row["fullBreakActivation"] = true.into();
            }
        }
        BreakPayment::OncePerEncounter => {
            row["creditCost"] = plan.price.into();
            row["breakQuote"]["price"] = 0.into();
            let price = number("{0}₡", plan.price);
            row["breakQuote"]["otherCost"] = price.text.into();
            row["breakQuote"]["otherCostMessage"] = price.fields;
        }
        BreakPayment::TrashSelf => {
            row["breakQuote"]["per"] = count.into();
            row["breakQuote"]["otherCost"] = "Trash this card".into();
            row["breakQuote"]["otherCostMessage"] = msg("Trash this card").fields;
        }
        BreakPayment::Credits => {}
    }
    actions::link(g, p, row)
}

fn activate(g: &Game, r: &run::Run, source: Uid, price: i16, per: u8, clicks: u8) -> Value {
    let Some(p) = g.piece(source) else {
        return Value::Null;
    };
    let Some(ice) = r.ice else { return Value::Null };
    if source != ice
        && definition(p.id)
            .and_then(|d| d.breaker)
            .is_some_and(|b| b.payment != BreakPayment::Credits)
        && let Some(plan) = run::break_plan(g, source)
    {
        return noncredit(g, r, p, plan);
    }
    let live = eligible(r);
    let fixed = per > 1 && run::breaker(g, p.id).is_some_and(|b| b.fixed_batch);
    let per = break_count(per);
    let effect = match per {
        _ if fixed => number("Break {0}", per),
        999 => msg("Break any number"),
        1 => number("Break {0}", per),
        _ => number("Break up to {0}", per),
    };
    let cost = if clicks > 0 {
        number("{0}[click]", clicks)
    } else {
        number("{0}₡", price)
    };
    let terms = json!({"effect":effect.fields,"cost":cost.fields});
    let (mut row, affordable) = if clicks > 0 {
        let key = if clicks == 1 {
            "{n} click"
        } else {
            "{n} clicks"
        };
        let label = Message {
            text: key.replace("{n}", &clicks.to_string()),
            fields: json!({"key":key,"args":{"n":clicks}}),
        };
        (
            effect.join(" · ", label).action("runner-ability"),
            usize::from(g.runner.clicks / clicks),
        )
    } else {
        let mut row = effect.join(" · ", cost).action(if source == ice {
            "runner-ability"
        } else {
            "ability"
        });
        row["creditCost"] = price.into();
        if source != ice {
            row["secondary"] = (live.len() == 1).into();
        }
        (
            row,
            if price > 0 {
                (crate::pay::ability(g, source) / price) as usize
            } else {
                live.len()
            },
        )
    };
    let max = live
        .len()
        .min(affordable * usize::from(per))
        .min(g.break_limits(source).total);
    if source != ice && max == live.len() {
        row["fullBreakActivation"] = true.into();
    }
    row["terms"] = terms;
    row["breakCount"] = per.into();
    row["breakQuote"] = quote(
        g,
        r,
        source,
        json!({"ice":g.uid(ice),"boost":0,"price":price,"per":per}),
        max,
    );
    if fixed {
        row["breakQuote"]["fixedBatch"] = true.into();
    }
    if clicks > 0 {
        row["breakQuote"]["clicks"] = clicks.into();
    }
    actions::link(g, p, row)
}

pub(super) fn mode(label: Message, id: &str) -> Value {
    let mut row = label.action("choice");
    row["mode"] = id.into();
    row["pickPurpose"] = "mode".into();
    row
}

fn access_action(g: &Game, a: Choice) -> Value {
    use Choice::*;
    match a {
        TrashWithVirus(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let grip = g
                .accessed_card()
                .and_then(|target| g.piece(target))
                .map_or(0, |target| g.trash_grip(target));
            let label = msg("Trash this card").join(" · ", number("{0} virus", 1));
            let mut row = Message::series(std::iter::once(label).chain(return_grip(grip)))
                .expect("trash tool")
                .action("choice");
            row["access"] = "trash".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            let verb = Message::series(std::iter::once(msg("Trash")).chain(return_grip(grip)))
                .expect("trash verb");
            row["pickVerbMessage"] = verb.fields;
            row["pickVerb"] = verb.text.into();
            row
        }
        TrashWithGrip { uid, count } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let target = g.accessed_card().and_then(|uid| g.piece(uid));
            let locked = target.is_some_and(|p| g.runner_trash_blocked(p));
            let grip = target.map_or(0, |p| g.trash_grip(p));
            let label = if locked {
                "{0} · trash 2 cards from grip only"
            } else {
                "{0} · trash 2 cards from grip to trash this card"
            };
            let mut row = Message::series(
                std::iter::once(nested(label, printed(p.id))).chain(return_grip(grip)),
            )
            .expect("trash tool")
            .action("choice");
            row["access"] = if locked { "ability" } else { "trash" }.into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            if !locked {
                let verb = msg(&format!("Trash this + {count} from grip"));
                let verb = Message::series(std::iter::once(verb).chain(return_grip(grip)))
                    .expect("trash verb");
                row["pickVerbMessage"] = verb.fields;
                row["pickVerb"] = verb.text.into();
            }
            row
        }
        TrashToDraw { uid, count } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let grip = g
                .accessed_card()
                .and_then(|uid| g.piece(uid))
                .map_or(0, |p| g.trash_grip(p));
            let label = nested(
                &format!("Trash {{0}} to trash this card and draw {count}"),
                printed(p.id),
            );
            let mut row = Message::series(std::iter::once(label).chain(return_grip(grip)))
                .expect("trash tool")
                .action("choice");
            row["access"] = "trash".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            let verb = msg(&format!("Trash both · draw {count}"));
            let verb = Message::series(std::iter::once(verb).chain(return_grip(grip)))
                .expect("trash verb");
            row["pickVerbMessage"] = verb.fields;
            row["pickVerb"] = verb.text.into();
            row
        }
        Leave | Steal | Trash(_) => {
            let (mut row, kind) = match a {
                Leave => (msg("Leave card").action("choice"), "leave"),
                Steal => {
                    let Some(p) = g.accessed_card().and_then(|uid| g.piece(uid)) else {
                        return Value::Null;
                    };
                    let q = g.steal_quote(p);
                    let cost = q.fee;
                    let title = nested("Steal {0}", printed(p.id));
                    let label = Message::series(std::iter::once(title).chain(q.prices()))
                        .expect("steal label");
                    let mut row = label.action("choice");
                    row["creditCost"] = cost.into();
                    if cost > 0 && crate::pay::ordinary(g) == g.runner.credits {
                        row["poolAfter"] = (g.runner.credits - cost).into();
                    }
                    (row, "steal")
                }
                Trash(cost) => {
                    let grip = g
                        .accessed_card()
                        .and_then(|uid| g.piece(uid))
                        .map_or(0, |p| g.trash_grip(p));
                    let mut row = Message::series(
                        [msg("Trash"), number("{0}₡", cost)]
                            .into_iter()
                            .chain(return_grip(grip)),
                    )
                    .expect("trash price")
                    .action("choice");
                    row["creditCost"] = cost.into();
                    if cost > 0
                        && crate::pay::trash(g) == g.runner.credits
                        && cost <= g.runner.credits
                    {
                        row["poolAfter"] = (g.runner.credits - cost).into();
                    }
                    (row, "trash")
                }
                _ => unreachable!(),
            };
            row["access"] = kind.into();
            row
        }
        _ => Value::Null,
    }
}

pub(super) fn choice(g: &Game, a: Choice) -> Value {
    if g.run.is_none() && g.accessed_card().is_some() {
        return access_action(g, a);
    }
    use Choice::*;
    if let Pump { uid, cost, amount } = a {
        return g
            .piece(uid)
            .map_or(Value::Null, |p| pump(g, p, cost, amount));
    }
    let Some(r) = g.run.as_ref() else {
        return Value::Null;
    };
    match a {
        Pump { .. } => unreachable!(),
        FullBreak { uid, cost, boost } => {
            let Some(ice) = r.ice.and_then(|id| g.piece(id)) else {
                return Value::Null;
            };
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let base = nested("Fully break {0}", printed(ice.id));
            let mut row = if let Some(b) = definition(p.id).and_then(|d| d.breaker)
                && let Some((kind, n)) = b.payment.counter()
            {
                let count = eligible(r).len().div_ceil(usize::from(b.break_count)) * usize::from(n);
                let label = if cost > 0 {
                    base.priced(cost).join(" + ", counter_cost(count, kind))
                } else {
                    base.join(" · ", counter_cost(count, kind))
                };
                let mut row = label.action("dynamic-ability");
                row["creditCost"] = cost.into();
                row["breakCounter"] = json!({"type":kind,"count":count});
                row
            } else if let Some(kind) = definition(p.id)
                .and_then(|d| d.breaker)
                .and_then(|b| b.pump.counter())
                && let Some(plan) = run::break_plan(g, uid)
                && plan.times > 0
            {
                let mut row = base
                    .priced(cost)
                    .join(" + ", counter_cost(plan.times as usize, kind))
                    .action("dynamic-ability");
                row["creditCost"] = cost.into();
                row["counterBoost"] = json!({"type":kind,"count":plan.times});
                row
            } else {
                actions::priced("dynamic-ability", base, cost)
            };
            row["dynamic"] = "auto-pump-and-break".into();
            if let Some(mode) = definition(p.id).and_then(|d| d.break_mode) {
                row["breakMode"] = mode.id.into();
            }
            if boost != 0 {
                row["boostCredits"] = boost.into();
            }
            actions::link(g, p, row)
        }
        Alternate { uid, cost } => {
            let mut row = activate(g, r, uid, cost, 1, 0);
            if let Some(fields) = row.as_object_mut() {
                fields.remove("secondary");
            }
            row
        }
        Break { uid, cost, count } => {
            let mut row = activate(g, r, uid, cost, count, 0);
            if let Some(p) = g.piece(uid)
                && g.preferred_break(p).is_some()
                && let Some(fields) = row.as_object_mut()
            {
                fields.remove("breakQuote");
                fields.remove("fullBreakActivation");
            }
            row
        }
        ClickBreak(cost) => r.ice.map_or(Value::Null, |uid| {
            let per = g
                .piece(uid)
                .and_then(|p| definition(p.id)?.ice)
                .map_or(1, |text| text.break_count);
            activate(g, r, uid, 0, per, cost)
        }),
        CreditBreak(cost) => r
            .ice
            .map_or(Value::Null, |uid| activate(g, r, uid, cost, 1, 0)),
        Sub(i) => {
            let Some(ice) = r.ice.and_then(|uid| g.piece(uid)) else {
                return Value::Null;
            };
            let Some(sub) = run::live_subroutines(g, ice).nth(i) else {
                return Value::Null;
            };
            let mut row = cards::displayed_sub(g, ice, i, sub);
            row["kind"] = "choice".into();
            row["subIndex"] = i.into();
            row
        }
        Done => msg("Done").action("choice"),
        JackOut => msg("Jack out").action("jack-out"),
        Redirect(target) => r
            .redirect_rule(g)
            .and_then(|route| route.choice(target))
            .map_or(Value::Null, |c| mode(msg(c.label), c.mode)),
        Pay(n) if matches!(r.phase, Window::CorpContinue | Window::PayOrTrash) => {
            let mut row = mode(number("Pay {0}₡", n), "pay");
            row["creditCost"] = n.into();
            row
        }
        Pay(_) | EndRun if run::advanced_toll(g).is_some() => {
            let label = match a {
                EndRun => msg("End the run"),
                Pay(0) => msg("Continue run"),
                Pay(n) => number("Pay {0}₡", n),
                _ => unreachable!(),
            };
            let mut row = label.action("choice");
            row["answer"] = matches!(a, Pay(_)).into();
            row
        }
        Pay(n) => payment(n),
        Resolve(penalty) => {
            use trace7_cards::ice::Penalty;
            let (label, risk) = match penalty {
                Penalty::EndRun => (msg("End the run"), json!({"end":"run"})),
                Penalty::Tag => (msg("Take 1 tag"), json!({"tag":true})),
                Penalty::NetDamage(n) => {
                    (msg(&format!("Suffer {n} net damage")), json!({"damage":n}))
                }
            };
            let mut row = mode(label, "resolve");
            row["subEffect"] = risk;
            row
        }
        Spend(n) => {
            let key = if n == 1 { "{n} click" } else { "{n} clicks" };
            let amount = Message {
                text: key.replace("{n}", &n.to_string()),
                fields: json!({"key":key,"args":{"n":n}}),
            };
            let name = if matches!(r.phase, Window::IceToll | Window::EncounterToll) {
                "spend"
            } else {
                "click"
            };
            let mut row = mode(nested("Spend {0}", amount), name);
            row["terms"]["effect"] = nested("Spend {0}", number("{0}[click]", n)).fields;
            row["clickCost"] = n.into();
            row
        }
        TakeTags(n) => tag(n),
        EndRun if r.phase == Window::SelectTrash => {
            let mut row = mode(msg("End the run"), "decline");
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "trash".into();
            row
        }
        EndRun => {
            let mut row = mode(msg("End the run"), "end");
            if matches!(
                r.phase,
                Window::SufferDamage | Window::Enter | Window::TrashProgram | Window::CorpContinue
            ) {
                row["subEffect"] = json!({"end":"run"});
            }
            row
        }
        TakeDamage(n) => {
            let mut row = mode(msg(&format!("Suffer {n} net damage")), "damage");
            row["subEffect"] = json!({"damage":n});
            row
        }
        Mill(n) => mode(
            msg(&format!("Trash the top {n} cards of the stack.")),
            "stack",
        ),
        TrashProgram
            if r.trash
                .is_some_and(|t| matches!(t.alternative, TrashChoice::Mill(_))) =>
        {
            mode(msg("Trash a program"), "program")
        }
        TrashProgram => {
            let Some(name) = alternate_target(r) else {
                return mode(msg("Trash 1 program"), "trash");
            };
            let mut row = mode(
                nested("Trash 1 installed {0} · No target", msg(name)),
                "trash",
            );
            row["message"] = json!({"kind":"noTarget","type":name});
            row["terms"] = json!({
                "effect":nested("Trash an installed {0}",msg(name)).fields,
                "detail":msg("No target").fields
            });
            row
        }
        TrashOwn => {
            let mut row = mode(msg("Trash an installed Runner card"), "trash");
            row["subEffect"] = json!({"trash":true});
            row
        }
        CoreDamage(offer) => {
            let mut row = match offer {
                trace7_cards::ice::CoreOffer::Deal(_) => mode(msg("Do 1 core damage"), "damage"),
                trace7_cards::ice::CoreOffer::Suffer => mode(msg("Take 1 core damage"), "core"),
            };
            row["subEffect"] = json!({"damage":1,"core":true});
            row
        }
        InstallIce(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = actions::select(g, p, "install");
            row["fixedServer"] = r.server.as_str().into();
            row["installCost"] = 0.into();
            if let Some(ice) = r.ice {
                row["serverInstall"] = json!({"server":r.server,"zone":"ice","minimum":0,"cost":0,"inwardFrom":g.uid(ice)});
            }
            row
        }
        Decline => {
            let mut row = msg("Decline").action("choice");
            row["mode"] = "decline".into();
            row["defaultDecline"] = true.into();
            let purpose = match r.phase {
                Window::InwardInstall | Window::Install => Some("install"),
                Window::Pick(trace7_cards::ice::Pick::ShuffleIntoDeck) => Some("recycle"),
                Window::Pick(trace7_cards::ice::Pick::ReturnToDeck) => Some("returnToDeck"),
                _ => None,
            };
            if let Some(purpose) = purpose {
                row["pickPurpose"] = purpose.into();
            }
            row
        }
        Root(uid) | Archives(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = pending::target(g, p, "choice", "access");
            row["cardPick"] = true.into();
            if matches!(a, Archives(_)) && p.faceup {
                row["pickByTitle"] = true.into();
                if p.id.card().kind == Kind::Agenda {
                    let q = g.steal_quote(p);
                    if r.locked {
                        row["pickVerb"] = "Access · can’t steal".into();
                    } else if q.taxes.net == 0 && q.taxes.clicks == 0 {
                        let hint = match (q.fee, q.printed_price()) {
                            (0, Some(price)) => Some(nested("Access · {0} to steal", price)),
                            (cost, None) if cost > 0 => {
                                Some(number("Access · {0}₡ to steal", cost))
                            }
                            _ => None,
                        };
                        if let Some(hint) = hint {
                            row["pickVerb"] = hint.text.into();
                            row["pickVerbMessage"] = hint.fields;
                        }
                    }
                }
            }
            row
        }
        Central => {
            let mut row = msg(if r.breach_server() == "hq" {
                "Random card from HQ"
            } else {
                "Next card from R&D"
            })
            .action("choice");
            row["pickPurpose"] = "access".into();
            row
        }
        TrashWithVirus(_)
        | TrashWithGrip { .. }
        | TrashToDraw { .. }
        | Leave
        | Steal
        | Trash(_) => access_action(g, a),
        Order(uid) => {
            let Some((_, event)) = r.pending_order().find(|(id, _)| *id == uid) else {
                return Value::Null;
            };
            g.piece(uid).map_or(Value::Null, |p| {
                pending::order_entry(
                    g,
                    p,
                    event,
                    r.order_key(),
                    r.pending_order().map(|(id, _)| id),
                )
            })
        }
    }
}

pub(super) fn payment(n: i16) -> Value {
    let key = if n == 1 { "{n} credit" } else { "{n} credits" };
    let price = Message {
        text: key.replace("{n}", &n.to_string()),
        fields: json!({"key":key,"args":{"n":n}}),
    };
    let mut row = mode(nested("Pay {0}", price), "pay");
    row["terms"]["effect"] = number("Pay {0}₡", n).fields;
    row["creditCost"] = n.into();
    row
}
pub(super) fn tag(n: u8) -> Value {
    let label = if n == 1 {
        msg("Take 1 tag")
    } else {
        number("Take {0} tags", n)
    };
    let mut row = mode(label, "take-tag");
    row["subEffect"] = json!({"tag":true});
    row
}
