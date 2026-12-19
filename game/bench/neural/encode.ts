import { knownCards } from '../../ai/revealed.ts'
import type { Memory } from '../../ai.ts'
import { cards } from '../../catalog.ts'
import type { Action, Face, View } from '../../types.ts'

export const dimensions = { state: 48, board: 20, actions: 24 }
const prints = new Map(Object.keys(cards).sort().map((id, i) => [id, i + 1]))
const card = (id?: string) => id ? prints.get(id) ?? 0 : 0
const phases = ['mulligan', 'action', 'choice', 'access', 'start-window', 'response', 'end-window',
  'initiation', 'approach-ice', 'encounter-ice', 'movement', 'inward', 'approach-server', 'success', 'breach', 'run-end']
const phase = (value?: string) => phases.indexOf(value ?? '') + 1
const kinds = ['credit', 'draw', 'run', 'play', 'advance', 'score', 'rez', 'ability', 'runner-ability',
  'dynamic-ability', 'expend', 'continue', 'end-turn', 'jack-out', 'purge', 'trash-resource', 'remove-tag',
  'keep', 'mulligan', 'choice', 'select', 'pass', 'discard']
const purposes = ['optional', 'accessLimit', 'access', 'markIce', 'hostOnIce', 'host', 'install', 'replace',
  'trash', 'discard', 'recover', 'order', 'run', 'targetServer', 'mode', 'jackOut', 'fireSub', 'playOperation',
  'moveUpgrade', 'advance', 'removeAdvancement', 'derez', 'recycle', 'returnToDeck', 'draw', 'forfeit',
  'psiBid', 'preventDamage', 'removeTags', 'recoverAgenda', 'purge']
const accesses = ['steal', 'trash', 'leave', 'ability']

function kind(a: Action) {
  if (a.access) return 112 + accesses.indexOf(a.access)
  if (a.pickPurpose) return (a.kind === 'select' ? 72 : 32) + purposes.indexOf(a.pickPurpose)
  return kinds.indexOf(a.kind) + 1 || 127
}

// Mode names are public engine discriminators. The two coordinates never
// depend on captions, translated terms, wire keys or private rule values.
function optionCode(a: Action) {
  const mode = typeof a.mode === 'string' ? a.mode : a.abilityMode ?? a.trigger ?? a.dynamic
  let n = 0
  for (const c of mode ?? '') n = Math.imul(n, 31) + c.charCodeAt(0)
  return n
}

