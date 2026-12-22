//! Run positions, access audience and legal interaction quotes.
use super::*;
use run::{Choice, Window};
use trace7_cards::{ApproachOffer, ice::BreakPayment};

fn steal_clicks(n: u8) -> Message {
    if n == 1 {
        msg("spend 1 click")
    } else {
        number("spend {0} clicks", n)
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
        let mut state = json!({"server":r.server,"position":r.position,"phase":r.phase.name(),"credits":r.credits,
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
        if r.locked && !r.single_access {
            state["noSteal"] = true.into();
        }
        v["run"] = state;
        if let Some(p) = run::viewed_access(g, self.seat) {
            v["accessing"] =
                json!({"id":p.id.name(),"index":r.index,"from":r.server,"total":r.total});
            if r.single_access
                && let Some(site) = g
                    .servers
                    .iter()
                    .find(|s| s.root.iter().any(|q| q.uid == p.uid))
            {
                v["accessing"] = json!({"id":p.id.name(),"from":site.id,"index":r.index});
            }
            if self.seat == g.side && g.phase == Phase::Run && r.phase == Window::Access {
                if let Some(q) = g.steal_shortfall(p.id) {
                    let mut hint = Message::from_text(
                        trace7_cards::ability::Text::Numbers(
                            "Can’t steal · need {0}₡ · {1}₡ available.",
                            q.fee.into(),
                            q.available.into(),
                        ),
                        None,
                    );
                    if q.clicks > g.runner.clicks {
                        let required =
                            nested("Can’t steal · you must {0}.", steal_clicks(q.clicks));
                        hint = if q.fee > q.available {
                            hint.join(" ", required)
                        } else {
                            required
                        };
                    }
                    v["pickHint"] = hint.text.into();
                    v["pickHintMessage"] = hint.fields;
                }
                if self.seat == Side::Runner
                    && let Some(cost) = g.trash_cost(p)
                    && !g.runner_trash_blocked(p)
                    && !g.corp.discard.iter().any(|q| q.uid == p.uid)
                {
                    let available = crate::pay::trash(g);
                    if cost > available {
                        v["pickHint"] =
                            format!("Trash costs {cost}₡ · {available}₡ available.").into();
                        v["pickHintMessage"] = json!({"key":"Trash costs {0}₡ · {1}₡ available.","args":{"0":cost,"1":available}});
                    }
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
                if let Some(ice) = r.ice.and_then(|uid| g.piece(uid)) {
                    nested("Pay 2 stealth credits to bypass {0}?", printed(ice.id)).prompt(v)
                }
            }
            Window::SelectAccess => server(&r.server)
                .join(" · ", msg("Choose a card to access"))
                .prompt(v),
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
            Window::SelectTrash => msg(trace7_cards::ice::Trash::PROMPT).prompt(v),
            Window::SufferDamage | Window::IceToll | Window::EncounterToll => {
                if let Some(p) = r.ice.and_then(|uid| g.piece(uid)) {
                    printed(p.id).prompt(v);
                }
            }
            _ if r.order_key().is_some() => msg("Resolve which ability first?").prompt(v),
            Window::AvoidTag => number("Avoid {0} tag?", 1).prompt(v),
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

fn stealth(cost: i16) -> Message {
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

fn break_count(per: u8) -> u16 {
    // The browser represents an unbounded activation with a 999 quote.
    if per == u8::MAX { 999 } else { u16::from(per) }
}

fn pump(g: &Game, p: &Piece, cost: i16, amount: i16) -> Value {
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
    let price = if stealth_only {
        stealth(cost)
    } else {
        number("{0}₡", cost)
    };
    let mut terms = json!({"effect":effect.fields,"cost":price.fields});
    let mut label = if stealth_only {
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
        if stealth_only {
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
    row["creditCost"] = cost.into();
    let can_help = g
        .run
        .as_ref()
        .filter(|r| r.phase == Window::EncounterIce)
        .and_then(|r| r.ice)
        .and_then(|uid| g.piece(uid))
        .is_some_and(|ice| {
            run::strength(g, p.uid) < run::strength(g, ice.uid)
                && g.breaker_restriction(p).is_none()
                && run::breaker(g, p.id).is_some_and(|b| {
                    b.class
                        .subtype()
                        .is_none_or(|t| ice.id.card().has_subtype(t))
                })
        });
    if can_help
        && !stealth_only
        && let Some(r) = &g.run
        && let Some(ice) = r.ice
        && let Some(plan) = run::break_plan(g, p.uid)
    {
        row["breakQuote"] = json!({
            "ice":g.uid(ice), "eligible":eligible(r), "boost":plan.boost,
            "price":plan.price, "per":break_count(plan.per), "max":plan.max,
        });
        if let BreakPayment::Power(n) = plan.payment {
            row["breakQuote"]["breakCounter"] = json!({"type":"power","count":n});
        }
    }
    if !can_help && !run::combined_movement(g) {
        row["secondary"] = true.into();
    }
    row
}

fn power(n: usize) -> Message {
    let key = if n == 1 {
        "{n} power counter"
    } else {
        "{n} power counters"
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
        BreakPayment::Power(n) => power(usize::from(n)),
        BreakPayment::TrashSelf => msg("Trash this card"),
        BreakPayment::Credits => return Value::Null,
    };
    let terms = json!({"effect":effect.fields,"cost":cost.fields});
    let mut row = effect.join(" · ", cost).action("ability");
    row["terms"] = terms;
    row["breakCount"] = count.into();
    row["breakQuote"] = json!({"ice":g.uid(ice),"eligible":live,"boost":0,"price":plan.price,"per":plan.per,"max":plan.max});
    match plan.payment {
        BreakPayment::Power(n) => {
            row["breakQuote"]["breakCounter"] = json!({"type":"power","count":n});
            if plan.max == live.len() {
                row["fullBreakActivation"] = true.into();
            }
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
    let per = break_count(per);
    let effect = match per {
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
        .min(run::break_limit(g, r));
    if source != ice && max == live.len() {
        row["fullBreakActivation"] = true.into();
    }
    row["terms"] = terms;
    row["breakCount"] = per.into();
    row["breakQuote"] =
        json!({"ice":g.uid(ice),"eligible":live,"boost":0,"price":price,"per":per,"max":max});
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

pub(super) fn choice(g: &Game, a: Choice) -> Value {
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
                && let BreakPayment::Power(n) = b.payment
            {
                let count = eligible(r).len().div_ceil(usize::from(b.break_count)) * usize::from(n);
                let label = if cost > 0 {
                    base.priced(cost).join(" + ", power(count))
                } else {
                    base.join(" · ", power(count))
                };
                let mut row = label.action("dynamic-ability");
                row["creditCost"] = cost.into();
                row["breakCounter"] = json!({"type":"power","count":count});
                row
            } else {
                actions::priced("dynamic-ability", base, cost)
            };
            row["dynamic"] = "auto-pump-and-break".into();
            if boost != 0 {
                row["boostCredits"] = boost.into();
            }
            actions::link(g, p, row)
        }
        Break { uid, cost, count } => activate(g, r, uid, cost, count, 0),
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
            let mut row = cards::subroutine(ice.id, sub);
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
            let amount = Message {
                text: format!("{n} clicks"),
                fields: json!({"key":"{n} clicks","args":{"n":n}}),
            };
            let mut row = mode(nested("Spend {0}", amount), "click");
            row["terms"]["effect"] = nested("Spend {0}", number("{0}[click]", n)).fields;
            row["clickCost"] = n.into();
            row
        }
        TakeTags(n) => tag(n),
        EndRun => {
            let mut row = mode(msg("End the run"), "end");
            if matches!(
                r.phase,
                Window::SufferDamage | Window::Enter | Window::TrashProgram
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
        TrashProgram => mode(msg("Trash 1 program"), "trash"),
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
            if matches!(r.phase, Window::InwardInstall | Window::Install) {
                row["pickPurpose"] = "install".into();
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
                    let cost = g.steal_fee(p);
                    let clicks = g.steal_clicks(p);
                    if r.locked {
                        row["pickVerb"] = "Access · can’t steal".into();
                    } else if (cost > 0) != (clicks > 0) {
                        let hint = if cost > 0 {
                            number("Access · {0}₡ to steal", cost)
                        } else {
                            nested("Access · {0} to steal", steal_clicks(clicks))
                        };
                        row["pickVerb"] = hint.text.into();
                        row["pickVerbMessage"] = hint.fields;
                    }
                }
            }
            row
        }
        Central => {
            let mut row = msg(if r.server == "hq" {
                "Random card from HQ"
            } else {
                "Next card from R&D"
            })
            .action("choice");
            row["pickPurpose"] = "access".into();
            row
        }
        TrashWithGrip { uid, count } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let label = if r.locked {
                "{0} · trash 2 cards from grip only"
            } else {
                "{0} · trash 2 cards from grip to trash this card"
            };
            let mut row = nested(label, printed(p.id)).action("choice");
            row["access"] = if r.locked { "ability" } else { "trash" }.into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            if !r.locked {
                let verb = format!("Trash this + {count} from grip");
                row["pickVerbMessage"] = msg(&verb).fields;
                row["pickVerb"] = verb.into();
            }
            row
        }
        TrashToDraw { uid, count } => {
            let Some(p) = g.piece(uid) else {
                return Value::Null;
            };
            let mut row = nested(
                &format!("Trash {{0}} to trash this card and draw {count}"),
                printed(p.id),
            )
            .action("choice");
            row["access"] = "trash".into();
            row["accessSource"] = p.id.name().into();
            row["accessUid"] = g.handle(p).into();
            let verb = format!("Trash both · draw {count}");
            row["pickVerbMessage"] = msg(&verb).fields;
            row["pickVerb"] = verb.into();
            row
        }
        Leave | Steal | Trash(_) => {
            let (mut row, kind) = match a {
                Leave => (msg("Leave card").action("choice"), "leave"),
                Steal => {
                    let Some(p) = r.access.and_then(|uid| g.piece(uid)) else {
                        return Value::Null;
                    };
                    let cost = g.steal_fee(p);
                    let clicks = g.steal_clicks(p);
                    let mut label = nested("Steal {0}", printed(p.id));
                    if cost > 0 {
                        label = label.priced(cost);
                    }
                    if clicks > 0 {
                        label = label.join(" · ", steal_clicks(clicks));
                    }
                    let mut row = label.action("choice");
                    row["creditCost"] = cost.into();
                    if cost > 0 && crate::pay::ordinary(g) == g.runner.credits {
                        row["poolAfter"] = (g.runner.credits - cost).into();
                    }
                    (row, "steal")
                }
                Trash(cost) => {
                    let mut row = actions::priced("choice", msg("Trash"), cost);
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
