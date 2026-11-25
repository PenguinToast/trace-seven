import assert from 'node:assert/strict'
import test from 'node:test'
import { setTimeout as delay } from 'node:timers/promises'
import pg from 'pg'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import type { Seat } from '../../server/model.ts'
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
