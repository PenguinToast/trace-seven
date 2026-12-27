//! Paid Runner abilities resolve without spending a click or advancing
//! the open window. Encounter-only costs are handled by the run rules.
use super::{Ability, Action, Cost, Game, INVALID, Result, Runner, Uid, active};
use crate::{eligibility, pay};

fn ability(g: &Game, uid: Uid, index: usize) -> Option<&'static Ability> {
    let (p, _) = paid_sources(g).find(|(p, _)| p.uid == uid && !g.paid_source_disabled(p))?;
    eligibility::paid(g, p, index)
}

fn price(a: &Ability) -> Option<i16> {
    if a.swap_target().is_some() || a.rehost_price().is_some() {
        return None;
    }
    match a.cost {
        Cost::Pay(cost) | Cost::TrashAndPay(cost) if cost > 0 => Some(cost),
        _ => None,
    }
}

impl Game {
    pub(crate) fn avoidable_for_credits(&self, source: Uid, unit: i16) -> i16 {
        let remaining = self
            .runner_state
            .tag_windows
            .last()
            .map_or(0, |window| window.remaining);
        (pay::ability(self, source) / unit).clamp(0, trace7_cards::tag_amount(remaining))
    }

    pub fn removable_for_credits(&self, source: Uid) -> i16 {
        let budget = pay::ability(self, source);
        budget.clamp(0, trace7_cards::tag_amount(self.runner.tags))
    }
}

pub fn ability_price(g: &Game, action: &Action) -> Option<(Uid, i16)> {
    if let Some(super::Pending::BoardTarget { source, paid: None }) = g.runner_pending
        && let Action::Runner(super::Choice::Pick(uid)) = *action
    {
        return super::targets::payment(g, source, uid);
    }
    if let Some(super::Pending::Protection(offer)) = &g.runner_pending {
        return offer.price(g, action);
    }
    if *action == Action::Answer(true)
        && let Some(prompt) = g.prompt
        && let crate::Effect::OfferDerezLock(target) = prompt.effect
    {
        let price = g.derez_lock_price(target)?;
        return (price > 0).then_some((prompt.source, price));
    }
    if *action == Action::Answer(true)
        && let Some(prompt) = g.prompt
        && let crate::Effect::OfferRevealDraw { target, price } = prompt.effect
        && g.corp.hand.iter().any(|p| p.uid == target)
    {
        return Some((prompt.source, price));
    }
    if let Some(prompt) = g.prompt
        && let crate::Effect::ChooseTags(trace7_cards::selection::TagOffer::PayToAvoid(unit)) =
            prompt.effect
        && let Action::Runner(super::Choice::Amount(n)) = *action
    {
        return (n > 0).then_some((prompt.source, n * unit));
    }
    if let Some(prompt) = g.prompt
        && let Some(quote) = g.breach_quote(action)
    {
        return quote
            .outcome
            .credits()
            .filter(|n| *n > 0)
            .map(|n| (prompt.source, n));
    }
    if let Some(prompt) = g.prompt
        && let crate::Effect::ChooseTags(trace7_cards::selection::TagOffer::PayToRemove) =
            prompt.effect
        && let Action::Runner(super::Choice::Amount(n)) = *action
    {
        return (n > 0).then_some((prompt.source, n));
    }
    if let (
        Some(
            super::Pending::MoveHost {
                source,
                price: Some(price),
                ..
            }
            | super::Pending::MoveProgram {
                source,
                swap_cost: Some(price),
                ..
            },
        ),
        Action::Runner(super::Choice::Pick(_)),
    ) = (&g.runner_pending, action)
    {
        return Some((*source, *price));
    }
    if let (
        Some(super::Pending::BuyPower { source, .. }),
        Action::Runner(super::Choice::Amount(n)),
    ) = (&g.runner_pending, action)
    {
        return (*n > 0).then_some((*source, *n));
    }
    let Action::Ability { uid, index } = *action else {
        return None;
    };
    Some((uid, price(ability(g, uid, index)?)?))
}

pub fn is_paid(g: &Game, uid: Uid, index: usize) -> bool {
    ability(g, uid, index).is_some()
}

// The resolving run event can offer paid abilities but is not an active
// breaker or host. Only active cards have printed encounter interactions.
fn paid_sources(g: &Game) -> impl Iterator<Item = (&crate::Piece, bool)> {
    active(g).map(|p| (p, true)).chain(
        g.runner
            .resolving
            .iter()
            .filter(move |p| g.run.as_ref().is_some_and(|r| r.source == Some(p.uid)))
            .map(|p| (p, false)),
    )
}

pub fn paid_abilities(g: &Game, out: &mut Vec<Action>) {
    paid_abilities_with(g, out, |_, _| {});
}

