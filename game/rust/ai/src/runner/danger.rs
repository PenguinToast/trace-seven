//! Differentiate damage taken during access from retaliation after a steal.
//! Victory prevents retaliation. It cannot undo a hit taken before the steal.
use super::*;
use trace7_rules::cards::preventable_damage;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Danger {
    Access,
    Steal,
}

impl Seat<'_> {
    pub(crate) fn central_danger(&self, server: &str, grip: i64) -> Option<Danger> {
        self.central_loss(server, grip, self.view.corp.credits, false)
    }

    pub(super) fn central_loss(
        &self,
        server: &str,
        grip: i64,
        bank: i64,
        include_price: bool,
    ) -> Option<Danger> {
        if !matches!(server, "rd" | "hq") || self.view.runner.deck == 0 {
            return None;
        }
        let list = self.opponent?;
        let c = &self.view.corp;
        let r = &self.view.runner;
        let mut risk = None;
        let identity = crate::tolls::retaliation(c.active_identity, 0);
        for &id in list.keys() {
            if self.memory.knowledge.copies(Some(list), id) == 0 {
                continue;
            }
            let Some(d) = definition(id) else { continue };
            if d.access_damage(AccessSite::pile(server), bank, 0) > grip
                && self.reachable_on_breach(server, id) != Some(false)
            {
                return Some(Danger::Access);
            }
            if id.card().kind != Kind::Agenda
                || i64::from(id.card().points.unwrap_or_default()) + r.points >= r.goal
            {
                continue;
            }
            let scored = c.scored.iter().filter(|copy| copy.id == Some(id)).count();
            let damage = identity + crate::tolls::retaliation(Some(id), scored);
            let fee = if include_price {
                i64::from(d.steal_net)
            } else {
                0
            };
            if damage as i64 + fee > grip && self.reachable_on_breach(server, id) != Some(false) {
                risk = Some(Danger::Steal);
            }
        }
        risk
    }

    /// A breach can cost grip and authorize operations that deal net damage
    /// next turn. Share the Corp's credits across the access and follow-up.
    /// Use a possible pair to build reserves, never to veto a winning run.
    pub(in crate::runner) fn draw_for_response(&self, grip: i64) -> bool {
        use trace7_rules::cards::behavior::Damage;
        use trace7_rules::play::{PlayForecast, Requirements};
        let Some(list) = self.opponent else {
            return false;
        };
        let c = &self.view.corp;
        let r = &self.view.runner;
        if c.deck == 0 || self.flatline_blocked() {
            return false;
        }
        let play = PlayForecast::after_success(c.points.max(r.points)).with_tags(r, r.tags);
        list.keys().any(|&id| {
            if id.card().kind != Kind::Operation {
                return false;
            }
            let Some(d) = definition(id) else {
                return false;
            };
            let [Effect::Damage(Damage::Net, n)] = d.play else {
                return false;
            };
            if !d.requires_previous_run() || play.requirements(d) != Requirements::Met {
                return false;
            }
            let fee = i64::from(id.card().cost.unwrap_or_default());
            let actions = i64::from(trace7_rules::printed_play_clicks(id));
            let copies = self.incoming_copies(id).min(2);
            (1..=copies).rev().any(|count| {
                let left = 3 - count * actions;
                let bank = c.credits - (count * fee - left - self.start_income()).max(0);
                if left < 0 || bank < 0 {
                    return false;
                }
                let net = i64::from(*n) * count;
                let reserve =
                    grip - (net - self.net_guard(i64::from(*n))).max(0) - self.start_damage();
                reserve < 0
                    || self.central_loss("rd", reserve, bank, true).is_some()
                    || c.hand_size > 0 && self.central_loss("hq", reserve, bank, true).is_some()
            })
        })
    }
}

mod grinder;
mod response;
mod survival;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::position;
    use trace7_rules::{Side::Runner, id};

    #[test]
    fn the_same_trap_threatens_a_root_and_rd_but_not_its_other_piles() {
        let mut v = position(Runner, "action");
        v.runner.deck = 8;
        v.corp.deck = 8;
        v.corp.hand_size = 1;
        let trap = id("reboot_kaede_ueno").unwrap();
        let list = List::from([(trap, 1)]);
        let mut m = Memory::default();
        m.knowledge.observe(&v, ARCHITECT, true);
        let seat = Seat::new(
            &v,
            &m,
            Context {
                level: ARCHITECT,
                practice: true,
                opponent: Some(&list),
                ..Default::default()
            },
        );
        assert_eq!(seat.central_danger("hq", 0), None);
        assert_eq!(seat.central_danger("rd", 0), Some(Danger::Access));
        assert_eq!(seat.central_danger("rd", 1), None);
        assert_eq!(seat.single_access_damage(trap, AccessSite::Installed, 0), 1);
        assert_eq!(seat.single_access_damage(trap, AccessSite::Archives, 0), 0);
    }

    #[test]
    fn access_damage_precedes_a_win_and_steal_damage_only_follows_a_nonwinning_steal() {
        let mut v = position(Runner, "action");
        v.corp.identity = Some(id("jinteki_restoring_humanity").unwrap());
        v.corp.active_identity = v.corp.identity;
        v.corp.deck = 8;
        v.runner.deck = 8;
        let risk = |v: &Observation, name: &str, n, grip| {
            let list = List::from([(id(name).unwrap(), n)]);
            let mut m = Memory::default();
            m.knowledge.observe(v, ARCHITECT, true);
            Seat::new(
                v,
                &m,
                Context {
                    level: ARCHITECT,
                    practice: true,
                    opponent: Some(&list),
                    ..Default::default()
                },
            )
            .central_danger("rd", grip)
        };
        v.corp.credits = 30;
        assert_eq!(risk(&v, "hedge_fund", 3, 0), None);
        v.corp.credits = 3;
        assert_eq!(risk(&v, "byte", 1, 2), None);
        v.corp.credits = 4;
        assert_eq!(risk(&v, "byte", 1, 2), Some(Danger::Access));
        assert_eq!(risk(&v, "fujii_asset_retrieval", 1, 1), Some(Danger::Steal));
        v.runner.points = v.runner.goal - 1;
        assert_eq!(risk(&v, "fujii_asset_retrieval", 1, 1), None);
        assert_eq!(risk(&v, "byte", 1, 2), Some(Danger::Access));
    }
}
