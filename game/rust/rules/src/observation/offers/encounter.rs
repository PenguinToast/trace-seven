use super::*;
use crate::run::{Choice, Grant, Window};
use trace7_cards::Target;
impl Offer {
    fn encounter_mode(&mut self, g: &crate::Game, uid: Uid, from: Uid, index: usize) {
        if let Some(mode) = run::granted::ability(g, uid, from, index).and_then(|a| a.mode) {
            self.ability_mode = mode.id;
            self.ability_order = mode.order;
        }
    }

    fn access_terms(&mut self, b: &Board<'_>, kind: &'static str, source: bool) {
        self.access = Some(kind);
        self.access_source = source;
        if let Some(p) = run::viewed_access(b.g, b.seat) {
            self.id = Some(p.id);
            if kind == "steal" {
                let g = b.g;
                let quote = g.steal_quote(p);
                self.credit_cost = quote.fee.into();
                self.click_cost = quote.clicks.into();
                let grip = quote.card_cost.is_some() && crate::corp_extra::selection::grip_cost(p);
                self.steal = Some(Steal {
                    points: g.runner_card_points(p).unwrap_or_default(),
                    cards: usize::from(quote.net)
                        + usize::from(quote.taxes.grip)
                        + usize::from(grip),
                    corp_copies: g.corp.scored.iter().filter(|c| c.id == p.id).count(),
                    suppressed: g.suppressed(p.uid),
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
        match c {
            FullBreak { uid, .. } => {
                self.kind = "dynamic-ability";
                self.auto_break = true;
                self.target(b, uid);
                if let Some(plan) = run::break_plan(g, uid)
                    && let Some(r) = live
                {
                    self.counters_spent = if let Some((_, n)) = plan.payment.counter() {
                        let left = r.subs.iter().filter(|s| !s.broken && !s.fired).count();
                        (left.div_ceil(usize::from(plan.per)) * usize::from(n)) as i64
                    } else if self
                        .id
                        .and_then(definition)
                        .and_then(|d| d.breaker)
                        .and_then(|breaker| breaker.pump.counter())
                        .is_some()
                    {
                        plan.times.max(0).into()
                    } else {
                        0
                    };
                }
            }
            Pump { uid, .. } | KeepSub { uid, .. } => {
                self.kind = "ability";
                self.target(b, uid);
            }
            Granted { uid, from, grant } => {
                self.kind = "ability";
                self.target(b, uid);
                if let Grant::Ability(index) | Grant::PerRow { index, .. } = grant {
                    self.encounter_mode(g, uid, from, index);
                }
                self.break_count = match grant {
                    Grant::Break { count, .. } | Grant::PerRow { count, .. } => count.into(),
                    Grant::Interface | Grant::Ability(_) if self.break_quote => 1,
                    _ => 0,
                };
            }
            Break { uid, count, .. } | PerRow { uid, count, .. } => {
                self.kind = "ability";
                if let PerRow { index, .. } = c {
                    self.encounter_mode(g, uid, uid, index);
                }
                self.target(b, uid);
                self.break_count = count.into();
            }
            Alternate { uid, .. } | Interface(uid) => {
                self.kind = "ability";
                self.target(b, uid);
                self.break_count = if let Interface(_) = c {
                    g.manual_interface(uid, false)
                        .map_or(1, |x| x.amount.into())
                } else {
                    1
                };
            }
            ClickBreak(_) | GripBreak | CreditBreak(_) => {
                self.kind = "ability";
                self.break_quote = true;
                self.break_count = 1;
                if let Some(uid) = ice {
                    self.target(b, uid);
                    if let ClickBreak(n) = c {
                        self.break_clicks = n.into();
                        self.break_count = self
                            .id
                            .and_then(definition)
                            .and_then(|d| d.ice)
                            .map_or(1, |rules| rules.break_count.into());
                    }
                }
            }
            Sub(i) => {
                self.amount = Some(i as i64);
                if live.is_some_and(|r| r.phase != Window::CopyRow)
                    && !g
                        .prompt
                        .is_some_and(|p| p.effect == Effect::ChooseFiringOrder)
                    && let Some(p) = ice.and_then(|uid| g.piece(uid))
                    && let Some(row) = b.observed(p, Zone::Installed).subs.into_iter().nth(i)
                {
                    self.row = row;
                    self.sub_index = Some(i);
                }
            }
            JackOut => self.kind = "jack-out",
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
            InstallIce(uid) => self.pick(b, uid, Some("install")),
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
                self.pick_purpose = Some("access");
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
            TrashWithGrip { .. } => {
                let locked =
                    run::viewed_access(g, b.seat).is_some_and(|p| g.runner_trash_blocked(p));
                self.access_terms(b, if locked { "ability" } else { "trash" }, true);
            }
            FreeTrash(_) | TrashWithVirus(_) | TrashToDraw { .. } => {
                self.access_terms(b, "trash", true)
            }
            HostAccess { uid, cost } => {
                self.kind = "ability";
                self.target(b, uid);
                self.credit_cost = cost.into();
            }
            BypassPower | BypassRemove => {
                self.interaction = Some(Interaction::Bypass);
                self.counters_spent = i64::from(c == BypassPower);
            }
            EndRun | Resolve(Penalty::EndRun) => self.toll = Some(Toll::EndRun),
            TakeDamage(n) | Resolve(Penalty::NetDamage(n)) | Alternative(Cost::PayNet(n)) => {
                self.toll = Some(Toll::Damage(n));
            }
            CoreDamage(_) => self.toll = Some(Toll::CoreDamage),
            Resolve(Penalty::Tag) => self.toll = Some(Toll::Tags(1)),
            TakeTags(n) | AcceptTag(n) | Alternative(Cost::PayTags(n)) => {
                self.toll = Some(Toll::Tags(n));
            }
            Alternative(Cost::LoseCredits(n)) => self.toll = Some(Toll::LoseCredits(n)),
            Mill(n) => self.toll = Some(Toll::Mill(n)),
            TrashOwn | Alternative(Cost::CorpTrashesInstalled) => self.toll = Some(Toll::TrashCard),
            TrashProgram | Resolve(Penalty::TrashProgram) => self.toll = Some(Toll::TrashProgram),
            Done | SkipFaceup(_) => {}
        }
    }
}
