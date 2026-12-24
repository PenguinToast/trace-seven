//! One Corp bank pays for the defending ice, upgrades and trace bids.
//! For a visible winning agenda, the Runner must cover every funded
//! response. No hidden identity is inferred from the public list.
use super::*;
use crate::prizes::SiteTax;

const MAX_REPLIES: usize = 32;

#[derive(Clone, Copy, Default)]
struct Reply {
    bank: i64,
    discount: i64,
    bonus: i64,
    trace: i64,
    tax: SiteTax,
    passage: Spend,
}

#[derive(Default)]
struct Upgrade {
    discount: i64,
    bonus: i64,
    trace: i64,
}

impl Upgrade {
    fn read(card: &Seen) -> Option<Self> {
        let mut data = Self::default();
        let d = rules(card)?;
        data.trace = access_trace::restriction(card).unwrap_or_default();
        for m in d.modifiers {
            match *m {
                Modifier::RootRezDiscountHere(n) => data.discount += i64::from(n),
                Modifier::TraceStrengthHere(n) => data.bonus += i64::from(n),
                _ => (),
            }
        }
        Some(data)
    }
}

fn activate(
    replies: &mut Vec<Reply>,
    price: i64,
    mut update: impl FnMut(&mut Reply),
) -> Option<()> {
    let len = replies.len();
    for i in 0..len {
        let mut reply = replies[i];
        let cost = (price - reply.discount).max(0);
        if cost > reply.bank {
            continue;
        }
        reply.bank -= cost;
        update(&mut reply);
        if replies.len() == MAX_REPLIES {
            return None;
        }
        replies.push(reply);
    }
    Some(())
}

impl Seat<'_> {
    /// A closed quote is only available when all layers can be priced
    /// without guessing a print, mandatory choice or new installation.
    pub(in crate::runner) fn defended_steal(
        &self,
        site: &Server,
        tool: Option<&Seen>,
    ) -> Option<Spend> {
        if self.level != ARCHITECT
            || self.view.run.is_some()
            || site_tolls(site).next().is_some()
            || matches!(site.id.as_str(), "hq" | "rd" | "archives")
            || !site
                .root
                .iter()
                .any(|p| !p.rezzed && printed(p).is_some_and(|c| c.kind == Kind::Upgrade))
            || !site.root.iter().any(agenda)
        {
            return None;
        }
        let mut opening = Reply {
            bank: self.view.corp.credits,
            tax: SiteTax::active(site),
            ..Default::default()
        };
        let mut upgrades = Vec::new();
        let mut active_discount = 0;
        for p in site.root.iter().filter(|p| !p.suppressed) {
            let id = p.print()?;
            let card = id.card();
            if card.kind != Kind::Upgrade {
                continue;
            }
            let u = Upgrade::read(p)?;
            if p.rezzed {
                active_discount += u.discount;
                opening.bonus += u.bonus;
                opening.trace += u.trace;
            } else if u.trace + u.bonus + u.discount > 0
                || SiteTax::from_print(id) != SiteTax::default()
            {
                if card.unique
                    && self.view.servers.iter().any(|s| {
                        s.root
                            .iter()
                            .any(|other| other.rezzed && other.id == Some(id))
                    })
                {
                    return None;
                }
                // Two possible copies of a unique upgrade cannot both
                // contribute to the same defense.
                if !card.unique || !upgrades.iter().any(|(seen, _)| *seen == id) {
                    upgrades.push((id, u));
                }
            }
        }
        if upgrades.is_empty() {
            return None;
        }
        opening.passage.credits += tolls::passing(site) * site.ice.len() as i64;
        let mut replies = vec![opening];
        for guard in &site.ice {
            let id = guard.print()?;
            let potential;
            let layer = if guard.rezzed {
                guard
            } else {
                potential = horizon::possible_layer(guard, id, &site.id);
                &potential
            };
            if !guard.rezzed && layer.subs.is_empty() && !layer.suppressed {
                return None;
            }
            let pass = self.cross_layer(layer, tool, site.ice.len() > 1)?;
            let pay = |r: &mut Reply| {
                r.passage.credits += pass.credits;
                r.passage.clicks += pass.clicks;
                r.passage.cards += pass.cards;
            };
            if guard.rezzed {
                for r in &mut replies {
                    pay(r);
                }
            } else {
                let price = guard.rez_cost.or_else(|| id.card().cost.map(i64::from))?;
                activate(&mut replies, price, pay)?;
            }
        }
        upgrades.sort_by_key(|(_, u)| std::cmp::Reverse(u.discount));
        for r in &mut replies {
            r.discount = active_discount;
        }
        for (id, u) in upgrades {
            activate(&mut replies, i64::from(id.card().cost?), |r| {
                r.discount += u.discount;
                r.bonus += u.bonus;
                r.trace += u.trace;
                r.tax.add(id);
            })?;
        }
        let mut required = Spend::default();
        let success = self.successful_run_income(&site.id);
        for reply in replies {
            let agenda = self.priced_steal(site, None, reply.tax);
            if agenda.points == 0 {
                return None;
            }
            let trace = if reply.trace > 0 {
                (reply.trace + reply.bonus + reply.bank + self.corp_trace_accounts()
                    - self.view.runner.link
                    - self.trace_accounts())
                .max(0)
            } else {
                0
            };
            let at_access = (trace + agenda.spend.credits - success).max(0);
            required.credits = required
                .credits
                .max(reply.passage.credits + at_access - self.view.corp.bad_pub);
            required.clicks = required
                .clicks
                .max(reply.passage.clicks + agenda.spend.clicks);
            required.cards = required.cards.max(reply.passage.cards + agenda.spend.cards);
        }
        Some(required)
    }
}
