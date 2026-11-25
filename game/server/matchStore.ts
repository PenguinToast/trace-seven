import type { Client } from 'pg'
import { WebSocket } from 'ws'
import type { Match as Game } from '../engine.ts'
import { cards } from '../catalog.ts'
import { breakCost } from '../engine/breakPlan.ts'
import { parseStop } from '../engine/timing.ts'
import { newEvents } from '../logEvents.ts'
import { sides, type Brief, type HistoryPoint } from '../protocol.ts'
import { lessons } from '../story/lessons.ts'
import type { MovePlan, Side, Frame, View } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import {
  id, seat, brief, lessonStep, scopedPoint, seatView, sharedReplay,
  type Match, type Room, type Seat, type Head,
} from './model.ts'
import { deal, decode, encode, moveFrom, restoreGame, type Move, type Step } from './recording.ts'
import { check, Invalid } from './validation.ts'

type Decision = Omit<Step, 'frame'> & { turn: number; phase: string; label: string | null }
type EventLog = {
  branch: number
  head: number
  last?: Pick<View, 'log' | 'logCount'>
  entries: string[]
  firstEvent: Map<number, string>
}

function actionLabel(v: View, key: string, { trashInstalled, breakPlan, discards }: MovePlan = {}) {
  const a = v.actions.find((a) => a.key === key)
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
    const cost = a.breakQuote.otherCost ?? (clicks ? clicks + (clicks === 1 ? ' click' : ' clicks') : credits + ' cr')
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
  if (a) return v.prompt ? v.prompt + ' · ' + a.label : a.label
  if (key === 'windows') return 'Change priority stops'
  if (key === 'funding') return 'Change credit sources'
  if (key === 'hold') return 'Change next priority stop'
  if (parseStop(key)) return 'Change window preference'
  return 'Decision'
}
// Each history row describes the decision we would undo. The target is
// its parent, never its own revision. Older saves have no decision index.
function historyPoint(d: Decision, before?: Frame): HistoryPoint {
  const { parent: rev, side, turn, phase, label } = d
  if (label !== null) return { rev, side, turn, phase, label }
  const v = seatView(before!, side)
  return { rev, side, turn: v.turn, phase: v.phase, label: actionLabel(v, moveFrom(d.key).key) }
}

