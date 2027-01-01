//! Compare physical copies in the two engines. The saved piece table also
//! contains snapshots. Only a reference from an actual pile (or a board-
//! backed pile resolved by Checkpoint) can identify a live copy.
use super::ManualMatch;
use crate::Checkpoint;
use trace7_archive::{
    Node, Position, Viewer,
    pieces::{Orientation, Pieces, Side as Owner},
};
use trace7_rules::{
    Game, Piece, Side,
    cards::orders::central_face,
    visibility::{Board, OffBoard},
};

pub(super) mod choice;

type Check = Result<(), &'static str>;

struct Inventory<'a, 'image> {
    game: &'a Game,
    pieces: &'a Pieces<'image>,
}

impl Inventory<'_, '_> {
    fn is_copy(&self, p: &Piece, raw: &Node) -> bool {
        self.pieces
            .get(&self.game.handle(p))
            .is_some_and(|row| std::ptr::eq(row, raw))
    }

    fn copy(&self, p: &Piece, raw: &Node, zone: &str) -> Check {
        let handle = self.game.handle(p);
        // Checkpoint retains references into this exact piece table. Comparing
        // Node contents would silently accept permutations of identical prints.
        if !self
            .pieces
            .get(&handle)
            .is_some_and(|row| std::ptr::eq(row, raw))
        {
            return Err("copy-handle");
        }
        let saved = self.pieces.piece(&handle).ok_or("missing-copy")?;
        if saved.id != p.id.name() {
            return Err(match zone {
                "identity" => "identity-print",
                "deck" => "deck-print",
                "hand" => "hand-print",
                "installed" => "installed-print",
                "discard" => "discard-print",
                "scored" => "scored-print",
                _ => "other-print",
            });
        }
        let owner = match p.id.card().side {
            Side::Corp => Owner::Corp,
            Side::Runner => Owner::Runner,
        };
        if saved.owner != owner || saved.zone != zone {
            return Err("copy-zone");
        }
        // While funding, the selected host may belong to the committed
        // placement rather than the still-inactive piece.
        let host = if zone == "installing" {
            Board {
                g: self.game,
                seat: Side::Runner,
            }
            .placements()
            .find(|(copy, _)| copy.uid == p.uid)
            .ok_or("install-target")?
            .1
        } else {
            p.host
        }
        .map(|uid| self.game.uid(uid));
        if self.pieces.host(saved).map(|h| h.key) != host.as_deref() {
            return Err("copy-host");
        }
        if (saved.orientation == Orientation::Rezzed) != p.rezzed {
            return Err("copy-rez");
        }
        // Identities and scored cards are always public. TS initializes an
        // identity with the default facedown bit, unlike the native engine.
        if !p.rezzed
            && !matches!(
                zone,
                "identity" | "scored" | "other" | "aside" | "installing"
            )
            && (saved.orientation == Orientation::Faceup) != p.faceup
        {
            return Err("copy-face");
        }
        let marks = self.pieces.marks(saved).ok_or("installation-marks")?;
        let mark = |name: &str| match marks.get(name) {
            None => Ok(0),
            Some(v) => v.as_i64().ok_or("mark-type"),
        };
        if i64::from(p.face) != mark("face")? {
            return Err("copy-face-number");
        }
        // A condition print stored by another card must not gain its play
        // effects on import. Older images had no explicit storage mark.
        if marks.get("storedCard").is_some()
            && (mark("storedCard")? != 1
                || zone != "hosted"
                || p.host.is_none()
                || !p.faceup
                || p.is_condition())
        {
            return Err("copy-storage");
        }
        if zone == "identity" && owner == Owner::Corp && p.face == 0 {
            // A hidden choice can be present before a public flip. Once
            // revealed, TS retains the redundant secret until the next reset.
            let secret = self
                .game
                .secret_face
                .or_else(|| {
                    self.game
                        .secret_server
                        .and_then(|server| central_face(p.id, server))
                })
                .unwrap_or(0);
            if i64::from(secret) != mark("secret")? {
                return Err("identity-secret");
            }
        }
        if zone == "installed" {
            if saved.installed != i64::from(p.installed) {
                return Err("install-turn");
            }
            if owner == Owner::Corp
                && !p.rezzed
                && !p.faceup
                && p.host.is_none()
                && (mark("runnerSeen")? != 0) != p.runner_seen
            {
                return Err(if p.runner_seen {
                    "runner-seen-native-only"
                } else {
                    "runner-seen-legacy-only"
                });
            }
        }
        let counters = self.pieces.counters(saved).ok_or("copy-counters")?;
        for (key, amount) in [
            ("advancement", p.advancement),
            ("agenda", p.agenda),
            ("hostedBadPub", p.publicity),
            ("credit", p.credits),
            ("power", p.power),
            ("virus", p.virus),
        ] {
            let expected = match counters.get(key) {
                Some(n) => n.as_i64().ok_or("counter-type")?,
                None => 0,
            };
            if expected != i64::from(amount) {
                return Err(match (zone, key, expected > i64::from(amount)) {
                    ("discard", _, true) => "discard-counter-legacy",
                    ("discard", _, false) => "discard-counter-native",
                    ("installed", "credit", true) => "installed-credit-legacy",
                    ("installed", "credit", false) => "installed-credit-native",
                    ("installed", "power", true) => match p.id.card().kind {
                        trace7_rules::Kind::Ice => "ice-power-legacy",
                        _ if owner == Owner::Corp => "root-power-legacy",
                        _ => "rig-power-legacy",
                    },
                    ("installed", "power", false) => "installed-power-native",
                    ("installed", "virus", true) => "installed-virus-legacy",
                    ("installed", "virus", false) => "installed-virus-native",
                    ("installed", _, _) => "installed-counter",
                    ("identity", _, _) => "identity-counter",
                    ("scored", _, true) => "scored-counter-legacy",
                    ("scored", _, false) => "scored-counter-native",
                    ("hand", _, true) => "hand-counter-legacy",
                    ("hand", _, false) => "hand-counter-native",
                    ("deck", _, _) => "deck-counter",
                    ("other" | "aside", _, _) => "other-counter",
                    ("hosted", _, _) => "hosted-counter",
                    ("installing", _, _) => "installing-counter",
                    _ => "counter-value",
                });
            }
        }
        Ok(())
    }

