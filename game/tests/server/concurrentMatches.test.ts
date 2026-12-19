import assert from 'node:assert/strict'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { deflateSync } from 'node:zlib'
import { checkSaves } from '../../server/checkSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { lessonStep, type Seat } from '../../server/model.ts'
import { archiveStep, readArchiveBase, readStored } from '../../server/boardStorage.ts'
import { deal, restorePosition } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import type { Side } from '../../types.ts'
import { testDB } from './testServer.ts'

const seat = (side: Side): Seat => ({ owner: side, name: side, ready: true, deck: decks['starter-' + side] })
const seats = () => ({ corp: seat('corp'), runner: seat('runner') })

test('independent workers claim one seat and resume the latest engine after alternating moves', async t => {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
  const peer = new pg.Client({ connectionString: url })
  await peer.connect()
  try {
    const first = matchStore(db), second = matchStore(peer)
    await first.saveRoom({ id: 'room', title: 'Table', format: 'starter', private: true, seats: { corp: seat('corp') } })
    const claim = (store: typeof first, owner: string) => store.write(async () => {
      const room = await store.get('rooms', 'room')
      if (room.seats.runner) return false
      await delay(30)
      room.seats.runner = { ...seat('runner'), owner }
      await store.saveRoom(room)
      return true
    })
    const claims = await Promise.all([claim(first, 'a'), claim(second, 'b')])
    assert.equal(claims.filter(Boolean).length, 1)
    const room = await first.get('rooms', 'room')
    assert.equal(room.seats.runner?.owner, claims[0] ? 'a' : 'b')

    const match = await first.write(() => first.create(seats(), 'Match', { seed: 'workers' }))
    const move = (store: typeof first, side: Side, kind: string) => store.write(async () => {
      const current = await store.get('matches', match.id)
      const key = (await store.head(current)).frame[side].actions.find(a => a.kind === kind)!.key
      await store.move(current, side, key)
      return store.head(current)
    })
    await move(first, 'corp', 'keep')
    const kept = await move(second, 'runner', 'keep')
    const credit = await move(first, 'corp', 'credit')
    assert.equal(credit.frame.corp.corp.credits, kept.frame.corp.corp.credits + 1)
    const next = await move(second, 'corp', 'credit')
    assert.equal(next.frame.corp.corp.credits, credit.frame.corp.corp.credits + 1)
    assert.equal(next.rev, 4)

    const other = await second.write(() => second.create(seats(), 'Other', { seed: 'parallel' }))
    await first.write(async () => {
      await first.get('matches', match.id)
      // An unrelated match stays writable while the first row is locked.
      await second.write(async () => {
        await peer.query("SET LOCAL lock_timeout TO '2s'")
        const independent = await second.get('matches', other.id)
        const keep = (await second.head(independent)).frame.corp.actions.find(a => a.kind === 'keep')!
        await second.move(independent, 'corp', keep.key)
      })
    })
  } finally {
    await peer.end()
  }
})

test('alternating replicas apply only state deltas and recover safely from forks and rollback', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const a = matchStore(db), b = matchStore(db)
  const { id } = await a.write(() => a.create(seats(), 'Forks', { seed: 'cross-pod' }))
  const move = async (store: typeof a, key = 'hold', fail = false) => {
    await store.write(async () => {
      const m = await store.get('matches', id)
      await store.move(m, 'corp', key)
      if (fail) throw Error('Cancel command')
    })
  }
  await move(a)
  await move(a)
  await move(b) // cold start reads both previous moves
  await move(a) // A was at revision 2, B played revision 3
  await move(b) // B was at revision 3, A played revision 4
  await assert.rejects(move(a, 'hold', true), /Cancel command/)
  assert.equal((await a.get('matches', id)).head, 5)
  await move(a) // rolled-back mutations evict the engine

  await b.write(async () => {
    const m = await b.get('matches', id)
    await b.requestRewind(m, 'corp', 2)
  })
  await move(a) // do not reuse a cached board from the old branch
  const fork = await a.get('matches', id)
  assert.equal(fork.branch, 1)
  assert.equal(fork.head, 8)
  // Simulate a reused branch number in imported metadata. B's latest
  // cached board is revision 2. First give it a different descendant.
  await move(b)
  await a.write(async () => {
    const m = await a.get('matches', id)
    await a.requestRewind(m, 'corp', 2)
    m.branch = 1
    await a.save(m)
  })
  await move(a)
  // The old cached head (9) is in the revision range but is not an ancestor.
  await move(b)
  const updated = await b.get('matches', id)
  updated.version = 'previous-rules'
  await b.save(updated)
  await move(b) // validate the position under the new build
  const current = await b.get('matches', id)
  const { rows: [step] } = await db.query('SELECT * FROM steps WHERE id=$1 AND rev=$2', [id, current.head])
  const stored = readStored(step.frame)
  const corrupt = Buffer.concat([step.frame.subarray(0, 3), deflateSync(JSON.stringify({ ...stored, hash: 'x'.repeat(43) }))])
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, current.head, corrupt])
  await assert.rejects(move(a), /Could not reproduce this save|incomplete/)
  assert.equal((await a.get('matches', id)).head, current.head)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, current.head, step.frame])
  await move(a) // discard the cached board that failed verification
})

