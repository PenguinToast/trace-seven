//! In-process vector environment. Reuse observation, legal-menu and selection
//! buffers across ticks. Never send a Deal, seed, chance counter or opaque
//! piece handle to a player. Keep the two sorted open lists per matchup.
use crate::catalog::{Deck, Side};
use crate::game::{Action, Game, Phase};

pub const KINDS: &[&str] = &[
    "keep",
    "mulligan",
    "continue",
    "credit",
    "draw",
    "end-turn",
    "select",
    "purge",
    "play",
    "run",
    "expend",
    "advance",
    "ability",
    "jack-out",
    "choice",
    "rez",
    "score",
    "remove-tag",
    "trash-resource",
    "runner-ability",
    "dynamic-ability",
];
pub const STRIDE: usize = 22;
#[derive(Default)]
pub struct Frames {
    pub rows: Vec<Row>,
    pub observations: Vec<i32>,
    pub options: Vec<i32>,
}
pub struct Row {
    pub lane: usize,
    pub deal: usize,
    pub matchup: usize,
    pub obs: std::ops::Range<usize>,
    pub menu: std::ops::Range<usize>,
}
struct Lane {
    index: usize,
    pair: usize,
    state: Game,
    menu: Vec<Action>,
}
pub struct Batch<'a> {
    lists: &'a [[Deck; 2]],
    slots: Vec<Option<Lane>>,
    frames: Frames,
    prepared: bool,
    failed: bool,
}
// A run can outlive its remote, e.g. while resolving a stolen agenda.
// Use the observed server name throughout, even after the root disappears.
fn server(key: Option<&str>) -> i32 {
    match key {
        None => -1,
        Some("new") => -2,
        Some("hq") => 0,
        Some("rd") => 1,
        Some("archives") => 2,
        Some(id) => {
            2 + id
                .strip_prefix("remote")
                .and_then(|n| n.parse::<i32>().ok())
                .expect("named remote")
        }
    }
}
fn location(index: Option<usize>) -> i32 {
    index.map_or(-1, |i| i as i32)
}
fn pack(g: &Game, obs: &mut Vec<i32>, menu: &[Action], options: &mut Vec<i32>) {
    obs.extend([
        g.side as i32,
        g.active as i32,
        g.phase as i32,
        g.turn as i32,
        g.serial as i32,
    ]);
    for side in [Side::Corp, Side::Runner] {
        let i = side as usize;
        obs.extend([
            g.identities[i] as i32,
            g.goal(side) as i32,
            g.points[i] as i32,
            g.credits[i] as i32,
            g.clicks[i] as i32,
            g.piles(side).deck.len() as i32,
            g.hand(side).len() as i32,
            g.discard[i].len() as i32,
        ]);
        obs.extend(g.visible_hand(side).map(|id| i32::from(id.unwrap_or(0))));
        obs.extend(g.visible_discard(side).map(|id| i32::from(id.unwrap_or(0))));
    }
    for row in &g.scored {
        obs.push(row.len() as i32);
        obs.extend(row.iter().map(|&id| i32::from(id)));
    }
    obs.extend([
        g.success as i32,
        g.passed as i32,
        g.tags as i32,
        g.hand_limit(Side::Corp) as i32,
        g.rig.successful_centrals as i32,
    ]);
    obs.extend([
        i32::from(g.resolving.unwrap_or(0)),
        i32::from(g.rig.program_id().unwrap_or(0)),
        i32::from(g.revealed.unwrap_or(0)),
        i32::from(crate::rig::focus_id(g).unwrap_or(0)),
        i32::from(crate::breakers::focus_id(g).unwrap_or(0)),
        i32::from(crate::encounter::pending_id(g).unwrap_or(0)),
        i32::from(
            g.servers
                .agenda_id()
                .or_else(|| g.servers.prompt.map(|p| p.id))
                .unwrap_or(0),
        ),
        i32::from(if g.side.is_corp() && g.phase == Phase::Replace {
            g.servers.replacement_id().unwrap_or(0)
        } else {
            0
        }),
    ]);
    if g.side.is_corp() {
        obs.extend(g.archives_public.iter().copied().map(i32::from));
    }
    obs.push(server(g.run.as_ref().map(|r| r.server)));
    if let Some(r) = &g.run {
        let private_rd = g.side.is_corp() && r.access_server() == "rd" && !r.root;
        let shown = if g.phase == Phase::AccessChoice
            || (g.phase == Phase::Replace
                && g.servers.vaporframe.is_some()
                && crate::reactions::trash_install_phase(g) == Some(Phase::AccessChoice))
            || r.access_encounter.is_some()
            || r.stolen_focus.is_some()
            || (!g.side.is_corp() && matches!(g.phase, Phase::Access | Phase::Funding))
        {
            r.visible_access(g)
        } else {
            None
        };
        obs.extend([
            i32::from(shown.unwrap_or(0)),
            if private_rd { 0 } else { r.index as i32 },
            if private_rd { 0 } else { r.total as i32 },
            r.position as i32,
            r.credits as i32,
            r.encounter.is_some() as i32,
        ]);
        if let Some(e) = &r.encounter {
            obs.extend([
                server(Some(e.site.0)),
                e.site.2 as i32,
                e.count as i32,
                e.broken as i32,
                e.fired as i32,
                e.reduction as i32,
                e.boosts.len() as i32,
            ]);
            obs.extend(e.boosts.iter().copied().map(i32::from));
        }
    }
    obs.push(g.rig.pieces.len() as i32);
    for p in &g.rig.pieces {
        obs.extend([
            p.id as i32,
            p.credit as i32,
            p.installed as i32,
            g.rig.limit_used(p, g.serial) as i32,
            p.virus.map_or(-1, i32::from),
            p.advancement as i32,
        ]);
    }
    obs.push(g.servers.iter().count() as i32);
    for s in g.servers.iter() {
        obs.push(server(Some(s.id)));
        for row in [&s.ice, &s.root] {
            obs.push(row.len() as i32);
            for p in row {
                let seen = p.rezzed || p.seen || g.side.is_corp();
                obs.extend([
                    if seen { p.id as i32 } else { 0 },
                    p.rezzed as i32,
                    p.advancement as i32,
                    p.serial as i32,
                    p.credit as i32,
                ]);
            }
        }
    }
    // Optional public removed-from-game pile after all variable-length rows.
    if !g.servers.removed.is_empty() {
        obs.push(g.servers.removed.len() as i32);
        obs.extend(g.servers.removed.iter().copied().map(i32::from));
    }
    // Optional links from an installed program to its public board location.
    // No host print here: unrezzed ice remains masked in the server array.
    let hosts = g.rig.pieces.iter().filter(|p| p.host.is_some()).count()
        + usize::from(g.rig.pending_host().is_some());
    if hosts > 0 {
        obs.extend([-1, hosts as i32]);
        for (i, p) in g.rig.pieces.iter().enumerate() {
            if let Some((name, _, k)) = p.host {
                obs.extend([i as i32, server(Some(name)), k as i32]);
            }
        }
        if let Some((_, (name, _, k))) = g.rig.pending_host() {
            obs.extend([-1, server(Some(name)), k as i32]);
        }
    }
    // Uninstalled cards on Cupellation, Madani and Read-Write Share.
    // A facedown slot contributes its existence but no print to the Corp.
    let held = g
        .rig
        .pieces
        .iter()
        .enumerate()
        .map(|(i, p)| g.rig.faceup_hosted(p).len() + g.rig.nested.held(i).len())
        .sum::<usize>();
    if held > 0 {
        obs.extend([-2, held as i32]);
        for (i, p) in g.rig.pieces.iter().enumerate() {
            for &id in g.rig.faceup_hosted(p) {
                obs.extend([i as i32, i32::from(id)]);
            }
            for &id in g.rig.nested.held(i) {
                obs.extend([i as i32, if g.side.is_corp() { 0 } else { i32::from(id) }]);
            }
        }
    }
    // Installed children keep their regular rig offsets. A pending child
    // points to the pending program above, before its install completes.
    for i in 0..g.rig.pieces.len() {
        if let Some(child) = g.rig.nested.child(i) {
            obs.extend([-3, i as i32, child as i32]);
        } else if g.rig.nested.attaching == Some(i) {
            obs.extend([-3, i as i32, -1]);
        }
    }
    if !g.rig.nested.aside.is_empty() {
        obs.extend([-4, g.rig.nested.aside.len() as i32]);
        obs.extend(g.rig.nested.aside.iter().copied().map(i32::from));
    }
    // The suffix can be read without traversing the variable-length zones.
    // These counters affect legal costs, scoring damage, and optional triggers.
    obs.extend([
        i32::from(g.hand_size(Side::Runner)),
        i32::from(g.scored_this_turn),
        i32::from(g.identity.runner_used_this_turn(g.serial)),
    ]);
    for a in menu {
        let kind = KINDS
            .iter()
            .position(|&k| k == a.kind)
            .expect("packed kind") as i32;
        let (site, index) = a.site.map_or((-1, -1), |(s, ice, i)| {
            (server(Some(s)) * 2 + ice as i32, i as i32)
        });
        options.extend([
            kind,
            a.id.unwrap_or(0) as i32,
            location(a.hand),
            server(a.server),
            a.credit_cost.unwrap_or(-1) as i32,
            a.click_cost.map_or(-1, i32::from),
            location(a.rig),
            site,
            index,
            a.ability_index.map_or(-1, i32::from),
            // Nonnegative offsets are Archives, -1 is absent, heap starts at -2.
            a.heap
                .map_or_else(|| location(a.archives), |slot| -2 - slot as i32),
            match a.access {
                Some("steal") => 1,
                Some("leave") => 2,
                Some("trash") => 3,
                Some("ability") => 4,
                None => 0,
                _ => unreachable!(),
            },
            match a.dynamic {
                Some("pump") => 1,
                Some("discard-action") => 15,
                Some("auto-pump-and-break") => 2,
                Some("resource-action") => match a.ability_mode {
                    None => 3,
                    Some("take-tag") => 4,
                    Some("remove-tag") => 5,
                    Some("run") => 13,
                    Some("extra-clicks") => 14,
                    _ => unreachable!(),
                },
                None => match a.ability_mode {
                    None => 0,
                    Some("take-tag") => 4,
                    Some("remove-tag") => 5,
                    Some("draw") => 6,
                    Some("charge") => 7,
                    Some("install") => 8,
                    Some("host") => 9,
                    Some("gain") => 10,
                    Some("power") => 11,
                    Some("trash") => 12,
                    _ => unreachable!(),
                },
                _ => unreachable!(),
            },
            match a.purpose {
                None => 0,
                Some("advance") => 1,
                Some("mode") => 2,
                Some("run") => 3,
                Some("replace") => 4,
                Some("draw") => 5,
                Some("access") => 6,
                Some("jackOut") => 7,
                Some("install") => 8,
                Some("trash") => 9,
                Some("order") => 10,
                Some("recover") => 11,
                Some("recycle") => 12,
                Some("host") => 13,
                Some("optional") => 14,
                Some("purge") => 15,
                Some("hostOnIce") => 16,
                Some("returnToDeck") => 17,
                Some("playOperation") => 18,
                Some("removeTags") => 19,
                Some("markIce") => 20,
                Some("discard") => 21,
                Some("derez") => 22,
                Some("fireSub") => 23,
                Some("accessLimit") => 24,
                _ => unreachable!(),
            },
            match a.mode {
                None => 0,
                Some("decline") => 1,
                Some("gain") => 2,
                Some("draw") => 3,
                Some("gain-draw") => 4,
                Some("draw-gain") => 5,
                Some("click") => 6,
                Some("end") => 7,
                Some("pay") => 8,
                Some("take-tag") => 9,
                Some("done") => 10,
                Some("gain-2-credits") => -1,
                Some("draw-2-cards") => -2,
                Some("trash") => -3,
                Some("damage") => -4,
                Some("score") => -5,
                Some("power") => -6,
                Some("host") => -7,
                Some("gain-4-credits-draw-2-return-1-to-r-d") => -8,
                Some("deal-net-damage-per-tag-up-to-3") => -9,
                Some("draw-and-shuffle") => -10,
                Some("install-ice-for-free") => -11,
                Some("place-1-advancement-counter") => -12,
                Some("advance") => -13,
                Some("remove-virus") => -14,
                Some("install-at-a-1-credit-discount") => -15,
                Some("remove-1-tag") => -16,
                Some("get-4-credits-for-trashing") => -17,
                Some("gain-1-credit") => -18,
                Some("draw-1-card") => -19,
                Some("remove-tags") => -20,
                Some("untag") => -21,
                Some("return") => -22,
                Some("tag") => -23,
                Some("take") => -24,
                Some("unmatched") => -25,
                Some("gain-4-credits") => -26,
                Some("install-a-program-from-the-stack") => -27,
                Some("charge-an-installed-card") => -28,
                Some("install-a-resource") => -29,
                Some("install-a-program") => -30,
                Some("event") => -31,
                Some("hardware") => -32,
                Some("program") => -33,
                Some("resource") => -34,
                Some("gain-1-click") => -35,
                Some("install-a-non-agenda") => -36,
                Some(s) => 11 + server(Some(s)),
            },
            a.answer.map_or(-1, i32::from),
            a.contribution.map_or(-1, i32::from),
            a.break_count.map_or(-1, i32::from),
            a.sub_index.map_or(-1, i32::from),
            a.boost_credits.map_or(-1, i32::from),
            location(a.rig_hosted.or(a.other).or(a.corp_other)),
            match a.trigger {
                None => 0,
                Some("success") => 1,
                Some("turnStart") => 2,
                Some("runEnd") => 3,
                Some("runStart") => 4,
                Some("install") => 5,
                Some("trash") => 6,
                Some("breach") => 7,
                Some("tag") => 8,
                Some("turnEnd") => 9,
                Some("score") => 10,
                Some("accessTrash") => 11,
                Some("removeTag") => 12,
                Some("purge") => 13,
                Some("bypass") => 14,
                Some("beforeArchivesAccess") => 15,
                Some("break") => 16,
                Some("fullBreak") => 17,
                Some("action") => 18,
                Some("played") => 19,
                Some("replaceBreach") => 20,
                Some("wouldEndRun") => 21,
                Some("derez") => 22,
                _ => unreachable!(),
            },
        ]);
    }
}
impl<'a> Batch<'a> {
    pub fn new(lists: &'a [[Deck; 2]], width: usize) -> Self {
        Self {
            lists,
            slots: (0..width).map(|_| None).collect(),
            frames: Frames::default(),
            prepared: false,
            failed: false,
        }
    }
    pub fn start(
        &mut self,
        lane: usize,
        index: usize,
        seed: &str,
        pair: usize,
    ) -> Result<(), String> {
        if self.failed || self.prepared {
            return Err("Invalid batch state".into());
        }
        let [corp, runner] = self.lists.get(pair).ok_or("Invalid pair")?;
        let slot = self.slots.get_mut(lane).ok_or("Invalid lane")?;
        if slot.is_some() {
            return Err("Lane already active".into());
        }
        *slot = Some(Lane {
            index,
            pair,
            state: Game::new(seed, corp, runner)?,
            menu: Vec::with_capacity(32),
        });
        Ok(())
    }

