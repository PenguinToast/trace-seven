//! Native ice encounters. Broken and fired rows remain visible
//! through movement, until the Runner moves inward or jacks out.
use crate::catalog::{Kind, Side, card};
use crate::deal::CardId;
use crate::game::{Action, Game, Phase};
use crate::servers::{Installed, Site};
use serde_json::{Value, json};
pub(crate) mod bypass;
mod entry;
mod exit;
pub(crate) use exit::encounter_end;
mod mycoweb;
pub(crate) mod pass;
pub(crate) use mycoweb::offer_stavka;
mod prevention;
mod printed;
pub(crate) mod psi;
pub(crate) mod trace;
pub(crate) use entry::priority;
pub(crate) mod reactions;
pub(crate) mod row;
pub(crate) mod zato;
pub(crate) use reactions::{Reaction, Resume, pay_net_damage, take};

// All public row indices in an encounter share this representation. Keep
// both endpoints valid: Echo may have zero rows, and grants can fill a word.
pub(crate) type SubMask = u128;
const MAX_ROWS: u8 = SubMask::BITS as u8;

pub(crate) fn first_rows(count: u8) -> SubMask {
    SubMask::MAX
        .checked_shr(u32::from(MAX_ROWS - count))
        .unwrap_or(0)
}

/// The inner ice has left play. Its paid window still refers to that
/// installation until the interrupted encounter resumes.
#[derive(Clone, Debug)]
pub(crate) struct SuspendedEncounter {
    pub(crate) departed: u32,
    approached: Option<u32>,
    outer: Box<Encounter>,
}

#[derive(Clone, Debug)]
pub struct Encounter {
    pub site: Site,
    pub(crate) instance: u32,
    instruction: Option<entry::Instruction>,
    pub ice: CardId,
    pub count: u8,
    // Non-native rows prepended by Stick and Poke use the same public
    // indices for breaking and firing, but never consume printed limits.
    pub(crate) before: u8,
    // Before-rows still belong to this encounter when temporarily hidden.
    hidden_before: u8,
    pending_suppression: Option<bool>,
    pub(crate) after: u8,
    pub(crate) first_by_decoder: bool,
    bankhar: bool,
    // Activation history survives changes to granted or suppressed rows.
    pub(crate) broke_once: bool,
    pub(crate) fully_broken: bool,
    // The sole breaker of the surviving rows can change when Hush removes
    // granted or variable rows. Both sources follow installations, not slots.
    pub(crate) sole_breaker: Option<crate::rig::RigTarget>,
    pub(crate) printed_breaker: Option<crate::rig::RigTarget>,
    pub broken: SubMask,
    pub fired: SubMask,
    // Project a settled row as it was when broken or fired, even after
    // a replacement leaves play or the encounter advances to movement.
    pub(crate) settled_no_end: SubMask,
    pub(crate) settled_bankhar: SubMask,
    pub printed_limit: Option<u8>,
    pub(crate) no_end: bool,
    pub boosts: Vec<i16>,
    pub(crate) gained_types: u32,
    pub(crate) non_killer: bool,
    pub(crate) gold_counted: u8,
    sorocaban_spent: bool,
    chosen: Option<Kind>,
    pub(crate) ended: bool,
    bypassed: bool,
    outer: Option<Outer>,
    pub reduction: i16,
    pub(crate) bonus: i16,
    pending: Pending,
}

// Konjin resumes a live encounter. Sisyphus resumes movement, where the
// original settled subroutines remain visible until the Runner moves inward.
#[derive(Clone, Debug)]
enum Outer {
    Priority(Box<Encounter>),
    Movement(Box<Encounter>, u32),
}

#[derive(Clone, Debug)]
enum Pending {
    None,
    Printed(printed::Prompt),
    Zato(zato::Offer),
    Entry(entry::Prompt),
    Weaken,
    BaklanDerez,
    Crew(crate::rig::RigTarget),
    Bypass(bypass::Prompt),
    Funding(i16),
    Trace(Site, trace::Bid),
    PaidTrace(Site, trace::Committed),
    Trash(Site, row::Trash),
    // The program stays installed until the Corp has picked the resource.
    Colossus(Option<usize>),
    TrashAny {
        gain_after: i16,
    },
    Thunderbolt,
    Sorocaban(Kind),
    Biawak(Kind),
    Bounce(Site),
    Drain,
    Boto(Site),
    Recover(Site),
    RemoveHeap,
    Lethe,
    LetheDestination(usize),
    Arrange {
        site: Site,
        order: [usize; 4],
        used: usize,
    },
    Draw(Site, row::Draw),
    Toll(Site, row::Toll),
    JackOut(Site),
    InspectTop,
    ReturnToDeck,
    VicsekTrash,
    Recycle(Site),
    Advance(Site, row::Advance),
    Protect,
    PassTag,
    Install(Site),
    Inward(Site),
    Destination {
        source: CardId,
        id: CardId,
        hand: Option<usize>,
        archives: Option<usize>,
    },
    Replace(Box<Install>),
}

#[derive(Clone, Debug)]
struct Install {
    inward: Site,
    source: Action,
    trash: Vec<usize>,
}

pub fn strength(e: &Encounter) -> i16 {
    card(e.ice).strength.unwrap_or(0) + e.bonus - e.reduction
}

impl Encounter {
    /// Envelopment prepends variable end-the-run rows to its printed trash.
    /// Other variable and granted rows follow the printed instructions.
    pub(crate) fn printed_start(&self) -> u8 {
        if card(self.ice).id == "envelopment" {
            self.count - self.after - 1
        } else {
            self.before
        }
    }

    /// Counter changes follow the physical ice across repeated encounters.
    pub(crate) fn adjust_ice_bonus(&mut self, delta: i16) {
        let instance = self.instance;
        self.each_layer_mut(|e| {
            if e.instance == instance {
                e.bonus += delta;
            }
        });
    }

    /// A repeated encounter can have two strength caches for the same ice.
    /// A forced one can interrupt another ice whose modifiers also change.
    pub(crate) fn each_layer_mut(&mut self, mut visit: impl FnMut(&mut Encounter)) {
        let mut layer = self;
        loop {
            visit(layer);
            layer = match &mut layer.outer {
                Some(Outer::Priority(parent) | Outer::Movement(parent, _)) => parent,
                None => break,
            };
        }
    }
}

/// Counter placement is not a basic advance action. Keep the live strength
/// delta (including Isaac's first-counter boost) without losing run modifiers.
pub(crate) fn place_advancement(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let bonus = |g: &Game| {
        g.servers
            .iter()
            .find(|s| s.id == site.0)
            .unwrap()
            .ice_bonus(g, site.2)
    };
    let live = site.1 && g.run.as_ref().is_some_and(|r| r.encounter.is_some());
    let before = live.then(|| bonus(g));
    let ice = g.servers.get_mut(site).ok_or("Missing installed card")?;
    ice.advancement = ice.advancement.checked_add(1).ok_or("Too many counters")?;
    if let Some(before) = before {
        let limit = card(ice.id).id == "akhet"
            && ice.advancement == 3
            && !crate::rig::hosts::attached(g, site, "hush");
        let delta = bonus(g) - before;
        if let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut()) {
            e.each_layer_mut(|e| {
                if e.site == site {
                    e.bonus += delta;
                    if limit {
                        e.printed_limit = Some(1);
                    }
                }
            });
        }
    }
    Ok(())
}

fn current(g: &Game) -> &Encounter {
    g.run.as_ref().unwrap().encounter.as_ref().unwrap()
}

fn current_mut(g: &mut Game) -> &mut Encounter {
    g.run.as_mut().unwrap().encounter.as_mut().unwrap()
}

/// CR 6.5.7 also applies to an empty encounter and to the removal of
/// the last unbroken row. Wait for the actual paid window, after entry,
/// payments and install interrupts have all returned.
pub(crate) fn check_priority(g: &mut Game) -> Result<(), &'static str> {
    refresh_rows(g)?;
    let Some(r) = &g.run else { return Ok(()) };
    let Some(e) = &r.encounter else { return Ok(()) };
    if !e.fully_broken
        && e.broken == first_rows(e.count)
        && !e.ended
        && !e.bypassed
        && !r.redirected
        && !r.ended
        && !r.stop_requested
        && matches!(e.pending, Pending::None)
        && g.servers
            .get(e.site)
            .is_some_and(|p| p.instance == e.instance && p.rezzed)
    {
        crate::breakers::priority_full_break(g)?;
    }
    Ok(())
}

/// A pending Corp install remains private through its destination and replacement choices.
pub fn pending_id(g: &Game) -> Option<CardId> {
    if g.side == Side::Corp && g.phase == Phase::EncounterChoice {
        return match &current(g).pending {
            Pending::Replace(p) => p.source.id,
            Pending::Destination { id, .. } => Some(*id),
            _ => None,
        };
    }
    None
}

pub(crate) fn resolving_pass(g: &Game) -> bool {
    g.run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .is_some_and(|e| {
            matches!(
                e.pending,
                Pending::PassTag | Pending::Printed(printed::Prompt::Swap)
            )
        })
}

pub(crate) fn nested(g: &Game) -> bool {
    g.run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .is_some_and(|e| e.outer.is_some())
}

/// Settled rows belong to the encountered installation through movement
/// and run-end choices, even if an encounter-end reaction derezzed it.
/// The viewer's face still determines whether those rows are visible.
pub(crate) fn displayed(g: &Game) -> Option<&Encounter> {
    let run = g.run.as_ref()?;
    if let Some(e) = run.projected_encounter() {
        return (g.servers.get(e.site)?.instance == e.instance).then_some(e);
    }
    let (instance, e) = run.baklan_rows.as_deref()?;
    (g.servers.get(e.site)?.instance == *instance).then_some(e)
}

/// Overlay the encounter-specific part of an already projected server list.
pub fn projection(g: &Game, servers: &mut Value) {
    let Some(e) = displayed(g) else {
        return;
    };
    let i = g.servers.iter().position(|s| s.id == e.site.0).unwrap();
    let face = &mut servers[i]["ice"][e.site.2];
    if !face["id"].is_null() {
        overlay(e, face);
    }
}

fn overlay(e: &Encounter, face: &mut Value) {
    face["strength"] = json!(strength(e));
    if face["subs"]
        .as_array()
        .is_none_or(|rows| rows.len() != usize::from(e.count))
    {
        face["subs"] = json!(vec![[0, 0]; usize::from(e.count)]);
    }
    for n in 0..e.count {
        face["subs"][n as usize] = json!([(e.broken >> n) & 1, (e.fired >> n) & 1]);
    }
}

/// A borrowed row has the same face as the installed ice. It never inherits
/// the broken or fired flags of the current encounter.
pub(crate) fn standalone_focus(g: &Game, site: Site) -> Value {
    let index = g.servers.iter().position(|s| s.id == site.0).unwrap();
    let mut face = g.servers.projection(g, Some(g.side))[index]["ice"][site.2].take();
    crate::rig::hosts::project_ice(g, site, &mut face, &mut g.rig.projection());
    face
}

pub(crate) fn focus_source(g: &Game) -> Option<crate::tensor::focus::Source> {
    use crate::tensor::focus::Source;
    if let Some(site) = g.rig.shackleton {
        return Some(Source::Site(site));
    }
    let run = g.run.as_ref()?;
    let e = run.encounter.as_ref()?;
    let incoming = |hand: Option<usize>, archive: Option<usize>| {
        hand.map(Source::Hq)
            .or_else(|| archive.map(Source::Archive))
    };
    match &e.pending {
        Pending::Entry(entry::Prompt::Rig(i)) => Some(Source::Rig(*i)),
        Pending::Entry(entry::Prompt::Event) => Some(Source::Playing),
        Pending::Replace(p) => incoming(p.source.hand, p.source.archives),
        Pending::Destination { hand, archives, .. } => incoming(*hand, *archives),
        Pending::Draw(site, _)
        | Pending::Arrange { site, .. }
        | Pending::Advance(site, _)
        | Pending::Toll(site, _)
        | Pending::JackOut(site)
        | Pending::Recycle(site)
        | Pending::Bounce(site)
        | Pending::Trash(site, _)
        | Pending::Install(site)
        | Pending::Inward(site)
        | Pending::Boto(site)
        | Pending::Recover(site)
        | Pending::Trace(site, trace::Bid::Corp(..) | trace::Bid::Runner(..)) => {
            Some(Source::Site(*site))
        }
        Pending::Printed(printed::Prompt::Mycoweb(state)) => Some(Source::Site(state.site())),
        Pending::Zato(p) => Some(Source::Site(p.grid)),
        Pending::Bypass(bypass::Prompt::Capybara(i)) => Some(Source::Rig(*i)),
        Pending::Bypass(bypass::Prompt::Jeitinho(i)) => Some(Source::Heap(*i)),
        Pending::InspectTop => Some(Source::Deck),
        Pending::Trace(_, bid) => bid.focus_source(g),
        Pending::Printed(printed::Prompt::Psi(psi::Bid::Funding(..)))
        | Pending::Funding(_)
        | Pending::Crew(_) => crate::rig::credits::focus_source(g, None),
        _ => Some(Source::Site(e.site)),
    }
}

pub fn focus(g: &Game) -> Value {
    if crate::reactions::ordering(g) {
        return Value::Null;
    }
    if g.rig.shackleton.is_some() {
        return crate::breakers::focus(g);
    }
    if let Some(offer) = crate::run::trash::Offer::current(g) {
        return offer.focus(g);
    }
    let e = current(g);
    match &e.pending {
        Pending::Printed(printed::Prompt::Psi(bid @ psi::Bid::Funding(..))) => return bid.focus(g),
        Pending::Printed(printed::Prompt::Mycoweb(state)) => {
            if let Some(face) = state.focus(g) {
                return face;
            }
        }
        Pending::Zato(p) => return p.focus(g),
        Pending::Entry(q) => return q.focus(g),
        Pending::Bypass(q) => return q.focus(g),
        Pending::Trace(site, bid) => {
            if let Some(face) = bid.focus(g) {
                return face;
            }
            if *site != e.site {
                return standalone_focus(g, *site);
            }
        }
        Pending::InspectTop => {
            let id = g.deal.corp.deck[0];
            let mut face = json!({"id":card(id).id});
            if let Some(n) = crate::servers::requirement(g, id) {
                face["advancement"] = json!(n);
            }
            return face;
        }
        Pending::Draw(site, _)
        | Pending::Arrange { site, .. }
        | Pending::Advance(site, _)
        | Pending::Toll(site, _)
        | Pending::JackOut(site)
        | Pending::Recycle(site)
        | Pending::Bounce(site)
        | Pending::Trash(site, _)
        | Pending::Install(site)
        | Pending::Inward(site)
        | Pending::Boto(site)
        | Pending::Recover(site)
            if *site != e.site =>
        {
            return standalone_focus(g, *site);
        }
        Pending::Funding(_) | Pending::Crew(_) => {
            return crate::rig::credits::focus(g, || Value::Null);
        }
        Pending::Replace(p) => {
            let mut face = json!({"id":card(p.source.id.unwrap()).id});
            if p.source.archives.is_some_and(|i| !g.archives_public[i]) {
                face["facedown"] = json!(true);
            }
            return face;
        }
        Pending::Destination { id, archives, .. } => {
            return row::install_focus(g, *id, *archives);
        }
        _ => {}
    }
    // A route swap can hide the rows of a still-resolving forced
    // encounter. Show the same installation and flags as the board.
    if displayed(g).is_none_or(|shown| shown.instance != e.instance) {
        return standalone_focus(g, e.site);
    }
    let mut face = g
        .servers
        .get(e.site)
        .unwrap()
        .projection(e.site.0.starts_with("remote"), Some(g.side));
    overlay(e, &mut face);
    if g.rig.pieces.iter().any(|p| p.host == Some(e.site)) {
        let mut rig = g.rig.projection();
        crate::breakers::projection(g, &mut rig);
        crate::rig::hosts::attach(g, e.site, &mut face, &mut rig);
    }
    face
}

pub fn start(g: &mut Game, site: Site) -> Result<(), &'static str> {
    enter(g, site, None)
}

/// A breach lends control to the ordinary encounter resolver. Installed
/// ice has its full text even when a detached individual row would not
/// be supported. Returning from the encounter never passes this ice.
pub(crate) fn from_access(g: &mut Game, site: Site, id: CardId) -> Result<(), &'static str> {
    let run = g.run.as_mut().ok_or("Missing interrupted access")?;
    if run.access_encounter.is_some() || run.encounter.is_some() || run.access_server() != site.0 {
        return Err("Invalid access encounter");
    }
    let ice = g.servers.get(site).ok_or("Missing access ice")?;
    run.access_encounter = Some(id);
    run.access_ice = Some(ice.instance);
    run.archived_ice = None;
    start(g, site)
}

pub(crate) fn repeat(g: &mut Game, site: Site) -> Result<(), &'static str> {
    let instance = g.servers.get(site).ok_or("Missing repeated ice")?.instance;
    let outer = g
        .run
        .as_mut()
        .and_then(|r| r.encounter.take())
        .filter(|e| e.site == site)
        .ok_or("Missing passed ice for repeat encounter")?;
    enter(g, site, Some(Outer::Movement(Box::new(outer), instance)))
}

fn base_rows(site: Site, p: &Installed, suppressed: bool) -> u8 {
    let ice = card(p.id);
    match ice.id.as_str() {
        _ if suppressed => ice.printed.rows,
        "winchester" if site.0 == "hq" => 3,
        "envelopment" => p.power.saturating_add(1),
        "echo" => p.power,
        _ => ice.printed.rows,
    }
}

fn installed_rows(
    g: &Game,
    site: Site,
    p: &Installed,
    suppressed: bool,
) -> Result<(u8, u8), &'static str> {
    let ice = p.id;
    let name = card(ice).id.as_str();
    let count = base_rows(site, p, suppressed);
    let (extra, after) = if suppressed {
        (0, 0)
    } else {
        let r = g.run.as_ref().unwrap();
        (r.extra_rows(p.instance), r.thunderbolt_rows(p.instance))
    };
    let count = count.checked_add(extra).ok_or("Too many subroutines")?;
    // Echo has no printed rows. Hush also prevents power counters on rez,
    // so a rezzed Echo can remain at zero even after Hush moves away.
    if (count == 0 && !matches!(name, "konjin" | "echo")) || count > MAX_ROWS {
        return Err("Unsupported number of ice subroutines");
    }
    Ok((count, after))
}

fn printed_limit(p: &Installed, suppressed: bool, restricted: bool, count: u8) -> Option<u8> {
    if restricted || !suppressed && card(p.id).id == "akhet" && p.advancement >= 3 {
        Some(1)
    } else {
        suppressed.then_some(count)
    }
}

/// The first or last resolved Hush changes strength immediately. The current
/// encounter keeps its instructions through any remaining choices in this effect.
pub(crate) fn suppression_changed(
    g: &mut Game,
    site: Site,
    suppressed: bool,
) -> Result<(), &'static str> {
    // Rime modifies every ice on its server. This can change the strength
    // of an encounter with a different host, without affecting its rows.
    if g.servers
        .get(site)
        .is_some_and(|p| p.rezzed && card(p.id).id == "rime")
        && let Some(e) = g.run.as_mut().and_then(|r| r.encounter.as_mut())
        && e.site.0 == site.0
    {
        e.bonus += if suppressed { -1 } else { 1 };
    }
    let Some(run) = g.run.as_ref() else {
        return Ok(());
    };
    let Some(e) = run.encounter.as_ref().filter(|e| e.site == site) else {
        return Ok(());
    };
    if !g
        .servers
        .get(site)
        .is_some_and(|p| p.rezzed && p.instance == e.instance)
    {
        return Ok(());
    }
    let server = g
        .servers
        .iter()
        .find(|s| s.id == site.0)
        .ok_or("Missing host server")?;
    let bonus = server.host_bonus(g, site.2);
    let e = current_mut(g);
    e.bonus += if suppressed { -bonus } else { bonus };
    // Opposite transitions before a refresh leave all original rows intact.
    e.pending_suppression = (e.pending_suppression != Some(!suppressed)).then_some(suppressed);
    Ok(())
}

/// Like refreshSubs, reconcile at reaction matching, encounter priority or
/// the next instruction. A surviving printed row keeps its status and source.
pub(crate) fn refresh_rows(g: &mut Game) -> Result<(), &'static str> {
    let Some(run) = &g.run else { return Ok(()) };
    let Some(e) = &run.encounter else {
        return Ok(());
    };
    let Some(suppressed) = e.pending_suppression else {
        return Ok(());
    };
    if e.ended || e.bypassed || run.ended || run.redirected {
        return Ok(());
    }
    let Some(p) = g
        .servers
        .get(e.site)
        .filter(|p| p.rezzed && p.instance == e.instance)
    else {
        return Ok(());
    };
    let (rows, after) = installed_rows(g, e.site, p, suppressed)?;
    let limit = printed_limit(
        p,
        suppressed,
        run.restricted_ice.contains(&p.instance),
        rows,
    );
    let before = if suppressed { 0 } else { e.hidden_before };
    let count = rows
        .checked_add(before)
        .filter(|&n| n <= MAX_ROWS)
        .ok_or("Too many restored subroutines")?;
    let printed = card(p.id).printed.rows.min(rows).min(e.count - e.before);
    let keep = first_rows(printed);
    let from = e.printed_start();
    let e = current_mut(g);
    e.pending_suppression = None;
    e.hidden_before = e.before;
    e.sole_breaker = e.printed_breaker;
    e.before = before;
    e.count = count;
    e.after = after;
    e.printed_limit = limit;
    let to = e.printed_start();
    for mask in [
        &mut e.broken,
        &mut e.fired,
        &mut e.settled_no_end,
        &mut e.settled_bankhar,
    ] {
        *mask = if printed == 0 {
            0
        } else {
            ((*mask >> from) & keep) << to
        };
    }
    Ok(())
}

fn enter(g: &mut Game, site: Site, outer: Option<Outer>) -> Result<(), &'static str> {
    let p = g.servers.get(site).ok_or("Missing encountered ice")?;
    let ice = p.id;
    let server = g.servers.iter().find(|s| s.id == site.0).unwrap();
    let suppressed = crate::rig::hosts::attached(g, site, "hush");
    let (count, after) = installed_rows(g, site, p, suppressed)?;
    g.run.as_mut().unwrap().last_ice = Some(p.instance);
    g.run.as_mut().unwrap().encounters += 1;
    // Consumed on encounter, even if the Runner bypasses or breaks every row.
    let bankhar = g.rig.bankhar == Some((g.serial, site.0));
    if bankhar {
        g.rig.bankhar = None;
    }
    g.run.as_mut().unwrap().encounter = Some(Encounter {
        site,
        instance: p.instance,
        instruction: None,
        ice,
        count,
        before: 0,
        hidden_before: 0,
        pending_suppression: None,
        after,
        first_by_decoder: false,
        bankhar,
        broke_once: false,
        fully_broken: false,
        sole_breaker: None,
        printed_breaker: None,
        broken: 0,
        fired: 0,
        settled_no_end: 0,
        settled_bankhar: 0,
        no_end: false,
        printed_limit: printed_limit(
            p,
            suppressed,
            g.run.as_ref().unwrap().restricted_ice.contains(&p.instance),
            count,
        ),
        boosts: Vec::new(),
        gained_types: u32::from(p.extra.lycian_types),
        non_killer: false,
        gold_counted: 0,
        sorocaban_spent: false,
        chosen: None,
        ended: false,
        bypassed: false,
        outer,
        reduction: 0,
        bonus: g.run.as_ref().unwrap().strength_bonus(p.instance)
            + server.rime_bonus(g)
            + server.ice_bonus(g, site.2),
        pending: Pending::None,
    });
    crate::rig::hosts::encounter(g, site);
    g.side = Side::Runner;
    g.passed = false;
    if g.run.as_ref().unwrap().stop_requested {
        // A subsequent effect can still create an encounter, including
        // its end reactions, but it cannot reopen breaker priority.
        return encounter_end(g, after_stop);
    }
    entry::begin(g)
}

pub(crate) fn declined_bypass(g: &mut Game) -> Result<(), &'static str> {
    entry::take_prompt(g)?;
    priority(g)
}

fn toll(g: &Game) -> i16 {
    match card(current(g).ice).id.as_str() {
        "f2p" | "attini" => 2,
        "n_pot" | "lamplighter" | "lionsmane" => 3,
        _ => 4,
    }
}

pub(crate) fn native_payment(g: &mut Game) -> Result<(), &'static str> {
    pay(g, toll(g), None)
}

fn bran_options(g: &Game, out: &mut Vec<Action>) {
    let e = current(g);
    let purpose = if let Pending::Replace(p) = &e.pending {
        let s = g.servers.iter().find(|s| s.id == p.inward.0).unwrap();
        for (i, q) in s.ice.iter().enumerate() {
            if !p.trash.contains(&i) {
                out.push(Action {
                    kind: "select",
                    purpose: Some("replace"),
                    site: Some((s.id, true, i)),
                    id: Some(q.id),
                    ..Action::default()
                });
            }
        }
        "replace"
    } else if let Pending::Inward(site) = e.pending {
        for (archives, row) in [(false, &g.deal.corp.hand), (true, &g.discard[0])] {
            for (i, &id) in row.iter().enumerate() {
                if card(id).kind == Kind::Ice {
                    out.push(Action {
                        kind: "select",
                        purpose: Some("install"),
                        fixed_server: Some(site.0),
                        id: Some(id),
                        hand: (!archives).then_some(i),
                        archives: archives.then_some(i),
                        ..Action::default()
                    });
                }
            }
        }
        "install"
    } else {
        return;
    };
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: Some(purpose),
        ..Action::default()
    });
}

fn choices(g: &Game) -> [Action; 2] {
    let e = current(g);
    let a = Action {
        kind: "choice",
        purpose: Some("mode"),
        ..Action::default()
    };
    if matches!(e.pending, Pending::JackOut(_))
        || (card(e.ice).id == "lionsmane" && (e.fired >> e.before) & 4 != 0)
    {
        return [true, false].map(|b| Action {
            purpose: Some("jackOut"),
            answer: Some(b),
            ..a
        });
    }
    if matches!(card(e.ice).id.as_str(), "pulse" | "jaguarundi") {
        return [
            Action {
                mode: Some("spend"),
                click_cost: Some(1),
                ..a
            },
            Action {
                mode: Some("resolve"),
                ..a
            },
        ];
    }
    if card(e.ice).id == "semak_samun" {
        return ["end", "damage"].map(|mode| Action {
            mode: Some(mode),
            ..a
        });
    }
    if matches!(
        card(e.ice).id.as_str(),
        "lamplighter" | "lionsmane" | "attini"
    ) {
        return [
            Action {
                mode: Some("pay"),
                credit_cost: Some(toll(g)),
                ..a
            },
            Action {
                mode: Some("resolve"),
                ..a
            },
        ];
    }
    let tag = Action {
        mode: Some("take-tag"),
        ..a
    };
    if e.fired == 0 {
        [
            Action {
                mode: Some("end"),
                ..a
            },
            tag,
        ]
    } else {
        [
            tag,
            Action {
                mode: Some("pay"),
                credit_cost: Some(4),
                ..a
            },
        ]
    }
}

fn subtype(id: CardId, name: &str) -> bool {
    card(id).subtypes.iter().any(|s| s == name)
}

// Match canPayIceDamage in the modern 613-print pool. No card here
// mandates net damage prevention. Optional prevention cannot interrupt
// a cost. The historical referee still offers the old alternatives.
fn can_pay_net_damage(g: &Game, amount: usize) -> bool {
    g.menu_pool.is_none() || g.deal.runner.hand.len() >= amount
}

pub fn options(g: &Game, out: &mut Vec<Action>) {
    if g.phase == Phase::EncounterChoice {
        if g.rig.shackleton.is_some() {
            return crate::run::yes_no(out);
        }
        if let Pending::Printed(p) = current(g).pending {
            return p.options(g, out);
        }
        if card(current(g).ice).id == "seraph"
            && current(g).fired == 0
            && matches!(current(g).pending, Pending::None)
        {
            let modes: &[_] = if can_pay_net_damage(g, 2) {
                &["credits", "net", "tag"]
            } else {
                &["credits", "tag"]
            };
            out.extend(modes.iter().map(|&mode| Action {
                kind: "choice",
                mode: Some(mode),
                purpose: Some("mode"),
                ..Default::default()
            }));
            return;
        }
        if let Pending::Zato(p) = current(g).pending {
            p.options(g, out);
            return;
        }
        if matches!(current(g).pending, Pending::Protect) {
            crate::approach::sacrifice::options(g, current(g).site, out);
            return;
        }
        if let Pending::Entry(q) = &current(g).pending {
            q.options(g, out);
            return;
        }
        if let Pending::Bypass(q) = &current(g).pending {
            return q.options(g, out);
        }
        if let Pending::Trace(_, bid) = current(g).pending {
            return bid.options(g, out);
        }
        if matches!(
            current(g).pending,
            Pending::Draw(..)
                | Pending::Toll(..)
                | Pending::InspectTop
                | Pending::ReturnToDeck
                | Pending::Advance(..)
                | Pending::Drain
                | Pending::Recover(_)
                | Pending::RemoveHeap
                | Pending::Lethe
                | Pending::LetheDestination(_)
                | Pending::Arrange { .. }
                | Pending::Boto(_)
                | Pending::TrashAny { .. }
                | Pending::Thunderbolt
                | Pending::Colossus(_)
                | Pending::Sorocaban(_)
                | Pending::Biawak(_)
                | Pending::Bounce(_)
                | Pending::Recycle(_)
                | Pending::Install(_)
                | Pending::Destination { .. }
        ) {
            printed_options(g, out);
        } else if let Pending::Trash(_, target) = current(g).pending {
            target.options(g, out);
        } else if g.side == Side::Corp {
            bran_options(g, out);
        } else if matches!(current(g).pending, Pending::Funding(_) | Pending::Crew(_)) {
            out.extend(crate::rig::credits::choices(g).map(|n| Action {
                kind: "choice",
                contribution: Some(n),
                ..Action::default()
            }));
        } else {
            out.extend(choices(g));
        }
        return;
    }
    if g.side == Side::Runner
        && g.run
            .as_ref()
            .is_some_and(|r| r.encounter.is_none() || r.redirected)
    {
        crate::rig::priority(g, out);
    } else if g.side == Side::Runner {
        crate::rig::arissana(g, out);
        crate::breakers::options(g, out);
    } else {
        crate::servers::roots::paid_options(g, out);
    }
    out.push(Action {
        kind: "continue",
        ..Action::default()
    });
}

// Callers without a supported continuation fail before producing any
// subsequent prompt if another decision is required.
#[cfg(test)]
pub(crate) fn damage(g: &mut Game, n: usize) -> Result<(), &'static str> {
    take(g, n, false, Side::Corp, Resume::Unsupported).map(|_| ())
}

#[cfg(test)]
pub(crate) fn runner_damage(g: &mut Game, n: usize) -> Result<(), &'static str> {
    take(g, n, false, Side::Runner, Resume::Unsupported).map(|_| ())
}

#[cfg(test)]
pub(crate) fn runner_core_damage(g: &mut Game, n: usize) -> Result<(), &'static str> {
    take(g, n, true, Side::Runner, Resume::Unsupported).map(|_| ())
}

fn ask(g: &mut Game, pending: Pending) -> Result<(), &'static str> {
    current_mut(g).pending = pending;
    g.phase = Phase::EncounterChoice;
    g.side = Side::Corp;
    Ok(())
}

fn ask_program(g: &mut Game) -> Result<(), &'static str> {
    ask(g, Pending::Trash(current(g).site, row::Trash::Program))
}

fn bounce(g: &mut Game, site: Site) -> Result<bool, &'static str> {
    if g.rig.pieces.is_empty() {
        return Ok(false);
    }
    ask(g, Pending::Bounce(site))?;
    Ok(true)
}

fn printed_options(g: &Game, out: &mut Vec<Action>) {
    let mut pick = Action {
        kind: "select",
        ..Action::default()
    };
    match current(g).pending {
        Pending::Biawak(kind) if !g.rig.has_kind(kind) => {
            out.extend(["end", "trash"].map(|mode| Action {
                kind: "choice",
                mode: Some(mode),
                purpose: Some("mode"),
                ..Default::default()
            }));
            return;
        }
        Pending::Bounce(_) => return row::bounce_options(g, out),
        Pending::TrashAny { .. }
        | Pending::Thunderbolt
        | Pending::Colossus(_)
        | Pending::Sorocaban(_)
        | Pending::Biawak(_) => {
            out.extend(
                g.rig
                    .pieces
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| {
                        if matches!(current(g).pending, Pending::Colossus(_)) {
                            return card(p.id).kind == Kind::Resource;
                        }
                        if let Pending::Sorocaban(kind) | Pending::Biawak(kind) = current(g).pending
                        {
                            return card(p.id).kind == kind;
                        }
                        true
                    })
                    .map(|(i, p)| Action {
                        rig: Some(i),
                        id: Some(p.id),
                        purpose: (!matches!(current(g).pending, Pending::Thunderbolt))
                            .then_some("trash"),
                        ..pick
                    }),
            );
            if matches!(
                current(g).pending,
                Pending::Biawak(_) | Pending::Thunderbolt
            ) {
                out.push(Action {
                    kind: "choice",
                    purpose: matches!(current(g).pending, Pending::Biawak(_)).then_some("trash"),
                    mode: Some("decline"),
                    ..Default::default()
                });
            }
            return;
        }
        Pending::Drain => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                purpose: Some("optional"),
                ..Action::default()
            }));
            return;
        }
        Pending::Arrange { order, used, .. } => {
            let start = out.len();
            for (i, &id) in g.deal.corp.deck.iter().take(4).enumerate() {
                if !order[..used].contains(&i) {
                    out.push(Action {
                        id: Some(id),
                        purpose: Some("order"),
                        deck_position: Some(i + 1),
                        ..pick
                    });
                }
            }
            out[start..].sort_by_key(crate::menu::search_key);
            return;
        }
        Pending::RemoveHeap => {
            out.extend(g.discard[1].iter().enumerate().map(|(i, &id)| Action {
                heap: Some(i),
                id: Some(id),
                ..pick
            }));
            return;
        }
        Pending::LetheDestination(_) => {
            out.extend([true, false].map(|top| Action {
                kind: "choice",
                first_option: Some(top),
                ..Default::default()
            }));
            return;
        }
        Pending::Recover(_) | Pending::Lethe => {
            pick.purpose = matches!(current(g).pending, Pending::Recover(_)).then_some("recover");
            for (i, &id) in g.discard[0].iter().enumerate() {
                out.push(Action {
                    archives: Some(i),
                    id: Some(id),
                    ..pick
                });
            }
        }
        Pending::Boto(_) | Pending::ReturnToDeck => {
            pick.purpose = Some(if matches!(current(g).pending, Pending::Boto(_)) {
                "trash"
            } else {
                "returnToDeck"
            });
            for (i, &id) in g.deal.corp.hand.iter().enumerate() {
                out.push(Action {
                    hand: Some(i),
                    id: Some(id),
                    ..pick
                });
            }
        }
        Pending::Install(site) => {
            let name = &card(g.servers.get(site).unwrap().id).id;
            return row::install_options(g, name, out);
        }
        Pending::Destination { source, id, .. } => {
            return row::install_destinations(g, &card(source).id, id, out);
        }
        Pending::Draw(_, draw) => return draw.options(out),
        Pending::Toll(_, toll) => return toll.options(out),
        Pending::InspectTop => {
            out.extend([true, false].map(|answer| Action {
                kind: "choice",
                answer: Some(answer),
                ..Action::default()
            }));
            return;
        }
        Pending::Recycle(_) => return row::recycle_options(g, out),
        Pending::Advance(_, kind) => return kind.options(g, out),
        _ => unreachable!(),
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: pick.purpose,
        ..Action::default()
    });
}

