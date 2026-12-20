import { cardHints } from '../../registry.ts'
import { baseDesign } from '../../reboot.ts'
import type { Action, Face } from '../../types.ts'
import type { Context } from '../context.ts'
import { designCount, has, hasDesign, plan, type Plan, remote, skip } from '../shared.ts'
import { heapBreakers } from '../specialBreakers.ts'
import { sweep, worthApocalypse } from './runs.ts'

const reset = 'apocalypse', extra = 'hyperdriver', host = 'leprechaun'
const prepare = 'Keep the remaining central runs and the follow-up access within reach.'
const setup = 'Use this card to get more out of each click.'

export function comboTurn(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x, { runner: r, decklist: list } = v
  if (!x.skirmish || x.easy || !list || cardHints[r.identity.id!]?.installFacedown ||
      designCount(list, extra) < 2 && (list[reset] ?? 0) < 2) return
  const id = f?.id
  // Keep one payoff, including when Faust pays for a successful run.
  if (f && (id === reset || id === 'notoriety') && r.hand.includes(f) &&
      (a.discardCount || a.kind === 'discard' || v.focus?.id === 'faust' && a.kind === 'select') &&
      !r.hand.some(t => t.id === id && t !== f && !t.selected))
    return plan(-24, prepare)
  if (list[reset] && f && r.hand.includes(f) && id && heapBreakers.has(id) && a.discardCount)
    return plan(28, 'Discard this card so you can install it without spending a click.')
  if (baseDesign(v.focus?.id ?? '') === extra && a.pickPurpose === 'host' && baseDesign(id!) === host)
    return plan(12, setup)
  if (v.phase !== 'action' || v.run || a.replaces?.length) return
  if (a.kind === 'play') {
    const free = (r.maxMemory ?? 4) - (r.memory ?? 0)
    if (baseDesign(id!) === extra) {
      // Hyperdriver occupies three MU until the next turn. Keep the
      // breakers installed and spend a spare click on the next burst.
      const fits = free >= 3 ||
        a.rigHosts?.some(h => baseDesign(x.face(h.uid)?.id ?? '') === host)
      return fits ? plan(8, setup) : skip
    }
    if (baseDesign(id!) === host && hasDesign(r.hand, extra) && free >= 1 && free < 3 &&
        !hasDesign(v.rig, host)) return plan(8.5, setup)
    if (cardHints[id!]?.denyOuterRez && has(r.hand, reset) && !has(v.rig, id!) &&
        v.servers.some(s => !remote(s) && s.ice.length && !s.ice.at(-1)!.rezzed))
      return plan(8, prepare)
  }
  if (a.kind === 'run' && has(x.breakers, 'eater') && has(r.hand, reset) && worthApocalypse(v)) {
    const site = x.server(a.server)
    if (site && !remote(site) && !sweep(x, site, '')) {
      const reachable = sweep(x, site, '', 0, true)
      if (reachable) return plan(reachable.score + 3, prepare)
    }
  }
  if (a.kind === 'ability' && cardHints[id!]?.denyOuterRez && !x.m.blockOuter && has(r.hand, reset)) {
    // DDoS costs no click, trashes itself, and denies outermost
    // rezzes on every central for the rest of the turn.
    const after = { ...x, m: { ...x.m, blockOuter: true }, v: { ...v, rig: v.rig.filter(t => t !== f) } }
    const pending = v.servers.filter(s => !remote(s) && !v.centralRuns?.includes(s.id))
    if (pending.some(s => s.ice.length && !s.ice.at(-1)!.rezzed) && worthApocalypse(after.v) &&
        pending.some(s => sweep(after, s, '', 0, true)))
      return plan(18, prepare)
  }
}