pub(crate) fn paid_abilities_with(
    g: &Game,
    out: &mut Vec<Action>,
    printed: impl Fn(&crate::Piece, &mut Vec<Action>),
) {
    for (p, active) in paid_sources(g).filter(|(p, _)| !g.paid_source_disabled(p)) {
        let start = out.len();
        eligibility::offer(g, p, out);
        if active {
            printed(p, out);
            // A printed break and a paid ability can come from two menu
            // builders on the same copy. Keep their declared order within
            // the card, before any instructions from a granting source.
            if out.len() > start + 1
                && let Some(def) = crate::definition(p.id)
                && (def.break_mode.is_some() || def.pump_order.is_some())
            {
                use crate::run::Choice;
                out[start..].sort_by_key(|action| match action {
                    Action::Encounter(Choice::Break { .. } | Choice::Alternate { .. }) => {
                        def.break_mode.and_then(|m| m.order).unwrap_or_default()
                    }
                    Action::Encounter(Choice::Pump { .. }) => def.pump_order.unwrap_or_default(),
                    Action::Ability { index, .. } => def
                        .ability(*index)
                        .and_then(|a| a.mode?.order)
                        .unwrap_or_default(),
                    _ => 0,
                });
            }
        }
        crate::run::granted::offers(g, p, out);
    }
}

pub fn resolve_paid(g: &mut Game, uid: Uid, index: usize) -> Result<()> {
    let a = ability(g, uid, index).ok_or(INVALID)?;
    g.record_program_use(uid);
    g.used_hardware(uid)?;
    resolve_bound(g, uid, index, a)
}

/// The activation already selected its source. Selecting the program
/// completes its additional cost and commits the whole payment at once.
pub(super) fn pay_program_trade(
    g: &mut Game,
    source: Uid,
    index: usize,
    program: Uid,
) -> Result<()> {
    let a = ability(g, source, index)
        .filter(|a| {
            a.requirement == Some(trace7_cards::ability::Requirement::ProgramTrade)
                && a.cost == Cost::TrashAndPay(0)
        })
        .ok_or(INVALID)?;
    g.effects(Runner, source, a.effects())?;
    g.trash_for_ability_with(source, program)
}

/// A printed strength ability and a breaker pump buy the same increase.
/// Capture its owner before any cost reaction can replace the program.
pub(super) fn effects(g: &mut Game, source: Uid, ability: &Ability) -> Result<()> {
    if let [crate::Effect::Runner(trace7_cards::RunnerEffect::Boost(amount))] = ability.effects() {
        let owner = crate::run::BoostOwner::capture(g, source)?;
        g.queue.push(crate::effects::Task::BoostAfterPayment {
            source,
            amount: *amount,
            owner: Some(owner),
        });
        return Ok(());
    }
    g.effects(Runner, source, ability.effects())
}

