//! Only ready aids with known costs may be spent. Bind a hosted or
//! designated ability to its physical ice before comparing layer prices.
use super::*;
use trace7_rules::cards::ability::Requirement;

#[derive(Clone, Copy)]
enum Restriction {
    None,
    Attached,
    Designated,
    EndRun,
    TraceBypass(i64),
    AfterBreak,
    Type(trace7_rules::cards::ability::BreakClasses),
    Eligible(fn(&trace7_rules::Card, i16) -> bool),
}

#[derive(Clone, Copy)]
enum Benefit<'a> {
    Trash(&'a Seen),
    Break {
        per: BreakLimit,
        repeat: bool,
        restriction: Restriction,
    },
    Reduce(i64),
    Grant,
}

pub(super) struct Aid<'a> {
    pub uid: &'a str,
    mark: Option<&'a str>,
    pub power: i64,
    pub virus: i64,
    pump: Option<(i64, i64, i64)>,
    pub uses: usize,
    pub clicks: i64,
    benefit: Benefit<'a>,
}

pub(crate) fn reduction(d: &Definition) -> Option<i64> {
    d.ai.iter().find_map(|h| match *h {
        Hint::RemoveToWeaken(n) if n > 0 => Some(i64::from(n)),
        _ => None,
    })
}

pub(crate) fn grant_fee(d: &Definition) -> Option<(usize, i64)> {
    d.abilities
        .iter()
        .enumerate()
        .find_map(|(i, a)| match (a.encounter(), a.cost) {
            (Some(Encounter::GrantSubtype), Cost::Virus(n))
                if a.once && n > 0 && a.requirement.is_none() =>
            {
                Some((i, i64::from(n)))
            }
            _ => None,
        })
}

