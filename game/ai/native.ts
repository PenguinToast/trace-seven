import type { BreakPool, Quote } from './breakDiscounts.ts'
import type { Reply } from './corp/replyWindow.ts'
import type { Face } from '../types.ts'
import { nativeAi } from '../engine/native.ts'

// See rust/engine/src/ai/mod.rs. One worker-local buffer for the synchronous
// calls. Only counts, public estimates and indices within a query cross the
// boundary. Copy results before yielding control to another decision.
const op = { draw: 1, breach: 2, dive: 3, ice: 4, psi: 5, route: 6, exposure: 7, defenses: 8 } as const

function bind(call: NonNullable<typeof nativeAi>) {
  const words = new Float64Array(2048)

  function draw(pool: Record<string, number>, unknown: number, draws: number, fixed: string[],
      hits: { needs: string[]; value: number }[], fallback: number) {
    words[0] = unknown
    words[1] = draws
    words[2] = fallback
    words[4] = hits.length
    let cursor = 5
    const titles: string[] = []
    for (const { needs, value } of hits) {
      words[cursor++] = value
      words[cursor++] = needs.length
      for (const id of needs) {
        if (!id) return
        const i = titles.indexOf(id)
        words[cursor++] = i < 0 ? titles.push(id) - 1 : i
      }
    }
    words[3] = titles.length
    for (const id of titles) {
      words[cursor++] = pool[id] ?? 0
      let known = 0
      for (const card of fixed) if (card === id) known++
      words[cursor++] = known
    }
    if (cursor > words.length || !call(op.draw, words, cursor)) return
    const probable = hits.map((_, i) => words[2 + i])
    return { probability: words[0], score: words[1], probable }
  }

  function agenda(size: number, draws: number, need: number, points: number[]) {
    words[0] = size
    words[1] = draws
    words[2] = need
    words[3] = points.length
    for (let i = 0; i < points.length; i++) words[i + 4] = points[i]
    return 4 + points.length
  }

  function breach(size: number, draws: number, need: number, points: number[]) {
    const len = agenda(size, draws, need, points)
    if (len <= words.length && call(op.breach, words, len))
      return { hit: words[0], win: words[1] }
  }

  function dive(size: number, draws: number, need: number, points: number[], picks: number, fixed: number[]) {
    let cursor = agenda(size, draws, need, points)
    words[cursor++] = picks
    for (const value of fixed) words[cursor++] = value
    // Reserve output space for each threshold. Zero padding contributes no points.
    while (cursor <= need && cursor < words.length) words[cursor++] = 0
    if (cursor <= words.length && call(op.dive, words, cursor))
      return Array.from(words.subarray(0, need + 1))
  }

  function ice(ids: [string, number][], layers: number, limit: number, picks: string[], take: (weight: number) => void) {
    words[0] = layers
    words[1] = limit
    words[2] = ids.length
    for (let i = 0; i < ids.length; i++) words[3 + i] = ids[i][1]
    const len = Math.max(3 + ids.length, 1 + limit * (layers + 1))
    if (len > words.length || !call(op.ice, words, len)) return false
    let cursor = 1
    for (let i = 0; i < words[0]; i++) {
      const weight = words[cursor++]
      for (let j = 0; j < layers; j++) picks[j] = ids[words[cursor++]][0]
      take(weight)
    }
    return true
  }

  function psi(rows: number[][]) {
    words[0] = rows.length
    words[1] = rows[0].length
    let cursor = 2
    for (const row of rows) {
      if (row.length !== rows[0].length) return
      for (const value of row) words[cursor++] = value
    }
    if (cursor <= words.length && call(op.psi, words, cursor)) return rows.map((_, i) => words[i])
  }

  // Menus are in encounter order. Local activations and virus payments
  // are separate balances even when they refer to the same physical copy.
  function route(menus: Quote[][], balances: { uid: string; uses: number }[], pool: BreakPool) {
    const { virus } = pool
    words[0] = menus.length
    words[1] = pool.grip
    words[2] = balances.length
    words[3] = virus?.sources.length ?? 0
    let cursor = 4
    for (const b of balances) words[cursor++] = b.uses
    if (virus) for (const amount of virus.remaining) words[cursor++] = amount
    for (const menu of menus) {
      words[cursor++] = menu.length
      for (const { cost, used, grip } of menu) {
        let actions = 0, shared = 0
        for (const uid in used) actions += used[uid]
        if (virus) for (const uid of virus.breakers) shared += used[uid] ?? 0
        words[cursor++] = cost
        words[cursor++] = grip
        words[cursor++] = actions
        words[cursor++] = shared
        for (const b of balances) words[cursor++] = used[b.uid] ?? 0
        if (virus) for (const s of virus.sources) words[cursor++] = s.local * (used[s.uid] ?? 0)
      }
    }
    if (cursor <= words.length && call(op.route, words, cursor)) return menus[0][words[0]]
  }

  function exposure(replies: Reply[], values: Map<string, number>, position: (i: number) => string) {
    if (!replies.length || replies.length > 8) return
    const slots = new Map<string, number>()
    let cursor = 2
    // Index only cards reachable by these attacks, in draw order. A card
    // that later moves to HQ keeps its slot across both piles.
    function add(key: string) {
      if (!slots.has(key)) slots.set(key, slots.size)
      words[cursor++] = slots.get(key)!
    }
    words[0] = replies.length
    for (let i = 0; i < replies.length; i++) {
      const { hand, top, attacks } = replies[i]
      let depth = 0
      for (const a of attacks) depth = Math.max(depth, a.rd)
      words[cursor++] = 0.8 ** i
      words[cursor++] = hand.length
      const length = cursor++
      words[cursor++] = attacks.length
      for (const key of hand) add(key)
      let j = 0
      for (; j < depth && j < 96; j++) {
        const key = position(top + j)
        if (!values.has(key)) break
        add(key)
      }
      if (j >= 96 && j < depth) return
      words[length] = j
      for (const a of attacks) {
        words[cursor++] = a.hq
        words[cursor++] = a.rd
      }
    }
    words[1] = slots.size
    for (const key of slots.keys()) words[cursor++] = values.get(key) ?? 0
    if (cursor <= words.length && call(op.exposure, words, cursor))
      return { points: words[0], hq: words[1], rd: words[2], route: replies.map((r, i) => r.attacks[words[3 + i]]) }
  }

  function defenses(ice: Face[], pending: { i: number; fee: number; first: number; forfeit: boolean }[],
      bank: number, recurring: number, max: number, forfeits: number, reserveRoot: boolean) {
    const n = ice.length
    if (n > 32) return
    words[0] = n
    words[1] = pending.length
    words[2] = bank
    words[3] = recurring
    words[4] = Math.min(max, n)
    words[5] = forfeits
    words[6] = Number(reserveRoot)
    let cursor = 7
    for (const f of ice) words[cursor++] = f.rezzed ? 0 : -1
    for (const p of pending) {
      words[cursor++] = p.i
      words[cursor++] = p.fee
      words[cursor++] = p.first
      words[cursor++] = Number(p.forfeit)
    }
    // Up to eight subsets, including declining all unrezzed layers.
    if (!call(op.defenses, words, Math.max(cursor, 1 + n * 8))) return
    const result: number[][] = []
    cursor = 1
    for (let i = 0; i < words[0]; i++) {
      const fees = []
      for (let j = 0; j < n; j++) fees.push(words[cursor++])
      result.push(fees)
    }
    return result
  }

  return { draw, breach, dive, ice, psi, route, exposure, defenses }
}

export const estimates = nativeAi && bind(nativeAi)
