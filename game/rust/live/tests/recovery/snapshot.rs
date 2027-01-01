//! Test adapter for the synthetic boards frozen in tests/recovery/positions.br.
//! Resolve all references against the same physical inventory, including
//! archived hand and discard piles whose storage lives in the private board.
use super::{Aliases, Game, Phase, Piece, Side, Value, json};
use std::collections::HashMap;
use trace7_archive::{Node, Position};
use trace7_live::Checkpoint;
use trace7_rules::Server;

pub(super) fn shell(sample: &Value) -> Game {
    // The isolated snapshot supplies the entire physical inventory. A
    // generated deal with the recorded identities can enqueue unrelated
    // setup effects (for example, starting directives). Use an inert
    // opening shell and replace every zone and both identities below.
    let deck = |identity, print| trace7_rules::Deck {
        identity: super::id(identity).unwrap(),
        copies: vec![super::id(print).unwrap(); 12],
        format: "starter".to_owned(),
    };
    Game::new(
        sample["match"]["seed"].as_str().unwrap(),
        [
            deck("the_syndicate_profit_over_principle", "hedge_fund"),
            deck("the_catalyst_convention_breaker", "sure_gamble"),
        ],
    )
    .unwrap()
}

// See tests/server/frozenPositions.test.ts. Only the three pre-release
// fixture batches need an explicit metadata default. A pin on the frame
// takes precedence. The pool controls card membership, never rules logic.
pub(super) fn pool(index: usize, frame: Option<i64>, sample: &Value) -> u8 {
    frame
        .or_else(|| sample["match"]["cardPoolVersion"].as_i64())
        .unwrap_or(match index {
            580..769 => 2,
            769..1117 => 3,
            1117..1718 => 4,
            _ => 1,
        })
        .try_into()
        .unwrap()
}

pub(super) struct Snapshot {
    pub game: Game,
    pub aliases: Aliases,
    pub names: Vec<String>,
    pub material: Value,
    pub condition_slots: Vec<(Side, usize)>,
}

