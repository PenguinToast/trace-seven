import { recordOpponentMove } from './opponentSteps.ts'
import type { Message } from '../engine/messages.ts'
import { checkPlayable } from '../engine/interruption.ts'
import { winLabels } from '../outcomes.ts'
import { createHmac } from 'node:crypto'
import type { Client } from 'pg'
import type { Match as Game } from '../engine.ts'
import { parseStop, pauseForKey, pauseSettings, stops, timingMode, toggleFunding, type InitialTiming } from '../engine/timing.ts'
import { recordRewards, resumeDive, selectCardAnimations } from './rewards.ts'
import { readTiming, saveTiming } from './accounts/timing.ts'
import { forgetTurn } from '../engine/turnPass.ts'
import { boardMoves, checkTargetCard, runnerShortcut } from '../boardMoves.ts'
import { countPosition, scorecards, type Counts } from './scorecards.ts'
import { concede } from '../engine/logMessages.ts'
import { canRecord, checkRevision } from './limits.ts'
import { accountTimingMatch, rival, sides, type BoardPlan } from '../protocol.ts'
import { report } from '../heist/setup.ts'
import { offerTrial } from '../heist/drafts.ts'
import { missingKeeps } from '../story/keep.ts'
import { lessons } from '../story/lessons.ts'
import type { Frame, Side, View } from '../types.ts'
import { version } from '../version.ts'
import {
  canRewindFree, canRewindTo, rewindRestriction, id, guidedLesson, isSolo, isWatchInvite, lessonStep, liveTiming, parseStoredMatch, resumeSoloDifficulty, privateBoard, rewindContext,
  type RoomProfile, type Match, type Room, type Seat, type Head,
} from './model.ts'
import { deal, IncompatibleHeist, restoreGame, restoreParent, type ParentPosition, type Step } from './recording.ts'
import { archiveStep, expandRecording, queryArchive, readArchiveBase, readRecordings, type ArchiveBase } from './boardStorage.ts'
import { extraCaption, preserveDecisionCaptions } from './decisionCaptions.ts'
import { playedMove, resolvedMove, type PlaybackMove } from '../engine/playbackMove.ts'
import { historyPoint, matchHistory } from './history.ts'
import { livePortraits, refreshSeatNames } from './seatNames.ts'
import { matchQueries } from './matchQueries.ts'
import { openActive, retainedRecording, visibleMatch } from './matchSummary.ts'
import type { Puzzle } from '../puzzles/types.ts'
import { readEdition, recordEdition, type Edition } from './puzzleDrafts.ts'
import { getPuzzle } from './puzzleCatalog.ts'
import { matchArchive } from './matchArchive.ts'
import { guestLifetime, openDeadline, replayLifetime } from './replayRetention.ts'
import { check, deckPrintings, identifier, Invalid } from './validation.ts'
import { saveMatch, type MatchRow } from './saveMatch.ts'
import { pipeline } from './pipeline.ts'
import { gameCommit } from './gameCommit.ts'
import type { AuthorizedWrite, Receipt } from './receipts.ts'
import type { GameplayTelemetry, RestoreOutcome } from './gameplayTelemetry.ts'
import { annotateCommand, annotateStep, traceMatch, traceStep, traceSync, tracingActive } from './tracing.ts'

export type MatchStore = ReturnType<typeof matchStore>

function timingOwner(m: Match, side: Side) {
  const seat = m.seats[side]
  if (seat.account && accountTimingMatch(m)) return seat.owner
}

export type MatchOptions = Partial<Pick<Match,
  'room' | 'openDecklists' | 'livePointers' | 'messages' | 'allowSpectatorChat' | 'spectators' | 'publicSpectators' | 'publicFullInfo' | 'watchKey' | 'fullKey' | 'listed' | 'publicSeats' |
  'level' | 'chapter' | 'campaign' | 'runId' | 'storyFlags' | 'mission' | 'fullGame' | 'seed' | 'lesson' | 'opponentSteps' | 'puzzle' | 'puzzlePlan' | 'heist' | 'heistSeed' | 'setup' | 'at'
>>

