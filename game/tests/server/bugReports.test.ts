import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import test from 'node:test'
import { msg } from '../../engine/messages.ts'
import { bugTextLimit, type BugReport } from '../../protocol.ts'
import { prunedCaption } from '../../server/decisionCaptions.ts'
import { releaseNumber, version } from '../../version.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, optOutOfReplaySharing, session, verifiedSignup } from './testServer.ts'

const report: BugReport = {
  description: 'The result hid the last card.\nI expected to see it.', page: 'replay',
  width: 390, height: 844, build: 'a'.repeat(64),
}

test('private reports point to the displayed decision across rewinds without copying match data', async t => {
  const { db, peer } = await localServer(t)
  const corp = await peer('a'), runner = await peer('b'), stranger = await peer('c')
  await optOutOfReplaySharing(db, corp, runner)
  const room = await corp.send('room', { format: 'starter', side: 'corp', private: true })
  await runner.send('join', { room, side: 'runner' })
  for (const player of [corp, runner]) await player.send('ready', { room, ready: true })
  const { match } = await corp.send('inspect', { room })
  const { move, watch, stamp } = session(match)
  await move(corp, 'concede')
  const old = await watch(corp)
  await corp.send('rewind', { ...stamp(old), to: 0 })
  const offer = await watch(runner)
  await runner.send('answer', { ...stamp(offer), proposal: offer.rewind!.proposal, agree: true })
  await move(corp, 'keep')
  const decision = await watch(corp)
  await move(runner, 'concede')
  const now = await watch(corp)

  const position = { match, branch: now.brief.branch, step: now.step, move: 1, perspective: 'corp' }
  await assert.rejects(stranger.send('reportBug', { ...report, position }), /unavailable/)
  await assert.rejects(runner.send('reportBug', { ...report, position }), /unavailable/)
  await assert.rejects(corp.send('reportBug', { ...report, position: { ...position, move: 3 } }), /unavailable/)
  const id = await corp.send('reportBug', {
    ...report, position: { ...position, cards: ['private'] }, fullKey: 'private', user: 'private',
  })
  const { description, ...context } = report
  const { rows } = await db.query('SELECT id, description, context FROM bug_reports')
  assert.deepEqual(rows, [{
    id, description, context: {
      ...context, release: releaseNumber, version, position: { ...position, side: 'corp', revision: decision.step },
    },
  }])
  assert.notEqual(decision.step, 1)
  const earlier = await corp.send('reportBug', {
    ...report, page: 'table', position: { match, perspective: 'corp', step: old.step, branch: old.brief.branch },
  })
  const previous = await db.query('SELECT context FROM bug_reports WHERE id=$1', [earlier])
  assert.equal(previous.rows[0].context.position.revision, old.step)
  const compact = await db.query(`SELECT octet_length(frame) AS bytes, key, memory, label
    FROM steps JOIN decisions USING(id,rev) WHERE id=$1 AND rev=$2`, [match, old.step])
  assert.deepEqual(compact.rows.map(row => ({ ...row, label: prunedCaption(row.label) })),
    [{ bytes: 0, key: null, memory: null, label: msg('Concede') }])
  assert.deepEqual(await watch(corp), now)
  assert.equal(JSON.stringify(await watch(runner)).includes(description), false)
})

test('report retries and the rolling limit apply across replicas of the same account', async t => {
  const { db, left, right, a } = await accountNodes(t)
  const { cookie } = await a('register', { ...await verifiedSignup(db, 'scribe'), password: 'report account password' })
  const clients = await Promise.all([left, right].map(server => server.signed('scribe', cookie)))
  await assert.rejects(clients[0].send('reportBug', { ...report, description: 'x'.repeat(bugTextLimit + 1) }))
  const key = randomUUID()
  const [id, retry] = await Promise.all(clients.map(client => client.send('reportBug', report, key)))
  assert.equal(id, retry)
  assert.equal((await db.query('SELECT id FROM bug_reports')).rowCount, 1)
  // Both devices now race for the last available report.
  await db.query(`INSERT INTO bug_reports(id,reporter,description,context)
    SELECT n::text, reporter, description, context FROM bug_reports CROSS JOIN generate_series(1,8) n`)
  const outcomes = await Promise.allSettled(clients.map(client => client.send('reportBug', report)))
  assert.equal(outcomes.filter(r => r.status === 'fulfilled').length, 1)
  await assert.rejects(clients[0].send('reportBug', report), /24 hours/)
  assert.equal(await clients[0].send('reportBug', report, key), id)
  await db.query("UPDATE bug_reports SET created_at=now() - interval '24 hours' WHERE id=$1", [id])
  await clients[1].send('reportBug', report)
})
