import type { Context } from '../context.ts'
import { cards } from '../../catalog.ts'
import { cardHints } from '../../registry.ts'
import type { Face } from '../../types.ts'
import { isAgenda } from '../shared.ts'
import { deferredRoots, hasRootRezzes, rootRezzes } from '../serverSteal.ts'
import { accessResult } from './accessResult.ts'
import { closeRun, type Boundary } from './boundary.ts'
import { accountForReveals, type BreachGoal } from './breachGoals.ts'
import { projectRun } from './passage.ts'

// Access can end the game before the remaining cards or end-of-run
// effects resolve. Otherwise a second run inherits only what's left.
export function finishBreach(b: Boundary, seen: Face[], goal: BreachGoal) {
  const { site, x: before } = b
  const board = before.server(site)!
  // An optional rez can change both players' cash and the next visit.
  if (before.rootRezzesResolved !== site && hasRootRezzes(board) &&
      rootRezzes(before, board, before.v.corp.credits)?.length !== 1) return
  const roots = board.root
  const installed = (f: Face) => roots.some(t => t.uid === f.uid)
  const inert = (f: Face) => !installed(f) && !isAgenda(f) &&
    !cardHints[f.id!]?.accessEffect && (site === 'archives' || cards[f.id!].trash == null)
  // Choose from the public slots, before seeing any sampled card.
  // HQ draws and R&D reveals keep their order. Leave unresolved
  // choices among multiple valuable roots to the whole-breach estimate.
  if (roots.length || site === 'archives') {
    const last = deferredRoots(roots)
    const first = last.length ? seen.filter(f => !last.some(t => t.uid === f.uid)) : seen
    if ((roots.length > last.length || site === 'archives') &&
        first.filter(f => !inert(f)).length > 1) return
    if (last.length) seen = first.concat(last.flatMap(t => seen.filter(f => f.uid === t.uid)))
  }
  if (site === 'archives') {
    const discard = seen.filter(f => !installed(f))
    b = { ...b, x: projectRun(before, { ...before.v, corp: { ...before.v.corp, discard } }) }
    // One inert discard exercises the shared access triggers. Any
    // unpriced listener stops here even if no agenda turns up.
    const one = discard.find(f => inert(f) && cards[f.id!].trash != null) ?? discard.find(inert)
    seen = seen.filter(f => f === one || !inert(f))
  }

  let incentive = 0, benefit = 0, index = 0, looked = 0
  const held = Array.from(before.opponent?.held ?? [])
  const left: string[] = []
  for (const f of seen) {
    const id = f.id!
    if (installed(f) && !b.x.face(f.uid)?.id) {
      const { x } = b
      const servers = x.v.servers.map(s => s.id !== site ? s :
        { ...s, root: s.root.map(t => t.uid === f.uid ? { ...t, id } : t) })
      b = { ...b, x: projectRun(x, { ...x.v, servers }) }
    }
    const result = accessResult(b, f, seen.length - ++index)
    if (!result) return
    b = result.boundary
    if (result.kind === 'steal') {
      if (result.points > 0) incentive = Math.max(13, incentive)
      benefit += goal.prevents(id)
    } else if (installed(f)) {
      // The menu's asset valuation already includes points from trash.
      incentive = Math.max(incentive, result.trashValue - result.points)
    }
    if (b.x.v.runner.points >= b.x.v.runner.goal) return { x: b.x, benefit, incentive }

    if (!installed(f)) {
      looked++
      if (site === 'hq') {
        const i = held.indexOf(id)
        if (i >= 0) held.splice(i, 1)
      }
      if (result.kind === 'leave') left.push(id)
    }
  }
  const closed = closeRun(b)
  if (!closed) return
  if (site === 'rd') closed.rd = [...left, ...before.rd?.slice(looked) ?? []]
  if (site === 'hq') held.push(...left)
  return { x: accountForReveals(closed, held), benefit, incentive }
}

// Commit to success before learning the result. Neither effect
// moves the revealed card.
export function firstSuccessLook({ v, m, rd }: Context, looked?: string[]) {
  if (v.successfulRun || m.success) return
  for (const f of v.rig) {
    if (f.facedown || f.suppressed) continue
    const h = cardHints[f.id!]
    if (h?.firstSuccessLookRD && v.corp.deck && !rd?.[0]) return 'rd'
    if (h?.firstSuccessRevealHQ && v.corp.hand.length && !looked?.includes('hq')) return 'hq'
  }
}
