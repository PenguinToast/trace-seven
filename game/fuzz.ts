/** Legal Open NSG deck and move sampler. A seed can be repeated with
 * node --experimental-strip-types fuzz.ts 1 SEED for a given pack. */
import { cards, validate, type Deck } from './catalog.ts'
import { supported } from './registry.ts'
import { Match } from './engine.ts'
import { choose, recommend, type Memory } from './ai.ts'
import type { View, Action, Side, ResourceChange } from './types.ts'
import { strict as assert } from 'node:assert'
import { existsSync } from 'node:fs'
import { resolve } from 'node:path'
import { pathToFileURL } from 'node:url'
import { playedMove, type PlaybackMove } from './engine/playbackMove.ts'
import { packBoard, playbackWriter, restorePlayback, visibleMove } from './engine/playback.ts'
import { sameJSON } from './engine/playbackDelta.ts'
import { archiveBase, archiveStep, expandArchive, readStored, verifyPosition, type ArchiveBase } from './server/boardStorage.ts'
import { restorePosition } from './server/recording.ts'
import { captureEngine } from './engine/restore/engineState.ts'
import type { Match as SavedMatch } from './server/model.ts'

// Optional differential check against a trusted local copy of game/.
// Both engines receive exactly the same decks, preferences and moves.
const reference: typeof Match | undefined = process.env.REFERENCE_GAME
  ? (await import(pathToFileURL(resolve(process.env.REFERENCE_GAME, 'engine.ts')).href)).Match
  : undefined
if (process.env.REFERENCE_GAME && (!reference || reference === Match))
  throw Error('REFERENCE_GAME must contain a separate engine')

// Older comparison checkouts kept the same codec in the server directory.
let priorCapture: typeof captureEngine | undefined
if (process.env.REFERENCE_GAME) {
  const codec = resolve(process.env.REFERENCE_GAME, 'engine/restore/engineState.ts')
  const path = existsSync(codec) ? codec : resolve(process.env.REFERENCE_GAME, 'server/engineState.ts')
  priorCapture = (await import(pathToFileURL(path).href)).captureEngine
}

// Both pilots get the same seat view and, on Hard, the same starting list.
const bot = process.env.BOT
const difficulty = bot === 'easy' || bot === 'medium' ? bot : 'hard'
const policy: typeof import('./ai.ts') | undefined = process.env.REFERENCE_AI
  ? await import(pathToFileURL(resolve(process.env.REFERENCE_AI, 'ai.ts')).href)
  : undefined
if (policy && (!bot || !policy.choose || policy.choose === choose))
  throw Error('REFERENCE_AI requires BOT and a separate AI implementation')

function compare(actual: Match, expected: Match) {
  assert.deepEqual(actual.menu(), expected.menu())
  const frame = actual.frame()
  assert.deepEqual(frame, expected.frame())
  if (!actual.winner) {
    const { boards } = archiveBase(frame, 0)
    assert.ok(sameJSON(captureEngine(actual, boards), priorCapture!(expected, boards)), 'Private state diverged from reference')
  }
}

const pool = Object.values(cards).filter((c) => supported.has(c.id) && c.formats.includes('open'))
const identityPool = pool.filter((c) => c.type === 'identity')
const count = Number(process.argv[2] ?? 1200),
  first = Number(process.argv[3] ?? 1)
if (!Number.isSafeInteger(count) || count < 1 || !Number.isSafeInteger(first) || first < 1)
  throw Error('Expected a positive count and seed')
