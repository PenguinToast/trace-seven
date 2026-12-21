//! Reduced, manual-priority policy tensors. See bench/rust/tensor.ts for the
//! independently derived acting-seat reference. No referee or target fields.
use crate::catalog::{Deck, Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
pub(crate) use crate::run::run_phase;

mod access;
pub(crate) mod focus;
mod history;
pub use history::RunHistory;

pub const ACTION: usize = 36;
pub(crate) const PROFILE: &str = "manual-compact-2";
pub(crate) const LIVE_PROFILE: &str = "manual-compact-3";
pub(crate) const SUB_PROFILE: &str = "manual-compact-4";
pub(crate) const TEXT_PROFILE: &str = "manual-compact-5";
pub(crate) const HISTORY_PROFILE: &str = "manual-compact-6";
pub(crate) const CORP_PROFILE: &str = "manual-compact-7";
pub(crate) const ACCESS_PROFILE: &str = "manual-compact-8";
pub(crate) const CURRENT_PROFILE: &str = "manual-compact-9";
pub const UNRESOLVED_CURRENT: &str = "Unsupported compact 9 prompt address";
pub(crate) const LEGACY_PROFILE: &str = "manual-compact-1";
const PHASES: &[&str] = &[
    "mulligan",
    "action",
    "choice",
    "access",
    "start-window",
    "response",
    "end-window",
    "initiation",
    "approach-ice",
    "encounter-ice",
    "movement",
    "inward",
    "approach-server",
    "success",
    "breach",
    "run-end",
];
const KINDS: &[&str] = &[
    "credit",
    "draw",
    "run",
    "play",
    "advance",
    "score",
    "rez",
    "ability",
    "runner-ability",
    "dynamic-ability",
    "expend",
    "continue",
    "end-turn",
    "jack-out",
    "purge",
    "trash-resource",
    "remove-tag",
    "keep",
    "mulligan",
    "choice",
    "select",
    "pass",
    "discard",
];
const PURPOSES: &[&str] = &[
    "optional",
    "accessLimit",
    "access",
    "markIce",
    "hostOnIce",
    "host",
    "install",
    "replace",
    "trash",
    "discard",
    "recover",
    "order",
    "run",
    "targetServer",
    "mode",
    "jackOut",
    "fireSub",
    "playOperation",
    "moveUpgrade",
    "advance",
    "removeAdvancement",
    "derez",
    "recycle",
    "returnToDeck",
    "draw",
    "forfeit",
    "psiBid",
    "preventDamage",
    "removeTags",
    "recoverAgenda",
    "purge",
];
fn index(table: &[&str], key: &str) -> i16 {
    table
        .iter()
        .position(|&p| p == key)
        .expect("supported tensor vocabulary") as i16
}
fn phase(key: &str) -> i16 {
    index(PHASES, key) + 1
}
type Face = [i16; 32];
type Choice = [i16; ACTION];

// A jack-out keeps the approached ice through run-end reactions, including
// decisions about an unrezzed host. Moving inward clears the reference.
pub(crate) fn current_ice(g: &Game) -> Option<crate::servers::Site> {
    let run = g.run.as_ref()?;
    if let Some(e) = run.projected_encounter() {
        return Some(e.site);
    }
    // Inward movement has already decremented position. A nested prompt can
    // still say "movement", but no physical ice is being approached yet.
    let instance = run.approached_ice?;
    if run.vacated || !matches!(run_phase(g, run), "approach-ice" | "movement" | "run-end") {
        return None;
    }
    // A redirect updates the destination immediately, but the approached
    // ice still has its modifiers until the paid window closes. Match the
    // installed copy, even when no ice protects the new destination.
    if run.redirected {
        return g.servers.iter().find_map(|server| {
            server
                .ice
                .iter()
                .position(|p| p.instance == instance)
                .map(|i| (server.id, true, i))
        });
    }
    let site = (run.server, true, run.position.checked_sub(1)?);
    (g.servers.get(site)?.instance == instance).then_some(site)
}

// Only the printed flags are immutable. Current ice can still gain
// subtypes, and a hidden face must not consult its private print.
static PRINTED_TYPES: std::sync::LazyLock<Vec<[i16; 3]>> = std::sync::LazyLock::new(|| {
    (1..=crate::catalog::count())
        .map(|id| {
            let mut flags = [0; 3];
            for t in &card(id as CardId).subtypes {
                match t.as_str() {
                    "barrier" => flags[0] = 1,
                    "code gate" => flags[1] = 1,
                    "sentry" => flags[2] = 1,
                    _ => {}
                }
            }
            flags
        })
        .collect()
});

fn face(id: Option<CardId>, zone: i16) -> Face {
    let mut row = [0; 32];
    row[1] = zone;
    row[4] = 1;
    row[6] = id.is_none() as i16;
    if let Some(id) = id {
        row[0] = id as i16;
        row[23..26].copy_from_slice(&PRINTED_TYPES[id as usize - 1]);
    }
    row
}

// Walk installed children depth first, whether the outermost host is in
// the rig or on a server. Inherit the ice coordinates and server link,
// but always point at the immediate host in the current projection.
fn rig_piece(g: &Game, slot: usize, host: i16, board: &mut Vec<Face>, addresses: &mut [i16]) {
    let p = &g.rig.pieces[slot];
    let mut row = face(Some(p.id), if host == 0 { 13 } else { 17 });
    if host != 0 {
        let parent = &board[host as usize - 1];
        row[2..4].copy_from_slice(&parent[2..4]);
        row[20] = host;
        row[21] = parent[21];
    }
    row[7] = p.advancement as i16;
    row[8] = p.credit;
    row[9] = p.power.unwrap_or(0) as i16;
    row[10] = p.virus.unwrap_or(0) as i16;
    board.push(row);
    let address = board.len() as i16;
    addresses[slot] = address;
    for child in g.rig.nested.children(slot) {
        rig_piece(g, child, address, board, addresses);
    }
    let mut held = |id: Option<CardId>, down: bool| {
        let mut child = face(id.filter(|_| !down || !g.side.is_corp()), 17);
        child[2..4].copy_from_slice(&row[2..4]);
        child[6] |= i16::from(down);
        child[20] = address;
        child[21] = row[21];
        board.push(child);
    };
    for j in 0..p.copies {
        held(Some(p.id), j < p.flipped);
    }
    for &id in g.rig.faceup_hosted(p) {
        held(Some(id), false);
    }
    for &id in g.rig.nested.held(slot) {
        held(Some(id), true);
    }
    if g.rig.nested.attaching == Some(slot) {
        held(g.rig.program_id(), false);
    }
}

pub fn registrations(lists: &[Deck; 2]) -> Vec<[i16; 32]> {
    let mut rows = Vec::new();
    for (i, d) in lists.iter().enumerate() {
        let mut copies = d.copies.clone();
        // Compact observations list both registrations in lexical order.
        // Supplemental print indices come after the original sorted prefix.
        #[cfg(feature = "catalog-probe")]
        copies.sort_unstable_by_key(|&id| card(id).id.as_str());
        #[cfg(not(feature = "catalog-probe"))]
        copies.sort_unstable();
        for same in copies.chunk_by(|a, b| a == b) {
            let mut r = [0; 32];
            r[0] = same[0] as i16;
            r[1] = i as i16 + 1;
            r[4] = same.len() as i16;
            rows.push(r);
        }
    }
    rows
}

#[derive(Default)]
pub struct Encoder {
    legacy_replay: bool,
    board: Vec<Face>,
    // Half-open span of rig and server rows in this projection. Every
    // address still counts the registrations and both players' piles.
    installed: std::ops::Range<usize>,
    facts: Vec<Face>,
    rig_rows: Vec<i16>,
    servers: Vec<(&'static str, i16)>,
    pub choices: Vec<Choice>,
}
impl Encoder {
    pub(crate) fn for_replay(profile: &str) -> Self {
        Self {
            legacy_replay: profile == LEGACY_PROFILE,
            ..Self::default()
        }
    }
    fn site(&self, key: &str) -> (i16, i16) {
        if key == "new" {
            return (-1, 0);
        }
        self.servers
            .iter()
            .enumerate()
            .find_map(|(i, &(id, row))| (key == id).then_some((i as i16 + 1, row)))
            .unwrap_or_default()
    }
    /// Upgrade just the current packed row. The selected live action must
    /// also become the next observation's previous action for this seat.
    pub fn enrich(
        &mut self,
        game: &Game,
        menu: &[Action],
        words: &mut [i16],
    ) -> Result<(), &'static str> {
        if self.legacy_replay || self.choices.len() != menu.len() {
            return Err("Incompatible live action rows");
        }
        crate::live::enrich(game, menu, words)?;
        self.remember(menu, words)
    }

    pub fn with_subroutines(
        &mut self,
        game: &Game,
        menu: &[Action],
        words: &mut Vec<i16>,
        captions: bool,
    ) -> Result<(), &'static str> {
        if self.legacy_replay || self.choices.len() != menu.len() {
            return Err("Incompatible live action rows");
        }
        crate::live::append_subroutines(
            game,
            menu,
            words,
            &mut self.facts,
            Some(self.installed.clone()),
        )?;
        if captions {
            crate::captions::captions(game, menu, words)?;
        }
        self.remember(menu, words)
    }

    pub fn observe_history(
        &self,
        history: &mut RunHistory,
        g: &Game,
        words: &mut [i16],
    ) -> Result<(), &'static str> {
        history.observe_rows(g, words, Some(self.installed.clone()))
    }

    pub fn corp_text(
        &mut self,
        g: &Game,
        menu: &[Action],
        words: &mut [i16],
    ) -> Result<(), &'static str> {
        if crate::captions::corp::apply(g, menu, words) {
            self.remember(menu, words)?;
        }
        Ok(())
    }

    fn remember(&mut self, menu: &[Action], words: &[i16]) -> Result<(), &'static str> {
        let start = 52 + 32 * words[0] as usize;
        self.choices
            .as_flattened_mut()
            .copy_from_slice(&words[start..start + ACTION * menu.len()]);
        Ok(())
    }

    pub fn encode(
        &mut self,
        g: &Game,
        deck: &[Face],
        menu: &[Action],
        previous: Option<Choice>,
        dst: &mut Vec<i16>,
    ) {
        let mut state = [0; 48];
        state[..5].copy_from_slice(&[
            g.side as i16,
            g.active as i16,
            g.turn as i16,
            phase(g.phase.name()),
            g.phase.window().map_or(0, phase),
        ]);
        let mut hand = 0;
        let mut identity = [0; 2];
        let mut discard = 0;
        let mut heap = 0;
        let mut score_row = [0; 2];
        let mut other = 0;
        let mut corp_other = 0;
        self.servers.clear();
        self.choices.clear();
        let board = &mut self.board;
        board.clear();
        board.extend_from_slice(deck);
        for s in [Side::Corp, Side::Runner] {
            let i = s as usize;
            let j = s as i16;
            let offset = 5 + 8 * i;
            state[offset..offset + 7].copy_from_slice(&[
                g.credits[i],
                g.clicks[i] as i16,
                g.points[i],
                i16::from(g.goal(s)) - g.points[i],
                g.piles(s).deck.len() as i16,
                g.hand(s).len() as i16,
                g.hand_size(s),
            ]);
            identity[i] = board.len() as i16 + 1;
            let mut identity_face = face(Some(g.identities[i]), 3 + j);
            if s.is_corp() {
                identity_face[9] = i16::from(
                    if card(g.identities[i]).id == "au_co_the_gold_standard_in_clones" {
                        g.servers.clone_power
                    } else {
                        g.identity.power
                    },
                );
            }
            board.push(identity_face);
            if g.side == s {
                hand = board.len() as i16 + 1
            }
            board.extend(g.visible_hand(s).map(|id| face(id, 5 + j)));
            if i == 0 {
                discard = board.len() as i16 + 1
            } else {
                heap = board.len() as i16 + 1
            }
            for (k, id) in g.visible_discard(s).enumerate() {
                let mut row = face(id, 7 + j);
                if s.is_corp() {
                    row[6] = (!g.archives_public[k]) as i16;
                    // As on a facedown remote, counters are public but the
                    // print still comes exclusively from visible_discard.
                    row[7] = i16::from(g.reactions.archive_advancement(k));
                }
                board.push(row);
            }
            score_row[i] = board.len() as i16 + 1;
            board.extend(g.scored[i].iter().map(|&id| face(Some(id), 9 + j)));
            if i == 1 {
                other = board.len() as i16 + 1
            } else {
                corp_other = board.len() as i16 + 1
            }
            for (position, id) in crate::run::projected_other(g, s, g.side.is_corp()).enumerate() {
                let mut row = face(Some(id), 11 + j);
                // Gachapon can reveal or remove another copy of the event.
                // Only the copy at its original play-area slot is resolving.
                if s == Side::Runner
                    && g.resolving == Some(id)
                    && position == crate::run::event_slot(g)
                {
                    match card(id).id.as_str() {
                        "overclock" | "concerto" | "aircheck" | "trick_shot" => {
                            row[8] = g.run.as_ref().map_or(g.effect.credits, |r| {
                                r.expired_event_credits.unwrap_or_else(|| r.event_balance())
                            });
                        }
                        "raindrops_cut_stone" | "spree" => row[9] = i16::from(g.effect.power),
                        "bahia_bands" => row[8] = g.effect.credits,
                        _ => {}
                    }
                }
                board.push(row);
            }
        }
        state[12] = i16::from(g.bad_pub);
        state[20] = g.tags as i16;
        state[21] = g.rig.memory() as i16;
        state[22] = g.rig.max_memory() as i16;
        self.installed.start = board.len();
        self.rig_rows.clear();
        self.rig_rows.resize(g.rig.pieces.len(), 0);
        let mut hosted = g.rig.pending_host().is_some();
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if p.host.is_some() {
                hosted = true;
                continue;
            }
            if g.rig.nested.parent(i).is_some() {
                continue;
            }
            rig_piece(g, i, 0, board, &mut self.rig_rows);
        }
        for (i, s) in g.servers.iter().enumerate() {
            let site = i as i16 + 1;
            let slot = board.len();
            self.servers.push((s.id, slot as i16 + 1));
            let mut summary = [0; 32];
            summary[..6].copy_from_slice(&[
                0,
                14,
                site,
                0,
                s.root.len() as i16,
                s.ice.len() as i16,
            ]);
            summary[9] = (g.identity.mark == Some(s.id)) as i16;
            summary[10 + i.min(3)] = 1;
            if g.run
                .as_ref()
                .is_some_and(|r| !r.outside_run && r.server == s.id)
            {
                summary[14] = 1;
                state[25] = site
            }
            board.push([0; 32]);
            for (zone, pieces) in [(15, &s.ice), (16, &s.root)] {
                for (k, p) in pieces.iter().enumerate() {
                    let exposed = p.rezzed || p.faceup();
                    let public = exposed || g.side.is_corp();
                    let known = (public || p.seen).then_some(p.id);
                    let mut row = face(known, zone);
                    row[2] = site;
                    row[3] = k as i16 + 1;
                    row[5] = p.rezzed as i16;
                    row[6] = (!exposed) as i16;
                    row[7] = p.advancement as i16;
                    row[8] = p.credit as i16;
                    row[9] = p.power as i16;
                    row[10] = p.extra.virus.unwrap_or(0) as i16;
                    row[21] = slot as i16 + 1;
                    if p.rezzed
                        && p.extra.lycian_types != 0
                        && current_ice(g) == Some((s.id, true, k))
                    {
                        for i in 0..3 {
                            row[23 + i] |= ((p.extra.lycian_types >> i) & 1) as i16;
                        }
                    }
                    if zone == 15
                        && public
                        && let Some(e) = g.run.as_ref().and_then(|r| r.projected_encounter())
                        && e.site == (s.id, true, k)
                    {
                        for i in 0..3 {
                            row[23 + i] |= ((e.gained_types >> i) & 1) as i16;
                        }
                    }
                    board.push(row);
                    if zone == 15 {
                        if hosted {
                            let host = (s.id, true, k);
                            let parent = board.len() as i16;
                            for (j, program) in g
                                .rig
                                .pieces
                                .iter()
                                .enumerate()
                                .filter(|(_, p)| p.host == Some(host))
                            {
                                if public
                                    && card(program.id).id == "chromatophores"
                                    && current_ice(g) == Some(host)
                                {
                                    board[parent as usize - 1][23..26].fill(1);
                                }
                                rig_piece(g, j, parent, board, &mut self.rig_rows);
                            }
                            if let Some((id, source)) = g.rig.pending_host()
                                && source == host
                            {
                                let mut child = face(Some(id), 17);
                                child[2] = site;
                                child[3] = row[3];
                                child[20] = parent;
                                child[21] = row[21];
                                board.push(child);
                            }
                        }
                        summary[8] += row[5];
                        continue;
                    }
                    summary[6] += (!public) as i16;
                    summary[7] = summary[7].max(row[7]);
                    if let Some(id) = known {
                        let c = card(id);
                        summary[22] += (c.kind == Kind::Agenda) as i16;
                        summary[23] += c.points.unwrap_or(0) as i16;
                        summary[24] += (c.kind == Kind::Asset) as i16;
                        summary[25] += c.trash.unwrap_or(0) as i16;
                        summary[26] += c.subtypes.iter().any(|s| s == "ambush") as i16;
                    }
                }
            }
            board[slot] = summary;
        }
        self.installed.end = board.len();
        state[23] = self.servers.len() as i16;
        let mut access = 0;
        if let Some(r) = &g.run {
            if !r.outside_run {
                state[24] = phase(run_phase(g, r));
                state[26] = r.position as i16;
                state[27] = r.credits;
            }
            let shown = if (g.phase == Phase::Agenda
                || (g.phase == Phase::Replace
                    && (g.servers.barrier_source.is_some()
                        || crate::corp::agendas::research::ice_discount(g))
                    && g.servers.agenda_id().is_some()))
                && !r.deck_access(g)
            {
                g.servers.agenda_id()
            } else if g.phase == Phase::AccessChoice
                || crate::reactions::suspended_access(g)
                || (g.phase == Phase::Replace && r.vaporframe.is_some())
                || (g.phase == Phase::Damage
                    && (run_phase(g, r) == "breach" || r.other_root.is_some()))
                || g.identity.access_reality
                || r.access_encounter.is_some()
                || r.stolen_focus.is_some()
                || g.phase == Phase::Funding
                || (g.side == Side::Runner && g.phase == Phase::Access)
            {
                r.visible_access(g)
            } else {
                None
            };
            if let Some(id) = shown {
                state[38] = r.index as i16;
                state[39] = r.total as i16;
                let mut row = [0; 32];
                row[0] = id as i16;
                row[1] = 18;
                row[4] = 1;
                row[15] = 1;
                board.push(row);
                access = board.len() as i16;
            }
        }
        if let Some(a) = previous {
            let mut row = [0; 32];
            row[0] = a[0];
            row[1] = 22;
            for (i, j) in [1, 24, 25, 4, 5, 6, 11, 12, 13, 14, 15, 16, 22, 23]
                .into_iter()
                .enumerate()
            {
                row[3 + i] = a[j];
            }
            if !self.legacy_replay {
                row[17] = a[21];
            }
            board.push(row);
        }
        for a in menu {
            let mut row = [0; ACTION];
            let purpose = if g.phase == Phase::Discard {
                Some("discard")
            } else {
                a.purpose.or(a
                    .archives
                    .filter(|_| g.phase == Phase::SelectAccess)
                    .map(|_| "access"))
            };
            row[1] = if let Some(k) = a.access {
                112 + index(&["steal", "trash", "leave", "ability"], k)
            } else if let Some(k) = purpose {
                index(PURPOSES, k) + if a.kind == "select" { 72 } else { 32 }
            } else {
                index(KINDS, a.kind) + 1
            };
            let source = if a.name_only {
                0
            } else if a.access.is_some() && access > 0 {
                access
            } else if let Some(i) = a.hand {
                hand + i as i16
            } else if let Some(i) = a.rig {
                self.rig_rows[i] + a.rig_hosted.map_or(0, |j| 1 + j as i16)
            } else if let Some(i) = a.other {
                other + i as i16
            } else if let Some(i) = a.corp_other {
                corp_other + i as i16
            } else if let Some(i) = a.archives {
                discard + i as i16
            } else if let Some(i) = a.heap {
                heap + i as i16
            } else if let Some(i) = a.corp_score {
                score_row[0] + i as i16
            } else if let Some(i) = a.runner_score {
                score_row[1] + i as i16
            } else if let Some(i) = g.identities.iter().position(|&id| Some(id) == a.id) {
                identity[i]
            } else if let Some((server, ice, i)) = a.site {
                let (site, slot) = self.site(server);
                if hosted {
                    let zone = if ice { 15 } else { 16 };
                    self.board
                        .iter()
                        .position(|r| r[1] == zone && r[2] == site && r[3] == i as i16 + 1)
                        .map_or(0, |i| i as i16 + 1)
                } else {
                    slot + 1
                        + i as i16
                        + if ice {
                            0
                        } else {
                            self.board[slot as usize - 1][5]
                        }
                }
            } else {
                0
            };
            row[0] = if source == access && access > 0 {
                self.board[access as usize - 1][0]
            } else if let Some(id) = a.id {
                id as i16
            } else if source > 0 {
                self.board[source as usize - 1][0]
            } else {
                0
            };
            row[2] = source;
            // Brân fixes the destination. Ansel and Drafter first select a
            // card, then offer destinations independently of the attacked site.
            let destination = a.server.or(a.fixed_server).or(a.mode);
            if let Some(s) = destination {
                (row[4], row[3]) = self.site(s);
            }
            // The engine reports installCost separately from creditCost.
            // The compact adapter drops that install preview.
            row[5] = a
                .credit_cost
                .filter(|_| purpose != Some("install"))
                .unwrap_or_else(|| {
                    if a.kind == "play" && a.id.is_some_and(|id| card(id).id == "ip_enforcement") {
                        -1
                    } else {
                        0
                    }
                });
            row[6] = a.click_cost.unwrap_or(0) as i16;
            row[8] = a.break_count.unwrap_or(0) as i16;
            row[9] = a.boost_credits.unwrap_or(0);
            row[12] = a.sub_index.map_or(0, |i| i as i16 + 1);
            row[13] = a.ability_index.map_or(0, |i| i as i16 + 1);
            row[14] = a.contribution.unwrap_or(0);
            row[15] = a.answer.map_or(0, |yes| if yes { 1 } else { -1 });
            row[16] = matches!(a.mode, Some("decline" | "done")) as i16;
            row[20] = (a.dynamic == Some("pump")) as i16;
            let code = a
                .mode
                .or(a.ability_mode)
                .or(a.trigger)
                .unwrap_or("")
                .bytes()
                .fold(0u32, |n, k| n.wrapping_mul(31).wrapping_add(k as u32));
            row[22] = (code & 63) as i16 - 32;
            row[23] = ((code >> 6) & 63) as i16 - 32;
            let target = if row[3] != 0 { row[3] } else { source };
            if target > 0 {
                row[24..26].copy_from_slice(&self.board[target as usize - 1][2..4])
            }
            // Keep public modes and yes/no answers. Distinguish otherwise
            // identical choice rows by their order in that group. No private
            // handle, internal choice value or stack position enters the row.
            if !self.legacy_replay && a.kind == "choice" {
                for (i, prior) in self.choices.iter_mut().enumerate().rev() {
                    if menu[i].kind == "choice"
                        && prior[..21] == row[..21]
                        && prior[22..] == row[22..]
                    {
                        prior[21] = prior[21].max(1);
                        row[21] = prior[21] + 1;
                        break;
                    }
                }
            }
            self.choices.push(row);
        }
        let n = self.board.len();
        dst.extend([n as i16, menu.len() as i16, -1, 0]);
        dst.extend(state);
        dst.extend_from_slice(self.board.as_flattened());
        dst.extend_from_slice(self.choices.as_flattened());
        dst.resize(dst.len() + n, -1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn pick(g: &mut Game, accepts: impl Fn(&Action) -> bool) {
        let mut menu = vec![];
        g.actions(&mut menu);
        let a = menu
            .iter()
            .find(|a| accepts(a))
            .unwrap_or_else(|| panic!("No matching {:?} action among {menu:?}", g.phase));
        g.apply(*a).unwrap();
    }

    fn pass(g: &mut Game, n: usize) {
        for _ in 0..n {
            pick(g, |a| a.kind == "continue");
        }
    }

    #[test]
    fn muse_alternatives_are_distinct_and_remembered_only_in_current_profile() {
        let mut g = test_game(Side::Runner, &["muse", "propeller"], 4, 15);
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        let mut menu = vec![];
        g.actions(&mut menu);
        assert_eq!(menu.len(), 3);
        let mut old = Encoder::for_replay(LEGACY_PROFILE);
        old.encode(&g, &[], &menu, None, &mut vec![]);
        assert!(old.choices.iter().all(|a| *a == old.choices[0]));
        let mut now = Encoder::default();
        now.encode(&g, &[], &menu, None, &mut vec![]);
        assert_eq!(
            now.choices.iter().map(|a| a[21]).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        let selected = now.choices[2];
        let wire = now.choices.clone();
        g.deal.runner.deck.reverse();
        now.encode(&g, &[], &menu, None, &mut vec![]);
        assert_eq!(now.choices, wire);
        g.apply(menu[2]).unwrap();
        g.actions(&mut menu);
        now.encode(&g, &[], &menu, Some(selected), &mut vec![]);
        let prior = now.board.iter().find(|p| p[1] == 22).unwrap();
        assert_eq!(prior[17], 3);
    }

    // These rule fixtures exercise printed cards outside the training gate.
    // Omit the constant deck prefix so pointers count from the first identity.
    fn encode(g: &Game) -> (Vec<Face>, Vec<i16>) {
        let mut menu = vec![];
        g.actions(&mut menu);
        assert!(!menu.is_empty());
        let mut encoder = Encoder::default();
        let mut packed = vec![];
        encoder.encode(g, &[], &menu, None, &mut packed);
        (encoder.board, packed)
    }

    // Apply history to the actual v5 packed row and check that only the
    // specified Runner features differ. No new rows or shifted pointers.
    fn history(g: &Game, memory: &mut RunHistory) -> ([i16; 4], Vec<Face>) {
        let mut menu = Vec::new();
        g.actions(&mut menu);
        let mut encoder = Encoder::default();
        let mut words = Vec::new();
        encoder.encode(g, &[], &menu, None, &mut words);
        encoder
            .with_subroutines(g, &menu, &mut words, true)
            .unwrap();
        let before = words.clone();
        memory.observe(g, &mut words).unwrap();
        let flags = words[32..36].try_into().unwrap();
        let end = 52 + words[0] as usize * 32;
        let rows = words[52..end].as_chunks::<32>().0.to_vec();
        if g.side == Side::Runner {
            words[32..36].fill(0);
            for row in words[52..end].chunks_exact_mut(32) {
                match row[1] {
                    14 => row[16..18].fill(0),
                    16 => row[17] = 0,
                    _ => {}
                }
            }
        }
        assert_eq!(before, words);
        (flags, rows)
    }

    #[test]
    fn history_counts_observed_changes_not_passes_or_unseen_success() {
        let mut g = test_game(Side::Runner, &[], 4, 8);
        g.deal.corp.deck[0] = id("hedge_fund").unwrap();
        let mut memory = RunHistory::default();
        let rd = |g: &Game, memory: &mut RunHistory| {
            let (flags, rows) = history(g, memory);
            let server = rows.iter().find(|r| r[1] == 14 && r[11] == 1).unwrap();
            (flags, [server[16], server[17]])
        };
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        assert_eq!(rd(&g, &mut memory), ([0; 4], [1, 0]));
        // A redirect visible only on a Corp prompt cannot affect the Runner.
        let mut redirected = g.clone();
        redirected.run.as_mut().unwrap().server = "hq";
        redirected.side = Side::Corp;
        history(&redirected, &mut memory);
        assert_eq!(rd(&g, &mut memory), ([0; 4], [1, 0]));
        redirected.side = Side::Runner;
        history(&redirected, &mut memory);
        assert_eq!(rd(&g, &mut memory), ([0; 4], [2, 0]));
        pass(&mut g, 7);
        assert_eq!(rd(&g, &mut memory), ([1, 0, 1, 0], [2, 1]));
        pick(&mut g, |a| a.access == Some("leave"));
        pass(&mut g, 2);
        // A public success flag alone cannot supply a skipped observation.
        assert_eq!(rd(&g, &mut RunHistory::default()), ([1, 0, 1, 0], [0, 0]));
        assert_eq!(rd(&g, &mut memory), ([1, 0, 1, 0], [2, 1]));
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        assert_eq!(rd(&g, &mut memory), ([1, 0, 1, 0], [3, 1]));
        g.turn += 1;
        g.success = false; // The previous central mask may still be set.
        assert_eq!(rd(&g, &mut memory), ([0; 4], [1, 0]));
    }

    #[test]
    fn structured_runs_follow_public_starts_and_success_even_between_observations() {
        let mut g = test_game(Side::Runner, &["maintenance_access"], 4, 8);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.track_public_runs();
        let mut memory = RunHistory::default();
        let totals = |g: &Game, memory: &mut RunHistory| {
            history(g, memory)
                .1
                .into_iter()
                .filter(|r| r[1] == 14)
                .map(|r| [r[16], r[17]])
                .collect::<Vec<_>>()
        };
        // Maintenance Access starts at Archives and approaches HQ instead.
        // Consume all intervening passes without encoding a single frame.
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pass(&mut g, 7);
        assert_eq!(totals(&g, &mut memory), [[0, 1], [0, 0], [1, 0]]);
        pick(&mut g, |a| a.access == Some("leave"));
        pass(&mut g, 2);
        for starts in 1..=2 {
            pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            pass(&mut g, 7);
            assert_eq!(totals(&g, &mut memory), [[starts, 1], [0, 0], [1, 0]]);
            pick(&mut g, |a| a.access == Some("leave"));
            pass(&mut g, 2);
        }
        pick(&mut g, |a| a.kind == "end-turn");
        pass(&mut g, 1);
        // Even before the next turn, the Corp cannot see this Runner feature.
        assert_eq!(g.side, Side::Corp);
        assert_eq!(totals(&g, &mut memory), [[0, 0]; 3]);
        pass(&mut g, 2);
        assert_eq!((g.active, g.side), (Side::Corp, Side::Runner));
        assert_eq!(totals(&g, &mut memory), [[0, 0]; 3]);
    }

    #[test]
    fn structured_runs_do_not_count_flagship_access_as_success() {
        let mut g = test_game(Side::Corp, &["flagship"], 1, 8);
        g.track_public_runs();
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "end-turn");
        pass(&mut g, 6);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 7);
        let hq = |g: &Game| {
            let (_, rows) = history(g, &mut RunHistory::default());
            let row = rows.iter().find(|r| r[1] == 14 && r[10] == 1).unwrap();
            [row[16], row[17]]
        };
        assert_eq!(hq(&g), [1, 0]);
        // The pre-existing observation heuristic remains unchanged.
        g.structured_runs = None;
        assert_eq!(hq(&g), [1, 1]);
    }

    #[test]
    fn history_dates_roots_by_observation_not_private_serial_or_hidden_print() {
        let mut g = test_game(Side::Corp, &["regolith_mining_license"], 1, 8);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "end-turn");
        pass(&mut g, 6);
        assert_eq!((g.phase, g.side), (Phase::Action, Side::Runner));
        let mut memory = RunHistory::default();
        let root = |g: &Game, history_state: &mut RunHistory| {
            history(g, history_state)
                .1
                .into_iter()
                .find(|r| r[1] == 16)
                .unwrap()
        };
        let first = root(&g, &mut memory);
        assert_eq!((first[0], first[17]), (0, 0));
        g.turn += 2;
        let mut changed = g.clone();
        let slot = &mut changed.servers.sites[3].root[0];
        slot.id = id("urtica_cipher").unwrap();
        slot.serial += 8;
        assert_eq!(root(&g, &mut memory)[17], 2);
        assert_eq!(history(&g, &mut memory), history(&changed, &mut memory));
        // A replacement at this address is new, even with the same print.
        changed.servers.sites[3].root[0].instance += 1;
        changed.phase = Phase::Response;
        assert_eq!(root(&changed, &mut memory)[17], 0);
        assert_eq!(root(&g, &mut memory)[17], 2);
        changed.phase = Phase::Action;
        assert_eq!(root(&changed, &mut memory)[17], 0);
        assert_eq!(root(&g, &mut memory)[17], 0);
    }

    #[test]
    fn hype_advances_the_replaced_copy_in_archives_until_that_copy_moves() {
        let mut g = test_game(Side::Corp, &["off_the_books", "hype_machine"], 4, 12);
        let agenda = id("off_the_books").unwrap();
        let hype = id("hype_machine").unwrap();
        let asset = id("hostile_architecture").unwrap();
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.deal.corp.deck[0] = asset;
        g.archive(agenda, false);
        pick(&mut g, |a| a.id == Some(agenda) && a.server == Some("new"));
        // Earlier advancement is cleared on trash. Only the new counter
        // placed after the replacement resolves belongs in Archives.
        g.servers.sites[3].root[0].advancement = 2;
        g.phase = Phase::Action;
        pick(&mut g, |a| {
            a.id == Some(hype) && a.server == Some("remote1")
        });
        pick(&mut g, |a| a.mode == Some("decline"));
        pick(&mut g, |a| a.kind == "rez");
        pick(&mut g, |a| a.kind == "ability" && a.id == Some(hype));
        pick(&mut g, |a| a.purpose == Some("advance"));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.id == Some(asset));
        pick(&mut g, |a| a.server == Some("remote1"));
        assert_eq!(g.servers.sites[3].root[0].advancement, 0);
        assert_eq!(g.discard[0], [agenda, hype, agenda]);
        let rows = |game: &Game| {
            encode(game)
                .0
                .into_iter()
                .filter(|f| f[1] == 7)
                .map(|f| (f[0], f[7]))
                .collect::<Vec<_>>()
        };
        let printed = agenda as i16;
        assert_eq!(rows(&g), [(printed, 0), (hype as i16, 0), (printed, 1)]);
        g.side = Side::Runner;
        assert_eq!(rows(&g), [(0, 0), (hype as i16, 0), (0, 1)]);
        g.archives_public.fill(true);
        // Recover the identical neighbor first. The counter follows the
        // other copy as it shifts, then expires when that copy also leaves.
        g.side = Side::Corp;
        g.phase = Phase::Action;
        let hospitality = id("corporate_hospitality").unwrap();
        g.deal.corp.hand.push(hospitality);
        pick(&mut g, |a| a.id == Some(hospitality));
        pick(&mut g, |a| a.archives == Some(0));
        assert_eq!(
            rows(&g),
            [(hype as i16, 0), (printed, 1), (hospitality as i16, 0)]
        );
        g.discard[0].remove(1);
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), 1);
        g.archive(agenda, true);
        assert_eq!(
            rows(&g),
            [(hype as i16, 0), (hospitality as i16, 0), (printed, 0)]
        );
    }

    #[test]
    fn program_payment_keeps_the_incoming_card_ahead_of_later_removals() {
        let mut g = test_game(Side::Runner, &["nanuq", "jailbreak", "conduit"], 4, 15);
        g.identities[1] = id("arissana_rocha_nahu_street_artist").unwrap();
        g.bad_pub = 1;
        let [prior, event, incoming, removed, corp] = [
            "buffer_drive",
            "jailbreak",
            "conduit",
            "nanuq",
            "spin_doctor",
        ]
        .map(|name| id(name).unwrap());
        g.servers.removed.extend([prior, corp]);
        pick(&mut g, |a| a.kind == "play" && a.id == Some(removed));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "play" && a.id == Some(event));
        pick(&mut g, |a| a.mode == Some("hq"));
        pick(&mut g, |a| a.kind == "ability");
        pick(&mut g, |a| a.kind == "select" && a.id == Some(incoming));
        let runner_rows = |g: &Game| {
            encode(g)
                .0
                .iter()
                .filter(|row| row[1] == 12)
                .map(|row| row[0] as crate::deal::CardId)
                .collect::<Vec<_>>()
        };
        assert_eq!(runner_rows(&g), [prior, event, incoming]);
        pick(&mut g, |a| {
            a.purpose == Some("replace") && a.id == Some(removed)
        });
        assert_eq!(runner_rows(&g), [prior, event, incoming, removed]);
        assert_eq!(crate::run::event_slot(&g), 1);
        assert_eq!(
            crate::run::projected_other(&g, Side::Corp, false).collect::<Vec<_>>(),
            [corp]
        );
        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.phase, Phase::Initiation);
        assert_eq!(runner_rows(&g), [prior, event, removed]);
        assert_eq!(g.rig.pieces[0].id, incoming);
    }

    #[test]
    fn gachapon_copy_never_inherits_the_resolving_events_counters() {
        for (name, column, counters) in [("overclock", 8, 5), ("spree", 9, 3)] {
            let mut g = test_game(Side::Runner, &["gachapon", name], 4, 15);
            let event = id(name).unwrap();
            // One copy already removed, one played, one set aside by Gachapon.
            g.servers.removed.push(event);
            g.deal.runner.deck = [
                "cleaver",
                name,
                "sure_gamble",
                "muse",
                "propeller",
                "cupellation",
            ]
            .map(|card| id(card).unwrap())
            .to_vec();
            pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
            pass(&mut g, 2);
            pick(&mut g, |a| a.kind == "play" && a.id == Some(event));
            pick(&mut g, |a| a.mode == Some("hq"));
            pick(&mut g, |a| a.id == id("gachapon").ok());
            let balances = |g: &Game| {
                encode(g)
                    .0
                    .iter()
                    .filter(|row| row[1] == 12 && row[0] == event as i16)
                    .map(|row| row[column])
                    .collect::<Vec<_>>()
            };
            assert_eq!(balances(&g), [0, counters, 0]);
            pick(&mut g, |a| a.mode == Some("decline"));
            for i in [2, 4, 6] {
                pick(&mut g, |a| a.other == Some(i));
            }
            // The unselected copy is now removed after the active event.
            assert_eq!(g.phase, Phase::Initiation);
            assert_eq!(balances(&g), [0, counters, 0]);
        }
    }

    fn protect_hq(g: &mut Game, name: &str, rezzed: bool) {
        g.servers.sites[0].ice.push(crate::servers::Installed {
            instance: 1,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
    }

    #[test]
    fn installed_span_tracks_pile_changes_and_preserves_all_link_checks() {
        let mut g = test_game(Side::Corp, &["regolith_mining_license"], 1, 8);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("new"));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "end-turn");
        pass(&mut g, 6);
        protect_hq(&mut g, "palisade", true);
        let mut e = Encoder::default();
        let mut full = RunHistory::default();
        let mut limited = RunHistory::default();
        for n in [3, 8, 0] {
            let mut menu = vec![];
            g.actions(&mut menu);
            let mut fast = vec![];
            let deck = vec![face(Some(id("palisade").unwrap()), 1); n];
            e.encode(&g, &deck, &menu, Some([0; ACTION]), &mut fast);
            let mut expected = fast.clone();
            crate::live::with_subroutines(&g, &menu, &mut expected).unwrap();
            full.observe(&g, &mut expected).unwrap();
            e.with_subroutines(&g, &menu, &mut fast, false).unwrap();
            e.observe_history(&mut limited, &g, &mut fast).unwrap();
            assert_eq!(fast, expected);
            let last = fast[0] as usize - 1;
            assert_eq!(fast[52 + 32 * last + 1], 24);
            for i in [0, e.installed.end, last] {
                let mut bad = fast.clone();
                bad[52 + 32 * i + 20] = fast[0];
                assert_eq!(
                    e.current_links(&g, &menu, &mut bad),
                    Err("Invalid current link board")
                );
            }
            e.current_links(&g, &menu, &mut fast).unwrap();
            g.discard[1].push(id("propeller").unwrap());
            g.turn += 2;
        }
    }

    #[test]
    fn install_selection_and_history_only_point_at_an_explicit_destination() {
        for name in ["ansel_1_0", "drafter", "bran_1_0"] {
            let mut g = test_game(Side::Runner, &[], 4, 8);
            g.deal.corp.hand = vec![id("palisade").unwrap()];
            protect_hq(&mut g, name, true);
            pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
            pass(&mut g, 6);
            assert_eq!((g.phase, g.side), (Phase::EncounterChoice, Side::Corp));
            let mut menu = vec![];
            g.actions(&mut menu);
            let i = menu.iter().position(|a| a.hand == Some(0)).unwrap();
            let mut encoder = Encoder::default();
            encoder.encode(&g, &[], &menu, None, &mut vec![]);
            let selected = encoder.choices[i];
            let site = i16::from(name == "bran_1_0");
            assert_eq!((selected[4], selected[24]), (site, site));
            assert_eq!(selected[3] > 0, site == 1);
            encoder.encode(&g, &[], &menu, Some(selected), &mut vec![]);
            let prior = encoder.board.last().unwrap();
            assert_eq!((prior[1], prior[4], prior[6]), (22, site, site));
        }
    }

    #[test]
    fn inward_install_prompt_does_not_apply_the_next_ice_modifiers_early() {
        let mut g = test_game(Side::Runner, &["chromatophores", "conduit"], 4, 8);
        let identity = id("arissana_rocha_nahu_street_artist").unwrap();
        g.identities[1] = identity;
        protect_hq(&mut g, "funhouse", true);
        protect_hq(&mut g, "palisade", false);
        g.servers.sites[0].ice[1].instance = 2;
        g.servers.installed_count = 2;
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pick(&mut g, |a| {
            a.purpose == Some("hostOnIce") && a.site == Some(("hq", true, 0))
        });
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 7);
        for (timing, expected) in [(Phase::Inward, [0, 1, 0]), (Phase::ApproachIce, [1, 1, 1])] {
            assert_eq!((g.phase, g.side), (timing, Side::Runner));
            let mut prompt = g.clone();
            pick(&mut prompt, |a| {
                a.kind == "ability" && a.id == Some(identity)
            });
            for state in [&g, &prompt] {
                let board = encode(state).0;
                let ice = board.iter().find(|r| r[1] == 15 && r[3] == 1).unwrap();
                assert_eq!(&ice[23..26], &expected);
            }
            if timing == Phase::Inward {
                pass(&mut g, 2);
            }
        }
    }

    #[test]
    fn redirect_keeps_the_approached_host_until_priority_passes() {
        let mut g = test_game(Side::Runner, &["chromatophores"], 4, 8);
        protect_hq(&mut g, "afshar", true);
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.purpose == Some("hostOnIce"));
        pass(&mut g, 2);
        g.scored[0].push(id("proprionegation").unwrap());
        crate::corp::agendas::load_counters(&mut g, 1);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g, 3);
        assert_eq!((g.phase, g.side), (Phase::ApproachIce, Side::Corp));
        pick(&mut g, |a| a.corp_score == Some(0));
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.server, run.position), ("archives", 0));
        for side in [Side::Corp, Side::Runner] {
            assert_eq!(g.side, side);
            let board = encode(&g).0;
            let ice = board.iter().find(|r| r[1] == 15).unwrap();
            assert_eq!(&ice[23..26], &[1, 1, 1]);
            pass(&mut g, 1);
        }
        assert_eq!(g.phase, Phase::Movement);
        let board = encode(&g).0;
        let ice = board.iter().find(|r| r[1] == 15).unwrap();
        assert_eq!(&ice[23..26], &[0, 1, 0]);
    }

    #[test]
    fn window_of_opportunity_keeps_the_host_on_jack_out_but_not_after_moving_inward() {
        let mut g = test_game(
            Side::Runner,
            &["chromatophores", "window_of_opportunity"],
            4,
            20,
        );
        protect_hq(&mut g, "afshar", true);
        g.deal.corp.hand.clear();
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pick(&mut g, |a| a.purpose == Some("hostOnIce"));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("hq"));
        pick(&mut g, |a| a.purpose == Some("derez"));
        pass(&mut g, 6);
        assert_eq!(g.phase, Phase::Jack);
        for jack in [false, true] {
            let mut branch = g.clone();
            if jack {
                pick(&mut branch, |a| a.kind == "jack-out");
            } else {
                pass(&mut branch, 3);
            }
            assert_eq!((branch.side, branch.phase), (Side::Corp, Phase::RigChoice));
            assert!(branch.run.as_ref().unwrap().ended);
            let board = encode(&branch).0;
            let ice = board.iter().find(|r| r[1] == 15).unwrap();
            assert_eq!(ice[5], 0);
            let active = i16::from(jack);
            assert_eq!(&ice[23..26], &[active, 1, active]);
            pick(&mut branch, |a| a.answer == Some(true));
            assert!(branch.run.is_none() && branch.servers.sites[0].ice[0].rezzed);
        }
    }

    #[test]
    fn chromatophores_changes_visible_types_without_exposing_unrezzed_ice() {
        let mut g = test_game(Side::Runner, &["chromatophores"], 4, 8);
        protect_hq(&mut g, "funhouse", false);
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.purpose == Some("hostOnIce"));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for timing in [
            Phase::Initiation,
            Phase::ApproachIce,
            Phase::Movement,
            Phase::Jack,
            Phase::ApproachServer,
        ] {
            assert_eq!((g.phase, g.side), (timing, Side::Runner));
            let mut other = g.clone();
            other.servers.sites[0].ice[0].id = id("palisade").unwrap();
            assert_eq!(encode(&g).1, encode(&other).1);
            pass(&mut g, 1);
            if timing != Phase::Jack {
                assert_eq!(g.side, Side::Corp);
                let board = encode(&g).0;
                let ice = board.iter().find(|r| r[1] == 15).unwrap();
                let active = i16::from(matches!(timing, Phase::ApproachIce | Phase::Movement));
                assert_eq!(&ice[23..26], &[active, 1, active]);
                pass(&mut g, 1);
            }
        }
    }

    #[test]
    fn scapenet_removal_is_public_to_both_seats_and_trace_ties_evade() {
        let mut g = test_game(Side::Runner, &["simulchip"], 4, 8);
        pick(&mut g, |a| a.kind == "play");
        g.active = Side::Corp;
        g.side = Side::Corp;
        g.phase = Phase::Action;
        g.clicks[0] = 3;
        g.credits = [1, 7];
        g.success = true;
        g.deal.corp.hand = vec![id("scapenet").unwrap()];
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(g.side, Side::Runner); // Corp has no credits to bid.
        let mut tied = g.clone();
        pick(&mut tied, |a| a.contribution == Some(7));
        assert_eq!(tied.phase, Phase::Response);
        assert_eq!(tied.rig.pieces.len(), 1);
        pick(&mut g, |a| a.contribution == Some(6));
        pick(&mut g, |a| a.rig == Some(0));
        assert!(g.rig.pieces.is_empty() && g.discard[1].is_empty());
        for _ in 0..2 {
            let rows = encode(&g).0;
            let other: Vec<_> = rows.iter().filter(|r| r[1] == 12).collect();
            assert_eq!(other.len(), 1);
            assert_eq!(other[0][0], id("simulchip").unwrap() as i16);
            pass(&mut g, 1);
        }
    }

    #[test]
    fn clone_power_is_public_after_corp_damage_only() {
        let mut g = test_game(Side::Runner, &["sure_gamble", "cleaver"], 4, 8);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        crate::encounter::runner_damage(&mut g, 1).unwrap();
        assert_eq!(encode(&g).0[0][9], 0);
        crate::encounter::damage(&mut g, 1).unwrap();
        assert_eq!(encode(&g).0[0][9], 1);
        pick(&mut g, |a| a.kind == "credit");
        pass(&mut g, 1);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(encode(&g).0[0][9], 1);
    }

    #[test]
    fn replacing_a_breach_is_still_success_and_does_not_reveal_archives() {
        for event in ["chastushka", "privileged_access"] {
            let mut g = test_game(Side::Runner, &[event], 4, 8);
            g.archive(id("send_a_message").unwrap(), false);
            g.discard[1].push(id("daily_casts").unwrap());
            pick(&mut g, |a| a.kind == "play");
            pass(&mut g, 7);
            assert_eq!(g.phase, Phase::Effect);
            let (board, wire) = encode(&g);
            assert_eq!(wire[4 + 24], phase("success"));
            assert!(board.iter().all(|r| r[1] != 18));
            if g.side == Side::Runner {
                assert!(board.iter().any(|r| r[1] == 7 && r[0] == 0));
                g.discard[0][0] = id("hedge_fund").unwrap();
                assert_eq!(wire, encode(&g).1);
            }
        }
    }

    #[test]
    fn nested_rez_keeps_approach_timing_and_rd_steal_does_not_reveal_the_next_card() {
        let mut g = test_game(Side::Corp, &["anemone", "hedge_fund"], 1, 8);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        pass(&mut g, 2);
        pick(&mut g, |a| a.kind == "end-turn");
        pass(&mut g, 6);
        let mut rez = g.clone();
        pick(&mut rez, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut rez, 3);
        pick(&mut rez, |a| a.kind == "rez");
        assert_eq!(rez.phase, Phase::IceRez);
        assert_eq!(encode(&rez).1[4 + 24], phase("approach-ice"));

        let agenda = id("send_a_message").unwrap();
        g.deal.corp.deck[0] = agenda;
        pick(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        pass(&mut g, 7);
        assert!(
            encode(&g)
                .0
                .iter()
                .any(|r| r[1] == 18 && r[0] == agenda as i16)
        );
        pick(&mut g, |a| a.access == Some("steal"));
        assert_eq!((g.phase, g.side), (Phase::Agenda, Side::Corp));
        let (board, wire) = encode(&g);
        assert!(board.iter().any(|r| r[1] == 10 && r[0] == agenda as i16));
        assert!(board.iter().all(|r| r[1] != 18));
        assert_eq!(wire[4 + 24], phase("breach"));
        assert_eq!(&wire[4 + 38..4 + 40], &[0, 0]);
        g.deal.corp.deck[0] = id("urtica_cipher").unwrap();
        assert_eq!(wire, encode(&g).1);
    }

    #[test]
    fn mark_and_faceup_host_are_public_but_rest_of_grip_stays_private() {
        let mut g = test_game(
            Side::Runner,
            &["madani", "cupellation", "cleaver", "carpe_diem"],
            4,
            20,
        );
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pass(&mut g, 2);
        pick(&mut g, |a| a.ability_mode == Some("host"));
        pick(&mut g, |a| a.kind == "select" && a.hand == Some(0));
        pick(&mut g, |a| a.kind == "choice");
        pass(&mut g, 2);
        pick(&mut g, |a| a.id == Some(id("carpe_diem").unwrap()));
        let mark = g.identity.mark.unwrap();
        let site = g.servers.iter().position(|s| s.id == mark).unwrap() as i16 + 1;
        for side in [Side::Runner, Side::Corp] {
            assert_eq!(g.side, side);
            let (board, wire) = encode(&g);
            let marks: Vec<_> = board
                .iter()
                .filter(|r| r[1] == 14 && r[9] == 1)
                .map(|r| r[2])
                .collect();
            assert_eq!(marks, [site]);
            let child = board.iter().find(|r| r[1] == 17).unwrap();
            assert_eq!(child[0], id("cupellation").unwrap() as i16);
            let parent = &board[child[20] as usize - 1];
            assert_eq!((parent[0], parent[1]), (id("madani").unwrap() as i16, 13));
            if side == Side::Runner {
                pick(&mut g, |a| a.answer == Some(false));
                pass(&mut g, 1);
            } else {
                g.deal.runner.hand[0] = id("sure_gamble").unwrap();
                assert_eq!(wire, encode(&g).1);
            }
        }
    }

    #[test]
    fn corp_identity_counter_and_searched_card_use_visible_zones_only() {
        let mut g = test_game(Side::Corp, &[], 3, 8);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        crate::identity::runner_trash(&mut g).unwrap();
        assert_eq!(encode(&g).0[0][9], 1);

        let mut g = test_game(Side::Corp, &[], 3, 8);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let held = id("nico_campaign").unwrap();
        g.deal.corp.deck = vec![
            held,
            id("hedge_fund").unwrap(),
            id("regolith_mining_license").unwrap(),
        ];
        assert!(crate::identity::ob::pause(&mut g, id("mavirus").unwrap()));
        pick(&mut g, |a| a.answer == Some(true));
        let before = encode(&g).1;
        g.deal.corp.deck.reverse();
        assert_eq!(before, encode(&g).1);
        pick(&mut g, |a| a.id == Some(held));
        let (board, wire) = encode(&g);
        let other: Vec<_> = board.iter().filter(|r| r[1] == 11).map(|r| r[0]).collect();
        assert_eq!(other, [held as i16]);
        g.deal.corp.deck.reverse();
        assert_eq!(wire, encode(&g).1);
    }
}
