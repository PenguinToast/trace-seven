import type { Memory } from '../../ai.ts'
import { cards } from '../../catalog.ts'
import type { Face, View } from '../../types.ts'
import { encode as base } from './encode.ts'

// Keep the original adapter immutable so older training sets and checkpoints
// remain usable. Columns 20 and 21 are one-based relations, never scalars.
export const dimensions = { state: 48, board: 32, actions: 36 }
const ids = Object.keys(cards).sort()
const index = new Map(ids.map((id, i) => [id, i + 1]))
const card = (id?: string) => id ? index.get(id) ?? 0 : 0

/** The previous action is the encoded row this seat actually selected.
 * Do not re-use its pointers on the new board, or feed the current answer. */
export function encode(v: View, opponent: Readonly<Record<string, number>>, memory: Memory, previous?: readonly number[]) {
  const result = base(v, opponent, memory)
  const { board, actions } = result
  const { run, runSource } = v
  const slots = new Map<string, number>()
  const servers = new Map<string, number>()
  const faces = new Map<string, Face>()
  const slot = (id?: string) => id ? slots.get(id) ?? 0 : 0
  const site = (id?: string) => id ? servers.get(id) ?? 0 : 0
  for (const row of board) {
    row.length = dimensions.board
    row.fill(0, 20)
  }
  // A fact sends its features to the affected piece and its server, if any.
  function fact(zone: number, print: number, target: number, server: number, fields: number[]) {
    const row = Array<number>(dimensions.board).fill(0)
    row[0] = print
    row[1] = zone
    row[2] = server ? board[server - 1][2] : 0
    row[20] = target
    row[21] = server
    for (let i = 0; i < fields.length; i++) row[3 + i] = fields[i]
    board.push(row)
  }

  // Walk visible faces in the same order as the base adapter. Use handles
  // only here to resolve references to rows in this particular position.
  let cursor = board.findIndex(row => row[1] === 3)
  function face(f: Face, host = 0, server = 0) {
    const row = board[cursor], self = ++cursor
    slots.set(f.uid, self)
    faces.set(f.uid, f)
    row[20] = host
    row[21] = server
    row[22] = f.advancement ?? 0
    const types = f.iceTypes ?? (row[0] ? cards[ids[row[0] - 1]].subtypes : undefined)
    row[23] = +!!types?.includes('barrier')
    row[24] = +!!types?.includes('code gate')
    row[25] = +!!types?.includes('sentry')
    row[26] = f.hostedState === 'held' ? -1 : +!!f.hostedState
    row[27] = +(f.uid === runSource?.uid)
    row[28] = +!!(f.selected || v.pickProgress?.picked.includes(f.uid))
    row[29] = +(f.uid === run?.traversal?.bypassed)
    row[30] = +!!f.scoreEffect
    row[31] = f.hosted?.length ?? 0
    if (f.hosted) for (const h of f.hosted) face(h, self, server)
    if (f.subs) f.subs.forEach((s, i) => {
      const e = s.subEffect
      fact(24, row[0], self, server, [i + 1, +s.broken, +s.fired, +!!s.granted, +!!e?.end,
        e?.damage ?? 0, +!!e?.core, +!!e?.tag, e?.creditLoss ?? 0, +!!e?.trash,
        +!!e?.noSteal, +!!e?.returnToGrip, +!!e?.selfTrash, row[3], row[16]])
    })
  }
  for (const p of [v.corp, v.runner]) {
    face(p.identity)
    for (const pile of [p.hand, p.discard, p.scored, p.other]) for (const f of pile) face(f)
  }
  for (const f of v.rig) face(f)
  for (const s of v.servers) {
    const summary = board[cursor], server = ++cursor
    if (summary[1] !== 14) throw Error('Inconsistent server layout')
    servers.set(s.id, server)
    for (const f of s.ice) face(f, 0, server)
    for (const f of s.root) {
      const n = board[cursor][0]
      if (n) {
        const known = cards[ids[n - 1]]
        summary[22] += +(known.type === 'agenda')
        summary[23] += known.points ?? 0
        summary[24] += +(known.type === 'asset')
        summary[25] += known.trash ?? 0
        summary[26] += +known.subtypes.includes('ambush')
      }
      face(f, 0, server)
    }
    if (s.id === run?.server) {
      summary[27] = run.traversal?.iceAhead ?? -1
      summary[28] = +!!run.traversal?.reached
      summary[29] = +!!run.preventedStop
    }
    summary[30] = +(s.id === run?.replacement?.target)
    summary[31] = +(s.id === run?.replacement?.server)
  }
  if (v.focus && !slot(v.focus.uid)) face(v.focus)

  if (previous) {
    // Zone 22 stores action kind in column 3 for the model's shared embedding.
    // The site and position describe what the player chose at that time.
    fact(22, previous[0], 0, 0, [previous[1], previous[24], previous[25], previous[4],
      previous[5], previous[6], previous[11], previous[12], previous[13], previous[14],
      previous[15], previous[16], previous[22], previous[23]])
  }
  for (const choice of v.choices ?? []) {
    const target = slot(choice.card)
    const server = site(choice.server) || (target ? board[target - 1][21] : 0)
    fact(23, card(choice.id), target, server, [target ? board[target - 1][3] : 0, +!!choice.leavesAtRunEnd])
  }
  if (runSource || run) {
    const source = run?.replacement?.source ?? runSource
    fact(25, card(source?.id), slot(source?.uid), site(run?.server),
      [run?.position ?? 0, run?.credits ?? 0, +!!run?.replacement, run?.replacement?.total ?? 0])
  }
  for (const source of v.funding?.sources ?? [])
    fact(26, 0, slot(source.uid), 0, [source.total, source.assigned ?? -1, source.suggested ?? -1,
      +(source.kind === 'pool'), +(source.kind === 'run'), +!!source.stealth, +!!source.recurring, +!!source.trashOnEmpty])
  if (v.psiBid) fact(27, card(v.psiBid.id), slot(v.psiBid.uid), 0,
    [v.psiBid.available?.corp ?? 0, v.psiBid.available?.runner ?? 0])

  const ice = slot(run?.ice)
  const subs = run?.ice ? faces.get(run.ice)?.subs : undefined
  v.actions.forEach((a, i) => {
    const row = actions[i]
    if (!row[3] && (a.dynamic === 'auto-pump-and-break' || a.dynamic === 'pump' || a.breakCount))
      row[3] = ice
    if (!row[3] && a.runTargets?.length === 1) row[3] = site(a.runTargets[0])
    const target = board[(row[3] || row[2]) - 1]
    const effect = a.subEffect ?? (a.subIndex !== undefined ? subs?.[a.subIndex]?.subEffect : undefined)
    const quote = a.breakQuote ?? a.gripBreak
    row[21] = +!!effect?.end
    row.push(target?.[2] ?? 0, target?.[3] ?? 0, effect?.damage ?? 0, +!!effect?.tag,
      effect?.creditLoss ?? 0, +!!effect?.trash, +!!effect?.noSteal, a.gripBreak?.cards ?? a.gripPump ?? 0,
      a.counterBoost?.count ?? quote?.counterBoost?.count ?? 0, a.breakCounter?.count ?? quote?.breakCounter?.count ?? 0,
      quote ? quote.boost + quote.price : a.serverInstall?.minimum ?? 0, quote?.max ?? 0)
  })
  return result
}
