import test from 'node:test'
import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { movePrefix } from '../../protocol.ts'
import { decks } from '../../catalog.ts'
import { matchStore } from '../../server/matchStore.ts'
import { localServer, session } from './testServer.ts'

test('a grouped Business As Usual pick resumes as one move and can rewind to a different selection', async t => {
  const { peer, restart } = await localServer(t)
  let player = await peer('a')
  const game = session(await player.send('solo', { puzzle: 'low-tide' }))
  const watch = () => game.watch(player)
  const counters = async () => (await watch()).view.servers.flatMap(s =>
    s.root.filter(f => f.id !== 'moon_pool').map(f => f.counters?.advancement ?? 0))
  await game.move(player, (await watch()).view.actions.find(a => a.id === 'business_as_usual')!.key)
  await game.move(player, (await watch()).view.actions.find(a => a.mode === 'advance')!.key)
  const before = await watch()
  const pickKeys = before.view.actions.filter(a => a.kind === 'select').map(a => a.key)
  const plan = { ...game.stamp(before), key: movePrefix.pick + pickKeys[0], pickKeys }
  await assert.rejects(player.send('move', { ...plan, key: pickKeys[0] }))
  await assert.rejects(player.send('move', { ...plan, pickKeys: undefined }))
  await assert.rejects(player.send('move', { ...plan, pickKeys: [pickKeys[0], pickKeys[0]] }))
  assert.deepEqual((await watch()).view, before.view)
  assert.equal(await player.send('move', plan), before.brief.revision + 1)
  await assert.rejects(player.send('move', plan), /board changed/)
  await restart()
  player = await peer('a')
  await game.move(player, 'credit')
  assert.deepEqual(await counters(), [2, 1])
  await player.send('rewind', { ...game.stamp(await watch()), to: before.step })
  const back = await watch()
  assert.deepEqual(back.view.actions, before.view.actions)
  await player.send('move', { ...plan, ...game.stamp(back), pickKeys: [pickKeys[0]] })
  assert.deepEqual(await counters(), [2, 0])
})

test('A Jailbreak drop records the play and destination once, and can rewind to the choice', async t => {
  const { peer, restart } = await localServer(t)
  let player = await peer('a')
  const game = session(await player.send('solo', { puzzle: 'seed-money' }))
  await game.move(player, 'stop/initiation/always')
  const opening = await game.watch(player)
  const play = opening.view.actions.find(a => a.id === 'jailbreak' && a.kind === 'play')!
  const gesture = { ...game.stamp(opening), key: movePrefix.run + play.key, runServer: 'hq' }
  await assert.rejects(player.send('move', { ...gesture, runServer: 'archives' }))
  await assert.rejects(player.send('move', { ...gesture, key: play.key }))
  assert.deepEqual((await game.watch(player)).view, opening.view)
  const receipt = randomUUID()
  const revision = await player.send('move', gesture, receipt)
  assert.equal(revision, opening.brief.revision + 2)
  assert.equal(await player.send('move', gesture, receipt), revision)
  await assert.rejects(player.send('move', gesture), /board changed/)
  const attack = await game.watch(player)
  assert.equal(attack.view.run?.server, 'hq')
  assert.equal(attack.view.runner.clicks, opening.view.runner.clicks - 1)
  assert.deepEqual(attack.view.runSource, { uid: play.card, id: 'jailbreak' })
  await game.move(player, 'undo')
  await restart()
  player = await peer('a')
  const choose = (await game.watch(player)).view
  assert.equal(choose.run, undefined)
  assert.deepEqual(choose.runSource, attack.view.runSource)
  await game.move(player, choose.actions.find(a => a.mode === 'rd')!.key)
  const changed = (await game.watch(player)).view
  assert.equal(changed.run?.server, 'rd')
  assert.equal(changed.runner.clicks, attack.view.runner.clicks)
})

test('Conduit goes directly to R&D, and dropping an event on a taxed server still asks before paying', async t => {
  const { peer, db } = await localServer(t)
  const player = await peer('a')
  const game = session(await player.send('solo', { puzzle: 'third-from-the-top' }))
  const before = await game.watch(player)
  const ability = before.view.actions.find(a => a.id === 'conduit' && a.kind === 'ability')!
  await player.send('move', { ...game.stamp(before), key: movePrefix.run + ability.key, runServer: 'rd' })
  const after = await game.watch(player)
  assert.equal(after.brief.revision, before.brief.revision + 1)
  assert.equal(after.view.run?.server, 'rd')
  assert.deepEqual(after.view.runSource, { uid: ability.card, id: 'conduit' })
  assert(after.view.rig.some(f => f.uid === ability.card))

  const store = matchStore(db)
  const { runner } = (await store.get('matches', before.brief.id)).seats
  const corp = { ...decks['starter-corp'], identity: 'earth_station_sea_headquarters' }
  const match = await store.create({
    corp: { name: 'Corp', owner: 'AI', ready: true, deck: corp },
    runner: { ...runner, deck: { ...decks['starter-runner'], cards: { jailbreak: 8 } } },
  }, 'Toll', { seed: 'toll' })
  for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select']) {
    const v = (await store.head(match)).frame.omni!
    await store.move(match, v.decision, v.actions.find(a => a.kind === kind)!.key)
  }
  const toll = session(match.id)
  const start = await toll.watch(player)
  const event = start.view.actions.find(a => a.id === 'jailbreak')!
  await player.send('move', { ...toll.stamp(start), key: movePrefix.run + event.key, runServer: 'hq' })
  const pending = (await toll.watch(player)).view
  assert.equal(pending.run, undefined)
  assert.equal(pending.focus?.uid, event.card)
  assert.equal(pending.runner.credits, start.view.runner.credits)
  await toll.move(player, pending.actions.find(a => a.answer)!.key)
  const paid = (await toll.watch(player)).view
  assert.equal(paid.runSource?.uid, event.card)
  assert.equal(paid.run?.server, 'hq')
  assert.equal(paid.runner.credits, start.view.runner.credits - 1)
})

