import { reactiveInstall } from './reactiveInstall.ts'
import { price, remaining } from '../encounters.ts'
import { grinderAction, resetStack } from './grinder.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import { havenCards } from '../../heist/systems.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { missionPreparation } from './mission.ts'
import { prepAction } from './heist.ts'
import { abilityValue, discardInstallValue, moneyGoal, moneyReason, playValue } from './cards.ts'
import { duringRun } from './encounter.ts'
import { canRecharge, coreCost } from './core.ts'
import { run } from './runs.ts'
import { openTagDefense } from './tags.ts'
import { drawForPressure, freeRefill } from './draw.ts'
import { encounterBudget, ambushBuffer, canRecover, clicksToClear, extraResponse, facingBangun, lethalTagOperation, responseRisk, runShield, scoreDamage, scoreExposure, stingDamage, successDraw, successHitRisk, tagDamage, tagPunishment } from './targets.ts'
import { counters, has, plan, type Plan, remote, skip, spec } from '../shared.ts'

function defendResponse(x: Context, a: Action, f?: Face): Plan | undefined {
  const r = x.v.runner, hand = r.hand.length, money = r.credits
  const id = f?.id ?? ''
  const why = 'Keep enough cards or credits to survive the Corp’s response to a successful run.'
  if (x.opponent?.list && r.clicks > 0) {
    const left = r.clicks - 1
    if (a.kind === 'draw' || a.kind === 'credit') {
      // Take the last chance to reach either defense, even if it takes
      // several clicks. Spending one click twice would overstate safety.
      if (!canRecover(x, hand, money, left)) {
        if (a.kind === 'draw' && r.deck && canRecover(x, hand + 1, money, left, r.deck - 1)) return plan(12, why)
        if (a.kind === 'credit' && canRecover(x, hand, money + 1, left)) return plan(11, why)
      }
      if ((!left || extraResponse(x)) && successHitRisk(x, Math.min(hand, r.handSize), money, undefined, true) &&
          !canRecover(x, hand, money, left, r.deck, undefined, true)) {
        const draw = Number(a.kind === 'draw' && r.deck > 0)
        if (canRecover(x, hand + draw, money + Number(a.kind === 'credit'), left, r.deck - draw, undefined, true))
          return plan(extraResponse(x) ? 8.3 : 7, 'Use the remaining clicks to cover another copy of the Corp’s response.')
      }
    } else if (a.kind === 'remove-tag' && !tagDamage(x, r.tags ?? 0) &&
        successHitRisk(x, hand, money - 2, undefined, true) &&
        !canRecover(x, hand, money - 2, left, r.deck, undefined, true) &&
        canRecover(x, hand, money, r.clicks, r.deck, undefined, true)) {
      return plan(-1, why)
    } else if (a.kind === 'play' && !cards[id].subtypes.includes('run') && !cardHints[id]?.allCentrals) {
      // A payout can itself be the defense. Count the event leaving the
      // grip, its actual price and any extra click before comparing.
      const hint = cardHints[id], refill = hint?.refill
      const draw = Math.min(r.deck, hint?.drawRemainingClicks ? left : refill?.draw ?? 0)
      const cost = a.installCost ?? a.creditCost ?? cards[id].cost ?? 0
      const cash = money - cost + (refill?.credits ?? 0)
      const after = Math.max(0, left - Number(!!refill?.loseClick))
      if (!canRecover(x, hand - 1 - coreCost(id) + draw, cash, after, r.deck - draw) &&
          canRecover(x, hand, money, r.clicks)) return plan(-1, why)
    }
  }
  if (responseRisk(x, hand, money)) {
    if (a.kind === 'draw' && hand + r.deck >= 4 && r.handSize >= 4 && r.clicks <= 4 - hand)
      return plan(8, why)
    if (a.kind === 'credit' && r.clicks === 1 && !responseRisk(x, hand, money + 1)) return plan(8.1, why)
    if (a.kind === 'ability' && id === 'pennyshaver' && money + 1 + counters(f, 'credit') >= 8)
      return plan(9, why)
    return
  }
  if (
    a.kind === 'play' && r.clicks === 1 && cards[id]?.type !== 'event' &&
    responseRisk(x, hand - 1, money - (cards[id]?.cost ?? 0))
  )
    return plan(-1, why)
}

