//! Open-list proposals from a single seat. The live match and its shuffle
//! state are deliberately absent. Each attempted draw has its own stream.
use std::{collections::BTreeMap, sync::Arc};
use trace7_ai::{List, Memory};
use trace7_rules::observation::OfferKind;
use trace7_rules::{
    Game, Kind, PrintId, Side,
    cards::Modifier,
    definition,
    observation::{
        Card, Observation, Offer, PublicPool,
        simulation::{self, Addresses, Deal},
    },
};

mod branch;
pub use branch::Branch;
#[cfg(test)]
pub(crate) mod tests;

#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    side: Side,
    pool: PublicPool,
    hand_size: usize,
    deck_size: i64,
    pub held: Vec<PrintId>,
    pub rd: Vec<Option<PrintId>>,
    pub roots: BTreeMap<String, PrintId>,
    pub hq_probability: Option<f64>,
    pub agenda_probability: BTreeMap<String, f64>,
    stack_stamp: (Side, u64, i64),
    pub stack: Vec<PrintId>,
}

impl Evidence {
    /// Both registrations must have been published for this evaluation.
    pub fn observe(v: &Observation, memory: &Memory, corp: &List) -> Self {
        let observed = memory.observed(v);
        Self {
            side: v.side,
            pool: v.pool.clone(),
            hand_size: rival(v).hand_size,
            deck_size: v.corp.deck,
            held: observed.known_hand().to_vec(),
            rd: observed.known_rd().to_vec(),
            roots: observed.known_roots().clone(),
            hq_probability: None,
            agenda_probability: v
                .servers
                .iter()
                .filter_map(|s| Some((s.id.clone(), observed.agenda_probability(v, s, corp)?)))
                .collect(),
            stack_stamp: (v.side, v.stack.cursor, v.runner.deck),
            stack: v.stack.top.clone(),
        }
    }

    pub fn valid(&self, v: &Observation) -> bool {
        self.side == v.side
            && self.pool == v.pool
            && self.hand_size == rival(v).hand_size
            && self.deck_size == v.corp.deck
            && self.stack_stamp == (v.side, v.stack.cursor, v.runner.deck)
            && self.stack.len() as i64 <= v.runner.deck
            && self.stack.starts_with(&v.stack.top)
            && self.rd.len() as i64 <= v.corp.deck
    }

    pub(crate) fn remembered_hand(&self, v: &Observation) -> Vec<PrintId> {
        let mut cards = Vec::new();
        for &id in &self.held {
            if !cards.contains(&id) && !rival(v).visible_hand.iter().any(|f| f.id == Some(id)) {
                cards.push(id);
            }
        }
        cards
    }
}

pub(crate) fn rival(v: &Observation) -> &trace7_rules::observation::Player {
    if v.side.is_corp() { &v.runner } else { &v.corp }
}

/// Only the executor opens these positions. The learner receives numerical
/// evidence or the acting seat's reprojected information, never this type.
#[derive(Debug, Clone, PartialEq)]
pub struct World {
    pub deal: Deal,
    pub seed: String,
    pub(crate) registered: Arc<[List; 2]>,
    evidence: Arc<Evidence>,
    pub(crate) clicks: i64,
}
impl World {
    pub fn registration(&self, side: Side) -> &List {
        &self.registered[side as usize]
    }
}

pub fn wait_for_run(v: &Observation, preferred: &Offer) -> bool {
    let attacking = preferred.kind == OfferKind::Run
        || !preferred.run_targets.is_empty()
        || preferred.kind == OfferKind::Play
            && preferred
                .id
                .is_some_and(|p| p.card().subtypes.iter().any(|s| s == "run"));
    v.side == Side::Runner && v.runner.clicks > 1 && !attacking
}

pub(crate) fn registration_index(index: u32, turn: u32, len: usize) -> usize {
    (Stream::new(index, turn).uniform() * len as f64) as usize
}

struct Stream(u32);
impl Stream {
    fn new(index: u32, turn: u32) -> Self {
        Self(index.wrapping_add(1).wrapping_mul(0x9e3779b9) ^ turn.wrapping_mul(0x85ebca6b))
    }
    fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        f64::from(self.0) / 4294967296.0
    }
    fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            let j = (self.uniform() * (i + 1) as f64) as usize;
            values.swap(i, j);
        }
    }
}