pub(crate) fn resolve_bound(
    g: &mut Game,
    uid: Uid,
    index: usize,
    a: &'static Ability,
) -> Result<()> {
    if let Some(discount) = a.release_discount() {
        return super::holding::pay_host(g, uid, discount);
    }
    if let Some((cost, amount)) = a.central_access_target() {
        return super::interrupt(
            g,
            super::Pending::CentralAccess {
                source: uid,
                amount,
                cost,
            },
        );
    }
    if let Some(price) = a.rehost_price() {
        return super::interrupt(
            g,
            super::Pending::MoveHost {
                source: uid,
                program: uid,
                optional: false,
                price: Some(price),
            },
        );
    }
    if let Some(filter) = a.swap_target() {
        let Cost::Pay(amount) = a.cost else {
            return Err(INVALID);
        };
        return super::interrupt(
            g,
            super::Pending::MoveProgram {
                source: uid,
                filter,
                swap_cost: Some(amount),
            },
        );
    }
    if a.requirement == Some(trace7_cards::ability::Requirement::ProgramTrade)
        && !g.trashed_program()
    {
        return super::interrupt(g, super::Pending::TradeProgram { source: uid, index });
    }
    let checkpoint = g.begin_ability_cost(a.cost);
    if let Some(cost) = price(a) {
        pay::ability_pay(g, uid, cost)?;
    }
    if a.mark_on_activation() {
        let serial = g.serial;
        g.piece_mut(uid).ok_or(INVALID)?.used = Some(serial);
    }
    if matches!(
        a.requirement,
        Some(
            trace7_cards::ability::Requirement::OncePerRunAtThreat { .. }
                | trace7_cards::ability::Requirement::OncePerRun
        )
    ) {
        g.run.as_mut().ok_or(INVALID)?.activated.push(uid);
    }
    match a.cost {
        Cost::AnyInstalledVirus => {
            effects(g, uid, a)?;
            return super::virus::spend_any(g, uid, super::virus::Then::Done);
        }
        Cost::TrashGrip => {
            return super::interrupt(g, super::Pending::TrashGrip { source: uid, index });
        }
        Cost::RemoveSelf => {
            g.remove_from_game(uid)?;
        }
        Cost::TrashAndPay(0) if a.returns_held() => {
            return super::holding::return_after_trash(g, uid);
        }
        Cost::TrashAndPay(0)
            if super::targets::rule(g, uid).is_some_and(|r| {
                matches!(r.action, trace7_cards::selection::BoardAction::TrashToDerez)
            }) =>
        {
            return super::targets::pay(g, uid, 0, None);
        }
        Cost::TrashAndPay(0)
            if super::targets::rule(g, uid).is_some_and(|r| r.action.preselect()) =>
        {
            // Only the choice of X is needed before paying the source.
            return g.effects(Runner, uid, a.effects());
        }
        Cost::TrashAndPay(0) if a.shuffles_held() => return super::holding::release(g, uid),
        Cost::Pay(_) | Cost::TrashAndPay(_) => {
            // CR 1.16.10b. Finish the whole cost (including self-trash)
            // before resolving its reactions, then resolve the ability.
            // Capture hosted amounts before the source leaves play.
            let trash = matches!(a.cost, Cost::TrashAndPay(_));
            checkpoint.defer_effects(g, |g| {
                if trash
                    && let Some(effect) =
                        a.cash_out_effect(g.ability_counters(g.piece(uid).ok_or(INVALID)?))
                {
                    g.effects(Runner, uid, &[effect])
                } else {
                    effects(g, uid, a)
                }
            })?;
            if trash {
                g.trash_for_ability(uid)?;
            }
            return Ok(());
        }
        Cost::Virus(n) => {
            effects(g, uid, a)?;
            return super::virus::spend(g, uid, n, super::virus::Then::Done);
        }
        // The transfer is committed when the Runner has picked a trojan.
        Cost::Power(_)
            if a.requirement == Some(trace7_cards::ability::Requirement::RehostTrojan) => {}
        Cost::Power(n) => g.spend_power(uid, n)?,
        _ => return Err(INVALID),
    }
    effects(g, uid, a)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{install, restore, table};

    #[test]
    fn installed_spend_resolves_before_the_paid_ability_opens_its_next_choice() {
        let mut g = table();
        install(&mut g, "enigma");
        let bank = install(&mut g, "cezve");
        g.piece_mut(bank).unwrap().credits = 2;
        let twin = install(&mut g, "the_twinning");
        g.apply(Action::Run("hq".into())).unwrap();
        let uid = install(&mut g, "prognostic_q_loop");
        g.runner.deck[0].id = crate::id("boomerang").unwrap();
        g.manual_funding[Runner as usize] = true;
        g.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!(g.piece(twin).unwrap().power, 0);
        for from_bank in [0, 1] {
            let mut branch = restore(&g);
            branch.apply(Action::Funding(from_bank)).unwrap();
            assert!(branch.actions().contains(&Action::Answer(false)));
            assert_eq!(branch.piece(twin).unwrap().power, from_bank);
            let mut branch = restore(&branch);
            branch.apply(Action::Answer(false)).unwrap();
            assert_eq!(branch.piece(twin).unwrap().power, from_bank);
            assert_eq!(branch.piece(bank).unwrap().credits, 2 - from_bank);
        }
    }

    #[test]
    fn paid_targets_are_checked_again_before_consuming_the_source() {
        let mut g = table();
        let search = install(&mut g, "self_modifying_code");
        let recover = install(&mut g, "buffer_drive");
        let crew = install(&mut g, "arruaceiras_crew");
        assert!(is_paid(&g, search, 0));
        assert!(!is_paid(&g, recover, 0));
        // Identical trash and credit cost, but usable only in an encounter.
        assert!(!is_paid(&g, crew, 1));
        g.runner_state.stack.changed();
        g.runner.discard.append(&mut g.runner.deck);
        assert!(is_paid(&g, recover, 0));
        let credits = g.runner.credits;
        assert!(resolve_paid(&mut g, search, 0).is_err());
        assert_eq!(g.runner.credits, credits);
        assert!(g.rig.iter().any(|p| p.uid == search));
    }

    #[test]
    fn tag_removal_is_not_interchangeable_with_a_credit_payout() {
        let mut g = table();
        g.phase = crate::Phase::Response;
        let uid = install(&mut g, "no_free_lunch");
        let remove = Action::Ability { uid, index: 1 };
        assert!(!g.actions().contains(&remove));
        g.tag(1).unwrap();
        let mut gain = restore(&g);
        let pool = g.runner.credits;
        g.apply(remove).unwrap();
        gain.apply(Action::Ability { uid, index: 0 }).unwrap();
        assert_eq!((g.runner.tags, g.runner.credits), (0, pool));
        assert_eq!((gain.runner.tags, gain.runner.credits), (1, pool + 3));
        assert!(g.runner.discard.iter().any(|p| p.uid == uid));
    }
}
