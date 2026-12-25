//! Funding decisions when the Corp is about to hand the turn
//! to the Runner. Price optional purchases against one attack.
use super::*;

impl Seat<'_> {
    fn exposed_prize(
        &self,
        site: &Server,
        cash: i64,
        outer: Option<&Seen>,
        target: &Seen,
        stake: f64,
    ) -> f64 {
        if stake <= 0. {
            return 0.;
        }
        let layer = outer.map_or(Layer::Current, Layer::Outside);
        stake * self.reveal_risk(site, layer, cash, 0, target)
    }

    /// A prompted payout creates no new install or draw. Price the
    /// best available attack before and after receiving the money.
    /// Unpriced awards receive no defensive bonus.
    pub(in crate::corp) fn funding_threshold(&self, cash: i64, extra: i64) -> f64 {
        self.funding_after(cash, extra, 0)
    }

    /// A paid operation can leave fewer non-agendas shielding HQ at
    /// either budget. Count the sample against the remaining hand.
    pub(in crate::corp) fn funding_after(&self, cash: i64, extra: i64, spent: usize) -> f64 {
        let raised = cash + extra;
        if extra <= 0
            || self.opponent.is_none()
            || !self.shared_hard_policy()
            || !self.view.servers.iter().any(|site| {
                let g = self.guard(site, raised);
                g.paid > cash
                    || site.root.iter().any(agenda)
                        && self.scoring_guard(site, g, raised).paid > cash
            })
        {
            return 0.;
        }
        let mut before = 0_f64;
        let mut after = 0_f64;
        for site in &self.view.servers {
            let prize;
            let (target, stake) = if matches!(site.id.as_str(), "hq" | "rd") {
                let Some(p) = self
                    .central_prizes(site, 0, spent, None)
                    .filter(|p| !p.partial)
                else {
                    continue;
                };
                prize = p;
                (&prize.target, prize.total)
            } else {
                let Some(p) = site.root.iter().find(|p| agenda(*p)) else {
                    continue;
                };
                let Some((_, stake)) = p.id.and_then(|id| self.attack_stake(site, id)) else {
                    continue;
                };
                (p, stake)
            };
            let risk = |n| self.exposed_prize(site, n, None, target, stake);
            before = before.max(risk(cash));
            after = after.max(risk(raised));
        }
        (before - after).max(0.)
    }

    /// Even without a scoring room, a last wage can pay for an
    /// otherwise unaffordable central layer. Compare the better of
    /// the Runner's two attacks. A campaign may wait to rez until
    /// after the probe so charge only its installation here.
    pub(in crate::corp) fn fund_central_reply(&self, first: usize) -> Option<(usize, f64)> {
        let a = &self.view.offers[first];
        let draw = a.kind == "draw";
        if self.clicks != 1
            || self.opponent.is_none()
            || self.own.is_none()
            || self.view.servers.iter().any(|s| s.root.iter().any(agenda))
        {
            return None;
        }
        // Installing an outer layer can consume precisely the
        // credit an inner layer needs. Include its actual added
        // protection, not just the debit.
        let central_ice = a.kind == "play"
            && matches!(a.server.as_deref(), Some("hq" | "rd"))
            && printed(a).is_some_and(|p| p.kind == Kind::Ice);
        let ice = if central_ice {
            let p = self.hand.iter().find(|p| Some(&p.uid) == a.card.as_ref())?;
            if !self.simple_wall(p) {
                return None;
            }
            Some(p)
        } else {
            if !draw && self.deferred_install(a).is_none() {
                return None;
            }
            None
        };
        let sites = ["hq", "rd"].map(|name| self.server(name));
        let b = self.credits - cost(a);
        let wage = self
            .view
            .offers
            .iter()
            .position(|b| b.kind == "credit" && legal(b))?;
        let raised = self.credits + 1;
        if !sites.iter().any(|s| self.guard(s, raised).paid > b) {
            return None;
        }
        let loss = |cash, draws, removed, outer: Option<&Seen>| -> Option<f64> {
            let mut exposed: f64 = 0.;
            for room in sites {
                let stake = self.central_prizes(room, draws, removed, None)?;
                if stake.partial {
                    return None;
                }
                let extra = outer.filter(|_| a.server.as_deref() == Some(&room.id));
                exposed =
                    exposed.max(self.exposed_prize(room, cash, extra, &stake.target, stake.total));
            }
            Some(exposed)
        };
        // After a basic draw the top moved. Assume unknown draws
        // dilute HQ, giving the incumbent full credit for cover.
        let before = loss(b, usize::from(draw), usize::from(!draw), ice)?;
        let after = loss(raised, 0, 0, None)?;
        (before > after).then_some((wage, before - after))
    }
}
