//! Credit funding precedes in-kind costs. Keep the caller and the
//! physical installation until all listeners on the payment have run.
use super::{Action, Game, Phase, Side, Site, harmonic, liability};
use crate::identity::{editorial, synapse};
use crate::servers::roots::rez::{AfterRez, single};
use std::num::NonZeroU32;

type Result = std::result::Result<(), &'static str>;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Caller {
    Approach,
    Ob,
    Tucana,
    Reanimation,
}

impl Caller {
    pub(crate) fn reveal(self, g: &mut Game, site: Site, paid: bool) -> Result {
        let after = match self {
            Self::Approach => AfterRez::Priority,
            Self::Tucana => return crate::corp::agendas::research::tucana_installed(g, site, paid),
            Self::Reanimation => return crate::effects::operations::reanimated(g, site, paid),
            Self::Ob => {
                let offer = g.identity.ob_rez.take().ok_or("Missing Ob payment")?;
                if !paid {
                    g.servers.get_mut(site).unwrap().seen = true;
                    return crate::identity::ob::resume(g, offer);
                }
                AfterRez::Ob(offer)
            }
        };
        g.servers.get_mut(site).unwrap().rezzed = true;
        single(g, site, after)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum RezCost {
    // Includes Biawak's already settled exchange and the default
    // bad-publicity payment when there are no tags to remove.
    Automatic(Caller),
    RemoveTag(Caller),
    Derez(Caller, Site),
}

impl RezCost {
    pub(crate) fn liability(caller: Caller, a: Action) -> std::result::Result<Self, &'static str> {
        Ok(if a.first_option.ok_or("Missing liability option")? {
            Self::Automatic(caller)
        } else {
            Self::RemoveTag(caller)
        })
    }

    pub(crate) fn split(self) -> bool {
        let (Self::Automatic(caller) | Self::RemoveTag(caller) | Self::Derez(caller, _)) = self;
        matches!(caller, Caller::Reanimation | Caller::Tucana)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Liability {
    caller: Caller,
    target: NonZeroU32,
}

impl Liability {
    pub(crate) fn phase(self) -> Phase {
        match self.caller {
            Caller::Approach | Caller::Ob => Phase::ApproachIce,
            Caller::Tucana => Phase::Agenda,
            Caller::Reanimation => Phase::Effect,
        }
    }

    pub(crate) fn run_phase(self) -> &'static str {
        match self.caller {
            Caller::Tucana => "breach",
            _ => self.phase().name(),
        }
    }

    pub(crate) fn finish(self, g: &mut Game) -> Result {
        // Editorial and Synapse are mutually exclusive with Ob.
        if matches!(self.caller, Caller::Ob) {
            return Err("Unexpected identity during Ob rez");
        }
        g.phase = self.phase();
        g.side = Side::Corp;
        if matches!(self.caller, Caller::Approach) {
            g.passed = false;
        }
        if let Some(site) = crate::reactions::installed_site(g, self.target) {
            return self.caller.reveal(g, site, true);
        }
        // Synapse may have replaced this copy or shifted it inward.
        // A replacement at the old address never receives the paid rez.
        match self.caller {
            Caller::Approach => Ok(()),
            Caller::Tucana => crate::corp::finish_agenda(g),
            Caller::Reanimation => {
                crate::effects::finish(g);
                Ok(())
            }
            Caller::Ob => unreachable!(),
        }
    }
}

pub(crate) fn finish_rez(g: &mut Game, site: Site, cost: RezCost) -> Result {
    let caller = match cost {
        RezCost::Derez(caller, target) => {
            let reveal: fn(&mut Game, Site) -> Result = match caller {
                Caller::Approach => |g, site| Caller::Approach.reveal(g, site, true),
                Caller::Ob => |g, site| Caller::Ob.reveal(g, site, true),
                Caller::Tucana => |g, site| Caller::Tucana.reveal(g, site, true),
                Caller::Reanimation => |g, site| Caller::Reanimation.reveal(g, site, true),
            };
            return harmonic::pay_bloop(g, site, target, reveal);
        }
        RezCost::Automatic(caller) | RezCost::RemoveTag(caller) => caller,
    };
    if liability(g, site) {
        let target = NonZeroU32::new(g.servers.get(site).unwrap().instance)
            .ok_or("Missing liability installation")?;
        let pending = Liability { caller, target };
        if matches!(cost, RezCost::RemoveTag(_)) {
            g.tags -= 1;
            // A Corp payment never fires Runner tag-removal listeners.
            if synapse::removed(g, synapse::Resume::Liability(pending))? {
                return Ok(());
            }
        } else if editorial::gain(g, editorial::Resume::Liability(pending)) {
            return Ok(());
        }
    }
    caller.reveal(g, site, true)
}
