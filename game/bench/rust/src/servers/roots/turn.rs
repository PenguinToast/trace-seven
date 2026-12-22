//! Match both players' turn boundaries in the shared window. Only match
//! conditions run here. Card choices and optional targets wait until the
//! physical source resolves, after any earlier moves or interruptions.
use super::*;
use crate::corp::agendas::dividends;
use crate::reactions::{self, StartSource, TurnStart, Window, triggers, turn_start_at};

pub(crate) mod warm;

// Selecting a donor does not spend the counter. These positions stay
// stable through the immediately following mandatory destination pick.
#[derive(Debug, Clone, Copy)]
pub(super) enum Donor {
    Server(Site),
    Rig(usize),
}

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
    Transfer(Donor),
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
                let returned = g.servers.remove_root(site, true);
                g.reactions
                    .selected_to_hq(returned.instance, g.deal.corp.hand.len());
                g.deal.corp.hand.push(returned.id);
            }
            _ => unreachable!(),
        }
        self.next(g, p);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum AfterTrash {
    Excavate,
    Extract,
    Draw,
    GainClicks(u8),
    NoReward,
    Search,
    Reap,
    Clearinghouse(u8),
    Idiosyncresis(u8),
}

pub(crate) fn start(g: &mut Game, w: &mut Window) -> Result<(), &'static str> {
    let own = g.active == Side::Corp;
    if own {
        // Refills precede matching, including the case of no other listeners.
        for p in g.servers.sites.iter_mut().flat_map(|s| &mut s.root) {
            if p.rezzed && card(p.id).id == "mahkota_langit_grid" {
                p.credit = p.credit.max(2);
            }
        }
        if turn_start_at(g.identities[0], StartSource::Identity(Side::Corp))?
            == Some(TurnStart::Clones)
            && !crate::identity::corp(g).is_empty()
        {
            w.push(Source::identity(g, Side::Corp), "turnStart", resolve);
        }
    }
    for (site, p) in rewards::listeners(g) {
        // A faceup agenda is visible on the board. Its turn abilities
        // require counters or score-area ownership, matched separately.
        if !p.rezzed {
            continue;
        }
        let source = if site.1 {
            StartSource::Ice
        } else {
            StartSource::Root
        };
        let Some(rule) = turn_start_at(p.id, source)? else {
            continue;
        };
        // Descent and Envelopment match on both turns even though their
        // effect is inert on the Runner's turn. All other board sources
        // have an own-turn condition, with one previous-turn exception.
        let eligible = match rule {
            TurnStart::Descent | TurnStart::Envelopment => true,
            TurnStart::DailyQuest => {
                own && !g.servers.last_success.contains(&(site.0, g.serial - 1))
            }
            _ => own,
        };
        if !eligible {
            continue;
        }
        w.push(Source::installed(g, site)?, "turnStart", resolve);
    }
    if !own {
        // Match active stolen copies in the physical score-area order.
        // A copy stolen from Archives starts with no countdown at all.
        for (slot, &id) in g.scored[1].iter().enumerate() {
            if triggers(id).stolen_active
                && turn_start_at(id, StartSource::Stolen)? == Some(TurnStart::Vacheron)
                && g.identity
                    .agendas
                    .vacheron
                    .iter()
                    .any(|&(j, n)| j == slot && n > 0)
            {
                w.push(Source::runner_score(g, slot, true)?, "turnStart", countdown);
            }
        }
    }
    Ok(())
}

pub(crate) fn end(g: &mut Game, w: &mut Window) -> Result<(), &'static str> {
    use crate::reactions::TurnEnd::*;
    let own = g.active == Side::Corp;
    if !crate::identity::corp(g).is_empty()
        && let Some(rule) = triggers(g.identities[0]).on_turn_end
    {
        let matches = match rule {
            Melies => true, // chooses a campus or clears it
            Untaian => own,
            Restoring => own && g.archives_public.contains(&false),
            _ => return Err("Unknown Corp end-of-turn identity"),
        };
        if matches {
            w.push(Source::identity(g, Side::Corp), "turnEnd", resolve_end);
        }
    }
    for (site, p) in rewards::listeners(g) {
        let Some(rule) = triggers(p.id).on_turn_end else {
            continue;
        };
        // An agenda in a server does not have its score-area listener.
        if !p.rezzed {
            continue;
        }
        let matches = match rule {
            Lycian => true,
            Adrian | Isaac | Vovo | Phat | Nihilo => own,
            _ => return Err("Unknown installed Corp turn-end source"),
        };
        if matches {
            w.push(Source::installed(g, site)?, "turnEnd", resolve_end);
        }
    }
    // Scored copies follow board sources, in physical score-area order.
    for (slot, &id) in g.scored[0].iter().enumerate() {
        let Some(rule) = triggers(id).on_turn_end else {
            continue;
        };
        let matches = match rule {
            Laboratory => g
                .identity
                .agendas
                .lab
                .iter()
                .any(|&(i, used)| i == slot && used.is_some()),
            Reporting | Books | Ingatan | Sericulture => own && dividends::due(g, slot),
            _ => return Err("Unknown scored turn-end source"),
        };
        if matches {
            w.push(Source::corp_score(g, slot)?, "turnEnd", resolve_end);
        }
    }
    // Delayed abilities follow the live sources in activation order.
    for (index, effect) in g.identity.agendas.lab_end.iter().enumerate() {
        w.push(
            Source::delayed_derez(effect.id, index),
            "turnEnd",
            resolve_end,
        );
    }
    Ok(())
}

