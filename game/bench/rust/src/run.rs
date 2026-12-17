//! Manual-priority movement and ordinary central-server breaches.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};

pub(crate) mod breach_cards;
pub(crate) use breach_cards::{after_steal, corp_reactions};

#[derive(Clone, Debug)]
pub(crate) struct RetainedGrid {
    pub server: &'static str,
    pub copy: crate::servers::Installed,
    pub archive: usize,
}

#[derive(Clone, Copy, Debug)]
enum TrashStage {
    Order(crate::servers::Site),
    OrderPower { offer: bool },
    Payout,
    PayoutThenDamage,
    PayoutThenPower,
}

#[derive(Clone, Copy, Debug)]
struct TrashReward {
    id: CardId,
    draw: bool,
    stage: TrashStage,
}

#[derive(Clone, Debug, Default)]
pub struct Run {
    pub server: &'static str,
    pub position: usize,
    // A redirect changes the attacked server now, but restarts approach
    // only after the current priority window has finished.
    pub(crate) redirected: bool,
    pub(crate) derezzed_ice: bool,
    pub(crate) passed_ice: usize,
    // Unrezzed passes do not consume S-Dobrado's first or second encounter.
    pub(crate) encounters: usize,
    pub(crate) free_agendas: Vec<CardId>,
    // Cards removed during a run are placed after its resolving event.
    pub(crate) event_slot: Option<usize>,
    // The public run balance includes event credits. Track the temporary
    // bad-publicity portion separately for manual allocation.
    pub credits: i16,
    pub(crate) publicity: i16,
    pub(crate) successful: bool,
    pub(crate) quest_payout: bool,
    // None identifies the Corp identity. Each Reduced Service has its own
    // board address and can trigger only once for this successful run.
    pub(crate) central_order: Vec<Option<crate::servers::Site>>,
    // Pending Sacrifice Zone copies for this success, including after
    // interrupted damage. A decline only removes the copy from this run.
    pub(crate) sacrifices: Vec<crate::servers::Site>,
    // Terminal effects leave the interrupted run window on the table.
    pub(crate) lost_in_window: Option<Phase>,
    pub(crate) fired_subroutine: bool,
    pub(crate) ryo_trash: bool,
    pub(crate) breached_target: bool,
    // One hosting replacement per physical Heliamphora in this breach.
    pub(crate) helia_used: Vec<usize>,
    pub(crate) fire: Option<(CardId, usize)>,
    pub(crate) standalone: bool,
    // An off-run breach can suspend the original run's final consequences.
    pub(crate) suspended: Option<Box<Run>>,
    // Détente and Deep Dive use the access queue for reactions and
    // payments without creating a run or breach in the player's view.
    pub(crate) outside_run: bool,
    // The active Flagship still limits the breach after the Runner trashes
    // it. Its own physical copy is exempt from the one-other-card limit.
    pub(crate) flagship: Option<u32>,
    // A scored Transport Monopoly may prevent success in any paid run
    // window, even if the run ends before reaching the server.
    pub(crate) no_success: bool,
    pub(crate) pass_click: Option<usize>,
    pub(crate) pending_grid: Option<u32>,
    pub(crate) ended: bool,
    pub(crate) withdrawal: bool,
    pub(crate) shred_used: bool,
    pub(crate) interrupt: Option<&'static str>,
    // Printed types accessed from Archives, even if the physical copy
    // leaves Archives before the run-end reaction.
    pub(crate) charm: Vec<CardId>,
    // Overclock remains in play during run-end reactions. Its last printed
    // counter stays visible after the credits cease to be spendable.
    pub(crate) expired_event_credits: Option<i16>,
    pub slot: Option<usize>,
    // The upgrade is already in Archives, but the public access remains
    // suspended until its forced encounter returns to the breach.
    pub(crate) ganked: Option<CardId>,
    pub remaining: Vec<usize>,
    pub total: usize,
    pub index: usize,
    pub encounter: Option<crate::encounter::Encounter>,
    // The inner ice has left play, but its paid window can still be open.
    // Keep Konjin off the live board overlay until both players pass.
    pub(crate) suspended_konjin: Option<(u32, Box<crate::encounter::Encounter>)>,
    // After a Baklan derez, the closed encounter still supplies settled
    // rows during movement. Never offer breaker actions from this snapshot.
    pub(crate) baklan_rows: Option<Box<(u32, crate::encounter::Encounter)>>,
    // A self-trash removes the ICE immediately, but boosts on the rig
    // survive its nested choices and the rest of the priority window.
    pub(crate) displaced_boosts: Vec<i16>,
    // The current approach, including movement. A removed card no longer
    // has a public board address even when another ice takes its old slot.
    pub(crate) approached_ice: Option<u32>,
    pub(crate) replacement_ice: Option<crate::corp::yagi::Replacement>,
    // Backup Plan marks a physical installation, not a title or server slot.
    pub(crate) last_ice: Option<u32>,
    pub(crate) retry_ice: Option<u32>,
    // The unique GameDragon Pro can retain boosts on only one breaker.
    pub(crate) retained_boost: i16,
    pub(crate) brasilia: Option<crate::approach::brasilia::State>,
    pub(crate) mitra: Option<crate::approach::mitra::Prompt>,
    pub(crate) vacated: bool,
    pub(crate) ob_rez: Option<crate::identity::ob::Offer>,
    pub(crate) window_target: Option<u32>,
    // Payment is complete while an outside-pool spend trigger is resolving.
    paid_access: bool,
    approach_order: Vec<crate::servers::Site>,
    pub root: bool,
    // Pinhole Threading accesses one other root without breaching it.
    // Run-end effects and the successful server still use `server`.
    pub(crate) other_root: Option<&'static str>,
    // Eru attacks Archives but opens an ordinary R&D breach, including its root.
    pub(crate) breach_server: Option<&'static str>,
    // A trashed Mahkota keeps modifying trash costs at its server during this run.
    removed_grid: Option<&'static str>,
    // An active Tucana trashed during access retains a snapshot through
    // this run. The old root slot can already point at a different card.
    pub(crate) removed_tucana: Vec<RetainedGrid>,
    removed_daniela: Option<&'static str>,
    pub(crate) roots: Vec<usize>,
    pub(crate) central: usize,
    // Unused HQ accesses beyond the current number of unvisited cards.
    // A recovery or draw during this breach may make them available.
    deferred_hq: usize,
    pub(crate) broke: bool,
    hidden: Vec<usize>,
    // Visibility follows physical copies independently of the remaining
    // random targets. Only a completed selection grants knowledge.
    pub(crate) accessed_hq: Vec<(usize, CardId)>,
    stolen: bool,
    pub(crate) stolen_focus: Option<CardId>,
    /// Scored agenda and deferred Gourmand draw during an access trash.
    pub(crate) trend: Option<(CardId, bool)>,
    // CR 7.4.6a. The Runner chooses without seeing the new root card.
    pub(crate) include_root: bool,
    // A retained Tranquility in that same root waits for the answer.
    pub(crate) include_grid: Option<usize>,
    // Rezzed asset in Archives, still being accessed while its Corp
    // controller orders or resolves its payout. Gourmand draws only after
    // the entire trash window, including damage reactions.
    trash_reward: Option<TrashReward>,
    // HQ card chosen for Vaporframe. The accessed card remains in Archives.
    pub(crate) vaporframe: Option<usize>,
    pub(crate) recovering: bool,
    pub(crate) protected: Vec<CardId>,
    pub(crate) no_break: Vec<usize>,
    // Each paid Tsarevna keeps its own one-break limit for the entire run.
    // The restriction follows the copy when a different ice leaves the row.
    pub(crate) restricted_ice: Vec<u32>,
    // Store each affected physical copy per ezaM activation. A later install
    // at the same position cannot inherit a previous piece's bonus.
    pub(crate) boosted_ice: Vec<u32>,
    // Thunderbolt grants one additional row per rez to that physical
    // installation until this run ends, including repeat encounters.
    pub(crate) thunderbolt: Vec<u32>,
    // Starlit Knight snapshots the tag count on each encounter. Keep its
    // grants for this physical installation, even after moving inward.
    pub(crate) starlit: Vec<(u32, u8)>,
    pub(crate) thunder_order: Option<crate::approach::ThunderOrder>,
    pub(crate) weakened_ice: Vec<u32>,
    pub(crate) access_lock: bool,
    pub(crate) approached: bool,
    pub(crate) adrian: Option<bool>,
    amaze: bool,
    pub(crate) ending_tags: bool,
}

impl Run {
    pub(crate) fn event_balance(&self) -> i16 {
        self.credits - self.publicity
    }
    pub(crate) fn thunderbolt_rows(&self, instance: u32) -> u8 {
        self.thunderbolt.iter().filter(|&&x| x == instance).count() as u8
    }
    pub(crate) fn extra_rows(&self, instance: u32) -> u8 {
        self.thunderbolt_rows(instance)
            + self
                .starlit
                .iter()
                .filter_map(|&(host, n)| (host == instance).then_some(n))
                .sum::<u8>()
    }
    pub(crate) fn strength_bonus(&self, instance: u32) -> i16 {
        self.boosted_ice.iter().filter(|&&x| x == instance).count() as i16
            - 6 * self.weakened_ice.iter().filter(|&&x| x == instance).count() as i16
    }

