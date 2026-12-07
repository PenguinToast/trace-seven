import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { isAgenda, left, plan, spec, type Plan } from '../shared.ts'

export const mirrormorph = 'mirrormorph_endless_iteration'

// Playing two operations or installing two different card types still
// repeats one basic action. Rezzing and scoring don't spend actions.
export function actionType(a: Action) {
  if (a.kind === 'play') return a.server ? 'install' : 'operation'
  if (a.kind === 'ability' && a.id === 'bass_ch1r180g4') return 'bass'
  if (['credit', 'draw', 'advance', 'purge', 'trash-resource'].includes(a.kind)) return a.kind
}

export function distinctPlay(x: Context, a: Action, ordinary: Plan) {
  const taken = x.m.mirrorActions
  if (!taken?.length || taken.length >= 3 || (taken.length === 2 && taken[0] === taken[1]))
    return ordinary
  const type = actionType(a)
  if (!type || taken.includes(type) || ordinary.score <= 0) return ordinary
  return { ...ordinary, score: ordinary.score + 2,
    reason: ordinary.reason + ' Keep the first three actions different for Mirrormorph.' }
}

// The third action gives an extra advance only if none of the first
// three was Advance. Extra clicks from the tool remain unrestricted.
export function extraAdvance(x: Context, tool: Face, install: boolean) {
  const taken = x.m.mirrorActions
  if (!x.hard || !taken || x.v.corp.identity.id !== mirrormorph) return false
  const type = tool.id === 'nanomanagement' ? 'operation' : tool.id === 'bass_ch1r180g4' ? 'bass' : undefined
  if (!type) return false
  const three = install ? [...taken, 'install', type] : [...taken, type]
  return three.length === 3 && !three.includes('advance') && new Set(three).size === 3
}

export function bonusAction(x: Context): Plan {
  const { corp } = x.v
  const taken = x.m.mirrorActions ?? []
  const agenda = x.roots.find(isAgenda)
  if (agenda && left(agenda) > 0 && !taken.includes('advance') && corp.credits >= left(agenda) &&
      left(agenda) <= corp.clicks + 1)
    return plan(12, 'Use the extra action to finish the agenda this turn.')
  if (!taken.includes('credit'))
    return plan(10, 'Take a different action. Gaining a credit is still available.')
  if (!taken.includes('operation') && corp.hand.some(f =>
      spec(f).subtypes.includes('transaction') && (spec(f).cost ?? 0) <= corp.credits))
    return plan(10, 'Play an income operation as the fourth action.')
  if (!taken.includes('install') && corp.hand.some(f => spec(f).type === 'ice'))
    return plan(10, 'Protect a server without spending another click.')
  if (!taken.includes('draw') && corp.credits >= 5 && corp.hand.length < corp.handSize && corp.deck > 5)
    return plan(10, 'Refill HQ without spending another click.')
  return plan(-1, 'Take the credit when the remaining actions cannot improve your position.')
}