fn resolve_end(g: &mut Game, a: Action) -> Result<(), &'static str> {
    use crate::reactions::TurnEnd::*;
    let id = a.id.ok_or("Missing Corp turn-end source")?;
    let rule = triggers(id)
        .on_turn_end
        .ok_or("Missing Corp turn-end listener")?;
    let site = || a.site.ok_or("Missing installed turn-end source");
    let p = Prompt {
        id,
        resume: Phase::End,
        site: a.site,
        step: Step::Excavate,
        first: None,
    };
    g.phase = Phase::End;
    match rule {
        Laboratory => return super::agendas::end(g, a),
        Reporting | Books | Ingatan | Sericulture => return dividends::fire(g, a),
        Melies => {
            if g.active == Side::Corp {
                ask(g, p, Question::Campus);
            } else {
                g.identity.campus = None;
                g.identity.flipped = false;
            }
        }
        Untaian => {
            if g.deal.corp.hand.len() <= 3
                && g.credits[0] > 0
                && untaian_targets(g).next().is_some()
            {
                ask(g, p, Question::Untaian);
            }
        }
        Restoring => g.credits[0] += 1,
        Lycian => {
            let site = site()?;
            derez_lycian(g, site);
            return crate::rig::hosts::after_derez(g, site, reactions::resume);
        }
        Nihilo => {
            if crate::identity::take_tag(g)? {
                g.servers.nihilo = Some(site()?);
            } else {
                nihilo(g, site()?)?;
            }
        }
        Phat => rewards::charge(g, site()?)?,
        Adrian | Isaac | Vovo => ask(g, p, Question::Move),
        _ => return Err("Unknown Corp turn-end effect"),
    }
    resume(g)
}

fn countdown(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let slot = a.runner_score.ok_or("Missing Vacheron source")?;
    let pending = &mut g.identity.agendas.vacheron;
    let i = pending
        .iter()
        .position(|&(j, _)| j == slot)
        .ok_or("Missing Vacheron countdown")?;
    pending[i].1 -= 1;
    if pending[i].1 == 0 {
        pending.remove(i);
        g.points[1] += i16::from(card(g.scored[1][slot]).points.unwrap());
        if g.points[1] >= i16::from(g.goal(Side::Runner)) {
            g.winner = Some(Side::Runner);
            g.reason = Some("points");
            g.phase = Phase::Finished;
        }
    }
    reactions::resume(g)
}

pub(super) fn derez_lycian(g: &mut Game, site: Site) {
    let p = g.servers.get_mut(site).unwrap();
    p.derez();
    p.seen = true;
    p.extra.lycian_types = 0;
}

fn resolve(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.active == Side::Runner {
        // The only matches on the Runner's turn are inert ice.
        return reactions::resume(g);
    }
    g.phase = Phase::Start;
    fire(g, a.site)?;
    resume(g)
}

// A question or nested trigger owns control until its own continuation
// restores the boundary. The shared frame alone chooses the next listener.
pub(super) fn resume(g: &mut Game) -> Result<(), &'static str> {
    if g.winner.is_some() || matches!(g.phase, Phase::Start | Phase::End) {
        reactions::resume(g)?;
    }
    Ok(())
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
        trash(g, site, AfterTrash::NoReward)?;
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

pub(crate) fn trash(g: &mut Game, site: Site, after: AfterTrash) -> Result<(), &'static str> {
    use crate::identity::ob;
    let Some(old) = ob::trash(g, site, ob::After::Turn(after))? else {
        return Ok(());
    };
    reward(g, old.id, after)
}

pub(crate) fn after_ob(g: &mut Game, id: CardId, after: AfterTrash) -> Result<(), &'static str> {
    reward(g, id, after)?;
    if matches!(after, AfterTrash::Extract) {
        crate::effects::finish(g);
        return Ok(());
    }
    resume(g)
}

