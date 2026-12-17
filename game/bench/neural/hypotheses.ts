/** Offline joint belief examples. The scoring path sees only projections and sampled positions. */
import type { Context } from '../../ai/context.ts'
import type { OpponentList } from '../../ai/opponent.ts'
import { cards } from '../../catalog.ts'
import type { Match } from '../../engine.ts'
import type { View } from '../../types.ts'
import { dimensions, encode } from './encode2.ts'
import type { StackMemory } from './stackMemory.ts'
import type { World } from './worlds.ts'

export type Description = { state: number[]; board: number[][]; slots: number[][] }
const prints = new Map(Object.keys(cards).sort().map((id, i) => [id, i + 1]))
const print = (id?: string) => id ? prints.get(id) ?? 0 : 0
const ice = 1, root = 2, hand = 3, rd = 4, stackTop = 5
const rival = (v: View) => v.side === 'runner' ? 'corp' : 'runner'

// Keep handles inside one seat's bookkeeping. Moving to a new server or
// zone starts a new observation. Reordering in the same zone does not.
const key = (site: string, zone: string, uid: string) => site + '/' + zone + '/' + uid
export function updateAges(x: Context, ages: Map<string, number>) {
  const live = new Set<string>()
  for (const s of x.v.servers) for (const zone of ['ice', 'root'] as const) for (const f of s[zone]) {
    const id = key(s.id, zone, f.uid)
    live.add(id)
    if (!ages.has(id)) ages.set(id, x.v.turn)
  }
  for (const id of ages.keys()) if (!live.has(id)) ages.delete(id)
}

const events = ['draw', 'install', 'play', 'discard', 'return', 'shuffle', 'reveal', 'transfer', 'trash',
  'run', 'successfulRun', 'score', 'steal', 'addToScore', 'damage', 'sabotage', 'remove', 'recover', 'mulligan',
  'iceSwap', 'psi', 'trace', 'prevent', 'purge', 'aside', 'forfeit', 'resolve']

function evidence(board: number[][], fields: number[]) {
  const row = Array<number>(dimensions.board).fill(0)
  fields.forEach((n, i) => { row[i] = n })
  board.push(row)
}

export function describe(x: Context, opponent: OpponentList, ages: Map<string, number>, stack?: StackMemory): Description {
  const { v, m } = x
  if (stack && (stack.side !== v.side || stack.size !== v.runner.deck || stack.at !== (v.logCount ?? -1)))
    throw Error('Stale stack observations')
  updateAges(x, ages)
  const other = v[rival(v)].hand
  const revealed = m.revealed?.side === v.side ? m.revealed : undefined
  // A remembered title guarantees at least one copy. A currently visible
  // copy of that title can already account for that observation.
  const held = [...new Set(revealed?.hand)].filter(id => !other.some(f => f.id === id))
  const memory = revealed ? { ...m, revealed: { ...revealed, hand: held } } : m
  const { state, board } = encode(v, opponent, memory)
  const slots: number[][] = []
  for (const [i, row] of board.entries()) {
    if (row[1] !== 15 && row[1] !== 16) continue
    const s = v.servers[row[2] - 1], zone = row[1] === 15 ? 'ice' : 'root'
    const f = s[zone][row[3] - 1]
    row[17] = v.turn - ages.get(key(s.id, zone, f.uid))!
    if (row[0]) continue
    const server = board[row[21] - 1]
    // Kind, one-based piece/server links, site, position, age, advancement,
    // hosted count, remote, ice, rezzed ice, roots, reached, runs, known, size.
    slots.push([zone === 'ice' ? ice : root, i + 1, row[21], row[2], row[3], row[17], row[7], row[31],
      server[13], server[5], server[8], server[4], server[17], server[16], 0, 0])
  }
  function pile(kind: number, size: number, known = 0) {
    slots.push([kind, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, known, size])
  }
  const known = other.filter(f => f.id).length + held.length
  for (let i = known; i < other.length; i++) pile(hand, other.length, known)
  if (v.corp.deck && !revealed?.top[0]) pile(rd, v.corp.deck)
  if (stack && v.runner.deck && !stack.top[0]) pile(stackTop, v.runner.deck)
  stack?.top.forEach((id, i) => { if (id) evidence(board, [print(id), 28, 0, i + 1, 1]) })
  // Projected events already respect private access and reveal audiences.
  // Retain recency, public quantity and location, never a log/copy handle.
  const recent = v.events?.slice(-12) ?? []
  recent.forEach((e, i) => {
    const run = e.kind === 'run' ? e : undefined
    const id = 'id' in e ? e.id : e.kind === 'reveal' ? e.ids?.[0] : run?.access?.id ?? run?.start?.sourceId
    const site = run?.start?.server ?? run?.access?.from ?? ('from' in e ? e.from : undefined)
    evidence(board, [print(id), 29, v.servers.findIndex(s => s.id === site) + 1, recent.length - i,
      events.indexOf(e.kind) + 1, 'side' in e ? (e.side === 'runner' ? 1 : -1) : 0,
      ('count' in e ? e.count : 'points' in e ? e.points : e.kind === 'damage' ? e.amount : 0) ?? 0,
      +!!run?.start, +!!run?.access, +!!run?.outcome])
  })
  return { state, board, slots }
}

type Card = string | { id: string }
type Pile = { hand?: Card[]; deck?: Card[] }
type Position = { corp: Pile; runner: Pile; servers?: { id: string; ice?: Card[]; root?: Card[] }[] }
const numberOf = (p?: Card) => print(typeof p === 'string' ? p : p?.id)

// Both label sources use exactly the same projection into slot order.
// Compare previously observed facts before accepting an offline example.
function assignment(x: Context, position: Position, d: Description) {
  const side = rival(x.v)
  const unknown = position[side].hand?.map(numberOf) ?? []
  if (unknown.length !== x.v[side].hand.length) return
  function installed(site: number, zone: number, pos: number) {
    const server = position.servers?.[site - 1]
    if (!server || server.id !== x.v.servers[site - 1]?.id) return 0
    return numberOf((zone === ice ? server.ice : server.root)?.[pos - 1])
  }
  for (const [id, zone, site, pos] of d.board) {
    if (!id) continue
    if (zone === 20 || zone === (side === 'corp' ? 5 : 6)) {
      const i = unknown.indexOf(id)
      if (i < 0) return
      unknown.splice(i, 1)
    } else if (zone === 19 || zone === 28) {
      if (numberOf(position[zone === 19 ? 'corp' : 'runner'].deck?.[pos - 1]) !== id) return
    } else if ((zone === 15 || zone === 16) && installed(site, zone === 15 ? ice : root, pos) !== id) return
  }
  // Identical hand slots describe a multiset. Sort only the unknown copies.
  unknown.sort((a, b) => a - b)
  let next = 0
  const ids = d.slots.map(([kind, , , site, pos]) => kind === hand ? unknown[next++] :
    kind === rd || kind === stackTop ? numberOf(position[kind === rd ? 'corp' : 'runner'].deck?.[0]) :
    installed(site, kind, pos))
  if (next === unknown.length && ids.every(Boolean)) return ids
}

export function hypothesis(x: Context, world: World, description: Description): number[] {
  const ids = assignment(x, world.puzzle, description)
  if (!ids) throw Error('Sample contradicts the observed position')
  return ids
}

/** Training targets only. Withhold until the deal is over. */
export function truth(x: Context, game: Match, description: Description): number[] | undefined {
  return assignment(x, game, description)
}
