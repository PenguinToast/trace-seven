import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import test, { type TestContext } from 'node:test'
import { deflateSync, inflateSync } from 'node:zlib'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { Match as Engine } from '../../engine.ts'
import { cardName, english, labeled, msg } from '../../engine/messages.ts'
import type { ReplayInput } from '../../engine/replay.ts'
import type { Allocation } from '../../engine/payments.ts'
import { backfillPlayback } from '../../server/backfillPlayback.ts'
import { expandArchive, isStored, offerFingerprint, readRecordings, readStored, verifyPosition, type ArchiveBase } from '../../server/boardStorage.ts'
import { checkSaves } from '../../server/checkSaves.ts'
import { historicalMove } from '../../server/historicalMove.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Match } from '../../server/model.ts'
import { promoteReplays } from '../../server/promoteReplays.ts'
import { restoreLegacyOrder } from '../../server/legacy/recording.ts'
import { decode, restoreGame, type Step } from '../../server/recording.ts'
import { registerRecordingReader } from '../../server/recordingRollout.ts'
import { gameSchema } from '../../server/schema.ts'
import { encode, getV2Head, legacyOffer, legacyWriter, withHistoricalResolution } from './legacyRecording.ts'
import { trackStepWrites } from './stepWrites.ts'
import { testDB } from './testServer.ts'
import { add, fixture, put, run } from '../rulings/rigCases.ts'

async function archive(t: TestContext) {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Playback history', { level: 1, seed: 'playback-archive' })
  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  const historical = () => getV2Head(db, game.id, game.head)
  return { db, url, store, game, steps, historical, drain }
}

test('a v2 match stays on the old writer until backfill commits, even after older replicas drain', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const lease = "SELECT pg_advisory_lock_shared(hashtext('netrunner'), hashtext(current_schema()))"
  const old = new pg.Client({ connectionString: url })
  const peer = new pg.Client({ connectionString: url })
  await old.connect()
  await peer.connect()
  t.after(async () => { await Promise.all([old.end(), peer.end()]) })
  await old.query(lease)
  for (const client of [db, peer]) {
    await registerRecordingReader(client)
    await client.query(lease)
  }
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'player', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Rollout', { level: 1, seed: 'overlap' })
  const frames = async () => (await db.query<Step>('SELECT frame FROM steps WHERE id=$1 ORDER BY rev', [game.id])).rows
  await store.move(game, 'corp', 'hold')
  for (const { frame } of await frames()) assert.equal(JSON.parse(inflateSync(frame).toString()).formatVersion, 2)
  await assert.rejects(backfillPlayback(peer, { apply: true }), /Drain older/)
  await old.query('SELECT pg_advisory_unlock_all()')
  await store.move(game, 'corp', 'hold')
  for (const { frame } of await frames()) assert.equal(JSON.parse(inflateSync(frame).toString()).formatVersion, 2)
  assert.equal((await backfillPlayback(peer, { apply: true })).updated, 3)
  const migrated = await frames()
  await store.move(game, 'corp', 'concede')
  const after = await frames()
  assert.deepEqual(after.slice(0, -1), migrated)
  for (const row of after) assert.ok('delta' in readStored(row.frame))
  assert.equal(readStored(after.at(-1)!.frame).base, 2)
  assert.equal((await backfillPlayback(peer)).needsBackfill, 0)
})

async function interrupted(t: TestContext, print: 'tyr' | 'konjin' | 'self_modifying_code') {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const ice = print === 'konjin' ? print : 'tyr'
  const m = await store.create({
    corp: { owner: 'c', name: 'Corp', ready: true, deck: {
      ...decks['starter-corp'], cards: { [ice]: 10, hedge_fund: 10 },
    } },
    runner: { owner: 'r', name: 'Runner', ready: true, deck: {
      ...decks['starter-runner'], cards: { mantle: 10, self_modifying_code: 10 },
    } },
  }, 'Interrupted cost', { level: 1, seed: 'payment-1' })
  const end = {
    tyr: ['run', 'rez', 'continue'],
    konjin: ['run', 'rez'],
    self_modifying_code: ['play/self_modifying_code', 'funding', 'ability/self_modifying_code'],
  }[print]
  for (const cmd of ['keep', 'keep', 'play/hedge_fund', 'play/' + ice, 'credit', 'end-turn', 'play/mantle', 'play/mantle', ...end]) {
    const { frame } = await store.head(m)
    const side = frame.corp.decision
    const [kind, id] = cmd.split('/')
    const action = frame[side].actions.find(a => a.kind === kind && (!id || a.id === id) && (!a.server || a.server === 'hq'))
    assert.ok(action || kind === 'funding', cmd)
    await store.move(m, side, action?.key ?? kind)
  }
  await drain()
  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  return { m, db, url, steps, store }
}

test('converting a sealed zero bid preserves seat privacy and resumes at the Runner bid', async t => {
  const { m, db, steps, store } = await interrupted(t, 'konjin')
  const bid = (await store.head(m)).frame.corp.actions.find(a => a.mode === 0)!
  await store.move(m, 'corp', bid.key)
  const before = (await store.head(m)).frame.runner
  const legacy = await steps()
  assert.ok(!isStored(legacy.at(-1)!.frame))
  const playback = async (seat: 'corp' | 'runner') =>
    (await store.playback({ ...m, winner: 'corp' }, seat, seat)).steps.at(-1)!.move
  const actor = await playback('corp')
  assert.equal(actor.kind, 'bid')
  assert.equal(actor.credits, 0)
  assert.deepEqual(await playback('runner'), { kind: 'private', actor: 'corp' })
  assert.equal((await backfillPlayback(db, { apply: true })).updated, legacy.length)
  assert.equal((await backfillPlayback(db, { apply: true })).updated, 0)
  assert.deepEqual(await playback('corp'), actor)
  assert.deepEqual(await playback('runner'), { kind: 'private', actor: 'corp' })
  const cold = matchStore(db)
  const game = await cold.get('matches', m.id)
  const handoff = (await cold.displayHead(game)).frame.runner
  assert.deepEqual(handoff.actions, before.actions)
  await cold.move(game, 'runner', handoff.actions.find(a => a.mode === 1)!.key)
  const after = (await cold.head(game)).frame.runner
  assert.deepEqual(after.events?.flatMap(e => e.kind === 'psi' ? [[e.corp, e.runner]] : []), [[0, 1]])
  assert.equal(after.runner.credits, before.runner.credits - 1)
})

