//! Printed instructions that can fire without entering their source ice.
//! The caller owns the row cursor and any firing reactions. Resolving one
//! borrowed row never moves or marks the cursor on that second piece of ice.
use super::*;
use crate::rig::{Stop, credits};

type Result<T = ()> = std::result::Result<T, &'static str>;

/// Resolve an encounter-menu index before paying any cost that can remove
/// the ice. Only the middle section uses the ice's own numbering.
pub(super) enum Position {
    StickAndPoke,
    Base(u8),
    Thunderbolt,
}

pub(super) fn position(e: &Encounter, index: u8) -> Result<Position> {
    if index >= e.count || e.before.saturating_add(e.after) > e.count {
        return Err("Invalid encounter subroutine position");
    }
    Ok(if index < e.before {
        Position::StickAndPoke
    } else if index >= e.count - e.after {
        Position::Thunderbolt
    } else {
        Position::Base(index - e.before)
    })
}

/// Damage may suspend this instruction. The draw belongs to the row,
/// including if the Runner prevents all damage, but not after a flatline.
pub(super) fn stick_and_poke(g: &mut Game, detached: bool) -> Result {
    if take(g, 1, false, Side::Corp, Resume::StickAndPoke { detached })? {
        return Ok(());
    }
    draw_after_damage(g, detached)
}

pub(super) fn draw_after_damage(g: &mut Game, detached: bool) -> Result {
    let finish = if detached {
        super::after_removal
    } else {
        super::resolve
    };
    crate::rig::draw::then(g, 1, Phase::EncounterIce, finish)
}

pub(crate) fn zato_stick_and_poke(g: &mut Game) -> Result {
    let run = g.run.as_mut().ok_or("Missing run after Zato trash")?;
    if run.encounter.is_some() {
        return Err("Unsupported nested Zato instruction");
    }
    run.fired_subroutine = true;
    g.side = Side::Runner;
    stick_and_poke(g, true)
}

/// Context-independent instructions can survive the loss of the source.
/// Their only continuation is the caller's end-run interrupt, if requested.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Arrow {
    End,
    EndAtMost(i16),
    Transfer(i16, i16),
    LoseClick,
    GainAndEnd(i16),
    EndIfTagged,
    EndIfAhead,
    EndIfLargerHand,
    GainPerTag,
    Threat(u8),
    LockAccess,
}

impl Arrow {
    pub(crate) fn printed(name: &str, row: u8) -> Option<Self> {
        #[cfg(feature = "catalog-probe")]
        if let Some(sub) = crate::catalog_probe::sub(name, row) {
            use crate::catalog_probe::Sub;
            return match sub {
                Sub::EndRun => Some(Self::End),
                Sub::LoseClick => Some(Self::LoseClick),
                Sub::TrashProgram | Sub::ReturnToGrip => None,
            };
        }
        Some(match (name, row) {
            (
                "palisade" | "ping" | "reverb" | "kessleroid" | "flyswatter" | "tatu_bola"
                | "hafrun" | "descent",
                _,
            )
            | ("mestnichestvo" | "capacitor" | "hagen" | "ivik" | "akhet", 1)
            | ("sandstone", 0)
            | ("bran_1_0" | "pharos" | "tocsin", 1 | 2)
            | ("maskirovka" | "afshar" | "hakarl_1_0" | "scatter_field", 1)
            | ("sleipnir" | "m_i_c", 2)
            | ("starlit_knight", 2..)
            | ("ablative_barrier" | "klevetnik", 0)
            | ("biawak" | "tyr", 2)
            | ("ansel_2_0", 3)
            | ("knowledge_seeker", 2)
            | ("logjam", 1 | 2)
            | ("echo", _) => Self::End,
            ("vertigo", 0) | ("m_i_c", 0 | 1) => Self::LoseClick,
            ("logjam", 0) => Self::GainAndEnd(2),
            ("tree_line", 0) => Self::GainAndEnd(1),
            ("lamplighter", 1) => Self::EndIfTagged,
            ("valentao", 2) => Self::EndIfAhead,
            ("piranhas", 2) => Self::EndIfLargerHand,
            ("capacitor", 0) => Self::GainPerTag,
            ("ansel_1_0", 2) => Self::LockAccess,
            ("n_pot", n) => Self::Threat(n),
            ("vampyronassa", 1) | ("valentao" | "maskirovka", 0) => Self::Transfer(2, 0),
            ("vampyronassa" | "afshar" | "tocsin", 0) | ("valentao" | "syailendra", 1) => {
                Self::Transfer(0, 2)
            }
            ("seraph" | "mestnichestvo" | "whitespace", 0) => Self::Transfer(0, 3),
            ("anvil", 0) => Self::Transfer(1, 1),
            ("rime" | "virtual_service_agent", 0) => Self::Transfer(0, 1),
            ("whitespace", 1) => Self::EndAtMost(6),
            ("tithe", 1) => Self::Transfer(1, 0),
            _ => return None,
        })
    }

