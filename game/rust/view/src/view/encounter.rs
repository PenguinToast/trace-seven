//! Run positions, access audience and legal interaction quotes.
use super::*;
use run::{Choice, Window};
use trace7_cards::{
    ApproachOffer,
    ice::{BreakLimit, BreakPayment, OnDecline, TrashChoice, TrashPrompt, TrashTarget},
};

/// The two printed interfaces must remain distinguishable even when their
/// rates match and only one is currently enabled.
pub fn interface_detail(id: PrintId, class: trace7_cards::Class) -> Option<Value> {
    let d = definition(id)?;
    if d.alternate_break?.class == d.breaker?.class {
        return None;
    }
    Some(msg(class.subtype()?).fields)
}

fn alternate_target(r: &run::Run) -> Option<&'static str> {
    let rule = r
        .trash
        .filter(|rule| rule.alternative.prompt() == TrashPrompt::NameTarget)?;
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
            fields: json!({"key":"Can’t {0} · {1} requires {2} cards in your grip.",
                "args":{"0":action.fields,"1":source.fields,"2":count}}),
        })
    } else {
        let cost = number("{0} random cards from your grip", count);
        Some(Message {
            fields: json!({"key":"{0} · To {1}, put {2} on the bottom of your stack.",
                "args":{"0":source.fields,"1":action.fields,"2":cost.fields}}),
        })
    }
}

fn trash_terms(g: &Game, p: &Piece, cost: i16) -> Option<Message> {
    let count = g.trash_grip(p);
    let short = usize::from(count) > g.runner.hand.len();
    let grip = if count > 0 {
        grip_reason("trash", &[p.id], count, short)
    } else {
        None
    };
    let price = crate::pay::shortfall(g, crate::pay::Purpose::Trash, cost).map(|short| {
        let reason = Message::from_text(
            trace7_cards::ability::Text::Numbers(
                "Trash costs {0}₡ · {1}₡ available.",
                cost.into(),
                short.available.into(),
            ),
            None,
        );
        if let Some(id) = short.pool_lock {
            printed(id)
                .join(" · ", msg("Credit pool locked"))
                .join("\n", reason)
        } else {
            reason
        }
    });
    grip.into_iter().chain(price).reduce(|a, b| a.join(" ", b))
}

/// Disabled actions are projected only after the active Runner has
/// seen the matching card. Do not inspect another copy by its title.
pub fn trash_shortfall(game: &Game, expected: PrintId) -> Option<(Value, Value)> {
    if !game.access_decision() {
        return None;
    }
    let p = game.piece(game.accessed_card()?)?;
    if p.id != expected
        || game.runner_trash_blocked(p)
        || game.corp.discard.iter().any(|q| q.uid == p.uid)
    {
        return None;
    }
    let cost = game.trash_cost(p)?;
    let count = game.trash_grip(p);
    let short = usize::from(count) > game.runner.hand.len();
    if !short && cost <= crate::pay::trash(game) {
        return None;
    }
    let reason = trash_terms(game, p, cost)?;
    let price = Message::series(std::iter::once(number("{0}₡", cost)).chain(return_grip(count)))?;
    Some((price.fields, reason.fields))
}

fn steal_clicks(n: u8) -> Message {
    if n == 1 {
        msg("spend 1 click")
    } else {
        number("spend {0} clicks", n)
    }
}

trait Price {
    fn printed_price(&self) -> Option<Message>;
    fn prices(&self) -> impl Iterator<Item = Message>;
}

impl Price for run::StealQuote {
    fn printed_price(&self) -> Option<Message> {
        if let Some(key) = self.card_cost {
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
}
/// Use the same cost parts as the enabled access option.
pub fn cost_message(quote: &run::StealQuote) -> Option<Value> {
    Message::series(quote.prices()).map(|m| m.fields)
}

fn steal_shortfall(fee: i16, available: i16) -> Message {
    Message::from_text(
        trace7_cards::ability::Text::Numbers(
            "Can’t steal · need {0}₡ · {1}₡ available.",
            fee.into(),
            available.into(),
        ),
        None,
    )
}

fn restriction(id: PrintId, rule: &run::Restriction) -> Message {
    use run::Restriction::*;
    let prohibited = || {
        let verb = if id.card().kind == Kind::Agenda {
            "steal"
        } else {
            "trash"
        };
        nested("You can’t {0} this card on this access.", msg(verb))
    };
    match rule {
        Run(source) => nested(
            "{0} prevents stealing and trashing this run.",
            printed(*source),
        ),
        Access(source) => nested(
            "{0} prevents stealing or trashing this agenda on this access.",
            printed(*source),
        ),
        Copies(source) => {
            let source = printed(*source);
            let card = printed(id);
            let key = "{0} protects every copy of {1} for the rest of the run.";
            Message {
                fields: json!({"key":key,"args":{"0":source.fields,"1":card.fields}}),
            }
        }
        Prohibited => prohibited(),
        AdditionalCost => definition(id)
            .and_then(|d| {
                if let Some((key, _)) = d.steal_trash {
                    Some(msg(key))
                } else if let Some((_, key)) = d.steal_shuffle {
                    Some(msg(key))
                } else if d.steal_net > 0 {
                    Some(number("{0} net damage", d.steal_net))
                } else {
                    (d.steal_clicks > 0).then(|| steal_clicks(d.steal_clicks))
                }
            })
            .map_or_else(prohibited, |cost| {
                nested("Can’t steal · you must {0}.", cost)
            }),
        Credits { fee, available } => steal_shortfall(*fee, *available),
        Grip {
            sources,
            count,
            short,
        } => grip_reason("steal", sources, *count, *short).unwrap_or_else(prohibited),
        Fee { sources, amount } => {
            let Some(source) = Message::series_with(", ", sources.iter().copied().map(printed))
            else {
                return prohibited();
            };
            let key = "{0} · +{1}₡ to steal.";
            Message {
                fields: json!({"key":key,"args":{"0":source.fields,"1":amount}}),
            }
        }
    }
}

fn blocked(id: PrintId, reasons: &[run::Restriction]) -> Message {
    Message::series_with(" ", reasons.iter().map(|rule| restriction(id, rule)))
        .unwrap_or_else(|| restriction(id, &run::Restriction::Prohibited))
}

pub fn steal_declined(id: PrintId, restrictions: &[run::Restriction]) -> Value {
    if restrictions.is_empty() {
        json!({"key":"Runner declines to pay to steal {card}", "args":{"card":printed(id).fields}})
    } else {
        printed(id).join(" · ", blocked(id, restrictions)).fields
    }
}

fn prior_view(prior: &run::PriorAccess) -> Value {
    use crate::Location;
    use run::AccessResult::*;
    let id = prior.id;
    let mut summary = match &prior.result {
        Left(Location::Installed(Some(root))) => nested("Left in {0} root", server(root)),
        Left(Location::Hand) => msg("Left in HQ"),
        Left(Location::Deck) => msg("Left in R&D"),
        Left(Location::Discard) => msg("Left in Archives"),
        Left(_) => msg("Left in place"),
        Blocked(rules) => blocked(id, rules),
        Stolen => msg("Stolen"),
        Accessed => msg("Accessed"),
        Hosted(host) => nested("Hosted on {0}", printed(*host)),
        Trashed(Some(tool)) => nested("Trashed with {0}", printed(*tool)),
        Trashed(None) => msg("Trashed to Archives"),
    };
    if prior.paid > 0 {
        summary = summary.join(" · ", number("paid {0}₡", prior.paid));
    }
    json!({"id":id.name(),"index":prior.index,"summaryMessage":summary.fields})
}

impl Board<'_> {
    pub(super) fn access_hint(&self, p: &Piece, v: &mut DecisionView) {
        let g = self.g;
        if self.seat != Side::Runner || !g.access_decision() || g.accessed_card() != Some(p.uid) {
            return;
        }
        let explain = |v: &mut DecisionView| {
            let reason = restriction(p.id, &g.access_restriction(p));
            v.selection.hint =
                Message::series_with(" ", std::iter::once(reason).chain(v.selection.hint.take()));
        };
        if p.id.card().kind == Kind::Agenda {
            let q = g.steal_quote(p);
            if g.runner_trash_blocked(p) || g.cannot_steal(p, &q.taxes) {
                return explain(v);
            }
            let count = q.taxes.grip;
            let grip = grip_reason(
                "steal",
                &q.taxes.grip_prints(),
                count,
                usize::from(count) > g.runner.hand.len(),
            );
            let money = (q.fee > q.available).then(|| steal_shortfall(q.fee, q.available));
            let missing = q.clicks > g.runner.clicks
                || q.missing_target
                || q.net > 0 && usize::from(q.net) + usize::from(count) > g.runner.hand.len();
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
                v.selection.hint = Some(hint);
            }
        } else if !g.corp.discard.iter().any(|q| q.uid == p.uid)
            && let Some(cost) = g.trash_cost(p)
        {
            if g.runner_trash_blocked(p) {
                return explain(v);
            }
            if let Some(hint) = trash_terms(g, p, cost) {
                v.selection.hint = Some(hint);
            }
        }
    }

