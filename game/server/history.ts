import type { Client } from 'pg'
import { promisify } from 'node:util'
import { gzip } from 'node:zlib'
import { cards } from '../catalog.ts'
import { cardName, english, joinMessages, labeled, msg, named, serverName, type Message } from '../engine/messages.ts'
import { legacyMessage } from '../engine/legacyMessages.ts'
import { validPlaybackMove } from '../engine/playbackMove.ts'
import { packBoard, playbackBoard, playbackWriter } from '../engine/playback.ts'
import { archiveBase, expandArchive, isStored, recordingReader, readStored, storageVersion, type ArchiveBase } from './boardStorage.ts'
import { decisionCaption, prunedCaption } from './decisionCaptions.ts'
import { historicalMove } from './historicalMove.ts'
import { replayCaption } from '../engine/promoteReplay.ts'
import { decisionMessage } from '../decisionLabels.ts'
import { breakCost } from '../engine/breakPlan.ts'
import { parseStop } from '../engine/timing.ts'
import { newLogMessages } from '../logEvents.ts'
import type { StructuredLog } from '../engine/logMessages.ts'
import { canViewReplay, maxReplayBytes, replayFormatVersion, type PlaybackTape, type CompactTape, type HistoryPoint, type ReplayResponse, type Tape } from '../protocol.ts'
import type { MovePlan, Side, Frame, View } from '../types.ts'
import { brief, canRewindFree, matchBacks, privateBoard, scopedPoint, seatView, withoutPreparation, type Match } from './model.ts'
import { moveFrom } from './legacy/recording.ts'
import { decode, unpack, type FrameRow, type Recording, type Step } from './recording.ts'
import { check, Invalid } from './validation.ts'

// Old URLs counted every entry on the selected branch, including changes
// to timing settings. Resolve only the requested position while projecting.
export type LegacyBookmark = { move: number; step?: number }

const compress = promisify(gzip)

// Compress only the authorized projection. Start a fresh gzip stream per
// request and account for base64 in the JSON envelope.
export async function compressReplay(tape: Tape | CompactTape | PlaybackTape): Promise<ReplayResponse> {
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
  read: ReturnType<typeof recordingReader>
  branch: number
  head: number
  last?: Pick<View, 'log' | 'logCount'>
  entries: StructuredLog[]
  firstEvent: Map<number, StructuredLog>
  moveCaptions: Map<number, Message>
}