    pub(crate) fn access_server(&self) -> &'static str {
        self.other_root
            .or(self.breach_server)
            .unwrap_or(self.server)
    }

    fn steal_grip(&self, g: &Game) -> usize {
        let server = if g.effect.aside_access {
            "rd"
        } else {
            self.access_server()
        };
        2 * (usize::from(self.removed_daniela == Some(server))
            + usize::from(crate::servers::roots::active(
                g,
                Some(server),
                "daniela_jorge_inacio",
            )))
    }

    pub(crate) fn trash_grip(&self, g: &Game) -> usize {
        if self.root
            && self.slot.is_some_and(|i| {
                let site = (self.access_server(), false, i);
                g.servers.get(site).is_some_and(|p| {
                    p.rezzed
                        && card(p.id).id == "daniela_jorge_inacio"
                        && !crate::rig::fire::blank(g, site.0)
                })
            })
        {
            2
        } else {
            0
        }
    }

    fn cannot_steal_or_trash(&self, id: CardId) -> bool {
        self.access_lock || self.protected.contains(&id)
    }
    pub fn seen_hq(&self, i: usize, id: CardId) -> bool {
        !self.ended && self.access_server() == "hq" && self.accessed_hq.contains(&(i, id))
    }

    pub(crate) fn leave_hq(&mut self, hand: &[usize]) {
        if self.access_server() != "hq" || hand.is_empty() {
            return;
        }
        // Rebase once for a simultaneous move. Printed IDs can repeat.
        let rebase = |i: &mut usize| {
            if hand.contains(i) {
                return false;
            }
            *i -= hand.iter().filter(|&&slot| slot < *i).count();
            true
        };
        self.accessed_hq.retain_mut(|(i, _)| rebase(i));
        if !self.hidden.is_empty() {
            self.hidden.retain_mut(rebase);
            if self.flagship.is_none() {
                self.deferred_hq += self.central.saturating_sub(self.hidden.len());
            }
            self.central = self.central.min(self.hidden.len());
        }
        if !self.root
            && let Some(i) = &mut self.slot
            && !rebase(i)
        {
            self.slot = None;
        }
    }
    pub(crate) fn add_hidden_hq(&mut self, added: std::ops::Range<usize>) {
        if self.access_server() == "hq" {
            self.hidden.extend(added);
        }
    }

    /// Sabotage after an access can change the next legal targets. Preserve
    /// the already-accessed HQ copies by index, even across duplicate prints.
    pub(crate) fn sabotage(
        &mut self,
        hand: &[usize],
        deck: usize,
        archives: std::ops::Range<usize>,
        left: usize,
    ) {
        match self.access_server() {
            "archives" => {
                // Reactions still display the current card's access count.
                // next() recounts the new Archives options between cards.
                self.remaining.extend(archives);
            }
            "hq" => self.leave_hq(hand),
            "rd" => {
                self.central_draw(0..deck, left);
            }
            _ => {}
        }
    }

    /// Accesses count opportunities, not a snapshot of the original top cards.
    /// Return true if the draw also moved the card being accessed out of R&D.
    pub(crate) fn central_draw(&mut self, added: std::ops::Range<usize>, left: usize) -> bool {
        if self.access_server() != "rd" {
            self.add_hidden_hq(added);
            return false;
        }
        let n = added.len();
        let first = self.hidden.first().copied().unwrap_or(0).saturating_sub(n);
        self.hidden.clear();
        self.hidden.extend(first..(first + self.central).min(left));
        self.central = self.hidden.len();
        if !self.root
            && let Some(i) = self.slot
        {
            self.slot = i.checked_sub(n);
            return self.slot.is_none();
        }
        false
    }
    pub(crate) fn ordering_reward(&self) -> bool {
        matches!(
            self.trash_reward.map(|r| r.stage),
            Some(TrashStage::Order(_) | TrashStage::OrderPower { .. })
        )
    }

    pub fn focused(&self, g: &Game) -> Option<CardId> {
        if let Some(reward) = self.trash_reward {
            return Some(reward.id);
        }
        let i = self.slot?;
        if g.effect.aside_access {
            return g.effect.aside.get(i).copied();
        }
        if self.root {
            return g
                .servers
                .get((self.access_server(), false, i))
                .map(|p| p.id);
        }
        match self.access_server() {
            "hq" => g.deal.corp.hand.get(i).copied(),
            "rd" => g.deal.corp.deck.get(i).copied(),
            _ => g.discard[0].get(i).copied(),
        }
    }

    /// Audience is fixed at the start of access, before a steal moves the
    /// agenda. Cards set aside from R&D are already outside the deck.
    pub(crate) fn deck_access(&self, g: &Game) -> bool {
        self.access_server() == "rd" && !self.root && !g.effect.aside_access
    }

    pub(crate) fn counted_access(&self, g: &Game) -> bool {
        !self.outside_run
            && self.other_root.is_none()
            && self.flagship.is_none()
            && !g.effect.aside_access
    }

    pub(crate) fn visible_access(&self, g: &Game) -> Option<CardId> {
        let id = self
            .ganked
            .or(self.stolen_focus)
            .or_else(|| self.focused(g))?;
        // Only reveal an R&D access to the Corp at an explicit reveal prompt.
        if g.side == Side::Corp
            && self.deck_access(g)
            && !matches!(
                card(id).id.as_str(),
                "behold"
                    | "byte"
                    | "mavirus"
                    | "increased_drop_rates"
                    | "ganked"
                    | "nightmare_archive"
                    | "esca"
            )
        {
            return None;
        }
        Some(id)
    }
}

pub(crate) fn event_slot(g: &Game) -> usize {
    g.run
        .as_ref()
        .and_then(|r| r.event_slot)
        .unwrap_or_else(|| {
            g.servers
                .removed
                .iter()
                .filter(|&&id| card(id).side == Side::Runner)
                .count()
        })
}

pub(crate) fn other_cards(g: &Game, side: Side) -> impl Iterator<Item = CardId> + '_ {
    let removed = &g.servers.removed;
    let (early, late) = removed.split_at(g.delayed.lockdown_slot.unwrap_or(removed.len()));
    let settled = early
        .iter()
        .copied()
        .chain(g.delayed.lockdown)
        .chain(late.iter().copied())
        .filter(move |&id| card(id).side == side);
    let slot = if side.is_corp() {
        g.delayed.commandment_slot.unwrap_or(removed.len() + 1)
    } else {
        event_slot(g)
    };
    settled
        .clone()
        .take(slot)
        .chain(
            g.delayed
                .operation_parents
                .iter()
                .map(|&(id, _)| id)
                .chain(g.resolving)
                .chain(g.effect.recovered)
                .filter(move |&id| card(id).side == side),
        )
        .chain(settled.skip(slot))
        .chain(
            g.effect
                .revealed
                .iter()
                .copied()
                .filter(move |_| !side.is_corp()),
        )
        .chain(
            g.effect
                .aside
                .iter()
                .copied()
                .filter(move |_| side.is_corp()),
        )
}

pub fn initiate(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let server = a.server.ok_or("Missing run target")?;
    if !crate::servers::roots::can_run(g, server) {
        return Err("Unsupported prohibited remote from run effect");
    }
    // A basic run opts in to its printed price directly. A run originating
    // in a played event can still be declined after the event resolves.
    let fee = crate::identity::run_cost(g, server);
    if fee > 0 && (g.resolving.is_some() || g.rig.fire_start.is_some()) {
        // Overclock is funded before the run offer. Its credits become
        // spendable during the run, after paying to initiate it.
        if g.resolving.is_some_and(|id| card(id).id == "overclock") {
            g.effect.credits = 5;
        }
        g.effect.event_toll = Some(server);
        g.phase = Phase::Effect;
        return Ok(());
    }
    accepted_toll(g, server)
}

pub(super) fn accepted_toll(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    begin(g, server, false)
}

fn begin(g: &mut Game, server: &'static str, free: bool) -> Result<(), &'static str> {
    let s = g
        .servers
        .iter()
        .find(|s| s.id == server)
        .ok_or("Unknown server")?;
    let position = s.ice.len();
    let credits = match g.resolving.map(|id| card(id).id.as_str()) {
        Some("overclock") => 5,
        Some("concerto" | "aircheck" | "trick_shot") => g.effect.credits,
        _ => 0,
    };
    let alarm = g
        .rig
        .run_source
        .is_some_and(|i| card(g.rig.pieces[i].id).id == "alarm_clock");
    if !alarm
        && g.resolving.is_none()
        && g.rig.fire_start.is_none()
        && !std::mem::take(&mut g.rig.eru_cost)
    {
        g.clicks[1] -= 1;
    }
    if !free {
        g.clicks[1] = g.clicks[1]
            .checked_sub(crate::servers::roots::run_clicks(g, server))
            .ok_or("Cannot pay Cold Site Server clicks")?;
        let fee = crate::identity::run_cost(g, server);
        // Concerto, Trick Shot and Overclock fund the run only after
        // initiation. Aircheck freezes the pool and needs its own payment.
        if fee > 0
            && (g.credits[1] < fee || g.resolving.is_some_and(|id| card(id).id == "aircheck"))
        {
            return Err("Unsupported identity run fee payment");
        }
        g.credits[1] -= fee;
    }
    g.rig.note_run(server);
    g.run = Some(Run {
        server,
        position,
        event_slot: g.resolving.map(|_| event_slot(g)),
        fire: g.rig.fire_start.take(),
        credits: credits + i16::from(g.bad_pub),
        publicity: i16::from(g.bad_pub),
        ..Run::default()
    });
    g.phase = Phase::Initiation;
    crate::servers::roots::run_start(g)?;
    if g.winner.is_some() {
        g.run.as_mut().unwrap().lost_in_window = Some(Phase::Initiation);
        return Ok(());
    }
    crate::rig::run_start(g)?;
    // Game::apply drains the Corp queue only after the active Runner's
    // reactions, including any optional charge, give back initiation.
    Ok(())
}

pub(crate) fn sync_start(g: &mut Game) -> Result<(), &'static str> {
    if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 4 {
        g.effect.sync = true;
        g.phase = Phase::Effect;
    } else {
        g.effect.sync_tag = crate::identity::take_tag(g)?;
    }
    Ok(())
}

/// A remote disappears as soon as its last installed card leaves. Keep the
/// run alive through the paid ability, nested choices and both passes (CR
/// 8.5.8). Outside priority, check after the resolving effect has returned.
pub(crate) fn finish_if_vanished(g: &mut Game) -> bool {
    let server = g.run.as_ref().unwrap().server;
    if !server.starts_with("remote") || g.servers.iter().any(|s| s.id == server) {
        return false;
    }
    g.side = Side::Runner;
    g.passed = false;
    finish(g);
    true
}

pub(crate) fn finish(g: &mut Game) {
    if g.run.as_ref().is_some_and(|r| r.standalone) {
        // A click ability can start a breach outside a run. The access
        // queue is shared, but this is not a new run-end timing window.
        g.run = g.run.take().unwrap().suspended.map(|outer| *outer);
        if g.run.is_some() {
            finish(g);
        } else {
            crate::effects::finish(g);
        }
        return;
    }
    g.servers.subscriptions.clear();
    if let Some(r) = &mut g.run
        && !r.ended
    {
        if g.identity
            .agendas
            .sisyphus
            .iter()
            .any(|(_, used)| used.is_none())
        {
            r.interrupt = Some("Unsupported run end during simultaneous Sisyphus reactions");
            return;
        }
        match g.resolving.map(|id| card(id).id.as_str()) {
            Some("shred") if !r.successful && !r.withdrawal && !r.shred_used => {
                // A Corp stop must resolve the reveal/trash decision first.
                r.interrupt = Some("Unsupported Shred end-run payment");
                return;
            }
            _ => {}
        }
    }
    crate::encounter::complete_fire(g);
    crate::encounter::encounter_end(g);
    // An end-the-run effect skips movement. Encounter boosts still expire
    // before any run-end choice, except those GameDragon retains for the run.
    if g.run.as_ref().is_some_and(|r| r.encounter.is_some()) {
        crate::breakers::pass_ice(g);
    }
    if let Some(r) = &mut g.run {
        r.displaced_boosts.clear();
        if r.ganked.take().is_some() {
            r.encounter = None;
        }
        if g.resolving.is_some_and(|id| {
            matches!(
                card(id).id.as_str(),
                "overclock" | "concerto" | "aircheck" | "trick_shot"
            )
        }) {
            let balance = r.event_balance();
            g.effect.credits = *r.expired_event_credits.get_or_insert(balance);
        }
        r.credits = 0;
        r.publicity = 0;
        r.ended = true;
    }
    if crate::rig::run_end(g) {
        return;
    }
    if g.run.as_ref().is_some_and(|r| r.amaze && r.stolen) {
        g.run.as_mut().unwrap().ending_tags = true;
        if crate::identity::amaze_tags(g) {
            return;
        }
    }
    complete_end(g);
}

pub(crate) fn complete_end(g: &mut Game) {
    crate::breakers::finish(g);
    if let Some(first) = g.rig.pending_zahya.take() {
        g.run = Some(*first);
        g.rig.ending_run = true;
        crate::identity::ask_zahya(g);
        return;
    }
    g.run = None;
    if g.resolving.is_some_and(|id| card(id).id == "direct_access") {
        g.side = Side::Runner;
        g.effect.direct = true;
        g.phase = Phase::Effect;
        return;
    }
    crate::effects::finish(g);
}

