//! Corp installs, replacements and the free installs they can create. Match the
//! sources once, before either side answers. A Teia's target list, however,
//! belongs to the moment its ability fires, after any earlier Grid draw.
use super::*;
use crate::reactions::{Handler, Install, InstallZone, on_install, triggers};

type Result = std::result::Result<(), &'static str>;

/// Resolve the Runner's installation listeners before the next instruction.
/// An Ob search can itself interrupt a run or a simultaneous trash order.
#[cfg_attr(feature = "checkpoint", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum AfterInstall {
    Action,
    Bonus,
    Operation(std::num::NonZeroU32),
    Chain(CardId, u8),
    Approach,
    Encounter,
    Rez(Phase),
    Ob(crate::identity::ob::Offer, std::num::NonZeroU32),
}

impl AfterInstall {
    pub(crate) fn begin(self, g: &mut Game) -> Result {
        let mut window = Window::install(self);
        crate::rig::resources::match_shelter(g, &mut window)?;
        window.start(g)
    }

    pub(crate) fn phase(self) -> Phase {
        match self {
            Self::Action | Self::Bonus | Self::Operation(_) | Self::Chain(..) => Phase::Response,
            Self::Approach => Phase::ApproachIce,
            Self::Encounter => Phase::EncounterIce,
            Self::Rez(parent) => parent,
            Self::Ob(offer, _) => offer.resume,
        }
    }

    pub(crate) fn run_phase(self) -> &'static str {
        match self {
            Self::Ob(offer, _) => offer.run_phase(),
            _ => self.phase().name(),
        }
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result {
        g.side = Side::Corp;
        g.phase = self.phase();
        match self {
            Self::Action | Self::Approach => Ok(()),
            Self::Bonus => reactions::resume(g),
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
            Self::Encounter => crate::encounter::resume_install(g),
            Self::Rez(_) => crate::approach::finish_ice_prompt(g),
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

pub(super) fn placed(g: &mut Game, site: Site, pending: &Pending, after: AfterInstall) -> Result {
    let mut window = Window::install(after);
    let id = pending.id;
    let server = pending.site;
    let bonus = matches!(after, AfterInstall::Bonus);
    // engine/install.ts matches printed text even on a facedown card. In
    // manual timing an inert ability still appears beside other matches.
    if triggers(id).install {
        if card(id).id != "stoke_the_embers" {
            return Err("Unsupported intrinsic Corp installation");
        }
        let printed = if matches!(pending.origin, Origin::Hq(_)) {
            Handler::StokeHq
        } else {
            Handler::Stoke
        };
        window.push(Source::entering(g, site)?, "install", printed);
    }
    match identity(g) {
        Some(Install::Bangun) if card(id).kind == Kind::Agenda => {
            window.push_installed(
                g,
                Source::identity(g, Side::Corp),
                "install",
                site,
                Handler::Bangun,
            )?;
        }
        Some(Install::Teia) if server >= 3 => {
            if !bonus && g.servers.teia.is_none_or(|(turn, _)| turn != g.serial) {
                // Consume the first occurrence even if HQ is empty. A bonus
                // installation inside the window cannot retrigger this.
                g.servers.teia = Some((g.serial, Teia::Spent));
                window.push_installed(
                    g,
                    Source::identity(g, Side::Corp),
                    "install",
                    site,
                    Handler::Teia,
                )?;
            } else {
                note_remote_install(g, site.0, id, bonus);
            }
        }
        None | Some(Install::Bangun | Install::Teia) => {}
        Some(_) => return Err("Unsupported Corp install identity"),
    }
    if !site.1 {
        if let Some(grid) = note_root(g, server, id) {
            window.push(Source::installed(g, grid)?, "install", Handler::Tranquility);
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

pub(crate) fn stoke_from_hq(g: &mut Game, _: Action) -> Result {
    reactions::resume(g)
}

pub(crate) fn stoke(g: &mut Game, a: Action) -> Result {
    if g.identity.top.is_some() {
        return Err("Nested install reveal");
    }
    let site = a.site.ok_or("Missing installed agenda")?;
    g.identity.top = Some(crate::identity::top::Stage::Reveal(site));
    g.phase = Phase::Identity;
    Ok(())
}

pub(crate) fn bangun(g: &mut Game, _: Action) -> Result {
    let site = reactions::target_site(g).ok_or("Missing BANGUN agenda")?;
    g.identity.bangun = Some(site);
    g.phase = Phase::Identity;
    Ok(())
}

pub(crate) fn teia(g: &mut Game, _: Action) -> Result {
    let site = reactions::target_site(g).ok_or("Missing A Teia installation")?;
    offer_teia(g, site.0);
    if g.phase == Phase::Teia {
        return Ok(());
    }
    reactions::resume(g)
}

pub(crate) fn tranquility(g: &mut Game, a: Action) -> Result {
    roots::tranquility(g, a.site.ok_or("Missing install Grid")?);
    Ok(())
}
