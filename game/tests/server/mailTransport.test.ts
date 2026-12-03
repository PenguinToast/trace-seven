import assert from 'node:assert/strict'
import { createHash, createHmac } from 'node:crypto'
import { test } from 'node:test'
import { accountMailTransport } from '../../server/accounts/mailTransport.ts'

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
