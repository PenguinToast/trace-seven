//! Rank pairs of ice before making the first selection. The mandatory
//! follow-up excludes the first target, including after a restore.
use super::*;
use trace7_rules::cards::ai::Setup;

/// Both roles can offer repeatable exchanges. Only the first picker
/// finishes the sequence. On the second picker the same answer cancels
/// the half-completed swap and returns to the first picker.
pub(crate) fn repeatable_swap(v: &Observation) -> Option<(usize, bool)> {
    if v.phase != "choice" || v.ordering {
        return None;
    }
    let source = v.focus.as_ref()?;
    let d = rules(source)?;
    if !matches!(
        d.run_notes.instead,
        Some(trace7_rules::cards::selection::Instead::SwapPairs(_))
    ) && !trace7_rules::cards::effects(source.id?, trace7_rules::Event::Scored)
        .any(|e| matches!(e, Effect::Corp(trace7_rules::cards::CorpEffect::SwapIce(_))))
    {
        return None;
    }
    let finish = v.offers.iter().position(|o| {
        o.kind == "choice"
            && !o.early_answer
            && (o.answer == Some(false) || matches!(o.mode.as_deref(), Some("done" | "decline")))
    })?;
    let n = v.servers.iter().map(|s| s.ice.len()).sum::<usize>();
    let targets = v
        .offers
        .iter()
        .filter(|o| {
            o.kind == "select"
                && !o.early_answer
                && o.card.as_ref().is_some_and(|uid| {
                    v.servers
                        .iter()
                        .any(|s| s.ice.iter().any(|p| p.uid == *uid))
                })
        })
        .count();
    (targets > 0 && targets + 1 == v.offers.len() && (targets == n || targets + 1 == n))
        .then_some((finish, targets == n))
}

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
        let pairs = repeatable_swap(self.view).is_some();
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
                let price = if let Some(id) = ice.id {
                    if pairs {
                        // A swap changes live strength, breakers' route prices
                        // and even conditional stops. Use the printed difficulty
                        // for repeatable pairs so the reverse cannot also gain.
                        let covered = self
                            .rig()
                            .filter(|p| !p.suppressed)
                            .filter_map(rules)
                            .filter_map(|d| d.breaker)
                            .any(|b| b.class.subtype().is_none_or(|s| id.card().has_subtype(s)));
                        i64::from(id.card().strength.unwrap_or(0)) + if covered { 0 } else { 6 }
                    } else {
                        self.route_price(ice).unwrap_or(9).min(9)
                    }
                } else {
                    4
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