    pub(crate) fn fire(self, g: &mut Game) -> bool {
        if let Some(run) = &mut g.run {
            run.fired_subroutine = true;
        }
        match self {
            Self::End => true,
            Self::EndAtMost(limit) => g.credits[1] <= limit,
            Self::LoseClick => {
                g.clicks[1] = g.clicks[1].saturating_sub(1);
                false
            }
            Self::GainAndEnd(n) => {
                g.credits[0] += n;
                true
            }
            Self::EndIfTagged => g.tags > 0,
            Self::EndIfAhead => g.credits[0] > g.credits[1],
            Self::EndIfLargerHand => g.deal.corp.hand.len() > g.deal.runner.hand.len(),
            Self::GainPerTag => {
                g.credits[0] += i16::from(g.tags);
                false
            }
            Self::Threat(n) => g.points.iter().any(|&x| x >= i16::from(n) * 2),
            Self::LockAccess => {
                // The restriction belongs to the run, even if the firing
                // card is in Archives. Outside a run it has no effect.
                if let Some(run) = &mut g.run {
                    run.access_lock = true;
                }
                false
            }
            Self::Transfer(income, loss) => {
                g.credits[0] += income;
                if loss > 0 {
                    crate::rig::credits::corp_loss(g, loss);
                }
                false
            }
        }
    }
}

/// Fixed packets use the same prevention and reaction windows whether
/// fired by an encounter or a standalone effect. The caller supplies the
/// damage continuation. Tag windows resume through identity::after_tag.
pub(crate) enum Packet {
    Tags(u8),
    Net(usize),
    Core(usize),
}

impl Packet {
    /// Without a run, Diviner's conditional end-run request is inert and
    /// Karunā skips the optional jack-out. Both still deal ordinary net
    /// damage, including prevention and reactions. Keep these first rows
    /// out of `printed`: even detached ice can fire during a run.
    pub(crate) fn outside_run(name: &str, row: u8) -> Option<Self> {
        match (name, row) {
            ("diviner", 0) => Some(Self::Net(1)),
            ("karuna", 0) => Some(Self::Net(2)),
            _ => Self::printed(name, row),
        }
    }

    pub(crate) fn printed(name: &str, row: u8) -> Option<Self> {
        Some(match (name, row) {
            (
                "unsmiling_tsarevna" | "jaguarundi" | "hammer" | "pharos" | "doomscroll"
                | "vasilisa",
                0,
            )
            | ("starlit_knight", 0 | 1)
            | ("f2p", 1)
            | ("seraph", 2) => Self::Tags(1),
            ("cloud_eater", 1) => Self::Tags(2),
            ("bathynomus", 0) | ("cloud_eater", 2) => Self::Net(3),
            ("doomscroll" | "piranhas", 1)
            | ("anemone" | "tithe", 0)
            | ("syailendra", 2)
            | ("phoneutria", _) => Self::Net(1),
            ("unsmiling_tsarevna" | "seraph" | "karuna", 1)
            | ("boto" | "ivik" | "lionsmane", 0)
            | ("empiricist" | "vampyronassa", 2) => Self::Net(2),
            ("bloop" | "hakarl_1_0", 0) | ("bumi_1_0", 1) => Self::Core(1),
            ("tyr", 0) => Self::Core(2),
            _ => return None,
        })
    }