fn printed_choice(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut valid = vec![];
    printed_options(g, &mut valid);
    if !valid.contains(&a) {
        return Err("Invalid printed ice choice");
    }
    match current(g).pending {
        Pending::Drain => {
            if a.answer == Some(true) {
                let s = current(g).site;
                let target = g.servers.get_mut(s).unwrap();
                target.advancement -= 1;
                target.extra.spent_advancement = true;
                crate::rig::credits::corp_loss(g, 3);
            }
        }
        Pending::Biawak(_) => {
            if let Some(slot) = a.rig {
                crate::servers::roots::corp_trash(g, slot)?;
            } else if a.mode != Some("trash") {
                current_mut(g).pending = Pending::None;
                g.side = Side::Runner;
                g.phase = Phase::EncounterIce;
                return crate::rig::Stop::Fire.attempt(g);
            }
        }
        Pending::Colossus(program) => {
            // Both choices refer to the intact rig. As in Match.trashBatch,
            // direct targets enter the heap in selection order before children.
            let resource = a.rig.unwrap();
            let targets: &[usize] = match program {
                Some(i) => &[i, resource],
                None => &[resource],
            };
            crate::servers::roots::utility::corp_trash_batch(g, targets)?;
        }
        Pending::Thunderbolt => {
            let Some(i) = a.rig else {
                current_mut(g).pending = Pending::None;
                g.phase = Phase::EncounterIce;
                return crate::rig::Stop::Fire.attempt(g);
            };
            // A single Runner trash owns the host. The shared removal path
            // discards its descendants as game trash before memory review.
            crate::rig::runner_trash(g, i);
        }
        Pending::TrashAny { .. } | Pending::Sorocaban(_) => {
            if matches!(current(g).pending, Pending::Sorocaban(_)) {
                current_mut(g).sorocaban_spent = true;
            }
            let i = a.rig.unwrap();
            crate::servers::roots::corp_trash(g, i)?;
        }
        Pending::Arrange {
            site,
            mut order,
            used,
        } => {
            // Preserve the actual positions (including duplicates) until the
            // last pair is ordered, then move the prefix as one operation.
            let n = g.deal.corp.deck.len().min(4);
            order[used] = a.deck_position.unwrap() - 1;
            if used + 2 < n {
                return ask(
                    g,
                    Pending::Arrange {
                        site,
                        order,
                        used: used + 1,
                    },
                );
            }
            order[n - 1] = (0..n).find(|k| !order[..n - 1].contains(k)).unwrap();
            let top = order.map(|slot| g.deal.corp.deck[slot]);
            g.deal.corp.deck[..n].copy_from_slice(&top[..n]);
            g.run.as_mut().unwrap().reorder_rd(&order[..n]);
        }
        Pending::RemoveHeap => {
            let id = crate::rig::remove_heap(g, a.heap.unwrap());
            g.servers.removed.push(id);
        }
        Pending::Lethe => {
            if let Some(i) = a.archives {
                return ask(g, Pending::LetheDestination(i));
            }
        }
        Pending::LetheDestination(i) => {
            use crate::run::AccessLocation;
            let pos = if a.first_option.unwrap() {
                0
            } else {
                g.deal.corp.deck.len()
            };
            g.run
                .as_mut()
                .unwrap()
                .move_access(AccessLocation::Archives(i), AccessLocation::Rd(pos));
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
            let id = g.discard[0].remove(i);
            g.deal.corp.deck.insert(pos, id);
        }
        Pending::Bounce(_) => crate::rig::hosts::return_to_grip(g, a.rig.unwrap())?,
        Pending::InspectTop => {
            if a.answer == Some(true) {
                g.deal.corp.deck.rotate_left(1);
                g.run.as_mut().unwrap().bottom_rd(g.deal.corp.deck.len());
            }
        }
        Pending::ReturnToDeck => {
            if let Some(i) = a.hand {
                use crate::run::AccessLocation;
                let run = g.run.as_mut().unwrap();
                run.move_access(AccessLocation::Hq(i), AccessLocation::Rd(0));
                run.leave_hq(&[i]);
                g.deal.corp.deck.insert(0, g.deal.corp.hand.remove(i));
            }
        }
        Pending::Boto(_) => {
            let Some(i) = a.hand else {
                return finish_printed(g);
            };
            return crate::reactions::hq::trash(g, &[i], false, |g| {
                // The trash window suspends the prompt. Only the firing ice
                // can have its stop suppressed by the current encounter.
                let Pending::Boto(site) = current(g).pending else {
                    return Err("Missing HQ trash source");
                };
                g.side = Side::Runner;
                row::stop(g, site).attempt(g)
            });
        }
        Pending::Recover(_) => {
            if let Some(i) = a.archives {
                use crate::run::AccessLocation;
                let pos = g.deal.corp.hand.len();
                let run = g.run.as_mut().unwrap();
                run.move_access(AccessLocation::Archives(i), AccessLocation::Hq(pos));
                // Moving through Archives invalidates the old hand visibility.
                run.add_hidden_hq(pos..pos + 1);
                g.reactions
                    .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
                g.deal.corp.hand.push(g.discard[0].remove(i));
            }
        }
        Pending::Install(site) => {
            if let Some(id) = a.id {
                return ask(
                    g,
                    Pending::Destination {
                        source: g.servers.get(site).ok_or("Lost firing ice")?.id,
                        id,
                        hand: a.hand,
                        archives: a.archives,
                    },
                );
            }
        }
        Pending::Destination {
            source,
            id,
            hand,
            archives,
        } => {
            // The install owns the continuation through every replacement,
            // funding choice and both players' reactions.
            return crate::servers::encounter_install(
                g,
                source,
                Action {
                    hand,
                    archives,
                    id: Some(id),
                    ..a
                },
            );
        }
        Pending::Toll(site, toll) => {
            current_mut(g).pending = Pending::None;
            if a.mode == Some("pay") {
                return pay(g, toll.cost(), None);
            }
            if row::resolve_toll(g, site, toll)? {
                return Ok(());
            }
        }
        Pending::Draw(_, draw) => {
            if !draw.resolve(g, a) {
                return Ok(());
            }
            if card(current(g).ice).id == "tributary"
                && g.deal
                    .corp
                    .hand
                    .iter()
                    .any(|&id| card(id).kind == Kind::Ice)
            {
                return ask(g, Pending::Install(current(g).site));
            }
        }
        Pending::Recycle(_) => row::recycle(g, a)?,
        Pending::Advance(_, kind) => kind.resolve(g, a)?,
        _ => unreachable!(),
    }
    finish_printed(g)
}

pub(crate) fn finish_printed(g: &mut Game) -> Result<(), &'static str> {
    // A successful trace can remove a memory provider just like a direct
    // printed instruction. Resolve memory before the next arrow fires.
    if g.rig.memory() > g.rig.max_memory() {
        return crate::rig::encounter_memory(g);
    }
    // Trashing includes restoring legal memory. The pending instruction
    // survives that choice, even if the original program host is gone.
    if let Pending::TrashAny { gain_after } = current(g).pending {
        g.credits[0] += gain_after;
    }
    current_mut(g).pending = Pending::None;
    g.side = Side::Runner;
    g.phase = Phase::EncounterIce;
    if current(g).fired == 0 && !current(g).ended {
        priority(g)
    } else {
        resolve(g)
    }
}

pub(crate) fn placing(g: &Game) -> bool {
    g.run
        .as_ref()
        .and_then(|r| r.encounter.as_ref())
        .is_some_and(|e| matches!(e.pending, Pending::Destination { .. }))
}

/// Match.detach shortens the attacked route for each removal strictly
/// inside the Runner's position. The encounter may be on different ice,
/// or already over while an Ob install replaces more ice on this server.
/// All indices in a batch refer to the original row.
pub(crate) fn detach_ice(run: &mut crate::run::Run, server: &str, trash: &[usize]) {
    if run.server == server
        && let Some(slot) = run.position.checked_sub(1)
    {
        run.position -= trash.iter().filter(|&&i| i < slot).count();
    }
}

/// An ordinary outermost installation never moves the Runner outward.
/// Removing the current ice itself leaves its empty position until movement.
pub(crate) fn outer_install(g: &mut Game, server: &str, trash: &[usize]) {
    let Some(r) = &mut g.run else { return };
    detach_ice(r, server, trash);
    let Some(e) = &mut r.encounter else { return };
    if e.site.0 != server {
        return;
    }
    let slot = e.site.2;
    let inner = trash.iter().filter(|&&i| i < slot).count();
    if trash.contains(&slot) {
        crate::breakers::clear_ice(g, g.phase == Phase::EncounterIce);
        g.run.as_mut().unwrap().encounter = None;
        return;
    }
    e.site.2 -= inner;
    // The surviving ice is no longer alone. A removed Monkeywrench
    // also stops weakening the other ice protecting this server.
    if card(e.ice).id == "scatter_field"
        && g.servers.iter().any(|s| s.id == server && s.ice.len() == 1)
    {
        e.bonus -= 4;
    }
    for p in &g.rig.pieces {
        if let Some((name, _, i)) = p.host
            && name == server
            && trash.contains(&i)
            && card(p.id).id == "monkeywrench"
        {
            e.bonus += 1;
        }
    }
}

pub(crate) fn resume_after_ice_change(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    if g.run.as_ref().unwrap().encounter.is_none() {
        // The current ice left during its instruction. Settle the Runner's
        // encounter effects and expire temporary boosts before movement,
        // without firing more subroutines or passing a replacement copy.
        return after_removal(g);
    }
    finish_printed(g)
}

// The only printed fire listener is the resolving run event. A copied
// instruction returns immediately to its caller after its receipts. Count
// each suspended instruction, but match only at successful resolution:
// a prompt or a pending end-run interrupt is not yet a resolved arrow.
pub(crate) fn begin_fire(g: &mut Game) -> Result<(), &'static str> {
    if g.resolving
        .is_some_and(|id| crate::reactions::triggers(id).on_fire.is_some())
    {
        g.effect.pending_fire = g
            .effect
            .pending_fire
            .checked_add(1)
            .ok_or("Too many nested subroutines")?;
    }
    Ok(())
}

pub(crate) fn complete_fire(g: &mut Game) -> Result<(), &'static str> {
    use crate::reactions::{Fire, Source, Window, triggers};
    for _ in 0..std::mem::take(&mut g.effect.pending_fire) {
        let Some(rule) = g.resolving.and_then(|id| triggers(id).on_fire) else {
            break;
        };
        let mut w = Window::nested(g, "fire", Phase::EncounterChoice, |_| Ok(()));
        match rule {
            Fire::Raindrops => w.push(Source::event(g)?, "fire", |g, _| {
                g.effect.power = g
                    .effect
                    .power
                    .checked_add(1)
                    .ok_or("Raindrops counter overflow")?;
                crate::reactions::resume(g)
            }),
        }
        w.start(g)?;
    }
    Ok(())
}

fn diviner_ends(g: &Game) -> bool {
    card(*g.discard[1].last().unwrap()).cost.unwrap_or(0) % 2 != 0
}

pub(crate) fn prevented(g: &mut Game) -> Result<(), &'static str> {
    current_mut(g).pending = Pending::None;
    g.phase = Phase::EncounterIce;
    if current(g).fired == 0 && !current(g).ended {
        priority(g)
    } else {
        resolve(g)
    }
}

// Forced encounters can be nested inside the first ice at the chosen server.
// Bankhar applies only while that original encounter and resource are live.
pub(crate) fn bankhar(g: &Game) -> bool {
    let mut current = Some(current(g));
    while let Some(e) = current {
        if e.bankhar
            && g.servers
                .get(e.site)
                .is_some_and(|p| p.id == e.ice && p.rezzed)
        {
            return g.rig.pieces.iter().enumerate().any(|(i, p)| {
                card(p.id).id == crate::rig::resources::BANKHAR && !crate::rig::muted(g, i)
            });
        }
        current = match &e.outer {
            Some(Outer::Priority(parent)) => Some(parent.as_ref()),
            _ => None,
        };
    }
    false
}

pub(crate) fn settle(g: &mut Game, i: u8) -> bool {
    let replaced = bankhar(g);
    let e = current_mut(g);
    e.settled_no_end |= SubMask::from(e.no_end) << i;
    e.settled_bankhar |= SubMask::from(replaced) << i;
    replaced
}

fn resolve(g: &mut Game) -> Result<(), &'static str> {
    // A Cloud Eater answer (including nested damage or trash) returns
    // after the subroutine loop. Never fire unbroken rows after bypass.
    if crate::reactions::current(g, "encounterEnd") {
        return crate::reactions::resume(g);
    }
    complete_fire(g)?;
    refresh_rows(g)?;
    let name = card(current(g).ice).id.as_str();
    for i in 0..current(g).count {
        let e = current(g);
        if (e.broken | e.fired) & (1 << i) != 0 {
            continue;
        }
        let replaced = settle(g, i);
        current_mut(g).fired |= 1 << i;
        g.run.as_mut().unwrap().fired_subroutine = true;
        if g.resolving.is_some_and(|id| card(id).id == "take_a_dive") {
            g.effect.power = 1;
        }
        begin_fire(g)?;
        if replaced {
            if take(g, 1, false, Side::Corp, Resume::Fired)? {
                return Ok(());
            }
            complete_fire(g)?;
            continue;
        }
        let i = match row::position(current(g), i)? {
            row::Position::Thunderbolt => {
                if g.rig.pieces.is_empty() {
                    return crate::rig::Stop::Fire.attempt(g);
                }
                ask(g, Pending::Thunderbolt)?;
                g.side = Side::Runner;
                return Ok(());
            }
            row::Position::StickAndPoke => return row::stick_and_poke(g, false),
            row::Position::Base(index) => index,
        };
        let before = current(g).before;
        let mut end = false;
        match (name, i) {
            ("envelopment", _) if i + 1 < current(g).count - before - current(g).after => {
                end = true
            }
            ("envelopment", _) => {
                return crate::approach::sacrifice::trash(
                    g,
                    current(g).site,
                    crate::approach::AfterTrash::Fired,
                );
            }
            ("akhet", 0) => {
                g.credits[0] += 1;
                return ask(g, Pending::Advance(current(g).site, row::Advance::Any));
            }
            ("ezam", 0) => {
                if !g.deal.corp.deck.is_empty() {
                    return ask(g, Pending::InspectTop);
                }
            }
            ("tributary", 0) => {
                return ask(g, Pending::Draw(current(g).site, row::Draw::Optional(1)));
            }
            ("ezam" | "tributary", 1) => {
                let n = if name == "ezam" { 1 } else { 2 };
                g.run
                    .as_mut()
                    .unwrap()
                    .boosted_ice
                    .extend(g.servers.iter().flat_map(|s| {
                        s.ice
                            .iter()
                            .flat_map(|p| std::iter::repeat_n(p.instance, n))
                    }));
                current_mut(g).bonus += n as i16;
            }
            ("empiricist", 0) => {
                if !crate::effects::draw_corp(g, 1) {
                    return Ok(());
                }
                return ask(g, Pending::ReturnToDeck);
            }
            ("empiricist", 1) => {
                if take(g, 1, false, Side::Corp, Resume::ThenTag(1))?
                    || crate::identity::take_tag(g)?
                {
                    return Ok(());
                }
            }
            ("jaguarundi", 1) => {
                if g.tags > 0 {
                    take(g, 1, true, Side::Corp, Resume::Fired)?;
                }
            }
            ("biawak", 0) => return ask(g, Pending::Biawak(Kind::Program)),
            ("biawak", 1) => return ask(g, Pending::Biawak(Kind::Resource)),
            ("vicsek", 0) => {
                let tags = g.tags;
                if tags > 0 {
                    if take(
                        g,
                        usize::from(tags),
                        false,
                        Side::Corp,
                        Resume::ThenTag(tags),
                    )? {
                        return Ok(());
                    }
                    if crate::identity::take_tags(g, tags)? {
                        return Ok(());
                    }
                }
            }
            ("vicsek", 1) => {
                if crate::identity::take_tag(g)? {
                    current_mut(g).pending = Pending::VicsekTrash;
                    return Ok(());
                }
                return trash_vicsek(g);
            }
            ("tyr", 1) => {
                if !g.rig.pieces.is_empty() {
                    return ask(g, Pending::TrashAny { gain_after: 3 });
                }
                g.credits[0] += 3;
            }
            ("pulse", 0) => crate::rig::credits::corp_loss(g, crate::approach::harmonic::count(g)),
            ("wave", 0) => g.credits[0] += crate::approach::harmonic::count(g),
            ("pulse", 1) => {
                if g.clicks[1] > 0 {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
                end = true;
            }
            ("congratulations", 0) => {
                g.credits[0] += 2;
                g.credits[1] += 1;
            }
            ("sorocaban_blade", n) => {
                let kinds = [Kind::Resource, Kind::Hardware, Kind::Program];
                let kind = kinds[n as usize];
                if !current(g).sorocaban_spent && g.rig.has_kind(kind) {
                    return ask(g, Pending::Sorocaban(kind));
                }
            }
            ("lycian_multi_munition", n) => {
                let kind = ["code gate", "sentry", "barrier"][n as usize];
                if crate::rig::programs::ice_type(g, current(g).ice, kind) {
                    match n {
                        0 => {
                            g.clicks[1] = g.clicks[1].saturating_sub(1);
                            crate::rig::credits::corp_loss(g, 1);
                        }
                        1 if g.rig.has_kind(Kind::Program) => return ask_program(g),
                        2 => {
                            g.credits[0] += 1;
                            end = true;
                        }
                        _ => {}
                    }
                }
            }
            ("lethe", 0) => {
                if !g.discard[0].is_empty() {
                    return ask(g, Pending::Lethe);
                }
            }
            ("lethe", 1) | ("f2p", 0) => {
                if bounce(g, current(g).site)? {
                    return Ok(());
                }
            }
            ("colossus", 0) if g.servers.get(current(g).site).unwrap().advancement >= 3 => {
                // First-tag effects check the original tag count and react to
                // the whole batch before another subroutine can fire.
                let reacting = crate::identity::take_tags(g, 2)?;
                if reacting {
                    return Ok(());
                }
            }
            ("colossus", 1) => {
                if g.rig.has_kind(Kind::Program) {
                    return ask_program(g);
                }
                if g.servers.get(current(g).site).unwrap().advancement >= 3
                    && g.rig.has_kind(Kind::Resource)
                {
                    return ask(g, Pending::Colossus(None));
                }
            }
            ("colossus", 0) => {
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            ("ansel_2_0", 1) => {
                if !g.discard[1].is_empty() {
                    return ask(g, Pending::RemoveHeap);
                }
            }
            ("doomscroll", 2) => {
                if g.tags >= 2 {
                    take(g, 2, false, Side::Corp, Resume::Fired)?;
                }
            }
            ("lionsmane", 1)
                if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) < 3 =>
            {
                take(g, 2, false, Side::Corp, Resume::Fired)?;
            }
            ("lionsmane", 1..) => {
                g.phase = Phase::EncounterChoice;
                return Ok(());
            }
            ("scatter_field", 0) => {
                if g.deal
                    .corp
                    .hand
                    .iter()
                    .any(|&id| crate::servers::can_install(g, id))
                {
                    return ask(g, Pending::Install(current(g).site));
                }
            }
            ("loot_box", 1) => return printed::loot(g),
            ("engram_flush", _) => {
                if printed::matching_grip(g).next().is_some() {
                    return ask(g, Pending::Printed(printed::Prompt::Reveal));
                }
            }
            ("saisentan", _) => {
                if take(g, 1, false, Side::Corp, Resume::Saisentan(false))? {
                    return Ok(());
                }
                if printed::hit(g) {
                    take(g, 1, false, Side::Corp, Resume::Fired)?;
                }
            }
            ("attini", _) | ("lamplighter", 0) => {
                // Hush suppresses Attini's threat restriction and leaves
                // its three printed pay-or-suffer subroutines intact.
                let locked = name == "attini"
                    && g.points.iter().any(|&n| n >= 3)
                    && g.servers.get(current(g).site).is_some_and(|p| p.rezzed)
                    && !crate::rig::hosts::attached(g, current(g).site, "hush");
                if !locked
                    && crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= toll(g)
                {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
                if name == "attini" {
                    take(g, 1, false, Side::Corp, Resume::Fired)?;
                } else if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            ("semak_samun", 0) => {
                if !can_pay_net_damage(g, 3) {
                    end = true;
                } else {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
            }
            ("diviner", _) => {
                if take(g, 1, false, Side::Corp, Resume::Diviner(false))? {
                    return Ok(());
                }
                end = diviner_ends(g);
            }
            ("funhouse", _) => {
                if crate::rig::credits::money(g, crate::rig::credits::Purpose::Other) >= 4 {
                    g.phase = Phase::EncounterChoice;
                    return Ok(());
                }
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            _ => {
                let site = current(g).site;
                if row::fire(g, site, i)? {
                    return Ok(());
                }
            }
        }
        if g.winner.is_some() || g.phase == Phase::Damage {
            return Ok(());
        }
        if end {
            return crate::rig::Stop::Fire.attempt(g);
        }
        complete_fire(g)?;
    }
    pass_effects(g)
}

pub(crate) fn after_bypass(g: &mut Game) -> Result<(), &'static str> {
    g.reactions.close_encounter(current(g).instance)?;
    current_mut(g).pending = Pending::None;
    current_mut(g).bypassed = true;
    bypass::begin(g)
}

pub(crate) fn baklan(g: &mut Game, slot: usize, spent: i16) -> Result<(), &'static str> {
    crate::rig::trash_source(g, slot);
    let derez = strength(current(g)) <= spent;
    if derez {
        if nested(g) || g.run.as_ref().unwrap().access_encounter.is_some() {
            return Err("Unsupported Baklan derez during a forced encounter");
        }
        let site = current(g).site;
        let ice = g.servers.get_mut(site).ok_or("Missing Baklan target")?;
        ice.derez();
        ice.seen = true;
        // Tag reactions still see the encounter window, with the ice
        // already facedown. Close the encounter only when they finish.
        current_mut(g).pending = Pending::BaklanDerez;
        g.phase = Phase::EncounterIce;
        return crate::rig::hosts::after_derez(g, site, after_baklan_derez);
    }
    g.phase = Phase::EncounterIce;
    crate::identity::take_tag(g)?;
    Ok(())
}

fn after_baklan_derez(g: &mut Game) -> Result<(), &'static str> {
    if crate::identity::take_tag(g)? {
        return Ok(());
    }
    finish_baklan(g)
}

fn finish_baklan(g: &mut Game) -> Result<(), &'static str> {
    crate::breakers::pass_ice(g);
    let instance = g
        .servers
        .get(current(g).site)
        .ok_or("Missing Baklan target")?
        .instance;
    let run = g.run.as_mut().unwrap();
    run.baklan_rows = run.encounter.take().map(|e| Box::new((instance, e)));
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    g.passed = false;
    Ok(())
}

fn pass_effects(g: &mut Game) -> Result<(), &'static str> {
    encounter_end(g, after_encounter_end)
}

// A forced encounter only borrows priority. Close each enclosing
// encounter in order even when the inner instruction stopped the run.
// The original encounter owns the settled run-end rows.
pub(crate) fn after_stop(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().ok_or("Missing stopped run")?;
    if let Some(outer) = r.encounter.as_mut().and_then(|e| e.outer.take()) {
        return leave_nested(g, outer, true);
    }
    // A stop can also come from a successful-run reaction. Only a
    // suspended pass requires a movement owner.
    let active = r.encounter.is_some();
    if crate::reactions::current(g, "passIce") {
        return Err("Missing interrupted movement");
    }
    if active {
        crate::breakers::pass_ice(g);
    }
    crate::run::finish_after_pass(g)
}

// The approached installation may have left for Archives or HQ.
// Only the latter leaves a replacement to pass after a forced encounter.
fn removed_route(g: &Game, e: &Encounter) -> bool {
    e.outer.is_none()
        && g.run.as_ref().is_some_and(|r| {
            r.approached_ice == Some(e.instance)
                && (r.replacement_ice.is_some()
                    || r.archived_ice.is_some_and(|p| p.instance == e.instance))
        })
}

fn leave_nested(g: &mut Game, outer: Outer, stopped: bool) -> Result<(), &'static str> {
    crate::breakers::pass_ice(g);
    g.passed = false;
    match outer {
        Outer::Priority(e) | Outer::Movement(e, _) if removed_route(g, &e) => {
            let run = g.run.as_mut().unwrap();
            run.encounter = None;
            run.vacated = run.replacement_ice.is_none();
            run.displaced_boosts = e.boosts;
            if e.ended {
                g.phase = Phase::Movement;
                g.side = Side::Runner;
                crate::reactions::resume(g)
            } else if stopped {
                encounter_end(g, after_stop)
            } else {
                after_removal(g)
            }
        }
        Outer::Movement(e, instance) => {
            if g.servers.get(e.site).is_none_or(|p| p.instance != instance) {
                return Err("Unsupported movement of repeated ice");
            }
            if stopped && !crate::reactions::current(g, "passIce") {
                return Err("Missing pass after interrupted encounter");
            }
            // The passed ice has already resolved encounterEnd. Drain its
            // remaining pass reactions before completing a pending stop.
            g.run.as_mut().unwrap().encounter = Some(*e);
            g.phase = Phase::Movement;
            g.side = Side::Runner;
            crate::reactions::resume(g)
        }
        Outer::Priority(e) => {
            if !g
                .servers
                .get(e.site)
                .is_some_and(|p| p.instance == e.instance && p.rezzed)
            {
                return Err("Unsupported movement of Konjin during forced encounter");
            }
            g.run.as_mut().unwrap().encounter = Some(*e);
            if stopped {
                encounter_end(g, after_stop)
            } else {
                priority(g)
            }
        }
    }
}

fn after_encounter_end(g: &mut Game) -> Result<(), &'static str> {
    if let Some(outer) = current_mut(g).outer.take() {
        return leave_nested(g, outer, false);
    }
    if g.run.as_ref().unwrap().access_encounter.is_some() {
        crate::breakers::pass_ice(g);
        return resume_access(g);
    }
    let site = current(g).site;
    current_mut(g).pending = Pending::None;
    crate::breakers::pass_ice(g);
    g.phase = Phase::Movement;
    pass::begin(g, site)
}

// Brân installs inward for free. Hold original HQ/Archives and server
// indices stable through the entire optional replacement prompt.
fn bran(g: &mut Game, a: Action) -> Result<(), &'static str> {
    let mut menu = Vec::new();
    bran_options(g, &mut menu);
    if !menu.contains(&a) {
        return Err("Invalid Bran installation choice");
    }
    if let Pending::Inward(site) = current(g).pending {
        if a.kind == "select" {
            if site.0.starts_with("remote") && card(g.identities[0]).id == "a_teia_ip_recovery" {
                return Err("Unsupported A Teia installation during encounter");
            }
            current_mut(g).pending = Pending::Replace(Box::new(Install {
                inward: site,
                source: a,
                trash: Vec::new(),
            }));
            return Ok(());
        }
        current_mut(g).pending = Pending::None;
        g.side = Side::Runner;
        return resolve(g);
    }
    let Pending::Replace(mut p) = std::mem::replace(&mut current_mut(g).pending, Pending::None)
    else {
        unreachable!()
    };
    let site = p.inward;
    let server = g.servers.iter().position(|s| s.id == site.0).unwrap();
    let n = g.servers.sites[server].ice.len();
    if let Some((_, _, i)) = a.site {
        p.trash.push(i);
        if p.trash.len() < n {
            current_mut(g).pending = Pending::Replace(p);
            return Ok(());
        }
    }
    // Mycoweb can fire Brân anywhere. The source anchors the insertion,
    // but only removing the encountered installation ends its encounter.
    let caller = current(g).site;
    let removed = caller.0 == site.0 && p.trash.contains(&caller.2);
    let update = |g: &mut Game, restoring| {
        let mut e = g.run.as_mut().unwrap().encounter.take().unwrap();
        let result = if !removed {
            suspended_modifiers(g, &mut e, restoring)
        } else if let Some(Outer::Priority(parent) | Outer::Movement(parent, _)) = &mut e.outer {
            suspended_modifiers(g, parent, restoring)
        } else {
            Ok(())
        };
        g.run.as_mut().unwrap().encounter = Some(e);
        result
    };
    update(g, false)?;
    let id = if let Some(i) = p.source.hand {
        g.deal.corp.hand.remove(i)
    } else {
        let i = p.source.archives.unwrap();
        g.reactions
            .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
        g.discard[0].remove(i)
    };
    for &i in &p.trash {
        let old = &g.servers.sites[server].ice[i];
        g.archive_from_play(old.instance, old.id, old.rezzed);
    }
    let position = site.2 - p.trash.iter().filter(|&&i| i < site.2).count();
    crate::rig::hosts::edit_ice(g, site.0, &p.trash, Some(position));
    let row = &mut g.servers.sites[server].ice;
    p.trash.sort_unstable();
    for &i in p.trash.iter().rev() {
        row.remove(i);
    }
    g.servers.installed_count += 1;
    row.insert(
        position,
        Installed {
            instance: g.servers.installed_count,
            faceup_agenda: false,
            id,
            rezzed: false,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: g.serial,
            seen: false,
        },
    );
    update(g, true)?;
    let run = g.run.as_mut().unwrap();
    // The route tracks the attacked server, even during a forced
    // encounter elsewhere. Its empty position survives until movement.
    detach_ice(run, site.0, &p.trash);
    if site.0 == run.server && position < run.position {
        run.position += 1;
    }
    g.side = Side::Runner;
    if removed {
        if nested(g) {
            complete_fire(g)?;
            return pass_effects(g);
        }
        crate::breakers::pass_ice(g);
        g.run.as_mut().unwrap().encounter = None;
        return after_removal(g);
    }
    resolve(g)
}

fn pay(g: &mut Game, cost: i16, n: Option<i16>) -> Result<(), &'static str> {
    let Some(receipts) = crate::rig::credits::allocate_toll(g, cost, n)? else {
        current_mut(g).pending = Pending::Funding(cost);
        g.phase = Phase::EncounterChoice;
        return Ok(());
    };
    receipts.then(g, Phase::EncounterChoice, paid_ice)
}

fn paid_ice(g: &mut Game) -> Result<(), &'static str> {
    current_mut(g).pending = Pending::None;
    g.side = Side::Runner;
    if matches!(card(current(g).ice).id.as_str(), "n_pot" | "f2p") {
        g.phase = Phase::EncounterIce;
        return crate::breakers::manual(g, None, 1);
    }
    resolve(g)
}

/// Arruaceiras Crew takes its tag as a cost. Resolve any tag reactions
/// before the reduction, which lasts only until the end of this encounter.
pub(crate) fn crew(g: &mut Game, slot: usize, weaken: bool) -> Result<(), &'static str> {
    if weaken {
        g.rig.pieces[slot].used = Some(g.serial);
        current_mut(g).pending = Pending::Weaken;
        if crate::identity::take_tag(g)? {
            return Ok(());
        }
        return after_tag(g);
    }
    current_mut(g).pending = Pending::Crew(g.rig.pieces[slot].target());
    pay_crew(g, None)
}

fn pay_crew(g: &mut Game, amount: Option<i16>) -> Result<(), &'static str> {
    use crate::rig::credits;
    g.phase = Phase::EncounterChoice;
    let Some(receipts) = credits::allocate(g, credits::Purpose::Other, 2, amount)? else {
        return Ok(());
    };
    receipts.then(g, Phase::EncounterChoice, crew_paid)
}

fn crew_paid(g: &mut Game) -> Result<(), &'static str> {
    // Empty accounts can leave the rig, and spending outside credits can
    // open a damage window. Trash the original copy only after both settle.
    let Pending::Crew(source) = current(g).pending else {
        return Err("Missing Crew payment");
    };
    let slot = source.slot(g).ok_or("Missing Crew after payment")?;
    current_mut(g).pending = Pending::None;
    g.phase = Phase::EncounterIce;
    g.side = Side::Runner;
    crate::rig::trash_source(g, slot);
    // A prevention effect does not refund the Crew cost.
    if protected_ice(g) {
        return Ok(());
    }
    // The paid window must still receive both passes after the nested
    // damage resolves, even though the physical ice has left play.
    trash_encountered(g, priority)
}

fn resume_access(g: &mut Game) -> Result<(), &'static str> {
    let r = g.run.as_mut().unwrap();
    let id = r
        .access_encounter
        .take()
        .ok_or("Missing suspended access")?;
    r.access_ice = None;
    r.archived_ice = None;
    r.encounter = None;
    r.vacated = false;
    r.displaced_boosts.clear();
    g.passed = false;
    g.side = Side::Runner;
    g.phase = Phase::Access;
    crate::run::after_access_encounter(g, id)
}

// The ice is visible. Check run-wide and title-based restrictions just
// as at access, as well as this installation's own active protection.
fn protected_ice(g: &Game) -> bool {
    let e = current(g);
    g.run.as_ref().unwrap().cannot_steal_or_trash(e.ice)
        || card(e.ice).id == "kessleroid" && !crate::rig::hosts::attached(g, e.site, "hush")
}

// Trash and its reactions can shift slots and remove strength modifiers.
// Preserve encounter-local changes, then locate each suspended installation
// on its original server. A new copy in the old slot cannot take its place.
fn suspended_modifiers(
    g: &Game,
    mut e: &mut Encounter,
    restoring: bool,
) -> Result<(), &'static str> {
    loop {
        let server = g
            .servers
            .iter()
            .find(|s| s.id == e.site.0)
            .ok_or("Missing interrupted server")?;
        if restoring {
            if removed_route(g, e) {
                return Ok(());
            }
            e.site.2 = server
                .ice
                .iter()
                .position(|p| p.instance == e.instance && p.rezzed)
                .ok_or("Unsupported movement of Konjin during forced encounter")?;
        } else if server
            .ice
            .get(e.site.2)
            .is_none_or(|p| p.instance != e.instance)
        {
            return Err("Missing interrupted installation");
        }
        let bonus = crate::rig::hosts::modifier(g, e.site) + server.rime_bonus(g);
        e.bonus += if restoring { bonus } else { -bonus };
        match &mut e.outer {
            Some(Outer::Priority(parent) | Outer::Movement(parent, _)) => e = parent,
            None => return Ok(()),
        }
    }
}

/// The returned ice keeps its slot but leaves play. Suspend a Konjin
/// caller just as for trash, without moving the Runner or detaching the
/// approached position. A repeated encounter instead belongs to passIce.
pub(crate) fn swap_out(g: &mut Game) -> Result<(), &'static str> {
    if matches!(current(g).outer, Some(Outer::Movement(..))) {
        return Err("Unsupported swap during repeated encounter");
    }
    suspend_for_removal(g)?;
    if g.phase == Phase::EncounterIce {
        crate::breakers::pass_ice(g);
    }
    g.run.as_mut().unwrap().encounter = None;
    Ok(())
}

// Move the caller off the live encounter before removing a forced target.
// The inner instance still owns the action target through reactions and
// any detached instruction.
fn suspend_for_removal(g: &mut Game) -> Result<(), &'static str> {
    if let Some(Outer::Priority(mut outer)) = current_mut(g).outer.take() {
        let departed = current(g).instance;
        suspended_modifiers(g, &mut outer, false)?;
        let r = g.run.as_mut().unwrap();
        // Suppress the live board marker on the outer installation.
        // Only detach_ice adjusts the route, regardless of encounter depth.
        r.suspended_konjin = Some(SuspendedEncounter {
            departed,
            approached: r.approached_ice.take(),
            outer,
        });
    }
    Ok(())
}

fn trash_encountered(
    g: &mut Game,
    finish: fn(&mut Game) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    let site = current(g).site;
    let listeners = crate::run::trash::Listeners::collect(g, site)?;
    suspend_for_removal(g)?;
    outer_install(g, site.0, &[site.2]);
    g.run.as_mut().unwrap().vacated = true;
    let old = crate::servers::roots::archive_installed(g, site);
    listeners.encounter(g, old.id, finish)
}

fn after_chisel(g: &mut Game) -> Result<(), &'static str> {
    if g.winner.is_some() {
        return Ok(());
    }
    after_removal(g)
}

// Chisel, self-trash, detached instructions and paid removal all return
// to the enclosing window. A paid Runner trash arrives after both passes.
// No path passes a removed piece or starts movement during an access.
pub(crate) fn after_removal(g: &mut Game) -> Result<(), &'static str> {
    complete_fire(g)?;
    encounter_end(g, after_displaced)
}

fn after_displaced(g: &mut Game) -> Result<(), &'static str> {
    g.run.as_mut().unwrap().displaced_boosts.clear();
    if crate::run::finish_if_vanished(g) {
        return Ok(());
    }
    g.side = Side::Runner;
    g.passed = false;
    if let Some(suspended) = g.run.as_mut().unwrap().suspended_konjin.take() {
        let mut outer = suspended.outer;
        suspended_modifiers(g, &mut outer, true)?;
        let r = g.run.as_mut().unwrap();
        r.vacated = false;
        r.archived_ice = None;
        r.approached_ice = suspended.approached;
        r.encounter = Some(*outer);
        return priority(g);
    }
    if g.run.as_ref().unwrap().access_encounter.is_some() {
        return resume_access(g);
    }
    g.phase = Phase::Movement;
    if let Some(replacement) = g.run.as_mut().unwrap().replacement_ice.take() {
        return replacement.pass(g);
    }
    // Derezzing the encountered installation ends its text, not its
    // physical presence. After priority closes, pass the surviving copy.
    if let Some((instance, e)) = g.run.as_ref().unwrap().baklan_rows.as_deref()
        && e.outer.is_none()
        && g.servers
            .get(e.site)
            .is_some_and(|p| p.instance == *instance)
    {
        return pass::begin(g, e.site);
    }
    if crate::reactions::current(g, "passIce") {
        // The repeated ice left play. Already matched agendas can still
        // pay, but no other installation inherits the target.
        return crate::reactions::resume(g);
    }
    Ok(())
}