fn reward(g: &mut Game, id: CardId, after: AfterTrash) -> Result<(), &'static str> {
    match after {
        AfterTrash::Excavate | AfterTrash::Extract => g.credits[0] += 3,
        AfterTrash::GainClicks(n) => g.clicks[0] += n,
        AfterTrash::Draw => draw(g, 1),
        AfterTrash::NoReward => {}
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

/// Return a payout amount only for limited campaigns that trash on
/// depletion. Other income resolves here, potentially pausing for a draw.
fn income(g: &mut Game, p: Prompt) -> Result<Option<u8>, &'static str> {
    #[cfg(feature = "catalog-probe")]
    if let Some(rule) = crate::catalog_probe::income(p.id) {
        use crate::catalog_probe::Condition;
        let site = p.site.ok_or("Missing income site")?;
        let server = || {
            g.servers
                .iter()
                .find(|s| s.id == site.0)
                .ok_or("Missing income server")
        };
        // Each listener matches its owner's turn. Read hand sizes, board
        // and counters only now, after earlier effects and their prompts.
        let eligible = match rule.condition {
            Some(Condition::LargerHq) => {
                let surplus = g
                    .deal
                    .corp
                    .hand
                    .len()
                    .saturating_sub(g.deal.runner.hand.len());
                if surplus > 0 {
                    g.credits[0] += i16::from(rule.payout);
                }
                if surplus >= 3 {
                    ask(g, p, Question::Draw);
                }
                return Ok(None);
            }
            Some(Condition::StoreCycle) => {
                let stored = &mut g
                    .servers
                    .get_mut(site)
                    .ok_or("Missing income asset")?
                    .credit;
                if *stored == 0 {
                    *stored = rule.payout;
                    ask(g, p, Question::Draw);
                } else {
                    let n = (*stored).min(rule.payout);
                    *stored -= n;
                    g.credits[0] += i16::from(n);
                }
                return Ok(None);
            }
            Some(Condition::Unprotected) => server()?.ice.is_empty(),
            Some(Condition::RezzedAsset) => server()?
                .root
                .iter()
                .any(|p| p.rezzed && card(p.id).kind == Kind::Asset),
            None if rule.load > 0 => return Ok(Some(rule.payout)),
            None => true,
        };
        if eligible {
            g.credits[0] += i16::from(rule.payout);
        }
        return Ok(None);
    }
    if card(p.id).id != "refuge_campaign" {
        return Err("Missing campaign rule");
    }
    g.credits[0] += 2;
    Ok(None)
}

