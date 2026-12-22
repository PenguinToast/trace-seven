// The worker retains the references which distinguish physical copies,
// delayed instances, and matching occurrences. Only transient indices cross
// the boundary. Stored orders and restored choices keep their original keys.
import type { Side } from '../types.ts'
import type { OrderClass, Piece, Run } from './api.ts'
import type { Match } from './match.ts'
import { native, nativeReactions } from './native.ts'
import { def } from './pieces.ts'
import type { Pending } from './reactions.ts'
import { central } from './state.ts'
import type { TurnOrder } from './turnOrder.ts'

const windows: Record<string, number> = {
  replaceBreach: 1, wouldEndRun: 2, approachServer: 3, encounter: 4, approachIce: 5, runStart: 6,
}
const sourceCheck = 7, width = 9
const scratch = nativeReactions && new Float64Array(16 * width)

function check(op: number, words: Float64Array, size: number) {
  if (nativeReactions!(op, words, size)) throw Error('Invalid reaction window')
}

export function nativeWindowClosed(r: Run, event: string) {
  if (!Object.hasOwn(windows, event)) return false
  const words = scratch!
  words[0] = +!!r.flags.noBreach
  words[1] = +!!r.preventEnd
  words[2] = r.position
  words[3] = +!!r.flags.bypass
  words[4] = +!!r.ice?.rezzed
  words[5] = +!!r.ended
  words[6] = +!!r.flags.redirected
  check(windows[event], words, 7)
  return words[0] !== 0
}

// Source identity and derez epochs are independent. A snapshot can have a
// matching UID and the same derez count while belonging to a different zone.
export function nativeSources(g: Match, list: Pending[], active: Piece[]) {
  if (!list.length) return list
  const size = list.length * width
  const words = size <= scratch!.length ? scratch! : new Float64Array(size)
  for (let i = 0; i < list.length; i++) {
    const { card, marks, epoch, requiresActive, intrinsic, trigger } = list[i]
    const at = i * width
    const access = !!intrinsic && trigger === 'access'
    words[at] = +access
    words[at + 1] = +(access && g.movedDuringAccess(card))
    words[at + 2] = +!!marks
    words[at + 3] = +(marks === card.marks)
    words[at + 4] = +(epoch === marks?.derezzed)
    words[at + 5] = +!!marks?.muted
    words[at + 6] = +!!marks?.suppressHost
    words[at + 7] = +requiresActive
    words[at + 8] = +(requiresActive && active.includes(card))
  }
  check(sourceCheck, words, size)
  return list.filter((_, i) => words[i * width] !== 0)
}

type Evaluate = (g: Match, entry: Pending) => OrderClass | undefined
type Hint = Exclude<OrderClass, object> | 'unknown'
const category = (hint: OrderClass | undefined): Hint => typeof hint === 'object' ? 'fixed' : hint ?? 'unknown'

export function nativeReady(g: Match, list: Pending[], evaluate: Evaluate) {
  const hints = list.map(p => category(evaluate(g, p)))
  return native!<number[]>('reactions', { op: 'preview', manual: false, hints }).map(i => list[i])
}

type Plan = { cancel: boolean } & ({ pick: number } | { offer: number[] })
export type Resolution = { pick: number } | { ready: Pending[] }

export function nativeResolution(
  g: Match, side: Side, event: string, list: Pending[], order: TurnOrder | undefined, evaluate: Evaluate,
): Resolution {
  const manual = !!g.manualTiming(side)
  const adjustments: [number, number][] = []
  let movers: Map<Piece, number> | undefined
  const hints = list.map((entry, i) => {
    const hint = manual || list.length === 1 ? undefined : evaluate(g, entry)
    if (hint === 'moveGrid') (movers ??= new Map()).set(entry.card, i)
    if (typeof hint === 'object' && !entry.intrinsic && entry.trigger === 'turnStart' &&
        def(entry.card).usesAdvancementsAtTurnStart) {
      for (let j = 0; j < list.length; j++) {
        const { card } = list[j]
        if (def(card).changesTurnStartAdvancements?.(g, card, entry.card)) adjustments.push([i, j])
      }
    }
    return category(hint)
  })
  const observed = (side: Side) => g.observes('beforeDraw', g[side].identity) || g.observes('draw', g[side].identity)
  const plan = native!<Plan>('reactions', {
    op: 'resolve', manual, hints, adjustments, deck: g.corp.deck.length,
    scheduled: order?.queued.map(q => typeof q === 'string' ? list.findIndex(p => p.card.uid === q) : list.indexOf(q)),
    quota: event === 'accessCount' && !g.legacyChoices
      ? list.flatMap((p, i) => def(p.card).usesAccessQuota ? [i] : []) : undefined,
    observeCorp: (hints.includes('corpDraw') || hints.includes('optionalCorpDraw')) && observed('corp'),
    observeRunner: hints.includes('runnerDraw') && observed('runner'),
    roots: movers ? g.servers.filter(s => !central(s.id) && !s.ice.length)
      .map(s => s.root.map(p => movers!.get(p))) : undefined,
  })
  if (plan.cancel) order?.cancel()
  return 'pick' in plan ? { pick: plan.pick } : { ready: plan.offer.map(i => list[i]) }
}