fn trash_vicsek(g: &mut Game) -> Result<(), &'static str> {
    current_mut(g).pending = Pending::None;
    g.phase = Phase::EncounterIce;
    crate::approach::sacrifice::trash(g, current(g).site, crate::approach::AfterTrash::Fired)
}

/// Funhouse's entry tag precedes priority. A later tag from a fired
/// subroutine resumes the firing sequence without opening priority twice.
pub(crate) fn after_tag(g: &mut Game) -> Result<(), &'static str> {
    g.side = Side::Runner;
    if crate::breakers::waiting_for_tag(g) || crate::reactions::current(g, "bypass") {
        return crate::reactions::resume(g);
    }
    if matches!(current(g).pending, Pending::BaklanDerez) {
        return finish_baklan(g);
    }
    if matches!(current(g).pending, Pending::VicsekTrash) {
        return trash_vicsek(g);
    }
    if matches!(current(g).pending, Pending::Weaken) {
        current_mut(g).pending = Pending::None;
        current_mut(g).reduction += 2;
    }
    if matches!(current(g).pending, Pending::PassTag) {
        current_mut(g).pending = Pending::None;
        return crate::reactions::resume(g);
    }
    // The Cloud Eater end choice can still grant tags when every sub was
    // broken. In that case priority is already over.
    if current(g).fired == 0 && !current(g).ended {
        g.passed = false;
        return priority(g);
    }
    resolve(g)
}

fn choose(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.rig.shackleton.is_some() {
        return crate::rig::credits::resolve_outside(g, a);
    }
    if matches!(current(g).pending, Pending::Bypass(_)) {
        return bypass::choose(g, a);
    }
    if let Pending::Printed(p) = current(g).pending {
        return p.choose(g, a);
    }
    if card(current(g).ice).id == "seraph"
        && current(g).fired == 0
        && matches!(current(g).pending, Pending::None)
    {
        match a.mode {
            Some("credits") => crate::rig::credits::corp_loss(g, 3),
            Some("net") => {
                if pay_net_damage(g, 2, Resume::EncounterPriority)? {
                    return Ok(());
                }
            }
            Some("tag") => {
                if crate::identity::take_tag(g)? {
                    return Ok(());
                }
            }
            _ => return Err("Invalid Seraph encounter cost"),
        }
        return priority(g);
    }
    if let Pending::Zato(p) = current(g).pending {
        return p.choose(g, a);
    }
    if matches!(current(g).pending, Pending::Protect) {
        let mut menu = Vec::new();
        options(g, &mut menu);
        if !menu.contains(&a) {
            return Err("Invalid Anvil sacrifice");
        }
        current_mut(g).pending = Pending::None;
        g.phase = Phase::EncounterIce;
        g.side = Side::Runner;
        if a.site.is_none() {
            return priority(g);
        }
        return crate::approach::sacrifice::choose(g, current(g).site, a);
    }
    if matches!(current(g).pending, Pending::Entry(_)) {
        return entry::take_prompt(g)?.choose(g, a);
    }
    if let Pending::Trace(site, bid) = current(g).pending {
        return bid.choose(g, site, a);
    }
    if matches!(
        current(g).pending,
        Pending::Draw(..)
            | Pending::Toll(..)
            | Pending::InspectTop
            | Pending::ReturnToDeck
            | Pending::Recycle(_)
            | Pending::Recover(_)
            | Pending::RemoveHeap
            | Pending::Lethe
            | Pending::LetheDestination(_)
            | Pending::Arrange { .. }
            | Pending::Boto(_)
            | Pending::Drain
            | Pending::TrashAny { .. }
            | Pending::Thunderbolt
            | Pending::Colossus(_)
            | Pending::Sorocaban(_)
            | Pending::Biawak(_)
            | Pending::Bounce(_)
            | Pending::Advance(..)
            | Pending::Install(_)
            | Pending::Destination { .. }
    ) {
        return printed_choice(g, a);
    }
    if let Pending::Trash(site, target) = current(g).pending {
        let mut valid = Vec::new();
        options(g, &mut valid);
        if !valid.contains(&a) {
            return Err("Invalid installed trash action");
        }
        match target.answer(a)? {
            row::TrashAction::End => {
                g.side = Side::Runner;
                return row::stop(g, site).attempt(g);
            }
            row::TrashAction::Choose(next) => current_mut(g).pending = Pending::Trash(site, next),
            row::TrashAction::Target(slot) => {
                if card(current(g).ice).id == "colossus"
                    && g.servers.get(current(g).site).unwrap().advancement >= 3
                    && g.rig.has_kind(Kind::Resource)
                {
                    return ask(g, Pending::Colossus(a.rig));
                }
                target.trash(g, slot)?;
                return finish_printed(g);
            }
        }
        return Ok(());
    }
    if g.side == Side::Corp {
        return bran(g, a);
    }
    if let Pending::Funding(cost) = current(g).pending {
        return pay(g, cost, a.contribution);
    }
    if let Pending::Crew(_) = current(g).pending {
        return pay_crew(g, a.contribution);
    }
    if !choices(g).contains(&a) {
        return Err("Invalid ice choice");
    }
    if card(current(g).ice).id == "jaguarundi" {
        if a.mode == Some("spend") {
            g.clicks[1] -= 1;
        } else if crate::identity::take_tag(g)? {
            return Ok(());
        }
        return priority(g);
    }
    if a.mode == Some("end") {
        return crate::rig::Stop::Fire.attempt(g);
    }
    if matches!(current(g).pending, Pending::JackOut(_)) {
        current_mut(g).pending = Pending::None;
    }
    if a.answer == Some(true) {
        crate::run::finish(g);
        return Ok(());
    }
    if card(current(g).ice).id == "lionsmane" && a.mode != Some("pay") {
        if take(g, 2, false, Side::Corp, Resume::Fired)? {
            return Ok(());
        }
        return resolve(g);
    }
    if a.mode == Some("take-tag") {
        if crate::identity::take_tag(g)? {
            return Ok(());
        }
        return after_tag(g);
    }
    if a.mode == Some("damage") && pay_net_damage(g, 3, Resume::Fired)? {
        return Ok(());
    }
    if a.mode == Some("spend") {
        g.clicks[1] -= 1;
        return resolve(g);
    }
    if a.mode == Some("resolve") {
        let name = card(current(g).ice).id.as_str();
        if name == "attini" {
            if !take(g, 1, false, Side::Corp, Resume::Fired)? {
                return resolve(g);
            }
            return Ok(());
        }
        if name == "lamplighter" {
            if crate::identity::take_tag(g)? {
                return Ok(());
            }
            return after_tag(g);
        }
        if (current(g).fired >> current(g).before) & 2 != 0 {
            return crate::rig::Stop::Fire.attempt(g);
        }
        if g.rig.has_kind(Kind::Program) {
            return ask_program(g);
        }
    }
    if a.mode == Some("pay") {
        return native_payment(g);
    }
    resolve(g)
}

