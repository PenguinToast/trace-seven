import { prepTurns } from '../../heist/rules.ts'
import type { Action } from '../../types.ts'
import type { Context } from '../context.ts'
import { classes, price } from '../encounters.ts'
import { counters, plan, skip, spec } from '../shared.ts'
import { clicksToClear } from './targets.ts'

// The central classes are fixed at entry. After the Corp's first turn
// account for new ice using the ordinary revealed-ice planner.
function openingBreaker({ v, breakers }: Context) {
  const h = v.heist!
  if (v.turn !== 1 || h.pushing) return
  const type = h.job === 'lab' ? 'code gate' : h.progress ? 'barrier' : 'sentry'
  if (!breakers.some(f => classes[f.id!] === type)) return type
}

const routes = {
  'code gate': 'Use a decoder to breach R&D on two different turns.',
  barrier: 'After Archives, use a fracter to get through the barrier on HQ.',
  sentry: 'Use a killer on the sentry guarding Archives before going to HQ.',
}

export function prepAction(x: Context, a: Action, id: string) {
  const { v } = x, h = v.heist!, r = v.runner
  if (a.kind === 'play') {
    if (v.turn === 1 && id === 'sure_gamble')
      return plan(31, 'Play Sure Gamble before ice or an install takes you below five credits.')
    const need = openingBreaker(x)
    if (need) {
      if (classes[id] === need) return plan(28, routes[need])
      if (id === 'mutual_favor' && !r.hand.some(f => classes[f.id!] === need))
        return plan(25, need === 'barrier'
          ? 'After a successful Archives run, Mutual Favor can find and install your fracter in one click.'
          : routes[need])
    }
    if (['docklands_pass', 'conduit', 'tailgate', 'wake_implant_v2a_jrj', 'jeitinho'].includes(id) ||
        (id === 'daily_casts' && v.turn >= prepTurns - 1))
      return plan(0, 'Save credits for getting through the ice before lockdown.')
  }
  if (a.kind === 'credit' && r.credits < 7 && r.hand.length >= 2 && (v.turn < prepTurns || r.clicks > 1))
    return plan(6.1, 'Fund the next breach before spending on other tools.')
  if (a.kind === 'draw' && h.plan === 'blackout' && r.tags && v.turn < prepTurns &&
      r.deck && r.hand.length < 4 && clicksToClear(r.tags, r.credits) > r.clicks)
    return plan(11, 'If you end the turn tagged, keep four cards to survive End of the Line.')
  if (a.kind === 'draw' && h.pushing && spec(v.corp.identity)?.faction === 'jinteki' &&
      r.deck && r.hand.length < 3 && (v.turn < prepTurns || r.clicks > 1))
    return plan(24, 'Keep enough cards to absorb net damage on the way into Server 1.')
}

function cacheAdvice(x: Context) {
  const { v } = x, r = v.runner
  const remote = x.server('remote1')
  const time = (prepTurns - v.turn) * 4 + r.clicks
  if (!remote || time < 5)
    return { push: false, reason: 'Take the safe exit. There’s little time to recover from a stopped run.' }
  if (r.tags || r.hand.length < 2)
    return { push: false, reason: r.tags
      ? 'Take the safe exit before the Corp can use your tags.'
      : 'Take the safe exit. Your grip is small and a flatline would end the whole heist.' }
  if (remote.root.some(f => !f.id && counters(f)))
    return { push: false, reason: 'Take the safe exit. The advanced card in Server 1 could be an ambush.' }
  const type = v.heist!.ice
  const hidden = remote.ice.some(i => !i.id)
  if (hidden && remote.ice.length > 1)
    return { push: false, reason: 'Take the safe exit. Additional ice may need a different breaker.' }
  if (hidden && (!type || !x.breakers.some(f => classes[f.id!] === type)))
    return { push: false, reason: type
      ? 'Take the safe exit. You lack an installed breaker for the reported ice class.'
      : 'Take the safe exit. You haven’t scouted the ice class guarding Server 1.' }
  const cost = remote.ice.reduce((cost, i) => cost + (i.id ? price(x, i, remote) : 4), 0)
  if (cost > r.credits + time - 3)
    return { push: false, reason: 'Take the safe exit. Getting through every layer of ice could cost the reward.' }
  return { push: true, reason: hidden
    ? 'Consider the bonus. Your rig covers the reported ice class and you have time to fund the run.'
    : 'Consider the bonus. You have time to fund a route through the visible defenses.' }
}

export function prepChoice(x: Context, a: Action, id: string) {
  if (a.mode === 'extract' || a.mode === 'push') {
    const { push, reason } = cacheAdvice(x)
    return (a.mode === 'push') === push ? plan(8, reason) : skip
  }
  if (x.v.focus?.id === 'mutual_favor') {
    const need = openingBreaker(x)
    if (need && classes[id] === need) return plan(20, routes[need])
  }
}
