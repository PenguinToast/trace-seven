import assert from 'node:assert/strict'
import test from 'node:test'
import { randomUUID } from 'node:crypto'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, nextRevision, session, type Peer } from './testServer.ts'

async function table(corp: Peer, runner: Peer) {
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  return room
}

test('a bluff and a credit cannot both claim the same open window', async t => {
  const { peer } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b')
  const room = await table(corp, runner)
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { watch, stamp, move, history } = session((await corp.send('inspect', { room })).match)
  assert.equal((await watch(runner)).view.responses, undefined)
  await assert.rejects(move(runner, 'respond'))
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  const open = await watch(corp)
  assert.equal(open.undo, true)
  assert.equal(open.view.responses, undefined)
  assert.deepEqual((await watch(runner)).view.responses, [])
  await assert.rejects(move(corp, 'respond'))
  const credit = open.view.actions.find(a => a.kind === 'credit')!
  const [click, response] = await Promise.allSettled([
    corp.send('move', { ...stamp(open), key: credit.key }),
    runner.send('move', { ...stamp(open), key: 'respond' }),
  ])
  assert.notEqual(click.status, response.status)
  const lost = click.status === 'rejected' ? click : response
  assert.ok(lost.status === 'rejected' && /board changed/.test(lost.reason.message))
  const after = await watch(corp)
  assert.equal(after.brief.revision, open.brief.revision + 1)
  const spent = Number(click.status === 'fulfilled')
  assert.equal(after.view.corp.clicks, open.view.corp.clicks - spent)
  assert.equal(after.view.corp.credits, open.view.corp.credits + spent)
  if (spent) await move(runner, 'respond')
  const bluff = await watch(runner)
  assert.equal(bluff.view.phase, 'response')
  assert.deepEqual(bluff.view.actions.map(a => a.kind), ['continue'])
  assert.equal(bluff.undo, false)
  assert.equal((await watch(corp)).undo, false)
  await assert.rejects(move(corp, 'undo'), /locked/)
  await assert.rejects(move(runner, 'undo'), /locked/)
  await move(runner, 'continue')
  const closed = await watch(runner)
  assert.equal(closed.view.decision, 'corp')
  assert.equal(closed.view.responses, undefined)
  await assert.rejects(move(runner, 'respond'))
  assert.ok(!(await history(corp)).some(p => p.free))
})

for (const interrupt of [false, true]) test('a private rez request ' +
  (interrupt ? 'returns to the Corp after a Runner play' : 'survives restart and rezzes exactly the selected copy'),
{ timeout: 20000 }, async t => {
  const { peer, db, restart } = await localServer(t)
  let corp = await peer('a'), runner = await peer('b')
  const store = matchStore(db)
  const room = await store.get('rooms', await table(corp, runner))
  // Give the active Runner a paid option and give the Corp two identical
  // rezzes. Both seats play through the ordinary WebSocket move path.
  const deck = decks['starter-runner']
  const match = await store.create({
    corp: { ...room.seats.corp!, ready: true },
    runner: { ...room.seats.runner!, ready: true, deck: { ...deck, cards: { ...deck.cards, no_free_lunch: 1 } } },
  }, room.title, {
    room: room.id, seed: 'paired-responses', setup: {
      servers: ['remote1', 'remote2'].map(id => ({ id, root: ['nico_campaign'] })),
      rig: ['no_free_lunch'],
    },
  })
  room.match = match.id
  await store.saveRoom(room)
  const { watch, stamp, move, history } = session(match.id)
  await move(corp, 'keep')
  await move(runner, 'keep')
  for (const kind of ['continue', 'credit', 'credit', 'credit', 'end-turn', 'select']) await move(corp, kind)
  const expired = (await watch(corp)).view.responses![0].key
  await move(runner, 'credit')
  const before = await watch(runner)
  assert.equal(before.undo, true)
  assert.equal(before.view.phase, 'action')
  assert.equal(before.view.window, 'response')
  assert.equal(before.view.responses, undefined)
  await move(corp, 'stop/encounter-ice/always')
  const offered = await watch(corp)
  assert.equal(offered.brief.revision, before.brief.revision)
  assert.equal(offered.view.stops?.['encounter-ice'], 'always')
  assert.deepEqual((await watch(runner)).view, before.view)
  const rezzes = offered.view.responses!.filter(a => a.kind === 'rez' && a.id === 'nico_campaign')
  assert.equal(rezzes.length, 2)
  assert.notEqual(rezzes[0].key, rezzes[1].key)
  const request = { ...stamp(offered), key: rezzes[1].key }
  await assert.rejects(corp.send('move', { ...request, key: expired }))
  await assert.rejects(runner.send('move', request))
  await assert.rejects(corp.send('move', { ...request, key: request.key + 'x' }))
  await assert.rejects(corp.send('move', { ...request, branch: request.branch + 1 }), /board changed/)
  const receipt = randomUUID()
  const notice = nextRevision(runner.ws, match.id, before.brief.revision + 1)
  const rev = await corp.send('move', request, receipt)
  assert.equal(rev, before.brief.revision + 1)
  assert.equal(await corp.send('move', request, receipt), rev)
  await assert.rejects(corp.send('move', request), /board changed/)
  const pending = await notice
  assert.equal(pending.view.responding, 'corp')
  assert.equal(pending.view.decision, 'runner')
  assert.equal(pending.view.window, 'response')
  assert.equal(pending.view.runner.clicks, before.view.runner.clicks)
  assert.equal(pending.view.corp.credits, before.view.corp.credits)
  assert.equal(pending.undo, false)
  assert.equal((await watch(corp)).undo, false)
  assert.equal((await watch(corp)).view.responses, undefined)
  assert.doesNotMatch(JSON.stringify([pending.view, await history(runner)]), /nico_campaign|Nico Campaign|respond\//)
  await assert.rejects(move(corp, 'respond'))
  if (interrupt) {
    await move(runner, 'ability')
    const choice = await watch(corp)
    assert.equal(choice.view.decision, 'corp')
    assert.equal(choice.view.runner.credits, before.view.runner.credits + 3)
    assert.equal(choice.view.corp.credits, before.view.corp.credits)
    assert.deepEqual(choice.view.actions.filter(a => a.kind === 'rez').map(a => a.card), rezzes.map(a => a.card))
    await move(corp, 'continue')
    assert.ok((await watch(runner)).view.servers.every(s => s.root.every(f => !f.rezzed)))
  } else {
    await restart()
    corp = await peer('a')
    runner = await peer('b')
    assert.deepEqual((await watch(runner)).view, pending.view)
    assert.equal((await watch(corp)).view.stops?.['encounter-ice'], 'always')
    await move(runner, 'continue')
    const resolved = await watch(runner)
    assert.equal(resolved.view.responding, undefined)
    assert.equal(resolved.view.runner.clicks, before.view.runner.clicks)
    assert.equal(resolved.view.corp.credits, before.view.corp.credits - 2)
    assert.deepEqual(resolved.view.servers.flatMap(s => s.root.filter(f => f.rezzed).map(f => f.uid)), [rezzes[1].card])
    assert.equal(resolved.undo, false)
  }
})