test('Dropping Tranquilizer on unrezzed ice selects the exact host without revealing either copy', async t => {
  const { peer, db } = await localServer(t)
  const player = await peer('a')
  const store = matchStore(db)
  const id = await player.send('solo', { puzzle: 'third-from-the-top' })
  const { runner } = (await store.get('matches', id)).seats
  const match = await store.create({
    corp: { name: 'Corp', owner: 'AI', ready: true, deck: { ...decks['starter-corp'], cards: { palisade: 8 } } },
    runner: { ...runner, deck: { ...decks['starter-runner'], cards: { tranquilizer: 8 } } },
  }, 'Host', { seed: 'host' })
  for (const kind of ['keep', 'keep', 'play', 'play', 'credit', 'end-turn']) {
    const v = (await store.head(match)).frame.omni!
    const a = v.actions.find(a => a.kind === kind && (kind !== 'play' || a.server === 'rd'))!
    await store.move(match, v.decision, a.key, a.serverInstall ? { trashInstalled: [] } : undefined)
  }
  const game = session(match.id)
  const opening = await game.watch(player)
  const ice = opening.view.servers.find(s => s.id === 'rd')!.ice
  const install = opening.view.actions.find(a => a.kind === 'play' && a.id === 'tranquilizer')!
  assert.equal(ice.length, 2)
  assert(ice.every(f => !f.id))
  assert.deepEqual(install.iceHosts, ice.map(f => f.uid))
  const gesture = { ...game.stamp(opening), key: movePrefix.host + install.key, iceHost: ice[1].uid }
  await assert.rejects(player.send('move', { ...gesture, iceHost: install.card }))
  assert.deepEqual((await game.watch(player)).view, opening.view)

  assert.equal(await player.send('move', gesture), opening.brief.revision + 2)
  const after = (await game.watch(player)).view
  const guards = after.servers.find(s => s.id === 'rd')!.ice
  assert(guards.every(f => !f.id))
  assert(!guards[0].hosted?.length)
  assert.equal(guards[1].uid, gesture.iceHost)
  assert.equal(guards[1].hosted?.[0].uid, install.card)
  assert.equal(after.runner.clicks, opening.view.runner.clicks - 1)
  assert.equal(after.runner.credits, opening.view.runner.credits - 2)

  const middle = await store.head({ ...match, head: opening.brief.revision + 1 })
  const choice = middle.frame.runner.actions.filter(a => a.pickPurpose === 'hostOnIce')
  assert.deepEqual(choice.map(a => a.card), install.iceHosts)
  assert(choice.every(a => !a.id))
})

test('A rig drop quotes the discount and records a reversible choice of host', async t => {
  const { peer, db } = await localServer(t)
  const player = await peer('a')
  const store = matchStore(db)
  const id = await player.send('solo', { puzzle: 'third-from-the-top' })
  const { runner } = (await store.get('matches', id)).seats
  const match = await store.create({
    corp: { name: 'Corp', owner: 'AI', ready: true, deck: decks['starter-corp'] },
    runner: { ...runner, deck: { ...decks['starter-runner'], cards: { hackerspace: 4, dr_nuka_vrolyck: 4 } } },
  }, 'Host', { seed: 'rig-host' })
  for (const kind of ['keep', 'keep', 'credit', 'credit', 'credit', 'end-turn', 'select', 'play']) {
    const v = (await store.head(match)).frame.omni!
    const a = v.actions.find(a => a.kind === kind && (kind !== 'play' || a.id === 'hackerspace'))!
    await store.move(match, v.decision, a.key)
  }
  const game = session(match.id)
  const opening = await game.watch(player)
  const play = opening.view.actions.find(a => a.kind === 'play' && a.id === 'dr_nuka_vrolyck')!
  const host = opening.view.rig.find(f => f.id === 'hackerspace')!
  assert.deepEqual(play.rigHosts, [{ uid: host.uid, cost: 0 }])
  const gesture = { ...game.stamp(opening), key: movePrefix.host + play.key, rigHost: host.uid }
  await assert.rejects(player.send('move', { ...gesture, rigHost: play.card }))
  await assert.rejects(player.send('move', { ...gesture, iceHost: host.uid }))
  assert.deepEqual((await game.watch(player)).view, opening.view)
  assert.equal(await player.send('move', gesture), opening.brief.revision + 2)
  const after = (await game.watch(player)).view
  assert.equal(after.rig.find(f => f.uid === host.uid)?.hosted?.[0].uid, play.card)
  assert.equal(after.runner.credits, opening.view.runner.credits)
  assert.equal(after.runner.clicks, opening.view.runner.clicks - 1)
  await game.move(player, 'undo')
  const choose = (await game.watch(player)).view
  assert(choose.actions.some(a => a.pickPurpose === 'host' && a.card === host.uid))
  await game.move(player, choose.actions.find(a => a.mode === 'decline')!.key)
  const separate = (await game.watch(player)).view
  assert(separate.rig.some(f => f.uid === play.card))
  assert.equal(separate.runner.credits, opening.view.runner.credits - 1)
})
