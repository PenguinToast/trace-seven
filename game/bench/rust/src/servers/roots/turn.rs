//! Simultaneous Corp triggers resolve in the chosen order. Keep addresses
//! stable when a root leaves play and defer the draw until all prompts close.
use super::*;
use crate::corp::agendas::dividends;

pub(crate) mod warm;

#[derive(Debug, Clone, Copy)]
pub(super) enum Question {
    Plutus,
    Campus,
    Untaian,
    Warm,
    WarmDest(usize),
    WarmDerez,
    Descent,
    Costa,
    Holo,
    Move,
    Isaac,
    Cayambe,
    Reap,
    CashOut,
    Predict,
    Reveal,
    Donor,
    Transfer(Site),
    Extra,
    Search,
    Operation,
    Charlotte,
    Luana,
    Cohort,
    Advance,
    Federal,
    Order(usize),
    Draw,
    Filter,
    Top,
    Wall(Wall),
    WallAdvance(Wall),
}

// The asset may leave play on the first pick. The number of modes was
// fixed at the trigger and the remaining choices still resolve.
#[derive(Debug, Clone, Copy)]
pub(super) struct Wall {
    single: bool,
    used: u8,
}

/// Public step and selection limit of the current Wall to Wall menu.
pub(crate) fn wall_choices(g: &Game) -> Option<(u32, u32)> {
    let Step::Turn(Question::Wall(w)) = g.servers.prompt?.step else {
        return None;
    };
    Some((w.used.count_ones() + 1, if w.single { 1 } else { 3 }))
}

impl Wall {
    const MODES: [&'static str; 4] = ["draw", "gain", "advance", "return"];

    fn choices(self, g: &Game, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            purpose: Some("mode"),
            ..Action::default()
        };
        for (i, mode) in Self::MODES.into_iter().enumerate() {
            if self.used & (1 << i) == 0 && (mode != "advance" || g.servers.ice_count() > 0) {
                out.push(Action {
                    mode: Some(mode),
                    ..choice
                });
            }
        }
        if !self.single {
            out.push(Action {
                mode: Some("done"),
                ..choice
            });
        }
    }

    fn next(self, g: &mut Game, p: Prompt) {
        if !self.single && self.used.count_ones() < 3 && g.winner.is_none() {
            ask(g, p, Question::Wall(self));
        }
    }