impl<'a> Aid<'a> {
    pub fn grant(&self) -> Option<i64> {
        match self.benefit {
            Benefit::Grant => Some(self.virus),
            _ => None,
        }
    }
    pub fn identity(owner: IdentityText<'a>) -> Option<Self> {
        let d = definition(owner.print)?;
        d.abilities.iter().enumerate().find_map(|(index, a)| {
            let Encounter::ManualBreak(check) = a.encounter()? else {
                return None;
            };
            if !a.once
                || !matches!(a.cost, Cost::Pay(0))
                || a.requirement.is_some()
                || owner.used.get(index) == Some(&true)
            {
                return None;
            }
            Some(Self {
                uid: owner.uid,
                mark: None,
                power: 0,
                virus: 0,
                pump: None,
                uses: 1,
                clicks: 0,
                benefit: Benefit::Break {
                    per: BreakLimit::Fixed(1),
                    repeat: false,
                    restriction: Restriction::Eligible(check),
                },
            })
        })
    }
    pub fn active(
        source: &'a Seen,
        d: &Definition,
        seat: &Seat<'_>,
        viruses: i64,
        bank: i64,
    ) -> Option<Self> {
        use trace7_rules::cards::ice::InterfaceCost;
        if let Some(aid) = IdentityText::granted(source).and_then(Self::identity) {
            return Some(aid);
        }
        for m in d.modifiers {
            if let Modifier::ManualBreak(interface) = m
                && interface.end_run_only
                && interface.cost == InterfaceCost::TrashInstalled
            {
                if seat.break_locked(&source.uid) {
                    return None;
                }
                let uses = seat.sacrifice_supply();
                return (uses > 0).then_some(Self {
                    uid: &source.uid,
                    mark: None,
                    power: 0,
                    virus: 0,
                    pump: None,
                    uses,
                    clicks: 0,
                    benefit: Benefit::Break {
                        per: BreakLimit::Fixed(usize::from(interface.amount)),
                        repeat: true,
                        restriction: Restriction::EndRun,
                    },
                });
            }
        }
        if let Some(trace) = d.trace
            && matches!(trace.failure, [Effect::BypassEncounter])
            && !source.used.contains(&true)
        {
            let floor = seat.trace_floor(i64::from(trace.base));
            if floor + seat.view.corp.credits > bank {
                return None;
            }
            return Some(Self {
                uid: &source.uid,
                mark: None,
                power: 0,
                virus: 0,
                pump: None,
                uses: 1,
                clicks: 0,
                benefit: Benefit::Break {
                    per: BreakLimit::Any,
                    repeat: false,
                    restriction: Restriction::TraceBypass(floor.max(0)),
                },
            });
        }

        if let Some((index, fee)) = grant_fee(d) {
            // At the subtype prompt the cost and the turn limit have
            // already been paid. Requote the live ice, even at zero stock.
            let prepaid = seat.view.phase == "choice"
                && seat
                    .view
                    .focus
                    .as_ref()
                    .is_some_and(|f| f.uid == source.uid)
                && seat.view.run.as_ref().is_some_and(|r| r.ice.is_some());
            if !prepaid && (source.used.get(index) == Some(&true) || viruses < fee) {
                return None;
            }
            return Some(Self {
                uid: &source.uid,
                mark: None,
                power: 0,
                virus: if prepaid { 0 } else { fee },
                pump: None,
                uses: 1,
                clicks: 0,
                benefit: Benefit::Grant,
            });
        }
        if disrupt::removes_ice(d) {
            return Some(Self {
                uid: &source.uid,
                mark: None,
                power: 0,
                virus: 0,
                pump: None,
                uses: 1,
                clicks: 0,
                benefit: Benefit::Trash(source),
            });
        }
        if let Some(n) = reduction(d) {
            return Some(Self {
                uid: &source.uid,
                mark: None,
                power: 0,
                virus: 0,
                pump: None,
                uses: 1,
                clicks: 0,
                benefit: Benefit::Reduce(n),
            });
        }
        d.abilities.iter().enumerate().find_map(|(index, a)| {
            if a.once && source.used.get(index) == Some(&true) {
                return None;
            }
            let (count, repeatable, restriction) = match a.encounter()? {
                Encounter::Break {
                    count,
                    host_only,
                    repeatable,
                } => (
                    BreakLimit::Fixed(usize::from(count)),
                    repeatable,
                    match a.requirement {
                        None if host_only => Restriction::Attached,
                        None => Restriction::None,
                        Some(Requirement::MarkedIce(_)) => Restriction::Designated,
                        Some(Requirement::BrokenSubroutine) => Restriction::AfterBreak,
                        _ => return None,
                    },
                ),
                Encounter::BreakExcept => (BreakLimit::Any, false, Restriction::AfterBreak),
                Encounter::BreakType { class, count } if a.requirement.is_none() => (
                    BreakLimit::Fixed(usize::from(count)),
                    true,
                    Restriction::Type(class),
                ),
                Encounter::ManualBreak(check) if a.requirement.is_none() => {
                    (BreakLimit::Fixed(1), true, Restriction::Eligible(check))
                }
                _ => return None,
            };
            let uses = match a.cost {
                Cost::TrashAndPay(0) => 1,
                Cost::Click(_) if a.once => 1,
                Cost::Power(n) => source.counters.power.checked_div(i64::from(n))?,
                Cost::Virus(n) => viruses.checked_div(i64::from(n))?,
                _ => return None,
            };
            (uses > 0 && count != BreakLimit::Fixed(0)).then_some(Self {
                uid: &source.uid,
                mark: source.marked_ice.as_deref(),
                pump: if matches!(restriction, Restriction::Type(_)) {
                    let (amount, price) = d
                        .breaker
                        .map(|b| {
                            seat.break_conditions(EarlierBreaks::default()).quote(
                                d,
                                b,
                                seat.rig().filter_map(|p| p.id),
                                0,
                            )
                        })
                        .and_then(|b| match b.pump {
                            Pump::Fixed(n) => Some((i64::from(n), i64::from(b.pump_cost))),
                            _ => None,
                        })
                        .unwrap_or_default();
                    Some((source.strength?, amount, price))
                } else {
                    None
                },
                power: if let Cost::Power(n) = a.cost {
                    i64::from(n)
                } else {
                    0
                },
                virus: if let Cost::Virus(n) = a.cost {
                    i64::from(n)
                } else {
                    0
                },
                uses: if a.once { 1 } else { uses as usize },
                clicks: if let Cost::Click(n) = a.cost {
                    i64::from(n)
                } else {
                    0
                },
                benefit: Benefit::Break {
                    per: count,
                    repeat: repeatable,
                    restriction,
                },
            })
        })
    }