fn fire(g: &mut Game, site: Option<Site>) -> Result<(), &'static str> {
    let id = site.map_or(g.identities[0], |s| g.servers.get(s).unwrap().id);
    let p = Prompt {
        id,
        resume: g.phase,
        site,
        step: Step::Excavate,
        first: None,
    };
    use TurnStart::*;
    let Some(s) = site else {
        if turn_start_at(id, StartSource::Identity(Side::Corp))? != Some(Clones) {
            return Err("Unknown Corp turn-start identity");
        }
        if g.servers.clone_power >= 2 {
            ask(g, p, Question::Filter);
        }
        return Ok(());
    };
    let source = if s.1 {
        StartSource::Ice
    } else {
        StartSource::Root
    };
    let rule = turn_start_at(id, source)?.ok_or("Missing Corp turn-start effect")?;
    match rule {
        Warm => warm::begin(g, p),
        Plutus => {
            if transactions(g).next().is_some() {
                ask(g, p, Question::Plutus);
            }
        }
        Descent => ask(g, p, Question::Descent),
        Envelopment => {
            let ice = g.servers.get_mut(s).unwrap();
            ice.power = ice.power.saturating_sub(1);
            ice.extra.spent_power = true;
        }
        Portal => {
            if !g.deal.corp.deck.is_empty() {
                crate::identity::reveal(g);
            }
            g.credits[0] += 2;
        }
        Vig => g.credits[0] += i16::from(g.servers.get(s).unwrap().advancement),
        Borehole => {
            use crate::identity::editorial::{Resume, gain};
            if !gain(g, Resume::Borehole(s)) {
                spend_borehole(g, s)?;
            }
        }
        Cayambe => {
            if g.servers
                .iter()
                .any(|server| server.id == s.0 && !server.ice.is_empty())
            {
                ask(g, p, Question::Cayambe);
            }
        }
        Janaina => {
            let c = &mut g.servers.get_mut(s).unwrap().credit;
            *c = c.checked_add(3).ok_or("Too many stored credits")?;
        }
        ColdSite => {
            let p = g.servers.get_mut(s).unwrap();
            p.power = 0;
            p.extra.spent_power = true;
        }
        Keeling => {
            let c = &mut g.servers.get_mut(s).unwrap().power;
            *c = c.checked_add(1).ok_or("Too many power counters")?;
        }
        Plaza => g.credits[0] += 1,
        DailyQuest => g.credits[0] += 3,
        WallToWall => {
            let single =
                sources(g).any(|(site, piece)| site != s && card(piece.id).kind == Kind::Asset);
            ask(g, p, Question::Wall(Wall { single, used: 0 }));
        }
        Income | Nico | Anthill | Otto => {
            let (amount, after) = match rule {
                Nico => (3, AfterTrash::Draw),
                Otto => (2, AfterTrash::GainClicks(2)),
                Anthill => (4, AfterTrash::Draw),
                Income => {
                    let Some(payout) = income(g, p)? else {
                        return Ok(());
                    };
                    (payout, AfterTrash::NoReward)
                }
                _ => unreachable!(),
            };
            let c = &mut g.servers.get_mut(s).unwrap().credit;
            let n = (*c).min(amount);
            g.credits[0] += i16::from(n);
            *c -= n;
            if *c == 0 {
                trash(g, s, after)?;
            } else if rule == Anthill {
                draw(g, 1);
            }
        }
        Bladderwort => {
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
        Excavator => {
            if installed(g).any(|(other, _)| s != other) {
                p.open(g);
            }
        }
        Nihilo => {
            if g.tags > 0 {
                use crate::identity::synapse;
                g.tags -= 1;
                if synapse::removed(g, synapse::Resume::Nihilo)? {
                    return Ok(());
                }
            }
            g.bad_pub = g.bad_pub.saturating_sub(1);
        }
        Holo => ask(g, p, Question::Move),
        Reaper => ask(g, p, Question::Reap),
        Clearinghouse | Idiosyncresis => ask(g, p, Question::CashOut),
        Balanced => {
            if !g.deal.corp.deck.is_empty() {
                ask(g, p, Question::Predict);
            }
        }
        Hearts => {
            if donors(g).next().is_some() {
                ask(g, p, Question::Donor);
            } else {
                extra(g, p);
            }
        }
        Gaslight => ask(g, p, Question::Search),
        Csr => ask(g, p, Question::Draw),
        Charlotte => {
            if g.servers.get(s).unwrap().advancement > 0 {
                ask(g, p, Question::Charlotte)
            }
        }
        Luana => {
            if g.bad_pub > 0 {
                ask(g, p, Question::Luana)
            }
        }
        Cohort => {
            if !g.deal.corp.hand.is_empty() || g.archives_public.contains(&false) {
                ask(g, p, Question::Cohort)
            }
        }
        Costa => ask(g, p, Question::Costa),
        Federal => {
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
                if !matches!(q, Question::Transfer(Donor::Server(from)) if site == from) {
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
            out.sort_by_key(crate::menu::search_key);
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
            out[old..].sort_by_key(crate::menu::search_key);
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
    let old = g.servers.remove_root(site, true);
    let target = g.servers.sites.iter_mut().find(|s| s.id == dest).unwrap();
    let site = (target.id, false, target.root.len());
    target.root.push(old);
    // Only a moved active copy listens, even if there is no eligible ice.
    let eligible = target.ice.iter().any(|p| p.advancement == 0);
    if card(p.id).id != "isaac_liberdade" || !super::sources(g).any(|(at, _)| at == site) {
        return;
    }
    crate::reactions::immediate(g, "moveGrid", p.id);
    if eligible {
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
            crate::reactions::after_effect(g, |g| {
                g.servers.plutus = None;
                crate::reactions::resume(g)
            })?;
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
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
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
                ask(g, p, Question::Transfer(Donor::Server(from)));
            } else if let Some(slot) = a.rig {
                ask(g, p, Question::Transfer(Donor::Rig(slot)));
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
            } else if matches!(q, Question::Transfer(_)) {
                return Err("Missing advancement destination");
            }
            if let Question::Transfer(from) = q {
                let (counter, spent) = match from {
                    Donor::Server(site) => {
                        let donor = g.servers.get_mut(site).unwrap();
                        (&mut donor.advancement, &mut donor.extra.spent_advancement)
                    }
                    Donor::Rig(slot) => {
                        let donor = &mut g.rig.pieces[slot];
                        (&mut donor.advancement, &mut donor.spent_advancement)
                    }
                };
                *counter = counter
                    .checked_sub(1)
                    .ok_or("Missing advancement counter")?;
                *spent = true;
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
                return reactions::hq::trash(g, &[i], false, |g| {
                    g.credits[0] += 2;
                    draw(g, 1);
                    resume(g)
                });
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