    fn choose(mut self, g: &mut Game, mut p: Prompt, mode: &str) {
        if mode == "done" {
            return;
        }
        self.used |= 1 << Self::MODES.iter().position(|&m| m == mode).unwrap();
        match mode {
            "draw" => draw(g, 1),
            "gain" => g.credits[0] += 1,
            "advance" => return ask(g, p, Question::WallAdvance(self)),
            "return" => {
                let site = p.site.take().unwrap();
                forget(g, site);
                g.deal.corp.hand.push(g.servers.remove_root(site, true).id);
            }
            _ => unreachable!(),
        }
        self.next(g, p);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum AfterTrash {
    Excavate,
    Campaign,
    Nihilo,
    Search,
    Reap,
    Clearinghouse(u8),
    Idiosyncresis(u8),
}

const CLONES: &str = "au_co_the_gold_standard_in_clones";

fn trigger(g: &Game, site: Option<Site>) -> Action {
    Action {
        kind: "choice",
        site,
        id: Some(site.map_or(g.identities[0], |s| g.servers.get(s).unwrap().id)),
        trigger: Some(if g.servers.turn_end {
            "turnEnd"
        } else {
            "turnStart"
        }),
        purpose: Some("order"),
        ..Action::default()
    }
}

pub(crate) fn triggers(g: &Game, out: &mut Vec<Action>) {
    out.extend(g.servers.turn_queue.iter().map(|&s| trigger(g, s)));
    out.extend(
        g.identity
            .agendas
            .due
            .iter()
            .map(|&slot| dividends::action(g, slot)),
    );
    out.extend(
        g.identity
            .agendas
            .countdown
            .iter()
            .map(|&slot| countdown_action(g, slot)),
    );
}

fn countdown_action(g: &Game, slot: usize) -> Action {
    Action {
        kind: "choice",
        trigger: Some("turnStart"),
        purpose: Some("order"),
        runner_score: Some(slot),
        id: Some(g.scored[1][slot]),
        ..Default::default()
    }
}

fn countdown(g: &mut Game, slot: usize) {
    let pending = &mut g.identity.agendas.vacheron;
    let i = pending.iter().position(|&(j, _)| j == slot).unwrap();
    pending[i].1 -= 1;
    if pending[i].1 > 0 {
        return;
    }
    pending.remove(i);
    g.points[1] += i16::from(card(g.scored[1][slot]).points.unwrap());
    if g.points[1] >= i16::from(g.goals[1]) {
        g.winner = Some(Side::Runner);
        g.reason = Some("points");
        g.phase = Phase::Finished;
    }
}

pub(in crate::servers) fn forget(g: &mut Game, site: Site) {
    g.servers.turn_queue.retain_mut(|slot| {
        if let Some(s) = slot
            && s.0 == site.0
            && s.1 == site.1
        {
            if s.2 == site.2 {
                return false;
            }
            if s.2 > site.2 {
                s.2 -= 1;
            }
        }
        true
    });
}

pub(crate) fn start(g: &mut Game) -> Result<(), &'static str> {
    for p in g.servers.sites.iter_mut().flat_map(|s| &mut s.root) {
        if p.rezzed && card(p.id).id == "mahkota_langit_grid" {
            p.credit = p.credit.max(2);
        }
    }
    collect(g, false)?;
    advance(g)
}

// In manual timing Envelopment still gives the Corp an ordering decision
// on the Runner's turn. These triggers are inert on that turn.
pub(crate) fn after_runner_start(g: &mut Game) {
    g.identity.agendas.countdown = g
        .identity
        .agendas
        .vacheron
        .iter()
        .map(|&(i, _)| i)
        .collect();
    g.servers.turn_end = false;
    g.servers.turn_queue.clear();
    for s in &g.servers.sites {
        for (i, p) in s.ice.iter().enumerate() {
            if p.rezzed
                && matches!(card(p.id).id.as_str(), "envelopment" | "descent")
                && !crate::rig::hosts::attached(g, (s.id, true, i), "hush")
            {
                g.servers.turn_queue.push(Some((s.id, true, i)));
            }
        }
    }
    order_inert(g);
}

// Runner reactions resolve first on their turn. Only after the last one
// returns may the Corp order its end-of-turn derezzes.
pub(crate) fn after_runner_end(g: &mut Game) -> bool {
    g.servers.turn_end = true;
    g.servers.turn_queue.clear();
    for s in &g.servers.sites {
        for (i, p) in s.ice.iter().enumerate() {
            if p.rezzed && card(p.id).id == "lycian_multi_munition" {
                g.servers.turn_queue.push(Some((s.id, true, i)));
            }
        }
    }
    if g.servers.turn_queue.len() > 1 {
        g.phase = Phase::CorpTrigger;
        g.side = Side::Corp;
        return true;
    }
    if let Some(Some(site)) = g.servers.turn_queue.pop() {
        derez_lycian(g, site);
    }
    super::agendas::end(g)
}

pub(super) fn derez_lycian(g: &mut Game, site: Site) {
    let p = g.servers.get_mut(site).unwrap();
    p.rezzed = false;
    p.seen = true;
    p.extra.lycian_types = 0;
    crate::rig::hosts::saci(g, site);
}

fn order_inert(g: &mut Game) {
    if g.servers.turn_queue.len() + g.identity.agendas.countdown.len() > 1 {
        g.side = Side::Corp;
        g.phase = Phase::CorpTrigger;
    } else {
        g.servers.turn_queue.clear();
        g.side = Side::Runner;
        g.phase = Phase::Response;
        if let Some(slot) = g.identity.agendas.countdown.pop() {
            countdown(g, slot);
        }
    }
}

pub(crate) fn end(g: &mut Game) -> Result<(), &'static str> {
    if g.active == Side::Runner {
        if g.identity.agendas.lab.iter().any(|(_, s)| s.is_some())
            && g.servers.iter().any(|s| {
                s.ice
                    .iter()
                    .any(|p| p.rezzed && card(p.id).id == "lycian_multi_munition")
            })
        {
            return Err("Unsupported simultaneous Laboratory and Lycian derez");
        }
        return crate::rig::turn_end(g);
    }
    collect(g, true)?;
    dividends::collect(g);
    resume(g)
}

fn collect(g: &mut Game, end: bool) -> Result<(), &'static str> {
    let q = &mut g.servers.turn_queue;
    q.clear();
    g.servers.turn_end = end;
    if !end && card(g.identities[0]).id == CLONES {
        q.push(None);
    }
    for s in &g.servers.sites {
        for (i, p) in s.ice.iter().enumerate() {
            if p.rezzed
                && !g
                    .rig
                    .pieces
                    .iter()
                    .any(|piece| piece.host == Some((s.id, true, i)) && card(piece.id).id == "hush")
                && matches!(
                    (end, card(p.id).id.as_str()),
                    (false, "envelopment" | "descent") | (true, "lycian_multi_munition")
                )
            {
                q.push(Some((s.id, true, i)));
            }
        }
        for (i, p) in s.root.iter().enumerate() {
            if !p.rezzed {
                continue;
            }
            let eligible = match (end, card(p.id).id.as_str()) {
                (_, "nihilo_agent") => true,
                (
                    true,
                    "phat_gioan_baotixita" | "adrian_seis" | "isaac_liberdade" | "vovo_ozetti",
                ) => true,
                (
                    false,
                    "nico_campaign"
                    | "superdeep_borehole"
                    | "public_health_portal"
                    | "ubiquitous_vig"
                    | "janaina_jk_dumont_kindelan"
                    | "cold_site_server"
                    | "cayambe_grid"
                    | "dr_vientiane_keeling"
                    | "otto_campaign"
                    | "anthill_excavation_contract"
                    | "bladderwort"
                    | "public_access_plaza"
                    | "svyatogor_excavator"
                    | "refuge_campaign"
                    | "reaper_function"
                    | "clearinghouse"
                    | "idiosyncresis"
                    | "balanced_coverage"
                    | "hearts_and_minds"
                    | "luana_campos"
                    | "charlotte_cacador"
                    | "csr_campaign"
                    | "gaslight"
                    | "la_costa_grid"
                    | "cohort_guidance_program"
                    | "the_holo_man"
                    | "wall_to_wall"
                    | "federal_fundraising",
                ) => true,
                (false, "daily_quest") => !g.servers.last_success.contains(&(s.id, g.serial - 1)),
                // Manual timing includes the listener before checking targets.
                (false, "plutus") => true,
                (false, "warm_reception") => true,
                _ => false,
            };
            if eligible {
                q.push(Some((s.id, false, i)));
            }
        }
    }
    if end
        && matches!(
            card(g.identities[0]).id.as_str(),
            crate::identity::UNTAIAN | crate::identity::MELIES
        )
    {
        q.insert(0, None);
    }
    if end && card(g.identities[0]).id == "jinteki_restoring_humanity" {
        g.identity.restoring_checked = true;
        if g.archives_public.contains(&false) {
            q.insert(0, None);
        }
    }
    Ok(())
}

