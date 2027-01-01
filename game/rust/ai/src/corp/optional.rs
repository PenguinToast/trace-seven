//! Optional Corp decisions about keeping a server defended.
use super::*;
use trace7_rules::cards::{CorpEffect, Event, Target, TurnQuestion, effects};

fn rewards_hq(card: &Seen) -> bool {
    let Some(id) = card.id else { return false };
    if let Some(rule) = rules(card)
        && rule.run_abilities().any(|(_, step)| {
            step.run.take_on_success > 0
                && matches!(
                    step.run.target,
                    Target::Hq
                        | Target::UnrunCentral
                        | Target::Central
                        | Target::HqOrRd
                        | Target::Any
                )
        })
    {
        return true;
    }

    // More power is only valuable up to this copy's printed access cap.
    crate::runner::rd_charge(id, card.counters.power) > 0
}

impl Seat<'_> {
    pub(super) fn hq_income(&self) -> bool {
        self.rig().filter(|p| !p.suppressed).any(rewards_hq)
            || self.view.heist.as_ref().is_some_and(|raid| {
                raid.boons.iter().any(|b| {
                    matches!(
                        b,
                        trace7_rules::cards::heist::Boon::FirstBreach { server: "hq", .. }
                    )
                })
            })
    }

    fn temporary_rez(&self, limit: usize) -> bool {
        let Some(run) = self.view.run.as_ref() else {
            return false;
        };
        let site = self.server(&run.server);
        let ready = site.ice.iter().filter(|p| !p.rezzed).take(limit);
        let count = ready.clone().count();
        if count == 0 {
            return false;
        }
        let risk = match run.server.as_str() {
            "rd" => self.rd_risk(self.installed_accesses("rd") as usize),
            "hq" => Some(self.hq_risk(None, self.installed_accesses("hq") as usize)),
            _ => None,
        };
        if risk.is_some_and(|(hit, _)| hit == 0.)
            && site.root_slots().is_empty()
            && !(site.id == "hq" && self.hq_income())
        {
            return false;
        }
        if site.ice.iter().any(|p| p.rezzed) {
            // At turn end, even a layer already active before the rez
            // can be switched off. Include public mid-run search options.
            let layer = defense::Layer::Rezzed;
            if self.coverage_with(site, 0, layer).stop {
                return false;
            }
            if count < limit
                && ready.map(defense::fee).sum::<i64>() <= self.credits
                && !risk.is_some_and(|(_, win)| win > 0.)
                && !site.root_contents().any(agenda)
            {
                return false;
            }
        }
        true
    }

    /// Some automatic grants still offer an explicit decline. A free
    /// trash can remove an expensive resource or a hosted Trojan.
    pub(super) fn optional_reward(&self, a: &Offer) -> Option<i64> {
        let v = self.view;
        if self.level != ARCHITECT || !self.practice || a.unselect {
            return None;
        }
        let source = v.focus.as_ref()?;
        let d = rules(source)?;
        // The theft trigger follows the card to the Runner's score area.
        if crate::tactics::response::recovery(d)
            && v.runner.scored.iter().any(|p| p.uid == source.uid)
        {
            if a.answer == Some(true) {
                let hq = v.run.as_ref().is_some_and(|r| r.server == "hq");
                return v
                    .corp
                    .discard
                    .iter()
                    .any(|p| !agenda(p) || !hq)
                    .then_some(120);
            }
            return self.optional_recovery(a);
        }
        if a.kind != OfferKind::Select {
            return None;
        }
        let card = printed(a)?;
        if !card.side.is_corp() {
            let id = source.id?;
            let remove = [Event::Scored, Event::RezzedAgainstThisServer]
                .into_iter()
                .flat_map(|event| effects(id, event))
                .any(|e| {
                    matches!(
                        e,
                        Effect::Corp(
                            CorpEffect::OptionalTrashResource
                                | CorpEffect::OptionalTrashTrojan
                                | CorpEffect::TrashResources { .. }
                        )
                    )
                });
            return remove.then_some(125 + i64::from(card.cost.unwrap_or_default()));
        }
        // A passed bioroid can give a large discount on another ice.
        // Reserve cash for the rest of the defense before spending it.
        if card.kind != Kind::Ice {
            return None;
        }
        let discount = d.modifiers.iter().find_map(|m| match m {
            Modifier::PassRezDiscount { amount, .. } => Some(i64::from(*amount)),
            _ => None,
        })?;
        let (site, piece) = v.servers.iter().find_map(|s| {
            s.ice
                .iter()
                .find(|p| Some(&p.uid) == a.card.as_ref())
                .map(|p| (s, p))
        })?;
        let price = (defense::fee(piece) - discount).max(0);
        Some(
            if price == 0 || !self.breaks_reserve(self.credits - price, Some(site)) {
                140 - price
            } else {
                0
            },
        )
    }

    /// Rescue an Archives prize during the attack. On other servers,
    /// recover a useful card to dilute HQ before the breach.
    pub(super) fn optional_recovery(&self, a: &Offer) -> Option<i64> {
        if a.kind != OfferKind::Select
            || a.unselect
            || !self
                .view
                .corp
                .discard
                .iter()
                .any(|p| Some(&p.uid) == a.card.as_ref())
        {
            return None;
        }
        let archives = self
            .view
            .run
            .as_ref()
            .is_some_and(|r| r.server == "archives");
        Some(if !agenda(a) {
            100 + self.hq_preservation(a.id?)
        } else if archives {
            210
        } else {
            94
        })
    }

    /// Only the offered physical copies participate. Never unselect an
    /// earlier reveal, and commit the batch when no useful row remains.
    fn optional_pick(&self, rank: impl Fn(&Offer) -> Option<i64>) -> Option<usize> {
        let menu = &self.view.offers;
        menu.iter()
            .enumerate()
            .filter(|(_, a)| a.kind == OfferKind::Select && !a.unselect && legal(a))
            .filter_map(|(i, a)| Some((rank(a)?, std::cmp::Reverse(i))))
            .max()
            .map(|(_, i)| i.0)
            .or_else(|| menu.iter().position(crate::choices::closes_selection))
    }

    // Putting a card on top spends the next mandatory draw. Once funded,
    // a Corp with nothing to score needs a fresh card more than another
    // cash operation. Returning and replaying it can consume every turn.
    fn replaces_draw_with_surplus(&self, id: PrintId) -> bool {
        if !self.shared_hard_policy()
            || self.credits < 12
            || id.card().kind != Kind::Operation
            || self.hand.iter().any(agenda)
            || self
                .view
                .servers
                .iter()
                .any(|s| s.root_contents().any(agenda))
        {
            return false;
        }
        let Some(d) = definition(id) else {
            return false;
        };
        let terms = d.play_economy();
        let net = terms.credits - i64::from(id.card().cost.unwrap_or_default());
        terms.direct()
            && terms.cash_only()
            && !self.spends_last_turns(1)
            && self.safe_optional_draw(1, 0)
            && self.funding_threshold(self.credits, net) < 0.25
    }

    fn free_defense(&self, source: PrintId, d: &Definition) -> Option<usize> {
        use trace7_rules::cards::{
            Subroutine,
            orders::{Batch, Rule},
        };
        let v = self.view;
        if v.run.is_some()
            && effects(source, Event::Encountered).any(|e| {
                matches!(
                    e,
                    Effect::Corp(CorpEffect::Batch(Batch::GrantFromHq { .. }))
                )
            })
            && v.offers.iter().any(|a| {
                matches!(
                    a.interaction,
                    Some(trace7_rules::observation::Interaction::CommitSelection { .. })
                )
            })
        {
            // Granting the row reveals the ice but leaves it in HQ.
            return self.optional_pick(|a| {
                Some(match rules(a)?.granted?.instruction {
                    Subroutine::Damage(hit)
                        if usize::from(hit.amount) > v.runner.hand_size
                            && !self.flatline_blocked() =>
                    {
                        5
                    }
                    Subroutine::EndRun => 4,
                    Subroutine::Damage(_) => 3,
                    Subroutine::Trash(_) => 2,
                    _ => 1,
                })
            });
        }
        if Some(source) != v.corp.active_identity {
            return None;
        }
        if d.modifiers.contains(&Modifier::RemoveBeforeHeap) {
            // A removed breaker cannot be installed from the heap.
            return self.optional_pick(|a| {
                Some(if rules(a).is_some_and(|d| d.breaker.is_some()) {
                    100
                } else {
                    i64::from(printed(a).and_then(|c| c.cost).unwrap_or_default())
                })
            });
        }
        if effects(source, Event::FirstRunClickLost)
            .any(|e| matches!(e, Effect::Corp(CorpEffect::TopFromArchives)))
        {
            let server = v.run.as_ref().map(|r| r.server.as_str());
            return self.optional_pick(|a| {
                if agenda(a) {
                    // Rescue a threatened Archives prize. Do not move
                    // it onto the top of an R&D attack in progress.
                    return (server == Some("archives")
                        || (v.corp.deck == 0 && server != Some("rd")))
                    .then_some(300 + i64::from(printed(a)?.points.unwrap_or_default()));
                }
                let id = a.id?;
                if self.replaces_draw_with_surplus(id) {
                    // Even surplus income can cover an R&D access. Prefer
                    // a useful non-agenda when another one is available.
                    return (server == Some("rd")).then_some(0);
                }
                self.tutor_value(id)
            });
        }
        if let Some(Rule::FindAndReveal {
            eligible,
            shuffle_only: false,
            ..
        }) = d.order_rule
            && d.triggers.iter().any(|t| t.on == Event::FirstBadPublicity)
        {
            if v.offers.iter().any(|a| a.answer == Some(true)) {
                let search = v.corp.deck > 1
                    && self
                        .remaining_corp_deck()
                        .is_none_or(|list| list.keys().any(|id| eligible(id.card())));
                return v.offers.iter().position(|a| a.answer == Some(search));
            }
            return self.optional_pick(|a| self.tutor_value(a.id?));
        }
        None
    }

    pub(super) fn optional_defense(&self) -> Option<usize> {
        let menu = &self.view.offers;
        let focus = self.view.focus.as_ref()?;
        if let Some(pay) = menu.iter().find(|a| {
            a.answer == Some(true)
                && matches!(
                    a.question,
                    Some(TurnQuestion::Instruction(Effect::RezOrTrash(_)))
                )
        }) {
            // Declining loses the layer entirely. Buy a useful defense
            // unless it spends another room's protection or score.
            let (site, ice) = self
                .view
                .servers
                .iter()
                .find_map(|s| s.ice.iter().find(|p| p.uid == focus.uid).map(|p| (s, p)))?;
            let after = self.credits - pay.rez_pool_cost();
            let guard = self.coverage_with(site, self.credits, defense::Layer::Alone(ice));
            let keep =
                (guard.stop || guard.tax > 0. || guard.damage > 0 || pay.rez_pool_cost() == 0)
                    && !self.spends_winning_score(after)
                    && !self.breaks_reserve(after, Some(site));
            return menu.iter().position(|a| a.answer == Some(keep));
        }
        let source = focus.id?;
        let d = definition(source)?;
        if let Some(i) = self.free_defense(source, d) {
            return Some(i);
        }
        // Muting grants the Runner credits and wears off before the
        // next Runner turn. Price currently usable balances and access,
        // not the printed price or next upkeep of the resource.
        if let Some(gift) = effects(source, Event::RezzedAgainstThisServer).find_map(|e| match e {
            Effect::Corp(CorpEffect::Orders(trace7_rules::cards::Orders::MuteResource(n))) => {
                Some(i64::from(n))
            }
            _ => None,
        }) && let Some(run) = &self.view.run
            && menu.iter().any(|a| {
                a.kind == OfferKind::Select && printed(a).is_some_and(|c| c.kind == Kind::Resource)
            })
        {
            let site = self.server(&run.server);
            let bank = self.runner_accounts(site);
            return self.optional_pick(|a| {
                let card = self
                    .rig()
                    .find(|p| !p.suppressed && Some(&p.uid) == a.card.as_ref())?;
                let after = self.accounts_after(site, None, Some(card), false);
                let ice = run.ice.as_ref().map_or("", |ice| ice.uid.as_str());
                let cash = bank.ordinary + bank.program.usable_by(self.rig(), ice)
                    - after.ordinary
                    - after
                        .program
                        .usable_by(self.rig().filter(|p| p.uid != card.uid), ice);
                let muted = Seat {
                    retired: Some(card),
                    estimates: Default::default(),
                    new_server: Server::default(),
                    ..*self
                };
                let extra = if matches!(site.id.as_str(), "hq" | "rd")
                    && !run.no_access
                    && !card.has_active_children()
                {
                    let rd = site.id == "rd";
                    let available = if rd {
                        self.view.corp.deck as i64
                    } else {
                        self.hand.len() as i64
                    };
                    self.central_quota(rd, false).width(0).min(available)
                        - muted.central_quota(rd, false).width(0).min(available)
                } else {
                    0
                };
                let value = cash + 3 * extra;
                (value > gift).then_some(value)
            });
        }
        let lease = effects(source, Event::RunStarted).find_map(|e| match e {
            Effect::Corp(CorpEffect::LeaseAttackedIce(count)) => Some(usize::from(count)),
            _ => None,
        });
        if !menu.iter().any(|a| a.answer == Some(true)) {
            // The payment and choosing the ice are separate decisions.
            // Restrict this to the live run, never the later derez.
            lease?;
            self.view.run.as_ref()?;
            return menu
                .iter()
                .enumerate()
                .filter(|(_, a)| {
                    a.kind == OfferKind::Select
                        && !a.unselect
                        && printed(*a).is_some_and(|f| f.kind == Kind::Ice)
                })
                .max_by_key(|(_, a)| printed(*a).and_then(|f| f.cost))
                .map(|(i, _)| i);
        }
        let yes = if self.practice
            && d.triggers.iter().any(|t| {
                t.on == Event::TurnStarted
                    && matches!(t.preview_key(), Some(TurnQuestion::ReturnToHand))
            }) {
            false
        } else if d.ice.is_some_and(|ice| ice.encounter_drain.is_some()) {
            self.view.runner.credits > 0
        } else {
            self.temporary_rez(lease?)
        };
        if !yes
            && let Some(i) = menu
                .iter()
                .position(|a| a.decline_scope() == Some(trace7_rules::terms::DeclineScope::Window))
        {
            return Some(i);
        }
        menu.iter().position(|a| a.answer == Some(yes))
    }
}