    pub(super) fn run(
        &self,
        run: &mut RunView,
        v: &mut DecisionView,
        live: &run::Run,
        access: Option<&Piece>,
    ) {
        let g = self.g;
        let r = live.displayed();
        let encounter = live.displayed_encounter();
        let passed =
            matches!(r.displayed_phase(), Window::Movement | Window::JackOut) && r.ice.is_some();
        let ahead = r.ice_ahead(g);
        let reached = r.successful
            || matches!(
                r.phase,
                Window::Success
                    | Window::Breach
                    | Window::Access
                    | Window::SelectAccess
                    | Window::RootFee { .. }
            );
        let credits = r.displayed_credits(g);
        let mut state = json!({"server":r.server,"position":r.position,"phase":live.displayed_phase().name(),"credits":credits,
            "traversal":{"iceAhead":ahead,"reached":reached}});
        if r.prevented_stop {
            state["preventedStop"] = true.into();
        }
        if let Some(ice) = r
            .bypassed
            .filter(|uid| Some(*uid) == r.ice && passed)
            .and_then(|uid| g.piece(uid))
        {
            state["traversal"]["bypassed"] = g.handle(ice).into();
        }
        if let Some(ice) = encounter.ice.and_then(|uid| g.piece(uid)) {
            state["ice"] = g.handle(ice).into();
            if encounter.temporary_ice().is_some() {
                state["temporaryIce"] = self.face(ice, Zone::Installed);
            }
        }
        if let Some(p) = r.source.and_then(|uid| g.public_piece(uid)) {
            run.source = json!({"id":p.id.name(),"uid":g.handle(p)});
        }
        if (r.replaced
            || r.single_access
            || r.phase == Window::OtherRoot
            || crate::resource::replacing(g))
            && let Some(source) = r.replacement_source().or_else(|| {
                r.source
                    .and_then(|uid| g.piece(uid))
                    .map(crate::Source::from)
            })
        {
            state["replacement"] = json!({"server":r.server,"source":{"uid":g.journal_handle(source),"id":source.print.name()}});
            if r.phase != Window::RunEnd {
                state["phase"] = "success".into();
            }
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
        if r.access_blocked() {
            state["noAccess"] = true.into();
        }
        if r.off_run() {
            state["traversal"] = Value::Null;
        }
        if !live.single_access || !live.off_run() {
            run.current = state;
        }
        let r = live;
        if self.seat == Side::Runner
            && self.seat == g.side
            && g.phase == Phase::Run
            && g.funding.is_none()
            && g.prevention.is_none()
            && !r.single_access
            && r.direct_accesses.is_none()
            && let Some(prior) = r.prior_access.as_deref()
            && (r.phase == Window::SelectAccess
                || (r.phase == Window::Access && prior.index < r.index && access.is_some()))
        {
            run.prior_access = prior_view(prior);
        }
        if let Some(p) = access
            && self.seat == g.side
            && g.phase == Phase::Run
            && r.phase == Window::Access
        {
            self.access_hint(p, v);
            let mut focus = self.face(p, Zone::Revealed);
            if !p.rezzed && !p.faceup && g.installed().any(|q| q.uid == p.uid) {
                focus["facedown"] = true.into();
            }
            v.focus = focus;
            nested("Access · {0}", printed(p.id)).prompt(v);
        }
        // A replacement breach can suspend while the Runner pays a cost.
        // Both sources are public. Only the payer sees the chosen cards.
        if g.phase == Phase::Run
            && r.phase == Window::GripCost
            && r.single_access
            && let Some(tool) = g.rig.iter().find(|p| p.faceup && Some(p.uid) == r.focus)
            && let Some(source) = r.source.and_then(|uid| g.piece(uid))
        {
            v.reaction = json!({"source":tool.id.name(), "parent":source.id.name()});
        }
        if self.seat != g.side || g.phase != Phase::Run {
            return;
        }
        if let Some(p) = self.visibility().approach_preview() {
            v.phase = Phase::Choice.name();
            v.early_choice = json!({"state":"open","id":p.id.name()});
            v.focus = self.face(p, Zone::Installed);
            match definition(p.id).and_then(|rule| rule.approach_offer()) {
                Some(ApproachOffer::AdvancedIce(_)) => {}
                Some(ApproachOffer::Runner { clicks, credits }) => {
                    let key = "Spend {0} clicks or pay {1}₡ to keep running?";
                    Message {
                        fields: json!({"key":key,"args":{"0":clicks,"1":credits}}),
                    }
                    .prompt(v);
                }
                Some(ApproachOffer::Corp { .. }) => corp_toll().prompt(v),
                _ if run::ice_preview(g).is_some() => {
                    behavior::question(g, p.uid, crate::Event::ApproachIce, v, None).prompt(v)
                }
                _ if r.source == Some(p.uid) => redirect(g, r, v),
                _ => (),
            }
        }
        if let Some(p) = r.focus.and_then(|uid| g.piece(uid)) {
            v.focus = self.focus(p);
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
            Window::OtherRoot => {
                msg("Access a card in the root of another server").prompt(v);
                let hint =
                    msg("If you find an agenda, you can’t steal or trash it on this access.");
                v.selection.hint = Some(hint);
            }
            Window::RootFee { price, .. } => {
                v.focus = self.face(&g.corp.identity, Zone::Identity);
                number("Pay {0}₡ to access this card?", price).prompt(v);
            }
            Window::AccessCost => {
                nested("Pay {0} for an extra access?", stealth(r.stealth)).prompt(v)
            }
            Window::Bypass if r.order_key().is_some() => {
                msg("Resolve which ability first?").prompt(v);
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
                        BypassPrompt::Ice(key) => {
                            let mut question = nested(key, printed(ice.id));
                            if r.bypass_quote(g).is_some_and(|q| q.last_power())
                                && let Some(p) = r.focus.and_then(|uid| g.piece(uid))
                            {
                                let warning = nested(
                                    "Spending the last counter removes {0} from the game.",
                                    printed(p.id),
                                );
                                question = question.join(" ", warning);
                            }
                            question
                        }
                        BypassPrompt::AmountAndIce(key) => {
                            let BypassCost::PerSubroutine(unit) = rule.cost else {
                                return;
                            };
                            let Some(n) = r.per_row(unit) else { return };
                            let label = printed(ice.id);
                            Message {
                                fields: json!({"key":key,"args":{"0":n,"1":label.fields}}),
                            }
                        }
                    };
                    question.prompt(v);
                }
            }
            Window::SelectAccess if r.direct_accesses.is_some() => msg("Access").prompt(v),
            Window::SelectAccess => {
                let next = r.index as i32 + 1;
                let label = if r.access_limit.is_none() && r.one_other.is_none() {
                    Message::from_text(
                        trace7_cards::ability::Text::Numbers(
                            "Choose access {0} of {1}",
                            next,
                            r.total.saturating_sub(g.deferred_archives_count()) as i32,
                        ),
                        None,
                    )
                } else {
                    number("Choose access {0}", next)
                };
                server(r.breach_server()).join(" · ", label).prompt(v);
                if let Some((_, source)) = r.one_other {
                    let hint = nested("{0} limits you to 1 other card.", printed(source));
                    v.selection.hint = Some(hint);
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
            Window::InstallAt
                if r.install_source == trace7_cards::ice::InstallFrom::FreeOtherIce =>
            {
                msg("Choose a server").prompt(v);
            }
            Window::InstallAt => {
                if let Some(p) = r.installing.and_then(|uid| g.piece(uid)) {
                    v.focus = self.face(p, Zone::Hand);
                    if r.install_source == trace7_cards::ice::InstallFrom::FreeProtectOther {
                        msg("Choose another server").prompt(v);
                    } else {
                        nested("Where should {0} be installed?", printed(p.id)).prompt(v);
                    }
                }
            }
            Window::CostCards => msg("Trash from HQ").prompt(v),
            Window::GripCost => {
                if let Some((count, selected)) = r.grip_progress()
                    && let Some(target) = run::viewed_access(g, self.seat)
                {
                    if count == 1 {
                        nested("Trash 1 from your grip to trash {0}", printed(target.id)).prompt(v);
                        return;
                    }
                    let prompt = number("Trash {0} cards from your grip", count);
                    let hint = if g.runner_trash_blocked(target) {
                        number("Trash {0} cards from your grip", count)
                    } else {
                        nested("Pay this cost to trash {0}.", printed(target.id))
                    };
                    v.selection.hint = Some(hint);
                    v.selection.picked(g, selected, count.into());
                    prompt.prompt(v);
                }
            }
            Window::CorpToll => corp_toll().prompt(v),
            Window::Pick(pick) => msg(pick.prompt()).prompt(v),
            Window::CopyIce(_) => msg("Choose ice").prompt(v),
            Window::CopyRow => msg("Choose a subroutine to resolve now").prompt(v),
            Window::SelectTrash => {
                if let Some(rule) = r.trash {
                    if rule.alternative.prompt() == TrashPrompt::ContinueRun {
                        msg("Trash to continue the run?").prompt(v);
                    } else if let Some(name) = alternate_target(r) {
                        nested("Trash a {0} or end the run", msg(name)).prompt(v);
                    } else if rule.alternative.prompt() == TrashPrompt::ShowAlternative {
                        msg(rule.prompt()).join(" / ", msg("End the run")).prompt(v);
                    } else if let trace7_cards::ice::TrashTarget::OneInstalledKind(kind) =
                        rule.target
                    {
                        nested("Trash one installed {0}", msg(kind.name())).prompt(v);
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
                if r.trash.is_none_or(|t| {
                    !matches!(
                        t.alternative,
                        TrashChoice::Before {
                            other: trace7_cards::ice::Mode::EndRun,
                            ..
                        }
                    )
                }) =>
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

fn redirect(g: &Game, r: &run::Run, v: &mut DecisionView) {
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
        fields: json!({"key":key,"args":{"n":cost}}),
    }
}

use crate::terms::BreakTerms;

pub(super) trait BreakQuote {
    fn attach(&self, terms: Value) -> Value;
    fn wire_capacity(&self) -> usize;
}

impl BreakQuote for crate::terms::BreakTerms {
    fn wire_capacity(&self) -> usize {
        self.rate.capacity(self.max.max(ANY_NUMBER))
    }

    fn attach(&self, mut terms: Value) -> Value {
        let selection = self;
        if selection.printed.len() > selection.limit {
            terms["native"] = json!(selection.printed);
            terms["nativeLimit"] = selection.limit.into();
        }
        terms["max"] = selection.max.into();
        terms["eligible"] = json!(selection.eligible);
        terms
    }
}

// Preserve the conventional "any number" quote on ordinary encounters.
// The browser divides selected rows by this value to price activations,
// so even the largest live selection must fit in one such activation.
pub(super) const ANY_NUMBER: usize = 999;

fn interface_terms(
    g: &Game,
    terms: trace7_cards::ice::Interface,
    pump: bool,
) -> (Message, Message, Option<Message>) {
    use trace7_cards::ice::InterfaceCost;
    let fee = g.interface_fee(terms, pump);
    let effect = number(
        if pump { "+{0} strength" } else { "Break {0}" },
        terms.amount,
    );
    let price = match terms.cost {
        InterfaceCost::Credits(_) => number("{0}₡", fee),
        other => {
            let trash = match other {
                InterfaceCost::TrashGrip(1) => msg("Trash a card from the grip"),
                InterfaceCost::TrashGrip(n) => number("Trash {0} cards from your grip", n),
                InterfaceCost::TrashInstalled => msg("Trash an installed Runner card"),
                _ => unreachable!(),
            };
            if fee == 0 {
                trash
            } else {
                Message {
                    fields: json!({"key":"{0}₡ + {1}", "args":{"0":fee,"1":trash.fields}}),
                }
            }
        }
    };
    let detail = if terms.end_run_only {
        Some(msg("End the run."))
    } else {
        terms.with_stealth.map(|n| {
            msg("stealth").join(
                " · ",
                number(
                    if pump {
                        "+{0} strength"
                    } else {
                        "Break up to {0}"
                    },
                    n,
                ),
            )
        })
    };
    (effect, price, detail)
}

pub fn interface_quote(game: &Game, terms: trace7_cards::ice::Interface, pump: bool) -> Value {
    let (effect, price, detail) = interface_terms(game, terms, pump);
    let mut fields = json!({"effect":effect.fields,"cost":price.fields});
    if let Some(message) = detail {
        fields["detail"] = message.fields;
    }
    fields
}

fn manual_interface(g: &Game, p: &Piece, pump: bool, selection: Option<&BreakTerms>) -> Value {
    use trace7_cards::ice::InterfaceCost;
    let Some(terms) = g.manual_interface(p.uid, pump) else {
        return Value::Null;
    };
    let (effect, price, detail) = interface_terms(g, terms, pump);
    let mut fields = json!({"effect":effect.fields,"cost":price.fields});
    let single = !pump && matches!(terms.cost, InterfaceCost::TrashGrip(_));
    let fee = g.interface_fee(terms, pump);
    let mut row = if single {
        effect.join(" · ", price.clone()).action("ability")
    } else {
        let desc = if let Some(detail) = &detail {
            fields["detail"] = detail.fields.clone();
            abilities::pair("{effect} · {detail}", "effect", &effect, "detail", detail)
        } else {
            effect
        };
        let mut label = abilities::pair("{cost} · {effect}", "cost", &price, "effect", &desc);
        if pump
            && !g
                .run
                .as_ref()
                .is_some_and(|r| r.phase == Window::EncounterIce)
        {
            let duration = msg(if g.pump_lasts(p.uid) {
                "this run"
            } else {
                "expires immediately"
            });
            fields["detail"] = match detail {
                Some(d) => d.join(" · ", duration.clone()).fields,
                None => duration.fields.clone(),
            };
            label = label.join(" · ", duration);
        }
        label.action("ability")
    };
    row["terms"] = fields;
    if g.manual_interface(p.uid, !pump).is_some() {
        row["abilityOrder"] = u8::from(pump).into();
    }
    if fee > 0 {
        row["creditCost"] = fee.into();
    }
    if pump {
        row["dynamic"] = "pump".into();
    } else {
        row["breakCount"] = terms.amount.into();
        if let Some(q) = selection
            && let Some(ice) = q.ice
        {
            row["breakQuote"] = q.attach(json!({
                    "ice":g.uid(ice), "boost":0, "price":q.rate.credits, "per":q.wire_capacity(),
                    "otherCostMessage":price.fields,
            }));
        }
    }
    actions::link(g, p, row)
}

fn combined_terms(g: &Game, p: &Piece, fixed: Option<(i16, i16)>) -> (Message, Value, i16) {
    let (base, boost) = fixed.unwrap_or_default();
    let extra = g.run_breaker_tax();
    let variable = |key: &'static str| Message {
        fields: json!({"key":key, "args":{"0":"X"}}),
    };
    let amount = |key| {
        if fixed.is_none() {
            variable(key)
        } else {
            number(key, boost)
        }
    };
    let effect = amount("+{0} strength").join(" · ", amount("Break up to {0}"));
    let price = if fixed.is_some() {
        number("{0}₡", base + extra)
    } else if extra > 0 {
        variable("{0}₡").join(" + ", number("{0}₡", extra))
    } else {
        variable("{0}₡")
    };
    let mut terms = json!({"effect":effect.fields,"cost":price.fields});
    let desc = if g
        .run
        .as_ref()
        .is_some_and(|r| r.phase == Window::EncounterIce)
    {
        effect
    } else {
        let detail = msg(if g.pump_lasts(p.uid) {
            "this run"
        } else {
            "expires immediately"
        });
        terms["detail"] = detail.fields.clone();
        abilities::pair("{effect} · {detail}", "effect", &effect, "detail", &detail)
    };
    let label = abilities::pair("{cost} · {effect}", "cost", &price, "effect", &desc);
    (label, terms, base.max(1).saturating_add(extra))
}

pub fn combined_pump_offer(game: &Game, p: &Piece, fixed: Option<(i16, i16)>) -> (Value, i16) {
    let (_, terms, fee) = combined_terms(game, p, fixed);
    (terms, fee)
}

/// The combined movement menu presents every boost in the foreground.
/// The underlying offer and its value to the player stay the same.
pub(super) fn secondary_boost(g: &Game, secondary: bool) -> bool {
    secondary && !run::combined_movement(g)
}

fn pump(g: &Game, p: &Piece, cost: i16, amount: i16, terms: &crate::terms::ActionTerms) -> Value {
    let mut row = pump_fields(g, p, cost, amount, terms);
    if let Some(order) = definition(p.id).and_then(|d| d.pump_order) {
        row["abilityOrder"] = order.into();
    }
    // A negative change weakens the ice rather than boosting the breaker.
    let secondary = if amount < 0 {
        terms.secondary
    } else {
        secondary_boost(g, terms.secondary)
    };
    if secondary {
        row["secondary"] = true.into();
    }
    row
}

fn pump_fields(
    g: &Game,
    p: &Piece,
    cost: i16,
    amount: i16,
    quote: &crate::terms::ActionTerms,
) -> Value {
    let selection = quote.breaks.as_ref();
    if g.manual_interface(p.uid, true).is_some() {
        return manual_interface(g, p, true, None);
    }
    if let Some(fixed) = definition(p.id).and_then(|d| {
        d.modifiers.iter().find_map(|m| match *m {
            trace7_cards::Modifier::BoostAndBreak { fixed } => Some(fixed),
            _ => None,
        })
    }) {
        let (label, terms, fee) = combined_terms(g, p, fixed);
        let mut row = actions::link(g, p, label.action("ability"));
        row["terms"] = terms;
        row["creditCost"] = fee.into();
        if let Some((ice, _, _)) = g.combined_break_target(p.uid) {
            row["encounterBreak"] = g.uid(ice).into();
            if quote.dynamic_ability == Some(crate::terms::DynamicAbility::Break) {
                row["breakCount"] = amount.max(1).into();
                return row;
            }
        }
        row["dynamic"] = "pump".into();
        return row;
    }
    if definition(p.id).is_some_and(|d| {
        d.modifiers
            .iter()
            .any(|m| matches!(m, trace7_cards::Modifier::MixedStealthPump { .. }))
    }) {
        let variable = |key: &'static str| Message {
            fields: json!({"key":key,"args":{"0":"X"}}),
        };
        let effect = if amount == 0 {
            variable("+{0} strength")
        } else {
            number("+{0} strength", amount)
        };
        let price = if cost == 0 {
            variable("{0}₡")
        } else {
            number("{0}₡", cost)
        };
        let mut detail = msg("Requires a stealth credit.");
        if g.run
            .as_ref()
            .is_none_or(|r| r.phase != Window::EncounterIce)
        {
            detail = detail.join(
                " · ",
                msg(if g.pump_lasts(p.uid) {
                    "this run"
                } else {
                    "expires immediately"
                }),
            );
        }
        let desc = abilities::pair("{effect} · {detail}", "effect", &effect, "detail", &detail);
        let label = abilities::pair("{cost} · {effect}", "cost", &price, "effect", &desc);
        let mut row = actions::link(g, p, label.action("ability"));
        row["terms"] = json!({"cost":price.fields,"effect":effect.fields,"detail":detail.fields});
        row["dynamic"] = "pump".into();
        row["creditCost"] = cost.max(1).into();
        return row;
    }
    if amount < 0 {
        let effect = number("This ice gets −{0} strength this encounter", -amount);
        let price = stealth(cost);
        let mut row = abilities::pair("{cost} · {effect}", "cost", &price, "effect", &effect)
            .action("ability");
        row["terms"] = json!({"effect":effect.fields, "cost":price.fields, "cue":"weaken"});
        row["message"] = json!({"kind":"stealth","change":amount});
        row["dynamic"] = "pump".into();
        row["creditCost"] = cost.into();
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
        let detail = msg(if g.pump_lasts(p.uid) {
            "this run"
        } else {
            "expires immediately"
        });
        terms["detail"] = detail.fields.clone();
        if stealth_only || counter.is_some() {
            label = label.join(" · ", detail)
        } else {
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
    if let Some(q) = selection
        && let Some(ice) = q.ice
        && let Some((times, boost, price, _)) = q.pump
    {
        row["breakQuote"] = q.attach(json!({
                "ice":g.uid(ice), "boost":boost,
                "price":price, "per":q.wire_capacity(),
        }));
        if let Some(kind) = counter {
            row["breakQuote"]["counterBoost"] = json!({"type":kind,"count":times});
        }
        if let Some(id) = definition(p.id).and_then(|d| d.break_mode?.id) {
            row["breakMode"] = id.into();
        }
        if let Some((kind, n)) = q.rate.payment.counter() {
            row["breakQuote"]["breakCounter"] = json!({"type":kind,"count":n});
        }
    }
    row
}

pub fn counter_message(n: usize, kind: &str) -> Value {
    counter_cost(n, kind).fields
}

pub(super) fn counter_cost(n: usize, kind: &str) -> Message {
    let key = match (kind, n) {
        ("power", 1) => "{n} power counter",
        ("power", _) => "{n} power counters",
        (_, 1) => "{n} virus counter",
        _ => "{n} virus counters",
    };
    Message {
        fields: json!({"key":key,"args":{"n":n}}),
    }
}

fn noncredit(g: &Game, p: &Piece, q: &BreakTerms) -> Value {
    let Some(ice) = q.ice else { return Value::Null };
    let count = q.per_activation();
    let plan = q.rate;
    let effect = if count == 1 {
        number("Break {0}", 1)
    } else {
        number("Break up to {0}", count as i64)
    };
    let cost = match plan.payment {
        BreakPayment::Power(n) => counter_cost(usize::from(n), "power"),
        BreakPayment::Virus(n) => counter_cost(usize::from(n), "virus"),
        BreakPayment::TrashSelf => msg("Trash this card"),
        BreakPayment::OncePerEncounter => number("{0}₡", plan.credits),
        BreakPayment::Credits => return Value::Null,
    };
    let surcharge = plan.payment.counter().is_some() && plan.credits > 0;
    let cost = if surcharge {
        Message {
            fields: json!({"key":"{0}₡ + {1}", "args":{"0":plan.credits, "1":cost.fields}}),
        }
    } else {
        cost
    };
    let terms = json!({"effect":effect.fields,"cost":cost.fields});
    let mut row = effect.join(" · ", cost).action("ability");
    if surcharge {
        row["creditCost"] = plan.credits.into();
    }
    if let Some(mode) = definition(p.id).and_then(|d| d.break_mode) {
        if let Some(id) = mode.id {
            row["breakMode"] = id.into();
            row["abilityMode"] = id.into();
        }
        if let Some(order) = mode.order {
            row["abilityOrder"] = order.into();
        }
    }
    row["terms"] = terms;
    row["breakCount"] = count.into();
    row["breakQuote"] =
        q.attach(json!({"ice":g.uid(ice),"boost":0,"price":plan.credits,"per":q.wire_capacity()}));
    match plan.payment {
        BreakPayment::Power(n) | BreakPayment::Virus(n) => {
            let kind = if matches!(plan.payment, BreakPayment::Power(_)) {
                "power"
            } else {
                "virus"
            };
            row["breakQuote"]["breakCounter"] = json!({"type":kind,"count":n});
            if q.full {
                row["fullBreakActivation"] = true.into();
            }
        }
        BreakPayment::OncePerEncounter => {
            row["creditCost"] = plan.credits.into();
            row["breakQuote"]["price"] = 0.into();
            let price = number("{0}₡", plan.credits);
            row["breakQuote"]["otherCostMessage"] = price.fields;
        }
        BreakPayment::TrashSelf => {
            row["breakQuote"]["per"] = count.into();
            row["breakQuote"]["otherCostMessage"] = msg("Trash this card").fields;
        }
        BreakPayment::Credits => {}
    }
    actions::link(g, p, row)
}

fn break_label(rate: crate::terms::BreakRate) -> Message {
    match rate.per {
        BreakLimit::Any => msg("Break any number"),
        BreakLimit::Fixed(n) if rate.fixed_batch || rate.exact || n == 1 => {
            number("Break {0}", n as i64)
        }
        BreakLimit::Fixed(n) => number("Break up to {0}", n as i64),
    }
}

fn activate(
    g: &Game,
    r: &run::Run,
    source: Uid,
    rate: crate::terms::BreakRate,
    terms: &crate::terms::ActionTerms,
) -> Value {
    let Some(p) = g.piece(source) else {
        return Value::Null;
    };
    let Some(ice) = r.ice else { return Value::Null };
    let selection = terms.breaks.as_ref();
    let rate = selection.map_or(rate, |q| q.rate);
    if let Some(q) = selection
        && rate.payment != BreakPayment::Credits
    {
        return noncredit(g, p, q);
    }
    let crate::terms::BreakRate {
        credits: price,
        clicks,
        fixed_batch: fixed,
        ..
    } = rate;
    let secondary = terms.secondary;
    let per = selection.map_or_else(
        || rate.capacity(r.subs.len().max(ANY_NUMBER)),
        BreakQuote::wire_capacity,
    );
    let effect = break_label(rate);
    let cost = if clicks > 0 {
        number("{0}[click]", clicks)
    } else {
        number("{0}₡", price)
    };
    let terms = json!({"effect":effect.fields,"cost":cost.fields});
    let mut row = if clicks > 0 {
        let key = if clicks == 1 {
            "{n} click"
        } else {
            "{n} clicks"
        };
        let label = Message {
            fields: json!({"key":key,"args":{"n":clicks}}),
        };
        effect.join(" · ", label).action("runner-ability")
    } else {
        let mut row = effect.join(" · ", cost).action(if source == ice {
            "runner-ability"
        } else {
            "ability"
        });
        row["creditCost"] = price.into();
        if source != ice {
            row["secondary"] = secondary.into();
        }
        row
    };
    row["terms"] = terms;
    row["breakCount"] = per.into();
    if let Some(q) = selection {
        if source != ice && q.full {
            row["fullBreakActivation"] = true.into();
        }
        row["breakQuote"] = q.attach(json!({"ice":g.uid(ice),"boost":0,"price":price,"per":per}));
        if fixed {
            row["breakQuote"]["fixedBatch"] = true.into();
        }
        if clicks > 0 {
            row["breakQuote"]["clicks"] = clicks.into();
        }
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
        RemoveAccess { uid, cost } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = msg("Remove from game")
                .join(" · ", number("{0}₡", cost))
                .action("choice");
            row["access"] = "ability".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            row
        }
        TrashWithStealth { uid, cost } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let grip = g
                .accessed_card()
                .and_then(|id| g.piece(id))
                .map_or(0, |target| g.trash_grip(target));
            let name = printed(p.id);
            let subject = Message {
                fields: json!({"key":"Trash with {card}", "args":{"card":name.fields}}),
            };
            let counter = Message {
                fields: json!({"key":"{n} power counter", "args":{"n":1}}),
            };
            let price = abilities::pair(
                "{counter} and {credits}",
                "counter",
                &counter,
                "credits",
                &stealth(cost),
            );
            let label = subject.join(" · ", price);
            let mut row = Message::series(std::iter::once(label).chain(return_grip(grip)))
                .expect("trash tool")
                .action("choice");
            let verb = number("Trash · 1 power + {0}₡ stealth", cost);
            let verb = Message::series(std::iter::once(verb).chain(return_grip(grip)))
                .expect("trash verb");
            row["access"] = "trash".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            row["creditCost"] = cost.into();
            row["pickVerbMessage"] = verb.fields;
            row
        }
        TrashWithVirus(uid) | FreeTrash(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let grip = g
                .accessed_card()
                .and_then(|target| g.piece(target))
                .map_or(0, |target| g.trash_grip(target));
            let mut label = msg("Trash this card");
            if matches!(a, TrashWithVirus(_)) {
                let cost = if uid == g.runner.identity.uid {
                    let n = g
                        .accessed_card()
                        .and_then(|target| g.piece(target)?.id.card().cost)
                        .unwrap_or_default();
                    counter_cost(n.max(0) as usize, "virus")
                } else {
                    number("{0} virus", 1)
                };
                label = label.join(" · ", cost);
            }
            let mut row = Message::series(std::iter::once(label).chain(return_grip(grip)))
                .expect("trash tool")
                .action("choice");
            row["access"] = "trash".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            let verb = Message::series(std::iter::once(msg("Trash")).chain(return_grip(grip)))
                .expect("trash verb");
            row["pickVerbMessage"] = verb.fields;
            row
        }
        TrashWithGrip { uid, count } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let target = g.accessed_card().and_then(|uid| g.piece(uid));
            let locked = target.is_some_and(|p| g.runner_trash_blocked(p));
            let grip = target.map_or(0, |p| g.trash_grip(p));
            let label = if count == 1 {
                "Trash a card from your grip to trash this card · {0}"
            } else if locked {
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

fn per_row(
    g: &Game,
    uid: Uid,
    from: Uid,
    index: usize,
    selection: Option<&BreakTerms>,
) -> Option<Value> {
    let q = selection?;
    let cost = q.rate.credits;
    let BreakLimit::Fixed(count) = q.rate.per else {
        return None;
    };
    let p = g.piece(uid)?;
    let ability = run::granted::ability(g, uid, from, index)?;
    let trace7_cards::ability::Encounter::PerRow(extra) = ability.encounter()? else {
        return None;
    };
    let ice = q.ice?;
    let effect = number("Break {0}", count as i64);
    let price = abilities::row_cost(Some(cost), extra);
    let terms = json!({"effect":effect.fields,"cost":price.fields});
    let quoted = q.attach(json!({
        "ice":g.uid(ice),"boost":0,"price":cost,"per":count,"exact":count,
        "otherCostMessage":price.fields,
    }));
    let mut row = effect.join(" · ", price).action("ability");
    row["terms"] = terms;
    row["breakCount"] = count.into();
    row["creditCost"] = cost.into();
    row["breakQuote"] = quoted;
    if let Some(mode) = ability.mode {
        if let Some(key) = mode.id {
            row["abilityMode"] = key.into();
        }
        if let Some(order) = mode.order {
            row["abilityOrder"] = order.into();
        }
    }
    Some(actions::link(g, p, row))
}

fn granted(
    g: &Game,
    uid: Uid,
    from: Uid,
    grant: run::Grant,
    terms: &crate::terms::ActionTerms,
) -> Option<Value> {
    use run::Grant;
    let selection = terms.breaks.as_ref();
    let host = g.piece(uid)?;
    let source = g.piece(from)?;
    let mut row = match grant {
        Grant::Ability(index) => abilities::offer(
            g,
            run::granted::ability(g, uid, from, index)?,
            host,
            false,
            selection,
        ),
        Grant::Boost { cost, amount } => {
            let d = definition(source.id)?;
            if g.simple_granted_pump(source) {
                let effect = number("+{0} strength", amount);
                let price = number("{0}₡", cost);
                let mut terms = json!({"effect":effect.fields,"cost":price.fields});
                let retained = d
                    .modifiers
                    .contains(&trace7_cards::Modifier::RunLongStrength);
                let desc = if retained
                    || !g
                        .run
                        .as_ref()
                        .is_some_and(|r| r.phase == Window::EncounterIce)
                {
                    let detail = msg(if retained || g.pump_lasts(uid) {
                        "this run"
                    } else {
                        "expires immediately"
                    });
                    terms["detail"] = detail.fields.clone();
                    abilities::pair("{effect} · {detail}", "effect", &effect, "detail", &detail)
                } else {
                    effect
                };
                let mut row = abilities::pair("{cost} · {effect}", "cost", &price, "effect", &desc)
                    .action("ability");
                row["terms"] = terms;
                row["creditCost"] = cost.into();
                row
            } else {
                pump(g, source, cost, amount, terms)
            }
        }
        Grant::Break { .. } => {
            let q = selection?;
            let fixed = q.rate.fixed_batch && matches!(q.rate.per, BreakLimit::Fixed(2..));
            let per = q.wire_capacity();
            let cost = q.rate.credits;
            let effect = break_label(q.rate);
            let price = number("{0}₡", cost);
            let mut selection = q.attach(json!({
                    "ice":g.uid(q.ice?),"boost":0,"price":0,"per":per,
                    "otherCostMessage":price.fields,
            }));
            if fixed {
                selection["fixedBatch"] = true.into();
            }
            let terms = json!({"effect":effect.fields,"cost":price.fields});
            let mut row = effect.join(" · ", price).action("ability");
            row["terms"] = terms;
            row["creditCost"] = cost.into();
            row["breakCount"] = per.into();
            row["breakQuote"] = selection;
            row
        }
        Grant::Interface => manual_interface(g, source, false, selection),
        Grant::PerRow { index, .. } => per_row(g, uid, from, index, selection)?,
    };
    // A second-level attachment is granted through the hosted program.
    if let Some(program) = source
        .host
        .filter(|&id| id != uid)
        .and_then(|id| g.piece(id))
        .or_else(|| source.id.card().has_subtype("icebreaker").then_some(source))
        && let Some(fields) = row["terms"].as_object_mut()
    {
        let mut detail = printed(program.id);
        if let Some(existing) = fields.remove("detail") {
            detail = detail.join(" · ", Message { fields: existing });
        }
        fields.insert("detail".into(), detail.fields);
    }
    Some(actions::link(g, host, row))
}

pub(super) fn choice(g: &Game, a: Choice) -> Value {
    if g.run.is_none() && g.accessed_card().is_some() {
        return access_action(g, a);
    }
    use Choice::*;
    let terms = g.action_terms(&Action::Encounter(a));
    let selection = terms.breaks.as_ref();
    if let Granted { uid, from, grant } = a {
        return granted(g, uid, from, grant, &terms).unwrap_or(Value::Null);
    }
    if let Pump { uid, cost, amount } = a {
        return g
            .piece(uid)
            .map_or(Value::Null, |p| pump(g, p, cost, amount, &terms));
    }
    let Some(r) = g.run.as_ref() else {
        return Value::Null;
    };
    match a {
        Pump { .. } | Granted { .. } => unreachable!(),
        FullBreak { uid, cost, boost } => {
            let Some(ice) = r.ice.and_then(|id| g.piece(id)) else {
                return Value::Null;
            };
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let base = nested("Fully break {0}", printed(ice.id));
            let payment = terms.full_break.as_deref().map(|q| q.cost);
            let mut row = if let Some((kind, count)) = payment.and_then(|p| p.break_counter) {
                let label = if cost > 0 {
                    base.priced(cost).join(" + ", counter_cost(count, kind))
                } else {
                    base.join(" · ", counter_cost(count, kind))
                };
                let mut row = label.action("dynamic-ability");
                row["creditCost"] = cost.into();
                row["breakCounter"] = json!({"type":kind,"count":count});
                row
            } else if let Some((kind, times)) = payment.and_then(|p| p.counter_boost) {
                let mut row = base
                    .priced(cost)
                    .join(" + ", counter_cost(times, kind))
                    .action("dynamic-ability");
                row["creditCost"] = cost.into();
                row["counterBoost"] = json!({"type":kind,"count":times});
                row
            } else {
                actions::priced("dynamic-ability", base, cost)
            };
            row["dynamic"] = "auto-pump-and-break".into();
            if let Some(id) = definition(p.id).and_then(|d| d.break_mode?.id) {
                row["breakMode"] = id.into();
            }
            if boost != 0 {
                row["boostCredits"] = boost.into();
            }
            actions::link(g, p, row)
        }
        SkipBypasses(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            pending::skip_copies(p, pending::DeclineScope::Encounter)
        }
        BypassDecline => mode(msg("Don’t bypass"), "decline"),
        BypassPower => {
            let last = r.bypass_quote(g).is_some_and(|q| q.last_power());
            mode(
                msg(if last {
                    "Spend last counter"
                } else {
                    "Spend 1 power counter"
                }),
                "spend",
            )
        }
        BypassRemove => r
            .focus
            .and_then(|uid| g.piece(uid))
            .map_or(Value::Null, |p| {
                mode(nested("Remove {0} from game", printed(p.id)), "remove")
            }),
        KeepSub { uid, except } => {
            let (Some(p), Some(ice)) = (g.piece(uid), r.ice.and_then(|id| g.piece(id))) else {
                return Value::Null;
            };
            let Some(sub) = run::live_subroutines(g, ice).nth(except) else {
                return Value::Null;
            };
            let detail = if r.subs[except].broken {
                msg("Broken")
            } else {
                let mut row = cards::displayed_sub(g, ice, except, sub);
                Message {
                    fields: row["labelMessage"].take(),
                }
            };
            let cost = msg("Trash this card");
            let effect = number("Break all except #{0}", (except + 1) as i64);
            let label =
                abilities::pair("{effect} · {detail}", "effect", &effect, "detail", &detail);
            let mut row = abilities::pair("{cost} · {effect}", "cost", &cost, "effect", &label)
                .action("ability");
            row["terms"] =
                json!({"cost":cost.fields,"effect":effect.fields,"detail":detail.fields});
            row["exceptSub"] = except.into();
            actions::link(g, p, row)
        }
        PerRow { uid, index, .. } => per_row(g, uid, uid, index, selection).unwrap_or(Value::Null),
        Interface(uid) => g
            .piece(uid)
            .map_or(Value::Null, |p| manual_interface(g, p, false, selection)),
        Alternate { uid, cost } => {
            let mut row = activate(
                g,
                r,
                uid,
                crate::terms::BreakRate {
                    credits: cost,
                    per: BreakLimit::Fixed(1),
                    ..Default::default()
                },
                &terms,
            );
            if let Some(p) = g.piece(uid)
                && let Some((alternate, _)) = g.alternate_break(p)
                && let Some(detail) = interface_detail(p.id, alternate.class)
            {
                row["terms"]["detail"] = detail;
            }
            if let Some(mode) = g.piece(uid).and_then(|p| definition(p.id)?.break_mode) {
                if let Some(key) = mode.id {
                    row["abilityMode"] = key.into();
                }
                if let Some(order) = mode.order {
                    row["abilityOrder"] = order.into();
                }
            }
            if let Some(fields) = row.as_object_mut() {
                fields.remove("secondary");
            }
            row
        }
        Break { uid, cost, count } => {
            let mut row = activate(
                g,
                r,
                uid,
                crate::terms::BreakRate {
                    credits: cost,
                    per: count,
                    ..Default::default()
                },
                &terms,
            );
            if let Some(p) = g.piece(uid)
                && let Some(b) = definition(p.id).and_then(|d| d.breaker)
                && let Some(detail) = interface_detail(p.id, b.class)
            {
                row["terms"]["detail"] = detail;
            }
            row
        }
        ClickBreak(_) => r.ice.map_or(Value::Null, |uid| {
            activate(g, r, uid, Default::default(), &terms)
        }),
        GripBreak => r
            .ice
            .and_then(|uid| g.piece(uid))
            .map_or(Value::Null, |ice| {
                let effect = number("Break {0}", 1);
                let cost = msg("Trash a card from the grip");
                let terms = json!({"effect":effect.fields,"cost":cost.fields});
                let Some(q) = selection else {
                    return Value::Null;
                };
                let quote = q.attach(
                    json!({"ice":g.uid(ice.uid),"boost":0,"price":0,"per":q.wire_capacity(),
                "otherCostMessage":cost.fields}),
                );
                let mut row = effect.join(" · ", cost).action("ability");
                row["terms"] = terms;
                row["breakCount"] = 1.into();
                row["breakQuote"] = quote;
                actions::link(g, ice, row)
            }),
        CreditBreak(cost) => r.ice.map_or(Value::Null, |uid| {
            activate(
                g,
                r,
                uid,
                crate::terms::BreakRate {
                    credits: cost,
                    per: BreakLimit::Fixed(1),
                    ..Default::default()
                },
                &terms,
            )
        }),
        Sub(i) if r.phase == Window::CopyRow => {
            let Some(ice) = r.focus.and_then(|uid| g.piece(uid)) else {
                return Value::Null;
            };
            let Some(sub) = run::live_subroutines(g, ice).nth(i) else {
                return Value::Null;
            };
            let mut row = cards::subroutine(ice.id, sub);
            row.as_object_mut().unwrap().remove("granted");
            row["kind"] = "choice".into();
            row["mode"] = i.into();
            row["pickPurpose"] = "fireSub".into();
            row
        }
        Sub(i) => {
            let Some(ice) = r.ice.and_then(|uid| g.piece(uid)) else {
                return Value::Null;
            };
            let Some(sub) = run::live_subroutines(g, ice).nth(i) else {
                return Value::Null;
            };
            // Only the ice owns the mechanical subroutine preview. A
            // choice references that row and quotes its current label.
            let label = Message {
                fields: cards::displayed_sub(g, ice, i, sub)["labelMessage"].take(),
            };
            if g.prompt
                .is_some_and(|p| p.effect == trace7_cards::Effect::ChooseFiringOrder)
            {
                let mut row = label.action("choice");
                row["orderSub"] = i.into();
                row
            } else {
                let mut row = nested("↳ {0}", label).action("choice");
                row["subIndex"] = i.into();
                row
            }
        }
        Done => {
            let mut row = msg("Done").action("choice");
            if r.phase == Window::Break {
                row["mode"] = "done".into();
            }
            row
        }
        JackOut => r
            .grip_fee
            .map_or_else(
                || {
                    msg(if r.exit_programs(g) > 0 {
                        "Trash a program to jack out"
                    } else {
                        "Jack out"
                    })
                },
                |(_, n)| number("Trash {0} from grip to jack out", n),
            )
            .action("jack-out"),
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
                Pay(n) => advanced_toll_label(n),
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
                Penalty::TrashProgram => {
                    (msg("Let the Corp trash a program"), json!({"trash":true}))
                }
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
        TakeTags(n) | AcceptTag(n) => tag(n),
        Alternative(option) => alternative(g, option),
        EndRun
            if r.phase == Window::SelectTrash
                && r.trash
                    .is_some_and(|rule| rule.alternative.prompt() == TrashPrompt::ContinueRun) =>
        {
            let mut row = mode(msg("Decline"), "decline");
            row["defaultDecline"] = true.into();
            row
        }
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
        TakeDamage(n) if r.phase == Window::TrashProgram => {
            let mut row = mode(number("Deal {0} net damage", n), "damage");
            row["subEffect"] = json!({"damage":n});
            row
        }
        TakeDamage(n) => {
            let mut row = mode(msg(&format!("Suffer {n} net damage")), "damage");
            row["subEffect"] = json!({"damage":n});
            row
        }
        Mill(n) if r.trash.is_none() => {
            let label = Message::series(
                [msg("Trash"), msg("Top of stack"), number("{0} cards", n)].into_iter(),
            )
            .expect("nonempty stack trash label");
            mode(label, "mill")
        }
        Mill(n) => mode(
            msg(&format!("Trash the top {n} cards of the stack.")),
            "stack",
        ),
        TrashProgram if r.trash.is_some_and(|t| t.alternative.offers_stack()) => {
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
            let (Some(p), Some((site, source))) = (g.piece(uid), g.inward_ice_install()) else {
                return Value::Null;
            };
            let mut row = actions::select(g, p, "install");
            row["fixedServer"] = site.into();
            row["installCost"] = 0.into();
            row["serverInstall"] =
                json!({"server":site,"zone":"ice","minimum":0,"cost":0,"inwardFrom":g.uid(source)});
            row
        }
        Decline if r.phase == Window::SelectTrash => {
            let label = match r.trash.and_then(|t| t.alternative.decline()) {
                Some(OnDecline::Damage(kind, amount)) => {
                    use trace7_cards::behavior::Damage;
                    let damage = match kind {
                        Damage::Net => "net",
                        Damage::Meat => "meat",
                        Damage::Core => "core",
                    };
                    msg(&format!("Suffer {amount} {damage} damage"))
                }
                _ => msg("Decline"),
            };
            let mut row = mode(label, "decline");
            row["defaultDecline"] = false.into();
            row["pickPurpose"] = "trash".into();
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
        Root(uid) | Archives(uid) if r.direct_accesses.is_some() => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let slot = pending::location(g, uid);
            let label = if p.faceup || p.rezzed {
                let name = printed(p.id);
                if let Some(slot) = slot {
                    name.join(" · ", slot)
                } else {
                    name
                }
            } else {
                slot.unwrap_or_else(|| msg("Facedown card"))
            };
            label.action("choice")
        }
        Central if r.direct_accesses.is_some() => server(r.breach_server()).action("choice"),
        HostAccess { uid, cost } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = nested("Host on {0} · 1₡", printed(p.id)).action("choice");
            row["access"] = "ability".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            row["creditCost"] = cost.into();
            if crate::pay::ability(g, uid) == g.runner.credits {
                row["poolAfter"] = (g.runner.credits - cost).into();
            }
            row["pickPurpose"] = "host".into();
            let verb = msg(&format!("Host · {cost}₡"));
            row["pickVerbMessage"] = verb.fields;
            row
        }
        SkipFaceup(uid) => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row =
                nested("Skip {0} on faceup discards this breach", printed(p.id)).action("choice");
            row["mode"] = "skip-faceup".into();
            row["accessSource"] = p.id.name().into();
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
                if g.archives_order()
                    && let Some(q) = g.archives_offer(uid)
                {
                    row["archives"] = serde_json::to_value(q.public(g)).expect("Archives terms");
                }
                if p.id.card().kind == Kind::Agenda {
                    let q = g.steal_quote(p);
                    if r.locked || g.cannot_steal(p, &q.taxes) {
                        row["pickVerbMessage"] = msg("Access · can’t steal").fields;
                    } else if q.taxes.net == 0 && q.taxes.clicks == 0 {
                        let hint = match (q.fee, q.printed_price()) {
                            (0, Some(price)) => Some(nested("Access · {0} to steal", price)),
                            (cost, None) if cost > 0 => {
                                Some(number("Access · {0}₡ to steal", cost))
                            }
                            _ => None,
                        };
                        if let Some(hint) = hint {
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
        RemoveAccess { .. }
        | TrashWithStealth { .. }
        | TrashWithVirus(_)
        | FreeTrash(_)
        | TrashWithGrip { .. }
        | TrashToDraw { .. }
        | Leave
        | Steal
        | Trash(_) => access_action(g, a),
        choice @ (Order(_) | OrderPart(..)) => {
            let Some((uid, event)) = r.order_source(&choice) else {
                return Value::Null;
            };
            g.piece(uid).map_or(Value::Null, |p| {
                let mut row = pending::order_entry(
                    g,
                    p,
                    event,
                    r.order_key(),
                    None,
                    r.pending_order(g).map(|(id, _)| id),
                );
                if let Some(text) = r.order_hint(g, &choice, p) {
                    let message = Message::from_text(text, Some(p.id));
                    row["triggerMessage"] = message.fields;
                }
                row
            })
        }
    }
}

pub(super) fn advanced_toll_label(price: i16) -> Message {
    if price == 0 {
        msg("Continue run")
    } else {
        number("Pay {0}₡", price)
    }
}

pub(super) fn payment(n: i16) -> Value {
    let key = if n == 1 { "{n} credit" } else { "{n} credits" };
    let price = Message {
        fields: json!({"key":key,"args":{"n":n}}),
    };
    let mut row = mode(nested("Pay {0}", price), "pay");
    row["terms"]["effect"] = number("Pay {0}₡", n).fields;
    row["creditCost"] = n.into();
    row
}
fn alternative(g: &Game, option: trace7_cards::ice::Alternative) -> Value {
    use trace7_cards::ice::Alternative::*;
    match option {
        LoseCredits(n) => {
            let mut row = mode(msg(&format!("Lose {n} credits")), "credits");
            row["terms"]["effect"] = number("Lose {0}₡", n).fields;
            row
        }
        PayTags(n) => {
            let mut row = if let Some((id, label)) =
                g.printed_choice(&Action::Encounter(Choice::Alternative(option)))
            {
                mode(msg(label), id)
            } else {
                mode(msg(&format!("Take {n} tags")), "tags")
            };
            row["subEffect"] = json!({"tag":true});
            row
        }
        PayNet(n) => {
            let mut row = mode(msg(&format!("Suffer {n} net damage")), "net");
            row["subEffect"] = json!({"damage":n});
            row
        }
        CorpTrashesInstalled => {
            let mut row = mode(msg("Let the Corp trash a card"), "trash");
            let detail = if g.rig.is_empty() {
                "No eligible installed card"
            } else {
                "Corp chooses"
            };
            row["terms"] = json!({"cue":"trash","effect":msg("Trash an installed Runner card").fields,"detail":msg(detail).fields});
            row
        }
    }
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

/// Cite only public effects that widen a strength gap. A run-long effect
/// retains its public source when the granting card leaves play. A live
/// modifier must still be active and visible when the Runner asks.
pub fn strength_requirement(g: &Game, ice: &Piece, tool: &Piece, required: i16) -> Value {
    let mut names = Vec::new();
    let mut include = |print| {
        if !names.contains(&print) {
            names.push(print);
        }
    };
    if let Some(run) = &g.run {
        for &(target, origin, delta) in &run.lasting_strength {
            if target == crate::Source::from(ice)
                && delta > 0
                && let Some(source) = origin.cause.source()
                && source.uid != tool.uid
            {
                include(source.print);
            }
        }
    }
    for (target, positive) in [(ice, true), (tool, false)] {
        run::with_sources(g, target, |source, delta| {
            if delta != 0
                && (delta > 0) == positive
                && let run::StrengthSource::Contributor(p) = source
                && p.uid != target.uid
                && p.uid != tool.uid
                && g.public_piece(p.uid).is_some()
            {
                include(p.id);
            }
        });
    }
    let gap = number("Requires strength {0}.", required);
    match Message::series_with(" + ", names.into_iter().map(printed)) {
        Some(sources) => sources.join("\n", gap),
        None => gap,
    }
    .fields
}