pub(crate) fn apply_trigger(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if let Some(i) = g
        .identity
        .agendas
        .due
        .iter()
        .position(|&slot| dividends::action(g, slot) == a)
    {
        let slot = g.identity.agendas.due.remove(i);
        dividends::fire(g, slot);
        return Ok(());
    }
    if let Some(i) = g
        .identity
        .agendas
        .countdown
        .iter()
        .position(|&slot| countdown_action(g, slot) == a)
    {
        let slot = g.identity.agendas.countdown.remove(i);
        countdown(g, slot);
        if g.winner.is_none() {
            order_inert(g);
        }
        return Ok(());
    }
    let n = g
        .servers
        .turn_queue
        .iter()
        .position(|&s| trigger(g, s) == a)
        .ok_or("Invalid Corp trigger")?;
    let site = g.servers.turn_queue.remove(n);
    if g.active == Side::Runner {
        if g.servers.turn_end {
            derez_lycian(g, site.unwrap());
            g.finish_turn();
        } else {
            order_inert(g);
        }
        return Ok(());
    }
    fire(g, site)?;
    resume(g)
}

fn advance(g: &mut Game) -> Result<(), &'static str> {
    if matches!(
        g.phase,
        Phase::RootChoice | Phase::Identity | Phase::Damage | Phase::Agenda | Phase::RigChoice
    ) || g.winner.is_some()
    {
        return Ok(());
    }
    if g.servers.turn_queue.len() + g.identity.agendas.due.len() > 1 {
        g.phase = Phase::CorpTrigger;
    } else if let Some(site) = g.servers.turn_queue.pop() {
        fire(g, site)?;
    } else if let Some(slot) = g.identity.agendas.due.pop() {
        dividends::fire(g, slot);
    }
    Ok(())
}

pub(crate) fn resume(g: &mut Game) -> Result<(), &'static str> {
    advance(g)?;
    if g.winner.is_some()
        || matches!(
            g.phase,
            Phase::RootChoice | Phase::Identity | Phase::Damage | Phase::Agenda | Phase::RigChoice
        )
        || !g.identity.agendas.due.is_empty()
        || !g.servers.turn_queue.is_empty()
    {
        return Ok(());
    }
    if g.servers.turn_end {
        crate::rig::turn_end(g)
    } else {
        g.after_start();
        Ok(())
    }
}

fn nihilo(g: &mut Game, site: Site) -> Result<(), &'static str> {
    use crate::identity::editorial::{Resume, gain};
    if gain(g, Resume::Nihilo(site)) {
        return Ok(());
    }
    spend_nihilo(g, site)
}

pub(crate) fn after_publicity(g: &mut Game, site: Site) -> Result<(), &'static str> {
    g.phase = Phase::End;
    spend_nihilo(g, site)?;
    resume(g)
}

fn spend_nihilo(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let power = &mut g.servers.get_mut(site).unwrap().power;
    *power -= 1;
    if *power == 0 {
        trash(g, site, AfterTrash::Nihilo)?;
    }
    Ok(())
}

fn spend_borehole(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let n = g
        .servers
        .get_mut(site)
        .and_then(|p| p.extra.borehole.as_mut())
        .ok_or("Missing Superdeep Borehole counters")?;
    *n = n.checked_sub(1).ok_or("Empty Superdeep Borehole")?;
    if *n == 0 {
        g.winner = Some(Side::Corp);
        g.reason = Some("superdeep_borehole");
        g.phase = Phase::Finished;
    }
    Ok(())
}

pub(crate) fn after_borehole(g: &mut Game, site: Site) -> Result<(), &'static str> {
    g.phase = Phase::Start;
    spend_borehole(g, site)?;
    resume(g)
}

pub(crate) fn after_tag(g: &mut Game, site: Site) -> Result<(), &'static str> {
    g.phase = Phase::End;
    nihilo(g, site)?;
    resume(g)
}

