import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { cards } from '../catalog.ts'
import { decisionLabel } from '../decisionLabels.ts'
import { breakCost } from '../engine/breakPlan.ts'
import { parseStop } from '../engine/timing.ts'
import { newEvents, parseTurnHeader } from '../logEvents.ts'
import { canViewReplay, maxReplayBytes, replayFormatVersion, type HistoryPoint, type ReplayResponse, type Tape } from '../protocol.ts'
import type { MovePlan, Side, Frame, View } from '../types.ts'
import { brief, canRewindFree, matchBacks, scopedPoint, seatView, withoutPreparation, type Match } from './model.ts'
import { decode, moveFrom, type Step } from './recording.ts'
import { check, Invalid } from './validation.ts'

const compress = promisify(gzip)

// Compress only the authorized projection. Start a fresh gzip stream per
// request and account for base64 in the JSON envelope.
export async function compressReplay(tape: Tape): Promise<ReplayResponse> {
  const raw = JSON.stringify(tape)
  const zipped = await compress(raw, { level: 3 })
  if (Math.ceil(zipped.length / 3) * 4 + 32 >= Buffer.byteLength(raw)) return tape
  return { encoding: 'gzip', data: zipped.toString('base64') }
}

type Decision = Omit<Step, 'frame'> & { turn: number; phase: string; label: string | null }
// Rows arrive newest first and can include abandoned lines. Replay indexes
// always count from the opening deal on the specified head's parent path.
export function branchPath<T extends Pick<Step, 'rev' | 'parent'>>(rows: T[], head: number) {
  return rows.filter(step => {
    if (step.rev !== head) return false
    head = step.parent
    return true
  }).reverse()
}

type EventLog = {
  branch: number
  head: number
  last?: Pick<View, 'log' | 'logCount'>
  entries: string[]
  firstEvent: Map<number, string>
}

export function actionLabel(v: View, key: string, { trashInstalled, breakPlan, discards, pickKeys, orderKeys, passOnApproach }: MovePlan = {}) {
  const a = v.actions.find((a) => a.key === key)
  if (a && passOnApproach) return decisionLabel(v, a) + ' · Pass if unchanged'
  if (key === 'respond' || key.startsWith('respond/')) return 'Respond between clicks'
  if (key === 'cancel-order') return 'Stop planned order'
  if (orderKeys) return 'Resolve in order · ' + orderKeys.map(k => v.actions.find(o => o.key === k)!.label).join(' → ')
  if (pickKeys && a?.triggerIncome) {
    const sources = v.actions.filter(o => pickKeys.includes(o.key))
    return 'Collect ' + sources.reduce((sum, o) => sum + (o.triggerIncome ?? 0), 0) + '₡ · ' +
      sources.map(o => o.label).join(', ')
  }
  if (pickKeys && v.pickGroup) {
    const cards = pickKeys.map(k => v.actions.find(o => o.key === k)!.label)
    return (v.pickProgress?.orderedPrints ? 'R&D order' : v.pickGroup.commit) + ' · ' + cards.join(', ')
  }
  if (discards) {
    const hand = v[v.side].hand
    const names = discards.map(uid => cards[hand.find(f => f.uid === uid)!.id!].title)
    return (a?.kind === 'end-turn' ? 'End turn · ' : '') + 'Discard ' + names.join(', ')
  }
  if (a?.breakQuote && breakPlan) {
    const ice = v.servers.flatMap((s) => s.ice).find((f) => f.uid === breakPlan.ice)
    const target = ice?.title ?? cards[ice?.id ?? '']?.title ?? 'ice'
    const source = a.card !== breakPlan.ice && a.id ? cards[a.id].title + ' → ' : ''
    const numbers = breakPlan.subs.map((i) => '#' + (i + 1)).join(', ')
    const { credits, clicks } = breakCost(a.breakQuote, breakPlan.subs.length)
    const cost = a.breakQuote.otherCost ?? (clicks ? clicks + (clicks === 1 ? ' click' : ' clicks') : credits + '₡')
    return `${source}${target} · Break ${numbers} · ${cost}`
  }
  if (a?.subIndex !== undefined) return `${v.prompt} · #${a.subIndex + 1} ${a.label}`
  if (a?.serverInstall && trashInstalled) {
    const { server, zone } = a.serverInstall
    const site = v.servers.find((s) => s.id === server)!
    const incoming = cards[a.id ?? v.focus?.id ?? '']?.title ?? 'card'
    const removed = site[zone].flatMap((f, i) =>
      trashInstalled.includes(f.uid) ? [`#${i + 1} ${f.title ?? cards[f.id ?? '']?.title ?? 'card'}`] : [],
    )
    const plan = removed.length ? 'Trash ' + removed.join(', ') : zone === 'ice' ? 'Keep all ice' : 'Keep all root cards'
    return `Install ${incoming} → ${site.label} · ${plan}`
  }
  if (a) return (v.prompt ? v.prompt + ' · ' : '') + decisionLabel(v, a)
  if (key === 'concede') return 'Concede'
  if (key === 'windows') return 'Change priority stops'
  if (key === 'funding') return 'Change credit sources'
  if (key === 'hold') return 'Change next priority stop'
  if (parseStop(key)) return 'Change window preference'
  return 'Decision'
}
// Each history row describes the decision we would undo. The target is
// its parent, never its own revision. Older saves have no decision index.
export function historyPoint(d: Decision, before?: Frame): HistoryPoint {
  const { parent: rev, side, turn, phase, label } = d
  if (label === 'Decision' && moveFrom(d.key).key === 'concede') return { rev, side, turn, phase, label: 'Concede' }
  if (label !== null) return { rev, side, turn, phase, label }
  const v = seatView(before!, side)
  return { rev, side, turn: v.turn, phase: v.phase, label: actionLabel(v, moveFrom(d.key).key) }
}

