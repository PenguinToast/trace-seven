//! Verify the current opportunity to act, including facts that are not on
//! either seat's board. No menu generation, automatic passes or card effects.
use super::ManualMatch;
use crate::Checkpoint;
mod trash;
use trace7_archive::{Node, pieces::Pieces};
use trace7_rules::{
    Game, Location, Occurrence, Phase, Side, Source, Uid,
    cards::ice::{RowLabel, Template},
    run::{Run, Window, combined_movement, displayed_subroutines},
};
pub(super) use trash::recorded_trash;

/// Suppress automation only at the archived question. Other automatic
/// transitions (including memory checks before ordering) keep their policy.
pub fn retain_boundary(game: &mut ManualMatch, cp: &Checkpoint<'_>) {
    use trace7_rules::RecoveryStop;
    let saved = &cp.runtime.resolution;
    let stop = match (cp.decision.as_deref(), saved.choice.choose) {
        (Some("corp"), "trigger-order") => Some(RecoveryStop::Order(Side::Corp)),
        (Some("runner"), "trigger-order") => Some(RecoveryStop::Order(Side::Runner)),
        (Some("runner"), "host-ice") if saved.choice.card.is_none() => Some(RecoveryStop::Host),
        (Some("runner"), "end-run-or-take-damage") => game
            .game
            .run
            .as_ref()
            .and_then(|r| r.ice)
            .filter(|&uid| damage_source(&game.game, cp, uid))
            .map(RecoveryStop::EncounterCost),
        _ => None,
    };
    game.game.set_recovery_stop(stop);
}

fn damage_source(g: &Game, cp: &Checkpoint<'_>, uid: Uid) -> bool {
    let saved = &cp.runtime.resolution;
    let piece = saved
        .selection
        .get("subject")
        .and_then(|s| saved.resolve(s).ok())
        .and_then(|s| s.get("$piece"));
    same_copy(g, &cp.runtime.pieces, piece, Some(uid))
        && g.piece(uid)
            .is_some_and(|p| Some(p.id.name()) == saved.choice.card)
}

pub fn release_boundary(game: &mut ManualMatch) {
    game.game.set_recovery_stop(None);
}

/// Only stop at a matching decision. A question about a card's optional
/// jack-out (e.g. during an encounter) is distinct from ordinary movement.
/// None leaves other decision families to the caller's normal checks.
pub fn retained_run_question(game: &ManualMatch, cp: &Checkpoint<'_>) -> Option<bool> {
    let choice = &cp.runtime.resolution.choice;
    run_question(game.trusted_game(), choice.choose, choice.card)
}

fn run_question(g: &Game, choose: &str, card: Option<&str>) -> Option<bool> {
    let at = |phase| g.phase == Phase::Run && g.run.as_ref().is_some_and(|r| r.phase == phase);
    let matched = match choose {
        "jack-out" if card.is_none() => at(Window::JackOut) || combined_movement(g),
        "access-order" => at(Window::SelectAccess),
        "other-root-card-to-access" => at(Window::OtherRoot),
        "access-card" => g.access_decision(),
        "end-run-or-take-damage" => at(Window::SufferDamage),
        _ => return None,
    };
    Some(matched && g.side == Side::Runner && g.funding.is_none() && g.prevention.is_none())
}

/// Some TS Smart orders were resolved inside the previous move. A pending
/// card-specific choice identifies which reaction actually started. Select
/// only the corresponding unique occurrence. A name alone cannot identify
/// a copy, or distinguish repeated triggers from the same installation.
pub fn recorded_order(game: &ManualMatch, cp: &Checkpoint<'_>) -> Option<usize> {
    let g = game.trusted_game();
    let decision = &cp.runtime.resolution;
    let print = decision.choice.card?;
    if decision.choice.choose == "trigger-order" || cp.decision.as_deref() != Some(g.side.name()) {
        return None;
    }
    let key = decision
        .resolve(decision.selection.get("p")?)
        .ok()?
        .get("$piece")?;
    let mut matches = game
        .menu(g.side)
        .iter()
        .enumerate()
        .filter_map(|(index, action)| {
            let source = super::single::trigger_source(g, action)?;
            (g.piece(source)?.id.name() == print
                && same_copy(g, &cp.runtime.pieces, Some(key), Some(source)))
            .then_some(index)
        });
    let index = matches.next()?;
    matches.next().is_none().then_some(index)
}

