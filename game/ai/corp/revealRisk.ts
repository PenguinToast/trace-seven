import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face, Server } from '../../types.ts'
import { breakPool } from '../breakDiscounts.ts'
import type { Context } from '../context.ts'
import { contestBank, extraRunnerClicks, publicRunCredits } from '../runEconomy.ts'
import { installedProgram, stealFee } from '../runner/targets.ts'
import { counters } from '../shared.ts'
import { canPayHistoricalSteal, stealGrip } from '../historicalDamage.ts'
import { breakerSearch, changesRoute, installClicks } from './accessBudget.ts'
import { stealBuffer, tryContestInstall } from './contest.ts'
import { blocksByClicks, scoringDefense, serverDefense } from './defense.ts'

type Defense = ReturnType<typeof serverDefense>

// Before revealing an agenda with the first counter, estimate the chance
// of a steal after up to three draws, one install and a funded run. All
// candidates share the same unknown grip and stack.
export function revealRisk(x: Context, s: Server, agenda: Face, guard: Defense, budget: number, advances = 0) {
  const { v, opponent } = x, { runner } = v
  if (!opponent?.list || v.active !== 'corp' || v.side !== 'corp' || v.run) return 0
  const cost = cardHints[agenda.id!]?.stealCost
  const rig = v.rig.filter(t => !t.suppressed && !t.facedown)
  const clicks = 3 - (cost?.clicks ?? 0) + extraRunnerClicks(rig)
  const fee = (cost?.credits ?? 0) + stealFee(x, counters(agenda) + advances, s)
  const extra = rig.reduce((n, t) => n + (cardHints[t.id!]?.extraBasicDraw ?? 0), 0)
  const held = opponent.held ?? []
  const unknown = Math.max(0, runner.hand.length - held.length)
  const bank = Array.from({ length: clicks + 1 }, (_, n) => contestBank(v, n))
  const samples = Array.from({ length: 1 + Math.min(3, clicks, runner.deck) }, (_, n) => ({
    clicks: n, drawn: n ? Math.min(runner.deck, n + extra) : 0,
    solo: new Set<string>(), paired: new Map<string, Set<string>>(),
  }))
  const possible = (id: string) => held.includes(id) || opponent.possible(id) > 0
  const events = ['', ...Object.keys(opponent.list).filter(id =>
    (cardHints[id]?.runIncome?.funding || changesRoute(id, v)) && possible(id))]
  const publicGuard = held.length
    ? scoringDefense({ ...x, opponent: { ...opponent, held: undefined } }, s, budget) : guard

  function canPay(wall: Defense, spare: number, upfront: number, gain: number, grip = 0) {
    if (wall.stop) return false
    const { clickBreak, choice } = wall
    const saving = wall.absorb && wall.absorb.grip + stealGrip(agenda.id!) + stealBuffer(x, agenda) <= grip ? wall.absorb.tax : 0
    for (const b of clickBreak ? clickBreak.required ? [clickBreak] : [undefined, clickBreak] : [undefined]) {
      for (const gate of choice ? [0, choice.clicks] : [0]) {
        const cash = bank[spare - (b?.clicks ?? 0) - gate] ?? -Infinity
        const toll = Math.max(wall.toll, wall.tax - saving - (b?.tax ?? 0) - (choice?.tax ?? 0))
        if (cash >= upfront && cash - upfront + gain >= toll + (gate ? 0 : choice?.credits ?? 0) + fee)
          return true
      }
    }
    return false
  }

  function test(alt: Context, target: Server, id = '', price = 0) {
    if (cost?.trashProgram && !installedProgram(alt.v)) return false
    const refill = cardHints[id]?.refill
    const setup = id ? installClicks(x, id) + Number(!!refill?.loseClick) : 0
    const gripPump = alt.breakers.some(t => cardHints[t.id!]?.discount?.gripPump && counters(t, 'virus'))
    let ordinary: Defense | undefined = alt === x ? publicGuard : undefined
    let blocked: boolean | undefined
    for (const via of refill ? [''] : events) {
      const upfront = price + (cards[via]?.cost ?? 0)
      const gain = publicRunCredits(alt.v, target) +
        (cardHints[via]?.runIncome?.funding ?? 0) + (refill?.credits ?? 0)
      let wall = via && (changesRoute(via, v) || alt.breakers.some(t => t.id === 'sang_kancil')) ? undefined : ordinary
      const need = [id, via].filter(t => t && !held.includes(t))
      for (const sample of samples) {
        if (breakerSearch(id) && sample.drawn >= runner.deck) continue
        const spare = clicks - setup - sample.clicks
        if (spare < 0 || bank[spare] < upfront || unknown + sample.drawn < need.length) continue
        const grip = runner.hand.length + sample.drawn - Number(!!id) - Number(!!via)
        if (!canPayHistoricalSteal(alt.v, agenda.id!, grip)) continue
        if (!wall || gripPump)
          wall = serverDefense(alt, target, budget, undefined, breakPool(alt, grip), via)
        if (!via) ordinary = wall
        if (!canPay(wall, spare, upfront, gain, grip)) continue
        if (!changesRoute(via, v)) {
          blocked ??= blocksByClicks(alt, target, agenda, budget)
          if (blocked) break
        }
        if (!need.length) return true
        if (need.length === 1) sample.solo.add(need[0])
        else {
          if (!sample.paired.has(via)) sample.paired.set(via, new Set())
          sample.paired.get(via)!.add(id)
        }
      }
    }
    return false
  }

  if (test(x, s)) return 1
  // A limited break can cover just the stops on the last ice. Set
  // aside enough grip to take plain damage. Unclassified subs may
  // cost clicks, so only waive Sleipnir's optional draw and shuffle.
  const inner = s.ice[0]
  if (publicGuard.stop && inner?.rezzed && inner.subs && (!cost?.trashProgram || installedProgram(v))) {
    let damage = 0
    const subs = inner.subs.filter(({ subEffect: effect }, i) => {
      if (!effect) return !(inner.id === 'sleipnir' && inner.subs!.length === 3 && i < 2)
      if (!effect.damage || Object.keys(effect).length !== 1) return true
      damage += effect.damage
      return false
    })
    if (subs.length && subs.length < inner.subs.length && damage <= runner.hand.length &&
        canPayHistoricalSteal(v, agenda.id!, runner.hand.length - damage)) {
      const pool = breakPool(x, runner.hand.length - damage)
      const room = { ...s, ice: [{ ...inner, subs }, ...s.ice.slice(1)] }
      if (pool.tools.some(t => t.rule.kind === 'break' && (!t.target || t.target === inner.uid)) &&
          canPay(serverDefense(x, room, budget, undefined, pool), clicks, 0, publicRunCredits(v, s)) &&
          !blocksByClicks(x, room, agenda, budget)) return 1
    }
  }
  for (const id in opponent.list) {
    if (!possible(id) || (cards[id].unique && rig.some(t => t.id === id))) continue
    if (cardHints[id]?.refill?.credits) {
      if (test(x, s, id, cards[id].cost ?? 0)) return 1
    } else if (tryContestInstall(x, s, id, (alt, site, price) => test(alt, site, id, price),
      bank[clicks - installClicks(x, id)]))
      return 1
  }

  let best = 0
  for (const { drawn, solo, paired } of samples) {
    const count = (ids: Set<string>) => [...ids].reduce((n, id) => n + opponent.possible(id), 0)
    function miss(copies: number) {
      let p = 1
      for (let i = 0; i < unknown + drawn; i++) p *= Math.max(0, 1 - copies / (runner.deck + unknown - i))
      return p
    }
    const single = count(solo)
    let chance = 1 - miss(single)
    // Different event + tool combinations overlap. Use the largest
    // single group as a lower bound without counting a hand twice.
    for (const [event, ids] of paired) {
      if (solo.has(event)) continue
      for (const id of solo) ids.delete(id)
      const tools = count(ids), events = opponent.possible(event)
      // Failing requires missing all singles and either every tool
      // or every event. Subtract their overlap only once.
      chance = Math.max(chance, 1 - miss(single + tools) - miss(single + events) + miss(single + tools + events))
    }
    // Different draw counts see overlapping hands. Use the best
    // affordable count, never add their probabilities together.
    best = Math.max(best, chance)
  }
  return Math.min(1, best)
}
