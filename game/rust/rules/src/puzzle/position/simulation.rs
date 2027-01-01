//! Construct a fresh speculative action window. The caller supplies only
//! announced deck counts, one seat's observations and a hypothetical deal.
//! Use the same physical inventory and attachment checks as authored boards.
use super::*;
use crate::{
    Source,
    observation::{
        self as obs, Card, Observation,
        simulation::{self, Addresses, Deal},
    },
};

type Copies = BTreeMap<String, Source>;

fn counters(c: &obs::Counters) -> Option<Counters> {
    Some(Counters {
        advancement: Balance::estimate(c.advancement.try_into().ok()?),
        credit: Balance::estimate(c.credit.try_into().ok()?),
        agenda: Balance::estimate(c.agenda.try_into().ok()?),
        power: Balance::estimate(c.power.try_into().ok()?),
        virus: Balance::estimate(c.virus.try_into().ok()?),
        ..Default::default()
    })
}
fn slot(card: &Card, id: PrintId, serial: u32) -> Option<Slot> {
    if card
        .id
        .or(card.seen_id)
        .is_some_and(|visible| visible != id)
    {
        return None;
    }
    Some(Slot::Copy(Placement {
        id,
        rezzed: Some(card.rezzed),
        faceup: card
            .orientation
            .map(|o| o == obs::Orientation::Faceup && !card.rezzed),
        installed: card.installed_this_turn.then_some(serial),
        counters: Some(counters(&card.counters)?),
        marks: BTreeMap::new(),
        hosted: Vec::new(),
    }))
}

fn bind(copies: &mut Copies, card: &Card, piece: &Piece) -> Option<()> {
    if card.id.or(card.seen_id).is_some_and(|id| id != piece.id)
        || copies.insert(card.uid.clone(), piece.into()).is_some()
    {
        return None;
    }
    Some(())
}

fn install(copies: &mut Copies, visible: &[Card], placed: &mut [Piece]) -> Option<()> {
    // A physical row can also contain hosted installations. Only its
    // independent cards are paired by position. Match descendants below.
    let mut row = placed.iter_mut().filter(|p| p.host.is_none());
    for f in visible {
        let p = row.next()?;
        bind(copies, f, p)?;
        if let Some(orientation) = f.orientation {
            p.faceup = orientation == obs::Orientation::Faceup && !p.rezzed;
        }
        p.runner_seen = f.seen_id.is_some();
    }
    row.next().is_none().then_some(())
}

fn fill(
    copies: &mut Copies,
    pile: &mut Vec<Piece>,
    visible: &[Card],
    assignments: &[PrintId],
    up: bool,
) -> Option<Vec<Piece>> {
    if visible.len() != assignments.len() {
        return None;
    }
    visible
        .iter()
        .zip(assignments)
        .map(|(f, &id)| {
            let p = slot(f, id, 0)?
                .take(pile, up && !f.facedown_in_archives)
                .ok()?;
            bind(copies, f, &p)?;
            Some(p)
        })
        .collect()
}

impl obs::PublicPool {
    /// Build equivalent public scope without reconstructing either player's
    /// registration history. Mixed Reboot needs one edition plus the open
    /// pool. Which seat supplied that edition is private and immaterial.
    fn inventory(
        &self,
        seed: &str,
        [corp, runner]: [PrintId; 2],
        [corp_cards, runner_cards]: [Vec<PrintId>; 2],
    ) -> Option<Game> {
        let (formats, announced) = match self.format.as_deref() {
            None => (["open"; 2], false),
            Some(f) => match f.strip_prefix("mixed:") {
                Some(edition) => ([edition, "open"], false),
                None => ([f; 2], true),
            },
        };
        let decks = [
            Deck {
                identity: corp,
                format: formats[0].into(),
                copies: corp_cards,
            },
            Deck {
                identity: runner,
                format: formats[1].into(),
                copies: runner_cards,
            },
        ];
        let mut game = Game::inventory(seed, decks, 0).ok()?;
        game.pool_version = self.version;
        game.announced = announced;
        game.goal = self.base_goal;
        let scope = game.pool_scope().ok()?;
        (scope.format() == self.format.as_deref()).then_some(game)
    }
}