pub(super) fn verify(game: &ManualMatch, cp: &Checkpoint<'_>) -> Result<(), &'static str> {
    let g = game.trusted_game();
    let decision = &cp.runtime.resolution;
    if decision.choice.choose != "trigger-order"
        && decision.choice.card.is_some()
        && game
            .menu(g.side)
            .iter()
            .any(|a| super::single::trigger_source(g, a).is_some())
    {
        return Err("order-unresolved");
    }
    match decision.choice.choose {
        "end-run-or-take-damage" => {
            if !g.run.as_ref().is_some_and(|r| {
                r.phase == Window::SufferDamage
                    && r.focus.is_some_and(|uid| damage_source(g, cp, uid))
            }) {
                return Err("encounter-cost");
            }
        }
        "trigger-order" => {
            // A priority stop at another question is not the saved order.
            // Compare the actual occurrences, including repeated sources,
            // independently of the order in which either menu lists them.
            let group = decision
                .selection
                .get("reactions")
                .and_then(|n| decision.resolve(n).ok())
                .and_then(|n| n.get("list"))
                .and_then(Node::as_array)
                .ok_or("order-list")?;
            let mut sources = game
                .menu(g.side)
                .iter()
                .filter_map(|choice| super::single::trigger_source(g, choice))
                .collect::<Vec<_>>();
            if sources.is_empty() || sources.len() != group.len() {
                return Err("order-count");
            }
            for row in group {
                let card = decision
                    .resolve(row)
                    .ok()
                    .and_then(|n| n.get("card"))
                    .and_then(|n| decision.resolve(n).ok())
                    .and_then(|n| n.get("$piece"));
                let at = sources
                    .iter()
                    .position(|&uid| same_copy(g, &cp.runtime.pieces, card, Some(uid)))
                    .ok_or("order-source")?;
                sources.swap_remove(at);
            }
        }
        "paid-ability" => {
            let state = decision
                .resolve(decision.selection.get("state").ok_or("paid-state")?)
                .map_err(|_| "paid-state")?;
            paid(g, state)?;
        }
        "action" => {
            // engine/match.ts chooseAction: both combined menus still let
            // the active player use paid abilities. Timing restores which
            // of them already closed the responder's opportunity.
            let combined = match decision.selection.get("priority") {
                None => false,
                Some(node) if node.get("$undefined").and_then(Node::as_bool) == Some(true) => false,
                Some(node) if matches!(node.as_str(), Some("response" | "last")) => true,
                Some(_) => return Err("action-priority"),
            };
            if g.phase != Phase::Action || g.combined() != combined {
                return Err("action-priority");
            }
        }
        "access-card" | "other-root-card-to-access" if g.phase == Phase::Run => {
            let r = g.run.as_ref().ok_or("run-presence")?;
            let expected = match (decision.choice.choose, r.phase) {
                ("access-card", Window::Access) => r.access,
                ("other-root-card-to-access", Window::OtherRoot) => r.focus,
                _ => return Err("run-access-decision"),
            }
            .ok_or("run-access-subject")?;
            let subject = decision
                .selection
                .get("p")
                .and_then(|value| decision.resolve(value).ok())
                .and_then(|piece| piece.get("$piece"));
            if !same_copy(g, &cp.runtime.pieces, subject, Some(expected)) {
                return Err("run-access-subject");
            }
        }
        _ => {}
    }
    run(g, cp.root.get("run"), &cp.runtime.pieces)?;
    if retained_run_question(game, cp) == Some(false) {
        return Err("run-decision");
    }
    Ok(())
}

fn paid(g: &Game, state: &Node) -> Result<(), &'static str> {
    // engine/match.ts resolvePriority: another play resets the pass
    // count, even if the same player immediately receives priority again.
    // Inward and movement have the same public phase but distinct windows.
    let window = state
        .get("window")
        .and_then(Node::as_str)
        .ok_or("paid-window")?;
    if g.combined() || g.window() != Some(window) {
        return Err("paid-window");
    }
    if state.get("side").and_then(Node::as_str) != Some(g.side.name()) {
        return Err("paid-side");
    }
    if state.get("passes").and_then(Node::as_i64) != Some(i64::from(g.passed)) {
        return Err("paid-passes");
    }
    Ok(())
}

