//! An ordinary Corp install and the free install it can create. Match the
//! sources once, before either side answers. A Teia's target list, however,
//! belongs to the moment its ability fires, after any earlier Grid draw.
use super::*;
use crate::reactions::{Install, InstallZone, on_install, triggers};

type Result = std::result::Result<(), &'static str>;

/// Resolve the Runner's installation listeners before the next instruction.
/// An Ob search can itself interrupt a run or a simultaneous trash order.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AfterInstall {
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
            Self::Approach => Ok(()),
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

pub(super) fn placed(
    g: &mut Game,
    site: Site,
    server: usize,
    id: CardId,
    bonus: bool,
    rez: Option<Phase>,
) -> Result {
    let mut window = match rez {
        Some(parent) => Window::install(AfterInstall::Rez(parent)),
        None => Window::new(
            "install",
            Phase::RootChoice,
            if bonus { reactions::resume } else { complete },
        ),
    };
    // engine/install.ts matches printed text even on a facedown card. In
    // manual timing an inert ability still appears beside other matches.
    if triggers(id).install {
        if card(id).id != "stoke_the_embers" {
            return Err("Unsupported intrinsic Corp installation");
        }
        window.push(Source::entering(g, site)?, "install", stoke_from_hq);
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
    if !bonus && rez.is_none() && window.is_empty() {
        return Ok(());
    }
    window.start(g)
}

fn stoke_from_hq(g: &mut Game, _: Action) -> Result {
    // Both basic and A Teia installs come from HQ. Stoke only offers a
    // reveal when the actual origin was somewhere else.
    reactions::resume(g)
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

fn complete(g: &mut Game) -> Result {
    g.side = Side::Corp;
    g.phase = Phase::Response;
    Ok(())
}
