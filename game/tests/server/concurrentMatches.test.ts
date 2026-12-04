import assert from 'node:assert/strict'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { Match as Engine } from '../../engine.ts'
import { migrateSaves, upgradeBranch } from '../../server/migrateSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { lessonStep, type Seat } from '../../server/model.ts'
import { deal, decode, encode, restoreGame } from '../../server/recording.ts'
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

test('alternating replicas replay the missing inputs and recover safely from forks and rollback', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const a = matchStore(db), b = matchStore(db)
  const { id } = await a.write(() => a.create(seats(), 'Forks', { seed: 'cross-pod' }))
  const resume = t.mock.method(Engine.prototype, 'resume')
  const move = async (store: typeof a, key = 'hold', fail = false) => {
    const before = resume.mock.callCount()
    await store.write(async () => {
      const m = await store.get('matches', id)
      await store.move(m, 'corp', key)
      if (fail) throw Error('Cancel command')
    })
    return resume.mock.callCount() - before
  }
  assert.equal(await move(a), 0)
  assert.equal(await move(a), 0)
  assert.equal(await move(b), 2) // cold start reads both previous moves
  assert.equal(await move(a), 1) // A was at revision 2, B played revision 3
  assert.equal(await move(b), 1) // B was at revision 3, A played revision 4
  await assert.rejects(move(a, 'hold', true), /Cancel command/)
  assert.equal((await a.get('matches', id)).head, 5)
  assert.equal(await move(a), 5) // rolled-back mutations evict the engine

  await b.write(async () => {
    const m = await b.get('matches', id)
    await b.requestRewind(m, 'corp', 2)
  })
  assert.equal(await move(a), 2) // no old-branch checkpoint may be reused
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
  assert.equal(await move(b), 3)
  const updated = await b.get('matches', id)
  updated.version = 'previous-rules'
  await b.save(updated)
  assert.equal(await move(b), 4) // another fingerprint always verifies the whole branch
  const current = await b.get('matches', id)
  const { rows: [step] } = await db.query('SELECT * FROM steps WHERE id=$1 AND rev=$2', [id, current.head])
  const { frame, menu } = decode(step)
  frame.corp.corp.credits++
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, current.head, encode(frame, menu!)])
  await assert.rejects(move(a), /Could not reproduce this save/)
  assert.equal((await a.get('matches', id)).head, current.head)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2', [id, current.head, step.frame])
  assert.equal(await move(a), 5) // discard the checkpoint that failed verification
})

test('an older release cannot downgrade a newer match whose history it could replay', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const older = matchStore(db, 4), newer = matchStore(db, 5)
  const match = await newer.write(() => newer.create(seats(), 'Newer game', { seed: 'release' }))
  const keep = (await newer.head(match)).frame.corp.actions.find(a => a.kind === 'keep')!.key
  match.version = 'different-rules-with-the-same-opening'
  await newer.save(match)
  await assert.rejects(older.write(async () => {
    await older.move(await older.get('matches', match.id), 'corp', keep)
  }), /newer game release/)
  const untouched = await older.get('matches', match.id)
  assert.equal(untouched.head, 0)
  assert.equal(untouched.version, match.version)
  assert.equal((await older.displayHead(untouched)).rev, 0)
  // Verification still permits a forward update with compatible moves.
  await newer.write(async () => {
    await newer.move(await newer.get('matches', match.id), 'corp', keep)
  })
  const resumed = await newer.get('matches', match.id)
  assert.equal(resumed.head, 1)
  assert.equal(resumed.rulesRelease, 5)
  // A retiring replica with the same rules can take the next turn.
  const runner = (await older.head(resumed)).frame.runner.actions.find(a => a.kind === 'keep')!.key
  await older.write(() => older.move(resumed, 'runner', runner))
  assert.equal((await newer.get('matches', match.id)).rulesRelease, 5)
})

