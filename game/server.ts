import type { IncomingMessage } from 'node:http'
import { createHash } from 'node:crypto'
import { WebSocket } from 'ws'
import pg from 'pg'
import { version } from './version.ts'
import { InvalidInstall } from './engine.ts'
import { InvalidDiscard } from './engine/turnDiscard.ts'
import { InvalidBreak } from './engine/breakers.ts'
import type { Side } from './types.ts'
import { formats, validate } from './catalog.ts'
import { sides, rival, levels, difficulty, campaignId } from './protocol.ts'
import { choose } from './ai.ts'
import { bots, canPair, library } from './lists.ts'
import { chapterCount, getChapter, openingDeals } from './story/index.ts'
import { training } from './story/lessons.ts'
import { findPuzzle } from './puzzles/index.ts'
import { puzzleDecks, puzzleSeed } from './puzzles/setup.ts'
import { openReplica, openStorage } from './server/storage.ts'
import { accounts } from './server/auth.ts'
import { publicOrigin } from './server/network.ts'
import { budget, listen, send } from './server/transport.ts'
import { limits } from './server/limits.ts'
import { matchStore } from './server/matchStore.ts'
import { clusterEvents } from './server/clusterEvents.ts'
import { archivedBundles } from './server/bundles.ts'
import {
  id, seat, seatView, roomInfo, lessonStep, snapshot, priorChoices, matchChoices,
  type Seat, type Room, type Match, type Head,
} from './server/model.ts'
import { check, cleanDeck, identifier, Invalid, plain, report, selectSide } from './server/validation.ts'

const port = Number(process.env.PORT || 4310)
const multiActive = process.env.GAME_MULTI_ACTIVE === '1'
if (process.env.GAME_WRITER_SOCKET) throw Error('Remove the legacy game socket and set GAME_MULTI_ACTIVE=1 for replicated play.')
let stopping = false
let stopRuntime: (() => Promise<void>) | undefined
process.on('SIGTERM', shutdown)
process.on('SIGINT', shutdown)
if (process.env.DB) throw Error('SQLite DB is no longer supported. Import the database and set DATABASE_URL.')
const db = multiActive ? await openReplica() : await openStorage()
db.on('error', () => {
  console.error('PostgreSQL game connection lost. Restart to resume from committed decisions.')
  process.exit(1)
})
const auth = await accounts(db, multiActive)
await db.query('DELETE FROM sessions WHERE expires <= now()')
const store = matchStore(db)
const quota = limits(db)
const owners = new Map<WebSocket, string>()
const timers = new Set<string>()