    pub fn observe(&mut self) -> Result<&Frames, &'static str> {
        if self.failed {
            return Err("Discard incomplete batch");
        }
        if self.prepared {
            return Ok(&self.frames);
        }
        let f = &mut self.frames;
        f.rows.clear();
        f.observations.clear();
        f.options.clear();
        for (lane, slot) in self.slots.iter_mut().enumerate() {
            let Some(row) = slot else { continue };
            // The legacy vector frame reserves one signed i32 per mask.
            // The policy tensor path stores per-subroutine rows instead.
            if row
                .state
                .run
                .as_ref()
                .and_then(|r| r.encounter.as_ref())
                .is_some_and(|e| u32::from(e.count) >= i32::BITS)
            {
                return Err("Encounter exceeds legacy batch mask");
            }
            let offset = f.observations.len();
            let first = f.options.len();
            row.state.actions(&mut row.menu);
            pack(&row.state, &mut f.observations, &row.menu, &mut f.options);
            f.rows.push(Row {
                lane,
                deal: row.index,
                matchup: row.pair,
                obs: offset..f.observations.len(),
                menu: first..f.options.len(),
            });
        }
        self.prepared = true;
        Ok(f)
    }

    /// A malformed choice vector never advances any slot. An unsupported
    /// engine transition poisons the batch, including earlier rows.
    pub fn step(
        &mut self,
        choices: &[usize],
        finished: &mut Vec<(usize, Side)>,
    ) -> Result<(), String> {
        if self.failed || !self.prepared {
            return Err("No valid observation".into());
        }
        if choices.len() != self.frames.rows.len()
            || choices
                .iter()
                .zip(&self.frames.rows)
                .any(|(&i, r)| i >= r.menu.len() / STRIDE)
        {
            return Err("Invalid choice vector".into());
        }
        self.prepared = false;
        finished.clear();
        for (&i, r) in choices.iter().zip(&self.frames.rows) {
            let unit = self.slots[r.lane].as_mut().unwrap();
            if let Err(e) = unit.state.apply(unit.menu[i]) {
                self.failed = true;
                finished.clear();
                return Err(format!("deal {} lane {}: {e}", r.deal, r.lane));
            }
            if let Some(side) = unit.state.winner {
                finished.push((r.lane, side));
                self.slots[r.lane] = None;
            }
        }
        Ok(())
    }
}

