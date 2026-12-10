import assert from 'node:assert/strict'
import test from 'node:test'
import { decks } from '../../catalog.ts'
import { heistEdition } from '../../heist/model.ts'
import { compactReplayVersion, playbackVersion, replaySignIn } from '../../protocol.ts'
import { matchStore } from '../../server/matchStore.ts'
import { expandReplay, openReplay, replayJSON } from '../../ui/table/replayFile.ts'
import { matchStats } from '../../ui/table/matchStats.ts'
import { localServer, optOutOfReplaySharing, session } from './testServer.ts'

const solo = { side: 'corp', deck: decks['starter-corp'], enemy: decks['starter-runner'], level: 0 }

test('replay links grant one seat only, independently of opponent sharing and table access', async t => {
  const { db, peer, browserGuest } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South'), viewer = await peer('Viewer')
  const guest = await browserGuest('', 'a')
  const room = await corp.send('room', { side: 'corp', format: 'starter', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move } = session(match)
  const target = { match, branch: 0 }
  const create = { ...target, key: null, guests: false, perspective: 'corp' }
  await assert.rejects(corp.send('setReplayLink', create), /Complete the match/)
  await corp.send('chat', { match, text: 'For the seats only' })
  await move(corp, 'funding')
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'concede')
  assert.equal(await corp.send('replayLink', target), null)
  await assert.rejects(viewer.send('setReplayLink', create), /unavailable/)
  await assert.rejects(corp.send('setReplayLink', { ...create, guests: 'false' }))
  for (const perspective of ['runner', 'omni'])
    await assert.rejects(corp.send('setReplayLink', { ...create, perspective }), /own view/)

  const link = await corp.send('setReplayLink', create, 'publish')
  // Rewriting the metadata through jsonb must preserve retry receipts.
  await db.query('UPDATE matches SET data=data::jsonb::text WHERE id=$1', [match])
  assert.deepEqual(await corp.send('setReplayLink', create, 'publish'), link)
  assert.deepEqual(await corp.send('replayLink', target), link)
  assert.equal(await runner.send('replayLink', target), null)
  assert(!JSON.stringify([await watch(corp), await watch(runner), corp.lobby(), runner.lobby()]).includes(link.key))
  assert(!JSON.stringify((await db.query('SELECT result FROM receipts')).rows).includes(link.key))
  const read = { match, key: link.key }
  const own = await corp.send('replay', { match, perspective: 'corp' })
  const response = await viewer.send('linkedReplay', { ...read, compression: 'gzip', perspective: 'omni', formatVersion: compactReplayVersion })
  assert.deepEqual((await openReplay(response)).tape, own)
  assert(!JSON.stringify(own).includes('For the seats only'))
  const request = { ...read, formatVersion: playbackVersion, perspective: 'omni' }
  const current = await viewer.send('linkedReplay', { ...request, stats: true })
  assert.equal(current.opponentClicks, undefined)
  assert.deepEqual(current, await corp.send('replay', { match, perspective: 'corp', formatVersion: playbackVersion }))
  assert.equal(current.perspective, 'corp')
  assert.equal(current.steps.length, 4)
  assert.deepEqual(current.steps[2].move, { kind: 'private', actor: 'runner' })
  assert(!JSON.stringify(current).includes('For the seats only'))
  // A legacy bookmark for changing a timing setting maps to the last
  // visible position. Neither the cursor nor the setting enters the file.
  const old = await openReplay(await viewer.send('linkedReplay', { ...request, legacyMove: 1, compression: 'gzip' }))
  assert.equal(old.bookmark, 0)
  assert.deepEqual(JSON.parse(await expandReplay(await old.gzip!())), current)
  assert.deepEqual(await viewer.send('linkedReplay', { ...request, legacyMove: 3 }), { replay: current, bookmark: 2 })
  assert.deepEqual(await corp.send('replay', { match, perspective: 'corp', formatVersion: playbackVersion, legacyMove: 999 }),
    { replay: current, bookmark: 3 })
  await assert.rejects(guest.send('linkedReplay', { ...request, legacyMove: 3 }), { message: replaySignIn })
  await assert.rejects(guest.send('linkedReplay', read), { message: replaySignIn })
  await assert.rejects(guest.send('linkedReplay', { match, key: 'wrong' }), /unavailable/)
  for (const op of ['watch', 'replay', 'replayLink', 'setReplayLink', 'log', 'spectate'])
    await assert.rejects(viewer.send(op, { ...create, key: link.key }))

  const other = await runner.send('setReplayLink', { ...create, perspective: 'runner' })
  const replacement = await corp.send('setReplayLink', { ...create, key: link.key, guests: true })
  assert.notEqual(replacement.key, link.key)
  await assert.rejects(viewer.send('linkedReplay', read), /unavailable/)
  await assert.rejects(corp.send('setReplayLink', create, 'publish'), /link changed/)
  await assert.rejects(corp.send('setReplayLink', { ...target, key: link.key, revoke: true }), /link changed/)
  assert.deepEqual(await guest.send('linkedReplay', { match, key: replacement.key }), own)
  assert.equal(await corp.send('setReplayLink', { ...target, key: replacement.key, revoke: true }), null)
  await assert.rejects(guest.send('linkedReplay', { match, key: replacement.key }), /unavailable/)
  assert.equal((await viewer.send('linkedReplay', { match, key: other.key })).perspective, 'runner')
  const store = matchStore(db)
  const saved = await store.get('matches', match)
  saved.replayExpiresAt = Date.now()
  await store.save(saved)
  await assert.rejects(viewer.send('linkedReplay', { match, key: other.key }), /unavailable/)
})

