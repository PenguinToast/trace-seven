import type { Message } from '../engine/messages.ts'
import { checkPlayable } from '../engine/interruption.ts'
import { winLabels } from '../outcomes.ts'
import type { Client } from 'pg'
import type { WebSocket } from 'ws'
import type { Match as Game } from '../engine.ts'
import { parseStop } from '../engine/timing.ts'
import { forgetTurn } from '../engine/turnPass.ts'
import { boardEvents, logWindow } from '../logEvents.ts'
import { concede } from '../engine/logMessages.ts'
import { canRecord, checkRevision } from './limits.ts'
import { guestExpired, replayExpired, rival, sides, type BoardPlan } from '../protocol.ts'
import { report } from '../heist/setup.ts'
import { offerTrial } from '../heist/drafts.ts'
import { missingKeeps } from '../story/keep.ts'
import { lessons } from '../story/lessons.ts'
import type { Action, Frame, Side, View } from '../types.ts'
import { releaseNumber, version } from '../version.ts'
import {
  canRewindFree, canRewindTo, rewindRestriction, id, guidedLesson, isSolo, lessonStep, liveTiming, privateBoard, rewindContext,
  restorePendingCaptions, storedMatch, type Match, type Room, type Seat, type Head,
} from './model.ts'
import { deal, decode, IncompatibleHeist, restoreGame, type Move, type Step } from './recording.ts'
import { archiveStep, isStored, readArchiveBase, readRecordings, readStored, type ArchiveBase } from './boardStorage.ts'
import { encodeV2, needsLegacyWriter } from './recordingRollout.ts'
import { validateBoundary } from './obligations.ts'
import { extraCaption, preserveDecisionCaptions } from './decisionCaptions.ts'
import { playbackBoard } from '../engine/playback.ts'
import { playedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { actionMessage, historyPoint, matchHistory } from './history.ts'
import { refreshSeatNames } from './seatNames.ts'
import { matchArchive } from './matchArchive.ts'
import { guestLifetime, replayLifetime } from './replayRetention.ts'
import { check, identifier, Invalid, roomUnavailable } from './validation.ts'
import { checkpoint, initializeAdaptive, restoreCheckpoint, trackAdaptive } from './adaptive.ts'
import type { GameplayTelemetry, RestoreOutcome } from './gameplayTelemetry.ts'

export type MatchStore = ReturnType<typeof matchStore>

export type MatchOptions = Partial<Pick<Match,
  'room' | 'messages' | 'allowSpectatorChat' | 'spectators' | 'publicSpectators' | 'publicFullInfo' | 'watchKey' | 'fullKey' | 'listed' |
  'level' | 'chapter' | 'campaign' | 'runId' | 'storyFlags' | 'mission' | 'fullGame' | 'seed' | 'lesson' | 'puzzle' | 'heist' | 'heistSeed' | 'setup' | 'at'
>>

// Each process serializes work on its own connection. Row locks serialize
// other processes only when they operate on the same match or waiting room.
export function matchStore(db: Client, rulesRelease = releaseNumber, gameplay?: GameplayTelemetry) {
  const { timeline, matchLog, history, replay, playback } = matchHistory(db)
  const archive = matchArchive(db)
  const live = new Map<string, { head: number; branch: number; game: Game }>()
  const botErrors = new Map<string, string>()
  let writing = false
  let observations: ((metrics: GameplayTelemetry) => void)[] | undefined

  type Tables = { matches: Match; rooms: Room }
  async function get<T extends keyof Tables>(table: T, key: string): Promise<Tables[T]> {
    check(typeof key === 'string')
    const { rows } = await db.query('SELECT data FROM ' + table + ' WHERE id=$1' + (writing ? ' FOR UPDATE' : ''), [key])
    check(rows[0], table === 'rooms' ? roomUnavailable : 'Table unavailable')
    const entry = JSON.parse(rows[0].data)
    if (table === 'matches') {
      check(!guestExpired(entry), 'Table unavailable')
      restorePendingCaptions(entry)
    } else await refreshSeatNames(db, entry)
    return entry
  }
  // Two tabs on different replicas may open the same position concurrently.
  // Keep the lookup and creation serialized until the transaction commits.
  async function puzzleAttempt(owner: string, puzzle: string) {
    await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle:' || $1), hashtext($2))", [owner, puzzle])
    const { rows } = await db.query<{ data: string }>(
      "SELECT data FROM matches WHERE (c=$1 OR r=$1) AND data::json->>'puzzle'=$2",
      [owner, puzzle],
    )
    for (const row of rows) {
      const m: Match = JSON.parse(row.data)
      if (!guestExpired(m) && !replayExpired(m)) return m.id
    }
  }
  async function latestHeist(owner: string) {
    // Serialize concurrent stage starts, even across serving replicas.
    await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':heist'), hashtext($1))", [owner])
    return (await archive.lobbyGames(owner, true)).find(m => m.heist)
  }
  async function listRooms(starting?: string): Promise<Room[]> {
    const { rows } = await db.query(
      `SELECT data FROM rooms
       WHERE data::json->>'match' IS NULL OR id=$1 OR EXISTS (
         SELECT 1 FROM matches m WHERE m.id=rooms.data::json->>'match'
           AND m.data::json->>'winner' IS NULL
       )`,
      [starting ?? null],
    )
    const rooms: Room[] = rows.map(row => JSON.parse(row.data))
    await refreshSeatNames(db, ...rooms)
    return rooms
  }
  async function deleteRoom(key: string) {
    await db.query('DELETE FROM rooms WHERE id=$1', [key])
  }
  // Resolve a directory alias only for spectator access. Never use it for
  // inspect, join or any command that can return the private invitation.
  async function spectatorRoom(key: string): Promise<Room | undefined> {
    const alias = /^private:([A-Za-z0-9_-]{43})$/.exec(key)
    if (!alias && !identifier(key)) return
    const { rows } = alias
      ? await db.query(`SELECT data FROM rooms WHERE data::json->>'publicSpectators'='true'
          AND sha256(convert_to(id, 'UTF8'))=$1`, [Buffer.from(alias[1], 'base64url')])
      : await db.query('SELECT data FROM rooms WHERE id=$1', [key])
    return rows[0] && JSON.parse(rows[0].data)
  }
  async function save(m: Match) {
    await db.query(
      'INSERT INTO matches VALUES ($1,$2,$3,$4) ON CONFLICT (id) DO UPDATE SET data=excluded.data',
      [m.id, m.seats.corp.owner, m.seats.runner.owner, JSON.stringify(storedMatch(m))],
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
  // Bind the last recorded board to the verified engine instance. Rollback
  // and branch changes evict that instance along with its cached base.
  const bases = new WeakMap<Game, ArchiveBase>()
  const heads = new WeakMap<Match, Head & { archived: boolean; digest?: string; build?: string; projected?: boolean }>()
  function summarize(m: Match, game: Game | View) {
    if (m.guestExpiresAt !== undefined) m.guestExpiresAt = Date.now() + guestLifetime
    // Only a new game outcome or accepted rewind sets this clock. A
    // proposal, chat message or sharing vote cannot extend retention.
    m.replayExpiresAt = game.winner ? Date.now() + replayLifetime : undefined
    m.winner = game.winner
    m.winCondition = game.winCondition
    m.reason = game.reason
    m.score = { turn: game.turn, corp: game.corp.points, runner: game.runner.points }
  }
  async function add(m: Match, game: Game, fact: PlaybackMove, side?: Side, move?: Move, caption?: Message) {
    const f = game.frame(!!m.room)
    summarize(m, game)
    if (m.room && m.winner && sides.some(s => m.seats[s].account)) {
      // Snapshot the preferences at the finish. Later profile edits must
      // neither reveal an old result nor undo a disclosure. Only registered
      // owners can opt in by default, never a missing or legacy guest seat.
      const { rows } = await db.query<{ owner: string }>(`
        SELECT owner FROM accounts WHERE owner = ANY($1::text[]) AND auto_share_replay IS DISTINCT FROM false`,
      [sides.map(s => m.seats[s].owner)])
      m.shares = sides.filter(s => m.seats[s].account && rows.some(row => row.owner === m.seats[s].owner))
      if (m.shares.length === 1) m.grantedView = m.shares[0]
    }
    if (m.heist && m.winner && f.runner.heist) {
      const { bonus, scouted, payload } = f.runner.heist
      m.heist = { ...m.heist, bonus,
        ...((f.runner.heist.systemTarget?.status === 'scored' || (f.runner.heist.boardCards && f.runner.heist.project === 'scored')) && { systemScored: true }),
        ...(payload && { payload }),
        ...(scouted?.length && report(m.heist, m.heistSeed!, scouted)),
        intel: [...new Set([...m.heist.intel, ...f.runner.heist.intel])] }
      if (m.winner === 'runner') m.heist = offerTrial(m.heist, m.id)
    }
    if (m.puzzle && m.winner && m.seats[m.winner].owner !== 'AI') {
      m.solved = true
      m.puzzleSolvedAt = Date.now()
    }
    const base = await append(m, f, game.menu(), fact, side, move, game, caption)
    if (base) bases.set(game, base)
    cache(m, game)
    return f
  }
  async function append(m: Match, f: Frame, menu: string[], fact: PlaybackMove, side?: Side, move?: Move, game?: Game, caption?: Message) {
    const parent = m.head
    const cached = game && bases.get(game)
    const legacy = parent < 0 ? await needsLegacyWriter(db) : game ? !cached : !isStored(
      (await db.query<Step>('SELECT frame FROM steps WHERE id=$1 AND rev=$2', [m.id, parent])).rows[0].frame)
    // Overlap writers do not call captureEngine. Give their nonterminal
    // decisions the same checks before committing the legacy digest.
    if (game && !game.winner) {
      checkPlayable(game)
      if (legacy) validateBoundary(game, game.decisionState())
    }
    if (parent < 0 && !legacy) game?.endLegacyVerification()
    const digest = legacy ? game?.recoveryDigest() : undefined
    const previous = legacy || parent < 0 ? undefined :
      cached?.rev === parent ? cached : await readArchiveBase(db, m.id, parent, cached)
    const record = { frame: f, menu, digest, build: version, caption }
    const archived = legacy ? undefined : archiveStep(record, fact, m.revision, previous, game)
    const bytes = archived?.bytes ?? encodeV2(record)
    // Extend the window while the same seat acts without learning anything
    // new. Even a voluntary opposing pass is a response.
    if (!side || !f.reversible || m.winner) delete m.freeRewind
    else if (m.freeRewind?.by !== side) m.freeRewind = { by: side, to: parent }
    m.head = m.revision
    await db.query('INSERT INTO steps VALUES ($1,$2,$3,$4,$5,$6)', [
      m.id,
      m.head,
      parent,
      side || null,
      legacy && move ? JSON.stringify(move) : null,
      bytes,
    ])
    heads.set(m, { rev: m.head, parent, side, frame: f, digest, build: version, archived: !legacy })
    await save(m)
    return archived?.base
  }
  // An incompatible heist cannot rewind. Append only the owner's concession,
  // keeping each perspective, the original recording and any prior raid loot.
  async function concedeIncompatible(m: Match) {
    const { frame } = await head(m)
    function end(v: View): View {
      const { side, turn, active, heist, corp, runner, servers, rig } = v
      return { side, turn, active, heist, corp, runner, servers, rig, actions: [],
        decision: 'corp', phase: 'finished', winner: 'corp', winCondition: 'concession', reason: winLabels.concession,
        log: [...v.log, 'runner concedes'], logMessages: [...logWindow(v), concede('runner')],
        logCount: v.logCount === undefined ? undefined : v.logCount + 1 }
    }
    const finished = { corp: end(frame.corp), runner: end(frame.runner), reversible: false,
      omni: frame.omni && end(frame.omni) }
    summarize(m, finished.runner)
    m.revision++
    await append(m, finished, [], playedMove(frame.runner, 'concede'), 'runner', { key: 'concede', input: { control: 'concede', route: [] } })
    release(m.id)
    botErrors.delete(m.id)
    observations?.push(metrics => metrics.moved(m, frame.runner, finished.runner, false))
  }
  async function head(m: Match) {
    const cached = heads.get(m)
    // A legacy head can be replaced in place by the maintenance transaction.
    // Re-read until the match is on the immutable writer, even if a caller
    // holds the same Match object and revision across commands.
    if (cached?.rev === m.head && cached.archived) return cached
    const { rows } = await db.query<Step>('SELECT * FROM steps WHERE id=$1 AND rev=$2', [m.id, m.head])
    const { rev, parent, side } = rows[0]
    const archived = isStored(rows[0].frame)
    if (archived && !m.winner) {
      // Only a verified engine can supply live controls. Divergent saves
      // still have an inspectable, read-only board and can be rewound.
      const stored = readStored(rows[0].frame)
      try {
        const game = await restore({ ...m }, rows[0])
        const current = { rev, parent, side, frame: game.frame(!!m.room), digest: undefined, build: stored.build, projected: true, archived }
        heads.set(m, current)
        return current
      } catch (error) {
        if (!(error instanceof Invalid)) throw error
      }
    }
    const { frame, digest, build } = archived
      ? (await readRecordings(db, m.id, [rev])).get(rev)!
      : decode(rows[0])
    const current = { rev, parent, side, frame, digest, build, archived }
    heads.set(m, current)
    return current
  }
  // A resumed or rewound game can point to a frame written before new
  // action hints existed. Rebuild the live view with the verified menu
  // order. Leave the recording and the stored version untouched.
  const needsProjection = (m: Match, board: { build?: string; projected?: boolean }) =>
    !board.projected && (m.version !== version || board.build !== version || m.head !== m.revision)
  async function displayHead(m: Match) {
    const prev = await head(m)
    if (m.winner || !needsProjection(m, prev)) return prev
    try {
      const game = await restore({ ...m })
      return { ...prev, frame: game.frame(!!m.room) }
    } catch (error) {
      if (error instanceof IncompatibleHeist) botErrors.set(m.id, error.message)
      // A divergent match is still inspectable and can be rewound.
      if (error instanceof Invalid) {
        const inspect = (view: View): View => ({ ...playbackBoard(view), log: view.log, actions: [] })
        const { corp, runner, omni, spectator, reversible } = prev.frame
        return { ...prev, frame: { corp: inspect(corp), runner: inspect(runner), reversible,
          omni: omni && inspect(omni), spectator: spectator && inspect(spectator) } }
      }
      throw error
    }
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
    // A command can advance several decisions, then fail before its receipt
    // commits. Only the writing replica counts them, never a replay or resync.
    observations = gameplay ? [] : undefined
    try {
      const result = await apply()
      // Logout or a claimed guest seat can invalidate a socket during a query.
      check(!ws || ws.readyState === ws.OPEN, 'Seat disconnected')
      await db.query('COMMIT')
      if (gameplay && observations) {
        try {
          for (const observe of observations) observe(gameplay)
        } catch {
          console.warn('Unable to record committed gameplay metrics.')
        }
      }
      return result
    } catch (error) {
      await db.query('ROLLBACK')
      if (changedEngine) release(changedEngine)
      throw error
    } finally {
      writing = false
      changedEngine = undefined
      observations = undefined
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
  // Each row carries one position delta. Fetch
  // each missing row once, excluding both the cached prefix and the head
  // already loaded for display. A one-move handoff needs no query here.
  async function recover(m: Match, head?: Step, cached?: { head: number; game: Game }) {
    const after = cached?.head ?? -1
    const through = head?.parent ?? m.head
    const path = through <= after ? [] : (await db.query<Step>(`
      WITH RECURSIVE line AS (
        SELECT rev,parent FROM steps WHERE id=$1 AND rev=$2
        UNION ALL
        SELECT s.rev,s.parent FROM line l JOIN steps s ON s.id=$1 AND s.rev=l.parent
        WHERE l.parent>$3 AND l.parent<l.rev
      )
      SELECT rev,parent,side,key,frame FROM line JOIN steps USING(rev,parent)
      WHERE id=$1 ORDER BY rev`, [m.id, through, after])).rows
    if (head) path.push(head)
    const last = path.at(-1)
    check(last?.rev === m.head && path.every((step, i) => step.parent === (i ? path[i - 1].rev : after)),
      'This recording is incomplete.')
    const rows = new Map(path.map(step => [step.rev, step]))
    return restoreGame(m, path, async () => rows, {
      rulesRelease, checkpoint: cached?.game, base: cached && bases.get(cached.game),
      remember: (game, base) => bases.set(game, base),
    })
  }
  function cachedEngine(m: Match, head?: Step) {
    const cached = live.get(m.id)
    if (!cached || cached.branch !== m.branch || cached.head > m.head) return
    // An older build normally requires full verification. A v3 projection
    // already verified this exact head within the current request.
    if (m.version !== version && !(cached.head === m.head && heads.get(m)?.projected)) return
    if (!!m.spectators !== cached.game.spectators) return
    // A backfill can replace a legacy chain without advancing the head.
    if (head && isStored(head.frame) !== bases.has(cached.game)) return
    return cached
  }
  async function restore(m: Match, head?: Step) {
    const started = performance.now()
    const cached = cachedEngine(m, head)
    let outcome: RestoreOutcome
    let game: Game
    try {
      if (!cached) {
        game = await recover(m, head)
        outcome = 'cold'
      } else if (cached.head === m.head) {
        game = cached.game
        outcome = 'cached'
      } else {
        // A failed attempt can leave the cached game partially advanced.
        // Evict first so a mismatch falls back to the saved parent chain.
        release(m.id)
        try {
          game = await recover(m, head, cached)
          outcome = 'incremental'
        } catch (error) {
          if (!(error instanceof Invalid)) throw error
          game = await recover(m, head)
          outcome = 'fallback'
        }
      }
    } catch (error) {
      // A caller can still display a read-only recording after an Invalid.
      gameplay?.restored(error instanceof Invalid ? 'invalid' : 'error', 0)
      throw error
    }
    gameplay?.restored(outcome, performance.now() - started)
    // Persist only when the move or accepted rewind commits.
    m.version = version
    m.rulesRelease = Math.max(m.rulesRelease ?? 0, rulesRelease)
    cache(m, game)
    return game
  }

  async function create(seats: Record<Side, Seat>, title: string, extras: MatchOptions) {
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
    if (m.lesson) {
      // Preserve the deal even if a later lesson uses the same mission
      // with different cards in hand or on the table.
      m.seed = lessons[m.lesson].seed
      m.setup = lessons[m.lesson].setup
    }
    // Only new anonymous solo games opt in. Older saves keep their existing lifetime.
    const player = seats.corp.owner === 'AI' ? seats.runner : seats.corp
    if (isSolo(m) && player.account === false) m.guestExpiresAt = m.at + guestLifetime
    await initializeAdaptive(m, db)
    const game = deal(m)
    const frame = await add(m, game, { kind: 'opening' })
    observations?.push(metrics => metrics.started(m, frame.corp))
    return m
  }
  function checkTarget(m: Match, to: number, by: Side) {
    const block = rewindRestriction(m)
    check(!block, block)
    check(Number.isSafeInteger(to) && to >= 0 && to < m.head, 'Choose an earlier decision on this timeline')
    check(canRewindTo(m, to, by), 'You can only rewind your own moves since the last reveal or Corp decision.')
  }
  async function rewind(m: Match, to: number, by: Side, count = 1) {
    checkTarget(m, to, by)
    // Refuse an incompatible or playback-only target before changing even
    // the in-memory pointer, pending vote, or result on the current match.
    const target = { ...m, head: to, revision: m.revision + 1, branch: m.branch + 1 }
    release(m.id)
    const game = await restore(target)
    Object.assign(m, target)
    // An approval or an opponent's takeback cannot restore the right to
    // undo an earlier decision after seeing their response.
    if (m.rewind || !canRewindFree(m, by, to) || m.freeRewind?.to === to) delete m.freeRewind
    delete m.pendingTiming
    delete m.nextAction
    if (m.lesson) m.lessonPos = (await timeline(m)).length - 1
    delete m.replayLinks
    delete m.rewind
    if (!m.room) {
      const { rows } = await db.query(`SELECT d.memory_rev, coalesce(d.memory, source.memory) AS memory
        FROM decisions d LEFT JOIN decisions source ON source.id=d.id AND source.rev=d.memory_rev
        WHERE d.id=$1 AND d.rev=$2`, [m.id, to])
      check(rows[0]?.memory_rev == null || rows[0].memory != null, 'This AI checkpoint is unavailable.')
      // Initial deals and pre-index saves lack observations. Forget them
      // instead of carrying information from the abandoned line forward.
      restoreCheckpoint(m, rows[0]?.memory)
    }
    // The target frame may itself contain a prepared response. Clear it
    // on the new branch without changing the historical recovery digest.
    if (m.room && game.preparedSide)
      m.pendingTiming = { side: game.preparedSide, settings: { prepared: 'prepare/cancel' } }
    // Parent revisions only increase. Keep the parent/label index and
    // any frames linked to a submitted bug report on the abandoned line.
    await preserveDecisionCaptions(db, m.id, to)
    await db.query(`UPDATE steps SET frame=''::bytea,key=NULL
      WHERE id=$1 AND rev>$2 AND reported IS NOT TRUE AND octet_length(frame)>0`, [m.id, to])
    await db.query(`UPDATE decisions SET memory=NULL, memory_rev=NULL
      WHERE id=$1 AND rev>$2 AND (memory IS NOT NULL OR memory_rev IS NOT NULL)`, [m.id, to])
    // Reopening invalidates votes on the abandoned result. A puzzle's
    // solve record survives, as does chat at a human table.
    if (m.winner) {
      // First finishes remain counted even if another replica later
      // reopens this result and a different side wins on the new branch.
      if (m.room) await refreshSeatNames(db, m)
      m.reopened = true
      m.votes = []
      delete m.swapSides
      m.shares = []
      delete m.grantedView
      delete m.replayRevealed
    }
    summarize(m, game)
    if (m.room) m.lastRewind = { by, count, branch: m.branch, turn: game.turn }
    botErrors.delete(m.id)
    await save(m)
    observations?.push(metrics => metrics.rewound(m))
  }
  function target(play: Action | undefined, { runServer, iceHost, rigHost }: BoardPlan): asserts play is Action {
    check(play?.card, 'Choose a card to play.')
    if (runServer) check(play.runTargets?.includes(runServer), 'That card cannot run this server.')
    else if (rigHost) check(play.rigHosts?.some(h => h.uid === rigHost), 'That card cannot be hosted here.')
    else check(iceHost && play.iceHosts?.includes(iceHost), 'That card cannot be hosted on this ice.')
  }

  // A drop expresses at most two ordinary decisions. Stop at the first
  // payment, reaction or lesson prompt. Never retain an intent to answer
  // some later question, even if the same card initiates another run.
  async function move(m: Match, s: Side, key: string, plan: BoardPlan = {}): Promise<void> {
    const { runServer, iceHost, rigHost } = plan
    if (key.startsWith('next/') || !(runServer || iceHost || rigHost)) return moveOne(m, s, key, plan)
    check(s === 'runner')
    const before = (await displayHead(m)).frame.runner
    const play = before.actions.find(a => a.key === key)
    target(play, plan)
    const guided = guidedLesson(m)
    await moveOne(m, 'runner', key)
    const next = (await head(m)).frame.runner
    if (guided || next.run || next.focus?.uid !== play.card) return
    if (runServer && (next.runSource?.uid !== play.card ||
        boardEvents(before, next).some(e => e.kind === 'run' && e.start))) return
    const choices = next.actions.filter(a => runServer
      ? a.pickPurpose === 'run' && a.mode === runServer
      : a.pickPurpose === (rigHost ? 'host' : 'hostOnIce') && a.card === (rigHost ?? iceHost))
    if (choices.length !== 1) return
    checkRevision(m.revision)
    await moveOne(m, 'runner', choices[0].key)
  }

  async function moveOne(m: Match, s: Side, key: string, plan: BoardPlan = {}): Promise<void> {
    check(!m.rewind, 'Resolve the pending rewind first')
    if (key === 'undo') {
      if (m.puzzle) {
        const last = (await timeline(m)).findLast((step) => step.side === s)
        check(last, 'No puzzle decision to take back')
        return rewind(m, last.parent, s)
      }
      const prev = await head(m)
      check(canRewindFree(m, s, prev.parent), 'Undo locked')
      await rewind(m, prev.parent, s)
    } else {
      const parent = await head(m)
      const v = parent.frame[s]
      if (key === 'next/cancel') {
        check(m.nextAction?.side === s && !Object.keys(plan).length, 'No action is waiting.')
        delete m.nextAction
        await save(m)
        return
      }
      const forget = forgetTurn(key)
      if (forget) check(!Object.keys(plan).length, 'Invalid turn pass')
      const stop = parseStop(key)
      const preparing = key.startsWith('prepare/')
      const waiting = m.room && v.decision !== s
      if (preparing) check(waiting && !Object.keys(plan).length, 'That response is unavailable.')
      const cancelPlan = m.nextAction?.side === s && (key === 'hold' || key === 'windows' || stop?.name === 'response')
      if (forget || waiting && (preparing || (stop && v.stops) || key === 'hold' || key === 'funding' || key === 'windows')) {
        // Coalesce private off-turn settings. They cannot invalidate the
        // other seat's menu, reset undo, or exhaust the recording limit.
        // A rewind or update can leave us on a frame with an older offer.
        const board = needsProjection(m, parent) ? (await restore(m)).project(s, false) : v
        const live = liveTiming(m, board)
        if (preparing) check(key === 'prepare/cancel' ? live.prepared :
          live.prepare?.actions.some(a => a.key === key), 'That response is unavailable.')
        if (stop) check((live.stops?.[stop.name] ?? 'smart') !== stop.mode, 'That timing policy is already selected.')
        const timing = m.pendingTiming ??= { side: rival(v.decision), settings: {} }
        const { settings } = timing
        if (forget) {
          check(live.turnPasses && live.turnPasses.includes(forget), 'No saved turn pass.')
          const forgetBySeat = timing.forget ??= {}
          ;(forgetBySeat[s] ??= []).push(forget)
          await save(m)
          return
        }
        if (cancelPlan) delete m.nextAction
        if (preparing) settings.prepared = key
        else if (key !== 'funding' && (settings.prepared || board.prepared)) settings.prepared = 'prepare/cancel'
        if (stop) settings.stops = { ...live.stops, [stop.name]: stop.mode }
        else if (!preparing) {
          const field = key === 'hold' ? 'holding' : key === 'funding' ? 'manualFunding' : 'manualWindows'
          settings[field] = !live[field]
        }
        await save(m)
        return
      }
      const refresh = needsProjection(m, parent) || plan.orderKeys || plan.pickKeys || plan.breakPlan || plan.discards ||
        (plan.trashInstalled && !v.actions.some((a) => a.key === key && a.serverInstall))
      let game: Game
      try {
        game = await restore(m)
      } catch (error) {
        if (error instanceof IncompatibleHeist && key === 'concede' && s === 'runner' &&
            !m.winner && !m.room && m.seats.corp.owner === 'AI') return concedeIncompatible(m)
        throw error
      }
      const before = refresh ? game.project(s, false) : v
      // A plan sends an ordinary pass. The private intent is neither an
      // engine decision nor a replay move. Only a subsequent play is recorded.
      if (key.startsWith('next/')) {
        const action = before.nextActions?.find(a => a.key === key)
        const pass = before.actions.find(a => a.kind === 'continue')
        check(action && pass && !m.nextAction && !guidedLesson(m) && !m.puzzle &&
          !plan.breakPlan && !plan.pickKeys && !plan.orderKeys && !plan.passOnApproach && !plan.keepTurnPass,
          'That next action is unavailable.')
        if (plan.runServer || plan.iceHost || plan.rigHost) target(action, plan)
        const quote = game.validateNextClick(s, key, plan)
        m.nextAction = { side: s, action, quote, plan }
        key = pass.key
        plan = {}
      }
      if (plan.keepTurnPass) check(!guidedLesson(m) && !m.puzzle &&
        before.actions.some(a => a.key === key && a.keepTurnPass), 'Cannot keep that pass.')
      check(
        key === 'concede' ||
          (key === 'cancel-order' && !!before.reaction?.queued?.length) ||
          key === 'hold' ||
          key === 'funding' ||
          key === 'windows' ||
          (m.room && before.responses && (key === 'respond' || before.responses.some(a => a.key === key))) ||
          (before.stops && typeof key === 'string' && parseStop(key)) ||
          before.actions.some((a) => a.key === key),
        game.reissuedMenu ? 'This choice changed after an update. Refresh the board and choose again.' : 'That action is unavailable',
      )
      const pos = m.lessonPos ?? 0
      const guided = key !== 'concede' && guidedLesson(m)
      const step = guided ? lessonStep(m, before) : undefined
      if (step?.key === key && step.keep) check(
        plan.discards && !missingKeeps(before[s].hand, plan.discards, step.keep).length,
        'Keep at least one of each breaker named in this lesson',
      )
      if (m.pendingTiming) m.pendingTiming = game.applyTiming(m.pendingTiming)
      const mode = game.playbackMode(s, key)
      // Only a pre-migration match still needs the exact timing transcript.
      // The live writer saves the resulting position at the next boundary.
      const input = bases.has(game) ? undefined : game.record(s, key, plan)
      if (!input) game.apply(s, key, plan)
      const playbackMove = playedMove(privateBoard(before, s), key, plan, s, mode)
      const queued = m.nextAction
      const next = queued && before.window === 'response' && before.actions.some(a => a.key === key && a.kind === 'continue')
        ? game.afterClickPass(queued.side, queued.quote, queued.plan) : undefined
      const preference = stop || key === 'hold' || key === 'funding' || key === 'windows'
      if (cancelPlan || (!preference && next !== 'waiting'))
        delete m.nextAction
      if (m.pendingTiming) {
        if (input) input.timing = m.pendingTiming
        delete m.pendingTiming
      }
      trackAdaptive(m, before, key, plan, game.active, game.winCondition)
      if (guided) {
        if (key === step?.key) m.lessonPos = pos + 1
        else m.unguided = true
      }
      m.revision++
      // Reuse only the actual parent's checkpoint, following at most one
      // reference. A numerically adjacent revision may be on a discarded fork.
      const labelMessage = actionMessage(before, key, plan)
      await db.query(`INSERT INTO decisions(id,rev,turn,phase,memory,memory_rev)
        SELECT $1,$2,$3,$4, CASE WHEN source.memory=$5 THEN NULL ELSE $5 END,
          CASE WHEN source.memory=$5 THEN source.rev END
        FROM (VALUES ($6::int)) AS head(rev)
        LEFT JOIN decisions parent ON parent.id=$1 AND parent.rev=head.rev AND $5::text IS NOT NULL
        LEFT JOIN decisions source ON source.id=parent.id AND source.rev=coalesce(parent.memory_rev,parent.rev)`, [
        m.id,
        m.revision,
        v.turn,
        v.phase,
        checkpoint(m),
        m.head,
      ])
      // A rewind can change the parent. Bind the move to the verified branch.
      check(bases.has(game) || parent.digest, 'Could not reproduce this save. The recorded match was preserved.')
      const legacy = input && { key, input, parentDigest: parent.digest, labelMessage }
      const frame = await add(m, game, playbackMove, s, legacy, extraCaption(playbackMove, { input: plan, labelMessage }))
      observations?.push(metrics => metrics.moved(m, before, frame[s], before.actions.some(a => a.key === key)))
      if (queued && next && next !== 'waiting') {
        // An optional follow-up must never roll back the opponent's pass.
        const { runServer, iceHost, rigHost } = queued.plan
        const last = m.revision + (runServer || iceHost || rigHost ? 1 : 0)
        if (canRecord(last)) await move(m, queued.side, next, queued.plan)
      }
    }
  }

  async function requestRewind(m: Match, s: Side, to: number) {
    check(!m.rewind, 'Resolve the pending rewind first')
    checkTarget(m, to, s)
    const path = await timeline(m)
    const target = path.find((d) => d.parent === to)
    check(target, 'Choose an earlier decision on this timeline')
    const back = path.length - path.indexOf(target)
    if (canRewindFree(m, s, to)) return rewind(m, to, s, back)
    if (m.room) {
      const records = await readRecordings(db, m.id, [to, target.rev], { rewindTo: to })
      const frame = records.get(to)!.frame
      const before = frame.corp
      const server = before.servers.find((site) => site.id === before.run?.server)
      delete m.nextAction
      m.rewind = {
        by: s, to, count: back, proposal: id(), point: historyPoint(target, frame, records.get(target.rev)!),
        ...rewindContext(back, server?.label, before.corp.credits, before.runner.credits),
      }
      m.revision++
      await save(m)
    } else await rewind(m, to, s, back)
  }
  async function answerRewind(m: Match, s: Side, proposal: string, agree: boolean) {
    check(m.rewind && m.rewind.proposal === proposal, 'That request is no longer pending')
    check(typeof agree === 'boolean')
    if (agree) {
      check(m.rewind.by !== s, 'Only the other player can approve a rewind')
      const { by, to, count } = m.rewind
      await rewind(m, to, by, count ?? (await timeline(m)).filter(d => d.rev > to).length)
    } else {
      delete m.rewind
      m.revision++
      await save(m)
    }
  }
  return {
    get, save, saveRoom, deleteRoom, archive, puzzleAttempt, latestHeist, listRooms, spectatorRoom,
    head, displayHead, read, write, create, move, release,
    matchLog, history, replay, playback, requestRewind, answerRewind, botErrors,
  }
}
