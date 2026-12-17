/** Opt-in enrichment of a single manual-compact-2 observation. Keep every
 * board address stable so the smaller profile and the wire shape still work. */
import type { Face, SubEffect, View } from '../../types.ts'
import type { compact } from './tensor.ts'

// Public possibilities only, including conditional ends. Also used to export
// the printed subroutines for the independent native implementation.
export function effects(e?: SubEffect) {
  return [+!!e?.end, e?.damage ?? 0, +!!e?.tag, e?.creditLoss ?? 0, +!!e?.trash, +!!e?.noSteal]
}

export function enrich(v: View, encoded: ReturnType<typeof compact>, subroutines = false): void {
  const { board, actions } = encoded
  let cursor = board.findIndex(row => row[1] === 13 || row[1] === 14)
  let current = 0, ice: Face | undefined
  function piece(f: Face, zone: number) {
    const row = board[cursor++]
    if (row?.[1] !== zone) throw Error('Unexpected compact board order')
    row[12] = f.id ? f.strength ?? 0 : 0
    if (zone === 15) {
      row[13] = row[14] = 0
      row[16] = +(f.uid === v.run?.ice)
      // A retained seenId on a facedown ice reveals no live properties.
      if (f.id && f.subs) for (let i = 0; i < f.subs.length; i++) {
        const s = f.subs[i], e = s.subEffect
        if (!s.broken && !s.fired) {
          row[13]++
          if (e?.end) row[14]++
        }
        if (subroutines) {
          // Append after all existing faces, access and previous action.
          // Keep the absolute position of settled rows and both links.
          const fact = [row[0], 24, row[2], i + 1, +s.broken, +s.fired, +!!s.granted, +!!e?.end,
            e?.damage ?? 0, +!!e?.core, +!!e?.tag, e?.creditLoss ?? 0, +!!e?.trash, +!!e?.noSteal,
            +!!e?.returnToGrip, +!!e?.selfTrash, row[3], row[16], 0, 0, cursor, row[21]]
          fact.length = row.length
          fact.fill(0, 22)
          board.push(fact)
        }
      }
      if (row[16]) {
        current = cursor
        ice = f
      }
    }
    if (f.hosted) for (const child of f.hosted) piece(child, 17)
  }
  for (const f of v.rig) piece(f, 13)
  for (const s of v.servers) {
    if (board[cursor++]?.[1] !== 14) throw Error('Unexpected compact server order')
    for (const f of s.ice) piece(f, 15)
    for (const f of s.root) piece(f, 16)
  }
  actions.forEach((row, i) => {
    const a = v.actions[i]
    row[11] = a.deckPosition ?? 0
    if (!current) return
    if (!row[3] && (a.subIndex !== undefined || a.breakCount || a.dynamic === 'pump' || a.dynamic === 'auto-pump-and-break')) {
      row[3] = current
      row[24] = board[current - 1][2]
      row[25] = board[current - 1][3]
    }
    // Only indexed, selectable subroutines have this semantics. Preserve
    // compact-2's choice ordinal on all other choices.
    if (a.subIndex !== undefined) {
      const sub = ice?.subs?.[a.subIndex]
      if (!sub || sub.broken || sub.fired) throw Error('Unavailable compact subroutine')
      const [end, ...rest] = effects(sub.subEffect)
      row[21] = end
      rest.forEach((value, j) => { row[26 + j] = value })
    }
  })
}
