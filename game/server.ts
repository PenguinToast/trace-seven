import type { IncomingMessage } from 'node:http'
import { createHash } from 'node:crypto'
import { setTimeout as delay } from 'node:timers/promises'
import { WebSocket } from 'ws'
import { version } from './version.ts'
import { InvalidInstall } from './engine.ts'
import type { Side } from './types.ts'
import { formats } from './catalog.ts'
import { sides, rival, levels, difficulty, campaignId } from './protocol.ts'
import { choose } from './ai.ts'
import { bots, canPair, library } from './lists.ts'
import { chapterCount, getChapter, openingDeals } from './story/index.ts'
import { training } from './story/lessons.ts'
import { acquireWriter, openStandby, openStorage } from './server/storage.ts'
import { accounts } from './server/auth.ts'
import { host, publicOrigin } from './server/network.ts'
import { startWriterRelay } from './server/writerRelay.ts'
import { writerSocket } from './server/writerSocket.ts'
import { budget, listen, send } from './server/transport.ts'
import { limits } from './server/limits.ts'
import { matchStore } from './server/matchStore.ts'
import {
  id, seat, seatView, roomInfo, lessonStep, snapshot, priorChoices, matchChoices,
  type Seat, type Room, type Match, type Head,
} from './server/model.ts'
import { check, cleanDeck, identifier, Invalid, plain, report, selectSide } from './server/validation.ts'

const port = Number(process.env.PORT || 4310)
const socketPath = process.env.GAME_WRITER_SOCKET
const writer = socketPath ? writerSocket(socketPath) : undefined
let serving = !writer
let stopping = false
let relay: Awaited<ReturnType<typeof startWriterRelay>> | undefined
let stopRuntime: (() => Promise<void>) | undefined
process.on('SIGTERM', shutdown)
process.on('SIGINT', shutdown)
if (process.env.DB) throw Error('SQLite DB is no longer supported. Import the database and set DATABASE_URL.')
const db = writer ? await openStandby() : await openStorage()
db.on('error', () => {
  console.error('PostgreSQL writer connection lost. Restart to resume from committed decisions.')
  process.exit(1)
})
const auth = await accounts(db, !!writer)
if (!writer) await db.query('DELETE FROM sessions WHERE expires <= now()')
const store = matchStore(db)
const quota = limits(db)
const owners = new Map<WebSocket, string>()
const timers = new Set<string>()