    /// True when the caller must stop for a prompt or a flatline.
    pub(crate) fn fire(self, g: &mut Game, resume: Resume) -> Result<bool> {
        match self {
            Self::Tags(n) => crate::identity::take_tags(g, n),
            Self::Net(n) => take(g, n, false, Side::Corp, resume),
            Self::Core(n) => take(g, n, true, Side::Corp, resume),
        }
    }
}

/// The instruction selects the printed restriction. Targets are looked up
/// when it actually fires, after any reactions to losing its source.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Trash {
    Any,
    RunnerAny,
    Program,
    ProgramOrEnd,
    Hardware,
    NonSpecialist,
    ResourceOrHardware,
}

pub(crate) enum TrashAction {
    End,
    Choose(Trash),
    Target(usize),
}

impl Trash {
    /// The instruction determines who chooses and trashes the card, even
    /// if the source has left play or a different ice fired its row.
    pub(crate) fn side(self) -> Side {
        match self {
            Self::RunnerAny => Side::Runner,
            _ => Side::Corp,
        }
    }

    pub(super) fn trash(self, g: &mut Game, slot: usize) -> Result {
        match self.side() {
            Side::Runner => {
                crate::rig::runner_trash(g, slot);
                Ok(())
            }
            Side::Corp => crate::servers::roots::corp_trash(g, slot),
        }
    }

    /// Without an encounter cursor the caller supplies the rest of the row.
    /// Keep its window through any MU deficit and nested trash listeners.
    pub(crate) fn standalone(
        self,
        g: &mut Game,
        slot: usize,
        then: fn(&mut Game) -> Result,
    ) -> Result {
        match self.side() {
            Side::Corp => crate::servers::roots::utility::effect_trash(g, &[slot], then),
            Side::Runner => {
                crate::rig::runner_trash(g, slot);
                let window = crate::reactions::Window::nested(g, "trash", Phase::Trigger, then);
                crate::rig::resolve_removals(g, window)
            }
        }
    }

    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        if matches!(self, Self::ProgramOrEnd) {
            out.extend(["end", "trash"].map(|mode| Action {
                kind: "choice",
                mode: Some(mode),
                purpose: Some("mode"),
                ..Action::default()
            }));
        } else {
            out.extend(self.targets(g));
        }
    }

    /// Each caller validates the menu and owns the continuation of an end-run
    /// request. Outside a run it is still a legal choice, but has no effect.
    pub(crate) fn answer(self, a: Action) -> Result<TrashAction> {
        match (self, a.mode, a.rig) {
            (Self::ProgramOrEnd, Some("end"), None) => Ok(TrashAction::End),
            (Self::ProgramOrEnd, Some("trash"), None) => Ok(TrashAction::Choose(Self::Program)),
            (Self::ProgramOrEnd, _, _) => Err("Invalid trash or end-run choice"),
            (_, None, Some(slot)) => Ok(TrashAction::Target(slot)),
            _ => Err("Missing trash target"),
        }
    }

    pub(crate) fn targets(self, g: &Game) -> impl Iterator<Item = Action> + '_ {
        g.rig.pieces.iter().enumerate().filter_map(move |(i, p)| {
            let kind = card(p.id).kind;
            let legal = match self {
                Self::Any | Self::RunnerAny => true,
                Self::Program | Self::ProgramOrEnd => kind == Kind::Program,
                Self::Hardware => kind == Kind::Hardware,
                Self::NonSpecialist => {
                    kind == Kind::Program
                        && !["fracter", "killer", "decoder"]
                            .iter()
                            .any(|s| subtype(p.id, s))
                }
                Self::ResourceOrHardware => matches!(kind, Kind::Resource | Kind::Hardware),
            };
            legal.then_some(Action {
                kind: "select",
                id: Some(p.id),
                rig: Some(i),
                purpose: Some("trash"),
                ..Default::default()
            })
        })
    }
}