pub(super) fn trash(g: &mut Game, site: Site, after: AfterTrash) -> Result<(), &'static str> {
    forget(g, site);
    // Snapshot the active listener, then address it in the post-trash menu.
    let yakov = sources(g)
        .find(|(s, p)| s.0 == site.0 && card(p.id).id == YAKOV)
        .map(|(mut s, p)| {
            if s == site {
                return (p.id, None);
            }
            if !site.1 && s.2 > site.2 {
                s.2 -= 1;
            }
            (p.id, Some(s))
        });
    let old = archive_installed(g, site);
    if old.rezzed && crate::identity::ob::pause_turn(g, old.id, after, yakov) {
        return Ok(());
    }
    if yakov.is_some() {
        g.credits[0] += 2;
    }
    reward(g, old.id, after)
}

pub(crate) fn after_ob(g: &mut Game, id: CardId, after: AfterTrash) -> Result<(), &'static str> {
    reward(g, id, after)?;
    resume(g)
}

fn reward(g: &mut Game, id: CardId, after: AfterTrash) -> Result<(), &'static str> {
    match after {
        AfterTrash::Excavate => g.credits[0] += 3,
        AfterTrash::Campaign if card(id).id == "otto_campaign" => g.clicks[0] += 2,
        AfterTrash::Campaign => draw(g, 1),
        AfterTrash::Nihilo => {}
        AfterTrash::Reap => {
            crate::encounter::take(g, 2, false, Side::Corp, crate::encounter::Resume::CorpTurn)?;
        }
        AfterTrash::Clearinghouse(n) => crate::encounter::reactions::meat(
            g,
            usize::from(n),
            crate::encounter::Resume::CorpTurn,
        )?,
        AfterTrash::Idiosyncresis(n) => {
            g.credits[0] += 3 * i16::from(n);
            g.credits[1] = (g.credits[1] - 2 * i16::from(n)).max(0);
        }
        AfterTrash::Search => {
            if g.deal
                .corp
                .deck
                .iter()
                .any(|&id| card(id).kind == Kind::Operation)
            {
                Prompt {
                    id,
                    resume: g.phase,
                    site: None,
                    step: Step::Turn(Question::Operation),
                    first: None,
                }
                .open(g);
            } else {
                shuffle_deck(g);
            }
        }
    }
    Ok(())
}

fn ask(g: &mut Game, p: Prompt, q: Question) {
    Prompt {
        step: Step::Turn(q),
        ..p
    }
    .open(g);
}

fn transactions(g: &Game) -> impl Iterator<Item = (usize, CardId)> + '_ {
    g.discard[0].iter().copied().enumerate().filter(|&(_, id)| {
        let c = card(id);
        c.kind == Kind::Operation
            && c.subtypes.iter().any(|s| s == "transaction")
            && c.cost.unwrap_or_default() <= g.credits[0]
            && crate::menu::play_clicks(g, c) - 1 <= g.clicks[0]
            && crate::menu::available(g, &c.id)
    })
}

