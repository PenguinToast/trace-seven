//! Suspended plays. A resolving operation or event stays in the public
//! play area through all choices and any resulting run.
use crate::catalog::{Kind, Side, card};
#[cfg(feature = "catalog-probe")]
use crate::catalog_probe::{Effect, effect};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
pub(crate) mod breach;
mod events;
pub(crate) mod expend;
pub(crate) mod operations;
pub(crate) mod rez;
pub(crate) use events::{
    after_cost, after_price, after_rigging, after_run_mode, after_scrounge, after_setup,
    after_success_tag, before_breach, begin_privileged, finish_aside, finish_dive, kompromat,
    next_privileged, sabotage_options, sabotage_trash, success_prompt,
};
pub(crate) use operations::contest::{operation_options, play_operation};
pub(crate) use operations::{after_operation_damage, after_operation_tag};

// cards/shared/typeChoices.ts. Even names absent from the grip are legal.
// The old operation menus used the first four, but ice used a different order.
pub(crate) const CARD_TYPES: [Kind; 10] = [
    Kind::Event,
    Kind::Hardware,
    Kind::Program,
    Kind::Resource,
    Kind::Agenda,
    Kind::Asset,
    Kind::Ice,
    Kind::Operation,
    Kind::Upgrade,
    Kind::Identity,
];

fn operation_types(g: &Game) -> &'static [Kind] {
    if g.menu_pool.is_some() {
        &CARD_TYPES
    } else {
        &CARD_TYPES[..4]
    }
}

pub(crate) fn type_choices(types: &[Kind]) -> impl Iterator<Item = Action> {
    (0..types.len() as u8).map(|i| Action {
        kind: "choice",
        runner_type: Some(i),
        ..Default::default()
    })
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Delayed {
    pub(crate) lockdown: Option<CardId>,
    // A lockdown stays in play where it was played. The append-only removal
    // log mixes both players, so split at this offset before filtering by owner.
    pub(crate) lockdown_slot: Option<usize>,
    pub(crate) manifold: Option<&'static str>,
    pub(crate) first_action: bool,
    pub(crate) next_clicks: i8,
    mandate_turn: Option<u32>,
    // Suspended operations stay in play oldest first. Each keeps its own
    // eligibility for Sudden Commandment's first-mandate bonus.
    pub(crate) operation_parents: Vec<(CardId, bool)>,
    pub(crate) commandment_slot: Option<usize>,
    // A Runner event enters play once, before payment. Later removals
    // follow it through all runs, breaches and choices made by that play.
    pub(crate) event_slot: Option<usize>,
    // Awaiting the post-discard play window. A parent remains suspended
    // until the child has resolved that window, including any trash via Nuvem.
    pub(crate) completed_operation: Option<CardId>,
    pub(crate) terminal: bool,
    pub(crate) groove: Option<(CardId, Option<usize>)>,
    pub(crate) esa: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum EventToll {
    Initial(&'static str),
    Second(&'static str),
}

impl EventToll {
    fn server(self) -> &'static str {
        match self {
            Self::Initial(s) | Self::Second(s) => s,
        }
    }
}

/// The public play area can reorder cards during access. Keep their
/// original set order too, so shuffle-back uses the right physical copies.
#[derive(Clone, Debug)]
pub(crate) struct AsideCard {
    pub(crate) id: CardId,
    order: usize,
}

/// Private continuation state for the single public resolving card. Slot
/// numbers only refer to a zone that cannot change before the next choice.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pending {
    pub(crate) psi: Option<crate::encounter::psi::Bid>,
    pub(crate) sync: bool,
    pub(crate) sync_tag: bool,
    pub(crate) direct: bool,
    dive_second: bool,
    // IP Enforcement stays in HQ until X has actually been paid.
    payment: Option<(usize, CardId)>,
    pub(crate) recovered: Option<CardId>,
    pub(crate) event_toll: Option<EventToll>,
    pub(crate) aside: Vec<AsideCard>,
    pub(crate) aside_access: bool,
    pub(crate) eye: bool,
    pub(crate) success_tag: Option<SuccessTag>,
    pub(crate) again: bool,
    pub(crate) pool_locked: bool,
    pub(crate) installed: Option<crate::rig::RigTarget>,
    pub(crate) revealed: Vec<CardId>,
    depth_modes: u8,
    expend: Option<CardId>,
    hand: Option<usize>,
    archive: Option<usize>,
    server: Option<&'static str>,
    site: Option<crate::servers::Site>,
    sites: Vec<crate::servers::Site>,
    mode: Option<&'static str>,
    first_mode: Option<&'static str>,
    selected: Vec<usize>,
    heap_start: usize,
    pub(crate) credits: i16,
    pub(crate) power: u8,
    pub(crate) pending_fire: u8,
    unleash_trash: Option<crate::encounter::row::Trash>,
}

impl Pending {
    pub(crate) fn set_aside(&mut self, cards: impl IntoIterator<Item = CardId>) {
        self.aside = cards
            .into_iter()
            .enumerate()
            .map(|(order, id)| AsideCard { id, order })
            .collect();
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SuccessTag {
    Transfer(i16),
    Eye,
    Privileged,
}

fn choice(mode: &'static str, purpose: Option<&'static str>) -> Action {
    Action {
        kind: "choice",
        mode: Some(mode),
        purpose,
        ..Action::default()
    }
}

/// Ordered choices whose public representation has only a text label.
fn text_pair() -> [Action; 2] {
    [true, false].map(|first| Action {
        kind: "choice",
        first_option: Some(first),
        ..Default::default()
    })
}

fn optional(out: &mut Vec<Action>) {
    out.extend([true, false].map(|answer| Action {
        kind: "choice",
        answer: Some(answer),
        purpose: Some("optional"),
        ..Action::default()
    }));
}

pub(crate) fn offer_retry(g: &mut Game) {
    g.effect.mode = Some("offer-retry");
    g.phase = Phase::Effect;
}

// An earlier run-end reaction (e.g. Zahya) can make a remote affordable.
// Match the trigger first and quote the destinations only on resolution.
fn second_targets(g: &Game) -> impl Iterator<Item = &'static str> + '_ {
    g.servers.iter().map(|s| s.id).filter(|&server| {
        server.starts_with("remote")
            && crate::servers::roots::can_run(g, server)
            && can_pay_run(g, server)
    })
}

pub(crate) fn offer_second(g: &mut Game) -> bool {
    if second_targets(g).next().is_none() {
        return false;
    }
    g.effect.mode = Some("remote-confirm");
    g.phase = Phase::Effect;
    true
}

pub(crate) fn run_phase(g: &Game) -> &'static str {
    if g.effect.sync {
        return "initiation";
    }
    // Breach replacements resolve during success. Only an actual breach
    // enters the access queue (e.g. the Mercury/Cupellation choice).
    if g.run.as_ref().is_some_and(|r| r.ended) || g.effect.mode == Some("offer-retry") {
        "run-end"
    } else if crate::reactions::resolving(g, "breach") {
        "breach"
    } else if crate::reactions::resolving(g, "beforeApproach") {
        "approach-server"
    } else {
        "success"
    }
}

pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    let p = &g.effect;
    if p.psi.is_some()
        || p.sync
        || p.payment.is_some()
        || g.rig.funding.is_some()
        || crate::reactions::current(g, "payment")
        || crate::reactions::current(g, "breach")
        || p.recovered.is_some()
        || g.run.as_ref().is_some_and(|r| r.slot.is_some())
    {
        return None;
    }
    if g.resolving.is_some_and(|id| card(id).id == "unleash") {
        return p.site.map(Source::Site);
    }
    if let Some(slot) = p.hand {
        return Some(Source::Hq(slot));
    }
    if let Some(slot) = p.archive {
        return Some(Source::Archive(slot));
    }
    if p.expend.is_some() {
        return g.reactions.paid_source();
    }
    if p.event_toll.is_some()
        && let Some((_, slot)) = g.rig.fire_start
    {
        // A paid run ability may have trashed its own source before the
        // toll. Its rebased heap address survives any intervening damage.
        return slot.map(Source::Heap);
    }
    Some(Source::Playing)
}

pub(crate) fn focus(g: &Game) -> serde_json::Value {
    if crate::reactions::ordering(g) {
        return serde_json::Value::Null;
    }
    if let Some(face) = crate::servers::funding::focus(g) {
        return face;
    }
    if crate::reactions::current(g, "payment") {
        return crate::breakers::focus(g);
    }
    if let Some(b) = g.effect.psi {
        return b.focus(g);
    }
    if g.effect.sync {
        if g.rig.funding.is_some() {
            return crate::rig::credits::focus(g, || serde_json::Value::Null);
        }
        return serde_json::json!({"id":"sync_rerouting"});
    }
    if g.effect.payment.is_some() {
        return serde_json::Value::Null;
    }
    if g.rig.funding.is_some() {
        if crate::reactions::current(g, "breach") {
            return crate::rig::credits::focus(g, || breach::focus(g));
        }
        return crate::rig::credits::focus(
            g,
            || serde_json::json!({"id":card(g.resolving.unwrap()).id}),
        );
    }
    if let Some(id) = g.effect.expend {
        let id = g.effect.hand.map_or(id, |slot| g.deal.corp.hand[slot]);
        let mut face = serde_json::json!({"id":card(id).id});
        if let Some(n) = crate::servers::requirement(g, id) {
            face["advancement"] = serde_json::json!(n);
        }
        return face;
    }
    if crate::reactions::current(g, "breach") {
        return breach::focus(g);
    }
    use serde_json::json;
    if g.effect.event_toll.is_some()
        && let Some((id, _)) = g.rig.fire_start
    {
        return json!({"id":card(id).id});
    }
    let name = card(g.resolving.unwrap()).id.as_str();
    // Even a mandatory skip names the event. The event-specific prompt
    // (for instance sabotage after a successful run) has not opened yet.
    if g.effect.event_toll.is_some() {
        if matches!(name, "overclock" | "concerto" | "aircheck" | "trick_shot") {
            return json!({"id":name,"counters":{"credit":g.effect.credits}});
        }
        return json!({"id":name});
    }
    match name {
        "red_level_clearance" if g.effect.mode.is_some() => operations::install_focus(g),
        "scapegoat" if g.effect.mode.is_some() => json!(null),
        "unleash" if g.effect.site.is_some() => {
            crate::encounter::standalone_focus(g, g.effect.site.unwrap())
        }
        "secure_and_protect" => operations::install_focus(g),
        "big_deal" if g.effect.site.is_none() => json!(null),
        "extract"
        | "game_over"
        | "mutually_assured_destruction"
        | "realloc"
        | "touch_ups"
        | "unleash" => json!(null),
        "chain_reaction"
        | "deep_dive"
        | "scapenet"
        | "hyoubu_precog_manifold"
        | "mitosis"
        | "khusyuk"
        | "focus_group" => {
            json!(null)
        }
        "into_the_depths" if g.effect.mode == Some("install-a-program-from-the-stack") => {
            json!(null)
        }
        "kakurenbo" if g.effect.mode == Some("trash") => json!({"id":name}),
        "ip_enforcement" | "kakurenbo" | "retirement_plan" | "trust_operation" | "peer_review"
        | "pivot" => operations::install_focus(g),
        "sudden_commandment" if g.effect.mode.is_none() => json!(null),
        "simulation_reset" if crate::reactions::ordering(g) => json!(null),
        "digital_rights_management" if g.effect.mode.is_none() => json!(null),
        "bigger_picture" if g.effect.mode.is_some() => json!(null),
        "cultivate" | "chastushka" | "illumination" | "harmony_ar_therapy" | "burner" => {
            json!(null)
        }
        "meeting_of_minds" if g.effect.mode.is_some() => json!(null),
        "reprise" if g.effect.mode.is_none() => json!(null),
        "running_hot" | "finality" => json!(null),
        "key_performance_indicators" if g.effect.mode == Some("draw-and-shuffle") => json!(null),
        "key_performance_indicators" if g.effect.mode == Some("install-ice-for-free") => g
            .effect
            .hand
            .map_or(json!(null), |i| json!({"id":card(g.deal.corp.hand[i]).id})),
        "spree" => json!({"id":name,"counters":{"power":g.effect.power}}),
        "rejig" | "spark_of_inspiration" => json!(null),
        "window_of_opportunity" if g.effect.mode.is_none() => json!(null),
        "rigging_up" if g.effect.mode == Some("charge") => json!({"id":name}),
        "corporate_hospitality" | "rigging_up" | "scrounge" => json!(null),
        "bahia_bands" if g.effect.mode.is_none() && g.effect.credits > 0 => {
            json!({"id":name,"counters":{"credit":g.effect.credits}})
        }
        "katorga_breakout" if g.run.is_some() => json!(null),
        "lie_low" if g.effect.mode.is_some() => json!(null),
        "bahia_bands" | "privileged_access" if g.effect.mode.is_some() => json!(null),
        "mindscaping" if g.effect.mode.is_some() => json!(null),
        "business_as_usual" if matches!(g.effect.mode, Some("advance" | "remove-virus")) => {
            json!(null)
        }
        "top_down_solutions"
        | "digital_rights_management"
        | "active_policing"
        | "greasing_the_palm"
            if g.effect.mode != Some("bonus") =>
        {
            match g.effect.hand {
                Some(slot) => {
                    let id = g.deal.corp.hand[slot];
                    let mut face = json!({"id": card(id).id});
                    if let Some(n) = crate::servers::requirement(g, id) {
                        face["advancement"] = json!(n);
                    }
                    face
                }
                None => json!(null),
            }
        }
        "reanimation_protocol" => match g.effect.archive {
            Some(slot) => {
                let mut face = json!({"id":card(g.discard[0][slot]).id});
                if !g.archives_public[slot] {
                    face["facedown"] = json!(true);
                }
                face
            }
            None => json!(null),
        },
        "concerto" | "aircheck" | "trick_shot" => {
            json!({"id":name, "counters":{"credit":g.effect.credits}})
        }
        _ => json!({"id":name}),
    }
}

pub fn play(g: &mut Game, slot: usize, id: CardId) -> Result<(), &'static str> {
    let c = card(id);
    let name = c.id.as_str();
    let clicks = crate::menu::play_clicks(g, c);
    let i = g.side as usize;
    g.clicks[i] = g.clicks[i]
        .checked_sub(clicks)
        .ok_or("Missing play clicks")?;
    g.resolving = Some(id);
    g.phase = Phase::Effect;
    if g.side == Side::Runner {
        g.delayed.event_slot = Some(crate::run::event_slot(g));
        g.deal.runner.hand.remove(slot);
        return pay_event(g, id, None);
    }
    if name == "ip_enforcement" {
        g.resolving = None;
        g.effect.payment = Some((slot, id));
        return operations::begin_recovery(g);
    }
    let cost = c.cost.ok_or("Unknown cost")?;
    if g.credits[0] < cost {
        return Err("Cannot pay operation cost");
    }
    g.credits[0] -= cost;
    if c.subtypes.iter().any(|s| s == "double") {
        g.servers.double_turn = Some(g.serial);
    }
    g.deal.corp.hand.remove(slot);
    crate::identity::played_operation(g)?;
    start_effect(g, name)
}

fn pay_event(g: &mut Game, id: CardId, contribution: Option<i16>) -> Result<(), &'static str> {
    use crate::rig::credits::{self, Purpose};
    let cost = crate::rig::event_price(g, id).ok_or("Unknown event price")?;
    credits::pay_then(g, Purpose::Play, cost, contribution, |g| {
        let id = g.resolving.ok_or("Missing paid event")?;
        crate::rig::played(g, id)
    })
}