test('cold conversion and preflight allow a rewind into Týr after the game ends', async t => {
  const { m, db, url, steps, store } = await interrupted(t, 'tyr')
  const target = m.head
  const before = (await store.head(m)).frame.corp
  await store.move(m, 'corp', 'concede')
  const run = (...args: string[]) => JSON.parse(execFileSync('bun', ['--no-env-file', '--no-install', ...args],
    { env: { ...process.env, DATABASE_URL: url }, encoding: 'utf8' }))
  // Load storage before the game in a fresh process. The production CLI
  // selects public, so use the same converter on our disposable schema.
  const converted = run('-e', `
    await import('./server/positionLinks.ts')
    const { backfillPlayback } = await import('./server/backfillPlayback.ts')
    const { default: pg } = await import('pg')
    const db = new pg.Client({ connectionString: process.env.DATABASE_URL })
    await db.connect()
    try { console.log(JSON.stringify(await backfillPlayback(db, { apply: true }))) }
    finally { await db.end() }
  `)
  assert.equal(converted.invalid + converted.playbackOnly, 0)
  assert.equal(converted.updated, (await steps()).length)
  assert.deepEqual(run('server/checkSaves.ts'), { unchanged: 1, refreshed: 0, blocked: 0 })
  const current = matchStore(db)
  const game = await current.get('matches', m.id)
  await current.requestRewind(game, 'corp', target)
  const offer = (await current.displayHead(game)).frame.corp
  assert.deepEqual(offer.actions, before.actions)
  await current.move(game, 'corp', offer.actions[0].key)
  const after = (await current.head(game)).frame.corp
  assert.equal(after.corp.credits, before.corp.credits + 3)
  assert.deepEqual(after.rig.map(card => card.uid), [before.actions[1].card])
})

test('a warm v2 writer rejects a contradictory cost before committing the next assignment', async t => {
  const { m, store, steps } = await interrupted(t, 'self_modifying_code')
  const before = await steps()
  const first = (await store.head(m)).frame.runner.actions.find(a => a.mode === 1)!
  const read = Engine.prototype.decisionState
  const damaged = t.mock.method(Engine.prototype, 'decisionState', function(this: Engine) {
    const position = read.call(this)
    if (position.choice.choose === 'funding-source' && (position.selection as Allocation).assigned.length === 1)
      Object.assign(position.active.at(-1)!.state, { cost: 'trash' })
    return position
  })
  const pay = () => store.write(async () => store.move(await store.get('matches', m.id), 'runner', first.key))
  try { await assert.rejects(pay(), /self_modifying_code|interruption/) } finally { damaged.mock.restore() }
  assert.deepEqual(await steps(), before)
  assert.equal((await store.get('matches', m.id)).head, m.head)
  // The same worker must discard the failed engine and accept the same
  // action once. A leaked decisions row would also break this retry.
  await pay()
  const after = await steps()
  assert.equal(after.length, before.length + 1)
  assert.equal(decode(after.at(-1)!).frame.runner.funding!.sources[0].assigned, 1)
})

test('legacy funding preserves the exact copy and zero assignment when credit sources change order', async t => {
  const { db, m, steps, store } = await interrupted(t, 'self_modifying_code')
  const funding = (await store.head(m)).frame.runner
  const first = m.head
  const zero = funding.actions.find(a => a.mode === 0)!
  await store.move(m, 'runner', zero.key)
  const partial = (await store.head(m)).frame.runner
  const second = m.head
  assert.equal(partial.funding!.sources[0].assigned, 0)
  assert.notEqual(funding.focus!.uid, partial.focus!.uid)
  const original = Engine.prototype.activeCards
  t.mock.method(Engine.prototype, 'activeCards', function(this: Engine, ...args: Parameters<typeof original>) {
    return original.apply(this, args).reverse()
  })
  assert.deepEqual(await checkSaves(db), { unchanged: 1, refreshed: 0, blocked: 0 })
  const old = matchStore(db)
  const head = await old.get('matches', m.id)
  await old.move(head, 'runner', partial.actions.find(a => a.mode === 1)!.key)
  const paid = (await old.head(head)).frame.runner
  assert.equal(paid.runner.credits, funding.runner.credits - 1)
  assert.equal((await backfillPlayback(db, { apply: true })).updated, (await steps()).length)
  assert.equal((await backfillPlayback(db)).invalid, 0)
  const current = matchStore(db)
  const game = await current.get('matches', m.id)
  assert.deepEqual((await current.displayHead(game)).frame.runner.actions, paid.actions)
  for (const [to, view] of [[second, partial], [first, funding]] as const) {
    await current.requestRewind(game, 'runner', to)
    const now = (await current.displayHead(game)).frame.runner
    assert.deepEqual(JSON.parse(JSON.stringify(now.funding)), view.funding)
    assert.equal(now.focus!.uid, view.focus!.uid)
    assert.deepEqual(JSON.parse(JSON.stringify(now.actions)), view.actions)
  }
})

test('legacy prevention uses only the recorded copies in their original order', () => {
  // Synthetic duplicate. The prevention hardware is unique in legal decks.
  const game = fixture()
  const shield = put(game, 'airbladex_jsrf_ed')
  const copy = add(game, shield.id)
  game.runner.hand.shift()
  Object.assign(copy, { zone: 'installed', installed: game.serial, faceup: true, counters: { power: 2 } })
  game.rig.push(copy)
  add(game, 'sure_gamble')
  run(game)
  const step = game.damage(1).next()
  assert.ok(!step.done)
  Reflect.set(game, 'current', step.value)
  game.transcript.endStep()
  const original = game.frame(false)
  const reversed = structuredClone(original)
  reversed.runner.actions.reverse()
  restoreLegacyOrder(game, reversed)
  assert.deepEqual(game.project('runner').actions.map(a => a.card), [copy.uid, shield.uid])
  restoreLegacyOrder(game, original)
  assert.deepEqual(game.project('runner').actions, original.runner.actions)
  reversed.runner.actions[0].card = shield.uid
  assert.throws(() => restoreLegacyOrder(game, reversed))
})