// Each process serializes work on its own connection. Row locks serialize
// other processes only when they operate on the same match or waiting room.
export function matchStore(db: Client, rulesRelease = releaseNumber) {
  const live = new Map<string, { head: number; branch: number; game: Game }>()
  const botErrors = new Map<string, string>()
  let writing = false

  type Tables = { matches: Match; rooms: Room }
  async function get<T extends keyof Tables>(table: T, key: string): Promise<Tables[T]> {
    check(typeof key === 'string')
    const { rows } = await db.query('SELECT data FROM ' + table + ' WHERE id=$1' + (writing ? ' FOR UPDATE' : ''), [key])
    check(rows[0], 'Table unavailable')
    return JSON.parse(rows[0].data)
  }
  async function lobbyGames(owner: string): Promise<Brief[]> {
    const games: Brief[] = []
    const { rows } = await db.query('SELECT data FROM matches WHERE c=$1 OR r=$1', [owner])
    for (const row of rows) {
      const m: Match = JSON.parse(row.data)
      const s = seat(m, owner)
      if (s) games.push(brief(m, s))
    }
    return games.sort((a, b) => b.at - a.at)
  }
  // Two tabs on different replicas may open the same position concurrently.
  // Keep the lookup and creation serialized until the transaction commits.
  async function puzzleAttempt(owner: string, puzzle: string) {
    await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle:' || $1), hashtext($2))", [owner, puzzle])
    const { rows } = await db.query<{ id: string }>(
      "SELECT id FROM matches WHERE (c=$1 OR r=$1) AND data::json->>'puzzle'=$2 LIMIT 1",
      [owner, puzzle],
    )
    return rows[0]?.id
  }
  // Filter before returning private records to the lobby builder. The
  // broadcaster narrows the result again to the recipient of each message.
  async function listRooms(owners: string[], starting?: string): Promise<Room[]> {
    const { rows } = await db.query(
      `SELECT data FROM rooms
       WHERE (data::json->>'match' IS NULL OR id=$2)
         AND ((data::json->>'private' = 'false' AND data::json->>'match' IS NULL)
           OR data::json#>>'{seats,corp,owner}' = ANY($1::text[])
           OR data::json#>>'{seats,runner,owner}' = ANY($1::text[]))`,
      [owners, starting ?? null],
    )
    return rows.map((row) => JSON.parse(row.data))
  }
  async function deleteRoom(key: string) {
    await db.query('DELETE FROM rooms WHERE id=$1', [key])
  }
  async function save(m: Match) {
    await db.query(
      'INSERT INTO matches VALUES ($1,$2,$3,$4) ON CONFLICT (id) DO UPDATE SET data=excluded.data',
      [m.id, m.seats.corp.owner, m.seats.runner.owner, JSON.stringify(m)],
    )
  }
  async function saveRoom(r: Room) {
    await db.query('INSERT INTO rooms VALUES ($1,$2) ON CONFLICT (id) DO UPDATE SET data=excluded.data', [
      r.id,
      JSON.stringify(r),
    ])
  }
  // A Match object belongs to one queued request. Reuse its frame for
  // validation, broadcasts to both seats and the AI, without another read.
  const heads = new WeakMap<Match, Head>()
  async function add(m: Match, game: Game, side?: Side, move?: Move) {
    const f = game.frame()
    const parent = m.head
    m.head = m.revision
    m.winner = f.corp.winner
    m.reason = f.corp.reason
    if (m.puzzle && m.winner && m.seats[m.winner].owner !== 'AI') m.solved = true
    await db.query('INSERT INTO steps VALUES ($1,$2,$3,$4,$5,$6)', [
      m.id,
      m.head,
      parent,
      side || null,
      move ? JSON.stringify(move) : null,
      encode(f, game.menu()),
    ])
    heads.set(m, { rev: m.head, parent, side, frame: f })
    await save(m)
    cache(m, game)
  }
  async function head(m: Match) {
    const cached = heads.get(m)
    if (cached?.rev === m.head) return cached
    const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [m.id, m.head])
    const { rev, parent, side } = rows[0]
    const current = { rev, parent, side, frame: decode(rows[0]).frame }
    heads.set(m, current)
    return current
  }
  // A resumed or rewound game can point to a frame written before new
  // action hints existed. Rebuild the live view with the verified menu
  // order. Leave the recording and the stored version untouched.
  async function displayHead(m: Match) {
    const prev = await head(m)
    if (m.winner || (m.version === version && m.head === m.revision)) return prev
    try {
      const game = await restore({ ...m })
      return { ...prev, frame: game.frame() }
    } catch (error) {
      // A divergent match is still inspectable and can be rewound.
      if (error instanceof Invalid) return prev
      throw error
    }
  }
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
    let n = m.head
    return all
      .filter((s) => {
        if (s.rev !== n) return false
        n = s.parent
        return true
      })
      .reverse()
  }
  // Read only the requested seat's events along the live branch. The view may
  // be a few revisions behind the server while the AI is taking a turn.
  const logs = new Map<string, EventLog>()
  async function eventLog(m: Match, side: Side, revision: number, path?: Decision[]) {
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
          const { log, logCount } = seatView(decode(rows.get(rev)!).frame, side)
          const current = { log, logCount }
          const added = newEvents(cached.last, current)
          for (const entry of added) cached.entries.push(entry)
          // Don't attribute the next turn's mandatory draw to the preceding decision.
          if (added.length && !/^Turn \d+ · /i.test(added[0])) cached.firstEvent.set(rev, added[0])
          cached.last = current
          cached.head = rev
        }
      }
    }
    logs.set(key, cached)
    if (logs.size > 64) logs.delete(logs.keys().next().value!)
    return cached
  }
  async function matchLog(m: Match, side: Side, revision: number) {
    return (await eventLog(m, side, revision)).entries
  }

  function release(key: string) {
    live.delete(key)
  }
  // A write can create, advance or rebuild one live engine. Discard it on
  // rollback so the next decision resumes from the committed head.
  let changedEngine: string | undefined
  function cache(m: Match, game: Game) {
    if (writing) changedEngine = m.id
    live.delete(m.id)
    live.set(m.id, { head: m.head, branch: m.branch, game })
    if (live.size > 64) release(live.keys().next().value!)
  }
  async function write<T>(apply: () => Promise<T>, ws?: WebSocket): Promise<T> {
    await db.query('BEGIN')
    writing = true
    try {
      const result = await apply()
      // Logout or a claimed guest seat can invalidate a socket during a query.
      check(!ws || ws.readyState === WebSocket.OPEN, 'Seat disconnected')
      await db.query('COMMIT')
      return result
    } catch (error) {
      await db.query('ROLLBACK')
      if (changedEngine) release(changedEngine)
      throw error
    } finally {
      writing = false
      changedEngine = undefined
    }
  }
  async function read<T>(apply: () => Promise<T>): Promise<T> {
    // A replay or log can need several queries while another node advances
    // the board. Read the match and all of its frames at one database snapshot.
    await db.query('BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY')
    try {
      const result = await apply()
      await db.query('COMMIT')
      return result
    } catch (error) {
      await db.query('ROLLBACK')
      throw error
    }
  }
  async function resumeCached(m: Match) {
    const cached = live.get(m.id)
    if (!cached || cached.branch !== m.branch || cached.head > m.head || m.version !== version) return
    if (cached.head === m.head) return cached.game
    // Opposing WebSockets often land on different replicas. Fetch only the
    // intervening moves and confirm this exact cached board is an ancestor.
    const { rows } = await db.query<Omit<Step, 'frame'>>(
      'SELECT rev,parent,side,key FROM steps WHERE id=$1 AND rev BETWEEN $2 AND $3 ORDER BY rev',
      [m.id, cached.head, m.head],
    )
    if (rows[0]?.rev !== cached.head || rows.at(-1)?.rev !== m.head ||
        rows.slice(1).some((row, i) => row.parent !== rows[i].rev || !row.key?.startsWith('{'))) return
    // A failed attempt can leave the coroutine partially advanced. Evict
    // it first and replay from the opening if the saved head disagrees.
    release(m.id)
    try {
      return await restoreGame(m, rows, revisions => frames(m, revisions), cached.game)
    } catch (error) {
      if (!(error instanceof Invalid)) throw error
    }
  }
  async function restore(m: Match) {
    // Fingerprints have no ordering. During a rolling deployment an older
    // pod may reproduce the entire history but apply a different next rule.
    check(m.version === version || (m.rulesRelease ?? 0) <= rulesRelease,
      'This match uses a newer game release. Reconnect after the rollout to continue.')
    const game = await resumeCached(m) ?? await restoreGame(m, await timeline(m), revisions => frames(m, revisions))
    // Persist only when the move or accepted rewind commits.
    m.version = version
    m.rulesRelease = Math.max(m.rulesRelease ?? 0, rulesRelease)
    cache(m, game)
    return game
  }

  async function create(
    seats: Record<Side, Seat>,
    title: string,
    extras: Partial<
      Pick<
        Match,
        'room' | 'level' | 'chapter' | 'campaign' | 'runId' | 'storyFlags' | 'mission' | 'fullGame' | 'seed' | 'lesson' | 'puzzle'
      >
    >,
  ) {
    const m: Match = {
      id: id(),
      title,
      at: Date.now(),
      head: -1,
      revision: 0,
      branch: 0,
      shares: [],
      votes: [],
      version,
      rulesRelease,
      seats,
      memory: {},
      seed: id(),
      ...extras,
    }
    if (m.lesson) m.seed = lessons[m.lesson].seed
    const game = deal(m)
    await add(m, game)
    return m
  }
  async function rewind(m: Match, to: number) {
    m.head = to
    if (m.lesson) m.lessonPos = (await timeline(m)).length - 1
    m.revision++
    m.branch++
    delete m.rewind
    if (!m.room) {
      const { rows } = await db.query('SELECT memory FROM decisions WHERE id=$1 AND rev=$2', [m.id, to])
      // Initial deals and pre-index saves lack observations. Forget them
      // instead of carrying information from the abandoned line forward.
      m.memory = rows[0]?.memory ? JSON.parse(rows[0].memory) : {}
    }
    // Rebuild and verify the engine state before committing the pointer.
    // Old steps remain on disk, unreachable via history and replays.
    release(m.id)
    const game = await restore(m)
    // A puzzle can reopen a finished board. Its solve record survives.
    m.winner = game.winner
    m.reason = game.reason
    botErrors.delete(m.id)
    await save(m)
  }
  async function move(m: Match, s: Side, key: string, plan: MovePlan = {}) {
    check(!m.rewind, 'Resolve the pending rewind first')
    if (key === 'undo') {
      if (m.puzzle) {
        const last = (await timeline(m)).findLast((step) => step.side === s)
        check(last, 'No puzzle decision to take back')
        return rewind(m, last.parent)
      }
      const prev = await head(m)
      check(prev.side === s && prev.frame.reversible, 'Undo locked')
      await rewind(m, prev.parent)
    } else {
      const v = (await head(m)).frame[s]
      check(
        key === 'concede' ||
          key === 'hold' ||
          key === 'funding' ||
          key === 'windows' ||
          (v.stops && typeof key === 'string' && parseStop(key)) ||
          v.actions.some((a) => a.key === key),
        'That action is unavailable',
      )
      const game = await restore(m)
      if (m.lesson && !m.unguided && (m.lessonPos ?? 0) < lessons[m.lesson].steps.length) {
        if (key !== lessonStep(m, v)?.key) m.unguided = true
        else m.lessonPos = (m.lessonPos ?? 0) + 1
      }
      const before = plan.breakPlan || plan.discards || (plan.trashInstalled && !v.actions.some((a) => a.key === key && a.serverInstall))
        ? game.project(s, false)
        : v
      const input = game.record(s, key, plan)
      m.revision++
      await db.query('INSERT INTO decisions VALUES ($1,$2,$3,$4,$5,$6)', [
        m.id,
        m.revision,
        v.turn,
        v.phase,
        actionLabel(before, key, plan),
        m.room ? null : JSON.stringify(m.memory),
      ])
      await add(m, game, s, { key, input })
    }
  }

  async function history(m: Match, s: Side) {
    check(!m.winner || m.puzzle, 'The match is over')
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
        history.push(point)
      }
    }
    return { history }
  }
  async function requestRewind(m: Match, s: Side, to: number) {
    check(!m.rewind, 'Resolve the pending rewind first')
    check(Number.isSafeInteger(to) && to >= 0)
    const path = await timeline(m)
    const target = path.find((d) => d.parent === to)
    check(target, 'Choose an earlier decision on this timeline')
    if (m.room) {
      const frame = decode((await frames(m, [to])).get(to)!).frame
      const before = frame.corp
      const back = path.length - path.indexOf(target)
      const server = before.servers.find((site) => site.id === before.run?.server)
      const context =
        back +
        (back === 1 ? ' decision back' : ' decisions back') +
        (server ? ' · Run on ' + server.label : '') +
        ' · Corp ' +
        before.corp.credits +
        '₡ · Runner ' +
        before.runner.credits +
        '₡'
      m.rewind = { by: s, to, proposal: id(), point: historyPoint(target, frame), context }
      m.revision++
      await save(m)
    } else await rewind(m, to)
  }
  async function answerRewind(m: Match, s: Side, proposal: string, agree: boolean) {
    check(m.rewind && m.rewind.proposal === proposal, 'That request is no longer pending')
    check(typeof agree === 'boolean')
    if (agree) {
      check(m.rewind.by !== s, 'Only the other player can approve a rewind')
      await rewind(m, m.rewind.to)
    } else {
      delete m.rewind
      m.revision++
      await save(m)
    }
  }
  async function replay(m: Match, s: Side, perspective: Side | 'omni') {
    check(m.winner, 'Complete the match first')
    check(
      perspective === s || (sharedReplay(m) && ['omni', ...sides].includes(perspective)),
      'Both seats must share first',
    )
    const path = await timeline(m)
    const views: View[] = []
    const decisions: string[] = []
    const result = { version: m.version, perspective, branch: m.branch, views, decisions }
    function describe({ side, key, label }: Decision) {
      const previous = views.at(-1)
      if (!previous) return 'Opening deal'
      // Only the acting seat may see its private menu. Never reconstruct
      // the opponent's input from a privileged frame for a limited tape.
      if (side !== perspective && perspective !== 'omni') return side + ' decision'
      const { key: original, input } = moveFrom(key)
      const action = previous.actions.find((a) => a.key === original)
      if (label && (input?.trashInstalled || input?.trashIce || input?.breakPlan || input?.discards || action?.subIndex !== undefined))
        return side + ' · ' + label
      return side + ' · ' + (action?.label ?? original)
    }
    // Limit the requested perspective only. Private menu size must not
    // affect the other player's export. Reserve room for the RPC envelope.
    let bytes = 1024 + Buffer.byteLength(JSON.stringify(result))
    for (let i = 0; i < path.length; i += 64) {
      const batch = path.slice(i, i + 64)
      const tape = await frames(m, batch.map((d) => d.rev))
      for (const d of batch) {
        const { frame } = decode(tape.get(d.rev)!)
        const v = perspective === 'omni' ? frame.omni : seatView(frame, perspective)
        check(v, 'This recording lacks that perspective')
        if (perspective === 'omni') v.side = s
        const decision = describe(d)
        bytes += Buffer.byteLength(JSON.stringify(v)) + Buffer.byteLength(JSON.stringify(decision)) + 2
        check(bytes <= 32 * 1024 * 1024, 'Replay exceeds 32 MiB. Open the final board or match log instead.')
        views.push(v)
        decisions.push(decision)
      }
    }
    return result
  }

  return {
    get, save, saveRoom, deleteRoom, lobbyGames, puzzleAttempt, listRooms,
    head, displayHead, read, write, create, move, release,
    matchLog, history, replay, requestRewind, answerRewind, botErrors,
  }
}