fn copies(list: &List, side: Side) -> Option<Vec<PrintId>> {
    let mut out = vec![];
    for (&id, &n) in list {
        if n == 0
            || n > u16::from(id.card().copies)
            || side != id.card().side
            || id.card().kind == Kind::Identity
        {
            return None;
        }
        out.extend(std::iter::repeat_n(id, usize::from(n)));
    }
    out.sort_unstable_by_key(|p| p.name());
    Some(out)
}

type Pool = [Vec<PrintId>; 2];
fn take(pool: &mut Vec<PrintId>, ok: impl Fn(PrintId) -> bool) -> Option<PrintId> {
    let i = pool.iter().position(|id| ok(*id))?;
    Some(pool.remove(i))
}
fn reserve(pool: &mut Pool, id: PrintId, owner: Side) -> Option<()> {
    take(&mut pool[owner as usize], |p| p == id).map(drop)
}
fn known(f: &Card, e: &Evidence) -> Option<Option<PrintId>> {
    let mut revealed = f.id;
    for id in [f.seen_id, e.roots.get(&f.uid).copied()]
        .into_iter()
        .flatten()
    {
        if !id.card().side.is_corp() || revealed.is_some_and(|p| p != id) {
            return None;
        }
        revealed = Some(id);
    }
    Some(revealed)
}
/// The registration follows the physical child, never the controlling
/// seat of its host. Only installed copies can host further attachments.
/// Reject incomplete observations before drawing any missing identities.
pub(crate) fn sleeve(slot: &simulation::Attachment<'_>, viewer: Side) -> Option<Side> {
    let child = slot.card;
    let side = child.hosted_side?;
    if (!slot.installed && (!child.hosted.is_empty() || !child.held.is_empty()))
        || child.uid.is_empty()
        || child.seen_id.is_some_and(|id| {
            !slot.installed
                || side != Side::Corp
                || viewer != Side::Runner
                || id.card().side != side
                || child.id.is_some()
        })
        || child.id.is_some_and(|id| id.card().side != side)
        || child.id.is_none()
            && (side == viewer
                || child.hosted_condition.is_some()
                || child.orientation != Some(trace7_rules::observation::Orientation::Facedown))
    {
        return None;
    }
    Some(side)
}

struct Remaining<'a> {
    pool: Pool,
    hidden: [Vec<simulation::Attachment<'a>>; 2],
}

fn remaining<'a>(v: &'a Observation, e: &Evidence, lists: [&List; 2]) -> Option<Remaining<'a>> {
    if v.side != v.active
        || v.continuation.is_none()
        || v.phase != "action"
        || v.offers.is_empty()
        || v.run.is_some()
        || v.mission.is_some()
        || v.heist
            .as_ref()
            .is_some_and(|h| h.job != trace7_heist::Job::Hq)
        || !e.valid(v)
    {
        return None;
    }
    let mut pool = [
        copies(lists[0], Side::Corp)?,
        copies(lists[1], Side::Runner)?,
    ];
    for (side, owner) in [(Side::Corp, &v.corp), (Side::Runner, &v.runner)] {
        if owner.identity?.card().side != side {
            return None;
        }
        let hand = if v.side == side {
            &v.hand
        } else {
            &owner.visible_hand
        };
        for p in hand {
            reserve(&mut pool, p.id?, side)?;
        }
        for p in owner.discard.iter().chain(&owner.other) {
            if let Some(id) = p.id {
                reserve(&mut pool, id, side)?;
            }
        }
        for p in &owner.scored {
            let id = p.id?;
            reserve(&mut pool, id, id.card().side)?;
        }
    }
    for p in &v.rig {
        if let Some(id) = p.id {
            reserve(&mut pool, id, Side::Runner)?;
        } else if v.side != Side::Corp
            || p.orientation != Some(trace7_rules::observation::Orientation::Facedown)
        {
            return None;
        }
    }
    let installed = || v.servers.iter().flat_map(|s| s.ice.iter().chain(&s.root));
    for p in installed() {
        if let Some(id) = known(p, e)? {
            reserve(&mut pool, id, Side::Corp)?;
        }
    }
    let mut hidden = [vec![], vec![]];
    for attachment in v.attachments() {
        let side = sleeve(&attachment, v.side)?;
        if let Some(id) = attachment.card.id.or(attachment.card.seen_id) {
            reserve(&mut pool, id, side)?;
        } else {
            hidden[side as usize].push(attachment);
        }
    }
    for p in e.remembered_hand(v) {
        reserve(&mut pool, p, v.side.other())?;
    }
    for &p in e.rd.iter().flatten() {
        reserve(&mut pool, p, Side::Corp)?;
    }
    for &p in &e.stack {
        reserve(&mut pool, p, Side::Runner)?;
    }
    // Give narrow storage rules first pick. An unrestricted identity
    // must not consume the only matching copy for a different host.
    for (slots, available) in hidden.iter_mut().zip(&pool) {
        if slots.len() > 1 {
            slots.sort_by_cached_key(|slot| {
                available.iter().filter(|&&id| slot.permits(id)).count()
            });
        }
    }
    Some(Remaining { pool, hidden })
}