// engine/restore/positionLinks.ts: snapshots have distinct table keys
// (uid@N) but still identify the same physical copy by uid.
fn same_copy(g: &Game, pieces: &Pieces<'_>, saved: Option<&Node>, uid: Option<Uid>) -> bool {
    match (saved, uid) {
        (None, None) => true,
        (Some(key), Some(uid)) => {
            let Some(card) = key.as_str().and_then(|key| pieces.piece(key)) else {
                return false;
            };
            g.piece(uid)
                .is_some_and(|p| card.id == p.id.name() && card.uid == g.handle(p))
        }
        _ => false,
    }
}

fn run(g: &Game, saved: Option<&Node>, pieces: &Pieces<'_>) -> Result<(), &'static str> {
    let (live, saved) = match (g.run.as_ref(), saved) {
        (None, None) => return Ok(()),
        // A single access outside a run is an access with no TS Run.
        // Rust temporarily uses a separate Run to drive that access.
        (Some(r), None)
            if r.single_access
                && r.displayed().off_run()
                && r.ice.is_none()
                && r.subs.is_empty()
                && r.credits == 0 =>
        {
            return Ok(());
        }
        (Some(live), Some(saved)) => (live, saved),
        _ => return Err("run-presence"),
    };
    // engine/match.ts breach: an additional breach can change the
    // server being accessed without changing the server under attack.
    let r = live.displayed();
    if saved.get("server").and_then(Node::as_str) != Some(r.server.as_str()) {
        return Err("run-server");
    }
    let off_run = match saved.get("flags").and_then(|flags| flags.get("offRun")) {
        None => false,
        Some(n) => n.as_i64().ok_or("run-scope")? != 0,
    };
    if off_run != r.off_run() {
        return Err("run-scope");
    }
    let phase = saved
        .get("phase")
        .and_then(Node::as_str)
        .ok_or("run-phase")?;
    let window = live.displayed_phase();
    if phase != window.name()
        && !(phase == "access" && window == Window::Access)
        && !(phase == "success" && direct_access(g, r, saved))
    {
        return Err("run-phase");
    }
    if saved
        .get("position")
        .and_then(Node::as_i64)
        .and_then(|n| usize::try_from(n).ok())
        != Some(r.position)
    {
        return Err("run-position");
    }
    if saved.get("successful").and_then(Node::as_bool) != Some(r.successful) {
        return Err("run-success");
    }
    // The private balance excludes credits on the initiating event.
    // engine/projection.ts adds them for display. The physical inventory
    // verifier checks the counters separately.
    if saved.get("credits").and_then(Node::as_i64) != Some(i64::from(r.credits)) {
        return Err("run-credits");
    }
    if matches!(r.phase, Window::Movement | Window::JackOut) && r.replacement_ice.is_some() {
        return passed_swap(g, r, saved, pieces).ok_or("run-passed-swap");
    }
    if !same_copy(g, pieces, saved.get("ice"), r.ice)
        || !same_copy(
            g,
            pieces,
            saved.get("replacementIce"),
            r.replacement_ice.map(|s| s.uid),
        )
    {
        return Err("run-ice");
    }
    encounter(g, r, saved, pieces)
}

// engine/cards/shared/runs.ts replaceBreach: direct accesses run in the
// success step without starting a breach. Rust opens a specific target or
// access decision. Require the same replacement and the same attacked server.
fn direct_access(g: &Game, r: &Run, saved: &Node) -> bool {
    if !r.successful
        || r.breach_target.is_some()
        || !matches!(r.phase, Window::OtherRoot)
            && !(r.phase == Window::Access && (r.single_access || r.direct_accesses.is_some()))
    {
        return false;
    }
    let Some(replacement) = saved.get("replacement") else {
        return false;
    };
    let Some(source) = r.replacement_source() else {
        return false;
    };
    let Some(by) = replacement.get("source") else {
        return false;
    };
    saved
        .get("flags")
        .and_then(|v| v.get("noBreach"))
        .and_then(Node::as_i64)
        == Some(1)
        && replacement.get("server").and_then(Node::as_str) == Some(r.server.as_str())
        && replacement.get("target").is_none()
        && by.get("uid").and_then(Node::as_str) == Some(g.journal_handle(source).as_str())
        && by.get("id").and_then(Node::as_str) == Some(source.print.name())
}

// engine/install.ts swapCorpCard, engine/encounterSubs.ts displayedIce:
// after an on-pass exchange TS keeps the old object (now in HQ) and its
// obsolete rows. Only pastIce retains its installation handle. Native
// movement retains the occupying installation and no current encounter.
fn passed_swap(g: &Game, r: &Run, saved: &Node, pieces: &Pieces<'_>) -> Option<()> {
    let replacement = Source::from(r.replacement_in_place(g)?);
    let old = pieces.piece(saved.get("ice")?.as_str()?)?;
    let returned = g.corp.hand.iter().find(|p| g.handle(p) == old.uid)?;
    let past = saved.get("pastIce")?;
    let uid = past.get("uid")?.as_str()?;
    if r.ice.is_some()
        || !r.subs.is_empty()
        || saved.get("replacementIce").is_some()
        || old.zone != "hand"
        || old.uid == uid
        || returned.id.name() != old.id
        || !r.has_passed_ice(returned.uid)
        || past.get("bypassed")?.as_bool()? != (r.bypassed == Some(returned.uid))
        || saved
            .get("flags")?
            .get(&format!("passed:{uid}"))?
            .as_i64()?
            != 1
    {
        return None;
    }
    // The initiating checkpoint has the swap receipt. Subsequent passes
    // retain just the two physical copies and the run's passed set.
    for event in &g.activity().events {
        if let Occurrence::Installed {
            card, from, swap, ..
        } = &event.fact
            && *card == replacement
        {
            let (previous, _) = swap.as_ref()?;
            if !matches!(from, Location::Hand)
                || previous.uid != returned.uid
                || previous.print != returned.id
                || g.journal_handle(*previous) != uid
            {
                return None;
            }
        }
    }
    Some(())
}

fn encounter(g: &Game, r: &Run, saved: &Node, pieces: &Pieces<'_>) -> Result<(), &'static str> {
    // engine/restore/positionLinks.ts encounter: status is absent for
    // an unresolved row. Equal totals do not imply equal remaining rows.
    let subs = saved
        .get("subs")
        .and_then(Node::as_array)
        .ok_or("run-rows")?;
    if subs.len() != r.subs.len() {
        return Err("run-rows");
    }
    for (saved, row) in subs.iter().zip(&r.subs) {
        let status = match saved.get("status") {
            None if saved.as_object().is_some() => (false, false),
            Some(n) if n.as_str() == Some("broken") => (true, false),
            Some(n) if n.as_str() == Some("fired") => (false, true),
            _ => return Err("run-row-status"),
        };
        if status != (row.broken, row.fired) {
            return Err("run-row-status");
        }
        if !same_copy(g, pieces, saved.get("by"), row.by) {
            return Err("run-row-breaker");
        }
    }
    // engine/ruleIndex.ts identifies printed rows (including copies) by
    // print and one-based ordinal. Use the encounter's own status links:
    // grants can move a printed row without changing its instruction.
    if !subs.is_empty() {
        let ice = r.ice.and_then(|id| g.piece(id)).ok_or("run-ice")?;
        for (slot, row) in displayed_subroutines(g, ice) {
            let Some(slot) = slot else { continue };
            let Some([source, instruction]) = subs
                .get(slot)
                .and_then(|s| s.get("instruction"))
                .and_then(Node::as_array)
            else {
                return Err("run-instruction");
            };
            // Variable and granted arrows use named references.
            let (ordinal, copy) = if let Some(n) = instruction.as_i64() {
                (n, false)
            } else {
                let name = instruction.as_str().ok_or("run-instruction")?;
                let Some(n) = name
                    .strip_prefix("copy-")
                    .and_then(|s| s.parse::<i64>().ok())
                else {
                    continue;
                };
                (n, true)
            };
            let Some(Template::Printed(print, index)) = Template::capture(ice.id, row.label) else {
                return Err("run-instruction");
            };
            if source.as_str() != Some(print.name())
                || ordinal != i64::from(index) + 1
                || copy != matches!(row.label, RowLabel::Copied(_) | RowLabel::Borrowed(_))
            {
                return Err("run-instruction");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use trace7_rules::Action;

    fn board(servers: Value) -> ManualMatch {
        let mut m = ManualMatch::from_puzzle(&json!({
            "id":"priority-import", "side":"runner", "clicks":3,
            "target":{"kind":"steal","card":"offworld_office"},
            "corp":{"identity":"the_syndicate_profit_over_principle","credits":10,
                "hand":["ice_wall"],"deck":["offworld_office"]},
            "runner":{"identity":"the_catalyst_convention_breaker","credits":4,
                "hand":["pinhole_threading"],"deck":["creative_commission"]},
            "rig":[], "servers":servers
        }))
        .unwrap();
        m.set_priority([true; 2], false, false);
        m.begin_recording();
        m
    }

    fn choose(m: &mut ManualMatch, select: impl Fn(&Action) -> bool) {
        for _ in 0..24 {
            let side = m.trusted_game().side;
            let menu = m.menu(side);
            let found = menu.iter().position(&select);
            let index = found
                .or_else(|| menu.iter().position(|a| *a == Action::Continue))
                .unwrap_or_else(|| panic!("no selection in {menu:?}"));
            m.apply(side, m.revision(), index).unwrap();
            if found.is_some() {
                return;
            }
        }
        panic!("failed to reach selection");
    }

    fn encounter_position(ice: Value) -> ManualMatch {
        let mut m =
            board(json!([{"id":"rd","root":[], "ice":[{"id":"enigma","rezzed":true},ice]}]));
        choose(&mut m, |a| matches!(a, Action::Run(id) if id == "rd"));
        for _ in 0..24 {
            if m.game.window() == Some("encounter-ice") {
                return m;
            }
            choose(&mut m, |a| *a == Action::Continue);
        }
        panic!("failed to reach encounter");
    }

    #[test]
    fn a_pass_is_spent_even_when_the_next_seat_could_also_act_first() {
        let mut m = encounter_position(json!({"id":"enigma","rezzed":true}));
        let offered = |side, passes| {
            serde_json::from_value::<Node>(
                json!({"window":"encounter-ice","side":side,"passes":passes,"extension":0}),
            )
            .unwrap()
        };
        let before = offered("runner", 0);
        paid(m.trusted_game(), &before).unwrap();
        let pass = m
            .menu(Side::Runner)
            .iter()
            .position(|a| *a == Action::Continue)
            .unwrap();
        m.apply(Side::Runner, m.revision(), pass).unwrap();
        let g = m.trusted_game();
        paid(g, &offered("corp", 1)).unwrap();
        assert_eq!(paid(g, &offered("corp", 0)), Err("paid-passes"));
        assert_eq!(paid(g, &before), Err("paid-side"));
    }

    #[test]
    fn an_exchange_after_passing_preserves_the_slot_but_retires_the_encounter() {
        let mut m = encounter_position(json!({"id":"tatu_bola","rezzed":true,
            "hosted":[{"id":"botulus","counters":{"virus":1}}]}));
        let g = m.trusted_game();
        let r = g.run.as_ref().unwrap();
        let old = g.uid(r.ice.unwrap());
        let row = [g.row_handle(r.row_id(0).unwrap())];
        let seat = Side::Runner;
        let index = (0..m.menu(seat).len())
            .find(|i| m.check_break(seat, *i, &old, &row).is_ok())
            .unwrap();
        m.apply_break(seat, m.revision(), index, &old, &row)
            .unwrap();
        let incoming = m.game.corp.hand[0].uid;
        choose(&mut m, |a| *a == Action::Select(incoming));
        let returned = m.game.handle(&m.game.corp.hand[0]);
        let image: Node = serde_json::from_value(json!({"schema":2,"pieces":{(returned.clone()):{
            "owner":"corp","id":"tatu_bola","zone":"hand","installed":0,
            "rezzed":false,"faceup":false,"marks":{},"counters":{}
        }}}))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let mut saved = json!({"server":"rd","phase":"movement","position":2,"successful":false,
            "ice":returned,"credits":0,"flags":{(format!("passed:{old}")):1},
            "subs":[{"instruction":["tatu_bola",1],"status":"broken"}],
            "pastIce":{"uid":old,"bypassed":false}});
        let compare = |m: &ManualMatch, v: &Value| {
            run(
                m.trusted_game(),
                Some(&serde_json::from_value(v.clone()).unwrap()),
                &pieces,
            )
        };
        compare(&m, &saved).unwrap();
        saved["pastIce"]["bypassed"] = json!(true);
        assert_eq!(compare(&m, &saved), Err("run-passed-swap"));
        saved["pastIce"]["bypassed"] = json!(false);
        m.begin_recording();
        assert_eq!(run_question(&m.game, "jack-out", None), Some(false));
        assert_eq!(run_question(&m.game, "jack-out", Some("karuna")), None);
        choose(&mut m, |a| *a == Action::Continue);
        compare(&m, &saved).unwrap();
        choose(&mut m, |a| *a == Action::Continue);
        compare(&m, &saved).unwrap();
        assert_eq!(run_question(&m.game, "jack-out", None), Some(true));
        m.game.run.as_mut().unwrap().position = 1;
        saved["position"] = json!(1);
        assert_eq!(compare(&m, &saved), Err("run-passed-swap"));
    }

    #[test]
    fn direct_access_is_a_success_only_for_the_committed_replacement() {
        use trace7_rules::runner::Choice;
        let mut m = board(json!([
            {"id":"remote1","root":[{"id":"offworld_office"}]},
            {"id":"remote2","root":[{"id":"nico_campaign"}]}
        ]));
        choose(&mut m, |a| matches!(a, Action::Play { .. }));
        choose(
            &mut m,
            |a| matches!(a, Action::Runner(Choice::Run(id)) if id == "hq"),
        );
        for _ in 0..24 {
            if m.game.run.as_ref().unwrap().phase == Window::OtherRoot {
                break;
            }
            choose(&mut m, |a| *a == Action::Continue);
        }
        let g = m.trusted_game();
        let r = g.run.as_ref().unwrap();
        assert_eq!(r.phase, Window::OtherRoot);
        let owner = r.replacement_source().unwrap();
        let mut saved = json!({"server":"hq","phase":"success","position":0,"successful":true,
            "subs":[],"credits":0,"flags":{"noBreach":1},
            "replacement":{"server":"hq","source":{"uid":g.journal_handle(owner),"id":"pinhole_threading"}}});
        let image: Node = serde_json::from_value(json!({"schema":2,"pieces":{}})).unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let compare = |m: &ManualMatch, v: &Value| {
            run(
                m.trusted_game(),
                Some(&serde_json::from_value(v.clone()).unwrap()),
                &pieces,
            )
        };
        compare(&m, &saved).unwrap();
        choose(&mut m, |a| matches!(a, Action::Select(_)));
        assert_eq!(m.game.run.as_ref().unwrap().phase, Window::Access);
        compare(&m, &saved).unwrap();
        saved["replacement"]["source"]["uid"] = json!("wrong");
        assert_eq!(compare(&m, &saved), Err("run-phase"));
    }

    #[test]
    fn encounter_matches_the_physical_ice_the_remaining_rows_and_the_run_balance() {
        let mut m = encounter_position(json!({"id":"enigma","rezzed":true}));
        let g = &mut m.game;
        let ice = &g.server("rd").unwrap().ice;
        let [inner, outer] = [g.handle(&ice[0]), g.handle(&ice[1])];
        let copy = json!({"owner":"corp","id":"enigma","zone":"installed","server":"rd",
            "rezzed":true,"faceup":false,"installed":1,"marks":{},"counters":{}});
        let image: Node = serde_json::from_value(json!({"schema":2,"pieces":{
            (inner.clone()):copy,(outer.clone()):copy
        }}))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let r = g.run.as_mut().unwrap();
        r.subs[0].fired = true;
        r.credits = 2;
        let saved = json!({"server":"rd","phase":"encounter-ice","position":2,"ice":outer,
            "credits":2,"successful":false,"flags":{},"extraField":true,
            "subs":[{"instruction":["enigma",1],"status":"fired"},{"instruction":["enigma",2]}]});
        let compare = |v: Value| run(g, Some(&serde_json::from_value(v).unwrap()), &pieces);
        compare(saved.clone()).unwrap();
        let mut stale = saved.clone();
        stale["subs"][0]["instruction"][1] = json!(2);
        assert_eq!(compare(stale), Err("run-instruction"));
        for (key, changed, reason) in [
            ("server", json!("hq"), "run-server"),
            ("position", json!(1), "run-position"),
            ("ice", json!(inner), "run-ice"),
            ("credits", json!(1), "run-credits"),
            ("subs", json!([{},{"status":"fired"}]), "run-row-status"),
            ("subs", json!([{"status":"broken"},{}]), "run-row-status"),
        ] {
            let mut incompatible = saved.clone();
            incompatible[key] = changed;
            assert_eq!(compare(incompatible), Err(reason));
        }
    }
}