impl Deal {
    fn installation(&self, f: &Card, id: PrintId, serial: u32) -> Option<Slot> {
        let Slot::Copy(mut p) = slot(f, id, serial)? else {
            return None;
        };
        for child in f.hosted.iter().filter(|c| c.hosted_condition.is_none()) {
            let print = child
                .id
                .or(child.seen_id)
                .or_else(|| self.held.get(&child.uid).copied())?;
            if child.hosted_side != Some(print.card().side) {
                return None;
            }
            p.hosted.push(self.installation(child, print, serial)?);
        }
        Some(Slot::Copy(p))
    }

    /// The typed observation distinguishes cards in storage from active
    /// attachments. Both consume a physical copy but only the latter can
    /// contribute points, grant subroutines or otherwise modify their host.
    fn attach(
        &self,
        v: &Observation,
        g: &mut Game,
        pools: &mut [Vec<Piece>; 2],
        copies: &mut Copies,
    ) -> Option<()> {
        let mut assigned = 0;
        for a in v.attachments() {
            let f = a.card;
            let host = copies.get(a.host)?.uid;
            let id = if let Some(id) = f.id.or(f.seen_id) {
                id
            } else {
                assigned += 1;
                let id = *self.held.get(&f.uid)?;
                if !a.permits(id) {
                    return None;
                }
                id
            };
            if a.installed {
                // Layout already consumed this copy and verified the host.
                if copies.get(&f.uid)?.print != id {
                    return None;
                }
                continue;
            }
            if f.hosted_side != Some(id.card().side) || !f.held.is_empty() || !f.hosted.is_empty() {
                return None;
            }
            let piece = slot(f, id, g.serial)?
                .take(&mut pools[id.card().side as usize], false)
                .ok()?;
            bind(copies, f, &piece)?;
            if f.hosted_condition.is_some() {
                if !piece.faceup || f.id.is_none() {
                    return None;
                }
                g.register_prefix(piece.uid, piece.id);
                g.attach_condition(piece, host).ok()?;
            } else {
                g.place_stored(piece, host);
            }
        }
        (assigned == self.held.len()).then_some(())
    }