pub(crate) fn after_played(g: &mut Game) -> Result<(), &'static str> {
    let id = g.resolving.ok_or("Missing announced event")?;
    let c = card(id);
    if matches!(
        c.id.as_str(),
        "transfer_of_wealth" | "tailgate" | "eye_for_an_eye"
    ) && !can_pay_run(g, "hq")
    {
        // The event was paid and played, even when the run itself is denied.
        g.effect.event_toll = Some(EventToll::Initial("hq"));
        return Ok(());
    }
    if events::supported(&c.id)
        || matches!(
            c.id.as_str(),
            "wildcat_strike"
                | "overclock"
                | "clean_getaway"
                | "transfer_of_wealth"
                | "eye_for_an_eye"
                | "tread_lightly"
                | "jailbreak"
                | "mutual_favor"
        )
    {
        return start_effect(g, &c.id);
    }
    crate::rig::event(g, id)
}

fn start_effect(g: &mut Game, name: &'static str) -> Result<(), &'static str> {
    match name {
        _ if operations::supported(name) => return operations::play(g, name),
        _ if events::supported(name) => return events::play(g, name),
        "neurospike" => return operations::damage(g, usize::from(g.scored_this_turn), false),
        "hansei_review" => {
            crate::corp::income(g, 10);
            if g.phase != Phase::Agenda && g.deal.corp.hand.is_empty() {
                finish(g)
            }
        }
        "sprint" => {
            draw_corp(g, 3);
        }
        "fully_operational" => {
            g.modes_left = 1 + g
                .servers
                .iter()
                .filter(|s| s.id.starts_with("remote") && !s.root.is_empty() && !s.ice.is_empty())
                .count();
        }
        "transfer_of_wealth" | "eye_for_an_eye" => {
            return crate::run::initiate(
                g,
                Action {
                    kind: "run",
                    server: Some("hq"),
                    ..Action::default()
                },
            );
        }
        "wildcat_strike" => g.side = Side::Corp,
        "focus_group" => {}
        "seamless_launch" | "retribution" | "mutual_favor" => {
            let mut targets = vec![];
            options(g, &mut targets);
            if targets.is_empty() {
                if name == "mutual_favor" {
                    shuffle_stack(g);
                }
                finish(g)
            }
        }
        "public_trail" if g.credits[1] < 8 => {
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
            finish(g)
        }
        "public_trail" => g.side = Side::Runner,
        "predictive_planogram" | "overclock" | "clean_getaway" | "tread_lightly" | "jailbreak" => {}
        _ => return Err("Unsupported card effect"),
    }
    Ok(())
}

pub(crate) fn begin_income(g: &mut Game, id: CardId, cost: i16, gain: i16, replay: bool) {
    g.clicks[0] -= 1;
    g.credits[0] -= cost;
    g.phase = Phase::Effect;
    g.resolving = Some(id);
    if replay {
        g.effect.mode = Some("replay");
    }
    crate::corp::income(g, gain);
}

// The first agenda or operation payout can suspend the operation itself.
// Keep the source visible in play until the optional draw resolves.
pub(crate) fn after_income(g: &mut Game) -> Result<(), &'static str> {
    let id = g.resolving.ok_or("Missing operation after Zwicky draw")?;
    match card(id).id.as_str() {
        "petty_cash" if g.effect.mode == Some("replay") => {
            g.clicks[0] += 1;
            g.servers.removed.push(id);
            g.resolving = None;
        }
        "hansei_review" if !g.deal.corp.hand.is_empty() => return Ok(()),
        "predictive_planogram" => {
            if g.effect.mode == Some("draw") && !draw_corp(g, 3) {
                return Ok(());
            }
        }
        "fully_operational" if g.modes_left > 0 => return Ok(()),
        "hedge_fund"
        | "government_subsidy"
        | "petty_cash"
        | "your_digital_life"
        | "hansei_review"
        | "armed_asset_protection"
        | "bigger_picture"
        | "fully_operational" => {}
        #[cfg(feature = "catalog-probe")]
        _ if matches!(effect(id), Some(Effect::Gain3 | Effect::Gain15)) => {}
        "nonequivalent_exchange" => return Ok(()),
        name => return operations::after_income(g, name),
    }
    finish(g);
    Ok(())
}

pub fn finish(g: &mut Game) {
    if g.effect.expend.is_some() {
        g.reactions.clear_paid_source();
    }
    g.effect = Pending::default();
    g.delayed.event_slot = None;
    if let Some(id) = g.resolving.take() {
        if card(id).side.is_corp() {
            g.delayed.completed_operation = Some(id);
        }
        if matches!(
            card(id).id.as_str(),
            "argus_crackdown"
                | "napd_cordon"
                | "hyoubu_precog_manifold"
                | "sync_rerouting"
                | "next_activation_command"
        ) {
            g.delayed.lockdown = Some(id);
            g.delayed.lockdown_slot = Some(g.servers.removed.len());
        } else if g.servers.plutus == Some(id) && g.delayed.operation_parents.is_empty()
            || matches!(
                card(id).id.as_str(),
                "harmony_ar_therapy"
                    | "kakurenbo"
                    | "hypoxia"
                    | "ashen_epilogue"
                    | "kompromat"
                    | "take_a_dive"
                    | "simulation_reset"
                    | "big_deal"
            )
        {
            g.servers.removed.push(id);
        } else if card(id).side.is_corp() {
            g.archive(id, true)
        } else {
            g.discard[1].push(id);
            // A resolved event normally gets trashed by the game. An event
            // removed from play or shuffled back never reaches this branch.
            crate::rig::event_trashed(g);
        }
    }
    g.side = g.active;
    g.phase = Phase::Response;
    if g.delayed.operation_parents.is_empty() {
        g.delayed.commandment_slot = None;
    }
}

/// Play follows the operation's own effect and discard. A Terminal takes
/// the remaining clicks after its play window, before resuming its parent.
pub(crate) fn after_play(g: &mut Game) -> Result<(), &'static str> {
    let Some(id) = g.delayed.completed_operation.take() else {
        return Ok(());
    };
    if g.winner.is_some() {
        return Ok(());
    }
    if g.active.is_corp() && card(id).subtypes.iter().any(|s| s == "terminal") {
        crate::identity::on_play(g, |g| {
            g.clicks[0] = 0;
            g.delayed.terminal = true;
            resume_parent(g)
        })
    } else {
        crate::identity::on_play(g, resume_parent)
    }
}

fn resume_parent(g: &mut Game) -> Result<(), &'static str> {
    if let Some((id, first)) = g.delayed.operation_parents.pop() {
        g.resolving = Some(id);
        operations::after_commandment(g, first);
        // A parent with no bonus prompt also finishes in this decision.
        return after_play(g);
    }
    Ok(())
}