for (const print of ['tyr', 'self_modifying_code'] as const)
  test('historical ' + print + ' must have one consistent owner before a move, conversion or rerun', async t => {
    const { m, db, steps } = await interrupted(t, print)
    const old = await steps()
    const { frame } = decode(old.at(-1)!)
    const side = frame.corp.decision
    const [first, second] = frame[side].actions
    assert.equal(side, print === 'tyr' ? 'corp' : 'runner')
    assert.ok(first && second)
    async function blocked() {
      const before = await steps()
      assert.equal((await checkSaves(db)).blocked, 1)
      const result = await backfillPlayback(db, { apply: true })
      assert.equal(result.invalid, 1)
      assert.equal(result.updated + result.playbackOnly, 0)
      const lookup = new Map(before.map(row => [row.rev, row]))
      await assert.rejects(restoreGame(m, before, async () => lookup), /reproduce|cannot resume/)
      const cold = matchStore(db)
      const fresh = await cold.get('matches', m.id)
      await assert.rejects(cold.write(() => cold.move(fresh, side, first.key)), /reproduce|cannot resume|choose again/)
      assert.equal((await cold.get('matches', m.id)).head, m.head)
      assert.deepEqual(await steps(), before)
    }
    // The old format saved no private progress. Inject a faulty reconstruction
    // at the actual interruption without changing a byte of the recorded match.
    const read = Engine.prototype.decisionState
    const faults = print === 'tyr'
      ? ['missing', 'duplicate', 'optional', 'foreign'] as const
      : ['trash', 'missing-root', 'causedBy', 'stealFee'] as const
    for (const fault of faults) {
      const bad = t.mock.method(Engine.prototype, 'decisionState', function(this: Engine) {
        const position = read.call(this)
        const owner = position.active.at(-1)
        if (!owner || !('card' in owner.owner) || owner.owner.card !== print) return position
        if (fault === 'optional') return { ...position, selection: { ...position.selection, optional: true } }
        if (fault === 'foreign') return { ...position, choice: { card: 'ballista', choose: 'trash-runner-card' } }
        if (fault === 'causedBy' || fault === 'stealFee') {
          const selection = position.selection as Allocation
          const payment = { ...selection.payment, [fault]: fault === 'causedBy' ? 'corp' : true }
          return { ...position, selection: { ...selection, payment } }
        }
        const active = position.active.slice()
        if (fault === 'missing-root') active.shift()
        else if (fault === 'missing') active.pop()
        else if (fault === 'duplicate') active.push(owner)
        else active[active.length - 1] = { ...owner, state: { ...owner.state, cost: 'trash' } }
        return { ...position, active }
      })
      try { await blocked() } finally { bad.mock.restore() }
    }
    assert.equal((await backfillPlayback(db, { apply: true })).updated, old.length)
    const archive = await steps()
    let prior: ArchiveBase | undefined
    for (const row of archive.slice(0, -1)) prior = expandArchive(readStored(row.frame), row.rev, prior)
    const head = archive.at(-1)!
    const replace = (bytes: Uint8Array) => db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [m.id, m.head, bytes])
    // A second copy of an otherwise correct inferred fact on the wire is
    // also invalid, even when it agrees with today's rule.
    for (const fault of print === 'tyr' ? faults : [...faults, 'credits']) {
      const changed = withHistoricalResolution(head, prior, resolution => {
        const { active, selection } = resolution
        const owner = active!.at(-1)!
        assert.ok('card' in owner && owner.card === print)
        if (fault === 'optional') selection!.optional = true
        else if (fault === 'foreign') resolution.choice = { card: 'ballista', choose: 'trash-runner-card' }
        else if (fault === 'causedBy' || fault === 'stealFee') selection!.payment[fault] = fault === 'causedBy' ? 'corp' : true
        else if (fault === 'missing-root') active!.shift()
        else if (fault === 'missing') active!.pop()
        else if (fault === 'duplicate') active!.push({ ...owner })
        else owner.progress = { ...owner.progress, cost: fault }
      })
      await replace(changed.bytes)
      await blocked()
    }
    await replace(head.frame)
    assert.equal((await checkSaves(db)).blocked, 0)
    assert.equal((await backfillPlayback(db)).invalid, 0)
    const cold = matchStore(db)
    const current = await cold.get('matches', m.id)
    await cold.move(current, side, first.key)
    const next = (await cold.displayHead(current)).frame[side]
    if (print === 'tyr') {
      assert.equal(next.corp.credits, frame.corp.corp.credits + 3)
      assert.equal(next.rig.length, 1)
      assert.equal(next.rig[0].uid, second.card)
    } else {
      const sources = frame.runner.funding!.sources
      assert.equal(first.mode, 1)
      assert.equal(next.funding!.sources[0].assigned, 1)
      assert.equal(next.focus!.uid, sources[1].uid)
      assert.equal(next.runner.credits, frame.runner.runner.credits)
    }
  })

