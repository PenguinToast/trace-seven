import assert from 'node:assert/strict'
import { randomUUID } from 'node:crypto'
import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import test from 'node:test'
import type { BugReportMail } from '../../server/accounts/mailTransport.ts'
import { ReportMailRejected } from '../../server/accounts/mailTransport.ts'
import { deliverNextReport } from '../../server/bugReportMail.ts'
import { submitBugReport } from '../../server/bugReports.ts'
import { initializeDatabase } from '../../server/initialize.ts'
import { bugTextLimit, type BugReport } from '../../protocol.ts'
import { releaseNumber, version } from '../../version.ts'
import { accountNodes } from './publicServer.ts'
import { localServer, optOutOfReplaySharing, peerSeat, session, testDB } from './testServer.ts'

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
  assert.deepEqual(compact.rows, [{ bytes: 0, key: null, memory: null, label: 'message:{"key":"Concede"}' }])
  assert.deepEqual(await watch(corp), now)
  assert.equal(JSON.stringify(await watch(runner)).includes(description), false)
})

test('report retries and the rolling limit apply across replicas of the same account', async t => {
  const { db, left, right } = await accountNodes(t)
  const player = await left.peer('scribe')
  const clients = [player, await right.signed('scribe', player.cookie)]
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

test('a committed report reaches support with the verified account address for replies', { timeout: 45_000 }, async t => {
  let deliveries = 0
  const inbox = createServer(async (request, response) => {
    const chunks: Buffer[] = []
    for await (const chunk of request) chunks.push(chunk)
    deliveries++
    inbox.emit('delivered', JSON.parse(Buffer.concat(chunks).toString()))
    response.writeHead(200).end(JSON.stringify({ id: randomUUID() }))
  }).listen(0, '127.0.0.1')
  await once(inbox, 'listening')
  t.after(() => inbox.close())
  const received = once(inbox, 'delivered')
  const { db, peer } = await localServer(t, {
    EMAIL_PROVIDER: 'resend', EMAIL_FROM: 'accounts@mail.traceseven.net', RESEND_API_KEY: 'test-only',
    BUG_REPORT_EMAIL: 'support@traceseven.net',
    TEST_MAIL_CAPTURE: 'http://127.0.0.1:' + (inbox.address() as AddressInfo).port,
  }, undefined, './tests/server/fixtures/captureMail.ts')
  const signed = await peer('reporter')
  await db.query('UPDATE accounts SET email=$1 WHERE owner=$2', ['verified@example.org', peerSeat('reporter').owner])
  const fields = { ...report, replyTo: 'forged@example.org', to: 'forged@example.org' }
  const requestId = randomUUID()
  const id = await signed.send('reportBug', fields, requestId)
  const [message] = await received
  assert.deepEqual(message.to, ['support@traceseven.net'])
  assert.equal(message.reply_to, 'verified@example.org')
  assert.ok(message.subject.includes(id))
  assert.ok(message.text.includes(report.description))
  assert.ok(!JSON.stringify(message).includes('forged@example.org'))
  assert.equal(await signed.send('reportBug', fields, requestId), id)
  assert.equal((await db.query('SELECT count(*)::int AS n FROM bug_reports')).rows[0].n, 1)
  assert.equal(deliveries, 1)
})

test('report mail retries known quota refusals across days and bounds ambiguous retries by report ID', async t => {
  const { db } = await testDB(t)
  await initializeDatabase(db, (await db.query('SELECT current_user AS role')).rows[0].role)
  await submitBugReport(db, 'legacy-account', report) // Previously saved and local-only reports stay private.
  await db.query('BEGIN')
  await submitBugReport(db, 'legacy-account', report, true)
  await db.query('ROLLBACK')
  assert.equal((await db.query('SELECT report_id FROM bug_report_mail')).rowCount, 0)
  const id = await submitBugReport(db, 'legacy-account', { ...report, replyTo: 'forged@example.org' }, true)
  const again = () => db.query("UPDATE bug_report_mail SET next_attempt=now()-interval '1 day'")
  const pending = async () => (await db.query('SELECT attempts, uncertain_since FROM bug_report_mail')).rows[0]
  const refusal = async () => { throw new ReportMailRejected('quota') }
  await deliverNextReport(db, refusal)
  assert.deepEqual(await pending(), { attempts: 1, uncertain_since: null })
  await again()
  await deliverNextReport(db, async () => { throw Error('lost acknowledgement') })
  const ambiguous = await pending()
  assert.ok(ambiguous.uncertain_since)
  assert.equal(await deliverNextReport(db, refusal), false)
  await again()
  await deliverNextReport(db, refusal)
  assert.deepEqual(await pending(), { attempts: 3, uncertain_since: ambiguous.uncertain_since })
  await db.query("UPDATE bug_report_mail SET uncertain_since=now()-interval '24 hours', next_attempt=now()")
  assert.equal(await deliverNextReport(db, refusal), false)
  assert.equal((await pending()).attempts, 3)

  const fresh = await submitBugReport(db, 'legacy-account', report, true)
  const delivered: BugReportMail[] = []
  const send = async (mail: BugReportMail) => { delivered.push(mail) }
  const outcomes = await Promise.all([deliverNextReport(db, send), deliverNextReport(db, send)])
  assert.equal(outcomes.filter(Boolean).length, 1)
  assert.deepEqual(delivered, [{ id: fresh, description: report.description, replyTo: undefined }])
  assert.deepEqual((await db.query('SELECT report_id FROM bug_report_mail')).rows, [{ report_id: id }])
})