    fn pile(&self, native: &[Piece], saved: &[&Node], zone: &'static str) -> Check {
        if native.len() != saved.len() {
            return Err(zone);
        }
        for (p, row) in native.iter().zip(saved) {
            self.copy(p, row, zone)?;
        }
        Ok(())
    }

    fn hand(&self, seat: Side, saved: &[&Node]) -> Check {
        let board = Board { g: self.game, seat };
        if board.reserved(seat).is_none() {
            return self.pile(&self.game.player(seat).hand, saved, "hand");
        }
        let mut rows = saved.iter();
        for p in board.hand(seat).flatten() {
            self.copy(p, rows.next().ok_or("funding-hand")?, "hand")?;
        }
        if rows.next().is_some() {
            return Err("funding-hand");
        }
        Ok(())
    }

    fn committed(&self, p: &Piece, raw: &Node, target: &str) -> Check {
        self.copy(p, raw, target)?;
        let saved = self
            .pieces
            .piece(&self.game.handle(p))
            .ok_or("funding-copy")?;
        let marks = self.pieces.marks(saved).ok_or("funding-marks")?;
        if saved.orientation != Orientation::Faceup
            || marks.get("removed").is_some()
            || marks.get("resolving").is_some()
            || match target {
                "other" => marks.get("playing").and_then(Node::as_i64) != Some(1),
                "installing" => marks.get("playing").is_some(),
                _ => true,
            }
        {
            return Err("funding-stage");
        }
        Ok(())
    }

