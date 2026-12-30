//! Public contributions a single Corp root can make to the next score.
//! Use the card's own turn steps with the current visible hand sizes and
//! hosted balance. The cost of buying or denying them belongs to each seat.
mod bank;
mod savings;
use super::*;
pub(crate) use bank::{AssetBank, empties_by_start};
pub(crate) use savings::{Savings, deposit};
use trace7_rules::cards::{Cost, Event, economy::start::Counts, effects};

pub(crate) fn debit(d: &Definition) -> Option<trace7_rules::cards::economy::Debit> {
    d.income_on(Event::Played).find_map(|effect| match effect {
        trace7_rules::cards::economy::Income::Debit(rule) => Some(rule),
        _ => None,
    })
}

pub(crate) struct GripStake {
    pub copies: usize,
    pub cards: i64,
    pub wins: bool,
}

/// Local rez support applies only to the other roots of its server.
pub(crate) fn root_discount(d: &Definition) -> i64 {
    d.modifiers
        .iter()
        .filter_map(|m| match *m {
            Modifier::RootRezDiscountHere(n) => Some(i64::from(n)),
            _ => None,
        })
        .sum()
}

/// A newly active account can fund a specific rez. This is never cash
/// for advancing or playing operations.
pub(crate) fn rez_balance(d: &Definition, card: PrintId) -> i64 {
    use trace7_rules::cards::bonuses::{Balance, Spend};
    let Some(account) = d.bonuses.recurring else {
        return 0;
    };
    match account.amount {
        Balance::Fixed(n) if (account.accepts)(Spend::Rez { card, here: false }) => i64::from(n),
        _ => 0,
    }
}

/// Cashing in one installed program trashes it. Quote the same rate
/// for an offered action, for later funding and for a Corp purge.
pub(crate) fn virus_sale_rate(a: &trace7_rules::cards::Ability) -> Option<i64> {
    use trace7_rules::cards::RunnerEffect;
    let [Effect::Runner(RunnerEffect::CashInVirus(n))] = a.effects() else {
        return None;
    };
    (a.cost == Cost::Click(1) && a.requirement.is_none() && a.extra.is_none())
        .then_some(i64::from(*n))
}

pub(crate) fn rig_income(id: PrintId, link: i64, unused: i64) -> i64 {
    use trace7_rules::cards::RunnerEffect;
    effects(id, Event::TurnStarted)
        .filter_map(|e| match e {
            Effect::Gain(amount)
                if definition(id)
                    .and_then(|d| d.reaction(Event::TurnStarted))
                    .is_some_and(|r| r.enabled_by_memory(unused)) =>
            {
                Some(i64::from(amount))
            }
            Effect::Runner(RunnerEffect::GainForLink { minimum, amount })
                if link >= i64::from(minimum) =>
            {
                Some(i64::from(amount))
            }
            _ => None,
        })
        .sum()
}

/// A click spent now can return several clicks in the same action phase.
/// The source trashes itself, so each installed copy is available once.
pub(crate) fn stored_clicks(d: &Definition) -> Option<i64> {
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.effects()) {
            (Cost::ClickAndTrash(1), [Effect::GainClicks(n)]) if *n > 1 => Some(i64::from(*n) - 1),
            _ => None,
        })
}

/// A draw engine can replace an ordinary draw without spending more clicks.
pub(crate) fn click_draw(d: &Definition) -> Option<(&trace7_rules::cards::Ability, i64)> {
    d.abilities
        .iter()
        .find_map(|a| match (a.cost, a.effects()) {
            (Cost::Click(1), [Effect::Draw(n)])
                if *n > 1 && a.extra.is_none() && a.requirement.is_none() =>
            {
                Some((a, i64::from(*n)))
            }
            _ => None,
        })
}

#[derive(Clone, Copy)]
pub(crate) struct StartBonus {
    pub credits: i64,
    pub draw: i64,
    pub returns: bool,
}

impl StartBonus {
    /// A returning asset only contributes once. The other callbacks
    /// require a bare server. Leave room for the mandatory draw.
    pub fn available(self, bare: bool, deck: i64) -> bool {
        (self.returns || bare) && (self.draw == 0 || deck > self.draw + 1)
    }
}