fn fire(g: &mut Game, site: Option<Site>) -> Result<(), &'static str> {
    g.phase = if g.servers.turn_end {
        Phase::End
    } else {
        Phase::Start
    };
    let id = site.map_or(g.identities[0], |s| g.servers.get(s).unwrap().id);
    let p = Prompt {
        id,
        resume: g.phase,
        site,
        step: Step::Excavate,
        first: None,
    };
    let Some(s) = site else {
        if g.servers.turn_end && card(id).id == crate::identity::MELIES {
            ask(g, p, Question::Campus);
            return Ok(());
        }
        if g.servers.turn_end && card(id).id == crate::identity::UNTAIAN {
            if g.deal.corp.hand.len() <= 3
                && g.credits[0] > 0
                && untaian_targets(g).next().is_some()
            {
                ask(g, p, Question::Untaian);
            }
            return Ok(());
        }
        if g.servers.turn_end && card(id).id == "jinteki_restoring_humanity" {
            g.credits[0] += 1;
            return Ok(());
        }
        if g.servers.clone_power >= 2 {
            ask(g, p, Question::Filter);
        }
        return Ok(());
    };
    let name = card(id).id.as_str();
    match name {
        "lycian_multi_munition" => derez_lycian(g, s),
        "warm_reception" => warm::begin(g, p),
        "plutus" => {
            if transactions(g).next().is_some() {
                ask(g, p, Question::Plutus);
            }
        }
        "descent" => ask(g, p, Question::Descent),
        "envelopment" => {
            let ice = g.servers.get_mut(s).unwrap();
            ice.power = ice.power.saturating_sub(1);
            ice.extra.spent_power = true;
        }
        "refuge_campaign" => g.credits[0] += 2,
        "public_health_portal" => {
            if !g.deal.corp.deck.is_empty() {
                crate::identity::reveal(g);
            }
            g.credits[0] += 2;
        }
        "ubiquitous_vig" => g.credits[0] += i16::from(g.servers.get(s).unwrap().advancement),
        "superdeep_borehole" => {
            use crate::identity::editorial::{Resume, gain};
            if !gain(g, Resume::Borehole(s)) {
                spend_borehole(g, s)?;
            }
        }
        "cayambe_grid" => {
            if g.servers
                .iter()
                .any(|server| server.id == s.0 && !server.ice.is_empty())
            {
                ask(g, p, Question::Cayambe);
            }
        }
        "janaina_jk_dumont_kindelan" => {
            let c = &mut g.servers.get_mut(s).unwrap().credit;
            *c = c.checked_add(3).ok_or("Too many stored credits")?;
        }
        "cold_site_server" => {
            let p = g.servers.get_mut(s).unwrap();
            p.power = 0;
            p.extra.spent_power = true;
        }
        "dr_vientiane_keeling" => {
            let c = &mut g.servers.get_mut(s).unwrap().power;
            *c = c.checked_add(1).ok_or("Too many power counters")?;
        }
        "public_access_plaza" => g.credits[0] += 1,
        "daily_quest" => g.credits[0] += 3,
        "wall_to_wall" => {
            let single =
                sources(g).any(|(site, piece)| site != s && card(piece.id).kind == Kind::Asset);
            ask(g, p, Question::Wall(Wall { single, used: 0 }));
        }
        "nico_campaign" | "anthill_excavation_contract" | "otto_campaign" => {
            let amount = match name {
                "nico_campaign" => 3,
                "otto_campaign" => 2,
                _ => 4,
            };
            let c = &mut g.servers.get_mut(s).unwrap().credit;
            let n = (*c).min(amount);
            g.credits[0] += i16::from(n);
            *c -= n;
            if *c == 0 {
                trash(g, s, AfterTrash::Campaign)?;
            } else if name == "anthill_excavation_contract" {
                draw(g, 1);
            }
        }
        "bladderwort" => {
            g.credits[0] += 1;
            if g.credits[0] <= 4 {
                crate::encounter::take(
                    g,
                    1,
                    false,
                    Side::Corp,
                    crate::encounter::Resume::CorpTurn,
                )?;
            }
        }
        "svyatogor_excavator" => {
            if installed(g).any(|(other, _)| s != other) {
                p.open(g);
            }
        }
        "nihilo_agent" if g.servers.turn_end => {
            if crate::identity::take_tag(g)? {
                g.servers.nihilo = Some(s);
            } else {
                nihilo(g, s)?;
            }
        }
        "nihilo_agent" => {
            if g.tags > 0 {
                use crate::identity::synapse;
                g.tags -= 1;
                if synapse::removed(g, synapse::Resume::Nihilo)? {
                    return Ok(());
                }
            }
            g.bad_pub = g.bad_pub.saturating_sub(1);
        }
        "phat_gioan_baotixita" => g.servers.get_mut(s).unwrap().power += 1,
        "adrian_seis" | "the_holo_man" | "isaac_liberdade" | "vovo_ozetti" => {
            ask(g, p, Question::Move)
        }
        "reaper_function" => ask(g, p, Question::Reap),
        "clearinghouse" | "idiosyncresis" => ask(g, p, Question::CashOut),
        "balanced_coverage" => {
            if !g.deal.corp.deck.is_empty() {
                ask(g, p, Question::Predict);
            }
        }
        "hearts_and_minds" => {
            if donors(g).next().is_some() {
                ask(g, p, Question::Donor);
            } else {
                extra(g, p);
            }
        }
        "gaslight" => ask(g, p, Question::Search),
        "csr_campaign" => ask(g, p, Question::Draw),
        "charlotte_cacador" => {
            if g.servers.get(s).unwrap().advancement > 0 {
                ask(g, p, Question::Charlotte)
            }
        }
        "luana_campos" => {
            if g.bad_pub > 0 {
                ask(g, p, Question::Luana)
            }
        }
        "cohort_guidance_program" => {
            if !g.deal.corp.hand.is_empty() || g.archives_public.contains(&false) {
                ask(g, p, Question::Cohort)
            }
        }
        "la_costa_grid" => ask(g, p, Question::Costa),
        "federal_fundraising" => {
            if !g.deal.corp.deck.is_empty() {
                ask(g, p, Question::Federal)
            } else if bare(g, s) {
                ask(g, p, Question::Draw)
            }
        }
        _ => return Err("Unsupported Corp trigger"),
    }
    Ok(())
}

fn bare(g: &Game, site: Site) -> bool {
    g.servers.iter().any(|s| s.id == site.0 && s.ice.is_empty())
}

const TYPES: [(&str, Kind); 10] = [
    ("agenda", Kind::Agenda),
    ("asset", Kind::Asset),
    ("ice", Kind::Ice),
    ("operation", Kind::Operation),
    ("upgrade", Kind::Upgrade),
    ("program", Kind::Program),
    ("resource", Kind::Resource),
    ("hardware", Kind::Hardware),
    ("event", Kind::Event),
    ("identity", Kind::Identity),
];

// Check the identities of facedown cards only while resolving the Corp's
// private prompt, never to decide whether to include this trigger in order.
fn targets(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    installed(g).filter(|&(site, _)| crate::servers::advanceable(g.servers.get(site).unwrap()))
}

