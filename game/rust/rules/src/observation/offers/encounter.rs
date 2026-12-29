use super::*;
use crate::run::{Choice, Grant, Window};
use trace7_cards::Target;
impl Offer {
    fn encounter_mode(&mut self, g: &crate::Game, uid: Uid, from: Uid, index: usize) {
        if uid == from {
            if let Some(owner) = g.piece(uid) {
                self.direct_terms(g, owner, index);
            }
        } else if let Some(ability) = run::granted::ability(g, uid, from, index) {
            self.ability_terms(ability);
        }
    }

    fn access_terms(&mut self, b: &Board<'_>, decision: run::AccessDecision) {
        use run::{AccessDecision as D, TrashMethod as T};
        let g = b.g;
        self.credit_cost = decision.credits().unwrap_or_default().into();
        if let D::Host { source, .. } = decision {
            self.target(b, source);
            return;
        }
        self.access = Some(decision.kind());
        self.access_source = decision.source().is_some();
        if let Some(uid) = decision.source()
            && let Some(source) = g.rig.iter().find(|p| p.uid == uid && p.faceup)
        {
            self.alternative = Some(Box::new(crate::observation::Alternative::AccessTool {
                source: g.handle(source),
                virus: matches!(
                    decision,
                    D::Trash {
                        method: T::Virus { .. },
                        ..
                    }
                ),
            }));
        }
        let Some(p) = run::viewed_access(g, b.seat) else {
            return;
        };
        self.id = Some(p.id);
        match decision {
            D::Steal(quote) => {
                let suppressed = g.suppressed(p.uid);
                self.click_cost = quote.clicks.into();
                let grip = quote.card_cost.is_some() && crate::corp_extra::selection::grip_cost(p);
                self.steal = Some(Steal {
                    points: g.steal_points(p, suppressed).unwrap_or_default(),
                    cards: usize::from(quote.net)
                        + usize::from(quote.taxes.grip)
                        + usize::from(grip),
                    corp_copies: g.corp.scored.iter().filter(|c| c.id == p.id).count(),
                    suppressed,
                });
            }
            D::Trash {
                method,
                return_grip,
            } => {
                self.return_grip = return_grip;
                match method {
                    T::Basic(_) => {
                        let other = (crate::pay::trash(g) - g.runner.credits).max(0);
                        self.trash_pool_cost = Some((self.credit_cost - i64::from(other)).max(0));
                    }
                    T::Grip { count, .. } => self.trash_grip = count,
                    T::Sacrifice { draw, .. } => self.trash_draw = draw,
                    T::Free(_) | T::Virus { .. } | T::PowerAndStealth { .. } => {}
                }
            }
            D::DiscardOnly { count, .. } => self.trash_grip = count,
            D::Leave | D::Remove { .. } | D::Host { .. } => {}
        }
    }

