import type { Action, Face } from '../../types.ts'
import { cardHints } from '../../registry.ts'
import type { Context } from '../context.ts'
import { classes, supports } from '../encounters.ts'
import { heapBreakers } from '../specialBreakers.ts'
import { has, plan, type Plan, skip, spec } from '../shared.ts'

export const chronos = 'chronos_protocol_selective_mind_mapping'
const lockdown = 'ark_lockdown'
const deny = 'Close a route through your ice or deny repeated extra accesses.'
const remove = 'Remove a useful card from the heap.'
const programs = ['simulchip', 'clone_chip', 'test_run', 'scavenge', 'retrieval_run']
const recycle = ['deja_vu', 'levy_ar_lab_access', 'labor_rights', 'trope']
const recovery = [...programs, ...recycle, 'same_old_thing']
const threats = new Set(['medium', 'conduit', 'r_d_interface', 'hq_interface', 'the_turning_wheel',
  'data_leak_reversal', 'parasite', 'd4v1d', 'blackmail', 'stimhack', 'feedback_filter'])

// The first point of damage shows the actual grip. Look for a missing
// breaker that opens our ice, especially the last copy. Avoid enabling
// a breaker playable straight from the heap unless Ark can follow.
function target(x: Context, id: string, heap: boolean) {
  const { v, opponent } = x
  if (!heap && id === 'ive_had_worse') return -1
  if (!heap && heapBreakers.has(id) && !(v.active === 'corp' && v.corp.clicks &&
      v.corp.credits && has(v.corp.hand, lockdown))) return 0
  if (has(v.rig, id)) return 1
  if (classes[id]) {
    const gap = v.servers.some(s => s.ice.some(t => supports(id, t) &&
      !x.breakers.some(b => supports(b.id!, t))))
    const last = opponent?.list && opponent.possible(id) <= Number(!heap)
    return (gap ? 10 : 5) + (last ? 2 : 0)
  }
  if (threats.has(id) || recovery.includes(id) || cardHints[id]?.hostInsteadOfSteal) return 8
  if (id === 'sure_gamble' || id === 'account_siphon') return 6
  return 2
}

// Name menus can contain hundreds of prints. Rank the actual heap
// once, and only spend an operation if recovery is plausible.
const locks = new WeakMap<Context, Map<string, number>>()
function heapTargets(x: Context) {
  let values = locks.get(x)
  if (!values) {
    values = new Map()
    const available = (id: string) => has(x.v.rig, id) || !!x.opponent?.list && x.opponent.possible(id) > 0
    const all = recycle.some(available), install = programs.some(available), events = available('same_old_thing')
    for (const f of x.v.runner.discard) if (f.id && !values.has(f.id)) {
      const score = target(x, f.id, true)
      const usable = all || heapBreakers.has(f.id) || install && spec(f).type === 'program' ||
        events && spec(f).type === 'event'
      values.set(f.id, usable ? score : score / 3)
    }
    locks.set(x, values)
  }
  return values
}

export function chronosPlan(x: Context, a: Action, f?: Face): Plan | undefined {
  const { v } = x
  if (v.focus?.id === chronos && a.pickPurpose === 'trash' && f?.id)
    return plan(target(x, f.id, false), deny)
  if (a.cardPick && a.id && v.focus?.id === lockdown)
    return plan(heapTargets(x).get(a.id) ?? 0, remove)
  if (a.kind === 'play' && f?.id === lockdown) {
    const best = Math.max(0, ...heapTargets(x).values())
    return best >= 10 ? plan(best - 1, remove) : best >= 8 && v.corp.credits >= 6 ? plan(5, remove) : skip
  }
}