    /// Never borrow the real game or its private entropy. Even a visible
    /// installation acquires a new address in the resulting game.
    pub fn open(
        &self,
        v: &Observation,
        seed: &str,
        lists: [Vec<PrintId>; 2],
    ) -> Option<(Game, Addresses)> {
        if v.side != v.active
            || v.phase != "action"
            || v.run.is_some()
            || v.mission.is_some()
            || v.offers.is_empty()
            || self.servers.len() != v.servers.len()
            || self.rig.len() != v.rig.len()
        {
            return None;
        }
        let mut g = v
            .pool
            .inventory(seed, [v.corp.identity?, v.runner.identity?], lists)?;
        let choices = v.unrevealed_centrals();
        match self.central {
            Some(site) if choices.contains(&site) => g.secret_server = Some(site),
            None if choices.is_empty() => {}
            _ => return None,
        }
        g.turn = v.turn;
        g.serial = v
            .turn
            .checked_mul(2)?
            .checked_sub(u32::from(v.side == Side::Corp))?;
        if g.serial == 0 || g.serial > u32::MAX - 2 {
            return None;
        }
        if v.heist.is_some() {
            crate::heist::systems::open_headquarters(&mut g, v)?;
        }
        g.active = v.side;
        g.side = v.side;
        g.phase = Phase::Action;
        g.combined = v.window == Some("response");
        g.bad_pub = v.corp.bad_pub.try_into().ok()?;

        let mut pools = [
            std::mem::take(&mut g.corp.deck),
            std::mem::take(&mut g.runner.deck),
        ];
        let mut copies = Copies::new();
        for (i, (side, stats)) in [(Side::Corp, &v.corp), (Side::Runner, &v.runner)]
            .into_iter()
            .enumerate()
        {
            let player = g.player_mut(side);
            if stats.identity != Some(player.identity.id)
                || self.decks[i].len() != usize::try_from(stats.deck).ok()?
                || self.hands[i].len() != stats.hand_size
            {
                return None;
            }
            if stats.identity_handle.is_empty()
                || copies
                    .insert(stats.identity_handle.clone(), (&player.identity).into())
                    .is_some()
            {
                return None;
            }
            player.identity.face = stats.face;
            counters(&stats.identity_counters)?.apply(&mut player.identity);
            player.credits = stats.credits.try_into().ok()?;
            player.tags = stats.tags.try_into().ok()?;
            player.core = stats.core;
            player.clicks = stats.clicks.try_into().ok()?;
            if side == v.side {
                player.hand = fill(&mut copies, &mut pools[i], &v.hand, &self.hands[i], false)?;
            } else {
                let (known, unknown) = self.hands[i].split_at_checked(stats.visible_hand.len())?;
                player.hand = fill(
                    &mut copies,
                    &mut pools[i],
                    &stats.visible_hand,
                    known,
                    false,
                )?;
                for &id in unknown {
                    player
                        .hand
                        .push(Slot::Print(id).take(&mut pools[i], false).ok()?);
                }
            }
            for &id in &self.decks[i] {
                player
                    .deck
                    .push(Slot::Print(id).take(&mut pools[i], false).ok()?);
            }
            player.discard = fill(
                &mut copies,
                &mut pools[i],
                &stats.discard,
                &self.discard[i],
                true,
            )?;
            player.removed = fill(
                &mut copies,
                &mut pools[i],
                &stats.other,
                &self.removed[i],
                true,
            )?;
            for f in &stats.scored {
                let id = f.id?;
                let mut p = slot(f, id, 0)?
                    .take(&mut pools[id.card().side as usize], true)
                    .ok()?;
                bind(&mut copies, f, &p)?;
                p.score_value = f.score_value;
                player.points = player.points.checked_add(p.score_points(side)?)?;
                player.scored.push(p);
            }
        }
        let serial = g.serial;
        let rig = v
            .rig
            .iter()
            .zip(&self.rig)
            .map(|(f, &id)| self.installation(f, id, serial))
            .collect::<Option<_>>()?;
        let placed = |faces: &[Card], ids: &[PrintId]| {
            if faces.len() != ids.len() {
                return None;
            }
            faces
                .iter()
                .zip(ids)
                .map(|(f, &id)| self.installation(f, id, serial))
                .collect::<Option<_>>()
        };
        let sites = v
            .servers
            .iter()
            .zip(&self.servers)
            .map(|(s, dealt)| {
                if s.id != dealt.id {
                    return None;
                }
                Some(Site {
                    id: s.id.clone(),
                    ice: placed(&s.ice, &dealt.ice)?,
                    root: placed(&s.root, &dealt.root)?,
                })
            })
            .collect::<Option<_>>()?;
        let [corp, runner] = &mut pools;
        attachments::Layout::new(&mut g, corp, runner, serial.saturating_sub(2))
            .install(rig, sites)
            .ok()?;
        if g.servers.len() != v.servers.len() {
            return None;
        }
        for (s, placed) in v.servers.iter().zip(&mut g.servers) {
            if s.id != placed.id {
                return None;
            }
            if s.marked {
                g.runner_state.this_turn.mark = Some(s.id.clone());
            }
            install(&mut copies, &s.ice, &mut placed.ice)?;
            install(&mut copies, &s.root, &mut placed.root)?;
        }
        install(&mut copies, &v.rig, &mut g.rig)?;
        // Parent before child. A given host can have an installed child
        // in the physical rig or in a Corp row, regardless of its own side.
        for f in v.installed_cards().filter(|p| !p.hosted.is_empty()) {
            let host = copies.get(&f.uid)?.uid;
            let mut children = g
                .servers
                .iter_mut()
                .flat_map(|s| &mut s.root)
                .chain(&mut g.rig)
                .filter(|p| p.host == Some(host));
            for child in f.hosted.iter().filter(|p| p.hosted_condition.is_none()) {
                let piece = children.next()?;
                bind(&mut copies, child, piece)?;
                piece.runner_seen = child.seen_id.is_some();
            }
            if children.next().is_some() {
                return None;
            }
        }
        self.attach(v, &mut g, &mut pools, &mut copies)?;
        if pools.iter().any(|p| !p.is_empty()) {
            return None;
        }
        for f in v.installed_cards() {
            if let Some(ice) = &f.marked_ice {
                g.runner_state
                    .marked_ice
                    .push((copies.get(&f.uid)?.uid, Some(copies.get(ice)?.uid)));
            }
        }
        simulation::restore(&mut g, v, &copies)?;
        g.seed_stack(v).ok()?;
        g.refresh_runner_points().ok()?;
        let addresses = copies
            .into_iter()
            .map(|(id, p)| (id, g.public_handle(p.handle)))
            .collect();
        Some((g, addresses))
    }
}
