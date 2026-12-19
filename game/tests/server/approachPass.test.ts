import { assertFreshOffer } from './savedPosition.ts'
import assert from 'node:assert/strict'
import test, { type TestContext } from 'node:test'
import { randomUUID } from 'node:crypto'
import { library } from '../../lists.ts'
import { movePrefix } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, session, type Peer } from './testServer.ts'

async function approachTable(t: TestContext, ice: string[]) {
  const { db, peer, restart } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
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
      servers: [{ id: 'remote1', ice, root: ['superconducting_hub'] }],
      rig: ['carmen'], runner: { hand: ['unity'] },
    },
  })
  room.match = match.id
  await store.saveRoom(room)
  const table = session(match.id)
  const { watch, move } = table
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['continue', 'credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  const turn = await watch(runner)
  await move(runner, turn.view.actions.find(a => a.kind === 'run' && a.server === 'remote1')!.key)
  await move(runner, 'continue')
  return { ...table, corp, runner, peer, restart, match }
}

test('Rez and approach shortcuts each record one private decision and restore the opposing window', { timeout: 20000 }, async t => {
  const table = await approachTable(t, ['tithe'])
  const { watch, move, stamp, history, peer, restart, match } = table
  let { corp, runner } = table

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

test('A Runner pass survives restart and a plain Corp pass, but a private Hold after rewind overrides it',
{ timeout: 20000 }, async t => {
  const table = await approachTable(t, ['tithe', 'tithe'])
  const { watch, move, stamp, history, peer, restart } = table
  let { corp, runner } = table
  await move(corp, 'continue') // Leave the outer ice unrezzed.
  const movement = await watch(runner)
  assert.equal(movement.lastDecisionBy, 'corp')
  assert.equal(movement.undo, false)
  const approach = movement.view.actions.find(a => a.passOnApproach)!
  assert.equal(approach.kind, 'continue')
  await move(corp, 'stop/inward/always')
  assert.deepEqual((await watch(runner)).view, movement.view)
  await runner.send('move', {
    ...stamp(movement), key: movePrefix.approach + approach.key, passOnApproach: true,
  })
  const inward = await watch(corp)
  assert.equal(inward.view.window, 'inward')
  assert.equal(inward.view.decision, 'corp')
  assert.equal(inward.lastDecisionBy, 'runner')
  assert.equal((await history(corp)).at(-1)!.label, 'Runner decision')

  await restart()
  corp = await peer('a')
  runner = await peer('b')
  assert.deepEqual((await watch(corp)).view, inward.view)
  await move(corp, 'continue')
  const ice = await watch(corp)
  assert.equal(ice.brief.revision, inward.brief.revision + 1)
  assert.equal(ice.view.window, 'approach-ice')
  assert.equal(ice.view.decision, 'corp')
  assert.ok(ice.view.actions.some(a => a.kind === 'rez' && a.id === 'tithe'))
  assert.equal((await history(runner)).at(-1)!.label, 'Corp decision')

  // The Corp just learned the Runner passed. Reopening that window requires consent.
  assert.equal(ice.undo, false)
  assert.ok(!(await history(corp)).some(p => p.free))
  await assert.rejects(move(corp, 'undo'), /locked/)
  await corp.send('rewind', { ...stamp(ice), to: inward.step })
  const proposal = await watch(runner)
  assert.equal(proposal.rewind?.by, 'corp')
  await runner.send('answer', { ...stamp(proposal), proposal: proposal.rewind!.proposal, agree: true })
  const restored = await watch(corp)
  assert.equal(restored.step, inward.step)
  assert.equal(restored.lastDecisionBy, 'runner')
  assertFreshOffer(restored.view, inward.view)
  await move(runner, 'hold')
  assert.deepEqual((await watch(corp)).view, restored.view)
  await move(corp, 'continue')
  const held = await watch(runner)
  assert.equal(held.view.window, 'approach-ice')
  assert.equal(held.view.decision, 'runner')
  assert.equal(held.view.pause?.reason, 'held')
  assert.ok(held.view.actions.some(a => a.id === 'arissana_rocha_nahu_street_artist'))
})