test('pre-localization Mitosis keeps its exact digest, both rewind targets and the scoring restriction', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const match = await store.create({
    corp: { owner: 'C', name: 'Corp', ready: true, deck: {
      ...decks['starter-corp'], cards: { mitosis: 8, nico_campaign: 8 },
    } },
    runner: { owner: 'AI', name: 'Runner', ready: true, deck: {
      ...decks['starter-runner'], cards: { cleaver: 12 },
    } },
  }, 'Mitosis', { level: 1, seed: 'mitosis-upgrade' })
  for (const cmd of ['keep', 'keep', 'play', 'select', 'decline', 'credit']) {
    const { frame } = await store.head(match)
    const side = frame.corp.decision
    const a = frame[side].actions.find(a => (a.kind === cmd || a.mode === cmd) && (cmd !== 'play' || a.id === 'mitosis'))
    assert.ok(a, cmd)
    await store.move(match, side, a.key)
  }
  await drain()
  // Pinned on release 164 (915893193), using only the synthetic decks
  // above. Both digests bind the active "cannot score or rez" declaration.
  const older = [
    '2:9487e4978d978aa2202d596f359f3ef5f736965320aa2365a63dfc9cef089ffd',
    '2:c295d44fba9f306f9f7d328956d8a70864bd27b62bfa815e6b3e9c47b278b2b2',
  ]
  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [match.id])).rows
  for (const { rev, frame, key } of (await steps()).slice(5)) {
    const raw = JSON.parse(inflateSync(frame).toString())
    assert.notEqual(raw.digest, older[rev - 5])
    raw.digest = older[rev - 5]
    const move = JSON.parse(key!)
    if (rev === 6) move.parentDigest = older[0]
    await db.query('UPDATE steps SET frame=$1,key=$2 WHERE id=$3 AND rev=$4',
      [deflateSync(JSON.stringify(raw)), JSON.stringify(move), match.id, rev])
  }
  store.release(match.id)
  assert.deepEqual(await checkSaves(db), { unchanged: 1, refreshed: 0, blocked: 0 })
  const fresh = matchStore(db)
  await fresh.move(await fresh.get('matches', match.id), 'corp', 'concede')
  const saved = (await steps())[5].frame
  const invalid = JSON.parse(inflateSync(saved).toString())
  invalid.digest = older[1]
  const replace = (bytes: Uint8Array) => db.query('UPDATE steps SET frame=$1 WHERE id=$2 AND rev=5', [bytes, match.id])
  await replace(deflateSync(JSON.stringify(invalid)))
  const before = await steps()
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  assert.deepEqual(await steps(), before)
  await replace(saved)
  // Simulate a codec that loses the install history while retaining the
  // current selection. Its menu and the v2 digest alone still look valid.
  const intact = await steps()
  const read = Engine.prototype.decisionState
  const missing = t.mock.method(Engine.prototype, 'decisionState', function(this: Engine) {
    const position = read.call(this)
    return { ...position, active: position.active.map(scope => {
      if (!('card' in scope.owner) || scope.owner.card !== 'mitosis') return scope
      const state = { ...scope.state }
      Reflect.deleteProperty(state, 'targets')
      return { ...scope, state }
    }) }
  })
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  missing.mock.restore()
  assert.deepEqual(await steps(), intact)

  // Every recorded input, even the final concession, must start at the
  // independently restored parent. A v3 verification pass consumes none.
  const parents = new Set<Engine>()
  const resume = Engine.prototype.resume
  const replay = t.mock.method(Engine.prototype, 'resume', function(this: Engine, ...args: Parameters<typeof resume>) {
    parents.add(this)
    return resume.apply(this, args)
  })
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 8)
  assert.equal(result.invalid + result.playbackOnly, 0)
  assert.equal((await backfillPlayback(db)).invalid, 0)
  assert.equal(parents.size, 7)
  assert.equal(replay.mock.callCount(), 7)
  replay.mock.restore()
  const opened = matchStore(db)
  const game = await opened.get('matches', match.id)
  await opened.requestRewind(game, 'corp', 5)
  const { frame } = await opened.displayHead(game)
  assert.equal(frame.corp.choices?.length, 1)
  assert.equal(frame.corp.choices[0].id, 'mitosis')
  assert.ok(!frame.corp.actions.some(a => a.kind === 'rez'))
  await opened.move(game, 'corp', frame.corp.actions.find(a => a.kind === 'credit')!.key)
  assert.equal((await opened.head(game)).frame.corp.corp.credits, frame.corp.corp.credits + 1)
})