pub(crate) fn second_run(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    if g.run
        .as_ref()
        .is_none_or(|r| !r.ended || (r.amaze && r.stolen))
    {
        return Err("Unsupported suspended run before second remote");
    }
    crate::rig::close_first(g)?;
    crate::breakers::finish(g);
    let previous = g.run.take().unwrap();
    g.effect.again = true;
    if g.resolving
        .is_some_and(|id| card(id).id == "always_have_a_backup_plan")
    {
        // The retry skips all run tolls and restrictions, but it is a new
        // run, including bad publicity credits and start-of-run triggers.
        begin(g, previous.server, true)?;
        if let Some(r) = &mut g.run {
            r.retry_ice = previous.last_ice;
        }
        return Ok(());
    }
    initiate(
        g,
        Action {
            kind: "run",
            server: Some(server),
            ..Default::default()
        },
    )
}

fn choose(g: &mut Game, index: usize) -> Result<(), &'static str> {
    if crate::rig::breach_tools::host(g, index)? {
        return Ok(());
    }
    choose_without_host(g, index)
}

pub(crate) fn choose_without_host(g: &mut Game, index: usize) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    r.root = index < r.roots.len();
    r.slot = Some(if r.root {
        let i = r.roots.remove(index);
        let p = g.servers.get_mut((r.access_server(), false, i)).unwrap();
        p.seen = true;
        i
    } else if r.access_server() == "archives" {
        r.remaining.remove(index - r.roots.len())
    } else {
        r.central -= 1;
        let i = if r.access_server() == "hq" {
            if let Some(trace) = &mut g.samples {
                trace.push(r.hidden.len())
            }
            g.deal.chance.random(r.hidden.len())
        } else {
            0
        };
        r.hidden.remove(i)
    });
    let id = g
        .run
        .as_ref()
        .unwrap()
        .focused(g)
        .ok_or("Invalid access target")?;
    let r = g.run.as_mut().unwrap();
    if !r.root && r.access_server() == "hq" && !g.effect.aside_access {
        r.accessed_hq.push((r.slot.unwrap(), id));
    }
    if let Some(instance) = r.flagship {
        let root = &g.servers.iter().find(|s| s.id == r.server).unwrap().root;
        if !r.root || root[r.slot.unwrap()].instance != instance {
            r.roots.retain(|&k| root[k].instance == instance);
            r.central = 0;
        }
    }
    if !r.root
        && r.server == "archives"
        && g.resolving.is_some_and(|e| card(e).id == "charm_offensive")
        && matches!(card(id).kind, Kind::Ice | Kind::Asset | Kind::Upgrade)
        && !r.charm.contains(&id)
    {
        r.charm.push(id);
    }
    r.index += 1;
    g.identity.accessed = true;
    g.phase = Phase::Access;
    breach_cards::on_access(g, id)
}

pub(crate) fn next(g: &mut Game) -> Result<(), &'static str> {
    if g.servers.divest.is_some() {
        return crate::servers::roots::resume_divest(g);
    }
    if !g.servers.power_triggers.is_empty() {
        return crate::servers::roots::rewards::resume(g, Side::Runner);
    }
    if std::mem::take(&mut g.identity.after_steal) {
        g.identity.power += 1;
    }
    let r = g.run.as_mut().unwrap();
    if g.effect.aside_access && r.outside_run {
        let remaining = r.slot;
        crate::effects::finish_dive(g, remaining);
        return Ok(());
    }
    r.slot = None;
    r.stolen_focus = None;
    if g.effect.aside_access {
        crate::effects::finish_aside(g);
        return Ok(());
    }
    if r.other_root.take().is_some() {
        finish(g);
        return Ok(());
    }
    if r.deferred_hq > 0 {
        // The current access keeps its original total through its reactions.
        // Recount only as the next access is offered.
        let remaining = r.central + r.deferred_hq;
        r.central = remaining.min(r.hidden.len());
        r.deferred_hq = remaining - r.central;
    }
    if r.flagship.is_none() {
        // Access candidates are refreshed between cards. Hermes can
        // remove a pending root during the prior card's steal reactions.
        r.total = r.index + r.roots.len() + r.remaining.len() + r.central;
    }
    match r.remaining.len() + r.roots.len() + usize::from(r.central > 0) {
        0 => finish(g),
        1 => return choose(g, 0),
        _ => g.phase = Phase::SelectAccess,
    }
    Ok(())
}

// Approach-server triggers are ordered before testing the optional price.
// Consume the selected source even if the Corp cannot pay for Anoetic Void.
fn approach_effect(g: &mut Game, index: usize) -> Result<bool, &'static str> {
    let site = g.run.as_mut().unwrap().approach_order.remove(index);
    g.side = Side::Runner;
    g.phase = Phase::Toll;
    match card(g.servers.get(site).ok_or("Missing approach source")?.id)
        .id
        .as_str()
    {
        "anoetic_void" => crate::servers::roots::anoetic(g, site),
        "nanisivik_grid" => crate::servers::roots::nanisivik::offer(g, site),
        "cayambe_grid" => {
            crate::servers::roots::cayambe(g)?;
            Ok(true)
        }
        "manegarm_skunkworks" => Ok(true),
        _ => Err("Unknown approach trigger"),
    }
}

pub(crate) fn breach(g: &mut Game) -> Result<(), &'static str> {
    // The approach-server priority window is still on Archives.
    if g.resolving
        .is_some_and(|id| card(id).id == "maintenance_access")
    {
        let run = g.run.as_mut().unwrap();
        if run.server == "archives" {
            run.server = "hq";
        }
    }
    let server = g.run.as_ref().unwrap().server;
    let blank = crate::rig::fire::blank(g, server);
    if !blank
        && !g.run.as_ref().unwrap().approached
        && g.phase != Phase::Toll
        && g.phase != Phase::RootChoice
    {
        if crate::servers::roots::approach_psi(g)? {
            return Ok(());
        }
        let s = g.servers.iter().find(|s| s.id == server).unwrap();
        for (i, p) in s.root.iter().enumerate() {
            if p.rezzed
                && matches!(
                    card(p.id).id.as_str(),
                    "anoetic_void" | "manegarm_skunkworks" | "cayambe_grid" | "nanisivik_grid"
                )
            {
                g.run
                    .as_mut()
                    .unwrap()
                    .approach_order
                    .push((server, false, i));
            }
        }
    }
    while !g.run.as_ref().unwrap().approach_order.is_empty() {
        if g.run.as_ref().unwrap().approach_order.len() > 1 {
            g.side = Side::Corp;
            g.phase = Phase::Toll;
            return Ok(());
        }
        if approach_effect(g, 0)? {
            return Ok(());
        }
    }
    let s = g.servers.iter().find(|s| s.id == server).unwrap();
    let r = g.run.as_mut().unwrap();
    r.roots.extend(0..s.root.len());
    // This persistent run-end consequence depends on stealing, even on
    // a breach where Flagship prevented the run being declared successful.
    r.amaze = !blank
        && s.root
            .iter()
            .any(|p| p.rezzed && card(p.id).id == "amaze_amusements");
    if !blank
        && let Some(active) = s
            .root
            .iter()
            .find(|p| p.rezzed && card(p.id).id == "flagship")
    {
        r.flagship = Some(active.instance);
        r.no_success = true;
    }
    if r.no_success {
        r.central = 1;
        // Reaching the server still causes a breach. Only the success
        // window and the effects conditional on success are skipped.
        return crate::effects::breach::begin(g);
    }
    let mut n = 1 + g.rig.bonus_access();
    if matches!(server, "hq" | "rd") && g.resolving.is_some_and(|id| card(id).id == "jailbreak") {
        n += 1;
    }
    g.run.as_mut().unwrap().central = n;
    g.run.as_mut().unwrap().successful = true;
    g.success = true;
    crate::rig::success(g, server)?;
    crate::servers::roots::success(g, server)?;
    if matches!(
        g.phase,
        Phase::Trigger | Phase::Effect | Phase::RigChoice | Phase::Identity
    ) {
        return Ok(());
    }
    after_success(g)
}

pub(crate) fn after_success(g: &mut Game) -> Result<(), &'static str> {
    // The active Runner resolves their entire queue before Corp triggers.
    // This continuation can be entered again after an interrupted choice.
    if std::mem::take(&mut g.run.as_mut().unwrap().quest_payout) {
        g.credits[1] += 2;
    }
    crate::servers::roots::collect_sacrifices(g)?;
    if crate::servers::roots::next_central(g)? {
        return Ok(());
    }
    after_sacrifice(g)
}

pub(crate) fn after_sacrifice(g: &mut Game) -> Result<(), &'static str> {
    if crate::servers::roots::next_sacrifice(g)? || crate::servers::roots::success_psi(g)? {
        return Ok(());
    }
    if crate::identity::on_success(g) {
        return Ok(());
    }
    if g.delayed.manifold == Some(g.run.as_ref().unwrap().server)
        && g.delayed
            .lockdown
            .is_some_and(|id| card(id).id == "hyoubu_precog_manifold")
    {
        return crate::effects::manifold(g, crate::encounter::psi::Bid::Corp);
    }
    after_manifold(g)
}

pub(crate) fn after_manifold(g: &mut Game) -> Result<(), &'static str> {
    if crate::identity::argus(g).is_some() {
        let server = g.run.as_ref().unwrap().server;
        if g.servers
            .iter()
            .any(|s| s.id == server && !s.ice.is_empty())
        {
            crate::encounter::reactions::meat(g, 2, crate::encounter::Resume::Argus)?;
            if g.winner.is_some() || g.phase == Phase::Damage {
                return Ok(());
            }
        }
    }
    after_argus(g)
}

pub(crate) fn after_argus(g: &mut Game) -> Result<(), &'static str> {
    // When Argus was selected before the identity, keep its original face
    // through every damage reaction. A flatline never reaches this point.
    if !g.run.as_ref().unwrap().central_order.is_empty() {
        if crate::identity::argus(g).is_none() || g.run.as_ref().unwrap().central_order != [None] {
            return Err("Unsupported remaining central reactions after Argus");
        }
        crate::servers::roots::utility::resolve_central(g, None)?;
    }
    // With Argus chosen first, damage can flatline the Runner before this payout.
    crate::identity::pay_quest(g);
    if crate::rig::breach_tools::replace(g)? {
        return Ok(());
    }
    after_cataloguer(g)
}

pub(crate) fn after_cataloguer(g: &mut Game) -> Result<(), &'static str> {
    if crate::rig::replacement::begin(g)? || crate::effects::before_breach(g)? {
        return Ok(());
    }
    if g.resolving
        .is_some_and(|id| card(id).id == "pinhole_threading")
    {
        // The replacement still consumes the breach when Adrian Seis
        // restricts access to itself. No card in another root is eligible.
        let run = g.run.as_ref().unwrap();
        let server = run.server;
        if run.adrian != Some(true)
            && g.servers
                .iter()
                .any(|s| s.id != server && !s.root.is_empty())
        {
            g.phase = Phase::Effect;
            return Ok(());
        }
        // Replacement cancels this breach even when no other root exists.
        finish(g);
        return Ok(());
    }
    crate::effects::breach::begin(g)
}