fn can_pay_run(g: &Game, server: &str) -> bool {
    // Aircheck locks the pool but funds the toll itself. Trick Shot and
    // publicity credits are only spendable during an active run.
    let funds = if g.effect.pool_locked {
        g.effect.credits
    } else {
        g.credits[1]
    };
    funds >= crate::identity::run_cost(g, server)
        && g.clicks[1] >= crate::servers::roots::run_clicks(g, server)
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if crate::reactions::current(g, "payment") {
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
        return;
    }
    if let Some(b) = g.effect.psi {
        return b.options(g, out);
    }
    if g.effect.sync && g.rig.funding.is_none() {
        return optional(out);
    }
    if g.effect.payment.is_some() {
        return operations::options(g, "ip_enforcement", out);
    }
    if g.rig.funding.is_some() {
        out.extend(crate::rig::credits::choices(g).map(|n| Action {
            kind: "choice",
            contribution: Some(n),
            ..Default::default()
        }));
        return;
    }
    if let Some(toll) = g.effect.event_toll {
        if !can_pay_run(g, toll.server()) {
            out.push(Action {
                kind: "choice",
                ..Default::default()
            });
            return;
        }
        out.extend([true, false].map(|answer| Action {
            kind: "choice",
            answer: Some(answer),
            ..Default::default()
        }));
        return;
    }
    if let Some(id) = g.effect.expend {
        return expend::options(g, id, out);
    }
    if crate::reactions::current(g, "breach") {
        return breach::options(g, out);
    }
    let name = card(g.resolving.unwrap()).id.as_str();
    match name {
        _ if operations::supported(name) => operations::options(g, name, out),
        _ if events::choice_event(g, name) => events::options(g, name, out),
        "hansei_review" | "sprint" => {
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                if g.recycled != Some(i) {
                    out.push(Action {
                        kind: "select",
                        hand: Some(i),
                        id: Some(id),
                        purpose: Some(if name == "sprint" { "recycle" } else { "trash" }),
                        ..Action::default()
                    });
                }
            }
        }
        "fully_operational" => out.extend(["gain-2-credits", "draw-2-cards"].map(|mode| Action {
            kind: "choice",
            mode: Some(mode),
            purpose: Some("mode"),
            ..Action::default()
        })),
        "mutual_favor" => {
            if g.revealed.is_some() {
                out.extend([true, false].map(|answer| Action {
                    kind: "choice",
                    answer: Some(answer),
                    ..Action::default()
                }));
                return;
            }
            for (i, &id) in g.deal.runner.deck.iter().enumerate() {
                if card(id).subtypes.iter().any(|s| s == "icebreaker") {
                    out.push(Action {
                        kind: "select",
                        id: Some(id),
                        stack_slot: Some(i),
                        ..Action::default()
                    });
                }
            }
            out.sort_by_key(crate::menu::search_key);
            if !out.is_empty() {
                out.push(Action {
                    kind: "choice",
                    mode: Some("decline"),
                    ..Action::default()
                });
            }
        }
        "retribution" => {
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if matches!(card(p.id).kind, Kind::Hardware | Kind::Program) {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("trash"),
                        id: Some(p.id),
                        rig: Some(i),
                        ..Action::default()
                    });
                }
            }
        }
        "public_trail" => {
            let choice = Action {
                kind: "choice",
                purpose: Some("mode"),
                ..Action::default()
            };
            out.push(Action {
                mode: Some("take-tag"),
                ..choice
            });
            out.push(Action {
                mode: Some("pay"),
                credit_cost: Some(8),
                ..choice
            });
        }
        "focus_group" if g.effect.mode.is_none() => {
            out.extend(type_choices(operation_types(g)));
        }
        "focus_group" if g.effect.mode == Some("amount") => {
            out.extend((0..=g.effect.credits).map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Default::default()
            }));
        }
        "focus_group" | "seamless_launch" => {
            let pick = Action {
                kind: "select",
                purpose: Some("advance"),
                ..Action::default()
            };
            for s in g.servers.iter() {
                for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                    for (i, p) in row.iter().enumerate() {
                        if name == "focus_group" || p.serial != g.serial {
                            out.push(Action {
                                id: Some(p.id),
                                site: Some((s.id, ice, i)),
                                ..pick
                            });
                        }
                    }
                }
            }
            for (i, p) in g.rig.pieces.iter().enumerate() {
                if name == "focus_group" || p.installed != g.serial {
                    out.push(Action {
                        id: Some(p.id),
                        rig: Some(i),
                        ..pick
                    });
                }
            }
        }
        "predictive_planogram" | "wildcat_strike" => {
            for mode in ["gain", "draw", "gain-draw", "draw-gain"] {
                if mode.contains('-') && (name == "wildcat_strike" || g.tags == 0) {
                    break;
                }
                out.push(Action {
                    kind: "choice",
                    mode: Some(mode),
                    purpose: Some("mode"),
                    ..Action::default()
                });
            }
        }
        _ => {
            for server in g.servers.iter() {
                if !crate::servers::roots::can_run(g, server.id) {
                    continue;
                }
                if match name {
                    "jailbreak" | "aircheck" | "take_a_dive" => matches!(server.id, "hq" | "rd"),
                    "s_dobrado" => matches!(server.id, "hq" | "rd" | "archives"),
                    _ => true,
                } {
                    out.push(Action {
                        kind: "choice",
                        mode: Some(server.id),
                        purpose: Some("run"),
                        ..Action::default()
                    });
                }
            }
        }
    }
}

pub(crate) fn shuffle_stack(g: &mut Game) {
    if let Some(s) = &mut g.samples {
        s.extend((2..=g.deal.runner.deck.len()).rev())
    }
    g.deal.shuffle(false);
}

pub(crate) fn draw_corp(g: &mut Game, count: usize) -> bool {
    let hand = g.deal.corp.hand.len();
    if g.deal.draw(true, count).is_ok() {
        if !g.effect.aside_access
            && let Some(r) = &mut g.run
        {
            r.central_draw(hand..g.deal.corp.hand.len());
        }
        return true;
    }
    g.winner = Some(Side::Runner);
    g.reason = Some("exhaustion");
    g.phase = Phase::Finished;
    false
}

// Only operation psi games automatically commit zero for a player who
// cannot pay. A sealed first bid must not debit either player's credits.
fn manifold_result(
    g: &mut Game,
    paid: crate::encounter::psi::Committed,
) -> Result<(), &'static str> {
    paid.then(g, Phase::Effect, crate::reactions::resume, |g| {
        crate::rig::Stop::Success.attempt(g)
    })
}

pub(crate) fn manifold(
    g: &mut Game,
    mut bid: crate::encounter::psi::Bid,
) -> Result<(), &'static str> {
    use crate::encounter::psi::Bid;
    use crate::rig::credits::{Purpose, money};
    g.phase = Phase::Effect;
    if matches!(bid, Bid::Corp) && g.credits[0] == 0 {
        bid = Bid::Runner(0);
    }
    g.side = if matches!(bid, Bid::Corp) {
        Side::Corp
    } else {
        Side::Runner
    };
    if matches!(bid, Bid::Runner(_)) && money(g, Purpose::Other) == 0 {
        match bid.commit_amount(g, 0)? {
            Some(paid) => return manifold_result(g, paid),
            None => return Err("Unexpected funding for zero psi bid"),
        }
    } else {
        g.effect.psi = Some(bid);
    }
    Ok(())
}

// A run event's continuation also resolves when the run itself was
// declined or unaffordable. Only a real run opens the run-end window.
pub(crate) fn after_run_attempt(g: &mut Game) {
    if g.resolving.is_some_and(|id| card(id).id == "direct_access") {
        g.effect.direct = true;
        g.phase = Phase::Effect;
    } else {
        finish(g);
    }
}