test('conversion resumes a historical Sprint between its two individual moves into R&D', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  // Pinned schema 4 inputs and digests from the native generator engine.
  // The original rule moved cards one at a time. Today's grouped selection
  // cannot reconstruct the second prompt from just the visible board.
  const m: Match = {
    id: 'sprint', seed: 'sprint-upgrade', title: 'Sprint', at: 0, version: 'before-domain-effects',
    revision: 4, head: 4, branch: 0, shares: [], votes: [], memory: {},
    seats: {
      corp: { name: 'C', owner: 'C', ready: true, deck: {
        name: 'Pinned', side: 'corp', identity: 'haas_bioroid_precision_design', format: 'open',
        cards: { hedge_fund: 6, sprint: 6, palisade: 4 },
      } },
      runner: { name: 'R', owner: 'AI', ready: true, deck: {
        name: 'Pinned', side: 'runner', identity: 'barry_baz_wong_tri_maf_veteran', format: 'open',
        cards: { cleaver: 6, sure_gamble: 6 },
      } },
    },
  }
  const inputs: ReplayInput[] = [
    { choice: '["corp","mulligan",null,null,"keep",null,null,null,null,null,null]', route: [] },
    { choice: '["runner","mulligan",null,null,"keep",null,null,null,null,null,null]',
      route: [['corp/start-window', false], ['runner/start-window', false], ['reset/corp', false], ['split/corp', false]] },
    { choice: '["corp","action","response",null,"play","EDk_dctpqo2QCS","sprint",null,null,null,null]',
      route: [], legacyRule: 'sequential-recycle' },
    { choice: '["corp","choice",null,"EDk_dctpqo2QCS","select","-SiFfIIY8SJ70_","palisade",null,null,null,null]', route: [] },
  ]
  const digests = [
    '2:e0259f2f24cb44be705f94df995960fc08e52953a983704bcb3c679f11a62d19',
    '2:a6ace6cd0aadfd4bc9ee12d3def611c06c333b9ddbe215ad155a08df4841b3b8',
    '2:1b132232b602f52429558d9bf379f4d5bd60da647726a93f3f3b34feb8bc6275',
    '2:c83e5e3c3a270d489bd9b9cdc7f1bc23b6949a1ab3761c3cbe0724bb3b8b88fc',
    '2:516fc3b4d08cacd2b8a66ba304e2401ed6e32c60e13d7db35891fe6ae27f6191',
  ]
  const old = new Engine(m.seed, m.seats.corp.deck!, m.seats.runner.deck!)
  await db.query('INSERT INTO matches VALUES ($1,$2,$3,$4)', [m.id, 'C', 'AI', JSON.stringify(m)])
  for (const [rev, digest] of digests.entries()) {
    const side = old.actingSeat
    const input = inputs[rev - 1]
    let key: string | null = null
    if (input && 'choice' in input) {
      key = JSON.stringify({ key: old.wireKey(old.menu().indexOf(input.choice)), input, parentDigest: digests[rev - 1] })
      old.resume(side, input)
    }
    assert.equal(old.recoveryDigest(), digest)
    await db.query('INSERT INTO steps(id,rev,parent,side,key,frame) VALUES ($1,$2,$3,$4,$5,$6)',
      [m.id, rev, rev - 1, rev ? side : null, key, encode(old.frame(false), old.menu(), digest, m.version)])
  }
  const replay = t.mock.method(Engine.prototype, 'resume')
  const stats = await backfillPlayback(db, { apply: true })
  assert.equal(stats.invalid + stats.playbackOnly, 0)
  assert.equal(stats.updated, 5)
  const { rows } = await db.query<Step>('SELECT rev,frame FROM steps WHERE id=$1 ORDER BY rev', [m.id])
  let base: ReturnType<typeof expandArchive> | undefined
  for (const { rev, frame } of rows) {
    const saved = readStored(frame)
    base = expandArchive(saved, rev, base)
    verifyPosition(base, saved)
    const image = base.state.engine!
    assert.ok(!('pending' in image))
    assert.ok(!('turn' in image.resolution))
    assert.ok(!('resolving' in image.root))
    assert.equal(image.root.currentAction?.kind, rev < 3 ? undefined : 'operation')
    assert.doesNotMatch(JSON.stringify(image.resolution), /"(prompt|label|choices|stage|question|menu|key|handler|waiting|consequences|continuation|effects|during|receipt|\$rule)":/)
  }
  const { choice, selection } = base!.state.engine!.resolution
  assert.deepEqual(choice, { choose: 'recycle-card' })
  const returned = old.corp.deck.find(p => p.uid === 'N4rUdig4e8aUxP')
  assert.equal(returned?.id, 'palisade')
  assert.deepEqual(selection!.targets, [{ $piece: returned!.uid }])
  assert.equal(replay.mock.callCount(), inputs.length)
  const store = matchStore(db)
  const match = await store.get('matches', m.id)
  const pending = (await store.displayHead(match)).frame.corp
  assert.equal(pending.corp.hand.length, 7)
  assert.equal(pending.corp.deck, 8)
  assert.equal(pending.pickGroup, undefined)
  const second = pending.actions.find(a => a.card === 'A1B2GdeIl9OiQG')!
  await store.move(match, 'corp', second.key)
  const after = (await store.head(match)).frame
  assert.equal(after.corp.phase, 'action')
  assert.equal(after.corp.corp.hand.length, 6)
  assert.equal(after.corp.corp.deck, 9)
  assert.equal(after.corp.corp.clicks, 2)
  assert.equal(after.corp.log.filter(line => line.includes('Sprint shuffles')).length, 1)
  assert.ok(!JSON.stringify(after.runner).includes(second.card!))
  assert.deepEqual(await checkSaves(db), { unchanged: 1, refreshed: 0, blocked: 0 })
  assert.equal((await backfillPlayback(db)).invalid, 0)
  assert.equal(replay.mock.callCount(), inputs.length, 'converted saves must never replay the legacy inputs')
})

test('historical multi-picks use semantic order and only the recorded actor’s proven menu', async t => {
  const { historical } = await archive(t)
  const previous = decode({ frame: await historical() })
  previous.menu = ['hidden-first', 'hidden-second']
  const view = previous.frame.corp
  view.decision = 'corp'
  view.phase = 'choice'
  view.pickGroup = { commit: 'Trash', commitMessage: msg('Trash') }
  view.actions = [
    { key: '12.1', kind: 'select', ...labeled(cardName('Sure Gamble')) },
    { key: '12.0', kind: 'select', ...labeled(cardName('Hedge Fund')) },
  ]
  const move = {
    key: '12.1', parentDigest: previous.digest, labelMessage: msg('Original choice'),
    input: { choice: 'hidden-second', picks: ['hidden-second', 'hidden-first'], route: [] },
  }
  const row = { side: 'corp' as const, rev: 1, key: JSON.stringify(move), label: null }
  const fact = historicalMove(previous, row)
  assert.equal(fact.kind, 'select')
  assert.equal(fact.purpose, 'trash')
  assert.deepEqual(fact.targets.map(c => 'id' in c && c.id), ['sure_gamble', 'hedge_fund'])
  assert.doesNotMatch(JSON.stringify(fact), /hidden-|Original choice|12\./)
  const one = historicalMove(previous, { ...row, key: JSON.stringify({
    ...move, input: { choice: 'hidden-second', route: [] },
  }) })
  assert.equal(one.kind, 'select')
  assert.deepEqual(one.targets, [{ id: 'sure_gamble' }])
  const fallback = { kind: 'legacy', actor: 'corp', message: move.labelMessage }
  assert.deepEqual(historicalMove(undefined, row), fallback)
  assert.deepEqual(historicalMove({ ...previous, digest: 'different-parent' }, row), fallback)
  assert.deepEqual(historicalMove({ ...previous, menu: previous.menu.toReversed() }, row), fallback)
  const stale = structuredClone(previous)
  stale.frame.corp.actions[1].key = '13.0'
  assert.deepEqual(historicalMove(stale, row), fallback)
  view.pickProgress = { picked: ['before'], limit: 2 }
  assert.deepEqual(historicalMove(previous, row), fallback)
  const retired = { ...row, key: 'obsolete-private-input' }
  assert.deepEqual(historicalMove(previous, retired), { kind: 'private', actor: 'corp' })
  assert.deepEqual(historicalMove(previous, { ...retired, label: 'Concede' }),
    { kind: 'legacy', actor: 'corp', message: msg('Concede') })
})