test('a compatible rollback can resume another build’s save without stamping a release number', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.create(seats(), 'Newer game', { seed: 'release' })
  const saved = async () => JSON.parse((await db.query('SELECT data FROM matches WHERE id=$1', [m.id])).rows[0].data)
  const opening = await saved()
  assert.ok(!('rulesRelease' in opening))
  const previous = { ...opening, version: 'another-build' }
  await db.query('UPDATE matches SET data=$2 WHERE id=$1', [m.id, JSON.stringify(previous)])

  const fallback = matchStore(db)
  const match = await fallback.get('matches', m.id)
  const keep = (await fallback.head(match)).frame.corp.actions.find(a => a.kind === 'keep')!
  assert.deepEqual(await checkSaves(db), { unchanged: 1, refreshed: 0, blocked: 0 })
  assert.deepEqual(await saved(), previous)
  await fallback.write(() => fallback.move(match, 'corp', keep.key))
  const resumed = await saved()
  assert.equal(resumed.head, 1)
  assert.ok(!('rulesRelease' in resumed))

  const runner = (await writer.head(resumed)).frame.runner.actions.find(a => a.kind === 'keep')!
  await writer.write(() => writer.move(resumed, 'runner', runner.key))
  assert.equal((await saved()).head, 2)
})

test('a build change preserves unfamiliar hand details in storage and omits them from both seat views', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db)
  const m = await first.write(() => first.create(seats(), 'Fresh art', { seed: 'compat-01' }))
  const game = deal(m)
  const frame = game.frame(false)
  Object.assign(frame.corp.corp.hand[0], { animationCue: 'dealComplete' })
  const { bytes } = archiveStep({ frame, menu: game.menu(), build: 'earlier-engine' }, { kind: 'opening' }, 0, undefined, game)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, bytes])
  m.version = 'earlier-engine'
  await first.save(m)

  const next = matchStore(db)
  const play = (side: Side, key: string) => next.write(async () => {
    const game = await next.get('matches', m.id)
    await next.move(game, side, key)
    return game
  })
  const live = (await next.head(await next.get('matches', m.id))).frame
  const resumed = await play('corp', live.corp.actions.find(a => a.kind === 'keep')!.key)
  assert.equal((await next.head(resumed)).frame.corp.decision, 'runner')
  assert.notEqual(resumed.version, m.version)
  const ended = await play('runner', 'concede')
  const replay = await next.replay(ended, 'corp', 'corp')
  const saved = await readArchiveBase(db, m.id, 0)
  assert.ok(JSON.stringify(saved.state.facts).includes('dealComplete'))
  assert.equal(replay.views[0].corp.hand[0].id, frame.corp.corp.hand[0].id)
  assert.ok(!JSON.stringify(replay).includes('dealComplete'))
  assert.ok(!JSON.stringify(await next.replay(ended, 'runner', 'runner')).includes('dealComplete'))
  assert.ok(!JSON.stringify(replay).includes(readStored(bytes).hash))
  assert.doesNotMatch(JSON.stringify(replay), /"(parentDigest|digest|menu|input)":/)
})

test('a mulligan after recovery uses the recorded random cursor even when the opening looks identical', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db)
  const m = await first.write(() => first.create(seats(), 'Different shuffle', { seed: 'compat-01' }))
  const old = deal(m), current = deal(m)
  old.random(1, false)
  assert.deepEqual(old.frame(), current.frame())
  assert.deepEqual(old.menu(), current.menu())
  const { bytes: recorded } = archiveStep({ frame: old.frame(false), menu: old.menu(), build: m.version },
    { kind: 'opening' }, 0, undefined, old)
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, recorded])
  const key = old.project('corp').actions.find(a => a.kind === 'mulligan')!.key
  // Reproduce the consequence of letting the same button through.
  old.apply('corp', key)
  current.apply('corp', key)
  assert.notDeepEqual(old.corp.hand.map(p => p.id), current.corp.hand.map(p => p.id))

  const cold = matchStore(db)
  const saved = await cold.get('matches', m.id)
  const live = (await cold.head(saved)).frame.corp.actions.find(a => a.kind === 'mulligan')!
  assert.notEqual(key, live.key)
  await cold.move(saved, 'corp', live.key)
  const hand = (await cold.head(saved)).frame.corp.corp.hand
  assert.deepEqual(hand.map(p => p.id), old.corp.hand.map(p => p.id))
})

