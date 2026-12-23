//! Known prize requiring a program sacrifice. Reuse the printed breaker
//! calculator after hypothetical installation, before the crossing.
use super::*;
use trace7_rules::cards::{Event, effects, ice::Strength};

/// A new, unhosted program just before attacking the chosen server. No
/// paid boosts, per-run uses, encounters, or clicks spent breaking yet.
struct Installation<'a> {
    board: &'a Observation,
    id: PrintId,
    target: &'a Server,
    retired: Option<&'a Seen>,
    grip: i16,
    core: i16,
}
impl Installation<'_> {
    fn installed(&self) -> impl Iterator<Item = PrintId> + '_ {
        self.board
            .rig
            .iter()
            .filter(|p| self.retired.is_none_or(|gone| gone.uid != p.uid))
            .filter_map(|p| p.id)
            .chain([self.id])
    }
    fn program(&self) -> Seen {
        let bonus = definition(self.id)
            .and_then(|d| d.strength)
            .map_or(0, |f| f(self));
        Seen {
            id: Some(self.id),
            installed_this_turn: true,
            strength: Some(
                i64::from(self.id.card().strength.unwrap_or_default()) + i64::from(bonus),
            ),
            ..Default::default()
        }
    }
}
impl Strength for Installation<'_> {
    fn core(&self) -> i16 {
        self.core
    }
    fn grip(&self) -> i16 {
        self.grip
    }
    fn installed_this_turn(&self) -> bool {
        true
    }
    fn used_this_turn(&self) -> bool {
        false
    }
    fn attacked_ice(&self) -> i16 {
        self.target.ice.len() as i16
    }
    fn programs(&self) -> i16 {
        self.installed()
            .filter(|i| i.card().kind == Kind::Program)
            .count() as i16
    }
    fn heap_subtype(&self, subtype: &str) -> i16 {
        self.board
            .runner
            .discard
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }
    fn installed_subtype(&self, subtype: &str) -> i16 {
        self.installed()
            .filter(|id| id.card().has_subtype(subtype))
            .count() as i16
    }
    fn icebreakers(&self) -> i16 {
        self.installed_subtype("icebreaker")
    }
    fn virtual_resources(&self) -> usize {
        self.installed()
            .filter(|id| id.card().kind == Kind::Resource && id.card().has_subtype("virtual"))
            .count()
    }
    fn unused_memory(&self) -> i16 {
        let r = &self.board.runner;
        (r.max_memory - r.memory
            + self
                .retired
                .and_then(printed)
                .and_then(|f| f.memory)
                .map_or(0, i64::from)
            - i64::from(self.id.card().memory.unwrap_or_default()))
        .max(0) as i16
    }
    fn tags(&self) -> i16 {
        self.board.runner.tags as i16
    }
    fn tagged(&self) -> bool {
        self.tags() > 0
    }
    fn hand(&self) -> usize {
        self.board.corp.hand_size
    }
    fn threat(&self) -> i16 {
        self.board.runner.points.max(self.board.corp.points) as i16
    }
    fn corp_points(&self) -> i16 {
        self.board.corp.points as i16
    }
    fn corp_credits(&self) -> i16 {
        self.board.corp.credits as i16
    }
    fn bad_publicity(&self) -> usize {
        self.board.corp.bad_pub as usize
    }
    fn faceup_archived_operations(&self, subtype: &str) -> usize {
        self.board
            .corp
            .discard
            .iter()
            .filter_map(|p| p.id)
            .filter(|id| id.card().kind == Kind::Operation && id.card().has_subtype(subtype))
            .count()
    }
    fn rezzed_assets(&self) -> usize {
        self.board
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .filter(|p| p.rezzed && printed(*p).is_some_and(|c| c.kind == Kind::Asset))
            .count()
    }
    fn rezzed_subtype(&self, subtype: &str) -> i16 {
        self.board
            .servers
            .iter()
            .flat_map(|s| s.root.iter().chain(&s.ice))
            .filter(|p| p.rezzed && printed(*p).is_some_and(|c| c.has_subtype(subtype)))
            .count() as i16
    }
    // Counters, run effects and the protected server belong to different
    // contexts from this unhosted, freshly installed program.
    fn printed_x(&self) -> i16 {
        0
    }
    fn power(&self) -> i16 {
        0
    }
    fn viruses(&self) -> i16 {
        0
    }
    fn advancement(&self) -> i16 {
        0
    }
    fn run_event(&self) -> bool {
        false
    }
    fn broke_with_clicks(&self) -> bool {
        false
    }
    fn lost_click(&self) -> bool {
        false
    }
    fn current_active(&self) -> bool {
        self.board
            .runner
            .other
            .iter()
            .chain(&self.board.corp.other)
            .any(|p| printed(p).is_some_and(|c| c.has_subtype("current")))
    }
    fn protecting_outermost(&self) -> bool {
        false
    }
    fn only_ice(&self) -> bool {
        false
    }
    fn server_name(&self) -> Option<&str> {
        None
    }
    fn protecting_count(&self) -> usize {
        0
    }
    fn matching_stack(&self) -> u8 {
        0
    }
    fn other_unrezzed_ice(&self) -> i16 {
        0
    }
}