// An AI timer runs only where its human seat has a live socket. The match
// transaction rechecks the revision when two tabs reach different pods.
function online(o: string) {
  if (o === 'AI') return true
  for (const [ws, owner] of owners) if (owner === o && ws.readyState === WebSocket.OPEN) return true
  return false
}
async function publish(matchId: string) {
  await store.read(async () => {
    const m = await store.get('matches', matchId)
    const seats = new Map([...owners].flatMap(([ws, owner]) => {
      const s = seat(m, owner)
      return s ? [[ws, s] as const] : []
    }))
    const recipients = await auth.authorizedSockets([...seats.keys()], db)
    if (recipients.size) {
      const prev = await store.displayHead(m)
      for (const ws of recipients) send(ws, { snapshot: snapshot(m, seats.get(ws)!, prev, store.botErrors.get(m.id)) })
      if (!m.winner) schedule(m, prev)
    }
    if (m.winner) store.release(m.id)
  })
}
// Match snapshots update the two players' game lists. Only a newly
// connected client needs its full archive, even if many tables are open.
function seatOwners(rooms: Room[]) {
  return rooms.flatMap(room => Object.values(room.seats).map(s => s.owner))
}
let trackedRoomOwners: string[] = []
let trackedOnline = new Set<string>()
async function roomsChanged(initial?: WebSocket, starting?: string) {
  if (!owners.size) {
    trackedRoomOwners = []
    return
  }
  await store.read(async () => {
    const recipients = await auth.authorizedSockets([...owners.keys()], db)
    const connected = new Set([...recipients].map(ws => owners.get(ws)!))
    const owner = initial && recipients.has(initial) && owners.get(initial)
    const games = owner ? await store.lobbyGames(owner) : undefined
    const all = await store.listRooms([...connected], starting)
    trackedRoomOwners = [...new Set(seatOwners(all))]
    trackedOnline = await cluster.present(trackedRoomOwners, !!publicOrigin)
    const present = (owner: string) => trackedOnline.has(owner)
    for (const ws of recipients) {
      const o = owners.get(ws)
      if (!o) continue
      const rooms = all.filter((r) => seat(r, o) || (!r.private && !r.match)).map((r) => roomInfo(r, o, present))
      send(ws, ws === initial ? { lobby: { games, rooms } } : { rooms })
    }
  })
}
let tail = Promise.resolve()
function enqueue(fn: () => Promise<void>) {
  if (!stopping) tail = tail.then(fn).catch(report)
}
function schedule(m: Match, prev: Head) {
  if (m.room || m.winner || timers.has(m.id) || store.botErrors.has(m.id)) return
  const s = seat(m, 'AI')!
  const view = prev.frame[s]
  if (!online(m.seats[rival(s)].owner) || view.decision !== s) return
  // Base delays on public steps, never on the private menu or chosen play.
  const pace =
    view.phase === 'action' || view.phase === 'mulligan'
      ? 590
      : view.phase === 'approach-ice' || view.phase === 'encounter-ice' || view.phase === 'access'
      ? 425
      : 230
  timers.add(m.id)
  setTimeout(
    () =>
      enqueue(async () => {
        timers.delete(m.id)
        let moved: Match | undefined
        try {
          moved = await store.write(async () => {
            const cur = await store.get('matches', m.id)
            if (!online(cur.seats[rival(s)].owner) || cur.winner) return
            const state = await store.head(cur)
            if (cur.revision !== m.revision || cur.branch !== m.branch) {
              schedule(cur, state)
              return
            }
            if (state.frame[s].decision !== s) return
            await quota.write()
            quota.revision(cur.revision)
            const v = { ...seatView(state.frame, s), decklist: cur.seats[s].deck?.cards }
            await store.move(cur, s, lessonStep(cur, v)?.key ?? choose(v, levels[cur.level!], cur.memory))
            await cluster.changed(db, cur)
            return cur
          })
        } catch (e) {
          report(e)
          store.botErrors.set(m.id, e instanceof Invalid ? e.message : 'Opponent paused. Retry the decision.')
          await publish(m.id)
          return
        }
        if (moved) await publish(moved.id)
      }),
    Number(process.env.AI_DELAY ?? pace),
  )
}
type Reply = { value?: unknown; rooms?: boolean; match?: Match }
async function handle(o: string, p: any, user?: string | null): Promise<Reply> {
  check(p.name === undefined || plain(p.name, 24))
  const who: Seat = {
    owner: o,
    account: !!user,
    name: user || p.name?.trim() || 'Guest',
    ready: false,
  }
  if (p.op === 'solo') {
    // Puzzle decks describe a position and need not be legal constructed
    // lists. Only server-owned cards and settings may enter this branch.
    if (p.puzzle !== undefined) {
      const puzzle = identifier(p.puzzle) && findPuzzle(p.puzzle)
      check(puzzle, 'Unknown puzzle')
      const existing = await store.puzzleAttempt(o, puzzle.id)
      if (existing) return { value: existing }
      await quota.start(o)
      const decks = puzzleDecks(puzzle)
      who.deck = decks[puzzle.side]
      const bot = { owner: 'AI', ready: true, name: difficulty[2], deck: decks[rival(puzzle.side)] }
      const match = await store.create(
        puzzle.side === 'corp' ? { corp: who, runner: bot } : { corp: bot, runner: who },
        puzzle.title,
        { puzzle: puzzle.id, seed: puzzleSeed(puzzle), level: 2 },
      )
      return { match, value: match.id }
    }
    check(Number.isInteger(p.level) && p.level >= 0 && p.level <= 2)
    let s = selectSide(p.side),
      level = p.level,
      d = p.deck,
      enemy = typeof p.enemy === 'string' ? bots[p.enemy] : p.enemy,
      title = 'Practice • ' + difficulty[level]
    const opts: Partial<Match> = {}
    if (p.chapter) {
      check(Number.isInteger(p.chapter) && p.chapter >= 1 && p.chapter <= chapterCount)
      opts.storyFlags = priorChoices(p.chapter, p.flags)
      const c = getChapter(p.chapter, opts.storyFlags)
      opts.chapter = p.chapter
      opts.campaign = campaignId
      opts.mission = c.mission
      opts.fullGame = c.fullGame
      check(p.runId === undefined || identifier(p.runId))
      opts.runId = p.runId
      if (openingDeals[p.chapter]) opts.seed = openingDeals[p.chapter]
      s = c.side
      d = d || library[c.deck]
      enemy = library[c.enemyDeck]
      title = c.title
      if (p.guided === true && training[p.chapter]) {
        opts.lesson = training[p.chapter]
        d = library[c.deck]
      }
    } else if (p.runId === 'lessons') {
      opts.runId = 'lessons'
      opts.lesson = s === 'corp' ? 'corpGame' : 'runnerGame'
      d = library['starter-' + s]
      enemy = library['starter-' + rival(s)]
      title = s === 'corp' ? 'First Corp game' : 'First Runner game'
    }
    check(enemy?.side === rival(s), 'Choose an opponent deck for the other side')
    who.deck = cleanDeck(d, s, d?.format)
    const botDeck = cleanDeck(enemy, rival(s), enemy.format)
    check(canPair(who.deck, botDeck), 'Pick matching introductory or constructed decks')
    const bot: Seat = { owner: 'AI', ready: true, name: difficulty[level], deck: botDeck }
    await quota.start(o)
    const match = await store.create(
      s === 'corp' ? { corp: who, runner: bot } : { corp: bot, runner: who },
      title,
      { ...opts, level },
    )
    return { match, value: match.id }
  }
  if (p.op === 'room') {
    check(typeof p.format === 'string' && Object.hasOwn(formats, p.format))
    check(p.title === undefined || plain(p.title, 64))
    check(p.private === undefined || typeof p.private === 'boolean')
    await quota.table([o])
    const r: Room = {
      id: id(),
      seats: { [selectSide(p.side)]: who },
      title: p.title?.trim() || who.name + '’s table',
      format: p.format,
      private: p.private ?? true,
    }
    await store.saveRoom(r)
    return { value: r.id, rooms: true }
  }
  if (['inspect', 'join', 'leave', 'deck', 'ready', 'switch'].includes(p.op)) {
    check(identifier(p.room))
    const r = await store.get('rooms', p.room),
      s = seat(r, o)
    check(!r.match || s, 'Table unavailable')
    if (p.op === 'inspect') {
      const present = await cluster.present(seatOwners([r]), !!publicOrigin)
      return { value: roomInfo(r, o, owner => present.has(owner)) }
    }
    check(!r.match, 'This table is already in play')
    let match: Match | undefined
    if (p.op === 'join') {
      const free = selectSide(p.side)
      check(!s && !r.seats[free], 'Seat is occupied')
      await quota.table([o], true)
      r.seats[free] = who
    } else {
      check(s)
      const us = r.seats[s]!
      if (p.op === 'deck') {
        us.deck = cleanDeck(p.deck, s, r.format)
        us.ready = false
      }
      if (p.op === 'leave' || p.op === 'switch') {
        if (p.op === 'switch') {
          check(!r.seats[rival(s)])
          r.seats[rival(s)] = { ...who, name: user || us.name }
        }
        delete r.seats[s]
        if (r.seats[rival(s)]) r.seats[rival(s)]!.ready = false
      }
      if (p.op === 'ready') {
        check(us.deck, 'Choose a legal deck first')
        check(typeof p.ready === 'boolean')
        // A waiting table (or a rematch) can outlive a ban-list update.
        if (p.ready) cleanDeck(us.deck, s, r.format)
        us.ready = p.ready
        const opponent = r.seats[rival(s)]
        if (us.ready && opponent?.ready) {
          // Do not expose the opposing deck or banned card in the reply.
          check(
            opponent.deck?.format === r.format && !validate(opponent.deck).length,
            'Your opponent needs to choose a legal deck again.',
          )
          await quota.start(us.owner, opponent.owner)
          match = await store.create(r.seats as Record<Side, Seat>, r.title, { room: r.id })
          r.match = match.id
        }
      }
    }
    if (!Object.keys(r.seats).length) await store.deleteRoom(r.id)
    else await store.saveRoom(r)
    return { rooms: true, match, value: r.id }
  }

  check(identifier(p.match))
  const m = await store.get('matches', p.match),
    s = seat(m, o)
  check(s, 'Table unavailable')
  if (p.op === 'log') {
    check(p.branch === m.branch, 'The match was rewound. Reopen the log.')
    check(Number.isSafeInteger(p.revision) && p.revision >= 0 && p.revision <= m.revision)
    return { value: await store.matchLog(m, s, p.revision) }
  }
  if (p.op === 'watch') {
    store.botErrors.delete(m.id)
    const prev = await store.displayHead(m)
    schedule(m, prev)
    return { value: snapshot(m, s, prev, store.botErrors.get(m.id)) }
  }
  if (p.op === 'chat') {
    check(m.room && !m.winner, 'Table chat is available during multiplayer games')
    check(typeof p.text === 'string')
    const text = p.text.trim()
    check(
      text.length && plain(text, 500, true),
      'Enter a message of 1 to 500 characters',
    )
    const chat = (m.chat ??= [])
    const n = 1 + (chat.at(-1)?.n ?? 0)
    chat.push({ side: s, text, n })
    if (chat.length > 64) chat.shift()
    await store.save(m)
    return { match: m, value: n }
  }
  if (p.op === 'history') return { value: await store.history(m, s) }
  if (p.op === 'move' || p.op === 'rewind' || p.op === 'answer') {
    const retry = m.puzzle && (p.op === 'rewind' || (p.op === 'move' && p.key === 'undo'))
    check(
      (!m.winner || retry) && p.revision === m.revision && p.branch === m.branch,
      'The board changed. Select the action again.',
    )
    if (m.winner) await quota.reopen(o)
    if (p.op === 'rewind' || (p.op === 'move' && p.key !== 'concede')) quota.revision(m.revision)
    if (p.op === 'move') {
      check(plain(p.key, 128))
      // Don't interpret a selection from an open tab on the old build as
      // an install with no selection.
      check(p.trashIce === undefined, 'Refresh the game to use the updated install controls.')
      if (p.trashInstalled !== undefined) {
        check(
          s === 'corp' && p.key !== 'undo' && p.key !== 'free-play' &&
            Array.isArray(p.trashInstalled) && p.trashInstalled.every((uid: unknown) => typeof uid === 'string'),
          'Invalid selection of installed cards',
        )
      }
      // A peer still running the previous release must reject this request
      // instead of playing an ordinary boost with the plan silently ignored.
      const selective = p.key.startsWith('break/')
      const discard = p.key.startsWith('discard/')
      const key = selective ? p.key.slice(6) : discard ? p.key.slice(8) : p.key
      if (discard || p.discards !== undefined) {
        check(
          discard && /^\d+\.\d+$/.test(key) && p.trashInstalled === undefined &&
            Array.isArray(p.discards) && p.discards.every(identifier),
          'Invalid discard selection',
        )
      }
      if (selective || p.breakPlan !== undefined) {
        check(
          selective && s === 'runner' && key !== 'undo' && key !== 'free-play' &&
            identifier(p.breakPlan?.ice) && Array.isArray(p.breakPlan.subs) &&
            p.breakPlan.subs.every(Number.isSafeInteger),
          'Invalid selection of subroutines',
        )
      }
      if (p.key === 'free-play' && m.lesson && !m.room) {
        m.unguided = true
        await store.save(m)
      } else await store.move(m, s, key, {
        trashInstalled: p.trashInstalled, breakPlan: p.breakPlan, discards: p.discards,
      })
    }
    if (p.op === 'rewind') await store.requestRewind(m, s, p.to)
    if (p.op === 'answer') await store.answerRewind(m, s, p.proposal, p.agree)
    return { match: m, value: m.revision }
  }
  if (p.op === 'replay') return { value: await store.replay(m, s, p.perspective) }
  check(m.winner, 'Complete the match first')
  if (p.op === 'share') {
    if (!m.shares.includes(s)) m.shares.push(s)
    await store.save(m)
    return { match: m }
  }
  if (p.op === 'rematch') {
    check(!m.puzzle, 'Restart this puzzle on its current board.')
    if (!m.room) {
      // Replays keep the original lists. A retry of an old six-point chapter
      // needs the current lists to match its guided opening and win condition.
      const seats = { ...m.seats }
      const c = m.campaign === campaignId && m.chapter ? getChapter(m.chapter, matchChoices(m)) : undefined
      if (c && seats.corp.deck?.format === 'starter') {
        for (const side of sides)
          seats[side] = { ...seats[side], deck: library[side === c.side ? c.deck : c.enemyDeck] }
      }
      for (const side of sides) {
        const deck = seats[side].deck!
        cleanDeck(deck, side, deck.format)
      }
      await quota.start(o)
      const match = await store.create(seats, m.title, {
        level: m.level,
        chapter: m.chapter,
        campaign: m.campaign,
        runId: m.runId === 'lessons' ? 'lessons' : m.chapter ? 'practice' : undefined,
        storyFlags: matchChoices(m),
        mission: m.mission,
        fullGame: c?.fullGame ?? m.fullGame,
        lesson: m.lesson,
        ...(m.mission && m.chapter && openingDeals[m.chapter] ? { seed: openingDeals[m.chapter] } : {}),
      })
      return { match, value: match.id }
    }
    const room = await store.get('rooms', m.room)
    check(room.match === m.id, 'Return to the lobby for the current match')
    if (!m.votes.includes(s)) m.votes.push(s)
    if (m.votes.length === 2) {
      await quota.table([m.seats.corp.owner, m.seats.runner.owner])
      delete room.match
      for (const seat of Object.values(room.seats)) seat.ready = false
      await store.saveRoom(room)
    }
    await store.save(m)
    return { match: m, rooms: true }
  }
  throw new Invalid('Unknown request')
}
// Restrict dispatch before it touches PostgreSQL. Expensive actions share
// a per-owner budget across sockets. Invalid input never goes in logs.
const reads = new Set(['watch', 'replay', 'inspect', 'history', 'log'])
const writes = new Set(['room', 'solo', 'join', 'leave', 'deck', 'ready', 'switch', 'chat', 'move',
  'rewind', 'answer', 'share', 'rematch'])