test('backfill preserves recovery, pinned forks and pruned rows, and skips locked or changed records', async t => {
  const { db, url, game, store, steps, historical, drain } = await archive(t)
  const opening = await historical()
  await store.move(game, 'corp', 'hold')
  const fork = await historical()
  await db.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=1', [game.id])
  await store.move(game, 'corp', 'hold')
  await store.requestRewind(game, 'corp', 0)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  await drain()
  const original = await steps()
  assert.deepEqual(original.map(s => !!s.frame.length), [true, true, false, true])
  const head = await historical()
  await db.query('UPDATE steps SET frame=CASE rev WHEN 0 THEN $2::bytea WHEN 1 THEN $3::bytea ELSE $4::bytea END WHERE id=$1 AND rev<>2',
    [game.id, opening, fork, head])
  const before = await steps()
  const playback = (seat: 'corp' | 'runner') => store.playback({ ...game, winner: 'corp' }, seat, seat)
  const actor = await playback('corp'), opponent = await playback('runner')
  assert.equal(actor.steps.at(-1)!.move.kind, 'keep')
  assert.deepEqual(opponent.steps.at(-1)!.move, { kind: 'private', actor: 'corp' })
  const preview = await backfillPlayback(db)
  assert.equal(preview.scanned, 3)
  assert.equal(preview.needsBackfill, 3)
  assert.equal(preview.updated, 0)
  assert.equal(preview.legacy + preview.masked + preview.invalid, 0)
  assert.deepEqual(await steps(), before)

  const writer = new pg.Client({ connectionString: url })
  await writer.connect()
  try {
    await writer.query('BEGIN')
    await writer.query('SELECT id FROM matches WHERE id=$1 FOR UPDATE', [game.id])
    assert.equal((await backfillPlayback(db, { apply: true })).busy, 3)
    await writer.query('COMMIT')
    assert.deepEqual(await steps(), before)

    // Each can change independently between the snapshot and the lock.
    // A single stale input must prevent every dependent write.
    const query = db.query.bind(db)
    const parent = deflateSync(' ' + inflateSync(before[0].frame).toString())
    for (const update of [
      () => writer.query('UPDATE matches SET data=data WHERE id=$1', [game.id]),
      () => writer.query('UPDATE decisions SET label=$3 WHERE id=$1 AND rev=$2',
        [game.id, game.head, english(JSON.parse(before.at(-1)!.key!).labelMessage)]),
      () => writer.query('UPDATE steps SET reported=true WHERE id=$1 AND rev=0', [game.id]),
      () => writer.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, parent]),
    ]) {
      const intercept = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
        if (sql === 'BEGIN') await update()
        return query(sql, values)
      })
      assert.equal((await backfillPlayback(db, { apply: true })).busy, 3, update.toString())
      intercept.mock.restore()
      assert.deepEqual((await steps()).slice(1), before.slice(1))
    }
  } finally {
    await writer.end()
  }

  const ready = await steps()
  await trackStepWrites(db)
  const writes = async () => (await db.query('SELECT rev,op,bytes FROM step_writes ORDER BY rev')).rows
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 3)
  const after = await steps()
  assert.equal(JSON.stringify(await playback('corp')), JSON.stringify(actor))
  assert.equal(JSON.stringify(await playback('runner')), JSON.stringify(opponent))
  for (const [i, step] of after.entries()) {
    if (!step.frame.length) {
      assert.deepEqual(step, ready[i])
      continue
    }
    assert.deepEqual({ ...step, frame: ready[i].frame, key: ready[i].key }, ready[i])
    assert.equal(step.key, null)
    const saved = readStored(step.frame)
    assert.equal(saved.playback.kind, ['opening', 'preference', undefined, 'keep'][i])
    const base = expandArchive(saved, step.rev, i ? expandArchive(readStored(after[0].frame), 0) : undefined)
    verifyPosition(base, saved)
    assert.ok(base.state.engine)
    const { frame, menu, build } = decode(ready[i])
    assert.equal(saved.offer, offerFingerprint(frame[frame.corp.decision], menu!))
    assert.equal(saved.build, build)
    assert.ok(!('digest' in saved || 'frame' in saved || 'menu' in saved))
    assert.equal(saved.base, step.rev ? 0 : undefined)
  }
  const expected = after.filter(row => row.frame.length).map(row => ({
    rev: row.rev, op: 'UPDATE', bytes: row.frame.length + Buffer.byteLength(row.key ?? ''),
  }))
  assert.deepEqual(await writes(), expected)
  assert.equal((await backfillPlayback(db, { apply: true })).needsBackfill, 0)
  assert.deepEqual(await steps(), after)
  assert.deepEqual(await writes(), expected)
  const fresh = matchStore(db)
  const active = await fresh.get('matches', game.id)
  const runner = (await fresh.head(active)).frame.runner.actions.find(a => a.kind === 'keep')!
  await fresh.move(active, 'runner', runner.key)
  assert.ok(active.head > game.head)
  assert.deepEqual((await steps()).slice(0, -1), after)
  const appended = await writes()
  assert.deepEqual(appended.slice(0, -1), expected)
  assert.equal(appended.at(-1)!.op, 'INSERT')
  await fresh.requestRewind(active, 'corp', 0)
  const resumed = matchStore(db)
  const restored = await resumed.get('matches', game.id)
  const openingOffer = (await resumed.displayHead(restored)).frame.corp.actions.find(a => a.kind === 'keep')!
  await resumed.move(restored, 'corp', openingOffer.key)
  assert.equal((await resumed.head(restored)).frame.runner.decision, 'runner')
})

