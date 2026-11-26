import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import test from 'node:test'
import type { WebSocket, RawData } from 'ws'
import { decks } from '../../catalog.ts'
import type { Snapshot } from '../../protocol.ts'
import { session } from './testServer.ts'
import { accountNodes } from './publicServer.ts'

// Wait for unsolicited delivery to the other pod, without issuing a watch
// that could fetch the state directly from PostgreSQL and mask a lost notice.
function nextRevision(ws: WebSocket, match: string, revision: number) {
  return new Promise<Snapshot>(resolve => {
    function receive(data: RawData) {
      const snapshot: Snapshot | undefined = JSON.parse(data.toString()).snapshot
      if (snapshot?.brief.id !== match || snapshot.brief.revision !== revision) return
      ws.off('message', receive)
      resolve(snapshot)
    }
    ws.on('message', receive)
  })
}

test('private seats on active replicas receive moves and resume the same command receipt after reconnect', { timeout: 45000 }, async t => {
  const { left, right, a, b } = await accountNodes(t)
  const [corpAccount, runnerAccount] = await Promise.all([
    a('register', { username: 'corp_player', password: 'Northern test station' }),
    b('register', { username: 'run_player', password: 'Western test station' }),
  ])
  for (const account of [corpAccount, runnerAccount]) assert.equal(account.status, 200)
  const corp = await left.signed('corp_player', corpAccount.cookie)
  const runner = await right.signed('run_player', runnerAccount.cookie)
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  await Promise.all([
    corp.send('deck', { room, deck: decks['starter-corp'] }),
    runner.send('deck', { room, deck: decks['starter-runner'] }),
  ])
  await Promise.all([corp, runner].map(p => p.send('ready', { room, ready: true })))
  const { match, seats } = await corp.send('inspect', { room })
  assert.ok(match)
  assert.ok(seats.corp.online && seats.runner.online)
  const { watch, stamp } = session(match)
  const state = await watch(corp)
  const move = { ...stamp(state), key: state.view.actions.find(a => a.kind === 'keep')!.key }
  const id = randomUUID()
  const advance = nextRevision(runner.ws, match, state.brief.revision + 1)
  const receipt = await corp.send('move', move, id)
  const delivered = await advance
  assert.deepEqual(state.decklist, decks['starter-corp'].cards)
  assert.deepEqual(delivered.decklist, decks['starter-runner'].cards)
  for (const { view } of [state, delivered]) {
    assert.equal(view.corp.deckOrder, undefined)
    assert.equal(view.runner.deckOrder, undefined)
  }
  assert.equal(delivered.brief.side, 'runner')
  assert.equal(delivered.brief.revision, receipt)
  assert.ok(delivered.view.corp.hand.length && delivered.view.corp.hand.every(card => !card.id))
  const corpUpdate = nextRevision(corp.ws, match, receipt + 1)
  await runner.send('move', { ...stamp(delivered), key: delivered.view.actions.find(a => a.kind === 'keep')!.key })
  const confirmed = await corpUpdate
  assert.ok(confirmed.view.runner.hand.length && confirmed.view.runner.hand.every(card => !card.id))

  const departed = once(corp.ws, 'close')
  corp.ws.close()
  await departed
  const restored = await right.signed('corp_player', corpAccount.cookie)
  assert.deepEqual(await watch(restored), confirmed)
  assert.equal(await restored.send('move', move, id), receipt)
  assert.equal((await watch(restored)).brief.revision, receipt + 1)
  await assert.rejects(restored.send('move', { ...move, key: 'concede' }, id))
  const secondDevice = await left.signed('corp_player', corpAccount.cookie)
  const message = { match, text: 'Both devices retried the same chat.' }
  const messageId = randomUUID()
  const answers = await Promise.all([restored, secondDevice].map(p => p.send('chat', message, messageId)))
  assert.deepEqual(answers, [1, 1])
  assert.deepEqual((await watch(runner)).chat, [{ side: 'corp', n: 1, text: message.text }])
  const impostor = await left.signed('corp_player', runnerAccount.cookie)
  assert.equal((await once(impostor.ws, 'close'))[0], 4001)
  const revoked = once(runner.ws, 'close')
  assert.equal((await a('logout', { user: 'run_player' }, runnerAccount.cookie)).status, 200)
  assert.equal((await revoked)[0], 4001)
  assert.equal((await b('account', undefined, runnerAccount.cookie)).value.user, null)
  assert.equal((await watch(restored)).brief.side, 'corp')
})