    pub(super) fn encounter(&mut self, b: &Board<'_>, c: Choice) {
        use Choice::*;
        use trace7_cards::ice::{Alternative as Cost, Penalty};
        let g = b.g;
        let live = g.run.as_ref();
        let ice = live.and_then(|r| r.ice);
        match c {
            FullBreak { uid, .. } => {
                self.auto_break = true;
                self.target(b, uid);
            }
            Pump { uid, amount, .. } => {
                self.pump_strength = i64::from(amount);
                self.target(b, uid);
                self.ability_order = self
                    .id
                    .and_then(crate::definition)
                    .and_then(|d| d.pump_order);
            }
            KeepSub { except, .. } | KeepPaid(except) => {
                if let KeepSub { uid, .. } = c {
                    self.target(b, uid);
                }
                self.alternative = Some(Box::new(crate::observation::Alternative::KeepSub(except)));
            }
            Granted { uid, from, grant } => {
                self.target(b, uid);
                let index = match grant {
                    Grant::Ability(index) | Grant::PerRow { index, .. } => {
                        self.encounter_mode(g, uid, from, index);
                        Some(index)
                    }
                    Grant::Boost { amount, .. } => {
                        self.pump_strength = i64::from(amount);
                        None
                    }
                    _ => None,
                };
                if let Some(source) = g.rig.iter().find(|p| p.uid == from && p.faceup) {
                    self.granted_by = Some(Box::new((g.handle(source), index)));
                }
            }
            Break { uid, .. } | PerRow { uid, .. } | Alternate { uid, .. } | Interface(uid) => {
                self.target(b, uid);
                if let PerRow { index, .. } = c {
                    self.encounter_mode(g, uid, uid, index);
                } else if (matches!(c, Alternate { .. })
                    || matches!(c, Break { .. })
                        && self.break_quote.as_ref().is_some_and(|q| {
                            q.rate.payment != trace7_cards::ice::BreakPayment::Credits
                        }))
                    && let Some(mode) = self
                        .id
                        .and_then(crate::definition)
                        .and_then(|d| d.break_mode)
                {
                    self.ability_mode = mode.id;
                    self.ability_order = mode.order;
                }
            }
            ClickBreak(_) | GripBreak | CreditBreak(_) => {
                if let Some(uid) = ice {
                    self.target(b, uid);
                }
            }
            Sub(_) => {} // Projected by Offer::subroutine.
            Decline if live.is_some_and(|r| r.phase == Window::SelectTrash) => {
                use trace7_cards::ice::OnDecline;
                self.mode("decline");
                if let Some(OnDecline::Damage(kind, amount)) = live
                    .and_then(|r| r.trash)
                    .and_then(|rule| rule.alternative.decline())
                {
                    self.toll = Some(Toll::damage(kind, amount));
                }
            }
            BypassDecline | Decline => self.mode("decline"),
            Redirect(target) => {
                self.pick_purpose = Some("targetServer");
                match target {
                    Target::Hq => self.mode("hq"),
                    Target::Rd => self.mode("rd"),
                    Target::Archives => self.mode("archives"),
                    _ => {}
                }
            }
            Order(uid) | OrderPart(uid, _) => self.target(b, uid),
            InstallIce(uid) => self.pick(
                b,
                uid,
                g.selection_purpose(&Action::Encounter(c))
                    .map(crate::terms::PickPurpose::key),
            ),
            Pay(n) => {
                self.toll = Some(Toll::Pay);
                self.credit_cost = n.into();
                self.mode("pay");
            }
            Spend(n) => {
                self.toll = Some(Toll::Spend);
                self.click_cost = n.into();
            }
            Root(uid) | Archives(uid) => {
                self.pick_purpose = g
                    .selection_purpose(&Action::Encounter(c))
                    .map(crate::terms::PickPurpose::key);
                self.target(b, uid);
            }
            Central => self.pick_purpose = Some("access"),
            Steal
            | Leave
            | Trash(_)
            | RemoveAccess { .. }
            | TrashWithStealth { .. }
            | TrashWithGrip { .. }
            | TrashToDraw { .. }
            | FreeTrash(_)
            | TrashWithVirus(_)
            | HostAccess { .. } => {
                if let Some(decision) = g.access_quote(c) {
                    self.access_terms(b, decision);
                }
            }
            BypassPower | BypassRemove => {
                self.interaction = Some(Interaction::Bypass);
                if let Some(payment) = live.and_then(|r| r.bypass_payment(g, c)) {
                    self.counters_spent = payment.power.into();
                }
            }
            EndRun | Resolve(Penalty::EndRun) => self.toll = Some(Toll::EndRun),
            TakeDamage(n) | Resolve(Penalty::NetDamage(n)) | Alternative(Cost::PayNet(n)) => {
                self.toll = Some(Toll::Damage(n));
            }
            CoreDamage(_) => self.toll = Some(Toll::CoreDamage(1)),
            Resolve(Penalty::Tag) => self.toll = Some(Toll::Tags(1)),
            TakeTags(n) | AcceptTag(n) | Alternative(Cost::PayTags(n)) => {
                self.toll = Some(Toll::Tags(n.into()));
            }
            Alternative(Cost::LoseCredits(n)) => self.toll = Some(Toll::LoseCredits(n)),
            Mill(n) => self.toll = Some(Toll::Mill(n)),
            TrashOwn | Alternative(Cost::CorpTrashesInstalled) => self.toll = Some(Toll::TrashCard),
            TrashProgram | Resolve(Penalty::TrashProgram) => self.toll = Some(Toll::TrashProgram),
            JackOut | Done | SkipFaceup(_) | SkipBypasses(_) => {}
        }
    }
}
