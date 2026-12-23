//! Rank pairs of ice before making the first selection. The mandatory
//! follow-up excludes the first target, including after a restore.
use super::*;
use trace7_rules::cards::ai::Setup;

struct Defender<'a> {
    lane: &'a str,
    index: Option<usize>,
    value: i64,
    price: i64,
}

impl Seat<'_> {
    fn exchange_priority(&self, site: &Server) -> i64 {
        match site.id.as_str() {
            "rd" if self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| {
                    d.ai.iter()
                        .any(|h| matches!(h, Hint::Setup(Setup::GrowingAccess)))
                }) =>
            {
                40
            }
            "rd" => 20,
            "hq" if self.hq_win_density(site) >= 1. / 3. => 50,
            "hq" if self
                .rig()
                .filter(|p| !p.suppressed)
                .filter_map(rules)
                .any(|d| {
                    d.modifiers
                        .iter()
                        .any(|m| matches!(m, Modifier::FirstBreachHq(_)))
                }) =>
            {
                30
            }
            "hq" => 18,
            "archives" => 0,
            _ if site.root.iter().any(|p| p.counters.advancement > 0) => 30,
            _ => 10,
        }
    }

    pub(crate) fn exchange_ice(&self) -> Option<usize> {
        if self.view.phase != "choice" {
            return None;
        }
        let source = self.view.focus.as_ref()?;
        let d = rules(source)?;
        let exchange = d.ice_exchange;
        let pairs = matches!(
            d.run_notes.instead,
            Some(trace7_rules::cards::selection::Instead::SwapPairs(_))
        ) || trace7_rules::cards::effects(source.id?, trace7_rules::Event::Scored)
            .any(|e| matches!(e, Effect::Corp(trace7_rules::cards::CorpEffect::SwapIce(_))));
        if exchange.is_none() && !pairs {
            return None;
        }
        let offers = &self.view.offers;
        let decline = offers
            .iter()
            .position(|o| o.kind == "choice" && o.card.is_none());
        let mut defenders = Vec::new();
        for site in &self.view.servers {
            let value = self.exchange_priority(site);
            for ice in &site.ice {
                let index = offers
                    .iter()
                    .position(|o| o.card.as_ref() == Some(&ice.uid));
                let price = if ice.id.is_none() {
                    4
                } else {
                    self.route_price(ice).unwrap_or(9).min(9)
                };
                defenders.push(Defender {
                    lane: &site.id,
                    index,
                    value,
                    price,
                });
            }
        }
        // Pair selection allows cancelling the second pick too. The
        // first copy is the sole defender absent from this second menu.
        let missing = defenders.iter().filter(|d| d.index.is_none()).count();
        let fixed = decline.is_none()
            || pairs && missing == 1
            || exchange.is_some_and(|exchange| {
                !matches!(
                    exchange.terms.first,
                    trace7_rules::cards::selection::IceScope::Installed
                )
            });
        if fixed && missing != 1 {
            return None;
        }
        let mut best = decline.map(|i| (0, i));
        for a in &defenders {
            let Some(i) = a.index else { continue };
            for b in &defenders {
                if a.lane == b.lane || b.index.is_none() != fixed {
                    continue;
                }
                let gain =
                    (a.price - b.price) * (a.value - b.value) * if self.corp() { -1 } else { 1 };
                if best.is_none_or(|(score, _)| gain > score) {
                    best = Some((gain, i));
                }
            }
        }
        best.map(|(_, index)| index)
    }
}
