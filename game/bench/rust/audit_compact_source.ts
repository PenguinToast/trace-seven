/** E878. Private pre-reduction input for the compact-9 referee.
 * Construct only fields used by paths, linkedRows, reduce and complete.
 * The general v2 projection remains the oracle for this experiment.
 * No prompt text, event log, actor indices or previous live rows. */
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'

type List = Readonly<Record<string, number>>
type Phase = (value?: string) => number
type Kind = (a: Action) => number

export function compactSource(ids: ReadonlyMap<string, number>, phase: Phase, kind: Kind) {
  const print = (id?: string) => id ? ids.get(id) ?? 0 : 0
  const catalog = new Map([...ids].map(([name, index]) => [index, cards[name]]))
  return function input(v: View, opponent: List, previous?: readonly number[]) {
    const { corp: c, runner: r, run } = v
    if (v.focus !== undefined || v.accessing?.id || !v.decklist || c.deckOrder || r.deckOrder ||
        v.side !== v.decision || !v.actions.length) throw Error('Expected a compact acting projection')

    const board: number[][] = []
    const slots = new Map<string, number>(), servers = new Map<string, number>()
    const row = (id?: string) => id && slots.get(id) || 0
    const server = (id?: string) => id && servers.get(id) || 0
    const site = (id?: string) => id === 'new' ? -1 : board[server(id) - 1]?.[2] ?? 0

    function deck(list: List, zone: number) {
      for (const id of Object.keys(list).sort()) {
        const b = Array<number>(32).fill(0)
        b[0] = print(id)
        b[1] = zone
        b[4] = list[id]
        board.push(b)
      }
    }
    deck(v.side === 'corp' ? v.decklist : opponent, 1)
    deck(v.side === 'runner' ? v.decklist : opponent, 2)

    function face(f: Face, zone: number, location = 0, position = 0, parent = 0, host = 0) {
      const id = print(f.id ?? f.seenId)
      const types = f.iceTypes ?? catalog.get(id)?.subtypes
      const t = f.counters
      const self = board.push([
        id, zone, location, position, 1, +!!f.rezzed, +!!(f.facedown || !f.id),
        t?.advancement ?? 0, t?.credit ?? 0, t?.power ?? 0, t?.virus ?? 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, host, parent, 0,
        +!!types?.includes('barrier'), +!!types?.includes('code gate'), +!!types?.includes('sentry'),
        0, 0, 0, 0, 0, 0,
      ])
      slots.set(f.uid, self)
      if (f.hosted) for (const child of f.hosted) face(child, 17, location, position, parent, self)
      return id
    }
    for (const p of [c, r]) {
      const side = +(p === r)
      face(p.identity, 3 + side)
      for (const f of p.hand) face(f, 5 + side)
      for (const f of p.discard) face(f, 7 + side)
      for (const f of p.scored) face(f, 9 + side)
      for (const f of p.other) face(f, 11 + side)
    }
    for (const f of v.rig) face(f, 13)
    for (const [i, s] of v.servers.entries()) {
      const location = i + 1
      const summary = [
        0, 14, location, 0, s.root.length, s.ice.length, 0, 0, 0, +!!s.marked, +(s.id === 'hq'),
        +(s.id === 'rd'), +(s.id === 'archives'), +(location > 3), +(run?.server === s.id),
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      ]
      const parent = board.push(summary)
      servers.set(s.id, parent)
      for (let j = 0; j < s.ice.length; j++) {
        const f = s.ice[j]
        if (f.rezzed) summary[8]++
        face(f, 15, location, j + 1, parent)
      }
      for (let j = 0; j < s.root.length; j++) {
        const f = s.root[j]
        if (!f.id) summary[6]++
        summary[7] = Math.max(summary[7], f.counters?.advancement ?? 0)
        const known = catalog.get(face(f, 16, location, j + 1, parent))
        if (known) {
          summary[22] += +(known.type === 'agenda')
          summary[23] += known.points ?? 0
          summary[24] += +(known.type === 'asset')
          summary[25] += known.trash ?? 0
          summary[26] += +known.subtypes.includes('ambush')
        }
      }
    }
    if (previous) board.push([
      previous[0], 22, 0, previous[1], previous[24], previous[25], previous[4], previous[5], previous[6],
      previous[11], previous[12], previous[13], previous[14], previous[15], previous[16], previous[22],
      previous[23], previous[21], 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ])
    const state = [
      +(v.side === 'runner'), +(v.active === 'runner'), v.turn, phase(v.phase), phase(v.window),
      c.credits, c.clicks, c.points, c.goal - c.points, c.deck, c.hand.length, c.handSize, c.badPub ?? 0,
      r.credits, r.clicks, r.points, r.goal - r.points, r.deck, r.hand.length, r.handSize, r.tags ?? 0,
      r.memory ?? 0, r.maxMemory ?? 0, v.servers.length,
      phase(run?.phase), site(run?.server), run?.position ?? 0, run?.credits ?? 0,
      0, 0, 0, 0, 0, 0, 0, 0, 0, 0, v.accessing?.index ?? 0, v.accessing?.total ?? 0,
      0, 0, 0, 0, 0, 0, 0, 0,
    ]
    const actions = v.actions.map(a => {
      const destination = a.server ?? a.fixedServer ?? a.serverInstall?.server ??
        (typeof a.mode === 'string' && server(a.mode) ? a.mode : undefined)
      const source = row(a.card) || row(a.accessUid)
      const target = row(a.target) || row(a.triggerSubject) || server(destination) || row(a.breakQuote?.ice) ||
        (a.subIndex !== undefined || a.dynamic === 'auto-pump-and-break' ||
          a.dynamic === 'pump' || a.breakCount ? row(run?.ice) : 0) ||
        (a.runTargets?.length === 1 ? server(a.runTargets[0]) : 0)
      const pointed = board[(target || source) - 1]
      const id = print(a.id ?? a.accessSource) || board[source - 1]?.[0] || 0
      // reduce supplies mode coordinates and the ordinal among identical choices.
      return [
        id, kind(a), source, target, site(destination), a.creditCost === null ? -1 : a.creditCost ?? 0,
        a.clickCost ?? 0, 0, a.breakCount ?? 0, a.boostCredits ?? 0, 0, 0,
        (a.subIndex ?? -1) + 1, (a.abilityIndex ?? -1) + 1, typeof a.mode === 'number' ? a.mode : 0,
        a.answer === undefined ? 0 : a.answer ? 1 : -1, +(a.mode === 'decline' || a.mode === 'done'),
        0, 0, 0, +(a.dynamic === 'pump'), 0, 0, 0, pointed?.[2] ?? 0, pointed?.[3] ?? 0,
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
      ]
    })
    return { state, board, actions }
  }
}