    pub fn boost_price(&self, strength: i64) -> Option<i64> {
        if let Benefit::Break {
            restriction: Restriction::TraceBypass(price),
            ..
        } = self.benefit
        {
            return Some(price);
        }
        let Some((base, step, price)) = self.pump else {
            return Some(0);
        };
        if base >= strength {
            return Some(0);
        }
        if step <= 0 {
            return None;
        }
        Some((strength - base + step - 1) / step * price)
    }
    pub fn trash(&self) -> Option<&'a Seen> {
        match self.benefit {
            Benefit::Trash(p) => Some(p),
            _ => None,
        }
    }

    pub fn reduction(&self) -> bool {
        matches!(self.benefit, Benefit::Reduce(_))
    }
    pub fn conditional(&self) -> bool {
        matches!(
            self.benefit,
            Benefit::Break {
                restriction: Restriction::AfterBreak,
                ..
            }
        )
    }
    fn eligible(&self, ice: &Seen, seat: &Seat<'_>) -> bool {
        match self.benefit {
            // A trash only combines with reductions, never partial breaks.
            Benefit::Trash(_) | Benefit::Grant => false,
            Benefit::Reduce(_) => !ice
                .live_text()
                .is_some_and(|d| d.modifiers.contains(&Modifier::CannotLower)),
            Benefit::Break { restriction, .. } => {
                if let Restriction::TraceBypass(_) = restriction {
                    return seat
                        .view
                        .servers
                        .iter()
                        .find(|s| s.ice.iter().any(|p| p.uid == ice.uid))
                        .is_some_and(|s| !central::bypass_blocked(ice, s));
                }
                if seat.break_locked(self.uid) || !seat.permits_break_source(ice, None) {
                    return false;
                }
                match restriction {
                    Restriction::Eligible(check) => printed(ice)
                        .is_some_and(|c| check(c, ice.strength.unwrap_or_default() as i16)),
                    Restriction::Type(classes) => {
                        classes.accepts(None, |class| matches_class(ice, class))
                    }
                    Restriction::Attached => ice.hosted.iter().any(|p| p.uid == self.uid),
                    Restriction::Designated => self.mark == Some(ice.uid.as_str()),
                    _ => true,
                }
            }
        }
    }
}

/// A conditional tool alone can never initiate a break. At least one
/// row must be covered by an ordinary breaker or unconditional tool.
#[derive(Default, Clone)]
pub(super) struct Assist {
    pub spend: Vec<(usize, usize)>,
    pub grant: Option<Grant>,
    pub virus: i64,
    pub reduction: i64,
    pub tags: i64,
    pub clicks: i64,
    pub discards: i64,
    pub printed: bool,
    any: usize,
    following: usize,
}
impl Assist {
    pub fn left(&self, ice: &Seen, rows: usize) -> usize {
        let first = self.any == 0 && !ice.subs.iter().any(|r| r.broken);
        rows.saturating_sub(self.any + self.following)
            .max(usize::from(first))
    }

    pub fn printed(&self, rows: usize, clicks: i64, discards: i64) -> Self {
        let mut result = self.clone();
        result.any += rows;
        result.clicks += clicks;
        result.discards = discards;
        result.printed = true;
        result
    }

    pub fn options(ice: &Seen, rows: usize, tools: &[Aid<'_>], seat: &Seat<'_>) -> Vec<Self> {
        let mut options = vec![Self::default()];
        for (i, t) in tools
            .iter()
            .enumerate()
            .filter(|(_, t)| t.eligible(ice, seat))
        {
            for j in 0..options.len() {
                let room = rows.saturating_sub(options[j].any + options[j].following);
                if room == 0 {
                    continue;
                }
                let (uses, width) = match t.benefit {
                    Benefit::Trash(_) | Benefit::Grant => continue,
                    Benefit::Reduce(_) => (
                        usize::from(ice.strength.unwrap_or(0) > options[j].reduction),
                        0,
                    ),
                    Benefit::Break {
                        per,
                        restriction,
                        repeat,
                    } => {
                        let eligible = if matches!(restriction, Restriction::EndRun) {
                            let stops = ice
                                .subs
                                .iter()
                                .filter(|r| !r.broken && !r.fired && r.effect.end == Some("run"))
                                .count();
                            room.min(stops)
                        } else {
                            room
                        };
                        let width = per.capacity(eligible);
                        if width == 0 {
                            continue;
                        }
                        let limit = if repeat { t.uses } else { 1 };
                        (eligible.div_ceil(width).min(limit), width)
                    }
                };
                for n in 1..=uses {
                    let mut added = options[j].clone();
                    match t.benefit {
                        Benefit::Trash(_) | Benefit::Grant => continue,
                        Benefit::Reduce(strength) => added.reduction += strength,
                        Benefit::Break { .. } if t.conditional() => added.following += n * width,
                        Benefit::Break { .. } => added.any += n * width,
                    }
                    added.clicks += t.clicks * n as i64;
                    added.virus += t.virus * n as i64;
                    added.spend.push((i, n));
                    options.push(added);
                }
            }
        }
        options
    }
}