pub(super) fn read(index: usize, sample: &Value, pos: &Position) -> Snapshot {
    let seed = sample["match"]["seed"].as_str().unwrap();
    let saved = Checkpoint::load(pos).unwrap();
    let root = saved.root;
    let number = |field| root.get(field).unwrap().as_i64().unwrap();
    let mut g = if sample["match"]["job"] == "warehouse" {
        super::super::opening(sample, pos).trusted_game().clone()
    } else {
        super::super::smart_opening(shell(sample))
            .trusted_game()
            .clone()
    };
    g.pool_version = pool(
        index,
        root.get("cardPoolVersion").and_then(Node::as_i64),
        sample,
    );
    let (copies, aliases) = physical_copies(&mut g, &saved);
    let pieces = &saved.runtime.pieces;
    let pile = |ids: &Node| {
        ids.as_array()
            .unwrap()
            .iter()
            .map(|id| copies[id.as_str().unwrap()].clone())
            .collect()
    };
    // Checkpoint resolves both direct references and piles backed by the
    // corresponding private board to the same engine object.
    let physical: HashMap<_, _> = pieces
        .iter()
        .map(|p| {
            (
                std::ptr::from_ref(pieces.get(p.key).unwrap()),
                &copies[p.key],
            )
        })
        .collect();
    let from = |p: &Node| physical[&std::ptr::from_ref(p)].clone();
    let cards = |ps: &[&Node]| ps.iter().map(|p| from(p)).collect();
    for (player, p) in [(&mut g.corp, &saved.corp), (&mut g.runner, &saved.runner)] {
        player.identity = from(p.identity);
        player.credits = p.credits.try_into().unwrap();
        player.clicks = p.clicks.try_into().unwrap();
        player.tags = p.tags.try_into().unwrap();
        player.points = p.points.try_into().unwrap();
        player.core = p.core.try_into().unwrap();
        player.hand = cards(&p.piles.hand);
        player.deck = cards(&p.piles.deck);
        player.discard = cards(&p.discard);
        player.scored = cards(&p.scored);
        // The archived "other" pile mixes cards currently resolving and
        // cards already removed. A later removal appends to the latter.
        (player.removed, player.resolving) =
            p.other.iter().map(|node| from(node)).partition(|card| {
                pieces
                    .iter()
                    .nth(card.uid as usize)
                    .and_then(|p| pieces.marks(p))
                    .and_then(|marks| marks.get("removed"))
                    .and_then(Node::as_i64)
                    == Some(1)
            });
    }
    if let Some(index) = pieces
        .iter()
        .nth(g.corp.identity.uid as usize)
        .and_then(|p| pieces.marks(p))
        .and_then(|marks| marks.get("namedType"))
        .and_then(Node::as_i64)
    {
        // Historical kitaraEffects.ts stored its public declaration as a
        // slot in this frozen list. Resolve that number once at the boundary.
        use trace7_rules::Kind::*;
        const TYPES: &[trace7_rules::Kind] = &[
            Asset, Ice, Operation, Upgrade, Agenda, Event, Program, Hardware, Resource, Identity,
        ];
        g.chosen_type = Some(TYPES[usize::try_from(index).unwrap()]);
    }
    for p in pieces.iter() {
        let card = &copies[p.key];
        if !card.faceup || !card.id.card().has_subtype("current") {
            continue;
        }
        let marked = |name| {
            pieces
                .marks(p)
                .and_then(|m| m.get(name))
                .and_then(Node::as_i64)
                == Some(1)
        };
        if marked("playing") && marked("resolving") {
            activate_current(&mut g, card);
        }
    }
    g.servers = root
        .get("servers")
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .map(|s| Server {
            id: s.get("id").unwrap().as_str().unwrap().into(),
            ice: pile(s.get("ice").unwrap()),
            root: pile(s.get("root").unwrap()),
        })
        .collect();
    g.rig = pile(root.get("rig").unwrap());
    // The Corp may have emptied every remote. Installation numbering
    // resumes from the counter in the frame, not the largest surviving id.
    g.next_remote = u16::try_from(
        root.get("installs")
            .unwrap()
            .get("lastRemote")
            .unwrap()
            .as_i64()
            .unwrap(),
    )
    .unwrap()
        + 1;
    g.bad_pub = saved.corp.bad_publicity.try_into().unwrap();
    g.serial = number("serial").try_into().unwrap();
    g.turn = number("turn").try_into().unwrap();
    g.goal = number("goal").try_into().unwrap();
    g.random_index = number("randomIndex").try_into().unwrap();
    // A previous choice may already have blanked a faceup Runner card
    // for the rest of this turn. Keep the exact copy across the reload.
    let mut muted = Vec::new();
    for p in pieces.iter() {
        let Some(until) = pieces
            .marks(p)
            .and_then(|marks| marks.get("muted"))
            .and_then(Node::as_i64)
        else {
            continue;
        };
        let uid = copies[p.key].uid;
        if until == i64::from(g.serial) && g.rig.iter().any(|card| card.uid == uid) {
            muted.push((uid, g.serial));
        }
    }
    if !muted.is_empty() {
        let mut state = json!(g.runner_state);
        state["muted"] = json!(muted);
        g.runner_state = serde_json::from_value(state).unwrap();
    }
    context(&mut g, root);
    if sample["match"]["job"].is_string() {
        super::raids::restore(&mut g, &sample["match"], &saved);
    }
    // The digest covers the archived pile order, including any condition
    // preceding an operation still resolving in the same "other" pile.
    let material = super::material(&g);
    // Legacy "other" mixes resolving cards, stored cards and conditions.
    // Restore both sides' conditions before resuming encounter triggers.
    // The earliest fixtures predate the explicit storedCard mark, so also
    // exclude copies held in the host's own faceup storage.
    let condition = |p: &mut Piece| {
        if p.host.is_none() || !p.faceup {
            return false;
        }
        let saved = pieces.iter().nth(p.uid as usize).unwrap();
        let host = &copies[pieces.host(saved).unwrap().key];
        if pieces
            .marks(saved)
            .and_then(|marks| marks.get("storedCard"))
            .and_then(Node::as_i64)
            == Some(1)
            || trace7_rules::definition(host.id)
                .and_then(|d| d.storage)
                .is_some_and(|rule| rule.permits(host.id, p.id, p.faceup))
        {
            return false;
        }
        p.id.card().kind == trace7_rules::Kind::Operation
            || trace7_rules::definition(p.id).is_some_and(|card| {
                card.modifiers
                    .contains(&trace7_rules::cards::Modifier::HostedCondition)
            })
    };
    let mut condition_slots = Vec::new();
    for side in [Side::Corp, Side::Runner] {
        let player = g.player_mut(side);
        // Record the physical slots before moving any copy. The adapter's
        // native material lists resolving copies before attached copies.
        let mut slot = player.removed.len();
        let conditions: Vec<_> = player
            .resolving
            .extract_if(.., |p| {
                if condition(p) {
                    condition_slots.push((side, slot));
                    true
                } else {
                    slot += 1;
                    false
                }
            })
            .collect();
        for card in conditions {
            let host = card.host.unwrap();
            g.attach_condition(card, host).unwrap();
        }
    }
    let formats = g.formats.clone();
    g.bind(seed, [&formats[0], &formats[1]]).unwrap();
    let names = pieces.iter().map(|p| p.uid.to_owned()).collect();
    Snapshot {
        game: g,
        aliases,
        names,
        material,
        condition_slots,
    }
}

pub(super) fn activate_current(g: &mut Game, piece: &Piece) {
    let owner = piece.id.card().side;
    assert!(g.player(owner).resolving.iter().any(|p| p.uid == piece.uid));
    assert!(g.current.is_none());
    g.current = Some(
        serde_json::from_value(json!({
            "source":piece.uid, "owner":owner, "remove_on_expiry":false
        }))
        .unwrap(),
    );
}

