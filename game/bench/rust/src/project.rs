//! Normalized native boards and manual menus. The verifier and in-process
//! match use the same acting-seat projection. A state projection includes
//! private information and is restricted to internal comparisons.
use crate::catalog::{Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase, TriggerSubject};
use serde_json::{Value, json};

/// Additional facts needed to phrase the browser's private question.
/// Keep the normalized training and differential schemas independent.
#[cfg(feature = "checkpoint")]
pub struct Payment {
    pub source: Option<&'static crate::catalog::Card>,
    pub available: i16,
    pub owed: i16,
}

/// A visible encounter can change printed rows or lend rows to the ice.
/// Each bit is indexed by the displayed row, including granted rows.
#[cfg(feature = "checkpoint")]
#[derive(Default, Clone, Copy)]
pub struct RowEffects {
    pub before: usize,
    pub after: usize,
    pub replaced: u64,
    pub prevented: u64,
}

#[cfg(feature = "checkpoint")]
impl Game {
    pub fn points_scored_this_turn(&self) -> u8 {
        self.scored_this_turn
    }

    pub fn payment(&self, viewer: Side) -> Option<Payment> {
        if self.winner.is_some() || self.side != viewer || viewer != Side::Runner {
            return None;
        }
        crate::rig::credits::quote(self)
    }

    pub fn access_order(&self, viewer: Side) -> Option<(&'static str, usize, Option<usize>)> {
        if self.winner.is_some() || self.side != viewer || self.phase != Phase::SelectAccess {
            return None;
        }
        let r = self.run.as_ref()?;
        Some((
            r.access_server(),
            r.index + 1,
            r.counted_access(self).then_some(r.total),
        ))
    }

    pub fn draw_count(&self, viewer: Side) -> usize {
        if viewer.is_corp() {
            1
        } else {
            crate::rig::basic_draw_count(self)
        }
    }

    pub fn pump_amount(&self, print: &str) -> Option<i16> {
        let id = crate::catalog::id(print).ok()?;
        let change = crate::rig::programs::interface(self, id)?.boost;
        (change > 0).then_some(change)
    }

    /// Applies to a public face only. A settled row keeps the text in
    /// effect when it fired or broke even as the enclosing run advances.
    pub fn row_effects(&self, server: &str, index: usize) -> RowEffects {
        let Some(run) = &self.run else {
            return RowEffects::default();
        };
        if let Some(e) = crate::encounter::displayed(self)
            && e.site.0 == server
            && e.site.2 == index
        {
            let active = run.encounter.is_some() && run_phase(self, run) == "encounter-ice";
            let live = !(e.broken | e.fired);
            return RowEffects {
                before: usize::from(e.before),
                after: usize::from(e.after),
                replaced: e.settled_bankhar
                    | if active && crate::encounter::bankhar(self) {
                        live
                    } else {
                        0
                    },
                prevented: e.settled_no_end | if active && e.no_end { live } else { 0 },
            };
        }
        let mut rows = RowEffects::default();
        if !run.thunderbolt.is_empty()
            && let Some(s) = self.servers.iter().find(|s| s.id == server)
            && let Some(p) = s.ice.get(index)
            && !crate::rig::hosts::attached(self, (s.id, true, index), "hush")
        {
            rows.after = usize::from(run.thunderbolt_rows(p.instance));
        }
        rows
    }
}

fn print(id: CardId) -> &'static str {
    &card(id).id
}

fn names(ids: &[CardId]) -> Value {
    ids.iter().map(|&id| json!(print(id))).collect()
}

pub(crate) fn access_payment_focus(g: &Game, accessed: Value) -> Value {
    crate::rig::credits::focus(g, || {
        if let Some(i) = g.rig.hosting_access {
            return crate::rig::credits::installed_focus(g, i);
        }
        // Steal fees and Thule's payment have no target. The agenda
        // stays visible as the access, independent of the credit prompt.
        let run = g.run.as_ref().unwrap();
        if run.stolen_focus.is_some()
            || run
                .focused(g)
                .is_some_and(|id| card(id).kind == crate::catalog::Kind::Agenda)
        {
            Value::Null
        } else {
            accessed
        }
    })
}