pub(crate) fn can_install(g: &Game) -> bool {
    g.deal
        .corp
        .hand
        .iter()
        .chain(&g.discard[0])
        .any(|&id| crate::servers::can_install(g, id))
}

pub(crate) fn install_options(g: &Game, name: &str, out: &mut Vec<Action>) {
    let mut pick = Action {
        kind: "select",
        ..Default::default()
    };
    pick.purpose = Some("install");
    let ice_only = matches!(name, "mycoweb" | "tributary");
    let eligible = |id| {
        if ice_only {
            card(id).kind == Kind::Ice
        } else {
            crate::servers::can_install(g, id)
        }
    };
    if ice_only {
        pick.credit_cost = Some(0);
    }
    // Drafter defers the ice price until the server is chosen.
    // Mycoweb and Tributary explicitly quote zero at selection.
    for (i, &id) in g.deal.corp.hand.iter().enumerate() {
        if name != "mycoweb" && eligible(id) {
            out.push(Action {
                id: Some(id),
                hand: Some(i),
                ..pick
            });
        }
    }
    if !matches!(name, "scatter_field" | "tributary") {
        for (i, &id) in g.discard[0].iter().enumerate() {
            if eligible(id) {
                out.push(Action {
                    id: Some(id),
                    archives: Some(i),
                    ..pick
                });
            }
        }
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        purpose: pick.purpose,
        ..Default::default()
    });
}

pub(crate) fn install_focus(g: &Game, id: CardId, archives: Option<usize>) -> Value {
    let mut face = json!({"id":card(id).id});
    if archives.is_some_and(|i| !g.archives_public[i]) {
        face["facedown"] = json!(true);
    }
    if let Some(n) = crate::servers::requirement(g, id) {
        face["advancement"] = json!(n);
    }
    face
}

pub(crate) fn install_free(name: &str) -> bool {
    matches!(name, "drafter" | "mycoweb" | "tributary")
}

pub(crate) fn install_destinations(g: &Game, name: &str, id: CardId, out: &mut Vec<Action>) {
    let start = out.len();
    let base = Action {
        kind: "choice",
        purpose: Some("install"),
        id: Some(id),
        ..Action::default()
    };
    crate::servers::quotes(g, base, out);
    if name == "tributary" {
        out.retain(|a| a.server != Some(current(g).site.0));
    }
    for a in &mut out[start..] {
        a.id = None;
        if install_free(name) {
            a.credit_cost = Some(0);
        }
    }
}

/// These prompts can use either an installed ice or a detached public face.
/// Losing the physical card while paying Zato cannot erase the chosen row.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Prompt {
    Install,
    InstallInward,
    Advance,
    Trash(Trash),
    Draw(Draw),
    Trace(u8),
    Toll(Toll),
    Recycle,
    #[cfg(feature = "catalog-probe")]
    Bounce,
}

impl Prompt {
    pub(crate) fn printed(name: &str, i: u8) -> Option<Self> {
        #[cfg(feature = "catalog-probe")]
        if let Some(sub) = crate::catalog_probe::sub(name, i) {
            use crate::catalog_probe::Sub;
            return match sub {
                Sub::TrashProgram => Some(Self::Trash(Trash::Program)),
                Sub::ReturnToGrip => Some(Self::Bounce),
                Sub::EndRun | Sub::LoseClick => None,
            };
        }
        Some(match (name, i) {
            #[cfg(feature = "catalog-probe")]
            ("f2p", 0) | ("lethe", 1) => Self::Bounce,
            ("bran_1_0", 0) => Self::InstallInward,
            ("ansel_1_0" | "drafter", 1) | ("ansel_2_0", 2) => Self::Install,
            ("syailendra", 0) => Self::Advance,
            ("anvil", 1) => Self::Trash(Trash::RunnerAny),
            ("ballista", 0) => Self::Trash(Trash::ProgramOrEnd),
            ("bumi_1_0", 0) | ("stavka", 0 | 1) | ("bloop", 1 | 2) => Self::Trash(Trash::Program),
            ("hagen", 0) | ("hammer", 2) => Self::Trash(Trash::NonSpecialist),
            ("hammer", 1) => Self::Trash(Trash::ResourceOrHardware),
            ("ansel_1_0" | "ansel_2_0" | "trebuchet" | "cloud_eater", 0) => Self::Trash(Trash::Any),
            ("flywheel", 0 | 1) => Self::Draw(Draw::WithCredit),
            ("sleipnir" | "piranhas", 0) => Self::Draw(Draw::Optional(1)),
            ("sleipnir", 1) => Self::Recycle,
            ("unsmiling_tsarevna", 2) => Self::Draw(Draw::Optional(2)),
            ("vampyronassa", 3) => Self::Draw(Draw::UpToTwo),
            ("winchester", 0..=2) | ("trebuchet", 1) => Self::Trace(i),
            ("event_horizon", 0) => Self::Toll(Toll::TrashProgram),
            ("event_horizon", 1) | ("grubber" | "gold_farmer", 0 | 1) => Self::Toll(Toll::End(3)),
            ("loot_box", 0) => Self::Toll(Toll::End(2)),
            ("paywall", 0) => Self::Toll(Toll::End(1)),
            _ => return None,
        })
    }
}