test('text-only positions and indexed decisions go straight to the final payload in one write', async t => {
  const { db, game, store, steps, drain } = await archive(t)
  const oldFrame = async () => {
    const record = await legacyOffer(db, game.id, game.head)
    return deflateSync(JSON.stringify(record, (k, value) =>
      k.endsWith('Message') || k === 'logMessages' ? undefined : value), { level: 1 })
  }
  const opening = await oldFrame()
  const keep = (await store.head(game)).frame.corp.actions.find(action => action.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  const latest = await oldFrame()
  await drain()
  const { labelMessage, ...input } = JSON.parse((await steps())[1].key!)
  const label = english(labelMessage)
  // Even unknown fields in the old private envelope disappear on conversion.
  const key = '{ "retained": 1.00, ' + JSON.stringify(input).slice(1)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [game.id, opening])
  await db.query('UPDATE steps SET frame=$2, key=$3, reported=true WHERE id=$1 AND rev=1', [game.id, latest, key])
  await db.query('UPDATE decisions SET label=$2 WHERE id=$1 AND rev=1', [game.id, label])
  const indexed = async () => (await db.query('SELECT label FROM decisions WHERE id=$1 AND rev=1', [game.id])).rows[0].label
  const damaged = JSON.parse(inflateSync(latest).toString())
  delete damaged.frame.runner.actions[0].label
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [game.id, deflateSync(JSON.stringify(damaged))])
  const corrupt = await steps()
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  assert.equal(await indexed(), label)
  assert.deepEqual(await steps(), corrupt)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=1', [game.id, latest])
  const before = await steps()
  const actions = (await store.head(game)).frame.runner.actions
  await trackStepWrites(db)
  const writes = async () => (await db.query('SELECT rev,op,bytes FROM step_writes ORDER BY rev')).rows
  const preview = await backfillPlayback(db)
  assert.equal(preview.needsBackfill, 2)
  assert.equal(preview.invalid + preview.updated, 0)
  assert.equal(await indexed(), label)
  assert.deepEqual(await writes(), [])
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 2)
  const after = await steps()
  assert.equal(await indexed(), null)
  assert.equal(after[1].key, null)
  assert.doesNotMatch(JSON.stringify(readStored(after[1].frame)), /retained|parentDigest/)
  assert.equal(readStored(after[1].frame).playback.kind, 'keep')
  assert.equal(readStored(after[1].frame).base, 0)
  const bytes = (row: Step) => row.frame.length + Buffer.byteLength(row.key ?? '')
  const delta = bytes(after[0]) + bytes(after[1]) - bytes(before[0]) - bytes(before[1]) - Buffer.byteLength(label)
  assert.equal(preview.plannedByteChange, delta)
  assert.equal(result.plannedByteChange, delta)
  const expected = after.map(row => ({ rev: row.rev, op: 'UPDATE', bytes: bytes(row) }))
  assert.deepEqual(await writes(), expected)
  const again = await backfillPlayback(db, { apply: true })
  assert.equal(again.invalid + again.needsBackfill + again.updated, 0)
  assert.deepEqual(await writes(), expected)
  const fresh = matchStore(db)
  const resumed = await fresh.get('matches', game.id)
  assert.deepEqual((await fresh.displayHead(resumed)).frame.runner.actions, actions)
  await fresh.move(resumed, 'runner', actions.find(action => action.kind === 'keep')!.key)
  assert.deepEqual((await steps()).slice(0, -1), after)
})

for (const change of ['price', 'order'])
  test('upgrading a pending offer with changed ' + change + ' rejects stale keys', async t => {
    const { db, game, store, steps, historical, drain } = await archive(t)
    await drain()
    const { frame, menu, digest } = decode({ frame: await historical() })
    const keep = frame.corp.actions.find(action => action.kind === 'keep')!
    if (change === 'price') keep.creditCost = 3
    else {
      // Keep the original wire indices but exchange which choice each
      // authorizes. Upgrading must never reinterpret an old Keep as Mulligan.
      menu!.reverse()
      for (const view of [frame.corp, frame.omni!]) {
        const keys = view.actions.map(a => a.key)
        view.actions.reverse().forEach((action, i) => { action.key = keys[i] })
      }
    }
    game.version = 'earlier-engine'
    await store.save(game)
    await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [game.id, encode(frame, menu!, digest, game.version)])
    const prior = matchStore(db)
    const legacy = (await prior.displayHead(await prior.get('matches', game.id))).frame.corp
    if (change === 'order') assert.equal(legacy.actions.find(a => a.kind === 'keep')!.key, keep.key)
    assert.equal((await backfillPlayback(db, { apply: true })).updated, 1)
    assert.deepEqual(await checkSaves(db), { unchanged: 0, refreshed: 1, blocked: 0 })
    assert.equal((await backfillPlayback(db)).invalid, 0)
    const converted = await steps()
    const saved = readStored(converted[0].frame)
    assert.equal(saved.offer, offerFingerprint(frame.corp, menu!))
    assert.ok(!('menu' in saved || 'frame' in saved))
    const fresh = matchStore(db)
    const get = () => fresh.get('matches', game.id)
    const actions = (await fresh.displayHead(await get())).frame.corp.actions
    assert.ok(actions.every(action => action.key !== keep.key))
    await assert.rejects(fresh.write(async () => fresh.move(await get(), 'corp', keep.key)), /choose again/)
    assert.deepEqual(await steps(), converted)
    const current = actions.find(action => action.kind === 'keep')!
    await fresh.write(async () => fresh.move(await get(), 'corp', current.key))
    assert.deepEqual((await steps())[0], converted[0])
  })

test('backfill protects a live transcript, resumes the migrated state and never rewrites its ancestors', async t => {
  const { db, game, store, steps, drain } = await archive(t)
  const keep = (await store.head(game)).frame.corp.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'corp', keep.key)
  await drain()
  store.release(game.id)
  const runner = (await store.head(game)).frame.runner.actions.find(a => a.kind === 'keep')!
  await store.move(game, 'runner', runner.key)
  await store.move(game, 'corp', 'hold')
  const before = await steps()
  assert.ok(before.every(s => !isStored(s.frame)))
  const playback = async () => {
    const reader = matchStore(db)
    const views = []
    for (const seat of ['corp', 'runner', 'omni'] as const)
      views.push(await reader.playback({ ...game, winner: 'corp' }, 'corp', seat))
    return views
  }
  const original = await playback()
  assert.equal(original[2].steps.at(-1)!.move.kind, 'keep')
  // A complete historical projection proves nothing about private state.
  // Even one divergent digest must block the whole active conversion.
  const key = before[2].key!
  const change = (value: string) => db.query('UPDATE steps SET key=$2 WHERE id=$1 AND rev=2', [game.id, value])
  for (const bad of ['retired-input', JSON.stringify({ ...JSON.parse(key), parentDigest: 'wrong' })]) {
    await change(bad)
    const invalid = await steps()
    assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
    assert.deepEqual(await steps(), invalid)
  }
  await change(key)
  await db.query('UPDATE steps SET parent=0 WHERE id=$1 AND rev=2', [game.id])
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  await db.query('UPDATE steps SET parent=1 WHERE id=$1 AND rev=2', [game.id])
  assert.deepEqual(await steps(), before)
  await trackStepWrites(db)
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 4)
  assert.equal(result.playbackOnly, 0)
  assert.deepEqual((await db.query('SELECT rev FROM step_writes ORDER BY rev')).rows, before.map(({rev}) => ({rev})))
  const after = await steps()
  assert.equal(readStored(after[1].frame).playback.kind, 'keep')
  assert.ok(after.every(s => s.key === null))
  assert.deepEqual(await playback(), original)
  const again = await backfillPlayback(db)
  assert.equal(again.invalid + again.needsBackfill, 0)
  const fresh = matchStore(db)
  const resumed = await fresh.get('matches', game.id)
  await fresh.move(resumed, 'corp', 'hold')
  const appended = await steps()
  assert.equal(readStored(appended.at(-1)!.frame).base, game.head)
  assert.deepEqual(appended.slice(0, -1), after)
})