test('a cold update and rewind use recorded state even after the original deal changes', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.create(seats(), 'State checks', { seed: 'state-checks' })
  await writer.move(m, 'corp', 'hold')
  await writer.move(m, 'corp', 'hold')
  const expected = (await writer.head(m)).frame
  m.version = 'previous'
  m.setup = { corp: { credits: 4321 } }
  await writer.save(m)
  const path = (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  assert.ok(path.every(row => row.key === null))
  const cold = matchStore(db)
  const reopened = await cold.get('matches', m.id)
  assert.deepEqual(JSON.parse(JSON.stringify((await cold.head(reopened)).frame)), JSON.parse(JSON.stringify(expected)))
  await cold.requestRewind(reopened, 'corp', 0)
  await cold.move(reopened, 'corp', 'hold')
  assert.equal((await cold.head(reopened)).frame.corp.corp.credits, expected.corp.corp.credits)
  const fork = (await db.query('SELECT * FROM steps WHERE id=$1 AND rev=$2', [m.id, reopened.head])).rows[0]
  assert.equal(fork.key, null)
  assert.equal(readStored(fork.frame).base, 0)
})

test('a changed offer with verified state gets fresh keys across replicas, off-turn settings and rewinds', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.write(() => writer.create(seats(), 'New choices', { room: 'table', seed: 'offer' }))
  const opening = deal(m)
  const frame = opening.frame(true), menu = opening.menu()
  // The old deal offered only Mulligan. The very same key now means Keep.
  const oldKey = frame.corp.actions[0].key
  frame.corp.actions = [{ ...frame.corp.actions[1], key: oldKey }]
  const oldBoard = archiveStep({ frame, menu: [menu[1]], build: 'earlier-engine' }, { kind: 'opening' }, 0, undefined, opening).bytes
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, oldBoard])
  m.version = 'earlier-engine'
  await writer.save(m)

  const get = (store: typeof writer) => store.get('matches', m.id)
  const read = async () => {
    const store = matchStore(db)
    return (await store.head(await get(store))).frame.corp.actions
  }
  const move = async (side: Side, key: string) => {
    const store = matchStore(db)
    return store.write(async () => store.move(await get(store), side, key))
  }
  const actions = await read()
  assert.deepEqual(actions.map(a => a.kind), ['keep', 'mulligan'])
  assert.ok(actions.every(a => a.key !== oldKey))
  await assert.rejects(move('corp', oldKey), /choose again/)
  assert.equal((await get(writer)).version, m.version)
  await move('runner', 'funding')
  assert.deepEqual(await read(), actions)
  await move('corp', actions[0].key)
  assert.equal((await get(writer)).head, 1)
  assert.equal((await read()).length, 0)
  const game = await get(writer)
  await writer.write(() => writer.requestRewind(game, 'corp', 0))
  assert.equal(game.head, 0)
  const fork = await read()
  assert.deepEqual(fork.map(a => a.kind), actions.map(a => a.kind))
  await assert.rejects(move('corp', actions[1].key), /choose again/)
  await move('corp', fork[1].key)
  assert.deepEqual((await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=0', [m.id])).rows[0].frame, oldBoard)
  assert.equal((await get(writer)).branch, 1)
})

test('an updated access price requires a fresh answer even when Trash has the same semantic ID', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const store = matchStore(db)
  const players = { ...seats(), corp: { ...seat('corp'), owner: 'AI' } }
  const m = await store.create(players, 'Price change', { lesson: 'runnerGame', runId: 'lessons' })
  let frame = (await store.head(m)).frame
  while (frame.runner.phase !== 'access') {
    const side = frame.runner.decision
    await store.move(m, side, lessonStep(m, frame[side])!.key)
    frame = (await store.head(m)).frame
  }
  const { rows: [head] } = await db.query('SELECT * FROM steps WHERE id=$1 AND rev=$2', [m.id, m.head])
  const position = restorePosition(await readArchiveBase(db, m.id, m.head), m)
  const saved = { frame: position.frame(false), menu: position.menu() }
  const old = saved.frame.runner.actions.find(a => a.access === 'trash')!
  const price = old.creditCost!
  old.creditCost = price - 1
  m.version = 'older-price'
  await store.save(m)
  const parent = await readArchiveBase(db, m.id, head.parent)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2',
    [m.id, m.head, archiveStep({ ...saved, build: m.version }, readStored(head.frame).playback, m.head, parent, position).bytes])

  const cold = matchStore(db)
  const fresh = (await cold.head(m)).frame.runner
  const trash = fresh.actions.find(a => a.access === 'trash')!
  assert.equal(trash.creditCost, price)
  assert.notEqual(trash.key, old.key)
  await assert.rejects(cold.write(async () => cold.move(await cold.get('matches', m.id), 'runner', old.key)), /choose again/)
  await cold.write(() => cold.move(m, 'runner', trash.key))
  const next = (await cold.head(m)).frame.runner
  assert.equal(next.runner.credits, fresh.runner.credits - price)
  assert.ok(next.corp.discard.some(p => p.id === 'nico_campaign'))
})