/// The Corp chooses in installation order. A return carries no trash
/// purpose and the target stays out of the heap.
pub(crate) fn bounce_options(g: &Game, out: &mut Vec<Action>) {
    out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
        kind: "select",
        rig: Some(i),
        id: Some(p.id),
        ..Default::default()
    }));
}

#[cfg(feature = "catalog-probe")]
pub(crate) fn standalone_bounce(g: &mut Game, a: Action, then: fn(&mut Game) -> Result) -> Result {
    let slot = a.rig.ok_or("Missing return target")?;
    crate::rig::hosts::return_to_grip(g, slot)?;
    // Removing a host may trash hosted events or leave the Runner over MU.
    let window = crate::reactions::Window::nested(g, "trash", Phase::Trigger, then);
    crate::rig::resolve_removals(g, window)
}

pub(crate) fn can_advance(g: &Game) -> bool {
    g.servers
        .iter()
        .any(|s| s.ice.iter().chain(&s.root).any(crate::servers::advanceable))
}

/// The source ice owns the choice even when another card fires the row.
/// Akhet requires any installed card. The other prompts are optional
/// and restricted to advanceable Corp cards, in server order.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Advance {
    Optional,
    PayOne,
    Any,
}

impl Advance {
    pub(crate) fn options(self, g: &Game, out: &mut Vec<Action>) {
        let akhet = matches!(self, Self::Any);
        let pick = Action {
            kind: "select",
            purpose: Some("advance"),
            ..Default::default()
        };
        for s in g.servers.iter() {
            for (ice, row) in [(true, &s.ice), (false, &s.root)] {
                for (i, p) in row.iter().enumerate() {
                    if akhet || crate::servers::advanceable(p) {
                        out.push(Action {
                            id: Some(p.id),
                            site: Some((s.id, ice, i)),
                            ..pick
                        });
                    }
                }
            }
        }
        if akhet {
            out.extend(g.rig.pieces.iter().enumerate().map(|(i, p)| Action {
                rig: Some(i),
                id: Some(p.id),
                ..pick
            }));
        } else {
            out.push(Action {
                kind: "choice",
                mode: Some("decline"),
                ..pick
            });
        }
    }

    pub(crate) fn resolve(self, g: &mut Game, a: Action) -> Result {
        if let Some(site) = a.site {
            if matches!(self, Self::PayOne) {
                g.credits[0] -= 1;
            }
            place_advancement(g, site)?;
        } else if let Some(i) = a.rig {
            let p = &mut g.rig.pieces[i];
            p.advancement = p.advancement.checked_add(1).ok_or("Too many counters")?;
        }
        Ok(())
    }
}

/// A row can fire on its own ice, be copied by a different ice, or
/// survive the trash of its source. Resolve the selected physical card
/// from the live piles in all three cases, including a newly trashed copy.
pub(crate) fn can_recycle(g: &Game) -> bool {
    !g.deal.corp.hand.is_empty() || !g.discard[0].is_empty()
}

