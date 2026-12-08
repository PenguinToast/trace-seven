import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import test, { type TestContext } from 'node:test'
import { decks } from '../../catalog.ts'
import { Match as Engine } from '../../engine.ts'
import type { Allocation } from '../../engine/payments.ts'
import { expandArchive, readStored, type ArchiveBase } from '../../server/boardStorage.ts'
import { checkSaves } from '../../server/checkSaves.ts'
import { matchStore } from '../../server/matchStore.ts'
import { restoreGame, type Step } from '../../server/recording.ts'
import { gameSchema } from '../../server/schema.ts'
import { withHistoricalResolution } from './savedPosition.ts'
import { testDB } from './testServer.ts'

async function interrupted(t: TestContext, print: 'tyr' | 'konjin' | 'self_modifying_code') {
  const { db, url } = await testDB(t)
  await db.query(gameSchema)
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
  const steps = async () => (await db.query<Step>('SELECT * FROM steps WHERE id=$1 ORDER BY rev', [m.id])).rows
  return { m, db, url, steps, store }
}

test('a sealed zero bid preserves seat privacy and resumes at the Runner bid', async t => {
  const { m, db, store } = await interrupted(t, 'konjin')
  const bid = (await store.head(m)).frame.corp.actions.find(a => a.mode === 0)!
  await store.move(m, 'corp', bid.key)
  const before = (await store.head(m)).frame.runner
  const playback = async (seat: 'corp' | 'runner') =>
    (await store.playback({ ...m, winner: 'corp' }, seat, seat)).steps.at(-1)!.move
  const actor = await playback('corp')
  assert.equal(actor.kind, 'bid')
  assert.equal(actor.credits, 0)
  assert.deepEqual(await playback('runner'), { kind: 'private', actor: 'corp' })
  const cold = matchStore(db)
  const game = await cold.get('matches', m.id)
  const handoff = (await cold.head(game)).frame.runner
  assert.deepEqual(handoff.actions, before.actions)
  await cold.move(game, 'runner', handoff.actions.find(a => a.mode === 1)!.key)
  const after = (await cold.head(game)).frame.runner
  assert.deepEqual(after.events?.flatMap(e => e.kind === 'psi' ? [[e.corp, e.runner]] : []), [[0, 1]])
  assert.equal(after.runner.credits, before.runner.credits - 1)
})

test('a compatible rollback can preflight and rewind a finished game into Týr', async t => {
  const { m, db, url, store } = await interrupted(t, 'tyr')
  const target = m.head
  const before = (await store.head(m)).frame.corp
  await store.move(m, 'corp', 'concede')
  await db.query(`UPDATE matches SET data=(data::jsonb || $2::jsonb)::text WHERE id=$1`,
    [m.id, JSON.stringify({ version: 'another-build', rulesRelease: Number.MAX_SAFE_INTEGER })])
  const run = (...args: string[]) => JSON.parse(execFileSync('bun', ['--no-env-file', '--no-install', ...args],
    { env: { ...process.env, DATABASE_URL: url }, encoding: 'utf8' }))
  assert.deepEqual(run('server/checkSaves.ts'), { unchanged: 1, refreshed: 0, blocked: 0 })
  const current = matchStore(db)
  const game = await current.get('matches', m.id)
  await current.requestRewind(game, 'corp', target)
  const offer = (await current.head(game)).frame.corp
  assert.deepEqual(offer.actions, before.actions)
  await current.move(game, 'corp', offer.actions[0].key)
  const after = (await current.head(game)).frame.corp
  assert.equal(after.corp.credits, before.corp.credits + 3)
  assert.deepEqual(after.rig.map(card => card.uid), [before.actions[1].card])
})

test('a warm writer rejects a contradictory cost before committing the next assignment', async t => {
  const { m, db, store, steps } = await interrupted(t, 'self_modifying_code')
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
  const cold = matchStore(db)
  const saved = await cold.get('matches', m.id)
  assert.equal((await cold.head(saved)).frame.runner.funding!.sources[0].assigned, 1)
})

test('funding preserves the exact copy and zero assignment when credit sources change order', async t => {
  const { db, m, store } = await interrupted(t, 'self_modifying_code')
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
  const current = matchStore(db)
  const game = await current.get('matches', m.id)
  assert.deepEqual((await current.head(game)).frame.runner.actions, paid.actions)
  for (const [to, view] of [[second, partial], [first, funding]] as const) {
    await current.requestRewind(game, 'runner', to)
    const now = (await current.head(game)).frame.runner
    assert.deepEqual(now.funding, view.funding)
    assert.equal(now.focus!.uid, view.focus!.uid)
    assert.deepEqual(now.actions, view.actions)
  }
})

for (const print of ['tyr', 'self_modifying_code'] as const)
  test('historical ' + print + ' must have one consistent owner on preflight and restore', async t => {
    const { m, db, steps, store } = await interrupted(t, print)
    const { frame } = await store.head(m)
    const side = frame.corp.decision
    const [first, second] = frame[side].actions
    assert.equal(side, print === 'tyr' ? 'corp' : 'runner')
    assert.ok(first && second)
    async function blocked() {
      const before = await steps()
      assert.equal((await checkSaves(db)).blocked, 1)
      assert.throws(() => restoreGame(m, before), /reproduce|cannot resume/)
      const cold = matchStore(db)
      const fresh = await cold.get('matches', m.id)
      await assert.rejects(cold.write(() => cold.move(fresh, side, first.key)), /reproduce|cannot resume|choose again/)
      assert.equal((await cold.get('matches', m.id)).head, m.head)
      assert.deepEqual(await steps(), before)
    }
    const faults = print === 'tyr'
      ? ['missing', 'duplicate', 'optional', 'foreign'] as const
      : ['trash', 'missing-root', 'causedBy', 'stealFee'] as const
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
    const cold = matchStore(db)
    const current = await cold.get('matches', m.id)
    await cold.move(current, side, first.key)
    const next = (await cold.head(current)).frame[side]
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