let rng = 0
function random() {
  rng ^= rng << 13
  rng ^= rng >>> 17
  rng ^= rng << 5
  return (rng >>> 0) / 4294967296
}
function one<T>(a: T[]): T {
  return a[Math.floor(random() * a.length)]
}
function sampledDeck(side: Side): Deck {
  for (let retry = 0; retry < 100; retry++) {
    const identity = one(identityPool.filter((id) => id.side === side))
    const d: Deck = { identity: identity.id, side, name: 'Simulation', format: 'open', cards: {} }
    const singleton = d.identity.startsWith('ampere_') || d.identity.startsWith('nova_')
    const options = pool.filter(
      (c) =>
        c.side === side &&
        c.type !== 'identity' &&
        (c.faction === identity.faction || c.influence !== null || singleton),
    )
    const target = Math.max(40, identity.minSize)
    const points = side === 'runner' ? 0 : 2 * Math.floor(target / 5) + 2
    const agendaCount: Record<string, number> = {}
    let used = 0,
      scoring = 0
    for (let i = 0; i < target; i++) {
      const eligible = options.filter(
        (c) =>
          (d.cards[c.id] ?? 0) < (singleton ? 1 : c.copies) &&
          (c.faction === identity.faction || used + (c.influence ?? 0) <= (identity.limit ?? Infinity)) &&
          (scoring >= points
            ? c.type !== 'agenda'
            : c.type === 'agenda' &&
              (c.points ?? 0) + scoring <= points + 1 &&
              (!singleton || c.influence !== null || (agendaCount[c.faction] ?? 0) < 2)),
      )
      if (!eligible.length) break
      const c = one(eligible)
      d.cards[c.id] = (d.cards[c.id] ?? 0) + 1
      if (c.type === 'agenda') {
        scoring += c.points ?? 0
        agendaCount[c.faction] = (agendaCount[c.faction] ?? 0) + 1
      }
      if (c.faction !== identity.faction) used += c.influence ?? 0
    }
    if (!validate(d).length) return d
  }
  throw Error('Could not assemble a legal deck')
}

// Sample kinds before targets so numerous install destinations do not drown
// out funding, advancing an agenda or breaching a central server.
function sample(v: View): Action {
  const actions = v.actions
  if (actions.length === 1) return actions[0]
  if (random() < 0.2) return one(actions)
  const choices = actions.filter((a) => a.kind === 'choice' || a.kind === 'select')
  if (choices.length) {
    const keep = choices.find(a => a.pickPurpose === 'replace' && a.mode === 'decline')
    if (keep) return keep
    return one(choices)
  }
  const weight: Record<string, number> = {
    score: 20,
    continue: 4,
    'jack-out': 0.35,
    ability: 2,
    rez: 5,
    draw: v[v.side].hand.length < 3 ? 3 : 1,
    credit: v[v.side].credits < 6 ? 6 : 1,
    play: 5,
    run: 4,
    advance: 3,
    'dynamic-ability': 8,
    'end-turn': 3,
    purge: 0.3,
  }
  const kinds = [...new Set(actions.map((a) => a.kind))]
  let n = random() * kinds.reduce((total, key) => total + (weight[key] ?? 1), 0)
  for (const key of kinds) {
    n -= weight[key] ?? 1
    if (n < 0) return one(actions.filter((a) => a.kind === key))
  }
  return one(actions)
}

// Audit against the canonical board so credits on a resolving event
// aren't counted twice as both stored and available during a run.
type Balance = Record<ResourceChange['kind'], number>
const receipts: Balance = { credits: 0, tags: 0, badPub: 0, runCredits: 0, storedCredits: 0 }
const kinds = Object.keys(receipts) as (keyof Balance)[]
function balance(g: Match, side: Side): Balance {
  const pl = g[side]
  let storedCredits = pl.identity.counters.credit || 0
  for (const zone of [g.installed(side), pl.scored, pl.other])
    for (const p of zone) storedCredits += p.counters.credit || 0
  return {
    credits: pl.credits, tags: pl.tags, badPub: pl.badPub, storedCredits,
    runCredits: side === 'runner' ? g.run?.credits ?? 0 : 0,
  }
}