export function actionMessage(v: View, key: string, { trashInstalled, breakPlan, discards, pickKeys, orderKeys, passOnApproach }: MovePlan = {}): Message {
  const find = (key: string) => v.actions.find(o => o.key === key)
  const a = find(key)
  const label = (item: View['actions'][number]) => item.labelMessage ?? legacyMessage(item.label)
  const prompt = v.promptMessage ?? (v.prompt && legacyMessage(v.prompt))
  if (a && passOnApproach) return joinMessages([decisionMessage(v, a), msg('Pass if unchanged')])
  if (key === 'respond' || key.startsWith('respond/')) return msg('Respond between clicks')
  if (key === 'cancel-order') return msg('Stop planned order')
  if (orderKeys) return joinMessages([msg('Resolve in order'), joinMessages(orderKeys.map(k => label(find(k)!)), ' → ')])
  if (pickKeys && a?.triggerIncome) {
    const sources = v.actions.filter(o => pickKeys.includes(o.key))
    const total = sources.reduce((sum, o) => sum + (o.triggerIncome ?? 0), 0)
    return joinMessages([msg('Collect {0}₡', total), joinMessages(sources.map(label), ', ')])
  }
  if (pickKeys && v.pickGroup) {
    const picked = pickKeys.map(k => label(find(k)!))
    return joinMessages([v.pickProgress?.orderedPrints ? msg('R&D order') : v.pickGroup.commitMessage ?? legacyMessage(v.pickGroup.commit), joinMessages(picked, ', ')])
  }
  if (discards) {
    const hand = v[v.side].hand
    const names = discards.map(uid => cardName(cards[hand.find(f => f.uid === uid)!.id!].title))
    const discard = msg('Discard {0}', joinMessages(names, ', '))
    return a?.kind === 'end-turn' ? joinMessages([msg('End turn'), discard]) : discard
  }
  if (a?.breakQuote && breakPlan) {
    const ice = v.servers.flatMap(s => s.ice).find(f => f.uid === breakPlan.ice)
    const title = ice?.title ?? cards[ice?.id ?? '']?.title
    const target = title ? cardName(title) : msg('ice')
    const source = a.card !== breakPlan.ice && a.id && cardName(cards[a.id].title)
    const numbers = breakPlan.subs.map(i => '#' + (i + 1)).join(', ')
    const { credits, clicks } = breakCost(a.breakQuote, breakPlan.subs.length)
    const cost = a.breakQuote.otherCostMessage ?? (a.breakQuote.otherCost ? legacyMessage(a.breakQuote.otherCost) : clicks
      ? named(clicks === 1 ? '{n} click' : '{n} clicks', { n: clicks }) : msg('{0}₡', credits))
    return joinMessages([source ? joinMessages([source, target], ' → ') : target, msg('Break {0}', numbers), cost])
  }
  if (a?.subIndex !== undefined) return joinMessages([...(prompt ? [prompt] : []), msg('#{0} {1}', a.subIndex + 1, label(a))])
  if (a?.serverInstall && trashInstalled) {
    const { server, zone } = a.serverInstall
    const site = v.servers.find(s => s.id === server)!
    const incoming = cards[a.id ?? v.focus?.id ?? '']?.title
    const removed = site[zone].flatMap((f, i) => {
      const title = f.title ?? cards[f.id ?? '']?.title
      return trashInstalled.includes(f.uid) ? [msg('#{0} {1}', i + 1, title ? cardName(title) : msg('card'))] : []
    })
    const plan = removed.length ? msg('Trash {0}', joinMessages(removed, ', ')) : msg(zone === 'ice' ? 'Keep all ice' : 'Keep all root cards')
    const install = msg('Install {0}', incoming ? cardName(incoming) : msg('card'))
    return joinMessages([joinMessages([install, serverName(site.label)], ' → '), plan])
  }
  if (a) return joinMessages([...(prompt ? [prompt] : []), decisionMessage(v, a)])
  if (key === 'concede') return msg('Concede')
  if (key === 'windows') return msg('Change priority stops')
  if (key === 'funding') return msg('Change credit sources')
  if (key === 'hold') return msg('Change next priority stop')
  if (parseStop(key)) return msg('Change window preference')
  return msg('Decision')
}
// Read the stored caption without inflating the previous board. Older
// writers used decisions.label and some of their move formats are retired.
function recordedMove(key: string | null) {
  if (key === null) return
  try { return moveFrom(key) } catch (error) {
    if (!(error instanceof Invalid || error instanceof SyntaxError)) throw error
  }
}
function recordedCaption(label: string | null, saved?: Message) {
  if (label !== null) return prunedCaption(label) ?? replayCaption(label, saved)
  if (saved) return replayCaption(english(saved), saved)
}
function indexedPoint({ parent: rev, side, key, turn, phase, label }: Decision, caption?: Message): HistoryPoint | undefined {
  if (turn == null || phase == null) return
  if (caption) return { rev, side, turn, phase, ...labeled(caption) }
  const move = recordedMove(key)
  const message = recordedCaption(label, move?.labelMessage)
  if (!message) return
  const corrected = move?.key === 'concede' && message.key === 'Decision' ? msg('Concede') : message
  return { rev, side, turn, phase, ...labeled(corrected) }
}
// Only pre-index saves need the acting seat's original offer. The rewind
// target is the parent of the decision, never its own revision.
function unindexedPoint(d: Decision, before: Frame, caption?: Message): HistoryPoint {
  const v = seatView(before, d.side)
  const message = caption ?? actionMessage(v, moveFrom(d.key).key)
  return { rev: d.parent, side: d.side, turn: v.turn, phase: v.phase, ...labeled(message) }
}
function recordedDecision(record: Recording, side: Side): Message | undefined {
  const { playback } = record
  if (!playback) return
  check(playback.kind !== 'opening' && playback.actor === side, 'This recording is incomplete.')
  return decisionCaption(playback, record.caption)
}
export function historyPoint(d: Decision, before: Frame, after: Recording): HistoryPoint {
  const caption = recordedDecision(after, d.side)
  return indexedPoint(d, caption) ?? unindexedPoint(d, before, caption)
}