fn context(g: &mut Game, root: &Node) {
    let flag = |k: &str| {
        root.get("flags")
            .and_then(|f| f.get(k))
            .and_then(Node::as_i64)
            .is_some_and(|v| v > 0)
    };
    g.last_runner.stole = flag("lastSteal");
    g.last_runner
        .successful
        .ensure_total(usize::from(flag("lastSuccess")));
    g.last_runner.attempted = g.last_runner.succeeded() || flag("lastRun");
    g.last_runner.trashed_corp = flag("lastTrash");
    g.this_turn.stole = flag("steal");
    g.this_turn.installed_hq = flag("installedHQ");
    g.this_turn.installed_ice = flag("install:ice");
    if flag("hqWindow") {
        use trace7_rules::{cards::selection::BoardTiming, definition};
        // The old recording has one open-window flag. Bind it to the
        // active copies present at this response, before any new install.
        let responders = g
            .rig
            .iter()
            .filter(|p| {
                p.faceup
                    && definition(p.id)
                        .and_then(|d| d.board_target)
                        .is_some_and(|r| matches!(r.timing, BoardTiming::Response("hq")))
            })
            .map(|p| p.uid)
            .collect::<Vec<_>>();
        let mut state = json!(g.runner_state);
        state["run_responses"] = json!(responders);
        g.runner_state = serde_json::from_value(state).unwrap();
    }
    for s in &g.servers {
        let name = &s.id;
        if flag(&format!("ran:{name}")) {
            g.this_turn.ran.push(name.clone());
        }
        if flag(&format!("success:{name}")) {
            g.this_turn.successful.push(name.clone());
        }
        if flag(&format!("breach:{name}")) {
            g.this_turn.breached.push(name.clone());
        }
        if flag(&format!("lastSuccess:{name}")) || (name == "hq" && flag("lastHQ")) {
            g.last_runner.successful.push(name.clone());
        }
    }
    g.active = match root.get("active").unwrap().as_str().unwrap() {
        "runner" => Side::Runner,
        "corp" => Side::Corp,
        _ => unreachable!(),
    };
    g.side = g.active;
    g.phase = Phase::Action;
}

fn physical_copies<'a>(g: &mut Game, saved: &Checkpoint<'a>) -> (HashMap<&'a str, Piece>, Aliases) {
    let mut filler = g.corp.identity.clone();
    while g.next_handle() < saved.next_uid {
        g.rotate(&mut filler);
    }
    let handles: HashMap<_, _> = (0..saved.next_uid)
        .map(|n| (g.public_handle(n), n))
        .collect();
    let pieces = &saved.runtime.pieces;
    let mut aliases = Aliases::new();
    let mut uid = HashMap::new();
    for (i, p) in pieces.iter().enumerate() {
        // Some synthetic boards use fixture IDs outside the shuffled deal.
        let handle = handles.get(p.uid).copied().unwrap_or_else(|| {
            g.rotate(&mut filler);
            filler.handle
        });
        aliases.insert(g.public_handle(handle), p.uid.to_owned());
        uid.insert(p.key, (i as u32, handle));
    }
    let mut copies = HashMap::new();
    for p in pieces.iter() {
        let (slot, handle) = uid[p.key];
        let raw = pieces.get(p.key).unwrap();
        let counter = |key| {
            pieces
                .counters(p)
                .and_then(|c| c.get(key))
                .and_then(Node::as_i64)
                .unwrap_or(0)
        };
        let face = |key| raw.get(key).and_then(Node::as_bool).unwrap();
        let mut piece: Piece = serde_json::from_value(json!({
            "uid":slot,"handle":handle,"id":p.id,
            "created":pieces.marks(p).and_then(|m|m.get("created")).is_some(),
            "host":pieces.host(p).map(|h|uid[h.key].0),
            "rezzed":face("rezzed"),"faceup":face("faceup"),"installed":p.installed.max(0),
            "credits":counter("credit"),"advancement":counter("advancement"),
            "virus":counter("virus"),"power":counter("power"),"agenda":counter("agenda"),
        }))
        .unwrap();
        // Non-agendas scored as agendas carry the awarded amount on
        // their installation in the recorded state.
        if piece.id.card().points.is_none() {
            piece.score_value = pieces
                .marks(p)
                .and_then(|m| m.get("bonusPoints"))
                .and_then(Node::as_i64)
                .map(|n| n.try_into().unwrap());
        }
        copies.insert(p.key, piece);
    }
    (copies, aliases)
}

// Per-seat handles can rotate on a draw, shuffle or install. The saved
// physical inventory order supplies native UIDs in physical_copies.
pub(super) fn current_aliases(g: &Game, names: &[String]) -> Aliases {
    names
        .iter()
        .enumerate()
        .filter_map(|(uid, name)| g.piece(uid as u32).map(|p| (g.handle(p), name.clone())))
        .collect()
}