pub(crate) fn board(g: &Game, view: bool) -> Value {
    project_board(g, view.then_some(g.side))
}

/// Project the other seat directly. Do not derive this board by redacting
/// an acting-seat decision: the two seats know different cards.
pub fn waiting_view(game: &Game) -> Value {
    project_board(game, Some(game.side.other()))
}

/// A terminal result can still be shown to both seats. No private focus
/// from an interrupted choice should survive the end of the match.
pub fn seat_board(game: &Game, viewer: Side) -> Value {
    project_board(game, Some(viewer))
}

fn project_board(g: &Game, viewer: Option<Side>) -> Value {
    let mut result = json!({"turn":g.turn,"active":g.active.name()});
    if let Some(side) = viewer {
        result["side"] = json!(side.name());
    } else {
        result["serial"] = json!(g.serial);
        result["goal"] = json!(g.base_goal);
    }
    // Only the decision owner gets the prompt or temporary access face.
    if viewer == Some(g.side) && g.winner.is_none() {
        let mut focus = Value::Null;
        let mut accessing = Value::Null;
        if g.phase == Phase::Effect {
            focus = crate::effects::focus(g);
        }
        if let Some(r) = &g.run
            && let Some(id) = r.visible_access(g)
        {
            focus = json!({"id":print(id)});
            accessing = json!({"id":print(id),"from":r.access_server(),"index":r.index});
            if r.counted_access(g) {
                accessing["total"] = json!(r.total);
            }
            if r.root
                && let Some(slot) = r.slot
            {
                let p = g.servers.get((r.access_server(), false, slot)).unwrap();
                focus = p.projection(r.access_server().starts_with("remote"), None);
            } else if r.access_server() == "archives"
                && let Some(i) = r.slot
                && r.stolen_focus.is_none()
                && r.access_encounter.is_none()
                && !g.effect.aside_access
            {
                if g.archives_public.get(i) == Some(&false) {
                    focus["facedown"] = json!(true);
                }
                let n = g.reactions.archive_advancement(i);
                if n != 0 {
                    focus["counters"] = json!({"advancement":n});
                }
            }
            if let Some(n) = crate::servers::requirement(g, id) {
                focus["advancement"] = json!(n);
            }
            if r.access_encounter.is_some()
                || crate::reactions::ordering(g)
                || (r.stolen_focus.is_some()
                    && (r.include_root
                        || g.phase == Phase::Trigger
                        || crate::identity::ordering_trash(g)))
            {
                focus = Value::Null;
            } else if let Some(hand) = r.vaporframe {
                let selected = g.deal.corp.hand[hand];
                focus = json!({"id":print(selected)});
                if let Some(n) = crate::servers::requirement(g, selected) {
                    focus["advancement"] = json!(n);
                }
            } else if let Some((agenda, _)) = r.trend {
                focus = json!({"id":print(agenda)});
                if let Some(n) = crate::servers::requirement(g, agenda) {
                    focus["advancement"] = json!(n);
                }
            } else if r.stolen_focus.is_some() {
                focus = json!({"id":print(g.identities[0])});
            }
        }
        if g.phase == Phase::Replace {
            focus = g.servers.replacement_focus(g);
        }
        if g.phase == Phase::Program {
            focus = if g.rig.funding.is_some() {
                crate::rig::credits::focus(g, || g.rig.program_focus())
            } else {
                g.rig.program_focus()
            };
        }
        if g.phase == Phase::Identity
            && !crate::identity::ordering_trash(g)
            && !crate::identity::ob::ordering(g)
        {
            let id = crate::identity::focus(g);
            focus = json!({"id": print(id)});
            if card(id).id == crate::identity::MELIES {
                focus["face"] = json!(match g.identity.campus {
                    Some("rd") => 2,
                    Some("archives") => 3,
                    _ => 1,
                });
            }
            if let Some(n) = crate::servers::requirement(g, id) {
                focus["advancement"] = json!(n);
            }
            if g.identity.top.is_some() {
                focus = crate::identity::top::focus(g);
            }
            if let Some(site) = g.identity.bangun {
                focus = g
                    .servers
                    .get(site)
                    .unwrap()
                    .projection(true, Some(Side::Corp));
            }
        }
        if g.phase == Phase::Teia {
            focus = json!({"id":print(g.identities[0])});
        }
        if let Some(prompt) = g.servers.prompt {
            focus = prompt.focus(g);
        }
        if g.phase == Phase::IceRez {
            focus = crate::approach::rez_focus(g);
        }
        if g.phase == Phase::EncounterChoice {
            focus = crate::encounter::focus(g);
        }
        if g.phase == Phase::Damage {
            focus = crate::encounter::reactions::focus(g);
        }
        if g.phase == Phase::RigChoice {
            focus = crate::rig::focus(g);
        }
        if let Some((slot, _)) = g.rig.carnivore {
            focus = crate::rig::credits::installed_focus(g, slot);
        }
        if g.effect.eye {
            focus = Value::Null;
        }
        if g.phase == Phase::Toll && g.side == Side::Runner {
            let site = g.run.as_ref().unwrap().server;
            let p = g
                .servers
                .iter()
                .find(|s| s.id == site)
                .unwrap()
                .root
                .iter()
                .find(|p| p.rezzed && print(p.id) == "manegarm_skunkworks")
                .unwrap();
            focus = p.projection(site.starts_with("remote"), None);
        }
        if matches!(g.phase, Phase::Break | Phase::BreakerFunding) {
            focus = crate::breakers::focus(g);
        }
        if g.phase == Phase::Funding {
            focus = if let Some(site) = g.rig.shackleton {
                g.servers
                    .get(site)
                    .unwrap()
                    .projection(site.0.starts_with("remote"), None)
            } else if g.rig.spend_order.is_empty() {
                access_payment_focus(g, focus)
            } else {
                Value::Null
            };
        }
        if g.phase == Phase::Toll && g.rig.funding.is_some() {
            focus = crate::rig::credits::focus(g, || Value::Null);
        }
        if g.phase == Phase::Agenda
            || (g.phase == Phase::Replace
                && g.servers.agenda_id().is_some()
                && (g.servers.barrier_source.is_some()
                    || crate::corp::agendas::research::ice_discount(g)))
        {
            if g.phase == Phase::Agenda {
                focus = crate::corp::agendas::focus(g);
            }
            if let Some(r) = &g.run
                && !r.deck_access(g)
            {
                accessing = json!({"id":print(g.servers.agenda_id().unwrap()),"from":r.access_server(),"index":r.index});
                if r.counted_access(g) {
                    accessing["total"] = json!(r.total);
                }
            }
        }
        if crate::reactions::ordering(g) {
            focus = Value::Null;
        }

        result["focus"] = focus;
        result["accessing"] = accessing;
    }
    let mut servers = g.servers.projection(g, viewer);
    let mut rig = g.rig.visible_rig(g);
    let hide_held = viewer == Some(Side::Corp);
    g.rig.nested.project_held(&mut rig, hide_held);
    if hide_held {
        for (slot, piece) in g.rig.pieces.iter().enumerate() {
            for j in 0..usize::from(piece.flipped) {
                rig[slot]["hosted"][j] = json!({"id":null});
            }
        }
    }
    crate::breakers::projection(g, &mut rig);
    crate::rig::hosts::projection(g, &mut servers, &mut rig);
    crate::encounter::projection(g, &mut servers);
    result["servers"] = servers;
    result["rig"] = rig;
    let run = g.run.as_ref().filter(|r| !r.outside_run).map(|r| {
        let phase = run_phase(g, r);
        json!({"server":r.server,"phase":phase,"position":r.position,"credits":r.credits})
    });
    result["run"] = json!(run);
    for side in [Side::Corp, Side::Runner] {
        let i = side as usize;
        let name = side.name();
        let piles = g.piles(side);
        let mut player = serde_json::Map::new();
        let mut put = |key: &str, value: Value| {
            player.insert(key.to_owned(), value);
        };
        put("identity", json!(print(g.identities[i])));
        put("credits", json!(g.credits[i]));
        put("clicks", json!(g.clicks[i]));
        put("points", json!(g.points[i]));
        put("goal", json!(g.goals[i]));
        put("handSize", json!(g.hand_size(side)));
        put("tags", json!(if side.is_corp() { 0 } else { g.tags }));
        put("badPub", json!(if side.is_corp() { g.bad_pub } else { 0 }));
        put("scored", names(&g.scored[i]));
        let other = crate::run::other_cards(g, side)
            .chain(g.identity.ob.and_then(|o| o.held))
            .filter(|&id| card(id).side == side)
            .chain(g.revealed.filter(|_| !side.is_corp()))
            .chain(
                g.rig
                    .nested
                    .aside
                    .iter()
                    .copied()
                    .filter(|_| !side.is_corp()),
            )
            .chain(g.rig.other_program().filter(|_| !side.is_corp()))
            .map(|id| json!(print(id)))
            .collect();
        put("other", other);
        if !side.is_corp() {
            put("memory", json!(g.rig.memory()));
            put("maxMemory", json!(g.rig.max_memory()));
        }
        if let Some(viewer) = viewer {
            put("deck", json!(piles.deck.len()));
            put(
                "hand",
                g.hand_for(side, viewer)
                    .map(|id| json!(id.map(print)))
                    .collect(),
            );
            put(
                "discard",
                g.discard_for(side, viewer)
                    .map(|id| json!(id.map(print)))
                    .collect(),
            );
        } else {
            put("core", json!(if side.is_corp() { 0 } else { g.core }));
            put("deck", names(&piles.deck));
            put("hand", names(&piles.hand));
            put("discard", names(&g.discard[i]));
        }
        result[name] = Value::Object(player);
    }
    result
}