function online(o: string) {
  if (o === 'AI') return true
  for (const [ws, owner] of owners) if (owner === o && ws.readyState === WebSocket.OPEN) return true
  return false
}
async function publish(m: Match) {
  const prev = await store.displayHead(m)
  for (const [ws, o] of owners) {
    const s = seat(m, o)
    if (s && ws.readyState === WebSocket.OPEN) send(ws, { snapshot: snapshot(m, s, prev, store.botErrors.get(m.id)) })
  }
  if (m.winner) {
    store.release(m.id)
  } else schedule(m, prev)
}
// Match snapshots update the two players' game lists. Only a newly
// connected client needs its full archive, even if many tables are open.
async function roomsChanged(initial?: WebSocket, starting?: string) {
  const connected = new Set<string>()
  for (const [ws, o] of owners) if (ws.readyState === WebSocket.OPEN) connected.add(o)
  if (!connected.size) return
  const owner = initial && owners.get(initial)
  const games = owner ? await store.lobbyGames(owner) : undefined
  const all = await store.listRooms([...connected], starting)
  const present = (owner: string) => connected.has(owner)
  for (const [ws, o] of owners) {
    if (ws.readyState !== WebSocket.OPEN) continue
    const rooms = all.filter((r) => seat(r, o) || (!r.private && !r.match)).map((r) => roomInfo(r, o, present))
    send(ws, ws === initial ? { lobby: { games, rooms } } : { rooms })
  }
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
        const cur = await store.get('matches', m.id)
        if (!online(cur.seats[rival(s)].owner)) return
        const state = await store.head(cur)
        if (cur.revision !== m.revision) {
          schedule(cur, state)
          return
        }
        try {
          await store.write(async () => {
            await quota.write()
            quota.revision(cur.revision)
            const v = { ...seatView(state.frame, s), decklist: cur.seats[s].deck?.cards }
            await store.move(cur, s, lessonStep(cur, v)?.key ?? choose(v, levels[cur.level!], cur.memory))
          })
        } catch (e) {
          report(e)
          store.botErrors.set(m.id, e instanceof Invalid ? e.message : 'Opponent paused. Retry the decision.')
          await publish(await store.get('matches', m.id))
          return
        }
        await publish(cur)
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
    if (p.op === 'inspect') return { value: roomInfo(r, o, online) }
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
        us.ready = p.ready
        if (us.ready && r.seats[rival(s)]?.ready) {
          await quota.start(us.owner, r.seats[rival(s)]!.owner)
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
    check(
      !m.winner && p.revision === m.revision && p.branch === m.branch,
      'The board changed. Select the action again.',
    )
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
      if (p.key === 'free-play' && m.lesson && !m.room) {
        m.unguided = true
        await store.save(m)
      } else await store.move(m, s, p.key, p.trashInstalled)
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
    if (!m.room) {
      // Replays keep the original lists. A retry of an old six-point chapter
      // needs the current lists to match its guided opening and win condition.
      const seats = { ...m.seats }
      const c = m.campaign === campaignId && m.chapter ? getChapter(m.chapter, matchChoices(m)) : undefined
      if (c && seats.corp.deck?.format === 'starter') {
        for (const side of sides)
          seats[side] = { ...seats[side], deck: library[side === c.side ? c.deck : c.enemyDeck] }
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
      if (publicOrigin && ([...owners.values()].filter(o => o === player.owner).length >= 8 ||
          !refreshes(player.owner))) {
        ws.close(1013, 'Too many connections')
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
      const reply = await handle(o, p, auth.user(ws))
      send(ws, { id: p.id, value: reply.value ?? null })
      return
    }
    // Receipts are scoped to the authenticated seat and exact wire request.
    const hash = createHash('sha256').update(raw).digest('hex')
    const { rows } = await db.query('SELECT hash,result FROM receipts WHERE owner=$1 AND id=$2', [o, p.id])
    if (rows[0]) {
      check(rows[0].hash === hash, 'Request ID already used')
      send(ws, JSON.parse(rows[0].result))
      return
    }
    if (ws.readyState !== WebSocket.OPEN) return
    check(!publicOrigin || !lobbyChanges.has(p.op) || refreshes(o), 'Too many table changes. Please wait.')
    await quota.write()
    const { reply, response } = await store.write(async () => {
      const reply = await handle(o, p, auth.user(ws))
      const response = { id: p.id, value: reply.value ?? null }
      await db.query('INSERT INTO receipts VALUES ($1,$2,$3,$4)', [o, p.id, hash, JSON.stringify(response)])
      return { reply, response }
    }, ws)
    if (reply.rooms) await roomsChanged(undefined, reply.match?.room)
    if (reply.match) await publish(reply.match)
    send(ws, response)
  } catch (e) {
    if (!requestId) {
      ws.close(1008, 'Invalid request')
      return
    }
    const invalid = e instanceof Invalid || e instanceof InvalidInstall
    if (!invalid) report(e)
    send(ws, {
      id: requestId,
      error: invalid ? e.message : 'Could not apply this decision. Reopen the saved board.',
    })
  }
}

let refreshQueued = false
const stopListening = await listen(writer?.socket ?? port, {
  http: auth.http, enqueue, message,
  serving: () => serving,
  authenticated: ws => owners.has(ws),
  close(ws) {
    if (!owners.delete(ws) || refreshQueued) return
    refreshQueued = true
    enqueue(async () => {
      refreshQueued = false
      await roomsChanged()
    })
  },
})

if (writer && socketPath) {
  writer.prepare()
  relay = await startWriterRelay(host, port, socketPath)
  console.log('Netrunner relay • http://' + (host === '::1' ? '[::1]' : host) + ':' + relay.port)
  // The standby serves the incumbent through its relay while waiting. Its
  // own private listener rejects traffic until this session owns the lock.
  while (!(await acquireWriter(db))) await delay(50)
  // Sign-in removes expired sessions. Promotion only needs the writer lock.
  writer.publish()
  serving = true
  console.log('Netrunner writer ready.')
}
stopRuntime = async () => {
  await stopListening(tail)
  await db.end()
}

async function shutdown() {
  if (stopping) return
  stopping = true
  const relayClosed = relay?.close()
  // Before promotion this process owns no game work. Its DB connection
  // and unpublished socket can close immediately, including during boot.
  if (!stopRuntime) process.exit(0)
  // A stalled client cannot hold a rollout open. PostgreSQL rolls back any
  // unfinished transaction if the process hits this deadline.
  setTimeout(() => process.exit(1), 5000).unref()
  try {
    await Promise.all([stopRuntime(), relayClosed])
    process.exit(0)
  } catch (error) {
    report(error)
    process.exit(1)
  }
}