fn site(
    s: &trace7_rules::observation::Server,
    pool: &mut Vec<PrintId>,
    e: &Evidence,
    rng: &mut Stream,
) -> Option<simulation::Site> {
    let mut ice = vec![];
    for f in &s.ice {
        let id = known(f, e)?.or_else(|| take(pool, |id| id.card().kind == Kind::Ice))?;
        if id.card().kind != Kind::Ice {
            return None;
        }
        ice.push(id);
    }
    let mut root = s
        .root
        .iter()
        .map(|f| known(f, e))
        .collect::<Option<Vec<_>>>()?;
    let mut occupied = matches!(s.id.as_str(), "rd" | "hq" | "archives");
    let region = |id: PrintId| id.card().subtypes.iter().any(|s| s == "region");
    let mut has_region = false;
    for &id in root.iter().flatten() {
        occupied |= id.card().kind != Kind::Upgrade;
        has_region |= region(id);
    }
    let mut hidden: Vec<_> = root
        .iter()
        .enumerate()
        .filter_map(|(i, p)| p.is_none().then_some(i))
        .collect();
    rng.shuffle(&mut hidden);
    let agenda = !hidden.is_empty() && rng.uniform() < *e.agenda_probability.get(&s.id)?;
    for i in hidden {
        let allowed = |id: PrintId| {
            let kind = id.card().kind;
            (kind == Kind::Upgrade || !occupied && matches!(kind, Kind::Asset | Kind::Agenda))
                && !(has_region && region(id))
                && !definition(id).is_some_and(|d| d.modifiers.contains(&Modifier::InstallFaceup))
        };
        let id = take(pool, |p| {
            allowed(p) && (p.card().kind == Kind::Agenda) == agenda
        })
        .or_else(|| take(pool, allowed))?;
        occupied |= id.card().kind != Kind::Upgrade;
        has_region |= region(id);
        root[i] = Some(id);
    }
    Some(simulation::Site {
        id: s.id.clone(),
        ice,
        root: root.into_iter().collect::<Option<_>>()?,
    })
}

/// An open registration reserves known hand cards before filling slots.
/// An inferred list already produces an exchangeable order unless the
/// hand was conditioned on a reveal or a prediction about HQ.
#[derive(Clone, Copy)]
pub(crate) enum Registration {
    Open,
    Inferred,
}