pub(crate) fn pinhole_targets(g: &Game, out: &mut Vec<Action>) {
    let attacked = g.run.as_ref().unwrap().server;
    for s in g.servers.iter().filter(|s| s.id != attacked) {
        for (i, p) in s.root.iter().enumerate() {
            out.push(Action {
                kind: "select",
                purpose: Some("access"),
                id: (p.rezzed || p.faceup()).then_some(p.id),
                site: Some((s.id, false, i)),
                ..Default::default()
            });
        }
    }
}

pub(crate) fn pinhole_select(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut legal = vec![];
    pinhole_targets(g, &mut legal);
    if !legal.contains(&a) {
        return Err("Invalid Pinhole Threading target");
    }
    let (server, _, slot) = a.site.unwrap();
    let r = g.run.as_mut().unwrap();
    r.other_root = Some(server);
    r.roots.clear();
    r.roots.push(slot);
    r.central = 0;
    choose(g, 0)
}

pub(crate) fn direct_hq(g: &mut Game) -> Result<(), &'static str> {
    let n = g.deal.corp.hand.len();
    if n == 0 || g.run.is_some() {
        return Err("Invalid direct access from HQ");
    }
    if let Some(trace) = &mut g.samples {
        trace.push(n);
    }
    let slot = g.deal.chance.random(n);
    direct_access(g, "hq", slot, g.deal.corp.hand[slot])
}

pub(crate) fn direct_access(
    g: &mut Game,
    server: &'static str,
    slot: usize,
    id: CardId,
) -> Result<(), &'static str> {
    if g.run.is_some() {
        return Err("Nested off-run access");
    }
    g.run = Some(Run {
        server,
        standalone: true,
        outside_run: true,
        slot: Some(slot),
        index: 1,
        ..Default::default()
    });
    g.identity.accessed = true;
    g.phase = Phase::Access;
    breach_cards::on_access(g, id)
}

pub(crate) fn standalone_rd(g: &mut Game) -> Result<(), &'static str> {
    standalone_breach(g, "rd")
}

pub(crate) fn follow_up_hq(g: &mut Game) -> Result<(), &'static str> {
    if g.run.as_ref().is_none_or(|r| !r.ended || r.standalone) {
        return Err("Invalid Virtuoso follow-up");
    }
    standalone_breach(g, "hq")
}

fn standalone_breach(g: &mut Game, server: &'static str) -> Result<(), &'static str> {
    let target = g.servers.iter().find(|s| s.id == server).unwrap();
    if target
        .root
        .iter()
        .any(|p| p.rezzed && matches!(card(p.id).id.as_str(), "flagship" | "adrian_seis"))
    {
        return Err("Unsupported restricted standalone breach");
    }
    g.run = Some(Run {
        server,
        suspended: g.run.take().map(Box::new),
        standalone: true,
        central: 1,
        roots: (0..target.root.len()).collect(),
        ..Run::default()
    });
    crate::effects::breach::begin(g)
}

pub(crate) fn begin_access(g: &mut Game) -> Result<(), &'static str> {
    let run = g.run.as_mut().unwrap();
    run.breached_target |= run.access_server() == run.server;
    if crate::rig::tags::access(g) {
        return Ok(());
    }
    access_counted(g)
}

pub(crate) fn access_counted(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    if matches!(r.access_server(), "hq" | "rd") {
        r.central += std::mem::take(&mut g.rig.next_main);
    }
    let n = r.central;
    r.hidden.clear();
    r.deferred_hq = 0;
    r.accessed_hq.clear();
    match r.access_server() {
        "hq" => r.hidden.extend(0..g.deal.corp.hand.len()),
        "rd" => r.hidden.extend(0..g.deal.corp.deck.len().min(n)),
        "archives" => {
            let flipped = g.archives_public.iter().filter(|&&public| !public).count();
            g.archives_public.fill(true);
            if flipped >= 2 && g.rig.pieces.iter().any(|p| card(p.id).id == "nurse_hanh") {
                g.deal.draw(false, 2)?;
            }
            r.remaining.extend(0..g.discard[0].len());
        }
        _ => {}
    }
    r.central = r.hidden.len().min(n);
    if r.adrian == Some(true) {
        r.central = 0;
        r.remaining.clear();
    }
    if r.flagship.is_some() {
        r.central = r.central.min(1);
        r.total = 0;
    } else {
        if r.access_server() == "hq" && r.adrian != Some(true) {
            r.deferred_hq = n - r.central;
        }
        r.total = r.remaining.len() + r.roots.len() + r.central;
    }
    next(g)
}

fn trash_cost(g: &Game, r: &Run, p: &crate::catalog::Card) -> Option<i16> {
    let mut amount = i16::from(p.trash?);
    if r.root
        && p.kind == Kind::Asset
        && (r.removed_grid == Some(r.access_server())
            || crate::servers::roots::active(g, Some(r.access_server()), "mahkota_langit_grid"))
    {
        amount += 2;
    }
    if g.rig.pieces.iter().any(|q| card(q.id).id == "demolisher") {
        amount = (amount - 1).max(0);
    }
    Some(amount)
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    let r = g.run.as_ref().unwrap();
    let choice = Action {
        kind: "choice",
        ..Action::default()
    };
    match g.phase {
        Phase::Toll => {
            if g.side == Side::Corp {
                out.extend(r.approach_order.iter().map(|&site| Action {
                    id: Some(g.servers.get(site).unwrap().id),
                    site: Some(site),
                    purpose: Some("order"),
                    trigger: Some("approachServer"),
                    ..choice
                }));
                return;
            }
            if g.rig.funding.is_some() {
                out.extend(crate::rig::credits::choices(g).map(|n| Action {
                    contribution: Some(n),
                    ..choice
                }));
                return;
            }
            let choice = Action {
                purpose: Some("mode"),
                ..choice
            };
            out.push(Action {
                mode: Some("end"),
                ..choice
            });
            if g.clicks[1] >= 2 {
                out.push(Action {
                    mode: Some("click"),
                    click_cost: Some(2),
                    ..choice
                });
            }
            if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 5 {
                out.push(Action {
                    mode: Some("pay"),
                    credit_cost: Some(5),
                    ..choice
                });
            }
        }
        Phase::ApproachIce | Phase::Inward => crate::approach::options(g, out),
        Phase::AccessChoice if g.effect.eye => {
            out.extend(
                g.deal
                    .runner
                    .hand
                    .iter()
                    .enumerate()
                    .map(|(i, &id)| Action {
                        kind: "select",
                        id: Some(id),
                        hand: Some(i),
                        purpose: Some("trash"),
                        ..Default::default()
                    }),
            );
        }
        Phase::AccessChoice if g.rig.carnivore.is_some() => {
            crate::rig::heap::payment_options(g, out)
        }
        Phase::AccessChoice => breach_cards::options(g, out),
        Phase::Funding => {
            if g.rig.shackleton.is_some() {
                out.extend([true, false].map(|answer| Action {
                    answer: Some(answer),
                    ..choice
                }));
                return;
            }
            if !g.rig.spend_order.is_empty() {
                out.extend(crate::rig::credits::triggers(g));
                return;
            }
            for n in crate::rig::credits::choices(g) {
                out.push(Action {
                    contribution: Some(n),
                    ..choice
                });
            }
        }
        Phase::SelectAccess => {
            let choice = Action {
                purpose: Some("access"),
                ..choice
            };
            for &i in &r.roots {
                let site = (r.access_server(), false, i);
                let p = g.servers.get(site).unwrap();
                out.push(Action {
                    id: (p.rezzed || p.faceup()).then_some(p.id),
                    site: Some(site),
                    ..choice
                });
            }
            for &i in &r.remaining {
                out.push(Action {
                    id: g.archives_public[i].then_some(g.discard[0][i]),
                    archives: Some(i),
                    ..choice
                });
            }
            if r.central > 0 {
                out.push(choice)
            }
        }
        Phase::Access => {
            let id = r.focused(g).unwrap();
            let p = card(id);
            let locked = r.cannot_steal_or_trash(id);
            if p.kind == Kind::Agenda && (r.other_root.is_some() || locked) {
                out.push(Action {
                    access: Some("leave"),
                    ..choice
                });
                if !locked {
                    crate::rig::access_abilities(g, out);
                }
            } else if p.kind == Kind::Agenda {
                breach_cards::agenda_options(g, p, out);
                crate::rig::access_abilities(g, out);
            } else {
                out.push(Action {
                    access: Some("leave"),
                    ..choice
                });
                if !locked
                    && (r.root || r.access_server() != "archives")
                    && g.deal.runner.hand.len() >= r.trash_grip(g)
                    && let Some(price) = trash_cost(g, r, p)
                    && crate::rig::credits::money(g, crate::rig::credits::Purpose::Trash) >= price
                {
                    out.push(Action {
                        access: Some("trash"),
                        credit_cost: Some(price),
                        ..choice
                    });
                }
                crate::rig::access_abilities(g, out);
                if locked {
                    // Ansel and Perfect Recall prevent trashing via programs too.
                    // Non-trash abilities such as Cupellation still work.
                    out.retain(|a| a.access != Some("trash"));
                }
            }
        }
        _ => {
            if matches!(g.phase, Phase::Initiation | Phase::ApproachServer) {
                crate::corp::options(g, out);
            } else if g.phase == Phase::Movement {
                crate::servers::roots::paid_options(g, out);
            }
            if g.phase != Phase::Jack {
                crate::rig::priority(g, out);
            }
            out.push(Action {
                kind: "continue",
                ..Action::default()
            });
            if g.phase == Phase::Jack {
                out.push(Action {
                    kind: "jack-out",
                    ..Action::default()
                });
            }
        }
    }
}

// Remove exactly the selected copy and rebase remaining access indices.
// Mandatory interrupts such as Nightmare Archive also move the copy.
fn remove_accessed(g: &mut Game, terminal: bool) -> Result<CardId, &'static str> {
    let r = g.run.as_mut().unwrap();
    let i = r.slot.take().ok_or("Missing access")?;
    if g.effect.aside_access {
        return Ok(g.effect.aside.remove(i));
    }
    let (id, shifted) = if r.root {
        let old = g
            .servers
            .remove_root((r.access_server(), false, i), !terminal);
        g.bad_pub += old.extra.hosted_bad_pub;
        (old.id, &mut r.roots)
    } else {
        match r.access_server() {
            "hq" => {
                r.leave_hq(&[i]);
                return Ok(g.deal.corp.hand.remove(i));
            }
            "rd" => (g.deal.corp.deck.remove(i), &mut r.hidden),
            _ => {
                g.archives_public.remove(i);
                (g.discard[0].remove(i), &mut r.remaining)
            }
        }
    };
    for j in shifted {
        if *j > i {
            *j -= 1;
        }
    }
    Ok(id)
}

fn payment(g: &mut Game, cost: i16, action: Action) -> Result<bool, &'static str> {
    use crate::rig::credits::{self, Purpose};
    if std::mem::take(&mut g.run.as_mut().unwrap().paid_access) {
        return Ok(true);
    }
    let run = g.run.as_ref().unwrap();
    let id = run
        .stolen_focus
        .or_else(|| run.focused(g))
        .ok_or("Missing accessed card")?;
    let purpose = if card(id).kind == Kind::Agenda {
        Purpose::Other
    } else if g.rig.hosting_access.is_some() {
        Purpose::Ability
    } else if g.rig.lampades.is_some() {
        Purpose::StealthProgram
    } else {
        Purpose::Trash
    };
    if !g.rig.spend_order.is_empty() {
        if !credits::triggers(g).any(|a| a.rig == action.rig && a.trigger == action.trigger) {
            return Err("Invalid ordered access payment");
        }
        return credits::ordered(g, action.rig.ok_or("Missing spend source")?);
    }
    let paid = credits::pay(g, purpose, cost, action.contribution)?;
    if g.rig.shackleton.is_some() {
        g.side = Side::Corp;
        g.phase = Phase::Funding;
        return Ok(false);
    }
    if paid && g.rig.spend_order.is_empty() {
        return Ok(true);
    }
    g.phase = Phase::Funding;
    Ok(false)
}