pub(crate) fn action(game: &Game, action: &Action, count: usize) -> Value {
    let remaining = match action.kind {
        "select" if game.phase == Phase::Discard => {
            count.saturating_sub(game.hand_limit(game.side))
        }
        // engine/actions suppresses the preview until all pending
        // actionEnd effects have run, even if none will actually fire.
        "end-turn"
            if game.hand_size(game.side) < 0
                || print(game.identities[0]) == "nebula_talent_management_making_stars"
                || print(game.identities[0]) == crate::identity::MELIES
                || crate::servers::roots::active(game, None, "mercia_b4ll4rd")
                || game
                    .rig
                    .active(game.serial)
                    .any(|(_, p)| matches!(print(p.id), "cacophony" | "underdome_irregulars"))
                || game.servers.skip_discard_turn == Some(game.serial)
                || game.scored[0].iter().any(|&id| print(id) == "witch_hunt") =>
        {
            0
        }
        "end-turn" => game
            .hand(game.side)
            .len()
            .saturating_sub(game.hand_limit(game.side)),
        _ => 0,
    };
    let server_path =
        |(s, ice, i): crate::servers::Site| format!("{s}.{}.{i}", if ice { "ice" } else { "root" });
    let path = action
        .hand
        .map(|h| format!("{}.hand.{h}", game.side.name()))
        .or_else(|| {
            action.rig.map(|i| {
                let mut base = crate::rig::hosts::path(game, i);
                if let Some(j) = action.rig_hosted {
                    base.push_str(&format!(".hosted.{j}"));
                }
                base
            })
        })
        .or_else(|| action.other.map(|i| format!("runner.other.{i}")))
        .or_else(|| action.corp_other.map(|i| format!("corp.other.{i}")))
        .or_else(|| action.archives.map(|i| format!("corp.discard.{i}")))
        .or_else(|| action.heap.map(|i| format!("runner.discard.{i}")))
        .or_else(|| action.runner_score.map(|i| format!("runner.scored.{i}")))
        .or_else(|| action.corp_score.map(|i| format!("corp.scored.{i}")))
        .or_else(|| {
            action.identity_slot(game).map(|seat| {
                if seat == 0 {
                    "corp.identity".into()
                } else {
                    "runner.identity".into()
                }
            })
        })
        .or_else(|| action.site.map(server_path));
    let install = action.purpose == Some("install");
    let install_cost = if install
        && action.kind == "select"
        && !matches!(game.phase, Phase::Effect | Phase::RigChoice | Phase::Agenda)
    {
        (action.credit_cost == Some(0)
            || action.fixed_server.is_some()
            || action
                .id
                .is_some_and(|id| card(id).kind != crate::catalog::Kind::Ice))
        .then_some(0)
    } else {
        action.credit_cost.filter(|_| install)
    };
    json!({
        "kind":action.kind,"id":action.id.map(print),"hand":action.hand,
        "card":path,"abilityIndex":action.ability_index,
        "abilityMode":action.ability_mode,
        "server":action.server,"creditCost":action.credit_cost.filter(|_| !install),"clickCost":action.click_cost,
        "installCost":install_cost,"fixedServer":action.fixed_server,
        "discardCount":(remaining>0).then_some(remaining),
        "access":action.access,
        "accessCard":action.access_rig.map(|i| crate::rig::hosts::path(game, i)).or_else(||action.access_event.then(||format!("runner.other.{}",crate::run::event_slot(game)))),
        "accessSource":action.access_rig.map(|i| print(game.rig.pieces[i].id)).or_else(||action.access_event.then(||print(game.resolving.unwrap()))),
        "dynamic":action.dynamic,
        "subIndex":action.sub_index,"breakCount":action.break_count,"boostCredits":action.boost_credits,
        "deckPosition":action.deck_position,
        "answer":action.answer,
        "trigger":action.trigger,
        "triggerSubject":action.trigger_subject.map(|subject| match subject {
            TriggerSubject::Server(site) => server_path(site),
            TriggerSubject::Heap(i) => format!("runner.discard.{i}"),
        }),
        "mode":action.contribution.map_or_else(||json!(action.mode),|n|json!(n)),
        "pickPurpose":if action.archives.is_some() && action.purpose.is_none() && game.phase == Phase::SelectAccess {Some("access")}else if game.phase==Phase::Discard {Some("discard")}else{action.purpose}
    })
}