// Use the store's connection and transaction snapshot to follow one branch.
// Raw frames and decisions stay on the server. Public readers scope the
// history and replay before returning them to the requesting seat.
export function matchHistory(db: Client) {
  async function frames(m: Match, revisions: number[]) {
    if (!revisions.length) return new Map<number, Step>()
    const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=ANY($2::int[])', [
      m.id,
      revisions,
    ])
    return new Map(rows.map((step) => [step.rev, step]))
  }
  async function timeline(m: Match) {
    const { rows: all } = await db.query<Decision>(
      `SELECT rev,parent,side,key,turn,phase,label FROM steps
       LEFT JOIN decisions USING(id,rev) WHERE id=$1 AND rev<=$2 ORDER BY rev DESC`,
      [m.id, m.head],
    )
    return branchPath(all, m.head)
  }
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, path?: Decision[]) {
    const key = m.id + '/' + side
    let cached = logs.get(key)
    if (cached?.branch !== m.branch || cached.head > revision)
      cached = { branch: m.branch, head: -1, entries: [], firstEvent: new Map() }
    logs.delete(key)
    const through = Math.min(revision, m.head)
    if (cached.head < through) {
      const after = cached.head
      const revisions = (path ?? (await timeline(m)))
        .filter((d) => after < d.rev && d.rev <= through)
        .map((d) => d.rev)
      // Bound decompression memory independently of match length. Subsequent
      // reads extend the log without inflating any frames already visited.
      for (let i = 0; i < revisions.length; i += 128) {
        const batch = revisions.slice(i, i + 128)
        const rows = await frames(m, batch)
        for (const rev of batch) {
          const { frame } = decode(rows.get(rev)!)
          const view = side === 'spectator' || side === 'omni' ? frame[side] : seatView(frame, side)
          check(view, 'Public log unavailable')
          const { log, logCount } = view
          const current = { log, logCount }
          const added = newEvents(cached.last, current)
          for (const entry of added) cached.entries.push(entry)
          // Don't attribute the next turn's mandatory draw to the preceding decision.
          if (added.length && !parseTurnHeader(added[0])) cached.firstEvent.set(rev, added[0])
          cached.last = current
          cached.head = rev
        }
      }
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side | 'spectator' | 'omni', revision: number) {
    return (await eventLog(m, side, revision)).entries
  }

  async function history(m: Match, s: Side) {
    const fullPath = await timeline(m)
    const { firstEvent } = await eventLog(m, s, m.head, fullPath)
    const path = fullPath.slice(1)
    const history: HistoryPoint[] = []
    for (let i = 0; i < path.length; i += 128) {
      const batch = path.slice(i, i + 128)
      const legacy = await frames(m, batch.filter((d) => d.label === null).map((d) => d.parent))
      for (const d of batch) {
        const prev = legacy.get(d.parent)
        const point = scopedPoint(historyPoint(d, prev && decode(prev).frame), s)
        // Mask the opponent's decision first, then attach only what *this* seat saw.
        if (d.side !== s) point.event = firstEvent.get(d.rev)
        else if (canRewindFree(m, s, point.rev)) point.free = true
        history.push(point)
      }
    }
    return { history }
  }
  async function replay(m: Match, s: Side, perspective: Side | 'omni') {
    check(m.winner, 'Complete the match first')
    check(canViewReplay(brief(m, s), perspective), perspective === 'omni'
      ? 'Both seats must share first' : 'Your opponent hasn’t shared that view.')
    return recording(m, s, perspective, await timeline(m))
  }
  // Callers authorize the perspective and choose a single branch before
  // reading frames. The player-facing store exposes only replay() above.
  async function recording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[]) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const views: View[] = []
    const decisions: string[] = []
    const result: Tape = { formatVersion: replayFormatVersion, version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m), views, decisions }
    function describe({ side, key, label }: Decision) {
      const previous = views.at(-1)
      if (!previous) return 'Opening deal'
      // Only the acting seat may see its private menu. Never reconstruct
      // the opponent's input from a privileged frame for a limited tape.
      if (side !== perspective && perspective !== 'omni') return side + ' decision'
      // A retired recovery format must not make the recorded board
      // unreadable. Use the saved caption and never echo an opaque key.
      let move: ReturnType<typeof moveFrom>
      try {
        move = moveFrom(key)
      } catch (error) {
        if (!(error instanceof Invalid || error instanceof SyntaxError)) throw error
        return label ? side + ' · ' + label : side + ' decision'
      }
      const { key: original, input } = move
      const action = previous.actions.find((a) => a.key === original)
      if (label && (input?.trashInstalled || input?.trashIce || input?.breakPlan || input?.discards ||
          input?.passOnApproach || action?.subIndex !== undefined))
        return side + ' · ' + label
      const caption = action ? decisionLabel(previous, action) : original === 'concede' ? 'Concede' : label
      return caption ? side + ' · ' + caption : side + ' decision'
    }
    // Limit the requested perspective only. Private menu size must not
    // affect the other player's export. Reserve room for the RPC envelope.
    let bytes = 1024 + Buffer.byteLength(JSON.stringify(result))
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const tape = await frames(m, batch.map((d) => d.rev))
      for (const d of batch) {
        const step = tape.get(d.rev)
        check(step?.frame.length, 'This position was removed when the match was rewound.')
        const { frame } = decode(step)
        const board = perspective === 'omni' ? frame.omni : seatView(frame, perspective)
        check(board, 'This recording lacks that perspective')
        const v = withoutPreparation(board)
        if (perspective === 'omni') v.side = s
        const decision = describe(d)
        bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + 2
        check(bytes <= maxReplayBytes, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
        views.push(v)
        decisions.push(decision)
      }
    }
    return result
  }

  return { frames, timeline, matchLog, history, replay, recording }
}