impl Seat<'_> {
    /// Forecast from public Runner state after the search program has
    /// been trashed and the new tool receives its installation bonus.
    pub(crate) fn search_install(&self, id: PrintId, target: &Server, retired: &Seen) -> Seen {
        self.project_install(id, target, Some(retired))
    }

    pub(crate) fn project_install(
        &self,
        id: PrintId,
        target: &Server,
        retired: Option<&Seen>,
    ) -> Seen {
        Installation {
            board: self.view,
            id,
            target,
            retired,
            grip: self.view.runner.hand_size as i16,
            core: i16::from(self.view.runner.core),
        }
        .program()
    }
    pub(in crate::runner) fn program_for_steal(&self) -> Option<(usize, PrintId)> {
        let v = self.view;
        if self.clicks < 2
            || self.own.is_none()
            || self.opponent.is_none()
            || v.phase != "action"
            || v.run.is_some()
        {
            return None;
        }
        let site = self.server("archives");
        let prize = v.corp.discard.iter().filter_map(|p| p.id).find(|&id| {
            definition(id).is_some_and(|d| d.steal_trash.is_some())
                && prizes::prize(id, true).is_some_and(|p| near_win(&v.runner, p as i64))
        })?;
        let launch = v.offers.iter().position(|a| {
            a.kind == "run" && a.server.as_deref() == Some("archives") && !a.early_answer
        })?;
        let search = v.offers.iter().position(horizon::tutor);
        let r = &v.runner;
        let goal = self.price_with_rig(
            site,
            Some((prize, 0)),
            prizes::SiteTax::forecast(site, self.view.corp.credits),
            true,
        );
        if !near_win(r, goal.points) {
            return None;
        }
        let trip = Run {
            action: launch,
            server: site,
            prize: goal,
        };
        let mut choices = Vec::new();
        for tool in self.tools() {
            let install = tool.held.and_then(|slot| {
                v.offers
                    .iter()
                    .position(|a| a.kind == "play" && a.card.as_ref() == Some(&self.hand[slot].uid))
            });
            let seeking = tool.held.is_none();
            let Some(action) = (if seeking { search } else { install }) else {
                continue;
            };
            let a = &v.offers[action];
            let core = effects(tool.id, Event::Installed)
                .map(|eff| match eff {
                    Effect::Damage(trace7_rules::cards::behavior::Damage::Core, n) => {
                        i16::try_from(n).unwrap_or(i16::MAX)
                    }
                    _ => 0,
                })
                .sum::<i16>();
            let grip = self.hand.len() as i16 - 1 - core;
            if grip < 0 {
                continue;
            }
            let program = Installation {
                board: v,
                id: tool.id,
                target: site,
                retired: None,
                grip,
                core: i16::from(r.core) + core,
            }
            .program();
            let Some(travel) = self.route_cost(&trip, Some(&program), false) else {
                continue;
            };
            if travel.cards > i64::from(grip) {
                continue;
            }
            let price = tool.price + if seeking { cost(a) } else { 0 } + travel.credits;
            let deficit = (price - self.credits).max(0);
            let clicks = travel.clicks + deficit + a.click_cost.max(1) + i64::from(seeking);
            if clicks > self.clicks {
                continue;
            }
            let first = if deficit > 0 {
                let Some(credit) = v
                    .offers
                    .iter()
                    .position(|a| a.kind == "credit" && !a.early_answer)
                else {
                    continue;
                };
                credit
            } else {
                action
            };
            choices.push((clicks, price, first, tool.id));
        }
        choices
            .into_iter()
            .min_by_key(|(clicks, price, ..)| (*clicks, *price))
            .map(|(_, _, first, tool)| (first, tool))
    }
}
