//! Quote the next window using the engine's own card predicates and price
//! sources. No Smart timing preference or hidden Runner input is needed.
use super::*;
use crate::{Event, Kind, run::Window};

impl Board<'_> {
    /// Use the same physical subject and activation as the trigger queue.
    /// Project only known outcomes. A later choice can still be declined
    /// or lose its targets during an earlier simultaneous reaction.
    fn ice_reactions(&self, p: &Piece, terms: &mut Rez) {
        use trace7_cards::{CorpEffect::*, Effect, Selection};
        let g = self.g;
        let mut choices = Vec::new();
        for t in g.own_rez_triggers(p, g.rez_site(p.uid)) {
            terms.reaction.get_or_insert(t.event);
            let effects =
                trace7_cards::effects_on(g.ability_print(p), t.event, Some(p.uid), Some(p.id));
            for effect in effects {
                let impact = match effect {
                    Effect::Tag(n) => IceRez::Tag(n),
                    Effect::Damage(_, n) => IceRez::Damage(n),
                    Effect::Gain(n) => IceRez::Gain(n),
                    Effect::LoseClicks(crate::Side::Runner, n) => IceRez::LoseClicks(n),
                    Effect::Corp(Purge) => IceRez::Purge,
                    Effect::Corp(
                        choice @ (OptionalTrashTrojan
                        | OptionalTrashResource
                        | SelectCards(Selection::TrashFromHq)),
                    ) => {
                        choices.clear();
                        crate::corp_extra::options(g, p.uid, choice, &mut choices);
                        if !choices.iter().any(|a| matches!(a, Action::Select(_))) {
                            continue;
                        }
                        if matches!(choice, SelectCards(_)) {
                            IceRez::MayTrashFromHq
                        } else {
                            IceRez::MayTrashRunnerCard
                        }
                    }
                    _ => continue,
                };
                terms.ice.push(impact);
            }
        }
    }

    pub(super) fn rez_terms(&self, p: &Piece, price: i16) -> Rez {
        let g = self.g;
        let mut terms = Rez::default();
        if price > 0 {
            terms.funding = g.rez_accounts(p.uid);
        }
        if g.suppressed(p.uid) {
            return terms;
        }
        if p.id.card().kind == Kind::Ice {
            self.ice_reactions(p, &mut terms);
            return terms;
        }
        if g.phase == Phase::Start {
            if g.active.is_corp() {
                terms.reaction = g
                    .matches_trigger(p, Event::TurnStarted)
                    .then_some(Event::TurnStarted);
            } else if g.runner.clicks > 0 {
                if g.first_runner_click_pending() {
                    terms.first_click_income = definition(p.id)
                        .and_then(|d| d.first_runner_click_income())
                        .unwrap_or(0);
                }
                terms.reaction = g
                    .matches_trigger(p, Event::RunnerCreditAction)
                    .then_some(Event::RunnerCreditAction);
            }
        }
        let Some(r) = g.run.as_ref().filter(|_| g.phase == Phase::Run) else {
            return terms;
        };
        let here = g
            .server(&r.server)
            .is_some_and(|s| s.root.iter().any(|q| q.uid == p.uid));
        if r.phase == Window::ApproachIce
            && let Some(ice) = r.ice.and_then(|uid| g.piece(uid))
        {
            terms.with_ice = g.supported_ice_price(p, price, ice, here);
        }
        if r.phase == Window::ApproachServer
            && !r.access_blocked()
            && let Some(site) = g.installed_site(p.uid)
            && run::root_at_risk(g, r, &site.id)
        {
            terms.at_risk = true;
            terms.can_steal = run::may_steal(g, r, false)
                && (!g.steal_restricted_outside_archives() || site.id == "archives");
            if let Some(hit) = definition(p.id).and_then(|d| d.rezzed_damage())
                && hit.available(true, g.corp.credits - (price - terms.funding).max(0))
                && r.can_access_root(g, site, p.uid)
                && trace7_cards::combat::AccessSite::Installed
                    .events()
                    .iter()
                    .any(|&event| g.matches_subject(p, event, Some(p.uid)))
            {
                terms.access_damage = Some(hit);
            }
        }
        if !here {
            return terms;
        }
        terms.reaction = match r.phase {
            Window::ApproachServer => r.root_arrival(g, p).or_else(|| {
                (!r.success_blocked(g) && g.matches_trigger(p, Event::SuccessfulRun))
                    .then_some(Event::SuccessfulRun)
            }),
            Window::ApproachIce
                if r.position == 1 && g.matches_trigger(p, Event::PassedAllIceHere) =>
            {
                Some(Event::PassedAllIceHere)
            }
            Window::Initiation | Window::Inward
                if r.position == 0 && g.matches_trigger(p, Event::PassedAllIceHere) =>
            {
                Some(Event::PassedAllIceHere)
            }
            Window::ApproachIce
                if r.ice
                    .and_then(|uid| g.piece(uid))
                    .is_some_and(|ice| ice.rezzed)
                    && g.matches_subject(p, Event::PassedHere, r.ice) =>
            {
                Some(Event::PassedHere)
            }
            Window::ApproachIce if g.matches_subject(p, Event::PassedIceHere, r.ice) => {
                Some(Event::PassedIceHere)
            }
            _ => None,
        };
        terms
    }
}