pub(crate) fn recycle_options(g: &Game, out: &mut Vec<Action>) {
    let pick = Action {
        kind: "select",
        purpose: Some("recycle"),
        ..Action::default()
    };
    for (archives, pile) in [(false, &g.deal.corp.hand), (true, &g.discard[0])] {
        for (i, &id) in pile.iter().enumerate() {
            out.push(Action {
                id: Some(id),
                hand: (!archives).then_some(i),
                archives: archives.then_some(i),
                ..pick
            });
        }
    }
    out.push(Action {
        kind: "choice",
        mode: Some("decline"),
        ..pick
    });
}

pub(crate) fn recycle(g: &mut Game, a: Action) -> Result {
    use crate::run::AccessLocation;
    if a.mode == Some("decline") {
        return Ok(());
    }
    let id = match (a.hand, a.archives) {
        (Some(i), None) if g.deal.corp.hand.get(i).copied() == a.id && a.id.is_some() => {
            if let Some(r) = &mut g.run {
                r.move_access(AccessLocation::Hq(i), AccessLocation::Rd(0));
                r.leave_hq(&[i]);
            }
            g.deal.corp.hand.remove(i)
        }
        (None, Some(i)) if g.discard[0].get(i).copied() == a.id && a.id.is_some() => {
            if let Some(r) = &mut g.run {
                r.move_access(AccessLocation::Archives(i), AccessLocation::Rd(0));
            }
            let id = g.discard[0].remove(i);
            g.reactions
                .remove_archive(&mut g.archives_public, g.run.as_mut(), i);
            id
        }
        _ => return Err("Invalid recycle target"),
    };
    g.deal.corp.deck.insert(0, id);
    crate::run::shuffle_rd(g);
    Ok(())
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Draw {
    Optional(usize),
    WithCredit,
    UpToTwo,
}

impl Draw {
    pub(crate) fn begin(self, g: &mut Game) {
        if matches!(self, Self::WithCredit) {
            g.credits[0] += 1;
        }
    }

    pub(crate) fn options(self, out: &mut Vec<Action>) {
        let choice = Action {
            kind: "choice",
            purpose: Some("draw"),
            ..Default::default()
        };
        if matches!(self, Self::UpToTwo) {
            out.extend((0..=2).map(|n| Action {
                contribution: Some(n),
                ..choice
            }));
        } else {
            out.extend([true, false].map(|answer| Action {
                answer: Some(answer),
                ..choice
            }));
        }
    }

    pub(crate) fn resolve(self, g: &mut Game, a: Action) -> bool {
        let count = match self {
            Self::Optional(n) => n,
            Self::WithCredit => 1,
            Self::UpToTwo => a.contribution.unwrap() as usize,
        };
        a.answer == Some(false) || crate::effects::draw_corp(g, count)
    }
}

/// The printed price and consequence survive the loss of the source.
/// Its caller owns both the payment receipts and the end-run continuation.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Toll {
    End(i16),
    TrashProgram,
}

impl Toll {
    pub(crate) fn cost(self) -> i16 {
        match self {
            Self::End(n) => n,
            Self::TrashProgram => 3,
        }
    }

    pub(crate) fn options(self, out: &mut Vec<Action>) {
        out.extend(["pay", "resolve"].map(|mode| Action {
            kind: "choice",
            mode: Some(mode),
            purpose: Some("mode"),
            credit_cost: (mode == "pay").then_some(self.cost()),
            ..Default::default()
        }));
    }
}

/// An ice-specific prohibition only protects against that ice's own rows.
/// A prevented standalone stop still returns to the interrupted encounter.
pub(super) fn stop(g: &Game, site: Site) -> Stop {
    if current(g).site == site {
        Stop::Fire
    } else {
        Stop::Borrowed
    }
}

