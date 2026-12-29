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

    fn access_terms(&mut self, b: &Board<'_>, kind: &'static str, source: bool) {
        self.access = Some(kind);
        self.access_source = source;
        if let Some(p) = run::viewed_access(b.g, b.seat) {
            self.id = Some(p.id);
            if kind == "trash" {
                self.return_grip = b.g.trash_grip(p);
            }
            if kind == "steal" {
                let g = b.g;
                let quote = g.steal_quote(p);
                let suppressed = g.suppressed(p.uid);
                self.credit_cost = quote.fee.into();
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
        }
    }
    pub(super) fn encounter(&mut self, b: &Board<'_>, c: Choice) {
        use Choice::*;
        use trace7_cards::ice::{Alternative as Cost, Penalty};
        let g = b.g;
        let live = g.run.as_ref();
        let ice = live.and_then(|r| r.ice);
        if let RemoveAccess { uid, .. }
        | TrashWithStealth { uid, .. }
        | TrashWithGrip { uid, .. }
        | TrashToDraw { uid, .. }
        | FreeTrash(uid)
        | TrashWithVirus(uid) = c
            && let Some(source) = g.rig.iter().find(|p| p.uid == uid && p.faceup)
        {
            self.alternative = Some(Box::new(crate::observation::Alternative::AccessTool {
                source: g.handle(source),
                virus: matches!(c, TrashWithVirus(_)),
            }));
        }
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
            Sub(i) => {
                self.amount = Some(i as i64);
                if let Some(uid) = live
                    .filter(|r| r.phase == Window::CopyRow)
                    .and_then(|r| r.focus)
                {
                    return self.fire_sub(b, uid, i);
                }
                if live.is_some()
                    && !g
                        .prompt
                        .is_some_and(|p| p.effect == Effect::ChooseFiringOrder)
                    && let Some(row) = ice.and_then(|uid| b.observed_row(uid, i))
                {
                    self.row = row;
                    self.sub_index = Some(i);
                }
            }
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
            BypassDecline | SkipBypasses(_) | Decline => self.mode("decline"),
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
            Steal => self.access_terms(b, "steal", false),
            Leave => self.access_terms(b, "leave", false),
            Trash(n) => {
                self.access_terms(b, "trash", false);
                self.credit_cost = n.into();
                let other = (crate::pay::trash(g) - g.runner.credits).max(0);
                self.trash_pool_cost = Some((self.credit_cost - i64::from(other)).max(0));
            }
            RemoveAccess { cost, .. } => {
                self.access_terms(b, "ability", true);
                self.credit_cost = cost.into();
            }
            TrashWithStealth { cost, .. } => {
                self.access_terms(b, "trash", true);
                self.credit_cost = cost.into();
            }
            TrashWithGrip { count, .. } => {
                self.trash_grip = count;
                let locked =
                    run::viewed_access(g, b.seat).is_some_and(|p| g.runner_trash_blocked(p));
                self.access_terms(b, if locked { "ability" } else { "trash" }, true);
            }
            TrashToDraw { count, .. } => {
                self.trash_draw = count;
                self.access_terms(b, "trash", true);
            }
            FreeTrash(_) | TrashWithVirus(_) => self.access_terms(b, "trash", true),
            HostAccess { uid, cost } => {
                self.target(b, uid);
                self.credit_cost = cost.into();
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
            JackOut | Done | SkipFaceup(_) => {}
        }
    }
}