// Each process serializes work on its own connection. Row locks serialize
// other processes only when they operate on the same match or waiting room.
export function matchStore(db: Client, gameplay?: GameplayTelemetry) {
  const { timeline, clearHistory, matchLog, logPage, history, replay, playback } = matchHistory(db, gameplay)
  const archive = matchArchive(db)
  // Keep one live engine, its recorded base and just the preceding state.
  // The parent retains neither the old engine nor a chain of older positions.
  type LivePosition = {
    game: Game; base: ArchiveBase; bytes: Uint8Array; counts?: Counts; link: Pick<Head, 'parent' | 'side'>; depth?: number
  }
  type Parent = ParentPosition & { depth?: number }
  type Live = LivePosition & Pick<Match, 'branch' | 'recordingEpoch'> & { parent?: Parent; recent: Map<number, Counts> }
  const live = new Map<string, Live>()
  // Count verified parent links from the opening. Revisions have gaps on
  // forks, and multiple decisions can share one lesson instruction.
  function depthAfter(parent: number, steps: number, cached?: Live) {
    if (parent === -1) return steps - 1
    if (cached?.base.rev === parent && cached.depth !== undefined) return cached.depth + steps
  }
  let signingKey: Buffer | undefined
  async function choiceKey(m: Match) {
    signingKey ??= (await db.query<{ secret: Buffer }>('SELECT secret FROM choice_signing WHERE id')).rows[0]?.secret
    if (!signingKey) throw Error('Missing live choice credentials')
    return createHmac('sha256', signingKey).update(m.id).digest('base64url')
  }
  const botErrors = new Map<string, string>()
  let writing = false
  let observations: ((metrics: GameplayTelemetry) => void)[] | undefined

  const { get, read } = matchQueries(db, () => writing)
  // Two tabs on different replicas may open the same position concurrently.
  // Keep the lookup and creation serialized until the transaction commits.
  async function puzzleAttempt(owner: string, puzzle: string) {
    if (writing) await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':puzzle:' || $1), hashtext($2))", [owner, puzzle])
    // Restarts after the rewind deadline leave older results in place.
    const { rows } = await db.query<{ id: string }>(
      `SELECT id FROM matches m WHERE (c=$1 OR r=$1) AND puzzle_id=$2
         AND ${visibleMatch('$3')} AND ${retainedRecording('$3')}
         ORDER BY (m.summary).finished, (m.summary).at DESC, id DESC LIMIT 1`, [owner, puzzle, Date.now()])
    return rows[0]?.id
  }
  async function latestHeist(owner: string) {
    // Serialize concurrent stage starts, even across serving replicas.
    await db.query("SELECT pg_advisory_xact_lock(hashtext(current_schema() || ':heist'), hashtext($1))", [owner])
    return (await archive.lobbyGames(owner, true)).find(m => m.heist)
  }
  async function listRooms(starting?: string, profiles?: Map<string, RoomProfile>): Promise<Room[]> {
    const { rows } = await db.query(
      `SELECT r.data, (m.summary).activity AS activity
       FROM rooms r LEFT JOIN matches m ON m.id=r.data::json->>'match'
       WHERE r.data::json->>'match' IS NULL OR r.id=$1 OR (NOT (m.summary).finished AND ${openActive('$2')})`,
      [starting ?? null, Date.now()],
    )
    const rooms = rows.map(row => {
      const room: Room = JSON.parse(row.data)
      if (row.activity !== null) room.lastActiveAt = Number(row.activity)
      return room
    })
    await refreshSeatNames(db, rooms, profiles)
    return rooms
  }
  async function deleteRoom(key: string) {
    await db.query('DELETE FROM rooms WHERE id=$1', [key])
  }
  // Resolve a directory alias only for spectator access. Never use it for
  // inspect, join or any command that can return the private invitation.
  async function spectatorRoom(key: string, profiles?: Map<string, RoomProfile>): Promise<Room | undefined> {
    const alias = /^private:([A-Za-z0-9_-]{43})$/.exec(key)
    if (!alias && !identifier(key)) return
    const { rows } = alias
      ? await db.query(`SELECT data FROM rooms WHERE data::json->>'publicSpectators'='true'
          AND sha256(convert_to(id, 'UTF8'))=$1`, [Buffer.from(alias[1], 'base64url')])
      : isWatchInvite(key)
        ? await db.query("SELECT data FROM rooms WHERE data::json->>'watchInvite'=$1", [key])
        : await db.query('SELECT data FROM rooms WHERE id=$1', [key])
    if (!rows[0]) return
    const room: Room = JSON.parse(rows[0].data)
    if (profiles) await refreshSeatNames(db, [room], profiles)
    return room
  }
  async function save(m: Match) {
    await saveMatch(db, m)
    // A metadata-only update replaces the row without appending a frame.
    const current = heads.get(m)
    if (current) delete current.saved
  }
  async function saveRoom(r: Room) {
    await db.query('INSERT INTO rooms VALUES ($1,$2) ON CONFLICT (id) DO UPDATE SET data=excluded.data', [
      r.id,
      JSON.stringify(r),
    ])
  }
  // Keep the private saved row beside its frame, never on a returned Head.
  // Each append replaces the entry, even in a multi-decision command.
  type Position = {
    head: Head & { projected: boolean }
    saved?: { row: MatchRow; data: string; finish?: { bytes: Uint8Array; previous?: Pick<ArchiveBase, 'rev' | 'state'> } }
  }
  let heads = new WeakMap<Match, Position>()
  function publication(m: Match) {
    const current = heads.get(m)
    if (writing || !current?.saved || current.head.rev !== m.head) return
    // Finished tables publish the verified recording, without live controls.
    // The writer still has the final delta and its parent. Drop both after use.
    const { saved } = current
    if (saved.finish) {
      const { bytes, previous } = saved.finish
      const { rev, parent, side } = current.head
      const { frame, recordedAt } = traceSync('game.expand', () => expandRecording(bytes, rev, previous))
      current.head = { rev, parent, side, recordedAt, frame, projected: false }
      delete saved.finish
    }
    // Use exactly what was written. Among other things, the AI compares
    // its scheduled offer to a fresh JSON read before acting on it.
    return { row: saved.row, match: parseStoredMatch(saved.data), head: current.head }
  }
  function summarize(m: Match, game: Game | View) {
    // A deal, move or applied rewind renews activity and retention.
    // Seated chat in a live room separately renews activity only.
    const now = Date.now()
    m.lastActiveAt = now
    if (m.guestExpiresAt !== undefined) m.guestExpiresAt = now + guestLifetime
    m.openExpiresAt = game.winner ? undefined : openDeadline(m, now)
    m.replayExpiresAt = game.winner ? now + replayLifetime : undefined
    m.winner = game.winner
    m.winCondition = game.winCondition
    m.reason = game.reason
    m.score = { turn: game.turn, corp: game.corp.points, runner: game.runner.points }
  }
  type Decision = Pick<View, 'turn' | 'phase'> & { caption?: Message }
  async function add(m: Match, game: Game, fact: PlaybackMove, decision?: Decision, before?: View) {
    // An older writer can save a position without a pin. Keep the pool
    // in match metadata as well so recovery and rewinds agree.
    m.cardPoolVersion = game.cardPoolVersion
    const f = traceSync('game.project', () => game.frame(!!m.room))
    // Private timing preferences do not advance the game or its deadline.
    if (fact.kind !== 'preference') summarize(m, game)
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
    if (m.puzzle && m.winner && m.winner !== 'draw' && m.seats[m.winner].owner !== 'AI') {
      m.solved = true
      m.puzzleSolvedAt = Date.now()
    }
    await append(m, f, fact, game, decision, before)
    return f
  }
  async function append(m: Match, f: Frame, fact: PlaybackMove, game?: Game, decision?: Decision, before?: View) {
    const side = fact.kind === 'opening' ? undefined : fact.actor
    const parent = m.head
    const current = live.get(m.id)
    const cached = current?.base.rev === parent && current.game === game ? current : undefined
    if (game && !game.winner) checkPlayable(game)
    const previous = parent < 0 ? undefined : cached?.base ?? await readArchiveBase(db, m.id, parent)
    if (game && before && fact.kind !== 'preference')
      await recordRewards(db, m, before, f, game.moveOutcomes)
    const recordedAt = fact.kind === 'preference' ? undefined : Math.floor(Date.now() / 1000) * 1000
    const { bytes, base } = traceSync('game.encode', () =>
      archiveStep({ frame: f, recordedAt, menu: game?.menu(), build: version, caption: decision?.caption }, fact, m.revision, previous, game))
    const counts = countPosition(cached?.counts, f, fact)
    if (m.winner && counts) m.scorecards = scorecards(m.branch, counts)
    // Extend the window while the same seat acts without learning anything
    // new. Even a voluntary opposing pass is a response.
    if (!side || !f.reversible || m.winner) delete m.freeRewind
    else if (m.freeRewind?.by !== side) m.freeRewind = { by: side, to: parent }
    if (side && previous) recordOpponentMove(m, side, previous.boards, f, fact.kind === 'preference')
    m.head = m.revision
    if (m.puzzle && side && m.seats[side].owner === 'AI' && parent === (m.puzzleOpeningThrough ?? 0))
      m.puzzleOpeningThrough = m.head
    const saved = await saveMatch(db, m, { parent, side, frame: bytes, decision })
    const head = { rev: m.head, parent, side, recordedAt, frame: f, projected: true,
      ...(game && !game.winner && { decisionNumber: game.decisionNumber }) }
    const position: Position = { head, saved: writing ? saved : undefined }
    if (position.saved && m.winner)
      position.saved.finish = { bytes, previous: previous && { rev: previous.rev, state: previous.state } }
    heads.set(m, position)
    if (game && !m.winner) cache(m, { game, base, bytes, counts, link: { parent, side }, depth: depthAfter(parent, 1, cached) }, cached)
    else release(m.id)
  }
  // An incompatible heist cannot rewind. Append only the owner's concession,
  // keeping each perspective, the original recording and any prior raid loot.
  async function concedeIncompatible(m: Match) {
    const { frame } = await head(m)
    function end(v: View): View {
      check(v.logMessages, 'This recording is incomplete.')
      const { side, turn, active, heist, corp, runner, servers, rig } = v
      return { side, turn, active, heist, corp, runner, servers, rig, actions: [], receipts: v.receipts,
        decision: 'corp', phase: 'finished', winner: 'corp', winCondition: 'concession', reason: winLabels.concession,
        resultCause: { kind: 'rule', rule: 'concession' },
        eventCount: v.eventCount, events: v.events,
        log: [...v.log, 'runner concedes'], logMessages: [...v.logMessages, concede('runner')],
        logCount: v.logCount === undefined ? undefined : v.logCount + 1 }
    }
    const finished = { corp: end(frame.corp), runner: end(frame.runner), reversible: false,
      omni: frame.omni && end(frame.omni) }
    summarize(m, finished.runner)
    m.revision++
    await append(m, finished, playedMove(frame.runner, 'concede'))
    botErrors.delete(m.id)
    observations?.push(metrics => metrics.moved(m, frame.runner, finished.runner, false))
  }
  async function readStep(m: Match) {
    return (await queryArchive<Step>(db,
      'SELECT rev,parent,side,frame FROM steps WHERE id=$1 AND rev=$2', [m.id, m.head])).rows[0]
  }
  function liveHead(m: Match) {
    const position = m.winner ? undefined : cachedEngine(m)
    return position?.base.rev === m.head ? position : undefined
  }
  async function head(m: Match) {
    const cached = heads.get(m)?.head
    if (cached?.rev === m.head) return cached
    // A newly read match still has to pass every engine identity check.
    // Only reuse the link at the exact head. Project the board afresh.
    const warm = liveHead(m)
    const step = warm ? undefined : await readStep(m)
    const link = warm?.link ?? step
    check(link, 'This recording is incomplete.')
    const { parent, side } = link
    const rev = m.head
    if (!m.winner) {
      try {
        const { game, base } = await restorePosition(m, step)
        const current = { rev, parent, side, recordedAt: base.state.recordedAt,
          frame: traceSync('game.project', () => game.frame(!!m.room)),
          projected: true, decisionNumber: game.decisionNumber }
        heads.set(m, { head: current })
        return current
      } catch (error) {
        if (error instanceof IncompatibleHeist) botErrors.set(m.id, error.message)
        if (!(error instanceof Invalid)) throw error
      }
    }
    // Finished or incompatible games still have a board for inspection.
    // Recorded perspectives contain no controls.
    const { frame, recordedAt } = (await readRecordings(db, m.id, [rev])).get(rev)!
    const current = { rev, parent, side, recordedAt, frame, projected: false }
    heads.set(m, { head: current })
    return current
  }
  function release(key: string) {
    live.delete(key)
  }
  // A write can create, advance or rebuild one live engine. Discard it on
  // rollback so the next decision resumes from the committed head.
  let changedEngine: string | undefined
  function cache(m: Match, position: LivePosition, previous?: Live) {
    if (writing) changedEngine = m.id
    const recent = previous?.recent ?? new Map<number, Counts>()
    if (position.counts) {
      recent.set(m.head, position.counts)
      if (recent.size > 32) recent.delete(recent.keys().next().value!)
    }
    let parent: Parent | undefined
    if (previous === position) parent = previous.parent
    else if (previous?.base.rev === position.link.parent && previous.branch === m.branch && previous.recordingEpoch === m.recordingEpoch)
      parent = { state: previous.base.state, bytes: previous.bytes, depth: previous.depth }
    live.delete(m.id)
    live.set(m.id, { ...position, parent, recent, branch: m.branch, recordingEpoch: m.recordingEpoch })
    if (live.size > 64) release(live.keys().next().value!)
  }
  const commit = gameCommit(db, gameplay)
  const rollback = () => db.query('ROLLBACK')
  type Writer = {
    authorize: () => Promise<AuthorizedWrite | undefined>
    canCommit: () => boolean
  }
  function write<T>(apply: (previous?: Receipt) => Promise<T>, writer?: Writer) {
    return traceStep('db.transaction', () => writeTransaction(apply, writer))
  }
  async function writeTransaction<T>(apply: (previous?: Receipt) => Promise<T>, writer?: Writer): Promise<T> {
    const begin = db.query('BEGIN ISOLATION LEVEL READ COMMITTED')
    writing = true
    let committing = false
    // A command can advance several decisions, then fail before its receipt
    // commits. Only the writing replica counts them, never a replay or resync.
    observations = gameplay ? [] : undefined
    try {
      // Authorize and check for a retry before dispatch or any writes.
      let previous: Receipt | undefined
      if (writer) {
        const [, authorized] = await pipeline(db, begin, writer.authorize)
        check(authorized, 'Seat disconnected', 'session')
        previous = authorized.previous
      } else await begin
      const result = await apply(previous)
      if (writer) check(writer.canCommit(), 'Seat disconnected', 'session')
      committing = true
      await traceStep('db.commit', commit)
      if (gameplay && observations) {
        try {
          for (const observe of observations) observe(gameplay)
        } catch {
          console.warn('Unable to record committed gameplay metrics.')
        }
      }
      return result
    } catch (error) {
      // A lost COMMIT acknowledgement leaves the actual outcome unknown.
      if (writer) annotateCommand({ write_result: 'unknown' })
      // Reads inside a failed write may have seen a revision that will
      // be reused for a different decision after rollback.
      clearHistory()
      heads = new WeakMap()
      await traceStep('db.rollback', rollback)
      if (writer && !committing) annotateCommand({ write_result: 'rolled_back' })
      if (changedEngine) release(changedEngine)
      throw error
    } finally {
      writing = false
      changedEngine = undefined
      observations = undefined
    }
  }
  // Each row carries one position delta. Fetch
  // each missing row once, excluding both the cached prefix and the head
  // already loaded for display. A one-move handoff needs no query here.
  async function recover(m: Match, head?: Step, cached?: Live) {
    const after = cached?.base.rev ?? -1
    const through = head?.parent ?? m.head
    const path = through <= after ? [] : (await queryArchive<Step>(db, `
      WITH RECURSIVE line AS (
        SELECT rev,parent FROM steps WHERE id=$1 AND rev=$2
        UNION ALL
        SELECT s.rev,s.parent FROM line l JOIN steps s ON s.id=$1 AND s.rev=l.parent
        WHERE l.parent>$3 AND l.parent<l.rev
      )
      SELECT rev,parent,side,frame FROM line JOIN steps USING(rev,parent)
      WHERE id=$1 ORDER BY rev`, [m.id, through, after])).rows
    if (head) path.push(head)
    const last = path.at(-1)
    check(last?.rev === m.head && path.every((step, i) => step.parent === (i ? path[i - 1].rev : after)),
      'This recording is incomplete.')
    if (tracingActive()) annotateStep({ steps: path.length })
    const key = await choiceKey(m)
    const { game, base, playback } = traceSync('game.recover', () => restoreGame(m, path, cached?.base, key))
    // Only the destination was verified. A longer gap needs an archive scan.
    const counts = path.length === 1 && (playback.kind === 'opening' || playback.actor === last.side)
      ? countPosition(cached?.counts, base.boards, playback) : undefined
    const depth = depthAfter(after, path.length, cached)
    return { game, base, bytes: last.frame, counts, link: { parent: last.parent, side: last.side }, depth }
  }
  function cachedEngine(m: Match) {
    const cached = live.get(m.id)
    if (!cached || cached.branch !== m.branch || cached.recordingEpoch !== m.recordingEpoch || cached.base.rev > m.head) return
    // Reopen a position from another build once under the installed rules.
    // A projection in this request already verified the exact head.
    if (m.version !== version && !(cached.base.rev === m.head && heads.get(m)?.head.projected)) return
    if (!!m.spectators !== cached.game.spectators) return
    return cached
  }
  async function recoverParent(m: Match, step: Step, parent: Parent): Promise<LivePosition | undefined> {
    const key = await choiceKey(m)
    const restored = traceSync('game.recover', () => restoreParent(m, step, parent, key))
    if (!restored) return
    if (tracingActive()) annotateStep({ steps: 1 })
    return { game: restored.game, base: restored.base, bytes: step.frame, link: { parent: step.parent, side: step.side }, depth: parent.depth }
  }
  async function restore(m: Match) {
    return (await restorePosition(m)).game
  }
  function restorePosition(m: Match, head?: Step, parent?: Parent) {
    return traceStep('game.restore', () => restoreEngine(m, head, parent))
  }
  async function restoreEngine(m: Match, head?: Step, parent?: Parent) {
    const started = performance.now()
    const cached = cachedEngine(m)
    let previous = cached
    let outcome: RestoreOutcome
    let position: LivePosition
    try {
      if (!cached) {
        if (parent) head = await readStep(m)
        const restored = head && parent && await recoverParent(m, head, parent)
        position = restored ?? await recover(m, head)
        outcome = restored ? 'incremental' : parent ? 'fallback' : 'cold'
        // Revision numbers aren't reused on a fork. Reuse counts only at
        // the exact restored ancestor, never across recording replacements.
        const prior = live.get(m.id)
        if (prior && prior.branch < m.branch && prior.recordingEpoch === m.recordingEpoch && prior.recent.has(m.head)) {
          previous = prior
          position.counts = prior.recent.get(m.head)
          for (const rev of prior.recent.keys()) if (rev > m.head) prior.recent.delete(rev)
        }
      } else if (cached.base.rev === m.head) {
        position = cached
        outcome = 'cached'
      } else {
        // A failed attempt can leave the cached game partially advanced.
        // Evict first so a mismatch falls back to the saved parent chain.
        release(m.id)
        try {
          position = await recover(m, head, cached)
          outcome = 'incremental'
        } catch (error) {
          if (!(error instanceof Invalid)) throw error
          previous = undefined
          position = await recover(m, head)
          outcome = 'fallback'
        }
      }
    } catch (error) {
      // A caller can still display a read-only recording after an Invalid.
      outcome = error instanceof Invalid ? 'invalid' : 'error'
      gameplay?.restored(outcome, 0)
      if (tracingActive()) annotateStep({ outcome })
      throw error
    }
    gameplay?.restored(outcome, performance.now() - started)
    if (tracingActive()) annotateStep({ outcome })
    cache(m, position, previous)
    return position
  }

  async function create(seats: Record<Side, Seat>, title: string, extras: MatchOptions, puzzle?: Puzzle) {
    const { printings: corpPins, ...corp } = seats.corp
    const { printings: runnerPins, ...runner } = seats.runner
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
      seats: { corp, runner },
      printings: {
        ...deckPrintings('corp', corp.deck, corpPins),
        ...deckPrintings('runner', runner.deck, runnerPins),
      },
      memory: {},
      seed: id(),
      ...extras,
    }
    traceMatch(m)
    if (m.lesson) {
      // Preserve the deal even if a later lesson uses the same mission
      // with different cards in hand or on the table.
      m.seed = lessons[m.lesson].seed
      m.setup = lessons[m.lesson].setup
    }
    // Only new anonymous solo games opt in. Older saves keep their existing lifetime.
    const player = seats.corp.owner === 'AI' ? seats.runner : seats.corp
    if (isSolo(m) && player.account === false) m.guestExpiresAt = m.at + guestLifetime
    resumeSoloDifficulty(m)
    // Only the opening reads account preferences. The engine snapshots
    // capture them at each decision, including the first rewind target.
    const timing: InitialTiming = {}
    for (const side of sides) {
      const owner = timingOwner(m, side)
      if (owner) timing[side] = await readTiming(db, owner, side)
    }
    const game = deal(m, puzzle, timing, await choiceKey(m))
    const frame = await add(m, game, { kind: 'opening' })
    observations?.push(metrics => metrics.started(m, frame.corp))
    // Deal the first exercise at the Runner’s turn. Record the setup through
    // the normal move path so replay, rewind and older saves share a timeline.
    for (const step of guidedLesson(m)?.steps ?? []) {
      if (!step.prelude) break
      const side = game.actingSeat
      const action = step.pick(game.project(side))
      if (!action) throw Error('Invalid lesson opening')
      await move(m, side, action.key)
    }
    return m
  }
  function checkTarget(m: Match, to: number, by: Side) {
    const block = rewindRestriction(m)
    check(!block, block)
    check(Number.isSafeInteger(to) && to >= 0 && to < m.head, 'Choose an earlier decision on this timeline')
    check(canRewindTo(m, to, by), 'You can only rewind your own moves since the last reveal or Corp decision.')
  }
  async function rewind(m: Match, to: number, by: Side, count = 1, restart = false) {
    checkTarget(m, to, by)
    // Refuse an incompatible or playback-only target before changing even
    // the in-memory pointer, pending vote, or result on the current match.
    const target = { ...m, head: to, revision: m.revision + 1, branch: m.branch + 1 }
    // Only a rewind of the exact cached head can reuse its direct parent.
    // A fork may have gaps, so follow the link, not the revision number.
    const current = m.version === version ? liveHead(m) : undefined
    const parent = current?.link.parent === to ? current.parent : undefined
    const { game, depth } = await restorePosition(target, undefined, parent)
    Object.assign(m, target, { version, cardPoolVersion: game.cardPoolVersion })
    if (m.rewardCandidates) m.rewardCandidates = m.rewardCandidates.filter(goal => goal.rev <= to)
    if (m.hedgeTurns) m.hedgeTurns = m.hedgeTurns.filter(play => play.rev <= to)
    if (m.responseTurns) m.responseTurns = m.responseTurns.filter(payment => payment.rev <= to)
    if (m.diveSteals) m.diveSteals = m.diveSteals.filter(steal => steal.rev <= to)
    if (m.puzzle) {
      if (to < (m.puzzleOpeningThrough ?? 0)) m.puzzleOpeningThrough = to
      if (restart && to === 0) {
        m.puzzleRestarts = (m.puzzleRestarts ?? 0) + 1
        // Rotate tied replies before restoring the opening checkpoint.
        if (m.puzzlePlan) {
          const previous = m.memory.puzzle?.line ?? m.puzzlePlan.tieBreak
          m.puzzlePlan.tieBreak = (previous + 1) % m.puzzlePlan.scripts.length
        }
      } else m.puzzleRewinds = (m.puzzleRewinds ?? 0) + 1
    }
    // An approval or an opponent's takeback cannot restore the right to
    // undo an earlier decision after seeing their response.
    if (m.rewind || !canRewindFree(m, by, to) || m.freeRewind?.to === to) delete m.freeRewind
    delete m.pendingTiming
    delete m.nextAction
    delete m.opponentMove
    if (m.lesson) {
      m.lessonRepeats = m.lessonRepeats?.filter(rev => rev <= to)
      m.lessonPos = (depth ?? (await timeline(m)).length - 1) - (m.lessonRepeats?.length ?? 0)
    }
    delete m.replayLinks
    delete m.scorecards
    delete m.rewind
    if (!m.room) {
      const { rows } = await db.query(`SELECT d.memory_rev, coalesce(d.memory, source.memory) AS memory
        FROM decisions d LEFT JOIN decisions source ON source.id=d.id AND source.rev=d.memory_rev
        WHERE d.id=$1 AND d.rev=$2`, [m.id, to])
      check(rows[0]?.memory_rev == null || rows[0].memory != null, 'This AI checkpoint is unavailable.')
      // Initial deals and pre-index saves lack observations. Forget them
      // instead of carrying information from the abandoned line forward.
      const memory = rows[0]?.memory ? JSON.parse(rows[0].memory) : {}
      // Older Adaptive checkpoints wrapped the bot and human observer.
      m.memory = memory.adaptive ? memory.bot : memory
    }
    // The target frame may itself contain a prepared response. Clear it
    // on the new branch without changing the recorded position.
    if (m.room && game.preparedSide)
      m.pendingTiming = { side: game.preparedSide, settings: { prepared: 'prepare/cancel' } }
    // Parent revisions only increase. Keep the parent/label index and
    // any frames linked to a submitted bug report on the abandoned line.
    await preserveDecisionCaptions(db, m.id, to)
    await db.query(`UPDATE steps SET frame=''::bytea
      WHERE id=$1 AND rev>$2 AND reported IS NOT TRUE AND octet_length(frame)>0`, [m.id, to])
    await db.query(`UPDATE decisions SET memory=NULL, memory_rev=NULL
      WHERE id=$1 AND rev>$2 AND (memory IS NOT NULL OR memory_rev IS NOT NULL)`, [m.id, to])
    // Reopening invalidates votes on the abandoned result. A puzzle's
    // solve record survives, as does chat at a human table.
    if (m.winner) {
      // First finishes remain counted even if another replica later
      // reopens this result and a different side wins on the new branch.
      if (m.room) await refreshSeatNames(db, [m])
      m.reopened = true
      m.votes = []
      delete m.swapSides
      m.shares = []
      delete m.grantedView
      delete m.replayRevealed
    }
    summarize(m, game)
    resumeSoloDifficulty(m)
    if (m.room) m.lastRewind = { by, count, branch: m.branch, turn: game.turn }
    botErrors.delete(m.id)
    await save(m)
    observations?.push(metrics => metrics.rewound(m))
  }
  // Stop shortcuts at an unexpected payment, reaction or lesson prompt.
  // Never retain an intent to answer a later question.
  async function move(m: Match, s: Side, key: string, plan: BoardPlan = {}): Promise<void> {
    if (plan.archives) check(s === 'runner' && !key.startsWith('next/'))
    if (key.startsWith('next/') || !runnerShortcut(plan)) return moveOne(m, s, key, plan)
    check(s === 'runner')
    await head(m)
    const game = await restore(m)
    const guided = guidedLesson(m)
    if (plan.gripBreak) {
      check(!guided)
      const { cards, subs } = plan.gripBreak
      checkRevision(m.revision + 2 * cards.length + (subs.length ? 1 : 0) - 1)
    }
    for (const step of boardMoves(game, key, plan, !!guided)) {
      checkRevision(m.revision)
      await moveOne(m, s, step.key, step.plan)
      if (plan.archives && !canRecord(m.revision)) break
    }
  }

  async function moveOne(m: Match, s: Side, key: string, plan: BoardPlan = {}): Promise<void> {
    check(!m.rewind || key === 'concede', 'Resolve the pending rewind first')
    if (key === 'undo') {
      if (m.puzzle) {
        const last = (await timeline(m)).findLast((step) => step.side === s)
        check(last, 'No puzzle decision to take back')
        return rewind(m, last.parent, s)
      }
      // Undo only needs the link. Don't rebuild controls for the head
      // we're about to abandon if the live position already matches.
      const prev = liveHead(m)?.link ?? await head(m)
      check(canRewindFree(m, s, prev.parent), 'Undo locked')
      await rewind(m, prev.parent, s)
    } else {
      if (key === 'next/cancel') {
        check(m.nextAction?.side === s && !Object.keys(plan).length, 'No action is waiting.')
        delete m.nextAction
        await save(m)
        return
      }
      let game: Game
      try {
        game = await restore(m)
      } catch (error) {
        if (error instanceof IncompatibleHeist && key === 'concede' && s === 'runner' &&
            !m.winner && !m.room && m.seats.corp.owner === 'AI') return concedeIncompatible(m)
        throw error
      }
      // A shortcut or bot may already have the live controls for this head.
      // Otherwise only the acting seat needs a projection before the move.
      const parent = heads.get(m)?.head
      const before = parent?.rev === m.head && parent.projected
        ? parent.frame[s] : traceSync('game.project', () => game.project(s, false, !!m.room))
      const forget = forgetTurn(key)
      if (forget) check(!Object.keys(plan).length, 'Invalid turn pass')
      const pause = pauseForKey(key)
      const setting = pause && pauseSettings[pause].field
      if (setting === 'reviewPrograms') check(s === 'runner' && !Object.keys(plan).length, 'Invalid install plan')
      const stop = parseStop(key, s)
      const persistent = !!stop || setting === 'manualWindows'
      if (persistent) check(!Object.keys(plan).length, 'That action is unavailable')
      const owner = persistent && timingOwner(m, s)
      const preparing = key.startsWith('prepare/')
      const waiting = m.room && before.decision !== s
      if (preparing) check(waiting && !Object.keys(plan).length, 'That response is unavailable.')
      const cancelPlan = m.nextAction?.side === s && (key === 'hold' || key === 'windows' || stop?.name === 'response')
      if (forget || waiting && (setting || preparing || (stop && before.stops))) {
        // Coalesce private off-turn settings. They cannot invalidate the
        // other seat's menu, reset undo, or exhaust the recording limit.
        const live = liveTiming(m, before)
        if (preparing) check(key === 'prepare/cancel' ? live.prepared :
          live.prepare?.actions.some(a => a.key === key), 'That response is unavailable.')
        if (stop) check(timingMode(live, stop.name) !== stop.mode, 'That timing policy is already selected.')
        const timing = m.pendingTiming ??= { side: rival(before.decision), settings: {} }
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
        else if ((setting === 'holding' || setting === 'manualWindows' || (stop && Object.hasOwn(stops, stop.name))) &&
            (settings.prepared || before.prepared))
          settings.prepared = 'prepare/cancel'
        if (stop) {
          settings.stops = { ...live.stops, [stop.name]: stop.mode }
          if (stop.name === 'payment') settings.manualFunding = false
        } else if (setting === 'manualFunding') Object.assign(settings, toggleFunding(live))
        else if (setting) settings[setting] = !live[setting]
        await save(m)
        if (owner) await saveTiming(db, owner, s, stop ?? { manualWindows: !!settings.manualWindows })
        return
      }
      // A plan sends an ordinary pass. The private intent is neither an
      // engine decision nor a replay move. Only a subsequent play is recorded.
      if (key.startsWith('next/')) {
        const action = before.nextActions?.find(a => a.key === key)
        const pass = before.actions.find(a => a.kind === 'continue')
        check(action && pass && !m.nextAction && !guidedLesson(m) && !m.puzzle &&
          !plan.breakPlan && !plan.fundingPlan && !plan.pickKeys && !plan.orderKeys && !plan.passOnApproach && !plan.keepTurnPass,
          'That next action is unavailable.')
        if (plan.runServer || plan.iceHost || plan.rigHost) checkTargetCard(action, plan)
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
          setting ||
          (m.room && before.responses && (key === 'respond' || before.responses.some(a => a.key === key))) ||
          (before.stops && stop) ||
          before.actions.some((a) => a.key === key),
        game.reissuedMenu ? 'This choice changed after an update. Refresh the board and choose again.' : 'That action is unavailable',
        'unavailable_action',
      )
      const pos = m.lessonPos ?? 0
      const guided = key !== 'concede' && guidedLesson(m)
      const step = guided ? lessonStep(m, before) : undefined
      const lessonMove = step && before.actions.find(a => a.key === key)
      if (step?.alternatives?.includes(key) && lessonMove?.breakQuote)
        check(!!plan.breakPlan, 'Select subroutines to break')
      if (step?.key === key && step.keep) check(
        plan.discards && !missingKeeps(before[s].hand, plan.discards, step.keep).length,
        'Keep at least one of each breaker named in this lesson',
      )
      if (m.pendingTiming) game.applyTiming(m.pendingTiming)
      const mode = game.playbackMode(s, key)
      resumeDive(m, game)
      const result = traceSync('game.apply', () => game.apply(s, key, plan))
      if (key === 'concede') delete m.rewind
      const playbackMove = resolvedMove(playedMove(privateBoard(before, s), key, plan, s, mode), result)
      const queued = m.nextAction
      const next = queued && before.window === 'response' && before.actions.some(a => a.key === key && a.kind === 'continue')
        ? game.afterClickPass(queued.side, queued.quote, queued.plan) : undefined
      const preference = stop || setting
      if (cancelPlan || (!preference && next !== 'waiting'))
        delete m.nextAction
      delete m.pendingTiming
      if (guided) {
        if (key !== step?.key && !step?.alternatives?.includes(key)) m.unguided = true
        else if (step?.practice && (
          (plan.breakPlan && game.run?.phase === 'encounter-ice') ||
          (lessonMove && guided.steps[pos].repeatOn?.includes(lessonMove.kind))
        ))
          (m.lessonRepeats ??= []).push(m.revision + 1)
        else m.lessonPos = pos + 1
      }
      // Off-turn metadata and inspection must keep the original build.
      m.version = version
      m.revision++
      const frame = await add(m, game, playbackMove, {
        turn: before.turn, phase: before.phase,
        caption: result === 'deferred' ? undefined : extraCaption(playbackMove, before, key, plan),
      }, before)
      if (owner) await saveTiming(db, owner, s, stop ?? { manualWindows: game.manualWindows[s] })
      observations?.push(metrics => metrics.moved(m, before, frame[s], before.actions.some(a => a.key === key)))
      if (queued && next && next !== 'waiting') {
        // An optional follow-up must never roll back the opponent's pass.
        const { runServer, iceHost, rigHost } = queued.plan
        const last = m.revision + (runServer || iceHost || rigHost ? 1 : 0)
        if (canRecord(last)) await move(m, queued.side, next, queued.plan)
      }
    }
  }

  async function requestRewind(m: Match, s: Side, to: number, restart = false) {
    check(!m.rewind, 'Resolve the pending rewind first')
    checkTarget(m, to, s)
    const path = await timeline(m)
    const target = path.find((d) => d.parent === to)
    check(target, 'Choose an earlier decision on this timeline')
    const back = path.length - path.indexOf(target)
    if (canRewindFree(m, s, to)) return rewind(m, to, s, back, restart)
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
    } else await rewind(m, to, s, back, restart)
  }
  async function answerRewind(m: Match, s: Side, proposal: string, agree: boolean) {
    check(m.rewind && m.rewind.proposal === proposal, 'That request is no longer pending')
    check(typeof agree === 'boolean')
    if (agree) {
      check(m.rewind.by !== s, 'Only the other player can approve a rewind')
      const { by, to, count } = m.rewind
      await rewind(m, to, by, count)
    } else {
      delete m.rewind
      m.revision++
      await save(m)
    }
  }
  return {
    get, save, saveRoom, deleteRoom, archive, latestHeist, listRooms, spectatorRoom, portraits: livePortraits(db),
    selectCardAnimations: (owner: string, value: unknown) => selectCardAnimations(db, owner, value),
    readEdition: (owner: string, id: string, key: unknown) => readEdition(db, owner, id, key, true),
    recordEdition: (match: string, edition: Edition) => recordEdition(db, match, edition),
    getPuzzle: (id: string) => getPuzzle(db, id), puzzleAttempt,
    head, publication, read, write, create, move, release,
    matchLog, logPage, history, replay, playback, requestRewind, answerRewind, botErrors,
  }
}