    fn installed<'a>(
        &self,
        native: impl Iterator<Item = &'a Piece>,
        references: Option<&Node>,
        server: Option<&str>,
    ) -> Check {
        let mut keys = references
            .and_then(Node::as_array)
            .ok_or("install-list")?
            .iter();
        for p in native {
            let key = keys.next().and_then(Node::as_str).ok_or("install-count")?;
            let row = self.pieces.get(key).ok_or("install-copy")?;
            if row.get("server").and_then(Node::as_str) != server {
                return Err("install-server");
            }
            self.copy(p, row, "installed")?;
        }
        if keys.next().is_some() {
            return Err("install-count");
        }
        Ok(())
    }

    fn other(&self, seat: Side, saved: &[&Node]) -> Check {
        let g = self.game;
        let board = Board { g, seat };
        // Legacy "other" interleaves distinct native piles. Preserve order
        // inside each of them, including the cards held on a single host.
        let mut held = g
            .hosted
            .iter()
            .filter(|p| p.host.is_some() && p.id.card().side == seat);
        // A set-aside may live in a suspended search or host continuation.
        // Use the engine's inventory so these don't disappear on migration.
        // A committed direct action is present in the shared inventory.
        // Check its stricter TS marks separately, exactly once.
        let mut reserved = super::funding::staged(g).filter(|(p, _)| p.id.card().side == seat);
        let uid = reserved.map(|(p, _)| p.uid);
        let mut outside = board
            .off_board(seat)
            .filter(|(p, _)| Some(p.uid) != uid)
            .collect::<Vec<_>>();
        let mut attached = g
            .servers
            .iter()
            .filter(|_| seat == Side::Corp)
            .flat_map(|s| s.children())
            .collect::<Vec<_>>();
        let mut placing = board
            .placements()
            .filter(|(p, _)| p.id.card().side == seat && Some(p.uid) != uid);
        for raw in saved {
            if let Some((p, zone)) = reserved
                && self.is_copy(p, raw)
            {
                self.committed(p, raw, zone)?;
                reserved = None;
                continue;
            }
            let zone = raw.get("zone").and_then(Node::as_str).ok_or("other-zone")?;
            let p = match zone {
                "hosted" => held.next(),
                "installed" => {
                    let index = attached
                        .iter()
                        .position(|p| self.is_copy(p, raw))
                        .ok_or("attachment")?;
                    Some(attached.swap_remove(index))
                }
                "installing" => placing.next().map(|(p, _)| p),
                "other" | "aside" => {
                    let index = outside
                        .iter()
                        .position(|(p, _)| self.is_copy(p, raw))
                        .ok_or("other-copy")?;
                    let (p, kind) = outside.remove(index);
                    if outside[..index].iter().any(|(_, earlier)| *earlier == kind) {
                        return Err("other-order");
                    }
                    self.disposition(p, kind)?;
                    Some(p)
                }
                _ => return Err("other-zone"),
            }
            .ok_or("other-count")?;
            self.copy(p, raw, zone)?;
        }
        if reserved.is_some() {
            return Err("funding-copy");
        }
        if !attached.is_empty()
            || held.next().is_some()
            || !outside.is_empty()
            || placing.next().is_some()
        {
            return Err("other-count");
        }
        Ok(())
    }

    fn disposition(&self, p: &Piece, kind: OffBoard) -> Check {
        let saved = self
            .pieces
            .piece(&self.game.handle(p))
            .ok_or("other-copy")?;
        let marks = self.pieces.marks(saved).ok_or("other-marks")?;
        let set = |key| {
            marks
                .get(key)
                .and_then(Node::as_i64)
                .is_some_and(|n| n != 0)
        };
        // TS puts paid plays, active operations, removed cards and temporary
        // set-asides into one list. A wrong disposition changes future rules.
        let expected = if set("removed") {
            OffBoard::Removed
        } else if set("resolving") || set("playing") {
            OffBoard::Resolving
        } else if saved.orientation == Orientation::Facedown {
            OffBoard::PrivateAside
        } else {
            OffBoard::Aside
        };
        if expected != kind {
            return Err("other-disposition");
        }
        if (saved.orientation == Orientation::Facedown) != (kind == OffBoard::PrivateAside) {
            return Err("other-visibility");
        }
        Ok(())
    }
}

pub(super) fn compare(
    game: &mut ManualMatch,
    position: &Position,
    checkpoint: &Checkpoint<'_>,
) -> Check {
    if !position
        .engine()
        .and_then(|image| image.get("root"))
        .is_some_and(|root| std::ptr::eq(root, checkpoint.root))
    {
        return Err("checkpoint-root");
    }
    choice::compare(game.trusted_game(), &checkpoint.runtime.resolution)?;
    let corrected = match compare_inventory(game.trusted_game(), checkpoint) {
        Err("runner-seen-native-only") if unversioned(checkpoint.root) => {
            let board = position
                .project(Viewer::Runner)
                .map_err(|_| "runner-board")?;
            let mut corrected = game.game.clone();
            restore_hidden_slots(
                &mut corrected,
                checkpoint.root,
                &checkpoint.runtime.pieces,
                &board,
            )?;
            corrected
        }
        result => return result,
    };
    compare_inventory(&corrected, checkpoint)?;
    if corrected.actions() != game.menu {
        return Err("correction-changed-offer");
    }
    game.game = corrected;
    Ok(())
}