pub(crate) fn start_bonus(d: &Definition) -> Option<StartBonus> {
    d.ai.iter().find_map(|hint| match *hint {
        Hint::UnprotectedStart { credits, draw } => Some(StartBonus {
            credits: credits.into(),
            draw: draw.into(),
            returns: false,
        }),
        Hint::ReturnWithCredits(credits) => Some(StartBonus {
            credits: credits.into(),
            draw: 0,
            returns: true,
        }),
        _ => None,
    })
}

pub(crate) fn tag_pressure(d: &Definition) -> bool {
    use trace7_rules::cards::combat::Impact;
    matches!(
        d.impact(
            Effect::Resolve(Event::OpponentTurnStarted),
            Default::default()
        ),
        Some(Impact::Tags(1..))
    )
}

pub(crate) fn steal_threat(d: &Definition) -> bool {
    d.timing.before_steal && d.ai.iter().any(|h| matches!(h, Hint::GlobalThreat))
}

pub(crate) fn start_modes(d: &Definition) -> Option<&trace7_rules::cards::orders::modes::Menu> {
    let trace7_rules::cards::orders::Rule::Modes(menu) = d.order_rule? else {
        return None;
    };
    (menu.public_trigger == Some(Event::TurnStarted)).then_some(menu)
}

/// The Corp chooses credits first even when other active assets
/// reduce the number of modes it can select.
pub(crate) fn mode_income(d: &Definition) -> Option<i64> {
    mode_credits(start_modes(d)?)
}

pub(crate) fn mode_credits(menu: &trace7_rules::cards::orders::modes::Menu) -> Option<i64> {
    credit_mode(menu).map(|(_, gain)| gain)
}

pub(crate) fn credit_mode(
    menu: &trace7_rules::cards::orders::modes::Menu,
) -> Option<(trace7_rules::cards::orders::modes::ModeId, i64)> {
    use trace7_rules::cards::orders::modes::Benefit;
    menu.rows
        .iter()
        .filter_map(|(id, benefit)| match benefit {
            Benefit::Credits(n) => Some((*id, i64::from(*n))),
            _ => None,
        })
        .max_by_key(|(id, n)| (*n, id.name()))
}

pub(crate) fn scores_from_archives(id: PrintId) -> bool {
    use trace7_rules::cards::{CorpEffect, Orders, orders::AgendaSource};
    effects(id, Event::Scored).any(|e| {
        matches!(
            e,
            Effect::Corp(CorpEffect::Orders(Orders::AddAgenda(
                AgendaSource::FacedownArchives { .. }
            )))
        )
    })
}

/// Removable tags can pay for a transfer. Read both the preferred
/// amount and the payout from the same quote as the legal menu.
pub(crate) fn tag_transfer(d: &Definition, tags: i64, cash: i64) -> Option<(i64, i64)> {
    let amount = d.amount.filter(|a| a.purpose == PickPurpose::RemoveTags)?;
    let budget = trace7_rules::cards::orders::Budget {
        removable_tags: tags.clamp(0, i16::MAX as i64) as i16,
        runner_credits: cash.clamp(0, i16::MAX as i64) as i16,
        ..Default::default()
    };
    let n = (amount.preferred)(budget, &mut std::iter::empty());
    let quote = amount.quote_for(budget, n)?;
    match quote.then.as_slice() {
        [Effect::TakeCredits(credits)] => Some((n.into(), i64::from(*credits).min(cash))),
        _ => None,
    }
}

pub(crate) fn draw_cap(d: &Definition) -> Option<i64> {
    d.modifiers
        .iter()
        .filter_map(|m| match m {
            Modifier::RunnerDrawLimit(n) => Some(i64::from(*n)),
            _ => None,
        })
        .min()
}