// Use the store's connection and transaction snapshot to follow one branch.
// Raw frames and decisions stay on the server. Public readers scope the
// history and replay before returning them to the requesting seat.
export function matchHistory(db: Client) {
  async function frames(m: Match, revisions: number[]) {
    if (!revisions.length) return new Map<number, FrameRow>()
    const { rows } = await db.query<FrameRow>('SELECT rev,frame FROM steps WHERE id=$1 AND rev=ANY($2::int[])', [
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
    if (cached?.branch !== m.branch || cached.head > revision) {
      cached = { branch: m.branch, head: -1, entries: [], firstEvent: new Map(),
        moveCaptions: new Map(), read: recordingReader(db, m.id) }
    }
    logs.delete(key)
    let immutable = true
    const through = Math.min(revision, m.head)
    if (cached.head < through) {
      const after = cached.head
      // Fetch links for just the unseen suffix of an open log.
      const line = path ?? branchPath((await db.query<Pick<Decision, 'rev' | 'parent'>>(
        'SELECT rev,parent FROM steps WHERE id=$1 AND rev>$2 AND rev<=$3 ORDER BY rev DESC',
        [m.id, after, m.head],
      )).rows, m.head)
      const revisions = line.filter(d => after < d.rev && d.rev <= through).map(d => d.rev)
      for (let i = 0; i < revisions.length; i += 128) {
        const batch = revisions.slice(i, i + 128)
        const rows = await cached.read(batch)
        for (const rev of batch) {
          const record = rows.get(rev)!
          const { frame, playback } = record
          if (!playback) immutable = false
          // Reuse the same read for the rewind index. Keep private choices
          // only in the actor's cache, never in the other seat's log.
          if (playback && playback.kind !== 'opening' && (side === 'corp' || side === 'runner'))
            cached.moveCaptions.set(rev, playback.actor === side ? decisionCaption(playback, record.caption) : msg('Decision'))
          const view = side === 'spectator' || side === 'omni' ? frame[side] : seatView(frame, side)
          check(view, 'Public log unavailable')
          const { log, logCount } = view
          const current = { log, logCount }
          const added = newLogMessages(cached.last, view)
          for (const entry of added) cached.entries.push(entry)
          // Don't attribute the next turn's mandatory draw to the preceding decision.
          if (added.length && added[0].turn === undefined) cached.firstEvent.set(rev, added[0])
          cached.last = current
          cached.head = rev
        }
      }
    }
    // The migration may replace every legacy row without changing the head
    // or branch. Retain a reader across requests only for immutable rows.
    if (immutable) logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side | 'spectator' | 'omni', revision: number, structured = false) {
    const { entries } = await eventLog(m, side, revision)
    return structured ? entries : entries.map(entry => entry.raw)
  }

  async function history(m: Match, s: Side) {
    const fullPath = await timeline(m)
    const { firstEvent, moveCaptions } = await eventLog(m, s, m.head, fullPath)
    const path = fullPath.slice(1)
    const history: HistoryPoint[] = []
    const read = recordingReader(db, m.id)
    for (let i = 0; i < path.length; i += 128) {
      const batch = path.slice(i, i + 128)
      const indexed = batch.map(d => indexedPoint(d, moveCaptions.get(d.rev)))
      const legacy = await read(batch.flatMap((d, i) => indexed[i] ? [] : [d.parent]))
      for (const [i, d] of batch.entries()) {
        const point = scopedPoint(indexed[i] ?? unindexedPoint(d, legacy.get(d.parent)!.frame, moveCaptions.get(d.rev)), s)
        // Mask the opponent's decision first, then attach only what *this* seat saw.
        if (d.side !== s) {
          point.eventMessage = firstEvent.get(d.rev)
          point.event = point.eventMessage?.raw
        }
        else if (canRewindFree(m, s, point.rev)) point.free = true
        history.push(point)
      }
    }
    return { history }
  }
  function authorizeReplay(m: Match, s: Side, perspective: Side | 'omni') {
    check(m.winner, 'Complete the match first')
    check(canViewReplay(brief(m, s), perspective), perspective === 'omni'
      ? 'Both seats must share first' : 'Your opponent hasn’t shared that view.')
  }
  async function replay(m: Match, s: Side, perspective: Side | 'omni') {
    authorizeReplay(m, s, perspective)
    return recording(m, s, perspective, await timeline(m))
  }
  async function playback(m: Match, s: Side, perspective: Side | 'omni', bookmark?: LegacyBookmark) {
    authorizeReplay(m, s, perspective)
    return playbackRecording(m, s, perspective, await timeline(m), undefined, bookmark)
  }

  // Read one projection only. Once historical rows have been backfilled,
  // neither private recovery inputs nor live menus participate in playback.
  async function playbackRecording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[], reported?: number, bookmark?: LegacyBookmark) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const writer = playbackWriter({ version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m) },
      () => new Invalid('Replay exceeds 32 MiB. Open the final board or match log instead.'))
    const target = bookmark && path[Math.min(bookmark.move, path.length - 1)]
    let parent: FrameRow | undefined, base: ArchiveBase | undefined
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const rows = await frames(m, batch.map(d => d.rev))
      for (const d of batch) {
        const step = rows.get(d.rev)
        check(step?.frame.length, 'This position was removed when the match was rewound.')
        const saved = isStored(step.frame) ? readStored(step.frame) : unpack(step)
        if (saved.formatVersion === storageVersion) {
          check(d.rev === 0 ? d.parent === -1 : saved.base === d.parent, 'This recording is incomplete.')
          if (!base && parent) base = archiveBase(decode(parent).frame, parent.rev)
          base = expandArchive(saved, d.rev, base)
        } else base = undefined
        const move = saved.formatVersion === storageVersion ? saved.playback : historicalMove(parent && decode(parent), d)
        check(validPlaybackMove(move) && (d.rev === 0 ? move.kind === 'opening'
          : move.kind !== 'opening' && move.actor === d.side), 'This recording is incomplete.')
        parent = base ? undefined : step
        writer.append(move, () => {
          const raw = saved.formatVersion === storageVersion ? base!.boards[perspective] : saved.frame[perspective]
          check(raw, 'This recording lacks that perspective')
          if (saved.formatVersion === undefined) {
            const { frame } = decode(step)
            return packBoard(perspective === 'omni' ? { ...frame.omni!, side: s } : seatView(frame, perspective))
          }
          // The compact frame already stores the board's structured
          // messages. Only the authorized seat's public fields are needed.
          const projected = playbackBoard(raw as View)
          if (perspective === 'omni') return { ...projected, side: s }
          const { actions, log, responses, ...board } = privateBoard({ ...projected, actions: [], log: [] }, perspective)
          return board
        }, reported === d.rev)
        if (bookmark && d === target) bookmark.step = writer.tape.steps.length - 1
      }
    }
    return writer.tape
  }
  // Callers authorize the perspective and choose a single branch before
  // reading frames. This expanded reader serves pre-v3 clients only.
  async function recording(m: Match, s: Side, perspective: Side | 'omni', path: Decision[]) {
    check(path[0]?.rev === 0 && path.at(-1)?.rev === m.head, 'This recording is incomplete.')
    const views: View[] = []
    const decisions: string[] = []
    const decisionMessages: Message[] = []
    const result: Tape = { formatVersion: replayFormatVersion, version: m.version, perspective, branch: m.branch, cardBacks: matchBacks(m), views, decisions, decisionMessages }
    function describe({ side, key, label }: Decision, record: Recording) {
      const previous = views.at(-1)
      if (!previous) return msg('Opening deal')
      const hidden = msg(side === 'corp' ? 'corp decision' : 'runner decision')
      const visible = (caption: Message) => joinMessages([msg(side), caption])
      // Only the acting seat may see its private menu. Never reconstruct
      // the opponent's input from a privileged frame for a limited tape.
      if (side !== perspective && perspective !== 'omni') return hidden
      const played = recordedDecision(record, side)
      if (played) return visible(played)
      // A retired recovery format must not make the recorded board
      // unreadable. Use the saved caption and never echo an opaque key.
      const move = recordedMove(key)
      if (!move) return label ? visible(replayCaption(label)) : hidden
      const { key: original, input } = move
      const action = previous.actions.find((a) => a.key === original)
      const saved = recordedCaption(label, move.labelMessage)
      // For a selection or trigger order the action key identifies only
      // the first option. The saved caption describes the complete move.
      const grouped = typeof input === 'object' && 'choice' in input && (input.picks || input.order)
      if (saved && (input?.trashInstalled || input?.trashIce || input?.breakPlan || input?.discards ||
          input?.passOnApproach || grouped || action?.subIndex !== undefined))
        return visible(saved)
      const caption = action ? decisionMessage(previous, action) : original === 'concede' ? msg('Concede') : saved
      return caption ? visible(caption) : hidden
    }
    // Limit the requested perspective only. Private menu size must not
    // affect the other player's export. Reserve room for the RPC envelope.
    const read = recordingReader(db, m.id)
    let bytes = 1024 + Buffer.byteLength(JSON.stringify(result))
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const tape = await read(batch.map((d) => d.rev))
      for (const d of batch) {
        const record = tape.get(d.rev)!
        const { frame } = record
        const board = perspective === 'omni' ? frame.omni : seatView(frame, perspective)
        check(board, 'This recording lacks that perspective')
        const v = withoutPreparation(board)
        if (perspective === 'omni') v.side = s
        const message = describe(d, record)
        const decision = english(message)
        bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + Buffer.byteLength(JSON.stringify(message)) + 3
        check(bytes <= maxReplayBytes, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
        views.push(v)
        decisions.push(decision)
        decisionMessages.push(message)
      }
    }
    return result
  }

  return { frames, timeline, matchLog, history, replay, recording, playback, playbackRecording }
}
