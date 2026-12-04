import assert from 'node:assert/strict'
import test from 'node:test'
import { randomUUID } from 'node:crypto'
import { library } from '../../lists.ts'
import { movePrefix } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, session, type Peer } from './testServer.ts'

test('Rez and approach shortcuts each record one private decision and restore the opposing window', { timeout: 20000 }, async t => {
  const { db, peer, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const id = await corp.send('room', { side: 'corp', format: 'open', private: true })
  await runner.send('join', { room: id, side: 'runner' })
  const store = matchStore(db)
  const room = await store.get('rooms', id)
  // The unknown remote can represent Prāna after Tithe rezzes. Arissana
  // can install Unity when approaching either the ice or the server.
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true, deck: { ...library.built, format: 'open' } },
    runner: { ...room.seats.runner!, ready: true, deck: { ...library['adv-shaper'], format: 'open' } },
  }, room.title, {
    room: id, seed: 'wire-approach', setup: {
      servers: [{ id: 'remote1', ice: ['tithe'], root: ['superconducting_hub'] }],
      rig: ['carmen'], runner: { hand: ['unity'] },
    },
  })
  room.match = match.id
  await store.saveRoom(room)
  const { watch, move, stamp, history } = session(match.id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['continue', 'credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  const turn = await watch(runner)
  await move(runner, turn.view.actions.find(a => a.kind === 'run' && a.server === 'remote1')!.key)
  await move(runner, 'continue')

  async function shortcut(actor: Peer, opponent: Peer, kind: 'rez' | 'continue') {
    const before = await watch(actor)
    const count = (await history(actor)).length
    const action = before.view.actions.find(a => a.passOnApproach)!
    assert.equal(action.kind, kind)
    const other = before.view.actions.find(a => !a.passOnApproach)!
    const plan = { ...stamp(before), key: movePrefix.approach + action.key, passOnApproach: true }
    await assert.rejects(opponent.send('move', plan))
    await assert.rejects(actor.send('move', { ...plan, branch: plan.branch + 1 }), /board changed/)
    await assert.rejects(actor.send('move', { ...plan, key: action.key }))
    await assert.rejects(actor.send('move', { ...plan, passOnApproach: undefined }))
    await assert.rejects(actor.send('move', { ...plan, passOnApproach: 'true' }))
    await assert.rejects(actor.send('move', { ...plan, key: movePrefix.approach + other.key }))
    assert.deepEqual((await watch(actor)).view, before.view)

    const receipt = randomUUID()
    const revision = await actor.send('move', plan, receipt)
    assert.equal(revision, before.brief.revision + 1)
    assert.equal(await actor.send('move', plan, receipt), revision)
    await assert.rejects(actor.send('move', plan), /board changed/)
    const points = await history(actor)
    assert.equal(points.length, count + 1)
    assert.equal(points.at(-1)!.rev, before.step)
    assert.match(points.at(-1)!.label, /Pass if unchanged/)
    assert.equal((await history(opponent)).at(-1)!.label, kind === 'rez' ? 'Corp decision' : 'Runner decision')
    return (await watch(opponent)).view
  }

  const rezzed = await shortcut(corp, runner, 'rez')
  assert.equal(rezzed.window, 'approach-ice')
  assert.ok(rezzed.actions.some(a => a.kind === 'ability' && a.id === 'arissana_rocha_nahu_street_artist'))
  assert.equal(rezzed.servers.find(s => s.id === 'remote1')!.ice[0].id, 'tithe')
  await move(runner, 'continue')
  await move(runner, 'dynamic-ability')
  const approached = await shortcut(runner, corp, 'continue')
  assert.equal(approached.window, 'approach-server')
  assert.equal(approached.decision, 'corp')
  assert.equal(approached.run?.position, 0)

  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(corp)).view, approached)
  assert.match((await history(runner)).at(-1)!.label, /Pass if unchanged/)
  await move(corp, 'continue')
  assert.equal((await watch(runner)).view.accessing?.id, 'superconducting_hub')
  await move(runner, 'concede')
  for (const [player, perspective] of [[corp, 'corp'], [runner, 'runner']] as const) {
    const tape = await player.send('replay', { match: match.id, perspective })
    const passes = tape.decisions.filter((label: string) => label.includes('Pass if unchanged'))
    assert.equal(passes.length, 1)
    assert.ok(passes[0].startsWith(perspective + ' · '))
  }
})
