//! Corp installs, replacements and the free installs they can create. Match the
//! sources once, before either side answers. A Teia's target list, however,
//! belongs to the moment its ability fires, after any earlier Grid draw.
use super::*;
use crate::reactions::{Install, InstallZone, on_install, triggers};
use std::num::NonZeroU32;

type Result = std::result::Result<(), &'static str>;

/// Reserve the unused discount, not a price. A nested install can change
/// both the available credits and the modifiers before the rez.
#[derive(Clone, Copy, Debug)]
pub(crate) enum SplitRez {
    Reanimation(i16),
    Tucana(i16),
}

impl SplitRez {
    fn offer(self, g: &mut Game, site: Site) -> Result {
        use crate::approach::payment::Caller;
        let (caller, remaining) = match self {
            Self::Reanimation(n) => (Caller::Reanimation, n),
            Self::Tucana(n) => (Caller::Tucana, n),
        };
        let id = g.servers.get(site).ok_or("Lost split installation")?.id;
        // The install-and-rez question precedes canRez, even if no
        // harmonic is active or the Corp cannot afford the quoted fee.
        let printed = !crate::rig::hosts::suppressed(g, site);
        let additional =
            printed && matches!(card(id).id.as_str(), "piranhas" | "valentao" | "bloop");
        let vovo = roots::vovo_discount(g, site.0, true);
        let cost = installed_ice_fee(g, site, -remaining - vovo);
        if additional {
            roots::utility::confirm_ice(g, site, caller, cost);
            return Ok(());
        }
        let Some(cost) = cost else {
            return caller.reveal(g, site, false);
        };
        if printed && card(id).id == "biawak" && crate::corp::can_forfeit(g) {
            roots::utility::biawak(g, site, cost, caller);
            return Ok(());
        }
        crate::approach::fund_rez(g, site, cost, crate::approach::RezCost::Automatic(caller))
    }
}

/// CR 7.4.6a suspends the installation before the reactions are matched.
/// This can be a child (e.g. A Teia's bonus), not the steal's own install.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Inclusion {
    pub(super) target: NonZeroU32,
    pub(super) from_hq: bool,
    pub(super) after: AfterInstall,
}

/// Resolve the Runner's installation listeners before the next instruction.
/// An Ob search can itself interrupt a run or a simultaneous trash order.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AfterInstall {
    Action,
    Bonus,
    Split(SplitRez, NonZeroU32),
    Mercia(NonZeroU32, NonZeroU32),
    Agenda(crate::corp::agendas::Placement, std::num::NonZeroU32),
    Swap(AfterSwap),
    Operation(std::num::NonZeroU32),
    Eminent(std::num::NonZeroU32),
    Chain(CardId, u8),
    Approach,
    Encounter,
    Detached(Phase),
    Rez(Phase),
    Ob(crate::identity::ob::Offer, std::num::NonZeroU32),
    Synapse(crate::identity::synapse::Resume),
    Warm(roots::turn::warm::SourceCard, std::num::NonZeroU32),
    Vaporframe(Phase),
}

impl AfterInstall {
    pub(crate) fn begin(self, g: &mut Game) -> Result {
        let mut window = Window::install(self);
        crate::rig::resources::match_shelter(g, &mut window)?;
        window.start(g)
    }

    pub(crate) fn phase(self) -> Phase {
        match self {
            Self::Action
            | Self::Bonus
            | Self::Mercia(..)
            | Self::Agenda(..)
            | Self::Operation(_)
            | Self::Eminent(_)
            | Self::Chain(..) => Phase::Response,
            Self::Approach => Phase::ApproachIce,
            Self::Split(SplitRez::Reanimation(_), _) => Phase::Effect,
            Self::Split(SplitRez::Tucana(_), _) => Phase::Agenda,
            Self::Swap(next) => next.phase(),
            Self::Encounter => Phase::EncounterIce,
            Self::Detached(phase) => phase,
            Self::Rez(parent) => parent,
            Self::Ob(offer, _) => offer.timing.resume,
            Self::Synapse(resume) => resume.phase(),
            Self::Warm(..) => Phase::Start,
            Self::Vaporframe(parent) => parent,
        }
    }

