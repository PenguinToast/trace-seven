//! Test adapter for the synthetic boards frozen in tests/recovery/positions.br.
//! Resolve all references against the same physical inventory, including
//! archived hand and discard piles whose storage lives in the private board.
use super::{Aliases, Game, Phase, Piece, Side, Value, json};
use std::collections::HashMap;
use trace7_archive::{Node, Position};
use trace7_live::Checkpoint;
use trace7_rules::Server;

pub(super) fn read(sample: &Value, pos: &Position) -> (Game, Aliases) {
    let seed = sample["match"]["seed"].as_str().unwrap();
    let saved = Checkpoint::load(pos).unwrap();
    let root = saved.root;
    let number = |field| root.get(field).unwrap().as_i64().unwrap();
    // The registration sets the pool, seed and physical handle namespace.
    // The actual opening hand and piles come from the saved position.
    let mut g = super::super::opening(sample, pos).trusted_game().clone();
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
        player.resolving = cards(&p.other);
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
    g.next_remote = g
        .servers
        .iter()
        .filter_map(|s| s.id.strip_prefix("remote")?.parse::<u16>().ok())
        .max()
        .unwrap_or(0)
        + 1;
    g.bad_pub = saved.corp.bad_publicity.try_into().unwrap();
    g.serial = number("serial").try_into().unwrap();
    g.turn = number("turn").try_into().unwrap();
    g.goal = number("goal").try_into().unwrap();
    g.random_index = number("randomIndex").try_into().unwrap();
    context(&mut g, root);
    g.bind(seed, ["starter"; 2]).unwrap();
    (g, aliases)
}

fn context(g: &mut Game, root: &Node) {
    let flag = |k: &str| {
        root.get("flags")
            .and_then(|f| f.get(k))
            .and_then(Node::as_i64)
            .is_some_and(|v| v > 0)
    };
    g.stolen_last_turn = flag("lastSteal");
    g.successful_last_turn = flag("lastSuccess");
    g.ran_last_turn = g.successful_last_turn || flag("lastRun");
    g.trashed_corp_last_turn = flag("lastTrash");
    g.stolen_this_turn = flag("steal");
    g.installed_hq = flag("installedHQ");
    g.installed_ice = flag("install:ice");
    for s in &g.servers {
        let name = &s.id;
        if flag(&format!("ran:{name}")) {
            g.ran.push(name.clone());
        }
        if flag(&format!("success:{name}")) {
            g.successful.push(name.clone());
        }
        if flag(&format!("breach:{name}")) {
            g.breached.push(name.clone());
        }
        if flag(&format!("lastSuccess:{name}")) || (name == "hq" && flag("lastHQ")) {
            g.successful_servers_last_turn.push(name.clone());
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
        let piece: Piece = serde_json::from_value(json!({
            "uid":slot,"handle":handle,"id":p.id,
            "host":pieces.host(p).map(|h|uid[h.key].0),
            "rezzed":face("rezzed"),"faceup":face("faceup"),"installed":p.installed.max(0),
            "credits":counter("credit"),"advancement":counter("advancement"),
            "virus":counter("virus"),"power":counter("power"),"agenda":counter("agenda"),
        }))
        .unwrap();
        copies.insert(p.key, piece);
    }
    (copies, aliases)
}