const requests = budget(120, 10)
const refreshes = budget(12, 1)
const costly = new Set(['solo', 'rematch', 'replay', 'rewind', 'history'])
const lobbyChanges = new Set(['room', 'join', 'deck', 'ready', 'switch', 'leave', 'rematch'])

async function message(ws: WebSocket, req: IncomingMessage, raw: string) {
  let requestId: string | undefined
  try {
    const p = JSON.parse(raw)
    check(p && typeof p === 'object' && !Array.isArray(p))
    if (!owners.has(ws)) {
      check(p.op === 'hello' && p.protocol === 1)
      const player = await auth.hello(ws, req, p)
      if (!player || ws.readyState !== WebSocket.OPEN) return
      if ((publicOrigin && !refreshes(player.owner)) || !await cluster.join(ws, player.owner, !!publicOrigin)) {
        ws.close(1013, 'Too many connections')
        return
      }
      if (ws.readyState !== WebSocket.OPEN) {
        await cluster.leave(ws)
        return
      }
      owners.set(ws, player.owner)
      send(ws, { hello: version })
      await roomsChanged(ws)
      return
    }
    const o = owners.get(ws)!
    check(identifier(p.id))
    requestId = p.id
    check(reads.has(p.op) || writes.has(p.op), 'Unknown request')
    check(!publicOrigin || requests(o, costly.has(p.op) ? 20 : 1), 'Too many requests. Please wait.')
    if (reads.has(p.op)) {
      const reply = await store.read(async () => {
        if ((await auth.authorizedSockets([ws], db)).has(ws)) return handle(o, p, auth.user(ws))
      })
      if (reply) send(ws, { id: p.id, value: reply.value ?? null })
      return
    }
    // A reconnect can repeat the same wire request on a different worker
    // before the first transaction commits. Wait for its receipt under lock.
    const hash = createHash('sha256').update(raw).digest('hex')
    const result = await store.write(async () => {
      if (!await auth.authorize(ws, db)) return
      await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':receipt:' || $1), hashtext($2))", [o, p.id])
      const { rows } = await db.query('SELECT hash,result FROM receipts WHERE owner=$1 AND id=$2', [o, p.id])
      if (rows[0]) {
        check(rows[0].hash === hash, 'Request ID already used')
        return { response: JSON.parse(rows[0].result) }
      }
      check(ws.readyState === WebSocket.OPEN, 'Seat disconnected')
      check(!publicOrigin || !lobbyChanges.has(p.op) || refreshes(o), 'Too many table changes. Please wait.')
      await quota.write()
      const reply = await handle(o, p, auth.user(ws))
      const response = { id: p.id, value: reply.value ?? null }
      await db.query('INSERT INTO receipts VALUES ($1,$2,$3,$4)', [o, p.id, hash, JSON.stringify(response)])
      await cluster.changed(db, reply.match, reply.rooms)
      return { reply, response }
    }, ws)
    if (!result) return
    const { reply, response } = result
    if (reply?.rooms) await roomsChanged(undefined, reply.match?.room)
    if (reply?.match) await publish(reply.match.id)
    send(ws, response)
  } catch (e) {
    if (!requestId) {
      ws.close(1008, 'Invalid request')
      return
    }
    const invalid = e instanceof Invalid || e instanceof InvalidInstall || e instanceof InvalidBreak || e instanceof InvalidDiscard
    if (!invalid) report(e)
    send(ws, {
      id: requestId,
      error: invalid ? e.message : 'Could not apply this decision. Reopen the saved board.',
    })
  }
}