fn sample(
    v: &Observation,
    e: &Evidence,
    remaining: &Remaining<'_>,
    index: u32,
    registration: Registration,
) -> Option<Deal> {
    let mut pool = remaining.pool.clone();
    let mut rng = Stream::new(index, v.turn);
    // Keep the proposal stream paired with the list selection, even when
    // both lists are fixed and that selection has only one possible result.
    rng.uniform();
    rng.shuffle(&mut pool[0]);
    let servers = v
        .servers
        .iter()
        .map(|s| site(s, &mut pool[0], e, &mut rng))
        .collect::<Option<_>>()?;
    let mut hands = [vec![], vec![]];
    let mut discard = [vec![], vec![]];
    let mut removed = [vec![], vec![]];
    let mut held = BTreeMap::new();
    for (i, p) in [&v.corp, &v.runner].into_iter().enumerate() {
        if i == 1 {
            rng.shuffle(&mut pool[1]);
        }
        // Reserve constrained backs before filling anonymous hand and
        // discard slots. Each assignment uses only the shuffled surplus.
        for slot in &remaining.hidden[i] {
            let hypothesis = take(&mut pool[i], |id| slot.permits(id))?;
            if held.insert(slot.card.uid.clone(), hypothesis).is_some() {
                return None;
            }
        }
        if v.side as usize == i {
            hands[i] = v.hand.iter().map(|p| p.id).collect::<Option<_>>()?;
        } else {
            let mut hidden = e.remembered_hand(v);
            let n = p.hand_size.checked_sub(p.visible_hand.len())?;
            if hidden.len() > n {
                return None;
            }
            let agenda = e
                .hq_probability
                .filter(|_| i == 0 && n > hidden.len())
                .map(|p| rng.uniform() < p);
            let mix = matches!(registration, Registration::Open)
                || !hidden.is_empty()
                || agenda.is_some();
            let mut guaranteed = hidden.iter().any(|p| p.card().kind == Kind::Agenda);
            while hidden.len() < n {
                let id = agenda
                    .filter(|want| !*want || !guaranteed)
                    .and_then(|want| {
                        take(&mut pool[i], |id| (id.card().kind == Kind::Agenda) == want)
                    })
                    .or_else(|| pool[i].pop())?;
                guaranteed |= id.card().kind == Kind::Agenda;
                hidden.push(id);
            }
            if mix {
                rng.shuffle(&mut hidden);
            }
            hands[i] = p.visible_hand.iter().map(|p| p.id).collect::<Option<_>>()?;
            hands[i].extend(hidden);
        }
        let mut pile = |rows: &[Card]| {
            rows.iter()
                .map(|f| f.id.or_else(|| pool[i].pop()))
                .collect::<Option<Vec<_>>>()
        };
        discard[i] = pile(&p.discard)?;
        removed[i] = pile(&p.other)?;
    }
    for (i, &id) in e.rd.iter().enumerate() {
        if let Some(id) = id {
            if i > pool[0].len() {
                return None;
            }
            pool[0].insert(i, id);
        }
    }
    let rig = v
        .rig
        .iter()
        .map(|p| p.id.or_else(|| pool[1].pop()))
        .collect::<Option<Vec<_>>>()?;
    pool[1].splice(..0, e.stack.iter().copied());
    if pool[0].len() as i64 != v.corp.deck || pool[1].len() as i64 != v.runner.deck {
        return None;
    }
    let choices = v.unrevealed_centrals();
    let central =
        (!choices.is_empty()).then(|| choices[(rng.uniform() * choices.len() as f64) as usize]);
    Some(Deal {
        central,
        held,
        rig,
        servers,
        hands,
        decks: pool,
        discard,
        removed,
    })
}

/// Inconsistent proposals consume their attempted index, so sampling a
/// suffix returns the same worlds as slicing the corresponding attempts.
pub fn worlds(
    v: &Observation,
    lists: [&List; 2],
    e: &Evidence,
    count: u32,
    offset: u32,
) -> Result<Vec<World>, &'static str> {
    let end = offset
        .checked_add(count)
        .ok_or("Invalid simulation sample range")?;
    Ok(sample_indices(v, lists, e, Registration::Open, offset..end)
        .into_iter()
        .map(|(_, w)| w)
        .collect())
}

pub(crate) fn sample_indices(
    v: &Observation,
    lists: [&List; 2],
    e: &Evidence,
    registration: Registration,
    indices: impl IntoIterator<Item = u32>,
) -> Vec<(u32, World)> {
    let Some(inventory) = remaining(v, e, lists) else {
        return vec![];
    };
    let clicks = if v.side.is_corp() {
        v.corp.clicks
    } else {
        v.runner.clicks
    };
    let registered = Arc::new(lists.map(Clone::clone));
    let evidence = Arc::new(e.clone());
    indices
        .into_iter()
        .filter_map(|i| {
            Some((
                i,
                World {
                    deal: sample(v, e, &inventory, i, registration)?,
                    seed: format!("search/{}/{i}", v.turn),
                    registered: registered.clone(),
                    evidence: evidence.clone(),
                    clicks,
                },
            ))
        })
        .collect()
}