function defendTags(x: Context, a: Action, f: Face | undefined, tags: number): Plan | undefined {
  const { v, opponent } = x, r = v.runner, hand = r.hand.length
  const clear = clicksToClear(tags, r.credits)
  const damage = tagDamage(x, tags, clear === r.clicks)
  // Prefer a removal that also pays for setup, provided we can still
  // clear all tags or draw to safety with our remaining clicks.
  const lastTag = opponent?.tagPlan && tags === 1 && r.clicks === 1
  if (opponent && a.kind === 'ability' && (hand < damage || lastTag)) {
    const canSpendClick = r.clicks >= tags || hand + r.clicks > damage
    if (a.abilityMode === 'extra-clicks' ||
        (a.abilityMode === 'remove-tag' && (a.dynamic !== 'resource-action' || canSpendClick)))
      return plan(16, 'Clear a tag without spending two credits.')
  }
  // Weak evidence is worth one precaution, not a multi-click commitment.
  if (opponent?.tagPlan && r.clicks === 1) {
    if (tags === 1 && a.kind === 'remove-tag')
      return plan(opponent.list && (lethalTagOperation(x, hand, v.corp.credits + 2) || hand < scoreExposure(x).tagged) ? 16 : 11,
        'Clear the last tag before the Corp can use it.')
    if (a.kind === 'draw' && hand === 3 && r.handSize >= 4 && r.deck &&
        clear > 1 && opponent.possible('end_of_the_line'))
      return plan(13, 'Keep enough cards to survive a possible damage operation.')
  }
  if (!damage) return
  const why = 'Use the last safe window to clear your tags before the Corp can deal damage.'
  // A second hit takes a second operation, tag, click and payment.
  const repeat = opponent && (opponent.list || opponent.seen.end_of_the_line) && tags >= 2 &&
    opponent.possible('end_of_the_line') >= 2 &&
    v.corp.credits >= 5 && v.corp.hand.length >= 1
  if (clear === r.clicks && (hand < damage || repeat)) {
    if (a.kind === 'remove-tag') return plan(15, why)
    if (r.credits < 2) {
      if (a.kind === 'credit') return plan(13, why)
      if (a.kind === 'ability' && (f?.id === 'telework_contract' || f?.id === 'pennyshaver')) return plan(14, why)
    }
  }
  if (opponent && clear > r.clicks) {
    if (repeat && a.kind === 'remove-tag' && hand >= damage && clicksToClear(tags - 1, r.credits) <= r.clicks)
      return plan(15, why)
    const drawEvent = a.kind === 'play' && (f?.id === 'vrcation' || f?.id === 'steelskin_scarring')
    if (r.clicks <= damage - hand && r.deck && hand < r.handSize && (drawEvent || a.kind === 'draw'))
      return plan(drawEvent ? 15 : 13, 'Refill your grip to survive damage on the Corp turn.')
    if (r.clicks === 1 && hand === damage && a.kind === 'play' && !drawEvent && spec(f)?.type !== 'event')
      return plan(-1, 'Save this card to survive damage on the Corp turn.')
  }
}