pub(crate) fn paid_access(g: &mut Game) -> Result<(), &'static str> {
    g.run
        .as_mut()
        .ok_or("Missing access after Shackleton")?
        .paid_access = true;
    g.side = Side::Runner;
    g.phase = Phase::Funding;
    apply(
        g,
        Action {
            kind: "choice",
            ..Default::default()
        },
    )
}

fn access(g: &mut Game, action: Action) -> Result<(), &'static str> {
    access_action(g, action, false)
}

pub(crate) fn finish_carnivore(g: &mut Game, slot: usize) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    let trash = Action {
        kind: "choice",
        access: Some("trash"),
        access_rig: Some(slot),
        ..Action::default()
    };
    access_action(g, trash, true)
}

pub(crate) fn finish_eye(g: &mut Game) -> Result<(), &'static str> {
    g.phase = Phase::Access;
    access_action(
        g,
        Action {
            kind: "choice",
            access: Some("trash"),
            access_event: true,
            ..Default::default()
        },
        true,
    )
}

fn access_action(g: &mut Game, action: Action, carnivore: bool) -> Result<(), &'static str> {
    let r = g.run.as_ref().unwrap();
    let id = r.focused(g).ok_or("Invalid access")?;
    let p = card(id);
    if r.cannot_steal_or_trash(id) && matches!(action.access, Some("steal" | "trash")) {
        return Err("Cannot steal or trash this card");
    }
    let tool = action.access_rig;
    if action.access == Some("ability") && action.purpose == Some("host") {
        let k = tool.ok_or("Missing hosting program")?;
        if !g
            .rig
            .pieces
            .get(k)
            .is_some_and(|p| card(p.id).id == "cupellation" && p.cupellation.is_none())
            || p.kind == Kind::Agenda
            || action.credit_cost != Some(1)
        {
            return Err("Invalid Cupellation host");
        }
        // Hosting is not a trash. Pay with the same manual sources as
        // other program abilities and track the physical copy through
        // depletion of a credit source earlier in the rig.
        if r.root
            && g.servers
                .get((r.access_server(), false, r.slot.unwrap()))
                .is_some_and(|q| q.extra.hosted_bad_pub > 0)
        {
            return Err("Unsupported Cupellation hosted publicity");
        }
        g.rig.hosting_access = Some(k);
        if !payment(g, 1, action)? {
            return Ok(());
        }
        let k = g
            .rig
            .hosting_access
            .take()
            .ok_or("Missing Cupellation during payment")?;
        let hosted = remove_accessed(g, false)?;
        g.rig.pieces[k].cupellation = Some(hosted);
        return next(g);
    }
    if (tool.is_some() || action.access_event) && g.phase != Phase::Funding && !carnivore {
        let mut menu = vec![];
        crate::rig::access_abilities(g, &mut menu);
        if action.access != Some("trash") || !menu.contains(&action) {
            return Err("Invalid access trash ability");
        }
    }
    // Pay before the ability, credit sources or their interrupts. A Funding
    // continuation and the second half of a tool payment must never pay twice.
    if !carnivore && g.phase == Phase::Access {
        let count = match action.access {
            Some("trash") => r.trash_grip(g),
            Some("steal") if !r.free_agendas.contains(&id) => r.steal_grip(g),
            _ => 0,
        };
        if count > g.deal.runner.hand.len() {
            return Err("Cannot afford access grip cost");
        }
        for _ in 0..count {
            let n = g.deal.runner.hand.len();
            if let Some(trace) = &mut g.samples {
                trace.push(n);
            }
            let i = g.deal.chance.random(n);
            g.deal.runner.deck.push(g.deal.runner.hand.remove(i));
        }
        if action.access_event {
            g.effect.eye = true;
            g.phase = Phase::AccessChoice;
            return Ok(());
        }
    }
    if !carnivore
        && let Some(k) = tool
        && card(g.rig.pieces[k].id).id == "carnivore"
    {
        return crate::rig::heap::start_payment(g, k);
    }
    let lampades = tool.is_some_and(|k| card(g.rig.pieces[k].id).id == "lampades");
    match action.access {
        Some("leave")
            if p.kind != Kind::Agenda
                || r.cannot_steal_or_trash(id)
                || r.other_root.is_some()
                || breach_cards::extra_cost(g, p) =>
        {
            next(g)
        }
        Some("steal") if p.kind == Kind::Agenda && r.other_root.is_none() => {
            if r.free_agendas.contains(&id) {
                return breach_cards::steal(g, id);
            }
            let fee = breach_cards::steal_fee(g, p);
            if fee > 0 && !payment(g, fee, action)? {
                return Ok(());
            }
            // Combined steal costs count once, after payment reactions finish.
            crate::rig::credits::corp_demand(g, fee);
            match p.id.as_str() {
                "melies_city_luxury_line" => {
                    g.clicks[1] = g.clicks[1]
                        .checked_sub(1)
                        .ok_or("Cannot afford steal click")?;
                }
                "sds_drone_deployment" => {
                    if !g.rig.has_kind(Kind::Program) {
                        return Err("Missing program to steal SDS");
                    }
                    g.phase = Phase::AccessChoice;
                    return Ok(());
                }
                _ => {}
            }
            breach_cards::steal(g, id)
        }
        Some("trash")
            if (p.trash.is_some() || tool.is_some() || action.access_event)
                && (r.root || r.access_server() != "archives") =>
        {
            let plaza = r.root
                && p.id == "public_access_plaza"
                && g.points.iter().any(|&n| n >= 2)
                && g.servers
                    .get((r.access_server(), false, r.slot.unwrap()))
                    .unwrap()
                    .rezzed;
            let daniela = !r.standalone && r.trash_grip(g) != 0;
            let grid = r.root
                && p.id == "mahkota_langit_grid"
                && g.servers
                    .get((r.access_server(), false, r.slot.unwrap()))
                    .unwrap()
                    .rezzed;
            let printed_payout = matches!(
                p.id.as_str(),
                "calvin_b4l3y" | "nanoetching_matrix" | "vaporframe_fabricator"
            );
            let payout = printed_payout
                && r.root
                && g.servers
                    .get((r.access_server(), false, r.slot.unwrap()))
                    .unwrap()
                    .rezzed;
            if lampades {
                // The counter is spent only after all funding reactions. A
                // depleted Toolkit may leave play and shift the source slot.
                g.rig.lampades = tool;
                if !payment(g, p.cost.ok_or("Missing Lampades cost")?, action)? {
                    return Ok(());
                }
                let k = g.rig.lampades.take().ok_or("Missing Lampades")?;
                *g.rig.pieces[k].power.as_mut().unwrap() -= 1;
            } else if let Some(k) = tool {
                if !carnivore {
                    crate::rig::trash_source(g, k);
                }
            } else if !action.access_event && !payment(g, trash_cost(g, r, p).unwrap(), action)? {
                return Ok(());
            }
            let (damage_site, trend) = if g.run.as_ref().unwrap().root {
                first_installed_trash(g)?
            } else {
                (None, None)
            };
            let hostile = damage_site.is_some();
            let r = g.run.as_ref().unwrap();
            if trend.is_some()
                && (payout || p.id == "public_access_plaza" || !g.servers.power_triggers.is_empty())
            {
                return Err("Unsupported simultaneous Aggressive Trendsetting triggers");
            }
            if payout {
                let epiphany = crate::identity::corp(g) == "epiphany_analytica_nations_undivided"
                    && g.identity.corp_used != Some(g.serial);
                if !g.servers.power_triggers.is_empty()
                    || (hostile && (p.id != "nanoetching_matrix" || epiphany))
                {
                    return Err("Unsupported simultaneous trash payout triggers");
                }
            }
            if r.root
                && crate::servers::roots::yakov(g, r.access_server())
                && (hostile || payout || trend.is_some() || p.id == "public_access_plaza")
            {
                return Err("Unsupported simultaneous Yakov trash triggers");
            }
            let r = g.run.as_ref().unwrap();
            if r.root && !r.standalone && p.id == "tucana" {
                let server = r.access_server();
                let site = (server, false, r.slot.unwrap());
                let snapshot = crate::servers::roots::sources(g)
                    .find_map(|(s, card)| (s == site).then(|| card.clone()));
                if let Some(snapshot) = snapshot {
                    g.run.as_mut().unwrap().removed_tucana.push(RetainedGrid {
                        server,
                        copy: snapshot,
                        archive: g.discard[0].len(),
                    });
                }
            }
            remove_accessed(g, false)?;
            let r = g.run.as_mut().unwrap();
            if daniela {
                r.removed_daniela = Some(r.access_server());
            }
            if grid {
                r.removed_grid = Some(r.access_server());
            }
            if r.access_server() == "archives" && r.root && r.other_root.is_none() {
                // Eligible on the next access, after this upgrade's reactions.
                r.remaining.push(g.discard[0].len());
            }
            g.rig.trashed = true;
            // Manual timing offers the intrinsic trash trigger even if
            // Public Access Plaza will not actually give a tag.
            let gourmand = tool.is_some() && !lampades && !carnivore;
            let order = p.id == "public_access_plaza"
                && crate::identity::top::order_plaza(g, id, plaza, gourmand);
            // In manual timing even an inert printed ability is ordered.
            // Reserve the first-trash trigger before begin_trash awards it.
            let order_power = printed_payout && crate::identity::top::power(g);
            if order_power && (hostile || trend.is_some() || !g.servers.power_triggers.is_empty()) {
                return Err("Unsupported simultaneous Epiphany trash triggers");
            }
            let can_pause = !hostile
                && !payout
                && trend.is_none()
                && p.id != "public_access_plaza"
                && g.servers.power_triggers.is_empty()
                && (tool.is_none() || lampades || carnivore);
            crate::identity::begin_trash(g, can_pause)?;
            g.archive(id, true);
            if crate::identity::ordering_trash(g) {
                return pause_trash(g, id);
            }
            if let Some(agenda) = trend {
                let r = g.run.as_mut().unwrap();
                r.stolen_focus = Some(id);
                r.trend = Some((agenda, gourmand));
                g.phase = Phase::AccessChoice;
                g.side = Side::Runner;
                return Ok(());
            }
            let offer = payout
                && (p.id != "vaporframe_fabricator"
                    || crate::servers::roots::utility::installable(g)
                        .next()
                        .is_some());
            if order_power || offer {
                g.run.as_mut().unwrap().trash_reward = Some(TrashReward {
                    id,
                    draw: gourmand,
                    stage: if order_power {
                        TrashStage::OrderPower { offer }
                    } else {
                        damage_site.map_or(TrashStage::Payout, TrashStage::Order)
                    },
                });
                g.phase = Phase::AccessChoice;
                g.side = Side::Corp;
                return Ok(());
            }
            if hostile {
                if order || p.id == "public_access_plaza" {
                    return Err("Unsupported Hostile Architecture trash ordering");
                }
                return breach_cards::hostile(g, id, gourmand);
            }
            if order {
                return Ok(());
            }
            if plaza {
                return plaza_tag(g, id, gourmand, false);
            }
            finish_trash_effects(g, id, gourmand)
        }
        _ => Err("Invalid access action"),
    }
}

