//! Public, immutable rule facts for metadata.mjs. No game or policy state.
use serde_json::{Value, json};
use std::fmt::Debug;
use std::io::{self, BufRead, Write};
use trace7_rules::PrintId;
use trace7_rules::cards::{
    self, Ability, Definition, Effect, Event, ability::Counters, ai::Hint, combat::AccessSite,
    reactions::ChoiceFacts,
};

// Labels only. Never infer consequences from Debug text.
fn name(x: impl Debug) -> String {
    format!("{x:?}")
        .split(['(', ' ', '{'])
        .next()
        .unwrap()
        .to_owned()
}

fn hint_key(h: &Hint) -> String {
    match h {
        Hint::Setup(key) => format!("Setup::{key:?}"),
        Hint::Optional(key) => format!("Optional::{key:?}"),
        Hint::Scoring(key) => format!("ScoringTool::{key:?}"),
        _ => format!("Hint::{}", name(h)),
    }
}

fn trigger(print: PrintId, d: &Definition, event: Event) -> Value {
    let rows = || d.triggers.iter().filter(|t| t.on == event);
    let terms = rows()
        .filter_map(|t| t.preview_key())
        .map(name)
        .collect::<Vec<_>>();
    let steps: Vec<_> = cards::effects(print, event).collect();
    let contextual = rows().count() - steps.len();
    let callbacks = steps
        .iter()
        .filter(|e| matches!(e,Effect::Resolve(ev) if *ev==event))
        .count();
    let impact = d.impact(Effect::Resolve(event), Default::default());
    let choice = d
        .preview_choice(event)
        .or_else(|| {
            d.optional_choice(
                event,
                ChoiceFacts {
                    available: true,
                    removable_tags: 1,
                    runner_installed: 1,
                    bad_pub: 1,
                },
            )
        })
        .map(|c| {
            let effects = |b: &cards::behavior::Branch| {
                b.instructions()
                    .map(|list| list.iter().map(name).collect::<Vec<_>>())
            };
            json!({"yes":effects(&c.yes),"no":effects(&c.no)})
        });
    json!({
        "event":name(event), "contextual":contextual,"resolve":callbacks,
        "steps":steps.iter().map(name).collect::<Vec<_>>(),
        "preview":terms, "choice":choice,
        "tag_payoff":d.tag_payoff().filter(|_| event == Event::Played).map(name),
        "start_loss":d.runner_start_loss(event),
        "income":d.income_on(event).next().is_some(), "impact":impact.map(name),
    })
}

fn ability(a: &Ability) -> Value {
    let sample = a.cash_out_effect(Counters {
        credits: 3,
        power: 3,
        viruses: 3,
        physical_viruses: 3,
        advancement: 3,
        ..Default::default()
    });
    let cash = |e: &Effect| matches!(e, Effect::Gain(1..) | Effect::Take(1..) | Effect::TakeAll);
    json!({
        "id":a.id, "cost":format!("{:?}",a.cost), "mode":a.mode.and_then(|m|m.id),
        "extra":a.extra.is_some(),"requirement":a.requirement.map(name),
        "steps":a.effects().iter().map(name).collect::<Vec<_>>(),
        "encounter":a.encounter().map(name),"cash_out":sample.as_ref().map(name),
        "cash_instruction":a.effects().iter().any(cash) || sample.as_ref().is_some_and(cash),
        "payout":a.payout.map(name),
    })
}

fn inspect(id: &str) -> Value {
    let Ok(print) = trace7_rules::id(id) else {
        return json!({"id":id,"error":"no-print"});
    };
    let Some(d) = cards::definition(print) else {
        return json!({"id":id,"error":"no-rule"});
    };
    let mut seen = std::collections::HashSet::new();
    let triggers = d
        .triggers
        .iter()
        .filter(|t| seen.insert(t.on))
        .map(|t| trigger(print, d, t.on))
        .collect::<Vec<_>>();
    let economy = d.play_economy();
    let probes = [
        ("play_runs", d.play_runs().next().is_some()),
        ("run_abilities", d.run_abilities().next().is_some()),
        (
            "play_economy",
            economy.credits > 0 || economy.draw > 0 || economy.variable.is_some(),
        ),
        ("refill", d.refill().is_some()),
        ("runner_gain_or_draw", d.runner_gain_or_draw().is_some()),
        ("corp_credit_clicks", d.corp_credit_clicks().is_some()),
        (
            "install_order",
            d.install_order(false)
                .is_some_and(|spec| spec.lead.is_some()),
        ),
        (
            "runner_start_loss",
            d.runner_start_loss(Event::Played).is_some(),
        ),
        (
            "score_on",
            [trace7_rules::Side::Corp, trace7_rules::Side::Runner]
                .into_iter()
                .any(|side| d.score_on(Event::Played, side).is_some()),
        ),
        ("income_abilities", d.income_abilities().next().is_some()),
        ("advancement_income", d.advancement_income().is_some()),
        ("fixed_start_income", d.fixed_start_income().is_some()),
        (
            "start_advancement",
            d.start_advancement(true)
                .or_else(|| d.start_advancement(false))
                .is_some(),
        ),
        ("start_filter", d.start_filter().is_some()),
        ("program_search_fee", d.program_search_fee().is_some()),
        ("archive_recovery", d.archive_recovery().is_some()),
        ("first_success_look", d.first_success_look()),
        ("tagged_central_access", d.tagged_central_access().is_some()),
        ("can_damage", d.can_damage()),
        ("play_tag_offer", d.play_tag_offer().is_some()),
        ("tagged_score", d.tagged_score()),
        ("optional_draw", d.optional_draw(1).is_some()),
        ("first_agenda_hit", d.first_agenda_hit(3).is_some()),
        ("start_hit", d.start_hit(3).is_some()),
        ("access_tags", d.access_tags().is_some()),
        ("stolen_damage", d.stolen_damage(1) > 0),
        (
            "ambush",
            [
                AccessSite::Installed,
                AccessSite::Archives,
                AccessSite::Rd,
                AccessSite::Other,
            ]
            .into_iter()
            .any(|s| d.ambush(s).is_some()),
        ),
    ];
    json!({
        "id":id, "rule":cards::rule_print(print).name(),
        "hints":d.ai.iter().map(hint_key).collect::<Vec<_>>(),
        "probes":probes.iter().filter_map(|(key,present)|present.then_some(key)).collect::<Vec<_>>(),
        "play":d.play.iter().map(name).collect::<Vec<_>>(),
        "modifiers":d.modifiers.iter().map(name).collect::<Vec<_>>(),
        "triggers":triggers,
        "abilities":d.abilities.iter().map(ability).collect::<Vec<_>>(),
        "grants_host":d.grants_host.iter().map(ability).collect::<Vec<_>>(),
        "ice":d.ice.is_some(), "breaker":d.breaker.is_some(), "modes":d.modes.is_some(),
        "trace":d.trace.is_some(), "psi":d.psi.is_some(),
        "prevention":d.prevention.is_some(),"requirement":d.requirement.is_some(),
        "play_cash":economy.credits, "play_draw":economy.draw,
        "variable":economy.variable.is_some(),
    })
}

fn main() -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        writeln!(out, "{}", inspect(&line?))?;
    }
    out.flush()
}
