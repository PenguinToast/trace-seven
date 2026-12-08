import { cards } from '../../catalog.ts'
import type { CardHints } from '../../engine/api.ts'
import type { Context } from '../context.ts'
import { price } from '../encounters.ts'
import { remainingDeck } from '../remaining.ts'
import { plan, type Plan, skip, spec } from '../shared.ts'
import { clicksToClear, responseRisk, scoreDamage, stealFee, tagDamage } from './targets.ts'
import { bestRun, run } from './runs.ts'
import { tagThreat } from './tags.ts'

type Offer = NonNullable<CardHints['optional']>

// Run credits disappear before the basic clear. Leave the pool available
// for any mandatory steal cost that this breach still has to pay.
function canClear(x: Context) {
  const { runner: r, run } = x.v
  const reserve = Math.max(0, stealFee(x) - (run?.credits ?? 0))
  return clicksToClear((r.tags ?? 0) + 1, r.credits - reserve) <= r.clicks
}

function upkeep(x: Context, cost: 'grip' | 'tag' | 'credit') {
  const { runner: r } = x.v
  // At turn end, the Corp acts before the companion can pay for anything.
  if (cost === 'tag') return plan(-1, 'Let this card go instead of ending the turn with another tag.')
  if (cost === 'credit')
    return responseRisk(x, r.hand.length, r.credits - 1) && r.credits === 8
      ? plan(-1, 'Keep enough credits to survive Measured Response.')
      : plan(5, 'Keep the hosted credits available for a successful run.')

  const grip = r.hand.length - 1
  if (grip < Math.max(1, tagDamage(x, r.tags ?? 0), scoreDamage(x)) || responseRisk(x, grip, r.credits))
    return plan(-1, 'Keep the grip intact against damage before the next draw.')
  // One event may itself be the random discard. Look for another use
  // in grip or among the remaining copies, never the order of the stack.
  const pool = remainingDeck(x.v)
  if (pool && !Object.keys(pool).some(id => pool[id] && cards[id].type === 'event' && cards[id].cost) &&
      r.hand.filter(f => spec(f)?.type === 'event' && spec(f).cost).length < 2) return skip
  return plan(5, 'Keep the credits for upcoming events.')
}

function bypass(x: Context, cost: Extract<Offer, {kind: 'bypass'}>['cost']) {
  const ice = x.face(x.v.run?.ice)
  if (!ice) return skip
  // A charged breaker includes its own free bypass in the run estimate.
  // Compare with what breaking it normally would cost instead.
  const quote = cost === 'power' ? {
    ...x, breakers: x.breakers.map(f => f.uid === x.v.focus?.uid ? { ...f, counters: { ...f.counters, power: 0 } } : f),
  } : x
  const normal = price(quote, ice, x.server(x.v.run?.server))
  const spend = cost === 'perSub' ? ice.subs?.length ?? 0 :
    typeof cost === 'string' ? 1 : 'clicks' in cost ? cost.clicks : cost.credits
  return normal > spend || normal > x.v.runner.credits + (x.v.run?.credits ?? 0)
    ? plan(5, 'Bypass ice that would be more expensive to break.')
    : plan(-1, 'Save the bypass cost and break normally.')
}

export function optionalRun(x: Context, via: string, target: NonNullable<CardHints['optionalRun']>) {
  const server = target === 'mark' ? x.v.servers.find(s => s.marked) : x.server(target)
  const route = target === 'any' ? bestRun(x, via) : server && run(x, server, via)
  return route && route.score > 0 ? route : plan(-1, 'Skip the optional run and keep the earlier benefit.')
}

export function runnerOptional(x: Context, effect: Offer): Plan | undefined {
  const { runner: r, corp: c, rig } = x.v
  switch (effect.kind) {
    case 'upkeep': return upkeep(x, effect.cost)
    case 'bypass': return bypass(x, effect.cost)
    case 'millToDraw':
      return r.deck > effect.mill ? plan(5, 'Trade the top of the stack for a draw.') : skip
    case 'tag': {
      if (effect.benefit === 'badPub' && !c.badPub) return skip
      const danger = tagThreat(x, (r.tags ?? 0) + 1)
      if (!canClear(x) && (danger || !x.runnerStyle().tags))
        return plan(-1, 'Decline the extra tag without time to clear it.')
      return plan(5, 'Take the benefit while the tag is manageable.')
    }
    case 'avoidTag': {
      const safe = !tagThreat(x, (r.tags ?? 0) + 1) && x.runnerStyle().tags &&
        !rig.some(t => spec(t)?.type === 'resource')
      if (safe || (effect.credits > 2 && canClear(x))) return skip
      return plan(5, 'Avoid carrying a dangerous tag into the Corp turn.')
    }
  }
}