function defendScore(x: Context, a: Action, id: string) {
  const r = x.v.runner, risk = scoreExposure(x), hint = cardHints[id]
  const tags = r.tags ?? 0
  const need = tags && clicksToClear(tags, r.credits) > r.clicks ? risk.tagged : risk.clean
  const grip = r.hand.length, core = coreCost(id), growth = hint?.handLimit ?? 0
  const why = 'Keep enough cards to survive the Corp’s next score.'
  if (a.kind === 'draw' && r.deck && grip < need && need <= r.handSize)
    return plan(13, why)
  if (a.kind !== 'play' || cards[id]?.subtypes.includes('run')) return
  if (core > growth && risk.limit >= risk.future && risk.limit + growth - core < risk.future)
    return plan(-4, 'Keep a hand limit that can survive a damaging score.')
  if (need <= 0 || need > r.handSize + growth - core) return
  let left = Math.max(0, r.clicks - 1 - Number(!!hint?.refill?.loseClick))
  const draw = hint?.drawRemainingClicks ? left : hint?.refill?.draw ?? 0
  if (tags && clicksToClear(tags, r.credits) <= r.clicks &&
      lethalTagOperation(x, Math.min(r.handSize + growth - core, need), x.v.corp.credits + 2)) {
    const bank = r.credits - (a.installCost ?? a.creditCost ?? cards[id]?.cost ?? 0) + (hint?.refill?.credits ?? 0)
    left -= clicksToClear(tags, bank)
    if (left < 0 && !draw) return plan(-4, why)
  }
  const after = grip - 1 - core
  if (draw && grip < need && after + Math.min(draw, r.deck) >= need) return plan(14, why)
  if (after + Math.min(Math.max(0, left) + draw, r.deck) < need && grip + Math.min(r.clicks, r.deck) >= need)
    return plan(-4, why)
}

function defendRetaliation(x: Context, a: Action, id: string) {
  const r = x.v.runner
  const hand = r.hand.length
  const drawEvent = id === 'vrcation' || id === 'steelskin_scarring'
  // The stack is finite. Hold Steelskin in a full grip for its damage
  // trigger and avoid drawing just to discard down at turn end.
  if (drawEvent && (r.deck < 2 || hand >= r.handSize - 1)) return skip
  const need = Math.min(r.handSize, scoreDamage(x) + Math.max(2, stingDamage(r.scored)))
  if (r.deck && hand < need && r.clicks <= need - hand && (drawEvent || a.kind === 'draw'))
    return plan(drawEvent ? 14 : 13, 'Refill your grip before the Corp can score a damaging agenda.')
  if (a.kind === 'draw') {
    if (!r.deck || hand >= r.handSize) return skip
    if (r.clicks > 1 && hand + runShield(x) + successDraw(x) >= 3)
      return plan(2.5, 'Keep a card in reserve for net damage.')
  } else if (!drawEvent && !resetStack(id) && !cards[id]?.subtypes.includes('run') &&
      hand <= need && (!r.deck || r.clicks === 1)) {
    return plan(-1, 'Save this card to absorb damage on the Corp turn.')
  }
}