// Called after observing the position and before remembering the chosen play.
// Indices reference this projection only. Board row zero is the null pointer.
export function encode(v: View, opponent: Readonly<Record<string, number>>, memory: Memory) {
  const { corp: c, runner: r, run, focus, accessing, funding, traceBid, psiBid, pickProgress } = v
  if (!v.decklist || c.deckOrder || r.deckOrder || v.side !== v.decision || !v.actions.length)
    throw Error('Expected an acting seat projection with its own starting list')
  const board: number[][] = []
  const slots = new Map<string, number>()
  const servers = new Map<string, number>()
  const row = (id?: string) => id && slots.get(id) || 0
  const server = (id?: string) => id && servers.get(id) || 0
  const slot = (id?: string) => id === 'new' ? -1 : id ? v.servers.findIndex(s => s.id === id) + 1 : 0
  function print(id: string, zone: number, count: number, pos = 0) {
    board.push([card(id), zone, 0, pos, count, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
  }
  function deck(list: Readonly<Record<string, number>>, zone: number) {
    for (const id of Object.keys(list).sort()) print(id, zone, list[id])
  }
  deck(v.side === 'corp' ? v.decklist : opponent, 1)
  deck(v.side === 'runner' ? v.decklist : opponent, 2)

  function face(f: Face, zone: number, site = 0, position = 0) {
    const id = f.id ?? f.seenId ?? (zone === 16 ? memory.knownRoots?.[f.uid] : undefined)
    const t = f.counters
    let live = 0, ends = 0
    if (f.subs) for (const s of f.subs) if (!s.broken && !s.fired) {
      live++
      if (s.subEffect?.end) ends++
    }
    const age = zone === 16 ? v.turn - (memory.seen?.[f.uid] ?? v.turn) : 0
    const used = f.turnLimits?.some(a => a.used) || f.runLimits?.some(a => a.used)
    const i = board.push([card(id), zone, site, position, 1, +!!f.rezzed, +!!(f.facedown || !f.id),
      t?.advancement ?? 0, t?.credit ?? 0, t?.power ?? 0, t?.virus ?? 0, t?.agenda ?? 0,
      f.strength ?? 0, live, ends, +(focus?.uid === f.uid), +(run?.ice === f.uid), age,
      +!!used, +!!f.installedThisTurn + 2 * +!!f.suppressed + 4 * (f.face ?? 0)])
    slots.set(f.uid, i)
    // Hosted pieces inherit the ordered position of their host on ice.
    if (f.hosted) for (const h of f.hosted) face(h, 17, site, position)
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
  v.servers.forEach((s, i) => {
    const site = i + 1
    const summary = board.push([0, 14, site, 0, s.root.length, s.ice.length,
      s.root.filter(f => !f.id).length, Math.max(0, ...s.root.map(f => f.counters?.advancement ?? 0)),
      s.ice.filter(f => f.rezzed).length, +!!s.marked, +(s.id === 'hq'), +(s.id === 'rd'),
      +(s.id === 'archives'), +(site > 3), +(run?.server === s.id), +(accessing?.from === s.id),
      memory.runs?.[s.id] ?? 0, +!!memory.reached?.[s.id],
      memory.stoppedRuns?.filter(t => t.server === s.id).length ?? 0, +(memory.bankhar === s.id)])
    servers.set(s.id, summary)
    s.ice.forEach((f, j) => face(f, 15, site, j + 1))
    s.root.forEach((f, j) => face(f, 16, site, j + 1))
  })
  if (focus && !row(focus.uid)) face(focus, 18)
  const revealed = knownCards(v, memory)
  if (revealed) {
    revealed.top.forEach((id, i) => { if (id) print(id, 19, 1, i + 1) })
    revealed.hand?.slice().sort().forEach(id => print(id, 20, 1))
  }
  pickProgress?.orderedPrints?.forEach((id, i) => print(id, 21, 1, i + 1))

  const purpose = v.actions[0].pickPurpose
  const common = purpose && v.actions.every(a => a.pickPurpose === purpose) ? purposes.indexOf(purpose) + 1 : 0
  const state = [
    +(v.side === 'runner'), +(v.active === 'runner'), v.turn, phase(v.phase), phase(v.window),
    c.credits, c.clicks, c.points, c.goal - c.points, c.deck, c.hand.length, c.handSize, c.badPub ?? 0,
    r.credits, r.clicks, r.points, r.goal - r.points, r.deck, r.hand.length, r.handSize, r.tags ?? 0,
    r.memory ?? 0, r.maxMemory ?? 0, v.servers.length,
    phase(run?.phase), slot(run?.server), run?.position ?? 0, run?.credits ?? 0,
    +!!(v.successfulRun || memory.success), +!!v.centralRuns?.includes('hq'),
    +!!v.centralRuns?.includes('rd'), +!!v.centralRuns?.includes('archives'),
    v.incomingDamage?.amount ?? 0, traceBid?.base ?? 0, traceBid?.corp ?? 0, traceBid?.link ?? 0,
    funding?.cost ?? 0, +!!psiBid, accessing?.index ?? 0, accessing?.total ?? 0,
    pickProgress?.picked.length ?? 0, pickProgress?.limit ?? 0, v.effectChoices?.step ?? 0,
    +!!v.reaction?.ordering, common, v.effectChoices?.limit ?? 0,
    +!!v.earlyChoice, +!!v.movementChoice,
  ]

  const actions = v.actions.map(a => {
    const destination = a.server ?? a.fixedServer ?? a.serverInstall?.server ??
      (typeof a.mode === 'string' && server(a.mode) ? a.mode : undefined)
    const source = row(a.card) || row(a.accessUid) || row(focus?.uid)
    const target = row(a.target) || row(a.triggerSubject) || server(destination) ||
      row(a.breakQuote?.ice) || (a.subIndex !== undefined ? row(run?.ice) : 0)
    const id = card(a.id ?? a.accessSource) || (source ? board[source - 1][0] : 0)
    const code = optionCode(a)
    return [id, kind(a), source, target, slot(destination), a.creditCost === null ? -1 : a.creditCost ?? 0,
      a.clickCost ?? 0, a.installCost ?? a.serverInstall?.cost ?? 0, a.breakCount ?? 0, a.boostCredits ?? 0,
      a.pickGain ?? a.triggerIncome ?? 0, a.deckPosition ?? 0, (a.subIndex ?? -1) + 1,
      (a.abilityIndex ?? -1) + 1, typeof a.mode === 'number' ? a.mode : 0,
      a.answer === undefined ? 0 : a.answer ? 1 : -1, +(a.mode === 'decline' || a.mode === 'done'),
      +!!a.secondary, a.trashFromHQ ?? 0, +!!a.earlyAnswer, +(a.dynamic === 'pump'),
      +!!a.subEffect?.end, (code & 63) - 32, ((code >>> 6) & 63) - 32]
  })
  // Some printed alternatives have no public mode. Keep their ordinal
  // only among otherwise identical answers. A reordered distinct move
  // retains its own features and no private copy ID is ever encoded.
  if (v.phase === 'choice') {
    const groups = new Map<string, number[][]>()
    for (const [i, row] of actions.entries()) {
      if (v.actions[i].kind !== 'choice') continue
      const key = row.join(',')
      const group = groups.get(key)
      if (group) group.push(row)
      else groups.set(key, [row])
    }
    for (const group of groups.values()) if (group.length > 1)
      group.forEach((row, index) => { row[23] = 33 + index })
  }
  return { state, board, actions }
}