/// Credits from repeating this particular button for another click.
pub(crate) fn repeatable_gain(a: &trace7_rules::cards::Ability) -> Option<i64> {
    let [Effect::Gain(n)] = a.effects() else {
        return None;
    };
    (matches!(a.cost, Cost::Click(1)) && !a.once && a.requirement.is_none() && a.extra.is_none())
        .then_some(i64::from(*n))
}

/// Regular credits bought with one unrestricted click. Used when
/// purchasing an income engine and rebuilding either seat's estimate of
/// the Runner's bank after a contest.
pub(crate) fn repeatable_rate(id: PrintId) -> i64 {
    definition(id)
        .into_iter()
        .flat_map(|d| d.abilities.iter())
        .filter_map(repeatable_gain)
        .max()
        .unwrap_or(1)
        .max(1)
}

impl Seat<'_> {
    /// A selective discard can prepare two scores in one window.
    /// Infer the pairing from the Corp list, never from the hidden hand.
    pub(crate) fn archive_outlet(&self, d: &Definition) -> bool {
        let list = if self.corp() { self.own } else { self.opponent };
        matches!(
            d.order_rule,
            Some(trace7_rules::cards::orders::Rule::TrashOrReveal { .. })
        ) && list.is_some_and(|cards| {
            cards.iter().any(|(&id, &qty)| {
                qty > 0
                    && scores_from_archives(id)
                    && self
                        .view
                        .corp
                        .scored
                        .iter()
                        .chain(&self.view.runner.scored)
                        .filter(|c| c.print() == Some(id))
                        .count()
                        < qty as usize
            })
        })
    }

    /// Unrevealed guards signal possible demand to the Runner. For
    /// visible purchases, including the Corp's own HQ, check the actual
    /// spending restriction. Ignore another copy of the account.
    fn rez_demand(&self, source: PrintId, d: &Definition) -> bool {
        use trace7_rules::cards::bonuses::CreditScope;
        if !matches!(d.credit_scope, CreditScope::Rez | CreditScope::RezIce) {
            return false;
        }
        let purchase = |id: PrintId| {
            let printed = id.card();
            id != source
                && matches!(printed.kind, Kind::Ice | Kind::Asset | Kind::Upgrade)
                && printed.cost.is_some_and(|n| n > 0)
                && rez_balance(d, id) > 0
        };
        self.view.servers.iter().any(|s| {
            s.ice
                .iter()
                .any(|p| !p.rezzed && p.print().is_none_or(purchase))
                || s.root
                    .iter()
                    .any(|p| !p.rezzed && p.print().is_some_and(purchase))
        }) || self.corp() && self.hand.iter().any(|p| p.print().is_some_and(purchase))
    }

    /// Capping draws matters when rebuilding the grip competes with
    /// recurring pressure. Use only active public roots. A turn-start
    /// threat is a possibility, never guaranteed damage.
    pub(crate) fn draw_denial(&self, d: &Definition) -> bool {
        let Some(cap) = draw_cap(d) else {
            return false;
        };
        let r = &self.view.runner;
        if cap >= r.limit || cap >= r.deck {
            return false;
        }
        if r.hand_size as i64 + cap < r.limit && self.stack_loss_on_net() {
            return true;
        }
        if self.grip_stakes().any(|p| p.cards > cap) {
            return true;
        }
        self.view.servers.iter().any(|s| {
            s.root.iter().any(|p| {
                p.rezzed
                    && !p.suppressed
                    && (p
                        .id
                        .is_some_and(|id| Self::observer_trash_hit(id, true) > 0)
                        || s.ice.is_empty()
                            && rules(p).is_some_and(|d| d.timing.threatens_start.is_some()))
            })
        })
    }

    /// Unclaimed copies and grip needed to take one in a neutral central.
    pub(crate) fn grip_stakes(&self) -> impl Iterator<Item = GripStake> + '_ {
        let list = if self.corp() { self.own } else { self.opponent };
        // A steal that costs more cards than one turn can replace
        // pushes the next attack or deployment into a later turn.
        let c = &self.view.corp;
        let r = &self.view.runner;
        list.into_iter().flatten().filter_map(move |(&id, &count)| {
            if id.card().kind != Kind::Agenda || count == 0 {
                return None;
            }
            let taken = c
                .scored
                .iter()
                .chain(&r.scored)
                .chain(&c.other)
                .filter(|p| p.print() == Some(id))
                .count();
            if taken >= count as usize {
                return None;
            }
            let d = definition(id)?;
            let entry = crate::prizes::entry_cards(
                d,
                trace7_rules::cards::combat::AccessSite::pile("rd"),
                c.credits,
                0,
            );
            let wins = near_win(r, crate::prizes::prize(id, false)? as i64);
            let reply = if wins {
                0
            } else {
                self.theft_hit(id, true, &mut 0, &mut 0)
            };
            Some(GripStake {
                copies: count as usize - taken,
                cards: entry + reply,
                wins,
            })
        })
    }

    pub(crate) fn scoring_asset(&self, id: Option<PrintId>, d: &Definition) -> bool {
        let corp = if self.corp() { self.own } else { self.opponent };
        steal_threat(d)
            || id.is_some_and(|id| countdown(id).is_some_and(|n| self.clock_pays(id, n)))
            || crate::corp::public_transfer(d).is_some() && self.needs_public_transfer()
            || self.draw_denial(d)
            || id.is_some_and(|id| self.rez_demand(id, d) || self.asset_engine(id))
            || mode_income(d).unwrap_or_default() > 0
            // This contingent payment can be denied by running there
            // first. It is valuable, but not part of start_income.
            || d.first_runner_click_income().is_some_and(|n| n > 0)
            || d.archive_recovery().is_some() && click_draw(d).is_some()
            || d.draw_after_look(false).is_some() && self.view.corp.deck >= 2
            || id.is_some_and(crate::corp::grants_install)
            || d.modifiers.contains(&Modifier::FirstDoubleDiscount)
                && corp.is_some_and(|list| list.keys().any(|id| id.card().has_subtype("double")))
    }

    /// A threatened tag can be bought out. This prices the engine,
    /// without treating a prospective tag as already applied.
    pub(crate) fn live_tag_pressure(&self) -> bool {
        self.view.runner.effective_tags() > 0
            || self
                .view
                .servers
                .iter()
                .flat_map(|s| &s.root)
                .any(|p| p.rezzed && !p.suppressed && rules(p).is_some_and(tag_pressure))
    }

    pub(crate) fn tempo_asset(&self, d: &Definition) -> bool {
        self.archive_outlet(d)
            || d.repeat_refund().is_some()
            || stored_clicks(d).is_some()
            || development_payout(d).is_some_and(|p| self.view.corp.deck > p.draw)
    }

    pub(crate) fn next_payment(&self, d: &Definition, hosted: i64) -> i64 {
        d.start_income(Counts {
            hq: self.view.corp.hand_size,
            grip: self.view.runner.hand_size,
            hosted,
        })
    }

    pub(crate) fn live_bonus(&self, asset: &Seen) -> Option<StartBonus> {
        let bonus = start_bonus(rules(asset)?)?;
        let site = self
            .view
            .servers
            .iter()
            .find(|s| s.root.iter().any(|p| p.uid == asset.uid))?;
        (!asset.suppressed && bonus.available(site.ice.is_empty(), self.view.corp.deck))
            .then_some(bonus)
    }

    /// An installed host can take several other sources with it.
    pub(crate) fn root_income(&self, source: &Seen) -> i64 {
        std::iter::once(source)
            .chain(&source.hosted)
            .filter(|p| p.rezzed && !p.suppressed)
            .filter_map(|p| {
                let d = rules(p)?;
                Some(
                    self.next_payment(d, p.counters.credit)
                        + mode_income(d).unwrap_or_default()
                        + self.live_bonus(p).map_or(0, |bonus| bonus.credits),
                )
            })
            .sum()
    }

    /// Only include cash available before paying for advances. A loaded
    /// but uncollected balance or a hypothetical rez isn't spendable cash.
    pub(crate) fn start_income(&self) -> i64 {
        self.view
            .servers
            .iter()
            .flat_map(|s| &s.root)
            .map(|p| self.root_income(p))
            .sum()
    }
}

