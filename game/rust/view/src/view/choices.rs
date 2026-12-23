//! Persistent declarations are projected independently of the current menu.
//! Both printed defaults and explicit choices can survive into a new window.
use super::*;

pub(super) fn designated_reward(id: trace7_catalog::PrintId) -> Option<i16> {
    trace7_cards::effects(id, trace7_cards::Event::TurnStarted).find_map(|effect| match effect {
        trace7_cards::Effect::Runner(trace7_cards::RunnerEffect::RunAtZeroPower(run))
            if run.gain_after_success > 0 =>
        {
            Some(run.gain_after_success)
        }
        _ => None,
    })
}

pub(super) fn project(g: &Game, seat: Side) -> Option<Value> {
    let mut choices = Vec::new();
    next_access(g, &mut choices);
    run_instructions(g, &mut choices);
    ice_types(g, &mut choices);
    for &source in &g.printed_ice_locks {
        if let Some(lock) = definition(source.print).and_then(|d| d.ice?.paid_lock) {
            choices.push(json!({"source":g.journal_handle(source), "id":source.print,
                "valueMessage":msg(lock.label).fields, "effectMessage":msg(lock.effect).fields}));
        }
    }
    private_faces(g, seat, &mut choices);
    runner_cards(g, &mut choices);
    run_declarations(g, &mut choices);
    chosen_type(g, &mut choices);
    temporary_effects(g, &mut choices);
    corp_cards(g, seat, &mut choices);
    score_locks(g, &mut choices);
    (!choices.is_empty()).then(|| choices.into())
}

fn next_access(g: &Game, choices: &mut Vec<Value>) {
    for &(uid, turn, _) in &g.runner_state.next_main_access {
        if turn == g.serial
            && let Some(p) = g.piece(uid)
        {
            let effect = msg("Access 2 extra cards on the next breach of either server this turn.");
            let value = msg("HQ or R&D");
            choices.push(json!({"source":g.handle(p),"id":p.id,
                    "effectMessage":effect.fields,
                    "valueMessage":value.fields}));
        }
    }
}

fn run_instructions(g: &Game, choices: &mut Vec<Value>) {
    if let Some(run) = &g.run
        && let Some(p) = run.source.and_then(|uid| g.piece(uid))
        && let Some(ice) = run.retry_ice.and_then(|uid| g.piece(uid))
    {
        let effect = msg("Bypass this ice if you encounter it again this run.");
        choices.push(json!({"source":g.handle(p),"id":p.id,"card":g.handle(ice),
                "effectMessage":effect.fields}));
    }
    if let Some(ice) = crate::run::instructions::restore_ice(g)
        && let Some(source) = g
            .run
            .as_ref()
            .and_then(|r| r.source)
            .and_then(|uid| g.piece(uid))
    {
        let effect = msg("The Corp may rez this ice for free when the run ends.");
        choices.push(
            json!({"source":g.handle(source),"id":source.id,"card":g.handle(ice),
                "effectMessage":effect.fields}),
        );
    }
}

fn ice_types(g: &Game, choices: &mut Vec<Value>) {
    if !g.ice_types.is_empty() {
        for card in g.servers.iter().flat_map(|s| &s.ice).filter(|p| p.rezzed) {
            if let Some((_, mask)) = g.ice_types.iter().find(|(uid, _)| *uid == card.uid) {
                let value = Message::ice_types(*mask);
                let effect = "Gains these subtypes until derezzed.";
                choices.push(json!({"source":g.handle(card),"id":card.id,
                        "effectMessage":msg(effect).fields,
                        "valueMessage":value.fields}));
            }
        }
    }
}

fn private_faces(g: &Game, seat: Side, choices: &mut Vec<Value>) {
    if seat == Side::Corp {
        for card in g.corp_targets().filter(|p| p.rezzed) {
            if let Some(back) = crate::corp_extra::orders::reverse::chosen(g, card.id)
                && !g.suppressed(card.uid)
            {
                let value = printed(back);
                choices.push(json!({"source":g.handle(card), "id":card.id,
                        "effectMessage":msg("Install").fields,
                        "valueMessage":value.fields}));
            }
        }
    }
}