/// Project only the acting seat. This is the manual oracle schema, which
/// omits localized prompts, payment breakdowns, logs and browser handles.
pub fn acting_view(game: &Game, menu: &[Action]) -> Value {
    let mut out = board(game, true);
    out["phase"] = json!(game.phase.name());
    out["window"] = json!(game.phase.window());
    out["winner"] = json!(game.winner.map(Side::name));
    out["winCondition"] = json!(game.reason);
    out["actions"] = menu.iter().map(|a| action(game, a, menu.len())).collect();
    out
}

/// A pending choice replaces the decision phase, but the run still reports
/// the timing point where that choice interrupted it. Shared with the oracle
/// verifier so the projected timing it checks is the one a policy observes.
pub(crate) fn run_phase(g: &Game, run: &crate::run::Run) -> &'static str {
    // A run event stays in play through all delayed choices. Only the
    // current run owns timing. A child run or breach has a new Run value.
    if run.ended {
        return "run-end";
    }
    if let Some(next) = g.servers.after_swap {
        return next.run_phase();
    }
    if run.redirected {
        return "movement";
    }
    if run.other_root.is_some()
        || g.effect.aside_access
        || g.servers.prompt.is_some_and(|p| p.successful())
    {
        return "success";
    }
    match g.phase {
        Phase::RootChoice if run.replacement_ice.is_some_and(|p| p.pending_jack) => "encounter-ice",
        Phase::EncounterIce if run.encounter.is_none() => "movement",
        Phase::EncounterChoice if crate::encounter::resolving_pass(g) => "movement",
        Phase::EncounterChoice | Phase::Break => "encounter-ice",
        Phase::Damage => g.damage.as_ref().unwrap().run_phase(),
        Phase::Identity | Phase::Replace if let Some(off) = g.identity.synapse => off.run_phase(),
        Phase::Replace if crate::encounter::placing(g) => "encounter-ice",
        Phase::Replace if run.vaporframe.is_some() => "breach",
        Phase::Replace | Phase::Program if g.servers.agenda_id().is_some() => "breach",
        Phase::Finished if let Some(phase) = run.lost_in_window => phase,
        Phase::Finished if crate::encounter::resolving_pass(g) => "movement",
        Phase::Finished if run.encounter.is_some() => "encounter-ice",
        // Successful-run damage (e.g. Argus Crackdown) can flatline the
        // Runner before either a normal breach or its replacement.
        Phase::Finished
            if run.successful && !run.breached_target && run.breach_server.is_none() =>
        {
            "success"
        }
        Phase::IceRez | Phase::Finished if g.servers.rez_resume == Some(Phase::Agenda) => "breach",
        Phase::IceRez if crate::reactions::current(g, "passIce") => "movement",
        Phase::IceRez if let Some(ob) = crate::reactions::ob_rez(g) => ob.run_phase(),
        Phase::IceRez if let Some(parent) = crate::reactions::interrupt_parent(g, "rez") => {
            match parent {
                Phase::Agenda | Phase::Access => "breach",
                phase => phase.name(),
            }
        }
        Phase::Finished if let Some(phase) = g.servers.rez_resume => phase.name(),
        Phase::IceRez => g
            .servers
            .rez_resume
            .or(g.servers.mic)
            .map_or("approach-ice", |p| p.name()),
        Phase::ApproachIce if crate::approach::vacant(g) => "movement",
        _ if g.servers.rez_resume == Some(Phase::Initiation) => "initiation",
        _ if g.servers.rez_offer.is_some() && g.phase != Phase::Agenda => "approach-ice",
        Phase::BreakerFunding => match crate::breakers::funding_phase(g) {
            Phase::EncounterIce if run.encounter.is_none() => "movement",
            Phase::ApproachIce if crate::approach::vacant(g) => "movement",
            phase => phase.name(),
        },
        // Ob can install under Tranquility after paying a trash cost.
        // The original encounter is suspended until that cost resolves,
        // even when its ICE is no longer installed.
        _ if let Some(p) = g.servers.prompt
            && (p.ob_install() || p.resolving_ice()) =>
        {
            p.resume.name()
        }
        _ if let Some(resume) = crate::reactions::interrupted_phase(g)
            .or_else(|| g.servers.prompt.map(|p| p.resume)) =>
        {
            match resume {
                Phase::ApproachIce if crate::approach::vacant(g) => "movement",
                Phase::EncounterIce if run.encounter.is_none() => "movement",
                Phase::Access | Phase::Agenda => "breach",
                Phase::Effect => crate::effects::run_phase(g),
                phase => phase.name(),
            }
        }
        Phase::Toll => "approach-server",
        Phase::Identity => crate::identity::run_phase(g),
        _ if g.identity.ob.is_some() => crate::identity::run_phase(g),
        // Trashing the encountered ice changes the run immediately. The
        // paid window and its nested prompts still resume at EncounterIce.
        Phase::RigChoice | Phase::Program => match crate::rig::choice_phase(g) {
            "encounter-ice" if run.encounter.is_none() => "movement",
            phase => phase,
        },
        Phase::Trigger => crate::rig::trigger_phase(g),
        Phase::Effect => crate::effects::run_phase(g),
        Phase::SelectAccess
        | Phase::Access
        | Phase::AccessChoice
        | Phase::Finished
        | Phase::Funding
        | Phase::Agenda => "breach",
        _ => g.phase.name(),
    }
}