pub fn apply(g: &mut Game, a: Action) -> Result<(), &'static str> {
    if g.phase == Phase::EncounterChoice {
        return choose(g, a);
    }
    if a.kind != "continue" {
        if g.run
            .as_ref()
            .is_some_and(|r| r.encounter.is_none() || r.redirected)
        {
            crate::rig::pay(g, a)?;
        } else {
            crate::breakers::apply(g, a)?;
        }
        g.passed = false;
        return Ok(());
    }
    if !g.passed {
        g.passed = true;
        g.side = g.side.other();
        return Ok(());
    }
    g.side = Side::Runner;
    g.passed = false;
    if g.run.as_ref().unwrap().redirected {
        g.run.as_mut().unwrap().replacement_ice = None;
        return encounter_end(g, |g| {
            let run = g.run.as_mut().unwrap();
            run.displaced_boosts.clear();
            if run.encounter.is_some() {
                crate::breakers::pass_ice(g);
            }
            crate::corp::score_ice::restart(g);
            Ok(())
        });
    }
    if g.run.as_ref().unwrap().encounter.is_none() {
        // A trashed ice is never passed. A swap leaves a new physical copy
        // at this position, which the Runner passes as the window closes.
        return after_removal(g);
    }
    resolve(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::id;

    fn menu(g: &Game) -> Vec<Action> {
        let mut rows = Vec::new();
        g.actions(&mut rows);
        rows
    }

    fn pass(g: &mut Game) {
        g.apply(menu(g).into_iter().find(|a| a.kind == "continue").unwrap())
            .unwrap();
    }

    fn before_run(name: &str, grip: &[&str]) -> Game {
        let mut g = crate::menu::test_game(Side::Runner, grip, 4, 10);
        g.servers.sites[0].ice.push(Installed {
            instance: 1,
            faceup_agenda: false,
            id: id(name).unwrap(),
            rezzed: true,
            advancement: 0,
            credit: 0,
            power: 0,
            extra: Default::default(),
            serial: 1,
            seen: false,
        });
        g
    }

    fn begin(mut g: Game) -> Game {
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.kind == "run" && a.server == Some("hq"))
                .unwrap(),
        )
        .unwrap();
        for _ in 0..4 {
            pass(&mut g)
        }
        g.samples = Some(Vec::new());
        g
    }

    fn encounter(name: &str, grip: &[&str]) -> Game {
        begin(before_run(name, grip))
    }

    fn equipped(name: &str, rig: &[&str]) -> Game {
        let mut g = before_run(name, rig);
        for _ in rig {
            g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
                .unwrap();
            if g.phase == Phase::Program {
                g.apply(menu(&g).into_iter().find(|a| a.kind == "choice").unwrap())
                    .unwrap();
            }
            pass(&mut g);
            pass(&mut g);
        }
        g
    }

    fn with_grid(ice: &str, grip: &[&str]) -> Game {
        let mut g = before_run(ice, grip);
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("shackleton_grid").unwrap();
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        g
    }

    #[test]
    fn sync_payments_resume_initiation_after_shackleton_without_taking_a_tag() {
        let mut g = with_grid("palisade", &["sure_gamble"; 4]);
        g.delayed.lockdown = id("sync_rerouting").ok();
        g.bad_pub = 1;
        g.credits[1] = 5;
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        select(&mut g, |a| a.answer == Some(true));
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(crate::effects::focus(&g)["id"], "shackleton_grid");
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "initiation"
        );
        for accept in [true, false] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::Initiation, Side::Runner)
            );
            assert_eq!(branch.deal.runner.hand.len(), if accept { 0 } else { 4 });
            assert_eq!((branch.credits[1], branch.tags), (2, 0));
            assert_eq!(branch.run.as_ref().unwrap().credits, 0);
        }
    }

    #[test]
    fn paid_ice_toll_waits_for_shackleton_before_resuming_or_flatlining() {
        let mut g = with_grid("paywall", &["sure_gamble"; 4]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.credits[1] = 0;
        g.bad_pub = 1;
        let mut g = begin(g);
        let corp = g.credits[0];
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus(&g)["id"], "shackleton_grid");
        let r = g.run.as_ref().unwrap();
        assert_eq!(crate::run::run_phase(&g, r), "encounter-ice");
        assert_eq!((r.credits, g.credits[0]), (0, corp + 1));
        let mut lethal = g.clone();
        lethal.deal.runner.hand.pop();
        select(&mut lethal, |a| a.answer == Some(true));
        assert_eq!(lethal.reason, Some("flatline"));
        assert_eq!(lethal.run.as_ref().unwrap().passed_ice, 0);
        for accept in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(accept));
            assert_eq!((branch.phase, branch.side), (Phase::Movement, Side::Runner));
            assert_eq!(branch.deal.runner.hand.len(), if accept { 0 } else { 4 });
            assert_eq!(branch.credits[0], corp + 1);
            assert_eq!(branch.run.as_ref().unwrap().passed_ice, 1);
        }
    }

    #[test]
    fn payment_listener_and_damage_keep_the_approach_window_until_search_resumes() {
        let mut g = before_run("pharos", &["sure_gamble"; 4]);
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("shackleton_grid").unwrap();
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        let program = id("self_modifying_code").unwrap();
        crate::rig::place(&mut g, program, 0, None).unwrap();
        g.deal.runner.deck = vec![program];
        g.bad_pub = 1;
        g.credits[1] = 1;
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::ApproachIce);
        select(&mut g, |a| a.kind == "ability" && a.id == Some(program));
        let timing = |g: &Game| crate::run::run_phase(g, g.run.as_ref().unwrap());
        assert_eq!((g.side, timing(&g)), (Side::Corp, "approach-ice"));
        let mut lethal = g.clone();
        lethal.deal.runner.hand.pop();
        select(&mut lethal, |a| a.answer == Some(true));
        assert_eq!(
            (lethal.reason, timing(&lethal)),
            (Some("flatline"), "approach-ice")
        );
        for accept in [true, false] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.deal.runner.hand.len(), if accept { 0 } else { 4 });
            assert_eq!(
                (branch.side, timing(&branch)),
                (Side::Runner, "approach-ice")
            );
            assert_eq!(branch.discard[1].last(), Some(&program));
        }
    }

    #[test]
    fn thunderbolt_trashes_the_selected_muse_then_its_installed_child() {
        let mut g = before_run("tithe", &["muse", "propeller", "sure_gamble"]);
        let pick = |g: &mut Game, test: fn(&Action) -> bool| {
            let options = menu(g);
            let a = options
                .iter()
                .find(|a| test(a))
                .unwrap_or_else(|| panic!("{options:?}"));
            g.apply(*a).unwrap();
        };
        pick(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pick(&mut g, |a| a.first_option.is_none());
        pick(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.nested.child(0), Some(1));
        pass(&mut g);
        pass(&mut g);
        pick(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        g.run.as_mut().unwrap().thunderbolt.push(1);
        for _ in 0..6 {
            pass(&mut g);
        }
        let mut child = g.clone();
        pick(&mut child, |a| a.rig == Some(1));
        assert_eq!(child.rig.pieces.len(), 1);
        assert_eq!(child.rig.pieces[0].id, id("muse").unwrap());
        assert_eq!(child.rig.nested.child(0), None);
        pick(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Movement);
        assert!(g.rig.pieces.is_empty());
        assert!(g.discard[1].ends_with(&["muse", "propeller"].map(|s| id(s).unwrap())));
    }

    #[test]
    fn sipa_counts_zero_row_konjin_only_after_the_forced_encounter_returns() {
        let mut g = equipped("konjin", &["sipa"]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("rime").unwrap();
        inner.instance = 2;
        g.servers.sites[0].ice.insert(0, inner);
        let mut g = begin(g);
        assert!(!current(&g).fully_broken);
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert!(!current(&g).fully_broken);
        fire(&mut g);
        // No rows were actually broken, including on the forced ice.
        assert_eq!(current(&g).instance, 1);
        assert!(current(&g).fully_broken && !current(&g).broke_once);
        assert!(!g.run.as_ref().unwrap().broke);
        assert_ne!(g.rig.outer_broken, Some(g.serial));
        fire(&mut g);
        assert_eq!(crate::rig::focus_id(&g), id("sipa").ok());
        assert_eq!(menu(&g).len(), 2);
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.servers.sites[0].ice[0].instance, 1);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
        assert_eq!(g.rig.outer_broken, Some(g.serial));
    }

    #[test]
    fn sipa_moves_tatu_before_the_corp_can_swap_it_from_hq() {
        let mut g = equipped("tatu_bola", &["sipa"]);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        let mut target = g.servers.sites[0].ice[0].clone();
        target.id = id("palisade").unwrap();
        target.instance += 1;
        g.servers.sites[1].ice.push(target);
        let mut g = begin(g);
        current_mut(&mut g).broken = 1;
        current_mut(&mut g).fully_broken = true;
        let mut simultaneous = g.clone();
        simultaneous.deal.corp.hand.push(id("whitespace").unwrap());
        pass_effects(&mut simultaneous).unwrap();
        for decline in [false, true] {
            let mut b = simultaneous.clone();
            let destination = ("rd", true, 0);
            let sipa = menu(&b)
                .into_iter()
                .find(|a| {
                    if decline {
                        a.mode == Some("decline")
                    } else {
                        a.site == Some(destination)
                    }
                })
                .unwrap();
            b.apply(sipa).unwrap();
            assert_eq!((b.phase, b.side), (Phase::EncounterChoice, Side::Corp));
            b.apply(menu(&b).into_iter().find(|a| a.hand == Some(1)).unwrap())
                .unwrap();
            let actual = if decline {
                ("hq", true, 0)
            } else {
                destination
            };
            let installed = b.servers.get(actual).unwrap();
            assert!(!installed.rezzed);
            assert_eq!(installed.id, id("whitespace").unwrap());
            assert_eq!(b.deal.corp.hand[1], id("tatu_bola").unwrap());
            assert_eq!(b.phase, Phase::Movement);
        }
        pass_effects(&mut g).unwrap();
        let target = ("rd", true, 0);
        g.apply(
            menu(&g)
                .into_iter()
                .find(|a| a.site == Some(target))
                .unwrap(),
        )
        .unwrap();
        assert_eq!(g.servers.get(target).unwrap().id, id("tatu_bola").unwrap());
        assert_eq!(g.phase, Phase::Movement);
    }

    fn fire(g: &mut Game) {
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        pass(g);
        pass(g);
    }

    #[test]
    fn remastered_edition_updates_an_ongoing_encounter_before_priority_resumes() {
        let mut g = equipped("akhet", &["cleaver"]);
        g.servers.sites[0].ice[0].advancement = 2;
        g.scored[0].push(id("remastered_edition").unwrap());
        crate::corp::agendas::load_counters(&mut g, 1);
        let mut g = begin(g);
        let before = strength(current(&g));
        pass(&mut g);
        select(&mut g, |a| a.corp_score == Some(0));
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert_eq!(choices[0].site, Some(("hq", true, 0)));
        assert_eq!(choices[1].rig, Some(0));
        let mut other = g.clone();
        other.apply(choices[1]).unwrap();
        assert_eq!(other.rig.pieces[0].advancement, 1);
        assert_eq!(strength(current(&other)), before);
        g.apply(choices[0]).unwrap();
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Corp));
        assert!(!g.passed);
        assert_eq!(strength(current(&g)), before + 3);
        assert_eq!(current(&g).printed_limit, Some(1));
        pass(&mut g);
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
    }

    #[test]
    fn bankhar_replaces_the_first_encounter_only_on_the_chosen_server() {
        let mut g = equipped("palisade", &["tsakhia_bankhar_gantulga"]);
        let grip = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![grip];
        g.serial += 1;
        crate::rig::test_runner_start(&mut g).unwrap();
        let choices = menu(&g);
        assert!(choices.iter().any(|a| a.mode == Some("decline")));
        for server in ["hq", "rd"] {
            let a = choices
                .iter()
                .copied()
                .find(|a| a.mode == Some(server))
                .unwrap();
            let mut state = g.clone();
            state.apply(a).unwrap();
            pass(&mut state);
            pass(&mut state);
            let mut state = begin(state);
            fire(&mut state);
            if a.mode == Some("hq") {
                assert_eq!(state.discard[1], [grip]);
                assert_eq!(state.phase, Phase::Movement);
                assert!(state.rig.bankhar.is_none());
            } else {
                assert!(state.discard[1].is_empty());
                assert!(state.run.is_none());
                assert_eq!(state.rig.bankhar, Some((state.serial, "rd")));
            }
        }
    }

    #[test]
    fn advanced_colossus_tags_once_and_trashes_both_targets_after_the_second_pick() {
        for grip in [
            ["cleaver", "telework_contract"],
            ["telework_contract", "cleaver"],
        ] {
            let mut base = equipped("colossus", &grip);
            base.identities[0] = id("nbn_reality_plus").unwrap();
            base.servers.sites[0].ice[0].advancement = 3;
            let mut g = begin(base);
            fire(&mut g);
            assert_eq!((g.phase, g.tags), (Phase::Identity, 2));
            select(&mut g, |a| a.mode == Some("gain"));
            select(&mut g, |a| a.id == id("cleaver").ok());
            assert_eq!(g.rig.pieces.len(), 2);
            assert!(g.discard[1].is_empty());
            select(&mut g, |a| a.id == id("telework_contract").ok());
            assert_eq!(g.phase, Phase::Movement);
            assert!(g.rig.pieces.is_empty());
            assert_eq!(
                g.discard[1],
                [id("cleaver").unwrap(), id("telework_contract").unwrap()]
            );
        }
    }

    #[test]
    fn advanced_colossus_still_trashes_a_resource_without_a_program() {
        let mut g = equipped("colossus", &["telework_contract"]);
        g.servers.sites[0].ice[0].advancement = 3;
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.discard[1], [id("telework_contract").unwrap()]);
    }

    #[test]
    fn advanced_colossus_trashes_both_targets_before_the_hosted_program() {
        let mut g = before_run("colossus", &["telework_contract", "muse", "gauss"]);
        g.servers.sites[0].ice[0].advancement = 3;
        select(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pass(&mut g);
        pass(&mut g);
        select(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        select(&mut g, |a| a.first_option.is_none());
        select(&mut g, |a| a.hand == Some(0));
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.rig.nested.child(1), Some(2));
        assert!(g.discard[1].is_empty());
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(
            g.discard[1],
            ["muse", "telework_contract", "gauss"].map(|s| id(s).unwrap())
        );
        assert!(g.rig.pieces.is_empty());
        assert_eq!(g.rig.nested.child(1), None);
    }

    #[test]
    fn backup_plan_retries_once_and_bypasses_only_the_previous_installation() {
        for replaced in [false, true] {
            let mut g = before_run("palisade", &["always_have_a_backup_plan"]);
            select(&mut g, |a| a.kind == "play");
            select(&mut g, |a| a.mode == Some("hq"));
            for _ in 0..4 {
                pass(&mut g);
            }
            fire(&mut g);
            assert_eq!(g.phase, Phase::Effect);
            g.bad_pub = 1;
            select(&mut g, |a| a.answer == Some(true));
            assert_eq!(g.phase, Phase::Initiation);
            assert_eq!(g.clicks[1], 3);
            assert_eq!(g.run.as_ref().unwrap().credits, 1);
            if replaced {
                g.servers.sites[0].ice[0].instance += 1;
            }
            for _ in 0..4 {
                pass(&mut g);
            }
            if replaced {
                fire(&mut g);
                assert_eq!(g.phase, Phase::Response);
                assert!(g.run.is_none());
            } else {
                assert_eq!(g.phase, Phase::Movement);
                assert_eq!(current(&g).fired, 0);
            }
        }
    }

    #[test]
    fn stick_and_poke_precedes_printed_rows_then_draws_after_the_damage() {
        let mut g = equipped("palisade", &["stick_and_poke"]);
        let lost = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![lost];
        let draw = g.deal.runner.deck[0];
        let mut g = begin(g);
        assert_eq!(current(&g).count, 2);
        fire(&mut g);
        assert_eq!(g.discard[1], [lost]);
        assert_eq!(g.deal.runner.hand, [draw]);
        assert!(g.run.is_none());
        pass(&mut g);
        pass(&mut g);
        let g = begin(g);
        assert_eq!(current(&g).count, 1);
    }

    #[test]
    fn first_draw_interrupt_returns_to_the_next_ice_row_once() {
        let mut g = equipped("palisade", &["stick_and_poke", "the_class_act"]);
        g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
        let top = id("cleaver").unwrap();
        let second = id("unity").unwrap();
        g.deal.runner.deck = vec![top, second];
        let mut g = begin(g);
        fire(&mut g);
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(current(&g).fired, 1);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(menu(&g).len(), 2);
        select(&mut g, |a| a.deck_position == Some(1));
        assert_eq!(g.deal.runner.hand, [second]);
        assert_eq!(g.deal.runner.deck, [top]);
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap()]);
        assert!(g.run.is_none());
    }

    #[test]
    fn sisyphus_resolves_fresh_rows_then_restores_the_first_pass_in_movement() {
        let mut g = equipped("anemone", &["carmen"]);
        g.scored[0].push(id("sisyphus_protocol").unwrap());
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        let mut g = begin(g);
        select(&mut g, |a| a.dynamic == Some("auto-pump-and-break"));
        fire(&mut g);
        assert_eq!((current(&g).broken, current(&g).fired), (1, 0));
        for mode in ["pay", "trash"] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.mode == Some(mode));
            if mode == "trash" {
                select(&mut branch, |a| a.hand == Some(0));
            }
            assert_eq!((current(&branch).broken, current(&branch).fired), (0, 0));
            fire(&mut branch);
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!((branch.phase, branch.side), (Phase::Movement, Side::Runner));
            assert_eq!((current(&branch).broken, current(&branch).fired), (1, 0));
            let run = branch.run.as_ref().unwrap();
            assert_eq!((run.passed_ice, run.encounters), (1, 2));
        }
    }

    #[test]
    fn repeated_sandstone_restores_live_strength_when_movement_resumes() {
        let mut g = equipped("sandstone", &["cleaver"]);
        // Chromatophores makes this barrier eligible for Sisyphus.
        crate::rig::place(
            &mut g,
            id("chromatophores").unwrap(),
            0,
            Some(("hq", true, 0)),
        )
        .unwrap();
        g.scored[0].push(id("sisyphus_protocol").unwrap());
        let mut mavirus = g.servers.sites[0].ice[0].clone();
        mavirus.id = id("mavirus").unwrap();
        mavirus.instance = 2;
        g.servers.sites[0].root.push(mavirus);
        g.credits = [10, 30];
        let mut g = begin(g);
        assert_eq!(strength(current(&g)), 5);
        select(&mut g, |a| a.dynamic == Some("auto-pump-and-break"));
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(strength(current(&g)), 4);
        for purge in [true, false] {
            let mut branch = g.clone();
            if purge {
                pass(&mut branch);
                select(&mut branch, |a| a.id == id("mavirus").ok());
                pass(&mut branch);
            }
            let expected = if purge { 6 } else { 4 };
            assert_eq!(strength(current(&branch)), expected);
            select(&mut branch, |a| a.dynamic == Some("auto-pump-and-break"));
            fire(&mut branch);
            assert_eq!(branch.phase, Phase::Movement);
            assert_eq!(strength(current(&branch)), expected);
        }
    }

    #[test]
    fn stop_in_repeated_encounter_drains_pass_before_ending_the_run() {
        let mut g = before_run("whitespace", &[]);
        g.scored[0] = vec![id("sisyphus_protocol").unwrap(); 2];
        g.credits = [6, 10];
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.corp_score == Some(1));
        select(&mut g, |a| a.mode == Some("pay"));
        fire(&mut g);
        let r = g.run.as_ref().unwrap();
        assert!(r.stop_requested && !r.ended);
        assert_eq!(crate::tensor::run_phase(&g, r), "movement");
        assert_eq!(current(&g).fired, 3);
        assert_eq!(g.credits, [5, 4]);
        for mode in ["pay", "decline"] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.mode == Some(mode));
            assert!(branch.run.is_none());
            assert!(!crate::reactions::resolving(&branch, "passIce"));
            assert_eq!(branch.credits, [if mode == "pay" { 4 } else { 5 }, 4]);
            assert_eq!((branch.phase, branch.side), (Phase::Response, Side::Runner));
        }
    }

    #[test]
    fn sisyphus_orders_score_slots_and_rechecks_each_cost_after_the_repeat() {
        let mut g = before_run("anemone", &[]);
        let protocol = id("sisyphus_protocol").unwrap();
        g.scored[0] = vec![protocol, id("offworld_office").unwrap(), protocol];
        g.credits[0] = 1;
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 4];
        let mut g = begin(g);
        fire(&mut g);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for (choice, slot) in order.into_iter().zip([0, 2]) {
            assert_eq!(choice.id, Some(protocol));
            assert_eq!(choice.corp_score, Some(slot));
            assert_eq!(choice.trigger, Some("passIce"));
            assert_eq!(choice.purpose, Some("order"));
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            let (first, second) = if slot == 0 {
                ("pay", "trash")
            } else {
                ("trash", "pay")
            };
            for (i, mode) in [first, second].into_iter().enumerate() {
                assert_eq!((branch.phase, branch.side), (Phase::RootChoice, Side::Corp));
                if i == 1 {
                    assert!(menu(&branch).iter().all(|a| a.mode != Some(first)));
                }
                select(&mut branch, |a| a.mode == Some(mode));
                if mode == "trash" {
                    select(&mut branch, |a| a.hand == Some(0));
                }
                assert_eq!((current(&branch).broken, current(&branch).fired), (0, 0));
                fire(&mut branch);
            }
            assert_eq!((branch.phase, branch.side), (Phase::Movement, Side::Runner));
            assert_eq!(branch.deal.runner.hand.len(), 1);
            assert_eq!(branch.credits[0], 0);
            assert_eq!(branch.discard[0], [id("hedge_fund").unwrap()]);
            let r = branch.run.as_ref().unwrap();
            assert_eq!((r.passed_ice, r.encounters), (1, 3));
        }
    }

    #[test]
    fn sisyphus_can_decline_independently_and_order_unavailable_copies() {
        let mut g = before_run("anemone", &[]);
        g.scored[0] = vec![id("sisyphus_protocol").unwrap(); 3];
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
        g.deal.corp.hand.clear();
        g.credits[0] = 1;
        let mut g = begin(g);
        let mut unavailable = g.clone();
        unavailable.credits[0] = 0;
        fire(&mut unavailable);
        select(&mut unavailable, |a| a.corp_score == Some(1));
        select(&mut unavailable, |a| a.corp_score == Some(2));
        assert_eq!(unavailable.phase, Phase::Movement);

        fire(&mut g);
        select(&mut g, |a| a.corp_score == Some(1));
        select(&mut g, |a| a.mode == Some("decline"));
        let remaining = menu(&g);
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].corp_score, Some(0));
        assert_eq!(remaining[1].corp_score, Some(2));
        g.apply(remaining[0]).unwrap();
        select(&mut g, |a| a.mode == Some("pay"));
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().encounters, 2);
    }

    #[test]
    fn stopping_a_forced_encounter_restores_the_attacked_ice_before_run_end_choices() {
        let mut g = before_run("konjin", &["always_have_a_backup_plan"]);
        let mut target = g.servers.sites[0].ice[0].clone();
        target.id = id("palisade").unwrap();
        target.instance = 2;
        g.servers.sites[1].ice.push(target);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.mode == Some("hq"));
        for _ in 0..4 {
            pass(&mut g);
        }
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        assert_eq!(current(&g).instance, 2);
        fire(&mut g);
        let run = g.run.as_ref().unwrap();
        assert!(run.ended && run.fired_subroutine);
        assert_eq!((g.phase, run.passed_ice), (Phase::Effect, 0));
        let visible = displayed(&g).unwrap();
        assert_eq!((visible.instance, visible.fired), (1, 0));
        assert!(visible.ended && visible.outer.is_none());
        for viewer in [Side::Corp, Side::Runner] {
            let mut servers = g.servers.projection(&g, Some(viewer));
            projection(&g, &mut servers);
            assert_eq!(servers[1]["ice"][0]["subs"], json!([[0, 0]]));
        }
        select(&mut g, |a| a.answer == Some(false));
        assert!(g.run.is_none());
    }

    #[test]
    fn konjin_forces_a_remote_encounter_then_restores_the_original_window_without_passing() {
        let mut g = before_run("konjin", &[]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("whitespace").unwrap();
        inner.instance = 2;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![inner],
            root: vec![],
        });
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("remote1", true, 0)));
        fire(&mut g);
        assert_eq!(g.credits[1], 7);
        assert_eq!(current(&g).site, ("hq", true, 0));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
    }

    fn force_zato_target(mut g: Game, name: &str, same_route: bool) -> Game {
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.id = id(name).unwrap();
        ice.instance = 2;
        let mut grid = ice.clone();
        grid.id = id("zato_city_grid").unwrap();
        grid.instance = 3;
        let mut remote = crate::servers::Server {
            id: "remote1",
            ice: vec![ice],
            root: vec![grid],
        };
        if same_route {
            remote.ice.append(&mut g.servers.sites[0].ice);
        }
        g.servers.sites.push(remote);
        g.servers.installed_count = 3;
        if same_route {
            select(&mut g, |a| a.kind == "run" && a.server == Some("remote1"));
            for _ in 0..4 {
                pass(&mut g);
            }
            // The same grid matches twice. Konjin's own grid match must
            // remain suspended while the inner one asks for its row.
            select(&mut g, |a| a.site == Some(("remote1", true, 1)));
        } else {
            g = begin(g);
        }
        if g.rig
            .pieces
            .iter()
            .any(|p| card(p.id).id == "airbladex_jsrf_ed")
        {
            select(&mut g, |a| a.answer == Some(false));
        }
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("remote1", true, 0)));
        g
    }

    #[test]
    fn konjin_grid_payment_tracks_only_the_departed_copy_then_resumes_once() {
        use crate::tensor::focus::Source;
        let mut g = before_run("konjin", &[]);
        g.archive(id("paywall").unwrap(), false);
        let mut g = force_zato_target(g, "paywall", false);
        assert_eq!(menu(&g).len(), 2);
        let balance = g.credits[1];
        select(&mut g, |a| a.site == Some(("remote1", false, 0)));
        select(&mut g, |a| a.purpose == Some("fireSub"));
        select(&mut g, |a| a.answer == Some(true));
        // Removing Paywall cancels its still-pending encounter loss.
        assert_eq!(g.credits[1], balance);
        assert_eq!(g.archives_public, [false, true]);
        let run = g.run.as_ref().unwrap();
        assert!(run.encounter.is_none() && run.approached_ice.is_none());
        assert_eq!(run.public_departed_ice(&g), Some(1));
        let prompt = g.servers.prompt.unwrap();
        assert_eq!(prompt.focus_source(&g), Some(Source::Archive(1)));
        assert_eq!(menu(&g)[0].credit_cost, Some(1));
        let mut stop = g.clone();
        select(&mut stop, |a| a.mode == Some("resolve"));
        assert!(stop.run.is_none());

        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 5;
        select(&mut g, |a| a.mode == Some("pay"));
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "overclock");
        assert_eq!(g.run.as_ref().unwrap().public_departed_ice(&g), Some(1));
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits[1], balance);
        assert_eq!(current(&g).site, ("hq", true, 0));
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.credits, run.passed_ice, run.position), (4, 0, 1));
        assert_eq!(run.approached_ice, Some(1));
        assert!(run.archived_ice.is_none() && run.suspended_konjin.is_none());
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
    }

    #[test]
    fn konjin_airblade_cancels_only_the_selected_grid_or_printed_instruction() {
        let mut g = equipped("konjin", &["airbladex_jsrf_ed"]);
        g.rig.pieces[0].power = Some(2);
        let mut g = force_zato_target(g, "paywall", false);
        let balance = g.credits[1];
        select(&mut g, |a| a.site == Some(("remote1", false, 0)));
        select(&mut g, |a| a.purpose == Some("fireSub"));
        for cancel_grid in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(cancel_grid));
            if !cancel_grid {
                assert_eq!(branch.side, Side::Corp);
                select(&mut branch, |a| a.answer == Some(false));
            }
            assert_eq!(focus(&branch)["id"], "airbladex_jsrf_ed");
            select(&mut branch, |a| a.answer == Some(!cancel_grid));
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            assert_eq!(branch.credits[1], balance - i16::from(cancel_grid));
            assert!(branch.discard[0].is_empty());
            fire(&mut branch);
            select(&mut branch, |a| a.mode == Some("pay"));
            assert_eq!(current(&branch).instance, 1);
            assert_eq!(branch.run.as_ref().unwrap().passed_ice, 0);
        }
    }

    #[test]
    fn konjin_grid_rebases_same_route_and_expires_trashed_rime_strength() {
        let mut g = force_zato_target(before_run("konjin", &[]), "rime", true);
        assert_eq!(g.run.as_ref().unwrap().position, 2);
        let balance = g.credits[1];
        select(&mut g, |a| a.purpose == Some("fireSub"));
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.credits[1], balance - 1);
        assert_eq!(current(&g).site, ("remote1", true, 0));
        assert_eq!(
            strength(current(&g)),
            card(id("konjin").unwrap()).strength.unwrap()
        );
        let run = g.run.as_ref().unwrap();
        assert_eq!((run.encounters, run.position, run.passed_ice), (2, 1, 0));
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
    }

    #[test]
    fn konjin_grid_end_run_interrupt_either_stops_or_returns_to_konjin() {
        let mut g = equipped("konjin", &["lucky_charm"]);
        g.rig.successful_centrals = 1;
        let mut g = force_zato_target(g, "palisade", false);
        select(&mut g, |a| a.purpose == Some("fireSub"));
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.phase, Phase::RigChoice);
        assert_eq!(g.run.as_ref().unwrap().public_departed_ice(&g), Some(0));
        let mut stop = g.clone();
        stop.apply(menu(&stop)[1]).unwrap();
        assert!(stop.run.is_none());
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(current(&g).site, ("hq", true, 0));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        assert_eq!(g.servers.removed.last(), Some(&id("lucky_charm").unwrap()));
    }

    #[test]
    fn konjin_resumes_only_after_both_displaced_passes_when_crew_trashes_the_target() {
        for name in ["flyswatter", "hafrun", "descent"] {
            let mut g = equipped("konjin", &["arruaceiras_crew"]);
            let mut inner = g.servers.sites[0].ice[0].clone();
            inner.id = id(name).unwrap();
            inner.instance = 2;
            g.servers.sites[1].ice.push(inner);
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(1));
            select(&mut g, |a| a.contribution == Some(0));
            select(&mut g, |a| a.site == Some(("rd", true, 0)));
            let before = strength(current(&g));
            select(&mut g, |a| a.ability_mode == Some("weaken"));
            assert_eq!(strength(current(&g)), before - 2);
            assert_eq!(g.tags, 1);
            assert_eq!(g.rig.pieces[0].used, Some(g.serial));
            assert_eq!(g.run.as_ref().unwrap().server, "hq");
            if name == "flyswatter" {
                let mut branch = g.clone();
                // The other copy in Archives must never inherit the pump link.
                branch.archive(id(name).unwrap(), true);
                let slot = branch.archives_public.len();
                select(&mut branch, |a| a.ability_mode == Some("trash"));
                for side in [Side::Runner, Side::Corp] {
                    assert_eq!((branch.phase, branch.side), (Phase::EncounterIce, side));
                    let run = branch.run.as_ref().unwrap();
                    assert!(run.encounter.is_none() && run.approached_ice.is_none());
                    assert_eq!(run.public_departed_ice(&branch), Some(slot));
                    let mut hidden = branch.clone();
                    hidden.archives_public[slot] = false;
                    assert_eq!(
                        hidden.run.as_ref().unwrap().public_departed_ice(&hidden),
                        None
                    );
                    pass(&mut branch);
                }
                assert_eq!(current(&branch).site, ("hq", true, 0));
                let run = branch.run.as_ref().unwrap();
                assert_eq!((run.position, run.passed_ice), (1, 0));
                assert_eq!(run.approached_ice, Some(1));
                assert_eq!(run.archived_ice, None);
                assert_eq!(run.public_departed_ice(&branch), None);
                assert!(branch.servers.sites[1].ice.is_empty());
                fire(&mut branch);
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!(branch.run.as_ref().unwrap().passed_ice, 1);
            }
            fire(&mut g);
            assert!(g.run.is_none());
            assert_eq!((g.side, g.phase), (Side::Runner, Phase::Response));
        }
    }

    #[test]
    fn konjin_chisel_rebases_the_outer_ice_immediately_when_the_inner_host_leaves() {
        for name in ["hafrun", "flyswatter"] {
            let mut g = before_run("konjin", &["chisel"]);
            let mut inner = g.servers.sites[0].ice[0].clone();
            inner.id = id(name).unwrap();
            inner.instance = 2;
            g.servers.sites[0].ice.insert(0, inner);
            let site = ("hq", true, 0);
            select(&mut g, |a| a.kind == "play");
            select(&mut g, |a| a.site == Some(site));
            if g.phase == Phase::Program {
                select(&mut g, |a| a.kind == "choice");
            }
            pass(&mut g);
            pass(&mut g);
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(1));
            select(&mut g, |a| a.contribution == Some(0));
            let target = menu(&g).into_iter().find(|a| a.site == Some(site)).unwrap();
            assert_eq!(g.run.as_ref().unwrap().position, 2);
            g.apply(target).unwrap();
            if name == "flyswatter" {
                // No paid window was opened on the removed ice.
                assert_eq!(g.discard[0], [id(name).unwrap()]);
                assert_eq!(g.discard[1], [id("chisel").unwrap()]);
                assert_eq!(current(&g).ice, id("konjin").unwrap());
                assert_eq!(current(&g).site, site);
                assert_eq!(g.run.as_ref().unwrap().position, 1);
                fire(&mut g);
                assert_eq!(g.phase, Phase::Movement);
                assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
            } else {
                assert_eq!(g.rig.pieces[0].virus, Some(1));
                assert_eq!(current(&g).site, site);
                fire(&mut g);
                assert!(g.run.is_none());
            }
        }
    }

    #[test]
    fn ganked_keeps_its_access_through_crew_payment_then_resumes_the_next_card() {
        let mut g = equipped("rime", &["arruaceiras_crew"]);
        g.servers.sites[1].ice = std::mem::take(&mut g.servers.sites[0].ice);
        g.deal.corp.deck = vec![id("ganked").unwrap(), id("hedge_fund").unwrap()];
        let run = g.run.get_or_insert_default();
        run.server = "rd";
        run.central = 2;
        crate::run::begin_access(&mut g).unwrap();
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        select(&mut g, |a| a.ability_mode == Some("trash"));
        let run = g.run.as_ref().unwrap();
        assert_eq!(run.visible_access(&g), id("ganked").ok());
        assert!(run.encounter.is_none());
        fire(&mut g);
        let run = g.run.as_ref().unwrap();
        assert_eq!(g.phase, Phase::Access);
        assert_eq!((run.index, run.total, run.passed_ice), (2, 2, 0));
        assert_eq!(run.visible_access(&g), id("hedge_fund").ok());
        assert_eq!(g.discard[0], [id("ganked").unwrap(), id("rime").unwrap()]);
    }

    #[test]
    fn cookbook_reprices_encountered_ice_before_gachapon_resumes() {
        let mut g = equipped("palisade", &["cookbook", "gachapon"]);
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 6];
        g.deal.runner.deck[0] = id("chisel").unwrap();
        let mut g = begin(g);
        let before = strength(current(&g));
        select(&mut g, |a| a.kind == "ability");
        select(&mut g, |a| a.other == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        if g.phase == Phase::Program {
            select(&mut g, |a| a.kind == "choice");
        }
        for yes in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(yes));
            assert_eq!(strength(current(&branch)), before - i16::from(yes));
            assert_eq!(
                menu(&branch).iter().filter(|a| a.other.is_some()).count(),
                5
            );
        }
    }

    #[test]
    fn forced_encounter_preserves_counter_changes_on_the_outer_host() {
        let mut g = before_run("konjin", &[]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("palisade").unwrap();
        inner.instance = 2;
        g.servers.sites[1].ice.push(inner);
        let mut g = begin(g);
        let outer_site = current(&g).site;
        let before = strength(current(&g));
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        let inner = strength(current(&g));
        crate::rig::place(&mut g, id("chisel").unwrap(), 0, Some(outer_site)).unwrap();
        crate::rig::hosts::add_virus(&mut g, 0, 1);
        let outer_strength = |g: &Game| match &current(g).outer {
            Some(Outer::Priority(parent)) => strength(parent),
            _ => panic!("Expected a nested Konjin encounter"),
        };
        assert_eq!(outer_strength(&g), before - 1);
        assert_eq!(strength(current(&g)), inner);
        let mut purged = g.clone();
        crate::rig::hosts::purge(&mut purged).unwrap();
        assert_eq!(outer_strength(&purged), before);
        crate::rig::runner_trash(&mut g, 0);
        assert_eq!(outer_strength(&g), before);
        assert_eq!(strength(current(&g)), inner);
    }

    #[test]
    fn sisyphus_chisel_removal_does_not_pass_the_same_ice_twice() {
        let mut g = before_run("tithe", &["chisel", "sure_gamble"]);
        g.scored[0].push(id("sisyphus_protocol").unwrap());
        select(&mut g, |a| a.kind == "play" && a.id == id("chisel").ok());
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        if g.phase == Phase::Program {
            select(&mut g, |a| a.kind == "choice");
        }
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("pay"));
        let run = g.run.as_ref().unwrap();
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
        assert_eq!((run.position, run.passed_ice, run.encounters), (1, 1, 2));
        assert!(run.encounter.is_none() && run.vacated);
        assert_eq!(g.discard[0], [id("tithe").unwrap()]);
    }

    #[test]
    fn konjin_into_afshar_uses_the_protected_server_for_its_break_limit() {
        let mut g = equipped("afshar", &["unity"]);
        let mut outer = g.servers.sites[0].ice[0].clone();
        outer.id = id("konjin").unwrap();
        outer.instance = 2;
        g.servers.sites[1].ice.push(outer);
        select(&mut g, |a| a.kind == "run" && a.server == Some("rd"));
        for _ in 0..4 {
            pass(&mut g);
        }
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(g.run.as_ref().unwrap().server, "rd");
        select(&mut g, |a| a.break_count == Some(1));
        for index in 0..2 {
            let mut b = g.clone();
            select(&mut b, |a| a.sub_index == Some(index));
            assert!(menu(&b).iter().all(|a| a.break_count.is_none()));
            let credits = b.credits[1];
            fire(&mut b);
            if index == 0 {
                assert!(b.run.is_none());
                assert_eq!(b.credits[1], credits);
            } else {
                assert_eq!(b.credits[1], credits - 2);
                assert_eq!(current(&b).site, ("rd", true, 0));
                assert_eq!(b.run.as_ref().unwrap().passed_ice, 0);
            }
        }
    }

    #[test]
    fn forced_encounter_rejects_a_reinstalled_copy_and_resumes_after_damage_costs() {
        let mut g = before_run("konjin", &["sure_gamble"; 4]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("semak_samun").unwrap();
        inner.instance = 2;
        g.servers.sites[1].ice.push(inner);
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        fire(&mut g);
        let mut ended = g.clone();
        select(&mut ended, |a| a.mode == Some("end"));
        assert!(ended.run.is_none());
        let mut changed = g.clone();
        changed.servers.sites[0].ice[0].instance = 3;
        let pay = menu(&changed)
            .into_iter()
            .find(|a| a.mode == Some("damage"))
            .unwrap();
        assert!(changed.apply(pay).is_err());
        g.apply(pay).unwrap();
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(current(&g).site, ("hq", true, 0));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
    }

    #[test]
    fn konjin_tunnel_vision_checks_the_encountered_ice_server_for_both_breaks() {
        let mut g = equipped("konjin", &["tunnel_vision"]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("anemone").unwrap();
        inner.instance = 2;
        g.servers.sites[1].ice.push(inner);
        for mark in ["hq", "rd"] {
            g.identity.mark = Some(mark);
            let mut run = begin(g.clone());
            select(&mut run, |a| a.contribution == Some(1));
            select(&mut run, |a| a.contribution == Some(0));
            select(&mut run, |a| a.site == Some(("rd", true, 0)));
            assert_eq!(run.run.as_ref().unwrap().server, "hq");
            let actions: Vec<_> = menu(&run)
                .into_iter()
                .filter(|a| a.rig == Some(0))
                .map(|a| (a.dynamic, a.break_count))
                .collect();
            let mut expected = vec![];
            if mark == "rd" {
                expected.push((Some("auto-pump-and-break"), None));
                expected.push((None, Some(2)));
            }
            expected.push((Some("pump"), None));
            assert_eq!(actions, expected, "marked {mark}");
        }
    }

    #[test]
    fn konjin_damage_returns_to_the_original_ice_unless_the_run_ended() {
        for (name, grip, damage) in [
            ("anemone", "sure_gamble", 1),
            ("diviner", "jailbreak", 1),
            ("karuna", "sure_gamble", 4),
        ] {
            let mut g = before_run("konjin", &[grip; 4]);
            let mut inner = g.servers.sites[0].ice[0].clone();
            inner.id = id(name).unwrap();
            inner.instance = 2;
            g.servers.sites[1].ice.push(inner);
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(1));
            select(&mut g, |a| a.contribution == Some(0));
            select(&mut g, |a| a.site == Some(("rd", true, 0)));
            fire(&mut g);
            if name == "karuna" {
                assert_eq!(g.discard[1].len(), 2);
                let mut jack = g.clone();
                select(&mut jack, |a| a.answer == Some(true));
                assert!(jack.run.is_none());
                assert_eq!(jack.discard[1].len(), 2);
                select(&mut g, |a| a.answer == Some(false));
            }
            assert_eq!(g.discard[1].len(), damage);
            assert_eq!(current(&g).site, ("hq", true, 0));
            assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
            fire(&mut g);
            assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
        }
    }

    #[test]
    fn konjin_resumes_after_bran_click_breaks_or_a_free_inward_install() {
        for (target, server) in [(0, "hq"), (1, "rd")] {
            let mut g = before_run("konjin", &[]);
            let mut inner = g.servers.sites[0].ice[0].clone();
            inner.id = id("bran_1_0").unwrap();
            inner.instance = 2;
            g.servers.installed_count = 2;
            g.servers.sites[target].ice.insert(0, inner);
            g.deal.corp.hand = vec![id("palisade").unwrap()];
            let mut g = begin(g);
            let original = g.run.as_ref().unwrap().position;
            select(&mut g, |a| a.contribution == Some(1));
            select(&mut g, |a| a.contribution == Some(0));
            select(&mut g, |a| a.site == Some((server, true, 0)));
            for i in [2, 1] {
                select(&mut g, |a| a.kind == "runner-ability");
                select(&mut g, |a| a.sub_index == Some(i));
            }
            let mut broken = g.clone();
            select(&mut broken, |a| a.kind == "runner-ability");
            fire(&mut broken);
            assert_eq!(broken.clicks[1], 0);
            assert_eq!(current(&broken).site, ("hq", true, original - 1));
            assert_eq!(broken.run.as_ref().unwrap().position, original);
            fire(&mut g);
            select(&mut g, |a| a.hand == Some(0));
            if target == 0 {
                // Remove both in either order. Even a new copy in the
                // first slot cannot inherit the caller or a pass trigger.
                for order in [[0, 1], [1, 0]] {
                    let mut empty = g.clone();
                    for slot in order {
                        select(&mut empty, |a| a.site == Some((server, true, slot)));
                    }
                    let r = empty.run.as_ref().unwrap();
                    assert!(r.encounter.is_none() && r.vacated);
                    assert_eq!((r.position, r.passed_ice), (2, 0));
                    assert_eq!(empty.phase, Phase::Movement);
                    assert_eq!(empty.servers.sites[0].ice.len(), 1);
                    assert_eq!(empty.servers.sites[0].ice[0].instance, 3);
                }
            }
            let mut replace = g.clone();
            select(&mut replace, |a| a.site == Some((server, true, 0)));
            if target == 0 {
                select(&mut replace, |a| a.mode == Some("decline"));
            }
            assert_eq!(replace.discard[0].last(), Some(&id("bran_1_0").unwrap()));
            assert_eq!(
                replace.servers.sites[target].ice[0].id,
                id("palisade").unwrap()
            );
            assert_eq!(replace.phase, Phase::EncounterIce);
            assert_eq!(current(&replace).site, ("hq", true, original - 1));
            assert_eq!(replace.run.as_ref().unwrap().position, original);
            select(&mut g, |a| a.mode == Some("decline"));
            let position = original + usize::from(server == "hq");
            assert_eq!(g.servers.sites[target].ice[0].id, id("palisade").unwrap());
            assert_eq!(g.phase, Phase::EncounterIce);
            assert_eq!(current(&g).site, ("hq", true, position - 1));
            let run = g.run.as_ref().unwrap();
            assert_eq!((run.position, run.passed_ice), (position, 0));
        }
    }

    #[test]
    fn konjin_into_boto_either_ends_the_run_or_returns_after_both_trash_offers() {
        let mut g = before_run("konjin", &["cleaver", "carmen", "sure_gamble"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let operation = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![operation];
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("boto").unwrap();
        inner.instance = 2;
        g.servers.sites[1].ice.push(inner);
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.contribution == Some(1));
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        fire(&mut g);
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert_eq!(g.samples.as_deref(), Some([3, 2].as_slice()));
        let power = g.servers.clone_power;
        for _ in 0..2 {
            assert_eq!(g.side, Side::Corp);
            assert_eq!(current(&g).site, ("rd", true, 0));
            let mut paid = g.clone();
            select(&mut paid, |a| a.hand == Some(0));
            assert!(paid.run.is_none());
            assert_eq!(paid.phase, Phase::Response);
            assert_eq!(paid.discard[0], [operation]);
            assert_eq!(paid.archives_public, [false]);
            assert_eq!(paid.servers.clone_power, power + 1);
            select(&mut g, |a| a.mode == Some("decline"));
        }
        assert_eq!(g.deal.corp.hand, [operation]);
        assert_eq!(current(&g).site, ("hq", true, 0));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        assert_eq!(g.servers.clone_power, power);
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
    }

    #[test]
    fn konjin_resolves_the_paid_psi_before_offering_a_nested_encounter() {
        let mut g = with_grid("konjin", &["sure_gamble"; 4]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.instance = 3;
        inner.id = id("palisade").unwrap();
        g.servers.sites[1].ice.push(inner);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.bad_pub = 1;
        let mut g = begin(g);
        g.credits = [3, 5];
        for corp in [0, 1] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.contribution == Some(corp));
            assert_eq!(branch.credits, [3, 5]);
            select(&mut branch, |a| a.contribution == Some(1));
            assert_eq!(branch.credits, [3 - corp, 5]);
            select(&mut branch, |a| a.contribution == Some(1));
            assert_eq!(branch.credits, [4 - corp, 5]);
            assert_eq!(branch.run.as_ref().unwrap().credits, 0);
            assert_eq!(focus(&branch)["id"], "shackleton_grid");
            let mut lethal = branch.clone();
            lethal.deal.runner.hand.pop();
            select(&mut lethal, |a| a.answer == Some(true));
            assert_eq!(lethal.reason, Some("flatline"));
            assert_eq!(lethal.run.as_ref().unwrap().encounters, 1);
            for accept in [false, true] {
                let mut result = branch.clone();
                select(&mut result, |a| a.answer == Some(accept));
                assert_eq!(result.deal.runner.hand.len(), if accept { 0 } else { 4 });
                if corp == 0 {
                    assert_eq!(result.side, Side::Corp);
                    select(&mut result, |a| a.site == Some(("rd", true, 0)));
                    assert_eq!(current(&result).ice, id("palisade").unwrap());
                } else {
                    assert_eq!(current(&result).ice, id("konjin").unwrap());
                }
                assert_eq!(
                    (result.phase, result.side),
                    (Phase::EncounterIce, Side::Runner)
                );
                assert_eq!(result.credits, [4 - corp, 5]);
            }
        }
    }

    #[test]
    fn manifold_holds_success_until_the_spend_listener_finishes() {
        let mut g = with_grid("palisade", &["sure_gamble"; 4]);
        g.servers.sites[0].ice.clear();
        g.delayed.lockdown = id("hyoubu_precog_manifold").ok();
        g.delayed.manifold = Some("hq");
        g.bad_pub = 1;
        g.credits = [3, 5];
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for _ in 0..7 {
            pass(&mut g);
        }
        for corp in [0, 1] {
            let mut branch = g.clone();
            for amount in [corp, 1, 1] {
                select(&mut branch, |a| a.contribution == Some(amount));
            }
            let run = branch.run.as_ref().unwrap();
            assert_eq!(crate::run::run_phase(&branch, run), "success");
            assert!(run.successful && !run.stop_requested && !run.breached_target);
            assert_eq!(crate::effects::focus(&branch)["id"], "shackleton_grid");
            assert!(branch.effect.psi.is_none() && branch.rig.funding.is_none());
            select(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.deal.runner.hand.len(), 0);
            assert_eq!(branch.credits, [3 - corp, 5]);
            if corp == 0 {
                assert!(branch.run.is_none() && branch.success);
            } else {
                assert_eq!(branch.phase, Phase::SelectAccess);
                assert!(branch.run.unwrap().breached_target);
            }
        }
    }

    #[test]
    fn konjin_keeps_the_corp_bid_sealed_until_both_sides_commit() {
        let g = encounter("konjin", &[]);
        assert_eq!(current(&g).count, 0);
        let mut zero = g.clone();
        let mut two = g.clone();
        select(&mut zero, |a| a.contribution == Some(0));
        select(&mut two, |a| a.contribution == Some(2));
        assert_eq!(two.side, Side::Runner);
        assert_eq!(menu(&zero), menu(&two));
        assert_eq!(zero.credits, g.credits);
        assert_eq!(two.credits, g.credits);
        select(&mut two, |a| a.contribution == Some(2));
        assert_eq!(two.credits, [g.credits[0] - 2, g.credits[1] - 2]);
        fire(&mut two);
        assert_eq!(two.phase, Phase::Movement);
    }

    #[test]
    fn saisentan_only_bonuses_the_first_hit_of_each_unbroken_row() {
        for (kind, count) in [(0, 6), (1, 3)] {
            let mut g = encounter("saisentan", &["sure_gamble"; 6]);
            select(&mut g, |a| a.runner_type == Some(kind));
            fire(&mut g);
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(g.discard[1].len(), count);
            assert_eq!(
                g.samples.unwrap(),
                (7 - count..=6).rev().collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn a_lethal_bonus_stops_the_added_row_before_its_draw() {
        let mut g = encounter("saisentan", &["sure_gamble"]);
        select(&mut g, |a| a.runner_type == Some(0));
        let e = current_mut(&mut g);
        e.before = 1;
        e.count = 4;
        let deck = g.deal.runner.deck.len();
        fire(&mut g);
        assert_eq!(g.winner, Some(Side::Corp));
        assert_eq!(g.reason, Some("flatline"));
        assert_eq!(g.deal.runner.deck.len(), deck);
        assert_eq!(g.samples.unwrap(), [1]);
    }

    #[test]
    fn added_damage_waits_for_the_bonus_receipt_before_drawing_once() {
        for first_offer in [false, true] {
            let mut g = encounter("saisentan", &["strike_fund"; 2]);
            select(&mut g, |a| a.runner_type == Some(0));
            // Isolate the added row. All printed rows have been broken.
            let e = current_mut(&mut g);
            e.before = 1;
            e.count = 4;
            e.broken = 0b1110;
            let deck = g.deal.runner.deck.len();
            let credits = g.credits[1];
            fire(&mut g);
            assert_eq!(g.discard[1].len(), 1);
            select(&mut g, |a| a.answer == Some(first_offer));
            assert_eq!(g.discard[1].len(), 2);
            assert!(g.deal.runner.hand.is_empty());
            assert_eq!(g.deal.runner.deck.len(), deck);
            assert_eq!(g.phase, Phase::Damage);
            select(&mut g, |a| a.answer == Some(!first_offer));
            assert!(g.damage.is_none());
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(g.credits[1], credits + 2);
            assert_eq!(g.deal.runner.deck.len(), deck - 1);
            assert_eq!(g.deal.runner.hand.len(), 1);
            assert_eq!(g.samples.unwrap(), [2, 1]);
        }
    }

    #[test]
    fn named_ice_types_keep_frozen_order_and_apply_the_current_choice() {
        let mut g = encounter("engram_flush", &["mayfly", "sure_gamble"]);
        assert_eq!(menu(&g).len(), 4);
        let mut frozen = g.clone();
        select(&mut frozen, |a| a.runner_type == Some(1));
        assert_eq!(current(&frozen).chosen, Some(Kind::Program));
        g.menu_pool = Some(crate::menu_pool::Pool::Open);
        assert_eq!(menu(&g).len(), 10);
        for (i, kind) in [
            Kind::Event,
            Kind::Hardware,
            Kind::Program,
            Kind::Resource,
            Kind::Agenda,
            Kind::Asset,
            Kind::Ice,
            Kind::Operation,
            Kind::Upgrade,
            Kind::Identity,
        ]
        .into_iter()
        .enumerate()
        {
            let mut named = g.clone();
            let action = menu(&named)[i];
            assert_eq!(action.runner_type, Some(i as u8));
            named.apply(action).unwrap();
            assert_eq!(current(&named).chosen, Some(kind));
            fire(&mut named);
            if matches!(kind, Kind::Program | Kind::Event) {
                assert_eq!(menu(&named).len(), 2);
                select(&mut named, |a| a.stack_slot.is_some());
                assert_eq!(card(named.discard[1][0]).kind, kind);
            } else {
                assert_eq!(named.deal.runner.hand, g.deal.runner.hand);
            }
            assert_eq!(named.phase, Phase::Movement);
        }
    }

    #[test]
    fn current_saisentan_matches_programs_at_the_new_index() {
        for (index, count) in [(1, 3), (2, 6), (9, 3)] {
            let mut g = encounter("saisentan", &["mayfly"; 6]);
            g.menu_pool = Some(crate::menu_pool::Pool::Open);
            select(&mut g, |a| a.runner_type == Some(index));
            fire(&mut g);
            assert_eq!(g.discard[1].len(), count);
            assert_eq!(g.phase, Phase::Movement);
        }
    }

    #[test]
    fn engram_flush_resumes_after_a_grip_trash_trigger_and_recomputes_targets() {
        let mut g = encounter("engram_flush", &["strike_fund", "mayfly", "sure_gamble"]);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        let mut resonator = g.servers.sites[0].ice[0].clone();
        resonator.id = id("storgotic_resonator").unwrap();
        resonator.instance += 1;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: Vec::new(),
            root: vec![resonator],
        });
        let before = g.credits[1];
        select(&mut g, |a| a.runner_type == Some(0));
        fire(&mut g);
        assert_eq!(menu(&g).len(), 3);
        select(&mut g, |a| a.id == id("strike_fund").ok());
        assert_eq!((g.phase, g.side), (Phase::Damage, Side::Runner));
        // Runner is active, so the Corp's Storgotic counter has to wait.
        assert_eq!(g.servers.sites[3].root[0].power, 0);
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.servers.sites[3].root[0].power, 1);
        assert!(!crate::reactions::resolving(&g, "trash"));
        assert_eq!(g.credits[1], before + 2);
        assert_eq!(menu(&g).len(), 2);
        assert_eq!(menu(&g)[0].id, id("sure_gamble").ok());
        select(&mut g, |a| a.mode == Some("decline"));
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn vicsek_waits_for_the_tag_install_before_trashing_itself() {
        let mut g = encounter("vicsek", &["dr_nuka_vrolyck"]);
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        fire(&mut g);
        assert_eq!((g.tags, g.phase), (1, Phase::RigChoice));
        assert_eq!(g.servers.sites[0].ice.len(), 1);
        assert!(g.discard[0].is_empty());
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        for choice in choices {
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!((branch.tags, branch.phase), (1, Phase::Movement));
            assert!(branch.servers.sites[0].ice.is_empty());
            assert_eq!(branch.discard[0], [id("vicsek").unwrap()]);
            assert_eq!(branch.rig.pieces.len(), usize::from(choice.hand.is_some()));
        }
    }

    #[test]
    fn vicsek_repeats_the_original_tags_once_after_damage_reactions() {
        let mut g = encounter("vicsek", &["strike_fund", "sure_gamble"]);
        g.tags = 2;
        fire(&mut g);
        assert_eq!((g.tags, g.phase), (2, Phase::Damage));
        assert_eq!(g.discard[1].len(), 2);
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.tags, g.phase), (5, Phase::Movement));
        assert_eq!(g.discard[0], [id("vicsek").unwrap()]);
    }

    #[test]
    fn cloud_eater_grants_both_tags_before_sebastiao_and_delays_damage_until_install() {
        let mut g = before_run(
            "cloud_eater",
            &[
                "dr_nuka_vrolyck",
                "sure_gamble",
                "sure_gamble",
                "sure_gamble",
            ],
        );
        g.identities[1] = id("sebastiao_souza_pessoa_activist_organizer").unwrap();
        g.servers.sites[0].ice[0].extra.cloud_eater_rez = Some(g.serial);
        let mut g = begin(g);
        let mut broken = g.clone();
        fire(&mut g);
        assert_eq!(
            (g.tags, g.phase, current(&g).fired),
            (2, Phase::RigChoice, 3)
        );
        assert!(g.samples.as_ref().unwrap().is_empty());
        assert!(g.discard[1].is_empty());
        assert_eq!(g.deal.runner.hand.len(), 4);
        select(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.rig.pieces[0].id, id("dr_nuka_vrolyck").unwrap());
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap(); 3]);
        assert_eq!(current(&g).fired, 7);
        select(&mut g, |a| a.mode == Some("tags"));
        assert_eq!((g.tags, g.phase), (4, Phase::Movement));

        // If no subs fire the optional two tags at encounter end are the
        // first packet. Finishing the install must not reopen priority.
        current_mut(&mut broken).broken = 7;
        fire(&mut broken);
        select(&mut broken, |a| a.mode == Some("tags"));
        assert_eq!((broken.tags, broken.phase), (2, Phase::RigChoice));
        select(&mut broken, |a| a.mode == Some("decline"));
        assert_eq!(broken.phase, Phase::Movement);
        assert!(broken.discard[1].is_empty());
    }

    #[test]
    fn cloud_eater_requires_one_extra_choice_only_on_the_rez_turn() {
        for fresh in [true, false] {
            let mut g = before_run("cloud_eater", &["sure_gamble"; 5]);
            g.servers.sites[0].ice[0].extra.cloud_eater_rez = Some(g.serial - u32::from(!fresh));
            let mut g = begin(g);
            fire(&mut g);
            assert_eq!(g.tags, 2);
            assert_eq!(g.discard[1].len(), 3);
            if fresh {
                assert_eq!(menu(&g).len(), 3);
                select(&mut g, |a| a.mode == Some("tags"));
                assert_eq!(g.tags, 4);
            }
            assert_eq!(g.phase, Phase::Movement);
        }
    }

    #[test]
    fn tributary_can_move_to_another_server_before_the_first_approach() {
        let mut g = before_run("tributary", &[]);
        let old = g.servers.sites[0].ice[0].instance;
        select(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        assert_eq!((g.phase, g.side), (Phase::RootChoice, Side::Corp));
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.phase, g.side), (Phase::Initiation, Side::Runner));
        assert!(g.servers.sites[0].ice.is_empty());
        assert_eq!(g.servers.sites[2].ice[0].instance, old);
        assert_eq!(g.run.as_ref().unwrap().position, 1);
    }

    #[test]
    fn lionsmane_resolves_a_paid_damage_toll_and_a_separate_jack_out_decision() {
        let mut g = encounter("lionsmane", &["sure_gamble"; 6]);
        fire(&mut g);
        assert_eq!(g.deal.runner.hand.len(), 4);
        assert_eq!(menu(&g)[0].credit_cost, Some(3));
        let mut damaged = g.clone();
        damaged.apply(menu(&damaged)[1]).unwrap();
        assert_eq!(damaged.deal.runner.hand.len(), 2);
        assert_eq!(menu(&damaged)[0].purpose, Some("jackOut"));
        damaged.apply(menu(&damaged)[1]).unwrap();
        assert!(damaged.deal.runner.hand.is_empty());
        assert_eq!(damaged.phase, Phase::Movement);
        let balance = g.credits[1];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[1], balance - 3);
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.deal.runner.hand.len(), 4);
    }

    #[test]
    fn devil_charm_rebases_rig_order_and_can_enable_an_initially_unavailable_bypass() {
        let mut g = begin(equipped("sandstone", &["devil_charm", "malandragem"]));
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(
            (order[0].trigger, order[0].rig),
            (Some("encounter"), Some(0))
        );
        assert_eq!(order[1].rig, Some(1));
        let mut reverse = g.clone();
        reverse.apply(order[1]).unwrap();
        assert_eq!(focus(&reverse)["id"], "devil_charm");
        reverse.apply(menu(&reverse)[0]).unwrap();
        assert_eq!(reverse.phase, Phase::EncounterIce);
        assert_eq!(strength(current(&reverse)), -1);
        crate::rig::purge(&mut reverse).unwrap();
        assert_eq!(strength(current(&reverse)), 0);
        g.apply(order[0]).unwrap();
        assert_eq!(menu(&g)[0].purpose, None);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(focus(&g)["id"], "malandragem");
        assert_eq!(menu(&g)[1].mode, Some("spend"));
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(strength(current(&g)), 0);
        assert_eq!(g.servers.sites[0].ice[0].extra.virus, None);
        assert_eq!(g.servers.removed, [id("devil_charm").unwrap()]);
        assert_eq!(g.rig.pieces[0].power, Some(1));
        assert_eq!(g.rig.pieces[0].used, Some(g.serial));
        assert_eq!(g.run.as_ref().unwrap().strength_bonus(2), 0);
    }

    #[test]
    fn seraph_cost_skips_prevention_but_its_damage_subroutine_still_opens_it() {
        let mut g = equipped("seraph", &["airbladex_jsrf_ed"]);
        g.rig.pieces[0].power = Some(2);
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("always_have_a_backup_plan").unwrap(),
        ];
        let mut g = begin(g);
        // Decline the interruption of the encounter ability itself.
        select(&mut g, |a| a.answer == Some(false));
        select(&mut g, |a| a.mode == Some("net"));
        assert_eq!(g.samples.as_deref(), Some([2, 1].as_slice()));
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(reactions::focus(&g)["id"], "steelskin_scarring");
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        fire(&mut g);
        assert_eq!(reactions::focus(&g)["id"], "airbladex_jsrf_ed");
        assert_eq!(g.rig.pieces[0].power, Some(2));
        assert_eq!(menu(&g)[0].purpose, Some("preventDamage"));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.reason, Some("flatline"));
    }

    #[test]
    fn cloud_eater_end_choice_is_a_runner_cost_even_with_corp_damage_listeners() {
        let mut g = before_run("cloud_eater", &["sure_gamble"; 3]);
        g.servers.sites[0].ice[0].extra.cloud_eater_rez = Some(g.serial);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let mut prana = g.servers.sites[0].ice[0].clone();
        prana.id = id("prana_condenser").unwrap();
        prana.instance = 2;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            root: vec![prana],
            ice: Vec::new(),
        });
        let mut g = begin(g);
        current_mut(&mut g).broken = 0b111;
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("net"));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.samples.unwrap(), [3, 2, 1]);
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.servers.sites[3].root[0].power, 0);
    }

    #[test]
    fn modern_ice_costs_use_the_grip_at_the_time_of_the_offer() {
        for n in 0..=3 {
            let mut g = before_run("cloud_eater", &["sure_gamble"; 5]);
            g.menu_pool = Some(crate::menu_pool::Pool::Open);
            g.servers.sites[0].ice[0].extra.cloud_eater_rez = Some(g.serial);
            let mut g = begin(g);
            current_mut(&mut g).broken = 0b111;
            g.deal.runner.hand.truncate(n);
            fire(&mut g);
            let modes = |g: &Game| menu(g).iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>();
            let cloud: &[_] = if n < 3 {
                &["trash", "tags"]
            } else {
                &["trash", "tags", "net"]
            };
            assert_eq!(modes(&g), cloud);
            g.menu_pool = None;
            assert_eq!(modes(&g), ["trash", "tags", "net"]);

            let mut g = before_run("seraph", &["sure_gamble"; 5]);
            g.menu_pool = Some(crate::menu_pool::Pool::Open);
            g.deal.runner.hand.truncate(n);
            let mut g = begin(g);
            let seraph: &[_] = if n < 2 {
                &["credits", "tag"]
            } else {
                &["credits", "net", "tag"]
            };
            assert_eq!(modes(&g), seraph);
            g.menu_pool = None;
            assert_eq!(modes(&g), ["credits", "net", "tag"]);
        }
    }

    #[test]
    fn modern_semak_ends_the_run_only_if_the_alternative_cannot_be_paid() {
        for n in [2, 3] {
            let mut g = begin(equipped("semak_samun", &["airbladex_jsrf_ed"]));
            g.menu_pool = Some(crate::menu_pool::Pool::Open);
            g.deal.runner.hand = vec![id("mayfly").unwrap(); n];
            fire(&mut g);
            if n == 2 {
                assert!(g.run.is_none());
                assert_eq!(g.deal.runner.hand.len(), 2);
            } else {
                assert_eq!(g.phase, Phase::EncounterChoice);
                select(&mut g, |a| a.mode == Some("damage"));
                assert!(g.deal.runner.hand.is_empty());
            }
            assert!(g.winner.is_none());
        }
    }

    #[test]
    fn semak_samun_cost_cannot_be_prevented_by_airblade() {
        let mut g = begin(equipped("semak_samun", &["airbladex_jsrf_ed"]));
        g.deal.runner.hand = vec![id("mayfly").unwrap(); 2];
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("damage"));
        assert_eq!(g.winner, Some(Side::Corp));
        assert!(g.discard[1].iter().all(|&c| c == id("mayfly").unwrap()));
    }

    #[test]
    fn airblade_interrupt_only_protects_the_intrinsic_instruction() {
        let mut g = begin(equipped("funhouse", &["airbladex_jsrf_ed"]));
        assert_eq!(focus(&g)["counters"]["power"], 3);
        let mut decline = g.clone();
        decline.apply(menu(&decline)[1]).unwrap();
        assert_eq!(focus(&decline)["id"], "funhouse");
        assert_eq!(decline.rig.pieces[0].power, Some(3));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.tags), (Phase::EncounterIce, 0));
        assert_eq!(g.rig.pieces[0].power, Some(2));
        fire(&mut g);
        assert_eq!(g.phase, Phase::EncounterChoice);
        assert_eq!(focus(&g)["id"], "funhouse");
    }

    #[test]
    fn airblade_prevents_before_flatline_and_resumes_remaining_subroutines() {
        let mut g = equipped("tithe", &["airbladex_jsrf_ed"]);
        g.rig.pieces[0].power = Some(1);
        let mut g = begin(g);
        let before = g.credits[0];
        fire(&mut g);
        assert_eq!(g.phase, Phase::Damage);
        let options = menu(&g);
        assert_eq!(
            (options[0].purpose, options[1].contribution),
            (Some("preventDamage"), Some(1))
        );
        let mut decline = g.clone();
        decline.apply(options[0]).unwrap();
        assert_eq!(decline.winner, Some(Side::Corp));
        g.apply(options[1]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.credits[0], before + 1);
        assert_eq!(g.discard[1], [id("airbladex_jsrf_ed").unwrap()]);
        assert_eq!(g.samples.unwrap(), Vec::<usize>::new());
    }

    #[test]
    fn backstitching_only_on_the_mark_closes_later_ice_and_interrupt_queues() {
        let mut g = equipped("sandstone", &["backstitching", "airbladex_jsrf_ed"]);
        g.identity.mark = Some("rd");
        let off_mark = begin(g.clone());
        assert_eq!(focus(&off_mark)["id"], "airbladex_jsrf_ed");
        g.identity.mark = Some("hq");
        let mut g = begin(g);
        assert_eq!(focus(&g)["id"], "backstitching");
        assert_eq!(menu(&g)[0].purpose, Some("optional"));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.rig.pieces[0].power, Some(3));
        assert_eq!(g.discard[1], [id("backstitching").unwrap()]);
        assert_eq!(g.servers.sites[0].ice[0].extra.virus, None);
    }

    fn physarum_at_funhouse() -> Game {
        let mut g = before_run("funhouse", &["physarum_entangler"]);
        g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.apply(menu(&g).into_iter().find(|a| a.kind == "select").unwrap())
            .unwrap();
        if g.phase == Phase::Program {
            g.apply(menu(&g).into_iter().find(|a| a.kind == "choice").unwrap())
                .unwrap();
        }
        pass(&mut g);
        pass(&mut g);
        begin(g)
    }

    #[test]
    fn physarum_funds_each_subroutine_before_bypass_and_resumes_if_declined() {
        let mut g = physarum_at_funhouse();
        let pool = g.credits[1];
        assert_eq!(g.phase, Phase::Break);
        let mut declined = g.clone();
        declined.apply(menu(&declined)[1]).unwrap();
        assert_eq!(focus(&declined)["id"], "funhouse");
        assert_eq!(declined.credits[1], pool);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.credits[1], pool - i16::from(current(&g).count));
        assert_eq!(current(&g).fired, 0);
        assert_eq!(g.rig.pieces[0].used, None);
    }

    #[test]
    fn physarum_orders_each_heap_copy_even_after_spending_the_last_credit() {
        let mut g = physarum_at_funhouse();
        let jeitinho = id("jeitinho").unwrap();
        g.points[1] = 3;
        g.discard[1] = vec![jeitinho, id("sure_gamble").unwrap(), jeitinho];
        let fee = i16::from(current(&g).count);
        for spare in [0, 1, 2] {
            let mut branch = g.clone();
            branch.credits[1] = fee + spare;
            branch.apply(menu(&branch)[0]).unwrap();
            assert_eq!(focus(&branch), Value::Null);
            let order = menu(&branch);
            assert_eq!(order.len(), 2);
            assert!(order.iter().all(|a| a.trigger == Some("bypass")));
            assert_eq!((order[0].heap, order[1].heap), (Some(0), Some(2)));
            let clicks = branch.clicks[1];
            branch.apply(order[0]).unwrap();
            for _ in 0..spare {
                assert_eq!(focus(&branch)["id"], "jeitinho");
                select(&mut branch, |a| a.answer == Some(true));
            }
            assert_eq!(branch.phase, Phase::Movement);
            assert_eq!(branch.credits[1], 0);
            assert_eq!(branch.clicks[1], clicks - spare as u8);
            assert_eq!(branch.discard[1].len(), if spare > 0 { 2 } else { 3 });
            assert_eq!(branch.rig.pieces.len(), 1 + usize::from(spare > 0));
            assert_eq!(current(&branch).fired, 0);
        }
    }

    #[test]
    fn capybara_survives_a_prior_unique_jeitinho_install_in_the_same_bypass() {
        let mut g = equipped("palisade", &["jeitinho", "capybara"]);
        let weapon = id("jeitinho").unwrap();
        g.discard[1] = vec![weapon];
        g.resolving = Some(id("s_dobrado").unwrap());
        g.points[0] = 3;
        crate::run::initiate(
            &mut g,
            Action {
                server: Some("hq"),
                ..Default::default()
            },
        )
        .unwrap();
        for _ in 0..4 {
            pass(&mut g);
        }
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!((order[0].rig, order[1].heap), (Some(1), Some(0)));
        for first in order {
            let mut branch = g.clone();
            branch.apply(first).unwrap();
            select(&mut branch, |a| a.answer == Some(true));
            select(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.phase, Phase::Movement);
            assert!(!branch.servers.sites[0].ice[0].rezzed);
            assert_eq!(branch.servers.removed, [id("capybara").unwrap()]);
            assert_eq!(branch.rig.pieces.len(), 1);
            assert_eq!(branch.rig.pieces[0].id, weapon);
            assert_eq!(branch.discard[1], [weapon]);
        }
    }

    #[test]
    fn run_wide_and_visible_title_protection_survive_to_the_next_ice() {
        for by_title in [false, true] {
            let mut g = begin(equipped("palisade", &["arruaceiras_crew"]));
            let id = current(&g).ice;
            current_mut(&mut g).reduction = 10;
            let run = g.run.as_mut().unwrap();
            if by_title {
                run.protected.push(id);
            } else {
                run.access_lock = true;
            }
            select(&mut g, |a| a.ability_mode == Some("trash"));
            assert_eq!(current(&g).ice, id);
            assert!(g.discard[0].is_empty());
            assert_eq!(g.discard[1].len(), 1);
        }
    }

    #[test]
    fn protected_ice_keeps_the_encounter_after_crew_pays_its_trash_cost() {
        let mut g = begin(equipped("kessleroid", &["arruaceiras_crew"]));
        current_mut(&mut g).reduction = 10;
        let credits = g.credits[1];
        select(&mut g, |a| a.ability_mode == Some("trash"));
        assert_eq!(g.credits[1], credits - 2);
        assert_eq!(g.discard[1], [id("arruaceiras_crew").unwrap()]);
        assert!(g.discard[0].is_empty());
        assert_eq!(current(&g).ice, id("kessleroid").unwrap());
        fire(&mut g);
        assert!(g.run.is_none());
    }

    #[test]
    fn shelter_interrupts_a_barrier_install_without_entering_the_encounter() {
        let mut g = equipped("ablative_barrier", &["lago_paranoa_shelter"]);
        let site = ("hq", true, 0);
        g.servers.get_mut(site).unwrap().rezzed = false;
        g.points[1] = 3;
        g.credits[0] = 10;
        g.deal.corp.hand = vec![id("the_powers_that_be").unwrap()];
        let steel = id("steelskin_scarring").unwrap();
        let gamble = id("sure_gamble").unwrap();
        g.deal.runner.deck = vec![steel, gamble, gamble, gamble];
        select(&mut g, |a| a.kind == "run" && a.server == Some("hq"));
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.kind == "rez" && a.site == Some(site));
        select(&mut g, |a| a.hand == Some(0));
        select(&mut g, |a| a.server == Some("new"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        let timing = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
        assert_eq!(timing(&g), "approach-ice");
        let mut declined = g.clone();
        select(&mut declined, |a| a.answer == Some(false));
        assert!(declined.discard[1].is_empty());
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(timing(&g), "approach-ice");
        assert_eq!(g.discard[1], [steel]);
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.runner.hand, [gamble; 3]);
        for state in [declined, g] {
            assert_eq!((state.phase, state.side), (Phase::ApproachIce, Side::Corp));
            assert!(state.run.as_ref().unwrap().encounter.is_none());
            assert!(menu(&state).iter().any(|a| a.kind == "rez"));
        }
    }

    #[test]
    fn klevetnik_silences_both_crew_abilities_on_only_the_selected_copy() {
        let mut g = equipped("palisade", &["arruaceiras_crew"; 2]);
        crate::rig::mute(&mut g, 0).unwrap();
        let mut g = begin(g);
        let abilities = |g: &Game| {
            menu(g)
                .into_iter()
                .filter_map(|a| Some((a.rig?, a.ability_mode?)))
                .collect::<Vec<_>>()
        };
        assert_eq!(abilities(&g), [(1, "weaken")]);
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        assert_eq!(abilities(&g), [(1, "trash")]);
        assert_eq!(g.tags, 1);
    }

    #[test]
    fn hush_suppresses_threat_and_entry_text_but_preserves_printed_rows() {
        for name in ["boto", "seraph", "grubber", "paywall", "funhouse"] {
            let mut g = before_run(name, &["hush"]);
            g.points[0] = 4;
            let ice = card(id(name).unwrap());
            let base = ice.strength.unwrap();
            if name == "boto" {
                assert_eq!(g.servers.sites[0].ice_strength(&g, 0, 0), base + 2);
            }
            select(&mut g, |a| a.kind == "play");
            select(&mut g, |a| a.site == Some(("hq", true, 0)));
            pass(&mut g);
            pass(&mut g);
            let credits = g.credits[1];
            let g = begin(g);
            assert_eq!((g.phase, g.credits[1]), (Phase::EncounterIce, credits));
            assert_eq!(
                (strength(current(&g)), current(&g).count),
                (base, ice.printed.rows)
            );
        }
    }

    #[test]
    fn hush_on_attini_restores_payment_at_threat_without_removing_damage() {
        for (hushed, threat) in [(false, 2), (false, 3), (true, 3)] {
            let mut g = before_run("attini", &["hush"]);
            if hushed {
                select(&mut g, |a| a.kind == "play");
                select(&mut g, |a| a.site == Some(("hq", true, 0)));
                pass(&mut g);
                pass(&mut g);
            }
            g.points[0] = threat;
            g.credits[1] = 6;
            g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 2];
            let mut g = begin(g);
            assert_eq!(current(&g).count, 3);
            fire(&mut g);
            if hushed || threat < 3 {
                let mut paid = g.clone();
                for _ in 0..3 {
                    select(&mut paid, |a| {
                        a.mode == Some("pay") && a.credit_cost == Some(2)
                    });
                    select(&mut g, |a| a.mode == Some("resolve"));
                }
                assert_eq!((paid.phase, paid.credits[1]), (Phase::Movement, 0));
                assert_eq!(paid.deal.runner.hand.len(), 2);
            }
            assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
            assert_eq!(g.credits[1], 6);
        }
    }

    #[test]
    fn hush_suppresses_bathynomus_archives_strength_on_rez_but_preserves_damage() {
        let mut g = before_run("bathynomus", &["hush"]);
        let mut ice = g.servers.sites[0].ice.pop().unwrap();
        let base = card(ice.id).strength.unwrap();
        ice.rezzed = false;
        g.servers.sites[2].ice.push(ice);
        assert_eq!(g.servers.sites[2].ice_strength(&g, 0, 0), base + 3);
        let site = ("archives", true, 0);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(site));
        pass(&mut g);
        pass(&mut g);
        g.deal.runner.hand = vec![id("sure_gamble").unwrap(); 3];
        g.credits[0] = 10;
        select(&mut g, |a| a.kind == "run" && a.server == Some("archives"));
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.kind == "rez" && a.site == Some(site));
        pass(&mut g);
        pass(&mut g);
        assert_eq!((strength(current(&g)), current(&g).count), (base, 1));
        fire(&mut g);
        assert_eq!(g.discard[1], [id("sure_gamble").unwrap(); 3]);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn hush_preserves_vertigos_click_loss_but_allows_the_steal() {
        for hushed in [false, true] {
            let mut g = before_run("vertigo", &["hush"]);
            if hushed {
                select(&mut g, |a| a.kind == "play");
                select(&mut g, |a| a.site == Some(("hq", true, 0)));
                pass(&mut g);
                pass(&mut g);
            }
            g.deal.corp.hand = vec![id("offworld_office").unwrap()];
            g.clicks[1] = 2;
            let mut g = begin(g);
            assert_eq!((current(&g).count, g.clicks[1]), (1, 1));
            fire(&mut g);
            assert_eq!((g.phase, g.clicks[1]), (Phase::Movement, 0));
            assert_eq!(g.run.as_ref().unwrap().access_lock, !hushed);
            for _ in 0..5 {
                pass(&mut g);
            }
            assert_eq!(g.phase, Phase::Access);
            assert_eq!(menu(&g).iter().any(|a| a.access == Some("steal")), hushed);
        }
    }

    #[test]
    fn pass_ice_tracks_rig_order_across_hosted_and_unhosted_sources() {
        for names in [["pichacao", "sipa"], ["sipa", "pichacao"]] {
            let mut g = before_run("palisade", &names);
            for name in names {
                select(&mut g, |a| a.kind == "play" && a.id == id(name).ok());
                if name == "pichacao" {
                    select(&mut g, |a| a.site == Some(("hq", true, 0)));
                }
                if g.phase == Phase::Program {
                    select(&mut g, |a| a.mode == Some("decline"));
                }
                pass(&mut g);
                pass(&mut g);
            }
            let mut target = g.servers.sites[0].ice[0].clone();
            target.instance += 1;
            g.servers.sites[1].ice.push(target);
            let mut g = begin(g);
            current_mut(&mut g).broken = 1;
            current_mut(&mut g).fully_broken = true;
            // A prior click makes accepting Pichação return it to the grip.
            g.rig.run_click = Some(g.serial);
            let clicks = g.clicks[1];
            pass_effects(&mut g).unwrap();
            let order = menu(&g);
            assert_eq!(order.len(), 2);
            for (i, action) in order.into_iter().enumerate() {
                assert_eq!(action.id, id(names[i]).ok());
                let mut branch = g.clone();
                branch.apply(action).unwrap();
                for name in [names[i], names[1 - i]] {
                    if name == "pichacao" {
                        assert_eq!(branch.phase, Phase::IceRez);
                        select(&mut branch, |a| a.answer == Some(true));
                    } else {
                        assert_eq!(branch.phase, Phase::RigChoice);
                        select(&mut branch, |a| a.site == Some(("rd", true, 0)));
                    }
                }
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!(branch.clicks[1], clicks + 1);
                assert_eq!(branch.deal.runner.hand, [id("pichacao").unwrap()]);
                assert_eq!(branch.rig.pieces[0].id, id("sipa").unwrap());
                assert_eq!(branch.servers.sites[1].ice[0].instance, 1);
            }
        }
    }

    #[test]
    fn pichacao_resolves_before_vertigo_checks_remaining_clicks() {
        let mut g = before_run("vertigo", &["pichacao"]);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        g.clicks[1] = 2;
        let mut g = begin(g);
        fire(&mut g);
        assert_eq!(
            (g.side, g.phase, g.clicks[1]),
            (Side::Runner, Phase::IceRez, 0)
        );
        assert!(!g.run.as_ref().unwrap().access_lock);
        for accept in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.phase, Phase::Movement);
            assert_eq!(branch.clicks[1], u8::from(accept));
            assert_eq!(branch.run.as_ref().unwrap().access_lock, !accept);
        }
    }

    #[test]
    fn hush_on_rezzed_tocsin_keeps_credit_loss_and_end_the_run() {
        let mut g = before_run("tocsin", &["hush"]);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        assert_eq!(current(&g).count, 3);
        let credits = g.credits[1];
        fire(&mut g);
        assert_eq!(g.credits[1], credits - 2);
        assert!(g.run.is_none());
    }

    #[test]
    fn capacitor_updates_on_crew_tag_before_reality_plus_then_on_last_tag_removal() {
        for start in [0, 1] {
            let mut g = equipped("capacitor", &["arruaceiras_crew", "flip_switch"]);
            g.identities[0] = id("nbn_reality_plus").unwrap();
            g.tags = start;
            let mut g = begin(g);
            let base = card(current(&g).ice).strength.unwrap();
            select(&mut g, |a| a.ability_mode == Some("weaken"));
            // Paying Crew's cost activates Capacitor. The strength
            // reduction waits until the Corp finishes its tag reaction.
            assert_eq!((g.phase, g.tags), (Phase::Identity, start + 1));
            assert_eq!(strength(current(&g)), base + 2);
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(
                (g.phase, strength(current(&g))),
                (Phase::EncounterIce, base)
            );
            select(&mut g, |a| a.ability_mode == Some("remove-tag"));
            assert_eq!(g.tags, start);
            assert_eq!(
                strength(current(&g)),
                if start == 0 { base - 2 } else { base }
            );
        }
    }

    #[test]
    fn hush_suppresses_capacitor_strength_but_preserves_its_printed_payout() {
        let mut g = before_run("capacitor", &["hush"]);
        let base = card(id("capacitor").unwrap()).strength.unwrap();
        g.tags = 3;
        assert_eq!(g.servers.sites[0].ice_strength(&g, 0, 0), base + 2);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.servers.sites[0].ice_strength(&g, 0, 0), base);
        let mut g = begin(g);
        assert_eq!(strength(current(&g)), base);
        let credits = g.credits[0];
        fire(&mut g);
        assert_eq!(g.credits[0], credits + 3);
        assert!(g.run.is_none());
    }

    #[test]
    fn hush_blocks_starlit_knight_grants_but_preserves_printed_tags() {
        let mut g = before_run("starlit_knight", &["hush"]);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        pass(&mut g);
        pass(&mut g);
        g.points[0] = 4;
        g.tags = 3;
        let mut g = begin(g);
        assert_eq!(current(&g).count, 2);
        fire(&mut g);
        assert_eq!((g.phase, g.tags), (Phase::Movement, 5));
    }

    #[test]
    fn starlit_knight_preserves_all_granted_rows_after_seven_tags() {
        let mut g = before_run("starlit_knight", &[]);
        g.points[0] = 4;
        g.tags = 7;
        let mut g = begin(g);
        assert_eq!(current(&g).count, 9);
        current_mut(&mut g).broken = 0xff;
        fire(&mut g);
        assert_eq!(g.tags, 7);
        assert!(g.run.is_none());
    }

    #[test]
    fn crew_cost_still_finds_its_source_after_a_toolkit_empties() {
        let mut g = begin(equipped(
            "palisade",
            &["penumbral_toolkit", "arruaceiras_crew"],
        ));
        g.rig.pieces[0].credit = 2;
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        select(&mut g, |a| a.ability_mode == Some("trash"));
        select(&mut g, |a| a.contribution == Some(2));
        assert!(g.rig.pieces.is_empty());
        assert_eq!(
            g.discard[1],
            [
                id("penumbral_toolkit").unwrap(),
                id("arruaceiras_crew").unwrap()
            ]
        );
        assert_eq!(g.discard[0], [id("palisade").unwrap()]);
    }

    #[test]
    fn audrey_grip_trash_reactions_keep_movement_visible_after_crew_trashes_the_ice() {
        let mut g = begin(equipped("palisade", &["arruaceiras_crew", "audrey_v2"]));
        g.deal.runner.hand = vec![id("strike_fund").unwrap()];
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        select(&mut g, |a| a.ability_mode == Some("trash"));
        let pool = g.credits[1];
        select(&mut g, |a| a.dynamic == Some("pump"));
        select(&mut g, |a| a.hand == Some(0));
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!((g.phase, g.credits[1]), (Phase::EncounterIce, pool + 2));
        assert_eq!(crate::breakers::strength(&g, 0), 0);
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn mic_preserves_the_timing_at_payment_until_priority_resumes() {
        for earlier in [false, true] {
            let expected = if earlier { "movement" } else { "encounter-ice" };
            let mut g = equipped("m_i_c", &["arruaceiras_crew", "lucky_charm"]);
            if earlier {
                let mut outer = g.servers.sites[0].ice[0].clone();
                outer.id = id("flyswatter").unwrap();
                outer.instance = 2;
                g.servers.sites[0].ice.push(outer);
            }
            let mut g = begin(g);
            if earlier {
                select(&mut g, |a| a.ability_mode == Some("trash"));
            }
            pass(&mut g);
            let trash = |g: &mut Game| select(g, |a| a.id == id("m_i_c").ok());
            let phase = |g: &Game| crate::tensor::run_phase(g, g.run.as_ref().unwrap());
            assert_eq!(phase(&g), expected);
            let mut ob = g.clone();
            ob.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            trash(&mut ob);
            assert_eq!((ob.phase, phase(&ob)), (Phase::Identity, expected));
            select(&mut ob, |a| a.answer == Some(false));
            assert_eq!((ob.phase, phase(&ob)), (Phase::IceRez, expected));

            let mut no_click = g.clone();
            no_click.clicks[1] = 0;
            no_click.rig.successful_centrals = 1;
            trash(&mut no_click);
            assert_eq!(
                (no_click.phase, phase(&no_click)),
                (Phase::RigChoice, expected)
            );

            let before = g.clicks[1];
            trash(&mut g);
            assert_eq!((g.phase, phase(&g)), (Phase::IceRez, expected));
            let mut prevented = g.clone();
            prevented.rig.successful_centrals = 1;
            select(&mut prevented, |a| a.mode == Some("resolve"));
            assert_eq!(
                (prevented.phase, phase(&prevented)),
                (Phase::RigChoice, expected)
            );
            select(&mut prevented, |a| a.answer == Some(true));
            assert_eq!(prevented.clicks[1], before);
            select(&mut g, |a| a.mode == Some("spend"));
            assert_eq!(g.clicks[1], before - 1);
            for mut paid in [g, prevented] {
                assert_eq!((paid.phase, paid.side), (Phase::EncounterIce, Side::Corp));
                assert_eq!(phase(&paid), "movement");
                pass(&mut paid);
                pass(&mut paid);
                assert_eq!(paid.phase, Phase::Movement);
                assert_eq!(paid.run.unwrap().passed_ice, 0);
            }
        }
    }

    #[test]
    fn ob_replacements_shorten_the_route_after_envelopment_leaves() {
        let mut g = before_run("envelopment", &[]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("stavka").unwrap();
        inner.instance = 2;
        g.servers.installed_count = 2;
        g.servers.sites[0].ice.insert(0, inner);
        let replacement = id("event_horizon").unwrap();
        g.deal.corp.deck = vec![replacement];
        let mut g = begin(g);
        fire(&mut g);
        let run = g.run.as_ref().unwrap();
        assert!(run.encounter.is_none());
        assert_eq!(run.position, 2);
        select(&mut g, |a| a.answer == Some(true));
        select(&mut g, |a| a.kind == "select" && a.id == Some(replacement));
        select(&mut g, |a| a.server == Some("hq"));
        for remove in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| {
                if remove {
                    a.site == Some(("hq", true, 0))
                } else {
                    a.mode == Some("decline")
                }
            });
            let run = branch.run.as_ref().unwrap();
            assert_eq!(branch.phase, Phase::Movement);
            assert_eq!(run.position, if remove { 1 } else { 2 });
            assert_eq!(run.passed_ice, 0);
            let installed = branch.servers.sites[0].ice.last().unwrap();
            assert!(installed.rezzed && installed.id == replacement);
            // Moving inward either approaches Stavka or reaches HQ. The
            // newly installed outermost copy is never on the route.
            for _ in 0..3 {
                pass(&mut branch);
            }
            if remove {
                assert_eq!(branch.phase, Phase::ApproachServer);
            } else {
                assert_eq!(branch.phase, Phase::Inward);
                pass(&mut branch);
                pass(&mut branch);
                assert_eq!(branch.phase, Phase::ApproachIce);
            }
            let run = branch.run.unwrap();
            assert_eq!(run.position, usize::from(!remove));
            assert_eq!(run.approached_ice, (!remove).then_some(2));
        }
    }

    #[test]
    fn nested_runner_install_keeps_rez_timing_after_envelopment_leaves() {
        let mut g = before_run("envelopment", &["boomerang"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        let replacement = id("event_horizon").unwrap();
        g.deal.corp.deck = vec![replacement];
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.answer == Some(true));
        select(&mut g, |a| a.kind == "select" && a.id == Some(replacement));
        select(&mut g, |a| a.server == Some("hq"));
        let phase = |g: &Game| crate::run::run_phase(g, g.run.as_ref().unwrap());
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        assert_eq!(phase(&g), "encounter-ice");
        select(&mut g, |a| a.hand == Some(0));
        assert_eq!(phase(&g), "encounter-ice");
        select(&mut g, |a| a.purpose == Some("markIce"));
        assert_eq!((g.phase, phase(&g)), (Phase::Movement, "movement"));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
    }

    #[test]
    fn ob_after_crew_displacement_keeps_movement_through_search_and_install() {
        let mut g = equipped("palisade", &["arruaceiras_crew"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.identities[1] = id(crate::rig::offers::BARRY).unwrap();
        g.deal.runner.hand.push(id("boomerang").unwrap());
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("event_horizon").unwrap();
        inner.instance = 2;
        g.servers.installed_count = 2;
        g.servers.sites[0].ice.insert(0, inner);
        let replacement = id("afshar").unwrap();
        g.deal.corp.deck = vec![replacement, id("hedge_fund").unwrap()];
        let mut g = begin(g);
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        select(&mut g, |a| a.ability_mode == Some("trash"));
        pass(&mut g);
        assert_eq!(g.phase, Phase::EncounterIce);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        select(&mut g, |a| {
            a.kind == "ability" && a.site == Some(("hq", true, 0))
        });
        assert_eq!(g.identity.ob.unwrap().timing.resume, Phase::EncounterIce);
        let mut declined = g.clone();
        select(&mut declined, |a| a.answer == Some(false));
        assert!(declined.run.is_none());
        for choose in [
            (|a: &Action| a.answer == Some(true)) as fn(&Action) -> bool,
            |a| a.kind == "select",
            |a| a.server == Some("rd"),
            |a| a.hand == Some(0),
            |a| a.purpose == Some("markIce"),
        ] {
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "movement"
            );
            select(&mut g, choose);
        }
        assert!(g.run.is_none());
        let installed = &g.servers.sites[1].ice[0];
        assert!(installed.rezzed && installed.id == replacement);
    }

    #[test]
    fn crew_waits_for_outside_payment_reactions_before_trashing_either_card() {
        let mut g = equipped("palisade", &["arruaceiras_crew"]);
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("shackleton_grid").unwrap();
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        let mut g = begin(g);
        g.run.as_mut().unwrap().credits = 1;
        g.deal.runner.hand = ["steelskin_scarring", "keiko", "fermenter", "sure_gamble"]
            .map(|name| id(name).unwrap())
            .to_vec();
        select(&mut g, |a| a.ability_mode == Some("weaken"));
        select(&mut g, |a| a.ability_mode == Some("trash"));
        let pool = g.credits[1];
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus(&g)["id"], "shackleton_grid");
        assert_eq!(g.credits[1], pool - 1);
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
        for damage in [false, true] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(damage));
            if damage {
                assert_eq!((branch.phase, branch.side), (Phase::Damage, Side::Runner));
                assert_eq!(branch.rig.pieces.len(), 1);
                assert_eq!(branch.servers.sites[0].ice.len(), 1);
                assert_eq!(
                    crate::run::run_phase(&branch, branch.run.as_ref().unwrap()),
                    "encounter-ice"
                );
                select(&mut branch, |a| a.answer == Some(true));
            }
            assert_eq!(
                (branch.phase, branch.side),
                (Phase::EncounterIce, Side::Runner)
            );
            assert_eq!(branch.credits[1], pool - 1);
            assert!(branch.rig.pieces.is_empty());
            assert_eq!(
                branch.discard[1].last(),
                id("arruaceiras_crew").ok().as_ref()
            );
            assert_eq!(branch.discard[0], [id("palisade").unwrap()]);
        }
    }

    #[test]
    fn crew_trash_closes_priority_without_firing_or_passing_the_ice() {
        let mut g = begin(equipped("palisade", &["arruaceiras_crew"]));
        let pool = g.credits[1];
        let weaken = menu(&g)[0];
        assert_eq!(weaken.ability_mode, Some("weaken"));
        g.apply(weaken).unwrap();
        assert_eq!(g.tags, 1);
        let trash = menu(&g)[0];
        assert_eq!(trash.ability_mode, Some("trash"));
        let mut funded = g.clone();
        funded.run.as_mut().unwrap().publicity = 2;
        funded.run.as_mut().unwrap().credits = 2;
        funded.apply(trash).unwrap();
        assert_eq!(funded.phase, Phase::EncounterChoice);
        assert!(funded.discard[1].is_empty());
        select(&mut funded, |a| a.contribution == Some(2));
        assert_eq!(funded.credits[1], pool);
        assert_eq!(funded.run.as_ref().unwrap().credits, 0);
        assert_eq!(funded.discard[1], [id("arruaceiras_crew").unwrap()]);
        g.apply(trash).unwrap();
        assert_eq!(g.credits[1], pool - 2);
        assert_eq!(g.discard[0], [id("palisade").unwrap()]);
        assert_eq!(g.discard[1], [id("arruaceiras_crew").unwrap()]);
        assert_eq!(g.phase, Phase::EncounterIce);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "movement"
        );
        pass(&mut g);
        pass(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
    }

    #[test]
    fn trendsetting_waits_for_the_ice_trash_then_returns_to_its_caller() {
        for crew in [true, false] {
            let mut g = if crew {
                equipped("whitespace", &["arruaceiras_crew"])
            } else {
                let mut g = before_run("whitespace", &["chisel"]);
                select(&mut g, |a| a.kind == "play");
                select(&mut g, |a| a.site == Some(("hq", true, 0)));
                pass(&mut g);
                pass(&mut g);
                g
            };
            g.scored[0].push(id("aggressive_trendsetting").unwrap());
            for answer in [Some(true), Some(false), None] {
                let mut branch = g.clone();
                branch.clicks[1] = 1 + u8::from(answer.is_some());
                let mut branch = begin(branch);
                if crew {
                    select(&mut branch, |a| a.ability_mode == Some("trash"));
                }
                assert!(branch.run.as_ref().unwrap().encounter.is_none());
                assert_eq!(branch.discard[0], [id("whitespace").unwrap()]);
                if answer.is_some() {
                    assert_eq!(
                        (branch.phase, branch.side),
                        (Phase::EncounterChoice, Side::Runner)
                    );
                    assert_eq!(
                        focus(&branch),
                        json!({"id":"aggressive_trendsetting","advancement":3})
                    );
                    assert_eq!(
                        menu(&branch).iter().map(|a| a.answer).collect::<Vec<_>>(),
                        [Some(true), Some(false)]
                    );
                    assert_eq!(branch.delayed.next_clicks, 0);
                    select(&mut branch, |a| a.answer == answer);
                }
                assert_eq!(branch.delayed.next_clicks, i8::from(answer != Some(true)));
                assert_eq!(branch.clicks[1], u8::from(answer == Some(false)));
                if crew {
                    assert_eq!(branch.phase, Phase::EncounterIce);
                    pass(&mut branch);
                    pass(&mut branch);
                }
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!(branch.run.as_ref().unwrap().passed_ice, 0);
            }
        }
    }

    #[test]
    fn crew_hostile_damage_restores_priority_only_after_all_receipts() {
        let mut g = equipped("whitespace", &["arruaceiras_crew"]);
        let mut asset = g.servers.sites[0].ice[0].clone();
        asset.id = id("hostile_architecture").unwrap();
        asset.instance = 2;
        g.servers.sites[1].root.push(asset);
        g.deal.runner.hand = vec![id("steelskin_scarring").unwrap()];
        let mut g = begin(g);
        let mut lethal = g.clone();
        select(&mut lethal, |a| a.ability_mode == Some("trash"));
        assert_eq!(
            (lethal.phase, lethal.winner),
            (Phase::Finished, Some(Side::Corp))
        );
        assert_eq!(
            crate::tensor::run_phase(&lethal, lethal.run.as_ref().unwrap()),
            "encounter-ice"
        );
        assert!(lethal.samples.unwrap().is_empty());

        g.deal.runner.hand.push(id("strike_fund").unwrap());
        let pool = g.credits[1];
        select(&mut g, |a| a.ability_mode == Some("trash"));
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(g.credits[1], pool - 2);
        assert_eq!(g.discard[0], [id("whitespace").unwrap()]);
        assert_eq!(g.discard[1][0], id("arruaceiras_crew").unwrap());
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for first in order {
            assert_eq!(first.trigger, Some("trash"));
            let mut b = g.clone();
            b.apply(first).unwrap();
            select(&mut b, |a| a.answer == Some(true));
            assert_eq!(b.phase, Phase::Damage);
            assert_eq!(
                crate::tensor::run_phase(&b, b.run.as_ref().unwrap()),
                "encounter-ice"
            );
            select(&mut b, |a| a.answer == Some(true));
            assert!(b.damage.is_none());
            assert_eq!((b.credits[1], b.deal.runner.hand.len()), (pool, 2));
            for side in [Side::Runner, Side::Corp] {
                assert_eq!((b.phase, b.side), (Phase::EncounterIce, side));
                assert_eq!(
                    crate::tensor::run_phase(&b, b.run.as_ref().unwrap()),
                    "movement"
                );
                pass(&mut b);
            }
            assert_eq!(b.phase, Phase::Movement);
            assert_eq!(b.run.as_ref().unwrap().passed_ice, 0);
        }
    }

    #[test]
    fn s_dobrado_counts_encounters_only_and_charges_for_the_second() {
        let mut g = before_run("funhouse", &[]);
        let server = &mut g.servers.sites[0];
        let mut second = server.ice[0].clone();
        second.instance = 2;
        server.ice.push(second);
        g.resolving = Some(id("s_dobrado").unwrap());
        g.points[0] = 4;
        crate::run::initiate(
            &mut g,
            Action {
                server: Some("hq"),
                ..Default::default()
            },
        )
        .unwrap();
        g.run.as_mut().unwrap().passed_ice = 1;
        for _ in 0..4 {
            pass(&mut g);
        }
        assert_eq!((g.phase, g.clicks[1]), (Phase::Movement, 4));
        for _ in 0..8 {
            if g.phase == Phase::EncounterChoice {
                break;
            }
            pass(&mut g);
        }
        assert_eq!(focus(&g)["id"], "s_dobrado");
        let mut decline = g.clone();
        decline.apply(menu(&g)[1]).unwrap();
        assert_eq!(focus(&decline)["id"], "funhouse");
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.clicks[1]), (Phase::Movement, 3));
    }

    #[test]
    fn sandstone_loses_strength_on_entry_and_retains_a_depleted_counter_after_purge() {
        let mut g = encounter("sandstone", &[]);
        assert_eq!(strength(current(&g)), 5);
        assert_eq!(focus(&g)["counters"]["virus"], 1);
        fire(&mut g);
        assert!(g.run.is_none());
        crate::rig::purge(&mut g).unwrap();
        let rows = g.servers.projection(&g, Some(Side::Runner));
        assert_eq!(rows[0]["ice"][0]["strength"], 6);
        assert_eq!(rows[0]["ice"][0]["counters"]["virus"], 0);
    }

    #[test]
    fn gamenet_counts_mestnichestvo_losses_separately_and_only_from_the_pool() {
        for (pool, expected) in [(0, 0), (1, 1), (3, 1), (4, 2), (11, 2)] {
            let mut g = before_run("mestnichestvo", &[]);
            g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
            g.servers.sites[0].ice[0].advancement = 1;
            g.bad_pub = 2;
            g.credits = [9, pool];
            let mut g = begin(g);
            let spend = menu(&g)
                .into_iter()
                .find(|a| a.answer == Some(true))
                .unwrap();
            g.apply(spend).unwrap();
            assert_eq!(g.credits, [9 + i16::from(pool > 0), (pool - 3).max(0)]);
            assert_eq!(g.run.as_ref().unwrap().credits, 2);
            fire(&mut g);
            assert!(g.run.is_none());
            assert_eq!(g.credits, [9 + expected, (pool - 6).max(0)]);
        }
    }

    #[test]
    fn gamenet_counts_a_split_ice_toll_only_at_debit() {
        let mut g = before_run("event_horizon", &[]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.bad_pub = 2;
        g.credits = [9, 10];
        let mut g = begin(g);
        fire(&mut g);
        let pay = menu(&g)
            .into_iter()
            .find(|a| a.mode == Some("pay"))
            .unwrap();
        g.apply(pay).unwrap();
        assert_eq!(g.credits, [9, 10]);
        let split = menu(&g)
            .into_iter()
            .find(|a| a.contribution == Some(1))
            .unwrap();
        g.apply(split).unwrap();
        assert_eq!(g.credits, [10, 8]);
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
    }

    #[test]
    fn gamenet_collects_on_positive_runner_trace_bids_only() {
        let mut g = encounter("winchester", &[]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        g.credits = [2, 10];
        fire(&mut g);
        for (bid, balance) in [(0, 1), (2, 1), (3, 1)] {
            g.apply(menu(&g)[1]).unwrap();
            assert_eq!(g.side, Side::Runner);
            g.apply(menu(&g)[bid]).unwrap();
            assert_eq!(g.credits[0], balance);
        }
        assert_eq!(g.credits[1], 5);
    }

    #[test]
    fn tyr_pays_after_the_complete_trash_including_memory_review() {
        for full in [false, true] {
            let mut g = equipped("tyr", &["dzmz_optimizer", "cleaver"]);
            if full {
                for name in ["cleaver", "cleaver", "buzzsaw", "buzzsaw"] {
                    crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
                }
                assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
            }
            let mut g = begin(g);
            current_mut(&mut g).broken = 1;
            let before = g.credits[0];
            fire(&mut g);
            select(&mut g, |a| a.rig == Some(0));
            if full {
                assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
                assert_eq!(g.credits[0], before);
                select(&mut g, |a| a.rig == Some(4));
                assert_eq!(g.rig.memory(), g.rig.max_memory());
            }
            assert_eq!(g.credits[0], before + 3);
            assert!(g.run.is_none());
        }
    }

    #[cfg(feature = "catalog-probe")]
    #[test]
    fn borrowed_return_uses_the_source_face_and_preserves_the_callers_cursor() {
        use crate::tensor::focus::Source;
        let mut g = equipped("mycoweb", &["hermes", "cleaver"]);
        // Use the primary equivalent of Sandman's return instruction so the
        // fixture does not install a process-wide supplemental catalogue.
        for (server, name) in [(1, "f2p"), (2, "whitespace")] {
            let mut ice = g.servers.sites[0].ice[0].clone();
            ice.instance = server as u32 + 1;
            ice.id = id(name).unwrap();
            g.servers.sites[server].ice.push(ice);
        }
        g.servers.installed_count = 3;
        let mut g = begin(g);
        fire(&mut g);
        let site = ("rd", true, 0);
        select(&mut g, |a| a.site == Some(site));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(current(&g).fired, 0b0111);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus_source(&g), Some(Source::Site(site)));
        assert_eq!(focus(&g)["id"], "f2p");
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        assert!(choices.iter().enumerate().all(|(i, a)| {
            a.rig == Some(i) && a.id == Some(g.rig.pieces[i].id) && a.purpose.is_none()
        }));
        for a in choices {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            assert_eq!(branch.deal.runner.hand, [a.id.unwrap()]);
            assert!(branch.discard[1].is_empty());
            assert_eq!(current(&branch).fired, 0b1111);
            assert_eq!(focus(&branch)["id"], "mycoweb");
            assert_eq!(menu(&branch)[0].id, id("whitespace").ok());
        }
    }

    #[test]
    fn losing_a_console_holds_subroutines_until_the_runner_frees_memory() {
        for name in ["anvil", "f2p", "winchester"] {
            let mut g = equipped(name, &["hermes", "cleaver"]);
            for program in ["cleaver", "cleaver", "buzzsaw", "buzzsaw"] {
                let mut piece = g.rig.pieces[1].clone();
                piece.id = id(program).unwrap();
                g.rig.pieces.push(piece);
            }
            assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
            let mut g = begin(g);
            crate::breakers::boost(&mut g, 1, 2);
            if name == "winchester" {
                g.credits = [0, 10];
            }
            fire(&mut g);
            if name == "winchester" {
                // Evade the program trace, then lose the hardware trace.
                for bid in [0, 4, 0, 0] {
                    select(&mut g, |a| a.contribution == Some(bid));
                }
            }
            select(&mut g, |a| a.rig == Some(0));
            assert_eq!(
                (g.phase, g.side, g.tags),
                (Phase::RigChoice, Side::Runner, 0)
            );
            assert_eq!(crate::rig::choice_phase(&g), "encounter-ice");
            assert_eq!(crate::rig::focus_id(&g), None);
            assert_eq!(current(&g).boosts[0], 2);
            let options = menu(&g);
            assert_eq!(options.len(), 5);
            assert!(options.iter().enumerate().all(|(i, a)| {
                a.kind == "select" && a.purpose == Some("trash") && a.rig == Some(i)
            }));
            g.apply(options[4]).unwrap();
            assert_eq!((g.rig.memory(), g.rig.max_memory()), (4, 4));
            if name == "winchester" {
                assert_eq!((g.side, g.phase), (Side::Corp, Phase::EncounterChoice));
                select(&mut g, |a| a.contribution == Some(0));
                select(&mut g, |a| a.contribution == Some(3));
            }
            assert_eq!(
                (g.phase, g.tags),
                (Phase::Movement, u8::from(name == "f2p"))
            );
            assert_eq!(g.discard[1].last().copied(), id("buzzsaw").ok());
            assert_eq!(
                g.deal.runner.hand.contains(&id("hermes").unwrap()),
                name == "f2p"
            );
        }
    }

    #[test]
    fn f2p_returns_marrow_and_fires_the_tag_before_discard_checks_negative_hand_size() {
        let mut g = equipped("f2p", &["hermes"]);
        g.rig.pieces[0].id = id("marrow").unwrap();
        g.core = 6;
        assert_eq!(g.hand_size(Side::Runner), 2);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!((g.phase, g.tags, g.winner), (Phase::Movement, 1, None));
        assert_eq!(g.hand_size(Side::Runner), -1);
        assert_eq!(g.deal.runner.hand, [id("marrow").unwrap()]);
    }

    #[test]
    fn lethe_keeps_its_fired_rows_when_hush_returns_or_leaves_to_free_memory() {
        let mut g = equipped("lethe", &["hermes"]);
        let hush = id("hush").unwrap();
        crate::rig::place(&mut g, hush, 0, Some(("hq", true, 0))).unwrap();
        for program in ["cleaver", "cleaver", "buzzsaw", "buzzsaw"] {
            crate::rig::place(&mut g, id(program).unwrap(), 0, None).unwrap();
        }
        assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
        let mut g = begin(g);
        assert_eq!(current(&g).printed_limit, Some(2));
        fire(&mut g);
        assert_eq!(current(&g).fired, 3);

        // Returning the console forces a separate Runner memory decision.
        let mut memory = g.clone();
        select(&mut memory, |a| a.rig == Some(0));
        assert_eq!(
            (memory.phase, memory.side),
            (Phase::RigChoice, Side::Runner)
        );
        select(&mut memory, |a| a.rig == Some(0));
        assert_eq!(memory.discard[1], [hush]);
        assert_eq!(memory.deal.runner.hand, [id("hermes").unwrap()]);

        select(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.deal.runner.hand, [hush]);
        assert!(g.discard[1].is_empty());
        for game in [&g, &memory] {
            assert_eq!((game.phase, game.tags), (Phase::Movement, 0));
            assert_eq!(
                (current(game).printed_limit, current(game).fired),
                (None, 3)
            );
        }
    }

    #[test]
    fn f2p_returns_an_ice_program_without_converting_its_counters_to_strength() {
        for (program, server, bonus) in [
            ("botulus", "hq", 0),
            ("botulus", "archives", 0),
            ("monkeywrench", "hq", -2),
            ("hush", "hq", 0),
        ] {
            let mut g = before_run("f2p", &[program]);
            if server == "archives" {
                let mut other = g.servers.sites[0].ice[0].clone();
                other.instance = 2;
                g.servers.sites[2].ice.push(other);
            }
            select(&mut g, |a| a.kind == "play");
            select(&mut g, |a| a.site == Some((server, true, 0)));
            if g.phase == Phase::Program {
                select(&mut g, |a| a.kind == "choice");
            }
            pass(&mut g);
            pass(&mut g);
            let mut g = begin(g);
            assert_eq!(current(&g).bonus, bonus);
            if program == "hush" {
                assert!(menu(&g).iter().all(|a| a.kind != "runner-ability"));
            }
            fire(&mut g);
            select(&mut g, |a| a.rig == Some(0));
            assert_eq!((g.phase, g.tags), (Phase::Movement, 1));
            assert_eq!(current(&g).bonus, 0);
            assert_eq!(g.deal.runner.hand, [id(program).unwrap()]);
            assert!(g.rig.pieces.is_empty() && g.discard[1].is_empty());
        }
    }

    #[test]
    fn f2p_untagged_break_pays_one_corp_demand_per_activation() {
        let mut g = encounter("f2p", &[]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        let balance = g.credits[0];
        g.tags = 1;
        assert!(menu(&g).iter().all(|a| a.kind != "runner-ability"));
        g.tags = 0;
        for i in 0..2 {
            let action = menu(&g)
                .into_iter()
                .find(|a| a.kind == "runner-ability")
                .unwrap();
            assert_eq!(action.credit_cost, Some(2));
            g.apply(action).unwrap();
            if i == 0 {
                assert_eq!(g.phase, Phase::Break);
                g.apply(menu(&g)[0]).unwrap();
            }
        }
        assert_eq!(g.credits, [balance + 2, 6]);
        fire(&mut g);
        assert_eq!((g.tags, g.phase), (0, Phase::Movement));
    }

    #[test]
    fn ezam_reorders_the_top_then_boosts_only_existing_pieces_for_this_run() {
        let mut g = encounter("ezam", &[]);
        let mut old = g.servers.sites[0].ice[0].clone();
        old.instance = 2;
        old.rezzed = false;
        g.servers.sites[1].ice.push(old.clone());
        let top = id("tithe").unwrap();
        g.deal.corp.deck = vec![top, id("hedge_fund").unwrap()];
        fire(&mut g);
        assert_eq!(focus(&g), json!({"id":"tithe"}));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.deal.corp.deck.last(), Some(&top));
        assert_eq!(strength(current(&g)), 4);
        old.instance = 3;
        g.servers.sites[1].ice.push(old);
        let rows = g.servers.projection(&g, Some(Side::Corp));
        assert_eq!(rows[1]["ice"][0]["strength"], 4);
        assert_eq!(rows[1]["ice"][1]["strength"], 3);
        assert_eq!(
            g.servers.projection(&g, Some(Side::Runner))[1]["ice"][0],
            json!({"id":null})
        );
        crate::run::finish(&mut g);
        assert_eq!(g.servers.projection(&g, None)[1]["ice"][0]["strength"], 3);
    }

    #[test]
    fn trace_funding_commits_both_bids_before_the_grid_and_never_replays_them() {
        let mut g = with_grid("winchester", &["sure_gamble"; 4]);
        g.identities[0] = id("gamenet_where_dreams_are_real").unwrap();
        crate::rig::place(&mut g, id("cleaver").unwrap(), 0, None).unwrap();
        g.bad_pub = 1;
        let mut g = begin(g);
        g.credits = [3, 5];
        fire(&mut g);
        select(&mut g, |a| a.contribution == Some(2));
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [1, 5]);
        let mut pool = g.clone();
        select(&mut pool, |a| a.contribution == Some(0));
        assert_eq!(pool.credits, [2, 4]);
        assert_eq!(menu(&pool)[0].rig, Some(0));

        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits, [2, 5]);
        assert_eq!(g.run.as_ref().unwrap().credits, 0);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus(&g)["id"], "shackleton_grid");
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let mut lethal = g.clone();
        lethal.deal.runner.hand.pop();
        select(&mut lethal, |a| a.answer == Some(true));
        assert_eq!(lethal.reason, Some("flatline"));
        assert_eq!(lethal.rig.pieces.len(), 1);
        for accept in [true, false] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.answer == Some(accept));
            assert_eq!(branch.deal.runner.hand.len(), if accept { 0 } else { 4 });
            assert_eq!(branch.credits, [2, 5]);
            assert_eq!(focus(&branch)["id"], "winchester");
            select(&mut branch, |a| a.rig == Some(0));
            assert_eq!(branch.discard[1].last(), Some(&id("cleaver").unwrap()));
            assert!(matches!(
                current(&branch).pending,
                Pending::Trace(_, trace::Bid::Corp(1, _))
            ));
        }
    }

    #[test]
    fn trace_funds_only_the_bid_and_a_flip_switch_leaves_the_corp_bid_intact() {
        let mut g = begin(equipped("winchester", &["flip_switch"]));
        g.credits[0] = 2;
        g.credits[1] = 1;
        g.run.as_mut().unwrap().credits = 2;
        g.run.as_mut().unwrap().publicity = 2;
        fire(&mut g);
        assert_eq!(g.side, Side::Runner);
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.discard[1], [id("flip_switch").unwrap()]);
        assert_eq!(g.side, Side::Corp);
        select(&mut g, |a| a.contribution == Some(2));
        assert_eq!(menu(&g).len(), 4);
        select(&mut g, |a| a.contribution == Some(2));
        assert_eq!(g.credits[1], 1);
        assert_eq!(menu(&g).len(), 2);
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.run.as_ref().unwrap().credits, 1);
        assert_eq!(g.credits, [0, 0]);
        assert_eq!(g.side, Side::Corp);
    }

    #[test]
    fn chisel_loses_the_other_copy_and_finishes_hostile_damage_before_movement() {
        let mut g = before_run("whitespace", &["chisel", "chisel"]);
        for _ in 0..2 {
            select(&mut g, |a| a.kind == "play");
            select(&mut g, |a| a.site == Some(("hq", true, 0)));
            if g.phase == Phase::Program {
                select(&mut g, |a| a.kind == "choice");
            }
            pass(&mut g);
            pass(&mut g);
        }
        let mut asset = g.servers.sites[0].ice[0].clone();
        asset.id = id("hostile_architecture").unwrap();
        asset.instance = 2;
        g.servers.sites[1].root.push(asset);
        g.deal.runner.hand = vec![
            id("steelskin_scarring").unwrap(),
            id("sure_gamble").unwrap(),
        ];
        let g = begin(g);
        let choices = menu(&g);
        assert_eq!(choices.len(), 2);
        for choice in choices {
            assert_eq!(choice.trigger, Some("encounter"));
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert!(branch.servers.sites[0].ice.is_empty());
            assert!(branch.rig.pieces.is_empty());
            assert_eq!(branch.discard[0], [id("whitespace").unwrap()]);
            assert_eq!(branch.phase, Phase::Damage);
            assert_eq!(branch.damage.as_ref().unwrap().run_phase(), "encounter-ice");
            for answer in [true, false] {
                let mut finish = branch.clone();
                select(&mut finish, |a| a.answer == Some(answer));
                assert_eq!(finish.deal.runner.hand.len(), if answer { 2 } else { 0 });
                assert_eq!((finish.phase, finish.side), (Phase::Movement, Side::Runner));
            }
        }
    }

    #[test]
    fn simulchip_restores_strength_before_offering_the_trashed_program() {
        let mut g = before_run("palisade", &["simulchip", "chisel"]);
        select(&mut g, |a| a.kind == "play" && a.hand == Some(0));
        pass(&mut g);
        pass(&mut g);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        if g.phase == Phase::Program {
            select(&mut g, |a| a.kind == "choice");
        }
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        assert_eq!(g.rig.pieces[1].virus, Some(1));
        let reduced = strength(current(&g));
        select(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        select(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(1));
        assert_eq!(strength(current(&g)), reduced + 1);
        assert!(menu(&g).iter().any(|a| a.id == id("chisel").ok()));
    }

    #[test]
    fn ansel_regains_strength_when_it_trashes_its_own_chisel() {
        let mut g = before_run("ansel_2_0", &["chisel"]);
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        if g.phase == Phase::Program {
            select(&mut g, |a| a.kind == "choice");
        }
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        assert_eq!(g.rig.pieces[0].virus, Some(1));
        let original = strength(current(&g));
        crate::servers::roots::corp_trash(&mut g, 0).unwrap();
        assert_eq!(strength(current(&g)), original + 1);
    }

    #[test]
    fn gachapon_hush_keeps_the_encounter_rows_until_priority_returns() {
        let mut g = equipped("envelopment", &["gachapon", "cleaver"]);
        let site = ("hq", true, 0);
        g.servers.get_mut(site).unwrap().power = 4;
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 6];
        g.deal.runner.deck[0] = id("hush").unwrap();
        let mut g = begin(g);
        select(&mut g, |a| {
            a.kind == "ability" && a.id == id("gachapon").ok()
        });
        select(&mut g, |a| a.id == id("hush").ok());
        select(&mut g, |a| a.site == Some(site));
        select(&mut g, |a| a.mode == Some("decline"));

        // The install has resolved but the paid ability still has three choices.
        assert!(crate::rig::hosts::suppressed(&g, site));
        for _ in 0..3 {
            for viewer in [Side::Runner, Side::Corp] {
                let mut servers = g.servers.projection(&g, Some(viewer));
                projection(&g, &mut servers);
                assert_eq!(servers[0]["ice"][0]["subs"], json!(vec![[0, 0]; 5]));
            }
            select(&mut g, |a| a.other.is_some());
        }
        assert_eq!((g.phase, current(&g).count), (Phase::EncounterIce, 1));
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert!(g.servers.get(site).is_none());
    }

    #[test]
    fn winchester_restores_its_hq_trace_only_after_the_last_hush_leaves() {
        for copies in [1, 2] {
            let mut g = before_run("winchester", &["hush", "hush"][..copies]);
            for _ in 0..copies {
                select(&mut g, |a| a.kind == "play");
                select(&mut g, |a| a.site == Some(("hq", true, 0)));
                if g.phase == Phase::Program {
                    select(&mut g, |a| a.kind == "choice");
                }
                pass(&mut g);
                pass(&mut g);
            }
            let mut g = begin(g);
            assert_eq!(current(&g).count, 2);
            fire(&mut g);
            for _ in 0..2 {
                select(&mut g, |a| a.contribution == Some(0));
            }
            select(&mut g, |a| a.purpose == Some("trash") && a.rig == Some(0));
            let rows = if copies == 1 { 3 } else { 2 };
            assert_eq!((current(&g).count, current(&g).fired), (rows, 0b11));
            for _ in 0..2 * (rows - 1) {
                select(&mut g, |a| a.contribution == Some(0));
            }
            assert_eq!(g.run.is_none(), copies == 1);
        }
    }

    #[test]
    fn winchester_hq_trace_bids_include_zero_and_ties_evade_the_last_arrow() {
        for bid in [2, 3] {
            let mut g = encounter("winchester", &[]);
            assert_eq!(current(&g).count, 3);
            g.credits = [0, 10];
            fire(&mut g);
            for amount in [4, 3, bid] {
                assert_eq!(g.side, Side::Corp);
                let choices = menu(&g);
                assert_eq!(choices.len(), 1);
                assert_eq!(choices[0].contribution, Some(0));
                g.apply(choices[0]).unwrap();
                assert_eq!(g.side, Side::Runner);
                g.apply(menu(&g)[amount]).unwrap();
            }
            assert_eq!(g.run.is_some(), bid == 3);
            assert_eq!(g.credits[1], 3 - bid as i16);
        }
    }

    #[test]
    fn sleipnir_recycles_a_specific_hidden_copy_and_samples_the_new_deck() {
        let mut g = encounter("sleipnir", &[]);
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge];
        g.deal.corp.deck = vec![id("palisade").unwrap(), id("whitespace").unwrap()];
        g.archive(hedge, false);
        fire(&mut g);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.deal.corp.hand, [hedge]);
        let target = menu(&g)
            .into_iter()
            .find(|a| a.archives == Some(0))
            .unwrap();
        g.apply(target).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.deal.corp.hand, [hedge]);
        assert!(g.discard[0].is_empty() && g.archives_public.is_empty());
        assert!(g.deal.corp.deck.contains(&hedge));
        assert_eq!(g.samples.unwrap(), [3, 2]);
    }

    #[test]
    fn scatter_field_installs_in_an_empty_row_without_spending_a_click() {
        let mut g = encounter("scatter_field", &[]);
        g.deal.corp.hand = vec![id("palisade").unwrap(), id("offworld_office").unwrap()];
        g.clicks[0] = 0;
        fire(&mut g);
        assert_eq!(strength(current(&g)), 4);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(focus(&g), json!({"id":"offworld_office","advancement":4}));
        let destination = menu(&g)
            .into_iter()
            .find(|a| a.server == Some("new"))
            .unwrap();
        g.apply(destination).unwrap();
        assert!(g.run.is_none());
        assert_eq!(
            g.servers.sites[3].root[0].id,
            id("offworld_office").unwrap()
        );
        assert_eq!(g.clicks[0], 0);
    }

    fn select(g: &mut Game, find: impl Fn(&Action) -> bool) {
        let choices = menu(g);
        let a = choices.iter().find(|a| find(a)).unwrap();
        g.apply(*a).unwrap();
    }

    #[test]
    fn ganked_knowledge_seeker_orders_the_same_copies_but_only_ends_its_own_encounter() {
        use crate::tensor::focus::Source;
        let hedge = id("hedge_fund").unwrap();
        let spin = id("spin_doctor").unwrap();
        let nico = id("nico_campaign").unwrap();
        let ice = id("palisade").unwrap();
        for copied in [false, true] {
            let mut g = ganked_seeker(
                copied,
                &[hedge, id("ganked").unwrap(), spin, hedge, nico, ice],
            );
            let source = (if copied { "hq" } else { "rd" }, true, 0);
            if copied {
                select(&mut g, |a| a.contribution == Some(1));
            }
            for (pick, positions) in [(3, &[1, 3, 4, 2][..]), (4, &[1, 4, 2]), (1, &[1, 2])] {
                assert_eq!(current(&g).site, ("rd", true, 0));
                assert_eq!(focus_source(&g), Some(Source::Site(source)));
                assert_eq!(focus(&g)["id"], "knowledge_seeker");
                assert_eq!(g.side, Side::Corp);
                let choices = menu(&g);
                assert_eq!(choices.len(), positions.len());
                for (a, &pos) in choices.iter().zip(positions) {
                    assert_eq!(a.purpose, Some("order"));
                    assert_eq!(a.deck_position, Some(pos));
                    assert_eq!(a.id, Some(g.deal.corp.deck[pos - 1]));
                }
                select(&mut g, |a| a.deck_position == Some(pick));
            }
            assert_eq!(g.deal.corp.deck, [hedge, nico, hedge, spin, ice]);
            let seeker = g.servers.get(source).unwrap();
            if copied {
                assert!(seeker.rezzed);
                assert_eq!(seeker.extra.virus, Some(2));
                let r = g.run.as_ref().unwrap();
                assert_eq!((r.index, r.total, r.focused(&g)), (3, 3, Some(hedge)));
                select(&mut g, |a| a.access == Some("leave"));
            } else {
                assert!(!seeker.rezzed);
                assert_eq!(seeker.extra.virus, Some(0));
            }
            assert!(g.run.is_none());
        }
    }

    fn ganked_seeker(copied: bool, deck: &[CardId]) -> Game {
        let mut g = before_run("knowledge_seeker", &[]);
        g.servers.sites[0].ice[0].extra.virus = Some(2);
        if copied {
            let mut web = g.servers.sites[0].ice[0].clone();
            web.instance = 2;
            web.id = id("mycoweb").unwrap();
            web.extra.virus = None;
            g.servers.sites[1].ice.push(web);
        } else {
            g.servers.sites[1].ice = std::mem::take(&mut g.servers.sites[0].ice);
        }
        g.deal.corp.deck = deck.to_vec();
        let r = g.run.get_or_insert_default();
        r.server = "rd";
        r.central = 3;
        crate::run::begin_access(&mut g).unwrap();
        if deck[0] != id("ganked").unwrap() {
            select(&mut g, |a| a.access == Some("leave"));
        }
        select(&mut g, |a| a.site == Some(("rd", true, 0)));
        fire(&mut g);
        if copied {
            select(&mut g, |a| a.site == Some(("hq", true, 0)));
        }
        g
    }

    #[test]
    fn mycoweb_fires_only_the_selected_seeker_row_on_the_source_ice() {
        let ganked = id("ganked").unwrap();
        let ice = id("palisade").unwrap();
        let mut g = ganked_seeker(true, &[ganked, ice]);
        let mut end = g.clone();
        select(&mut end, |a| a.contribution == Some(2));
        assert!(end.run.is_none());
        assert_eq!(end.servers.sites[0].ice[0].extra.virus, Some(2));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.servers.sites[1].ice[0].extra.virus, None);
        let source = &g.servers.sites[0].ice[0];
        assert_eq!(source.extra.virus, Some(3));
        assert!(source.rezzed);
        assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(ice));
    }

    #[test]
    fn forced_seeker_order_refreshes_a_single_visited_card_without_a_prompt() {
        let ganked = id("ganked").unwrap();
        let hedge = id("hedge_fund").unwrap();
        let mut empty = ganked_seeker(true, &[ganked]);
        select(&mut empty, |a| a.contribution == Some(1));
        assert!(empty.run.is_none());
        let mut g = ganked_seeker(true, &[hedge, ganked]);
        select(&mut g, |a| a.contribution == Some(1));
        let r = g.run.as_ref().unwrap();
        assert_eq!(g.phase, Phase::Access);
        assert_eq!((r.index, r.total, r.focused(&g)), (3, 3, Some(hedge)));
    }

    #[test]
    fn knowledge_seeker_tracks_duplicate_positions_then_purges_at_encounter_end() {
        let mut g = encounter("knowledge_seeker", &[]);
        let site = current(&g).site;
        g.servers.get_mut(site).unwrap().extra.virus = Some(2);
        let a = id("hedge_fund").unwrap();
        let b = id("spin_doctor").unwrap();
        let c = id("nico_campaign").unwrap();
        g.deal.corp.deck = vec![a, b, a, c, b];
        pass(&mut g);
        pass(&mut g);
        select(&mut g, |m| m.deck_position == Some(3));
        assert!(!menu(&g).iter().any(|m| m.deck_position == Some(3)));
        assert_eq!(g.servers.get(site).unwrap().extra.virus, Some(3));
        select(&mut g, |m| m.deck_position == Some(4));
        select(&mut g, |m| m.deck_position == Some(1));
        assert_eq!(g.deal.corp.deck, [a, c, a, b, b]);
        assert!(g.run.is_none());
        let ice = g.servers.get(site).unwrap();
        assert!(!ice.rezzed && ice.seen);
        assert_eq!(ice.extra.virus, Some(0));
    }

    #[test]
    fn encounter_end_derez_keeps_fired_rows_private_through_the_run_end_choice() {
        let mut g = encounter("knowledge_seeker", &[]);
        let site = current(&g).site;
        g.servers.get_mut(site).unwrap().extra.virus = Some(2);
        g.deal.corp.deck.truncate(1);
        g.resolving = Some(id("window_of_opportunity").unwrap());
        g.run.as_mut().unwrap().window_target = Some(current(&g).instance);
        fire(&mut g);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::RigChoice));
        assert!(g.run.as_ref().unwrap().ended);
        assert!(!g.servers.get(site).unwrap().rezzed);
        let face = |viewer| {
            let mut servers = g.servers.projection(&g, Some(viewer));
            projection(&g, &mut servers);
            servers[0]["ice"][0].take()
        };
        assert_eq!(face(Side::Corp)["subs"], json!([[0, 1], [0, 1], [0, 1]]));
        let hidden = face(Side::Runner);
        assert_eq!(hidden["seenId"], "knowledge_seeker");
        assert!(hidden.get("subs").is_none());

        let mut replacement = g.clone();
        let ice = replacement.servers.get_mut(site).unwrap();
        ice.instance += 1;
        ice.rezzed = true;
        assert!(displayed(&replacement).is_none());

        select(&mut g, |a| a.answer == Some(true));
        assert!(g.run.is_none() && displayed(&g).is_none());
    }

    #[test]
    fn nested_purge_order_keeps_encounter_timing_until_the_last_listener() {
        let mut g = before_run("knowledge_seeker", &[]);
        let mut host = g.servers.sites[0].ice[0].clone();
        host.id = id("palisade").unwrap();
        host.instance = 2;
        g.servers.sites[1].ice.push(host);
        let program = id("physarum_entangler").unwrap();
        for _ in 0..2 {
            crate::rig::place(&mut g, program, 0, Some(("rd", true, 0))).unwrap();
        }
        let mut g = begin(g);
        let site = current(&g).site;
        g.servers.get_mut(site).unwrap().extra.virus = Some(2);
        g.deal.corp.deck = vec![id("hedge_fund").unwrap(); 4];
        fire(&mut g);
        for i in 1..=3 {
            select(&mut g, |a| a.deck_position == Some(i));
        }
        assert_eq!((g.phase, g.side), (Phase::Trigger, Side::Runner));
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let ice = g.servers.get(site).unwrap();
        assert!(ice.rezzed);
        assert_eq!(ice.extra.virus, Some(0));
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        for choice in order {
            assert_eq!(choice.trigger, Some("purge"));
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.discard[1], [program; 2]);
            assert!(!branch.servers.get(site).unwrap().rezzed);
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn drafter_waits_for_shelter_then_the_grid_before_passing_ice() {
        let mut g = begin(equipped("drafter", &["lago_paranoa_shelter"]));
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("tranquility_home_grid").unwrap();
        grid.instance = 2;
        g.servers.installed_count = 2;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            ice: vec![],
            root: vec![grid],
        });
        g.deal.runner.deck = vec![id("sure_gamble").unwrap(); 3];
        g.deal.corp.hand = vec![id("regolith_mining_license").unwrap()];
        g.archive(id("hedge_fund").unwrap(), false);
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("decline"));
        select(&mut g, |a| a.hand == Some(0));
        select(&mut g, |a| a.server == Some("remote1"));
        select(&mut g, |a| a.mode == Some("decline"));
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        for mill in [false, true] {
            let mut b = g.clone();
            select(&mut b, |a| a.answer == Some(mill));
            assert_eq!((b.phase, b.side), (Phase::RootChoice, Side::Corp));
            assert_eq!(b.deal.runner.deck.len(), if mill { 1 } else { 3 });
            assert_eq!(b.run.as_ref().unwrap().passed_ice, 0);
            let cash = b.credits[0];
            select(&mut b, |a| a.first_option == Some(true));
            assert_eq!(b.credits[0], cash + 2);
            assert_eq!(b.phase, Phase::Movement);
            assert!(!crate::reactions::current(&b, "install"));
        }
    }

    #[test]
    fn drafter_keeps_archives_private_and_defers_all_replacements_until_paid() {
        let mut g = encounter("drafter", &[]);
        let incoming = id("scatter_field").unwrap();
        let first = id("reverb").unwrap();
        let second = id("palisade").unwrap();
        g.deal.corp.hand.clear();
        g.archive(incoming, false);
        g.credits[0] = 0;
        let mut old = g.servers.sites[0].ice[0].clone();
        old.id = first;
        old.rezzed = false;
        g.servers.sites[1].ice.push(old.clone());
        old.id = second;
        old.rezzed = true;
        g.servers.sites[1].ice.push(old);
        fire(&mut g);
        select(&mut g, |a| a.mode == Some("decline"));
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| {
            a.server == Some("rd") && a.credit_cost == Some(0)
        });
        assert_eq!((g.phase, g.side), (Phase::Replace, Side::Corp));
        assert_eq!(
            g.servers.replacement_focus(&g),
            json!({"id":"scatter_field","facedown":true})
        );
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let mut keep = g.clone();
        select(&mut keep, |a| a.mode == Some("decline"));
        assert_eq!(keep.servers.sites[1].ice.len(), 3);
        assert_eq!(keep.credits[0], 0);
        select(&mut g, |a| a.id == Some(second));
        assert_eq!(g.discard[0], [incoming]);
        assert_eq!(g.servers.sites[1].ice.len(), 2);
        select(&mut g, |a| a.id == Some(first));
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
        assert_eq!(g.discard[0], [second, first]);
        assert_eq!(g.archives_public, [true, false]);
        assert_eq!(current(&g).site, ("hq", true, 0));
        assert_eq!(g.run.as_ref().unwrap().position, 1);
        assert_eq!(g.servers.sites[1].ice.len(), 1);
        assert_eq!(g.servers.sites[1].ice[0].id, incoming);
        assert_eq!(
            g.servers.projection(&g, Some(Side::Runner))[1]["ice"][0]["id"],
            Value::Null
        );
    }

    #[test]
    fn scatter_field_only_ends_the_run_if_its_last_subroutine_can_still_fire() {
        let mut g = encounter("scatter_field", &[]);
        g.deal.corp.hand = vec![id("palisade").unwrap()];
        g.credits[0] = 1;
        fire(&mut g);
        select(&mut g, |a| a.hand == Some(0));
        select(&mut g, |a| a.server == Some("hq"));
        let mut keep = g.clone();
        select(&mut keep, |a| a.mode == Some("decline"));
        assert!(keep.run.is_none());
        assert_eq!(keep.credits[0], 0);
        select(&mut g, |a| a.kind == "select");
        let r = g.run.as_ref().unwrap();
        assert_eq!((g.phase, r.position, r.passed_ice), (Phase::Movement, 1, 0));
        assert!(r.encounter.is_none());
        assert_eq!(g.credits[0], 1);
        assert_eq!(g.servers.sites[0].ice[0].id, id("palisade").unwrap());
        for _ in 0..3 {
            pass(&mut g);
        }
        assert_eq!(g.phase, Phase::ApproachServer);
    }

    #[test]
    fn archive_install_keeps_the_encounter_open_until_the_reveal_finishes() {
        let mut g = encounter("ansel_2_0", &[]);
        g.archive(id("stoke_the_embers").unwrap(), true);
        current_mut(&mut g).broken = 3;
        fire(&mut g);
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        let mut declined = g.clone();
        select(&mut declined, |a| a.answer == Some(false));
        assert!(declined.run.is_none());
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "encounter-ice"
        );
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert!(g.run.is_none());
        assert_eq!(g.servers.sites[0].ice[0].advancement, 1);
    }

    #[test]
    fn ansel_charges_for_surviving_ice_and_rebases_encounter_and_hosts() {
        let mut g = encounter("ansel_1_0", &[]);
        let mut inner = g.servers.sites[0].ice[0].clone();
        inner.id = id("tithe").unwrap();
        g.servers.sites[0].ice.insert(0, inner);
        g.run.as_mut().unwrap().position = 2;
        current_mut(&mut g).site.2 = 1;
        current_mut(&mut g).broken = 1;
        for (slot, program) in ["monkeywrench", "botulus"].into_iter().enumerate() {
            g.rig.pieces.push(crate::rig::Installed {
                instance: 1,
                id: id(program).unwrap(),
                host: Some(("hq", true, slot)),
                installed: 1,
                install_strength: 0,
                copies: 0,
                extra_hosts: vec![],
                flipped: 0,
                equipped: None,
                credit: 0,
                advancement: 0,
                spent_advancement: false,
                virus: None,
                power: None,
                used: None,
                cupellation: None,
                boomerang: None,
            });
        }
        current_mut(&mut g).bonus = -1;
        g.deal.corp.hand = vec![id("palisade").unwrap()];
        g.credits[0] = 1;
        fire(&mut g);
        select(&mut g, |a| a.hand == Some(0));
        select(&mut g, |a| {
            a.server == Some("hq") && a.credit_cost == Some(2)
        });
        assert!(menu(&g).iter().all(|a| a.kind == "select"));
        select(&mut g, |a| a.site == Some(("hq", true, 0)));
        assert_eq!(current(&g).site.2, 1);
        assert_eq!(g.rig.pieces.len(), 2);
        select(&mut g, |a| a.mode == Some("decline"));
        let r = g.run.as_ref().unwrap();
        assert_eq!((r.position, current(&g).site.2, r.passed_ice), (1, 0, 1));
        assert!(r.access_lock);
        assert_eq!(current(&g).bonus, 0);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!(g.rig.pieces[0].host, Some(("hq", true, 0)));
        assert_eq!(g.discard[1], [id("monkeywrench").unwrap()]);
        assert_eq!(g.credits[0], 0);
    }

    #[test]
    fn ansel_preserves_access_but_disallows_stealing_and_trashing_for_this_run() {
        for (name, forbidden) in [("offworld_office", "steal"), ("nico_campaign", "trash")] {
            let mut g = encounter("ansel_1_0", &[]);
            let print = id(name).unwrap();
            g.deal.corp.hand = vec![print];
            fire(&mut g);
            select(&mut g, |a| a.mode == Some("decline"));
            for _ in 0..5 {
                pass(&mut g);
            }
            assert_eq!(g.phase, Phase::Access);
            assert_eq!(g.run.as_ref().unwrap().focused(&g), Some(print));
            let choices = menu(&g);
            assert_eq!(choices.len(), 1);
            assert_eq!(choices[0].access, Some("leave"));
            let mut unlocked = g.clone();
            unlocked.run.as_mut().unwrap().access_lock = false;
            let illegal = menu(&unlocked)
                .into_iter()
                .find(|a| a.access == Some(forbidden))
                .unwrap();
            assert!(g.apply(illegal).is_err());
            g.apply(choices[0]).unwrap();
            assert!(g.run.is_none());
            assert_eq!(g.deal.corp.hand, [print]);
            assert!(g.scored[1].is_empty() && g.discard[0].is_empty());
        }
    }

    #[test]
    fn event_horizon_charges_each_row_separately_and_ends_if_runner_cannot_pay() {
        let mut g = encounter("event_horizon", &[]);
        g.credits[1] = 5;
        fire(&mut g);
        assert_eq!(menu(&g)[0].credit_cost, Some(3));
        let mut pass_first = g.clone();
        pass_first.apply(menu(&pass_first)[1]).unwrap();
        assert_eq!(pass_first.credits[1], 5);
        pass_first.apply(menu(&pass_first)[0]).unwrap();
        assert_eq!(pass_first.phase, Phase::Movement);
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.run.is_none());
        assert_eq!(g.credits[1], 2);
    }

    #[test]
    fn esa_and_a_trashed_event_resolve_in_the_chosen_order_before_running_hot() {
        let mut g =
            crate::menu::test_game(Side::Runner, &["running_hot", "steelskin_scarring"], 2, 7);
        g.identities[1] = id("esa_afontov_eco_insurrectionist").unwrap();
        g.discard[1].push(id("steelskin_scarring").unwrap());
        let play = menu(&g)
            .into_iter()
            .find(|a| a.kind == "play" && a.hand == Some(0))
            .unwrap();
        g.apply(play).unwrap();
        let options = menu(&g);
        assert_eq!((g.phase, g.core, g.clicks[1]), (Phase::Damage, 1, 1));
        assert_eq!(options.len(), 2);
        assert_eq!(
            (options[0].heap, options[0].trigger),
            (Some(1), Some("trash"))
        );
        assert_eq!(
            (options[1].id, options[1].trigger),
            (Some(g.identities[1]), Some("damage"))
        );
        assert_eq!(reactions::focus(&g), Value::Null);
        g.apply(options[1]).unwrap();
        assert_eq!(
            reactions::focus(&g)["id"],
            "esa_afontov_eco_insurrectionist"
        );
        g.apply(menu(&g)[1]).unwrap(); // decline Esa
        assert_eq!(reactions::focus(&g)["id"], "steelskin_scarring");
        assert!(g.deal.runner.hand.is_empty());
        assert_eq!(g.clicks[1], 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.clicks[1], g.deal.runner.hand.len()),
            (Phase::Response, 4, 2)
        );

        // Even declining consumes this turn's opportunity.
        g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
        runner_core_damage(&mut g, 1).unwrap();
        assert_eq!((g.phase, g.core), (Phase::Response, 2));
    }

    #[test]
    fn boto_orders_hq_trash_before_attempting_to_end_the_run() {
        let mut g = encounter("boto", &["sure_gamble", "sure_gamble"]);
        let asset = id("calvin_b4l3y").unwrap();
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        g.deal.corp.hand = vec![asset];
        fire(&mut g);
        assert_eq!(g.servers.clone_power, 1); // Earlier net damage.
        select(&mut g, |a| a.hand == Some(0));
        assert_eq!((g.phase, g.side), (Phase::EncounterChoice, Side::Corp));
        assert_eq!(focus(&g), Value::Null);
        assert_eq!(g.servers.clone_power, 1);
        assert_eq!(g.discard[0], [asset]);
        assert_eq!(g.archives_public, [false]);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert_eq!(
            (order[0].archives, order[1].id),
            (Some(0), Some(g.identities[0]))
        );
        for choice in order {
            assert_eq!(
                (choice.purpose, choice.trigger),
                (Some("order"), Some("trash"))
            );
            let mut branch = g.clone();
            branch.apply(choice).unwrap();
            assert_eq!(branch.servers.clone_power, 2);
            assert!(branch.run.is_none());
            assert!(!crate::reactions::ordering(&branch));
        }
    }

    #[test]
    fn damage_batches_distinguish_copies_and_defer_clone_power_until_both_answers() {
        let mut g = encounter("boto", &["strike_fund", "strike_fund"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let balance = g.credits[1];
        fire(&mut g);
        assert_eq!(g.samples.as_deref(), Some([2, 1].as_slice()));
        let choices = menu(&g);
        assert_eq!((choices[0].heap, choices[1].heap), (Some(0), Some(1)));
        assert_eq!(choices[0].id, choices[1].id);
        g.apply(choices[1]).unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[1], balance + 2);
        assert_eq!(g.servers.clone_power, 0);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.credits[1], balance + 2);
        assert_eq!(g.servers.clone_power, 1);
        assert!(g.damage.is_none());
    }

    #[test]
    fn raindrops_counts_completed_arrows_only_after_damage_receipts_return() {
        let event = id("raindrops_cut_stone").unwrap();
        let mut g = encounter("tithe", &["steelskin_scarring"]);
        g.resolving = Some(event);
        fire(&mut g);
        assert_eq!((g.phase, g.effect.power), (Phase::Damage, 0));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.effect.power), (Phase::Movement, 2));
        let mut lethal = encounter("tithe", &[]);
        lethal.resolving = Some(event);
        fire(&mut lethal);
        assert_eq!((lethal.winner, lethal.effect.power), (Some(Side::Corp), 0));
    }

    #[test]
    fn tithe_resumes_at_the_next_subroutine_after_an_optional_draw() {
        let mut g = encounter("tithe", &["steelskin_scarring"]);
        let balance = g.credits[0];
        fire(&mut g);
        assert_eq!((g.phase, g.credits[0]), (Phase::Damage, balance));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!((g.phase, g.credits[0]), (Phase::Movement, balance + 1));
        assert_eq!(g.deal.runner.hand.len(), 2);
        assert_eq!(g.samples.unwrap(), [1]);
    }

    #[test]
    fn hakarl_core_damage_reduces_maximum_hand_but_lethal_damage_skips_random_discards() {
        let mut g = encounter("hakarl_1_0", &["sure_gamble"]);
        let limit = g.hand_limit(Side::Runner);
        fire(&mut g);
        assert_eq!(g.core, 1);
        assert_eq!(g.hand_limit(Side::Runner), limit - 1);
        let mut flatlined = encounter("hakarl_1_0", &[]);
        fire(&mut flatlined);
        assert_eq!(flatlined.winner, Some(Side::Corp));
        assert_eq!(flatlined.core, 0);
        assert!(flatlined.samples.unwrap().is_empty());
    }

    #[test]
    fn hush_suppresses_the_pass_tag_but_keeps_the_printed_credit_loss() {
        let mut g = before_run("virtual_service_agent", &["hush"]);
        g.apply(menu(&g).into_iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        g.apply(menu(&g).into_iter().find(|a| a.kind == "select").unwrap())
            .unwrap();
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        let balance = g.credits[1];
        fire(&mut g);
        assert_eq!(
            (g.phase, g.credits[1], g.tags),
            (Phase::Movement, balance - 1, 0)
        );
    }

    #[test]
    fn virtual_service_agent_finishes_the_encounter_before_the_reality_plus_prompt() {
        let mut g = encounter("virtual_service_agent", &[]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        fire(&mut g);
        assert_eq!(g.phase, Phase::Identity);
        assert_eq!(crate::identity::run_phase(&g), "movement");
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.side, g.tags),
            (Phase::Movement, Side::Runner, 1)
        );
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
    }

    #[test]
    fn n_pot_pays_run_credits_before_choosing_a_subroutine() {
        let mut g = encounter("n_pot", &[]);
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 5;
        let original = g.clicks[1];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(menu(&g)[0].contribution, Some(3));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.clicks[1], g.credits[1]),
            (Phase::Break, original, 10)
        );
        assert_eq!(g.run.as_ref().unwrap().credits, 2);
        g.apply(menu(&g)[0]).unwrap();
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn seraph_entry_tag_finishes_reality_plus_before_runner_priority() {
        let mut g = encounter("seraph", &[]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        select(&mut g, |a| a.mode == Some("tag"));
        assert_eq!((g.phase, g.side, g.tags), (Phase::Identity, Side::Corp, 1));
        assert_eq!(crate::identity::run_phase(&g), "encounter-ice");
        let old = g.credits[0];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[0], old + 2);
        assert_eq!((g.phase, g.side), (Phase::EncounterIce, Side::Runner));
        assert_eq!((current(&g).fired, current(&g).count), (0, 3));
    }

    #[test]
    fn reality_plus_resumes_funhouse_before_priority_or_after_the_last_subroutine() {
        for fired in [false, true] {
            let mut g = encounter("funhouse", &[]);
            let reality = id("nbn_reality_plus").unwrap();
            if !fired {
                g.identities[0] = reality;
            }
            g.apply(menu(&g)[1]).unwrap();
            if fired {
                g.identities[0] = reality;
                g.credits[1] = 0;
                fire(&mut g);
            }
            assert_eq!((g.phase, g.side), (Phase::Identity, Side::Corp));
            assert_eq!(crate::identity::run_phase(&g), "encounter-ice");
            let old = g.credits[0];
            g.apply(menu(&g)[0]).unwrap();
            assert_eq!(g.credits[0], old + 2);
            assert_eq!(g.side, Side::Runner);
            assert_eq!(
                g.phase,
                if fired {
                    Phase::Movement
                } else {
                    Phase::EncounterIce
                }
            );
        }
    }

    #[test]
    fn ballista_cannot_replace_a_runner_payment_with_its_unfired_subroutine() {
        let mut g = before_run(
            "ballista",
            &[
                "debbie_downtown_moreira",
                "arruaceiras_crew",
                "arruaceiras_crew",
            ],
        );
        g.points[0] = 4; // Debbie starts with two credits.
        for _ in 0..3 {
            select(&mut g, |a| a.kind == "play");
            pass(&mut g);
            pass(&mut g);
        }
        select(&mut g, |a| a.kind == "ability" && a.rig == Some(0));
        select(&mut g, |a| a.mode == Some("hq"));
        for _ in 0..4 {
            pass(&mut g);
        }
        for _ in 0..2 {
            select(&mut g, |a| a.ability_mode == Some("weaken"));
        }
        select(&mut g, |a| a.ability_mode == Some("trash"));
        assert_eq!((g.phase, g.side), (Phase::EncounterChoice, Side::Runner));
        assert_eq!(current(&g).fired, 0);
        let choices = menu(&g);
        assert_eq!(
            choices.iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(2), Some(1), Some(0)]
        );
        for a in choices {
            let mut branch = g.clone();
            branch.apply(a).unwrap();
            let hosted = a.contribution.unwrap();
            assert_eq!(branch.rig.pieces[0].credit, 2 - hosted);
            assert_eq!(branch.credits[1], g.credits[1] - (2 - hosted));
            assert!(branch.rig.funding.is_none());
            assert_eq!(branch.discard[0], [id("ballista").unwrap()]);
            assert_eq!(branch.discard[1], [id("arruaceiras_crew").unwrap()]);
        }
    }

    #[test]
    fn ballista_requires_an_actual_program_for_the_trash_branch() {
        let mut empty = encounter("ballista", &[]);
        fire(&mut empty);
        assert!(empty.run.is_none());
        let mut g = encounter("ballista", &[]);
        let mut rig = crate::menu::test_game(Side::Runner, &["marjanah"], 4, 10);
        rig.apply(*menu(&rig).iter().find(|a| a.kind == "play").unwrap())
            .unwrap();
        while rig.phase == Phase::Program {
            rig.apply(*menu(&rig).last().unwrap()).unwrap();
        }
        g.rig = rig.rig;
        fire(&mut g);
        let choices = menu(&g);
        assert_eq!(g.side, Side::Corp);
        assert_eq!(
            choices.iter().map(|a| a.mode.unwrap()).collect::<Vec<_>>(),
            ["end", "trash"]
        );
        g.apply(choices[1]).unwrap();
        let target = menu(&g)[0];
        assert_eq!(target.rig, Some(0));
        g.apply(target).unwrap();
        assert_eq!(g.discard[1], vec![id("marjanah").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
    }

    #[test]
    fn lucky_charm_needs_an_earlier_hq_success_and_prevents_exactly_one_stop() {
        let mut g = begin(equipped("palisade", &["lucky_charm"]));
        let mut first = g.clone();
        fire(&mut first);
        assert!(first.run.is_none());
        assert_eq!(first.rig.pieces.len(), 1);
        g.rig.successful_centrals = 1;
        fire(&mut g);
        assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
        let mut decline = g.clone();
        decline.apply(menu(&decline)[1]).unwrap();
        assert!(decline.run.is_none());
        assert_eq!(decline.rig.pieces.len(), 1);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.servers.removed.last(), Some(&id("lucky_charm").unwrap()));
        let mut twice = begin(equipped("pharos", &["lucky_charm"]));
        twice.rig.successful_centrals = 1;
        fire(&mut twice);
        twice.apply(menu(&twice)[0]).unwrap();
        assert!(twice.run.is_none());
        assert!(twice.rig.pieces.is_empty());
    }

    #[test]
    fn the_first_stop_counts_for_shred_even_when_charm_prevents_before_it_fires() {
        let mut g = begin(equipped("pharos", &["lucky_charm"]));
        g.rig.successful_centrals = 1;
        g.resolving = Some(id("shred").unwrap());
        fire(&mut g);
        let order = menu(&g);
        assert_eq!(order.len(), 2);
        assert!(order.iter().all(|a| a.trigger == Some("wouldEndRun")));
        assert_eq!(order[0].rig, Some(0));
        g.apply(order[0]).unwrap();
        assert_eq!(g.side, Side::Runner);
        g.apply(menu(&g)[0]).unwrap();
        // Pharos's second stop ends this run without another Shred prompt.
        assert!(g.run.is_none());
        assert!(!crate::reactions::resolving(&g, "wouldEndRun"));
    }

    #[test]
    fn shred_reveals_to_hyoubu_only_if_corp_pays_with_cards() {
        for occupied in [false, true] {
            let mut g = with_grid("palisade", &[]);
            if occupied {
                g.servers.sites[0].root[0].rezzed = false;
            } else {
                g.servers.sites[0].root.clear();
            }
            g.identities[0] = id(crate::identity::HYOUBU).unwrap();
            g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
            let mut g = begin(g);
            g.resolving = Some(id("shred").unwrap());
            fire(&mut g);
            let credits = g.credits[0];
            for pay in [false, true] {
                let mut branch = g.clone();
                select(&mut branch, |a| a.answer == Some(pay));
                let reveal = pay && occupied;
                assert_eq!(branch.deal.corp.hand.is_empty(), reveal);
                assert_eq!(branch.credits[0], credits + i16::from(reveal));
            }
        }
    }

    #[test]
    fn shred_only_taxes_the_first_corp_stop_and_leaves_the_choice_to_corp() {
        let mut g = encounter("pharos", &[]);
        g.resolving = Some(id("shred").unwrap());
        for prevent_success in [false, true] {
            let mut branch = g.clone();
            branch.run.as_mut().unwrap().no_success = prevent_success;
            fire(&mut branch);
            assert_eq!((branch.phase, branch.side), (Phase::RigChoice, Side::Corp));
            assert_eq!(menu(&branch)[1].answer, Some(false));
            branch.apply(menu(&branch)[1]).unwrap();
            assert!(branch.run.is_none());
        }
    }

    #[test]
    fn baklan_waits_for_reality_plus_before_closing_only_a_derezzed_encounter() {
        let mut g = equipped("virtual_service_agent", &["baklan_bochkin"]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        g.rig.pieces[0].power = Some(1);
        let mut g = begin(g);
        current_mut(&mut g).broken = 1;
        select(&mut g, |a| a.id == id("baklan_bochkin").ok());
        for spent in [0, 2] {
            let mut choice = g.clone();
            select(&mut choice, |a| a.contribution == Some(spent));
            assert_eq!((choice.side, choice.phase), (Side::Corp, Phase::Identity));
            assert_eq!(crate::identity::run_phase(&choice), "encounter-ice");
            assert_eq!(choice.servers.sites[0].ice[0].rezzed, spent == 0);
            assert!(choice.rig.pieces.is_empty());
            let mut board = choice.servers.projection(&choice, Some(Side::Corp));
            projection(&choice, &mut board);
            assert_eq!(board[0]["ice"][0]["subs"][0][0], 1);
            for mode in ["gain", "draw"] {
                let mut b = choice.clone();
                select(&mut b, |a| a.mode == Some(mode));
                assert_eq!((b.side, b.phase), (Side::Runner, Phase::EncounterIce));
                assert_eq!(b.tags, 1);
                assert_eq!(b.run.as_ref().unwrap().encounter.is_none(), spent == 2);
                assert!(!b.passed);
                if spent == 2 {
                    fire(&mut b);
                    assert_eq!(b.phase, Phase::Movement);
                    assert_eq!(b.tags, 1);
                    let mut hidden = b.servers.projection(&b, Some(Side::Runner));
                    projection(&b, &mut hidden);
                    assert_eq!(
                        hidden[0]["ice"][0],
                        json!({"id":null,"seenId":"virtual_service_agent"})
                    );
                    let rows = |g: &Game| {
                        let mut board = g.servers.projection(g, None);
                        projection(g, &mut board);
                        board[0]["ice"][0]["subs"][0][0].as_u64().unwrap()
                    };
                    assert_eq!(rows(&b), 1);
                    let mut replaced = b.clone();
                    replaced.servers.sites[0].ice[0].instance += 1;
                    assert_eq!(rows(&replaced), 0);
                    crate::approach::inward(&mut b).unwrap();
                    assert_eq!(rows(&b), 0);
                }
            }
        }
    }

    #[test]
    fn dragon_retains_both_pumps_when_the_derezzed_ice_leaves_priority() {
        let mut g = equipped("whitespace", &["euler", "baklan_bochkin"]);
        g.deal.runner.hand.push(id("gamedragon_pro").unwrap());
        select(&mut g, |a| a.kind == "play");
        select(&mut g, |a| a.rig == Some(0));
        pass(&mut g);
        pass(&mut g);
        let mut g = begin(g);
        let base = crate::breakers::strength(&g, 0);
        select(&mut g, |a| a.dynamic == Some("pump"));
        select(&mut g, |a| a.id == id("baklan_bochkin").ok());
        if g.phase == Phase::RigChoice {
            g.apply(menu(&g)[0]).unwrap();
        }
        assert_eq!(g.phase, Phase::EncounterIce);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        select(&mut g, |a| a.dynamic == Some("pump"));
        assert_eq!(crate::breakers::strength(&g, 0), base + 2);
        assert_eq!(g.run.as_ref().unwrap().retained_boost, 0);
        fire(&mut g);
        let run = g.run.as_ref().unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(run.retained_boost, 2);
        assert!(run.displaced_boosts.is_empty());
        assert_eq!(crate::breakers::strength(&g, 0), base + 2);
    }

    #[test]
    fn baklan_derezzes_the_ice_but_leaves_the_paid_window_open() {
        let mut g = begin(equipped("palisade", &["baklan_bochkin"]));
        g.resolving = id("bravado").ok();
        assert_eq!(g.rig.pieces[0].power, Some(1));
        g.rig.pieces[0].power = Some(5);
        let target = id("baklan_bochkin").unwrap();
        g.apply(menu(&g).into_iter().find(|a| a.id == Some(target)).unwrap())
            .unwrap();
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.tags, 1);
        assert_eq!(g.discard[1].last(), Some(&target));
        assert!(!g.servers.sites[0].ice[0].rezzed);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        fire(&mut g);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 1);
        assert_eq!(g.run.as_ref().unwrap().bravado, [1]);
        super::pass::begin(&mut g, ("hq", true, 0)).unwrap();
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 2);
        assert_eq!(g.run.as_ref().unwrap().bravado, [1]);
    }

    #[test]
    fn pharos_applies_strength_and_tag_independently_of_the_two_stops() {
        let mut g = encounter("pharos", &[]);
        let base = strength(current(&g));
        g.servers.sites[0].ice[0].advancement = 3;
        start(&mut g, ("hq", true, 0)).unwrap();
        assert_eq!(strength(current(&g)), base + 5);
        current_mut(&mut g).broken = 0b110;
        fire(&mut g);
        assert_eq!(g.tags, 1);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn prana_prevents_only_the_new_hit_before_diviner_tests_the_trashed_copy() {
        let mut g = before_run("diviner", &["sure_gamble"]);
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let mut prana = g.servers.sites[0].ice[0].clone();
        prana.id = id("prana_condenser").unwrap();
        prana.instance = 2;
        g.servers.sites.push(crate::servers::Server {
            id: "remote1",
            root: vec![prana],
            ice: Vec::new(),
        });
        // A pre-existing odd-cost card cannot satisfy Diviner when all
        // damage is prevented.
        g.discard[1].push(id("sure_gamble").unwrap());
        let mut g = begin(g);
        fire(&mut g);
        assert_eq!((g.phase, g.side), (Phase::Damage, Side::Corp));
        assert_eq!(reactions::focus(&g)["id"], "prana_condenser");
        assert!(g.samples.as_ref().unwrap().is_empty());
        let mut declined = g.clone();
        declined.apply(menu(&g)[1]).unwrap();
        assert_eq!(declined.phase, Phase::Response);
        assert!(declined.run.is_none());
        assert_eq!(declined.samples.unwrap(), [1]);
        assert_eq!(declined.servers.clone_power, 1);
        assert_eq!(declined.servers.sites[3].root[0].power, 0);
        let credits = g.credits[0];
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.credits[0], credits + 3);
        assert_eq!(g.servers.sites[3].root[0].power, 1);
        assert_eq!(g.servers.clone_power, 0);
        assert_eq!(g.deal.runner.hand.len(), 1);
        assert!(g.samples.unwrap().is_empty());
    }

    #[test]
    fn mycoweb_can_recover_or_install_a_non_ice_card_through_drafter() {
        let mut g = before_run("mycoweb", &[]);
        let mut copy = g.servers.sites[0].ice[0].clone();
        copy.instance = 2;
        copy.id = id("drafter").unwrap();
        g.servers.sites[1].ice.push(copy);
        let mut g = begin(g);
        let incoming = id("spin_doctor").unwrap();
        g.deal.corp.hand.clear();
        g.archive(incoming, false);
        fire(&mut g);
        select(&mut g, |a| a.id == id("drafter").ok());
        let mut recover = g.clone();
        select(&mut recover, |a| a.contribution == Some(0));
        assert_eq!(focus(&recover)["id"], "drafter");
        select(&mut recover, |a| a.archives == Some(0));
        assert_eq!(recover.deal.corp.hand, [incoming]);
        assert_eq!(recover.phase, Phase::Movement);
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(focus(&g)["id"], "drafter");
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| a.server == Some("new"));
        assert_eq!(g.servers.sites[3].root[0].id, incoming);
        assert!(g.discard[0].is_empty());
        assert_eq!(current(&g).ice, id("mycoweb").unwrap());
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn mycoweb_installs_inward_from_the_borrowed_ice_and_keeps_its_own_cursor() {
        use crate::tensor::focus::Source;
        let incoming = id("palisade").unwrap();
        for (target, server) in [(1, "rd"), (0, "hq")] {
            let mut g = before_run("mycoweb", &[]);
            let mut bran = g.servers.sites[0].ice[0].clone();
            bran.id = id("bran_1_0").unwrap();
            bran.instance = 2;
            g.servers.installed_count = 2;
            g.servers.sites[target].ice.insert(0, bran);
            let source = (server, true, 0);
            crate::rig::place(&mut g, id("chromatophores").unwrap(), 0, Some(source)).unwrap();
            g.deal.corp.hand = vec![incoming];
            let mut g = begin(g);
            let original = current(&g).site;
            let credits = g.credits;
            fire(&mut g);
            // Chromatophores makes Brân both a sentry and a code gate.
            // Decline on the first copy, then install from the second.
            select(&mut g, |a| a.site == Some(source));
            select(&mut g, |a| a.contribution == Some(0));
            select(&mut g, |a| a.mode == Some("decline"));
            select(&mut g, |a| a.site == Some(source));
            select(&mut g, |a| a.contribution == Some(0));
            assert_eq!(focus_source(&g), Some(Source::Site(source)));
            assert_eq!(focus(&g)["id"], "bran_1_0");

            let mut decline = g.clone();
            select(&mut decline, |a| a.mode == Some("decline"));
            assert_eq!(decline.phase, Phase::Movement);
            assert_eq!(current(&decline).site, original);
            assert_eq!(decline.deal.corp.hand, [incoming]);

            select(&mut g, |a| {
                a.hand == Some(0) && a.fixed_server == Some(server)
            });
            assert_eq!(focus_source(&g), Some(Source::Hq(0)));
            if target == 0 {
                let mut remove_caller = g.clone();
                select(&mut remove_caller, |a| a.site == Some(original));
                select(&mut remove_caller, |a| a.mode == Some("decline"));
                assert_eq!(remove_caller.phase, Phase::Movement);
                let run = remove_caller.run.as_ref().unwrap();
                assert!(run.encounter.is_none());
                assert_eq!(run.position, 3);
                assert_eq!(remove_caller.discard[0], [id("mycoweb").unwrap()]);
            }
            for replace in [false, true] {
                let mut branch = g.clone();
                select(&mut branch, |a| a.site == replace.then_some(source));
                if replace && target == 0 {
                    select(&mut branch, |a| a.mode == Some("decline"));
                }
                let slot = original.2 + usize::from(target == 0 && !replace);
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!(branch.credits, credits);
                assert_eq!(branch.run.as_ref().unwrap().position, slot + 1);
                assert_eq!(current(&branch).site, ("hq", true, slot));
                assert_eq!(current(&branch).fired, 0b1111);
                assert_eq!(branch.servers.sites[0].ice[slot].instance, 1);
                assert_eq!(branch.servers.sites[target].ice[0].id, incoming);
                if replace {
                    assert!(branch.rig.pieces.is_empty());
                    assert_eq!(branch.discard[0], [id("bran_1_0").unwrap()]);
                } else {
                    assert_eq!(branch.rig.pieces[0].host, Some((server, true, 1)));
                    assert_eq!(branch.servers.sites[target].ice[1].instance, 2);
                }
            }
        }
    }

    #[test]
    fn copied_boto_waits_for_private_hq_trash_and_owns_its_stop() {
        let mut g = before_run("mycoweb", &[]);
        let mut ice = g.servers.sites[0].ice[0].clone();
        ice.id = id("boto").unwrap();
        ice.instance = 2;
        g.servers.sites[1].ice.push(ice);
        // Chromatophores makes this barrier eligible for either copy row.
        crate::rig::place(
            &mut g,
            id("chromatophores").unwrap(),
            0,
            Some(("rd", true, 0)),
        )
        .unwrap();
        g.identities[0] = id("au_co_the_gold_standard_in_clones").unwrap();
        let mut g = begin(g);
        current_mut(&mut g).no_end = true;
        current_mut(&mut g).broken = 0b0111;
        fire(&mut g);
        select(&mut g, |a| a.id == id("boto").ok());
        for row in [1, 2] {
            let play = |branch: &mut Game| select(branch, |a| a.contribution == Some(row));
            let mut empty = g.clone();
            empty.deal.corp.hand.clear();
            play(&mut empty);
            assert_eq!(empty.phase, Phase::Movement);
            assert_eq!(current(&empty).fired, 0b1000);

            let mut paid = g.clone();
            let asset = id("calvin_b4l3y").unwrap();
            paid.deal.corp.hand = vec![asset];
            play(&mut paid);
            assert_eq!(focus(&paid)["id"], "boto");
            assert_eq!(paid.side, Side::Corp);
            let mut decline = paid.clone();
            select(&mut decline, |a| a.mode == Some("decline"));
            assert_eq!(decline.phase, Phase::Movement);
            assert_eq!(decline.deal.corp.hand, [asset]);
            assert_eq!(current(&decline).fired, 0b1000);

            select(&mut paid, |a| a.hand == Some(0));
            assert_eq!(paid.archives_public, [false]);
            assert_eq!(focus(&paid), Value::Null);
            assert_eq!(menu(&paid).len(), 2);
            for choice in menu(&paid) {
                assert_eq!(choice.trigger, Some("trash"));
                let mut branch = paid.clone();
                branch.apply(choice).unwrap();
                assert_eq!(branch.servers.clone_power, 1);
                assert!(branch.run.is_none());
            }
        }
    }

    #[test]
    fn copied_rows_own_their_click_loss_and_run_stop_but_not_the_cursor() {
        let mut g = before_run("mycoweb", &[]);
        let mut mic = g.servers.sites[0].ice[0].clone();
        mic.id = id("m_i_c").unwrap();
        mic.instance = 2;
        g.servers.sites[2].ice.push(mic);
        let mut g = begin(g);
        current_mut(&mut g).no_end = true;
        fire(&mut g);
        select(&mut g, |a| a.id == id("m_i_c").ok());
        assert_eq!(focus(&g)["subs"], json!([[0, 0], [0, 0], [0, 0]]));
        for i in 0..2 {
            for clicks in [0_u8, 2] {
                let mut branch = g.clone();
                branch.clicks[1] = clicks;
                select(&mut branch, |a| a.contribution == Some(i));
                assert_eq!(branch.clicks[1], clicks.saturating_sub(1));
                assert_eq!(branch.phase, Phase::Movement);
                assert_eq!(current(&branch).fired, 0b1111);
                assert_eq!(current(&branch).ice, id("mycoweb").unwrap());
            }
        }

        // Suppressing the encountering ice's own stops does not suppress
        // an end-run arrow supplied by another physical piece of ice.
        select(&mut g, |a| a.contribution == Some(2));
        assert!(g.run.is_none());
        let mut own = encounter("m_i_c", &[]);
        current_mut(&mut own).no_end = true;
        let before = own.clicks[1];
        fire(&mut own);
        assert_eq!(own.phase, Phase::Movement);
        assert_eq!(current(&own).fired, 0b111);
        assert_eq!(own.clicks[1], before - 2);
    }

    #[test]
    fn zato_preserves_granted_row_across_damage_and_offsets_the_printed_row() {
        let mut g = equipped("palisade", &["stick_and_poke", "airbladex_jsrf_ed"]);
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("zato_city_grid").unwrap();
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        let lost = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![lost];
        let draw = g.deal.runner.deck[0];
        let g = begin(g);
        assert_eq!(menu(&g).len(), 2);
        let choose_row = |n| {
            let mut branch = g.clone();
            select(&mut branch, |a| a.contribution == Some(n));
            // Let Zato resolve. Airblade can separately prevent the net damage.
            select(&mut branch, |a| a.answer == Some(false));
            select(&mut branch, |a| a.answer == Some(true));
            assert_eq!(branch.discard[0], [id("palisade").unwrap()]);
            branch
        };
        let gained = choose_row(0);
        assert_eq!(gained.phase, Phase::Damage);
        assert_eq!(gained.deal.runner.hand, [lost]);
        assert!(gained.run.as_ref().unwrap().encounter.is_none());
        for prevent in [false, true] {
            let mut branch = gained.clone();
            select(&mut branch, |a| a.contribution == Some(i16::from(prevent)));
            assert_eq!((branch.phase, branch.side), (Phase::Movement, Side::Runner));
            assert_eq!(branch.deal.runner.hand.last(), Some(&draw));
            assert_eq!(branch.deal.runner.hand.len(), 1 + usize::from(prevent));
            assert_eq!(branch.discard[1].is_empty(), prevent);
            assert!(branch.run.as_ref().unwrap().fired_subroutine);
        }
        let printed = choose_row(1);
        assert_eq!(printed.deal.runner.hand, [lost]);
        assert!(printed.run.is_none());
    }

    #[test]
    fn zato_commits_the_corp_trash_before_ob_then_fires_exactly_one_row() {
        let open = |name: &str, row, rig: &[&str]| {
            let mut g = equipped(name, rig);
            g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
            let mut grid = g.servers.sites[0].ice[0].clone();
            grid.instance = 2;
            grid.id = id("zato_city_grid").unwrap();
            g.servers.sites[0].root.push(grid);
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(row));
            select(&mut g, |a| a.answer == Some(true));
            assert!(g.identity.ob.is_some());
            assert_eq!(g.discard[0], [id(name).unwrap()]);
            assert!(!g.run.as_ref().unwrap().fired_subroutine);
            select(&mut g, |a| a.answer == Some(false));
            g
        };
        let empty = open("stavka", 0, &[]);
        assert_eq!((empty.phase, empty.side), (Phase::Movement, Side::Runner));
        assert!(empty.run.as_ref().unwrap().fired_subroutine);
        let mut g = open("stavka", 1, &["cleaver", "unity"]);
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "stavka");
        assert_eq!(menu(&g).len(), 2);
        select(&mut g, |a| a.rig == Some(1));
        assert_eq!(g.discard[1], [id("unity").unwrap()]);
        assert_eq!(g.rig.pieces.len(), 1);
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
        assert_eq!(g.run.as_ref().unwrap().passed_ice, 0);
        let end = open("kessleroid", 0, &[]);
        assert!(end.run.is_none());
        // Ballista's target decision survives the trash of its source.
        // With no program, the same instruction ends the actual run.
        assert!(open("ballista", 0, &[]).run.is_none());
        let mut g = open("ballista", 0, &["cleaver"]);
        let mut end = g.clone();
        select(&mut end, |a| a.mode == Some("end"));
        assert!(end.run.is_none());
        select(&mut g, |a| a.mode == Some("trash"));
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "ballista");
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.discard[1], [id("cleaver").unwrap()]);
        assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
    }

    #[test]
    fn detached_packets_resume_the_correct_run_window_after_ob_or_reality() {
        let mut g = equipped("tithe", &["airbladex_jsrf_ed"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.instance = 2;
        grid.id = id("zato_city_grid").unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.runner.hand = vec![id("sure_gamble").unwrap()];
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(0));
        // Decline Airblade's encounter ability before paying Zato's cost.
        select(&mut g, |a| a.answer == Some(false));
        select(&mut g, |a| a.answer == Some(true));
        assert!(g.identity.ob.is_some());
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!(g.phase, Phase::Damage);
        for prevent in [0, 1] {
            let mut branch = g.clone();
            select(&mut branch, |a| a.contribution == Some(prevent));
            assert_eq!(branch.deal.runner.hand.len(), prevent as usize);
            assert_eq!((branch.phase, branch.side), (Phase::Movement, Side::Runner));
            assert!(branch.run.as_ref().unwrap().fired_subroutine);
        }

        let mut g = equipped("palisade", &[]);
        g.identities[0] = id("nbn_reality_plus").unwrap();
        let mut grid = g.servers.sites[0].ice.pop().unwrap();
        grid.id = id("nanisivik_grid").unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.archive(id("pharos").unwrap(), false);
        let mut g = begin(g);
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!((g.phase, g.tags), (Phase::Identity, 1));
        assert_eq!(
            crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
            "approach-server"
        );
        g.apply(menu(&g)[0]).unwrap();
        let run = g.run.as_ref().unwrap();
        assert!(run.successful && run.fired_subroutine && run.detached_tag.is_none());
    }

    #[test]
    fn inward_install_needs_the_firing_ice_to_still_be_installed() {
        let bran = id("bran_1_0").unwrap();
        let hq = id("palisade").unwrap();
        // Both an HQ candidate and the revealed card itself are available.
        // Neither supplies a physical server position for the instruction.
        let mut g = before_run("nanisivik_grid", &[]);
        let grid = g.servers.sites[0].ice.pop().unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![hq];
        g.archive(bran, true);
        g.archive(bran, false);
        let mut g = begin(g);
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.archives == Some(1));
        assert_eq!(
            g.servers.prompt.unwrap().focus_source(&g),
            Some(crate::tensor::focus::Source::Archive(1))
        );
        let mut end = g.clone();
        select(&mut end, |a| a.contribution == Some(1));
        assert!(end.run.is_none());
        select(&mut g, |a| a.contribution == Some(0));
        let r = g.run.as_ref().unwrap();
        assert!(r.fired_subroutine && r.successful);
        assert_eq!(g.archives_public, [true, true]);
        assert_eq!(g.discard[0], [bran, bran]);
        assert_eq!(g.deal.corp.hand, [hq]);
        assert!(g.servers.sites[0].ice.is_empty());

        // Zato picks a live instruction, then trashes its source before firing.
        let mut g = before_run("bran_1_0", &[]);
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.id = id("zato_city_grid").unwrap();
        grid.instance = 2;
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![hq];
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.answer == Some(true));
        let r = g.run.as_ref().unwrap();
        assert!(r.fired_subroutine && r.encounter.is_none());
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(g.discard[0], [bran]);
        assert_eq!(g.deal.corp.hand, [hq]);
        assert!(g.servers.sites[0].ice.is_empty());
    }

    #[test]
    fn detached_installs_preserve_the_source_price_and_the_run_through_replacement() {
        use crate::tensor::focus::Source;
        for (name, row, fee) in [("ansel_1_0", 1, 1), ("ansel_2_0", 2, 1), ("drafter", 1, 0)] {
            let mut g = before_run("nanisivik_grid", &[]);
            let grid = g.servers.sites[0].ice.pop().unwrap();
            let mut old = grid.clone();
            old.id = id("palisade").unwrap();
            old.instance = 2;
            g.servers.sites[1].ice.push(old);
            g.servers.sites[0].root.push(grid);
            g.deal.corp.hand = vec![id("tithe").unwrap()];
            let incoming = id(name).unwrap();
            g.archive(incoming, false);
            g.archive(incoming, false);
            let mut g = begin(g);
            for _ in 0..3 {
                pass(&mut g);
            }
            g.credits[0] = 3;
            let clicks = g.clicks[0];
            select(&mut g, |a| a.archives == Some(0));
            select(&mut g, |a| a.contribution == Some(row));
            let mut decline = g.clone();
            select(&mut decline, |a| a.mode == Some("decline"));
            assert!(decline.run.as_ref().unwrap().successful);
            let mut hidden = g.clone();
            select(&mut hidden, |a| a.archives == Some(1));
            let prompt = hidden.servers.prompt.unwrap();
            assert_eq!(prompt.focus_source(&hidden), Some(Source::Archive(1)));
            assert_eq!(prompt.focus(&hidden)["facedown"], true);
            let mut hq = g.clone();
            select(&mut hq, |a| a.hand == Some(0));
            assert_eq!(
                hq.servers.prompt.unwrap().focus_source(&hq),
                Some(Source::Hq(0))
            );
            // Install the revealed copy itself and keep the existing ice.
            select(&mut g, |a| a.archives == Some(0));
            select(&mut g, |a| {
                a.server == Some("rd") && a.credit_cost == Some(fee)
            });
            assert_eq!(g.phase, Phase::Replace);
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "approach-server"
            );
            select(&mut g, |a| a.mode == Some("decline"));
            let run = g.run.as_ref().unwrap();
            assert!(run.successful && run.fired_subroutine && run.encounter.is_none());
            assert_eq!((g.credits[0], g.clicks[0]), (3 - fee, clicks));
            assert_eq!(g.servers.sites[1].ice[1].id, incoming);
            assert_eq!(g.archives_public, [false]);
        }
    }

    #[test]
    fn nanisivik_ansel_locks_both_accesses_without_ending_the_run() {
        let mut g = before_run("nanisivik_grid", &[]);
        let grid = g.servers.sites[0].ice.pop().unwrap();
        let agenda = id("send_a_message").unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![agenda];
        g.archive(id("ansel_1_0").unwrap(), false);
        // A standalone use outside a run must not prime the next run.
        assert!(!row::Arrow::printed("ansel_1_0", 2).unwrap().fire(&mut g));
        let mut g = begin(g);
        for _ in 0..3 {
            pass(&mut g);
        }
        assert!(!g.run.as_ref().unwrap().access_lock);
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| {
            a.purpose == Some("fireSub") && a.contribution == Some(2)
        });
        let run = g.run.as_ref().unwrap();
        assert!(run.fired_subroutine && run.successful && run.access_lock);
        assert_eq!(g.archives_public, [true]);
        select(&mut g, |a| a.site == Some(("hq", false, 0)));
        for forbidden in ["trash", "steal"] {
            let mut unlocked = g.clone();
            unlocked.run.as_mut().unwrap().access_lock = false;
            assert!(menu(&unlocked).iter().any(|a| a.access == Some(forbidden)));
            let options = menu(&g);
            assert_eq!(options.len(), 1);
            assert_eq!(options[0].access, Some("leave"));
            g.apply(options[0]).unwrap();
        }
        assert!(g.run.is_none());
        assert_eq!(g.deal.corp.hand, [agenda]);
        assert_eq!(g.servers.sites[0].root.len(), 1);
    }

    #[test]
    fn nanisivik_anvil_assigns_the_trash_to_the_runner_and_resumes_with_an_empty_rig() {
        for rig in [&[][..], &["boi_tata", "t400_memory_diamond"][..]] {
            let mut g = equipped("palisade", rig);
            let mut grid = g.servers.sites[0].ice.pop().unwrap();
            grid.id = id("nanisivik_grid").unwrap();
            g.servers.sites[0].root.push(grid);
            g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
            g.archive(id("anvil").unwrap(), false);
            let mut g = begin(g);
            for _ in 0..3 {
                pass(&mut g);
            }
            select(&mut g, |a| a.archives == Some(0));
            select(&mut g, |a| a.contribution == Some(1));
            if !rig.is_empty() {
                assert_eq!((g.side, g.phase), (Side::Runner, Phase::RootChoice));
                assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "anvil");
                assert_eq!(menu(&g).len(), 2);
                let boi = id("boi_tata").unwrap();
                assert_eq!(crate::rig::programs::interface(&g, boi).unwrap().fee, 2);
                select(&mut g, |a| a.rig == Some(1) && a.purpose == Some("trash"));
                // A Corp trash would not discount Boi-Tatá.
                assert_eq!(crate::rig::programs::interface(&g, boi).unwrap().fee, 1);
                assert_eq!(g.discard[1], [id("t400_memory_diamond").unwrap()]);
            }
            let run = g.run.as_ref().unwrap();
            assert!(run.fired_subroutine && run.successful);
        }
    }

    #[test]
    fn nanisivik_keeps_the_printed_non_specialist_filter_in_archives() {
        let mut g = equipped("palisade", &["cleaver", "conduit"]);
        let mut grid = g.servers.sites[0].ice.pop().unwrap();
        grid.id = id("nanisivik_grid").unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.archive(id("hagen").unwrap(), false);
        let mut g = begin(g);
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "hagen");
        assert_eq!(menu(&g).len(), 1);
        select(&mut g, |a| a.rig == Some(1) && a.purpose == Some("trash"));
        assert_eq!(g.discard[1], [id("conduit").unwrap()]);
        assert!(g.run.as_ref().unwrap().successful);
    }

    #[test]
    fn zato_firing_syailendra_cannot_advance_its_sacrificed_source() {
        for with_target in [false, true] {
            let mut g = before_run("syailendra", &[]);
            let mut grid = g.servers.sites[0].ice[0].clone();
            grid.instance = 2;
            grid.id = id("zato_city_grid").unwrap();
            g.servers.sites[0].root.push(grid);
            if with_target {
                let mut target = g.servers.sites[0].ice[0].clone();
                target.instance = 3;
                g.servers.sites[1].ice.push(target);
            }
            let mut g = begin(g);
            // Resolve the ice's own encounter text at zero counters before Zatō.
            select(&mut g, |a| {
                a.trigger == Some("encounter") && a.site == Some(("hq", true, 0))
            });
            select(&mut g, |a| a.contribution == Some(0));
            select(&mut g, |a| a.answer == Some(true));
            if with_target {
                assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "syailendra");
                assert_eq!(menu(&g).len(), 2);
                select(&mut g, |a| a.site == Some(("rd", true, 0)));
                assert_eq!(g.servers.sites[1].ice[0].advancement, 1);
            }
            assert_eq!(g.discard[0], [id("syailendra").unwrap()]);
            assert_eq!(g.phase, Phase::Movement);
        }
    }

    #[test]
    fn zato_self_trash_moves_the_original_ice_after_an_intervening_rez_cost() {
        let mut g = before_run("envelopment", &[]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        let mut grid = g.servers.sites[0].ice[0].clone();
        grid.instance = 2;
        grid.id = id("zato_city_grid").unwrap();
        let ice = id("envelopment").unwrap();
        let replacement = id("stavka").unwrap();
        let cost = grid.id;
        g.servers.installed_count = 2;
        g.servers.sites[0].root.push(grid);
        g.deal.corp.deck = vec![replacement];
        // A different copy in Archives must retain its original slot and visibility.
        g.archive(ice, false);
        let mut g = begin(g);
        select(&mut g, |a| a.contribution == Some(0));
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.discard[0], [ice, ice]);
        select(&mut g, |a| a.answer == Some(true));
        select(&mut g, |a| a.kind == "select" && a.id == Some(replacement));
        select(&mut g, |a| a.server == Some("rd"));
        if menu(&g).iter().any(|a| a.purpose == Some("replace")) {
            select(&mut g, |a| a.mode == Some("decline"));
        }
        select(&mut g, |a| a.id == Some(cost));
        assert_eq!(g.discard[0], [ice, cost, ice]);
        assert_eq!(g.archives_public, [false, true, true]);
        assert_eq!(g.servers.sites[1].ice[0].id, replacement);
        assert_eq!(g.phase, Phase::Movement);
        assert!(g.run.unwrap().fired_subroutine);
    }

    #[test]
    fn zato_uses_the_selected_live_row_even_after_envelopment_leaves_play() {
        for (power, row, ends) in [(0, 0, false), (2, 0, true), (2, 2, false)] {
            let mut g = before_run("envelopment", &[]);
            let server = &mut g.servers.sites[0];
            let mut grid = server.ice[0].clone();
            grid.id = id("zato_city_grid").unwrap();
            grid.instance = 2;
            server.root.push(grid);
            server.ice[0].power = power;
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(row));
            select(&mut g, |a| a.answer == Some(true));
            assert!(g.servers.sites[0].ice.is_empty());
            assert_eq!(g.discard[0], [id("envelopment").unwrap()]);
            assert_eq!(g.run.is_none(), ends);
            if !ends {
                let r = g.run.unwrap();
                assert_eq!(g.phase, Phase::Movement);
                assert!(r.fired_subroutine && r.encounter.is_none());
                assert_eq!(r.passed_ice, 0);
            }
        }
    }

    #[test]
    fn zato_retains_the_destroyed_ice_for_its_draw_and_payment_choices() {
        let open = |name: &str, row| {
            let mut g = before_run(name, &[]);
            let mut grid = g.servers.sites[0].ice[0].clone();
            grid.instance = 2;
            grid.id = id("zato_city_grid").unwrap();
            g.servers.sites[0].root.push(grid);
            let mut g = begin(g);
            select(&mut g, |a| a.contribution == Some(row));
            select(&mut g, |a| a.answer == Some(true));
            assert!(g.servers.sites[0].ice.is_empty());
            assert_eq!(g.discard[0], [id(name).unwrap()]);
            assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], name);
            assert_eq!(
                crate::tensor::run_phase(&g, g.run.as_ref().unwrap()),
                "encounter-ice"
            );
            g
        };
        let mut paid = open("sleipnir", 1);
        // The paid cost is already in Archives and is itself a legal target.
        let mut decline = paid.clone();
        select(&mut decline, |a| a.mode == Some("decline"));
        assert_eq!(decline.phase, Phase::Movement);
        assert_eq!(decline.discard[0], [id("sleipnir").unwrap()]);
        select(&mut paid, |a| a.archives == Some(0));
        assert_eq!(paid.phase, Phase::Movement);
        assert!(paid.discard[0].is_empty() && paid.archives_public.is_empty());
        assert!(paid.deal.corp.deck.contains(&id("sleipnir").unwrap()));

        let mut g = open("sleipnir", 0);
        g.deal.corp.deck = vec![id("palisade").unwrap()];
        let before = g.deal.corp.hand.len();
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.corp.hand.len(), before + 1);
        assert_eq!(g.phase, Phase::Movement);

        let mut g = open("flywheel", 1);
        let balance = g.credits[0];
        let before = g.deal.corp.hand.len();
        let mut decline = g.clone();
        select(&mut decline, |a| a.answer == Some(false));
        select(&mut g, |a| a.answer == Some(true));
        assert_eq!(g.deal.corp.hand.len(), before + 1);
        assert_eq!(decline.deal.corp.hand.len(), before);
        assert_eq!((g.credits[0], decline.credits[0]), (balance, balance));
        assert_eq!((g.phase, decline.phase), (Phase::Movement, Phase::Movement));

        let mut g = open("event_horizon", 1);
        let mut end = g.clone();
        select(&mut end, |a| a.mode == Some("resolve"));
        assert!(end.run.is_none());
        let before = g.credits[1];
        g.run.as_mut().unwrap().publicity = 1;
        g.run.as_mut().unwrap().credits = 1;
        select(&mut g, |a| a.mode == Some("pay"));
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(g.credits[1], before - 2);
        assert_eq!(g.phase, Phase::Movement);
        assert!(g.run.as_ref().unwrap().fired_subroutine);
    }

    #[test]
    fn detached_trace_orders_spend_reactions_before_finding_the_live_trash_target() {
        let mut g = before_run("palisade", &[]);
        let mut grid = g.servers.sites[0].ice.pop().unwrap();
        grid.id = id("nanisivik_grid").unwrap();
        g.servers.sites[0].root.push(grid);
        g.archive(id("winchester").unwrap(), false);
        for (name, credit) in [
            ("penumbral_toolkit", 1),
            ("the_twinning", 0),
            ("cleaver", 0),
        ] {
            crate::rig::place(&mut g, id(name).unwrap(), credit, None).unwrap();
        }
        let mut g = begin(g);
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.archives == Some(0));
        for amount in [0, 0, 1, 1] {
            select(&mut g, |a| a.contribution == Some(amount));
        }
        assert_eq!(
            crate::run::run_phase(&g, g.run.as_ref().unwrap()),
            "approach-server"
        );
        let orders = menu(&g);
        assert_eq!(orders.len(), 2);
        for order in orders {
            assert_eq!(order.purpose, Some("order"));
            let mut branch = g.clone();
            branch.apply(order).unwrap();
            assert_eq!(branch.side, Side::Corp);
            assert_eq!(
                branch.servers.prompt.unwrap().focus(&branch)["id"],
                "winchester"
            );
            assert_eq!(branch.rig.pieces[0].power, Some(1));
            select(&mut branch, |a| a.rig == Some(1));
            assert_eq!(
                branch.discard[1],
                [id("penumbral_toolkit").unwrap(), id("cleaver").unwrap()]
            );
            assert!(branch.run.as_ref().unwrap().successful);
        }
    }

    #[test]
    fn detached_trash_holds_the_run_until_the_runner_frees_memory() {
        for approach in [true, false] {
            let mut g = before_run("anvil", &[]);
            let mut grid = g.servers.sites[0].ice[0].clone();
            if approach {
                g.servers.sites[0].ice.clear();
                g.archive(id("winchester").unwrap(), false);
                grid.id = id("nanisivik_grid").unwrap();
            } else {
                grid.instance = 2;
                grid.id = id("zato_city_grid").unwrap();
            }
            g.servers.sites[0].root.push(grid);
            g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
            for name in [
                "dzmz_optimizer",
                "gauss",
                "devadatta_drone",
                "devadatta_drone",
                "gauss",
                "hyperbaric",
            ] {
                crate::rig::place(&mut g, id(name).unwrap(), 0, None).unwrap();
            }
            assert_eq!((g.rig.memory(), g.rig.max_memory()), (5, 5));
            let mut g = begin(g);
            if approach {
                for _ in 0..3 {
                    pass(&mut g);
                }
                select(&mut g, |a| a.archives == Some(0));
                for bid in [1, 0, 0] {
                    select(&mut g, |a| a.contribution == Some(bid));
                }
                assert_eq!(g.side, Side::Corp);
            } else {
                // Both Anvil and the grid trigger on encounter. Fire the grid first.
                select(&mut g, |a| a.id == id("zato_city_grid").ok());
                select(&mut g, |a| a.contribution == Some(1));
                select(&mut g, |a| a.answer == Some(true));
                assert_eq!(g.side, Side::Runner);
            }
            select(&mut g, |a| a.rig == Some(0));
            assert_eq!((g.phase, g.side), (Phase::RigChoice, Side::Runner));
            let run = g.run.as_ref().unwrap();
            assert!(!run.successful && run.fired_subroutine);
            let expected = if approach {
                "approach-server"
            } else {
                "encounter-ice"
            };
            assert_eq!(crate::run::run_phase(&g, run), expected);
            let choices = menu(&g);
            assert_eq!(choices.len(), 5);
            for (slot, action) in choices.into_iter().enumerate() {
                assert_eq!((action.purpose, action.rig), (Some("trash"), Some(slot)));
                let mut b = g.clone();
                b.apply(action).unwrap();
                assert_eq!((b.rig.memory(), b.rig.max_memory()), (4, 4));
                assert_eq!(
                    b.discard[1],
                    [id("dzmz_optimizer").unwrap(), action.id.unwrap()]
                );
                assert_eq!(b.run.as_ref().unwrap().successful, approach);
                if !approach {
                    assert_eq!((b.phase, b.side), (Phase::Movement, Side::Runner));
                }
            }
        }
    }

    #[test]
    fn nanisivik_trace_from_archives_only_trashes_on_a_winning_bid() {
        let mut g = equipped("palisade", &["cleaver"]);
        let mut grid = g.servers.sites[0].ice.pop().unwrap();
        grid.id = id("nanisivik_grid").unwrap();
        g.servers.sites[0].root.push(grid);
        g.deal.corp.hand = vec![id("hedge_fund").unwrap()];
        g.archive(id("winchester").unwrap(), false);
        g.credits[1] = 5;
        let mut g = begin(g);
        assert_eq!(g.phase, Phase::Jack);
        for _ in 0..3 {
            pass(&mut g);
        }
        select(&mut g, |a| a.archives == Some(0));
        select(&mut g, |a| a.contribution == Some(0));
        assert!(g.archives_public[0]);
        assert_eq!(g.servers.prompt.unwrap().focus(&g)["id"], "winchester");
        assert_eq!(g.side, Side::Corp);
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.side, Side::Runner);
        let mut evade = g.clone();
        select(&mut evade, |a| a.contribution == Some(4));
        assert_eq!(evade.rig.pieces.len(), 1);
        assert!(evade.run.as_ref().unwrap().successful);
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.side, Side::Corp);
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.discard[1], [id("cleaver").unwrap()]);
        assert!(g.run.as_ref().unwrap().successful);
    }

    #[test]
    fn mycoweb_copies_sleipnir_recycle_without_firing_its_end_row() {
        let mut g = before_run("mycoweb", &[]);
        let mut copy = g.servers.sites[0].ice[0].clone();
        copy.instance = 2;
        copy.id = id("sleipnir").unwrap();
        g.servers.sites[1].ice.push(copy);
        let mut g = begin(g);
        let hedge = id("hedge_fund").unwrap();
        g.deal.corp.hand = vec![hedge];
        g.deal.corp.deck = vec![id("ping").unwrap(), id("tithe").unwrap()];
        g.archive(hedge, false);
        fire(&mut g);
        select(&mut g, |a| a.id == id("sleipnir").ok());
        select(&mut g, |a| a.contribution == Some(1));
        assert_eq!(focus(&g)["id"], "sleipnir");
        let mut decline = g.clone();
        select(&mut decline, |a| a.mode == Some("decline"));
        assert!(decline.samples.unwrap().is_empty());
        select(&mut g, |a| a.archives == Some(0));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(current(&g).fired, 0b1111);
        assert_eq!(g.deal.corp.hand, [hedge]);
        assert!(g.discard[0].is_empty() && g.archives_public.is_empty());
        assert_eq!(g.samples.unwrap(), [3, 2]);
    }

    #[test]
    fn mycoweb_copies_event_horizon_toll_and_resumes_once_after_the_decision() {
        let mut g = equipped("mycoweb", &["cleaver"]);
        let mut copy = g.servers.sites[0].ice[0].clone();
        copy.instance = 2;
        copy.id = id("event_horizon").unwrap();
        g.servers.sites[1].ice.push(copy);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.id == id("event_horizon").ok());
        let mut stop = g.clone();
        stop.credits[1] = 2;
        select(&mut stop, |a| a.contribution == Some(1));
        assert!(stop.run.is_none());
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.side, Side::Runner);
        assert_eq!(menu(&g)[0].credit_cost, Some(3));
        assert_eq!(focus(&g)["id"], "event_horizon");
        let mut pay = g.clone();
        let before = pay.credits[1];
        pay.run.as_mut().unwrap().publicity = 1;
        pay.run.as_mut().unwrap().credits = 1;
        select(&mut pay, |a| a.mode == Some("pay"));
        select(&mut pay, |a| a.contribution == Some(1));
        assert_eq!(pay.credits[1], before - 2);
        assert_eq!(pay.phase, Phase::Movement);
        assert_eq!(pay.rig.pieces.len(), 1);
        select(&mut g, |a| a.mode == Some("resolve"));
        assert_eq!(g.side, Side::Corp);
        assert_eq!(focus(&g)["id"], "event_horizon");
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(current(&g).fired, 0b1111);
        assert_eq!(g.discard[1], [id("cleaver").unwrap()]);
    }

    #[test]
    fn mycoweb_trace_keeps_the_borrowed_ice_through_both_bids_and_trash() {
        let mut g = equipped("mycoweb", &["simulchip"]);
        let mut target = g.servers.sites[0].ice[0].clone();
        target.instance = 2;
        target.id = id("winchester").unwrap();
        g.servers.sites[1].ice.push(target);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.id == id("winchester").ok());
        assert_eq!(menu(&g).len(), 2); // R&D, not the attacked HQ
        select(&mut g, |a| a.contribution == Some(1));
        for side in [Side::Corp, Side::Runner] {
            assert_eq!(g.side, side);
            assert_eq!(focus(&g)["id"], "winchester");
            select(&mut g, |a| a.contribution == Some(0));
        }
        assert_eq!(focus(&g)["id"], "winchester");
        select(&mut g, |a| a.rig == Some(0));
        assert_eq!(g.discard[1], [id("simulchip").unwrap()]);
        assert_eq!(g.phase, Phase::Movement);
        assert_eq!(current(&g).ice, id("mycoweb").unwrap());
        assert_eq!(current(&g).fired, 0b1111);
    }

    #[test]
    fn mycoweb_waits_for_stavka_and_ob_then_can_copy_either_trash_row() {
        let mut g = equipped("mycoweb", &["cleaver"]);
        g.identities[0] = id("ob_superheavy_logistics_extract_export_excel").unwrap();
        g.credits[0] = 10;
        let mut target = g.servers.sites[0].ice[0].clone();
        target.instance = 2;
        target.id = id("stavka").unwrap();
        target.rezzed = false;
        g.servers.sites[1].ice.push(target.clone());
        target.instance = 3;
        target.id = id("svyatogor_excavator").unwrap();
        target.rezzed = true;
        g.servers.sites[2].root.push(target);
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.id == id("stavka").ok());
        assert_eq!(focus(&g)["id"], "stavka");
        assert_eq!(current(&g).fired, 0b0011);
        let mut declined = g.clone();
        select(&mut declined, |a| a.mode == Some("decline"));
        assert_eq!(current(&declined).fired, 0b0111);
        assert!(declined.run.unwrap().boosted_ice.is_empty());
        select(&mut g, |a| a.id == id("svyatogor_excavator").ok());
        assert!(g.identity.ob.is_some());
        assert_eq!(current(&g).fired, 0b0011);
        select(&mut g, |a| a.answer == Some(false));
        assert_eq!(current(&g).fired, 0b0111);
        assert_eq!(g.run.as_ref().unwrap().boosted_ice, [2; 5]);
        select(&mut g, |a| a.id == id("stavka").ok());
        for row in 0..2 {
            let mut branch = g.clone();
            select(&mut branch, |a| a.contribution == Some(row));
            assert_eq!(focus(&branch)["id"], "stavka");
            select(&mut branch, |a| a.rig == Some(0));
            assert_eq!(branch.discard[1], [id("cleaver").unwrap()]);
            assert_eq!(branch.phase, Phase::Movement);
        }
    }

    #[test]
    fn mycoweb_firing_syailendra_preserves_the_borrowed_source_and_parent() {
        let mut g = before_run("mycoweb", &[]);
        let mut target = g.servers.sites[0].ice[0].clone();
        target.instance = 2;
        target.id = id("syailendra").unwrap();
        g.servers.sites[1].ice.push(target);
        let mut g = begin(g);
        fire(&mut g);
        let ice = ("rd", true, 0);
        select(&mut g, |a| a.site == Some(ice));
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(
            focus_source(&g),
            Some(crate::tensor::focus::Source::Site(ice))
        );
        assert_eq!(focus(&g)["id"], "syailendra");
        select(&mut g, |a| {
            a.site == Some(ice) && a.purpose == Some("advance")
        });
        assert_eq!(g.servers.get(ice).unwrap().advancement, 1);
        assert_eq!(current(&g).fired, 0b1111);
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn mycoweb_keeps_copied_draw_focus_and_resumes_only_the_original_encounter() {
        for (accept, empty) in [(false, false), (true, false), (true, true)] {
            let mut g = before_run("mycoweb", &[]);
            let mut target = g.servers.sites[0].ice[0].clone();
            target.instance = 2;
            target.id = id("sleipnir").unwrap();
            g.servers.sites[1].ice.push(target);
            let mut g = begin(g);
            if empty {
                g.deal.corp.deck.clear();
            }
            let before = g.deal.corp.hand.len();
            fire(&mut g);
            let select = menu(&g);
            assert_eq!(select.len(), 1);
            assert_eq!(select[0].id, id("sleipnir").ok());
            g.apply(select[0]).unwrap();
            let rows = menu(&g);
            assert_eq!(rows[0].purpose, Some("fireSub"));
            g.apply(rows[0]).unwrap();
            assert_eq!(focus(&g)["id"], "sleipnir");
            assert_eq!(focus(&g)["subs"], json!([[0, 0], [0, 0], [0, 0]]));
            let draw = menu(&g);
            assert_eq!(draw.len(), 2);
            assert_eq!(draw[0].purpose, Some("draw"));
            assert_eq!(draw[0].answer, Some(true));
            g.apply(draw[usize::from(!accept)]).unwrap();
            if empty {
                assert_eq!(
                    (g.winner, g.reason),
                    (Some(Side::Runner), Some("exhaustion"))
                );
            } else {
                assert_eq!(g.deal.corp.hand.len(), before + usize::from(accept));
                assert_eq!((g.phase, g.side), (Phase::Movement, Side::Runner));
                assert_eq!(current(&g).fired, 0b1111);
            }
        }
    }

    #[test]
    fn mycoweb_resumes_after_copied_tithe_damage_before_copying_whitespace() {
        let mut g = equipped("mycoweb", &["airbladex_jsrf_ed"]);
        g.rig.pieces[0].power = Some(1);
        let grip = id("sure_gamble").unwrap();
        g.deal.runner.hand = vec![grip];
        for (instance, name) in [(2, "tithe"), (3, "whitespace")] {
            let mut ice = g.servers.sites[0].ice[0].clone();
            ice.id = id(name).unwrap();
            ice.instance = instance;
            g.servers.sites[1].ice.push(ice);
        }
        let mut g = begin(g);
        fire(&mut g);
        select(&mut g, |a| a.id == id("tithe").ok());
        select(&mut g, |a| a.contribution == Some(0));
        assert_eq!(g.phase, Phase::Damage);
        assert_eq!(current(&g).fired, 0b0111);
        let before = g.credits;
        for prevent in [false, true] {
            let mut g = g.clone();
            select(&mut g, |a| a.contribution == Some(prevent.into()));
            assert_eq!(g.deal.runner.hand.contains(&grip), prevent);
            assert_eq!(g.discard[1].contains(&grip), !prevent);
            assert_eq!(current(&g).fired, 0b1111);
            select(&mut g, |a| a.id == id("whitespace").ok());
            assert_eq!(focus(&g)["id"], "whitespace");
            select(&mut g, |a| a.contribution == Some(0));
            assert_eq!(g.credits, [before[0], before[1] - 3]);
            assert_eq!(g.phase, Phase::Movement);
            assert_eq!(current(&g).ice, id("mycoweb").unwrap());
        }
    }

    #[test]
    fn copied_whitespace_checks_current_pool_without_firing_its_first_row() {
        let mut g = encounter("mycoweb", &[]);
        let condition = zato::Arrow::printed("whitespace", 1).unwrap();
        g.credits[1] = 7;
        assert!(!condition.fire(&mut g));
        assert_eq!(g.credits[1], 7);
        g.credits[1] = 6;
        g.run.as_mut().unwrap().credits = 3;
        assert!(condition.fire(&mut g));
        assert_eq!(g.credits[1], 6);
    }

    #[test]
    fn whitespace_counts_pool_after_loss_and_shows_fired_rows_through_movement() {
        let mut g = encounter("whitespace", &[]);
        fire(&mut g);
        assert_eq!((g.credits[1], g.phase), (7, Phase::Movement));
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 1]]));
        pass(&mut g);
        pass(&mut g);
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 1]]));
        pass(&mut g);
        assert!(g.run.as_ref().unwrap().encounter.is_none());
        let mut g = encounter("whitespace", &[]);
        g.credits[1] = 9;
        g.run.as_mut().unwrap().credits = 5;
        fire(&mut g);
        assert_eq!((g.credits[1], g.phase), (6, Phase::Response));
        assert!(g.run.is_none());
    }

    #[test]
    fn karuna_finishes_damage_reactions_before_the_optional_jack_out() {
        let mut g = encounter("karuna", &["strike_fund", "cleaver"]);
        let balance = g.credits[1];
        fire(&mut g);
        assert_eq!(g.phase, Phase::Damage);
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(g.credits[1], balance + 2);
        assert_eq!(g.phase, Phase::EncounterChoice);
        g.apply(menu(&g)[0]).unwrap();
        assert!(g.run.is_none() && g.winner.is_none());
        assert_eq!(g.samples.unwrap(), [2, 1]);
    }

    #[test]
    fn karuna_pauses_between_hits_and_lethal_damage_preserves_grip_and_rng() {
        let mut g = encounter("karuna", &["cleaver", "mayfly", "sure_gamble"]);
        let mut expected = g.deal.runner.hand.clone();
        let mut chance = g.deal.chance.clone();
        let lost = [
            expected.remove(chance.random(3)),
            expected.remove(chance.random(2)),
        ];
        fire(&mut g);
        assert_eq!(g.discard[1], lost);
        assert_eq!(focus(&g)["subs"], json!([[0, 1], [0, 0]]));
        assert_eq!(
            menu(&g).iter().map(|a| a.answer).collect::<Vec<_>>(),
            [Some(true), Some(false)]
        );
        let mut jack = g.clone();
        jack.apply(menu(&jack)[0]).unwrap();
        assert!(jack.run.is_none() && jack.winner.is_none());
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!((g.winner, g.reason), (Some(Side::Corp), Some("flatline")));
        assert_eq!(g.deal.runner.hand, expected);
        assert_eq!(g.samples.unwrap(), [3, 2]);
        assert_eq!(g.deal.chance.counter(), chance.counter());
    }

    #[test]
    fn diviner_checks_the_lost_cards_cost_and_tithe_skips_broken_rows() {
        for (name, phase) in [
            ("sure_gamble", Phase::Response),
            ("jailbreak", Phase::Movement),
        ] {
            let mut g = encounter("diviner", &[name]);
            fire(&mut g);
            assert_eq!(g.phase, phase);
            assert_eq!(g.samples.unwrap(), [1]);
        }
        let mut g = encounter("tithe", &[]);
        current_mut(&mut g).broken = 1;
        let balance = g.credits[0];
        fire(&mut g);
        assert_eq!(g.credits[0], balance + 1);
        assert_eq!(focus(&g)["subs"], json!([[1, 0], [0, 1]]));
    }

    #[test]
    fn funhouse_offers_a_tag_before_priority_and_then_all_affordable_payment_splits() {
        let mut g = encounter("funhouse", &[]);
        g.credits[1] = 2;
        g.resolving = Some(id("overclock").unwrap());
        g.run.as_mut().unwrap().credits = 5;
        let mut leave = g.clone();
        leave.apply(menu(&leave)[0]).unwrap();
        assert!(leave.run.is_none());
        assert_eq!(leave.tags, 0);
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(g.tags, 1);
        fire(&mut g);
        assert_eq!(menu(&g)[1].credit_cost, Some(4));
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(focus(&g), json!({"id":"overclock","counters":{"credit":5}}));
        assert_eq!(
            menu(&g).iter().map(|a| a.contribution).collect::<Vec<_>>(),
            [Some(4), Some(3), Some(2)]
        );
        g.apply(menu(&g)[1]).unwrap();
        assert_eq!(
            (g.credits[1], g.run.as_ref().unwrap().credits, g.tags),
            (1, 2, 1)
        );
        assert_eq!(g.phase, Phase::Movement);
    }

    #[test]
    fn bran_can_replace_itself_from_archives_without_firing_its_remaining_rows() {
        let mut g = begin(equipped("bran_1_0", &["unity"]));
        let strength = crate::breakers::strength(&g, 0);
        current_mut(&mut g).boosts = vec![4];
        g.deal.corp.hand = vec![id("hedge_fund").unwrap(), id("whitespace").unwrap()];
        g.archive(id("palisade").unwrap(), false);
        let balance = g.credits[0];
        fire(&mut g);
        assert_eq!((g.side, g.phase), (Side::Corp, Phase::EncounterChoice));
        let choices = menu(&g);
        assert_eq!(choices.len(), 3);
        assert_eq!(
            (choices[0].hand, choices[1].archives, choices[2].mode),
            (Some(1), Some(0), Some("decline"))
        );
        let mut keep = g.clone();
        current_mut(&mut keep).broken = 0b110;
        keep.apply(choices[0]).unwrap();
        keep.apply(menu(&keep)[1]).unwrap();
        assert_eq!(current(&keep).site, ("hq", true, 1));
        assert_eq!(focus(&keep)["subs"], json!([[0, 1], [1, 0], [1, 0]]));
        g.apply(choices[1]).unwrap();
        assert_eq!(pending_id(&g), Some(id("palisade").unwrap()));
        assert_eq!(focus(&g), json!({"id":"palisade","facedown":true}));
        g.apply(menu(&g)[0]).unwrap();
        assert_eq!(
            (g.phase, g.side, g.credits[0]),
            (Phase::Movement, Side::Runner, balance)
        );
        assert_eq!(g.run.as_ref().unwrap().position, 2);
        assert!(g.run.as_ref().unwrap().displaced_boosts.is_empty());
        assert_eq!(crate::breakers::strength(&g, 0), strength);
        assert_eq!(g.discard[0], [id("bran_1_0").unwrap()]);
        assert_eq!(g.archives_public, [true]);
        assert_eq!(pending_id(&g), None);
        for _ in 0..5 {
            pass(&mut g)
        }
        assert_eq!(
            (g.phase, g.run.as_ref().unwrap().position),
            (Phase::ApproachIce, 1)
        );
        pass(&mut g);
        assert_eq!(menu(&g)[0].id, Some(id("palisade").unwrap()));
    }
}