fn runner_cards(g: &Game, choices: &mut Vec<Value>) {
    for p in g.rig.iter().filter(|p| p.faceup) {
        if let Some((_, site)) = g
            .runner_state
            .designated
            .iter()
            .find(|(uid, _)| *uid == p.uid)
            && g.server(site).is_some()
            && let Some(amount) = designated_reward(p.id)
        {
            let effect = number("Gain {0} credits", amount);
            choices.push(json!({"source":g.handle(p), "id":p.id, "server":site,
                    "effectMessage":effect.fields}));
        }
        if let Some((_, name)) = g.named_cards.iter().find(|(uid, _)| *uid == p.uid)
            && definition(p.id).is_some_and(|d| {
                d.modifiers
                    .iter()
                    .any(|m| matches!(m, Modifier::TrashNamedOnAccess(_)))
            })
        {
            let value = printed(*name);
            let effect = msg("Trash this card");
            choices.push(json!({"source":g.handle(p),"id":p.id,
                    "effectMessage":effect.fields,
                    "valueMessage":value.fields}));
        }
        if let Some(kind) = g.declared_class(p).and_then(|class| class.subtype())
            && !g.suppressed(p.uid)
        {
            let effect = "Choose ice subtypes";
            choices.push(json!({"source":g.handle(p),"id":p.id,"effectMessage":msg(effect).fields,"valueMessage":msg(kind).fields}));
        }
        if let Some(site) = g.chosen_breach_server(p)
            && let Some(trace7_cards::AlternativeBreach::GainFirstChosen(amount)) =
                definition(p.id).and_then(|d| d.alternative_breach)
        {
            let gain = number("Gain {0}₡", amount);
            choices.push(
                json!({"source":g.handle(p),"id":p.id,"server":site,"effectMessage":gain.fields}),
            );
        }
        if let Some((site, label)) = g.server_choice(p) {
            choices.push(json!({"source":g.handle(p),"id":p.id,
                    "server":site,"effectMessage":msg(label).fields}));
        }
        if let Some(&(_, Some(uid))) = g
            .runner_state
            .marked_ice
            .iter()
            .find(|(source, _)| *source == p.uid)
            && let Some(ice) = g.servers.iter().flat_map(|s| &s.ice).find(|q| q.uid == uid)
        {
            let effect = definition(p.id).and_then(|d| {
                d.abilities.iter().find_map(|a| match a.requirement {
                    Some(trace7_cards::ability::Requirement::MarkedIce(label)) => Some(label),
                    _ => None,
                })
            });
            let label = match effect {
                Some(_)
                    if g.break_guard(uid).is_some()
                        || (g.break_limits(p.uid).total == 0
                            && g.run.as_ref().and_then(|r| r.ice) == Some(uid)) =>
                {
                    nested(
                        "Still linked. {0} can’t break subroutines right now.",
                        printed(p.id),
                    )
                }
                Some(label) => msg(label),
                None => msg("Bypass"),
            };
            choices.push(json!({"source":g.handle(p),"id":p.id,"card":g.handle(ice),
                    "effectMessage":label.fields}));
        }
    }
}

