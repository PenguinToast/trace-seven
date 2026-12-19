/** Extra offline moves use only the acting player's projected quotes. */
import { breakCost, canBreak } from '../../engine/breakPlan.ts'
import type { Action, BreakQuote, Face, MovePlan, SubEffect, View } from '../../types.ts'

type Move = Action & { plan?: MovePlan }
type Menu = Omit<View, 'actions'> & { actions: Move[] }
const limit = 64

// Copy descriptors so expanding the menu never forces lazy prompts, logs,
// action labels or wire keys. They remain available for display and dispatch.
function withFields<T extends object>(source: T, fields: Partial<T>): T {
  return Object.defineProperties({} as T, {
    ...Object.getOwnPropertyDescriptors(source), ...Object.getOwnPropertyDescriptors(fields),
  })
}

// Advance only as far as the menu budget permits. In particular, do not
// materialize the power set of ice with a variable number of subroutines.
function* combinations(rows: number[], n: number) {
  const indices = Array.from({ length: n }, (_, i) => i)
  for (;;) {
    yield indices.map(i => rows[i])
    let i = n - 1
    while (i >= 0 && indices[i] === rows.length - n + i) i--
    if (i < 0) return
    indices[i]++
    for (let j = i + 1; j < n; j++) indices[j] = indices[j - 1] + 1
  }
}

// Some ice limits only printed rows. Enumerate feasible counts directly
// so even a tight printed cap never requires skipping exponentially many sets.
function* selections(q: BreakQuote) {
  const restricted = new Set(q.nativeLimit === undefined ? [] : q.native)
  const printed = q.eligible.filter(i => restricted.has(i))
  const free = q.eligible.filter(i => !restricted.has(i))
  const allowed = Math.min(printed.length, q.nativeLimit ?? 0)
  const max = Math.min(q.max, allowed + free.length)
  function* size(n: number) {
    for (let p = Math.max(0, n - free.length); p <= Math.min(n, allowed); p++)
      for (const first of combinations(printed, p))
        for (const second of combinations(free, n - p))
          yield [...first, ...second].sort((a, b) => a - b)
  }
  // Round-robin across sizes so large menus include expensive and cheap
  // plans alike. The original step-by-step action always stays available.
  const sizes = q.exact !== undefined ? [q.exact] : Array.from({ length: Math.min(max, limit) },
    (_, i) => i % 2 ? max - Math.floor(i / 2) : 1 + i / 2)
  const queue = sizes.filter(n => n > 0 && n <= max).map(size)
  while (queue.length) {
    const stream = queue.shift()!
    const next = stream.next()
    if (next.done) continue
    queue.push(stream)
    if (canBreak(q, next.value)) yield next.value
  }
}

function prevented(rows: Face['subs'], subs: number[]): SubEffect {
  const effects = subs.map(i => rows?.[i]?.subEffect)
  return {
    end: effects.find(e => e?.end)?.end,
    damage: effects.reduce((sum, e) => sum + (e?.damage ?? 0), 0),
    creditLoss: effects.reduce((sum, e) => sum + (e?.creditLoss ?? 0), 0),
    tag: effects.some(e => e?.tag) || undefined,
    trash: effects.some(e => e?.trash) || undefined,
    noSteal: effects.some(e => e?.noSteal) || undefined,
    core: effects.some(e => e?.core) || undefined,
  }
}

/** Original keys and indices stay intact for teacher labels and search.
 * Execute a sampled row with game.apply(side, action.key, action.plan).
 * Do not resolve an expanded selection by key alone. */
export function options(v: View): Menu {
  if (v.side !== 'runner' || !v.run) return v
  const extra: Move[] = []
  for (const a of v.actions) {
    const q = a.breakQuote
    // gripBreak is a preview. Its pump first needs a separate card payment.
    if (!q) continue
    // A manual activation with a single legal target applies it immediately.
    if (q.eligible.length === 1 && a.breakCount && !q.boost && !q.counterBoost) continue
    const full = !q.otherCost && v.actions.some(o => o.card === a.card && o.dynamic === 'auto-pump-and-break')
    const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === q.ice)
    let count = 0
    for (const subs of selections(q)) {
      if (full && subs.length === q.eligible.length) continue
      const cost = breakCost(q, subs.length)
      // The existing numeric mode records a compact subset for ordinary
      // ice. Use a distinct negative ordinal outside the signed int16 mask.
      const mode = subs.at(-1)! < 15 ? subs.reduce((bits, i) => bits | (1 << i), 0) : -count - 1
      extra.push(withFields<Move>(a, {
        dynamic: 'selective-break', mode, target: q.ice, subIndex: subs[0],
        get label() { return a.label + ' [' + subs.map(i => i + 1).join(',') + ']' },
        subEffect: prevented(ice?.subs, subs), breakCount: subs.length,
        creditCost: cost.credits, clickCost: cost.clicks, boostCredits: q.boost,
        counterBoost: cost.counterBoost, breakCounter: cost.breakCounter,
        plan: { breakPlan: { ice: q.ice, subs } },
      }))
      if (++count === limit) break
    }
  }
  return extra.length ? withFields<Menu>(v, { actions: [...v.actions, ...extra] }) : v
}