pub(super) fn unversioned(root: &Node) -> bool {
    root.get("cardPoolVersion").is_none() && root.get("wire").is_none()
}

/// Original recordings can disclose a card for the duration of an access
/// without granting the Runner an enduring remembered face. Only retract
/// newly inferred knowledge if the historical installation and that exact
/// Runner slot agree. An access prompt is not a grant on the board.
fn restore_hidden_slots(
    g: &mut Game,
    root: &Node,
    pieces: &Pieces<'_>,
    board: &serde_json::Value,
) -> Check {
    if !unversioned(root) {
        return Err("runner-seen-native-only");
    }
    let sites = board["servers"].as_array().ok_or("runner-servers")?;
    if sites.len() != g.servers.len() {
        return Err("runner-servers");
    }
    let mut forget = Vec::new();
    for (site, saved) in g.servers.iter().zip(sites) {
        if saved["id"] != site.id {
            return Err("runner-server");
        }
        let mut compare = |key: &str, row: &mut dyn Iterator<Item = &Piece>| -> Check {
            let mut faces = saved[key].as_array().ok_or("runner-row")?.iter();
            for p in row {
                let face = faces.next().ok_or("runner-row")?;
                if p.rezzed || p.faceup || !p.runner_seen {
                    continue;
                }
                let handle = g.handle(p);
                let copy = pieces.piece(&handle).ok_or("missing-copy")?;
                let marks = pieces.marks(copy).ok_or("installation-marks")?;
                if copy.id != p.id.name()
                    || copy.owner != Owner::Corp
                    || copy.zone != "installed"
                    || copy.orientation != Orientation::Facedown
                    || copy.server != Some(site.id.as_str())
                    || copy.installed != i64::from(p.installed)
                    || pieces.host(copy).is_some()
                    || face["uid"] != handle
                    || face.get("id").is_some()
                    || face.get("rezzed").is_some()
                {
                    return Err("runner-copy");
                }
                match (marks.get("runnerSeen"), face.get("seenId")) {
                    (None, None) => forget.push(p.uid),
                    (Some(mark), Some(id)) if mark.as_i64() == Some(1) && id == copy.id => {}
                    _ => return Err("runner-knowledge"),
                }
            }
            if faces.next().is_some() {
                return Err("runner-row");
            }
            Ok(())
        };
        compare("ice", &mut site.ice.iter())?;
        compare("root", &mut site.root_slots())?;
    }
    for uid in forget {
        g.piece_mut(uid).ok_or("missing-copy")?.runner_seen = false;
    }
    Ok(())
}

