import test from 'node:test'
import assert from 'node:assert/strict'
import { decks } from '../../catalog.ts'
import { movePrefix } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { observerSnapshot } from '../../server/spectator.ts'
import { localServer, peerSeat, session } from './testServer.ts'

test('A queued turn survives a server restart and rewinds to the original order decision', async t => {
  const { peer, restart, db } = await localServer(t)
  let player = await peer('a')
  const store = matchStore(db)
  const match = await store.create({
    corp: { ...peerSeat(player.token), deck: { ...decks['starter-corp'], cards: { csr_campaign: 6, public_health_portal: 6 } } },
    runner: { name: 'Runner', owner: 'AI', ready: true, deck: decks['starter-runner'] },
  }, 'Turn order', { seed: 'order', level: 2 })
  for (let n = 0; n < 20; n++) {
    const { frame } = await store.head(match)
    const v = frame[frame.corp.decision]
    if (v.reaction?.order) break
    const a = v.actions.find(a => a.kind === 'rez') ??
      v.actions.find(a => a.kind === 'play' && a.server === 'new' && !v.servers.some(s => s.root.some(f => f.id === a.id))) ??
      v.actions.find(a => a.kind === 'credit') ?? v.actions[0]
    await store.move(match, v.side, a.key)
  }
  const game = session(match.id)
  const watch = () => game.watch(player)
  const coach = async () => {
    const current = await store.get('matches', match.id)
    const head = await store.head(current)
    return observerSnapshot(current, head, head.frame.corp).view
  }
  const start = await watch()
  assert.ok(start.view.reaction?.order)
  const ordering = await coach()
  assert.ok(ordering.reaction?.ordering)
  assert.equal(ordering.reaction?.order, undefined)
  const orderKeys = ['csr_campaign', 'public_health_portal'].map(id => start.view.actions.find(a => a.id === id)!.key)
  const plan = { ...game.stamp(start), key: movePrefix.order + orderKeys[0], orderKeys }
  await assert.rejects(player.send('move', { ...plan, key: orderKeys[0] }))
  await assert.rejects(player.send('move', { ...plan, orderKeys: orderKeys.slice(0, 1) }))
  await player.send('move', plan)
  const question = (await watch()).view
  assert.equal(question.reaction?.queued?.[0].id, 'public_health_portal')
  const resolving = await coach()
  assert.equal(resolving.reaction?.source, question.reaction?.source)
  assert.equal(resolving.prompt, question.prompt)
  assert.equal(resolving.reaction?.queued, undefined)
  await restart()
  player = await peer('a')
  await game.move(player, 'cancel-order')
  const stopped = (await watch()).view
  assert.equal(stopped.reaction?.queued, undefined)
  assert.equal(stopped.prompt, question.prompt)
  const back = await watch()
  await player.send('rewind', { ...game.stamp(back), to: start.step })
  assert.deepEqual((await watch()).view.reaction?.order, start.view.reaction.order)
  await player.send('move', { ...plan, ...game.stamp(await watch()) })
  await game.move(player, (await watch()).view.actions.find(a => a.answer)!.key)
  assert.equal((await watch()).view.corp.hand.length, start.view.corp.hand.length + 2)
})