test('revoking spectators drops that view without duplicating the other boards during play or conversion', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const drain = await legacyWriter(t, db, url)
  const store = matchStore(db)
  const game = await store.create({
    corp: { owner: 'alice', name: 'Corp', ready: true, deck: decks['starter-corp'] },
    runner: { owner: 'bob', name: 'Runner', ready: true, deck: decks['starter-runner'] },
  }, 'Spectators', { room: 'room', spectators: true })
  await drain()
  game.spectators = false
  await store.save(game)
  const fresh = matchStore(db)
  const m = await fresh.get('matches', game.id)
  const keep = (await fresh.head(m)).frame.corp.actions.find(a => a.kind === 'keep')!
  await fresh.move(m, 'corp', keep.key)
  await fresh.move(m, 'runner', 'concede')
  const playback = (side: 'corp' | 'runner') => matchStore(db).playback(m, side, side)
  const corp = await playback('corp'), runner = await playback('runner')
  assert.equal((await backfillPlayback(db, { apply: true })).updated, 3)
  const { rows: [row] } = await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=1', [m.id])
  const saved = readStored(row.frame)
  assert.equal(saved.base, 0)
  assert.ok(!('boards' in saved))
  const positions = await readRecordings(db, m.id, [0, 1, 2])
  assert.ok(positions.get(0)!.frame.spectator)
  for (const rev of [1, 2]) assert.equal(positions.get(rev)!.frame.spectator, undefined)
  assert.deepEqual(await playback('corp'), corp)
  assert.deepEqual(await playback('runner'), runner)
})

test('backfill verifies every branch and commits a whole match or none, even across write batches', async t => {
  const { db, game, steps, historical, drain } = await archive(t)
  await drain()
  const raw = await historical()
  // A long archived line plus a pinned decision branching at the opening.
  const old = JSON.stringify({ ...game, revision: 66, head: 66, winner: 'corp' })
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [game.id, old])
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [game.id, raw])
  await db.query(`INSERT INTO steps(id,rev,parent,side,key,frame,reported)
    SELECT $1,n,CASE n WHEN 66 THEN 0 ELSE n-1 END,'corp','retired-input',$2,n<>66 FROM generate_series(1,66) n`, [game.id, raw])
  await db.query("INSERT INTO decisions(id,rev,label) VALUES ($1,65,'Captured actor-only label')", [game.id])
  const set = (frame: Buffer) => db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=66', [game.id, frame])
  await set(deflateSync('{"frame": {}}'))
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  await db.query("UPDATE steps SET frame=''::bytea WHERE id=$1 AND rev=64", [game.id])
  const pruned = await steps()
  assert.equal((await backfillPlayback(db, { apply: true })).invalid, 1)
  assert.deepEqual(await steps(), pruned)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=64', [game.id, raw])
  await set(Buffer.from('corrupt'))
  const broken = await steps()
  const invalid = await backfillPlayback(db, { apply: true })
  assert.equal(invalid.scanned, 67)
  assert.equal(invalid.invalid, 1)
  assert.equal(invalid.updated, 0)
  assert.deepEqual(await steps(), broken)
  // A retained pre-envelope branch has no inputs or private digest.
  const bare = decode({ frame: raw }).frame
  await set(deflateSync(JSON.stringify(bare)))
  const before = await steps()
  const query = db.query.bind(db)
  let writes = 0
  const intercept = t.mock.method(db, 'query', async (sql: string, values?: unknown[]) => {
    if (sql.includes('UPDATE steps') && ++writes === 2) throw Error('interrupted')
    return query(sql, values)
  })
  await assert.rejects(backfillPlayback(db, { apply: true }), /interrupted/)
  intercept.mock.restore()
  assert.deepEqual(await steps(), before)
  const result = await backfillPlayback(db, { apply: true })
  assert.equal(result.updated, 67)
  assert.equal(result.legacy, 1)
  assert.equal(result.masked, 65)
  assert.equal(result.playbackOnly, 66)
  assert.ok(result.plannedByteChange < 0)
  assert.doesNotMatch(JSON.stringify(result), /retired-input|Captured actor-only label/)
  const after = await steps()
  assert.equal(result.plannedByteChange, after.reduce((n, row, i) =>
    n + row.frame.length - before[i].frame.length - Buffer.byteLength(before[i].key ?? ''), -Buffer.byteLength('Captured actor-only label')))
  for (const row of after) {
    assert.ok(isStored(row.frame))
    const saved = readStored(row.frame)
    assert.equal(row.key, null)
    assert.ok(!('boards' in saved || 'menu' in saved))
    assert.equal(saved.base, row.rev ? row.parent : undefined)
    assert.equal(Array.isArray(saved.delta) && saved.delta.length === 1, row.rev === 0)
  }
  const retained = (await readRecordings(db, game.id, [66])).get(66)!
  assert.deepEqual(retained.frame.corp.log, bare.corp.log)
  assert.deepEqual(retained.frame.runner.runner.hand, bare.runner.runner.hand)
  assert.equal(retained.menu, undefined)
  assert.deepEqual(readStored(after[65].frame).playback, {
    kind: 'legacy', actor: 'corp', message: msg('@legacy', 'Captured actor-only label'),
  })
  const again = await backfillPlayback(db)
  assert.equal(again.needsBackfill + again.invalid, 0)
  assert.equal(again.legacy, 1)
  assert.equal(again.masked, 65)
  assert.equal(again.playbackOnly, 66)
  const promotion = await promoteReplays(db, { apply: true })
  assert.equal(promotion.updated + promotion.invalid, 0)
  assert.deepEqual(await steps(), after)
})