test('a new visual cue on a saved board survives a build change without affecting play or leaking recovery data', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db)
  const m = await first.write(() => first.create(seats(), 'Fresh art', { seed: 'compat-01' }))
  const { frame, menu, digest } = decode((await db.query('SELECT * FROM steps WHERE id=$1', [m.id])).rows[0])
  assert.ok(digest)
  Object.assign(frame.corp, { animationCue: 'dealComplete' })
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, encode(frame, menu!, digest)])
  m.version = 'earlier-engine'
  await first.save(m)

  const next = matchStore(db)
  const play = (side: Side, key: string) => next.write(async () => {
    const game = await next.get('matches', m.id)
    await next.move(game, side, key)
    return game
  })
  const resumed = await play('corp', frame.corp.actions.find(a => a.kind === 'keep')!.key)
  assert.equal((await next.head(resumed)).frame.corp.decision, 'runner')
  assert.notEqual(resumed.version, m.version)
  const ended = await play('runner', 'concede')
  const replay = await next.replay(ended, 'corp', 'corp')
  assert.equal(Reflect.get(replay.views[0], 'animationCue'), 'dealComplete')
  assert.ok(!JSON.stringify(replay).includes(digest))
  assert.doesNotMatch(JSON.stringify(replay), /"(parentDigest|digest|menu|input)":/)
})

test('identical opening boards with different random cursors cannot accept a mulligan after recovery', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const first = matchStore(db)
  const m = await first.write(() => first.create(seats(), 'Different shuffle', { seed: 'compat-01' }))
  const old = deal(m), current = deal(m)
  old.random(1, false)
  assert.deepEqual(old.frame(), current.frame())
  assert.deepEqual(old.menu(), current.menu())
  const recorded = encode(old.frame(), old.menu(), old.recoveryDigest())
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, recorded])
  const key = old.project('corp').actions.find(a => a.kind === 'mulligan')!.key
  // Reproduce the consequence of letting the same button through.
  old.apply('corp', key)
  current.apply('corp', key)
  assert.notDeepEqual(old.corp.hand.map(p => p.id), current.corp.hand.map(p => p.id))

  for (const build of [m.version, 'earlier-engine']) {
    m.version = build
    await first.save(m)
    const next = matchStore(db)
    await assert.rejects(next.write(async () => {
      await next.move(await next.get('matches', m.id), 'corp', key)
    }), /revision 0/)
    assert.equal((await next.get('matches', m.id)).head, 0)
    const { rows } = await db.query('SELECT frame FROM steps WHERE id=$1', [m.id])
    assert.equal(rows.length, 1)
    assert.deepEqual(rows[0].frame, recorded)
  }
})

test('a mixed branch is verified once, then resumes and rewinds using only digests', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const players = seats()
  players.corp.deck = { ...players.corp.deck!, identity: 'haas_bioroid_precision_design' }
  const m = await writer.create(players, 'Mixed saves', { seed: 'legacy-opening' })
  await writer.move(m, 'corp', 'hold')
  await writer.move(m, 'corp', 'hold')
  m.version = 'previous'
  await writer.save(m)
  const read = async () => (await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  const [first, middle, last] = await read()
  const opening = decode(first)
  assert.ok(opening.frame.runner.corp.handSizeSources)
  for (const view of [opening.frame.corp, opening.frame.runner, opening.frame.omni])
    if (view) delete view.corp.handSizeSources
  first.frame = encode(opening.frame, opening.menu!, undefined, 'previous')
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1 AND rev=0', [m.id, first.frame])
  await db.query(`UPDATE steps SET key=(key::jsonb - 'parentDigest')::text WHERE id=$1 AND rev=1`, [m.id])
  const before = await read()
  const cold = matchStore(db)
  await assert.rejects(cold.move(await cold.get('matches', m.id), 'corp', 'hold'), /earlier rules/)
  await assert.rejects(restoreGame({ ...m, head: 0 }, [first], async () => new Map([[0, first]])), /revision 0/)

  // An absent source explanation is fine. A different hand limit or an
  // inconsistent digest anywhere in the signed suffix must stop conversion.
  const wrong = structuredClone(opening.frame)
  wrong.runner.corp.handSize--
  await assert.rejects(upgradeBranch(m, [{ ...first, frame: encode(wrong, opening.menu!) }, ...before.slice(1)]))
  const bad = { ...last, key: JSON.stringify({ ...JSON.parse(last.key), parentDigest: decode(last).digest }) }
  await assert.rejects(upgradeBranch(m, [first, before[1], bad]))
  assert.equal((await migrateSaves(db, { apply: true })).migrated, 1)
  const path = await read()
  assert.deepEqual(decode(path[0]).frame, opening.frame)
  assert.equal(decode(path[0]).digest, opening.digest)
  assert.equal(JSON.parse(path[1].key).parentDigest, opening.digest)
  assert.deepEqual(path[1].frame, middle.frame)
  assert.deepEqual(path[2], last)

  const loaded: number[] = []
  const restore = () => restoreGame(m, path, async revisions => {
    loaded.push(...revisions)
    return new Map([[last.rev, last]])
  })
  await restore()
  assert.deepEqual(loaded, [last.rev])
  path[2] = bad
  await assert.rejects(restore(), /revision 1/)
  const reopened = await cold.get('matches', m.id)
  await cold.requestRewind(reopened, 'corp', 0)
  await cold.move(reopened, 'corp', 'hold')
  assert.equal(JSON.parse((await read()).at(-1)!.key).parentDigest, opening.digest)
})