fn run_declarations(g: &Game, choices: &mut Vec<Value>) {
    if let Some(run) = &g.run {
        for lock in &run.break_locks {
            if let Some(target) = g
                .public_piece(lock.target.uid)
                .filter(|p| p.handle == lock.target.handle)
            {
                let effect = msg("Can’t break subroutines this run");
                choices.push(
                    json!({"source":g.journal_handle(lock.source),"id":lock.source.print,
                    "card":g.handle(target),"effectMessage":effect.fields}),
                );
            }
        }
        if let Some((source, target)) = run.subroutine_end_prevention()
            && let Some(ice) = g.public_piece(target)
        {
            let effect = msg("This ice’s subroutines can’t end the run this encounter.");
            choices.push(json!({"source":g.journal_handle(source),"id":source.print,
                "card":g.handle(ice),"effectMessage":effect.fields}));
        }
        for (source, target, name) in &run.added_types {
            if let Some(ice) = g.public_piece(*target) {
                let value = msg(name);
                let effect = nested("This ice gains {0} for this encounter.", value.clone());
                choices.push(json!({"source":g.journal_handle(*source),"id":source.print,
                    "card":g.handle(ice),"valueMessage":value.fields,"effectMessage":effect.fields}));
            }
        }
        for (source, id, target, amount) in &run.ice_boosts {
            if let Some(ice) = g.piece(*target) {
                let reminder = msg(&format!(
                    "This ice gets +{amount} strength for the rest of the run."
                ));
                choices.push(json!({"source":source,"id":id,"card":g.handle(ice),
                        "effectMessage":reminder.fields}));
            }
        }
        for &(source, kind) in &run.card_types {
            let Some(p) = g
                .servers
                .iter()
                .flat_map(|s| &s.ice)
                .find(|p| p.uid == source && p.rezzed)
            else {
                continue;
            };
            let Some(trace7_cards::orders::Rule::CardType { effect }) =
                definition(p.id).and_then(|d| d.order_rule)
            else {
                continue;
            };
            let value = match kind {
                Kind::Event | Kind::Program | Kind::Hardware | Kind::Resource => msg(kind.name()),
                _ => msg(&format!("{kind:?}")),
            };
            choices.push(json!({"source":g.handle(p),"id":p.id,
                    "effectMessage":msg(effect).fields,
                    "valueMessage":value.fields}));
        }
    }
    if let Some(run) = g
        .run
        .as_ref()
        .filter(|r| r.phase != crate::run::Window::RunEnd)
    {
        for &(id, source) in &run.protected_prints {
            let effect = msg("Copies of this card can’t be stolen or trashed this run.");
            choices.push(
                json!({"source":g.public_handle(source.handle),"id":source.print,
                "effectMessage":effect.fields,"valueMessage":printed(id).fields}),
            );
        }
        for &(id, source) in &run.free_steals {
            let effect = msg("Steal the next copy accessed this run, ignoring all costs.");
            let value = printed(id);
            choices.push(
                json!({"source":g.public_handle(source.handle),"id":source.print,
                    "effectMessage":effect.fields,
                    "valueMessage":value.fields}),
            );
        }
    }
}

fn chosen_type(g: &Game, choices: &mut Vec<Value>) {
    if let Some(kind) = g.chosen_type {
        let p = &g.corp.identity;
        if let Some(n) = definition(p.id).and_then(|d| {
            d.modifiers.iter().find_map(|m| match *m {
                Modifier::NamedTypeIncome(n) => Some(n),
                _ => None,
            })
        }) {
            let effect = number("Gain {0}₡", n);
            let value = msg(&format!("{kind:?}"));
            choices.push(json!({"source":g.handle(p), "id":p.id,
                    "effectMessage":effect.fields, "valueMessage":value.fields}));
        }
    }
}

fn temporary_effects(g: &Game, choices: &mut Vec<Value>) {
    for (source, card, _, turn) in g.declared_suppressions() {
        let effect = number(
            "This resource has no abilities through the end of Corp turn {0}.",
            turn,
        );
        choices.push(
            json!({"source":g.public_handle(source.handle), "id":source.print, "card":g.handle(card),
                "effectMessage":effect.fields}),
        );
    }
    for (source, card) in g.run.iter().flat_map(|run| run.deferred_programs(g)) {
        let effect = msg("Trash this program when the run ends.");
        choices.push(
            json!({"source":g.handle(source), "id":source.id, "card":g.handle(card),
                "leavesAtRunEnd":true,"effectMessage":effect.fields}),
        );
    }
    for &(source, uid) in &g.runner_state.return_programs {
        if let Some(p) = g.piece(source)
            && definition(p.id)
                .is_some_and(|d| d.triggers.iter().any(|t| t.on == crate::Event::OwnRunEnded))
            && let Some(card) = g.rig.iter().find(|q| q.uid == uid)
        {
            let effect = msg("This program returns to the top of the stack when the run ends.");
            choices.push(json!({"source":g.handle(p),"id":p.id,"card":g.handle(card),
                    "leavesAtRunEnd":true,"effectMessage":effect.fields}));
        }
    }
    for &(source, uid) in &g.rez_marks {
        if let (Some(p), Some(ice)) = (g.piece(source), g.piece(uid))
            && p.rezzed
            && !g.suppressed(source)
            && definition(p.id).is_some_and(|d| d.modifiers.contains(&Modifier::PreventBreakMarked))
        {
            let effect = msg("Runner cards can’t break subroutines on this ice.");
            choices.push(
                json!({"source": g.handle(p), "id": p.id, "card": g.handle(ice),
                    "effectMessage": effect.fields}),
            );
        }
    }
    for pending in g.delayed_derezzes() {
        let source = &pending.source;
        if let crate::corp::temporary::DerezTarget::Ice { site, .. } = &pending.target
            && g.corp.scored.iter().any(|p| p.uid == source.uid)
            && g.server(site).is_some()
        {
            let effect = msg("Derez 2 ice here at the end of this turn.");
            choices.push(
                json!({"source":g.public_handle(source.handle),"id":source.print,"server":site,
                    "effectMessage":effect.fields}),
            );
        }
    }
}

