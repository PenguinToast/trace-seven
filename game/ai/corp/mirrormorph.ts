import { catalogKey, cardAlias, msg } from '../../engine/messages.ts'
import { abilityKind } from '../../engine/abilityIdentity.ts'
import { cardHints } from '../../registry.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, plan, spec, type Plan } from '../shared.ts'
import { exposesHQ } from './hqCover.ts'

export const mirrormorph = 'mirrormorph_endless_iteration'

// Playing two operations or installing two different card types still
// repeats one basic action. Rezzing and scoring don't spend actions.
export function actionType(a: Action) {
  if (a.kind === 'ability' && a.id === 'bass_ch1r180g4') return 'bass'
  if (a.dynamic === 'discard-action' || a.kind === 'ability' && (a.singleClick ||
      (a.clickCost ?? cardHints[a.id!]?.economyAction?.clicks ?? 0) > 0))
    return abilityKind(a.card!, a.abilityMode)
  if (a.kind === 'play') return a.server ? 'install' : 'operation'
  if (['credit', 'draw', 'advance', 'purge', 'trash-resource', 'expend'].includes(a.kind)) return a.kind
}

export function distinctPlay(x: Context, a: Action, ordinary: Plan) {
  const taken = x.m.mirrorActions
  if (!taken?.length || taken.length >= 3 || (taken.length === 2 && taken[0] === taken[1]))
    return ordinary
  const type = actionType(a)
  if (!type || taken.includes(type) || ordinary.score <= 0) return ordinary
  const reason = msg('{0} Keep the first three actions different for {1}.', ordinary.reasonMessage ?? msg(catalogKey(ordinary.reason)), cardAlias('Mirrormorph'))
  return { ...ordinary, ...plan(ordinary.score + 2, reason) }
}

// The third action gives an extra advance only if none of the first
// three was Advance. Extra clicks from the tool remain unrestricted.
export function extraAdvance(x: Context, tool: Face, install: boolean, second?: Face) {
  const taken = x.m.mirrorActions
  if (!x.hard || !taken || x.v.corp.identity.suppressed || x.v.corp.identity.id !== mirrormorph) return false
  const type = tool.id === 'nanomanagement' ? 'operation' : tool.id === 'bass_ch1r180g4' ? 'bass' : undefined
  if (!type) return false
  const three = install ? [...taken, 'install', type] : [...taken, type]
  if (second && three.length === 2) three.push(second.id === 'nanomanagement' ? 'operation' : 'bass')
  return three.length === 3 && !three.includes('advance') && new Set(three).size === 3
}

// Each operation or installed Bass nets one click. The order of the
// first two can matter for Mirrormorph. Buy any further clicks cheapest first.
export function buyClicks(x: Context, missing: number, install: boolean, replacing?: Face[]) {
  const cost = (f: Face) => f.rezzed ? 0 : spec(f).cost!
  const tools = x.v.corp.hand.filter(f => f.id === 'nanomanagement')
    .concat(x.roots.filter(f => f.id === 'bass_ch1r180g4' && !f.suppressed && !replacing?.includes(f)))
    .sort((a, b) => cost(a) - cost(b))
  let best: { uid: string; more: string[]; cost: number } | undefined
  for (const first of tools) {
    const others = tools.filter(f => f !== first)
    if (missing <= 1 + Number(extraAdvance(x, first, install))) {
      if (!best || cost(first) < best.cost) best = { uid: first.uid, more: [], cost: cost(first) }
      continue
    }
    for (const second of others) {
      const count = Math.max(2, missing - Number(extraAdvance(x, first, install, second)))
      if (count > tools.length) continue
      const rest = others.filter(f => f !== second).slice(0, count - 2)
      const total = cost(first) + cost(second) + rest.reduce((n, f) => n + cost(f), 0)
      if (!best || total < best.cost)
        best = { uid: first.uid, more: [second.uid, ...rest.map(f => f.uid)], cost: total }
    }
  }
  return best
}

export function bonusAction(x: Context): Plan {
  const { corp } = x.v
  const taken = x.m.mirrorActions ?? []
  const agenda = x.roots.find(isAgenda)
  if (agenda && left(agenda) > 0 && !taken.includes('advance')) {
    const needed = left(agenda)
    const missing = Math.max(0, needed - corp.clicks - 1)
    const extra = missing && x.opponent?.list && corp.clicks ? buyClicks(x, missing, false) : undefined
    if ((!missing || extra) && corp.credits >= needed + (extra?.cost ?? 0))
      return plan(12, 'Use the extra action to finish the agenda this turn.')
  }
  if (!taken.includes('credit'))
    return plan(10, 'Take a different action. Gaining a credit is still available.')
  if (!taken.includes('operation') && corp.hand.some(f =>
      spec(f).subtypes.includes('transaction') && (spec(f).cost ?? 0) <= corp.credits))
    return plan(10, 'Play an income operation as the fourth action.')
  if (!taken.includes('install') && corp.hand.some(f => spec(f).type === 'ice') && !exposesHQ(x))
    return plan(10, 'Protect a server without spending another click.')
  if (!taken.includes('draw') && corp.credits >= 5 && corp.hand.length < corp.handSize && corp.deck > 5)
    return plan(10, 'Refill HQ without spending another click.')
  return plan(-1, 'Take the credit when the remaining actions cannot improve your position.')
}