/// Snapshot the active copies before moving the target. Hostile Architecture
/// can trigger on itself, and a prior installed trash counts even if all
/// copies were inactive at the time.
fn first_installed_trash(
    g: &mut Game,
) -> Result<(Option<crate::servers::Site>, Option<CardId>), &'static str> {
    if g.servers.installed_trash.replace(g.serial) == Some(g.serial) {
        return Ok((None, None));
    }
    let hostile = {
        let mut sources = crate::servers::roots::sources(g)
            .filter(|(_, p)| card(p.id).id == "hostile_architecture");
        let first = sources.next().map(|(site, _)| site);
        if sources.next().is_some() {
            return Err("Unsupported simultaneous installed trash triggers");
        }
        first
    };
    let mut agendas = g.scored[0]
        .iter()
        .copied()
        .filter(|&id| g.active == Side::Runner && card(id).id == "aggressive_trendsetting");
    let trend = agendas.next();
    if agendas.next().is_some() || (hostile.is_some() && trend.is_some()) {
        return Err("Unsupported simultaneous installed trash triggers");
    }
    if trend.is_some() && g.clicks[1] == 0 {
        g.delayed.next_clicks += 1;
        return Ok((None, None));
    }
    Ok((hostile, trend))
}

pub(crate) fn installed_trash(g: &mut Game) -> Result<bool, &'static str> {
    let (hostile, trend) = first_installed_trash(g)?;
    if trend.is_some() {
        return Err("Unsupported Aggressive Trendsetting prompt during encounter");
    }
    Ok(hostile.is_some())
}

pub(crate) fn plaza_tag(
    g: &mut Game,
    id: CardId,
    draw: bool,
    power: bool,
) -> Result<(), &'static str> {
    if crate::identity::take_tag(g)? {
        let r = g.run.as_mut().ok_or("Missing Plaza breach")?;
        r.slot = None;
        r.stolen_focus = Some(id);
        g.identity.breach_tag = Some(crate::identity::BreachTag::Plaza {
            card: id,
            draw,
            power,
        });
        return Ok(());
    }
    g.identity.power += u8::from(power);
    finish_trash_effects(g, id, draw)
}

pub(crate) fn finish_trash_effects(
    g: &mut Game,
    id: CardId,
    draw: bool,
) -> Result<(), &'static str> {
    // The entire trash event resolves before Gourmand draws.
    if draw {
        if crate::rig::draw::gourmand(g, id)? {
            // Retain the accessed card, not the next card in the vacated slot.
            let run = g.run.as_mut().ok_or("Missing Gourmand breach")?;
            run.slot = None;
            run.stolen_focus = Some(id);
            return Ok(());
        }
        g.deal.draw(false, 1)?;
    }
    after_trash(g, id)
}

pub(crate) fn after_trash(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    crate::identity::access_trash(g)?;
    if crate::identity::ordering_trash(g) {
        return pause_trash(g, id);
    }
    next(g)
}

