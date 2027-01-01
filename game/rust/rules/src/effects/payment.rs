//! An additional cost has a single owner, the play waiting to be
//! announced. Use the same quote when signing the choice and paying it.
use super::{Game, Payment, Result, Uid};
use trace7_cards::{
    definition,
    payment::{AfterPayment, Forfeited, Value::*},
    selection::Site,
};

impl Game {
    /// Deploy the reader for TrashedHostedIce before accepting this cost.
    pub(crate) fn payable_ice(&self) -> impl Iterator<Item = &crate::Piece> {
        self.installed_ice_cards()
            .filter(|p| p.rezzed && p.host.is_none())
    }

    pub(crate) fn play_payment(&self, source: Uid, uid: Uid) -> Option<(Payment, super::Effect)> {
        let rule = definition(self.piece(source)?.id)?.after_payment?;
        let p = self.piece(uid)?;
        let printed = p.id.card().cost.unwrap_or_default();
        let paid = match rule {
            AfterPayment::Amount(ReturnedPrice, _) => Payment::Return { printed },
            AfterPayment::Amount(TrashedPrice | HalfTrashedPrice, _) => Payment::Trash { printed },
            AfterPayment::Amount(ForfeitedPoints | ForfeitedRequirement, _) => {
                if self.forfeit_substitutes().any(|q| q.uid == uid) {
                    Payment::Substitute
                } else {
                    let agenda = self.corp.forfeitable_agendas().find(|p| p.uid == uid)?;
                    Payment::Forfeit(Forfeited {
                        points: agenda.score_points(super::Corp).unwrap_or_default(),
                        requirement: self.requirement(agenda),
                    })
                }
            }
            AfterPayment::Vacated(_) if p.rezzed && p.id.card().kind == crate::Kind::Ice => {
                use crate::state::{Place, Slot};
                match self.place(uid)? {
                    Place::Server(site, Slot::Protecting(i)) => Payment::Vacated {
                        site: Site::from_id(&site.id)?,
                        index: u16::try_from(i).ok()?,
                    },
                    Place::InstalledOn(_) => Payment::TrashedHostedIce,
                    _ => return None,
                }
            }
            AfterPayment::Vacated(_) => return None,
        };
        Some((paid, rule.bind(paid).ok()?))
    }

    /// Commit before the physical target moves. Never skip a nested play
    /// or accept another payment after a saved reaction resumes.
    pub(crate) fn capture_play_payment(&mut self, source: Uid, uid: Uid) -> Result<Payment> {
        let (paid, _) = self
            .play_payment(source, uid)
            .ok_or("Invalid additional payment")?;
        self.store_play_payment(source, paid)?;
        Ok(paid)
    }
}