export function runner(x: Context, a: Action, f?: Face): Plan {
  const { v, hard, easy, m } = x
  // The paid ability is available even mid-run after Padma's charge.
  if (a.kind === 'ability' && f?.id === 'coalescence' && canRecharge(x))
    return counters(f, 'power') > 1
      ? plan(20, 'Gain two credits and leave a counter for Padma to recharge.')
      : skip
  if (v.run && a.kind === 'ability' && f?.id === 'the_turning_wheel' &&
      v.run.position === 0 && !cardHints[v.runSource?.id ?? '']?.skipsCentralAccess &&
      (v.run.server === 'rd' || v.run.server === 'hq' && v.corp.hand.length >= 2))
    return plan(8, 'Several accesses in one breach improve your chance of finding an agenda.')
  if (v.run) {
    // A forced encounter can outlive the attacked remote. The paid
    // window still closes normally, but there is no route to open.
    const site = x.server(v.run.server)
    if (!site) return skip
    const effect = cardHints[f?.id ?? '']
    if (x.opponent?.list && a.kind === 'ability' && f && v.phase === 'encounter-ice' &&
        (effect?.installHeapProgram || effect?.installHostedDiscount !== undefined || effect?.stackSearchCost !== undefined)) {
      const ice = x.face(v.run.ice)
      if (ice && remaining(ice)?.length && price(x, ice, site) > encounterBudget(v)) {
        const answer = reactiveInstall(x, f, ice, site)
        if (answer && answer.cost <= v.runner.credits + (v.run.credits ?? 0))
          return plan(12 - 0.2 * answer.cost, 'Install a program you can afford to use during this encounter.')
      }
    }
    if (a.kind === 'ability' && v.run.ice && (effect?.trashForRezTax || effect?.boostPerLink ||
        effect?.trashToInfect || effect?.paidProgramInstall !== undefined || effect?.installHeapProgram ||
        effect?.installHostedDiscount !== undefined))
      return abilityValue(x, a, f)
    return duringRun(x, site, a, f)
  }
  const r = v.runner, hand = r.hand.length, money = r.credits
  const id = f?.id ?? ''
  if (v.heist && v.heist.job !== 'hq') {
    const action = prepAction(x, a, id)
    if (action) return action
  }
  if (v.mission || v.heist?.targets.length) {
    const preparation = missionPreparation(x, a, id)
    if (preparation) return preparation
  }
  // An accessed Clearinghouse can fire before our next click. Keep trying
  // to trash it until the last chance to draw enough cards to survive.
  if (hard && a.kind === 'draw' && r.deck && hand < r.handSize) {
    const damage = x.roots.reduce((n, t) => n + (t.id === 'clearinghouse' ? counters(t) : 0), 0)
    if (damage <= r.handSize && damage <= hand + r.deck && damage === hand + r.clicks)
      return plan(16, 'Draw to survive Clearinghouse at the start of the Corp turn.')
  }
  if (hard && v.heist?.job === 'hq' && v.heist.systems &&
      (v.heist.plan === 'demolition' || v.heist.plan === 'blackout')) {
    const need = Math.min(r.handSize, v.heist.plan === 'blackout' || responseRisk(x, hand, money) ? 4 : 2)
    const drawEvent = a.kind === 'play' && (id === 'vrcation' || id === 'steelskin_scarring')
    if (r.deck && hand < need && r.clicks <= need - hand && (a.kind === 'draw' || drawEvent))
      return plan(drawEvent ? 15 : 13, 'Refill your grip to survive meat damage on the Corp turn.')
    if (a.kind === 'play' && !drawEvent && !resetStack(id) && id !== 'lie_low' &&
        hand <= need && (!r.deck || r.clicks === 1))
      return plan(-1, 'Save this card to survive meat damage on the Corp turn.')
    if (a.kind === 'play' && id === 'airbladex_jsrf_ed')
      return plan(1, 'AirbladeX will not prevent meat damage on the Corp turn.')
  }
  const grinder = grinderAction(x, a, id)
  if (grinder) return grinder
  if (a.kind === 'remove-tag' && has(v.rig, 'paparazzi')) return skip
  if (r.tags && (hard || facingBangun(v))) {
    const defense = openTagDefense(x, a) ?? defendTags(x, a, f, r.tags)
    if (defense) return defense
  }
  if (x.opponent?.list && (a.kind === 'draw' || a.kind === 'play')) {
    const defense = defendScore(x, a, id)
    if (defense) return defense
  }
  if (m.success && hard) {
    const defense = defendResponse(x, a, f)
    if (defense) return defense
  }
  if (hard && v.heist?.job === 'hq' && v.heist.plan === 'damage' && (a.kind === 'play' || a.kind === 'draw')) {
    const defense = defendRetaliation(x, a, id)
    if (defense) return defense
  }
  switch (a.kind) {
    case 'credit':
      if (hard && v.heist?.job === 'hq' && v.heist.plan === 'paywall' && money < 5)
        return plan(7.3, 'Keep five credits available for Bellona before spending on other cards.')
      if (hard && money >= 2 && money < 5 && has(r.hand, 'sure_gamble'))
        return plan(7.1, 'Reach five credits to unlock Sure Gamble.')
      return plan(money < 2 ? 5 : money < 5 ? 3.5 : money < moneyGoal(x) ? (hard ? 3.5 : 2.4) : 0.8, moneyReason)
    case 'draw': {
      if (!r.deck) return skip
      if (hard && r.clicks === 1 && hand === havenCards - 1 && r.handSize >= havenCards &&
          v.heist?.systems?.runner.includes('haven'))
        return plan(6.8, 'End the turn with a full grip to collect Haven’s credits.')
      if (!easy && !x.opponent?.list && spec(v.corp.identity)?.faction === 'jinteki' &&
          hand < Math.min(r.handSize, hard ? Math.max(3, 2 + scoreDamage(x)) : 3))
        return plan(hand < 2 ? 10.1 : 6.6, 'Keep enough cards to survive damage from ice and agendas.')
      const pressure = drawForPressure(x)
      if (pressure) return pressure
      if (x.opponent?.list && hand === r.handSize && money >= 3 &&
          r.hand.some(f => discardInstallValue(x, f.id!) >= 4))
        return plan(4.3, 'Draw a card and install a useful discard at the end of the turn.')
      if (x.opponent?.list && hand === r.handSize && !r.tags && r.deck > 3 &&
          !r.identity.suppressed && cardHints[r.identity.id!]?.discardInstall)
        return plan(4.1, 'Cycle a full grip to find income or an install for the end of the turn.')
      const danger = hard && v.servers.some(s => {
        if (!remote(s)) return false
        if (x.opponent?.list) return hand < ambushBuffer(x, s) && hand < r.handSize
        return s.root.some(t => !t.id && !m.checked?.includes(t.uid) && hand < 2 + counters(t) && hand <= r.handSize)
      })
      const urgent = hand < 2 || danger || (!!r.tags && hand < (x.opponent?.list ? tagDamage(x, r.tags) : 4))
      if (!urgent && hand < r.handSize && freeRefill(x)) return plan(0.5, moneyReason)
      // Save up when ice is on the table. Damage cover and draws with
      // a priced continuation still compete separately.
      const saving = x.opponent?.list && money < 7 && hand >= 3 && v.servers.some(s => s.ice.length) &&
        !responseRisk(x, hand, money)
      const refill = saving ? 2.6 : hard ? 4.2 : 3.2
      return plan(
        urgent ? 6.7 : hand < r.handSize ? refill : money >= moneyGoal(x) ? 1.5 : 0,
        urgent
          ? 'Each point of damage trashes a card. Draw before risking a facedown remote.'
          : 'Look for income or a missing icebreaker.',
      )
    }
    case 'remove-tag': {
      const style = x.runnerStyle()
      if (hard && v.heist?.job === 'hq' && v.heist.plan === 'paywall' && !tagPunishment(x) &&
          v.corp.points < v.corp.goal - 1 && !v.rig.some(f => spec(f)?.type === 'resource' && f.id !== 'cacophony'))
        return plan(money >= 7 ? 4 : 1.2, 'With no resources at risk, save credits for stealing an agenda.')
      if (style.tags && r.clicks > 1 && hand >= 3 && !m.success)
        return plan(2, 'Use your tagged access before clearing the tag.')
      // Clearing the last tag shuts off most tag punishments.
      // Reserve the last clearable clicks over ordinary setup and draw.
      if (hard && !style.tags && r.tags && r.tags <= r.clicks)
        return plan(
          r.tags === r.clicks ? 11 : 8,
          'Clear the tags while you still have enough clicks to protect your rig and resources.',
        )
      return plan(
        easy ? 3 : hard && (r.clicks === 1 || hand < 4) ? 6.6 : 4.6,
        'While tagged, your resources are vulnerable and some Corp cards can deal heavy damage.',
      )
    }
    case 'run': {
      const s = x.server(a.server)
      return s ? run(x, s) : skip
    }
    case 'ability':
      return abilityValue(x, a, f)
    case 'play':
      return playValue(x, a, id)
    default:
      return skip
  }
}