test('publishing a multiplayer link closes rewind without granting the opponent a private view', async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('North'), runner = await peer('South')
  await optOutOfReplaySharing(db, corp, runner)
  const room = await corp.send('room', { side: 'corp', format: 'starter' })
  await runner.send('join', { room, side: 'runner' })
  for (const p of [corp, runner]) await p.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { watch, move, stamp } = session(match)
  const stats = { match, perspective: 'runner', formatVersion: playbackVersion, stats: true }
  await assert.rejects(runner.send('replay', stats), /Complete the match/)
  await move(corp, 'keep')
  await move(runner, 'keep')
  await move(corp, 'credit')
  await move(corp, 'draw')
  await move(corp, 'concede')
  const result = await watch(runner)
  assert.equal(result.brief.replayRevealed, undefined)
  // Counts alone are available on the seated player's own stats request.
  // Each underlying Corp decision is still private, even the basic actions.
  const { tape } = await openReplay(await runner.send('replay', { ...stats, compression: 'gzip' }))
  assert.deepEqual(tape.opponentClicks, { basicDraw: 1, basicCredit: 1 })
  assert.deepEqual(tape.moves!.slice(3), Array(3).fill({ kind: 'private', actor: 'corp' }))
  const totals = matchStats(tape)!
  const { agendas, ...counts } = totals
  assert.deepEqual(result.brief.totals, counts)
  assert.deepEqual([totals.corp.basicDraw, totals.corp.basicCredit, totals.runner.basicDraw], [1, 1, 0])
  assert.equal(JSON.parse(await replayJSON(tape).text()).opponentClicks, undefined)
  assert.equal((await runner.send('replay', { ...stats, stats: false })).opponentClicks, undefined)
  await assert.rejects(runner.send('replay', { ...stats, perspective: 'corp' }), /shared/)
  const create = { match, branch: 0, key: null, guests: false, perspective: 'corp' }
  await runner.send('rewind', { ...stamp(result), to: 0 })
  await assert.rejects(corp.send('setReplayLink', create), /pending rewind/)
  const pending = await watch(corp)
  await corp.send('answer', { ...stamp(pending), proposal: pending.rewind!.proposal, agree: false })
  const { key } = await corp.send('setReplayLink', create)
  await corp.send('setReplayLink', { match, branch: 0, key, revoke: true })
  await assert.rejects(runner.send('replay', { match, perspective: 'corp' }), /shared/)
  await assert.rejects(runner.send('rewind', { ...stamp(await watch(runner)), to: 0 }), /shared/)
})

test('a guest can share solo replays but links never follow another match, rewind or expiration', async t => {
  const { db, browserGuest } = await localServer(t)
  const owner = await browserGuest('', 'a'), viewer = await browserGuest('', 'b')
  const match = await owner.send('solo', solo)
  const second = await owner.send('solo', solo)
  const { move, watch, stamp } = session(match)
  await move(owner, 'concede')
  await session(second).move(owner, 'concede')
  const create = { match, branch: 0, key: null, perspective: 'omni', guests: true }
  const { key } = await owner.send('setReplayLink', create)
  const tape = await viewer.send('linkedReplay', { match, key })
  assert.deepEqual(tape, await owner.send('replay', { match, perspective: 'omni' }))
  assert.ok(tape.views[0].runner.deckOrder.length)
  await assert.rejects(viewer.send('linkedReplay', { match: second, key }), /unavailable/)
  await assert.rejects(viewer.send('setReplayLink', { ...create, key, revoke: true }), /unavailable/)
  await owner.send('rewind', { ...stamp(await watch(owner)), to: 0 })
  await assert.rejects(viewer.send('linkedReplay', { match, key }), /unavailable/)
  await move(owner, 'concede')
  await assert.rejects(owner.send('setReplayLink', create), /rewound/)
  await assert.rejects(viewer.send('linkedReplay', { match, key }), /unavailable/)
  assert.equal(await owner.send('replayLink', { match, branch: 1 }), null)
  const next = await owner.send('setReplayLink', { ...create, branch: 1 })
  assert.notEqual(next.key, key)
  const store = matchStore(db)
  const saved = await store.get('matches', match)
  saved.guestExpiresAt = Date.now()
  await store.save(saved)
  await assert.rejects(viewer.send('linkedReplay', { match, key: next.key }), /unavailable/)
})

test('a Heist prep replay link cannot reveal the Corp', async t => {
  const { peer } = await localServer(t)
  const player = await peer('Runner')
  const heist = { edition: heistEdition, signature: 'docklands_pass', security: 1, job: 'warehouse', attempt: 1 }
  const match = await player.send('solo', { heist })
  await session(match).move(player, 'concede')
  const create = { match, branch: 0, key: null, guests: false }
  const request = { match, perspective: 'runner', formatVersion: playbackVersion, stats: true }
  for (const perspective of ['corp', 'omni']) {
    await assert.rejects(player.send('setReplayLink', { ...create, perspective }), /own view/)
    await assert.rejects(player.send('replay', { ...request, perspective }), /share/)
  }
  const { opponentClicks, ...recording } = await player.send('replay', request)
  assert.deepEqual(opponentClicks, { basicDraw: 0, basicCredit: 0 })
  const { key } = await player.send('setReplayLink', { ...create, perspective: 'runner' })
  assert.deepEqual(await player.send('linkedReplay', { ...request, key }), recording)
})