const cluster = await clusterEvents(db, change => {
  if (!owners.size) return
  const match = change.seats?.some(owner => owner !== 'AI' && online(owner)) && change.match
  if (!change.rooms && !match) return
  enqueue(async () => {
    if (change.rooms) await roomsChanged(undefined, change.starting)
    if (match) await publish(match)
  })
})
// PostgreSQL releases the presence locks of a crashed pod, even though the
// pod cannot send its departure notice. Refresh only rooms whose seats changed.
const presenceCheck = setInterval(() => {
  if (owners.size && trackedRoomOwners.length) enqueue(async () => {
    const current = await cluster.present(trackedRoomOwners, !!publicOrigin)
    if (trackedRoomOwners.some(owner => current.has(owner) !== trackedOnline.has(owner))) await roomsChanged()
  })
}, 10000).unref()
// A browser request for another release must never join an open game transaction.
const assetPool = multiActive ? new pg.Pool({ connectionString: process.env.DATABASE_URL,
  max: 2, connectionTimeoutMillis: 3000 }) : undefined
assetPool?.on('error', () => console.error('PostgreSQL browser asset connection lost.'))
const stopListening = await listen(port, {
  findBundle: assetPool && archivedBundles(assetPool),
  http: auth.http, enqueue, message,
  authenticated: ws => owners.has(ws),
  close(ws) {
    if (!owners.delete(ws)) return
    enqueue(async () => {
      await cluster.leave(ws)
      await roomsChanged()
    })
  },
})

stopRuntime = async () => {
  clearInterval(presenceCheck)
  await stopListening(tail)
  await assetPool?.end()
  await cluster.close()
  await auth.close()
  await db.end()
}

async function shutdown() {
  if (stopping) return
  stopping = true
  if (!stopRuntime) process.exit(0)
  // A stalled client cannot hold a rollout open. PostgreSQL rolls back any
  // unfinished transaction if the process hits this deadline.
  setTimeout(() => process.exit(1), 5000).unref()
  try {
    await stopRuntime()
    process.exit(0)
  } catch (error) {
    report(error)
    process.exit(1)
  }
}