function checkResources(g: Match, totals: Record<Side, Balance>) {
  for (const r of g.resources.project('omni') ?? []) {
    assert.ok(r.source && r.source !== 'Card ability', 'Unattributed resource change')
    assert.ok(Number.isSafeInteger(r.amount) && r.amount !== 0)
    receipts[r.kind]++
    totals[r.side][r.kind] += r.amount
  }
  for (const side of ['runner', 'corp'] as const) {
    const actual = balance(g, side)
    for (const k of kinds)
      if (totals[side][k] !== actual[k]) assert.equal(totals[side][k], actual[k], side + ' ' + k)
  }
}

const used = new Set<string>()
let errors = 0,
  decisions = 0,
  replays = 0,
  playbackFrames = 0,
  corpWins = 0,
  runnerWins = 0
const since = performance.now()
for (let i = first; i < first + count; i++) {
  rng = i
  random()
  random()
  const seed = 'fuzz-' + i,
    corp = sampledDeck('corp'),
    runner = sampledDeck('runner')
  const history: Action[] = []
  const agents: Record<Side, Memory> = { corp: {}, runner: {} }
  const referenceAgents: Record<Side, Memory> = { corp: {}, runner: {} }
  let latest: View | undefined
  const restore = (Engine = Match) => {
    const m = new Engine(seed, corp, runner)
    if (process.env.WINDOWS) {
      m.apply('runner', 'windows')
      m.apply('corp', 'windows')
    }
    if (process.env.MANUAL) {
      m.apply('runner', 'funding')
      m.apply('corp', 'funding')
    }
    return m
  }
  try {
    const m = restore()
    // Exercise cold recovery on every twentieth seed, or on every seed
    // when explicitly requested. Uninterrupted play is the oracle.
    let recovered = process.env.CHECK_CONTINUATIONS || process.env.REORDER_MENU || i % 20 === 0 ? restore() : undefined
    // Exercise a different export perspective on each seed. The oracle is
    // uninterrupted live play, independent of the saved boards and moves.
    const perspective = (['corp', 'runner', 'omni'] as const)[i % 3]
    const writer = recovered && playbackWriter({ version: 'fuzz', perspective, branch: 0 })
    const expected: { board: ReturnType<typeof packBoard>; move: PlaybackMove }[] = []
    let base: ArchiveBase | undefined
    let move: PlaybackMove = { kind: 'opening' }
    function archive(game: Match) {
      const rev = history.length
      const { bytes } = archiveStep({ frame: game.frame(), menu: game.menu() }, move, rev, base, game)
      const stored = readStored(bytes)
      base = expandArchive(stored, rev, base)
      verifyPosition(base, stored)
      const frame = m.frame()
      assert.ok(sameJSON(frame, game.frame()), 'Cold successor frame diverged at ' + rev)
      if (!m.winner) {
        assert.deepEqual(m.menu(), game.menu())
        assert.ok(sameJSON(captureEngine(m, base.boards), base.state.engine), 'Cold successor state diverged at ' + rev)
      }
      writer!.append(stored.playback, () => base!.boards[perspective]!)
      expected.push({ board: packBoard(m.project(perspective, perspective === 'omni')), move: visibleMove(move, perspective) })
      return base
    }
    const match: SavedMatch = {
      id: seed, title: seed, seed, version: 'fuzz', at: 0, head: 0, revision: 0, branch: 0,
      shares: [], votes: [], memory: {},
      seats: {
        corp: { owner: 'c', name: 'Corp', ready: true, deck: corp },
        runner: { owner: 'r', name: 'Runner', ready: true, deck: runner },
      },
    }
    const totals = { corp: balance(m, 'corp'), runner: balance(m, 'runner') }
    const before = reference && restore(reference)
    if (before) compare(m, before)
    used.add(corp.identity)
    used.add(runner.identity)
    while (!m.winner) {
      const c = m.project('corp'),
        r = m.project('runner')
      const v = c.decision === 'corp' ? c : r
      latest = v
      // CR 7.4. Already accessed cards in HQ are public for this breach only.
      assert.ok(
        r.corp.hand.every(
          (f) =>
            !f.id ||
            (m.run?.flags['breaching:hq'] &&
              m.run.flags['seenHQ:' + f.uid] > 0 &&
              m.run.flags['seenHQ:' + f.uid] === m.flags['breach:hq']),
        ),
      )
      assert.ok(c.runner.hand.every((f) => !f.id))
      assert.equal((v === r ? c : r).actions.length, 0)
      if (v.window && v.phase !== 'action')
        assert.ok(v.actions.every((a) => !['credit', 'play', 'advance', 'run'].includes(a.kind)))
      assert.ok(c.corp.credits >= 0 && r.runner.credits >= 0)
      for (const p of [c.corp, r.runner]) {
        assert.ok(Number.isFinite(p.credits) && Number.isFinite(p.clicks) && Number.isFinite(p.points))
      }
      for (const p of m.installed('runner')) {
        if (p.host)
          assert.equal(p.host.zone, 'installed', p.card.title + ' is orphaned from ' + p.host.card.title)
        assert.ok(Object.values(p.counters).every(Number.isFinite), p.card.title + ' has invalid counters')
      }
      assert.ok(v.actions.length)
      assert.ok(history.length < 2000, 'Possible stall')
      const list = difficulty === 'hard' ? (v.side === 'corp' ? runner : corp).cards : undefined
      const key = bot ? choose(v, difficulty, agents[v.side], list) : ''
      if (policy) {
        assert.equal(key, policy.choose(v, difficulty, referenceAgents[v.side], list))
        assert.deepEqual(agents[v.side], referenceAgents[v.side])
        assert.deepEqual(recommend(v), policy.recommend(v))
      }
      const a = key ? v.actions.find((o) => o.key === key)! : sample(v)
      if (a.id) used.add(a.id)
      if (v.focus?.id) used.add(v.focus.id)
      if (recovered) {
        const base = archive(recovered)
        move = playedMove(v, a.key, {}, v.side, m.playbackMode(v.side, a.key))
        const resumed = restorePosition(base, match)
        // A valid menu can mask a lost reaction, payment or shared
        // installation. Include references outside the active resolution.
        const encoded = captureEngine(resumed, base.boards)
        assert.ok(sameJSON(encoded, base.state.engine), 'Changed saved position on restore')
        assert.deepEqual(m.menu(), resumed.menu())
        assert.ok(sameJSON(m.frame(), resumed.frame()), 'Private frame diverged on restore')
        recovered = resumed
      }
      m.apply(v.side, a.key)
      // The seat chose from the original menu. Its signed key must still
      // select that action if the recovered menu is presented differently.
      if (recovered && process.env.REORDER_MENU) recovered['current'].options.reverse()
      recovered?.apply(v.side, a.key)
      history.push(a)
      checkResources(m, totals)
      if (before) {
        before.apply(v.side, a.key)
        compare(m, before)
      }
      decisions++
    }
    if (writer && recovered) {
      archive(recovered) // The terminal move has no subsequent decision.
      const tape = restorePlayback(JSON.parse(JSON.stringify(writer.tape)))
      assert.equal(tape.views.length, expected.length)
      for (const [j, { board, move }] of expected.entries()) {
        assert.ok(sameJSON(tape.moves![j], move), 'Playback move diverged at ' + j)
        assert.ok(sameJSON(packBoard(tape.views[j]), board), 'Playback board diverged at ' + j)
      }
      playbackFrames += tape.views.length
      replays++
    }
    if (m.winner === 'runner') runnerWins++
    else corpWins++
  } catch (err) {
    console.error(seed, corp.identity, runner.identity, err)
    console.error(
      'Choices',
      history.slice(-8).map(a => a.label),
      'Prompt',
      latest?.prompt,
      'Log',
      latest?.log.slice(-6),
    )
    errors++
    if (errors >= 12) break
  }
}
console.log({
  decisions,
  replays,
  playbackFrames,
  corpWins,
  runnerWins,
  errors,
  observed: used.size,
  receipts,
  ms: Math.round(performance.now() - since),
})
if (errors) process.exitCode = 1
