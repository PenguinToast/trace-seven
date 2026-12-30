//! A new installation can enable an activation or change an existing
//! run. Quote those choices on the projected rig and reserve the
//! actions they actually consume, including any necessary recovery.
use super::*;
use race::Wallet;

impl Seat<'_> {
    /// The current bids omit the activation the install will grant and
    /// price today's breaches without its extra cards. Quote the new
    /// paths on the installed rig and keep time for the best live one.
    pub(super) fn new_attack_clicks(&self, tool: &Seen) -> i64 {
        let Some(d) = rules(tool) else { return 0 };
        let mut best = (0, 0);
        let mut consider = |score, visit: Option<alternatives::Arrival>, plan: Option<&Run>| {
            if score <= 0 || score < best.0 {
                return;
            }
            let Some(visit) = visit.filter(|v| v.succeeds && v.access.is_some()) else {
                return;
            };
            let paid = visit.wallet;
            if !self.reply_reachable(
                paid,
                visit.drawn,
                0,
                self.exposed_to_response(),
                self.view.corp.points.max(self.view.runner.points),
                false,
            ) {
                return;
            }
            let recovery = self.run_recovery(&visit.site, paid, plan);
            best = best.max((score, self.clicks - paid.clicks + recovery));
        };
        for b in d.abilities {
            let (Cost::Click(n), [Effect::StartRun(plan)]) = (b.cost, b.effects()) else {
                continue;
            };
            if b.extra.is_some()
                || b.requirement.is_some()
                || tool.counters.credit < i64::from(plan.take_on_success)
            {
                continue;
            }
            for name in ["hq", "rd", "archives"] {
                let allowed = match plan.target {
                    Target::UnrunCentral => self.memory.runs.visits(name) == 0,
                    Target::Any | Target::Central => true,
                    t => runs::attacks(t, name) || runs::fixed(t) == Some(name),
                };
                if !allowed {
                    continue;
                }
                let mut visit = None;
                let score = self.quote_route(
                    name,
                    tool.id,
                    0,
                    i64::from(n),
                    Some(plan),
                    Launch::Now,
                    Some(&mut visit),
                );
                consider(score, visit, Some(plan));
            }
        }
        let fresh = !self.view.runner.passage.breached_hq;
        for (name, size) in [
            ("hq", self.view.corp.hand_size as i64),
            ("rd", self.view.corp.deck),
        ] {
            if size < 2 || runs::breach_width(d, name, fresh) == 0 {
                continue;
            }
            for a in &self.view.offers {
                let plan = runs::run_plan(a);
                if a.early_answer
                    || a.secondary
                    || a.play_warning
                    || !(a.kind == OfferKind::Run && a.server.as_deref() == Some(name)
                        || plan.is_some_and(|r| runs::destinations(a, r.target).any(|s| s == name)))
                {
                    continue;
                }
                let mut visit = None;
                let score = self.quote_offer(a, name, 0, Launch::Now, Some(&mut visit));
                consider(score, visit, plan);
            }
        }
        best.1.max(0)
    }

    /// In addition to quoted tags, leave one optional recovery click
    /// if a still-possible paid rez can force a tag to continue. This
    /// reserves flexibility without identifying the covered guard.
    fn run_recovery(&self, name: &str, paid: Wallet, plan: Option<&Run>) -> i64 {
        if paid.clicks <= 0 || self.keep_tag(paid.tags.max(1)) {
            return 0;
        }
        if paid.tags > 0 {
            return paid.tags.min(paid.clicks);
        }
        if paid.cash < self.view.runner.basic_remove_tag_cost()
            || plan.is_some_and(|p| p.ice_rez_limit == Some(0))
        {
            return 0;
        }
        let pool = std::cell::OnceCell::new();
        let tax = plan.map_or(0, |p| i64::from(p.rez_tax));
        let possible = self
            .server(name)
            .ice
            .iter()
            .filter(|p| !p.rezzed && !p.suppressed)
            .any(|layer| {
                let can_tag = |id| {
                    let ice = horizon::possible_layer(layer, id, name);
                    ice.encounter_tag().is_some()
                        && horizon::layers::defense::fee(&ice) + tax <= self.view.corp.credits
                };
                match layer.print() {
                    Some(id) => can_tag(id),
                    None => pool
                        .get_or_init(|| self.available_guards())
                        .keys()
                        .copied()
                        .any(can_tag),
                }
            });
        i64::from(possible)
    }
}
