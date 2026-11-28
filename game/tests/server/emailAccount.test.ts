import assert from 'node:assert/strict'
import { once } from 'node:events'
import { createServer } from 'node:http'
import type { AddressInfo } from 'node:net'
import { test } from 'node:test'
import { digest } from '../../server/accounts/credentials.ts'
import { googleTestConfig, googleTestProof } from './googleFixture.ts'
import { localServer, verifiedSignup } from './testServer.ts'
import { accountNodes, proxy, publicOrigin } from './publicServer.ts'

test('mailbox verification, Google, renaming and legacy linking preserve account ownership', { timeout: 60000 }, async t => {
  const messages: { to: string[]; text: string }[] = []
  const inbox = createServer(async (req, res) => {
    const chunks: Buffer[] = []
    for await (const chunk of req) chunks.push(chunk)
    messages.push(JSON.parse(Buffer.concat(chunks).toString()))
    res.writeHead(200).end('{}')
  }).listen(0, '127.0.0.1')
  await once(inbox, 'listening')
  t.after(() => inbox.close())
  const config = googleTestConfig(publicOrigin)
  const { db, url, signed } = await localServer(t, {
    PUBLIC_ORIGIN: publicOrigin, PUBLIC_REGISTRATION: '1', RESEND_API_KEY: 'dummy-mail-key', EMAIL_FROM: 'Trace Seven <test@example.org>',
    TEST_MAIL_CAPTURE: 'http://127.0.0.1:' + (inbox.address() as AddressInfo).port,
    GOOGLE_CLIENT_ID: config.clientId, GOOGLE_CLIENT_SECRET: config.clientSecret, GOOGLE_COOKIE_SECRET: config.cookieSecret,
  }, undefined, './tests/server/fixtures/captureMail.ts')
  const call = proxy(url)
  function lastToken(kind: string, email: string) {
    assert.deepEqual(messages.at(-1)!.to, [email])
    const link = messages.at(-1)!.text.split('\n').find(line => line.startsWith(publicOrigin + '/#' + kind + '='))!
    const token = new URLSearchParams(new URL(link).hash.slice(1)).get(kind)!
    assert.match(token, /^[\w-]{43}$/)
    return token
  }
  const email = 'player@gmail.com'
  const password = 'North station lights'
  assert.equal((await call('register', { email, username: 'hijacked', password })).status, 400)
  assert.equal((await call('request-verification', { email: 'Player@Gmail.com', username: 'planted', password })).status, 200)
  const firstToken = lastToken('verify', email)
  const stored = (await db.query('SELECT token FROM email_verifications')).rows
  assert.deepEqual(stored, [{ token: digest(firstToken) }])
  assert.equal((await db.query('SELECT * FROM accounts')).rowCount, 0)
  await db.query("UPDATE email_verifications SET expires=now()-interval '1 second'")
  assert.equal((await call('register', { emailToken: firstToken, username: 'player', password })).status, 400)
  assert.equal((await call('request-verification', { email })).status, 200)
  const token = lastToken('verify', email)
  assert.deepEqual((await call('verification-details', { emailToken: token, purpose: 'verify' })).value, { email })
  const signup = await call('register', { emailToken: token, username: 'Player', password })
  assert.equal(signup.status, 200)
  assert.equal(signup.value.user, 'Player')
  assert.equal((await call('register', { emailToken: token, username: 'another', password })).status, 400)
  const [before] = (await db.query('SELECT owner, password FROM accounts')).rows
  assert.equal((await call('login', { username: 'Player', password })).status, 401)
  assert.equal((await call('login', { email: 'Player@gmail.com', password })).value.accountId, signup.value.accountId)
  assert.equal((await call('request-verification', { email })).status, 200)
  assert.equal(messages.length, 3)
  assert.match(messages.at(-1)!.text, /already belongs to a Trace Seven account/)
  assert.doesNotMatch(messages.at(-1)!.text, /#verify=/)
  const google = await googleTestProof(publicOrigin, 'player-identity', email)
  const signIn = await call('email', {}, google)
  assert.equal(signIn.status, 200)
  assert.equal(signIn.value.accountId, signup.value.accountId)
  assert.equal((await call('email', {}, google)).status, 401)
  assert.equal((await call('email', {}, await googleTestProof(publicOrigin, 'different-identity', email))).status, 409)
  assert.deepEqual((await db.query('SELECT owner,password FROM accounts')).rows, [before])
  const seat = await signed('Player', signup.cookie)
  const room = await seat.send('room', { side: 'corp', format: 'starter', private: true })
  const disconnected = once(seat.ws, 'close')
  assert.equal((await call('display-name', { user: 'Player', username: 'Seventh', accountId: 'wrong' }, signup.cookie)).status, 401)
  const changed = await call('display-name', { user: 'Player', username: 'Seventh', accountId: signup.value.accountId }, signup.cookie)
  assert.equal(changed.value.user, 'Seventh')
  assert.equal(changed.value.accountId, signup.value.accountId)
  assert.equal((await disconnected)[0], 4001)
  const resumed = await signed('Seventh', signIn.cookie)
  assert.equal((await resumed.send('inspect', { room })).side, 'corp')
  assert.equal((await call('account', undefined, signIn.cookie)).value.user, 'Seventh')

  const another = await googleTestProof(publicOrigin, 'third-identity', 'third@gmail.com')
  assert.equal((await call('email', { username: 'seventh' }, another, '192.0.2.2')).status, 409)
  const third = await call('email', { username: 'Third' }, another, '192.0.2.2')
  assert.equal(third.status, 200)
  assert.equal(third.value.hasPassword, false)
  assert.equal((await call('display-name', { user: 'Third', username: 'SEVENTH' }, third.cookie)).status, 409)
  const set = await call('password', { user: 'Third', newPassword: password }, third.cookie)
  assert.equal(set.status, 200)
  assert.equal((await call('login', { email: 'third@gmail.com', password })).value.accountId, third.value.accountId)

  // A pre-email player still owns its original password, saves and sessions.
  await db.query("UPDATE accounts SET email=NULL,google_subject=NULL WHERE username='Third'")
  const legacy = await call('login', { username: 'third', password })
  assert.equal(legacy.value.accountId, third.value.accountId)
  const linkedEmail = 'legacy@example.org'
  assert.equal((await call('request-verification', { email: linkedEmail, user: 'Third' }, legacy.cookie)).status, 200)
  const linkToken = lastToken('link-email', linkedEmail)
  assert.equal((await call('verification-details', { emailToken: linkToken, purpose: 'link-email' }, signup.cookie)).status, 401)
  assert.equal((await call('link-email', { emailToken: linkToken, user: 'Seventh' }, signup.cookie)).status, 403)
  assert.equal((await call('register', { emailToken: linkToken, username: 'Fourth', password })).status, 400)
  assert.equal((await call('link-email', { emailToken: linkToken, user: 'Third' }, legacy.cookie)).status, 401)
  assert.equal((await call('link-email', { emailToken: linkToken, user: 'Third', password: 'wrong' }, legacy.cookie)).status, 401)
  assert.equal((await call('link-email', { emailToken: linkToken, user: 'Third', password }, legacy.cookie)).value.email, linkedEmail)
  assert.equal((await call('login', { username: 'Third', password })).status, 401)
  assert.equal((await call('login', { email: linkedEmail, password })).value.accountId, third.value.accountId)
  const outsideGoogle = await googleTestProof(publicOrigin, 'external-identity', linkedEmail)
  assert.equal((await call('account', undefined, outsideGoogle)).value.needsGoogleEmailVerification, true)
  assert.equal((await call('email', {}, outsideGoogle)).status, 400)
  assert.equal((await call('request-verification', { email: linkedEmail }, outsideGoogle)).status, 200)
  const googleToken = lastToken('google-email', linkedEmail)
  const different = await googleTestProof(publicOrigin, 'external-other', linkedEmail)
  assert.equal((await call('email', { emailToken: googleToken }, different)).status, 403)
  assert.equal((await call('email', { emailToken: googleToken }, outsideGoogle)).value.accountId, third.value.accountId)
})

test('replicas accept a mailbox once and enforce one case-insensitive display name', async t => {
  const { db, a, b } = await accountNodes(t)
  const email = 'shared@example.org'
  const password = 'Different station lights'
  const first = await verifiedSignup(db, 'One', email)
  const second = await verifiedSignup(db, 'Two', email)
  const attempts = await Promise.all([a('register', { ...first, password }), b('register', { ...second, password })])
  assert.deepEqual(attempts.map(value => value.status).sort(), [200, 409])
  const row = (await db.query('SELECT owner,username,email FROM accounts')).rows
  assert.equal(row.length, 1)
  assert.equal(row[0].email, email)
  const survivor = attempts.find(value => value.status === 200)!
  const other = await a('register', { ...await verifiedSignup(db, 'Other'), password })
  const names = await Promise.all([
    a('display-name', { user: survivor.value.user, username: 'NewName' }, survivor.cookie),
    b('display-name', { user: other.value.user, username: 'newname' }, other.cookie),
  ])
  assert.deepEqual(names.map(value => value.status).sort(), [200, 409])
  assert.equal((await db.query("SELECT 1 FROM accounts WHERE lower(username)='newname'")).rowCount, 1)
})
