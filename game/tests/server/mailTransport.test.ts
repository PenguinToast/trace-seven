import assert from 'node:assert/strict'
import { createHash, createHmac } from 'node:crypto'
import { test } from 'node:test'
import { accountMailTransport, bugReportMailTransport, definitelyRejectedReport } from '../../server/accounts/mailTransport.ts'

const ses = { EMAIL_PROVIDER: 'ses', EMAIL_FROM: 'Trace Seven <accounts@example.org>', SES_REGION: 'us-west-2',
  SES_ACCESS_KEY_ID: 'EXAMPLE', SES_SECRET_ACCESS_KEY: 'test-only-signing-key' }

test('SES signs the exact verification body for its regional HTTPS endpoint', async () => {
  const send = accountMailTransport({ ...ses, RESEND_API_KEY: 'unused', SES_SESSION_TOKEN: 'test-session',
    SES_CONFIGURATION_SET: 'trace7-transactional' }, async input => {
    assert.ok(input instanceof Request)
    assert.equal(input.url, 'https://email.us-west-2.amazonaws.com/v2/email/outbound-emails')
    assert.equal(input.method, 'POST')
    assert.equal(input.redirect, 'error')
    const raw = await input.text()
    assert.deepEqual(JSON.parse(raw), { FromEmailAddress: ses.EMAIL_FROM, Destination: { ToAddresses: ['player@example.org'] },
      Content: { Simple: { Subject: { Data: 'Your Trace Seven account', Charset: 'UTF-8' },
        Body: { Text: { Data: 'Open https://game.example/#verify=token', Charset: 'UTF-8' } } } },
      ConfigurationSetName: 'trace7-transactional' })
    assert.equal(input.headers.get('content-type'), 'application/json')
    assert.equal(input.headers.get('x-amz-security-token'), 'test-session')
    const timestamp = input.headers.get('x-amz-date')!
    assert.match(timestamp, /^\d{8}T\d{6}Z$/)
    // Independent SigV4 calculation checks the exact body, region, service, headers and credentials.
    const sha = (s: string) => createHash('sha256').update(s).digest('hex')
    const mac = (key: Buffer | string, s: string) => createHmac('sha256', key).update(s).digest()
    const names = 'content-type;host;x-amz-date;x-amz-security-token'
    const headers = ['content-type:application/json', 'host:email.us-west-2.amazonaws.com',
      'x-amz-date:' + timestamp, 'x-amz-security-token:test-session', ''].join('\n')
    const canonical = ['POST', '/v2/email/outbound-emails', '', headers, names, sha(raw)].join('\n')
    const date = timestamp.slice(0, 8)
    const scope = date + '/us-west-2/ses/aws4_request'
    const signingKey = mac(mac(mac(mac('AWS4' + ses.SES_SECRET_ACCESS_KEY, date), 'us-west-2'), 'ses'), 'aws4_request')
    const signature = mac(signingKey, ['AWS4-HMAC-SHA256', timestamp, scope, sha(canonical)].join('\n')).toString('hex')
    assert.equal(input.headers.get('authorization'),
      'AWS4-HMAC-SHA256 Credential=EXAMPLE/' + scope + ', SignedHeaders=' + names + ', Signature=' + signature)
    return Response.json({ MessageId: 'accepted' })
  })
  await send!('player@example.org', 'Open https://game.example/#verify=token')
})

test('an unsuccessful SES delivery never retries through another provider', async () => {
  for (const result of [() => new Response('temporary failure', { status: 429 }), () => Response.json({}),
    () => { throw Error('Timeout') }]) {
    let attempts = 0
    const send = accountMailTransport({ ...ses, RESEND_API_KEY: 'unused' }, async input => {
      attempts++
      assert.ok(input instanceof Request && input.url.startsWith('https://email.us-west-2.amazonaws.com/'))
      return result()
    })
    await assert.rejects(send!('player@example.org', 'message'))
    assert.equal(attempts, 1)
  }
})

