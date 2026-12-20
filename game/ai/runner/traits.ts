import { baseDesign } from '../../reboot.ts'
import { cards, historicalIds } from '../../catalog.ts'
import { cardHints, registry } from '../../registry.ts'
import { disposableBypass } from '../specialBreakers.ts'

// Small installation and tutoring bonuses. Never execute a positional
// rule to guess a payoff from an unseen hand or assume an action is legal.
export const runnerTraits = {
  basicDrawReward: new Set<string>(),
  historicalMemory: new Set<string>(),
  historicalRecurring: new Set<string>(),
  draw: new Set<string>(),
  income: new Set<string>(),
  runFirst: new Set<string>(),
  multiaccess: new Set(['climactic_showdown', 'severnius_stim_implant', 'black_hat', 'akiko_nisei_head_case']),
  disruption: new Set([...disposableBypass, 'climactic_showdown', 'chastushka', 'avgustina_ivanovskaya', 'marrow', 'time_bomb']),
}

for (const { id, side } of Object.values(cards)) {
  if (side !== 'runner') continue
  const rule = registry[id]
  if (rule.mod?.basicDrawReward) runnerTraits.basicDrawReward.add(id)
  if (rule.mod?.runFirstAction) runnerTraits.runFirst.add(id)
  const hint = cardHints[id]
  const effects = [rule.play, rule.install, ...Object.values(rule.on ?? {})]
  if (historicalIds.has(baseDesign(id))) {
    // This estimate is for any program in grip. Exclude subtype-specific
    // memory and the two variable bonuses based on grip or score.
    if (rule.mod?.mu && baseDesign(id) !== 'ekomind' && baseDesign(id) !== 'brain_chip') runnerTraits.historicalMemory.add(id)
    if (!rule.hostsIdentity && (rule.recurring || rule.recurringAmount)) runnerTraits.historicalRecurring.add(id)
  }
  if (hint?.damageDraw || hint?.iceRezDraw || hint?.heapInstallDraw || hint?.stealBonus?.draw || hint?.cycleHand ||
    hint?.drawBeforeRun || hint?.drawBoth || hint?.cycleGrip || hint?.drawBySacrifice || hint?.selectFromStack ||
    hint?.economyAction?.drawPerPower || rule.runnerPayoff?.draw || hint?.refill?.draw || hint?.economyAction?.draw || hint?.clickDraw || hint?.firstSuccessDraw ||
    hint?.possibleDraw || hint?.firstCore?.draw || hint?.extraBasicDraw || hint?.drawOnGripTrash ||
    hint?.optionalDraw || hint?.optional?.kind === 'millToDraw' || hint?.drawRemainingClicks ||
    hint?.hostDrawLimit || hint?.resetStack?.draw || hint?.virus?.drawCost || rule.gripTrashDraw ||
    effects.some(effect => effect?.order === 'runnerDraw'))
    runnerTraits.draw.add(id)
  if (hint?.counterPayout || hint?.delayedRunReward || hint?.trashCentralIncome || hint?.cycleHand || hint?.stealBonus ||
    hint?.setCredits || hint?.runIncome?.perAccess || hint?.breakerBankOnSuccess || hint?.chargeOnCentralSuccess ||
    hint?.createEvents && cardHints[hint.createEvents.id]?.refill?.credits ||
    rule.tracksRunClickLoss || rule.runnerPayoff?.credits || rule.creditRewardIncome || rule.corpLossReward || rule.poolEmptyReward ||
    rule.mod?.basicDrawReward ||
    hint?.refill?.credits || hint?.economyAction?.credits || hint?.economyAction?.takeAll ||
    hint?.powerIncome?.gain || hint?.startPayout || hint?.runIncome?.success || hint?.runIncome?.after ||
    hint?.runIncome?.perIce || hint?.virus?.cashPerCounter || rule.gainOnGripTrash || rule.emergencyGain ||
    // Tycoon's end-of-encounter credit effect pays the Corp.
    (id !== 'tycoon' && effects.some(effect => effect?.subEffect?.credit && !effect.subEffect.creditLoss)))
    runnerTraits.income.add(id)
  if (hint?.trashInstalledForAccess || hint?.access?.cards || hint?.alternateAccess?.bonus || rule.mod?.access || rule.accessBonus || rule.extraOnMultiAccess)
    runnerTraits.multiaccess.add(id)
  if (hint?.rezTax || hint?.cheapIceDemolition || hint?.trashFirstRD || hint?.bottomAccess || hint?.centralSabotage ||
    hint?.freeAccessTrash || hint?.drainCorp || hint?.drainOnAdvance || hint?.maxIceRezzes !== undefined ||
    hint?.bypassDuringRun || hint?.bypassIce || hint?.optional?.kind === 'bypass' ||
    hint?.firstCore?.sabotage || hint?.virus?.derezAt || rule.iceRemoval)
    runnerTraits.disruption.add(id)
}