/// Script used for matched engine timings. Reads only the acting projection.
pub fn economy(f: &Frames, row: &Row) -> usize {
    let obs = &f.observations[row.obs.clone()];
    let actions = &f.options[row.menu.clone()];
    let wanted = if obs[2] == Phase::Mulligan as i32 {
        if row.deal % 4 == 1 || row.deal % 4 == 2 + obs[0] as usize {
            "mulligan"
        } else {
            "keep"
        }
    } else if obs[2] == Phase::Action as i32 {
        let offset = if obs[0] == 0 {
            5
        } else {
            5 + 8 + (obs[11] + obs[12]) as usize
        };
        if obs[offset + 4] % 2 == 0 {
            "draw"
        } else {
            "credit"
        }
    } else {
        "continue"
    };
    actions
        .chunks_exact(STRIDE)
        .position(|a| KINDS[a[0] as usize] == wanted)
        .unwrap_or(0)
}

pub fn runs(f: &Frames, row: &Row, last: &mut i32) -> usize {
    let obs = &f.observations[row.obs.clone()];
    if obs[0] == Side::Runner as i32 && obs[2] == Phase::Action as i32 && obs[3] != *last {
        *last = obs[3];
        let target = (obs[3] - 1) % 3;
        if let Some(i) = f.options[row.menu.clone()]
            .chunks_exact(STRIDE)
            .position(|a| KINDS[a[0] as usize] == "run" && a[3] == target)
        {
            return i;
        }
    }
    // The first access option is the mandatory steal or the free leave.
    economy(f, row)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;
    fn lists() -> [[Deck; 2]; 1] {
        [[
            Deck {
                identity: 1,
                goal: 7,
                copies: vec![id("hedge_fund").unwrap(); 16],
            },
            Deck {
                identity: 2,
                goal: 7,
                copies: vec![id("sure_gamble").unwrap(); 16],
            },
        ]]
    }
    #[test]
    fn order_trigger_codes_append_to_the_legacy_wire() {
        let g = crate::menu::test_game(Side::Runner, &[], 4, 5);
        let menu = ["replaceBreach", "wouldEndRun", "derez"].map(|key| Action {
            kind: "choice",
            trigger: Some(key),
            ..Default::default()
        });
        let mut actions = vec![];
        pack(&g, &mut vec![], &menu, &mut actions);
        let codes = actions
            .chunks_exact(STRIDE)
            .map(|row| row[STRIDE - 1])
            .collect::<Vec<_>>();
        assert_eq!(codes, [20, 21, 22]);
    }

    #[test]
    fn operation_modes_and_heap_order_preserve_source_and_wire_stride() {
        let mut g = crate::menu::test_game(Side::Corp, &["key_performance_indicators"], 3, 8);
        let mut menu = vec![];
        let mut obs = vec![];
        let mut actions = vec![];
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.actions(&mut menu);
        pack(&g, &mut obs, &menu, &mut actions);
        assert_eq!(actions.len(), 4 * STRIDE);
        let modes = actions
            .chunks_exact(STRIDE)
            .map(|r| r[14])
            .collect::<Vec<_>>();
        assert_eq!(modes, [-10, -11, -12, -1]);

        let mut g = crate::menu::test_game(Side::Runner, &["the_price"], 4, 5);
        g.deal.runner.deck = [
            "steelskin_scarring",
            "strike_fund",
            "sure_gamble",
            "gourmand",
        ]
        .map(|s| id(s).unwrap())
        .into();
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.actions(&mut menu);
        actions.clear();
        obs.clear();
        pack(&g, &mut obs, &menu, &mut actions);
        assert_eq!(actions.len(), 2 * STRIDE);
        assert_eq!(actions[10], -2);
        assert_eq!(actions[STRIDE + 10], -3);
        assert_eq!(actions[21], 6);
        assert_eq!(actions[STRIDE + 21], 6);
    }

    #[test]
    fn facedown_held_card_slot_is_public_but_identity_is_runner_only() {
        let deal = |name| {
            let mut g = crate::menu::test_game(Side::Runner, &["read_write_share", name], 4, 8);
            let mut menu = vec![];
            for kind in ["play", "select"] {
                g.actions(&mut menu);
                g.apply(
                    *menu
                        .iter()
                        .find(|a| a.kind == kind && a.hand == Some(0))
                        .unwrap(),
                )
                .unwrap();
            }
            let mut private = vec![];
            pack(&g, &mut private, &[], &mut vec![]);
            g.actions(&mut menu);
            g.apply(*menu.iter().find(|a| a.kind == "continue").unwrap())
                .unwrap();
            assert_eq!(g.side, Side::Corp);
            let mut public = vec![];
            pack(&g, &mut public, &[], &mut vec![]);
            (private, public)
        };
        let (first, visible) = deal("sure_gamble");
        let (second, other) = deal("cleaver");
        assert_ne!(first, second);
        assert_eq!(visible, other);
        assert!(visible.windows(4).any(|block| block == [-2, 1, 0, 0]));
    }

    #[test]
    fn bigger_picture_separates_tag_modes_from_the_capped_transfer_amount() {
        let mut g = crate::menu::test_game(Side::Corp, &["bigger_picture"], 3, 0);
        g.tags = 2;
        g.credits[1] = 7;
        let mut menu = vec![];
        g.actions(&mut menu);
        g.apply(*menu.iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.actions(&mut menu);
        let mut actions = vec![];
        pack(&g, &mut vec![], &menu, &mut actions);
        assert_eq!((actions[14], actions[STRIDE + 14]), (-23, -24));
        g.apply(menu[1]).unwrap();
        g.actions(&mut menu);
        actions.clear();
        pack(&g, &mut vec![], &menu, &mut actions);
        let choices: Vec<_> = actions
            .chunks_exact(STRIDE)
            .map(|r| (r[13], r[16]))
            .collect();
        assert_eq!(choices, [(19, 0), (19, 1), (19, 2)]);
        g.apply(menu[2]).unwrap();
        assert_eq!((g.tags, g.credits), (0, [7, 0]));
    }

    #[test]
    fn legacy_batch_rejects_encounters_larger_than_its_signed_masks() {
        let pairs = lists();
        let mut batch = Batch::new(&pairs, 1);
        batch.start(0, 0, "long", 0).unwrap();
        let g = &mut batch.slots[0].as_mut().unwrap().state;
        *g = crate::menu::test_game(Side::Corp, &["starlit_knight"], 3, 5);
        let mut actions = vec![];
        g.actions(&mut actions);
        let play = actions
            .into_iter()
            .find(|a| a.kind == "play" && a.server == Some("hq"))
            .unwrap();
        g.apply(play).unwrap();
        let site = ("hq", true, 0);
        g.servers.get_mut(site).unwrap().rezzed = true;
        g.active = Side::Runner;
        g.points[0] = 4;
        g.tags = 31;
        let r = g.run.get_or_insert_default();
        r.server = "hq";
        r.position = 1;
        crate::encounter::start(g, site).unwrap();
        assert_eq!(
            batch.observe().err(),
            Some("Encounter exceeds legacy batch mask")
        );
        assert!(!batch.prepared);
    }

    #[test]
    fn reject_invalid_in_final_lane_before_applying_first() {
        let pairs = lists();
        let mut b = Batch::new(&pairs, 2);
        b.start(0, 3, "a", 0).unwrap();
        b.start(1, 4, "b", 0).unwrap();
        let before = b.observe().unwrap().observations.clone();
        assert!(b.step(&[0, 2], &mut vec![]).is_err());
        assert_eq!(before, b.observe().unwrap().observations);
        b.step(&[1, 0], &mut vec![]).unwrap();
        assert_eq!(b.observe().unwrap().observations[0], Side::Runner as i32);
    }

    #[test]
    fn hidden_opponent_cards_and_deck_permutation_are_indistinguishable() {
        let pairs = lists();
        let mut b = Batch::new(&pairs, 1);
        b.start(0, 0, "a", 0).unwrap();
        let obs = b.observe().unwrap().observations.clone();
        let actions = b.frames.options.clone();
        let state = &mut b.slots[0].as_mut().unwrap().state;
        state.deal.runner.hand[0] = id("vrcation").unwrap();
        state.deal.corp.deck[0] = id("government_subsidy").unwrap();
        b.prepared = false;
        assert_eq!(obs, b.observe().unwrap().observations);
        assert_eq!(actions, b.frames.options);
    }
}