pub(super) fn resolve_toll(g: &mut Game, site: Site, toll: Toll) -> Result<bool> {
    if matches!(toll, Toll::End(_)) {
        stop(g, site).attempt(g)?;
    } else if g.rig.has_kind(Kind::Program) {
        ask(g, Pending::Trash(site, Trash::Program))?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

/// Fire one installed instruction. The source is used for targeting and
/// projection, while the *current encounter* remains the continuation.
/// True transfers control to a prompt, run stop, or another continuation.
pub(super) fn fire(g: &mut Game, site: Site, index: u8) -> Result<bool> {
    let ice = g.servers.get(site).ok_or("Missing firing ice")?.id;
    let name = card(ice).id.as_str();
    if let Some(arrow) = Arrow::printed(name, index) {
        if arrow.fire(g) {
            stop(g, site).attempt(g)?;
            return Ok(true);
        }
        return Ok(false);
    }
    if let Some(prompt) = Prompt::printed(name, index) {
        match prompt {
            #[cfg(feature = "catalog-probe")]
            Prompt::Bounce => return bounce(g, site),
            Prompt::Advance => ask(g, Pending::Advance(site, Advance::Optional))?,
            Prompt::Install if can_install(g) => ask(g, Pending::Install(site))?,
            Prompt::Install => return Ok(false),
            Prompt::InstallInward => {
                // The replacement prompt currently binds to the encounter.
                // A borrowed installed row would require its own source site.
                if site != current(g).site {
                    return Err("Unsupported borrowed inward install");
                }
                if !g
                    .deal
                    .corp
                    .hand
                    .iter()
                    .chain(&g.discard[0])
                    .any(|&id| card(id).kind == Kind::Ice)
                {
                    return Ok(false);
                }
                g.side = Side::Corp;
                g.phase = Phase::EncounterChoice;
            }
            Prompt::Trash(target) if target.targets(g).next().is_some() => {
                ask(g, Pending::Trash(site, target))?;
                g.side = target.side();
            }
            Prompt::Trash(Trash::ProgramOrEnd) => stop(g, site).attempt(g)?,
            Prompt::Trash(_) => return Ok(false),
            Prompt::Draw(kind) => {
                kind.begin(g);
                ask(g, Pending::Draw(site, kind))?;
            }
            Prompt::Trace(i) => trace::start(g, site, i)?,
            Prompt::Recycle if can_recycle(g) => ask(g, Pending::Recycle(site))?,
            Prompt::Recycle => return Ok(false),
            Prompt::Toll(toll) => {
                if credits::money(g, credits::Purpose::Other) < toll.cost() {
                    return resolve_toll(g, site, toll);
                }
                ask(g, Pending::Toll(site, toll))?;
                g.side = Side::Runner;
            }
        }
        return Ok(true);
    }
    if let Some(packet) = Packet::printed(name, index) {
        return packet.fire(g, Resume::Fired);
    }
    let pending = match (name, index) {
        ("mycoweb", _) => return mycoweb::begin(g, site, index),
        ("boto", 1 | 2) => {
            if g.deal.corp.hand.is_empty() {
                return Ok(false);
            }
            Pending::Boto(site)
        }
        ("knowledge_seeker", 0) => {
            *g.servers
                .get_mut(site)
                .unwrap()
                .extra
                .virus
                .get_or_insert(0) += 1;
            return Ok(false);
        }
        ("knowledge_seeker", 1) => match g.deal.corp.deck.len() {
            0 => return Ok(false),
            1 => {
                // Even a forced order moves the card back to R&D with a fresh UID.
                g.run.as_mut().unwrap().reorder_rd(&[0]);
                return Ok(false);
            }
            _ => Pending::Arrange {
                site,
                order: [0; 4],
                used: 0,
            },
        },
        ("drafter", 0) => {
            if g.discard[0].is_empty() {
                return Ok(false);
            }
            Pending::Recover(site)
        }
        ("karuna", 0) => {
            // The same target owns the jack-out choice across damage
            // prevention and all reactions to cards trashed from grip.
            let suspended = take(g, 2, false, Side::Corp, Resume::Karuna)?;
            if g.winner.is_none() {
                current_mut(g).pending = Pending::JackOut(site);
                if !suspended {
                    g.phase = Phase::EncounterChoice;
                }
            }
            return Ok(true);
        }
        _ => return Err("Unsupported ice subroutine"),
    };
    ask(g, pending)?;
    Ok(true)
}