fn untaian_targets(g: &Game) -> impl Iterator<Item = (Site, CardId)> + '_ {
    targets(g).filter(|&(site, _)| !g.servers.get(site).unwrap().rezzed)
}

fn donors(g: &Game) -> impl Iterator<Item = Action> + '_ {
    let pick = Action {
        kind: "select",
        purpose: Some("removeAdvancement"),
        ..Action::default()
    };
    installed(g)
        .filter(|&(site, _)| {
            g.servers.get(site).unwrap().advancement > 0
                && targets(g).any(|(other, _)| other != site)
        })
        .map(move |(site, id)| Action {
            site: Some(site),
            id: Some(id),
            ..pick
        })
        .chain(g.rig.pieces.iter().enumerate().filter_map(move |(i, p)| {
            (p.advancement > 0 && targets(g).next().is_some()).then_some(Action {
                rig: Some(i),
                id: Some(p.id),
                ..pick
            })
        }))
}

fn extra(g: &mut Game, p: Prompt) {
    if bare(g, p.site.unwrap()) && targets(g).next().is_some() {
        ask(g, p, Question::Extra);
    }
}

pub(super) fn choices(g: &Game, p: Prompt, q: Question, out: &mut Vec<Action>) {
    let mut pick = Action {
        kind: "select",
        ..Action::default()
    };
    match q {
        Question::Plutus => {
            pick.purpose = Some("playOperation");
            out.extend(transactions(g).map(|(i, id)| Action {
                id: Some(id),
                archives: Some(i),
                ..pick
            }));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..pick
            });
        }
        Question::Campus => out.extend(["hq", "rd", "archives"].map(|mode| Action {
            kind: "choice",
            mode: Some(mode),
            ..Action::default()
        })),
        Question::Untaian => {
            pick.purpose = Some("advance");
            out.extend(untaian_targets(g).map(|(site, id)| Action {
                id: Some(id),
                site: Some(site),
                ..pick
            }));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..pick
            });
        }
        Question::Warm | Question::WarmDest(_) | Question::WarmDerez => warm::options(g, p, q, out),
        Question::Predict => {
            out.extend(
                TYPES
                    .into_iter()
                    .map(|(name, _)| name)
                    .chain(["decline"])
                    .map(|mode| Action {
                        kind: "choice",
                        mode: Some(mode),
                        purpose: Some("mode"),
                        ..Action::default()
                    }),
            );
        }
        Question::Donor => {
            out.extend(donors(g));
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                purpose: Some("removeAdvancement"),
                ..Action::default()
            });
        }
        Question::Transfer(_) | Question::Extra => {
            pick.purpose = Some("advance");
            for (site, id) in targets(g) {
                if !matches!(q, Question::Transfer(from) if site == from) {
                    out.push(Action {
                        id: Some(id),
                        site: Some(site),
                        ..pick
                    });
                }
            }
            if matches!(q, Question::Extra) {
                out.push(Action {
                    kind: "choice",
                    mode: Some("decline"),
                    purpose: pick.purpose,
                    ..Action::default()
                });
            }
        }
        Question::Wall(w) => w.choices(g, out),
        Question::WallAdvance(_) => {
            for (site, id) in installed(g).filter(|(site, _)| site.1) {
                out.push(Action {
                    id: Some(id),
                    site: Some(site),
                    purpose: Some("advance"),
                    ..pick
                });
            }
        }
        Question::Operation => {
            for (i, &id) in g.deal.corp.deck.iter().enumerate() {
                if card(id).kind == Kind::Operation {
                    out.push(Action {
                        id: Some(id),
                        stack_slot: Some(i),
                        ..pick
                    });
                }
            }
            out.sort_by_key(|a| a.id);
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..Action::default()
            });
        }
        Question::Move => {
            let origin = p.site.unwrap().0;
            for s in g
                .servers
                .iter()
                .map(|s| s.id)
                .filter(|&name| name != origin)
                .chain(["decline"])
            {
                out.push(Action {
                    kind: "choice",
                    mode: Some(s),
                    purpose: Some("moveUpgrade"),
                    ..Action::default()
                });
            }
        }
        Question::Isaac | Question::Cayambe => {
            pick.purpose = Some("advance");
            let server = p.site.unwrap().0;
            let s = g.servers.iter().find(|s| s.id == server).unwrap();
            for (i, ice) in s.ice.iter().enumerate() {
                if ice.advancement == 0 || matches!(q, Question::Cayambe) {
                    out.push(Action {
                        id: Some(ice.id),
                        site: Some((server, true, i)),
                        ..pick
                    });
                }
            }
            if matches!(q, Question::Isaac) {
                out.push(Action {
                    kind: "choice",
                    purpose: pick.purpose,
                    mode: Some("decline"),
                    ..Default::default()
                });
            }
        }
        Question::Costa | Question::Holo | Question::Advance => {
            pick.purpose = Some("advance");
            for (site, id) in installed(g) {
                if !matches!(q, Question::Advance)
                    && (site.0 != p.site.unwrap().0 || site.1 && matches!(q, Question::Costa))
                {
                    continue;
                }
                out.push(Action {
                    id: Some(id),
                    site: Some(site),
                    ..pick
                });
            }
            if matches!(q, Question::Advance) {
                out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                    rig: Some(i),
                    id: Some(p.id),
                    ..pick
                }));
            }
        }
        Question::Cohort => {
            pick.purpose = Some("trash");
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                out.push(Action {
                    hand: Some(i),
                    id: Some(id),
                    ..pick
                });
            }
            for (i, &id) in g.discard[0].iter().enumerate() {
                if !g.archives_public[i] {
                    out.push(Action {
                        archives: Some(i),
                        id: Some(id),
                        ..pick
                    });
                }
            }
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                purpose: pick.purpose,
                ..Action::default()
            });
        }
        Question::Order(_) | Question::Top => {
            let start = if let Question::Order(n) = q { n } else { 0 };
            pick.purpose = Some(if matches!(q, Question::Top) {
                "trash"
            } else {
                "order"
            });
            let old = out.len();
            for (i, &id) in g.deal.corp.deck.iter().take(3).enumerate().skip(start) {
                out.push(Action {
                    id: Some(id),
                    deck_position: Some(i + 1),
                    ..pick
                });
            }
            out[old..].sort_by_key(|a| a.id);
        }
        _ => {
            let purpose = matches!(
                q,
                Question::Filter | Question::Luana | Question::Draw | Question::Charlotte
            )
            .then_some("draw");
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                purpose,
                ..Action::default()
            }));
        }
    }
}