/// Power countdowns only advance while the asset is active. Their
/// completion may award a point, damage, an install or credits. Do not
/// book any of those benefits as spendable start-of-turn income.
pub(crate) fn countdown(id: PrintId) -> Option<i64> {
    use trace7_rules::cards::CorpEffect;
    if id.card().kind != Kind::Asset
        || !definition(id)?
            .triggers
            .iter()
            .any(|t| t.on == Event::Emptied)
        || !effects(id, Event::TurnStarted).any(|e| matches!(e, Effect::Countdown))
    {
        return None;
    }
    effects(id, Event::Rezzed).find_map(|e| match e {
        Effect::Corp(CorpEffect::LoadPower(n) | CorpEffect::ChangePower(n)) if n > 0 => {
            Some(i64::from(n))
        }
        _ => None,
    })
}

impl Seat<'_> {
    /// The last counter resolves before the mandatory draw. Both
    /// players can see an installed, reusable prevention effect.
    pub(crate) fn clock_pays(&self, id: PrintId, turns: i64) -> bool {
        if turns <= 0 || self.view.corp.deck < turns - 1 {
            return false;
        }
        let mut hits = false;
        for effect in effects(id, Event::Emptied) {
            match effect {
                Effect::TrashSelf => {}
                Effect::Damage(kind, n) if self.free_protection(kind, n as usize) => hits = true,
                _ => return true,
            }
        }
        // Opaque final effects (such as entering the score area) still
        // have value. Discount only a fully covered damage payout.
        !hits
    }
}