test('mail stays disabled or on Resend unless SES is explicitly configured', async () => {
  assert.equal(accountMailTransport({}), undefined)
  assert.equal(accountMailTransport({ AWS_ACCESS_KEY_ID: 'ambient', AWS_SECRET_ACCESS_KEY: 'ambient' }), undefined)
  assert.throws(() => accountMailTransport({ ...ses, SES_ACCESS_KEY_ID: '', AWS_ACCESS_KEY_ID: 'ambient' }))
  assert.throws(() => accountMailTransport({ ...ses, SES_REGION: 'us-west-2.example.org' }))
  assert.throws(() => accountMailTransport({ ...ses, EMAIL_PROVIDER: 'typo' }))
  const send = accountMailTransport({ ...ses, EMAIL_PROVIDER: undefined, RESEND_API_KEY: 'test-resend' }, async (url, init) => {
    assert.equal(url, 'https://api.resend.com/emails')
    assert.equal(new Headers(init?.headers).get('Authorization'), 'Bearer test-resend')
    return Response.json({ id: 'accepted' })
  })
  await send!('player@example.org', 'message')
})

const reportEnv = { RESEND_API_KEY: 'test-only-key', EMAIL_FROM: 'Trace Seven <accounts@mail.traceseven.net>',
  BUG_REPORT_EMAIL: 'support@traceseven.net' }
const report = { id: 'TS-0123456789ABCDEF', description: 'The match froze.\nExtra details.' }

test('bug reports reach only support with a stable request key and the verified reply address', async () => {
  const messages: unknown[] = []
  const send = bugReportMailTransport(reportEnv, async (url, init) => {
    assert.equal(url, 'https://api.resend.com/emails')
    assert.equal(init?.method, 'POST')
    assert.equal(init?.redirect, 'error')
    const headers = new Headers(init?.headers)
    assert.equal(headers.get('authorization'), 'Bearer test-only-key')
    assert.equal(headers.get('idempotency-key'), 'bug-report/' + report.id)
    messages.push(JSON.parse(String(init?.body)))
    return Response.json({ id: 'mail-id' })
  })!
  const fields = { ...report, replyTo: 'Player@Example.com', to: 'other@example.com', subject: 'discard this' }
  await send(fields)
  await send(fields)
  await send(report)
  const expected = { from: reportEnv.EMAIL_FROM, to: [reportEnv.BUG_REPORT_EMAIL],
    subject: 'Trace Seven bug report ' + report.id, text: report.description, reply_to: 'player@example.com' }
  assert.deepEqual(messages.slice(0, 2), [expected, expected])
  assert.deepEqual(messages[2], { from: expected.from, to: expected.to, subject: expected.subject,
    text: report.description + '\n\nThis report has no contact email.' })
})

test('report forwarding is opt-in and requires its fixed inbox and valid Resend credentials', () => {
  assert.equal(bugReportMailTransport({ ...reportEnv, BUG_REPORT_EMAIL: undefined }), undefined)
  assert.throws(() => bugReportMailTransport({ ...reportEnv, BUG_REPORT_EMAIL: 'other@example.org' }))
  assert.throws(() => bugReportMailTransport({ ...reportEnv, EMAIL_PROVIDER: 'ses' }))
  assert.throws(() => bugReportMailTransport({ ...reportEnv, RESEND_API_KEY: 'bad\r\nheader' }))
  assert.throws(() => bugReportMailTransport({ ...reportEnv, EMAIL_FROM: 'bad\r\nheader <sender@example.org>' }))
})

test('only definitive no-send results allow retries beyond Resend’s idempotency window', async () => {
  let attempts = 0
  const send = bugReportMailTransport(reportEnv, async () => {
    attempts++
    return new Response('PRIVATE report or provider details', { status: 429 })
  })!
  for (const bad of [{ ...report, id: 'other' }, { ...report, description: 'x'.repeat(3001) },
    { ...report, replyTo: 'a@example.org\nBcc: b@example.org' }]) {
    await assert.rejects(send(bad), definitelyRejectedReport)
  }
  assert.equal(attempts, 0)
  await assert.rejects(send(report), error => definitelyRejectedReport(error) && String(error).includes('429') && !String(error).includes('PRIVATE'))
  assert.equal(attempts, 1)
  for (const result of [() => new Response('PRIVATE', { status: 409 }), () => new Response('PRIVATE', { status: 500 }),
    () => { throw Error('PRIVATE network details') }, () => new Response('PRIVATE invalid success body')]) {
    let sent = 0
    const ambiguous = bugReportMailTransport(reportEnv, async () => { sent++; return result() })!
    await assert.rejects(ambiguous(report), error => !definitelyRejectedReport(error) && !String(error).includes('PRIVATE'))
    assert.equal(sent, 1)
  }
})