// Lotus Haze and the end-of-turn upgrades share the actual move. The
// follow-up prompt must return to the timing window that initiated it.
pub(super) fn move_upgrade(g: &mut Game, p: Prompt, dest: &str, follow: Step) {
    let site = p.site.unwrap();
    forget(g, site);
    let old = g.servers.remove_root(site, true);
    let target = g.servers.sites.iter_mut().find(|s| s.id == dest).unwrap();
    let site = (target.id, false, target.root.len());
    target.root.push(old);
    if card(p.id).id == "isaac_liberdade" && target.ice.iter().any(|p| p.advancement == 0) {
        Prompt {
            site: Some(site),
            step: follow,
            ..p
        }
        .open(g);
    }
}

pub(super) fn answer(g: &mut Game, p: Prompt, q: Question, a: Action) -> Result<(), &'static str> {
    let yes = a.answer == Some(true);
    p.restore(g);
    match q {
        Question::Plutus if a.mode != Some("decline") => {
            let i = a.archives.ok_or("Missing transaction")?;
            if !transactions(g).any(|(slot, id)| slot == i && Some(id) == a.id) {
                return Err("Invalid transaction");
            }
            // Defer the next start trigger and mandatory draw until resolution.
            let id = g.discard[0][i];
            g.servers.plutus = Some(id);
            if card(id).id == "petty_cash" {
                // Keep the Archives origin. Plutus waives the play click, but
                // this transaction still grants a click after the income.
                return crate::effects::play_operation(
                    g,
                    Action {
                        dynamic: Some("discard-action"),
                        ..a
                    },
                );
            }
            g.discard[0].remove(i);
            g.archives_public.remove(i);
            let hand = Some(g.deal.corp.hand.len());
            g.deal.corp.hand.push(id);
            return crate::effects::play_operation(
                g,
                Action {
                    hand,
                    archives: None,
                    ..a
                },
            );
        }
        Question::Campus => g.identity.campus = a.mode,
        Question::Untaian => {
            if let Some(s) = a.site {
                if g.credits[0] <= 0
                    || !untaian_targets(g).any(|(t, id)| s == t && Some(id) == a.id)
                {
                    return Err("Illegal Untaian advancement");
                }
                g.credits[0] -= 1;
                g.servers.get_mut(s).unwrap().advancement += 1;
            }
        }
        Question::Warm | Question::WarmDest(_) | Question::WarmDerez => {
            return warm::answer(g, p, q, a);
        }
        Question::Descent if yes => {
            let site = p.site.unwrap();
            forget(g, site);
            let ice = super::uninstall(g, site);
            g.deal.corp.hand.push(ice.id);
        }
        Question::Predict => {
            let top = g.deal.corp.deck[0];
            if TYPES
                .iter()
                .any(|&(name, kind)| Some(name) == a.mode && kind == card(top).kind)
            {
                // The confirmation, unlike the prediction, focuses the top
                // card of R&D for the Corp. Do not move it before the draw.
                ask(
                    g,
                    Prompt {
                        id: top,
                        site: None,
                        ..p
                    },
                    Question::Reveal,
                );
            }
        }
        Question::Reveal if yes => {
            crate::identity::reveal(g);
            g.credits[0] += 2;
        }
        Question::CashOut if yes => {
            let site = p.site.unwrap();
            let n = g.servers.get(site).unwrap().advancement;
            let reward = if card(p.id).id == "clearinghouse" {
                AfterTrash::Clearinghouse(n)
            } else {
                AfterTrash::Idiosyncresis(n)
            };
            trash(g, site, reward)?;
        }
        Question::Donor => {
            if let Some(from) = a.site {
                ask(g, p, Question::Transfer(from));
            } else if a.rig.is_some() {
                return Err("Unsupported Hearts and Minds transfer from the rig");
            } else {
                extra(g, p);
            }
        }
        Question::Transfer(_) | Question::Extra => {
            if let Some(to) = a.site {
                let target = &mut g.servers.get_mut(to).unwrap().advancement;
                *target = target
                    .checked_add(1)
                    .ok_or("Too many advancement counters")?;
            }
            if let Question::Transfer(from) = q {
                let donor = g.servers.get_mut(from).unwrap();
                donor.advancement -= 1;
                donor.extra.spent_advancement = true;
                extra(g, p);
            }
        }
        Question::Wall(w) => w.choose(g, p, a.mode.unwrap()),
        Question::WallAdvance(w) => {
            let target = g.servers.get_mut(a.site.unwrap()).unwrap();
            target.advancement = target
                .advancement
                .checked_add(1)
                .ok_or("Too many advancement counters")?;
            w.next(g, p);
        }
        Question::Charlotte if yes => {
            let target = g.servers.get_mut(p.site.unwrap()).unwrap();
            target.advancement -= 1;
            target.extra.spent_advancement = true;
            g.credits[0] += 4;
            draw(g, 1);
        }
        Question::Search if yes => {
            trash(g, p.site.unwrap(), AfterTrash::Search)?;
        }
        Question::Operation => {
            if let Some(i) = a.stack_slot {
                crate::identity::reveal(g);
                g.deal.corp.hand.push(g.deal.corp.deck.remove(i));
            }
            shuffle_deck(g);
        }
        Question::Move => {
            let dest = a.mode.unwrap();
            if dest != "decline" {
                move_upgrade(g, p, dest, Step::Turn(Question::Isaac));
            }
        }
        Question::Isaac | Question::Cayambe => {
            if let Some(site) = a.site {
                let n = &mut g.servers.get_mut(site).unwrap().advancement;
                *n = n.checked_add(1).ok_or("Too many advancement counters")?;
            }
        }
        Question::Reap if yes => {
            trash(g, p.site.unwrap(), AfterTrash::Reap)?;
        }
        Question::Luana if yes => {
            g.bad_pub -= 1;
            g.servers
                .get_mut(p.site.unwrap())
                .unwrap()
                .extra
                .hosted_bad_pub += 1;
            g.credits[0] += 3;
            draw(g, 1);
        }
        Question::Draw if yes => draw(g, 1),
        Question::Filter if yes => {
            g.servers.clone_power -= 2;
            if !g.deal.corp.deck.is_empty() {
                ask(g, p, Question::Top);
            }
        }
        Question::Top => {
            let n = g.deal.corp.deck.len().min(3);
            let id = g.deal.corp.deck.remove(a.deck_position.unwrap() - 1);
            g.archive(id, false);
            g.deal.corp.hand.extend(g.deal.corp.deck.drain(..n - 1));
        }
        Question::Federal => {
            if yes && g.deal.corp.deck.len() > 1 {
                ask(g, p, Question::Order(0));
            } else if bare(g, p.site.unwrap()) {
                ask(g, p, Question::Draw);
            }
        }
        Question::Order(n) => {
            let id = g.deal.corp.deck.remove(a.deck_position.unwrap() - 1);
            g.deal.corp.deck.insert(n, id);
            if g.deal.corp.deck.len().min(3) > n + 2 {
                ask(g, p, Question::Order(n + 1));
            } else if bare(g, p.site.unwrap()) {
                ask(g, p, Question::Draw);
            }
        }
        Question::Cohort => {
            if let Some(i) = a.hand {
                let id = g.deal.corp.hand.remove(i);
                g.archive(id, false);
                if card(g.identities[0]).id == CLONES {
                    g.servers.clone_power += 1;
                }
                g.credits[0] += 2;
                draw(g, 1);
            } else if let Some(i) = a.archives {
                g.archives_public[i] = true;
                ask(g, p, Question::Advance);
            }
        }
        Question::Advance | Question::Costa | Question::Holo => {
            let holo = matches!(q, Question::Holo);
            let n = if holo {
                g.credits[0] -= 4;
                g.servers.holo_used = Some(g.serial);
                if g.servers.hq_install_turn == Some(g.serial) {
                    2
                } else {
                    3
                }
            } else {
                1
            };
            let counter = if let Some(site) = a.site {
                &mut g.servers.get_mut(site).unwrap().advancement
            } else {
                &mut g.rig.pieces[a.rig.unwrap()].advancement
            };
            *counter = counter
                .checked_add(n)
                .ok_or("Too many advancement counters")?;
            if holo {
                return Ok(());
            }
        }
        _ => {}
    }
    resume(g)
}

fn shuffle_deck(g: &mut Game) {
    if let Some(samples) = &mut g.samples {
        samples.extend((2..=g.deal.corp.deck.len()).rev());
    }
    g.deal.shuffle(true);
}