    pub(crate) fn run_phase(self) -> &'static str {
        match self {
            Self::Ob(offer, _) => offer.run_phase(),
            Self::Swap(AfterSwap::Yagi(_, timing)) => timing.run_phase(),
            Self::Synapse(resume) => resume.run_phase(),
            // Within a run an agenda placement interrupts access. Response
            // is the internal return phase, not a run timing point.
            Self::Agenda(..)
            | Self::Vaporframe(Phase::AccessChoice)
            | Self::Rez(Phase::Agenda)
            | Self::Split(SplitRez::Tucana(_), _) => "breach",
            _ => self.phase().name(),
        }
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result {
        g.side = Side::Corp;
        g.phase = self.phase();
        match self {
            Self::Action | Self::Approach => Ok(()),
            Self::Bonus | Self::Vaporframe(_) => reactions::resume(g),
            Self::Split(parent, target) => {
                let site = reactions::installed_site(g, target).ok_or("Lost split installation")?;
                parent.offer(g, site)
            }
            Self::Mercia(source, target) => {
                // A Teia can replace Mercia itself in the other remote.
                if let Some(site) = reactions::installed_site(g, source)
                    && let Some((server, _, _)) = reactions::installed_site(g, target)
                    && site.0 != server
                {
                    let upgrade = g.servers.remove_root(site, true);
                    g.servers
                        .sites
                        .iter_mut()
                        .find(|s| s.id == server)
                        .ok_or("Lost Mercia destination")?
                        .root
                        .push(upgrade);
                }
                reactions::resume(g)
            }
            Self::Warm(source, target) => roots::turn::warm::complete(g, source, target),
            Self::Agenda(parent, instance) => parent.resume(g, instance),
            Self::Swap(next) => next.resume(g),
            Self::Chain(source, count) => {
                roots::humanoid::offer(g, source, count);
                Ok(())
            }
            Self::Operation(instance) => {
                // Another listener can install elsewhere before returning.
                let site =
                    reactions::installed_site(g, instance).ok_or("Lost operation install")?;
                crate::effects::operations::installed(g, site)
            }
            Self::Eminent(instance) => {
                let site =
                    reactions::installed_site(g, instance).ok_or("Lost Eminent Domain install")?;
                crate::effects::expend::after_eminent(g, site)
            }
            Self::Encounter => crate::encounter::resume_after_ice_change(g),
            Self::Detached(phase) => roots::detached::finish(g, phase),
            Self::Rez(_) => crate::approach::finish_ice_prompt(g),
            Self::Synapse(resume) => resume.finish(g),
            Self::Ob(offer, target) => {
                let Some(site) = reactions::installed_site(g, target) else {
                    return crate::identity::ob::resume(g, offer);
                };
                crate::identity::ob::rez_installed(g, offer, site)
            }
        }
    }
}

pub(super) fn identity(g: &Game) -> Option<Install> {
    on_install(g.identities[0], InstallZone::Identity, Side::Corp)
        .filter(|_| !crate::identity::corp(g).is_empty())
}

pub(super) fn placed(
    g: &mut Game,
    site: Site,
    server: usize,
    from_hq: bool,
    after: AfterInstall,
) -> Result {
    let mut window = Window::install(after);
    let id = g.servers.get(site).ok_or("Missing installation")?.id;
    let bonus = matches!(after, AfterInstall::Bonus);
    // engine/install.ts matches printed text even on a facedown card. In
    // manual timing an inert ability still appears beside other matches.
    if triggers(id).install {
        if card(id).id != "stoke_the_embers" {
            return Err("Unsupported intrinsic Corp installation");
        }
        let printed = if from_hq { stoke_from_hq } else { stoke };
        window.push(Source::entering(g, site)?, "install", printed);
    }
    match identity(g) {
        Some(Install::Bangun) if card(id).kind == Kind::Agenda => {
            window.push_installed(g, Source::identity(g, Side::Corp), "install", site, bangun)?;
        }
        Some(Install::Teia) if server >= 3 => {
            if !bonus && g.servers.teia.is_none_or(|(turn, _)| turn != g.serial) {
                // Consume the first occurrence even if HQ is empty. A bonus
                // installation inside the window cannot retrigger this.
                g.servers.teia = Some((g.serial, Teia::Spent));
                window.push_installed(g, Source::identity(g, Side::Corp), "install", site, teia)?;
            } else {
                note_remote_install(g, site.0, id, bonus);
            }
        }
        None | Some(Install::Bangun | Install::Teia) => {}
        Some(_) => return Err("Unsupported Corp install identity"),
    }
    if !site.1 {
        if let Some(grid) = note_root(g, server, id) {
            window.push(Source::installed(g, grid)?, "install", tranquility);
        }
        crate::rig::resources::match_shelter(g, &mut window)?;
    }
    if window.is_empty() {
        // A basic action with no interrupt still belongs to Game::apply,
        // which advances priority once the instruction finishes.
        if matches!(after, AfterInstall::Action) {
            return Ok(());
        }
        return after.resume(g);
    }
    window.start(g)
}

fn stoke_from_hq(g: &mut Game, _: Action) -> Result {
    reactions::resume(g)
}

fn stoke(g: &mut Game, a: Action) -> Result {
    if g.identity.top.is_some() {
        return Err("Nested install reveal");
    }
    let site = a.site.ok_or("Missing installed agenda")?;
    g.identity.top = Some(crate::identity::top::Stage::Reveal(site));
    g.phase = Phase::Identity;
    Ok(())
}

fn bangun(g: &mut Game, _: Action) -> Result {
    let site = reactions::target_site(g).ok_or("Missing BANGUN agenda")?;
    g.identity.bangun = Some(site);
    g.phase = Phase::Identity;
    Ok(())
}

fn teia(g: &mut Game, _: Action) -> Result {
    let site = reactions::target_site(g).ok_or("Missing A Teia installation")?;
    offer_teia(g, site.0);
    if g.phase == Phase::Teia {
        return Ok(());
    }
    reactions::resume(g)
}

fn tranquility(g: &mut Game, a: Action) -> Result {
    roots::tranquility(g, a.site.ok_or("Missing install Grid")?);
    Ok(())
}