/// Count only the unconditional income and draw. Optional installs
/// and a granted play must still be funded from the resulting pool.
pub(crate) struct DevelopmentPayout {
    pub clicks: i64,
    pub gain: i64,
    pub draw: i64,
}

pub(crate) fn development_payout(d: &Definition) -> Option<DevelopmentPayout> {
    if !d.ai.iter().any(|h| matches!(h, Hint::RemoteDevelopment)) {
        return None;
    }
    let [a] = d.abilities else { return None };
    match (a.cost, a.effects()) {
        (Cost::ClickAndTrash(n), [Effect::Gain(g), Effect::Draw(draw), ..])
            if a.requirement.is_none() && a.extra.is_none() =>
        {
            Some(DevelopmentPayout {
                clicks: n.into(),
                gain: (*g).into(),
                draw: (*draw).into(),
            })
        }
        _ => None,
    }
}

/// A dedicated asset paid on the first launch. This is not automatic
/// turn income: no run means no payment, including for advancement.
pub(crate) fn opening_income(id: PrintId) -> Option<i64> {
    let d = definition(id)?;
    if id.card().kind != Kind::Asset
        || !d.abilities.is_empty()
        || d.triggers.len() != 1
        || d.triggers[0].on != Event::FirstRunStarted
    {
        return None;
    }
    match effects(id, Event::FirstRunStarted).next()? {
        Effect::Gain(n) if n > 0 => Some(n.into()),
        _ => None,
    }
}

impl Seat<'_> {
    /// Estimate up to three contested Runner turns. On access the
    /// current payment is already in the Corp's bank.
    pub(crate) fn opening_surplus(&self, n: i64) -> i64 {
        let pending = self.view.active.is_corp() || !self.view.runner.ran_this_turn;
        n * (self.view.corp.deck + i64::from(pending)).clamp(0, 3)
    }

    /// The first launch pays before the first ice can be rezzed.
    /// During a run the actual balance already includes that receipt.
    pub(crate) fn opening_bank(&self) -> i64 {
        *self.estimates.opening_bank.get_or_init(|| {
            let v = self.view;
            let mut cash = v.corp.credits;
            if v.run.is_none() && (v.active.is_corp() || !v.runner.ran_this_turn) {
                cash += v
                    .servers
                    .iter()
                    .flat_map(|s| &s.root)
                    .filter(|p| p.rezzed && !p.suppressed)
                    .filter_map(|p| opening_income(p.print()?))
                    .sum::<i64>();
            }
            cash
        })
    }
}