fn corp_cards(g: &Game, seat: Side, choices: &mut Vec<Value>) {
    // A declaration belongs to its physical source. A vanished
    // remote cannot become the target of a later remote with a new ID.
    for p in g
        .corp
        .scored
        .iter()
        .chain(g.lockdown())
        .chain(g.current(Side::Corp))
    {
        for modifier in definition(p.id).into_iter().flat_map(|d| d.modifiers) {
            match *modifier {
                Modifier::ChosenServerReminder(message) => {
                    let Some(site) = g
                        .chosen_servers
                        .iter()
                        .find(|(uid, _)| *uid == p.uid)
                        .and_then(|(_, site)| g.server(site))
                    else {
                        continue;
                    };
                    let effect = msg(message);
                    choices.push(json!({"source":g.handle(p),"id":p.id,
                            "server":site.id,"effectMessage":effect.fields}));
                }
                Modifier::NamedRunnerTax(n) | Modifier::NamedRunnerIncome(n) => {
                    let Some((_, named)) = g.named_cards.iter().find(|(uid, _)| *uid == p.uid)
                    else {
                        continue;
                    };
                    let value = printed(*named);
                    let effect = number(
                        if matches!(modifier, Modifier::NamedRunnerIncome(_)) {
                            "Gain {0}₡"
                        } else {
                            "Pay {0}₡"
                        },
                        n,
                    );
                    choices.push(json!({"source":g.handle(p),"id":p.id,
                            "effectMessage":effect.fields,
                            "valueMessage":value.fields}));
                }
                Modifier::MarkedServerToll(n) => {
                    let Some(site) = g
                        .chosen_servers
                        .iter()
                        .find(|(uid, _)| *uid == p.uid)
                        .and_then(|(_, site)| g.server(site))
                    else {
                        continue;
                    };
                    let effect = msg("spend 1 click").join(" / ", number("Lose {0}₡", n));
                    choices.push(json!({"source":g.handle(p),"id":p.id,
                            "server":site.id,"effectMessage":effect.fields}));
                }
                _ => {}
            }
        }
    }
    if seat == Side::Corp
        && let Some(n) = g.secret_face
        && let Some((value, effect)) = corp::face(g, n)
    {
        let p = &g.corp.identity;
        choices.push(json!({"source":g.handle(p),"id":p.id,
                "effectMessage":effect.fields,
                "valueMessage":value.fields}));
    }
    if seat == Side::Corp
        && let Some(central) = g.secret_server
        && let Some(trace7_cards::orders::Rule::SecretCentral { hint, .. }) =
            definition(g.corp.identity.id).and_then(|d| d.order_rule)
    {
        let p = &g.corp.identity;
        choices.push(json!({"source":g.handle(p), "id":p.id,
                "server":central.id(), "effectMessage":msg(hint).fields}));
    }
    if let Some(p) = g.copied_agenda() {
        let target = message::printed(g.ability_print(p));
        let effect = msg("Copy agenda text");
        choices.push(json!({"source":g.handle(p),"id":p.id,"effectMessage":effect.fields,"valueMessage":target.fields}));
    }
}

pub fn score_lock_key(lock: &crate::ScoreLock) -> &'static str {
    match (lock.scope, lock.target) {
        (_, None) => "The Corp can’t score agendas this turn.",
        (crate::ScoreScope::Score, Some(_)) => "The Corp can’t score this card this turn.",
        _ => "The Corp can’t score or rez this card this turn.",
    }
}

fn score_locks(g: &Game, choices: &mut Vec<Value>) {
    for (lock, source, target) in g.declared_score_locks() {
        let effect = msg(score_lock_key(lock));
        let mut choice = json!({"source":g.public_handle(source.handle),"id":source.print,
            "effectMessage":effect.fields});
        if let Some(card) = target {
            choice["card"] = json!(g.handle(card));
        }
        choices.push(choice);
    }
}
