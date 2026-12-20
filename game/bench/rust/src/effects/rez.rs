//! Rezzing inside an effect. The caller transfers completion to the
//! reaction window. A child can move, derez or remove the chosen card.
use super::*;
use crate::servers::{self, Site, roots::rez::AfterRez};
use std::num::NonZeroU32;

#[derive(Debug, Clone, Copy)]
pub(super) enum Then {
    Installed,
    Publicity,
    Subroutine,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Pending {
    target: NonZeroU32,
    then: Then,
}

pub(super) fn start(g: &mut Game, site: Site, fee: i16, then: Then) -> Result<(), &'static str> {
    let p = g.servers.get(site).ok_or("Missing effect rez target")?;
    let id = p.id;
    let target = NonZeroU32::new(p.instance).ok_or("Missing effect rez instance")?;
    let after = AfterRez::Effect(Pending { target, then });
    g.phase = Phase::Effect;
    g.side = Side::Corp;
    g.servers.get_mut(site).unwrap().seen = true;
    if !site.1 {
        return servers::roots::rez_with(g, site, fee, after);
    }
    // Reanimation Protocol reaches this publication only after both
    // credits and any in-kind cost (including all reactions) have settled.
    if matches!(then, Then::Publicity) {
        servers::supported_ice(id)?;
    } else {
        servers::check_ice_rez(g, id)?;
    }
    g.credits[0] -= fee;
    g.servers.get_mut(site).unwrap().rezzed = true;
    servers::roots::rez::single(g, site, after)
}

pub(super) fn reveal(g: &mut Game, site: Site) {
    g.servers.get_mut(site).unwrap().seen = true;
    crate::identity::reveal(g);
    finish(g);
}

impl Pending {
    pub(crate) fn paid_additional(self) -> bool {
        matches!(self.then, Then::Publicity)
    }

    pub(crate) fn resume(self, g: &mut Game) -> Result<(), &'static str> {
        g.phase = Phase::Effect;
        g.side = Side::Corp;
        if let Some(site) = crate::reactions::installed_site(g, self.target) {
            let p = g.servers.get(site).unwrap();
            if !p.rezzed {
                // Only install-and-rez instructs the Corp to reveal on failure.
                if !matches!(self.then, Then::Subroutine) {
                    reveal(g, site);
                    return Ok(());
                }
            } else {
                match self.then {
                    Then::Installed => {}
                    Then::Publicity => {
                        if !card(p.id).subtypes.iter().any(|s| s == "liability") {
                            return operations::publicity(g);
                        }
                    }
                    Then::Subroutine => {
                        g.effect.site = Some(site);
                        return Ok(());
                    }
                }
            }
        }
        finish(g);
        Ok(())
    }
}
