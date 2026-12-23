//! Price public changes that resolve before the Runner encounters a layer.
use super::*;

impl Seat<'_> {
    pub(in crate::corp) fn guard_for_run(&self, site: &Server, budget: i64, via: PrintId) -> Guard {
        self.guard_for_run_after(site, budget, via, None)
    }

    pub(in crate::corp) fn guard_for_run_after(
        &self,
        site: &Server,
        budget: i64,
        via: PrintId,
        outer: Option<&Seen>,
    ) -> Guard {
        let approaching = outer.into_iter().chain(site.ice.iter().rev());
        let changes = approaching
            .clone()
            .map(|ice| crate::runner::event_face(ice, &site.id, Some(via)))
            .collect::<Vec<_>>();
        let mut bypasses = definition(via).map_or(0, |d| {
            d.run_notes
                .bypasses
                .iter()
                .take_while(|b| b.click_prompt.is_none())
                .count()
        });
        let automatic = definition(via).and_then(|d| d.run_notes.automatic);
        let mut first = true;
        let mut layers = Vec::new();
        for (ice, face) in approaching.zip(&changes) {
            let ice = face.as_ref().unwrap_or(ice);
            if !ice.rezzed {
                if fee(ice) > budget {
                    continue;
                }
                if !ice.suppressed
                    && rules(ice).is_some_and(|d| {
                        d.stops_on_rez(|subtype| {
                            self.rig()
                                .any(|p| printed(p).is_some_and(|c| c.has_subtype(subtype)))
                        })
                    })
                {
                    return Guard {
                        paid: fee(ice),
                        stop: true,
                        ..Guard::default()
                    };
                }
            }
            let skip = match automatic {
                Some(BypassAt::Innermost) => {
                    site.ice.first().or(outer).is_some_and(|p| p.uid == ice.uid)
                }
                Some(BypassAt::First(_)) => first,
                None => bypasses > 0,
            };
            first = false;
            if skip && !crate::runner::bypass_blocked(ice, site) {
                bypasses = bypasses.saturating_sub(1);
            } else {
                layers.push(ice)
            }
        }
        let event = via.card().is_run_event();
        let grip = (self.view.runner.hand_size as i64
            - i64::from(event && self.view.run.is_none()))
        .max(0);
        self.defense_for_attack(
            site,
            budget,
            Layer::DuringRun(&layers),
            Tools::Current,
            0,
            Launch { grip, event },
        )
    }
}