test('a changed offer with verified state gets fresh keys across replicas, off-turn settings and rewinds', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.write(() => writer.create(seats(), 'New choices', { room: 'table', seed: 'offer' }))
  const { rows: [opening] } = await db.query('SELECT * FROM steps WHERE id=$1', [m.id])
  const { frame, menu } = decode(opening)
  // The old deal offered only Mulligan. The very same key now means Keep.
  const oldKey = frame.corp.actions[0].key
  frame.corp.actions = [{ ...frame.corp.actions[1], key: oldKey }]
  const oldBoard = encode(frame, [menu![1]], deal(m).recoveryDigest(1), 'earlier-engine')
  await db.query('UPDATE steps SET frame=$2 WHERE id=$1', [m.id, oldBoard])
  m.version = 'earlier-engine'
  await writer.save(m)

  const get = (store: typeof writer) => store.get('matches', m.id)
  const read = async () => {
    const store = matchStore(db)
    return (await store.displayHead(await get(store))).frame.corp.actions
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
  assert.deepEqual(await read(), actions)
  await move('corp', actions[1].key)
  assert.deepEqual((await db.query('SELECT frame FROM steps WHERE id=$1 AND rev=0', [m.id])).rows[0].frame, oldBoard)
  assert.equal((await get(writer)).branch, 1)
})

test('a cold restart catches reordered pending discards even when the remaining choices and board agree', async t => {
  const { db } = await testDB(t)
  await db.query(gameSchema)
  const writer = matchStore(db)
  const m = await writer.write(() => writer.create(seats(), 'Discards', { seed: 'discard-order' }))
  for (const kind of ['keep', 'keep', 'draw', 'draw', 'draw', 'end-turn', 'select', 'select']) {
    const { frame } = await writer.head(m)
    const side = frame.corp.decision
    const key = frame[side].actions.find(a => a.kind === kind)!.key
    await writer.write(() => writer.move(m, side, key))
  }
  const { rows } = await db.query('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])
  const one = rows.at(-2), two = rows.at(-1)
  const first = JSON.parse(one.key), second = JSON.parse(two.key)
  const original = decode(two)
  const load = async () => new Map([[two.rev, two]])
  const expected = await restoreGame(m, rows, load)
  one.key = JSON.stringify({ ...first, input: second.input })
  two.key = JSON.stringify({ ...second, input: first.input })
  await assert.rejects(restoreGame(m, rows, load), /revision 8/)
  // The previous format, which could only see the board, accepted this.
  two.frame = encode(original.frame, original.menu!, expected.recoveryDigest(1))
  const changed = await restoreGame(m, rows, load)
  assert.deepEqual(changed.menu(), expected.menu())
  assert.notEqual(changed.recoveryDigest(), expected.recoveryDigest())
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
  const saved = decode(head)
  const old = saved.frame.runner.actions.find(a => a.access === 'trash')!
  const price = old.creditCost!
  old.creditCost = price - 1
  m.version = 'older-price'
  await store.save(m)
  await db.query('UPDATE steps SET frame=$3 WHERE id=$1 AND rev=$2',
    [m.id, m.head, encode(saved.frame, saved.menu!, saved.digest, m.version)])

  const fresh = (await store.displayHead(m)).frame.runner
  const trash = fresh.actions.find(a => a.access === 'trash')!
  assert.equal(trash.creditCost, price)
  assert.notEqual(trash.key, old.key)
  await assert.rejects(store.write(async () => store.move(await store.get('matches', m.id), 'runner', old.key)), /choose again/)
  await store.write(() => store.move(m, 'runner', trash.key))
  const next = (await store.head(m)).frame.runner
  assert.equal(next.runner.credits, fresh.runner.credits - price)
  assert.ok(next.corp.discard.some(p => p.id === 'nico_campaign'))
})