pub fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if crate::reactions::current(g, "payment") {
        return crate::rig::credits::resolve_outside(g, a);
    }
    if let Some(mut b) = g.effect.psi.take() {
        g.side = Side::Runner;
        return match b.commit(g, a)? {
            None => manifold(g, b),
            Some(paid) => manifold_result(g, paid),
        };
    }
    if g.effect.sync {
        let paying = g.rig.funding.is_some() || a.answer.ok_or("Missing SYNC payment")?;
        if paying {
            let Some(receipts) = crate::rig::credits::allocate_toll(g, 4, a.contribution)? else {
                return Ok(());
            };
            return receipts.then(g, Phase::Effect, |g| {
                g.effect.sync = false;
                g.phase = Phase::Initiation;
                Ok(())
            });
        }
        g.effect.sync = false;
        g.phase = Phase::Initiation;
        g.effect.sync_tag = crate::identity::take_tag(g)?;
        return Ok(());
    }
    if g.effect.payment.is_some() {
        return operations::resolve(g, "ip_enforcement", a);
    }
    if g.rig.funding.is_some() {
        if crate::reactions::current(g, "breach") {
            return breach::resolve(g, a);
        }
        return pay_event(g, g.resolving.ok_or("Missing event")?, a.contribution);
    }
    if let Some(toll) = g.effect.event_toll.take() {
        if !can_pay_run(g, toll.server()) {
            if a.answer.is_some() {
                return Err("Unaffordable run must be skipped");
            }
        } else if a.answer.ok_or("Missing run toll decision")? {
            return match toll {
                EventToll::Initial(server) => crate::run::accepted_toll(g, server),
                EventToll::Second(server) => crate::run::second_run(g, server),
            };
        }
        if matches!(toll, EventToll::Second(_)) {
            crate::run::finish(g);
            return Ok(());
        }
        g.rig.fire_start = None;
        after_run_attempt(g);
        return Ok(());
    }
    if let Some(id) = g.effect.expend {
        return expend::resolve(g, id, a);
    }
    if crate::reactions::current(g, "breach") {
        return breach::resolve(g, a);
    }
    let name = card(g.resolving.ok_or("Missing event")?).id.as_str();
    match name {
        _ if operations::supported(name) => return operations::resolve(g, name, a),
        _ if events::choice_event(g, name) => return events::resolve(g, name, a),
        "hansei_review" => {
            let hand = a.hand.ok_or("Missing HQ trash")?;
            return crate::reactions::hq::trash(g, &[hand], false, |g| {
                finish(g);
                Ok(())
            });
        }
        "sprint" => {
            let i = a.hand.ok_or("Missing recycle target")?;
            let Some(first) = g.recycled.take() else {
                g.recycled = Some(i);
                return Ok(());
            };
            if i == first {
                return Err("Cannot select the same copy twice");
            }
            let piles = &mut g.deal.corp;
            // Moving a card into R&D puts it on top, in selection order.
            // The next shuffle consumes exactly the referee's random stream.
            let one = piles.hand.remove(first);
            let two = piles.hand.remove(i - usize::from(i > first));
            piles.deck.extend([two, one]);
            piles.deck.rotate_right(2);
            if let Some(s) = &mut g.samples {
                s.extend((2..=piles.deck.len()).rev());
            }
            g.deal.shuffle(true);
        }
        "fully_operational" => {
            match a.mode {
                Some("gain-2-credits") => crate::corp::income(g, 2),
                Some("draw-2-cards") => {
                    if !draw_corp(g, 2) {
                        return Ok(());
                    }
                }
                _ => return Err("Unsupported Fully Operational choice"),
            }
            g.modes_left -= 1;
            if g.phase == Phase::Agenda || g.modes_left > 0 {
                return Ok(());
            }
        }
        "mutual_favor" => {
            if let Some(id) = g.revealed.take() {
                if a.answer == Some(true) {
                    // The revealed breaker installs directly from the event.
                    // Keep it resolving through MU, funding and damage choices.
                    return crate::rig::install_from_effect(g, id, 0);
                }
                g.deal.runner.hand.push(id);
            } else {
                let selected = a.stack_slot.map(|i| g.deal.runner.deck.remove(i));
                shuffle_stack(g);
                if let Some(id) = selected {
                    if g.success && crate::rig::can_install(g, id) {
                        g.revealed = Some(id);
                        return Ok(());
                    }
                    g.deal.runner.hand.push(id);
                }
            }
        }
        "retribution" => {
            let index = a.rig.ok_or("Missing trash target")?;
            return crate::servers::roots::utility::effect_trash(g, &[index], |g| {
                finish(g);
                Ok(())
            });
        }
        "public_trail" => {
            if a.mode == Some("pay") {
                g.credits[1] -= 8;
            } else if crate::identity::take_tag(g)? {
                return Ok(());
            }
        }
        "focus_group" if g.effect.mode.is_none() => {
            let k = a.runner_type.ok_or("Missing card type")?;
            let kind = operation_types(g)
                .get(usize::from(k))
                .ok_or("Invalid card type")?;
            operations::reveal_grip(g);
            let count = g
                .deal
                .runner
                .hand
                .iter()
                .filter(|&&id| card(id).kind == *kind)
                .count();
            if count > 0 && g.credits[0] > 0 {
                g.effect.mode = Some("amount");
                g.effect.credits = g.credits[0].min(count as i16);
                return Ok(());
            }
        }
        "focus_group" if g.effect.mode == Some("amount") => {
            let n = a
                .contribution
                .filter(|n| (0..=g.effect.credits).contains(n))
                .ok_or("Invalid payment")?;
            if n > 0 {
                g.effect.mode = Some("advance");
                g.effect.credits = n;
                let mut targets = vec![];
                options(g, &mut targets);
                if !targets.is_empty() {
                    return Ok(());
                }
            }
        }
        "focus_group" | "seamless_launch" => {
            let n = if name == "focus_group" {
                g.credits[0] -= g.effect.credits;
                u8::try_from(g.effect.credits).map_err(|_| "Invalid advancement count")?
            } else {
                2
            };
            let counters = if let Some(i) = a.rig {
                &mut g
                    .rig
                    .pieces
                    .get_mut(i)
                    .ok_or("Missing grip target")?
                    .advancement
            } else {
                &mut g
                    .servers
                    .get_mut(a.site.ok_or("Missing destination")?)
                    .ok_or("Invalid server")?
                    .advancement
            };
            *counters = counters.checked_add(n).ok_or("Advancement overflow")?;
        }
        "predictive_planogram" | "wildcat_strike" => {
            let corp = name == "predictive_planogram";
            for effect in a.mode.ok_or("Missing mode")?.split('-') {
                match effect {
                    "draw" if !corp => return crate::rig::economy::finish(g, 0, 4),
                    "draw" => {
                        if g.deal.draw(true, 3).is_err() {
                            g.phase = Phase::Finished;
                            g.winner = Some(Side::Runner);
                            g.reason = Some("exhaustion");
                            return Ok(());
                        }
                    }
                    "gain" if corp => {
                        crate::corp::income(g, 3);
                        if g.phase == Phase::Agenda {
                            if a.mode == Some("gain-draw") {
                                g.effect.mode = Some("draw");
                            }
                            return Ok(());
                        }
                    }
                    "gain" => g.credits[1] += 6,
                    _ => return Err("Invalid reward"),
                }
            }
        }
        _ => {
            return crate::run::initiate(
                g,
                Action {
                    kind: "run",
                    server: a.mode,
                    ..Action::default()
                },
            );
        }
    }
    finish(g);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    use crate::menu::test_game;

    fn menu(g: &Game) -> Vec<Action> {
        let mut out = vec![];
        g.actions(&mut out);
        out
    }

    fn pick(g: &mut Game, find: impl Fn(&Action) -> bool) {
        let actions = menu(g);
        let action = actions
            .iter()
            .find(|a| find(a))
            .unwrap_or_else(|| panic!("No matching {:?} action among {actions:?}", g.phase));
        g.apply(*action).unwrap();
    }

    fn play_first(g: &mut Game) {
        pick(g, |a| a.kind == "play" && a.hand == Some(0));
    }

    fn to_breach(g: &mut Game) {
        for _ in 0..7 {
            pick(g, |a| a.kind == "continue");
        }
    }

    #[test]
    fn hansei_review_stays_in_play_until_hq_trash_reactions_finish() {
        for name in [
            "vaporframe_fabricator",
            "nanoetching_matrix",
            "calvin_b4l3y",
            "public_access_plaza",
        ] {
            let mut g = test_game(Side::Corp, &["hansei_review", name, "hedge_fund"], 3, 5);
            let op = id("hansei_review").unwrap();
            let asset = id(name).unwrap();
            let clones = id("au_co_the_gold_standard_in_clones").unwrap();
            g.identities[0] = clones;
            g.archive(asset, false);
            play_first(&mut g);
            let mut ordinary = g.clone();
            pick(&mut ordinary, |a| a.hand == Some(1));
            assert_eq!(
                (ordinary.phase, ordinary.servers.clone_power),
                (Phase::Response, 1)
            );
            pick(&mut g, |a| a.hand == Some(0));
            assert_eq!(g.resolving, Some(op));
            assert_eq!(g.servers.clone_power, 0);
            assert_eq!(g.discard[0], [asset, asset]);
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            assert!(order.iter().all(|a| a.trigger == Some("trash")));
            assert_eq!((order[0].archives, order[0].id), (Some(1), Some(asset)));
            assert_eq!((order[1].archives, order[1].id), (None, Some(clones)));
            for first in order {
                let mut branch = g.clone();
                branch.apply(first).unwrap();
                assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
                assert!(branch.resolving.is_none());
                assert_eq!(branch.credits[0], 10);
                assert_eq!(branch.discard[0], [asset, asset, op]);
                assert_eq!(branch.archives_public, [false, false, true]);
                assert_eq!(branch.servers.clone_power, 1);
            }
        }
    }

    #[test]
    fn lockdown_keeps_its_public_slot_across_later_removals_and_plays() {
        for (asset, lockdown) in [
            ("spin_doctor", "argus_crackdown"),
            ("moon_pool", "sync_rerouting"),
        ] {
            let mut g = test_game(
                Side::Corp,
                &[asset, lockdown, "predictive_planogram"],
                3,
                12,
            );
            let earlier = id("spin_doctor").unwrap();
            let runner = id("devil_charm").unwrap();
            g.servers.removed.extend([earlier, runner]);
            g.archive(id("palisade").unwrap(), false);
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
            pick(&mut g, |a| a.kind == "rez");
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
            play_first(&mut g);
            pick(&mut g, |a| a.kind == "ability" && a.id == id(asset).ok());
            let other = |g: &Game| crate::run::other_cards(g, Side::Corp).collect::<Vec<_>>();
            let mut expected = vec![earlier, id(lockdown).unwrap(), id(asset).unwrap()];
            assert_eq!(other(&g), expected);
            assert_eq!(
                crate::run::other_cards(&g, Side::Runner).collect::<Vec<_>>(),
                [runner]
            );
            for _ in 0..4 {
                if g.phase == Phase::Action {
                    break;
                }
                pick(&mut g, |a| {
                    a.kind == "continue" || a.mode == Some("decline")
                });
            }
            assert_eq!(g.phase, Phase::Action);
            play_first(&mut g);
            expected.push(id("predictive_planogram").unwrap());
            assert_eq!(other(&g), expected);
        }
    }

    #[test]
    fn mandate_remains_before_its_lockdown_until_the_bonus_is_resolved() {
        let mut g = test_game(Side::Corp, &["sudden_commandment", "napd_cordon"], 3, 9);
        g.points[0] = 3;
        play_first(&mut g);
        pick(&mut g, |a| a.hand == Some(0));
        let lockdown = id("napd_cordon").unwrap();
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [id("sudden_commandment").unwrap(), lockdown]
        );
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [lockdown]
        );
    }

    #[test]
    fn bring_them_home_commits_the_first_two_before_optional_terminal_shuffle() {
        let mut g = test_game(Side::Corp, &["bring_them_home"], 3, 10);
        g.rig.stole = true;
        g.points[1] = 3;
        g.deal.runner.hand = ["fermenter", "sure_gamble", "buzzsaw"]
            .map(|n| id(n).unwrap())
            .to_vec();
        let count = g.deal.runner.deck.len();
        play_first(&mut g);
        assert_eq!(g.deal.runner.deck.len(), count + 2);
        assert_eq!(g.deal.runner.hand.len(), 1);
        let mut no = g.clone();
        pick(&mut no, |a| a.answer == Some(false));
        assert_eq!(no.deal.runner.deck, g.deal.runner.deck);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.runner.deck.len(), count + 3);
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.credits[0], no.credits[0] - 2);
        assert_eq!((g.clicks[0], no.clicks[0]), (0, 0));
    }

    #[test]
    fn focus_group_counts_the_named_type_and_requires_an_advance_target_to_pay() {
        let mut g = test_game(Side::Corp, &["focus_group"], 3, 7);
        g.success = true;
        g.deal.runner.hand = ["sure_gamble", "fermenter", "sure_gamble"]
            .map(|n| id(n).unwrap())
            .to_vec();
        play_first(&mut g);
        assert_eq!(menu(&g).len(), 4);
        let mut other = g.clone();
        pick(&mut other, |a| a.runner_type == Some(1));
        assert_eq!(other.phase, Phase::Response);
        pick(&mut g, |a| a.runner_type == Some(0));
        assert_eq!(
            menu(&g)
                .iter()
                .map(|a| a.contribution.unwrap())
                .collect::<Vec<_>>(),
            [0, 1, 2]
        );
        pick(&mut g, |a| a.contribution == Some(2));
        assert_eq!(g.phase, Phase::Response);
        assert_eq!(g.credits[0], other.credits[0]);
    }

    #[test]
    fn scrounge_rebuilds_the_heap_after_install_before_the_optional_move() {
        let mut g = test_game(Side::Runner, &["scrounge"], 3, 4);
        let program = id("fermenter").unwrap();
        let other = id("sure_gamble").unwrap();
        g.discard[1] = vec![program, other, program];
        play_first(&mut g);
        assert_eq!(g.clicks[1], 1);
        assert_eq!(menu(&g).len(), 2);
        pick(&mut g, |a| {
            a.heap == Some(0) && a.purpose == Some("install")
        });
        assert_eq!(g.credits[1], 2);
        assert_eq!(g.rig.pieces.last().unwrap().id, program);
        assert_eq!(menu(&g).len(), 2);
        pick(&mut g, |a| {
            a.heap == Some(1) && a.purpose == Some("discard")
        });
        assert_eq!(g.deal.runner.deck.last(), Some(&program));
        assert_eq!(g.discard[1], vec![other, id("scrounge").unwrap()]);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn scrounge_keeps_the_bottom_choice_when_the_install_is_unaffordable() {
        let mut g = test_game(Side::Runner, &["scrounge"], 2, 1);
        let program = id("fermenter").unwrap();
        g.discard[1] = vec![program];
        play_first(&mut g);
        assert!(menu(&g).iter().all(|a| a.purpose == Some("discard")));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.discard[1][0], program);
    }

    #[test]
    fn failed_backup_run_offers_a_retry_but_voluntary_shred_exit_is_free() {
        for name in ["always_have_a_backup_plan", "shred"] {
            let mut g = test_game(Side::Runner, &[name], 2, 4);
            play_first(&mut g);
            pick(&mut g, |a| a.mode == Some("rd"));
            for _ in 0..8 {
                if g.phase == Phase::Jack {
                    break;
                }
                pick(&mut g, |a| a.kind == "continue");
            }
            pick(&mut g, |a| a.kind == "jack-out");
            if name == "always_have_a_backup_plan" {
                assert_eq!(run_phase(&g), "run-end");
                pick(&mut g, |a| a.answer == Some(false));
            }
            assert!(g.run.is_none());
            assert_eq!(g.clicks[1], 1);
            assert_eq!(g.discard[1].last().copied(), id(name).ok());
        }
    }

    #[test]
    fn terminal_play_still_offers_mercia_before_discard() {
        let mut g = test_game(
            Side::Corp,
            &["mercia_b4ll4rd", "oppo_research", "tithe"],
            3,
            10,
        );
        g.identities[0] = id("mirrormorph_endless_iteration").unwrap();
        g.rig.stole = true;
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        pick(&mut g, |a| a.kind == "rez");
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "credit");
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        let before = g.credits[0];
        play_first(&mut g);
        // Mirrormorph pays for three distinct actions before Mercia.
        assert_eq!(g.credits[0], before - 2 + 1);
        assert_eq!((g.phase, g.tags, g.clicks[0]), (Phase::RootChoice, 2, 0));
        assert_eq!(g.discard[0], [id("oppo_research").unwrap()]);
        let mut decline = g.clone();
        pick(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.phase, Phase::End);
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("rd"));
        assert_eq!(g.phase, Phase::End);
        assert_eq!(g.servers.sites[1].ice[0].id, id("tithe").unwrap());
        assert_eq!(g.servers.sites[1].root[0].id, id("mercia_b4ll4rd").unwrap());
    }

    #[test]
    fn terminal_play_preserves_clicks_during_the_tag_reaction() {
        let mut g = test_game(Side::Corp, &["oppo_research"], 3, 2);
        g.rig.stole = true;
        g.identities[0] = id("nbn_reality_plus").unwrap();
        play_first(&mut g);
        assert_eq!((g.phase, g.tags, g.clicks[0]), (Phase::Identity, 2, 2));
        pick(&mut g, |a| a.mode == Some("gain"));
        assert_eq!((g.phase, g.credits[0], g.clicks[0]), (Phase::End, 2, 0));
    }

    #[test]
    fn hyoubu_cannot_fund_expend_but_pays_before_the_first_search_choice() {
        let mut g = test_game(Side::Corp, &["tocsin", "tree_line"], 2, 0);
        g.identities[0] = id(crate::identity::HYOUBU).unwrap();
        g.deal.corp.deck = vec![id("palisade").unwrap()];
        assert!(!menu(&g).iter().any(|a| a.kind == "expend"));
        g.credits[0] = 1;
        pick(&mut g, |a| a.kind == "expend" && a.hand == Some(0));
        assert_eq!(g.credits[0], 1);
        assert_eq!(g.archives_public, [true]);
        pick(&mut g, |a| a.id == id("palisade").ok());
        assert_eq!(g.phase, Phase::Response);
        g.phase = Phase::Action;
        pick(&mut g, |a| a.kind == "expend" && a.hand == Some(0));
        assert_eq!(g.credits[0], 0);
    }

    #[test]
    fn tocsin_search_masks_positions_and_shuffles_once_before_nuvem() {
        let mut g = test_game(Side::Corp, &["tocsin"], 1, 1);
        g.identities[0] = id("nuvem_sa_law_of_the_land").unwrap();
        g.deal.corp.deck = [
            "palisade",
            "hedge_fund",
            "pharos",
            "tithe",
            "ballista",
            "spin_doctor",
        ]
        .map(|s| id(s).unwrap())
        .into();
        let mut shuffled = g.clone();
        shuffled.deal.corp.deck.reverse();
        let source = |a: &Action| a.kind == "expend";
        pick(&mut g, source);
        pick(&mut shuffled, source);
        assert_eq!(g.archives_public, [true]);
        assert!(g.resolving.is_none());
        assert_eq!((g.clicks[0], g.credits[0]), (0, 0));
        let visible = |game: &Game| {
            menu(game)
                .into_iter()
                .map(|a| {
                    assert!(a.deck_position.is_none());
                    (a.kind, a.id, a.mode)
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(visible(&g), visible(&shuffled));
        let before = g.deal.chance.counter();
        pick(&mut g, |a| a.id == id("pharos").ok());
        assert_eq!(g.deal.chance.counter(), before);
        assert_eq!(g.deal.corp.hand, [id("pharos").unwrap()]);
        let mut expected = g.deal.corp.deck.clone();
        expected.retain(|&c| Some(c) != id("ballista").ok());
        g.deal.chance.clone().shuffle(&mut expected);
        pick(&mut g, |a| a.id == id("ballista").ok());
        assert_eq!(g.deal.corp.deck, expected);
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(crate::identity::focus(&g), expected[0]);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.credits[0], g.phase), (2, Phase::Response));
    }

    #[test]
    fn expend_resolves_hq_trash_then_meat_damage_before_the_last_click_response() {
        let name = "angelique_garza_correa";
        let mut g = test_game(Side::Corp, &[name], 1, 1);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.points[1] = 3;
        let hit = id("steelskin_scarring").unwrap();
        g.deal.runner.hand = vec![hit];
        let mut lethal = g.clone();
        lethal.deal.runner.hand.clear();
        pick(&mut lethal, |a| a.kind == "expend");
        assert_eq!(lethal.reason, Some("flatline"));
        assert_eq!(lethal.servers.clone_power, 1);
        assert_eq!(lethal.phase, Phase::Finished);

        pick(&mut g, |a| a.kind == "expend");
        assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
        // The active Corp's damage receipt resolves before Steelskin.
        assert_eq!(
            (g.clicks[0], g.credits[0], g.servers.clone_power),
            (0, 0, 2)
        );
        assert_eq!(g.discard[0], [id(name).unwrap()]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(g.discard[1], [hit]);
        for draw in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(draw));
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Corp));
            assert_eq!(branch.hand(Side::Runner).len(), if draw { 2 } else { 0 });
            assert_eq!(branch.servers.clone_power, 2);
            assert!(branch.effect.expend.is_none() && branch.damage.is_none());
        }
    }

    #[test]
    fn expended_copy_tracks_its_archive_address_until_the_recycle_decision_ends() {
        use crate::tensor::focus::Source;
        let mut g = test_game(Side::Corp, &["descent", "send_a_message"], 3, 4);
        let descent = id("descent").unwrap();
        g.archive(id("offworld_office").unwrap(), true);
        pick(&mut g, |a| a.kind == "expend");
        assert!(matches!(focus_source(&g), Some(Source::Archive(1))));
        g.archive(descent, true);
        pick(&mut g, |a| a.archives == Some(0));
        assert!(matches!(focus_source(&g), Some(Source::Archive(0))));
        let mut gone = g.clone();
        gone.discard[0].remove(0);
        gone.reactions
            .remove_archive(&mut gone.archives_public, gone.run.as_mut(), 0);
        assert!(focus_source(&gone).is_none());
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.reactions.paid_source().is_none());
    }

    #[test]
    fn expend_uses_distinct_ice_and_advanceable_target_sets() {
        let mut g = test_game(
            Side::Corp,
            &[
                "tithe",
                "send_a_message",
                "tree_line",
                "slash_and_burn_agriculture",
            ],
            3,
            1,
        );
        for server in ["hq", "new"] {
            pick(&mut g, |a| {
                a.kind == "play" && a.hand == Some(0) && a.server == Some(server)
            });
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        let mut agenda = g.clone();
        pick(&mut agenda, |a| a.kind == "expend" && a.id.is_none());
        assert_eq!(
            agenda.discard[0],
            [id("slash_and_burn_agriculture").unwrap()]
        );
        assert_eq!(focus(&agenda)["advancement"], 4);
        assert_eq!(menu(&agenda).len(), 1);
        pick(&mut agenda, |a| a.site == Some(("remote1", false, 0)));
        assert_eq!(
            agenda
                .servers
                .get(("remote1", false, 0))
                .unwrap()
                .advancement,
            2
        );
        pick(&mut g, |a| {
            a.kind == "expend" && a.id == id("tree_line").ok()
        });
        assert_eq!(menu(&g).len(), 1);
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.servers.get(("hq", true, 0)).unwrap().advancement, 3);
    }

    #[test]
    fn top_down_last_click_resumes_install_and_bills_only_retained_ice() {
        let mut g = test_game(Side::Corp, &["top_down_solutions"], 1, 4);
        g.deal.corp.deck = vec![id("tithe").unwrap(), id("palisade").unwrap()];
        play_first(&mut g);
        assert_eq!((g.clicks[0], g.credits[0]), (0, 2));
        for depth in 0..=1 {
            assert_eq!(focus(&g), serde_json::Value::Null);
            pick(&mut g, |a| a.hand == Some(0));
            pick(&mut g, |a| {
                a.server == Some("hq") && a.credit_cost == Some(depth)
            });
        }
        assert_eq!(g.phase, Phase::Replace);
        assert_eq!(g.resolving, id("top_down_solutions").ok());
        let mut trash = g.clone();
        pick(&mut trash, |a| a.kind == "select");
        assert_eq!((trash.credits[0], trash.servers.ice_count()), (2, 1));
        assert_eq!(trash.archives_public, [false, true]);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(
            (g.phase, g.credits[0], g.servers.ice_count()),
            (Phase::Response, 1, 2)
        );
        assert_eq!(g.discard[0], [id("top_down_solutions").unwrap()]);
        assert!(g.resolving.is_none());
    }

    #[test]
    fn reanimation_rezzes_the_reserved_copy_after_teia_installs_a_duplicate() {
        let mut g = test_game(Side::Corp, &["reanimation_protocol", "palisade"], 3, 2);
        g.identities[0] = id("a_teia_ip_recovery").unwrap();
        g.archive(id("palisade").unwrap(), true);
        play_first(&mut g);
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.server == Some("new"));
        pick(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.phase, Phase::Teia);
        assert_eq!(g.bad_pub, 0);
        let first = ("remote1", true, 0);
        assert!(!g.servers.get(first).unwrap().rezzed);
        assert!(g.discard[0].is_empty());
        pick(&mut g, |a| a.hand == Some(0));
        assert!(g.servers.get(first).unwrap().rezzed);
        assert!(!g.servers.get(("remote2", true, 0)).unwrap().rezzed);
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.phase, Phase::Response);
        assert!(g.resolving.is_none());
    }

    #[test]
    fn reanimation_charges_split_discount_and_removes_the_selected_copy() {
        let mut g = test_game(Side::Corp, &["reanimation_protocol"], 2, 6);
        let ice = id("tocsin").unwrap();
        g.archive(ice, true);
        g.archive(ice, false);
        play_first(&mut g);
        pick(&mut g, |a| a.archives == Some(1));
        assert_eq!(
            focus(&g),
            serde_json::json!({"id":"tocsin","facedown":true})
        );
        pick(&mut g, |a| a.server == Some("rd"));
        pick(&mut g, |a| a.contribution == Some(4));
        assert_eq!(g.credits[0], 2);
        assert_eq!(g.bad_pub, 1);
        assert_eq!(g.archives_public, [true, true]);
        assert!(g.servers.get(("rd", true, 0)).unwrap().rezzed);
    }

    #[test]
    fn cultivate_keeps_top_positions_until_ordering_completes() {
        let mut g = test_game(Side::Corp, &["cultivate"], 3, 8);
        let cards = [
            "tithe",
            "palisade",
            "tithe",
            "spin_doctor",
            "hedge_fund",
            "offworld_office",
        ]
        .map(|s| id(s).unwrap());
        g.deal.corp.deck = cards.to_vec();
        play_first(&mut g);
        assert_eq!(menu(&g).len(), 5);
        pick(&mut g, |a| a.deck_position == Some(3));
        pick(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.deal.corp.hand, [cards[0]]);
        let before = g.deal.corp.deck.clone();
        for i in [3, 1] {
            pick(&mut g, |a| a.deck_position == Some(i));
            assert_eq!(g.deal.corp.deck, before);
        }
        assert_eq!(menu(&g)[0].deck_position, Some(2));
        pick(&mut g, |a| a.purpose == Some("order"));
        assert_eq!(g.deal.corp.deck, [cards[4], cards[1], cards[3], cards[5]]);
        assert_eq!(g.archives_public, [false, true]);
    }

    #[test]
    fn illumination_resumes_after_either_order_of_cookbook_and_virus_counters() {
        let mut g = test_game(
            Side::Runner,
            &["illumination", "cookbook", "fermenter", "gourmand"],
            4,
            10,
        );
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        play_first(&mut g);
        for _ in 0..12 {
            if g.phase == Phase::Effect {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.id == id("cookbook").ok());
        pick(&mut g, |a| a.id == id("fermenter").ok());
        let orders = menu(&g);
        assert_eq!(orders.len(), 2);
        for order in orders {
            assert_eq!(order.trigger, Some("install"));
            for yes in [false, true] {
                let mut b = g.clone();
                b.apply(order).unwrap();
                pick(&mut b, |a| a.answer == Some(yes));
                assert_eq!(b.rig.pieces[1].virus, Some(1 + u16::from(yes)));
                assert_eq!(b.phase, Phase::Effect);
                assert_eq!(b.modes_left, 1);
                pick(&mut b, |a| a.id == id("gourmand").ok());
                pick(&mut b, |a| a.mode == Some("decline"));
                assert_eq!(b.phase, Phase::Access);
            }
        }
    }

    #[test]
    fn illumination_waits_for_bling_after_a_free_install_then_breaches_once() {
        let mut g = test_game(
            Side::Runner,
            &["illumination", "bling", "paladin_poemu"],
            4,
            10,
        );
        let top = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![top];
        g.deal.corp.deck = vec![id("hedge_fund").unwrap()];
        play_first(&mut g);
        for _ in 0..12 {
            if g.phase == Phase::Effect {
                break;
            }
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.id == id("bling").ok());
        assert_eq!(g.modes_left, 2);
        // A second install with an intrinsic trigger must also stay at
        // success until both the counter and Bling have resolved.
        let mut virus = g.clone();
        virus.deal.runner.hand[0] = id("fermenter").unwrap();
        pick(&mut virus, |a| a.id == id("fermenter").ok());
        assert_eq!(virus.phase, Phase::Trigger);
        assert_eq!(crate::rig::trigger_phase(&virus), "success");
        for order in menu(&virus) {
            let mut branch = virus.clone();
            branch.apply(order).unwrap();
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.rig.pieces[1].virus, Some(1));
            assert_eq!(branch.rig.bling, [top]);
        }
        pick(&mut g, |a| a.id == id("paladin_poemu").ok());
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(crate::rig::choice_phase(&g), "success");
        for yes in [true, false] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.answer == Some(yes));
            assert_eq!(branch.phase, Phase::Access);
            assert_eq!(branch.rig.bling.contains(&top), yes);
            assert_eq!(branch.deal.runner.deck.is_empty(), yes);
            assert_eq!(branch.rig.pieces.len(), 2);
            pick(&mut branch, |a| a.access == Some("leave"));
            assert!(branch.run.is_none());
            assert_eq!(branch.discard[1], [id("illumination").unwrap()]);
        }
    }

    #[test]
    fn sync_choices_spend_run_credits_only_after_the_runner_confirms_a_split() {
        for contribution in [0, 1] {
            let mut g = test_game(Side::Runner, &[], 4, 5);
            g.bad_pub = 1;
            g.delayed.lockdown = id("sync_rerouting").ok();
            pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            pick(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.phase, Phase::Effect);
            assert_eq!(run_phase(&g), "initiation");
            assert!(focus(&g).is_null());
            assert_eq!(g.credits[1], 5);
            assert_eq!(g.run.as_ref().unwrap().credits, 1);
            assert_eq!(menu(&g).len(), 2);
            pick(&mut g, |a| a.contribution == Some(contribution));
            assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
            assert_eq!(g.credits[1], 1 + contribution);
            assert_eq!(g.run.as_ref().unwrap().credits, 1 - contribution);
            assert_eq!(g.tags, 0);
            assert!(g.rig.funding.is_none());
        }
    }

    #[test]
    fn price_preserves_central_success_restrictions_on_discounted_installs() {
        let shelter = id("lago_paranoa_shelter").unwrap();
        let bomb = id("time_bomb").unwrap();
        for success in [false, true] {
            let mut g = test_game(Side::Runner, &["the_price"], 1, 1);
            g.rig.successful_centrals = u8::from(success);
            g.deal.runner.deck = vec![bomb, shelter];
            play_first(&mut g);
            let options = menu(&g);
            assert_eq!(options.iter().any(|a| a.id == Some(bomb)), success);
            assert!(options.iter().any(|a| a.id == Some(shelter)));
            let target = if success { bomb } else { shelter };
            pick(&mut g, |a| a.id == Some(target));
            assert_eq!(g.rig.pieces[0].id, target);
            assert_eq!((g.phase, g.credits[1]), (Phase::Response, 0));
        }
    }

    #[test]
    fn mutual_favor_settles_the_install_once_after_program_review() {
        let mut g = test_game(Side::Runner, &["leech", "mutual_favor"], 2, 12);
        play_first(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        g.success = true;
        let breaker = id("cleaver").unwrap();
        g.deal.runner.deck = vec![breaker];
        play_first(&mut g);
        pick(&mut g, |a| a.id == Some(breaker));
        let credits = g.credits[1];
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.phase, Phase::Program);
        assert_eq!(g.resolving, id("mutual_favor").ok());
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.credits[1], credits);
        for replace in [true, false] {
            let mut branch = g.clone();
            pick(&mut branch, |a| a.rig.is_some() == replace);
            assert_eq!(branch.phase, Phase::Response);
            assert!(branch.resolving.is_none());
            assert_eq!(branch.clicks[1], 0);
            assert_eq!(branch.credits[1], credits - crate::rig::price(&g, breaker));
            assert_eq!(branch.discard[1].len(), 1 + usize::from(replace));
            assert_eq!(branch.discard[1].last().copied(), id("mutual_favor").ok());
            assert_eq!(branch.rig.pieces.last().unwrap().id, breaker);
        }
    }

    #[test]
    fn mutual_favor_completes_after_begemot_damage_with_no_click_refund() {
        let mut g = test_game(Side::Runner, &["mutual_favor", "sure_gamble"], 1, 5);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.success = true;
        let breaker = id("begemot").unwrap();
        let event = id("mutual_favor").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![breaker, gamble, gamble];
        play_first(&mut g);
        pick(&mut g, |a| a.id == Some(breaker));
        let mut grip = g.clone();
        pick(&mut grip, |a| a.answer == Some(false));
        assert_eq!(grip.deal.runner.hand, [gamble, breaker]);
        assert_eq!(grip.discard[1], [event]);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.phase, g.core, g.clicks[1]), (Phase::Damage, 1, 0));
        assert_eq!(g.resolving, Some(event));
        assert_eq!(g.discard[1], [gamble]);
        assert_eq!(g.rig.pieces[0].id, breaker);
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(
            (g.phase, g.credits[1], g.clicks[1]),
            (Phase::Response, 0, 0)
        );
        assert!(g.resolving.is_none());
        assert_eq!(g.discard[1], [gamble, event]);
    }

    #[test]
    fn price_orders_trash_reactions_then_discounts_only_these_four_cards() {
        let mut g = test_game(Side::Runner, &["the_price"], 1, 2);
        let old = id("gourmand").unwrap();
        g.discard[1].push(old);
        g.deal.runner.deck = [
            "steelskin_scarring",
            "strike_fund",
            "gourmand",
            "sure_gamble",
            "cleaver",
            "cleaver",
        ]
        .map(|s| id(s).unwrap())
        .into();
        play_first(&mut g);
        assert_eq!(
            menu(&g).iter().map(|a| a.heap.unwrap()).collect::<Vec<_>>(),
            [1, 2]
        );
        pick(&mut g, |a| a.heap == Some(2));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], 3);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert_eq!(menu(&g).len(), 2);
        pick(&mut g, |a| a.heap == Some(3) && a.credit_cost == Some(0));
        assert_eq!(
            (g.phase, g.clicks[1], g.credits[1]),
            (Phase::Response, 0, 3)
        );
        assert_eq!(g.discard[1][0], old);
        assert_eq!(g.rig.pieces[0].id, old);
        assert_eq!(g.discard[1].last().copied(), id("the_price").ok());
    }

    #[test]
    fn esa_sabotage_uses_selected_hq_plus_top_of_rd_before_clicks() {
        let mut g = test_game(Side::Runner, &["running_hot", "sure_gamble"], 2, 7);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        let hq = id("palisade").unwrap();
        let top = id("tithe").unwrap();
        g.deal.corp.hand = vec![hq, hq];
        g.deal.corp.deck = vec![top];
        play_first(&mut g);
        assert_eq!((g.core, g.clicks[1]), (1, 1));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(menu(&g).len(), 2);
        pick(&mut g, |a| a.hand == Some(1));
        assert_eq!(g.deal.corp.hand.len(), 2);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.discard[0], [hq, top]);
        assert_eq!(g.archives_public, [false, false]);
        assert_eq!(
            (g.side, g.phase, g.clicks[1]),
            (Side::Runner, Phase::Response, 4)
        );
    }

    #[test]
    fn aircheck_freezes_pool_but_preserves_event_credits_and_restores_pool_at_run_end() {
        use crate::rig::credits::{Purpose, corp_loss, money};
        let mut g = test_game(Side::Runner, &["aircheck"], 3, 9);
        play_first(&mut g);
        let pool = g.credits[1];
        pick(&mut g, |a| a.mode == Some("hq"));
        assert_eq!(money(&g, Purpose::Other), 4);
        corp_loss(&mut g, 5);
        assert_eq!(g.credits[1], pool);
        crate::run::finish(&mut g);
        assert_eq!(money(&g, Purpose::Other), pool);
        assert!(g.run.is_none());
    }

    fn two_run_event(name: &str) -> Game {
        let mut g = test_game(Side::Corp, &["cold_site_server"], 3, 5);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.serial += 1;
        g.clicks[1] = 4;
        g.credits[1] = 10;
        g.deal.runner.hand = vec![id(name).unwrap()];
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        g.bad_pub = 1;
        play_first(&mut g);
        g
    }

    #[test]
    fn trick_shot_keeps_its_play_area_slot_through_the_second_run() {
        let mut g = two_run_event("trick_shot");
        let event = id("trick_shot").unwrap();
        // Ansel 2.0 removes a card from the heap during the first run.
        // A second copy of the event would also be a legal removal.
        for removed in [id("tread_lightly").unwrap(), event] {
            g.discard[1].push(removed);
            let from_heap = crate::rig::remove_heap(&mut g, 0);
            g.servers.removed.push(from_heap);
        }
        let other = |g: &Game| crate::run::other_cards(g, Side::Runner).collect::<Vec<_>>();
        let expected = [event, id("tread_lightly").unwrap(), event];
        assert_eq!(other(&g), expected);
        crate::run::finish(&mut g);
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.mode == Some("remote1"));
        assert_eq!(g.run.as_ref().unwrap().server, "remote1");
        assert_eq!(other(&g), expected);
        assert_eq!(crate::run::event_slot(&g), 0);
        crate::run::finish(&mut g);
        assert!(g.run.is_none() && g.resolving.is_none());
        assert_eq!(other(&g), expected[1..]);
        assert_eq!(crate::run::event_slot(&g), 2);
    }

    #[test]
    fn trick_shot_keeps_the_ended_run_until_the_remote_toll_is_accepted() {
        let mut g = two_run_event("trick_shot");
        g.identity.flipped = true;
        g.credits[1] = 5;
        let mut short = g.clone();
        // Neither event credits nor bad publicity can pay this initiation cost.
        crate::run::finish(&mut short);
        assert!(short.run.is_none() && short.resolving.is_none());
        g.credits[1] = 6;
        crate::run::finish(&mut g);
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.mode == Some("remote1"));
        assert_eq!(
            (run_phase(&g), g.run.as_ref().unwrap().server),
            ("run-end", "rd")
        );
        assert_eq!(focus(&g)["counters"]["credit"], 4);
        assert_eq!(menu(&g).len(), 2);
        let mut decline = g.clone();
        pick(&mut decline, |a| a.answer == Some(false));
        assert!(decline.run.is_none() && decline.resolving.is_none());
        assert_eq!((decline.credits[1], decline.clicks[1]), (6, 3));
        assert_eq!(decline.discard[1], [id("trick_shot").unwrap()]);
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(
            (g.phase, g.credits[1], g.clicks[1]),
            (Phase::Initiation, 0, 3)
        );
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.server, r.credits, r.publicity), ("remote1", 5, 1));
        crate::run::finish(&mut g);
        assert!(g.run.is_none() && g.resolving.is_none());
    }

    #[test]
    fn aircheck_pays_both_tolls_from_the_card_and_charges_extra_clicks_once() {
        let mut g = two_run_event("aircheck");
        let pool = g.credits[1];
        pick(&mut g, |a| a.mode == Some("hq"));
        pick(&mut g, |a| a.answer == Some(true));
        let first = g.run.as_mut().unwrap();
        assert_eq!(first.event_balance(), 3);
        first.successful = true;
        let site = g.servers.get_mut(("remote1", false, 0)).unwrap();
        site.rezzed = true;
        site.power = 1;
        let mut short = g.clone();
        short.clicks[1] = 0;
        crate::run::finish(&mut short);
        assert!(short.run.is_none());
        crate::run::finish(&mut g);
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.mode == Some("remote1"));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.run.as_ref().unwrap().event_balance(), 2);
        assert_eq!((g.credits[1], g.clicks[1]), (pool, 2));
    }

    #[test]
    fn reality_plus_resumes_a_success_event_once_without_losing_the_original_amount() {
        let mut g = test_game(Side::Runner, &["transfer_of_wealth"], 3, 5);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.credits[0] = 2;
        play_first(&mut g);
        to_breach(&mut g);
        assert_eq!(
            (g.phase, g.side, g.credits, g.tags),
            (Phase::Identity, Side::Corp, [0, 5], 1)
        );
        pick(&mut g, |a| a.mode == Some("gain"));
        assert_eq!(
            (g.phase, g.side, g.credits, g.tags),
            (Phase::Access, Side::Runner, [2, 9], 1)
        );
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(g.credits, [2, 9]);
    }

    #[test]
    fn privileged_install_precedes_the_corp_tag_reward() {
        let mut g = test_game(Side::Runner, &["privileged_access"], 2, 6);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.discard[1].push(id("daily_casts").unwrap());
        play_first(&mut g);
        to_breach(&mut g);
        assert_eq!((g.phase, g.side, g.tags), (Phase::Effect, Side::Runner, 1));
        pick(&mut g, |a| a.heap == Some(0));
        assert_eq!(
            (g.phase, g.side, g.rig.pieces.len()),
            (Phase::Identity, Side::Corp, 1)
        );
        pick(&mut g, |a| a.mode == Some("gain"));
        assert_eq!((g.phase, g.tags, g.credits[1]), (Phase::Response, 1, 5));
        assert!(g.run.is_none());
    }

    #[test]
    fn manifold_auto_commits_zero_only_for_bidders_with_no_money() {
        for credits in [[0, 0], [0, 1], [1, 0]] {
            let mut g = test_game(Side::Runner, &[], 2, credits[1]);
            g.credits[0] = credits[0];
            g.delayed.lockdown = id("hyoubu_precog_manifold").ok();
            g.delayed.manifold = Some("hq");
            pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            to_breach(&mut g);
            if credits == [0, 0] {
                assert_eq!(g.phase, Phase::Access);
                continue;
            }
            assert_eq!(
                g.side,
                if credits[0] == 0 {
                    Side::Runner
                } else {
                    Side::Corp
                }
            );
            assert_eq!(g.credits, credits);
            let mut tie = g.clone();
            pick(&mut tie, |a| a.contribution == Some(0));
            assert_eq!(tie.phase, Phase::Access);
            pick(&mut g, |a| a.contribution == Some(1));
            assert_eq!(g.credits, [0, 0]);
            assert!(g.run.is_none());
        }
    }

    #[test]
    fn kompromat_only_offers_rezzed_ice_on_the_attacked_server_and_preserves_memory() {
        let mut g = test_game(Side::Corp, &["palisade", "tithe"], 3, 5);
        for server in ["rd", "hq"] {
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some(server));
            g.servers.get_mut((server, true, 0)).unwrap().rezzed = true;
            if server == "rd" {
                for _ in 0..2 {
                    pick(&mut g, |a| a.kind == "continue");
                }
            }
        }
        let event = id("kompromat").unwrap();
        let rd = ("rd", true, 0);
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.resolving = Some(event);
        let mut run = crate::run::Run::default();
        run.server = "rd";
        run.successful = true;
        run.index = 1;
        g.run = Some(run);
        let mut no_target = g.clone();
        crate::run::finish(&mut g);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::Effect));
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].site, Some(rd));
        assert_eq!(choices[1].mode, Some("decline"));
        for a in choices {
            let mut game = g.clone();
            game.apply(a).unwrap();
            let ice = game.servers.get(rd).unwrap();
            assert_eq!(ice.rezzed, a.site.is_none());
            assert!(ice.rezzed || ice.seen);
            assert!(game.servers.get(("hq", true, 0)).unwrap().rezzed);
            assert_eq!(game.bad_pub, u8::from(a.site.is_none()));
            assert!(game.run.is_none());
            assert_eq!(game.servers.removed, [event]);
        }

        no_target.servers.get_mut(rd).unwrap().rezzed = false;
        no_target.identities[0] = id("editorial_division_ad_nihilum").unwrap();
        crate::run::finish(&mut no_target);
        assert_eq!((no_target.phase, no_target.bad_pub), (Phase::Identity, 1));
        pick(&mut no_target, |a| a.answer == Some(false));
        assert_eq!(no_target.bad_pub, 1);
        assert!(no_target.run.is_none());
        assert_eq!(no_target.servers.removed, [event]);
    }

    #[test]
    fn a_stop_during_success_waits_for_shred_before_resuming_the_breach() {
        let mut g = test_game(Side::Runner, &["shred"], 2, 10);
        g.credits[0] = 5;
        g.delayed.lockdown = id("hyoubu_precog_manifold").ok();
        g.delayed.manifold = Some("hq");
        play_first(&mut g);
        pick(&mut g, |a| a.mode == Some("hq"));
        to_breach(&mut g);
        pick(&mut g, |a| a.contribution == Some(2));
        let mut tied = g.clone();
        pick(&mut tied, |a| a.contribution == Some(2));
        assert_eq!(tied.phase, Phase::Access);
        assert!(!tied.run.as_ref().unwrap().shred_used);

        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Corp));
        let r = g.run.as_ref().unwrap();
        assert!(r.successful && r.shred_used && !r.breached_target && !r.stop_requested);
        assert_eq!(crate::run::run_phase(&g, r), "success");
        let mut prevented = g.clone();
        pick(&mut prevented, |a| a.answer == Some(false));
        assert_eq!(prevented.phase, Phase::Access);
        assert!(prevented.run.as_ref().unwrap().breached_target);
        pick(&mut prevented, |a| a.access == Some("leave"));
        assert!(prevented.run.is_none() && prevented.success);

        pick(&mut g, |a| a.answer == Some(true));
        assert!(g.run.is_none() && g.success);
        assert_eq!(g.phase, Phase::Response);
    }

    #[test]
    fn manifold_seals_bids_then_ends_a_successful_run_before_hq_access() {
        let mut g = test_game(Side::Runner, &[], 2, 5);
        g.credits[0] = 5;
        g.delayed.lockdown = id("hyoubu_precog_manifold").ok();
        g.delayed.manifold = Some("hq");
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        to_breach(&mut g);
        assert_eq!(g.side, Side::Corp);
        pick(&mut g, |a| a.contribution == Some(2));
        assert_eq!((g.side, g.credits), (Side::Runner, [5, 5]));
        let mut tie = g.clone();
        pick(&mut tie, |a| a.contribution == Some(2));
        assert_eq!(tie.phase, Phase::Access);
        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!(
            (g.phase, g.credits, g.success),
            (Phase::Response, [3, 4], true)
        );
        assert!(g.run.is_none());
    }

    #[test]
    fn chain_reaction_uses_available_copies_and_trashes_together() {
        let event = id("chain_reaction").unwrap();
        let ice = id("palisade").unwrap();
        for count in 0..=3 {
            let mut g = test_game(Side::Corp, &["palisade"; 3], 4, 20);
            for installed in 0..count {
                pick(&mut g, |a| a.hand == Some(0) && a.server == Some("rd"));
                if installed > 0 {
                    pick(&mut g, |a| a.mode == Some("decline"));
                }
                for _ in 0..2 {
                    pick(&mut g, |a| a.kind == "continue");
                }
            }
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.rig.successful_centrals = 7;
            g.deal.runner.hand = vec![event];
            g.clicks[1] = 2;
            g.credits[1] = 10;
            crate::rig::place(&mut g, id("cleaver").unwrap(), 0, None).unwrap();
            play_first(&mut g);
            for i in 0..count.min(2) {
                assert_eq!(g.side, Side::Runner);
                let choices = menu(&g);
                assert_eq!(choices.len(), count - i);
                assert!(
                    choices
                        .iter()
                        .all(|a| a.id.is_none() && a.purpose == Some("trash"))
                );
                assert!(g.discard[0].is_empty());
                assert_eq!(choices[0].site, Some(("rd", true, i)));
                g.apply(choices[0]).unwrap();
            }
            assert_eq!(g.discard[0], vec![ice; count.min(2)]);
            assert_eq!(g.servers.ice_count(), count.saturating_sub(2));
            assert_eq!((g.phase, g.side), (Phase::Effect, Side::Corp));
            pick(&mut g, |a| a.rig == Some(0));
            assert_eq!(g.discard[1], [id("cleaver").unwrap(), event]);
            assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
        }
    }

    #[test]
    fn chain_reaction_waits_for_memory_after_the_corp_trashes_a_chip() {
        let mut g = test_game(Side::Runner, &["chain_reaction"], 2, 10);
        g.rig.successful_centrals = 7;
        for name in ["borrowed_goods", "stargate", "leech", "stargate"] {
            crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
        }
        play_first(&mut g);
        assert_eq!(g.side, Side::Corp);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        assert_eq!(g.discard[1], [id("borrowed_goods").unwrap()]);
        assert_eq!(g.resolving, id("chain_reaction").ok());
        pick(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.rig.memory(), 4);
        assert_eq!(
            g.discard[1][1..],
            [id("leech").unwrap(), id("chain_reaction").unwrap()]
        );
        assert_eq!((g.phase, g.side), (Phase::Response, Side::Runner));
    }

    #[test]
    fn deep_dive_steal_stays_public_during_recovery_without_a_breach_total() {
        let mut g = test_game(Side::Runner, &["deep_dive"], 2, 5);
        g.rig.successful_centrals = 7;
        let spire = id("the_basalt_spire").unwrap();
        let ice = id("palisade").unwrap();
        g.deal.corp.deck = vec![spire, ice];
        g.archive(ice, true);
        play_first(&mut g);
        pick(&mut g, |a| a.corp_other == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        assert_eq!(g.side, Side::Corp);
        let r = g.run.as_ref().unwrap();
        assert!(!r.deck_access(&g));
        assert!(!r.counted_access(&g));
        assert_eq!(g.servers.agenda_id(), Some(spire));
        pick(&mut g, |a| a.answer == Some(false));
        assert!(g.run.is_none());
        assert!(!g.effect.aside_access);
        assert_eq!(menu(&g)[0].id, Some(ice));
    }

    #[test]
    fn deep_dive_excludes_only_the_accessed_copy_and_bills_the_optional_click_once() {
        let mut g = test_game(Side::Runner, &["deep_dive"], 2, 5);
        g.identities[1] = id("zahya_sadeghi_versatile_smuggler").unwrap();
        g.rig.successful_centrals = 7;
        let ice = id("palisade").unwrap();
        g.deal.corp.deck = vec![ice, ice];
        play_first(&mut g);
        pick(&mut g, |a| a.corp_other == Some(0));
        assert!(g.run.as_ref().unwrap().outside_run);
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(
            menu(&g).iter().map(|a| a.corp_other).collect::<Vec<_>>(),
            [Some(1), None]
        );
        assert_eq!(g.clicks[1], 1);
        pick(&mut g, |a| a.corp_other == Some(1));
        assert_eq!(g.clicks[1], 0);
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(g.deal.corp.deck, [ice, ice]);
        assert!(g.run.is_none());
    }

    #[test]
    fn eye_for_an_eye_charges_a_grip_card_once_and_keeps_the_second_hq_access() {
        let mut g = test_game(Side::Runner, &["eye_for_an_eye", "sure_gamble"], 3, 9);
        let op = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![op, op];
        play_first(&mut g);
        to_breach(&mut g);
        assert_eq!(g.tags, 1);
        let money = g.credits[1];
        pick(&mut g, |a| a.access_event);
        assert_eq!(g.deal.corp.hand.len(), 2);
        pick(&mut g, |a| a.hand == Some(0) && a.purpose == Some("trash"));
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap()]);
        assert_eq!(g.discard[0], [op]);
        assert_eq!(g.deal.corp.hand, [op]);
        assert_eq!(g.credits[1], money);
        assert_eq!(g.phase, Phase::Access);
        assert!(!menu(&g).iter().any(|a| a.access_event));
        pick(&mut g, |a| a.access == Some("leave"));
        assert!(g.run.is_none());
    }

    #[test]
    fn khusyuk_nightmare_damage_keeps_the_access_until_leave_or_trash() {
        let mut g = test_game(
            Side::Runner,
            &["daily_casts", "khusyuk", "sure_gamble"],
            3,
            12,
        );
        let asset = id("nightmare_archive").unwrap();
        g.deal.corp.deck = vec![asset];
        play_first(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        play_first(&mut g);
        to_breach(&mut g);
        pick(&mut g, |a| a.contribution == Some(3));
        pick(&mut g, |a| a.corp_other == Some(0));

        let mut score = g.clone();
        pick(&mut score, |a| a.mode == Some("score"));
        assert_eq!(score.scored[1], [asset]);
        assert_eq!(score.points[1], -1);
        assert!(score.run.is_none() && score.deal.corp.deck.is_empty());

        pick(&mut g, |a| a.mode == Some("damage"));
        assert_eq!(g.core, 1);
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(asset));
        assert_eq!(
            menu(&g)
                .iter()
                .map(|a| (a.access, a.credit_cost))
                .collect::<Vec<_>>(),
            [(Some("leave"), None), (Some("trash"), Some(0))]
        );
        let mut leave = g.clone();
        pick(&mut leave, |a| a.access == Some("leave"));
        assert_eq!(leave.deal.corp.deck, [asset]);
        assert!(leave.run.is_none() && leave.servers.removed.is_empty());
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.discard[0], [asset]);
        assert!(g.run.is_none() && g.servers.removed.is_empty() && g.deal.corp.deck.is_empty());
    }

    #[test]
    fn esa_sabotage_during_set_aside_damage_keeps_the_same_copy_in_access() {
        let mut g = test_game(Side::Runner, &["deep_dive", "sure_gamble"], 1, 5);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.rig.successful_centrals = 7;
        let asset = id("nightmare_archive").unwrap();
        let ice = id("palisade").unwrap();
        let op = id("hedge_fund").unwrap();
        g.deal.corp.deck = vec![ice; 8];
        g.deal.corp.deck[0] = asset;
        g.deal.corp.deck.extend([op, op]);
        play_first(&mut g);
        pick(&mut g, |a| a.corp_other == Some(0));
        pick(&mut g, |a| a.mode == Some("damage"));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.side, Side::Corp);
        pick(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.phase, g.side), (Phase::Access, Side::Runner));
        assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(asset));
        assert_eq!(g.discard[0], [op, op]);
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.discard[0], [op, op, asset]);
        assert_eq!(g.deal.corp.deck, [ice; 7]);
        assert!(g.run.is_none() && g.damage.is_none());
    }

    #[test]
    fn deep_dive_tracks_reordered_copies_but_shuffles_back_in_original_set_order() {
        let mut g = test_game(
            Side::Runner,
            &["deep_dive", "sure_gamble", "sure_gamble"],
            2,
            8,
        );
        g.rig.successful_centrals = 7;
        let asset = id("nightmare_archive").unwrap();
        let ice = id("palisade").unwrap();
        let op = id("hedge_fund").unwrap();
        g.servers.removed.push(op);
        g.deal.corp.deck = vec![asset, ice, asset, op];
        play_first(&mut g);
        pick(&mut g, |a| a.corp_other == Some(1));
        pick(&mut g, |a| a.mode == Some("damage"));
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [op, ice, asset, op, asset]
        );
        assert_eq!(g.run.as_ref().unwrap().slot, Some(3));
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(
            menu(&g).iter().map(|a| a.corp_other).collect::<Vec<_>>(),
            [Some(1), Some(2), Some(3), None]
        );
        pick(&mut g, |a| a.corp_other == Some(2));
        pick(&mut g, |a| a.mode == Some("damage"));
        assert_eq!(g.core, 2);
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [op, ice, op, asset, asset]
        );
        let mut expected = g.clone();
        expected.deal.corp.deck = vec![op, asset, ice, asset];
        operations::shuffle(&mut expected);
        pick(&mut g, |a| a.access == Some("leave"));
        assert_eq!(g.deal.corp.deck, expected.deal.corp.deck);
        assert_eq!(g.servers.removed, [op]);
        assert!(g.run.is_none());
    }

    #[test]
    fn khusyuk_keeps_a_public_offset_and_returns_only_the_unstolen_card() {
        let mut g = test_game(
            Side::Runner,
            &["daily_casts", "daily_casts", "khusyuk"],
            4,
            18,
        );
        let op = id("hedge_fund").unwrap();
        let agenda = id("offworld_office").unwrap();
        g.servers.removed.push(op);
        g.deal.corp.deck = vec![op, agenda];
        for _ in 0..2 {
            play_first(&mut g);
            for _ in 0..2 {
                pick(&mut g, |a| a.kind == "continue");
            }
        }
        play_first(&mut g);
        to_breach(&mut g);
        pick(&mut g, |a| a.contribution == Some(3));
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [op, op, agenda]
        );
        assert!(g.deal.corp.deck.is_empty());
        pick(&mut g, |a| a.corp_other == Some(2));
        pick(&mut g, |a| a.access == Some("steal"));
        assert_eq!(g.scored[1], [agenda]);
        assert_eq!(g.deal.corp.deck, [op]);
        assert_eq!(
            crate::run::other_cards(&g, Side::Corp).collect::<Vec<_>>(),
            [op]
        );
    }

    #[test]
    fn privileged_access_replaces_breach_without_revealing_archives() {
        let mut g = test_game(Side::Runner, &["privileged_access"], 2, 6);
        g.archive(id("send_a_message").unwrap(), false);
        let resource = id("daily_casts").unwrap();
        g.discard[1].push(resource);
        play_first(&mut g);
        to_breach(&mut g);
        assert_eq!(g.tags, 1);
        assert_eq!(g.visible_discard(Side::Corp).collect::<Vec<_>>(), [None]);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.mode == Some("decline"));
        assert_eq!(declined.phase, Phase::Response);
        assert!(declined.run.is_none());
        pick(&mut g, |a| a.heap == Some(0) && a.credit_cost == Some(1));
        assert_eq!(g.rig.pieces[0].id, resource);
        assert_eq!(g.credits[1], 5);
        assert!(g.run.is_none());
        assert_eq!(g.archives_public, [false]);
    }

    #[test]
    fn mercury_and_empty_cupellation_order_then_host_on_access() {
        let mut g = test_game(Side::Runner, &["cupellation"], 4, 10);
        g.identities[1] = id("mercury_chrome_libertador").unwrap();
        let op = id("government_subsidy").unwrap();
        g.deal.corp.hand = vec![op];
        play_first(&mut g);
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        to_breach(&mut g);
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(focus(&g), serde_json::Value::Null);
        pick(&mut g, |a| a.trigger == Some("breach") && a.rig == Some(0));
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.phase, Phase::Access);
        pick(&mut g, |a| a.purpose == Some("host"));
        assert_eq!(g.rig.pieces[0].cupellation, Some(op));
        assert!(g.deal.corp.hand.is_empty());
        assert_eq!(
            g.rig.projection()[0]["hosted"][0]["id"],
            "government_subsidy"
        );
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        g.deal.corp.hand = vec![op; 4];
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        to_breach(&mut g);
        pick(&mut g, |a| a.rig == Some(0));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.run.as_ref().unwrap().total, 4);
        assert_eq!(g.discard[0], [op]);
        assert!(g.rig.pieces.is_empty());
    }

    #[test]
    fn sprint_removes_original_slots_only_after_both_picks() {
        let mut g = test_game(Side::Corp, &["sprint", "tithe", "tithe"], 3, 5);
        g.deal.corp.deck = [
            "hedge_fund",
            "send_a_message",
            "palisade",
            "offworld_office",
        ]
        .map(|name| id(name).unwrap())
        .into();
        let mut out = Vec::new();
        g.actions(&mut out);
        g.apply(*out.iter().find(|a| a.id == id("sprint").ok()).unwrap())
            .unwrap();
        g.actions(&mut out);
        assert_eq!(out.len(), 5);
        let before = g.deal.corp.hand.clone();
        let mut expected = vec![before[1], before[3], g.deal.corp.deck[0]];
        g.deal.chance.clone().shuffle(&mut expected);
        g.apply(out[3]).unwrap();
        assert_eq!(g.deal.corp.hand, before);
        g.actions(&mut out);
        assert_eq!(
            out.iter().map(|a| a.hand.unwrap()).collect::<Vec<_>>(),
            vec![0, 1, 2, 4]
        );
        g.apply(out[1]).unwrap();
        assert_eq!(g.deal.corp.deck, expected);
        assert_eq!(g.deal.corp.hand, vec![before[0], before[2], before[4]]);
        assert_eq!(g.phase, Phase::Response);
    }
}