fn pause_trash(g: &mut Game, id: CardId) -> Result<(), &'static str> {
    let run = g
        .run
        .as_mut()
        .ok_or("Missing access for Runner trash order")?;
    run.slot = None;
    run.stolen_focus = Some(id);
    g.phase = Phase::Identity;
    g.side = Side::Runner;
    Ok(())
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    match (g.phase, a.kind) {
        (Phase::AccessChoice, _) if g.effect.eye => {
            let i = a.hand.ok_or("Missing Eye for an Eye cost")?;
            if a.kind != "select"
                || a.purpose != Some("trash")
                || g.deal.runner.hand.get(i).copied() != a.id
                || a.id.is_none()
            {
                return Err("Invalid Eye for an Eye cost");
            }
            g.effect.eye = false;
            let heap = g.discard[1].len();
            g.discard[1].push(g.deal.runner.hand.remove(i));
            if crate::encounter::reactions::grip_trash(g, heap, crate::encounter::Resume::Eye)? {
                return Ok(());
            }
            return finish_eye(g);
        }
        (Phase::AccessChoice, _) if g.rig.carnivore.is_some() => {
            return crate::rig::heap::payment(g, a);
        }
        (Phase::AccessChoice, _) => return breach_cards::resolve(g, a),
        (Phase::Toll, "choice") => {
            if g.side == Side::Corp {
                let i = g
                    .run
                    .as_ref()
                    .unwrap()
                    .approach_order
                    .iter()
                    .position(|&site| Some(site) == a.site)
                    .ok_or("Invalid approach choice")?;
                if approach_effect(g, i)? {
                    return Ok(());
                }
                return breach(g);
            }
            if g.rig.funding.is_some() {
                if !crate::rig::credits::pay_toll(g, 5, a.contribution)? {
                    return Ok(());
                }
                return breach(g);
            }
            match a.mode {
                Some("end") => return crate::rig::Stop::Toll.attempt(g),
                Some("click") => g.clicks[1] -= 2,
                Some("pay") => {
                    if !crate::rig::credits::pay_toll(g, 5, None)? {
                        return Ok(());
                    }
                }
                _ => return Err("Invalid toll choice"),
            }
            return breach(g);
        }
        (Phase::ApproachIce | Phase::Inward, _)
        | (Phase::Initiation | Phase::ApproachServer, "rez") => {
            return crate::approach::apply(g, a);
        }
        (Phase::Funding, "choice") => {
            if let Some(site) = g.rig.shackleton.take() {
                if a.answer.ok_or("Missing Shackleton damage choice")? {
                    g.servers.get_mut(site).unwrap().extra.shackleton = Some(g.serial);
                    crate::encounter::reactions::meat(g, 4, crate::encounter::Resume::PaidAccess)?;
                    if g.phase == Phase::Damage || g.winner.is_some() {
                        return Ok(());
                    }
                }
                return paid_access(g);
            }
            if let Some(k) = g.rig.hosting_access {
                return access(
                    g,
                    Action {
                        access: Some("ability"),
                        purpose: Some("host"),
                        access_rig: Some(k),
                        credit_cost: Some(1),
                        ..a
                    },
                );
            }
            if g.run.as_ref().unwrap().stolen_focus.is_some() {
                return breach_cards::pay_thule(g, a);
            }
            let id = g
                .run
                .as_ref()
                .unwrap()
                .focused(g)
                .ok_or("Missing funded access")?;
            return access(
                g,
                Action {
                    access_rig: g.rig.lampades,
                    access: Some(if card(id).kind == Kind::Agenda {
                        "steal"
                    } else {
                        "trash"
                    }),
                    ..a
                },
            );
        }
        (Phase::SelectAccess, "choice") => {
            let r = g.run.as_ref().unwrap();
            let index = if let Some((_, _, slot)) = a.site {
                r.roots
                    .iter()
                    .position(|&i| i == slot)
                    .ok_or("Invalid root selection")?
            } else if let Some(slot) = a.archives {
                r.roots.len()
                    + r.remaining
                        .iter()
                        .position(|&i| i == slot)
                        .ok_or("Invalid Archives selection")?
            } else {
                r.roots.len() + r.remaining.len()
            };
            choose(g, index)?;
        }
        (Phase::Access, "choice") => return access(g, a),
        (Phase::Jack, "jack-out") => {
            g.run.as_mut().unwrap().withdrawal = true;
            finish(g)
        }
        (Phase::Jack, "continue") => crate::approach::inward(g)?,
        (Phase::Initiation | Phase::Movement | Phase::ApproachServer, "continue") => {
            g.side = g.side.other();
            g.passed = !g.passed;
            if !g.passed && !finish_if_vanished(g) {
                if crate::corp::score_ice::restart(g) {
                    return Ok(());
                }
                g.side = Side::Runner;
                match g.phase {
                    Phase::Initiation => crate::approach::start(g),
                    Phase::Movement => g.phase = Phase::Jack,
                    _ => crate::rig::baker::before_approach(g)?,
                }
            }
        }
        _ => return Err("Illegal run action"),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog::id, menu::test_game};

    fn pick(g: &mut Game, f: impl Fn(&Action) -> bool) {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        let action = *rows
            .iter()
            .find(|a| f(a))
            .unwrap_or_else(|| panic!("Missing {:?} action: {rows:?}", g.phase));
        g.apply(action).unwrap();
    }

    #[test]
    fn argus_order_preserves_earth_station_face_through_damage_reactions() {
        let mut g = test_game(Side::Corp, &["palisade", "hedge_fund"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        g.identity.flipped = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        g.servers.removed.push(id("petty_cash").unwrap());
        g.delayed.lockdown = id("argus_crackdown").ok();
        g.run = Some(Run {
            server: "hq",
            ..Run::default()
        });
        breach(&mut g).unwrap();
        let mut order = Vec::new();
        g.actions(&mut order);
        assert_eq!(order.len(), 2);
        assert_eq!(order[0].id, Some(g.identities[0]));
        assert_eq!(order[1].corp_other, Some(1));
        for a in order {
            let mut branch = g.clone();
            assert_eq!(a.trigger, Some("success"));
            branch.apply(a).unwrap();
            assert_eq!(branch.phase, Phase::Damage);
            assert_eq!(branch.identity.flipped, a.corp_other.is_some());
            pick(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.discard[1].len(), 2);
            assert!(!branch.identity.flipped);
            assert!(branch.run.as_ref().unwrap().central_order.is_empty());
            assert_eq!(branch.phase, Phase::Access);
        }
    }

    #[test]
    fn argus_damage_waits_for_steelskin_then_resumes_the_pending_quest_and_breach() {
        let mut g = test_game(Side::Corp, &["daily_quest", "palisade"], 3, 10);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("new"));
        g.phase = Phase::Action;
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("remote1"));
        g.servers.sites[3].root[0].rezzed = true;
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        g.delayed.lockdown = Some(id("argus_crackdown").unwrap());
        g.run = Some(Run {
            server: "remote1",
            ..Run::default()
        });
        let before = g.credits[1];
        breach(&mut g).unwrap();
        for quest_first in [false, true] {
            let mut b = g.clone();
            pick(&mut b, |a| {
                a.trigger == Some("success") && a.site.is_some() == quest_first
            });
            assert_eq!(b.phase, Phase::Damage);
            assert_eq!(b.damage.as_ref().unwrap().run_phase(), "success");
            assert_eq!(b.credits[1], before + if quest_first { 2 } else { 0 });
            assert!(b.deal.runner.hand.is_empty());
            pick(&mut b, |a| a.answer == Some(true));
            assert_eq!(b.discard[1].len(), 2);
            assert_eq!(b.deal.runner.hand.len(), 2);
            assert_eq!(b.credits[1], before + 2);
            assert_eq!(b.phase, Phase::Access);
            assert_eq!(b.run.as_ref().unwrap().focused(&b), id("daily_quest").ok());
        }
    }

    #[test]
    fn basalt_recovery_reopens_an_unspent_hq_access_but_never_adds_one() {
        let spire = id("the_basalt_spire").unwrap();
        let recovered = id("the_holo_man").unwrap();
        for budget in [1, 2, 3] {
            let mut g = test_game(Side::Runner, &[], 3, 5);
            g.deal.corp.hand = vec![spire];
            g.archive(recovered, true);
            g.run = Some(Run {
                server: "hq",
                central: budget,
                ..Run::default()
            });
            g.samples = Some(Vec::new());
            begin_access(&mut g).unwrap();
            assert_eq!(g.run.as_ref().unwrap().total, 1);
            pick(&mut g, |a| a.access == Some("steal"));
            pick(&mut g, |a| a.answer == Some(true));
            pick(&mut g, |a| a.archives == Some(0));
            if budget > 1 {
                let r = g.run.as_ref().unwrap();
                assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, Some(recovered)));
                pick(&mut g, |a| a.access == Some("leave"));
            }
            assert!(g.run.is_none());
            assert_eq!(g.samples.unwrap(), vec![1; budget.min(2)]);
            assert_eq!(g.deal.corp.hand, [recovered]);
        }
    }

    #[test]
    fn nanisivik_turns_up_only_the_selected_ice_and_fires_a_single_row() {
        let mut g = test_game(Side::Corp, &["nanisivik_grid", "hedge_fund"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.credits[1] = 5;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        g.archive(id("palisade").unwrap(), true);
        g.archive(id("hedge_fund").unwrap(), false);
        let mut empty = g.clone();
        breach(&mut empty).unwrap();
        assert!(empty.run.as_ref().unwrap().successful);
        g.archive(id("whitespace").unwrap(), false);
        breach(&mut g).unwrap();
        let mut rows = vec![];
        g.actions(&mut rows);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].archives, Some(2));
        let mut decline = g.clone();
        pick(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.archives_public, [true, false, false]);
        assert!(decline.run.as_ref().unwrap().successful);
        pick(&mut g, |a| a.archives == Some(2));
        assert_eq!(g.archives_public, [true, false, true]);
        let mut end = g.clone();
        pick(&mut end, |a| {
            a.purpose == Some("fireSub") && a.contribution == Some(1)
        });
        assert!(end.run.is_none());
        assert_eq!(end.credits[1], 5);
        pick(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.credits[1], 2);
        assert!(g.run.as_ref().unwrap().successful);
        assert_eq!(g.discard[0].len(), 3);
    }

    #[test]
    fn pinhole_replaces_breach_even_when_adrian_excludes_all_other_roots() {
        let mut g = test_game(Side::Corp, &["manegarm_skunkworks"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.phase = Phase::ApproachServer;
        g.resolving = Some(id("pinhole_threading").unwrap());
        g.run = Some(Run {
            server: "rd",
            successful: true,
            adrian: Some(true),
            ..Default::default()
        });
        let mut tied = g.clone();
        tied.run.as_mut().unwrap().adrian = Some(false);
        after_cataloguer(&mut tied).unwrap();
        assert_eq!(tied.phase, Phase::Effect);
        let mut rows = vec![];
        tied.actions(&mut rows);
        assert_eq!(rows[0].site, Some(("hq", false, 0)));
        after_cataloguer(&mut g).unwrap();
        assert!(g.run.is_none());
        assert!(!g.servers.sites[0].root[0].seen);
    }

    #[test]
    fn ryo_pays_on_the_first_success_with_a_fired_subroutine_only() {
        let mut g = test_game(Side::Runner, &[], 4, 10);
        g.identities[1] = id("ryo_phoenix_ono_out_of_the_ashes").unwrap();
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge; 2];
        for (fired, triggers) in [(false, false), (true, true), (true, false)] {
            g.run = Some(Run {
                server: "hq",
                fired_subroutine: fired,
                ..Default::default()
            });
            g.phase = Phase::ApproachServer;
            breach(&mut g).unwrap();
            assert_eq!(g.run.as_ref().unwrap().ryo_trash, triggers);
            if triggers {
                assert_eq!(g.side, Side::Corp);
                pick(&mut g, |a| a.hand == Some(1));
                assert_eq!(g.discard[0], [hedge]);
            }
        }
        assert_eq!(g.credits[1], 11);
    }

    #[test]
    fn corp_orders_server_tolls_before_checking_the_optional_price() {
        let mut g = test_game(
            Side::Corp,
            &[
                "anoetic_void",
                "manegarm_skunkworks",
                "hedge_fund",
                "hedge_fund",
            ],
            3,
            12,
        );
        for _ in 0..2 {
            pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
            if g.phase == Phase::Replace {
                pick(&mut g, |a| a.mode == Some("decline"));
            }
            pick(&mut g, |a| a.kind == "continue");
            pick(&mut g, |a| a.kind == "continue");
        }
        for p in &mut g.servers.sites[0].root {
            p.rezzed = true;
        }
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.clicks[1] = 3;
        g.phase = Phase::ApproachServer;
        g.run = Some(Run {
            server: "hq",
            ..Default::default()
        });
        let mut poor = g.clone();
        poor.credits[0] = 1;
        breach(&mut poor).unwrap();
        assert_eq!((poor.side, poor.phase), (Side::Corp, Phase::Toll));
        pick(&mut poor, |a| a.site == Some(("hq", false, 0)));
        assert_eq!((poor.side, poor.phase), (Side::Runner, Phase::Toll));
        pick(&mut poor, |a| a.mode == Some("end"));
        assert!(poor.run.is_none());

        breach(&mut g).unwrap();
        pick(&mut g, |a| {
            a.trigger == Some("approachServer") && a.site == Some(("hq", false, 1))
        });
        pick(&mut g, |a| a.mode == Some("click"));
        assert_eq!(
            (g.clicks[1], g.side, g.phase),
            (1, Side::Corp, Phase::RootChoice)
        );
        assert_eq!(g.servers.prompt.unwrap().resume, Phase::ApproachServer);
        pick(&mut g, |a| a.answer == Some(false));
        assert!(g.run.as_ref().unwrap().successful);
    }

    #[test]
    fn daniela_moves_grip_in_sample_order_and_persists_only_after_a_paid_trash() {
        let mut g = test_game(Side::Corp, &["daniela_jorge_inacio"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.credits[1] = 5;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.deal.corp.hand = vec![id("offworld_office").unwrap()];
        g.deal.runner.hand = ["sure_gamble", "cleaver", "carmen", "unity"]
            .map(|s| id(s).unwrap())
            .to_vec();
        let mut chance = g.deal.chance.clone();
        let mut grip = g.deal.runner.hand.clone();
        let bottom: Vec<_> = (1..=4)
            .rev()
            .map(|n| {
                if n == 2 {
                    chance.random(1); // The single remaining HQ target is sampled too.
                }
                grip.remove(chance.random(n))
            })
            .collect();
        g.run = Some(Run {
            server: "hq",
            central: 1,
            roots: vec![0],
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.site.is_some());
        let mut short = g.clone();
        short.deal.runner.hand.truncate(1);
        let mut options = vec![];
        short.actions(&mut options);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].access, Some("leave"));
        pick(&mut short, |a| a.access == Some("leave"));
        options.clear();
        short.actions(&mut options);
        assert_eq!(options.len(), 1);
        assert_eq!(options[0].access, Some("leave"));
        let mut unrezzed = g.clone();
        unrezzed.servers.sites[0].root[0].rezzed = false;
        pick(&mut unrezzed, |a| a.access == Some("trash"));
        pick(&mut unrezzed, |a| a.access == Some("steal"));
        assert_eq!(unrezzed.deal.runner.hand.len(), 4);
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert!(g.deal.runner.deck.ends_with(&bottom[..2]));
        assert_eq!(g.credits[1], 3);
        let mut declined = g.clone();
        pick(&mut declined, |a| a.access == Some("leave"));
        assert_eq!(declined.deal.runner.hand.len(), 2);
        pick(&mut g, |a| a.access == Some("steal"));
        assert!(g.deal.runner.hand.is_empty());
        assert!(g.deal.runner.deck.ends_with(&bottom));
    }

    #[test]
    fn only_a_rezzed_tucana_persists_for_the_next_access_in_its_server() {
        for rezzed in [false, true] {
            let mut g = test_game(Side::Corp, &["tucana", "slash_and_burn_agriculture"], 3, 12);
            pick(&mut g, |a| {
                a.kind == "play" && a.server == Some("new") && a.hand == Some(0)
            });
            g.phase = Phase::Action;
            pick(&mut g, |a| a.kind == "play" && a.server == Some("remote1"));
            pick(&mut g, |a| a.mode == Some("decline"));
            assert_eq!(g.servers.sites[3].root.len(), 2);
            g.servers.sites[3].root[0].rezzed = rezzed;
            g.credits[1] = 5;
            g.side = Side::Runner;
            g.active = Side::Runner;
            g.run = Some(Run {
                server: "remote1",
                root: true,
                roots: vec![1],
                index: 1,
                total: 2,
                slot: Some(0),
                successful: true,
                ..Default::default()
            });
            g.phase = Phase::Access;
            if rezzed {
                let mut b = g.clone();
                b.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
                let before = b.identity.power;
                pick(&mut b, |a| a.access == Some("trash"));
                assert_eq!(b.identity.power, before + 1);
                pick(&mut b, |a| a.access == Some("steal"));
                assert_eq!(crate::corp::agendas::focus(&b)["id"], "tucana");
                pick(&mut b, |a| a.answer == Some(false));
                assert_eq!(b.identity.power, before + 1);
                assert!(b.run.is_none());
            }
            pick(&mut g, |a| a.access == Some("trash"));
            assert_eq!(
                g.run.as_ref().unwrap().removed_tucana.len(),
                usize::from(rezzed)
            );
            assert!(!crate::servers::roots::active(&g, Some("hq"), "tucana"));
            pick(&mut g, |a| a.access == Some("steal"));
            if rezzed {
                assert_eq!((g.phase, g.side), (Phase::Agenda, Side::Corp));
                let focus = crate::corp::agendas::focus(&g);
                assert_eq!(focus["id"], "tucana");
                assert_eq!(focus["rezzed"], true);
                pick(&mut g, |a| a.answer == Some(false));
            }
            assert!(g.run.is_none());
            assert!(!crate::servers::roots::active(
                &g,
                Some("remote1"),
                "tucana"
            ));
        }
    }

    #[test]
    fn shackleton_interrupts_once_after_funding_before_the_grid_is_trashed() {
        let mut g = test_game(Side::Corp, &["shackleton_grid"], 3, 12);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("hq"));
        g.servers.sites[0].root[0].rezzed = true;
        g.credits[1] = 1;
        g.side = Side::Runner;
        g.active = Side::Runner;
        g.run = Some(Run {
            server: "hq",
            credits: 2,
            publicity: 2,
            root: true,
            index: 1,
            total: 1,
            slot: Some(0),
            ..Default::default()
        });
        g.phase = Phase::Access;
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(
            (g.phase, g.side, g.credits[1]),
            (Phase::Funding, Side::Corp, 0)
        );
        assert_eq!(g.servers.sites[0].root.len(), 1);
        let mut lethal = g.clone();
        lethal.deal.runner.hand.clear();
        pick(&mut lethal, |a| a.answer == Some(true));
        assert_eq!(lethal.winner, Some(Side::Corp));
        assert_eq!(lethal.servers.sites[0].root.len(), 1);
        pick(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.credits[1], 0);
        assert_eq!(g.discard[0], [id("shackleton_grid").unwrap()]);
    }

    #[test]
    fn reality_draw_rebases_both_current_and_future_accesses_by_copy() {
        for slot in [0, 2] {
            let mut g = test_game(Side::Runner, &[], 3, 10);
            g.identities[0] = id("nbn_reality_plus").unwrap();
            let trap = id("behold").unwrap();
            let ice = id("ping").unwrap();
            g.deal.corp.deck = vec![ice; 5];
            g.deal.corp.deck[slot] = trap;
            g.run = Some(Run {
                server: "rd",
                index: slot + 1,
                total: slot + 2,
                central: 1,
                hidden: vec![slot + 1],
                slot: Some(slot),
                ..Default::default()
            });
            breach_cards::tags(&mut g, 1).unwrap();
            pick(&mut g, |a| a.mode == Some("draw"));
            if slot == 2 {
                assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(trap));
                pick(&mut g, |a| a.access == Some("leave"));
            }
            let r = g.run.as_ref().unwrap();
            assert_eq!(r.focused(&g), Some(ice));
            assert_eq!(r.slot, Some(usize::from(slot == 2)));
            assert_eq!(r.index, r.total);
        }
    }

    #[test]
    fn gourmand_draws_after_both_plaza_and_epiphany_but_before_access_rewards() {
        let mut g = test_game(Side::Runner, &["gourmand", "audrey_v2"], 4, 12);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        for _ in 0..2 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.kind == "play");
        pick(&mut g, |a| a.mode == Some("decline"));
        g.deal.corp.hand = vec![id("public_access_plaza").unwrap()];
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(), id("devil_charm").unwrap()];
        g.run = Some(Run {
            server: "hq",
            central: 1,
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access_rig == Some(0));
        assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.deal.runner.deck.len(), 2);
        for plaza_first in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                a.trigger == Some("trash") && a.archives.is_some() == plaza_first
            });
            assert_eq!(branch.identity.power, 1);
            assert_eq!(branch.deal.runner.hand, [id("sure_gamble").unwrap()]);
            pick(&mut branch, |a| {
                a.trigger == Some("accessTrash") && a.rig == Some(0)
            });
            assert_eq!(branch.deal.runner.hand, g.deal.runner.deck);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn ordinary_trash_finishes_before_audrey_and_loup_order_access_rewards() {
        let mut g = test_game(Side::Runner, &["audrey_v2"], 4, 12);
        g.identities[0] = id("epiphany_analytica_nations_undivided").unwrap();
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        pick(&mut g, |a| a.kind == "play");
        g.deal.corp.hand = vec![id("public_access_plaza").unwrap()];
        g.run = Some(Run {
            server: "hq",
            central: 1,
            ..Default::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(g.rig.pieces[0].virus, None);
        assert_eq!(g.identity.power, 0);
        assert!(g.deal.runner.hand.is_empty());
        for plaza_first in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                a.trigger == Some("trash") && a.archives.is_some() == plaza_first
            });
            assert_eq!(branch.side, Side::Runner);
            assert_eq!(branch.identity.power, 1);
            assert_eq!(branch.rig.pieces[0].virus, None);
            assert!(branch.deal.runner.hand.is_empty());
            pick(&mut branch, |a| {
                a.trigger == Some("accessTrash") && a.rig == Some(0)
            });
            assert_eq!(branch.rig.pieces[0].virus, Some(1));
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn gamenet_counts_only_the_credit_option_of_a_server_toll() {
        let mut g = test_game(Side::Runner, &[], 4, 5);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        let corp = g.credits[0];
        g.phase = Phase::Toll;
        g.run = Some(Run {
            server: "archives",
            credits: 1,
            publicity: 1,
            ..Default::default()
        });
        let mut click = g.clone();
        pick(&mut click, |a| a.mode == Some("click"));
        assert_eq!(click.credits, [corp, 5]);
        pick(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(g.credits, [corp, 5]);
        pick(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [corp + 1, 1]);
    }

    #[test]
    fn unaffordable_chastushka_names_the_event_and_skips_sabotage() {
        let mut g = test_game(Side::Runner, &["chastushka"], 4, 3);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        pick(&mut g, |a| a.kind == "play");
        assert_eq!(g.credits[1], 0);
        assert_eq!(crate::effects::focus(&g)["id"], "chastushka");
        pick(&mut g, |a| a.kind == "choice" && a.answer.is_none());
        assert!(g.run.is_none());
        assert!(g.discard[0].is_empty());
        assert_eq!(g.discard[1], [id("chastushka").unwrap()]);
    }

    #[test]
    fn a_run_event_is_spent_before_the_optional_earth_station_toll() {
        let mut g = test_game(Side::Runner, &["transfer_of_wealth"], 4, 5);
        g.identities[0] = id("earth_station_sea_headquarters").unwrap();
        pick(&mut g, |a| a.kind == "play");
        assert_eq!((g.phase, g.clicks[1], g.credits[1]), (Phase::Effect, 3, 5));
        let mut refuse = g.clone();
        pick(&mut refuse, |a| a.answer == Some(false));
        assert!(refuse.run.is_none());
        assert_eq!(refuse.discard[1], [id("transfer_of_wealth").unwrap()]);
        assert_eq!(
            (refuse.phase, refuse.clicks[1], refuse.credits[1]),
            (Phase::Response, 3, 5)
        );
        pick(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.run.as_ref().unwrap().server, "hq");
        assert_eq!(
            (g.phase, g.clicks[1], g.credits[1]),
            (Phase::Initiation, 3, 4)
        );
    }

    #[test]
    fn tags_at_run_end_resolve_connection_before_reality_and_do_not_retrigger() {
        let mut g = test_game(Side::Runner, &["friend_of_a_friend"], 3, 2);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.run = Some(Run {
            server: "hq",
            amaze: true,
            stolen: true,
            ..Default::default()
        });
        finish(&mut g);
        assert_eq!(
            (g.tags, g.side, g.phase),
            (2, Side::Runner, Phase::RigChoice)
        );
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(
            (g.credits[1], g.side, g.phase),
            (1, Side::Corp, Phase::Identity)
        );
        assert_eq!(crate::identity::run_phase(&g), "run-end");
        pick(&mut g, |a| a.mode == Some("draw"));
        assert!(g.run.is_none());
        assert_eq!(
            (g.tags, g.side, g.phase),
            (2, Side::Runner, Phase::Response)
        );
    }

    #[test]
    fn archives_root_trash_preserves_access_total_through_runner_order() {
        let mut g = test_game(Side::Corp, &["mahkota_langit_grid"], 3, 5);
        pick(&mut g, |a| a.kind == "play" && a.server == Some("archives"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.phase = Phase::Action;
        g.identities[1] = id("rene_loup_arcemont_party_animal").unwrap();
        g.deal.runner.hand = vec![id("audrey_v2").unwrap()];
        g.clicks[1] = 4;
        g.credits[1] = 5;
        pick(&mut g, |a| a.kind == "play");
        g.run = Some(Run {
            server: "archives",
            roots: vec![0],
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("trash"));
        assert_eq!(g.run.as_ref().unwrap().total, 1);
        pick(&mut g, |a| {
            a.trigger == Some("accessTrash") && a.rig.is_some()
        });
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.root), (2, 2, false));
        assert_eq!(r.focused(&g), id("mahkota_langit_grid").ok());
    }

    #[test]
    fn archives_poetri_replacement_waits_for_send_a_message_to_finish() {
        let mut g = test_game(Side::Corp, &["whitespace", "palisade"], 3, 5);
        pick(&mut g, |a| a.hand == Some(0) && a.server == Some("hq"));
        g.active = Side::Runner;
        g.side = Side::Runner;
        let poetri = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.identities[0] = poetri;
        g.archive(id("send_a_message").unwrap(), true);
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.id == Some(poetri));
        pick(&mut g, |a| a.hand == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.run.as_ref().unwrap().total, 1);
        pick(&mut g, |a| a.site == Some(("hq", true, 0)));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total), (2, 2));
        assert_eq!(r.focused(&g), id("whitespace").ok());
        assert!(g.servers.sites[0].ice[0].rezzed);
    }

    #[test]
    fn archives_ablative_install_preserves_total_until_poetri_decides() {
        let mut g = test_game(Side::Corp, &["ablative_barrier", "whitespace"], 3, 5);
        pick(&mut g, |a| {
            a.hand == Some(0) && a.server == Some("archives")
        });
        g.active = Side::Runner;
        g.side = Side::Runner;
        g.identities[0] = id("poetri_luxury_brands_all_the_rage").unwrap();
        g.archive(id("send_a_message").unwrap(), true);
        g.archive(id("palisade").unwrap(), true);
        g.run = Some(Run {
            server: "archives",
            ..Run::default()
        });
        begin_access(&mut g).unwrap();
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.runner_score == Some(0));
        pick(&mut g, |a| a.site == Some(("archives", true, 0)));
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.server == Some("hq"));
        let r = g.run.as_ref().unwrap();
        assert!(r.remaining.is_empty());
        assert_eq!((r.index, r.total), (1, 2));
        pick(&mut g, |a| a.mode == Some("decline"));
        assert!(g.run.is_none());
    }

    #[test]
    fn esa_sabotage_recounts_archives_after_the_last_damage_reaction() {
        let mut g = test_game(Side::Runner, &["steelskin_scarring"], 4, 0);
        g.identities = [
            id("thule_subsea_safety_below").unwrap(),
            id("esa_afontov_eco_insurrectionist").unwrap(),
        ];
        g.deal.corp.hand = vec![id("seamless_launch").unwrap()];
        g.archive(id("salvo_testing").unwrap(), false);
        g.archive(id("hedge_fund").unwrap(), false);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.trigger == Some("damage"));
        pick(&mut g, |a| a.answer == Some(true));
        for from_hand in [false, true] {
            let mut branch = g.clone();
            pick(&mut branch, |a| {
                if from_hand {
                    a.hand == Some(0)
                } else {
                    a.mode == Some("decline")
                }
            });
            let r = branch.run.as_ref().unwrap();
            assert_eq!(branch.phase, Phase::Damage);
            assert_eq!((r.index, r.total), (1, 2));
            assert_eq!(branch.archives_public, [true, false, false]);
            // Steelskin resolves before the next card is selected.
            pick(&mut branch, |a| a.answer == Some(false));
            pick(&mut branch, |a| a.archives == Some(1));
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.index, r.total), (2, 4));
            assert_eq!(r.focused(&branch), Some(branch.discard[0][1]));
        }
    }

    #[test]
    fn archives_recovery_reduces_the_pending_total() {
        let mut g = test_game(Side::Runner, &[], 4, 2);
        let spire = id("the_basalt_spire").unwrap();
        let wage = id("wage_workers").unwrap();
        let next = id("svyatogor_excavator").unwrap();
        for card in [spire, wage, next] {
            g.archive(card, false);
        }
        pick(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..7 {
            pick(&mut g, |a| a.kind == "continue");
        }
        pick(&mut g, |a| a.archives == Some(0));
        pick(&mut g, |a| a.access == Some("steal"));
        pick(&mut g, |a| a.answer == Some(true));
        pick(&mut g, |a| a.archives == Some(0));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.index, r.total, r.focused(&g)), (2, 2, Some(next)));
        assert_eq!(g.deal.corp.hand.last(), Some(&wage));
    }
}