fn compare_inventory(g: &Game, checkpoint: &Checkpoint<'_>) -> Check {
    // Deleted servers do not free their IDs. The current layout alone
    // cannot prove that the next remote will receive the original name.
    if checkpoint
        .root
        .get("installs")
        .and_then(|v| v.get("lastRemote"))
        .and_then(Node::as_i64)
        != Some(i64::from(g.next_remote) - 1)
    {
        return Err("remote-sequence");
    }
    let inventory = Inventory {
        game: g,
        pieces: &checkpoint.runtime.pieces,
    };
    for (side, saved) in [
        (Side::Corp, &checkpoint.corp),
        (Side::Runner, &checkpoint.runner),
    ] {
        let p = g.player(side);
        inventory.copy(&p.identity, saved.identity, "identity")?;
        let board = Board { g, seat: side };
        if board.deck_count(side) != p.deck.len() {
            // A paid search can hold a single selected copy in the stack
            // until the shuffle settles. TS has already moved it out.
            let mut rows = saved.piles.deck.iter();
            let mut staged = 0;
            for card in &p.deck {
                if board.placements().any(|(q, _)| q.uid == card.uid) {
                    staged += 1;
                } else {
                    inventory.copy(card, rows.next().ok_or("deck")?, "deck")?;
                }
            }
            if staged != 1 || rows.next().is_some() {
                return Err("deck");
            }
        } else {
            inventory.pile(&p.deck, &saved.piles.deck, "deck")?;
        }
        inventory.hand(side, &saved.piles.hand)?;
        inventory.pile(&p.scored, &saved.scored, "scored")?;
        inventory.pile(&p.discard, &saved.discard, "discard")?;
        inventory.other(side, &saved.other)?;
    }
    inventory.installed(g.rig.iter(), checkpoint.root.get("rig"), None)?;
    let servers = checkpoint
        .root
        .get("servers")
        .and_then(Node::as_array)
        .ok_or("servers")?;
    if servers.len() != g.servers.len() {
        return Err("server-count");
    }
    for (site, row) in g.servers.iter().zip(servers) {
        let id = Some(site.id.as_str());
        if row.get("id").and_then(Node::as_str) != id {
            return Err("server-id");
        }
        inventory.installed(site.ice.iter(), row.get("ice"), id)?;
        inventory.installed(site.root_slots(), row.get("root"), id)?;
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn check_staged_inventory(g: &Game, zone: &str) {
    use serde_json::json;
    let seat = Side::Runner;
    let (reserved, _) = super::funding::staged(g).unwrap();
    let key = g.handle(reserved);
    let mut rows = json!({});
    let mut hand = Vec::new();
    for p in &g.runner.hand {
        let staged = p.uid == reserved.uid;
        let handle = g.handle(p);
        rows[&handle] = json!({
            "owner":"runner", "zone":if staged {zone} else {"hand"}, "id":p.id.name(),
            "installed":-1, "faceup":staged, "rezzed":false, "marks":{}, "counters":{}
        });
        if !staged {
            hand.push(handle);
        }
    }
    for playing in [true, false] {
        rows[&key]["marks"] = if playing {
            json!({"playing":1})
        } else {
            json!({})
        };
        let image: Node = serde_json::from_value(json!({"schema":2, "pieces":rows})).unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let inventory = Inventory {
            game: g,
            pieces: &pieces,
        };
        let mut grip = hand
            .iter()
            .map(|k| pieces.get(k).unwrap())
            .collect::<Vec<_>>();
        inventory.hand(seat, &grip).unwrap();
        grip.reverse();
        assert!(inventory.hand(seat, &grip).is_err());
        let target = pieces.get(&key).unwrap();
        assert_eq!(
            inventory.other(seat, &[target]).is_ok(),
            playing == (zone == "other")
        );
        assert!(inventory.other(seat, &[]).is_err());
        assert!(inventory.other(seat, &[target, target]).is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use trace7_rules::{Deck, id};

    fn game() -> Game {
        let deck = |identity, print| Deck {
            identity: id(identity).unwrap(),
            format: "starter".into(),
            copies: vec![id(print).unwrap(); 12],
        };
        Game::new(
            "legacy-copy-check",
            [
                deck("the_syndicate_profit_over_principle", "pad_campaign"),
                deck("the_catalyst_convention_breaker", "sure_gamble"),
            ],
        )
        .unwrap()
    }

    #[test]
    fn a_suspended_installation_binds_the_selected_copy_even_in_an_unchanged_pile() {
        use trace7_archive::resolution::Resolution;
        use trace7_rules::{
            Effect::Corp,
            Side::Corp as C,
            cards::{CorpEffect, Orders},
        };
        let mut g = game();
        g.corp.hand[0].id = id("peer_review").unwrap();
        let source = g.corp.hand[0].uid;
        let destination = CorpEffect::Orders(Orders::DestinationFor {
            source,
            except_root: None,
        });
        let first = g.handle(&g.corp.deck[0]);
        let second = g.handle(&g.corp.deck[1]);
        assert_eq!(g.corp.deck[0].id, g.corp.deck[1].id);
        let snapshot = format!("{first}@1");
        for (choose, role, effect) in [
            ("install-destination", "subject", destination),
            (
                "install-destination",
                "subject",
                CorpEffect::FreeRevealedInstall,
            ),
            ("remote-destination", "chosenCard", destination),
            (
                "install-or-add-to-hq",
                "affected",
                CorpEffect::ConfirmFreeInstall,
            ),
        ] {
            let mut target = g.clone();
            target
                .ask(C, C, target.corp.deck[0].uid, Corp(effect))
                .unwrap();
            let check = |field: &str, key: &str| {
                let image: Node = serde_json::from_value(json!({
                    "schema":2, "root":{}, "pieces":{(first.clone()):{},(second.clone()):{},(snapshot.clone()):{"uid":first}},
                    "resolution":{"choice":{"choose":choose},"selection":{(field):{"$piece":key}}}
                })).unwrap();
                choice::compare(&target, &Resolution::load(&image).unwrap())
            };
            assert_eq!(check(role, &first), Ok(()));
            assert_eq!(check(role, &second), Err("selection-copy"));
            assert_eq!(check(role, &snapshot), Err("selection-copy"));
            assert_eq!(check("other", &first), Err("selection-role"));
        }
    }

    #[test]
    fn a_faceup_decision_tracks_the_installed_copy_across_handle_rotation() {
        use trace7_archive::resolution::Resolution;
        use trace7_rules::{Action, Phase};
        let mut g = game();
        g.side = Side::Corp;
        g.active = Side::Corp;
        g.phase = Phase::Action;
        g.corp.clicks = 3;
        g.corp.identity.id = id("bangun_when_disaster_strikes").unwrap();
        let agenda = id("offworld_office").unwrap();
        g.corp.hand[0].id = agenda;
        g.corp.hand[1].id = agenda;
        let incoming = g.corp.hand[0].uid;
        let old = g.uid(incoming);
        let another = g.handle(&g.corp.hand[1]);
        g.apply(Action::Install {
            uid: incoming,
            server: Some("new".into()),
            cost: 0,
        })
        .unwrap();
        let new = g.uid(incoming);
        assert_ne!(new, old);
        let check = |owner: &str, key: &str| {
            let image: Node = serde_json::from_value(json!({
                "schema":2,"root":{},"pieces":{(key):{}},
                "resolution":{"choice":{"choose":"install-faceup","card":owner},"selection":{"affected":{"$piece":key}}}
            })).unwrap();
            choice::compare(&g, &Resolution::load(&image).unwrap())
        };
        let owner = g.corp.identity.id.name();
        assert_eq!(check(owner, &new), Ok(()));
        assert_eq!(check(owner, &old), Err("selection-copy"));
        assert_eq!(check(owner, &another), Err("selection-copy"));
        assert_eq!(check("other", &new), Err("selection-state"));
    }

    #[test]
    fn only_an_unversioned_hidden_slot_can_retract_an_access_grant() {
        let mut g = game();
        let mut card = g.corp.deck.pop().unwrap();
        let handle = g.handle(&card);
        let site = g.servers[0].id.clone();
        card.installed = 1;
        card.runner_seen = true;
        g.servers[0].root.push(card);
        let image: Node = serde_json::from_value(json!({
            "schema": 2, "pieces": {(handle.clone()): {
                "owner":"corp", "zone":"installed", "server":site, "id":"pad_campaign",
                "installed":1, "faceup":false, "rezzed":false, "marks":{}, "counters":{}
            }}
        }))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let sites: Vec<_> = g
            .servers
            .iter()
            .map(|s| {
                json!({
                    "id": s.id, "root": [], "ice": []
                })
            })
            .collect();
        // During the access this card is visible in the prompt, while
        // the historical server slot has neither a face nor a memory.
        let mut board = json!({"servers": sites, "accessing":{"id":"pad_campaign"}});
        let slot = json!({"uid":handle});
        board["servers"][0]["root"] = json!([slot]);
        let pinned: Node = serde_json::from_value(json!({"cardPoolVersion":1})).unwrap();
        assert!(restore_hidden_slots(&mut g, &pinned, &pieces, &board).is_err());
        for contradiction in [
            json!({"uid":"another-installation"}),
            json!({"uid":handle,"id":"pad_campaign"}),
            json!({"uid":handle,"seenId":"pad_campaign"}),
        ] {
            board["servers"][0]["root"][0] = contradiction;
            assert!(restore_hidden_slots(&mut g, &image, &pieces, &board).is_err());
            assert!(g.servers[0].root[0].runner_seen);
        }
        board["servers"][0]["root"][0] = slot;
        restore_hidden_slots(&mut g, &image, &pieces, &board).unwrap();
        assert!(!g.servers[0].root[0].runner_seen);
    }

    #[test]
    fn old_scored_hosts_use_private_piles_even_without_rendered_children() {
        let mut g = game();
        let mut host = g.corp.deck.pop().unwrap();
        host.id = id("glenn_station").unwrap();
        host.faceup = true;
        let holder = host.uid;
        let agenda = g.handle(&host);
        g.corp.scored.push(host);
        g.corp.points = 2;
        let mut held = g.corp.hand.pop().unwrap();
        held.host = Some(holder);
        g.rotate(&mut held);
        let slot = g.handle(&held);
        g.hosted.push(held);
        let mut event = g.runner.deck.pop().unwrap();
        event.id = id("political_graffiti").unwrap();
        let condition = g.handle(&event);
        g.attach_condition(event, holder).unwrap();
        let image: Node = serde_json::from_value(json!({
            "schema":2, "pieces":{
                (agenda.clone()):{"owner":"corp","zone":"scored","id":"glenn_station",
                    "installed":-1,"faceup":true,"rezzed":false,"marks":{},"counters":{}},
                (slot.clone()):{"owner":"corp","zone":"hosted","id":"pad_campaign","host":agenda,
                    "installed":-1,"faceup":false,"rezzed":false,"marks":{},"counters":{}},
                (condition.clone()):{"owner":"runner","zone":"hosted","id":"political_graffiti","host":agenda,
                    "installed":-1,"faceup":true,"rezzed":false,"marks":{},"counters":{}}
            }
        })).unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let check = |g: &Game| {
            let inventory = Inventory {
                game: g,
                pieces: &pieces,
            };
            inventory.pile(&g.corp.scored, &[pieces.get(&agenda).unwrap()], "scored")?;
            inventory.other(Side::Runner, &[pieces.get(&condition).unwrap()])?;
            inventory.other(Side::Corp, &[pieces.get(&slot).unwrap()])
        };
        check(&g).unwrap();
        assert_eq!(g.corp.points, 1);
        g.hosted[0].host = Some(g.corp.identity.uid);
        assert_eq!(check(&g), Err("copy-host"));
    }

    #[test]
    fn a_stored_condition_print_cannot_resume_as_an_active_attachment() {
        let mut g = game();
        let mut host = g.runner.deck.pop().unwrap();
        host.id = id("detente").unwrap();
        host.faceup = true;
        let holder = host.uid;
        let owner = g.handle(&host);
        g.rig.push(host);
        let mut card = g.corp.deck.pop().unwrap();
        card.id = id("mca_informant").unwrap();
        card.host = Some(holder);
        card.faceup = true;
        let key = g.handle(&card);
        let image: Node = serde_json::from_value(json!({
            "schema":2, "pieces":{
                (owner.clone()):{"owner":"runner","zone":"installed","id":"detente",
                    "installed":1,"faceup":true,"rezzed":false,"marks":{},"counters":{}},
                (key.clone()):{"owner":"corp","zone":"hosted","id":"mca_informant","host":owner,
                    "installed":-1,"faceup":true,"rezzed":false,"marks":{"storedCard":1},"counters":{}}
            }
        })).unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let verify = |g: &Game| {
            Inventory {
                game: g,
                pieces: &pieces,
            }
            .other(Side::Corp, &[pieces.get(&key).unwrap()])
        };
        g.hosted.push(card);
        verify(&g).unwrap();
        let stored = g.hosted.pop().unwrap();
        g.attach_condition(stored, holder).unwrap();
        assert_eq!(verify(&g), Err("copy-storage"));
    }

    #[test]
    fn an_unrezzed_installation_cannot_silently_gain_or_lose_runner_knowledge() {
        let mut g = game();
        let mut card = g.corp.deck.pop().unwrap();
        let key = g.handle(&card);
        for known in [true, false] {
            let image: Node = serde_json::from_value(json!({
                "schema": 2, "pieces": {(key.clone()): {
                    "owner": "corp", "zone": "installed", "server": "remote1",
                    "id": "pad_campaign", "installed": 1, "faceup": false, "rezzed": false,
                    "marks": {"runnerSeen": u8::from(known)}, "counters": {}
                }}
            }))
            .unwrap();
            let pieces = Pieces::load(&image).unwrap();
            let saved = pieces.get(&key).unwrap();
            let inventory = Inventory {
                game: &g,
                pieces: &pieces,
            };
            card.installed = 1;
            card.runner_seen = known;
            inventory.copy(&card, saved, "installed").unwrap();
            card.runner_seen = !known;
            assert!(inventory.copy(&card, saved, "installed").is_err());
        }
    }

    #[test]
    fn a_print_only_search_binds_the_right_copy_before_rotating_stack_handles() {
        use trace7_rules::{Action, Phase, Side::Runner};

        let mut g = game();
        g.active = Runner;
        g.side = Runner;
        g.phase = Phase::Action;
        g.runner.clicks = 4;
        g.runner.hand[0].id = id("mutual_favor").unwrap();
        let source = g.runner.hand[0].uid;
        for (p, print) in g.runner.deck.iter_mut().zip([
            "cleaver",
            "sure_gamble",
            "unity",
            "cleaver",
            "mayfly",
            "corroder",
            "earthrise_hotel",
        ]) {
            p.id = id(print).unwrap();
        }
        let expected_copy = g.runner.deck[3].uid;
        let play = g
            .actions()
            .into_iter()
            .find(|a| matches!(a, Action::Play { uid, .. } if *uid == source))
            .unwrap();
        g.apply(play).unwrap();
        assert_eq!(g.random_index, 22);
        let first_handle = g.next_handle();
        let played = json!({
            "kind":"select", "actor":"runner",
            "source":{"id":"mutual_favor","uid":g.uid(source)},
            "targets":[{"id":"cleaver"}]
        });
        // Match.shuffle with seed "legacy-copy-check" and HMAC samples
        // 22..=26 after taking the second copy. Each remaining card gets
        // a new handle in shuffled order, then the grip addition gets one.
        let stack = [
            "earthrise_hotel",
            "cleaver",
            "sure_gamble",
            "corroder",
            "mayfly",
            "unity",
        ];
        let mut image = json!({"schema":2, "pieces":{}});
        let handles = stack
            .iter()
            .enumerate()
            .map(|(i, print)| {
                let key = g.public_handle(first_handle + i as u64);
                image["pieces"][&key] = json!({
                    "owner":"runner", "zone":"deck", "id":print, "installed":-1,
                    "faceup":false, "rezzed":false, "marks":{}, "counters":{}
                });
                key
            })
            .collect::<Vec<_>>();
        let image: Node = serde_json::from_value(image).unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let saved = handles
            .iter()
            .map(|key| pieces.get(key).unwrap())
            .collect::<Vec<_>>();
        let game = ManualMatch::interactive(g);
        let candidates = super::super::single::candidates(&game, &played);
        assert_eq!(candidates.len(), 2);
        let mut matches = Vec::new();
        for index in candidates {
            let mut next = game.clone();
            next.apply(Runner, next.revision(), index).unwrap();
            let game = next.trusted_game();
            assert_eq!(game.random_index, 27);
            let added = game.runner.hand.last().unwrap();
            assert_eq!(added.handle, first_handle + 6);
            let inventory = Inventory {
                game,
                pieces: &pieces,
            };
            if inventory.pile(&game.runner.deck, &saved, "deck").is_ok() {
                matches.push(added.uid);
            }
        }
        assert_eq!(matches, [expected_copy]);
    }

    #[test]
    fn the_legacy_other_list_preserves_copy_order_disposition_and_hidden_set_asides() {
        let mut g = game();
        let mut copies = g.runner.deck.drain(..4).collect::<Vec<_>>();
        let keys = copies.iter().map(|p| g.handle(p)).collect::<Vec<_>>();
        g.hosted.push(copies.pop().unwrap());
        g.runner.resolving.push(copies.pop().unwrap());
        g.runner.removed = copies;
        let row = |marks, hidden: bool| {
            json!({
                "owner": "runner", "zone": if hidden { "aside" } else { "other" },
                "id": "sure_gamble", "installed": -1, "faceup": !hidden, "rezzed": false,
                "marks": marks, "counters": {}
            })
        };
        let image: Node = serde_json::from_value(json!({
            "schema": 2, "pieces": {
                (keys[0].clone()): row(json!({"removed": 1}), false),
                (keys[1].clone()): row(json!({"removed": 1}), false),
                (keys[2].clone()): row(json!({"playing": 1}), false),
                (keys[3].clone()): row(json!({}), true)
            }
        }))
        .unwrap();
        let pieces = Pieces::load(&image).unwrap();
        let check = |g: &Game| {
            let inventory = Inventory {
                game: g,
                pieces: &pieces,
            };
            let saved = [0, 2, 3, 1].map(|i| pieces.get(&keys[i]).unwrap());
            inventory.other(Side::Runner, &saved)
        };
        check(&g).unwrap();
        g.runner.removed.swap(0, 1);
        assert_eq!(check(&g), Err("other-order"));
        g.runner.removed.swap(0, 1);
        std::mem::swap(&mut g.runner.resolving[0], &mut g.hosted[0]);
        assert_eq!(check(&g), Err("other-disposition"));
    }
}
